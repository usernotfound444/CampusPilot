use crate::{
    features::{error, parse_date, parse_time, text, uid},
    policy::{self, Policy},
    store::Database,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn process(c: &Connection, term: &str, mode: &str, rows: &[Value]) -> Result<Value, String> {
    if rows.len() > 10000 {
        return Err("Import is limited to 10,000 rows.".into());
    }
    if !matches!(
        mode,
        "attendance" | "grades" | "schedule" | "exam" | "topic" | "flashcard"
    ) {
        return Err("Unsupported import type.".into());
    }
    let profile: String = c
        .query_row("SELECT profile_id FROM terms WHERE id=?1", [term], |r| {
            r.get(0)
        })
        .map_err(error)?;
    let (mut inserted, mut duplicates) = (0, 0);
    let mut skipped = Vec::new();
    for (i, v) in rows.iter().enumerate() {
        let code = text(v, "code");
        let subject: Option<String> = c
            .query_row(
                "SELECT id FROM subjects WHERE term_id=?1 AND code=?2",
                params![term, code],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if subject.is_none() && mode != "exam" {
            return Err(format!("Row {} has an unknown course code.", i + 1));
        }
        let day = text(v, "date");
        if mode != "grades" {
            parse_date(&day).map_err(|_| format!("Invalid date at row {}.", i + 1))?;
        }
        let changed = match mode {
            "attendance" | "schedule" => {
                let time = text(v, "time");
                parse_time(&time)?;
                let kind = text(v, "kind");
                let status = if mode == "schedule" {
                    "unrecorded".to_string()
                } else {
                    text(v, "status")
                };
                if !matches!(kind.as_str(), "lecture" | "lab" | "tutorial" | "other")
                    || !matches!(
                        status.as_str(),
                        "present" | "absent" | "excused" | "cancelled" | "unrecorded"
                    )
                {
                    return Err(format!("Invalid class at row {}.", i + 1));
                }
                let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM occurrences WHERE subject_id=?1 AND date=?2 AND time=?3 AND kind=?4)",params![subject,day,time,kind],|r|r.get(0)).map_err(error)?;
                if exists {
                    false
                } else {
                    c.execute(
                        "INSERT INTO occurrences VALUES(?1,?2,?3,?4,?5,?6,?7)",
                        params![
                            uid(),
                            subject,
                            format!("{day}|{time}|{kind}"),
                            day,
                            time,
                            kind,
                            status
                        ],
                    )
                    .map_err(error)?;
                    true
                }
            }
            "grades" => {
                let source = text(v, "source");
                let grade = text(v, "grade");
                if !matches!(source.as_str(), "official" | "prediction") {
                    return Err("Invalid grade source.".into());
                }
                let p:String=c.query_row("SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id WHERE t.id=?1",[term],|r|r.get(0)).map_err(error)?;
                let p: Policy = serde_json::from_str(&p).map_err(error)?;
                policy::validate(&p)?;
                if !p.grading.bands.iter().any(|b| b.label == grade) {
                    return Err(format!("Unknown grade at row {}.", i + 1));
                }
                let exists: bool = c
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM grades WHERE subject_id=?1 AND source=?2)",
                        params![subject, source],
                        |r| r.get(0),
                    )
                    .map_err(error)?;
                if exists {
                    false
                } else {
                    c.execute(
                        "INSERT INTO grades VALUES(?1,?2,?3,?4,?5)",
                        params![
                            uid(),
                            subject,
                            grade,
                            source,
                            if code.is_empty() {
                                text(v, "course_key")
                            } else {
                                code
                            }
                        ],
                    )
                    .map_err(error)?;
                    true
                }
            }
            _ => {
                let title = text(v, "title");
                if title.is_empty() {
                    return Err(format!("Missing title at row {}.", i + 1));
                }
                let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE term_id=?1 AND kind=?2 AND title=?3 AND date=?4)",params![term,mode,title,day],|r|r.get(0)).map_err(error)?;
                if exists {
                    false
                } else {
                    if mode == "flashcard" && text(v, "answer").is_empty() {
                        return Err(format!("Missing flashcard answer at row {}.", i + 1));
                    }
                    let body = if mode == "flashcard" {
                        json!({"answer":text(v,"answer"),"topic":text(v,"topic"),"next_review":day})
                    } else {
                        json!({"time":text(v,"time"),"status":if mode=="topic"{"not started"}else{"pending"},"unit":text(v,"unit")})
                    };
                    c.execute(
                        "INSERT INTO records VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![
                            uid(),
                            profile,
                            term,
                            subject,
                            mode,
                            title,
                            body.to_string(),
                            day
                        ],
                    )
                    .map_err(error)?;
                    true
                }
            }
        };
        if changed {
            inserted += 1
        } else {
            duplicates += 1;
            skipped.push(i + 1)
        }
    }
    Ok(json!({"inserted":inserted,"duplicates":duplicates,"skippedRows":skipped}))
}
use rusqlite::OptionalExtension;
#[tauri::command]
pub fn import_exchange(
    db: tauri::State<Database>,
    term: String,
    mode: String,
    rows: Vec<Value>,
    confirmed: bool,
) -> Result<Value, String> {
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let result = process(&tx, &term, &mode, &rows)?;
    if confirmed {
        tx.commit().map_err(error)?
    } else {
        tx.rollback().map_err(error)?
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_can_rollback_and_duplicates_do_not_overwrite() {
        let mut c = crate::test_support::fixture();
        let input = vec![
            json!({"code":"M1","date":"2026-01-05","time":"09:00","kind":"lab","status":"present"}),
        ];
        let tx = c.transaction().unwrap();
        assert_eq!(
            process(&tx, "t", "attendance", &input).unwrap()["inserted"],
            1
        );
        tx.rollback().unwrap();
        assert_eq!(
            process(&c, "t", "attendance", &input).unwrap()["inserted"],
            1
        );
        assert_eq!(
            process(&c, "t", "attendance", &input).unwrap()["duplicates"],
            1
        );
        let status: String = c
            .query_row("SELECT status FROM occurrences", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "present");
    }
    #[test]
    fn flashcard_requires_answer_and_preserves_content() {
        let c = crate::test_support::fixture();
        let mut row = json!({"code":"M1","title":"Question","date":"2026-01-05","answer":""});
        assert!(process(&c, "t", "flashcard", &[row.clone()]).is_err());
        row["answer"] = json!("Answer");
        assert_eq!(
            process(&c, "t", "flashcard", &[row]).unwrap()["inserted"],
            1
        );
        let answer: String = c
            .query_row(
                "SELECT json_extract(body,'$.answer') FROM records",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(answer, "Answer");
    }
    #[test]
    fn rejects_bad_grade_and_unknown_code() {
        let c = crate::test_support::fixture();
        assert!(process(
            &c,
            "t",
            "grades",
            &[json!({"code":"M1","grade":"Z","source":"official"})]
        )
        .is_err());
        assert!(process(
            &c,
            "t",
            "grades",
            &[json!({"code":"M2","grade":"A","source":"official"})]
        )
        .is_err());
    }
    #[test]
    fn rejects_unknown_subject() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("schema.sql")).unwrap();
        assert!(process(&c, "missing", "schedule", &[json!({"code":"X"})]).is_err());
    }
}
