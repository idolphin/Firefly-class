use anyhow::Result;
use chrono::Utc;
use rusqlite::{params, Connection};

pub fn seed_if_empty(conn: &Connection) -> Result<()> {
    let card_count: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get(0))?;
    let now = Utc::now().to_rfc3339();

    if card_count == 0 {
        let initial_cards: &[(&str, &str, &str, &str, &str, u8, i32)] = &[
            // Column 0
            (
                "card-chinese",
                "note",
                "语文",
                "1. 完成《同步练习》第46—47页。\n2. 订正今天听写的错词，每个写3遍。\n3. 熟读《父爱之舟》第1—4自然段。",
                "cream",
                0,
                10,
            ),
            (
                "card-math",
                "note",
                "数学",
                "1. 完成练习册第38页第1—4题。\n2. 订正课堂练习中的错题。\n3. 预习组合图形的面积。",
                "sky",
                0,
                20,
            ),
            // Column 1
            (
                "card-english",
                "note",
                "英语",
                "1. 背诵并默写单词：Monday、Tuesday、Wednesday、Thursday、Friday。\n2. 跟读今天所学的课文2遍。\n3. 完成练习册第18页。",
                "navy",
                1,
                10,
            ),
            (
                "card-prep",
                "note",
                "明日准备",
                "1. 数学课带三角板、直尺。\n2. 美术课带彩纸、固体胶。",
                "cream",
                1,
                20,
            ),
            (
                "card-reminder",
                "note",
                "温馨提醒",
                "放学前关灯、关窗。\n整理桌面，椅子推回桌下。",
                "teal",
                1,
                30,
            ),
            // Column 2
            ("card-timetable", "timetable", "今日课表", "", "amber", 2, 10),
            (
                "card-duty",
                "note",
                "值日",
                "第一组：擦黑板、整理讲台。\n第二组：扫地、倒垃圾。",
                "mint",
                2,
                20,
            ),
            (
                "card-notice",
                "note",
                "通知",
                "林知远同学，请到办公室找数学老师。",
                "snow",
                2,
                30,
            ),
        ];

        for (id, kind, title, content, color, col, order) in initial_cards {
            conn.execute(
                "INSERT INTO cards (id, kind, title, content, color, column_index, sort_order, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, kind, title, content, color, col, order, now],
            )?;
        }
    }

    let tt_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM weekly_timetable", [], |r| r.get(0))?;
    if tt_count == 0 {
        let weekly: &[(u8, &[(&str, &str, &str)])] = &[
            (
                1,
                &[
                    ("morning", "第1节", "语文"),
                    ("morning", "第2节", "数学"),
                    ("morning", "第3节", "英语"),
                    ("morning", "第4节", "道德与法治"),
                    ("afternoon", "第5节", "体育"),
                    ("afternoon", "第6节", "班会"),
                ],
            ),
            (
                2,
                &[
                    ("morning", "第1节", "数学"),
                    ("morning", "第2节", "语文"),
                    ("morning", "第3节", "科学"),
                    ("morning", "第4节", "音乐"),
                    ("afternoon", "第5节", "英语"),
                    ("afternoon", "第6节", "美术"),
                ],
            ),
            (
                3,
                &[
                    ("morning", "第1节", "语文"),
                    ("morning", "第2节", "数学"),
                    ("morning", "第3节", "体育"),
                    ("morning", "第4节", "信息科技"),
                    ("afternoon", "第5节", "语文"),
                    ("afternoon", "第6节", "劳动"),
                ],
            ),
            (
                4,
                &[
                    ("morning", "第1节", "语文"),
                    ("morning", "第2节", "数学"),
                    ("morning", "第3节", "英语"),
                    ("morning", "第4节", "科学"),
                    ("afternoon", "第5节", "体育"),
                    ("afternoon", "第6节", "美术"),
                ],
            ),
            (
                5,
                &[
                    ("morning", "第1节", "数学"),
                    ("morning", "第2节", "语文"),
                    ("morning", "第3节", "英语"),
                    ("morning", "第4节", "道德与法治"),
                    ("afternoon", "第5节", "音乐"),
                    ("afternoon", "第6节", "阅读"),
                ],
            ),
        ];

        for (weekday, periods) in weekly {
            for (idx, (section, label, subject)) in periods.iter().enumerate() {
                conn.execute(
                    "INSERT INTO weekly_timetable (weekday, period_index, section, label, subject)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![weekday, (idx + 1) as u8, section, label, subject],
                )?;
            }
        }
    }

    Ok(())
}
