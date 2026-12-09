//! Fonte complementar: Nanoka (`static.nanoka.cc`), dados extraídos do jogo.
//!
//! Não traz português, então não substitui a Encore em nada que é texto. Entra só com números
//! e ids que a Encore não tem:
//! - `recommend.weapon` de cada Resonator: as armas que o próprio jogo recomenda;
//! - `level_exp`: EXP de cada nível para o próximo;
//! - quanto EXP cada poção/núcleo dá (lido do texto do item: "Provides 20,000 Resonator EXP.").
//!
//! Usa a versão `live` do manifesto (a do jogo publicado), nunca a `latest`, que pode ser de
//! uma versão ainda não lançada.

use crate::model::*;
use crate::source::{Batch, RawSink, ResonatorExtra, Source};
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
    fn get(&self, http: &reqwest::blocking::Client, path: &str, raw: &str, raw_sink: RawSink) -> Result<Value> {
        let url = format!("{}{path}", self.base_url);
        let body = http.get(&url).send().and_then(|r| r.error_for_status()).with_context(|| format!("GET {url}"))?.bytes()?;
        raw_sink(raw, &body)?;
        serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))
    }

    /// Versão publicada do jogo segundo o manifesto.
    fn live_version(&self, http: &reqwest::blocking::Client, raw_sink: RawSink) -> Result<String> {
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

    fn fetch(&self, http: &reqwest::blocking::Client, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut batch = Batch::default();
        let v = self.live_version(http, raw_sink)?;

        // --- Resonators: armas recomendadas e EXP por nível ---
        let index = self.get(http, &format!("/ww/{v}/character.json"), "raw/nanoka/character.json", raw_sink)?;
        let ids: Vec<u32> = index.as_object().map(|o| o.keys().filter_map(|k| k.parse().ok()).collect()).unwrap_or_default();
        let queue = Mutex::new(ids);
        let extras = Mutex::new(vec![]);
        let failed = Mutex::new(vec![]);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| loop {
                    let Some(id) = queue.lock().unwrap().pop() else { break };
                    match self.get(http, &format!("/ww/{v}/{LANG}/character/{id}.json"), &format!("raw/nanoka/character/{id}.json"), raw_sink) {
                        Ok(d) => extras.lock().unwrap().push(ResonatorExtra { id, recommended_weapons: u32s(&d["recommend"]["weapon"]), level_exp: u32s(&d["level_exp"]), team: None }),
                        Err(e) => failed.lock().unwrap().push(format!("nanoka {id}: {e:#}")),
                    }
                });
            }
        });
        batch.resonator_extras = extras.into_inner().unwrap();
        batch.resonator_extras.sort_by_key(|e| e.id);
        batch.details_failed = failed.into_inner().unwrap();

        // --- EXP dos materiais (tipo 11 = Resonator, 12 = arma) ---
        match self.get(http, &format!("/ww/{v}/{LANG}/item_all.json"), "raw/nanoka/item_all.json", raw_sink) {
            Ok(items) => {
                for it in items.as_object().into_iter().flat_map(|o| o.values()) {
                    let tags = u32s(&it["tag_num"]);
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
    use super::parse_exp;

    #[test]
    fn exp_from_text() {
        assert_eq!(parse_exp("Provides 20,000 Resonator EXP."), Some(20000));
        assert_eq!(parse_exp("Provides 1,000 Weapon EXP."), Some(1000));
        assert_eq!(parse_exp("Provides 300 Weapon EXP."), Some(300));
        assert_eq!(parse_exp("The universal currency."), None);
        assert_eq!(parse_exp("Provides 5 Shell Credits."), None);
    }
}
