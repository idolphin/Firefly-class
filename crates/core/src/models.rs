use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    TodayBoard,
    FloatingBar,
    Activity,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Dictation,
    Reading,
    Recitation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActiveActivity {
    pub activity_type: ActivityType,
    pub title: String,
    pub subtitle: String,
    pub step_index: u32,
    pub step_total: u32,
    /// Only populated for reading/recitation or when teacher explicitly reveals dictation answer
    pub visible_text: Option<String>,
    pub hide_mode: Option<String>,
    pub paused: bool,
    pub reveal_answer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DisplayConfig {
    pub theme: String,        // firefly_warm | classroom_high_contrast | evening_dark
    pub layout: String,       // standard | compact
    pub font_scale: f32,      // 0.85 .. 1.4
    pub target_display: String, // primary | monitor:<index>
    pub show_announcements: bool,
    pub show_timetable: bool,
    pub show_current_next: bool,
    pub show_assignments: bool,
    pub show_countdowns: bool,
    pub show_rewards: bool,
    pub show_motto: bool,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            theme: "firefly_warm".to_string(),
            layout: "standard".to_string(),
            font_scale: 1.0,
            target_display: "primary".to_string(),
            show_announcements: true,
            show_timetable: true,
            show_current_next: true,
            show_assignments: true,
            show_countdowns: true,
            show_rewards: true,
            show_motto: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorDescriptor {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenState {
    pub mode: DisplayMode,
    pub previous_mode: DisplayMode,
    pub dnd_until: Option<DateTime<Utc>>,
    pub dnd_reason: Option<String>,
    pub auto_restore_at: Option<DateTime<Utc>>,
    pub auto_restore_rule_name: Option<String>,
    pub spotlight_announcement_id: Option<String>,
    pub active_activity: Option<ActiveActivity>,
    pub fullscreen_detected: bool,
    pub foreground_app_name: Option<String>,
    pub simulated_fullscreen_app: Option<String>,
    pub tts_speaking: bool,
    pub tts_current_text: Option<String>,
    pub font_scale: f32,
    pub display_config: DisplayConfig,
    pub updated_at: DateTime<Utc>,
}

impl Default for ScreenState {
    fn default() -> Self {
        Self {
            mode: DisplayMode::TodayBoard,
            previous_mode: DisplayMode::TodayBoard,
            dnd_until: None,
            dnd_reason: None,
            auto_restore_at: None,
            auto_restore_rule_name: None,
            spotlight_announcement_id: None,
            active_activity: None,
            fullscreen_detected: false,
            foreground_app_name: None,
            simulated_fullscreen_app: None,
            tts_speaking: false,
            tts_current_text: None,
            font_scale: 1.0,
            display_config: DisplayConfig::default(),
            updated_at: Utc::now(),
        }
    }
}

impl ScreenState {
    pub fn is_dnd_active(&self, now: DateTime<Utc>) -> bool {
        self.dnd_until.map(|until| until > now).unwrap_or(false)
    }

    pub fn is_effectively_fullscreen(&self) -> bool {
        self.fullscreen_detected || self.simulated_fullscreen_app.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlAction {
    ShowTodayBoard {
        #[serde(default)]
        force: bool,
    },
    ShowFloatingBar,
    HideScreen,
    SetDnd {
        minutes: u32,
        reason: Option<String>,
    },
    ClearDnd,
    SpotlightAnnouncement {
        announcement_id: String,
        #[serde(default)]
        also_speak: bool,
    },
    ClearSpotlight,
    SpeakText {
        text: String,
        rate: Option<f32>,
        volume: Option<f32>,
    },
    StopSpeaking,
    StartActivity {
        activity: ActiveActivity,
    },
    UpdateActivity {
        activity: ActiveActivity,
    },
    StopActivity,
    SetSimulatedFullscreen {
        app_name: Option<String>,
    },
    TriggerAutomationRule {
        rule_id: String,
    },
    SetFontScale {
        font_scale: f32,
    },
    UpdateDisplayConfig {
        config: DisplayConfig,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandRequest {
    pub command_id: String,
    pub issued_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub action: ControlAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandStatus {
    Applied,
    ShownWithoutFocus,
    DeferredByFullscreen,
    DeferredByDnd,
    Expired,
    Duplicate,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub command_id: String,
    pub status: CommandStatus,
    pub message: String,
    pub executed_at: DateTime<Utc>,
    pub screen_state: ScreenState,
}

// --- Core Domain Entities ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassInfo {
    pub id: String,
    pub name: String,
    pub grade: String,
    pub academic_year: String,
    pub motto: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupInfo {
    pub id: String,
    pub class_id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i32,
    pub member_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentInfo {
    pub id: String,
    pub class_id: String,
    pub student_no: String,
    pub name: String,
    pub gender: String,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Announcement {
    pub id: String,
    pub class_id: String,
    pub title: String,
    pub content: String,
    pub status: String, // draft | published | recalled
    pub is_pinned: bool,
    pub starts_at: Option<String>,
    pub expires_at: Option<String>,
    pub updated_at: String,
}

impl Announcement {
    /// Checks whether an announcement should be shown on the student screen at `now_local_iso` (YYYY-MM-DDTHH:MM or RFC3339).
    pub fn is_active_at(&self, now: chrono::NaiveDateTime) -> bool {
        if self.status != "published" {
            return false;
        }
        if let Some(ref s) = self.starts_at {
            if let Some(dt) = parse_flexible_datetime(s, false) {
                if now < dt {
                    return false;
                }
            }
        }
        if let Some(ref e) = self.expires_at {
            if let Some(dt) = parse_flexible_datetime(e, true) {
                if now > dt {
                    return false;
                }
            }
        }
        true
    }
}

pub fn parse_flexible_datetime(raw: &str, end_of_day: bool) -> Option<chrono::NaiveDateTime> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&chrono::Local).naive_local());
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return Some(dt);
        }
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return if end_of_day {
            d.and_hms_opt(23, 59, 59)
        } else {
            d.and_hms_opt(0, 0, 0)
        };
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subject {
    pub id: String,
    pub class_id: String,
    pub name: String,
    pub short_name: String,
    pub color: String,
    pub prep_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSlot {
    pub id: String,
    pub class_id: String,
    pub name: String,
    pub slot_type: String, // morning_read | class | break
    pub start_time: String, // HH:MM
    pub end_time: String,   // HH:MM
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableEntry {
    pub id: String,
    pub class_id: String,
    pub weekday: i32, // 1=Mon .. 7=Sun
    pub week_parity: String, // all | odd | even
    pub time_slot_id: String,
    pub subject_id: String,
    pub room: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleOverride {
    pub id: String,
    pub class_id: String,
    pub override_date: String, // YYYY-MM-DD
    pub time_slot_id: String,  // specific slot_id OR "__all__" for full-day holiday
    pub override_type: String, // replace_subject | cancel | holiday | special_event
    pub subject_id: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableBundle {
    pub term_start_date: String,
    pub subjects: Vec<Subject>,
    pub time_slots: Vec<TimeSlot>,
    pub entries: Vec<TimetableEntry>,
    pub overrides: Vec<ScheduleOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Countdown {
    pub id: String,
    pub class_id: String,
    pub title: String,
    pub target_date: String, // YYYY-MM-DD
    pub color: String,
    pub priority: i32,
    pub is_featured: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assignment {
    pub id: String,
    pub class_id: String,
    pub subject_id: String,
    pub subject_name: String,
    pub title: String,
    pub description: String,
    pub assign_date: String,
    pub due_at: String,
    pub attachment_path: Option<String>,
    pub submitted_count: i64,
    pub missing_count: i64,
    pub makeup_count: i64,
    pub excused_count: i64,
    pub pending_count: i64,
    pub total_students: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignmentSubmissionRow {
    pub assignment_id: String,
    pub student_id: String,
    pub student_no: String,
    pub student_name: String,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub status: String, // pending | submitted | missing | makeup | excused
    pub note: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentHomeworkHistoryItem {
    pub assignment_id: String,
    pub assign_date: String,
    pub subject_name: String,
    pub title: String,
    pub due_at: String,
    pub status: String,
    pub note: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentHomeworkHistory {
    pub student: StudentInfo,
    pub total: i64,
    pub submitted: i64,
    pub makeup: i64,
    pub missing: i64,
    pub excused: i64,
    pub pending: i64,
    pub items: Vec<StudentHomeworkHistoryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardRecord {
    pub id: String,
    pub class_id: String,
    pub target_type: String, // student | group
    pub student_id: Option<String>,
    pub group_id: Option<String>,
    pub target_name: String,
    pub points: i32,
    pub category: String, // red_flower | highlight | stamp | wish_reward
    pub reason: String,
    pub created_at: String,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardRule {
    pub id: String,
    pub class_id: String,
    pub name: String,
    pub category: String,
    pub target_type: String, // student | group | both
    pub default_points: i32,
    pub sort_order: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRewardSummary {
    pub group_id: String,
    pub group_name: String,
    pub color: String,
    pub weekly_points: i64,
    pub term_points: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentRewardSummary {
    pub student_id: String,
    pub student_no: String,
    pub student_name: String,
    pub group_name: Option<String>,
    pub weekly_points: i64,
    pub term_points: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewardStats {
    pub week_start_date: String,
    pub term_start_date: String,
    pub weekly_total: i64,
    pub term_total: i64,
    pub group_summaries: Vec<GroupRewardSummary>,
    pub student_summaries: Vec<StudentRewardSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: String,
    pub class_id: String,
    pub name: String,
    pub trigger_type: String, // time_of_day | before_class | after_class
    pub trigger_config: serde_json::Value,
    pub action_type: String,  // show_today_board | show_floating_bar | speak_text
    pub action_config: serde_json::Value,
    pub duration_sec: u32,
    pub priority: i32,
    pub respect_fullscreen: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedDevice {
    pub id: String,
    pub device_name: String,
    pub device_type: String,
    pub created_at: String,
    pub last_seen_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationLog {
    pub id: String,
    pub command_id: Option<String>,
    pub actor: String,
    pub action: String,
    pub result_status: String,
    pub result_message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardPayload {
    pub class_info: ClassInfo,
    pub screen_state: ScreenState,
    pub schedule: crate::schedule::ScheduleSnapshot,
    pub announcements: Vec<Announcement>,
    pub countdowns: Vec<Countdown>,
    pub assignments: Vec<Assignment>,
    pub recent_rewards: Vec<RewardRecord>,
    pub weekly_flower_total: i64,
    pub student_count: i64,
    pub server_time: DateTime<Utc>,
}
