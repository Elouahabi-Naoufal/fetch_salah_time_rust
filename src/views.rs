use std::collections::HashMap;

use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Margin, Response, ScrollArea, Sense, Ui,
};

use crate::constants::find_city;
use crate::database::get_all_prayer_times;
use crate::design::ic;
use crate::design::{
    BtnKind, Pal, Weight, button, flat_card, font, icon_badge, icon_button, icon_font, icon_rich,
    paint_text, rich,
};
use crate::translations::{tr, tr_city, tr_day, tr_day_short, tr_month, tr_prayer};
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

pub struct TimezoneState {
    pub cities: Vec<String>,
    pub data: HashMap<String, HashMap<String, PrayerTimes>>,
    dirty: bool,
}

impl TimezoneState {
    pub fn new(current_city: &str) -> Self {
        let mut cities: Vec<String> = [
            "Tangier",
            "Casablanca",
            "Rabat",
            "Marrakech",
            "Fes",
            "Agadir",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        if !cities.iter().any(|c| c == current_city) {
            cities.insert(0, current_city.to_string());
        }
        let mut s = Self {
            cities,
            data: HashMap::new(),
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

    pub fn add_city(&mut self, city: &str) {
        if !self.cities.iter().any(|c| c == city) {
            self.cities.push(city.to_string());
            self.dirty = true;
        }
    }
}

fn table_header(ui: &mut Ui, pal: &Pal, lang: &str, labels: &[String], widths: &[f32]) {
    let total: f32 = widths.iter().sum();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(total, 30.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let mut x = rect.left();
        for (label, width) in labels.iter().zip(widths.iter()) {
            paint_text(
                &painter,
                egui::pos2(x + 10.0, rect.center().y),
                Align2::LEFT_CENTER,
                &label.to_uppercase(),
                font(Weight::SemiBold, 10.5, lang),
                pal.ink_muted,
            );
            x += *width;
        }
    });
}

fn table_row(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    row_id: usize,
    cells: &[String],
    widths: &[f32],
    highlight: bool,
    action: Option<&str>,
) -> bool {
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total, 36.0), Sense::hover());
    let (bg, text_color) = if highlight {
        (pal.primary_soft, pal.primary)
    } else {
        (Color32::TRANSPARENT, pal.ink)
    };
    let painter = ui.painter_at(rect);
    if highlight {
        painter.rect_filled(rect, 10.0, bg);
    }
    let mut x = rect.left();
    for (i, (cell, width)) in cells.iter().zip(widths.iter()).enumerate() {
        let color = if highlight && i == 0 {
            pal.primary
        } else {
            text_color
        };
        let weight = if i == 0 && (highlight || action.is_none()) {
            Weight::SemiBold
        } else {
            Weight::Medium
        };
        let cell_clip = egui::Rect::from_min_max(
            egui::pos2(x, rect.top()),
            egui::pos2(x + width - 4.0, rect.bottom()),
        );
        let painter = ui.painter_at(cell_clip);
        paint_text(
            &painter,
            egui::pos2(x + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            cell,
            font(weight, 13.0, lang),
            color,
        );
        x += *width;
    }
    if let Some(glyph) = action {
        let action_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 20.0, rect.center().y),
            egui::vec2(28.0, 28.0),
        );
        let resp = ui
            .interact(
                action_rect,
                ui.scope_id().with(("row_action", row_id)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr(lang, "remove"));
        let hovered = resp.hovered();
        let p = ui.painter_at(action_rect);
        if hovered {
            p.rect_filled(action_rect, 8.0, pal.danger_soft);
        }
        p.text(
            action_rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            icon_font(18.0),
            if hovered { pal.danger } else { pal.ink_muted },
        );
        return resp.clicked();
    }
    false
}

fn nav_button(ui: &mut Ui, pal: &Pal, glyph: &str, tooltip: &str) -> Response {
    icon_button(ui, pal, glyph, tooltip, false, true)
}

fn date_prayer_cells(prayers: Option<&PrayerTimes>) -> Vec<String> {
    VIEW_PRAYERS
        .iter()
        .map(|p| {
            prayers
                .map(|pt| pt.time_string(p))
                .unwrap_or_else(|| "--:--".to_string())
        })
        .collect()
}

fn prayer_header_labels(lang: &str) -> Vec<String> {
    VIEW_PRAYERS.iter().map(|p| tr_prayer(lang, p)).collect()
}

fn monthly_rows(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    state: &MonthlyState,
    today: NaiveDate,
    widths: &[f32],
) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut day = 1u32;
    loop {
        let Some(date) = NaiveDate::from_ymd_opt(state.year, state.month, day) else {
            break;
        };
        let date_key = date.format("%d/%m").to_string();
        let short_day = tr_day_short(lang, date.weekday().num_days_from_monday() as usize);
        let mut cells = vec![format!("{}, {:02}", short_day, day)];
        cells.extend(date_prayer_cells(state.data.get(&date_key)));
        table_row(
            ui,
            pal,
            lang,
            day as usize,
            &cells,
            widths,
            date == today,
            None,
        );
        day += 1;
    }
}

fn weekly_rows(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    state: &WeeklyState,
    today: NaiveDate,
    widths: &[f32],
) {
    ui.spacing_mut().item_spacing.y = 2.0;
    for i in 0..7 {
        let day = state.week_start + Duration::days(i);
        let date_key = day.format("%d/%m").to_string();
        let day_name = tr_day(lang, day.weekday().num_days_from_monday() as usize);
        let mut cells = vec![format!("{}  ·  {}", day_name, date_key)];
        cells.extend(date_prayer_cells(state.data.get(&date_key)));
        table_row(
            ui,
            pal,
            lang,
            i as usize,
            &cells,
            widths,
            day == today,
            None,
        );
    }
}

fn world_rows(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    state: &TimezoneState,
    current_city: &str,
    today_key: &str,
    now_str: &str,
    widths: &[f32],
) -> Option<usize> {
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut remove_idx = None;
    for (idx, city_key) in state.cities.iter().enumerate() {
        let city_label = find_city(city_key)
            .map(|c| tr_city(c, lang))
            .unwrap_or_else(|| city_key.clone());
        let day_prayers = state.data.get(city_key).and_then(|m| m.get(today_key));
        let mut cells = vec![city_label, now_str.to_string()];
        cells.extend(date_prayer_cells(day_prayers));
        let can_remove = state.cities.len() > 1;
        if table_row(
            ui,
            pal,
            lang,
            idx,
            &cells,
            widths,
            city_key == current_city,
            if can_remove { Some(ic::CLOSE) } else { None },
        ) {
            remove_idx = Some(idx);
        }
    }
    remove_idx
}

pub fn show_monthly_page(ui: &mut Ui, lang: &str, pal: &Pal, state: &mut MonthlyState) {
    if state.dirty {
        state.reload();
    }
    let today = Local::now().date_naive();
    let city_name = find_city(&state.city)
        .map(|c| tr_city(c, lang))
        .unwrap_or_else(|| state.city.clone());

    flat_card(pal)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if nav_button(ui, pal, ic::CHEVRON_LEFT, &tr(lang, "previous")).clicked() {
                    if state.month == 1 {
                        state.month = 12;
                        state.year -= 1;
                    } else {
                        state.month -= 1;
                    }
                    state.dirty = true;
                }
                ui.add_space(2.0);
                ui.label(rich(
                    format!(
                        "{} {}",
                        tr_month(lang, (state.month - 1) as usize),
                        state.year
                    ),
                    Weight::SemiBold,
                    20.0,
                    pal.ink,
                    lang,
                ));
                ui.add_space(2.0);
                if nav_button(ui, pal, ic::CHEVRON_RIGHT, &tr(lang, "next")).clicked() {
                    if state.month == 12 {
                        state.month = 1;
                        state.year += 1;
                    } else {
                        state.month += 1;
                    }
                    state.dirty = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if state.year != today.year() || state.month != today.month() {
                        if button(
                            ui,
                            pal,
                            lang,
                            &tr(lang, "today"),
                            Some(ic::TODAY),
                            BtnKind::Secondary,
                            true,
                        )
                        .clicked()
                        {
                            state.year = today.year();
                            state.month = today.month();
                            state.dirty = true;
                        }
                        ui.add_space(4.0);
                    }
                    ui.label(rich(city_name, Weight::Medium, 13.0, pal.ink_muted, lang));
                    ui.label(icon_rich(ic::LOCATION, 16.0, pal.ink_muted));
                });
            });
        });

    ui.add_space(12.0);

    flat_card(pal)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            let min_w = 620.0;
            let total = inner_w.max(min_w);
            let first = 160.0;
            let rest = (total - first) / 5.0;
            let mut widths = vec![first];
            widths.extend(std::iter::repeat_n(rest, 5));
            let mut headers = vec![tr(lang, "date_label")];
            headers.extend(prayer_header_labels(lang));
            let height = (ui.available_height() - 6.0).max(180.0);
            if inner_w + 0.5 < min_w {
                ScrollArea::both()
                    .id_salt("monthly_scroll_small")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(total);
                        table_header(ui, pal, lang, &headers, &widths);
                        monthly_rows(ui, pal, lang, state, today, &widths);
                    });
            } else {
                table_header(ui, pal, lang, &headers, &widths);
                ScrollArea::vertical()
                    .id_salt("monthly_scroll")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        monthly_rows(ui, pal, lang, state, today, &widths);
                    });
            }
        });
}

pub fn show_weekly_page(ui: &mut Ui, lang: &str, pal: &Pal, state: &mut WeeklyState) {
    if state.dirty {
        state.reload();
    }
    let today = Local::now().date_naive();
    let this_week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let city_name = find_city(&state.city)
        .map(|c| tr_city(c, lang))
        .unwrap_or_else(|| state.city.clone());

    let week_end = state.week_start + Duration::days(6);
    let start_month = tr_month(lang, state.week_start.month0() as usize);
    let end_month = tr_month(lang, week_end.month0() as usize);
    let range_label = if state.week_start.month() == week_end.month() {
        format!(
            "{} – {} {} {}",
            state.week_start.day(),
            week_end.day(),
            start_month,
            state.week_start.year()
        )
    } else {
        format!(
            "{} {} – {} {} {}",
            state.week_start.day(),
            start_month,
            week_end.day(),
            end_month,
            state.week_start.year()
        )
    };

    flat_card(pal)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if nav_button(ui, pal, ic::CHEVRON_LEFT, &tr(lang, "previous")).clicked() {
                    state.week_start -= Duration::days(7);
                    state.dirty = true;
                }
                ui.add_space(2.0);
                ui.label(rich(range_label, Weight::SemiBold, 19.0, pal.ink, lang));
                ui.add_space(2.0);
                if nav_button(ui, pal, ic::CHEVRON_RIGHT, &tr(lang, "next")).clicked() {
                    state.week_start += Duration::days(7);
                    state.dirty = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if state.week_start != this_week_start {
                        if button(
                            ui,
                            pal,
                            lang,
                            &tr(lang, "this_week"),
                            Some(ic::TODAY),
                            BtnKind::Secondary,
                            true,
                        )
                        .clicked()
                        {
                            state.week_start = this_week_start;
                            state.dirty = true;
                        }
                        ui.add_space(4.0);
                    }
                    ui.label(rich(city_name, Weight::Medium, 13.0, pal.ink_muted, lang));
                    ui.label(icon_rich(ic::LOCATION, 16.0, pal.ink_muted));
                });
            });
        });

    ui.add_space(12.0);

    flat_card(pal)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            let min_w = 640.0;
            let total = inner_w.max(min_w);
            let first = 190.0;
            let rest = (total - first) / 5.0;
            let mut widths = vec![first];
            widths.extend(std::iter::repeat_n(rest, 5));
            let mut headers = vec![tr(lang, "date_label")];
            headers.extend(prayer_header_labels(lang));
            let height = (ui.available_height() - 6.0).max(180.0);
            if inner_w + 0.5 < min_w {
                ScrollArea::both()
                    .id_salt("weekly_scroll_small")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(total);
                        table_header(ui, pal, lang, &headers, &widths);
                        weekly_rows(ui, pal, lang, state, today, &widths);
                    });
            } else {
                table_header(ui, pal, lang, &headers, &widths);
                ScrollArea::vertical()
                    .id_salt("weekly_scroll")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        weekly_rows(ui, pal, lang, state, today, &widths);
                    });
            }
        });
}

/// Returns true when the user asked to add another city to the comparison.
pub fn show_world_page(
    ui: &mut Ui,
    lang: &str,
    pal: &Pal,
    state: &mut TimezoneState,
    current_city: &str,
) -> bool {
    if state.dirty {
        state.reload();
    }
    let mut add_requested = false;
    let today_key = Local::now().format("%d/%m").to_string();
    let now_str = Local::now().format("%H:%M").to_string();

    flat_card(pal)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icon_badge(ui, 34.0, pal.primary_soft, pal.primary, ic::EXPLORE);
                ui.vertical(|ui| {
                    ui.label(rich(
                        tr(lang, "compare_sub"),
                        Weight::SemiBold,
                        13.5,
                        pal.ink,
                        lang,
                    ));
                    ui.add_space(-4.0);
                    ui.label(rich(
                        tr(lang, "cities_compared").replacen(
                            "{}",
                            &state.cities.len().to_string(),
                            1,
                        ),
                        Weight::Regular,
                        11.5,
                        pal.ink_muted,
                        lang,
                    ));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(
                        ui,
                        pal,
                        lang,
                        &tr(lang, "add_city"),
                        Some(ic::ADD),
                        BtnKind::Primary,
                        true,
                    )
                    .clicked()
                    {
                        add_requested = true;
                    }
                });
            });
        });

    ui.add_space(12.0);

    flat_card(pal)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            let inner_w = ui.available_width();
            let min_w = 720.0;
            let total = inner_w.max(min_w);
            let city_w = 168.0;
            let time_w = 88.0;
            let action_w = 40.0;
            let rest = (total - city_w - time_w - action_w) / 5.0;
            let mut widths = vec![city_w, time_w];
            widths.extend(std::iter::repeat_n(rest, 5));
            widths.push(action_w);
            let mut headers = vec![tr(lang, "location"), tr(lang, "local_time")];
            headers.extend(prayer_header_labels(lang));
            headers.push(String::new());
            let height = (ui.available_height() - 6.0).max(180.0);
            let mut remove_idx: Option<usize> = None;
            if inner_w + 0.5 < min_w {
                ScrollArea::both()
                    .id_salt("tz_scroll_small")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(total);
                        table_header(ui, pal, lang, &headers, &widths);
                        remove_idx = world_rows(
                            ui,
                            pal,
                            lang,
                            state,
                            current_city,
                            &today_key,
                            &now_str,
                            &widths,
                        );
                    });
            } else {
                table_header(ui, pal, lang, &headers, &widths);
                ScrollArea::vertical()
                    .id_salt("tz_scroll")
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        remove_idx = world_rows(
                            ui,
                            pal,
                            lang,
                            state,
                            current_city,
                            &today_key,
                            &now_str,
                            &widths,
                        );
                    });
            }
            if let Some(idx) = remove_idx {
                if state.cities.len() > 1 {
                    state.cities.remove(idx);
                    state.dirty = true;
                }
            }
        });

    add_requested
}
