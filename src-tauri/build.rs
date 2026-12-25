fn main() {
    // `sqlx::migrate!` embute os arquivos no binário.
    println!("cargo:rerun-if-changed=migrations");
    tauri_build::build()
}
