use std::collections::HashMap;

use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{self, Color32, RichText, ScrollArea};

use crate::constants::{find_city, CITIES};
use crate::database::get_all_prayer_times;
use crate::translations::{tr, tr_city, tr_day, tr_month};
use crate::types::PrayerTimes;

const VIEW_PRAYERS: [&str; 5] = ["Fajr", "Dohr", "Asr", "Maghreb", "Isha"];

pub struct MonthlyState {
    pub year: i32,
    pub month: u32,
    pub city: String,
    pub data: HashMap<String, PrayerTimes>,
    dirty: bool,
}

impl MonthlyState {
    pub fn new(city: &str) -> Self {
        let today = Local::now().date_naive();
        let mut s = Self {
            year: today.year(),
            month: today.month(),
            city: city.to_string(),
            data: HashMap::new(),
            dirty: true,
        };
        s.reload();
        s
    }

    pub fn reload(&mut self) {
        self.data = get_all_prayer_times(&self.city);
        self.dirty = false;
    }
}

pub fn show_monthly_window(
    ctx: &egui::Context,
    open: &mut bool,
    lang: &str,
    state: &mut MonthlyState,
) {
    let mut close_clicked = false;
    let city_name = find_city(&state.city)
        .map(|c| tr_city(c, lang))
        .unwrap_or_else(|| state.city.clone());
    egui::Window::new(format!("📅 {} - {}", tr(lang, "monthly_calendar"), city_name))
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_size([980.0, 720.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("◀ Previous").clicked() {
                    if state.month == 1 {
                        state.month = 12;
                        state.year -= 1;
                    } else {
                        state.month -= 1;
                    }
                    state.dirty = true;
                }
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        tr_month(lang, (state.month - 1) as usize),
                        state.year
                    ))
                    .size(20.0)
                    .strong()
                    .color(Color32::from_rgb(45, 90, 39)),
                );
                ui.add_space(10.0);
                if ui.button("Next ▶").clicked() {
                    if state.month == 12 {
                        state.month = 1;
                        state.year += 1;
                    } else {
                        state.month += 1;
                    }
                    state.dirty = true;
                }
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("monthly_scroll")
                .max_height(600.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("monthly_grid")
                        .striped(true)
                        .num_columns(6)
                        .min_col_width(120.0)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            for header in ["Date", "Fajr", "Dohr", "Asr", "Maghreb", "Isha"] {
                                ui.label(RichText::new(header).strong().color(Color32::from_rgb(45, 90, 39)));
                            }
                            ui.end_row();

                            let today = Local::now().date_naive();
                            let mut day = 1u32;
                            loop {
                                let Some(date) = NaiveDate::from_ymd_opt(state.year, state.month, day)
                                else {
                                    break;
                                };
                                let date_key = date.format("%d/%m").to_string();
                                let is_today = date == today;
                                let date_text = if is_today {
                                    RichText::new(&date_key).strong().color(Color32::from_rgb(45, 90, 39))
                                } else {
                                    RichText::new(&date_key)
                                };
                                ui.label(date_text);
                                let prayers = state.data.get(&date_key);
                                for prayer in VIEW_PRAYERS {
                                    let t = prayers
                                        .map(|p| p.time_string(prayer))
                                        .unwrap_or_else(|| "--:--".to_string());
                                    ui.label(t);
                                }
                                ui.end_row();
                                day += 1;
                                if NaiveDate::from_ymd_opt(state.year, state.month, day).is_none() {
                                    break;
                                }
                            }
                        });
                });
            ui.separator();
            if ui.button("Close").clicked() {
                close_clicked = true;
            }
        });
    if close_clicked {
        *open = false;
    }
    let _ = city_name;

    if state.dirty {
        state.reload();
        ctx.request_repaint();
    }
}

pub struct WeeklyState {
    pub week_start: NaiveDate,
    pub city: String,
    pub data: HashMap<String, PrayerTimes>,
    dirty: bool,
}

impl WeeklyState {
    pub fn new(city: &str) -> Self {
        let today = Local::now().date_naive();
        let week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        let mut s = Self {
            week_start,
            city: city.to_string(),
            data: HashMap::new(),
            dirty: true,
        };
        s.reload();
        s
    }

    pub fn reload(&mut self) {
        self.data = get_all_prayer_times(&self.city);
        self.dirty = false;
    }
}

pub fn show_weekly_window(
    ctx: &egui::Context,
    open: &mut bool,
    lang: &str,
    state: &mut WeeklyState,
) {
    let mut close_clicked = false;
    let city_name = find_city(&state.city)
        .map(|c| tr_city(c, lang))
        .unwrap_or_else(|| state.city.clone());
    egui::Window::new(format!("📋 {} - {}", tr(lang, "weekly_schedule"), city_name))
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_size([900.0, 560.0])
        .show(ctx, |ui| {
            let week_end = state.week_start + Duration::days(6);
            let start_month = tr_month(lang, state.week_start.month0() as usize);
            let end_month = tr_month(lang, week_end.month0() as usize);
            let label = if state.week_start.month() == week_end.month() {
                format!(
                    "{}-{} {} {}",
                    state.week_start.day(),
                    week_end.day(),
                    start_month,
                    state.week_start.year()
                )
            } else {
                format!(
                    "{} {} - {} {} {}",
                    state.week_start.day(),
                    start_month,
                    week_end.day(),
                    end_month,
                    state.week_start.year()
                )
            };
            ui.horizontal(|ui| {
                if ui.button("◀ Previous Week").clicked() {
                    state.week_start -= Duration::days(7);
                    state.dirty = true;
                }
                ui.add_space(10.0);
                ui.label(
                    RichText::new(label)
                        .size(20.0)
                        .strong()
                        .color(Color32::from_rgb(45, 90, 39)),
                );
                ui.add_space(10.0);
                if ui.button("Next Week ▶").clicked() {
                    state.week_start += Duration::days(7);
                    state.dirty = true;
                }
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("weekly_scroll")
                .max_height(440.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("weekly_grid")
                        .striped(true)
                        .num_columns(6)
                        .min_col_width(120.0)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            for header in ["Day", "Fajr", "Dohr", "Asr", "Maghreb", "Isha"] {
                                ui.label(RichText::new(header).strong().color(Color32::from_rgb(45, 90, 39)));
                            }
                            ui.end_row();
                            let today = Local::now().date_naive();
                            for i in 0..7 {
                                let day = state.week_start + Duration::days(i);
                                let date_key = day.format("%d/%m").to_string();
                                let day_name = tr_day(lang, day.weekday().num_days_from_monday() as usize);
                                let text = format!("{} {}", day_name, date_key);
                                if day == today {
                                    ui.label(
                                        RichText::new(text)
                                            .strong()
                                            .color(Color32::from_rgb(45, 90, 39)),
                                    );
                                } else {
                                    ui.label(text);
                                }
                                let prayers = state.data.get(&date_key);
                                for prayer in VIEW_PRAYERS {
                                    let t = prayers
                                        .map(|p| p.time_string(prayer))
                                        .unwrap_or_else(|| "--:--".to_string());
                                    ui.label(t);
                                }
                                ui.end_row();
                            }
                        });
                });
            ui.separator();
            if ui.button("Close").clicked() {
                close_clicked = true;
            }
        });
    if close_clicked {
        *open = false;
    }

    if state.dirty {
        state.reload();
        ctx.request_repaint();
    }
}

pub struct TimezoneState {
    pub cities: Vec<String>,
    pub data: HashMap<String, HashMap<String, PrayerTimes>>,
    pub add_selection: String,
    dirty: bool,
}

impl TimezoneState {
    pub fn new(current_city: &str) -> Self {
        let mut cities: Vec<String> = ["Tangier", "Casablanca", "Rabat", "Marrakech", "Fes", "Agadir"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        if !cities.iter().any(|c| c == current_city) {
            cities.insert(0, current_city.to_string());
        }
        let mut s = Self {
            cities,
            data: HashMap::new(),
            add_selection: String::new(),
            dirty: true,
        };
        s.reload();
        s
    }

    pub fn reload(&mut self) {
        self.data.clear();
        for city in &self.cities {
            self.data.insert(city.clone(), get_all_prayer_times(city));
        }
        self.dirty = false;
    }
}

pub fn show_timezone_window(
    ctx: &egui::Context,
    open: &mut bool,
    current_city: &str,
    lang: &str,
    state: &mut TimezoneState,
) {
    let mut close_clicked = false;
    egui::Window::new(format!("🌍 {}", tr(lang, "timezone_view")))
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_size([1000.0, 620.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("🌍 Multi-City Prayer Times Comparison")
                        .size(18.0)
                        .strong()
                        .color(Color32::from_rgb(45, 90, 39)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let available: Vec<&'static str> = CITIES
                        .iter()
                        .filter(|c| !state.cities.iter().any(|s| s == c.key))
                        .map(|c| c.key)
                        .collect();
                    if !available.is_empty() {
                        let selected_label = if state.add_selection.is_empty() {
                            "+ Add City".to_string()
                        } else {
                            find_city(&state.add_selection)
                                .map(|c| tr_city(c, lang))
                                .unwrap_or_else(|| state.add_selection.clone())
                        };
                        egui::ComboBox::from_id_salt("tz_add_combo")
                            .selected_text(selected_label)
                            .width(200.0)
                            .show_ui(ui, |ui| {
                                for key in &available {
                                    let label = find_city(key)
                                        .map(|c| tr_city(c, lang))
                                        .unwrap_or_else(|| key.to_string());
                                    if ui.selectable_label(state.add_selection == *key, label).clicked() {
                                        state.add_selection = key.to_string();
                                    }
                                }
                            });
                        if !state.add_selection.is_empty() && ui.button("Add").clicked() {
                            let city = state.add_selection.clone();
                            if !state.cities.contains(&city) {
                                state.cities.push(city);
                                state.dirty = true;
                            }
                            state.add_selection.clear();
                        }
                    }
                });
            });
            ui.separator();
            let today_key = Local::now().format("%d/%m").to_string();
            let now_str = Local::now().format("%H:%M").to_string();
            let mut remove_idx: Option<usize> = None;
            ScrollArea::vertical()
                .id_salt("tz_scroll")
                .max_height(500.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("tz_grid")
                        .striped(true)
                        .num_columns(8)
                        .min_col_width(95.0)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            for header in ["City", "Local Time", "Fajr", "Dohr", "Asr", "Maghreb", "Isha", ""] {
                                ui.label(RichText::new(header).strong().color(Color32::from_rgb(45, 90, 39)));
                            }
                            ui.end_row();
                            for (idx, city_key) in state.cities.iter().enumerate() {
                                let city_label = find_city(city_key)
                                    .map(|c| tr_city(c, lang))
                                    .unwrap_or_else(|| city_key.clone());
                                if city_key == current_city {
                                    ui.label(
                                        RichText::new(city_label)
                                            .strong()
                                            .color(Color32::from_rgb(45, 90, 39)),
                                    );
                                } else {
                                    ui.label(city_label);
                                }
                                ui.label(&now_str);
                                let day_prayers = state
                                    .data
                                    .get(city_key)
                                    .and_then(|m| m.get(&today_key));
                                for prayer in VIEW_PRAYERS {
                                    let t = day_prayers
                                        .map(|p| p.time_string(prayer))
                                        .unwrap_or_else(|| "--:--".to_string());
                                    ui.label(t);
                                }
                                if ui.small_button("✕").clicked() {
                                    remove_idx = Some(idx);
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some(idx) = remove_idx {
                if state.cities.len() > 1 {
                    state.cities.remove(idx);
                    state.dirty = true;
                }
            }
            ui.separator();
            if ui.button("Close").clicked() {
                close_clicked = true;
            }
        });
    if close_clicked {
        *open = false;
    }

    if state.dirty {
        state.reload();
        ctx.request_repaint();
    }
}
