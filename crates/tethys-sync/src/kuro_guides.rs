//! Fonte complementar: guias da plataforma oficial da Kuro (`guide-server.aki-game.net`).
//!
//! Cada guia (escrito pela comunidade, publicado na plataforma da Kuro) traz `teammateRecommends`:
//! duas vagas ao lado do Resonator, cada uma com um titular e alternativas, por id de personagem
//! (os mesmos ids do jogo). Só usamos esses ids, o autor e as curtidas: os títulos não têm
//! português.
//!
//! A equipe mostrada é a do guia mais curtido; `presence` conta em quantos guias cada colega
//! aparece, para a UI dizer o quanto os guias concordam.
//!
//! Do guia mais curtido também vem a build (`/introduction/info`): sonatas e peças, eco
//! principal, custo e atributos de cada encaixe, armas, metas de atributo e a ordem das
//! habilidades. Tudo por id do jogo ou pelo nome do atributo em inglês (vira a chave do jogo em
//! [`stat_key_from_en`]); o texto livre do guia não é usado.

use crate::http::Http;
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
    fn get(&self, http: &dyn Http, path: &str, raw: &str, raw_sink: RawSink) -> Result<Value> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url, &[("x-language", "en")]).with_context(|| format!("GET {url}"))?;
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

/// Texto em inglês de uma lista `texts` da plataforma (ou o primeiro que houver).
fn en_text<'a>(texts: &'a Value, key: &str) -> Option<&'a str> {
    let list = texts.as_array()?;
    list.iter().find(|t| t["language"].as_str() == Some("en")).or(list.first()).and_then(|t| t[key].as_str()).map(str::trim).filter(|s| !s.is_empty())
}

fn stat_ref(attr: &Value) -> Option<StatRef> {
    let en = en_text(&attr["texts"], "name")?;
    Some(StatRef { key: stat_key_from_en(en).map(String::from), en: en.to_string() })
}

/// Um bloco de ecos do guia (`echo.main` ou `echo.spare`).
fn echoes_from_block(b: &Value) -> Option<GuideEchoes> {
    let mut sets: Vec<(u32, u32)> = vec![];
    for s in b["echoSetEffects"].as_array().into_iter().flatten() {
        let Some(gid) = id_of(&s["echoSetGroupGameBusinessId"]).filter(|g| *g != 0) else { continue };
        let pieces = s["echoSet"].as_u64().unwrap_or(0) as u32;
        match sets.iter_mut().find(|(g, _)| *g == gid) {
            Some(e) => e.1 = e.1.max(pieces),
            None => sets.push((gid, pieces)),
        }
    }
    let props = &b["echoProps"];
    let main_echo = id_of(&props["monsterTypeGameBusinessId"]).filter(|m| *m != 0);
    let main_cost = props["cost"].as_u64().map(|c| c as u8);
    let slots: Vec<GuideSlot> = b["echoAttributes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some(GuideSlot { cost: a["cost"].as_u64()? as u8, main: stat_ref(&a["attribute"]), fixed: stat_ref(&a["attribute2"]) }))
        .collect();
    (!sets.is_empty() || main_echo.is_some() || !slots.is_empty()).then_some(GuideEchoes { sets, main_echo, main_cost, slots })
}

/// Build de um guia (`/introduction/info`). `listed` é o mesmo guia na lista (curtidas, data);
/// `guides` = quantos guias o Resonator tem.
pub fn build_from_info(info: &Value, listed: &Value, guides: u32) -> Option<GuideBuild> {
    let mut echoes: Vec<GuideEchoes> = ["main", "spare"].iter().filter_map(|k| echoes_from_block(&info["echo"][*k])).collect();
    if echoes.len() == 2 && echoes[0] == echoes[1] {
        echoes.truncate(1);
    }
    let weapons: Vec<u32> = info["weapon"]["items"].as_array().into_iter().flatten().filter_map(|w| id_of(&w["gbId"])).collect();
    let targets = info["roleAttribute"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some(StatTarget { stat: stat_ref(a)?, amount: a["recommendAmount"].as_str().unwrap_or_default().trim().to_string() }))
        .collect();
    let skills = info["roleSkill"]["addPointSequence"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(SkillStep {
                kind: en_text(&s["skillType"]["texts"], "name")?.to_string(),
                level: s["recommendLevel"].as_u64().map(|l| l as u32).filter(|l| *l > 0),
                link: s["linkNextType"].as_u64().unwrap_or(0) as u8,
            })
        })
        .collect();
    let b = GuideBuild {
        guide_id: id_of(&info["id"]).or_else(|| id_of(&listed["id"])).unwrap_or(0),
        author: en_text(&info["baseTexts"], "introductionSource")
            .or_else(|| listed["texts"].as_array().into_iter().flatten().filter_map(|t| t["introductionSource"].as_str()).map(str::trim).find(|s| !s.is_empty()))
            .map(String::from),
        likes: listed["likeCount"].as_u64().or(info["likeCount"].as_u64()).unwrap_or(0) as u32,
        guides,
        modified: listed["modifiedAt"].as_i64(),
        echoes,
        weapons,
        targets,
        skills,
    };
    (!b.echoes.is_empty() || !b.weapons.is_empty() || !b.skills.is_empty()).then_some(b)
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
            endpoints: vec!["/role/avatar/list".into(), "/introduction/list?roleGbId={id}".into(), "/introduction/info?id={guia}".into()],
        }
    }

    fn fetch(&self, http: &dyn Http, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut batch = Batch::default();
        let roles = self.get(http, "/role/avatar/list", "raw/kuro_guides/roles.json", raw_sink)?;
        batch.id_aliases = aliases_from_roles(&roles);
        let ids: Vec<u32> = roles.as_array().into_iter().flatten().filter_map(|r| id_of(&r["roleGbId"])).collect();
        let extras = Mutex::new(vec![]);
        let failed = Mutex::new(vec![]);
        crate::http::par_for_each(ids, 6, |id| {
            match self.get(http, &format!("/introduction/list?roleGbId={id}"), &format!("raw/kuro_guides/{id}.json"), raw_sink) {
                Ok(v) => {
                    let guides = v.as_array().cloned().unwrap_or_default();
                    let team = team_from_guides(id, &guides);
                    // Build: a do guia mais curtido (o detalhe só existe guia a guia).
                    let best = guides.iter().max_by_key(|g| g["likeCount"].as_u64().unwrap_or(0));
                    let build = best.and_then(|g| {
                        let gid = id_of(&g["id"])?;
                        match self.get(http, &format!("/introduction/info?id={gid}"), &format!("raw/kuro_guides/info-{gid}.json"), raw_sink) {
                            Ok(info) => build_from_info(&info, g, guides.len() as u32),
                            Err(e) => {
                                failed.lock().unwrap().push(format!("build do guia {gid} ({id}): {e:#}"));
                                None
                            }
                        }
                    });
                    if team.is_some() || build.is_some() {
                        extras.lock().unwrap().push(ResonatorExtra { id, team, build, ..Default::default() });
                    }
                }
                Err(e) => failed.lock().unwrap().push(format!("guias {id}: {e:#}")),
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

    #[test]
    fn build_do_guia() {
        let en = |n: &str| json!({"texts": [{"language": "en", "name": n}]});
        let block = |main: &str| {
            json!({
                "echoProps": {"monsterTypeGameBusinessId": main, "cost": 4},
                "echoSetEffects": [{"echoSetGroupGameBusinessId": "7", "echoSet": 2}, {"echoSetGroupGameBusinessId": "7", "echoSet": 5}],
                "echoAttributes": [{"cost": 4, "attribute": en("Crit. Rate"), "attribute2": en("ATK")}, {"cost": 1, "attribute": en("Glacio DMG Bonus"), "attribute2": en("Mystery Stat")}]
            })
        };
        let info = json!({
            "id": "386", "baseTexts": [{"language": "en", "introductionSource": " Autor "}],
            "echo": {"main": block("6000060"), "spare": block("6000060")},
            "weapon": {"items": [{"gbId": "21050024"}, {"gbId": 21010016}]},
            "roleAttribute": {"items": [{"texts": [{"language": "en", "name": "Crit. Rate"}], "recommendAmount": "65.0%"}]},
            "roleSkill": {"addPointSequence": [{"skillType": en("Resonance Skill"), "recommendLevel": 10, "linkNextType": 4}, {"skillType": en("Intro Skill"), "recommendLevel": 0, "linkNextType": 0}]}
        });
        let b = build_from_info(&info, &json!({"id": 386, "likeCount": 12, "modifiedAt": 1700000000}), 3).unwrap();
        assert_eq!((b.guide_id, b.likes, b.guides, b.modified), (386, 12, 3, Some(1700000000)));
        assert_eq!(b.author.as_deref(), Some("Autor"));
        // Alternativa igual à principal: fica uma só. Peças do mesmo set: vale o maior.
        assert_eq!(b.echoes.len(), 1);
        assert_eq!(b.echoes[0].sets, vec![(7, 5)]);
        assert_eq!((b.echoes[0].main_echo, b.echoes[0].main_cost), (Some(6000060), Some(4)));
        let s = &b.echoes[0].slots;
        assert_eq!(s[0].main.as_ref().unwrap().key.as_deref(), Some("8%"));
        assert_eq!(s[0].fixed.as_ref().unwrap().key.as_deref(), Some("10007"));
        assert_eq!(s[1].main.as_ref().unwrap().key.as_deref(), Some("22%"));
        // Nome desconhecido: fica o texto do guia, sem chave (a UI mostra como veio).
        assert_eq!(s[1].fixed.as_ref().unwrap().key, None);
        assert_eq!(b.weapons, vec![21050024, 21010016]);
        assert_eq!(b.targets[0].amount, "65.0%");
        assert_eq!(b.skills[0].kind, "Resonance Skill");
        assert_eq!((b.skills[0].level, b.skills[1].level), (Some(10), None));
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
