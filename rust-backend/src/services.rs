
use std::time::Duration;

pub fn http_client(timeout_secs: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .expect("gagal membangun HTTP client")
}

pub fn storage_path(rel: &str) -> std::path::PathBuf {
    let base = std::path::PathBuf::from("storage/app");
    let p = base.join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    p
}
