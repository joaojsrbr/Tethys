//! Encore: materiais (itens), Echoes + Sonatas, Inimigos e Regiões (emblemas).

use crate::encore::Encore;
use crate::http::Http;
use crate::model::*;
use crate::source::{Batch, RawSink};
use crate::text::{plain, rich};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|x| !x.is_empty() && *x != "0").map(String::from)
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// Custo do eco pelo grupo de sorteio do atributo principal (501 = 4, 502 = 3, 503 = 1).
fn echo_cost(v: &Value) -> Option<u8> {
    match v["MainProp"]["RandGroupId"].as_u64()? {
        501 => Some(4),
        502 => Some(3),
        503 => Some(1),
        _ => None,
    }
}

/// Do detalhe de um Echo: (id do efeito, peças, texto já com os valores, se a fonte trouxer).
/// `FetterDetails[nome].EffectDescriptions` segue a ordem do `FetterMap` do grupo.
fn fetters_of(v: &Value) -> Vec<(u32, u32, Option<String>)> {
    let mut out = vec![];
    for g in arr(&v["FetterGroupDetails"]) {
        let descs = g["Group"]["FetterGroupName"].as_str().map(|n| arr(&v["FetterDetails"][n]["EffectDescriptions"])).unwrap_or_default();
        for (k, m) in arr(&g["Group"]["FetterMap"]).iter().enumerate() {
            if let (Some(n), Some(f)) = (m["Key"].as_u64(), m["Value"].as_u64()) {
                let t = descs.get(k).and_then(|d| d.as_str()).map(str::trim).filter(|t| !t.is_empty() && !has_param(t)).map(String::from);
                out.push((f as u32, n as u32, t));
            }
        }
    }
    out
}

/// O texto ainda tem um marcador `{n}` sem valor?
fn has_param(t: &str) -> bool {
    t.match_indices('{').any(|(i, _)| {
        let tail = &t[i + 1..];
        let n = tail.chars().take_while(char::is_ascii_digit).count();
        n > 0 && tail[n..].starts_with('}')
    })
}

/// Algumas listas vêm como array; outras como `{"chave": [...]}` (muda por idioma).
fn list_of(v: &Value) -> Vec<Value> {
    if let Some(a) = v.as_array() {
        return a.clone();
    }
    v.as_object().and_then(|o| o.values().find_map(|x| x.as_array().cloned())).unwrap_or_default()
}

/// Sonata em construção: nome, ícone e efeitos (id do efeito, texto).
type SonataDraft = (Localized, Option<AssetPath>, Vec<(u32, Rich)>);

impl Encore {
    fn get_list(&self, http: &dyn Http, path: &str, raw: &str, raw_sink: RawSink) -> Result<Value> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
        raw_sink(raw, &body)?;
        serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))
    }

    fn localized(by_lang: &[(String, Vec<Value>)], id: u64, key: &str) -> Localized {
        by_lang
            .iter()
            .filter_map(|(l, list)| list.iter().find(|x| x["Id"].as_u64() == Some(id)).and_then(|x| s(&x[key])).map(|n| (l.clone(), plain(&n))))
            .collect()
    }

    /// Itens referenciados pelos custos já coletados no batch (nome em cada idioma + ícone).
    pub(crate) fn fetch_items(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink, batch: &mut Batch) -> Result<()> {
        let mut wanted: BTreeSet<u32> = BTreeSet::new();
        for d in &batch.details {
            d.ascension.iter().flat_map(|a| &a.items).for_each(|i| {
                wanted.insert(i.id);
            });
            d.skill_costs.iter().flat_map(|c| &c.items).for_each(|i| {
                wanted.insert(i.id);
            });
            d.stat_nodes.iter().flat_map(|n| &n.cost).for_each(|i| {
                wanted.insert(i.id);
            });
            d.skills.iter().flat_map(|s| &s.cost).for_each(|i| {
                wanted.insert(i.id);
            });
        }
        for d in &batch.weapon_details {
            d.ascension.iter().flat_map(|a| &a.items).for_each(|i| {
                wanted.insert(i.id);
            });
        }
        let mut by_lang = vec![];
        for lang in langs {
            let v = self.get_list(http, &format!("/api/{lang}/item"), &format!("raw/encore/item.{lang}.json"), raw_sink)?;
            by_lang.push((lang.clone(), list_of(&v)));
        }
        let Some((_, primary)) = by_lang.first() else { return Ok(()) };
        for it in primary {
            let Some(id) = it["Id"].as_u64() else { continue };
            // Materiais de EXP (tipo 11 = Resonator, 12 = arma) entram sempre: não aparecem nos
            // custos, mas a Mesa de farm converte EXP em poções/núcleos.
            let exp_material = matches!(it["TypeId"].as_u64(), Some(11 | 12));
            if !wanted.contains(&(id as u32)) && !exp_material {
                continue;
            }
            let icon = s(&it["Icon"]).and_then(|p| self.asset(&p));
            if let Some(a) = &icon {
                batch.assets.push(a.clone());
            }
            batch.items.push(Item {
                id: id as u32,
                name: Self::localized(&by_lang, id, "Name"),
                rarity: it["QualityId"].as_u64().unwrap_or(0) as u8,
                icon: icon.map(|a| a.path),
                exp: None,
                tag: None,
                sources: vec![],
            });
        }
        Ok(())
    }

    pub(crate) fn fetch_echoes(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink, batch: &mut Batch) -> Result<()> {
        let mut by_lang = vec![];
        for lang in langs {
            let v = self.get_list(http, &format!("/api/{lang}/echo"), &format!("raw/encore/echo.{lang}.json"), raw_sink)?;
            by_lang.push((lang.clone(), list_of(&v)));
        }
        let Some((_, primary)) = by_lang.first() else { return Ok(()) };
        let primary = primary.clone();
        // Sonatas: nome por idioma e efeitos (texto) vêm da lista; as peças vêm do detalhe.
        let mut sonatas: BTreeMap<u32, SonataDraft> = BTreeMap::new();
        for (order, e) in primary.iter().enumerate() {
            let Some(id) = e["Id"].as_u64() else { continue };
            let icon = s(&e["Icon"]).and_then(|p| self.asset(&p));
            if let Some(a) = &icon {
                batch.assets.push(a.clone());
            }
            let mut sets = vec![];
            for g in arr(&e["FetterGroups"]) {
                let Some(gid) = g["Id"].as_u64().map(|x| x as u32) else { continue };
                sets.push(gid);
                sonatas.entry(gid).or_insert_with(|| {
                    let name: Localized = by_lang
                        .iter()
                        .filter_map(|(l, list)| {
                            list.iter()
                                .flat_map(|x| arr(&x["FetterGroups"]))
                                .find(|x| x["Id"].as_u64() == Some(gid as u64))
                                .and_then(|x| s(&x["Name"]))
                                .map(|n| (l.clone(), n))
                        })
                        .collect();
                    let icon = s(&g["Icon"]).and_then(|p| self.asset(&p));
                    if let Some(a) = &icon {
                        batch.assets.push(a.clone());
                    }
                    let effects = arr(&g["Fetters"]).iter().filter_map(|f| Some((f["Id"].as_u64()? as u32, rich(&s(&f["EffectDescription"])?)))).collect();
                    (name, icon.map(|a| a.path), effects)
                });
            }
            let class = e["Rarity"].as_u64().unwrap_or(0) as u8;
            batch.echoes.push(Echo {
                id: id as u32,
                name: Self::localized(&by_lang, id, "Name"),
                class,
                // O `Element` da lista está errado em mais da metade dos ecos: o certo sai da habilidade
                // e do inimigo, ao ler a biblioteca (`echo_element`).
                element_id: None,
                icon: icon.map(|a| a.path),
                sonatas: sets,
                source_order: order as u32,
                has_detail: false,
                // Refeitos pelo detalhe (grupo do atributo principal, tipo e qualidade).
                cost: cost_of_class(class),
                equippable: false,
            });
        }

        // Detalhes (habilidade + peças das sonatas)
        let lang = langs.first().cloned().unwrap_or_else(|| "en".into());
        let ids: Vec<u32> = batch.echoes.iter().map(|e| e.id).collect();
        let endpoint = |id: u32| format!("/api/{lang}/echo/{id}");
        let raw_path = |id: u32| format!("raw/encore/echo/{id}.{lang}.json");
        let (got, failed) = self.fetch_many(http, &ids, &endpoint, &raw_path, raw_sink);
        let mut pieces: BTreeMap<u32, u32> = BTreeMap::new(); // fetter id → peças
        // Texto do efeito já com os valores: a lista traz "{0}" nas Sonatas mais novas, o detalhe
        // traz `FetterDetails[nome].EffectDescriptions` preenchido, na ordem do `FetterMap`.
        let mut filled: BTreeMap<u32, String> = BTreeMap::new(); // fetter id → texto
        for (id, v) in got {
            for (f, n, t) in fetters_of(&v) {
                pieces.insert(f, n);
                if let Some(t) = t {
                    filled.entry(f).or_insert(t);
                }
            }
            let sk = &v["Skill"];
            let mut asset = |x: &Value| -> Option<AssetPath> {
                let a = self.asset(x.as_str()?)?;
                let p = a.path.clone();
                batch.assets.push(a);
                Some(p)
            };
            let d = EchoDetail {
                id,
                lang: lang.clone(),
                art: asset(&v["IconBig"]).or_else(|| asset(&v["IconMiddle"])),
                skill_icon: asset(&sk["BattleViewIcon"]),
                skill: s(&sk["DescriptionEx"]).map(|t| rich(&t)),
                skill_short: s(&sk["SimplyDescription"]).map(|t| rich(&t)),
                cooldown: sk["SkillCD"].as_f64().filter(|c| *c > 0.0),
            };
            if let Some(e) = batch.echoes.iter_mut().find(|e| e.id == id) {
                e.has_detail = true;
                if let Some(c) = echo_cost(&v) {
                    e.cost = Some(c);
                }
                e.equippable = v["PhantomType"].as_u64() == Some(1) && v["QualityId"].as_u64() == Some(5);
            }
            batch.echo_details.push(d);
        }
        batch.details_failed.extend(failed);
        batch.sonatas = sonatas
            .into_iter()
            .map(|(id, (name, icon, effects))| Sonata {
                id,
                name,
                icon,
                effects: effects
                    .into_iter()
                    .map(|(fid, text)| {
                        let text = match filled.get(&fid) {
                            Some(t) if has_param(&text) => rich(t),
                            _ => text,
                        };
                        SonataEffect { pieces: pieces.get(&fid).copied(), text }
                    })
                    .collect(),
            })
            .collect();
        Ok(())
    }

    pub(crate) fn fetch_monsters(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink, batch: &mut Batch) -> Result<()> {
        let mut by_lang = vec![];
        for lang in langs {
            let v = self.get_list(http, &format!("/api/{lang}/monster"), &format!("raw/encore/monster.{lang}.json"), raw_sink)?;
            by_lang.push((lang.clone(), list_of(&v)));
        }
        let Some((_, primary)) = by_lang.first() else { return Ok(()) };
        let primary = primary.clone();
        let lang = langs.first().cloned().unwrap_or_else(|| "en".into());
        let ids: Vec<u32> = primary.iter().filter_map(|m| m["Id"].as_u64().map(|x| x as u32)).collect();
        let endpoint = |id: u32| format!("/api/{lang}/monster/{id}");
        let raw_path = |id: u32| format!("raw/encore/monster/{id}.{lang}.json");
        let (got, failed) = self.fetch_many(http, &ids, &endpoint, &raw_path, raw_sink);
        let desc: BTreeMap<u32, Rich> = got.iter().filter_map(|(id, v)| Some((*id, rich(&s(&v["DiscoveredDes"])?)))).collect();
        batch.details_failed.extend(failed);
        for (order, m) in primary.iter().enumerate() {
            let Some(id) = m["Id"].as_u64() else { continue };
            let icon = s(&m["Icon"]).and_then(|p| self.asset(&p));
            let eicon = s(&m["Element"]["Icon"]).and_then(|p| self.asset(&p));
            for a in [&icon, &eicon].into_iter().flatten() {
                batch.assets.push(a.clone());
            }
            let element_name: Localized = by_lang
                .iter()
                .filter_map(|(l, list)| list.iter().find(|x| x["Id"].as_u64() == Some(id)).and_then(|x| s(&x["Element"]["Name"])).map(|n| (l.clone(), n)))
                .collect();
            batch.monsters.push(Monster {
                id: id as u32,
                name: Self::localized(&by_lang, id, "Name"),
                class: m["RarityId"].as_u64().unwrap_or(0) as u8,
                element_name,
                element_icon: eicon.map(|a| a.path),
                icon: icon.map(|a| a.path),
                description: desc.get(&(id as u32)).cloned(),
                source_order: order as u32,
            });
        }
        Ok(())
    }

    /// Países (relatórios de exploração): nome em cada idioma e o emblema oficial (`Logo`).
    pub(crate) fn fetch_regions(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink, batch: &mut Batch) -> Result<()> {
        let mut by_lang = vec![];
        for lang in langs {
            let v = self.get_list(http, &format!("/api/{lang}/arearp"), &format!("raw/encore/arearp.{lang}.json"), raw_sink)?;
            by_lang.push((lang.clone(), list_of(&v)));
        }
        let Some((_, primary)) = by_lang.first() else { return Ok(()) };
        for c in primary {
            let Some(id) = c["Id"].as_u64() else { continue };
            let logo = s(&c["Logo"]).and_then(|p| self.asset(&p));
            if let Some(a) = &logo {
                batch.assets.push(a.clone());
            }
            batch.regions.push(Region { id: id as u32, name: Self::localized(&by_lang, id, "Title"), logo: logo.map(|a| a.path) });
        }
        // Regiões que a Encore não lista nos relatórios. A ligação região → emblema vem da wiki
        // (navegação "Resonators" de wutheringwaves.fandom.com, que mostra o emblema de cada
        // região); a imagem é a oficial do jogo, servida pela Encore. Os nomes são os da Origem
        // no perfil oficial de cada idioma.
        for (id, names, logo) in WIKI_REGIONS {
            if batch.regions.iter().any(|r| r.name.values().any(|n| names.iter().any(|(_, x)| n == x))) {
                continue;
            }
            let logo = self.asset(&format!("{FORCE_LOGO}/{logo}"));
            if let Some(a) = &logo {
                batch.assets.push(a.clone());
            }
            let name = names.iter().filter(|(l, _)| langs.iter().any(|x| x == l)).map(|(l, n)| (l.to_string(), n.to_string())).collect();
            batch.regions.push(Region { id: *id, name, logo: logo.map(|a| a.path) });
        }
        Ok(())
    }
}

const FORCE_LOGO: &str = "/Game/Aki/UI/UIResources/Common/Image/IconForceLogo";

/// (id próprio, nome por idioma, textura do emblema) de uma região cuja ligação vem da wiki.
type WikiRegion = (u32, &'static [(&'static str, &'static str)], &'static str);
pub(crate) const WIKI_REGIONS: &[WikiRegion] = &[
    (90_001, &[("pt", "Nova Federação"), ("en", "New Federation")], "T_Logo_23_UI"),
    (90_002, &[("pt", "Lahai-Roi"), ("en", "Lahai-Roi")], "T_Logo_18_UI"),
];

#[cfg(test)]
mod param_tests {
    #[test]
    fn marcador_sem_valor() {
        assert!(super::has_param("Cura + {0}."));
        assert!(!super::has_param("Cura + 10%."));
        assert!(!super::has_param("{texto}"));
    }

    #[test]
    fn efeito_preenchido_pelo_detalhe() {
        let v = serde_json::json!({
            "FetterGroupDetails": [{"Group": {"Id": 25, "FetterGroupName": "Halo", "FetterMap": [{"Key": 2, "Value": 252}, {"Key": 5, "Value": 255}]}}],
            "FetterDetails": {"Halo": {"EffectDescriptions": ["Cura + 10%.", "Efeito {0}"]}}
        });
        let f = super::fetters_of(&v);
        assert_eq!(f[0], (252, 2, Some("Cura + 10%.".into())));
        // Ainda com marcador: não serve.
        assert_eq!(f[1], (255, 5, None));
    }
}
