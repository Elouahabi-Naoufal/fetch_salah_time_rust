# Salah Times (Rust)

A native Rust port of the PyQt5 **fetch_salah_time** desktop application for prayer times, built with `eframe`/`egui` and tuned as a polished everyday companion.

## Highlights

- **Modern, calm design** — warm ivory, emerald and gold light theme plus a matching dark theme, bundled Noto Sans / Noto Arabic / Noto Kufi Arabic fonts and a subset of Material Symbols icons.
- **Responsive window** — shrinks down to a compact 540×500 layout; prayer cards reflow into a grid, cards stack, tables scroll, modals adapt to the viewport, and the sidebar auto-collapses into an icon rail on narrow windows. The sidebar can also be collapsed manually from its toggle and remembers the choice.
- **Correct Arabic typography** — proper Unicode bidi layout for mixed Arabic text and digits, plus RTL-aware manual text painting everywhere in the UI.
- **Live dashboard** — greeting and Gregorian/Hijri date header, next-prayer hero card with progress ring/countdown/Iqama reminder, five prayer cards, Iqama times and offline data status cards.
- **Prayer times scrape & cache** — scrapes yabiladi.com prayer tables and stores monthly schedules in SQLite at `~/.salah_times/salah.db`.
- **Offline-first** — today's prayer times load instantly from the local cache; a full database refresh is offered when 30 days have passed.
- **City picker** — country-first two-step picker with accent-tolerant search in English, Arabic, and French; covers Morocco, Europe, and many cities worldwide.
- **Multilingual UI** — English, العربية, Français, with first-run language selection in the welcome modal.
- **Views** — Today, Monthly Calendar, Weekly Schedule, and Multi-City Timezone comparison.
- **Settings** — language, default city, Iqama delays per prayer (0–60 min), per-prayer notification toggles and repeat counts, sound, snooze, and notification interval.
- **Notifications** — desktop notifications via `notify-send` with `paplay` alarm sound, including repeated reminders.
- **Telegram-style background tray with safe fallback** — when a StatusNotifierItem host is actually available, closing the window destroys only the native window (on X11, Wayland, GNOME, KDE, Cinnamon, XFCE, MATE and similar desktops) while the app, tray icon, countdown, notifications and background updates keep running. Launching the desktop entry again — or choosing **Show Main Window** in the tray — signals the running instance over a local socket and recreates the window from the persistent state; **Quit** in the tray fully exits the app, removes the tray icon, and releases the single-instance lock. Without a usable tray host, closing the window exits normally instead of hiding the app, and Settings shows the detected tray state; if the tray disappears while the window is hidden, the window is restored with a warning.
- **Smart system tray** — StatusNotifierItem tray (`ksni`) with embedded ARGB pixmap icons (no dependency on a host icon theme, so the icon works on XFCE/Kali, Cinnamon, KDE, GNOME AppIndicator and similar panels), live watcher/host detection, automatic recovery when a tray host starts or returns, a live panel label where the desktop supports it (via `XAyatanaLabel`, e.g. the GNOME AppIndicator extension), and fully localized menu/tooltips. The label shows the next prayer and time left (e.g. `Fajr · 02:15:00`); while the Adhan has been called but the Iqama has not arrived yet, it shows the current prayer's Iqama time and countdown instead (`Maghrib · Iqama 17:33 · 00:05:12`); once Iqama has passed it returns to the next prayer.
- **Mini countdown bar** — Since XFCE's Status Tray plugin and Cinnamon's SNI bridge show only the icon (XFCE label support is upstream WONTFIX; Cinnamon's `xapp-sn-watcher` drops `XAyatanaLabel`; GNOME's Status Tray extension ignores it too), Salah Times does not rely on the tray extension for text. When the main window closes to the tray, a small, draggable, always-on-top bar shows the same localized next-prayer/Iqama label and countdown (e.g. `Fajr · 02:15:00`). Click it to reopen the app, right-click for settings, or middle-click to refresh. This can be disabled in Settings → General.
- **Single-instance lock + IPC** — `~/.salah_times/app.lock` and `~/.salah_times/app.sock` prevent multiple running copies and let a new launch reopen the existing background instance.

## Screenshots

| Today (English, light) | Today (English, dark) |
| --- | --- |
| ![Today English light](screenshots/today-en.png) | ![Today English dark](screenshots/today-en-dark.png) |

| Today (Arabic, light) | Today (Arabic, dark) |
| --- | --- |
| ![Today Arabic light](screenshots/today-ar.png) | ![Today Arabic dark](screenshots/today-ar-dark.png) |

| Monthly calendar (English) | Monthly calendar (Arabic) |
| --- | --- |
| ![Monthly English](screenshots/monthly-en.png) | ![Monthly Arabic](screenshots/monthly-ar.png) |

| Weekly schedule (English) | Weekly schedule (Arabic) |
| --- | --- |
| ![Weekly English](screenshots/weekly-en.png) | ![Weekly Arabic](screenshots/weekly-ar.png) |

| Multi-city times (English) | Multi-city times (Arabic) |
| --- | --- |
| ![World English](screenshots/world-en.png) | ![World Arabic](screenshots/world-ar.png) |

| Settings (English) | Settings (Arabic) |
| --- | --- |
| ![Settings English](screenshots/settings-en.png) | ![Settings Arabic](screenshots/settings-ar.png) |

![Collapsed sidebar](screenshots/sidebar-collapsed.png)

## Build & Run

Requirements: Rust toolchain (edition 2024, `rustc` 1.89+), and a Linux desktop with OpenGL. A StatusNotifierItem tray host (KDE/Cinnamon panel, GNOME AppIndicator extension, or XFCE/MATE Status Tray plugin) enables background tray mode; without one Salah Times runs normally and exits cleanly when its window is closed. SQLite is bundled via `rusqlite`, and TLS via `rustls`; no system SQLite/OpenSSL dev packages are required.

```bash
cargo build --release
./target/release/fetch_salah_time
```

For development:

```bash
cargo run
```

### AppImage

The repository includes `assets/salah-times.png` (the emerald arch icon) and a reproducible `build_appimage.sh` script:

```bash
./build_appimage.sh
# produces dist/SalahTimes-x86_64.AppImage
```

The script builds the release binary, creates the AppDir with the same icon/desktop metadata, and packages a portable AppImage using `appimagetool` (or `appimagetool-x86_64.AppImage` if present).

### Flatpak & Snap

```bash
# Flatpak (local test build; requires flatpak-builder + org.freedesktop.Sdk.Extension.rust-stable//26.08)
flatpak-builder --user --install --force-clean flatpak/build flatpak/io.github.Elouahabi_Naoufal.fetch_salah_time_rust.yml

# Snap (Ubuntu 24.04 or snapcraft managed environment)
snapcraft pack --destructive-mode
```

## Configuration & Data

All runtime data lives alongside the original Python app's files:

| Path | Purpose |
| --- | --- |
| `~/.salah_times/salah.db` | SQLite cache of prayer times per city |
| `~/.salah_times/config/app_config.json` | Selected city, language, theme, and sidebar state |
| `~/.salah_times/config/iqama_times.json` | Iqama delays in minutes |
| `~/.salah_times/config/notifications.json` | Notification preferences |
| `~/.salah_times/config/day_counter.json` | Days since last database refresh |
| `~/.salah_times/app.lock` | Single-instance PID lock |

## Project Layout

- `src/main.rs` — application entry point, window sizing, and single-instance lock
- `src/app.rs` — eframe app state, background workers, responsive dashboard, pages, tray updates
- `src/design.rs` — palettes, bundled fonts, icons, bidi text layout, styled widgets
- `src/database.rs` — SQLite queries, yabiladi scraper, bulk city update
- `src/config.rs` — JSON config, Iqama, day counter, notification settings
- `src/constants.rs` — generated city, slug, and country data from the original app
- `src/translations.rs` + `src/translations.json` — multilingual strings
- `src/dialogs.rs` — responsive settings, welcome, city-picker, confirm and info modals
- `src/views.rs` — responsive monthly, weekly, and timezone comparison pages
- `src/notify.rs` — desktop notification and sound helpers
- `src/tray.rs` — StatusNotifierItem tray implementation
- `src/types.rs` — prayer time model and time parsing helpers
- `assets/` — bundled Noto Sans/Noto Arabic/Noto Kufi Arabic fonts, Material Symbols subset, and AppImage icon
- `build_appimage.sh` — release + AppImage packaging script
- `flatpak/` — Flathub manifest, AppStream metadata, desktop entry and generated `cargo-sources.json`
- `snapcraft.yaml` + `snap/gui/` — Snap package definition, desktop entry and icon
- `LICENSE`, `LICENSES/` — MIT app license plus bundled Noto (OFL) and Material Symbols (Apache-2.0) licenses

## Notes

- City/country metadata and translations were generated from the original Python version's `app/constants.py`, preserving all city entries and their yabiladi slugs/IDs.
- The original Python project remains untouched at `../fetch_salah_time`.
