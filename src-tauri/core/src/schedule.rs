//! Geplante Aufgaben (/geplant) und Intervalle für /loop (aus der Fork «ASK 2», neu geschrieben).
//!
//! Eine Aufgabe hat einen Auftrag, einen Ordner (Projekt oder Chats ohne Projekt) und einen Zeitplan:
//! - `woechentlich`: Uhrzeit und Wochentage (1 = Montag … 7 = Sonntag)
//! - `einmal`: Datum und Uhrzeit; danach ist sie aus
//! - `intervall`: alle N Minuten (5 Minuten bis 7 Tage)
//!
//! Jeder Lauf beginnt einen neuen Chat «Geplant: <Name>» in ihrem Ordner (app.rs, `run_scheduled`). War die App zur
//! geplanten Zeit zu, holt ASK den Lauf beim nächsten Start nach (`nachholen`) oder überspringt ihn.
//! Gespeichert in %APPDATA%\ASK\geplant.json.

use crate::util::{js_string, now_ms, take_chars, truthy};
use anyhow::{bail, Result};
use chrono::{Datelike, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use serde_json::{json, Value};
use std::path::PathBuf;

pub const MIN_INTERVAL_MIN: i64 = 5;
pub const MAX_INTERVAL_MIN: i64 = 7 * 24 * 60;
/// Ein Lauf, der weniger als so lange verpasst ist, gilt als pünktlich (App kurz beschäftigt, Rechner aufgewacht)
pub const GRACE_MS: i64 = 10 * 60 * 1000;
/// /loop: höchstens so viele Läufe
pub const LOOP_MAX_RUNS: u32 = 50;

pub fn file() -> PathBuf {
    crate::paths::user_data().join("geplant.json")
}

pub fn load_from(path: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

pub fn save_to(path: &std::path::Path, list: &[Value]) -> Result<()> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&Value::Array(list.to_vec()))?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn hm(t: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(t.trim(), "%H:%M").ok()
}

fn local_ms(d: NaiveDate, t: NaiveTime) -> Option<i64> {
    Local.from_local_datetime(&d.and_time(t)).earliest().map(|x| x.timestamp_millis())
}

/// Nächste Zeit nach `after` (ms), None: keine mehr (einmal schon vorbei, keine Wochentage)
pub fn next_run(task: &Value, after: i64) -> Option<i64> {
    match js_string(&task["art"]).as_str() {
        "einmal" => {
            let d = NaiveDate::parse_from_str(&js_string(&task["datum"]), "%Y-%m-%d").ok()?;
            let at = local_ms(d, hm(&js_string(&task["zeit"]))?)?;
            (at > after).then_some(at)
        }
        "intervall" => {
            let every = task["minuten"].as_i64()?.clamp(MIN_INTERVAL_MIN, MAX_INTERVAL_MIN) * 60_000;
            // ab dem letzten Lauf, sonst ab der Erstellung; nie in der Vergangenheit
            let base = task["letzterLauf"].as_i64().or_else(|| task["erstellt"].as_i64()).unwrap_or(after);
            let mut next = base + every;
            if next <= after {
                next += ((after - next) / every + 1) * every;
            }
            Some(next)
        }
        _ => {
            let t = hm(&js_string(&task["zeit"]))?;
            let days: Vec<u32> = task["tage"].as_array()?.iter().filter_map(|d| d.as_u64()).map(|d| d as u32).filter(|d| (1..=7).contains(d)).collect();
            if days.is_empty() {
                return None;
            }
            let start = Local.timestamp_millis_opt(after).single()?.date_naive();
            for k in 0..15 {
                let d = start + chrono::Duration::days(k);
                if days.contains(&d.weekday().number_from_monday()) {
                    if let Some(at) = local_ms(d, t).filter(|at| *at > after) {
                        return Some(at);
                    }
                }
            }
            None
        }
    }
}

/// Eine Aufgabe aus der Oberfläche prüfen und vervollständigen
pub fn clean(input: &Value, now: i64) -> Result<Value> {
    let name = take_chars(js_string(&input["name"]).trim(), 80);
    let prompt = take_chars(js_string(&input["auftrag"]).trim(), 20_000);
    let folder = js_string(&input["ordner"]);
    if name.is_empty() || prompt.is_empty() {
        bail!("Name und Auftrag fehlen.");
    }
    if folder.is_empty() {
        bail!("Kein Ordner gewählt.");
    }
    let art = js_string(&input["art"]);
    let mut t = json!({
        "id": if truthy(&input["id"]) { js_string(&input["id"]) } else { format!("g{}", hex::encode(rand::random::<[u8; 5]>())) },
        "name": name, "auftrag": prompt, "ordner": folder,
        "art": if ["einmal", "intervall"].contains(&art.as_str()) { art.clone() } else { "woechentlich".into() },
        "an": input.get("an").map(truthy).unwrap_or(true),
        "nachholen": truthy(&input["nachholen"]),
        "erstellt": input["erstellt"].as_i64().unwrap_or(now),
    });
    match t["art"].as_str() {
        Some("einmal") => {
            if NaiveDate::parse_from_str(&js_string(&input["datum"]), "%Y-%m-%d").is_err() || hm(&js_string(&input["zeit"])).is_none() {
                bail!("Datum oder Uhrzeit fehlt.");
            }
            t["datum"] = input["datum"].clone();
            t["zeit"] = input["zeit"].clone();
        }
        Some("intervall") => {
            let m = input["minuten"].as_i64().unwrap_or(0);
            if !(MIN_INTERVAL_MIN..=MAX_INTERVAL_MIN).contains(&m) {
                bail!("Das Intervall muss zwischen 5 Minuten und 7 Tagen liegen.");
            }
            t["minuten"] = json!(m);
        }
        _ => {
            if hm(&js_string(&input["zeit"])).is_none() {
                bail!("Uhrzeit fehlt (zum Beispiel 07:30).");
            }
            let days: Vec<u64> = input["tage"].as_array().map(|a| a.iter().filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).collect()).unwrap_or_default();
            if days.is_empty() {
                bail!("Mindestens einen Wochentag wählen.");
            }
            t["zeit"] = input["zeit"].clone();
            t["tage"] = json!(days);
        }
    }
    if let Some(l) = input["letzterLauf"].as_i64() {
        t["letzterLauf"] = json!(l);
    }
    t["naechster"] = json!(next_run(&t, now));
    // Kein Termin mehr (einmalig und schon vorbei): als aus zeigen, statt «an» und nie laufen
    if t["naechster"].is_null() {
        t["an"] = json!(false);
    }
    Ok(t)
}

/// Was jetzt laufen soll: (Index, verpasst). Fällige Läufe, die länger als `GRACE_MS` verpasst sind, laufen nur mit
/// `nachholen`; sonst rückt die Aufgabe auf den nächsten Termin (Index mit verpasst = true, aber nicht starten).
pub fn due(list: &[Value], now: i64) -> Vec<(usize, bool)> {
    list.iter()
        .enumerate()
        .filter(|(_, t)| t["an"] != json!(false))
        .filter_map(|(i, t)| {
            let at = t["naechster"].as_i64()?;
            (at <= now).then_some((i, now - at > GRACE_MS))
        })
        .collect()
}

/// Nach einem Lauf (oder Überspringen): letzter Lauf, nächster Termin; einmalige Aufgaben gehen aus
pub fn advance(task: &mut Value, ran: bool, now: i64) {
    if ran {
        task["letzterLauf"] = json!(now);
    }
    let next = next_run(task, now);
    task["naechster"] = json!(next);
    if next.is_none() {
        task["an"] = json!(false);
    }
}

/// Zeitangabe für /loop: «90s», «10m», «2h», «1d» oder nur Minuten. Mindestens 1 Minute, höchstens 7 Tage.
pub fn parse_interval(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    let (num, unit) = t.split_at(t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()));
    let n: i64 = num.parse().ok()?;
    // checked_mul: Eine absurd lange Zahl darf weder abstürzen noch als gültiger Takt durchgehen
    let ms = match unit.trim() {
        "s" | "sek" | "sec" => n.checked_mul(1000)?,
        "" | "m" | "min" => n.checked_mul(60_000)?,
        "h" | "std" => n.checked_mul(3_600_000)?,
        "d" | "t" | "tag" | "tage" => n.checked_mul(86_400_000)?,
        _ => return None,
    };
    (60_000..=7 * 86_400_000).contains(&ms).then_some(ms)
}

/// Lesbarer Zeitplan für die Liste
pub fn describe(task: &Value) -> String {
    const DAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
    match js_string(&task["art"]).as_str() {
        "einmal" => format!("einmal am {} um {}", js_string(&task["datum"]), js_string(&task["zeit"])),
        "intervall" => {
            let m = task["minuten"].as_i64().unwrap_or(0);
            if m % 1440 == 0 { format!("alle {} Tage", m / 1440) } else if m % 60 == 0 { format!("alle {} Std.", m / 60) } else { format!("alle {m} Min.") }
        }
        _ => {
            let days: Vec<&str> = task["tage"].as_array().map(|a| a.iter().filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).map(|d| DAYS[d as usize - 1]).collect()).unwrap_or_default();
            format!("{} um {}", if days.len() == 7 { "täglich".to_string() } else { days.join(", ") }, js_string(&task["zeit"]))
        }
    }
}

/// Liste für die Oberfläche: mit Beschreibung des Zeitplans
pub fn for_ui(list: &[Value]) -> Value {
    Value::Array(list.iter().map(|t| { let mut t = t.clone(); t["plan"] = json!(describe(&t)); t }).collect())
}

/// Für Tests: Zeit aus Datum und Uhrzeit
pub fn at(date: &str, time: &str) -> i64 {
    local_ms(NaiveDate::parse_from_str(date, "%Y-%m-%d").expect("Datum"), hm(time).expect("Zeit")).expect("Zeit")
}

/// Die Stunde einer Zeit (Tests)
pub fn hour_of(ms: i64) -> u32 {
    Local.timestamp_millis_opt(ms).single().map(|d| d.hour()).unwrap_or(0)
}

pub fn now() -> i64 {
    now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woechentlich_naechster_passender_tag() {
        // 2026-11-30 ist ein Montag
        let t = json!({ "art": "woechentlich", "zeit": "07:30", "tage": [1, 3] });
        assert_eq!(next_run(&t, at("2026-11-30", "06:00")), Some(at("2026-11-30", "07:30")));
        assert_eq!(next_run(&t, at("2026-11-30", "08:00")), Some(at("2026-12-02", "07:30")));
        assert_eq!(next_run(&t, at("2026-12-03", "08:00")), Some(at("2026-12-07", "07:30")));
        assert_eq!(next_run(&json!({ "art": "woechentlich", "zeit": "07:30", "tage": [] }), 0), None);
    }

    #[test]
    fn einmal_und_intervall() {
        let t = json!({ "art": "einmal", "datum": "2026-12-01", "zeit": "09:00" });
        assert_eq!(next_run(&t, at("2026-11-30", "12:00")), Some(at("2026-12-01", "09:00")));
        assert_eq!(next_run(&t, at("2026-12-02", "12:00")), None);
        let i = json!({ "art": "intervall", "minuten": 30, "erstellt": at("2026-11-30", "10:00") });
        assert_eq!(next_run(&i, at("2026-11-30", "10:05")), Some(at("2026-11-30", "10:30")));
        // lange zu: nächster Termin in der Zukunft, im Raster
        assert_eq!(next_run(&i, at("2026-11-30", "12:10")), Some(at("2026-11-30", "12:30")));
    }

    #[test]
    fn faellig_verpasst_und_weiter() {
        let now = at("2026-11-30", "12:00");
        let mut list = vec![
            clean(&json!({ "name": "A", "auftrag": "x", "ordner": "C:/p", "art": "einmal", "datum": "2026-11-30", "zeit": "13:00" }), at("2026-11-30", "11:00")).unwrap(),
            json!({ "an": true, "naechster": now - 60_000 }),
            json!({ "an": true, "naechster": now - 3_600_000 }),
            json!({ "an": false, "naechster": now - 60_000 }),
        ];
        assert_eq!(due(&list, now), vec![(1, false), (2, true)]);
        advance(&mut list[0], true, at("2026-11-30", "13:00"));
        assert_eq!(list[0]["an"], false, "einmalig: danach aus");
        assert_eq!(list[0]["letzterLauf"], at("2026-11-30", "13:00"));
    }

    #[test]
    fn pruefen_der_eingaben() {
        let now = at("2026-11-30", "11:00");
        assert!(clean(&json!({ "name": "", "auftrag": "x", "ordner": "C:/p" }), now).is_err());
        assert!(clean(&json!({ "name": "A", "auftrag": "x", "ordner": "C:/p", "art": "intervall", "minuten": 2 }), now).is_err());
        assert!(clean(&json!({ "name": "A", "auftrag": "x", "ordner": "C:/p", "zeit": "7:3x", "tage": [1] }), now).is_err());
        let t = clean(&json!({ "name": "A", "auftrag": "x", "ordner": "C:/p", "zeit": "07:30", "tage": [1, 9, 2] }), now).unwrap();
        assert_eq!(t["tage"], json!([1, 2]));
        assert_eq!(t["an"], true);
        assert_eq!(describe(&t), "Mo, Di um 07:30");
        assert_eq!(describe(&json!({ "art": "intervall", "minuten": 120 })), "alle 2 Std.");
        assert!(hour_of(t["naechster"].as_i64().unwrap()) == 7);
    }

    #[test]
    fn intervall_fuer_loop() {
        assert_eq!(parse_interval("90s"), Some(90_000));
        assert_eq!(parse_interval("10m"), Some(600_000));
        assert_eq!(parse_interval("2h"), Some(7_200_000));
        assert_eq!(parse_interval("15"), Some(900_000));
        assert_eq!(parse_interval("30s"), None, "unter einer Minute");
        assert_eq!(parse_interval("8d"), None);
        assert_eq!(parse_interval("abc"), None);
    }
}
