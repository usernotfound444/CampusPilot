use crate::store::Database;
use chrono::{Datelike, Days, NaiveDate, NaiveTime, Timelike};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
pub(crate) fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn uid() -> String {
    Uuid::new_v4().to_string()
}
pub(crate) fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}
pub(crate) fn parse_date(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(error)
}
pub(crate) fn parse_time(s: &str) -> Result<NaiveTime, String> {
    NaiveTime::parse_from_str(s, "%H:%M").map_err(error)
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: Option<String>,
    pub term_id: String,
    pub subject_id: String,
    pub start: String,
    pub end: String,
    pub weekday: u32,
    pub interval: u32,
    pub time: String,
    pub duration: u32,
    pub room: String,
    pub kind: String,
    pub holidays: Vec<String>,
}
pub fn dates(r: &Rule) -> Result<Vec<String>, String> {
    let start = parse_date(&r.start)?;
    let end = parse_date(&r.end)?;
    parse_time(&r.time)?;
    if end < start
        || (end - start).num_days() > 740
        || r.weekday > 6
        || !(1..=2).contains(&r.interval)
        || !(1..=720).contains(&r.duration)
        || !matches!(r.kind.as_str(), "lecture" | "lab" | "tutorial" | "other")
    {
        return Err("Invalid recurrence settings.".into());
    }
    let holidays = r
        .holidays
        .iter()
        .map(|d| parse_date(d))
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    let mut d = start;
    while d <= end {
        if d.weekday().num_days_from_monday() == r.weekday
            && (d - start).num_days() / 7 % r.interval as i64 == 0
            && !holidays.contains(&d)
        {
            out.push(d.to_string());
        }
        d = d
            .checked_add_days(Days::new(1))
            .ok_or("Date out of range.")?;
    }
    Ok(out)
}
fn minutes(t: &str) -> Result<u32, String> {
    let x = parse_time(t)?;
    Ok(x.hour() * 60 + x.minute())
}
fn conflicts(c: &Connection, r: &Rule, ds: &[String]) -> Result<Vec<Value>, String> {
    let start = minutes(&r.time)?;
    let mut out = Vec::new();
    for d in ds {
        let mut q=c.prepare("SELECT o.id,o.time,COALESCE(d.duration,60),s.name,COALESCE(d.rule_id,'') FROM occurrences o JOIN subjects s ON s.id=o.subject_id LEFT JOIN class_details d ON d.occurrence_id=o.id WHERE s.term_id=?1 AND o.date=?2 AND o.status!='cancelled'").map_err(error)?;
        let rows = q
            .query_map(params![r.term_id, d], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, u32>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(error)?;
        for row in rows {
            let (_, time, dur, name, rule) = row.map_err(error)?;
            if r.id.as_deref() == Some(&rule) {
                continue;
            }
            if let Ok(m) = minutes(&time) {
                if start < m + dur && m < start + r.duration {
                    out.push(json!({"date":d,"time":time,"subject":name}));
                }
            }
        }
    }
    Ok(out)
}
#[tauri::command]
pub fn preview_rule(db: tauri::State<Database>, rule: Rule) -> Result<Value, String> {
    let ds = dates(&rule)?;
    let c = db.0.lock().map_err(error)?;
    Ok(json!({"dates":ds,"conflicts":conflicts(&c,&rule,&ds)?}))
}
#[tauri::command]
pub fn save_rule(
    db: tauri::State<Database>,
    rule: Rule,
    allow_conflicts: bool,
) -> Result<String, String> {
    let ds = dates(&rule)?;
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let valid: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM subjects WHERE id=?1 AND term_id=?2)",
            params![rule.subject_id, rule.term_id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if !valid {
        return Err("Subject must belong to the selected semester.".into());
    }
    if !allow_conflicts && !conflicts(&tx, &rule, &ds)?.is_empty() {
        return Err("Schedule conflicts require confirmation.".into());
    }
    let id = rule.id.clone().unwrap_or_else(uid);
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM schedule_rules WHERE id=?1 AND term_id=?2)",
            params![id, rule.term_id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if rule.id.is_some() && !exists {
        return Err("Unknown schedule rule.".into());
    }
    tx.execute("INSERT INTO schedule_rules(id,term_id,subject_id,body) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET body=excluded.body,subject_id=excluded.subject_id",params![id,rule.term_id,rule.subject_id,serde_json::to_string(&rule).map_err(error)?]).map_err(error)?;
    // Preserve marked or cancelled occurrences. Regenerate only untouched future opportunities.
    let today = chrono::Local::now().date_naive().to_string();
    tx.execute("DELETE FROM occurrences WHERE id IN (SELECT d.occurrence_id FROM class_details d JOIN occurrences o ON o.id=d.occurrence_id WHERE d.rule_id=?1 AND d.overridden=0 AND o.status='unrecorded' AND o.date>=?2)",params![id,today]).map_err(error)?;
    for d in ds {
        if d < today && exists {
            continue;
        }
        let key = format!("{}|{}", id, d);
        let oid = uid();
        let changed=tx.execute("INSERT OR IGNORE INTO occurrences(id,subject_id,occurrence_key,date,time,kind,status) VALUES(?1,?2,?3,?4,?5,?6,'unrecorded')",params![oid,rule.subject_id,key,d,rule.time,rule.kind]).map_err(error)?;
        if changed > 0 {
            tx.execute(
                "INSERT INTO class_details(occurrence_id,rule_id,duration,room) VALUES(?1,?2,?3,?4)",
                params![oid, id, rule.duration, rule.room],
            )
            .map_err(error)?;
        }
    }
    tx.commit().map_err(error)?;
    Ok(id)
}
#[tauri::command]
pub fn delete_rule(db: tauri::State<Database>, id: String, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err("Confirmation required.".into());
    }
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    tx.execute("DELETE FROM occurrences WHERE status='unrecorded' AND date>=?2 AND id IN (SELECT occurrence_id FROM class_details WHERE rule_id=?1 AND overridden=0)",params![id,chrono::Local::now().date_naive().to_string()]).map_err(error)?;
    tx.execute(
        "UPDATE class_details SET rule_id=NULL WHERE rule_id=?1",
        [&id],
    )
    .map_err(error)?;
    tx.execute("DELETE FROM schedule_rules WHERE id=?1", [id])
        .map_err(error)?;
    tx.commit().map_err(error)
}
pub fn assessment_summary(c: &Connection, subject: &str) -> Result<Value, String> {
    let mut q = c
        .prepare("SELECT title,body FROM records WHERE subject_id=?1 AND kind='assessment'")
        .map_err(error)?;
    let rows = q
        .query_map([subject], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(error)?;
    let (mut weight, mut earned, mut completed) = (0.0, 0.0, 0.0);
    for row in rows {
        let (_, body) = row.map_err(error)?;
        let b: Value = serde_json::from_str(&body).map_err(error)?;
        let w = b["weight"].as_f64().unwrap_or(0.0);
        weight += w;
        if let Some(mark) = b["obtained"].as_f64() {
            let max = b["maximum"].as_f64().unwrap_or(0.0);
            if max > 0.0 {
                earned += mark / max * w;
                completed += w;
            }
        }
    }
    Ok(
        json!({"weight":weight,"completedWeight":completed,"earned":earned,"pendingWeight":weight-completed}),
    )
}
#[tauri::command]
pub fn assessment_totals(db: tauri::State<Database>, subject: String) -> Result<Value, String> {
    let c = db.0.lock().map_err(error)?;
    assessment_summary(&c, &subject)
}
#[tauri::command]
pub fn delete_record(
    db: tauri::State<Database>,
    id: String,
    confirmed: bool,
) -> Result<(), String> {
    if !confirmed {
        return Err("Deletion requires confirmation.".into());
    }
    let c = db.0.lock().map_err(error)?;
    let paths = {
        let mut q = c
            .prepare("SELECT path FROM attachments WHERE record_id=?1 AND storage='managed'")
            .map_err(error)?;
        let paths = q
            .query_map([&id], |r| r.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        paths
    };
    c.execute("DELETE FROM records WHERE id=?1", [id])
        .map_err(error)?;
    if let Ok(root) = crate::resources::managed_dir().and_then(|p| p.canonicalize().map_err(error))
    {
        for path in paths {
            if let Ok(p) = std::path::PathBuf::from(path).canonicalize() {
                if p.starts_with(&root) {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
    Ok(())
}
#[tauri::command]
pub fn search_index(
    db: tauri::State<Database>,
    profile: String,
    query: String,
) -> Result<Vec<Value>, String> {
    let words: Vec<String> = query
        .split_whitespace()
        .take(12)
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let c = db.0.lock().map_err(error)?;
    let mut q=c.prepare("SELECT id,term_id,kind,title FROM search_index WHERE search_index MATCH ?1 AND profile_id=?2 ORDER BY rank LIMIT 100").map_err(error)?;
    let rows=q.query_map(params![words.join(" AND "),profile],|r|Ok(json!({"id":r.get::<_,String>(0)?,"term_id":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"title":r.get::<_,String>(3)?}))).map_err(error)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(error)
}
#[tauri::command]
pub fn complete_assignment(db: tauri::State<Database>, id: String) -> Result<(), String> {
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let (profile,term,subject,title,date,body):(String,Option<String>,Option<String>,String,String,String)=tx.query_row("SELECT profile_id,term_id,subject_id,title,date,body FROM records WHERE id=?1 AND kind='assignment'",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(error)?;
    let mut b: Value = serde_json::from_str(&body).map_err(error)?;
    if b["status"] == "completed" {
        return Ok(());
    }
    b["status"] = json!("completed");
    let step = match b["repeat"].as_str() {
        Some("weekly") => 7,
        Some("daily") => 1,
        _ => 0,
    };
    if step > 0 {
        let series = b["series"].as_str().unwrap_or(&id).to_owned();
        let next = (parse_date(&date)? + chrono::Duration::days(step)).to_string();
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE kind='assignment' AND json_extract(body,'$.series')=?1 AND date=?2)",params![series,next],|r|r.get(0)).map_err(error)?;
        b["series"] = json!(series);
        if !exists {
            let mut n = b.clone();
            n["status"] = json!("pending");
            n["actual_minutes"] = json!(0);
            tx.execute(
                "INSERT INTO records VALUES(?1,?2,?3,?4,'assignment',?5,?6,?7)",
                params![uid(), profile, term, subject, title, n.to_string(), next],
            )
            .map_err(error)?;
        }
    }
    tx.execute(
        "UPDATE records SET body=?1 WHERE id=?2",
        params![b.to_string(), id],
    )
    .map_err(error)?;
    tx.commit().map_err(error)
}
#[tauri::command]
pub fn review_card(
    db: tauri::State<Database>,
    card: String,
    rating: String,
) -> Result<String, String> {
    let days = match rating.as_str() {
        "again" => 0,
        "hard" => 1,
        "good" => 3,
        "easy" => 7,
        _ => return Err("Invalid rating.".into()),
    };
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let body: String = tx
        .query_row(
            "SELECT body FROM records WHERE id=?1 AND kind='flashcard'",
            [&card],
            |r| r.get(0),
        )
        .map_err(error)?;
    let mut b: Value = serde_json::from_str(&body).map_err(error)?;
    let next = (chrono::Local::now().date_naive() + chrono::Duration::days(days)).to_string();
    b["next_review"] = json!(next);
    b["difficulty"] = json!(rating);
    tx.execute(
        "UPDATE records SET body=?1 WHERE id=?2",
        params![b.to_string(), card],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO revision_log VALUES(?1,?2,?3,?4,?5)",
        params![uid(), card, chrono::Utc::now().to_rfc3339(), rating, next],
    )
    .map_err(error)?;
    tx.commit().map_err(error)?;
    Ok(next)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rule() -> Rule {
        Rule {
            id: None,
            term_id: "t".into(),
            subject_id: "s".into(),
            start: "2026-01-05".into(),
            end: "2026-02-02".into(),
            weekday: 0,
            interval: 2,
            time: "09:00".into(),
            duration: 60,
            room: "A".into(),
            kind: "lecture".into(),
            holidays: vec!["2026-01-19".into()],
        }
    }
    #[test]
    fn alternating_holidays() {
        assert_eq!(dates(&rule()).unwrap(), vec!["2026-01-05", "2026-02-02"])
    }
    #[test]
    fn invalid_schedule() {
        let mut r = rule();
        r.duration = 0;
        assert!(dates(&r).is_err());
        r.duration = 60;
        r.time = "25:00".into();
        assert!(dates(&r).is_err());
    }
}
