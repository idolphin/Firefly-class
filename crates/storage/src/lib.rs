mod seed;

use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use firefly_core::{
    BoardCard, BoardConfig, CardColor, CardKind, CreateCardInput, PairedDeviceInfo,
    TimetablePeriod, UpdateCardInput, UpdateConfigInput,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const SCHEMA_SQL: &str = include_str!("../migrations/0001_board_schema.sql");

#[derive(Clone)]
pub struct Storage {
    conn: Arc<Mutex<Connection>>,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create db dir: {}", parent.display()))?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("failed to open sqlite db: {}", db_path.display()))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::init_conn(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA_SQL)?;
        seed::seed_if_empty(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn list_cards(&self) -> Result<Vec<BoardCard>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, kind, title, content, color, column_index, sort_order, updated_at
             FROM cards
             ORDER BY column_index ASC, sort_order ASC, updated_at ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let kind_str: String = r.get(1)?;
                let color_str: String = r.get(4)?;
                Ok(BoardCard {
                    id: r.get(0)?,
                    kind: CardKind::from_db(&kind_str),
                    title: r.get(2)?,
                    content: r.get(3)?,
                    color: CardColor::from_db(&color_str),
                    column_index: (r.get::<_, i64>(5)?.clamp(0, 2)) as u8,
                    sort_order: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_card(&self, input: CreateCardInput) -> Result<BoardCard> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err(anyhow!("卡片标题不能为空"));
        }
        let col = input.column_index.min(2);
        let conn = self.conn.lock().unwrap();
        let next_order = match input.sort_order {
            Some(v) => v,
            None => {
                let max_order: i32 = conn.query_row(
                    "SELECT COALESCE(MAX(sort_order), 0) FROM cards WHERE column_index = ?1",
                    params![col],
                    |r| r.get(0),
                )?;
                max_order + 10
            }
        };
        let card = BoardCard {
            id: format!("card-{}", Uuid::new_v4()),
            kind: CardKind::Note,
            title,
            content: input.content,
            color: input.color,
            column_index: col,
            sort_order: next_order,
            updated_at: Utc::now().to_rfc3339(),
        };
        conn.execute(
            "INSERT INTO cards (id, kind, title, content, color, column_index, sort_order, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                card.id,
                card.kind.as_str(),
                card.title,
                card.content,
                card.color.as_str(),
                card.column_index,
                card.sort_order,
                card.updated_at
            ],
        )?;
        Ok(card)
    }

    pub fn update_card(&self, id: &str, input: UpdateCardInput) -> Result<BoardCard> {
        let conn = self.conn.lock().unwrap();
        let existing: Option<BoardCard> = conn
            .query_row(
                "SELECT id, kind, title, content, color, column_index, sort_order, updated_at
                 FROM cards WHERE id = ?1",
                params![id],
                |r| {
                    let kind_str: String = r.get(1)?;
                    let color_str: String = r.get(4)?;
                    Ok(BoardCard {
                        id: r.get(0)?,
                        kind: CardKind::from_db(&kind_str),
                        title: r.get(2)?,
                        content: r.get(3)?,
                        color: CardColor::from_db(&color_str),
                        column_index: (r.get::<_, i64>(5)?.clamp(0, 2)) as u8,
                        sort_order: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()?;

        let mut card = existing.ok_or_else(|| anyhow!("卡片不存在"))?;
        if let Some(title) = input.title {
            let trimmed = title.trim().to_string();
            if trimmed.is_empty() {
                return Err(anyhow!("卡片标题不能为空"));
            }
            card.title = trimmed;
        }
        if let Some(content) = input.content {
            card.content = content;
        }
        if let Some(color) = input.color {
            card.color = color;
        }
        if let Some(col) = input.column_index {
            card.column_index = col.min(2);
        }
        if let Some(order) = input.sort_order {
            card.sort_order = order;
        }
        card.updated_at = Utc::now().to_rfc3339();

        conn.execute(
            "UPDATE cards
             SET title = ?2, content = ?3, color = ?4, column_index = ?5, sort_order = ?6, updated_at = ?7
             WHERE id = ?1",
            params![
                card.id,
                card.title,
                card.content,
                card.color.as_str(),
                card.column_index,
                card.sort_order,
                card.updated_at
            ],
        )?;
        Ok(card)
    }

    pub fn delete_card(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let kind: Option<String> = conn
            .query_row("SELECT kind FROM cards WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        if matches!(kind.as_deref(), Some("timetable")) {
            return Err(anyhow!("“今日课表”是固定自动卡片，不支持删除（可以改标题或配色）"));
        }
        let affected = conn.execute("DELETE FROM cards WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_weekly_timetable(&self) -> Result<Vec<TimetablePeriod>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT weekday, period_index, section, label, subject
             FROM weekly_timetable
             ORDER BY weekday ASC, period_index ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TimetablePeriod {
                    weekday: r.get(0)?,
                    period_index: r.get(1)?,
                    section: r.get(2)?,
                    label: r.get(3)?,
                    subject: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn replace_weekly_timetable(&self, periods: &[TimetablePeriod]) -> Result<Vec<TimetablePeriod>> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM weekly_timetable", [])?;
        for p in periods {
            let weekday = p.weekday.clamp(1, 7);
            let period_index = p.period_index.clamp(1, 12);
            let section = if p.section == "afternoon" {
                "afternoon"
            } else {
                "morning"
            };
            let label = if p.label.trim().is_empty() {
                format!("第{}节", period_index)
            } else {
                p.label.trim().to_string()
            };
            let subject = p.subject.trim().to_string();
            if subject.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT OR REPLACE INTO weekly_timetable (weekday, period_index, section, label, subject)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![weekday, period_index, section, label, subject],
            )?;
        }
        tx.commit()?;
        drop(conn);
        self.list_weekly_timetable()
    }

    pub fn get_config(&self) -> BoardConfig {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'board_config'",
                [],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();

        raw.and_then(|s| serde_json::from_str::<BoardConfig>(&s).ok())
            .unwrap_or_default()
    }

    pub fn update_config(&self, patch: UpdateConfigInput) -> Result<BoardConfig> {
        let mut cfg = self.get_config();
        if let Some(scale) = patch.font_scale {
            cfg.font_scale = scale.clamp(0.8, 1.35);
        }
        if let Some(font_family) = patch.font_family {
            cfg.font_family = font_family;
        }
        if let Some(margin) = patch.left_margin_px {
            cfg.left_margin_px = margin.clamp(0, 420);
        }
        if let Some(mode) = patch.backdrop_mode {
            cfg.backdrop_mode = mode;
        }
        if let Some(pinned) = patch.pinned_to_desktop {
            cfg.pinned_to_desktop = pinned;
        }
        if let Some(remote) = patch.remote_access_enabled {
            cfg.remote_access_enabled = remote;
        }
        let json = serde_json::to_string(&cfg)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('board_config', ?1)",
            params![json],
        )?;
        Ok(cfg)
    }

    pub fn create_paired_device(
        &self,
        device_name: &str,
        token_hash: &str,
    ) -> Result<PairedDeviceInfo> {
        let id = format!("dev-{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        let name = if device_name.trim().is_empty() {
            "教师手机".to_string()
        } else {
            device_name.trim().to_string()
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO paired_devices (id, device_name, token_hash, created_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, name, token_hash, now],
        )?;
        Ok(PairedDeviceInfo {
            id,
            device_name: name,
            created_at: now.clone(),
            last_seen_at: Some(now),
        })
    }

    pub fn validate_device_token(&self, token_hash: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let dev_id: Option<String> = conn
            .query_row(
                "SELECT id FROM paired_devices WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![token_hash],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(ref id) = dev_id {
            let now = Utc::now().to_rfc3339();
            let _ = conn.execute(
                "UPDATE paired_devices SET last_seen_at = ?2 WHERE id = ?1",
                params![id, now],
            );
        }
        Ok(dev_id)
    }

    pub fn list_paired_devices(&self) -> Result<Vec<PairedDeviceInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, device_name, created_at, last_seen_at
             FROM paired_devices
             WHERE revoked_at IS NULL
             ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PairedDeviceInfo {
                    id: r.get(0)?,
                    device_name: r.get(1)?,
                    created_at: r.get(2)?,
                    last_seen_at: r.get(3)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn revoke_paired_device(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE paired_devices SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
            params![id, now],
        )?;
        Ok(affected > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_photo_layout_and_supports_crud() {
        let storage = Storage::open_in_memory().unwrap();
        let cards = storage.list_cards().unwrap();
        assert_eq!(cards.len(), 8);
        assert!(cards.iter().any(|c| c.kind == CardKind::Timetable && c.title == "今日课表"));

        let created = storage
            .create_card(CreateCardInput {
                title: "科学".into(),
                content: "带放大镜".into(),
                color: CardColor::Coral,
                column_index: 0,
                sort_order: None,
            })
            .unwrap();
        assert_eq!(created.title, "科学");

        let updated = storage
            .update_card(
                &created.id,
                UpdateCardInput {
                    title: None,
                    content: Some("带放大镜和实验本".into()),
                    color: Some(CardColor::Mint),
                    column_index: Some(2),
                    sort_order: None,
                },
            )
            .unwrap();
        assert_eq!(updated.content, "带放大镜和实验本");
        assert_eq!(updated.column_index, 2);

        assert!(storage.delete_card(&created.id).unwrap());
        assert!(storage.delete_card("card-timetable").is_err());
    }

    #[test]
    fn replaces_weekly_timetable_and_tracks_devices() {
        let storage = Storage::open_in_memory().unwrap();
        let initial = storage.list_weekly_timetable().unwrap();
        assert_eq!(initial.len(), 30);

        let saved = storage
            .replace_weekly_timetable(&[TimetablePeriod {
                weekday: 1,
                period_index: 1,
                section: "morning".into(),
                label: "第1节".into(),
                subject: "阅读课".into(),
            }])
            .unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].subject, "阅读课");

        let dev = storage.create_paired_device("iPhone", "hash123").unwrap();
        assert_eq!(storage.validate_device_token("hash123").unwrap(), Some(dev.id.clone()));
        assert!(storage.revoke_paired_device(&dev.id).unwrap());
        assert_eq!(storage.validate_device_token("hash123").unwrap(), None);
    }
}
