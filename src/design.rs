//! Shared visual language for the app: palette, typography, icon font and
//! hand-painted widgets. Keeping this in one module gives every screen the same
//! polished, cohesive look.

use std::f32::consts::TAU;
use std::ops::RangeInclusive;
use std::sync::Arc;

use eframe::egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Galley, Margin, Painter, Pos2, Rect, Response, RichText, Sense,
    Shadow, Shape, Stroke, StrokeKind, Ui, WidgetText,
};
use unicode_bidi::BidiInfo;

pub mod ic {
    pub const DASHBOARD: &str = "\u{e871}";
    pub const CALENDAR: &str = "\u{ebcc}";
    pub const WEEK: &str = "\u{e8f3}";
    pub const WORLD: &str = "\u{e80b}";
    pub const SETTINGS: &str = "\u{e8b8}";
    pub const LOCATION: &str = "\u{f1db}";
    pub const REFRESH: &str = "\u{e5d5}";
    pub const DATABASE: &str = "\u{f20e}";
    pub const SEARCH: &str = "\u{ef7a}";
    pub const CLOSE: &str = "\u{e5cd}";
    pub const CHECK: &str = "\u{e668}";
    pub const CHEVRON_LEFT: &str = "\u{e5cb}";
    pub const CHEVRON_RIGHT: &str = "\u{e5cc}";
    pub const MOSQUE: &str = "\u{eab2}";
    pub const FAJR: &str = "\u{f159}";
    pub const SUN: &str = "\u{e518}";
    pub const SUN_BRIGHT: &str = "\u{e430}";
    pub const SUNSET: &str = "\u{e1c6}";
    pub const MOON: &str = "\u{f174}";
    pub const LIGHT_MODE: &str = "\u{e518}";
    pub const DARK_MODE: &str = "\u{e51c}";
    pub const NOTIFICATIONS: &str = "\u{e7f5}";
    pub const NOTIFICATIONS_ACTIVE: &str = "\u{e7f7}";
    pub const CLOUD_OFF: &str = "\u{e2c1}";
    pub const CLOUD_DONE: &str = "\u{e2bf}";
    pub const UPDATE: &str = "\u{e923}";
    pub const ARROW_FORWARD: &str = "\u{e5c8}";
    pub const TODAY: &str = "\u{e8df}";
    pub const TUNE: &str = "\u{e429}";
    pub const MY_LOCATION: &str = "\u{e55c}";
    pub const EXPLORE: &str = "\u{e87a}";
    pub const AUTO_AWESOME: &str = "\u{e65f}";
    pub const CHECK_CIRCLE: &str = "\u{f0be}";
    pub const WARNING: &str = "\u{f083}";
    pub const SNOOZE: &str = "\u{e046}";
    pub const VOLUME_UP: &str = "\u{e050}";
    pub const VOLUME_OFF: &str = "\u{e04f}";
    pub const SCHEDULE: &str = "\u{efd6}";
    pub const TIMER: &str = "\u{e425}";
    pub const ARROW_BACK: &str = "\u{e5c4}";
    pub const ADD: &str = "\u{e145}";
    pub const ALARM: &str = "\u{e855}";
    pub const RESTART: &str = "\u{f053}";
    pub const SAVE: &str = "\u{e161}";
    pub const VERIFIED: &str = "\u{ef76}";
    pub const SYNC: &str = "\u{e627}";
}

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub surface_hi: Color32,
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_muted: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub primary: Color32,
    pub primary_hi: Color32,
    pub primary_soft: Color32,
    pub on_primary: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_ink: Color32,
    pub hero_start: Color32,
    pub hero_end: Color32,
    pub hero_ink: Color32,
    pub hero_muted: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub success: Color32,
    pub sidebar: Color32,
    pub sidebar_active: Color32,
    pub sidebar_ink: Color32,
    pub sidebar_muted: Color32,
    pub sidebar_accent: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Pal {
    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xF5F2EB),
            surface: rgb(0xFFFFFF),
            surface_alt: rgb(0xF0ECE3),
            surface_hi: rgb(0xE8E3D7),
            ink: rgb(0x16231F),
            ink_soft: rgb(0x4C5A55),
            ink_muted: rgb(0x7D8882),
            border: rgb(0xE7E1D5),
            border_strong: rgb(0xD4CCBD),
            primary: rgb(0x11624A),
            primary_hi: rgb(0x0B4B39),
            primary_soft: rgb(0xE4F1EB),
            on_primary: rgb(0xFFFFFF),
            accent: rgb(0xC29A53),
            accent_soft: rgb(0xF6EBD4),
            accent_ink: rgb(0x7A5A20),
            hero_start: rgb(0x0B3A2D),
            hero_end: rgb(0x12664D),
            hero_ink: rgb(0xFFFFFF),
            hero_muted: rgb(0xB9D5CA),
            danger: rgb(0xB4483E),
            danger_soft: rgb(0xFAEAE7),
            success: rgb(0x2E8B6E),
            sidebar: rgb(0x0A2C23),
            sidebar_active: rgb(0x164538),
            sidebar_ink: rgb(0xF4F0E7),
            sidebar_muted: rgb(0x9BB2A8),
            sidebar_accent: rgb(0xD8B574),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x0A1210),
            surface: rgb(0x111D19),
            surface_alt: rgb(0x172722),
            surface_hi: rgb(0x1E332C),
            ink: rgb(0xF0F4F0),
            ink_soft: rgb(0xB8C6C0),
            ink_muted: rgb(0x81948C),
            border: rgb(0x22362F),
            border_strong: rgb(0x30493F),
            primary: rgb(0x45B893),
            primary_hi: rgb(0x62C9A8),
            primary_soft: rgb(0x13372D),
            on_primary: rgb(0x06130F),
            accent: rgb(0xD8B574),
            accent_soft: rgb(0x372D1A),
            accent_ink: rgb(0xF1D8A5),
            hero_start: rgb(0x0B3429),
            hero_end: rgb(0x15624B),
            hero_ink: rgb(0xF8FCF9),
            hero_muted: rgb(0xB4D4C7),
            danger: rgb(0xE07A70),
            danger_soft: rgb(0x3A201D),
            success: rgb(0x52C39E),
            sidebar: rgb(0x07110E),
            sidebar_active: rgb(0x122A22),
            sidebar_ink: rgb(0xEEF4EF),
            sidebar_muted: rgb(0x8BA198),
            sidebar_accent: rgb(0xD8B574),
        }
    }

    pub fn from_theme(theme: &str) -> Self {
        if theme == "dark" {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn visuals(&self) -> egui::Visuals {
        let mut v = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = self.bg;
        v.window_fill = self.surface;
        v.extreme_bg_color = self.surface_alt;
        v.faint_bg_color = self.surface_alt;
        v.window_stroke = Stroke::new(1.0, self.border);
        v.window_corner_radius = CornerRadius::same(20);
        v.menu_corner_radius = CornerRadius::same(12);
        v.window_shadow = Shadow {
            offset: [0, 10],
            blur: 36,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 120 } else { 42 }),
        };
        v.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(if self.dark { 110 } else { 34 }),
        };
        v.override_text_color = Some(self.ink);
        v.hyperlink_color = self.primary;
        v.selection.bg_fill = with_alpha(self.primary, 64);
        v.selection.stroke = Stroke::new(1.0, self.primary);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.surface;
        w.noninteractive.weak_bg_fill = self.surface;
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.ink);
        w.noninteractive.corner_radius = CornerRadius::same(10);

        w.inactive.bg_fill = self.surface_alt;
        w.inactive.weak_bg_fill = self.surface_alt;
        w.inactive.bg_stroke = Stroke::new(1.0, self.border);
        w.inactive.fg_stroke = Stroke::new(1.0, self.ink);
        w.inactive.corner_radius = CornerRadius::same(10);

        w.hovered.bg_fill = self.surface_hi;
        w.hovered.weak_bg_fill = self.surface_hi;
        w.hovered.bg_stroke = Stroke::new(1.0, self.border_strong);
        w.hovered.fg_stroke = Stroke::new(1.0, self.ink);
        w.hovered.corner_radius = CornerRadius::same(10);

        w.active.bg_fill = self.primary_soft;
        w.active.weak_bg_fill = self.primary_soft;
        w.active.bg_stroke = Stroke::new(1.0, self.primary);
        w.active.fg_stroke = Stroke::new(1.0, self.ink);
        w.active.corner_radius = CornerRadius::same(10);

        w.open.bg_fill = self.surface_alt;
        w.open.weak_bg_fill = self.surface_alt;
        w.open.bg_stroke = Stroke::new(1.0, self.border);
        w.open.fg_stroke = Stroke::new(1.0, self.ink);
        w.open.corner_radius = CornerRadius::same(10);

        v
    }
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn shadow_soft(pal: &Pal) -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if pal.dark { 78 } else { 18 }),
    }
}

pub fn modal_shadow(pal: &Pal) -> Shadow {
    Shadow {
        offset: [0, 18],
        blur: 54,
        spread: 0,
        color: Color32::from_black_alpha(if pal.dark { 150 } else { 60 }),
    }
}

pub fn setup_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    macro_rules! add_font {
        ($name:literal, $file:literal) => {
            fonts.font_data.insert(
                $name.to_owned(),
                Arc::new(FontData::from_static(include_bytes!(concat!(
                    "../assets/",
                    $file
                )))),
            );
        };
    }
    add_font!("noto_regular", "NotoSans-Regular.ttf");
    add_font!("noto_medium", "NotoSans-Medium.ttf");
    add_font!("noto_semibold", "NotoSans-SemiBold.ttf");
    add_font!("noto_bold", "NotoSans-Bold.ttf");
    add_font!("noto_ar_regular", "NotoSansArabic-Regular.ttf");
    add_font!("noto_ar_medium", "NotoSansArabic-Medium.ttf");
    add_font!("noto_ar_semibold", "NotoSansArabic-SemiBold.ttf");
    add_font!("noto_kufi", "NotoKufiArabic-SemiBold.ttf");
    add_font!("material_symbols", "MaterialSymbolsRounded.ttf");

    let mut insert = |name: &str, primary: &[&str], emoji_fallback: bool| {
        let mut list: Vec<String> = primary.iter().map(|s| s.to_string()).collect();
        if emoji_fallback {
            for f in &default_prop {
                if !list.contains(f) {
                    list.push(f.clone());
                }
            }
        }
        fonts.families.insert(FontFamily::Name(name.into()), list);
    };
    insert("Regular", &["noto_regular", "noto_ar_regular"], true);
    insert("Medium", &["noto_medium", "noto_ar_medium"], true);
    insert("SemiBold", &["noto_semibold", "noto_ar_semibold"], true);
    insert("Bold", &["noto_bold", "noto_ar_semibold"], true);
    insert(
        "Kufi",
        &["noto_kufi", "noto_bold", "noto_ar_semibold"],
        true,
    );
    insert("Icons", &["material_symbols"], false);

    let body: Vec<String> = vec![
        "noto_regular".to_string(),
        "noto_ar_regular".to_string(),
        "NotoEmoji-Regular".to_string(),
        "emoji-icon-font".to_string(),
    ];
    fonts.families.insert(FontFamily::Proportional, body);
    fonts.families.insert(
        FontFamily::Monospace,
        vec![
            "noto_regular".to_string(),
            "noto_ar_regular".to_string(),
            "Hack".to_string(),
        ],
    );
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

pub fn font_family(weight: Weight, lang: &str) -> FontFamily {
    let family = match weight {
        Weight::Regular => "Regular",
        Weight::Medium => "Medium",
        Weight::SemiBold => {
            if lang == "ar" {
                "Kufi"
            } else {
                "SemiBold"
            }
        }
        Weight::Bold => {
            if lang == "ar" {
                "Kufi"
            } else {
                "Bold"
            }
        }
    };
    FontFamily::Name(family.into())
}

pub fn font(weight: Weight, size: f32, lang: &str) -> FontId {
    FontId::new(size, font_family(weight, lang))
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Icons".into()))
}

/// Text styled with the app's font families, laid out with proper bidi
/// reordering so Arabic sentences mixing words and digits read correctly.
#[derive(Clone, Debug)]
pub struct StyledText {
    text: String,
    font_id: FontId,
    color: Color32,
}

fn append_section(job: &mut LayoutJob, text: &str, format: &TextFormat) {
    let start = job.text.len();
    job.text.push_str(text);
    job.sections.push(LayoutSection::new(
        ByteIndex(start)..ByteIndex(job.text.len()),
        format.clone(),
    ));
}

fn is_arabic_script(c: char) -> bool {
    matches!(
        c as u32,
        0x0600..=0x06FF
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFF
    )
}

fn mirror_bracket(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        other => other,
    }
}

/// Emit an RTL run in visual (left-to-right) order.
///
/// A run at an odd bidi level is displayed right-to-left as a whole. We split
/// it into Arabic-script chunks and neutral chunks (spaces, Latin punctuation),
/// reverse the chunk order, and reverse/mirror neutral chunks ourselves so
/// epaint's font-fallback splits or HarfBuzz's space handling cannot push
/// punctuation or gaps to the wrong side of the Arabic text.
fn append_rtl_run(job: &mut LayoutJob, slice: &str, format: &TextFormat) {
    let mut chunks: Vec<(bool, String)> = Vec::new();
    for ch in slice.chars() {
        let arabic = is_arabic_script(ch);
        match chunks.last_mut() {
            Some((last_arabic, buf)) if *last_arabic == arabic => buf.push(ch),
            _ => {
                let mut buf = String::new();
                buf.push(ch);
                chunks.push((arabic, buf));
            }
        }
    }
    for (arabic, chunk) in chunks.into_iter().rev() {
        if arabic {
            append_section(job, &chunk, format);
        } else {
            let neutral: String = chunk.chars().rev().map(mirror_bracket).collect();
            append_section(job, &neutral, format);
        }
    }
}

/// Lay out a string with the Unicode bidi algorithm, splitting it into one
/// shaping section per directional run in visual (left-to-right) order.
///
/// egui shapes each `LayoutSection` independently and guesses its direction
/// from the first strong character, which is exactly what an Arabic RTL run
/// (or a digits/Latin LTR run) needs. Without this, mixed Arabic + number
/// strings get reversed digits or reversed word order.
pub fn bidi_job(text: &str, format: TextFormat) -> LayoutJob {
    let mut job = LayoutJob::default();
    if text.is_empty() {
        job.sections
            .push(LayoutSection::new(ByteIndex(0)..ByteIndex(0), format));
        return job;
    }
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            append_section(&mut job, "\n", &format);
        }
        if line.is_empty() {
            continue;
        }
        let bidi = BidiInfo::new(line, None);
        if !bidi.has_rtl() || bidi.paragraphs.is_empty() {
            append_section(&mut job, line, &format);
            continue;
        }
        let para = &bidi.paragraphs[0];
        let (_, runs) = bidi.visual_runs(para, para.range.clone());
        for run in runs {
            if run.is_empty() {
                continue;
            }
            let slice = &line[run.clone()];
            if bidi.levels[run.start].is_rtl() {
                append_rtl_run(&mut job, slice, &format);
            } else {
                append_section(&mut job, slice, &format);
            }
        }
    }
    job
}

impl From<StyledText> for WidgetText {
    fn from(st: StyledText) -> Self {
        let format = TextFormat {
            font_id: st.font_id,
            color: st.color,
            ..Default::default()
        };
        WidgetText::LayoutJob(Arc::new(bidi_job(&st.text, format)))
    }
}

pub fn rich(
    text: impl Into<String>,
    weight: Weight,
    size: f32,
    color: Color32,
    lang: &str,
) -> StyledText {
    StyledText {
        text: text.into(),
        font_id: font(weight, size, lang),
        color,
    }
}

pub fn icon_rich(glyph: &str, size: f32, color: Color32) -> RichText {
    RichText::new(glyph).font(icon_font(size)).color(color)
}

/// Lay out a single-line string with bidi support for manual painting.
pub fn text_galley(painter: &Painter, text: &str, font_id: FontId, color: Color32) -> Arc<Galley> {
    let format = TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    let mut job = bidi_job(text, format);
    job.wrap.max_width = f32::INFINITY;
    painter.layout_job(job)
}

/// Lay out wrapped text with bidi support for manual painting.
pub fn wrapped_galley(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    wrap_width: f32,
) -> Arc<Galley> {
    let format = TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    let mut job = bidi_job(text, format);
    job.wrap.max_width = wrap_width;
    painter.layout_job(job)
}

/// Wrap prose into logical lines that fit `wrap_width`, using the app's bidi
/// layout to measure each candidate line. Feeding the returned string to
/// `rich()` with explicit newlines keeps RTL paragraphs in reading order when
/// egui would otherwise wrap the pre-reordered visual runs backwards.
pub fn wrap_text(
    painter: &Painter,
    text: &str,
    font_id: FontId,
    color: Color32,
    wrap_width: f32,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            let width = text_galley(painter, &candidate, font_id.clone(), color)
                .size()
                .x;
            if !line.is_empty() && width > wrap_width {
                lines.push(std::mem::take(&mut line));
                line.push_str(word);
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n")
}

/// Drop-in replacement for `Painter::text` that respects Arabic bidi order.
pub fn paint_text(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font_id: FontId,
    color: Color32,
) -> Rect {
    let galley = text_galley(painter, text, font_id, color);
    let rect = anchor.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

pub fn apply_style(ctx: &Context, pal: &Pal) {
    ctx.set_visuals(pal.visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.interact_size = egui::vec2(36.0, 36.0);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.window_margin = Margin::same(0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, font(Weight::Regular, 14.0, "en"));
        style
            .text_styles
            .insert(egui::TextStyle::Button, font(Weight::Medium, 14.0, "en"));
        style
            .text_styles
            .insert(egui::TextStyle::Small, font(Weight::Regular, 12.0, "en"));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, font(Weight::SemiBold, 22.0, "en"));
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );
    });
}

// ---------------------------------------------------------------------------
// Frames and surfaces
// ---------------------------------------------------------------------------

pub fn flat_card(pal: &Pal) -> Frame {
    Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(18.0)
        .inner_margin(Margin::same(20))
}

pub fn modal_frame(pal: &Pal) -> Frame {
    Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(24.0)
        .inner_margin(Margin::same(0))
        .shadow(modal_shadow(pal))
}

pub fn modal_backdrop(ctx: &Context, pal: &Pal) {
    let screen = ctx.viewport_rect();
    egui::Area::new(egui::Id::unique("salah_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                Color32::from_black_alpha(if pal.dark { 148 } else { 96 }),
            );
        });
}

pub fn hline(ui: &mut Ui, pal: &Pal) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, pal.border),
    );
}

pub fn section_label(ui: &mut Ui, pal: &Pal, lang: &str, text: &str) {
    ui.label(rich(
        text.to_uppercase(),
        Weight::SemiBold,
        10.5,
        pal.ink_muted,
        lang,
    ));
}

// ---------------------------------------------------------------------------
// Buttons and interactive widgets
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Ghost,
}

pub fn button(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    label: &str,
    icon: Option<&str>,
    kind: BtnKind,
    enabled: bool,
) -> Response {
    let fg_normal = match kind {
        BtnKind::Primary => pal.on_primary,
        BtnKind::Secondary => pal.ink,
        BtnKind::Ghost => pal.ink_soft,
    };
    let fg = if enabled { fg_normal } else { pal.ink_muted };
    let font_id = font(Weight::SemiBold, 13.5, lang);
    let text_w = text_galley(ui.painter(), label, font_id.clone(), fg)
        .size()
        .x;
    let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
    let width = (text_w + icon_w + 34.0).max(84.0);
    let height = 40.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let (bg, border) = match kind {
        BtnKind::Primary => {
            let bg = if !enabled {
                with_alpha(pal.ink_muted, 34)
            } else if pressed {
                mix(pal.primary, Color32::BLACK, 0.12)
            } else if hovered {
                pal.primary_hi
            } else {
                pal.primary
            };
            (bg, None)
        }
        BtnKind::Secondary => {
            let bg = if !enabled {
                with_alpha(pal.surface_alt, 120)
            } else if hovered {
                pal.surface_hi
            } else {
                pal.surface
            };
            (bg, Some(pal.border_strong))
        }
        BtnKind::Ghost => {
            let bg = if hovered {
                pal.surface_alt
            } else {
                Color32::TRANSPARENT
            };
            (bg, None)
        }
    };

    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(rect, 12.0, bg);
    if let Some(stroke_color) = border {
        painter.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, stroke_color),
            StrokeKind::Inside,
        );
    }
    let content_w = text_w + icon_w;
    let mut x = rect.center().x - content_w / 2.0;
    if let Some(ic) = icon {
        painter.text(
            egui::pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            ic,
            icon_font(18.0),
            fg,
        );
        x += icon_w;
    }
    paint_text(
        &painter,
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font_id,
        fg,
    );
    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    }
}

pub fn icon_button(
    ui: &mut Ui,
    pal: &Pal,
    glyph: &str,
    tooltip: &str,
    active: bool,
    enabled: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::click());
    let hovered = enabled && resp.hovered();
    let bg = if !enabled {
        Color32::TRANSPARENT
    } else if active {
        pal.primary_soft
    } else if hovered {
        pal.surface_alt
    } else {
        Color32::TRANSPARENT
    };
    let fg = if !enabled {
        with_alpha(pal.ink_muted, 120)
    } else if active {
        pal.primary
    } else if hovered {
        pal.ink
    } else {
        pal.ink_soft
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(20.0),
        fg,
    );
    let resp = if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        resp
    };
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Clickable icon+label navigation row (used in the sidebar).
pub fn nav_item(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    glyph: &str,
    label: &str,
    active: bool,
) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    if active {
        painter.rect_filled(rect, 12.0, pal.sidebar_active);
        let bar = Rect::from_min_size(
            egui::pos2(rect.left() + 1.0, rect.center().y - 10.0),
            egui::vec2(3.0, 20.0),
        );
        painter.rect_filled(bar, 2.0, pal.sidebar_accent);
    } else if hovered {
        painter.rect_filled(rect, 12.0, with_alpha(pal.sidebar_ink, 14));
    }
    let fg = if active {
        pal.sidebar_ink
    } else if hovered {
        pal.sidebar_ink
    } else {
        pal.sidebar_muted
    };
    let icon_color = if active { pal.sidebar_accent } else { fg };
    painter.text(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Align2::LEFT_CENTER,
        glyph,
        icon_font(20.0),
        icon_color,
    );
    paint_text(
        &painter,
        egui::pos2(rect.left() + 50.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font(Weight::Medium, 14.0, lang),
        fg,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Compact icon-only navigation button used by the collapsed sidebar rail.
pub fn nav_icon(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    glyph: &str,
    tooltip: &str,
    active: bool,
) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    let pill = Rect::from_center_size(rect.center(), egui::vec2(44.0, 42.0));
    if active {
        painter.rect_filled(pill, 12.0, pal.sidebar_active);
        let bar = Rect::from_min_size(
            egui::pos2(pill.left() - 9.0, pill.center().y - 10.0),
            egui::vec2(3.0, 20.0),
        );
        painter.rect_filled(bar, 2.0, pal.sidebar_accent);
    } else if hovered {
        painter.rect_filled(pill, 12.0, with_alpha(pal.sidebar_ink, 16));
    }
    let fg = if active {
        pal.sidebar_accent
    } else if hovered {
        pal.sidebar_ink
    } else {
        pal.sidebar_muted
    };
    painter.text(
        pill.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(21.0),
        fg,
    );
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(rich(tooltip, Weight::Medium, 12.0, pal.ink, lang))
    }
}

/// Small icon button tuned for the dark sidebar background.
pub fn sidebar_icon_button(ui: &mut Ui, pal: &Pal, glyph: &str, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    if hovered {
        painter.rect_filled(rect, 9.0, with_alpha(pal.sidebar_ink, 18));
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(19.0),
        if hovered {
            pal.sidebar_ink
        } else {
            pal.sidebar_muted
        },
    );
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Small non-interactive rounded badge with optional icon. Returns its rect.
pub fn badge(
    ui: &mut Ui,
    lang: &str,
    text: &str,
    icon: Option<&str>,
    bg: Color32,
    fg: Color32,
) -> Rect {
    let font_id = font(Weight::SemiBold, 10.5, lang);
    let text_w = text_galley(ui.painter(), text, font_id.clone(), fg)
        .size()
        .x;
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let width = text_w + icon_w + 20.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, bg);
    let mut x = rect.left() + 10.0;
    if let Some(ic) = icon {
        painter.text(
            egui::pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            ic,
            icon_font(14.0),
            fg,
        );
        x += icon_w;
    }
    paint_text(
        &painter,
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font_id,
        fg,
    );
    rect
}

pub fn toggle_switch(ui: &mut Ui, pal: &Pal, id_source: &str, value: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(42.0, 24.0), Sense::click());
    let t = ui
        .ctx()
        .animate_bool_with_time(ui.scope_id().with(id_source), *value, 0.14);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, mix(pal.border_strong, pal.primary, t));
    let knob_x = rect.left() + 12.0 + t * (rect.width() - 24.0);
    painter.circle_filled(egui::pos2(knob_x, rect.center().y), 9.0, Color32::WHITE);
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn stepper(
    ui: &mut Ui,
    pal: &Pal,
    lang: &str,
    id_source: &str,
    value: &mut i64,
    range: RangeInclusive<i64>,
    suffix: &str,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(150.0, 36.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, pal.surface_alt);
    painter.rect_stroke(rect, 10.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);

    let btn_w = 34.0;
    let minus_rect = Rect::from_min_size(rect.left_top(), egui::vec2(btn_w, rect.height()));
    let plus_rect = Rect::from_min_size(
        egui::pos2(rect.right() - btn_w, rect.top()),
        egui::vec2(btn_w, rect.height()),
    );
    let minus_resp = ui.interact(
        minus_rect,
        ui.scope_id().with((id_source, "minus")),
        Sense::click(),
    );
    let plus_resp = ui.interact(
        plus_rect,
        ui.scope_id().with((id_source, "plus")),
        Sense::click(),
    );
    let mut changed = false;
    if minus_resp.clicked() && *value > *range.start() {
        *value -= 1;
        changed = true;
    }
    if plus_resp.clicked() && *value < *range.end() {
        *value += 1;
        changed = true;
    }
    if minus_resp.hovered() || plus_resp.hovered() {
        let hover_rect = if minus_resp.hovered() {
            minus_rect
        } else {
            plus_rect
        };
        painter.rect_filled(hover_rect.shrink(3.0), 8.0, pal.surface_hi);
    }
    let minus_fg = if *value > *range.start() {
        pal.ink_soft
    } else {
        with_alpha(pal.ink_muted, 90)
    };
    let plus_fg = if *value < *range.end() {
        pal.ink_soft
    } else {
        with_alpha(pal.ink_muted, 90)
    };
    painter.text(
        minus_rect.center(),
        Align2::CENTER_CENTER,
        "-",
        font(Weight::Medium, 19.0, lang),
        minus_fg,
    );
    painter.text(
        plus_rect.center(),
        Align2::CENTER_CENTER,
        "+",
        font(Weight::Medium, 18.0, lang),
        plus_fg,
    );
    let label = if suffix.is_empty() {
        value.to_string()
    } else {
        format!("{value} {suffix}")
    };
    paint_text(
        &painter,
        rect.center(),
        Align2::CENTER_CENTER,
        &label,
        font(Weight::SemiBold, 13.0, lang),
        pal.ink,
    );
    changed
}

/// Styled search input with leading icon. Returns (response, current text).
pub fn search_field(ui: &mut Ui, pal: &Pal, lang: &str, query: &mut String, hint: &str) -> bool {
    let mut changed = false;
    let frame = Frame::NONE
        .fill(pal.surface_alt)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(12.0)
        .inner_margin(Margin::symmetric(12, 7));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(icon_rich(ic::SEARCH, 18.0, pal.ink_muted));
            let resp = ui.add(
                egui::TextEdit::singleline(query)
                    .frame(Frame::NONE)
                    .hint_text(rich(hint, Weight::Regular, 13.0, pal.ink_muted, lang))
                    .desired_width(ui.available_width())
                    .text_color(pal.ink)
                    .font(font(Weight::Regular, 13.5, lang)),
            );
            if resp.changed() {
                changed = true;
            }
        });
    });
    changed
}

/// Horizontal progress bar with rounded ends.
pub fn progress_bar(
    ui: &mut Ui,
    fraction: f32,
    height: f32,
    track: Color32,
    fill: Color32,
) -> Rect {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, height / 2.0, track);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.001 {
        let w = (rect.width() * f).max(height);
        let fill_rect = Rect::from_min_size(rect.min, egui::vec2(w.min(rect.width()), height));
        painter.rect_filled(fill_rect, height / 2.0, fill);
    }
    rect
}

/// Circular progress ring drawn with a soft rounded stroke.
pub fn progress_ring(
    ui: &Ui,
    center: Pos2,
    radius: f32,
    fraction: f32,
    stroke_w: f32,
    track: Color32,
    fill: Color32,
) {
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(stroke_w, track));
    let frac = fraction.clamp(0.0, 1.0);
    if frac <= 0.001 {
        return;
    }
    let start = -std::f32::consts::FRAC_PI_2;
    let steps = ((frac * 96.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = start + frac * TAU * (i as f32 / steps as f32);
        points.push(egui::pos2(
            center.x + radius * a.cos(),
            center.y + radius * a.sin(),
        ));
    }
    painter.add(Shape::line(points.clone(), Stroke::new(stroke_w, fill)));
    if let (Some(first), Some(last)) = (points.first(), points.last()) {
        painter.circle_filled(*first, stroke_w / 2.0, fill);
        painter.circle_filled(*last, stroke_w / 2.0, fill);
    }
}

/// Rounded square icon badge used for prayer icons and section illustrations.
pub fn icon_badge(ui: &mut Ui, size: f32, bg: Color32, fg: Color32, glyph: &str) -> Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, size * 0.30, bg);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(size * 0.54),
        fg,
    );
    rect
}
