use crate::Storage;
use anyhow::{anyhow, Result};
use chrono::{Datelike, Local, Utc};
use firefly_core::{
    Assignment, AssignmentSubmissionRow, GroupRewardSummary, RewardRecord, RewardRule, RewardStats,
    StudentHomeworkHistory, StudentHomeworkHistoryItem, StudentInfo, StudentRewardSummary,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

pub const VALID_SUBMISSION_STATUSES: [&str; 5] = [
    "pending",
    "submitted",
    "missing",
    "makeup",
    "excused",
];

impl Storage {
    // --- Rewards: History, Batch Grant, Revoke, Rules & Stats ---

    pub fn list_rewards_history(
        &self,
        class_id: &str,
        include_revoked: bool,
        target_type: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RewardRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from(
            "SELECT r.id, r.class_id, r.target_type, r.student_id, r.group_id,
                    COALESCE(s.name, g.name, '班级表扬') AS target_name,
                    r.points, r.category, r.reason, r.created_at, r.revoked_at
             FROM rewards r
             LEFT JOIN students s ON r.student_id = s.id
             LEFT JOIN groups g ON r.group_id = g.id
             WHERE r.class_id = ?1",
        );
        if !include_revoked {
            sql.push_str(" AND r.revoked_at IS NULL");
        }
        if let Some(tt) = target_type.filter(|t| *t == "student" || *t == "group") {
            sql.push_str(&format!(" AND r.target_type = '{tt}'"));
        }
        sql.push_str(" ORDER BY r.created_at DESC LIMIT ?2");

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![class_id, limit], |r| {
                Ok(RewardRecord {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    target_type: r.get(2)?,
                    student_id: r.get(3)?,
                    group_id: r.get(4)?,
                    target_name: r.get(5)?,
                    points: r.get(6)?,
                    category: r.get(7)?,
                    reason: r.get(8)?,
                    created_at: r.get(9)?,
                    revoked_at: r.get(10)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn batch_grant_rewards(
        &self,
        class_id: &str,
        target_type: &str,
        student_ids: &[String],
        group_ids: &[String],
        points: i32,
        category: &str,
        reason: &str,
    ) -> Result<Vec<RewardRecord>> {
        let pts = points.clamp(1, 20);
        let cat = match category {
            "highlight" | "stamp" | "wish_reward" => category,
            _ => "red_flower",
        };
        let reason_clean = if reason.trim().is_empty() {
            "表现优秀"
        } else {
            reason.trim()
        };
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut created = Vec::new();

        if target_type == "group" {
            for gid in group_ids {
                let id = format!("rew-{}", Uuid::new_v4().simple());
                tx.execute(
                    "INSERT INTO rewards (id, class_id, target_type, student_id, group_id, points, category, reason, created_at)
                     VALUES (?1, ?2, 'group', NULL, ?3, ?4, ?5, ?6, ?7)",
                    params![id, class_id, gid, pts, cat, reason_clean, now],
                )?;
                let target_name: String = tx
                    .query_row("SELECT name FROM groups WHERE id = ?1", params![gid], |r| r.get(0))
                    .optional()?
                    .unwrap_or_else(|| "小组".to_string());
                created.push(RewardRecord {
                    id,
                    class_id: class_id.to_string(),
                    target_type: "group".to_string(),
                    student_id: None,
                    group_id: Some(gid.clone()),
                    target_name,
                    points: pts,
                    category: cat.to_string(),
                    reason: reason_clean.to_string(),
                    created_at: now.clone(),
                    revoked_at: None,
                });
            }
        } else {
            for sid in student_ids {
                let id = format!("rew-{}", Uuid::new_v4().simple());
                tx.execute(
                    "INSERT INTO rewards (id, class_id, target_type, student_id, group_id, points, category, reason, created_at)
                     VALUES (?1, ?2, 'student', ?3, NULL, ?4, ?5, ?6, ?7)",
                    params![id, class_id, sid, pts, cat, reason_clean, now],
                )?;
                let target_name: String = tx
                    .query_row("SELECT name FROM students WHERE id = ?1", params![sid], |r| r.get(0))
                    .optional()?
                    .unwrap_or_else(|| "同学".to_string());
                created.push(RewardRecord {
                    id,
                    class_id: class_id.to_string(),
                    target_type: "student".to_string(),
                    student_id: Some(sid.clone()),
                    group_id: None,
                    target_name,
                    points: pts,
                    category: cat.to_string(),
                    reason: reason_clean.to_string(),
                    created_at: now.clone(),
                    revoked_at: None,
                });
            }
        }

        tx.commit()?;
        Ok(created)
    }

    pub fn revoke_reward(&self, id: &str) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute(
            "UPDATE rewards SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
            params![now, id],
        )?;
        Ok(affected > 0)
    }

    pub fn get_reward_stats(&self, class_id: &str) -> Result<RewardStats> {
        let today = Local::now().date_naive();
        let week_start = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
        let week_start_ymd = week_start.format("%Y-%m-%d").to_string();
        let term_start_ymd = self.get_term_start_date();

        let conn = self.conn.lock().unwrap();

        let weekly_total: i64 = conn.query_row(
            "SELECT COALESCE(SUM(points), 0) FROM rewards
             WHERE class_id = ?1 AND revoked_at IS NULL AND substr(created_at, 1, 10) >= ?2",
            params![class_id, week_start_ymd],
            |r| r.get(0),
        )?;

        let term_total: i64 = conn.query_row(
            "SELECT COALESCE(SUM(points), 0) FROM rewards
             WHERE class_id = ?1 AND revoked_at IS NULL AND substr(created_at, 1, 10) >= ?2",
            params![class_id, term_start_ymd],
            |r| r.get(0),
        )?;

        // Group summaries: include direct group awards + member student awards so group totals reflect collective effort
        let mut g_stmt = conn.prepare(
            "SELECT g.id, g.name, g.color,
                    COALESCE((
                        SELECT SUM(r.points) FROM rewards r
                        LEFT JOIN group_members gm ON r.student_id = gm.student_id
                        WHERE r.class_id = g.class_id AND r.revoked_at IS NULL
                          AND substr(r.created_at, 1, 10) >= ?2
                          AND (r.group_id = g.id OR gm.group_id = g.id)
                    ), 0) AS weekly_pts,
                    COALESCE((
                        SELECT SUM(r.points) FROM rewards r
                        LEFT JOIN group_members gm ON r.student_id = gm.student_id
                        WHERE r.class_id = g.class_id AND r.revoked_at IS NULL
                          AND substr(r.created_at, 1, 10) >= ?3
                          AND (r.group_id = g.id OR gm.group_id = g.id)
                    ), 0) AS term_pts
             FROM groups g
             WHERE g.class_id = ?1
             ORDER BY term_pts DESC, g.sort_order ASC",
        )?;
        let group_summaries = g_stmt
            .query_map(params![class_id, week_start_ymd, term_start_ymd], |r| {
                Ok(GroupRewardSummary {
                    group_id: r.get(0)?,
                    group_name: r.get(1)?,
                    color: r.get(2)?,
                    weekly_points: r.get(3)?,
                    term_points: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        // Student summaries (strictly teacher-only, never exposed on student screen)
        let mut s_stmt = conn.prepare(
            "SELECT s.id, s.student_no, s.name, g.name,
                    COALESCE((
                        SELECT SUM(r.points) FROM rewards r
                        WHERE r.student_id = s.id AND r.revoked_at IS NULL
                          AND substr(r.created_at, 1, 10) >= ?2
                    ), 0) AS weekly_pts,
                    COALESCE((
                        SELECT SUM(r.points) FROM rewards r
                        WHERE r.student_id = s.id AND r.revoked_at IS NULL
                          AND substr(r.created_at, 1, 10) >= ?3
                    ), 0) AS term_pts
             FROM students s
             LEFT JOIN group_members gm ON s.id = gm.student_id
             LEFT JOIN groups g ON gm.group_id = g.id
             WHERE s.class_id = ?1 AND s.active = 1
             ORDER BY term_pts DESC, s.student_no ASC",
        )?;
        let student_summaries = s_stmt
            .query_map(params![class_id, week_start_ymd, term_start_ymd], |r| {
                Ok(StudentRewardSummary {
                    student_id: r.get(0)?,
                    student_no: r.get(1)?,
                    student_name: r.get(2)?,
                    group_name: r.get(3)?,
                    weekly_points: r.get(4)?,
                    term_points: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(RewardStats {
            week_start_date: week_start_ymd,
            term_start_date: term_start_ymd,
            weekly_total,
            term_total,
            group_summaries,
            student_summaries,
        })
    }

    pub fn list_reward_rules(&self, class_id: &str) -> Result<Vec<RewardRule>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, category, target_type, default_points, sort_order, enabled
             FROM reward_rules WHERE class_id = ?1 ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(RewardRule {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    name: r.get(2)?,
                    category: r.get(3)?,
                    target_type: r.get(4)?,
                    default_points: r.get(5)?,
                    sort_order: r.get(6)?,
                    enabled: r.get::<_, i64>(7)? != 0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_reward_rule(
        &self,
        class_id: &str,
        id: Option<&str>,
        name: &str,
        category: &str,
        target_type: &str,
        default_points: i32,
        enabled: bool,
    ) -> Result<RewardRule> {
        let conn = self.conn.lock().unwrap();
        let rid = id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("rr-{}", Uuid::new_v4().simple()));
        let next_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM reward_rules WHERE class_id = ?1",
                params![class_id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        let pts = default_points.clamp(1, 20);
        let cat = match category {
            "highlight" | "stamp" | "wish_reward" => category,
            _ => "red_flower",
        };
        let tt = match target_type {
            "student" | "group" => target_type,
            _ => "both",
        };
        conn.execute(
            "INSERT INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, category = excluded.category, target_type = excluded.target_type, default_points = excluded.default_points, enabled = excluded.enabled",
            params![rid, class_id, name, cat, tt, pts, next_order, if enabled { 1 } else { 0 }],
        )?;
        Ok(RewardRule {
            id: rid,
            class_id: class_id.to_string(),
            name: name.to_string(),
            category: cat.to_string(),
            target_type: tt.to_string(),
            default_points: pts,
            sort_order: next_order,
            enabled,
        })
    }

    pub fn delete_reward_rule(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM reward_rules WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    // --- Assignments: Full CRUD, 5-State Batch Check-in & Student History ---

    pub fn list_assignments_filtered(
        &self,
        class_id: &str,
        assign_date: Option<&str>,
        subject_id: Option<&str>,
    ) -> Result<Vec<Assignment>> {
        let conn = self.conn.lock().unwrap();
        let total_students: i64 = conn.query_row(
            "SELECT COUNT(*) FROM students WHERE class_id = ?1 AND active = 1",
            params![class_id],
            |r| r.get(0),
        )?;

        let mut sql = String::from(
            "SELECT a.id, a.class_id, a.subject_id, s.name, a.title, a.description, a.assign_date, a.due_at, a.attachment_path,
                    (SELECT COUNT(*) FROM assignment_submissions sub JOIN students st ON sub.student_id = st.id WHERE sub.assignment_id = a.id AND st.active = 1 AND sub.status = 'submitted'),
                    (SELECT COUNT(*) FROM assignment_submissions sub JOIN students st ON sub.student_id = st.id WHERE sub.assignment_id = a.id AND st.active = 1 AND sub.status = 'missing'),
                    (SELECT COUNT(*) FROM assignment_submissions sub JOIN students st ON sub.student_id = st.id WHERE sub.assignment_id = a.id AND st.active = 1 AND sub.status = 'makeup'),
                    (SELECT COUNT(*) FROM assignment_submissions sub JOIN students st ON sub.student_id = st.id WHERE sub.assignment_id = a.id AND st.active = 1 AND sub.status = 'excused')
             FROM assignments a
             JOIN subjects s ON a.subject_id = s.id
             WHERE a.class_id = ?1",
        );
        if let Some(d) = assign_date.filter(|s| !s.trim().is_empty()) {
            let safe = d.replace('\'', "");
            sql.push_str(&format!(" AND a.assign_date = '{safe}'"));
        }
        if let Some(sub) = subject_id.filter(|s| !s.trim().is_empty()) {
            let safe = sub.replace('\'', "");
            sql.push_str(&format!(" AND a.subject_id = '{safe}'"));
        }
        sql.push_str(" ORDER BY a.assign_date DESC, a.created_at DESC");

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                let submitted: i64 = r.get(9)?;
                let missing: i64 = r.get(10)?;
                let makeup: i64 = r.get(11)?;
                let excused: i64 = r.get(12)?;
                let pending = (total_students - submitted - missing - makeup - excused).max(0);
                Ok(Assignment {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    subject_id: r.get(2)?,
                    subject_name: r.get(3)?,
                    title: r.get(4)?,
                    description: r.get(5)?,
                    assign_date: r.get(6)?,
                    due_at: r.get(7)?,
                    attachment_path: r.get(8)?,
                    submitted_count: submitted,
                    missing_count: missing,
                    makeup_count: makeup,
                    excused_count: excused,
                    pending_count: pending,
                    total_students,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_assignment(
        &self,
        class_id: &str,
        subject_id: &str,
        title: &str,
        description: &str,
        assign_date: &str,
        due_at: &str,
        attachment_path: Option<&str>,
    ) -> Result<Assignment> {
        let id = format!("asg-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let clean_att = attachment_path.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO assignments (id, class_id, subject_id, title, description, assign_date, due_at, attachment_path, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, class_id, subject_id, title, description, assign_date, due_at, clean_att, now],
        )?;
        let subject_name: String = conn
            .query_row("SELECT name FROM subjects WHERE id = ?1", params![subject_id], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| "学科".to_string());
        let total_students: i64 = conn.query_row(
            "SELECT COUNT(*) FROM students WHERE class_id = ?1 AND active = 1",
            params![class_id],
            |r| r.get(0),
        )?;
        Ok(Assignment {
            id,
            class_id: class_id.to_string(),
            subject_id: subject_id.to_string(),
            subject_name,
            title: title.to_string(),
            description: description.to_string(),
            assign_date: assign_date.to_string(),
            due_at: due_at.to_string(),
            attachment_path: clean_att,
            submitted_count: 0,
            missing_count: 0,
            makeup_count: 0,
            excused_count: 0,
            pending_count: total_students,
            total_students,
        })
    }

    pub fn update_assignment(
        &self,
        id: &str,
        subject_id: &str,
        title: &str,
        description: &str,
        assign_date: &str,
        due_at: &str,
        attachment_path: Option<&str>,
    ) -> Result<bool> {
        let clean_att = attachment_path.map(str::trim).filter(|s| !s.is_empty());
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute(
            "UPDATE assignments SET subject_id = ?1, title = ?2, description = ?3, assign_date = ?4, due_at = ?5, attachment_path = ?6
             WHERE id = ?7",
            params![subject_id, title, description, assign_date, due_at, clean_att, id],
        )?;
        Ok(affected > 0)
    }

    pub fn delete_assignment(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM assignments WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_assignment_submissions(
        &self,
        class_id: &str,
        assignment_id: &str,
    ) -> Result<Vec<AssignmentSubmissionRow>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.student_no, s.name, g.id, g.name,
                    COALESCE(sub.status, 'pending'), COALESCE(sub.note, ''), sub.updated_at
             FROM students s
             LEFT JOIN group_members gm ON s.id = gm.student_id
             LEFT JOIN groups g ON gm.group_id = g.id
             LEFT JOIN assignment_submissions sub ON sub.student_id = s.id AND sub.assignment_id = ?2
             WHERE s.class_id = ?1 AND s.active = 1
             ORDER BY s.student_no ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id, assignment_id], |r| {
                Ok(AssignmentSubmissionRow {
                    assignment_id: assignment_id.to_string(),
                    student_id: r.get(0)?,
                    student_no: r.get(1)?,
                    student_name: r.get(2)?,
                    group_id: r.get(3)?,
                    group_name: r.get(4)?,
                    status: r.get(5)?,
                    note: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn batch_upsert_submissions(
        &self,
        assignment_id: &str,
        student_ids: &[String],
        status: &str,
        note: Option<&str>,
    ) -> Result<usize> {
        if !VALID_SUBMISSION_STATUSES.contains(&status) {
            return Err(anyhow!("无效的作业状态：{}", status));
        }
        let now = Utc::now().to_rfc3339();
        let note_clean = note.unwrap_or("").trim();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut count = 0usize;
        for sid in student_ids {
            let id = format!("subm-{}-{}", assignment_id, sid);
            tx.execute(
                "INSERT INTO assignment_submissions (id, assignment_id, student_id, status, note, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(assignment_id, student_id) DO UPDATE SET status = excluded.status, note = excluded.note, updated_at = excluded.updated_at",
                params![id, assignment_id, sid, status, note_clean, now],
            )?;
            count += 1;
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn list_student_ids_by_group(&self, class_id: &str, group_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id FROM students s
             JOIN group_members gm ON s.id = gm.student_id
             WHERE s.class_id = ?1 AND s.active = 1 AND gm.group_id = ?2
             ORDER BY s.student_no ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id, group_id], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_student_homework_history(
        &self,
        class_id: &str,
        student_id: &str,
    ) -> Result<Option<StudentHomeworkHistory>> {
        let conn = self.conn.lock().unwrap();
        let student: Option<StudentInfo> = conn
            .query_row(
                "SELECT s.id, s.class_id, s.student_no, s.name, s.gender, g.id, g.name, s.active
                 FROM students s
                 LEFT JOIN group_members gm ON s.id = gm.student_id
                 LEFT JOIN groups g ON gm.group_id = g.id
                 WHERE s.class_id = ?1 AND s.id = ?2",
                params![class_id, student_id],
                |r| {
                    Ok(StudentInfo {
                        id: r.get(0)?,
                        class_id: r.get(1)?,
                        student_no: r.get(2)?,
                        name: r.get(3)?,
                        gender: r.get(4)?,
                        group_id: r.get(5)?,
                        group_name: r.get(6)?,
                        active: r.get::<_, i64>(7)? != 0,
                    })
                },
            )
            .optional()?;
        let Some(student) = student else {
            return Ok(None);
        };

        let mut stmt = conn.prepare(
            "SELECT a.id, a.assign_date, s.name, a.title, a.due_at,
                    COALESCE(sub.status, 'pending'), COALESCE(sub.note, ''), sub.updated_at
             FROM assignments a
             JOIN subjects s ON a.subject_id = s.id
             LEFT JOIN assignment_submissions sub ON sub.assignment_id = a.id AND sub.student_id = ?2
             WHERE a.class_id = ?1
             ORDER BY a.assign_date DESC, a.created_at DESC",
        )?;
        let items = stmt
            .query_map(params![class_id, student_id], |r| {
                Ok(StudentHomeworkHistoryItem {
                    assignment_id: r.get(0)?,
                    assign_date: r.get(1)?,
                    subject_name: r.get(2)?,
                    title: r.get(3)?,
                    due_at: r.get(4)?,
                    status: r.get(5)?,
                    note: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut submitted = 0;
        let mut makeup = 0;
        let mut missing = 0;
        let mut excused = 0;
        let mut pending = 0;
        for item in &items {
            match item.status.as_str() {
                "submitted" => submitted += 1,
                "makeup" => makeup += 1,
                "missing" => missing += 1,
                "excused" => excused += 1,
                _ => pending += 1,
            }
        }

        Ok(Some(StudentHomeworkHistory {
            student,
            total: items.len() as i64,
            submitted,
            makeup,
            missing,
            excused,
            pending,
            items,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_CLASS_ID;

    #[test]
    fn phase2_rewards_batch_revoke_rules_and_5state_homework_history() {
        let dir = std::env::temp_dir().join(format!("firefly-p2-{}", Uuid::new_v4()));
        let store = Storage::open(dir.join("p2.db")).unwrap();

        // 1. Default reward rules seeded + custom rule CRUD
        let rules = store.list_reward_rules(DEFAULT_CLASS_ID).unwrap();
        assert!(rules.len() >= 5);
        let custom_rule = store
            .upsert_reward_rule(DEFAULT_CLASS_ID, None, "高光微光表现", "highlight", "student", 2, true)
            .unwrap();
        assert_eq!(custom_rule.category, "highlight");

        // 2. Batch grant rewards to 2 students, check stats, revoke 1
        let granted = store
            .batch_grant_rewards(
                DEFAULT_CLASS_ID,
                "student",
                &["stu-01".into(), "stu-02".into()],
                &[],
                2,
                "red_flower",
                "单元测试表扬",
            )
            .unwrap();
        assert_eq!(granted.len(), 2);
        let stats_before = store.get_reward_stats(DEFAULT_CLASS_ID).unwrap();
        assert!(stats_before.weekly_total >= 4);

        let revoked = store.revoke_reward(&granted[0].id).unwrap();
        assert!(revoked);
        let stats_after = store.get_reward_stats(DEFAULT_CLASS_ID).unwrap();
        assert_eq!(stats_after.weekly_total, stats_before.weekly_total - 2);

        // 3. Create assignment with attachment & batch update 5 statuses
        let asg = store
            .create_assignment(
                DEFAULT_CLASS_ID,
                "sub-cn",
                "《繁星》背诵与小练笔",
                "背诵第3自然段并仿写一段星空描写",
                "2026-12-08",
                "明日 08:20",
                Some("assignments/star_guide.txt"),
            )
            .unwrap();
        assert_eq!(asg.pending_count, 44);

        store
            .batch_upsert_submissions(&asg.id, &["stu-01".into(), "stu-02".into()], "submitted", None)
            .unwrap();
        store
            .batch_upsert_submissions(&asg.id, &["stu-03".into()], "missing", Some("忘带作业本"))
            .unwrap();
        store
            .batch_upsert_submissions(&asg.id, &["stu-04".into()], "makeup", Some("课间已补交"))
            .unwrap();
        store
            .batch_upsert_submissions(&asg.id, &["stu-05".into()], "excused", Some("病假"))
            .unwrap();

        let subs = store.list_assignment_submissions(DEFAULT_CLASS_ID, &asg.id).unwrap();
        assert_eq!(subs.len(), 44);
        assert_eq!(subs.iter().find(|s| s.student_id == "stu-03").unwrap().status, "missing");
        assert_eq!(subs.iter().find(|s| s.student_id == "stu-04").unwrap().status, "makeup");
        assert_eq!(subs.iter().find(|s| s.student_id == "stu-05").unwrap().status, "excused");

        // 4. Single-student homework history query
        let hist = store
            .get_student_homework_history(DEFAULT_CLASS_ID, "stu-03")
            .unwrap()
            .unwrap();
        assert_eq!(hist.student.id, "stu-03");
        assert!(hist.missing >= 1);
        assert!(hist.items.iter().any(|i| i.assignment_id == asg.id && i.status == "missing"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
