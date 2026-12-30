mod app;
mod config;
mod constants;
mod database;
mod design;
mod dialogs;
mod notify;
mod translations;
mod tray;
mod types;
mod views;

use std::fs;
use std::path::PathBuf;

use eframe::egui;

fn lock_file_path() -> PathBuf {
    config::data_dir().join("app.lock")
}

fn acquire_lock() -> bool {
    let path = lock_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(pid) = text.trim().parse::<u32>() {
            if std::path::Path::new(&format!("/proc/{pid}")).exists() {
                return false;
            }
        }
    }
    let _ = fs::write(&path, std::process::id().to_string());
    true
}

fn release_lock() {
    let _ = fs::remove_file(lock_file_path());
}

fn main() -> eframe::Result {
    if !acquire_lock() {
        println!("Another instance is already running");
        return Ok(());
    }

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/app-icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Salah Times")
            .with_inner_size([1120.0, 800.0])
            .with_min_inner_size([540.0, 500.0])
            .with_app_id("salah-times")
            .with_icon(icon),
        ..Default::default()
    };

    struct LockGuard;
    impl Drop for LockGuard {
        fn drop(&mut self) {
            release_lock();
        }
    }
    let _lock_guard = LockGuard;

    eframe::run_native(
        "Salah Times",
        options,
        Box::new(|cc| Ok(Box::new(app::SalahApp::new(cc)))),
    )
}
