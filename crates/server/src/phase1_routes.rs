use crate::{authorize_request, AppEngine};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use firefly_core::{DisplayConfig, TimetableBundle};
use firefly_storage::DEFAULT_CLASS_ID;
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;

pub fn phase1_router() -> Router<Arc<AppEngine>> {
    Router::new()
        // Class info & Display configuration
        .route("/api/class", patch(update_class_handler))
        .route(
            "/api/display/config",
            get(get_display_config_handler).put(update_display_config_handler),
        )
        .route("/api/display/monitors", get(list_monitors_handler))
        // Students & Groups CRUD + CSV IO
        .route("/api/students", post(create_student_handler))
        .route("/api/students/{id}", patch(update_student_handler))
        .route("/api/students/import-csv", post(import_students_csv_handler))
        .route("/api/students/export-csv", get(export_students_csv_handler))
        .route("/api/groups", post(create_group_handler))
        .route(
            "/api/groups/{id}",
            patch(update_group_handler).delete(delete_group_handler),
        )
        // Timetable, Subjects, Time Slots, Overrides & JSON/CSV IO
        .route("/api/timetable", get(get_timetable_handler))
        .route("/api/timetable/term-start", put(set_term_start_handler))
        .route("/api/timetable/cell", put(upsert_timetable_cell_handler))
        .route("/api/timetable/export-json", get(export_timetable_json_handler))
        .route("/api/timetable/import-json", post(import_timetable_json_handler))
        .route("/api/timetable/export-csv", get(export_timetable_csv_handler))
        .route("/api/timetable/import-csv", post(import_timetable_csv_handler))
        .route("/api/subjects", post(upsert_subject_handler))
        .route("/api/subjects/{id}", delete(delete_subject_handler))
        .route("/api/time-slots", post(upsert_time_slot_handler))
        .route("/api/time-slots/{id}", delete(delete_time_slot_handler))
        .route("/api/schedule-overrides", post(create_override_handler))
        .route("/api/schedule-overrides/{id}", delete(delete_override_handler))
        // Announcements delete
        .route("/api/announcements/{id}", delete(delete_announcement_handler))
        // Countdowns full CRUD
        .route(
            "/api/countdowns",
            get(list_countdowns_handler).post(create_countdown_handler),
        )
        .route(
            "/api/countdowns/{id}",
            patch(update_countdown_handler).delete(delete_countdown_handler),
        )
}

#[derive(Deserialize)]
struct UpdateClassBody {
    name: String,
    grade: String,
    academic_year: String,
    motto: String,
}

async fn update_class_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpdateClassBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if body.name.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "班级名称不能为空" }))).into_response();
    }
    match engine.storage.update_class_info(
        DEFAULT_CLASS_ID,
        body.name.trim(),
        body.grade.trim(),
        body.academic_year.trim(),
        body.motto.trim(),
    ) {
        Ok(info) => {
            engine.broadcast_dashboard();
            Json(info).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_display_config_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    Json(engine.storage.get_display_config()).into_response()
}

async fn update_display_config_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(mut cfg): Json<DisplayConfig>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    cfg.font_scale = cfg.font_scale.clamp(0.85, 1.4);
    if !matches!(
        cfg.theme.as_str(),
        "firefly_warm" | "classroom_high_contrast" | "evening_dark"
    ) {
        cfg.theme = "firefly_warm".to_string();
    }
    if !matches!(cfg.layout.as_str(), "standard" | "compact") {
        cfg.layout = "standard".to_string();
    }

    if let Err(e) = engine.storage.set_display_config(&cfg) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }
    {
        let mut s = engine.screen_state.lock().unwrap();
        s.font_scale = cfg.font_scale;
        s.display_config = cfg.clone();
    }
    let monitor_msg = engine.window_bridge.apply_target_display(&cfg.target_display);
    let _ = engine.storage.record_operation_log(
        None,
        &actor,
        "update_display_config",
        "{}",
        "applied",
        &format!(
            "大屏外观已更新（主题：{}，布局：{}，字号：{:.0}%，显示器：{}）",
            cfg.theme,
            cfg.layout,
            cfg.font_scale * 100.0,
            monitor_msg
        ),
    );
    engine.broadcast_dashboard();
    Json(serde_json::json!({ "config": cfg, "monitor_note": monitor_msg })).into_response()
}

async fn list_monitors_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    Json(engine.window_bridge.list_monitors()).into_response()
}

// --- Students & Groups ---

#[derive(Deserialize)]
struct CreateStudentBody {
    student_no: String,
    name: String,
    #[serde(default = "default_gender")]
    gender: String,
    group_id: Option<String>,
}

fn default_gender() -> String {
    "U".to_string()
}

async fn create_student_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateStudentBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if body.student_no.trim().is_empty() || body.name.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "学号与姓名不能为空" }))).into_response();
    }
    match engine.storage.create_student(
        DEFAULT_CLASS_ID,
        body.student_no.trim(),
        body.name.trim(),
        body.gender.trim(),
        body.group_id.as_deref(),
    ) {
        Ok(stu) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "create_student",
                "{}",
                "applied",
                &format!("新增学生 #{} {}", stu.student_no, stu.name),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(stu)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateStudentBody {
    student_no: String,
    name: String,
    gender: String,
    group_id: Option<String>,
    #[serde(default = "default_true")]
    active: bool,
}

fn default_true() -> bool {
    true
}

async fn update_student_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateStudentBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.update_student(
        &id,
        body.student_no.trim(),
        body.name.trim(),
        body.gender.trim(),
        body.group_id.as_deref(),
        body.active,
    ) {
        Ok(true) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "update_student",
                "{}",
                "applied",
                &format!("更新学生 {}（学号 #{}，保留历史关联）", body.name.trim(), body.student_no.trim()),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CsvImportBody {
    csv: String,
}

async fn import_students_csv_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CsvImportBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.import_students_csv(DEFAULT_CLASS_ID, &body.csv) {
        Ok((created, updated)) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "import_students_csv",
                "{}",
                "applied",
                &format!("CSV 导入学生完成：新增 {} 人，更新 {} 人", created, updated),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "created": created, "updated": updated })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn export_students_csv_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.export_students_csv(DEFAULT_CLASS_ID) {
        Ok(csv) => (
            [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
            csv,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateGroupBody {
    name: String,
    #[serde(default = "default_color")]
    color: String,
}

fn default_color() -> String {
    "#d97706".to_string()
}

async fn create_group_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateGroupBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if body.name.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "小组名称不能为空" }))).into_response();
    }
    match engine.storage.create_group(DEFAULT_CLASS_ID, body.name.trim(), body.color.trim()) {
        Ok(g) => (StatusCode::CREATED, Json(g)).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateGroupBody {
    name: String,
    color: String,
    sort_order: Option<i32>,
}

async fn update_group_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateGroupBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.update_group(&id, body.name.trim(), body.color.trim(), body.sort_order) {
        Ok(true) => Json(serde_json::json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_group_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_group(&id) {
        Ok(true) => Json(serde_json::json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

// --- Timetable, Subjects, Time Slots & Overrides ---

async fn get_timetable_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.get_timetable_bundle(DEFAULT_CLASS_ID) {
        Ok(bundle) => Json(bundle).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct TermStartBody {
    term_start_date: String,
}

async fn set_term_start_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<TermStartBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.set_term_start_date(&body.term_start_date) {
        Ok(()) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "term_start_date": body.term_start_date })).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpsertSubjectBody {
    id: Option<String>,
    name: String,
    short_name: String,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default)]
    prep_note: String,
}

async fn upsert_subject_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpsertSubjectBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if body.name.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "学科名称不能为空" }))).into_response();
    }
    let short = if body.short_name.trim().is_empty() {
        body.name.trim().chars().next().map(|c| c.to_string()).unwrap_or_default()
    } else {
        body.short_name.trim().to_string()
    };
    match engine.storage.upsert_subject(
        DEFAULT_CLASS_ID,
        body.id.as_deref(),
        body.name.trim(),
        &short,
        body.color.trim(),
        body.prep_note.trim(),
    ) {
        Ok(sub) => {
            engine.broadcast_dashboard();
            Json(sub).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_subject_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_subject(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpsertTimeSlotBody {
    id: Option<String>,
    name: String,
    #[serde(default = "default_slot_type")]
    slot_type: String,
    start_time: String,
    end_time: String,
    sort_order: i32,
}

fn default_slot_type() -> String {
    "class".to_string()
}

async fn upsert_time_slot_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpsertTimeSlotBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.upsert_time_slot(
        DEFAULT_CLASS_ID,
        body.id.as_deref(),
        body.name.trim(),
        body.slot_type.trim(),
        body.start_time.trim(),
        body.end_time.trim(),
        body.sort_order,
    ) {
        Ok(slot) => {
            engine.broadcast_dashboard();
            Json(slot).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_time_slot_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_time_slot(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpsertTimetableCellBody {
    weekday: i32,
    #[serde(default = "default_parity")]
    week_parity: String,
    time_slot_id: String,
    subject_id: Option<String>,
    #[serde(default)]
    room: String,
}

fn default_parity() -> String {
    "all".to_string()
}

async fn upsert_timetable_cell_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpsertTimetableCellBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if !(1..=7).contains(&body.weekday) {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "星期必须在 1-7 之间" }))).into_response();
    }
    match engine.storage.upsert_timetable_cell(
        DEFAULT_CLASS_ID,
        body.weekday,
        &body.week_parity,
        &body.time_slot_id,
        body.subject_id.as_deref(),
        body.room.trim(),
    ) {
        Ok(()) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateOverrideBody {
    override_date: String,
    #[serde(default = "default_all_slot")]
    time_slot_id: String,
    override_type: String,
    subject_id: Option<String>,
    #[serde(default)]
    note: String,
}

fn default_all_slot() -> String {
    "__all__".to_string()
}

async fn create_override_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateOverrideBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.create_schedule_override(
        DEFAULT_CLASS_ID,
        body.override_date.trim(),
        body.time_slot_id.trim(),
        body.override_type.trim(),
        body.subject_id.as_deref(),
        body.note.trim(),
    ) {
        Ok(ov) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "create_schedule_override",
                "{}",
                "applied",
                &format!("添加 {} 临时调课/特殊作息（{}）", ov.override_date, ov.override_type),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(ov)).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn delete_override_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_schedule_override(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn export_timetable_json_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.get_timetable_bundle(DEFAULT_CLASS_ID) {
        Ok(b) => Json(b).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn import_timetable_json_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(bundle): Json<TimetableBundle>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.import_timetable_bundle(DEFAULT_CLASS_ID, &bundle) {
        Ok(()) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "import_timetable_json",
                "{}",
                "applied",
                &format!("JSON 导入课表成功（{} 条排课）", bundle.entries.len()),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true, "entries": bundle.entries.len() })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn export_timetable_csv_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.export_timetable_csv(DEFAULT_CLASS_ID) {
        Ok(csv) => ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn import_timetable_csv_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CsvImportBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.import_timetable_csv(DEFAULT_CLASS_ID, &body.csv) {
        Ok(imported) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "import_timetable_csv",
                "{}",
                "applied",
                &format!("CSV 导入课表完成：更新 {} 节排课", imported),
            );
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "imported": imported })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e.to_string() }))).into_response(),
    }
}

// --- Announcements Delete ---

async fn delete_announcement_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_announcement(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

// --- Countdowns CRUD ---

async fn list_countdowns_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let _ = engine
        .storage
        .auto_archive_expired_countdowns(DEFAULT_CLASS_ID, &today);
    match engine.storage.list_countdowns_all(DEFAULT_CLASS_ID, true) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateCountdownBody {
    title: String,
    target_date: String,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default)]
    priority: i32,
    #[serde(default)]
    is_featured: bool,
}

async fn create_countdown_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateCountdownBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    if body.title.trim().is_empty() || body.target_date.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "名称与目标日期不能为空" }))).into_response();
    }
    match engine.storage.create_countdown(
        DEFAULT_CLASS_ID,
        body.title.trim(),
        body.target_date.trim(),
        body.color.trim(),
        body.priority,
        body.is_featured,
    ) {
        Ok(cd) => {
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(cd)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateCountdownBody {
    title: String,
    target_date: String,
    color: String,
    priority: i32,
    is_featured: bool,
    archived: bool,
}

async fn update_countdown_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateCountdownBody>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.update_countdown(
        DEFAULT_CLASS_ID,
        &id,
        body.title.trim(),
        body.target_date.trim(),
        body.color.trim(),
        body.priority,
        body.is_featured,
        body.archived,
    ) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_countdown_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = authorize_request(&engine, addr, &headers, None) {
        return r;
    }
    match engine.storage.delete_countdown(&id) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
