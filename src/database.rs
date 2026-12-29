use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use chrono::Local;
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use scraper::{ElementRef, Html, Selector};

use crate::config::data_dir;
use crate::constants::{find_city, BASE_URL, CITIES, USER_AGENT};
use crate::types::PrayerTimes;

static DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d{1,2}/\d{1,2})").expect("valid date regex"));
static TIME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{1,2}:\d{2}$").expect("valid time regex"));

pub fn db_path() -> PathBuf {
    data_dir().join("salah.db")
}

#[derive(Debug, Clone)]
pub struct DbInfo {
    pub cities: usize,
    pub first_date: String,
    pub last_date: String,
}

impl Default for DbInfo {
    fn default() -> Self {
        Self {
            cities: 0,
            first_date: "N/A".to_string(),
            last_date: "N/A".to_string(),
        }
    }
}

pub fn get_today_prayer_times(city_key: &str) -> Option<PrayerTimes> {
    let date = Local::now().format("%d/%m").to_string();
    get_prayer_times_for_date(city_key, &date)
}

fn table_name_for_city(city_key: &str) -> Option<String> {
    let city = find_city(city_key)?;
    if city.slug.is_empty() {
        return None;
    }
    Some(city.slug.replace('-', "_"))
}

pub fn get_prayer_times_for_date(city_key: &str, date: &str) -> Option<PrayerTimes> {
    let table = table_name_for_city(city_key)?;
    let path = db_path();
    if !path.exists() {
        return None;
    }
    let conn = Connection::open(&path).ok()?;
    let sql = format!(
        "SELECT date, fajr, dohr, asr, maghreb, isha FROM {} WHERE date = ?1",
        table
    );
    conn.query_row(&sql, params![date], |row| {
        Ok(PrayerTimes {
            date: row.get(0)?,
            fajr: row.get(1)?,
            dohr: row.get(2)?,
            asr: row.get(3)?,
            maghreb: row.get(4)?,
            isha: row.get(5)?,
        })
    })
    .optional()
    .ok()
    .flatten()
}

pub fn get_all_prayer_times(city_key: &str) -> HashMap<String, PrayerTimes> {
    let Some(table) = table_name_for_city(city_key) else {
        return HashMap::new();
    };
    let path = db_path();
    if !path.exists() {
        return HashMap::new();
    }
    let Ok(conn) = Connection::open(&path) else {
        return HashMap::new();
    };
    let sql = format!(
        "SELECT date, fajr, dohr, asr, maghreb, isha FROM {}",
        table
    );
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return HashMap::new();
    };
    let rows = stmt.query_map([], |row| {
        let pt = PrayerTimes {
            date: row.get(0)?,
            fajr: row.get(1)?,
            dohr: row.get(2)?,
            asr: row.get(3)?,
            maghreb: row.get(4)?,
            isha: row.get(5)?,
        };
        Ok((pt.date.clone(), pt))
    });
    let mut map = HashMap::new();
    if let Ok(rows) = rows {
        for row in rows.flatten() {
            map.insert(row.0, row.1);
        }
    }
    map
}

pub fn get_db_info() -> DbInfo {
    let mut info = DbInfo::default();
    let path = db_path();
    if !path.exists() {
        return info;
    }
    let Ok(conn) = Connection::open(&path) else {
        return info;
    };
    let Ok(mut stmt) = conn.prepare("SELECT name FROM sqlite_master WHERE type='table'") else {
        return info;
    };
    let table_names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .ok()
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default();
    info.cities = table_names.len();
    if let Some(first_table) = table_names.first() {
        let first_sql = format!(
            "SELECT date FROM \"{}\" ORDER BY rowid ASC LIMIT 1",
            first_table
        );
        let last_sql = format!(
            "SELECT date FROM \"{}\" ORDER BY rowid DESC LIMIT 1",
            first_table
        );
        if let Ok(first) = conn.query_row(&first_sql, [], |row| row.get::<_, String>(0)) {
            info.first_date = first;
        }
        if let Ok(last) = conn.query_row(&last_sql, [], |row| row.get::<_, String>(0)) {
            info.last_date = last;
        }
    }
    info
}

pub fn check_internet() -> bool {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(5))
        .build();
    match client {
        Ok(client) => client
            .get("https://www.yabiladi.com")
            .send()
            .map(|r| r.status().is_success())
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn pick_month_table<'a>(doc: &'a Html) -> Option<ElementRef<'a>> {
    let row_sel = Selector::parse("tr").ok()?;
    let cell_sel = Selector::parse("th, td").ok()?;

    let table_stats = |t: &ElementRef<'a>| -> (usize, bool) {
        let rows: Vec<_> = t.select(&row_sel).collect();
        if rows.len() <= 1 {
            return (rows.len(), false);
        }
        let first_cells = rows[0].select(&cell_sel).count();
        (rows.len(), first_cells >= 6)
    };

    let mut best: Option<ElementRef<'a>> = None;
    let mut best_rows = 0usize;

    if let Ok(sel) = Selector::parse("table.prayer-table") {
        for t in doc.select(&sel) {
            let (rows, ok) = table_stats(&t);
            if ok && rows > best_rows {
                best_rows = rows;
                best = Some(t);
            }
        }
    }
    if best.is_some() {
        return best;
    }

    if let Ok(sel) = Selector::parse("table.prayer") {
        if let Some(t) = doc.select(&sel).next() {
            let (rows, _) = table_stats(&t);
            if rows > 1 {
                return Some(t);
            }
        }
    }

    if let Ok(sel) = Selector::parse("table") {
        for t in doc.select(&sel) {
            let (rows, ok) = table_stats(&t);
            if ok && rows > best_rows {
                best_rows = rows;
                best = Some(t);
            }
        }
    }

    best
}

fn parse_prayer_rows(
    doc: &Html,
) -> Option<Vec<(String, String, String, String, String, String)>> {
    let table = pick_month_table(doc)?;
    let row_sel = Selector::parse("tr").ok()?;
    let cell_sel = Selector::parse("td").ok()?;
    let mut rows = Vec::new();

    for (i, tr) in table.select(&row_sel).enumerate() {
        if i == 0 {
            continue;
        }
        let cells: Vec<String> = tr
            .select(&cell_sel)
            .map(|td| td.text().collect::<String>().trim().to_string())
            .collect();
        if cells.len() >= 6 {
            let raw_date = cells[0].trim();
            let date = DATE_RE
                .captures(raw_date)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| raw_date.to_string());
            let times = &cells[1..6];
            if times.iter().all(|t| TIME_RE.is_match(t)) {
                rows.push((
                    date,
                    times[0].clone(),
                    times[1].clone(),
                    times[2].clone(),
                    times[3].clone(),
                    times[4].clone(),
                ));
            }
        }
    }

    if rows.is_empty() {
        None
    } else {
        Some(rows)
    }
}

pub fn update_all_cities<F>(mut progress: F) -> Result<(), String>
where
    F: FnMut(usize, usize, &str),
{
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create data dir: {e}"))?;
    let path = db_path();
    let conn = Connection::open(&path).map_err(|e| format!("Could not open DB: {e}"))?;
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Could not build HTTP client: {e}"))?;

    let total = CITIES.len();
    let mut ok_count = 0usize;
    let mut last_error = String::new();

    for (idx, city) in CITIES.iter().enumerate() {
        if city.slug.is_empty() {
            continue;
        }
        progress(idx + 1, total, city.en);
        let table = city.slug.replace('-', "_");
        let create_sql = format!(
            "CREATE TABLE IF NOT EXISTS {} (
                date TEXT PRIMARY KEY, fajr TEXT, dohr TEXT,
                asr TEXT, maghreb TEXT, isha TEXT
            )",
            table
        );
        if let Err(e) = conn.execute(&create_sql, []) {
            last_error = format!("DB error for {}: {e}", city.en);
            continue;
        }

        let url = BASE_URL
            .replacen("{}", &city.id.to_string(), 1)
            .replacen("{}", city.slug, 1);
        let resp = match client.get(&url).send().and_then(|r| r.error_for_status()) {
            Ok(r) => r,
            Err(e) => {
                last_error = format!("HTTP error for {}: {e}", city.en);
                continue;
            }
        };
        let html = match resp.text() {
            Ok(t) => t,
            Err(e) => {
                last_error = format!("Read error for {}: {e}", city.en);
                continue;
            }
        };
        let doc = Html::parse_document(&html);
        let rows = match parse_prayer_rows(&doc) {
            Some(r) => r,
            None => {
                last_error = format!("Table not found for {}", city.en);
                continue;
            }
        };

        let tx = match conn.unchecked_transaction() {
            Ok(tx) => tx,
            Err(e) => {
                last_error = format!("Transaction error for {}: {e}", city.en);
                continue;
            }
        };
        if let Err(e) = tx.execute(&format!("DELETE FROM {}", table), []) {
            last_error = format!("Delete error for {}: {e}", city.en);
            continue;
        }
        {
            let insert_sql = format!(
                "INSERT INTO {} (date, fajr, dohr, asr, maghreb, isha) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                table
            );
            let mut stmt = match tx.prepare(&insert_sql) {
                Ok(s) => s,
                Err(e) => {
                    last_error = format!("Prepare error for {}: {e}", city.en);
                    continue;
                }
            };
            for row in &rows {
                if let Err(e) = stmt.execute(params![row.0, row.1, row.2, row.3, row.4, row.5])
                {
                    last_error = format!("Insert error for {}: {e}", city.en);
                    break;
                }
            }
        }
        if let Err(e) = tx.commit() {
            last_error = format!("Commit error for {}: {e}", city.en);
            continue;
        }
        ok_count += 1;
    }

    if ok_count == 0 && !last_error.is_empty() {
        Err(last_error)
    } else {
        Ok(())
    }
}
