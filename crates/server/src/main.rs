use anyhow::Result;
use firefly_server::{start_server, AppEngine, HeadlessWindowBridge, DEFAULT_PORT};
use firefly_storage::Storage;
use std::path::PathBuf;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "firefly_server=info,info".to_string()),
        )
        .init();

    let data_dir = std::env::var("FIREFLY_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(".firefly-data"));
    let db_path = data_dir.join("firefly_class.db");

    let port: u16 = std::env::var("FIREFLY_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    let web_dir = std::env::var("FIREFLY_WEB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("apps/web/dist"));

    let storage = Storage::open(&db_path)?;
    let engine = Arc::new(AppEngine::new(
        storage,
        Arc::new(HeadlessWindowBridge),
        port,
    ));

    println!("==============================================");
    println!("  Firefly Class (萤火班级) Local Server");
    println!("  Database : {}", db_path.display());
    println!("  Screen   : http://127.0.0.1:{}/screen", port);
    println!("  Admin    : http://127.0.0.1:{}/admin", port);
    println!("  Mobile   : http://127.0.0.1:{}/mobile", port);
    println!("==============================================");

    start_server(engine, port, Some(web_dir)).await
}
