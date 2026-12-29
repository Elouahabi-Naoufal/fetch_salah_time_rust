# Salah Times (Rust)

A native Rust port of the PyQt5 **fetch_salah_time** desktop application for Morocco prayer times, built with `eframe`/`egui`.

## Features

- **Prayer times scrape & cache** — scrapes yabiladi.com prayer tables for all 419 cities and stores monthly schedules in SQLite at `~/.salah_times/salah.db`.
- **Offline-first** — today's prayer times load instantly from the local cache; a full database refresh is offered when 30 days have passed.
- **Live dashboard** — current time, Gregorian date, Hijri date (Aladhan API with approximate fallback), current prayer highlight, next-prayer countdown, and Iqama countdown.
- **City picker** — country-first two-step picker with accent-tolerant search in English, Arabic, and French; 38 countries, 419 cities.
- **Multilingual UI** — English, العربية, Français, including Noto Sans Arabic font bundled for Arabic rendering.
- **Views** — Monthly Calendar, Weekly Schedule, and Multi-City Timezone comparison.
- **Settings** — language, default city, Iqama delays per prayer (0–60 min), per-prayer notification toggles and repeat counts, sound, snooze, and notification interval.
- **Notifications** — desktop notifications via `notify-send` with `paplay` alarm sound, including repeated reminders.
- **System tray** — StatusNotifierItem tray icon (`ksni`) showing current city, prayer schedule, next prayer, countdown, and Iqama; click/Show restores the window, refresh reloads prayer times, and closing the window hides it to the tray.
- **Single-instance lock** — `~/.salah_times/app.lock` prevents multiple running copies.

## Build & Run

Requirements: Rust toolchain (edition 2024, `rustc` 1.89+), Linux desktop with OpenGL and a system tray/StatusNotifierItem host. SQLite is bundled via `rusqlite`, and TLS via `rustls`; no system SQLite/OpenSSL dev packages are required.

```bash
cargo build --release
./target/release/fetch_salah_time
```

For development:

```bash
cargo run
```

## Configuration & Data

All runtime data lives alongside the original Python app's files:

| Path | Purpose |
| --- | --- |
| `~/.salah_times/salah.db` | SQLite cache of prayer times per city |
| `~/.salah_times/config/app_config.json` | Selected city and language |
| `~/.salah_times/config/iqama_times.json` | Iqama delays in minutes |
| `~/.salah_times/config/notifications.json` | Notification preferences |
| `~/.salah_times/config/day_counter.json` | Days since last database refresh |
| `~/.salah_times/app.lock` | Single-instance PID lock |

## Project Layout

- `src/main.rs` — application entry point and single-instance lock
- `src/app.rs` — eframe app state, background workers, dashboard UI, tray updates
- `src/database.rs` — SQLite queries, yabiladi scraper, bulk city update
- `src/config.rs` — JSON config, Iqama, day counter, notification settings
- `src/constants.rs` — generated city, slug, and country data from the original app
- `src/translations.rs` + `src/translations.json` — multilingual strings
- `src/dialogs.rs` — settings and welcome/city-picker windows
- `src/views.rs` — monthly, weekly, and timezone windows
- `src/notify.rs` — desktop notification and sound helpers
- `src/tray.rs` — StatusNotifierItem tray implementation
- `src/types.rs` — prayer time model and time parsing helpers

## Notes

- City/country metadata and translations were generated from the original Python version's `app/constants.py`, preserving all 419 city entries and their yabiladi slugs/IDs.
- The original Python project remains untouched at `../fetch_salah_time`.
