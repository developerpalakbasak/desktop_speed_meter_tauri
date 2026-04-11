use sysinfo::Networks;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, Runtime,
};
// ManagerExt removed due to resolution issues in V2
use std::time::{Duration, Instant};
use tokio::time::sleep;

#[derive(Clone, serde::Serialize)]
struct SpeedPayload {
    dv: f64,
    uv: f64,
}

fn is_virtual_interface(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("loopback")
        || lower.contains("virtualbox")
        || lower.contains("hyper-v")
        || lower.contains("vmware")
        || lower.contains("wsl")
        || lower.contains("isatap")
        || lower.contains("teredo")
        || lower.contains("6to4")
        || lower.contains("pseudo")
        || lower == "lo"
}

async fn monitor_speed<R: Runtime>(app: tauri::AppHandle<R>) {
    let mut networks = Networks::new_with_refreshed_list();
    let mut last_rx: u64 = 0;
    let mut last_tx: u64 = 0;
    let mut last_time = Instant::now();
    let mut initialized = false;

    loop {
        networks.refresh_list();
        networks.refresh();

        let mut current_rx: u64 = 0;
        let mut current_tx: u64 = 0;

        for (name, data) in &networks {
            if !is_virtual_interface(name) {
                current_rx += data.total_received();
                current_tx += data.total_transmitted();
            }
        }

        let now = Instant::now();
        let delta = now.duration_since(last_time).as_secs_f64();

        if initialized && delta >= 0.95 {
            let rx_delta = if current_rx >= last_rx { current_rx - last_rx } else { 0 };
            let tx_delta = if current_tx >= last_tx { current_tx - last_tx } else { 0 };

            let dv = (rx_delta as f64 / delta) / 1024.0;
            let uv = (tx_delta as f64 / delta) / 1024.0;

            let _ = app.emit("speed-update", SpeedPayload { dv, uv });
            
            last_rx = current_rx;
            last_tx = current_tx;
            last_time = now;
        } else if !initialized {
            last_rx = current_rx;
            last_tx = current_tx;
            last_time = now;
            initialized = true;
        }

        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_always_on_top(false);
            let _ = window.set_always_on_top(true);
        }

        sleep(Duration::from_millis(1000)).await;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                if window.label() == "main" {
                    // Re-assert always on top by toggling it. 
                    // This is a known workaround for Windows to keep windows above the taskbar.
                    let _ = window.set_always_on_top(false);
                    let _ = window.set_always_on_top(true);
                }
            }
        })
        .setup(|app| {
            let main_window = app.get_webview_window("main").unwrap();
            
            // Initial reinforcement of always on top
            let _ = main_window.set_always_on_top(true);
            
            let handle = app.handle().clone();
            
            // Create Tray
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quit_i])?;
            
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| {
                    if event.id == "quit" {
                        app.exit(0);
                    }
                })
                .build(app)?;

            // Start Monitoring
            tauri::async_runtime::spawn(async move {
                monitor_speed(handle).await;
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
