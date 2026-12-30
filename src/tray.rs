use std::sync::mpsc::Sender;

use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, TextDirection, ToolTip};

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

pub struct SalahTray {
    cmd_tx: Sender<TrayCommand>,
    snapshot: TraySnapshot,
}

impl SalahTray {
    pub fn new(cmd_tx: Sender<TrayCommand>) -> Self {
        Self {
            cmd_tx,
            snapshot: TraySnapshot::default(),
        }
    }

    pub fn apply(&mut self, snapshot: TraySnapshot) {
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

    fn icon_name(&self) -> String {
        "salah-times".to_string()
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
            icon_name: "salah-times".to_string(),
            title: self.title(),
            description: self.snapshot.tooltip.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        let _ = self.cmd_tx.send(TrayCommand::Show);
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
