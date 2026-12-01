use crate::models::{ScheduleOverride, Subject, TimeSlot, TimetableEntry};
use chrono::{Datelike, NaiveDateTime, NaiveTime};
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
    pub status: String, // past | current | upcoming
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleSnapshot {
    pub date: String,
    pub weekday: u32,
    pub weekday_label: String,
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

pub fn evaluate_schedule(
    slots: &[TimeSlot],
    entries: &[TimetableEntry],
    subjects: &[Subject],
    overrides: &[ScheduleOverride],
    now: NaiveDateTime,
) -> ScheduleSnapshot {
    let date_str = now.date().format("%Y-%m-%d").to_string();
    let weekday = now.weekday().number_from_monday();
    let now_time = now.time();

    let subject_map: HashMap<&str, &Subject> =
        subjects.iter().map(|s| (s.id.as_str(), s)).collect();
    let override_map: HashMap<&str, &ScheduleOverride> = overrides
        .iter()
        .filter(|o| o.override_date == date_str)
        .map(|o| (o.time_slot_id.as_str(), o))
        .collect();

    let mut sorted_slots = slots.to_vec();
    sorted_slots.sort_by_key(|s| s.sort_order);

    // For weekend demo readability, if Sat/Sun has no entries, still report Weekend phase
    // while keeping today_periods empty unless overridden.
    let mut today_periods = Vec::new();
    for slot in &sorted_slots {
        let mut is_overridden = false;
        let subject_id_opt = if let Some(ov) = override_map.get(slot.id.as_str()) {
            is_overridden = true;
            if ov.override_type == "cancel" {
                None
            } else {
                ov.subject_id.clone()
            }
        } else {
            entries
                .iter()
                .find(|e| e.weekday as u32 == weekday && e.time_slot_id == slot.id)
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
            status: status.to_string(),
        });
    }

    if today_periods.is_empty() {
        return ScheduleSnapshot {
            date: date_str,
            weekday,
            weekday_label: weekday_cn(weekday).to_string(),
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
    use chrono::NaiveDate;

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
                id: "e2".into(),
                class_id: "c1".into(),
                weekday: 2,
                week_parity: "all".into(),
                time_slot_id: "s2".into(),
                subject_id: "sub-math".into(),
                room: "四(1)教室".into(),
            },
        ];
        (slots, entries, subjects)
    }

    #[test]
    fn evaluates_in_class_break_and_override() {
        let (slots, entries, subjects) = sample_data();
        // 2026-12-01 is Tuesday
        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

        let in_class = evaluate_schedule(&slots, &entries, &subjects, &[], d.and_hms_opt(8, 45, 0).unwrap());
        assert_eq!(in_class.phase, DayPhase::InClass);
        assert_eq!(in_class.current_period.unwrap().subject_name, "语文");
        assert_eq!(in_class.next_period.unwrap().subject_name, "数学");

        let on_break = evaluate_schedule(&slots, &entries, &subjects, &[], d.and_hms_opt(9, 15, 0).unwrap());
        assert_eq!(on_break.phase, DayPhase::Break);
        assert_eq!(on_break.minutes_until_next, Some(5));

        let overrides = vec![ScheduleOverride {
            id: "ov1".into(),
            class_id: "c1".into(),
            override_date: "2026-12-01".into(),
            time_slot_id: "s1".into(),
            override_type: "replace_subject".into(),
            subject_id: Some("sub-math".into()),
            note: "临时调课".into(),
        }];
        let overridden = evaluate_schedule(&slots, &entries, &subjects, &overrides, d.and_hms_opt(8, 45, 0).unwrap());
        assert_eq!(overridden.current_period.unwrap().subject_name, "数学");
        assert!(overridden.today_periods[0].is_overridden);
    }
}
