//! Hooks in ASK Code (ENTSCHEIDE E103): Befehle aus `.ask/hooks.json` im Projekt, die ASK vor oder nach einem
//! Werkzeug und am Ende eines Auftrags ausführt, etwa Lint vor dem Schreiben, Formatieren nach dem Ändern, Tests am
//! Schluss.
//!
//! ```json
//! { "vor":  [{ "werkzeug": "write_file|edit_file", "befehl": "npm run lint" }],
//!   "nach": [{ "werkzeug": "edit_file", "befehl": "npx prettier --write {pfad}" }],
//!   "ende": ["npm test"] }
//! ```
//!
//! - Ein Eintrag ist ein Objekt `{ werkzeug, befehl }` oder nur der Befehl als Text. Text gilt bei `vor` und `nach`
//!   für `write_file` und `edit_file`. `werkzeug` nennt Namen, getrennt mit `|`; `*` heisst jedes Werkzeug.
//! - `{pfad}` wird durch den Pfad des Werkzeugs ersetzt (in Anführungszeichen), ohne Pfad fällt der Hook aus.
//! - Die Befehle laufen wie `run_command` im Terminal, mit denselben Rückfragen (Agent, `approve_as` «Hook»).
//! - Das Modell kann `hooks.json` selbst schreiben. Darum gilt eine Datei erst, wenn die Person sie bestätigt hat;
//!   gemerkt wird der Fingerabdruck (SHA-256) pro Projektordner in den Einstellungen (`hooksOk`). Jede Änderung
//!   fragt neu.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::Path;

pub const FILE: &str = ".ask/hooks.json";
/// Höchstens so viele Hooks pro Art
pub const MAX_PER_KIND: usize = 10;
pub const MAX_COMMAND: usize = 500;
const MAX_FILE: u64 = 20_000;
/// Ausgabe eines Hooks an das Modell (Zeichen)
pub const OUTPUT_MAX: usize = 3000;
const DEFAULT_TOOLS: &str = "write_file|edit_file";

#[derive(Clone, Debug, PartialEq)]
pub struct Hook {
    pub werkzeug: Vec<String>,
    pub befehl: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hooks {
    pub vor: Vec<Hook>,
    pub nach: Vec<Hook>,
    pub ende: Vec<Hook>,
    pub hash: String,
}

impl Hooks {
    pub fn is_empty(&self) -> bool {
        self.vor.is_empty() && self.nach.is_empty() && self.ende.is_empty()
    }

    /// Für die Rückfrage: alle Befehle mit Art und Werkzeug
    pub fn describe(&self) -> String {
        let mut out = Vec::new();
        for (kind, list) in [("vor", &self.vor), ("nach", &self.nach), ("ende", &self.ende)] {
            for h in list {
                let tools = if kind == "ende" { String::new() } else { format!(" {}", h.werkzeug.join("|")) };
                out.push(format!("{kind}{tools}: {}", h.befehl));
            }
        }
        out.join("\n")
    }
}

fn parse_list(v: &Value, kind: &str) -> Result<Vec<Hook>, String> {
    let Some(list) = v.as_array() else {
        return if v.is_null() { Ok(Vec::new()) } else { Err(format!("«{kind}» muss eine Liste sein.")) };
    };
    if list.len() > MAX_PER_KIND {
        return Err(format!("«{kind}» hat mehr als {MAX_PER_KIND} Hooks."));
    }
    let mut out = Vec::new();
    for item in list {
        let (tools, cmd) = match item {
            Value::String(s) => (DEFAULT_TOOLS.to_string(), s.clone()),
            Value::Object(o) => (
                o.get("werkzeug").and_then(Value::as_str).unwrap_or(DEFAULT_TOOLS).to_string(),
                o.get("befehl").and_then(Value::as_str).unwrap_or("").to_string(),
            ),
            _ => return Err(format!("Ein Eintrag in «{kind}» ist weder Text noch {{ werkzeug, befehl }}.")),
        };
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() {
            return Err(format!("Ein Hook in «{kind}» hat keinen Befehl."));
        }
        if cmd.chars().count() > MAX_COMMAND || cmd.contains('\n') {
            return Err(format!("Ein Befehl in «{kind}» ist länger als {MAX_COMMAND} Zeichen oder hat mehrere Zeilen."));
        }
        let werkzeug: Vec<String> = tools.split('|').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        if werkzeug.is_empty() {
            return Err(format!("Ein Hook in «{kind}» nennt kein Werkzeug."));
        }
        out.push(Hook { werkzeug, befehl: cmd });
    }
    Ok(out)
}

/// Inhalt von hooks.json lesen. Err: Text für die Person (Datei kaputt)
pub fn parse(text: &str) -> Result<Hooks, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("{FILE} ist kein gültiges JSON: {e}"))?;
    if !v.is_object() {
        return Err(format!("{FILE} muss ein Objekt mit «vor», «nach» und «ende» sein."));
    }
    let hash = hex::encode(Sha256::digest(text.as_bytes()));
    Ok(Hooks { vor: parse_list(&v["vor"], "vor")?, nach: parse_list(&v["nach"], "nach")?, ende: parse_list(&v["ende"], "ende")?, hash })
}

/// Hooks des Projekts. Ok(None): keine Datei (oder leer)
pub fn load(folder: &Path) -> Result<Option<Hooks>, String> {
    let path = folder.join(FILE);
    let Ok(meta) = std::fs::metadata(&path) else { return Ok(None) };
    if meta.len() > MAX_FILE {
        return Err(format!("{FILE} ist grösser als 20 KB."));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{FILE} lässt sich nicht lesen: {e}"))?;
    // Editoren unter Windows speichern gern mit BOM: Das ist trotzdem gültiges JSON
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(None);
    }
    let h = parse(text)?;
    Ok(if h.is_empty() { None } else { Some(h) })
}

/// Gilt der Hook für dieses Werkzeug?
pub fn matches(h: &Hook, tool: &str) -> bool {
    // Alte Namen (github_push) und neue (git_hochladen) gelten gleich (E122)
    let tool = crate::tools::canonical_tool(tool);
    h.werkzeug.iter().any(|w| w == "*" || crate::tools::canonical_tool(w) == tool)
}

/// `{pfad}` einsetzen. None: Der Befehl braucht einen Pfad, das Werkzeug hat keinen.
pub fn expand(h: &Hook, args: &Value) -> Option<String> {
    if !h.befehl.contains("{pfad}") {
        return Some(h.befehl.clone());
    }
    let path = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
    // Anführungszeichen im Pfad würden den Befehl verändern
    if path.is_empty() || path.contains('"') {
        return None;
    }
    Some(h.befehl.replace("{pfad}", &format!("\"{path}\"")))
}

fn key(folder: &str) -> String {
    folder.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Hat die Person genau diese Fassung von hooks.json für den Ordner bestätigt?
pub fn trusted(folder: &str, hash: &str) -> bool {
    crate::settings::get("hooksOk").get(key(folder)).and_then(Value::as_str) == Some(hash)
}

pub fn trust(folder: &str, hash: &str) {
    let mut all = crate::settings::get("hooksOk");
    if !all.is_object() {
        all = json!({});
    }
    all[key(folder)] = json!(hash);
    crate::settings::set(json!({ "hooksOk": all }));
}

static DECLINED: parking_lot::Mutex<Option<HashSet<String>>> = parking_lot::Mutex::new(None);

/// «Nein» gilt für diese Fassung bis zum Neustart der App: ASK fragt nicht bei jedem Auftrag neu
pub fn declined(folder: &str, hash: &str) -> bool {
    DECLINED.lock().as_ref().is_some_and(|s| s.contains(&format!("{}|{hash}", key(folder))))
}

pub fn decline(folder: &str, hash: &str) {
    DECLINED.lock().get_or_insert_with(HashSet::new).insert(format!("{}|{hash}", key(folder)));
}

/// Text an das Modell nach einem Hook
pub fn report(kind: &str, command: &str, ok: bool, output: &str) -> String {
    let out = crate::util::take_chars(output.trim(), OUTPUT_MAX);
    let state = if ok { "lief durch" } else { "ist fehlgeschlagen" };
    if out.is_empty() { format!("[Hook {kind}] `{command}` {state}.") } else { format!("[Hook {kind}] `{command}` {state}:\n{out}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_lesen_und_pruefen() {
        let h = parse(r#"{ "vor": [{ "werkzeug": "write_file | edit_file", "befehl": "npm run lint" }], "nach": ["npx prettier --write {pfad}"], "ende": ["npm test"] }"#).unwrap();
        assert_eq!(h.vor[0].werkzeug, vec!["write_file", "edit_file"]);
        assert_eq!(h.nach[0].werkzeug, vec!["write_file", "edit_file"], "Text gilt für Schreiben und Ändern");
        assert_eq!(h.ende[0].befehl, "npm test");
        assert_eq!(h.hash.len(), 64);
        assert!(h.describe().contains("nach write_file|edit_file: npx prettier --write {pfad}"));
        assert!(matches(&h.vor[0], "edit_file") && !matches(&h.vor[0], "run_command"));
        assert!(matches(&Hook { werkzeug: vec!["*".into()], befehl: "x".into() }, "run_command"));
        assert_eq!(expand(&h.nach[0], &json!({ "path": "src/a b.js" })).unwrap(), "npx prettier --write \"src/a b.js\"");
        assert_eq!(expand(&h.nach[0], &json!({})), None, "ohne Pfad fällt der Hook aus");
        assert_eq!(expand(&h.nach[0], &json!({ "path": "a\" & del x" })), None);
        assert_eq!(expand(&h.ende[0], &json!({})).unwrap(), "npm test");
        for bad in [r#"[]"#, r#"{ "vor": "npm test" }"#, r#"{ "ende": [""] }"#, r#"{ "ende": [3] }"#, r#"{ "vor": [{ "werkzeug": "", "befehl": "x" }] }"#, r#"{ "ende": ["a\nb"] }"#, "kein json"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let many = format!(r#"{{ "ende": [{}] }}"#, ["\"x\""; 11].join(","));
        assert!(parse(&many).is_err());
        assert!(report("ende", "npm test", false, "1 failed").contains("fehlgeschlagen:\n1 failed"));
    }

    #[test]
    fn datei_bestaetigen_und_ablehnen() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_string_lossy().to_string();
        assert_eq!(load(dir.path()).unwrap(), None);
        std::fs::create_dir_all(dir.path().join(".ask")).unwrap();
        std::fs::write(dir.path().join(FILE), r#"{ "ende": ["npm test"] }"#).unwrap();
        let h = load(dir.path()).unwrap().unwrap();
        assert!(!trusted(&folder, &h.hash));
        trust(&folder, &h.hash);
        assert!(trusted(&folder, &h.hash) && trusted(&folder.to_uppercase(), &h.hash));
        std::fs::write(dir.path().join(FILE), r#"{ "ende": ["npm test", "npm run lint"] }"#).unwrap();
        let h2 = load(dir.path()).unwrap().unwrap();
        assert!(!trusted(&folder, &h2.hash), "geänderte Datei fragt neu");
        assert!(!declined(&folder, &h2.hash));
        decline(&folder, &h2.hash);
        assert!(declined(&folder, &h2.hash) && !declined(&folder, &h.hash));
        std::fs::write(dir.path().join(FILE), "{ kaputt").unwrap();
        assert!(load(dir.path()).is_err());
    }
}
