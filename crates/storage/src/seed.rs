use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection};

pub const DEFAULT_CLASS_ID: &str = "class-401";

/// 44 fictional Grade-4 students (NO real student personal data)
const FICTIONAL_STUDENTS: &[(&str, &str, &str)] = &[
    ("01", "林子轩", "M"), ("02", "苏语桐", "F"), ("03", "陈沐阳", "M"), ("04", "周若汐", "F"),
    ("05", "吴浩然", "M"), ("06", "郑诗涵", "F"), ("07", "王宇辰", "M"), ("08", "李欣怡", "F"),
    ("09", "张泽宇", "M"), ("10", "刘安琪", "F"), ("11", "赵明轩", "M"), ("12", "孙可馨", "F"),
    ("13", "徐俊熙", "M"), ("14", "朱思妍", "F"), ("15", "马逸凡", "M"), ("16", "胡梓萱", "F"),
    ("17", "郭致远", "M"), ("18", "何雨晴", "F"), ("19", "高嘉豪", "M"), ("20", "罗悦宁", "F"),
    ("21", "梁承宇", "M"), ("22", "宋清欢", "F"), ("23", "谢博文", "M"), ("24", "唐艺琳", "F"),
    ("25", "韩景行", "M"), ("26", "冯乐瑶", "F"), ("27", "于睿哲", "M"), ("28", "董初夏", "F"),
    ("29", "萧启航", "M"), ("30", "程念安", "F"), ("31", "曹知行", "M"), ("32", "袁婉清", "F"),
    ("33", "邓浩宇", "M"), ("34", "许嘉禾", "F"), ("35", "傅星河", "M"), ("36", "沈知夏", "F"),
    ("37", "曾云帆", "M"), ("38", "彭书瑶", "F"), ("39", "吕明朗", "M"), ("40", "苏锦书", "F"),
    ("41", "卢晨曦", "M"), ("42", "蒋心怡", "F"), ("43", "蔡修远", "M"), ("44", "贾明月", "F"),
];

pub fn seed_if_empty(conn: &mut Connection) -> Result<()> {
    let class_count: i64 = conn.query_row("SELECT COUNT(*) FROM classes", [], |r| r.get(0))?;
    if class_count > 0 {
        return Ok(());
    }

    let now = Utc::now().to_rfc3339();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let tx = conn.transaction()?;

    // 1. Class
    tx.execute(
        "INSERT INTO classes (id, name, grade, academic_year, motto, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![
            DEFAULT_CLASS_ID,
            "四年级（1）班",
            "四年级",
            "2026-2027学年第一学期",
            "微光成炬，向阳生长 —— 静心读书，温暖同行",
            now
        ],
    )?;

    // 2. 6 balanced groups
    let groups = [
        ("grp-1", "晨光组", "#d97706", 1),
        ("grp-2", "向阳组", "#ea580c", 2),
        ("grp-3", "清风组", "#0d9488", 3),
        ("grp-4", "书香组", "#2563eb", 4),
        ("grp-5", "星火组", "#7c3aed", 5),
        ("grp-6", "青禾组", "#16a34a", 6),
    ];
    for (gid, name, color, order) in groups {
        tx.execute(
            "INSERT INTO groups (id, class_id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![gid, DEFAULT_CLASS_ID, name, color, order],
        )?;
    }

    // 3. 44 fictional students distributed across 6 groups
    for (idx, (no, name, gender)) in FICTIONAL_STUDENTS.iter().enumerate() {
        let sid = format!("stu-{no}");
        tx.execute(
            "INSERT INTO students (id, class_id, student_no, name, gender, active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            params![sid, DEFAULT_CLASS_ID, no, name, gender, now],
        )?;
        let gid = format!("grp-{}", (idx % 6) + 1);
        let role = if idx < 6 { "leader" } else { "member" };
        tx.execute(
            "INSERT INTO group_members (group_id, student_id, role, joined_at) VALUES (?1, ?2, ?3, ?4)",
            params![gid, sid, role, now],
        )?;
    }

    // 4. Subjects
    let subjects = [
        ("sub-cn", "语文", "语", "#d97706", "请拿出语文课本、课堂笔记和黑笔"),
        ("sub-math", "数学", "数", "#2563eb", "请准备好数学书、练习本和直尺"),
        ("sub-en", "英语", "英", "#7c3aed", "请准备好英语课本和单词卡片"),
        ("sub-sci", "科学", "科", "#0d9488", "请准备好科学课本与实验记录单"),
        ("sub-mor", "道德与法治", "道", "#dc2626", "请准备好道法课本，端正坐姿"),
        ("sub-mus", "音乐", "音", "#db2777", "请带好音乐书，按小组排队去音乐教室"),
        ("sub-art", "美术", "美", "#ca8a04", "请提前摆好素描本、水彩笔和垫纸"),
        ("sub-pe", "体育", "体", "#16a34a", "请换好运动鞋、带好水杯在走廊整队"),
    ];
    for (id, name, short_name, color, prep) in subjects {
        tx.execute(
            "INSERT INTO subjects (id, class_id, name, short_name, color, prep_note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, DEFAULT_CLASS_ID, name, short_name, color, prep],
        )?;
    }

    // 5. Time slots
    let slots = [
        ("slot-0", "晨读", "morning_read", "08:00", "08:20", 1),
        ("slot-1", "第一节", "class", "08:30", "09:10", 2),
        ("slot-2", "第二节", "class", "09:20", "10:00", 3),
        ("slot-3", "第三节", "class", "10:25", "11:05", 4),
        ("slot-4", "第四节", "class", "11:15", "11:55", 5),
        ("slot-5", "第五节", "class", "14:00", "14:40", 6),
        ("slot-6", "第六节", "class", "14:55", "15:35", 7),
    ];
    for (id, name, stype, start, end, order) in slots {
        tx.execute(
            "INSERT INTO time_slots (id, class_id, name, slot_type, start_time, end_time, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, DEFAULT_CLASS_ID, name, stype, start, end, order],
        )?;
    }

    // 6. Weekly timetable (Mon..Fri)
    let weekly: [(i32, [&str; 7]); 5] = [
        (1, ["sub-cn", "sub-cn", "sub-math", "sub-en", "sub-pe", "sub-sci", "sub-art"]),
        (2, ["sub-cn", "sub-math", "sub-cn", "sub-sci", "sub-mus", "sub-en", "sub-mor"]),
        (3, ["sub-en", "sub-cn", "sub-math", "sub-pe", "sub-cn", "sub-art", "sub-sci"]),
        (4, ["sub-cn", "sub-math", "sub-en", "sub-cn", "sub-mor", "sub-pe", "sub-mus"]),
        (5, ["sub-cn", "sub-cn", "sub-math", "sub-sci", "sub-en", "sub-mor", "sub-pe"]),
    ];
    for (weekday, subs) in weekly {
        for (i, sub_id) in subs.iter().enumerate() {
            let entry_id = format!("tt-w{weekday}-s{i}");
            let slot_id = format!("slot-{i}");
            tx.execute(
                "INSERT INTO timetable_entries (id, class_id, weekday, week_parity, time_slot_id, subject_id, room)
                 VALUES (?1, ?2, ?3, 'all', ?4, ?5, '四(1)教室')",
                params![entry_id, DEFAULT_CLASS_ID, weekday, slot_id, sub_id],
            )?;
        }
    }

    // 7. Announcements (1 pinned published, 1 normal published, 1 draft)
    tx.execute(
        "INSERT INTO announcements (id, class_id, title, content, status, is_pinned, created_at, updated_at)
         VALUES ('ann-1', ?1, '今日大课间温馨提醒', '请同学们课间按小组整理桌面书籍，带好水杯与跳绳，第三节前提前两分钟回到座位静候上课。', 'published', 1, ?2, ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;
    tx.execute(
        "INSERT INTO announcements (id, class_id, title, content, status, is_pinned, created_at, updated_at)
         VALUES ('ann-2', ?1, '本周班级图书角借阅', '周三、周五午休开放新书借阅，请爱护书籍并在借阅登记本上工整签名。', 'published', 0, ?2, ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;
    tx.execute(
        "INSERT INTO announcements (id, class_id, title, content, status, is_pinned, created_at, updated_at)
         VALUES ('ann-3', ?1, '周五家长开放日流程草稿', '（草稿）上午第二节语文公开课，课后整理教室卫生与黑板报展示。', 'draft', 0, ?2, ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;

    // 8. Countdowns
    tx.execute(
        "INSERT INTO countdowns (id, class_id, title, target_date, color, priority, is_featured, archived)
         VALUES ('cd-1', ?1, '四年级朗读与古诗文展示周', '2026-12-18', '#d97706', 10, 1, 0)",
        params![DEFAULT_CLASS_ID],
    )?;
    tx.execute(
        "INSERT INTO countdowns (id, class_id, title, target_date, color, priority, is_featured, archived)
         VALUES ('cd-2', ?1, '本学期期末综合素养测评', '2027-01-12', '#0d9488', 5, 0, 0)",
        params![DEFAULT_CLASS_ID],
    )?;

    // 9. Assignments + sample submissions
    let assignments = [
        ("asg-1", "sub-cn", "《观潮》生字词摘抄与朗读", "1. 工整抄写本课重点词语各两遍；2. 有感情地朗读第3、4自然段给家长听。", "明日 08:20"),
        ("asg-2", "sub-math", "三位数乘两位数练习册第28页", "独立完成第1至5题，竖式对齐并用直尺画横线。", "明日 08:20"),
        ("asg-3", "sub-en", "Unit 3 课文跟读打卡", "跟读 Unit 3 Part A 对话 3 遍，注意语音语调。", "明日 14:00"),
    ];
    for (aid, sub_id, title, desc, due) in assignments {
        tx.execute(
            "INSERT INTO assignments (id, class_id, subject_id, title, description, assign_date, due_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![aid, DEFAULT_CLASS_ID, sub_id, title, desc, today, due, now],
        )?;
        // Mark 36 submitted, 8 pending for realistic teacher dashboard summary (never shown on student screen)
        for (idx, (no, _, _)) in FICTIONAL_STUDENTS.iter().enumerate() {
            let sid = format!("stu-{no}");
            let status = if idx < 36 { "submitted" } else { "pending" };
            tx.execute(
                "INSERT INTO assignment_submissions (id, assignment_id, student_id, status, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![format!("subm-{aid}-{no}"), aid, sid, status, now],
            )?;
        }
    }

    // 10. Positive rewards (group + individual praise)
    tx.execute(
        "INSERT INTO rewards (id, class_id, target_type, group_id, points, reason, created_at)
         VALUES ('rew-1', ?1, 'group', 'grp-1', 3, '晨读声音洪亮、桌面整洁有序', ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;
    tx.execute(
        "INSERT INTO rewards (id, class_id, target_type, student_id, points, reason, created_at)
         VALUES ('rew-2', ?1, 'student', 'stu-02', 1, '主动整理班级图书角，热心帮助同学', ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;
    tx.execute(
        "INSERT INTO rewards (id, class_id, target_type, group_id, points, reason, created_at)
         VALUES ('rew-3', ?1, 'group', 'grp-4', 2, '语文课堂小组讨论发言精彩', ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;

    // 10b. Default configurable reward rules
    let reward_rules = [
        ("rr-1", "晨读声音洪亮、专注投入", "red_flower", "both", 1, 1),
        ("rr-2", "作业书写工整规范、按时完成", "red_flower", "student", 1, 2),
        ("rr-3", "小组合作讨论有序、发言精彩", "red_flower", "group", 2, 3),
        ("rr-4", "主动整理教室与图书角，热心助人", "red_flower", "student", 1, 4),
        ("rr-5", "课堂积极思考、表达清晰大方", "red_flower", "both", 1, 5),
    ];
    for (rid, name, cat, tt, pts, ord) in reward_rules {
        tx.execute(
            "INSERT OR IGNORE INTO reward_rules (id, class_id, name, category, target_type, default_points, sort_order, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
            params![rid, DEFAULT_CLASS_ID, name, cat, tt, pts, ord],
        )?;
    }

    // 11. Sample Dictation Set & Reading/Recitation Material
    tx.execute(
        "INSERT INTO dictation_sets (id, class_id, title, unit_name, category, created_at)
         VALUES ('dict-1', ?1, '四上第一单元重点词语', '第一单元', '课文听写', ?2)",
        params![DEFAULT_CLASS_ID, now],
    )?;
    let words = [
        ("奇观", "奇观，钱塘江大潮被称为天下奇观的奇观", "qí guān"),
        ("宽阔", "宽阔，宽阔的钱塘江横卧在眼前的宽阔", "kuān kuò"),
        ("笼罩", "笼罩，江面笼罩着一层蒙蒙的薄雾的笼罩", "lǒng zhào"),
        ("人声鼎沸", "人声鼎沸，江堤上人声鼎沸的人声鼎沸", "rén shēng dǐng fèi"),
        ("山崩地裂", "山崩地裂，浪潮响声如同山崩地裂的山崩地裂", "shān bēng dì liè"),
    ];
    for (idx, (ans, speak, py)) in words.iter().enumerate() {
        tx.execute(
            "INSERT INTO dictation_items (id, set_id, sort_order, answer_text, speak_text, pinyin)
             VALUES (?1, 'dict-1', ?2, ?3, ?4, ?5)",
            params![format!("di-{}", idx + 1), idx as i32 + 1, ans, speak, py],
        )?;
    }

    tx.execute(
        "INSERT INTO reading_materials (id, class_id, title, unit_name, full_text, paragraphs_json, created_at)
         VALUES ('rm-1', ?1, '题西林壁（宋·苏轼）', '第三单元古诗', ?2, ?3, ?4)",
        params![
            DEFAULT_CLASS_ID,
            "横看成岭侧成峰，远近高低各不同。\n不识庐山真面目，只缘身在此山中。",
            r#"["横看成岭侧成峰，远近高低各不同。","不识庐山真面目，只缘身在此山中。"]"#,
            now
        ],
    )?;

    // 12. Sample Automation Rules (auto-popup & timed auto-restore)
    tx.execute(
        "INSERT INTO automation_rules (id, class_id, name, trigger_type, trigger_config_json, action_type, action_config_json, duration_sec, priority, respect_fullscreen, enabled)
         VALUES ('rule-1', ?1, '课前3分钟自动弹出今日看板并在60秒后恢复', 'before_class', '{\"minutes_before\":3,\"weekdays\":[1,2,3,4,5]}', 'show_today_board', '{}', 60, 20, 1, 1)",
        params![DEFAULT_CLASS_ID],
    )?;
    tx.execute(
        "INSERT INTO automation_rules (id, class_id, name, trigger_type, trigger_config_json, action_type, action_config_json, duration_sec, priority, respect_fullscreen, enabled)
         VALUES ('rule-2', ?1, '下课自动展示大课间提醒（全屏避让）', 'after_class', '{\"minutes_after\":0,\"weekdays\":[1,2,3,4,5]}', 'show_today_board', '{}', 90, 10, 1, 1)",
        params![DEFAULT_CLASS_ID],
    )?;

    // 13. Default safe settings (remote access OFF by default!)
    let settings = [
        ("remote_access_enabled", "false"),
        ("font_scale", "1.0"),
        ("target_display", "\"primary\""),
        ("autostart_enabled", "false"),
        ("show_student_names_on_missing_hw", "false"),
    ];
    for (k, v) in settings {
        tx.execute(
            "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)",
            params![k, v, now],
        )?;
    }

    tx.commit()?;
    Ok(())
}
