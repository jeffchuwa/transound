use crate::library::Library;
use crate::pipeline::Job;
use crate::settings::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use tauri::AppHandle;
use tokio::sync::mpsc::UnboundedSender;

pub struct AppState {
    pub app: AppHandle,
    pub data_dir: PathBuf,
    pub settings: RwLock<Settings>,
    pub library: Library,
    pub queue: UnboundedSender<Job>,
    pub cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub running: Mutex<Option<String>>,
}

/// Files opened from Finder, held until the UI can receive them. Managed on the builder,
/// not in setup: on a cold launch macOS delivers the files before setup has run.
#[derive(Default)]
pub struct OpenQueue {
    pub ui_ready: bool,
    pub paths: Vec<String>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
}
