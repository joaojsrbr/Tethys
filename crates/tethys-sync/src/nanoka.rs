//! Fonte complementar: Nanoka (`static.nanoka.cc`), dados extraídos do jogo.
//!
//! Não traz português, então não substitui a Encore em nada que é texto. Entra só com números
//! e ids que a Encore não tem:
//! - `recommend.weapon` de cada Resonator: as armas que o próprio jogo recomenda;
//! - `level_exp`: EXP de cada nível para o próximo;
//! - `skill_trees[].skill.damage`: elemento, atributo, tipo e taxa inteira de cada dano;
//! - quanto EXP cada poção/núcleo dá (lido do texto do item: "Provides 20,000 Resonator EXP.").
//!
//! Usa a versão `live` do manifesto (a do jogo publicado), nunca a `latest`, que pode ser de
//! uma versão ainda não lançada.

use crate::http::Http;
use crate::model::*;
use crate::source::{Batch, RawSink, ResonatorExtra, SkillText, Source};
use anyhow::{Context, Result};
use serde_json::Value;
use std::sync::Mutex;

pub const BASE_URL: &str = "https://static.nanoka.cc";
/// Único idioma usado: os campos que lemos são números; o texto do item só serve para o EXP.
const LANG: &str = "en";

pub struct Nanoka {
    pub base_url: String,
}

impl Default for Nanoka {
    fn default() -> Self {
        Self { base_url: BASE_URL.into() }
    }
}

impl Nanoka {
    fn get(&self, http: &dyn Http, path: &str, raw: &str, raw_sink: RawSink) -> Result<Value> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
        raw_sink(raw, &body)?;
        serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))
    }

    /// Versão publicada do jogo segundo o manifesto.
    fn live_version(&self, http: &dyn Http, raw_sink: RawSink) -> Result<String> {
        let m = self.get(http, "/manifest.json", "raw/nanoka/manifest.json", raw_sink)?;
        m["ww"]["live"].as_str().map(String::from).context("manifesto da Nanoka sem ww.live")
    }
}

/// "Provides 20,000 Resonator EXP." → 20000. `None` se o texto não tiver esse formato.
pub fn parse_exp(desc: &str) -> Option<u32> {
    let rest = &desc[desc.find("Provides ")? + "Provides ".len()..];
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == ',').filter(|c| *c != ',').collect();
    let after = &rest[rest.find(|c: char| !(c.is_ascii_digit() || c == ',')).unwrap_or(rest.len())..];
    if !after.contains("EXP") {
        return None;
    }
    num.parse().ok().filter(|n| *n > 0)
}

fn u32s(v: &Value) -> Vec<u32> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).collect()).unwrap_or_default()
}

/// Os danos de um Resonator, na ordem da tabela do jogo. Um dano repetido em dois nós da árvore
/// (Resonators com dois modos) entra uma vez.
pub fn damage_rows(d: &Value) -> Vec<DamageRow> {
    let mut out: Vec<DamageRow> = vec![];
    for node in d["skill_trees"].as_object().into_iter().flat_map(|o| o.values()) {
        let skill = &node["skill"];
        let kind = skill["type"].as_str().unwrap_or_default();
        for (id, x) in skill["damage"].as_object().into_iter().flatten() {
            let (Ok(id), Some(ty)) = (id.parse::<u64>(), x["type"].as_u64()) else { continue };
            let rate = u32s(&x["rate_lv"]);
            if rate.is_empty() || out.iter().any(|r| r.id == id) {
                continue;
            }
            out.push(DamageRow {
                id,
                skill: kind.into(),
                element: x["element"].as_u64().unwrap_or(0) as u32,
                stat: x["related_property"].as_str().unwrap_or_default().into(),
                kind: ty as u8,
                rate,
            });
        }
    }
    out.sort_by_key(|r| r.id);
    out
}

/// Pontos de Bônus de Ruptura de Sintonia que a pessoa já tem.
pub fn tune_boost(d: &Value) -> u32 {
    d["stats_weakness"]["weakness_mastery"].as_u64().unwrap_or(0) as u32
}

/// O nome e o texto de cada habilidade, em inglês, na ordem da árvore. Só entra em quem a fonte principal
/// ainda não traduziu (ver [`crate::encore::fill_texts`]).
pub fn skill_texts(d: &Value) -> Vec<SkillText> {
    let mut nodes: Vec<(u32, &Value)> = d["skill_trees"].as_object().into_iter().flatten().filter_map(|(k, n)| Some((k.parse().ok()?, &n["skill"]))).collect();
    nodes.sort_by_key(|x| x.0);
    let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    nodes
        .into_iter()
        .filter_map(|(_, s)| {
            let values: Vec<&str> = s["param"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or_default()).collect();
            Some(SkillText { kind: text(&s["type"])?, name: text(&s["name"])?, description: crate::text::rich(&filled(s["desc"].as_str()?, &values)) })
        })
        .collect()
}

/// Troca `{0}` pelo valor e `{Cus:…}` pela palavra: a tecla do PC, ou singular e plural pelo número antes.
pub(crate) fn filled(t: &str, values: &[&str]) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        let Some((code, after)) = tail.split_once('}') else {
            out.push('{');
            out.push_str(tail);
            return out;
        };
        let word = |key: &str| code.split([' ', ',']).find_map(|x| x.strip_prefix(key));
        if let Some(v) = code.parse::<usize>().ok().and_then(|i| values.get(i)) {
            out.push_str(v);
        } else if let Some(w) = word("PC=") {
            out.push_str(w);
        } else if let (Some(one), Some(many)) = (word("S="), word("P=")) {
            let n = out.trim_end().rsplit(|c: char| !c.is_ascii_digit()).next();
            out.push_str(if n == Some("1") { one } else { many });
        } else {
            out.push_str(&format!("{{{code}}}"));
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// De onde o material vem. "Early Access" é a mesma luta aberta antes do nível, então não conta.
fn origin(it: &Value, tags: &[u32]) -> Option<ItemOrigin> {
    let mut sources: Vec<String> = vec![];
    for s in it["source"].as_array()?.iter().filter_map(Value::as_str).map(str::trim) {
        if !s.is_empty() && !s.ends_with("Early Access") && !sources.iter().any(|x| x == s) {
            sources.push(s.to_owned());
        }
    }
    let id = it["id"].as_u64()? as u32;
    (!sources.is_empty()).then(|| ItemOrigin { id, tag: tags.first().copied(), sources })
}

impl Source for Nanoka {
    fn info(&self, _langs: &[String]) -> SourceInfo {
        SourceInfo {
            id: "nanoka".into(),
            name: "Nanoka".into(),
            base_url: self.base_url.clone(),
            endpoints: vec![
                "/manifest.json".into(),
                "/ww/{live}/character.json".into(),
                format!("/ww/{{live}}/{LANG}/character/{{id}}.json"),
                format!("/ww/{{live}}/{LANG}/item_all.json"),
            ],
        }
    }

    fn fetch(&self, http: &dyn Http, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut batch = Batch::default();
        let v = self.live_version(http, raw_sink)?;

        // --- Resonators: armas recomendadas e EXP por nível ---
        let index = self.get(http, &format!("/ww/{v}/character.json"), "raw/nanoka/character.json", raw_sink)?;
        let ids: Vec<u32> = index.as_object().map(|o| o.keys().filter_map(|k| k.parse().ok()).collect()).unwrap_or_default();
        let extras = Mutex::new(vec![]);
        let failed = Mutex::new(vec![]);
        crate::http::par_for_each(ids, 8, |id| {
            match self.get(http, &format!("/ww/{v}/{LANG}/character/{id}.json"), &format!("raw/nanoka/character/{id}.json"), raw_sink) {
                Ok(d) => extras.lock().unwrap().push(ResonatorExtra { id, recommended_weapons: u32s(&d["recommend"]["weapon"]), level_exp: u32s(&d["level_exp"]), damage: damage_rows(&d), skill_texts: skill_texts(&d), tune_boost: tune_boost(&d), ..Default::default() }),
                Err(e) => failed.lock().unwrap().push(format!("nanoka {id}: {e:#}")),
            }
        });
        batch.resonator_extras = extras.into_inner().unwrap();
        batch.resonator_extras.sort_by_key(|e| e.id);
        batch.details_failed = failed.into_inner().unwrap();

        // --- Materiais: o tipo, a origem e o EXP (tipo 11 = Resonator, 12 = arma) ---
        match self.get(http, &format!("/ww/{v}/{LANG}/item_all.json"), "raw/nanoka/item_all.json", raw_sink) {
            Ok(items) => {
                for it in items.as_object().into_iter().flat_map(|o| o.values()) {
                    let tags = u32s(&it["tag_num"]);
                    if let Some(o) = origin(it, &tags) {
                        batch.item_origin.push(o);
                    }
                    let kind = if tags.contains(&11) {
                        ExpKind::Resonator
                    } else if tags.contains(&12) {
                        ExpKind::Weapon
                    } else {
                        continue;
                    };
                    let (Some(id), Some(amount)) = (it["id"].as_u64(), it["desc"].as_str().and_then(parse_exp)) else { continue };
                    batch.item_exp.push((id as u32, ItemExp { kind, amount }));
                }
            }
            Err(e) => batch.details_failed.push(format!("nanoka itens: {e:#}")),
        }
        Ok(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::{damage_rows, origin, parse_exp, skill_texts};

    #[test]
    fn texto_em_ingles_com_os_valores() {
        let d = serde_json::json!({ "skill_trees": {
            "10": { "skill": { "type": "Outro Skill", "name": "Wind", "desc": "Lasts {0}." , "param": ["20s"] } },
            "9": { "skill": null },
            "2": { "skill": { "type": "Inherent Skill", "name": "Vow", "desc": "{Cus:Ipt,Touch=Tap PC=Press Gamepad=Press} to gain 1 {Cus:Sap,S=point P=points SapTag=0} and {0} {Cus:Sap,S=stack P=stacks SapTag=1} of <color=Dark>Bane</color>.", "param": ["6"] } },
        } });
        let t = skill_texts(&d);
        assert_eq!(t.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Vow", "Wind"]);
        assert_eq!(t[0].description, "Press to gain 1 point and 6 stacks of **Bane**.");
        assert_eq!(t[1].description, "Lasts 20s.");
    }

    #[test]
    fn danos_da_ficha() {
        let d = serde_json::json!({"skill_trees": {
            "2": {"skill": {"type": "Resonance Skill", "damage": {"20": {"element": 1, "related_property": "DEF", "type": 4, "rate_lv": [7249, 7843]}}}},
            "1": {"skill": {"type": "Normal Attack", "damage": {"10": {"element": 1, "related_property": "ATK", "type": 0, "rate_lv": [2720]}, "11": {"type": 0, "rate_lv": []}}}},
            "9": {"skill": null},
            "7": {"skill": {"type": "Resonance Skill", "damage": {"20": {"element": 1, "related_property": "DEF", "type": 4, "rate_lv": [7249, 7843]}}}}
        }});
        let r = damage_rows(&d);
        assert_eq!(r.iter().map(|x| (x.id, x.kind, x.stat.as_str(), x.rate.len())).collect::<Vec<_>>(), [(10, 0, "ATK", 1), (20, 4, "DEF", 2)]);
        assert_eq!(r[1].skill, "Resonance Skill");
    }

    #[test]
    fn origem_do_material() {
        let it = serde_json::json!({ "id": 7, "source": ["Supply Pack", "Hecate", "Hecate  - Early Access", "Hecate"] });
        let o = origin(&it, &[8]).unwrap();
        assert_eq!((o.id, o.tag, o.sources), (7, Some(8), vec!["Supply Pack".to_owned(), "Hecate".to_owned()]));
        assert!(origin(&serde_json::json!({ "id": 7, "source": [] }), &[8]).is_none());
        assert!(origin(&serde_json::json!({ "id": 7 }), &[8]).is_none());
    }

    #[test]
    fn exp_from_text() {
        assert_eq!(parse_exp("Provides 20,000 Resonator EXP."), Some(20000));
        assert_eq!(parse_exp("Provides 1,000 Weapon EXP."), Some(1000));
        assert_eq!(parse_exp("Provides 300 Weapon EXP."), Some(300));
        assert_eq!(parse_exp("The universal currency."), None);
        assert_eq!(parse_exp("Provides 5 Shell Credits."), None);
    }
}
