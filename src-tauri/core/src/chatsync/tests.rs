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
            ("GET", "/api/v1/folders/") => Resp::json(200, &Value::Array(s.folders.clone())),
            ("POST", "/api/v1/folders/") => {
                s.seq += 1;
                let f = json!({ "id": format!("f{}", s.seq), "name": req.json()["name"], "parent_id": null });
                s.folders.push(f.clone());
                Resp::json(200, &f)
            }
            ("GET", p) if p.starts_with("/api/v1/chats/list") => {
                let mut root: Vec<Value> = s.chats.iter().filter(|c| c["folder_id"].is_null()).cloned().collect();
                root.sort_by_key(|c| -c["updated_at"].as_i64().unwrap_or(0));
                let page = page_of(p);
                Resp::json(200, &Value::Array(root.iter().skip((page - 1) * 60).take(60).map(list_item).collect()))
            }
            ("GET", p) if p.starts_with("/api/v1/chats/folder/") => {
                let fid = p.trim_start_matches("/api/v1/chats/folder/").split('/').next().unwrap_or("").to_string();
                let mut list: Vec<Value> = s.chats.iter().filter(|c| js_string(&c["folder_id"]) == fid).cloned().collect();
                list.sort_by_key(|c| -c["updated_at"].as_i64().unwrap_or(0));
                let page = page_of(p);
                Resp::json(200, &Value::Array(list.iter().skip((page - 1) * 10).take(10).map(list_item).collect()))
            }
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
                None => Resp::json(404, &json!({})),
            },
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
    free: tempfile::TempDir,
    project: tempfile::TempDir,
    busy: Arc<Mutex<Option<String>>>,
    reloaded: Arc<Mutex<Vec<String>>>,
}

fn device(o: &Owui) -> Device {
    let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
    ask.set_base(&o.server.url);
    ask.set_token("tok");
    let sync = ChatSync::new(ask, Arc::new(|| "ask-tfbern".to_string()));
    let (free, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (f, p) = (free.path().to_string_lossy().to_string(), project.path().to_string_lossy().to_string());
    let busy: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let reloaded: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let (b, r) = (busy.clone(), reloaded.clone());
    sync.set_hooks(Hooks {
        scopes: Arc::new(move || vec![Scope { folder: f.clone(), project: None }, Scope { folder: p.clone(), project: Some("Modul 293".into()) }]),
        busy: Arc::new(move |_f, id| b.lock().as_deref() == Some(id)),
        reload: Arc::new(move |_f, id| r.lock().push(id.to_string())),
        changed: Arc::new(|| {}),
    });
    Device { sync, free, project, busy, reloaded }
}

impl Device {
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
