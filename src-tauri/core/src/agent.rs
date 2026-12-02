//! Arbeitsschleife (ENTSCHEIDE E19): Auftrag an das Modell in ASK, Werkzeugaufrufe lokal ausführen,
//! Ergebnisse zurückgeben, bis das Modell ohne Werkzeug antwortet. Chats liegen im Arbeitsordner
//! unter .ask/chats/<id>.json, damit sie zum Projekt gehören.
//!
//! Portiert aus src/main/agent.js. Öffentliche Schnittstelle:
//! - freie Funktionen: `mentions_in`, `api_messages`, `short_args`, `text_mode_prompt`, `loop_reason`,
//!   `retryable`, `goal_tool`, `question_tool`, `plan_tool`; Konstanten `NEW`, `NORMAL`, `TIGHT`, `TOO_LONG`
//! - `AgentOptions` (ein Feld pro Option des JS-Konstruktors, `AgentOptions::new(ask, get_folder, get_model)`
//!   setzt überall dieselben Vorgaben wie JS) und `Agent::new(opts) -> Arc<Agent>`
//! - Ereignisse: `agent.events` (`util::Emitter`) mit «event» (die JS-Nutzlast als JSON) und «changed»
//! - Abfragen: `running`, `undoing`, `chat_id`, `chat_title`, `get_folder`, `pending_questions`,
//!   `pending_approvals`, `turn_started` (AtomicI64), `state`, `list`, `transcript`, `context`, `messages`
//! - Aktionen: `new_chat`, `open`, `open_latest`, `remove`, `rename`, `pin`, `set_goal`, `reset_modes`, `stop`,
//!   `send` (startet den Auftrag in einer eigenen Aufgabe und kehrt sofort zurück), `run_turn` (wie `send`,
//!   wartet aber auf das Ende des Auftrags), `undo`, `rewind`, `answer_question`, `answer_approval`
//!
//! Unterschiede zu JS:
//! * `send` kehrt sofort zurück (main.js wartet nicht darauf); `run_turn` ist das awaitbare `send` aus JS (Tests).
//! * Rückfragen und Fragen des Modells werden vor dem Ereignis «approval» bzw. «question» angemeldet, nicht
//!   danach: Wer im Ereignis gleich antwortet, geht nicht ins Leere (in JS hilft `setImmediate`).
//! * Der Chat bleibt als `serde_json::Value` im Speicher (dieselben Felder und dieselbe Reihenfolge wie in JS),
//!   damit Electron- und Tauri-Fassung die Dateien gegenseitig lesen.
//! * `terminal` ist ein `Arc<dyn TerminalEndpoint>` (ein `Terminal` oder ein Ersatz), `get_snapshots` liefert
//!   `Option<Arc<Snapshots>>`, `auto_approve`/`auto_answer`/`review` sind asynchrone Funktionen.
//! * Ein Fehler der Anfrage ist ein `anyhow::Error` mit `AskError` darin (Status, Teilantwort, Abbruch).

#![allow(clippy::regex_creation_in_loops)] // `re!` legt jeden Ausdruck nur einmal an (OnceLock)

use crate::approvals::{assess_risk, Risk, RiskCtx};
use crate::askapi::{is_abort, is_auth, parse_text_tool_calls, partial_of, status_of, AskError, ChatApi, ChatRequest, Completion, DeltaFn, Signal, Source};
use crate::cleanup::WORK_DIRS;
use crate::github::GitHub;
use crate::helpers::{all_types, check_task, has_findings, implement_prompt, CHECK_ROUNDS, MAX_CORRECTIONS, WRITER_STEPS, is_sub, norm_path, path_matches, patterns_overlap, pool, run_helper, subtask_tool, valid_pattern, ApiMessagesFn, ExecFn, HelperDeps, TextModePromptFn, BUSY_WAITS, EXPLORE, HELPER, IMPLEMENT, PARALLEL, SUBTASK, WRITE_TOOLS};
use crate::host::{fixed_confirm, ConfirmFn, ConfirmOptions, Confirmed};
use crate::memorytools::{KnowledgeCtx, MEMORY_TOOLS};
use crate::review::{ReviewFn, ReviewRequest};
use crate::servers::Servers;
use crate::snapshot::Snapshots;
use crate::tools::{clean_args, clip, describe, run_tool, tool_specs, GithubTrust, LiveFn, ProgressFn, TerminalEndpoint, ToolCtx, ToolResult, VisualTools};
use crate::util::{js_string, now_ms, take_chars, truthy, win_basename, same_path, Emitter};
use crate::web::Web;
use crate::bild::Images;
use anyhow::{bail, Result};
use futures::future::BoxFuture;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, SystemTime};
use tokio::sync::oneshot;

macro_rules! re {
    ($p:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($p).expect("regex"))
    }};
}

// Keine feste Schrittgrenze für normale Aufträge; der Schleifenschutz (loop_reason) hält ein
// festgefahrenes Modell an. MAX_STEPS ist nur die Notbremse.
const MAX_STEPS: usize = 500;
const SAME_CALL_LIMIT: usize = 3; // derselbe Aufruf so oft hintereinander
const FAIL_LIMIT: usize = 8; // so viele fehlgeschlagene Werkzeugaufrufe hintereinander
const GOAL_IDLE_LIMIT: usize = 2;
/// Ziel-Prüfer: so oft darf er pro Ziel «noch nicht» sagen
const GOAL_JUDGE_LIMIT: u64 = 2; // Ziel-Modus: so oft ohne Arbeitsschritt anstossen
const GOAL_NUDGE: &str = "Das Ziel ist noch nicht erreicht. Arbeite selbständig weiter. Ist es erreicht, rufe goal_done auf. Brauchst du wirklich eine Antwort der Person, frag mit frage_stellen.";

/// Werkzeug goal_done (Ziel-Modus, /goal)
pub fn goal_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "goal_done",
            "description": "Meldet, dass das Ziel dieses Chats vollständig erreicht ist. Erst aufrufen, wenn alles erledigt und geprüft ist.",
            "parameters": { "type": "object", "properties": { "zusammenfassung": { "type": "string", "description": "Was erreicht wurde, ein bis zwei Sätze" } }, "required": ["zusammenfassung"] },
        },
    })
}

/// Werkzeug denkaufwand (ENTSCHEIDE E62): Bei «Automatisch» wählt das Modell selbst, wie gründlich es die
/// nächsten Schritte überlegt. Jeder Auftrag beginnt bei «mittel».
pub const EFFORT_TOOL: &str = "denkaufwand";
pub const AUTO_START_EFFORT: &str = "mittel";
pub fn effort_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": EFFORT_TOOL,
            "description": "Stellt ein, wie gründlich du die nächsten Schritte dieses Auftrags überlegst. Jeder Auftrag beginnt bei «mittel». Wähle «maximal» für schwierige Schritte (Fehlersuche, Aufbau eines Programms, knifflige Logik, Beweise, lange Texte genau prüfen) und «tief» für einfache, mechanische Schritte (Dateien umbenennen, kurze Antworten, Formatieren). Gilt ab der nächsten Antwort bis zum Ende des Auftrags oder bis du es wieder änderst. Nicht bei jedem Schritt wechseln.",
            "parameters": {
                "type": "object",
                "properties": {
                    "stufe": { "type": "string", "enum": ["tief", "mittel", "maximal"], "description": "tief, mittel oder maximal" },
                    "grund": { "type": "string", "description": "Warum, in wenigen Wörtern" },
                },
                "required": ["stufe"],
            },
        },
    })
}

/// Werkzeug wiederholen (ENTSCHEIDE E119): ASK startet /loop selbst, nur nach einem Ja der Person; mindestens alle 5
/// Minuten (die Person selbst ab 1 Minute), höchstens `LOOP_MAX_RUNS` Läufe
pub const LOOP_TOOL: &str = "wiederholen";
pub const LOOP_TOOL_MIN_MS: i64 = 5 * 60_000;
pub fn loop_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": LOOP_TOOL,
            "description": "Wiederholt einen Auftrag in diesem Chat in festen Abständen (wie /loop), z. B. alle 30 Minuten den Stand eines Builds zusammenfassen. Nur, wenn die Person darum bittet; sie bestätigt es in einem Dialog und kann es jederzeit mit × beenden. Mindestens alle 5 Minuten, höchstens 50 Läufe. Für einmaliges späteres Nachsehen nimm spaeter_nachsehen. aktion «stopp» beendet eine laufende Wiederholung ohne Rückfrage.",
            "parameters": {
                "type": "object",
                "properties": {
                    "intervall": { "type": "string", "description": "Abstand, z. B. 5m, 30m, 2h, 1d" },
                    "auftrag": { "type": "string", "description": "Was ASK bei jedem Lauf tut" },
                    "aktion": { "type": "string", "enum": ["start", "stopp"], "description": "Standard: start" },
                },
            },
        },
    })
}

/// Werkzeug frage_stellen: Das Modell fragt die Person im Chat und wartet auf die Antwort (wie
/// AskUserQuestion in Claude Code). Die App zeigt die Frage mit Antworten zum Anklicken und einem Feld
/// für eine eigene Antwort; auch eine Eingabe im normalen Eingabefeld gilt als Antwort.
pub fn question_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "frage_stellen",
            "description": "Stellt der Person eine Frage und wartet auf ihre Antwort. Nur, wenn für den Auftrag wirklich eine Entscheidung oder Angabe der Person fehlt. Gib wenn möglich 2 bis 4 kurze Antworten zum Anklicken an; die Person kann immer auch frei antworten. Brauchst du mehrere Entscheidungen, stell sie mit fragen in einem Aufruf statt nacheinander.",
            "parameters": {
                "type": "object",
                "properties": {
                    "frage": { "type": "string", "description": "Die Frage, kurz und klar, in der Du-Form" },
                    "optionen": { "type": "array", "items": { "type": "string" }, "description": "Antworten zum Anklicken, je höchstens ein paar Wörter (optional, höchstens 6)" },
                    "mehrfach": { "type": "boolean", "description": "true, wenn mehrere Antworten gewählt werden dürfen" },
                    "fragen": {
                        "type": "array",
                        "description": "Statt einer einzelnen Frage mehrere zusammengehörende Fragen auf einmal (höchstens 6); die Person beantwortet sie nacheinander in einer Karte. Dann frage als kurzen Titel angeben.",
                        "items": { "type": "object", "properties": {
                            "frage": { "type": "string" },
                            "optionen": { "type": "array", "items": { "type": "string" } },
                            "mehrfach": { "type": "boolean" },
                        }, "required": ["frage"] },
                    },
                },
                "required": ["frage"],
            },
        },
    })
}

/// Planmodus (ENTSCHEIDE E52): Das Modell schaut sich nur um (lesen, suchen, Web) und legt dann mit
/// plan_vorlegen einen Plan vor. Der Auftrag endet dort; die Person setzt ihn um oder ändert ihn.
pub fn plan_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "plan_vorlegen",
            "description": "Legt der Person den fertigen Plan vor und beendet den Auftrag. Nur im Planmodus.",
            "parameters": {
                "type": "object",
                "properties": { "plan": { "type": "string", "description": "Der Plan in Markdown: kurzer Titel, nummerierte Schritte, betroffene Dateien" } },
                "required": ["plan"],
            },
        },
    })
}

/// Werkzeuge, die im Planmodus erlaubt sind: nichts, was den Ordner oder etwas ausserhalb verändert
/// Berichte der Teilaufgaben im Hintergrund abholen (ASK Code, E110)
pub const WAIT_TOOL: &str = "teilaufgaben_abwarten";

const PLAN_ALLOWED: &[&str] = &[WAIT_TOOL, "read_file", "list_files", "find_files", "search_text", "quellen_suchen", "quelle_lesen", "view_file", "web_search", "web_fetch", HELPER, SUBTASK,
    "chat_search", "chat_read", "github_status", "github_pruefungen", "server_liste", "skill_lesen", "mod_liste", "mod_lesen", "katalog_suchen", "update_tasks", "frage_stellen", "plan_vorlegen", EFFORT_TOOL,
    "doc_liste", "doc_lesen"];
/// Chat ohne Projekt (ENTSCHEIDE E78): Gespräch, Web, Bilder, Anhänge lesen und Gedächtnis. Nichts, was Dateien
/// ändert, Befehle ausführt oder nach aussen wirkt; andere Aufrufe lehnt `step` auch dann ab, wenn das Modell sie
/// trotzdem schickt. Docs (ENTSCHEIDE E81) gibt es auch hier: Sie liegen im Ordner dieser Chats unter docs/.
const FREE_ALLOWED: &[&str] = &["read_file", "view_file", "web_search", "web_fetch", "bild_erstellen", "chat_search", "chat_read", "skill_lesen",
    "merken", "vergessen", "update_tasks", "frage_stellen", "goal_done", EFFORT_TOOL,
    "doc_liste", "doc_lesen", "doc_erstellen", "doc_bearbeiten", "doc_kommentieren", "einstellung_aendern",
    "spaeter_nachsehen", "geplante_aufgabe", "nach_updates_suchen", LOOP_TOOL];
/// Nebenfrage mit /btw (ENTSCHEIDE E86): eigene Anfrage neben dem Auftrag, ohne Werkzeuge
const BTW_PROMPT: &str = "\n\n# Nebenfrage\nDie Person stellt mit /btw eine Nebenfrage, während du am Auftrag arbeitest (oder danach). Beantworte nur diese Frage, kurz und direkt, aus dem bisherigen Chat und deinem Wissen. Hier hast du keine Werkzeuge: Du kannst nichts lesen, suchen, ändern oder ausführen, und du rufst keine Werkzeuge auf. Der Auftrag läuft unabhängig weiter; ändere ihn nicht und versprich nichts für ihn. Braucht die Frage Werkzeuge, oder soll sich am Auftrag etwas ändern, sag der Person in einem Satz, sie soll es als normale Nachricht schicken.";
const BTW_HEAD: &str = "[Nebenfrage, der Auftrag läuft weiter] ";
/// Ergebnis eines Schritts, der während der Nebenfrage noch läuft (statt «abgebrochen» aus `api_messages`)
const BTW_RUNNING: &str = "Läuft noch: Der Auftrag arbeitet gerade an diesem Schritt.";
const NOT_RUN: &str = "Nicht ausgeführt: Der Schritt wurde abgebrochen, bevor ein Ergebnis da war.";

/// Werkzeuge der Quellen (ENTSCHEIDE E84): nur angeboten, wenn der Ordner «Quellen» Unterlagen hat
const SOURCE_TOOLS: [&str; 2] = ["quellen_suchen", "quelle_lesen"];
const FREE_PROMPT: &str = "\n\n# Chat ohne Projekt\nDieser Chat gehört zu keinem Projekt. Hier beantwortest du Fragen, erklärst, suchst im Web und erstellst auf Wunsch Bilder. Du kannst hier keine Dateien schreiben oder ändern, keine Befehle ausführen und keinen Server starten; es gibt keinen Projektordner. Docs (doc_erstellen, doc_bearbeiten) gehen trotzdem: Sie liegen bei den Chats ohne Projekt. Angehängte Dateien liest du mit read_file, angehängte Bilder siehst du direkt. Will die Person, dass du Dateien erstellst oder bearbeitest, Programme ausführst oder mit einem Ordner arbeitest, sag ihr in einem Satz, dass das in einem Projekt geht: links bei «Projekte» auf + klicken und den Auftrag dort stellen. Code, Texte und Tabellen kannst du hier direkt in der Antwort schreiben.";
/// «Web» aus (ENTSCHEIDE E113): kein Internet, auch nicht über Befehle
const OFFLINE_PROMPT: &str = "\n\n# Internet aus\nDer Schalter «Web» ist aus: Du hast keinen Zugang zum Internet. Such nicht im Internet und öffne oder lade keine Webseiten, auch nicht über Befehle, Python, curl oder pip. Braucht der Auftrag das Internet, sag der Person in einem Satz, dass sie dafür unten im Eingabefeld «Web» einschalten kann, und mach mit dem weiter, was ohne Internet geht. HTML-Dateien im Arbeitsordner und Server, die du selbst gestartet hast (localhost), darfst du weiter im Browser öffnen.";
const OFFLINE_REFUSED: &str = "Das Internet ist aus (Schalter «Web»). Sag der Person in einem Satz, dass sie dafür unten im Eingabefeld «Web» einschalten kann, und mach ohne Internet weiter.";
const PLAN_PROMPT: &str = "\n\n# Planmodus\nDie Person will zuerst einen Plan sehen. Ändere nichts: keine Befehle, keine Dateien schreiben. Sieh dir mit den Lese- und Suchwerkzeugen an, was du brauchst, frag bei Unklarem mit frage_stellen, und lege dann mit plan_vorlegen einen kurzen, konkreten Plan vor (Schritte, betroffene Dateien). Danach hörst du auf.";

/// Verbindung zu ASK weg oder ASK kurz überlastet: so lange warten und nochmals versuchen (Sekunden)
pub const RETRY_WAITS: [f64; 5] = [2.0, 5.0, 10.0, 20.0, 30.0];

/// Lohnt sich ein neuer Versuch? (Verbindungsfehler und kurze Überlastung ja, Abbruch und Anmeldung nein)
pub fn retryable(err: &anyhow::Error) -> bool {
    if is_abort(err) || is_auth(err) {
        return false;
    }
    let message = err.to_string();
    if message.contains("fünf Minuten lang nichts") {
        return false; // hing schon lange, die Person entscheidet
    }
    if let Some(status) = status_of(err) {
        return [429, 502, 503, 504].contains(&status);
    }
    re!(r"(?i)net::|fetch failed|ECONN|ETIMEDOUT|ENOTFOUND|EAI_AGAIN|socket|network|terminated|other side closed").is_match(&message)
}

/// Wartet `seconds`, bricht beim Stoppen ab
async fn pause(seconds: f64, signal: &Signal) -> Result<()> {
    if signal.is_cancelled() {
        return Err(AskError::abort().into());
    }
    tokio::select! {
        _ = tokio::time::sleep(Duration::from_secs_f64(seconds.max(0.0))) => Ok(()),
        _ = signal.cancelled() => Err(AskError::abort().into()),
    }
}

fn goal_prompt(goal: &Value) -> String {
    format!(
        "\n\nZiel dieses Chats (von der Person mit /goal gesetzt): {}\nArbeite selbständig und ohne Rückfragen weiter, bis das Ziel vollständig erreicht und geprüft ist. Kündige Arbeit nicht nur an, sondern führe sie mit den Werkzeugen aus. Ist das Ziel erreicht, rufe goal_done auf.",
        js_string(&goal["text"])
    )
}

const KEEP_FULL_TOOL_RESULTS: usize = 8; // ältere Werkzeugergebnisse gehen gekürzt an das Modell

/// Wie viel vom Verlauf an das Modell geht. Ältere Schritte werden gekürzt: Ergebnisse auf «clip» Zeichen,
/// lange Argumente früherer Aufrufe (der Inhalt einer geschriebenen Datei) auf «args» Zeichen; die Datei
/// selbst liegt ja im Ordner. TIGHT gilt, sobald ASK meldet, dass der Verlauf zu lang für das Modell ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub keep: usize,
    pub clip: usize,
    pub args: usize,
}

pub const NORMAL: Budget = Budget { keep: KEEP_FULL_TOOL_RESULTS, clip: 1500, args: 1200 };
pub const TIGHT: Budget = Budget { keep: 3, clip: 400, args: 200 };

/// Meldungen von ASK, die sagen, dass der Verlauf zu lang für das Modell ist
pub static TOO_LONG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)context length|context window|maximum context|context_length|too many tokens|input tokens|prompt is too long|exceeds? the (model'?s? )?(maximum|max)|reduce the length").expect("regex")
});

/// Zusammenfassen des Verlaufs (ENTSCHEIDE E78): Wird der Chat für das Modell zu lang, fasst ASK die älteren
/// Aufträge zusammen und arbeitet weiter. Die Zusammenfassung hängt an der Eingabe, mit der der erhaltene Teil
/// beginnt (`summaryBefore`); nichts wird gelöscht, die Person sieht weiter den ganzen Verlauf.
const COMPACT_INPUT_MAX: usize = 60_000; // Zeichen des alten Verlaufs, die höchstens in die Anfrage gehen
const COMPACT_TIMEOUT: Duration = Duration::from_secs(150);
const COMPACT_SYSTEM: &str = "Du fasst einen langen Chat zwischen einer Person und dem Assistenten ASK zusammen, damit ASK danach nahtlos weiterarbeiten kann, ohne den alten Verlauf zu sehen. Schreib auf Deutsch (Schweizer Rechtschreibung, ss statt ß), sachlich, in Stichpunkten, höchstens 450 Wörter, mit diesen Teilen:\n1. Ziel: was die Person erreichen will.\n2. Vorgaben und Entscheide der Person (Stil, Werkzeuge, was sie abgelehnt hat).\n3. Erledigt: was schon gemacht ist, mit Dateien und Pfaden.\n4. Offen: was als Nächstes ansteht, bekannte Fehler.\n5. Wichtige Angaben: Namen, Zahlen, Befehle, Adressen, die später gebraucht werden.\nNichts erfinden. Keine Anrede, kein Schlusswort.";
const SUMMARY_HEAD: &str = "[Zusammenfassung des bisherigen Chats. Der frühere Verlauf ist für dich nicht mehr sichtbar, weil er zu lang wurde; die Person sieht ihn noch.]\n";
const COMPACT_NOTICE: &str = "Der Chat ist lang geworden: Ältere Aufträge gehen ab hier als Zusammenfassung an das Modell. Du siehst weiterhin den ganzen Verlauf.";

/// Ordner verschieben: umbenennen, über Laufwerke hinweg kopieren und danach löschen
fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fn copy(a: &Path, b: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(b)?;
        for entry in std::fs::read_dir(a)? {
            let entry = entry?;
            let target = b.join(entry.file_name());
            if entry.file_type()?.is_dir() { copy(&entry.path(), &target)?; } else { std::fs::copy(entry.path(), &target)?; }
        }
        Ok(())
    }
    if let Err(e) = copy(from, to) {
        let _ = std::fs::remove_dir_all(to);
        return Err(e);
    }
    std::fs::remove_dir_all(from)
}

/// Abstand lesbar: «5 Min.», «2 Std.», «1 Tag»
fn every_text(ms: i64) -> String {
    let m = ms / 60_000;
    if m >= 1440 && m % 1440 == 0 { format!("{} {}", m / 1440, if m == 1440 { "Tag" } else { "Tage" }) } else if m >= 60 && m % 60 == 0 { format!("{} Std.", m / 60) } else { format!("{m} Min.") }
}

/// Wie oft ASK zuletzt nacheinander nachgesehen hat (spaeter_nachsehen, E119): Nachrichten «Nachsehen» seit der letzten
/// eigenen Nachricht der Person
pub fn check_chain(messages: &[Value]) -> u32 {
    let mut n = 0;
    for m in messages.iter().rev() {
        if m["note"] == "nachsehen" {
            n += 1;
        } else if turn_start(m) && m.get("note").is_none_or(Value::is_null) {
            break;
        }
    }
    n
}

/// Beginnt hier ein Auftrag der Person? (nicht: Anstoss im Ziel-Modus, Bilder einer Ansicht)
fn turn_start(m: &Value) -> bool {
    m["role"] == "user" && !truthy(&m["auto"]) && m["note"] != "view"
}

/// Stelle, ab der der Verlauf wörtlich an das Modell geht: die letzte Eingabe mit Zusammenfassung davor
pub fn summary_index(messages: &[Value]) -> Option<usize> {
    messages.iter().rposition(|m| truthy(&m["summaryBefore"]["content"]))
}

/// Was zusammengefasst wird: (Anfang, Schnitt). Ab dem Schnitt bleiben die letzten `keep` Aufträge wörtlich.
/// `None`: Es gibt davor nichts zusammenzufassen.
pub fn compact_range(messages: &[Value], keep: usize) -> Option<(usize, usize)> {
    let start = summary_index(messages).unwrap_or(0);
    let turns: Vec<usize> = (start..messages.len()).filter(|i| turn_start(&messages[*i])).collect();
    let cut = *turns.get(turns.len().checked_sub(keep.max(1))?)?;
    // Mindestens ein ganzer Auftrag muss vor dem Schnitt liegen
    (cut > start && messages[start..cut].iter().any(|m| m["role"] == "assistant" || m["role"] == "tool")).then_some((start, cut))
}

/// Alter Verlauf als Text für die Anfrage zum Zusammenfassen: Eingaben, Antworten und Werkzeuge kurz
pub fn compact_text(messages: &[Value], max: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for m in messages {
        if truthy(&m["summaryBefore"]["content"]) {
            lines.push(format!("Frühere Zusammenfassung:\n{}", js_string(&m["summaryBefore"]["content"])));
        }
        match m["role"].as_str().unwrap_or("") {
            "user" if m["note"] == "view" => {}
            // Steuern während der Arbeit (E93): eine Anweisung der Person, sie gehört in die Zusammenfassung
            "user" if m["note"] == "steer" => lines.push(format!("Person (während der Arbeit): {}", clip(&js_string(&m["steer"]), 2000))),
            "user" if truthy(&m["auto"]) => {}
            "user" if m["note"] == "nachsehen" => lines.push(format!("ASK sieht nach (geplant): {}", clip(&js_string(&m["nachsehen"]["auftrag"]), 500))),
            "user" => {
                let files: Vec<String> = arr(&m["attachments"]).iter().map(|a| js_string(&a["name"])).collect();
                let tail = if files.is_empty() { String::new() } else { format!(" [Anhänge: {}]", files.join(", ")) };
                lines.push(format!("Person: {}{tail}", clip(&js_string(&m["content"]), 2000)));
            }
            "assistant" => {
                let text = js_string(&m["content"]);
                if !text.trim().is_empty() {
                    lines.push(format!("ASK: {}", clip(&text, 2000)));
                }
                for c in arr(&m["tool_calls"]) {
                    lines.push(format!("ASK ruft {} auf: {}", js_string(&c["function"]["name"]), clip(&js_string(&c["function"]["arguments"]), 240)));
                }
            }
            "tool" => {
                let ok = if m["ok"] == json!(false) { " (fehlgeschlagen)" } else { "" };
                let text = if truthy(&m["summary"]) { js_string(&m["summary"]) } else { clip(&js_string(&m["content"]), 240) };
                lines.push(format!("Ergebnis {}{ok}: {text}", js_string(&m["name"])));
            }
            _ => {}
        }
    }
    clip(&lines.join("\n"), max)
}

const IMAGE_TURNS: usize = 2; // Bilder aus so vielen der letzten Eingaben gehen an das Modell
const VIEW_TURNS: usize = 2; // ebenso aus so vielen der letzten Ansichten (view_file, browser)
const CHAT_DIR: [&str; 2] = [".ask", "chats"];
/// openLatest: leeren Chat beginnen
pub const NEW: &str = "neu";

/// `normRel`: Pfad in Kleinschrift mit «/» ohne führenden Punkt und Trenner
fn norm_rel(p: &str) -> String {
    re!(r"^\.?[\\/]+").replace(p.trim(), "").replace('\\', "/").to_lowercase()
}

fn new_id() -> String {
    format!("{}-{}", chrono::Utc::now().format("%Y%m%d%H%M%S"), hex::encode(rand::random::<[u8; 3]>()))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Steckt das Modell in einer Schleife? Betrachtet nur den laufenden Auftrag (seit der letzten Eingabe).
pub fn loop_reason(messages: &[Value]) -> String {
    let start = messages.iter().rposition(|m| m["role"] == "user" && m["note"] != "view").map(|i| i + 1).unwrap_or(0);
    let turn = &messages[start..];
    let mut results: Vec<bool> = Vec::new();
    // Ergebnis pro Aufruf: Abfragen wie command_status mit neuer Ausgabe sind keine Schleife
    let mut output: HashMap<Option<String>, String> = HashMap::new();
    for m in turn {
        if m["role"] == "tool" {
            results.push(m["ok"] != json!(false));
            output.insert(m.get("tool_call_id").map(js_string), take_chars(&js_string(&m["content"]), 4000));
        }
    }
    let mut calls: Vec<String> = Vec::new();
    for m in turn {
        if m["role"] == "assistant" {
            for c in arr(&m["tool_calls"]) {
                let out = output.get(&c.get("id").map(js_string)).cloned().unwrap_or_default();
                calls.push(format!("{} {}\u{0}{}", js_string(&c["function"]["name"]), js_string(&c["function"]["arguments"]), out));
            }
        }
    }
    let last = &calls[calls.len().saturating_sub(SAME_CALL_LIMIT)..];
    if last.len() == SAME_CALL_LIMIT && last.iter().all(|c| *c == last[0]) {
        return format!(
            "Das Modell hat {SAME_CALL_LIMIT}-mal hintereinander genau denselben Schritt mit demselben Ergebnis ausgeführt ({}).",
            last[0].split(' ').next().unwrap_or("")
        );
    }
    let fails = &results[results.len().saturating_sub(FAIL_LIMIT)..];
    if fails.len() == FAIL_LIMIT && fails.iter().all(|ok| !ok) {
        return format!("{FAIL_LIMIT} Werkzeugaufrufe hintereinander sind fehlgeschlagen.");
    }
    String::new()
}

/// Werkzeuge im Systemprompt, falls ASK den Parameter «tools» nicht weitergibt (Textmodus).
pub fn text_mode_prompt(specs: &[Value]) -> String {
    let list = specs.iter().map(|s| s["function"].to_string()).collect::<Vec<_>>().join("\n");
    format!(
        "\n\n# Werkzeuge\nDu kannst diese Werkzeuge aufrufen:\n<tools>\n{list}\n</tools>\nFür einen Aufruf schreibst du genau:\n<tool_call>\n{{\"name\": \"<werkzeug>\", \"arguments\": {{...}}}}\n</tool_call>\nDanach wartest du auf das Ergebnis in <tool_response>."
    )
}

/// Text einer Eingabe mit Anhängen: das Modell erfährt, wo die Dateien liegen.
/// Mit /name aufgerufener Skill (skills.rs): Die Anleitung geht vor dem Text an das Modell, die Person sieht nur ihre Eingabe.
fn user_text(m: &Value) -> String {
    let files: Vec<String> = arr(&m["attachments"]).iter().map(|a| js_string(&a["path"])).collect();
    let skill = if truthy(&m["skill"]["text"]) {
        format!(
            "[Die Person ruft ihren Skill «{}» auf. Anleitung des Skills:]\n{}\n[Ende der Anleitung]\n\n",
            js_string(&m["skill"]["name"]),
            js_string(&m["skill"]["text"])
        )
    } else {
        String::new()
    };
    let content = js_string(&m["content"]);
    let mut text = content.clone();
    if !files.is_empty() {
        let shown = if content.is_empty() { "Siehe Anhang.".to_string() } else { content };
        text = format!("{shown}\n\n[Angehängt, liegt im Arbeitsordner: {}]", files.join(", "));
    }
    let (templates, mentions): (Vec<String>, Vec<String>) = arr(&m["mentions"]).iter().map(js_string).partition(|p| crate::vorlagen::is_template_ref(p));
    if !mentions.is_empty() {
        text.push_str(&format!("\n\n[Mit @ erwähnt, liegt im Arbeitsordner: {}. Lies es, wenn du es brauchst.]", mentions.join(", ")));
    }
    if !templates.is_empty() {
        // Vorlagen der TF Bern (ENTSCHEIDE E66): nur lesen, in eine Kopie im Projekt
        text.push_str(&format!(
            "\n\n[Gewählte Vorlage der TF Bern (nur lesen): {}. Kopiere sie in den Arbeitsordner und arbeite in der Kopie.]",
            templates.iter().map(|p| p.replace('/', "\\")).collect::<Vec<_>>().join(", ")
        ));
    }
    skill + &text
}

/// @Datei im Eingabefeld (@pfad oder @"pfad mit Leerzeichen"): nur Pfade, die es im Ordner gibt
pub fn mentions_in(text: &str, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in re!(r#"(?:^|\s)@(?:"([^"\n]+)"|([^\s"]+))"#).captures_iter(text) {
        let raw = m.get(1).or_else(|| m.get(2)).map(|g| g.as_str()).unwrap_or("");
        let rel = re!(r"[.,;:!?)]+$").replace(raw, "").to_string();
        if !rel.is_empty() && !out.contains(&rel) && exists(&rel) {
            out.push(rel);
        }
    }
    out.truncate(20);
    out
}

/// Lange Texte in den Argumenten eines früheren Aufrufs kürzen; das Ergebnis bleibt gültiges JSON.
pub fn short_args(raw: &str, max: usize) -> String {
    if raw.is_empty() || raw.chars().count() <= max {
        return raw.to_string();
    }
    let Ok(args) = serde_json::from_str::<Value>(raw) else { return raw.to_string() };
    let cut = |v: &Value| -> Value {
        match v {
            Value::String(s) if s.chars().count() > max => json!(format!(
                "{}\n… (für den Verlauf gekürzt, {} Zeichen; den heutigen Stand zeigt read_file)",
                take_chars(s, max / 2),
                s.encode_utf16().count()
            )),
            other => other.clone(),
        }
    };
    match &args {
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), cut(v))).collect::<Map<_, _>>()).to_string(),
        Value::Array(a) => Value::Object(a.iter().enumerate().map(|(i, v)| (i.to_string(), cut(v))).collect::<Map<_, _>>()).to_string(),
        _ => raw.to_string(),
    }
}

/// Anhang → data-URL, geliehen (`imageUrl` in `apiMessages`)
pub type ImageFn = dyn Fn(&Value) -> Option<String>;

/// Anhang → data-URL für das Modell (`getImageUrl`)
pub type ImageUrlFn = Arc<dyn Fn(&Value) -> Option<String> + Send + Sync>;

/// Verlauf für die Anfrage: ohne Denktexte, alte Ergebnisse gekürzt, im Textmodus ohne tool-Rollen
/// (auch für frühere Schritte, die noch mit Werkzeugliste liefen). `image_url(anhang)` liefert Bilder
/// als data-URL; sie gehen nur bei den letzten IMAGE_TURNS Eingaben mit, ältere nur als Pfad.
const WEEKDAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// Wann die Person eine Nachricht geschickt hat, für das Modell: «[Sa 28.11.2026 14:05]» in Ortszeit
/// (ENTSCHEIDE E85). Leer ohne gültige Zeit.
pub fn time_stamp(ms: i64) -> String {
    use chrono::{Datelike, TimeZone};
    match chrono::Local.timestamp_millis_opt(ms).single() {
        Some(t) if ms > 0 => format!("[{} {}]", take_chars(WEEKDAYS[t.weekday().num_days_from_monday() as usize], 2), t.format("%d.%m.%Y %H:%M")),
        _ => String::new(),
    }
}

/// Abschnitt für den Systemprompt: das heutige Datum (nur das Datum, damit der Anfang der Anfrage über den Tag
/// gleich bleibt) und was die Zeitstempel vor den Nachrichten bedeuten (E85)
pub fn date_prompt(now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::Datelike;
    format!(
        "\n\n# Datum\nHeute ist {}, {}. {} {}. Vor jeder Nachricht der Person steht in eckigen Klammern, wann sie sie geschickt hat (Ortszeit). Nutze das für «heute», «morgen», «letzte Woche» und Fristen; schreib diese Zeitangaben nicht selbst in deine Antworten.",
        WEEKDAYS[now.weekday().num_days_from_monday() as usize],
        now.day(),
        MONTHS[now.month0() as usize],
        now.year()
    )
}

pub fn api_messages(system: &str, messages: &[Value], text_mode: bool, image_url: Option<&ImageFn>, budget: &Budget) -> Vec<Value> {
    // Zusammengefasster Verlauf (E78): Das Modell bekommt die Zusammenfassung und alles ab der Eingabe, an der sie hängt
    let (summary, messages) = match summary_index(messages) {
        Some(i) => (Some(js_string(&messages[i]["summaryBefore"]["content"])), &messages[i..]),
        None => (None, messages),
    };
    let tool_indexes: Vec<usize> = messages.iter().enumerate().filter(|(_, m)| m["role"] == "tool").map(|(i, _)| i).collect();
    let recent_list = &tool_indexes[tool_indexes.len().saturating_sub(budget.keep)..];
    let recent: HashSet<usize> = recent_list.iter().copied().collect();
    let first_recent = recent_list.first().copied().unwrap_or(messages.len());
    // Aufrufe eines Schritts, dessen Ergebnisse schon gekürzt sind: auch die Argumente kürzen
    let calls = |m: &Value, i: usize| -> Vec<Value> {
        let list = arr(&m["tool_calls"]);
        if i + list.len() < first_recent {
            list.iter()
                .map(|c| {
                    let mut c = c.clone();
                    if let Some(raw) = c["function"]["arguments"].as_str() {
                        c["function"]["arguments"] = json!(short_args(raw, budget.args));
                    }
                    c
                })
                .collect()
        } else {
            list.to_vec()
        }
    };
    // Bilder: Anhänge der letzten IMAGE_TURNS Eingaben, Ansichten (view_file, browser) der letzten VIEW_TURNS
    let with_image = |view: bool| -> Vec<usize> {
        messages
            .iter()
            .enumerate()
            .filter(|(_, m)| m["role"] == "user" && (m["note"] == "view") == view && arr(&m["attachments"]).iter().any(|a| truthy(&a["image"])))
            .map(|(i, _)| i)
            .collect()
    };
    let with_images: HashSet<usize> = if image_url.is_some() {
        let (plain, views) = (with_image(false), with_image(true));
        plain[plain.len().saturating_sub(IMAGE_TURNS)..].iter().chain(views[views.len().saturating_sub(VIEW_TURNS)..].iter()).copied().collect()
    } else {
        HashSet::new()
    };
    let mut out = vec![json!({ "role": "system", "content": system })];
    if let Some(summary) = summary {
        out.push(json!({ "role": "user", "content": format!("{SUMMARY_HEAD}{summary}") }));
    }
    for (i, m) in messages.iter().enumerate() {
        match m["role"].as_str().unwrap_or("") {
            "user" => {
                let urls: Vec<String> = match image_url {
                    Some(f) if with_images.contains(&i) => arr(&m["attachments"]).iter().filter(|a| truthy(&a["image"])).filter_map(f).filter(|u| !u.is_empty()).collect(),
                    _ => Vec::new(),
                };
                let text = if m["note"] == "view" {
                    if urls.is_empty() { format!("{}: nicht mehr mitgeschickt.", js_string(&m["content"])) } else { js_string(&m["content"]) }
                } else {
                    // Zeitpunkt der Eingabe (E85), nur bei echten Eingaben der Person, nicht bei Hinweisen der App
                    let own = m.get("note").is_none_or(Value::is_null) && !truthy(&m["auto"]) && !truthy(&m["helper"]);
                    let stamp = if own { time_stamp(m["time"].as_i64().unwrap_or(0)) } else { String::new() };
                    if stamp.is_empty() { user_text(m) } else { format!("{stamp} {}", user_text(m)) }
                };
                if urls.is_empty() {
                    out.push(json!({ "role": "user", "content": text }));
                } else {
                    let mut parts = vec![json!({ "type": "text", "text": text })];
                    parts.extend(urls.iter().map(|url| json!({ "type": "image_url", "image_url": { "url": url } })));
                    out.push(json!({ "role": "user", "content": parts }));
                }
            }
            "assistant" => {
                let has_calls = !arr(&m["tool_calls"]).is_empty();
                let old = has_calls && i + arr(&m["tool_calls"]).len() < first_recent;
                let m_text_mode = truthy(&m["textMode"]);
                if m_text_mode && !old {
                    let raw = if truthy(&m["raw"]) { js_string(&m["raw"]) } else { js_string(&m["content"]) };
                    out.push(json!({ "role": "assistant", "content": raw }));
                } else if (text_mode || m_text_mode) && has_calls {
                    let written: Vec<String> = calls(m, i).iter().map(|c| {
                        let args = js_string(&c["function"]["arguments"]);
                        format!(
                            "<tool_call>\n{{\"name\": {}, \"arguments\": {}}}\n</tool_call>",
                            Value::String(js_string(&c["function"]["name"])),
                            if args.is_empty() { "{}".to_string() } else { args }
                        )
                    }).collect();
                    let content = std::iter::once(js_string(&m["content"])).filter(|c| !c.is_empty()).chain(written).collect::<Vec<_>>().join("\n");
                    out.push(json!({ "role": "assistant", "content": content }));
                } else {
                    let mut msg = json!({ "role": "assistant", "content": js_string(&m["content"]) });
                    if has_calls {
                        msg["tool_calls"] = json!(calls(m, i));
                    }
                    out.push(msg);
                }
            }
            "tool" => {
                let content = if recent.contains(&i) { js_string(&m["content"]) } else { clip(&js_string(&m["content"]), budget.clip) };
                if truthy(&m["textMode"]) || text_mode {
                    out.push(json!({ "role": "user", "content": format!("<tool_response>\n{content}\n</tool_response>") }));
                } else {
                    let mut msg = json!({ "role": "tool", "content": content });
                    if let Some(id) = m.get("tool_call_id") {
                        msg = json!({ "role": "tool", "tool_call_id": id, "content": msg["content"] });
                    }
                    out.push(msg);
                }
            }
            _ => {}
        }
    }
    // Aufrufe ohne Ergebnis (die App wurde während des Schritts beendet): ASK lehnt einen Verlauf ab, in dem auf
    // tool_calls nicht für jeden Aufruf eine Antwort folgt, und der Chat wäre für immer unbrauchbar
    let mut i = 0;
    while i < out.len() {
        let ids: Vec<Value> = if out[i]["role"] == "assistant" { arr(&out[i]["tool_calls"]).iter().map(|c| c["id"].clone()).collect() } else { Vec::new() };
        i += 1;
        if ids.is_empty() {
            continue;
        }
        let mut answered: Vec<Value> = Vec::new();
        while i < out.len() && out[i]["role"] == "tool" {
            answered.push(out[i]["tool_call_id"].clone());
            i += 1;
        }
        for id in ids.into_iter().filter(|id| !answered.contains(id)) {
            out.insert(i, json!({ "role": "tool", "tool_call_id": id, "content": NOT_RUN }));
            i += 1;
        }
    }
    out
}

/// Titel und Kurztext eines Aufrufs für die Oberfläche, dazu bei Fragen die Antworten zum Anklicken
fn describe_call(call: &Value) -> Map<String, Value> {
    let name = js_string(&call["function"]["name"]);
    let raw = js_string(&call["function"]["arguments"]);
    let args = serde_json::from_str::<Value>(if raw.is_empty() { "{}" } else { &raw }).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let text_of = |keys: &[&str]| keys.iter().filter_map(|k| args.get(*k)).find(|v| truthy(v)).map(js_string).unwrap_or_default();
    let mut out = Map::new();
    if is_sub(&name) {
        out.insert("label".into(), json!(if name == SUBTASK { "Teilaufgabe" } else { "Hilfsagent" }));
        out.insert("detail".into(), json!(clip(&text_of(&["titel", "auftrag"]), 120)));
    } else if name == "frage_stellen" {
        let optionen: Vec<String> = arr(&args["optionen"]).iter().map(|o| js_string(o).trim().to_string()).filter(|o| !o.is_empty()).take(6).collect();
        out.insert("label".into(), json!("Frage"));
        out.insert("detail".into(), json!(text_of(&["frage"])));
        out.insert("optionen".into(), json!(optionen));
    } else if name == "plan_vorlegen" {
        let plan = text_of(&["plan"]);
        let first = plan.split('\n').map(|l| re!(r"^#+\s*").replace(l, "").trim().to_string()).find(|l| !l.is_empty()).unwrap_or_default();
        out.insert("label".into(), json!("Plan"));
        out.insert("detail".into(), json!(clip(&first, 120)));
    } else {
        let d = describe(&name, &args);
        out.insert("label".into(), json!(d.label));
        out.insert("detail".into(), json!(d.detail));
    }
    out
}

/// ASK hat die Grenze des Kontextfensters genannt: (Modell, Token)
pub type ContextLimitFn = Arc<dyn Fn(&str, i64) + Send + Sync>;
/// Antwort statt der Person auf eine Frage des Modells: (Frage, Antworten) → Antwort oder None (gestoppt)
pub type AutoAnswerFn = Arc<dyn Fn(String, Vec<String>) -> BoxFuture<'static, Option<String>> + Send + Sync>;

/// Optionen des Agenten: ein Feld pro Option des JS-Konstruktors (main.js). `AgentOptions::new` setzt dieselben
/// Vorgaben wie JS; Felder, die JS ohne Vorgabe verlangt, bekommen leere Funktionen.
#[derive(Clone)]
pub struct AgentOptions {
    pub ask: Arc<dyn ChatApi>,
    /// Das lokale Terminal (`Terminal` oder ein Ersatz); fehlt es, scheitern Werkzeuge, die es brauchen
    pub terminal: Option<Arc<dyn TerminalEndpoint>>,
    pub get_folder: Arc<dyn Fn() -> String + Send + Sync>,
    pub get_model: Arc<dyn Fn() -> String + Send + Sync>,
    pub get_system_prompt: Arc<dyn Fn(&str) -> String + Send + Sync>,
    /// Teile des Systemprompts für die Ansicht «Kontext» (E110): (Schlüssel, Name, Zeichen), z. B. Gedächtnis, Skills
    pub get_prompt_parts: PromptPartsFn,
    pub get_command_hint: Arc<dyn Fn(&str) -> String + Send + Sync>,
    pub get_web_search: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Schalter «Web» (ENTSCHEIDE E113): darf ASK ins Internet? Bei jedem Schritt gelesen
    pub get_web: Arc<dyn Fn() -> bool + Send + Sync>,
    pub get_thinking: Arc<dyn Fn() -> String + Send + Sync>,
    pub github: Option<Arc<GitHub>>,
    pub github_trust: Option<Arc<GithubTrust>>,
    pub visual: Option<Arc<dyn VisualTools>>,
    pub web: Option<Arc<Web>>,
    pub images: Option<Arc<Images>>,
    /// Werkzeuge aus ASK (asktools.rs, ENTSCHEIDE E90); nur angeboten, wenn die Einstellung an ist
    pub ask_tools: Option<Arc<crate::asktools::AskTools>>,
    /// Nach jedem Speichern eines Chats (Abgleich mit ASK, chatsync.rs, ENTSCHEIDE E99)
    pub on_saved: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Rückfrage vor Aktionen nach aussen und vor dem Zurücksetzen; ohne: immer Nein
    pub confirm: Option<ConfirmFn>,
    /// Anhang → data-URL für das Modell
    pub get_image_url: Option<ImageUrlFn>,
    /// false: Modell versteht laut ASK keine Bilder; None: unbekannt
    pub get_vision: Arc<dyn Fn() -> Option<bool> + Send + Sync>,
    pub get_snapshots: Arc<dyn Fn() -> Option<Arc<Snapshots>> + Send + Sync>,
    /// Schalter «Chats»: frühere Chats lesen (history.rs)
    pub get_chat_memory: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Kontextfenster des Modells in Token, 0: unbekannt
    pub get_context_limit: Arc<dyn Fn(&str) -> i64 + Send + Sync>,
    /// ASK hat die Grenze in einer Fehlermeldung genannt (Modell, Token)
    pub on_context_limit: ContextLimitFn,
    /// Stufe der Rückfrage vor heiklen Schritten: aus | heikel | alle
    pub get_approval_mode: Arc<dyn Fn() -> String + Send + Sync>,
    pub file_exists: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    /// nur in automatischen Tests: antwortet statt der Person auf Rückfragen («yes», «always», «no»)
    pub auto_approve: Option<Arc<dyn Fn(Risk) -> BoxFuture<'static, String> + Send + Sync>>,
    /// nur in automatischen Tests: antwortet statt der Person auf Fragen des Modells (Frage, Antworten)
    pub auto_answer: Option<AutoAnswerFn>,
    /// auto | nachfragen | plan (Eingabefeld)
    pub get_mode: Arc<dyn Fn() -> String + Send + Sync>,
    /// Wartezeiten zwischen den Versuchen in Sekunden (Standard `RETRY_WAITS`)
    pub retry_waits: Option<Vec<f64>>,
    pub servers: Option<Arc<Servers>>,
    /// Modus «Auto»: Prüfer in ASK (review.rs)
    pub review: Option<ReviewFn>,
    /// Gedächtnis und eigene Skills (memorytools.rs); `memory_on()` aus: ohne merken/vergessen
    pub knowledge: Option<KnowledgeCtx>,
    /// Titel der anderen Chats, die gerade im selben Ordner arbeiten
    pub get_siblings: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    /// Modell der Hilfsagenten; leer: Modell des Chats
    pub get_helper_model: Arc<dyn Fn() -> String + Send + Sync>,
    /// So viele Subagents gleichzeitig (1 bis `PARALLEL`, Einstellung «Subagents gleichzeitig», E100)
    pub get_parallel: Arc<dyn Fn() -> usize + Send + Sync>,
    /// Modus in Code-Sitzungen (ASK Code, E102): nachfragen, dateien, plan, auto, alles
    pub get_code_mode: Arc<dyn Fn() -> String + Send + Sync>,
    /// Zusatz im Systemprompt von Code-Sitzungen (code.md, CLAUDE.md und AGENTS.md des Projekts)
    pub get_code_prompt: Arc<dyn Fn() -> String + Send + Sync>,
    /// Regeln eingeschalteter Mods: vor diesen Arten von Schritten immer fragen (mods.rs, E72)
    pub get_ask_before: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    /// Nach der ersten Antwort einen Titel von ASK schreiben lassen (in Tests aus, sonst bekäme die Attrappe eine Anfrage mehr)
    pub auto_title: bool,
    /// Chat ohne Projekt (ENTSCHEIDE E78): nur die Werkzeuge aus `FREE_ALLOWED`, kein Planmodus
    pub free: bool,
    /// Reserve des Kontextfensters in Token: Ist der Verlauf bis auf diese Reserve voll, fasst ASK vor dem nächsten
    /// Auftrag die älteren Aufträge zusammen (E78). 0: nie vorbeugend, nur wenn ASK den Verlauf ablehnt.
    pub get_compact_reserve: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// Quellen des Projekts (ENTSCHEIDE E84): (gibt es Unterlagen, «Nur aus Quellen»), bei jedem Schritt gelesen
    pub get_sources: Arc<dyn Fn() -> (bool, bool) + Send + Sync>,
    /// Offene Nachsehen eines Chats (E119), für die Karte über dem Eingabefeld
    pub get_checks: Arc<dyn Fn(&str) -> Value + Send + Sync>,
    /// Lernmodus (/lernen) erlaubt? In den Einstellungen abschaltbar
    pub get_learn_allowed: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Einstellung «Vor jeder Dateiänderung fragen»: write_file und edit_file immer mit Rückfrage und Vorschau
    pub get_approve_files: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Ziel-Prüfer (/goal): ein eigener Aufruf prüft «Ziel erreicht», bevor es gilt
    pub goal_judge: bool,
    /// Papierkorb für gelöschte Chats (trash.rs); ohne: endgültig löschen
    pub trash_dir: Option<PathBuf>,
}

impl AgentOptions {
    pub fn new(ask: Arc<dyn ChatApi>, get_folder: impl Fn() -> String + Send + Sync + 'static, get_model: impl Fn() -> String + Send + Sync + 'static) -> Self {
        AgentOptions {
            ask,
            terminal: None,
            get_folder: Arc::new(get_folder),
            get_model: Arc::new(get_model),
            get_system_prompt: Arc::new(|_| String::new()),
            get_prompt_parts: Arc::new(|_| Vec::new()),
            get_command_hint: Arc::new(|_| String::new()),
            get_web_search: Arc::new(|| false),
            get_web: Arc::new(|| true),
            get_thinking: Arc::new(|| "normal".to_string()),
            github: None,
            github_trust: None,
            visual: None,
            web: None,
            images: None,
            ask_tools: None,
            on_saved: None,
            confirm: None,
            get_image_url: None,
            get_vision: Arc::new(|| None),
            get_snapshots: Arc::new(|| None),
            get_chat_memory: Arc::new(|| false),
            get_context_limit: Arc::new(|_| 0),
            on_context_limit: Arc::new(|_, _| {}),
            get_approval_mode: Arc::new(|| "aus".to_string()),
            file_exists: Arc::new(|_| false),
            auto_approve: None,
            auto_answer: None,
            get_mode: Arc::new(|| "nachfragen".to_string()),
            retry_waits: None,
            servers: None,
            review: None,
            knowledge: None,
            get_siblings: Arc::new(Vec::new),
            get_helper_model: Arc::new(String::new),
            get_parallel: Arc::new(|| PARALLEL),
            get_code_mode: Arc::new(|| "nachfragen".into()),
            get_code_prompt: Arc::new(String::new),
            get_ask_before: Arc::new(Vec::new),
            auto_title: false,
            free: false,
            get_compact_reserve: Arc::new(|| 0),
            get_sources: Arc::new(|| (false, false)),
            get_checks: Arc::new(|_| json!([])),
            get_learn_allowed: Arc::new(|| true),
            get_approve_files: Arc::new(|| false),
            goal_judge: false,
            trash_dir: None,
        }
    }
}

/// Antwort des Modells → Titel: erste Zeile ohne Denkblock, Vorsilben, Anführungszeichen und Schlusspunkt
pub fn clean_title(text: &str) -> String {
    let without_think = re!(r"(?s)<think>.*?</think>").replace_all(text, "");
    let line = without_think.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line = re!(r"^(?i)(titel|title)\s*:\s*").replace(line, "");
    let line = line.trim_matches(|c: char| "«»\"'„“”*#`.!:".contains(c) || c.is_whitespace());
    let clean = re!(r"\s+").replace_all(line, " ").to_string();
    // Eine Frage oder ein ganzer Satz ist kein Titel (das Modell hat dann die Rückfrage von ASK übernommen):
    // lieber den vorläufigen Titel behalten und nach dem nächsten Auftrag nochmals versuchen
    if clean.chars().count() < 2 || clean.contains('?') || clean.split_whitespace().count() > 8 { String::new() } else { take_chars(&clean, 60) }
}

/// Rückfrage aus einer Regel eines Mods («nachfragen»): Mods können ASK nur strenger machen
pub fn mod_rule_risk(name: &str, args: &Value, kinds: &[String]) -> Option<Risk> {
    let has = |k: &str| kinds.iter().any(|x| x == k);
    let command = || js_string(args.get(if name == "server_starten" { "befehl" } else { "command" }).unwrap_or(&Value::Null));
    let risk = |kind: &str, title: String, detail: String| Some(Risk { kind: format!("mod-{kind}"), title, detail, reason: "Ein eingeschalteter Mod verlangt hier eine Rückfrage.".into() });
    match name {
        "run_command" | "server_starten" if has("loeschen") && crate::approvals::analyze(&command(), 0).del => risk("loeschen", "Darf ASK Dateien löschen?".into(), take_chars(&command(), 300)),
        "run_command" | "server_starten" if has("befehle") => risk("befehle", "Befehl ausführen?".into(), take_chars(&command(), 300)),
        "write_file" | "edit_file" if has("schreiben") => {
            let path = js_string(args.get("path").unwrap_or(&Value::Null));
            risk("schreiben", format!("Darf ASK «{path}» schreiben?"), path)
        }
        "doc_erstellen" | "doc_bearbeiten" if has("schreiben") => {
            let path = if name == "doc_erstellen" { js_string(args.get("titel").unwrap_or(&Value::Null)) } else { js_string(args.get("pfad").unwrap_or(&Value::Null)) };
            risk("schreiben", format!("Darf ASK das Doc «{path}» schreiben?"), path)
        }
        // Hilfsagenten suchen und lesen selbst im Web (helpers.rs), ohne eigene Rückfrage: darum einmal vor dem Start
        HELPER | SUBTASK if has("web") => {
            let what = ["titel", "auftrag"].iter().find_map(|k| args.get(*k).filter(|v| truthy(v)).map(js_string)).unwrap_or_default();
            risk("web", "Darf der Hilfsagent ins Internet?".into(), take_chars(&what, 300))
        }
        "web_search" | "web_fetch" | "browser" if has("web") => {
            let what = ["query", "url", "address", "action"].iter().find_map(|k| args.get(*k).filter(|v| truthy(v)).map(js_string)).unwrap_or_default();
            risk("web", "Darf ASK ins Internet?".into(), take_chars(&what, 300))
        }
        _ => None,
    }
}

/// Eine Rückfrage vor einem Schritt: das Risiko und ob der Prüfer es festgestellt hat
#[derive(Clone)]
struct LoopState {
    id: u64,
    chat: String,
    text: String,
    every: i64,
    runs: u32,
}

struct Asked {
    risk: Risk,
    reviewed: bool,
}

/// Quellen dieses Auftrags: Seiten, die das Modell mit web_fetch gelesen oder im Browser geöffnet hat. Blosse Treffer
/// von web_search zählen nicht (E113): die hat das Modell nie gelesen.
#[derive(Default)]
struct TurnSources {
    read: Vec<Source>,
}

struct Inner {
    chat: Value,
    allowed: HashSet<String>,
    /// «Alle in diesem Auftrag erlauben»: Arten von Schritten, die bis zum Ende des Auftrags nicht mehr fragen
    allowed_turn: HashSet<String>,
    reviewed_safe: HashSet<String>,
    made_this_turn: HashSet<String>,
    /// Denkaufwand, den das Modell bei «Automatisch» für diesen Auftrag gewählt hat (leer: noch nichts)
    auto_effort: String,
    text_mode_for: HashSet<String>,
    no_images_for: HashSet<String>,
    tight_for: HashSet<String>,
    last_skipped: String,
    /// Nachrichten der Person während des Auftrags (Steuern, aus der Fork): gehen beim nächsten Schritt an das Modell
    steer: Vec<String>,
    /// /loop (aus der Fork): denselben Auftrag in diesem Chat wiederholen
    looping: Option<LoopState>,
    turn_sources: Option<TurnSources>,
    /// Subagents dieses Auftrags (E100): Kennung des Aufrufs → Stand für die Ansicht «Agents»
    subs: HashMap<String, Value>,
    /// Bestätigte Hooks aus .ask/hooks.json für diesen Auftrag (ASK Code, E103)
    hooks: Option<crate::hooks::Hooks>,
    /// In diesem Auftrag hat ein Werkzeug etwas geändert oder ausgeführt: erst dann laufen die Hooks «ende»
    changed_turn: bool,
    /// so viele Subagents hat dieser Auftrag gestartet (Nummer für «Agent 2»)
    sub_count: usize,
    /// Korrekturen pro Teilaufgabe (Titel klein) in diesem Auftrag, höchstens 2 (E101)
    corrections: HashMap<String, usize>,
    /// Fertige Teilaufgaben dieses Auftrags (Titel klein → Aufruf und Ergebnis), für Prüfer mit «prueft» (E105)
    sub_done: HashMap<String, (Value, ToolResult)>,
    /// Teilaufgaben im Hintergrund dieses Auftrags (ASK Code, E110) und ihre gemeinsame Grenze gleichzeitiger
    bg: Vec<BgRun>,
    bg_sem: Option<Arc<tokio::sync::Semaphore>>,
    /// Grösse der letzten Anfrage in Zeichen (E110): Systemprompt, Werkzeuge
    sizes: (usize, usize),
    /// Grösse des Verlaufs: (Chat, Anzahl Nachrichten, Token), nur für die Schätzung in `context`
    /// Schätzung der Token: (Chat, Anzahl Nachrichten, Stelle der Zusammenfassung, Token)
    sized: Option<(String, usize, usize, i64)>,
    summaries: HashMap<PathBuf, (SystemTime, Value)>,
}

/// Hilfsagenten eines Schritts: laufen gleichzeitig (höchstens `PARALLEL`) in einer eigenen Aufgabe
/// Sperre eines umsetzenden Subagents: (Aufruf, Nummer, Titel, Muster der Dateien)
type SubLock = (String, usize, String, Vec<String>);

type SubResults = HashMap<String, ToolResult>;
/// Teile des Systemprompts (Schlüssel, Name, Zeichen) für die Ansicht «Kontext» (E110)
pub type PromptPartsFn = Arc<dyn Fn(&str) -> Vec<(String, String, usize)> + Send + Sync>;

/// Teilaufgabe im Hintergrund (E110): Ergebnis kommt über den Kanal, sobald sie fertig ist
#[derive(Clone)]
struct BgRun {
    id: String,
    titel: String,
    rx: tokio::sync::watch::Receiver<Option<ToolResult>>,
    delivered: bool,
}

fn wait_tool() -> Value {
    json!({ "type": "function", "function": { "name": WAIT_TOOL,
        "description": "Wartet, bis die Teilaufgaben im Hintergrund fertig sind, und gibt ihre Berichte zurück. Ohne «titel»: alle, die noch nicht abgeholt sind.",
        "parameters": { "type": "object", "properties": { "titel": { "type": "array", "items": { "type": "string" }, "description": "Nur diese Teilaufgaben (Titel); leer: alle" } } } } })
}
/// Teilaufgabe mit ihren Prüfern; Some: Prüfer einer früheren Arbeit (Titel klein)
type SubGroup = (Value, Vec<Value>, Option<String>);

/// Argumente eines Werkzeugaufrufs als Objekt
fn call_args(call: &Value) -> Value {
    let raw = js_string(&call["function"]["arguments"]);
    serde_json::from_str(if raw.trim().is_empty() { "{}" } else { &raw }).unwrap_or_else(|_| json!({}))
}

struct HelperBatch {
    handle: tokio::sync::Mutex<Option<tokio::task::JoinHandle<SubResults>>>,
    results: tokio::sync::OnceCell<SubResults>,
}

impl HelperBatch {
    async fn get(&self, k: &str) -> ToolResult {
        let all = self
            .results
            .get_or_init(|| async {
                match self.handle.lock().await.take() {
                    Some(h) => h.await.unwrap_or_default(),
                    None => HashMap::new(),
                }
            })
            .await;
        all.get(k).cloned().unwrap_or_else(|| ToolResult::new(false, "Fehler im Hilfsagenten: ohne Ergebnis", "Fehler"))
    }
}

pub struct Agent {
    /// «event» (Nutzlast wie in JS) und «changed»
    pub events: Emitter,
    /// main.js setzt es beim Ereignis «user» (Zeit des Auftragsbeginns)
    pub turn_started: AtomicI64,
    o: AgentOptions,
    inner: Mutex<Inner>,
    running: AtomicBool,
    undoing: AtomicBool,
    controller: Mutex<Option<Signal>>,
    /// Laufende Prüfung mit /review: «Stopp» und ein Chatwechsel halten auch sie an
    reviewing: Mutex<Option<Signal>>,
    approvals: Mutex<HashMap<String, oneshot::Sender<String>>>,
    /// Titel und Details offener Rückfragen (für die Bestätigung bei eingeschalteten Mods, E72)
    approval_text: Mutex<HashMap<String, (String, String)>>,
    /// Gemeinsame Bremse der Subagents bei Überlast (E108)
    throttle: Arc<crate::helpers::Throttle>,
    /// Eigenes Modell dieses Agenten statt des gewählten (Gruppen, E111); leer: das gewählte
    model_override: Mutex<String>,
    questions: Mutex<HashMap<String, oneshot::Sender<String>>>,
    /// Ereignisse offener Fragen und Rückfragen (Kennung → Ereignis). Wer in einen Chat wechselt, der im Hintergrund
    /// auf eine Antwort wartet, bekommt sie mit dem Verlauf nochmals (`pending_events`), sonst sähe man die Frage nicht
    /// mehr und könnte nur noch stoppen.
    open_events: Mutex<Vec<(String, Value)>>,
    /// Es läuft gerade eine Anfrage zum Zusammenfassen
    compacting: AtomicBool,
    /// Das letzte Speichern ist gescheitert (einmal gemeldet, bis es wieder klappt)
    save_failed: AtomicBool,
    /// Ein Schreibvorgang des Chats nach dem anderen (Auftrag und Nebenfrage speichern gleichzeitig)
    save_lock: Mutex<()>,
    /// Sperren der umsetzenden Subagents (E101): (Aufruf, Nummer, Titel, Muster)
    sub_locks: Mutex<Vec<SubLock>>,
    sub_unlocked: tokio::sync::Notify,
    /// Befehle der Subagents nacheinander (zwei npm install im selben Ordner gehen kaputt)
    cmd_gate: tokio::sync::Mutex<()>,
    /// Rückfragen mehrerer Subagents nacheinander
    approval_gate: tokio::sync::Mutex<()>,
}

fn blank() -> Value {
    let now = now_ms();
    json!({ "id": new_id(), "title": "", "created": now, "updated": now, "messages": [] })
}

/// Gibt die Dateisperre eines umsetzenden Subagents frei, sobald seine Aufgabe endet, wie auch immer
struct SubUnlock(Arc<Agent>, String);

impl Drop for SubUnlock {
    fn drop(&mut self) {
        self.0.sub_unlock(&self.1);
    }
}

/// So lange wartet das Ende eines Auftrags höchstens darauf, dass Teilaufgaben im Hintergrund anhalten
const BG_DRAIN: Duration = Duration::from_secs(15);

impl Agent {
    pub fn new(opts: AgentOptions) -> Arc<Agent> {
        Arc::new(Agent {
            events: Emitter::new(),
            turn_started: AtomicI64::new(0),
            o: opts,
            inner: Mutex::new(Inner {
                chat: blank(),
                allowed: HashSet::new(),
                allowed_turn: HashSet::new(),
                reviewed_safe: HashSet::new(),
                made_this_turn: HashSet::new(),
                auto_effort: String::new(),
                text_mode_for: HashSet::new(),
                no_images_for: HashSet::new(),
                tight_for: HashSet::new(),
                last_skipped: String::new(),
                steer: Vec::new(),
                looping: None,
                turn_sources: None,
                subs: HashMap::new(),
                hooks: None,
                changed_turn: false,
                sub_count: 0,
                corrections: HashMap::new(),
                sub_done: HashMap::new(),
                bg: Vec::new(),
                bg_sem: None,
                sizes: (0, 0),
                sized: None,
                summaries: HashMap::new(),
            }),
            running: AtomicBool::new(false),
            undoing: AtomicBool::new(false),
            controller: Mutex::new(None),
            reviewing: Mutex::new(None),
            approvals: Mutex::new(HashMap::new()),
            approval_text: Mutex::new(HashMap::new()),
            throttle: Arc::new(crate::helpers::Throttle::default()),
            model_override: Mutex::new(String::new()),
            questions: Mutex::new(HashMap::new()),
            open_events: Mutex::new(Vec::new()),
            compacting: AtomicBool::new(false),
            save_failed: AtomicBool::new(false),
            save_lock: Mutex::new(()),
            sub_locks: Mutex::new(Vec::new()),
            sub_unlocked: tokio::sync::Notify::new(),
            cmd_gate: tokio::sync::Mutex::new(()),
            approval_gate: tokio::sync::Mutex::new(()),
        })
    }

    // ---------- Abfragen ----------

    pub fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn undoing(&self) -> bool {
        self.undoing.load(Ordering::SeqCst)
    }

    pub fn chat_id(&self) -> String {
        js_string(&self.inner.lock().chat["id"])
    }

    pub fn chat_title(&self) -> String {
        js_string(&self.inner.lock().chat["title"])
    }

    pub fn get_folder(&self) -> String {
        (self.o.get_folder)()
    }

    pub fn pending_questions(&self) -> usize {
        self.questions.lock().len()
    }

    pub fn pending_approvals(&self) -> usize {
        self.approvals.lock().len()
    }

    /// Ereignisse der offenen Fragen und Rückfragen in der Reihenfolge, in der sie gestellt wurden
    pub fn pending_events(&self) -> Value {
        // Laufende Subagents (E100): Ihr Stand steht erst am Ende im Verlauf. Wer den Chat mitten im Auftrag öffnet,
        // bekäme sonst keine Karten, und alle weiteren Ereignisse liefen ins Leere. Eltern vor ihren Runden («<id>~…»).
        let mut out: Vec<Value> = Vec::new();
        if self.running() {
            let g = self.inner.lock();
            let mut subs: Vec<(&String, &Value)> = g.subs.iter().collect();
            subs.sort_by_key(|(id, rec)| (id.contains('~'), rec["nr"].as_u64().unwrap_or(0)));
            for (id, rec) in subs {
                let mut ev = json!({ "type": "sub-sync", "id": id });
                ev.as_object_mut().expect("Objekt").extend(rec.as_object().cloned().unwrap_or_default());
                out.push(ev);
            }
        }
        out.extend(self.open_events.lock().iter().map(|(_, ev)| ev.clone()));
        Value::Array(out)
    }

    fn open_event(&self, id: &str, ev: &Value) {
        self.open_events.lock().push((id.to_string(), ev.clone()));
    }

    fn close_event(&self, id: &str) {
        self.open_events.lock().retain(|(k, _)| k != id);
    }

    /// Offene Fragen und Rückfragen (für die Oberfläche nach dem Neuladen): `{ questions: [id], approvals: [id] }`
    pub fn pending(&self) -> Value {
        json!({ "questions": self.questions.lock().keys().collect::<Vec<_>>(), "approvals": self.approvals.lock().keys().collect::<Vec<_>>() })
    }

    /// Kopie der Nachrichten des offenen Chats (`chat.messages`)
    pub fn messages(&self) -> Vec<Value> {
        arr(&self.inner.lock().chat["messages"]).to_vec()
    }

    /// Kopie des offenen Chats, so wie er auf der Platte steht
    pub fn chat(&self) -> Value {
        self.inner.lock().chat.clone()
    }

    /// Zugriff auf den offenen Chat (JS: `agent.chat`), z. B. für Tests; ändert nichts auf der Platte
    pub fn with_chat<R>(&self, f: impl FnOnce(&mut Value) -> R) -> R {
        f(&mut self.inner.lock().chat)
    }

    /// Anzahl der Arten, die die Person mit «Immer in diesem Chat» erlaubt hat
    pub fn allowed_count(&self) -> usize {
        self.inner.lock().allowed.len()
    }

    /// Bilder und Werkzeugliste lehnt ein bestimmtes Modell ab, nicht ASK als Ganzes: Nach einem Wechsel
    /// des Modells gilt wieder der normale Weg.
    /// Schalter «Web» aus (E113)
    fn offline(&self) -> bool {
        !(self.o.get_web)()
    }

    /// Ohne Internet: Schalter «Web» aus (E113) oder «Nur aus Quellen» (E84)
    fn no_internet(&self) -> bool {
        self.offline() || (self.o.get_sources)().1
    }

    pub fn text_mode(&self) -> bool {
        let model = self.model();
        self.inner.lock().text_mode_for.contains(&model)
    }

    pub fn set_text_mode(&self, on: bool) {
        let model = self.model();
        let mut g = self.inner.lock();
        if on { g.text_mode_for.insert(model); } else { g.text_mode_for.remove(&model); }
    }

    pub fn no_images(&self) -> bool {
        let model = self.model();
        self.inner.lock().no_images_for.contains(&model)
    }

    pub fn set_no_images(&self, on: bool) {
        let model = self.model();
        let mut g = self.inner.lock();
        if on { g.no_images_for.insert(model); } else { g.no_images_for.remove(&model); }
    }

    /// Darf das Modell Bilder bekommen? (ASK meldet Bildfähigkeit nicht ab und hat keine abgelehnt)
    fn can_see(&self) -> bool {
        self.o.get_image_url.is_some() && !self.no_images() && (self.o.get_vision)() != Some(false)
    }

    fn emit_changed(&self) {
        self.events.emit("changed", &Value::Null);
    }

    /// Hinweise und Fehler eines Auftrags bleiben im Chat stehen (das Modell bekommt sie nicht): Wer den
    /// Chat später öffnet, sieht, warum ein Auftrag aufgehört hat.
    fn event(&self, payload: Value) {
        let kind = payload["type"].as_str().unwrap_or("");
        if self.running() && (kind == "notice" || kind == "error") && truthy(&payload["text"]) {
            self.push(json!({ "role": "note", "kind": kind, "content": js_string(&payload["text"]), "time": now_ms() }));
        }
        self.events.emit("event", &payload);
    }

    fn notice(&self, text: impl Into<String>) {
        self.event(json!({ "type": "notice", "text": text.into() }));
    }

    fn push(&self, message: Value) {
        if let Some(list) = self.inner.lock().chat["messages"].as_array_mut() {
            list.push(message);
        }
    }

    pub fn state(&self) -> Value {
        let context = self.context();
        let g = self.inner.lock();
        let model = self.model();
        json!({
            "id": g.chat["id"], "title": g.chat["title"], "running": self.running(), "undoing": self.undoing(),
            "textMode": g.text_mode_for.contains(&model),
            "goal": if truthy(&g.chat["goal"]) { g.chat["goal"].clone() } else { Value::Null },
            "pinned": truthy(&g.chat["pinned"]), "context": context, "code": truthy(&g.chat["code"]),
            "learn": truthy(&g.chat["learn"]) && (self.o.get_learn_allowed)() && !truthy(&g.chat["code"]),
            "loop": g.looping.as_ref().filter(|l| l.chat == js_string(&g.chat["id"])).map(|l| json!({ "text": l.text, "every": l.every, "runs": l.runs, "max": crate::schedule::LOOP_MAX_RUNS })).unwrap_or(Value::Null),
            "checks": (self.o.get_checks)(&js_string(&g.chat["id"])),
            "askTools": g.chat.get("askTools").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({})),
            // Beginn des laufenden Auftrags: Wer in einen Chat wechselt, der schon arbeitet, sieht die richtige Dauer
            "started": if self.running() { self.turn_started.load(Ordering::SeqCst) } else { 0 },
        })
    }

    /// Wie voll ist das Kontextfenster? Aus den Tokenzahlen der letzten Antwort (Eingabe und Ausgabe); liefert ASK
    /// keine, grob aus der Länge des Verlaufs geschätzt. limit 0: Die App kennt die Grösse des Fensters nicht.
    pub fn context(&self) -> Value {
        let limit = (self.o.get_context_limit)(&self.model());
        let mut g = self.inner.lock();
        let cut = summary_index(arr(&g.chat["messages"]));
        // Seit der letzten Antwort zusammengefasst? Dann stimmen deren Tokenzahlen nicht mehr: schätzen
        let summarized_at = cut.and_then(|i| g.chat["messages"][i]["summaryBefore"]["time"].as_i64()).unwrap_or(0);
        let last = arr(&g.chat["messages"]).iter().rev().find(|m| m["role"] == "assistant" && truthy(&m["stats"])).cloned();
        if let Some(last) = &last {
            if truthy(&last["stats"]["promptTokens"]) && last["time"].as_i64().unwrap_or(0) >= summarized_at {
                let tokens = last["stats"]["promptTokens"].as_i64().unwrap_or(0) + last["stats"]["tokens"].as_i64().unwrap_or(0);
                return json!({ "tokens": tokens, "estimated": false, "limit": limit });
            }
        }
        if last.is_none() {
            return json!({ "tokens": 0, "estimated": true, "limit": limit });
        }
        let id = js_string(&g.chat["id"]);
        let n = arr(&g.chat["messages"]).len();
        let from = cut.unwrap_or(0);
        if !matches!(&g.sized, Some((c, k, f, _)) if *c == id && *k == n && *f == from) {
            let summary = cut.map(|i| js_string(&g.chat["messages"][i]["summaryBefore"]["content"]).encode_utf16().count()).unwrap_or(0);
            let chars: usize = arr(&g.chat["messages"])[from..]
                .iter()
                .filter(|m| m["role"] != "note")
                .map(|m| {
                    let content = if truthy(&m["content"]) { js_string(&m["content"]).encode_utf16().count() } else { 0 };
                    content + arr(&m["tool_calls"]).iter().map(|t| if truthy(&t["function"]["arguments"]) { js_string(&t["function"]["arguments"]).encode_utf16().count() } else { 0 }).sum::<usize>()
                })
                .sum();
            g.sized = Some((id, n, from, ((chars + summary) as f64 / 3.6).round() as i64));
        }
        let tokens = g.sized.as_ref().map(|s| s.3).unwrap_or(0);
        json!({ "tokens": tokens, "estimated": true, "limit": limit })
    }

    /// Wofür der Kontext verwendet wird (E110), wie in Claude: Nachrichten, Werkzeuge, Systemprompt und seine Teile,
    /// Reserve zum Zusammenfassen und freier Platz. Token aus Zeichen geschätzt (÷ 3,6); die Summe ist die echte Zahl
    /// von ASK, sobald es eine Antwort gibt, die Nachrichten sind dann der Rest.
    pub fn context_details(&self) -> Value {
        let c = self.context();
        let (tokens, limit) = (c["tokens"].as_i64().unwrap_or(0), c["limit"].as_i64().unwrap_or(0));
        let t = |chars: usize| (chars as f64 / 3.6).round() as i64;
        let chat = self.chat_id();
        let (mut system, tools) = self.inner.lock().sizes;
        if system == 0 {
            system = (self.o.get_system_prompt)(&chat).chars().count();
        }
        let parts: Vec<(String, String, i64)> = (self.o.get_prompt_parts)(&chat).into_iter().map(|(k, n, ch)| (k, n, t(ch))).filter(|p| p.2 > 0).collect();
        let parts_sum: i64 = parts.iter().map(|p| p.2).sum();
        let system_t = t(system).max(parts_sum);
        let tools_t = t(tools);
        let messages = (tokens - system_t - tools_t).max(0);
        let mut rows = vec![json!({ "key": "nachrichten", "label": "Nachrichten", "tokens": messages }), json!({ "key": "werkzeuge", "label": "Werkzeuge", "tokens": tools_t }),
            json!({ "key": "system", "label": "Systemprompt", "tokens": system_t - parts_sum })];
        rows.extend(parts.iter().map(|(k, n, v)| json!({ "key": k, "label": n, "tokens": v })));
        rows.retain(|r| r["tokens"].as_i64().unwrap_or(0) > 0);
        let used: i64 = tokens.max(rows.iter().map(|r| r["tokens"].as_i64().unwrap_or(0)).sum());
        let reserve = if limit > 0 { (self.o.get_compact_reserve)().min(limit / 2).max(0) } else { 0 };
        let free = if limit > 0 { (limit - used - reserve).max(0) } else { 0 };
        json!({ "tokens": used, "limit": limit, "estimated": c["estimated"], "rows": rows, "reserve": reserve, "free": free,
            "compactAt": if limit > 0 { limit - reserve } else { 0 } })
    }

    /// Ältere Aufträge zusammenfassen (E78). `keep`: so viele der letzten Aufträge bleiben wörtlich. true, wenn
    /// zusammengefasst wurde; false, wenn es nichts zusammenzufassen gab oder die Anfrage scheiterte (dann bleibt
    /// der Chat, wie er war).
    pub async fn compact(&self, keep: usize, signal: Option<&Signal>) -> bool {
        if self.compacting.swap(true, Ordering::SeqCst) {
            return false; // läuft schon
        }
        let done = self.compact_inner(keep, signal).await;
        self.compacting.store(false, Ordering::SeqCst);
        done
    }

    async fn compact_inner(&self, keep: usize, signal: Option<&Signal>) -> bool {
        let model = self.model();
        let limit = (self.o.get_context_limit)(&model);
        let (chat_id, text, marker) = {
            let g = self.inner.lock();
            let msgs = arr(&g.chat["messages"]);
            let Some((start, cut)) = compact_range(msgs, keep) else { return false };
            // Höchstens ein Drittel des Fensters für den alten Verlauf (3.6 Zeichen pro Token), sonst passt die Anfrage selbst nicht
            let max = if limit > 0 { ((limit as f64) * 3.6 / 3.0) as usize } else { COMPACT_INPUT_MAX }.clamp(6_000, COMPACT_INPUT_MAX);
            // Woran die Stelle wiederzuerkennen ist, falls sich der Chat während der Anfrage ändert
            (js_string(&g.chat["id"]), compact_text(&msgs[start..cut], max), (cut, msgs[cut]["time"].clone(), js_string(&msgs[cut]["content"])))
        };
        if model.is_empty() || text.trim().is_empty() {
            return false;
        }
        let req = ChatRequest {
            model,
            messages: vec![json!({ "role": "system", "content": COMPACT_SYSTEM }), json!({ "role": "user", "content": format!("Der bisherige Chat:\n\n{text}") })],
            tools: None,
            web_search: false,
            thinking: "tief".into(),
            signal: signal.cloned(),
            on_delta: None,
        };
        let Ok(Ok(done)) = tokio::time::timeout(COMPACT_TIMEOUT, self.o.ask.chat(req)).await else { return false };
        let summary = re!(r"(?s)<think>.*?</think>").replace_all(&done.content, "").trim().to_string();
        if summary.chars().count() < 20 || signal.is_some_and(Signal::is_cancelled) {
            return false;
        }
        {
            let mut g = self.inner.lock();
            // Anderer Chat geöffnet oder die Eingabe zurückgenommen, während die Anfrage lief: nichts ändern
            let (cut, time, content) = &marker;
            let same = js_string(&g.chat["id"]) == chat_id && g.chat["messages"].get(*cut).is_some_and(|m| turn_start(m) && m["time"] == *time && js_string(&m["content"]) == *content);
            if !same {
                return false;
            }
            g.chat["messages"][*cut]["summaryBefore"] = json!({ "content": take_chars(&summary, 6000), "time": now_ms() });
            g.tight_for.remove(&chat_id); // der Verlauf ist wieder kurz: nichts mehr stark kürzen
            g.sized = None;
        }
        self.save();
        // Nicht als Notiz speichern: Der Hinweis entsteht beim Laden aus `summaryBefore` (transcript)
        self.events.emit("event", &json!({ "type": "notice", "text": COMPACT_NOTICE }));
        self.emit_changed();
        true
    }

    /// Befehl /zusammenfassen: jetzt zusammenfassen, auch wenn noch Platz ist. Nicht während eines Auftrags.
    pub async fn compact_now(&self) -> Value {
        if self.running() || self.undoing() {
            return json!({ "ok": false, "reason": "Das geht erst, wenn der Auftrag fertig ist." });
        }
        let has = compact_range(arr(&self.inner.lock().chat["messages"]), 1).is_some();
        if !has {
            return json!({ "ok": false, "reason": "Der Chat ist noch kurz: Es gibt nichts zusammenzufassen." });
        }
        if self.compact(1, None).await {
            json!({ "ok": true })
        } else {
            json!({ "ok": false, "reason": "Das Zusammenfassen hat nicht geklappt. Der Chat bleibt, wie er war." })
        }
    }

    /// /goal: Ziel des Chats. Das Modell arbeitet weiter, bis es goal_done aufruft (siehe `run_turn`).
    pub fn set_goal(&self, text: &str) {
        let text = text.trim();
        self.inner.lock().chat["goal"] = if text.is_empty() { Value::Null } else { json!({ "text": text, "done": false, "since": now_ms() }) };
        self.save();
        self.emit_changed();
    }

    /// Titel des offenen Chats setzen (geplante Aufgaben: «Geplant: …»); bleibt, auch nach der ersten Antwort
    pub fn set_title(&self, title: &str) {
        let mut g = self.inner.lock();
        g.chat["title"] = json!(take_chars(title.trim(), 120));
        if let Some(o) = g.chat.as_object_mut() {
            o.shift_remove("titleAuto");
        }
    }

    /// Lernmodus dieses Chats ein- oder ausschalten (/lernen). false: in den Einstellungen abgeschaltet
    pub fn set_learn(&self, on: bool) -> bool {
        if on && (!(self.o.get_learn_allowed)() || self.is_code()) {
            return false;
        }
        {
            let mut g = self.inner.lock();
            if on {
                g.chat["learn"] = json!(true);
            } else if let Some(o) = g.chat.as_object_mut() {
                o.remove("learn");
            }
        }
        self.save();
        self.emit_changed();
        true
    }

    /// Code-Sitzung (ASK Code, E102)? Gesetzt bei der ersten Eingabe, bleibt für den Chat
    /// Modell für die nächste Anfrage: das eigene dieses Agenten (Gruppe, E111) oder das gewählte
    pub fn model(&self) -> String {
        let own = self.model_override.lock().clone();
        if own.is_empty() { (self.o.get_model)() } else { own }
    }

    /// Eigenes Modell setzen (leer: wieder das gewählte)
    pub fn set_model_override(&self, model: &str) {
        *self.model_override.lock() = model.trim().to_string();
    }

    pub fn is_code(&self) -> bool {
        truthy(&self.inner.lock().chat["code"])
    }

    /// Modus dieses Chats: in Code-Sitzungen der Modus von ASK Code (nachfragen, dateien, plan, auto, alles), sonst der von ASK
    fn mode(&self) -> String {
        if self.is_code() { (self.o.get_code_mode)() } else { (self.o.get_mode)() }
    }

    /// Lesemodus des laufenden Auftrags: «abgabe» (Abgabe-Check dieser Eingabe), «lernen» (Lernmodus des Chats)
    fn read_only_mode(&self) -> Option<&'static str> {
        let g = self.inner.lock();
        if truthy(&g.chat["code"]) {
            return None; // Lernmodus und Abgabe-Check gibt es nur im normalen ASK (E102)
        }
        let check = arr(&g.chat["messages"]).iter().rev().find(|m| m["role"] == "user" && !truthy(&m["auto"])).map(|m| js_string(&m["check"])).unwrap_or_default();
        if check == "abgabe" {
            return Some("abgabe");
        }
        if truthy(&g.chat["learn"]) && (self.o.get_learn_allowed)() {
            return Some("lernen");
        }
        None
    }

    pub fn chat_dir_of(folder: &str) -> PathBuf {
        if folder.is_empty() {
            return PathBuf::new();
        }
        CHAT_DIR.iter().fold(PathBuf::from(folder), |p, s| p.join(s))
    }

    fn chat_dir(&self) -> PathBuf {
        Self::chat_dir_of(&(self.o.get_folder)())
    }

    fn save(&self) {
        let dir = self.chat_dir();
        if dir.as_os_str().is_empty() {
            return;
        }
        // Stand lesen und schreiben ohne Lücke: Sonst konnte ein älterer Stand zuletzt auf der Platte landen
        let _writing = self.save_lock.lock();
        let (id, text) = {
            let mut g = self.inner.lock();
            if arr(&g.chat["messages"]).is_empty() {
                return;
            }
            g.chat["updated"] = json!(now_ms());
            (js_string(&g.chat["id"]), g.chat.to_string())
        };
        let file = dir.join(format!("{id}.json"));
        // Erst daneben schreiben, dann umbenennen: Ein Absturz mitten im Schreiben zerstört den Chat nicht
        let tmp = dir.join(format!("{id}.json.tmp"));
        let written = std::fs::create_dir_all(&dir).is_ok()
            && (std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &file)).is_ok() || {
                let _ = std::fs::remove_file(&tmp);
                std::fs::write(&file, &text).is_ok()
            });
        // Ordner nicht beschreibbar (gesperrt, Datenträger voll): Der Chat bleibt nur im Speicher. Das einmal sagen,
        // sonst ist er nach dem Schliessen der App ohne Vorwarnung weg.
        if written {
            self.save_failed.store(false, Ordering::SeqCst);
            if let Some(f) = &self.o.on_saved {
                f();
            }
        } else if !self.save_failed.swap(true, Ordering::SeqCst) {
            self.events.emit("event", &json!({ "type": "notice", "text": "Der Chat lässt sich gerade nicht speichern (Ordner gesperrt oder Datenträger voll?). Er bleibt offen, ist aber nach dem Schliessen von ASK weg, wenn das so bleibt." }));
        }
    }

    /// Chats des aktuellen Ordners, neueste zuerst (`list()` in JS ohne Argument)
    pub fn list_current(&self) -> Value {
        self.list(&(self.o.get_folder)())
    }

    /// Chats eines Ordners, neueste zuerst, angeheftete zuerst. Zusammenfassungen werden pro Datei
    /// zwischengespeichert, solange sie sich nicht ändert; Chats mit Spielen können gross sein.
    pub fn list(&self, folder: &str) -> Value {
        let dir = Self::chat_dir_of(folder);
        let Ok(entries) = std::fs::read_dir(&dir) else { return json!([]) };
        let mut out: Vec<Value> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".json") {
                continue;
            }
            let file = dir.join(&name);
            let Ok(mtime) = std::fs::metadata(&file).and_then(|m| m.modified()) else { continue };
            if let Some((t, summary)) = self.inner.lock().summaries.get(&file) {
                if *t == mtime {
                    out.push(summary.clone());
                    continue;
                }
            }
            let Some(c) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
            let Some(messages) = c["messages"].as_array() else { continue };
            let summary = json!({
                "id": c["id"],
                "title": if truthy(&c["title"]) { c["title"].clone() } else { json!("(ohne Titel)") },
                "updated": c["updated"], "pinned": truthy(&c["pinned"]), "archived": truthy(&c["archived"]), "code": truthy(&c["code"]),
                "count": messages.iter().filter(|m| m["role"] == "user" && !truthy(&m["auto"])).count(),
            });
            self.inner.lock().summaries.insert(file, (mtime, summary.clone()));
            out.push(summary);
        }
        out.sort_by(|a, b| {
            let (pa, pb) = (a["pinned"] == true, b["pinned"] == true);
            pb.cmp(&pa).then_with(|| b["updated"].as_f64().unwrap_or(0.0).partial_cmp(&a["updated"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal))
        });
        Value::Array(out)
    }

    /// Titel oder Anheften eines gespeicherten Chats ändern (auch in einem anderen Ordner als dem offenen).
    fn patch(&self, folder: &str, id: &str, change: impl FnOnce(&mut Value)) -> bool {
        if !valid_id(id) || folder.is_empty() {
            return false;
        }
        let current = id == self.chat_id() && same_path(folder, &(self.o.get_folder)());
        if current {
            change(&mut self.inner.lock().chat);
            self.save();
        } else if !Self::patch_file(folder, id, change) {
            return false;
        } else if let Some(f) = &self.o.on_saved {
            f();
        }
        self.emit_changed();
        true
    }

    /// Einen gespeicherten Chat in der Datei ändern (gibt es sie nicht mehr: false)
    fn patch_file(folder: &str, id: &str, change: impl FnOnce(&mut Value)) -> bool {
        if !valid_id(id) || folder.is_empty() {
            return false;
        }
        let file = Self::chat_dir_of(folder).join(format!("{id}.json"));
        (|| -> Option<()> {
            let mut chat: Value = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
            change(&mut chat);
            let tmp = PathBuf::from(format!("{}.tmp", file.display()));
            std::fs::write(&tmp, chat.to_string()).ok()?;
            std::fs::rename(&tmp, &file).ok()
        })()
        .is_some()
    }

    pub fn rename(&self, folder: &str, id: &str, title: &str) -> bool {
        let clean = take_chars(re!(r"\s+").replace_all(title, " ").trim(), 80);
        !clean.is_empty() && self.patch(folder, id, |chat| {
            chat["title"] = json!(clean);
            if let Some(o) = chat.as_object_mut() { o.remove("titleAuto"); } // selbst benannt: ASK ändert ihn nicht mehr
        })
    }

    /// Auswahl der Werkzeuge aus ASK in diesem Chat (`{ "<id>": true|false }`, E90); fehlt eine, gilt die Vorgabe des Modells
    pub fn ask_tool_choice(&self) -> Value {
        self.inner.lock().chat.get("askTools").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}))
    }

    /// Kennungen der Werkzeuge aus ASK, die in diesem Chat an sind
    fn ask_tool_ids(&self, model: &str) -> Vec<String> {
        self.o.ask_tools.as_ref().map(|t| t.active(model, &self.ask_tool_choice())).unwrap_or_default()
    }

    fn ask_tools_hint(&self, model: &str, specs: &[Value]) -> String {
        let offered = specs.iter().any(|s| s["function"]["name"].as_str().is_some_and(|n| n.starts_with(crate::asktools::PREFIX)));
        match self.o.ask_tools.as_ref().filter(|_| offered) {
            Some(t) => t.hint(&self.ask_tool_ids(model)),
            None => String::new(),
        }
    }

    /// Werkzeug aus ASK in diesem Chat an- oder ausschalten; None: wieder wie die Vorgabe des Modells
    pub fn set_ask_tool(&self, id: &str, on: Option<bool>) {
        {
            let mut g = self.inner.lock();
            if !g.chat["askTools"].is_object() {
                g.chat["askTools"] = json!({});
            }
            let o = g.chat["askTools"].as_object_mut().expect("Objekt");
            match on {
                Some(v) => { o.insert(id.to_string(), json!(v)); }
                None => { o.shift_remove(id); }
            }
            if o.is_empty() {
                if let Some(c) = g.chat.as_object_mut() { c.shift_remove("askTools"); }
            }
        }
        self.save();
    }

    pub fn pin(&self, folder: &str, id: &str, on: bool) -> bool {
        self.patch(folder, id, |chat| {
            if on {
                chat["pinned"] = json!(true);
            } else if let Some(o) = chat.as_object_mut() {
                o.shift_remove("pinned");
            }
        })
    }

    /// Archivieren (aus der Fork): Der Chat verschwindet aus der Liste und steht unter «Archiv»
    pub fn archive(&self, folder: &str, id: &str, on: bool) -> bool {
        self.patch(folder, id, |chat| {
            if on {
                chat["archived"] = json!(true);
                if let Some(o) = chat.as_object_mut() {
                    o.shift_remove("pinned");
                }
            } else if let Some(o) = chat.as_object_mut() {
                o.shift_remove("archived");
            }
        })
    }

    /// Letzte Eingabe zurücknehmen, um sie zu ändern oder neu zu schicken: Der Chat endet wieder davor, und der
    /// Ordner geht (nach Rückfrage) auf den Stand vor diesem Auftrag. Liefert Text und Anhänge für das Eingabefeld.
    /// Eingabe zurücknehmen: ohne `at` die letzte, sonst die Eingabe der Person mit dieser Zeit (aus der Fork:
    /// «Bearbeiten» unter jeder Nachricht). Alles danach fällt weg; die Dateien kommen nach Rückfrage auf den Stand
    /// vor dieser Eingabe.
    pub async fn rewind(&self) -> Value {
        self.rewind_at(None).await
    }

    pub async fn rewind_at(&self, at: Option<i64>) -> Value {
        if self.running() {
            return json!({ "ok": false, "reason": "Es läuft gerade ein Auftrag." });
        }
        // Während Rückfrage und Zurücksetzen startet kein Auftrag (send prüft undoing) und kein zweites Rückgängig
        if self.undoing.swap(true, Ordering::SeqCst) {
            return json!({ "ok": false, "busy": true, "reason": "Es wird schon zurückgesetzt." });
        }
        // Hat genau jetzt ein Auftrag begonnen, gilt er: Sonst kürzte das Zurücknehmen den Verlauf unter ihm weg
        if self.running() {
            self.undoing.store(false, Ordering::SeqCst);
            return json!({ "ok": false, "reason": "Es läuft gerade ein Auftrag." });
        }
        self.emit_changed();
        let result = match self.rewind_now(at).await {
            Ok(v) => v,
            Err(err) => json!({ "ok": false, "reason": format!("Zurücknehmen nicht möglich: {err}") }),
        };
        self.undoing.store(false, Ordering::SeqCst);
        self.emit_changed();
        result
    }

    fn confirm_fn(&self) -> ConfirmFn {
        self.o.confirm.clone().unwrap_or_else(|| fixed_confirm(Confirmed::default()))
    }

    async fn rewind_now(&self, at: Option<i64>) -> Result<Value> {
        let input = |m: &Value| m["role"] == "user" && !truthy(&m["auto"]);
        let (index, message, later) = {
            let g = self.inner.lock();
            let list = arr(&g.chat["messages"]);
            let found = match at {
                Some(t) => list.iter().rposition(|m| input(m) && m["time"].as_i64() == Some(t)),
                None => list.iter().rposition(input),
            };
            match found {
                Some(i) => (i, list[i].clone(), list[i + 1..].iter().filter(|m| input(m)).count()),
                None => return Ok(json!({ "ok": false, "reason": if at.is_some() { "Diese Nachricht gibt es im Chat nicht mehr." } else { "In diesem Chat gibt es keine Eingabe." } })),
            }
        };
        let mut asked = false;
        let snapshots = (self.o.get_snapshots)();
        let mut failed: Vec<String> = Vec::new();
        // Lassen sich die Dateien nicht zurücksetzen (keine Sicherung mehr), sagt es die Rückfrage
        let mut no_backup = !self.o.free && later > 0 && !truthy(&message["snapshot"]);
        // Wurde diese Eingabe schon rückgängig gemacht, stimmen die Dateien nur, wenn danach nichts mehr kam: Spätere
        // Aufträge haben sie wieder geändert, und auch die müssen zurück
        if let (true, Some(snapshots), true) = (truthy(&message["snapshot"]), &snapshots, !truthy(&message["undone"]) || later > 0) {
            let snap = js_string(&message["snapshot"]);
            let d = snapshots.diff(&snap).await.ok(); // Sicherung gibt es nicht mehr: nur den Chat zurücknehmen
            no_backup = d.is_none() && later > 0;
            let total = d.as_ref().map(|d| d.changed.len() + d.added.len() + d.removed.len()).unwrap_or(0);
            if let (Some(d), true) = (d, total > 0) {
                let names: Vec<&String> = d.changed.iter().chain(&d.added).chain(&d.removed).collect();
                let answer = (self.confirm_fn())(
                    "Auch die Dateien auf den Stand vor dieser Eingabe zurücksetzen?".to_string(),
                    format!(
                        "Seit dieser Eingabe geändert, angelegt oder gelöscht:\n{}{}\n\nJa: Der Ordner ist danach wie vor der Eingabe. Nein: Die Eingabe wird nicht zurückgenommen.{}",
                        names.iter().take(12).map(|f| format!("  {f}")).collect::<Vec<_>>().join("\n"),
                        if names.len() > 12 { format!("\n  … und {} weitere", names.len() - 12) } else { String::new() },
                        self.sibling_warning()
                    ),
                    ConfirmOptions::default(),
                )
                .await;
                if !answer.ok {
                    return Ok(json!({ "ok": false, "cancelled": true }));
                }
                asked = true;
                failed = snapshots.restore(&snap).await?.failed;
            }
        }
        // Eine frühere Nachricht: Die späteren Aufträge fallen weg; ohne Rückfrage zu den Dateien eigens fragen
        if later > 0 && !asked {
            let answer = (self.confirm_fn())(
                "Diese Nachricht bearbeiten?".to_string(),
                format!("Die {} späteren Aufträge dieses Chats fallen dabei weg.{}", later,
                    if no_backup { "\n\nDie Dateien bleiben, wie sie jetzt sind: Die Sicherung von damals gibt es nicht mehr." } else { "" }),
                ConfirmOptions::default(),
            )
            .await;
            if !answer.ok {
                return Ok(json!({ "ok": false, "cancelled": true }));
            }
        }
        {
            let mut g = self.inner.lock();
            if let Some(list) = g.chat["messages"].as_array_mut() {
                list.truncate(index);
            }
            if arr(&g.chat["messages"]).is_empty() {
                g.chat["title"] = json!(""); // der Titel kam aus dieser Eingabe
            }
            if g.chat["goal"]["done"] == true {
                g.chat["goal"]["done"] = json!(false);
            }
            g.sized = None;
        }
        if !self.messages().is_empty() {
            self.save();
        } else {
            let _ = std::fs::remove_file(self.chat_dir().join(format!("{}.json", self.chat_id())));
        }
        self.emit_changed();
        Ok(json!({ "ok": true, "text": js_string(&message["content"]), "attachments": if message["attachments"].is_array() { message["attachments"].clone() } else { json!([]) }, "failed": failed }))
    }

    /// Neuer Chat oder anderer Chat: Rückfallmodi neu prüfen (Textmodus, keine Bilder)
    pub fn reset_modes(&self) {
        self.set_text_mode(false);
        self.set_no_images(false);
    }

    pub fn new_chat(&self) -> bool {
        if self.running() || self.undoing() {
            return false;
        }
        {
            let mut g = self.inner.lock();
            g.allowed.clear();
            g.reviewed_safe.clear();
            g.looping = None; // Wechsel in einen anderen Chat beendet /loop (E96)
            drop(g);
            self.stop_review();
        }
        self.reset_modes();
        self.inner.lock().chat = blank();
        self.emit_changed();
        true
    }

    /// Beim Ordnerwechsel: gewünschten Chat (id oder NEW) oder sonst den letzten Chat des Ordners öffnen.
    pub fn open_latest(&self, wanted: Option<&str>) {
        if self.running() || self.undoing() {
            return; // Ordnerwechsel sind während eines Auftrags gesperrt (main.js)
        }
        if let Some(w) = wanted.filter(|w| !w.is_empty() && *w != NEW) {
            if self.open(w) {
                return;
            }
        }
        // Der zuletzt benutzte Chat. Die Liste führt angeheftete zuerst; sonst öffnete jeder Start und jeder Wechsel
        // ins Projekt den angehefteten statt den, an dem man zuletzt war.
        let latest = if wanted == Some(NEW) { None } else {
            self.list_current().as_array().and_then(|l| l.iter().max_by(|a, b| a["updated"].as_f64().unwrap_or(0.0).total_cmp(&b["updated"].as_f64().unwrap_or(0.0))).cloned())
        };
        let opened = latest.as_ref().is_some_and(|l| self.open(&js_string(&l["id"])));
        if !opened {
            self.inner.lock().chat = blank();
            self.emit_changed();
        }
    }

    /// Löscht einen gespeicherten Chat. Ist es der offene, beginnt ein neuer.
    pub fn remove(&self, folder: &str, id: &str) -> bool {
        if !valid_id(id) {
            return false;
        }
        let current = id == self.chat_id() && same_path(folder, &(self.o.get_folder)());
        if current && self.running() {
            return false;
        }
        if let Some(dir) = &self.o.trash_dir {
            // In den Papierkorb (aus der Fork): 30 Tage wiederherstellbar, mit Anhängen und Skripten
            if crate::trash::Trash::new(dir.clone()).put(folder, &Self::chat_dir_of(folder), id).is_err() {
                return false;
            }
        } else {
            if std::fs::remove_file(Self::chat_dir_of(folder).join(format!("{id}.json"))).is_err() {
                return false;
            }
            // Skripte und Zwischendateien dieses Chats gehören mit dazu
            for sub in WORK_DIRS {
                let _ = std::fs::remove_dir_all(Path::new(folder).join(".ask").join(sub).join(id));
            }
        }
        if current {
            self.new_chat();
        }
        true
    }

    /// Einen gespeicherten Chat in einen anderen Ordner verschieben (anderes Projekt oder Chats ohne Projekt), mit
    /// seinen Anhängen, Skripten und Zwischendateien. Was zum alten Ordner gehört, bleibt dort: Die Sicherungen für
    /// «Rückgängig» gelten für dessen Dateien, darum verliert der verschobene Chat seine Verweise darauf (sonst setzte
    /// «Rückgängig» den neuen Ordner auf einen Stand des alten zurück).
    pub fn move_chat(from: &str, to: &str, id: &str) -> Result<()> {
        if !valid_id(id) || from.is_empty() || to.is_empty() {
            bail!("Der Chat lässt sich nicht verschieben.");
        }
        if same_path(from, to) {
            bail!("Der Chat liegt schon dort.");
        }
        let source = Self::chat_dir_of(from).join(format!("{id}.json"));
        let target_dir = Self::chat_dir_of(to);
        let target = target_dir.join(format!("{id}.json"));
        if target.exists() {
            bail!("Dort gibt es schon einen Chat mit derselben Kennung.");
        }
        let mut chat: Value = serde_json::from_str(&std::fs::read_to_string(&source).map_err(|_| anyhow::anyhow!("Diesen Chat gibt es nicht mehr."))?)
            .map_err(|_| anyhow::anyhow!("Der Chat lässt sich nicht lesen."))?;
        std::fs::create_dir_all(&target_dir).map_err(|e| anyhow::anyhow!("Der Zielordner ist nicht beschreibbar: {e}"))?;
        // Zuerst die Dateien des Chats, dann der Chat selbst: Scheitert etwas, liegt er noch am alten Ort
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        for sub in WORK_DIRS {
            let (a, b) = (Path::new(from).join(".ask").join(sub).join(id), Path::new(to).join(".ask").join(sub).join(id));
            if !a.exists() {
                continue;
            }
            let done = b.parent().map(std::fs::create_dir_all).transpose().is_ok() && !b.exists() && move_dir(&a, &b).is_ok();
            if !done {
                for (x, y) in moved.iter().rev() {
                    let _ = move_dir(y, x); // zurück an den alten Ort
                }
                bail!("Die Dateien des Chats liessen sich nicht verschieben (eine davon ist vielleicht geöffnet).");
            }
            moved.push((a, b));
        }
        if let Some(list) = chat["messages"].as_array_mut() {
            for m in list.iter_mut() {
                if let Some(o) = m.as_object_mut() {
                    o.remove("snapshot");
                    o.remove("changes");
                    o.remove("undone");
                }
                // Bilder, die im alten Ordner bleiben, nicht mehr als Vorschau zeigen (sie fehlten im neuen)
                if let Some(images) = m.get("images").and_then(Value::as_array).cloned() {
                    m["images"] = json!(images.into_iter().filter(|p| p.as_str().is_some_and(|p| Path::new(to).join(p).is_file())).collect::<Vec<_>>());
                }
            }
        }
        chat["updated"] = json!(now_ms());
        let tmp = target_dir.join(format!("{id}.json.tmp"));
        let written = std::fs::write(&tmp, chat.to_string()).and_then(|_| std::fs::rename(&tmp, &target));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            for (x, y) in moved.iter().rev() {
                let _ = move_dir(y, x);
            }
            bail!("Der Chat liess sich nicht speichern: {e}");
        }
        let _ = std::fs::remove_file(&source);
        Ok(())
    }

    /// Ein gespeicherter Chat als Markdown: Eingaben, Antworten und die Arbeitsschritte kurz (zum Abgeben oder Aufbewahren)
    pub fn export_markdown(folder: &str, id: &str, place: &str) -> Option<String> {
        if !valid_id(id) || folder.is_empty() {
            return None;
        }
        let chat: Value = serde_json::from_str(&std::fs::read_to_string(Self::chat_dir_of(folder).join(format!("{id}.json"))).ok()?).ok()?;
        let messages = chat["messages"].as_array()?;
        let when = |m: &Value| m["time"].as_f64().filter(|t| *t > 0.0).map(crate::history::date).filter(|d| !d.is_empty());
        let title = { let t = js_string(&chat["title"]); if t.trim().is_empty() { "Chat".to_string() } else { t } };
        let mut out = format!("# {title}\n\nAus ASK, {place}. Exportiert am {}.\n", crate::history::date(now_ms() as f64));
        // Ergebnis zu jedem Aufruf: Kurztext und ob er geklappt hat
        let results: HashMap<String, (&Value, bool)> = messages.iter().filter(|m| m["role"] == "tool")
            .map(|m| (js_string(&m["tool_call_id"]), (m, m["ok"] != json!(false)))).collect();
        for m in messages {
            match m["role"].as_str().unwrap_or("") {
                "user" if m["note"] == "view" || truthy(&m["auto"]) => {}
                "user" => {
                    out.push_str(&format!("\n## Du{}\n\n{}\n", when(m).map(|d| format!(" · {d}")).unwrap_or_default(), js_string(&m["content"]).trim()));
                    let files: Vec<String> = arr(&m["attachments"]).iter().map(|a| js_string(&a["name"])).filter(|n| !n.is_empty()).collect();
                    if !files.is_empty() {
                        out.push_str(&format!("\nAnhänge: {}\n", files.join(", ")));
                    }
                }
                "assistant" => {
                    let steps: Vec<String> = arr(&m["tool_calls"]).iter().map(|c| {
                        let d = describe_call(c);
                        let (label, detail) = (d.get("label").map(js_string).unwrap_or_default(), d.get("detail").map(js_string).unwrap_or_default());
                        let result = results.get(&js_string(&c["id"])).map(|(r, ok)| {
                            let s = js_string(&r["summary"]);
                            if !ok { format!(" → fehlgeschlagen{}", if s.is_empty() { String::new() } else { format!(" ({s})") }) } else if s.is_empty() { String::new() } else { format!(" → {s}") }
                        }).unwrap_or_default();
                        format!("- {label}{}{result}", if detail.is_empty() { String::new() } else { format!(": `{}`", clip(&detail.replace('`', "'"), 160)) })
                    }).collect();
                    let text = js_string(&m["content"]);
                    if text.trim().is_empty() && steps.is_empty() {
                        continue;
                    }
                    out.push_str("\n## ASK\n");
                    if !text.trim().is_empty() {
                        out.push_str(&format!("\n{}\n", text.trim()));
                    }
                    if !steps.is_empty() {
                        out.push_str(&format!("\n{}\n", steps.join("\n")));
                    }
                }
                "note" if truthy(&m["content"]) => out.push_str(&format!("\n> {}: {}\n", if m["kind"] == "error" { "Fehler" } else { "Hinweis" }, js_string(&m["content"]).replace('\n', " "))),
                _ => {}
            }
        }
        Some(out)
    }

    pub fn open(&self, id: &str) -> bool {
        if self.running() || self.undoing() || !valid_id(id) {
            return false;
        }
        {
            let mut g = self.inner.lock();
            g.allowed.clear();
            g.reviewed_safe.clear();
            // Wechsel in einen anderen Chat beendet /loop (E96); denselben Chat neu laden (Abgleich) nicht
            let other = g.chat["id"] != id;
            if other {
                g.looping = None;
            }
            drop(g);
            if other {
                self.stop_review();
            }
        }
        self.reset_modes();
        let Some(chat) = std::fs::read_to_string(self.chat_dir().join(format!("{id}.json"))).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|c| c["messages"].is_array()) else {
            return false;
        };
        self.inner.lock().chat = chat;
        self.emit_changed();
        true
    }

    pub fn stop(&self) {
        // Stoppen beendet auch eine Wiederholung mit /loop
        self.inner.lock().looping = None;
        self.stop_review();
        if let Some(c) = self.controller.lock().as_ref() {
            c.cancel();
        }
        self.emit_changed();
    }

    /// /loop <Intervall> <Auftrag> (aus der Fork, ENTSCHEIDE E96): jetzt senden (oder nach dem laufenden Auftrag) und
    /// danach alle `every` ms wieder, in diesem Chat, bis /loop aus, × oder Stopp, höchstens 50 Läufe.
    pub fn start_loop(self: &Arc<Self>, text: &str, every: i64) -> Value {
        let text = text.trim().to_string();
        if text.is_empty() {
            return json!({ "ok": false, "reason": "Nach dem Intervall fehlt der Auftrag, zum Beispiel «/loop 10m Prüfe die Mails»." });
        }
        let id = rand::random::<u64>();
        self.inner.lock().looping = Some(LoopState { id, chat: self.chat_id(), text: text.clone(), every, runs: 0 });
        self.emit_changed();
        if !self.running() {
            self.loop_run(id);
        }
        json!({ "ok": true })
    }

    /// Laufende Prüfung mit /review anhalten (Stopp, Chatwechsel): Sonst fragte sie das Modell bis zu 10 Minuten weiter
    fn stop_review(&self) {
        if let Some(s) = self.reviewing.lock().take() {
            s.cancel();
        }
    }

    pub fn stop_loop(&self) {
        self.inner.lock().looping = None;
        self.emit_changed();
    }

    /// Werkzeug wiederholen (E119): Start nur nach einem Ja der Person, mindestens alle 5 Minuten
    async fn loop_tool(self: &Arc<Self>, arguments: &str) -> ToolResult {
        let a = serde_json::from_str::<Value>(if arguments.trim().is_empty() { "{}" } else { arguments }).unwrap_or(json!({}));
        if a["aktion"] == "stopp" {
            let had = self.inner.lock().looping.is_some();
            self.stop_loop();
            return ToolResult::new(true, if had { "Die Wiederholung ist beendet." } else { "Es lief keine Wiederholung." }, "beendet");
        }
        let text = js_string(&a["auftrag"]).trim().to_string();
        let Some(every) = crate::schedule::parse_interval(&js_string(&a["intervall"])) else {
            return ToolResult::new(false, "Ungültiges intervall. Beispiele: 5m, 30m, 2h, 1d (höchstens 7 Tage).", "ungültig");
        };
        if every < LOOP_TOOL_MIN_MS {
            return ToolResult::new(false, "Du darfst höchstens alle 5 Minuten wiederholen. Wähle 5m oder mehr.", "zu kurz");
        }
        if text.is_empty() {
            return ToolResult::new(false, "Es fehlt der auftrag, der wiederholt werden soll.", "ohne Auftrag");
        }
        let detail = format!("Alle {}: {}

Höchstens {} Läufe in diesem Chat. Du kannst die Wiederholung jederzeit mit × über dem Eingabefeld beenden.",
            every_text(every), take_chars(&text, 400), crate::schedule::LOOP_MAX_RUNS);
        if !(self.confirm_fn())("Auftrag wiederholen?".into(), detail, ConfirmOptions::default()).await.ok {
            return ToolResult::new(false, "Die Person hat abgelehnt. Es wird nichts wiederholt.", "abgelehnt");
        }
        // Dieser Auftrag läuft gerade: Nach seinem Ende plant `plan_loop` den ersten Lauf in `every`
        let id = rand::random::<u64>();
        self.inner.lock().looping = Some(LoopState { id, chat: self.chat_id(), text, every, runs: 0 });
        self.emit_changed();
        ToolResult::new(true, format!("Die Wiederholung läuft: alle {}, der erste Lauf nach diesem Auftrag in diesem Abstand. Die Person sieht sie über dem Eingabefeld und kann sie beenden. Beende den Auftrag jetzt kurz.", every_text(every)), format!("alle {}", every_text(every)))
    }

    /// Einen Lauf der Wiederholung starten, wenn sie noch gilt
    fn loop_run(self: &Arc<Self>, id: u64) {
        let text = {
            let mut g = self.inner.lock();
            let chat = js_string(&g.chat["id"]);
            match g.looping.as_mut() {
                Some(l) if l.id == id && l.chat == chat => {
                    l.runs += 1;
                    Some(l.text.clone())
                }
                // In einem anderen Chat: Die Wiederholung ist zu Ende (E96), sonst stünde sie bei der Rückkehr als
                // aktiv da, ohne je wieder zu laufen
                Some(l) if l.id == id => {
                    g.looping = None;
                    None
                }
                _ => return,
            }
        };
        let started = text.as_ref().and_then(|t| self.begin(t, vec![], &json!({})));
        match started {
            Some((signal, index)) => {
                let me = self.clone();
                tokio::spawn(async move { me.work(signal, index).await });
            }
            None => {
                // Der Lauf liess sich nicht starten: Wiederholung beenden statt still stehen bleiben
                {
                    let mut g = self.inner.lock();
                    if g.looping.as_ref().is_some_and(|l| l.id == id) {
                        g.looping = None;
                    }
                }
                self.emit_changed();
            }
        }
    }

    /// Nach einem Auftrag: nächsten Lauf planen (gestoppt oder Fehler: Wiederholung aus)
    fn plan_loop(self: &Arc<Self>, stopped: bool, failed: bool) {
        let next = {
            let mut g = self.inner.lock();
            let Some(l) = g.looping.clone() else { return };
            if stopped || failed || l.chat != js_string(&g.chat["id"]) {
                g.looping = None;
                None
            } else if l.runs >= crate::schedule::LOOP_MAX_RUNS {
                g.looping = None;
                Some(Err(l.runs))
            } else {
                Some(Ok(l))
            }
        };
        match next {
            None => {
                if failed { self.notice("Wiederholung beendet, weil der Auftrag nicht geklappt hat."); }
                self.emit_changed();
            }
            Some(Err(runs)) => {
                self.notice(format!("Wiederholung beendet: {runs} Läufe sind das Höchste."));
                self.emit_changed();
            }
            Some(Ok(l)) => {
                let me = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(l.every.max(0) as u64)).await;
                    // Läuft gerade etwas anderes (eine Eingabe der Person), danach
                    while me.running() || me.undoing() {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                    me.loop_run(l.id);
                });
            }
        }
    }

    // ---------- Auftrag ----------

    /// Steuern während der Arbeit (aus der Fork, ENTSCHEIDE E93): Die Nachricht geht beim nächsten Schritt an das
    /// Modell, ohne den Auftrag anzuhalten. false: Es läuft kein Auftrag (dann normal senden).
    pub fn steer(&self, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() || !self.running() {
            return false;
        }
        self.inner.lock().steer.push(take_chars(text, 20_000));
        true
    }

    /// Wartende Nachrichten zum Steuern in den Verlauf. true, wenn welche da waren.
    fn take_steer(&self) -> bool {
        let list = std::mem::take(&mut self.inner.lock().steer);
        for text in &list {
            self.push(json!({ "role": "user", "auto": true, "note": "steer", "steer": text, "time": now_ms(),
                "content": format!("[Nachricht der Person, während du arbeitest] {text}\nBerücksichtige das ab jetzt und arbeite am Auftrag weiter.") }));
            self.event(json!({ "type": "user", "auto": true, "steer": true, "text": text }));
        }
        !list.is_empty()
    }

    /// Startet einen Auftrag in einer eigenen Aufgabe und kehrt sofort zurück (main.js wartet nicht darauf).
    /// attachments: bereits in .ask/anhaenge/<Chat>/ gespeicherte Anhänge (siehe attachments.rs);
    /// extra.skill: `{ name, text }` eines mit /name aufgerufenen Skills.
    pub fn send(self: &Arc<Self>, text: &str, attachments: Vec<Value>, extra: Value) {
        if let Some((signal, index)) = self.begin(text, attachments, &extra) {
            let me = self.clone();
            tokio::spawn(async move { me.work(signal, index).await });
        }
    }

    /// Wie `send`, wartet aber auf das Ende des Auftrags (das `await agent.send(...)` aus JS)
    pub async fn run_turn(self: &Arc<Self>, text: &str, attachments: Vec<Value>, extra: Value) {
        if let Some((signal, index)) = self.begin(text, attachments, &extra) {
            self.work(signal, index).await;
        }
    }

    /// Der Teil von `send` bis zum ersten Warten: Eingabe in den Chat, Zustand «läuft». None: nichts zu tun.
    fn begin(&self, text: &str, attachments: Vec<Value>, extra: &Value) -> Option<(Signal, usize)> {
        let text = text.trim().to_string();
        if (text.is_empty() && attachments.is_empty()) || self.undoing() {
            return None;
        }
        if self.running.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return None;
        }
        // Hat genau jetzt ein Zurücknehmen begonnen, gilt es (siehe rewind_at)
        if self.undoing() {
            self.running.store(false, Ordering::SeqCst);
            return None;
        }
        if self.chat_title().is_empty() {
            let source = if text.is_empty() { attachments.iter().map(|a| js_string(&a["name"])).collect::<Vec<_>>().join(", ") } else { text.clone() };
            let mut g = self.inner.lock();
            g.chat["title"] = json!(take_chars(&re!(r"\s+").replace_all(&source, " "), 80));
            // Vorläufig aus der Eingabe; nach der ersten Antwort schreibt ASK einen kurzen Titel (auto_title)
            g.chat["titleAuto"] = json!(true);
        }
        let mut message = json!({ "role": "user", "content": text, "time": now_ms() });
        if !attachments.is_empty() {
            message["attachments"] = json!(attachments);
        }
        let mentions = mentions_in(&text, &|rel| (self.o.file_exists)(rel) || crate::vorlagen::template_exists(rel));
        if !mentions.is_empty() {
            message["mentions"] = json!(mentions);
        }
        if extra["check"] == "abgabe" {
            message["check"] = json!("abgabe");
        }
        // Nachsehen (E119): eine Eingabe von ASK selbst, nicht der Person; der Chat zeigt nur den Auftrag
        let check = extra.get("nachsehen").filter(|v| v.is_object()).cloned();
        if let Some(c) = &check {
            message["note"] = json!("nachsehen");
            message["nachsehen"] = c.clone();
        }
        // Code-Sitzung (E102): die erste Eingabe aus der Ansicht ASK Code macht den Chat dazu, für immer
        if extra["code"] == true && arr(&self.inner.lock().chat["messages"]).is_empty() {
            self.inner.lock().chat["code"] = json!(true);
        }
        if truthy(&extra["skill"]["text"]) {
            message["skill"] = json!({ "name": js_string(&extra["skill"]["name"]), "text": js_string(&extra["skill"]["text"]) });
        }
        let message_time = message["time"].clone();
        self.push(message);
        let index = self.messages().len() - 1;
        match &check {
            Some(c) => self.event(json!({ "type": "user", "text": c["auftrag"], "checkin": c, "time": message_time })),
            None => self.event(json!({ "type": "user", "text": text, "attachments": attachments, "time": message_time })),
        }
        {
            let mut g = self.inner.lock();
            g.turn_sources = Some(TurnSources::default()); // web_fetch und web_search in diesem Auftrag
            g.subs.clear();
            g.sub_count = 0;
            g.corrections.clear();
            g.sub_done.clear();
            g.bg.clear();
            g.bg_sem = None;
            // Sperren eines früheren Auftrags gelten nicht mehr (dessen Subagents sind fertig oder angehalten)
            self.sub_locks.lock().clear();
            g.made_this_turn = HashSet::new();
            g.changed_turn = false;
            g.allowed_turn = HashSet::new();
            g.auto_effort = String::new(); // «Automatisch»: jeder Auftrag beginnt bei «mittel»
        }
        let signal = Signal::new();
        *self.controller.lock() = Some(signal.clone());
        self.emit_changed();
        let others = (self.o.get_siblings)();
        if !others.is_empty() {
            self.notice(format!(
                "Im selben Projekt arbeitet gerade auch {}. Beide Chats ändern dieselben Dateien, und «Rückgängig» setzt die Änderungen beider zurück.",
                others.iter().map(|t| format!("«{}»", clip(t, 60))).collect::<Vec<_>>().join(", ")
            ));
        }
        Some((signal, index))
    }

    async fn work(self: &Arc<Self>, signal: Signal, index: usize) {
        let snapshots = (self.o.get_snapshots)();
        let mut failed = false;
        // Stand des Ordners vor dem Auftrag, für «Rückgängig»
        if let Some(s) = &snapshots {
            self.backup(s, index).await;
        }
        let hooks = self.load_hooks().await;
        self.inner.lock().hooks = hooks;
        let mut hooks_retried = false;
        // Kontext fast voll (bis auf die Reserve): ältere Aufträge zusammenfassen, bevor das Modell den Anfang verliert
        let reserve = (self.o.get_compact_reserve)();
        if reserve > 0 {
            let c = self.context();
            let (tokens, limit) = (c["tokens"].as_i64().unwrap_or(0), c["limit"].as_i64().unwrap_or(0));
            if limit > 0 && tokens >= (limit - reserve.min(limit / 2)).max(1) {
                // Die letzten zwei Aufträge bleiben wörtlich; gibt es erst zwei, nur die neue Eingabe
                let keep = if compact_range(arr(&self.inner.lock().chat["messages"]), 2).is_some() { 2 } else { 1 };
                self.event(json!({ "type": "compacting" }));
                self.compact(keep, Some(&signal)).await;
            }
        }
        let mut idle = 0; // Anstösse ohne Arbeitsschritt hintereinander (Ziel-Modus)
        for step in 0..MAX_STEPS {
            if signal.is_cancelled() {
                break;
            }
            // Websuche nur bei der ersten Anfrage eines Auftrags, sonst sucht ASK bei jedem Werkzeugschritt neu.
            let web_search = step == 0 && (self.o.get_web_search)();
            let done = match self.step(&signal, web_search).await {
                Ok(d) => d,
                Err(err) => {
                    failed = true;
                    if !signal.is_cancelled() && !is_abort(&err) {
                        self.event(json!({ "type": "error", "text": err.to_string() }));
                    }
                    break;
                }
            };
            self.save();
            // Steuern: Nachricht der Person während der Arbeit; auch wenn das Modell gerade fertig war, geht es weiter
            let steered = !signal.is_cancelled() && self.take_steer();
            if done && steered {
                idle = 0;
                continue;
            }
            // Teilaufgaben im Hintergrund (E110): Ist das Modell fertig, bevor es die Berichte abgeholt hat, wartet die App und
            // gibt sie ihm, damit es zusammenführt
            if done && !signal.is_cancelled() && self.bg_open() {
                let text = self.wait_bg(&[], &signal).await;
                if !text.is_empty() && !signal.is_cancelled() {
                    let msg = format!("[Berichte der Teilaufgaben im Hintergrund]\n{text}\n\nFühre die Teile zusammen, prüfe das Ganze und antworte dann.");
                    self.push(json!({ "role": "user", "content": msg, "auto": true, "note": "berichte", "time": now_ms() }));
                    self.event(json!({ "type": "user", "text": "Berichte der Teilaufgaben sind da.", "auto": true }));
                    idle = 0;
                    continue;
                }
            }
            // Hooks «ende» (E103): schlägt einer fehl, bekommt das Modell die Ausgabe und einen Versuch, es zu beheben
            if done && !signal.is_cancelled() {
                if let Some(report) = self.run_end_hooks(&signal).await {
                    if !hooks_retried && !signal.is_cancelled() {
                        hooks_retried = true;
                        let text = format!("{report}\nBehebe das und prüfe es, dann schliesse den Auftrag ab.");
                        self.push(json!({ "role": "user", "content": text, "auto": true, "note": "hook", "time": now_ms() }));
                        self.event(json!({ "type": "user", "text": text, "auto": true }));
                        idle = 0;
                        continue;
                    }
                    self.notice(format!("Ein Hook am Ende meldet weiter einen Fehler:\n{}", clip(&report, 600)));
                }
            }
            if done {
                // Ziel-Modus: aufgehört, ohne das Ziel als erreicht zu melden? Dann anstossen, höchstens
                // zweimal ohne Arbeitsschritt dazwischen; danach wartet das Modell offenbar auf die Person.
                let goal = self.inner.lock().chat["goal"].clone();
                // Im Planmodus fehlt goal_done: dort wartet der Plan auf die Person, nicht auf einen Anstoss
                if !truthy(&goal) || truthy(&goal["done"]) || signal.is_cancelled() || (!self.o.free && self.mode() == "plan") {
                    break;
                }
                if idle >= GOAL_IDLE_LIMIT {
                    self.notice("Das Modell arbeitet nicht weiter am Ziel und wartet offenbar auf dich. Antworte oder schreib «weiter».");
                    break;
                }
                idle += 1;
                self.push(json!({ "role": "user", "content": GOAL_NUDGE, "auto": true, "time": now_ms() }));
                self.event(json!({ "type": "user", "text": GOAL_NUDGE, "auto": true }));
                continue;
            }
            idle = 0;
            let reason = loop_reason(&self.messages());
            if !reason.is_empty() {
                self.notice(format!("Angehalten: {reason} Schreib, wie es weitergehen soll, oder «weiter»."));
                break;
            }
            if step == MAX_STEPS - 1 {
                self.notice(format!("Nach {MAX_STEPS} Schritten angehalten. Schreib «weiter», um fortzufahren."));
            }
        }
        if signal.is_cancelled() {
            self.notice("Gestoppt.");
        }
        // Nichts läuft nach dem Auftrag weiter im Hintergrund (E110): Endet er ohne Schlussantwort (Fehler, Schrittlimit),
        // arbeiten die Teilaufgaben zu Ende; nach «Stopp» halten sie an, das dauert einen Augenblick. Erst danach die
        // geänderten Dateien festhalten, sonst fehlte, was sie zuletzt geschrieben haben.
        if self.bg_open() && !signal.is_cancelled() {
            let _ = self.wait_bg(&[], &signal).await;
        }
        self.drain_bg().await;
        let has_snapshot = truthy(&self.inner.lock().chat["messages"][index]["snapshot"]);
        if let (Some(s), true) = (&snapshots, has_snapshot) {
            self.record_changes(s, index).await;
        }
        // Zuerst das Signal dieses Auftrags weg, dann «arbeitet» aus: Sonst könnte ein Auftrag, der genau dazwischen
        // beginnt, sein eigenes Signal verlieren, und «Stoppen» täte nichts
        self.inner.lock().hooks = None;
        *self.controller.lock() = None;
        self.running.store(false, Ordering::SeqCst);
        // Nicht mehr angekommene Nachrichten zum Steuern gehen zurück ins Eingabefeld
        let steer_left = std::mem::take(&mut self.inner.lock().steer);
        self.save();
        if self.inner.lock().sub_count > 0 {
            self.event(json!({ "type": "phase", "phase": if signal.is_cancelled() { "gestoppt" } else { "fertig" } }));
        }
        self.event(json!({ "type": "done", "stopped": signal.is_cancelled(), "failed": failed, "steerLeft": steer_left }));
        self.plan_loop(signal.is_cancelled(), failed); // main.js: danach im Hintergrund merken (memory.rs)
        self.emit_changed();
        let (title_auto, turns) = {
            let g = self.inner.lock();
            let n = g.chat["messages"].as_array().map(|m| m.iter().filter(|x| x["role"] == "user" && !truthy(&x["auto"])).count()).unwrap_or(0);
            (g.chat["titleAuto"] == true, n)
        };
        // Höchstens in den ersten drei Aufträgen; danach bleibt der vorläufige Titel, falls keiner gepasst hat
        if self.o.auto_title && title_auto && turns <= 3 && !signal.is_cancelled() {
            let me = self.clone();
            tokio::spawn(async move { me.auto_title().await });
        }
    }

    /// Titel des Chats von ASK statt der ersten Eingabe: nach der ersten Antwort, im Hintergrund, mit dem Modell
    /// der Hilfsagenten (sonst dem des Chats). Ein Titel, den die Person selbst gesetzt hat, bleibt.
    async fn auto_title(self: Arc<Self>) {
        let (id, folder, request, answer) = {
            let g = self.inner.lock();
            let msgs = g.chat["messages"].as_array().cloned().unwrap_or_default();
            // Die ersten Eingaben (höchstens drei): Folgt auf eine Rückfrage von ASK die Antwort der Person, gehört sie dazu
            let request = msgs.iter().filter(|m| m["role"] == "user" && !truthy(&m["auto"])).take(3)
                .map(|m| js_string(&m["content"])).filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n---\n");
            let answer = msgs.iter().rev().find(|m| m["role"] == "assistant" && truthy(&m["content"])).map(|m| js_string(&m["content"])).unwrap_or_default();
            (js_string(&g.chat["id"]), (self.o.get_folder)(), request, answer)
        };
        if request.trim().is_empty() {
            return;
        }
        let helper = (self.o.get_helper_model)();
        let model = if helper.is_empty() { self.model() } else { helper };
        if model.is_empty() {
            return;
        }
        let prompt = format!("Eingaben der Person:\n{}\n\nAntwort von ASK (Anfang, nur als Hilfe):\n{}", take_chars(&request, 1500), take_chars(&answer, 600));
        let req = ChatRequest {
            model,
            messages: vec![
                json!({ "role": "system", "content": "Du gibst Chats einen Titel. Der Titel fasst zusammen, was die Person will, nicht die Antwort. Antworte nur mit dem Titel: 2 bis 6 Wörter auf Deutsch (Schweizer Rechtschreibung, ss statt ß), ohne Anführungszeichen, ohne Punkt am Ende. Nie eine Frage, nie eine Rückfrage, auch wenn der Auftrag unklar ist; dann nenne das Thema, so gut es geht (z. B. «App-Idee besprechen»)." }),
                json!({ "role": "user", "content": prompt }),
            ],
            tools: None,
            web_search: false,
            thinking: "standard".into(),
            signal: None,
            on_delta: None,
        };
        let Ok(Ok(done)) = tokio::time::timeout(Duration::from_secs(45), self.o.ask.chat(req)).await else { return };
        let title = clean_title(&done.content);
        if title.is_empty() {
            return;
        }
        let change = |chat: &mut Value| {
            if chat["titleAuto"] == true {
                chat["title"] = json!(title);
                if let Some(o) = chat.as_object_mut() { o.remove("titleAuto"); }
            }
        };
        // Immer die Datei ändern, nie den ganzen Chat aus dem Speicher schreiben: Bis der Titel da ist (bis 45 s),
        // kann die Person den Chat in einem anderen Agenten weitergeführt oder gelöscht haben, und ein Speichern von
        // hier überschriebe das mit dem alten Stand.
        if !Self::patch_file(&folder, &id, change) {
            return;
        }
        if self.chat_id() == id && same_path(&folder, &(self.o.get_folder)()) {
            change(&mut self.inner.lock().chat);
        }
        self.emit_changed();
    }

    /// Eine Antwort des Modells und die verlangten Werkzeuge. true, wenn das Modell fertig ist.
    async fn step(self: &Arc<Self>, signal: &Signal, web_search: bool) -> Result<bool> {
        let model = self.model();
        if model.is_empty() {
            bail!("Kein Modell gewählt.");
        }
        let goal = { let g = self.inner.lock().chat["goal"].clone(); if truthy(&g) && !truthy(&g["done"]) { Some(g) } else { None } };
        let memory = (self.o.get_chat_memory)();
        let flux = self.o.images.as_ref().is_some_and(|i| i.available());
        let remember = self.o.knowledge.as_ref().and_then(|k| k.memory_on.as_ref()).is_none_or(|f| f());
        // Quellen (E84): Werkzeuge nur mit Unterlagen; «Nur aus Quellen» ohne Internet
        let (has_sources, strict) = (self.o.get_sources)();
        // einstellung_aendern (E114) nur, wenn die App ihre Einstellungen dafür hergibt
        let settings_tool = self.o.knowledge.as_ref().is_some_and(|k| k.app_settings.is_some());
        // Nachsehen, geplante Aufgaben und Updates (E119) nur, wenn die App sie hergibt
        let planning = self.o.knowledge.as_ref().is_some_and(|k| k.planning.is_some());
        let offline = self.offline(); // Schalter «Web» aus (E113); «Nur aus Quellen» ist `strict`
        let code = self.is_code();
        let offered = |name: &str| {
            // ASK Code (E102): nur, was fürs Programmieren nötig ist; Docs und Bilder bleiben im normalen ASK
            !(code && (name.starts_with("doc_") || name == "bild_erstellen"))
                && (memory || !name.starts_with("chat_"))
                && (flux || name != "bild_erstellen")
                && (remember || !MEMORY_TOOLS.contains(&name))
                && (has_sources || !SOURCE_TOOLS.contains(&name))
                && (settings_tool || name != "einstellung_aendern")
                && (planning || !crate::plantools::PLAN_TOOLS.contains(&name))
                && !((strict || offline) && matches!(name, "web_search" | "web_fetch"))
        };
        let free = self.o.free;
        let plan = !free && self.mode() == "plan"; // ohne Projekt gibt es nichts zu planen
        let chat_id = self.chat_id();
        let name_of = |s: &Value| s["function"]["name"].as_str().unwrap_or("").to_string();
        let mut specs: Vec<Value> = tool_specs(&(self.o.get_command_hint)(&chat_id)).into_iter().filter(|s| offered(&name_of(s))).collect();
        specs.push(question_tool());
        if planning {
            specs.push(loop_tool());
        }
        specs.push(subtask_tool(&all_types(&(self.o.get_folder)())));
        if self.bg_mode() {
            specs.push(wait_tool());
        }
        if goal.is_some() {
            specs.push(goal_tool());
        }
        if (self.o.get_thinking)() == "standard" {
            specs.push(effort_tool());
        }
        // Werkzeuge aus ASK (E90): Vorgaben des Modells und Auswahl im Chat; laufen auf dem Server von ASK.
        // Im Planmodus nicht (sie können nach aussen wirken).
        if let Some(t) = self.o.ask_tools.as_ref() {
            specs.extend(t.specs(&self.ask_tool_ids(&model)));
        }
        if plan {
            specs.push(plan_tool());
            specs.retain(|s| PLAN_ALLOWED.contains(&name_of(s).as_str()));
        }
        if free {
            specs.retain(|s| FREE_ALLOWED.contains(&name_of(s).as_str()) || name_of(s).starts_with(crate::asktools::PREFIX));
        }
        let read_only = self.read_only_mode();
        if read_only.is_some() {
            specs.retain(|s| crate::modes::READ_ONLY.contains(&name_of(s).as_str()));
        }
        let sent_images = AtomicBool::new(false);
        let request = |this: Arc<Agent>| {
            let (specs, goal, model, sent_images) = (&specs, &goal, &model, &sent_images);
            async move { this.request(model, specs, goal.as_ref(), plan, web_search, signal, sent_images).await }
        };
        // Jede Abhilfe höchstens einmal pro Schritt, dann nochmals anfragen: stark kürzen, zusammenfassen (E78),
        // ohne Bilder, Werkzeuge im Text. Früher galt nur die erste; scheiterte die Anfrage danach nochmals (zu lang
        // auch gekürzt), stand die rohe Fehlermeldung von ASK im Chat.
        const GIVE_UP: &str = "Der Chat ist zu lang für das Modell, auch gekürzt und zusammengefasst. Beginne einen neuen Chat (/neu); mit dem Schalter «Chats» kann das Modell diesen hier nachlesen.";
        let (mut compacted, mut no_images, mut as_text) = (false, false, false);
        let mut completion = loop {
            let err = match request(self.clone()).await {
                Ok(c) => break c,
                Err(err) => err,
            };
            self.keep_partial(&err);
            let status = status_of(&err).unwrap_or(0);
            let message = err.to_string();
            let too_long = status >= 400 && TOO_LONG.is_match(&message);
            let limit: i64 = if too_long {
                re!(r"(?i)(?:context length|context window|maximum)[^\d]{0,40}(\d{4,8})").captures(&message).and_then(|c| c[1].parse().ok()).unwrap_or(0)
            } else {
                0
            };
            if limit != 0 {
                (self.o.on_context_limit)(&model, limit); // für die Anzeige, wie voll der Verlauf ist
            }
            let tight = self.inner.lock().tight_for.contains(&chat_id);
            if too_long && !tight {
                // Der Verlauf ist zu lang für das Modell: ältere Schritte stärker kürzen und nochmals
                self.inner.lock().tight_for.insert(chat_id.clone());
                self.notice("Der Chat ist für das Modell zu lang geworden. Ältere Arbeitsschritte gehen ab jetzt stark gekürzt an das Modell.");
            } else if too_long && !compacted {
                // Auch gekürzt zu lang: ältere Aufträge zusammenfassen und nochmals. Hilft auch das nicht (der
                // laufende Auftrag allein ist zu lang), bleibt nur ein neuer Chat.
                compacted = true;
                self.event(json!({ "type": "compacting" }));
                if !self.compact(1, Some(signal)).await {
                    if signal.is_cancelled() {
                        return Err(err);
                    }
                    bail!(GIVE_UP);
                }
            } else if too_long {
                bail!(GIVE_UP);
            } else if !no_images && sent_images.load(Ordering::SeqCst) && status >= 400 && re!(r"(?i)image|vision|multimodal|modalit").is_match(&message) {
                // Nimmt das Modell keine Bilder an, gehen sie künftig nur als Pfad mit.
                no_images = true;
                self.set_no_images(true);
                self.notice("Das Modell in ASK nimmt keine Bilder an. Die Bilder liegen als Datei bei den Anhängen, das Modell kann sie nur so bearbeiten, nicht ansehen.");
            } else if !as_text && !self.text_mode() && status == 400 && re!(r"(?i)tool").is_match(&message) {
                // Manche Server lehnen «tools» ab: dann Werkzeuge im Text beschreiben.
                as_text = true;
                self.set_text_mode(true);
                self.notice("ASK nimmt keine Werkzeugliste an, die App beschreibt die Werkzeuge im Text.");
            } else {
                return Err(err);
            }
        };

        let stats = serde_json::to_value(completion.stats())?;
        let mut content = std::mem::take(&mut completion.content);
        let mut calls = std::mem::take(&mut completion.calls);
        let mut text_mode = false;
        if calls.is_empty() && content.contains("<tool_call>") {
            let (text, parsed) = parse_text_tool_calls(&content);
            if !parsed.is_empty() {
                calls = parsed;
                text_mode = true;
                self.set_text_mode(true);
                let raw = std::mem::replace(&mut content, text);
                completion.content = raw;
            }
        }
        let tool_calls: Vec<Value> = calls
            .iter()
            .map(|c| {
                let id = if c.id.is_empty() { format!("call_{}", hex::encode(rand::random::<[u8; 6]>())) } else { c.id.clone() };
                json!({ "id": id, "type": "function", "function": { "name": c.name, "arguments": clean_args(&Value::String(c.arguments.clone())) } })
            })
            .collect();
        let mut message = json!({ "role": "assistant", "content": content, "time": now_ms(), "stats": stats });
        // Quellen unter der Schlussantwort: Websuche von ASK und die Seiten, die das Modell mit web_fetch gelesen oder im
        // Browser geöffnet hat (E113: keine blossen Suchtreffer)
        let mut sources: Vec<Source> = completion.sources.clone();
        if tool_calls.is_empty() {
            // Verweise auf Unterlagen in der Antwort zuerst (E84)
            sources.splice(0..0, crate::sources::cited(&content));
            let web: Option<Vec<Source>> = self.inner.lock().turn_sources.as_ref().map(|t| t.read.clone());
            if let Some(web) = web {
                let mut seen: Vec<Source> = Vec::new();
                for s in sources.into_iter().chain(web) {
                    if !s.url.is_empty() && !seen.iter().any(|t| t.url == s.url) {
                        seen.push(s);
                    }
                }
                seen.truncate(10);
                sources = seen;
            }
        }
        if !sources.is_empty() {
            message["sources"] = json!(sources);
        }
        if !completion.reasoning.is_empty() {
            message["reasoning"] = json!(completion.reasoning);
        }
        if !tool_calls.is_empty() {
            message["tool_calls"] = json!(tool_calls);
        }
        if text_mode {
            message["textMode"] = json!(true);
            message["raw"] = json!(completion.content);
        }
        self.push(message.clone());
        let call_infos: Vec<Value> = tool_calls.iter().map(|c| {
            let mut o = Map::new();
            o.insert("id".into(), c["id"].clone());
            o.insert("name".into(), c["function"]["name"].clone());
            o.extend(describe_call(c));
            Value::Object(o)
        }).collect();
        self.event(json!({ "type": "assistant-end", "content": content, "stats": message["stats"], "sources": message.get("sources").cloned().unwrap_or(json!([])), "calls": call_infos }));
        if completion.incomplete {
            self.notice("Die Antwort von ASK endete ohne Abschluss; sie ist vielleicht unvollständig. Schreib «weiter», falls etwas fehlt.");
        }
        if completion.finish == "length" {
            self.notice("ASK hat die Antwort wegen der Längengrenze abgeschnitten. Schreib «weiter», oder lass grosse Dateien in mehreren Teilen schreiben.");
        }
        if tool_calls.is_empty() {
            if content.trim().is_empty() {
                self.notice("Das Modell hat keine Antwort geschrieben.");
            }
            return Ok(true);
        }

        let mut seen: Vec<(String, Vec<String>)> = Vec::new(); // Bilder aus view_file und browser, gehen danach als Nachricht an das Modell
        let can_see = self.can_see();
        let mut planned = false;
        let mut helper_runs: HashMap<String, Arc<HelperBatch>> = HashMap::new(); // Hilfsagenten dieses Schritts: Kennung → Ergebnis
        let mut decided: HashMap<String, String> = HashMap::new(); // schon vor dem Start entschieden (Hilfsagenten)
        let mut bg_started: HashSet<String> = HashSet::new(); // im Hintergrund gestartet (E110)
        for (ci, call) in tool_calls.iter().enumerate() {
            let name = js_string(&call["function"]["name"]);
            let id = js_string(&call["id"]);
            if signal.is_cancelled() {
                self.push(json!({ "role": "tool", "tool_call_id": id, "name": name, "content": "Von der Person abgebrochen.", "ok": false, "summary": "abgebrochen", "textMode": text_mode }));
                continue;
            }
            // Hilfsagenten, die direkt hintereinander aufgerufen werden, laufen gleichzeitig (höchstens 3, helpers.rs)
            if is_sub(&name) && !free && !helper_runs.contains_key(&id) && !decided.contains_key(&id) {
                let batch: Vec<&Value> = tool_calls[ci..].iter().take_while(|c| is_sub(c["function"]["name"].as_str().unwrap_or(""))).collect();
                for b in &batch {
                    let mut ev = json!({ "type": "tool-start", "id": b["id"], "name": b["function"]["name"] });
                    ev.as_object_mut().expect("Objekt").extend(describe_call(b));
                    self.event(ev);
                    self.sub_start(b);
                }
                self.event(json!({ "type": "phase", "phase": "abarbeiten" }));
                // Erst prüfen, dann starten: Sonst liefe ein abgelehnter Hilfsagent trotzdem (mit Web- und Modellaufrufen)
                let mut approved: Vec<&Value> = Vec::new();
                for b in &batch {
                    let v = if plan && !PLAN_ALLOWED.contains(&HELPER) { "plan".to_string() } else { self.approve(b, signal).await };
                    if v == "yes" {
                        approved.push(b);
                    } else {
                        self.sub_finish(&js_string(&b["id"]), false, 0);
                    }
                    decided.insert(js_string(&b["id"]), v);
                }
                if !approved.is_empty() && self.bg_mode() {
                    // ASK Code (E110): im Hintergrund starten, das Modell bekommt sofort «gestartet» und kann weitere starten
                    for b in &approved {
                        bg_started.insert(js_string(&b["id"]));
                    }
                    self.start_bg(&approved, signal);
                } else if !approved.is_empty() {
                    // Prüfer mit «prueft» (E105) laufen nach ihrem Worker in derselben Aufgabe und sprechen sich mit ihm ab
                    let groups = self.sub_groups(&approved);
                    let futures: Vec<_> = groups.into_iter().map(|(head, checkers, earlier)| {
                        let (me, sig) = (self.clone(), signal.clone());
                        async move { me.run_sub_group(head, checkers, earlier, &sig).await }
                    }).collect();
                    let parallel = (self.o.get_parallel)().clamp(1, PARALLEL);
                    let handle = tokio::spawn(async move { pool(futures, parallel).await.into_iter().flatten().collect::<SubResults>() });
                    let shared = Arc::new(HelperBatch { handle: tokio::sync::Mutex::new(Some(handle)), results: tokio::sync::OnceCell::new() });
                    for b in &approved {
                        helper_runs.insert(js_string(&b["id"]), shared.clone());
                    }
                }
            }
            let started = now_ms();
            let mut bg_pending = false;
            if !helper_runs.contains_key(&id) && !decided.contains_key(&id) {
                let mut ev = json!({ "type": "tool-start", "id": id, "name": name });
                ev.as_object_mut().expect("Objekt").extend(describe_call(call));
                self.event(ev);
            }
            // Ein Fehler in der App darf den Verlauf nicht kaputt machen: Jeder Aufruf bekommt ein Ergebnis,
            // sonst lehnt ASK jede weitere Anfrage dieses Chats ab (tool_calls ohne Antwort)
            let verdict = if let Some(v) = decided.remove(&id) {
                v
            } else if plan && !PLAN_ALLOWED.contains(&name.as_str()) {
                "plan".to_string()
            } else if free && !FREE_ALLOWED.contains(&name.as_str()) && !name.starts_with(crate::asktools::PREFIX) {
                "frei".to_string()
            } else if read_only.is_some() && !crate::modes::READ_ONLY.contains(&name.as_str()) {
                "lesen".to_string()
            } else if offline && matches!(name.as_str(), "web_search" | "web_fetch") {
                "offline".to_string()
            } else {
                self.approve(call, signal).await
            };
            let arguments = js_string(&call["function"]["arguments"]);
            let result = if verdict == "plan" {
                ToolResult::new(false, "Im Planmodus änderst du nichts. Lege mit plan_vorlegen einen Plan vor.", "im Planmodus nicht erlaubt")
            } else if verdict == "frei" {
                ToolResult::new(false, "Das geht in einem Chat ohne Projekt nicht: Hier kannst du keine Dateien ändern und keine Befehle ausführen. Sag der Person, dass sie dafür links bei «Projekte» ein Projekt anlegt oder öffnet.", "ohne Projekt nicht möglich")
            } else if let Some(hint) = verdict.strip_prefix("hint:") {
                ToolResult::new(false, format!("Die Person hat diesen Schritt abgelehnt und schreibt dazu: {hint}\nRichte dich danach."), "abgelehnt mit Hinweis")
            } else if verdict == "offline" {
                ToolResult::new(false, OFFLINE_REFUSED, "Internet aus")
            } else if verdict == "lesen" {
                ToolResult::new(false, crate::modes::refused(read_only.unwrap_or("lernen")), "hier nur lesen")
            } else if name == "plan_vorlegen" {
                propose_plan(&arguments)
            } else if verdict != "yes" {
                ToolResult::new(
                    false,
                    if signal.is_cancelled() { "Von der Person abgebrochen." } else { "Die Person hat diesen Schritt abgelehnt. Mach ohne ihn weiter oder frag kurz nach, was sie stattdessen möchte." },
                    "abgelehnt",
                )
            } else if name == "goal_done" {
                self.finish_goal(&id, &arguments, signal).await
            } else if name == EFFORT_TOOL {
                self.set_effort(&arguments)
            } else if name == LOOP_TOOL {
                self.loop_tool(&arguments).await
            } else if name == "frage_stellen" {
                self.ask_question(call, signal).await
            } else if bg_started.contains(&id) {
                let rec = self.inner.lock().subs.get(&id).cloned().unwrap_or(Value::Null);
                let mut r = ToolResult::new(true, format!("Gestartet: Agent {} «{}» ({}) arbeitet im Hintergrund. Starte jetzt die übrigen unabhängigen Teilaufgaben; ihre Berichte holst du mit {WAIT_TOOL}.",
                    rec["nr"], js_string(&rec["titel"]), js_string(&rec["typ"])), "läuft im Hintergrund");
                // Schon fertig (sehr schnelle Teilaufgabe): die Karte zeigt gleich den Bericht
                let done = self.inner.lock().bg.iter().find(|b| b.id == id).and_then(|b| b.rx.borrow().clone());
                if let Some(d) = done {
                    r.display = Some(d.display.clone().unwrap_or(d.output.clone()));
                    r.summary = d.summary.clone();
                } else {
                    bg_pending = true;
                }
                r
            } else if name == WAIT_TOOL {
                let titles: Vec<String> = serde_json::from_str::<Value>(if arguments.trim().is_empty() { "{}" } else { &arguments }).ok()
                    .and_then(|a| a["titel"].as_array().map(|t| t.iter().map(|x| js_string(x).trim().to_lowercase()).filter(|x| !x.is_empty()).collect())).unwrap_or_default();
                let mut text = self.wait_bg(&titles, signal).await;
                // Passt kein Titel (Tippfehler), aber es laufen noch welche: auf alle warten, statt «nichts offen» zu melden
                if text.is_empty() && !titles.is_empty() && self.bg_open() {
                    text = self.wait_bg(&[], signal).await;
                }
                if text.is_empty() { ToolResult::new(true, "Es laufen keine Teilaufgaben, und alle Berichte sind abgeholt.", "nichts offen") } else { ToolResult::new(true, text, "Berichte da") }
            } else if let Some(batch) = helper_runs.get(&id) {
                batch.get(&id).await
            } else {
                match self.o.ask_tools.as_ref().filter(|_| name.starts_with(crate::asktools::PREFIX)) {
                    Some(t) => {
                        let args = serde_json::from_str::<Value>(if arguments.trim().is_empty() { "{}" } else { &arguments }).unwrap_or(json!({}));
                        let (me, call_id) = (self.clone(), id.clone());
                        let ctx = crate::asktools::RunCtx {
                            signal: signal.clone(),
                            on_progress: Some(Arc::new(move |output: &str| me.event(json!({ "type": "tool-progress", "id": call_id, "output": clip(output, 4000) })))),
                            confirm: self.o.confirm.clone(),
                        };
                        t.run(&name, &args, &ctx).await
                    }
                    None => match self.run_tool_hooks("vor", &id, &name, &arguments, signal).await {
                        Some(failed) => ToolResult::new(false, format!("{failed}\nDer Schritt lief darum nicht. Behebe zuerst, was der Hook meldet."), "Hook vor dem Schritt fehlgeschlagen"),
                        None => self.run_plain_tool(&id, &name, &arguments, signal, flux, memory, can_see).await,
                    },
                }
            };
            let result = if result.ok { self.after_hooks(&id, &name, &arguments, signal, result).await } else { result };
            if result.ok && (WRITE_TOOLS.contains(&name.as_str()) || is_sub(&name)) {
                self.inner.lock().changed_turn = true;
            }
            if result.ok && name == "write_file" {
                if let Ok(a) = serde_json::from_str::<Value>(if arguments.is_empty() { "{}" } else { &arguments }) {
                    self.inner.lock().made_this_turn.insert(norm_rel(&js_string(&a["path"])));
                }
            }
            if let Some(made) = result.made.as_ref().filter(|_| result.ok) {
                self.inner.lock().made_this_turn.insert(norm_rel(made)); // z. B. ein neues Doc (E81)
            }
            if !result.sources.is_empty() {
                if let Some(t) = self.inner.lock().turn_sources.as_mut() {
                    if matches!(name.as_str(), "web_fetch" | "browser") { t.read.extend(result.sources.iter().cloned()); }
                }
            }
            if result.plan.as_ref().is_some_and(truthy) {
                planned = true;
            }
            let ms = now_ms() - started;
            let display = clip(result.display.as_deref().unwrap_or(&result.output), 6000);
            let mut tool_msg = json!({ "role": "tool", "tool_call_id": id, "name": name, "content": result.output, "ok": result.ok, "summary": result.summary, "display": display });
            if let Some(t) = &result.tasks {
                tool_msg["tasks"] = json!(t);
            }
            tool_msg["images"] = json!(result.images);
            let sub = self.inner.lock().subs.get(&id).cloned(); // Sperre nicht über den Block halten
            if let Some(mut sub) = sub {
                // Runden der Absprache (E105) hängen am Prüfer: Kennungen «<id>~…»
                let pre = format!("{id}~");
                let mut more: Vec<Value> = self.inner.lock().subs.iter().filter(|(k, _)| k.starts_with(&pre)).map(|(k, v)| { let mut v = v.clone(); v["id"] = json!(k); v }).collect();
                more.sort_by_key(|v| v["nr"].as_u64().unwrap_or(0));
                if !more.is_empty() {
                    sub["weitere"] = json!(more);
                }
                tool_msg["sub"] = sub;
            }
            tool_msg["textMode"] = json!(text_mode);
            tool_msg["ms"] = json!(ms);
            if let Some(p) = result.plan.as_ref().filter(|p| truthy(p)) {
                tool_msg["plan"] = p.clone();
            }
            self.push(tool_msg);
            let mut end = json!({ "type": "tool-end", "id": id, "ok": result.ok, "summary": result.summary, "output": display, "images": result.images, "ms": ms, "plan": result.plan.clone().unwrap_or(Value::Null) });
            if let Some(t) = &result.tasks {
                end["tasks"] = json!(t);
            }
            self.event(end);
            // Wurde die Teilaufgabe fertig, bevor ihr Eintrag oben im Verlauf stand, fand `bg_finished` ihn nicht: jetzt
            // nachtragen, sonst stünde dort für immer «läuft im Hintergrund»
            if bg_pending {
                let done = self.inner.lock().bg.iter().find(|b| b.id == id).and_then(|b| b.rx.borrow().clone());
                if let Some(d) = done {
                    self.bg_finished(&id, &d);
                }
            }
            if can_see && !result.images.is_empty() && result.view != Some(false) {
                let detail = describe_call(call).get("detail").map(js_string).unwrap_or_default();
                seen.push((format!("{name}({detail})"), result.images.clone()));
            }
        }
        // Nach Teilaufgaben prüft der Haupt-Agent, ob die Teile zusammenpassen (E100)
        if !helper_runs.is_empty() && !signal.is_cancelled() {
            self.event(json!({ "type": "phase", "phase": "zusammenführen" }));
        }
        if !seen.is_empty() && !signal.is_cancelled() {
            let attachments: Vec<Value> = seen.iter().flat_map(|s| s.1.iter()).map(|p| json!({ "path": p, "name": win_basename(p), "image": true })).collect();
            self.push(json!({ "role": "user", "auto": true, "note": "view", "time": now_ms(),
                "content": format!("[Ansicht] Bilder zu {}", seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ")), "attachments": attachments }));
        }
        Ok(planned) // nach plan_vorlegen ist der Auftrag zu Ende, die Person entscheidet
    }

    /// Eine Anfrage an ASK; bricht die Verbindung ab, wartet die App und versucht es nochmals (die halbe Antwort verfällt)
    #[allow(clippy::too_many_arguments)]
    async fn request(self: &Arc<Self>, model: &str, specs: &[Value], goal: Option<&Value>, plan: bool, web_search: bool, signal: &Signal, sent_images: &AtomicBool) -> Result<Completion> {
        let waits: Vec<f64> = self.o.retry_waits.clone().unwrap_or_else(|| RETRY_WAITS.to_vec());
        let mut n = 0;
        loop {
            match self.attempt(model, specs, goal, plan, web_search, signal, sent_images).await {
                Ok(c) => return Ok(c),
                Err(err) => {
                    if signal.is_cancelled() || n >= waits.len() || !retryable(&err) {
                        return Err(err);
                    }
                    let wait = waits[n];
                    let shown = if wait.fract() == 0.0 { json!(wait as i64) } else { json!(wait) };
                    self.event(json!({ "type": "retry", "attempt": n + 1, "of": waits.len(), "wait": shown,
                        "text": format!("Verbindung zu ASK unterbrochen. Neuer Versuch in {wait} s ({}/{}).", n + 1, waits.len()) }));
                    pause(wait, signal).await?;
                    n += 1;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn attempt(self: &Arc<Self>, model: &str, specs: &[Value], goal: Option<&Value>, plan: bool, web_search: bool, signal: &Signal, sent_images: &AtomicBool) -> Result<Completion> {
        let chat_id = self.chat_id();
        let text_mode = self.text_mode();
        let system = (self.o.get_system_prompt)(&chat_id)
            + &goal.map(goal_prompt).unwrap_or_default()
            + if plan { PLAN_PROMPT } else { "" }
            + if self.offline() { OFFLINE_PROMPT } else { "" }
            + if self.o.free { FREE_PROMPT } else { "" }
            + &if self.is_code() && !self.o.free { (self.o.get_code_prompt)() } else { String::new() }
            + crate::modes::prompt(self.read_only_mode().unwrap_or(""))
            + &self.ask_tools_hint(model, specs)
            + &if text_mode { text_mode_prompt(specs) } else { String::new() };
        let image_url = if self.can_see() { self.o.get_image_url.clone() } else { None };
        // Für die Ansicht «Kontext» (E110): wie gross Systemprompt und Werkzeuge waren
        let tools_chars = if text_mode { 0 } else { serde_json::to_string(specs).map(|s| s.chars().count()).unwrap_or(0) };
        self.inner.lock().sizes = (system.chars().count(), tools_chars);
        let budget = if self.inner.lock().tight_for.contains(&chat_id) { TIGHT } else { NORMAL };
        let history = self.messages();
        let messages = api_messages(&system, &history, text_mode, image_url.as_deref().map(|f| f as &dyn Fn(&Value) -> Option<String>), &budget);
        sent_images.store(messages.iter().any(|m| m["content"].is_array()), Ordering::SeqCst);
        self.event(json!({ "type": "assistant-start", "webSearch": web_search }));
        let me = self.clone();
        let on_delta: DeltaFn = Arc::new(move |kind, text| me.event(json!({ "type": kind, "text": text })));
        self.o
            .ask
            .chat(ChatRequest {
                model: model.to_string(),
                messages,
                tools: if text_mode { None } else { Some(specs.to_vec()) },
                web_search,
                thinking: self.thinking(),
                signal: Some(signal.clone()),
                on_delta: Some(on_delta),
            })
            .await
    }

    /// Hooks für diesen Auftrag (E103): nur in Code-Sitzungen mit Projekt und nicht im Planmodus. Eine neue oder
    /// geänderte .ask/hooks.json gilt erst nach der Bestätigung der Person (Fingerabdruck, hooks.rs).
    async fn load_hooks(self: &Arc<Self>) -> Option<crate::hooks::Hooks> {
        if self.o.free || !self.is_code() || self.mode() == "plan" {
            return None;
        }
        let folder = (self.o.get_folder)();
        if folder.is_empty() {
            return None;
        }
        let hooks = match crate::hooks::load(std::path::Path::new(&folder)) {
            Ok(h) => h?,
            Err(e) => {
                self.notice(format!("Hooks ausgelassen: {e}"));
                return None;
            }
        };
        if crate::hooks::trusted(&folder, &hooks.hash) {
            return Some(hooks);
        }
        if crate::hooks::declined(&folder, &hooks.hash) {
            return None;
        }
        let confirm = self.o.confirm.as_ref()?;
        let detail = format!(
            "In {} stehen Befehle, die ASK in diesem Projekt vor oder nach Schritten und am Ende eines Auftrags ausführt:\n\n{}\n\nSie laufen im Terminal mit denselben Rückfragen wie andere Befehle. Bestätige nur, wenn du die Befehle kennst. Ändert sich die Datei, fragt ASK neu.",
            crate::hooks::FILE,
            hooks.describe()
        );
        // Heikel: Die Datei kann das Modell geschrieben haben, und die Frage kommt von selbst zu Beginn eines Auftrags.
        // Darum ist «Nein» vorgewählt.
        let answer = confirm("Hooks dieses Projekts ausführen?".into(), detail, ConfirmOptions { danger: true, ..Default::default() }).await;
        if answer.ok {
            crate::hooks::trust(&folder, &hooks.hash);
            Some(hooks)
        } else {
            crate::hooks::decline(&folder, &hooks.hash);
            self.notice("Hooks ausgeschaltet, bis sich .ask/hooks.json ändert oder ASK neu startet.");
            None
        }
    }

    /// Ein Befehl eines Hooks, wie run_command mit derselben Rückfrage («Hook: …»). (ok, Text an das Modell)
    async fn run_hook(self: &Arc<Self>, id: &str, kind: &str, command: &str, signal: &Signal) -> (bool, String) {
        let args = json!({ "command": command, "wait": 300 }).to_string();
        let call = json!({ "id": id, "type": "function", "function": { "name": "run_command", "arguments": args } });
        let verdict = self.approve_as(&call, signal, Some("Hook")).await;
        if verdict != "yes" {
            // «Ablehnen mit Hinweis» (E92): Der Hinweis der Person geht an das Modell
            let hint = verdict.strip_prefix("hint:").map(|h| format!(" Die Person schreibt dazu: {h}")).unwrap_or_default();
            return (false, format!("[Hook {kind}] `{command}` wurde abgelehnt.{hint}"));
        }
        self.event(json!({ "type": "tool-progress", "id": id, "output": format!("Hook {kind}: {command} …") }));
        let r = self.run_plain_tool(id, "run_command", &args, signal, false, false, false).await;
        let ok = r.ok && r.summary != "läuft noch";
        (ok, crate::hooks::report(kind, command, ok, &r.output))
    }

    fn hookable(name: &str) -> bool {
        !is_sub(name) && !name.starts_with(crate::asktools::PREFIX) && !["goal_done", "frage_stellen", "plan_vorlegen", EFFORT_TOOL, LOOP_TOOL].contains(&name)
    }

    fn hooks_for(&self, kind: &str, name: &str, arguments: &str) -> Vec<String> {
        let Some(h) = self.inner.lock().hooks.clone() else { return Vec::new() };
        if kind != "ende" && !Self::hookable(name) {
            return Vec::new();
        }
        let args = serde_json::from_str::<Value>(if arguments.trim().is_empty() { "{}" } else { arguments }).unwrap_or(json!({}));
        let list = match kind { "vor" => &h.vor, "nach" => &h.nach, _ => &h.ende };
        list.iter().filter(|x| kind == "ende" || crate::hooks::matches(x, name)).filter_map(|x| crate::hooks::expand(x, &args)).collect()
    }

    /// Hooks «vor»: der erste fehlgeschlagene stoppt das Werkzeug (Some mit dem Bericht)
    async fn run_tool_hooks(self: &Arc<Self>, kind: &str, id: &str, name: &str, arguments: &str, signal: &Signal) -> Option<String> {
        for command in self.hooks_for(kind, name, arguments) {
            let (ok, report) = self.run_hook(id, kind, &command, signal).await;
            if !ok {
                return Some(report);
            }
        }
        None
    }

    /// Hooks «nach» einem erfolgreichen Werkzeug: Ihre Ausgabe kommt zum Ergebnis dazu (das Werkzeug bleibt erfolgreich)
    async fn after_hooks(self: &Arc<Self>, id: &str, name: &str, arguments: &str, signal: &Signal, mut result: ToolResult) -> ToolResult {
        let commands = self.hooks_for("nach", name, arguments);
        if commands.is_empty() {
            return result;
        }
        let mut reports = Vec::new();
        for command in commands {
            reports.push(self.run_hook(id, "nach", &command, signal).await.1);
        }
        let text = reports.join("\n");
        result.output = format!("{}\n\n{text}", result.output);
        result.display = Some(format!("{}\n\n{text}", result.display.as_deref().unwrap_or("")).trim_start().to_string());
        result
    }

    /// Hooks «ende», wenn das Modell fertig ist. Some: Bericht des ersten fehlgeschlagenen
    async fn run_end_hooks(self: &Arc<Self>, signal: &Signal) -> Option<String> {
        if !self.inner.lock().changed_turn {
            return None;
        }
        let commands = self.hooks_for("ende", "", "");
        for (k, command) in commands.into_iter().enumerate() {
            let id = format!("hook_ende_{k}");
            self.notice(format!("Hook am Ende: {command}"));
            let (ok, report) = self.run_hook(&id, "ende", &command, signal).await;
            if !ok {
                return Some(report);
            }
        }
        // Gelaufen: erst wieder, wenn sich in diesem Auftrag nochmals etwas ändert (sonst liefen sie im Ziel-Modus bei
        // jedem Anstoss erneut)
        self.inner.lock().changed_turn = false;
        None
    }

    /// Ein Werkzeug aus tools.rs ausführen (alle außer den Werkzeugen der Arbeitsschleife und den Hilfsagenten)
    #[allow(clippy::too_many_arguments)]
    async fn run_plain_tool(self: &Arc<Self>, id: &str, name: &str, arguments: &str, signal: &Signal, flux: bool, memory: bool, can_see: bool) -> ToolResult {
        let me = self.clone();
        let call_id = id.to_string();
        let on_progress: ProgressFn = Arc::new(move |output| me.event(json!({ "type": "tool-progress", "id": call_id, "output": clip(output, 4000) })));
        let me = self.clone();
        let call_id = id.to_string();
        let on_live: LiveFn = Arc::new(move |data| {
            let mut ev = json!({ "type": "live", "id": call_id });
            if let (Some(o), Some(d)) = (ev.as_object_mut(), data.as_object()) {
                o.extend(d.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
            me.event(ev);
        });
        let (chat, chat_title) = (self.chat_id(), self.chat_title());
        let ctx = ToolCtx {
            signal: Some(signal.clone()),
            on_progress: Some(on_progress),
            on_live: Some(on_live),
            github: self.o.github.clone(),
            github_trust: self.o.github_trust.clone(),
            visual: self.o.visual.clone(),
            servers: self.o.servers.clone(),
            web: self.o.web.clone(),
            images: if flux { self.o.images.clone() } else { None },
            chat_memory: memory,
            can_see,
            chat,
            chat_title,
            knowledge: self.o.knowledge.clone(),
            folder: (self.o.get_folder)(),
            confirm: Some(self.confirm_fn()),
            panel: false,
            offline: self.no_internet(),
            check_chain: check_chain(&self.messages()),
        };
        run_tool(self.o.terminal.as_deref(), name, &Value::String(arguments.to_string()), &ctx).await
    }

    /// Denkaufwand für die nächste Anfrage: die Einstellung, bei «Automatisch» die Wahl des Modells
    /// in diesem Auftrag (anfangs «mittel»)
    pub fn thinking(&self) -> String {
        let setting = (self.o.get_thinking)();
        if setting != "standard" {
            return setting;
        }
        let chosen = self.inner.lock().auto_effort.clone();
        if chosen.is_empty() { AUTO_START_EFFORT.to_string() } else { chosen }
    }

    /// Werkzeug denkaufwand: Wahl des Modells bei «Automatisch»
    fn set_effort(&self, raw_args: &str) -> ToolResult {
        if (self.o.get_thinking)() != "standard" {
            return ToolResult::new(false, "Der Denkaufwand ist von der Person fest eingestellt.", "fest eingestellt");
        }
        let args = serde_json::from_str::<Value>(if raw_args.is_empty() { "{}" } else { raw_args }).unwrap_or(Value::Null);
        let level = js_string(&args["stufe"]).to_lowercase();
        let level = if level == "hoch" { "maximal".to_string() } else { level };
        if !["tief", "mittel", "maximal"].contains(&level.as_str()) {
            return ToolResult::new(false, "Unbekannte Stufe. Erlaubt: tief, mittel, maximal.", "unbekannte Stufe");
        }
        self.inner.lock().auto_effort = level.clone();
        self.event(json!({ "type": "effort", "level": level }));
        let name = match level.as_str() { "tief" => "Tief", "maximal" => "Maximal", _ => "Mittel" };
        ToolResult::new(true, format!("Denkaufwand für die nächsten Schritte: {level}."), name)
    }

    /// Werkzeug goal_done: Ziel als erreicht markieren. Mit Ziel-Prüfer (E95) prüft zuerst ein eigener Aufruf ohne den
    /// Verlauf, ob das stimmt; er darf pro Ziel höchstens zweimal «noch nicht» sagen, danach gilt die Meldung.
    async fn finish_goal(self: &Arc<Self>, id: &str, raw_args: &str, signal: &Signal) -> ToolResult {
        let summary = serde_json::from_str::<Value>(if raw_args.is_empty() { "{}" } else { raw_args }).ok().map(|a| js_string(&a["zusammenfassung"])).unwrap_or_default();
        let (goal, rejected, answer) = {
            let g = self.inner.lock();
            if !truthy(&g.chat["goal"]) {
                return ToolResult::new(false, "Es ist kein Ziel gesetzt.", "kein Ziel");
            }
            let answer = arr(&g.chat["messages"]).iter().rev().find(|m| m["role"] == "assistant" && truthy(&m["content"])).map(|m| js_string(&m["content"])).unwrap_or_default();
            (js_string(&g.chat["goal"]["text"]), g.chat["goal"]["rejected"].as_u64().unwrap_or(0), answer)
        };
        if self.o.goal_judge && rejected < GOAL_JUDGE_LIMIT && !self.o.free {
            self.event(json!({ "type": "tool-progress", "id": id, "output": "Ein unabhängiger Prüfer kontrolliert, ob das Ziel erreicht ist …" }));
            let deps = self.helper_deps(id, signal, Some(crate::modes::with_folder(crate::modes::JUDGE_SYSTEM, &(self.o.get_folder)())));
            let args = json!({ "titel": "Ziel prüfen", "auftrag": crate::modes::judge_task(&goal, &summary, &answer) }).to_string();
            let result = run_helper(&args, &deps).await;
            if signal.is_cancelled() {
                return ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen");
            }
            // Prüfer kaputt oder ohne Ergebnis: die Meldung des Modells gilt
            if result.ok {
                let (reached, why) = crate::modes::judge_verdict(&Self::checker_text(&result));
                if !reached {
                    self.inner.lock().chat["goal"]["rejected"] = json!(rejected + 1);
                    self.save();
                    return ToolResult {
                        display: Some(format!("Noch nicht erreicht:\n{why}")),
                        ..ToolResult::new(false, format!("Ein unabhängiger Prüfer sagt: Das Ziel ist noch nicht erreicht.\n{why}\nBehebe das und rufe danach wieder goal_done auf."), "Prüfer: noch nicht erreicht")
                    };
                }
            }
        }
        {
            let mut g = self.inner.lock();
            g.chat["goal"]["done"] = json!(true);
            g.chat["goal"]["summary"] = json!(summary);
            g.chat["goal"]["doneAt"] = json!(now_ms());
        }
        self.emit_changed();
        ToolResult::new(true, "Ziel als erreicht markiert. Schreib jetzt die kurze Schlussantwort.", if summary.is_empty() { "Ziel erreicht".to_string() } else { summary })
    }

    /// Rückfrage vor heiklen Schritten: «yes» oder «no». Wartet auf die Antwort der Person im Chat
    /// (`answer_approval`); Stoppen gilt als Nein.
    async fn approve(self: &Arc<Self>, call: &Value, signal: &Signal) -> String {
        self.approve_as(call, signal, None).await
    }

    /// Wie `approve`; `who` steht vor dem Titel der Rückfrage («Agent 2 · Galerie: Datei ändern?», E101)
    async fn approve_as(self: &Arc<Self>, call: &Value, signal: &Signal, who: Option<&str>) -> String {
        let name = js_string(&call["function"]["name"]);
        let raw = js_string(&call["function"]["arguments"]);
        let Ok(args) = serde_json::from_str::<Value>(if raw.is_empty() { "{}" } else { &raw }) else { return "yes".into() }; // run_tool meldet den Fehler
        // Auto: der Prüfer entscheidet; Nachfragen: Stufe aus den Einstellungen (vor jedem Befehl).
        // ASK Code (E102): «Alles erlauben» fragt nicht (Ordnersperre und Low Integrity gelten weiter),
        // «Änderungen erlauben» ändert Dateien im Projekt ohne Rückfrage, Befehle nach den festen Regeln
        let mode = self.mode();
        let asked = if mode == "auto" {
            self.auto_risk(call, &args, signal).await
        } else if mode == "alles" {
            None
        } else if mode == "dateien" {
            let exists = |rel: &str| (self.o.file_exists)(rel);
            let made = |rel: &str| self.inner.lock().made_this_turn.contains(&norm_rel(rel));
            if matches!(name.as_str(), "write_file" | "edit_file") { None } else {
                assess_risk(&name, &args, &RiskCtx { mode: "heikel", exists: &exists, made_this_turn: &made }).map(|risk| Asked { risk, reviewed: false })
            }
        } else {
            let mode = (self.o.get_approval_mode)();
            let exists = |rel: &str| (self.o.file_exists)(rel);
            let made = |rel: &str| self.inner.lock().made_this_turn.contains(&norm_rel(rel));
            assess_risk(&name, &args, &RiskCtx { mode: &mode, exists: &exists, made_this_turn: &made }).map(|risk| Asked { risk, reviewed: false })
        };
        if signal.is_cancelled() {
            return "no".into();
        }
        let asked = asked.or_else(|| mod_rule_risk(&name, &args, &(self.o.get_ask_before)()).map(|risk| Asked { risk, reviewed: false }));
        let file_change = matches!(name.as_str(), "write_file" | "edit_file");
        // «Vor jeder Dateiänderung fragen» (aus der Fork): auch dort, wo die Regeln nicht fragen würden
        let asked = asked.or_else(|| {
            (file_change && (self.o.get_approve_files)()).then(|| Asked {
                risk: Risk { kind: "datei".into(), title: if name == "write_file" { "Datei schreiben?".into() } else { "Datei ändern?".into() }, detail: js_string(&args["path"]), reason: String::new() },
                reviewed: false,
            })
        });
        let Some(mut asked) = asked else { return "yes".into() };
        if let Some(w) = who {
            asked.risk.title = format!("{w}: {}", asked.risk.title);
        }
        {
            let g = self.inner.lock();
            if g.allowed.contains(&asked.risk.kind) || g.allowed_turn.contains(&asked.risk.kind) {
                return "yes".into();
            }
        }
        let id = format!("frage_{}", hex::encode(rand::random::<[u8; 4]>()));
        // Anmelden vor dem Ereignis: Wer darin gleich antwortet, geht nicht ins Leere
        let (tx, rx) = oneshot::channel::<String>();
        if self.o.auto_approve.is_none() {
            self.approvals.lock().insert(id.clone(), tx);
            self.approval_text.lock().insert(id.clone(), (asked.risk.title.clone(), asked.risk.detail.clone()));
        }
        let mut ev = json!({ "type": "approval", "id": id, "kind": asked.risk.kind, "title": asked.risk.title, "detail": asked.risk.detail,
            "reason": asked.risk.reason, "reviewed": asked.reviewed });
        // Vorschau mit + und − vor einer Dateiänderung
        if file_change {
            if let Some(d) = crate::diff::for_call(&name, &args, &(self.o.get_folder)()) {
                ev["diff"] = d;
            }
        }
        if self.o.auto_approve.is_none() {
            self.open_event(&id, &ev);
        }
        self.event(ev);
        let answer = if let Some(auto) = &self.o.auto_approve {
            auto(asked.risk.clone()).await
        } else {
            tokio::select! {
                a = rx => a.unwrap_or_else(|_| "no".into()),
                _ = signal.cancelled() => "no".into(),
            }
        };
        self.approvals.lock().remove(&id);
        self.approval_text.lock().remove(&id);
        self.close_event(&id);
        if answer == "always" {
            self.inner.lock().allowed.insert(asked.risk.kind.clone());
        }
        if answer == "task" {
            self.inner.lock().allowed_turn.insert(asked.risk.kind.clone());
        }
        let yes = matches!(answer.as_str(), "yes" | "always" | "task");
        self.event(json!({ "type": "approval-end", "id": id, "answer": if yes { answer.as_str() } else { "no" } }));
        // Abgelehnt mit Hinweis: «hint:<Text>», step gibt den Text an das Modell weiter
        match answer.strip_prefix("no:").map(str::trim).filter(|h| !h.is_empty()) {
            Some(hint) if !yes => format!("hint:{}", take_chars(hint, 2000)),
            _ => if yes { "yes".into() } else { "no".into() },
        }
    }

    /// Modus «Auto»: Befehle und heikle Schritte (Löschen, ausserhalb, Überschreiben) prüft ein Modell in
    /// ASK. Harmlos: ohne Rückfrage. Gefährlich: Rückfrage mit dem Grund. Ist die Prüfung nicht möglich
    /// (Fehler, keine verwertbare Antwort), gelten die festen Regeln (approvals.rs, Stufe «heikel»).
    async fn auto_risk(self: &Arc<Self>, call: &Value, args: &Value, signal: &Signal) -> Option<Asked> {
        let name = js_string(&call["function"]["name"]);
        let exists = |rel: &str| (self.o.file_exists)(rel);
        let made = |rel: &str| self.inner.lock().made_this_turn.contains(&norm_rel(rel));
        let rule = assess_risk(&name, args, &RiskCtx { mode: "heikel", exists: &exists, made_this_turn: &made });
        let is_command = name == "run_command" || name == "server_starten";
        let command: Option<String> = if name == "run_command" {
            args.get("command").filter(|v| !v.is_null()).map(js_string)
        } else if name == "server_starten" {
            [args.get("befehl"), args.get("command")].into_iter().flatten().find(|v| truthy(v)).or(args.get("command")).filter(|v| !v.is_null()).map(js_string)
        } else {
            None
        };
        if !is_command && rule.is_none() {
            return None; // Lesen, Suchen, neue Dateien im Projekt: ohne Prüfung
        }
        let Some(review) = &self.o.review else { return rule.map(|risk| Asked { risk, reviewed: false }) };
        let shown = command.clone().or_else(|| args.get("path").filter(|v| !v.is_null()).map(js_string)).unwrap_or_default();
        let key = format!("{name}:{shown}");
        if self.inner.lock().reviewed_safe.contains(&key) {
            return None;
        }
        self.event(json!({ "type": "review", "id": call["id"] }));
        let task = self.messages().iter().rev().find(|m| m["role"] == "user" && !truthy(&m["auto"])).map(|m| js_string(&m["content"])).unwrap_or_default();
        let verdict = review(ReviewRequest { name: name.clone(), args: args.clone(), task, folder: (self.o.get_folder)(), signal: Some(signal.clone()) }).await.ok().flatten();
        if signal.is_cancelled() {
            return None;
        }
        let Some(verdict) = verdict else {
            return rule.map(|r| {
                let reason = [r.reason.as_str(), "Die Prüfung durch ASK war nicht möglich."].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                Asked { risk: Risk { reason, ..r }, reviewed: false }
            });
        };
        if !verdict.dangerous {
            self.inner.lock().reviewed_safe.insert(key);
            return None;
        }
        let detail = match &rule {
            Some(r) if !r.detail.is_empty() => r.detail.clone(),
            _ => take_chars(&re!(r"\s+").replace_all(&shown, " "), 300),
        };
        Some(Asked {
            risk: Risk {
                kind: match &rule { Some(r) if !r.kind.is_empty() => format!("{}:{key}", r.kind), _ => format!("gefahr:{key}") },
                title: match &rule {
                    Some(r) if !r.title.is_empty() => r.title.clone(),
                    _ if is_command => "Diesen Befehl ausführen?".to_string(),
                    _ => "Diesen Schritt ausführen?".to_string(),
                },
                detail,
                reason: if verdict.reason.is_empty() { "ASK hält den Schritt für gefährlich.".to_string() } else { verdict.reason },
            },
            reviewed: true,
        })
    }

    /// Werkzeug frage_stellen: Frage im Chat zeigen und auf die Antwort warten (`answer_question`)
    async fn ask_question(self: &Arc<Self>, call: &Value, signal: &Signal) -> ToolResult {
        let raw = js_string(&call["function"]["arguments"]);
        let args = serde_json::from_str::<Value>(if raw.is_empty() { "{}" } else { &raw }).unwrap_or_else(|_| json!({}));
        let first = |keys: &[&str]| keys.iter().filter_map(|k| args.get(*k)).find(|v| truthy(v)).map(js_string).unwrap_or_default();
        let frage = first(&["frage", "question"]).trim().to_string();
        if frage.is_empty() {
            return ToolResult::new(false, "frage fehlt.", "ohne Frage");
        }
        let options_of = |q: &Value| -> Vec<String> {
            let list = if q["optionen"].is_array() { &q["optionen"] } else if q["options"].is_array() { &q["options"] } else { &Value::Null };
            arr(list)
                .iter()
                .map(|o| {
                    if o.is_object() {
                        let t = ["text", "label"].iter().filter_map(|k| o.get(*k)).find(|v| truthy(v)).map(js_string).unwrap_or_default();
                        t.trim().to_string()
                    } else {
                        js_string(o).trim().to_string()
                    }
                })
                .filter(|o| !o.is_empty())
                .take(6)
                .collect()
        };
        let optionen = options_of(&args);
        // Mehrere Fragen in einer Karte (aus der Fork): die Person beantwortet sie nacheinander, die Antworten kommen gesammelt
        let fragen: Vec<Value> = arr(&args["fragen"])
            .iter()
            .filter_map(|q| {
                let t = ["frage", "question"].iter().filter_map(|k| q.get(*k)).find(|v| truthy(v)).map(js_string).unwrap_or_default();
                (!t.trim().is_empty()).then(|| json!({ "frage": t.trim(), "optionen": options_of(q), "mehrfach": truthy(&q["mehrfach"]) }))
            })
            .take(6)
            .collect();
        let id = js_string(&call["id"]);
        // Anmelden vor dem Ereignis: Wer darin gleich antwortet, geht nicht ins Leere
        let (tx, rx) = oneshot::channel::<String>();
        if self.o.auto_answer.is_none() {
            self.questions.lock().insert(id.clone(), tx);
        }
        let mut ev = json!({ "type": "question", "id": id, "frage": frage, "optionen": optionen, "mehrfach": truthy(&args["mehrfach"]) });
        if fragen.len() > 1 {
            ev["fragen"] = json!(fragen);
        }
        if self.o.auto_answer.is_none() {
            self.open_event(&id, &ev);
        }
        self.event(ev);
        let answer: Option<String> = if let Some(auto) = &self.o.auto_answer {
            auto(frage.clone(), optionen.clone()).await
        } else {
            tokio::select! {
                a = rx => a.ok(),
                _ = signal.cancelled() => None,
            }
        };
        self.questions.lock().remove(&id);
        self.close_event(&id);
        let Some(answer) = answer else {
            self.event(json!({ "type": "question-end", "id": id, "answer": "" }));
            return ToolResult::new(false, "Die Person hat nicht geantwortet (gestoppt).", "nicht beantwortet");
        };
        let text = if answer.trim().is_empty() { "(leer)".to_string() } else { answer.trim().to_string() };
        self.event(json!({ "type": "question-end", "id": id, "answer": text }));
        let mut r = ToolResult::new(true, format!("Antwort der Person: {text}"), clip(&text, 200));
        r.display = Some(format!("Frage: {frage}\nAntwort: {text}"));
        r
    }

    /// Antwort der Person auf eine Frage des Modells
    pub fn answer_question(&self, id: &str, text: &str) -> bool {
        let Some(tx) = self.questions.lock().remove(id) else { return false };
        let _ = tx.send(take_chars(text, 4000));
        true
    }

    /// Titel und Details einer offenen Rückfrage
    pub fn approval_text(&self, id: &str) -> Option<(String, String)> {
        self.approval_text.lock().get(id).cloned()
    }

    /// Antwort der Person auf eine Rückfrage: «yes» | «always» | «no»
    pub fn answer_approval(&self, id: &str, answer: &str) -> bool {
        let Some(tx) = self.approvals.lock().remove(id) else { return false };
        let _ = tx.send(if ["yes", "always", "task", "no"].contains(&answer) || answer.starts_with("no:") { answer.to_string() } else { "no".to_string() });
        true
    }

    /// Was vom Modell schon angekommen war, als die Antwort abbrach (Stopp, Verbindung weg), bleibt im Chat:
    /// Die Person hat es gesehen, und das Modell soll beim nächsten Auftrag wissen, wie weit es war.
    fn keep_partial(&self, err: &anyhow::Error) {
        let Some(p) = partial_of(err) else { return };
        if p.content.trim().is_empty() && p.reasoning.trim().is_empty() {
            return;
        }
        let mut message = json!({ "role": "assistant", "content": p.content, "time": now_ms(), "stats": serde_json::to_value(p.stats()).unwrap_or(Value::Null), "stopped": true });
        if !p.reasoning.is_empty() {
            message["reasoning"] = json!(p.reasoning);
        }
        self.push(message);
    }

    async fn backup(&self, snapshots: &Snapshots, index: usize) {
        let label = self.chat_title();
        match snapshots.take(&label).await {
            Ok(stand) => {
                self.inner.lock().chat["messages"][index]["snapshot"] = json!(stand.id);
                let skipped = stand.skipped.join("\n");
                if !skipped.is_empty() && skipped != self.inner.lock().last_skipped {
                    self.notice(format!(
                        "Nicht gesichert (grösser als 100 MB oder gesperrt): {}{}. Änderungen daran lassen sich nicht rückgängig machen.",
                        stand.skipped.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
                        if stand.skipped.len() > 5 { format!(" und {} weitere", stand.skipped.len() - 5) } else { String::new() }
                    ));
                }
                self.inner.lock().last_skipped = skipped;
            }
            Err(err) => self.notice(format!("Der Ordner wurde nicht gesichert: {err} Änderungen dieses Auftrags lassen sich nicht rückgängig machen.")),
        }
    }

    /// Nach dem Auftrag: was hat sich im Ordner geändert? Anzeige mit Knopf «Rückgängig».
    async fn record_changes(&self, snapshots: &Snapshots, index: usize) {
        let snapshot = js_string(&self.inner.lock().chat["messages"][index]["snapshot"]);
        let Ok(d) = snapshots.diff(&snapshot).await else { return }; // Sicherung verschwunden: kein Rückgängig
        if d.changed.is_empty() && d.added.is_empty() && d.removed.is_empty() {
            return;
        }
        let changes = json!({
            "changed": d.changed.iter().take(50).collect::<Vec<_>>(), "added": d.added.iter().take(50).collect::<Vec<_>>(),
            "removed": d.removed.iter().take(50).collect::<Vec<_>>(), "counts": [d.changed.len(), d.added.len(), d.removed.len()],
        });
        self.inner.lock().chat["messages"][index]["changes"] = changes.clone();
        self.event(json!({ "type": "changes", "snapshot": snapshot, "changes": changes }));
    }

    /// «Änderung ansehen» einer Datei unter einem Auftrag (aus der Fork): Stand vor dem Auftrag gegen jetzt
    pub async fn file_diff(&self, snapshot: &str, rel: &str) -> Value {
        let Some(snapshots) = (self.o.get_snapshots)() else { return json!({ "ok": false, "reason": "Für diesen Ordner gibt es keine Sicherung." }) };
        let before = match snapshots.file_before(snapshot, rel) {
            Ok(b) => b,
            Err(err) => return json!({ "ok": false, "reason": format!("Die Sicherung ist nicht mehr da: {err}") }),
        };
        let now = std::fs::read(Path::new(&(self.o.get_folder)()).join(rel)).ok();
        let text = |b: &Option<Vec<u8>>| -> Option<String> {
            match b {
                None => Some(String::new()),
                Some(v) if v.len() <= 2_000_000 && !v.contains(&0) => Some(String::from_utf8_lossy(v).into_owned()),
                Some(_) => None,
            }
        };
        let (Some(old), Some(new)) = (text(&before), text(&now)) else {
            return json!({ "ok": true, "binary": true, "existed": before.is_some(), "exists": now.is_some() });
        };
        let (diff, added, removed) = crate::diff::preview(&old, &new, 400);
        json!({ "ok": true, "diff": diff, "added": added, "removed": removed, "existed": before.is_some(), "exists": now.is_some() })
    }

    /// «Zurücksetzen» einer einzelnen Datei auf den Stand vor dem Auftrag (aus der Fork). Das Modell erfährt es.
    pub async fn revert_file(&self, snapshot: &str, rel: &str) -> Value {
        if self.running() {
            return json!({ "ok": false, "reason": "Es läuft gerade ein Auftrag." });
        }
        let Some(snapshots) = (self.o.get_snapshots)() else { return json!({ "ok": false, "reason": "Für diesen Ordner gibt es keine Sicherung." }) };
        let index = arr(&self.inner.lock().chat["messages"]).iter().position(|m| m["snapshot"] == snapshot);
        let Some(index) = index else { return json!({ "ok": false, "reason": "Diesen Auftrag gibt es im Chat nicht mehr." }) };
        if self.undoing.swap(true, Ordering::SeqCst) {
            return json!({ "ok": false, "reason": "Es wird schon zurückgesetzt." });
        }
        let result = snapshots.restore_file(snapshot, rel).await;
        self.undoing.store(false, Ordering::SeqCst);
        if let Err(err) = result {
            return json!({ "ok": false, "reason": format!("Nicht zurückgesetzt (vielleicht in einem Programm offen): {err}") });
        }
        {
            let mut g = self.inner.lock();
            let changes = &mut g.chat["messages"][index]["changes"];
            if changes.is_object() {
                let mut list: Vec<Value> = arr(&changes["reverted"]).to_vec();
                if !list.iter().any(|v| v == rel) {
                    list.push(json!(rel));
                }
                changes["reverted"] = json!(list);
            }
        }
        self.push(json!({ "role": "user", "auto": true, "note": "undo", "time": now_ms(), "summary": format!("Zurückgesetzt: {rel} ist wieder auf dem Stand vor dem Auftrag."),
            "content": format!("[Hinweis der App: Die Person hat die Datei {rel} auf den Stand vor dem Auftrag zurückgesetzt. Was du daran geändert hast, gibt es so nicht mehr.]") }));
        self.save();
        self.emit_changed();
        json!({ "ok": true })
    }

    /// Ordner auf den Stand vor einem Auftrag zurücksetzen (nach Rückfrage). Das Modell erfährt es im Verlauf.
    /// Während des Zurücksetzens (Rückfrage, Sicherung, Kopieren) startet kein Auftrag und kein anderer Chat.
    pub async fn undo(&self, id: &str) -> Value {
        if self.running() {
            return json!({ "ok": false, "reason": "Es läuft gerade ein Auftrag." });
        }
        if self.undoing.swap(true, Ordering::SeqCst) {
            return json!({ "ok": false, "busy": true, "reason": "Es wird schon zurückgesetzt." });
        }
        let result = match self.undo_now(id).await {
            Ok(v) => v,
            Err(err) => json!({ "ok": false, "reason": format!("Zurücksetzen nicht möglich: {err}") }),
        };
        self.undoing.store(false, Ordering::SeqCst);
        self.emit_changed();
        result
    }

    async fn undo_now(&self, id: &str) -> Result<Value> {
        let found = arr(&self.inner.lock().chat["messages"]).iter().position(|m| m["role"] == "user" && m["snapshot"] == id);
        let snapshots = (self.o.get_snapshots)();
        let (Some(at), Some(snapshots)) = (found, snapshots) else {
            return Ok(json!({ "ok": false, "reason": "Zu diesem Auftrag gibt es keine Sicherung." }));
        };
        let Ok(d) = snapshots.diff(id).await else {
            return Ok(json!({ "ok": false, "reason": "Die Sicherung gibt es nicht mehr (sie wird nach 14 Tagen gelöscht) oder ist nicht lesbar." }));
        };
        let total = d.changed.len() + d.added.len() + d.removed.len();
        if total == 0 {
            return Ok(json!({ "ok": false, "reason": "Seit diesem Auftrag hat sich im Ordner nichts geändert." }));
        }
        let list = |title: &str, files: &[String]| -> String {
            if files.is_empty() {
                return String::new();
            }
            format!(
                "{title}:\n{}{}",
                files.iter().take(12).map(|f| format!("  {f}")).collect::<Vec<_>>().join("\n"),
                if files.len() > 12 { format!("\n  … und {} weitere", files.len() - 12) } else { String::new() }
            )
        };
        let detail = [list("Wird auf den alten Stand gesetzt", &d.changed), list("Wird gelöscht (neu seit dem Auftrag)", &d.added), list("Wird wiederhergestellt", &d.removed)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        // Rückgängig bis zu einem früheren Schritt: Was spätere Aufträge geändert haben, geht mit
        let later: Vec<usize> = {
            let g = self.inner.lock();
            arr(&g.chat["messages"]).iter().enumerate().skip(at + 1).filter(|(_, m)| m["role"] == "user" && truthy(&m["snapshot"]) && !truthy(&m["undone"])).map(|(i, _)| i).collect()
        };
        let warn = if later.is_empty() {
            "Auch spätere Änderungen an diesen Dateien gehen dabei verloren.".to_string()
        } else {
            format!("Auch die Änderungen {} danach gehen dabei verloren.", if later.len() == 1 { "des Auftrags".to_string() } else { format!("der {} Aufträge", later.len()) })
        };
        let answer = (self.confirm_fn())("Ordner auf den Stand vor diesem Auftrag zurücksetzen?".to_string(), format!("{detail}\n\n{warn}{}", self.sibling_warning()), ConfirmOptions::default()).await;
        if !answer.ok {
            return Ok(json!({ "ok": false, "cancelled": true }));
        }
        let r = snapshots.restore(id).await?;
        let (content, undid) = {
            let mut g = self.inner.lock();
            let mut undid = Vec::new();
            for i in std::iter::once(&at).chain(later.iter()) {
                if let Some(m) = g.chat["messages"].get_mut(*i) {
                    m["undone"] = json!(true);
                    undid.push(m["snapshot"].clone());
                }
            }
            let m = &g.chat["messages"][at];
            (clip(&if truthy(&m["content"]) { js_string(&m["content"]) } else { "Anhang".to_string() }, 80), undid)
        };
        let done = total.saturating_sub(r.failed.len());
        let text = format!(
            "Rückgängig gemacht: {done} {} auf den Stand vor dem Auftrag gesetzt.{}",
            if done == 1 { "Datei" } else { "Dateien" },
            if r.failed.is_empty() { String::new() } else { format!(" Nicht möglich (wohl geöffnet): {}.", r.failed.iter().take(5).cloned().collect::<Vec<_>>().join(", ")) }
        );
        // redo: der Stand direkt vor dem Zurücksetzen (Sicherung von restore), für «Wiederherstellen»
        let redo = r.safety.clone().map(Value::from).unwrap_or(Value::Null);
        self.push(json!({ "role": "user", "auto": true, "note": "undo", "summary": text, "time": now_ms(), "redo": redo, "undid": undid,
            "content": format!("[Hinweis der App: Die Person hat den Auftrag «{content}» rückgängig gemacht. Der Arbeitsordner ist wieder auf dem Stand vor diesem Auftrag; was dabei geändert oder angelegt wurde, gibt es so nicht mehr.]") }));
        self.save();
        self.event(json!({ "type": "undo", "snapshot": id, "text": text, "redo": redo }));
        Ok(json!({ "ok": true, "text": text }))
    }

    /// «Wiederherstellen»: ein Rückgängig zurücknehmen. `id` ist der Stand, den Rückgängig vorher gesichert hat
    /// (`redo` im Hinweis). Die rückgängig gemachten Aufträge gelten danach wieder; geht nur einmal pro Rückgängig.
    pub async fn redo(&self, id: &str) -> Value {
        if self.running() {
            return json!({ "ok": false, "reason": "Es läuft gerade ein Auftrag." });
        }
        if self.undoing.swap(true, Ordering::SeqCst) {
            return json!({ "ok": false, "busy": true, "reason": "Es wird schon zurückgesetzt." });
        }
        let result = match self.redo_now(id).await {
            Ok(v) => v,
            Err(err) => json!({ "ok": false, "reason": format!("Wiederherstellen nicht möglich: {err}") }),
        };
        self.undoing.store(false, Ordering::SeqCst);
        self.emit_changed();
        result
    }

    async fn redo_now(&self, id: &str) -> Result<Value> {
        let found = arr(&self.inner.lock().chat["messages"]).iter().position(|m| m["note"] == "undo" && m["redo"] == id && !truthy(&m["redone"]));
        let snapshots = (self.o.get_snapshots)();
        // nur das letzte Rückgängig: nach einem weiteren stimmten die Markierungen der Aufträge sonst nicht mehr
        let newer = found.is_some_and(|at| arr(&self.inner.lock().chat["messages"]).iter().skip(at + 1).any(|m| m["note"] == "undo" || m["note"] == "redo"));
        let (Some(at), Some(snapshots), false) = (found, snapshots, newer) else {
            return Ok(json!({ "ok": false, "reason": "Dieses Rückgängig lässt sich nicht mehr zurücknehmen." }));
        };
        let Ok(d) = snapshots.diff(id).await else {
            return Ok(json!({ "ok": false, "reason": "Die Sicherung gibt es nicht mehr (sie wird nach 14 Tagen gelöscht) oder ist nicht lesbar." }));
        };
        let total = d.changed.len() + d.added.len() + d.removed.len();
        let list = |title: &str, files: &[String]| -> String {
            if files.is_empty() {
                return String::new();
            }
            format!(
                "{title}:\n{}{}",
                files.iter().take(12).map(|f| format!("  {f}")).collect::<Vec<_>>().join("\n"),
                if files.len() > 12 { format!("\n  … und {} weitere", files.len() - 12) } else { String::new() }
            )
        };
        let detail = [list("Kommt wieder in die Fassung nach dem Auftrag", &d.changed), list("Wird gelöscht (neu seit dem Rückgängig)", &d.added), list("Wird wiederhergestellt", &d.removed)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        // Aufträge seit dem Rückgängig: Ihre Änderungen gehen mit, wie bei Rückgängig zu einem früheren Auftrag
        let later: Vec<usize> = {
            let g = self.inner.lock();
            arr(&g.chat["messages"]).iter().enumerate().skip(at + 1).filter(|(_, m)| m["role"] == "user" && truthy(&m["snapshot"]) && !truthy(&m["undone"])).map(|(i, _)| i).collect()
        };
        let warn = if later.is_empty() {
            String::new()
        } else {
            format!("\n\nAuch die Änderungen {} seit dem Rückgängig gehen dabei verloren.", if later.len() == 1 { "des Auftrags".to_string() } else { format!("der {} Aufträge", later.len()) })
        };
        if total > 0 {
            let answer = (self.confirm_fn())("Rückgängig zurücknehmen?".to_string(), format!("{detail}{warn}{}", self.sibling_warning()), ConfirmOptions::default()).await;
            if !answer.ok {
                return Ok(json!({ "ok": false, "cancelled": true }));
            }
        }
        let r = if total > 0 { Some(snapshots.restore(id).await?) } else { None };
        let failed = r.as_ref().map(|r| r.failed.clone()).unwrap_or_default();
        let (undid, later_ids) = {
            let mut g = self.inner.lock();
            let undid: Vec<Value> = arr(&g.chat["messages"][at]["undid"]).to_vec();
            if let Some(list) = g.chat["messages"].as_array_mut() {
                for m in list.iter_mut() {
                    if m["role"] == "user" && truthy(&m["snapshot"]) && undid.contains(&m["snapshot"]) {
                        m["undone"] = json!(false);
                    }
                }
            }
            let mut later_ids = Vec::new();
            for i in &later {
                if let Some(m) = g.chat["messages"].get_mut(*i) {
                    m["undone"] = json!(true);
                    later_ids.push(m["snapshot"].clone());
                }
            }
            g.chat["messages"][at]["redone"] = json!(true);
            (undid, later_ids)
        };
        let done = total.saturating_sub(failed.len());
        let text = if total == 0 && failed.is_empty() {
            "Wiederhergestellt: Die Aufträge gelten wieder. Dateien waren nicht betroffen.".to_string()
        } else { format!(
            "Wiederhergestellt: {done} {} wieder auf dem Stand vor dem Rückgängig.{}",
            if done == 1 { "Datei" } else { "Dateien" },
            if failed.is_empty() { String::new() } else { format!(" Nicht möglich (wohl geöffnet): {}.", failed.iter().take(5).cloned().collect::<Vec<_>>().join(", ")) }
        ) };
        self.push(json!({ "role": "user", "auto": true, "note": "redo", "summary": text, "time": now_ms(),
            "content": "[Hinweis der App: Die Person hat das letzte Rückgängig zurückgenommen. Der Arbeitsordner ist wieder auf dem Stand vor dem Rückgängig; die Änderungen der rückgängig gemachten Aufträge gelten wieder.]" }));
        self.save();
        self.event(json!({ "type": "redo", "redo": id, "snapshots": undid, "later": later_ids, "text": text }));
        Ok(json!({ "ok": true, "text": text }))
    }

    /// Zusatz für die Rückfrage vor dem Zurücksetzen, wenn ein anderer Chat gerade im selben Ordner arbeitet
    fn sibling_warning(&self) -> String {
        let others = (self.o.get_siblings)();
        if others.is_empty() {
            return String::new();
        }
        format!(
            "\n\nAchtung: Gerade arbeitet auch {} in diesem Ordner. Was dieser Chat geändert hat, wird ebenfalls zurückgesetzt.",
            others.iter().map(|t| format!("«{}»", clip(t, 60))).collect::<Vec<_>>().join(", ")
        )
    }

    /// Was ein Hilfsagent braucht: eigenes Modell aus den Einstellungen, Fortschritt als «tool-progress» zu `id`
    fn helper_deps(self: &Arc<Self>, id: &str, signal: &Signal, system: Option<String>) -> HelperDeps {
        let helper_model = (self.o.get_helper_model)();
        let id = id.to_string();
        let me = self.clone();
        let api_messages_fn: ApiMessagesFn = Arc::new(|system, messages, text_mode| api_messages(system, messages, text_mode, None, &NORMAL));
        let prompt_fn: TextModePromptFn = Arc::new(text_mode_prompt);
        let (sources, _) = (self.o.get_sources)();
        HelperDeps {
            ask: self.o.ask.clone(),
            model: if helper_model.is_empty() { self.model() } else { helper_model },
            thinking: self.thinking(),
            terminal: self.o.terminal.clone(),
            web: self.o.web.clone(),
            folder: (self.o.get_folder)(),
            chat: self.chat_id(),
            text_mode: self.text_mode(),
            api_messages: api_messages_fn,
            text_mode_prompt: prompt_fn,
            signal: Some(signal.clone()),
            on_progress: Some(Arc::new(move |output| me.event(json!({ "type": "tool-progress", "id": id, "output": clip(output, 4000) })))),
            sources,
            // ohne Internet (E113): «Nur aus Quellen» oder Schalter «Web» aus
            strict: self.no_internet(),
            system,
            tools: None,
            on_step: None,
            report: false,
            busy_waits: BUSY_WAITS.to_vec(),
            exec: None,
            max_steps: 0,
            throttle: Some(self.throttle.clone()),
            context_limit: (self.o.get_context_limit)(&{ let h = (self.o.get_helper_model)(); if h.is_empty() { self.model() } else { h } }),
        }
    }

    /// Einen Hilfsagenten ausführen (helpers.rs), mit eigenem Modell aus den Einstellungen
    /// Teilaufgaben im Hintergrund (E110): in Code-Sitzungen. Kleine Modelle rufen Werkzeuge oft einzeln nacheinander auf;
    /// so laufen die Teile trotzdem gleichzeitig.
    fn bg_mode(&self) -> bool {
        self.is_code() && !self.o.free
    }

    /// Gibt es Teilaufgaben, deren Berichte noch nicht abgeholt sind?
    fn bg_open(&self) -> bool {
        self.inner.lock().bg.iter().any(|b| !b.delivered)
    }

    fn start_bg(self: &Arc<Self>, approved: &[&Value], signal: &Signal) {
        let parallel = (self.o.get_parallel)().clamp(1, PARALLEL);
        let sem = { let mut g = self.inner.lock(); g.bg_sem.get_or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(parallel))).clone() };
        // Prüfer, die sich gegenseitig prüfen sollen (A prüft B, B prüft A): Keiner darf auf den anderen warten, sonst
        // stünden beide bis «Stopp». Sie melden dann, dass ihr Worker fehlt.
        let chain: HashMap<String, String> = approved.iter().filter_map(|b| {
            let a = call_args(b);
            let (t, of) = (js_string(&a["titel"]).trim().to_lowercase(), js_string(&a["prueft"]).trim().to_lowercase());
            (!of.is_empty() && of != t).then_some((t, of))
        }).collect();
        let circular = |start: &str| {
            let mut at = start.to_string();
            for _ in 0..chain.len() {
                match chain.get(&at) {
                    Some(next) if next == start => return true,
                    Some(next) => at = next.clone(),
                    None => return false,
                }
            }
            false
        };
        for (head, checkers, earlier) in self.sub_groups(approved) {
            let wait_for = earlier.clone().filter(|_| !circular(&js_string(&call_args(&head)["titel"]).trim().to_lowercase()));
            let members: Vec<Value> = std::iter::once(head.clone()).chain(checkers.iter().cloned()).collect();
            let mut senders = HashMap::new();
            for m in &members {
                let (tx, rx) = tokio::sync::watch::channel(None);
                senders.insert(js_string(&m["id"]), tx);
                let titel = js_string(&call_args(m)["titel"]);
                self.inner.lock().bg.push(BgRun { id: js_string(&m["id"]), titel, rx, delivered: false });
            }
            let (me, sig, sem) = (self.clone(), signal.clone(), sem.clone());
            tokio::spawn(async move {
                // Prüfer einer Arbeit, die selbst noch im Hintergrund läuft: zuerst auf sie warten
                if let Some(of) = &wait_for {
                    let rx = me.inner.lock().bg.iter().find(|b| b.titel.trim().to_lowercase() == *of).map(|b| b.rx.clone());
                    if let Some(mut rx) = rx {
                        while rx.borrow().is_none() && !sig.is_cancelled() {
                            tokio::select! {
                                r = rx.changed() => if r.is_err() { break },
                                _ = sig.cancelled() => break,
                            }
                        }
                    }
                }
                let _permit = sem.acquire_owned().await;
                let results = me.run_sub_group(head, checkers, earlier, &sig).await;
                for (id, r) in results {
                    me.bg_finished(&id, &r);
                    if let Some(tx) = senders.get(&id) {
                        let _ = tx.send(Some(r));
                    }
                }
                // Was nicht geliefert hat (z. B. abgebrochen), trotzdem abschliessen
                for (id, tx) in senders {
                    if tx.borrow().is_none() {
                        let _ = tx.send(Some(ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen")));
                        let _ = id;
                    }
                }
            });
        }
    }

    /// Warten, bis keine Teilaufgabe im Hintergrund mehr läuft (nach «Stopp» halten sie von selbst an). Höchstens
    /// BG_DRAIN: Hängt eine doch, blockiert sie den Chat nicht.
    async fn drain_bg(&self) {
        let open: Vec<BgRun> = self.inner.lock().bg.iter().filter(|b| b.rx.borrow().is_none()).cloned().collect();
        if open.is_empty() {
            return;
        }
        let all = async {
            for mut b in open {
                while b.rx.borrow().is_none() {
                    if b.rx.changed().await.is_err() {
                        break;
                    }
                }
            }
        };
        let _ = tokio::time::timeout(BG_DRAIN, all).await;
    }

    /// Eine Teilaufgabe im Hintergrund ist fertig: ihren Werkzeugeintrag nachtragen (Bericht in Karte und Verlauf)
    fn bg_finished(&self, id: &str, r: &ToolResult) {
        let sub = self.inner.lock().subs.get(id).cloned();
        let pre = format!("{id}~");
        let more: Vec<Value> = self.inner.lock().subs.iter().filter(|(k, _)| k.starts_with(&pre)).map(|(k, v)| { let mut v = v.clone(); v["id"] = json!(k); v }).collect();
        let display = clip(r.display.as_deref().unwrap_or(&r.output), 6000);
        {
            let mut g = self.inner.lock();
            if let Some(list) = g.chat["messages"].as_array_mut() {
                if let Some(m) = list.iter_mut().find(|m| m["role"] == "tool" && m["tool_call_id"] == id) {
                    m["display"] = json!(display);
                    m["summary"] = json!(r.summary);
                    m["ok"] = json!(r.ok);
                    if let Some(mut s) = sub {
                        if !more.is_empty() {
                            s["weitere"] = json!(more);
                        }
                        m["sub"] = s;
                    }
                }
            }
        }
        self.event(json!({ "type": "tool-end", "id": id, "ok": r.ok, "summary": r.summary, "output": display }));
        self.save();
    }

    /// Auf Teilaufgaben im Hintergrund warten (alle oder diese Titel, klein) und ihre Berichte zurückgeben
    async fn wait_bg(self: &Arc<Self>, titles: &[String], signal: &Signal) -> String {
        let runs: Vec<BgRun> = self.inner.lock().bg.iter().filter(|b| !b.delivered && (titles.is_empty() || titles.contains(&b.titel.trim().to_lowercase()))).cloned().collect();
        if runs.is_empty() {
            return String::new();
        }
        let mut parts = Vec::new();
        for mut b in runs {
            while b.rx.borrow().is_none() {
                tokio::select! {
                    r = b.rx.changed() => if r.is_err() { break },
                    _ = signal.cancelled() => break,
                }
            }
            let r = b.rx.borrow().clone();
            if let Some(r) = r {
                let nr = self.inner.lock().subs.get(&b.id).map(|s| s["nr"].clone()).unwrap_or(Value::Null);
                parts.push(format!("## Agent {nr} «{}» ({})\n{}", b.titel, if r.ok { "fertig" } else { "abgebrochen" }, crate::util::take_chars(&r.output, 6000)));
                if let Some(x) = self.inner.lock().bg.iter_mut().find(|x| x.id == b.id) {
                    x.delivered = true;
                }
            }
        }
        if !parts.is_empty() && !self.bg_open() {
            self.event(json!({ "type": "phase", "phase": "zusammenführen" }));
        }
        parts.join("\n\n")
    }

    /// Teilaufgaben eines Schritts in Gruppen (E105): jeder Worker mit den Prüfern, die ihn mit «prueft» nennen. Ein Prüfer,
    /// dessen Worker nicht in diesem Schritt ist, bildet eine eigene Gruppe (er prüft eine frühere Arbeit des Auftrags).
    fn sub_groups(&self, approved: &[&Value]) -> Vec<SubGroup> {
        // Jede Rolle kann prüfen (E107): lesende melden Befunde, ein Tester oder Worker mit «prueft» testet bzw. prüft
        // in seinen eigenen Dateien. Nur ein Prüfer seiner selbst gilt nicht.
        let checks = |b: &Value| -> Option<String> {
            let a = call_args(b);
            let of = js_string(&a["prueft"]).trim().to_lowercase();
            let own = js_string(&a["titel"]).trim().to_lowercase();
            (b["function"]["name"] == SUBTASK && !of.is_empty() && of != own).then_some(of)
        };
        let title = |b: &Value| js_string(&call_args(b)["titel"]).trim().to_lowercase();
        let in_batch = |of: &str| approved.iter().any(|w| checks(w).is_none() && title(w) == of);
        let mut groups: Vec<SubGroup> = Vec::new();
        for b in approved {
            match checks(b) {
                Some(of) if in_batch(&of) => {}
                Some(of) => groups.push(((*b).clone(), Vec::new(), Some(of))),
                None => groups.push(((*b).clone(), Vec::new(), None)),
            }
        }
        for b in approved {
            if let Some(of) = checks(b).filter(|of| in_batch(of)) {
                if let Some(g) = groups.iter_mut().find(|(h, _, e)| e.is_none() && checks(h).is_none() && title(h) == of) {
                    g.1.push((*b).clone());
                }
            }
        }
        groups
    }

    /// Eine Gruppe abarbeiten: Worker (oder Prüfer einer früheren Arbeit), danach seine Prüfer mit Absprache
    async fn run_sub_group(self: &Arc<Self>, head: Value, checkers: Vec<Value>, earlier: Option<String>, signal: &Signal) -> Vec<(String, ToolResult)> {
        let hid = js_string(&head["id"]);
        if let Some(of) = earlier {
            // Prüfer einer früheren Arbeit dieses Auftrags
            let done = self.inner.lock().sub_done.get(&of).cloned();
            let Some((worker, result)) = done else {
                self.sub_finish(&hid, false, 0);
                // Gab es die Teilaufgabe, ging aber schon ihr Aufruf nicht (keine Dateien, unbekannter Typ)? Dann gibt es
                // nichts zu prüfen, und «Worker fehlt» führte in die Irre.
                let tried = self.inner.lock().subs.values().any(|r| js_string(&r["titel"]).trim().to_lowercase() == of && js_string(&r["prueft"]).is_empty());
                let text = if tried {
                    format!("«prueft»: Die Teilaufgabe «{of}» ist in diesem Auftrag nicht gelaufen (ihr Aufruf wurde abgelehnt), es gibt nichts zu prüfen. Starte sie zuerst richtig, dann den Prüfer.")
                } else {
                    format!("«prueft»: Eine fertige Teilaufgabe «{of}» gibt es in diesem Auftrag nicht. Starte den Worker im selben Schritt wie den Prüfer. Zwei Prüfer können sich nicht gegenseitig prüfen.")
                };
                return vec![(hid, ToolResult::new(false, text, "Worker fehlt"))];
            };
            let (_, checked) = self.check_loop(&worker, result, &head, signal).await;
            return vec![(hid, checked)];
        }
        let mut worker = self.run_helper_call(&head, signal).await;
        let mut out = Vec::new();
        for c in checkers {
            let cid = js_string(&c["id"]);
            let (w, checked) = self.check_loop(&head, worker, &c, signal).await;
            worker = w;
            out.push((cid, checked));
        }
        out.insert(0, (hid, worker));
        out
    }

    /// Absprache zwischen Prüfer und Worker (E105): Der Prüfer bekommt Bericht und Dateien des Workers; meldet er Befunde,
    /// bessert der Worker nach (als Korrektur, sichtbar in «Agents»), danach prüft er nochmals. Höchstens CHECK_ROUNDS
    /// Korrekturen. Liefert (letztes Ergebnis des Workers, Ergebnis des Prüfers).
    async fn check_loop(self: &Arc<Self>, worker_call: &Value, mut worker: ToolResult, checker_call: &Value, signal: &Signal) -> (ToolResult, ToolResult) {
        let (wargs, cargs) = (call_args(worker_call), call_args(checker_call));
        let (wtitle, ctitle) = (js_string(&wargs["titel"]), js_string(&cargs["titel"]));
        let cid = js_string(&checker_call["id"]);
        let folder = (self.o.get_folder)();
        let mut corrected = 0usize;
        let mut round = 1usize;
        loop {
            let rid = if round == 1 { cid.clone() } else { format!("{cid}~r{round}") };
            // Auch eine abgebrochene Arbeit wird geprüft (E107): Der Prüfer sieht, was schon da ist, und seine Befunde gehen
            // als Korrektur zurück, statt dass alles nach einem Fehler stehen bleibt. Nur bei «Stopp» nicht.
            if signal.is_cancelled() {
                self.sub_finish(&rid, false, 0);
                return (worker, ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen"));
            }
            let mut a = cargs.clone();
            a["auftrag"] = json!(check_task(&js_string(&cargs["auftrag"]), &wtitle, &worker.output, &folder));
            a["runde"] = json!(round);
            if round > 1 {
                a["titel"] = json!(format!("{ctitle} (Runde {round})"));
            }
            let call = json!({ "id": rid, "type": "function", "function": { "name": SUBTASK, "arguments": a.to_string() } });
            if round > 1 {
                self.sub_start(&call);
            }
            let check = self.run_helper_call(&call, signal).await;
            // Ist der Worker gescheitert, gilt das als Befund, auch wenn der Prüfer nichts meldet
            let findings = check.ok && (has_findings(&check.output) || !worker.ok);
            let mut mark = json!({ "ergebnis": if !check.ok { "fehler" } else if findings { "befunde" } else { "ok" } });
            if round > 1 {
                mark["bericht"] = json!(clip(&check.output, 4000)); // eigene Karte ohne eigenen Werkzeugeintrag
            }
            self.sub_mark(&rid, mark);
            if !findings || corrected >= CHECK_ROUNDS || signal.is_cancelled() {
                let state = if !check.ok { "Prüfung fehlgeschlagen".to_string() } else if findings { format!("Befunde offen nach {corrected} Korrekturen") } else if corrected > 0 { format!("ok nach {corrected} Korrektur{}", if corrected == 1 { "" } else { "en" }) } else { "ok".to_string() };
                let head = format!("[Absprache mit «{wtitle}»: {state}]");
                let result = ToolResult {
                    output: format!("{head}\n{}", check.output),
                    display: Some(format!("{head}\n{}", check.display.as_deref().unwrap_or(&check.output))),
                    summary: state,
                    ..check
                };
                return (worker, result);
            }
            // Befunde an den Worker: Korrektur mit dem ursprünglichen Auftrag und den Befunden
            corrected += 1;
            let kid = format!("{cid}~k{corrected}");
            let mut k = wargs.clone();
            k["auftrag"] = json!(format!("{}\n\n# Befunde von «{ctitle}» (Runde {round})\n{}\nBehebe sie in deinen Dateien und melde im Bericht, was du geändert hast.",
                js_string(&wargs["auftrag"]), crate::util::take_chars(&check.output, 4000)));
            k["korrektur_von"] = json!(wtitle);
            k["von"] = json!(ctitle);
            let kcall = json!({ "id": kid, "type": "function", "function": { "name": SUBTASK, "arguments": k.to_string() } });
            self.sub_start(&kcall);
            let fixed = self.run_helper_call(&kcall, signal).await;
            self.sub_mark(&kid, json!({ "bericht": clip(&fixed.output, 4000) }));
            if !fixed.ok && fixed.summary == "Korrektur nicht möglich" {
                let head = format!("[Absprache mit «{wtitle}»: Befunde offen, keine weitere Korrektur möglich]");
                let result = ToolResult { output: format!("{head}\n{}", check.output), display: Some(format!("{head}\n{}", check.display.as_deref().unwrap_or(&check.output))), summary: "Befunde offen".into(), ..check };
                return (worker, result);
            }
            let head = format!("[Nach Absprache mit «{ctitle}» korrigiert, Runde {round}]");
            worker = ToolResult { output: format!("{head}\n{}", fixed.output), display: Some(format!("{head}\n{}", fixed.display.as_deref().unwrap_or(&fixed.output))), ..fixed };
            round += 1;
        }
    }

    /// Felder einer Karte in «Agents» setzen und melden (z. B. Ergebnis eines Prüfers)
    fn sub_mark(&self, id: &str, fields: Value) {
        if let (Some(r), Some(f)) = (self.inner.lock().subs.get_mut(id), fields.as_object()) {
            for (k, v) in f {
                r[k] = v.clone();
            }
        }
        let mut ev = json!({ "type": "sub-status", "id": id });
        ev.as_object_mut().expect("Objekt").extend(fields.as_object().cloned().unwrap_or_default());
        self.event(ev);
    }

    async fn run_helper_call(self: &Arc<Self>, call: &Value, signal: &Signal) -> ToolResult {
        const FIXED: [&str; 9] = ["abgebrochen", "unbekannter Typ", "ohne Dateien", "Korrektur nicht möglich", "nur erkunden", "Worker fehlt", "ohne Auftrag", "kein Modell", "nicht erlaubt"];
        let mut result = self.run_helper_call_inner(call, signal).await;
        // Abgebrochen (Fehler bei ASK, ohne Ergebnis): automatisch ein zweiter Versuch, der dort weitermacht (E107).
        // Nicht bei «Stopp», bei Fehlern im Aufruf selbst (Typ, Dateien, Korrekturen) und nicht beim zweiten Versuch.
        let id = js_string(&call["id"]);
        if !result.ok && !signal.is_cancelled() && call["function"]["name"] == SUBTASK && !id.contains("~w") && !FIXED.contains(&result.summary.as_str()) {
            let mut a = call_args(call);
            let titel = js_string(&a["titel"]);
            a["auftrag"] = json!(format!("{}\n\n# Zweiter Versuch\nDein erster Versuch ist abgebrochen: {}\nPrüf zuerst, was in deinen Dateien schon steht, und mach dort weiter. Schliesse auf jeden Fall mit dem Bericht.",
                js_string(&a["auftrag"]), crate::util::take_chars(result.output.trim(), 600)));
            a["titel"] = json!(format!("{titel} (2. Versuch)"));
            if let Some(o) = a.as_object_mut() {
                o.remove("korrektur_von"); // zählt nicht als weitere Korrektur
            }
            let rid = format!("{id}~w1");
            let retry = json!({ "id": rid, "type": "function", "function": { "name": SUBTASK, "arguments": a.to_string() } });
            self.sub_start(&retry);
            let second = self.run_helper_call_inner(&retry, signal).await;
            self.sub_mark(&rid, json!({ "bericht": clip(&second.output, 4000) }));
            let head = if second.ok { "[Im 2. Versuch fertig]" } else { "[Auch der 2. Versuch ist abgebrochen]" };
            result = ToolResult { output: format!("{head}\n{}", second.output), display: Some(format!("{head}\n{}", second.display.as_deref().unwrap_or(&second.output))), ..second };
        }
        // Für Prüfer, die diese Arbeit später im Auftrag prüfen (E105). Auch eine abgebrochene Arbeit: Der Prüfer sieht,
        // was da ist, und gibt sie zur Korrektur zurück (E107). Nicht, wenn schon der Aufruf nicht ging.
        if call["function"]["name"] == SUBTASK && (result.ok || !FIXED.contains(&result.summary.as_str())) {
            let key = js_string(&call_args(call)["titel"]).trim().to_lowercase();
            if !key.is_empty() && js_string(&call_args(call)["prueft"]).is_empty() {
                self.inner.lock().sub_done.insert(key, (call.clone(), result.clone()));
            }
        }
        result
    }

    async fn run_helper_call_inner(self: &Arc<Self>, call: &Value, signal: &Signal) -> ToolResult {
        let id = js_string(&call["id"]);
        let raw = js_string(&call["function"]["arguments"]);
        let mut deps = self.helper_deps(&id, signal, None);
        // Subagent (E100): Typ, fester Bericht, Schritte für die Ansicht «Agents»
        if call["function"]["name"] == SUBTASK {
            let args: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { &raw }).unwrap_or_else(|_| json!({}));
            let typ = { let t = js_string(&args["typ"]).trim().to_lowercase(); if t.is_empty() { EXPLORE.to_string() } else { t } };
            let mut writer = typ == IMPLEMENT;
            if typ != EXPLORE && typ != IMPLEMENT {
                let types = all_types(&(self.o.get_folder)());
                let Some(t) = types.iter().find(|t| t.name == typ) else {
                    self.sub_finish(&id, false, 0);
                    let names: Vec<String> = [EXPLORE.to_string(), IMPLEMENT.to_string()].into_iter().chain(types.iter().map(|t| t.name.clone())).collect();
                    return ToolResult::new(false, format!("Den Typ «{typ}» gibt es nicht. Verfügbar: {}.", names.join(", ")), "unbekannter Typ");
                };
                deps.tools = Some(t.werkzeuge.clone());
                writer = t.werkzeuge.iter().any(|w| WRITE_TOOLS.contains(&w.as_str()));
                if !t.anweisungen.is_empty() {
                    deps.system = Some(format!("{}\n\n# Typ «{}»\n{}", crate::helpers::helper_prompt(&deps.folder), t.name, t.anweisungen));
                }
            }
            deps.report = true;
            let files: Vec<String> = args["dateien"].as_array().map(|a| a.iter().map(js_string).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()).unwrap_or_default();
            if writer {
                // Umsetzen (E101): nur mit Dateien, nie im Planmodus, im Lernmodus oder im Abgabe-Check (alle nur lesend).
                // Geprüft, bevor der Aufruf als Korrektur zählt: Ein falscher Aufruf verbraucht keine.
                let read_only = self.read_only_mode();
                if self.mode() == "plan" || read_only.is_some() {
                    self.sub_finish(&id, false, 0);
                    let wo = match read_only { Some("lernen") => "Lernmodus", Some(_) => "Abgabe-Check", None => "Planmodus" };
                    return ToolResult::new(false, format!("Im {wo} gibt es nur «erkunden»; umsetzen geht hier nicht."), "nur erkunden");
                }
                if files.is_empty() || files.len() > 30 || !files.iter().all(|f| valid_pattern(f)) {
                    self.sub_finish(&id, false, 0);
                    return ToolResult::new(false, "«umsetzen» braucht «dateien»: die Pfade oder Muster (z. B. src/galerie/*), die der Subagent ändern darf, relativ zum Projekt, ohne «..», höchstens 30.", "ohne Dateien");
                }
            }
            if let Some(err) = self.sub_correction(&id, &args) {
                self.sub_finish(&id, false, 0);
                return ToolResult::new(false, err, "Korrektur nicht möglich");
            }
            if writer {
                let base = deps.system.clone().unwrap_or_else(|| crate::helpers::helper_prompt(&deps.folder));
                deps.system = Some(format!("{base}{}", implement_prompt(&files)));
                let nr = self.inner.lock().subs.get(&id).and_then(|r| r["nr"].as_u64()).unwrap_or(0) as usize;
                let titel = self.inner.lock().subs.get(&id).map(|r| js_string(&r["titel"])).unwrap_or_default();
                if !self.sub_lock(&id, nr, &titel, &files, signal).await {
                    self.sub_finish(&id, false, 0);
                    return ToolResult::new(false, "Von der Person abgebrochen.", "abgebrochen");
                }
                let me = self.clone();
                let (sid, sig, pats) = (id.clone(), signal.clone(), files.clone());
                let who = format!("Agent {nr} · {titel}");
                let exec: ExecFn = Arc::new(move |name, arguments| {
                    let (me, sid, sig, pats, who) = (me.clone(), sid.clone(), sig.clone(), pats.clone(), who.clone());
                    Box::pin(async move { me.sub_exec(&sid, &who, &pats, &name, &arguments, &sig).await })
                });
                deps.exec = Some(exec);
                deps.max_steps = WRITER_STEPS;
                let started = now_ms();
                let me = self.clone();
                let sid = id.clone();
                deps.on_step = Some(Arc::new(move |step| me.sub_step(&sid, step)));
                self.sub_status(&id, "arbeitet");
                // Gibt die Sperre auch frei, wenn die Aufgabe mittendrin endet (Absturz, Abbruch der Aufgabe)
                let unlock = SubUnlock(self.clone(), id.clone());
                let result = run_helper(&raw, &deps).await;
                drop(unlock);
                self.sub_finish(&id, result.ok, now_ms() - started);
                return result;
            }
        }
        let me = self.clone();
        let sid = id.clone();
        deps.on_step = Some(Arc::new(move |step| me.sub_step(&sid, step)));
        self.sub_status(&id, "arbeitet");
        let started = now_ms();
        let result = run_helper(&raw, &deps).await;
        self.sub_finish(&id, result.ok, now_ms() - started);
        result
    }

    /// Subagent angelegt (wartet, bis er an der Reihe ist)
    fn sub_start(&self, call: &Value) {
        let id = js_string(&call["id"]);
        let raw = js_string(&call["function"]["arguments"]);
        let args: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { &raw }).unwrap_or_else(|_| json!({}));
        let titel = [&args["titel"], &args["title"], &args["auftrag"]].into_iter().find(|v| truthy(v)).map(|v| clip(&js_string(v), 80)).unwrap_or_default();
        let typ = { let t = js_string(&args["typ"]); if t.is_empty() { EXPLORE.to_string() } else { t } };
        let rec = {
            let mut g = self.inner.lock();
            g.sub_count += 1;
            let dateien: Vec<String> = args["dateien"].as_array().map(|a| a.iter().map(js_string).take(30).collect()).unwrap_or_default();
            let mut rec = json!({ "nr": g.sub_count, "titel": titel, "typ": typ, "status": "wartet", "schritte": [], "ms": 0, "dateien": dateien });
            // Absprache (E105): wen der Prüfer prüft, wer die Korrektur verlangt hat
            for k in ["prueft", "von", "runde"] {
                if truthy(&args[k]) {
                    rec[k] = args[k].clone();
                }
            }
            g.subs.insert(id.clone(), rec.clone());
            rec
        };
        let mut ev = json!({ "type": "sub-start", "id": id });
        ev.as_object_mut().expect("Objekt").extend(rec.as_object().cloned().unwrap_or_default());
        self.event(ev);
    }

    fn sub_status(&self, id: &str, status: &str) {
        if let Some(r) = self.inner.lock().subs.get_mut(id) {
            r["status"] = json!(status);
            if status == "arbeitet" {
                r["start"] = json!(now_ms());
            }
        }
        self.event(json!({ "type": "sub-status", "id": id, "status": status }));
    }

    /// Schritt eines Subagents (beim Start ohne `ok`, am Ende mit); höchstens 200 pro Subagent gemerkt
    fn sub_step(&self, id: &str, step: Value) {
        if let Some(list) = self.inner.lock().subs.get_mut(id).and_then(|r| r["schritte"].as_array_mut()) {
            let i = step["i"].as_u64().unwrap_or(0) as usize;
            match list.iter().position(|s| s["i"].as_u64() == Some(i as u64)) {
                Some(k) => list[k] = step.clone(),
                None if list.len() < 200 => list.push(step.clone()),
                None => {}
            }
        }
        self.event(json!({ "type": "sub-step", "id": id, "step": step }));
    }

    /// Korrektur einer früheren Teilaufgabe (E101): höchstens zweimal pro Titel; die frühere gilt als «zurückgewiesen».
    /// Liefert einen Fehlertext, wenn es nicht geht.
    fn sub_correction(&self, id: &str, args: &Value) -> Option<String> {
        let of = js_string(&args["korrektur_von"]).trim().to_string();
        if of.is_empty() {
            return None;
        }
        let key = of.to_lowercase();
        let (earlier, n) = {
            let mut g = self.inner.lock();
            let earlier = g.subs.iter().filter(|(k, r)| k.as_str() != id && js_string(&r["titel"]).to_lowercase() == key).map(|(k, _)| k.clone()).collect::<Vec<_>>();
            let n = g.corrections.get(&key).copied().unwrap_or(0);
            if n >= MAX_CORRECTIONS {
                return Some(format!("«{of}» wurde schon {MAX_CORRECTIONS}-mal korrigiert. Korrigiere es selbst oder nenne in der Schlussantwort, was offen bleibt."));
            }
            g.corrections.insert(key, n + 1);
            if let Some(r) = g.subs.get_mut(id) {
                r["korrektur"] = json!(n + 1);
                r["korrekturVon"] = json!(of);
            }
            (earlier, n + 1)
        };
        for e in &earlier {
            self.sub_status(e, "zurückgewiesen");
        }
        self.event(json!({ "type": "sub-status", "id": id, "status": "wartet", "korrektur": n, "korrekturVon": of }));
        None
    }

    /// Dateien für einen umsetzenden Subagent sperren; überschneiden sie sich mit einem anderen, wartet er (sichtbar
    /// «wartet auf …»). false: abgebrochen.
    async fn sub_lock(&self, id: &str, nr: usize, titel: &str, files: &[String], signal: &Signal) -> bool {
        let mut announced = String::new();
        loop {
            let notified = self.sub_unlocked.notified();
            {
                let mut locks = self.sub_locks.lock();
                let busy = locks.iter().find(|(_, _, _, pats)| pats.iter().any(|p| files.iter().any(|f| patterns_overlap(p, f)))).map(|(_, n, t, _)| format!("Agent {n} · {t}"));
                match busy {
                    None => {
                        locks.push((id.to_string(), nr, titel.to_string(), files.to_vec()));
                        return true;
                    }
                    Some(other) if other != announced => {
                        self.event(json!({ "type": "sub-status", "id": id, "status": "wartet", "wartetAuf": other }));
                        announced = other;
                    }
                    Some(_) => {}
                }
            }
            tokio::select! {
                _ = notified => {}
                _ = signal.cancelled() => return false,
            }
        }
    }

    fn sub_unlock(&self, id: &str) {
        self.sub_locks.lock().retain(|(k, _, _, _)| k != id);
        self.sub_unlocked.notify_waiters();
    }

    /// Schreibendes Werkzeug eines Subagents (E101): nur in seinen Dateien, mit derselben Rückfrage wie beim
    /// Haupt-Agenten (eine nach der anderen), Befehle nacheinander, Ausführung und Sicherung wie bei eigenen Schritten
    async fn sub_exec(self: &Arc<Self>, id: &str, who: &str, pats: &[String], name: &str, arguments: &str, signal: &Signal) -> ToolResult {
        let args: Value = serde_json::from_str(if arguments.trim().is_empty() { "{}" } else { arguments }).unwrap_or_else(|_| json!({}));
        let path = norm_path(&js_string(&args["path"]));
        let writes = matches!(name, "write_file" | "edit_file");
        // Nur Pfade im Projekt ohne «..»: Sonst träfe «src/../geheim.txt» das Muster «src/» und landete ausserhalb davon
        if writes && (!valid_pattern(&js_string(&args["path"])) || !pats.iter().any(|p| path_matches(p, &path))) {
            return ToolResult::new(false, format!("Nicht in deinen Dateien: {path}. Du darfst nur {} ändern. Nenne die nötige Änderung im Bericht unter «Offen».", pats.join(", ")), "nicht in deinen Dateien");
        }
        let call = json!({ "id": format!("{id}-{}", hex::encode(rand::random::<[u8; 3]>())), "type": "function", "function": { "name": name, "arguments": arguments } });
        let verdict = {
            let _one = self.approval_gate.lock().await;
            if signal.is_cancelled() { "no".to_string() } else { self.approve_as(&call, signal, Some(who)).await }
        };
        if verdict != "yes" {
            let text = match verdict.strip_prefix("hint:") {
                Some(h) => format!("Die Person hat diesen Schritt abgelehnt mit dem Hinweis: {h}"),
                None => "Die Person hat diesen Schritt abgelehnt. Mach ohne ihn weiter und nenne es im Bericht.".to_string(),
            };
            return ToolResult::new(false, text, "abgelehnt");
        }
        let call_id = js_string(&call["id"]);
        let result = if name == "run_command" {
            let _one = self.cmd_gate.lock().await;
            self.sub_status(id, "prüft");
            let r = self.run_plain_tool(&call_id, name, arguments, signal, false, false, false).await;
            self.sub_status(id, "arbeitet");
            r
        } else {
            self.run_plain_tool(&call_id, name, arguments, signal, false, false, false).await
        };
        if result.ok && writes {
            self.inner.lock().made_this_turn.insert(norm_rel(&path));
        }
        result
    }

    fn sub_finish(&self, id: &str, ok: bool, ms: i64) {
        let status = if ok { "fertig" } else { "fehler" };
        let steps = {
            let mut g = self.inner.lock();
            let Some(r) = g.subs.get_mut(id) else { return };
            r["status"] = json!(status);
            r["ms"] = json!(ms);
            r["schritte"].as_array().map(Vec::len).unwrap_or(0)
        };
        self.event(json!({ "type": "sub-end", "id": id, "ok": ok, "status": status, "ms": ms, "anzahl": steps }));
    }

    /// Ergebnistext eines Prüfers ohne die Kopfzeile «Ergebnis des Hilfsagenten …»
    fn checker_text(result: &ToolResult) -> String {
        let out = result.output.as_str();
        if out.starts_with("Ergebnis des Hilfsagenten") { out.split_once('\n').map(|x| x.1).unwrap_or("").trim().to_string() } else { out.trim().to_string() }
    }

    /// Unabhängige Prüfung (/review): Ein Prüfer ohne den Verlauf bekommt den letzten Auftrag, die Schlussantwort und
    /// die geänderten Dateien, öffnet sie selbst und schreibt Urteil, Probleme und Vorschläge. Ändert nichts.
    /// Ergebnis als Karte wie /btw (Rolle `btw`, `kind: review`).
    pub fn review(self: &Arc<Self>, focus: &str) -> Value {
        if self.running() {
            return json!({ "ok": false, "reason": "/review geht, wenn der Auftrag fertig ist." });
        }
        if self.o.free {
            return json!({ "ok": false, "reason": "/review prüft geänderte Dateien und geht darum nur in einem Projekt." });
        }
        if self.model().is_empty() {
            return json!({ "ok": false, "reason": "Kein Modell gewählt." });
        }
        let (request, answer, changes, after) = {
            let g = self.inner.lock();
            let msgs = arr(&g.chat["messages"]);
            let Some(i) = msgs.iter().rposition(|m| m["role"] == "user" && !truthy(&m["auto"]) && m.get("note").is_none_or(Value::is_null)) else {
                return json!({ "ok": false, "reason": "Es gibt noch keinen Auftrag zum Prüfen." });
            };
            let answer = msgs[i..].iter().rev().find(|m| m["role"] == "assistant" && truthy(&m["content"])).map(|m| js_string(&m["content"])).unwrap_or_default();
            (js_string(&msgs[i]["content"]), answer, msgs[i]["changes"].clone(), msgs[i]["time"].clone())
        };
        let focus = focus.trim().to_string();
        let id = format!("review-{}", hex::encode(rand::random::<[u8; 4]>()));
        let time = now_ms();
        let question = if focus.is_empty() { "/review".to_string() } else { format!("/review {focus}") };
        let chat = self.chat_id();
        self.event(json!({ "type": "btw-start", "id": id, "question": question, "time": time, "kind": "review" }));
        let me = self.clone();
        let task = crate::modes::review_task(&request, &answer, &changes, &focus);
        // Eine frühere Prüfung, die noch läuft, endet: Es zählt die neue
        let signal = Signal::new();
        if let Some(old) = self.reviewing.lock().replace(signal.clone()) {
            old.cancel();
        }
        tokio::spawn(async move {
            let deps = me.helper_deps(&id, &signal, Some(crate::modes::with_folder(crate::modes::REVIEW_SYSTEM, &(me.o.get_folder)())));
            let args = json!({ "titel": "Unabhängige Prüfung", "auftrag": task }).to_string();
            let (answer, error) = match tokio::time::timeout(Duration::from_secs(600), run_helper(&args, &deps)).await {
                Ok(r) if r.ok => (Self::checker_text(&r), String::new()),
                Ok(r) => (String::new(), r.output),
                Err(_) => (String::new(), "Der Prüfer ist nicht innert 10 Minuten fertig geworden.".to_string()),
            };
            if me.chat_id() != chat {
                return;
            }
            let (answer, error) = if signal.is_cancelled() { (String::new(), "Die Prüfung wurde angehalten.".to_string()) } else { (answer, error) };
            me.push(json!({ "role": "btw", "kind": "review", "id": id, "question": question, "answer": answer, "error": error, "time": time, "after": after }));
            me.save();
            me.event(json!({ "type": "btw-end", "id": id, "question": question, "time": time, "text": answer, "error": error, "kind": "review" }));
        });
        json!({ "ok": true })
    }

    /// Für die Anzeige eines gespeicherten Chats.
    /// Nebenfrage mit /btw (ENTSCHEIDE E86): eine eigene Anfrage an ASK mit dem Chat bis jetzt und der Frage, ohne
    /// Werkzeuge, neben dem laufenden Auftrag. Die Antwort kommt als Ereignisse `btw-start`, `btw-delta`, `btw-end`
    /// und steht danach im Chat (Rolle `btw`); an das Modell des Auftrags geht sie nicht (`api_messages` überspringt sie).
    pub fn btw(self: &Arc<Self>, question: &str) -> Value {
        let question = question.trim().to_string();
        if question.is_empty() {
            return json!({ "ok": false, "reason": "Nach /btw fehlt die Frage." });
        }
        if self.model().is_empty() {
            return json!({ "ok": false, "reason": "Kein Modell gewählt." });
        }
        // Zu welchem Auftrag die Nebenfrage gehört: Zeit der letzten Eingabe der Person (so steht sie auch nach dem
        // Neuladen dort, obwohl sie erst nach der Antwort am Ende des Chats gespeichert wird)
        let after = self.messages().iter().rev()
            .find(|m| m["role"] == "user" && m.get("note").is_none_or(Value::is_null) && !truthy(&m["auto"]))
            .map(|m| m["time"].clone());
        let Some(after) = after else {
            return json!({ "ok": false, "reason": "/btw ist für eine Nebenfrage, während ASK an etwas arbeitet. Stell deine Frage hier als normale Nachricht." });
        };
        let id = format!("btw-{}", hex::encode(rand::random::<[u8; 4]>()));
        let time = now_ms();
        let chat = self.chat_id();
        self.event(json!({ "type": "btw-start", "id": id, "question": question, "time": time }));
        let me = self.clone();
        let task_id = id.clone();
        tokio::spawn(async move { me.answer_btw(task_id, question, time, chat, after).await });
        json!({ "ok": true, "id": id })
    }

    /// Nachrichten für die Nebenfrage: Systemprompt des Chats mit dem Abschnitt «Nebenfrage», der Verlauf wie für den
    /// Auftrag (Schritte ohne Ergebnis heissen «läuft noch»), dazu die Frage mit Zeitstempel
    fn btw_messages(&self, question: &str, time: i64) -> Vec<Value> {
        let chat_id = self.chat_id();
        let system = (self.o.get_system_prompt)(&chat_id) + if self.o.free { FREE_PROMPT } else { "" } + BTW_PROMPT;
        let budget = if self.inner.lock().tight_for.contains(&chat_id) { TIGHT } else { NORMAL };
        let mut messages = api_messages(&system, &self.messages(), self.text_mode(), None, &budget);
        for m in messages.iter_mut().filter(|m| m["role"] == "tool" && m["content"] == NOT_RUN) {
            m["content"] = json!(BTW_RUNNING);
        }
        let stamp = time_stamp(time);
        messages.push(json!({ "role": "user", "content": format!("{}{BTW_HEAD}{question}", if stamp.is_empty() { String::new() } else { format!("{stamp} ") }) }));
        messages
    }

    async fn answer_btw(self: Arc<Self>, id: String, question: String, time: i64, chat: String, after: Value) {
        let me = self.clone();
        let delta_id = id.clone();
        let delta_chat = chat.clone();
        // Ereignisse nur, solange derselbe Chat geladen ist: Sonst stünde die Karte im Chat, zu dem gewechselt wurde
        let on_delta: DeltaFn = Arc::new(move |kind, text| {
            if kind == "text" && me.chat_id() == delta_chat {
                me.event(json!({ "type": "btw-delta", "id": delta_id, "text": text }));
            }
        });
        let req = ChatRequest {
            model: self.model(),
            messages: self.btw_messages(&question, time),
            tools: None,
            web_search: false,
            thinking: (self.o.get_thinking)(),
            signal: None,
            on_delta: Some(on_delta),
        };
        let (answer, error) = match tokio::time::timeout(Duration::from_secs(300), self.o.ask.chat(req)).await {
            Ok(Ok(done)) => {
                let text = re!(r"(?s)<think>.*?</think>").replace_all(&done.content, "").trim().to_string();
                if text.is_empty() { (String::new(), "ASK hat keine Antwort geschickt.".to_string()) } else { (text, String::new()) }
            }
            Ok(Err(err)) => (String::new(), format!("Keine Antwort: {err}")),
            Err(_) => (String::new(), "ASK hat nicht innert 5 Minuten geantwortet.".to_string()),
        };
        // Im Chat speichern, wenn er noch geladen ist (sonst gehört die Antwort zu einem Chat, der nicht mehr hier ist)
        if self.chat_id() != chat {
            return;
        }
        self.push(json!({ "role": "btw", "id": id, "question": question, "answer": answer, "error": error, "time": time, "after": after }));
        self.save();
        self.event(json!({ "type": "btw-end", "id": id, "question": question, "time": time, "text": answer, "error": error }));
    }

    pub fn transcript(&self) -> Value {
        let list = self.messages();
        let call_list = |m: &Value| -> Vec<Value> {
            arr(&m["tool_calls"])
                .iter()
                .map(|c| {
                    let mut o = Map::new();
                    o.insert("id".into(), c["id"].clone());
                    o.insert("name".into(), c["function"]["name"].clone());
                    o.extend(describe_call(c));
                    Value::Object(o)
                })
                .collect()
        };
        let or = |v: &Value, d: Value| if truthy(v) { v.clone() } else { d };
        let item = |m: &Value| -> Value {
            if m["role"] == "note" {
                return json!({ "role": if m["kind"] == "error" { "error" } else { "notice" }, "text": m["content"] });
            }
            if m["role"] == "assistant" {
                return json!({ "role": "assistant", "content": m["content"], "reasoning": or(&m["reasoning"], json!("")), "stats": or(&m["stats"], Value::Null),
                    "sources": or(&m["sources"], json!([])), "time": m["time"], "stopped": truthy(&m["stopped"]), "calls": call_list(m) });
            }
            if m["role"] == "tool" {
                let mut t = json!({ "role": "tool", "id": m["tool_call_id"], "ok": m["ok"] != json!(false), "summary": or(&m["summary"], json!("")),
                    "output": if m["display"].is_null() { m["content"].clone() } else { m["display"].clone() }, "images": or(&m["images"], json!([])), "plan": or(&m["plan"], Value::Null) });
                if let Some(tasks) = m.get("tasks").filter(|t| !t.is_null()) {
                    t["tasks"] = tasks.clone();
                }
                if let Some(sub) = m.get("sub").filter(|v| v.is_object()) {
                    t["sub"] = sub.clone();
                }
                return t;
            }
            if m["note"] == "undo" {
                return json!({ "role": "undo", "text": m["summary"], "redo": m["redo"], "redone": truthy(&m["redone"]) });
            }
            if m["note"] == "redo" {
                return json!({ "role": "redo", "text": m["summary"] });
            }
            if m["note"] == "steer" {
                return json!({ "role": "auto", "steer": m["steer"], "time": m["time"] });
            }
            if m["role"] == "btw" {
                return json!({ "role": "btw", "id": m["id"], "question": m["question"], "answer": m["answer"], "error": m["error"], "time": m["time"], "after": m["after"], "kind": m.get("kind").cloned().unwrap_or(Value::Null) });
            }
            if m["note"] == "nachsehen" {
                return json!({ "role": "user", "content": m["nachsehen"]["auftrag"], "checkin": m["nachsehen"], "time": m["time"],
                    "attachments": [], "snapshot": or(&m["snapshot"], Value::Null), "changes": or(&m["changes"], Value::Null), "undone": truthy(&m["undone"]) });
            }
            json!({ "role": if truthy(&m["auto"]) { json!("auto") } else { m["role"].clone() }, "content": m["content"], "time": m["time"],
                "attachments": or(&m["attachments"], json!([])), "snapshot": or(&m["snapshot"], Value::Null), "changes": or(&m["changes"], Value::Null), "undone": truthy(&m["undone"]) })
        };
        Value::Array(
            list.iter()
                .filter(|m| m["note"] != "view")
                .flat_map(|m| {
                    // Ab hier geht der ältere Verlauf als Zusammenfassung an das Modell (E78): Hinweis vor der Eingabe
                    let mark = truthy(&m["summaryBefore"]["content"]).then(|| json!({ "role": "notice", "text": COMPACT_NOTICE }));
                    mark.into_iter().chain(std::iter::once(item(m)))
                })
                .collect(),
        )
    }
}

/// Werkzeug plan_vorlegen: Plan im Chat zeigen (Knöpfe «Umsetzen» und «Ändern» in der Oberfläche)
fn propose_plan(raw_args: &str) -> ToolResult {
    let text = serde_json::from_str::<Value>(if raw_args.is_empty() { "{}" } else { raw_args }).ok().map(|a| js_string(&a["plan"]).trim().to_string()).unwrap_or_default();
    if text.is_empty() {
        return ToolResult::new(false, "plan fehlt.", "ohne Plan");
    }
    let mut r = ToolResult::new(true, "Der Plan ist der Person vorgelegt. Hör jetzt auf und warte auf ihre Antwort.", "Plan vorgelegt");
    r.plan = Some(json!(clip(&text, 20000)));
    r
}

#[cfg(test)]
mod tests {

    #[test]
    fn titel_aus_der_antwort_des_modells() {
        assert_eq!(clean_title("<think>hm</think>\n«Budget 2027 planen».\nmehr"), "Budget 2027 planen");
        assert_eq!(clean_title("Titel: Python-Passwortprüfer"), "Python-Passwortprüfer");
        assert_eq!(clean_title("**Excel-Auswertung der Ausgaben**"), "Excel-Auswertung der Ausgaben");
        assert_eq!(clean_title("  \n"), "");
        assert_eq!(clean_title(&"x".repeat(100)).chars().count(), 60);
        assert_eq!(clean_title("Für welche App genau? Sag mir mehr."), "", "Rückfrage ist kein Titel");
        assert_eq!(clean_title("«Welche App meinst du?»"), "");
        assert_eq!(clean_title("Ich habe für dich einen schönen Titel gefunden der passt"), "", "ganzer Satz");
    }

    #[test]
    fn regeln_der_mods_machen_nur_strenger() {
        let k = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(mod_rule_risk("run_command", &json!({ "command": "dir" }), &[]).is_none());
        assert_eq!(mod_rule_risk("run_command", &json!({ "command": "dir" }), &k(&["befehle"])).unwrap().kind, "mod-befehle");
        assert_eq!(mod_rule_risk("run_command", &json!({ "command": "del a.txt" }), &k(&["loeschen"])).unwrap().kind, "mod-loeschen");
        assert!(mod_rule_risk("run_command", &json!({ "command": "dir" }), &k(&["loeschen"])).is_none());
        assert_eq!(mod_rule_risk("write_file", &json!({ "path": "a.md" }), &k(&["schreiben"])).unwrap().title, "Darf ASK «a.md» schreiben?");
        assert_eq!(mod_rule_risk("web_fetch", &json!({ "url": "https://x.ch" }), &k(&["web"])).unwrap().detail, "https://x.ch");
        assert!(mod_rule_risk("read_file", &json!({ "path": "a.md" }), &k(&["schreiben", "web", "befehle", "loeschen"])).is_none());
        assert_eq!(mod_rule_risk(HELPER, &json!({ "titel": "Preise", "auftrag": "x" }), &k(&["web"])).unwrap().detail, "Preise");
        assert!(mod_rule_risk(HELPER, &json!({ "titel": "Preise" }), &k(&["schreiben"])).is_none());
    }
    use super::*;
    use crate::askapi::ToolCall;
    use crate::memory::Memory;
    use crate::tools::EndpointSnapshot;
    use async_trait::async_trait;
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicUsize;

    // ---------- Ersatz für ASK ----------

    type Reply = Box<dyn FnOnce(&ChatRequest) -> Result<Completion> + Send>;

    /// ASK-Ersatz: liefert nacheinander die vorbereiteten Antworten (danach «Fertig.») und merkt sich die Anfragen
    struct Fake {
        answers: Mutex<VecDeque<Reply>>,
        requests: Mutex<Vec<ChatRequest>>,
    }

    impl Fake {
        fn new(replies: Vec<Reply>) -> Arc<Fake> {
            Arc::new(Fake { answers: Mutex::new(replies.into()), requests: Mutex::new(Vec::new()) })
        }
        fn requests(&self) -> Vec<ChatRequest> {
            self.requests.lock().clone()
        }
    }

    #[async_trait]
    impl ChatApi for Fake {
        async fn chat(&self, req: ChatRequest) -> Result<Completion> {
            self.requests.lock().push(req.clone());
            let next = self.answers.lock().pop_front();
            match next {
                Some(f) => f(&req),
                None => Ok(completion("Fertig.", vec![])),
            }
        }
    }

    fn completion(content: &str, calls: Vec<ToolCall>) -> Completion {
        let mut c = Completion::new();
        c.content = content.to_string();
        c.calls = calls;
        c.finish = "stop".into();
        c
    }

    fn text(s: &str) -> Reply {
        let s = s.to_string();
        Box::new(move |_| Ok(completion(&s, vec![])))
    }

    fn calls(list: Vec<ToolCall>) -> Reply {
        Box::new(move |_| Ok(completion("", list)))
    }

    fn fail(err: anyhow::Error) -> Reply {
        Box::new(move |_| Err(err))
    }

    fn status(message: &str, status: u16) -> anyhow::Error {
        AskError::new(message).with_status(status).into()
    }

    fn call(id: &str, name: &str, args: Value) -> ToolCall {
        ToolCall { id: id.into(), name: name.into(), arguments: args.to_string() }
    }

    fn del(id: &str) -> ToolCall {
        call(id, "run_command", json!({ "command": "del alt.txt" }))
    }

    struct T {
        agent: Arc<Agent>,
        ask: Arc<Fake>,
        events: Arc<Mutex<Vec<Value>>>,
        folder: tempfile::TempDir,
        model: Arc<Mutex<String>>,
    }

    impl T {
        fn folder(&self) -> String {
            self.folder.path().to_string_lossy().to_string()
        }
        fn events_of(&self, kind: &str) -> Vec<Value> {
            self.events.lock().iter().filter(|e| e["type"] == kind).cloned().collect()
        }
        fn roles(&self) -> Vec<String> {
            self.agent.transcript().as_array().unwrap().iter().map(|i| js_string(&i["role"])).collect()
        }
        fn saved(&self) -> Value {
            let file = self.folder.path().join(".ask").join("chats").join(format!("{}.json", self.agent.chat_id()));
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
        }
        async fn send(&self, text: &str) {
            self.agent.run_turn(text, vec![], json!({})).await;
        }
    }

    fn make(ask: Arc<Fake>, tweak: impl FnOnce(&mut AgentOptions)) -> T {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().to_string_lossy().to_string();
        let model = Arc::new(Mutex::new("m".to_string()));
        let m2 = model.clone();
        let mut o = AgentOptions::new(ask.clone(), move || path.clone(), move || m2.lock().clone());
        o.terminal = Some(Arc::new(EndpointSnapshot { state: "gestoppt".into(), port: 0, key: String::new() })); // Befehle scheitern, das genügt hier
        o.get_system_prompt = Arc::new(|_| "sys".into());
        tweak(&mut o);
        let agent = Agent::new(o);
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev = events.clone();
        agent.events.on("event", move |e| ev.lock().push(e.clone()));
        T { agent, ask, events, folder, model }
    }

    // ---------- Nebenfrage mit /btw (E86) ----------

    #[tokio::test]
    async fn nebenfrage_ohne_werkzeuge_mit_dem_chat_und_nicht_im_verlauf_des_auftrags() {
        let t = make(Fake::new(vec![text("Antwort eins"), text("Das ist die Nebenantwort."), text("Antwort zwei")]), |_| {});
        assert_eq!(t.agent.btw("Frage vor allem")["ok"], false, "ohne Eingabe im Chat keine Nebenfrage");
        t.send("Schreib einen Bericht").await;
        assert_eq!(t.agent.btw("   ")["ok"], false, "ohne Frage");
        let r = t.agent.btw(" Was heisst eigentlich Bericht? ");
        assert_eq!(r["ok"], true, "{r}");
        for _ in 0..300 {
            if !t.events_of("btw-end").is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let start = &t.events_of("btw-start")[0];
        assert_eq!(start["question"], "Was heisst eigentlich Bericht?");
        let end = &t.events_of("btw-end")[0];
        assert_eq!((end["id"].clone(), end["text"].clone(), end["error"].clone()), (start["id"].clone(), json!("Das ist die Nebenantwort."), json!("")));
        let req = &t.ask.requests()[1];
        assert!(req.tools.is_none(), "keine Werkzeuge");
        assert!(js_string(&req.messages[0]["content"]).contains("# Nebenfrage"));
        assert!(req.messages.iter().any(|m| js_string(&m["content"]) == "Antwort eins"), "kennt den Chat");
        let last = js_string(&req.messages.last().unwrap()["content"]);
        assert!(last.ends_with("[Nebenfrage, der Auftrag läuft weiter] Was heisst eigentlich Bericht?") && last.starts_with('['), "{last}");
        // Im Chat gespeichert und angezeigt, aber nicht im Verlauf für den Auftrag
        assert_eq!(t.roles(), ["user", "assistant", "btw"]);
        assert_eq!(t.agent.transcript()[2]["answer"], "Das ist die Nebenantwort.");
        assert!(arr(&t.saved()["messages"]).iter().any(|m| m["role"] == "btw"));
        t.send("weiter").await;
        let next = &t.ask.requests()[2];
        assert!(!next.messages.iter().any(|m| js_string(&m["content"]).contains("Nebenantwort") || js_string(&m["content"]).contains("Nebenfrage")));
    }

    #[test]
    fn nebenfrage_waehrend_eines_schritts_der_noch_laeuft() {
        let t = make(Fake::new(vec![]), |_| {});
        t.agent.push(json!({ "role": "user", "content": "Mach ein Dokument", "time": 1 }));
        t.agent.push(json!({ "role": "assistant", "content": "", "tool_calls": [{ "id": "c1", "type": "function", "function": { "name": "write_file", "arguments": "{}" } }] }));
        let messages = t.agent.btw_messages("Wie lange dauert das?", 0);
        let tool = messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert_eq!(tool["content"], BTW_RUNNING, "nicht «abgebrochen»: der Schritt läuft noch");
        assert_eq!(messages.last().unwrap()["content"], "[Nebenfrage, der Auftrag läuft weiter] Wie lange dauert das?");
    }

    // ---------- agent.test.js ----------

    #[tokio::test]
    async fn hinweise_und_fehler_bleiben_im_chat_gehen_aber_nicht_an_das_modell() {
        let t = make(Fake::new(vec![fail(status("ASK: kaputt", 500)), text("Hallo")]), |_| {});
        t.send("eins").await;
        assert_eq!(t.roles(), ["user", "error"]);
        t.send("zwei").await;
        let roles = |i: usize| t.ask.requests()[i].messages.iter().map(|m| js_string(&m["role"])).collect::<Vec<_>>();
        assert_eq!(roles(1), ["system", "user", "user"]);
        assert_eq!(t.roles(), ["user", "error", "user", "assistant"]);
        let saved = t.saved();
        assert_eq!(saved["messages"][1]["role"], "note");
        assert!(!t.folder.path().join(".ask/chats").join(format!("{}.json.tmp", t.agent.chat_id())).exists());
    }

    #[tokio::test]
    async fn gestoppte_antwort_was_schon_da_war_bleibt_im_chat() {
        let partial: Reply = Box::new(|req| {
            (req.on_delta.as_ref().unwrap())("text", "Ich habe angefangen");
            let mut c = Completion::new();
            c.content = "Ich habe angefangen".into();
            req.signal.as_ref().unwrap().cancel();
            let mut e = AskError::abort();
            e.partial = Some(Box::new(c));
            Err(e.into())
        });
        let t = make(Fake::new(vec![partial]), |_| {});
        t.send("los").await;
        let items = t.agent.transcript();
        assert_eq!(t.roles(), ["user", "assistant", "notice"]);
        assert_eq!(items[1]["content"], "Ich habe angefangen");
        assert_eq!(items[1]["stopped"], true);
        assert_eq!(items[2]["text"], "Gestoppt.");
    }

    #[tokio::test]
    async fn verlauf_zu_lang_einmal_staerker_gekuerzt_nochmals_sonst_klare_meldung() {
        let long = || fail(status("ASK: This model's maximum context length is 8192 tokens.", 400));
        let limits = Arc::new(Mutex::new(Vec::new()));
        let l2 = limits.clone();
        let t = make(Fake::new(vec![long(), text("jetzt geht es"), long()]), |o| o.on_context_limit = Arc::new(move |m, l| l2.lock().push((m.to_string(), l))));
        t.send("eins").await;
        assert_eq!(t.ask.requests().len(), 2);
        assert!(t.events_of("notice").iter().any(|e| js_string(&e["text"]).contains("zu lang geworden")));
        assert_eq!(t.agent.transcript().as_array().unwrap().last().unwrap()["content"], "jetzt geht es");
        assert_eq!(*limits.lock(), [("m".to_string(), 8192)]);
        t.send("zwei").await;
        // Dritte Anfrage scheitert, die vierte ist der Versuch zusammenzufassen (die Attrappe antwortet zu kurz dafür)
        assert_eq!(t.ask.requests().len(), 4);
        assert!(t.events_of("error").iter().any(|e| js_string(&e["text"]).contains("zu lang für das Modell, auch gekürzt")));
        assert!(!t.agent.text_mode(), "eine Meldung zur Länge schaltet nicht in den Textmodus");
    }

    #[tokio::test]
    async fn textmodus_gilt_fuer_das_modell_das_die_werkzeugliste_abgelehnt_hat() {
        let t = make(Fake::new(vec![fail(status("ASK: tools are not supported", 400)), text("ok"), text("ok")]), |_| {});
        t.send("eins").await;
        assert!(t.agent.text_mode());
        assert!(t.ask.requests()[1].tools.is_none());
        *t.model.lock() = "modell-b".into();
        assert!(!t.agent.text_mode());
        t.send("zwei").await;
        assert!(t.ask.requests()[2].tools.is_some());
    }

    #[tokio::test]
    async fn abgebrochene_werkzeugaufrufe_gelten_als_fehlgeschlagen() {
        let stop: Reply = Box::new(|req| {
            req.signal.as_ref().unwrap().cancel();
            Ok(completion("", vec![call("c1", "list_files", json!({ "path": "." }))]))
        });
        let t = make(Fake::new(vec![stop]), |_| {});
        t.send("los").await;
        let items = t.agent.transcript();
        let tool = items.as_array().unwrap().iter().find(|i| i["role"] == "tool").unwrap();
        assert_eq!(tool["ok"], false);
        assert_eq!(tool["summary"], "abgebrochen");
    }

    #[tokio::test]
    async fn letzte_eingabe_zuruecknehmen_chat_endet_davor_text_und_anhaenge_kommen_zurueck() {
        let t = make(Fake::new(vec![text("Antwort eins"), text("Antwort zwei")]), |_| {});
        t.send("eins").await;
        let att = json!({ "path": format!(".ask/anhaenge/{}/bild.png", t.agent.chat_id()), "name": "bild.png", "size": 3, "image": true });
        t.agent.run_turn("zwei", vec![att], json!({})).await;
        let r = t.agent.rewind().await;
        assert_eq!(r["ok"], true);
        assert_eq!(r["text"], "zwei");
        assert_eq!(r["attachments"][0]["name"], "bild.png");
        let contents: Vec<Value> = t.agent.transcript().as_array().unwrap().iter().map(|i| i["content"].clone()).collect();
        assert_eq!(contents, [json!("eins"), json!("Antwort eins")]);
        assert_eq!(t.saved()["messages"].as_array().unwrap().len(), 2);
        assert_eq!(t.agent.rewind().await["text"], "eins");
        assert_eq!(t.agent.chat_title(), "");
        assert!(!t.folder.path().join(".ask/chats").join(format!("{}.json", t.agent.chat_id())).exists(), "leerer Chat wird nicht gespeichert");
        assert_eq!(t.agent.rewind().await["ok"], false);
    }

    #[tokio::test]
    async fn umbenennen_und_anheften_auch_fuer_einen_nicht_geoeffneten_chat_kontext_aus_den_tokenzahlen() {
        let t = make(Fake::new(vec![text("a"), text("b")]), |_| {});
        t.send("erster Chat").await;
        let first = t.agent.chat_id();
        t.agent.new_chat();
        tokio::time::sleep(Duration::from_millis(10)).await; // damit die Reihenfolge nach Zeit eindeutig ist
        t.send("zweiter Chat").await;
        let folder = t.folder();
        let titles = |l: Value| l.as_array().unwrap().iter().map(|c| js_string(&c["title"])).collect::<Vec<_>>();
        assert_eq!(titles(t.agent.list(&folder)), ["zweiter Chat", "erster Chat"]);
        assert!(t.agent.pin(&folder, &first, true));
        assert!(t.agent.rename(&folder, &first, "  Bericht   Proxmox "));
        let l = t.agent.list(&folder);
        let pairs: Vec<(String, bool)> = l.as_array().unwrap().iter().map(|c| (js_string(&c["title"]), c["pinned"] == true)).collect();
        assert_eq!(pairs, [("Bericht Proxmox".to_string(), true), ("zweiter Chat".to_string(), false)]);
        assert!(t.agent.rename(&folder, &t.agent.chat_id(), "offen"));
        assert_eq!(t.agent.state()["title"], "offen");
        assert!(!t.agent.rename(&folder, &first, "   "));
        assert!(!t.agent.rename(&folder, "../x", "y"));
        let context = t.agent.state()["context"].clone();
        assert!(context["tokens"].as_i64().unwrap() > 0 && context["estimated"] == true && context["limit"] == 0);
        let own = t.agent.with_chat(|c| {
            let last = c["messages"].as_array_mut().unwrap().last_mut().unwrap();
            last["stats"]["promptTokens"] = json!(1200);
            last["stats"]["tokens"].as_i64().unwrap()
        });
        assert_eq!(t.agent.state()["context"], json!({ "tokens": 1200 + own, "estimated": false, "limit": 0 }));
    }

    // ---------- rueckfrage.test.js ----------

    /// Antwortet auf Rückfragen der Reihe nach mit den vorgegebenen Antworten
    fn answer_approvals(t: &T, answers: &[&str]) {
        let answers: Arc<Mutex<VecDeque<String>>> = Arc::new(Mutex::new(answers.iter().map(|s| s.to_string()).collect()));
        let agent = t.agent.clone();
        t.agent.events.on("event", move |ev| {
            if ev["type"] == "approval" {
                let a = answers.lock().pop_front().unwrap_or_else(|| "no".into());
                agent.answer_approval(&js_string(&ev["id"]), &a);
            }
        });
    }

    fn heikel(o: &mut AgentOptions) {
        o.get_approval_mode = Arc::new(|| "heikel".into());
    }

    #[tokio::test]
    async fn abgelehnter_loeschbefehl_wird_nicht_ausgefuehrt_das_modell_erfaehrt_es() {
        let t = make(Fake::new(vec![calls(vec![del("a")])]), heikel);
        answer_approvals(&t, &["no"]);
        t.send("Räum auf").await;
        let approval = t.events_of("approval").into_iter().next().expect("Rückfrage gestellt");
        assert_eq!(approval["kind"], "loeschen");
        assert_eq!(t.events_of("approval-end")[0], json!({ "type": "approval-end", "id": approval["id"], "answer": "no" }));
        let end = &t.events_of("tool-end")[0];
        assert_eq!(end["ok"], false);
        assert_eq!(end["summary"], "abgelehnt");
        let tool = t.ask.requests()[1].messages.iter().find(|m| m["role"] == "tool").cloned().unwrap();
        assert!(js_string(&tool["content"]).contains("abgelehnt"));
    }

    #[tokio::test]
    async fn immer_in_diesem_chat_fragt_danach_nicht_mehr_ein_neuer_chat_wieder() {
        let t = make(Fake::new(vec![calls(vec![del("a")]), calls(vec![del("b")])]), heikel);
        answer_approvals(&t, &["always"]);
        t.send("Räum auf").await;
        assert_eq!(t.events_of("approval").len(), 1);
        let ends = t.events_of("tool-end");
        assert_eq!(ends.len(), 2);
        assert!(ends.iter().all(|e| e["summary"] != "abgelehnt"), "beide ausgeführt (das Terminal läuft hier nicht)");
        t.agent.new_chat();
        assert_eq!(t.agent.allowed_count(), 0);
    }

    #[tokio::test]
    async fn stoppen_waehrend_der_rueckfrage_gilt_als_nein() {
        let t = make(Fake::new(vec![calls(vec![del("a")])]), heikel);
        let agent = t.agent.clone();
        t.agent.events.on("event", move |ev| {
            if ev["type"] == "approval" {
                agent.stop();
            }
        });
        t.send("Räum auf").await;
        assert_eq!(t.events_of("approval-end")[0]["answer"], "no");
        assert!(t.events_of("notice").iter().any(|e| e["text"] == "Gestoppt."));
        assert!(!t.agent.running());
        assert_eq!(t.agent.pending_approvals(), 0);
    }

    #[tokio::test]
    async fn stufe_aus_fragt_nie() {
        let t = make(Fake::new(vec![calls(vec![del("a")])]), |_| {});
        t.send("Räum auf").await;
        assert!(t.events_of("approval").is_empty());
    }

    fn answer_questions(t: &T, answer: &'static str) {
        let agent = t.agent.clone();
        t.agent.events.on("event", move |ev| {
            if ev["type"] == "question" {
                agent.answer_question(&js_string(&ev["id"]), answer);
            }
        });
    }

    #[tokio::test]
    async fn frage_stellen_frage_mit_antworten_die_antwort_geht_an_das_modell() {
        let args = json!({ "frage": "Welche Datei?", "optionen": ["a.csv", "b.csv", ""] });
        let t = make(Fake::new(vec![calls(vec![call("q1", "frage_stellen", args)])]), heikel);
        answer_questions(&t, "b.csv");
        t.send("Werte aus").await;
        let q = &t.events_of("question")[0];
        assert_eq!(q["frage"], "Welche Datei?");
        assert_eq!(q["optionen"], json!(["a.csv", "b.csv"]));
        assert_eq!(t.events_of("question-end")[0]["answer"], "b.csv");
        let requests = t.ask.requests();
        let tool = requests[1].messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert_eq!(tool["content"], "Antwort der Person: b.csv");
        assert!(requests[0].tools.as_ref().unwrap().iter().any(|s| s["function"]["name"] == "frage_stellen"));
        let items = t.agent.transcript();
        let c = &items.as_array().unwrap().iter().find(|m| m["role"] == "assistant").unwrap()["calls"][0];
        assert_eq!([c["label"].clone(), c["detail"].clone(), c["optionen"].clone()], [json!("Frage"), json!("Welche Datei?"), json!(["a.csv", "b.csv"])]);
    }

    #[tokio::test]
    async fn frage_stellen_stoppen_beendet_die_frage_ohne_antwort() {
        let t = make(Fake::new(vec![calls(vec![call("q1", "frage_stellen", json!({ "frage": "Weiter?" }))])]), heikel);
        let agent = t.agent.clone();
        t.agent.events.on("event", move |ev| {
            if ev["type"] == "question" {
                agent.stop();
            }
        });
        t.send("x").await;
        assert_eq!(t.events_of("question-end")[0]["answer"], "");
        assert_eq!(t.events_of("tool-end")[0]["summary"], "nicht beantwortet");
        assert_eq!(t.agent.pending_questions(), 0);
    }

    #[tokio::test]
    async fn argumente_null_bringen_den_chat_nicht_durcheinander_jeder_aufruf_bekommt_ein_ergebnis() {
        let list = vec![ToolCall { id: "n".into(), name: "run_command".into(), arguments: "null".into() }, ToolCall { id: "q".into(), name: "frage_stellen".into(), arguments: "[1]".into() }];
        let t = make(Fake::new(vec![calls(list)]), heikel);
        t.send("Los").await;
        let requests = t.ask.requests();
        let ids: Vec<String> = requests[1].messages.iter().filter(|m| m["role"] == "tool").map(|m| js_string(&m["tool_call_id"])).collect();
        assert_eq!(ids, ["n", "q"]);
        let args: Vec<String> = requests[1].messages.iter().find(|m| m.get("tool_calls").is_some()).unwrap()["tool_calls"].as_array().unwrap().iter().map(|c| js_string(&c["function"]["arguments"])).collect();
        assert_eq!(args, ["{}", "{}"]);
    }

    fn turn(outputs: &[&str]) -> Vec<Value> {
        let mut out = vec![json!({ "role": "user", "content": "x" })];
        for (i, o) in outputs.iter().enumerate() {
            out.push(json!({ "role": "assistant", "tool_calls": [{ "id": format!("c{i}"), "function": { "name": "command_status", "arguments": "{\"id\":\"1\"}" } }] }));
            out.push(json!({ "role": "tool", "tool_call_id": format!("c{i}"), "content": o }));
        }
        out
    }

    #[test]
    fn gleicher_aufruf_mit_neuer_ausgabe_ist_keine_schleife_gleicher_aufruf_mit_gleichem_ergebnis_schon() {
        assert_eq!(loop_reason(&turn(&["a", "ab", "abc"])), "");
        assert!(loop_reason(&turn(&["a", "a", "a"])).contains("denselben Schritt"));
    }

    /// Echte Sicherung eines Ordners, die ein Test über `get_snapshots` hereinreicht
    type SnapshotSlot = Arc<Mutex<Option<Arc<Snapshots>>>>;

    #[tokio::test]
    async fn waehrend_eingabe_aendern_startet_kein_auftrag_und_kein_zweites_zuruecknehmen() {
        let slot: SnapshotSlot = Arc::new(Mutex::new(None));
        let (release_tx, release_rx) = oneshot::channel::<bool>();
        let gate = Arc::new(Mutex::new(Some(release_rx)));
        let s2 = slot.clone();
        let t = make(Fake::new(vec![text("Ok.")]), |o| {
            o.get_snapshots = Arc::new(move || s2.lock().clone());
            o.confirm = Some(Arc::new(move |_m, _d, _o| {
                let rx = gate.lock().take();
                Box::pin(async move { Confirmed { ok: match rx { Some(rx) => rx.await.unwrap_or(false), None => false }, checked: false } })
            }));
        });
        t.send("Erste Eingabe").await;
        let snaps = Arc::new(Snapshots::new(t.folder.path(), None));
        let stand = snaps.take("x").await.unwrap();
        std::fs::write(t.folder.path().join("a.txt"), "neu").unwrap();
        t.agent.with_chat(|c| c["messages"][0]["snapshot"] = json!(stand.id));
        *slot.lock() = Some(snaps);
        let a2 = t.agent.clone();
        let first = tokio::spawn(async move { a2.rewind().await });
        for _ in 0..50 {
            if t.agent.undoing() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(t.agent.undoing());
        assert_eq!(t.agent.rewind().await["ok"], false);
        t.send("Dazwischen").await;
        assert_eq!(t.ask.requests().len(), 1, "kein neuer Auftrag während des Zurücknehmens");
        release_tx.send(true).unwrap();
        assert_eq!(first.await.unwrap()["ok"], true);
        assert!(!t.agent.undoing());
    }

    #[tokio::test]
    async fn arbeitet_ein_anderer_chat_im_selben_ordner_warnt_die_app() {
        let t = make(Fake::new(vec![text("Ok.")]), |o| o.get_siblings = Arc::new(|| vec!["Bericht schreiben".to_string()]));
        t.send("Los").await;
        assert!(t.events_of("notice").iter().any(|e| js_string(&e["text"]).contains("«Bericht schreiben»")));
    }

    // ---------- modi.test.js ----------

    fn auto(o: &mut AgentOptions) {
        o.get_mode = Arc::new(|| "auto".into());
        o.confirm = Some(fixed_confirm(Confirmed { ok: true, checked: false }));
    }

    fn tool_names(req: &ChatRequest) -> Vec<String> {
        req.tools.as_ref().unwrap().iter().map(|s| js_string(&s["function"]["name"])).collect()
    }

    // ---------- Schalter «Web» (E113) ----------

    #[tokio::test]
    async fn ohne_web_keine_internet_werkzeuge_hinweis_im_systemprompt_und_aufruf_abgelehnt() {
        let t = make(Fake::new(vec![calls(vec![call("w1", "web_search", json!({ "anfrage": "katzen" }))]), text("Dafür bräuchte ich das Internet.")]), |o| {
            o.get_web = Arc::new(|| false);
        });
        t.send("such im internet nach katzenbildern").await;
        let reqs = t.ask.requests();
        let names = tool_names(&reqs[0]);
        assert!(!names.iter().any(|n| n == "web_search" || n == "web_fetch"), "{names:?}");
        let system = js_string(&reqs[0].messages[0]["content"]);
        assert!(system.contains("# Internet aus") && system.contains("auch nicht über Befehle"), "{system}");
        let tool = reqs[1].messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert!(js_string(&tool["content"]).starts_with("Das Internet ist aus"), "{tool}");
        assert!(t.agent.helper_deps("h", &Signal::new(), None).strict, "Hilfsagenten auch ohne Internet");
        let last = t.agent.messages().last().cloned().unwrap();
        assert!(last.get("sources").is_none(), "keine Quellen ohne gelesene Seite");
    }

    #[tokio::test]
    async fn einstellung_aendern_nur_wenn_die_app_ihre_einstellungen_hergibt() {
        let t = make(Fake::new(vec![text("Gut.")]), |_| {});
        t.send("mach hellen modus an").await;
        assert!(!tool_names(&t.ask.requests()[0]).iter().any(|n| n == "einstellung_aendern"));
        let settings = Arc::new(crate::memorytools::AppSettings {
            get: Arc::new(|_: &str| Value::Null),
            apply: Arc::new(|_: String, _: Vec<Value>| Box::pin(async { Ok(()) })),
            models: Arc::new(Vec::new),
            current_model: Arc::new(String::new),
        });
        let t = make(Fake::new(vec![text("Gut.")]), move |o| o.knowledge = Some(KnowledgeCtx { app_settings: Some(settings), ..Default::default() }));
        t.send("mach hellen modus an").await;
        assert!(tool_names(&t.ask.requests()[0]).iter().any(|n| n == "einstellung_aendern"));
        assert!(FREE_ALLOWED.contains(&"einstellung_aendern"), "auch in Chats ohne Projekt");
        assert!(!PLAN_ALLOWED.contains(&"einstellung_aendern") && !crate::modes::READ_ONLY.contains(&"einstellung_aendern"), "ändert etwas: nicht im Plan- und Lesemodus");
        assert!(!crate::helpers::HELPER_TOOLS.contains(&"einstellung_aendern"), "nicht für Hilfsagenten");
    }

    // ---------- ASK plant selbst (E119) ----------

    #[tokio::test]
    async fn nachsehen_zaehlt_und_erscheint_als_eigene_nachricht() {
        let t = make(Fake::new(vec![text("Ich sehe in 10 Minuten nach."), text("Die CI ist grün."), text("Gut.")]), |_| {});
        t.send("Pushe und schau, ob die CI grün wird").await;
        assert_eq!(check_chain(&t.agent.messages()), 0);
        let check = json!({ "auftrag": "CI von PR 70 prüfen", "um": 1, "verspaetet": false });
        t.agent.run_turn("[Nachsehen] … Deine Notiz:\nCI von PR 70 prüfen", vec![], json!({ "nachsehen": check })).await;
        assert_eq!(check_chain(&t.agent.messages()), 1);
        // Das Modell bekommt den ganzen Text, der Chat zeigt nur die Notiz, als Nachsehen markiert
        let tr = t.agent.transcript();
        let item = tr.as_array().unwrap().iter().find(|m| m.get("checkin").is_some()).cloned().unwrap();
        assert_eq!((item["role"].as_str(), item["content"].as_str()), (Some("user"), Some("CI von PR 70 prüfen")));
        let last = t.ask.requests().last().unwrap().messages.clone();
        assert!(last.iter().any(|m| js_string(&m["content"]).contains("[Nachsehen]")));
        // Eine Nachricht der Person setzt den Zähler zurück
        t.send("danke").await;
        assert_eq!(check_chain(&t.agent.messages()), 0);
    }

    #[tokio::test]
    async fn wiederholen_nur_nach_bestaetigung_und_mindestens_fuenf_minuten() {
        let asked = Arc::new(Mutex::new(Vec::<String>::new()));
        let answer = Arc::new(AtomicBool::new(false));
        let (a2, an2) = (asked.clone(), answer.clone());
        let replies = vec![
            calls(vec![call("c1", LOOP_TOOL, json!({ "intervall": "1m", "auftrag": "Build prüfen" }))]), text("Geht nicht."),
            calls(vec![call("c2", LOOP_TOOL, json!({ "intervall": "30m", "auftrag": "Build prüfen" }))]), text("Abgelehnt."),
            calls(vec![call("c3", LOOP_TOOL, json!({ "intervall": "30m", "auftrag": "Build prüfen" }))]), text("Läuft."),
            calls(vec![call("c4", LOOP_TOOL, json!({ "aktion": "stopp" }))]), text("Aus."),
        ];
        let planning = Arc::new(crate::plantools::Planning { file: Arc::new(|| PathBuf::from("gibt-es-nicht.json")), changed: Arc::new(|| {}), updates: None, version: "0".into() });
        let t = make(Fake::new(replies), move |o| {
            o.knowledge = Some(KnowledgeCtx { planning: Some(planning), ..Default::default() });
            o.confirm = Some(Arc::new(move |m, d, _o| {
                a2.lock().push(format!("{m}\n{d}"));
                let ok = an2.load(Ordering::SeqCst);
                Box::pin(async move { Confirmed { ok, checked: false } })
            }));
        });
        t.send("prüf alle paar Minuten den Build").await;
        assert!(asked.lock().is_empty(), "zu kurz: gar nicht erst fragen");
        assert!(t.agent.state()["loop"].is_null());
        t.send("dann alle 30 Minuten").await;
        assert_eq!(asked.lock().len(), 1);
        assert!(t.agent.state()["loop"].is_null(), "abgelehnt");
        answer.store(true, Ordering::SeqCst);
        t.send("doch").await;
        assert_eq!(t.agent.state()["loop"]["every"], 30 * 60_000);
        t.send("hör auf").await;
        assert_eq!(asked.lock().len(), 2, "stoppen ohne Rückfrage");
        assert!(t.agent.state()["loop"].is_null());
    }

    #[tokio::test]
    async fn planen_nur_wenn_die_app_es_hergibt_und_nie_im_planmodus() {
        let t = make(Fake::new(vec![text("Gut.")]), |_| {});
        t.send("schau später nach").await;
        let names = tool_names(&t.ask.requests()[0]);
        for n in ["spaeter_nachsehen", "geplante_aufgabe", "nach_updates_suchen", LOOP_TOOL] {
            assert!(!names.iter().any(|x| x == n), "{n} ohne App");
        }
        assert!(names.iter().any(|x| x == "github_pruefungen"));
        let planning = Arc::new(crate::plantools::Planning { file: Arc::new(|| PathBuf::from("x.json")), changed: Arc::new(|| {}), updates: None, version: "0".into() });
        let t = make(Fake::new(vec![text("Gut.")]), move |o| o.knowledge = Some(KnowledgeCtx { planning: Some(planning), ..Default::default() }));
        t.send("schau später nach").await;
        let names = tool_names(&t.ask.requests()[0]);
        for n in ["spaeter_nachsehen", "geplante_aufgabe", "nach_updates_suchen", LOOP_TOOL] {
            assert!(names.iter().any(|x| x == n), "{n}");
            assert!(FREE_ALLOWED.contains(&n), "{n} auch ohne Projekt");
            assert!(!PLAN_ALLOWED.contains(&n) && !crate::modes::READ_ONLY.contains(&n) && !crate::helpers::HELPER_TOOLS.contains(&n), "{n}");
        }
        assert!(PLAN_ALLOWED.contains(&"github_pruefungen"), "nur lesend");
    }

    #[tokio::test]
    async fn mit_web_bleiben_die_internet_werkzeuge() {
        let t = make(Fake::new(vec![text("Gut.")]), |_| {});
        t.send("such etwas").await;
        let reqs = t.ask.requests();
        let names = tool_names(&reqs[0]);
        assert!(names.iter().any(|n| n == "web_search") && names.iter().any(|n| n == "web_fetch"), "{names:?}");
        assert!(!js_string(&reqs[0].messages[0]["content"]).contains("# Internet aus"));
        assert!(!t.agent.helper_deps("h", &Signal::new(), None).strict);
    }

    // ---------- Werkzeuge aus ASK (E90) ----------

    #[tokio::test]
    async fn werkzeug_aus_ask_und_datei_in_einem_auftrag() {
        use crate::asktools::tests::{call as ask_call, exclusive, mock, output, started, tools_for};
        let _global = exclusive().await;
        let owui = mock(vec![json!({ "done": false, "output": [ask_call("x1", "get_device", "{\"name\":\"server-01\"}", "completed"),
            output("x1", "{\"ip\":\"192.0.2.44/24\",\"vlan\":\"120\"}")] })], started()).await;
        let tools = Arc::new(tools_for(&owui).await);
        crate::settings::set(json!({ "askTools": true }));
        let ask = Fake::new(vec![
            calls(vec![call("a", "ask__get_device", json!({ "name": "server-01" }))]),
            calls(vec![call("b", "write_file", json!({ "path": "server-01.md", "content": "IP 192.0.2.44/24, VLAN 120" }))]),
            text("Erledigt."),
        ]);
        let t = make(ask, |o| { auto(o); o.ask_tools = Some(tools.clone()); });
        *t.model.lock() = "ask-tfbern".into(); // Modell mit NetBox als Vorgabe
        t.send("Welche IP und welches VLAN hat server-01? Schreib es in eine Datei.").await;
        let requests = t.ask.requests();
        let names = tool_names(&requests[0]);
        assert!(names.contains(&"ask__get_device".to_string()) && names.contains(&"write_file".to_string()), "beide Arten in derselben Anfrage: {names:?}");
        assert!(js_string(&requests[0].messages[0]["content"]).contains("# Werkzeuge aus ASK"));
        let tool_msg = requests[1].messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert!(js_string(&tool_msg["content"]).contains("192.0.2.44/24"), "Ergebnis aus ASK geht an das Modell: {tool_msg}");
        let ends = t.events_of("tool-end");
        assert_eq!(ends[0]["ok"], true, "{}", ends[0]);
        assert!(js_string(&ends[0]["output"]).contains("Werkzeug: NetBox (get_device) (ASK)"));
        let start = &t.events_of("tool-start")[0];
        assert_eq!(start["label"], "ASK: NetBox");
        assert!(t.events_of("tool-progress").iter().any(|e| js_string(&e["output"]).starts_with("Frage NetBox ab")));
        assert_eq!(requests.len(), 3, "danach geht es mit dem Werkzeug der App weiter");
        assert_eq!(tool_names(&requests[2]).len(), names.len());
        assert!(owui.server.reqs.lock().iter().any(|r| r.path == "/api/chat/completions" && r.json()["tool_ids"] == json!(["server:netbox"])));

        // Im Chat ausgeschaltet: nicht mehr angeboten
        t.agent.set_ask_tool("server:netbox", Some(false));
        assert_eq!(t.agent.state()["askTools"], json!({ "server:netbox": false }));
        t.send("nochmals").await;
        let last = t.ask.requests().last().cloned().unwrap();
        assert!(!tool_names(&last).iter().any(|n| n.starts_with("ask__")));
        assert!(!js_string(&last.messages[0]["content"]).contains("# Werkzeuge aus ASK"));
        t.agent.set_ask_tool("server:netbox", None);
        assert_eq!(t.agent.state()["askTools"], json!({}));
    }

    #[tokio::test]
    async fn planmodus_nur_lesewerkzeuge_schreiben_wird_abgewiesen_plan_vorlegen_beendet_den_auftrag() {
        let ask = Fake::new(vec![
            calls(vec![call("a", "write_file", json!({ "path": "x.txt", "content": "hallo" }))]),
            calls(vec![call("b", "plan_vorlegen", json!({ "plan": "# Website\n1. index.html anlegen" }))]),
            text("sollte nicht mehr kommen"),
        ]);
        let t = make(ask, |o| o.get_mode = Arc::new(|| "plan".into()));
        t.send("Mach mir eine Website").await;
        let requests = t.ask.requests();
        let names = tool_names(&requests[0]);
        assert!(names.contains(&"read_file".to_string()) && names.contains(&"plan_vorlegen".to_string()));
        assert!(!names.contains(&"write_file".to_string()) && !names.contains(&"run_command".to_string()), "nichts, was ändert");
        assert!(js_string(&requests[0].messages[0]["content"]).contains("Planmodus"));
        let ends = t.events_of("tool-end");
        assert_eq!(ends[0]["ok"], false);
        assert!(js_string(&ends[0]["summary"]).contains("Planmodus"));
        assert_eq!(ends[1]["plan"], "# Website\n1. index.html anlegen");
        assert_eq!(requests.len(), 2, "nach dem Plan keine weitere Anfrage");
        let items = t.agent.transcript();
        assert!(items.as_array().unwrap().iter().any(|i| i["role"] == "tool" && truthy(&i["plan"])), "Plan bleibt im gespeicherten Chat");
    }

    #[tokio::test]
    async fn chat_ohne_projekt_nur_gespraech_web_bilder_und_lesen_schreiben_wird_abgewiesen() {
        let ask = Fake::new(vec![
            calls(vec![call("a", "write_file", json!({ "path": "x.txt", "content": "hallo" })), call("b", "run_command", json!({ "command": "del x.txt" }))]),
            text("Das geht nur in einem Projekt."),
        ]);
        // Auch im Planmodus: ohne Projekt gibt es keinen Plan, der Modus zählt dort nicht
        let t = make(ask, |o| { o.free = true; o.get_mode = Arc::new(|| "plan".into()); });
        t.send("Schreib mir eine Datei").await;
        let requests = t.ask.requests();
        let names = tool_names(&requests[0]);
        for allowed in ["read_file", "web_search", "web_fetch", "frage_stellen"] {
            assert!(names.contains(&allowed.to_string()), "{allowed} fehlt");
        }
        for denied in ["write_file", "edit_file", "run_command", "server_starten", "github_push", "browser", "hilfsagent", "plan_vorlegen", "skill_erstellen", "mod_erstellen"] {
            assert!(!names.contains(&denied.to_string()), "{denied} darf ohne Projekt nicht angeboten werden");
        }
        assert!(names.iter().all(|n| FREE_ALLOWED.contains(&n.as_str())), "nur Werkzeuge aus FREE_ALLOWED: {names:?}");
        let system = js_string(&requests[0].messages[0]["content"]);
        assert!(system.contains("Chat ohne Projekt") && !system.contains("Planmodus"));
        let ends = t.events_of("tool-end");
        assert_eq!(ends.len(), 2);
        assert!(ends.iter().all(|e| e["ok"] == false && js_string(&e["summary"]).contains("ohne Projekt")), "beide Aufrufe abgewiesen: {ends:?}");
        assert!(!t.folder.path().join("x.txt").exists());
        assert_eq!(t.agent.messages().last().unwrap()["content"], "Das geht nur in einem Projekt.");
    }

    #[tokio::test]
    async fn offene_frage_steht_bei_den_offenen_ereignissen_bis_sie_beantwortet_ist() {
        let ask = Fake::new(vec![calls(vec![call("q1", "frage_stellen", json!({ "frage": "Welche Farbe?", "optionen": ["Rot", "Blau"] }))]), text("Blau also.")]);
        let t = make(ask, |_| {});
        t.agent.send("Mal etwas", vec![], json!({}));
        for _ in 0..400 {
            if t.agent.pending_questions() > 0 { break; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // Wer jetzt erst in den Chat wechselt, bekommt die Frage mit dem Verlauf
        let open = t.agent.pending_events();
        assert_eq!(open.as_array().unwrap().len(), 1);
        assert_eq!(open[0]["type"], "question");
        assert_eq!(open[0]["id"], "q1");
        assert_eq!(open[0]["frage"], "Welche Farbe?");
        assert!(t.agent.answer_question("q1", "Blau"));
        for _ in 0..400 {
            if !t.agent.running() { break; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(!t.agent.running());
        assert!(t.agent.pending_events().as_array().unwrap().is_empty(), "nach der Antwort ist nichts mehr offen");
    }

    #[tokio::test]
    async fn beim_oeffnen_des_projekts_der_zuletzt_benutzte_chat_nicht_der_angeheftete() {
        let t = make(Fake::new(vec![text("eins"), text("zwei")]), |_| {});
        t.send("alter Chat").await;
        let old = t.agent.chat_id();
        let folder = t.folder.path().to_string_lossy().to_string();
        assert!(t.agent.pin(&folder, &old, true));
        tokio::time::sleep(Duration::from_millis(15)).await;
        assert!(t.agent.new_chat());
        t.send("neuer Chat").await;
        let new = t.agent.chat_id();
        assert_ne!(old, new);
        // Die Liste führt den angehefteten zuerst, geöffnet wird aber der, an dem man zuletzt war
        assert_eq!(t.agent.list_current()[0]["id"], old);
        t.agent.open(&old);
        t.agent.open_latest(None);
        assert_eq!(t.agent.chat_id(), new);
    }

    #[test]
    fn aufrufe_ohne_ergebnis_bekommen_eines_sonst_lehnt_ask_den_chat_ab() {
        let tc = |id: &str| json!({ "id": id, "type": "function", "function": { "name": "read_file", "arguments": "{}" } });
        // App während des zweiten Schritts beendet: «b» hat ein Ergebnis, «c» und «d» nicht
        let messages = vec![
            json!({ "role": "user", "content": "los" }),
            json!({ "role": "assistant", "content": "", "tool_calls": [tc("a")] }),
            json!({ "role": "tool", "tool_call_id": "a", "content": "A" }),
            json!({ "role": "assistant", "content": "", "tool_calls": [tc("b"), tc("c")] }),
            json!({ "role": "tool", "tool_call_id": "b", "content": "B" }),
            json!({ "role": "user", "content": "weiter" }),
            json!({ "role": "assistant", "content": "", "tool_calls": [tc("d")] }),
        ];
        let out = api_messages("sys", &messages, false, None, &NORMAL);
        let shape: Vec<String> = out.iter().map(|m| format!("{}:{}", js_string(&m["role"]), m["tool_call_id"].as_str().unwrap_or(""))).collect();
        assert_eq!(shape, ["system:", "user:", "assistant:", "tool:a", "assistant:", "tool:b", "tool:c", "user:", "assistant:", "tool:d"]);
        assert!(js_string(&out[6]["content"]).contains("abgebrochen"));
        // Ein vollständiger Verlauf bleibt unverändert
        let whole = api_messages("sys", &messages[..3], false, None, &NORMAL);
        assert_eq!(whole.len(), 4);
    }

    #[tokio::test]
    async fn chat_verschieben_mit_anhaengen_ohne_verweise_auf_die_sicherung_des_alten_ordners() {
        let ask = Fake::new(vec![calls(vec![call("a", "list_files", json!({ "path": "." }))]), text("Fertig in A.")]);
        let t = make(ask, |_| {});
        t.send("Auftrag in A").await;
        let id = t.agent.chat_id();
        let from = t.folder.path().to_string_lossy().to_string();
        let to_dir = tempfile::tempdir().unwrap();
        let to = to_dir.path().to_string_lossy().to_string();
        // Anhang des Chats und ein Verweis auf eine Sicherung, wie ihn ein Auftrag mit «Rückgängig» hinterlässt
        let att = t.folder.path().join(".ask/anhaenge").join(&id);
        std::fs::create_dir_all(&att).unwrap();
        std::fs::write(att.join("notiz.txt"), "hallo").unwrap();
        let file = t.folder.path().join(".ask/chats").join(format!("{id}.json"));
        let mut chat: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        chat["messages"][0]["snapshot"] = json!("s1");
        chat["messages"][0]["changes"] = json!({ "added": ["x.txt"], "changed": [], "removed": [] });
        std::fs::write(&file, chat.to_string()).unwrap();

        assert!(Agent::move_chat(&from, &from, &id).is_err(), "derselbe Ordner");
        assert!(Agent::move_chat(&from, &to, "../boese").is_err(), "nur gültige Kennungen");
        Agent::move_chat(&from, &to, &id).unwrap();
        assert!(!file.exists() && !att.exists(), "am alten Ort ist nichts mehr");
        let moved: Value = serde_json::from_str(&std::fs::read_to_string(to_dir.path().join(".ask/chats").join(format!("{id}.json"))).unwrap()).unwrap();
        assert_eq!(moved["messages"][0]["content"], "Auftrag in A");
        assert!(moved["messages"][0].get("snapshot").is_none() && moved["messages"][0].get("changes").is_none(), "kein «Rückgängig» für den alten Ordner");
        assert_eq!(std::fs::read_to_string(to_dir.path().join(".ask/anhaenge").join(&id).join("notiz.txt")).unwrap(), "hallo");
        assert!(Agent::move_chat(&from, &to, &id).is_err(), "nochmals: den Chat gibt es am alten Ort nicht mehr");

        // Export: Titel, Eingabe, Antwort und der Arbeitsschritt kurz
        let md = Agent::export_markdown(&to, &id, "Projekt «B»").unwrap();
        assert!(md.starts_with("# Auftrag in A\n"), "{md}");
        assert!(md.contains("Aus ASK, Projekt «B».") && md.contains("## Du") && md.contains("Auftrag in A") && md.contains("## ASK") && md.contains("Fertig in A."), "{md}");
        assert!(md.contains("- Ordner"), "Arbeitsschritt als Zeile: {md}");
        assert!(Agent::export_markdown(&to, "gibt-es-nicht", "x").is_none());
    }

    // ---------- Zusammenfassen des Verlaufs (E78) ----------

    const SUMMARY: &str = "Ziel: eine Webseite für den Verein. Erledigt: index.html angelegt. Offen: Farben.";

    #[tokio::test]
    async fn zu_langer_chat_wird_zusammengefasst_und_der_auftrag_geht_weiter() {
        let too_long = || fail(status("This model's maximum context length is 8192 tokens", 400));
        // Auftrag eins; Auftrag zwei: zu lang, auch stark gekürzt zu lang, dann Zusammenfassung, dann die Antwort
        let t = make(Fake::new(vec![text("Antwort eins"), too_long(), too_long(), text(SUMMARY), text("Weiter geht es.")]), |_| {});
        t.send("eins").await;
        t.send("zwei").await;
        assert!(t.events_of("error").is_empty(), "kein Abbruch: {:?}", t.events_of("error"));
        assert_eq!(t.agent.messages().last().unwrap()["content"], "Weiter geht es.");
        let requests = t.ask.requests();
        assert_eq!(requests.len(), 5);
        // Die Anfrage zum Zusammenfassen: eigener Systemprompt, der alte Verlauf als Text, keine Werkzeuge
        assert!(js_string(&requests[3].messages[0]["content"]).starts_with("Du fasst einen langen Chat"));
        let old = js_string(&requests[3].messages[1]["content"]);
        assert!(old.contains("Person: eins") && old.contains("ASK: Antwort eins") && !old.contains("zwei"), "{old}");
        assert!(requests[3].tools.is_none());
        // Danach: Systemprompt, Zusammenfassung, die neue Eingabe; der alte Verlauf geht nicht mehr mit
        let sent: Vec<String> = requests[4].messages.iter().map(|m| js_string(&m["content"])).collect();
        assert_eq!(sent.len(), 3, "{sent:?}");
        assert!(sent[1].contains("Zusammenfassung des bisherigen Chats") && sent[1].contains(SUMMARY));
        assert_eq!(ohne_zeit(&sent[2]), "zwei");
        // Gespeichert an der Eingabe, mit der der erhaltene Teil beginnt; nichts ist gelöscht
        let saved = t.saved();
        assert_eq!(saved["messages"][0]["content"], "eins");
        assert_eq!(saved["messages"][2]["summaryBefore"]["content"], SUMMARY);
        // Wer den Chat öffnet, sieht den ganzen Verlauf und an der Stelle einen Hinweis
        let items = t.agent.transcript();
        let roles: Vec<String> = items.as_array().unwrap().iter().map(|i| js_string(&i["role"])).collect();
        let at = roles.iter().rposition(|r| r == "user").unwrap();
        assert_eq!(items[at]["content"], "zwei");
        assert_eq!(roles[at - 1], "notice");
        assert!(js_string(&items[at - 1]["text"]).contains("Zusammenfassung"));
        assert!(roles.iter().filter(|r| *r == "user").count() == 2);
    }

    #[tokio::test]
    async fn kontext_bis_auf_die_reserve_voll_fasst_vor_dem_auftrag_zusammen() {
        let long = "Wort ".repeat(900); // rund 1250 Token geschätzt
        let t = make(Fake::new(vec![text(&long), text(SUMMARY), text("Antwort zwei")]), |o| {
            o.get_context_limit = Arc::new(|_| 1500);
            o.get_compact_reserve = Arc::new(|| 400);
        });
        t.send("eins").await;
        assert_eq!(t.ask.requests().len(), 1, "noch Platz: nichts zusammengefasst");
        t.send("zwei").await;
        let requests = t.ask.requests();
        assert_eq!(requests.len(), 3, "Zusammenfassung vor der Antwort");
        assert!(js_string(&requests[1].messages[0]["content"]).starts_with("Du fasst einen langen Chat"));
        let sent: Vec<String> = requests[2].messages.iter().map(|m| js_string(&m["content"])).collect();
        assert!(sent.len() == 3 && sent[1].contains(SUMMARY) && ohne_zeit(&sent[2]) == "zwei", "{sent:?}");
        assert_eq!(t.events_of("compacting").len(), 1);
        // Die Anzeige rechnet nach dem Zusammenfassen mit dem kurzen Verlauf
        let c = t.agent.context();
        assert!(c["tokens"].as_i64().unwrap() < 300, "{c}");
        // Der nächste Auftrag fasst nicht nochmals zusammen
        t.send("drei").await;
        assert_eq!(t.ask.requests().len(), 4);
    }

    #[tokio::test]
    async fn zusammenfassen_scheitert_der_chat_bleibt_wie_er_war() {
        let too_long = || fail(status("maximum context length is 8192 tokens", 400));
        let t = make(Fake::new(vec![text("Antwort eins"), too_long(), too_long(), fail(status("ASK: kaputt", 500))]), |_| {});
        t.send("eins").await;
        t.send("zwei").await;
        let errors = t.events_of("error");
        assert_eq!(errors.len(), 1);
        assert!(js_string(&errors[0]["text"]).contains("zu lang für das Modell"), "{errors:?}");
        assert!(summary_index(&t.agent.messages()).is_none());
        // Auf Befehl: kurzer Chat hat nichts zusammenzufassen
        let short = make(Fake::new(vec![text("Hallo")]), |_| {});
        short.send("eins").await;
        let r = short.agent.compact_now().await;
        assert_eq!(r["ok"], false);
        assert!(js_string(&r["reason"]).contains("noch kurz"));
        assert_eq!(short.ask.requests().len(), 1, "keine Anfrage an ASK");
    }

    #[tokio::test]
    async fn auf_befehl_zusammenfassen_und_weitere_zusammenfassung_baut_auf_der_alten_auf() {
        let t = make(Fake::new(vec![text("A1"), text("A2"), text(SUMMARY), text("A3"), text("Zweite Zusammenfassung mit allem Wichtigen.")]), |_| {});
        t.send("eins").await;
        t.send("zwei").await;
        assert_eq!(t.agent.compact_now().await["ok"], true);
        let m = t.agent.messages();
        assert_eq!(summary_index(&m), Some(2), "die letzte Eingabe bleibt wörtlich");
        assert!(t.events_of("notice").iter().any(|e| js_string(&e["text"]).contains("Zusammenfassung")));
        t.send("drei").await;
        assert_eq!(t.agent.compact_now().await["ok"], true);
        let requests = t.ask.requests();
        let again = js_string(&requests[4].messages[1]["content"]);
        assert!(again.contains("Frühere Zusammenfassung") && again.contains(SUMMARY) && again.contains("Person: zwei") && !again.contains("Person: eins"), "{again}");
        assert_eq!(summary_index(&t.agent.messages()), Some(4));
    }

    #[test]
    fn schnitt_nur_an_einer_eingabe_der_person_und_nur_mit_etwas_davor() {
        let user = |t: &str| json!({ "role": "user", "content": t, "time": 1 });
        let ai = |t: &str| json!({ "role": "assistant", "content": t });
        assert_eq!(compact_range(&[user("a")], 1), None, "ein einziger Auftrag: nichts davor");
        assert_eq!(compact_range(&[user("a"), ai("b"), user("c")], 1), Some((0, 2)));
        assert_eq!(compact_range(&[user("a"), ai("b"), user("c")], 2), None, "beide bleiben: nichts zusammenzufassen");
        // Anstösse im Ziel-Modus und Bilder einer Ansicht sind kein Anfang eines Auftrags
        let auto = json!({ "role": "user", "content": "weiter", "auto": true });
        let view = json!({ "role": "user", "content": "Ansicht", "note": "view" });
        let list = [user("a"), ai("b"), auto, ai("c"), view, user("d"), ai("e"), user("f")];
        assert_eq!(compact_range(&list, 1), Some((0, 7)));
        assert_eq!(compact_range(&list, 2), Some((0, 5)));
        // Nach einer Zusammenfassung zählt nur, was danach kommt
        let mut marked = list.to_vec();
        marked[5]["summaryBefore"] = json!({ "content": "kurz", "time": 2 });
        assert_eq!(compact_range(&marked, 1), Some((5, 7)));
        assert_eq!(compact_range(&marked, 2), None);
        let sent = api_messages("sys", &marked, false, None, &NORMAL);
        let texts: Vec<String> = sent.iter().map(|m| js_string(&m["content"])).collect();
        assert_eq!(texts.len(), 5, "{texts:?}");
        assert!(texts[1].contains("kurz") && ohne_zeit(&texts[2]) == "d" && ohne_zeit(&texts[4]) == "f");
    }

    /// Text einer Eingabe ohne den Zeitstempel davor (E85)
    fn ohne_zeit(text: &str) -> String {
        match text.strip_prefix('[').and_then(|r| r.split_once("] ")) {
            Some((_, rest)) => rest.to_string(),
            None => text.to_string(),
        }
    }

    #[test]
    fn zeitstempel_nur_vor_eingaben_der_person_und_datum_im_systemprompt() {
        use chrono::TimeZone;
        let t = chrono::Local.with_ymd_and_hms(2026, 11, 28, 14, 5, 0).single().unwrap();
        let ms = t.timestamp_millis();
        assert_eq!(time_stamp(ms), "[Sa 28.11.2026 14:05]");
        assert_eq!(time_stamp(0), "");
        assert_eq!(date_prompt(t), "\n\n# Datum\nHeute ist Samstag, 28. November 2026. Vor jeder Nachricht der Person steht in eckigen Klammern, wann sie sie geschickt hat (Ortszeit). Nutze das für «heute», «morgen», «letzte Woche» und Fristen; schreib diese Zeitangaben nicht selbst in deine Antworten.");
        let list = [
            json!({ "role": "user", "content": "Bis wann muss das fertig sein?", "time": ms }),
            json!({ "role": "user", "content": "weiter", "auto": true, "time": ms }),
            json!({ "role": "user", "content": "Rückgängig gemacht", "note": "undo", "time": ms }),
            json!({ "role": "user", "content": "Teilfrage", "helper": true, "time": ms }),
            json!({ "role": "user", "content": "ohne Zeit" }),
        ];
        let sent: Vec<String> = api_messages("sys", &list, false, None, &NORMAL).iter().map(|m| js_string(&m["content"])).collect();
        assert_eq!(sent[1], "[Sa 28.11.2026 14:05] Bis wann muss das fertig sein?");
        assert_eq!(sent[2], "weiter", "Anstoss im Ziel-Modus ohne Zeit");
        assert!(!sent[3].starts_with('['), "Hinweis der App ohne Zeit: {}", sent[3]);
        assert_eq!(sent[4], "Teilfrage", "Auftrag an einen Hilfsagenten ohne Zeit");
        assert_eq!(sent[5], "ohne Zeit");
        // Im gespeicherten Chat steht der Zeitstempel nicht im Text
        assert_eq!(list[0]["content"], "Bis wann muss das fertig sein?");
    }

    #[tokio::test]
    async fn auto_modus_alle_werkzeuge_kein_planwerkzeug() {
        let t = make(Fake::new(vec![text("ok")]), auto);
        t.send("Hallo").await;
        let names = tool_names(&t.ask.requests()[0]);
        assert!(names.contains(&"write_file".to_string()));
        assert!(!names.contains(&"plan_vorlegen".to_string()));
    }

    #[tokio::test]
    async fn verbindung_weg_wartet_und_versucht_es_nochmals_mit_hinweis() {
        let ask = Fake::new(vec![fail(anyhow::anyhow!("net::ERR_INTERNET_DISCONNECTED")), fail(status("ASK: Bad Gateway", 502)), text("Geschafft.")]);
        let t = make(ask, |o| o.retry_waits = Some(vec![0.01, 0.01, 0.01]));
        t.send("Hallo").await;
        let retries = t.events_of("retry");
        assert_eq!(retries.len(), 2);
        assert!(js_string(&retries[0]["text"]).contains("Neuer Versuch"));
        assert!(t.events_of("error").is_empty());
        assert_eq!(t.agent.messages().last().unwrap()["content"], "Geschafft.");
    }

    #[tokio::test]
    async fn wiederholen_gibt_nach_den_versuchen_auf_fehler_vom_modell_werden_nicht_wiederholt() {
        let net = || fail(anyhow::anyhow!("fetch failed"));
        let t = make(Fake::new(vec![net(), net(), net()]), |o| o.retry_waits = Some(vec![0.01, 0.01]));
        t.send("Hallo").await;
        assert_eq!(t.events_of("retry").len(), 2);
        assert!(t.events_of("error").iter().any(|e| js_string(&e["text"]).contains("fetch failed")));

        let b = make(Fake::new(vec![fail(status("ASK: model not found", 404))]), |o| o.retry_waits = Some(vec![0.01]));
        b.send("Hallo").await;
        assert_eq!(b.events_of("retry").len(), 0);
        assert_eq!(b.ask.requests().len(), 1);
    }

    #[tokio::test]
    async fn stoppen_waehrend_des_wartens_bricht_ab() {
        let t = make(Fake::new(vec![fail(anyhow::anyhow!("socket hang up"))]), |o| o.retry_waits = Some(vec![30.0]));
        let agent = t.agent.clone();
        t.agent.events.on("event", move |ev| {
            if ev["type"] == "retry" {
                agent.stop();
            }
        });
        let start = std::time::Instant::now();
        t.send("Hallo").await;
        assert!(start.elapsed() < Duration::from_secs(5), "wartet nicht die ganzen 30 s");
        assert!(t.events_of("notice").iter().any(|e| e["text"] == "Gestoppt."));
    }

    #[tokio::test]
    async fn at_datei_nur_vorhandene_pfade_auch_in_anfuehrungszeichen_gehen_als_hinweis_ans_modell() {
        let files = ["src/app.js", "Mein Bericht.docx"];
        let exists = |r: &str| files.contains(&r);
        assert_eq!(mentions_in("Schau @src/app.js und @\"Mein Bericht.docx\", nicht @fehlt.txt oder mail@x.ch", &exists), ["src/app.js", "Mein Bericht.docx"]);
        let t = make(Fake::new(vec![text("ok")]), |o| {
            o.file_exists = Arc::new(|r| r == "src/app.js" || r == "Mein Bericht.docx");
            auto(o);
        });
        t.send("Erklär @src/app.js.").await;
        assert_eq!(t.agent.messages()[0]["mentions"], json!(["src/app.js"]));
        let out = api_messages("sys", &t.agent.messages(), false, None, &NORMAL);
        let user = out.iter().find(|m| m["role"] == "user").unwrap();
        assert!(Regex::new(r"Mit @ erwähnt.*src/app\.js").unwrap().is_match(user["content"].as_str().unwrap()));
    }

    #[tokio::test]
    async fn rueckgaengig_bei_einem_frueheren_auftrag_markiert_auch_die_spaeteren() {
        let slot: SnapshotSlot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let t = make(Fake::new(vec![text("eins"), text("zwei"), text("drei")]), |o| {
            o.get_snapshots = Arc::new(move || s2.lock().clone());
            auto(o);
        });
        *slot.lock() = Some(Arc::new(Snapshots::new(t.folder.path(), None)));
        t.send("Erster").await;
        t.send("Zweiter").await;
        t.send("Dritter").await;
        std::fs::write(t.folder.path().join("a.txt"), "neu").unwrap();
        let ids: Vec<String> = t.agent.messages().iter().filter(|m| m["role"] == "user" && truthy(&m["snapshot"])).map(|m| js_string(&m["snapshot"])).collect();
        assert_eq!(ids.len(), 3);
        let res = t.agent.undo(&ids[1]).await;
        assert_eq!(res["ok"], true, "{res}");
        let undone = || -> Vec<bool> { t.agent.messages().iter().filter(|m| m["role"] == "user" && truthy(&m["snapshot"])).map(|m| truthy(&m["undone"])).collect() };
        assert_eq!(undone(), [false, true, true]);
        assert!(!t.folder.path().join("a.txt").exists(), "vor dem zweiten Auftrag gab es a.txt nicht");
        // Wiederherstellen: a.txt ist zurück, die Aufträge gelten wieder; ein zweites Mal geht nicht
        let note = t.agent.messages().iter().find(|m| m["note"] == "undo").cloned().unwrap();
        let redo = js_string(&note["redo"]);
        assert!(!redo.is_empty(), "{note}");
        let res = t.agent.redo(&redo).await;
        assert_eq!(res["ok"], true, "{res}");
        assert_eq!(std::fs::read_to_string(t.folder.path().join("a.txt")).unwrap(), "neu");
        assert_eq!(undone(), [false, false, false]);
        assert!(t.events_of("redo").iter().any(|e| e["snapshots"].as_array().is_some_and(|a| a.len() == 2)));
        assert_eq!(t.agent.redo(&redo).await["ok"], false);
        // der Verlauf für die Oberfläche kennt redo und redone
        let shown = t.agent.messages().iter().any(|m| m["note"] == "undo" && truthy(&m["redone"]));
        assert!(shown);
    }

    // ---------- Prüfung im Modus «Auto» (review.rs) ----------

    fn review_agent(ask: Arc<Fake>, review: ReviewFn, mode: &'static str) -> T {
        let t = make(ask, |o| {
            o.get_approval_mode = Arc::new(|| "alle".into());
            o.get_mode = Arc::new(move || mode.into());
            o.review = Some(review);
        });
        answer_approvals(&t, &["no", "no", "no", "no"]);
        t
    }

    fn cmd(id: &str, command: &str) -> ToolCall {
        call(id, "run_command", json!({ "command": command }))
    }

    #[tokio::test]
    async fn auto_harmloser_befehl_laeuft_ohne_rueckfrage_derselbe_wird_nicht_nochmals_geprueft() {
        let seen: Arc<Mutex<Vec<ReviewRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let review: ReviewFn = Arc::new(move |r| {
            s2.lock().push(r);
            Box::pin(async { Ok(Some(crate::review::Verdict { dangerous: false, reason: String::new() })) })
        });
        let ask = Fake::new(vec![calls(vec![cmd("a", "python test.py")]), calls(vec![cmd("b", "python test.py")]), text("ok")]);
        let t = review_agent(ask, review, "auto");
        t.send("Teste mein Skript").await;
        let seen = seen.lock();
        assert_eq!(seen.len(), 1, "zweites Mal aus dem Gedächtnis des Chats");
        assert_eq!(seen[0].task, "Teste mein Skript");
        assert_eq!(seen[0].args["command"], "python test.py");
        assert!(t.events_of("approval").is_empty());
        assert!(!t.events_of("review").is_empty());
    }

    #[tokio::test]
    async fn auto_gefaehrlicher_befehl_wird_zur_rueckfrage_mit_dem_grund_des_pruefers() {
        let review: ReviewFn = Arc::new(|_| Box::pin(async { Ok(Some(crate::review::Verdict { dangerous: true, reason: "Der Befehl ändert die Registry.".into() })) }));
        let ask = Fake::new(vec![calls(vec![cmd("a", "reg add HKCU\\Software\\X /v Y /d 1")]), text("ok")]);
        let t = review_agent(ask, review, "auto");
        t.send("Mach was").await;
        let approval = &t.events_of("approval")[0];
        assert_eq!(approval["reason"], "Der Befehl ändert die Registry.");
        assert_eq!(approval["reviewed"], true);
        assert_eq!(t.events_of("tool-end")[0]["summary"], "abgelehnt");
    }

    #[tokio::test]
    async fn auto_lesen_ohne_pruefung_pruefung_kaputt_feste_regeln() {
        let count = Arc::new(AtomicUsize::new(0));
        let c2 = count.clone();
        let review: ReviewFn = Arc::new(move |_| {
            c2.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Err(anyhow::anyhow!("ASK weg")) })
        });
        let ask = Fake::new(vec![
            calls(vec![call("r", "read_file", json!({ "path": "a.txt" }))]),
            calls(vec![cmd("d", "del alt.txt")]),
            calls(vec![cmd("p", "python x.py")]),
            text("ok"),
        ]);
        let t = review_agent(ask, review, "auto");
        t.send("Räum auf").await;
        assert_eq!(count.load(Ordering::SeqCst), 2, "nur die zwei Befehle geprüft");
        let approvals = t.events_of("approval");
        assert_eq!(approvals.len(), 1, "nur das Löschen fragt nach (Regel)");
        assert!(js_string(&approvals[0]["reason"]).contains("Prüfung durch ASK war nicht möglich"));
    }

    #[tokio::test]
    async fn nachfragen_fragt_vor_jedem_befehl_ohne_pruefer() {
        let count = Arc::new(AtomicUsize::new(0));
        let c2 = count.clone();
        let review: ReviewFn = Arc::new(move |_| {
            c2.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(Some(crate::review::Verdict { dangerous: false, reason: String::new() })) })
        });
        let t = review_agent(Fake::new(vec![calls(vec![cmd("a", "dir")]), text("ok")]), review, "nachfragen");
        t.send("Zeig").await;
        assert_eq!(count.load(Ordering::SeqCst), 0);
        assert_eq!(t.events_of("approval").len(), 1);
    }

    // ---------- helpers.test.js (Agent) ----------

    /// ASK-Ersatz für die Hilfsagenten-Tests: Hilfsagenten erkennt man am Systemprompt
    struct HelperFake {
        main: Mutex<VecDeque<Completion>>,
        requests: Mutex<Vec<ChatRequest>>,
        running: AtomicUsize,
        most: AtomicUsize,
    }

    fn is_helper(req: &ChatRequest) -> bool {
        js_string(&req.messages[0]["content"]).starts_with("Du bist ein Hilfsagent")
    }

    #[async_trait]
    impl ChatApi for HelperFake {
        async fn chat(&self, req: ChatRequest) -> Result<Completion> {
            self.requests.lock().push(req.clone());
            if !is_helper(&req) {
                return Ok(self.main.lock().pop_front().unwrap());
            }
            let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(20)).await;
            self.running.fetch_sub(1, Ordering::SeqCst);
            Ok(completion(&format!("Antwort zu {}", js_string(&req.messages.last().unwrap()["content"])), vec![]))
        }
    }

    fn helper_fake(main: Vec<Completion>) -> Arc<HelperFake> {
        Arc::new(HelperFake { main: Mutex::new(main.into()), requests: Mutex::new(Vec::new()), running: AtomicUsize::new(0), most: AtomicUsize::new(0) })
    }

    fn helper_agent(fake: Arc<HelperFake>, tweak: impl FnOnce(&mut AgentOptions)) -> (Arc<Agent>, tempfile::TempDir, Arc<Mutex<Vec<Value>>>) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().to_string_lossy().to_string();
        let mut o = AgentOptions::new(fake, move || path.clone(), || "gross".to_string());
        o.terminal = Some(Arc::new(EndpointSnapshot { state: "gestoppt".into(), port: 0, key: String::new() }));
        o.get_system_prompt = Arc::new(|_| "sys".into());
        o.get_approval_mode = Arc::new(|| "heikel".into());
        tweak(&mut o);
        let agent = Agent::new(o);
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev = events.clone();
        agent.events.on("event", move |e| ev.lock().push(e.clone()));
        (agent, folder, events)
    }

    #[tokio::test]
    async fn agent_vier_hilfsagenten_in_einem_schritt_drei_gleichzeitig_eigenes_modell_ergebnisse_in_reihenfolge() {
        let four: Vec<ToolCall> = (1..=4).map(|n| call(&format!("h{n}"), "hilfsagent", json!({ "titel": format!("Teil {n}"), "auftrag": format!("Teil {n} klären") }))).collect();
        let fake = helper_fake(vec![completion("", four), completion("Alles zusammengetragen.", vec![])]);
        let (agent, _folder, events) = helper_agent(fake.clone(), |o| o.get_helper_model = Arc::new(|| "klein".into()));
        agent.run_turn("Finde alles heraus", vec![], json!({})).await;
        assert_eq!(fake.most.load(Ordering::SeqCst), 3, "höchstens drei gleichzeitig");
        let requests = fake.requests.lock().clone();
        assert!(requests.iter().filter(|r| is_helper(r)).all(|r| r.model == "klein"));
        assert!(requests.iter().filter(|r| !is_helper(r)).all(|r| r.model == "gross"));
        assert!(tool_names(&requests[0]).contains(&"teilaufgabe".to_string()), "Werkzeug angeboten (hilfsagent bleibt als alter Name gültig)");
        let last = requests.iter().rfind(|r| !is_helper(r)).unwrap();
        let results: Vec<&Value> = last.messages.iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(results.iter().map(|m| js_string(&m["tool_call_id"])).collect::<Vec<_>>(), ["h1", "h2", "h3", "h4"]);
        assert!(js_string(&results[2]["content"]).contains("Antwort zu Teil 3 klären"));
        let events = events.lock();
        assert_eq!(events.iter().filter(|e| e["type"] == "tool-start").count(), 4, "jeder Hilfsagent einmal gestartet");
        assert!(events.iter().any(|e| e["type"] == "tool-progress" && e["id"] == "h1"));
        assert!(!events.iter().any(|e| e["type"] == "approval"), "keine Rückfrage");
    }

    // ---------- Subagents (E100) ----------

    #[tokio::test]
    async fn teilaufgaben_melden_sich_bei_der_ansicht_agents_und_bleiben_im_verlauf() {
        let three: Vec<ToolCall> = ["Startseite", "Kontakt", "Galerie"].iter().enumerate()
            .map(|(n, t)| call(&format!("s{n}"), "teilaufgabe", json!({ "titel": t, "auftrag": format!("Untersuche {t}"), "typ": "erkunden" }))).collect();
        let fake = helper_fake(vec![completion("", three), completion("Alles passt zusammen.", vec![])]);
        let (agent, _folder, events) = helper_agent(fake.clone(), |o| o.get_parallel = Arc::new(|| 2));
        agent.run_turn("Untersuche die Webseite", vec![], json!({})).await;
        assert_eq!(fake.most.load(Ordering::SeqCst), 2, "Einstellung «Subagents gleichzeitig»");
        // Bericht im festen Aufbau, Schritte und Phasen als Ereignisse
        let last = fake.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let result = last.messages.iter().find(|m| m["role"] == "tool").unwrap();
        let text = js_string(&result["content"]);
        assert!(text.starts_with("Bericht der Teilaufgabe «Startseite»:\n## Gemacht\nAntwort zu Untersuche Startseite"), "{text}");
        assert!(text.contains("## Geänderte Dateien\nkeine") && text.contains("## Probleme\n–"), "{text}");
        let helper_req = fake.requests.lock().iter().find(|r| is_helper(r)).cloned().unwrap();
        assert!(js_string(&helper_req.messages[0]["content"]).contains("## Gemacht"), "Bericht im Systemprompt verlangt");
        let ev = events.lock().clone();
        let starts: Vec<&Value> = ev.iter().filter(|e| e["type"] == "sub-start").collect();
        assert_eq!(starts.iter().map(|e| e["nr"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(starts[2]["titel"], "Galerie");
        assert_eq!(starts[0]["status"], "wartet");
        assert_eq!(ev.iter().filter(|e| e["type"] == "sub-status" && e["status"] == "arbeitet").count(), 3);
        assert_eq!(ev.iter().filter(|e| e["type"] == "sub-end" && e["ok"] == true).count(), 3);
        let phases: Vec<String> = ev.iter().filter(|e| e["type"] == "phase").map(|e| js_string(&e["phase"])).collect();
        assert_eq!(phases, ["abarbeiten", "zusammenführen", "fertig"]);
        // Gespeichert: der Stand jedes Subagents an seinem Ergebnis, damit ein geladener Chat dasselbe zeigt
        let saved = agent.transcript();
        let tools: Vec<&Value> = saved.as_array().unwrap().iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(tools[1]["sub"]["titel"], "Kontakt");
        assert_eq!(tools[1]["sub"]["status"], "fertig");
        assert_eq!(tools[1]["sub"]["nr"], 2);
    }

    #[tokio::test]
    async fn eigener_typ_aus_ask_agents_und_unbekannter_typ() {
        let calls = vec![
            call("a", "teilaufgabe", json!({ "titel": "Links prüfen", "auftrag": "Finde kaputte Links", "typ": "linkpruefer" })),
            call("b", "teilaufgabe", json!({ "titel": "Bauen", "auftrag": "Bau alles", "typ": "zaubern" })),
        ];
        let fake = helper_fake(vec![completion("", calls), completion("Ok.", vec![])]);
        let (agent, folder, events) = helper_agent(fake.clone(), |_| {});
        std::fs::create_dir_all(folder.path().join(".ask/agents")).unwrap();
        std::fs::write(folder.path().join(".ask/agents/linkpruefer.md"),
            "---\nname: linkpruefer\nbeschreibung: Findet kaputte Links\nwerkzeuge: read_file, search_text, server_starten\n---\nPrüfe jedes href.").unwrap();
        agent.run_turn("Prüf die Links", vec![], json!({})).await;
        let requests = fake.requests.lock().clone();
        assert!(js_string(&requests[0].tools.as_ref().unwrap().iter().find(|t| t["function"]["name"] == "teilaufgabe").unwrap()["function"]["description"]).contains("linkpruefer (Findet kaputte Links)"));
        let helper = requests.iter().find(|r| is_helper(r)).unwrap();
        let names = tool_names(helper);
        assert_eq!(names, ["read_file", "search_text"], "Werkzeuge des Typs, nur erlaubte (server_starten fällt weg)");
        assert!(js_string(&helper.messages[0]["content"]).contains("# Typ «linkpruefer»\nPrüfe jedes href."));
        let last = requests.iter().rfind(|r| !is_helper(r)).unwrap();
        let unknown = last.messages.iter().find(|m| m["tool_call_id"] == "b").unwrap();
        assert!(js_string(&unknown["content"]).contains("Den Typ «zaubern» gibt es nicht. Verfügbar: erkunden, umsetzen, linkpruefer, security, reviewer, tester, doku."), "{unknown}");
        assert!(events.lock().iter().any(|e| e["type"] == "sub-end" && e["id"] == "b" && e["status"] == "fehler"));
    }

    #[tokio::test]
    async fn teilaufgaben_im_textmodus() {
        // Kleine Modelle ohne native Werkzeuge schreiben die Aufrufe als <tool_call> in den Text (E19)
        let text = "Ich teile auf.\n<tool_call>\n{\"name\": \"teilaufgabe\", \"arguments\": {\"titel\": \"A\", \"auftrag\": \"Lies A\"}}\n</tool_call>\n<tool_call>\n{\"name\": \"teilaufgabe\", \"arguments\": {\"titel\": \"B\", \"auftrag\": \"Lies B\"}}\n</tool_call>";
        let fake = helper_fake(vec![completion(text, vec![]), completion("Fertig.", vec![])]);
        let (agent, _folder, events) = helper_agent(fake.clone(), |_| {});
        agent.run_turn("Teil das auf", vec![], json!({})).await;
        assert_eq!(fake.requests.lock().iter().filter(|r| is_helper(r)).count(), 2, "beide Subagents liefen");
        assert_eq!(events.lock().iter().filter(|e| e["type"] == "sub-end" && e["ok"] == true).count(), 2);
    }

    // ---------- ASK Code (E102) ----------

    #[tokio::test]
    async fn code_sitzung_ab_der_ersten_eingabe_eigener_prompt_ohne_docs_und_bilder_kein_lernmodus() {
        let t = make(Fake::new(vec![text("Ok."), text("Weiter.")]), |o| o.get_code_prompt = Arc::new(|| "\n\n# ASK Code\nLies zuerst.".into()));
        t.agent.run_turn("Fix den Login", vec![], json!({ "code": true })).await;
        assert!(t.agent.is_code());
        assert_eq!(t.agent.state()["code"], true);
        assert_eq!(t.agent.list(&t.folder())[0]["code"], true, "Liste links weiss, welche Chats Code-Sitzungen sind");
        let req = &t.ask.requests()[0];
        assert!(js_string(&req.messages[0]["content"]).contains("# ASK Code\nLies zuerst."));
        let names = tool_names(req);
        assert!(!names.iter().any(|n| n.starts_with("doc_") || n == "bild_erstellen"), "{names:?}");
        assert!(names.contains(&"edit_file".to_string()) && names.contains(&"teilaufgabe".to_string()));
        assert!(!t.agent.set_learn(true), "kein Lernmodus in ASK Code");
        // Ein normaler Chat wird nicht nachträglich zur Code-Sitzung
        let n = make(Fake::new(vec![text("Ok."), text("Ok.")]), |o| o.get_code_prompt = Arc::new(|| "# ASK Code".into()));
        n.agent.run_turn("Hallo", vec![], json!({})).await;
        n.agent.run_turn("Jetzt Code", vec![], json!({ "code": true })).await;
        assert!(!n.agent.is_code());
        assert!(!js_string(&n.ask.requests()[1].messages[0]["content"]).contains("# ASK Code"));
    }

    #[tokio::test]
    async fn code_modi_aenderungen_erlauben_und_alles_erlauben() {
        for (mode, expect) in [("nachfragen", vec!["write_file", "run_command"]), ("dateien", vec!["run_command"]), ("alles", vec![])] {
            let asked: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let a2 = asked.clone();
            let calls_ = vec![call("w", "write_file", json!({ "path": "a.txt", "content": "x" })), call("d", "run_command", json!({ "command": "del alt.txt" }))];
            let t = make(Fake::new(vec![calls(calls_), text("Ok.")]), move |o| {
                o.get_code_mode = Arc::new(move || mode.to_string());
                o.get_approval_mode = Arc::new(|| "alle".into());
                o.file_exists = Arc::new(|_| true);
                o.auto_approve = Some(Arc::new(move |risk: Risk| { a2.lock().push(risk.kind.clone()); Box::pin(async { "yes".to_string() }) }));
            });
            t.agent.run_turn("Räum auf", vec![], json!({ "code": true })).await;
            let kinds = asked.lock().clone();
            let names: Vec<&str> = kinds.iter().map(|k| if k == "loeschen" || k == "befehl" { "run_command" } else { "write_file" }).collect();
            assert_eq!(names, expect, "Modus {mode}: {kinds:?}");
        }
    }

    // ---------- Hooks (E103) ----------

    /// Terminal für Hooks: schreibt Dateien, merkt sich Befehle; «fail» schlägt immer fehl, «npm test» beim ersten Mal
    async fn hook_terminal(dir: PathBuf, cmds: Arc<Mutex<Vec<String>>>) -> (crate::askapi::test_http::TestServer, EndpointSnapshot) {
        use crate::askapi::test_http::{serve, Resp};
        let server = serve(move |req| {
            if req.method == "POST" && req.path == "/files/write" {
                let b = req.json();
                std::fs::write(dir.join(js_string(&b["path"])), js_string(&b["content"])).unwrap();
                return Resp::json(200, &json!({ "path": b["path"] }));
            }
            if req.method == "POST" && req.path.starts_with("/execute") {
                let c = js_string(&req.json()["command"]);
                let mut list = cmds.lock();
                list.push(c.clone());
                let first_test = c == "npm test" && list.iter().filter(|x| **x == c).count() == 1;
                let code = if c.contains("fail") || first_test { 1 } else { 0 };
                let out = if code == 1 { "1 Test fehlgeschlagen" } else { "alles ok" };
                return Resp::json(200, &json!({ "id": "p", "status": "exited", "exit_code": code, "output": [{ "type": "stdout", "data": out }], "next_offset": 1 }));
            }
            Resp::json(404, &json!({ "detail": "nicht da" }))
        }).await;
        let port: u16 = server.url.rsplit(':').next().unwrap().parse().unwrap();
        (server, EndpointSnapshot { state: "läuft".into(), port, key: "k".into() })
    }

    fn write_hooks(dir: &tempfile::TempDir, json: &str) {
        std::fs::create_dir_all(dir.path().join(".ask")).unwrap();
        std::fs::write(dir.path().join(crate::hooks::FILE), json).unwrap();
    }

    #[tokio::test]
    async fn hooks_vor_nach_und_ende_nach_bestaetigung() {
        let dir = tempfile::tempdir().unwrap();
        write_hooks(&dir, r#"{ "vor": [{ "werkzeug": "write_file", "befehl": "npm run lint" }], "nach": ["fmt {pfad}"], "ende": ["npm test"] }"#);
        let cmds = Arc::new(Mutex::new(Vec::new()));
        let (_srv, term) = hook_terminal(dir.path().to_path_buf(), cmds.clone()).await;
        let main = vec![completion("", vec![call("w", "write_file", json!({ "path": "a.txt", "content": "x" }))]), completion("Fertig.", vec![]), completion("Test behoben.", vec![])];
        let (confirms, titles) = (Arc::new(Mutex::new(Vec::<String>::new())), Arc::new(Mutex::new(Vec::<String>::new())));
        let (c2, t2) = (confirms.clone(), titles.clone());
        let (agent, crew, events) = crew_agent(main, &dir, term, move |o| {
            o.get_code_mode = Arc::new(|| "nachfragen".into());
            o.get_approval_mode = Arc::new(|| "alle".into());
            o.confirm = Some(Arc::new(move |m, d, _o| { c2.lock().push(format!("{m}\n{d}")); Box::pin(async { Confirmed { ok: true, checked: false } }) }));
            o.auto_approve = Some(Arc::new(move |risk: Risk| { t2.lock().push(risk.title.clone()); Box::pin(async { "yes".to_string() }) }));
        });
        agent.run_turn("Schreib a.txt", vec![], json!({ "code": true })).await;
        assert_eq!(*cmds.lock(), vec!["npm run lint", "fmt \"a.txt\"", "npm test", "npm test"], "vor, nach, ende (fehlgeschlagen und nochmals)");
        assert!(dir.path().join("a.txt").exists());
        let c = confirms.lock().clone();
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(c[0].contains("vor write_file: npm run lint") && c[0].contains("ende: npm test"));
        assert!(titles.lock().iter().filter(|t| t.starts_with("Hook: ")).count() == 4, "{:?}", titles.lock());
        // Das Modell sieht die Ausgabe von «nach» beim Werkzeug und den Fehler von «ende» als Nachricht
        let last = crew.requests.lock().last().cloned().unwrap();
        let tool = last.messages.iter().find(|m| m["tool_call_id"] == "w").unwrap();
        assert!(js_string(&tool["content"]).contains("[Hook nach] `fmt \"a.txt\"` lief durch"), "{tool}");
        assert!(last.messages.iter().any(|m| m["role"] == "user" && js_string(&m["content"]).contains("[Hook ende] `npm test` ist fehlgeschlagen:")));
        assert!(!events.lock().iter().any(|e| e["type"] == "notice" && js_string(&e["text"]).contains("weiter einen Fehler")));

        // Zweiter Auftrag mit derselben Datei: keine neue Rückfrage. Nur lesen: «ende» läuft nicht
        cmds.lock().clear();
        crew.main.lock().push_back(completion("Nur geschaut.", vec![]));
        agent.run_turn("Was steht da?", vec![], json!({})).await;
        assert_eq!(confirms.lock().len(), 1);
        assert!(cmds.lock().is_empty(), "{:?}", cmds.lock());

        // Geänderte Datei: neue Rückfrage. Ein fehlgeschlagener «vor»-Hook stoppt das Werkzeug
        write_hooks(&dir, r#"{ "vor": [{ "werkzeug": "write_file", "befehl": "lint fail" }] }"#);
        crew.main.lock().extend([completion("", vec![call("w2", "write_file", json!({ "path": "b.txt", "content": "y" }))]), completion("Lint meldet Fehler.", vec![])]);
        agent.run_turn("Schreib b.txt", vec![], json!({})).await;
        assert_eq!(confirms.lock().len(), 2);
        assert!(!dir.path().join("b.txt").exists(), "vor-Hook fehlgeschlagen: nicht geschrieben");
        let last = crew.requests.lock().last().cloned().unwrap();
        let tool = last.messages.iter().find(|m| m["tool_call_id"] == "w2").unwrap();
        assert!(js_string(&tool["content"]).contains("[Hook vor] `lint fail` ist fehlgeschlagen"), "{tool}");
    }

    #[tokio::test]
    async fn hooks_abgelehnt_im_planmodus_und_in_normalen_chats_nicht() {
        let dir = tempfile::tempdir().unwrap();
        write_hooks(&dir, r#"{ "nach": [{ "werkzeug": "*", "befehl": "echo nach" }] }"#);
        let cmds = Arc::new(Mutex::new(Vec::new()));
        let (_srv, term) = hook_terminal(dir.path().to_path_buf(), cmds.clone()).await;
        let w = |id: &str| completion("", vec![call(id, "write_file", json!({ "path": format!("{id}.txt"), "content": "x" }))]);
        let main = vec![w("n1"), completion("Ok.", vec![]), w("n2"), completion("Ok.", vec![])];
        let confirms = Arc::new(AtomicUsize::new(0));
        let c2 = confirms.clone();
        let (agent, crew, _events) = crew_agent(main, &dir, term, move |o| {
            o.get_code_mode = Arc::new(|| "alles".into());
            o.confirm = Some(Arc::new(move |_m, _d, _o| { c2.fetch_add(1, Ordering::SeqCst); Box::pin(async { Confirmed::default() }) }));
        });
        // Normaler Chat: keine Hooks, keine Rückfrage
        agent.run_turn("Schreib", vec![], json!({})).await;
        assert_eq!(confirms.load(Ordering::SeqCst), 0);
        assert!(cmds.lock().is_empty());
        // Code-Sitzung, Person sagt Nein: bis zum Neustart nicht mehr gefragt
        let (agent2, _c, _e) = crew_agent(vec![w("c1"), completion("Ok.", vec![]), w("c2"), completion("Ok.", vec![])], &dir, hook_terminal(dir.path().to_path_buf(), cmds.clone()).await.1, {
            let c3 = confirms.clone();
            move |o| {
                o.get_code_mode = Arc::new(|| "alles".into());
                o.confirm = Some(Arc::new(move |_m, _d, _o| { c3.fetch_add(1, Ordering::SeqCst); Box::pin(async { Confirmed::default() }) }));
            }
        });
        agent2.run_turn("Schreib", vec![], json!({ "code": true })).await;
        agent2.run_turn("Nochmal", vec![], json!({})).await;
        assert_eq!(confirms.load(Ordering::SeqCst), 1);
        assert!(cmds.lock().is_empty());
        drop(crew);
        // Planmodus: Hooks laufen nicht und fragen nicht
        let dir2 = tempfile::tempdir().unwrap();
        write_hooks(&dir2, r#"{ "ende": ["npm test"] }"#);
        let (agent3, _c, _e) = crew_agent(vec![completion("Plan folgt.", vec![])], &dir2, hook_terminal(dir2.path().to_path_buf(), cmds.clone()).await.1, |o| {
            o.get_code_mode = Arc::new(|| "plan".into());
            o.confirm = Some(fixed_confirm(Confirmed { ok: true, checked: false }));
        });
        agent3.run_turn("Plane", vec![], json!({ "code": true })).await;
        assert!(agent3.inner.lock().hooks.is_none() && cmds.lock().is_empty());
    }

    // ---------- Subagents «umsetzen» (E101) ----------

    /// Nachbau des Terminals: schreibt wirklich in den Ordner, Befehle sind gleich fertig (zählt gleichzeitige)
    async fn writing_terminal(dir: PathBuf, running: Arc<AtomicUsize>, most: Arc<AtomicUsize>) -> (crate::askapi::test_http::TestServer, EndpointSnapshot) {
        use crate::askapi::test_http::{serve, Resp};
        let server = serve(move |req| {
            let path = req.path.as_str();
            if req.method == "POST" && path == "/files/write" {
                let b = req.json();
                let f = dir.join(js_string(&b["path"]));
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::write(&f, js_string(&b["content"])).unwrap();
                return Resp::json(200, &json!({ "path": b["path"] }));
            }
            if req.method == "POST" && path.starts_with("/execute") {
                let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(30));
                running.fetch_sub(1, Ordering::SeqCst);
                return Resp::json(200, &json!({ "id": "p", "status": "exited", "exit_code": 0, "output": [{ "type": "stdout", "data": "3 Tests ok" }], "next_offset": 1 }));
            }
            Resp::json(404, &json!({ "detail": "nicht da" }))
        }).await;
        let port: u16 = server.url.rsplit(':').next().unwrap().parse().unwrap();
        (server, EndpointSnapshot { state: "läuft".into(), port, key: "k".into() })
    }

    /// Subagent nach Drehbuch: Werkzeugaufrufe je nach Auftrag, dann der Bericht
    struct Crew {
        main: Mutex<VecDeque<Completion>>,
        requests: Mutex<Vec<ChatRequest>>,
    }

    #[async_trait]
    impl ChatApi for Crew {
        async fn chat(&self, req: ChatRequest) -> Result<Completion> {
            self.requests.lock().push(req.clone());
            if !is_helper(&req) {
                return Ok(self.main.lock().pop_front().unwrap_or_else(|| completion("Fertig.", vec![])));
            }
            let task = js_string(&req.messages.iter().find(|m| m["role"] == "user").unwrap()["content"]);
            let done = req.messages.iter().filter(|m| m["role"] == "tool").count();
            let plan: Vec<ToolCall> = match task.as_str() {
                "start" => vec![call("w1", "write_file", json!({ "path": "start.html", "content": "<h1>Start</h1>" })), call("w2", "write_file", json!({ "path": "index.html", "content": "fremd" })), call("c1", "run_command", json!({ "command": "npm test" }))],
                "galerie" => vec![call("g1", "write_file", json!({ "path": "galerie/a.html", "content": "<img>" })), call("c2", "run_command", json!({ "command": "npm test" }))],
                t if t.starts_with("galerie2") => vec![call("g2", "write_file", json!({ "path": "galerie/b.html", "content": "<img>" }))],
                // Versucht, über «..» aus seinem Ordner zu schreiben
                "ausbruch" => vec![call("a1", "write_file", json!({ "path": "galerie/../geheim.txt", "content": "x" })), call("a2", "write_file", json!({ "path": "galerie\\..\\geheim2.txt", "content": "x" }))],
                // Absprache (E105): der Worker schreibt erst unsicher, nach den Befunden sicher
                t if t.starts_with("login") => vec![call("l1", "write_file", json!({ "path": "login.js", "content": if t.contains("# Befunde von") { "sicher" } else { "unsicher" } }))],
                // Bricht beim ersten Mal ohne Ergebnis ab (leer, auch nach dem Nachfragen), der zweite Versuch klappt (E107)
                t if t.starts_with("wackel") && !t.contains("# Zweiter Versuch") => return Ok(completion("", vec![])),
                // Tester an einen Worker gekoppelt: schreibt seinen Test, rot solange login.js unsicher ist
                t if t.starts_with("testen") => {
                    if done == 0 { vec![call("t1", "write_file", json!({ "path": "tests/login.test.js", "content": "test()" }))] } else {
                        let verdict = if t.contains("unsicher") { "## Probleme\n- tests/login.test.js: 1 Test rot\nErgebnis: Befunde" } else { "## Gemacht\nTests grün\nErgebnis: ok" };
                        return Ok(completion(verdict, vec![]));
                    }
                }
                // Der Prüfer sieht den Inhalt im Auftrag
                t if t.starts_with("sicherheit") => {
                    let verdict = if t.contains("unsicher") { "## Probleme\n- login.js:1 Passwort im Klartext\nErgebnis: Befunde" } else { "## Gemacht\ngeprüft\n## Probleme\n–\nErgebnis: ok" };
                    return Ok(completion(verdict, vec![]));
                }
                _ => vec![],
            };
            Ok(if done == 0 && !plan.is_empty() { completion("", plan) } else { completion(&format!("## Gemacht\n{task} erledigt\n## Geänderte Dateien\n- erfunden.txt"), vec![]) })
        }
    }

    fn crew_agent(main: Vec<Completion>, dir: &tempfile::TempDir, terminal: EndpointSnapshot, tweak: impl FnOnce(&mut AgentOptions)) -> (Arc<Agent>, Arc<Crew>, Arc<Mutex<Vec<Value>>>) {
        let crew = Arc::new(Crew { main: Mutex::new(main.into()), requests: Mutex::new(Vec::new()) });
        let path = dir.path().to_string_lossy().to_string();
        let mut o = AgentOptions::new(crew.clone(), move || path.clone(), || "gross".to_string());
        o.terminal = Some(Arc::new(terminal));
        o.get_system_prompt = Arc::new(|_| "sys".into());
        o.get_mode = Arc::new(|| "nachfragen".into());
        o.get_approval_mode = Arc::new(|| "heikel".into());
        tweak(&mut o);
        let agent = Agent::new(o);
        let events = Arc::new(Mutex::new(Vec::new()));
        let ev = events.clone();
        agent.events.on("event", move |e| ev.lock().push(e.clone()));
        (agent, crew, events)
    }

    fn sub_call(id: &str, titel: &str, auftrag: &str, dateien: &[&str]) -> ToolCall {
        call(id, "teilaufgabe", json!({ "titel": titel, "auftrag": auftrag, "typ": "umsetzen", "dateien": dateien }))
    }

    /// Haupt-Agent nach Drehbuch, Subagents langsam (zählt, wie viele gleichzeitig laufen)
    struct Slow {
        main: Mutex<VecDeque<Completion>>,
        requests: Mutex<Vec<ChatRequest>>,
        running: AtomicUsize,
        most: AtomicUsize,
    }

    #[async_trait]
    impl ChatApi for Slow {
        async fn chat(&self, req: ChatRequest) -> Result<Completion> {
            self.requests.lock().push(req.clone());
            if !is_helper(&req) {
                return Ok(self.main.lock().pop_front().unwrap_or_else(|| completion("Fertig.", vec![])));
            }
            let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(150)).await;
            self.running.fetch_sub(1, Ordering::SeqCst);
            let task = js_string(&req.messages.iter().find(|m| m["role"] == "user").unwrap()["content"]);
            Ok(completion(&format!("## Gemacht\n{task} erledigt"), vec![]))
        }
    }

    fn slow_agent(main: Vec<Completion>) -> (Arc<Agent>, Arc<Slow>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let slow = Arc::new(Slow { main: Mutex::new(main.into()), requests: Mutex::new(Vec::new()), running: AtomicUsize::new(0), most: AtomicUsize::new(0) });
        let path = dir.path().to_string_lossy().to_string();
        let mut o = AgentOptions::new(slow.clone(), move || path.clone(), || "m".to_string());
        o.terminal = Some(Arc::new(EndpointSnapshot { state: "gestoppt".into(), port: 0, key: String::new() }));
        o.get_system_prompt = Arc::new(|_| "sys".into());
        o.get_code_mode = Arc::new(|| "alles".into());
        (Agent::new(o), slow, dir)
    }

    #[tokio::test]
    async fn eigenes_modell_fuer_einen_agenten() {
        let t = make(Fake::new(vec![text("Hallo.")]), |_| {});
        t.agent.set_model_override("gruppen-modell");
        assert_eq!(t.agent.model(), "gruppen-modell");
        t.agent.run_turn("Hi", vec![], json!({})).await;
        assert_eq!(t.ask.requests.lock()[0].model, "gruppen-modell", "Anfrage mit dem Modell der Gruppe");
        t.agent.set_model_override("");
        assert_eq!(t.agent.model(), "m", "leer: wieder das gewählte");
    }

    #[tokio::test]
    async fn ask_code_startet_teilaufgaben_im_hintergrund_auch_einzeln_nacheinander() {
        let sub = |id: &str, t: &str| call(id, "teilaufgabe", json!({ "titel": t, "auftrag": t, "typ": "erkunden" }));
        // Einzeln nacheinander aufgerufen, ohne abzuwarten: laufen trotzdem gleichzeitig, die App holt die Berichte
        let main = vec![completion("", vec![sub("a", "Teil A")]), completion("", vec![sub("b", "Teil B")]), completion("Fertig gestartet.", vec![]), completion("Zusammengeführt.", vec![])];
        let (agent, slow, _dir) = slow_agent(main);
        agent.run_turn("Bau alles", vec![], json!({ "code": true })).await;
        assert_eq!(slow.most.load(Ordering::SeqCst), 2, "beide gleichzeitig");
        let reqs: Vec<ChatRequest> = slow.requests.lock().iter().filter(|r| !is_helper(r)).cloned().collect();
        assert_eq!(reqs.len(), 4);
        let started = js_string(&reqs[1].messages.iter().find(|m| m["tool_call_id"] == "a").unwrap()["content"]);
        assert!(started.starts_with("Gestartet: Agent 1 «Teil A» (erkunden) arbeitet im Hintergrund"), "{started}");
        assert!(reqs[0].tools.as_ref().unwrap().iter().any(|t| t["function"]["name"] == WAIT_TOOL), "Werkzeug zum Abwarten angeboten");
        let auto = js_string(&reqs[3].messages.last().unwrap()["content"]);
        assert!(auto.starts_with("[Berichte der Teilaufgaben im Hintergrund]") && auto.contains("## Agent 1 «Teil A» (fertig)") && auto.contains("Teil B erledigt"), "{auto}");
        // Verlauf: Bericht steht am Werkzeugeintrag (Karte), Stand fertig
        let shown = agent.transcript().as_array().unwrap().iter().find(|m| m["id"] == "a").cloned().unwrap();
        assert!(js_string(&shown["output"]).contains("Teil A erledigt") && shown["sub"]["status"] == "fertig", "{shown}");
        // Mit Abwarten: Berichte als Ergebnis des Werkzeugs, keine automatische Nachricht
        let main = vec![completion("", vec![sub("a", "Teil A"), sub("b", "Teil B")]), completion("", vec![call("w", WAIT_TOOL, json!({}))]), completion("Fertig.", vec![])];
        let (agent, slow, _dir) = slow_agent(main);
        agent.run_turn("Bau alles", vec![], json!({ "code": true })).await;
        let reqs: Vec<ChatRequest> = slow.requests.lock().iter().filter(|r| !is_helper(r)).cloned().collect();
        assert_eq!(reqs.len(), 3, "keine zusätzliche Runde");
        let waited = js_string(&reqs[2].messages.iter().find(|m| m["tool_call_id"] == "w").unwrap()["content"]);
        assert!(waited.contains("Teil A erledigt") && waited.contains("Teil B erledigt"), "{waited}");
        // Normaler Chat: wie bisher in derselben Antwort, ohne Hintergrund
        let (agent, slow, _dir) = slow_agent(vec![completion("", vec![sub("a", "Teil A")]), completion("Ok.", vec![])]);
        agent.run_turn("Untersuche", vec![], json!({})).await;
        let last = slow.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        assert!(js_string(&last.messages.iter().find(|m| m["tool_call_id"] == "a").unwrap()["content"]).contains("Teil A erledigt"));
    }

    #[tokio::test]
    async fn ask_code_zwei_pruefer_die_sich_gegenseitig_pruefen_blockieren_nicht() {
        // Fehler kleiner Modelle: A prüft B und B prüft A. Im Hintergrund warteten beide aufeinander, bis «Stopp».
        let check = |id: &str, t: &str, of: &str| call(id, "teilaufgabe", json!({ "titel": t, "auftrag": t, "typ": "erkunden", "prueft": of }));
        let main = vec![completion("", vec![check("a", "Teil A", "Teil B"), check("b", "Teil B", "Teil A")]), completion("", vec![call("w", WAIT_TOOL, json!({ "titel": ["Gibt es nicht"] }))]), completion("Fertig.", vec![])];
        let (agent, slow, _dir) = slow_agent(main);
        tokio::time::timeout(Duration::from_secs(20), agent.run_turn("Prüft euch", vec![], json!({ "code": true }))).await.expect("der Auftrag endet von selbst");
        let reqs: Vec<ChatRequest> = slow.requests.lock().iter().filter(|r| !is_helper(r)).cloned().collect();
        // Der Titel beim Abwarten passt zu nichts: Die App wartet dann auf alle, statt «nichts offen» zu melden
        let waited = js_string(&reqs[2].messages.iter().find(|m| m["tool_call_id"] == "w").unwrap()["content"]);
        assert!(waited.contains("«Teil A»") && waited.contains("«Teil B»") && waited.contains("Zwei Prüfer können sich nicht gegenseitig prüfen"), "{waited}");
        // Der Stand am Werkzeugeintrag stimmt, auch wenn die Teilaufgabe sofort fertig war
        let shown = agent.transcript().as_array().unwrap().iter().find(|m| m["id"] == "a").cloned().unwrap();
        assert_eq!(shown["ok"], false, "{shown}");
        assert!(!js_string(&shown["summary"]).contains("läuft im Hintergrund"), "{shown}");
    }

    #[tokio::test]
    async fn security_prueft_den_worker_und_spricht_sich_mit_ihm_ab() {
        let dir = tempfile::tempdir().unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let check = call("s", "teilaufgabe", json!({ "titel": "Login prüfen", "auftrag": "sicherheit", "typ": "security", "prueft": "Login" }));
        let main = vec![completion("", vec![check, sub_call("w", "Login", "login", &["login.js"])]), completion("Fertig zusammengeführt.", vec![])];
        let (agent, crew, events) = crew_agent(main, &dir, term, |_| {});
        agent.run_turn("Bau den Login", vec![], json!({})).await;
        assert_eq!(std::fs::read_to_string(dir.path().join("login.js")).unwrap(), "sicher", "nach den Befunden korrigiert");
        // Rollen im Werkzeug
        let first = crew.requests.lock().iter().find(|r| !is_helper(r)).cloned().unwrap();
        let spec = first.tools.as_ref().unwrap().iter().find(|t| t["function"]["name"] == "teilaufgabe").cloned().unwrap();
        let typen = spec["function"]["parameters"]["properties"]["typ"]["enum"].to_string();
        assert!(["security", "reviewer", "tester", "doku"].iter().all(|t| typen.contains(t)), "{typen}");
        // Der Prüfer liest nur und läuft nach dem Worker, obwohl er zuerst aufgerufen wurde
        let helpers: Vec<ChatRequest> = crew.requests.lock().iter().filter(|r| is_helper(r)).cloned().collect();
        let task = |r: &ChatRequest| js_string(&r.messages.iter().find(|m| m["role"] == "user").unwrap()["content"]);
        let sec = helpers.iter().find(|r| task(r).starts_with("sicherheit")).unwrap();
        assert!(js_string(&sec.messages[0]["content"]).contains("Security-Agent") && !tool_names(sec).contains(&"write_file".to_string()));
        assert!(task(sec).contains("# Zu prüfen: die Arbeit von «Login»") && task(sec).contains("### login.js"), "{}", task(sec));
        let order: Vec<String> = helpers.iter().map(|r| task(r).chars().take(9).collect()).collect();
        assert_eq!(order.iter().filter(|t| t.starts_with("login")).count(), 4, "Worker, dann Korrektur (je mit Werkzeugschritt): {order:?}");
        assert!(order[0].starts_with("login"), "{order:?}");
        // Ergebnisse an den Orchestrator
        let last = crew.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let content = |id: &str| js_string(&last.messages.iter().find(|m| m["tool_call_id"] == id).unwrap()["content"]);
        assert!(content("w").contains("[Nach Absprache mit «Login prüfen» korrigiert, Runde 1]"), "{}", content("w"));
        assert!(content("s").starts_with("[Absprache mit «Login»: ok nach 1 Korrektur]"), "{}", content("s"));
        let shown = agent.transcript().as_array().unwrap().iter().find(|m| m["id"] == "s").cloned().unwrap();
        assert!(js_string(&shown["output"]).starts_with("[Absprache mit «Login»: ok nach 1 Korrektur]"), "auch in der Anzeige: {shown}");
        // Ansicht: Korrektur und zweite Runde als eigene Karten, gespeichert am Prüfer
        let ev = events.lock().clone();
        assert!(ev.iter().any(|e| e["type"] == "sub-start" && e["id"] == "s~k1" && e["von"] == "Login prüfen" && e["titel"] == "Login"), "{ev:?}");
        assert!(ev.iter().any(|e| e["type"] == "sub-start" && e["id"] == "s~r2" && e["prueft"] == "Login"));
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "s" && e["ergebnis"] == "befunde"));
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "s~r2" && e["ergebnis"] == "ok"));
        let msgs = agent.inner.lock().chat["messages"].clone();
        let saved = msgs.as_array().unwrap().iter().find(|m| m["tool_call_id"] == "s").unwrap()["sub"].clone();
        let ids: Vec<String> = saved["weitere"].as_array().unwrap().iter().map(|x| js_string(&x["id"])).collect();
        assert_eq!(ids, vec!["s~k1", "s~r2"]);
        assert!(js_string(&saved["weitere"][0]["bericht"]).contains("login.js"));
    }

    #[tokio::test]
    async fn abgebrochener_subagent_bekommt_einen_zweiten_versuch_und_tester_gibt_zurueck() {
        let dir = tempfile::tempdir().unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let main = vec![completion("", vec![
            call("x", "teilaufgabe", json!({ "titel": "Wackel", "auftrag": "wackel", "typ": "erkunden" })),
            sub_call("w", "Login", "login", &["login.js"]),
            call("t", "teilaufgabe", json!({ "titel": "Login testen", "auftrag": "testen", "typ": "tester", "prueft": "Login", "dateien": ["tests/*"] })),
        ]), completion("Fertig.", vec![])];
        let (agent, crew, events) = crew_agent(main, &dir, term, |_| {});
        agent.run_turn("Bau und teste", vec![], json!({})).await;
        let last = crew.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let content = |id: &str| js_string(&last.messages.iter().find(|m| m["tool_call_id"] == id).unwrap()["content"]);
        assert!(content("x").starts_with("[Im 2. Versuch fertig]"), "{}", content("x"));
        let ev = events.lock().clone();
        assert!(ev.iter().any(|e| e["type"] == "sub-start" && e["id"] == "x~w1" && e["titel"] == "Wackel (2. Versuch)"), "{ev:?}");
        // Tester (schreibt eigene Dateien) ist gekoppelt: roter Test → Korrektur → grün
        assert_eq!(std::fs::read_to_string(dir.path().join("login.js")).unwrap(), "sicher");
        assert!(dir.path().join("tests/login.test.js").exists());
        assert!(content("t").starts_with("[Absprache mit «Login»: ok nach 1 Korrektur]"), "{}", content("t"));
        assert!(ev.iter().any(|e| e["type"] == "sub-start" && e["id"] == "t~k1" && e["von"] == "Login testen"));
    }

    #[tokio::test]
    async fn pruefer_ohne_worker_und_rollen_mit_dateien() {
        let dir = tempfile::tempdir().unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let main = vec![completion("", vec![
            call("s", "teilaufgabe", json!({ "titel": "Prüfen", "auftrag": "sicherheit", "typ": "reviewer", "prueft": "Gibt es nicht" })),
            call("d", "teilaufgabe", json!({ "titel": "Doku", "auftrag": "doku", "typ": "doku" })),
        ]), completion("Ok.", vec![])];
        let (agent, crew, _events) = crew_agent(main, &dir, term, |_| {});
        agent.run_turn("Prüf und dokumentier", vec![], json!({})).await;
        let last = crew.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let content = |id: &str| js_string(&last.messages.iter().find(|m| m["tool_call_id"] == id).unwrap()["content"]);
        assert!(content("s").contains("Eine fertige Teilaufgabe «gibt es nicht» gibt es in diesem Auftrag nicht"), "{}", content("s"));
        assert!(content("d").contains("braucht «dateien»"), "doku ändert Dateien und braucht darum eine Liste: {}", content("d"));
    }

    #[tokio::test]
    async fn umsetzen_nur_in_eigenen_dateien_sperre_befehle_nacheinander_bericht_mit_echten_dateien() {
        let dir = tempfile::tempdir().unwrap();
        let (running, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), running, most.clone()).await;
        let main = vec![completion("", vec![
            sub_call("s1", "Startseite", "start", &["start.html"]),
            sub_call("s2", "Galerie", "galerie", &["galerie/*"]),
            sub_call("s3", "Galerie Teil 2", "galerie2", &["galerie/b.html"]),
        ]), completion("Alles passt zusammen.", vec![])];
        let (agent, crew, events) = crew_agent(main, &dir, term, |_| {});
        agent.run_turn("Bau die Webseite", vec![], json!({})).await;
        assert_eq!(std::fs::read_to_string(dir.path().join("start.html")).unwrap(), "<h1>Start</h1>");
        assert!(!dir.path().join("index.html").exists(), "nicht in den Dateien von «Startseite»");
        assert!(dir.path().join("galerie/a.html").exists() && dir.path().join("galerie/b.html").exists());
        assert_eq!(most.load(Ordering::SeqCst), 1, "Befehle der Subagents nacheinander");
        let ev = events.lock().clone();
        // galerie/b.html überschneidet sich mit galerie/*: Teil 2 wartet auf die Galerie
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "s3" && e["wartetAuf"] == "Agent 2 · Galerie"), "{ev:?}");
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "s1" && e["status"] == "prüft"), "Befehl zum Testen: «prüft»");
        let last = crew.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let report = |id: &str| js_string(&last.messages.iter().find(|m| m["tool_call_id"] == id).unwrap()["content"]);
        assert!(report("s1").contains("## Geänderte Dateien\n- start.html\n") && !report("s1").contains("erfunden"), "{}", report("s1"));
        let rejected = crew.requests.lock().iter().filter(|r| is_helper(r)).flat_map(|r| r.messages.clone()).find(|m| m["tool_call_id"] == "w2").unwrap();
        assert!(js_string(&rejected["content"]).contains("Nicht in deinen Dateien: index.html"), "{rejected}");
        // Systemprompt des Subagents nennt seine Dateien; Werkzeuge zum Schreiben angeboten
        let helper = crew.requests.lock().iter().find(|r| is_helper(r)).cloned().unwrap();
        assert!(js_string(&helper.messages[0]["content"]).contains("# Umsetzen\nDu darfst Dateien ändern, aber nur diese: start.html."));
        assert!(tool_names(&helper).contains(&"edit_file".to_string()) && !tool_names(&helper).contains(&"teilaufgabe".to_string()));
        assert!(agent.inner.lock().made_this_turn.contains("start.html"), "zählt für die Rückfrage wie eigene Dateien");
    }

    #[tokio::test]
    async fn umsetzen_fragt_mit_dem_namen_des_agenten_und_rueckgaengig_nimmt_alles_zurueck() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("start.html"), "alt").unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let main = vec![completion("", vec![sub_call("s1", "Startseite", "start", &["start.html"])]), completion("Ok.", vec![])];
        let snaps = Arc::new(Snapshots::new(dir.path(), None));
        let (agent, _crew, events) = crew_agent(main, &dir, term, |o| {
            o.get_approval_mode = Arc::new(|| "alle".into());
            o.get_snapshots = Arc::new(move || Some(snaps.clone()));
            o.auto_approve = Some(Arc::new(|_risk| Box::pin(async { "yes".to_string() })));
            o.confirm = Some(fixed_confirm(Confirmed { ok: true, checked: false })); // «Rückgängig?» mit Ja
        });
        agent.run_turn("Ändere die Startseite", vec![], json!({})).await;
        let ev = events.lock().clone();
        let titles: Vec<String> = ev.iter().filter(|e| e["type"] == "approval").map(|e| js_string(&e["title"])).collect();
        assert!(titles.iter().any(|t| t.starts_with("Agent 1 · Startseite: ")), "{titles:?}");
        assert_eq!(std::fs::read_to_string(dir.path().join("start.html")).unwrap(), "<h1>Start</h1>");
        let snap = js_string(&agent.transcript()[0]["snapshot"]);
        assert!(!snap.is_empty(), "Sicherung vor dem Auftrag");
        let r = agent.undo(&snap).await;
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(std::fs::read_to_string(dir.path().join("start.html")).unwrap(), "alt", "Rückgängig setzt auch die Änderungen der Subagents zurück");
    }

    #[tokio::test]
    async fn korrektur_hoechstens_viermal_planmodus_und_ohne_dateien() {
        let dir = tempfile::tempdir().unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        // Jede Korrektur mit eigener Begründung, sonst hält die Schleifenerkennung an
        let again = |id: &str| call(id, "teilaufgabe", json!({ "titel": "Galerie", "auftrag": format!("galerie2 {id}"), "typ": "umsetzen", "dateien": ["galerie/*"], "korrektur_von": "Galerie" }));
        let main = vec![
            completion("", vec![sub_call("g", "Galerie", "galerie", &["galerie/*"]), call("x", "teilaufgabe", json!({ "titel": "Ohne", "auftrag": "a", "typ": "umsetzen" }))]),
            completion("", vec![again("k1")]), completion("", vec![again("k2")]), completion("", vec![again("k3")]), completion("", vec![again("k4")]), completion("", vec![again("k5")]), completion("Fertig.", vec![]),
        ];
        let (agent, crew, events) = crew_agent(main, &dir, term, |_| {});
        agent.run_turn("Bau die Galerie", vec![], json!({})).await;
        let ev = events.lock().clone();
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "g" && e["status"] == "zurückgewiesen"));
        assert!(ev.iter().any(|e| e["type"] == "sub-status" && e["id"] == "k2" && e["korrektur"] == 2));
        let last = crew.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let result = |id: &str| js_string(&last.messages.iter().find(|m| m["tool_call_id"] == id).unwrap()["content"]);
        assert!(result("k4").starts_with("Bericht"), "vier Korrekturen gehen (E107): {}", result("k4"));
        assert!(result("k5").contains("schon 4-mal korrigiert"), "{}", result("k5"));
        assert!(result("x").contains("«umsetzen» braucht «dateien»"), "{}", result("x"));
        assert_eq!(agent.transcript().as_array().unwrap().iter().find(|m| m["id"] == "k1").unwrap()["sub"]["korrektur"], 1);
        // Planmodus: nur erkunden
        let dir2 = tempfile::tempdir().unwrap();
        let (_srv2, term2) = writing_terminal(dir2.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let (agent2, crew2, _e) = crew_agent(vec![completion("", vec![sub_call("p", "Start", "start", &["start.html"])]), completion("Plan.", vec![])], &dir2, term2, |o| o.get_mode = Arc::new(|| "plan".into()));
        agent2.run_turn("Plane", vec![], json!({})).await;
        assert!(!dir2.path().join("start.html").exists());
        let last = crew2.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        assert!(js_string(&last.messages.iter().find(|m| m["tool_call_id"] == "p").unwrap()["content"]).contains("Im Planmodus gibt es nur «erkunden»"));
        // Abgabe-Check: ebenfalls nur lesend. Früher schrieb ein Subagent «umsetzen» dort Dateien.
        let dir3 = tempfile::tempdir().unwrap();
        let (_srv3, term3) = writing_terminal(dir3.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let (agent3, crew3, _e) = crew_agent(vec![completion("", vec![sub_call("a", "Start", "start", &["start.html"])]), completion("Bericht.", vec![])], &dir3, term3, |o| o.get_mode = Arc::new(|| "auto".into()));
        agent3.run_turn("Prüfe meine Arbeit vor der Abgabe.", vec![], json!({ "check": "abgabe" })).await;
        assert!(!dir3.path().join("start.html").exists(), "im Abgabe-Check ändert auch ein Subagent nichts");
        let last = crew3.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        assert!(js_string(&last.messages.iter().find(|m| m["tool_call_id"] == "a").unwrap()["content"]).contains("Im Abgabe-Check gibt es nur «erkunden»"));
    }

    #[tokio::test]
    async fn umsetzen_kommt_mit_punkt_punkt_nicht_aus_seinen_dateien() {
        let dir = tempfile::tempdir().unwrap();
        let (_srv, term) = writing_terminal(dir.path().to_path_buf(), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))).await;
        let (agent, crew, _e) = crew_agent(vec![completion("", vec![sub_call("s", "Galerie", "ausbruch", &["galerie/"])]), completion("Fertig.", vec![])], &dir, term, |o| o.get_mode = Arc::new(|| "auto".into()));
        agent.run_turn("Bau die Galerie", vec![], json!({})).await;
        assert!(!dir.path().join("geheim.txt").exists() && !dir.path().join("geheim2.txt").exists(), "«galerie/../x» liegt nicht in «galerie/»");
        let tools: Vec<Value> = crew.requests.lock().iter().filter(|r| is_helper(r)).flat_map(|r| r.messages.clone()).filter(|m| m["role"] == "tool").collect();
        for id in ["a1", "a2"] {
            let m = tools.iter().find(|m| m["tool_call_id"] == id).unwrap();
            assert!(js_string(&m["content"]).contains("Nicht in deinen Dateien"), "{m}");
        }
    }

    #[tokio::test]
    async fn stopp_haelt_die_subagents_an() {
        let two: Vec<ToolCall> = (1..=2).map(|n| call(&format!("s{n}"), "teilaufgabe", json!({ "titel": format!("Teil {n}"), "auftrag": "x" }))).collect();
        let fake = helper_fake(vec![completion("", two), completion("nie", vec![])]);
        let (agent, _folder, events) = helper_agent(fake.clone(), |_| {});
        let a2 = agent.clone();
        tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(5)).await; a2.stop(); });
        agent.run_turn("Los", vec![], json!({})).await;
        let ev = events.lock().clone();
        assert!(ev.iter().any(|e| e["type"] == "phase" && e["phase"] == "gestoppt"), "{ev:?}");
        assert!(!fake.requests.lock().iter().any(|r| !is_helper(r) && r.messages.iter().any(|m| js_string(&m["content"]) == "nie")));
        assert!(agent.pending_events().as_array().unwrap().iter().all(|e| e["type"] != "sub-sync"), "nach dem Auftrag steht der Stand im Verlauf");
    }

    #[tokio::test]
    async fn laufende_subagents_stehen_im_stand_fuer_einen_neu_geoeffneten_chat() {
        let two: Vec<ToolCall> = (1..=2).map(|n| call(&format!("s{n}"), "teilaufgabe", json!({ "titel": format!("Teil {n}"), "auftrag": "x" }))).collect();
        let fake = helper_fake(vec![completion("", two), completion("nie", vec![])]);
        let (agent, _folder, _events) = helper_agent(fake.clone(), |_| {});
        let (a2, seen) = (agent.clone(), Arc::new(Mutex::new(Vec::new())));
        let s2 = seen.clone();
        tokio::spawn(async move {
            // Mitten im Auftrag: wie die Oberfläche beim Öffnen des Chats
            for _ in 0..200 {
                let now = a2.pending_events().as_array().cloned().unwrap_or_default();
                if now.iter().filter(|e| e["type"] == "sub-sync").count() == 2 { *s2.lock() = now; break; }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            a2.stop();
        });
        agent.run_turn("Los", vec![], json!({})).await;
        let sync = seen.lock().clone();
        assert_eq!(sync.len(), 2, "beide laufenden Subagents: {sync:?}");
        assert!(sync[0]["id"] == "s1" && sync[0]["nr"] == 1 && sync[0]["titel"] == "Teil 1" && sync[1]["id"] == "s2", "{sync:?}");
    }

    #[tokio::test]
    async fn abgelehnter_hilfsagent_startet_gar_nicht_die_anderen_laufen() {
        // Mod-Regel «web»: vor jedem Hilfsagenten eine Rückfrage; den zweiten lehnt die Person ab
        let three: Vec<ToolCall> = (1..=3).map(|n| call(&format!("h{n}"), "hilfsagent", json!({ "titel": format!("Teil {n}"), "auftrag": format!("Teil {n} klären") }))).collect();
        let fake = helper_fake(vec![completion("", three), completion("Fertig.", vec![])]);
        let (agent, _folder, events) = helper_agent(fake.clone(), |o| o.get_ask_before = Arc::new(|| vec!["web".to_string()]));
        let answers: Arc<Mutex<VecDeque<&str>>> = Arc::new(Mutex::new(VecDeque::from(["yes", "no", "yes"])));
        let a2 = agent.clone();
        agent.events.on("event", move |ev| {
            if ev["type"] == "approval" {
                let a = answers.lock().pop_front().unwrap_or("no");
                a2.answer_approval(&js_string(&ev["id"]), a);
            }
        });
        agent.run_turn("Finde alles heraus", vec![], json!({})).await;
        let helpers: Vec<String> = fake.requests.lock().iter().filter(|r| is_helper(r)).map(|r| js_string(&r.messages.last().unwrap()["content"])).collect();
        assert_eq!(helpers.len(), 2, "der abgelehnte lief nicht: {helpers:?}");
        assert!(helpers.iter().all(|h| !h.contains("Teil 2")), "{helpers:?}");
        let last = fake.requests.lock().iter().rfind(|r| !is_helper(r)).cloned().unwrap();
        let results: Vec<&Value> = last.messages.iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(results.iter().map(|m| js_string(&m["tool_call_id"])).collect::<Vec<_>>(), ["h1", "h2", "h3"]);
        assert!(js_string(&results[0]["content"]).contains("Antwort zu Teil 1 klären"));
        assert!(js_string(&results[1]["content"]).contains("abgelehnt"), "{}", results[1]["content"]);
        assert!(js_string(&results[2]["content"]).contains("Antwort zu Teil 3 klären"), "Ergebnis richtig zugeordnet");
        assert_eq!(events.lock().iter().filter(|e| e["type"] == "tool-start").count(), 3);
    }

    #[tokio::test]
    async fn agent_hilfsagenten_auch_im_planmodus_ohne_eigenes_modell_das_modell_des_chats() {
        let fake = helper_fake(vec![completion("", vec![call("h", "hilfsagent", json!({ "titel": "t", "auftrag": "a" }))]), completion("Ok.", vec![])]);
        let (agent, _folder, _events) = helper_agent(fake.clone(), |o| o.get_mode = Arc::new(|| "plan".into()));
        agent.run_turn("Plane das", vec![], json!({})).await;
        let requests = fake.requests.lock().clone();
        assert!(tool_names(&requests[0]).contains(&"teilaufgabe".to_string()));
        assert_eq!(requests.iter().find(|r| is_helper(r)).unwrap().model, "gross");
        let result = requests.last().unwrap().messages.iter().find(|m| m["role"] == "tool").unwrap();
        assert!(js_string(&result["content"]).contains("Antwort zu a"), "{result}");
    }

    // ---------- askapi.test.js: Verlauf an das Modell ----------

    #[test]
    fn verlauf_ohne_denktext_alte_ergebnisse_gekuerzt_textmodus_als_text() {
        let big = "x".repeat(5000);
        let mut messages = vec![json!({ "role": "user", "content": "los" })];
        for i in 0..10 {
            messages.push(json!({ "role": "assistant", "content": "", "reasoning": "geheim", "tool_calls": [{ "id": format!("c{i}"), "type": "function", "function": { "name": "read_file", "arguments": "{}" } }] }));
            messages.push(json!({ "role": "tool", "tool_call_id": format!("c{i}"), "content": big }));
        }
        messages.push(json!({ "role": "assistant", "content": "a", "textMode": true, "raw": "a<tool_call>{}</tool_call>" }));
        messages.push(json!({ "role": "tool", "tool_call_id": "t", "content": "ok", "textMode": true }));
        let out = api_messages("SYS", &messages, false, None, &NORMAL);
        assert_eq!(out[0]["content"], "SYS");
        assert!(out.iter().all(|m| m.get("reasoning").is_none()));
        let tools: Vec<&Value> = out.iter().filter(|m| m["role"] == "tool").collect();
        assert!(tools[0]["content"].as_str().unwrap().chars().count() < 2000, "älteste Ergebnisse gekürzt");
        assert_eq!(tools.last().unwrap()["content"].as_str().unwrap().len(), 5000, "neueste Ergebnisse ganz");
        assert_eq!(out[out.len() - 2..], [json!({ "role": "assistant", "content": "a<tool_call>{}</tool_call>" }), json!({ "role": "user", "content": "<tool_response>\nok\n</tool_response>" })]);
    }

    #[test]
    fn textmodus_wandelt_auch_fruehere_werkzeugaufrufe_in_text_um() {
        let out = api_messages("SYS", &[
            json!({ "role": "user", "content": "los" }),
            json!({ "role": "assistant", "content": "Ich schaue.", "tool_calls": [{ "id": "c1", "type": "function", "function": { "name": "list_files", "arguments": "{\"path\":\".\"}" } }] }),
            json!({ "role": "tool", "tool_call_id": "c1", "content": "a.txt" }),
        ], true, None, &NORMAL);
        assert_eq!(out.iter().map(|m| js_string(&m["role"])).collect::<Vec<_>>(), ["system", "user", "assistant", "user"]);
        assert_eq!(out[2]["content"], "Ich schaue.\n<tool_call>\n{\"name\": \"list_files\", \"arguments\": {\"path\":\".\"}}\n</tool_call>");
        assert!(out[2].get("tool_calls").is_none());
        assert_eq!(out[3]["content"], "<tool_response>\na.txt\n</tool_response>");
    }

    #[test]
    fn verlauf_lange_argumente_frueherer_aufrufe_werden_gekuerzt_hinweise_gehen_nicht_an_das_modell() {
        let big = "x".repeat(5000);
        let mut messages = vec![json!({ "role": "user", "content": "los" })];
        for n in 0..12 {
            messages.push(json!({ "role": "assistant", "content": "", "tool_calls": [{ "id": format!("c{n}"), "type": "function", "function": { "name": "write_file", "arguments": json!({ "path": format!("d{n}.txt"), "content": big }).to_string() } }] }));
            messages.push(json!({ "role": "note", "kind": "notice", "content": "Hinweis für die Person" }));
            messages.push(json!({ "role": "tool", "tool_call_id": format!("c{n}"), "content": format!("Geschrieben {big}") }));
        }
        let out = api_messages("SYS", &messages, false, None, &NORMAL);
        assert!(out.iter().all(|m| ["system", "user", "assistant", "tool"].contains(&m["role"].as_str().unwrap())));
        let args: Vec<String> = out.iter().filter(|m| m.get("tool_calls").is_some()).map(|m| js_string(&m["tool_calls"][0]["function"]["arguments"])).collect();
        assert_eq!(args.len(), 12);
        let first: Value = serde_json::from_str(&args[0]).unwrap();
        assert!(args[0].len() < 1500 && first["path"] == "d0.txt", "alter Aufruf gekürzt, bleibt gültiges JSON");
        assert!(first["content"].as_str().unwrap().contains("gekürzt"));
        assert_eq!(serde_json::from_str::<Value>(&args[11]).unwrap()["content"], big.as_str(), "neuer Aufruf unverändert");
        assert!(messages[1]["tool_calls"][0]["function"]["arguments"].as_str().unwrap().len() > 5000, "der gespeicherte Chat bleibt vollständig");
        let size = |l: &[Value]| serde_json::to_string(l).unwrap().len();
        assert!(size(&api_messages("SYS", &messages, false, None, &TIGHT)) < size(&out) / 2);
        // Textmodus: frühere Aufrufe ebenfalls gekürzt
        let text = api_messages("SYS", &messages, true, None, &NORMAL);
        assert!(text[1]["role"] == "user" && text[2]["content"].as_str().unwrap().contains("<tool_call>") && text[2]["content"].as_str().unwrap().len() < 1500);
        assert_eq!(short_args(&"kein json ".repeat(500), 100).len(), 5000);
        assert_eq!(short_args("{\"a\":\"kurz\"}", 100), "{\"a\":\"kurz\"}");
    }

    #[test]
    fn meldungen_verlauf_zu_lang_werden_erkannt_andere_nicht() {
        for m in ["This model's maximum context length is 32768 tokens. However, your request has 40211 input tokens.", "context_length_exceeded",
            "prompt is too long: 210000 tokens > 200000 maximum", "Please reduce the length of the messages."] {
            assert!(TOO_LONG.is_match(m), "{m}");
        }
        for m in ["tools is not supported", "model does not support image input", "Model not found"] {
            assert!(!TOO_LONG.is_match(m), "{m}");
        }
    }

    // ---------- attachments.test.js, cleanup.test.js, visual.test.js, memory.test.js ----------

    #[test]
    fn verlauf_pfade_im_text_bilder_nur_aus_den_letzten_zwei_eingaben() {
        let att = |n: &str, image: bool| json!({ "path": format!("eingang/{n}"), "name": n, "image": image });
        let messages = vec![
            json!({ "role": "user", "content": "alt", "attachments": [att("1.png", true)] }),
            json!({ "role": "assistant", "content": "ok" }),
            json!({ "role": "user", "content": "", "attachments": [att("2.png", true), att("liste.xlsx", false)] }),
            json!({ "role": "assistant", "content": "ok" }),
            json!({ "role": "user", "content": "neu", "attachments": [att("3.png", true)] }),
        ];
        let url = |a: &Value| Some(format!("data:image/png;base64,{}", js_string(&a["name"])));
        let out = api_messages("sys", &messages, false, Some(&url), &NORMAL);
        assert_eq!(out[1]["content"], "alt\n\n[Angehängt, liegt im Arbeitsordner: eingang/1.png]");
        assert_eq!(out[3]["content"], json!([
            { "type": "text", "text": "Siehe Anhang.\n\n[Angehängt, liegt im Arbeitsordner: eingang/2.png, eingang/liste.xlsx]" },
            { "type": "image_url", "image_url": { "url": "data:image/png;base64,2.png" } }]));
        assert_eq!(out[5]["content"][1]["image_url"]["url"], "data:image/png;base64,3.png");
        // ohne Bildfunktion (Modell versteht keine Bilder): nur Text
        assert!(api_messages("sys", &messages, false, None, &NORMAL).iter().all(|m| m["content"].is_string()));
        // Bild nicht mehr lesbar: nur Text
        let none = |_: &Value| None;
        assert!(api_messages("sys", &messages, false, Some(&none), &NORMAL)[5]["content"].is_string());
    }

    #[test]
    fn schleifenschutz_dreimal_derselbe_aufruf_oder_viele_fehler_hintereinander() {
        let c = |name: &str, args: Value| json!({ "role": "assistant", "content": "", "tool_calls": [{ "function": { "name": name, "arguments": args.to_string() } }] });
        let ok = json!({ "role": "tool", "ok": true, "content": "" });
        let bad = json!({ "role": "tool", "ok": false, "content": "Fehler" });
        let same = vec![json!({ "role": "user", "content": "los" }), c("run_command", json!({ "command": "ping" })), ok.clone(), c("run_command", json!({ "command": "ping" })), ok.clone()];
        assert_eq!(loop_reason(&same), "");
        let with = |extra: Vec<Value>| [same.clone(), extra].concat();
        assert!(loop_reason(&with(vec![c("run_command", json!({ "command": "ping" })), ok.clone()])).contains("3-mal hintereinander genau denselben Schritt"));
        assert_eq!(loop_reason(&with(vec![c("run_command", json!({ "command": "dir" })), ok.clone()])), "");
        let mut fails = vec![json!({ "role": "user", "content": "los" })];
        for i in 0..8 {
            fails.push(c("read_file", json!({ "path": format!("d{i}.txt") })));
            fails.push(bad.clone());
        }
        assert!(loop_reason(&fails).contains("8 Werkzeugaufrufe hintereinander"));
        fails.push(json!({ "role": "user", "content": "neu" }));
        assert_eq!(loop_reason(&fails), "", "zählt nur seit der letzten Eingabe");
    }

    #[test]
    fn ansichten_bilder_als_eigene_nachricht_nur_die_letzten_zwei_schleifenschutz_zaehlt_sie_nicht_als_eingabe() {
        let view = |n: &str| json!({ "role": "user", "auto": true, "note": "view", "content": format!("[Ansicht] Bilder zu view_file({n}.docx)"),
            "attachments": [{ "path": format!(".ask/arbeit/c/ansicht/{n}.png"), "name": format!("{n}.png"), "image": true }] });
        let c = |id: &str| json!({ "role": "assistant", "content": "", "tool_calls": [{ "id": id, "type": "function", "function": { "name": "view_file", "arguments": "{\"path\":\"a.docx\"}" } }] });
        let r = |id: &str| json!({ "role": "tool", "tool_call_id": id, "content": "Seiten 1 von 1" });
        let messages = vec![json!({ "role": "user", "content": "mach den Bericht", "attachments": [{ "path": ".ask/anhaenge/c/foto.png", "name": "foto.png", "image": true }] }),
            c("1"), r("1"), view("a"), c("2"), r("2"), view("b"), c("3"), r("3"), view("c")];
        let url = |a: &Value| Some(format!("data:image/png;base64,{}", js_string(&a["name"])));
        let out = api_messages("sys", &messages, false, Some(&url), &NORMAL);
        let views: Vec<&Value> = out.iter().filter(|m| m["role"] == "user").skip(1).collect();
        assert_eq!(views[0]["content"], "[Ansicht] Bilder zu view_file(a.docx): nicht mehr mitgeschickt.");
        assert_eq!(views[1]["content"][1]["image_url"]["url"], "data:image/png;base64,b.png");
        assert_eq!(views[2]["content"][0]["text"], "[Ansicht] Bilder zu view_file(c.docx)");
        assert!(out[1]["content"].is_array(), "Anhang der Person bleibt mit Bild");
        // drei gleiche Aufrufe seit der Eingabe der Person, obwohl Ansichten dazwischen liegen
        assert!(loop_reason(&messages).contains("3-mal"));
    }

    #[test]
    fn das_modell_erfaehrt_dass_die_app_einen_sichtbaren_browser_hat() {
        let spec = tool_specs("").into_iter().find(|s| s["function"]["name"] == "browser").unwrap()["function"]["description"].as_str().unwrap().to_string();
        assert!(spec.contains("sichtbar im Browser-Bereich"));
        assert!(!spec.contains("unsichtbar"), "{spec}");
        let prompt = std::fs::read_to_string(crate::paths::repo_root().join("resources").join("anweisungen").join("systemprompt.md")).unwrap();
        assert!(prompt.contains("Die App hat einen eingebauten Browser"));
    }

    #[test]
    fn skill_mit_name_anleitung_geht_an_das_modell_im_chat_steht_nur_die_eingabe() {
        let msgs = api_messages("System", &[json!({ "role": "user", "content": "/bericht Woche 47", "skill": { "name": "bericht", "text": "Schreib eine Seite." } })], false, None, &NORMAL);
        assert_eq!(msgs[1]["content"], "[Die Person ruft ihren Skill «bericht» auf. Anleitung des Skills:]\nSchreib eine Seite.\n[Ende der Anleitung]\n\n/bericht Woche 47");
    }

    #[tokio::test]
    async fn arbeitsschleife_merken_als_werkzeug_skill_nur_an_das_modell_done_meldet_stopp_und_fehler() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Memory::new(dir.path().join("gedaechtnis.json")));
        let on = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let on2 = on.clone();
        let ask = Fake::new(vec![
            calls(vec![call("c1", "merken", json!({ "text": "Mag Tabellen.", "bereich": "konto" }))]),
            text("Gemerkt."),
            fail(status("ASK: kaputt", 500)),
            text("Fertig."),
        ]);
        let m2 = memory.clone();
        let t = make(ask, |o| o.knowledge = Some(KnowledgeCtx { memory: Some(m2), memory_on: Some(Arc::new(move || on2.load(Ordering::SeqCst))), ..Default::default() }));
        t.send("Merk dir, dass ich Tabellen mag.").await;
        let items: Vec<(String, String)> = memory.list().iter().map(|i| (i.text.clone(), i.source.clone())).collect();
        assert_eq!(items, [("Mag Tabellen.".to_string(), "merken".to_string())]);
        assert!(tool_names(&t.ask.requests()[0]).contains(&"merken".to_string()));
        t.send("Noch etwas").await;
        let done: Vec<(Value, Value)> = t.events_of("done").iter().map(|d| (d["stopped"].clone(), d["failed"].clone())).collect();
        assert_eq!(done, [(json!(false), json!(false)), (json!(false), json!(true))]);
        on.store(false, Ordering::SeqCst);
        t.agent.run_turn("/bericht KW 47", vec![], json!({ "skill": { "name": "bericht", "text": "Eine Seite." } })).await;
        let requests = t.ask.requests();
        let last = requests.last().unwrap();
        let names = tool_names(last);
        assert!(!names.iter().any(|n| n == "merken" || n == "vergessen"), "ausgeschaltet: keine Werkzeuge fürs Gedächtnis");
        let content = js_string(&last.messages.last().unwrap()["content"]);
        assert!(Regex::new(r"Anleitung des Skills:\]\nEine Seite\.[\s\S]*/bericht KW 47$").unwrap().is_match(&content), "{content}");
        let items = t.agent.transcript();
        assert_eq!(items.as_array().unwrap().iter().rfind(|i| i["role"] == "user").unwrap()["content"], "/bericht KW 47");
    }

    // ---------- weitere Fälle der Arbeitsschleife ----------

    #[tokio::test]
    async fn ziel_modus_stoesst_an_und_goal_done_beendet() {
        let ask = Fake::new(vec![text("Ich überlege."), calls(vec![call("g", "goal_done", json!({ "zusammenfassung": "Alles fertig" }))]), text("Fertig.")]);
        let t = make(ask, |_| {});
        t.agent.set_goal("Bau etwas");
        t.send("Los").await;
        let goal = t.agent.state()["goal"].clone();
        assert_eq!(goal["done"], true);
        assert_eq!(goal["summary"], "Alles fertig");
        assert_eq!(t.ask.requests().len(), 3);
        assert!(t.agent.messages().iter().any(|m| m["role"] == "user" && m["auto"] == true && m["content"] == GOAL_NUDGE));
    }

    #[tokio::test]
    async fn automatisch_das_modell_waehlt_den_denkaufwand_selbst() {
        let ask = Fake::new(vec![
            calls(vec![call("e", "denkaufwand", json!({ "stufe": "maximal", "grund": "kniffliger Fehler" }))]),
            text("Gefunden."),
        ]);
        let t = make(ask, |o| o.get_thinking = Arc::new(|| "standard".to_string()));
        t.send("Such den Fehler").await;
        let reqs = t.ask.requests();
        let names = |r: &ChatRequest| r.tools.clone().unwrap_or_default().iter().map(|s| js_string(&s["function"]["name"])).collect::<Vec<_>>();
        assert!(names(&reqs[0]).contains(&"denkaufwand".to_string()), "bei «Automatisch» angeboten");
        assert_eq!(reqs.iter().map(|r| r.thinking.clone()).collect::<Vec<_>>(), vec!["mittel", "maximal"], "beginnt bei mittel, dann die Wahl");
        // nächster Auftrag beginnt wieder bei mittel
        t.send("Und jetzt?").await;
        assert_eq!(t.ask.requests().last().unwrap().thinking, "mittel");

        // fest eingestellt: kein Werkzeug, die Einstellung gilt
        let fixed = make(Fake::new(vec![text("Ok")]), |o| o.get_thinking = Arc::new(|| "tief".to_string()));
        fixed.send("Hallo").await;
        let r = fixed.ask.requests();
        assert!(!names(&r[0]).contains(&"denkaufwand".to_string()));
        assert_eq!(r[0].thinking, "tief");
    }

    #[tokio::test]
    async fn send_kehrt_sofort_zurueck_und_der_auftrag_laeuft_weiter() {
        let t = make(Fake::new(vec![text("Hallo")]), |_| {});
        t.agent.send("Los", vec![], json!({}));
        assert!(t.agent.running());
        for _ in 0..200 {
            if !t.agent.running() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!t.agent.running());
        assert_eq!(t.roles(), ["user", "assistant"]);
        assert_eq!(t.events_of("done").len(), 1);
    }

    #[tokio::test]
    async fn chat_wird_im_selben_format_gespeichert_und_wieder_geoeffnet() {
        let t = make(Fake::new(vec![text("Antwort")]), |_| {});
        t.send("Frage").await;
        let saved = t.saved();
        let keys: Vec<&String> = saved.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["id", "title", "created", "updated", "messages", "titleAuto"]);
        assert_eq!(saved["messages"][1]["stats"]["promptTokens"], 0);
        let id = t.agent.chat_id();
        t.agent.new_chat();
        assert!(t.agent.open(&id));
        assert_eq!(t.agent.messages().len(), 2);
        assert!(!t.agent.open("../x"));
        let folder = t.folder();
        assert!(t.agent.remove(&folder, &id));
        assert_eq!(t.agent.messages().len(), 0);
        t.agent.open_latest(Some(NEW));
    }

    // ---------- Lernmodus, Abgabe-Check, /review, Ziel-Prüfer (aus der Fork) ----------

    #[tokio::test]
    async fn lernmodus_nur_lesen_und_eigener_abschnitt_im_systemprompt() {
        let ask = Fake::new(vec![calls(vec![call("a", "write_file", json!({ "path": "x.py", "content": "print(1)" }))]), text("Tipp: Was gibt print aus?")]);
        let t = make(ask, |_| {});
        assert!(t.agent.set_learn(true));
        assert_eq!(t.agent.state()["learn"], true);
        t.send("Lös die Aufgabe für mich").await;
        let requests = t.ask.requests();
        let names = tool_names(&requests[0]);
        assert!(names.contains(&"read_file".to_string()) && !names.contains(&"write_file".to_string()) && !names.contains(&"run_command".to_string()));
        assert!(js_string(&requests[0].messages[0]["content"]).contains("# Lernmodus"));
        let ends = t.events_of("tool-end");
        assert_eq!(ends[0]["ok"], false, "Schreiben wird abgewiesen, auch wenn das Modell es trotzdem schickt");
        assert!(!t.folder.path().join("x.py").exists());
        assert!(t.agent.set_learn(false));
        assert_eq!(t.agent.state()["learn"], false);
    }

    #[tokio::test]
    async fn lernmodus_in_den_einstellungen_aus_laesst_sich_nicht_einschalten() {
        let t = make(Fake::new(vec![text("ok")]), |o| o.get_learn_allowed = Arc::new(|| false));
        assert!(!t.agent.set_learn(true));
        t.send("hallo").await;
        assert!(!js_string(&t.ask.requests()[0].messages[0]["content"]).contains("Lernmodus"));
    }

    #[tokio::test]
    async fn abgabe_check_gilt_nur_fuer_diese_eingabe() {
        let t = make(Fake::new(vec![text("1. Gesamteindruck …"), text("normal")]), |_| {});
        t.agent.run_turn("Prüfe meine Arbeit @a.docx vor der Abgabe.", vec![], json!({ "check": "abgabe" })).await;
        t.send("Danke, schreib jetzt die Einleitung").await;
        let requests = t.ask.requests();
        assert!(js_string(&requests[0].messages[0]["content"]).contains("# Abgabe-Check"));
        assert!(!tool_names(&requests[0]).contains(&"edit_file".to_string()));
        assert!(!js_string(&requests[1].messages[0]["content"]).contains("Abgabe-Check"), "nächste Eingabe wieder normal");
        assert!(tool_names(&requests[1]).contains(&"write_file".to_string()));
    }

    async fn wait_for(t: &T, kind: &str) -> Value {
        for _ in 0..200 {
            if let Some(e) = t.events_of(kind).pop() {
                return e;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("kein Ereignis {kind}");
    }

    #[tokio::test]
    async fn review_ohne_verlauf_mit_auftrag_antwort_und_dateien_als_karte() {
        let t = make(Fake::new(vec![text("Fertig: rechner.py geschrieben"), text("**Urteil:** in Ordnung\n**Probleme:** keine")]), |_| {});
        assert_eq!(t.agent.review("")["ok"], false, "ohne Auftrag nichts zu prüfen");
        t.send("Schreib einen Rechner").await;
        assert_eq!(t.agent.review("Randfälle")["ok"], true);
        let end = wait_for(&t, "btw-end").await;
        assert_eq!(end["kind"], "review");
        assert!(js_string(&end["text"]).starts_with("**Urteil:** in Ordnung"), "{end}");
        let req = t.ask.requests().pop().unwrap();
        let system = js_string(&req.messages[0]["content"]);
        assert!(system.contains("unabhängiger Prüfer") && !system.contains("sys"), "eigener Systemprompt, nicht der des Chats");
        let task = js_string(&req.messages[1]["content"]);
        assert!(task.contains("Schreib einen Rechner") && task.contains("rechner.py geschrieben") && task.contains("Randfälle"));
        assert!(!req.messages.iter().any(|m| m["role"] == "assistant"), "sieht den Chat nicht");
        assert!(t.agent.transcript().as_array().unwrap().iter().any(|i| i["role"] == "btw" && i["kind"] == "review"));
    }

    #[tokio::test]
    async fn ziel_pruefer_sagt_hoechstens_zweimal_noch_nicht() {
        let ask = Fake::new(vec![
            calls(vec![call("g1", "goal_done", json!({ "zusammenfassung": "fertig" }))]),
            text("NOCH NICHT\n- Tests fehlen"),
            calls(vec![call("g2", "goal_done", json!({ "zusammenfassung": "jetzt fertig" }))]),
            text("NOCH NICHT\n- immer noch"),
            calls(vec![call("g3", "goal_done", json!({ "zusammenfassung": "wirklich" }))]),
            text("Ziel erreicht."),
        ]);
        let t = make(ask, |o| o.goal_judge = true);
        t.agent.set_goal("Programm mit Tests");
        t.send("Programm mit Tests").await;
        let ends = t.events_of("tool-end");
        assert_eq!(ends[0]["ok"], false);
        assert!(js_string(&ends[0]["summary"]).contains("noch nicht"));
        assert_eq!(ends[1]["ok"], false);
        assert_eq!(ends[2]["ok"], true, "nach zwei Absagen gilt die Meldung ohne weitere Prüfung");
        assert_eq!(t.agent.state()["goal"]["done"], true);
        let tool_msgs: Vec<Value> = t.agent.messages().into_iter().filter(|m| m["role"] == "tool").collect();
        assert!(js_string(&tool_msgs[0]["content"]).contains("Tests fehlen"), "Gründe gehen an das Modell");
        assert_eq!(t.ask.requests().len(), 6);
    }

    #[tokio::test]
    async fn vor_jeder_dateiaenderung_fragen_mit_vorschau_alle_im_auftrag_und_ablehnen_mit_hinweis() {
        let ask = Fake::new(vec![
            calls(vec![call("a", "write_file", json!({ "path": "neu.txt", "content": "eins\nzwei" })), call("b", "write_file", json!({ "path": "zwei.txt", "content": "x" }))]),
            calls(vec![call("c", "edit_file", json!({ "path": "da.txt", "old_text": "alt", "new_text": "neu" }))]),
            text("fertig"),
        ]);
        let t = make(ask, |o| { o.get_approve_files = Arc::new(|| true); o.get_mode = Arc::new(|| "nachfragen".into()); });
        std::fs::write(t.folder.path().join("da.txt"), "alt\n").unwrap();
        answer_approvals(&t, &["task"]);
        t.send("Schreib Dateien").await;
        let approvals = t.events_of("approval");
        assert_eq!(approvals.len(), 1, "nach «alle in diesem Auftrag» keine weitere Rückfrage zu Dateien: {approvals:?}");
        assert_eq!(approvals[0]["kind"], "datei");
        assert_eq!(approvals[0]["diff"]["new"], true);
        assert_eq!(approvals[0]["diff"]["diff"], "+ eins\n+ zwei");
        // Neuer Auftrag: wieder fragen; ablehnen mit Hinweis geht an das Modell
        let t2 = make(Fake::new(vec![calls(vec![call("d", "edit_file", json!({ "path": "da.txt", "old_text": "alt", "new_text": "neu" }))]), text("ok")]),
            |o| { o.get_approve_files = Arc::new(|| true); o.get_mode = Arc::new(|| "nachfragen".into()); });
        std::fs::write(t2.folder.path().join("da.txt"), "alt\n").unwrap();
        answer_approvals(&t2, &["no:Bitte in Grossbuchstaben"]);
        t2.send("Ändere").await;
        assert_eq!(t2.events_of("approval")[0]["diff"]["diff"], "- alt\n+ neu");
        let end = &t2.events_of("tool-end")[0];
        assert_eq!(end["summary"], "abgelehnt mit Hinweis");
        let tool = t2.ask.requests()[1].messages.iter().find(|m| m["role"] == "tool").cloned().unwrap();
        assert!(js_string(&tool["content"]).contains("Bitte in Grossbuchstaben"));
    }

    #[tokio::test]
    async fn frage_stellen_mit_mehreren_fragen_in_einer_karte() {
        let ask = Fake::new(vec![
            calls(vec![call("q", "frage_stellen", json!({ "frage": "Website", "fragen": [{ "frage": "Farbe?", "optionen": ["Blau", "Grün"] }, { "frage": "Titel?" }, { "frage": "" }] }))]),
            text("danke"),
        ]);
        let t = make(ask, |_| {});
        answer_questions(&t, "1. Farbe?\n→ Blau\n2. Titel?\n→ (übersprungen)");
        t.send("Mach eine Website").await;
        let q = &t.events_of("question")[0];
        assert_eq!(q["fragen"].as_array().unwrap().len(), 2, "leere Fragen fallen weg");
        assert_eq!(q["fragen"][0]["optionen"], json!(["Blau", "Grün"]));
        let tool = t.ask.requests()[1].messages.iter().find(|m| m["role"] == "tool").cloned().unwrap();
        assert!(js_string(&tool["content"]).contains("→ Blau"));
    }

    #[tokio::test]
    async fn steuern_waehrend_der_arbeit_geht_beim_naechsten_schritt_an_das_modell() {
        let ask = Fake::new(vec![calls(vec![call("a", "list_files", json!({}))]), text("fertig mit Blau"), text("auch rot erledigt")]);
        let t = make(ask, |_| {});
        let agent = t.agent.clone();
        let once = Arc::new(AtomicBool::new(false));
        let o2 = once.clone();
        let a2 = agent.clone();
        // während des ersten Werkzeugs: Kurs ändern; nach der Schlussantwort nochmals
        agent.events.on("event", move |ev| {
            if ev["type"] == "tool-start" { assert!(a2.steer("Nimm Blau statt Grün")); }
            if ev["type"] == "assistant-end" && ev["content"] == "fertig mit Blau" && !o2.swap(true, Ordering::SeqCst) { a2.steer("und auch rot"); }
        });
        t.send("Mach es grün").await;
        let requests = t.ask.requests();
        assert_eq!(requests.len(), 3, "eine Nachricht nach der Schlussantwort startet einen weiteren Schritt");
        let second = serde_json::to_string(&requests[1].messages).unwrap();
        assert!(second.contains("Nimm Blau statt Grün"), "{second}");
        assert!(serde_json::to_string(&requests[2].messages).unwrap().contains("und auch rot"));
        assert!(!agent.steer("zu spät"), "ohne laufenden Auftrag kein Steuern");
        let items = agent.transcript();
        let steer: Vec<&Value> = items.as_array().unwrap().iter().filter(|i| i["steer"].is_string()).collect();
        assert_eq!(steer.len(), 2);
        assert_eq!(t.events_of("done")[0]["steerLeft"], json!([]));
        // Steuern gehört zum Auftrag: nur eine Eingabe der Person
        assert_eq!(agent.messages().iter().filter(|m| turn_start(m)).count(), 1);
    }

    #[tokio::test]
    async fn fruehere_nachricht_bearbeiten_spaetere_auftraege_fallen_nach_rueckfrage_weg() {
        let t = make(Fake::new(vec![text("eins"), text("zwei"), text("drei")]), |o| o.confirm = Some(fixed_confirm(Confirmed { ok: true, checked: false })));
        t.send("erste").await;
        tokio::time::sleep(Duration::from_millis(5)).await;
        t.send("zweite").await;
        let first = t.agent.messages().iter().find(|m| m["content"] == "erste").unwrap()["time"].as_i64().unwrap();
        let r = t.agent.rewind_at(Some(first)).await;
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["text"], "erste");
        assert!(t.agent.messages().is_empty());
        let t2 = make(Fake::new(vec![text("eins"), text("zwei")]), |_| {});
        t2.send("erste").await;
        t2.send("zweite").await;
        let first = t2.agent.messages()[0]["time"].as_i64().unwrap();
        assert_eq!(t2.agent.rewind_at(Some(first)).await["cancelled"], true, "ohne Ja bleibt alles");
        assert_eq!(t2.agent.messages().len(), 4);
        assert_eq!(t2.agent.rewind_at(Some(1)).await["ok"], false);
    }

    #[tokio::test(start_paused = true)]
    async fn loop_wiederholt_im_takt_bis_stopp() {
        let t = make(Fake::new(vec![text("eins"), text("zwei"), text("drei"), text("vier")]), |_| {});
        assert_eq!(t.agent.start_loop("", 60_000)["ok"], false);
        assert_eq!(t.agent.start_loop("Wie spät?", 60_000)["ok"], true);
        // erster Lauf sofort
        for _ in 0..50 { tokio::task::yield_now().await; if !t.agent.running() && t.ask.requests().len() == 1 { break; } tokio::time::sleep(Duration::from_millis(1)).await; }
        assert_eq!(t.ask.requests().len(), 1);
        assert_eq!(t.agent.state()["loop"]["runs"], 1);
        tokio::time::sleep(Duration::from_secs(61)).await;
        for _ in 0..50 { tokio::task::yield_now().await; if !t.agent.running() && t.ask.requests().len() == 2 { break; } tokio::time::sleep(Duration::from_millis(1)).await; }
        assert_eq!(t.ask.requests().len(), 2, "nach einer Minute wieder");
        t.agent.stop_loop();
        assert!(t.agent.state()["loop"].is_null());
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(t.ask.requests().len(), 2, "nach /loop aus nicht mehr");
    }

    #[tokio::test(start_paused = true)]
    async fn loop_endet_mit_dem_wechsel_in_einen_anderen_chat() {
        let t = make(Fake::new(vec![text("eins"), text("zwei")]), |_| {});
        assert_eq!(t.agent.start_loop("Wie spät?", 60_000)["ok"], true);
        for _ in 0..50 { tokio::task::yield_now().await; if !t.agent.running() && t.ask.requests().len() == 1 { break; } tokio::time::sleep(Duration::from_millis(1)).await; }
        let first = t.agent.chat_id();
        // Anderer Chat und zurück: Früher stand die Wiederholung danach als aktiv da, lief aber nie mehr
        assert!(t.agent.new_chat());
        assert!(t.agent.open(&first));
        assert!(t.agent.state()["loop"].is_null(), "Wechsel beendet die Wiederholung");
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(t.ask.requests().len(), 1, "kein weiterer Lauf");
    }

    #[test]
    fn zusammenfassung_behaelt_was_die_person_waehrend_der_arbeit_schrieb() {
        let msgs = vec![
            json!({ "role": "user", "content": "Bau die Auswertung mit Node" }),
            json!({ "role": "user", "auto": true, "note": "steer", "steer": "Nimm Python statt Node", "content": "[Nachricht der Person, während du arbeitest] Nimm Python statt Node" }),
            json!({ "role": "user", "auto": true, "content": "Arbeite am Ziel weiter." }),
        ];
        let text = compact_text(&msgs, 10_000);
        assert!(text.contains("Person (während der Arbeit): Nimm Python statt Node"), "{text}");
        assert!(!text.contains("Arbeite am Ziel weiter"), "andere automatische Nachrichten bleiben draussen");
    }
}
