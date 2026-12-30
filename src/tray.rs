use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use ksni::blocking::{Handle as TrayHandle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Error as TrayError, Icon, MenuItem, TextDirection, ToolTip};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayUnavailableReason {
    NoWatcher,
    NoHost,
    Other(String),
}

impl TrayUnavailableReason {
    fn from_error(error: TrayError) -> Self {
        match error {
            TrayError::NoWatcher => Self::NoWatcher,
            TrayError::NoHost => Self::NoHost,
            other => Self::Other(other.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayStatus {
    Available,
    Unavailable(TrayUnavailableReason),
}

impl TrayStatus {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }
}

#[derive(Clone)]
struct TrayStatusHandle {
    inner: Arc<Mutex<Option<TrayStatus>>>,
}

impl TrayStatusHandle {
    fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }

    fn current(&self) -> Option<TrayStatus> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn status(&self) -> TrayStatus {
        self.current()
            .expect("tray status must be resolved before TrayService is used")
    }

    fn set(&self, status: TrayStatus) {
        *self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(status);
    }

    fn set_if_unknown(&self, status: TrayStatus) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_none() {
            *guard = Some(status);
        }
    }

    fn set_unavailable(&self, error: TrayError) {
        self.set(TrayStatus::Unavailable(TrayUnavailableReason::from_error(
            error,
        )));
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TrayCommand {
    Show,
    ShowSettings,
    Refresh,
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct TraySnapshot {
    pub city_name: String,
    pub date_line: String,
    pub headline: String,
    /// Short text shown next to the tray icon on hosts that support
    /// `XAyatanaLabel` (e.g. the GNOME AppIndicator extension).
    pub label: String,
    pub label_guide: String,
    pub rtl: bool,
    pub action_refresh: String,
    pub action_settings: String,
    pub action_show: String,
    pub action_quit: String,
    pub prayer_lines: Vec<String>,
    pub next_line: String,
    pub countdown: String,
    pub iqama_line: String,
    pub tooltip: String,
}

struct SalahTray {
    cmd_tx: Sender<TrayCommand>,
    snapshot: TraySnapshot,
    status: TrayStatusHandle,
}

impl SalahTray {
    fn new(cmd_tx: Sender<TrayCommand>, status: TrayStatusHandle) -> Self {
        Self {
            cmd_tx,
            snapshot: TraySnapshot::default(),
            status,
        }
    }

    fn apply(&mut self, snapshot: TraySnapshot) {
        self.snapshot = snapshot;
    }

    fn disabled_item(&self, label: &str) -> MenuItem<Self> {
        let label = if label.is_empty() {
            " ".to_string()
        } else {
            label.to_string()
        };
        StandardItem {
            label,
            enabled: false,
            ..Default::default()
        }
        .into()
    }

    fn action_item(&self, label: &str, icon_name: &str, command: TrayCommand) -> MenuItem<Self> {
        let tx = self.cmd_tx.clone();
        StandardItem {
            label: label.to_string(),
            icon_name: icon_name.to_string(),
            activate: Box::new(move |_tray: &mut Self, _token| {
                let _ = tx.send(command);
            }),
            ..Default::default()
        }
        .into()
    }

    fn action_label(&self, value: &str, fallback: &str) -> String {
        if value.is_empty() {
            fallback.to_string()
        } else {
            value.to_string()
        }
    }
}

impl ksni::Tray for SalahTray {
    fn id(&self) -> String {
        "salah-times".to_string()
    }

    fn title(&self) -> String {
        if !self.snapshot.headline.is_empty() {
            return format!("🕌 {}", self.snapshot.headline);
        }
        let city = if self.snapshot.city_name.is_empty() {
            "Loading...".to_string()
        } else {
            self.snapshot.city_name.clone()
        };
        format!("🕌 Salah Times - {city}")
    }

    fn text_direction(&self) -> TextDirection {
        if self.snapshot.rtl {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        }
    }

    /// Leave the theme icon name empty so every tray host uses the embedded
    /// pixmaps. Some hosts prefer `IconName` whenever it is set and show no
    /// icon at all when the name is not installed in their icon theme.
    fn icon_name(&self) -> String {
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![
            Icon {
                width: 16,
                height: 16,
                data: include_bytes!("../assets/tray-icon-16.argb").to_vec(),
            },
            Icon {
                width: 22,
                height: 22,
                data: include_bytes!("../assets/tray-icon-22.argb").to_vec(),
            },
            Icon {
                width: 24,
                height: 24,
                data: include_bytes!("../assets/tray-icon-24.argb").to_vec(),
            },
            Icon {
                width: 32,
                height: 32,
                data: include_bytes!("../assets/tray-icon-32.argb").to_vec(),
            },
            Icon {
                width: 48,
                height: 48,
                data: include_bytes!("../assets/tray-icon-48.argb").to_vec(),
            },
            Icon {
                width: 64,
                height: 64,
                data: include_bytes!("../assets/tray-icon-64.argb").to_vec(),
            },
        ]
    }

    fn x_ayatana_label(&self) -> String {
        self.snapshot.label.clone()
    }

    fn x_ayatana_label_guide(&self) -> String {
        self.snapshot.label_guide.clone()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.title(),
            description: self.snapshot.tooltip.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        let _ = self.cmd_tx.send(TrayCommand::Show);
    }

    fn tray_unavailable(&self, reason: TrayError) -> bool {
        self.status.set_unavailable(reason);
        // Keep the service alive so the tray appears if the desktop host starts later.
        true
    }

    fn tray_available(&self) {
        self.status.set(TrayStatus::Available);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = Vec::new();
        items.push(self.disabled_item(&self.title()));
        if !self.snapshot.city_name.is_empty() {
            items.push(self.disabled_item(&format!("📍 {}", self.snapshot.city_name)));
        }
        if !self.snapshot.date_line.is_empty() {
            items.push(self.disabled_item(&format!("📅 {}", self.snapshot.date_line)));
        }
        items.push(MenuItem::Separator);
        for line in &self.snapshot.prayer_lines {
            let tx = self.cmd_tx.clone();
            items.push(
                StandardItem {
                    label: line.clone(),
                    activate: Box::new(move |_tray: &mut Self, _token| {
                        let _ = tx.send(TrayCommand::Show);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);
        if !self.snapshot.next_line.is_empty() {
            items.push(self.disabled_item(&self.snapshot.next_line));
        }
        if !self.snapshot.countdown.is_empty() {
            items.push(self.disabled_item(&format!("⏰ {} ⏰", self.snapshot.countdown)));
        }
        if !self.snapshot.iqama_line.is_empty() {
            items.push(self.disabled_item(&self.snapshot.iqama_line));
        }
        items.push(MenuItem::Separator);
        let refresh = self.action_label(&self.snapshot.action_refresh, "↻ Refresh");
        let settings = self.action_label(&self.snapshot.action_settings, "⚙ Settings");
        let show = self.action_label(&self.snapshot.action_show, "Show Main Window");
        let quit = self.action_label(&self.snapshot.action_quit, "Quit");
        items.push(self.action_item(&refresh, "view-refresh", TrayCommand::Refresh));
        items.push(self.action_item(&settings, "preferences-system", TrayCommand::ShowSettings));
        items.push(self.action_item(&show, "window-new", TrayCommand::Show));
        items.push(MenuItem::Separator);
        items.push(self.action_item(&quit, "application-exit", TrayCommand::Quit));
        items
    }
}

pub struct TrayService {
    handle: Option<TrayHandle<SalahTray>>,
    status: TrayStatusHandle,
}

impl TrayService {
    pub fn spawn(cmd_tx: Sender<TrayCommand>) -> Self {
        let status = TrayStatusHandle::new();
        let tray = SalahTray::new(cmd_tx, status.clone());
        // `assume_sni_available` lets the service wait for a tray host that
        // starts after the app (or restarts later); availability is still
        // tracked explicitly through the ksni callbacks above.
        let result = if std::env::var_os("FLATPAK_ID").is_some() {
            tray.assume_sni_available(true)
                .disable_dbus_name(true)
                .spawn()
        } else {
            tray.assume_sni_available(true).spawn()
        };
        match result {
            Ok(handle) => {
                // ksni only invokes `tray_available` after a later recovery,
                // not for the initial registration. If no callback has already
                // reported a problem, the initial registration succeeded.
                status.set_if_unknown(TrayStatus::Available);
                Self {
                    handle: Some(handle),
                    status,
                }
            }
            Err(error) => {
                status.set_unavailable(error);
                Self {
                    handle: None,
                    status,
                }
            }
        }
    }

    pub fn status(&self) -> TrayStatus {
        self.status.status()
    }

    pub fn is_available(&self) -> bool {
        self.status().is_available()
    }

    pub fn update(&self, snapshot: TraySnapshot) {
        if let Some(handle) = self.handle.as_ref() {
            let _ = handle.update(|tray| tray.apply(snapshot));
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.shutdown().wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray as _;
    use std::sync::mpsc::channel;

    #[test]
    fn tray_status_tracks_watcher_and_host_changes() {
        let (tx, _rx) = channel();
        let status = TrayStatusHandle::new();
        let tray = SalahTray::new(tx, status.clone());

        assert_eq!(status.current(), None);
        status.set_if_unknown(TrayStatus::Available);
        assert_eq!(status.current(), Some(TrayStatus::Available));

        assert!(tray.tray_unavailable(TrayError::NoWatcher));
        assert_eq!(
            status.current(),
            Some(TrayStatus::Unavailable(TrayUnavailableReason::NoWatcher))
        );

        tray.tray_available();
        assert_eq!(status.current(), Some(TrayStatus::Available));

        assert!(tray.tray_unavailable(TrayError::NoHost));
        assert_eq!(
            status.current(),
            Some(TrayStatus::Unavailable(TrayUnavailableReason::NoHost))
        );

        tray.tray_available();
        assert_eq!(status.current(), Some(TrayStatus::Available));
    }

    #[test]
    fn startup_resolution_does_not_override_an_unavailable_callback() {
        let status = TrayStatusHandle::new();
        status.set_unavailable(TrayError::NoWatcher);
        status.set_if_unknown(TrayStatus::Available);
        assert_eq!(
            status.current(),
            Some(TrayStatus::Unavailable(TrayUnavailableReason::NoWatcher))
        );
    }

    #[test]
    fn tray_uses_embedded_pixmaps_without_a_theme_icon_name() {
        let (tx, _rx) = channel();
        let tray = SalahTray::new(tx, TrayStatusHandle::new());
        assert_eq!(tray.icon_name(), "");
        assert_eq!(tray.tool_tip().icon_name, "");
        let pixmaps = tray.icon_pixmap();
        assert!(pixmaps.iter().any(|icon| {
            icon.width == 64 && icon.height == 64 && icon.data.len() == 64 * 64 * 4
        }));
    }
}
