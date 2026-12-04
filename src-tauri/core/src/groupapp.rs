//! Aufrufe der Oberfläche für Kanäle (ENTSCHEIDE E109, E127; im Code weiter «groups»): `groups:*`. Die Kanäle selbst
//! liegen in ASK (groups.rs);
//! hier entstehen der Ordner der Gruppe, das gemeinsame Dokument und die Antworten von ASK auf `@ASK`.

use crate::app::{safe_folder_name, App};
use crate::groups::{ask_prompt, mentions_ask, Groups, NoteStore};
use crate::util::{js_string, str_of, take_chars, truthy};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fail(reason: impl Into<String>) -> Value {
    json!({ "ok": false, "reason": reason.into() })
}

fn s(a: &[Value], i: usize) -> String {
    a.get(i).map(js_string).unwrap_or_default()
}

fn ids(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().map(js_string).filter(|x| !x.is_empty()).take(100).collect()).unwrap_or_default()
}

/// Ordner aller Gruppen
pub fn groups_dir() -> PathBuf {
    App::project_base().join("Gruppen")
}

/// `.ask/gruppe.json` eines Ordners
pub fn read_info(folder: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(folder).join(crate::groups::FILE)).ok()?).ok()?;
    (!str_of(&v, "channel").is_empty()).then_some(v)
}

fn write_info(folder: &Path, info: &Value) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join(".ask"))?;
    std::fs::write(folder.join(crate::groups::FILE), serde_json::to_string_pretty(info).unwrap_or_default())
}

/// Ordner der Gruppe (schon da: aus gruppe.json gefunden)
fn folder_of(channel: &str) -> Option<PathBuf> {
    std::fs::read_dir(groups_dir()).ok()?.flatten().map(|e| e.path()).find(|p| read_info(&p.to_string_lossy()).is_some_and(|i| str_of(&i, "channel") == channel))
}

fn new_folder(name: &str) -> PathBuf {
    let base = groups_dir();
    let n = { let n = safe_folder_name(name); if n.is_empty() { "Kanal".to_string() } else { n } };
    let mut target = base.join(&n);
    let mut i = 2;
    while target.exists() {
        target = base.join(format!("{n} ({i})"));
        i += 1;
    }
    target
}

impl App {
    pub(crate) fn group_api(&self) -> Groups {
        Groups::new(self.ask.clone())
    }

    /// Ablage für Dokumente von Gruppen (docsync), einmal beim Start
    pub(crate) fn init_groups(&self) {
        let ask = self.ask.clone();
        let Ok(rt) = tokio::runtime::Handle::try_current() else { return };
        crate::docsync::set_note_factory(Arc::new(move |note: &str, me: &str, local: PathBuf| {
            Box::new(NoteStore::new(rt.clone(), ask.clone(), note, me, local)) as Box<dyn crate::docsync::Store>
        }));
    }

    async fn my_name(&self) -> String {
        crate::docsync::display_name(self.group_api().me().await.ok().map(|m| m.1))
    }

    /// Ordner und Dokument der Gruppe bereitstellen (anlegen, wenn sie neu auf diesem Laptop ist)
    async fn prepare_group(self: &Arc<Self>, id: &str) -> Result<(PathBuf, Value), String> {
        let api = self.group_api();
        let g = api.info(id).await.map_err(|e| e.to_string())?;
        let name = str_of(&g, "name");
        let folder = folder_of(id).unwrap_or_else(|| new_folder(&name));
        std::fs::create_dir_all(&folder).map_err(|e| format!("Der Ordner des Kanals lässt sich nicht anlegen: {e}"))?;
        let mut info = read_info(&folder.to_string_lossy()).unwrap_or_else(|| json!({ "channel": id }));
        info["name"] = json!(name);
        let project = folder.to_string_lossy().to_string();
        // Dokument: angeheftete Note suchen; fehlt sie (Gruppe im Browser angelegt), jetzt anlegen
        let mut note = str_of(&info, "note");
        // Liess sich nicht nachsehen, ob die Gruppe schon ein Dokument hat (Netz, Überlast), wird keines angelegt: Sonst
        // hätte die Gruppe nach einem einzigen Aussetzer zwei, und die Mitglieder schrieben in verschiedene
        let mut unknown = false;
        if note.is_empty() {
            match api.find_note(id).await {
                Ok(found) => note = found.unwrap_or_default(),
                Err(e) => {
                    unknown = true;
                    info["fehler"] = json!(format!("Das Dokument des Kanals liess sich gerade nicht suchen ({e}). Öffne den Kanal später nochmals."));
                }
            }
        }
        if unknown {
            // ohne Dokument weiter; beim nächsten Öffnen wieder suchen
        } else if note.is_empty() {
            let members: Vec<String> = api.members(id).await.unwrap_or_default().iter().map(|m| str_of(m, "id")).collect();
            let content = format!("# {name}\n\nGemeinsames Dokument des Kanals.\n");
            match api.create_note(id, &name, &members, &content).await {
                Ok(n) => {
                    // Gleich merken: Scheitert das Teilen, legt das nächste Öffnen keine zweite Note an (E111)
                    note = n.clone();
                    info["note"] = json!(n);
                    let _ = write_info(&folder, &info);
                    match crate::docs::create(&project, &name, &content) {
                        Ok(rel) => {
                            let who = self.my_name().await;
                            let (p, r, nn) = (project.clone(), rel.clone(), n.clone());
                            let shared = tokio::task::spawn_blocking(move || crate::docsync::share_note(&p, &r, &who, &nn)).await;
                            if let Some(e) = match shared { Ok(Ok(_)) => None, Ok(Err(e)) => Some(e.to_string()), Err(e) => Some(e.to_string()) } {
                                info["fehler"] = json!(format!("Das Dokument des Kanals liess sich noch nicht abgleichen: {e}"));
                            }
                        }
                        Err(e) => info["fehler"] = json!(format!("Das Dokument liess sich nicht anlegen: {e}")),
                    }
                }
                Err(e) => info["fehler"] = json!(e.to_string()),
            }
        } else if crate::docsync::note_path(&project, &note).is_none() && !crate::docsync::note_path_any(&note) {
            let title = api.note_title(&note).await.unwrap_or_else(|_| name.clone());
            let who = self.my_name().await;
            let (p, nn) = (project.clone(), note.clone());
            let r = tokio::task::spawn_blocking(move || crate::docsync::join_note(&p, &nn, &title, &who)).await.map_err(|e| e.to_string())?;
            if let Err(e) = r {
                info["fehler"] = json!(format!("Das Dokument des Kanals lässt sich nicht öffnen: {e}"));
            }
        }
        info["note"] = json!(note);
        info["doc"] = json!(crate::docsync::note_path(&project, &note).unwrap_or_default());
        write_info(&folder, &info).map_err(|e| e.to_string())?;
        Ok((folder, info))
    }

    /// `@ASK`: der Agent dieser App arbeitet im Ordner der Gruppe und schickt seine Antwort an alle
    /// Liefert die Kennung des Chats «Gruppe: …», in dem ASK arbeitet.
    async fn ask_in_group(self: &Arc<Self>, id: &str, who: &str, text: &str) -> Result<String, String> {
        let (folder, info) = self.prepare_group(id).await?;
        let project = folder.to_string_lossy().to_string();
        let name = str_of(&info, "name");
        let history = self.group_api().messages(id).await.unwrap_or_default();
        let prompt = ask_prompt(&name, &history, who, text, &str_of(&info, "doc"));
        let a = self.background_agent(&project, &format!("Kanal: {name}"), Some(&str_of(&info, "chat"))).await.map_err(|e| e.to_string())?;
        // Modell der Gruppe (E111): leer heisst das in der App gewählte
        a.set_model_override(&str_of(&info, "model"));
        if a.running() {
            return Err("ASK arbeitet in diesem Kanal gerade schon. Schreib @ASK nochmals, wenn die Antwort da ist.".into());
        }
        let mut info2 = info.clone();
        info2["chat"] = json!(a.chat_id());
        let _ = write_info(&folder, &info2);
        // Nach dem Auftrag die Antwort in die Gruppe schicken (einmal)
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let armed = done.clone();
        // Nur Antworten dieses Auftrags zählen: Der Chat «Gruppe: …» bleibt über viele Fragen derselbe
        let from = a.messages().len();
        let (me, agent, gid) = (Arc::downgrade(self), Arc::downgrade(&a), id.to_string());
        a.events.on("event", move |e| {
            if e["type"] != "done" || done.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let (Some(app), Some(agent)) = (me.upgrade(), agent.upgrade()) else { return };
            let text = group_answer(&agent.messages(), from, truthy(&e["failed"]), truthy(&e["stopped"]));
            let gid = gid.clone();
            tokio::spawn(async move {
                let _ = app.group_api().post(&gid, &format!("🤖 ASK: {}", take_chars(text.trim(), 7900)), json!({ "ask_antwort": true })).await;
                app.send("groups:changed", json!({ "id": gid }));
            });
        });
        a.send(&prompt, vec![], json!({}));
        if a.messages().len() == from {
            // Der Auftrag hat nicht begonnen (es wird gerade etwas zurückgesetzt): Sonst ginge die Antwort auf die nächste
            // eigene Frage im Chat «Arbeit von ASK» ungefragt in die Gruppe
            armed.store(true, std::sync::atomic::Ordering::SeqCst);
            return Err("ASK kann in diesem Kanal gerade nicht antworten. Schreib @ASK gleich nochmals.".into());
        }
        self.send("chat:groups-changed", Value::Null);
        self.push_state();
        Ok(a.chat_id())
    }

    /// `Some(Ergebnis)` für die Kanäle dieses Moduls, sonst `None`
    // (group_answer steht unten: Text, der nach einem @ASK in die Gruppe geht)
    pub(crate) async fn handle_groups(self: &Arc<Self>, channel: &str, a: &[Value]) -> Option<Result<Value, String>> {
        let api = self.group_api();
        let r = |res: anyhow::Result<Value>| res.unwrap_or_else(|e| fail(e.to_string()));
        Some(Ok(match channel {
            "groups:list" => r(async {
                let list = api.list().await?;
                let me = api.me().await.map(|m| m.0).unwrap_or_default();
                Ok(json!({ "ok": true, "groups": list.iter().map(|g| {
                    let mut g = g.clone();
                    g["folder"] = json!(folder_of(&str_of(&g, "id")).map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
                    g["mine"] = json!(str_of(&g, "owner") == me);
                    g
                }).collect::<Vec<_>>() }))
            }.await),
            "groups:users" => r(async { Ok(json!({ "ok": true, "users": api.search_users(&s(a, 0)).await? })) }.await),
            "groups:members" => r(async { Ok(json!({ "ok": true, "members": api.members(&s(a, 0)).await? })) }.await),
            "groups:messages" => r(async {
                let me = api.me().await.map(|m| m.0).unwrap_or_default();
                Ok(json!({ "ok": true, "me": me, "messages": api.messages(&s(a, 0)).await? }))
            }.await),
            "groups:create" => {
                let name = s(a, 0);
                let users = ids(a.get(1));
                match api.create(&name, &users).await {
                    Ok(g) => match self.prepare_group(&str_of(&g, "id")).await {
                        Ok((folder, info)) => {
                            let open = self.open_folder(&folder.to_string_lossy(), &format!("Kanal: {}", str_of(&g, "name"))).await;
                            self.send("groups:changed", json!({ "id": g["id"] }));
                            json!({ "ok": true, "group": g, "folder": folder.to_string_lossy(), "doc": info["doc"], "warnung": info["fehler"], "open": open })
                        }
                        Err(e) => fail(e),
                    },
                    Err(e) => fail(e.to_string()),
                }
            }
            "groups:open" => match self.prepare_group(&s(a, 0)).await {
                Ok((folder, info)) => {
                    let open = self.open_folder(&folder.to_string_lossy(), &format!("Kanal: {}", str_of(&info, "name"))).await;
                    json!({ "ok": true, "folder": folder.to_string_lossy(), "doc": info["doc"], "name": info["name"], "chat": info["chat"], "model": info["model"], "warnung": info["fehler"], "open": open })
                }
                Err(e) => fail(e),
            },
            // Modell, mit dem ASK in dieser Gruppe antwortet (E111); leer: das in der App gewählte
            "groups:model" => match folder_of(&s(a, 0)) {
                Some(folder) => {
                    let mut info = read_info(&folder.to_string_lossy()).unwrap_or_else(|| json!({ "channel": s(a, 0) }));
                    info["model"] = json!(s(a, 1));
                    match write_info(&folder, &info) { Ok(()) => json!({ "ok": true }), Err(e) => fail(e.to_string()) }
                }
                None => fail("Öffne den Kanal zuerst einmal."),
            },
            "groups:add" => {
                let (id, users) = (s(a, 0), ids(a.get(1)));
                match api.add_members(&id, &users).await {
                    Ok(()) => {
                        // Das Dokument auch für die Neuen freigeben
                        if let Some(info) = folder_of(&id).and_then(|f| read_info(&f.to_string_lossy())) {
                            let all: Vec<String> = api.members(&id).await.unwrap_or_default().iter().map(|m| str_of(m, "id")).collect();
                            if !str_of(&info, "note").is_empty() {
                                let _ = api.share_note(&str_of(&info, "note"), &all).await;
                            }
                        }
                        json!({ "ok": true })
                    }
                    Err(e) => fail(e.to_string()),
                }
            }
            // Kanal löschen (E127): erst fragen, dann in ASK löschen; der Ordner auf dem Laptop bleibt, er fällt nur
            // aus der Liste der App (wie «Aus der Liste entfernen» bei Projekten)
            "groups:delete" => {
                let id = s(a, 0);
                let folder = folder_of(&id);
                let name = match api.info(&id).await {
                    Ok(g) => str_of(&g, "name"),
                    Err(_) => folder.as_ref().and_then(|f| read_info(&f.to_string_lossy())).map(|i| str_of(&i, "name")).unwrap_or_default(),
                };
                if folder.as_ref().is_some_and(|f| self.folder_busy(&f.to_string_lossy())) {
                    return Some(Ok(fail("ASK arbeitet gerade in diesem Kanal. Warte auf die Antwort oder halte ASK an (Esc), dann nochmals.")));
                }
                let title = if name.is_empty() { "Kanal löschen?".to_string() } else { format!("Kanal «{name}» löschen?") };
                let detail = "Der Kanal verschwindet mit allen Nachrichten für alle Mitglieder, auch im Browser und am Handy. \
Das lässt sich nicht rückgängig machen.\n\nDas gemeinsame Dokument bleibt als Notiz in ASK, der Ordner des Kanals auf diesem Laptop mit seinen Dateien auch.";
                if !self.confirm(&title, detail, crate::host::ConfirmOptions { danger: true, ..Default::default() }).await.ok {
                    return Some(Ok(json!({ "ok": false, "canceled": true })));
                }
                match api.delete(&id).await {
                    Ok(()) => {
                        if let Some(f) = folder {
                            self.forget_folder(&f.to_string_lossy());
                        }
                        self.send("groups:changed", json!({ "id": id, "deleted": true }));
                        json!({ "ok": true, "name": name })
                    }
                    Err(e) => fail(e.to_string()),
                }
            }
            "groups:send" => {
                let (id, text) = (s(a, 0), s(a, 1));
                match api.post(&id, &text, json!({})).await {
                    Ok(m) => {
                        let mut out = json!({ "ok": true, "message": m });
                        if mentions_ask(&text) {
                            let who = self.my_name().await;
                            match self.ask_in_group(&id, &who, &text).await {
                                Err(e) => out["warnung"] = json!(e),
                                Ok(chat) => {
                                    out["ask"] = json!(true);
                                    out["chat"] = json!(chat); // für «Arbeit von ASK», ohne die Gruppe neu zu öffnen
                                }
                            }
                        }
                        out
                    }
                    Err(e) => fail(e.to_string()),
                }
            }
            _ => return None,
        }))
    }
}

/// Was nach einem `@ASK` in die Gruppe geht: die letzte Antwort dieses Auftrags (Nachrichten ab `from`). Ist er
/// gescheitert oder wurde er angehalten, ohne dass eine Antwort da ist, sagt die Nachricht das, statt eine ältere
/// Antwort zu wiederholen.
pub(crate) fn group_answer(messages: &[Value], from: usize, failed: bool, stopped: bool) -> String {
    let answer = messages.iter().skip(from).rev()
        .find(|m| m["role"] == "assistant" && !js_string(&m["content"]).trim().is_empty())
        .map(|m| js_string(&m["content"])).unwrap_or_default();
    if stopped {
        return "ASK wurde angehalten und hat nicht fertig geantwortet. Fragt nochmals mit @ASK.".to_string();
    }
    if failed || answer.trim().is_empty() {
        return "ASK konnte gerade nicht antworten. Versucht es nochmals mit @ASK.".to_string();
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antwort_in_die_gruppe_nur_aus_diesem_auftrag() {
        let msgs = vec![
            json!({ "role": "user", "content": "erste Frage" }),
            json!({ "role": "assistant", "content": "Alte Antwort" }),
            json!({ "role": "user", "content": "zweite Frage" }),
            json!({ "role": "assistant", "content": "", "tool_calls": [] }),
        ];
        // Der zweite Auftrag scheitert ohne Antwort: nicht die alte Antwort nochmals schicken
        assert!(group_answer(&msgs, 2, true, false).contains("konnte gerade nicht antworten"));
        assert!(group_answer(&msgs, 2, false, false).contains("konnte gerade nicht antworten"));
        assert!(group_answer(&msgs, 2, false, true).contains("angehalten"));
        let mut ok = msgs.clone();
        ok.push(json!({ "role": "assistant", "content": "Neue Antwort" }));
        assert_eq!(group_answer(&ok, 2, false, false), "Neue Antwort");
    }
}
