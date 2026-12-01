//! Zeilenvergleich für die Vorschau vor einer Dateiänderung (Rückfrage mit +/−, aus der Fork) und für
//! «Änderung ansehen» einer einzelnen Datei nach einem Auftrag.
//!
//! Einfacher Vergleich über die längste gemeinsame Teilfolge, mit gemeinsamem Anfang und Ende vorweg abgeschnitten.
//! Für sehr grosse Dateien (mehr als `MAX_CELLS` Vergleiche) gibt es nur «alles alt weg, alles neu dazu».

use serde_json::{json, Value};
use std::path::Path;

/// Höchstzahl Zellen der Tabelle (Zeilen alt × Zeilen neu), danach grob
const MAX_CELLS: usize = 4_000_000;
/// So viele unveränderte Zeilen um eine Änderung herum
const CONTEXT: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Same,
    Del,
    Add,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub op: Op,
    pub text: String,
}

fn split(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let t = text.strip_suffix('\n').unwrap_or(text);
    t.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

/// Alle Zeilen beider Fassungen mit ihrer Art
pub fn lines(old: &str, new: &str) -> Vec<Line> {
    let (a, b) = (split(old), split(new));
    let mut start = 0;
    while start < a.len() && start < b.len() && a[start] == b[start] {
        start += 1;
    }
    let mut end = 0;
    while end < a.len() - start && end < b.len() - start && a[a.len() - 1 - end] == b[b.len() - 1 - end] {
        end += 1;
    }
    let (ma, mb) = (&a[start..a.len() - end], &b[start..b.len() - end]);
    let mut out: Vec<Line> = a[..start].iter().map(|t| Line { op: Op::Same, text: t.to_string() }).collect();
    if ma.len().saturating_mul(mb.len()) > MAX_CELLS {
        out.extend(ma.iter().map(|t| Line { op: Op::Del, text: t.to_string() }));
        out.extend(mb.iter().map(|t| Line { op: Op::Add, text: t.to_string() }));
    } else {
        // Tabelle der längsten gemeinsamen Teilfolge von hinten
        let (n, m) = (ma.len(), mb.len());
        let mut t = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                t[i * (m + 1) + j] = if ma[i] == mb[j] { t[(i + 1) * (m + 1) + j + 1] + 1 } else { t[(i + 1) * (m + 1) + j].max(t[i * (m + 1) + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && ma[i] == mb[j] {
                out.push(Line { op: Op::Same, text: ma[i].to_string() });
                i += 1;
                j += 1;
            } else if i < n && (j == m || t[(i + 1) * (m + 1) + j] >= t[i * (m + 1) + j + 1]) {
                out.push(Line { op: Op::Del, text: ma[i].to_string() }); // Weggefallenes zuerst, wie in git diff
                i += 1;
            } else {
                out.push(Line { op: Op::Add, text: mb[j].to_string() });
                j += 1;
            }
        }
    }
    out.extend(a[a.len() - end..].iter().map(|t| Line { op: Op::Same, text: t.to_string() }));
    out
}

/// Vorschau als Text: `+ `, `- `, `  ` vor jeder Zeile, unveränderte Stellen bis auf `CONTEXT` Zeilen als `…`,
/// höchstens `max` Zeilen. Dazu die Zahl der neuen und der weggefallenen Zeilen.
pub fn preview(old: &str, new: &str, max: usize) -> (String, usize, usize) {
    let all = lines(old, new);
    let added = all.iter().filter(|l| l.op == Op::Add).count();
    let removed = all.iter().filter(|l| l.op == Op::Del).count();
    let near = |i: usize| {
        let lo = i.saturating_sub(CONTEXT);
        let hi = (i + CONTEXT + 1).min(all.len());
        all[lo..hi].iter().any(|l| l.op != Op::Same)
    };
    let mut out: Vec<String> = Vec::new();
    let mut skipped = false;
    for (i, l) in all.iter().enumerate() {
        if l.op == Op::Same && !near(i) {
            if !skipped {
                out.push("…".into());
                skipped = true;
            }
            continue;
        }
        skipped = false;
        out.push(format!("{}{}", match l.op { Op::Add => "+ ", Op::Del => "- ", Op::Same => "  " }, l.text));
    }
    if out.len() > max {
        let rest = out.len() - max;
        out.truncate(max);
        out.push(format!("… und {rest} weitere Zeilen"));
    }
    (out.join("\n"), added, removed)
}

fn read(folder: &str, rel: &str) -> Option<String> {
    if folder.is_empty() || rel.is_empty() {
        return None;
    }
    let p = Path::new(rel);
    let full = if p.is_absolute() { p.to_path_buf() } else { Path::new(folder).join(rel) };
    let bytes = std::fs::read(full).ok()?;
    if bytes.len() > 2_000_000 || bytes.contains(&0) {
        return None; // zu gross oder keine Textdatei
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Vorschau für write_file und edit_file vor der Änderung: `{ path, diff, added, removed, new }` oder None
pub fn for_call(name: &str, args: &Value, folder: &str) -> Option<Value> {
    let path = args["path"].as_str().unwrap_or("").to_string();
    let old = read(folder, &path);
    let new = match name {
        "write_file" => args["content"].as_str()?.to_string(),
        "edit_file" => {
            let (o, n) = (args["old_text"].as_str()?, args["new_text"].as_str()?);
            let before = old.clone()?;
            if o.is_empty() || !before.contains(o) {
                return None;
            }
            // Wie das Werkzeug selbst: «replace_all» auch als Text "true"; ohne es muss die Stelle eindeutig sein, sonst
            // scheitert der Schritt, und eine Vorschau zeigte etwas, das nie geschieht
            let all = args.get("replace_all").is_some_and(crate::util::truthy);
            if !all && before.matches(o).count() > 1 {
                return None;
            }
            if all { before.replace(o, n) } else { before.replacen(o, n, 1) }
        }
        _ => return None,
    };
    let (diff, added, removed) = preview(old.as_deref().unwrap_or(""), &new, 200);
    Some(json!({ "path": path, "diff": diff, "added": added, "removed": removed, "new": old.is_none() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeilen_dazu_weg_und_gleich() {
        let l = lines("a\nb\nc\n", "a\nx\nc\nd\n");
        let ops: Vec<String> = l.iter().map(|l| format!("{:?}{}", l.op, l.text)).collect();
        assert_eq!(ops, ["Samea", "Delb", "Addx", "Samec", "Addd"]);
    }

    #[test]
    fn vorschau_kuerzt_unveraenderte_stellen() {
        let old: String = (0..50).map(|i| format!("z{i}\n")).collect();
        let new = old.replace("z25\n", "neu\n");
        let (d, added, removed) = preview(&old, &new, 100);
        assert_eq!((added, removed), (1, 1));
        assert!(d.starts_with('…') && d.contains("- z25") && d.contains("+ neu") && d.contains("  z22") && !d.contains("z10"));
    }

    #[test]
    fn neue_datei_und_edit_file() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().to_string_lossy().to_string();
        let v = for_call("write_file", &json!({ "path": "a.txt", "content": "eins\nzwei" }), &f).unwrap();
        assert_eq!(v["new"], true);
        assert_eq!(v["added"], 2);
        std::fs::write(dir.path().join("a.txt"), "eins\nzwei\n").unwrap();
        let v = for_call("edit_file", &json!({ "path": "a.txt", "old_text": "zwei", "new_text": "drei" }), &f).unwrap();
        assert_eq!(v["diff"], "  eins\n- zwei\n+ drei");
        assert!(for_call("edit_file", &json!({ "path": "a.txt", "old_text": "fehlt", "new_text": "x" }), &f).is_none());
        assert!(for_call("run_command", &json!({}), &f).is_none());
    }
}
