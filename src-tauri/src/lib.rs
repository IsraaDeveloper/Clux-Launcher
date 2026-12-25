mod runtime;

use tauri::AppHandle;

#[tauri::command]
fn get_runtime_status(app: AppHandle) -> Vec<runtime::RuntimeInfo> {
    runtime::collect_runtime_status(&app)
}

#[tauri::command]
fn get_app_info(app: AppHandle) -> runtime::AppInfo {
    runtime::app_info(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![get_runtime_status, get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running Clux Launcher");
}
