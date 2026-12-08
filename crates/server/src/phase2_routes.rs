use crate::{authorize_request, AppEngine};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use firefly_storage::DEFAULT_CLASS_ID;
use serde::Deserialize;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

const MAX_ATTACHMENT_BYTES: usize = 5 * 1024 * 1024; // 5MB controlled local limit

pub fn phase2_router() -> Router<Arc<AppEngine>> {
    Router::new()
        // Rewards full API & configurable rules
        .route("/api/rewards", get(list_rewards_handler))
        .route("/api/rewards/batch", post(batch_grant_rewards_handler))
        .route("/api/rewards/{id}/revoke", post(revoke_reward_handler))
        .route("/api/rewards/stats", get(reward_stats_handler))
        .route(
            "/api/reward-rules",
            get(list_reward_rules_handler).post(upsert_reward_rule_handler),
        )
        .route("/api/reward-rules/{id}", delete(delete_reward_rule_handler))
        // Assignments CRUD, controlled local attachments, 5-state batch check-in & student history
        .route(
            "/api/assignments",
            get(list_assignments_handler).post(create_assignment_handler),
        )
        .route(
            "/api/assignments/{id}",
            patch(update_assignment_handler).delete(delete_assignment_handler),
        )
        .route(
            "/api/assignments/{id}/submissions",
            get(list_submissions_handler),
        )
        .route(
            "/api/assignments/{id}/submissions/batch",
            put(batch_submissions_handler),
        )
        .route(
            "/api/students/{id}/homework-history",
            get(student_homework_history_handler),
        )
        .route(
            "/api/media/assignments/{filename}",
            get(serve_assignment_media_handler),
        )
}

fn media_assignments_dir(engine: &AppEngine) -> PathBuf {
    engine
        .storage
        .db_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("media")
        .join("assignments")
}

fn sanitize_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("attachment.bin")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '\u{4e00}'..='\u{9fff}') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') {
        "attachment.bin".to_string()
    } else {
        cleaned.chars().take(80).collect()
    }
}

fn decode_base64_clean(input: &str) -> Result<Vec<u8>, String> {
    let raw = input
        .split_once("base64,")
        .map(|(_, b)| b)
        .unwrap_or(input);
    let mut out = Vec::with_capacity((raw.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in raw.bytes() {
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err("附件 Base64 编码格式无效".to_string()),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn save_controlled_attachment(
    engine: &AppEngine,
    filename: &str,
    data_base64: &str,
) -> Result<String, String> {
    let bytes = decode_base64_clean(data_base64)?;
    if bytes.is_empty() {
        return Err("附件内容不能为空".to_string());
    }
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err("附件超过 5MB 本地存储上限".to_string());
    }
    let dir = media_assignments_dir(engine);
    fs::create_dir_all(&dir).map_err(|e| format!("创建附件目录失败: {e}"))?;
    let safe_name = sanitize_filename(filename);
    let stored_name = format!("{}_{}", &Uuid::new_v4().simple().to_string()[..8], safe_name);
    let full_path = dir.join(&stored_name);
    fs::write(&full_path, &bytes).map_err(|e| format!("写入本地附件失败: {e}"))?;
    Ok(format!("assignments/{stored_name}"))
}

// --- Rewards Handlers ---

#[derive(Deserialize)]
struct ListRewardsQuery {
    #[serde(default)]
    include_revoked: bool,
    target_type: Option<String>,
    limit: Option<i64>,
}

async fn list_rewards_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<ListRewardsQuery>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    let lim = q.limit.unwrap_or(100).clamp(1, 500);
    match engine.storage.list_rewards_history(
        DEFAULT_CLASS_ID,
        q.include_revoked,
        q.target_type.as_deref(),
        lim,
    ) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct BatchGrantRewardBody {
    target_type: String, // student | group
    #[serde(default)]
    student_ids: Vec<String>,
    #[serde(default)]
    group_ids: Vec<String>,
    #[serde(default = "default_one")]
    points: i32,
    #[serde(default = "default_category")]
    category: String,
    reason: String,
}

fn default_one() -> i32 {
    1
}

fn default_category() -> String {
    "red_flower".to_string()
}

async fn batch_grant_rewards_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<BatchGrantRewardBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let target_count = if body.target_type == "group" {
        body.group_ids.len()
    } else {
        body.student_ids.len()
    };
    if target_count == 0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "请至少选择一名学生或一个小组" })),
        )
            .into_response();
    }
    match engine.storage.batch_grant_rewards(
        DEFAULT_CLASS_ID,
        &body.target_type,
        &body.student_ids,
        &body.group_ids,
        body.points,
        &body.category,
        &body.reason,
    ) {
        Ok(records) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "batch_grant_rewards",
                "{}",
                "applied",
                &format!(
                    "批量发放 {} 条激励记录（每条 +{}，理由：{}）",
                    records.len(),
                    body.points.clamp(1, 20),
                    body.reason.trim()
                ),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(records)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn revoke_reward_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.revoke_reward(&id) {
        Ok(true) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "revoke_reward",
                "{}",
                "applied",
                &format!("已撤销红花记录 {}", id),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn reward_stats_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.get_reward_stats(DEFAULT_CLASS_ID) {
        Ok(stats) => Json(stats).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn list_reward_rules_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.list_reward_rules(DEFAULT_CLASS_ID) {
        Ok(rules) => Json(rules).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpsertRewardRuleBody {
    id: Option<String>,
    name: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default = "default_both")]
    target_type: String,
    #[serde(default = "default_one")]
    default_points: i32,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_both() -> String {
    "both".to_string()
}

fn default_true() -> bool {
    true
}

async fn upsert_reward_rule_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpsertRewardRuleBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if body.name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "奖励规则名称不能为空" })),
        )
            .into_response();
    }
    match engine.storage.upsert_reward_rule(
        DEFAULT_CLASS_ID,
        body.id.as_deref(),
        body.name.trim(),
        &body.category,
        &body.target_type,
        body.default_points,
        body.enabled,
    ) {
        Ok(rule) => Json(rule).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_reward_rule_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_reward_rule(&id) {
        Ok(true) => Json(serde_json::json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

// --- Assignments & 5-State Submissions Handlers ---

#[derive(Deserialize)]
struct ListAssignmentsQuery {
    date: Option<String>,
    subject_id: Option<String>,
}

async fn list_assignments_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<ListAssignmentsQuery>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.list_assignments_filtered(
        DEFAULT_CLASS_ID,
        q.date.as_deref(),
        q.subject_id.as_deref(),
    ) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct AttachmentPayload {
    filename: String,
    data_base64: String,
}

#[derive(Deserialize)]
struct CreateAssignmentBody {
    subject_id: String,
    title: String,
    description: String,
    assign_date: String,
    due_at: String,
    attachment: Option<AttachmentPayload>,
}

async fn create_assignment_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateAssignmentBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if body.title.trim().is_empty() || body.subject_id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "学科与作业标题不能为空" })),
        )
            .into_response();
    }

    let attachment_path = if let Some(att) = body.attachment {
        match save_controlled_attachment(&engine, &att.filename, &att.data_base64) {
            Ok(p) => Some(p),
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": msg })),
                )
                    .into_response();
            }
        }
    } else {
        None
    };

    match engine.storage.create_assignment(
        DEFAULT_CLASS_ID,
        body.subject_id.trim(),
        body.title.trim(),
        body.description.trim(),
        body.assign_date.trim(),
        body.due_at.trim(),
        attachment_path.as_deref(),
    ) {
        Ok(asg) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "create_assignment",
                "{}",
                "applied",
                &format!("发布 {} 作业「{}」", asg.subject_name, asg.title),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(asg)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateAssignmentBody {
    subject_id: String,
    title: String,
    description: String,
    assign_date: String,
    due_at: String,
    attachment_path: Option<String>,
    attachment: Option<AttachmentPayload>,
}

async fn update_assignment_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateAssignmentBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    let att_path = if let Some(att) = body.attachment {
        match save_controlled_attachment(&engine, &att.filename, &att.data_base64) {
            Ok(p) => Some(p),
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": msg })),
                )
                    .into_response();
            }
        }
    } else {
        body.attachment_path
    };

    match engine.storage.update_assignment(
        &id,
        body.subject_id.trim(),
        body.title.trim(),
        body.description.trim(),
        body.assign_date.trim(),
        body.due_at.trim(),
        att_path.as_deref(),
    ) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_assignment_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_assignment(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn list_submissions_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine
        .storage
        .list_assignment_submissions(DEFAULT_CLASS_ID, &id)
    {
        Ok(rows) => Json(rows).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct BatchSubmissionsBody {
    #[serde(default)]
    student_ids: Vec<String>,
    group_id: Option<String>,
    #[serde(default)]
    all_active: bool,
    status: String, // pending | submitted | missing | makeup | excused
    note: Option<String>,
}

async fn batch_submissions_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<BatchSubmissionsBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };

    let target_ids = if body.all_active {
        engine
            .storage
            .list_students_filtered(DEFAULT_CLASS_ID, false)
            .map(|list| list.into_iter().map(|s| s.id).collect())
            .unwrap_or_default()
    } else if let Some(ref gid) = body.group_id {
        engine
            .storage
            .list_student_ids_by_group(DEFAULT_CLASS_ID, gid)
            .unwrap_or_default()
    } else {
        body.student_ids
    };

    if target_ids.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "未选择任何学生或小组" })),
        )
            .into_response();
    }

    match engine
        .storage
        .batch_upsert_submissions(&id, &target_ids, body.status.trim(), body.note.as_deref())
    {
        Ok(updated) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "batch_homework_checkin",
                "{}",
                "applied",
                &format!("作业 {} 批量登记 {} 名学生为 {}", id, updated, body.status),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true, "updated": updated })).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn student_homework_history_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine
        .storage
        .get_student_homework_history(DEFAULT_CLASS_ID, &id)
    {
        Ok(Some(hist)) => Json(hist).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn serve_assignment_media_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(filename): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    // Strictly prevent path traversal
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let full_path = media_assignments_dir(&engine).join(&filename);
    match fs::read(&full_path) {
        Ok(bytes) => {
            let ct = if filename.ends_with(".png") {
                "image/png"
            } else if filename.ends_with(".jpg") || filename.ends_with(".jpeg") {
                "image/jpeg"
            } else if filename.ends_with(".pdf") {
                "application/pdf"
            } else if filename.ends_with(".txt") || filename.ends_with(".md") {
                "text/plain; charset=utf-8"
            } else {
                "application/octet-stream"
            };
            ([(header::CONTENT_TYPE, ct)], bytes).into_response()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64_and_sanitizes_filenames() {
        let decoded = decode_base64_clean("data:text/plain;base64,SGVsbG8gRmlyZWZseQ==").unwrap();
        assert_eq!(String::from_utf8(decoded).unwrap(), "Hello Firefly");
        assert_eq!(sanitize_filename("../../evil/作业说明.txt"), "作业说明.txt");
    }
}
