-- Phase 2: Configurable reward rules (supporting red_flower and future highlight/stamp/wish_reward categories)
CREATE TABLE IF NOT EXISTS reward_rules (
    id TEXT PRIMARY KEY,
    class_id TEXT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'red_flower', -- red_flower | highlight | stamp | wish_reward
    target_type TEXT NOT NULL DEFAULT 'both',    -- student | group | both
    default_points INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_reward_rules_class ON reward_rules(class_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_assignment_subm_student ON assignment_submissions(student_id, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_assignments_date ON assignments(class_id, assign_date DESC);

-- Seed default positive elementary-school reward rules if class-401 exists
INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
SELECT 'rr-1', id, '晨读声音洪亮、专注投入', 'red_flower', 'both', 1, 1, 1 FROM classes WHERE id = 'class-401';

INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
SELECT 'rr-2', id, '作业书写工整规范、按时完成', 'red_flower', 'student', 1, 2, 1 FROM classes WHERE id = 'class-401';

INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
SELECT 'rr-3', id, '小组合作讨论有序、发言精彩', 'red_flower', 'group', 2, 3, 1 FROM classes WHERE id = 'class-401';

INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
SELECT 'rr-4', id, '主动整理教室与图书角，热心助人', 'red_flower', 'student', 1, 4, 1 FROM classes WHERE id = 'class-401';

INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
SELECT 'rr-5', id, '课堂积极思考、表达清晰大方', 'red_flower', 'both', 1, 5, 1 FROM classes WHERE id = 'class-401';
