pub mod seed;

use anyhow::{Context, Result};
use chrono::Utc;
use firefly_core::{
    Announcement, Assignment, AutomationRule, ClassInfo, Countdown, DisplayConfig, GroupInfo,
    OperationLog, PairedDevice, RewardRecord, ScheduleOverride, StudentInfo, Subject, TimeSlot,
    TimetableBundle, TimetableEntry,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub use seed::DEFAULT_CLASS_ID;

const MIGRATION_0001_SQL: &str = include_str!("../migrations/0001_initial_schema.sql");
const MIGRATION_0002_SQL: &str = include_str!("../migrations/0002_phase1_schedule_and_settings.sql");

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

    // --- Class Info ---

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

    pub fn update_class_info(
        &self,
        class_id: &str,
        name: &str,
        grade: &str,
        academic_year: &str,
        motto: &str,
    ) -> Result<ClassInfo> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE classes SET name = ?1, grade = ?2, academic_year = ?3, motto = ?4, updated_at = ?5 WHERE id = ?6",
            params![name, grade, academic_year, motto, now, class_id],
        )?;
        Ok(ClassInfo {
            id: class_id.to_string(),
            name: name.to_string(),
            grade: grade.to_string(),
            academic_year: academic_year.to_string(),
            motto: motto.to_string(),
        })
    }

    // --- Groups & Students (Single Source of Truth) ---

    pub fn list_groups(&self, class_id: &str) -> Result<Vec<GroupInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT g.id, g.class_id, g.name, g.color, g.sort_order,
                    COUNT(CASE WHEN s.active = 1 THEN 1 END)
             FROM groups g
             LEFT JOIN group_members gm ON g.id = gm.group_id
             LEFT JOIN students s ON gm.student_id = s.id
             WHERE g.class_id = ?1
             GROUP BY g.id
             ORDER BY g.sort_order ASC, g.name ASC",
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

    pub fn create_group(&self, class_id: &str, name: &str, color: &str) -> Result<GroupInfo> {
        let id = format!("grp-{}", Uuid::new_v4().simple());
        let conn = self.conn.lock().unwrap();
        let next_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM groups WHERE class_id = ?1",
                params![class_id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        conn.execute(
            "INSERT INTO groups (id, class_id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, class_id, name, color, next_order],
        )?;
        Ok(GroupInfo {
            id,
            class_id: class_id.to_string(),
            name: name.to_string(),
            color: color.to_string(),
            sort_order: next_order,
            member_count: 0,
        })
    }

    pub fn update_group(&self, id: &str, name: &str, color: &str, sort_order: Option<i32>) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = if let Some(order) = sort_order {
            conn.execute(
                "UPDATE groups SET name = ?1, color = ?2, sort_order = ?3 WHERE id = ?4",
                params![name, color, order, id],
            )?
        } else {
            conn.execute(
                "UPDATE groups SET name = ?1, color = ?2 WHERE id = ?3",
                params![name, color, id],
            )?
        };
        Ok(affected > 0)
    }

    pub fn delete_group(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM groups WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_students(&self, class_id: &str) -> Result<Vec<StudentInfo>> {
        self.list_students_filtered(class_id, true)
    }

    pub fn list_students_filtered(&self, class_id: &str, include_inactive: bool) -> Result<Vec<StudentInfo>> {
        let conn = self.conn.lock().unwrap();
        let sql = if include_inactive {
            "SELECT s.id, s.class_id, s.student_no, s.name, s.gender, g.id, g.name, s.active
             FROM students s
             LEFT JOIN group_members gm ON s.id = gm.student_id
             LEFT JOIN groups g ON gm.group_id = g.id
             WHERE s.class_id = ?1
             ORDER BY s.active DESC, s.student_no ASC"
        } else {
            "SELECT s.id, s.class_id, s.student_no, s.name, s.gender, g.id, g.name, s.active
             FROM students s
             LEFT JOIN group_members gm ON s.id = gm.student_id
             LEFT JOIN groups g ON gm.group_id = g.id
             WHERE s.class_id = ?1 AND s.active = 1
             ORDER BY s.student_no ASC"
        };
        let mut stmt = conn.prepare(sql)?;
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

    pub fn create_student(
        &self,
        class_id: &str,
        student_no: &str,
        name: &str,
        gender: &str,
        group_id: Option<&str>,
    ) -> Result<StudentInfo> {
        let id = format!("stu-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO students (id, class_id, student_no, name, gender, active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            params![id, class_id, student_no, name, gender, now],
        )?;
        let mut group_name = None;
        if let Some(gid) = group_id.filter(|g| !g.trim().is_empty()) {
            tx.execute(
                "INSERT INTO group_members (group_id, student_id, role, joined_at) VALUES (?1, ?2, 'member', ?3)",
                params![gid, id, now],
            )?;
            group_name = tx
                .query_row("SELECT name FROM groups WHERE id = ?1", params![gid], |r| r.get(0))
                .optional()?;
        }
        tx.commit()?;
        Ok(StudentInfo {
            id,
            class_id: class_id.to_string(),
            student_no: student_no.to_string(),
            name: name.to_string(),
            gender: gender.to_string(),
            group_id: group_id.filter(|g| !g.trim().is_empty()).map(str::to_string),
            group_name,
            active: true,
        })
    }

    /// Updates student in-place using stable `student_id` so historical rewards/homework/reading records remain intact.
    pub fn update_student(
        &self,
        student_id: &str,
        student_no: &str,
        name: &str,
        gender: &str,
        group_id: Option<&str>,
        active: bool,
    ) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let affected = tx.execute(
            "UPDATE students SET student_no = ?1, name = ?2, gender = ?3, active = ?4, updated_at = ?5 WHERE id = ?6",
            params![student_no, name, gender, if active { 1 } else { 0 }, now, student_id],
        )?;
        if affected == 0 {
            return Ok(false);
        }
        tx.execute("DELETE FROM group_members WHERE student_id = ?1", params![student_id])?;
        if let Some(gid) = group_id.filter(|g| !g.trim().is_empty()) {
            tx.execute(
                "INSERT INTO group_members (group_id, student_id, role, joined_at) VALUES (?1, ?2, 'member', ?3)",
                params![gid, student_id, now],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    /// Imports students from CSV (`学号,姓名,性别,小组`).
    /// Existing student_no is updated in-place to preserve stable student_id and history.
    pub fn import_students_csv(&self, class_id: &str, csv_text: &str) -> Result<(usize, usize)> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // Map existing groups by name
        let mut group_by_name: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = tx.prepare("SELECT id, name FROM groups WHERE class_id = ?1")?;
            let mut rows = stmt.query(params![class_id])?;
            while let Some(r) = rows.next()? {
                group_by_name.insert(r.get::<_, String>(1)?, r.get::<_, String>(0)?);
            }
        }

        // Map existing students by student_no
        let mut student_by_no: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = tx.prepare("SELECT id, student_no FROM students WHERE class_id = ?1")?;
            let mut rows = stmt.query(params![class_id])?;
            while let Some(r) = rows.next()? {
                student_by_no.insert(r.get::<_, String>(1)?, r.get::<_, String>(0)?);
            }
        }

        let mut created = 0usize;
        let mut updated = 0usize;

        for (idx, raw_line) in csv_text.lines().enumerate() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split(',').map(|s| s.trim().trim_matches('"')).collect();
            if cols.len() < 2 {
                continue;
            }
            // Skip header row
            if idx == 0 && (cols[0].contains("学号") || cols[0].eq_ignore_ascii_case("student_no")) {
                continue;
            }
            let student_no = cols[0];
            let name = cols[1];
            if student_no.is_empty() || name.is_empty() {
                continue;
            }
            let gender_raw = cols.get(2).copied().unwrap_or("U");
            let gender = match gender_raw {
                "男" | "M" | "m" => "M",
                "女" | "F" | "f" => "F",
                _ => "U",
            };
            let group_name = cols.get(3).copied().unwrap_or("");
            let group_id = if !group_name.is_empty() {
                if let Some(gid) = group_by_name.get(group_name) {
                    Some(gid.clone())
                } else {
                    let gid = format!("grp-{}", Uuid::new_v4().simple());
                    let next_ord = (group_by_name.len() as i32) + 1;
                    tx.execute(
                        "INSERT INTO groups (id, class_id, name, color, sort_order) VALUES (?1, ?2, ?3, '#d97706', ?4)",
                        params![gid, class_id, group_name, next_ord],
                    )?;
                    group_by_name.insert(group_name.to_string(), gid.clone());
                    Some(gid)
                }
            } else {
                None
            };

            let sid = if let Some(existing_id) = student_by_no.get(student_no) {
                tx.execute(
                    "UPDATE students SET name = ?1, gender = ?2, active = 1, updated_at = ?3 WHERE id = ?4",
                    params![name, gender, now, existing_id],
                )?;
                updated += 1;
                existing_id.clone()
            } else {
                let new_id = format!("stu-{}", Uuid::new_v4().simple());
                tx.execute(
                    "INSERT INTO students (id, class_id, student_no, name, gender, active, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
                    params![new_id, class_id, student_no, name, gender, now],
                )?;
                student_by_no.insert(student_no.to_string(), new_id.clone());
                created += 1;
                new_id
            };

            if let Some(gid) = group_id {
                tx.execute("DELETE FROM group_members WHERE student_id = ?1", params![sid])?;
                tx.execute(
                    "INSERT INTO group_members (group_id, student_id, role, joined_at) VALUES (?1, ?2, 'member', ?3)",
                    params![gid, sid, now],
                )?;
            }
        }

        tx.commit()?;
        Ok((created, updated))
    }

    pub fn export_students_csv(&self, class_id: &str) -> Result<String> {
        let students = self.list_students_filtered(class_id, true)?;
        let mut out = String::from("学号,姓名,性别,小组,状态\n");
        for s in students {
            let g = match s.gender.as_str() {
                "M" => "男",
                "F" => "女",
                _ => "未知",
            };
            let grp = s.group_name.unwrap_or_default();
            let st = if s.active { "在读" } else { "停用" };
            out.push_str(&format!("{},{},{},{},{}\n", s.student_no, s.name, g, grp, st));
        }
        Ok(out)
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

    // --- Announcements (Full Lifecycle) ---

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
        self.create_announcement_full(class_id, title, content, status, is_pinned, None, None)
    }

    pub fn create_announcement_full(
        &self,
        class_id: &str,
        title: &str,
        content: &str,
        status: &str,
        is_pinned: bool,
        starts_at: Option<&str>,
        expires_at: Option<&str>,
    ) -> Result<Announcement> {
        let id = format!("ann-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        let starts = starts_at.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let expires = expires_at.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO announcements (id, class_id, title, content, status, is_pinned, starts_at, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![id, class_id, title, content, status, if is_pinned { 1 } else { 0 }, starts, expires, now],
        )?;
        Ok(Announcement {
            id,
            class_id: class_id.to_string(),
            title: title.to_string(),
            content: content.to_string(),
            status: status.to_string(),
            is_pinned,
            starts_at: starts,
            expires_at: expires,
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

    pub fn update_announcement_full(
        &self,
        id: &str,
        title: Option<&str>,
        content: Option<&str>,
        status: Option<&str>,
        is_pinned: Option<bool>,
        starts_at: Option<Option<&str>>,
        expires_at: Option<Option<&str>>,
    ) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let current: Option<Announcement> = conn
            .query_row(
                "SELECT id, class_id, title, content, status, is_pinned, starts_at, expires_at, updated_at
                 FROM announcements WHERE id = ?1",
                params![id],
                |r| {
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
                },
            )
            .optional()?;
        let Some(cur) = current else {
            return Ok(false);
        };
        let new_title = title.unwrap_or(&cur.title);
        let new_content = content.unwrap_or(&cur.content);
        let new_status = status.unwrap_or(&cur.status);
        let new_pinned = is_pinned.unwrap_or(cur.is_pinned);
        let new_starts = match starts_at {
            Some(opt) => opt.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
            None => cur.starts_at,
        };
        let new_expires = match expires_at {
            Some(opt) => opt.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
            None => cur.expires_at,
        };

        let affected = conn.execute(
            "UPDATE announcements SET title = ?1, content = ?2, status = ?3, is_pinned = ?4, starts_at = ?5, expires_at = ?6, updated_at = ?7
             WHERE id = ?8",
            params![
                new_title,
                new_content,
                new_status,
                if new_pinned { 1 } else { 0 },
                new_starts,
                new_expires,
                now,
                id
            ],
        )?;
        Ok(affected > 0)
    }

    pub fn delete_announcement(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM announcements WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    // --- Subjects, Time Slots, Timetable & Overrides ---

    pub fn list_subjects(&self, class_id: &str) -> Result<Vec<Subject>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, short_name, color, prep_note FROM subjects WHERE class_id = ?1 ORDER BY name ASC",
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

    pub fn upsert_subject(
        &self,
        class_id: &str,
        id: Option<&str>,
        name: &str,
        short_name: &str,
        color: &str,
        prep_note: &str,
    ) -> Result<Subject> {
        let conn = self.conn.lock().unwrap();
        let sid = id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("sub-{}", Uuid::new_v4().simple()));
        conn.execute(
            "INSERT INTO subjects (id, class_id, name, short_name, color, prep_note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, short_name = excluded.short_name, color = excluded.color, prep_note = excluded.prep_note",
            params![sid, class_id, name, short_name, color, prep_note],
        )?;
        Ok(Subject {
            id: sid,
            class_id: class_id.to_string(),
            name: name.to_string(),
            short_name: short_name.to_string(),
            color: color.to_string(),
            prep_note: prep_note.to_string(),
        })
    }

    pub fn delete_subject(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM subjects WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_time_slots(&self, class_id: &str) -> Result<Vec<TimeSlot>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, name, slot_type, start_time, end_time, sort_order
             FROM time_slots WHERE class_id = ?1 ORDER BY sort_order ASC, start_time ASC",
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

    pub fn upsert_time_slot(
        &self,
        class_id: &str,
        id: Option<&str>,
        name: &str,
        slot_type: &str,
        start_time: &str,
        end_time: &str,
        sort_order: i32,
    ) -> Result<TimeSlot> {
        let conn = self.conn.lock().unwrap();
        let slot_id = id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("slot-{}", Uuid::new_v4().simple()));
        conn.execute(
            "INSERT INTO time_slots (id, class_id, name, slot_type, start_time, end_time, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, slot_type = excluded.slot_type, start_time = excluded.start_time, end_time = excluded.end_time, sort_order = excluded.sort_order",
            params![slot_id, class_id, name, slot_type, start_time, end_time, sort_order],
        )?;
        Ok(TimeSlot {
            id: slot_id,
            class_id: class_id.to_string(),
            name: name.to_string(),
            slot_type: slot_type.to_string(),
            start_time: start_time.to_string(),
            end_time: end_time.to_string(),
            sort_order,
        })
    }

    pub fn delete_time_slot(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM time_slots WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_timetable_entries(&self, class_id: &str) -> Result<Vec<TimetableEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, weekday, week_parity, time_slot_id, subject_id, room
             FROM timetable_entries WHERE class_id = ?1 ORDER BY weekday ASC",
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

    pub fn upsert_timetable_cell(
        &self,
        class_id: &str,
        weekday: i32,
        week_parity: &str,
        time_slot_id: &str,
        subject_id: Option<&str>,
        room: &str,
    ) -> Result<()> {
        let parity = match week_parity {
            "odd" | "even" => week_parity,
            _ => "all",
        };
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM timetable_entries WHERE class_id = ?1 AND weekday = ?2 AND week_parity = ?3 AND time_slot_id = ?4",
            params![class_id, weekday, parity, time_slot_id],
        )?;
        if let Some(sub_id) = subject_id.filter(|s| !s.trim().is_empty()) {
            let entry_id = format!("tt-w{}-{}-{}", weekday, parity, time_slot_id);
            tx.execute(
                "INSERT INTO timetable_entries (id, class_id, weekday, week_parity, time_slot_id, subject_id, room)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![entry_id, class_id, weekday, parity, time_slot_id, sub_id, room],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_schedule_overrides(&self, class_id: &str) -> Result<Vec<ScheduleOverride>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, class_id, override_date, COALESCE(time_slot_id, '__all__'), override_type, subject_id, note
             FROM schedule_overrides WHERE class_id = ?1 ORDER BY override_date DESC",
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

    pub fn create_schedule_override(
        &self,
        class_id: &str,
        override_date: &str,
        time_slot_id: &str,
        override_type: &str,
        subject_id: Option<&str>,
        note: &str,
    ) -> Result<ScheduleOverride> {
        let id = format!("ov-{}", Uuid::new_v4().simple());
        let db_slot: Option<&str> = if time_slot_id == "__all__" || override_type == "holiday" {
            None
        } else {
            Some(time_slot_id)
        };
        let clean_sub = subject_id.filter(|s| !s.trim().is_empty());
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO schedule_overrides (id, class_id, override_date, time_slot_id, override_type, subject_id, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, class_id, override_date, db_slot, override_type, clean_sub, note],
        )?;
        Ok(ScheduleOverride {
            id,
            class_id: class_id.to_string(),
            override_date: override_date.to_string(),
            time_slot_id: db_slot.unwrap_or("__all__").to_string(),
            override_type: override_type.to_string(),
            subject_id: clean_sub.map(str::to_string),
            note: note.to_string(),
        })
    }

    pub fn delete_schedule_override(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM schedule_overrides WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn get_timetable_bundle(&self, class_id: &str) -> Result<TimetableBundle> {
        Ok(TimetableBundle {
            term_start_date: self.get_term_start_date(),
            subjects: self.list_subjects(class_id)?,
            time_slots: self.list_time_slots(class_id)?,
            entries: self.list_timetable_entries(class_id)?,
            overrides: self.list_schedule_overrides(class_id)?,
        })
    }

    pub fn import_timetable_bundle(&self, class_id: &str, bundle: &TimetableBundle) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        for s in &bundle.subjects {
            tx.execute(
                "INSERT INTO subjects (id, class_id, name, short_name, color, prep_note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, short_name = excluded.short_name, color = excluded.color, prep_note = excluded.prep_note",
                params![s.id, class_id, s.name, s.short_name, s.color, s.prep_note],
            )?;
        }
        for slot in &bundle.time_slots {
            tx.execute(
                "INSERT INTO time_slots (id, class_id, name, slot_type, start_time, end_time, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, slot_type = excluded.slot_type, start_time = excluded.start_time, end_time = excluded.end_time, sort_order = excluded.sort_order",
                params![slot.id, class_id, slot.name, slot.slot_type, slot.start_time, slot.end_time, slot.sort_order],
            )?;
        }

        tx.execute("DELETE FROM timetable_entries WHERE class_id = ?1", params![class_id])?;
        for e in &bundle.entries {
            tx.execute(
                "INSERT INTO timetable_entries (id, class_id, weekday, week_parity, time_slot_id, subject_id, room)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![e.id, class_id, e.weekday, e.week_parity, e.time_slot_id, e.subject_id, e.room],
            )?;
        }

        tx.execute("DELETE FROM schedule_overrides WHERE class_id = ?1", params![class_id])?;
        for ov in &bundle.overrides {
            let db_slot = if ov.time_slot_id == "__all__" || ov.override_type == "holiday" {
                None
            } else {
                Some(ov.time_slot_id.as_str())
            };
            tx.execute(
                "INSERT INTO schedule_overrides (id, class_id, override_date, time_slot_id, override_type, subject_id, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![ov.id, class_id, ov.override_date, db_slot, ov.override_type, ov.subject_id, ov.note],
            )?;
        }

        tx.commit()?;
        if !bundle.term_start_date.trim().is_empty() {
            self.set_term_start_date(&bundle.term_start_date)?;
        }
        Ok(())
    }

    pub fn export_timetable_csv(&self, class_id: &str) -> Result<String> {
        let subjects: HashMap<String, String> = self
            .list_subjects(class_id)?
            .into_iter()
            .map(|s| (s.id, s.name))
            .collect();
        let slots: HashMap<String, String> = self
            .list_time_slots(class_id)?
            .into_iter()
            .map(|s| (s.id, s.name))
            .collect();
        let entries = self.list_timetable_entries(class_id)?;

        let mut out = String::from("星期,单双周,节次,学科,教室\n");
        for e in entries {
            let slot_name = slots.get(&e.time_slot_id).cloned().unwrap_or(e.time_slot_id);
            let sub_name = subjects.get(&e.subject_id).cloned().unwrap_or(e.subject_id);
            let parity_cn = match e.week_parity.as_str() {
                "odd" => "单周",
                "even" => "双周",
                _ => "全周",
            };
            out.push_str(&format!("{},{},{},{},{}\n", e.weekday, parity_cn, slot_name, sub_name, e.room));
        }
        Ok(out)
    }

    pub fn import_timetable_csv(&self, class_id: &str, csv_text: &str) -> Result<usize> {
        let subject_by_name: HashMap<String, String> = self
            .list_subjects(class_id)?
            .into_iter()
            .map(|s| (s.name, s.id))
            .collect();
        let slot_by_name: HashMap<String, String> = self
            .list_time_slots(class_id)?
            .into_iter()
            .map(|s| (s.name, s.id))
            .collect();

        let mut count = 0usize;
        for (idx, raw_line) in csv_text.lines().enumerate() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split(',').map(|s| s.trim().trim_matches('"')).collect();
            if cols.len() < 4 {
                continue;
            }
            if idx == 0 && (cols[0].contains("星期") || cols[0].eq_ignore_ascii_case("weekday")) {
                continue;
            }
            let weekday: i32 = match cols[0] {
                "1" | "一" | "星期一" | "周一" => 1,
                "2" | "二" | "星期二" | "周二" => 2,
                "3" | "三" | "星期三" | "周三" => 3,
                "4" | "四" | "星期四" | "周四" => 4,
                "5" | "五" | "星期五" | "周五" => 5,
                "6" | "六" | "星期六" | "周六" => 6,
                "7" | "日" | "星期日" | "周日" => 7,
                _ => continue,
            };
            let parity = match cols[1] {
                "odd" | "单" | "单周" => "odd",
                "even" | "双" | "双周" => "even",
                _ => "all",
            };
            let Some(slot_id) = slot_by_name.get(cols[2]) else {
                continue;
            };
            let Some(sub_id) = subject_by_name.get(cols[3]) else {
                continue;
            };
            let room = cols.get(4).copied().unwrap_or("四(1)教室");
            self.upsert_timetable_cell(class_id, weekday, parity, slot_id, Some(sub_id), room)?;
            count += 1;
        }
        Ok(count)
    }

    // --- Countdowns (with Auto-Archive) ---

    pub fn auto_archive_expired_countdowns(&self, class_id: &str, today_ymd: &str) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute(
            "UPDATE countdowns SET archived = 1, is_featured = 0
             WHERE class_id = ?1 AND archived = 0 AND target_date < ?2",
            params![class_id, today_ymd],
        )?;
        Ok(affected)
    }

    pub fn list_countdowns(&self, class_id: &str) -> Result<Vec<Countdown>> {
        self.list_countdowns_all(class_id, false)
    }

    pub fn list_countdowns_all(&self, class_id: &str, include_archived: bool) -> Result<Vec<Countdown>> {
        let conn = self.conn.lock().unwrap();
        let sql = if include_archived {
            "SELECT id, class_id, title, target_date, color, priority, is_featured, archived
             FROM countdowns WHERE class_id = ?1
             ORDER BY archived ASC, is_featured DESC, priority DESC, target_date ASC"
        } else {
            "SELECT id, class_id, title, target_date, color, priority, is_featured, archived
             FROM countdowns WHERE class_id = ?1 AND archived = 0
             ORDER BY is_featured DESC, priority DESC, target_date ASC"
        };
        let mut stmt = conn.prepare(sql)?;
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

    pub fn create_countdown(
        &self,
        class_id: &str,
        title: &str,
        target_date: &str,
        color: &str,
        priority: i32,
        is_featured: bool,
    ) -> Result<Countdown> {
        let id = format!("cd-{}", Uuid::new_v4().simple());
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        if is_featured {
            tx.execute(
                "UPDATE countdowns SET is_featured = 0 WHERE class_id = ?1",
                params![class_id],
            )?;
        }
        tx.execute(
            "INSERT INTO countdowns (id, class_id, title, target_date, color, priority, is_featured, archived)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
            params![id, class_id, title, target_date, color, priority, if is_featured { 1 } else { 0 }],
        )?;
        tx.commit()?;
        Ok(Countdown {
            id,
            class_id: class_id.to_string(),
            title: title.to_string(),
            target_date: target_date.to_string(),
            color: color.to_string(),
            priority,
            is_featured,
            archived: false,
        })
    }

    pub fn update_countdown(
        &self,
        class_id: &str,
        id: &str,
        title: &str,
        target_date: &str,
        color: &str,
        priority: i32,
        is_featured: bool,
        archived: bool,
    ) -> Result<bool> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        if is_featured && !archived {
            tx.execute(
                "UPDATE countdowns SET is_featured = 0 WHERE class_id = ?1",
                params![class_id],
            )?;
        }
        let affected = tx.execute(
            "UPDATE countdowns SET title = ?1, target_date = ?2, color = ?3, priority = ?4, is_featured = ?5, archived = ?6
             WHERE id = ?7",
            params![
                title,
                target_date,
                color,
                priority,
                if is_featured && !archived { 1 } else { 0 },
                if archived { 1 } else { 0 },
                id
            ],
        )?;
        tx.commit()?;
        Ok(affected > 0)
    }

    pub fn delete_countdown(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let affected = conn.execute("DELETE FROM countdowns WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    // --- Assignments & Rewards ---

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

    // --- Automation, Settings & Security ---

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

    pub fn get_display_config(&self) -> DisplayConfig {
        self.get_setting("display_config")
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value::<DisplayConfig>(v).ok())
            .unwrap_or_else(|| {
                let mut cfg = DisplayConfig::default();
                if let Some(f) = self
                    .get_setting("font_scale")
                    .ok()
                    .flatten()
                    .and_then(|v| v.as_f64())
                {
                    cfg.font_scale = f as f32;
                }
                cfg
            })
    }

    pub fn set_display_config(&self, cfg: &DisplayConfig) -> Result<()> {
        self.set_setting("display_config", &serde_json::to_value(cfg)?)?;
        self.set_setting("font_scale", &serde_json::json!(cfg.font_scale))?;
        self.set_setting("target_display", &serde_json::json!(cfg.target_display))?;
        Ok(())
    }

    pub fn get_term_start_date(&self) -> String {
        self.get_setting("term_start_date")
            .ok()
            .flatten()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "2026-09-01".to_string())
    }

    pub fn set_term_start_date(&self, ymd: &str) -> Result<()> {
        self.set_setting("term_start_date", &serde_json::json!(ymd.trim()))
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

    let migrations: [(i64, &str, &str); 2] = [
        (1, "0001_initial_schema", MIGRATION_0001_SQL),
        (2, "0002_phase1_schedule_and_settings", MIGRATION_0002_SQL),
    ];

    let current_version: i64 = conn
        .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_migrations", [], |r| r.get(0))?;

    let latest_version = migrations.last().map(|m| m.0).unwrap_or(0);
    if current_version < latest_version {
        // Automatic pre-migration backup if upgrading an existing populated database
        if current_version > 0 && db_path.exists() {
            let ts = Utc::now().format("%Y%m%d%H%M%S");
            let backup_path = db_path.with_extension(format!("db.bak.{ts}"));
            let _ = fs::copy(db_path, &backup_path);
            tracing::info!("Pre-migration DB backup saved to {}", backup_path.display());
        }
        for (ver, name, sql) in migrations {
            if ver > current_version {
                conn.execute_batch(sql)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![ver, name, Utc::now().to_rfc3339()],
                )?;
            }
        }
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

    #[test]
    fn student_rename_regroup_preserves_history_and_countdown_auto_archives() {
        let dir = std::env::temp_dir().join(format!("firefly-p1-{}", Uuid::new_v4()));
        let store = Storage::open(dir.join("p1.db")).unwrap();

        // Grant reward to stu-01, then rename & move stu-01 to grp-3 -> history stays linked to stu-01!
        store
            .grant_reward(DEFAULT_CLASS_ID, "student", Some("stu-01"), None, 2, "语文朗读优秀")
            .unwrap();
        let ok = store
            .update_student("stu-01", "99", "林子轩（改名测试）", "M", Some("grp-3"), true)
            .unwrap();
        assert!(ok);
        let rewards = store.list_recent_rewards(DEFAULT_CLASS_ID, 20).unwrap();
        let linked = rewards
            .iter()
            .find(|r| r.student_id.as_deref() == Some("stu-01"))
            .unwrap();
        assert_eq!(linked.target_name, "林子轩（改名测试）");

        // Countdown in the past gets auto-archived
        let past_cd = store
            .create_countdown(DEFAULT_CLASS_ID, "已结束活动", "2026-01-01", "#d97706", 1, false)
            .unwrap();
        let archived_count = store
            .auto_archive_expired_countdowns(DEFAULT_CLASS_ID, "2026-12-07")
            .unwrap();
        assert_eq!(archived_count, 1);
        let active_cds = store.list_countdowns(DEFAULT_CLASS_ID).unwrap();
        assert!(!active_cds.iter().any(|c| c.id == past_cd.id));

        // Full-day holiday override succeeds without FK failure
        let hol = store
            .create_schedule_override(DEFAULT_CLASS_ID, "2026-12-10", "__all__", "holiday", None, "运动会")
            .unwrap();
        assert_eq!(hol.time_slot_id, "__all__");

        // Timetable CSV export & re-import
        let csv = store.export_timetable_csv(DEFAULT_CLASS_ID).unwrap();
        assert!(csv.contains("星期,单双周,节次,学科,教室"));
        let imported = store.import_timetable_csv(DEFAULT_CLASS_ID, &csv).unwrap();
        assert!(imported >= 35);

        let _ = fs::remove_dir_all(&dir);
    }
}
