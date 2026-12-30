use std::collections::HashMap;

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Margin, Order, ScrollArea, Sense, Stroke,
    StrokeKind, Ui,
};
use unicode_normalization::UnicodeNormalization;

use crate::config::{NotificationSettings, PrayerNotification, Settings, default_iqama};
use crate::constants::{
    COUNTRIES, City, find_city, get_cities_by_country, get_countries, tr_country,
};
use crate::design::ic;
use crate::design::{
    self, BtnKind, Pal, Weight, button, font, icon_badge, icon_font, icon_rich, modal_backdrop,
    modal_frame, paint_text, rich, search_field, section_label, stepper, text_galley,
    toggle_switch, with_alpha, wrap_text, wrapped_galley,
};
use crate::notify;
use crate::translations::{tr, tr_city, tr_prayer};
use crate::tray::{TrayStatus, TrayUnavailableReason};

pub const LANGUAGES: [(&str, &str); 3] = [("en", "English"), ("ar", "العربية"), ("fr", "Français")];
pub const PRAYERS: [&str; 5] = ["Fajr", "Dohr", "Asr", "Maghreb", "Isha"];
pub const PRAYER_ICONS: [&str; 5] = [ic::FAJR, ic::SUN, ic::SUN_BRIGHT, ic::SUNSET, ic::MOON];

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

    fn matching_cities(
        &self,
        q: &str,
        lang: &str,
        only_country: Option<&str>,
    ) -> Vec<(String, String)> {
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
                    label: format!("{}  ·  {}", tr_country(fr, lang), n),
                });
            }
            if self.items.is_empty() && !q.is_empty() {
                for (_, key) in self.matching_cities(&q, lang, None) {
                    if let Some(city) = find_city(&key) {
                        let country = tr_country(city.country, lang);
                        self.items.push(ShownItem {
                            kind: PickKind::City,
                            key: key.clone(),
                            label: format!("{}, {}", tr_city(city, lang), country),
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

fn picker_row(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    kind: PickKind,
    label: &str,
    selected: bool,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), Sense::click());
    let hovered = resp.hovered();
    let bg = if selected {
        pal.primary_soft
    } else if hovered {
        pal.surface_alt
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, bg);
    let (glyph, icon_color, text_color) = match kind {
        PickKind::Country => (
            ic::WORLD,
            if selected { pal.primary } else { pal.ink_muted },
            if selected { pal.primary } else { pal.ink },
        ),
        PickKind::City => (
            ic::LOCATION,
            if selected { pal.primary } else { pal.ink_muted },
            if selected { pal.primary } else { pal.ink },
        ),
    };
    painter.text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        glyph,
        icon_font(18.0),
        icon_color,
    );
    let available = rect.width() - 74.0;
    let galley = wrapped_galley(
        &painter,
        label,
        font(Weight::Medium, 13.5, lang),
        text_color,
        available,
    );
    painter.galley(
        egui::pos2(rect.left() + 42.0, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    if selected {
        painter.text(
            egui::pos2(rect.right() - 18.0, rect.center().y),
            Align2::CENTER_CENTER,
            ic::CHECK,
            icon_font(18.0),
            pal.primary,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Draws the two-step country/city picker. Returns true if the selection changed.
pub fn picker_ui(
    ui: &mut Ui,
    picker: &mut CityPicker,
    lang: &str,
    pal: &Pal,
    list_height: f32,
) -> bool {
    let mut changed = false;
    let mut go_back = false;

    ui.horizontal(|ui| {
        if !picker.mode_country
            && button(
                ui,
                pal,
                lang,
                tr(lang, "back").trim_start_matches(['<', '‹', ' ']),
                Some(ic::ARROW_BACK),
                BtnKind::Secondary,
                true,
            )
            .clicked()
        {
            go_back = true;
        }
        let hint = if let Some(country) = picker.country.as_deref() {
            tr(lang, "search_in_country").replacen("{}", &tr_country(country, lang), 1)
        } else {
            tr(lang, "search_country_city")
        };
        ui.allocate_ui_with_layout(
            egui::vec2((ui.available_width() - 2.0).max(120.0), 40.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let mut query = picker.query.clone();
                if search_field(ui, pal, lang, &mut query, &hint) {
                    picker.set_query(query);
                    changed = true;
                }
            },
        );
    });
    if go_back {
        picker.mode_country = true;
        picker.country = None;
        picker.dirty = true;
        changed = true;
    }
    ui.add_space(2.0);

    picker.rebuild(lang);

    egui::Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(14.0)
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("city_picker_scroll")
                .max_height(list_height)
                .min_scrolled_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if picker.items.is_empty() {
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(icon_rich(ic::SEARCH, 28.0, pal.ink_muted));
                            ui.add_space(2.0);
                            ui.label(rich(
                                tr(lang, "no_results"),
                                Weight::Medium,
                                13.0,
                                pal.ink_muted,
                                lang,
                            ));
                        });
                        ui.add_space(24.0);
                    }
                    let mut clicked: Option<usize> = None;
                    for (i, item) in picker.items.iter().enumerate() {
                        let selected =
                            item.kind == PickKind::City && item.key == picker.selected_city;
                        if picker_row(ui, pal, lang, item.kind, &item.label, selected) {
                            clicked = Some(i);
                        }
                    }
                    if let Some(i) = clicked {
                        if let Some(item) = picker.items.get(i).cloned() {
                            match item.kind {
                                PickKind::Country => {
                                    picker.country = Some(item.key);
                                    picker.mode_country = false;
                                    picker.query.clear();
                                    picker.dirty = true;
                                    changed = true;
                                }
                                PickKind::City => {
                                    picker.selected_city = item.key;
                                    changed = true;
                                }
                            }
                        }
                    }
                });
        });

    ui.add_space(8.0);
    if let Some(city) = find_city(&picker.selected_city) {
        egui::Frame::NONE
            .fill(pal.primary_soft)
            .corner_radius(12.0)
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(icon_rich(ic::LOCATION, 17.0, pal.primary));
                    ui.label(rich(
                        tr(lang, "selected_city"),
                        Weight::Medium,
                        12.0,
                        pal.primary,
                        lang,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rich(
                            format!(
                                "{}, {}",
                                tr_city(city, lang),
                                tr_country(city.country, lang)
                            ),
                            Weight::SemiBold,
                            13.0,
                            pal.ink,
                            lang,
                        ));
                    });
                });
            });
    }
    changed
}

pub struct SettingsOutcome {
    pub city: String,
    pub language: String,
    pub iqama: HashMap<String, i64>,
    pub notifications: NotificationSettings,
    pub mini_bar: bool,
}

pub enum SettingsAction {
    None,
    Cancel,
    Save(SettingsOutcome),
    Quit,
}

pub struct SettingsState {
    pub lang: String,
    pub picker: CityPicker,
    pub tab: usize,
    pub iqama: HashMap<String, i64>,
    pub notifications: NotificationSettings,
    pub mini_bar: bool,
    pub status: Option<String>,
    pub tray_status: TrayStatus,
}

impl SettingsState {
    pub fn new(
        settings: &Settings,
        iqama: &HashMap<String, i64>,
        notifications: &NotificationSettings,
        tray_status: TrayStatus,
    ) -> Self {
        Self {
            lang: settings.language.clone(),
            picker: CityPicker::new(&settings.city),
            tab: 0,
            iqama: iqama.clone(),
            notifications: notifications.clone(),
            mini_bar: settings.mini_bar,
            status: None,
            tray_status,
        }
    }
}

pub fn tray_status_description(lang: &str, status: &TrayStatus) -> (String, String) {
    match status {
        TrayStatus::Available => (tr(lang, "tray_available"), tr(lang, "tray_available_desc")),
        TrayStatus::Unavailable(TrayUnavailableReason::NoWatcher) => (
            tr(lang, "tray_no_watcher"),
            tr(lang, "tray_no_watcher_desc"),
        ),
        TrayStatus::Unavailable(TrayUnavailableReason::NoHost) => {
            (tr(lang, "tray_no_host"), tr(lang, "tray_no_host_desc"))
        }
        TrayStatus::Unavailable(TrayUnavailableReason::Other(detail)) => (
            tr(lang, "tray_failed"),
            tr(lang, "tray_failed_desc").replacen("{}", detail, 1),
        ),
    }
}

fn modal_header(ui: &mut Ui, pal: &Pal, lang: &str, title: &str, subtitle: &str, close: &mut bool) {
    egui::Frame::NONE
        .inner_margin(Margin {
            left: 26,
            right: 20,
            top: 20,
            bottom: 14,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(rich(title, Weight::SemiBold, 21.0, pal.ink, lang));
                    if !subtitle.is_empty() {
                        ui.add_space(-4.0);
                        ui.label(rich(subtitle, Weight::Regular, 12.5, pal.ink_muted, lang));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if design::icon_button(ui, pal, ic::CLOSE, "", false, true).clicked() {
                        *close = true;
                    }
                });
            });
        });
}

fn settings_tab(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    glyph: &str,
    label: &str,
    selected: bool,
) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 38.0), Sense::click());
    let hovered = resp.hovered();
    let bg = if selected {
        pal.primary_soft
    } else if hovered {
        pal.surface_alt
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        pal.primary
    } else if hovered {
        pal.ink
    } else {
        pal.ink_soft
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 11.0, bg);
    if selected {
        painter.rect_stroke(
            rect,
            11.0,
            Stroke::new(1.0, with_alpha(pal.primary, 80)),
            StrokeKind::Inside,
        );
    }
    let text_font = font(Weight::SemiBold, 13.0, lang);
    let text_w = text_galley(&painter, label, text_font.clone(), fg).size().x;
    let total = 20.0 + 6.0 + text_w;
    let start = rect.center().x - total / 2.0;
    painter.text(
        egui::pos2(start, rect.center().y),
        Align2::LEFT_CENTER,
        glyph,
        icon_font(18.0),
        fg,
    );
    paint_text(
        &painter,
        egui::pos2(start + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        text_font,
        fg,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn language_card(
    ui: &mut Ui,
    pal: &Pal,
    code: &str,
    name: &str,
    selected: bool,
    width: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 56.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    let fill = if selected {
        pal.primary_soft
    } else if hovered {
        pal.surface_alt
    } else {
        pal.surface
    };
    painter.rect_filled(rect, 12.0, fill);
    painter.rect_stroke(
        rect,
        12.0,
        Stroke::new(
            if selected { 1.5 } else { 1.0 },
            if selected { pal.primary } else { pal.border },
        ),
        StrokeKind::Inside,
    );
    let text_color = if selected { pal.primary } else { pal.ink };
    paint_text(
        &painter,
        egui::pos2(rect.left() + 14.0, rect.center().y - 7.0),
        Align2::LEFT_CENTER,
        name,
        font(Weight::SemiBold, 14.0, code),
        text_color,
    );
    painter.text(
        egui::pos2(rect.left() + 14.0, rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        code.to_uppercase(),
        font(Weight::Medium, 10.0, "en"),
        pal.ink_muted,
    );
    if selected {
        painter.circle_filled(
            egui::pos2(rect.right() - 18.0, rect.center().y),
            10.0,
            pal.primary,
        );
        painter.text(
            egui::pos2(rect.right() - 18.0, rect.center().y),
            Align2::CENTER_CENTER,
            ic::CHECK,
            icon_font(14.0),
            pal.on_primary,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn tray_status_card(ui: &mut Ui, pal: &Pal, lang: &str, status: &TrayStatus) {
    let (title, desc) = tray_status_description(lang, status);
    let (glyph, fg, bg) = if status.is_available() {
        (ic::CHECK_CIRCLE, pal.success, pal.primary_soft)
    } else {
        (ic::WARNING, pal.danger, pal.danger_soft)
    };
    egui::Frame::NONE
        .fill(pal.surface_alt)
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon_badge(ui, 36.0, bg, fg, glyph);
                ui.vertical(|ui| {
                    let desc = wrap_text(
                        ui.painter(),
                        &desc,
                        font(Weight::Regular, 11.5, lang),
                        pal.ink_muted,
                        (ui.available_width() - 2.0).max(80.0),
                    );
                    ui.label(rich(title, Weight::SemiBold, 14.0, pal.ink, lang));
                    ui.add_space(-4.0);
                    ui.label(rich(desc, Weight::Regular, 11.5, pal.ink_muted, lang));
                });
            });
        });
}

fn settings_general_tab(ui: &mut Ui, pal: &Pal, state: &mut SettingsState) {
    section_label(ui, pal, &state.lang, &tr(&state.lang, "language"));
    ui.add_space(-2.0);
    ui.horizontal(|ui| {
        let spacing = 10.0;
        let width = (ui.available_width() - spacing * 2.0) / 3.0;
        for (i, (code, name)) in LANGUAGES.iter().enumerate() {
            if language_card(ui, pal, code, name, state.lang == *code, width) {
                state.lang = code.to_string();
            }
            if i < LANGUAGES.len() - 1 {
                ui.add_space(spacing - ui.spacing().item_spacing.x);
            }
        }
    });
    ui.add_space(10.0);
    section_label(ui, pal, &state.lang, &tr(&state.lang, "select_country"));
    ui.add_space(2.0);
    picker_ui(ui, &mut state.picker, &state.lang, pal, 212.0);
    ui.add_space(12.0);
    settings_row(
        ui,
        pal,
        &state.lang,
        ic::TIMER,
        &tr(&state.lang, "mini_bar_title"),
        &tr(&state.lang, "mini_bar_desc"),
        |ui| {
            toggle_switch(ui, pal, "mini_bar_toggle", &mut state.mini_bar);
        },
    );
    ui.add_space(8.0);
    section_label(ui, pal, &state.lang, &tr(&state.lang, "tray_status"));
    ui.add_space(2.0);
    tray_status_card(ui, pal, &state.lang, &state.tray_status);
}

fn prayer_badge(ui: &mut Ui, pal: &Pal, index: usize, size: f32) {
    icon_badge(ui, size, pal.surface_alt, pal.primary, PRAYER_ICONS[index]);
}

fn settings_iqama_tab(ui: &mut Ui, pal: &Pal, state: &mut SettingsState) {
    ui.label(rich(
        tr(&state.lang, "iqama_title"),
        Weight::SemiBold,
        16.0,
        pal.ink,
        &state.lang,
    ));
    ui.label(rich(
        tr(&state.lang, "iqama_sub"),
        Weight::Regular,
        12.5,
        pal.ink_muted,
        &state.lang,
    ));
    ui.add_space(4.0);
    for (i, prayer) in PRAYERS.iter().enumerate() {
        egui::Frame::NONE
            .fill(pal.surface_alt)
            .corner_radius(12.0)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    prayer_badge(ui, pal, i, 36.0);
                    ui.vertical(|ui| {
                        ui.label(rich(
                            tr_prayer(&state.lang, prayer),
                            Weight::SemiBold,
                            14.0,
                            pal.ink,
                            &state.lang,
                        ));
                        ui.add_space(-4.0);
                        ui.label(rich(
                            tr(&state.lang, "after_adhan"),
                            Weight::Regular,
                            11.5,
                            pal.ink_muted,
                            &state.lang,
                        ));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let id = format!("iqama_{prayer}");
                        let value = state.iqama.entry(prayer.to_string()).or_insert(15);
                        stepper(ui, pal, &state.lang, &id, value, 0..=60, "min");
                    });
                });
            });
    }
    ui.add_space(2.0);
    if button(
        ui,
        pal,
        &state.lang,
        &tr(&state.lang, "reset_defaults"),
        Some(ic::RESTART),
        BtnKind::Ghost,
        true,
    )
    .clicked()
    {
        state.iqama = default_iqama();
    }
}

fn settings_row(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    glyph: &str,
    title: &str,
    desc: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    egui::Frame::NONE
        .fill(pal.surface_alt)
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icon_badge(ui, 36.0, pal.surface, pal.primary, glyph);
                ui.vertical(|ui| {
                    ui.label(rich(title, Weight::SemiBold, 14.0, pal.ink, lang));
                    ui.add_space(-4.0);
                    ui.label(rich(desc, Weight::Regular, 11.5, pal.ink_muted, lang));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), add_contents);
            });
        });
}

fn settings_notifications_tab(ui: &mut Ui, pal: &Pal, state: &mut SettingsState) {
    ui.label(rich(
        tr(&state.lang, "notifications_title"),
        Weight::SemiBold,
        16.0,
        pal.ink,
        &state.lang,
    ));
    ui.label(rich(
        tr(&state.lang, "notifications_sub"),
        Weight::Regular,
        12.5,
        pal.ink_muted,
        &state.lang,
    ));
    ui.add_space(4.0);

    settings_row(
        ui,
        pal,
        &state.lang,
        if state.notifications.sound_enabled {
            ic::VOLUME_UP
        } else {
            ic::VOLUME_OFF
        },
        &tr(&state.lang, "sound"),
        &tr(&state.lang, "sound_desc"),
        |ui| {
            toggle_switch(
                ui,
                pal,
                "sound_toggle",
                &mut state.notifications.sound_enabled,
            );
        },
    );

    settings_row(
        ui,
        pal,
        &state.lang,
        ic::TIMER,
        &tr(&state.lang, "reminder_interval"),
        &tr(&state.lang, "notif_interval_desc"),
        |ui| {
            stepper(
                ui,
                pal,
                &state.lang,
                "notif_interval",
                &mut state.notifications.notification_interval,
                1..=10,
                "min",
            );
        },
    );

    settings_row(
        ui,
        pal,
        &state.lang,
        ic::SNOOZE,
        &tr(&state.lang, "snooze"),
        &tr(&state.lang, "snooze_desc"),
        |ui| {
            stepper(
                ui,
                pal,
                &state.lang,
                "notif_snooze",
                &mut state.notifications.snooze_duration,
                1..=30,
                "min",
            );
        },
    );

    ui.add_space(6.0);
    section_label(ui, pal, &state.lang, &tr(&state.lang, "prayer_times"));
    ui.add_space(-2.0);
    for (i, prayer) in PRAYERS.iter().enumerate() {
        let notif: &mut PrayerNotification = state
            .notifications
            .prayer_mut(prayer)
            .unwrap_or_else(|| unreachable!());
        egui::Frame::NONE
            .fill(pal.surface_alt)
            .corner_radius(12.0)
            .inner_margin(Margin::symmetric(14, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    prayer_badge(ui, pal, i, 34.0);
                    ui.label(rich(
                        tr_prayer(&state.lang, prayer),
                        Weight::SemiBold,
                        14.0,
                        if notif.enabled {
                            pal.ink
                        } else {
                            pal.ink_muted
                        },
                        &state.lang,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        toggle_switch(ui, pal, "prayer_notif", &mut notif.enabled);
                        ui.add_space(4.0);
                        ui.label(rich(
                            tr(&state.lang, "reminders"),
                            Weight::Medium,
                            11.5,
                            pal.ink_muted,
                            &state.lang,
                        ));
                        let id = format!("notif_repeat_{prayer}");
                        ui.add_enabled_ui(notif.enabled, |ui| {
                            stepper(
                                ui,
                                pal,
                                &state.lang,
                                &id,
                                &mut notif.repeat_count,
                                1..=10,
                                "x",
                            );
                        });
                    });
                });
            });
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if button(
            ui,
            pal,
            &state.lang,
            &tr(&state.lang, "send_test"),
            Some(ic::NOTIFICATIONS_ACTIVE),
            BtnKind::Secondary,
            true,
        )
        .clicked()
        {
            let now = chrono::Local::now().format("%H:%M").to_string();
            notify::send_test_notification(state.notifications.sound_enabled, &now);
            state.status = Some(tr(&state.lang, "test_sent"));
        }
        if let Some(status) = &state.status {
            ui.label(rich(
                format!("{} {}", ic::CHECK_CIRCLE, status),
                Weight::Medium,
                12.0,
                pal.success,
                &state.lang,
            ));
        }
    });
}

pub fn show_settings_modal(
    ctx: &egui::Context,
    open: &mut bool,
    state: &mut SettingsState,
    pal: &Pal,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    let mut close = false;
    modal_backdrop(ctx, pal);
    let vp = ctx.viewport_rect();
    let modal_w = 780.0_f32.min((vp.width() - 24.0).max(340.0));
    let modal_h = 680.0_f32.min((vp.height() - 24.0).max(360.0));

    egui::Window::new("settings_modal")
        .title_bar(false)
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_size([modal_w, modal_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            modal_header(
                ui,
                pal,
                &state.lang,
                &tr(&state.lang, "settings"),
                &tr(&state.lang, "settings_sub"),
                &mut close,
            );
            design::hline(ui, pal);

            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let spacing = 8.0;
                        let width = (ui.available_width() - spacing * 2.0) / 3.0;
                        let items = [
                            (ic::TUNE, tr(&state.lang, "general")),
                            (ic::SCHEDULE, tr(&state.lang, "iqama_tab")),
                            (ic::NOTIFICATIONS, tr(&state.lang, "notifications_tab")),
                        ];
                        for (i, (glyph, label)) in items.iter().enumerate() {
                            ui.allocate_ui_with_layout(
                                egui::vec2(width, 38.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_width(width);
                                    if settings_tab(
                                        ui,
                                        pal,
                                        &state.lang,
                                        glyph,
                                        label,
                                        state.tab == i,
                                    ) {
                                        state.tab = i;
                                    }
                                },
                            );
                            if i < items.len() - 1 {
                                ui.add_space(spacing - ui.spacing().item_spacing.x);
                            }
                        }
                    });
                });

            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 4))
                .show(ui, |ui| {
                    let scroll_h = (ui.available_height() - 82.0).max(90.0);
                    ScrollArea::vertical()
                        .id_salt("settings_scroll")
                        .max_height(scroll_h)
                        .min_scrolled_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match state.tab {
                            0 => settings_general_tab(ui, pal, state),
                            1 => settings_iqama_tab(ui, pal, state),
                            _ => settings_notifications_tab(ui, pal, state),
                        });
                });

            let spacer = (ui.available_height() - 71.0).max(0.0);
            ui.add_space(spacer);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 15))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if button(
                            ui,
                            pal,
                            &state.lang,
                            &tr(&state.lang, "quit_app"),
                            Some(ic::CLOSE),
                            BtnKind::Ghost,
                            true,
                        )
                        .clicked()
                        {
                            action = SettingsAction::Quit;
                        }
                        ui.label(icon_rich(ic::VERIFIED, 15.0, pal.ink_muted));
                        ui.label(rich(
                            tr(&state.lang, "changes_local"),
                            Weight::Regular,
                            11.5,
                            pal.ink_muted,
                            &state.lang,
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                pal,
                                &state.lang,
                                &tr(&state.lang, "save_changes"),
                                Some(ic::SAVE),
                                BtnKind::Primary,
                                true,
                            )
                            .clicked()
                            {
                                action = SettingsAction::Save(SettingsOutcome {
                                    city: state.picker.selected_city.clone(),
                                    language: state.lang.clone(),
                                    iqama: state.iqama.clone(),
                                    notifications: state.notifications.clone(),
                                    mini_bar: state.mini_bar,
                                });
                            }
                            ui.add_space(2.0);
                            if button(
                                ui,
                                pal,
                                &state.lang,
                                &tr(&state.lang, "cancel"),
                                None,
                                BtnKind::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                action = SettingsAction::Cancel;
                            }
                        });
                    });
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || close {
        if !matches!(action, SettingsAction::Save(_)) {
            action = SettingsAction::Cancel;
        }
    }
    if !matches!(action, SettingsAction::None) {
        *open = false;
    }
    action
}

fn language_pill(ui: &mut Ui, pal: &Pal, code: &str, name: &str, selected: bool) -> bool {
    let font_id = font(Weight::SemiBold, 12.5, code);
    let text_w = text_galley(ui.painter(), name, font_id.clone(), pal.ink)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(text_w + 28.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    let bg = if selected {
        pal.primary
    } else if hovered {
        pal.surface_hi
    } else {
        pal.surface_alt
    };
    painter.rect_filled(rect, 16.0, bg);
    paint_text(
        &painter,
        rect.center(),
        Align2::CENTER_CENTER,
        name,
        font_id,
        if selected {
            pal.on_primary
        } else {
            pal.ink_soft
        },
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub fn show_welcome_modal(
    ctx: &egui::Context,
    open: &mut bool,
    picker: &mut CityPicker,
    lang: &mut String,
    pal: &Pal,
) -> Option<String> {
    let mut accepted: Option<String> = None;
    let mut close = false;
    modal_backdrop(ctx, pal);
    let vp = ctx.viewport_rect();
    let modal_w = 620.0_f32.min((vp.width() - 24.0).max(340.0));
    let modal_h = 620.0_f32.min((vp.height() - 24.0).max(360.0));
    let list_h = (modal_h - 370.0).clamp(110.0, 250.0);

    egui::Window::new("welcome_modal")
        .title_bar(false)
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_size([modal_w, modal_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut changed_lang: Option<&'static str> = None;
            {
                let lang_now: &str = lang.as_str();
                egui::Frame::NONE
                    .inner_margin(Margin {
                        left: 28,
                        right: 22,
                        top: 22,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            icon_badge(ui, 48.0, pal.primary, pal.on_primary, ic::MOSQUE);
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.label(rich(
                                    tr(lang_now, "welcome").trim_start_matches(['🕌', ' ']),
                                    Weight::SemiBold,
                                    23.0,
                                    pal.ink,
                                    lang_now,
                                ));
                                ui.add_space(-4.0);
                                ui.label(rich(
                                    tr(lang_now, "welcome_sub"),
                                    Weight::Regular,
                                    12.5,
                                    pal.ink_muted,
                                    lang_now,
                                ));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if design::icon_button(ui, pal, ic::CLOSE, "", false, true)
                                    .clicked()
                                {
                                    close = true;
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            for (code, name) in LANGUAGES {
                                if language_pill(ui, pal, code, name, lang_now == code) {
                                    changed_lang = Some(code);
                                }
                            }
                        });
                    });
            }
            if let Some(code) = changed_lang {
                *lang = code.to_string();
                picker.dirty = true;
            }
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 10))
                .show(ui, |ui| {
                    let lang_now: &str = lang.as_str();
                    ui.label(rich(
                        tr(lang_now, "select_city"),
                        Weight::Medium,
                        13.0,
                        pal.ink_soft,
                        lang_now,
                    ));
                    ui.add_space(2.0);
                    picker_ui(ui, picker, lang_now, pal, list_h);
                });
            let spacer = (ui.available_height() - 71.0).max(0.0);
            ui.add_space(spacer);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 15))
                .show(ui, |ui| {
                    let lang_now: &str = lang.as_str();
                    ui.horizontal(|ui| {
                        ui.label(icon_rich(ic::VERIFIED, 15.0, pal.ink_muted));
                        ui.label(rich(
                            tr(lang_now, "changes_local"),
                            Weight::Regular,
                            11.5,
                            pal.ink_muted,
                            lang_now,
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                pal,
                                lang_now,
                                &tr(lang_now, "get_started"),
                                Some(ic::ARROW_FORWARD),
                                BtnKind::Primary,
                                true,
                            )
                            .clicked()
                            {
                                accepted = Some(picker.selected_city.clone());
                            }
                            ui.add_space(2.0);
                            if button(
                                ui,
                                pal,
                                lang_now,
                                &tr(lang_now, "cancel"),
                                None,
                                BtnKind::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                close = true;
                            }
                        });
                    });
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || close {
        *open = false;
    }
    if accepted.is_some() {
        *open = false;
    }
    accepted
}

pub fn show_city_modal(
    ctx: &egui::Context,
    open: &mut bool,
    picker: &mut CityPicker,
    lang: &str,
    pal: &Pal,
) -> Option<String> {
    show_city_picker_modal(
        ctx,
        open,
        picker,
        lang,
        pal,
        &tr(lang, "choose_city"),
        &tr(lang, "choose_city_sub"),
    )
}

/// Searchable two-step country/city picker modal with a custom title.
#[allow(clippy::too_many_arguments)]
pub fn show_city_picker_modal(
    ctx: &egui::Context,
    open: &mut bool,
    picker: &mut CityPicker,
    lang: &str,
    pal: &Pal,
    title: &str,
    subtitle: &str,
) -> Option<String> {
    let mut accepted: Option<String> = None;
    let mut close = false;
    modal_backdrop(ctx, pal);
    let vp = ctx.viewport_rect();
    let modal_w = 620.0_f32.min((vp.width() - 24.0).max(340.0));
    let modal_h = 640.0_f32.min((vp.height() - 24.0).max(360.0));
    let list_h = (modal_h - 322.0).clamp(110.0, 318.0);

    egui::Window::new("city_modal")
        .title_bar(false)
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_size([modal_w, modal_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            modal_header(ui, pal, lang, title, subtitle, &mut close);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 10))
                .show(ui, |ui| {
                    picker_ui(ui, picker, lang, pal, list_h);
                });
            let spacer = (ui.available_height() - 71.0).max(0.0);
            ui.add_space(spacer);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(26, 15))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(icon_rich(ic::MY_LOCATION, 15.0, pal.ink_muted));
                        ui.label(rich(
                            tr(lang, "selected_city"),
                            Weight::Regular,
                            11.5,
                            pal.ink_muted,
                            lang,
                        ));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can_accept = !picker.selected_city.is_empty();
                            if button(
                                ui,
                                pal,
                                lang,
                                &tr(lang, "add_city"),
                                Some(ic::CHECK),
                                BtnKind::Primary,
                                can_accept,
                            )
                            .clicked()
                            {
                                accepted = Some(picker.selected_city.clone());
                            }
                            ui.add_space(2.0);
                            if button(
                                ui,
                                pal,
                                lang,
                                &tr(lang, "cancel"),
                                None,
                                BtnKind::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                close = true;
                            }
                        });
                    });
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || close {
        *open = false;
    }
    if accepted.is_some() {
        *open = false;
    }
    accepted
}

/// A compact confirmation modal. Returns Some(true) for confirm, Some(false)
/// for cancel/close, or None while it remains open.
pub fn show_confirm_modal(
    ctx: &egui::Context,
    pal: &Pal,
    lang: &str,
    icon: &str,
    title: &str,
    body: &str,
    confirm_label: &str,
    cancel_label: &str,
) -> Option<bool> {
    let mut close = false;
    let mut result = None;
    modal_backdrop(ctx, pal);
    let vp = ctx.viewport_rect();
    let modal_w = 500.0_f32.min((vp.width() - 24.0).max(320.0));
    let modal_h = 240.0_f32.min((vp.height() - 24.0).max(220.0));
    egui::Window::new("confirm_modal")
        .title_bar(false)
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_size([modal_w, modal_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: 28,
                    right: 22,
                    top: 22,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icon_badge(ui, 46.0, pal.primary_soft, pal.primary, icon);
                        ui.label(rich(title, Weight::SemiBold, 20.0, pal.ink, lang));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if design::icon_button(ui, pal, ic::CLOSE, "", false, true).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 6))
                .show(ui, |ui| {
                    let body = wrap_text(
                        ui.painter(),
                        body,
                        font(Weight::Regular, 13.5, lang),
                        pal.ink_soft,
                        (ui.available_width() - 2.0).max(80.0),
                    );
                    ui.label(rich(body, Weight::Regular, 13.5, pal.ink_soft, lang));
                });
            let spacer = (ui.available_height() - 71.0).max(0.0);
            ui.add_space(spacer);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 16))
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(
                            ui,
                            pal,
                            lang,
                            confirm_label,
                            Some(ic::REFRESH),
                            BtnKind::Primary,
                            true,
                        )
                        .clicked()
                        {
                            result = Some(true);
                        }
                        ui.add_space(2.0);
                        if button(ui, pal, lang, cancel_label, None, BtnKind::Secondary, true)
                            .clicked()
                        {
                            result = Some(false);
                        }
                    });
                });
        });
    if result.is_none() && (close || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        result = Some(false);
    }
    result
}

/// A compact informational modal. Returns true when it should be dismissed.
pub fn show_info_modal(
    ctx: &egui::Context,
    pal: &Pal,
    lang: &str,
    icon: &str,
    title: &str,
    body: &str,
) -> bool {
    let mut close = false;
    let mut dismissed = false;
    modal_backdrop(ctx, pal);
    let vp = ctx.viewport_rect();
    let modal_w = 500.0_f32.min((vp.width() - 24.0).max(320.0));
    let modal_h = 280.0_f32.min((vp.height() - 24.0).max(240.0));
    egui::Window::new("info_modal")
        .title_bar(false)
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_size([modal_w, modal_h])
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(modal_frame(pal))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::NONE
                .inner_margin(Margin {
                    left: 28,
                    right: 22,
                    top: 22,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        icon_badge(ui, 46.0, pal.primary_soft, pal.primary, icon);
                        ui.label(rich(title, Weight::SemiBold, 20.0, pal.ink, lang));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if design::icon_button(ui, pal, ic::CLOSE, "", false, true).clicked() {
                                close = true;
                            }
                        });
                    });
                });
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 6))
                .show(ui, |ui| {
                    let body = wrap_text(
                        ui.painter(),
                        body,
                        font(Weight::Regular, 13.5, lang),
                        pal.ink_soft,
                        (ui.available_width() - 2.0).max(80.0),
                    );
                    ui.label(rich(body, Weight::Regular, 13.5, pal.ink_soft, lang));
                });
            let spacer = (ui.available_height() - 71.0).max(0.0);
            ui.add_space(spacer);
            design::hline(ui, pal);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(28, 16))
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(
                            ui,
                            pal,
                            lang,
                            &tr(lang, "ok"),
                            Some(ic::CHECK),
                            BtnKind::Primary,
                            true,
                        )
                        .clicked()
                        {
                            dismissed = true;
                        }
                    });
                });
        });
    dismissed || close || ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

#[allow(dead_code)]
pub fn default_notification_for(_prayer: &str) -> PrayerNotification {
    PrayerNotification::default()
}
