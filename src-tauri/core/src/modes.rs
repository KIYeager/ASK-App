//! Lese-Modi eines Chats und unabhängige Prüfer (aus der Fork «ASK 2» übernommen, neu geschrieben):
//! - Lernmodus (/lernen): Das Modell gibt Hinweise und Leitfragen statt fertiger Lösungen und ändert nichts.
//! - Abgabe-Check (/abgabe <Datei>): eine Arbeit vor der Abgabe prüfen und die Mängel auflisten, nur lesend.
//! - /review [Fokus]: ein Prüfer ohne den Verlauf des Chats bekommt Auftrag, Antwort und geänderte Dateien.
//! - Ziel-Prüfer (/goal): meldet das Modell das Ziel als erreicht, prüft ein eigener Aufruf, ob das stimmt.
//!
//! Prüfer laufen als Hilfsagent (helpers.rs) mit eigenem Systemprompt: nur lesende Werkzeuge, ohne den Chat.

use crate::helpers::HELPER;
use crate::util::{js_string, take_chars};
use serde_json::Value;

/// Werkzeuge im Lernmodus und beim Abgabe-Check: nichts, was den Ordner oder etwas ausserhalb verändert
pub const READ_ONLY: &[&str] = &[crate::agent::WAIT_TOOL, 
    "read_file", "list_files", "find_files", "search_text", "quellen_suchen", "quelle_lesen", "view_file", "web_search", "web_fetch", HELPER, crate::helpers::SUBTASK,
    "chat_search", "chat_read", "skill_lesen", "update_tasks", "frage_stellen", "denkaufwand", "doc_liste", "doc_lesen", "goal_done",
];

pub const LEARN_PROMPT: &str = "\n\n# Lernmodus\nDie Person lernt gerade und hat den Lernmodus eingeschaltet. Gib keine fertigen Lösungen, keinen fertigen Code und keine fertigen Texte ab. Hilf ihr, selbst auf die Lösung zu kommen: Erkläre die Idee dahinter, stell Leitfragen, gib einen Hinweis nach dem anderen (zuerst einen kleinen, erst auf Nachfrage einen grösseren), zeig an einem anderen, kleinen Beispiel, wie es geht, und prüfe ihre Versuche mit konkreten Rückmeldungen. Du änderst keine Dateien und führst keine Befehle aus; lesen darfst du, um ihre Arbeit zu sehen. Verlangt sie trotzdem die ganze Lösung, sag freundlich, dass der Lernmodus an ist und sie ihn mit /lernen ausschalten kann.";

pub const ABGABE_PROMPT: &str = "\n\n# Abgabe-Check\nDie Person will eine Arbeit abgeben und bittet dich, sie vorher zu prüfen. Lies die genannte Datei vollständig (view_file oder read_file). Ändere nichts. Prüfe: Rechtschreibung und Grammatik (Schweizer Rechtschreibung, ss statt ß), Aufbau und roter Faden, Quellenangaben und Zitate (vollständig, einheitlich, im Text belegt), Formalien (Titelblatt, Inhaltsverzeichnis, Seitenzahlen, Abbildungs- und Tabellenbeschriftungen, Umfang) und ob der Auftrag erfüllt ist, falls er bekannt ist. Antworte mit:\n1. Gesamteindruck in zwei Sätzen.\n2. Muss vor der Abgabe behoben werden (mit Stelle: Seite, Abschnitt oder Zitat).\n3. Sollte verbessert werden.\n4. Was gut ist.\nSei konkret und ehrlich, erfinde keine Mängel.";

/// Hinweis an das Modell, wenn es im Lesemodus trotzdem etwas ändern will
pub fn refused(mode: &str) -> &'static str {
    match mode {
        "abgabe" => "Beim Abgabe-Check änderst du nichts. Lies die Arbeit und liste die Mängel auf.",
        _ => "Im Lernmodus änderst du nichts und gibst keine fertigen Lösungen. Hilf mit Hinweisen und Leitfragen.",
    }
}

pub fn prompt(mode: &str) -> &'static str {
    match mode {
        "abgabe" => ABGABE_PROMPT,
        "lernen" => LEARN_PROMPT,
        _ => "",
    }
}

/// Eingabe für den Abgabe-Check: `/abgabe <Datei> [Hinweis]`
pub fn abgabe_text(file: &str, hint: &str) -> String {
    let file = file.trim();
    let hint = hint.trim();
    let mut t = format!("Prüfe meine Arbeit @{} vor der Abgabe.", if file.contains(' ') { format!("\"{file}\"") } else { file.to_string() });
    if !hint.is_empty() {
        t.push_str(&format!(" Achte besonders auf: {hint}"));
    }
    t
}

pub const REVIEW_SYSTEM: &str = "Du bist ein unabhängiger Prüfer von ASK Desktop. Ein anderer Agent hat einen Auftrag erledigt; du siehst seinen Chat nicht, nur den Auftrag, seine Schlussantwort und die Liste der geänderten Dateien. Öffne die geänderten Dateien selbst und prüfe, ob der Auftrag wirklich und richtig erfüllt ist. Du änderst nichts.\nArbeitsordner: {folder}. Pfade sind relativ dazu.\nAntworte am Schluss (ohne Werkzeugaufruf) auf Deutsch (Schweizer Rechtschreibung) mit:\n**Urteil:** in Ordnung / mit Mängeln / nicht erfüllt, und ein Satz warum.\n**Probleme:** nummeriert, je mit Datei und Zeile, das Wichtigste zuerst (oder «keine»).\n**Vorschläge:** kurz, was besser wäre.\nSei konkret und ehrlich; erfinde keine Probleme und lobe nicht ohne Grund.";

pub const JUDGE_SYSTEM: &str = "Du bist ein unabhängiger Prüfer von ASK Desktop. Ein anderer Agent meldet, er habe ein Ziel erreicht. Du siehst seinen Chat nicht. Prüfe mit den lesenden Werkzeugen selbst (Dateien öffnen, suchen), ob das Ziel wirklich vollständig erreicht ist. Du änderst nichts.\nArbeitsordner: {folder}. Pfade sind relativ dazu.\nDeine letzte Antwort beginnt mit genau einer Zeile «ERREICHT» oder «NOCH NICHT». Bei «NOCH NICHT» folgen die konkreten Gründe als Liste (was fehlt oder falsch ist, mit Datei). Sei streng, aber fair: Kleinigkeiten, die das Ziel nicht betreffen, sind kein Grund.";

/// Systemprompt eines Prüfers mit dem Arbeitsordner
pub fn with_folder(system: &str, folder: &str) -> String {
    system.replace("{folder}", if folder.is_empty() { "(keiner)" } else { folder })
}

/// Auftrag für /review: Auftrag der Person, Schlussantwort, geänderte Dateien, Fokus
pub fn review_task(request: &str, answer: &str, changes: &Value, focus: &str) -> String {
    let list = |k: &str| changes[k].as_array().map(|a| a.iter().map(js_string).collect::<Vec<_>>()).unwrap_or_default();
    let (changed, added, removed) = (list("changed"), list("added"), list("removed"));
    let mut files = String::new();
    for (label, l) in [("Geändert", &changed), ("Neu", &added), ("Gelöscht", &removed)] {
        if !l.is_empty() {
            files.push_str(&format!("{label}: {}\n", l.join(", ")));
        }
    }
    if files.is_empty() {
        files = "(keine Dateien geändert)\n".into();
    }
    let focus = focus.trim();
    format!(
        "Auftrag der Person:\n{}\n\nSchlussantwort des Agenten:\n{}\n\nDateien:\n{}{}",
        take_chars(request.trim(), 4000),
        take_chars(answer.trim(), 4000),
        files,
        if focus.is_empty() { String::new() } else { format!("\nAchte besonders auf: {focus}\n") }
    )
}

/// Auftrag für den Ziel-Prüfer
pub fn judge_task(goal: &str, summary: &str, answer: &str) -> String {
    format!(
        "Ziel:\n{}\n\nMeldung des Agenten (Zusammenfassung):\n{}\n\nLetzte Antwort des Agenten:\n{}\n\nIst das Ziel vollständig erreicht?",
        take_chars(goal.trim(), 3000),
        take_chars(summary.trim(), 2000),
        take_chars(answer.trim(), 3000)
    )
}

/// Urteil des Ziel-Prüfers: (erreicht, Gründe). Unklare Antworten gelten als erreicht, damit ein kaputter Prüfer
/// das Ziel nicht endlos blockiert.
pub fn judge_verdict(text: &str) -> (bool, String) {
    let t = text.trim();
    let line = t.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    // Auch «NICHT ERREICHT», «**Urteil: NOCH NICHT**» oder ein Satz davor: Ein klares Nein darf nie als Ja gelten
    let no = regex::Regex::new(r"(?i)noch\s+nicht|nicht\s+erreicht").ok().and_then(|r| r.find(line).map(|m| m.end()));
    if let Some(end) = no {
        // Gründe: der Rest der ersten Zeile und alles danach
        let same_line = line[end..].trim_start_matches(|c: char| c.is_whitespace() || "*:.,-–—#".contains(c)).trim_end_matches(['*', ' ']);
        let rest = t.lines().skip_while(|l| l.trim().is_empty()).skip(1).collect::<Vec<_>>().join("\n");
        let reasons = format!("{same_line}\n{rest}").trim().to_string();
        return (false, if reasons.is_empty() { "Der Prüfer hat keine Gründe genannt.".into() } else { reasons });
    }
    (true, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn urteil_des_zielpruefers() {
        assert!(judge_verdict("ERREICHT\nalles da").0);
        let (ok, why) = judge_verdict("**NOCH NICHT**\n- Test fehlt in `a.py`");
        assert!(!ok);
        assert!(why.contains("Test fehlt"));
        assert!(judge_verdict("weiss nicht").0, "Unklares gilt als erreicht");
        assert!(!judge_verdict("\n\nNoch nicht:\n- x").0);
        // Andere Wortwahl kleiner Modelle: ein klares Nein bleibt ein Nein, die Gründe der ersten Zeile bleiben
        for no in ["NICHT ERREICHT\n- x", "**Urteil: NOCH NICHT**\n- x", "Ich habe geprüft: noch nicht.\n- x", "Größe geprüft, Urteil: Nicht erreicht\n- x"] {
            assert!(!judge_verdict(no).0, "{no}");
        }
        assert_eq!(judge_verdict("NOCH NICHT: Test fehlt in a.py").1, "Test fehlt in a.py");
        assert_eq!(judge_verdict("NOCH NICHT").1, "Der Prüfer hat keine Gründe genannt.");
        assert!(judge_verdict("ERREICHT. Nichts fehlt.").0);
    }

    #[test]
    fn auftrag_fuer_review_mit_dateien_und_fokus() {
        let t = review_task("Mach X", "Gemacht", &json!({ "changed": ["a.py"], "added": ["b.py"], "removed": [] }), "Sicherheit");
        assert!(t.contains("Geändert: a.py") && t.contains("Neu: b.py") && !t.contains("Gelöscht"));
        assert!(t.contains("Achte besonders auf: Sicherheit"));
        assert!(review_task("x", "y", &json!(null), "").contains("keine Dateien geändert"));
    }

    #[test]
    fn abgabe_text_mit_leerzeichen_in_anfuehrungszeichen() {
        assert_eq!(abgabe_text("arbeit.docx", ""), "Prüfe meine Arbeit @arbeit.docx vor der Abgabe.");
        assert!(abgabe_text("Meine Arbeit.docx", "Zitate").contains("@\"Meine Arbeit.docx\"") );
    }

    #[test]
    fn lesemodi_ohne_schreibende_werkzeuge() {
        for w in ["write_file", "edit_file", "run_command", "delete_file", "plan_vorlegen", "bild_erstellen"] {
            assert!(!READ_ONLY.contains(&w), "{w}");
        }
        assert_eq!(crate::agent::EFFORT_TOOL, "denkaufwand");
    }
}
