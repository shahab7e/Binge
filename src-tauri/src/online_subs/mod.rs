//! Finds subtitles online and keeps the ones the user chose.
//!
//! Two services with documented interfaces are asked, each with the user's own
//! key: SubDL and OpenSubtitles.com. A download is stored in Binge's own folder
//! and remembered for that video. Nothing is written next to the user's files.

#[cfg(not(binge_tv))]
pub mod commands;
pub mod opensubtitles;
pub mod package;
pub mod subdl;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The services ask every client to name itself.
const CLIENT: &str = concat!("Binge v", env!("CARGO_PKG_VERSION"));
const LARGEST: usize = 8 * 1024 * 1024;

/// Code, name and SubDL's codes, for the languages on offer.
pub const LANGUAGES: &[(&str, &str, &str)] = &[
    ("fa", "Persian", "FA"),
    ("en", "English", "EN"),
    ("ar", "Arabic", "AR"),
    ("da", "Danish", "DA"),
    ("nl", "Dutch", "NL"),
    ("fi", "Finnish", "FI"),
    ("fr", "French", "FR"),
    ("de", "German", "DE"),
    ("el", "Greek", "EL"),
    ("he", "Hebrew", "HE"),
    ("hi", "Hindi", "HI"),
    ("id", "Indonesian", "ID"),
    ("it", "Italian", "IT"),
    ("ja", "Japanese", "JA"),
    ("ko", "Korean", "KO"),
    ("no", "Norwegian", "NO"),
    ("pl", "Polish", "PL"),
    ("ru", "Russian", "RU"),
    ("es", "Spanish", "ES"),
    ("sv", "Swedish", "SV"),
    ("tr", "Turkish", "TR"),
    ("ur", "Urdu", "UR"),
];

/// What to look for. `text` is a title, never a path.
#[derive(Debug, Default, Clone)]
pub struct Wanted {
    pub fingerprint: Option<String>,
    pub tmdb_id: Option<i64>,
    pub text: String,
    pub year: Option<u16>,
    pub season: Option<i64>,
    pub episode: Option<i64>,
    pub languages: Vec<String>,
    /// The name of the video file. Only compared here, never sent.
    pub file_name: String,
}

/// What the library knows about a video, or else what its name says.
pub fn describe(conn: &Connection, path: &str) -> Result<Wanted> {
    let file_name = Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let known = conn
        .query_row(
            "SELECT t.title, t.year, CASE WHEN t.state IN ('matched', 'fixed') THEN t.tmdb_id END, f.season, f.first_episode, t.state
             FROM files f JOIN titles t ON t.id = f.title_id WHERE f.path = ?1",
            [path],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| format!("library database: {e}"))?;
    Ok(match known {
        Some((text, year, tmdb_id, season, episode)) => Wanted { text, year, tmdb_id, season, episode, file_name, ..Default::default() },
        None => {
            let parsed = crate::naming::parse(Path::new(path), Path::new(path).parent().unwrap_or(Path::new("")), next_year());
            let episode = parsed.episode.as_ref();
            Wanted { text: parsed.title.clone(), year: parsed.year, season: episode.map(|e| e.season.into()), episode: episode.map(|e| e.first.into()), file_name, ..Default::default() }
        }
    })
}

/// How well a subtitle suits this very file. The timing depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    Unknown,
    /// Both from Blu-ray, for example.
    SameSource,
    /// The same group made this version.
    SameRelease,
    /// The service knows it was made for these bytes.
    ThisFile,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub name: String,
    pub language: String,
    pub service: &'static str,
    pub downloads: i64,
    pub fit: Fit,
    pub trusted: bool,
    pub hearing_impaired: bool,
    /// Translated by a machine.
    pub machine: bool,
}

/// Where the text of a hit is. An address can hold the user's key, so this
/// never leaves the Rust side.
#[derive(Clone, PartialEq)]
pub enum Origin {
    OpenSubtitles(i64),
    SubDl(String),
}

#[derive(Clone)]
pub struct Found {
    pub hit: Hit,
    pub origin: Origin,
}

fn client(timeout: u64) -> reqwest::blocking::ClientBuilder {
    crate::metadata::client(timeout).user_agent(CLIENT)
}

/// The language a file or folder name ends with: "Title.fa", "Title.Persian", "Farsi".
pub fn language_in(stem: &str) -> &'static str {
    let mut parts = stem.rsplit(['.', '_', ' ', '-', '(', '[']).map(|p| p.trim_end_matches([')', ']']).to_lowercase()).filter(|p| !p.is_empty());
    let mut last = parts.next().unwrap_or_default();
    // "Title.en.hi": for the hard of hearing, not in Hindi.
    if matches!(last.as_str(), "hi" | "sdh" | "cc" | "forced") {
        if let Some(before) = parts.next().filter(|p| LANGUAGES.iter().any(|(code, name, _)| code == p || name.to_lowercase() == *p) || ["eng", "per", "fas", "farsi"].contains(&p.as_str())) {
            last = before;
        }
    }
    let also: &[(&str, &str)] = &[("per", "fa"), ("fas", "fa"), ("farsi", "fa"), ("eng", "en"), ("ara", "ar"), ("fre", "fr"), ("fra", "fr"), ("ger", "de"), ("deu", "de"), ("spa", "es"), ("ita", "it"), ("tur", "tr"), ("rus", "ru")];
    let code = also.iter().find(|(word, _)| *word == last).map_or(last.as_str(), |(_, code)| code);
    LANGUAGES.iter().find(|(known, name, _)| *known == code || name.to_lowercase() == code).map_or("", |(known, ..)| known)
}

/// Older subtitles come in the encoding of their language. The player takes all
/// that is not UTF-8 for Persian, so the others are turned into UTF-8 here.
pub fn readable(bytes: Vec<u8>, language: &str) -> Vec<u8> {
    let marked = bytes.starts_with(b"\xFF\xFE") || bytes.starts_with(b"\xFE\xFF");
    if marked || std::str::from_utf8(&bytes).is_ok() {
        return bytes;
    }
    let from = match language {
        "ru" => encoding_rs::WINDOWS_1251,
        "pl" => encoding_rs::WINDOWS_1250,
        "el" => encoding_rs::WINDOWS_1253,
        "tr" => encoding_rs::WINDOWS_1254,
        "he" => encoding_rs::WINDOWS_1255,
        "ja" => encoding_rs::SHIFT_JIS,
        "ko" => encoding_rs::EUC_KR,
        "en" | "da" | "nl" | "fi" | "fr" | "de" | "id" | "it" | "no" | "es" | "sv" => encoding_rs::WINDOWS_1252,
        _ => return bytes,
    };
    from.decode_without_bom_handling(&bytes).0.into_owned().into_bytes()
}

/// Best first: the preferred language, people before machines, then what suits
/// the file, then what most others chose.
pub fn rank(found: &mut [Found], languages: &[String]) {
    found.sort_by_key(|f| {
        let h = &f.hit;
        let language = languages.iter().position(|l| *l == h.language).unwrap_or(usize::MAX);
        (language, h.machine, std::cmp::Reverse(h.fit), !h.trusted, -h.downloads)
    });
}

/// "Title.2015.1080p.BluRay.x264-GROUP" as lower-case words.
fn words(name: &str) -> Vec<String> {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn source(name: &str) -> Option<&'static str> {
    let list = words(name);
    let has = |options: &[&str]| list.iter().any(|w| options.contains(&w.as_str()));
    let pair = |a: &str, b: &str| list.windows(2).any(|w| w[0] == a && w[1] == b);
    if has(&["bluray", "bdrip", "brrip", "bdremux", "bdmv"]) || pair("blu", "ray") {
        Some("disc")
    } else if has(&["webdl", "webrip", "web"]) {
        Some("web")
    } else if has(&["hdtv", "pdtv", "dsr"]) {
        Some("tv")
    } else if has(&["dvdrip", "dvd"]) {
        Some("dvd")
    } else {
        None
    }
}

/// The group stands after the last hyphen: "x264-GROUP".
fn group(name: &str) -> Option<String> {
    let (before, end) = name.rsplit_once('-')?;
    let end = end.split(['.', ' ', '[', '(', '/']).next()?.to_lowercase();
    // "Spider-Man.2002" has a hyphen in its title. A group follows the technical part.
    let technical = |w: &String| (w.len() == 4 && w.parse::<u16>().is_ok_and(|y| (1920..2100).contains(&y))) || w.ends_with("0p") || w.starts_with("x26") || w.starts_with("h26") || ["hevc", "xvid", "divx", "aac", "ac3", "dts", "avc"].contains(&w.as_str());
    if !words(before).iter().any(technical) && source(before).is_none() {
        return None;
    }
    let episode = end.strip_prefix('e').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let known = ["dl", "rip", "ray", "hd", "bit", "x", "ma"];
    (end.len() >= 2 && !episode && end.chars().all(char::is_alphanumeric) && !end.chars().all(|c| c.is_ascii_digit()) && !known.contains(&end.as_str()))
        .then_some(end)
}

pub fn fit(subtitle: &str, file: &str) -> Fit {
    let file = Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if group(&file).is_some_and(|g| group(subtitle).as_ref() == Some(&g) || words(subtitle).contains(&g)) {
        Fit::SameRelease
    } else if source(&file).is_some_and(|s| source(subtitle) == Some(s)) {
        Fit::SameSource
    } else {
        Fit::Unknown
    }
}

/// Words a subtitle and a file name share, as a last tie-break inside a package.
fn overlap(a: &str, b: &str) -> usize {
    let theirs: HashSet<String> = words(b).into_iter().collect();
    words(a).into_iter().collect::<HashSet<_>>().intersection(&theirs).count()
}

fn next_year() -> u16 {
    (1970 + crate::api::now() / 31_556_952 + 1) as u16
}

/// The episode a file name inside a package or a list speaks of.
fn episode_in(name: &str) -> Option<crate::naming::Episode> {
    crate::naming::parse(Path::new(name), Path::new(""), next_year()).episode
}

fn covers(name: &str, season: i64, episode: i64) -> bool {
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // A folder that names another season is believed; without one, a bare number will do.
    episode_in(name).or_else(|| crate::naming::episode_within(&stem, season as u32)).is_some_and(|e| i64::from(e.season) == season && (i64::from(e.first)..=i64::from(e.last)).contains(&episode))
}

/// A short, stable name for a stored file. Nothing a service sends ends up in a path.
fn mark(parts: &[&str]) -> String {
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for byte in parts.join("\n").bytes() {
        sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{sum:016x}")
}

/// Stores a downloaded subtitle and ties it to `video`.
pub fn keep(conn: &Connection, dir: &Path, video: &str, found: &Found, bytes: &[u8], now: i64) -> Result<PathBuf> {
    let origin = match &found.origin {
        Origin::OpenSubtitles(id) => id.to_string(),
        // Without the query, where the key would be.
        Origin::SubDl(address) => address.split('?').next().unwrap_or_default().to_string(),
    };
    let language: String = found.hit.language.chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    let file = dir.join(format!("{}.{language}.{}", mark(&[found.hit.service, &origin, video]), package::extension(bytes)));
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&file, bytes))
        .map_err(|e| format!("the subtitle could not be stored: {e}"))?;
    remember(conn, video, &file, &language, &found.hit.name, now)?;
    Ok(file)
}

pub fn remember(conn: &Connection, video: &str, file: &Path, language: &str, name: &str, now: i64) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO subtitles (video, file, language, name, added_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![video, file.to_string_lossy(), language, name, now],
    )
    .map(|_| ())
    .map_err(|e| format!("library database: {e}"))
}

/// Takes a subtitle off a video. A file is deleted only if Binge stored it itself.
pub fn forget(conn: &Connection, dir: &Path, video: &str, file: &str) -> Result<()> {
    let known = conn
        .execute("DELETE FROM subtitles WHERE video = ?1 AND file = ?2", params![video, file])
        .map_err(|e| format!("library database: {e}"))?;
    if known > 0 && Path::new(file).parent() == Some(dir) {
        let _ = std::fs::remove_file(file);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Kept {
    pub file: String,
    pub language: String,
    pub name: String,
}

/// Subtitles chosen earlier for `video`, newest first.
pub fn kept(conn: &Connection, video: &str) -> Result<Vec<Kept>> {
    let all: Vec<Kept> = conn
        .prepare("SELECT file, language, name FROM subtitles WHERE video = ?1 ORDER BY added_at DESC, rowid DESC")
        .and_then(|mut q| {
            q.query_map([video], |r| Ok(Kept { file: r.get(0)?, language: r.get(1)?, name: r.get(2)? }))?.collect()
        })
        .map_err(|e| format!("library database: {e}"))?;
    Ok(all.into_iter().filter(|k| Path::new(&k.file).is_file()).collect())
}

#[cfg(test)]
pub(crate) fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("binge-subs-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, language: &str, origin: Origin) -> Found {
        let hit = Hit { name: name.into(), language: language.into(), service: "SubDL", downloads: 0, fit: Fit::Unknown, trusted: false, hearing_impaired: false, machine: false };
        Found { hit, origin }
    }

    #[test]
    fn the_release_decides_how_well_it_fits() {
        let file = "X:/Films/Lantern.Road.2015.1080p.BluRay.x264-MOTH.mkv";
        assert_eq!(fit("Lantern.Road.2015.720p.BluRay.x264-MOTH", file), Fit::SameRelease);
        assert_eq!(fit("Lantern Road 2015 Blu-Ray 1080p-OTHER", file), Fit::SameSource);
        assert_eq!(fit("Lantern.Road.2015.WEB-DL.x264-OTHER", file), Fit::Unknown);
        // "WEB-DL" at the end is a source, not a group called DL.
        assert_eq!(fit("Lantern.Road.WEB-DL", "Lantern.Road.2015.WEB-DL.mkv"), Fit::SameSource);
        assert_eq!(fit("Lantern Road", "Lantern Road (2015).mkv"), Fit::Unknown);
        // A hyphen in the title names no group.
        assert_eq!(fit("Lantern-Road.2002.DVDRip.XviD-OTHER", "Lantern-Road.2002.1080p.BluRay.x264.mkv"), Fit::Unknown);
        assert_eq!(fit("Lantern-Road.S01E01-E02.DVDRip", "Lantern-Road.S01E01-E02.1080p.WEB.mkv"), Fit::Unknown);
    }

    #[test]
    fn other_languages_become_readable() {
        assert_eq!(readable(b"\xCF\xF0\xE8\xE2\xE5\xF2".to_vec(), "ru"), "Привет".as_bytes());
        assert_eq!(readable(b"Gr\xF6\xDFe".to_vec(), "de"), "Größe".as_bytes());
        // Persian is left to the player, and UTF-8 is left alone.
        assert_eq!(readable(b"\xD3\xE1\xC7\xE3".to_vec(), "fa"), b"\xD3\xE1\xC7\xE3");
        assert_eq!(readable("Größe".into(), "ru"), "Größe".as_bytes());
        assert_eq!([language_in("Lantern Road.fa"), language_in("Lantern.Road.Persian"), language_in("Farsi"), language_in("Lantern_eng"), language_in("Lantern Road"), language_in("Lantern.en.hi")], ["fa", "fa", "fa", "en", "", "en"]);
    }

    #[test]
    fn the_language_counts_first_then_people_then_the_fit() {
        let mut list = vec![found("a", "en", Origin::OpenSubtitles(1)), found("b", "fa", Origin::OpenSubtitles(2)), found("c", "fa", Origin::OpenSubtitles(3)), found("d", "fa", Origin::OpenSubtitles(4))];
        list[0].hit.fit = Fit::ThisFile;
        (list[1].hit.machine, list[1].hit.fit) = (true, Fit::SameRelease);
        list[3].hit.fit = Fit::SameSource;
        rank(&mut list, &["fa".into(), "en".into()]);
        assert_eq!(list.iter().map(|f| f.hit.name.as_str()).collect::<String>(), "dcba");
    }

    #[test]
    fn downloads_are_remembered_for_their_video() {
        let dir = temp("keep");
        let conn = crate::library::open_in_memory().unwrap();
        let text = b"1\n00:00:01,000 --> 00:00:02,000\nhi\n";
        let pack = found("Some / odd \\ name", "../fa", Origin::SubDl("/subtitle/1-2.zip?api_key=SECRET".into()));
        let one = keep(&conn, &dir, "X:/v.mkv", &pack, text, 5).unwrap();
        assert_eq!((one.parent(), one.extension().unwrap().to_str()), (Some(dir.as_path()), Some("srt")));
        // The same package holds other episodes, which must not replace this one.
        let two = keep(&conn, &dir, "X:/w.mkv", &pack, text, 6).unwrap();
        assert_ne!(one, two);
        let list = kept(&conn, "X:/v.mkv").unwrap();
        assert_eq!((list.len(), list[0].language.as_str()), (1, "fa"));
        assert!(!format!("{list:?}").contains("SECRET"));
        assert!(kept(&conn, "X:/other.mkv").unwrap().is_empty());
        forget(&conn, &dir, "X:/v.mkv", &one.to_string_lossy()).unwrap();
        assert!(!one.exists() && kept(&conn, "X:/v.mkv").unwrap().is_empty());
        std::fs::remove_file(&two).unwrap();
        assert!(kept(&conn, "X:/w.mkv").unwrap().is_empty(), "a deleted file must not be offered");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_of_the_user_is_never_deleted() {
        let (dir, own) = (temp("own-store"), temp("own-files").join("mine.fa.srt"));
        std::fs::write(&own, "x").unwrap();
        let conn = crate::library::open_in_memory().unwrap();
        remember(&conn, "X:/v.mkv", &own, "fa", "mine", 1).unwrap();
        forget(&conn, &dir, "X:/v.mkv", &own.to_string_lossy()).unwrap();
        assert!(own.exists() && kept(&conn, "X:/v.mkv").unwrap().is_empty());
        std::fs::remove_dir_all(own.parent().unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
