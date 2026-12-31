//! Fetches titles, artwork paths, genres, cast and episodes from TMDB.
//!
//! The user supplies their own TMDB key. Only the title and year read from a
//! file name are ever sent, never a path.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

const API: &str = "https://api.themoviedb.org/3";
const CAST: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// TMDB refused the key. Nothing else will work until it is replaced.
    BadKey,
    /// TMDB could not be reached. Titles stay pending and are tried again later.
    Offline(String),
    NotFound,
    Other(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::BadKey => write!(f, "TMDB did not accept the API key"),
            Fail::Offline(e) => write!(f, "TMDB could not be reached: {e}"),
            Fail::NotFound => write!(f, "TMDB has no such title"),
            Fail::Other(e) => write!(f, "{e}"),
        }
    }
}

type Result<T> = std::result::Result<T, Fail>;

/// Decides whether a run over many titles goes on after a failure. One title
/// that a service stumbles over must not hold up all the others.
#[derive(Default)]
struct Patience {
    unreachable: u8,
    /// What to report at the end, although the run went on.
    pub problem: Option<Fail>,
}

impl Patience {
    pub fn success(&mut self) {
        self.unreachable = 0;
    }

    /// `Err` when it makes no sense to go on.
    pub fn failure(&mut self, fail: Fail) -> Result<()> {
        match fail {
            Fail::BadKey => return Err(fail),
            Fail::Offline(_) if self.unreachable > 0 => return Err(fail),
            Fail::Offline(_) => self.unreachable += 1,
            _ => self.unreachable = 0,
        }
        self.problem.get_or_insert(fail);
        Ok(())
    }
}

/// For requests that carry a key: it is never passed on, neither as the referer
/// nor by following a redirect to another host.
pub(crate) fn client(timeout: u64) -> reqwest::blocking::ClientBuilder {
    let stay = reqwest::redirect::Policy::custom(|next| {
        let same = next.previous().first().is_some_and(|from| from.origin() == next.url().origin());
        if same && next.previous().len() < 6 { next.follow() } else { next.stop() }
    });
    // The default client follows the Windows proxy settings.
    let builder = reqwest::blocking::Client::builder();
    // Android keeps its certificates where only Java finds them.
    #[cfg(target_os = "android")]
    let builder = builder.tls_certs_only(crate::certificates());
    builder
        .referer(false)
        .redirect(stay)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(timeout))
}

fn db<E: std::fmt::Display>(e: E) -> Fail {
    Fail::Other(format!("library database: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Movie,
    Show,
}

impl Kind {
    fn path(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Show => "tv",
        }
    }
}

/// One search result, also shown to the user in "Fix match".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: String,
    pub year: Option<u16>,
    pub poster: Option<String>,
    /// How many people rated it: a measure of how well known it is.
    pub votes: i64,
}

pub struct Tmdb {
    http: reqwest::blocking::Client,
    base: String,
    key: String,
}

impl Tmdb {
    pub fn new(key: &str) -> Result<Self> {
        Self::at(API, key)
    }

    fn at(base: &str, key: &str) -> Result<Self> {
        let http = client(25).build().map_err(|e| Fail::Other(e.to_string()))?;
        Ok(Tmdb { http, base: base.into(), key: key.trim().into() })
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let mut wait = Duration::ZERO;
        let mut last = String::new();
        let (mut failures, mut slowed) = (0, 0);
        while failures < 3 && slowed < 6 {
            std::thread::sleep(wait);
            wait = Duration::from_millis(500 * 3u64.pow(failures));
            // Counted as a failure unless the answer says otherwise.
            failures += 1;
            let mut request = self.http.get(format!("{}{path}", self.base)).query(query);
            // TMDB hands out two kinds of credentials: a long token and a short key.
            request = if self.key.contains('.') {
                request.bearer_auth(&self.key)
            } else {
                request.query(&[("api_key", &self.key)])
            };
            let response = match request.send() {
                Ok(response) => response,
                Err(e) => {
                    last = explain(e, &self.base);
                    continue;
                }
            };
            match response.status().as_u16() {
                200 => return response.json().map_err(|e| Fail::Other(e.without_url().to_string())),
                401 | 403 => return Err(Fail::BadKey),
                404 => return Err(Fail::NotFound),
                429 => {
                    if let Some(seconds) = response
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                    {
                        wait = Duration::from_secs(seconds.clamp(1, 20));
                    }
                    // Asked to slow down: normal in a large library.
                    failures -= 1;
                    slowed += 1;
                    last = "too many requests".into();
                }
                status @ 500..=599 => last = format!("server error {status}"),
                status => return Err(Fail::Other(format!("TMDB answered with status {status}"))),
            }
        }
        Err(Fail::Offline(last))
    }

    /// Makes the cheapest request there is, to see whether the key works.
    pub fn check(&self) -> Result<()> {
        self.get("/configuration", &[]).map(|_| ())
    }

    pub fn search(&self, kind: Kind, title: &str, year: Option<u16>) -> Result<Vec<Candidate>> {
        let mut query = vec![("query", title.to_string()), ("include_adult", "false".into())];
        if let Some(year) = year {
            let name = if kind == Kind::Movie { "year" } else { "first_air_date_year" };
            query.push((name, year.to_string()));
        }
        let reply = self.get(&format!("/search/{}", kind.path()), &query)?;
        if !reply["results"].is_array() {
            return Err(Fail::Other("TMDB sent an answer that could not be read".into()));
        }
        Ok(list(&reply["results"]).filter_map(candidate).collect())
    }

    /// Finds the title a file name refers to, or None when it is not clear.
    fn find(&self, kind: Kind, title: &str, year: Option<u16>) -> Result<Option<i64>> {
        let results = self.search(kind, title, year)?;
        if let Some(id) = choose(&results, title, year) {
            return Ok(Some(id));
        }
        if year.is_none() {
            return Ok(None);
        }
        // Release years are often one off between a file name and TMDB.
        Ok(choose(&self.search(kind, title, None)?, title, year))
    }

    fn details(&self, kind: Kind, id: i64) -> Result<Value> {
        let details = self.get(
            &format!("/{}/{id}", kind.path()),
            &[
                ("append_to_response", "credits,images".into()),
                ("include_image_language", "en,null".into()),
            ],
        )?;
        if details["id"].as_i64() != Some(id) {
            return Err(Fail::Other("TMDB sent an answer that could not be read".into()));
        }
        Ok(details)
    }
}

/// Says why a request failed, in words that help. The address is left out,
/// because it may hold the key.
pub(crate) fn explain(error: reqwest::Error, base: &str) -> String {
    use std::net::{IpAddr, ToSocketAddrs};
    let host = reqwest::Url::parse(base).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    if error.is_connect() || error.is_timeout() {
        let local = |ip: IpAddr| match ip {
            IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_unspecified(),
            IpAddr::V6(ip) => ip.is_loopback() || ip.is_unspecified(),
        };
        match (host.as_str(), 443).to_socket_addrs() {
            Err(_) => return format!("the name {host} could not be looked up. Check the internet connection"),
            Ok(found) if found.clone().any(|a| local(a.ip())) => {
                return format!("this network sends {host} to a different address. Try another DNS server or a VPN");
            }
            Ok(_) if error.is_timeout() => return "it did not answer in time".into(),
            Ok(_) => {}
        }
    }
    // The outer error only says "error sending request"; the reason is further in.
    let error = error.without_url();
    let mut inner: &dyn std::error::Error = &error;
    while let Some(next) = inner.source() {
        inner = next;
    }
    inner.to_string()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty())
}

/// Movies use `title` and `release_date`; shows use `name` and `first_air_date`.
fn either<'a>(value: &'a Value, movie: &str, show: &str) -> Option<&'a str> {
    text(&value[movie]).or_else(|| text(&value[show]))
}

fn year_of(date: Option<&str>) -> Option<u16> {
    date?.get(..4)?.parse().ok()
}

fn candidate(value: &Value) -> Option<Candidate> {
    Some(Candidate {
        tmdb_id: value["id"].as_i64()?,
        title: either(value, "title", "name")?.into(),
        original_title: either(value, "original_title", "original_name").unwrap_or_default().into(),
        year: year_of(either(value, "release_date", "first_air_date")),
        poster: text(&value["poster_path"]).map(str::to_string),
        votes: value["vote_count"].as_i64().unwrap_or(0),
    })
}

/// File names seldom carry accents: "Amelie" and "Amélie" are the same word.
/// Persian letters are also typed in their Arabic forms.
pub(crate) fn folded(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.to_lowercase().chars() {
        let plain = match c {
            '\u{300}'..='\u{36f}' => "",
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => "a",
            'æ' => "ae",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'ď' | 'đ' | 'ð' => "d",
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'ĥ' | 'ħ' => "h",
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
            'ĵ' => "j",
            'ķ' => "k",
            'ĺ' | 'ļ' | 'ľ' | 'ł' => "l",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
            'œ' => "oe",
            'ŕ' | 'ŗ' | 'ř' => "r",
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
            'ß' => "ss",
            'ţ' | 'ť' | 'ț' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
            'ŵ' => "w",
            'ý' | 'ÿ' | 'ŷ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            'ي' | 'ى' => "ی",
            'ك' => "ک",
            other => {
                out.push(other);
                continue;
            }
        };
        out.push_str(plain);
    }
    out
}

pub(crate) fn words(s: &str) -> Vec<String> {
    folded(s)
        .replace('&', " and ")
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// 1.0 for the same words, falling towards 0.0 as fewer are shared.
fn similarity(a: &str, b: &str) -> f64 {
    compare(words(a), words(b))
}

/// The same, unless only small words agree: "The Dark Harbour" is not "The Dark Garden".
fn likeness(a: &str, b: &str) -> f64 {
    let telling = |s| -> Vec<String> { words(s).into_iter().filter(|w| !matches!(w.as_str(), "the" | "a" | "an" | "of" | "and" | "in" | "to")).collect() };
    let (short_a, short_b) = (telling(a), telling(b));
    if short_a.is_empty() || short_b.is_empty() {
        return similarity(a, b);
    }
    similarity(a, b).min(compare(short_a, short_b))
}

fn compare(a: Vec<String>, mut b: Vec<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a.concat() == b.concat() {
        return 1.0;
    }
    let total = a.len() + b.len();
    let mut shared = 0;
    for word in &a {
        if let Some(i) = b.iter().position(|w| w == word) {
            b.swap_remove(i);
            shared += 1;
        }
    }
    2.0 * shared as f64 / total as f64
}

/// Picks a result only when it is convincing. A wrong poster is worse than an
/// entry in the "Unmatched" list, which the user can fix.
fn choose(results: &[Candidate], title: &str, year: Option<u16>) -> Option<i64> {
    let foreign_script = !title.chars().any(|c| c.is_ascii_alphanumeric());
    let mut best: Option<(f64, i64)> = None;
    for (rank, c) in results.iter().enumerate() {
        let mut score = likeness(title, &c.title).max(likeness(title, &c.original_title));
        // TMDB answers a Persian search with English titles, so words cannot be
        // compared. Its first result is trusted if the year agrees as well.
        if foreign_script && rank == 0 {
            score = score.max(0.6);
        }
        score += match (year, c.year) {
            (Some(a), Some(b)) => match a.abs_diff(b) {
                0 => 0.3,
                // A festival year in the file name and a cinema year on TMDB, or the reverse.
                1 => 0.22,
                _ => -0.4,
            },
            _ => 0.0,
        };
        // Settles between films of the same name: a well-known one from the next
        // year is likelier than one that almost nobody has seen.
        if score >= 0.88 {
            score += (0.05 * ((1 + c.votes.max(0)) as f64).log10()).min(0.18);
        }
        // Strictly greater: on a tie TMDB's own order (popularity) decides.
        if score >= 0.88 && best.is_none_or(|(top, _)| score > top) {
            best = Some((score, c.tmdb_id));
        }
    }
    best.map(|(_, id)| id)
}

fn save_title(conn: &Connection, title_id: i64, state: &str, d: &Value) -> Result<()> {
    let tx = crate::library::begin(conn).map_err(db)?;
    let collection = &d["belongs_to_collection"];
    let collection_id = collection["id"].as_i64();
    if let (Some(id), Some(name)) = (collection_id, text(&collection["name"])) {
        tx.execute(
            "INSERT INTO collections (id, name, poster, backdrop) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET name = ?2, poster = ?3, backdrop = ?4",
            params![id, name, text(&collection["poster_path"]), text(&collection["backdrop_path"])],
        )
        .map_err(db)?;
    }
    let released = either(d, "release_date", "first_air_date");
    let runtime = d["runtime"].as_i64().or_else(|| d["episode_run_time"][0].as_i64()).filter(|m| *m > 0);
    tx.execute(
        "UPDATE titles SET state = ?2, tmdb_id = ?3, title = coalesce(?4, title), original_title = ?5,
            year = coalesce(?6, year), overview = ?7, tagline = ?8, rating = ?9, runtime = ?10,
            released = ?11, poster = ?12, backdrop = ?13, logo = ?14, collection_id = ?15
         WHERE id = ?1",
        params![
            title_id,
            state,
            d["id"].as_i64(),
            either(d, "title", "name"),
            either(d, "original_title", "original_name"),
            year_of(released),
            text(&d["overview"]),
            text(&d["tagline"]),
            d["vote_average"].as_f64().filter(|r| *r > 0.0),
            runtime,
            released,
            text(&d["poster_path"]),
            text(&d["backdrop_path"]),
            list(&d["images"]["logos"]).find_map(|l| text(&l["file_path"])),
            collection_id,
        ],
    )
    .map_err(db)?;

    tx.execute("DELETE FROM genres WHERE title_id = ?1", [title_id]).map_err(db)?;
    for name in list(&d["genres"]).filter_map(|g| text(&g["name"])) {
        tx.execute("INSERT OR IGNORE INTO genres VALUES (?1, ?2)", params![title_id, name]).map_err(db)?;
    }
    tx.execute("DELETE FROM people WHERE title_id = ?1", [title_id]).map_err(db)?;
    let crew = list(&d["credits"]["crew"])
        .filter(|p| p["job"] == "Director")
        .chain(list(&d["created_by"]))
        .map(|p| (p, Some(text(&p["job"]).unwrap_or("Creator"))));
    let cast = list(&d["credits"]["cast"]).take(CAST).map(|p| (p, text(&p["character"])));
    for (position, (person, role)) in crew.chain(cast).enumerate() {
        let Some(name) = text(&person["name"]) else { continue };
        tx.execute(
            "INSERT INTO people (title_id, position, name, role, photo) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![title_id, position as i64, name, role, text(&person["profile_path"])],
        )
        .map_err(db)?;
    }
    tx.commit().map_err(db)
}

/// Seasons that have files but no episode names yet.
fn seasons_to_fetch(conn: &Connection, title_id: i64) -> Result<Vec<i64>> {
    conn.prepare(
        "SELECT DISTINCT season FROM files f WHERE title_id = ?1 AND season IS NOT NULL AND NOT EXISTS
            (SELECT 1 FROM episodes e WHERE e.title_id = f.title_id AND e.season = f.season AND e.number = f.first_episode)
         ORDER BY season",
    )
    .and_then(|mut q| q.query_map([title_id], |r| r.get(0))?.collect())
    .map_err(db)
}

fn fetch_seasons(conn: &Connection, tmdb: &Tmdb, title_id: i64, tmdb_id: i64) -> Result<()> {
    for season in seasons_to_fetch(conn, title_id)? {
        let reply = match tmdb.get(&format!("/tv/{tmdb_id}/season/{season}"), &[]) {
            Ok(reply) => reply,
            // Specials and brand-new seasons are often missing; the files still play.
            Err(Fail::NotFound) => continue,
            Err(e) => return Err(e),
        };
        let tx = crate::library::begin(conn).map_err(db)?;
        for e in list(&reply["episodes"]) {
            let Some(number) = e["episode_number"].as_i64() else { continue };
            tx.execute(
                "INSERT OR REPLACE INTO episodes (title_id, season, number, name, overview, still, aired, runtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    title_id, season, number, text(&e["name"]), text(&e["overview"]),
                    text(&e["still_path"]), text(&e["air_date"]), e["runtime"].as_i64()
                ],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)?;
    }
    Ok(())
}

fn kind_of(name: &str) -> Kind {
    if name == "show" { Kind::Show } else { Kind::Movie }
}

/// Fills in everything still missing. `progress` gets (done, total) after each
/// title. Stops early, keeping what it has, if TMDB is unreachable or refuses the key.
pub fn enrich(conn: &Connection, tmdb: &Tmdb, mut progress: impl FnMut(usize, usize) -> bool) -> Result<()> {
    let pending: Vec<(i64, String, String, Option<u16>)> = conn
        .prepare("SELECT id, kind, title, year FROM titles WHERE state = 'pending' ORDER BY added_at DESC, id")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect())
        .map_err(db)?;
    let total = pending.len();
    let mut patience = Patience::default();
    // Meanwhile the user may have chosen a match, or removed the folder.
    // Then nothing more is asked about the title, or changed.
    let waiting = |id: i64| -> Result<bool> {
        conn.query_row("SELECT EXISTS (SELECT 1 FROM titles WHERE id = ?1 AND state = 'pending')", [id], |r| r.get(0)).map_err(db)
    };
    for (done, (id, kind, title, year)) in pending.into_iter().enumerate() {
        let kind = kind_of(&kind);
        let look = || -> Result<Option<Value>> {
            if words(&title).is_empty() {
                return Ok(None);
            }
            match tmdb.find(kind, &title, year)? {
                Some(tmdb_id) if waiting(id)? => match tmdb.details(kind, tmdb_id) {
                    Err(Fail::NotFound) => Ok(None),
                    other => other.map(Some),
                },
                _ => Ok(None),
            }
        };
        if waiting(id)? {
            match look() {
                Ok(found) => {
                    patience.success();
                    match found {
                        _ if !waiting(id)? => {}
                        Some(details) => {
                            save_title(conn, id, "matched", &details)?;
                            // A second version, named a little differently, belongs to the first.
                            for twin in twins(conn, id)?.into_iter().take(1) {
                                join(conn, twin, id)?;
                            }
                        }
                        None => {
                            conn.execute("UPDATE titles SET state = 'unmatched' WHERE id = ?1 AND state = 'pending'", [id]).map_err(db)?;
                        }
                    }
                }
                Err(e) => patience.failure(e)?,
            }
        }
        if !progress(done + 1, total) {
            return Ok(()); // asked to make way; the rest stays pending
        }
    }

    // Also covers new episodes of a show that was matched earlier.
    let shows: Vec<(i64, i64)> = conn
        .prepare("SELECT id, tmdb_id FROM titles WHERE kind = 'show' AND tmdb_id IS NOT NULL")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(db)?;
    for (id, tmdb_id) in shows {
        match fetch_seasons(conn, tmdb, id, tmdb_id) {
            Ok(()) => patience.success(),
            Err(e) => patience.failure(e)?,
        }
    }
    patience.problem.map_or(Ok(()), Err)
}

/// Other titles that turned out to be the same film or series, the oldest first.
fn twins(conn: &Connection, id: i64) -> Result<Vec<i64>> {
    conn.prepare("SELECT o.id FROM titles t JOIN titles o ON o.kind = t.kind AND o.tmdb_id = t.tmdb_id AND o.id <> t.id WHERE t.id = ?1 ORDER BY o.id")
        .and_then(|mut q| q.query_map([id], |r| r.get(0))?.collect())
        .map_err(db)
}

/// Gives all videos of `other` to `keep`.
fn join(conn: &Connection, keep: i64, other: i64) -> Result<()> {
    let tx = crate::library::begin(conn).map_err(db)?;
    tx.execute("UPDATE files SET title_id = ?1 WHERE title_id = ?2", [keep, other]).map_err(db)?;
    tx.execute("DELETE FROM titles WHERE id = ?1", [other]).map_err(db)?;
    tx.commit().map_err(db)
}

/// The user's own choice from "Fix match". Later scans never override it.
pub fn fix_match(conn: &Connection, tmdb: &Tmdb, title_id: i64, tmdb_id: i64) -> Result<()> {
    let kind: String = conn
        .query_row("SELECT kind FROM titles WHERE id = ?1", [title_id], |r| r.get(0))
        .optional()
        .map_err(db)?
        .ok_or(Fail::NotFound)?;
    let kind = kind_of(&kind);
    save_title(conn, title_id, "fixed", &tmdb.details(kind, tmdb_id)?)?;
    for twin in twins(conn, title_id)? {
        join(conn, title_id, twin)?;
    }
    if kind == Kind::Show {
        conn.execute("DELETE FROM episodes WHERE title_id = ?1", [title_id]).map_err(db)?;
        fetch_seasons(conn, tmdb, title_id, tmdb_id)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod testing {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Answers each request from a table of (path prefix, status, body).
    pub fn server(routes: Vec<(&'static str, u16, &'static str)>) -> String {
        #[cfg(binge_tv)]
        crate::encryption();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let path = first.split(' ').nth(1).unwrap_or_default();
                let (status, body) =
                    routes.iter().find(|r| path.starts_with(r.0)).map_or((404, "{}"), |r| (r.1, r.2));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::server;

    fn c(id: i64, title: &str, year: u16) -> Candidate {
        Candidate { tmdb_id: id, title: title.into(), original_title: String::new(), year: Some(year), poster: None, votes: 0 }
    }

    #[test]
    fn picks_the_right_year() {
        let results = [c(1, "Lantern Road", 2021), c(2, "Lantern Road", 1984)];
        assert_eq!(choose(&results, "Lantern Road", Some(1984)), Some(2));
        assert_eq!(choose(&results, "Lantern Road", Some(1983)), Some(2));
        assert_eq!(choose(&results, "Lantern Road", None), Some(1));
    }

    #[test]
    fn prefers_the_known_film_among_namesakes() {
        let with = |id, year, votes| Candidate { votes, ..c(id, "Garden", year) };
        // The famous one came to cinemas a year later than the file name says.
        assert_eq!(choose(&[with(1, 2024, 1), with(2, 2025, 900)], "Garden", Some(2024)), Some(2));
        // Being famous does not make up for a wrong year or a wrong name.
        assert_eq!(choose(&[with(1, 2024, 1), with(2, 2010, 90000)], "Garden", Some(2024)), Some(1));
        assert_eq!(choose(&[with(1, 2024, 400), with(2, 2025, 500)], "Garden", Some(2024)), Some(1));
        assert_eq!(choose(&[Candidate { votes: 90000, ..c(3, "Harbour", 2024) }], "Garden", Some(2024)), None);
    }

    #[test]
    fn refuses_to_guess() {
        assert_eq!(choose(&[c(1, "Lantern Road", 2021)], "Lantern Road", Some(1990)), None);
        assert_eq!(choose(&[c(1, "Harbour Lights", 2021)], "Lantern Road", Some(2021)), None);
        assert_eq!(choose(&[], "Lantern Road", None), None);
    }

    #[test]
    fn ignores_punctuation() {
        assert_eq!(choose(&[c(1, "Fox & Owl: Night's End", 2010)], "Fox and Owl Nights End", Some(2010)), Some(1));
    }

    #[test]
    fn persian_titles_need_a_matching_year() {
        let results = [c(1, "The Lantern", 2016), c(2, "Other", 2016)];
        assert_eq!(choose(&results, "فانوس", Some(2016)), Some(1));
        assert_eq!(choose(&results, "فانوس", None), None);
    }

    fn library() -> Connection {
        let conn = crate::library::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, 'X:/lib', 0);
             INSERT INTO titles (id, kind, name_key, title, year, added_at) VALUES
                (1, 'movie', 'lanternroad', 'Lantern Road', 1984, 0),
                (2, 'show', 'tidehouse', 'Tide House', NULL, 0),
                (3, 'movie', 'homevideo', 'home video', NULL, 0);
             INSERT INTO files (source_id, title_id, path, size, modified, season, first_episode, last_episode, added_at)
                VALUES (1, 2, 'X:/lib/t.mkv', 1, 1, 1, 2, 2, 0);",
        )
        .unwrap();
        conn
    }

    const MOVIE: &str = r#"{"id":7,"title":"Lantern Road","release_date":"1984-05-01","overview":"Made up for this test.",
        "vote_average":7.5,"runtime":101,"poster_path":"/p.jpg","genres":[{"name":"Drama"},{"name":"Mystery"}],
        "belongs_to_collection":{"id":70,"name":"Lantern Collection"},
        "credits":{"cast":[{"name":"A. Actor","character":"Keeper"}],"crew":[{"name":"D. Director","job":"Director"},{"name":"E","job":"Editor"}]},
        "images":{"logos":[{"file_path":"/l.png"}]}}"#;

    #[test]
    fn fills_the_library() {
        let base = server(vec![
            ("/search/movie?query=Lantern", 200, r#"{"results":[{"id":7,"title":"Lantern Road","release_date":"1984-05-01"}]}"#),
            ("/search/movie", 200, r#"{"results":[]}"#),
            ("/search/tv", 200, r#"{"results":[{"id":9,"name":"Tide House","first_air_date":"2019-01-01"}]}"#),
            ("/movie/7", 200, MOVIE),
            ("/tv/9/season/1", 200, r#"{"episodes":[{"episode_number":1,"name":"One"},{"episode_number":2,"name":"Two"}]}"#),
            ("/tv/9", 200, r#"{"id":9,"name":"Tide House","first_air_date":"2019-01-01","episode_run_time":[]}"#),
        ]);
        let conn = library();
        let mut steps = Vec::new();
        enrich(&conn, &Tmdb::at(&base, "k").unwrap(), |done, total| {
            steps.push((done, total));
            true
        }).unwrap();
        assert_eq!(steps, [(1, 3), (2, 3), (3, 3)]);

        let one = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(one("SELECT group_concat(state) FROM (SELECT state FROM titles ORDER BY id)"), "matched,matched,unmatched");
        assert_eq!(one("SELECT group_concat(name) FROM genres WHERE title_id = 1"), "Drama,Mystery");
        assert_eq!(one("SELECT name FROM collections"), "Lantern Collection");
        assert_eq!(one("SELECT group_concat(name || '=' || role) FROM people"), "D. Director=Director,A. Actor=Keeper");
        assert_eq!(one("SELECT name FROM episodes WHERE number = 2"), "Two");
        assert_eq!(one("SELECT title || year FROM titles WHERE id = 2"), "Tide House2019");
    }

    #[test]
    fn a_refused_key_stops_and_leaves_titles_pending() {
        let base = server(vec![("/", 401, "{}")]);
        let conn = library();
        assert_eq!(enrich(&conn, &Tmdb::at(&base, "k").unwrap(), |_, _| true), Err(Fail::BadKey));
        let pending: i64 = conn.query_row("SELECT count(*) FROM titles WHERE state = 'pending'", [], |r| r.get(0)).unwrap();
        assert_eq!(pending, 3);
    }

    #[test]
    fn a_manual_fix_is_kept() {
        let base = server(vec![("/movie/7", 200, MOVIE)]);
        let conn = library();
        fix_match(&conn, &Tmdb::at(&base, "k").unwrap(), 3, 7).unwrap();
        let state: String = conn.query_row("SELECT state FROM titles WHERE id = 3", [], |r| r.get(0)).unwrap();
        assert_eq!(state, "fixed");
    }

    #[test]
    fn accents_and_small_words() {
        assert_eq!(choose(&[c(1, "Amélie", 2001)], "Amelie", Some(2001)), Some(1));
        assert_eq!(choose(&[c(1, "Shōgun", 2024)], "Shogun", Some(2024)), Some(1));
        assert_eq!(choose(&[c(1, "Les Misérables", 2012)], "Les Miserables", Some(2012)), Some(1));
        assert_eq!(choose(&[c(1, "The Dark Garden", 2016)], "The Dark Harbour", Some(2016)), None);
        assert_eq!(choose(&[c(1, "The Of", 2016)], "The Of", Some(2016)), Some(1));
    }

    fn three_titles() -> Connection {
        let conn = crate::library::open_in_memory().unwrap();
        conn.execute_batch("INSERT INTO titles (id, kind, name_key, title, added_at) VALUES (1, 'movie', 'a', 'Alpha', 9), (2, 'movie', 'b', 'Beta', 8), (3, 'movie', 'c', 'Gamma', 7), (4, 'show', 'd', '', 6);").unwrap();
        conn
    }
    const ANY: &str = r#"{"results":[{"id":5,"title":"Alpha"},{"id":6,"title":"Beta"},{"id":7,"title":"Gamma"}]}"#;

    #[test]
    fn one_bad_title_does_not_stop_the_others() {
        let base = server(vec![("/search", 200, ANY), ("/movie/5", 404, "{}"), ("/movie/6", 200, "null"), ("/movie/7", 200, r#"{"id":7,"title":"Gamma"}"#)]);
        let conn = three_titles();
        assert!(enrich(&conn, &Tmdb::at(&base, "k").unwrap(), |_, _| true).is_err());
        let state = |id: i64| conn.query_row("SELECT state FROM titles WHERE id = ?1", [id], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!([state(1), state(2), state(3), state(4)], ["unmatched", "pending", "matched", "unmatched"]);
    }

    #[test]
    fn what_changed_meanwhile_is_left_alone() {
        let base = server(vec![("/search", 200, ANY), ("/movie/5", 200, r#"{"id":5,"title":"Alpha"}"#), ("/movie/6", 200, r#"{"id":6,"title":"Beta"}"#), ("/movie/7", 200, r#"{"id":7,"title":"Gamma"}"#)]);
        let conn = three_titles();
        enrich(&conn, &Tmdb::at(&base, "k").unwrap(), |done, _| {
            if done == 1 {
                conn.execute_batch("UPDATE titles SET state = 'fixed', title = 'Chosen' WHERE id = 2; DELETE FROM titles WHERE id = 3;").unwrap();
            }
            true
        })
        .unwrap();
        let row: (String, String) = conn.query_row("SELECT state, title FROM titles WHERE id = 2", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(row, ("fixed".into(), "Chosen".into()));
    }
}
