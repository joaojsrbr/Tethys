//! Fonte complementar: guias da plataforma oficial da Kuro (`guide-server.aki-game.net`).
//!
//! Cada guia (escrito pela comunidade, publicado na plataforma da Kuro) traz `teammateRecommends`:
//! duas vagas ao lado do Resonator, cada uma com um titular e alternativas, por id de personagem
//! (os mesmos ids do jogo). Só usamos esses ids, o autor e as curtidas: os títulos não têm
//! português.
//!
//! A equipe mostrada é a do guia mais curtido; `presence` conta em quantos guias cada colega
//! aparece, para a UI dizer o quanto os guias concordam.

use crate::model::*;
use crate::source::{Batch, RawSink, ResonatorExtra, Source};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const BASE_URL: &str = "https://guide-server.aki-game.net";

pub struct KuroGuides {
    pub base_url: String,
}

impl Default for KuroGuides {
    fn default() -> Self {
        Self { base_url: BASE_URL.into() }
    }
}

/// Id que a plataforma manda como texto ou número.
fn id_of(v: &Value) -> Option<u32> {
    v.as_u64().map(|x| x as u32).or_else(|| v.as_str()?.trim().parse().ok())
}

impl KuroGuides {
    fn get(&self, http: &reqwest::blocking::Client, path: &str, raw: &str, raw_sink: RawSink) -> Result<Value> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url).header("x-language", "en").send().and_then(|r| r.error_for_status()).with_context(|| format!("GET {url}"))?.bytes()?;
        raw_sink(raw, &body)?;
        let v: Value = serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))?;
        anyhow::ensure!(v["code"].as_i64() == Some(200), "{url}: code {}", v["code"]);
        Ok(v["data"].clone())
    }
}

/// Equipe a partir da lista de guias de um Resonator. `None` se nenhum guia trouxer equipe.
pub fn team_from_guides(rid: u32, guides: &[Value]) -> Option<TeamRec> {
    let slots_of = |g: &Value| -> Vec<TeamSlot> {
        g["teammateRecommends"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let main = id_of(&s["main"]["roleGbId"]).filter(|m| *m != rid)?;
                let alternatives = s["spares"].as_array().into_iter().flatten().filter_map(|x| id_of(&x["roleGbId"])).filter(|x| *x != rid && *x != main).collect();
                Some(TeamSlot { main, alternatives })
            })
            .collect()
    };
    let with_team: Vec<&Value> = guides.iter().filter(|g| !slots_of(g).is_empty()).collect();
    let best = with_team.iter().max_by_key(|g| g["likeCount"].as_u64().unwrap_or(0))?;
    let mut presence: BTreeMap<u32, u32> = BTreeMap::new();
    for g in &with_team {
        let mut ids: Vec<u32> = slots_of(g).into_iter().flat_map(|s| std::iter::once(s.main).chain(s.alternatives)).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            *presence.entry(id).or_default() += 1;
        }
    }
    let mut presence: Vec<(u32, u32)> = presence.into_iter().collect();
    presence.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    // Autor: o primeiro texto que tiver um (a plataforma deixa vazio nos idiomas sem tradução).
    let author = best["texts"].as_array().into_iter().flatten().filter_map(|t| t["introductionSource"].as_str()).map(str::trim).find(|s| !s.is_empty()).map(String::from);
    // Segundo time: o guia mais curtido cujos titulares (em qualquer ordem) são outros.
    let mains = |g: &Value| {
        let mut m: Vec<u32> = slots_of(g).iter().map(|s| s.main).collect();
        m.sort_unstable();
        m
    };
    let first = mains(best);
    let second = with_team.iter().filter(|g| mains(g) != first).max_by_key(|g| g["likeCount"].as_u64().unwrap_or(0));
    Some(TeamRec {
        guide_id: id_of(&best["id"]).unwrap_or(0),
        author,
        likes: best["likeCount"].as_u64().unwrap_or(0) as u32,
        guides: with_team.len() as u32,
        slots: slots_of(best),
        presence,
        second: second.map(|g| slots_of(g)).unwrap_or_default(),
        second_likes: second.map_or(0, |g| g["likeCount"].as_u64().unwrap_or(0) as u32),
    })
}

/// Pares de ids equivalentes da plataforma: cada personagem pode trazer `mayRoleGbId`, o id da
/// outra variante (as duas versões do Rover de cada elemento).
pub fn aliases_from_roles(roles: &Value) -> Vec<(u32, u32)> {
    roles.as_array().into_iter().flatten().filter_map(|r| Some((id_of(&r["roleGbId"])?, id_of(&r["mayRoleGbId"])?))).filter(|(a, b)| a != b).collect()
}

/// Troca, num time, os ids que a biblioteca não conhece pelo equivalente (`canon`), sem repetir
/// ninguém e sem o próprio dono do time.
pub fn canon_team(t: &mut TeamRec, owner: u32, canon: &dyn Fn(u32) -> u32) {
    let fix = |slots: &mut Vec<TeamSlot>| {
        for s in slots.iter_mut() {
            s.main = canon(s.main);
            let main = s.main;
            let mut seen = vec![];
            s.alternatives.retain_mut(|a| {
                *a = canon(*a);
                let ok = *a != owner && *a != main && !seen.contains(a);
                seen.push(*a);
                ok
            });
        }
        slots.retain(|s| s.main != owner);
    };
    fix(&mut t.slots);
    fix(&mut t.second);
    let mut pres: BTreeMap<u32, u32> = BTreeMap::new();
    for (id, n) in t.presence.drain(..) {
        let id = canon(id);
        if id != owner {
            let e = pres.entry(id).or_default();
            *e = (*e).max(n);
        }
    }
    t.presence = pres.into_iter().collect();
    t.presence.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
}

impl Source for KuroGuides {
    fn info(&self, _langs: &[String]) -> SourceInfo {
        SourceInfo {
            id: "kuro_guides".into(),
            name: "Guias oficiais (Kuro)".into(),
            base_url: self.base_url.clone(),
            endpoints: vec!["/role/avatar/list".into(), "/introduction/list?roleGbId={id}".into()],
        }
    }

    fn fetch(&self, http: &reqwest::blocking::Client, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut batch = Batch::default();
        let roles = self.get(http, "/role/avatar/list", "raw/kuro_guides/roles.json", raw_sink)?;
        batch.id_aliases = aliases_from_roles(&roles);
        let ids: Vec<u32> = roles.as_array().into_iter().flatten().filter_map(|r| id_of(&r["roleGbId"])).collect();
        let queue = Mutex::new(ids);
        let extras = Mutex::new(vec![]);
        let failed = Mutex::new(vec![]);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| loop {
                    let Some(id) = queue.lock().unwrap().pop() else { break };
                    match self.get(http, &format!("/introduction/list?roleGbId={id}"), &format!("raw/kuro_guides/{id}.json"), raw_sink) {
                        Ok(v) => {
                            let guides = v.as_array().cloned().unwrap_or_default();
                            if let Some(team) = team_from_guides(id, &guides) {
                                extras.lock().unwrap().push(ResonatorExtra { id, team: Some(team), ..Default::default() });
                            }
                        }
                        Err(e) => failed.lock().unwrap().push(format!("guias {id}: {e:#}")),
                    }
                });
            }
        });
        batch.resonator_extras = extras.into_inner().unwrap();
        batch.resonator_extras.sort_by_key(|e| e.id);
        batch.details_failed = failed.into_inner().unwrap();
        Ok(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn best_guide_and_presence() {
        let g = |id: u32, likes: u64, a: &str, b: &str, spare: &str| {
            json!({"id": id, "likeCount": likes, "texts": [{"introductionSource": ""}, {"introductionSource": "Autor"}],
                   "teammateRecommends": [{"main": {"roleGbId": a}, "spares": [{"roleGbId": spare}]}, {"main": {"roleGbId": b}, "spares": []}]})
        };
        let t = team_from_guides(1102, &[g(1, 5, "1603", "1505", "1206"), g(2, 50, "1603", "1503", "1102")]).unwrap();
        assert_eq!(t.guide_id, 2);
        assert_eq!(t.likes, 50);
        assert_eq!(t.author.as_deref(), Some("Autor"));
        assert_eq!(t.guides, 2);
        assert_eq!(t.slots[0].main, 1603);
        // O próprio Resonator nunca entra como alternativa.
        assert!(t.slots[0].alternatives.is_empty());
        assert_eq!(t.presence[0], (1603, 2));
        // O segundo time é o do outro guia (titulares diferentes).
        assert_eq!(t.second.iter().map(|s| s.main).collect::<Vec<_>>(), vec![1603, 1505]);
        assert_eq!(t.second_likes, 5);
        assert!(team_from_guides(1102, &[]).is_none());
    }

    /// A outra variante do Rover (id que só os guias usam) vira a da biblioteca.
    #[test]
    fn variante_do_rover_vira_a_da_biblioteca() {
        let roles = json!([{"roleGbId": "1408", "mayRoleGbId": "1406"}, {"roleGbId": "1409", "mayRoleGbId": null}]);
        let aliases = aliases_from_roles(&roles);
        assert_eq!(aliases, vec![(1408, 1406)]);
        let canon = |id: u32| if id == 1408 { 1406 } else { id };
        let mut t = TeamRec {
            guide_id: 1,
            author: None,
            likes: 1,
            guides: 1,
            slots: vec![TeamSlot { main: 1409, alternatives: vec![1408, 1406] }, TeamSlot { main: 1408, alternatives: vec![] }],
            presence: vec![(1408, 3), (1406, 1)],
            second: vec![],
            second_likes: 0,
        };
        canon_team(&mut t, 1407, &canon);
        assert_eq!(t.slots[0].alternatives, vec![1406]);
        assert_eq!(t.slots[1].main, 1406);
        assert_eq!(t.presence, vec![(1406, 3)]);
        // O dono nunca entra no próprio time.
        canon_team(&mut t, 1406, &canon);
        assert_eq!(t.slots.len(), 1);
    }
}
