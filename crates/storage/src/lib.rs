pub mod seed;

use anyhow::{Context, Result};
use chrono::Utc;
use firefly_core::{
    Announcement, Assignment, AutomationRule, ClassInfo, Countdown, GroupInfo, OperationLog,
    PairedDevice, RewardRecord, ScheduleOverride, StudentInfo, Subject, TimeSlot, TimetableEntry,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub use seed::DEFAULT_CLASS_ID;

const MIGRATION_0001_SQL: &str = include_str!("../migrations/0001_initial_schema.sql");

#[derive(Clone)]
pub struct Storage {
    conn: Arc<Mutex<Connection>>,
    db_path: PathBuf,
}

impl Storage {
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create database directory: {}", parent.display())
            })?;
        }

        let mut conn = Connection::open(&db_path)
            .with_context(|| format!("failed to open SQLite database: {}", db_path.display()))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )?;

        run_migrations_with_backup(&mut conn, &db_path)?;
        seed::seed_if_empty(&mut conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path,
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// Creates a consistent SQLite snapshot using VACUUM INTO
    pub fn create_backup_snapshot(&self, dest: impl AsRef<Path>) -> Result<PathBuf> {
        let dest = dest.as_ref().to_path_buf();
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        if dest.exists() {
            fs::remove_file(&dest)?;
        }
        let conn = self.conn.lock().unwrap();
        let escaped = dest.to_string_lossy().replace('\'', "''");
        conn.execute(&format!("VACUUM INTO '{escaped}'"), [])?;
        Ok(dest)
    }

    pub fn get_class_info(&self, class_id: &str) -> Result<ClassInfo> {
        let conn = self.conn.lock().unwrap();
        let info = conn.query_row(
            "SELECT id, name, grade, academic_year, motto FROM classes WHERE id = ?1",
            params![class_id],
            |r| {
                Ok(ClassInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    grade: r.get(2)?,
                    academic_year: r.get(3)?,
                    motto: r.get(4)?,
                })
            },
        )?;
        Ok(info)
    }

    pub fn list_groups(&self, class_id: &str) -> Result<Vec<GroupInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT g.id, g.class_id, g.name, g.color, g.sort_order, COUNT(gm.student_id)
             FROM groups g
             LEFT JOIN group_members gm ON g.id = gm.group_id
             WHERE g.class_id = ?1
             GROUP BY g.id
             ORDER BY g.sort_order ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(GroupInfo {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    name: r.get(2)?,
                    color: r.get(3)?,
                    sort_order: r.get(4)?,
                    member_count: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_students(&self, class_id: &str) -> Result<Vec<StudentInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT s.id, s.class_id, s.student_no, s.name, s.gender, g.id, g.name, s.active
             FROM students s
             LEFT JOIN group_members gm ON s.id = gm.student_id
             LEFT JOIN groups g ON gm.group_id = g.id
             WHERE s.class_id = ?1
             ORDER BY s.student_no ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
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
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn student_count(&self, class_id: &str) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM students WHERE class_id = ?1 AND active = 1",
            params![class_id],
            |r| r.get(0),
        )?;
        Ok(count)
    }

    pub fn list_announcements(&self, class_id: &str, only_published: bool) -> Result<Vec<Announcement>> {
        let conn = self.conn.lock().unwrap();
        let sql = if only_published {
            "SELECT id, class_id, title, content, status, is_pinned, starts_at, expires_at, updated_at
             FROM announcements WHERE class_id = ?1 AND status = 'published'
             ORDER BY is_pinned DESC, updated_at DESC"
        } else {
            "SELECT id, class_id, title, content, status, is_pinned, starts_at, expires_at, updated_at
             FROM announcements WHERE class_id = ?1
             ORDER BY is_pinned DESC, updated_at DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(Announcement {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    title: r.get(2)?,
                    content: r.get(3)?,
                    status: r.get(4)?,
                    is_pinned: r.get::<_, i64>(5)? != 0,
                    starts_at: r.get(6)?,
                    expires_at: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_announcement(
        &self,
        class_id: &str,
        title: &str,
        content: &str,
        status: &str,
        is_pinned: bool,
    ) -> Result<Announcement> {
        let id = format!("ann-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO announcements (id, class_id, title, content, status, is_pinned, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![id, class_id, title, content, status, if is_pinned { 1 } else { 0 }, now],
        )?;
        Ok(Announcement {
            id,
            class_id: class_id.to_string(),
            title: title.to_string(),
            content: content.to_string(),
            status: status.to_string(),
            is_pinned,
            starts_at: None,
            expires_at: None,
            updated_at: now,
        })
    }

    pub fn update_announcement_status(
        &self,
        id: &str,
        status: &str,
        is_pinned: Option<bool>,
    ) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let affected = if let Some(pinned) = is_pinned {
            conn.execute(
                "UPDATE announcements SET status = ?1, is_pinned = ?2, updated_at = ?3 WHERE id = ?4",
                params![status, if pinned { 1 } else { 0 }, now, id],
            )?
        } else {
            conn.execute(
                "UPDATE announcements SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status, now, id],
            )?
        };
        Ok(affected > 0)
    }

    pub fn list_subjects(&self, class_id: &str) -> Result<Vec<Subject>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, short_name, color, prep_note FROM subjects WHERE class_id = ?1",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(Subject {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    name: r.get(2)?,
                    short_name: r.get(3)?,
                    color: r.get(4)?,
                    prep_note: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_time_slots(&self, class_id: &str) -> Result<Vec<TimeSlot>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, slot_type, start_time, end_time, sort_order
             FROM time_slots WHERE class_id = ?1 ORDER BY sort_order ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(TimeSlot {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    name: r.get(2)?,
                    slot_type: r.get(3)?,
                    start_time: r.get(4)?,
                    end_time: r.get(5)?,
                    sort_order: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_timetable_entries(&self, class_id: &str) -> Result<Vec<TimetableEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, weekday, week_parity, time_slot_id, subject_id, room
             FROM timetable_entries WHERE class_id = ?1",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(TimetableEntry {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    weekday: r.get(2)?,
                    week_parity: r.get(3)?,
                    time_slot_id: r.get(4)?,
                    subject_id: r.get(5)?,
                    room: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_schedule_overrides(&self, class_id: &str) -> Result<Vec<ScheduleOverride>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, override_date, time_slot_id, override_type, subject_id, note
             FROM schedule_overrides WHERE class_id = ?1",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(ScheduleOverride {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    override_date: r.get(2)?,
                    time_slot_id: r.get(3)?,
                    override_type: r.get(4)?,
                    subject_id: r.get(5)?,
                    note: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_countdowns(&self, class_id: &str) -> Result<Vec<Countdown>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, title, target_date, color, priority, is_featured, archived
             FROM countdowns WHERE class_id = ?1 AND archived = 0
             ORDER BY is_featured DESC, priority DESC, target_date ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(Countdown {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    title: r.get(2)?,
                    target_date: r.get(3)?,
                    color: r.get(4)?,
                    priority: r.get(5)?,
                    is_featured: r.get::<_, i64>(6)? != 0,
                    archived: r.get::<_, i64>(7)? != 0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_assignments(&self, class_id: &str) -> Result<Vec<Assignment>> {
        let conn = self.conn.lock().unwrap();
        let total_students: i64 = conn.query_row(
            "SELECT COUNT(*) FROM students WHERE class_id = ?1 AND active = 1",
            params![class_id],
            |r| r.get(0),
        )?;
        let mut stmt = conn.prepare(
            "SELECT a.id, a.class_id, a.subject_id, s.name, a.title, a.description, a.assign_date, a.due_at,
                    (SELECT COUNT(*) FROM assignment_submissions sub WHERE sub.assignment_id = a.id AND sub.status IN ('submitted', 'makeup'))
             FROM assignments a
             JOIN subjects s ON a.subject_id = s.id
             WHERE a.class_id = ?1
             ORDER BY a.created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                Ok(Assignment {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    subject_id: r.get(2)?,
                    subject_name: r.get(3)?,
                    title: r.get(4)?,
                    description: r.get(5)?,
                    assign_date: r.get(6)?,
                    due_at: r.get(7)?,
                    submitted_count: r.get(8)?,
                    total_students,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_recent_rewards(&self, class_id: &str, limit: i64) -> Result<Vec<RewardRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT r.id, r.class_id, r.target_type, r.student_id, r.group_id,
                    COALESCE(s.name, g.name, '班级表扬') AS target_name,
                    r.points, r.reason, r.created_at, r.revoked_at
             FROM rewards r
             LEFT JOIN students s ON r.student_id = s.id
             LEFT JOIN groups g ON r.group_id = g.id
             WHERE r.class_id = ?1 AND r.revoked_at IS NULL
             ORDER BY r.created_at DESC
             LIMIT ?2",
        )?;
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
                    reason: r.get(7)?,
                    created_at: r.get(8)?,
                    revoked_at: r.get(9)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn weekly_flower_total(&self, class_id: &str) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let total: i64 = conn.query_row(
            "SELECT COALESCE(SUM(points), 0) FROM rewards WHERE class_id = ?1 AND revoked_at IS NULL",
            params![class_id],
            |r| r.get(0),
        )?;
        Ok(total)
    }

    pub fn grant_reward(
        &self,
        class_id: &str,
        target_type: &str,
        student_id: Option<&str>,
        group_id: Option<&str>,
        points: i32,
        reason: &str,
    ) -> Result<RewardRecord> {
        let id = format!("rew-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO rewards (id, class_id, target_type, student_id, group_id, points, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, class_id, target_type, student_id, group_id, points, reason, now],
        )?;
        let target_name: String = if let Some(sid) = student_id {
            conn.query_row("SELECT name FROM students WHERE id = ?1", params![sid], |r| r.get(0))
                .optional()?
                .unwrap_or_else(|| "同学".to_string())
        } else if let Some(gid) = group_id {
            conn.query_row("SELECT name FROM groups WHERE id = ?1", params![gid], |r| r.get(0))
                .optional()?
                .unwrap_or_else(|| "小组".to_string())
        } else {
            "全班".to_string()
        };
        Ok(RewardRecord {
            id,
            class_id: class_id.to_string(),
            target_type: target_type.to_string(),
            student_id: student_id.map(str::to_string),
            group_id: group_id.map(str::to_string),
            target_name,
            points,
            reason: reason.to_string(),
            created_at: now,
            revoked_at: None,
        })
    }

    pub fn list_automation_rules(&self, class_id: &str) -> Result<Vec<AutomationRule>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, trigger_type, trigger_config_json, action_type, action_config_json,
                    duration_sec, priority, respect_fullscreen, enabled
             FROM automation_rules WHERE class_id = ?1 ORDER BY priority DESC",
        )?;
        let rows = stmt
            .query_map(params![class_id], |r| {
                let trig_str: String = r.get(4)?;
                let act_str: String = r.get(6)?;
                Ok(AutomationRule {
                    id: r.get(0)?,
                    class_id: r.get(1)?,
                    name: r.get(2)?,
                    trigger_type: r.get(3)?,
                    trigger_config: serde_json::from_str(&trig_str).unwrap_or_default(),
                    action_type: r.get(5)?,
                    action_config: serde_json::from_str(&act_str).unwrap_or_default(),
                    duration_sec: r.get::<_, i64>(7)? as u32,
                    priority: r.get(8)?,
                    respect_fullscreen: r.get::<_, i64>(9)? != 0,
                    enabled: r.get::<_, i64>(10)? != 0,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn toggle_automation_rule(&self, id: &str, enabled: bool) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute(
            "UPDATE automation_rules SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        )?;
        Ok(affected > 0)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row("SELECT value_json FROM app_settings WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?;
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let raw = serde_json::to_string(value)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![key, raw, now],
        )?;
        Ok(())
    }

    pub fn register_paired_device(
        &self,
        device_name: &str,
        device_type: &str,
        token_hash: &str,
    ) -> Result<PairedDevice> {
        let id = format!("dev-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO paired_devices (id, device_name, device_type, token_hash, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, device_name, device_type, token_hash, now],
        )?;
        Ok(PairedDevice {
            id,
            device_name: device_name.to_string(),
            device_type: device_type.to_string(),
            created_at: now.clone(),
            last_seen_at: Some(now),
            revoked_at: None,
        })
    }

    pub fn verify_device_token(&self, token_hash: &str) -> Result<Option<PairedDevice>> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let dev = conn
            .query_row(
                "SELECT id, device_name, device_type, created_at, last_seen_at, revoked_at
                 FROM paired_devices WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![token_hash],
                |r| {
                    Ok(PairedDevice {
                        id: r.get(0)?,
                        device_name: r.get(1)?,
                        device_type: r.get(2)?,
                        created_at: r.get(3)?,
                        last_seen_at: r.get(4)?,
                        revoked_at: r.get(5)?,
                    })
                },
            )
            .optional()?;
        if let Some(ref d) = dev {
            let _ = conn.execute(
                "UPDATE paired_devices SET last_seen_at = ?1 WHERE id = ?2",
                params![now, d.id],
            );
        }
        Ok(dev)
    }

    pub fn list_paired_devices(&self) -> Result<Vec<PairedDevice>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, device_name, device_type, created_at, last_seen_at, revoked_at
             FROM paired_devices ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PairedDevice {
                    id: r.get(0)?,
                    device_name: r.get(1)?,
                    device_type: r.get(2)?,
                    created_at: r.get(3)?,
                    last_seen_at: r.get(4)?,
                    revoked_at: r.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn revoke_device(&self, id: &str) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute(
            "UPDATE paired_devices SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
            params![now, id],
        )?;
        Ok(affected > 0)
    }

    pub fn record_operation_log(
        &self,
        command_id: Option<&str>,
        actor: &str,
        action: &str,
        payload_json: &str,
        result_status: &str,
        result_message: &str,
    ) -> Result<()> {
        let id = format!("log-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO operation_logs (id, command_id, actor, action, payload_json, result_status, result_message, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, command_id, actor, action, payload_json, result_status, result_message, now],
        )?;
        Ok(())
    }

    pub fn list_operation_logs(&self, limit: i64) -> Result<Vec<OperationLog>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, command_id, actor, action, result_status, result_message, created_at
             FROM operation_logs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit], |r| {
                Ok(OperationLog {
                    id: r.get(0)?,
                    command_id: r.get(1)?,
                    actor: r.get(2)?,
                    action: r.get(3)?,
                    result_status: r.get(4)?,
                    result_message: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

fn run_migrations_with_backup(conn: &mut Connection, db_path: &Path) -> Result<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        )",
        [],
    )?;

    let current_version: i64 = conn
        .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_migrations", [], |r| r.get(0))?;

    let target_version = 1_i64;
    if current_version < target_version {
        // Automatic pre-migration backup if upgrading an existing non-empty database
        if current_version > 0 && db_path.exists() {
            let ts = Utc::now().format("%Y%m%d%H%M%S");
            let backup_path = db_path.with_extension(format!("db.bak.{ts}"));
            let _ = fs::copy(db_path, &backup_path);
            tracing::info!("Pre-migration DB backup saved to {}", backup_path.display());
        }
        conn.execute_batch(MIGRATION_0001_SQL)?;
        conn.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '0001_initial_schema', ?1)",
            params![Utc::now().to_rfc3339()],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_44_students_and_persists_across_restart() {
        let dir = std::env::temp_dir().join(format!("firefly-test-{}", Uuid::new_v4()));
        let db_file = dir.join("firefly_class.db");

        {
            let store = Storage::open(&db_file).unwrap();
            let students = store.list_students(DEFAULT_CLASS_ID).unwrap();
            assert_eq!(students.len(), 44);

            let ann = store
                .create_announcement(DEFAULT_CLASS_ID, "重启持久化测试", "验证 SQLite 数据写入后重启不丢失", "published", true)
                .unwrap();
            assert_eq!(ann.title, "重启持久化测试");

            let backup = store.create_backup_snapshot(dir.join("snapshot.db")).unwrap();
            assert!(backup.exists());
        }

        // Reopen database to verify true persistence after restart
        {
            let store = Storage::open(&db_file).unwrap();
            let students = store.list_students(DEFAULT_CLASS_ID).unwrap();
            assert_eq!(students.len(), 44);
            let anns = store.list_announcements(DEFAULT_CLASS_ID, false).unwrap();
            assert!(anns.iter().any(|a| a.title == "重启持久化测试"));
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
