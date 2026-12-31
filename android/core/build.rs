fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Tells the shared code that the window, mpv and Tauri of the desktop version are not there.
    println!("cargo:rustc-cfg=binge_tv");
    println!("cargo:rustc-check-cfg=cfg(binge_tv)");
}
