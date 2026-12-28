use crate::{
    features::{error, parse_date, text, uid},
    policy::{self, Policy},
    store::{rows, Database},
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::HashMap;

fn export(c: &Connection, profile: &str) -> Result<Value, String> {
    #[cfg(test)]
    crate::test_support::trace("export begin");
    let mut v = json!({"version":2});
    for (key,sql) in [
  ("profiles","SELECT * FROM profiles WHERE id=?1"),
  ("policies","SELECT * FROM policies WHERE profile_id=?1"),
  ("terms","SELECT * FROM terms WHERE profile_id=?1"),
  ("subjects","SELECT s.* FROM subjects s JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
  ("occurrences","SELECT o.* FROM occurrences o JOIN subjects s ON s.id=o.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
  ("grades","SELECT g.* FROM grades g JOIN subjects s ON s.id=g.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
  ("records","SELECT * FROM records WHERE profile_id=?1"),
  ("rules","SELECT r.* FROM schedule_rules r JOIN terms t ON t.id=r.term_id WHERE t.profile_id=?1"),
  ("classDetails","SELECT d.* FROM class_details d JOIN occurrences o ON o.id=d.occurrence_id JOIN subjects s ON s.id=o.subject_id JOIN terms t ON t.id=s.term_id WHERE t.profile_id=?1"),
  ("revisions","SELECT v.* FROM revision_log v JOIN records r ON r.id=v.card_id WHERE r.profile_id=?1"),
  ("deliveries","SELECT d.* FROM reminder_delivery d JOIN records r ON r.id=d.record_id WHERE r.profile_id=?1"),
  ("attachments","SELECT a.* FROM attachments a JOIN records r ON r.id=a.record_id WHERE r.profile_id=?1")
 ] {
     #[cfg(test)]
     crate::test_support::trace(key);
     v[key]=json!(rows(c,sql,profile)?);
 }
    #[cfg(test)]
    crate::test_support::trace("export rows ready");
    if v["profiles"].as_array().is_none_or(|x| x.len() != 1) {
        return Err("Profile not found.".into());
    }
    let mut files = serde_json::Map::new();
    if let Some(records) = v["records"].as_array_mut() {
        for r in records {
            let mut body: Value = serde_json::from_str(&text(r, "body")).map_err(error)?;
            if body["storage"] != "managed" {
                continue;
            }
            let path = std::path::PathBuf::from(text(&body, "path"))
                .canonicalize()
                .map_err(error)?;
            let root = crate::resources::managed_dir()?
                .canonicalize()
                .map_err(error)?;
            if !path.starts_with(&root) || !crate::resources::allowed(&path) {
                return Err("Managed resource path is invalid.".into());
            }
            if std::fs::metadata(&path).map_err(error)?.len() > 10_000_000 {
                return Err("Managed resource exceeds backup limit.".into());
            }
            let bytes = std::fs::read(&path).map_err(error)?;
            let hex = encode_hex(&bytes);
            files.insert(text(r,"id"),json!({"extension":path.extension().and_then(|s|s.to_str()).unwrap_or(""),"hex":hex}));
            body["path"] = json!("");
            r["body"] = json!(body.to_string());
        }
    }
    if let Some(attachments) = v["attachments"].as_array_mut() {
        for a in attachments {
            if text(a, "storage") != "managed" {
                continue;
            }
            let path = std::path::PathBuf::from(text(a, "path"))
                .canonicalize()
                .map_err(error)?;
            let root = crate::resources::managed_dir()?
                .canonicalize()
                .map_err(error)?;
            if !path.starts_with(root)
                || !crate::resources::allowed(&path)
                || std::fs::metadata(&path).map_err(error)?.len() > 10_000_000
            {
                return Err("Invalid managed attachment.".into());
            }
            let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
            files.insert(
                text(a, "id"),
                json!({"extension":ext,"hex":encode_hex(&std::fs::read(path).map_err(error)?)}),
            );
            a["path"] = json!("");
        }
    }
    v["managedFiles"] = Value::Object(files);
    if v.to_string().len() > 30_000_000 {
        return Err("Backup exceeds 30 MB. Export fewer managed files.".into());
    }
    Ok(v)
}
fn encode_hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(H[(b >> 4) as usize] as char);
        out.push(H[(b & 15) as usize] as char)
    }
    out
}
fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 || s.len() > 20_000_000 || !s.is_ascii() {
        return Err("Invalid managed file.".into());
    }
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| {
            let a = (p[0] as char)
                .to_digit(16)
                .ok_or("Invalid file encoding.")?;
            let b = (p[1] as char)
                .to_digit(16)
                .ok_or("Invalid file encoding.")?;
            Ok((a * 16 + b) as u8)
        })
        .collect()
}
#[cfg(windows)]
pub(crate) fn file_dialog(
    name: &str,
    ext: &str,
    open: bool,
) -> Result<Option<std::path::PathBuf>, String> {
    use std::{
        ffi::c_void,
        os::windows::ffi::{OsStrExt, OsStringExt},
    };
    #[repr(C)]
    struct Ofn {
        size: u32,
        owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom: *mut u16,
        custom_max: u32,
        index: u32,
        file: *mut u16,
        file_max: u32,
        file_title: *mut u16,
        title_max: u32,
        initial: *const u16,
        title: *const u16,
        flags: u32,
        offset: u16,
        extension: u16,
        def_ext: *const u16,
        data: isize,
        hook: *mut c_void,
        template: *const u16,
        reserved: *mut c_void,
        reserved2: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetSaveFileNameW(ofn: *mut Ofn) -> i32;
        fn GetOpenFileNameW(ofn: *mut Ofn) -> i32;
        fn CommDlgExtendedError() -> u32;
    }
    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(Some(0))
            .collect()
    }
    let mut file = vec![0u16; 32768];
    let initial = wide(name);
    file[..initial.len()].copy_from_slice(&initial);
    let filter = wide(
        &format!("{} files (*.{})\\0*.{}\\0", ext.to_uppercase(), ext, ext).replace("\\0", "\0"),
    );
    let extw = wide(ext);
    let title = wide("Save CampusPilot export");
    let mut ofn: Ofn = unsafe { std::mem::zeroed() };
    ofn.size = std::mem::size_of::<Ofn>() as u32;
    ofn.filter = filter.as_ptr();
    ofn.index = 1;
    ofn.file = file.as_mut_ptr();
    ofn.file_max = file.len() as u32;
    ofn.title = title.as_ptr();
    ofn.def_ext = extw.as_ptr();
    ofn.flags = if open {
        0x00001000 | 0x00000800 | 0x00080000
    } else {
        0x00000002 | 0x00000800 | 0x00080000
    };
    let result = unsafe {
        if open {
            GetOpenFileNameW(&mut ofn)
        } else {
            GetSaveFileNameW(&mut ofn)
        }
    };
    if result == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!("Save dialog failed ({code})."))
        };
    }
    let len = file.iter().position(|x| *x == 0).unwrap_or(file.len());
    Ok(Some(std::ffi::OsString::from_wide(&file[..len]).into()))
}
#[cfg(not(windows))]
pub(crate) fn file_dialog(_: &str, _: &str, _: bool) -> Result<Option<std::path::PathBuf>, String> {
    Err("Windows file dialog required.".into())
}
fn write_export(name: &str, ext: &str, data: &str) -> Result<bool, String> {
    if let Some(path) = file_dialog(name, ext, false)? {
        std::fs::write(path, data).map_err(error)?;
        Ok(true)
    } else {
        Ok(false)
    }
}
#[tauri::command]
pub fn export_backup(db: tauri::State<Database>, profile: String) -> Result<bool, String> {
    let v = {
        let c = db.0.lock().map_err(error)?;
        export(&c, &profile)?
    };
    write_export(
        "campuspilot-backup.json",
        "json",
        &serde_json::to_string_pretty(&v).map_err(error)?,
    )
}
#[tauri::command]
pub fn save_text(name: String, format: String, content: String) -> Result<bool, String> {
    if !matches!(format.as_str(), "csv" | "ics" | "txt" | "json" | "html")
        || name.contains(['\\', '/', ':'])
        || content.len() > 30_000_000
    {
        return Err("Invalid export.".into());
    }
    write_export(&name, &format, &content)
}
#[tauri::command]
pub fn backup_status(db: tauri::State<Database>) -> Result<Value, String> {
    let c = db.0.lock().map_err(error)?;
    let get = |key: &str| -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        c.query_row("SELECT value FROM app_settings WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(error)
    };
    Ok(
        json!({"frequency":get("backup_frequency")?.unwrap_or_else(||"off".into()),"last":get("backup_last")?,"error":get("backup_error")?}),
    )
}
#[tauri::command]
pub fn set_backup_frequency(db: tauri::State<Database>, frequency: String) -> Result<(), String> {
    if !matches!(frequency.as_str(), "off" | "daily" | "weekly") {
        return Err("Invalid backup frequency.".into());
    }
    let c = db.0.lock().map_err(error)?;
    c.execute("INSERT INTO app_settings VALUES('backup_frequency',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[frequency]).map_err(error)?;
    Ok(())
}
pub fn scheduled(c: &mut Connection, now: chrono::DateTime<chrono::Utc>) -> Result<(), String> {
    use rusqlite::OptionalExtension;
    let get = |key: &str| -> Result<Option<String>, String> {
        c.query_row("SELECT value FROM app_settings WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()
        .map_err(error)
    };
    let days = match get("backup_frequency")?.as_deref() {
        Some("daily") => 1,
        Some("weekly") => 7,
        _ => return Ok(()),
    };
    if get("backup_last")?
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
        .is_some_and(|d| now.signed_duration_since(d).num_days() < days)
    {
        return Ok(());
    }
    let result = (|| -> Result<(), String> {
        let dir = crate::store::data_dir()?.join("backups");
        std::fs::create_dir_all(&dir).map_err(error)?;
        let profiles = {
            let mut q = c.prepare("SELECT id FROM profiles").map_err(error)?;
            let v = q
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            v
        };
        for profile in profiles {
            let data = export(c, &profile)?;
            let tx = c.transaction().map_err(error)?;
            import(&tx, &data, false, &mut Vec::new())?;
            tx.rollback().map_err(error)?;
            let path = dir.join(format!("{}-{}.json", now.format("%Y%m%dT%H%M%SZ"), uid()));
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(error)?;
            file.write_all(
                serde_json::to_string_pretty(&data)
                    .map_err(error)?
                    .as_bytes(),
            )
            .map_err(error)?;
            file.sync_all().map_err(error)?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            c.execute("INSERT INTO app_settings VALUES('backup_last',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[now.to_rfc3339()]).map_err(error)?;
            c.execute("DELETE FROM app_settings WHERE key='backup_error'", [])
                .map_err(error)?;
            Ok(())
        }
        Err(e) => {
            c.execute("INSERT INTO app_settings VALUES('backup_error',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[&e]).map_err(error)?;
            Err(e)
        }
    }
}
fn array<'a>(v: &'a Value, k: &str) -> Result<&'a Vec<Value>, String> {
    v[k].as_array().ok_or_else(|| format!("Missing {k} array."))
}
fn import(
    c: &Connection,
    v: &Value,
    persist_files: bool,
    created: &mut Vec<std::path::PathBuf>,
) -> Result<String, String> {
    #[cfg(test)]
    crate::test_support::trace("import begin");
    if !matches!(v["version"].as_i64(), Some(1 | 2)) || v.to_string().len() > 30_000_000 {
        return Err("Unsupported or oversized backup.".into());
    }
    let profiles = array(v, "profiles")?;
    if profiles.len() != 1 {
        return Err("Backup must contain one profile.".into());
    }
    let p = &profiles[0];
    #[cfg(test)]
    crate::test_support::trace("import profile");
    let pid = uid();
    #[cfg(test)]
    crate::test_support::trace("import id ready");
    for k in ["name", "institution", "department", "degree", "timezone"] {
        if text(p, k).is_empty() {
            return Err(format!("Missing profile {k}."));
        }
    }
    if text(p, "timezone").parse::<chrono_tz::Tz>().is_err() {
        return Err("Invalid profile timezone.".into());
    }
    #[cfg(test)]
    crate::test_support::trace("import timezone ready");
    c.execute(
        "INSERT INTO profiles VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            pid,
            text(p, "name"),
            text(p, "institution"),
            text(p, "department"),
            text(p, "degree"),
            p["enrollment"].as_i64().ok_or("Invalid enrollment.")?,
            p["graduation"].as_i64().ok_or("Invalid graduation.")?,
            text(p, "timezone"),
            p["demo"].as_i64().unwrap_or(0)
        ],
    )
    .map_err(error)?;
    let mut ids = HashMap::new();
    for table in [
        "policies",
        "terms",
        "subjects",
        "occurrences",
        "grades",
        "records",
        "rules",
        "revisions",
        "deliveries",
        "attachments",
    ] {
        if let Some(a) = v[table].as_array() {
            for x in a {
                let old = text(x, "id");
                if old.is_empty() || ids.insert(old, uid()).is_some() {
                    return Err("Duplicate or missing backup identity.".into());
                }
            }
        }
    }
    let map = |x: &Value, k: &str| -> Result<String, String> {
        ids.get(&text(x, k))
            .cloned()
            .ok_or_else(|| format!("Invalid reference {k}."))
    };
    let optional = |x: &Value, k: &str| -> Result<Option<String>, String> {
        if x[k].is_null() || text(x, k).is_empty() {
            Ok(None)
        } else {
            map(x, k).map(Some)
        }
    };
    for x in array(v, "policies")? {
        let p: Policy = serde_json::from_str(&text(x, "body")).map_err(error)?;
        policy::validate(&p)?;
        c.execute(
            "INSERT INTO policies(id,profile_id,version,name,body) VALUES(?1,?2,?3,?4,?5)",
            params![
                map(x, "id")?,
                pid,
                x["version"].as_i64().ok_or("Invalid policy version.")?,
                text(x, "name"),
                serde_json::to_string(&p).map_err(error)?
            ],
        )
        .map_err(error)?;
    }
    for x in array(v, "terms")? {
        let start = text(x, "start_date");
        let end = text(x, "end_date");
        if parse_date(&start)? > parse_date(&end)? {
            return Err("Invalid term dates.".into());
        }
        c.execute(
            "INSERT INTO terms VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                map(x, "id")?,
                pid,
                map(x, "policy_id")?,
                text(x, "name"),
                text(x, "academic_year"),
                start,
                end,
                x["archived"].as_i64().unwrap_or(0),
                x["schedule_complete"].as_i64().unwrap_or(0)
            ],
        )
        .map_err(error)?;
    }
    for x in array(v, "subjects")? {
        let credits = x["credits"].as_f64().ok_or("Invalid credits.")?;
        if credits < 0.0 {
            return Err("Invalid credits.".into());
        }
        c.execute(
            "INSERT INTO subjects VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                map(x, "id")?,
                map(x, "term_id")?,
                text(x, "name"),
                text(x, "code"),
                credits,
                text(x, "kind"),
                text(x, "instructor"),
                x["threshold"].as_f64()
            ],
        )
        .map_err(error)?;
    }
    for x in array(v, "occurrences")? {
        parse_date(&text(x, "date"))?;
        c.execute(
            "INSERT INTO occurrences VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                map(x, "id")?,
                map(x, "subject_id")?,
                text(x, "occurrence_key"),
                text(x, "date"),
                text(x, "time"),
                text(x, "kind"),
                text(x, "status")
            ],
        )
        .map_err(error)?;
    }
    for x in array(v, "grades")? {
        let label = text(x, "grade");
        let body:String=c.query_row("SELECT p.body FROM policies p JOIN terms t ON t.policy_id=p.id JOIN subjects s ON s.term_id=t.id WHERE s.id=?1",[map(x,"subject_id")?],|r|r.get(0)).map_err(error)?;
        let policy: Policy = serde_json::from_str(&body).map_err(error)?;
        if !policy.grading.bands.iter().any(|b| b.label == label) {
            return Err("Grade is absent from its policy.".into());
        }
        c.execute(
            "INSERT INTO grades VALUES(?1,?2,?3,?4,?5)",
            params![
                map(x, "id")?,
                map(x, "subject_id")?,
                label,
                text(x, "source"),
                text(x, "course_key")
            ],
        )
        .map_err(error)?;
    }
    for x in array(v, "records")? {
        parse_date(&text(x, "date"))?;
        let mut body: Value = serde_json::from_str(&text(x, "body")).map_err(error)?;
        if body["storage"] == "managed" {
            let f = &v["managedFiles"][text(x, "id")];
            let ext = text(f, "extension");
            if !ext.chars().all(|c| c.is_ascii_alphanumeric())
                || !crate::resources::allowed(std::path::Path::new(&format!("file.{ext}")))
            {
                return Err("Unsupported managed file extension.".into());
            }
            let bytes = decode_hex(&text(f, "hex"))?;
            if persist_files {
                use std::io::Write;
                let path = crate::resources::managed_dir()?.join(format!("{}.{}", uid(), ext));
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&path)
                    .map_err(error)?;
                created.push(path.clone());
                file.write_all(&bytes).map_err(error)?;
                body["path"] = json!(path.to_string_lossy());
            } else {
                body["path"] = json!("");
            }
        }
        let kind = text(x, "kind");
        if !matches!(
            kind.as_str(),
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
        ) {
            return Err("Invalid record kind.".into());
        }
        c.execute(
            "INSERT INTO records VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                map(x, "id")?,
                pid,
                optional(x, "term_id")?,
                optional(x, "subject_id")?,
                kind,
                text(x, "title"),
                body.to_string(),
                text(x, "date")
            ],
        )
        .map_err(error)?;
    }
    if let Some(a) = v["rules"].as_array() {
        for x in a {
            let mut body: Value = serde_json::from_str(&text(x, "body")).map_err(error)?;
            let id = map(x, "id")?;
            let term = map(x, "term_id")?;
            let subject = map(x, "subject_id")?;
            body["id"] = json!(id);
            body["termId"] = json!(term);
            body["subjectId"] = json!(subject);
            c.execute(
                "INSERT INTO schedule_rules VALUES(?1,?2,?3,?4)",
                params![id, term, subject, body.to_string()],
            )
            .map_err(error)?;
        }
    }
    if let Some(a) = v["classDetails"].as_array() {
        for x in a {
            c.execute(
                "INSERT INTO class_details(occurrence_id,rule_id,duration,room,overridden) VALUES(?1,?2,?3,?4,?5)",
                params![
                    map(x, "occurrence_id")?,
                    optional(x, "rule_id")?,
                    x["duration"].as_i64().unwrap_or(60),
                    text(x, "room"), x["overridden"].as_i64().unwrap_or(0)
                ],
            )
            .map_err(error)?;
        }
    }
    if let Some(a) = v["revisions"].as_array() {
        for x in a {
            c.execute(
                "INSERT INTO revision_log VALUES(?1,?2,?3,?4,?5)",
                params![
                    map(x, "id")?,
                    map(x, "card_id")?,
                    text(x, "reviewed_at"),
                    text(x, "rating"),
                    text(x, "next_date")
                ],
            )
            .map_err(error)?;
        }
    }
    if let Some(a) = v["deliveries"].as_array() {
        for x in a {
            c.execute("INSERT INTO reminder_delivery(id,record_id,due,state) VALUES(?1,?2,?3,'dismissed')",params![uid(),map(x,"record_id")?,text(x,"due")]).map_err(error)?;
        }
    }
    if let Some(a) = v["attachments"].as_array() {
        for x in a {
            let storage = text(x, "storage");
            if !matches!(storage.as_str(), "managed" | "linked") {
                return Err("Invalid attachment storage.".into());
            }
            let path = if storage == "managed" {
                let f = &v["managedFiles"][text(x, "id")];
                let ext = text(f, "extension");
                if !ext.chars().all(|c| c.is_ascii_alphanumeric())
                    || !crate::resources::allowed(std::path::Path::new(&format!("file.{ext}")))
                {
                    return Err("Invalid attachment type.".into());
                }
                let bytes = decode_hex(&text(f, "hex"))?;
                if persist_files {
                    use std::io::Write;
                    let path = crate::resources::managed_dir()?.join(format!("{}.{}", uid(), ext));
                    let mut file = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .map_err(error)?;
                    created.push(path.clone());
                    file.write_all(&bytes).map_err(error)?;
                    path.to_string_lossy().into_owned()
                } else {
                    String::new()
                }
            } else {
                text(x, "path")
            };
            c.execute(
                "INSERT INTO attachments VALUES(?1,?2,?3,?4,?5)",
                params![
                    map(x, "id")?,
                    map(x, "record_id")?,
                    path,
                    storage,
                    text(x, "filename")
                ],
            )
            .map_err(error)?;
        }
    }
    Ok(pid)
}
#[tauri::command]
pub fn preview_backup(db: tauri::State<Database>, data: Value) -> Result<Value, String> {
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    import(&tx, &data, false, &mut Vec::new())?;
    tx.rollback().map_err(error)?;
    Ok(
        json!({"name":data["profiles"][0]["name"],"terms":data["terms"].as_array().map_or(0,Vec::len),"records":data["records"].as_array().map_or(0,Vec::len)}),
    )
}
#[tauri::command]
pub fn restore_backup(
    db: tauri::State<Database>,
    data: Value,
    confirmed: bool,
) -> Result<String, String> {
    if !confirmed {
        return Err("Restore confirmation required.".into());
    }
    let mut c = db.0.lock().map_err(error)?;
    let tx = c.transaction().map_err(error)?;
    let mut created = Vec::new();
    let result = import(&tx, &data, true, &mut created).and_then(|pid| {
        tx.commit().map_err(error)?;
        Ok(pid)
    });
    if result.is_err() {
        for p in created {
            let _ = std::fs::remove_file(p);
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_preserves_policy_and_records_without_replacing_original() {
        let mut c = crate::test_support::fixture();
        c.execute(
            "INSERT INTO occurrences VALUES('o','s','key','2026-01-05','09:00','lab','present')",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO grades VALUES('g','s','A','official','M1')", [])
            .unwrap();
        c.execute("INSERT INTO records VALUES('card','p','t','s','flashcard','Question','{\"answer\":\"Answer\"}','2026-01-05')", []).unwrap();
        c.execute(
            "INSERT INTO revision_log VALUES('rev','card','2026-01-05','good','2026-01-08')",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO attachments VALUES('att','card','C:\\synthetic.pdf','linked','synthetic.pdf')", []).unwrap();
        let data = export(&c, "p").unwrap();
        let tx = c.transaction().unwrap();
        let restored = import(&tx, &data, false, &mut Vec::new()).unwrap();
        assert_ne!(restored, "p");
        assert_eq!(
            tx.query_row("SELECT count(*) FROM revision_log", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            tx.query_row("SELECT count(*) FROM attachments", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        tx.rollback().unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM profiles", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        let tx = c.transaction().unwrap();
        import(&tx, &data, true, &mut Vec::new()).unwrap();
        tx.commit().unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM profiles", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
    #[test]
    fn invalid_policy_rolls_back() {
        let mut c = crate::test_support::fixture();
        let mut data = export(&c, "p").unwrap();
        data["policies"][0]["body"] = json!("{}");
        let tx = c.transaction().unwrap();
        assert!(import(&tx, &data, false, &mut Vec::new()).is_err());
        tx.rollback().unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM profiles", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
    #[test]
    fn rejects_invalid_backup_without_writes() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("schema.sql")).unwrap();
        c.execute_batch(include_str!("migration_2.sql")).unwrap();
        let tx = c.transaction().unwrap();
        assert!(import(&tx, &json!({"version":3}), false, &mut Vec::new()).is_err());
        tx.rollback().unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM profiles", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
