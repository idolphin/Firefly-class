use anyhow::Result;
use firefly_server::{start_server, AppEngine, HeadlessHostBridge, DEFAULT_PORT};
use firefly_storage::Storage;
use std::path::PathBuf;
use std::sync::Arc;

fn resolve_web_dist() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("FIREFLY_WEB_DIR") {
        let pb = PathBuf::from(dir);
        if pb.join("index.html").is_file() {
            return Some(pb);
        }
    }
    for candidate in [PathBuf::from("apps/web/dist"), PathBuf::from("../web/dist")] {
        if candidate.join("index.html").is_file() {
            return Some(candidate);
        }
    }
    None
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "firefly_server=info,info".to_string()),
        )
        .init();

    let port: u16 = std::env::var("FIREFLY_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    let data_dir = std::env::var("FIREFLY_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(".firefly-board-data"));
    let db_path = data_dir.join("firefly_board.db");

    let storage = Storage::open(&db_path)?;
    let engine = Arc::new(AppEngine::new(storage, Arc::new(HeadlessHostBridge), port));
    start_server(engine, port, resolve_web_dist()).await
}
