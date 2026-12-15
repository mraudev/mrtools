use tauri::{Emitter, Manager};

mod archive;
mod compare;
mod content;
mod duplicates;
mod media;
mod context_menu;
mod delete;
mod drives;
mod files;
mod git;
mod icons;
mod props;
mod recycle;
mod search;
mod shell;
mod transfer;
mod watch;

pub use content::pdf_child;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must come first: a second start (e.g. from Explorer's context menu) hands its folder to the
        // running window, which opens it in a tab.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = context_menu::folder_arg(&args) {
                let _ = app.emit("open-path", path);
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(delete::Deletions::default())
        .manage(transfer::Transfers::default())
        .manage(search::Search::default())
        .manage(content::Contents::default())
        .manage(icons::Icons::default())
        .setup(|app| {
            search::init(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            drives::list_drives,
            files::list_dir,
            files::stat,
            files::rename,
            files::rename_many,
            archive::extract,
            archive::extract_temp,
            archive::compress,
            duplicates::find_duplicates,
            duplicates::cancel_duplicates,
            media::media_info,
            files::create,
            files::read_text,
            props::measure,
            props::item_info,
            props::set_attributes,
            props::hashes,
            shell::open_path,
            shell::open_with,
            shell::properties,
            shell::open_terminal,
            shell::recycle,
            shell::clipboard_set,
            shell::clipboard_get,
            shell::clipboard_clear,
            shell::drag_out,
            delete::delete_permanently,
            delete::cancel_delete,
            transfer::check_conflicts,
            transfer::start_transfer,
            transfer::cancel_transfer,
            search::search,
            search::search_status,
            search::rebuild_index,
            content::search_content,
            recycle::restore,
            transfer::move_back,
            transfer::start_sync,
            compare::compare_folders,
            shell::diskspace_installed,
            shell::open_in_diskspace,
            content::cancel_content_search,
            icons::file_icons,
            git::git_status,
            git::git_last_commit,
            git::git_version,
            context_menu::launch_path,
            context_menu::set_context_menu,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
