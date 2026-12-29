//! Serves posters and backdrops to the UI from a folder on disk, downloading
//! each picture once. The library therefore keeps its artwork while offline.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const HOST: &str = "https://image.tmdb.org/t/p";
/// Sizes TMDB offers that the UI uses.
const SIZES: &[&str] = &["w185", "w300", "w342", "w500", "w780", "w1280", "original"];
const LIMIT: usize = 25 * 1024 * 1024;

pub struct Artwork {
    dir: PathBuf,
    http: reqwest::blocking::Client,
    counter: AtomicU64,
    /// When the picture server could last not be reached. For a while nobody waits
    /// for it again, so pictures that are stored do not have to queue behind.
    down: std::sync::Mutex<Option<std::time::Instant>>,
}
const REST: Duration = Duration::from_secs(45);

impl Artwork {
    pub fn new(dir: PathBuf) -> Result<Self, String> {
        let http = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(40))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Artwork { dir, http, counter: AtomicU64::new(0), down: Default::default() })
    }

    /// `request` looks like `/w342/abc.jpg`.
    pub fn get(&self, request: &str) -> Result<(Vec<u8>, &'static str), String> {
        let (size, name, mime) = check(request).ok_or("not an artwork address")?;
        let file = self.dir.join(size).join(name);
        if let Ok(bytes) = std::fs::read(&file) {
            return Ok((bytes, mime));
        }
        let bytes = self.fetch(&format!("{HOST}/{size}/{name}"))?;
        if bytes.is_empty() || bytes.len() > LIMIT {
            return Err("the picture has an unusable size".into());
        }
        // Failing to store it is no reason not to show it.
        let _ = self.store(&file, &bytes);
        Ok((bytes, mime))
    }

    fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
        let resting = |down: &Option<std::time::Instant>| down.is_some_and(|at| at.elapsed() < REST);
        if resting(&self.down.lock().unwrap_or_else(|e| e.into_inner())) {
            return Err("the picture server could not be reached a moment ago".into());
        }
        let reply = self.http.get(url).send();
        if reply.as_ref().is_err_and(|e| e.is_connect() || e.is_timeout()) {
            *self.down.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
        }
        let bytes = reply.and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(|e| e.without_url().to_string())?;
        Ok(bytes.to_vec())
    }

    /// Writes under a temporary name first, so an interrupted write never leaves
    /// half a picture behind.
    fn store(&self, file: &Path, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::create_dir_all(file.parent().unwrap_or(&self.dir))?;
        let part = file.with_extension(format!("part{}", self.counter.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, file).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }
}

/// Tells a picture by its first bytes; names and headers can be wrong.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Reads a picture from the user's disk.
pub fn read_local(path: &Path) -> Result<(Vec<u8>, &'static str), String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > LIMIT as u64 {
        return Err("the picture is too large".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    sniff(&bytes).map(|mime| (bytes, mime)).ok_or_else(|| "not a JPEG, PNG or WebP picture".into())
}

/// A poster lying next to a video: "film.jpg", "film-poster.jpg" or "poster.jpg".
pub fn beside(video: &Path) -> Option<PathBuf> {
    let dir = video.parent()?;
    let stem = video.file_stem()?.to_string_lossy();
    [format!("{stem}-poster"), stem.into_owned(), "poster".into(), "folder".into()]
        .iter()
        .flat_map(|name| ["jpg", "jpeg", "png", "webp"].map(|e| dir.join(format!("{name}.{e}"))))
        .find(|p| p.is_file())
}

/// Accepts only a known size and a plain file name, so a request can never
/// reach outside the artwork folder.
fn check(request: &str) -> Option<(&str, &str, &'static str)> {
    let (size, name) = request.trim_start_matches('/').split_once('/')?;
    let (stem, extension) = name.rsplit_once('.')?;
    let mime = match extension {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => return None,
    };
    let plain = !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (SIZES.contains(&size) && plain).then_some((size, name, mime))
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn accepts_only_plain_artwork_names() {
        assert_eq!(check("/w342/aB3_x-9.jpg"), Some(("w342", "aB3_x-9.jpg", "image/jpeg")));
        for bad in ["/w342/../../secret.jpg", "/w342/..\\x.jpg", "/w999/a.jpg", "/w342/a.exe", "/w342/a", "a.jpg", "/w342/.jpg", "/w342/a%2e.jpg"] {
            assert_eq!(check(bad), None, "{bad}");
        }
    }

}
