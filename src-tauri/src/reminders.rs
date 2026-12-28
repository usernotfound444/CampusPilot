use crate::policy::{self, Policy};
use crate::{
    features::{error, parse_date, parse_time},
    store::Database,
};
use chrono::{DateTime, Duration, LocalResult, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

fn task_name() -> String {
    if let Some(path) = std::env::var_os("CAMPUSPILOT_DATA_DIR") {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hash);
        return format!("CampusPilot QA {:x}", hash.finish());
    }
    format!(
        "CampusPilot Reminders {}",
        std::env::var("USERNAME").unwrap_or_else(|_| "User".into())
    )
}
#[cfg(windows)]
fn task(args: &[&str]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks.exe")
        .args(args)
        .creation_flags(0x08000000)
        .output()
        .map_err(error)
}
#[cfg(not(windows))]
fn task(_: &[&str]) -> Result<std::process::Output, String> {
    Err("Windows Task Scheduler is required.".into())
}
#[tauri::command]
pub fn scheduler_status(
    db: tauri::State<Database>,
    profile: Option<String>,
) -> Result<Value, String> {
    let c = db.0.lock().map_err(error)?;
    let last: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key='worker_last_run'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let registered = task(&["/Query", "/TN", &task_name()])
        .map(|o| o.status.success())
        .unwrap_or(false);
    let auto: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key=?1",
            [format!("auto:{}", profile.unwrap_or_default())],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let auto: Value = auto
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!({}));
    let warning: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key='worker_warning'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let failure: Option<String> = c
        .query_row(
            "SELECT value FROM app_settings WHERE key='worker_error'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    Ok(
        json!({"registered":registered,"lastRun":last,"automatic":auto,"taskName":task_name(),"warning":warning,"error":failure}),
    )
}
#[tauri::command]
pub fn set_automatic(
    db: tauri::State<Database>,
    profile: String,
    classes: bool,
    attendance: bool,
    lead: u32,
) -> Result<(), String> {
    if lead > 1440 {
        return Err("Reminder lead must be at most 24 hours.".into());
    }
    let c = db.0.lock().map_err(error)?;
    let exists: bool = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM profiles WHERE id=?1)",
            [&profile],
            |r| r.get(0),
        )
        .map_err(error)?;
    if !exists {
        return Err("Unknown profile.".into());
    }
    c.execute("INSERT INTO app_settings VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("auto:{profile}"),json!({"classes":classes,"attendance":attendance,"lead":lead}).to_string()]).map_err(error)?;
    Ok(())
}
#[tauri::command]
pub fn set_scheduler(enabled: bool) -> Result<(), String> {
    let name = task_name();
    let output = if enabled {
        let exe = std::env::current_exe().map_err(error)?;
        let mut action = format!("\"{}\" --reminder-worker", exe.display());
        if let Some(path) = std::env::var_os("CAMPUSPILOT_DATA_DIR") {
            let path = std::path::PathBuf::from(path);
            if !path.is_absolute() || path.to_string_lossy().contains('"') {
                return Err("Invalid test data directory.".into());
            }
            action.push_str(&format!(" --data-dir \"{}\"", path.display()));
        }
        task(&[
            "/Create", "/TN", &name, "/SC", "MINUTE", "/MO", "1", "/TR", &action, "/IT", "/F",
        ])?
    } else {
        task(&["/Delete", "/TN", &name, "/F"])?
    };
    if output.status.success() {
        Ok(())
    } else {
        Err("Task Scheduler could not change the reminder task. Check Windows permissions.".into())
    }
}
#[cfg(any(windows, test))]
fn toast_xml(title: &str, body: &str) -> String {
    fn escape(text: &str) -> String {
        let mut out = String::new();
        for ch in text.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '\t'
                | '\n'
                | '\r'
                | '\u{20}'..='\u{d7ff}'
                | '\u{e000}'..='\u{fffd}'
                | '\u{10000}'..='\u{10ffff}' => out.push(ch),
                _ => {}
            }
        }
        out
    }
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title), escape(body)
    )
}
#[cfg(windows)]
fn notify(title: &str, body: &str) -> Result<(), String> {
    use windows::{
        core::HSTRING,
        Data::Xml::Dom::XmlDocument,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::Notifications::{ToastNotification, ToastNotificationManager},
    };
    struct Apartment(bool);
    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe { RoUninitialize() };
            }
        }
    }
    let initialized = match unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
        Ok(()) => true,
        Err(e) if e.code().0 as u32 == 0x80010106 => false,
        Err(e) => return Err(error(e)),
    };
    let _apartment = Apartment(initialized);
    let xml = XmlDocument::new().map_err(error)?;
    xml.LoadXml(&HSTRING::from(toast_xml(title, body)))
        .map_err(error)?;
    let toast = ToastNotification::CreateToastNotification(&xml).map_err(error)?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
        "com.campuspilot.desktop",
    ))
    .map_err(error)?;
    notifier.Show(&toast).map_err(error)?;
    std::thread::sleep(std::time::Duration::from_millis(10));
    Ok(())
}
#[cfg(not(windows))]
fn notify(_: &str, _: &str) -> Result<(), String> {
    Err("Native notifications require Windows.".into())
}
#[tauri::command]
pub fn test_notification() -> Result<(), String> {
    notify("CampusPilot", "Your test reminder is ready.")
}
pub fn local_due(day: NaiveDate, time: &str, tz: Tz) -> Result<DateTime<Utc>, String> {
    let mut local = day.and_time(parse_time(time)?);
    for _ in 0..=180 {
        match tz.from_local_datetime(&local) {
            LocalResult::Single(d) => return Ok(d.with_timezone(&Utc)),
            LocalResult::Ambiguous(a, b) => return Ok(a.min(b).with_timezone(&Utc)),
            LocalResult::None => local += Duration::minutes(1),
        }
    }
    Err("Unable to resolve local reminder time.".into())
}
pub fn due_dates(
    day: NaiveDate,
    time: &str,
    tz: Tz,
    repeat: &str,
    now: DateTime<Utc>,
) -> Result<Vec<DateTime<Utc>>, String> {
    let today = now.with_timezone(&tz).date_naive();
    let step = match repeat {
        "once" | "" => 0,
        "daily" => 1,
        "weekly" => 7,
        "fortnightly" => 14,
        _ => return Err("Invalid reminder recurrence.".into()),
    };
    let mut dates = Vec::new();
    if step == 0 {
        let d = local_due(day, time, tz)?;
        if d <= now {
            dates.push(d)
        }
        return Ok(dates);
    }
    // Only materialize recent occurrences. Older repetitions are not delivered on restart.
    let diff = (today - day).num_days();
    let first = (diff - 2).max(0) / step * step;
    let mut d = day
        .checked_add_signed(Duration::days(first))
        .ok_or("Date out of range.")?;
    while d <= today {
        let stamp = local_due(d, time, tz)?;
        if stamp <= now {
            dates.push(stamp)
        }
        d = d
            .checked_add_signed(Duration::days(step))
            .ok_or("Date out of range.")?;
    }
    Ok(dates)
}
pub fn materialize(c: &Connection, now: DateTime<Utc>) -> Result<(), String> {
    c.execute("DELETE FROM app_settings WHERE key='worker_warning'", [])
        .map_err(error)?;
    let mut skipped = 0_u32;
    let mut q=c.prepare("SELECT r.id,r.date,r.body,p.timezone,r.kind FROM records r JOIN profiles p ON p.id=r.profile_id WHERE r.kind IN ('reminder','assignment','exam','lab','study','flashcard','event')").map_err(error)?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(error)?;
    for row in rows {
        let (id, day, body, zone, kind) = row.map_err(error)?;
        let b: Value = serde_json::from_str(&body).unwrap_or(json!({}));
        if b["enabled"].as_bool() == Some(false)
            || b["status"] == "completed"
            || b["status"] == "cancelled"
            || (kind != "reminder" && b["notify"].as_bool() != Some(true))
        {
            continue;
        }
        let date = if kind == "flashcard" {
            b["next_review"].as_str().unwrap_or(&day)
        } else {
            &day
        };
        let tz: Tz = zone.parse().map_err(|_| "Invalid profile time zone.")?;
        let time = b["time"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or("09:00");
        let repeat = b["repeat"].as_str().unwrap_or("once");
        let dates = parse_date(date).and_then(|day| due_dates(day, time, tz, repeat, now));
        let Ok(dates) = dates else {
            skipped += 1;
            continue;
        };
        for due in dates {
            if kind == "event" && b["parent"].is_null() {
                let local_day = due.with_timezone(&tz).date_naive().to_string();
                let overridden: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM records WHERE kind='event' AND json_extract(body,'$.parent')=?1 AND json_extract(body,'$.original_date')=?2)",
                    params![id,local_day], |r| r.get(0)).map_err(error)?;
                if overridden {
                    continue;
                }
            }
            let stamp = due.to_rfc3339();
            let key = format!("{id}|{stamp}");
            let state = if now - due > Duration::hours(24) {
                "missed"
            } else {
                "pending"
            };
            c.execute("INSERT OR IGNORE INTO reminder_delivery(id,record_id,due,state) VALUES(?1,?2,?3,?4)",params![key,id,stamp,state]).map_err(error)?;
        }
    }
    if skipped > 0 {
        c.execute("INSERT INTO app_settings VALUES('worker_warning',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [format!("{skipped} reminder records had invalid dates or times and were skipped.")]).map_err(error)?;
    }
    Ok(())
}
fn attendance_alert(
    c: &Connection,
    profile: &str,
    term: &str,
    subject: Option<&str>,
    label: &str,
    key: &str,
    day: &str,
    version: i64,
    policy: &policy::AttendancePolicy,
    threshold: f64,
    statuses: &[String],
) -> Result<(), String> {
    let (present, total) = policy::counts(statuses, &policy.excused);
    if total == 0 || present as f64 * 100.0 >= threshold * total as f64 {
        return Ok(());
    }
    let id = format!("auto-attendance|{key}|{day}|{version}");
    let body = json!({"generated":"attendance","enabled":true,"time":"09:00",
        "description":format!("{:.1}% attendance, policy v{version}",present as f64*100.0/total as f64),"repeat":"once"});
    c.execute("INSERT INTO records VALUES(?1,?2,?3,?4,'reminder',?5,?6,?7) ON CONFLICT(id) DO UPDATE SET body=excluded.body",
        params![id,profile,term,subject,format!("Attendance · {label}"),body.to_string(),day]).map_err(error)?;
    Ok(())
}
fn automatic(c: &Connection, now: DateTime<Utc>) -> Result<(), String> {
    c.execute("UPDATE records SET body=json_set(body,'$.enabled',0) WHERE kind='reminder' AND json_extract(body,'$.generated') IN ('class','attendance')",[]).map_err(error)?;
    let mut q = c
        .prepare("SELECT id,timezone FROM profiles")
        .map_err(error)?;
    let profiles = q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    for (profile, zone) in profiles {
        let tz: Tz = zone.parse().map_err(|_| "Invalid profile time zone.")?;
        let settings: Option<String> = c
            .query_row(
                "SELECT value FROM app_settings WHERE key=?1",
                [format!("auto:{profile}")],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        let a: Value = settings
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(json!({}));
        if a["classes"] == true {
            let lead = a["lead"].as_i64().unwrap_or(15).clamp(0, 1440);
            let mut q=c.prepare("SELECT o.id,o.date,o.time,s.id,s.name,t.id FROM occurrences o JOIN subjects s ON s.id=o.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1 AND o.status!='cancelled' AND o.date BETWEEN ?2 AND ?3").map_err(error)?;
            let day = now.with_timezone(&tz).date_naive();
            let rows = q
                .query_map(
                    params![
                        profile,
                        (day - Duration::days(1)).to_string(),
                        (day + Duration::days(2)).to_string()
                    ],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, String>(4)?,
                            r.get::<_, String>(5)?,
                        ))
                    },
                )
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            for (oid, date, time, subject, name, term) in rows {
                let due = local_due(parse_date(&date)?, &time, tz)? - Duration::minutes(lead);
                if due < now - Duration::hours(24) || due > now + Duration::days(2) {
                    continue;
                }
                let local = due.with_timezone(&tz);
                let body = json!({"generated":"class","enabled":true,"time":local.format("%H:%M").to_string(),"description":format!("{name} begins at {time}"),"repeat":"once"});
                let id = format!("auto-class|{oid}|{}", due.timestamp());
                c.execute("INSERT INTO records VALUES(?1,?2,?3,?4,'reminder',?5,?6,?7) ON CONFLICT(id) DO UPDATE SET body=excluded.body",params![id,profile,term,subject,format!("Class · {name}"),body.to_string(),local.date_naive().to_string()]).map_err(error)?;
            }
        }
        if a["attendance"] == true {
            let day = now.with_timezone(&tz).date_naive().to_string();
            let mut q=c.prepare("SELECT s.id,s.name,s.threshold,t.id,p.body,p.version FROM subjects s JOIN terms t ON t.id=s.term_id JOIN policies p ON p.id=t.policy_id WHERE t.profile_id=?1 AND t.archived=0 AND t.start_date<=?2 AND t.end_date>=?2").map_err(error)?;
            let rows = q
                .query_map(params![profile, day], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<f64>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                })
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            for (subject, name, over, term, body, version) in rows {
                let p: Policy = serde_json::from_str(&body).map_err(error)?;
                let mut q = c
                    .prepare("SELECT kind,status FROM occurrences WHERE subject_id=?1")
                    .map_err(error)?;
                let occurrences = q
                    .query_map([&subject], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(error)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(error)?;
                let statuses: Vec<String> = occurrences.iter().map(|x| x.1.clone()).collect();
                if let Some(required) = policy::subject_threshold(&p.attendance, over) {
                    attendance_alert(
                        c,
                        &profile,
                        &term,
                        Some(&subject),
                        &name,
                        &subject,
                        &day,
                        version,
                        &p.attendance,
                        p.attendance.warning_threshold.unwrap_or(required),
                        &statuses,
                    )?;
                }
                for (kind, threshold) in &p.attendance.type_thresholds {
                    let statuses: Vec<String> = occurrences
                        .iter()
                        .filter(|x| &x.0 == kind)
                        .map(|x| x.1.clone())
                        .collect();
                    attendance_alert(
                        c,
                        &profile,
                        &term,
                        Some(&subject),
                        &format!("{name} {kind}"),
                        &format!("{subject}|{kind}"),
                        &day,
                        version,
                        &p.attendance,
                        *threshold,
                        &statuses,
                    )?;
                }
            }
            let mut q=c.prepare("SELECT t.id,t.name,p.body,p.version FROM terms t JOIN policies p ON p.id=t.policy_id WHERE t.profile_id=?1 AND t.archived=0 AND t.start_date<=?2 AND t.end_date>=?2").map_err(error)?;
            let terms = q
                .query_map(params![profile, day], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            for (term, name, body, version) in terms {
                let p: Policy = serde_json::from_str(&body).map_err(error)?;
                if p.attendance.scope == "subject" {
                    continue;
                }
                let Some(required) = p.attendance.semester_threshold else {
                    continue;
                };
                let mut q=c.prepare("SELECT o.status FROM occurrences o JOIN subjects s ON s.id=o.subject_id WHERE s.term_id=?1").map_err(error)?;
                let statuses = q
                    .query_map([&term], |r| r.get::<_, String>(0))
                    .map_err(error)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(error)?;
                attendance_alert(
                    c,
                    &profile,
                    &term,
                    None,
                    &name,
                    &term,
                    &day,
                    version,
                    &p.attendance,
                    p.attendance.warning_threshold.unwrap_or(required),
                    &statuses,
                )?;
            }
        }
    }
    Ok(())
}
pub fn run(
    c: &Connection,
    now: DateTime<Utc>,
    mut send: impl FnMut(&str, &str) -> Result<(), String>,
) -> Result<(), String> {
    automatic(c, now)?;
    materialize(c, now)?;
    let stamp = now.to_rfc3339();
    // A short lease allows recovery after a worker crash and prevents concurrent delivery.
    let mut q=c.prepare("SELECT d.id,r.title,r.body FROM reminder_delivery d JOIN records r ON r.id=d.record_id WHERE (d.state='pending' OR (d.state='snoozed' AND d.snooze_until<=?1) OR (d.state='sending' AND d.lease_until<=?1)) AND d.due<=?1").map_err(error)?;
    let rows = q
        .query_map([&stamp], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    for (id, title, body) in rows {
        let b: Value = serde_json::from_str(&body).unwrap_or(json!({}));
        if b["enabled"].as_bool() == Some(false) || b["status"] == "completed" {
            continue;
        }
        let lease = (now + Duration::minutes(2)).to_rfc3339();
        let n=c.execute("UPDATE reminder_delivery SET state='sending',lease_until=?1 WHERE id=?2 AND (state='pending' OR (state='snoozed' AND snooze_until<=?3) OR (state='sending' AND lease_until<=?3))",params![lease,id,stamp]).map_err(error)?;
        if n == 0 {
            continue;
        }
        match send(
            &title,
            b["description"].as_str().unwrap_or("Academic reminder"),
        ) {
            Ok(()) => {
                c.execute("UPDATE reminder_delivery SET state='delivered',error=NULL,lease_until=NULL WHERE id=?1",[id]).map_err(error)?;
            }
            Err(e) => {
                c.execute("UPDATE reminder_delivery SET state='pending',error=?1,lease_until=NULL WHERE id=?2",params![e,id]).map_err(error)?;
            }
        }
    }
    c.execute("INSERT INTO app_settings VALUES('worker_last_run',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[stamp]).map_err(error)?;
    Ok(())
}
pub fn worker() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--data-dir") {
        let path = args.get(i + 1).ok_or("Missing data directory.")?;
        std::env::set_var("CAMPUSPILOT_DATA_DIR", path);
    }
    let path = crate::store::data_dir()?.join("campuspilot.db");
    if !path.exists() {
        return Ok(());
    }
    let mut c = Connection::open(path).map_err(error)?;
    c.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(error)?;
    c.execute_batch("PRAGMA foreign_keys=ON;").map_err(error)?;
    let notification = run(&c, Utc::now(), notify);
    let backup = crate::backup::scheduled(&mut c, Utc::now());
    let result = notification.and(backup);
    match &result {
        Ok(()) => {
            c.execute("DELETE FROM app_settings WHERE key='worker_error'", [])
                .map_err(error)?;
        }
        Err(e) => {
            c.execute("INSERT INTO app_settings VALUES('worker_error',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [e]).map_err(error)?;
        }
    }
    result
}
#[tauri::command]
pub fn delivery_action(
    db: tauri::State<Database>,
    id: String,
    action: String,
) -> Result<(), String> {
    let c = db.0.lock().map_err(error)?;
    match action.as_str() {
        "dismiss" => {
            c.execute(
                "UPDATE reminder_delivery SET state='dismissed',snooze_until=NULL WHERE id=?1",
                [id],
            )
            .map_err(error)?;
        }
        "snooze" => {
            let until = (Utc::now() + Duration::minutes(10)).to_rfc3339();
            c.execute(
                "UPDATE reminder_delivery SET state='snoozed',snooze_until=?1 WHERE id=?2",
                params![until, id],
            )
            .map_err(error)?;
        }
        _ => return Err("Unknown reminder action.".into()),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toast_text_is_valid_xml() {
        let xml = toast_xml("Math & physics", "<exam>\u{0} tomorrow");
        assert!(xml.contains("Math &amp; physics"));
        assert!(xml.contains("&lt;exam&gt; tomorrow"));
        assert!(!xml.contains('\0'));
    }
    #[test]
    fn automatic_alerts_use_subject_semester_and_type_policies() {
        let c = crate::test_support::fixture();
        c.execute(
            "INSERT INTO app_settings VALUES('auto:p','{\"attendance\":true}')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO occurrences VALUES('o','s','k','2026-01-05','09:00','lab','absent')",
            [],
        )
        .unwrap();
        let now = DateTime::parse_from_rfc3339("2026-01-05T04:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        automatic(&c, now).unwrap();
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM records WHERE kind='reminder'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            3
        );
        automatic(&c, now).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM records WHERE kind='reminder' AND json_extract(body,'$.enabled')=1",[],|r|r.get::<_,i64>(0)).unwrap(),3);
    }
    #[test]
    fn semester_only_alert_does_not_create_subject_alert() {
        let c = crate::test_support::fixture();
        c.execute("UPDATE policies SET body=json_set(body,'$.attendance.scope','semester','$.attendance.typeThresholds',json('{}'))",[]).unwrap();
        c.execute(
            "INSERT INTO app_settings VALUES('auto:p','{\"attendance\":true}')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO subjects VALUES('s2','t','Physics','P1',2,'theory','',NULL)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO occurrences VALUES('o','s2','k','2026-01-05','09:00','lecture','absent')",
            [],
        )
        .unwrap();
        let now = DateTime::parse_from_rfc3339("2026-01-05T04:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        automatic(&c, now).unwrap();
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM records WHERE kind='reminder' AND subject_id IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM records WHERE kind='reminder' AND subject_id IS NOT NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }
    #[test]
    fn recurrence_and_zone() {
        let now = DateTime::parse_from_rfc3339("2026-01-07T05:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let d = parse_date("2026-01-05").unwrap();
        let dates = due_dates(d, "09:00", chrono_tz::Asia::Kolkata, "daily", now).unwrap();
        assert_eq!(dates.len(), 3);
        assert_eq!(dates[0].to_rfc3339(), "2026-01-05T03:30:00+00:00");
        assert_eq!(
            due_dates(d, "09:00", chrono_tz::Asia::Kolkata, "weekly", now)
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn dst_gap_and_fold() {
        let tz = chrono_tz::America::New_York;
        assert_eq!(
            local_due(parse_date("2026-03-08").unwrap(), "02:30", tz)
                .unwrap()
                .to_rfc3339(),
            "2026-03-08T07:00:00+00:00"
        );
        assert_eq!(
            local_due(parse_date("2026-11-01").unwrap(), "01:30", tz)
                .unwrap()
                .to_rfc3339(),
            "2026-11-01T05:30:00+00:00"
        );
    }
    #[test]
    fn duplicate_delivery_is_idempotent() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("schema.sql")).unwrap();
        c.execute_batch(include_str!("migration_2.sql")).unwrap();
        c.execute(
            "INSERT INTO profiles VALUES('p','N','I','D','G',2025,2027,'Asia/Kolkata',0)",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO records VALUES('r','p',NULL,NULL,'reminder','Test','{\"time\":\"09:00\"}','2026-01-05')",[]).unwrap();
        let now = DateTime::parse_from_rfc3339("2026-01-05T04:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut sent = 0;
        for _ in 0..2 {
            run(&c, now, |_, _| {
                sent += 1;
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(sent, 1);
    }
}
