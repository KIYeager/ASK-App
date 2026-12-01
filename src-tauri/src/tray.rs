//! Hintergrundmodus (aus der Fork «ASK 2», ENTSCHEIDE E96): Mit der Einstellung «Im Hintergrund weiterlaufen»
//! schliesst das Kreuz das Fenster nur; ASK bleibt mit einem Symbol im Infobereich, laufende Chats und geplante
//! Aufgaben arbeiten weiter. «Beenden» im Menü des Symbols beendet ASK wirklich.

use crate::views;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const ID: &str = "ask";
/// Mit --minimiert gestartet (Autostart): das Fenster beim ersten Laden nicht zeigen
pub static START_HIDDEN: AtomicBool = AtomicBool::new(false);
static HINTED: AtomicBool = AtomicBool::new(false);

pub fn enabled() -> bool {
    ask_core::util::truthy(&ask_core::settings::get("tray"))
}

/// Fenster wieder zeigen
pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_window(views::MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Wirklich beenden: Aufträge stoppen und speichern, dann schliessen
pub fn quit(app: &AppHandle) {
    if crate::host::QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(core) = crate::shell().core_opt() {
            core.shutdown().await;
        }
        app.exit(0);
    });
}

/// Symbol im Infobereich anlegen (einmal). false: Es liess sich nicht anlegen; dann darf sich das Fenster nie
/// verstecken, sonst wäre ASK unsichtbar und nur über einen zweiten Start zu erreichen.
pub fn ensure(app: &AppHandle) -> bool {
    if app.tray_by_id(ID).is_some() {
        return true;
    }
    let build = || -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "open", "ASK öffnen", true, None::<&str>)?;
        let quit_item = MenuItem::with_id(app, "quit", "ASK beenden", true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit_item])?;
        let mut b = TrayIconBuilder::with_id(ID).tooltip("ASK läuft im Hintergrund").menu(&menu).show_menu_on_left_click(false);
        if let Some(icon) = app.default_window_icon() {
            b = b.icon(icon.clone());
        }
        b.on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show(app),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show(tray.app_handle());
            }
        })
        .build(app)?;
        Ok(())
    };
    build().is_ok()
}

/// Kreuz im Hintergrundmodus: Fenster verstecken statt schliessen. true: erledigt (nicht schliessen).
pub fn hide_instead_of_close(app: &AppHandle) -> bool {
    if !enabled() || crate::host::QUITTING.load(Ordering::SeqCst) {
        return false;
    }
    if !ensure(app) {
        return false;
    }
    if let Some(w) = app.get_window(views::MAIN) {
        let _ = w.hide();
    }
    if !HINTED.swap(true, Ordering::SeqCst) {
        use tauri_plugin_notification::NotificationExt;
        let _ = app.notification().builder().title("ASK läuft im Hintergrund weiter")
            .body("Laufende Chats und geplante Aufgaben arbeiten weiter. Klick auf das Symbol unten rechts öffnet ASK wieder.").show();
    }
    true
}
