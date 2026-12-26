//! Fonte complementar: guias da plataforma oficial da Kuro (`guide-server.aki-game.net`).
//!
//! Cada guia (escrito pela comunidade, publicado na plataforma da Kuro) traz `teammateRecommends`:
//! duas vagas ao lado do Resonator, cada uma com um titular e alternativas, por id de personagem
//! (os mesmos ids do jogo). Usamos esses ids, o título, o idioma, o autor e as curtidas.
//!
//! Todos os guias vão para a ficha (`ResonatorDetail::guides`), do mais curtido ao menos curtido.
//! O resto do app usa o mais curtido (`team` e `build`); `presence` conta em quantos guias cada
//! colega aparece, para a UI dizer o quanto os guias concordam.
//!
//! A build de cada guia vem de `/introduction/info`: sonatas e peças, eco principal, custo e
//! atributos de cada encaixe, armas, metas de atributo e a ordem das habilidades. Do texto só sai a
//! sequência de golpes (`skillDisplay`), que segue um formato fixo nos cinco idiomas ([`combos`]).
//! O texto livre do guia não é usado.
//!
//! O servidor só entrega esse detalhe no idioma em que o guia foi escrito (`data: null` nos
//! outros), e os nomes de atributo e de habilidade vêm nesse idioma. Por isso valem os ids
//! (`gbId`), que são os do jogo e iguais em todos ([`stat_key_from_gb`], [`skill_kind_from_gb`]);
//! o nome em inglês ([`stat_key_from_en`]) fica para as cópias antigas, sem o id.
//!
//! São mais de 500 guias e cada detalhe é um pedido. A lista diz quando cada guia mudou
//! (`modifiedAt`): o que não mudou desde o último sync vem da `raw/`, sem ir à rede.

use crate::http::Http;
use crate::model::*;
use crate::source::{Batch, RawSink, ResonatorExtra, Source};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const BASE_URL: &str = "https://guide-server.aki-game.net";
/// Pedidos ao mesmo tempo.
const LANES: usize = 6;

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

const EN: &str = "en";

/// O texto da lista no idioma em que o guia foi escrito (a lista traz os outros em branco).
fn written(listed: &Value) -> Option<&Value> {
    listed["texts"].as_array().into_iter().flatten().find(|t| t["introductionName"].as_str().is_some_and(|s| !s.trim().is_empty()))
}

fn lang_of(listed: &Value) -> Option<&str> {
    written(listed)?["language"].as_str()
}

/// O `data` de uma resposta da plataforma (que traz o próprio `code`, além do status HTTP).
fn data_of(url: &str, body: &[u8]) -> Result<Value> {
    let mut v: Value = serde_json::from_slice(body).with_context(|| format!("formato inesperado em {url}"))?;
    anyhow::ensure!(v["code"].as_i64() == Some(200), "{url}: code {}", v["code"]);
    Ok(v["data"].take())
}

/// Quando cada guia da lista foi editado pela última vez.
fn versions(list: &Value) -> BTreeMap<u32, i64> {
    list.as_array().into_iter().flatten().filter_map(|g| Some((id_of(&g["id"])?, g["modifiedAt"].as_i64()?))).collect()
}

/// A lista de guias de um Resonator, como veio, e o que o sync anterior sabia dela.
struct Listed {
    id: u32,
    body: Vec<u8>,
    guides: Vec<Value>,
    before: BTreeMap<u32, i64>,
}

/// O detalhe de um guia a buscar.
struct Job {
    resonator: u32,
    guide: u32,
    lang: String,
    /// Não mudou desde o último sync.
    unchanged: bool,
}

impl KuroGuides {
    fn get(&self, http: &dyn Http, path: &str, lang: &str) -> Result<(Vec<u8>, Value)> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url, &[("x-language", lang)]).with_context(|| format!("GET {url}"))?;
        let v = data_of(&url, &body)?;
        Ok((body, v))
    }

    fn previous(&self, http: &dyn Http, path: &str, lang: &str) -> Option<(Vec<u8>, Value)> {
        let url = format!("{}{path}", self.base_url);
        let body = http.previous(&url, &[("x-language", lang)])?;
        let v = data_of(&url, &body).ok()?;
        Some((body, v))
    }

    fn list(&self, http: &dyn Http, id: u32) -> Result<Listed> {
        let path = format!("/introduction/list?roleGbId={id}");
        let before = self.previous(http, &path, EN).map(|(_, v)| versions(&v)).unwrap_or_default();
        let (body, v) = self.get(http, &path, EN)?;
        Ok(Listed { id, body, guides: v.as_array().cloned().unwrap_or_default(), before })
    }

    /// Detalhe de um guia, no idioma dele: a cópia do último sync se ele não mudou, senão a rede.
    fn info(&self, http: &dyn Http, job: &Job, raw_sink: RawSink) -> Result<Value> {
        let gid = job.guide;
        let path = format!("/introduction/info?id={gid}");
        let kept = if job.unchanged { self.previous(http, &path, &job.lang).filter(|(_, v)| !v.is_null()) } else { None };
        let (body, v) = match kept {
            Some(x) => x,
            None => self.get(http, &path, &job.lang)?,
        };
        raw_sink(&format!("raw/kuro_guides/info-{gid}.json"), &body)?;
        Ok(v)
    }
}

/// As vagas do time de um guia: titular e alternativas, sem o próprio Resonator.
fn slots_of(rid: u32, g: &Value) -> Vec<TeamSlot> {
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
}

/// Equipe a partir da lista de guias de um Resonator. `None` se nenhum guia trouxer equipe.
pub fn team_from_guides(rid: u32, guides: &[Value]) -> Option<TeamRec> {
    let slots_of = |g: &Value| slots_of(rid, g);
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
    let name = en_text(&attr["texts"], "name")?;
    let key = attr["gbId"].as_str().and_then(stat_key_from_gb).or_else(|| stat_key_from_en(name).map(String::from));
    Some(StatRef { key, en: name.to_string() })
}

/// Chave do atributo (veja [`EchoStat::key`]) pelo `gbId` da plataforma: o número da propriedade
/// no jogo seguido do tipo. Nos ecos vem junto (`"81"` = propriedade 8, `"100022"` = 10002 em %);
/// nas metas, separado e com HP, ATQ e DEF abreviados (`"8-2"`, `"7-1"` = 10007).
fn stat_key_from_gb(gb: &str) -> Option<String> {
    let (prop, kind) = match gb.split_once('-') {
        Some((p, k)) => {
            let p: u32 = p.parse().ok()?;
            (if matches!(p, 2 | 7 | 10) { 10_000 + p } else { p }, k)
        }
        None if gb.len() > 1 && gb.is_ascii() => {
            let (p, k) = gb.split_at(gb.len() - 1);
            (p.parse().ok()?, k)
        }
        None => return None,
    };
    match prop {
        10_002 | 10_007 | 10_010 => Some(if kind == "2" { format!("{prop}%") } else { prop.to_string() }),
        8 | 9 | 11 | 14 | 17 | 18 | 19 | 22..=27 | 35 => Some(format!("{prop}%")),
        _ => None,
    }
}

/// Tipo de habilidade, em inglês, pelo `gbId` da plataforma.
fn skill_kind_from_gb(gb: &str) -> Option<&'static str> {
    Some(match gb {
        "1" => "Normal Attack",
        "2" => "Resonance Skill",
        "3" => "Resonance Liberation",
        "5" => "Intro Skill",
        "6" => "Forte Circuit",
        "11" => "Outro Skill",
        _ => return None,
    })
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

/// Um guia completo. `listed` é o guia na lista (time, título, curtidas, data) e `info`, o detalhe
/// dele (`/introduction/info`; `Null` se não veio: fica o time, sem a build). `guides` = quantos
/// guias o Resonator `rid` tem.
pub fn guide_from(rid: u32, info: &Value, listed: &Value, guides: u32) -> GuideBuild {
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
                kind: s["skillType"]["gbId"].as_str().and_then(skill_kind_from_gb).or_else(|| en_text(&s["skillType"]["texts"], "name"))?.to_string(),
                level: s["recommendLevel"].as_u64().map(|l| l as u32).filter(|l| *l > 0),
                link: s["linkNextType"].as_u64().unwrap_or(0) as u8,
            })
        })
        .collect();
    GuideBuild {
        guide_id: id_of(&info["id"]).or_else(|| id_of(&listed["id"])).unwrap_or(0),
        title: written(listed).and_then(|t| t["introductionName"].as_str()).map(|s| s.trim().to_string()),
        lang: lang_of(listed).map(String::from),
        team: slots_of(rid, listed),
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
        combos: info["role"]["texts"].as_array().into_iter().flatten().filter_map(|t| t["skillDisplay"].as_str()).map(combos).find(|c| !c.is_empty()).unwrap_or_default(),
    }
}

/// O golpe que um passo da sequência pede. A ordem importa: "Resonance Liberation" vem antes de
/// "Resonance Skill", e "Outro" e "Intro" antes de tudo que também diz "Skill".
const ACTS: [(ComboAct, &[&str]); 11] = [
    (ComboAct::Outro, &["outro", "延奏", "終奏", "반주"]),
    (ComboAct::Intro, &["intro", "变奏", "變奏", "変奏", "변주"]),
    (ComboAct::Echo, &["echo", "声骸", "聲骸", "音骸", "에코"]),
    (ComboAct::Union, &["union", "同奏", "합일"]),
    (ComboAct::Liberation, &["liberation", "解放", "해방"]),
    (ComboAct::Skill, &["resonance skill", "共鸣技能", "共鳴技能", "共鳴スキル", "공명 스킬"]),
    (ComboAct::Plunge, &["plung", "下落", "落下", "낙하"]),
    (ComboAct::Heavy, &["heavy", "重击", "重擊", "重撃", "강공격"]),
    (ComboAct::Basic, &["basic attack", "normal attack", "普攻", "普通攻", "通常攻", "常態攻", "일반 공격"]),
    (ComboAct::Jump, &["jump", "跳", "ジャンプ", "점프"]),
    (ComboAct::Dodge, &["dodge", "闪避", "閃避", "回避", "회피"]),
];
const ENHANCED: [&str; 5] = ["enhanced", "强化", "強化", "강화", "aprimorad"];
const HOLD: [&str; 8] = ["hold", "长按", "長按", "長押し", "길게", "蓄力", "溜め", "charge"];

/// Um passo ("Hold - Basic Attack*3"). Com alternativa ("A/B"), vale a primeira.
fn combo_step(text: &str) -> Option<ComboStep> {
    let first = text.split('/').next()?.trim().to_lowercase();
    let (name, n) = match first.rsplit_once(['*', '×']) {
        Some((a, b)) => (a.trim(), b.trim().parse().ok()?),
        None => (first.as_str(), 1),
    };
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let act = ACTS.iter().find(|(_, w)| has(w))?.0;
    Some(ComboStep { act, enhanced: has(&ENHANCED), hold: has(&HOLD), n })
}

/// As sequências de `skillDisplay`: uma por linha, com o nome antes dos dois-pontos. Se algum passo
/// não é reconhecido, a sequência inteira fica de fora: faltando um golpe, ela não é a do guia.
pub fn combos(text: &str) -> Vec<Combo> {
    let mut out = vec![];
    for line in text.lines().map(str::trim) {
        if !line.contains('→') {
            continue;
        }
        let head = line.split('→').next().unwrap_or_default();
        let (name, body) = match head.rfind(['：', ':']) {
            Some(i) => (Some(line[..i].trim()), line[i..].trim_start_matches(['：', ':'])),
            None => (None, line),
        };
        let steps: Option<Vec<ComboStep>> = body.split('→').map(str::trim).filter(|s| !s.is_empty()).map(combo_step).collect();
        if let Some(steps) = steps.filter(|s| s.len() > 1) {
            out.push(Combo { name: name.filter(|n| !n.is_empty()).map(String::from), steps });
        }
    }
    // Com uma só, o nome é o rótulo fixo do campo ("Basic Combo").
    if let [one] = out.as_mut_slice() {
        one.name = None;
    }
    out
}

/// Pares de ids equivalentes da plataforma: cada personagem pode trazer `mayRoleGbId`, o id da
/// outra variante (as duas versões do Rover de cada elemento).
pub fn aliases_from_roles(roles: &Value) -> Vec<(u32, u32)> {
    roles.as_array().into_iter().flatten().filter_map(|r| Some((id_of(&r["roleGbId"])?, id_of(&r["mayRoleGbId"])?))).filter(|(a, b)| a != b).collect()
}

/// Troca, nas vagas, os ids que a biblioteca não conhece pelo equivalente (`canon`), sem repetir
/// ninguém e sem o próprio dono do time.
pub fn canon_slots(slots: &mut Vec<TeamSlot>, owner: u32, canon: &dyn Fn(u32) -> u32) {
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
}

/// [`canon_slots`] no time inteiro, inclusive em `presence`.
pub fn canon_team(t: &mut TeamRec, owner: u32, canon: &dyn Fn(u32) -> u32) {
    canon_slots(&mut t.slots, owner, canon);
    canon_slots(&mut t.second, owner, canon);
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
        let (body, roles) = self.get(http, "/role/avatar/list", EN)?;
        raw_sink("raw/kuro_guides/roles.json", &body)?;
        batch.id_aliases = aliases_from_roles(&roles);
        let ids: Vec<u32> = roles.as_array().into_iter().flatten().filter_map(|r| id_of(&r["roleGbId"])).collect();
        let failed = Mutex::new(vec![]);
        // 1. A lista de guias de cada Resonator.
        let lists = Mutex::new(vec![]);
        crate::http::par_for_each(ids, LANES, |id| match self.list(http, id) {
            Ok(l) => lists.lock().unwrap().push(l),
            Err(e) => failed.lock().unwrap().push(format!("guias {id}: {e:#}")),
        });
        let lists = lists.into_inner().unwrap();
        // 2. O detalhe de cada guia (só existe guia a guia).
        let jobs: Vec<Job> = lists
            .iter()
            .flat_map(|l| {
                l.guides.iter().filter_map(|g| {
                    let guide = id_of(&g["id"])?;
                    let unchanged = g["modifiedAt"].as_i64().is_some_and(|at| l.before.get(&guide) == Some(&at));
                    Some(Job { resonator: l.id, guide, lang: lang_of(g).unwrap_or(EN).to_string(), unchanged })
                })
            })
            .collect();
        let infos: Mutex<BTreeMap<u32, Value>> = Mutex::default();
        crate::http::par_for_each(jobs, LANES, |job| match self.info(http, &job, raw_sink) {
            Ok(v) => {
                infos.lock().unwrap().insert(job.guide, v);
            }
            Err(e) => failed.lock().unwrap().push(format!("build do guia {} ({}): {e:#}", job.guide, job.resonator)),
        });
        let infos = infos.into_inner().unwrap();
        for l in &lists {
            // A lista é gravada depois dos detalhes dela: se o app fechar no meio, o próximo sync
            // ainda vê a data antiga e baixa de novo o que mudou.
            raw_sink(&format!("raw/kuro_guides/{}.json", l.id), &l.body)?;
            let n = l.guides.len() as u32;
            let mut guides: Vec<GuideBuild> = l
                .guides
                .iter()
                .map(|g| guide_from(l.id, id_of(&g["id"]).and_then(|gid| infos.get(&gid)).unwrap_or(&Value::Null), g, n))
                .filter(|g| !g.team.is_empty() || g.has_build())
                .collect();
            guides.sort_by_key(|g| std::cmp::Reverse((g.likes, g.guide_id)));
            if !guides.is_empty() {
                let build = guides.first().filter(|g| g.has_build()).cloned();
                batch.resonator_extras.push(ResonatorExtra { id: l.id, team: team_from_guides(l.id, &l.guides), build, guides, ..Default::default() });
            }
        }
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
        let listed = json!({
            "id": 386, "likeCount": 12, "modifiedAt": 1700000000,
            "texts": [{"language": "de", "introductionName": ""}, {"language": "ja", "introductionName": " 育成 "}],
            "teammateRecommends": [{"main": {"roleGbId": "1603"}, "spares": []}]
        });
        // Sem o detalhe: fica o time, sem build.
        let only_team = guide_from(1102, &Value::Null, &listed, 3);
        assert!(!only_team.has_build());
        assert_eq!((only_team.guide_id, only_team.team[0].main), (386, 1603));
        let b = guide_from(1102, &info, &listed, 3);
        assert!(b.has_build());
        assert_eq!((b.title.as_deref(), b.lang.as_deref()), (Some("育成"), Some("ja")));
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

    /// Guia em coreano: os nomes não dizem nada, os ids do jogo sim.
    #[test]
    fn sequencia_igual_em_qualquer_idioma() {
        let en = combos("Basic Combo：Intro Skill → Resonance Liberation → Hold - Basic Attack (Charge) → Enhanced Heavy Attack*2 → Basic Attack *3/Hold - Basic Attack → Echo Skill → Outro Skill");
        let zh = combos("基础连招：变奏入场 → 共鸣解放 → 长按-普攻蓄力 → 强化重击*2 → 普攻*3 → 声骸技能 → 延奏离场");
        let ko = combos("기본 콤보: 변주 스킬 → 공명 해방 → 일반 공격 - 길게 누르기 - 차지 → 강화된 강공격*2 → 일반 공격*3 → 에코 어빌리티 → 반주 스킬");
        assert_eq!(en.len(), 1);
        assert_eq!(en, zh);
        assert_eq!(en, ko);
        let acts: Vec<ComboAct> = en[0].steps.iter().map(|s| s.act).collect();
        assert_eq!(acts, [ComboAct::Intro, ComboAct::Liberation, ComboAct::Basic, ComboAct::Heavy, ComboAct::Basic, ComboAct::Echo, ComboAct::Outro]);
        assert_eq!((en[0].steps[2].hold, en[0].steps[3].enhanced, en[0].steps[3].n, en[0].steps[4].n), (true, true, 2, 3));
        // Duas sequências: cada uma com o nome dela. Passo desconhecido derruba só a linha dele.
        let two = combos("Basic Combo：\nSupport Combo：Intro Skill → Resonance Skill\nDPS Combo：Intro Skill → Basic Attack*5\nX：Intro Skill → Something New");
        assert_eq!(two.iter().map(|c| c.name.as_deref()).collect::<Vec<_>>(), [Some("Support Combo"), Some("DPS Combo")]);
        assert!(combos("sem sequência").is_empty());
    }

    #[test]
    fn atributos_e_habilidades_pelo_id_em_qualquer_idioma() {
        for (gb, key) in [("81", "8%"), ("91", "9%"), ("111", "11%"), ("351", "35%"), ("221", "22%"), ("271", "27%"), ("100021", "10002"), ("100022", "10002%"), ("100071", "10007"), ("100102", "10010%")] {
            assert_eq!(stat_key_from_gb(gb).as_deref(), Some(key), "eco {gb}");
        }
        for (gb, key) in [("8-2", "8%"), ("2-1", "10002"), ("7-1", "10007"), ("10-1", "10010"), ("19-2", "19%"), ("26-2", "26%")] {
            assert_eq!(stat_key_from_gb(gb).as_deref(), Some(key), "meta {gb}");
        }
        // Resistência a Glacio (29) não é atributo de eco: fica o nome do guia, sem chave.
        for gb in ["29-2", "", "8", "x", "x-1"] {
            assert_eq!(stat_key_from_gb(gb), None, "{gb}");
        }
        let ko = json!({"gbId": "81", "texts": [{"language": "ko", "name": "크리티컬"}]});
        assert_eq!(stat_ref(&ko), Some(StatRef { key: Some("8%".into()), en: "크리티컬".into() }));
        let info = json!({"roleSkill": {"addPointSequence": [{"skillType": {"gbId": "3", "texts": [{"language": "ko", "name": "공명 해방"}]}, "recommendLevel": 10}]}});
        assert_eq!(guide_from(1102, &info, &Value::Null, 1).skills[0].kind, "Resonance Liberation");
    }

    /// Plataforma de mentira: um Resonator com dois guias, e a cópia do sync anterior.
    #[derive(Default)]
    struct Platform {
        /// `modifiedAt` do guia 2 agora.
        now: i64,
        kept: BTreeMap<String, String>,
        asked: Mutex<Vec<String>>,
    }
    impl Platform {
        fn body(&self, url: &str) -> String {
            let g = |id: u32, likes: u32, at: i64| json!({"id": id, "likeCount": likes, "modifiedAt": at, "texts": [{"language": "en", "introductionName": ""}, {"language": "ja", "introductionName": "育成"}], "teammateRecommends": [{"main": {"roleGbId": "1603"}, "spares": []}]});
            let data = if url.ends_with("/role/avatar/list") {
                json!([{"roleGbId": "1102"}])
            } else if url.contains("/list?") {
                json!([g(1, 5, 100), g(2, 50, self.now)])
            } else {
                json!({"id": url.rsplit('=').next(), "weapon": {"items": [{"gbId": 21010016}]}})
            };
            json!({"code": 200, "data": data}).to_string()
        }
    }
    impl Http for Platform {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
            self.asked.lock().unwrap().push(url.trim_start_matches(BASE_URL).to_string());
            // Como a de verdade: o detalhe só vem no idioma do guia (aqui, japonês).
            if url.contains("/info?") && !headers.contains(&("x-language", "ja")) {
                return Ok(br#"{"code": 200, "data": null}"#.to_vec());
            }
            Ok(self.body(url).into_bytes())
        }
        fn post_json(&self, _: &str, _: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn previous(&self, url: &str, _: &[(&str, &str)]) -> Option<Vec<u8>> {
            self.kept.get(url).map(|b| b.clone().into_bytes())
        }
    }

    #[test]
    fn todos_os_guias_do_mais_curtido_e_so_baixa_o_que_mudou() {
        let first = Platform { now: 200, ..Default::default() };
        let b = KuroGuides::default().fetch(&first, &[], &|_, _| Ok(())).unwrap();
        let x = &b.resonator_extras[0];
        assert_eq!(x.guides.iter().map(|g| (g.guide_id, g.likes)).collect::<Vec<_>>(), vec![(2, 50), (1, 5)]);
        assert_eq!(x.build.as_ref().unwrap().guide_id, 2);
        assert_eq!(first.asked.lock().unwrap().iter().filter(|u| u.contains("/info?")).count(), 2);
        // Segundo sync: o guia 2 foi editado, o 1 não.
        let kept = first.asked.lock().unwrap().iter().map(|u| (format!("{BASE_URL}{u}"), first.body(u))).collect();
        let second = Platform { now: 300, kept, ..Default::default() };
        let b = KuroGuides::default().fetch(&second, &[], &|_, _| Ok(())).unwrap();
        assert!(b.resonator_extras[0].guides.iter().all(|g| g.has_build()));
        let asked: Vec<String> = second.asked.lock().unwrap().iter().filter(|u| u.contains("/info?")).cloned().collect();
        assert_eq!(asked, vec!["/introduction/info?id=2"]);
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
