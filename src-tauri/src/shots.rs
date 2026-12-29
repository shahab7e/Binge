//! Pictures made from a video itself, for titles without artwork. A second,
//! invisible mpv takes them, and they are kept in the app's own cache.

use crate::mpv::Mpv;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;

const PATIENCE: Duration = Duration::from_secs(12);
/// A frame this small, in bytes, is black or a plain title card.
const EMPTY_FRAME: usize = 9_000;
const SLOW: &str = "the video took too long to open";

pub struct Shots {
    dll: PathBuf,
    dir: PathBuf,
    /// Two at a time at most, so a wall of posters does not overload the disk.
    slots: [Mutex<()>; 2],
}

impl Shots {
    pub fn new(dll: PathBuf, dir: PathBuf) -> Self {
        Shots { dll, dir, slots: Default::default() }
    }

    fn place(&self, video: &Path) -> Result<(u64, PathBuf)> {
        let meta = std::fs::metadata(video).map_err(|e| e.to_string())?;
        // Size and date are part of the name, so a replaced file gets a new shot.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (video, meta.len(), meta.modified().ok()).hash(&mut hasher);
        let key = hasher.finish();
        Ok((key, self.dir.join("shots").join(format!("{key:016x}.jpg"))))
    }

    /// A frame of `video` as JPEG, from the cache or taken now.
    pub fn get(&self, video: &Path) -> Result<Vec<u8>> {
        let (key, file) = self.place(video)?;
        if let Ok(bytes) = std::fs::read(&file) {
            return Ok(bytes);
        }
        let _slot = self.slots[(key % 2) as usize].lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(file.parent().unwrap_or(&self.dir)).map_err(|e| e.to_string())?;
        let part = file.with_extension("part.jpg");
        let mut best: Vec<u8> = Vec::new();
        for at in [35, 55, 18] {
            let bytes = self.frame(video, at, &part)?;
            if bytes.len() > best.len() {
                best = bytes;
            }
            if best.len() >= EMPTY_FRAME {
                break;
            }
        }
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::write(&file, &best);
        Ok(best)
    }

    fn frame(&self, video: &Path, percent: u32, into: &Path) -> Result<Vec<u8>> {
        let mut player = Hidden::new(&self.dll, percent, "scale=960:-2")?;
        player.open(video)?;
        if player.0.get("video-params/gamma").is_some_and(|g| g == "pq" || g == "hlg") {
            // HDR needs proper tone mapping; plain scaling leaves false colours.
            // Without a graphics card that can do it, false colours are still better than none.
            let toned = Hidden::new(&self.dll, percent, "gpu=w=960:h=540")?;
            if toned.open(video).is_ok() {
                player = toned;
            }
        }
        let _ = std::fs::remove_file(into);
        player.0.command(&["screenshot-to-file".into(), into.to_string_lossy().into_owned(), "video".into()])?;
        let started = Instant::now();
        let mut last = 0;
        // The file is complete once it has stopped growing and ends like a JPEG.
        while started.elapsed() < Duration::from_secs(4) {
            player.0.wait(0.02);
            let bytes = std::fs::read(into).unwrap_or_default();
            if !bytes.is_empty() && bytes.len() == last && bytes.ends_with(&[0xFF, 0xD9]) {
                return Ok(bytes);
            }
            last = bytes.len();
        }
        Err("the picture could not be taken".into())
    }

}

/// An mpv without window, sound or trace.
struct Hidden(Mpv);

impl Hidden {
    fn new(dll: &Path, percent: u32, filter: &str) -> Result<Self> {
        let options = [
            ("vo", "null".to_string()),
            ("ao", "null".into()),
            ("aid", "no".into()),
            ("sid", "no".into()),
            ("pause", "yes".into()),
            ("idle", "yes".into()),
            // Setting up the graphics card is not worth it for a look at one frame.
            ("hwdec", if filter.is_empty() { "no" } else { if cfg!(windows) { "d3d11va-copy" } else { "auto-copy-safe" } }.into()),
            ("hr-seek", "no".into()),
            ("start", format!("{percent}%")),
            ("vf", filter.into()),
            ("screenshot-jpeg-quality", "84".into()),
            ("load-scripts", "no".into()),
            ("ytdl", "no".into()),
            ("terminal", "no".into()),
        ];
        Mpv::new(dll, &options).map(|(mpv, _)| Hidden(mpv))
    }

    /// Opens `video` and returns once its first frame is there. Only then is
    /// everything known about the picture, HDR included.
    fn open(&self, video: &Path) -> Result<()> {
        use crate::mpv::Event;
        self.0.command(&["loadfile".into(), video.to_string_lossy().into_owned(), "replace".into()])?;
        let begun = Instant::now();
        let mut started = false; // events before this belong to the previous video
        while begun.elapsed() < PATIENCE {
            match self.0.wait(0.25) {
                Some(Event::StartFile) => started = true,
                Some(Event::PlaybackRestart) if started => return Ok(()),
                Some(Event::EndFile { error, .. }) if started => {
                    return Err(error.unwrap_or_else(|| "the video could not be opened".into()));
                }
                _ => {}
            }
        }
        Err(SLOW.into())
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        self.0.destroy();
    }
}
