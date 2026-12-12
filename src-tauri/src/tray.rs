use crate::desktop::Desktop;
use ruztune_core::{PlatformBridge, PlayerCommand, RunningServer};
use std::sync::Arc;
use tauri::{menu::MenuBuilder, tray::TrayIconBuilder, App, Manager};

pub fn install(app: &App, desktop: Arc<Desktop>) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("window", "Show/Hide Window")
        .text("hud", "Toggle HUD")
        .separator()
        .text("play", "Play/Pause")
        .text("next", "Next")
        .text("prev", "Previous")
        .separator()
        .text("quit", "Quit")
        .build()?;
    let mut tray = TrayIconBuilder::new().tooltip("RuzTune").menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(move |app, event| {
        let command = match event.id().as_ref() {
            "window" => {
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false)
                        && !window.is_minimized().unwrap_or(false)
                    {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
                return;
            }
            "hud" => {
                desktop.toggle_hud();
                return;
            }
            "quit" => return app.exit(0),
            "play" => PlayerCommand::Play,
            "next" => PlayerCommand::Next,
            "prev" => PlayerCommand::Prev,
            _ => return,
        };
        if let Err(error) = app.state::<RunningServer>().commands.try_send(command) {
            eprintln!("Tray command dropped: {error}");
        }
    })
    .build(app)?;
    Ok(())
}
