#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod backup;
mod calc;
mod exchange;
mod features;
mod planner;
mod policy;
mod reminders;
mod resources;
mod store;
#[cfg(test)]
mod test_support;
fn main() {
    if std::env::args().any(|a| a == "--reminder-worker") {
        if reminders::worker().is_err() {
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .setup(|app| {
            let db = store::init(app.handle())?;
            tauri::Manager::manage(app, db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            store::snapshot,
            store::active_profile,
            store::select_profile,
            store::create_profile,
            store::save_policy,
            store::bind_policy,
            store::save_item,
            calc::calculate,
            calc::simulate,
            calc::attendance_simulation,
            calc::grade_from_marks,
            features::preview_rule,
            features::save_rule,
            features::delete_rule,
            features::assessment_totals,
            features::review_card,
            reminders::scheduler_status,
            reminders::set_automatic,
            reminders::set_scheduler,
            reminders::test_notification,
            reminders::delivery_action,
            backup::export_backup,
            backup::preview_backup,
            backup::restore_backup,
            backup::save_text,
            backup::backup_status,
            backup::set_backup_frequency,
            planner::plan_preview,
            planner::plan_commit,
            resources::attach_resource,
            resources::open_resource,
            resources::remove_attachment,
            features::delete_record,
            features::search_index,
            features::complete_assignment,
            exchange::import_exchange
        ])
        .run(tauri::generate_context!())
        .expect("CampusPilot failed to start");
}
