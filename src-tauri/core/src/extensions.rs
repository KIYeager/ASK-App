//! Aufrufe der Oberfläche für Kataloge von Skills (ENTSCHEIDE E71): `catalog:*`. Mods gibt es nicht mehr (E121).

use crate::app::App;
use crate::catalog::{parse_source, Source};
use crate::{settings, util::js_string};
use serde_json::{json, Value};
use std::sync::Arc;

/// Kataloge, die immer da sind (app-config.json «kataloge»), sonst diese
const DEFAULT_CATALOGS: &[&str] = &["KIYeager/ASK-Erweiterungen", "anthropics/skills"];

fn fail(reason: impl Into<String>) -> Value {
    json!({ "ok": false, "reason": reason.into() })
}

fn s(a: &[Value], i: usize) -> String {
    a.get(i).map(js_string).unwrap_or_default()
}

/// Mitgelieferte und eigene Kataloge: [{ repo, eigen }]
pub fn catalogs() -> Vec<Value> {
    let fixed: Vec<String> = settings::app_config()["kataloge"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_else(|| DEFAULT_CATALOGS.iter().map(|x| x.to_string()).collect());
    let own: Vec<String> = settings::get("kataloge").as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let mut out: Vec<Value> = fixed.iter().map(|r| json!({ "repo": r, "eigen": false })).collect();
    for r in own {
        if !fixed.iter().any(|f| f.eq_ignore_ascii_case(&r)) {
            out.push(json!({ "repo": r, "eigen": true }));
        }
    }
    out
}

impl App {
    fn changed_skills(&self) {
        self.send_ui("memory:changed", json!({})); // Skills-Liste neu laden
        self.push_state();
    }

    async fn install_entry(&self, src: &Source, path: &str) -> Value {
        let prepared = match crate::catalog::prepare(&self.catalog, src, path).await {
            Ok(p) => p,
            Err(e) => return fail(e.to_string()),
        };
        match crate::catalog::install(prepared, &self.knowledge.skills, &self.confirm_fn(), false, &src.repo_name()).await {
            Ok(v) => {
                if v["ok"] == true { self.changed_skills(); }
                v
            }
            Err(e) => fail(e.to_string()),
        }
    }

    /// `Some(Ergebnis)` für die Kanäle dieses Moduls, sonst `None`
    pub(crate) async fn handle_extensions(self: &Arc<Self>, channel: &str, a: &[Value]) -> Option<Result<Value, String>> {
        Some(Ok(match channel {
            // Eigene Kataloge setzen (Liste) oder nur lesen
            "catalog:sources" => {
                if let Some(list) = a.first().and_then(Value::as_array) {
                    let mut own: Vec<String> = Vec::new();
                    for r in list.iter().map(js_string) {
                        match parse_source(&r) {
                            Ok(src) if src.path.is_empty() => { if !own.iter().any(|o| o.eq_ignore_ascii_case(&src.repo_name())) { own.push(src.repo_name()); } }
                            Ok(_) => return Some(Ok(fail("Ein Katalog ist ein ganzes Repository, z. B. anthropics/skills."))),
                            Err(e) => return Some(Ok(fail(e.to_string()))),
                        }
                    }
                    settings::set(json!({ "kataloge": own.into_iter().take(20).collect::<Vec<_>>() }));
                }
                json!({ "ok": true, "catalogs": catalogs() })
            }
            "catalog:list" => match parse_source(&s(a, 0)) {
                Ok(src) => match self.catalog.list(&src).await {
                    Ok(entries) => {
                        let own: Vec<String> = self.knowledge.skills.list_own().into_iter().map(|x| x.slug).collect();
                        let entries: Vec<Value> = entries.into_iter().map(|e| {
                            let mut v = json!(e);
                            v["installiert"] = json!(own.contains(&e.name));
                            v
                        }).collect();
                        json!({ "ok": true, "entries": entries })
                    }
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e.to_string()),
            },
            "catalog:install" => match parse_source(&s(a, 0)) {
                Ok(src) => {
                    if s(a, 1) != "skill" {
                        return Some(Ok(fail(crate::catalog::NO_MODS)));
                    }
                    self.install_entry(&src, &s(a, 2)).await
                }
                Err(e) => fail(e.to_string()),
            },
            // Link auf einen Skill oder einen ganzen Katalog
            "catalog:link" => match parse_source(&s(a, 0)) {
                Ok(src) => match self.catalog.resolve(&src).await {
                    Ok(found) if found.is_empty() => fail("Unter diesem Link liegt kein Skill (SKILL.md)."),
                    Ok(found) if found.len() == 1 => self.install_entry(&src, &found[0].1).await,
                    Ok(found) => json!({ "ok": true, "choose": found.iter().map(|(k, p)| json!({ "kind": k, "path": p })).collect::<Vec<_>>(), "repo": src.repo_name() }),
                    Err(e) => fail(e.to_string()),
                },
                Err(e) => fail(e.to_string()),
            },
            _ => return None,
        }))
    }
}
