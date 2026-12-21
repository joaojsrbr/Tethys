//! Fonte complementar: tabelas do cliente do jogo, do dump público
//! [Arikatsu/WutheringWaves_Data](https://github.com/Arikatsu/WutheringWaves_Data) (`BinData`).
//!
//! Daqui sai o sistema de ecos dourados (5★) que a tela Builds usa:
//! - atributo principal possível em cada custo (grupos 501 = custo 4, 502 = 3, 503 = 1) e o
//!   atributo fixo que sempre vem junto;
//! - crescimento do valor por nível, nível máximo e os níveis que liberam sub-atributo;
//! - os tipos de sub-atributo e o custo máximo da formação.
//!
//! Os valores que cada sub-atributo pode sortear NÃO estão no cliente. Vêm de uma tabela da
//! comunidade ([`SUB_ROLLS`]), com a fonte anotada em `EchoSystem::rolls_source`.

use crate::http::Http;
use crate::model::*;
use crate::source::{Batch, RawSink, Source};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeMap;

pub const BASE_URL: &str = "https://raw.githubusercontent.com/Arikatsu/WutheringWaves_Data/master/BinData";

const FILES: [&str; 7] = [
    "phantom/phantommainproperty",
    "phantom/phantommainpropitem",
    "phantom/phantomsubproperty",
    "phantom/phantomgrowth",
    "phantom/phantomquality",
    "common_param/commonparam",
    "property/propertyindex",
];

/// Grupo de sorteio do atributo principal de cada custo (eco 5★).
const COST_GROUPS: [(u8, u64); 3] = [(4, 501), (3, 502), (1, 503)];

/// Atributos "verdes" (HP, ATQ, DEF): `AddType` 2 = porcentagem, 1 = valor fixo.
const GREEN: [u32; 3] = [10002, 10007, 10010];

/// Valores que cada sub-atributo pode sortear (oito degraus fixos; ATQ e DEF fixos têm quatro).
/// O cliente não traz essa lista. Fonte: wuwa.uk/articles/echo-substat-math, conferida com
/// wutheringwaves.party (mínimos, máximos e degraus) e a wiki da comunidade (12/2026).
const DMG_ROLLS: &[f64] = &[6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6];
pub const SUB_ROLLS: &[(&str, &[f64])] = &[
    ("8%", &[6.3, 6.9, 7.5, 8.1, 8.7, 9.3, 9.9, 10.5]),
    ("9%", &[12.6, 13.8, 15.0, 16.2, 17.4, 18.6, 19.8, 21.0]),
    ("10007%", DMG_ROLLS),
    ("10002%", DMG_ROLLS),
    ("10010%", &[8.1, 9.0, 10.0, 10.9, 11.8, 12.8, 13.8, 14.7]),
    ("11%", &[6.8, 7.6, 8.4, 9.2, 10.0, 10.8, 11.6, 12.4]),
    ("14%", DMG_ROLLS),
    ("17%", DMG_ROLLS),
    ("18%", DMG_ROLLS),
    ("19%", DMG_ROLLS),
    ("10007", &[30.0, 40.0, 50.0, 60.0]),
    ("10010", &[40.0, 50.0, 60.0, 70.0]),
    ("10002", &[320.0, 360.0, 390.0, 430.0, 470.0, 510.0, 540.0, 580.0]),
];
pub const ROLLS_SOURCE: &str = "wuwa.uk, conferida com wutheringwaves.party";

pub struct EchoTables {
    pub base_url: String,
}

impl Default for EchoTables {
    fn default() -> Self {
        Self { base_url: BASE_URL.into() }
    }
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn u(v: &Value) -> Option<u64> {
    v.as_u64()
}

/// Monta o sistema de ecos a partir das tabelas (na ordem de [`FILES`]).
pub fn system_from_tables(t: &[Value; 7]) -> Result<EchoSystem> {
    let [main, items, subs, growth, quality, param, props] = t;
    let props: BTreeMap<u64, &Value> = arr(props).iter().filter_map(|p| Some((u(&p["Id"])?, p))).collect();
    let stat = |prop: u64, add_type: u64| -> Result<EchoStat> {
        let prop32 = prop as u32;
        let p = props.get(&prop).with_context(|| format!("propriedade {prop} fora da propertyindex"))?;
        // Bônus de dano de elemento: `DamageChangeElementN`, N = id do elemento da biblioteca.
        let element_id = p["Key"].as_str().and_then(|k| k.strip_prefix("DamageChangeElement")).and_then(|n| n.parse().ok());
        let pct = if GREEN.contains(&prop32) { add_type == 2 } else { p["IsPercent"].as_bool().unwrap_or(false) };
        Ok(EchoStat { key: format!("{prop}{}", if pct { "%" } else { "" }), pct, element_id, base: 0.0, rolls: vec![] })
    };
    // Valor na unidade da tela: porcentagem (base 10000 → /100) ou valor fixo.
    let value = |raw: f64, pct: bool| if pct { raw / 100.0 } else { raw };
    let items: BTreeMap<u64, &Value> = arr(items).iter().filter_map(|i| Some((u(&i["Id"])?, i))).collect();
    let item_stat = |id: u64| -> Result<(EchoStat, u64)> {
        let i = items.get(&id).with_context(|| format!("item de atributo {id} não existe"))?;
        let mut s = stat(u(&i["PropId"]).context("PropId")?, u(&i["AddType"]).unwrap_or(1))?;
        s.base = value(i["StandardProperty"].as_f64().context("StandardProperty")?, s.pct);
        Ok((s, u(&i["GrowthId"]).unwrap_or(1)))
    };
    let mut by_cost = vec![];
    let mut growth_id = None;
    for (cost, group) in COST_GROUPS {
        let mut stats = vec![];
        let mut fixed = None;
        for m in arr(main).iter().filter(|m| u(&m["RandGroupId"]) == Some(group)) {
            let pg = arr(&m["PropGroup"]);
            let (a, ga) = item_stat(pg.first().and_then(u).context("PropGroup vazio")?)?;
            let (b, gb) = item_stat(pg.get(1).and_then(u).context("PropGroup sem fixo")?)?;
            for g in [ga, gb] {
                anyhow::ensure!(*growth_id.get_or_insert(g) == g, "atributos com crescimentos diferentes ({g})");
            }
            if !stats.iter().any(|s: &EchoStat| s.key == a.key) {
                stats.push(a);
            }
            fixed = Some(b);
        }
        anyhow::ensure!(!stats.is_empty(), "sem atributo principal para o custo {cost}");
        by_cost.push(CostStats { cost, stats, fixed: fixed.context("sem fixo")? });
    }
    let growth_id = growth_id.unwrap_or(1);
    let gold = arr(quality).iter().find(|q| u(&q["Quality"]) == Some(5)).context("sem qualidade 5")?;
    let max_level = u(&gold["LevelLimit"]).context("LevelLimit")? as u32;
    let sub_unlock: Vec<u32> = arr(&gold["SlotUnlockLevel"]).iter().filter_map(u).map(|x| x as u32).collect();
    let mut levels: BTreeMap<u32, f64> = BTreeMap::new();
    for g in arr(growth).iter().filter(|g| u(&g["GrowthId"]) == Some(growth_id)) {
        levels.insert(u(&g["Level"]).unwrap_or(0) as u32, g["Value"].as_f64().unwrap_or(0.0) / 10_000.0);
    }
    let growth: Vec<f64> = (0..=max_level).map(|l| levels.get(&l).copied().with_context(|| format!("sem crescimento no nível {l}"))).collect::<Result<_>>()?;
    let mut sub_stats: Vec<EchoStat> = vec![];
    for s in arr(subs) {
        let st = stat(u(&s["PropId"]).context("PropId")?, u(&s["AddType"]).unwrap_or(1))?;
        if sub_stats.iter().any(|x| x.key == st.key) {
            continue;
        }
        let rolls = SUB_ROLLS.iter().find(|(k, _)| *k == st.key).map(|(_, r)| r.to_vec()).unwrap_or_default();
        sub_stats.push(EchoStat { rolls, ..st });
    }
    let total_cost = arr(param).iter().find(|p| p["KeyName"].as_str() == Some("PhantomTotalCost")).and_then(|p| u(&p["Value"])).context("sem PhantomTotalCost")? as u32;
    Ok(EchoSystem { total_cost, max_level, sub_unlock, growth, costs: by_cost, subs: sub_stats, rolls_source: ROLLS_SOURCE.into() })
}

impl Source for EchoTables {
    fn info(&self, _langs: &[String]) -> SourceInfo {
        SourceInfo {
            id: "echo_tables".into(),
            name: "Tabelas do jogo (sistema de ecos)".into(),
            base_url: self.base_url.clone(),
            endpoints: FILES.iter().map(|f| format!("/{f}.json")).collect(),
        }
    }

    fn fetch(&self, http: &dyn Http, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut tables: Vec<Value> = vec![];
        for f in FILES {
            let url = format!("{}/{f}.json", self.base_url);
            let body = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
            raw_sink(&format!("raw/echo_tables/{}.json", f.replace('/', "_")), &body)?;
            tables.push(serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))?);
        }
        let t: [Value; 7] = tables.try_into().map_err(|_| anyhow::anyhow!("tabelas incompletas"))?;
        Ok(Batch { echo_system: Some(system_from_tables(&t)?), ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tables() -> [Value; 7] {
        [
            json!([{"Id": 1, "RandGroupId": 501, "PropGroup": [11, 21]}, {"Id": 2, "RandGroupId": 501, "PropGroup": [12, 21]},
                   {"Id": 3, "RandGroupId": 502, "PropGroup": [13, 22]}, {"Id": 4, "RandGroupId": 503, "PropGroup": [14, 23]}]),
            json!([{"Id": 11, "PropId": 8, "AddType": 1, "StandardProperty": 440, "GrowthId": 1},
                   {"Id": 12, "PropId": 10007, "AddType": 2, "StandardProperty": 660, "GrowthId": 1},
                   {"Id": 13, "PropId": 22, "AddType": 1, "StandardProperty": 600, "GrowthId": 1},
                   {"Id": 14, "PropId": 10002, "AddType": 2, "StandardProperty": 456, "GrowthId": 1},
                   {"Id": 21, "PropId": 10007, "AddType": 1, "StandardProperty": 30, "GrowthId": 1},
                   {"Id": 22, "PropId": 10007, "AddType": 1, "StandardProperty": 20, "GrowthId": 1},
                   {"Id": 23, "PropId": 10002, "AddType": 1, "StandardProperty": 456, "GrowthId": 1}]),
            json!([{"Id": 1, "PropId": 10007, "AddType": 1}, {"Id": 2, "PropId": 8, "AddType": 1}, {"Id": 3, "PropId": 8, "AddType": 1}]),
            json!((0..=25).map(|l| json!({"GrowthId": 1, "Level": l, "Value": 10000 + 1600 * l})).collect::<Vec<_>>()),
            json!([{"Quality": 5, "LevelLimit": 25, "SlotUnlockLevel": [5, 10, 15, 20, 25]}]),
            json!([{"KeyName": "PhantomTotalCost", "Value": 12}]),
            json!([{"Id": 8, "Key": "Crit", "IsPercent": true}, {"Id": 22, "Key": "DamageChangeElement1", "IsPercent": true},
                   {"Id": 10002, "Key": "LifeMax", "IsPercent": false}, {"Id": 10007, "Key": "Atk", "IsPercent": false}]),
        ]
    }

    #[test]
    fn sistema_de_ecos_das_tabelas() {
        let s = system_from_tables(&tables()).unwrap();
        assert_eq!((s.total_cost, s.max_level), (12, 25));
        assert_eq!(s.sub_unlock, vec![5, 10, 15, 20, 25]);
        // Crescimento: ×5 no +25.
        assert!((s.growth[25] - 5.0).abs() < 1e-9);
        let c4 = s.cost(4).unwrap();
        assert_eq!(c4.stats.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), vec!["8%", "10007%"]);
        // Taxa crítica 4,4% no +0 → 22% no +25; ATQ fixo 30 → 150.
        assert!((s.value(&c4.stats[0], 25) - 22.0).abs() < 1e-9);
        assert_eq!(c4.fixed.key, "10007");
        assert!((s.value(&c4.fixed, 25) - 150.0).abs() < 1e-9);
        // Elemento vem da chave `DamageChangeElementN`.
        assert_eq!(s.cost(3).unwrap().stats[0].element_id, Some(1));
        // Sub-atributos sem repetir, com os valores do sorteio.
        assert_eq!(s.subs.len(), 2);
        assert_eq!(s.subs[1].rolls.len(), 8);
    }
}
