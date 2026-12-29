//! Gets the one subtitle that is wanted out of what a service sent.

use super::{covers, fit, language_in, overlap, words, Result, Wanted, LARGEST};
use std::io::{Cursor, Read};

const TEXT: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];
/// Where text in UTF-16 begins. Any other zero byte means it is not text.
const UTF16: [&[u8]; 2] = [b"\xFF\xFE", b"\xFE\xFF"];

pub fn extension(bytes: &[u8]) -> &'static str {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if bytes.starts_with(b"[Script Info]") {
        "ass"
    } else if bytes.starts_with(b"WEBVTT") {
        "vtt"
    } else if bytes.starts_with(b"{") {
        "sub"
    } else {
        "srt"
    }
}

/// `bytes` is a subtitle or a ZIP package of them.
pub fn open(bytes: Vec<u8>, wanted: &Wanted, language: &str) -> Result<Vec<u8>> {
    if bytes.starts_with(b"PK\x03\x04") {
        return unzip(&bytes, wanted, language);
    }
    if bytes.starts_with(b"Rar!") || bytes.starts_with(b"7z\xBC\xAF") {
        return Err("This one is packed as RAR or 7z, which Binge cannot open. Choose another".into());
    }
    text(bytes)
}

fn text(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).trim_start_matches(['\u{feff}', ' ', '\r', '\n', '\t']).to_lowercase();
    let page = start.starts_with("<!doctype") || start.starts_with("<html") || start.starts_with("{\"");
    let binary = !UTF16.iter().any(|mark| bytes.starts_with(mark)) && bytes.contains(&0);
    if start.is_empty() || page || binary {
        return Err("What came back is not a text subtitle. Choose another".into());
    }
    Ok(bytes)
}

/// What a file inside a package, or the folder it lies in, says about its language.
fn language_of(name: &str) -> &'static str {
    let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
    let own = language_in(file.rsplit_once('.').map_or(file, |(stem, _)| stem));
    if own.is_empty() { language_in(folder.rsplit('/').next().unwrap_or_default()) } else { own }
}

/// "Title CD2": one of several parts.
fn part(name: &str) -> Option<u32> {
    let list = words(name);
    let number = |w: &str| w.parse::<u32>().ok().filter(|n| (1..=6).contains(n));
    list.iter().enumerate().find_map(|(i, w)| {
        let rest = w.strip_prefix("cd").or(w.strip_prefix("disc")).or(w.strip_prefix("disk"))?;
        if rest.is_empty() { number(list.get(i + 1)?) } else { number(rest) }
    })
}

fn unzip(bytes: &[u8], wanted: &Wanted, language: &str) -> Result<Vec<u8>> {
    let broken = |_| "This package is damaged. Choose another".to_string();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    let mut names: Vec<(usize, String)> = Vec::new();
    for i in 0..zip.len().min(3000) {
        let entry = zip.by_index_raw(i).map_err(broken)?;
        let name = String::from_utf8_lossy(entry.name_raw()).replace('\\', "/");
        let last = name.rsplit('/').next().unwrap_or_default().to_lowercase();
        let usable = !name.starts_with("__MACOSX") && !last.starts_with("._") && last.rsplit_once('.').is_some_and(|(_, e)| TEXT.contains(&e));
        if entry.is_file() && usable && entry.size() <= LARGEST as u64 {
            names.push((i, name));
        }
    }
    if names.is_empty() {
        return Err("This package holds no text subtitle. Choose another".into());
    }
    if let (true, Some(season), Some(episode)) = (names.len() > 1, wanted.season, wanted.episode) {
        names.retain(|(_, name)| covers(name, season, episode));
        if names.is_empty() {
            return Err(format!("This package holds nothing for season {season}, episode {episode}. Choose another"));
        }
    }
    // Some packages hold the same subtitle in several languages.
    if names.iter().any(|(_, name)| language_of(name) == language) {
        names.retain(|(_, name)| language_of(name) == language);
    } else if names.iter().any(|(_, name)| language_of(name).is_empty()) {
        names.retain(|(_, name)| language_of(name).is_empty());
    }
    let own = part(&wanted.file_name);
    if names.iter().any(|(_, name)| part(name) == own) {
        names.retain(|(_, name)| part(name) == own);
    } else if names.len() > 1 {
        return Err("This subtitle is split over several discs and does not fit this file. Choose another".into());
    }
    // ".sub" may be pictures; the others are always text.
    let (index, _) = names
        .into_iter()
        .max_by_key(|(i, name)| (!name.to_lowercase().ends_with(".sub"), fit(name, &wanted.file_name), overlap(name, &wanted.file_name), std::cmp::Reverse(*i)))
        .expect("checked above");
    let mut out = Vec::new();
    // The size in the package is only a claim, so the limit is applied while reading.
    zip.by_index(index).map_err(broken)?.take(LARGEST as u64 + 1).read_to_end(&mut out).map_err(|_| "This package is damaged. Choose another".to_string())?;
    if out.len() > LARGEST {
        return Err("This subtitle is far too large to be one. Choose another".into());
    }
    text(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn open(bytes: Vec<u8>, w: &Wanted) -> Result<Vec<u8>> {
        super::open(bytes, w, "fa")
    }

    fn wanted(file: &str, episode: Option<(i64, i64)>) -> Wanted {
        Wanted { file_name: file.into(), season: episode.map(|e| e.0), episode: episode.map(|e| e.1), ..Default::default() }
    }

    #[test]
    fn the_wanted_episode_comes_out_of_a_season() {
        let zip = pack(&[("Tide.House.S01E01.srt", b"one"), ("__MACOSX/._Tide.House.S01E02.srt", b"junk"), ("sub/Tide House - 1x02.srt", b"two"), ("read me.txt", b"ads")]);
        assert_eq!(open(zip.clone(), &wanted("a.mkv", Some((1, 2)))).unwrap(), b"two");
        assert!(open(zip, &wanted("a.mkv", Some((1, 7)))).unwrap_err().contains("episode 7"));
    }

    #[test]
    fn the_same_release_is_preferred() {
        let zip = pack(&[("Lantern.Road.WEB-DL-AA.srt", b"web"), ("Lantern.Road.BluRay-MOTH.srt", b"disc")]);
        assert_eq!(open(zip, &wanted("Lantern.Road.2015.BluRay.x264-MOTH.mkv", None)).unwrap(), b"disc");
        // A single file is taken whatever it is called.
        assert_eq!(open(pack(&[("x.srt", b"only")]), &wanted("a.mkv", Some((1, 2)))).unwrap(), b"only");
    }

    #[test]
    fn the_chosen_language_and_the_whole_film() {
        let w = wanted("Lantern.Road.2015.mkv", None);
        let zip = pack(&[("Lantern.Road.en.srt", b"english"), ("Lantern.Road.fa.srt", b"persian")]);
        assert_eq!(super::open(zip.clone(), &w, "fa").unwrap(), b"persian");
        assert_eq!(super::open(zip, &w, "en").unwrap(), b"english");
        let folders = pack(&[("English/Lantern Road.srt", b"english"), ("Farsi/Lantern Road.srt", b"persian")]);
        assert_eq!(super::open(folders, &w, "fa").unwrap(), b"persian");
        let discs = pack(&[("Lantern Road CD1.srt", b"one"), ("Lantern Road CD2.srt", b"two")]);
        assert!(super::open(discs.clone(), &w, "fa").unwrap_err().contains("several discs"));
        assert_eq!(super::open(discs, &wanted("Lantern.Road.CD2.avi", None), "fa").unwrap(), b"two");
    }

    #[test]
    fn what_is_not_a_subtitle_is_refused() {
        let w = wanted("a.mkv", None);
        for bad in [&b"<!DOCTYPE html><p>blocked"[..], b"{\"error\":\"x\"}", b"", b"\x00\x01\x02\x03", b"PK\x03\x04 broken"] {
            assert!(open(bad.to_vec(), &w).is_err());
        }
        assert!(open(b"Rar!\x1a\x07".to_vec(), &w).unwrap_err().contains("RAR"));
        assert!(open(pack(&[("a.txt", b"ads")]), &w).unwrap_err().contains("no text subtitle"));
        // Frame-based subtitles begin with a brace as well, and UTF-16 has zero bytes.
        assert!(open(b"{0}{25}hi".to_vec(), &w).is_ok());
        assert!(open(b"\xFF\xFE1\x00".to_vec(), &w).is_ok());
    }

    #[test]
    fn a_package_cannot_fill_the_memory() {
        let huge = vec![b'a'; LARGEST + 10];
        assert!(open(pack(&[("a.srt", &huge)]), &wanted("a.mkv", None)).is_err());
    }
}
