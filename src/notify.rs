use std::process::{Command, Stdio};

use crate::translations::tr_prayer;

fn play_sound() {
    let mut candidates = vec![
        "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga".to_string(),
        "/usr/share/sounds/freedesktop/stereo/message-new-instant.oga".to_string(),
    ];
    if let Ok(snap) = std::env::var("SNAP") {
        candidates.insert(
            0,
            format!("{snap}/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga"),
        );
        candidates.insert(
            1,
            format!("{snap}/usr/share/sounds/freedesktop/stereo/message-new-instant.oga"),
        );
    }
    for path in candidates {
        if std::path::Path::new(&path).exists() {
            let _ = Command::new("paplay")
                .arg(&path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            return;
        }
    }
    print!("\x07");
}

fn send_notify(title: &str, body: &str) {
    let _ = notify_rust::Notification::new()
        .summary(title)
        .body(body)
        .urgency(notify_rust::Urgency::Critical)
        .timeout(notify_rust::Timeout::Never)
        .icon("salah-times")
        .show();
}

pub fn send_prayer_notification(
    lang: &str,
    prayer: &str,
    _time: &str,
    iqama_time: &str,
    iqama_delay: i64,
    repeat_info: &str,
    sound_enabled: bool,
) {
    let name = tr_prayer(lang, prayer);
    if sound_enabled {
        play_sound();
    }
    let title = format!("🕌 {} Prayer Time{}", name, repeat_info);
    let body = format!(
        "It's time for {} prayer\nIqama at {} (in {} minutes)",
        name, iqama_time, iqama_delay
    );
    send_notify(&title, &body);
}

pub fn send_test_notification(sound_enabled: bool, now: &str) {
    if sound_enabled {
        play_sound();
    }
    let body = format!(
        "This is a test notification\nTime: {}\nSound: {}",
        now,
        if sound_enabled { "Enabled" } else { "Disabled" }
    );
    send_notify("🔔 Test Prayer Time", &body);
}
