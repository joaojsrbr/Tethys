//! Fonte: Encore API (api-v2.encore.moe), dados extraídos do cliente do jogo.
//! Formato descoberto em 2026-12-07; amostras em `data/samples/encore/`.

use crate::http::Http;
use crate::model::*;
use crate::source::{AssetRequest, Batch, RawSink, SkillText, Source};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const BASE_URL: &str = "https://api-v2.encore.moe";
const RESOURCE_PREFIX: &str = "/resource/Data";

/// Regiões cujo emblema a Encore não liga ao nome (a ligação vem da wiki), em português.
pub fn wiki_regions() -> impl Iterator<Item = &'static str> {
    crate::encore_more::WIKI_REGIONS.iter().filter_map(|r| r.1.iter().find(|n| n.0 == "pt")).map(|n| n.1)
}

#[derive(Debug, Deserialize)]
pub struct RawRoleList {
    #[serde(rename = "roleList")]
    pub role_list: Vec<RawRole>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct RawRole {
    pub id: u32,
    pub name: String,
    pub quality_id: u8,
    pub element: RawRef,
    pub role_head_icon: String,
    pub weapon_type: RawRef,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct RawRef {
    pub id: u32,
    pub name: String,
    pub icon: String,
}

pub struct Encore {
    pub base_url: String,
}

impl Default for Encore {
    fn default() -> Self {
        Self { base_url: BASE_URL.into() }
    }
}

impl Encore {
    fn endpoint(lang: &str) -> String {
        format!("/api/{lang}/character")
    }

    /// Converte um caminho de jogo (`/Game/Aki/...`) ou uma URL da Encore num pedido de asset.
    pub fn asset(&self, game_path_or_url: &str) -> Option<AssetRequest> {
        let path = match game_path_or_url.find(RESOURCE_PREFIX) {
            Some(i) => &game_path_or_url[i + RESOURCE_PREFIX.len()..],
            None => game_path_or_url,
        };
        let path = path.trim_start_matches('/');
        // Caminho de objeto Unreal: ".../T_X_UI.T_X_UI" → ".../T_X_UI"
        let path = match path.rsplit_once('/') {
            Some((dir, file)) if !file.ends_with(".webp") && file.contains('.') => {
                format!("{dir}/{}", file.split('.').next().unwrap_or(file))
            }
            _ => path.to_string(),
        };
        let path = path.as_str();
        if path.is_empty() || !path.chars().all(|c| c.is_ascii_alphanumeric() || "/_-.".contains(c)) || path.contains("..") {
            return None;
        }
        let path = if path.ends_with(".webp") { path.to_string() } else { format!("{path}.webp") };
        Some(AssetRequest {
            url: format!("{}{RESOURCE_PREFIX}/{path}", self.base_url),
            path: format!("assets/encore/{path}"),
        })
    }

    /// Normaliza as listas brutas (uma por idioma, a primeira manda na ordem) no modelo da biblioteca.
    pub fn normalize(&self, by_lang: &[(String, Vec<RawRole>)]) -> Batch {
        let mut batch = Batch::default();
        let Some((_, primary)) = by_lang.first() else { return batch };
        let en = by_lang.iter().find(|(l, _)| l == "en").map(|(_, r)| r).unwrap_or(primary);

        let lookup: Vec<(&String, BTreeMap<u32, &RawRole>)> =
            by_lang.iter().map(|(l, roles)| (l, roles.iter().map(|r| (r.id, r)).collect())).collect();
        let localized = |id: u32, pick: &dyn Fn(&RawRole) -> String| -> Localized {
            lookup.iter().filter_map(|(l, m)| m.get(&id).map(|r| ((*l).clone(), pick(r)))).collect()
        };

        let mut elements: BTreeMap<u32, Element> = BTreeMap::new();
        let mut weapons: BTreeMap<u32, WeaponType> = BTreeMap::new();
        // Mesmo nome em inglês + mesmo elemento = mesmo Resonator (variantes masc./fem. do Rover).
        let mut by_key: BTreeMap<(String, u32), usize> = BTreeMap::new();

        for (order, role) in en.iter().enumerate() {
            let key_of = |r: &RawRef| r.name.to_lowercase();

            elements.entry(role.element.id).or_insert_with(|| {
                let icon = self.asset(&role.element.icon);
                if let Some(a) = &icon { batch.assets.push(a.clone()); }
                Element {
                    id: role.element.id,
                    key: key_of(&role.element),
                    name: localized(role.id, &|r| r.element.name.clone()),
                    icon: icon.map(|a| a.path),
                }
            });
            weapons.entry(role.weapon_type.id).or_insert_with(|| {
                let icon = self.asset(&role.weapon_type.icon);
                if let Some(a) = &icon { batch.assets.push(a.clone()); }
                WeaponType {
                    id: role.weapon_type.id,
                    key: key_of(&role.weapon_type),
                    name: localized(role.id, &|r| r.weapon_type.name.clone()),
                    icon: icon.map(|a| a.path),
                }
            });

            let dedupe = (role.name.clone(), role.element.id);
            if let Some(&i) = by_key.get(&dedupe) {
                batch.resonators[i].variants.push(role.id);
                continue;
            }
            let icon = self.asset(&role.role_head_icon);
            if let Some(a) = &icon { batch.assets.push(a.clone()); }
            by_key.insert(dedupe, batch.resonators.len());
            batch.resonators.push(Resonator {
                id: role.id,
                variants: vec![role.id],
                source_order: order as u32,
                rarity: role.quality_id,
                name: localized(role.id, &|r| r.name.clone()),
                element_id: role.element.id,
                weapon_type_id: role.weapon_type.id,
                icon: icon.map(|a| a.path),
                source: "encore".into(),
                has_detail: false,
            });
        }
        batch.elements = elements.into_values().collect();
        batch.weapon_types = weapons.into_values().collect();
        // A fonte reutiliza o mesmo arquivo para mais de um Resonator: um asset, um download.
        batch.assets.sort_by(|a, b| a.path.cmp(&b.path));
        batch.assets.dedup_by(|a, b| a.path == b.path);
        batch
    }
}

impl Source for Encore {
    fn info(&self, langs: &[String]) -> SourceInfo {
        SourceInfo {
            id: "encore".into(),
            name: "Encore API".into(),
            base_url: self.base_url.clone(),
            endpoints: langs.iter().flat_map(|l| [Self::endpoint(l), format!("/api/{l}/weapon"), format!("/api/{l}/echo"), format!("/api/{l}/monster"), format!("/api/{l}/item"), format!("/api/{l}/arearp")]).collect(),
        }
    }

    fn fetch(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let mut by_lang = Vec::new();
        for lang in langs {
            let url = format!("{}{}", self.base_url, Self::endpoint(lang));
            let body = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
            raw_sink(&format!("raw/encore/character.{lang}.json"), &body)?;
            let list: RawRoleList = serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))?;
            by_lang.push((lang.clone(), list.role_list));
        }
        let mut batch = self.normalize(&by_lang);
        let primary = langs.first().cloned().unwrap_or_else(|| "en".into());
        self.fetch_details(http, &primary, raw_sink, &mut batch);
        // Armas: uma falha aqui não derruba os Resonators já obtidos.
        if let Err(e) = self.fetch_weapons(http, langs, raw_sink, &mut batch) {
            batch.details_failed.push(format!("armas: {e:#}"));
        }
        if let Err(e) = self.fetch_echoes(http, langs, raw_sink, &mut batch) {
            batch.details_failed.push(format!("echoes: {e:#}"));
        }
        if let Err(e) = self.fetch_monsters(http, langs, raw_sink, &mut batch) {
            batch.details_failed.push(format!("inimigos: {e:#}"));
        }
        if let Err(e) = self.fetch_regions(http, langs, raw_sink, &mut batch) {
            batch.details_failed.push(format!("regiões: {e:#}"));
        }
        // Por último: os itens dependem dos custos coletados acima.
        if let Err(e) = self.fetch_items(http, langs, raw_sink, &mut batch) {
            batch.details_failed.push(format!("itens: {e:#}"));
        }
        batch.assets.sort_by(|a, b| a.path.cmp(&b.path));
        batch.assets.dedup_by(|a, b| a.path == b.path);
        Ok(batch)
    }
}

impl Encore {
    fn detail_endpoint(lang: &str, id: u32) -> String {
        format!("/api/{lang}/character/{id}")
    }

    /// Busca o detalhe de cada Resonator em paralelo. Falha de um não derruba a sincronização.
    fn fetch_details(&self, http: &dyn Http, lang: &str, raw_sink: RawSink, batch: &mut Batch) {
        use std::sync::Mutex;
        let ids: Vec<u32> = batch.resonators.iter().map(|r| r.id).collect();
        let results: Mutex<Vec<(ResonatorDetail, Vec<AssetRequest>)>> = Mutex::new(vec![]);
        let failed: Mutex<Vec<String>> = Mutex::new(vec![]);
        crate::http::par_for_each(ids, 8, |id| {
            let url = format!("{}{}", self.base_url, Self::detail_endpoint(lang, id));
            let got = http.get(&url, &[]).and_then(|body| {
                raw_sink(&format!("raw/encore/character/{id}.{lang}.json"), &body)?;
                Ok(serde_json::from_slice::<serde_json::Value>(&body)?)
            });
            match got {
                Ok(v) => {
                    let mut assets = vec![];
                    let d = self.normalize_detail(id, lang, &v, &mut assets);
                    results.lock().unwrap().push((d, assets));
                }
                Err(e) => failed.lock().unwrap().push(format!("{url}: {e:#}")),
            }
        });
        let mut results = results.into_inner().unwrap();
        results.sort_by_key(|(d, _)| d.id);
        for (d, assets) in results {
            if let Some(r) = batch.resonators.iter_mut().find(|r| r.id == d.id) {
                r.has_detail = true;
            }
            batch.assets.extend(assets);
            batch.details.push(d);
        }
        batch.details_failed = failed.into_inner().unwrap();
        batch.assets.sort_by(|a, b| a.path.cmp(&b.path));
        batch.assets.dedup_by(|a, b| a.path == b.path);
    }

    /// Normaliza o JSON de detalhe. Leitura tolerante: campo ausente vira vazio, nunca valor inventado.
    pub fn normalize_detail(&self, id: u32, lang: &str, v: &serde_json::Value, assets: &mut Vec<AssetRequest>) -> ResonatorDetail {
        use crate::text::{plain, rich};
        use serde_json::Value;
        let s = |v: &Value| v.as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
        let content = |v: &Value| s(&v["Content"]);
        let mut asset = |v: &Value| -> Option<AssetPath> {
            let a = self.asset(v.as_str()?)?;
            let p = a.path.clone();
            assets.push(a);
            Some(p)
        };
        let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();

        let art = Art {
            banner: arr(&v["GachaViewInfo"]).iter().find_map(|g| asset(&g["UnderBgTexturePath"])),
            portrait: asset(&v["RoleHeadIconLarge"]),
            card: asset(&v["FormationRoleCard"]),
        };
        let mut tags = vec![];
        for t in arr(&v["Tags"]) {
            if let Some(name) = s(&t["TagName"]) {
                tags.push(RoleTag { name, description: s(&t["TagDesc"]).unwrap_or_default(), color: s(&t["TagNameColor"]), icon: asset(&t["TagIcon"]) });
            }
        }
        let fr = &v["favorRole"];
        let profile = [
            ("country", "Origem", &fr["Country"]),
            ("influence", "Afiliação", &fr["Influence"]),
            ("talent", "Poder de Ressonância", &fr["TalentName"]),
            ("talent_doc", "Avaliação", &fr["TalentCertification"]),
            ("cv_en", "Voz (EN)", &fr["CVNameEn"]),
            ("cv_jp", "Voz (JP)", &fr["CVNameJp"]),
            ("cv_ko", "Voz (KO)", &fr["CVNameKo"]),
            ("cv_cn", "Voz (CN)", &fr["CVNameCn"]),
        ]
        .into_iter()
        .filter_map(|(key, label, f)| Some(Fact { key: key.into(), label: label.into(), value: plain(&content(f)?) }))
        .collect();

        let mut stats = vec![];
        for p in arr(&v["Properties"]) {
            let mut levels: Vec<StatPoint> = vec![];
            for g in arr(&p["GrowthValues"]) {
                let Some(level) = g["level"].as_u64().map(|l| l as u32) else { continue };
                let (value, display) = match &g["value"] {
                    Value::Number(n) => (n.as_f64().unwrap_or(0.0), String::new()),
                    Value::String(t) => (t.trim_end_matches('%').parse::<f64>().unwrap_or(0.0), t.clone()),
                    _ => continue,
                };
                match levels.last_mut() {
                    Some(last) if last.level == level => *last = StatPoint { level, value, display },
                    _ => levels.push(StatPoint { level, value, display }),
                }
            }
            if levels.iter().all(|p| p.value == 0.0) {
                continue;
            }
            if let Some(name) = s(&p["Name"]) {
                stats.push(Stat { name, icon: asset(&p["Icon"]), levels });
            }
        }

        let mut skills = vec![];
        for (name, k) in shown_skills(v) {
            let attributes = arr(&k["SkillAttributes"])
                .iter()
                .filter_map(|a| {
                    Some(SkillAttribute {
                        name: s(&a["attributeName"])?,
                        values: arr(&a["values"]).iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                    })
                })
                .collect();
            skills.push(Skill {
                kind: s(&k["SkillType"]).unwrap_or_default(),
                name,
                description: rich(&s(&k["SkillDescribe"]).unwrap_or_default()),
                icon: asset(&k["Icon"]),
                attributes,
                cost: vec![],
            });
        }

        let mut chain = vec![];
        for c in arr(&v["ResonantChain"]) {
            if let Some(name) = s(&c["NodeName"]) {
                chain.push(ChainNode {
                    index: c["GroupIndex"].as_u64().unwrap_or(0) as u32,
                    name,
                    description: rich(&s(&c["AttributesDescription"]).unwrap_or_default()),
                    icon: asset(&c["NodeIcon"]),
                });
            }
        }

        let mut cost_of = |items: &Value| -> Vec<ItemCost> {
            arr(items)
                .iter()
                .filter_map(|i| {
                    Some(ItemCost {
                        id: i["Key"].as_u64()? as u32,
                        count: i["Value"].as_u64().unwrap_or(0) as u32,
                        rarity: i["QualityId"].as_u64().unwrap_or(0) as u8,
                        icon: asset(&i["Icon"]),
                    })
                })
                .collect()
        };
        // Custo único de uma habilidade que não sobe de nível (as inerentes): a fonte manda uma
        // tabela de uma linha só. As ativas têm uma linha por nível e ficam em `skill_costs`.
        let all_skills = arr(&v["Skills"]);
        for (sk, k) in skills.iter_mut().zip(all_skills.iter().filter(|k| s(&k["SkillName"]).is_some())) {
            let consumes = arr(&k["Consumes"]);
            if let [one] = consumes.as_slice() {
                sk.cost = cost_of(&one["Consume"]);
            }
        }
        let mut stat_nodes = vec![];
        for n in arr(&v["SkillTree"]) {
            if let Some(title) = s(&n["PropertyNodeTitle"]) {
                let cost = cost_of(&n["Consume"]);
                stat_nodes.push(StatNode { title, description: plain(&s(&n["PropertyNodeDescribe"]).unwrap_or_default()), icon: None, cost });
            }
        }
        let mut ascension = vec![];
        for b in arr(&v["Breaches"]) {
            let items = cost_of(&b["Items"]);
            if !items.is_empty() {
                ascension.push(Ascension { level_limit: b["MaxLevel"].as_u64().unwrap_or(0) as u32, gold: 0, items });
            }
        }
        // Custos de habilidade: as ativas compartilham a mesma tabela; usa a primeira que tiver.
        let skill_costs: Vec<LevelCost> = arr(&v["Skills"])
            .iter()
            .map(|k| arr(&k["Consumes"]))
            .find(|c| c.iter().any(|x| !arr(&x["Consume"]).is_empty()))
            .unwrap_or_default()
            .iter()
            .filter_map(|c| {
                let items = cost_of(&c["Consume"]);
                (!items.is_empty()).then(|| LevelCost { level: c["SkillId"].as_u64().unwrap_or(0) as u32, items })
            })
            .collect();
        // Ícones dos nós (o closure de custo já terminou de usar `asset`).
        let node_icons: Vec<Option<AssetPath>> = arr(&v["SkillTree"]).iter().filter(|n| s(&n["PropertyNodeTitle"]).is_some()).map(|n| asset(&n["PropertyNodeIcon"])).collect();
        for (n, i) in stat_nodes.iter_mut().zip(node_icons) {
            n.icon = i;
        }

        let entries = |key: &str| -> Vec<TextEntry> {
            arr(&v[key])
                .iter()
                .filter_map(|e| {
                    Some(TextEntry {
                        title: plain(&s(&e["Title"])?),
                        content: rich(&s(&e["Content"])?),
                        kind: e["Type"].as_u64().filter(|&t| t > 0).map(|t| t as u8),
                        hint: s(&e["HintText"]).map(|h| plain(&h)).filter(|h| !h.is_empty()),
                    })
                })
                .collect()
        };
        let dish = &v["SpecialCook"];
        let special_dish = s(&dish["Name"]).map(|name| Dish { name, description: rich(&s(&dish["Desc"]).unwrap_or_default()), icon: asset(&dish["Icon"]) });

        ResonatorDetail {
            id,
            lang: lang.into(),
            intro: content(&v["Introduction"]).map(|t| rich(&t)),
            art,
            tags,
            profile,
            stats,
            skills,
            chain,
            stat_nodes,
            stories: entries("Stories"),
            voice_lines: entries("Words"),
            keepsakes: entries("Goods"),
            special_dish,
            ascension,
            skill_costs,
            init_weapon: v["InitWeaponItemId"].as_u64().map(|x| x as u32),
            recommended_weapons: vec![],
            level_exp: vec![],
            team: None,
            build: None,
            guides: vec![],
            damage: vec![],
            tune_boost: 0,
        }
    }
}

/// Preenche `kind`/`hint` das falas e limpa `{PlayerName}` em fichas gravadas antes desses campos,
/// lendo o cache bruto local (`raw/encore/character/{id}.{lang}.json`) sem acesso à rede.
/// Ficha sincronizada antes do custo das habilidades inerentes (`Skill::cost`): lê o custo do
/// JSON bruto guardado na pasta do app, sem esperar o próximo sync. O ícone fica vazio (a tela
/// usa o do item no catálogo).
fn enrich_skill_costs(detail: &mut ResonatorDetail, data_dir: &std::path::Path) {
    if detail.skills.is_empty() || detail.skills.iter().any(|s| !s.cost.is_empty()) {
        return;
    }
    let lang = if detail.lang.is_empty() { "pt" } else { &detail.lang };
    let Some(bytes) = crate::raw::read(data_dir, &format!("raw/encore/character/{}.{lang}.json", detail.id)) else { return };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return };
    for (sk, (_, k)) in detail.skills.iter_mut().zip(shown_skills(&v)) {
        let Some([one]) = k["Consumes"].as_array().map(Vec::as_slice) else { continue };
        sk.cost = one["Consume"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| Some(ItemCost { id: i["Key"].as_u64()? as u32, count: i["Value"].as_u64().unwrap_or(0) as u32, rarity: i["QualityId"].as_u64().unwrap_or(0) as u8, icon: None }))
            .collect();
    }
}

/// As habilidades da ficha e o nome de cada uma. A fonte às vezes manda uma sem nome (a de culinária, a
/// Ruptura comum, a cópia da missão do Rover), e essas ficam de fora. Só quando **nenhuma** tem nome é que
/// falta a tradução da pessoa inteira: aí ficam todas, com o tipo no lugar do nome, porque os
/// multiplicadores vêm certos.
fn shown_skills(v: &serde_json::Value) -> Vec<(String, &serde_json::Value)> {
    let list = v["Skills"].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = |x: &serde_json::Value| x.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let named: Vec<_> = list.iter().filter_map(|k| Some((text(&k["SkillName"])?, k))).collect();
    if named.is_empty() { list.iter().filter_map(|k| Some((text(&k["SkillType"])?, k))).collect() } else { named }
}

/// O aviso que abre um texto que só existe em inglês.
pub const IN_ENGLISH: &str = "A fonte ainda não traz este texto em português. Em inglês:";

/// Dá nome e texto às habilidades que a fonte mandou sem tradução, com o inglês de `texts`, na ordem de cada
/// tipo. Sem texto nem multiplicador em lugar nenhum, a habilidade sai: não há o que mostrar.
pub fn fill_texts(d: &mut ResonatorDetail, texts: &[SkillText]) {
    let blank = |s: &Skill| s.description.is_empty() && s.name == s.kind;
    if !d.skills.iter().any(blank) {
        return;
    }
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    for s in &mut d.skills {
        let nth = seen.entry(s.kind.clone()).or_default();
        let found = texts.iter().filter(|t| pt_kind(&t.kind) == s.kind).nth(*nth);
        *nth += 1;
        if let Some(t) = found.filter(|_| blank(s)) {
            s.name = t.name.clone();
            s.description = format!("{IN_ENGLISH}\n\n{}", t.description);
        }
    }
    d.skills.retain(|s| !(s.description.is_empty() && s.attributes.is_empty()));
}

fn pt_kind(en: &str) -> &str {
    match en {
        "Normal Attack" => "ATQ Normal",
        "Resonance Skill" => "Habilidade de Ressonância",
        "Resonance Liberation" => "Liberação de Ressonância",
        "Inherent Skill" => "Habilidade Inerente",
        "Intro Skill" => "Habilidade Intro",
        "Forte Circuit" => "Circuito Ressonante",
        "Outro Skill" => "Habilidade Outro",
        "Tune Break" => "Ruptura de Sintonia",
        x => x,
    }
}

/// Ficha gravada sem habilidade nenhuma, por falta de tradução: refaz do que já está na pasta do app.
fn recover_skills(d: &mut ResonatorDetail, data_dir: &std::path::Path) {
    if !d.skills.is_empty() {
        return;
    }
    let lang = if d.lang.is_empty() { "pt" } else { &d.lang };
    let open = |p: String| serde_json::from_slice::<serde_json::Value>(&crate::raw::read(data_dir, &p)?).ok();
    let Some(v) = open(format!("raw/encore/character/{}.{lang}.json", d.id)) else { return };
    let new = Encore::default().normalize_detail(d.id, lang, &v, &mut vec![]);
    d.skills = new.skills;
    if d.skill_costs.is_empty() {
        d.skill_costs = new.skill_costs;
    }
    let texts = open(format!("raw/nanoka/character/{}.json", d.id)).map(|v| crate::nanoka::skill_texts(&v)).unwrap_or_default();
    fill_texts(d, &texts);
}

pub fn enrich_detail_from_raw(detail: &mut ResonatorDetail, data_dir: &std::path::Path) {
    use crate::text::plain;
    let fix = |s: &mut String| {
        if s.contains("{PlayerName}") {
            *s = s.replace("{PlayerName}", "Rover");
        }
    };
    if let Some(intro) = &mut detail.intro {
        fix(intro);
    }
    for list in [&mut detail.stories, &mut detail.keepsakes, &mut detail.voice_lines] {
        for e in list {
            fix(&mut e.title);
            fix(&mut e.content);
        }
    }
    recover_skills(detail, data_dir);
    // Ficha gravada antes de o app ler o Bônus de Ruptura de partida: ele já está na pasta.
    if detail.tune_boost == 0 && detail.skills.iter().any(|s| s.kind == "Ruptura de Sintonia" && s.description.contains("Interferência")) {
        if let Some(v) = crate::raw::read(data_dir, &format!("raw/nanoka/character/{}.json", detail.id)).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
            detail.tune_boost = crate::nanoka::tune_boost(&v);
        }
    }
    enrich_skill_costs(detail, data_dir);
    if detail.voice_lines.is_empty() || detail.voice_lines.iter().any(|v| v.kind.is_some()) {
        return;
    }
    let lang = if detail.lang.is_empty() { "pt" } else { &detail.lang };
    let Some(bytes) = crate::raw::read(data_dir, &format!("raw/encore/character/{}.{lang}.json", detail.id)) else { return };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return };
    let Some(words) = v["Words"].as_array() else { return };
    fn str_opt(x: &serde_json::Value) -> Option<&str> {
        x.as_str().map(str::trim).filter(|s| !s.is_empty())
    }
    let metas: Vec<(String, Option<u8>, Option<String>)> = words
        .iter()
        .filter_map(|e| {
            let title = plain(str_opt(&e["Title"])?);
            let _content = str_opt(&e["Content"])?;
            let kind = e["Type"].as_u64().filter(|&t| t > 0).map(|t| t as u8);
            let hint = str_opt(&e["HintText"]).map(plain).filter(|h| !h.is_empty());
            Some((title, kind, hint))
        })
        .collect();
    if metas.len() == detail.voice_lines.len() {
        for (entry, (_, kind, hint)) in detail.voice_lines.iter_mut().zip(metas) {
            entry.kind = kind;
            entry.hint = hint;
        }
    } else {
        for entry in &mut detail.voice_lines {
            if let Some((_, kind, hint)) = metas.iter().find(|(t, _, _)| *t == entry.title) {
                entry.kind = *kind;
                entry.hint = hint.clone();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Armas
// ---------------------------------------------------------------------------

impl Encore {
    /// Busca a lista de armas em cada idioma e o detalhe de cada uma (idioma principal).
    fn fetch_weapons(&self, http: &dyn Http, langs: &[String], raw_sink: RawSink, batch: &mut Batch) -> Result<()> {
        use serde_json::Value;
        let mut by_lang: Vec<(String, Vec<Value>)> = vec![];
        for lang in langs {
            let url = format!("{}/api/{lang}/weapon", self.base_url);
            let body = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
            raw_sink(&format!("raw/encore/weapon.{lang}.json"), &body)?;
            let v: Value = serde_json::from_slice(&body).with_context(|| format!("formato inesperado em {url}"))?;
            // PT vem como lista; EN vem como {"weapons": [...]}.
            let list = v.as_array().cloned().or_else(|| v["weapons"].as_array().cloned()).unwrap_or_default();
            by_lang.push((lang.clone(), list));
        }
        let Some((_, primary)) = by_lang.first() else { return Ok(()) };
        for (order, w) in primary.iter().enumerate() {
            let Some(id) = w["Id"].as_u64().map(|i| i as u32) else { continue };
            let name: Localized = by_lang
                .iter()
                .filter_map(|(l, list)| {
                    list.iter().find(|x| x["Id"].as_u64() == Some(id as u64)).and_then(|x| x["Name"].as_str()).map(|n| (l.clone(), n.to_string()))
                })
                .collect();
            let icon = w["Icon"].as_str().and_then(|p| self.asset(p));
            if let Some(a) = &icon {
                batch.assets.push(a.clone());
            }
            batch.weapons.push(Weapon {
                id,
                name,
                rarity: w["QualityId"].as_u64().unwrap_or(0) as u8,
                weapon_type_id: w["Type"].as_u64().unwrap_or(0) as u32,
                icon: icon.map(|a| a.path),
                source_order: order as u32,
                has_detail: false,
            });
        }
        let lang = langs.first().cloned().unwrap_or_else(|| "en".into());
        let ids: Vec<u32> = batch.weapons.iter().map(|w| w.id).collect();
        let endpoint = |id: u32| format!("/api/{lang}/weapon/{id}");
        let raw_path = |id: u32| format!("raw/encore/weapon/{id}.{lang}.json");
        let (got, failed) = self.fetch_many(http, &ids, &endpoint, &raw_path, raw_sink);
        for (id, v) in got {
            let mut assets = vec![];
            let d = self.normalize_weapon(id, &lang, &v, &mut assets);
            if let Some(w) = batch.weapons.iter_mut().find(|w| w.id == id) {
                w.has_detail = true;
            }
            batch.assets.extend(assets);
            batch.weapon_details.push(d);
        }
        batch.details_failed.extend(failed);
        Ok(())
    }

    /// GET paralelo (8 de cada vez) de um endpoint por id; guarda o bruto. Falha de um não derruba os outros.
    pub(crate) fn fetch_many(
        &self,
        http: &dyn Http,
        ids: &[u32],
        endpoint: &(dyn Fn(u32) -> String + Sync),
        raw_path: &(dyn Fn(u32) -> String + Sync),
        raw_sink: RawSink,
    ) -> (Vec<(u32, serde_json::Value)>, Vec<String>) {
        use std::sync::Mutex;
        let results = Mutex::new(vec![]);
        let failed = Mutex::new(vec![]);
        crate::http::par_for_each(ids.to_vec(), 8, |id| {
                    let url = format!("{}{}", self.base_url, endpoint(id));
                    let got = http.get(&url, &[]).and_then(|body| {
                        raw_sink(&raw_path(id), &body)?;
                        Ok(serde_json::from_slice::<serde_json::Value>(&body)?)
                    });
                    match got {
                        Ok(v) => results.lock().unwrap().push((id, v)),
                        Err(e) => failed.lock().unwrap().push(format!("{url}: {e:#}")),
                    }
        });
        let mut r = results.into_inner().unwrap();
        r.sort_by_key(|(id, _)| *id);
        (r, failed.into_inner().unwrap())
    }

    pub fn normalize_weapon(&self, id: u32, lang: &str, v: &serde_json::Value, assets: &mut Vec<AssetRequest>) -> WeaponDetail {
        use crate::text::{plain, rich};
        use serde_json::Value;
        let s = |v: &Value| v.as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
        let mut asset = |v: &Value| -> Option<AssetPath> {
            let a = self.asset(v.as_str()?)?;
            let p = a.path.clone();
            assets.push(a);
            Some(p)
        };
        let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let mut stats = vec![];
        for p in arr(&v["Properties"]) {
            let mut levels: Vec<StatPoint> = vec![];
            for g in arr(&p["GrowthValues"]) {
                let Some(level) = g["Level"].as_u64().map(|l| l as u32) else { continue };
                let (value, display) = match &g["Value"] {
                    Value::Number(n) => (n.as_f64().unwrap_or(0.0), String::new()),
                    Value::String(t) => (t.trim_end_matches('%').parse::<f64>().unwrap_or(0.0), if t.ends_with('%') { t.clone() } else { String::new() }),
                    _ => continue,
                };
                match levels.last_mut() {
                    Some(last) if last.level == level => *last = StatPoint { level, value, display },
                    _ => levels.push(StatPoint { level, value, display }),
                }
            }
            if let Some(name) = s(&p["Name"]).filter(|_| levels.iter().any(|p| p.value != 0.0)) {
                stats.push(Stat { name, icon: asset(&p["Icon"]), levels });
            }
        }
        let mut ascension = vec![];
        for b in arr(&v["Breaches"]) {
            let items = arr(&b["Items"])
                .iter()
                .filter_map(|i| {
                    Some(ItemCost {
                        id: i["Key"].as_u64()? as u32,
                        count: i["Value"].as_u64().unwrap_or(0) as u32,
                        rarity: i["QualityId"].as_u64().unwrap_or(0) as u8,
                        icon: asset(&i["Icon"]),
                    })
                })
                .collect::<Vec<_>>();
            let gold = b["GoldConsume"].as_u64().unwrap_or(0);
            if items.is_empty() && gold == 0 {
                continue;
            }
            ascension.push(Ascension { level_limit: b["LevelLimit"].as_u64().unwrap_or(0) as u32, gold, items });
        }
        WeaponDetail {
            id,
            lang: lang.into(),
            art: asset(&v["IconBig"]).or_else(|| asset(&v["IconMiddle"])),
            passive_name: s(&v["ResonName"]).map(|n| plain(&n)),
            passive: s(&v["Desc"]).map(|d| rich(&d)),
            story: s(&v["BgDescription"]).or_else(|| s(&v["AttributesDescription"])).map(|d| rich(&d)),
            stats,
            ascension,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(lang: &str) -> Vec<RawRole> {
        let p = format!("{}/../../data/samples/encore/character.{lang}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_slice::<RawRoleList>(&std::fs::read(p).unwrap()).unwrap().role_list
    }

    #[test]
    fn asset_paths_são_seguros_e_estáveis() {
        let e = Encore::default();
        let a = e.asset("/Game/Aki/UI/IconElement/T_IconElementWind2").unwrap();
        assert_eq!(a.path, "assets/encore/Game/Aki/UI/IconElement/T_IconElementWind2.webp");
        assert_eq!(a.url, "https://api-v2.encore.moe/resource/Data/Game/Aki/UI/IconElement/T_IconElementWind2.webp");
        let b = e.asset("https://api-v2.encore.moe/resource/Data/Game/Aki/UI/IconElement/T_IconElementWind2.webp").unwrap();
        assert_eq!(a, b, "URL e caminho de jogo do mesmo arquivo viram o mesmo asset");
        assert!(e.asset("/Game/../../etc/passwd").is_none());
    }

    #[test]
    fn normaliza_amostra_real() {
        let batch = Encore::default().normalize(&[("pt".into(), sample("pt")), ("en".into(), sample("en"))]);
        assert_eq!(batch.elements.len(), 6);
        assert_eq!(batch.weapon_types.len(), 5);
        // Rover masc./fem. viram uma entrada só, com duas variantes.
        let rovers: Vec<_> = batch.resonators.iter().filter(|r| r.name["en"].starts_with("Rover")).collect();
        assert!(!rovers.is_empty() && rovers.iter().all(|r| r.variants.len() == 2));
        // Nomes localizados vêm da fonte.
        let sk = batch.resonators.iter().find(|r| r.id == 1505).unwrap();
        assert_eq!(sk.name["en"], "Shorekeeper");
        assert_eq!(sk.name["pt"], "Guardiã da Costa");
        // Assets compartilhados aparecem uma vez por caminho depois da deduplicação.
        let mut paths: Vec<_> = batch.assets.iter().map(|a| &a.path).collect();
        let n = paths.len();
        paths.sort();
        paths.dedup();
        assert_eq!(n, paths.len());
    }

    #[test]
    fn normaliza_falas_com_tipo_e_condicao_e_hidrata_legado() {
        let raw = serde_json::json!({
            "Words": [
                {
                    "Type": 1,
                    "Title": "Pensamentos: II",
                    "Content": "Olá, {PlayerName}.",
                    "HintText": "Desbloqueado em Intimidade Nv. 1"
                },
                {
                    "Type": 2,
                    "Title": "ATQ Pesado: I",
                    "Content": "Pereça.",
                    "HintText": ""
                }
            ]
        });
        let mut assets = vec![];
        let d = Encore::default().normalize_detail(1505, "pt", &raw, &mut assets);
        assert_eq!(d.voice_lines.len(), 2);
        assert_eq!(d.voice_lines[0].kind, Some(1));
        assert_eq!(d.voice_lines[0].hint.as_deref(), Some("Desbloqueado em Intimidade Nv. 1"));
        assert_eq!(d.voice_lines[0].content, "Olá, Rover.");
        assert_eq!(d.voice_lines[1].kind, Some(2));
        assert_eq!(d.voice_lines[1].hint, None);

        // Ficha antiga no banco (sem kind/hint e ainda com {PlayerName}) é hidratada pelo raw local.
        let dir = std::env::temp_dir().join(format!("tethys_raw_test_{}", std::process::id()));
        let raw_dir = dir.join("raw/encore/character");
        std::fs::create_dir_all(&raw_dir).unwrap();
        std::fs::write(raw_dir.join("1505.pt.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut legacy = ResonatorDetail {
            id: 1505,
            lang: "pt".into(),
            voice_lines: vec![
                TextEntry { title: "Pensamentos: II".into(), content: "Olá, {PlayerName}.".into(), kind: None, hint: None },
                TextEntry { title: "ATQ Pesado: I".into(), content: "Pereça.".into(), kind: None, hint: None },
            ],
            ..Default::default()
        };
        enrich_detail_from_raw(&mut legacy, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(legacy.voice_lines[0].kind, Some(1));
        assert_eq!(legacy.voice_lines[0].hint.as_deref(), Some("Desbloqueado em Intimidade Nv. 1"));
        assert_eq!(legacy.voice_lines[0].content, "Olá, Rover.");
        assert_eq!(legacy.voice_lines[1].kind, Some(2));
    }

    /// A Yangyang: Xuanling chegou assim: multiplicadores certos e nenhum nome.
    #[test]
    fn ficha_sem_traducao_guarda_as_habilidades() {
        let line = serde_json::json!([{ "attributeName": "Dano de Pluma", "values": ["10%", "20%"] }]);
        let raw = serde_json::json!({ "Skills": [
            { "SkillName": "", "SkillType": "ATQ Normal", "SkillAttributes": line },
            { "SkillName": "", "SkillType": "Habilidade Inerente" },
            { "SkillName": "", "SkillType": "Habilidade Inerente" },
        ] });
        let mut d = Encore::default().normalize_detail(1610, "pt", &raw, &mut vec![]);
        assert_eq!(d.skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["ATQ Normal", "Habilidade Inerente", "Habilidade Inerente"]);
        let t = |kind: &str, name: &str, text: &str| SkillText { kind: kind.into(), name: name.into(), description: text.into() };
        fill_texts(&mut d, &[t("Inherent Skill", "Unbroken Vow", "Amplifies by 10%."), t("Normal Attack", "Succor", "Attacks.")]);
        // A segunda inerente não tem texto nem número em fonte nenhuma: não aparece vazia.
        assert_eq!(d.skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Succor", "Unbroken Vow"]);
        assert!(d.skills[1].description.starts_with(IN_ENGLISH) && d.skills[1].description.ends_with("by 10%."));
        assert_eq!(d.skills[0].attributes[0].values, ["10%", "20%"]);

        // Com as outras traduzidas, a sem nome é cópia de missão: continua de fora.
        let rover = serde_json::json!({ "Skills": [
            { "SkillName": "Orquestra", "SkillType": "Liberação de Ressonância" },
            { "SkillName": " ", "SkillType": "Liberação de Ressonância", "SkillAttributes": line },
        ] });
        assert_eq!(Encore::default().normalize_detail(1501, "pt", &rover, &mut vec![]).skills.len(), 1);

        // Ficha gravada vazia por uma versão antiga: volta do JSON que já está na pasta.
        let dir = std::env::temp_dir().join(format!("tethys_raw_blank_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("raw/encore/character")).unwrap();
        std::fs::write(dir.join("raw/encore/character/1610.pt.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut old = ResonatorDetail { id: 1610, lang: "pt".into(), ..Default::default() };
        enrich_detail_from_raw(&mut old, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(old.skills.len(), 1);
        assert_eq!(old.skills[0].attributes.len(), 1);
    }

    #[test]
    fn habilidade_inerente_traz_o_custo_unico() {
        let item = |k: u64, n: u64| serde_json::json!({ "Key": k, "Value": n, "QualityId": 3 });
        let raw = serde_json::json!({
            "Skills": [
                // Ativa: uma linha por nível (vai para `skill_costs`, não para `cost`).
                { "SkillName": "Golpe", "SkillType": "ATQ Normal", "Consumes": [
                    { "SkillId": 1, "Consume": [] },
                    { "SkillId": 2, "Consume": [item(43020011, 2), item(2, 1500)] }
                ]},
                // Inerente de combate: uma linha só.
                { "SkillName": "Estratégia", "SkillType": "Habilidade Inerente", "Consumes": [
                    { "SkillId": 1, "Consume": [item(43020012, 3), item(41400144, 1), item(2, 10000)] }
                ]},
                // Inerente de exploração: sem custo.
                { "SkillName": "Culinária", "SkillType": "Habilidade Inerente", "Consumes": [{ "SkillId": 1, "Consume": [] }] }
            ]
        });
        let mut assets = vec![];
        let d = Encore::default().normalize_detail(1205, "pt", &raw, &mut assets);
        assert_eq!(d.skills.len(), 3);
        assert!(d.skills[0].cost.is_empty(), "ativa não tem custo único");
        let ids: Vec<(u32, u32)> = d.skills[1].cost.iter().map(|c| (c.id, c.count)).collect();
        assert_eq!(ids, vec![(43020012, 3), (41400144, 1), (2, 10000)]);
        assert!(d.skills[2].cost.is_empty());
        assert_eq!(d.skill_costs.len(), 1);

        // Ficha antiga (sem `cost`): o custo vem do JSON bruto da pasta do app.
        let dir = std::env::temp_dir().join(format!("tethys_raw_inh_{}", std::process::id()));
        let raw_dir = dir.join("raw/encore/character");
        std::fs::create_dir_all(&raw_dir).unwrap();
        std::fs::write(raw_dir.join("1205.pt.json"), serde_json::to_vec(&raw).unwrap()).unwrap();
        let mut legacy = d.clone();
        legacy.skills.iter_mut().for_each(|s| s.cost.clear());
        enrich_detail_from_raw(&mut legacy, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(legacy.skills[1].cost.len(), 3);
        assert!(legacy.skills[0].cost.is_empty() && legacy.skills[2].cost.is_empty());
    }
}
