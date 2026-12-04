//! Pfade zu mitgelieferten Teilen, getrennt nach Entwicklung (`npm start`) und installierter App.
//! Die Tauri-Hülle ruft beim Start `init` auf; ohne Aufruf (Unit-Tests) gilt die Entwicklung im
//! Repository.

use parking_lot::RwLock;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct PathsConfig {
    /// Installierte App oder einzelne EXE (in Electron `app.isPackaged`)
    pub packaged: bool,
    /// Ordner mit den mitgelieferten Teilen (Tauri: resource_dir). In der Entwicklung `<repo>/resources`.
    pub resources_dir: PathBuf,
    /// Daten der App (%APPDATA%\ASK, wie zuvor bei Electron: einstellungen.json, gedaechtnis.json, skills\)
    pub user_data: PathBuf,
    /// Die laufende EXE (Verknüpfung im Startmenü, einzelne EXE erkennen)
    pub exe: PathBuf,
}

static CONFIG: OnceLock<RwLock<PathsConfig>> = OnceLock::new();

/// Wurzel des Repositorys (Entwicklung und Tests): src-tauri/core/../..
pub fn repo_root() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or(here)
}

/// %LOCALAPPDATA% (unter Linux für Tests ~/.local/share)
pub fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(std::env::temp_dir)
}

/// %USERPROFILE% bzw. das Benutzerverzeichnis
pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
}

fn default_user_data() -> PathBuf {
    if let Some(dir) = std::env::var_os("ASK_TEST_USER_DATA") {
        return PathBuf::from(dir);
    }
    std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(dirs::config_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("ASK")
}

fn defaults() -> PathsConfig {
    PathsConfig {
        packaged: false,
        resources_dir: repo_root().join("resources"),
        user_data: default_user_data(),
        exe: std::env::current_exe().unwrap_or_default(),
    }
}

fn cfg() -> &'static RwLock<PathsConfig> {
    CONFIG.get_or_init(|| RwLock::new(defaults()))
}

/// Einmal beim Start (Tauri-Hülle). Später aufgerufen ersetzt es die Angaben (Tests).
pub fn init(config: PathsConfig) {
    *cfg().write() = config;
}

pub fn config() -> PathsConfig {
    cfg().read().clone()
}

pub fn is_packaged() -> bool {
    cfg().read().packaged
}

/// Test-Modus wie in Electron: nicht installiert und ASK_TEST_SCRIPT gesetzt.
pub fn test_mode() -> bool {
    !is_packaged() && std::env::var_os("ASK_TEST_SCRIPT").is_some()
}

pub fn user_data() -> PathBuf {
    cfg().read().user_data.clone()
}

/// Ordner der Chats ohne Projekt (ENTSCHEIDE E78): in den Daten der App, nicht in der Projektliste. Dort liegen
/// die Chats (.ask/chats), ihre Anhänge und die Bilder, die ASK in einem solchen Chat erstellt.
pub fn free_dir() -> PathBuf {
    user_data().join("chats")
}

/// Ist das der Ordner der Chats ohne Projekt?
pub fn is_free_dir(folder: &str) -> bool {
    crate::util::same_path(folder, &free_dir().to_string_lossy())
}

/// Chats in geteilten Ordnern von ASK (ENTSCHEIDE E125): je Ordner ein Ort `geteilt/<Kennung in ASK>` in den Daten der
/// App. Dort gilt dasselbe wie bei den Chats ohne Projekt: nur Gespräch, Web und Bilder, keine Dateien eines Projekts.
pub fn shared_dir() -> PathBuf {
    user_data().join("geteilt")
}

/// Kennung eines Ordners in ASK, wie sie als Name eines Ordners der App taugt (Open WebUI nimmt UUIDs)
pub fn valid_shared_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Ort der Chats eines geteilten Ordners; None bei einer Kennung, die kein Ordnername sein darf
pub fn shared_place(id: &str) -> Option<PathBuf> {
    valid_shared_id(id).then(|| shared_dir().join(id))
}

/// Kennung in ASK, wenn `folder` der Ort eines geteilten Ordners ist
pub fn shared_id(folder: &str) -> Option<String> {
    let p = Path::new(folder.trim_end_matches(['\\', '/']));
    let id = p.file_name()?.to_string_lossy().to_string();
    let parent = p.parent()?.to_string_lossy().to_string();
    (valid_shared_id(&id) && crate::util::same_path(&parent, &shared_dir().to_string_lossy())).then_some(id)
}

/// Ein Ort nur für Gespräche: die Chats ohne Projekt oder ein geteilter Ordner (E125). Dort gibt es kein Terminal im
/// Projekt, keine Sicherungen, keine Anweisungen des Projekts und keine Werkzeuge, die Dateien ändern.
pub fn is_chat_only(folder: &str) -> bool {
    is_free_dir(folder) || shared_id(folder).is_some()
}

pub fn resources(parts: &[&str]) -> PathBuf {
    let mut p = cfg().read().resources_dir.clone();
    for part in parts {
        p.push(part);
    }
    p
}

/// Python der App. Installiert: einmal entpackt nach %LOCALAPPDATA%\ASK-Desktop\python\<id>
/// (python.rs, ENTSCHEIDE E39); Entwicklung: <Build-Ordner>\python\python.exe.
pub fn python_exe() -> PathBuf {
    if is_packaged() {
        crate::python::shared().exe()
    } else {
        crate::build_dir::build_dir().join("python").join("python.exe")
    }
}

pub fn skills_dir() -> PathBuf {
    resources(&["skills"])
}

/// Mitgelieferte Skills für alle (ENTSCHEIDE E70)
pub fn standard_skills_dir() -> PathBuf {
    resources(&["standard-skills"])
}


pub fn instructions_dir() -> PathBuf {
    resources(&["anweisungen"])
}

pub fn app_config_file() -> PathBuf {
    resources(&["app-config.json"])
}

pub fn icon_file() -> PathBuf {
    resources(&["icon.ico"])
}

/// Seite für das Zeichnen von PDF-Seiten (visual.rs)
pub fn render_dir() -> PathBuf {
    if is_packaged() { resources(&["render"]) } else { repo_root().join("src").join("render") }
}

/// pdf.js (src/vendor/pdfjs)
pub fn vendor_dir() -> PathBuf {
    if is_packaged() { resources(&["vendor"]) } else { repo_root().join("src").join("vendor") }
}

/// Daten der App zu einem Arbeitsordner, die das Modell nicht ändern darf (Sicherung für «Rückgängig»,
/// Verbindung mit GitHub). Liegt darum nicht im Arbeitsordner und nicht im Laufzeitordner des
/// Terminals: Beide sind für das Terminal beschreibbar.
pub fn project_data_dir(folder: &str) -> PathBuf {
    let base = match std::env::var_os("ASK_TEST_USER_DATA") {
        Some(dir) if !is_packaged() => PathBuf::from(dir).join("projekte"),
        _ => local_app_data().join("ASK-Desktop").join("projekte"),
    };
    let resolved = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
    let mut h = Sha1::new();
    h.update(resolved.to_string_lossy().to_lowercase().as_bytes());
    let key = hex::encode(h.finalize());
    base.join(&key[..20])
}

/// Laufzeitdaten des Terminals (temporäre Dateien, Logs). Muss lokal sein, nicht im Roaming-Profil.
pub fn runtime_dir() -> PathBuf {
    if !is_packaged() {
        if let Some(dir) = std::env::var_os("ASK_RUNTIME_DIR") {
            return PathBuf::from(dir);
        }
    }
    local_app_data().join("ASK-Desktop").join("laufzeit")
}

#[cfg(test)]
mod tests {
    #[test]
    fn ordner_der_chats_ohne_projekt_wird_erkannt() {
        let free = super::free_dir();
        let text = free.to_string_lossy().to_string();
        assert!(super::is_free_dir(&text));
        assert!(super::is_free_dir(&format!("{text}{}", std::path::MAIN_SEPARATOR)), "abschliessender Trenner zählt nicht");
        assert!(!super::is_free_dir(""));
        assert!(!super::is_free_dir(&super::user_data().to_string_lossy()), "die Daten der App selbst sind kein Chat-Ordner");
        assert!(!super::is_free_dir(&free.join("unter").to_string_lossy()));
    }

    #[test]
    fn orte_geteilter_ordner_werden_erkannt() {
        let place = super::shared_place("3f2a-9c_1").unwrap();
        let text = place.to_string_lossy().to_string();
        assert_eq!(super::shared_id(&text).as_deref(), Some("3f2a-9c_1"));
        assert_eq!(super::shared_id(&format!("{text}{}", std::path::MAIN_SEPARATOR)).as_deref(), Some("3f2a-9c_1"));
        assert!(super::is_chat_only(&text));
        assert!(super::is_chat_only(&super::free_dir().to_string_lossy()));
        assert!(!super::is_free_dir(&text), "ein geteilter Ordner ist nicht die Liste «Chats»");
        assert!(super::shared_place("../weg").is_none() && super::shared_place("").is_none() && super::shared_place("a b").is_none());
        assert!(super::shared_id(&super::shared_dir().to_string_lossy()).is_none());
        assert!(super::shared_id(&place.join("unter").to_string_lossy()).is_none());
        assert!(!super::is_chat_only(&super::user_data().join("x").to_string_lossy()));
        assert!(!super::is_chat_only(""));
    }
}
