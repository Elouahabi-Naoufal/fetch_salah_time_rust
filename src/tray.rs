use std::sync::mpsc::Sender;

use ksni::menu::StandardItem;
use ksni::{MenuItem, ToolTip};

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

    fn icon_name(&self) -> String {
        "appointment-soon".to_string()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: "appointment-soon".to_string(),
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
        items.push(self.action_item("↻ Refresh", "view-refresh", TrayCommand::Refresh));
        items.push(self.action_item(
            "⚙ Settings",
            "preferences-system",
            TrayCommand::ShowSettings,
        ));
        items.push(self.action_item("🪟 Show Main Window", "window-new", TrayCommand::Show));
        items.push(MenuItem::Separator);
        items.push(self.action_item("❌ Quit", "application-exit", TrayCommand::Quit));
        items
    }
}
