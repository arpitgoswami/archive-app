mod error;
mod model;
mod util;
mod zip;
mod tar;
mod sevenz;
mod rar;
mod single;
mod create;
mod detect;
#[macro_use]
mod commands;

use crate::commands::*;
use crate::util::CancelState;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(CancelState(tokio::sync::Mutex::new(false)))
        .invoke_handler(tauri::generate_handler![
            list_archive_cmd,
            extract_archive_cmd,
            create_archive_cmd,
            test_archive_cmd,
            add_to_zip_cmd,
            delete_from_zip_cmd,
            inspect_sources_cmd,
            has_winrar_cmd,
            cancel_operation_cmd,
            reset_cancel_cmd,
        ])
        .setup(|app| {
            // Set up window event handlers for custom titlebar
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    use tauri::TitleBarStyle;
                    window.set_title_bar_style(TitleBarStyle::Overlay).ok();
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}