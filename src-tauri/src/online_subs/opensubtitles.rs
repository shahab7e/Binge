//! OpenSubtitles.com, by its documented interface. Its own accounts decide how
//! many downloads a key is good for.

use super::{client, fit, Fit, Found, Hit, Origin, Result, Wanted, LARGEST};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

const API: &str = "https://api.opensubtitles.com/api/v1";
const NAME: &str = "OpenSubtitles";
const BLOCK: u64 = 65536;

/// The fingerprint the service files subtitles under: the file size plus every
/// 8-byte number in the first and last 64 KiB. Same bytes, same timing.
pub fn fingerprint(path: &Path) -> std::io::Result<Option<String>> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size < BLOCK * 2 {
        return Ok(None);
    }
    let mut sum = size;
    let mut block = vec![0u8; BLOCK as usize];
    for from in [SeekFrom::Start(0), SeekFrom::End(-(BLOCK as i64))] {
        file.seek(from)?;
        file.read_exact(&mut block)?;
        for eight in block.chunks_exact(8) {
            sum = sum.wrapping_add(u64::from_le_bytes(eight.try_into().unwrap_or_default()));
        }
    }
    Ok(Some(format!("{sum:016x}")))
}

pub struct OpenSubtitles {
    http: reqwest::blocking::Client,
    /// For the files, which lie elsewhere. It never gets the key.
    files: reqwest::blocking::Client,
    base: String,
    key: String,
}

impl OpenSubtitles {
    pub fn new(key: &str) -> Result<Self> {
        Self::at(API, key)
    }

    pub fn at(base: &str, key: &str) -> Result<Self> {
        let http = client(30).build().map_err(|e| e.to_string())?;
        let files = client(30).redirect(reqwest::redirect::Policy::limited(5)).build().map_err(|e| e.to_string())?;
        Ok(OpenSubtitles { http, files, base: base.into(), key: key.trim().into() })
    }

    fn send(&self, request: reqwest::blocking::RequestBuilder) -> Result<Value> {
        let request = request.header("Api-Key", &self.key).header("Accept", "application/json");
        let mut last = String::new();
        for wait in [0u64, 1, 3] {
            std::thread::sleep(Duration::from_secs(wait));
            let again = request.try_clone().ok_or("the request could not be repeated")?;
            let reply = match again.send() {
                Ok(reply) => reply,
                Err(e) => return Err(format!("OpenSubtitles could not be reached: {}", crate::metadata::explain(e, &self.base))),
            };
            let status = reply.status().as_u16();
            let body: Value = reply.json().unwrap_or(Value::Null);
            // Its own words are the most useful, for example when the daily limit is reached.
            let said = body["message"].as_str().map(str::to_string);
            match status {
                200 => return Ok(body),
                401 | 403 => return Err("OpenSubtitles did not accept the key".into()),
                406 => return Err(said.unwrap_or_else(|| "Today's downloads from OpenSubtitles are used up".into())),
                429 | 500..=599 => last = format!("OpenSubtitles is busy (status {status})"),
                _ => return Err(said.unwrap_or_else(|| format!("OpenSubtitles answered with status {status}"))),
            }
        }
        Err(last)
    }

    /// A cheap request that only works with a valid key.
    pub fn check(&self) -> Result<()> {
        self.send(self.http.get(format!("{}/subtitles", self.base)).query(&[("languages", "en"), ("query", "test")])).and_then(|reply| listed(&reply).map(|_| ()))
    }

    pub fn search(&self, wanted: &Wanted) -> Result<Vec<Found>> {
        let mut found: Vec<Found> = Vec::new();
        let mut sorted = wanted.languages.clone();
        sorted.sort();
        let languages = sorted.join(",");
        if let Some(print) = &wanted.fingerprint {
            let query = [("languages", languages.as_str()), ("moviehash", print.as_str())];
            found.extend(self.page(&query, wanted)?.into_iter().filter(|f| f.hit.fit == Fit::ThisFile));
        }
        if !wanted.text.trim().is_empty() {
            // The service wants lower-case values and names in alphabetical order.
            let mut query: Vec<(&str, String)> = Vec::new();
            if let Some(e) = wanted.episode {
                query.push(("episode_number", e.to_string()));
            }
            query.push(("languages", languages));
            query.push(("query", wanted.text.trim().to_lowercase()));
            if let Some(s) = wanted.season {
                query.push(("season_number", s.to_string()));
            }
            if let (Some(y), None) = (wanted.year, wanted.season) {
                query.push(("year", y.to_string()));
            }
            let first = wanted.languages.first();
            // Only the first page is read. If the most wanted language is not on it,
            // that one is asked for alone.
            for alone in [false, true] {
                if alone && (sorted.len() < 2 || found.iter().any(|f| Some(&f.hit.language) == first)) {
                    break;
                }
                let pairs: Vec<(&str, &str)> =
                    query.iter().map(|(k, v)| (*k, if alone && *k == "languages" { first.map_or("", |l| l.as_str()) } else { v.as_str() })).collect();
                for more in self.page(&pairs, wanted)? {
                    if !found.iter().any(|f| f.origin == more.origin) {
                        found.push(more);
                    }
                }
            }
        }
        Ok(found)
    }

    fn page(&self, query: &[(&str, &str)], wanted: &Wanted) -> Result<Vec<Found>> {
        let reply = self.send(self.http.get(format!("{}/subtitles", self.base)).query(query))?;
        Ok(listed(&reply)?.iter().filter_map(|item| read(&item["attributes"], wanted)).collect())
    }

    /// Fetches the text of one subtitle.
    pub fn fetch(&self, file_id: i64) -> Result<Vec<u8>> {
        let failed = "The subtitle could not be downloaded";
        let reply = self.send(self.http.post(format!("{}/download", self.base)).json(&json!({ "file_id": file_id })))?;
        let link = reply["link"].as_str().ok_or("OpenSubtitles sent no download address")?;
        // No key here: the address already carries what it needs.
        let reply = self.files.get(link).send().and_then(|r| r.error_for_status()).map_err(|e| format!("{failed}: {}", e.without_url()))?;
        let mut bytes = Vec::new();
        reply.take(LARGEST as u64 + 1).read_to_end(&mut bytes).map_err(|e| format!("{failed}: {}", e.kind()))?;
        if bytes.is_empty() || bytes.len() > LARGEST {
            return Err(format!("{failed}: it has an unusable size"));
        }
        Ok(bytes)
    }
}

/// Anything else, such as a sign-in page of the network, is not an answer.
fn listed(reply: &Value) -> Result<&Vec<Value>> {
    reply["data"].as_array().ok_or_else(|| "OpenSubtitles sent an answer that could not be read".into())
}

fn read(a: &Value, wanted: &Wanted) -> Option<Found> {
    let files = a["files"].as_array()?;
    // Several files are the parts of a film on several discs. One of them alone is of no use.
    let file = files.first().filter(|_| files.len() == 1)?;
    let name = [&a["release"], &file["file_name"]].into_iter().filter_map(|v| v.as_str()).find(|s| !s.trim().is_empty());
    let name = name.unwrap_or("Untitled").trim();
    let yes = |field: &str| a[field].as_bool().unwrap_or(false);
    Some(Found {
        hit: Hit {
            name: name.chars().take(200).collect(),
            // "pt-br" and the like count as their main language.
            language: a["language"].as_str()?.to_lowercase().split('-').next()?.to_string(),
            service: NAME,
            downloads: a["download_count"].as_i64().unwrap_or(0),
            fit: if yes("moviehash_match") { Fit::ThisFile } else { fit(name, &wanted.file_name) },
            trusted: yes("from_trusted"),
            hearing_impaired: yes("hearing_impaired"),
            machine: yes("machine_translated") || yes("ai_translated"),
        },
        origin: Origin::OpenSubtitles(file["file_id"].as_i64()?),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{rank, temp};
    use super::*;
    use crate::metadata::testing::server;

    #[test]
    fn fingerprint_follows_the_published_rule() {
        let dir = temp("print");
        let file = dir.join("a.mkv");
        // Zeros add nothing, so only the size is left.
        std::fs::write(&file, vec![0u8; 131072]).unwrap();
        assert_eq!(fingerprint(&file).unwrap().as_deref(), Some("0000000000020000"));
        let mut bytes = vec![0u8; 200_000];
        bytes[0] = 1; // counts once, in the first block
        bytes[199_992] = 2; // counts once, in the last block
        bytes[100_000] = 9; // lies between the blocks
        std::fs::write(&file, &bytes).unwrap();
        assert_eq!(fingerprint(&file).unwrap(), Some(format!("{:016x}", 200_000 + 3)));
        std::fs::write(&file, b"small").unwrap();
        assert_eq!(fingerprint(&file).unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const BY_PRINT: &str = r#"{"data":[
        {"attributes":{"language":"en","release":"Exact","download_count":5,"moviehash_match":true,"files":[{"file_id":1}]}},
        {"attributes":{"language":"fa","release":"Not this file","moviehash_match":false,"files":[{"file_id":9}]}}]}"#;
    const BY_TITLE: &str = r#"{"data":[
        {"attributes":{"language":"en","release":"Popular","download_count":900,"files":[{"file_id":2}]}},
        {"attributes":{"language":"fa","release":"Machine","download_count":500,"ai_translated":true,"files":[{"file_id":3}]}},
        {"attributes":{"language":"fa","release":"","download_count":40,"files":[{"file_id":4,"file_name":"by hand"}]}},
        {"attributes":{"language":"en","release":"Exact","files":[{"file_id":1}]}},
        {"attributes":{"language":"en","release":"No file","files":[]}}]}"#;

    #[test]
    fn best_matches_come_first() {
        // Parameters must arrive in alphabetical order, or these paths would not match.
        let base = server(vec![
            ("/subtitles?languages=en%2Cfa&moviehash=abc", 200, BY_PRINT),
            ("/subtitles?episode_number=2&languages=en%2Cfa&query=tide+house&season_number=1", 200, BY_TITLE),
        ]);
        let wanted = Wanted {
            fingerprint: Some("abc".into()),
            text: "Tide House".into(),
            year: Some(2019),
            season: Some(1),
            episode: Some(2),
            languages: vec!["fa".into(), "en".into()],
            ..Default::default()
        };
        let mut found = OpenSubtitles::at(&base, "k").unwrap().search(&wanted).unwrap();
        rank(&mut found, &wanted.languages);
        assert_eq!(found.iter().map(|f| f.hit.name.as_str()).collect::<Vec<_>>(), ["by hand", "Machine", "Exact", "Popular"]);
        assert_eq!(found.iter().filter(|f| f.hit.name == "Exact").count(), 1);
    }

    #[test]
    fn a_used_up_day_is_explained() {
        let base = server(vec![("/download", 406, r#"{"message":"You have used all downloads for today"}"#)]);
        assert_eq!(OpenSubtitles::at(&base, "k").unwrap().fetch(1).unwrap_err(), "You have used all downloads for today");
        let base = server(vec![("/", 401, "{}")]);
        assert!(OpenSubtitles::at(&base, "k").unwrap().check().unwrap_err().contains("did not accept"));
    }
}
