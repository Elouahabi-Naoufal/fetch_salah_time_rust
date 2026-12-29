use std::sync::LazyLock;

use serde_json::Value;

use crate::constants::City;

static TRANSLATIONS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("translations.json"))
        .expect("translations.json must be valid JSON")
});

fn lang_value(lang: &str) -> Option<&'static Value> {
    TRANSLATIONS.get(lang).or_else(|| TRANSLATIONS.get("en"))
}

pub fn tr(lang: &str, key: &str) -> String {
    lang_value(lang)
        .and_then(|v| v.get(key))
        .and_then(|v| v.as_str())
        .unwrap_or(key)
        .to_string()
}

pub fn tr_prayer(lang: &str, prayer: &str) -> String {
    lang_value(lang)
        .and_then(|v| v.get("prayers"))
        .and_then(|v| v.get(prayer))
        .and_then(|v| v.as_str())
        .unwrap_or(prayer)
        .to_string()
}

fn tr_array_item(lang: &str, key: &str, index: usize) -> String {
    lang_value(lang)
        .and_then(|v| v.get(key))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.get(index))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

pub fn tr_month(lang: &str, index: usize) -> String {
    tr_array_item(lang, "months", index)
}

pub fn tr_day(lang: &str, index: usize) -> String {
    tr_array_item(lang, "days", index)
}

pub fn tr_day_short(lang: &str, index: usize) -> String {
    tr_array_item(lang, "days_short", index)
}

pub fn tr_city(city: &City, lang: &str) -> String {
    match lang {
        "ar" => city.ar.to_string(),
        "fr" => city.fr.to_string(),
        _ => city.en.to_string(),
    }
}
