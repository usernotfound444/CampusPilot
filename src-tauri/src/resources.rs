use crate::{
    backup::file_dialog,
    features::{error, text, uid},
    store::Database,
};
use rusqlite::params;
use serde_json::Value;
use std::path::{Path, PathBuf};
pub fn managed_dir() -> Result<PathBuf, String> {
    let p = crate::store::data_dir()?.join("resources");
    std::fs::create_dir_all(&p).map_err(error)?;
    Ok(p)
}
pub fn allowed(p: &Path) -> bool {
    p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
        matches!(
            x.to_ascii_lowercase().as_str(),
            "pdf"
                | "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "txt"
                | "md"
                | "docx"
                | "pptx"
                | "xlsx"
                | "csv"
        )
    })
}
#[tauri::command]
pub fn attach_resource(
    db: tauri::State<Database>,
    record: String,
    managed: bool,
) -> Result<Option<String>, String> {
    let Some(path) = file_dialog("", "*", true)? else {
        return Ok(None);
    };
    if !allowed(&path) || !path.is_file() {
        return Err("Choose a supported document or image.".into());
    }
    let source = path.canonicalize().map_err(error)?;
    let c = db.0.lock().map_err(error)?;
    let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM records WHERE id=?1 AND kind IN ('resource','pyq','lab','assignment','topic','exam','assessment','note'))",[&record],|r|r.get(0)).map_err(error)?;
    if !exists {
        return Err("This record cannot hold attachments.".into());
    }
    let target = if managed {
        if std::fs::metadata(&source).map_err(error)?.len() > 10_000_000 {
            return Err("Managed files are limited to 10 MB.".into());
        }
        let ext = source
            .extension()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        let dest = managed_dir()?.join(format!("{}.{}", uid(), ext));
        std::fs::copy(&source, &dest).map_err(error)?;
        dest
    } else {
        source.clone()
    };
    c.execute(
        "INSERT INTO attachments VALUES(?1,?2,?3,?4,?5)",
        params![
            uid(),
            record,
            target.to_string_lossy(),
            if managed { "managed" } else { "linked" },
            source.file_name().unwrap_or_default().to_string_lossy()
        ],
    )
    .map_err(error)?;
    Ok(Some(target.to_string_lossy().into_owned()))
}
#[cfg(windows)]
fn shell_open(path: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let w = |s: &str| {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let op = w("open");
    let p = w(path);
    if unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            p.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    } <= 32
    {
        Err("Windows could not open this resource.".into())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn shell_open(_: &str) -> Result<(), String> {
    Err("Windows is required.".into())
}
#[tauri::command]
pub fn open_resource(
    db: tauri::State<Database>,
    record: String,
    folder: bool,
    attachment_id: Option<String>,
) -> Result<(), String> {
    let c = db.0.lock().map_err(error)?;
    let body: String = c
        .query_row("SELECT body FROM records WHERE id=?1", [&record], |r| {
            r.get(0)
        })
        .map_err(error)?;
    let b: Value = serde_json::from_str(&body).map_err(error)?;
    let path = if let Some(id) = attachment_id {
        c.query_row(
            "SELECT path FROM attachments WHERE id=?1 AND record_id=?2",
            params![id, record],
            |r| r.get::<_, String>(0),
        )
        .map_err(error)?
    } else {
        text(&b, "path")
    };
    if path.is_empty() {
        let url = text(&b, "url");
        if !folder
            && (url.starts_with("https://") || url.starts_with("http://"))
            && !url.contains(['\r', '\n'])
        {
            return shell_open(&url);
        }
        return Err("No supported resource is linked.".into());
    }
    let p = PathBuf::from(path).canonicalize().map_err(error)?;
    if !allowed(&p) || !p.is_file() {
        return Err("Resource is missing or unsupported.".into());
    }
    if folder {
        shell_open(&p.parent().ok_or("Folder unavailable.")?.to_string_lossy())
    } else {
        shell_open(&p.to_string_lossy())
    }
}
#[tauri::command]
pub fn remove_attachment(
    db: tauri::State<Database>,
    id: String,
    confirmed: bool,
) -> Result<(), String> {
    if !confirmed {
        return Err("Confirmation required.".into());
    }
    let c = db.0.lock().map_err(error)?;
    let (path, storage): (String, String) = c
        .query_row(
            "SELECT path,storage FROM attachments WHERE id=?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(error)?;
    c.execute("DELETE FROM attachments WHERE id=?1", [id])
        .map_err(error)?;
    if storage == "managed" {
        if let (Ok(p), Ok(root)) = (
            PathBuf::from(path).canonicalize(),
            managed_dir().and_then(|p| p.canonicalize().map_err(error)),
        ) {
            if p.starts_with(root) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    Ok(())
}
