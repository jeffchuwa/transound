mod audio;
mod commands;
mod error;
mod export;
mod i18n;
mod library;
mod menu;
mod pipeline;
mod prompts;
mod providers;
mod secrets;
mod settings;
mod state;
mod text;

use state::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

const WEBSITE: &str = "https://github.com/jeffchuwa/transound";

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[allow(dead_code)]
fn deliver_opens(app: &tauri::AppHandle, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    let Some(state) = app.try_state::<Arc<AppState>>() else { return };
    if state.ui_ready.load(Ordering::Relaxed) {
        let _ = app.emit("open-files", paths);
    } else {
        state.pending_opens.lock().unwrap().extend(paths);
    }
    show_main(app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let settings = settings::Settings::load(&data_dir.join("settings.json"));
            let library = library::Library::new(data_dir.join("library")).map_err(|e| e.to_string())?;
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let lang = i18n::resolve_ui_lang(&settings);
            let state = Arc::new(AppState {
                app: app.handle().clone(),
                data_dir,
                settings: RwLock::new(settings),
                library,
                queue: tx,
                cancels: Mutex::new(Default::default()),
                running: Mutex::new(None),
                pending_opens: Mutex::new(Vec::new()),
                ui_ready: AtomicBool::new(false),
            });
            pipeline::recover_interrupted(&state);
            app.manage(state.clone());
            app.set_menu(menu::build(app.handle(), lang)?)?;
            tauri::async_runtime::spawn(pipeline::worker(state, rx));
            #[cfg(debug_assertions)]
            if std::env::var("TRANSOUND_DEVTOOLS").is_ok() {
                if let Some(w) = app.get_webview_window("main") {
                    w.open_devtools();
                }
            }
            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "website" => {
                use tauri_plugin_opener::OpenerExt;
                let _ = app.opener().open_url(WEBSITE, None::<&str>);
            }
            other => {
                show_main(app);
                let _ = app.emit("menu", other.to_string());
            }
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app (and any running job) alive; the Dock icon reopens it.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_settings,
            commands::set_api_key,
            commands::list_models,
            commands::list_projects,
            commands::get_project,
            commands::import_files,
            commands::run_project,
            commands::cancel_project,
            commands::delete_project,
            commands::rename_project,
            commands::save_text,
            commands::set_version,
            commands::remove_summary,
            commands::export_file,
            commands::export_bundle,
            commands::reveal_path,
            commands::project_dir,
            commands::builtin_prompts,
            commands::ui_ready,
            commands::print_page,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Transound");

    app.run(|handle, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let paths = urls
                .into_iter()
                .filter_map(|u| u.to_file_path().ok())
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            deliver_opens(handle, paths);
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(handle),
        _ => {}
    });
}
