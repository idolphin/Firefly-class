PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

-- 1. classes
CREATE TABLE IF NOT EXISTS classes (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    grade TEXT NOT NULL,
    academic_year TEXT NOT NULL,
    motto TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 2. students (single source of truth, stable ID)
CREATE TABLE IF NOT EXISTS students (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    student_no TEXT NOT NULL,
    name TEXT NOT NULL,
    gender TEXT NOT NULL DEFAULT 'U',
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_students_class ON students(class_id, student_no);

-- 3. groups
CREATE TABLE IF NOT EXISTS groups (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#d97706',
    sort_order INTEGER NOT NULL DEFAULT 0
);

-- 4. group_members
CREATE TABLE IF NOT EXISTS group_members (
    group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    student_id TEXT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    role TEXT NOT NULL DEFAULT 'member',
    joined_at TEXT NOT NULL,
    PRIMARY KEY (group_id, student_id)
);

-- 5. announcements
CREATE TABLE IF NOT EXISTS announcements (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft', -- draft | published | recalled
    is_pinned INTEGER NOT NULL DEFAULT 0,
    starts_at TEXT,
    expires_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 6. rewards (red flowers & future positive incentives)
CREATE TABLE IF NOT EXISTS rewards (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL, -- student | group
    student_id TEXT REFERENCES students(id) ON DELETE SET NULL,
    group_id TEXT REFERENCES groups(id) ON DELETE SET NULL,
    points INTEGER NOT NULL DEFAULT 1,
    category TEXT NOT NULL DEFAULT 'red_flower',
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL,
    revoked_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_rewards_class_created ON rewards(class_id, created_at);

-- 7. subjects
CREATE TABLE IF NOT EXISTS subjects (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    short_name TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#d97706',
    prep_note TEXT NOT NULL DEFAULT ''
);

-- 8. time_slots
CREATE TABLE IF NOT EXISTS time_slots (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    slot_type TEXT NOT NULL DEFAULT 'class',
    start_time TEXT NOT NULL,
    end_time TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

-- 9. timetable_entries
CREATE TABLE IF NOT EXISTS timetable_entries (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    weekday INTEGER NOT NULL,
    week_parity TEXT NOT NULL DEFAULT 'all',
    time_slot_id TEXT NOT NULL REFERENCES time_slots(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    room TEXT NOT NULL DEFAULT ''
);

-- 10. schedule_overrides
CREATE TABLE IF NOT EXISTS schedule_overrides (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    override_date TEXT NOT NULL,
    time_slot_id TEXT NOT NULL REFERENCES time_slots(id) ON DELETE CASCADE,
    override_type TEXT NOT NULL,
    subject_id TEXT REFERENCES subjects(id) ON DELETE SET NULL,
    note TEXT NOT NULL DEFAULT ''
);

-- 11. countdowns
CREATE TABLE IF NOT EXISTS countdowns (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    target_date TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#d97706',
    priority INTEGER NOT NULL DEFAULT 0,
    is_featured INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0
);

-- 12. assignments
CREATE TABLE IF NOT EXISTS assignments (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    assign_date TEXT NOT NULL,
    due_at TEXT NOT NULL,
    attachment_path TEXT,
    created_at TEXT NOT NULL
);

-- 13. assignment_submissions
CREATE TABLE IF NOT EXISTS assignment_submissions (
    id TEXT PRIMARY KEY,
    assignment_id TEXT NOT NULL REFERENCES assignments(id) ON DELETE CASCADE,
    student_id TEXT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending', -- pending | submitted | missing | makeup | excused
    note TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    UNIQUE (assignment_id, student_id)
);

-- 14. dictation_sets
CREATE TABLE IF NOT EXISTS dictation_sets (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    unit_name TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT '课文词语',
    created_at TEXT NOT NULL
);

-- 15. dictation_items
CREATE TABLE IF NOT EXISTS dictation_items (
    id TEXT PRIMARY KEY,
    set_id TEXT NOT NULL REFERENCES dictation_sets(id) ON DELETE CASCADE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    answer_text TEXT NOT NULL,
    speak_text TEXT NOT NULL,
    pinyin TEXT NOT NULL DEFAULT '',
    audio_path TEXT
);

-- 16. reading_materials (shared by reading and recitation)
CREATE TABLE IF NOT EXISTS reading_materials (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    unit_name TEXT NOT NULL DEFAULT '',
    full_text TEXT NOT NULL,
    paragraphs_json TEXT NOT NULL DEFAULT '[]',
    audio_path TEXT,
    created_at TEXT NOT NULL
);

-- 17. reading_tasks
CREATE TABLE IF NOT EXISTS reading_tasks (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    material_id TEXT NOT NULL REFERENCES reading_materials(id) ON DELETE CASCADE,
    task_date TEXT NOT NULL,
    requirement TEXT NOT NULL DEFAULT ''
);

-- 18. reading_records
CREATE TABLE IF NOT EXISTS reading_records (
    id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES reading_tasks(id) ON DELETE CASCADE,
    student_id TEXT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending',
    recorded_at TEXT NOT NULL,
    UNIQUE (task_id, student_id)
);

-- 19. recitation_records
CREATE TABLE IF NOT EXISTS recitation_records (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    material_id TEXT NOT NULL REFERENCES reading_materials(id) ON DELETE CASCADE,
    student_id TEXT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending', -- passed | retry | excused
    mode_used TEXT NOT NULL DEFAULT 'keyword_hint',
    recorded_at TEXT NOT NULL
);

-- 20. activity_sessions
CREATE TABLE IF NOT EXISTS activity_sessions (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    activity_type TEXT NOT NULL, -- dictation | reading | recitation
    ref_id TEXT,
    state_json TEXT NOT NULL DEFAULT '{}',
    status TEXT NOT NULL DEFAULT 'idle',
    started_at TEXT NOT NULL,
    ended_at TEXT
);

-- 21. automation_rules
CREATE TABLE IF NOT EXISTS automation_rules (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    trigger_type TEXT NOT NULL,
    trigger_config_json TEXT NOT NULL,
    action_type TEXT NOT NULL,
    action_config_json TEXT NOT NULL,
    duration_sec INTEGER NOT NULL DEFAULT 60,
    priority INTEGER NOT NULL DEFAULT 10,
    respect_fullscreen INTEGER NOT NULL DEFAULT 1,
    enabled INTEGER NOT NULL DEFAULT 1
);

-- 22. paired_devices
CREATE TABLE IF NOT EXISTS paired_devices (
    id TEXT PRIMARY KEY,
    device_name TEXT NOT NULL,
    device_type TEXT NOT NULL DEFAULT 'mobile',
    token_hash TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    last_seen_at TEXT,
    revoked_at TEXT
);

-- 23. app_settings
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 24. operation_logs
CREATE TABLE IF NOT EXISTS operation_logs (
    id TEXT PRIMARY KEY,
    command_id TEXT,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_status TEXT NOT NULL,
    result_message TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_operation_logs_created ON operation_logs(created_at DESC);
