//! How subtitles look, and where that choice is kept.

use crate::mpv::Mpv;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type Result<T> = std::result::Result<T, String>;

/// Free Persian and Latin fonts shipped with the app, with the weights they have.
/// The files are in `public/fonts`, each family with its licence.
const BUNDLED: &[(&str, &[u16])] = &[
    ("Vazirmatn", &[300, 400, 500, 600, 700, 900]),
    ("Sahel", &[300, 400, 600, 700, 900]),
    ("Shabnam", &[300, 400, 500, 700]),
    ("Samim", &[400, 500, 700]),
    ("Parastoo", &[400, 700]),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub font: String,
    pub weight: u16,
    /// Pixels on a 720-line picture; mpv scales it with the window.
    pub size: f64,
    pub color: String,
    pub outline: f64,
    pub outline_color: String,
    pub shadow: f64,
    /// Opacity of the box behind the text, 0 to 100. 0 means no box.
    pub background: u8,
    pub background_color: String,
    /// How far above the bottom edge, in percent of the picture height.
    pub raise: u8,
    /// Also restyle ASS subtitles, which normally bring their own look.
    pub force: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            font: "Vazirmatn".into(),
            weight: 500,
            size: 44.0,
            color: "#FFFFFF".into(),
            outline: 2.0,
            outline_color: "#000000".into(),
            shadow: 1.0,
            background: 0,
            background_color: "#000000".into(),
            raise: 0,
            force: false,
        }
    }
}

fn clean_color(text: &str, fallback: &str) -> String {
    let ok = text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if ok { text.to_ascii_uppercase() } else { fallback.into() }
}

impl Style {
    /// Brings every value into a range that makes sense, whoever wrote it.
    fn cleaned(mut self) -> Self {
        let usual = Style::default();
        let number = |v: f64, low: f64, high: f64, fallback: f64| if v.is_finite() { v.clamp(low, high) } else { fallback };
        self.font = self.font.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        if self.font.is_empty() {
            self.font = usual.font;
        }
        self.weight = self.weight.clamp(100, 900);
        self.size = number(self.size, 20.0, 90.0, usual.size);
        self.outline = number(self.outline, 0.0, 6.0, usual.outline);
        self.shadow = number(self.shadow, 0.0, 6.0, usual.shadow);
        self.background = self.background.min(100);
        self.raise = self.raise.min(80);
        self.color = clean_color(&self.color, &usual.color);
        self.outline_color = clean_color(&self.outline_color, &usual.outline_color);
        self.background_color = clean_color(&self.background_color, &usual.background_color);
        self
    }

    /// The name and bold flag that select the wanted weight. Windows, and so
    /// libass, knows weights other than regular and bold as families of their own.
    fn face(&self) -> (String, bool) {
        let Some((family, weights)) = BUNDLED.iter().find(|(name, _)| *name == self.font) else {
            return (self.font.clone(), self.weight >= 600);
        };
        let weight = weights.iter().min_by_key(|w| w.abs_diff(self.weight)).copied().unwrap_or(400);
        let suffix = match weight {
            300 => " Light",
            500 => " Medium",
            600 => " SemiBold",
            900 => " Black",
            _ => "",
        };
        (format!("{family}{suffix}"), weight == 700)
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        let (font, bold) = self.face();
        let opaque = |color: &str, percent: u8| format!("#{:02X}{}", (percent as u32 * 255 + 50) / 100, &color[1..]);
        let mut list = vec![
            ("sub-font", font),
            ("sub-bold", if bold { "yes" } else { "no" }.into()),
            ("sub-font-size", format!("{:.1}", self.size)),
            ("sub-color", opaque(&self.color, 100)),
            ("sub-outline-size", format!("{:.2}", self.outline)),
            ("sub-outline-color", opaque(&self.outline_color, 100)),
            ("sub-pos", (100 - self.raise).to_string()),
            ("sub-ass-override", if self.force { "force" } else { "scale" }.into()),
        ];
        if self.background > 0 {
            // With a box, mpv takes the shadow distance as the padding inside it.
            list.push(("sub-border-style", "background-box".into()));
            list.push(("sub-back-color", opaque(&self.background_color, self.background)));
            list.push(("sub-shadow-offset", format!("{:.1}", self.size * 0.16)));
        } else {
            list.push(("sub-border-style", "outline-and-shadow".into()));
            list.push(("sub-back-color", opaque("#000000", 70)));
            list.push(("sub-shadow-offset", format!("{:.2}", self.shadow)));
        }
        list
    }

    pub fn apply(&self, mpv: &Mpv) -> Result<()> {
        for (name, value) in self.properties() {
            let done = mpv.set(name, &value);
            // Linux brings its own mpv, which may be one from before these names.
            #[cfg(target_os = "linux")]
            let done = done.or_else(|e| self.apply_older(mpv, name, &value).unwrap_or(Err(e)));
            done.map_err(|e| format!("{name}: {e}"))?;
        }
        #[cfg(target_os = "linux")]
        if self.background == 0 && mpv.get("sub-border-style").is_none() {
            mpv.set("sub-back-color", "#00000000")?;
        }
        Ok(())
    }

    /// The same wish in the words of mpv 0.37. There, a visible back colour is what
    /// makes the box, and the shadow has a colour of its own.
    #[cfg(target_os = "linux")]
    fn apply_older(&self, mpv: &Mpv, name: &str, value: &str) -> Option<Result<()>> {
        match name {
            "sub-outline-size" => Some(mpv.set("sub-border-size", value)),
            "sub-outline-color" => Some(mpv.set("sub-border-color", value)),
            "sub-border-style" => Some(mpv.set("sub-shadow-color", "#B3000000")),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    subtitles: Style,
    /// What to look for online, the most wanted first.
    subtitle_languages: Vec<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { subtitles: Style::default(), subtitle_languages: vec!["fa".into(), "en".into()] }
    }
}

/// Known languages only, each once, and never none.
fn clean_languages(list: Vec<String>) -> Vec<String> {
    let mut clean: Vec<String> = Vec::new();
    for code in list {
        if crate::online_subs::LANGUAGES.iter().any(|(known, ..)| *known == code) && !clean.contains(&code) {
            clean.push(code);
        }
    }
    if clean.is_empty() { Saved::default().subtitle_languages } else { clean }
}

pub struct Settings {
    file: PathBuf,
    saved: Mutex<Saved>,
}

impl Settings {
    /// A missing or damaged file means the usual settings, not an error.
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("settings.json");
        let mut saved: Saved =
            std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        saved.subtitles = saved.subtitles.cleaned();
        saved.subtitle_languages = clean_languages(saved.subtitle_languages);
        Settings { file, saved: Mutex::new(saved) }
    }

    pub fn subtitles(&self) -> Style {
        self.saved.lock().unwrap_or_else(|e| e.into_inner()).subtitles.clone()
    }

    pub fn set_subtitles(&self, style: Style) -> Result<Style> {
        let mut saved = self.saved.lock().unwrap_or_else(|e| e.into_inner());
        saved.subtitles = style.cleaned();
        self.write(&saved)?;
        Ok(saved.subtitles.clone())
    }

    pub fn languages(&self) -> Vec<String> {
        self.saved.lock().unwrap_or_else(|e| e.into_inner()).subtitle_languages.clone()
    }

    pub fn set_languages(&self, list: Vec<String>) -> Result<Vec<String>> {
        let mut saved = self.saved.lock().unwrap_or_else(|e| e.into_inner());
        saved.subtitle_languages = clean_languages(list);
        self.write(&saved)?;
        Ok(saved.subtitle_languages.clone())
    }

    fn write(&self, saved: &Saved) -> Result<()> {
        let text = serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?;
        // Replace the file in one step, so a crash cannot leave half of it.
        let part = self.file.with_extension("json.part");
        std::fs::write(&part, text)
            .and_then(|_| std::fs::rename(&part, &self.file))
            .map_err(|e| format!("the settings could not be saved: {e}"))
    }
}

#[derive(Serialize)]
pub struct Family {
    name: String,
    weights: Vec<u16>,
}

#[derive(Serialize)]
pub struct Fonts {
    bundled: Vec<Family>,
    installed: Vec<String>,
}

pub fn fonts() -> Fonts {
    Fonts {
        bundled: BUNDLED.iter().map(|(n, w)| Family { name: n.to_string(), weights: w.to_vec() }).collect(),
        installed: installed(),
    }
}

/// Names of the installed font families.
fn installed() -> Vec<String> {
    let mut names = system_fonts();
    // "@" marks the vertical twin of an East Asian font in Windows.
    names.retain(|n| !n.is_empty() && !n.starts_with('@') && !BUNDLED.iter().any(|(b, _)| b == n));
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

#[cfg(target_os = "linux")]
fn system_fonts() -> Vec<String> {
    let list = std::process::Command::new("fc-list").args(["--format", "%{family[0]}\n"]).output();
    list.map(|l| String::from_utf8_lossy(&l.stdout).lines().map(|n| n.trim().to_string()).collect()).unwrap_or_default()
}

#[cfg(windows)]
fn system_fonts() -> Vec<String> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumFontFamiliesExW, GetDC, ReleaseDC, DEFAULT_CHARSET, LOGFONTW, TEXTMETRICW,
    };
    unsafe extern "system" fn each(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, list: isize) -> i32 {
        let face = &(*font).lfFaceName;
        let end = face.iter().position(|c| *c == 0).unwrap_or(face.len());
        (*(list as *mut Vec<String>)).push(String::from_utf16_lossy(&face[..end]));
        1
    }
    let mut names: Vec<String> = Vec::new();
    unsafe {
        let mut any: LOGFONTW = std::mem::zeroed();
        any.lfCharSet = DEFAULT_CHARSET;
        let screen = GetDC(std::ptr::null_mut());
        EnumFontFamiliesExW(screen, &any, Some(each), &mut names as *mut _ as isize, 0);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(style: &Style, name: &str) -> String {
        style.properties().into_iter().find(|(n, _)| *n == name).unwrap().1
    }

    #[test]
    fn weights_choose_the_right_face() {
        let face = |font: &str, weight| Style { font: font.into(), weight, ..Default::default() }.face();
        assert_eq!(face("Vazirmatn", 500), ("Vazirmatn Medium".into(), false));
        assert_eq!(face("Vazirmatn", 700), ("Vazirmatn".into(), true));
        // Parastoo has only two weights: the nearest one is used.
        assert_eq!(face("Parastoo", 500), ("Parastoo".into(), false));
        assert_eq!(face("Parastoo", 900), ("Parastoo".into(), true));
        assert_eq!(face("Tahoma", 700), ("Tahoma".into(), true));
    }

    #[test]
    fn a_background_replaces_the_shadow() {
        let plain = Style::default();
        assert_eq!(value(&plain, "sub-border-style"), "outline-and-shadow");
        let boxed = Style { background: 50, background_color: "#102030".into(), ..Default::default() };
        assert_eq!(value(&boxed, "sub-border-style"), "background-box");
        assert_eq!(value(&boxed, "sub-back-color"), "#80102030");
    }

    #[test]
    fn odd_values_are_corrected() {
        let s = Style { font: "\n ".into(), size: f64::NAN, outline: 99.0, color: "red".into(), raise: 250, ..Default::default() }.cleaned();
        assert_eq!((s.font.as_str(), s.size, s.outline, s.color.as_str(), s.raise), ("Vazirmatn", 44.0, 6.0, "#FFFFFF", 80));
        // Multi-byte text must not be cut in the middle of a character.
        assert_eq!(clean_color("#ققق", "#000000"), "#000000");
    }

    #[test]
    fn settings_survive_a_restart_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("binge-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wanted = Style { size: 60.0, color: "#ffee00".into(), ..Default::default() };
        Settings::load(&dir).set_subtitles(wanted).unwrap();
        let again = Settings::load(&dir).subtitles();
        assert_eq!((again.size, again.color.as_str()), (60.0, "#FFEE00"));
        // Files from before there was a choice of languages have none.
        std::fs::write(dir.join("settings.json"), r#"{"subtitles":{"size":60.0}}"#).unwrap();
        assert_eq!(Settings::load(&dir).languages(), ["fa", "en"]);
        Settings::load(&dir).set_languages(vec!["en".into(), "xx".into(), "en".into()]).unwrap();
        assert_eq!((Settings::load(&dir).languages(), Settings::load(&dir).subtitles().size), (vec!["en".to_string()], 60.0));
        std::fs::write(dir.join("settings.json"), "{ not json").unwrap();
        assert_eq!(Settings::load(&dir).subtitles(), Style::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_system_lists_its_fonts() {
        assert!(installed().iter().any(|n| ["Tahoma", "Arial", "DejaVu Sans"].contains(&n.as_str())));
    }
}
