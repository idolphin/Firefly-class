# Firefly Class（萤火班级）V0.1 — 数据模型设计

## 1. 设计原则

1. **统一学生主数据**：所有涉及学生的业务表均通过稳定主键 `student_id` 关联 `students(id)`，严禁在各界面维护独立学生名单；学生改名、换组、改学号时历史记录保持完整可追溯。
2. **多班级预留**：首版聚焦单一班级（默认 `class_id = 'class-401'`，四年级1班，44名虚构学生），但所有核心业务表均保留 `class_id` 字段，支持未来扩展多班管理。
3. **受控迁移与升级备份**：通过 `schema_migrations` 表记录迁移版本；每次数据库版本升级前自动复制一致性备份文件（`firefly_class.db.bak.<timestamp>`）。
4. **本地文件受控存储**：附件与教师录音统一存放于应用数据目录下的 `media/` 子目录，数据库仅记录相对路径与校验哈希，备份时一并打包。
5. **隐私最小化**：仅记录班务所需最小字段，不采集人脸、常驻录音或无关敏感个人信息。

## 2. 核心业务实体（完整 24 张表规划）

Phase 0 迁移脚本（`0001_initial_schema.sql`）即建立全部 24 张规范化业务表结构（保证后续 Phase 1–4 平滑演进，无破坏性重构），并填充 1 个样例班级、44 名虚构学生、6 个小组、样例学科与作息课表、样例通知、倒数日与示例自动化规则。

| 序号 | 表名 | 职责 | 关键字段 |
| --- | --- | --- | --- |
| 1 | `classes` | 班级信息 | `id`, `name`, `grade`, `academic_year`, `motto` |
| 2 | `students` | 学生主表 | `id`, `class_id`, `student_no`, `name`, `gender`, `active` |
| 3 | `groups` | 班级小组 | `id`, `class_id`, `name`, `color`, `sort_order` |
| 4 | `group_members` | 学生-小组关联 | `group_id`, `student_id`, `role` |
| 5 | `announcements` | 班级通知 | `id`, `class_id`, `title`, `content`, `status`, `is_pinned`, `starts_at`, `expires_at` |
| 6 | `rewards` | 红花激励记录 | `id`, `class_id`, `target_type`, `student_id`, `group_id`, `points`, `reason`, `revoked_at` |
| 7 | `subjects` | 学科与课前准备 | `id`, `class_id`, `name`, `short_name`, `color`, `prep_note` |
| 8 | `time_slots` | 作息时间段 | `id`, `class_id`, `name`, `slot_type`, `start_time`, `end_time`, `sort_order` |
| 9 | `timetable_entries` | 周课表安排 | `id`, `class_id`, `weekday`, `week_parity`, `time_slot_id`, `subject_id`, `room` |
| 10 | `schedule_overrides` | 临时调课与特殊作息 | `id`, `class_id`, `override_date`, `time_slot_id`, `override_type`, `subject_id`, `note` |
| 11 | `countdowns` | 倒数日 | `id`, `class_id`, `title`, `target_date`, `color`, `priority`, `is_featured`, `archived` |
| 12 | `assignments` | 作业发布 | `id`, `class_id`, `subject_id`, `title`, `description`, `assign_date`, `due_at`, `attachment_path` |
| 13 | `assignment_submissions` | 作业收交登记 | `id`, `assignment_id`, `student_id`, `status`, `updated_at`, `note` |
| 14 | `dictation_sets` | 听写词库 | `id`, `class_id`, `title`, `unit_name`, `category` |
| 15 | `dictation_items` | 听写词条 | `id`, `set_id`, `sort_order`, `answer_text`, `speak_text`, `pinyin`, `audio_path` |
| 16 | `reading_materials` | 朗读/背诵共用材料库 | `id`, `class_id`, `title`, `unit_name`, `full_text`, `paragraphs_json`, `audio_path` |
| 17 | `reading_tasks` | 每日朗读任务 | `id`, `class_id`, `material_id`, `task_date`, `requirement` |
| 18 | `reading_records` | 朗读完成登记 | `id`, `task_id`, `student_id`, `status`, `recorded_at` |
| 19 | `recitation_records` | 背诵登记记录 | `id`, `class_id`, `material_id`, `student_id`, `status`, `mode_used`, `recorded_at` |
| 20 | `activity_sessions` | 课堂活动会话（听写/朗读/背诵） | `id`, `class_id`, `activity_type`, `ref_id`, `state_json`, `status`, `started_at`, `ended_at` |
| 21 | `automation_rules` | 自动化显示/播报规则 | `id`, `class_id`, `name`, `trigger_type`, `trigger_config_json`, `action_type`, `action_config_json`, `duration_sec`, `priority`, `respect_fullscreen`, `enabled` |
| 22 | `paired_devices` | 已配对教师设备 | `id`, `device_name`, `device_type`, `token_hash`, `revoked_at`, `last_seen_at` |
| 23 | `app_settings` | 系统与应用配置键值表 | `key`, `value_json`, `updated_at` |
| 24 | `operation_logs` | 控制指令与操作审计日志 | `id`, `command_id`, `actor`, `action`, `payload_json`, `result_status`, `result_message`, `created_at` |

## 3. ER 关系概要

```mermaid
erDiagram
    classes ||--o{ students : has
    classes ||--o{ groups : has
    groups ||--o{ group_members : contains
    students ||--o{ group_members : belongs_to
    classes ||--o{ announcements : publishes
    classes ||--o{ rewards : grants
    students ||--o{ rewards : earns
    classes ||--o{ subjects : defines
    classes ||--o{ time_slots : schedules
    subjects ||--o{ timetable_entries : placed_in
    time_slots ||--o{ timetable_entries : occupies
    classes ||--o{ assignments : issues
    assignments ||--o{ assignment_submissions : tracks
    students ||--o{ assignment_submissions : submits
    classes ||--o{ dictation_sets : owns
    dictation_sets ||--o{ dictation_items : contains
    classes ||--o{ reading_materials : stores
    reading_materials ||--o{ reading_tasks : schedules
    reading_materials ||--o{ recitation_records : verifies
    classes ||--o{ automation_rules : runs
```

## 4. 数据库运行配置

- 启用 `PRAGMA journal_mode = WAL;`（读写并发顺畅、崩溃恢复安全）。
- 启用 `PRAGMA foreign_keys = ON;`（强制外键引用完整性）。
- 启用 `PRAGMA synchronous = NORMAL;`（兼顾机械/普通 SSD 写入性能与可靠性）。
- 所有写操作使用事务，备份采用 SQLite Online Backup API / `VACUUM INTO` 生成一致性快照，避免热拷贝损坏数据库。
