fn main() {
    // Tauri embeds icons/icon.ico into the executable, but does not ask Cargo
    // to rebuild when that file changes. Without this, a new icon stays on disk
    // and the running app keeps the previous one.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build()
}
