//! Works out what a video file is from its name and folders.
//!
//! Nothing here touches the disk: it only reads the path text, so the rules can
//! be tested without real files.

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Episode {
    pub season: u32,
    pub first: u32,
    /// Same as `first` unless one file holds several episodes.
    pub last: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Parsed {
    pub title: String,
    pub year: Option<u16>,
    pub episode: Option<Episode>,
    pub resolution: Option<&'static str>,
    pub source: Option<&'static str>,
    pub hdr: Option<&'static str>,
}

/// Tokens that never belong to a title. The title ends at the first one.
fn is_strict_tag(t: &str) -> bool {
    resolution(t).is_some()
        || matches!(
            t,
            "bluray" | "blu-ray" | "bdrip" | "brrip" | "bdremux" | "dvdrip" | "web-dl" | "webdl"
                | "webrip" | "web-rip" | "hdtv" | "hdrip" | "x264" | "x265" | "h264" | "h265"
                | "hevc" | "xvid" | "divx" | "10bit" | "8bit" | "hdr10" | "hdr10+" | "hdr10plus"
                | "dts" | "dts-hd" | "truehd" | "ddp5" | "dd5" | "aac2" | "aac5" | "eac3" | "ac3"
                | "10-bit"
        )
        || ["x264-", "x265-", "h264-", "h265-", "hevc-", "web-dl-"].iter().any(|p| t.starts_with(p))
}

/// Ordinary words that are only tags once a year or a strict tag has been seen.
fn is_soft_tag(t: &str) -> bool {
    matches!(
        t,
        "uhd" | "remux" | "web" | "hdr" | "dv" | "dovi" | "proper" | "repack" | "extended"
            | "unrated" | "remastered" | "imax" | "multi" | "dubbed" | "internal" | "limited"
    )
}

fn resolution(t: &str) -> Option<&'static str> {
    match t {
        "2160p" | "2160i" | "4k" => Some("4K"),
        "1440p" => Some("1440p"),
        "1080p" | "1080i" => Some("1080p"),
        "720p" => Some("720p"),
        "576p" | "576i" | "480p" | "480i" => Some("SD"),
        _ => None,
    }
}

fn source(tokens: &[String]) -> Option<&'static str> {
    let has = |names: &[&str]| tokens.iter().any(|t| names.contains(&t.as_str()));
    if has(&["remux", "bdremux"]) {
        Some("Remux")
    } else if has(&["bluray", "blu-ray", "bdrip", "brrip"]) {
        Some("Blu-ray")
    } else if has(&["web-dl", "webdl", "webrip", "web-rip", "web"]) {
        Some("Web")
    } else if has(&["hdtv"]) {
        Some("TV")
    } else if has(&["dvdrip"]) {
        Some("DVD")
    } else {
        None
    }
}

fn hdr(tokens: &[String]) -> Option<&'static str> {
    let has = |names: &[&str]| tokens.iter().any(|t| names.contains(&t.as_str()));
    if has(&["dv", "dovi"]) {
        Some("Dolby Vision")
    } else if has(&["hdr10+", "hdr10plus"]) {
        Some("HDR10+")
    } else if has(&["hdr", "hdr10"]) {
        Some("HDR")
    } else {
        None
    }
}

/// Persian and Arabic digits become ASCII, so ۱۴۰۲ and 1402 read the same.
fn ascii_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            _ => c,
        })
        .collect()
}

fn tokenize(name: &str) -> Vec<String> {
    let mut name = ascii_digits(name.trim());
    // "[Group] Title - 01": a leading bracket is the release group.
    if name.starts_with('[') {
        if let Some(end) = name.find(']') {
            // In "[REC] (2007)" the bracket is the title itself.
            let rest = name[end + 1..].trim_start_matches([' ', '(', '.', '_', '-', '[']);
            let word: String = rest.chars().take_while(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            let year = word.len() == 4 && number(&word).is_some_and(|n| (1900..2100).contains(&n));
            let inside = name[1..end].to_lowercase();
            let episode = inside.strip_prefix('s').and_then(leading_number).is_some_and(|(_, r)| numbered(r).is_some())
                || inside.split_once('x').is_some_and(|(a, b)| number(a).is_some() && leading_number(b).is_some());
            if !word.is_empty() && !year && !episode && !is_strict_tag(&word) {
                name = name[end + 1..].to_string();
            }
        }
    }
    let spaced = name.contains(' ');
    let dots = name.matches('.').count();
    name.chars()
        .map(|c| match c {
            '_' | '(' | ')' | '[' | ']' | '{' | '}' => ' ',
            // Dots are separators in release names, but not in "Mr. Nobody (2009)".
            '.' if !spaced || dots > 2 => ' ',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn number(s: &str) -> Option<u32> {
    (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// Reads the digits at the start of `s` and returns them with the rest.
fn leading_number(s: &str) -> Option<(u32, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    Some((number(&s[..end])?, &s[end..]))
}

/// Reads what may follow a first episode number: `E03`, `-E03`, `-03`, `-S01E03`.
/// Anything else, such as `v2` or `-Name`, says nothing about episodes.
fn last_episode(mut rest: &str, first: u32) -> u32 {
    let mut last = first;
    while !rest.is_empty() {
        let after = rest.strip_prefix('-').unwrap_or(rest);
        let after = after.strip_prefix('s').and_then(leading_number).map_or(after, |(_, tail)| tail);
        let digits = after.strip_prefix("ep").or(after.strip_prefix('e')).unwrap_or(after);
        if digits.len() == rest.len() {
            break;
        }
        let Some((n, tail)) = leading_number(digits) else { break };
        if n <= last || n - first > 40 || !(tail.is_empty() || tail.starts_with(['-', 'e'])) {
            break;
        }
        last = n;
        rest = tail;
    }
    last
}

/// "e05", "ep05v2": the number after the marker, and what follows it.
fn numbered(token: &str) -> Option<(u32, &str)> {
    leading_number(token.strip_prefix("ep").or(token.strip_prefix('e'))?)
}

/// A number, or a Persian "first" to "tenth".
fn count_word(token: &str) -> Option<u32> {
    const WORDS: [&str; 10] = ["اول", "دوم", "سوم", "چهارم", "پنجم", "ششم", "هفتم", "هشتم", "نهم", "دهم"];
    number(token).or_else(|| WORDS.iter().position(|w| *w == token).map(|i| i as u32 + 1))
}

fn is_year(token: &str, max_year: u16) -> bool {
    token.len() == 4 && number(token).is_some_and(|n| (1900..=u32::from(max_year)).contains(&n))
}

/// Where a name speaks of an episode. `season` is missing when it does not say.
struct Mark {
    at: usize,
    season: Option<u32>,
    first: u32,
    last: u32,
}

/// Finds an episode marker. `listed` is true where a bare number is enough: in the
/// folder of a season, or after the bracket of a release group.
fn find_episode(tokens: &[String], in_season: bool, group: bool, max_year: u16) -> Option<Mark> {
    let year_after = |i: usize| tokens[i + 1..].iter().any(|t| is_year(t, max_year));
    for (i, token) in tokens.iter().enumerate() {
        // The dash in "S01 - E05" is passed over.
        let next = tokens[i + 1..].iter().map(String::as_str).find(|t| *t != "-");

        // S01E02, S01E02E03, S01E02-E03, S01EP02, and "S01 E02" as two tokens
        if let Some((season, rest)) = token.strip_prefix('s').and_then(leading_number) {
            let marker = if rest.is_empty() { next } else { Some(rest.trim_start_matches(['.', '-'])) };
            if let Some((first, tail)) = marker.and_then(numbered) {
                return Some(Mark { at: i, season: Some(season), first, last: last_episode(tail, first) });
            }
        }
        // 1x02 and 1x02-03, but not 1920x1080, a 16x9 picture or the film "10x10 (2018)"
        if let Some((season, (first, tail))) = token.split_once('x').and_then(|(a, b)| Some((number(a)?, leading_number(b)?))) {
            let picture = ["16x9", "21x9"].contains(&token.as_str());
            if season < 100 && first < 1000 && !picture && (tail.is_empty() || tail.starts_with(['-', 'v'])) && !(i == 0 && year_after(i)) {
                return Some(Mark { at: i, season: Some(season), first, last: last_episode(tail, first) });
            }
        }
        // "Season 1 Episode 2" and "فصل 1 قسمت 2"
        if matches!(token.as_str(), "season" | "فصل") {
            let season = tokens.get(i + 1).and_then(|t| count_word(t));
            let mut rest = tokens.get(i + 2..).unwrap_or_default().iter().map(String::as_str).filter(|t| *t != "-");
            let (word, first) = (rest.next(), rest.next().and_then(count_word));
            if let (Some(season), Some("episode" | "ep" | "قسمت"), Some(first)) = (season, word, first) {
                return Some(Mark { at: i, season: Some(season), first, last: first });
            }
        }
        // "Episode 5", "قسمت 5", "EP05" and "E05" leave the season to the folder. A year
        // behind it speaks for a film: "Episode 4 A New Something 1977".
        if (i > 0 || in_season) && (in_season || !year_after(i)) {
            if matches!(token.as_str(), "episode" | "ep" | "قسمت") {
                if let Some(first) = next.and_then(count_word) {
                    return Some(Mark { at: i, season: None, first, last: first });
                }
            }
            if let Some((first, tail)) = numbered(token).filter(|(_, tail)| tail.is_empty() || tail.starts_with(['-', 'v'])) {
                return Some(Mark { at: i, season: None, first, last: last_episode(tail, first) });
            }
        }
    }

    let bare = |t: &str| leading_number(t).filter(|(_, tail)| tail.is_empty() || (tail.starts_with('v') && number(&tail[1..]).is_some())).map(|(n, _)| n);
    // "[Group] Title - 05", also "[Group] Title S2 - 05"
    if group || in_season {
        for i in 1..tokens.len().saturating_sub(1) {
            let t = &tokens[i + 1];
            if tokens[i] == "-" && t.len() >= 2 && !is_year(t, max_year) {
                if let Some(first) = bare(t) {
                    let coded = tokens[i - 1].strip_prefix('s').and_then(number).filter(|_| i > 1);
                    return Some(Mark { at: if coded.is_some() { i - 1 } else { i }, season: coded, first, last: first });
                }
            }
        }
    }
    // "05", "05 - Name", "05. Name", "05-Name" in the folder of a season
    if in_season {
        if let Some((first, tail)) = tokens.first().and_then(|t| leading_number(t)) {
            if first < 1000 && (tail.is_empty() || tail.starts_with(['.', '-', 'v'])) {
                return Some(Mark { at: 0, season: None, first, last: last_episode(tail, first) });
            }
        }
    }
    None
}

/// Where a season pack's name stops being the title: "Show S01", "Show Season 1-9".
fn season_mark(tokens: &[String]) -> Option<usize> {
    (1..tokens.len()).find(|&i| {
        let parts: Vec<&str> = tokens[i].split('-').collect();
        let coded = parts[0].strip_prefix('s').is_some_and(|n| (1..=2).contains(&n.len()) && number(n).is_some())
            && parts[1..].iter().all(|p| number(p.trim_start_matches('s')).is_some());
        let spelled = matches!(tokens[i].as_str(), "season" | "seasons" | "فصل")
            && tokens.get(i + 1).is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()));
        coded || spelled
    })
}

/// "Season 2", "Season 1 (WEB)", "S02", "Staffel 2", "فصل دوم", "Specials"
fn season_folder(name: &str) -> Option<u32> {
    let tokens: Vec<String> = tokenize(name).iter().map(|t| t.to_lowercase()).collect();
    let first = tokens.first()?;
    if first == "specials" && tokens.len() == 1 {
        return Some(0);
    }
    for word in ["season", "series", "staffel", "saison", "temporada", "stagione", "sezon", "فصل"] {
        if first == word {
            return tokens.get(1).and_then(|t| count_word(t));
        }
        if let Some(n) = first.strip_prefix(word).and_then(|rest| number(rest.trim_matches(['.', '-']))) {
            return Some(n);
        }
    }
    let only_tags = tokens[1..].iter().all(|t| is_strict_tag(t) || is_soft_tag(t));
    first.strip_prefix('s').and_then(number).filter(|_| only_tags)
}

/// The season of a pack: "Dark S02 1080p", but not "Dark S01-S03".
fn pack_season(name: &str) -> Option<u32> {
    let tokens: Vec<String> = tokenize(name).iter().map(|t| t.to_lowercase()).collect();
    let at = season_mark(&tokens)?;
    tokens[at].strip_prefix('s').and_then(number).or_else(|| tokens.get(at + 1).and_then(|t| number(t)))
}

#[derive(Clone, Copy, PartialEq)]
enum Name {
    File { in_season: bool },
    Folder,
}

struct Read {
    parsed: Parsed,
    /// The episode was given without its season.
    season_open: bool,
}

fn parse_name(name: &str, max_year: u16, what: Name) -> Read {
    let mut words = tokenize(name);
    let mut tokens: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();

    let in_season = what == Name::File { in_season: true };
    let group = name.trim_start().starts_with('[') && what != Name::Folder;
    let mark = if what == Name::Folder { None } else { find_episode(&tokens, in_season, group, max_year) };
    // "2010 - Title"
    let mut led = None;
    if mark.is_none() && tokens.len() > 2 && is_year(&tokens[0], max_year) && tokens[1] == "-" && !tokens[2..].iter().any(|t| is_year(t, max_year)) {
        led = number(&tokens[0]).map(|y| y as u16);
        words.drain(..2);
        tokens.drain(..2);
    }
    let tag = tokens.iter().position(|t| is_strict_tag(t)).unwrap_or(tokens.len());
    let mut limit = mark.as_ref().map_or(tag, |m| tag.min(m.at));
    // A file without an episode is no season pack: "Open Season 3 (2010)" is a film.
    if what == Name::Folder || mark.is_some() {
        limit = limit.min(season_mark(&tokens).unwrap_or(usize::MAX));
    }

    // "2024 01 15" is a day, not the end of the title.
    let part = |i: usize, most: u32| tokens.get(i).is_some_and(|t| t.len() == 2 && number(t).is_some_and(|n| (1..=most).contains(&n)));
    let dated = |i: usize| part(i + 1, 12) && part(i + 2, 31);
    // The last plausible year wins, so "2001 A Space Odyssey 1968" is from 1968.
    // A year in first place is a title, as in "1917" or "2012".
    let persian = tokens[..limit].iter().any(|t| t.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)));
    let year = (1..limit).rev().find_map(|i| {
        if is_year(&tokens[i], max_year) && !dated(i) {
            return Some((i, number(&tokens[i])? as u16));
        }
        // A year of the Persian calendar, which begins in March.
        let own = number(&tokens[i]).filter(|n| persian && tokens[i].len() == 4 && (1300..=1430).contains(n))?;
        Some((i, own as u16 + 621))
    });

    let mut end = year.map_or(limit, |(i, _)| i);
    if year.is_none() && end < tokens.len() {
        // "Title Extended 1080p": trim soft tags sitting right before the end.
        while end > 1 && is_soft_tag(&tokens[end - 1]) {
            end -= 1;
        }
    }
    // "[S01E02] Title" names the episode first.
    let from = (group && mark.as_ref().is_some_and(|m| m.at == 0)) as usize;
    let end = if from == 1 { tag } else { end };
    let title = words[from.min(end)..end]
        .join(" ")
        .trim_matches([' ', '-', '–', ',', '.'])
        .to_string();

    Read {
        season_open: mark.as_ref().is_some_and(|m| m.season.is_none()),
        parsed: Parsed {
            title,
            year: year.map(|(_, y)| y).or(led),
            episode: mark.map(|m| Episode { season: m.season.unwrap_or(1), first: m.first, last: m.last }),
            resolution: tokens.iter().find_map(|t| resolution(t)),
            source: source(&tokens),
            hdr: hdr(&tokens),
        },
    }
}

/// The episode a name in a season's package speaks of, if the season does not
/// contradict: "Episode 02", "E02", "02 - Name".
pub fn episode_within(name: &str, season: u32) -> Option<Episode> {
    let read = parse_name(name, 2100, Name::File { in_season: true });
    let mut episode = read.parsed.episode?;
    if read.season_open {
        episode.season = season;
    }
    Some(episode)
}

/// Names that say nothing: the folder has to speak for the film.
fn is_generic(title: &str) -> bool {
    let plain = letters(title);
    plain.chars().filter(|c| c.is_alphabetic()).count() < 2
        || ["movie", "film", "video", "feature", "mainfeature", "main", "title", "untitled", "bdmv"].contains(&plain.as_str())
        || plain.starts_with("vts0")
}

/// Describes the video at `path`. `root` is the library folder it was found in;
/// folders above it say nothing about the video and are ignored.
pub fn parse(path: &Path, root: &Path, max_year: u16) -> Parsed {
    parse_beside(path, root, max_year, false)
}

/// The same. `alone` tells that no other video lies in the same folder.
pub fn parse_beside(path: &Path, root: &Path, max_year: u16, alone: bool) -> Parsed {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let folders: Vec<String> = path
        .parent()
        .and_then(|dir| dir.strip_prefix(root).ok())
        .map(|dir| dir.iter().rev().map(|c| c.to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    // The folder of a season, inside the show's own; or a pack that names both.
    let own = folders.first().and_then(|name| season_folder(name));
    let season = own.or_else(|| folders.first().and_then(|name| pack_season(name)));

    let read = parse_name(&stem, max_year, Name::File { in_season: season.is_some() });
    let mut parsed = read.parsed;
    if let (Some(episode), Some(season), true) = (&mut parsed.episode, season, read.season_open) {
        episode.season = season;
    }

    let named_folder = folders.iter().find(|name| season_folder(name).is_none());
    if let Some(name) = named_folder {
        let folder = parse_name(name, max_year, Name::Folder).parsed;
        if parsed.episode.is_some() {
            // Inside a season folder the show's own folder is the better name.
            if parsed.title.is_empty() || own.is_some() {
                parsed.title = folder.title;
                parsed.year = folder.year.or(parsed.year);
            }
        } else if parsed.year.is_none() && folder.year.is_some() {
            // "Title (2010)/movie.mkv", but not "Films 2019/Some title.mkv"
            let (file, dir) = (letters(&parsed.title), letters(&folder.title));
            let same = dir.len() >= 3 && file.len() >= 3 && (file.contains(&dir) || dir.contains(&file));
            let release = folder.resolution.is_some() || folder.source.is_some();
            let bracketed = folder.year.is_some_and(|y| name.contains(&format!("({y})")));
            // "1.mp4" is one of many in a folder of clips, unless it is the only one.
            let nothing = is_generic(&parsed.title) && (alone || !letters(&parsed.title).starts_with(|c: char| c.is_ascii_digit()));
            if nothing || same || release || (alone && bracketed) {
                parsed.title = folder.title;
                parsed.year = folder.year;
            }
        } else if !folder.title.is_empty() && (parsed.title.is_empty() || (alone && is_generic(&parsed.title) && parsed.title.starts_with(char::is_alphabetic))) {
            // "Harbour Walk/720p.WEB-DL.mkv"
            parsed.title = folder.title;
        }
        parsed.resolution = parsed.resolution.or(folder.resolution);
        parsed.source = parsed.source.or(folder.source);
        parsed.hdr = parsed.hdr.or(folder.hdr);
    }
    if parsed.title.is_empty() {
        // The library folder may be the show's own. A title is never left blank.
        let above = root.file_name().map(|n| parse_name(&n.to_string_lossy(), max_year, Name::Folder).parsed);
        match above.filter(|a| !a.title.is_empty() && parsed.episode.is_some()) {
            Some(above) => (parsed.title, parsed.year) = (above.title, parsed.year.or(above.year)),
            None => parsed.title = stem.trim().to_string(),
        }
    }
    parsed
}

fn letters(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Clips, courses and phone videos: nothing says they are a film or a series.
/// They are listed separately and never looked up online.
pub fn is_other(path: &Path, parsed: &Parsed) -> bool {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let camera = ["img_", "vid_", "dji_", "pxl_", "mvi_", "dsc_", "whatsapp ", "screen recording", "video_"].iter().any(|p| stem.starts_with(p));
    parsed.episode.is_none() && (camera || (parsed.year.is_none() && parsed.source.is_none() && parsed.hdr.is_none()))
}

/// Samples, trailers and bonus material stay out of the library.
pub fn is_extra(path: &Path, root: &Path) -> bool {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    // "._Name.mkv" is what a Mac leaves beside a file; there is no video in it.
    if stem.starts_with("._") || stem == "sample" || stem == "trailer" || ["-sample", ".sample", "- sample", "-trailer", ".trailer", "- trailer"].iter().any(|s| stem.ends_with(s)) {
        return true;
    }
    // There is a series called "Extras".
    let episode = parse_name(&stem, 2100, Name::File { in_season: false }).parsed.episode.is_some();
    path.parent().and_then(|dir| dir.strip_prefix(root).ok()).is_some_and(|dir| {
        dir.iter().any(|part| {
            let part = part.to_string_lossy().to_lowercase();
            (part == "extras" && !episode)
                || matches!(
                part.as_str(),
                "sample" | "samples" | "featurettes" | "trailers" | "behind the scenes" | "deleted scenes"
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(path: &str) -> Parsed {
        parse(Path::new(&format!("X:/lib/{path}")), Path::new("X:/lib"), 2027)
    }
    fn movie(path: &str) -> (String, Option<u16>) {
        let r = p(path);
        assert_eq!(r.episode, None, "{path} was read as an episode");
        (r.title, r.year)
    }
    fn show(path: &str) -> (String, u32, u32, u32) {
        let r = p(path);
        let e = r.episode.unwrap_or_else(|| panic!("{path} was not read as an episode"));
        (r.title, e.season, e.first, e.last)
    }

    #[test]
    fn movies() {
        assert_eq!(movie("The.Odyssey.2026.2160p.UHD.Blu-ray.Remux.HDR.HEVC.DTS-HD.MA.5.1-GRP.mkv"), ("The Odyssey".into(), Some(2026)));
        assert_eq!(movie("Arrival (2016).mkv"), ("Arrival".into(), Some(2016)));
        assert_eq!(movie("Mr. Nobody (2009).mkv"), ("Mr. Nobody".into(), Some(2009)));
        assert_eq!(movie("Heat 1080p BluRay x264.mkv"), ("Heat".into(), None));
        assert_eq!(movie("Heat.Remastered.1080p.mkv"), ("Heat".into(), None));
    }

    #[test]
    fn years_inside_titles() {
        assert_eq!(movie("2001.A.Space.Odyssey.1968.1080p.mkv"), ("2001 A Space Odyssey".into(), Some(1968)));
        assert_eq!(movie("1917.2019.1080p.mkv"), ("1917".into(), Some(2019)));
        assert_eq!(movie("Blade.Runner.2049.2017.2160p.mkv"), ("Blade Runner 2049".into(), Some(2017)));
        assert_eq!(movie("Blade Runner 2049.mkv"), ("Blade Runner 2049".into(), None));
        assert_eq!(movie("2012.mkv"), ("2012".into(), None));
    }

    #[test]
    fn tag_words_can_be_titles() {
        assert_eq!(movie("Charlottes.Web.2006.720p.mkv"), ("Charlottes Web".into(), Some(2006)));
        assert_eq!(movie("Unlimited (2013).mkv"), ("Unlimited".into(), Some(2013)));
    }

    #[test]
    fn quality() {
        let r = p("The.Odyssey.2026.2160p.UHD.Blu-ray.Remux.HDR.HEVC.DTS-HD.MA.5.1-GRP.mkv");
        assert_eq!((r.resolution, r.source, r.hdr), (Some("4K"), Some("Remux"), Some("HDR")));
        let r = p("Dune.2021.1080p.WEB-DL.DV.H265.mkv");
        assert_eq!((r.resolution, r.source, r.hdr), (Some("1080p"), Some("Web"), Some("Dolby Vision")));
    }

    #[test]
    fn episodes() {
        assert_eq!(show("Dark.S01E02.1080p.mkv"), ("Dark".into(), 1, 2, 2));
        assert_eq!(show("Dark.S01E02E03.mkv"), ("Dark".into(), 1, 2, 3));
        assert_eq!(show("Dark.S01E02-E04.mkv"), ("Dark".into(), 1, 2, 4));
        assert_eq!(show("Dark S01 E02.mkv"), ("Dark".into(), 1, 2, 2));
        assert_eq!(show("Dark 1x02.mkv"), ("Dark".into(), 1, 2, 2));
        assert_eq!(show("Dark - Season 1 Episode 2.mkv"), ("Dark".into(), 1, 2, 2));
        let r = p("Fargo.2014.S02E01.mkv");
        assert_eq!((r.title.as_str(), r.year), ("Fargo", Some(2014)));
    }

    #[test]
    fn episodes_named_by_folder() {
        assert_eq!(show("Dark (2017)/Season 2/S02E05.mkv"), ("Dark".into(), 2, 5, 5));
        assert_eq!(show("Dark/Season 2/05 - Name.mkv"), ("Dark".into(), 2, 5, 5));
        assert_eq!(show("Dark/Specials/S00E01.mkv"), ("Dark".into(), 0, 1, 1));
        assert_eq!(p("Dark (2017)/Season 2/S02E05.mkv").year, Some(2017));
    }

    #[test]
    fn persian_names() {
        assert_eq!(show("سریال من فصل ۲ قسمت ۱۰.mkv"), ("سریال من".into(), 2, 10, 10));
        assert_eq!(show("سریال من/فصل ۳/قسمت ها قسمت ۴.mkv"), ("سریال من".into(), 3, 4, 4));
        assert_eq!(show("سریال من/فصل دوم/قسمت ۵.mkv"), ("سریال من".into(), 2, 5, 5));
        assert_eq!(show("سریال من فصل اول قسمت سوم.mkv"), ("سریال من".into(), 1, 3, 3));
        assert_eq!(movie("فیلم من ۱۴۰۲.mkv"), ("فیلم من".into(), Some(2023)));
        assert_eq!(movie("فیلم من (2020).mkv"), ("فیلم من".into(), Some(2020)));
    }

    #[test]
    fn movie_named_by_folder() {
        assert_eq!(movie("Arrival (2016) 1080p/movie.mkv"), ("Arrival".into(), Some(2016)));
        assert_eq!(p("Arrival (2016) 1080p/movie.mkv").resolution, Some("1080p"));
    }

    #[test]
    fn a_folder_of_many_films_names_none_of_them() {
        assert_eq!(movie("Movies 2019/Lantern Road.mkv").0, "Lantern Road");
        assert_eq!(movie("Python Course 2023/01 Hello.mkv").0, "01 Hello");
        assert_eq!(movie("Holiday 2018/IMG_0001.mp4").0, "IMG 0001");
        assert_eq!((movie("Holiday 2018/1.mp4").0, movie("Holiday 2018/2.mp4").0), ("1".into(), "2".into()));
        assert_eq!((movie("Harbour Walk/720p.WEB-DL.mkv").0, movie("Harbour Trip/BluRay.mkv").0), ("Harbour Walk".into(), "Harbour Trip".into()));
        assert_eq!(movie("Heat (1995)/heat.mkv"), ("Heat".into(), Some(1995)));
        assert_eq!(movie("Heat.1995.1080p.BluRay.x264-MOTH/moth-ht.mkv"), ("Heat".into(), Some(1995)));
        let alone = |path: &str, alone| parse_beside(Path::new(&format!("X:/lib/{path}")), Path::new("X:/lib"), 2027, alone).title;
        assert_eq!((alone("Heat (1995)/disc one.mkv", true), alone("Heat (1995)/disc one.mkv", false)), ("Heat".into(), "disc one".into()));
    }

    #[test]
    fn a_day_is_not_a_year() {
        assert_eq!(movie("Daily.Show.2024.01.15.Some.Guest.1080p.WEB.mkv"), ("Daily Show 2024 01 15 Some Guest".into(), None));
        assert_eq!(movie("2010 - Inception.mkv"), ("Inception".into(), Some(2010)));
    }

    #[test]
    fn many_ways_to_name_an_episode() {
        for name in ["Dark.S02E05v2.mkv", "Dark S02E05-Name.mkv", "Dark.S02E05-1080p.mkv", "Dark S02EP05.mkv", "Dark S02 - E05.mkv", "[S02E05] Dark.mkv", "Dark S02.E05.mkv"] {
            let (_, season, first, last) = show(name);
            assert_eq!((season, first, last), (2, 5, 5), "{name}");
        }
        for name in ["Dark.S02E05-S02E06.mkv", "Dark 2x05-06.mkv", "Dark.S02E05-06.mkv"] {
            assert_eq!(show(name), ("Dark".into(), 2, 5, 6), "{name}");
        }
        for name in ["Episode 5", "E05", "EP05", "05. Name", "05-Name", "Dark - 05", "Dark Episode 5", "قسمت ۵", "05"] {
            assert_eq!(show(&format!("Dark/Season 2/{name}.mkv")), ("Dark".into(), 2, 5, 5), "{name}");
        }
        assert_eq!(show("[S02E05] Dark.mkv").0, "Dark");
        assert_eq!(show("Dark S02 1080p/05 - Name.mkv"), ("Dark".into(), 2, 5, 5));
        assert_eq!(show("[Group] Dark Harbour - 05 [1080p].mkv"), ("Dark Harbour".into(), 1, 5, 5));
        assert_eq!(show("[Group] Dark Harbour S2 - 05v2 (720p).mkv"), ("Dark Harbour".into(), 2, 5, 5));
        assert_eq!(show("Dark EP05.mkv"), ("Dark".into(), 1, 5, 5));
        assert_eq!(episode_within("Episode 02", 3).map(|e| (e.season, e.first)), Some((3, 2)));
    }

    #[test]
    fn films_that_look_like_episodes() {
        assert_eq!(movie("10x10 (2018).mkv"), ("10x10".into(), Some(2018)));
        assert_eq!(movie("Heat 1995 16x9.mkv"), ("Heat".into(), Some(1995)));
        assert_eq!(movie("Star.Harbour.Episode.4.A.New.Light.1977.mkv").1, Some(1977));
        assert_eq!(movie("Open.Season.3.2010.mkv"), ("Open Season 3".into(), Some(2010)));
        assert_eq!(movie("[REC] (2007).mkv"), ("REC".into(), Some(2007)));
    }

    #[test]
    fn every_show_keeps_its_own_name() {
        for folder in ["Season 1 (WEB)", "Season 1 1080p", "Staffel 1", "Saison 1", "Temporada 1", "S01"] {
            assert_eq!(show(&format!("Alpha/{folder}/S01E01.mkv")), ("Alpha".into(), 1, 1, 1), "{folder}");
        }
        let own = parse(Path::new("X:/Alpha/Season 1/S01E01.mkv"), Path::new("X:/Alpha"), 2027);
        assert_eq!(own.title, "Alpha");
        assert_eq!(movie("1080p.mkv").0, "1080p");
        let root = Path::new("X:/lib");
        assert!(!is_extra(Path::new("X:/lib/Extras/Season 1/Extras.S01E01.mkv"), root));
        assert!(is_extra(Path::new("X:/lib/Heat (1995)/Extras/Making of.mkv"), root));
        assert!(is_extra(Path::new("X:/lib/._Heat (1995).mkv"), root) && is_extra(Path::new("X:/lib/Heat (1995) - Sample.mkv"), root));
    }

    #[test]
    fn resolution_is_not_an_episode() {
        assert_eq!(movie("Heat 1920x1080.mkv").0, "Heat 1920x1080");
    }

    #[test]
    fn extras_are_skipped() {
        let root = Path::new("X:/lib");
        assert!(is_extra(Path::new("X:/lib/Heat (1995)/Sample/heat.mkv"), root));
        assert!(is_extra(Path::new("X:/lib/heat-sample.mkv"), root));
        assert!(!is_extra(Path::new("X:/lib/Sample People (2000).mkv"), root));
    }

    #[test]
    fn season_packs_do_not_change_the_title() {
        assert_eq!(show("Dark S01/S01E01 - Name.mkv").0, "Dark");
        assert_eq!(show("Dark.S02.MULTi.2160p/Dark.S02E01.mkv").0, "Dark");
        assert_eq!(show("Dark (2017) Season 1-3 S01-S03 (1080p)/Season 1 (WEB)/Dark (2017) - S01E01.mkv").0, "Dark");
        assert_eq!(movie("Apollo 13 1995 1080p.mkv"), ("Apollo 13".into(), Some(1995)));
    }

    #[test]
    fn clips_are_not_films() {
        let other = |name: &str| is_other(Path::new(name), &p(name));
        assert!(other("01 Introduction.mp4"));
        assert!(other("IMG_1997_3.mp4"));
        assert!(other("My clip 1080p.mp4"));
        assert!(!other("Heat (1995).mkv"));
        assert!(!other("Heat.1080p.BluRay.mkv"));
        assert!(!other("Dark.S01E01.mkv"));
    }
}
