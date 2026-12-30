use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SALAH_TIMES_DATA_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    // Flatpak's sandbox home is read-only; XDG_DATA_HOME points to the
    // app's persistent ~/.var/app/<id>/data directory.
    if std::env::var_os("FLATPAK_ID").is_some() {
        if let Some(mut dir) = dirs::data_dir() {
            dir.push("salah-times");
            return dir;
        }
    }
    // Strict snaps cannot write to hidden folders in the real home directory.
    if let Ok(common) = std::env::var("SNAP_USER_COMMON")
        && !common.trim().is_empty()
    {
        return PathBuf::from(common).join(".salah_times");
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".salah_times")
}

pub fn config_dir() -> PathBuf {
    data_dir().join("config")
}

fn app_config_path() -> PathBuf {
    config_dir().join("app_config.json")
}

fn iqama_config_path() -> PathBuf {
    config_dir().join("iqama_times.json")
}

fn day_counter_path() -> PathBuf {
    config_dir().join("day_counter.json")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_city")]
    pub city: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// Show a small always-on-top countdown bar while the main window is
    /// hidden in the tray. This keeps the next prayer and countdown visible on
    /// desktops whose tray host ignores panel labels.
    #[serde(default = "default_true")]
    pub mini_bar: bool,
}

fn default_city() -> String {
    "Tangier".to_string()
}

fn default_language() -> String {
    "en".to_string()
}

fn default_theme() -> String {
    "light".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            city: default_city(),
            language: default_language(),
            theme: default_theme(),
            sidebar_collapsed: false,
            mini_bar: true,
        }
    }
}

pub fn config_exists() -> bool {
    app_config_path().exists()
}

pub fn load_settings() -> Settings {
    let path = app_config_path();
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(settings: &Settings) {
    if let Err(e) = fs::create_dir_all(config_dir()) {
        eprintln!("Could not create config directory: {e}");
        return;
    }
    let path = app_config_path();
    match serde_json::to_string_pretty(settings) {
        Ok(text) => {
            if let Err(e) = fs::write(&path, text) {
                eprintln!("Could not save config: {e}");
            }
        }
        Err(e) => eprintln!("Could not serialize config: {e}"),
    }
}

pub fn default_iqama() -> HashMap<String, i64> {
    let mut map = HashMap::new();
    map.insert("Fajr".to_string(), 20);
    map.insert("Dohr".to_string(), 15);
    map.insert("Asr".to_string(), 15);
    map.insert("Maghreb".to_string(), 10);
    map.insert("Isha".to_string(), 15);
    map
}

pub fn ensure_iqama_config() -> HashMap<String, i64> {
    let path = iqama_config_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, i64>>(&text) {
            let mut defaults = default_iqama();
            // Fill in missing keys.
            for (k, v) in map {
                defaults.insert(k, v);
            }
            return defaults;
        }
    }
    let defaults = default_iqama();
    save_iqama(&defaults);
    defaults
}

pub fn save_iqama(map: &HashMap<String, i64>) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string_pretty(map) {
        let _ = fs::write(iqama_config_path(), text);
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct DayCounterFile {
    count: u32,
    last_checked: String,
}

pub fn get_day_counter() -> u32 {
    let path = day_counter_path();
    let Ok(text) = fs::read_to_string(&path) else {
        save_day_counter(0);
        return 0;
    };
    let Ok(data) = serde_json::from_str::<DayCounterFile>(&text) else {
        save_day_counter(0);
        return 0;
    };
    let Ok(last) = DateTime::parse_from_rfc3339(&data.last_checked) else {
        save_day_counter(0);
        return 0;
    };
    let today = Local::now().date_naive();
    if today > last.date_naive() {
        let count = data.count.saturating_add(1);
        save_day_counter(count);
        count
    } else {
        data.count
    }
}

pub fn save_day_counter(count: u32) {
    let _ = fs::create_dir_all(config_dir());
    let data = DayCounterFile {
        count,
        last_checked: Local::now().to_rfc3339(),
    };
    if let Ok(text) = serde_json::to_string_pretty(&data) {
        let _ = fs::write(day_counter_path(), text);
    }
}

pub fn reset_day_counter() {
    save_day_counter(0);
}

fn notifications_config_path() -> PathBuf {
    config_dir().join("notifications.json")
}

fn default_true() -> bool {
    true
}

fn default_snooze() -> i64 {
    5
}

fn default_interval() -> i64 {
    2
}

fn default_repeat() -> i64 {
    3
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrayerNotification {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_repeat")]
    pub repeat_count: i64,
}

impl Default for PrayerNotification {
    fn default() -> Self {
        Self {
            enabled: true,
            repeat_count: default_repeat(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationSettings {
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
    #[serde(default = "default_snooze")]
    pub snooze_duration: i64,
    #[serde(default = "default_interval")]
    pub notification_interval: i64,
    #[serde(rename = "Fajr", default)]
    pub fajr: PrayerNotification,
    #[serde(rename = "Dohr", default)]
    pub dohr: PrayerNotification,
    #[serde(rename = "Asr", default)]
    pub asr: PrayerNotification,
    #[serde(rename = "Maghreb", default)]
    pub maghreb: PrayerNotification,
    #[serde(rename = "Isha", default)]
    pub isha: PrayerNotification,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            snooze_duration: 5,
            notification_interval: 2,
            fajr: PrayerNotification::default(),
            dohr: PrayerNotification::default(),
            asr: PrayerNotification::default(),
            maghreb: PrayerNotification::default(),
            isha: PrayerNotification::default(),
        }
    }
}

impl NotificationSettings {
    pub fn prayer_mut(&mut self, prayer: &str) -> Option<&mut PrayerNotification> {
        match prayer {
            "Fajr" => Some(&mut self.fajr),
            "Dohr" => Some(&mut self.dohr),
            "Asr" => Some(&mut self.asr),
            "Maghreb" => Some(&mut self.maghreb),
            "Isha" => Some(&mut self.isha),
            _ => None,
        }
    }

    pub fn prayer(&self, prayer: &str) -> PrayerNotification {
        match prayer {
            "Fajr" => self.fajr.clone(),
            "Dohr" => self.dohr.clone(),
            "Asr" => self.asr.clone(),
            "Maghreb" => self.maghreb.clone(),
            "Isha" => self.isha.clone(),
            _ => PrayerNotification::default(),
        }
    }
}

pub fn load_notifications() -> NotificationSettings {
    let path = notifications_config_path();
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => {
            let defaults = NotificationSettings::default();
            save_notifications(&defaults);
            defaults
        }
    }
}

pub fn save_notifications(settings: &NotificationSettings) {
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(notifications_config_path(), text);
    }
}
