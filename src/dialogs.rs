use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText, ScrollArea, TextEdit};
use unicode_normalization::UnicodeNormalization;

use crate::config::{default_iqama, NotificationSettings, PrayerNotification, Settings};
use crate::constants::{find_city, get_cities_by_country, get_countries, tr_country, City, COUNTRIES};
use crate::notify;
use crate::translations::{tr, tr_city, tr_prayer};

pub const LANGUAGES: [(&str, &str); 3] = [("en", "English"), ("ar", "العربية"), ("fr", "Français")];
pub const PRAYERS: [&str; 5] = ["Fajr", "Dohr", "Asr", "Maghreb", "Isha"];
pub const PRAYER_ICONS: [&str; 5] = ["☽", "☉", "☀", "☾", "★"];

fn normalize(text: &str) -> String {
    text.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickKind {
    Country,
    City,
}

#[derive(Clone, Debug)]
pub struct ShownItem {
    pub kind: PickKind,
    pub key: String,
    pub label: String,
}

pub struct CityPicker {
    pub mode_country: bool,
    pub country: Option<String>,
    pub query: String,
    pub selected_city: String,
    pub items: Vec<ShownItem>,
    dirty: bool,
}

impl CityPicker {
    pub fn new(selected_city: &str) -> Self {
        Self {
            mode_country: true,
            country: None,
            query: String::new(),
            selected_city: selected_city.to_string(),
            items: Vec::new(),
            dirty: true,
        }
    }

    pub fn set_query(&mut self, q: String) {
        if q != self.query {
            self.query = q;
            self.dirty = true;
        }
    }

    fn matching_cities(&self, q: &str, lang: &str, only_country: Option<&str>) -> Vec<(String, String)> {
        let mut by_country: HashMap<String, Vec<&'static City>> = HashMap::new();
        for city in crate::constants::CITIES {
            let fr = city.country.to_string();
            if let Some(only) = only_country {
                if fr != only {
                    continue;
                }
            }
            let country_entry = COUNTRIES.iter().find(|c| c.key == city.country);
            let mut hay = vec![
                normalize(city.en),
                normalize(city.ar),
                normalize(city.fr),
                normalize(city.es),
                normalize(city.country),
            ];
            if let Some(ce) = country_entry {
                hay.push(normalize(ce.en));
                hay.push(normalize(ce.ar));
                hay.push(normalize(ce.fr));
            }
            if q.is_empty() || hay.iter().any(|h| h.contains(q)) {
                by_country.entry(fr).or_default().push(city);
            }
        }
        let mut countries: Vec<String> = by_country.keys().cloned().collect();
        countries.sort_by_key(|c| tr_country(c, lang).to_lowercase());
        let mut out = Vec::new();
        for fr in countries {
            let mut cities = by_country.remove(&fr).unwrap_or_default();
            cities.sort_by_key(|c| tr_city(c, lang).to_lowercase());
            for c in cities {
                out.push((fr.clone(), c.key.to_string()));
            }
        }
        out
    }

    pub fn rebuild(&mut self, lang: &str) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let q = normalize(&self.query);
        self.items.clear();
        if self.mode_country {
            let mut matches: Vec<&'static str> = get_countries()
                .into_iter()
                .filter(|c| {
                    if q.is_empty() {
                        return true;
                    }
                    let ce = COUNTRIES.iter().find(|x| x.key == *c);
                    let mut hit = normalize(c).contains(&q);
                    if let Some(ce) = ce {
                        hit = hit
                            || normalize(ce.en).contains(&q)
                            || normalize(ce.ar).contains(&q)
                            || normalize(ce.fr).contains(&q);
                    }
                    hit
                })
                .collect();
            matches.sort_by_key(|c| tr_country(c, lang).to_lowercase());
            for fr in matches {
                let n = get_cities_by_country(fr).len();
                self.items.push(ShownItem {
                    kind: PickKind::Country,
                    key: fr.to_string(),
                    label: format!("{} ({})", tr_country(fr, lang), n),
                });
            }
            if self.items.is_empty() && !q.is_empty() {
                for (_, key) in self.matching_cities(&q, lang, None) {
                    if let Some(city) = find_city(&key) {
                        self.items.push(ShownItem {
                            kind: PickKind::City,
                            key: key.clone(),
                            label: tr_city(city, lang),
                        });
                    }
                }
            }
        } else if let Some(country) = self.country.clone() {
            for (_, key) in self.matching_cities(&q, lang, Some(&country)) {
                if let Some(city) = find_city(&key) {
                    self.items.push(ShownItem {
                        kind: PickKind::City,
                        key: key.clone(),
                        label: tr_city(city, lang),
                    });
                }
            }
        }
    }
}

/// Draws the two-step country/city picker. Returns true if selection changed.
pub fn picker_ui(ui: &mut egui::Ui, picker: &mut CityPicker, lang: &str, compact: bool) -> bool {
    let mut changed = false;
    let search_hint = tr(lang, "search_country_city");

    if !picker.mode_country {
        ui.horizontal(|ui| {
            if ui.button(tr(lang, "back")).clicked() {
                picker.mode_country = true;
                picker.country = None;
                picker.dirty = true;
                changed = true;
            }
            if let Some(country) = &picker.country {
                ui.label(
                    RichText::new(tr_country(country, lang))
                        .strong()
                        .color(Color32::from_rgb(45, 90, 39)),
                );
            }
        });
    }

    let mut query = picker.query.clone();
    let resp = ui.add(
        TextEdit::singleline(&mut query)
            .hint_text(search_hint)
            .desired_width(f32::INFINITY),
    );
    if resp.changed() {
        picker.set_query(query);
        changed = true;
    }

    picker.rebuild(lang);

    let list_height = if compact { 220.0 } else { 300.0 };
    ScrollArea::vertical()
        .id_salt("city_picker_scroll")
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut clicked: Option<usize> = None;
            for (i, item) in picker.items.iter().enumerate() {
                let selected = item.kind == PickKind::City && item.key == picker.selected_city;
                let text = match item.kind {
                    PickKind::Country => RichText::new(format!("🌍 {}", item.label)),
                    PickKind::City => RichText::new(item.label.clone()),
                };
                let label = if selected {
                    text.strong().color(Color32::from_rgb(45, 90, 39))
                } else {
                    text
                };
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new(label).selected(selected),
                    )
                    .clicked()
                {
                    clicked = Some(i);
                }
            }
            if let Some(i) = clicked {
                if let Some(item) = picker.items.get(i) {
                    match item.kind {
                        PickKind::Country => {
                            picker.country = Some(item.key.clone());
                            picker.mode_country = false;
                            picker.query.clear();
                            picker.dirty = true;
                            changed = true;
                        }
                        PickKind::City => {
                            picker.selected_city = item.key.clone();
                            changed = true;
                        }
                    }
                }
            }
        });

    if let Some(city) = find_city(&picker.selected_city) {
        ui.label(
            RichText::new(format!(
                "{}: {}",
                tr(lang, "set_default"),
                tr_city(city, lang)
            ))
            .color(Color32::from_rgb(45, 90, 39)),
        );
    }
    changed
}

pub struct SettingsOutcome {
    pub city: String,
    pub language: String,
    pub iqama: HashMap<String, i64>,
    pub notifications: NotificationSettings,
}

pub enum SettingsAction {
    None,
    Cancel,
    Save(SettingsOutcome),
}

pub struct SettingsState {
    pub lang: String,
    pub picker: CityPicker,
    pub tab: usize,
    pub iqama: HashMap<String, i64>,
    pub notifications: NotificationSettings,
    pub status: Option<String>,
}

impl SettingsState {
    pub fn new(settings: &Settings, iqama: &HashMap<String, i64>, notifications: &NotificationSettings) -> Self {
        Self {
            lang: settings.language.clone(),
            picker: CityPicker::new(&settings.city),
            tab: 0,
            iqama: iqama.clone(),
            notifications: notifications.clone(),
            status: None,
        }
    }
}

pub fn show_settings_window(
    ctx: &egui::Context,
    open: &mut bool,
    state: &mut SettingsState,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    let title = tr(&state.lang, "settings");
    egui::Window::new(title)
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_size([760.0, 760.0])
        .min_width(680.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.tab, 0, format!("⚙ {}", tr(&state.lang, "language")));
                ui.selectable_value(&mut state.tab, 1, "⏰ Iqama Times");
                ui.selectable_value(&mut state.tab, 2, "🔔 Notifications");
            });
            ui.separator();

            ScrollArea::vertical()
                .id_salt("settings_scroll")
                .max_height(580.0)
                .auto_shrink([false, false])
                .show(ui, |ui| match state.tab {
                    0 => settings_general_tab(ui, state),
                    1 => settings_iqama_tab(ui, state),
                    _ => settings_notifications_tab(ui, state),
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(&state.lang, "cancel")).clicked() {
                    action = SettingsAction::Cancel;
                }
                if let Some(status) = &state.status {
                    ui.label(RichText::new(status).color(Color32::from_rgb(45, 90, 39)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(tr(&state.lang, "set_default")).color(Color32::WHITE),
                        ))
                        .clicked()
                    {
                        action = SettingsAction::Save(SettingsOutcome {
                            city: state.picker.selected_city.clone(),
                            language: state.lang.clone(),
                            iqama: state.iqama.clone(),
                            notifications: state.notifications.clone(),
                        });
                    }
                });
            });
        });
    action
}

fn settings_general_tab(ui: &mut egui::Ui, state: &mut SettingsState) {
    ui.add_space(8.0);
    ui.label(
        RichText::new(tr(&state.lang, "language"))
            .strong()
            .color(Color32::from_rgb(45, 90, 39)),
    );
    egui::ComboBox::from_id_salt("language_combo")
        .selected_text(
            LANGUAGES
                .iter()
                .find(|(code, _)| *code == state.lang)
                .map(|(_, name)| *name)
                .unwrap_or("English"),
        )
        .width(220.0)
        .show_ui(ui, |ui| {
            for (code, name) in LANGUAGES {
                ui.selectable_value(&mut state.lang, code.to_string(), name);
            }
        });
    ui.add_space(12.0);
    ui.label(
        RichText::new(tr(&state.lang, "select_country"))
            .strong()
            .color(Color32::from_rgb(45, 90, 39)),
    );
    ui.add_space(4.0);
    picker_ui(ui, &mut state.picker, &state.lang, false);
}

fn settings_iqama_tab(ui: &mut egui::Ui, state: &mut SettingsState) {
    ui.add_space(8.0);
    ui.label(RichText::new("Configure Iqama Delay Times").strong());
    ui.label("Set the delay time (in minutes) between Adhan and Iqama for each prayer:");
    ui.add_space(8.0);
    egui::Frame::NONE
        .fill(Color32::from_rgb(248, 252, 248))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            for (i, prayer) in PRAYERS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(PRAYER_ICONS[i]).size(18.0));
                    ui.label(
                        RichText::new(tr_prayer(&state.lang, prayer))
                            .strong()
                            .color(Color32::from_rgb(45, 90, 39)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let value = state.iqama.entry(prayer.to_string()).or_insert(15);
                        ui.add(
                            egui::DragValue::new(value)
                                .range(0..=60)
                                .suffix(" min")
                                .speed(0.2),
                        );
                    });
                });
                ui.separator();
            }
            if ui.button("🔄 Reset to Defaults").clicked() {
                state.iqama = default_iqama();
            }
        });
}

fn settings_notifications_tab(ui: &mut egui::Ui, state: &mut SettingsState) {
    ui.add_space(8.0);
    ui.label(RichText::new("Prayer Notification Settings").strong());
    ui.label("Configure notifications for each prayer:");
    ui.add_space(8.0);
    egui::Frame::NONE
        .fill(Color32::from_rgb(248, 252, 248))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            egui::Grid::new("notif_grid")
                .num_columns(3)
                .spacing([20.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Prayer").strong());
                    ui.label(RichText::new("Enable").strong());
                    ui.label(RichText::new("Repeat").strong());
                    ui.end_row();
                    for (i, prayer) in PRAYERS.iter().enumerate() {
                        let notif = state
                            .notifications
                            .prayer_mut(prayer)
                            .unwrap_or_else(|| unreachable!());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(PRAYER_ICONS[i]).size(16.0));
                            ui.label(tr_prayer(&state.lang, prayer));
                        });
                        ui.checkbox(&mut notif.enabled, "");
                        ui.add(
                            egui::DragValue::new(&mut notif.repeat_count)
                                .range(1..=10)
                                .suffix(" times")
                                .speed(0.1),
                        );
                        ui.end_row();
                    }
                });
        });
    ui.add_space(10.0);
    ui.label(RichText::new("Sound & Timing").strong().color(Color32::from_rgb(45, 90, 39)));
    ui.horizontal(|ui| {
        ui.checkbox(&mut state.notifications.sound_enabled, "Enable sounds");
        ui.label("Snooze:");
        ui.add(
            egui::DragValue::new(&mut state.notifications.snooze_duration)
                .range(1..=30)
                .suffix(" min")
                .speed(0.1),
        );
        ui.label("Interval:");
        ui.add(
            egui::DragValue::new(&mut state.notifications.notification_interval)
                .range(1..=10)
                .suffix(" min")
                .speed(0.1),
        );
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("🔔 Test Notification").clicked() {
            let now = chrono::Local::now().format("%H:%M").to_string();
            notify::send_test_notification(state.notifications.sound_enabled, &now);
            state.status = Some("Test notification sent".to_string());
        }
        if ui.button("🔄 Reset to Defaults").clicked() {
            state.notifications = NotificationSettings::default();
        }
    });
}

pub fn show_welcome_window(
    ctx: &egui::Context,
    open: &mut bool,
    picker: &mut CityPicker,
) -> Option<String> {
    let mut accepted: Option<String> = None;
    let mut cancelled = false;
    egui::Window::new("🕌 Welcome to Salah Times")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(tr("en", "welcome"))
                    .size(22.0)
                    .strong()
                    .color(Color32::from_rgb(45, 90, 39)),
            );
            ui.label(tr("en", "select_city"));
            ui.add_space(6.0);
            picker_ui(ui, picker, "en", true);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("en", "cancel")).clicked() {
                    cancelled = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(tr("en", "set_default")).color(Color32::WHITE),
                        ))
                        .clicked()
                    {
                        accepted = Some(picker.selected_city.clone());
                    }
                });
            });
        });
    if cancelled {
        *open = false;
    }
    if accepted.is_some() {
        *open = false;
    }
    accepted
}

#[allow(dead_code)]
pub fn default_notification_for(_prayer: &str) -> PrayerNotification {
    PrayerNotification::default()
}
