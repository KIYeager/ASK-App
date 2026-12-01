//! ASK Desktop: Tauri-Hülle (Fenster, Webansichten, Dialoge, Benachrichtigungen, Updates).
//! Die Logik liegt in ask-core (src-tauri/core); die Oberfläche in src/renderer.
//! Die App gibt es nur für Windows; unter Linux (Entwicklung) sind die WebView2-Teile leer.
#![cfg_attr(not(windows), allow(dead_code, unused_imports, unused_variables))]

mod askview;
mod cdp;
mod host;
mod ipc;
mod pages;
mod platform;
mod protocol;
mod tray;
mod updates;
mod views;

use ask_core::app::App;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Webview, Wry};

/// Alles, was die Hülle zur Laufzeit braucht. Es gibt genau eine.
pub struct Shell {
    pub app: AppHandle,
    pub views: views::Views,
    core: OnceLock<Arc<App>>,
}

static SHELL: OnceLock<Shell> = OnceLock::new();

/// Die Hülle (nach dem Start immer vorhanden)
pub fn shell() -> &'static Shell {
    SHELL.get().expect("Hülle gestartet")
}

impl Shell {
    pub fn core(&self) -> &Arc<App> {
        self.core.get().expect("App gestartet")
    }

    pub fn core_opt(&self) -> Option<&Arc<App>> {
        self.core.get()
    }

    /// Nachricht an die eigene Oberfläche
    pub fn send(&self, channel: &str, payload: Value) {
        let _ = self.app.emit_to(tauri::EventTarget::webview(views::UI), channel, payload);
    }

    /// ASK-Seite geladen oder Laden begonnen (askapi liest danach das Token)
    pub fn ask_page_load(&self, _wv: &Webview<Wry>, finished: bool, url: &str) {
        askview::LOADING.store(!finished, std::sync::atomic::Ordering::SeqCst);
        if let Some(core) = self.core.get() {
            core.ask_page_load(finished, url);
        }
    }

    /// Adresse und Titel des Browsers an die Oberfläche (did-navigate, page-title-updated usw.)
    pub fn browser_state(&self, wv: &Webview<Wry>) {
        let url = wv.url().map(|u| u.to_string()).unwrap_or_default();
        let wv = wv.clone();
        tauri::async_runtime::spawn(async move {
            let info = cdp::eval(&wv, "({ title: document.title, loading: document.readyState !== 'complete' })")
                .await
                .unwrap_or(Value::Null);
            let (back, forward) = platform::can_go(&wv).await;
            shell().send("browser:state", json!({
                "url": url,
                "title": info.get("title").cloned().unwrap_or(json!("")),
                "back": back,
                "forward": forward,
                "loading": info.get("loading").cloned().unwrap_or(json!(false)),
            }));
        });
    }
}

/// Lage des Fensters höchstens alle 500 ms speichern (Verschieben und Ziehen melden viele Ereignisse, E115)
fn save_place_soon(handle: &AppHandle) {
    static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    static PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    let now = ask_core::util::now_ms();
    if now - LAST.load(Ordering::SeqCst) >= 500 {
        LAST.store(now, Ordering::SeqCst);
        if let Some(w) = handle.get_window(views::MAIN) {
            views::save_place(&w);
        }
        return;
    }
    // Das letzte Ereignis einer Reihe nicht verlieren: einmal nachspeichern
    if !PENDING.swap(true, Ordering::SeqCst) {
        let handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            PENDING.store(false, Ordering::SeqCst);
            LAST.store(ask_core::util::now_ms(), Ordering::SeqCst);
            if let Some(w) = handle.get_window(views::MAIN) {
                views::save_place(&w);
            }
        });
    }
}

pub fn run() {
    platform::set_app_user_model_id();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Zweiter Start: das vorhandene Fenster nach vorne holen (auch aus dem Infobereich)
            tray::show(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("askfile", protocol::handle)
        .register_asynchronous_uri_scheme_protocol("askmod", protocol::handle_mod)
        .register_asynchronous_uri_scheme_protocol("askui", protocol::handle_ui)
        .invoke_handler(tauri::generate_handler![ipc::ipc])
        .setup(|app| {
            setup(app.handle().clone())?;
            Ok(())
        });
    let app = builder.build(tauri::generate_context!()).expect("ASK startet nicht");
    app.run(|handle, event| match event {
        RunEvent::ExitRequested { api, code, .. } => {
            // Beim Beenden laufende Aufträge stoppen und speichern lassen (höchstens 5 s), Terminals beenden
            if code.is_none() && !host::QUITTING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                api.prevent_exit();
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(s) = SHELL.get() {
                        if let Some(core) = s.core.get() {
                            core.shutdown().await;
                        }
                    }
                    handle.exit(0);
                });
            }
        }
        // Hintergrundmodus (E96): das Kreuz versteckt das Fenster, ASK bleibt im Infobereich
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { api, .. }, .. } if label == views::MAIN => {
            // Lage merken, bevor das Fenster versteckt oder geschlossen wird (E115)
            if let Some(w) = handle.get_window(views::MAIN) {
                views::save_place(&w);
            }
            if tray::hide_instead_of_close(handle) {
                api.prevent_close();
            }
        }
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::Resized(_), .. } if label == views::MAIN => {
            if let Some(s) = SHELL.get() {
                s.send("win:state", views::window_state(&s.views));
            }
            save_place_soon(handle);
        }
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::Moved(_), .. } if label == views::MAIN => {
            save_place_soon(handle);
        }
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::Focused(true), .. } if label == views::MAIN => {
            if let Some(w) = handle.get_window(views::MAIN) {
                let _ = w.request_user_attention(None);
            }
        }
        _ => {}
    });
}

fn setup(app: AppHandle) -> anyhow::Result<()> {
    // setup läuft im Hauptthread ohne tokio; die Logik startet beim Anlegen schon Aufgaben
    let runtime = tauri::async_runtime::handle();
    let _guard = runtime.inner().enter();
    let packaged = !cfg!(debug_assertions);
    let resources_dir = if packaged {
        app.path().resource_dir()?
    } else {
        ask_core::paths::repo_root().join("resources")
    };
    let mut cfg = ask_core::paths::config();
    cfg.packaged = packaged;
    cfg.resources_dir = resources_dir;
    cfg.exe = std::env::current_exe().unwrap_or_default();
    ask_core::paths::init(cfg);

    let new_shell = Shell { app: app.clone(), views: views::Views::new(app.clone()), core: OnceLock::new() };
    if SHELL.set(new_shell).is_err() {
        anyhow::bail!("Hülle doppelt gestartet");
    }
    let host = Arc::new(host::HostImpl::new(app.clone()));
    let cfg = ask_core::settings::app_config();
    let owner = cfg.pointer("/updates/owner").and_then(Value::as_str).unwrap_or("");
    let repo = cfg.pointer("/updates/repo").and_then(Value::as_str).unwrap_or("");
    let file_base = if cfg!(windows) { "http://askfile.localhost/datei/" } else { "askfile://datei/" };
    let core = App::new(ask_core::app::AppOptions {
        host,
        ask_view: Arc::new(askview::AskViewImpl),
        pages: Arc::new(pages::Pages),
        update_backend: Arc::new(updates::TauriUpdates::new(app.clone(), owner, repo)),
        file_base: file_base.into(),
    });
    let _ = shell().core.set(core.clone());
    core.ask.on("login-done", |_| askview::login_done());
    // Autostart mit Windows (E96): --minimiert startet im Infobereich, wenn der Hintergrundmodus an ist
    if std::env::args().any(|a| a == "--minimiert") && tray::enabled() {
        // Unsichtbar starten nur, wenn es das Symbol im Infobereich gibt
        if tray::ensure(&app) {
            tray::START_HIDDEN.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    } else if tray::enabled() {
        tray::ensure(&app);
    }
    let dark = matches!(ask_core::settings::get("theme").as_str(), Some("dunkel"));
    shell().views.create(dark)?;
    tauri::async_runtime::spawn(async move { core.start().await });
    Ok(())
}
