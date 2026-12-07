PRAGMA foreign_keys = OFF;

-- Allow NULL time_slot_id in schedule_overrides so full-day holiday overrides do not violate FK
CREATE TABLE IF NOT EXISTS schedule_overrides_v2 (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    override_date TEXT NOT NULL,
    time_slot_id TEXT REFERENCES time_slots(id) ON DELETE CASCADE,
    override_type TEXT NOT NULL,
    subject_id TEXT REFERENCES subjects(id) ON DELETE SET NULL,
    note TEXT NOT NULL DEFAULT ''
);

INSERT INTO schedule_overrides_v2 (id, class_id, override_date, time_slot_id, override_type, subject_id, note)
SELECT id, class_id, override_date, time_slot_id, override_type, subject_id, note FROM schedule_overrides;

DROP TABLE schedule_overrides;
ALTER TABLE schedule_overrides_v2 RENAME TO schedule_overrides;

CREATE INDEX IF NOT EXISTS idx_schedule_overrides_date ON schedule_overrides(class_id, override_date);
CREATE INDEX IF NOT EXISTS idx_timetable_lookup ON timetable_entries(class_id, weekday, week_parity, time_slot_id);

-- Seed default term_start_date if absent
INSERT OR IGNORE INTO app_settings (key, value_json, updated_at)
VALUES ('term_start_date', '"2026-09-01"', datetime('now'));

PRAGMA foreign_keys = ON;
