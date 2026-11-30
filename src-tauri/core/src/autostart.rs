//! Mit Windows starten (aus der Fork «ASK 2», ENTSCHEIDE E96): Eintrag «ASK» unter
//! HKCU\Software\Microsoft\Windows\CurrentVersion\Run mit `--minimiert`. Ohne Hintergrundmodus öffnet sich das
//! Fenster trotzdem normal. Unter anderen Systemen tut es nichts (die App gibt es nur für Windows).

use anyhow::Result;

#[cfg(windows)]
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const NAME: &str = "ASK";

/// Befehlszeile für den Eintrag
pub fn command_line(exe: &str) -> String {
    format!("\"{exe}\" --minimiert")
}

#[cfg(windows)]
pub fn set(on: bool) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = crate::paths::config().exe.to_string_lossy().to_string();
    if exe.is_empty() {
        anyhow::bail!("Der Pfad von ASK ist unbekannt.");
    }
    let mut cmd = std::process::Command::new("reg");
    if on {
        cmd.args(["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &command_line(&exe), "/f"]);
    } else {
        cmd.args(["delete", KEY, "/v", NAME, "/f"]);
    }
    let out = cmd.creation_flags(0x0800_0000).output()?; // CREATE_NO_WINDOW
    // Löschen eines Eintrags, den es nicht gibt, ist kein Fehler
    if !out.status.success() && on {
        anyhow::bail!("Windows hat den Autostart nicht eingetragen.");
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set(_on: bool) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn befehlszeile_mit_anfuehrungszeichen() {
        assert_eq!(super::command_line(r"C:\Program Files\ASK\ask.exe"), "\"C:\\Program Files\\ASK\\ask.exe\" --minimiert");
    }
}
