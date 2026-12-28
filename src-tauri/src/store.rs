use crate::policy::{self, Policy};
use rusqlite::{params, types::ValueRef, Connection};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::Manager;
use uuid::Uuid;

pub struct Database(pub Mutex<Connection>);
fn id() -> String {
    Uuid::new_v4().to_string()
}
fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn require(v: &Value, keys: &[&str]) -> Result<(), String> {
    if keys.iter().any(|k| s(v, k).is_empty()) {
        Err("Required fields are missing.".into())
    } else {
        Ok(())
    }
}
fn date(x: &str) -> bool {
    chrono::NaiveDate::parse_from_str(x, "%Y-%m-%d").is_ok()
}
pub fn init(app: &tauri::AppHandle) -> Result<Database, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let c = Connection::open(dir.join("campuspilot.db"))?;
    c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    c.execute_batch(include_str!("schema.sql"))?;
    Ok(Database(Mutex::new(c)))
}
fn rows(c: &Connection, sql: &str, key: &str) -> Result<Vec<Value>, String> {
    let mut q = c.prepare(sql).map_err(err)?;
    let cols: Vec<String> = q.column_names().iter().map(|x| x.to_string()).collect();
    let iter = q
        .query_map([key], |r| {
            let mut obj = serde_json::Map::new();
            for (i, k) in cols.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(x) => json!(x),
                    ValueRef::Real(x) => json!(x),
                    ValueRef::Text(x) => json!(String::from_utf8_lossy(x)),
                    ValueRef::Blob(_) => Value::Null,
                };
                obj.insert(k.clone(), v);
            }
            Ok(Value::Object(obj))
        })
        .map_err(err)?;
    iter.collect::<Result<Vec<_>, _>>().map_err(err)
}
#[tauri::command]
pub fn snapshot(db: tauri::State<Database>, profile: String) -> Result<Value, String> {
    let c = db.0.lock().map_err(err)?;
    let profiles = rows(&c, "SELECT * FROM profiles WHERE ?='' OR id=?1", &profile)?;
    if profile.is_empty() {
        return Ok(json!({"profiles":profiles}));
    }
    let mut out = json!({"profiles":profiles});
    for (key,sql) in [
      ("policies","SELECT * FROM policies WHERE profile_id=?1 ORDER BY version"),
      ("terms","SELECT * FROM terms WHERE profile_id=?1 ORDER BY start_date"),
      ("subjects","SELECT s.* FROM subjects s JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
      ("occurrences","SELECT o.* FROM occurrences o JOIN subjects s ON s.id=o.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
      ("grades","SELECT g.* FROM grades g JOIN subjects s ON s.id=g.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
      ("records","SELECT * FROM records WHERE profile_id=?1 ORDER BY date")
    ] {out[key]=json!(rows(&c,sql,&profile)?);}
    Ok(out)
}
#[tauri::command]
pub fn create_profile(
    db: tauri::State<Database>,
    data: Value,
    policy: Policy,
) -> Result<String, String> {
    require(
        &data,
        &["name", "institution", "department", "degree", "timezone"],
    )?;
    policy::validate(&policy)?;
    let enrollment = data["enrollment"]
        .as_i64()
        .ok_or("Enrollment year required.")?;
    let graduation = data["graduation"]
        .as_i64()
        .ok_or("Graduation year required.")?;
    if graduation < enrollment || enrollment < 1900 || graduation > 2200 {
        return Err("Invalid years.".into());
    }
    let mut c = db.0.lock().map_err(err)?;
    let tx = c.transaction().map_err(err)?;
    let pid = id();
    tx.execute(
        "INSERT INTO profiles VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            pid,
            s(&data, "name"),
            s(&data, "institution"),
            s(&data, "department"),
            s(&data, "degree"),
            enrollment,
            graduation,
            s(&data, "timezone"),
            data["demo"].as_bool().unwrap_or(false)
        ],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT INTO policies(id,profile_id,version,name,body) VALUES(?1,?2,1,?3,?4)",
        params![
            id(),
            pid,
            "Institution policy",
            serde_json::to_string(&policy).map_err(err)?
        ],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(pid)
}
#[tauri::command]
pub fn save_policy(
    db: tauri::State<Database>,
    profile: String,
    name: String,
    policy: Policy,
) -> Result<String, String> {
    policy::validate(&policy)?;
    if name.trim().is_empty() {
        return Err("Policy name required.".into());
    }
    let mut c = db.0.lock().map_err(err)?;
    let tx = c.transaction().map_err(err)?;
    let version: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(version),0)+1 FROM policies WHERE profile_id=?1",
            [&profile],
            |r| r.get(0),
        )
        .map_err(err)?;
    let key = id();
    tx.execute(
        "INSERT INTO policies(id,profile_id,version,name,body) VALUES(?1,?2,?3,?4,?5)",
        params![
            key,
            profile,
            version,
            name,
            serde_json::to_string(&policy).map_err(err)?
        ],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(key)
}
#[tauri::command]
pub fn bind_policy(
    db: tauri::State<Database>,
    term: String,
    policy_id: String,
    confirmed: bool,
) -> Result<(), String> {
    if !confirmed {
        return Err("Historical recalculation requires confirmation.".into());
    }
    let c = db.0.lock().map_err(err)?;
    let body: String = c
        .query_row("SELECT body FROM policies WHERE id=?1", [&policy_id], |r| {
            r.get(0)
        })
        .map_err(err)?;
    let policy: Policy = serde_json::from_str(&body).map_err(err)?;
    let mut q = c
        .prepare(
            "SELECT g.grade FROM grades g JOIN subjects s ON s.id=g.subject_id WHERE s.term_id=?1",
        )
        .map_err(err)?;
    let grades = q
        .query_map([&term], |r| r.get::<_, String>(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    if grades
        .iter()
        .any(|grade| !policy.grading.bands.iter().any(|b| &b.label == grade))
    {
        return Err("Existing grades are absent from this policy. Update the grade table before recalculating.".into());
    }
    let n=c.execute("UPDATE terms SET policy_id=?1 WHERE id=?2 AND profile_id=(SELECT profile_id FROM policies WHERE id=?1)",params![policy_id,term]).map_err(err)?;
    if n == 0 {
        return Err("Policy and semester must belong to the same profile.".into());
    }
    Ok(())
}
#[tauri::command]
pub fn save_item(db: tauri::State<Database>, kind: String, data: Value) -> Result<String, String> {
    let c = db.0.lock().map_err(err)?;
    let key = if s(&data, "id").is_empty() {
        id()
    } else {
        s(&data, "id")
    };
    match kind.as_str() {
        "term" => {
            require(
                &data,
                &[
                    "profile_id",
                    "policy_id",
                    "name",
                    "academic_year",
                    "start_date",
                    "end_date",
                ],
            )?;
            let start = s(&data, "start_date");
            let end = s(&data, "end_date");
            if !date(&start) || !date(&end) || start > end {
                return Err("Invalid semester dates.".into());
            }
            let owns: bool = c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM policies WHERE id=?1 AND profile_id=?2)",
                    params![s(&data, "policy_id"), s(&data, "profile_id")],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if !owns {
                return Err("Policy belongs to a different profile.".into());
            }
            // Existing terms keep their policy until the explicit confirmation command is used.
            c.execute("INSERT INTO terms(id,profile_id,policy_id,name,academic_year,start_date,end_date,archived,schedule_complete) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO UPDATE SET name=excluded.name,academic_year=excluded.academic_year,start_date=excluded.start_date,end_date=excluded.end_date,archived=excluded.archived,schedule_complete=excluded.schedule_complete",
        params![key,s(&data,"profile_id"),s(&data,"policy_id"),s(&data,"name"),s(&data,"academic_year"),start,end,data["archived"].as_bool().unwrap_or(false),data["schedule_complete"].as_bool().unwrap_or(false)]).map_err(err)?;
        }
        "subject" => {
            require(&data, &["term_id", "name", "code", "kind"])?;
            let credits = n(&data, "credits");
            let threshold = data["threshold"].as_f64();
            if !credits.is_finite()
                || credits < 0.0
                || threshold.is_some_and(|x| !(0.0..=100.0).contains(&x))
            {
                return Err("Invalid credits or threshold.".into());
            }
            c.execute("INSERT INTO subjects VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(id) DO UPDATE SET name=excluded.name,code=excluded.code,credits=excluded.credits,kind=excluded.kind,instructor=excluded.instructor,threshold=excluded.threshold",
        params![key,s(&data,"term_id"),s(&data,"name"),s(&data,"code"),credits,s(&data,"kind"),s(&data,"instructor"),threshold]).map_err(err)?;
        }
        "occurrence" => {
            require(
                &data,
                &["subject_id", "occurrence_key", "date", "kind", "status"],
            )?;
            if !date(&s(&data, "date"))
                || !matches!(
                    s(&data, "status").as_str(),
                    "present" | "absent" | "excused" | "cancelled" | "unrecorded"
                )
                || !matches!(
                    s(&data, "kind").as_str(),
                    "lecture" | "lab" | "tutorial" | "other"
                )
            {
                return Err("Invalid class occurrence.".into());
            }
            c.execute("INSERT INTO occurrences VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET date=excluded.date,time=excluded.time,kind=excluded.kind,status=excluded.status",
          params![key,s(&data,"subject_id"),s(&data,"occurrence_key"),s(&data,"date"),s(&data,"time"),s(&data,"kind"),s(&data,"status")]).map_err(err)?;
        }
        "grade" => {
            require(&data, &["subject_id", "grade", "source", "course_key"])?;
            let body:String=c.query_row("SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id JOIN subjects s ON s.term_id=t.id WHERE s.id=?1",[s(&data,"subject_id")],|r|r.get(0)).map_err(err)?;
            let policy: Policy = serde_json::from_str(&body).map_err(err)?;
            if !policy
                .grading
                .bands
                .iter()
                .any(|b| b.label == s(&data, "grade"))
            {
                return Err("Grade is not in the semester policy.".into());
            }
            c.execute("INSERT INTO grades VALUES(?1,?2,?3,?4,?5) ON CONFLICT(subject_id,source) DO UPDATE SET grade=excluded.grade,course_key=excluded.course_key",
          params![key,s(&data,"subject_id"),s(&data,"grade"),s(&data,"source"),s(&data,"course_key")]).map_err(err)?;
        }
        "record" => {
            require(&data, &["profile_id", "kind", "title", "date"])?;
            if !date(&s(&data, "date"))
                || !matches!(
                    s(&data, "kind").as_str(),
                    "assignment"
                        | "exam"
                        | "study"
                        | "topic"
                        | "resource"
                        | "pyq"
                        | "flashcard"
                        | "lab"
                        | "goal"
                        | "note"
                        | "reminder"
                        | "event"
                )
            {
                return Err("Invalid academic record.".into());
            }
            let opt = |k: &str| {
                let v = s(&data, k);
                if v.is_empty() {
                    None
                } else {
                    Some(v)
                }
            };
            c.execute("INSERT INTO records VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(id) DO UPDATE SET title=excluded.title,body=excluded.body,date=excluded.date",
          params![key,s(&data,"profile_id"),opt("term_id"),opt("subject_id"),s(&data,"kind"),s(&data,"title"),data["body"].to_string(),s(&data,"date")]).map_err(err)?;
        }
        _ => return Err("Unknown record type.".into()),
    }
    Ok(key)
}
