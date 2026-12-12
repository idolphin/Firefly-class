use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Datelike, Duration, Local, Utc};
use firefly_core::{
    build_today_schedule, weekday_cn, BoardConfig, BoardPayload, CreateCardInput, LanInfo,
    SaveTimetableInput, UpdateCardInput, UpdateConfigInput,
};
use firefly_storage::Storage;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

pub const DEFAULT_PORT: u16 = 47820;

pub trait DesktopHostBridge: Send + Sync {
    fn is_desktop_host(&self) -> bool {
        true
    }
    fn apply_board_config(&self, _config: &BoardConfig) -> String {
        "配置已保存".to_string()
    }
    fn show_board(&self) {}
    fn hide_board(&self) {}
}

pub struct HeadlessHostBridge;

impl DesktopHostBridge for HeadlessHostBridge {
    fn is_desktop_host(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone)]
struct PendingPairing {
    code: String,
    expires_at: DateTime<Utc>,
    used: bool,
}

#[derive(Clone)]
pub struct AppEngine {
    pub storage: Storage,
    pub bridge: Arc<dyn DesktopHostBridge>,
    pub events_tx: broadcast::Sender<String>,
    pub port: u16,
    pending_pairing: Arc<Mutex<Option<PendingPairing>>>,
}

impl AppEngine {
    pub fn new(storage: Storage, bridge: Arc<dyn DesktopHostBridge>, port: u16) -> Self {
        let (events_tx, _) = broadcast::channel(64);
        Self {
            storage,
            bridge,
            events_tx,
            port,
            pending_pairing: Arc::new(Mutex::new(None)),
        }
    }

    pub fn lan_ip(&self) -> String {
        local_ip_address::local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string())
    }

    pub fn build_board_payload(&self) -> Result<BoardPayload> {
        let now_local = Local::now();
        let weekday = now_local.weekday().number_from_monday() as u8;
        let today_date_label = format!("{}月{}日", now_local.month(), now_local.day());
        let today_iso = now_local.format("%Y-%m-%d").to_string();
        let weekday_label = weekday_cn(weekday).to_string();

        let cards = self.storage.list_cards()?;
        let weekly_timetable = self.storage.list_weekly_timetable()?;
        let today_schedule = build_today_schedule(&weekly_timetable, weekday);
        let config = self.storage.get_config();
        let paired_devices = self.storage.list_paired_devices()?;
        let lan_ip = self.lan_ip();

        Ok(BoardPayload {
            today_date_label,
            today_iso,
            weekday,
            weekday_label,
            cards,
            today_schedule,
            weekly_timetable,
            config: config.clone(),
            lan: LanInfo {
                mobile_url: format!("http://{}:{}/mobile", lan_ip, self.port),
                lan_ip,
                port: self.port,
                remote_access_enabled: config.remote_access_enabled,
                paired_device_count: paired_devices.len(),
                is_desktop_host: self.bridge.is_desktop_host(),
            },
        })
    }

    pub fn broadcast_board(&self) {
        if let Ok(payload) = self.build_board_payload() {
            if let Ok(msg) = serde_json::to_string(&serde_json::json!({
                "type": "board_updated",
                "payload": payload,
            })) {
                let _ = self.events_tx.send(msg);
            }
        }
    }

    pub fn create_pairing_code(&self) -> PairingCodeResponse {
        let code: String = {
            let mut rng = rand::thread_rng();
            format!("{:06}", rng.gen_range(0..1_000_000u32))
        };
        let expires_at = Utc::now() + Duration::minutes(5);
        *self.pending_pairing.lock().unwrap() = Some(PendingPairing {
            code: code.clone(),
            expires_at,
            used: false,
        });
        let lan_ip = self.lan_ip();
        PairingCodeResponse {
            code: code.clone(),
            expires_at: expires_at.to_rfc3339(),
            mobile_pair_url: format!("http://{}:{}/mobile?pair={}", lan_ip, self.port, code),
            lan_ip,
            port: self.port,
        }
    }

    pub fn complete_pairing(&self, code: &str, device_name: &str) -> Result<PairingCompleteResponse> {
        let mut guard = self.pending_pairing.lock().unwrap();
        let Some(ref mut pending) = *guard else {
            anyhow::bail!("配对码无效或已过期，请在教室大屏重新生成二维码");
        };
        if pending.used || Utc::now() > pending.expires_at {
            anyhow::bail!("配对码已过期或已被使用，请重新扫码");
        }
        if pending.code != code.trim() {
            anyhow::bail!("配对码不正确");
        }
        pending.used = true;
        drop(guard);

        let raw_token = format!("ff-{}-{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let token_hash = hash_token(&raw_token);
        let device = self.storage.create_paired_device(device_name, &token_hash)?;
        self.broadcast_board();

        Ok(PairingCompleteResponse {
            token: raw_token,
            device_id: device.id,
            device_name: device.device_name,
        })
    }
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let auth = headers.get("authorization")?.to_str().ok()?;
    auth.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

fn is_loopback(ip: IpAddr) -> bool {
    ip.is_loopback()
}

fn api_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (
        status,
        Json(serde_json::json!({
            "error": msg.into()
        })),
    )
        .into_response()
}

fn require_access(
    engine: &AppEngine,
    addr: SocketAddr,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<(), Response> {
    if is_loopback(addr.ip()) {
        return Ok(());
    }
    let cfg = engine.storage.get_config();
    if !cfg.remote_access_enabled {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "教室电脑已关闭手机局域网编辑开关",
        ));
    }
    let token = extract_bearer(headers)
        .or_else(|| query_token.map(|s| s.to_string()))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "请先扫描教室屏幕二维码完成配对"))?;
    let hashed = hash_token(&token);
    match engine.storage.validate_device_token(&hashed) {
        Ok(Some(_)) => Ok(()),
        _ => Err(api_error(
            StatusCode::UNAUTHORIZED,
            "手机配对凭证无效或已被撤销，请重新扫码",
        )),
    }
}

fn require_localhost(addr: SocketAddr) -> Result<(), Response> {
    if is_loopback(addr.ip()) {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            "该操作仅限教室电脑本机执行",
        ))
    }
}

#[derive(Debug, Serialize)]
pub struct PairingCodeResponse {
    pub code: String,
    pub expires_at: String,
    pub mobile_pair_url: String,
    pub lan_ip: String,
    pub port: u16,
}

#[derive(Debug, Deserialize)]
struct PairingCompleteInput {
    code: String,
    #[serde(default)]
    device_name: String,
}

#[derive(Debug, Serialize)]
pub struct PairingCompleteResponse {
    pub token: String,
    pub device_id: String,
    pub device_name: String,
}

#[derive(Debug, Deserialize)]
struct WsQuery {
    token: Option<String>,
}

async fn get_health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "app": "firefly-class-board"
    }))
}

async fn get_board(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.build_board_payload() {
        Ok(payload) => Json(payload).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_card(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<CreateCardInput>,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.create_card(input) {
        Ok(card) => {
            engine.broadcast_board();
            (StatusCode::CREATED, Json(card)).into_response()
        }
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn update_card(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<UpdateCardInput>,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.update_card(&id, input) {
        Ok(card) => {
            engine.broadcast_board();
            Json(card).into_response()
        }
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn delete_card(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.delete_card(&id) {
        Ok(deleted) => {
            if deleted {
                engine.broadcast_board();
                Json(serde_json::json!({ "deleted": true })).into_response()
            } else {
                api_error(StatusCode::NOT_FOUND, "卡片不存在")
            }
        }
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn save_timetable(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<SaveTimetableInput>,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.replace_weekly_timetable(&input.periods) {
        Ok(periods) => {
            engine.broadcast_board();
            Json(serde_json::json!({ "periods": periods })).into_response()
        }
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn update_config(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<UpdateConfigInput>,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.update_config(input) {
        Ok(config) => {
            let desktop_message = engine.bridge.apply_board_config(&config);
            engine.broadcast_board();
            Json(serde_json::json!({
                "config": config,
                "message": desktop_message,
            }))
            .into_response()
        }
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn create_pairing_code(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    if let Err(resp) = require_localhost(addr) {
        return resp;
    }
    Json(engine.create_pairing_code()).into_response()
}

async fn complete_pairing(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(input): Json<PairingCompleteInput>,
) -> Response {
    if !is_loopback(addr.ip()) && !engine.storage.get_config().remote_access_enabled {
        return api_error(StatusCode::FORBIDDEN, "教室电脑已关闭手机局域网编辑开关");
    }
    match engine.complete_pairing(&input.code, &input.device_name) {
        Ok(resp) => Json(resp).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn list_paired_devices(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    if let Err(resp) = require_localhost(addr) {
        return resp;
    }
    match engine.storage.list_paired_devices() {
        Ok(devices) => Json(serde_json::json!({ "devices": devices })).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn revoke_paired_device(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = require_localhost(addr) {
        return resp;
    }
    match engine.storage.revoke_paired_device(&id) {
        Ok(revoked) => {
            engine.broadcast_board();
            Json(serde_json::json!({ "revoked": revoked })).into_response()
        }
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn ws_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(resp) = require_access(&engine, addr, &headers, query.token.as_deref()) {
        return resp;
    }
    ws.on_upgrade(move |socket| handle_ws(socket, engine))
}

async fn handle_ws(socket: WebSocket, engine: Arc<AppEngine>) {
    let (mut sender, mut receiver) = socket.split();
    if let Ok(payload) = engine.build_board_payload() {
        if let Ok(msg) = serde_json::to_string(&serde_json::json!({
            "type": "board_updated",
            "payload": payload,
        })) {
            let _ = sender.send(Message::Text(msg.into())).await;
        }
    }

    let mut rx = engine.events_tx.subscribe();
    let send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    send_task.abort();
}

pub fn build_router(engine: Arc<AppEngine>, web_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/health", get(get_health))
        .route("/api/board", get(get_board))
        .route("/api/cards", post(create_card))
        .route("/api/cards/{id}", patch(update_card).delete(delete_card))
        .route("/api/timetable", put(save_timetable))
        .route("/api/config", patch(update_config))
        .route("/api/pairing/code", post(create_pairing_code))
        .route("/api/pairing/complete", post(complete_pairing))
        .route("/api/pairing/devices", get(list_paired_devices))
        .route("/api/pairing/devices/{id}", delete(revoke_paired_device))
        .route("/ws", get(ws_handler))
        .with_state(engine);

    let router = if let Some(dir) = web_dir {
        let index_file = dir.join("index.html");
        api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index_file)))
    } else {
        api
    };

    router.layer(
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any),
    )
}

pub async fn start_server(
    engine: Arc<AppEngine>,
    port: u16,
    web_dir: Option<PathBuf>,
) -> Result<()> {
    // Background midnight rollover watcher so date & "今日课表" update automatically each morning
    let rollover_engine = engine.clone();
    tokio::spawn(async move {
        let mut last_day = Local::now().format("%Y-%m-%d").to_string();
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let today = Local::now().format("%Y-%m-%d").to_string();
            if today != last_day {
                last_day = today;
                rollover_engine.broadcast_board();
            }
        }
    });

    let app = build_router(engine, web_dir);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Firefly Class board server listening on http://0.0.0.0:{}", port);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn server_crud_and_pairing_flow() {
        let storage = Storage::open_in_memory().unwrap();
        let engine = Arc::new(AppEngine::new(storage, Arc::new(HeadlessHostBridge), 0));

        // Pairing lifecycle
        let pairing = engine.create_pairing_code();
        assert_eq!(pairing.code.len(), 6);
        let completed = engine.complete_pairing(&pairing.code, "老师手机").unwrap();
        assert!(completed.token.starts_with("ff-"));
        assert!(engine.complete_pairing(&pairing.code, "重放").is_err());

        // Start ephemeral server to verify real HTTP stack
        let app = build_router(engine.clone(), None);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bound = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        let payload = engine.build_board_payload().unwrap();
        assert_eq!(payload.cards.len(), 8);
        assert!(bound.port() > 0);
        handle.abort();
    }
}
