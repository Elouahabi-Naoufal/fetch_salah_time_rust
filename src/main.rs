mod app;
mod config;
mod constants;
mod database;
mod design;
mod dialogs;
mod notify;
mod translations;
mod tray;
mod types;
mod views;

use std::cell::RefCell;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use eframe::egui;

fn lock_file_path() -> PathBuf {
    config::data_dir().join("app.lock")
}

fn ipc_socket_path() -> PathBuf {
    config::data_dir().join("app.sock")
}

/// Ask an already running instance to show/focus its window. Returns true if
/// an existing instance answered on the IPC socket.
fn signal_existing_instance() -> bool {
    let path = ipc_socket_path();
    let Ok(mut stream) = UnixStream::connect(&path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    if stream.write_all(b"show\n").is_err() {
        return false;
    }
    let mut reply = [0u8; 16];
    let _ = stream.read(&mut reply);
    true
}

fn retry_signal_existing_instance() -> bool {
    for _ in 0..40 {
        if signal_existing_instance() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

fn bind_ipc_listener() -> Option<UnixListener> {
    let path = ipc_socket_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::remove_file(&path);
    UnixListener::bind(&path).ok()
}

fn spawn_ipc_listener(listener: UnixListener, show_tx: Sender<()>) {
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let mut buf = [0u8; 64];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(b"ok\n");
            let _ = show_tx.send(());
        }
    });
}

fn acquire_lock() -> bool {
    let path = lock_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(pid) = text.trim().parse::<u32>() {
            if std::path::Path::new(&format!("/proc/{pid}")).exists() {
                return false;
            }
        }
    }
    let _ = fs::write(&path, std::process::id().to_string());
    true
}

fn release_lock() {
    let _ = fs::remove_file(lock_file_path());
}

/// winit prefers Wayland whenever `WAYLAND_DISPLAY` is set, even if that
/// socket is stale or missing (for example when a Snap is started from an
/// X11/XFCE session). Drop an unusable Wayland display so winit falls back
/// to X11 instead of failing before a window can be created.
fn prepare_display_environment() {
    if std::env::var("WAYLAND_SOCKET")
        .map(|v| !v.is_empty())
        .unwrap_or(false)
    {
        return;
    }
    let Some(display) = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .filter(|v| !v.is_empty())
    else {
        return;
    };
    let display_path = PathBuf::from(&display);
    let socket_path = if display_path.is_absolute() {
        display_path
    } else if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        PathBuf::from(runtime_dir).join(display_path)
    } else {
        display_path
    };
    if UnixStream::connect(&socket_path).is_err() {
        // SAFETY: called at the very start of main, before any threads exist.
        unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    }
}

/// Small always-on-top countdown bar shown while the main window is hidden.
struct MiniShell {
    core: Rc<RefCell<Option<app::SalahApp>>>,
    icon: egui::TextureHandle,
}

impl eframe::App for MiniShell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let close = match self.core.borrow_mut().as_mut() {
            Some(app) => {
                app.hidden_tick(ctx);
                app.wants_window()
            }
            None => true,
        };
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(app) = self.core.borrow_mut().as_mut() {
            app.draw_mini_bar(ui, &ctx, &self.icon);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn main() -> eframe::Result {
    prepare_display_environment();

    // Telegram-style single instance: if another copy is already running
    // (even with its window hidden in the tray), just ask it to show up.
    if signal_existing_instance() {
        return Ok(());
    }
    if !acquire_lock() {
        // Another instance owns the lock but may still be starting up.
        if retry_signal_existing_instance() {
            return Ok(());
        }
        println!("Another instance is already running");
        return Ok(());
    }

    let ipc_listener = bind_ipc_listener();
    let (ipc_tx, ipc_rx) = mpsc::channel::<()>();
    if let Some(listener) = ipc_listener {
        spawn_ipc_listener(listener, ipc_tx);
    }

    struct LockGuard;
    impl Drop for LockGuard {
        fn drop(&mut self) {
            release_lock();
            let _ = fs::remove_file(ipc_socket_path());
        }
    }
    let _lock_guard = LockGuard;

    let core: Rc<RefCell<Option<app::SalahApp>>> = Rc::new(RefCell::new(None));
    let background_ctx = egui::Context::default();
    let mut pending_ipc = Some(ipc_rx);
    let mut first_run = true;

    loop {
        let icon = egui::IconData {
            rgba: include_bytes!("../assets/app-icon-64.rgba").to_vec(),
            width: 64,
            height: 64,
        };
        let app_id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "salah-times".to_string());
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Salah Times")
                .with_inner_size([1120.0, 800.0])
                .with_min_inner_size([540.0, 500.0])
                .with_app_id(app_id)
                .with_icon(icon),
            ..Default::default()
        };

        let core_for_creator = core.clone();
        let ipc_for_creator = if first_run { pending_ipc.take() } else { None };
        first_run = false;

        let result = eframe::run_native(
            "Salah Times",
            options,
            Box::new(move |cc| {
                let mut slot = core_for_creator.borrow_mut();
                if slot.is_none() {
                    let rx = ipc_for_creator.expect("IPC receiver for first window");
                    *slot = Some(app::SalahApp::new(cc, rx));
                } else if let Some(existing) = slot.as_ref() {
                    existing.prepare_window(&cc.egui_ctx);
                }
                drop(slot);
                Ok(Box::new(app::AppShell {
                    core: core_for_creator.clone(),
                }))
            }),
        );

        if let Err(err) = result {
            eprintln!("Window error: {err}");
            if std::env::var_os("SUDO_USER").is_some() {
                eprintln!(
                    "Hint: run Salah Times as your normal desktop user without sudo \
                     (for the snap: `snap run salah-times`)."
                );
            }
            break;
        }

        // Window closed. If Quit was chosen we exit; otherwise keep the tray
        // and background work running until Show or Quit arrives.
        let mut exit_app = false;
        let mut reopen_now = false;
        {
            let mut slot = core.borrow_mut();
            let Some(app) = slot.as_mut() else {
                break;
            };
            if app.is_quitting() {
                exit_app = true;
            } else if app.take_show_request() {
                reopen_now = true;
            }
        }
        if exit_app {
            break;
        }
        if reopen_now {
            continue;
        }

        let mini = {
            let slot = core.borrow();
            slot.as_ref().and_then(|app| {
                app.mini_bar_enabled().then(|| {
                    (
                        app.mini_window_position(),
                        app::SalahApp::mini_window_size(),
                    )
                })
            })
        };
        if let Some((pos, size)) = mini {
            let icon = egui::IconData {
                rgba: include_bytes!("../assets/app-icon-64.rgba").to_vec(),
                width: 64,
                height: 64,
            };
            let app_id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "salah-times".to_string());
            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_title("Salah Times")
                    .with_app_id(app_id)
                    .with_icon(icon)
                    .with_inner_size(size)
                    .with_resizable(false)
                    .with_decorations(false)
                    .with_taskbar(false)
                    .with_always_on_top()
                    .with_position(egui::pos2(pos[0], pos[1])),
                ..Default::default()
            };
            let core_for_creator = core.clone();
            let result = eframe::run_native(
                "Salah Times",
                options,
                Box::new(move |cc| {
                    if let Some(existing) = core_for_creator.borrow().as_ref() {
                        existing.prepare_window(&cc.egui_ctx);
                    }
                    let icon = cc.egui_ctx.load_texture(
                        "mini-icon",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [64, 64],
                            include_bytes!("../assets/app-icon-64.rgba"),
                        ),
                        egui::TextureOptions::LINEAR,
                    );
                    Ok(Box::new(MiniShell {
                        core: core_for_creator.clone(),
                        icon,
                    }))
                }),
            );
            if let Err(err) = result {
                eprintln!("Mini countdown window error: {err}");
            }
            let mut slot = core.borrow_mut();
            let Some(app) = slot.as_mut() else {
                break;
            };
            if app.is_quitting() {
                exit_app = true;
            } else if app.take_show_request() {
                reopen_now = true;
            }
            drop(slot);
            if exit_app {
                break;
            }
            if reopen_now {
                continue;
            }
        }

        let mut reopen = false;
        loop {
            let outcome = {
                let mut slot = core.borrow_mut();
                match slot.as_mut() {
                    Some(app) => {
                        app.hidden_tick(&background_ctx);
                        let quitting = app.is_quitting();
                        let show = !quitting && app.take_show_request();
                        Some((quitting, show))
                    }
                    None => None,
                }
            };
            let Some((quitting, show)) = outcome else {
                exit_app = true;
                break;
            };
            if quitting {
                exit_app = true;
                break;
            }
            if show {
                reopen = true;
                break;
            }
            thread::sleep(Duration::from_millis(80));
        }
        if exit_app {
            break;
        }
        if !reopen {
            break;
        }
    }

    // Drop the persistent app state so the tray service shuts down cleanly.
    drop(core.borrow_mut().take());
    Ok(())
}
