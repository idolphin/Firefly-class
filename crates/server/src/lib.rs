mod phase1_routes;
mod phase2_routes;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, Local, Utc};
use firefly_core::{
    evaluate_due_rules, evaluate_schedule_with_term, CommandRequest, CommandResult, CommandStatus,
    ControlAction, DashboardPayload, DisplayMode, MonitorDescriptor, ScreenState,
};
use firefly_platform::{detect_fullscreen_app, FullscreenReport, TtsController, TtsVoiceStatus};
use firefly_storage::{Storage, DEFAULT_CLASS_ID};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

pub const DEFAULT_PORT: u16 = 47820;

#[derive(Debug, Clone)]
pub struct WindowApplyOutcome {
    pub status: CommandStatus,
    pub message: String,
}

/// Bridge implemented by the Tauri desktop host so remote/local commands manipulate the real desktop window.
pub trait WindowBridge: Send + Sync {
    fn apply_mode(&self, mode: DisplayMode, force_focus: bool) -> WindowApplyOutcome;
    fn is_desktop_host(&self) -> bool {
        true
    }
    fn autostart_status(&self) -> Option<bool> {
        None
    }
    fn set_autostart(&self, _enabled: bool) -> Result<bool> {
        Ok(false)
    }
    fn list_monitors(&self) -> Vec<MonitorDescriptor> {
        vec![MonitorDescriptor {
            id: "primary".to_string(),
            name: "主显示器（默认）".to_string(),
            width: 1920,
            height: 1080,
            is_primary: true,
        }]
    }
    fn apply_target_display(&self, target_display: &str) -> String {
        format!("已保存目标显示器设置：{}（独立服务端模式下由客户端浏览器窗口决定显示屏幕）", target_display)
    }
}

pub struct HeadlessWindowBridge;

impl WindowBridge for HeadlessWindowBridge {
    fn apply_mode(&self, mode: DisplayMode, _force_focus: bool) -> WindowApplyOutcome {
        WindowApplyOutcome {
            status: CommandStatus::Applied,
            message: format!("状态已切换为 {:?}（独立服务端模式，已同步至所有已连接大屏）", mode),
        }
    }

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
    pub tts: TtsController,
    pub window_bridge: Arc<dyn WindowBridge>,
    pub screen_state: Arc<Mutex<ScreenState>>,
    pub events_tx: broadcast::Sender<String>,
    pub port: u16,
    processed_commands: Arc<Mutex<HashMap<String, CommandResult>>>,
    fired_automation_keys: Arc<Mutex<HashSet<String>>>,
    pending_pairing: Arc<Mutex<Option<PendingPairing>>>,
    rate_limit_buckets: Arc<Mutex<HashMap<(&'static str, IpAddr), VecDeque<DateTime<Utc>>>>>,
    started_at: DateTime<Utc>,
}

impl AppEngine {
    pub fn new(storage: Storage, window_bridge: Arc<dyn WindowBridge>, port: u16) -> Self {
        let (events_tx, _) = broadcast::channel(64);
        let display_config = storage.get_display_config();

        let mut state = ScreenState::default();
        state.font_scale = display_config.font_scale;
        state.display_config = display_config;

        Self {
            storage,
            tts: TtsController::new(),
            window_bridge,
            screen_state: Arc::new(Mutex::new(state)),
            events_tx,
            port,
            processed_commands: Arc::new(Mutex::new(HashMap::new())),
            fired_automation_keys: Arc::new(Mutex::new(HashSet::new())),
            pending_pairing: Arc::new(Mutex::new(None)),
            rate_limit_buckets: Arc::new(Mutex::new(HashMap::new())),
            started_at: Utc::now(),
        }
    }

    pub fn lan_ip(&self) -> String {
        local_ip_address::local_ip()
            .map(|ip| ip.to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string())
    }

    pub fn is_remote_access_enabled(&self) -> bool {
        self.storage
            .get_setting("remote_access_enabled")
            .ok()
            .flatten()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn set_remote_access_enabled(&self, enabled: bool) -> Result<()> {
        self.storage
            .set_setting("remote_access_enabled", &serde_json::Value::Bool(enabled))?;
        self.broadcast_dashboard();
        Ok(())
    }

    pub fn build_dashboard(&self) -> Result<DashboardPayload> {
        let now_local = Local::now().naive_local();
        let today_ymd = now_local.date().format("%Y-%m-%d").to_string();
        let _ = self
            .storage
            .auto_archive_expired_countdowns(DEFAULT_CLASS_ID, &today_ymd);

        let class_info = self.storage.get_class_info(DEFAULT_CLASS_ID)?;
        let slots = self.storage.list_time_slots(DEFAULT_CLASS_ID)?;
        let entries = self.storage.list_timetable_entries(DEFAULT_CLASS_ID)?;
        let subjects = self.storage.list_subjects(DEFAULT_CLASS_ID)?;
        let overrides = self.storage.list_schedule_overrides(DEFAULT_CLASS_ID)?;
        let term_start = self.storage.get_term_start_date();
        let schedule = evaluate_schedule_with_term(
            &slots,
            &entries,
            &subjects,
            &overrides,
            now_local,
            Some(&term_start),
        );
        // Student screen only receives published announcements within their [starts_at, expires_at] window
        let announcements = self
            .storage
            .list_announcements(DEFAULT_CLASS_ID, true)?
            .into_iter()
            .filter(|a| a.is_active_at(now_local))
            .collect();
        let countdowns = self.storage.list_countdowns(DEFAULT_CLASS_ID)?;
        let assignments = self.storage.list_assignments(DEFAULT_CLASS_ID)?;
        let recent_rewards = self.storage.list_recent_rewards(DEFAULT_CLASS_ID, 8)?;
        let weekly_flower_total = self.storage.weekly_flower_total(DEFAULT_CLASS_ID)?;
        let student_count = self.storage.student_count(DEFAULT_CLASS_ID)?;

        let mut screen = self.screen_state.lock().unwrap().clone();
        screen.tts_speaking = self.tts.is_speaking();
        screen.tts_current_text = self.tts.current_text();
        screen.display_config = self.storage.get_display_config();
        screen.font_scale = screen.display_config.font_scale;

        Ok(DashboardPayload {
            class_info,
            screen_state: screen,
            schedule,
            announcements,
            countdowns,
            assignments,
            recent_rewards,
            weekly_flower_total,
            student_count,
            server_time: Utc::now(),
        })
    }

    pub fn broadcast_dashboard(&self) {
        if let Ok(payload) = self.build_dashboard() {
            if let Ok(msg) = serde_json::to_string(&serde_json::json!({
                "type": "dashboard_snapshot",
                "payload": payload
            })) {
                let _ = self.events_tx.send(msg);
            }
        }
    }

    pub fn execute_command(&self, req: CommandRequest, actor: &str) -> CommandResult {
        let now = Utc::now();

        // 1. Idempotency check
        if let Some(prev) = self.processed_commands.lock().unwrap().get(&req.command_id) {
            let mut dup = prev.clone();
            dup.status = CommandStatus::Duplicate;
            dup.message = format!("重复指令已幂等忽略（原结果：{}）", prev.message);
            return dup;
        }

        // 2. Expiry check (never execute expired remote/buffered commands!)
        if let Some(exp) = req.expires_at {
            if exp < now {
                let screen_state = self.screen_state.lock().unwrap().clone();
                let res = CommandResult {
                    command_id: req.command_id.clone(),
                    status: CommandStatus::Expired,
                    message: "指令已超过有效期，已拒绝执行以防过期误播".to_string(),
                    executed_at: now,
                    screen_state,
                };
                let _ = self.storage.record_operation_log(
                    Some(&req.command_id),
                    actor,
                    "expired_command",
                    "{}",
                    "expired",
                    &res.message,
                );
                return res;
            }
        }

        let action_label = serde_json::to_string(&req.action).unwrap_or_else(|_| "unknown".into());
        let (status, message) = self.apply_action(&req.action, now);

        let screen_state = {
            let mut s = self.screen_state.lock().unwrap();
            s.tts_speaking = self.tts.is_speaking();
            s.tts_current_text = self.tts.current_text();
            s.updated_at = now;
            s.clone()
        };

        let result = CommandResult {
            command_id: req.command_id.clone(),
            status,
            message: message.clone(),
            executed_at: now,
            screen_state,
        };

        // Store for idempotency
        {
            let mut map = self.processed_commands.lock().unwrap();
            if map.len() > 500 {
                map.clear();
            }
            map.insert(req.command_id.clone(), result.clone());
        }

        let status_str = serde_json::to_string(&status)
            .unwrap_or_default()
            .trim_matches('"')
            .to_string();
        let _ = self.storage.record_operation_log(
            Some(&req.command_id),
            actor,
            &action_label,
            &action_label,
            &status_str,
            &message,
        );

        self.broadcast_dashboard();
        result
    }

    fn apply_action(&self, action: &ControlAction, now: DateTime<Utc>) -> (CommandStatus, String) {
        match action {
            ControlAction::ShowTodayBoard { force } => {
                let is_full = self.screen_state.lock().unwrap().is_effectively_fullscreen();
                let is_dnd = self.screen_state.lock().unwrap().is_dnd_active(now);
                if !force && is_full {
                    return (
                        CommandStatus::DeferredByFullscreen,
                        "检测到前台全屏授课应用，已避让自动弹出（教师可点击“立即上屏”主动切回）".to_string(),
                    );
                }
                if !force && is_dnd {
                    return (
                        CommandStatus::DeferredByDnd,
                        "当前处于本节免打扰时段，自动弹出已暂停".to_string(),
                    );
                }
                {
                    let mut s = self.screen_state.lock().unwrap();
                    if s.mode != DisplayMode::TodayBoard {
                        s.previous_mode = s.mode;
                    }
                    s.mode = DisplayMode::TodayBoard;
                    s.active_activity = None;
                    s.auto_restore_at = None;
                    s.auto_restore_rule_name = None;
                }
                let outcome = self.window_bridge.apply_mode(DisplayMode::TodayBoard, *force);
                (outcome.status, outcome.message)
            }
            ControlAction::ShowFloatingBar => {
                {
                    let mut s = self.screen_state.lock().unwrap();
                    if s.mode != DisplayMode::FloatingBar {
                        s.previous_mode = s.mode;
                    }
                    s.mode = DisplayMode::FloatingBar;
                    s.active_activity = None;
                    s.auto_restore_at = None;
                    s.auto_restore_rule_name = None;
                }
                let outcome = self.window_bridge.apply_mode(DisplayMode::FloatingBar, false);
                (outcome.status, outcome.message)
            }
            ControlAction::HideScreen => {
                {
                    let mut s = self.screen_state.lock().unwrap();
                    if s.mode != DisplayMode::Hidden {
                        s.previous_mode = s.mode;
                    }
                    s.mode = DisplayMode::Hidden;
                    s.auto_restore_at = None;
                    s.auto_restore_rule_name = None;
                }
                let outcome = self.window_bridge.apply_mode(DisplayMode::Hidden, false);
                (outcome.status, outcome.message)
            }
            ControlAction::SetDnd { minutes, reason } => {
                let until = now + Duration::minutes((*minutes).max(1) as i64);
                let mut s = self.screen_state.lock().unwrap();
                s.dnd_until = Some(until);
                s.dnd_reason = reason.clone().or_else(|| Some(format!("免打扰 {} 分钟", minutes)));
                (
                    CommandStatus::Applied,
                    format!("已开启本节免打扰（{} 分钟，自动弹出将暂停）", minutes),
                )
            }
            ControlAction::ClearDnd => {
                let mut s = self.screen_state.lock().unwrap();
                s.dnd_until = None;
                s.dnd_reason = None;
                (CommandStatus::Applied, "已关闭免打扰模式".to_string())
            }
            ControlAction::SpotlightAnnouncement {
                announcement_id,
                also_speak,
            } => {
                let anns = self
                    .storage
                    .list_announcements(DEFAULT_CLASS_ID, false)
                    .unwrap_or_default();
                let Some(ann) = anns.into_iter().find(|a| a.id == *announcement_id) else {
                    return (CommandStatus::Error, "未找到指定通知".to_string());
                };
                if ann.status != "published" {
                    let _ = self
                        .storage
                        .update_announcement_status(&ann.id, "published", Some(true));
                }
                {
                    let mut s = self.screen_state.lock().unwrap();
                    if s.mode != DisplayMode::TodayBoard {
                        s.previous_mode = s.mode;
                    }
                    s.mode = DisplayMode::TodayBoard;
                    s.spotlight_announcement_id = Some(ann.id.clone());
                }
                let win = self.window_bridge.apply_mode(DisplayMode::TodayBoard, true);
                let mut msg = format!("通知「{}」已立即上屏。{}", ann.title, win.message);
                if *also_speak {
                    match self
                        .tts
                        .speak(&format!("班级通知：{}。{}", ann.title, ann.content), None, None)
                    {
                        Ok(voice) => msg.push_str(&format!(" 已通过本地语音({})开始播报。", voice)),
                        Err(e) => msg.push_str(&format!(" 语音播报失败：{}", e)),
                    }
                }
                (win.status, msg)
            }
            ControlAction::ClearSpotlight => {
                self.screen_state.lock().unwrap().spotlight_announcement_id = None;
                (CommandStatus::Applied, "已清除焦点投屏通知".to_string())
            }
            ControlAction::SpeakText { text, rate, volume } => {
                match self.tts.speak(text, *rate, *volume) {
                    Ok(voice) => (
                        CommandStatus::Applied,
                        format!("已开始离线中文播报（语音：{}），可随时停止", voice),
                    ),
                    Err(e) => (CommandStatus::Error, e.to_string()),
                }
            }
            ControlAction::StopSpeaking => {
                let stopped = self.tts.stop();
                (
                    CommandStatus::Applied,
                    if stopped {
                        "已立即停止当前语音播报".to_string()
                    } else {
                        "当前无正在播报的语音".to_string()
                    },
                )
            }
            ControlAction::StartActivity { activity } => {
                {
                    let mut s = self.screen_state.lock().unwrap();
                    if s.mode != DisplayMode::Activity {
                        s.previous_mode = s.mode;
                    }
                    s.mode = DisplayMode::Activity;
                    s.active_activity = Some(activity.clone());
                }
                let win = self.window_bridge.apply_mode(DisplayMode::Activity, true);
                (
                    win.status,
                    format!("已在大屏启动课堂活动「{}」", activity.title),
                )
            }
            ControlAction::UpdateActivity { activity } => {
                let mut s = self.screen_state.lock().unwrap();
                s.active_activity = Some(activity.clone());
                (
                    CommandStatus::Applied,
                    format!("已更新课堂活动进度（第 {}/{} 项）", activity.step_index, activity.step_total),
                )
            }
            ControlAction::StopActivity => {
                let restore_mode = {
                    let mut s = self.screen_state.lock().unwrap();
                    s.active_activity = None;
                    let target = if s.previous_mode == DisplayMode::Activity {
                        DisplayMode::TodayBoard
                    } else {
                        s.previous_mode
                    };
                    s.mode = target;
                    target
                };
                self.tts.stop();
                let win = self.window_bridge.apply_mode(restore_mode, false);
                (
                    win.status,
                    format!("课堂活动已结束，大屏已恢复为 {:?}", restore_mode),
                )
            }
            ControlAction::SetSimulatedFullscreen { app_name } => {
                let mut s = self.screen_state.lock().unwrap();
                s.simulated_fullscreen_app = app_name.clone();
                let msg = match app_name {
                    Some(app) => format!("已开启全屏避让模拟（前台全屏应用：{}）", app),
                    None => "已关闭全屏避让模拟".to_string(),
                };
                (CommandStatus::Applied, msg)
            }
            ControlAction::TriggerAutomationRule { rule_id } => {
                let rules = self
                    .storage
                    .list_automation_rules(DEFAULT_CLASS_ID)
                    .unwrap_or_default();
                let Some(rule) = rules.into_iter().find(|r| r.id == *rule_id) else {
                    return (CommandStatus::Error, "未找到指定的自动化规则".to_string());
                };
                self.execute_automation_rule(&rule, now)
            }
            ControlAction::SetFontScale { font_scale } => {
                let clamped = font_scale.clamp(0.85, 1.4);
                let mut cfg = self.storage.get_display_config();
                cfg.font_scale = clamped;
                let _ = self.storage.set_display_config(&cfg);
                {
                    let mut s = self.screen_state.lock().unwrap();
                    s.font_scale = clamped;
                    s.display_config = cfg;
                }
                (
                    CommandStatus::Applied,
                    format!("大屏字号比例已调整为 {:.0}%", clamped * 100.0),
                )
            }
            ControlAction::UpdateDisplayConfig { config } => {
                let mut cfg = config.clone();
                cfg.font_scale = cfg.font_scale.clamp(0.85, 1.4);
                let _ = self.storage.set_display_config(&cfg);
                {
                    let mut s = self.screen_state.lock().unwrap();
                    s.font_scale = cfg.font_scale;
                    s.display_config = cfg.clone();
                }
                let mon_msg = self.window_bridge.apply_target_display(&cfg.target_display);
                (
                    CommandStatus::Applied,
                    format!("大屏外观与模块配置已实时生效（{}）", mon_msg),
                )
            }
        }
    }

    pub fn execute_automation_rule(
        &self,
        rule: &firefly_core::AutomationRule,
        now: DateTime<Utc>,
    ) -> (CommandStatus, String) {
        let (is_full, full_app, is_dnd) = {
            let s = self.screen_state.lock().unwrap();
            (
                s.is_effectively_fullscreen(),
                s.simulated_fullscreen_app
                    .clone()
                    .or_else(|| s.foreground_app_name.clone()),
                s.is_dnd_active(now),
            )
        };

        if rule.respect_fullscreen && is_full {
            return (
                CommandStatus::DeferredByFullscreen,
                format!(
                    "规则「{}」已触发全屏避让（检测到 {} 正在全屏授课，已暂停自动弹出）",
                    rule.name,
                    full_app.unwrap_or_else(|| "全屏应用".to_string())
                ),
            );
        }
        if is_dnd {
            return (
                CommandStatus::DeferredByDnd,
                format!("规则「{}」因免打扰模式已跳过自动弹出", rule.name),
            );
        }

        let target_mode = match rule.action_type.as_str() {
            "show_floating_bar" => DisplayMode::FloatingBar,
            _ => DisplayMode::TodayBoard,
        };
        let restore_at = if rule.duration_sec > 0 {
            Some(now + Duration::seconds(rule.duration_sec as i64))
        } else {
            None
        };

        {
            let mut s = self.screen_state.lock().unwrap();
            if s.mode != target_mode {
                s.previous_mode = s.mode;
            }
            s.mode = target_mode;
            s.auto_restore_at = restore_at;
            s.auto_restore_rule_name = Some(rule.name.clone());
        }
        let outcome = self.window_bridge.apply_mode(target_mode, false);
        (
            outcome.status,
            format!(
                "自动化规则「{}」已弹出 {:?}，将在 {} 秒后自动恢复先前状态",
                rule.name, target_mode, rule.duration_sec
            ),
        )
    }

    /// Background 1-second tick loop:
    /// 1. Refreshes fullscreen detection & TTS status
    /// 2. Handles timed auto-restore after an automation popup finishes
    /// 3. Evaluates due automation rules (strictly preventing stale replay after sleep/reboot)
    pub fn spawn_background_loops(self: Arc<Self>) {
        // Tick 1: 1-second scheduler & auto-restore loop
        let engine_sched = Arc::clone(&self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(1));
            let mut last_tts_speaking = false;
            loop {
                ticker.tick().await;
                let now_utc = Utc::now();
                let mut changed = false;

                // Check TTS finished transition
                let speaking_now = engine_sched.tts.is_speaking();
                if speaking_now != last_tts_speaking {
                    last_tts_speaking = speaking_now;
                    changed = true;
                }

                // Check DND expiry or timed auto-restore
                let restore_target = {
                    let mut s = engine_sched.screen_state.lock().unwrap();
                    if let Some(until) = s.dnd_until {
                        if until <= now_utc {
                            s.dnd_until = None;
                            s.dnd_reason = None;
                            changed = true;
                        }
                    }
                    if let Some(at) = s.auto_restore_at {
                        if at <= now_utc {
                            let prev = s.previous_mode;
                            s.mode = prev;
                            s.auto_restore_at = None;
                            s.auto_restore_rule_name = None;
                            changed = true;
                            Some(prev)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };

                if let Some(prev_mode) = restore_target {
                    let outcome = engine_sched.window_bridge.apply_mode(prev_mode, false);
                    let _ = engine_sched.storage.record_operation_log(
                        None,
                        "automation_scheduler",
                        "auto_restore",
                        "{}",
                        "applied",
                        &format!("自动定时收起完成，已恢复为 {:?}（{}）", prev_mode, outcome.message),
                    );
                }

                // Evaluate due automation rules (anti-stale-replay)
                if let Ok(rules) = engine_sched.storage.list_automation_rules(DEFAULT_CLASS_ID) {
                    if let (Ok(slots), Ok(entries), Ok(subjects), Ok(overrides)) = (
                        engine_sched.storage.list_time_slots(DEFAULT_CLASS_ID),
                        engine_sched.storage.list_timetable_entries(DEFAULT_CLASS_ID),
                        engine_sched.storage.list_subjects(DEFAULT_CLASS_ID),
                        engine_sched.storage.list_schedule_overrides(DEFAULT_CLASS_ID),
                    ) {
                        let now_local = Local::now().naive_local();
                        let term_start = engine_sched.storage.get_term_start_date();
                        let snap = evaluate_schedule_with_term(
                            &slots,
                            &entries,
                            &subjects,
                            &overrides,
                            now_local,
                            Some(&term_start),
                        );
                        let due = {
                            let fired = engine_sched.fired_automation_keys.lock().unwrap();
                            evaluate_due_rules(&rules, &snap, now_local, &fired)
                        };
                        for m in due {
                            engine_sched
                                .fired_automation_keys
                                .lock()
                                .unwrap()
                                .insert(m.fire_key.clone());
                            let (st, msg) = engine_sched.execute_automation_rule(&m.rule, now_utc);
                            let st_str = serde_json::to_string(&st)
                                .unwrap_or_default()
                                .trim_matches('"')
                                .to_string();
                            let _ = engine_sched.storage.record_operation_log(
                                None,
                                "automation_scheduler",
                                &format!("rule:{}", m.rule.id),
                                "{}",
                                &st_str,
                                &msg,
                            );
                            changed = true;
                        }
                    }
                }

                if changed {
                    engine_sched.broadcast_dashboard();
                }
            }
        });

        // Tick 2: Low-overhead 3-second foreground fullscreen monitor (runs off async threadpool)
        let engine_fs = Arc::clone(&self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3));
            loop {
                ticker.tick().await;
                let report = tokio::task::spawn_blocking(detect_fullscreen_app).await;
                if let Ok(rep) = report {
                    let mut changed = false;
                    {
                        let mut s = engine_fs.screen_state.lock().unwrap();
                        if s.fullscreen_detected != rep.is_fullscreen
                            || s.foreground_app_name != rep.app_name
                        {
                            s.fullscreen_detected = rep.is_fullscreen;
                            s.foreground_app_name = rep.app_name;
                            changed = true;
                        }
                    }
                    if changed {
                        engine_fs.broadcast_dashboard();
                    }
                }
            }
        });
    }

    pub fn check_rate_limit(&self, scope: &'static str, ip: IpAddr, max_per_min: usize) -> bool {
        let now = Utc::now();
        let cutoff = now - Duration::seconds(60);
        let mut buckets = self.rate_limit_buckets.lock().unwrap();
        let q = buckets.entry((scope, ip)).or_default();
        while q.front().map(|t| *t < cutoff).unwrap_or(false) {
            q.pop_front();
        }
        if q.len() >= max_per_min {
            return false;
        }
        q.push_back(now);
        true
    }

    pub fn generate_pairing_code(&self) -> (String, DateTime<Utc>, String) {
        let mut rng = rand::thread_rng();
        let code: String = format!("{:06}", rng.gen_range(100_000..=999_999));
        let expires_at = Utc::now() + Duration::minutes(5);
        *self.pending_pairing.lock().unwrap() = Some(PendingPairing {
            code: code.clone(),
            expires_at,
            used: false,
        });
        let ip = self.lan_ip();
        let url = format!("http://{}:{}/mobile?pair={}", ip, self.port, code);
        (code, expires_at, url)
    }

    pub fn consume_pairing_code(
        &self,
        code: &str,
        device_name: &str,
        device_type: &str,
    ) -> Result<(String, firefly_core::PairedDevice), String> {
        let now = Utc::now();
        {
            let mut guard = self.pending_pairing.lock().unwrap();
            let Some(pending) = guard.as_mut() else {
                return Err("教室端尚未生成配对码，请在教室电脑后台点击生成配对二维码".to_string());
            };
            if pending.used {
                return Err("该一次性配对码已被使用，请重新生成".to_string());
            }
            if pending.expires_at < now {
                return Err("配对码已过期（5分钟有效），请重新生成".to_string());
            }
            if pending.code != code.trim() {
                return Err("配对码不正确".to_string());
            }
            pending.used = true;
        }

        // Generate 32-byte cryptographically random token
        let raw_bytes: [u8; 32] = rand::random();
        let raw_token = hex::encode(raw_bytes);
        let token_hash = hash_token(&raw_token);

        let device = self
            .storage
            .register_paired_device(device_name, device_type, &token_hash)
            .map_err(|e| format!("保存设备失败：{}", e))?;
        let _ = self.storage.record_operation_log(
            None,
            device_name,
            "pair_device",
            "{}",
            "applied",
            "新教师设备通过一次性配对码绑定成功",
        );
        Ok((raw_token, device))
    }
}

pub fn hash_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

fn is_loopback(addr: SocketAddr) -> bool {
    addr.ip().is_loopback()
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Enforces local-only default + remote access switch + Bearer token auth for non-loopback clients.
pub(crate) fn authorize_request(
    engine: &AppEngine,
    addr: SocketAddr,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<String, Response> {
    if is_loopback(addr) {
        return Ok("local_classroom_pc".to_string());
    }
    if !engine.is_remote_access_enabled() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "remote_access_disabled",
                "message": "教室电脑当前仅允许本机访问。请教师在教室电脑后台主动开启「允许局域网远程访问」。"
            })),
        )
            .into_response());
    }

    let token = extract_bearer_token(headers)
        .or_else(|| query_token.map(str::to_string))
        .filter(|t| !t.is_empty());

    let Some(raw) = token else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": "pairing_required",
                "message": "未配对设备，请扫描教室电脑配对二维码完成授权。"
            })),
        )
            .into_response());
    };

    let hash = hash_token(&raw);
    match engine.storage.verify_device_token(&hash) {
        Ok(Some(device)) => Ok(format!("device:{}", device.device_name)),
        _ => Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": "invalid_or_revoked_token",
                "message": "设备授权无效或已被撤销，请重新扫码配对。"
            })),
        )
            .into_response()),
    }
}

pub fn build_router(engine: Arc<AppEngine>, static_web_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/health", get(health_handler))
        .route("/api/dashboard", get(dashboard_handler))
        .route("/api/students", get(students_handler))
        .route("/api/groups", get(groups_handler))
        .route(
            "/api/announcements",
            get(announcements_handler).post(create_announcement_handler),
        )
        .route("/api/announcements/{id}", patch(update_announcement_handler))
        .route("/api/rewards", post(create_reward_handler))
        .route("/api/automation/rules", get(automation_rules_handler))
        .route("/api/automation/rules/{id}", patch(toggle_automation_rule_handler))
        .route("/api/commands", post(command_handler))
        .route("/api/security/status", get(security_status_handler))
        .route("/api/security/remote-access", post(set_remote_access_handler))
        .route("/api/security/pairing-code", post(create_pairing_code_handler))
        .route("/api/security/pair", post(pair_device_handler))
        .route("/api/security/devices/{id}", delete(revoke_device_handler))
        .route("/api/system/diagnostics", get(diagnostics_handler))
        .route("/api/system/backup", post(backup_handler))
        .route("/api/system/autostart", post(set_autostart_handler))
        .route("/ws", get(ws_handler))
        .merge(phase1_routes::phase1_router())
        .merge(phase2_routes::phase2_router())
        .with_state(engine)
        .layer(CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any));

    if let Some(dir) = static_web_dir {
        if dir.join("index.html").exists() {
            let index = dir.join("index.html");
            return api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
        }
    }
    api
}

pub async fn start_server(
    engine: Arc<AppEngine>,
    port: u16,
    static_web_dir: Option<PathBuf>,
) -> Result<()> {
    engine.clone().spawn_background_loops();
    let app = build_router(engine, static_web_dir);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Firefly Class local server listening on http://{}", addr);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

// --- Handlers ---

async fn health_handler(State(engine): State<Arc<AppEngine>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "app": "Firefly Class",
        "version": env!("CARGO_PKG_VERSION"),
        "phase": "Phase 0",
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "desktop_host": engine.window_bridge.is_desktop_host(),
        "remote_access_enabled": engine.is_remote_access_enabled(),
        "lan_ip": engine.lan_ip(),
        "port": engine.port,
        "started_at": engine.started_at,
        "now": Utc::now(),
    }))
}

async fn dashboard_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.build_dashboard() {
        Ok(data) => Json(data).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn students_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.list_students(DEFAULT_CLASS_ID) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn groups_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.list_groups(DEFAULT_CLASS_ID) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn announcements_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.list_announcements(DEFAULT_CLASS_ID, false) {
        Ok(list) => Json(list).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateAnnouncementBody {
    title: String,
    content: String,
    #[serde(default = "default_draft")]
    status: String,
    #[serde(default)]
    is_pinned: bool,
    starts_at: Option<String>,
    expires_at: Option<String>,
}

fn default_draft() -> String {
    "draft".to_string()
}

async fn create_announcement_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateAnnouncementBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if body.title.trim().is_empty() || body.content.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "标题与内容不能为空" })),
        )
            .into_response();
    }
    match engine.storage.create_announcement_full(
        DEFAULT_CLASS_ID,
        body.title.trim(),
        body.content.trim(),
        &body.status,
        body.is_pinned,
        body.starts_at.as_deref(),
        body.expires_at.as_deref(),
    ) {
        Ok(ann) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "save_announcement",
                "{}",
                "applied",
                &format!("保存通知「{}」（状态：{}，未自动上屏）", ann.title, ann.status),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(ann)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateAnnouncementBody {
    title: Option<String>,
    content: Option<String>,
    status: Option<String>,
    is_pinned: Option<bool>,
    starts_at: Option<Option<String>>,
    expires_at: Option<Option<String>>,
}

async fn update_announcement_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateAnnouncementBody>,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    let starts_ref = body.starts_at.as_ref().map(|o| o.as_deref());
    let expires_ref = body.expires_at.as_ref().map(|o| o.as_deref());
    match engine.storage.update_announcement_full(
        &id,
        body.title.as_deref().map(str::trim),
        body.content.as_deref().map(str::trim),
        body.status.as_deref(),
        body.is_pinned,
        starts_ref,
        expires_ref,
    ) {
        Ok(true) => {
            engine.broadcast_dashboard();
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Ok(false) => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "not found" }))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct CreateRewardBody {
    target_type: String,
    student_id: Option<String>,
    group_id: Option<String>,
    #[serde(default = "default_one")]
    points: i32,
    reason: String,
}

fn default_one() -> i32 {
    1
}

async fn create_reward_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CreateRewardBody>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match engine.storage.grant_reward(
        DEFAULT_CLASS_ID,
        &body.target_type,
        body.student_id.as_deref(),
        body.group_id.as_deref(),
        body.points.clamp(1, 10),
        body.reason.trim(),
    ) {
        Ok(rec) => {
            let _ = engine.storage.record_operation_log(
                None,
                &actor,
                "grant_reward",
                "{}",
                "applied",
                &format!("奖励 {} +{} 朵小红花（{}）", rec.target_name, rec.points, rec.reason),
            );
            engine.broadcast_dashboard();
            (StatusCode::CREATED, Json(rec)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn automation_rules_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.list_automation_rules(DEFAULT_CLASS_ID) {
        Ok(rules) => Json(rules).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct ToggleRuleBody {
    enabled: bool,
}

async fn toggle_automation_rule_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ToggleRuleBody>,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.toggle_automation_rule(&id, body.enabled) {
        Ok(true) => Json(serde_json::json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn command_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CommandRequest>,
) -> Response {
    let actor = match authorize_request(&engine, addr, &headers, None) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if !engine.check_rate_limit("commands", addr.ip(), 120) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "请求过于频繁，请稍后重试" })),
        )
            .into_response();
    }
    let result = engine.execute_command(req, &actor);
    Json(result).into_response()
}

async fn security_status_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    let devices = engine.storage.list_paired_devices().unwrap_or_default();
    let pairing_info = engine
        .pending_pairing
        .lock()
        .unwrap()
        .as_ref()
        .filter(|p| !p.used && p.expires_at > Utc::now())
        .map(|p| {
            serde_json::json!({
                "code": p.code,
                "expires_at": p.expires_at,
                "url": format!("http://{}:{}/mobile?pair={}", engine.lan_ip(), engine.port, p.code)
            })
        });

    Json(serde_json::json!({
        "is_local_client": is_loopback(addr),
        "remote_access_enabled": engine.is_remote_access_enabled(),
        "lan_ip": engine.lan_ip(),
        "port": engine.port,
        "mobile_url": format!("http://{}:{}/mobile", engine.lan_ip(), engine.port),
        "admin_url": format!("http://{}:{}/admin", engine.lan_ip(), engine.port),
        "active_pairing": pairing_info,
        "paired_devices": devices,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct SetRemoteBody {
    enabled: bool,
}

async fn set_remote_access_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<SetRemoteBody>,
) -> Response {
    if !is_loopback(addr) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "仅允许在教室电脑本机更改远程访问开关" })),
        )
            .into_response();
    }
    match engine.set_remote_access_enabled(body.enabled) {
        Ok(()) => Json(serde_json::json!({ "remote_access_enabled": body.enabled })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn create_pairing_code_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    if !is_loopback(addr) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "仅允许在教室电脑本机生成配对码" })),
        )
            .into_response();
    }
    let (code, expires_at, url) = engine.generate_pairing_code();
    Json(serde_json::json!({
        "code": code,
        "expires_at": expires_at,
        "url": url,
        "remote_access_enabled": engine.is_remote_access_enabled(),
    }))
    .into_response()
}

#[derive(Deserialize)]
struct PairRequestBody {
    code: String,
    device_name: Option<String>,
    device_type: Option<String>,
}

async fn pair_device_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<PairRequestBody>,
) -> Response {
    if !is_loopback(addr) && !engine.is_remote_access_enabled() {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "教室电脑尚未开启局域网远程访问" })),
        )
            .into_response();
    }
    // Strict rate limit for pairing endpoint (max 10 attempts per minute per IP)
    if !engine.check_rate_limit("pair", addr.ip(), 10) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "配对请求过于频繁，请 1 分钟后重试" })),
        )
            .into_response();
    }

    let name = body
        .device_name
        .unwrap_or_else(|| "教师手机浏览器".to_string());
    let dtype = body.device_type.unwrap_or_else(|| "mobile".to_string());

    match engine.consume_pairing_code(&body.code, &name, &dtype) {
        Ok((token, device)) => Json(serde_json::json!({
            "token": token,
            "device": device,
        }))
        .into_response(),
        Err(msg) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response(),
    }
}

async fn revoke_device_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    match engine.storage.revoke_device(&id) {
        Ok(true) => Json(serde_json::json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Serialize)]
struct DiagnosticsResponse {
    os: String,
    arch: String,
    desktop_host: bool,
    autostart_enabled: Option<bool>,
    db_path: String,
    tts: TtsVoiceStatus,
    fullscreen: FullscreenReport,
    recent_logs: Vec<firefly_core::OperationLog>,
}

async fn diagnostics_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    let tts = engine.tts.probe_voices();
    let fullscreen = tokio::task::spawn_blocking(detect_fullscreen_app)
        .await
        .unwrap_or_else(|_| FullscreenReport {
            is_fullscreen: false,
            app_name: None,
            detection_source: "error".into(),
            is_teaching_app: false,
            os: std::env::consts::OS.into(),
            notes: "检测任务异常".into(),
        });
    let recent_logs = engine.storage.list_operation_logs(25).unwrap_or_default();
    Json(DiagnosticsResponse {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        desktop_host: engine.window_bridge.is_desktop_host(),
        autostart_enabled: engine.window_bridge.autostart_status(),
        db_path: engine.storage.db_path().display().to_string(),
        tts,
        fullscreen,
        recent_logs,
    })
    .into_response()
}

async fn backup_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, None) {
        return resp;
    }
    let ts = Local::now().format("%Y%m%d_%H%M%S");
    let backup_dir = engine
        .storage
        .db_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("backups");
    let dest = backup_dir.join(format!("firefly_class_backup_{ts}.db"));
    match engine.storage.create_backup_snapshot(&dest) {
        Ok(path) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            Json(serde_json::json!({
                "ok": true,
                "path": path.display().to_string(),
                "bytes": size,
            }))
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct AutostartBody {
    enabled: bool,
}

async fn set_autostart_handler(
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<AutostartBody>,
) -> Response {
    if !is_loopback(addr) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match engine.window_bridge.set_autostart(body.enabled) {
        Ok(actual) => {
            let _ = engine
                .storage
                .set_setting("autostart_enabled", &serde_json::Value::Bool(actual));
            Json(serde_json::json!({ "autostart_enabled": actual })).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(engine): State<Arc<AppEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
) -> Response {
    if let Err(resp) = authorize_request(&engine, addr, &headers, query.token.as_deref()) {
        return resp;
    }
    ws.on_upgrade(move |socket| handle_ws_socket(socket, engine))
}

async fn handle_ws_socket(socket: WebSocket, engine: Arc<AppEngine>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = engine.events_tx.subscribe();

    // Send latest state snapshot immediately upon connect / reconnect (never replays expired speech!)
    if let Ok(payload) = engine.build_dashboard() {
        if let Ok(msg) = serde_json::to_string(&serde_json::json!({
            "type": "dashboard_snapshot",
            "payload": payload
        })) {
            let _ = sender.send(Message::Text(msg.into())).await;
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn enforces_idempotency_expiry_and_fullscreen_deferral() {
        let dir = std::env::temp_dir().join(format!("firefly-srv-{}", Uuid::new_v4()));
        let storage = Storage::open(dir.join("test.db")).unwrap();
        let engine = AppEngine::new(storage, Arc::new(HeadlessWindowBridge), DEFAULT_PORT);

        // 1. Expired command is rejected
        let expired = engine.execute_command(
            CommandRequest {
                command_id: "cmd-exp".into(),
                issued_at: Some(Utc::now() - Duration::minutes(10)),
                expires_at: Some(Utc::now() - Duration::minutes(5)),
                action: ControlAction::ShowFloatingBar,
            },
            "test",
        );
        assert_eq!(expired.status, CommandStatus::Expired);

        // 2. Fullscreen deferral blocks non-forced popup, while teacher force succeeds
        engine.execute_command(
            CommandRequest {
                command_id: "cmd-sim-fs".into(),
                issued_at: Some(Utc::now()),
                expires_at: None,
                action: ControlAction::SetSimulatedFullscreen {
                    app_name: Some("希沃白板 EasiNote5".into()),
                },
            },
            "test",
        );
        let deferred = engine.execute_command(
            CommandRequest {
                command_id: "cmd-auto".into(),
                issued_at: Some(Utc::now()),
                expires_at: None,
                action: ControlAction::ShowTodayBoard { force: false },
            },
            "automation",
        );
        assert_eq!(deferred.status, CommandStatus::DeferredByFullscreen);

        let forced = engine.execute_command(
            CommandRequest {
                command_id: "cmd-force".into(),
                issued_at: Some(Utc::now()),
                expires_at: None,
                action: ControlAction::ShowTodayBoard { force: true },
            },
            "teacher_mobile",
        );
        assert_eq!(forced.status, CommandStatus::Applied);

        // 3. Duplicate command_id is idempotently ignored
        let dup = engine.execute_command(
            CommandRequest {
                command_id: "cmd-force".into(),
                issued_at: Some(Utc::now()),
                expires_at: None,
                action: ControlAction::ShowTodayBoard { force: true },
            },
            "teacher_mobile",
        );
        assert_eq!(dup.status, CommandStatus::Duplicate);

        // 4. One-time pairing code works once and rejects reuse
        let (code, _, _) = engine.generate_pairing_code();
        let paired = engine.consume_pairing_code(&code, "iPhone Safari", "mobile");
        assert!(paired.is_ok());
        let reused = engine.consume_pairing_code(&code, "Second Phone", "mobile");
        assert!(reused.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
