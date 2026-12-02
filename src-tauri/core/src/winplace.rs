//! Wo und wie gross das Hauptfenster startet (ENTSCHEIDE E115). Reine Rechnung, damit sie ohne Windows testbar ist;
//! die Hülle (`src-tauri/src/views.rs`) liest die Bildschirme, speichert beim Schliessen und wendet das Ergebnis an.
//!
//! Öffentliche Schnittstelle:
//! - `Saved`: gespeicherter Stand (physische Pixel), in den Einstellungen unter `window`, mit dem Bildschirm, auf dem
//!   das Fenster zuletzt war (auch maximiert)
//! - `Area`: Platz eines Bildschirms über der Taskleiste (physische Pixel) mit Skalierung
//! - `place(gespeichert, bildschirme, haupt) -> Placement`

use serde::{Deserialize, Serialize};

/// Grösse beim ersten Start in Punkten (wie bisher) und Mindestgrösse des Fensters
pub const DEFAULT_SIZE: (f64, f64) = (1440.0, 920.0);
pub const MIN_SIZE: (f64, f64) = (960.0, 600.0);
/// So viel des Platzes nimmt das Fenster beim ersten Start höchstens
const FIRST_SHARE: f64 = 0.9;
/// So viel vom oberen Rand des Fensters muss auf einem Bildschirm liegen, damit man es greifen kann (Punkte)
const GRIP: (f64, f64) = (120.0, 40.0);

/// Gespeicherter Stand: Position und Grösse des normalen (nicht maximierten) Fensters, dazu ob es maximiert war und auf
/// welchem Bildschirm (obere linke Ecke seines Platzes). Der Bildschirm zählt, weil ein maximiert verschobenes Fenster
/// (Win+Shift+Pfeil) seine normale Lage auf dem alten Bildschirm behält.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor: Option<(i32, i32)>,
}

/// Platz eines Bildschirms über der Taskleiste
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f64,
}

/// Wohin das Fenster kommt (physische Pixel)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub maximized: bool,
}

/// Liegt der obere Streifen des Fensters (zum Greifen) auf diesem Bildschirm?
fn grippable(s: &Saved, a: &Area) -> bool {
    let (gw, gh) = ((GRIP.0 * a.scale) as i64, (GRIP.1 * a.scale) as i64);
    let (sx, sy, sw) = (s.x as i64, s.y as i64, s.w as i64);
    let (ax, ay, aw, ah) = (a.x as i64, a.y as i64, a.w as i64, a.h as i64);
    let overlap_w = (sx + sw).min(ax + aw) - sx.max(ax);
    let top_inside = sy >= ay && sy + gh <= ay + ah;
    overlap_w >= gw.min(sw) && top_inside
}

/// Rechteck in den Platz holen: nicht grösser als der Platz, ganz darin
fn clamp_into(x: i32, y: i32, w: u32, h: u32, a: &Area) -> (i32, i32, u32, u32) {
    let w = w.min(a.w);
    let h = h.min(a.h);
    let max_x = a.x + (a.w - w) as i32;
    let max_y = a.y + (a.h - h) as i32;
    (x.clamp(a.x, max_x), y.clamp(a.y, max_y), w, h)
}

/// Liegt der Punkt auf diesem Bildschirm?
fn contains(a: &Area, (x, y): (i32, i32)) -> bool {
    let (x, y) = (x as i64, y as i64);
    x >= a.x as i64 && x < a.x as i64 + a.w as i64 && y >= a.y as i64 && y < a.y as i64 + a.h as i64
}

/// Wo das Fenster startet: der gespeicherte Stand, wenn er auf einem vorhandenen Bildschirm greifbar ist, sonst
/// passend und mittig auf dem Hauptbildschirm (auf kleinen Bildschirmen maximiert). Maximiert kommt es auf den
/// Bildschirm, auf dem es maximiert war, solange es ihn gibt (E115).
pub fn place(saved: Option<Saved>, areas: &[Area], primary: usize) -> Placement {
    let Some(main) = areas.get(primary).or_else(|| areas.first()).copied() else {
        // Keine Bildschirme bekannt: wie früher
        let (w, h) = (DEFAULT_SIZE.0 as u32, DEFAULT_SIZE.1 as u32);
        return Placement { x: 0, y: 0, w, h, maximized: saved.is_some_and(|s| s.maximized) };
    };
    if let Some(s) = saved.filter(|s| s.maximized) {
        if let Some(a) = s.monitor.and_then(|m| areas.iter().find(|a| contains(a, m))) {
            // Die normale Lage gilt, wenn sie auf diesem Bildschirm liegt; sonst mittig darauf (für «Wiederherstellen»)
            if s.w > 0 && s.h > 0 && grippable(&s, a) {
                let (x, y, w, h) = clamp_into(s.x, s.y, s.w, s.h, a);
                return Placement { x, y, w, h, maximized: true };
            }
            return Placement { maximized: true, ..centered(a) };
        }
    }
    if let Some(s) = saved.filter(|s| s.w > 0 && s.h > 0) {
        if let Some(a) = areas.iter().find(|a| grippable(&s, a)) {
            let (x, y, w, h) = clamp_into(s.x, s.y, s.w, s.h, a);
            return Placement { x, y, w, h, maximized: s.maximized };
        }
    }
    let p = centered(&main);
    Placement { maximized: p.maximized || saved.is_some_and(|s| s.maximized), ..p }
}

/// Passend und mittig auf diesem Bildschirm, wie beim ersten Start (zu kleiner Platz: maximiert)
fn centered(main: &Area) -> Placement {
    let scale = if main.scale > 0.0 { main.scale } else { 1.0 };
    let (min_w, min_h) = ((MIN_SIZE.0 * scale) as u32, (MIN_SIZE.1 * scale) as u32);
    let w = ((DEFAULT_SIZE.0 * scale) as u32).min((main.w as f64 * FIRST_SHARE) as u32);
    let h = ((DEFAULT_SIZE.1 * scale) as u32).min((main.h as f64 * FIRST_SHARE) as u32);
    let small = main.w < min_w || main.h < min_h || w < min_w || h < min_h;
    let (w, h) = (w.max(min_w.min(main.w)), h.max(min_h.min(main.h)));
    let x = main.x + (main.w as i32 - w as i32) / 2;
    let y = main.y + (main.h as i32 - h as i32) / 2;
    Placement { x, y, w, h, maximized: small }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1920 × 1080 mit 40 Pixel Taskleiste unten
    fn full_hd(x: i32, scale: f64) -> Area {
        Area { x, y: 0, w: 1920, h: 1040, scale }
    }

    #[test]
    fn erster_start_passt_auf_den_bildschirm_und_steht_mittig() {
        // 100 %: 1440 × 920 passt, mittig
        let p = place(None, &[full_hd(0, 1.0)], 0);
        assert_eq!(p, Placement { x: 240, y: 60, w: 1440, h: 920, maximized: false });
        // 125 % (Laptop): 1800 × 1150 Pixel wären zu hoch, höchstens 90 % des Platzes
        let p = place(None, &[full_hd(0, 1.25)], 0);
        assert_eq!((p.w, p.h, p.maximized), (1728, 936, false));
        assert!(p.y >= 0 && p.y as u32 + p.h <= 1040, "{p:?}");
        // Kleiner Bildschirm: maximiert
        let p = place(None, &[Area { x: 0, y: 0, w: 1280, h: 680, scale: 1.25 }], 0);
        assert!(p.maximized, "{p:?}");
        // Hauptbildschirm ist der zweite
        let p = place(None, &[full_hd(0, 1.0), full_hd(1920, 1.0)], 1);
        assert_eq!(p.x, 1920 + 240);
    }

    #[test]
    fn gespeicherter_stand_kommt_wieder_auch_auf_dem_zweiten_bildschirm() {
        let screens = [full_hd(0, 1.0), full_hd(1920, 1.0)];
        let saved = Saved { x: 2100, y: 100, w: 1200, h: 800, maximized: false, monitor: None };
        assert_eq!(place(Some(saved), &screens, 0), Placement { x: 2100, y: 100, w: 1200, h: 800, maximized: false });
        // Maximiert bleibt maximiert, die normale Grösse bleibt für «Wiederherstellen»
        let max = Saved { maximized: true, ..saved };
        assert_eq!(place(Some(max), &screens, 0), Placement { x: 2100, y: 100, w: 1200, h: 800, maximized: true });
    }

    #[test]
    fn bildschirm_fehlt_oder_fenster_ausserhalb_zurueck_auf_den_hauptbildschirm() {
        // Zweiter Bildschirm abgesteckt: zurück auf den ersten, passend und mittig, maximiert bleibt
        let saved = Saved { x: 2100, y: 100, w: 1200, h: 800, maximized: true, monitor: None };
        let p = place(Some(saved), &[full_hd(0, 1.0)], 0);
        assert!(p.x >= 0 && (p.x as u32 + p.w) <= 1920 && p.maximized, "{p:?}");
        // Titelzeile über dem Bildschirm: nicht greifbar
        let up = Saved { x: 100, y: -300, w: 1200, h: 800, maximized: false, monitor: None };
        assert_eq!(place(Some(up), &[full_hd(0, 1.0)], 0), place(None, &[full_hd(0, 1.0)], 0));
        // Teilweise rechts hinaus, aber greifbar: hereingeholt
        let right = Saved { x: 1500, y: 100, w: 1200, h: 800, maximized: false, monitor: None };
        let p = place(Some(right), &[full_hd(0, 1.0)], 0);
        assert_eq!((p.x, p.y, p.w, p.h), (720, 100, 1200, 800));
        // Grösser als der Bildschirm: verkleinert
        let big = Saved { x: 0, y: 0, w: 3000, h: 2000, maximized: false, monitor: None };
        let p = place(Some(big), &[full_hd(0, 1.0)], 0);
        assert_eq!((p.w, p.h), (1920, 1040));
    }

    #[test]
    fn ohne_bildschirme_wie_frueher_und_leerer_stand_zaehlt_nicht() {
        assert_eq!(place(None, &[], 0), Placement { x: 0, y: 0, w: 1440, h: 920, maximized: false });
        let empty = Saved { x: 10, y: 10, w: 0, h: 0, maximized: false, monitor: None };
        assert_eq!(place(Some(empty), &[full_hd(0, 1.0)], 0), place(None, &[full_hd(0, 1.0)], 0));
        let json = serde_json::json!({ "x": 5, "y": 6, "w": 1000, "h": 700 });
        assert_eq!(serde_json::from_value::<Saved>(json).unwrap(), Saved { x: 5, y: 6, w: 1000, h: 700, maximized: false, monitor: None });
        // Ohne Bildschirm wird er nicht geschrieben (alte Einstellungen sehen gleich aus)
        assert!(serde_json::to_value(Saved { x: 5, y: 6, w: 1000, h: 700, maximized: false, monitor: None }).unwrap().get("monitor").is_none());
    }

    #[test]
    fn maximiert_auf_dem_zweiten_bildschirm_kommt_dort_wieder() {
        let screens = [full_hd(0, 1.25), full_hd(1920, 1.0)];
        // Normal auf dem Laptop gestanden, dann maximiert auf den zweiten Bildschirm verschoben
        let moved = Saved { x: 100, y: 100, w: 1200, h: 800, maximized: true, monitor: Some((1920, 0)) };
        let p = place(Some(moved), &screens, 0);
        assert!(p.maximized && p.x >= 1920 && (p.x as u32 + p.w) <= 1920 + 1920, "{p:?}");
        // Normale Lage auf demselben Bildschirm: bleibt für «Wiederherstellen»
        let there = Saved { x: 2100, monitor: Some((1920, 0)), ..moved };
        assert_eq!(place(Some(there), &screens, 0), Placement { x: 2100, y: 100, w: 1200, h: 800, maximized: true });
        // Nie normal gewesen (sofort maximiert gestartet): mittig auf dem richtigen Bildschirm
        let only_max = Saved { x: 0, y: 0, w: 0, h: 0, maximized: true, monitor: Some((1920, 0)) };
        let p = place(Some(only_max), &screens, 0);
        assert!(p.maximized && p.x >= 1920, "{p:?}");
        // Zweiter Bildschirm abgesteckt: auf den Hauptbildschirm, maximiert
        let p = place(Some(moved), &[full_hd(0, 1.25)], 0);
        assert!(p.maximized && p.x < 1920, "{p:?}");
        // Nicht maximiert: der Bildschirm spielt keine Rolle, die Lage zählt
        let normal = Saved { maximized: false, ..moved };
        assert_eq!(place(Some(normal), &screens, 0), Placement { x: 100, y: 100, w: 1200, h: 800, maximized: false });
    }
}
