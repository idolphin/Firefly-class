use crate::models::AutomationRule;
use crate::schedule::ScheduleSnapshot;
use chrono::{Datelike, NaiveDateTime, NaiveTime};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct DueRuleMatch {
    pub rule: AutomationRule,
    pub fire_key: String,
    pub scheduled_hm: String,
}

/// Evaluates rules due RIGHT NOW within a strict 60-second anti-stale-replay window.
/// Rules whose trigger timestamp is older than 60 seconds (e.g. after sleep/reboot/disconnect)
/// are intentionally NEVER replayed.
pub fn evaluate_due_rules(
    rules: &[AutomationRule],
    schedule: &ScheduleSnapshot,
    now: NaiveDateTime,
    already_fired: &HashSet<String>,
) -> Vec<DueRuleMatch> {
    let date_str = now.date().format("%Y-%m-%d").to_string();
    let weekday = now.weekday().number_from_monday() as i64;
    let now_time = now.time();

    let mut matches = Vec::new();
    let mut enabled_rules: Vec<&AutomationRule> = rules.iter().filter(|r| r.enabled).collect();
    enabled_rules.sort_by(|a, b| b.priority.cmp(&a.priority));

    for rule in enabled_rules {
        if let Some(days) = rule
            .trigger_config
            .get("weekdays")
            .and_then(|v| v.as_array())
        {
            let allowed = days.iter().any(|d| d.as_i64() == Some(weekday));
            if !allowed {
                continue;
            }
        }

        let target_times = resolve_rule_trigger_times(rule, schedule);
        for target in target_times {
            let delta_sec = now_time.signed_duration_since(target).num_seconds();
            // Strict [0, 59] second window prevents firing future rules OR replaying stale/expired rules
            if (0..=59).contains(&delta_sec) {
                let hm = target.format("%H:%M").to_string();
                let fire_key = format!("{}:{}:{}", rule.id, date_str, hm);
                if !already_fired.contains(&fire_key) {
                    matches.push(DueRuleMatch {
                        rule: rule.clone(),
                        fire_key,
                        scheduled_hm: hm,
                    });
                }
            }
        }
    }
    matches
}

fn resolve_rule_trigger_times(rule: &AutomationRule, schedule: &ScheduleSnapshot) -> Vec<NaiveTime> {
    match rule.trigger_type.as_str() {
        "time_of_day" => rule
            .trigger_config
            .get("time")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
            .into_iter()
            .collect(),
        "before_class" => {
            let offset_min = rule
                .trigger_config
                .get("minutes_before")
                .and_then(|v| v.as_i64())
                .unwrap_or(3);
            schedule
                .today_periods
                .iter()
                .filter_map(|p| NaiveTime::parse_from_str(&p.start_time, "%H:%M").ok())
                .map(|t| t - chrono::Duration::minutes(offset_min))
                .collect()
        }
        "after_class" => {
            let offset_min = rule
                .trigger_config
                .get("minutes_after")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            schedule
                .today_periods
                .iter()
                .filter_map(|p| NaiveTime::parse_from_str(&p.end_time, "%H:%M").ok())
                .map(|t| t + chrono::Duration::minutes(offset_min))
                .collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::{DayPhase, ResolvedPeriod};
    use chrono::NaiveDate;
    use serde_json::json;

    #[test]
    fn skips_expired_stale_rules_and_fires_current_window() {
        let rule = AutomationRule {
            id: "r1".into(),
            class_id: "c1".into(),
            name: "课前3分钟提醒".into(),
            trigger_type: "before_class".into(),
            trigger_config: json!({ "minutes_before": 3, "weekdays": [1,2,3,4,5] }),
            action_type: "show_today_board".into(),
            action_config: json!({}),
            duration_sec: 60,
            priority: 10,
            respect_fullscreen: true,
            enabled: true,
        };
        let snap = ScheduleSnapshot {
            date: "2026-12-01".into(),
            weekday: 2,
            weekday_label: "星期二".into(),
            week_number: 1,
            week_parity: "odd".into(),
            week_parity_label: "单周".into(),
            holiday_note: None,
            phase: DayPhase::BeforeSchool,
            phase_label: "课前准备".into(),
            current_period: None,
            next_period: None,
            minutes_until_next: Some(3),
            today_periods: vec![ResolvedPeriod {
                time_slot_id: "s1".into(),
                slot_name: "第一节".into(),
                start_time: "08:30".into(),
                end_time: "09:10".into(),
                subject_id: "cn".into(),
                subject_name: "语文".into(),
                short_name: "语".into(),
                color: "#d97706".into(),
                prep_note: "".into(),
                is_overridden: false,
                override_note: None,
                status: "upcoming".into(),
            }],
        };

        let d = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let fired = HashSet::new();

        // Exact window (08:27:15 -> fires!)
        let due = evaluate_due_rules(&[rule.clone()], &snap, d.and_hms_opt(8, 27, 15).unwrap(), &fired);
        assert_eq!(due.len(), 1);

        // Stale (08:35:00 after sleep/reboot -> MUST NOT replay 08:27 rule)
        let stale = evaluate_due_rules(&[rule], &snap, d.and_hms_opt(8, 35, 0).unwrap(), &fired);
        assert!(stale.is_empty());
    }
}
