use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

use crate::AppState;

const ID: &str = "main-tray";

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn ensure(app: &AppHandle) -> tauri::Result<()> {
    if app.tray_by_id(ID).is_some() {
        return Ok(());
    }
    let lang = app
        .try_state::<AppState>()
        .and_then(|s| s.settings.try_read().ok().map(|s| s.language.clone()))
        .unwrap_or_default();
    let (show_label, quit_label) = match lang.as_str() {
        "fr" => ("Afficher yomimi", "Quitter"),
        "ja" => ("yomimi を表示", "終了"),
        _ => ("Show yomimi", "Quit"),
    };
    let open = MenuItem::with_id(app, "tray-show", show_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("yomimi")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => show(app),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn enabled(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .and_then(|s| s.settings.try_read().ok().map(|s| s.close_to_tray))
        .unwrap_or(false)
}

pub fn init(app: &AppHandle) {
    if enabled(app)
        && let Err(e) = ensure(app)
    {
        tracing::warn!("could not create the tray icon: {e}");
    }
}

pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    if window.label() != "main" || !enabled(app) {
        return;
    }
    if let Err(e) = ensure(app) {
        tracing::warn!("could not create the tray icon, closing instead: {e}");
        return;
    }
    api.prevent_close();
    let _ = window.hide();
    crate::lock::lock(app);
}
