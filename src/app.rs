use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

use chrono::{Datelike, Local, Timelike};
use eframe::egui::{self, Color32, Frame, Margin, RichText, ScrollArea};
use serde_json::Value;

use crate::config::{
    self, default_iqama, ensure_iqama_config, load_notifications, load_settings, save_iqama,
    save_notifications, save_settings, NotificationSettings, Settings,
};
use crate::constants::find_city;
use crate::database::{
    check_internet, get_db_info, get_today_prayer_times, update_all_cities,
};
use crate::dialogs::{
    self, CityPicker, SettingsAction, SettingsState, PRAYERS, PRAYER_ICONS,
};
use crate::notify;
use crate::translations::{tr, tr_city, tr_day, tr_month, tr_prayer};
use crate::tray::{SalahTray, TrayCommand, TraySnapshot};
use crate::types::PrayerTimes;
use crate::views::{self, MonthlyState, TimezoneState, WeeklyState};
use ksni::blocking::{Handle as TrayHandle, TrayMethods as _};

const GOLD: Color32 = Color32::from_rgb(255, 215, 0);
const WHITE: Color32 = Color32::WHITE;
const DARK_GREEN: Color32 = Color32::from_rgb(45, 90, 39);
const MID_GREEN: Color32 = Color32::from_rgb(74, 124, 89);
const LIGHT_BG: Color32 = Color32::from_rgb(240, 250, 240);

#[derive(Clone, Debug)]
pub struct HijriInfo {
    pub day: String,
    pub month_en: String,
    pub month_ar: String,
    pub year: String,
}

#[derive(Clone, Debug)]
enum HijriState {
    Loading,
    Api(HijriInfo),
    Approx(i64),
}

pub enum WorkerMsg {
    Loaded(PrayerTimes),
    LoadError(String),
    DbRefreshNeeded,
    DbProgress(usize, usize),
    DbDone { offline: bool, error: Option<String> },
    Hijri(Option<HijriInfo>),
}

struct NotificationTracker {
    date_key: String,
    first_sent: HashSet<&'static str>,
    repeats_sent: HashMap<&'static str, i64>,
    last_repeat_minute: HashMap<&'static str, i64>,
}

impl NotificationTracker {
    fn new() -> Self {
        Self {
            date_key: String::new(),
            first_sent: HashSet::new(),
            repeats_sent: HashMap::new(),
            last_repeat_minute: HashMap::new(),
        }
    }

    fn reset(&mut self, date_key: String) {
        self.date_key = date_key;
        self.first_sent.clear();
        self.repeats_sent.clear();
        self.last_repeat_minute.clear();
    }
}

pub struct SalahApp {
    settings: Settings,
    iqama: HashMap<String, i64>,
    notifications: NotificationSettings,
    prayer_times: Option<PrayerTimes>,
    loading: bool,
    error_message: Option<String>,
    refreshing_db: bool,
    db_progress: Option<(usize, usize)>,
    show_db_prompt: bool,
    hijri_state: HijriState,
    hijri_loading: bool,
    last_hijri_date: String,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    show_settings: bool,
    settings_state: Option<SettingsState>,
    show_welcome: bool,
    welcome_picker: CityPicker,
    show_monthly: bool,
    monthly_state: Option<MonthlyState>,
    show_weekly: bool,
    weekly_state: Option<WeeklyState>,
    show_timezone: bool,
    timezone_state: Option<TimezoneState>,
    info_modal: Option<(String, String)>,
    tracker: NotificationTracker,
    last_day: String,
    tray_handle: Option<TrayHandle<SalahTray>>,
    tray_rx: Receiver<TrayCommand>,
    last_tray_update: std::time::Instant,
    quitting: bool,
}

impl SalahApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        setup_fonts(ctx);
        ctx.set_visuals(egui::Visuals::light());
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
        });

        let config_exists = config::config_exists();
        let settings = load_settings();
        let iqama = ensure_iqama_config();
        let notifications = load_notifications();
        let (tx, rx) = channel();
        let (tray_tx, tray_rx) = channel();
        let tray = SalahTray::new(tray_tx);
        let tray_handle = tray.assume_sni_available(true).spawn().ok();

        let mut app = Self {
            welcome_picker: CityPicker::new(&settings.city),
            settings,
            iqama,
            notifications,
            prayer_times: None,
            loading: false,
            error_message: None,
            refreshing_db: false,
            db_progress: None,
            show_db_prompt: false,
            hijri_state: HijriState::Loading,
            hijri_loading: false,
            last_hijri_date: String::new(),
            tx,
            rx,
            show_settings: false,
            settings_state: None,
            show_welcome: !config_exists,
            show_monthly: false,
            monthly_state: None,
            show_weekly: false,
            weekly_state: None,
            show_timezone: false,
            timezone_state: None,
            info_modal: None,
            tracker: NotificationTracker::new(),
            last_day: Local::now().format("%d/%m/%Y").to_string(),
            tray_handle,
            tray_rx,
            last_tray_update: std::time::Instant::now(),
            quitting: false,
        };
        app.load_prayer_times(ctx);
        app.fetch_hijri();
        app
    }

    fn today_key() -> String {
        Local::now().format("%d/%m").to_string()
    }

    fn load_prayer_times(&mut self, ctx: &egui::Context) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error_message = None;
        let city = self.settings.city.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if !crate::database::db_path().exists() && check_internet() {
                let _ = update_all_cities(|_, _, _| {});
                config::reset_day_counter();
            }
            let row = get_today_prayer_times(&city);
            if let Some(pt) = row {
                let _ = tx.send(WorkerMsg::Loaded(pt));
            } else if check_internet() {
                match update_all_cities(|_, _, _| {}) {
                    Ok(()) => {
                        config::reset_day_counter();
                        match get_today_prayer_times(&city) {
                            Some(pt) => {
                                let _ = tx.send(WorkerMsg::Loaded(pt));
                            }
                            None => {
                                let _ = tx.send(WorkerMsg::LoadError(
                                    "No prayer times found for today".to_string(),
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(WorkerMsg::LoadError(format!("Update failed: {e}")));
                    }
                }
            } else {
                let _ = tx.send(WorkerMsg::LoadError(
                    "No internet connection and no offline data available".to_string(),
                ));
            }
            if crate::database::db_path().exists() && config::get_day_counter() >= 30 {
                let _ = tx.send(WorkerMsg::DbRefreshNeeded);
            }
        });
        ctx.request_repaint();
    }

    fn refresh_full_database(&mut self, ctx: &egui::Context) {
        if self.refreshing_db {
            return;
        }
        self.refreshing_db = true;
        self.db_progress = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            if !check_internet() {
                let _ = tx.send(WorkerMsg::DbDone {
                    offline: true,
                    error: None,
                });
                return;
            }
            let result = update_all_cities(|done, total, _city| {
                let _ = tx.send(WorkerMsg::DbProgress(done, total));
            });
            match result {
                Ok(()) => {
                    config::reset_day_counter();
                    let _ = tx.send(WorkerMsg::DbDone {
                        offline: false,
                        error: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::DbDone {
                        offline: false,
                        error: Some(e),
                    });
                }
            }
        });
        ctx.request_repaint();
    }

    fn fetch_hijri(&mut self) {
        if self.hijri_loading {
            return;
        }
        self.hijri_loading = true;
        self.last_hijri_date = Local::now().format("%d-%m-%Y").to_string();
        let tx = self.tx.clone();
        let date_str = self.last_hijri_date.clone();
        thread::spawn(move || {
            let info = fetch_hijri_blocking(&date_str);
            let _ = tx.send(WorkerMsg::Hijri(info));
        });
    }

    fn handle_worker_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Loaded(pt) => {
                    self.loading = false;
                    self.error_message = None;
                    self.prayer_times = Some(pt);
                    self.tracker.reset(Self::today_key());
                }
                WorkerMsg::LoadError(e) => {
                    self.loading = false;
                    self.error_message = Some(e);
                }
                WorkerMsg::DbRefreshNeeded => {
                    self.show_db_prompt = true;
                }
                WorkerMsg::DbProgress(done, total) => {
                    self.db_progress = Some((done, total));
                }
                WorkerMsg::DbDone { offline, error } => {
                    self.refreshing_db = false;
                    self.db_progress = None;
                    if offline {
                        let info = get_db_info();
                        let lang = self.settings.language.clone();
                        let body = tr(&lang, "no_internet_msg")
                            .replacen("{}", &info.cities.to_string(), 1)
                            .replacen("{}", &info.first_date, 1)
                            .replacen("{}", &info.last_date, 1);
                        self.info_modal = Some((tr(&lang, "no_internet_title"), body));
                    } else if let Some(e) = error {
                        self.info_modal = Some(("Database Update".to_string(), e));
                    } else {
                        self.load_prayer_times(ctx);
                    }
                }
                WorkerMsg::Hijri(info) => {
                    self.hijri_loading = false;
                    self.hijri_state = match info {
                        Some(i) => HijriState::Api(i),
                        None => {
                            let year = Local::now().year();
                            let approx = ((year - 622) as f64 * 1.030684).round() as i64;
                            HijriState::Approx(approx)
                        }
                    };
                }
            }
        }
    }

    fn next_prayer(&self) -> Option<&'static str> {
        let pt = self.prayer_times.as_ref()?;
        let now = Local::now();
        let now_min = now.hour() as i32 * 60 + now.minute() as i32;
        for prayer in PRAYERS {
            if let Some(t) = pt.minutes(prayer) {
                if t > now_min {
                    return Some(prayer);
                }
            }
        }
        if pt.minutes("Fajr").is_some() {
            Some("Fajr")
        } else {
            None
        }
    }

    fn current_prayer(&self) -> Option<&'static str> {
        let pt = self.prayer_times.as_ref()?;
        let now = Local::now();
        let now_min = now.hour() as i32 * 60 + now.minute() as i32;
        for (i, prayer) in PRAYERS.iter().enumerate() {
            let Some(t) = pt.minutes(prayer) else {
                continue;
            };
            let next_t = if i + 1 < PRAYERS.len() {
                pt.minutes(PRAYERS[i + 1]).unwrap_or(24 * 60)
            } else {
                24 * 60
            };
            if t <= now_min && now_min < next_t {
                return Some(prayer);
            }
        }
        None
    }

    fn countdown_to_next(&self) -> String {
        let Some(prayer) = self.next_prayer() else {
            return "00:00:00".to_string();
        };
        let Some(pt) = self.prayer_times.as_ref() else {
            return "00:00:00".to_string();
        };
        let Some(prayer_min) = pt.minutes(prayer) else {
            return "00:00:00".to_string();
        };
        let now = Local::now();
        let now_secs = now.num_seconds_from_midnight() as i64;
        let mut remaining = prayer_min as i64 * 60 - now_secs;
        if remaining <= 0 {
            remaining += 86400;
        }
        format_hms(remaining)
    }

    fn iqama_text(&self, lang: &str) -> String {
        let Some(pt) = self.prayer_times.as_ref() else {
            return String::new();
        };
        let Some(current) = self.current_prayer() else {
            return String::new();
        };
        let Some(prayer_min) = pt.minutes(current) else {
            return String::new();
        };
        let delay = self
            .iqama
            .get(current)
            .copied()
            .unwrap_or_else(|| default_iqama().get(current).copied().unwrap_or(15));
        let now = Local::now();
        let now_min = now.hour() as i32 * 60 + now.minute() as i32;
        let name = tr_prayer(lang, current);
        if now_min >= prayer_min && now_min < prayer_min + delay as i32 {
            let now_secs = now.num_seconds_from_midnight() as i64;
            let iqama_secs = (prayer_min as i64 + delay) * 60;
            let remaining = (iqama_secs - now_secs).max(0);
            let h = remaining / 3600;
            let m = (remaining % 3600) / 60;
            let s = remaining % 60;
            let template = tr(lang, "iqama_time");
            template
                .replacen("{}", &name, 1)
                .replacen("{:02d}", &format!("{h:02}"), 1)
                .replacen("{:02d}", &format!("{m:02}"), 1)
                .replacen("{:02d}", &format!("{s:02}"), 1)
        } else if now_min >= prayer_min + delay as i32 {
            tr(lang, "iqama_passed").replacen("{}", &name, 1)
        } else {
            String::new()
        }
    }

    fn hijri_text(&self, lang: &str) -> String {
        match &self.hijri_state {
            HijriState::Loading => String::new(),
            HijriState::Api(info) => {
                if lang == "ar" {
                    format!("{} {} {} هـ", info.day, info.month_ar, info.year)
                } else {
                    format!("{} {} {} AH", info.day, info.month_en, info.year)
                }
            }
            HijriState::Approx(year) => tr(lang, "hijri_approx").replacen("{}", &year.to_string(), 1),
        }
    }

    fn translated_date(&self, lang: &str) -> String {
        let now = Local::now();
        let day = tr_day(lang, now.weekday().num_days_from_monday() as usize);
        let month = tr_month(lang, now.month0() as usize);
        format!("{}, {} {}, {}", day, month, now.day(), now.year())
    }

    fn check_notifications(&mut self) {
        let Some(pt) = self.prayer_times.clone() else {
            return;
        };
        let now = Local::now();
        let today = Self::today_key();
        if self.tracker.date_key != today {
            self.tracker.reset(today);
        }
        let now_min = now.hour() as i32 * 60 + now.minute() as i32;
        let lang = self.settings.language.clone();
        for prayer in PRAYERS {
            let notif = self.notifications.prayer(prayer);
            if !notif.enabled {
                continue;
            }
            let Some(pmin) = pt.minutes(prayer) else {
                continue;
            };
            let max_repeats = notif.repeat_count.max(1);
            let interval = self.notifications.notification_interval.max(1);
            let delay = self.iqama.get(prayer).copied().unwrap_or(15);
            let iqama_minutes = (pmin as i64 + delay) % (24 * 60);
            let iqama_time = format!("{:02}:{:02}", iqama_minutes / 60, iqama_minutes % 60);

            if now_min == pmin && !self.tracker.first_sent.contains(prayer) {
                self.tracker.first_sent.insert(prayer);
                self.tracker.repeats_sent.insert(prayer, 1);
                let repeat_info = if max_repeats > 1 {
                    format!(" (1/{max_repeats})")
                } else {
                    String::new()
                };
                notify::send_prayer_notification(
                    &lang,
                    prayer,
                    pt.time_string(prayer).as_str(),
                    &iqama_time,
                    delay,
                    &repeat_info,
                    self.notifications.sound_enabled,
                );
            } else if self.tracker.first_sent.contains(prayer) && now_min > pmin {
                let elapsed = (now_min - pmin) as i64;
                if elapsed <= interval * (max_repeats - 1) && elapsed % interval == 0 {
                    let target = 1 + elapsed / interval;
                    let already = self.tracker.repeats_sent.get(prayer).copied().unwrap_or(1);
                    let last_min = self.tracker.last_repeat_minute.get(prayer).copied().unwrap_or(-1);
                    if target > already && target <= max_repeats && last_min != now_min as i64 {
                        self.tracker.repeats_sent.insert(prayer, target);
                        self.tracker.last_repeat_minute.insert(prayer, now_min as i64);
                        let repeat_info = format!(" ({target}/{max_repeats})");
                        notify::send_prayer_notification(
                            &lang,
                            prayer,
                            pt.time_string(prayer).as_str(),
                            &iqama_time,
                            delay,
                            &repeat_info,
                            self.notifications.sound_enabled,
                        );
                    }
                }
            }
        }
    }

    fn handle_tray_commands(&mut self, ctx: &egui::Context) {
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCommand::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::ShowSettings => {
                    if self.settings_state.is_none() {
                        self.settings_state = Some(SettingsState::new(
                            &self.settings,
                            &self.iqama,
                            &self.notifications,
                        ));
                    }
                    self.show_settings = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::Refresh => {
                    self.loading = false;
                    self.load_prayer_times(ctx);
                }
                TrayCommand::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn build_tray_snapshot(&self) -> TraySnapshot {
        let lang = self.settings.language.clone();
        let city_name = find_city(&self.settings.city)
            .map(|c| tr_city(c, &lang))
            .unwrap_or_else(|| self.settings.city.clone());
        let date_line = self.translated_date(&lang);
        let current = self.current_prayer();
        let pt = self.prayer_times.as_ref();
        let mut prayer_lines = Vec::new();
        if let Some(pt) = pt {
            for (i, prayer) in PRAYERS.iter().enumerate() {
                if pt.minutes(prayer).is_some() {
                    let marker = if current == Some(*prayer) { " ◄" } else { "" };
                    prayer_lines.push(format!(
                        "{} {}: {}{}",
                        PRAYER_ICONS[i],
                        tr_prayer(&lang, prayer),
                        pt.time_string(prayer),
                        marker
                    ));
                }
            }
        }
        let next_line = if let Some(next) = self.next_prayer() {
            let pt = self.prayer_times.as_ref();
            let now = Local::now();
            let now_min = now.hour() as i32 * 60 + now.minute() as i32;
            let next_min = pt.and_then(|p| p.minutes(next)).unwrap_or(-1);
            let name = tr_prayer(&lang, next);
            let time = pt.map(|p| p.time_string(next)).unwrap_or_default();
            if next_min <= now_min {
                format!("⏰ {}: {} ({}) {}", tr(&lang, "next_prayer"), name, tr(&lang, "tomorrow"), time)
            } else {
                format!("⏰ {}: {} {}", tr(&lang, "next_prayer"), name, time)
            }
        } else {
            "No prayer data".to_string()
        };
        let countdown = if self.prayer_times.is_some() {
            self.countdown_to_next()
        } else {
            "00:00:00".to_string()
        };
        let iqama = self.iqama_text(&lang);
        let iqama_line = if iqama.is_empty() {
            String::new()
        } else {
            format!("⏰ {iqama}")
        };
        let mut tooltip = format!("🕌 {} - {}\n", tr(&lang, "app_title"), city_name);
        tooltip.push_str("──────────────────────────────\n");
        for line in &prayer_lines {
            tooltip.push_str(line);
            tooltip.push('\n');
        }
        tooltip.push_str("──────────────────────────────\n");
        tooltip.push_str(&next_line);
        tooltip.push('\n');
        tooltip.push_str(&format!("Time left: {countdown}"));
        if !iqama_line.is_empty() {
            tooltip.push('\n');
            tooltip.push_str(&iqama_line);
        }
        TraySnapshot {
            city_name,
            date_line,
            prayer_lines,
            next_line,
            countdown,
            iqama_line,
            tooltip,
        }
    }

    fn update_tray(&mut self) {
        let Some(handle) = self.tray_handle.as_ref() else {
            return;
        };
        if self.last_tray_update.elapsed() < Duration::from_millis(900) {
            return;
        }
        self.last_tray_update = std::time::Instant::now();
        let snapshot = self.build_tray_snapshot();
        let _ = handle.update(|tray| tray.apply(snapshot));
    }

    fn apply_settings(&mut self, ctx: &egui::Context, outcome: dialogs::SettingsOutcome) {
        let old_city = self.settings.city.clone();
        let city_changed = old_city != outcome.city;
        self.settings.city = outcome.city.clone();
        self.settings.language = outcome.language.clone();
        save_settings(&self.settings);
        save_iqama(&outcome.iqama);
        save_notifications(&outcome.notifications);
        self.iqama = outcome.iqama;
        self.notifications = outcome.notifications;

        if city_changed {
            self.prayer_times = None;
            self.error_message = None;
            self.monthly_state = None;
            self.weekly_state = None;
            self.timezone_state = None;
            self.show_monthly = false;
            self.show_weekly = false;
            self.show_timezone = false;
            self.loading = false;
            self.load_prayer_times(ctx);
        }
        ctx.request_repaint();
    }

    fn show_prayer_rows(&self, ui: &mut egui::Ui, lang: &str) {
        let current = self.current_prayer();
        let pt = self.prayer_times.as_ref();
        for (i, prayer) in PRAYERS.iter().enumerate() {
            let is_current = current == Some(*prayer);
            let fill = if is_current {
                Color32::from_rgb(76, 175, 80)
            } else {
                Color32::from_rgb(250, 255, 250)
            };
            let text_color = if is_current { WHITE } else { Color32::from_rgb(44, 62, 80) };
            Frame::NONE
                .fill(fill)
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(PRAYER_ICONS[i]).size(22.0).color(text_color));
                        ui.label(
                            RichText::new(tr_prayer(lang, prayer))
                                .size(19.0)
                                .strong()
                                .color(text_color),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let time_text = if let Some(err) = &self.error_message {
                                let _ = err;
                                "Error".to_string()
                            } else if self.loading && pt.is_none() {
                                "...".to_string()
                            } else {
                                pt.map(|p| p.time_string(prayer))
                                    .unwrap_or_else(|| "--:--".to_string())
                            };
                            let time_color = if self.error_message.is_some() {
                                Color32::from_rgb(255, 70, 70)
                            } else {
                                text_color
                            };
                            ui.label(
                                RichText::new(time_text)
                                    .size(19.0)
                                    .strong()
                                    .color(time_color),
                            );
                        });
                    });
                });
            if i + 1 < PRAYERS.len() {
                ui.add_space(2.0);
            }
        }
    }

    fn draw_main_ui(&mut self, root_ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.settings.language.clone();
        let city_translated = find_city(&self.settings.city)
            .map(|c| tr_city(c, &lang))
            .unwrap_or_else(|| self.settings.city.clone());

        // Top bar with menu actions
        egui::Panel::top("top_menu")
            .frame(
                Frame::NONE
                    .fill(DARK_GREEN)
                    .inner_margin(Margin::symmetric(8, 4)),
            )
            .show(root_ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if menu_button(ui, &format!("📅 {}", tr(&lang, "monthly_calendar"))) {
                        self.monthly_state = Some(MonthlyState::new(&self.settings.city));
                        self.show_monthly = true;
                    }
                    if menu_button(ui, &format!("📋 {}", tr(&lang, "weekly_schedule"))) {
                        self.weekly_state = Some(WeeklyState::new(&self.settings.city));
                        self.show_weekly = true;
                    }
                    if menu_button(ui, &format!("🌍 {}", tr(&lang, "timezone_view"))) {
                        self.timezone_state = Some(TimezoneState::new(&self.settings.city));
                        self.show_timezone = true;
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(LIGHT_BG)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(root_ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Header row
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(tr(&lang, "app_title"))
                                        .size(24.0)
                                        .strong()
                                        .color(DARK_GREEN),
                                );
                                ui.label(
                                    RichText::new(format!("{}, {}", city_translated, tr(&lang, "morocco")))
                                        .size(13.0)
                                        .color(Color32::from_rgb(102, 102, 102)),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("⚙").size(20.0).color(WHITE))
                                            .fill(DARK_GREEN)
                                            .corner_radius(18)
                                            .min_size(egui::vec2(36.0, 36.0)),
                                    )
                                    .on_hover_text(tr(&lang, "settings"))
                                    .clicked()
                                {
                                    self.settings_state = Some(SettingsState::new(
                                        &self.settings,
                                        &self.iqama,
                                        &self.notifications,
                                    ));
                                    self.show_settings = true;
                                }
                            });
                        });

                        ui.add_space(6.0);

                        // Time & date card
                        Frame::NONE
                            .fill(MID_GREEN)
                            .corner_radius(16)
                            .inner_margin(Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    let now = Local::now();
                                    ui.label(
                                        RichText::new(now.format("%H:%M").to_string())
                                            .size(42.0)
                                            .strong()
                                            .color(WHITE),
                                    );
                                    ui.label(
                                        RichText::new(self.translated_date(&lang))
                                            .size(14.0)
                                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 230)),
                                    );
                                    let hijri = self.hijri_text(&lang);
                                    if !hijri.is_empty() {
                                        ui.label(
                                            RichText::new(hijri)
                                                .size(14.0)
                                                .color(Color32::from_rgba_unmultiplied(255, 255, 255, 230)),
                                        );
                                    }
                                });
                            });

                        ui.add_space(8.0);

                        // Prayer grid card
                        Frame::NONE
                            .fill(Color32::from_rgb(255, 255, 255))
                            .corner_radius(14)
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                self.show_prayer_rows(ui, &lang);
                            });

                        ui.add_space(8.0);

                        // Next prayer highlight
                        Frame::NONE
                            .fill(Color32::from_rgb(58, 107, 69))
                            .corner_radius(16)
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(tr(&lang, "next_prayer"))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 220)),
                                    );
                                    if let Some(next) = self.next_prayer() {
                                        let pt = self.prayer_times.as_ref();
                                        let now = Local::now();
                                        let now_min = now.hour() as i32 * 60 + now.minute() as i32;
                                        let next_min = pt
                                            .and_then(|p| p.minutes(next))
                                            .unwrap_or(-1);
                                        let tomorrow = next_min <= now_min;
                                        let mut name = tr_prayer(&lang, next);
                                        if tomorrow {
                                            name = format!("{} ({})", name, tr(&lang, "tomorrow"));
                                        }
                                        ui.label(
                                            RichText::new(name)
                                                .size(21.0)
                                                .strong()
                                                .color(WHITE),
                                        );
                                        if let Some(t) = pt.map(|p| p.time_string(next)) {
                                            ui.label(RichText::new(t).size(15.0).color(WHITE));
                                        }
                                    } else {
                                        ui.label(RichText::new("--").size(21.0).color(WHITE));
                                    }
                                    ui.label(
                                        RichText::new(self.countdown_to_next())
                                            .size(34.0)
                                            .strong()
                                            .color(WHITE),
                                    );
                                    let iqama = self.iqama_text(&lang);
                                    if !iqama.is_empty() {
                                        ui.label(RichText::new(iqama).size(13.0).strong().color(GOLD));
                                    }
                                });
                            });

                        ui.add_space(10.0);

                        // Bottom controls
                        ui.horizontal(|ui| {
                            let refresh_text = if self.loading {
                                "🔄 Loading...".to_string()
                            } else {
                                tr(&lang, "refresh")
                            };
                            let refresh_btn = egui::Button::new(
                                RichText::new(refresh_text).strong().color(WHITE),
                            )
                            .fill(MID_GREEN)
                            .corner_radius(10)
                            .min_size(egui::vec2(130.0, 36.0));
                            if ui.add_enabled(!self.loading, refresh_btn).clicked() {
                                self.load_prayer_times(ctx);
                            }

                            let db_text = if self.refreshing_db {
                                if let Some((done, total)) = self.db_progress {
                                    format!("⏳ Updating... {done}/{total}")
                                } else {
                                    tr(&lang, "refresh_db_updating")
                                }
                            } else {
                                tr(&lang, "refresh_db")
                            };
                            let db_btn = egui::Button::new(
                                RichText::new(db_text).strong().color(WHITE),
                            )
                            .fill(Color32::from_rgb(124, 74, 74))
                            .corner_radius(10)
                            .min_size(egui::vec2(150.0, 36.0));
                            if ui.add_enabled(!self.refreshing_db, db_btn).clicked() {
                                self.refresh_full_database(ctx);
                            }
                        });

                        if let Some(err) = &self.error_message {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("⚠ {err}"))
                                    .color(Color32::from_rgb(180, 50, 50)),
                            );
                        }
                    });
            });
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        // Settings window
        if self.show_settings {
            if self.settings_state.is_none() {
                self.settings_state = Some(SettingsState::new(
                    &self.settings,
                    &self.iqama,
                    &self.notifications,
                ));
            }
            let mut state = self.settings_state.take().unwrap();
            let action = dialogs::show_settings_window(ctx, &mut self.show_settings, &mut state);
            match action {
                SettingsAction::None => {
                    if self.show_settings {
                        self.settings_state = Some(state);
                    }
                }
                SettingsAction::Cancel => {
                    self.show_settings = false;
                }
                SettingsAction::Save(outcome) => {
                    self.show_settings = false;
                    self.apply_settings(ctx, outcome);
                }
            }
        }

        // First-run welcome window
        if self.show_welcome {
            if let Some(city) = dialogs::show_welcome_window(
                ctx,
                &mut self.show_welcome,
                &mut self.welcome_picker,
            ) {
                self.settings.city = city;
                save_settings(&self.settings);
                self.loading = false;
                self.load_prayer_times(ctx);
            }
        }

        // Database refresh prompt
        if self.show_db_prompt {
            let lang = self.settings.language.clone();
            let mut open = true;
            let mut yes = false;
            let mut no = false;
            egui::Window::new(tr(&lang, "refresh_db_prompt_title"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(tr(&lang, "refresh_db_prompt_msg"));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(&lang, "refresh_db")).clicked() {
                            yes = true;
                        }
                        if ui.button(tr(&lang, "cancel")).clicked() {
                            no = true;
                        }
                    });
                });
            if yes {
                self.show_db_prompt = false;
                self.refresh_full_database(ctx);
            } else if no || !open {
                self.show_db_prompt = false;
            }
        }

        // Info modal
        if let Some((title, body)) = self.info_modal.clone() {
            let mut open = true;
            let mut close = false;
            egui::Window::new(title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(body);
                    ui.add_space(10.0);
                    if ui.button("OK").clicked() {
                        close = true;
                    }
                });
            if close || !open {
                self.info_modal = None;
            }
        }

        // Monthly calendar
        if self.show_monthly {
            if let Some(mut state) = self.monthly_state.take() {
                views::show_monthly_window(
                    ctx,
                    &mut self.show_monthly,
                    &self.settings.language,
                    &mut state,
                );
                if self.show_monthly {
                    self.monthly_state = Some(state);
                }
            } else {
                self.show_monthly = false;
            }
        }

        // Weekly schedule
        if self.show_weekly {
            if let Some(mut state) = self.weekly_state.take() {
                views::show_weekly_window(
                    ctx,
                    &mut self.show_weekly,
                    &self.settings.language,
                    &mut state,
                );
                if self.show_weekly {
                    self.weekly_state = Some(state);
                }
            } else {
                self.show_weekly = false;
            }
        }

        // Timezone comparison
        if self.show_timezone {
            if let Some(mut state) = self.timezone_state.take() {
                views::show_timezone_window(
                    ctx,
                    &mut self.show_timezone,
                    &self.settings.city,
                    &self.settings.language,
                    &mut state,
                );
                if self.show_timezone {
                    self.timezone_state = Some(state);
                }
            } else {
                self.show_timezone = false;
            }
        }
    }
}

impl eframe::App for SalahApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Day rollover
        let today_full = Local::now().format("%d/%m/%Y").to_string();
        if today_full != self.last_day {
            self.last_day = today_full;
            self.loading = false;
            self.load_prayer_times(&ctx);
            self.hijri_loading = false;
            self.fetch_hijri();
        }
        // Hijri refresh if date changed while running
        let hijri_date = Local::now().format("%d-%m-%Y").to_string();
        if hijri_date != self.last_hijri_date && !self.hijri_loading {
            self.fetch_hijri();
        }

        if self.tray_handle.is_some()
            && !self.quitting
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        self.handle_worker_messages(&ctx);
        self.handle_tray_commands(&ctx);
        self.check_notifications();
        self.draw_main_ui(ui, &ctx);
        self.draw_dialogs(&ctx);
        self.update_tray();

        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

impl Drop for SalahApp {
    fn drop(&mut self) {
        if let Some(handle) = self.tray_handle.take() {
            handle.shutdown().wait();
        }
    }
}

fn menu_button(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).color(WHITE))
            .fill(Color32::from_rgb(58, 107, 69))
            .corner_radius(7),
    )
    .clicked()
}

fn format_hms(total_secs: i64) -> String {
    let secs = total_secs.max(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_arabic".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/NotoSansArabic-Regular.ttf"
        ))),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("noto_arabic".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("noto_arabic".to_owned());
    ctx.set_fonts(fonts);
}

fn fetch_hijri_blocking(date_str: &str) -> Option<HijriInfo> {
    let url = format!("http://api.aladhan.com/v1/gToH/{date_str}");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let text = client.get(url).send().ok()?.text().ok()?;
    let data: Value = serde_json::from_str(&text).ok()?;
    if data.get("code").and_then(|v| v.as_i64()) != Some(200) {
        return None;
    }
    let hijri = data.get("data")?.get("hijri")?;
    let day = hijri.get("day")?.as_str()?.to_string();
    let year = hijri.get("year")?.as_str()?.to_string();
    let month = hijri.get("month")?;
    let month_en = month.get("en")?.as_str()?.to_string();
    let month_ar = month.get("ar")?.as_str()?.to_string();
    Some(HijriInfo {
        day,
        month_en,
        month_ar,
        year,
    })
}
