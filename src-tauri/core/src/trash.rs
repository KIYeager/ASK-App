//! Papierkorb für Chats (aus der Fork «ASK 2»): Ein gelöschter Chat lässt sich 30 Tage lang wiederherstellen.
//!
//! Beim Löschen kommt die Datei des Chats (`<Ordner>/.ask/chats/<id>.json`) mit seinen Anhängen, Skripten und
//! Zwischendateien (`.ask/<anhaenge|skripte|arbeit>/<id>/`) nach `<Ablage>/<Zeit>_<id>/`. Dazu eine `info.json` mit
//! Ordner, Titel und Zeit. Die Ablage liegt ausserhalb der Projekte (%APPDATA%\ASK\papierkorb), damit das Modell sie
//! nicht sieht und ein gelöschtes Projekt den Papierkorb nicht mitnimmt.

use crate::cleanup::WORK_DIRS;
use crate::util::{js_string, now_ms};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const KEEP_DAYS: i64 = 30;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub fn default_dir() -> PathBuf {
    crate::paths::user_data().join("papierkorb")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Verschieben; über Laufwerke hinweg kopieren und löschen
fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in walkdir::WalkDir::new(from).into_iter().flatten() {
            let rel = e.path().strip_prefix(from).unwrap_or(e.path());
            let target = to.join(rel);
            if e.file_type().is_dir() {
                std::fs::create_dir_all(&target)?;
            } else {
                std::fs::copy(e.path(), &target)?;
            }
        }
        std::fs::remove_dir_all(from)
    } else {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)
    }
}

pub struct Trash {
    pub dir: PathBuf,
}

impl Trash {
    pub fn new(dir: PathBuf) -> Self {
        Trash { dir }
    }

    /// Chat in den Papierkorb. `chat_dir`: `.ask/chats` des Ordners.
    pub fn put(&self, folder: &str, chat_dir: &Path, id: &str) -> Result<String> {
        if !valid_id(id) {
            bail!("Ungültiger Chat.");
        }
        let file = chat_dir.join(format!("{id}.json"));
        // Auch eine beschädigte Chat-Datei lässt sich löschen (dann ohne Titel); nur fehlen darf sie nicht
        let chat: Value = serde_json::from_str(&std::fs::read_to_string(&file)?).unwrap_or(Value::Null);
        let at = now_ms();
        let key = format!("{at}_{id}");
        let target = self.dir.join(&key);
        std::fs::create_dir_all(&target)?;
        move_path(&file, &target.join("chat.json"))?;
        for sub in WORK_DIRS {
            let src = Path::new(folder).join(".ask").join(sub).join(id);
            if src.exists() {
                let _ = move_path(&src, &target.join(sub));
            }
        }
        let title = js_string(&chat["title"]);
        std::fs::write(target.join("info.json"), json!({ "folder": folder, "id": id, "title": if title.is_empty() { "(ohne Titel)".to_string() } else { title }, "deletedAt": at }).to_string())?;
        Ok(key)
    }

    /// Einträge, neueste zuerst: `{ key, folder, id, title, deletedAt, days }` (days: so viele Tage bleibt er noch)
    pub fn list(&self) -> Vec<Value> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return vec![] };
        let now = now_ms();
        let mut out: Vec<Value> = entries
            .flatten()
            .filter_map(|e| {
                let key = e.file_name().to_string_lossy().to_string();
                let mut info: Value = serde_json::from_str(&std::fs::read_to_string(e.path().join("info.json")).ok()?).ok()?;
                let at = info["deletedAt"].as_i64().unwrap_or(0);
                info["key"] = json!(key);
                info["days"] = json!((KEEP_DAYS - (now - at) / DAY_MS).max(0));
                Some(info)
            })
            .collect();
        out.sort_by(|a, b| b["deletedAt"].as_i64().cmp(&a["deletedAt"].as_i64()));
        out
    }

    fn entry(&self, key: &str) -> Result<(PathBuf, Value)> {
        if key.is_empty() || key.contains(['/', '\\']) || key.contains("..") {
            bail!("Ungültiger Eintrag.");
        }
        let dir = self.dir.join(key);
        let info: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("info.json")).map_err(|_| anyhow::anyhow!("Diesen Chat gibt es im Papierkorb nicht mehr."))?)?;
        Ok((dir, info))
    }

    /// Wiederherstellen in seinen Ordner. Gibt es den Ordner nicht mehr, scheitert es. Liefert (Ordner, Kennung).
    pub fn restore(&self, key: &str, chat_dir_of: impl Fn(&str) -> PathBuf) -> Result<(String, String)> {
        let (dir, info) = self.entry(key)?;
        let (folder, id) = (js_string(&info["folder"]), js_string(&info["id"]));
        if !valid_id(&id) {
            bail!("Ungültiger Chat.");
        }
        if !Path::new(&folder).is_dir() {
            bail!("Den Ordner {folder} gibt es nicht mehr.");
        }
        let chats = chat_dir_of(&folder);
        std::fs::create_dir_all(&chats)?;
        let target = chats.join(format!("{id}.json"));
        if target.exists() {
            bail!("Ein Chat mit dieser Kennung ist schon da.");
        }
        move_path(&dir.join("chat.json"), &target)?;
        for sub in WORK_DIRS {
            let src = dir.join(sub);
            if src.exists() {
                let to = Path::new(&folder).join(".ask").join(sub).join(&id);
                if let Some(p) = to.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                let _ = move_path(&src, &to);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        Ok((folder, id))
    }

    pub fn remove(&self, key: &str) -> Result<()> {
        let (dir, _) = self.entry(key)?;
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    /// Einträge älter als 30 Tage endgültig löschen
    pub fn prune(&self, now: i64) -> usize {
        let mut n = 0;
        for e in self.list() {
            if now - e["deletedAt"].as_i64().unwrap_or(0) > KEEP_DAYS * DAY_MS && self.remove(&js_string(&e["key"])).is_ok() {
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loeschen_wiederherstellen_mit_anhaengen_und_nach_30_tagen_weg() {
        let project = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        let folder = project.path().to_string_lossy().to_string();
        let chats = project.path().join(".ask").join("chats");
        std::fs::create_dir_all(&chats).unwrap();
        std::fs::write(chats.join("abc.json"), json!({ "id": "abc", "title": "Bericht", "messages": [] }).to_string()).unwrap();
        let att = project.path().join(".ask").join("anhaenge").join("abc");
        std::fs::create_dir_all(&att).unwrap();
        std::fs::write(att.join("bild.png"), "x").unwrap();
        let t = Trash::new(store.path().to_path_buf());
        let key = t.put(&folder, &chats, "abc").unwrap();
        assert!(!chats.join("abc.json").exists() && !att.exists());
        let l = t.list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["title"], "Bericht");
        assert_eq!(l[0]["days"], 30);
        let chats2 = chats.clone();
        let (f, id) = t.restore(&key, move |_| chats2.clone()).unwrap();
        assert_eq!((f.as_str(), id.as_str()), (folder.as_str(), "abc"));
        assert!(chats.join("abc.json").exists() && att.join("bild.png").exists());
        assert!(t.list().is_empty());
        // nach 30 Tagen weg
        t.put(&folder, &chats, "abc").unwrap();
        assert_eq!(t.prune(now_ms() + 31 * DAY_MS), 1);
        assert!(t.list().is_empty());
        assert!(t.restore("../x", |_| PathBuf::new()).is_err());
    }
}
