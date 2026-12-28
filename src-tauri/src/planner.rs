use crate::{
    features::{error, parse_date, parse_time, uid},
    store::Database,
};
use chrono::{Duration, NaiveDate, Timelike};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanRequest {
    pub term: String,
    pub start: String,
    pub days: u32,
    pub from: String,
    pub until: String,
    pub block: u32,
    pub rest: u32,
}
#[derive(Clone, Serialize)]
pub struct Block {
    pub date: String,
    pub time: String,
    pub minutes: u32,
    pub subject_id: Option<String>,
    pub title: String,
}
fn minute(t: &str) -> Result<u32, String> {
    let x = parse_time(t)?;
    Ok(x.hour() * 60 + x.minute())
}
fn fmt(m: u32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn generate(c: &Connection, r: &PlanRequest) -> Result<Vec<Block>, String> {
    let start = parse_date(&r.start)?;
    let from = minute(&r.from)?;
    let until = minute(&r.until)?;
    if !(1..=14).contains(&r.days) || from >= until || !(10..=120).contains(&r.block) || r.rest > 60
    {
        return Err("Invalid study availability.".into());
    }
    let profile: String = c
        .query_row("SELECT profile_id FROM terms WHERE id=?1", [&r.term], |x| {
            x.get(0)
        })
        .map_err(error)?;
    let mut busy: Vec<(String, u32, u32)> = Vec::new();
    let mut q=c.prepare("SELECT o.date,o.time,COALESCE(d.duration,60) FROM occurrences o JOIN subjects s ON s.id=o.subject_id LEFT JOIN class_details d ON d.occurrence_id=o.id WHERE s.term_id=?1 AND o.status!='cancelled'").map_err(error)?;
    for row in q
        .query_map([&r.term], |x| {
            Ok((
                x.get::<_, String>(0)?,
                x.get::<_, String>(1)?,
                x.get::<_, u32>(2)?,
            ))
        })
        .map_err(error)?
    {
        let (d, t, m) = row.map_err(error)?;
        if let Ok(n) = minute(&t) {
            busy.push((d, n, n + m))
        }
    }
    let mut q = c
        .prepare(
            "SELECT date,body FROM records WHERE term_id=?1 AND kind IN ('study','event','exam')",
        )
        .map_err(error)?;
    for row in q
        .query_map([&r.term], |x| {
            Ok((x.get::<_, String>(0)?, x.get::<_, String>(1)?))
        })
        .map_err(error)?
    {
        let (d, b) = row.map_err(error)?;
        let v: Value = serde_json::from_str(&b).unwrap_or(json!({}));
        if let Some(t) = v["time"].as_str().and_then(|x| minute(x).ok()) {
            let n = v["minutes"].as_u64().unwrap_or(60).min(720) as u32;
            busy.push((d, t, t + n))
        }
    }
    let mut q = c
        .prepare("SELECT title,subject_id,date,body FROM records WHERE term_id=?1 AND kind='topic'")
        .map_err(error)?;
    let mut topics = Vec::new();
    for row in q
        .query_map([&r.term], |x| {
            Ok((
                x.get::<_, String>(0)?,
                x.get::<_, Option<String>>(1)?,
                x.get::<_, String>(2)?,
                x.get::<_, String>(3)?,
            ))
        })
        .map_err(error)?
    {
        let (title, subject, date, b) = row.map_err(error)?;
        let v: Value = serde_json::from_str(&b).unwrap_or(json!({}));
        if matches!(
            v["status"].as_str(),
            Some("studied" | "revised" | "practiced" | "confident")
        ) {
            continue;
        }
        let importance = v["importance"].as_i64().unwrap_or(1);
        let deadline: Option<String> = if let Some(s) = &subject {
            c.query_row("SELECT MIN(date) FROM records WHERE profile_id=?1 AND subject_id=?2 AND kind IN ('exam','assignment') AND date>=?3 AND COALESCE(json_extract(body,'$.status'),'pending')!='completed'",params![profile,s,r.start],|x|x.get(0)).map_err(error)?
        } else {
            None
        };
        let minutes = v["minutes"].as_u64().unwrap_or(30).clamp(10, 600) as u32;
        topics.push((
            deadline.unwrap_or(date),
            -importance,
            title,
            subject,
            minutes,
        ));
    }
    topics.sort_by(|a, b| (&a.0, a.1, &a.2).cmp(&(&b.0, b.1, &b.2)));
    let mut out = Vec::new();
    for (_, _, title, subject, mut left) in topics {
        for day in 0..r.days {
            if left == 0 {
                break;
            }
            let d: NaiveDate = start
                .checked_add_signed(Duration::days(day as i64))
                .ok_or("Date overflow.")?;
            let ds = d.to_string();
            let mut t = from;
            while left >= 10 && t < until {
                let len = left.min(r.block);
                if t + len > until {
                    break;
                }
                if busy
                    .iter()
                    .any(|(day, a, b)| day == &ds && t < *b && *a < t + len)
                {
                    t += 5;
                    continue;
                }
                out.push(Block {
                    date: ds.clone(),
                    time: fmt(t),
                    minutes: len,
                    subject_id: subject.clone(),
                    title: format!("Study: {title}"),
                });
                busy.push((ds.clone(), t, t + len + r.rest));
                t += len + r.rest;
                left -= len;
            }
        }
    }
    Ok(out)
}
#[tauri::command]
pub fn plan_preview(
    db: tauri::State<Database>,
    request: PlanRequest,
) -> Result<Vec<Block>, String> {
    let c = db.0.lock().map_err(error)?;
    generate(&c, &request)
}
#[tauri::command]
pub fn plan_commit(
    db: tauri::State<Database>,
    request: PlanRequest,
    confirmed: bool,
) -> Result<Vec<Block>, String> {
    if !confirmed {
        return Err("Confirm the study plan first.".into());
    }
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let blocks = generate(&tx, &request)?;
    let profile: String = tx
        .query_row(
            "SELECT profile_id FROM terms WHERE id=?1",
            [&request.term],
            |x| x.get(0),
        )
        .map_err(error)?;
    for b in &blocks {
        let body = json!({"time":b.time,"minutes":b.minutes,"status":"planned","generated":true});
        tx.execute(
            "INSERT INTO records VALUES(?1,?2,?3,?4,'study',?5,?6,?7)",
            params![
                uid(),
                profile,
                request.term,
                b.subject_id,
                b.title,
                body.to_string(),
                b.date
            ],
        )
        .map_err(error)?;
    }
    tx.commit().map_err(error)?;
    Ok(blocks)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan_respects_classes_and_existing_sessions() {
        let c = crate::test_support::fixture();
        c.execute("INSERT INTO occurrences VALUES('o','s','k','2026-01-05','16:00','lecture','unrecorded')",[]).unwrap();
        c.execute("INSERT INTO records VALUES('topic','p','t','s','topic','Vectors','{\"minutes\":50,\"importance\":5}','2026-01-05')",[]).unwrap();
        c.execute("INSERT INTO records VALUES('busy','p','t','s','study','Existing','{\"time\":\"17:00\",\"minutes\":30}','2026-01-05')",[]).unwrap();
        let req = PlanRequest {
            term: "t".into(),
            start: "2026-01-05".into(),
            days: 1,
            from: "16:00".into(),
            until: "19:00".into(),
            block: 25,
            rest: 5,
        };
        let blocks = generate(&c, &req).unwrap();
        assert!(!blocks.is_empty());
        for b in blocks {
            let start = minute(&b.time).unwrap();
            assert!(start >= 1050 && start + b.minutes <= 1140);
        }
    }
    #[test]
    fn rejects_invalid_availability() {
        let c = crate::test_support::fixture();
        let req = PlanRequest {
            term: "t".into(),
            start: "2026-01-05".into(),
            days: 15,
            from: "16:00".into(),
            until: "19:00".into(),
            block: 25,
            rest: 5,
        };
        assert!(generate(&c, &req).is_err());
    }
    #[test]
    fn times() {
        assert_eq!(minute("13:30").unwrap(), 810);
        assert_eq!(fmt(810), "13:30");
        assert!(minute("25:00").is_err());
    }
}
