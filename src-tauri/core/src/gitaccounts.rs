//! Git-Konten (ENTSCHEIDE E122): GitHub, GitLab (auch selbst gehostet) und andere Git-Server, mehrere gleichzeitig.
//!
//! Ein Konto ist `{ id, art, name, server, benutzer, email }`; das Token liegt pro Konto verschlüsselt im Tresor
//! (in der App `secrets::protect`, Schlüssel `gitToken.<id>`), nie im Klartext in den Einstellungen und nie beim
//! Modell. Das Konto «github» (github.com) ist das bisherige GitHub-Token (`githubToken`) und erscheint in der Liste,
//! sobald es verbunden ist; die übrigen Konten stehen unter `gitKonten`.

use anyhow::{bail, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

pub const GITHUB_ID: &str = "github";
pub const ARTEN: [&str; 3] = ["github", "gitlab", "git"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    /// github | gitlab | git
    pub art: String,
    /// Anzeige, z. B. «GitLab gitlab.example.org»
    pub name: String,
    /// Basis-Adresse, z. B. https://gitlab.example.org
    pub server: String,
    pub benutzer: String,
    /// Für Commits (GitLab: aus dem Konto, sonst benutzer@host)
    #[serde(default)]
    pub email: String,
}

impl Account {
    pub fn host(&self) -> String {
        url::Url::parse(&self.server).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
    }

    /// Wie Anfragen und Pull Requests hier heissen
    pub fn pr_word(&self) -> &'static str {
        if self.art == "gitlab" { "Merge Request" } else { "Pull Request" }
    }

    /// Kann der Anbieter Zusätze (Pull bzw. Merge Requests, Prüfungen, Repository anlegen)?
    pub fn forge(&self) -> bool {
        self.art == "github" || self.art == "gitlab"
    }

    /// Ohne Token, für Oberfläche und Modell
    pub fn public(&self) -> serde_json::Value {
        serde_json::json!({ "id": self.id, "art": self.art, "name": self.name, "server": self.server, "benutzer": self.benutzer, "host": self.host() })
    }
}

/// Wo Konten und Tokens liegen
pub trait AccountStore: Send + Sync {
    fn list(&self) -> Vec<Account>;
    fn save(&self, list: &[Account]);
    fn token(&self, id: &str) -> String;
    fn set_token(&self, id: &str, token: &str);
}

/// Nur im Speicher (Tests, Standard ohne App)
#[derive(Default)]
pub struct MemoryAccounts {
    list: Mutex<Vec<Account>>,
    tokens: Mutex<HashMap<String, String>>,
}

impl AccountStore for MemoryAccounts {
    fn list(&self) -> Vec<Account> {
        self.list.lock().clone()
    }
    fn save(&self, list: &[Account]) {
        *self.list.lock() = list.to_vec();
    }
    fn token(&self, id: &str) -> String {
        self.tokens.lock().get(id).cloned().unwrap_or_default()
    }
    fn set_token(&self, id: &str, token: &str) {
        if token.is_empty() {
            self.tokens.lock().remove(id);
        } else {
            self.tokens.lock().insert(id.to_string(), token.to_string());
        }
    }
}

type LoadFn = Arc<dyn Fn() -> Vec<Account> + Send + Sync>;
type SaveFn = Arc<dyn Fn(&[Account]) + Send + Sync>;
type TokenFn = Arc<dyn Fn(&str) -> String + Send + Sync>;
type SetTokenFn = Arc<dyn Fn(&str, &str) + Send + Sync>;

/// Über Funktionen (die App: Einstellungen und `secrets`)
pub struct FnAccounts {
    pub load: LoadFn,
    pub save: SaveFn,
    pub token: TokenFn,
    pub set_token: SetTokenFn,
}

impl AccountStore for FnAccounts {
    fn list(&self) -> Vec<Account> {
        (self.load)()
    }
    fn save(&self, list: &[Account]) {
        (self.save)(list)
    }
    fn token(&self, id: &str) -> String {
        (self.token)(id)
    }
    fn set_token(&self, id: &str, token: &str) {
        (self.set_token)(id, token)
    }
}

/// Adresse eines Servers prüfen und vereinheitlichen: https:// ergänzen, nur http(s), ohne Abfrage, ohne «/» am Ende
pub fn normalize_server(text: &str) -> Result<String> {
    let t = text.trim().trim_end_matches('/');
    if t.is_empty() || t.ends_with(':') {
        bail!("Die Adresse des Servers fehlt, z. B. https://gitlab.example.org");
    }
    let with_scheme = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let Ok(u) = url::Url::parse(&with_scheme) else { bail!("«{t}» ist keine gültige Adresse. Beispiel: https://gitlab.example.org") };
    if !matches!(u.scheme(), "https" | "http") || u.host_str().is_none_or(str::is_empty) {
        bail!("Nur Adressen mit https:// (oder http://) gehen, z. B. https://gitlab.example.org");
    }
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        bail!("Die Adresse darf keinen Benutzer, kein Passwort und keine Zusätze nach ? oder # enthalten.");
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

/// Neue Kennung: art-host, bei Bedarf mit Nummer
pub fn new_id(art: &str, server: &str, taken: &[Account]) -> String {
    let host = url::Url::parse(server).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| "server".into());
    let base: String = format!("{art}-{host}").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c.to_ascii_lowercase() } else { '-' }).collect();
    let mut id = base.clone();
    let mut n = 2;
    while id == GITHUB_ID || taken.iter().any(|a| a.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Anzeigename eines Kontos
pub fn display_name(art: &str, server: &str) -> String {
    let host = url::Url::parse(server).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    match art {
        "github" if host == "github.com" => "GitHub".into(),
        "github" => format!("GitHub {host}"),
        "gitlab" if host == "gitlab.com" => "GitLab".into(),
        "gitlab" => format!("GitLab {host}"),
        _ => format!("Git {host}"),
    }
}

/// Fehler von reqwest (Netz, Zertifikat) in Sätze für die Person
pub fn net_error(err: &reqwest::Error, server: &str) -> Option<String> {
    let host = url::Url::parse(server).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| server.to_string());
    let text = format!("{err:?}").to_lowercase();
    if text.contains("certificate") || text.contains("cert") && text.contains("verify") {
        return Some(format!("Dem Zertifikat von {host} vertraut Windows nicht. Ist es ein Server der Schule, muss die IT das Zertifikat der Schule auf dem Laptop einrichten."));
    }
    if err.is_connect() || err.is_timeout() || text.contains("dns") || text.contains("resolve") {
        return Some(format!("Der Server {host} ist nicht erreichbar. Bist du im richtigen Netz (Schule oder VPN), und stimmt die Adresse?"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen_werden_geprueft_und_vereinheitlicht() {
        assert_eq!(normalize_server("gitlab.example.org/").unwrap(), "https://gitlab.example.org");
        assert_eq!(normalize_server(" https://gitlab.example.org:8443/gitlab/ ").unwrap(), "https://gitlab.example.org:8443/gitlab");
        assert_eq!(normalize_server("http://git.example.org").unwrap(), "http://git.example.org");
        for bad in ["", "ftp://x.example.org", "https://lea:geheim@gitlab.example.org", "https://gitlab.example.org/?a=1", "https://"] {
            assert!(normalize_server(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn kennungen_und_namen() {
        let taken = vec![Account { id: "gitlab-gitlab.example.org".into(), ..Default::default() }];
        assert_eq!(new_id("gitlab", "https://gitlab.example.org", &taken), "gitlab-gitlab.example.org-2");
        assert_eq!(new_id("git", "https://git.example.org", &taken), "git-git.example.org");
        assert_eq!(display_name("gitlab", "https://gitlab.example.org"), "GitLab gitlab.example.org");
        assert_eq!(display_name("github", "https://github.com"), "GitHub");
        let a = Account { art: "gitlab".into(), server: "https://gitlab.example.org".into(), ..Default::default() };
        assert_eq!((a.pr_word(), a.forge(), a.host().as_str()), ("Merge Request", true, "gitlab.example.org"));
        assert!(!Account { art: "git".into(), ..Default::default() }.forge());
        assert!(a.public().get("token").is_none());
    }

    #[test]
    fn tokens_im_speicher() {
        let m = MemoryAccounts::default();
        m.set_token("a", "glpat-test");
        assert_eq!(m.token("a"), "glpat-test");
        m.set_token("a", "");
        assert_eq!(m.token("a"), "");
    }
}
