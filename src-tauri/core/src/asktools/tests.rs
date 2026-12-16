//! Tests mit einem Nachbau von Open WebUI 0.13.5: Werkzeugliste, Aufgabe im Hintergrund, Stand im Chat
//! (`output` mit `function_call`/`function_call_output`, `statusHistory`), Fehler, Freigabe und Zeitüberschreitung.

use super::*;
use crate::askapi::test_http::{serve, Req, Resp, TestServer};
use crate::host::Confirmed;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Liste wie `/api/v1/tools/` für ein Konto: Python-Werkzeug, OpenAPI-Server, MCP-Server, Flux
fn tool_list() -> Value {
    json!([
        { "id": "tfbern_dokumente", "name": "TF Bern Dokumente", "meta": { "description": "Reglemente und Merkblätter" }, "specs": [
            { "name": "dokumente_suchen", "description": "Sucht in den Dokumenten der TF Bern",
              "parameters": { "type": "object", "properties": { "frage": { "type": "string" } }, "required": ["frage"] } } ] },
        { "id": "server:netbox", "name": "NetBox", "meta": { "description": "IPAM" }, "specs": [
            { "name": "get_device", "description": "Gerät mit IP und VLAN",
              "parameters": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] } },
            { "name": "suche", "description": "Volltextsuche" } ] },
        { "id": "server:mcp:monitoring", "name": "Monitoring", "meta": { "description": "Zabbix" } },
        { "id": "server:mcp:ticket", "name": "Tickets", "authenticated": false },
        { "id": "flux_bild", "name": "Flux Bild", "specs": [{ "name": "bild_erstellen" }] },
        { "id": "ideogram_bild", "name": "Ideogram Bild", "specs": [{ "name": "ideogram_bild" }] },
        { "id": "alt", "name": "Alt", "is_active": false, "specs": [{ "name": "x" }] },
    ])
}

/// Die Funktionen aus ASK (`registry()`, gelesen von `describe` und `run`) und die Einstellungen `askTools` und
/// `askToolChats` gelten für den ganzen Prozess. Cargo führt Tests parallel aus: Jeder Test, der Werkzeuge anbietet,
/// ausführt, vergisst oder diese Einstellungen ändert, hält dieses Schloss bis zum Ende, sonst stören sie sich gegenseitig.
static GLOBAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) async fn exclusive() -> tokio::sync::MutexGuard<'static, ()> {
    GLOBAL.lock().await
}

pub(crate) struct Mock {
    pub(crate) server: TestServer,
    /// Kennung der Antwort aus der letzten Anfrage
    answer: Arc<Mutex<String>>,
    polls: Arc<AtomicUsize>,
}

/// Nachbau: `script` sind die Stände der Antwort, einer pro Abruf des Chats (der letzte bleibt). `running` im Stand
/// steuert `task_ids`. `start` ist die Antwort auf `/api/chat/completions`.
pub(crate) async fn mock(script: Vec<Value>, start: Resp) -> Mock {
    let answer = Arc::new(Mutex::new(String::new()));
    let polls = Arc::new(AtomicUsize::new(0));
    let (a, p) = (answer.clone(), polls.clone());
    let start = Arc::new(Mutex::new(Some(start)));
    let server = serve(move |req: &Req| {
        match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/api/v1/tools/") => Resp::json(200, &tool_list()),
            ("GET", "/api/v1/tools/id/server%3Amcp%3Amonitoring/specs") => Resp::json(200, &json!({ "specs": [{ "name": "host_status", "description": "Status eines Hosts" }] })),
            ("GET", "/api/models") => Resp::json(200, &json!({ "data": [
                { "id": "ask-tfbern", "name": "ASK TFBern", "info": { "meta": { "toolIds": ["server:netbox", "flux_bild", "gibt_es_nicht"] } } },
                { "id": "ask-tfbern-beta", "name": "ASK TFBern (Beta)" } ] })),
            ("POST", "/api/chat/completions") => {
                *a.lock() = str_of(&req.json(), "id");
                start.lock().take().unwrap_or_else(|| Resp::json(200, &json!({ "status": true, "task_ids": ["t2"], "chat_id": "c1" })))
            }
            ("GET", "/api/v1/chats/c1") => {
                let n = p.fetch_add(1, Ordering::SeqCst);
                let mut m = script.get(n).or(script.last()).cloned().unwrap_or(json!({}));
                let running = m.get("running").cloned().unwrap_or(json!(true)) == json!(true);
                if let Some(o) = m.as_object_mut() { o.remove("running"); }
                let id = a.lock().clone();
                Resp::json(200, &json!({ "id": "c1", "chat": { "history": { "messages": { id: m } } }, "task_ids": if running { json!(["t1"]) } else { json!([]) } }))
            }
            ("POST", "/api/tasks/chat/c1/stop") => Resp::json(200, &json!({ "status": true })),
            ("DELETE", "/api/v1/chats/c1") => Resp::json(200, &json!(true)),
            ("POST", p) if p.starts_with("/api/v1/chats/c1/messages/") && p.ends_with("/resolve") => Resp::json(200, &json!({ "status": true, "task_ids": ["t3"] })),
            _ => Resp::json(404, &json!({ "detail": "Not Found" })),
        }
    }).await;
    Mock { server, answer, polls }
}

pub(crate) fn started() -> Resp {
    Resp::json(200, &json!({ "status": true, "task_ids": ["t1"], "chat_id": "c1" }))
}

pub(crate) async fn tools_for(m: &Mock) -> AskTools {
    let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
    ask.set_base(&m.server.url);
    ask.set_token("tok");
    ask.load_models().await.unwrap();
    let t = AskTools::new(ask, Arc::new(|| "ask-tfbern".to_string())).with_poll_ms(10);
    t.discover().await;
    t
}

fn ctx() -> (RunCtx, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    (RunCtx { on_progress: Some(Arc::new(move |t: &str| s.lock().push(t.to_string()))), ..Default::default() }, seen)
}

pub(crate) fn call(id: &str, name: &str, args: &str, status: &str) -> Value {
    json!({ "type": "function_call", "id": format!("fc_{id}"), "call_id": id, "name": name, "arguments": args, "status": status })
}

pub(crate) fn output(id: &str, text: &str) -> Value {
    json!({ "type": "function_call_output", "id": format!("fco_{id}"), "call_id": id, "output": [{ "type": "input_text", "text": text }], "status": "completed" })
}

#[test]
fn liste_aus_ask() {
    let tools = parse_tools(&tool_list());
    let ids: Vec<&str> = tools.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, vec!["tfbern_dokumente", "server:netbox", "server:mcp:monitoring", "server:mcp:ticket"], "Bildwerkzeuge (eigener Weg) und abgeschaltete fehlen");
    assert!(tools[3].needs_login && !tools[2].needs_login);
    let f = functions_of(&tools[..3], &parameters_of(&tool_list()));
    let keys: Vec<&str> = f.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(keys, vec!["ask__dokumente_suchen", "ask__get_device", "ask__suche", "ask__monitoring"]);
    assert_eq!(f[1].parameters["required"], json!(["name"]), "echte Parameter von NetBox");
    assert_eq!(f[2].parameters, json!({ "type": "object", "properties": {} }), "ohne Parameter: leeres Objekt");
    assert!(f[3].is_task() && f[3].parameters["required"] == json!(["auftrag"]), "MCP: Auftrag in Worten");
    assert!(f.iter().all(|x| x.key.len() <= 64 && x.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')));
    // Gleiche Funktionsnamen in zwei Werkzeugen bekommen das Werkzeug davor
    let two = parse_tools(&json!([{ "id": "a", "specs": [{ "name": "suche" }] }, { "id": "server:b", "specs": [{ "name": "suche" }] }]));
    let keys: Vec<String> = functions_of(&two, &HashMap::new()).into_iter().map(|x| x.key).collect();
    assert_eq!(keys, vec!["ask__a__suche", "ask__b__suche"]);
    assert_eq!(parse_tools(&json!({ "items": tool_list() })).len(), 4);
}

#[tokio::test]
async fn vorgaben_des_modells_und_auswahl_im_chat() {
    let _global = exclusive().await;
    let m = mock(vec![], started()).await;
    let t = tools_for(&m).await;
    assert_eq!(t.tools().iter().find(|x| x.mcp && !x.needs_login).unwrap().functions, vec![("host_status".to_string(), "Status eines Hosts".to_string())], "Funktionen eines MCP-Servers");
    crate::settings::set(json!({ "askTools": true }));
    assert_eq!(t.active("ask-tfbern", &json!({})), vec!["server:netbox"], "Vorgabe des Modells; Flux hat seinen eigenen Weg, Unbekanntes fällt weg");
    assert!(t.active("ask-tfbern-beta", &json!({})).is_empty(), "Modell ohne Vorgaben");
    assert_eq!(t.active("ask-tfbern", &json!({ "server:netbox": false, "tfbern_dokumente": true })), vec!["tfbern_dokumente"]);
    assert!(t.active("ask-tfbern", &json!({ "server:mcp:ticket": true, "server:netbox": false })).is_empty(), "MCP ohne Anmeldung bleibt aus");
    assert!(t.active("ask-tfbern", &json!({ "fremd": true, "server:netbox": false })).is_empty(), "nur was ASK anbietet");
    let ui = t.ui_list("ask-tfbern", &json!({}));
    assert_eq!(ui[1]["id"], "server:netbox");
    assert!(ui[1]["standard"] == true && ui[1]["an"] == true && ui[0]["an"] == false);
    let specs = t.specs(&t.active("ask-tfbern", &json!({ "server:mcp:monitoring": true })));
    let names: Vec<&str> = specs.iter().map(|s| s["function"]["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["ask__get_device", "ask__suche", "ask__monitoring"]);
    assert!(specs[2]["function"]["description"].as_str().unwrap().contains("host_status"));
    assert!(t.hint(&["server:netbox".into()]).contains("NetBox"));
    crate::settings::set(json!({ "askTools": false }));
    assert!(t.active("ask-tfbern", &json!({ "tfbern_dokumente": true })).is_empty(), "Einstellung aus: keine Werkzeuge");
    crate::settings::set(json!({ "askTools": true }));
    t.forget();
    assert!(t.tools().is_empty() && t.specs(&["server:netbox".into()]).is_empty());
    // Kein Token, keine Valves: die App schickt nur ihr Token an ASK und sieht keine Zugangsdaten der Werkzeuge
    assert!(m.server.reqs.lock().iter().all(|r| r.headers.get("authorization").is_some_and(|h| h == "Bearer tok")));
}

#[tokio::test]
async fn netbox_laeuft_in_ask_mit_eigener_anfrage() {
    let _global = exclusive().await;
    let script = vec![
        json!({ "content": "", "done": false, "statusHistory": [{ "description": "Frage NetBox ab", "done": false }] }),
        json!({ "content": "", "done": false, "output": [call("x1", "get_device", "{\"name\":\"server-01\"}", "in_progress")] }),
        json!({ "content": "", "done": false, "output": [call("x1", "get_device", "{\"name\":\"server-01\"}", "completed"),
            output("x1", "{\"name\":\"server-01\",\"ip\":\"192.0.2.44/24\",\"vlan\":\"120\",\"site\":\"Standort A\"}")] }),
    ];
    let m = mock(script, started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let (c, seen) = ctx();
    let r = t.run("ask__get_device", &json!({ "name": "server-01" }), &c).await;
    assert!(r.ok, "{}", r.output);
    assert!(r.output.contains("Ergebnis von «NetBox (get_device)» aus ASK") && r.output.contains("192.0.2.44/24") && r.output.contains("120"), "{}", r.output);
    let d = r.display.clone().unwrap();
    assert!(d.contains("Werkzeug: NetBox (get_device) (ASK)") && d.contains("Parameter: {\"name\":\"server-01\"}") && d.contains("Standort A"), "{d}");
    assert!(seen.lock().iter().any(|s| s.starts_with("Frage NetBox ab")), "Fortschritt: {:?}", seen.lock());
    assert!(seen.lock().iter().any(|s| s.starts_with("NetBox: Frage NetBox ab")), "Status aus ASK: {:?}", seen.lock());
    assert_eq!(describe("ask__get_device", &json!({ "name": "server-01" })), Some(("ASK: NetBox".to_string(), "get_device: server-01".to_string())));
    let reqs = m.server.reqs.lock().clone();
    let sent = reqs.iter().find(|r| r.path == "/api/chat/completions").unwrap().json();
    assert_eq!(sent["tool_ids"], json!(["server:netbox"]), "nur dieses Werkzeug");
    assert!(sent.get("tools").is_none(), "ohne Werkzeuge der App, sonst führt ASK nichts aus");
    assert!(sent["parent_id"].is_null() && sent["user_message"]["role"] == "user" && sent["session_id"].is_string());
    assert_eq!(sent["id"], json!(m.answer.lock().clone()));
    assert!(js_string(&sent["messages"][1]["content"]).contains("get_device") && js_string(&sent["messages"][1]["content"]).contains("\"name\":\"server-01\""));
    assert!(reqs.iter().any(|r| r.method == "POST" && r.path == "/api/tasks/chat/c1/stop"), "Aufgabe angehalten, sobald das Ergebnis da ist");
    assert!(reqs.iter().any(|r| r.method == "DELETE" && r.path == "/api/v1/chats/c1"), "kurzer Chat gelöscht");
    assert!(!js_string(&crate::settings::get(LEFTOVER_KEY)).contains("c1"), "nichts bleibt liegen");
    assert_eq!(m.polls.load(Ordering::SeqCst), 3, "fertig beim ersten Ergebnis, ohne auf die Antwort des Modells zu warten");
}

#[tokio::test]
async fn mcp_server_mit_auftrag() {
    let _global = exclusive().await;
    let script = vec![json!({ "done": true, "running": false, "content": "server-01 ist erreichbar, Last 12 %.", "output": [
        call("m1", "monitoring_host_status", "{\"host\":\"server-01\"}", "completed"), output("m1", "up, load 0.12"),
        { "type": "message", "content": [{ "type": "output_text", "text": "server-01 ist erreichbar, Last 12 %." }] } ] })];
    let m = mock(script, started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:mcp:monitoring".into()]);
    let (c, _) = ctx();
    let r = t.run("ask__monitoring", &json!({ "auftrag": "Status von server-01" }), &c).await;
    assert!(r.ok, "{}", r.output);
    assert!(r.output.contains("monitoring_host_status") && r.output.contains("up, load 0.12") && r.output.contains("Zusammenfassung von ASK:\nserver-01 ist erreichbar"), "{}", r.output);
    let sent = m.server.reqs.lock().iter().find(|r| r.path == "/api/chat/completions").unwrap().json();
    assert_eq!(sent["tool_ids"], json!(["server:mcp:monitoring"]));
    assert!(js_string(&sent["messages"][1]["content"]).contains("Status von server-01"));
    assert!(!t.run("ask__monitoring", &json!({ "auftrag": " " }), &c).await.ok, "leerer Auftrag");
}

#[tokio::test]
async fn fehler_des_werkzeugs_verstaendlich() {
    let _global = exclusive().await;
    let script = vec![json!({ "done": true, "running": false, "output": [call("e1", "get_device", "{\"name\":\"x\"}", "completed"),
        output("e1", "Error: NetBox antwortet nicht (Timeout nach 10 s)")] })];
    let m = mock(script, started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let (c, _) = ctx();
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok);
    assert!(r.output.contains("meldet einen Fehler") && r.output.contains("NetBox antwortet nicht"), "{}", r.output);
    assert!(r.summary.contains("NetBox antwortet nicht"));

    // Fehler der ganzen Antwort in ASK (z. B. LiteLLM)
    let m = mock(vec![json!({ "done": true, "running": false, "error": { "content": "litellm.APIConnectionError: Timeout on reading data from socket" } })], started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.output.contains("hat nicht funktioniert") && r.output.contains("Timeout on reading data"), "{}", r.output);
    assert!(m.server.reqs.lock().iter().any(|r| r.method == "DELETE"), "Chat auch bei Fehler gelöscht");

    // Kein Recht (ASK lehnt ab)
    let m = mock(vec![], Resp::json(403, &json!({ "detail": "Zugriff verweigert" }))).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.output.contains("erlaubt deinem Konto dieses Werkzeug nicht"), "{}", r.output);

    // Modell in ASK ruft das Werkzeug nicht auf
    let m = mock(vec![json!({ "done": true, "running": false, "content": "Das kann ich nicht." })], started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.output.contains("nicht aufgerufen") && r.output.contains("Das kann ich nicht."), "{}", r.output);

    // Werkzeug nicht (mehr) angeboten
    assert!(!t.run("ask__gibt_es_nicht", &json!({}), &c).await.ok);
}

#[tokio::test]
async fn werkzeug_antwortet_nicht() {
    let _global = exclusive().await;
    let m = mock(vec![json!({ "done": false, "statusHistory": [{ "description": "Frage NetBox ab" }] })], started()).await;
    let ask = Arc::new(AskSession::with_client(crate::askapi::test_http::client()));
    ask.set_base(&m.server.url);
    ask.set_token("tok");
    let t = AskTools::new(ask, Arc::new(|| "ask-tfbern".to_string())).with_poll_ms(10).with_timeout(Duration::from_millis(300));
    t.discover().await;
    t.specs(&["server:netbox".into()]);
    let (c, _) = ctx();
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.output.contains("kein Ergebnis") && r.output.contains("antwortet vielleicht nicht"), "{}", r.output);
    let reqs = m.server.reqs.lock().clone();
    assert!(reqs.iter().any(|r| r.path == "/api/tasks/chat/c1/stop") && reqs.iter().any(|r| r.method == "DELETE"), "angehalten und aufgeräumt");
}

#[tokio::test]
async fn stopp_haelt_auch_ask_an() {
    let _global = exclusive().await;
    let m = mock(vec![json!({ "done": false })], started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let (c, _) = ctx();
    let sig = c.signal.clone();
    tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(80)).await; sig.cancel(); });
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.summary == "abgebrochen");
    assert!(m.server.reqs.lock().iter().any(|r| r.path == "/api/tasks/chat/c1/stop"));
}

#[tokio::test]
async fn freigabe_in_ask() {
    let _global = exclusive().await;
    let script = vec![
        json!({ "done": false, "running": false, "output": [call("p1", "get_device", "{\"name\":\"x\"}", "pending")] }),
        json!({ "done": false, "running": false, "output": [call("p1", "get_device", "{\"name\":\"x\"}", "pending")] }),
        json!({ "done": true, "running": false, "output": [call("p1", "get_device", "{\"name\":\"x\"}", "completed"), output("p1", "ip 10.0.0.1")] }),
    ];
    let m = mock(script, started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let asked = Arc::new(AtomicUsize::new(0));
    let a2 = asked.clone();
    let c = RunCtx { confirm: Some(Arc::new(move |_m, _d, _o| { a2.fetch_add(1, Ordering::SeqCst); Box::pin(async { Confirmed { ok: true, checked: false } }) })), ..Default::default() };
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(r.ok, "{}", r.output);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "einmal gefragt");
    let resolve = m.server.reqs.lock().iter().find(|r| r.path.ends_with("/resolve")).cloned().unwrap();
    assert_eq!(resolve.json(), json!({ "call_id": "p1", "action": "approve" }));

    // Abgelehnt: das Werkzeug läuft nicht
    let m = mock(vec![json!({ "done": false, "running": false, "output": [call("p1", "get_device", "{}", "pending")] })], started()).await;
    let t = tools_for(&m).await;
    t.specs(&["server:netbox".into()]);
    let c = RunCtx { confirm: Some(Arc::new(|_m, _d, _o| Box::pin(async { Confirmed::default() }))), ..Default::default() };
    let r = t.run("ask__get_device", &json!({ "name": "x" }), &c).await;
    assert!(!r.ok && r.output.contains("nicht freigegeben"), "{}", r.output);
    assert_eq!(m.server.reqs.lock().iter().find(|r| r.path.ends_with("/resolve")).unwrap().json()["action"], "reject");
}

#[test]
fn ergebnis_aus_aelterem_format_und_quellen() {
    let m = json!({ "content": "<details type=\"tool_calls\" done=\"true\" id=\"c1\" name=\"dokumente_suchen\" arguments=\"{&quot;frage&quot;:&quot;Absenzen&quot;}\" result=\"&quot;Absenzen: Art. 12&quot;\">\n<summary>Werkzeug</summary>\n</details>\nSiehe Art. 12.",
        "sources": [{ "source": { "name": "Reglement.pdf" }, "document": ["Art. 12 Absenzen"] }] });
    let calls = calls_of(&m);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].name, "dokumente_suchen");
    assert_eq!(calls[0].arguments, "{\"frage\":\"Absenzen\"}");
    assert_eq!(calls[0].result.as_deref(), Some("Absenzen: Art. 12"));
    assert_eq!(said_of(&m), "Siehe Art. 12.");
    assert_eq!(sources_of(&m), vec!["[Reglement.pdf] Art. 12 Absenzen".to_string()]);
    assert!(same_args("{\"frage\":\"Absenzen\"}", &json!({ "frage": "Absenzen" })) && !same_args("{\"frage\":\"x\"}", &json!({ "frage": "Absenzen" })));
}

#[test]
fn kein_werkzeug_faellt_weg_auch_bei_vielen_funktionen() {
    // Ein Werkzeugserver mit sehr vielen Funktionen und kleinere Werkzeuge; NetBox zuletzt
    let specs = |prefix: &str, n: usize| (0..n).map(|i| json!({ "name": format!("{prefix}_{i}"), "description": "x" })).collect::<Vec<_>>();
    let list = json!([
        { "id": "ask_usertools", "name": "ASK-UserTools", "specs": specs("user", 5) },
        { "id": "moodle", "name": "Moodle", "specs": specs("moodle", 14) },
        { "id": "server:proxmox", "name": "Virtualisierung", "specs": specs("proxmox", 120) },
        { "id": "server:netbox", "name": "NetBox", "specs": [{ "name": "get_device", "description": "Gerät" }, { "name": "proxmox", "description": "heisst wie ein Werkzeug" }] },
    ]);
    let tools = parse_tools(&list);
    let f = functions_of(&tools, &parameters_of(&list));
    assert!(f.len() <= MAX_FUNCTIONS);
    let keys: Vec<&str> = f.iter().map(|x| x.key.as_str()).collect();
    assert!(keys.contains(&"ask__get_device"), "NetBox ist dabei: {keys:?}");
    assert!(keys.contains(&"ask__proxmox") && f.iter().find(|x| x.key == "ask__proxmox").unwrap().is_task(), "Proxmox als Auftrag");
    assert!(keys.contains(&"ask__netbox__proxmox"), "gleicher Name wie ein Auftrag bekommt das Werkzeug davor: {keys:?}");
    assert!(keys.contains(&"ask__moodle_0") && keys.contains(&"ask__user_4"), "kleine Werkzeuge bleiben einzeln");
    for t in &tools {
        assert!(f.iter().any(|x| x.tool_id == t.id), "{} fehlt", t.name);
    }
    // Zu viele kleine zusammen: die grössten werden zum Auftrag, bis alles passt
    let many: Vec<Value> = (0..5).map(|k| json!({ "id": format!("t{k}"), "name": format!("T{k}"), "specs": specs(&format!("f{k}"), 12) })).collect();
    let tools = parse_tools(&Value::Array(many));
    let f = functions_of(&tools, &HashMap::new());
    assert!(f.len() <= MAX_FUNCTIONS && tools.iter().all(|t| f.iter().any(|x| x.tool_id == t.id)), "{}", f.len());
}
