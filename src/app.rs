use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder,
};
use serde_json::Value;

use crate::config::{
    self, NotificationSettings, Settings, default_iqama, ensure_iqama_config, load_notifications,
    load_settings, save_iqama, save_notifications, save_settings,
};
use crate::constants::{find_city, tr_country};
use crate::database::{
    DbInfo, check_internet, get_db_info, get_today_prayer_times, update_all_cities,
};
use crate::design::ic;
use crate::design::{
    self, Pal, Weight, badge, font, icon_badge, icon_font, icon_rich, paint_text, rich, with_alpha,
    wrapped_galley,
};
use crate::dialogs::{self, CityPicker, PRAYER_ICONS, PRAYERS, SettingsAction, SettingsState};
use crate::notify;
use crate::translations::{tr, tr_city, tr_day, tr_month, tr_prayer};
use crate::tray::{TrayCommand, TrayService, TraySnapshot, TrayStatus};
use crate::types::PrayerTimes;
use crate::views::{self, MonthlyState, TimezoneState, WeeklyState};

const TRAY_NOTICE_DELAY: Duration = Duration::from_millis(1500);
const MINI_BAR_WIDTH: f32 = 344.0;
const MINI_BAR_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Today,
    Monthly,
    Weekly,
    World,
}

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

#[derive(Clone)]
struct InfoModal {
    icon: &'static str,
    title: String,
    body: String,
}

#[derive(Clone, Copy, Debug)]
struct PrayerProgress {
    next: &'static str,
    next_min: i32,
    prev: &'static str,
    prev_min: i32,
    remaining_secs: i64,
    fraction: f32,
}

pub enum WorkerMsg {
    Loaded(PrayerTimes),
    LoadError(String),
    DbRefreshNeeded,
    DbProgress(usize, usize),
    DbDone {
        offline: bool,
        error: Option<String>,
    },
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
    pal: Pal,
    view: View,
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
    show_city_modal: bool,
    city_picker_modal: CityPicker,
    show_world_city_modal: bool,
    world_city_picker: CityPicker,
    monthly_state: Option<MonthlyState>,
    weekly_state: Option<WeeklyState>,
    timezone_state: Option<TimezoneState>,
    info_modal: Option<InfoModal>,
    db_info: DbInfo,
    db_day_counter: u32,
    tracker: NotificationTracker,
    last_day: String,
    tray: TrayService,
    tray_rx: Receiver<TrayCommand>,
    last_tray_status: TrayStatus,
    tray_unavailable_since: Option<Instant>,
    tray_notice_pending: bool,
    ipc_rx: Receiver<()>,
    last_tray_update: Instant,
    monitor_size: [f32; 2],
    mini_pos: Option<[f32; 2]>,
    quitting: bool,
    show_requested: bool,
}

impl SalahApp {
    pub fn new(cc: &eframe::CreationContext<'_>, ipc_rx: Receiver<()>) -> Self {
        let ctx = &cc.egui_ctx;
        design::setup_fonts(ctx);

        let config_exists = config::config_exists();
        let settings = load_settings();
        let pal = Pal::from_theme(&settings.theme);
        design::apply_style(ctx, &pal);

        let iqama = ensure_iqama_config();
        let notifications = load_notifications();
        let db_info = get_db_info();
        let db_day_counter = config::get_day_counter();
        let (tx, rx) = channel();
        let (tray_tx, tray_rx) = channel();
        let tray = TrayService::spawn(tray_tx);
        let last_tray_status = tray.status();
        let tray_unavailable_since = if last_tray_status.is_available() {
            None
        } else {
            Some(Instant::now())
        };
        let tray_notice_pending = !last_tray_status.is_available();
        if tray_notice_pending {
            eprintln!("Salah Times: tray unavailable at startup: {last_tray_status:?}");
        }

        let mut app = Self {
            welcome_picker: CityPicker::new(&settings.city),
            city_picker_modal: CityPicker::new(&settings.city),
            show_world_city_modal: false,
            world_city_picker: CityPicker::new(""),
            settings,
            pal,
            view: View::Today,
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
            show_city_modal: false,
            monthly_state: None,
            weekly_state: None,
            timezone_state: None,
            info_modal: None,
            db_info,
            db_day_counter,
            tracker: NotificationTracker::new(),
            last_day: Local::now().format("%d/%m/%Y").to_string(),
            tray,
            tray_rx,
            last_tray_status,
            tray_unavailable_since,
            tray_notice_pending,
            ipc_rx,
            last_tray_update: Instant::now(),
            monitor_size: [0.0, 0.0],
            mini_pos: None,
            quitting: false,
            show_requested: false,
        };
        app.load_prayer_times(ctx);
        app.fetch_hijri();
        app
    }

    fn today_key() -> String {
        Local::now().format("%d/%m").to_string()
    }

    fn refresh_db_snapshot(&mut self) {
        self.db_info = get_db_info();
        self.db_day_counter = config::get_day_counter();
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.settings.theme = if self.settings.theme == "dark" {
            "light".to_string()
        } else {
            "dark".to_string()
        };
        save_settings(&self.settings);
        self.pal = Pal::from_theme(&self.settings.theme);
        design::apply_style(ctx, &self.pal);
        ctx.request_repaint();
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
                    self.refresh_db_snapshot();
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
                    self.refresh_db_snapshot();
                    if offline {
                        let info = self.db_info.clone();
                        let lang = self.settings.language.clone();
                        let body = tr(&lang, "no_internet_msg")
                            .replacen("{}", &info.cities.to_string(), 1)
                            .replacen("{}", &info.first_date, 1)
                            .replacen("{}", &info.last_date, 1);
                        self.info_modal = Some(InfoModal {
                            icon: ic::CLOUD_OFF,
                            title: tr(&lang, "no_internet_title"),
                            body,
                        });
                    } else if let Some(e) = error {
                        self.info_modal = Some(InfoModal {
                            icon: ic::WARNING,
                            title: "Database update".to_string(),
                            body: e,
                        });
                    } else {
                        self.loading = false;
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
        let now_secs = now.num_seconds_from_midnight() as i64;
        for prayer in PRAYERS {
            if let Some(t) = pt.minutes(prayer) {
                if (t as i64) * 60 > now_secs {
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

    fn next_progress(&self) -> Option<PrayerProgress> {
        let pt = self.prayer_times.as_ref()?;
        let now = Local::now();
        let now_secs = now.num_seconds_from_midnight() as i64;

        let mut chosen: Option<(usize, i64)> = None;
        for (i, prayer) in PRAYERS.iter().enumerate() {
            if let Some(m) = pt.minutes(prayer) {
                let next_abs = m as i64 * 60;
                if next_abs > now_secs {
                    chosen = Some((i, next_abs));
                    break;
                }
            }
        }
        let (next_idx, next_abs) = match chosen {
            Some(v) => v,
            None => {
                let m = pt.minutes("Fajr")?;
                (0, m as i64 * 60 + 86_400)
            }
        };
        let next = PRAYERS[next_idx];
        let next_min = pt.minutes(next)?;
        let prev_idx = if next_idx == 0 {
            PRAYERS.len() - 1
        } else {
            next_idx - 1
        };
        let prev = PRAYERS[prev_idx];
        let prev_min = pt.minutes(prev)?;
        let mut prev_abs = prev_min as i64 * 60 + (next_abs / 86_400) * 86_400;
        while prev_abs >= next_abs {
            prev_abs -= 86_400;
        }
        let total = (next_abs - prev_abs).max(60);
        let remaining = (next_abs - now_secs).max(0);
        let elapsed = (now_secs - prev_abs).max(0);
        let fraction = (elapsed as f32 / total as f32).clamp(0.0, 1.0);
        Some(PrayerProgress {
            next,
            next_min,
            prev,
            prev_min,
            remaining_secs: remaining,
            fraction,
        })
    }

    fn countdown_to_next(&self) -> String {
        self.next_progress()
            .map(|p| format_hms(p.remaining_secs))
            .unwrap_or_else(|| "00:00:00".to_string())
    }

    fn iqama_delay(&self, prayer: &str) -> i64 {
        self.iqama
            .get(prayer)
            .copied()
            .unwrap_or_else(|| default_iqama().get(prayer).copied().unwrap_or(15))
    }

    fn iqama_minutes(&self, prayer: &str) -> Option<i32> {
        let pt = self.prayer_times.as_ref()?;
        let m = pt.minutes(prayer)?;
        Some((m + self.iqama_delay(prayer) as i32).rem_euclid(24 * 60))
    }

    /// While the Adhan of the current prayer has been called but its Iqama has
    /// not arrived yet, returns `(prayer, iqama clock minutes, seconds left)`.
    fn iqama_active(&self) -> Option<(&'static str, i32, i64)> {
        let pt = self.prayer_times.as_ref()?;
        let current = self.current_prayer()?;
        let prayer_min = pt.minutes(current)?;
        let delay = self.iqama_delay(current);
        let iqama_secs = (prayer_min as i64 + delay) * 60;
        let now_secs = Local::now().num_seconds_from_midnight() as i64;
        let adhan_secs = prayer_min as i64 * 60;
        if now_secs >= adhan_secs && now_secs < iqama_secs {
            Some((
                current,
                (prayer_min + delay as i32).rem_euclid(24 * 60),
                iqama_secs - now_secs,
            ))
        } else {
            None
        }
    }

    fn iqama_text(&self, lang: &str) -> String {
        let Some((current, _, remaining)) = self.iqama_active() else {
            return String::new();
        };
        let name = tr_prayer(lang, current);
        let h = remaining / 3600;
        let m = (remaining % 3600) / 60;
        let s = remaining % 60;
        let template = tr(lang, "iqama_time");
        template
            .replacen("{}", &name, 1)
            .replacen("{:02d}", &format!("{h:02}"), 1)
            .replacen("{:02d}", &format!("{m:02}"), 1)
            .replacen("{:02d}", &format!("{s:02}"), 1)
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
            HijriState::Approx(year) => {
                tr(lang, "hijri_approx").replacen("{}", &year.to_string(), 1)
            }
        }
    }

    fn translated_date(&self, lang: &str) -> String {
        let now = Local::now();
        let day = tr_day(lang, now.weekday().num_days_from_monday() as usize);
        let month = tr_month(lang, now.month0() as usize);
        match lang {
            "ar" => format!("{}، {} {} {}", day, now.day(), month, now.year()),
            "fr" => format!("{} {} {} {}", day, now.day(), month, now.year()),
            _ => format!("{}, {} {}, {}", day, month, now.day(), now.year()),
        }
    }

    fn greeting(&self, lang: &str) -> String {
        let hour = Local::now().hour();
        if hour < 12 {
            tr(lang, "greeting_morning")
        } else if hour < 17 {
            tr(lang, "greeting_afternoon")
        } else {
            tr(lang, "greeting_evening")
        }
    }

    fn city_label(&self, lang: &str) -> String {
        find_city(&self.settings.city)
            .map(|c| tr_city(c, lang))
            .unwrap_or_else(|| self.settings.city.clone())
    }

    fn country_label(&self, lang: &str) -> String {
        find_city(&self.settings.city)
            .map(|c| tr_country(c.country, lang))
            .unwrap_or_default()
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
            let delay = self.iqama_delay(prayer);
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
                    let last_min = self
                        .tracker
                        .last_repeat_minute
                        .get(prayer)
                        .copied()
                        .unwrap_or(-1);
                    if target > already && target <= max_repeats && last_min != now_min as i64 {
                        self.tracker.repeats_sent.insert(prayer, target);
                        self.tracker
                            .last_repeat_minute
                            .insert(prayer, now_min as i64);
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

    pub fn prepare_window(&self, ctx: &egui::Context) {
        design::setup_fonts(ctx);
        design::apply_style(ctx, &self.pal);
    }

    pub fn is_quitting(&self) -> bool {
        self.quitting
    }

    pub fn take_show_request(&mut self) -> bool {
        let requested = self.show_requested;
        self.show_requested = false;
        requested
    }

    pub fn hidden_tick(&mut self, ctx: &egui::Context) {
        self.tick(ctx, false);
    }

    pub fn mini_bar_enabled(&self) -> bool {
        self.settings.mini_bar
    }

    pub fn wants_window(&self) -> bool {
        self.show_requested || self.quitting
    }

    /// Initial position for the compact countdown bar: just below the top
    /// panel at the right edge of the primary monitor. The bar can be dragged.
    pub fn mini_window_position(&self) -> [f32; 2] {
        if let Some(pos) = self.mini_pos {
            return pos;
        }
        let width = self.monitor_size[0];
        if width > 0.0 {
            [(width - MINI_BAR_WIDTH - 16.0).max(8.0), 48.0]
        } else {
            [40.0, 40.0]
        }
    }

    pub fn mini_window_size() -> [f32; 2] {
        [MINI_BAR_WIDTH, MINI_BAR_HEIGHT]
    }

    fn open_main_from_mini(&mut self) {
        self.show_requested = true;
    }

    fn open_settings_from_mini(&mut self) {
        self.settings_state = None;
        self.show_settings = true;
        self.show_requested = true;
    }

    /// Draw the compact always-on-top bar shown while the main window is
    /// hidden. It displays the same localized next-prayer/Iqama label as the
    /// tray label, independent of whether the desktop panel supports labels.
    pub fn draw_mini_bar(&mut self, ui: &mut Ui, ctx: &egui::Context, icon: &egui::TextureHandle) {
        let lang = self.settings.language.clone();
        let snapshot = self.build_tray_snapshot();
        let label = if snapshot.label.is_empty() {
            "Salah Times".to_string()
        } else {
            snapshot.label.clone()
        };
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            if rect.min.x.is_finite() && rect.min.y.is_finite() {
                self.mini_pos = Some([rect.min.x, rect.min.y]);
            }
        }

        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let bg = if resp.hovered() {
            Color32::from_rgb(0x12, 0x3C, 0x30)
        } else {
            Color32::from_rgb(0x0A, 0x2C, 0x23)
        };
        let border = Color32::from_rgba_unmultiplied(0xD8, 0xB5, 0x74, 110);
        let text_color = Color32::from_rgb(0xF4, 0xF0, 0xE7);
        let badge_bg = Color32::from_rgb(0xF4, 0xF0, 0xE7);
        painter.rect_filled(rect, 12.0, bg);
        painter.rect_stroke(rect, 12.0, Stroke::new(1.0, border), StrokeKind::Inside);

        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.center().y - 14.0),
            egui::vec2(28.0, 28.0),
        );
        painter.rect_filled(badge_rect, 8.0, badge_bg);
        let icon_rect = badge_rect.shrink(3.0);
        painter.image(
            icon.id(),
            icon_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        let text_x = badge_rect.right() + 10.0;
        let text_w = (rect.right() - text_x - 12.0).max(40.0);
        let mut size = 14.0;
        let mut galley = design::text_galley(
            &painter,
            &label,
            font(Weight::SemiBold, size, &lang),
            text_color,
        );
        while galley.size().x > text_w && size > 10.0 {
            size -= 0.5;
            galley = design::text_galley(
                &painter,
                &label,
                font(Weight::SemiBold, size, &lang),
                text_color,
            );
        }
        let galley_rect =
            Align2::LEFT_CENTER.anchor_size(egui::pos2(text_x, rect.center().y), galley.size());
        painter.galley(galley_rect.min, galley, text_color);

        let tip = format!("{}\n{}", snapshot.tooltip, tr(&lang, "mini_hint"));
        let resp = resp.on_hover_text(tip);
        if resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if resp.clicked() {
            self.open_main_from_mini();
        }
        if resp.secondary_clicked() {
            self.open_settings_from_mini();
        }
        if resp.middle_clicked() {
            self.loading = false;
            self.load_prayer_times(ctx);
        }
    }

    fn request_window_show(&mut self, ctx: &egui::Context, window_open: bool) {
        self.show_requested = true;
        if window_open {
            // Recreate the window from the persistent app state on the next
            // loop iteration. This brings it to the front and restores it
            // reliably on every backend (including Wayland where focus/show
            // commands are not available through winit).
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn handle_tray_commands(&mut self, ctx: &egui::Context, window_open: bool) {
        while self.ipc_rx.try_recv().is_ok() {
            self.request_window_show(ctx, window_open);
        }
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCommand::Show => {
                    self.request_window_show(ctx, window_open);
                }
                TrayCommand::ShowSettings => {
                    if self.settings_state.is_none() {
                        self.settings_state = Some(SettingsState::new(
                            &self.settings,
                            &self.iqama,
                            &self.notifications,
                            self.tray.status(),
                        ));
                    }
                    self.show_settings = true;
                    self.request_window_show(ctx, window_open);
                }
                TrayCommand::Refresh => {
                    self.loading = false;
                    self.load_prayer_times(ctx);
                }
                TrayCommand::Quit => {
                    self.quitting = true;
                    if window_open {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn build_tray_snapshot(&self) -> TraySnapshot {
        let lang = self.settings.language.clone();
        let city_name = self.city_label(&lang);
        let date_line = self.translated_date(&lang);
        let current = self.current_prayer();
        let pt = self.prayer_times.as_ref();
        let mut prayer_lines = Vec::new();
        if let Some(pt) = pt {
            for prayer in PRAYERS {
                if pt.minutes(prayer).is_some() {
                    let marker = if current == Some(prayer) { "  •" } else { "" };
                    prayer_lines.push(format!(
                        "{}: {}{}",
                        tr_prayer(&lang, prayer),
                        pt.time_string(prayer),
                        marker
                    ));
                }
            }
        }
        let progress = self.next_progress();
        let next_line = if let Some(progress) = progress {
            let now = Local::now();
            let now_min = now.hour() as i32 * 60 + now.minute() as i32;
            let name = tr_prayer(&lang, progress.next);
            let time = format_minutes(progress.next_min);
            if progress.next_min <= now_min && progress.next == "Fajr" {
                format!(
                    "{}: {} ({}) {}",
                    tr(&lang, "next_prayer"),
                    name,
                    tr(&lang, "tomorrow"),
                    time
                )
            } else {
                format!("{}: {} {}", tr(&lang, "next_prayer"), name, time)
            }
        } else {
            tr(&lang, "no_prayer_data").to_string()
        };
        let countdown = if self.prayer_times.is_some() {
            self.countdown_to_next()
        } else {
            "00:00:00".to_string()
        };
        let active_iqama = self.iqama_active();
        let headline = if let Some((current, iqama_at, remaining)) = active_iqama {
            format!(
                "{} · {} {} · {}",
                tr_prayer(&lang, current),
                tr(&lang, "iqama"),
                format_minutes(iqama_at),
                tr(&lang, "tray_left").replacen("{}", &format_hms(remaining), 1)
            )
        } else if let Some(p) = progress {
            format!(
                "{} · {}",
                tr_prayer(&lang, p.next),
                tr(&lang, "tray_left").replacen("{}", &format_hms(p.remaining_secs), 1)
            )
        } else {
            String::new()
        };
        // Compact summary for the panel label next to the tray icon.
        let label = if let Some((current, iqama_at, remaining)) = active_iqama {
            format!(
                "{} · {} {} · {}",
                tr_prayer(&lang, current),
                tr(&lang, "iqama"),
                format_minutes(iqama_at),
                format_hms(remaining)
            )
        } else if let Some(p) = progress {
            format!(
                "{} · {}",
                tr_prayer(&lang, p.next),
                format_hms(p.remaining_secs)
            )
        } else {
            String::new()
        };
        let label_guide = if lang == "ar" {
            "المغرب · الإقامة 88:88 · 88:88:88".to_string()
        } else {
            "Maghrib · Iqama 88:88 · 88:88:88".to_string()
        };
        let rtl = lang == "ar";
        let action_refresh = tr(&lang, "tray_refresh");
        let action_settings = tr(&lang, "tray_settings");
        let action_show = tr(&lang, "tray_show");
        let action_quit = tr(&lang, "tray_quit");
        let iqama_line = match active_iqama {
            Some((current, iqama_at, remaining)) => format!(
                "⏰ {} {} · {} · {}",
                tr(&lang, "iqama"),
                tr_prayer(&lang, current),
                format_minutes(iqama_at),
                format_hms(remaining)
            ),
            None => String::new(),
        };
        let mut tooltip = format!("Salah Times · {} · {}\n", city_name, date_line);
        tooltip.push_str("────────────────────────\n");
        for line in &prayer_lines {
            tooltip.push_str(line);
            tooltip.push('\n');
        }
        tooltip.push_str("────────────────────────\n");
        tooltip.push_str(&next_line);
        tooltip.push('\n');
        if !iqama_line.is_empty() {
            tooltip.push_str(&iqama_line);
            tooltip.push('\n');
        }
        tooltip.push_str(&format!("{}: {countdown}", tr(&lang, "time_left")));
        TraySnapshot {
            city_name,
            date_line,
            headline,
            label,
            label_guide,
            rtl,
            action_refresh,
            action_settings,
            action_show,
            action_quit,
            prayer_lines,
            next_line,
            countdown,
            iqama_line,
            tooltip,
        }
    }

    fn update_tray(&mut self) {
        if !self.tray.is_available() || self.last_tray_update.elapsed() < Duration::from_millis(900)
        {
            return;
        }
        self.last_tray_update = Instant::now();
        let snapshot = self.build_tray_snapshot();
        self.tray.update(snapshot);
    }

    fn reset_location_dependent_state(&mut self) {
        self.prayer_times = None;
        self.error_message = None;
        self.monthly_state = None;
        self.weekly_state = None;
        self.timezone_state = None;
        self.tracker = NotificationTracker::new();
    }

    fn apply_city_change(&mut self, ctx: &egui::Context, city: String) {
        if city == self.settings.city {
            return;
        }
        self.settings.city = city;
        save_settings(&self.settings);
        self.reset_location_dependent_state();
        self.loading = false;
        self.load_prayer_times(ctx);
        ctx.request_repaint();
    }

    fn apply_settings(&mut self, ctx: &egui::Context, outcome: dialogs::SettingsOutcome) {
        let city_changed = self.settings.city != outcome.city;
        self.settings.city = outcome.city;
        self.settings.language = outcome.language;
        self.settings.mini_bar = outcome.mini_bar;
        save_settings(&self.settings);
        save_iqama(&outcome.iqama);
        save_notifications(&outcome.notifications);
        self.iqama = outcome.iqama;
        self.notifications = outcome.notifications;

        if city_changed {
            self.reset_location_dependent_state();
            self.loading = false;
            self.load_prayer_times(ctx);
        }
        ctx.request_repaint();
    }

    // -----------------------------------------------------------------------
    // Sidebar
    // -----------------------------------------------------------------------

    fn draw_sidebar(&mut self, root_ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let current_view = self.view;
        let is_dark = self.settings.theme == "dark";
        let city_name = self.city_label(&lang);
        let country_name = self.country_label(&lang);
        let viewport_w = ctx.viewport_rect().width();
        let viewport_h = ctx.viewport_rect().height();
        let auto_collapsed = viewport_w < 860.0;
        let collapsed = self.settings.sidebar_collapsed || auto_collapsed;
        let tight = viewport_h < 640.0;

        let mut next_view = current_view;
        let mut open_settings = false;
        let mut open_city = false;
        let mut toggle_theme = false;
        let mut toggle_collapse = false;

        let theme_label = format!(
            "{} · {}",
            tr(&lang, "appearance"),
            tr(&lang, if is_dark { "dark_mode" } else { "light_mode" })
        );
        let theme_icon = if is_dark {
            ic::DARK_MODE
        } else {
            ic::LIGHT_MODE
        };

        egui::Panel::left("sidebar")
            .exact_size(if collapsed { 74.0 } else { 228.0 })
            .resizable(false)
            .frame(Frame::NONE.fill(pal.sidebar).inner_margin(Margin {
                left: if collapsed { 12 } else { 18 },
                right: if collapsed { 12 } else { 16 },
                top: if tight { 14 } else { 22 },
                bottom: if tight { 12 } else { 18 },
            }))
            .show(root_ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, if tight { 4.0 } else { 6.0 });

                if collapsed {
                    let brand = 42.0;
                    ui.horizontal(|ui| {
                        let pad = ((ui.available_width() - brand) / 2.0).max(0.0);
                        ui.add_space(pad);
                        icon_badge(
                            ui,
                            brand,
                            pal.sidebar_active,
                            pal.sidebar_accent,
                            ic::MOSQUE,
                        );
                    });
                    ui.add_space(if tight { 8.0 } else { 14.0 });

                    if design::nav_icon(
                        ui,
                        &pal,
                        &lang,
                        ic::DASHBOARD,
                        &tr(&lang, "nav_today"),
                        current_view == View::Today,
                    )
                    .clicked()
                    {
                        next_view = View::Today;
                    }
                    ui.add_space(if tight { 2.0 } else { 6.0 });
                    if design::nav_icon(
                        ui,
                        &pal,
                        &lang,
                        ic::CALENDAR,
                        &tr(&lang, "nav_calendar"),
                        current_view == View::Monthly,
                    )
                    .clicked()
                    {
                        next_view = View::Monthly;
                    }
                    if design::nav_icon(
                        ui,
                        &pal,
                        &lang,
                        ic::WEEK,
                        &tr(&lang, "nav_weekly"),
                        current_view == View::Weekly,
                    )
                    .clicked()
                    {
                        next_view = View::Weekly;
                    }
                    if design::nav_icon(
                        ui,
                        &pal,
                        &lang,
                        ic::WORLD,
                        &tr(&lang, "nav_world"),
                        current_view == View::World,
                    )
                    .clicked()
                    {
                        next_view = View::World;
                    }

                    let reserve = if auto_collapsed { 140.0 } else { 188.0 };
                    let spacer = (ui.available_height() - reserve).max(6.0);
                    ui.add_space(spacer);

                    let loc_tip = format!(
                        "{} · {}, {}",
                        tr(&lang, "location"),
                        city_name,
                        country_name
                    );
                    if design::nav_icon(ui, &pal, &lang, ic::LOCATION, &loc_tip, false).clicked() {
                        open_city = true;
                    }
                    if design::nav_icon(
                        ui,
                        &pal,
                        &lang,
                        ic::SETTINGS,
                        &tr(&lang, "settings"),
                        false,
                    )
                    .clicked()
                    {
                        open_settings = true;
                    }
                    if design::nav_icon(ui, &pal, &lang, theme_icon, &theme_label, false).clicked()
                    {
                        toggle_theme = true;
                    }
                    if !auto_collapsed
                        && design::nav_icon(
                            ui,
                            &pal,
                            &lang,
                            ic::CHEVRON_RIGHT,
                            &tr(&lang, "expand_sidebar"),
                            false,
                        )
                        .clicked()
                    {
                        toggle_collapse = true;
                    }
                } else {
                    // Brand
                    ui.horizontal(|ui| {
                        icon_badge(ui, 44.0, pal.sidebar_active, pal.sidebar_accent, ic::MOSQUE);
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.label(rich("Salah", Weight::Bold, 22.0, pal.sidebar_ink, &lang));
                            ui.add_space(-6.0);
                            ui.label(rich(
                                tr(&lang, "tagline"),
                                Weight::Regular,
                                11.5,
                                pal.sidebar_muted,
                                &lang,
                            ));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if design::sidebar_icon_button(
                                ui,
                                &pal,
                                ic::CHEVRON_LEFT,
                                &tr(&lang, "collapse_sidebar"),
                            )
                            .clicked()
                            {
                                toggle_collapse = true;
                            }
                        });
                    });

                    ui.add_space(if tight { 10.0 } else { 22.0 });
                    ui.label(rich(
                        tr(&lang, "nav_overview"),
                        Weight::SemiBold,
                        10.0,
                        with_alpha(pal.sidebar_muted, 210),
                        &lang,
                    ));
                    if design::nav_item(
                        ui,
                        &pal,
                        &lang,
                        ic::DASHBOARD,
                        &tr(&lang, "nav_today"),
                        current_view == View::Today,
                    )
                    .clicked()
                    {
                        next_view = View::Today;
                    }

                    ui.add_space(if tight { 6.0 } else { 10.0 });
                    ui.label(rich(
                        tr(&lang, "nav_explore"),
                        Weight::SemiBold,
                        10.0,
                        with_alpha(pal.sidebar_muted, 210),
                        &lang,
                    ));
                    if design::nav_item(
                        ui,
                        &pal,
                        &lang,
                        ic::CALENDAR,
                        &tr(&lang, "nav_calendar"),
                        current_view == View::Monthly,
                    )
                    .clicked()
                    {
                        next_view = View::Monthly;
                    }
                    if design::nav_item(
                        ui,
                        &pal,
                        &lang,
                        ic::WEEK,
                        &tr(&lang, "nav_weekly"),
                        current_view == View::Weekly,
                    )
                    .clicked()
                    {
                        next_view = View::Weekly;
                    }
                    if design::nav_item(
                        ui,
                        &pal,
                        &lang,
                        ic::WORLD,
                        &tr(&lang, "nav_world"),
                        current_view == View::World,
                    )
                    .clicked()
                    {
                        next_view = View::World;
                    }

                    // Push the utility cluster to the bottom of the rail.
                    let reserved = if tight { 164.0 } else { 194.0 };
                    let spacer =
                        (ui.available_height() - reserved).max(if tight { 4.0 } else { 12.0 });
                    ui.add_space(spacer);

                    if sidebar_location_card(ui, &pal, &lang, &city_name, &country_name).clicked() {
                        open_city = true;
                    }

                    ui.add_space(if tight { 2.0 } else { 6.0 });
                    if design::nav_item(
                        ui,
                        &pal,
                        &lang,
                        ic::SETTINGS,
                        &tr(&lang, "settings"),
                        false,
                    )
                    .clicked()
                    {
                        open_settings = true;
                    }

                    if design::nav_item(ui, &pal, &lang, theme_icon, &theme_label, false).clicked()
                    {
                        toggle_theme = true;
                    }
                }
            });

        if next_view != self.view {
            self.view = next_view;
        }
        if toggle_collapse {
            self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
            save_settings(&self.settings);
        }
        if toggle_theme {
            self.toggle_theme(ctx);
        }
        if open_settings {
            self.settings_state = Some(SettingsState::new(
                &self.settings,
                &self.iqama,
                &self.notifications,
                self.tray.status(),
            ));
            self.show_settings = true;
        }
        if open_city {
            self.city_picker_modal = CityPicker::new(&self.settings.city);
            self.show_city_modal = true;
        }
    }

    // -----------------------------------------------------------------------
    // Main panel and pages
    // -----------------------------------------------------------------------

    fn draw_main(&mut self, root_ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let content_w = root_ui.available_width();
        let margin = if content_w < 640.0 {
            Margin {
                left: 16,
                right: 16,
                top: 16,
                bottom: 14,
            }
        } else if content_w < 840.0 {
            Margin {
                left: 20,
                right: 20,
                top: 20,
                bottom: 16,
            }
        } else {
            Margin {
                left: 28,
                right: 28,
                top: 24,
                bottom: 22,
            }
        };
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(pal.bg).inner_margin(margin))
            .show(root_ui, |ui| match self.view {
                View::Today => self.draw_today_page(ui, ctx),
                View::Monthly => self.draw_monthly_page(ui, ctx),
                View::Weekly => self.draw_weekly_page(ui, ctx),
                View::World => self.draw_world_page(ui, ctx),
            });
    }

    fn draw_page_header(&mut self, ui: &mut Ui, ctx: &egui::Context, title: &str, subtitle: &str) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let loading = self.loading;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(rich(title, Weight::Bold, 25.0, pal.ink, &lang));
                ui.add_space(-4.0);
                ui.label(rich(subtitle, Weight::Regular, 13.0, pal.ink_muted, &lang));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if design::icon_button(
                    ui,
                    &pal,
                    if loading { ic::SYNC } else { ic::REFRESH },
                    &tr(&lang, "refresh_now"),
                    loading,
                    !loading,
                )
                .clicked()
                {
                    self.load_prayer_times(ctx);
                }
            });
        });
        ui.add_space(14.0);
    }

    fn draw_today_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let loading = self.loading;

        // Greeting / date header
        let hijri = self.hijri_text(&lang);
        let greeting = self.greeting(&lang);
        let date_line = format!(
            "{}  ·  {}, {}",
            self.translated_date(&lang),
            self.city_label(&lang),
            self.country_label(&lang)
        );
        let compact = ui.available_width() < 600.0;
        if compact {
            ui.horizontal(|ui| {
                ui.label(rich(greeting, Weight::Bold, 23.0, pal.ink, &lang));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if design::icon_button(
                        ui,
                        &pal,
                        if loading { ic::SYNC } else { ic::REFRESH },
                        &tr(&lang, "refresh_now"),
                        loading,
                        !loading,
                    )
                    .clicked()
                    {
                        self.load_prayer_times(ctx);
                    }
                });
            });
            ui.add_space(-2.0);
            ui.label(rich(date_line, Weight::Regular, 12.0, pal.ink_muted, &lang));
            if !hijri.is_empty() {
                ui.add_space(4.0);
                badge(
                    ui,
                    &lang,
                    &hijri,
                    Some(ic::MOSQUE),
                    pal.surface,
                    pal.ink_soft,
                );
            }
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(rich(greeting, Weight::Bold, 26.0, pal.ink, &lang));
                    ui.add_space(-4.0);
                    ui.label(rich(date_line, Weight::Regular, 12.5, pal.ink_muted, &lang));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if design::icon_button(
                        ui,
                        &pal,
                        if loading { ic::SYNC } else { ic::REFRESH },
                        &tr(&lang, "refresh_now"),
                        loading,
                        !loading,
                    )
                    .clicked()
                    {
                        self.load_prayer_times(ctx);
                    }
                    ui.add_space(2.0);
                    if !hijri.is_empty() {
                        badge(
                            ui,
                            &lang,
                            &hijri,
                            Some(ic::MOSQUE),
                            pal.surface,
                            pal.ink_soft,
                        );
                    }
                });
            });
        }

        ui.add_space(if compact { 8.0 } else { 14.0 });

        ScrollArea::vertical()
            .id_salt("today_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(err) = self.error_message.clone() {
                    draw_error_banner(ui, &pal, &lang, &err);
                    ui.add_space(12.0);
                }

                self.draw_hero(ui, &lang);
                ui.add_space(8.0);

                // Prayer times heading
                ui.horizontal(|ui| {
                    ui.label(rich(
                        tr(&lang, "prayer_times"),
                        Weight::SemiBold,
                        16.0,
                        pal.ink,
                        &lang,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rich(
                            format!("{}  ·  {}", tr(&lang, "today"), self.city_label(&lang)),
                            Weight::Regular,
                            12.0,
                            pal.ink_muted,
                            &lang,
                        ));
                    });
                });
                ui.add_space(4.0);
                self.draw_prayer_cards(ui, &lang);

                ui.add_space(6.0);
                let avail = ui.available_width();
                if avail >= 640.0 {
                    let gap = 16.0;
                    let left_w = ((avail - gap) * 0.56).floor();
                    let right_w = avail - gap - left_w;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 10.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(left_w);
                                self.draw_iqama_card(ui, &lang);
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 10.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(right_w);
                                self.draw_data_card(ui, ctx, &lang);
                            },
                        );
                    });
                } else {
                    self.draw_iqama_card(ui, &lang);
                    ui.add_space(10.0);
                    self.draw_data_card(ui, ctx, &lang);
                }
            });
    }

    fn draw_hero(&self, ui: &mut Ui, lang: &str) {
        let pal = self.pal;
        let width = ui.available_width();
        let compact = width < 620.0;
        let height = if compact { 236.0 } else { 252.0 };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
        let painter = ui.painter_at(rect);

        // Card base + layered glow on the right.
        painter.rect_filled(rect, 22.0, pal.hero_start);
        let ring_center = egui::pos2(rect.right() - 124.0, rect.center().y);
        if !compact {
            for i in (0..7).rev() {
                let radius = 34.0 + i as f32 * 14.0;
                let alpha = (7 - i) as u8 * 3 + 2;
                painter.circle_filled(ring_center, radius, with_alpha(pal.hero_end, alpha));
            }
            painter.circle_stroke(
                ring_center,
                62.0,
                Stroke::new(1.0, with_alpha(pal.hero_ink, 24)),
            );
            painter.circle_stroke(
                ring_center,
                88.0,
                Stroke::new(1.0, with_alpha(pal.hero_ink, 16)),
            );
        } else {
            for i in (0..5).rev() {
                let radius = 30.0 + i as f32 * 16.0;
                let alpha = (5 - i) as u8 * 3 + 2;
                painter.circle_filled(
                    egui::pos2(rect.right() - 10.0, rect.top() + 10.0),
                    radius,
                    with_alpha(pal.hero_end, alpha),
                );
            }
        }

        let progress = self.next_progress();
        let fraction = progress.map(|p| p.fraction).unwrap_or(0.0);
        let remaining = progress.map(|p| p.remaining_secs).unwrap_or(0);
        let (hours, minutes, seconds) = split_hms(remaining);

        if !compact {
            // Progress ring + centre label.
            let ring_radius = 58.0;
            design::progress_ring(
                ui,
                ring_center,
                ring_radius,
                fraction,
                10.0,
                with_alpha(pal.hero_ink, 30),
                pal.sidebar_accent,
            );
            painter.circle_filled(ring_center, 45.0, with_alpha(pal.hero_ink, 14));
            paint_text(
                &painter,
                egui::pos2(ring_center.x, ring_center.y - 5.0),
                Align2::CENTER_CENTER,
                &format!("{}%", (fraction * 100.0).round() as i32),
                font(Weight::Bold, 26.0, "en"),
                pal.hero_ink,
            );
            paint_text(
                &painter,
                egui::pos2(ring_center.x, ring_center.y + 18.0),
                Align2::CENTER_CENTER,
                &tr(lang, "elapsed"),
                font(Weight::Medium, 10.0, lang),
                pal.hero_muted,
            );
        } else {
            paint_text(
                &painter,
                egui::pos2(rect.right() - 22.0, rect.top() + 32.0),
                Align2::RIGHT_CENTER,
                &format!("{}%", (fraction * 100.0).round() as i32),
                font(Weight::Bold, 20.0, "en"),
                pal.hero_ink,
            );
            paint_text(
                &painter,
                egui::pos2(rect.right() - 22.0, rect.top() + 50.0),
                Align2::RIGHT_CENTER,
                &tr(lang, "elapsed"),
                font(Weight::Medium, 9.5, lang),
                pal.hero_muted,
            );
        }

        let left_w = if compact {
            width - 52.0
        } else {
            width - 52.0 - 192.0
        };
        let inner = rect.shrink2(egui::vec2(26.0, 20.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing = egui::vec2(10.0, 0.0);
        child.set_width(left_w);

        // Eyebrow badge
        badge(
            &mut child,
            lang,
            &tr(lang, "next_prayer"),
            Some(ic::AUTO_AWESOME),
            with_alpha(pal.hero_ink, 26),
            pal.hero_ink,
        );
        child.add_space(2.0);

        // Next prayer title + clock time
        if let Some(p) = progress {
            child.horizontal(|ui| {
                ui.label(rich(
                    tr_prayer(lang, p.next),
                    Weight::Bold,
                    if compact { 28.0 } else { 34.0 },
                    pal.hero_ink,
                    lang,
                ));
                ui.add_space(2.0);
                ui.label(rich(
                    format_minutes(p.next_min),
                    Weight::Medium,
                    if compact { 17.0 } else { 19.0 },
                    pal.hero_muted,
                    lang,
                ));
            });
        } else if self.loading {
            child.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(24.0).color(pal.hero_ink));
                ui.label(rich(
                    tr(lang, "loading_prayers"),
                    Weight::SemiBold,
                    16.0,
                    pal.hero_muted,
                    lang,
                ));
            });
        } else {
            child.label(rich("—", Weight::Bold, 32.0, pal.hero_ink, lang));
        }

        child.add_space(2.0);

        // Countdown numbers
        let unit_size = if compact { 31.0 } else { 36.0 };
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if compact { 8.0 } else { 10.0 };
            hero_time_unit(
                ui,
                lang,
                &format!("{hours:02}"),
                &tr(lang, "hours"),
                pal.hero_ink,
                pal.hero_muted,
                unit_size,
            );
            hero_colon(ui, &pal, unit_size * 0.72);
            hero_time_unit(
                ui,
                lang,
                &format!("{minutes:02}"),
                &tr(lang, "minutes"),
                pal.hero_ink,
                pal.hero_muted,
                unit_size,
            );
            hero_colon(ui, &pal, unit_size * 0.72);
            hero_time_unit(
                ui,
                lang,
                &format!("{seconds:02}"),
                &tr(lang, "seconds"),
                pal.hero_ink,
                pal.hero_muted,
                unit_size,
            );
        });

        child.add_space(8.0);

        // Progress bar between previous and next prayer
        if let Some(p) = progress {
            design::progress_bar(
                &mut child,
                p.fraction,
                6.0,
                with_alpha(pal.hero_ink, 28),
                pal.sidebar_accent,
            );
            child.add_space(2.0);
            child.horizontal(|ui| {
                ui.label(rich(
                    format!("{} {}", tr_prayer(lang, p.prev), format_minutes(p.prev_min)),
                    Weight::Medium,
                    11.0,
                    pal.hero_muted,
                    lang,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(rich(
                        format!("{} {}", tr_prayer(lang, p.next), format_minutes(p.next_min)),
                        Weight::Medium,
                        11.0,
                        pal.hero_muted,
                        lang,
                    ));
                });
            });
        } else {
            design::progress_bar(
                &mut child,
                0.0,
                6.0,
                with_alpha(pal.hero_ink, 24),
                pal.sidebar_accent,
            );
        }

        child.add_space(6.0);

        let gold_light = Color32::from_rgb(0xF3, 0xD8, 0xA4);
        let iqama = self.iqama_text(lang);
        if !iqama.is_empty() {
            child.horizontal(|ui| {
                badge(
                    ui,
                    lang,
                    &iqama,
                    Some(ic::ALARM),
                    with_alpha(pal.sidebar_accent, 46),
                    gold_light,
                );
            });
        } else if let Some(p) = progress {
            if let Some(iqama_min) = self.iqama_minutes(p.next) {
                let delay = self.iqama_delay(p.next);
                let text = tr(lang, "iqama_at")
                    .replacen("{}", &format_minutes(iqama_min), 1)
                    .replacen("{}", &delay.to_string(), 1);
                child.horizontal(|ui| {
                    ui.label(icon_rich(ic::ALARM, 15.0, pal.sidebar_accent));
                    ui.label(rich(text, Weight::Medium, 12.0, gold_light, lang));
                });
            }
        }
    }

    fn draw_prayer_cards(&self, ui: &mut Ui, lang: &str) {
        let pal = self.pal;
        let gap = 12.0;
        let avail = ui.available_width();
        let cols: usize = if avail >= 640.0 {
            5
        } else if avail >= 380.0 {
            3
        } else {
            2
        };
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32)
            .floor()
            .max(108.0);
        let height = 132.0;
        let current = self.current_prayer();
        let next = self.next_prayer();
        let pt = self.prayer_times.as_ref();

        for row_start in (0..PRAYERS.len()).step_by(cols) {
            if row_start > 0 {
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for col in 0..cols {
                    let i = row_start + col;
                    if i >= PRAYERS.len() {
                        break;
                    }
                    if col > 0 {
                        ui.add_space(gap);
                    }
                    let prayer = &PRAYERS[i];
                    let is_current = current == Some(*prayer);
                    let is_next = !is_current && next == Some(*prayer);
                    let (fill, border, name_color, time_color, sub_color, badge_bg, badge_fg) =
                        if is_current {
                            (
                                pal.primary,
                                pal.primary_hi,
                                pal.on_primary,
                                pal.on_primary,
                                with_alpha(pal.on_primary, 185),
                                with_alpha(pal.on_primary, 30),
                                pal.on_primary,
                            )
                        } else if is_next {
                            (
                                pal.surface,
                                pal.accent,
                                pal.ink_soft,
                                pal.ink,
                                pal.ink_muted,
                                pal.accent_soft,
                                pal.accent_ink,
                            )
                        } else {
                            (
                                pal.surface,
                                pal.border,
                                pal.ink_soft,
                                pal.ink,
                                pal.ink_muted,
                                pal.surface_alt,
                                pal.primary,
                            )
                        };

                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(card_w, height), Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 16.0, fill);
                    painter.rect_stroke(
                        rect,
                        16.0,
                        Stroke::new(if is_next { 1.6 } else { 1.0 }, border),
                        StrokeKind::Inside,
                    );

                    // Icon badge
                    let badge_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 14.0, rect.top() + 14.0),
                        egui::vec2(34.0, 34.0),
                    );
                    painter.rect_filled(badge_rect, 10.0, badge_bg);
                    painter.text(
                        badge_rect.center(),
                        Align2::CENTER_CENTER,
                        PRAYER_ICONS[i],
                        icon_font(19.0),
                        badge_fg,
                    );

                    // State label
                    if is_current || is_next {
                        let label = if is_current {
                            tr(lang, "now")
                        } else {
                            tr(lang, "next")
                        };
                        let tag_color = if is_current {
                            with_alpha(pal.on_primary, 205)
                        } else {
                            pal.accent_ink
                        };
                        paint_text(
                            &painter,
                            egui::pos2(rect.right() - 14.0, rect.top() + 31.0),
                            Align2::RIGHT_CENTER,
                            &label.to_uppercase(),
                            font(Weight::SemiBold, 9.0, lang),
                            tag_color,
                        );
                    }

                    paint_text(
                        &painter,
                        egui::pos2(rect.left() + 14.0, rect.top() + 72.0),
                        Align2::LEFT_CENTER,
                        &tr_prayer(lang, prayer),
                        font(Weight::SemiBold, 13.5, lang),
                        name_color,
                    );
                    let time_text = pt
                        .map(|p| p.time_string(prayer))
                        .unwrap_or_else(|| "--:--".to_string());
                    paint_text(
                        &painter,
                        egui::pos2(rect.left() + 14.0, rect.top() + 98.0),
                        Align2::LEFT_CENTER,
                        &time_text,
                        font(Weight::Bold, 24.0, lang),
                        time_color,
                    );
                    if let Some(iqama_min) = self.iqama_minutes(prayer) {
                        paint_text(
                            &painter,
                            egui::pos2(rect.left() + 14.0, rect.top() + 119.0),
                            Align2::LEFT_CENTER,
                            &format!("{} {}", tr(lang, "iqama"), format_minutes(iqama_min)),
                            font(Weight::Regular, 11.0, lang),
                            sub_color,
                        );
                    }
                }
            });
        }
    }

    fn draw_iqama_card(&self, ui: &mut Ui, lang: &str) {
        let pal = self.pal;
        let current = self.current_prayer();
        let next = self.next_prayer();
        let data: Vec<(String, String)> = PRAYERS
            .iter()
            .map(|p| {
                (
                    tr_prayer(lang, p),
                    self.iqama_minutes(p)
                        .map(format_minutes)
                        .unwrap_or_else(|| "--:--".to_string()),
                )
            })
            .collect();

        Frame::NONE
            .fill(pal.surface)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(18.0)
            .inner_margin(Margin::same(18))
            .shadow(design::shadow_soft(&pal))
            .show(ui, |ui| {
                ui.set_min_height(124.0);
                ui.horizontal(|ui| {
                    icon_badge(ui, 30.0, pal.primary_soft, pal.primary, ic::SCHEDULE);
                    ui.vertical(|ui| {
                        ui.label(rich(
                            tr(lang, "iqama_times"),
                            Weight::SemiBold,
                            14.0,
                            pal.ink,
                            lang,
                        ));
                        ui.add_space(-4.0);
                        ui.label(rich(
                            tr(lang, "iqama_times_sub"),
                            Weight::Regular,
                            11.5,
                            pal.ink_muted,
                            lang,
                        ));
                    });
                });
                ui.add_space(6.0);
                let avail = ui.available_width();
                let col_w = avail / 5.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (i, (name, iqama_time)) in data.iter().enumerate() {
                        ui.allocate_ui_with_layout(
                            egui::vec2(col_w, 62.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.set_width(col_w);
                                ui.vertical_centered(|ui| {
                                    let color = if current == Some(PRAYERS[i]) {
                                        pal.primary
                                    } else if next == Some(PRAYERS[i]) {
                                        pal.accent_ink
                                    } else {
                                        pal.ink_muted
                                    };
                                    ui.label(icon_rich(PRAYER_ICONS[i], 17.0, color));
                                    ui.add_space(-2.0);
                                    ui.label(rich(name, Weight::Medium, 11.0, pal.ink_muted, lang));
                                    ui.add_space(-4.0);
                                    ui.label(rich(
                                        iqama_time,
                                        Weight::SemiBold,
                                        14.0,
                                        pal.ink,
                                        lang,
                                    ));
                                });
                            },
                        );
                    }
                });
            });
    }

    fn draw_data_card(&mut self, ui: &mut Ui, ctx: &egui::Context, lang: &str) {
        let pal = self.pal;
        let refreshing = self.refreshing_db;
        let progress = self.db_progress;
        let db_exists = crate::database::db_path().exists();
        let info = self.db_info.clone();
        let due_in = 30u32.saturating_sub(self.db_day_counter);
        let mut do_refresh = false;

        Frame::NONE
            .fill(pal.surface)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(18.0)
            .inner_margin(Margin::same(18))
            .shadow(design::shadow_soft(&pal))
            .show(ui, |ui| {
                ui.set_min_height(124.0);
                ui.horizontal(|ui| {
                    let (icon, color, title, subtitle) = if refreshing {
                        (
                            ic::SYNC,
                            pal.primary,
                            tr(lang, "refreshing"),
                            tr(lang, "data_sync"),
                        )
                    } else if db_exists {
                        (
                            ic::CLOUD_DONE,
                            pal.success,
                            tr(lang, "up_to_date"),
                            tr(lang, "offline_ready"),
                        )
                    } else {
                        (
                            ic::CLOUD_OFF,
                            pal.ink_muted,
                            tr(lang, "not_synced"),
                            tr(lang, "data_sync"),
                        )
                    };
                    icon_badge(ui, 30.0, pal.primary_soft, color, icon);
                    ui.vertical(|ui| {
                        ui.label(rich(title, Weight::SemiBold, 14.0, pal.ink, lang));
                        ui.add_space(-4.0);
                        ui.label(rich(subtitle, Weight::Regular, 11.0, pal.ink_muted, lang));
                    });
                });

                ui.add_space(2.0);
                if refreshing {
                    if let Some((done, total)) = progress {
                        let frac = if total > 0 {
                            done as f32 / total as f32
                        } else {
                            0.0
                        };
                        design::progress_bar(ui, frac, 6.0, pal.surface_alt, pal.primary);
                        ui.label(rich(
                            format!("{done} / {total}"),
                            Weight::Medium,
                            11.0,
                            pal.ink_muted,
                            lang,
                        ));
                    } else {
                        ui.add(egui::Spinner::new().size(16.0).color(pal.primary));
                    }
                } else {
                    let cities_text =
                        tr(lang, "cached_cities").replacen("{}", &info.cities.to_string(), 1);
                    let due_text = tr(lang, "refresh_due").replacen("{}", &due_in.to_string(), 1);
                    ui.horizontal(|ui| {
                        ui.label(icon_rich(ic::DATABASE, 15.0, pal.ink_muted));
                        ui.label(rich(cities_text, Weight::Regular, 12.0, pal.ink_soft, lang));
                    });
                    ui.add_space(-8.0);
                    ui.horizontal(|ui| {
                        ui.label(icon_rich(ic::UPDATE, 15.0, pal.ink_muted));
                        ui.label(rich(due_text, Weight::Regular, 12.0, pal.ink_soft, lang));
                    });
                }

                if design::button(
                    ui,
                    &pal,
                    lang,
                    &tr(lang, "refresh_now"),
                    Some(ic::REFRESH),
                    design::BtnKind::Secondary,
                    !refreshing,
                )
                .clicked()
                {
                    do_refresh = true;
                }
            });

        if do_refresh {
            self.refresh_full_database(ctx);
        }
    }

    fn draw_monthly_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let title = tr(&lang, "monthly_calendar");
        let subtitle = format!(
            "{}  ·  {}",
            tr(&lang, "monthly_sub"),
            self.city_label(&lang)
        );
        self.draw_page_header(ui, ctx, &title, &subtitle);

        if self.monthly_state.is_none() {
            self.monthly_state = Some(MonthlyState::new(&self.settings.city));
        }
        if let Some(mut state) = self.monthly_state.take() {
            views::show_monthly_page(ui, &lang, &pal, &mut state);
            self.monthly_state = Some(state);
        }
    }

    fn draw_weekly_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let title = tr(&lang, "weekly_schedule");
        let subtitle = format!("{}  ·  {}", tr(&lang, "weekly_sub"), self.city_label(&lang));
        self.draw_page_header(ui, ctx, &title, &subtitle);

        if self.weekly_state.is_none() {
            self.weekly_state = Some(WeeklyState::new(&self.settings.city));
        }
        if let Some(mut state) = self.weekly_state.take() {
            views::show_weekly_page(ui, &lang, &pal, &mut state);
            self.weekly_state = Some(state);
        }
    }

    fn draw_world_page(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();
        let title = tr(&lang, "world_title");
        let subtitle = tr(&lang, "compare_sub");
        self.draw_page_header(ui, ctx, &title, &subtitle);

        if self.timezone_state.is_none() {
            self.timezone_state = Some(TimezoneState::new(&self.settings.city));
        }
        if let Some(mut state) = self.timezone_state.take() {
            if views::show_world_page(ui, &lang, &pal, &mut state, &self.settings.city) {
                self.world_city_picker = CityPicker::new("");
                self.show_world_city_modal = true;
            }
            self.timezone_state = Some(state);
        }
    }

    // -----------------------------------------------------------------------
    // Modals
    // -----------------------------------------------------------------------

    fn draw_modals(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let lang = self.settings.language.clone();

        if self.show_settings {
            let tray_status = self.tray.status();
            if self.settings_state.is_none() {
                self.settings_state = Some(SettingsState::new(
                    &self.settings,
                    &self.iqama,
                    &self.notifications,
                    tray_status,
                ));
            }
            if let Some(state) = self.settings_state.as_mut() {
                state.tray_status = self.tray.status();
            }
            let mut state = self.settings_state.take().unwrap();
            let action =
                dialogs::show_settings_modal(ctx, &mut self.show_settings, &mut state, &pal);
            match action {
                SettingsAction::None => {
                    if self.show_settings {
                        self.settings_state = Some(state);
                    }
                }
                SettingsAction::Cancel => {
                    self.show_settings = false;
                    self.settings_state = None;
                }
                SettingsAction::Save(outcome) => {
                    self.show_settings = false;
                    self.settings_state = None;
                    self.apply_settings(ctx, outcome);
                }
                SettingsAction::Quit => {
                    self.show_settings = false;
                    self.settings_state = None;
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        if self.show_welcome {
            if let Some(city) = dialogs::show_welcome_modal(
                ctx,
                &mut self.show_welcome,
                &mut self.welcome_picker,
                &mut self.settings.language,
                &pal,
            ) {
                self.settings.city = city;
                save_settings(&self.settings);
                self.reset_location_dependent_state();
                self.loading = false;
                self.load_prayer_times(ctx);
            }
        }

        if self.show_city_modal {
            if let Some(city) = dialogs::show_city_modal(
                ctx,
                &mut self.show_city_modal,
                &mut self.city_picker_modal,
                &lang,
                &pal,
            ) {
                self.apply_city_change(ctx, city);
            }
        }

        if self.show_world_city_modal {
            if let Some(city) = dialogs::show_city_picker_modal(
                ctx,
                &mut self.show_world_city_modal,
                &mut self.world_city_picker,
                &lang,
                &pal,
                &tr(&lang, "add_city"),
                &tr(&lang, "choose_city_sub"),
            ) {
                if let Some(state) = self.timezone_state.as_mut() {
                    state.add_city(&city);
                }
            }
        }

        if self.show_db_prompt {
            let decision = dialogs::show_confirm_modal(
                ctx,
                &pal,
                &lang,
                ic::UPDATE,
                &tr(&lang, "refresh_db_prompt_title"),
                &tr(&lang, "refresh_db_prompt_msg"),
                &tr(&lang, "refresh_db"),
                &tr(&lang, "cancel"),
            );
            match decision {
                Some(true) => {
                    self.show_db_prompt = false;
                    self.refresh_full_database(ctx);
                }
                Some(false) => {
                    self.show_db_prompt = false;
                }
                None => {}
            }
        }

        if let Some(info) = self.info_modal.clone() {
            if dialogs::show_info_modal(ctx, &pal, &lang, info.icon, &info.title, &info.body) {
                self.info_modal = None;
            }
        }
    }
}

impl SalahApp {
    fn sync_tray_status(&mut self, ctx: &egui::Context, window_open: bool) {
        let status = self.tray.status();
        if status != self.last_tray_status {
            let was_available = self.last_tray_status.is_available();
            eprintln!("Salah Times: tray status: {status:?}");
            self.last_tray_status = status.clone();
            if status.is_available() {
                self.tray_unavailable_since = None;
                self.tray_notice_pending = false;
                if !was_available {
                    self.last_tray_update = Instant::now();
                    let snapshot = self.build_tray_snapshot();
                    self.tray.update(snapshot);
                }
            } else {
                self.tray_unavailable_since = Some(Instant::now());
                if was_available {
                    self.tray_notice_pending = true;
                }
            }
        }

        if status.is_available() || !self.tray_notice_pending || self.show_welcome {
            return;
        }
        let Some(since) = self.tray_unavailable_since else {
            return;
        };
        if since.elapsed() < TRAY_NOTICE_DELAY || self.info_modal.is_some() {
            return;
        }

        self.tray_notice_pending = false;
        let lang = self.settings.language.clone();
        let (_, body) = dialogs::tray_status_description(&lang, &status);
        self.info_modal = Some(InfoModal {
            icon: ic::WARNING,
            title: tr(&lang, "tray_unavailable_title"),
            body,
        });
        if !window_open {
            self.request_window_show(ctx, false);
        }
    }

    /// Background work shared by the open window and the tray-only mode:
    /// timers, background workers, tray/IPC commands, notifications and updates.
    fn tick(&mut self, ctx: &egui::Context, window_open: bool) {
        // Day rollover
        let today_full = Local::now().format("%d/%m/%Y").to_string();
        if today_full != self.last_day {
            self.last_day = today_full;
            self.loading = false;
            self.load_prayer_times(ctx);
            self.hijri_loading = false;
            self.fetch_hijri();
        }
        let hijri_date = Local::now().format("%d-%m-%Y").to_string();
        if hijri_date != self.last_hijri_date && !self.hijri_loading {
            self.fetch_hijri();
        }

        self.sync_tray_status(ctx, window_open);
        if window_open
            && ctx.input(|i| i.viewport().close_requested())
            && !self.last_tray_status.is_available()
        {
            // No usable tray: closing the window exits instead of hiding it forever.
            self.quitting = true;
        }

        self.handle_worker_messages(ctx);
        self.handle_tray_commands(ctx, window_open);
        self.check_notifications();
        self.update_tray();

        if window_open {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn window_tick(&mut self, ctx: &egui::Context) {
        if let Some(monitor_size) = ctx.input(|i| i.viewport().monitor_size) {
            if monitor_size.x > 0.0 && monitor_size.y > 0.0 {
                self.monitor_size = [monitor_size.x, monitor_size.y];
            }
        }
        self.tick(ctx, true);
    }

    fn draw_window(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.draw_sidebar(ui, ctx);
        self.draw_main(ui, ctx);
        self.draw_modals(ctx);
    }
}

/// Thin eframe shell around the persistent `SalahApp` state.
///
/// Closing the window destroys the native window (which works on every
/// backend, including Wayland) while the app state, tray icon and IPC listener
/// stay alive; a new window is created from the same state on demand.
pub struct AppShell {
    pub core: Rc<RefCell<Option<SalahApp>>>,
}

impl eframe::App for AppShell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(app) = self.core.borrow_mut().as_mut() {
            app.window_tick(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(app) = self.core.borrow_mut().as_mut() {
            app.draw_window(ui, &ctx);
        }
    }
}

impl Drop for SalahApp {
    fn drop(&mut self) {
        self.tray.shutdown();
    }
}

fn sidebar_location_card(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    city: &str,
    country: &str,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 68.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = resp.hovered();
    let bg = if hovered {
        with_alpha(pal.sidebar_ink, 26)
    } else {
        with_alpha(pal.sidebar_ink, 16)
    };
    painter.rect_filled(rect, 14.0, bg);
    painter.rect_stroke(
        rect,
        14.0,
        Stroke::new(1.0, with_alpha(pal.sidebar_ink, 20)),
        StrokeKind::Inside,
    );
    let badge_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 12.0, rect.center().y - 17.0),
        egui::vec2(34.0, 34.0),
    );
    painter.rect_filled(badge_rect, 10.0, with_alpha(pal.sidebar_accent, 38));
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        ic::LOCATION,
        icon_font(19.0),
        pal.sidebar_accent,
    );
    paint_text(
        &painter,
        egui::pos2(rect.left() + 56.0, rect.center().y - 13.0),
        Align2::LEFT_CENTER,
        &tr(lang, "location").to_uppercase(),
        font(Weight::SemiBold, 9.0, lang),
        with_alpha(pal.sidebar_muted, 220),
    );
    let max_city_w = width - 56.0 - 26.0;
    let galley = wrapped_galley(
        &painter,
        city,
        font(Weight::SemiBold, 14.0, lang),
        pal.sidebar_ink,
        max_city_w,
    );
    painter.galley(
        egui::pos2(rect.left() + 56.0, rect.center().y - 4.0),
        galley,
        pal.sidebar_ink,
    );
    paint_text(
        &painter,
        egui::pos2(rect.left() + 56.0, rect.center().y + 18.0),
        Align2::LEFT_CENTER,
        country,
        font(Weight::Regular, 11.0, lang),
        pal.sidebar_muted,
    );
    painter.text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        Align2::CENTER_CENTER,
        ic::CHEVRON_RIGHT,
        icon_font(18.0),
        with_alpha(pal.sidebar_muted, 220),
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn draw_error_banner(ui: &mut Ui, pal: &Pal, lang: &str, message: &str) {
    Frame::NONE
        .fill(pal.danger_soft)
        .stroke(Stroke::new(1.0, with_alpha(pal.danger, 70)))
        .corner_radius(14.0)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icon_badge(
                    ui,
                    34.0,
                    with_alpha(pal.danger, 28),
                    pal.danger,
                    ic::WARNING,
                );
                ui.vertical(|ui| {
                    ui.label(rich(
                        tr(lang, "error_title"),
                        Weight::SemiBold,
                        13.5,
                        pal.danger,
                        lang,
                    ));
                    ui.add_space(-4.0);
                    ui.label(rich(message, Weight::Regular, 12.0, pal.ink_soft, lang));
                });
            });
        });
}

fn hero_time_unit(
    ui: &mut Ui,
    lang: &str,
    value: &str,
    label: &str,
    ink: Color32,
    muted: Color32,
    size: f32,
) {
    ui.vertical(|ui| {
        ui.label(rich(value, Weight::Bold, size, ink, lang));
        ui.add_space(-8.0);
        ui.label(rich(label.to_uppercase(), Weight::Medium, 9.0, muted, lang));
    });
}

fn hero_colon(ui: &mut Ui, pal: &Pal, size: f32) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, size), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        ":",
        font(Weight::Bold, size * 0.76, "en"),
        with_alpha(pal.hero_ink, 150),
    );
}

fn split_hms(total_secs: i64) -> (i64, i64, i64) {
    let secs = total_secs.max(0);
    (secs / 3600, (secs % 3600) / 60, secs % 60)
}

fn format_hms(total_secs: i64) -> String {
    let (h, m, s) = split_hms(total_secs);
    format!("{h:02}:{m:02}:{s:02}")
}

fn format_minutes(total_minutes: i32) -> String {
    let m = total_minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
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
