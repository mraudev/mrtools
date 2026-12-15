mod drives;
mod scan;

/// A folder given at the start (`mrdiskspace.exe C:\Pfad`, e.g. from mrfilesys) – scanned right away.
#[tauri::command]
fn launch_path() -> Option<String> {
    std::env::args().nth(1).filter(|p| std::path::Path::new(p).is_dir())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(scan::Scanner::default())
        .invoke_handler(tauri::generate_handler![
            drives::list_drives,
            scan::start_scan,
            scan::cancel_scan,
            scan::get_node,
            scan::file_types,
            scan::largest_files,
            launch_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
