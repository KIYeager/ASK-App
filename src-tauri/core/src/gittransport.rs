//! Abgleich über das Git-Protokoll (ENTSCHEIDE E122): für GitLab und jeden anderen Git-Server (HTTPS), mit libgit2.
//!
//! Die Daten liegen in einem **Schattenrepository** (bare) im Projektdatenordner, nie im Projekt: Das Modell und das
//! Terminal (Low Integrity, schreibt im ganzen Projekt) kommen so weder an die Git-Daten noch an das Token. Die
//! Adresse kommt nur aus der Verbindung von ASK (anonymes Remote), nie aus einer Git-Konfiguration, und das Token geht
//! nur an den Server des Kontos (`same_host`). Hooks führt libgit2 nicht aus.
//!
//! Der Abgleich selbst (`github.rs`: pull, push, Konflikte) bleibt derselbe; dieser Transport liefert ihm nur:
//! - `state(branch)`: Stand eines Branches (Commit, Pfad → Blob-Prüfsumme, Modus), wie `GitHub::remote`
//! - `blob(sha)`: Inhalt einer Datei
//! - `commit_push(...)`: Commit auf `parent` und Push ohne Erzwingen (abgelehnt, wenn der Branch weitergezogen ist)
//! - `branches()`, `create_branch(name, commit)`, `branch_exists(name)`
//!
//! Alle Aufrufe sind blockierend; `github.rs` ruft sie in `spawn_blocking` auf.

use crate::github::Remote;
use anyhow::{anyhow, bail, Result};
use git2::{Cred, CredentialType, Direction, FetchOptions, Oid, PushOptions, RemoteCallbacks, Repository, Signature};
use serde_json::json;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Once;

/// Anmeldung an einem Git-Server
#[derive(Clone)]
pub struct Creds {
    /// Basis-Adresse des Kontos: Nur an diesen Host geht das Token
    pub server: String,
    pub user: String,
    pub token: String,
}

/// Ein Repository auf einem Git-Server, abgeglichen über ein Schattenrepository
#[derive(Clone)]
pub struct GitRemote {
    pub url: String,
    /// Ordner des Schattenrepositorys (bare), ausserhalb des Projekts
    pub shadow: PathBuf,
    pub creds: Option<Creds>,
    /// Name und E-Mail für Commits
    pub author: (String, String),
}

const TRACK: &str = "refs/ask/remote/";

/// Liegt `url` auf demselben Server (Schema, Host, Port) wie `server`? Nur dann geht das Token mit.
pub fn same_host(url: &str, server: &str) -> bool {
    let (Ok(a), Ok(b)) = (url::Url::parse(url), url::Url::parse(server)) else { return false };
    a.scheme() == b.scheme() && a.host_str().map(str::to_lowercase) == b.host_str().map(str::to_lowercase) && a.port_or_known_default() == b.port_or_known_default()
}

/// Zeitlimits einmal setzen: Ein Server, der nicht antwortet (falsches Netz), hält ASK nicht minutenlang auf
fn init_timeouts() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let _ = git2::opts::set_server_connect_timeout_in_milliseconds(15_000);
        let _ = git2::opts::set_server_timeout_in_milliseconds(60_000);
    });
}

/// Fehler von libgit2 in Sätze für die Person
pub fn friendly(err: &git2::Error, server: &str) -> anyhow::Error {
    use git2::{ErrorClass, ErrorCode};
    let host = url::Url::parse(server).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| server.to_string());
    let msg = err.message().to_lowercase();
    if err.code() == ErrorCode::Auth || msg.contains("401") || msg.contains("authentication") || msg.contains("too many redirects or authentication replays") {
        return anyhow!("{host} lehnt die Anmeldung ab (Token abgelaufen, ohne Schreibrecht oder falscher Benutzer). Das Konto in den Einstellungen unter «Git-Konten» neu verbinden.");
    }
    if err.code() == ErrorCode::Certificate || err.class() == ErrorClass::Ssl || msg.contains("certificate") {
        return anyhow!("Dem Zertifikat von {host} vertraut Windows nicht. Ist es ein Server der Schule, muss die IT das Zertifikat der Schule auf dem Laptop einrichten.");
    }
    if matches!(err.class(), ErrorClass::Net | ErrorClass::Http | ErrorClass::Os) && (msg.contains("resolve") || msg.contains("timed out") || msg.contains("timeout") || msg.contains("connect") || msg.contains("unreachable")) {
        return anyhow!("Der Server {host} ist nicht erreichbar. Bist du im richtigen Netz (Schule oder VPN), und stimmt die Adresse?");
    }
    if msg.contains("404") || msg.contains("not found") || msg.contains("repository not found") {
        return anyhow!("Das Repository gibt es auf {host} nicht, oder das Token hat keinen Zugriff darauf.");
    }
    anyhow!("Git ({host}): {}", err.message())
}

impl GitRemote {
    fn server(&self) -> String {
        self.creds.as_ref().map(|c| c.server.clone()).unwrap_or_else(|| self.url.clone())
    }

    fn open(&self) -> Result<Repository> {
        init_timeouts();
        if self.shadow.join("HEAD").exists() {
            return Ok(Repository::open_bare(&self.shadow)?);
        }
        std::fs::create_dir_all(&self.shadow)?;
        Ok(Repository::init_bare(&self.shadow)?)
    }

    /// Rückrufe mit Anmeldung: Token nur an den eigenen Host, höchstens zwei Versuche (sonst fragt libgit2 endlos)
    fn callbacks(&self) -> RemoteCallbacks<'static> {
        let mut cb = RemoteCallbacks::new();
        let creds = self.creds.clone();
        let tries = Cell::new(0u8);
        cb.credentials(move |url, _user, allowed| {
            let Some(c) = &creds else { return Err(git2::Error::from_str("Für diesen Server ist kein Konto verbunden.")) };
            if !same_host(url, &c.server) {
                return Err(git2::Error::from_str("Anmeldung nur beim Server des Kontos."));
            }
            tries.set(tries.get() + 1);
            if tries.get() > 2 {
                return Err(git2::Error::new(git2::ErrorCode::Auth, git2::ErrorClass::Http, "authentication failed"));
            }
            if allowed.contains(CredentialType::USER_PASS_PLAINTEXT) {
                Cred::userpass_plaintext(&c.user, &c.token)
            } else {
                Err(git2::Error::from_str("Der Server verlangt eine andere Anmeldung als Benutzer und Token."))
            }
        });
        cb
    }

    fn wrap<T>(&self, r: std::result::Result<T, git2::Error>) -> Result<T> {
        r.map_err(|e| friendly(&e, &self.server()))
    }

    /// Alle Branches holen (nur Neues wird übertragen, gelöschte fallen weg). `list()` von libgit2 stürzt bei einem
    /// leeren Repository ab, darum zählen die geholten Refs.
    fn fetch_all(&self, repo: &Repository) -> Result<Vec<String>> {
        let mut remote = self.wrap(repo.remote_anonymous(&self.url))?;
        let mut fo = FetchOptions::new();
        fo.remote_callbacks(self.callbacks());
        fo.prune(git2::FetchPrune::On);
        self.wrap(remote.fetch(&[format!("+refs/heads/*:{TRACK}*")], Some(&mut fo), None))?;
        let mut names = Vec::new();
        for r in repo.references_glob(&format!("{TRACK}*"))? {
            if let Some(n) = r?.name().and_then(|n| n.strip_prefix(TRACK)) {
                names.push(n.to_string());
            }
        }
        Ok(names)
    }

    /// Branches auf dem Server: (Standard-Branch, Namen)
    pub fn branches(&self) -> Result<(String, Vec<String>)> {
        let repo = self.open()?;
        let names = self.fetch_all(&repo)?;
        let mut def = String::new();
        if !names.is_empty() {
            let mut remote = self.wrap(repo.remote_anonymous(&self.url))?;
            if let Ok(conn) = remote.connect_auth(Direction::Fetch, Some(self.callbacks()), None) {
                def = conn.default_branch().ok().and_then(|b| b.as_str().map(|s| s.trim_start_matches("refs/heads/").to_string())).unwrap_or_default();
            }
            if def.is_empty() || !names.contains(&def) {
                def = ["main", "master"].iter().find(|b| names.iter().any(|n| n == *b)).map(|b| b.to_string()).unwrap_or_else(|| names[0].clone());
            }
        }
        Ok((def, names))
    }

    pub fn branch_exists(&self, name: &str) -> Result<bool> {
        Ok(self.branches()?.1.iter().any(|b| b == name))
    }

    /// Branch holen und seinen Baum lesen. Fehlt der Branch: leeres Repository (keine Branches) gibt einen leeren
    /// Stand; sonst ein Fehler, damit der Abgleich nicht alles hier löscht.
    pub fn state(&self, branch: &str) -> Result<Remote> {
        let repo = self.open()?;
        let names = self.fetch_all(&repo)?;
        if !names.iter().any(|b| b == branch) {
            if names.is_empty() {
                return Ok(Remote::default());
            }
            bail!("Den Branch {branch} gibt es auf dem Server nicht mehr. Wähle im Reiter «Git» einen anderen Branch.");
        }
        let commit = repo.find_reference(&format!("{TRACK}{branch}"))?.peel_to_commit()?;
        let mut out = Remote { commit: Some(commit.id().to_string()), ..Default::default() };
        commit.tree()?.walk(git2::TreeWalkMode::PreOrder, |dir, e| {
            let path = format!("{dir}{}", e.name().unwrap_or(""));
            match e.kind() {
                Some(git2::ObjectType::Blob) => {
                    out.files.insert(path.clone(), e.id().to_string());
                    out.modes.insert(path, format!("{:o}", e.filemode()));
                }
                Some(git2::ObjectType::Commit) => {
                    out.others.push(json!({ "path": path, "mode": "160000", "type": "commit", "sha": e.id().to_string() }));
                }
                _ => {}
            }
            git2::TreeWalkResult::Ok
        })?;
        Ok(out)
    }

    pub fn blob(&self, sha: &str) -> Result<Vec<u8>> {
        let repo = self.open()?;
        let data = repo.find_blob(Oid::from_str(sha)?)?.content().to_vec();
        Ok(data)
    }

    /// Commit aus `entries` (Pfad, Modus, Prüfsumme; Modus 160000 = Submodul) auf `parent`, neue Dateien aus
    /// `new_blobs`, dann Push auf `branch` ohne Erzwingen. Ist der Branch weitergezogen, lehnt der Server ab.
    pub fn commit_push(&self, branch: &str, parent: Option<&str>, entries: &[(String, String, String)], new_blobs: &[Vec<u8>], message: &str) -> Result<String> {
        let repo = self.open()?;
        for data in new_blobs {
            repo.blob(data)?;
        }
        let tree = build_tree(&repo, entries)?;
        let tree = repo.find_tree(tree)?;
        let parents: Vec<git2::Commit> = match parent {
            Some(p) => vec![repo.find_commit(Oid::from_str(p)?)?],
            None => vec![],
        };
        let sig = Signature::now(&self.author.0, &self.author.1)?;
        let refs: Vec<&git2::Commit> = parents.iter().collect();
        let oid = repo.commit(None, &sig, &sig, message, &tree, &refs)?;
        self.push_ref(&repo, oid, branch)?;
        repo.reference(&format!("{TRACK}{branch}"), oid, true, "ASK: hochgeladen")?;
        Ok(oid.to_string())
    }

    /// Neuer Branch auf `commit` (den es im Schattenrepository geben muss)
    pub fn create_branch(&self, name: &str, commit: &str) -> Result<()> {
        if self.branch_exists(name)? {
            bail!("Den Branch {name} gibt es auf dem Server schon. Mit «wechseln» zu ihm wechseln.");
        }
        let repo = self.open()?;
        self.push_ref(&repo, Oid::from_str(commit)?, name)
    }

    fn push_ref(&self, repo: &Repository, oid: Oid, branch: &str) -> Result<()> {
        // libgit2 schiebt Refs, keine nackten Commits: kurz einen eigenen Ref setzen
        let tmp = "refs/ask/push";
        repo.reference(tmp, oid, true, "ASK: hochladen")?;
        let mut remote = self.wrap(repo.remote_anonymous(&self.url))?;
        let rejected = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let mut cb = self.callbacks();
        let r2 = rejected.clone();
        cb.push_update_reference(move |_name, status| {
            if let Some(s) = status {
                *r2.borrow_mut() = Some(s.to_string());
            }
            Ok(())
        });
        let mut po = PushOptions::new();
        po.remote_callbacks(cb);
        let res = remote.push(&[format!("{tmp}:refs/heads/{branch}").as_str()], Some(&mut po));
        let _ = repo.find_reference(tmp).and_then(|mut r| r.delete());
        if let Err(e) = res {
            let m = e.message().to_lowercase();
            if m.contains("non-fast-forward") || m.contains("fetch first") || m.contains("rejected") || m.contains("not present locally") {
                bail!("Auf dem Server gibt es neuere Änderungen. Zuerst holen, dann nochmals hochladen.");
            }
            return Err(friendly(&e, &self.server()));
        }
        if let Some(why) = rejected.borrow().clone() {
            if why.contains("non-fast-forward") || why.contains("fetch first") {
                bail!("Auf dem Server gibt es neuere Änderungen. Zuerst holen, dann nochmals hochladen.");
            }
            bail!("Der Server hat das Hochladen abgelehnt: {why}");
        }
        Ok(())
    }
}

/// Baum aus einer flachen Liste (Pfad, Modus, Prüfsumme) bauen, Ordner für Ordner
fn build_tree(repo: &Repository, entries: &[(String, String, String)]) -> Result<Oid> {
    let mut files: Vec<(String, i32, Oid)> = Vec::new();
    let mut dirs: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    for (path, mode, sha) in entries {
        match path.split_once('/') {
            Some((dir, rest)) => dirs.entry(dir.to_string()).or_default().push((rest.to_string(), mode.clone(), sha.clone())),
            None => files.push((path.clone(), i32::from_str_radix(mode, 8).unwrap_or(0o100644), Oid::from_str(sha)?)),
        }
    }
    let mut tb = repo.treebuilder(None)?;
    for (name, mode, oid) in files {
        tb.insert(&name, oid, mode)?;
    }
    for (name, sub) in dirs {
        let oid = build_tree(repo, &sub)?;
        tb.insert(&name, oid, 0o040000)?;
    }
    Ok(tb.write()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::blob_sha;

    /// Bare-Repository als «Server», erreichbar über file://
    fn server() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        Repository::init_bare(dir.path()).unwrap();
        let url = url::Url::from_file_path(dir.path()).unwrap().to_string();
        (dir, url)
    }

    fn remote(url: &str, shadow: &tempfile::TempDir) -> GitRemote {
        GitRemote { url: url.into(), shadow: shadow.path().join("git"), creds: None, author: ("Lea Muster".into(), "lea@example.org".into()) }
    }

    fn entry(path: &str, data: &[u8]) -> (String, String, String) {
        (path.into(), "100644".into(), blob_sha(data))
    }

    #[test]
    fn leeres_repository_erster_commit_holen_und_branch() {
        let (_srv, url) = server();
        let shadow = tempfile::tempdir().unwrap();
        let r = remote(&url, &shadow);
        // Leer: kein Branch, leerer Stand
        assert_eq!(r.branches().unwrap().1.len(), 0);
        assert!(r.state("main").unwrap().commit.is_none());
        // Erster Commit mit Unterordner
        let (a, b) = (b"# Projekt\n".to_vec(), b"print(1)\n".to_vec());
        let c1 = r.commit_push("main", None, &[entry("README.md", &a), entry("src/app.py", &b)], &[a.clone(), b.clone()], "Erster Stand").unwrap();
        // Ein zweites Schattenrepository (anderer Laptop) sieht denselben Stand
        let shadow2 = tempfile::tempdir().unwrap();
        let r2 = remote(&url, &shadow2);
        let st = r2.state("main").unwrap();
        assert_eq!(st.commit.as_deref(), Some(c1.as_str()));
        assert_eq!(st.files.get("src/app.py"), Some(&blob_sha(&b)), "Prüfsummen wie bei GitHub (Git-Blob-SHA)");
        assert_eq!(st.modes.get("README.md").map(String::as_str), Some("100644"));
        assert_eq!(r2.blob(&blob_sha(&b)).unwrap(), b);
        // Branch abzweigen
        r2.create_branch("neu", &c1).unwrap();
        assert!(r.branch_exists("neu").unwrap());
        assert!(r2.create_branch("neu", &c1).is_err(), "gibt es schon");
        // Den Branch gibt es nicht (andere schon): Fehler statt leerem Stand
        assert!(r.state("gibts-nicht").is_err());
    }

    #[test]
    fn weitergezogener_branch_wird_abgelehnt_ausfuehrbar_bleibt() {
        let (_srv, url) = server();
        let (s1, s2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (r1, r2) = (remote(&url, &s1), remote(&url, &s2));
        let a = b"a".to_vec();
        let c1 = r1.commit_push("main", None, &[entry("a.txt", &a)], std::slice::from_ref(&a), "1").unwrap();
        r2.state("main").unwrap();
        // Laptop 1 lädt weiter hoch
        let b = b"b".to_vec();
        let script = (String::from("run.sh"), String::from("100755"), blob_sha(&b));
        r1.commit_push("main", Some(&c1), &[entry("a.txt", &a), script.clone()], std::slice::from_ref(&b), "2").unwrap();
        // Laptop 2 auf dem alten Stand: abgelehnt
        let e = r2.commit_push("main", Some(&c1), &[entry("a.txt", b"x")], &[b"x".to_vec()], "3").unwrap_err();
        assert!(e.to_string().contains("Zuerst holen"), "{e}");
        let st = r2.state("main").unwrap();
        assert_eq!(st.modes.get("run.sh").map(String::as_str), Some("100755"), "ausführbar bleibt ausführbar");
    }

    #[test]
    fn token_nur_an_den_eigenen_server() {
        assert!(same_host("https://gitlab.example.org/gruppe/projekt.git", "https://gitlab.example.org"));
        assert!(same_host("https://GitLab.example.org:443/x.git", "https://gitlab.example.org/"));
        assert!(!same_host("https://evil.example.com/x.git", "https://gitlab.example.org"));
        assert!(!same_host("http://gitlab.example.org/x.git", "https://gitlab.example.org"), "kein Wechsel auf http");
        assert!(!same_host("https://gitlab.example.org:8443/x.git", "https://gitlab.example.org"));
        assert!(!same_host("kein url", "https://gitlab.example.org"));
    }

    #[test]
    fn verstaendliche_fehler() {
        let e = git2::Error::new(git2::ErrorCode::Auth, git2::ErrorClass::Http, "authentication failed");
        assert!(friendly(&e, "https://gitlab.example.org").to_string().contains("lehnt die Anmeldung ab"));
        let e = git2::Error::new(git2::ErrorCode::GenericError, git2::ErrorClass::Net, "failed to resolve address for gitlab.example.org");
        assert!(friendly(&e, "https://gitlab.example.org").to_string().contains("nicht erreichbar"));
        let e = git2::Error::new(git2::ErrorCode::Certificate, git2::ErrorClass::Ssl, "the SSL certificate is invalid");
        assert!(friendly(&e, "https://gitlab.example.org").to_string().contains("Zertifikat"));
    }
}
