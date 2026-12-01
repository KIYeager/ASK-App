//! Hilfsagenten (ENTSCHEIDE E55): Das Modell gibt eine Teilfrage ab, ein eigener kleiner Agent klärt sie mit
//! lesenden Werkzeugen und gibt nur das Ergebnis zurück. So bleibt der Verlauf des Chats kurz, und mehrere
//! unabhängige Suchen laufen gleichzeitig. Hilfsagenten ändern nichts (keine Befehle, kein Schreiben), sehen den
//! Chat nicht und starten keine weiteren Hilfsagenten.
//!
//! Portiert aus src/main/helpers.js. Öffentliche Schnittstelle:
//! - `helper_tool() -> Value` (JS `HELPER_TOOL`, Werkzeugbeschreibung im OpenAI-Format), `HELPER`, `HELPER_TOOLS`,
//!   `PARALLEL`, `MAX_STEPS`
//! - `run_helper(raw_args, &HelperDeps) -> ToolResult`: einen Hilfsagenten ausführen
//! - `pool(tasks, limit)`: Aufgaben mit höchstens `limit` gleichzeitig, Ergebnisse in derselben Reihenfolge
//! - `helper_prompt(folder)`
//!
//! `HelperDeps` entspricht `deps` in JS. `apiMessages` und `textModePrompt` kommen aus agent.js und werden
//! hereingereicht (`ApiMessagesFn`, `TextModePromptFn`).

use crate::askapi::{parse_text_tool_calls, ChatApi, ChatRequest, Signal, ToolCall};
use crate::tools::{clean_args, clip, describe, run_tool, tool_specs, ProgressFn, TerminalEndpoint, ToolCtx, ToolResult};
use crate::util::{js_string, now_ms, take_chars, truthy};
use crate::web::Web;
use futures::StreamExt;
use serde_json::{json, Value};
use std::future::Future;
use std::sync::Arc;

pub const HELPER: &str = "hilfsagent";
/// Werkzeug für Subagents (ENTSCHEIDE E100); `hilfsagent` bleibt für alte Chats gültig und läuft als «erkunden»
pub const SUBTASK: &str = "teilaufgabe";
/// Typ, der nur liest
pub const EXPLORE: &str = "erkunden";
/// Typ, der Dateien ändern darf (nur die in `dateien`, E101)
pub const IMPLEMENT: &str = "umsetzen";
/// Werkzeuge, die zum Lesen dazukommen, wenn ein Subagent umsetzt. Sie laufen über den Haupt-Agenten (`ExecFn`):
/// dieselbe Freigabe, dieselbe Sicherung für Rückgängig, Sperre pro Datei, Befehle nacheinander.
pub const WRITE_TOOLS: [&str; 4] = ["write_file", "edit_file", "run_command", "command_status"];
/// Ordner im Projekt mit eigenen Typen (wie .claude/agents in Claude Code)
pub const TYPES_DIR: &str = ".ask/agents";
/// Ist das ein Aufruf eines Subagents (neu oder alt)?
pub fn is_sub(name: &str) -> bool {
    name == SUBTASK || name == HELPER
}
pub const HELPER_TOOLS: [&str; 8] = ["read_file", "list_files", "find_files", "search_text", "quellen_suchen", "quelle_lesen", "web_search", "web_fetch"];
/// danach muss der Hilfsagent ohne Werkzeuge zusammenfassen
pub const MAX_STEPS: usize = 20;
/// Schritte für Subagents, die Dateien ändern (E107): Umsetzen braucht mit kleinen Modellen oft mehr Anläufe
pub const WRITER_STEPS: usize = 32;
/// Andere Fehler von ASK als Überlast (z. B. 500, Zeitüberschreitung): so oft nochmals versuchen (E107)
pub const ERROR_RETRIES: usize = 2;
/// Korrekturen pro Teilaufgabe und Auftrag, vom Orchestrator und aus Absprachen zusammen (E101, E107)
pub const MAX_CORRECTIONS: usize = 4;
/// so viele Hilfsagenten eines Chats arbeiten gleichzeitig
pub const PARALLEL: usize = 3;
/// so viel vom Ergebnis geht an das Modell des Chats
const RESULT_CHARS: usize = 8000;
/// so viel von einem Werkzeugergebnis sieht der Hilfsagent
const TOOL_CHARS: usize = 20000;

/// Eigener Typ eines Subagents aus `.ask/agents/<name>.md` (Frontmatter name, beschreibung, werkzeuge, anweisungen)
#[derive(Clone, Debug, PartialEq)]
pub struct AgentType {
    pub name: String,
    pub beschreibung: String,
    /// Werkzeuge des Typs, geschnitten mit den erlaubten (leer: alle erlaubten)
    pub werkzeuge: Vec<String>,
    pub anweisungen: String,
}

/// Eigene Typen eines Projekts. Höchstens 20 Dateien zu je 20 KB; Name klein, nur Buchstaben, Ziffern und Bindestrich.
pub fn agent_types(folder: &str) -> Vec<AgentType> {
    if folder.is_empty() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(std::path::Path::new(folder).join(TYPES_DIR)) else { return Vec::new() };
    let mut files: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    files.sort();
    files.into_iter().take(20).filter_map(|p| {
        if std::fs::metadata(&p).ok()?.len() > 20_000 {
            return None;
        }
        parse_agent_type(&std::fs::read_to_string(&p).ok()?, &p.file_stem()?.to_string_lossy())
    }).collect()
}

/// Feste Rollen für den Orchestrator (E105). Eigene Typen mit demselben Namen in .ask/agents ersetzen sie.
/// security und reviewer lesen nur und lassen sich mit «prueft» an einen Worker koppeln; tester und doku ändern nur
/// ihre «dateien».
pub fn builtin_types() -> Vec<AgentType> {
    let read = || ["read_file", "list_files", "find_files", "search_text"].iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let with = |extra: &[&str]| { let mut v = read(); v.extend(extra.iter().map(|s| s.to_string())); v };
    vec![
        AgentType {
            name: "security".into(),
            beschreibung: "liest nur; sucht Sicherheitslücken und Zugangsdaten im Code".into(),
            werkzeuge: read(),
            anweisungen: "Du bist der Security-Agent. Suche Sicherheitslücken: Eingaben ohne Prüfung, Injection (SQL, Befehle, HTML), \
unsichere Speicherung, fehlende Rechteprüfung, Zugangsdaten oder Schlüssel im Code. Nenne zu jedem Befund Datei, Zeile, Risiko \
(hoch, mittel, tief) und wie man es behebt. Erfinde nichts; was du nicht prüfen konntest, schreib unter «Offen».".into(),
        },
        AgentType {
            name: "reviewer".into(),
            beschreibung: "liest nur; prüft Fehler, Lesbarkeit und ob der Auftrag erfüllt ist".into(),
            werkzeuge: read(),
            anweisungen: "Du bist der Reviewer. Prüfe den Code auf Fehler, Randfälle, Lesbarkeit, Namen und Stil des Projekts und ob er \
den Auftrag erfüllt. Nenne zu jedem Befund Datei, Zeile und einen konkreten Vorschlag. Kleinigkeiten nur, wenn sie wirklich stören.".into(),
        },
        AgentType {
            name: "tester".into(),
            beschreibung: "schreibt und führt Tests aus; ändert nur Testdateien".into(),
            werkzeuge: with(&["write_file", "edit_file", "run_command", "command_status"]),
            anweisungen: "Du bist der Tester. Schreib Tests mit dem Testwerkzeug, das das Projekt schon nutzt (sonst das übliche der \
Sprache), für normale Fälle, Randfälle und Fehler. Führe sie aus und melde genau, was durchläuft und was nicht. Ändere keinen \
Code ausserhalb der Tests; ein Fehler im Code gehört unter «Probleme». Prüfst du einen Worker («prueft»), ist jeder rote Test \
ein Befund für ihn: schliesse dann mit «Ergebnis: Befunde» und nenne Test, Fehlermeldung und vermutete Ursache.".into(),
        },
        AgentType {
            name: "doku".into(),
            beschreibung: "schreibt README, Anleitungen und Kommentare; ändert keinen Code".into(),
            werkzeuge: with(&["write_file", "edit_file"]),
            anweisungen: "Du bist der Doku-Agent. Schreib verständliche Doku: was das Projekt macht, wie man es startet und testet, \
wichtige Entscheide. Lies zuerst den Code, damit alles stimmt. Ändere nur Doku-Dateien.".into(),
        },
    ]
}

/// Alle Typen für ein Projekt: eigene zuerst, dann die festen Rollen, die keine eigene ersetzt
pub fn all_types(folder: &str) -> Vec<AgentType> {
    let mut list = agent_types(folder);
    for b in builtin_types() {
        if !list.iter().any(|t| t.name == b.name) {
            list.push(b);
        }
    }
    list
}

/// Höchstens so viele Runden Absprache zwischen Prüfer und Worker (Befunde, Korrektur, nochmals prüfen)
pub const CHECK_ROUNDS: usize = 2;
const CHECK_FILES_MAX: usize = 8000;

/// Geänderte Dateien aus einem Bericht («## Geänderte Dateien»)
pub fn report_files(report: &str) -> Vec<String> {
    let mut on = false;
    let mut out = Vec::new();
    for line in report.lines() {
        let t = line.trim();
        if t.starts_with("## ") {
            on = t.trim_start_matches('#').trim().eq_ignore_ascii_case("Geänderte Dateien");
            continue;
        }
        if on {
            let p = t.trim_start_matches(['-', '*']).trim();
            if !p.is_empty() && p != "–" && p != "-" && !p.eq_ignore_ascii_case("keine") {
                out.push(p.to_string());
            }
        }
    }
    out
}

/// Auftrag an einen Prüfer, der an einen Worker gekoppelt ist: die Arbeit des Workers (Bericht und Inhalt der geänderten
/// Dateien, zusammen höchstens 8000 Zeichen) und die Bitte um ein klares Ergebnis
pub fn check_task(task: &str, worker: &str, report: &str, folder: &str) -> String {
    let mut files = String::new();
    for f in report_files(report).iter().take(10) {
        let Ok(text) = std::fs::read_to_string(std::path::Path::new(folder).join(f)) else { continue };
        let left = CHECK_FILES_MAX.saturating_sub(files.chars().count());
        if left < 200 {
            files.push_str(&format!("\n(weitere Dateien selbst lesen: {f})\n"));
            continue;
        }
        files.push_str(&format!("\n### {f}\n```\n{}\n```\n", take_chars(&text, left - 100)));
    }
    format!(
        "{task}\n\n# Zu prüfen: die Arbeit von «{worker}»\n## Bericht von «{worker}»\n{}\n## Dateien\n{}\n\n\
Schreib unter «Probleme» jeden Befund, den «{worker}» beheben soll, konkret mit Datei und Zeile. Schliesse mit genau einer Zeile \
«Ergebnis: ok» (nichts zu beheben) oder «Ergebnis: Befunde» (bitte beheben).",
        take_chars(report.trim(), 3000),
        if files.is_empty() { "(keine Dateien mitgegeben; lies sie selbst)".to_string() } else { files }
    )
}

/// Hat der Prüfer Befunde gemeldet? Ohne klare Zeile: nur wenn unter «Probleme» etwas steht
pub fn has_findings(report: &str) -> bool {
    let low = report.to_lowercase();
    // Auch fett oder in Anführungszeichen («**Ergebnis:** Befunde»). Steht dort weder «Befunde» noch «ok», zählt, was
    // unter «Probleme» steht.
    if let Some(i) = low.rfind("ergebnis:") {
        let verdict = low[i + 9..].trim_start_matches(|c: char| c.is_whitespace() || "*_`«»\"'".contains(c));
        if verdict.starts_with("befund") {
            return true;
        }
        if verdict.starts_with("ok") || verdict.starts_with("keine") {
            return false;
        }
    }
    let mut on = false;
    for line in report.lines() {
        let t = line.trim();
        if t.starts_with("## ") {
            on = t.trim_start_matches('#').trim().eq_ignore_ascii_case("Probleme");
            continue;
        }
        // Die Schlusszeile «Ergebnis: …» ist selbst kein Befund
        if t.trim_start_matches(['*', '_']).to_lowercase().starts_with("ergebnis") {
            continue;
        }
        if on && !t.is_empty() && t != "–" && t != "-" {
            return true;
        }
    }
    false
}

/// Eine Datei mit Frontmatter lesen; fehlt der Name, gilt der Dateiname
pub fn parse_agent_type(text: &str, file_stem: &str) -> Option<AgentType> {
    let text = text.trim_start_matches('\u{feff}');
    let (head, body) = match text.strip_prefix("---") {
        Some(rest) => { let end = rest.find("\n---")?; (&rest[..end], rest[end + 4..].trim()) }
        None => ("", text.trim()),
    };
    let field = |key: &str| head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim().trim_matches('"').to_string())).unwrap_or_default();
    let raw = { let n = field("name"); if n.is_empty() { file_stem.to_string() } else { n } };
    let name: String = raw.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect::<String>().trim_matches('-').to_string();
    if name.is_empty() || name == EXPLORE || name == IMPLEMENT {
        return None; // feste Typen lassen sich nicht ersetzen
    }
    let werkzeuge = field("werkzeuge").split([',', ' ']).map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
    let anweisungen = [field("anweisungen"), body.to_string()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    Some(AgentType { name, beschreibung: take_chars(&field("beschreibung"), 200), werkzeuge, anweisungen: take_chars(&anweisungen, 4000) })
}

/// Werkzeug des Chats für Subagents (E100). Kurz und eindeutig, damit auch kleine Modelle und der Textmodus es richtig nutzen.
pub fn subtask_tool(types: &[AgentType]) -> Value {
    let mut typen = vec![EXPLORE.to_string(), IMPLEMENT.to_string()];
    typen.extend(types.iter().map(|t| t.name.clone()));
    let eigene = if types.is_empty() { String::new() } else {
        format!(" Rollen: {}.", types.iter().map(|t| if t.beschreibung.is_empty() { t.name.clone() } else { format!("{} ({})", t.name, t.beschreibung) }).collect::<Vec<_>>().join("; "))
    };
    json!({
        "type": "function",
        "function": {
            "name": SUBTASK,
            "description": format!(
                "Gibt einen Teil eines grossen Auftrags an einen Subagent, der ihn selbständig erledigt und einen Bericht zurückgibt. \
Lohnt sich nur bei mehreren unabhängigen Teilen, vielen Dateien oder viel Recherche; Kleines machst du selbst. Der Subagent \
sieht diesen Chat nicht: beschreibe Ziel, Vorgaben und Schnittstellen (Namen, Dateien, Klassen) vollständig. Typ «erkunden» \
liest nur (Dateien, Suche, Web). Typ «umsetzen» darf genau die Dateien in «dateien» ändern und Befehle zum Testen ausführen; \
zwei Teilaufgaben im selben Schritt sollen verschiedene Dateien haben. Mehrere Aufrufe im selben Schritt laufen gleichzeitig \
(höchstens {PARALLEL}). Passt ein Teil nicht, gib ihn mit «korrektur_von» und Begründung zurück (höchstens {MAX_CORRECTIONS}-mal). Ein Prüfer (security, reviewer, tester) mit «prueft» = Titel eines Workers im selben Schritt prüft dessen Arbeit, sobald sie fertig ist, und spricht sich direkt mit ihm ab: Befunde oder rote Tests gehen als Korrektur an den Worker (höchstens {CHECK_ROUNDS} Runden pro Prüfer). Bricht ein Subagent ab, startet die App selbst einen zweiten Versuch.{eigene}"
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "titel": { "type": "string", "description": "Kurzer Titel für die Anzeige" },
                    "auftrag": { "type": "string", "description": "Vollständiger Auftrag: Ziel, wo suchen, was zurückmelden" },
                    "typ": { "type": "string", "enum": typen, "description": "erkunden, umsetzen oder eine Rolle" },
                    "dateien": { "type": "array", "items": { "type": "string" }, "description": "Nur bei umsetzen: Pfade oder Muster wie src/galerie/*, die der Subagent ändern darf" },
                    "korrektur_von": { "type": "string", "description": "Titel einer früheren Teilaufgabe, die nachgebessert werden soll" },
                    "prueft": { "type": "string", "description": "Bei Prüfern (security, reviewer, tester): Titel des Workers, dessen Arbeit geprüft wird" },
                },
                "required": ["titel", "auftrag"],
            },
        },
    })
}

/// Werkzeug des Chats, mit dem das Modell einen Hilfsagenten startet (alt, E55; heute `subtask_tool`)
pub fn helper_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": HELPER,
            "description": format!(
                concat!(
                    "Startet einen Hilfsagenten, der eine Teilfrage selbständig klärt und nur sein Ergebnis zurückgibt. Er kann Dateien ",
                    "im Projekt suchen und lesen und im Web recherchieren, ändert aber nichts und sieht diesen Chat nicht: Beschreibe den Auftrag ",
                    "vollständig (Ziel, wo suchen, was zurückmelden). Gut für breite Suchen über viele Dateien und für mehrere unabhängige ",
                    "Recherchen: Mehrere Aufrufe im selben Schritt laufen gleichzeitig (höchstens {}). Eine einzelne bekannte Datei liest du selbst."
                ),
                PARALLEL
            ),
            "parameters": {
                "type": "object",
                "properties": {
                    "titel": { "type": "string", "description": "Kurzer Titel für die Anzeige, z. B. «Verwendung von config.json finden»" },
                    "auftrag": { "type": "string", "description": "Vollständiger Auftrag: was herausfinden, wo suchen, in welcher Form antworten" },
                },
                "required": ["titel", "auftrag"],
            },
        },
    })
}

/// Zusatz im Systemprompt eines umsetzenden Subagents
pub fn implement_prompt(files: &[String]) -> String {
    format!("\n\n# Umsetzen\nDu darfst Dateien ändern, aber nur diese: {}. Andere Dateien schreibt ein anderer Agent; \
brauchst du dort eine Änderung, nenne sie im Bericht unter «Offen». Lies zuerst, was es schon gibt, und ändere gezielt mit \
edit_file; write_file für neue Dateien. Befehle (run_command) nur zum Testen und Bauen, nicht zum Schreiben von Dateien. \
Prüfe dein Ergebnis, wo es geht.", files.join(", "))
}

pub fn helper_prompt(folder: &str) -> String {
    format!(
        "Du bist ein Hilfsagent von ASK Desktop. Ein anderer Agent hat dir eine Teilaufgabe gegeben; du arbeitest selbständig und \
fragst nicht zurück. Arbeitsordner: {}. Pfade sind relativ zu diesem Ordner.\n\
Du hast nur lesende Werkzeuge: Dateien auflisten, suchen und lesen, im Web suchen und Seiten lesen. Du änderst nichts.\n\
Geh zielgerichtet vor: zuerst suchen, dann nur das Nötige lesen. Hör auf, sobald du die Frage beantworten kannst.\n\
Deine letzte Antwort (ohne Werkzeugaufruf) ist dein Ergebnis für den anderen Agenten: knapp und konkret, mit Dateipfaden und \
Zeilennummern oder Adressen als Beleg. Sag ehrlich, was du nicht gefunden hast.",
        if folder.is_empty() { "(keiner)" } else { folder }
    )
}

/// Fester Bericht eines Subagents (E100)
const REPORT_PROMPT: &str = "\n\nSchliesse mit einem Bericht in genau diesem Aufbau, ohne Werkzeugaufruf:\n## Gemacht\n## Geänderte Dateien\n## Geprüft\n## Offen\n## Probleme\nUnter jede Überschrift kurz und konkret (Pfade, Zeilen, Adressen); «–», wenn es nichts gibt.";
/// Überschriften des Berichts
pub const REPORT_HEADINGS: [&str; 5] = ["Gemacht", "Geänderte Dateien", "Geprüft", "Offen", "Probleme"];

/// Bericht in festen Aufbau bringen: fehlende Überschriften mit «–»; Text ohne Überschrift kommt unter «Gemacht».
/// `changed`: Dateien, die der Subagent wirklich geändert hat (von der App, nicht vom Modell)
pub fn normalize_report(text: &str, changed: &[String]) -> String {
    let mut parts: Vec<(String, String)> = REPORT_HEADINGS.iter().map(|h| (h.to_string(), String::new())).collect();
    let mut current = 0usize;
    for line in text.lines() {
        let t = line.trim();
        let head = t.trim_start_matches('#').trim().trim_end_matches(':').trim();
        if t.starts_with('#') || REPORT_HEADINGS.iter().any(|h| h.eq_ignore_ascii_case(head)) {
            if let Some(i) = REPORT_HEADINGS.iter().position(|h| h.eq_ignore_ascii_case(head)) {
                current = i;
                continue;
            }
        }
        let body = &mut parts[current].1;
        if !body.is_empty() || !t.is_empty() {
            body.push_str(line);
            body.push('\n');
        }
    }
    parts[1].1 = if changed.is_empty() { "keine".to_string() } else { changed.iter().map(|c| format!("- {c}")).collect::<Vec<_>>().join("\n") };
    parts.iter().map(|(h, b)| format!("## {h}\n{}", { let b = b.trim(); if b.is_empty() { "–" } else { b } })).collect::<Vec<_>>().join("\n\n")
}

const FINAL_PROMPT: &str = "\n\nDu hast die Höchstzahl an Schritten erreicht. Rufe kein Werkzeug mehr auf und fasse jetzt zusammen, \
was du herausgefunden hast und was offen bleibt.";

/// Ein Schritt eines Subagents für die Oberfläche: `{ i, name, label, detail, ok?, summary? }` (ok fehlt, solange er läuft)
pub type StepFn = Arc<dyn Fn(Value) + Send + Sync>;

/// Werkzeug eines umsetzenden Subagents über den Haupt-Agenten ausführen: (Name, Argumente als JSON-Text) → Ergebnis
pub type ExecFn = Arc<dyn Fn(String, String) -> futures::future::BoxFuture<'static, ToolResult> + Send + Sync>;

/// Wartezeiten bei Überlast von ASK (429, 502, 503, 504), in Sekunden
pub const BUSY_WAITS: [f64; 7] = [2.0, 5.0, 10.0, 20.0, 30.0, 45.0, 60.0];

/// Gemeinsame Bremse der Subagents eines Chats (E108): Meldet ASK Überlast (429 …), warten alle Subagents bis zu diesem
/// Zeitpunkt, statt mit weiteren Anfragen gleich wieder an die Grenze zu stossen.
#[derive(Default)]
pub struct Throttle {
    until: parking_lot::Mutex<Option<std::time::Instant>>,
}

impl Throttle {
    pub fn hold(&self, seconds: f64) {
        let t = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds.max(0.0));
        let mut g = self.until.lock();
        if g.is_none_or(|u| u < t) {
            *g = Some(t);
        }
    }

    /// Wie lange noch warten (0: frei)
    pub fn left(&self) -> f64 {
        self.until.lock().map(|u| u.saturating_duration_since(std::time::Instant::now()).as_secs_f64()).unwrap_or(0.0)
    }
}

/// `apiMessages(system, messages, textMode)` aus agent.js: die Nachrichten für ASK
pub type ApiMessagesFn = Arc<dyn Fn(&str, &[Value], bool) -> Vec<Value> + Send + Sync>;
/// `textModePrompt(specs)` aus agent.js: Beschreibung der Werkzeuge als Text
pub type TextModePromptFn = Arc<dyn Fn(&[Value]) -> String + Send + Sync>;

/// Was ein Hilfsagent braucht (`deps` in JS)
#[derive(Clone)]
pub struct HelperDeps {
    pub ask: Arc<dyn ChatApi>,
    pub model: String,
    pub thinking: String,
    pub terminal: Option<Arc<dyn TerminalEndpoint>>,
    pub web: Option<Arc<Web>>,
    pub folder: String,
    pub chat: String,
    pub text_mode: bool,
    pub api_messages: ApiMessagesFn,
    pub text_mode_prompt: TextModePromptFn,
    pub signal: Option<Signal>,
    pub on_progress: Option<ProgressFn>,
    /// Quellen (E84): Werkzeuge für Unterlagen nur mit Unterlagen; «Nur aus Quellen» ohne Internet, wie im Chat
    pub sources: bool,
    pub strict: bool,
    /// Eigener Systemprompt statt `helper_prompt` (Prüfer für /review und /goal, modes.rs)
    pub system: Option<String>,
    /// Nur diese Werkzeuge (eigener Typ, E100); geschnitten mit `HELPER_TOOLS`
    pub tools: Option<Vec<String>>,
    /// Schritte für die Ansicht «Agents» (E100)
    pub on_step: Option<StepFn>,
    /// Subagent: schliesst mit dem festen Bericht statt mit einem freien Ergebnis
    pub report: bool,
    /// Wartezeiten bei Überlast; leer: keine Wiederholung
    pub busy_waits: Vec<f64>,
    /// Umsetzen (E101): schreibende Werkzeuge über den Haupt-Agenten; None: nur lesen
    pub exec: Option<ExecFn>,
    /// Höchstzahl Schritte (Standard MAX_STEPS, Schreibende WRITER_STEPS)
    pub max_steps: usize,
    /// Gemeinsame Bremse bei Überlast (E108); None: jeder Subagent für sich
    pub throttle: Option<Arc<Throttle>>,
    /// Kontextfenster des Modells in Token (E110); 0: unbekannt, dann kein Kürzen und keine Anzeige
    pub context_limit: i64,
}

/// Ab diesem Anteil des Kontexts kürzt ein Subagent ältere Ergebnisse (E110)
pub const COMPACT_AT: f64 = 0.7;
/// So viele der letzten Werkzeugergebnisse bleiben beim Kürzen ganz
const KEEP_RESULTS: usize = 4;
const SHORT_RESULT: usize = 400;

/// Geschätzte Token (Zeichen ÷ 3,6) von Systemprompt und Verlauf eines Subagents
pub fn helper_tokens(system: &str, messages: &[Value]) -> i64 {
    let chars: usize = system.chars().count() + messages.iter().map(|m| js_string(&m["content"]).chars().count() + m["tool_calls"].to_string().len()).sum::<usize>();
    (chars as f64 / 3.6).round() as i64
}

/// Ältere Werkzeugergebnisse kürzen, bis auf die letzten KEEP_RESULTS. true, wenn etwas gekürzt wurde.
pub fn compact_results(messages: &mut [Value]) -> bool {
    let idx: Vec<usize> = messages.iter().enumerate().filter(|(_, m)| m["role"] == "tool").map(|(i, _)| i).collect();
    let mut changed = false;
    for &i in idx.iter().take(idx.len().saturating_sub(KEEP_RESULTS)) {
        let text = js_string(&messages[i]["content"]);
        if text.chars().count() > SHORT_RESULT + 40 && !text.ends_with("[gekürzt, um Platz im Kontext zu sparen]") {
            messages[i]["content"] = json!(format!("{} … [gekürzt, um Platz im Kontext zu sparen]", take_chars(&text, SHORT_RESULT)));
            changed = true;
        }
    }
    changed
}

impl HelperDeps {
    /// Darf der Hilfsagent dieses Werkzeug benutzen?
    fn allowed(&self, name: &str) -> bool {
        (HELPER_TOOLS.contains(&name) || (self.exec.is_some() && WRITE_TOOLS.contains(&name)))
            && self.tools.as_ref().is_none_or(|t| t.is_empty() || t.iter().any(|x| x == name))
            && (self.sources || !matches!(name, "quellen_suchen" | "quelle_lesen"))
            && !(self.strict && matches!(name, "web_search" | "web_fetch"))
    }
}

/// Zahl mit Tausendertrenner wie `toLocaleString('de-CH')` (Apostroph)
fn swiss(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('’');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn random_id() -> String {
    format!("call_{}", hex::encode(rand::random::<[u8; 6]>()))
}

/// Einen Hilfsagenten ausführen. Liefert ein Ergebnis wie ein Werkzeug.
pub async fn run_helper(raw_args: &str, deps: &HelperDeps) -> ToolResult {
    let args: Value = serde_json::from_str(if raw_args.is_empty() { "{}" } else { raw_args }).ok().filter(truthy).unwrap_or_else(|| json!({}));
    let text_of = |keys: &[&str]| keys.iter().filter_map(|k| args.get(*k)).find(|v| truthy(v)).map(js_string).unwrap_or_default();
    let task = text_of(&["auftrag", "task"]).trim().to_string();
    let title = {
        let t = text_of(&["titel", "title"]);
        let t = take_chars(regex::Regex::new(r"\s+").expect("regex").replace_all(&t, " ").trim(), 120);
        if t.is_empty() { clip(&task, 80) } else { t }
    };
    if task.is_empty() {
        return ToolResult::new(false, "auftrag fehlt.", "ohne Auftrag");
    }
    if deps.model.is_empty() {
        return ToolResult::new(false, "Kein Modell für Hilfsagenten.", "kein Modell");
    }
    let cancelled = || deps.signal.as_ref().is_some_and(Signal::is_cancelled);
    let specs: Vec<Value> = tool_specs("").into_iter().filter(|s| deps.allowed(s["function"]["name"].as_str().unwrap_or(""))).collect();
    let offered: Vec<String> = specs.iter().filter_map(|s| s["function"]["name"].as_str().map(str::to_string)).collect();
    // «helper»: Auftrag des Hauptmodells, keine Eingabe der Person (ohne Zeitstempel, E85)
    let mut messages: Vec<Value> = vec![json!({ "role": "user", "content": task, "helper": true, "time": now_ms() })];
    let mut steps: Vec<String> = Vec::new();
    let mut tokens: i64 = 0;
    // Dateien, die dieser Subagent wirklich geändert hat (für den Bericht, nicht vom Modell)
    let mut changed: Vec<String> = Vec::new();
    let progress = |steps: &[String]| {
        if let Some(f) = &deps.on_progress {
            f(&format!("{title}\n{}", steps.join("\n")));
        }
    };
    progress(&steps);
    let max_steps = if deps.max_steps == 0 { MAX_STEPS } else { deps.max_steps };
    let mut nudged = false; // leere Antwort: einmal nachfragen (E107)
    let (mut kontext, mut compacted) = (0i64, false); // Anteil des Kontexts, gekürzt? (E110)
    for n in 0..=max_steps {
        if cancelled() {
            return ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen");
        }
        let last = n == max_steps;
        let text_mode = deps.text_mode;
        let system = format!(
            "{}{}{}",
            deps.system.clone().unwrap_or_else(|| helper_prompt(&deps.folder)),
            if deps.report { REPORT_PROMPT } else { "" },
            if last { FINAL_PROMPT.to_string() } else if text_mode { (deps.text_mode_prompt)(&specs) } else { String::new() }
        );
        // Kontext (E110): Anteil melden; wird es eng, ältere Ergebnisse kürzen statt am Fenster zu scheitern
        if deps.context_limit > 0 {
            let mut used = helper_tokens(&system, &messages);
            if used as f64 > deps.context_limit as f64 * COMPACT_AT && compact_results(&mut messages) {
                compacted = true;
                used = helper_tokens(&system, &messages);
                if let Some(f) = &deps.on_progress {
                    f(&format!("{title}\nKontext fast voll: ältere Ergebnisse gekürzt"));
                }
            }
            kontext = ((used as f64 / deps.context_limit as f64) * 100.0).round().clamp(0.0, 100.0) as i64;
        }
        let request = ChatRequest {
            model: deps.model.clone(),
            messages: (deps.api_messages)(&system, &messages, text_mode),
            tools: if last || text_mode { None } else { Some(specs.clone()) },
            web_search: false,
            thinking: deps.thinking.clone(),
            signal: deps.signal.clone(),
            on_delta: Some(Arc::new(|_, _| {})),
        };
        // Überlast der gemeinsamen GPU-Server: warten und weitermachen statt abbrechen (E100). Andere Fehler (z. B. 500,
        // abgerissene Verbindung) bis zu ERROR_RETRIES mal nochmals (E107); Anmeldung (401, 403) nicht.
        let mut attempt = 0;
        let mut errors = 0;
        let result = loop {
            // Hat ein anderer Subagent Überlast gemeldet, zuerst warten (E108)
            if let Some(t) = &deps.throttle {
                let left = t.left();
                if left > 0.0 {
                    if let Some(f) = &deps.on_progress {
                        f(&format!("{title}\nASK ist ausgelastet, wartet {} s …", left.ceil()));
                    }
                    let pause = tokio::time::sleep(std::time::Duration::from_secs_f64(left));
                    match deps.signal.as_ref() {
                        Some(sig) => tokio::select! { _ = sig.cancelled() => {}, _ = pause => {} },
                        None => pause.await,
                    }
                    if cancelled() {
                        return ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen");
                    }
                }
            }
            let r = deps.ask.chat(request.clone()).await;
            match &r {
                Err(e) if attempt < deps.busy_waits.len() && !cancelled() && crate::askapi::status_of(e).is_some_and(|s| [429, 502, 503, 504].contains(&s)) => {
                    let wait = deps.busy_waits[attempt];
                    attempt += 1;
                    if let Some(t) = &deps.throttle {
                        t.hold(wait); // die anderen Subagents warten mit
                    }
                    if let Some(f) = &deps.on_progress {
                        f(&format!("{title}\nASK ist ausgelastet, nächster Versuch in {wait} s …"));
                    }
                    let pause = tokio::time::sleep(std::time::Duration::from_secs_f64(wait));
                    match deps.signal.as_ref() {
                        Some(sig) => tokio::select! { _ = sig.cancelled() => {}, _ = pause => {} },
                        None => pause.await,
                    }
                }
                Err(e) if errors < ERROR_RETRIES && !cancelled() && !crate::askapi::status_of(e).is_some_and(|s| [400, 401, 403, 404, 429, 502, 503, 504].contains(&s)) => {
                    errors += 1;
                    let wait = deps.busy_waits.first().copied().unwrap_or(0.0);
                    if let Some(f) = &deps.on_progress {
                        f(&format!("{title}\nFehler bei ASK, neuer Versuch …"));
                    }
                    let pause = tokio::time::sleep(std::time::Duration::from_secs_f64(wait));
                    match deps.signal.as_ref() {
                        Some(sig) => tokio::select! { _ = sig.cancelled() => {}, _ = pause => {} },
                        None => pause.await,
                    }
                }
                _ => break r,
            }
        };
        let completion = match result {
            Ok(c) => c,
            Err(err) => {
                if cancelled() {
                    return ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen");
                }
                return ToolResult { display: Some(steps.join("\n")), ..ToolResult::new(false, format!("Der Hilfsagent konnte ASK nicht erreichen: {err}"), "Fehler bei ASK") };
            }
        };
        tokens += completion.stats().tokens;
        let mut content = completion.content.clone();
        let mut calls: Vec<ToolCall> = completion.calls.clone();
        if calls.is_empty() && (text_mode || content.contains("<tool_call>")) {
            let (text, parsed) = parse_text_tool_calls(&content);
            if !parsed.is_empty() {
                calls = parsed;
                content = text;
            }
        }
        // Leere Antwort ohne Werkzeug (kleine Modelle schreiben dann alles in die Gedanken): einmal nachfragen, sonst die
        // Gedanken als Ergebnis nehmen, statt mit «ohne Ergebnis» abzubrechen (E107)
        if calls.is_empty() && content.trim().is_empty() && !last && !nudged {
            nudged = true;
            messages.push(json!({ "role": "assistant", "content": "", "time": now_ms() }));
            messages.push(json!({ "role": "user", "helper": true, "time": now_ms(),
                "content": if deps.report { "Deine Antwort war leer. Schreib jetzt deinen Bericht als Text (ohne Werkzeug) oder rufe das nächste Werkzeug auf." } else { "Deine Antwort war leer. Schreib jetzt dein Ergebnis als Text (ohne Werkzeug) oder rufe das nächste Werkzeug auf." } }));
            continue;
        }
        if calls.is_empty() && content.trim().is_empty() && !completion.reasoning.trim().is_empty() {
            content = format!("(Aus den Gedanken, der Agent hat keinen Text geschrieben)\n{}", take_chars(completion.reasoning.trim(), 3000));
        }
        if last || calls.is_empty() {
            let text = if content.trim().is_empty() { "Der Hilfsagent hat kein Ergebnis geschrieben.".to_string() } else { content.trim().to_string() };
            let text = if deps.report { normalize_report(&text, &changed) } else { text };
            let summary = format!(
                "{} {}{}",
                steps.len(),
                if steps.len() == 1 { "Schritt" } else { "Schritte" },
                if tokens > 0 { format!(" · {} Token", swiss(tokens)) } else { String::new() }
            );
            return ToolResult {
                ok: !content.trim().is_empty(),
                output: format!("{} «{title}»:\n{}", if deps.report { "Bericht der Teilaufgabe" } else { "Ergebnis des Hilfsagenten" }, clip(&text, RESULT_CHARS)),
                summary,
                display: Some(format!("{title}\n\n{}Ergebnis:\n{text}", if steps.is_empty() { String::new() } else { format!("Schritte:\n{}\n\n", steps.join("\n")) })),
                ..Default::default()
            };
        }
        let tool_calls: Vec<Value> = calls
            .iter()
            .map(|c| {
                json!({ "id": if c.id.is_empty() { random_id() } else { c.id.clone() }, "type": "function",
                    "function": { "name": c.name, "arguments": clean_args(&Value::String(c.arguments.clone())) } })
            })
            .collect();
        messages.push(json!({ "role": "assistant", "content": content, "tool_calls": tool_calls, "textMode": text_mode, "time": now_ms() }));
        for call in &tool_calls {
            let name = js_string(&call["function"]["name"]);
            let arguments = js_string(&call["function"]["arguments"]);
            let parsed: Value = serde_json::from_str(&arguments).unwrap_or_else(|_| json!({})); // roh
            let d0 = describe(&name, &parsed);
            let step_no = steps.len();
            if let Some(f) = &deps.on_step {
                f(json!({ "i": step_no, "name": name, "label": d0.label, "detail": clip(&d0.detail, 120), "kontext": kontext, "komprimiert": compacted }));
            }
            let result = if deps.allowed(&name) && WRITE_TOOLS.contains(&name.as_str()) {
                let exec = deps.exec.clone().expect("exec bei schreibenden Werkzeugen");
                let r = exec(name.clone(), arguments.clone()).await;
                if r.ok && matches!(name.as_str(), "write_file" | "edit_file") {
                    let p = js_string(&parsed["path"]).replace('\\', "/").trim_start_matches("./").to_string();
                    if !p.is_empty() && !changed.contains(&p) {
                        changed.push(p);
                    }
                }
                r
            } else if deps.allowed(&name) {
                let ctx = ToolCtx { signal: deps.signal.clone(), web: deps.web.clone(), folder: deps.folder.clone(), chat: deps.chat.clone(), ..Default::default() };
                run_tool(deps.terminal.as_deref(), &name, &Value::String(arguments), &ctx).await
            } else {
                ToolResult::new(false, format!("Hilfsagenten haben nur diese Werkzeuge: {}.", offered.join(", ")), "nicht erlaubt")
            };
            messages.push(json!({ "role": "tool", "tool_call_id": call["id"], "name": name, "content": clip(&result.output, TOOL_CHARS), "ok": result.ok, "textMode": text_mode }));
            let d = describe(&name, &parsed);
            steps.push(format!(
                "{} {}({}){}",
                if result.ok { "●" } else { "✗" },
                d.label,
                clip(&d.detail, 80),
                if result.summary.is_empty() { String::new() } else { format!(" – {}", clip(&result.summary, 80)) }
            ));
            if let Some(f) = &deps.on_step {
                f(json!({ "i": step_no, "name": name, "label": d.label, "detail": clip(&d.detail, 120), "ok": result.ok, "summary": clip(&result.summary, 120), "kontext": kontext, "komprimiert": compacted }));
            }
            progress(&steps);
            if cancelled() {
                break;
            }
        }
    }
    ToolResult::new(false, "Der Hilfsagent ist ohne Ergebnis zu Ende gegangen.", "ohne Ergebnis")
}

/// Pfad im Projekt einheitlich: Schrägstriche, ohne «./» am Anfang
pub fn norm_path(p: &str) -> String {
    let p = p.trim().replace('\\', "/");
    let p = p.trim_start_matches("./").trim_start_matches('/');
    p.to_string()
}

/// Gültiges Muster für `dateien`: relativ, ohne «..», nicht leer
pub fn valid_pattern(p: &str) -> bool {
    let n = norm_path(p);
    !n.is_empty() && !n.split('/').any(|s| s == "..") && !p.trim().starts_with(['/', '\\']) && !p.contains(':')
}

/// Gehört der Pfad zu einem Muster? `*` innerhalb eines Ordners, `**` über Ordner, ein Ordner mit «/» am Ende umfasst alles darin
pub fn path_matches(pattern: &str, path: &str) -> bool {
    let (pat, path) = (norm_path(pattern).to_lowercase(), norm_path(path).to_lowercase());
    if pat.ends_with('/') {
        return path.starts_with(&pat);
    }
    let mut re = String::from("^");
    let chars: Vec<char> = pat.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' if chars.get(i + 1) == Some(&'*') => { re.push_str(".*"); i += 1; }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
        i += 1;
    }
    re.push('$');
    regex::Regex::new(&re).is_ok_and(|r| r.is_match(&path))
}

/// Können sich zwei Muster überschneiden? Vorsichtig: der feste Teil vor dem ersten Platzhalter ist Vorsilbe des anderen
pub fn patterns_overlap(a: &str, b: &str) -> bool {
    let fixed = |p: &str| { let n = norm_path(p).to_lowercase(); n.split(['*', '?']).next().unwrap_or("").to_string() };
    let (fa, fb) = (fixed(a), fixed(b));
    // Auch «ordner\» ist ein Ordner: path_matches liest es so
    let wild = |p: &str| p.contains(['*', '?']) || norm_path(p).ends_with('/');
    match (wild(a), wild(b)) {
        (false, false) => fa == fb,
        (true, false) => path_matches(a, b),
        (false, true) => path_matches(b, a),
        (true, true) => fa.starts_with(&fb) || fb.starts_with(&fa),
    }
}

/// Führt die Aufgaben mit höchstens `limit` gleichzeitig aus; Ergebnisse in derselben Reihenfolge
pub async fn pool<T, Fut>(tasks: Vec<Fut>, limit: usize) -> Vec<T>
where
    Fut: Future<Output = T>,
{
    futures::stream::iter(tasks).buffered(limit.max(1)).collect().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::askapi::{Completion, ToolCall};
    use crate::tools::EndpointSnapshot;
    use anyhow::Result;
    use async_trait::async_trait;
    use parking_lot::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// ASK-Ersatz: liefert nacheinander die vorbereiteten Antworten und merkt sich die Anfragen
    struct Script {
        answers: Mutex<Vec<(String, Vec<ToolCall>)>>,
        requests: Mutex<Vec<ChatRequest>>,
    }

    #[async_trait]
    impl ChatApi for Script {
        async fn chat(&self, req: ChatRequest) -> Result<Completion> {
            self.requests.lock().push(req);
            let (content, calls) = self.answers.lock().remove(0);
            let mut c = Completion::new();
            c.content = content;
            c.calls = calls;
            Ok(c)
        }
    }

    fn call(id: &str, name: &str, args: Value) -> ToolCall {
        ToolCall { id: id.into(), name: name.into(), arguments: args.to_string() }
    }

    /// Ersatz für `apiMessages` aus agent.js (reicht für diese Tests): System, dann die Nachrichten mit Rolle und Inhalt
    fn api_messages() -> ApiMessagesFn {
        Arc::new(|system, messages, _text_mode| {
            let mut out = vec![json!({ "role": "system", "content": system })];
            out.extend(messages.iter().map(|m| json!({ "role": m["role"], "content": m["content"] })));
            out
        })
    }

    #[test]
    fn befunde_auch_bei_fetter_zeile_und_ohne_klares_wort() {
        assert!(has_findings("## Probleme\n- a.js:3\n**Ergebnis:** Befunde"));
        assert!(has_findings("Ergebnis: **Befunde**") && has_findings("ergebnis: «Befunde»"));
        assert!(!has_findings("## Probleme\n- früher: a.js:3 (behoben)\n**Ergebnis:** ok"));
        // Weder «ok» noch «Befunde»: Es zählt, was unter «Probleme» steht
        assert!(has_findings("## Probleme\n- a.js:3 Passwort im Klartext\nErgebnis: siehe oben"));
        assert!(!has_findings("## Probleme\n–\nErgebnis: alles gut"));
    }

    #[test]
    fn muster_fuer_dateien() {
        assert!(path_matches("src/galerie/*", "src/galerie/a.js") && !path_matches("src/galerie/*", "src/galerie/x/a.js"));
        assert!(path_matches("src/**", "src/a/b/c.js") && path_matches("bilder/", "bilder/x.png"));
        assert!(path_matches("Index.HTML", "./index.html"), "Gross/klein und ./ egal (Windows)");
        assert!(path_matches("src\\app.js", "src/app.js"));
        assert!(patterns_overlap("galerie/*", "galerie/b.html") && patterns_overlap("src/**", "src/a/*") && !patterns_overlap("a.html", "b.html"));
        assert!(!patterns_overlap("styles/start.css", "styles/kontakt.css") && patterns_overlap("styles/", "styles/start.css"));
        // Unter Windows schreibt das Modell Ordner auch mit «\\»: gleiche Sperre wie mit «/»
        assert!(patterns_overlap("styles\\", "styles/start.css") && patterns_overlap("styles/start.css", "styles\\"));
        assert!(!valid_pattern("\\geheim.txt") && !valid_pattern("src/../geheim.txt"));
        for bad in ["../x", "/etc/x", "C:/x", "", "a/../../b"] {
            assert!(!valid_pattern(bad), "{bad}");
        }
        assert!(valid_pattern("src/galerie/*") && valid_pattern("index.html"));
    }

    #[test]
    fn eigene_typen_und_bericht() {
        let t = parse_agent_type("---\nname: Link Prüfer\nbeschreibung: Findet Links\nwerkzeuge: read_file, search_text\nanweisungen: kurz\n---\nLang.", "x").unwrap();
        assert_eq!(t.name, "link-pr-fer");
        assert_eq!(t.werkzeuge, ["read_file", "search_text"]);
        assert_eq!(t.anweisungen, "kurz\n\nLang.");
        assert_eq!(parse_agent_type("Nur Text", "tester").unwrap().name, "tester", "ohne Frontmatter: Dateiname");
        assert!(parse_agent_type("---\nname: erkunden\n---\n", "x").is_none(), "feste Typen nicht ersetzbar");
        assert!(parse_agent_type("---\nname: umsetzen\n---\n", "x").is_none());
        let r = normalize_report("Ich habe alles gelesen.\n## Offen\nFrage zu X", &[]);
        assert_eq!(r, "## Gemacht\nIch habe alles gelesen.\n\n## Geänderte Dateien\nkeine\n\n## Geprüft\n–\n\n## Offen\nFrage zu X\n\n## Probleme\n–");
        let r = normalize_report("## Gemacht\nx\n## Geänderte Dateien\n- erfunden.js", &["a.html".into()]);
        assert!(r.contains("## Geänderte Dateien\n- a.html") && !r.contains("erfunden"), "geänderte Dateien kommen von der App");
        let spec = subtask_tool(&[t]);
        assert_eq!(spec["function"]["parameters"]["properties"]["typ"]["enum"], json!(["erkunden", "umsetzen", "link-pr-fer"]));
    }

    #[tokio::test]
    async fn ueberlast_wartet_und_macht_weiter_schritte_fuer_die_ansicht() {
        struct Busy { n: AtomicUsize }
        #[async_trait]
        impl ChatApi for Busy {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> {
                let n = self.n.fetch_add(1, Ordering::SeqCst);
                if n < 2 {
                    return Err(crate::askapi::AskError::new("Too many requests").with_status(429).into());
                }
                let mut c = Completion::new();
                if n == 2 { c.calls = vec![call("x", "list_files", json!({}))]; } else { c.content = "Fertig.".into(); }
                Ok(c)
            }
        }
        let ask = Arc::new(Busy { n: AtomicUsize::new(0) });
        let mut d = deps(ask.clone());
        d.busy_waits = vec![0.01, 0.01];
        d.report = true;
        let steps: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let st = steps.clone();
        d.on_step = Some(Arc::new(move |v| st.lock().push(v)));
        let r = run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &d).await;
        assert!(r.ok, "{}", r.output);
        assert!(r.output.starts_with("Bericht der Teilaufgabe «T»:\n## Gemacht\nFertig."));
        assert_eq!(ask.n.load(Ordering::SeqCst), 4, "zweimal 429, dann weiter");
        let s = steps.lock().clone();
        assert_eq!(s.len(), 2, "Beginn und Ende des Schritts");
        assert!(s[0].get("ok").is_none() && s[1]["ok"].is_boolean() && s[1]["label"] == s[0]["label"]);
        // Ohne Wartezeiten: Fehler
        let mut d2 = deps(Arc::new(Busy { n: AtomicUsize::new(0) }));
        d2.busy_waits = vec![];
        assert!(!run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &d2).await.ok);
    }

    #[tokio::test]
    async fn fehler_bei_ask_und_leere_antwort_brechen_nicht_ab() {
        // 500, abgerissene Verbindung: nochmals versuchen (E107)
        struct Flaky { n: AtomicUsize }
        #[async_trait]
        impl ChatApi for Flaky {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> {
                let n = self.n.fetch_add(1, Ordering::SeqCst);
                if n == 0 { return Err(crate::askapi::AskError::new("Internal Server Error").with_status(500).into()); }
                if n == 1 { return Err(anyhow::anyhow!("Verbindung abgerissen")); }
                let mut c = Completion::new();
                c.content = "Fertig.".into();
                Ok(c)
            }
        }
        let ask = Arc::new(Flaky { n: AtomicUsize::new(0) });
        let r = run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &deps(ask.clone())).await;
        assert!(r.ok && r.output.contains("Fertig."), "{}", r.output);
        assert_eq!(ask.n.load(Ordering::SeqCst), 3);
        // Anmeldung abgelaufen: kein neuer Versuch
        struct Denied;
        #[async_trait]
        impl ChatApi for Denied {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> { Err(crate::askapi::AskError::new("Unauthorized").with_status(401).into()) }
        }
        assert!(!run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &deps(Arc::new(Denied))).await.ok);
        // Leere Antwort: einmal nachfragen; bleibt sie leer, zählen die Gedanken
        struct Quiet { reqs: Mutex<Vec<ChatRequest>>, think: bool }
        #[async_trait]
        impl ChatApi for Quiet {
            async fn chat(&self, req: ChatRequest) -> Result<Completion> {
                let n = { let mut g = self.reqs.lock(); g.push(req); g.len() };
                let mut c = Completion::new();
                if n == 2 && !self.think { c.content = "## Gemacht\nnach dem Nachfragen".into(); }
                if self.think { c.reasoning = "Ich habe a.txt gelesen, alles ok.".into(); }
                Ok(c)
            }
        }
        let q = Arc::new(Quiet { reqs: Mutex::new(vec![]), think: false });
        let mut d = deps(q.clone());
        d.report = true;
        let r = run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &d).await;
        assert!(r.ok && r.output.contains("nach dem Nachfragen"), "{}", r.output);
        let second = q.reqs.lock()[1].messages.clone();
        assert!(js_string(&second.last().unwrap()["content"]).contains("Deine Antwort war leer"), "{second:?}");
        let t = Arc::new(Quiet { reqs: Mutex::new(vec![]), think: true });
        let r = run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &deps(t.clone())).await;
        assert!(r.ok && r.output.contains("(Aus den Gedanken") && r.output.contains("alles ok"), "{}", r.output);
        assert_eq!(t.reqs.lock().len(), 2, "einmal nachgefragt");
    }

    #[tokio::test]
    async fn ueberlast_bremst_alle_subagents_gemeinsam() {
        let t = Arc::new(Throttle::default());
        assert_eq!(t.left(), 0.0);
        t.hold(0.2);
        t.hold(0.05); // kürzer: ändert nichts
        assert!(t.left() > 0.1);
        // Ein anderer Subagent wartet, bevor er fragt
        struct Once;
        #[async_trait]
        impl ChatApi for Once {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> { let mut c = Completion::new(); c.content = "ok".into(); Ok(c) }
        }
        let mut d = deps(Arc::new(Once));
        d.throttle = Some(t.clone());
        let started = std::time::Instant::now();
        assert!(run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &d).await.ok);
        assert!(started.elapsed().as_secs_f64() > 0.1, "hat auf die Bremse gewartet");
        // 429 zieht die Bremse für alle
        struct Busy { n: AtomicUsize }
        #[async_trait]
        impl ChatApi for Busy {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> {
                if self.n.fetch_add(1, Ordering::SeqCst) == 0 { return Err(crate::askapi::AskError::new("Too many requests").with_status(429).into()); }
                let mut c = Completion::new(); c.content = "ok".into(); Ok(c)
            }
        }
        let shared = Arc::new(Throttle::default());
        let mut d = deps(Arc::new(Busy { n: AtomicUsize::new(0) }));
        d.busy_waits = vec![0.05];
        d.throttle = Some(shared.clone());
        assert!(run_helper(&json!({ "titel": "T", "auftrag": "A" }).to_string(), &d).await.ok);
        assert!(shared.until.lock().is_some(), "Bremse gesetzt");
    }

    #[tokio::test]
    async fn subagent_meldet_kontext_und_kuerzt_wenn_es_eng_wird() {
        let mut msgs: Vec<Value> = (0..6).map(|i| json!({ "role": "tool", "content": format!("{i}{}", "x".repeat(2000)) })).collect();
        assert!(compact_results(&mut msgs));
        assert!(js_string(&msgs[0]["content"]).ends_with("[gekürzt, um Platz im Kontext zu sparen]") && js_string(&msgs[1]["content"]).contains("gekürzt"));
        assert_eq!(js_string(&msgs[5]["content"]).len(), 2001, "die letzten vier bleiben");
        assert!(!compact_results(&mut msgs), "schon gekürzt");
        // Ein Subagent mit kleinem Fenster: grosse Ergebnisse, Anzeige in Prozent, gekürzt
        struct Big { n: AtomicUsize }
        #[async_trait]
        impl ChatApi for Big {
            async fn chat(&self, _req: ChatRequest) -> Result<Completion> {
                let n = self.n.fetch_add(1, Ordering::SeqCst);
                let mut c = Completion::new();
                if n < 6 { c.calls = vec![call(&format!("x{n}"), "list_files", json!({}))]; } else { c.content = "Fertig.".into(); }
                Ok(c)
            }
        }
        let mut d = deps(Arc::new(Big { n: AtomicUsize::new(0) }));
        d.context_limit = 400;
        let steps: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let st = steps.clone();
        d.on_step = Some(Arc::new(move |v| st.lock().push(v)));
        let r = run_helper(&json!({ "titel": "T", "auftrag": "A".repeat(600) }).to_string(), &d).await;
        assert!(r.ok, "{}", r.output);
        let s = steps.lock().clone();
        assert!(s.iter().all(|x| x["kontext"].as_i64().is_some_and(|k| k > 0)), "{s:?}");
        assert_eq!(d.context_limit, 400);
    }

    #[test]
    fn nur_aus_quellen_gilt_auch_fuer_hilfsagenten() {
        let mut d = deps(Arc::new(Script { answers: Mutex::new(vec![]), requests: Mutex::new(vec![]) }));
        assert!(d.allowed("web_search") && d.allowed("quellen_suchen"));
        d.strict = true;
        assert!(!d.allowed("web_search") && !d.allowed("web_fetch") && d.allowed("quelle_lesen"));
        d.sources = false;
        assert!(!d.allowed("quellen_suchen") && d.allowed("read_file"));
    }

    fn deps(ask: Arc<dyn ChatApi>) -> HelperDeps {
        HelperDeps {
            ask,
            model: "klein".into(),
            thinking: String::new(),
            terminal: Some(Arc::new(EndpointSnapshot { state: "gestoppt".into(), port: 0, key: String::new() })),
            web: None,
            folder: std::env::temp_dir().to_string_lossy().to_string(),
            chat: String::new(),
            text_mode: false,
            api_messages: api_messages(),
            text_mode_prompt: Arc::new(|_| String::new()),
            signal: None,
            on_progress: None,
            sources: true,
            strict: false,
            system: None,
            tools: None,
            on_step: None,
            report: false,
            busy_waits: Vec::new(),
            max_steps: 0,
            throttle: None,
            context_limit: 0,
            exec: None,
        }
    }

    #[tokio::test]
    async fn hilfsagent_nur_lesende_werkzeuge_ergebnis_mit_schritten_abbruch() {
        let ask = Arc::new(Script {
            answers: Mutex::new(vec![
                (String::new(), vec![call("a", "write_file", json!({ "path": "x.txt", "content": "x" })), call("b", "list_files", json!({}))]),
                ("In a.txt steht die Antwort (Zeile 3).".into(), vec![]),
            ]),
            requests: Mutex::new(Vec::new()),
        });
        let progress: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let pr = progress.clone();
        let mut d = deps(ask.clone());
        d.on_progress = Some(Arc::new(move |p| pr.lock().push(p.to_string())));
        let r = run_helper(&json!({ "titel": "Suche", "auftrag": "Finde die Antwort" }).to_string(), &d).await;
        assert!(r.ok);
        assert!(r.output.starts_with("Ergebnis des Hilfsagenten «Suche»:\nIn a.txt steht die Antwort"), "{}", r.output);
        assert!(r.summary.starts_with("2 Schritte"), "{}", r.summary);
        assert!(regex::Regex::new(r"Schritte:\n✗ .*nicht erlaubt").unwrap().is_match(r.display.as_deref().unwrap()), "{:?}", r.display);
        {
        let requests = ask.requests.lock();
        assert_eq!(requests[0].model, "klein");
        let mut names: Vec<String> = requests[0].tools.as_ref().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect();
        names.sort();
        let mut expected: Vec<String> = HELPER_TOOLS.iter().map(|s| s.to_string()).collect();
        expected.sort();
        assert_eq!(names, expected);
        assert!(!requests[0].tools.as_ref().unwrap().iter().any(|t| t["function"]["name"] == "hilfsagent"), "keine Hilfsagenten im Hilfsagenten");
        assert!(requests[0].messages[0]["content"].as_str().unwrap().starts_with("Du bist ein Hilfsagent"));
        let tool_msg = requests[1].messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert!(tool_msg["content"].as_str().unwrap().contains("nur diese Werkzeuge"), "{tool_msg}");
        assert!(progress.lock().len() >= 2);
        }

        let stopped = Signal::new();
        stopped.cancel();
        let mut d2 = deps(ask.clone());
        d2.signal = Some(stopped);
        let s = run_helper(&json!({ "auftrag": "x" }).to_string(), &d2).await;
        assert_eq!(s.summary, "abgebrochen");
        assert!(!run_helper("{}", &deps(ask.clone())).await.ok);
        let mut no_model = deps(ask);
        no_model.model = String::new();
        assert_eq!(run_helper(&json!({ "auftrag": "x" }).to_string(), &no_model).await.summary, "kein Modell");
    }

    #[tokio::test]
    async fn pool_hoechstens_limit_gleichzeitig_reihenfolge_bleibt() {
        let running = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let tasks: Vec<_> = [30u64, 5, 20, 1, 10]
            .into_iter()
            .enumerate()
            .map(|(i, ms)| {
                let (running, most) = (running.clone(), most.clone());
                async move {
                    let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                    running.fetch_sub(1, Ordering::SeqCst);
                    i
                }
            })
            .collect();
        assert_eq!(pool(tasks, 3).await, vec![0, 1, 2, 3, 4]);
        assert_eq!(most.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn werkzeug_und_hilfen() {
        let t = helper_tool();
        assert_eq!(t["function"]["name"], "hilfsagent");
        assert!(t["function"]["description"].as_str().unwrap().contains("(höchstens 3). Eine einzelne bekannte Datei liest du selbst."));
        assert_eq!(swiss(1234567), "1’234’567");
        assert_eq!(swiss(12), "12");
        assert!(helper_prompt("").contains("Arbeitsordner: (keiner)."));
    }
}
