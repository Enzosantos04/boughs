fn main() {
    // `sqlx::migrate!` embeds the files in the binary.
    println!("cargo:rerun-if-changed=migrations");
    tauri_build::build()
}
