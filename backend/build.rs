fn main() {
    // `sqlx::migrate!` embeds the directory; a new file alone doesn't trigger a rebuild.
    println!("cargo:rerun-if-changed=migrations");
}
