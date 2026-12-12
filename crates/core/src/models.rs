use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Note,
    Timetable,
}

impl CardKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardKind::Note => "note",
            CardKind::Timetable => "timetable",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "timetable" => CardKind::Timetable,
            _ => CardKind::Note,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardColor {
    Cream,
    Navy,
    Amber,
    Sky,
    Teal,
    Mint,
    Snow,
    Coral,
}

impl CardColor {
    pub fn as_str(&self) -> &'static str {
        match self {
            CardColor::Cream => "cream",
            CardColor::Navy => "navy",
            CardColor::Amber => "amber",
            CardColor::Sky => "sky",
            CardColor::Teal => "teal",
            CardColor::Mint => "mint",
            CardColor::Snow => "snow",
            CardColor::Coral => "coral",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "navy" => CardColor::Navy,
            "amber" => CardColor::Amber,
            "sky" => CardColor::Sky,
            "teal" => CardColor::Teal,
            "mint" => CardColor::Mint,
            "snow" => CardColor::Snow,
            "coral" => CardColor::Coral,
            _ => CardColor::Cream,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardCard {
    pub id: String,
    pub kind: CardKind,
    pub title: String,
    pub content: String,
    pub color: CardColor,
    pub column_index: u8,
    pub sort_order: i32,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetablePeriod {
    pub weekday: u8,
    pub period_index: u8,
    pub section: String,
    pub label: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodaySchedule {
    pub weekday: u8,
    pub weekday_label: String,
    pub is_weekend: bool,
    pub morning: Vec<TimetablePeriod>,
    pub afternoon: Vec<TimetablePeriod>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    Wallpaper,
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontFamily {
    Handwriting,
    Wenkai,
    Sans,
}

impl Default for FontFamily {
    fn default() -> Self {
        Self::Handwriting
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardConfig {
    pub font_scale: f32,
    #[serde(default)]
    pub font_family: FontFamily,
    pub left_margin_px: u32,
    pub backdrop_mode: BackdropMode,
    pub pinned_to_desktop: bool,
    pub remote_access_enabled: bool,
}

impl Default for BoardConfig {
    fn default() -> Self {
        Self {
            font_scale: 1.0,
            font_family: FontFamily::Handwriting,
            left_margin_px: 168,
            backdrop_mode: if cfg!(target_os = "windows") {
                BackdropMode::Transparent
            } else {
                BackdropMode::Wallpaper
            },
            pinned_to_desktop: true,
            remote_access_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanInfo {
    pub lan_ip: String,
    pub port: u16,
    pub mobile_url: String,
    pub remote_access_enabled: bool,
    pub paired_device_count: usize,
    pub is_desktop_host: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedDeviceInfo {
    pub id: String,
    pub device_name: String,
    pub created_at: String,
    pub last_seen_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardPayload {
    pub today_date_label: String,
    pub today_iso: String,
    pub weekday: u8,
    pub weekday_label: String,
    pub cards: Vec<BoardCard>,
    pub today_schedule: TodaySchedule,
    pub weekly_timetable: Vec<TimetablePeriod>,
    pub config: BoardConfig,
    pub lan: LanInfo,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateCardInput {
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default = "default_color")]
    pub color: CardColor,
    #[serde(default)]
    pub column_index: u8,
    pub sort_order: Option<i32>,
}

fn default_color() -> CardColor {
    CardColor::Cream
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateCardInput {
    pub title: Option<String>,
    pub content: Option<String>,
    pub color: Option<CardColor>,
    pub column_index: Option<u8>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveTimetableInput {
    pub periods: Vec<TimetablePeriod>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateConfigInput {
    pub font_scale: Option<f32>,
    pub font_family: Option<FontFamily>,
    pub left_margin_px: Option<u32>,
    pub backdrop_mode: Option<BackdropMode>,
    pub pinned_to_desktop: Option<bool>,
    pub remote_access_enabled: Option<bool>,
}

pub fn weekday_cn(weekday: u8) -> &'static str {
    match weekday {
        1 => "星期一",
        2 => "星期二",
        3 => "星期三",
        4 => "星期四",
        5 => "星期五",
        6 => "星期六",
        7 => "星期日",
        _ => "星期一",
    }
}

pub fn build_today_schedule(entries: &[TimetablePeriod], weekday: u8) -> TodaySchedule {
    let mut day_entries: Vec<TimetablePeriod> = entries
        .iter()
        .filter(|e| e.weekday == weekday && !e.subject.trim().is_empty())
        .cloned()
        .collect();
    day_entries.sort_by_key(|e| e.period_index);

    let morning = day_entries
        .iter()
        .filter(|e| e.section != "afternoon")
        .cloned()
        .collect();
    let afternoon = day_entries
        .iter()
        .filter(|e| e.section == "afternoon")
        .cloned()
        .collect();

    TodaySchedule {
        weekday,
        weekday_label: weekday_cn(weekday).to_string(),
        is_weekend: weekday >= 6,
        morning,
        afternoon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_today_schedule_grouped_and_sorted() {
        let entries = vec![
            TimetablePeriod {
                weekday: 4,
                period_index: 5,
                section: "afternoon".into(),
                label: "第5节".into(),
                subject: "体育".into(),
            },
            TimetablePeriod {
                weekday: 4,
                period_index: 2,
                section: "morning".into(),
                label: "第2节".into(),
                subject: "数学".into(),
            },
            TimetablePeriod {
                weekday: 4,
                period_index: 1,
                section: "morning".into(),
                label: "第1节".into(),
                subject: "语文".into(),
            },
            TimetablePeriod {
                weekday: 1,
                period_index: 1,
                section: "morning".into(),
                label: "第1节".into(),
                subject: "道德与法治".into(),
            },
        ];

        let today = build_today_schedule(&entries, 4);
        assert_eq!(today.weekday_label, "星期四");
        assert!(!today.is_weekend);
        assert_eq!(today.morning.len(), 2);
        assert_eq!(today.morning[0].subject, "语文");
        assert_eq!(today.morning[1].subject, "数学");
        assert_eq!(today.afternoon.len(), 1);
        assert_eq!(today.afternoon[0].subject, "体育");
    }
}
