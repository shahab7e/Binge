<h1 align="center">
  <img src="docs/logo.svg" width="112" alt="Binge logo"><br>
  Binge
</h1>

<p align="center"><b>The film and series player Windows and Linux deserve.</b><br>
Point it at your folders. It finds the posters, remembers where you stopped, and plays everything, up to 4K HDR.<br>
Free, open source, written in Rust.</p>

<p align="center">
  <a href="https://github.com/shahab7e/Binge/releases/latest"><img src="https://img.shields.io/github/v/release/shahab7e/Binge?style=flat-square&color=black&label=download" alt="Download the latest version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-black?style=flat-square" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/Linux-deb%20%7C%20rpm%20%7C%20AppImage-black?style=flat-square&logo=linux&logoColor=white" alt="Linux: deb, rpm and AppImage">
  <a href="https://github.com/shahab7e/Binge/releases/tag/tv-0.1.0"><img src="https://img.shields.io/badge/Android%20TV-0.1-black?style=flat-square&logo=androidtv&logoColor=white" alt="Android TV"></a>
  <img src="https://img.shields.io/badge/made%20with-Rust-black?style=flat-square&logo=rust" alt="Made with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/shahab7e/Binge?style=flat-square&color=black" alt="GPL-3.0"></a>
</p>

<p align="center" dir="rtl">پخش‌کننده و کتابخانهٔ فیلم و سریال برای ویندوز، لینوکس و تلویزیون اندروید، رایگان و متن‌باز · <a href="#فارسی">راهنمای فارسی</a></p>

<p align="center"><img src="docs/demo.gif" width="860" alt="Binge: resting on a film changes the whole room, then films, a series and its episodes"></p>

Your films deserve better than a folder full of `Movie.2160p.BluRay.x265-GROUP.mkv`. On a Mac you would use Infuse. On Windows and Linux you had a choice between a great player with no library and a great library that needs a server. **Binge is one small app that is both.**

## Why you'll like it

- ⚡ **It starts now.** After a film has been played once, the next one shows its first picture in about **0.08 seconds**. A folder with 3,000 files is read in **under a second**. The app is a 19 MB Rust program beside the mpv engine, not a server.<sup>1</sup>
- 🎬 **It plays what you have.** Built on [mpv](https://mpv.io) and FFmpeg: MKV, MP4, AVI, TS, Blu-ray folders, H.264, HEVC, AV1, VP9, DTS-HD, TrueHD, 10-bit, HDR10 and more. No codec packs.
- 🎨 **The colours are the film's.** Your graphics card decodes, mpv's best renderer scales. In our measurements the picture differed from the source by less than 0.3 of 255 steps.<sup>1</sup>
- 🖼️ **A library that builds itself.** Posters, backdrops, cast, summaries, episode names and collections from TMDB. It reads messy file names, several versions of one film, anime numbering and Persian names.
- 🌗 **The film sets the mood.** Rest on a title and the whole window takes its colours.
- 💬 **Subtitles done right.** Search and download while you watch, set the font, size, colour and box, shift the timing with a key. Old Windows-1256 Persian files show correctly, and five Persian fonts are included.
- 🙈 **No spoilers.** Episodes you haven't seen are blurred until you want to know.
- 🔒 **Nobody is watching you watch.** No account, no ads, no telemetry. Your files are only read, never renamed, moved or changed.

<table>
  <tr><td><img src="docs/home.jpg" alt="Home screen with Continue watching"></td><td><img src="docs/series.jpg" alt="A series page with seasons and episodes"></td></tr>
  <tr><td><img src="docs/films.jpg" alt="Film library as a wall of posters"></td><td><img src="docs/player.jpg" alt="Player controls with size, zoom and speed over the film"></td></tr>
</table>
<p align="center"><sub>Artwork from TMDB. Posters and stills belong to their owners and only show how a library looks. Binge comes without any films.</sub></p>

## Get it

### Windows

1. Download **`Binge-setup.exe`** from [Releases](https://github.com/shahab7e/Binge/releases/latest) and run it. It needs no administrator.
2. Open Binge and add the folders your videos are in. Local drives, USB drives and network shares (`\\nas\films`) all work.
3. For posters, paste a free TMDB key in **Settings**. Press the little **?** beside it: it walks you through it in two minutes.

Windows 10 or 11, 64-bit. Rather not install anything? Take `Binge-windows.zip`, unzip it anywhere and run `Binge.exe`.

**Double-click a video and it just plays.** Setup adds Binge to *Open with* and leaves your usual player alone. If you want Binge to open all your videos, go to *Settings → Opening videos*. A video opened that way starts straight in the player, in about half a second.<sup>1</sup>

> **"Windows protected your PC"?** The app isn't code-signed, because certificates cost money. Click *More info → Run anyway*, or build it yourself from the source below.

### Linux

| System | File | How |
|---|---|---|
| Ubuntu 24.04+, Debian 13+, Mint 22+ | `Binge-linux-amd64.deb` | `sudo apt install ./Binge-linux-amd64.deb` |
| Fedora | `Binge-linux-x86_64.rpm` | `sudo dnf install ./Binge-linux-x86_64.rpm` |
| Others from 2024 on | `Binge-linux-x86_64.AppImage` | `chmod +x` it and run it |

The packages use the libmpv of your system, so they are small. Binge appears under *Open with* there too, and `binge film.mkv` works in a terminal. X11 and Wayland both work.

> **New, and honest about it.** The Linux version was tested on Ubuntu, Debian and Fedora, on machines without a graphics card. Decoding on Intel, AMD and NVIDIA cards has not been tried by us yet, and HDR films are tone-mapped, not sent to the screen as HDR. If the window stays empty on NVIDIA, start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. [Tell us](https://github.com/shahab7e/Binge/issues) how it goes.

### Android TV

<p align="center"><img src="docs/tv.jpg" width="860" alt="Binge on Android TV: Home and the page of a series, shown with a made-up library"></p>

The same Binge for the sofa: the same pages, colours and library, made for a remote control. It plays from a shared folder of your PC or NAS, or from a USB drive, and needs no server.

1. Get **`Binge-android-tv.apk`** from [its release](https://github.com/shahab7e/Binge/releases/tag/tv-0.1.0) onto the TV, with a USB stick or an app such as *Downloader*, and open it there. Android asks once whether that app may install others.
2. Open Binge, go to **Settings** and point your phone at the square. You type the folder (`\\192.168.1.20\films`), its user name and your keys on the phone, not with the remote.

Android 6 or newer, on 32-bit and 64-bit ARM, so Google TV and most TV boxes. 12 MB.

> **A first version.** It was tried on one Xiaomi TV, where 4K HDR10, Dolby Vision, TrueHD and DTS-HD films played; its present look has only been tested on an emulator so far. Correcting a wrong match and choosing another poster are not there yet, and it does not update itself. If a VPN runs on the TV, allow it to reach your home network. [Tell us](https://github.com/shahab7e/Binge/issues) how it goes.

### Which keys, and why?

Binge has no server of its own, so it asks these services with a key that belongs to you. All of them are optional.

| Key | What you get | Where |
|---|---|---|
| **TMDB** | Posters, cast, summaries, episode names | [themoviedb.org](https://www.themoviedb.org/settings/api) |
| **SubDL** | Subtitles, many in Persian | [subdl.com](https://subdl.com) |
| **OpenSubtitles** | More subtitles, matched to your exact file | [opensubtitles.com](https://www.opensubtitles.com/en/consumers) |

Keys are kept in Windows Credential Manager, on Linux in the keyring of your desktop (GNOME Keyring, KWallet or KeePassXC), or on a TV encrypted with a key of its Android keystore. Only titles, years and episode numbers are sent, plus a fingerprint of the file to OpenSubtitles.

## How it compares

| | Binge | VLC | mpv | Plex / Jellyfin | Infuse |
|---|---|---|---|---|---|
| Runs on Windows and Linux | ✅ | ✅ | ✅ | ✅ | ❌ Apple only |
| Library with posters and cast | ✅ | ❌ | ❌ | ✅ | ✅ |
| Works without a server | ✅ | ✅ | ✅ | ❌ | ✅ |
| Subtitle search while watching | ✅ | with its VLsub extension | with a script | ✅ | ✅ |
| Free and open source | ✅ | ✅ | ✅ | Jellyfin yes, Plex no | ❌ |
| Reaches phones and TVs | Android TV | has apps there | ❌ | ✅ | Apple devices |

If you want to stream to every room and every phone, run Jellyfin. If you sit down at your PC or your TV to watch a film, try Binge.

## Keyboard

| Key | | Key | |
|---|---|---|---|
| `Space` | Play or pause | `←` `→` | 10 seconds back or forward |
| `F` | Full screen | `↑` `↓` | Volume |
| `A` `S` `V` `I` | Audio, subtitles, video, playback info | `[` `]` | Slower, faster |
| `Z` | Fit, fill or stretch | `G` `H` | Subtitles earlier, later |
| `N` `P` | Next or previous episode | `Ctrl F` | Search |

Shortcuts go by the place of the key, so they work with a Persian or any other layout.

## Good to know

- **HDR:** HDR films are tone-mapped on normal screens. On Windows, output to an HDR screen is built in, but has not been tried on many displays yet. Please [tell us](https://github.com/shahab7e/Binge/issues) how yours does.
- **Not there yet:** Plex, Jellyfin and Emby as sources, playlists, skip intro, a mini player, DVD `VIDEO_TS` folders. Ideas and pull requests are welcome.

<details>
<summary><b>Build it yourself</b></summary>

You need [Rust](https://rustup.rs) (stable, MSVC), [Node.js](https://nodejs.org) 22 or newer, and the Visual Studio C++ build tools.

```powershell
git clone https://github.com/shahab7e/Binge
cd Binge
npm install
powershell -ExecutionPolicy Bypass -File tools\get-libmpv.ps1
npx tauri build --bundles nsis
```

The script fetches libmpv and checks it against a SHA-256 hash. The setup file is then in `src-tauri\target\release\bundle\nsis`.

| Folder | What it is |
|---|---|
| `src-tauri/src` | Rust: player, scanner, file name rules, library database, TMDB and subtitle clients |
| `src` | The interface, in Svelte 5 |
| `src-tauri/src/naming.rs` | How a file name becomes a title. If yours is read wrongly, this is the place |

`cargo test --lib` in `src-tauri` runs the tests. On Linux you need `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev` and `libmpv2`, no script, and `npx tauri build`. [linux.yml](.github/workflows/linux.yml) has every step.

The Android TV version is on the branch [`tv`](https://github.com/shahab7e/Binge/tree/tv/android), in Kotlin around the same Rust library; [tv.yml](https://github.com/shahab7e/Binge/blob/tv/.github/workflows/tv.yml) has every step.

How it is put together: Tauri 2 shows the interface in a transparent WebView2 over a native window that libmpv draws into, so the controls float over a real video surface instead of an HTML `<video>`. On Linux a transparent WebKitGTK view lies over a `GtkGLArea` that libmpv renders into.

</details>

## Support

Binge is free and made in spare time. **A ⭐ helps most:** it is how others find it. If it made your evenings better, you can also buy its maker a coffee:

| | Address |
|---|---|
| Bitcoin | `bc1qzlv8u8cc5205kwlk8s95xsz7eusl946hvze0uk` |
| Solana | `AZW2vYQEMj1Cuw5tpGTJ3gPkQ2sDKMrxSoDKwFQGJx8M` |
| BNB Chain (BEP-20) | `0xbC32f485567755977DDd13937534E72eD117B38E` |

QR codes are on the **Support** page inside the app. By the same maker: [Gommage](https://github.com/shahab7e/Gommage), a free Tor VPN for people behind censorship.

## License

[GPL-3.0](LICENSE). What it is built on is listed in [THIRD-PARTY.md](THIRD-PARTY.md).

This product uses the TMDB API but is not endorsed or certified by TMDB. Binge is a player for files you already have: it contains no films and does not find any. It is not affiliated with Infuse, Plex, Jellyfin, VLC, mpv or any streaming service.

<sup>1</sup> Measured on one desktop PC with files on a local drive: 0.08 s is the median from Play to the first picture; the first film of each kind takes up to 1.5 s once. Half a second is from starting Binge with a video to its picture; the very first start takes a few seconds. Colours were compared on SDR and tone-mapped HDR10 test clips. Yours will differ.

---

<div dir="rtl" id="فارسی">

## فارسی

**Binge** پخش‌کننده و کتابخانهٔ فیلم و سریال برای ویندوز، لینوکس و تلویزیون اندروید است؛ رایگان، متن‌باز و نوشته‌شده با Rust. پوشه‌های فیلمتان را نشانش می‌دهید و خودش پوستر، خلاصه، بازیگران و نام قسمت‌ها را پیدا می‌کند، یادش می‌ماند کجا مانده‌اید و تقریباً هر فایلی را، تا 4K و HDR، پخش می‌کند.

- **سریع:** فیلم تقریباً بی‌درنگ باز می‌شود و پوشه‌ای با ۳۰۰۰ فایل در کمتر از یک ثانیه خوانده می‌شود.
- **باکیفیت:** بر پایهٔ mpv، با رمزگشایی روی کارت گرافیک و رنگ‌های وفادار به فایل.
- **زیرنویس فارسی درست:** زیرنویس‌های قدیمی (Windows-1256) درست نشان داده می‌شوند، پنج قلم فارسی همراه برنامه است و هنگام تماشا می‌توانید زیرنویس جست‌وجو و دانلود کنید.
- **بدون لو رفتن داستان:** قسمت‌هایی که ندیده‌اید محو نشان داده می‌شوند.
- **حریم خصوصی:** بدون حساب، تبلیغ و ردیابی. فایل‌های شما فقط خوانده می‌شوند و هرگز جابه‌جا یا تغییر داده نمی‌شوند.

### شروع

۱. فایل `Binge-setup.exe` را از [صفحهٔ دانلود](https://github.com/shahab7e/Binge/releases/latest) بگیرید و نصب کنید. اگر نمی‌خواهید نصب کنید، `Binge-windows.zip` بدون نصب اجرا می‌شود.<br>
۲. Binge را باز کنید و پوشه‌های فیلمتان را بیفزایید.<br>
۳. برای پوسترها، در Settings کلید رایگان TMDB را وارد کنید. علامت **؟** کنار آن قدم‌به‌قدم راهنمایی می‌کند. اگر TMDB باز نشد، DNS دیگری یا فیلترشکن را امتحان کنید.

Binge پس از نصب در «Open with» ویندوز می‌آید و پخش‌کنندهٔ فعلی شما را عوض نمی‌کند. اگر خواستید همهٔ ویدیوها با Binge باز شوند، در Settings بخش Opening videos را ببینید.

**لینوکس:** برای اوبونتو ۲۴.۰۴ و دبیان ۱۳ به بعد فایل `.deb`، برای فدورا فایل `.rpm` و برای بقیه `.AppImage` را از همان صفحه بگیرید. نسخهٔ لینوکس تازه است و هنوز روی کارت‌های گرافیک گوناگون امتحان نشده؛ اگر مشکلی دیدید خبر دهید.

**تلویزیون اندروید:** فایل `Binge-android-tv.apk` را از [این صفحه](https://github.com/shahab7e/Binge/releases/tag/tv-0.1.0) بگیرید و با فلش یا برنامه‌ای مثل Downloader روی تلویزیون نصب کنید. بعد در Settings دوربین گوشی را روی مربع بگیرید و نشانی پوشهٔ اشتراکی و کلیدها را با گوشی وارد کنید. اندروید ۶ به بعد لازم است. این نخستین نسخه است و خودش به‌روز نمی‌شود؛ اگر مشکلی دیدید خبر دهید.

اگر Binge به کارتان آمد، یک ⭐ بزرگ‌ترین کمک است. نشانی‌های حمایت مالی در بخش [Support](#support) آمده است.

</div>
