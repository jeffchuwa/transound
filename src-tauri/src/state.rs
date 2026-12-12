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
    /// Files opened from Finder before the UI was ready to receive them.
    pub pending_opens: Mutex<Vec<String>>,
    pub ui_ready: AtomicBool,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
}
