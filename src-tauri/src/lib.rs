mod commands;
mod files;
mod transfer;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_android_fs::init())
        .manage(commands::Database::default())
        .manage(transfer::LastExport::default())
        .manage(transfer::Waiting::default())
        .setup(|app| {
            app.state::<commands::Database>().open(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::load,
            commands::apply,
            transfer::export_data,
            transfer::share_last_export,
            transfer::pick_import,
            transfer::confirm_import,
            transfer::cancel_import,
            transfer::has_backup,
            transfer::preview_restore,
            transfer::restore_backup,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the app");
}
