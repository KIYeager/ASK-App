//! Geteilte Ordner von ASK (ENTSCHEIDE E118): Ordner, die andere in Open WebUI mit einem teilen (oder man selbst mit
//! anderen), stehen in der App unter «Geteilt», wie in der Seitenleiste von Open WebUI: Ordner mit Unterordnern, darin
//! die Chats aller, die dort schreiben. Chats liest die App nur; Weiterschreiben geht im Browser bei ASK. Wer im Ordner
//! schreiben darf (`permission: write`), legt in der App auch Unterordner an und benennt Ordner um (E119); löschen
//! darf nur, wem der Ordner gehört (im Browser).
//!
//! - `GET /api/v1/folders/shared`: geteilte Ordner samt Unterordnern (`parent_id`), Besitzer und Recht
//! - `GET /api/v1/folders/{id}/shared/chats`: Chats eines Ordners (die 60 neuesten), mit Besitzer
//! - `GET /api/v1/chats/{id}`: ein Chat; Open WebUI gibt ihn auch heraus, wenn er in einem geteilten Ordner liegt
//! - `POST /api/v1/folders/` mit `parent_id`, `POST /api/v1/folders/{id}/update`: Unterordner anlegen, umbenennen
//!
//! Kennt ASK das Teilen von Ordnern nicht (ältere Fassung: 404 oder 405), ist die Liste einfach leer.

use crate::askapi::{AskSession, RequestOptions};
use crate::util::{js_string, str_of, take_chars, truthy};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::sync::Arc;

/// Text einer Nachricht für die Anzeige höchstens so lang
const MAX_TEXT: usize = 60_000;
/// So viele Nachrichten eines Chats zeigt die App höchstens (die neuesten)
const MAX_MESSAGES: usize = 400;

fn enc(s: &str) -> String {
    crate::github::encode_uri_component(s)
}

/// Ein geteilter Ordner für die Seitenleiste
pub fn map_folder(f: &Value, me: &str) -> Value {
    let parent = str_of(f, "parent_id");
    json!({ "id": str_of(f, "id"), "name": if truthy(&f["name"]) { str_of(f, "name") } else { "Ordner".into() },
        "parent": parent, "owner": str_of(f, "user_id"), "ownerName": str_of(f, "owner_name"),
        "mine": !me.is_empty() && str_of(f, "user_id") == me,
        "write": str_of(f, "permission") == "write" })
}

/// Ordner sortiert: Eltern vor Kindern, gleiche Ebene nach Name. Ein Ordner, dessen Elternordner nicht geteilt ist,
/// steht oben (wie in Open WebUI).
pub fn order_folders(mut list: Vec<Value>) -> Vec<Value> {
    let ids: std::collections::HashSet<String> = list.iter().map(|f| str_of(f, "id")).collect();
    for f in list.iter_mut() {
        if !ids.contains(&str_of(f, "parent")) {
            f["parent"] = json!("");
        }
    }
    list.sort_by_key(|f| str_of(f, "name").to_lowercase());
    list
}

/// Zeit von Open WebUI (Sekunden oder Nanosekunden) in Millisekunden
fn ms(v: &Value) -> i64 {
    crate::groups::ms(v)
}

/// Ein Chat im geteilten Ordner
pub fn map_chat(c: &Value, me: &str) -> Value {
    let owner = str_of(c, "user_id");
    let who: Vec<Value> = c["participants"].as_array().map(|a| a.iter().filter_map(|p| p.get("name").filter(|n| truthy(n)).cloned()).take(6).collect()).unwrap_or_default();
    json!({ "id": str_of(c, "id"), "title": if truthy(&c["title"]) { str_of(c, "title") } else { "Neuer Chat".into() },
        "updated": ms(&c["updated_at"]), "owner": owner, "ownerName": str_of(c, "owner_name"),
        "mine": !me.is_empty() && owner == me, "names": who })
}

/// Nachrichten eines Chats aus ASK zum Lesen: der gültige Zweig, ohne Blöcke für Werkzeuge und Gedanken
pub fn chat_messages(chat: &Value) -> Vec<Value> {
    let path = crate::chatsync::branch(chat);
    let skip = path.len().saturating_sub(MAX_MESSAGES);
    path.iter().skip(skip).filter_map(|m| {
        let role = str_of(m, "role");
        if role != "user" && role != "assistant" {
            return None;
        }
        let text = crate::chatsync::said(m);
        let files = m["files"].as_array().map(|a| a.len()).unwrap_or(0);
        if text.trim().is_empty() && files == 0 {
            return None;
        }
        let name = if role == "user" { str_of(&m["user"], "name") } else if truthy(&m["modelName"]) { str_of(m, "modelName") } else { str_of(m, "model") };
        Some(json!({ "id": str_of(m, "id"), "role": role, "text": take_chars(&text, MAX_TEXT), "name": name,
            "time": ms(&m["timestamp"]), "files": files }))
    }).collect()
}

/// Name eines Ordners: getrimmt, nicht leer, höchstens 120 Zeichen, ohne Zeilenumbruch
fn clean_name(name: &str) -> Result<String> {
    let n = name.split(['\n', '\r']).next().unwrap_or("").trim();
    if n.is_empty() {
        bail!("Der Ordner braucht einen Namen.");
    }
    Ok(take_chars(n, 120))
}

pub struct Shared {
    ask: Arc<AskSession>,
}

impl Shared {
    pub fn new(ask: Arc<AskSession>) -> Shared {
        Shared { ask }
    }

    /// Ok(None): ASK kennt diese Schnittstelle nicht
    async fn get(&self, path: &str) -> Result<Option<Value>> {
        let res = self.ask.request(path, RequestOptions::default()).await?;
        let status = res.status().as_u16();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        match status {
            200..=299 => Ok(Some(v)),
            404 | 405 => Ok(None),
            401 | 403 => bail!("ASK erlaubt das für dein Konto nicht (Ordner sind ausgeschaltet oder dir fehlt das Recht)."),
            _ => bail!("ASK antwortet mit HTTP {status}: {}", take_chars(&str_of(&v, "detail"), 200)),
        }
    }

    async fn post(&self, path: &str, body: Value) -> Result<Value> {
        let res = self.ask.request(path, RequestOptions::post(body.to_string())).await?;
        let status = res.status().as_u16();
        let v: Value = res.json().await.unwrap_or(Value::Null);
        let detail = str_of(&v, "detail");
        match status {
            200..=299 => Ok(v),
            401 | 403 | 404 => bail!("In diesem Ordner darfst du nur lesen. Schreibrechte vergibt, wem der Ordner gehört."),
            400 if detail.to_lowercase().contains("already exists") => bail!("Dort gibt es schon einen Ordner mit diesem Namen."),
            _ => bail!("ASK antwortet mit HTTP {status}: {}", take_chars(&detail, 200)),
        }
    }

    /// Unterordner in einem geteilten Ordner anlegen (braucht Schreibrecht; er gehört dann wie bei Open WebUI der
    /// Person, der der Ordner gehört)
    pub async fn create_folder(&self, parent: &str, name: &str, me: &str) -> Result<Value> {
        let name = clean_name(name)?;
        let v = self.post("/api/v1/folders/", json!({ "name": name, "parent_id": parent })).await?;
        if str_of(&v, "id").is_empty() {
            bail!("ASK hat den Ordner nicht angelegt.");
        }
        let mut f = map_folder(&v, me);
        // Die Antwort nennt kein Recht: Wer anlegen durfte, darf auch darin schreiben
        f["write"] = json!(true);
        Ok(f)
    }

    /// Geteilten Ordner umbenennen (braucht Schreibrecht)
    pub async fn rename_folder(&self, id: &str, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.post(&format!("/api/v1/folders/{}/update", enc(id)), json!({ "name": name })).await?;
        Ok(())
    }

    pub async fn me(&self) -> String {
        self.get("/api/v1/auths/").await.ok().flatten().map(|v| str_of(&v, "id")).unwrap_or_default()
    }

    /// Geteilte Ordner (leer, wenn ASK das Teilen nicht kennt)
    pub async fn folders(&self, me: &str) -> Result<Vec<Value>> {
        let Some(v) = self.get("/api/v1/folders/shared").await? else { return Ok(Vec::new()) };
        Ok(order_folders(v.as_array().map(|a| a.iter().map(|f| map_folder(f, me)).filter(|f| !str_of(f, "id").is_empty()).collect()).unwrap_or_default()))
    }

    /// Chats eines geteilten Ordners, die neuesten zuerst
    pub async fn chats(&self, folder: &str, me: &str) -> Result<Vec<Value>> {
        let Some(v) = self.get(&format!("/api/v1/folders/{}/shared/chats", enc(folder))).await? else { return Ok(Vec::new()) };
        let list = if v.is_array() { v } else { v["chats"].clone() };
        let mut out: Vec<Value> = list.as_array().map(|a| a.iter().map(|c| map_chat(c, me)).filter(|c| !str_of(c, "id").is_empty()).collect()).unwrap_or_default();
        out.sort_by_key(|c| -c["updated"].as_i64().unwrap_or(0));
        Ok(out)
    }

    /// Ein Chat zum Lesen: Titel, Nachrichten, ob man im Browser weiterschreiben darf
    pub async fn chat(&self, id: &str) -> Result<Value> {
        let Some(v) = self.get(&format!("/api/v1/chats/{}", enc(id))).await? else { bail!("Diesen Chat gibt es in ASK nicht mehr.") };
        let chat = v.get("chat").cloned().unwrap_or(Value::Null);
        let title = if truthy(&v["title"]) { str_of(&v, "title") } else { js_string(&chat["title"]) };
        Ok(json!({ "id": id, "title": if title.is_empty() { "Chat".into() } else { title },
            "messages": chat_messages(&chat), "write": v["write_access"].as_bool().unwrap_or(false),
            "updated": ms(&v["updated_at"]), "url": format!("{}/c/{}", self.ask.base(), enc(id)) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::askapi::test_http::{serve, Req, Resp};

    #[test]
    fn ordner_und_chats_fuer_die_anzeige() {
        let f = map_folder(&json!({ "id": "f2", "name": "Governance", "parent_id": "f1", "user_id": "u1", "owner_name": "Lea", "permission": "read" }), "u2");
        assert_eq!(f, json!({ "id": "f2", "name": "Governance", "parent": "f1", "owner": "u1", "ownerName": "Lea", "mine": false, "write": false }));
        // Elternordner nicht geteilt: steht oben
        let list = order_folders(vec![json!({ "id": "b", "name": "b", "parent": "fremd" }), json!({ "id": "a", "name": "A", "parent": "" }), json!({ "id": "c", "name": "c", "parent": "a" })]);
        assert_eq!(list.iter().map(|f| format!("{}<{}", str_of(f, "id"), str_of(f, "parent"))).collect::<Vec<_>>(), vec!["a<", "b<", "c<a"]);
        let c = map_chat(&json!({ "id": "c1", "title": "", "updated_at": 1_700_000_000, "user_id": "u2", "owner_name": "Ich", "participants": [{ "name": "Ich" }, { "name": null }] }), "u2");
        assert_eq!(c["title"], "Neuer Chat");
        assert_eq!(c["updated"], 1_700_000_000_000i64);
        assert_eq!(c["mine"], true);
        assert_eq!(c["names"], json!(["Ich"]));
    }

    #[test]
    fn nachrichten_nur_der_gueltige_zweig_ohne_werkzeuge() {
        let chat = json!({ "history": { "currentId": "a2", "messages": {
            "u1": { "id": "u1", "role": "user", "content": "Hallo", "user": { "id": "x", "name": "Lea" }, "timestamp": 1_700_000_000 },
            "a1": { "id": "a1", "parentId": "u1", "role": "assistant", "content": "alte Antwort" },
            "a2": { "id": "a2", "parentId": "u1", "role": "assistant", "model": "qwen", "content": "<details type=\"tool_calls\">x</details>Neue Antwort\n\n```mermaid\nflowchart TD\n A-->B\n```" },
        } } });
        let m = chat_messages(&chat);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0]["role"].as_str(), m[0]["name"].as_str(), m[0]["time"].as_i64()), (Some("user"), Some("Lea"), Some(1_700_000_000_000)));
        assert!(m[1]["text"].as_str().unwrap().starts_with("Neue Antwort"), "{}", m[1]["text"]);
        assert_eq!(m[1]["name"], "qwen");
    }

    #[tokio::test]
    async fn liest_ordner_chats_und_chat_aus_ask() {
        let server = serve(|req: &Req| match req.path.as_str() {
            "/api/v1/auths/" => Resp::json(200, &json!({ "id": "u2" })),
            "/api/v1/folders/shared" => Resp::json(200, &json!([
                { "id": "f1", "name": "Kernteam KI", "parent_id": null, "user_id": "u1", "owner_name": "Lea", "permission": "write" },
                { "id": "f2", "name": "APP ASK", "parent_id": "f1", "user_id": "u1", "owner_name": "Lea", "permission": "write" },
            ])),
            "/api/v1/folders/f2/shared/chats" => Resp::json(200, &json!({ "folder_permission": "write", "chats": [
                { "id": "c1", "title": "Alt", "updated_at": 1, "user_id": "u1", "owner_name": "Lea", "readonly": true },
                { "id": "c2", "title": "Projektantrag", "updated_at": 5, "user_id": "u2", "owner_name": "Ich", "readonly": false },
            ] })),
            "/api/v1/chats/c2" => Resp::json(200, &json!({ "id": "c2", "title": "Projektantrag", "updated_at": 5, "write_access": true,
                "chat": { "history": { "currentId": "m1", "messages": { "m1": { "id": "m1", "role": "user", "content": "Antrag schreiben" } } } } })),
            "/api/v1/folders/" if req.method == "POST" && req.json()["parent_id"] == "f1" => match req.json()["name"].as_str() {
                Some("APP ASK") => Resp::json(400, &json!({ "detail": "Folder already exists" })),
                Some(n) => Resp::json(200, &json!({ "id": "f9", "name": n, "parent_id": "f1", "user_id": "u1" })),
                None => Resp::json(422, &json!({})),
            },
            "/api/v1/folders/" if req.method == "POST" => Resp::json(403, &json!({ "detail": "Access prohibited" })),
            "/api/v1/folders/f2/update" => Resp::json(200, &json!({ "id": "f2", "name": req.json()["name"] })),
            _ => Resp::json(404, &json!({ "detail": "Not Found" })),
        }).await;
        let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
        ask.set_base(&server.url);
        ask.set_token("tok");
        let s = Shared::new(ask.clone());
        let me = s.me().await;
        assert_eq!(me, "u2");
        let folders = s.folders(&me).await.unwrap();
        assert_eq!(folders.iter().map(|f| str_of(f, "name")).collect::<Vec<_>>(), vec!["APP ASK", "Kernteam KI"]);
        assert_eq!(folders[0]["parent"], "f1");
        let chats = s.chats("f2", &me).await.unwrap();
        assert_eq!(chats.iter().map(|c| str_of(c, "id")).collect::<Vec<_>>(), vec!["c2", "c1"], "neueste zuerst");
        let c = s.chat("c2").await.unwrap();
        assert_eq!(c["messages"][0]["text"], "Antrag schreiben");
        assert_eq!(c["write"], true);
        assert_eq!(c["url"], format!("{}/c/c2", server.url));
        // Ältere Fassung von ASK ohne geteilte Ordner: leer, kein Fehler
        assert!(s.chats("unbekannt", &me).await.unwrap().is_empty());
        assert!(s.chat("weg").await.is_err());
        // Mit Schreibrecht: Unterordner anlegen und umbenennen; ohne Recht und bei gleichem Namen eine klare Meldung
        let f = s.create_folder("f1", "  Protokolle\nzweite Zeile", &me).await.unwrap();
        assert_eq!((f["id"].as_str(), f["name"].as_str(), f["parent"].as_str(), f["write"].as_bool()), (Some("f9"), Some("Protokolle"), Some("f1"), Some(true)));
        assert!(s.create_folder("f1", "APP ASK", &me).await.unwrap_err().to_string().contains("schon einen Ordner"));
        assert!(s.create_folder("f3", "X", &me).await.unwrap_err().to_string().contains("nur lesen"));
        assert!(s.create_folder("f1", "   ", &me).await.unwrap_err().to_string().contains("Namen"));
        s.rename_folder("f2", "App ASK").await.unwrap();
        assert!(s.rename_folder("f3", "Neu").await.unwrap_err().to_string().contains("nur lesen"));
    }

    #[tokio::test]
    async fn ask_ohne_geteilte_ordner_gibt_eine_leere_liste() {
        let server = serve(|_req: &Req| Resp::json(404, &json!({ "detail": "Not Found" }))).await;
        let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
        ask.set_base(&server.url);
        ask.set_token("tok");
        assert!(Shared::new(ask).folders("").await.unwrap().is_empty());
    }
}
