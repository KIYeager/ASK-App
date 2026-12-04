//! Tests mit einem Nachbau des Chat-Speichers von Open WebUI 0.13.5 (Chats, Ordner, Verlauf zusammenführen) und
//! zwei «Geräten» (zwei Datenordner) gegen denselben Server, dazu Änderungen «im Browser».

use super::*;
use crate::askapi::test_http::{serve, Req, Resp, TestServer};

#[derive(Default)]
struct Store {
    chats: Vec<Value>,
    folders: Vec<Value>,
    clock: i64,
    seq: usize,
    /// Was der Server gerade verweigert: "delete", "folders"
    fail: HashSet<String>,
}

struct Owui {
    server: TestServer,
    store: Arc<Mutex<Store>>,
}

fn page_of(path: &str) -> usize {
    path.split("page=").nth(1).and_then(|p| p.split('&').next()).and_then(|p| p.parse().ok()).unwrap_or(1)
}

fn list_item(c: &Value) -> Value {
    json!({ "id": c["id"], "title": c["title"], "updated_at": c["updated_at"], "created_at": c["created_at"] })
}

/// Verlauf zusammenführen wie Open WebUI: Nachrichten nach Kennung, vorhandene bleiben
fn merge(stored: &mut Value, incoming: &Value) {
    let old = stored.pointer("/history/messages").cloned().unwrap_or(json!({}));
    let mut merged = old.as_object().cloned().unwrap_or_default();
    if let Some(m) = incoming.pointer("/history/messages").and_then(Value::as_object) {
        for (k, v) in m {
            merged.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in incoming.as_object().cloned().unwrap_or_default() {
        stored[k] = v;
    }
    if incoming.get("history").is_some() {
        stored["history"]["messages"] = Value::Object(merged);
    }
}

async fn owui() -> Owui {
    let store = Arc::new(Mutex::new(Store { clock: 1000, ..Default::default() }));
    let st = store.clone();
    let server = serve(move |req: &Req| {
        let mut s = st.lock();
        let path = req.path.as_str();
        let method = req.method.as_str();
        let chat_id = path.strip_prefix("/api/v1/chats/").map(|r| r.split(['/', '?']).next().unwrap_or("").to_string()).unwrap_or_default();
        match (method, path) {
            ("GET", "/api/v1/folders/") if s.fail.contains("folders") => Resp::json(500, &json!({})),
            ("GET", "/api/v1/folders/") => Resp::json(200, &Value::Array(s.folders.clone())),
            ("POST", "/api/v1/folders/") => {
                s.seq += 1;
                let f = json!({ "id": format!("f{}", s.seq), "name": req.json()["name"], "parent_id": null });
                s.folders.push(f.clone());
                Resp::json(200, &f)
            }
            ("GET", p) if p.starts_with("/api/v1/chats/list") => {
                let pinned = p.contains("include_pinned=true");
                let mut root: Vec<Value> = s.chats.iter().filter(|c| c["folder_id"].is_null() && c["archived"] != true && (pinned || c["pinned"] != true)).cloned().collect();
                root.sort_by_key(|c| -c["updated_at"].as_i64().unwrap_or(0));
                let page = page_of(p);
                Resp::json(200, &Value::Array(root.iter().skip((page - 1) * 60).take(60).map(list_item).collect()))
            }
            ("GET", p) if p.starts_with("/api/v1/chats/folder/") && s.fail.contains("folder-list") => Resp::json(403, &json!({})),
            ("GET", p) if p.starts_with("/api/v1/chats/folder/") => {
                let fid = p.trim_start_matches("/api/v1/chats/folder/").split('/').next().unwrap_or("").to_string();
                let mut list: Vec<Value> = s.chats.iter().filter(|c| js_string(&c["folder_id"]) == fid && c["archived"] != true).cloned().collect();
                list.sort_by_key(|c| -c["updated_at"].as_i64().unwrap_or(0));
                let page = page_of(p);
                Resp::json(200, &Value::Array(list.iter().skip((page - 1) * 10).take(10).map(list_item).collect()))
            }
            ("POST", "/api/v1/chats/new") if req.json()["chat"]["title"] == "Zu gross" => Resp::json(413, &json!({ "detail": "Request Entity Too Large" })),
            ("POST", "/api/v1/chats/new") => {
                s.seq += 1;
                s.clock += 1;
                let b = req.json();
                let c = json!({ "id": format!("r{}", s.seq), "title": b["chat"]["title"], "chat": b["chat"], "folder_id": b["folder_id"],
                    "updated_at": s.clock, "created_at": s.clock });
                s.chats.push(c.clone());
                Resp::json(200, &c)
            }
            ("POST", p) if p.ends_with("/folder") => {
                s.clock += 1;
                let now = s.clock;
                let Some(c) = s.chats.iter_mut().find(|c| c["id"] == chat_id.as_str()) else { return Resp::json(404, &json!({})) };
                c["folder_id"] = req.json()["folder_id"].clone();
                c["updated_at"] = json!(now);
                Resp::json(200, c)
            }
            ("POST", _) if !chat_id.is_empty() => {
                s.clock += 1;
                let now = s.clock;
                let Some(c) = s.chats.iter_mut().find(|c| c["id"] == chat_id.as_str()) else { return Resp::json(401, &json!({})) };
                let incoming = req.json()["chat"].clone();
                merge(&mut c["chat"], &incoming);
                c["title"] = c["chat"]["title"].clone();
                c["updated_at"] = json!(now);
                Resp::json(200, c)
            }
            ("GET", _) if !chat_id.is_empty() => match s.chats.iter().find(|c| c["id"] == chat_id.as_str()) {
                Some(c) => Resp::json(200, c),
                None => Resp::json(401, &json!({ "detail": "We could not find what you're looking for :/" })),
            },
            ("DELETE", _) if !chat_id.is_empty() && s.fail.contains("delete") => Resp::json(500, &json!({})),
            ("DELETE", _) if !chat_id.is_empty() => {
                s.chats.retain(|c| c["id"] != chat_id.as_str());
                Resp::json(200, &json!(true))
            }
            _ => Resp::json(404, &json!({ "detail": "Not Found" })),
        }
    }).await;
    Owui { server, store }
}

impl Owui {
    fn chats(&self) -> Vec<Value> {
        self.store.lock().chats.clone()
    }
    /// Im Browser weiterschreiben: Eingabe und Antwort an den gültigen Zweig hängen
    fn browser_reply(&self, rid: &str, question: &str, answer: &str) {
        let mut s = self.store.lock();
        s.clock += 1;
        let now = s.clock;
        let c = s.chats.iter_mut().find(|c| c["id"] == rid).unwrap();
        let parent = js_string(&c["chat"]["history"]["currentId"]);
        let (u, a) = (format!("u{now}"), format!("a{now}"));
        let msgs = c["chat"]["history"]["messages"].as_object_mut().unwrap();
        if let Some(p) = msgs.get_mut(&parent) {
            p["childrenIds"].as_array_mut().unwrap().push(json!(u));
        }
        msgs.insert(u.clone(), json!({ "id": u, "parentId": parent, "childrenIds": [a], "role": "user", "content": question, "timestamp": now }));
        msgs.insert(a.clone(), json!({ "id": a, "parentId": u, "childrenIds": [], "role": "assistant", "content": "", "timestamp": now,
            "output": [{ "type": "message", "content": [{ "type": "output_text", "text": answer }] }] }));
        c["chat"]["history"]["currentId"] = json!(a);
        c["updated_at"] = json!(now);
    }
}

/// Ein «Gerät»: Datenordner mit Chats ohne Projekt und einem Projekt
struct Device {
    sync: Arc<ChatSync>,
    ask: Arc<AskSession>,
    free: tempfile::TempDir,
    project: tempfile::TempDir,
    trash: tempfile::TempDir,
    /// Name des Projekts (lässt sich im Test umbenennen)
    name: Arc<Mutex<String>>,
    busy: Arc<Mutex<Option<String>>>,
    reloaded: Arc<Mutex<Vec<String>>>,
}

fn device(o: &Owui) -> Device {
    let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
    ask.set_base(&o.server.url);
    ask.set_token("tok");
    let sync = ChatSync::new(ask.clone(), Arc::new(|| "ask-tfbern".to_string()));
    let (free, project, trash) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    sync.set_trash(trash.path().to_path_buf());
    let name = Arc::new(Mutex::new("Modul 293".to_string()));
    let n = name.clone();
    let (f, p) = (free.path().to_string_lossy().to_string(), project.path().to_string_lossy().to_string());
    let busy: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let reloaded: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let (b, r) = (busy.clone(), reloaded.clone());
    sync.set_hooks(Hooks {
        scopes: Arc::new(move || vec![Scope { folder: f.clone(), ..Default::default() }, Scope { folder: p.clone(), project: Some(n.lock().clone()), ..Default::default() }]),
        busy: Arc::new(move |_f, id| b.lock().as_deref() == Some(id)),
        reload: Arc::new(move |_f, id| r.lock().push(id.to_string())),
        changed: Arc::new(|| {}),
    });
    Device { sync, ask, free, project, trash, name, busy, reloaded }
}

impl Device {
    /// Kennungen der Chats im Papierkorb
    fn trashed(&self) -> Vec<String> {
        crate::trash::Trash::new(self.trash.path().to_path_buf()).list().iter().map(|e| js_string(&e["id"])).collect()
    }
    /// Lokal weiterschreiben
    fn append(&self, folder: &str, id: &str, text: &str) {
        let mut c = read_chat(folder, id).unwrap();
        c["messages"].as_array_mut().unwrap().push(json!({ "role": "user", "content": text, "time": 1 }));
        c["updated"] = json!(c["updated"].as_i64().unwrap_or(0) + 1);
        write_chat(folder, &c);
    }
    fn free(&self) -> String {
        self.free.path().to_string_lossy().to_string()
    }
    fn project(&self) -> String {
        self.project.path().to_string_lossy().to_string()
    }
}

fn transcript(long: &str) -> Vec<Value> {
    vec![
        json!({ "role": "user", "content": "Werte ausgaben.csv aus", "time": 1_700_000_000_000i64 }),
        json!({ "role": "assistant", "content": "", "time": 1_700_000_001_000i64, "tool_calls": [{ "id": "c1", "type": "function", "function": { "name": "read_file", "arguments": "{\"path\":\"ausgaben.csv\"}" } }] }),
        json!({ "role": "tool", "tool_call_id": "c1", "name": "read_file", "content": long, "ok": true, "summary": "61 Zeilen" }),
        json!({ "role": "notice", "text": "Hinweis der App" }),
        json!({ "role": "assistant", "content": "Total: **1934.55 CHF**", "time": 1_700_000_002_000i64 }),
        json!({ "role": "user", "content": "Danke", "time": 1_700_000_003_000i64 }),
        json!({ "role": "assistant", "content": "Gern.", "time": 1_700_000_004_000i64 }),
    ]
}

fn chat(id: &str, title: &str, messages: Vec<Value>, updated: i64) -> Value {
    json!({ "id": id, "title": title, "created": 1_700_000_000_000i64, "updated": updated, "pinned": true, "messages": messages })
}

#[test]
fn verlauf_fuer_ask_und_zurueck() {
    let t = transcript("Datum;Betrag\n02.08.;32.75");
    let (history, current) = history_of(&t, "m");
    let ids: Vec<&String> = history.keys().collect();
    assert_eq!(ids, vec!["ad-0", "ad-1", "ad-5", "ad-6"], "Eingabe, Antwort mit Arbeitsschritten, Eingabe, Antwort");
    assert_eq!(current, "ad-6");
    let a = js_string(&history["ad-1"]["content"]);
    assert!(a.starts_with("<details type=\"tool_calls\" done=\"true\" id=\"c1\" name=\"read_file\""), "{a}");
    assert!(a.contains("&quot;path&quot;") && a.contains("02.08.") && a.ends_with("Total: **1934.55 CHF**"), "{a}");
    assert!(!a.contains("Hinweis der App"), "Hinweise der App nicht in ASK");
    assert_eq!(history["ad-5"]["parentId"], "ad-1");
    assert_eq!(history["ad-1"]["childrenIds"], json!(["ad-5"]));
    assert_eq!(history["ad-0"]["timestamp"], 1_700_000_000);
    // Zurück: ohne Änderung im Browser derselbe Verlauf
    let remote = json!({ "history": { "messages": history, "currentId": current }, "askDesktop": { "transcript": t } });
    assert_eq!(transcript_of(&remote), t);
}

#[test]
fn im_browser_weitergeschrieben_und_verzweigt() {
    let t = transcript("x");
    let (mut history, current) = history_of(&t, "m");
    history.insert("u9".into(), json!({ "id": "u9", "parentId": current, "role": "user", "content": "Und im Mai?", "timestamp": 1_700_000_100 }));
    history.insert("a9".into(), json!({ "id": "a9", "parentId": "u9", "role": "assistant", "content": "<details type=\"reasoning\">denkt</details>Im Mai 210 CHF.", "timestamp": 1_700_000_101 }));
    let remote = json!({ "history": { "messages": history.clone(), "currentId": "a9" }, "askDesktop": { "transcript": t } });
    let out = transcript_of(&remote);
    assert_eq!(out.len(), t.len() + 2);
    assert_eq!(out[t.len()], json!({ "role": "user", "content": "Und im Mai?", "time": 1_700_000_100_000i64, "fromAsk": true, "askId": "u9" }));
    assert_eq!(out[t.len() + 1]["content"], "Im Mai 210 CHF.", "ohne Gedanken");
    // Im Browser die zweite Eingabe neu gestellt (Zweig ab ad-1): Verlauf der App endet nach dem ersten Block
    history.insert("u8".into(), json!({ "id": "u8", "parentId": "ad-1", "role": "user", "content": "Lieber pro Monat", "timestamp": 1 }));
    let remote = json!({ "history": { "messages": history, "currentId": "u8" }, "askDesktop": { "transcript": t } });
    let out = transcript_of(&remote);
    assert_eq!(out.len(), 6, "{out:?}");
    assert_eq!(out[4]["content"], "Total: **1934.55 CHF**");
    assert_eq!(out[5]["content"], "Lieber pro Monat");
    // Chat nur aus dem Browser (ohne askDesktop)
    let browser = json!({ "history": { "currentId": "a", "messages": {
        "u": { "id": "u", "parentId": null, "role": "user", "content": "Hallo", "timestamp": 5 },
        "a": { "id": "a", "parentId": "u", "role": "assistant", "content": "Hi!", "timestamp": 6 } } } });
    let out = transcript_of(&browser);
    assert_eq!(out.iter().map(|m| js_string(&m["content"])).collect::<Vec<_>>(), vec!["Hallo", "Hi!"]);
}

#[tokio::test]
async fn zwei_geraete_und_browser() {
    let o = owui().await;
    let a = device(&o);
    let long = "Zeile;Betrag\n".repeat(600); // länger als MAX_TOOL_TEXT
    write_chat(&a.free(), &chat("c-frei", "Ausgaben", transcript(&long), 5000));
    write_chat(&a.project(), &chat("c-proj", "Startseite", transcript("<html>"), 6000));
    write_chat(&a.free(), &chat("c-leer", "", vec![], 7000));

    // Gerät A lädt hoch: Chat ohne Projekt in die Chatliste, Projekt-Chat in den Ordner «Modul 293»
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 2), "leere Chats nicht");
    let remote = o.chats();
    assert_eq!(remote.len(), 2);
    let folder = o.store.lock().folders[0].clone();
    assert_eq!(folder["name"], "Modul 293");
    let proj = remote.iter().find(|c| c["title"] == "Startseite").unwrap();
    assert_eq!(proj["folder_id"], folder["id"]);
    let free = remote.iter().find(|c| c["title"] == "Ausgaben").unwrap().clone();
    assert!(free["folder_id"].is_null());
    assert_eq!(free["chat"]["askDesktop"]["id"], "c-frei");
    assert!(js_string(&free["chat"]["askDesktop"]["transcript"][2]["content"]).ends_with("…[gekürzt]"), "für andere Geräte gekürzt");
    assert_eq!(free["chat"]["history"]["currentId"], "ad-6");
    let rid = js_string(&free["id"]);
    // Nichts geändert: kein zweites Hochladen
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));

    // Gerät B (anderer Laptop, gleiches Projekt an anderem Ort) holt beide
    let b = device(&o);
    assert_eq!(b.sync.sync_once().await.unwrap().0, 2);
    let got = read_chat(&b.free(), "c-frei").expect("dieselbe Kennung wie auf Gerät A");
    assert_eq!(got["title"], "Ausgaben");
    assert_eq!(got["messages"].as_array().unwrap().len(), 7);
    assert!(read_chat(&b.project(), "c-proj").is_some(), "Projekt-Chat im Projekt");
    assert_eq!(b.sync.sync_once().await.unwrap(), (0, 0), "geholt heisst nicht geändert");

    // Im Browser (Handy) weitergeschrieben: Gerät A hängt an, behält aber seinen ungekürzten Verlauf
    o.browser_reply(&rid, "Und im Mai?", "Im Mai 210 CHF.");
    assert_eq!(a.sync.sync_once().await.unwrap().0, 1);
    let mine = read_chat(&a.free(), "c-frei").unwrap();
    let msgs = mine["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 9);
    assert_eq!(msgs[2]["content"], long.as_str(), "eigener Verlauf ungekürzt");
    assert_eq!(msgs[8]["content"], "Im Mai 210 CHF.");
    assert_eq!(mine["pinned"], true, "eigene Felder bleiben");
    assert!(a.reloaded.lock().contains(&"c-frei".to_string()), "offene Ansicht neu laden");

    // Gerät A schreibt weiter, Gerät B bekommt es
    let mut next = mine.clone();
    next["messages"].as_array_mut().unwrap().push(json!({ "role": "user", "content": "Und im Juni?", "time": 1 }));
    next["updated"] = json!(now_ms());
    write_chat(&a.free(), &next);
    assert_eq!(a.sync.sync_once().await.unwrap().1, 1);
    assert_eq!(o.chats().iter().find(|c| c["id"] == rid.as_str()).unwrap()["chat"]["history"]["currentId"], "ad-9");
    b.sync.sync_once().await.unwrap();
    let on_b = read_chat(&b.free(), "c-frei").unwrap();
    assert_eq!(on_b["messages"].as_array().unwrap().last().unwrap()["content"], "Und im Juni?");
    assert_eq!(on_b["messages"].as_array().unwrap()[7]["content"], "Und im Mai?");

    // Läuft auf B gerade ein Auftrag im Chat, bleibt er unangetastet
    o.browser_reply(&rid, "Juli?", "300");
    *b.busy.lock() = Some("c-frei".into());
    b.sync.sync_once().await.unwrap();
    assert_eq!(read_chat(&b.free(), "c-frei").unwrap()["messages"].as_array().unwrap().len(), 10);
    *b.busy.lock() = None;
    b.sync.sync_once().await.unwrap();
    assert_eq!(read_chat(&b.free(), "c-frei").unwrap()["messages"].as_array().unwrap().len(), 12);

    // Kurze Chats der Werkzeuge aus ASK holt die App nie
    { let mut s = o.store.lock(); s.clock += 1; let now = s.clock;
      s.chats.push(json!({ "id": "tmp", "title": "ASK Desktop: Werkzeug", "chat": { "title": "ASK Desktop: Werkzeug" }, "folder_id": null, "updated_at": now, "created_at": now })); }
    b.sync.sync_once().await.unwrap();
    assert!(local_chats(&b.free()).iter().all(|id| read_chat(&b.free(), id).unwrap()["title"] != "ASK Desktop: Werkzeug"));

    // Gelöscht auf A: weg in ASK, danach auch auf B
    std::fs::remove_file(chat_dir(&a.project()).join("c-proj.json")).unwrap(); // wie Agent::remove
    a.sync.removed(&a.project(), "c-proj");
    a.sync.sync_once().await.unwrap();
    assert!(!o.chats().iter().any(|c| c["title"] == "Startseite"));
    b.sync.sync_once().await.unwrap();
    assert!(read_chat(&b.project(), "c-proj").is_none(), "auf B gelöscht");
}

#[tokio::test]
async fn gleichzeitig_auf_zwei_geraeten_geaendert() {
    let o = owui().await;
    let (a, b) = (device(&o), device(&o));
    write_chat(&a.free(), &chat("c1", "Plan", transcript("x"), 5000));
    a.sync.sync_once().await.unwrap();
    b.sync.sync_once().await.unwrap();
    // Beide schreiben weiter, ohne abzugleichen
    for (d, text) in [(&a, "von A"), (&b, "von B")] {
        let mut c = read_chat(&d.free(), "c1").unwrap();
        c["messages"].as_array_mut().unwrap().push(json!({ "role": "user", "content": text, "time": 1 }));
        c["updated"] = json!(now_ms());
        write_chat(&d.free(), &c);
    }
    a.sync.sync_once().await.unwrap();
    b.sync.sync_once().await.unwrap();
    // B behält seinen Stand, die Fassung von A kommt als eigener Chat dazu; nichts geht verloren
    let mine = read_chat(&b.free(), "c1").unwrap();
    assert_eq!(mine["messages"].as_array().unwrap().last().unwrap()["content"], "von B");
    let copy = local_chats(&b.free()).into_iter().filter_map(|id| read_chat(&b.free(), &id)).find(|c| js_string(&c["title"]).ends_with("(anderes Gerät)")).expect("Kopie");
    assert_eq!(copy["messages"].as_array().unwrap().last().unwrap()["content"], "von A");
}

#[tokio::test]
async fn verschoben_in_ein_projekt() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.free(), &chat("c1", "Notizen", transcript("x"), 5000));
    a.sync.sync_once().await.unwrap();
    assert!(o.chats()[0]["folder_id"].is_null());
    // Wie Agent::move_chat: Datei wandert, dann Zuordnung mitnehmen
    let c = read_chat(&a.free(), "c1").unwrap();
    std::fs::remove_file(chat_dir(&a.free()).join("c1.json")).unwrap();
    write_chat(&a.project(), &c);
    a.sync.moved(&a.free(), &a.project(), "c1");
    a.sync.sync_once().await.unwrap();
    let remote = o.chats();
    assert_eq!(remote.len(), 1, "derselbe Chat in ASK, kein zweiter");
    assert_eq!(remote[0]["folder_id"], o.store.lock().folders[0]["id"]);
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
}

/// Geteilter Ordner (E125): Chats des Orts landen im festen Ordner von ASK und kommen von dort zurück
#[tokio::test]
async fn chats_in_einem_geteilten_ordner() {
    let o = owui().await;
    let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
    ask.set_base(&o.server.url);
    ask.set_token("tok");
    let sync = ChatSync::new(ask, Arc::new(|| "ask-tfbern".to_string()));
    let (free, place) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (f, g) = (free.path().to_string_lossy().to_string(), place.path().to_string_lossy().to_string());
    let (f2, g2) = (f.clone(), g.clone());
    sync.set_hooks(Hooks {
        scopes: Arc::new(move || vec![Scope { folder: f2.clone(), ..Default::default() }, Scope { folder: g2.clone(), remote: Some("geteilt1".into()), ..Default::default() }]),
        busy: Arc::new(|_f, _id| false),
        reload: Arc::new(|_f, _id| {}),
        changed: Arc::new(|| {}),
    });
    write_chat(&g, &chat("c1", "Projektantrag", transcript("x"), 5000));
    write_chat(&f, &chat("c2", "Eigenes", transcript("y"), 5000));
    sync.sync_once().await.unwrap();
    let remote = o.chats();
    let shared = remote.iter().find(|c| c["title"] == "Projektantrag").unwrap();
    assert_eq!(shared["folder_id"], "geteilt1", "im geteilten Ordner");
    assert!(remote.iter().find(|c| c["title"] == "Eigenes").unwrap()["folder_id"].is_null());
    assert!(o.store.lock().folders.is_empty(), "die App legt dafür keinen Ordner an");
    assert_eq!(sync.sync_once().await.unwrap(), (0, 0), "danach ruhig");
    // Im Browser weitergeschrieben: kommt an denselben Ort zurück, nicht zu den Chats ohne Projekt
    let rid = js_string(&shared["id"]);
    o.browser_reply(&rid, "Und das Budget?", "Rund 4000 CHF.");
    sync.sync_once().await.unwrap();
    assert!(read_chat(&g, "c1").unwrap()["messages"].to_string().contains("Rund 4000 CHF."));
    assert_eq!(local_chats(&f), vec!["c2".to_string()]);
    // Ordner nicht mehr zugänglich: lokal bleibt alles, die Chats ohne Projekt gehen weiter
    o.store.lock().fail.insert("folder-list".into());
    write_chat(&f, &chat("c3", "Neu", transcript("z"), 6000));
    sync.sync_once().await.unwrap();
    assert!(read_chat(&g, "c1").is_some(), "nichts in den Papierkorb");
    assert!(o.chats().iter().any(|c| c["title"] == "Neu"));
}

#[tokio::test]
async fn chat_aus_dem_browser_in_der_app_weitergeschrieben() {
    let o = owui().await;
    { let mut s = o.store.lock(); s.clock += 1; let now = s.clock;
      s.chats.push(json!({ "id": "web1", "title": "Subnetze", "folder_id": null, "updated_at": now, "created_at": now, "chat": { "title": "Subnetze",
        "history": { "currentId": "a", "messages": {
            "u": { "id": "u", "parentId": null, "childrenIds": ["a"], "role": "user", "content": "Was ist /24?", "timestamp": 5 },
            "a": { "id": "a", "parentId": "u", "childrenIds": [], "role": "assistant", "content": "256 Adressen.", "timestamp": 6 } } } } })); }
    let a = device(&o);
    assert_eq!(a.sync.sync_once().await.unwrap().0, 1);
    let id = local_chats(&a.free())[0].clone();
    let mut c = read_chat(&a.free(), &id).unwrap();
    assert_eq!(c["title"], "Subnetze");
    c["messages"].as_array_mut().unwrap().push(json!({ "role": "user", "content": "Und /25?", "time": 7000 }));
    c["messages"].as_array_mut().unwrap().push(json!({ "role": "assistant", "content": "128.", "time": 8000 }));
    c["updated"] = json!(now_ms());
    write_chat(&a.free(), &c);
    assert_eq!(a.sync.sync_once().await.unwrap().1, 1);
    let remote = o.chats().into_iter().find(|c| c["id"] == "web1").unwrap();
    let msgs = remote["chat"]["history"]["messages"].as_object().unwrap();
    assert_eq!(msgs.len(), 4, "keine doppelten Nachrichten: {:?}", msgs.keys().collect::<Vec<_>>());
    assert_eq!(msgs["ad-2"]["parentId"], "a", "neue Eingabe hängt an der Antwort aus dem Browser");
    assert_eq!(remote["chat"]["history"]["currentId"], "ad-3");
    // Zurück: derselbe Verlauf, nichts doppelt
    assert_eq!(transcript_of(&remote["chat"]).len(), 4);
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
}

// ---------- Nichts geht verloren (Durchgang vor 0.4.3) ----------

#[tokio::test]
async fn projekt_umbenannt_oder_ordnerliste_fehlt_loescht_nichts() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.project(), &chat("p1", "Startseite", transcript("x"), 5000));
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 1));
    // Projekt in der App umbenannt: ASK kennt keinen Ordner mit dem neuen Namen. Früher galt die Liste dann als leer
    // und vollständig, und alle Chats des Projekts wurden lokal gelöscht.
    *a.name.lock() = "Modul 293 neu".into();
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
    assert!(read_chat(&a.project(), "p1").is_some(), "Chat bleibt nach dem Umbenennen");
    assert!(read_links(&a.project()).contains_key("p1"), "Zuordnung bleibt");
    assert_eq!(o.chats().len(), 1, "nichts doppelt hochgeladen");
    // Ordnerliste lässt sich einmal nicht laden (erster Abgleich nach dem Start): ebenso nichts löschen
    *a.name.lock() = "Modul 293".into();
    a.sync.folders.lock().clear();
    o.store.lock().fail.insert("folders".into());
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
    assert!(read_chat(&a.project(), "p1").is_some(), "Chat bleibt, wenn die Ordner von ASK fehlen");
    assert!(a.trashed().is_empty());
}

#[tokio::test]
async fn angeheftet_oder_archiviert_im_browser_bleibt_geloescht_kommt_in_den_papierkorb() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.free(), &chat("c1", "Plan", transcript("x"), 5000));
    a.sync.sync_once().await.unwrap();
    // Im Browser angeheftet: steht nur mit include_pinned in der Liste
    o.store.lock().chats[0]["pinned"] = json!(true);
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
    assert!(read_chat(&a.free(), "c1").is_some(), "angehefteter Chat bleibt");
    // Im Browser archiviert: steht in keiner Liste, es gibt ihn aber noch
    o.store.lock().chats[0]["archived"] = json!(true);
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
    assert!(read_chat(&a.free(), "c1").is_some(), "archivierter Chat bleibt");
    assert!(read_links(&a.free()).contains_key("c1"));
    // Im Browser gelöscht: lokal weg, aber im Papierkorb der App
    o.store.lock().chats.clear();
    assert_eq!(a.sync.sync_once().await.unwrap(), (1, 0));
    assert!(read_chat(&a.free(), "c1").is_none());
    assert_eq!(a.trashed(), vec!["c1".to_string()], "in ASK gelöscht: 30 Tage im Papierkorb");
    assert!(read_links(&a.free()).is_empty());
}

#[tokio::test]
async fn geloeschter_chat_kommt_nach_einem_fehler_nicht_zurueck() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.free(), &chat("c1", "Plan", transcript("x"), 5000));
    a.sync.sync_once().await.unwrap();
    // In der App gelöscht, ASK nimmt das Löschen gerade nicht an
    std::fs::remove_file(chat_dir(&a.free()).join("c1.json")).unwrap();
    a.sync.removed(&a.free(), "c1");
    o.store.lock().fail.insert("delete".into());
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
    assert_eq!(o.chats().len(), 1, "in ASK noch da");
    assert!(local_chats(&a.free()).is_empty(), "wird nicht zurückgeholt");
    assert_eq!(read_book(&a.free()).gone, vec!["r1".to_string()], "bleibt gemerkt, auch über einen Neustart");
    // Nächster Durchgang (auch nach einem Neustart: die Liste steht in der Datei)
    o.store.lock().fail.clear();
    let again = device(&o);
    std::fs::create_dir_all(chat_dir(&again.free())).unwrap();
    std::fs::copy(chat_dir(&a.free()).join(SYNC_FILE), chat_dir(&again.free()).join(SYNC_FILE)).unwrap();
    assert_eq!(again.sync.sync_once().await.unwrap(), (0, 0));
    assert!(o.chats().is_empty(), "jetzt auch in ASK gelöscht");
    assert!(read_book(&again.free()).gone.is_empty());
    assert!(local_chats(&again.free()).is_empty());
}

#[tokio::test]
async fn ein_chat_den_ask_ablehnt_haelt_die_anderen_nicht_auf() {
    let o = owui().await;
    let a = device(&o);
    for (id, title) in [("c1", "Zu gross"), ("c2", "Geht"), ("c3", "Geht auch")] {
        write_chat(&a.free(), &chat(id, title, transcript("x"), 5000));
    }
    write_chat(&a.project(), &chat("p1", "Im Projekt", transcript("x"), 5000));
    let err = a.sync.sync_once().await.unwrap_err().to_string();
    assert!(err.contains("Zu gross") && err.contains("413"), "{err}");
    assert_eq!(a.sync.last_error(), err);
    let mut titles: Vec<String> = o.chats().iter().map(|c| js_string(&c["title"])).collect();
    titles.sort();
    assert_eq!(titles, ["Geht", "Geht auch", "Im Projekt"], "alle anderen sind in ASK, auch die des Projekts");
}

#[tokio::test]
async fn anderes_konto_loescht_nichts_und_zurueck_gibt_es_keine_doppelten() {
    let (o1, o2) = (owui().await, owui().await);
    let a = device(&o1);
    write_chat(&a.free(), &chat("c1", "Plan", transcript("x"), 5000));
    write_chat(&a.project(), &chat("p1", "Startseite", transcript("x"), 6000));
    a.sync.sync_once().await.unwrap();
    assert!(read_book(&a.free()).account.starts_with(&o1.server.url));
    // Anmeldung an einem anderen ASK (oder mit einem anderen Konto): Dessen Liste ist leer. Früher wurden damit alle
    // lokalen Chats gelöscht.
    a.ask.set_base(&o2.server.url);
    a.sync.folders.lock().clear();
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 2));
    assert!(read_chat(&a.free(), "c1").is_some() && read_chat(&a.project(), "p1").is_some(), "lokal bleibt alles");
    assert!(a.trashed().is_empty());
    assert_eq!(o1.chats().len(), 2, "im ersten Konto bleibt alles");
    assert_eq!(o2.chats().len(), 2);
    // Zurück zum ersten Konto: dieselben Chats werden wieder zugeordnet, nicht ein zweites Mal angelegt
    a.ask.set_base(&o1.server.url);
    a.sync.folders.lock().clear();
    a.sync.sync_once().await.unwrap();
    assert_eq!(local_chats(&a.free()), ["c1"]);
    assert_eq!(local_chats(&a.project()), ["p1"]);
    assert_eq!(o1.chats().len(), 2, "keine doppelten Chats in ASK");
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
}

#[tokio::test]
async fn zuordnung_verloren_keine_doppelten_chats() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.free(), &chat("c1", "Plan", transcript(&"lang ".repeat(2000)), 5000));
    write_chat(&a.free(), &chat("c2", "Notizen", transcript("x"), 6000));
    a.sync.sync_once().await.unwrap();
    // c2 wird lokal weitergeschrieben, dann geht `.abgleich` verloren (Ordner kopiert, `.ask` aufgeräumt)
    a.append(&a.free(), "c2", "Noch etwas");
    std::fs::remove_file(chat_dir(&a.free()).join(SYNC_FILE)).unwrap();
    a.sync.sync_once().await.unwrap();
    let mut local = local_chats(&a.free());
    local.sort();
    assert_eq!(local, ["c1", "c2"], "keine zweite Kopie lokal");
    assert_eq!(o.chats().len(), 2, "keine zweite Kopie in ASK");
    // Der ungekürzte eigene Verlauf bleibt, das lokal Geschriebene ist in ASK
    assert_eq!(read_chat(&a.free(), "c1").unwrap()["messages"][2]["content"].as_str().unwrap().len(), 10000);
    let c2 = o.chats().into_iter().find(|c| c["title"] == "Notizen").unwrap();
    assert_eq!(transcript_of(&c2["chat"]).last().unwrap()["content"], "Noch etwas");
    assert_eq!(a.sync.sync_once().await.unwrap(), (0, 0));
}

#[tokio::test]
async fn nur_in_ask_angefasst_und_lokal_weitergeschrieben_gibt_keine_kopie() {
    let o = owui().await;
    let a = device(&o);
    // Langes Ergebnis eines Werkzeugs: in ASK steht es gekürzt, lokal ganz
    write_chat(&a.free(), &chat("c1", "Plan", transcript(&"lang ".repeat(2000)), 5000));
    a.sync.sync_once().await.unwrap();
    // In ASK nur angefasst (angeheftet, umbenannt): neuer Stand ohne neuen Inhalt. Gleichzeitig lokal weitergeschrieben.
    { let mut s = o.store.lock(); s.clock += 1; let now = s.clock; s.chats[0]["updated_at"] = json!(now); }
    a.append(&a.free(), "c1", "Weiter");
    a.sync.sync_once().await.unwrap();
    assert_eq!(local_chats(&a.free()), ["c1"], "keine Kopie «(anderes Gerät)»");
    assert_eq!(o.chats().len(), 1);
    assert_eq!(transcript_of(&o.chats()[0]["chat"]).last().unwrap()["content"], "Weiter");
    // Im Browser weitergeschrieben und gleichzeitig lokal: beides bleibt in einem Chat
    o.browser_reply("r1", "Frage im Browser", "Antwort im Browser");
    a.append(&a.free(), "c1", "Lokal dazu");
    a.sync.sync_once().await.unwrap();
    assert_eq!(local_chats(&a.free()), ["c1"]);
    let texts: Vec<String> = read_chat(&a.free(), "c1").unwrap()["messages"].as_array().unwrap().iter().map(|m| text_of(&m["content"])).collect();
    assert!(texts.contains(&"Lokal dazu".to_string()) && texts.contains(&"Frage im Browser".to_string()) && texts.contains(&"Antwort im Browser".to_string()), "{texts:?}");
    assert_eq!(read_chat(&a.free(), "c1").unwrap()["messages"][2]["content"].as_str().unwrap().len(), 10000, "eigener Verlauf bleibt ungekürzt");
}

#[tokio::test]
async fn loeschen_und_verschieben_waehrend_eines_durchgangs_bleiben() {
    let o = owui().await;
    let a = device(&o);
    write_chat(&a.free(), &chat("c1", "Plan", transcript("x"), 5000));
    write_chat(&a.free(), &chat("c2", "Notizen", transcript("x"), 6000));
    a.sync.sync_once().await.unwrap();
    // Ein Durchgang hat die Zuordnungen gelesen; währenddessen löscht die Person c1 und verschiebt c2
    let before = read_links(&a.free());
    let mut after = before.clone();
    after.get_mut("c1").unwrap().remote_at += 5;
    after.get_mut("c2").unwrap().remote_at += 5;
    a.sync.removed(&a.free(), "c1");
    a.sync.moved(&a.free(), &a.project(), "c2");
    save_links(&a.free(), &before, &after);
    assert!(read_links(&a.free()).is_empty(), "der alte Stand überschreibt Löschen und Verschieben nicht");
    assert!(read_links(&a.project()).contains_key("c2"));
    assert_eq!(read_book(&a.free()).gone.len(), 1);
}
