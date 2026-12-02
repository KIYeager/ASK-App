//! GitLab (auch selbst gehostet), API v4 (ENTSCHEIDE E122): nur die Zusätze. Der Abgleich der Dateien läuft über Git
//! (`gittransport.rs`).
//!
//! - `user()`: Konto prüfen (Benutzername, Name, E-Mail für Commits)
//! - `project(pfad)`, `create_project(name, privat, beschreibung)`
//! - `merge_requests(pfad)`, `create_merge_request(pfad, quelle, ziel, titel, text)`
//! - `checks(pfad, branch, ziel)`: Jobs der neuesten Pipeline, umgeformt wie die Check-Runs von GitHub, damit
//!   `github::checks_report` sie gleich zeigt; `job_log(pfad, id, zeilen)`
//!
//! Die Projekt-ID ist der URL-kodierte Pfad (`gruppe%2Funtergruppe%2Fprojekt`).

use crate::github::{encode_uri_component, log_tail, valid_branch};
use crate::gitaccounts::net_error;
use crate::util::{js_string, str_of, take_chars, truthy};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::time::Duration;

pub struct GitLab {
    /// Basis-Adresse, z. B. https://gitlab.example.org
    pub server: String,
    token: String,
    client: reqwest::Client,
    timeout_ms: u64,
}

/// Pfad eines Projekts aus «gruppe/projekt» oder einer Adresse auf diesem Server
pub fn parse_project(text: &str, server: &str) -> Result<String> {
    let t = text.trim().trim_end_matches('/');
    let path = if t.contains("://") {
        let (Ok(u), Ok(s)) = (url::Url::parse(t), url::Url::parse(server)) else { bail!("«{t}» ist keine gültige Adresse.") };
        if u.host_str() != s.host_str() {
            bail!("Die Adresse liegt nicht auf {}. Für einen anderen Server zuerst ein Konto hinzufügen.", s.host_str().unwrap_or(server));
        }
        let base = s.path().trim_end_matches('/');
        u.path().strip_prefix(base).unwrap_or(u.path()).trim_matches('/').to_string()
    } else {
        t.trim_matches('/').to_string()
    };
    let path = path.trim_end_matches(".git").split("/-/").next().unwrap_or("").to_string();
    let ok = path.split('/').count() >= 2
        && path.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c)));
    if !ok {
        bail!("«{t}» ist kein GitLab-Projekt. Beispiel: gruppe/projekt oder die Adresse des Projekts.");
    }
    Ok(path)
}

/// Job von GitLab → Check-Run wie bei GitHub (`github::check_state`, `checks_report`)
pub fn job_as_check(j: &Value) -> Value {
    let status = str_of(j, "status");
    let (st, conclusion) = match status.as_str() {
        "success" => ("completed", "success"),
        "failed" if truthy(&j["allow_failure"]) => ("completed", "neutral"),
        "failed" => ("completed", "failure"),
        "canceled" => ("completed", "cancelled"),
        "skipped" => ("completed", "skipped"),
        "manual" => ("completed", "action_required"),
        "running" => ("in_progress", ""),
        _ => ("queued", ""),
    };
    let name = match str_of(j, "stage") {
        s if s.is_empty() => str_of(j, "name"),
        s => format!("{s}: {}", str_of(j, "name")),
    };
    json!({
        "id": j["id"], "name": name, "status": st, "conclusion": if conclusion.is_empty() { Value::Null } else { json!(conclusion) },
        "started_at": j["started_at"], "completed_at": j["finished_at"], "html_url": j["web_url"],
        "output": { "title": if truthy(&j["failure_reason"]) { j["failure_reason"].clone() } else { Value::Null } },
    })
}

impl GitLab {
    pub fn new(server: &str, token: &str) -> Self {
        GitLab { server: server.trim_end_matches('/').to_string(), token: token.to_string(), client: reqwest::Client::new(), timeout_ms: crate::github::REQUEST_MS }
    }

    pub fn with_client(mut self, client: reqwest::Client) -> Self {
        self.client = client;
        self
    }

    fn id(path: &str) -> String {
        encode_uri_component(path)
    }

    async fn send(&self, method: &str, path: &str, body: Option<Value>) -> Result<(u16, String)> {
        if self.token.is_empty() {
            bail!("Für {} ist kein Token gespeichert. Das Konto unter «Git-Konten» neu verbinden.", self.server);
        }
        let m = reqwest::Method::from_bytes(method.as_bytes())?;
        let mut req = self
            .client
            .request(m, format!("{}/api/v4{path}", self.server))
            .timeout(Duration::from_millis(self.timeout_ms))
            .header("PRIVATE-TOKEN", &self.token)
            .header("User-Agent", "ASK-Desktop");
        if let Some(b) = &body {
            req = req.header("Content-Type", "application/json").body(serde_json::to_vec(b)?);
        }
        let res = match req.send().await {
            Ok(r) => r,
            Err(e) => return Err(net_error(&e, &self.server).map(|m| anyhow!(m)).unwrap_or_else(|| e.into())),
        };
        let status = res.status().as_u16();
        let text = res.text().await.unwrap_or_default();
        if status == 401 {
            bail!("GitLab lehnt das Token ab (abgelaufen, widerrufen oder ohne Rechte «api»). Das Konto unter «Git-Konten» neu verbinden.");
        }
        Ok((status, text))
    }

    /// Anfrage an die API; Fehler mit der Meldung von GitLab
    pub async fn request(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let (status, text) = self.send(method, path, body).await?;
        let data: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let msg = match &data["message"] {
                Value::String(s) => s.clone(),
                Value::Null => js_string(&data["error"]),
                other => other.to_string(),
            };
            let msg = if msg.is_empty() { take_chars(&text, 200) } else { msg };
            return Err(crate::github::ApiError { status, message: format!("GitLab: {}", if msg.is_empty() { format!("HTTP {status}") } else { msg }) }.into());
        }
        Ok(data)
    }

    pub async fn user(&self) -> Result<Value> {
        self.request("GET", "/user", None).await
    }

    pub async fn project(&self, path: &str) -> Result<Value> {
        match self.request("GET", &format!("/projects/{}", Self::id(path)), None).await {
            Err(e) if crate::github::status_of(&e) == Some(404) => bail!("Das Projekt {path} gibt es auf {} nicht, oder das Token hat keinen Zugriff darauf.", self.server),
            r => r,
        }
    }

    pub async fn create_project(&self, name: &str, privat: bool, beschreibung: &str) -> Result<Value> {
        self.request("POST", "/projects", Some(json!({ "name": name, "visibility": if privat { "private" } else { "internal" }, "description": beschreibung, "initialize_with_readme": false })))
            .await
    }

    pub async fn merge_requests(&self, path: &str) -> Result<Value> {
        let list = self.request("GET", &format!("/projects/{}/merge_requests?state=opened&per_page=30", Self::id(path)), None).await?;
        Ok(Value::Array(list.as_array().cloned().unwrap_or_default().iter().map(|m| json!({
            "number": m["iid"], "title": str_of(m, "title"), "url": str_of(m, "web_url"), "head": str_of(m, "source_branch"),
            "base": str_of(m, "target_branch"), "user": str_of(&m["author"], "username"), "draft": truthy(&m["draft"]) || truthy(&m["work_in_progress"]),
        })).collect()))
    }

    pub async fn create_merge_request(&self, path: &str, source: &str, target: &str, title: &str, body: &str) -> Result<Value> {
        if !valid_branch(target) {
            bail!("«{target}» geht nicht als Branch-Name.");
        }
        let mr = self.request("POST", &format!("/projects/{}/merge_requests", Self::id(path)),
            Some(json!({ "source_branch": source, "target_branch": target, "title": take_chars(title, 250), "description": take_chars(body, 20000) }))).await;
        let mr = match mr {
            Err(e) if crate::github::status_of(&e) == Some(409) => bail!("Für {source} gibt es schon einen offenen Merge Request."),
            r => r?,
        };
        Ok(json!({ "number": mr["iid"], "url": mr["web_url"], "head": source, "base": target }))
    }

    /// Jobs der neuesten Pipeline eines Branches, Commits oder Merge Requests (Zahl), als Check-Runs
    pub async fn checks(&self, path: &str, branch: &str, target: &str) -> Result<(String, Value)> {
        let target = target.trim();
        let number = target.trim_start_matches('!').trim_start_matches('#');
        let id = Self::id(path);
        let (label, query) = if target.is_empty() {
            (format!("Branch {branch}"), format!("ref={}", encode_uri_component(branch)))
        } else if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
            let mr = self.request("GET", &format!("/projects/{id}/merge_requests/{number}"), None).await?;
            let sha = str_of(&mr, "sha");
            (format!("Merge Request !{number} «{}» (Branch {})", str_of(&mr, "title"), str_of(&mr, "source_branch")), format!("sha={sha}"))
        } else if target.len() >= 7 && target.chars().all(|c| c.is_ascii_hexdigit()) {
            (target.to_string(), format!("sha={target}"))
        } else {
            (format!("Branch {target}"), format!("ref={}", encode_uri_component(target)))
        };
        let pipes = self.request("GET", &format!("/projects/{id}/pipelines?{query}&per_page=1&order_by=id&sort=desc"), None).await?;
        let Some(p) = pipes.as_array().and_then(|a| a.first()).cloned() else {
            return Ok((label, json!({ "check_runs": [] })));
        };
        let jobs = self.request("GET", &format!("/projects/{id}/pipelines/{}/jobs?per_page=100&include_retried=false", p["id"]), None).await?;
        let runs: Vec<Value> = jobs.as_array().cloned().unwrap_or_default().iter().map(job_as_check).collect();
        Ok((format!("{label}, Pipeline #{}", p["id"]), json!({ "check_runs": runs })))
    }

    pub async fn job_log(&self, path: &str, id: u64, lines: usize) -> Result<String> {
        let (status, text) = self.send("GET", &format!("/projects/{}/jobs/{id}/trace", Self::id(path)), None).await?;
        if !(200..300).contains(&status) {
            bail!("GitLab: Log nicht lesbar (HTTP {status})");
        }
        Ok(log_tail(&text, lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::test_http::*;
    use std::sync::Arc;

    #[test]
    fn projektpfade() {
        let s = "https://gitlab.example.org";
        assert_eq!(parse_project("gruppe/projekt", s).unwrap(), "gruppe/projekt");
        assert_eq!(parse_project("https://gitlab.example.org/klasse/team/webauftritt.git", s).unwrap(), "klasse/team/webauftritt");
        assert_eq!(parse_project("https://gitlab.example.org/klasse/web/-/merge_requests/3", s).unwrap(), "klasse/web");
        assert_eq!(parse_project("https://gitlab.example.org:8443/gitlab/a/b", "https://gitlab.example.org:8443/gitlab").unwrap(), "a/b");
        for bad in ["projekt", "a/../b", "https://anders.example.com/a/b", "a b/c"] {
            assert!(parse_project(bad, s).is_err(), "{bad}");
        }
    }

    #[test]
    fn jobs_wie_check_runs() {
        let c = job_as_check(&json!({ "id": 5, "name": "test", "stage": "test", "status": "failed", "failure_reason": "script_failure", "web_url": "https://gitlab.example.org/j/5" }));
        assert_eq!((c["status"].as_str(), c["conclusion"].as_str(), c["name"].as_str()), (Some("completed"), Some("failure"), Some("test: test")));
        assert!(crate::github::check_state(&c).1);
        let c = job_as_check(&json!({ "id": 6, "name": "lint", "status": "failed", "allow_failure": true }));
        assert!(!crate::github::check_state(&c).1, "erlaubtes Scheitern ist nicht rot");
        assert_eq!(job_as_check(&json!({ "status": "running" }))["status"], "in_progress");
    }

    #[tokio::test]
    async fn merge_requests_pipelines_und_projekt() {
        let handler: Handler = Arc::new(|req: Req| {
            if req.headers.get("private-token").map(String::as_str) != Some("glpat-test-token") {
                return Reply::Json(401, "{}".into());
            }
            match (req.method.as_str(), req.path.as_str()) {
                ("GET", "/api/v4/user") => Reply::Json(200, json!({ "username": "lea", "name": "Lea Muster", "email": "lea@example.org" }).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb") => Reply::Json(200, json!({ "path_with_namespace": "klasse/web", "default_branch": "main" }).to_string()),
                ("GET", "/api/v4/projects/klasse%2Ffehlt") => Reply::Json(404, json!({ "message": "404 Project Not Found" }).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb/merge_requests?state=opened&per_page=30") => Reply::Json(200, json!([{ "iid": 3, "title": "Startseite", "web_url": "https://gitlab.example.org/klasse/web/-/merge_requests/3", "source_branch": "ask/start", "target_branch": "main", "author": { "username": "lea" } }]).to_string()),
                ("POST", "/api/v4/projects/klasse%2Fweb/merge_requests") => {
                    let b: Value = serde_json::from_slice(&req.body).unwrap();
                    assert_eq!((b["source_branch"].as_str(), b["target_branch"].as_str()), (Some("ask/start"), Some("main")));
                    Reply::Json(201, json!({ "iid": 4, "web_url": "https://gitlab.example.org/klasse/web/-/merge_requests/4" }).to_string())
                }
                ("GET", "/api/v4/projects/klasse%2Fweb/merge_requests/4") => Reply::Json(200, json!({ "sha": "abc1234", "title": "Startseite", "source_branch": "ask/start" }).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb/pipelines?sha=abc1234&per_page=1&order_by=id&sort=desc") => Reply::Json(200, json!([{ "id": 77 }]).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb/pipelines?ref=main&per_page=1&order_by=id&sort=desc") => Reply::Json(200, json!([]).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb/pipelines/77/jobs?per_page=100&include_retried=false") => Reply::Json(200, json!([
                    { "id": 1, "name": "lint", "stage": "test", "status": "success", "started_at": "2026-12-02T10:00:00Z", "finished_at": "2026-12-02T10:00:40Z" },
                    { "id": 2, "name": "unit", "stage": "test", "status": "failed" },
                    { "id": 3, "name": "deploy", "stage": "deploy", "status": "created" },
                ]).to_string()),
                ("GET", "/api/v4/projects/klasse%2Fweb/jobs/2/trace") => Reply::Json(200, "Zeile 1\nFehler: Test rot\n".into()),
                ("POST", "/api/v4/projects") => Reply::Json(201, json!({ "path_with_namespace": "lea/neu", "http_url_to_repo": "https://gitlab.example.org/lea/neu.git", "default_branch": null }).to_string()),
                _ => Reply::Json(404, json!({ "message": "404 Not Found" }).to_string()),
            }
        });
        let (base, _task) = serve(handler).await;
        let gl = GitLab::new(&base, "glpat-test-token").with_client(reqwest::Client::builder().no_proxy().build().unwrap());
        assert_eq!(gl.user().await.unwrap()["username"], "lea");
        assert_eq!(gl.project("klasse/web").await.unwrap()["default_branch"], "main");
        assert!(gl.project("klasse/fehlt").await.unwrap_err().to_string().contains("gibt es auf"));
        let mrs = gl.merge_requests("klasse/web").await.unwrap();
        assert_eq!((mrs[0]["number"].as_u64(), mrs[0]["head"].as_str()), (Some(3), Some("ask/start")));
        let mr = gl.create_merge_request("klasse/web", "ask/start", "main", "Startseite", "").await.unwrap();
        assert_eq!(mr["number"], 4);
        let (label, runs) = gl.checks("klasse/web", "main", "!4").await.unwrap();
        assert!(label.contains("!4") && label.contains("#77"), "{label}");
        assert_eq!(crate::github::checks_report(&runs).1, "1 grün · 1 rot · 1 läuft");
        let (_, empty) = gl.checks("klasse/web", "main", "").await.unwrap();
        assert_eq!(crate::github::checks_report(&empty).1, "keine Prüfungen");
        assert_eq!(gl.job_log("klasse/web", 2, 1).await.unwrap(), "Fehler: Test rot");
        assert_eq!(gl.create_project("neu", true, "").await.unwrap()["path_with_namespace"], "lea/neu");
        // Falsches Token
        let bad = GitLab::new(&base, "falsch").with_client(reqwest::Client::builder().no_proxy().build().unwrap());
        assert!(bad.user().await.unwrap_err().to_string().contains("lehnt das Token ab"));
    }
}
