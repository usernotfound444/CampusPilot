use crate::policy::{self, Policy};
use rusqlite::{params, types::ValueRef, Connection};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::Manager;
use uuid::Uuid;

pub struct Database(pub Mutex<Connection>);
#[tauri::command]
pub fn active_profile(db: tauri::State<Database>) -> Result<Option<String>, String> {
    use rusqlite::OptionalExtension;
    let c = db.0.lock().map_err(err)?;
    c.query_row("SELECT p.id FROM profiles p JOIN app_settings a ON a.value=p.id WHERE a.key='active_profile'", [], |r| r.get(0))
        .optional().map_err(err)
}
#[tauri::command]
pub fn select_profile(db: tauri::State<Database>, profile: Option<String>) -> Result<(), String> {
    let c = db.0.lock().map_err(err)?;
    if let Some(id) = profile {
        let exists: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM profiles WHERE id=?1)",
                [&id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if !exists {
            return Err("Unknown profile.".into());
        }
        c.execute("INSERT INTO app_settings VALUES('active_profile',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [id]).map_err(err)?;
    } else {
        c.execute("DELETE FROM app_settings WHERE key='active_profile'", [])
            .map_err(err)?;
    }
    Ok(())
}
pub fn data_dir() -> Result<std::path::PathBuf, String> {
    if let Some(path) = std::env::var_os("CAMPUSPILOT_DATA_DIR") {
        let path = std::path::PathBuf::from(path);
        if !path.is_absolute() {
            return Err("Data directory must be absolute.".into());
        }
        return Ok(path);
    }
    let base = std::env::var_os("APPDATA").ok_or("Application data directory unavailable.")?;
    Ok(std::path::PathBuf::from(base).join("com.campuspilot.desktop"))
}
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
    let dir = if std::env::var_os("CAMPUSPILOT_DATA_DIR").is_some() {
        data_dir()?
    } else {
        app.path().app_data_dir()?
    };
    std::fs::create_dir_all(&dir)?;
    let db_path = dir.join("campuspilot.db");
    let existing = db_path.exists();
    let c = Connection::open(&db_path)?;
    c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    c.execute_batch(include_str!("schema.sql"))?;
    let migrations = [
        (2, include_str!("migration_2.sql")),
        (3, include_str!("migration_3.sql")),
        (4, include_str!("migration_4.sql")),
    ];
    let current: i64 = c.query_row("SELECT COALESCE(MAX(version),0) FROM migrations", [], |r| {
        r.get(0)
    })?;
    if existing && current < 4 {
        let backup_dir = dir.join("backups");
        std::fs::create_dir_all(&backup_dir)?;
        let backup_path = backup_dir.join(format!("pre-migration-{}.db", Uuid::new_v4()));
        c.backup(rusqlite::DatabaseName::Main, backup_path, None)?;
    }
    for (version, sql) in migrations {
        if version <= current {
            continue;
        }
        c.execute_batch("BEGIN IMMEDIATE;")?;
        if let Err(e) = c.execute_batch(sql) {
            let _ = c.execute_batch("ROLLBACK;");
            return Err(e.into());
        }
        c.execute_batch("COMMIT;")?;
    }
    Ok(Database(Mutex::new(c)))
}
pub(crate) fn rows(c: &Connection, sql: &str, key: &str) -> Result<Vec<Value>, String> {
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
      ("records","SELECT * FROM records WHERE profile_id=?1 ORDER BY date"),
      ("rules","SELECT r.* FROM schedule_rules r JOIN terms t ON t.id=r.term_id WHERE t.profile_id=?1"),
      ("classDetails","SELECT d.* FROM class_details d JOIN occurrences o ON o.id=d.occurrence_id JOIN subjects s ON s.id=o.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
      ("revisions","SELECT v.* FROM revision_log v JOIN records r ON r.id=v.card_id WHERE r.profile_id=?1"),
      ("deliveries","SELECT d.* FROM reminder_delivery d JOIN records r ON r.id=d.record_id WHERE r.profile_id=?1"),
      ("attachments","SELECT a.* FROM attachments a JOIN records r ON r.id=a.record_id WHERE r.profile_id=?1")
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
    if s(&data, "timezone").parse::<chrono_tz::Tz>().is_err() {
        return Err("Select a valid IANA time zone.".into());
    }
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
            use rusqlite::OptionalExtension;
            let old_policy: Option<String> = c
                .query_row("SELECT policy_id FROM terms WHERE id=?1", [&key], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(err)?;
            if old_policy
                .as_ref()
                .is_some_and(|old| old != &s(&data, "policy_id"))
            {
                return Err(
                    "Use Apply to semester and confirm recalculation to change its policy.".into(),
                );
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
                || !matches!(
                    s(&data, "kind").as_str(),
                    "theory"
                        | "lab"
                        | "tutorial"
                        | "project"
                        | "elective"
                        | "workshop"
                        | "internship"
                )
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
            crate::features::parse_time(&s(&data, "time"))?;
            let duplicate:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM occurrences WHERE subject_id=?1 AND date=?2 AND time=?3 AND kind=?4 AND id<>?5)",params![s(&data,"subject_id"),s(&data,"date"),s(&data,"time"),s(&data,"kind"),key],|r|r.get(0)).map_err(err)?;
            if duplicate {
                return Err("This class occurrence already exists.".into());
            }
            c.execute("INSERT INTO occurrences VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET date=excluded.date,time=excluded.time,kind=excluded.kind,status=excluded.status",
          params![key,s(&data,"subject_id"),s(&data,"occurrence_key"),s(&data,"date"),s(&data,"time"),s(&data,"kind"),s(&data,"status")]).map_err(err)?;
            c.execute(
                "UPDATE class_details SET overridden=1 WHERE occurrence_id=?1",
                [&key],
            )
            .map_err(err)?;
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
                        | "assessment"
                        | "plan"
                        | "result"
                )
            {
                return Err("Invalid academic record.".into());
            }
            if s(&data, "kind") == "assessment" {
                let b = &data["body"];
                let max = b["maximum"].as_f64().unwrap_or(0.0);
                let weight = b["weight"].as_f64().unwrap_or(-1.0);
                let obtained = b["obtained"].as_f64();
                if s(&data, "subject_id").is_empty()
                    || max <= 0.0
                    || !(0.0..=100.0).contains(&weight)
                    || obtained.is_some_and(|x| x < 0.0 || x > max)
                {
                    return Err(
                        "Assessment requires a subject, valid marks and a weight from 0 to 100."
                            .into(),
                    );
                }
                let total:f64=c.query_row("SELECT COALESCE(SUM(CAST(json_extract(body,'$.weight') AS REAL)),0) FROM records WHERE subject_id=?1 AND kind='assessment' AND id<>?2",params![s(&data,"subject_id"),key],|r|r.get(0)).map_err(err)?;
                if total + weight > 100.000001 {
                    return Err("Assessment weights exceed 100%.".into());
                }
            }
            if s(&data, "kind") == "result" {
                let body:String=c.query_row("SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id WHERE t.id=?1",[s(&data,"term_id")],|r|r.get(0)).map_err(err)?;
                let p: Policy = serde_json::from_str(&body).map_err(err)?;
                let b = &data["body"];
                if ["sgpa", "cgpa"].iter().all(|k| b[*k].is_null())
                    || ["sgpa", "cgpa"].iter().any(|k| {
                        b[*k]
                            .as_f64()
                            .is_some_and(|x| x < 0.0 || x > p.grading.maximum)
                    })
                {
                    return Err("Enter official results within the semester's GPA scale.".into());
                }
            }
            let opt = |k: &str| {
                let v = s(&data, k);
                if v.is_empty() {
                    None
                } else {
                    Some(v)
                }
            };
            let valid: bool = c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM terms WHERE id=?1 AND profile_id=?2)",
                    params![s(&data, "term_id"), s(&data, "profile_id")],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if !s(&data, "term_id").is_empty() && !valid {
                return Err("Semester belongs to another profile.".into());
            }
            if !s(&data, "subject_id").is_empty() {
                let valid:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM subjects s JOIN terms t ON t.id=s.term_id WHERE s.id=?1 AND t.profile_id=?2 AND (?3='' OR t.id=?3))",params![s(&data,"subject_id"),s(&data,"profile_id"),s(&data,"term_id")],|r|r.get(0)).map_err(err)?;
                if !valid {
                    return Err("Subject belongs to another semester.".into());
                }
            }
            c.execute("DELETE FROM reminder_delivery WHERE record_id=?1 AND state IN ('pending','snoozed','sending')",[&key]).map_err(err)?;
            c.execute("INSERT INTO records VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(id) DO UPDATE SET title=excluded.title,body=excluded.body,date=excluded.date,subject_id=excluded.subject_id",
          params![key,s(&data,"profile_id"),opt("term_id"),opt("subject_id"),s(&data,"kind"),s(&data,"title"),data["body"].to_string(),s(&data,"date")]).map_err(err)?;
        }
        _ => return Err("Unknown record type.".into()),
    }
    Ok(key)
}
