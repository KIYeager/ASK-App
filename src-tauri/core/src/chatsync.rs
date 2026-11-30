//! Chats über ASK abgleichen (ENTSCHEIDE E91): Jeder Chat der App liegt auch als Chat in ASK (Open WebUI), damit er
//! auf allen Geräten derselbe ist, im Browser, am Handy und auf einem anderen Laptop. Chats ohne Projekt liegen in
//! ASK in der normalen Chatliste, Chats eines Projekts in einem Ordner mit dem Namen des Projekts. Umgekehrt holt
//! die App Chats aus ASK: aus der Chatliste in «Chats», aus dem Ordner eines Projekts in dieses Projekt.
//!
//! Was in ASK steht:
//! - `history`: Eingaben und Antworten, wie ASK sie zeigt. Arbeitsschritte der App stehen als zugeklappte Blöcke
//!   `<details type="tool_calls">` in der Antwort. Nachrichten der App haben Kennungen `ad-<Nummer>`: die Stelle im
//!   Verlauf der App, an der der Block beginnt.
//! - `askDesktop`: der ganze Verlauf der App (`transcript`), damit ein anderer Laptop den Chat vollständig bekommt.
//!
//! Was die App lokal behält: die Datei des Chats wie bisher (Kopie, auch ohne Verbindung lesbar) und pro Ordner
//! `.ask/chats/.abgleich` mit der Zuordnung «Chat der App ↔ Chat in ASK» und dem Stand beim letzten Abgleich. Die
//! Zuordnung steht bewusst nicht in der Chat-Datei: Die offene Arbeitsschleife schreibt diese laufend neu.
//!
//! Ablauf eines Abgleichs (`sync_once`): gelöschte Chats in ASK löschen, Chats aus ASK holen, die dort neuer sind,
//! dann alle lokal geänderten Chats hochladen. Was im Browser dazugekommen ist (Nachrichten ohne `ad-`), hängt die App
//! an ihren Verlauf an. Haben App und ein anderes Gerät denselben Chat gleichzeitig geändert, bleibt der eigene Stand,
//! und die Fassung des anderen Geräts kommt als eigener Chat «… (anderes Gerät)» dazu. Nichts geht verloren.

use crate::askapi::{AskSession, RequestOptions};
use crate::util::{js_string, now_ms, str_of, take_chars, truthy};
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Abstand zwischen zwei Abgleichen ohne Anlass
const PERIOD: Duration = Duration::from_secs(60);
/// Nach einer Änderung kurz warten, damit mehrere Speicherungen ein Abgleich werden
const SETTLE: Duration = Duration::from_secs(3);
/// So viele Seiten der Chatliste von ASK höchstens (ASK liefert 60 pro Seite, in Ordnern 10)
const MAX_PAGES: usize = 10;
/// Ergebnisse von Werkzeugen im Verlauf für andere Geräte höchstens so lang
const MAX_TOOL_TEXT: usize = 4000;
/// Ist der ganze Verlauf grösser, werden Ergebnisse stärker gekürzt
const MAX_TRANSCRIPT_BYTES: usize = 3_000_000;
/// Präfix der Nachrichten der App in ASK
const AD: &str = "ad-";
const SYNC_FILE: &str = ".abgleich"; // ohne .json: andere Teile lesen alle *.json als Chats

/// Ein Ort mit Chats: Chats ohne Projekt (name None) oder ein Projekt
#[derive(Clone, Debug)]
pub struct Scope {
    pub folder: String,
    /// Name des Projekts = Name des Ordners in ASK; None: Chats ohne Projekt
    pub project: Option<String>,
}

/// Arbeitet gerade ein Auftrag in diesem Chat? (Ordner, Chat)
pub type BusyFn = dyn Fn(&str, &str) -> bool + Send + Sync;
/// Chat neu laden (Ordner, Chat)
pub type ReloadFn = dyn Fn(&str, &str) + Send + Sync;

/// Was die App dem Abgleich sagt
pub struct Hooks {
    /// Alle Orte mit Chats (Chats ohne Projekt und die Projekte, deren Ordner es gibt)
    pub scopes: Arc<dyn Fn() -> Vec<Scope> + Send + Sync>,
    /// Arbeitet gerade ein Auftrag in diesem Chat? (folder, id)
    pub busy: Arc<BusyFn>,
    /// Ein Chat hat sich durch den Abgleich geändert: offene Ansicht neu laden (folder, id)
    pub reload: Arc<ReloadFn>,
    /// Liste der Chats hat sich geändert
    pub changed: Arc<dyn Fn() + Send + Sync>,
}

/// Zuordnung eines Chats der App zu ASK
#[derive(Clone, Debug, Default, PartialEq)]
struct Link {
    remote: String,
    /// `updated_at` des Chats in ASK beim letzten Abgleich (Sekunden)
    remote_at: i64,
    /// `updated` des Chats der App beim letzten Abgleich (ms)
    local_at: i64,
}

fn chat_dir(folder: &str) -> PathBuf {
    Path::new(folder).join(".ask").join("chats")
}

fn read_links(folder: &str) -> HashMap<String, Link> {
    let v: Value = std::fs::read_to_string(chat_dir(folder).join(SYNC_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    v.as_object().map(|o| o.iter().map(|(k, l)| (k.clone(), Link {
        remote: str_of(l, "id"),
        remote_at: l["remote"].as_i64().unwrap_or(0),
        local_at: l["local"].as_i64().unwrap_or(0),
    })).filter(|(_, l)| !l.remote.is_empty()).collect()).unwrap_or_default()
}

fn write_links(folder: &str, links: &HashMap<String, Link>) {
    let mut o = Map::new();
    for (k, l) in links {
        o.insert(k.clone(), json!({ "id": l.remote, "remote": l.remote_at, "local": l.local_at }));
    }
    let dir = chat_dir(folder);
    if std::fs::create_dir_all(&dir).is_ok() {
        let tmp = dir.join(format!("{SYNC_FILE}.tmp"));
        if std::fs::write(&tmp, Value::Object(o).to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(SYNC_FILE));
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn new_id() -> String {
    format!("{}-{}", chrono::Utc::now().format("%Y%m%d%H%M%S"), hex::encode(rand::random::<[u8; 3]>()))
}

fn read_chat(folder: &str, id: &str) -> Option<Value> {
    let c: Value = serde_json::from_str(&std::fs::read_to_string(chat_dir(folder).join(format!("{id}.json"))).ok()?).ok()?;
    c["messages"].is_array().then_some(c)
}

fn write_chat(folder: &str, chat: &Value) -> bool {
    let id = str_of(chat, "id");
    let dir = chat_dir(folder);
    if !valid_id(&id) || std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let (file, tmp) = (dir.join(format!("{id}.json")), dir.join(format!("{id}.json.tmp")));
    std::fs::write(&tmp, chat.to_string()).is_ok() && std::fs::rename(&tmp, &file).is_ok()
}

fn local_chats(folder: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(chat_dir(folder)) else { return Vec::new() };
    entries.flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter_map(|n| n.strip_suffix(".json").map(str::to_string))
        .filter(|n| valid_id(n))
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "&#10;")
}

/// Text einer Nachricht der App (Inhalt kann Text oder eine Liste von Teilen sein)
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|p| p.get("text").map(js_string)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Verlauf für andere Geräte: Ergebnisse von Werkzeugen gekürzt, damit der Chat in ASK nicht riesig wird
fn transcript_for_remote(messages: &[Value]) -> Vec<Value> {
    let clip_all = |max: usize| -> Vec<Value> {
        messages.iter().map(|m| {
            let mut m = m.clone();
            if m["role"] == "tool" {
                for k in ["content", "display"] {
                    if let Some(Value::String(s)) = m.get(k) {
                        if s.chars().count() > max {
                            m[k] = json!(format!("{} …[gekürzt]", take_chars(s, max)));
                        }
                    }
                }
            }
            m
        }).collect()
    };
    let list = clip_all(MAX_TOOL_TEXT);
    if serde_json::to_vec(&list).map(|b| b.len()).unwrap_or(0) > MAX_TRANSCRIPT_BYTES { clip_all(300) } else { list }
}

/// Verlauf in ASK aus dem Verlauf der App: Eingaben als Nachrichten der Person, alles danach bis zur nächsten Eingabe
/// als eine Antwort mit den Arbeitsschritten als zugeklappte Blöcke.
pub fn history_of(messages: &[Value], model: &str) -> (Map<String, Value>, String) {
    let (map, current, _) = history_blocks(messages, model);
    (map, current)
}

/// Wie `history_of`, dazu die Blöcke (Beginn im Verlauf der App, Kennung in ASK). Nachrichten, die aus ASK kamen
/// (`askId`), behalten ihre Kennung, sonst zeigte der Browser sie doppelt.
fn history_blocks(messages: &[Value], model: &str) -> (Map<String, Value>, String, Vec<(usize, String)>) {
    struct Block { id: String, start: usize, role: &'static str, content: String, time: i64 }
    let block_id = |m: &Value, i: usize| m.get("askId").map(js_string).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{AD}{i}"));
    let mut blocks: Vec<Block> = Vec::new();
    let results: HashMap<String, &Value> = messages.iter().filter(|m| m["role"] == "tool").map(|m| (str_of(m, "tool_call_id"), m)).collect();
    for (i, m) in messages.iter().enumerate() {
        let role = m["role"].as_str().unwrap_or("");
        let time = m["time"].as_i64().unwrap_or(0) / 1000;
        if role == "user" && !truthy(&m["auto"]) {
            blocks.push(Block { id: block_id(m, i), start: i, role: "user", content: text_of(&m["content"]), time });
            continue;
        }
        if role != "assistant" {
            continue; // Ergebnisse stehen beim Aufruf; Hinweise, Nebenfragen und Ansichten nicht in ASK
        }
        if blocks.last().is_none_or(|b| b.role != "assistant") {
            blocks.push(Block { id: block_id(m, i), start: i, role: "assistant", content: String::new(), time });
        }
        let b = blocks.last_mut().expect("Block");
        for c in m["tool_calls"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let id = str_of(c, "id");
            let r = results.get(&id).map(|r| { let d = text_of(&r["display"]); if d.is_empty() { text_of(&r["content"]) } else { d } }).unwrap_or_default();
            b.content.push_str(&format!("<details type=\"tool_calls\" done=\"true\" id=\"{}\" name=\"{}\" arguments=\"{}\" result=\"{}\">\n<summary>Arbeitsschritt in ASK Desktop</summary>\n</details>\n",
                esc(&id), esc(&js_string(&c["function"]["name"])), esc(&js_string(&c["function"]["arguments"])), esc(&serde_json::to_string(&take_chars(&r, 1500)).unwrap_or_default())));
        }
        let text = text_of(&m["content"]);
        if !text.trim().is_empty() {
            if !b.content.is_empty() && !b.content.ends_with('\n') {
                b.content.push('\n');
            }
            b.content.push_str(text.trim());
            b.content.push('\n');
        }
        b.time = time.max(b.time);
    }
    let mut map = Map::new();
    let mut parent: Option<String> = None;
    for (k, b) in blocks.iter().enumerate() {
        let children: Vec<String> = blocks.get(k + 1).map(|n| vec![n.id.clone()]).unwrap_or_default();
        let mut m = json!({ "id": b.id, "parentId": parent, "childrenIds": children, "role": b.role, "content": b.content.trim_end(), "timestamp": b.time });
        if b.role == "user" {
            m["models"] = json!([model]);
        } else {
            m["model"] = json!(model);
            m["done"] = json!(true);
        }
        map.insert(b.id.clone(), m);
        parent = Some(b.id.clone());
    }
    (map, parent.unwrap_or_default(), blocks.iter().map(|b| (b.start, b.id.clone())).collect())
}

/// Zweig des Verlaufs in ASK, der gerade gilt (von der ersten Nachricht bis `currentId`)
fn branch(chat: &Value) -> Vec<Value> {
    let messages = chat.pointer("/history/messages").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut current = chat.pointer("/history/currentId").map(js_string).unwrap_or_default();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    while let Some(m) = messages.get(&current) {
        if !seen.insert(current.clone()) {
            break;
        }
        out.push(m.clone());
        current = m.get("parentId").map(js_string).unwrap_or_default();
    }
    out.reverse();
    out
}

/// Antworttext einer Nachricht aus ASK ohne Blöcke für Werkzeuge und Gedanken
fn said(m: &Value) -> String {
    let from_output: Vec<String> = m.get("output").and_then(Value::as_array).map(|a| a.iter()
        .filter(|i| i.get("type").and_then(Value::as_str) == Some("message"))
        .map(|i| text_of(i.get("content").unwrap_or(&Value::Null)))
        .collect()).unwrap_or_default();
    let text = if from_output.iter().any(|t| !t.trim().is_empty()) { from_output.join("\n") } else { js_string(m.get("content").unwrap_or(&Value::Null)) };
    regex::Regex::new(r#"(?s)<details\s+type="(tool_calls|reasoning|code_interpreter)"[^>]*>.*?</details>"#).expect("regex").replace_all(&text, "").trim().to_string()
}

/// Verlauf der App aus einem Chat in ASK, in zwei Teilen: der gespeicherte Verlauf der App (`askDesktop.transcript`)
/// bis zum Ende ihres letzten Blocks im gültigen Zweig, und was danach im Browser dazugekommen ist
pub fn split_remote(chat: &Value) -> (Vec<Value>, Vec<Value>) {
    let base: Vec<Value> = chat.pointer("/askDesktop/transcript").and_then(Value::as_array).cloned().unwrap_or_default();
    let path = branch(chat);
    // Blöcke der App: aus askDesktop.blocks, sonst aus den Kennungen ad-<Nummer>
    let blocks: HashMap<String, usize> = match chat.pointer("/askDesktop/blocks").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(|b| Some((js_string(b.get(1)?), b.get(0)?.as_u64()? as usize))).collect(),
        None => chat.pointer("/history/messages").and_then(Value::as_object).map(|o| o.keys()
            .filter_map(|k| Some((k.clone(), k.strip_prefix(AD)?.parse().ok()?))).collect()).unwrap_or_default(),
    };
    let last_app = path.iter().rposition(|m| blocks.contains_key(&js_string(&m["id"])));
    let keep = match last_app {
        None => 0,
        Some(p) => {
            let start = blocks[&js_string(&path[p]["id"])];
            blocks.values().copied().filter(|s| *s > start).min().unwrap_or(base.len()).min(base.len())
        }
    };
    let mut extras = Vec::new();
    for m in path.iter().skip(last_app.map(|p| p + 1).unwrap_or(0)) {
        let time = m["timestamp"].as_i64().unwrap_or(0) * 1000;
        match m["role"].as_str() {
            Some("user") => extras.push(json!({ "role": "user", "content": js_string(&m["content"]), "time": time, "fromAsk": true, "askId": m["id"] })),
            Some("assistant") => {
                let text = said(m);
                if !text.is_empty() {
                    extras.push(json!({ "role": "assistant", "content": text, "time": time, "fromAsk": true, "askId": m["id"] }));
                }
            }
            _ => {}
        }
    }
    (base[..keep].to_vec(), extras)
}

/// Ganzer Verlauf der App aus einem Chat in ASK
pub fn transcript_of(chat: &Value) -> Vec<Value> {
    let (mut base, extras) = split_remote(chat);
    base.extend(extras);
    base
}

/// Chats aus ASK, die die App nicht übernimmt: kurze Chats für Werkzeuge und Bilder (asktools.rs, bild.rs)
fn internal(title: &str, id: &str) -> bool {
    title.starts_with("ASK Desktop:")
        || crate::settings::get("askToolChats").as_array().is_some_and(|a| a.iter().any(|x| js_string(x) == id))
}

struct PullCtx<'a> {
    busy: &'a BusyFn,
    reload: &'a ReloadFn,
    gone: &'a [String],
    /// Alle Chats in ASK an allen Orten
    everywhere: &'a HashSet<String>,
    /// Chat in ASK → Ort, dem er zugeordnet ist
    mapped: &'a HashMap<String, String>,
}

pub struct ChatSync {
    ask: Arc<AskSession>,
    get_model: Arc<dyn Fn() -> String + Send + Sync>,
    hooks: Mutex<Option<Hooks>>,
    /// Gelöschte Chats, die auch in ASK weg sollen
    deleted: Mutex<Vec<String>>,
    /// Name des Projekts → Ordner in ASK
    folders: Mutex<HashMap<String, String>>,
    running: tokio::sync::Mutex<()>,
    wake: tokio::sync::Notify,
    last_error: Mutex<String>,
}

impl ChatSync {
    pub fn new(ask: Arc<AskSession>, get_model: Arc<dyn Fn() -> String + Send + Sync>) -> Arc<ChatSync> {
        Arc::new(ChatSync {
            ask, get_model, hooks: Mutex::new(None), deleted: Mutex::new(Vec::new()), folders: Mutex::new(HashMap::new()),
            running: tokio::sync::Mutex::new(()), wake: tokio::sync::Notify::new(), last_error: Mutex::new(String::new()),
        })
    }

    pub fn set_hooks(&self, hooks: Hooks) {
        *self.hooks.lock() = Some(hooks);
    }

    /// Einstellung «Chats in ASK speichern» (Standard: an)
    pub fn enabled() -> bool {
        crate::settings::get("chatSync") != json!(false)
    }

    /// Letzter Fehler des Abgleichs (leer: ging)
    pub fn last_error(&self) -> String {
        self.last_error.lock().clone()
    }

    /// Ein Chat wurde gespeichert: bald abgleichen
    pub fn saved(&self) {
        self.wake.notify_one();
    }

    /// Ein Chat wurde in der App gelöscht: auch in ASK löschen
    pub fn removed(&self, folder: &str, id: &str) {
        let mut links = read_links(folder);
        if let Some(l) = links.remove(id) {
            write_links(folder, &links);
            self.deleted.lock().push(l.remote);
            self.wake.notify_one();
        }
    }

    /// Ein Chat wurde in einen anderen Ordner verschoben: Zuordnung mitnehmen, in ASK den Ordner wechseln
    pub fn moved(&self, from: &str, to: &str, id: &str) {
        let mut old = read_links(from);
        if let Some(l) = old.remove(id) {
            write_links(from, &old);
            let mut new = read_links(to);
            new.insert(id.to_string(), Link { local_at: 0, ..l }); // lokal «geändert»: der nächste Abgleich setzt den Ordner
            write_links(to, &new);
            self.wake.notify_one();
        }
    }

    /// Läuft, solange die App läuft: alle 60 s und kurz nach jeder Änderung abgleichen
    pub async fn run(self: Arc<Self>) {
        loop {
            let _ = tokio::time::timeout(PERIOD, self.wake.notified()).await;
            tokio::time::sleep(SETTLE).await;
            if Self::enabled() && self.ask.user().is_some() {
                let _ = self.sync_once().await;
            }
        }
    }

    async fn json(&self, path: &str, opts: RequestOptions) -> Result<Value> {
        let res = self.ask.raw(path, opts).await?;
        let status = res.status().as_u16();
        if !res.status().is_success() {
            bail!("HTTP {status}");
        }
        Ok(res.json().await?)
    }

    /// Ein ganzer Abgleich; liefert, wie viele Chats geholt und hochgeladen wurden
    pub async fn sync_once(&self) -> Result<(usize, usize)> {
        let _one = self.running.lock().await;
        let r = self.sync_inner().await;
        *self.last_error.lock() = r.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
        if r.as_ref().is_ok_and(|(a, b)| a + b > 0) {
            if let Some(h) = self.hooks.lock().as_ref() {
                (h.changed)();
            }
        }
        r
    }

    async fn sync_inner(&self) -> Result<(usize, usize)> {
        let Some((scopes, busy, reload)) = self.hooks.lock().as_ref().map(|h| ((h.scopes)(), h.busy.clone(), h.reload.clone())) else { return Ok((0, 0)) };
        // Gelöschte zuerst, sonst holte der nächste Schritt sie zurück
        let gone: Vec<String> = std::mem::take(&mut *self.deleted.lock());
        for id in &gone {
            let _ = self.ask.raw(&format!("/api/v1/chats/{}", enc(id)), RequestOptions::default().with_method(reqwest::Method::DELETE)).await;
        }
        self.load_folders().await;
        // Erst alle Listen: Ein verschobener Chat steht in ASK noch am alten Ort; er darf dort weder neu geholt
        // noch am neuen Ort als gelöscht gelten
        let mut lists = Vec::new();
        for scope in &scopes {
            lists.push(self.remote_list(scope).await?);
        }
        let everywhere: HashSet<String> = lists.iter().flat_map(|(l, _)| l.iter().map(|(id, _, _)| id.clone())).collect();
        let mapped: HashMap<String, String> = scopes.iter().flat_map(|s| read_links(&s.folder).into_values().map(|l| (l.remote, s.folder.clone()))).collect();
        let (mut pulled, mut pushed) = (0, 0);
        for (scope, (list, complete)) in scopes.iter().zip(lists) {
            let ctx = PullCtx { busy: busy.as_ref(), reload: reload.as_ref(), gone: &gone, everywhere: &everywhere, mapped: &mapped };
            pulled += self.pull(scope, list, complete, &ctx).await?;
        }
        for scope in &scopes {
            pushed += self.push(scope, busy.as_ref()).await?;
        }
        Ok((pulled, pushed))
    }

    async fn load_folders(&self) {
        if let Ok(list) = self.json("/api/v1/folders/", RequestOptions::default()).await {
            let map: HashMap<String, String> = list.as_array().map(|a| a.iter()
                .filter(|f| f.get("parent_id").is_none_or(Value::is_null))
                .map(|f| (str_of(f, "name"), str_of(f, "id"))).collect()).unwrap_or_default();
            *self.folders.lock() = map;
        }
    }

    /// Ordner in ASK für ein Projekt (anlegen, wenn nötig); None: Chats ohne Projekt oder Ordner geht nicht
    async fn folder_for(&self, scope: &Scope, create: bool) -> Option<String> {
        let name = scope.project.clone()?;
        if let Some(id) = self.folders.lock().get(&name).cloned() {
            return Some(id);
        }
        if !create {
            return None;
        }
        let f = self.json("/api/v1/folders/", RequestOptions::post(json!({ "name": name }).to_string())).await.ok()?;
        let id = [f.get("id"), f.pointer("/folder/id")].into_iter().flatten().map(js_string).find(|s| !s.is_empty())?;
        self.folders.lock().insert(name, id.clone());
        Some(id)
    }

    /// Kennungen und Stand aller Chats in ASK an diesem Ort; Some(true) im zweiten Teil: Liste ist vollständig
    async fn remote_list(&self, scope: &Scope) -> Result<(Vec<(String, String, i64)>, bool)> {
        let (base, size) = match &scope.project {
            None => ("/api/v1/chats/list?page=".to_string(), 60),
            Some(_) => match self.folder_for(scope, false).await {
                Some(f) => (format!("/api/v1/chats/folder/{}/list?page=", enc(&f)), 10),
                None => return Ok((Vec::new(), true)),
            },
        };
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let list = self.json(&format!("{base}{page}"), RequestOptions::default()).await?;
            let items = list.as_array().cloned().unwrap_or_default();
            for c in &items {
                out.push((str_of(c, "id"), str_of(c, "title"), c["updated_at"].as_i64().unwrap_or(0)));
            }
            if items.len() < size {
                return Ok((out, true));
            }
        }
        Ok((out, false))
    }

    /// Chats aus ASK holen, die dort neuer sind
    async fn pull(&self, scope: &Scope, list: Vec<(String, String, i64)>, complete: bool, ctx: &PullCtx<'_>) -> Result<usize> {
        let (busy, reload, gone) = (ctx.busy, ctx.reload, ctx.gone);
        let mut links = read_links(&scope.folder);
        let by_remote: HashMap<String, String> = links.iter().map(|(k, l)| (l.remote.clone(), k.clone())).collect();
        let mut changed = 0;
        let seen: HashSet<String> = list.iter().map(|(id, _, _)| id.clone()).collect();
        for (rid, title, at) in list {
            if rid.is_empty() || internal(&title, &rid) || gone.contains(&rid) {
                continue;
            }
            let local_id = by_remote.get(&rid).cloned();
            if local_id.is_none() && ctx.mapped.get(&rid).is_some_and(|f| f != &scope.folder) {
                continue; // gehört zu einem anderen Ort (verschoben)
            }
            if let Some(l) = local_id.as_ref().and_then(|id| links.get(id)) {
                if l.remote_at >= at {
                    continue;
                }
            }
            let Ok(data) = self.json(&format!("/api/v1/chats/{}", enc(&rid)), RequestOptions::default()).await else { continue };
            let chat = data.get("chat").cloned().unwrap_or(Value::Null);
            let remote_at = data["updated_at"].as_i64().unwrap_or(at);
            let (kept, extras) = split_remote(&chat);
            let own_push = local_id.as_ref().and_then(|id| links.get(id)).is_some_and(|l| chat.pointer("/askDesktop/updated").and_then(Value::as_i64) == Some(l.local_at));
            let transcript: Vec<Value> = kept.iter().chain(extras.iter()).cloned().collect();
            let title = { let t = str_of(&chat, "title"); if t.is_empty() { str_of(&data, "title") } else { t } };
            match local_id {
                Some(id) => {
                    if busy(&scope.folder, &id) {
                        continue;
                    }
                    let Some(mut local) = read_chat(&scope.folder, &id) else { continue };
                    let link = links.get(&id).cloned().unwrap_or_default();
                    let local_changed = local["updated"].as_i64().unwrap_or(0) != link.local_at;
                    if local_changed {
                        // Beide geändert: eigener Stand bleibt; was im Browser dazukam, kommt dazu; die Fassung eines
                        // anderen Geräts wird ein eigener Chat
                        let mine = local["messages"].as_array().cloned().unwrap_or_default();
                        if transcript.len() > mine.len() && transcript[..mine.len()] == mine[..] {
                            local["messages"] = json!(transcript);
                        } else if transcript != mine {
                            let copy = json!({ "id": new_id(), "title": format!("{} (anderes Gerät)", if title.is_empty() { "Chat" } else { &title }),
                                "created": now_ms(), "updated": now_ms(), "messages": transcript });
                            write_chat(&scope.folder, &copy);
                            changed += 1;
                        }
                        // local_at bleibt alt: der eigene Stand geht beim Hochladen hinaus
                        links.insert(id.clone(), Link { remote_at, ..link });
                        write_chat(&scope.folder, &local);
                    } else {
                        // Stammt der Stand in ASK von dieser App, bleibt der eigene, ungekürzte Verlauf; nur was im
                        // Browser dazukam, kommt hinzu
                        let next: Vec<Value> = if own_push {
                            let mine = local["messages"].as_array().cloned().unwrap_or_default();
                            mine[..kept.len().min(mine.len())].iter().chain(extras.iter()).cloned().collect()
                        } else {
                            transcript.clone()
                        };
                        local["messages"] = json!(next);
                        if !title.is_empty() && title != "New Chat" {
                            local["title"] = json!(title);
                        }
                        let stamp = remote_at * 1000;
                        local["updated"] = json!(stamp);
                        write_chat(&scope.folder, &local);
                        links.insert(id.clone(), Link { remote: rid.clone(), remote_at, local_at: stamp });
                        reload(&scope.folder, &id);
                    }
                    changed += 1;
                }
                None => {
                    // Neu aus ASK; hatte ihn die App schon einmal (andere Zuordnung verloren), dieselbe Kennung nehmen
                    let wanted = chat.pointer("/askDesktop/id").map(js_string).filter(|i| valid_id(i) && read_chat(&scope.folder, i).is_none());
                    let id = wanted.unwrap_or_else(new_id);
                    let stamp = remote_at * 1000;
                    let created = data["created_at"].as_i64().map(|c| c * 1000).unwrap_or(stamp);
                    let local = json!({ "id": id, "title": if title.is_empty() || title == "New Chat" { json!("") } else { json!(title) },
                        "created": created, "updated": stamp, "messages": transcript });
                    if write_chat(&scope.folder, &local) {
                        links.insert(id, Link { remote: rid.clone(), remote_at, local_at: stamp });
                        changed += 1;
                    }
                }
            }
        }
        // In ASK gelöscht (nur bei vollständiger Liste): lokal löschen, wenn hier seither nichts geändert wurde
        if complete {
            let stale: Vec<String> = links.iter().filter(|(_, l)| !seen.contains(&l.remote) && !ctx.everywhere.contains(&l.remote)).map(|(k, _)| k.clone()).collect();
            for id in stale {
                let unchanged = read_chat(&scope.folder, &id).is_none_or(|c| c["updated"].as_i64().unwrap_or(0) == links[&id].local_at);
                if busy(&scope.folder, &id) {
                    continue;
                }
                if unchanged {
                    let _ = std::fs::remove_file(chat_dir(&scope.folder).join(format!("{id}.json")));
                    reload(&scope.folder, &id);
                    changed += 1;
                }
                links.remove(&id); // geändert: wird als neuer Chat wieder hochgeladen
            }
        }
        write_links(&scope.folder, &links);
        Ok(changed)
    }

    /// Lokal geänderte Chats hochladen
    async fn push(&self, scope: &Scope, busy: &BusyFn) -> Result<usize> {
        let mut links = read_links(&scope.folder);
        let mut pushed = 0;
        let model = (self.get_model)();
        for id in local_chats(&scope.folder) {
            let Some(local) = read_chat(&scope.folder, &id) else { continue };
            let messages = local["messages"].as_array().cloned().unwrap_or_default();
            let updated = local["updated"].as_i64().unwrap_or(0);
            let link = links.get(&id).cloned();
            if messages.is_empty() || link.as_ref().is_some_and(|l| l.local_at == updated) || busy(&scope.folder, &id) {
                continue;
            }
            let folder_id = self.folder_for(scope, true).await;
            let (history, current, blocks) = history_blocks(&messages, &model);
            let title = { let t = str_of(&local, "title"); if t.is_empty() { "New Chat".to_string() } else { t } };
            let chat = json!({
                "title": title,
                "models": [model],
                "history": { "messages": history, "currentId": current },
                "messages": history.values().cloned().collect::<Vec<_>>(),
                "timestamp": local["created"].as_i64().unwrap_or(updated),
                "askDesktop": { "v": 1, "id": id, "project": scope.project, "updated": updated, "transcript": transcript_for_remote(&messages),
                    "blocks": blocks.iter().map(|(i, id)| json!([i, id])).collect::<Vec<_>>() },
            });
            let result = match link.as_ref() {
                Some(l) => {
                    let r = self.json(&format!("/api/v1/chats/{}", enc(&l.remote)), RequestOptions::post(json!({ "chat": chat }).to_string())).await;
                    // Ordner nachziehen, wenn der Chat verschoben wurde; ein Fehler hier ist nicht schlimm
                    let mut r = r;
                    if let Ok(d) = r.as_ref() {
                        let now = d.get("folder_id").filter(|f| !f.is_null()).map(js_string);
                        if now != folder_id {
                            if let Ok(moved) = self.json(&format!("/api/v1/chats/{}/folder", enc(&l.remote)), RequestOptions::post(json!({ "folder_id": folder_id }).to_string())).await {
                                if moved.get("id").is_some() {
                                    r = Ok(moved);
                                }
                            }
                        }
                    }
                    match r {
                        Err(e) if e.to_string().contains("401") || e.to_string().contains("404") => self.create(&chat, folder_id.as_deref()).await,
                        other => other,
                    }
                }
                None => self.create(&chat, folder_id.as_deref()).await,
            };
            let data = result?;
            let rid = str_of(&data, "id");
            if rid.is_empty() {
                return Err(anyhow!("ASK hat den Chat nicht gespeichert."));
            }
            links.insert(id.clone(), Link { remote: rid, remote_at: data["updated_at"].as_i64().unwrap_or(updated / 1000), local_at: updated });
            write_links(&scope.folder, &links);
            pushed += 1;
        }
        Ok(pushed)
    }

    async fn create(&self, chat: &Value, folder_id: Option<&str>) -> Result<Value> {
        self.json("/api/v1/chats/new", RequestOptions::post(json!({ "chat": chat, "folder_id": folder_id }).to_string())).await
    }
}

fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests;
