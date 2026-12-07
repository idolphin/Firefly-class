use crate::models::{ScheduleOverride, Subject, TimeSlot, TimetableEntry};
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayPhase {
    BeforeSchool,
    InClass,
    Break,
    AfterSchool,
    Weekend,
    Holiday,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedPeriod {
    pub time_slot_id: String,
    pub slot_name: String,
    pub start_time: String,
    pub end_time: String,
    pub subject_id: String,
    pub subject_name: String,
    pub short_name: String,
    pub color: String,
    pub prep_note: String,
    pub is_overridden: bool,
    pub override_note: Option<String>,
    pub status: String, // past | current | upcoming
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleSnapshot {
    pub date: String,
    pub weekday: u32,
    pub weekday_label: String,
    pub week_number: u32,
    pub week_parity: String, // odd | even
    pub week_parity_label: String,
    pub holiday_note: Option<String>,
    pub phase: DayPhase,
    pub phase_label: String,
    pub current_period: Option<ResolvedPeriod>,
    pub next_period: Option<ResolvedPeriod>,
    pub minutes_until_next: Option<i64>,
    pub today_periods: Vec<ResolvedPeriod>,
}

fn parse_hm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

pub fn weekday_cn(weekday: u32) -> &'static str {
    match weekday {
        1 => "星期一",
        2 => "星期二",
        3 => "星期三",
        4 => "星期四",
        5 => "星期五",
        6 => "星期六",
        _ => "星期日",
    }
}

/// Computes term week number (1-based) and odd/even parity relative to `term_start_date` (YYYY-MM-DD).
/// Falls back to ISO week number if term_start_date is missing or invalid.
pub fn resolve_week_parity(today: NaiveDate, term_start_date: Option<&str>) -> (u32, &'static str, &'static str) {
    let week_no = term_start_date
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .map(|start| {
            // Align both dates to Monday of their respective weeks so Mon..Sun share the same term week
            let start_mon = start - chrono::Duration::days(start.weekday().num_days_from_monday() as i64);
            let today_mon = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
            let weeks = today_mon.signed_duration_since(start_mon).num_days().div_euclid(7) + 1;
            weeks.max(1) as u32
        })
        .unwrap_or_else(|| today.iso_week().week());

    if week_no % 2 == 1 {
        (week_no, "odd", "单周")
    } else {
        (week_no, "even", "双周")
    }
}

pub fn evaluate_schedule(
    slots: &[TimeSlot],
    entries: &[TimetableEntry],
    subjects: &[Subject],
    overrides: &[ScheduleOverride],
    now: NaiveDateTime,
) -> ScheduleSnapshot {
    evaluate_schedule_with_term(slots, entries, subjects, overrides, now, None)
}

pub fn evaluate_schedule_with_term(
    slots: &[TimeSlot],
    entries: &[TimetableEntry],
    subjects: &[Subject],
    overrides: &[ScheduleOverride],
    now: NaiveDateTime,
    term_start_date: Option<&str>,
) -> ScheduleSnapshot {
    let date_str = now.date().format("%Y-%m-%d").to_string();
    let weekday = now.weekday().number_from_monday();
    let now_time = now.time();
    let (week_number, week_parity, week_parity_label) = resolve_week_parity(now.date(), term_start_date);

    // Check full-day holiday override first
    let today_overrides: Vec<&ScheduleOverride> = overrides
        .iter()
        .filter(|o| o.override_date == date_str)
        .collect();

    if let Some(holiday) = today_overrides
        .iter()
        .find(|o| o.override_type == "holiday" || o.time_slot_id == "__all__")
    {
        let note = if holiday.note.trim().is_empty() {
            "节假日 / 特殊停课日".to_string()
        } else {
            holiday.note.clone()
        };
        return ScheduleSnapshot {
            date: date_str,
            weekday,
            weekday_label: weekday_cn(weekday).to_string(),
            week_number,
            week_parity: week_parity.to_string(),
            week_parity_label: week_parity_label.to_string(),
            holiday_note: Some(note.clone()),
            phase: DayPhase::Holiday,
            phase_label: note,
            current_period: None,
            next_period: None,
            minutes_until_next: None,
            today_periods: Vec::new(),
        };
    }

    let subject_map: HashMap<&str, &Subject> =
        subjects.iter().map(|s| (s.id.as_str(), s)).collect();
    let override_map: HashMap<&str, &ScheduleOverride> = today_overrides
        .iter()
        .map(|o| (o.time_slot_id.as_str(), *o))
        .collect();

    let mut sorted_slots = slots.to_vec();
    sorted_slots.sort_by_key(|s| s.sort_order);

    let mut today_periods = Vec::new();
    for slot in &sorted_slots {
        let mut is_overridden = false;
        let mut override_note = None;

        let subject_id_opt = if let Some(ov) = override_map.get(slot.id.as_str()) {
            is_overridden = true;
            if !ov.note.trim().is_empty() {
                override_note = Some(ov.note.clone());
            }
            if ov.override_type == "cancel" {
                None
            } else {
                ov.subject_id.clone()
            }
        } else {
            // Prefer exact parity match (odd/even) over general "all" rule
            entries
                .iter()
                .find(|e| {
                    e.weekday as u32 == weekday
                        && e.time_slot_id == slot.id
                        && e.week_parity == week_parity
                })
                .or_else(|| {
                    entries.iter().find(|e| {
                        e.weekday as u32 == weekday
                            && e.time_slot_id == slot.id
                            && e.week_parity == "all"
                    })
                })
                .map(|e| e.subject_id.clone())
        };

        let Some(subject_id) = subject_id_opt else {
            continue;
        };
        let Some(subj) = subject_map.get(subject_id.as_str()) else {
            continue;
        };

        let start = parse_hm(&slot.start_time);
        let end = parse_hm(&slot.end_time);
        let status = match (start, end) {
            (Some(s), Some(e)) if now_time >= s && now_time < e => "current",
            (Some(_), Some(e)) if now_time >= e => "past",
            _ => "upcoming",
        };

        today_periods.push(ResolvedPeriod {
            time_slot_id: slot.id.clone(),
            slot_name: slot.name.clone(),
            start_time: slot.start_time.clone(),
            end_time: slot.end_time.clone(),
            subject_id: subj.id.clone(),
            subject_name: subj.name.clone(),
            short_name: subj.short_name.clone(),
            color: subj.color.clone(),
            prep_note: subj.prep_note.clone(),
            is_overridden,
            override_note,
            status: status.to_string(),
        });
    }

    if today_periods.is_empty() {
        return ScheduleSnapshot {
            date: date_str,
            weekday,
            weekday_label: weekday_cn(weekday).to_string(),
            week_number,
            week_parity: week_parity.to_string(),
            week_parity_label: week_parity_label.to_string(),
            holiday_note: None,
            phase: DayPhase::Weekend,
            phase_label: "休假 / 无排课".to_string(),
            current_period: None,
            next_period: None,
            minutes_until_next: None,
            today_periods,
        };
    }

    let current_period = today_periods
        .iter()
        .find(|p| p.status == "current")
        .cloned();
    let next_period = today_periods
        .iter()
        .find(|p| p.status == "upcoming")
        .cloned();

    let (phase, phase_label) = if current_period.is_some() {
        (DayPhase::InClass, "上课中")
    } else if next_period.is_some() && today_periods.iter().all(|p| p.status == "upcoming") {
        (DayPhase::BeforeSchool, "课前准备")
    } else if next_period.is_some() {
        (DayPhase::Break, "课间休息")
    } else {
        (DayPhase::AfterSchool, "已放学")
    };

    let minutes_until_next = next_period.as_ref().and_then(|p| {
        parse_hm(&p.start_time).map(|start| {
            let diff = start.signed_duration_since(now_time).num_minutes();
            diff.max(0)
        })
    });

    ScheduleSnapshot {
        date: date_str,
        weekday,
        weekday_label: weekday_cn(weekday).to_string(),
        week_number,
        week_parity: week_parity.to_string(),
        week_parity_label: week_parity_label.to_string(),
        holiday_note: None,
        phase,
        phase_label: phase_label.to_string(),
        current_period,
        next_period,
        minutes_until_next,
        today_periods,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Announcement;

    fn sample_data() -> (Vec<TimeSlot>, Vec<TimetableEntry>, Vec<Subject>) {
        let subjects = vec![
            Subject {
                id: "sub-cn".into(),
                class_id: "c1".into(),
                name: "语文".into(),
                short_name: "语".into(),
                color: "#d97706".into(),
                prep_note: "请准备语文课本".into(),
            },
            Subject {
                id: "sub-math".into(),
                class_id: "c1".into(),
                name: "数学".into(),
                short_name: "数".into(),
                color: "#2563eb".into(),
                prep_note: "请准备数学课本和直尺".into(),
            },
            Subject {
                id: "sub-sci".into(),
                class_id: "c1".into(),
                name: "科学".into(),
                short_name: "科".into(),
                color: "#0d9488".into(),
                prep_note: "请准备科学实验单".into(),
            },
        ];
        let slots = vec![
            TimeSlot {
                id: "s1".into(),
                class_id: "c1".into(),
                name: "第一节".into(),
                slot_type: "class".into(),
                start_time: "08:30".into(),
                end_time: "09:10".into(),
                sort_order: 1,
            },
            TimeSlot {
                id: "s2".into(),
                class_id: "c1".into(),
                name: "第二节".into(),
                slot_type: "class".into(),
                start_time: "09:20".into(),
                end_time: "10:00".into(),
                sort_order: 2,
            },
        ];
        let entries = vec![
            TimetableEntry {
                id: "e1".into(),
                class_id: "c1".into(),
                weekday: 2, // Tuesday
                week_parity: "all".into(),
                time_slot_id: "s1".into(),
                subject_id: "sub-cn".into(),
                room: "四(1)教室".into(),
            },
            TimetableEntry {
                id: "e2-odd".into(),
                class_id: "c1".into(),
                weekday: 2,
                week_parity: "odd".into(),
                time_slot_id: "s2".into(),
                subject_id: "sub-math".into(),
                room: "四(1)教室".into(),
            },
            TimetableEntry {
                id: "e2-even".into(),
                class_id: "c1".into(),
                weekday: 2,
                week_parity: "even".into(),
                time_slot_id: "s2".into(),
                subject_id: "sub-sci".into(),
                room: "实验室".into(),
            },
        ];
        (slots, entries, subjects)
    }

    #[test]
    fn evaluates_in_class_break_parity_and_holiday_override() {
        let (slots, entries, subjects) = sample_data();
        // Term starts 2026-11-30 (Monday, Week 1 = odd)
        let d_odd = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let d_even = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();

        let odd_snap = evaluate_schedule_with_term(
            &slots,
            &entries,
            &subjects,
            &[],
            d_odd.and_hms_opt(8, 45, 0).unwrap(),
            Some("2026-11-30"),
        );
        assert_eq!(odd_snap.week_number, 1);
        assert_eq!(odd_snap.week_parity, "odd");
        assert_eq!(odd_snap.phase, DayPhase::InClass);
        assert_eq!(odd_snap.current_period.unwrap().subject_name, "语文");
        assert_eq!(odd_snap.next_period.unwrap().subject_name, "数学");

        // Week 2 (even) should select 科学 instead of 数学 for s2
        let even_snap = evaluate_schedule_with_term(
            &slots,
            &entries,
            &subjects,
            &[],
            d_even.and_hms_opt(9, 15, 0).unwrap(),
            Some("2026-11-30"),
        );
        assert_eq!(even_snap.week_number, 2);
        assert_eq!(even_snap.week_parity, "even");
        assert_eq!(even_snap.phase, DayPhase::Break);
        assert_eq!(even_snap.minutes_until_next, Some(5));
        assert_eq!(even_snap.next_period.unwrap().subject_name, "科学");

        // Full-day holiday override
        let holiday = vec![ScheduleOverride {
            id: "ov-hol".into(),
            class_id: "c1".into(),
            override_date: "2026-12-01".into(),
            time_slot_id: "__all__".into(),
            override_type: "holiday".into(),
            subject_id: None,
            note: "学校秋游社会实践日".into(),
        }];
        let hol_snap = evaluate_schedule_with_term(
            &slots,
            &entries,
            &subjects,
            &holiday,
            d_odd.and_hms_opt(8, 45, 0).unwrap(),
            Some("2026-11-30"),
        );
        assert_eq!(hol_snap.phase, DayPhase::Holiday);
        assert_eq!(hol_snap.holiday_note.as_deref(), Some("学校秋游社会实践日"));
        assert!(hol_snap.today_periods.is_empty());
    }

    #[test]
    fn filters_announcement_effective_and_expiry_window() {
        let ann = Announcement {
            id: "a1".into(),
            class_id: "c1".into(),
            title: "限时通知".into(),
            content: "内容".into(),
            status: "published".into(),
            is_pinned: true,
            starts_at: Some("2026-12-07T08:00".into()),
            expires_at: Some("2026-12-07T16:00".into()),
            updated_at: "2026-12-07T00:00:00Z".into(),
        };
        let d = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert!(!ann.is_active_at(d.and_hms_opt(7, 30, 0).unwrap()));
        assert!(ann.is_active_at(d.and_hms_opt(10, 0, 0).unwrap()));
        assert!(!ann.is_active_at(d.and_hms_opt(17, 0, 0).unwrap()));
    }
}
