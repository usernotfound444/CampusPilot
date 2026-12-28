#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod calc;
mod policy;
mod store;
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let db = store::init(app.handle())?;
            tauri::Manager::manage(app, db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            store::snapshot,
            store::create_profile,
            store::save_policy,
            store::bind_policy,
            store::save_item,
            calc::calculate,
            calc::simulate,
            calc::attendance_simulation,
            calc::grade_from_marks
        ])
        .run(tauri::generate_context!())
        .expect("CampusPilot failed to start");
}
