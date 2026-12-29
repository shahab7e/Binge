//! What the UI asks the library: shelves, title pages and watch progress.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

type Result<T> = std::result::Result<T, String>;

fn db<E: std::fmt::Display>(e: E) -> String {
    format!("library database: {e}")
}

/// Past this share of the running time only credits are left.
const WATCHED_AT: f64 = 0.93;
/// Less than this is a peek, not something to resume.
const RESUME_FROM: f64 = 60.0;

#[derive(Debug, Serialize)]
pub struct Card {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub year: Option<u16>,
    pub state: String,
    pub rating: Option<f64>,
    pub poster: Option<String>,
    #[serde(skip)]
    pub custom_poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
    pub overview: Option<String>,
    pub runtime: Option<i64>,
    pub collection: Option<String>,
    pub genres: Vec<String>,
    pub added_at: i64,
    pub resolution: Option<String>,
    pub hdr: Option<String>,
    pub files: i64,
    pub unwatched: i64,
    /// The library folder it came from, and the folders inside that, if any.
    pub root: Option<String>,
    /// One of its files.
    pub path: String,
    pub folder: Option<String>,
}

/// Every title, newest first. The UI builds its shelves and filters from this,
/// so switching between them needs no further request.
pub fn cards(conn: &Connection) -> Result<Vec<Card>> {
    conn.prepare(
        "SELECT t.id, t.kind, t.title, t.year, t.state, t.rating, t.poster, t.custom_poster, t.backdrop, t.logo, t.overview,
            t.runtime, c.name AS collection,
            (SELECT group_concat(name, char(31)) FROM genres WHERE title_id = t.id) AS genres,
            max(f.added_at) AS added_at,
            max(CASE f.resolution WHEN '4K' THEN 5 WHEN '1440p' THEN 4 WHEN '1080p' THEN 3 WHEN '720p' THEN 2 WHEN 'SD' THEN 1 ELSE 0 END) AS best,
            max(f.hdr) AS hdr, count(*) AS files,
            sum(CASE WHEN p.watched = 1 THEN 0 ELSE 1 END) AS unwatched,
            min(s.path) AS root, min(f.path) AS path
         FROM titles t JOIN files f ON f.title_id = t.id
         LEFT JOIN sources s ON s.id = f.source_id
         LEFT JOIN progress p ON p.path = f.path
         LEFT JOIN collections c ON c.id = t.collection_id
         GROUP BY t.id ORDER BY added_at DESC, t.title COLLATE NOCASE",
    )
    .and_then(|mut q| q.query_map([], card)?.collect())
    .map_err(db)
}

fn card(r: &Row) -> rusqlite::Result<Card> {
    let genres: Option<String> = r.get("genres")?;
    let best: i64 = r.get("best")?;
    let root: Option<String> = r.get("root")?;
    let path: String = r.get("path")?;
    let folder = root.as_deref().and_then(|root| folders_below(&path, root));
    Ok(Card {
        id: r.get("id")?,
        kind: r.get("kind")?,
        title: r.get("title")?,
        year: r.get("year")?,
        state: r.get("state")?,
        rating: r.get("rating")?,
        poster: r.get("poster")?,
        custom_poster: r.get("custom_poster")?,
        backdrop: r.get("backdrop")?,
        logo: r.get("logo")?,
        overview: r.get("overview")?,
        runtime: r.get("runtime")?,
        collection: r.get("collection")?,
        genres: genres.map(|g| g.split('\u{1f}').map(str::to_string).collect()).unwrap_or_default(),
        added_at: r.get("added_at")?,
        resolution: [None, Some("SD"), Some("720p"), Some("1080p"), Some("1440p"), Some("4K")][best as usize]
            .map(str::to_string),
        hdr: r.get("hdr")?,
        files: r.get("files")?,
        unwatched: r.get("unwatched")?,
        root,
        folder,
        path,
    })
}

/// The folders between the library folder and the video, as "Course\\Part 1".
/// The inside of a disc folder is not one of them.
fn folders_below(path: &str, root: &str) -> Option<String> {
    let below = std::path::Path::new(path).strip_prefix(root).ok()?;
    let folders: Vec<String> = below
        .parent()?
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .take_while(|part| !part.eq_ignore_ascii_case("BDMV"))
        .collect();
    (!folders.is_empty()).then(|| folders.join("\\"))
}

#[derive(Debug, Serialize)]
pub struct Person {
    pub name: String,
    pub role: Option<String>,
    pub photo: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct File {
    pub path: String,
    pub size: i64,
    pub season: Option<i64>,
    pub first_episode: Option<i64>,
    pub last_episode: Option<i64>,
    pub resolution: Option<String>,
    pub origin: Option<String>,
    pub hdr: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub watched: bool,
    pub name: Option<String>,
    pub overview: Option<String>,
    pub still: Option<String>,
    pub aired: Option<String>,
    pub runtime: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Details {
    pub tagline: Option<String>,
    pub original_title: Option<String>,
    pub released: Option<String>,
    pub people: Vec<Person>,
    /// Movies: one entry per version. Shows: one per episode file, in order.
    pub files: Vec<File>,
}

pub fn details(conn: &Connection, id: i64) -> Result<Details> {
    let (tagline, original_title, released) = conn
        .query_row("SELECT tagline, original_title, released FROM titles WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(db)?
        .ok_or("that title is no longer in the library")?;
    let people = conn
        .prepare("SELECT name, role, photo FROM people WHERE title_id = ?1 ORDER BY position")
        .and_then(|mut q| {
            q.query_map([id], |r| Ok(Person { name: r.get(0)?, role: r.get(1)?, photo: r.get(2)? }))?.collect()
        })
        .map_err(db)?;
    let files = conn
        .prepare(
            "SELECT f.path, f.size, f.season, f.first_episode, f.last_episode, f.resolution, f.origin, f.hdr,
                coalesce(p.position, 0), coalesce(p.duration, 0), coalesce(p.watched, 0),
                e.name, e.overview, e.still, e.aired, e.runtime
             FROM files f LEFT JOIN progress p ON p.path = f.path
             LEFT JOIN episodes e ON e.title_id = f.title_id AND e.season = f.season AND e.number = f.first_episode
             WHERE f.title_id = ?1 ORDER BY f.season, f.first_episode, f.size DESC",
        )
        .and_then(|mut q| {
            q.query_map([id], |r| {
                Ok(File {
                    path: r.get(0)?,
                    size: r.get(1)?,
                    season: r.get(2)?,
                    first_episode: r.get(3)?,
                    last_episode: r.get(4)?,
                    resolution: r.get(5)?,
                    origin: r.get(6)?,
                    hdr: r.get(7)?,
                    position: r.get(8)?,
                    duration: r.get(9)?,
                    watched: r.get(10)?,
                    name: r.get(11)?,
                    overview: r.get(12)?,
                    still: r.get(13)?,
                    aired: r.get(14)?,
                    runtime: r.get(15)?,
                })
            })?
            .collect()
        })
        .map_err(db)?;
    Ok(Details { tagline, original_title, released, people, files })
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Resume {
    pub title_id: i64,
    pub path: String,
    pub season: Option<i64>,
    pub episode: Option<i64>,
    pub episode_name: Option<String>,
    pub still: Option<String>,
    pub position: f64,
    pub duration: f64,
}

/// "Continue watching": the unfinished file of each title, or the next episode
/// when the last one was finished.
pub fn resume(conn: &Connection) -> Result<Vec<Resume>> {
    conn.prepare(
        "WITH latest AS (
            SELECT f.title_id, f.season, f.first_episode, f.last_episode, f.path, p.position, p.duration, p.watched, p.updated_at,
                row_number() OVER (PARTITION BY f.title_id ORDER BY p.updated_at DESC, f.season DESC, f.first_episode DESC) AS n
            FROM files f JOIN progress p ON p.path = f.path
            WHERE p.watched = 1 OR p.position >= ?1
         ), next AS (
            SELECT l.title_id, l.updated_at, l.watched,
                CASE WHEN l.watched = 0 THEN l.path ELSE (
                    SELECT f.path FROM files f LEFT JOIN progress p ON p.path = f.path
                    WHERE f.title_id = l.title_id AND coalesce(p.watched, 0) = 0
                        AND (f.season, f.first_episode) > (l.season, l.last_episode)
                    ORDER BY f.season, f.first_episode, f.size DESC LIMIT 1) END AS path
            FROM latest l WHERE l.n = 1
         )
         SELECT n.title_id, n.path, f.season, f.first_episode, e.name, e.still,
            coalesce(p.position, 0), coalesce(p.duration, 0)
         FROM next n JOIN files f ON f.path = n.path
         LEFT JOIN progress p ON p.path = n.path
         LEFT JOIN episodes e ON e.title_id = f.title_id AND e.season = f.season AND e.number = f.first_episode
         ORDER BY n.updated_at DESC LIMIT 30",
    )
    .and_then(|mut q| {
        q.query_map([RESUME_FROM], |r| {
            Ok(Resume {
                title_id: r.get(0)?,
                path: r.get(1)?,
                season: r.get(2)?,
                episode: r.get(3)?,
                episode_name: r.get(4)?,
                still: r.get(5)?,
                position: r.get(6)?,
                duration: r.get(7)?,
            })
        })?
        .collect()
    })
    .map_err(db)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct PersonHit {
    pub name: String,
    pub photo: Option<String>,
    /// A title and place in its cast list where `photo` comes from.
    pub title_id: i64,
    pub position: i64,
    pub titles: Vec<i64>,
}

/// People whose name contains every word of `query`, most titles first.
/// An empty query lists everyone, for browsing.
pub fn people(conn: &Connection, query: &str) -> Result<Vec<PersonHit>> {
    use crate::metadata::folded;
    let wanted: Vec<String> = folded(query).split_whitespace().map(str::to_string).collect();
    let rows: Vec<(String, Option<String>, i64, i64)> = conn
        .prepare("SELECT name, photo, title_id, position FROM people ORDER BY title_id, position")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect())
        .map_err(db)?;
    let mut found: Vec<PersonHit> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for (name, photo, title_id, position) in rows {
        let lower = name.to_lowercase();
        let plain = folded(&name);
        if !wanted.iter().all(|w| plain.contains(w)) {
            continue;
        }
        let at = *index.entry(lower).or_insert_with(|| {
            found.push(PersonHit { name, photo: None, title_id, position, titles: Vec::new() });
            found.len() - 1
        });
        let hit = &mut found[at];
        if hit.photo.is_none() && photo.is_some() {
            (hit.photo, hit.title_id, hit.position) = (photo, title_id, position);
        }
        // A director who also acts is listed twice for the same title.
        if hit.titles.last() != Some(&title_id) {
            hit.titles.push(title_id);
        }
    }
    found.sort_by(|a, b| b.titles.len().cmp(&a.titles.len()).then_with(|| a.name.cmp(&b.name)));
    // Enough for browsing everyone in a large collection.
    found.truncate(if wanted.is_empty() { 5000 } else { 200 });
    Ok(found)
}

/// Called regularly during playback. Reaching the credits marks a file watched
/// and clears the position, so playing it again starts from the beginning.
pub fn save_progress(conn: &Connection, path: &str, position: f64, duration: f64, now: i64) -> Result<()> {
    if !(position.is_finite() && duration.is_finite()) || duration <= 0.0 {
        return Ok(());
    }
    let finished = position / duration >= WATCHED_AT;
    let position = if finished { 0.0 } else { position.max(0.0) };
    conn.execute(
        "INSERT INTO progress (path, position, duration, watched, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (path) DO UPDATE SET position = ?2, duration = ?3, updated_at = ?5,
            watched = CASE WHEN ?4 THEN 1 WHEN ?2 >= ?6 THEN 0 ELSE watched END",
        params![path, position, duration, finished, now, RESUME_FROM],
    )
    .map_err(db)?;
    if finished {
        // A film or episode seen in one version is seen in every version. A second
        // earlier, so that the file really watched stays the latest.
        conn.execute(
            "INSERT INTO progress (path, watched, updated_at)
             SELECT o.path, 1, ?2 - 1 FROM files f
             JOIN files o ON o.title_id = f.title_id AND o.season IS f.season AND o.first_episode IS f.first_episode AND o.path <> f.path
             WHERE f.path = ?1
             ON CONFLICT (path) DO UPDATE SET watched = 1, position = 0, updated_at = excluded.updated_at",
            params![path, now],
        )
        .map_err(db)?;
    }
    Ok(())
}

pub fn set_watched(conn: &Connection, paths: &[String], watched: bool, now: i64) -> Result<()> {
    let tx = crate::library::begin(conn).map_err(db)?;
    for path in paths {
        tx.execute(
            "INSERT INTO progress (path, watched, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (path) DO UPDATE SET watched = ?2, position = 0, updated_at = ?3",
            params![path, watched, now],
        )
        .map_err(db)?;
    }
    tx.commit().map_err(db)
}

/// Where to start a file from: its saved position, unless that was only a peek.
pub fn start_position(conn: &Connection, path: &str) -> Result<f64> {
    let position: Option<f64> = conn
        .query_row("SELECT position FROM progress WHERE path = ?1", [path], |r| r.get(0))
        .optional()
        .map_err(db)?;
    Ok(position.filter(|p| *p >= RESUME_FROM).unwrap_or(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Connection {
        let conn = crate::library::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO sources (id, path, added_at) VALUES (1, 'X:/lib', 0);
             INSERT INTO titles (id, kind, name_key, title, year, added_at) VALUES
                (1, 'movie', 'a', 'Lantern Road', 1984, 0), (2, 'show', 'b', 'Tide House', 2019, 0);
             INSERT INTO genres VALUES (1, 'Drama'), (1, 'Mystery');
             INSERT INTO files (source_id, title_id, path, size, modified, season, first_episode, last_episode, resolution, hdr, added_at) VALUES
                (1, 1, 'm-hd', 1, 1, NULL, NULL, NULL, '1080p', NULL, 5),
                (1, 1, 'm-4k', 9, 1, NULL, NULL, NULL, '4K', 'HDR', 6),
                (1, 2, 's1e1', 1, 1, 1, 1, 1, NULL, NULL, 1),
                (1, 2, 's1e2', 1, 1, 1, 2, 3, NULL, NULL, 1),
                (1, 2, 's1e4', 1, 1, 1, 4, 4, NULL, NULL, 1),
                (1, 2, 's2e1', 1, 1, 2, 1, 1, NULL, NULL, 1);",
        )
        .unwrap();
        conn
    }
    fn paths(conn: &Connection) -> Vec<String> {
        resume(conn).unwrap().into_iter().map(|r| r.path).collect()
    }

    #[test]
    fn cards_show_the_best_version() {
        let cards = cards(&library()).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].title, "Lantern Road");
        assert_eq!((cards[0].resolution.as_deref(), cards[0].hdr.as_deref()), (Some("4K"), Some("HDR")));
        assert_eq!(cards[0].genres, ["Drama", "Mystery"]);
        assert_eq!((cards[1].files, cards[1].unwatched), (4, 4));
    }

    #[test]
    fn folders_are_named_below_the_library_folder() {
        let (root, separator) = if cfg!(windows) { ("X:\\lib", "\\") } else { ("/lib", "/") };
        let file = |parts: &[&str]| [&[root], parts].concat().join(separator);
        assert_eq!(folders_below(&file(&["Course", "Part 1", "a.mp4"]), root).as_deref(), Some("Course\\Part 1"));
        assert_eq!(folders_below(&file(&["Disc", "BDMV", "STREAM", "a.m2ts"]), root).as_deref(), Some("Disc"));
        assert_eq!(folders_below(&file(&["a.mp4"]), root), None);
    }

    #[test]
    fn details_list_versions_and_episodes_in_order() {
        let conn = library();
        let order = |id| details(&conn, id).unwrap().files.into_iter().map(|f| f.path).collect::<Vec<_>>();
        assert_eq!(order(1), ["m-4k", "m-hd"]);
        assert_eq!(order(2), ["s1e1", "s1e2", "s1e4", "s2e1"]);
        assert!(details(&conn, 99).is_err());
    }

    #[test]
    fn a_short_peek_is_not_resumed() {
        let conn = library();
        save_progress(&conn, "m-4k", 20.0, 6000.0, 1).unwrap();
        assert!(paths(&conn).is_empty());
        assert_eq!(start_position(&conn, "m-4k").unwrap(), 0.0);
        save_progress(&conn, "m-4k", 1200.0, 6000.0, 2).unwrap();
        assert_eq!(paths(&conn), ["m-4k"]);
        assert_eq!(start_position(&conn, "m-4k").unwrap(), 1200.0);
    }

    #[test]
    fn finishing_moves_on_to_the_next_episode() {
        let conn = library();
        save_progress(&conn, "s1e1", 2950.0, 3000.0, 1).unwrap();
        assert_eq!(paths(&conn), ["s1e2"]);
        // s1e2 holds episodes 2 and 3, so 4 comes next, then season 2.
        save_progress(&conn, "s1e2", 2950.0, 3000.0, 2).unwrap();
        assert_eq!(paths(&conn), ["s1e4"]);
        save_progress(&conn, "s1e4", 3000.0, 3000.0, 3).unwrap();
        assert_eq!(paths(&conn), ["s2e1"]);
        save_progress(&conn, "s2e1", 3000.0, 3000.0, 4).unwrap();
        assert!(paths(&conn).is_empty());
        assert_eq!(cards(&conn).unwrap().iter().find(|c| c.id == 2).unwrap().unwatched, 0);
    }

    #[test]
    fn an_episode_seen_in_one_version_is_seen_in_all() {
        let conn = library();
        conn.execute_batch(
            "INSERT INTO files (source_id, title_id, path, size, modified, season, first_episode, last_episode, added_at)
             VALUES (1, 2, 's1e1-small', 1, 1, 1, 1, 1, 1);",
        )
        .unwrap();
        save_progress(&conn, "s1e1", 2950.0, 3000.0, 10).unwrap();
        let seen: Vec<_> = details(&conn, 2).unwrap().files.into_iter().filter(|f| f.watched).map(|f| f.path).collect();
        assert_eq!(seen.len(), 2);
        assert_eq!(paths(&conn), ["s1e2"]);
    }

    #[test]
    fn a_finished_movie_leaves_the_shelf() {
        let conn = library();
        save_progress(&conn, "m-4k", 5900.0, 6000.0, 1).unwrap();
        assert!(paths(&conn).is_empty());
    }

    #[test]
    fn watching_again_and_marking_by_hand() {
        let conn = library();
        set_watched(&conn, &["m-4k".into()], true, 1).unwrap();
        // Opening it does not undo the mark; watching past the first minute does.
        save_progress(&conn, "m-4k", 5.0, 6000.0, 2).unwrap();
        assert!(details(&conn, 1).unwrap().files[0].watched);
        save_progress(&conn, "m-4k", 900.0, 6000.0, 3).unwrap();
        assert_eq!(paths(&conn), ["m-4k"]);
        set_watched(&conn, &["m-4k".into()], false, 4).unwrap();
        assert!(paths(&conn).is_empty());
    }

    #[test]
    fn nonsense_times_are_ignored() {
        let conn = library();
        save_progress(&conn, "m-4k", f64::NAN, 6000.0, 1).unwrap();
        save_progress(&conn, "m-4k", 500.0, 0.0, 1).unwrap();
        assert!(paths(&conn).is_empty());
    }

    #[test]
    fn finds_people_across_titles() {
        let conn = library();
        conn.execute_batch(
            "INSERT INTO people VALUES (1, 0, 'Ana Sample', 'Director', NULL), (1, 1, 'Ana Sample', 'Keeper', '/a.jpg'),
                (2, 0, 'Ana Sample', 'Captain', '/b.jpg'), (2, 1, 'Ben Example', 'Cook', NULL);",
        )
        .unwrap();
        let hits = people(&conn, "sam ANA").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].photo.as_deref(), hits[0].titles.as_slice()), (Some("/a.jpg"), &[1, 2][..]));
        assert_eq!(people(&conn, "").unwrap().len(), 2);
        assert!(people(&conn, "nobody").unwrap().is_empty());
        assert!(people(&conn, "%").unwrap().is_empty());
    }
}
