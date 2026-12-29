# What Binge is built on

| Part | Licence | Source |
|---|---|---|
| libmpv (`libmpv-2.dll`), with FFmpeg, libplacebo, libass and others inside | GPL-2.0-or-later / GPL-3.0 | [mpv](https://github.com/mpv-player/mpv) at commit `afd386480c`, built by [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210), whose release holds the build scripts and versions |
| On Linux: libmpv, WebKitGTK and GTK | GPL-2.0-or-later, LGPL | The packages use those of your system. The AppImage carries the ones of Ubuntu 24.04, unchanged; [their source](https://packages.ubuntu.com/source/noble/) is at Ubuntu |
| Vazirmatn, Sahel, Shabnam, Samim, Parastoo | see `public/fonts/LICENSE-*.txt` | Saber Rastikerdar |
| Readex Pro | SIL Open Font License 1.1 | [Fontsource](https://fontsource.org/fonts/readex-pro) |
| Tauri, wry | MIT / Apache-2.0 | [tauri-apps](https://github.com/tauri-apps) |
| Svelte, Vite, Lucide | MIT, ISC | [sveltejs](https://github.com/sveltejs/svelte), [vitejs](https://github.com/vitejs/vite), [lucide](https://github.com/lucide-icons/lucide) |

All Rust and JavaScript packages with their exact versions are in `src-tauri/Cargo.lock` and `package-lock.json`.
