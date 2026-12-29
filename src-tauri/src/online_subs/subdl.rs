//! SubDL: a free account gives a key, and it has many Persian subtitles.
//! <https://subdl.com/api-doc>

use super::{client, covers, fit, Found, Hit, Origin, Result, Wanted, LANGUAGES, LARGEST};
use reqwest::header::{LOCATION, RETRY_AFTER};
use reqwest::Url;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

const API: &str = "https://api.subdl.com/api/v1";
const FILES: &str = "https://dl.subdl.com";
const NAME: &str = "SubDL";

pub struct SubDl {
    http: reqwest::blocking::Client,
    api: String,
    files: Url,
    key: String,
}

enum Answer {
    Good(Value),
    Nothing,
    /// Busy: ask again after this many seconds.
    Later(u64, String),
    No(String),
}

impl SubDl {
    pub fn new(key: &str) -> Result<Self> {
        Self::at(API, FILES, key)
    }

    pub fn at(api: &str, files: &str, key: &str) -> Result<Self> {
        // Redirects are followed by hand, so the key goes to SubDL only.
        let http = client(30).redirect(reqwest::redirect::Policy::none()).build().map_err(|e| e.to_string())?;
        Ok(SubDl { http, api: api.into(), files: Url::parse(files).map_err(|e| e.to_string())?, key: key.trim().into() })
    }

    /// Words from the service, without the key in case it repeats it.
    fn clean(&self, text: &str) -> String {
        let text = if self.key.is_empty() { text.to_string() } else { text.replace(&self.key, "(your key)") };
        text.chars().take(240).collect()
    }

    fn judge(&self, status: u16, retry: Option<u64>, body: Value) -> Answer {
        let word = |name: &str| body[name].as_str().unwrap_or_default().to_string();
        let (code, message) = (word("error"), word("message"));
        let said = self.clean(if message.is_empty() { &code } else { &message });
        let told = |text: &str| if said.is_empty() { text.to_string() } else { format!("{text}: {said}") };
        match status {
            200 if body["status"] == Value::Bool(false) || body["success"] == Value::Bool(false) => {
                let text = said.to_lowercase();
                if text.contains("can't find") || text.contains("not found") { Answer::Nothing } else { Answer::No(told("SubDL refused the request")) }
            }
            200 if body["status"] == Value::Bool(true) || body["subtitles"].is_array() => Answer::Good(body),
            // A sign-in page of the network, for example, or an answer cut short.
            200 => Answer::No("SubDL sent an answer that could not be read".into()),
            401 | 403 => Answer::No(told("SubDL did not accept the key")),
            402 => Answer::No(told("SubDL wants a paid plan for this")),
            429 if code.contains("daily") || code.contains("download_limit") => Answer::No(told("Today's use of SubDL is used up")),
            429 => Answer::Later(retry.unwrap_or(3).clamp(1, 12), "SubDL is busy".into()),
            500..=599 => Answer::Later(2, format!("SubDL is busy (status {status})")),
            _ => Answer::No(told(&format!("SubDL answered with status {status}"))),
        }
    }

    /// `None` when SubDL does not know the title.
    fn ask(&self, query: &[(&str, String)]) -> Result<Option<Value>> {
        let mut last = String::new();
        for _ in 0..3 {
            let reply = self.http.get(format!("{}/subtitles", self.api)).query(&[("api_key", &self.key)]).query(query).send();
            let reply = match reply {
                Ok(reply) => reply,
                Err(e) => return Err(format!("SubDL could not be reached: {}", crate::metadata::explain(e, &self.api))),
            };
            let (status, retry) = (reply.status().as_u16(), wait(&reply));
            match self.judge(status, retry, reply.json().unwrap_or(Value::Null)) {
                Answer::Good(body) => return Ok(Some(body)),
                Answer::Nothing => return Ok(None),
                Answer::No(reason) => return Err(reason),
                Answer::Later(seconds, reason) => {
                    last = reason;
                    std::thread::sleep(Duration::from_secs(seconds));
                }
            }
        }
        Err(last)
    }

    /// Asks for a film it certainly knows, so anything but an answer is about the key.
    pub fn check(&self) -> Result<()> {
        let query = [("film_name", "Inception"), ("type", "movie"), ("languages", "EN"), ("subs_per_page", "1")];
        self.ask(&query.map(|(k, v)| (k, v.to_string()))).map(|_| ())
    }

    pub fn search(&self, wanted: &Wanted) -> Result<Vec<Found>> {
        let codes: Vec<&str> = LANGUAGES.iter().filter(|(code, ..)| wanted.languages.iter().any(|l| l == code)).map(|(.., theirs)| *theirs).collect();
        let mut common = vec![
            ("languages", codes.join(",")),
            ("type", if wanted.season.is_some() { "tv" } else { "movie" }.to_string()),
            ("subs_per_page", "30".into()),
            ("releases", "1".into()),
            ("unpack", "1".into()),
        ];
        if let Some(season) = wanted.season {
            common.push(("season_number", season.to_string()));
        }
        // The number names one title for certain; the name is the way round.
        let mut titles: Vec<Vec<(&str, String)>> = Vec::new();
        if let Some(id) = wanted.tmdb_id {
            titles.push(vec![("tmdb_id", id.to_string())]);
        }
        let name = plain(&wanted.text);
        if !name.is_empty() {
            let mut by_name = vec![("film_name", name)];
            if let (Some(year), None) = (wanted.year, wanted.season) {
                by_name.push(("year", year.to_string()));
            }
            titles.push(by_name);
        }
        // Single episodes first. A whole season is the second choice.
        let steps = if wanted.episode.is_some() { vec![true, false] } else { vec![false] };
        let mut found: Vec<Found> = Vec::new();
        for title in &titles {
            for single in &steps {
                let mut query = common.clone();
                query.extend(title.iter().cloned());
                if let (true, Some(episode)) = (*single, wanted.episode) {
                    query.push(("episode_number", episode.to_string()));
                }
                let Some(body) = self.ask(&query)? else { break };
                for more in body["subtitles"].as_array().into_iter().flatten().filter_map(|item| read(item, wanted)) {
                    if !found.iter().any(|f| f.origin == more.origin) {
                        found.push(more);
                    }
                }
                // English ones are no reason to stop looking for the Persian ones.
                if found.iter().any(|f| Some(&f.hit.language) == wanted.languages.first()) {
                    return Ok(found);
                }
            }
        }
        Ok(found)
    }

    fn is_theirs(&self, url: &Url) -> bool {
        let same = url.origin() == self.files.origin();
        same || (url.scheme() == "https" && url.host_str().is_some_and(|h| h == "subdl.com" || h.ends_with(".subdl.com")))
    }

    /// Fetches what is behind the address of a hit: a subtitle or a package.
    pub fn fetch(&self, address: &str) -> Result<Vec<u8>> {
        let failed = "The subtitle could not be downloaded";
        let mut url = self.files.join(address).map_err(|_| failed.to_string())?;
        if !self.is_theirs(&url) {
            return Err(format!("{failed}: the address does not belong to SubDL"));
        }
        let (mut hops, mut tries) = (0, 0);
        loop {
            let mut request = self.http.get(url.clone());
            if self.is_theirs(&url) {
                request = request.header("x-api-key", &self.key);
            }
            let reply = request.send().map_err(|e| format!("{failed}: {}", crate::metadata::explain(e, url.as_str())))?;
            let status = reply.status();
            if status.is_redirection() {
                let next = reply.headers().get(LOCATION).and_then(|v| v.to_str().ok()).and_then(|v| url.join(v).ok());
                hops += 1;
                url = next.filter(|n| hops <= 5 && (n.scheme() == "https" || self.is_theirs(n))).ok_or(failed)?;
                continue;
            }
            if status.is_success() {
                let mut bytes = Vec::new();
                reply.take(LARGEST as u64 + 1).read_to_end(&mut bytes).map_err(|e| format!("{failed}: {}", e.kind()))?;
                if bytes.is_empty() || bytes.len() > LARGEST {
                    return Err(format!("{failed}: it has an unusable size"));
                }
                return Ok(bytes);
            }
            let retry = wait(&reply);
            match self.judge(status.as_u16(), retry, reply.json().unwrap_or(Value::Null)) {
                Answer::Later(seconds, reason) => {
                    tries += 1;
                    if tries > 2 {
                        return Err(reason);
                    }
                    std::thread::sleep(Duration::from_secs(seconds));
                }
                Answer::No(reason) => return Err(reason),
                _ => return Err(failed.into()),
            }
        }
    }
}

fn wait(reply: &reqwest::blocking::Response) -> Option<u64> {
    reply.headers().get(RETRY_AFTER)?.to_str().ok()?.parse().ok()
}

/// SubDL refuses a name with any of these characters.
fn plain(name: &str) -> String {
    let spaced = name.replace(['<', '>', '{', '}', '[', ']', '\'', '"', '`', '´', '’', ';', '\\', '/'], " ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn language(item: &Value) -> Option<String> {
    let text = item["language"].as_str().or(item["lang"].as_str())?.to_lowercase();
    let known = LANGUAGES.iter().find(|(code, name, _)| *code == text || name.to_lowercase() == text || (*code == "fa" && text.contains("persian")));
    known.map(|(code, ..)| code.to_string())
}

fn read(item: &Value, wanted: &Wanted) -> Option<Found> {
    let number = |name: &str| item[name].as_i64().filter(|n| *n > 0);
    if let (Some(season), Some(episode)) = (wanted.season, wanted.episode) {
        if number("season").is_some_and(|s| s != season) {
            return None;
        }
        let first = number("episode_from").or(number("episode"));
        let last = number("episode_end").or(first);
        if first.zip(last).is_some_and(|(a, b)| !(a..=b.max(a)).contains(&episode)) {
            return None;
        }
    }
    // The one that suits the file best speaks for the whole list of releases.
    let names = item["releases"].as_array().into_iter().flatten().chain([&item["release_name"]]).filter_map(|n| n.as_str());
    let name = names.map(str::trim).filter(|n| !n.is_empty()).max_by_key(|n| fit(n, &wanted.file_name)).or(item["name"].as_str())?;
    Some(Found {
        hit: Hit {
            name: name.chars().take(200).collect(),
            language: language(item)?,
            service: NAME,
            downloads: item["downloads"].as_i64().unwrap_or(0),
            fit: fit(name, &wanted.file_name),
            trusted: false,
            hearing_impaired: item["hi"].as_bool().unwrap_or(false),
            machine: item["ai_translated"].as_bool().unwrap_or(false),
        },
        origin: Origin::SubDl(address(item, wanted)?),
    })
}

/// A file of its own where SubDL has unpacked it, the package otherwise.
fn address(item: &Value, wanted: &Wanted) -> Option<String> {
    let files: Vec<&Value> = item["unpack_files"].as_array().into_iter().flatten().filter(|f| f["url"].is_string()).collect();
    let single = match (wanted.season, wanted.episode) {
        (Some(season), Some(episode)) => files.iter().find(|f| {
            let named = f["season"].as_i64().unwrap_or(season) == season && f["episode"].as_i64() == Some(episode);
            named || f["name"].as_str().is_some_and(|n| covers(n, season, episode))
        }),
        _ => files.first().filter(|_| files.len() == 1),
    };
    single.map(|f| &f["url"]).unwrap_or(&item["url"]).as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::testing::server;

    fn film() -> Wanted {
        Wanted { tmdb_id: Some(77), text: "Lantern's Road".into(), year: Some(2015), languages: vec!["fa".into(), "en".into()], file_name: "Lantern.Road.2015.1080p.BluRay.x264-MOTH.mkv".into(), ..Default::default() }
    }

    const BY_ID: &str = "/subtitles?api_key=KEY&languages=FA%2CEN&type=movie&subs_per_page=30&releases=1&unpack=1&tmdb_id=77";
    const BY_NAME: &str = "/subtitles?api_key=KEY&languages=FA%2CEN&type=movie&subs_per_page=30&releases=1&unpack=1&film_name=Lantern+s+Road&year=2015";

    #[test]
    fn an_unknown_number_is_followed_by_the_name() {
        let base = server(vec![
            (BY_ID, 200, r#"{"status":false,"error":"can't find movie or tv"}"#),
            (BY_NAME, 200, r#"{"status":true,"subtitles":[
                {"release_name":"Lantern.Road.WEB","releases":["Lantern.Road.WEB","Lantern.Road.BluRay-MOTH"],"language":"FA","url":"/subtitle/1-2.zip?api_key=KEY","hi":true,"season":0,"episode":null},
                {"release_name":"Machine","lang":"farsi_persian","ai_translated":true,"url":"/subtitle/3-4.zip","unpack_files":[{"url":"/subtitle/single/9","name":"a.srt"}]},
                {"release_name":"No address","language":"FA"},{"release_name":"Other tongue","language":"ZZ","url":"/x"}]}"#),
        ]);
        let hits = SubDl::at(&base, &base, " KEY ").unwrap().search(&film()).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].hit.name.as_str(), hits[0].hit.fit, hits[0].hit.hearing_impaired), ("Lantern.Road.BluRay-MOTH", super::super::Fit::SameRelease, true));
        assert!(hits[1].hit.machine && hits[1].hit.language == "fa");
        assert!(hits[1].origin == Origin::SubDl("/subtitle/single/9".into()));
        assert!(!serde_json::to_string(&hits[0].hit).unwrap().contains("KEY"), "the address stays out of what the UI gets");
    }

    #[test]
    fn a_season_is_the_second_choice_for_an_episode() {
        let base = server(vec![
            ("/subtitles?api_key=K&languages=FA&type=tv&subs_per_page=30&releases=1&unpack=1&season_number=1&tmdb_id=5&episode_number=2", 200, r#"{"status":true,"subtitles":[{"release_name":"wrong","language":"FA","url":"/w","season":1,"episode":3}]}"#),
            ("/subtitles?api_key=K&languages=FA&type=tv&subs_per_page=30&releases=1&unpack=1&season_number=1&tmdb_id=5", 200, r#"{"status":true,"subtitles":[
                {"release_name":"another season","language":"FA","url":"/o","season":2,"full_season":true},
                {"release_name":"season","language":"FA","url":"/pack.zip","season":1,"episode_from":null,"episode_end":0,"full_season":true,
                 "unpack_files":[{"url":"/one","season":1,"episode":1},{"url":"/two","name":"Tide.House.S01E02.srt"}]}]}"#),
        ]);
        let wanted = Wanted { tmdb_id: Some(5), season: Some(1), episode: Some(2), languages: vec!["fa".into()], ..Default::default() };
        let hits = SubDl::at(&base, &base, "K").unwrap().search(&wanted).unwrap();
        assert_eq!(hits.len(), 1);
        assert!(hits[0].origin == Origin::SubDl("/two".into()));
    }

    #[test]
    fn it_goes_on_until_the_first_language_is_found() {
        let base = server(vec![
            ("/subtitles?api_key=K&languages=FA%2CEN&type=tv&subs_per_page=30&releases=1&unpack=1&season_number=1&tmdb_id=5&episode_number=2", 200, r#"{"status":true,"subtitles":[{"release_name":"english","language":"EN","url":"/e","season":1,"episode":2}]}"#),
            ("/subtitles?api_key=K&languages=FA%2CEN&type=tv&subs_per_page=30&releases=1&unpack=1&season_number=1&tmdb_id=5", 200, r#"{"status":true,"subtitles":[{"release_name":"persian season","language":"FA","url":"/p.zip","season":1,"full_season":true}]}"#),
        ]);
        let wanted = Wanted { tmdb_id: Some(5), season: Some(1), episode: Some(2), languages: vec!["fa".into(), "en".into()], ..Default::default() };
        let hits = SubDl::at(&base, &base, "K").unwrap().search(&wanted).unwrap();
        assert_eq!(hits.iter().map(|f| f.hit.name.as_str()).collect::<Vec<_>>(), ["english", "persian season"]);
        let page = server(vec![("/", 200, "<html>sign in</html>")]);
        assert!(SubDl::at(&page, &page, "K").unwrap().check().unwrap_err().contains("could not be read"));
    }

    #[test]
    fn refusals_are_told_apart_and_hide_the_key() {
        let error = |status, body| SubDl::at(&server(vec![("/", status, body)]), "http://127.0.0.1:1", "SECRET").unwrap().check().unwrap_err();
        assert_eq!(error(403, r#"{"error":"invalid key SECRET"}"#), "SubDL did not accept the key: invalid key (your key)");
        assert!(error(200, r#"{"status":false,"error":"bad key"}"#).contains("bad key"));
        let started = std::time::Instant::now();
        assert!(error(429, r#"{"error":"daily_limit"}"#).starts_with("Today's use"));
        assert!(started.elapsed().as_millis() < 900, "a used-up day must not be asked about again");
    }

    #[test]
    fn the_key_is_never_sent_elsewhere() {
        let service = SubDl::at("http://127.0.0.1:1", FILES, "K").unwrap();
        let theirs = |url: &str| service.is_theirs(&Url::parse(url).unwrap());
        assert!(theirs("https://dl.subdl.com/a") && theirs("https://subdl.com/a"));
        assert!(!theirs("https://notsubdl.com/a") && !theirs("http://api.subdl.com/a") && !theirs("https://subdl.com.example.org/a"));
        assert!(service.fetch("https://example.org/a.zip").unwrap_err().contains("does not belong"));
    }
}
