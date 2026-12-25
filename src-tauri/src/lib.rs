mod catalog;
mod commands;
mod game;
mod runtime;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = std::sync::Arc::new(state::AppState::new(app.handle()));
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_runtime_status,
            commands::get_app_info,
            commands::get_settings,
            commands::save_settings,
            commands::fetch_versions,
            commands::install_version,
            commands::cancel_install,
            commands::list_instances,
            commands::get_instance,
            commands::get_running_games,
            commands::create_instance,
            commands::update_instance,
            commands::delete_instance,
            commands::open_instance_folder,
            commands::open_data_folder,
            commands::get_instance_logs,
            commands::launch_instance,
            commands::stop_instance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Clux Launcher");
}
