//! A build editável e as contas dela, sem interface.
//!
//! - **Ponto de partida:** a build do guia escolhido, ou do mais curtido (`GuideBuild`, guias da
//!   Kuro; ver `views::guides`). A sua lembra de qual guia saiu ([`Draft::guide`]). O guia diz
//!   as sonatas e quantas peças, o eco principal, o custo e os atributos de cada encaixe, mas não
//!   qual eco vai em cada encaixe: [`guide_draft`] põe o principal no encaixe do custo dele e
//!   distribui as sonatas que faltam pelos outros. É um arranjo válido, não o do autor.
//! - **Sistema do jogo:** `EchoSystem` (tabelas do cliente): atributo principal possível em cada
//!   custo, o fixo, crescimento por nível, níveis que liberam sub-atributo e o custo máximo.
//! - **O que é seu:** nível e sub-atributos de cada eco (o guia não traz) e tudo o que você
//!   trocar. Fica no `conta.db` (`user_kv`, chave [`KEY_BUILDS`]).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tethys_sync::model::{Echo, EchoStat, EchoSystem, GuideBuild, Library};

pub const KEY_BUILDS: &str = "builds";
/// Forma de uma build do zero: a mesma das builds dos guias (4-3-3-1-1).
pub const SHAPE: [u8; 5] = [4, 3, 3, 1, 1];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Draft {
    /// Guia de onde a build saiu. `None` = do zero.
    pub guide: Option<u32>,
    /// Formação do guia usada de base (0 = principal, 1 = alternativa). `None` = do zero.
    pub base: Option<usize>,
    pub weapon: Option<u32>,
    pub slots: Vec<Slot>,
    /// Nível de cada habilidade, na ordem do guia (`GuideBuild::skills`). Builds de antes da
    /// calculadora guardavam aqui o que a pessoa mudou; hoje isso vai para [`Draft::talents`].
    pub skills: Vec<u32>,
    /// O que a pessoa mudou, no lugar do padrão: nível 90, a cadeia e o refinamento que o histórico
    /// de convocações mostra (ou 0 e 1), arma no 90.
    pub level: Option<u32>,
    pub chain: Option<u8>,
    pub weapon_level: Option<u32>,
    pub rank: Option<u8>,
    /// Nível das cinco habilidades, na ordem de `tethys_calc::kit::Group::LEVELED`.
    pub talents: Option<[u8; 5]>,
    /// Qual rotação ela joga (`None` = a que combina com o time), e a própria, quando a pessoa montou
    /// uma.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<usize>,
    pub route: Option<Vec<(String, u32)>>,
    /// Ajustes da conta, por peça ("arma.1"), e os bônus postos à mão.
    pub tweaks: tethys_calc::run::Tweaks,
    pub extras: Vec<tethys_calc::run::Extra>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Slot {
    /// Custo planejado (o do guia). Com eco escolhido, vale o custo do eco.
    pub cost: u8,
    pub echo: Option<u32>,
    pub sonata: Option<u32>,
    /// Atributo principal (chave do jogo, `EchoStat::key`).
    pub main: Option<String>,
    pub level: u32,
    pub subs: Vec<Sub>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Sub {
    pub key: String,
    /// Um dos valores do sorteio (`EchoStat::rolls`).
    pub value: Option<f64>,
}

pub type Saved = BTreeMap<u32, Draft>;

// ---------------------------------------------------------------------------
// Ecos
// ---------------------------------------------------------------------------

/// Ecos que dá para equipar (normais, que saem dourados). Biblioteca de antes desse campo: todos,
/// um por nome.
pub fn pool(lib: &Library) -> Vec<&Echo> {
    let flagged: Vec<&Echo> = lib.echoes.iter().filter(|e| e.equippable).collect();
    if !flagged.is_empty() {
        return flagged;
    }
    let mut seen = std::collections::HashSet::new();
    lib.echoes.iter().filter(|e| seen.insert(super::super::loc(&e.name).to_string())).collect()
}

pub fn echo_cost(e: &Echo) -> u8 {
    e.cost.or_else(|| tethys_sync::model::cost_of_class(e.class)).unwrap_or(0)
}

/// Custo que o encaixe ocupa: o do eco escolhido, senão o planejado.
pub fn slot_cost(lib: &Library, s: &Slot) -> u8 {
    s.echo.and_then(|id| lib.echo(id)).map_or(s.cost, echo_cost)
}

pub fn total_cost(lib: &Library, d: &Draft) -> u32 {
    d.slots.iter().map(|s| slot_cost(lib, s) as u32).sum()
}

/// Custo que sobra para o encaixe `i` (o limite menos os outros encaixes).
pub fn cost_free(lib: &Library, es: &EchoSystem, d: &Draft, i: usize) -> i64 {
    es.total_cost as i64 - d.slots.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| slot_cost(lib, s) as i64).sum::<i64>()
}

/// Põe o eco `id` no encaixe `i`. A sonata fica se o eco também é dela; senão, a primeira dele.
/// O atributo principal fica se existe no custo do eco; senão, o do guia para o encaixe (se
/// existir nesse custo) ou nenhum.
pub fn assign_echo(lib: &Library, es: Option<&EchoSystem>, base: &Draft, d: &mut Draft, i: usize, id: u32) {
    let Some(e) = lib.echo(id) else { return };
    let Some(s) = d.slots.get_mut(i) else { return };
    s.echo = Some(id);
    if !s.sonata.is_some_and(|x| e.sonatas.contains(&x)) {
        s.sonata = e.sonatas.first().copied();
    }
    if let Some(es) = es {
        let cost = echo_cost(e);
        let valid = |k: Option<&str>| main_stat(es, cost, k).is_some();
        if !valid(s.main.as_deref()) {
            let g = base.slots.get(i).and_then(|b| b.main.clone());
            s.main = if valid(g.as_deref()) { g } else { None };
        }
    }
}

/// Põe a arma. O refinamento e os ajustes eram da outra.
pub fn equip(d: &mut Draft, id: Option<u32>) {
    if d.weapon != id {
        d.weapon = id;
        d.rank = None;
        d.tweaks.retain(|k, _| !k.starts_with("arma."));
    }
}

/// O valor que a pessoa digitou no encaixe `i` não vale para o eco que entra.
pub fn forget_echo(d: &mut Draft, i: usize) {
    let mine = format!("eco{i}.");
    d.tweaks.retain(|k, _| !k.starts_with(&mine) && (i != 0 || !k.starts_with("principal.")));
}

/// Leva o eco do encaixe `i` para o primeiro, onde o bônus dele vale.
pub fn lead(d: &mut Draft, i: usize) {
    if i < d.slots.len() {
        for j in 0..=i {
            forget_echo(d, j);
        }
        d.slots[..=i].rotate_right(1);
    }
}

/// Nome da classe do eco, como no Handbook em português.
pub fn class_name(class: u8) -> &'static str {
    match class {
        0 => "Comum",
        1 => "Elite",
        2 => "Soberano",
        3 => "Calamidade",
        _ => "Eco",
    }
}

// ---------------------------------------------------------------------------
// Ponto de partida
// ---------------------------------------------------------------------------

/// Custos dos encaixes do guia ajustados ao jogo. Um guia às vezes marca um custo que o jogo não
/// tem (Yangyang: um encaixe de custo 2): esse encaixe fica com o custo válido mais perto do dado
/// que cabe no limite junto com os outros (empate: o maior), ou o menor válido se nenhum couber.
/// Os custos válidos seguem como o guia deu.
pub fn fit_costs(es: Option<&EchoSystem>, costs: &[u8]) -> Vec<u8> {
    let Some(es) = es else { return costs.to_vec() };
    let mut valid: Vec<u8> = es.costs.iter().map(|c| c.cost).collect();
    valid.sort_unstable();
    let Some(&low) = valid.first() else { return costs.to_vec() };
    let ok = |c: u8| valid.contains(&c);
    let mut out = costs.to_vec();
    for i in 0..out.len() {
        if ok(out[i]) {
            continue;
        }
        let others: u32 = out.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c as u32).sum();
        let room = es.total_cost.saturating_sub(others);
        let want = out[i] as i32;
        out[i] = valid.iter().copied().filter(|c| (*c as u32) <= room).min_by_key(|c| ((*c as i32 - want).abs(), std::cmp::Reverse(*c))).unwrap_or(low);
    }
    out
}

/// A build do guia (formação `base`) como rascunho: nível máximo e sem sub-atributos.
pub fn guide_draft(lib: &Library, es: Option<&EchoSystem>, g: &GuideBuild, base: usize) -> Draft {
    let max = es.map_or(25, |e| e.max_level);
    let Some(b) = g.echoes.get(base).or(g.echoes.first()) else { return blank(es) };
    let pool = pool(lib);
    let costs = fit_costs(es, &b.slots.iter().map(|s| s.cost).collect::<Vec<_>>());
    let mut slots: Vec<Slot> = b
        .slots
        .iter()
        .zip(costs)
        .map(|(s, cost)| Slot { cost, main: s.main.as_ref().and_then(|m| m.key.clone()), level: max, ..Default::default() })
        .collect();
    let mut need: Vec<(u32, u32)> = b.sets.iter().filter(|(sid, _)| lib.sonata(*sid).is_some()).copied().collect();
    let order: Vec<u32> = need.iter().map(|x| x.0).collect();
    // Eco principal: no primeiro encaixe do custo dele; conta para a sonata dele que o guia pede.
    let main = b.main_echo.and_then(|id| lib.echo(id));
    let main_cost = b.main_cost.or(main.map(echo_cost));
    let mi = main.and(main_cost).and_then(|c| slots.iter().position(|s| s.cost == c));
    if let (Some(e), Some(mi)) = (main, mi) {
        let own = e.sonatas.iter().copied().find(|s| need.iter().any(|(n, k)| n == s && *k > 0));
        if let Some(sid) = own {
            if let Some(n) = need.iter_mut().find(|(n, _)| *n == sid) {
                n.1 -= 1;
            }
        }
        slots[mi].echo = Some(e.id);
        slots[mi].sonata = own.or(e.sonatas.first().copied());
    }
    for (i, slot) in slots.iter_mut().enumerate() {
        if Some(i) == mi {
            continue;
        }
        let cost = slot.cost;
        let pick = need
            .iter()
            .filter(|(sid, k)| *k > 0 && pool.iter().any(|e| e.sonatas.contains(sid) && echo_cost(e) == cost))
            .max_by_key(|(sid, k)| (*k, std::cmp::Reverse(order.iter().position(|o| o == sid))))
            .map(|x| x.0);
        if let Some(sid) = pick {
            if let Some(n) = need.iter_mut().find(|(n, _)| *n == sid) {
                n.1 -= 1;
            }
            slot.sonata = Some(sid);
        }
    }
    // O bônus do eco só vale no primeiro encaixe, como no jogo.
    if let Some(mi) = mi {
        slots[..=mi].rotate_right(1);
    }
    let weapon = g.weapons.iter().copied().find(|w| lib.weapon(*w).is_some());
    Draft { guide: Some(g.guide_id), base: Some(base.min(g.echoes.len().saturating_sub(1))), weapon, slots, skills: g.skills.iter().map(|s| s.level.unwrap_or(0)).collect(), ..Default::default() }
}

/// Build do zero: 4-3-3-1-1, nível máximo, nada escolhido.
pub fn blank(es: Option<&EchoSystem>) -> Draft {
    let max = es.map_or(25, |e| e.max_level);
    Draft { slots: SHAPE.iter().map(|c| Slot { cost: *c, level: max, ..Default::default() }).collect(), ..Default::default() }
}

/// Tira os cinco ecos: fica só o custo de cada encaixe. Arma, níveis e o resto não mudam.
pub fn clear(lib: &Library, es: Option<&EchoSystem>, d: &mut Draft) {
    let level = es.map_or(25, |e| e.max_level);
    for i in 0..d.slots.len() {
        forget_echo(d, i);
        d.slots[i] = Slot { cost: slot_cost(lib, &d.slots[i]), level, ..Default::default() };
    }
}

/// Há algum eco, sonata ou atributo escolhido?
pub fn has_echoes(d: &Draft) -> bool {
    d.slots.iter().any(|s| s.echo.is_some() || s.sonata.is_some() || s.main.is_some() || !s.subs.is_empty())
}

/// A base (guia ou zero) de um rascunho, para comparar.
pub fn base_of(lib: &Library, es: Option<&EchoSystem>, g: Option<&GuideBuild>, d: &Draft) -> Draft {
    match (d.base, g) {
        (Some(b), Some(g)) if !g.echoes.is_empty() => guide_draft(lib, es, g, b),
        _ => blank(es),
    }
}

/// O guia não diz o nível da pessoa, a cadeia, os sorteios nem os ajustes dela: ao trocar de guia ou
/// de formação, tudo isso fica como estava.
pub fn carry(from: &Draft, mut to: Draft) -> Draft {
    for (s, o) in to.slots.iter_mut().zip(&from.slots) {
        s.level = o.level;
        s.subs = o.subs.clone();
    }
    to.level = from.level;
    to.chain = from.chain;
    to.weapon_level = from.weapon_level;
    // O refinamento é da arma que ela tem: outra arma volta ao padrão.
    to.rank = from.rank.filter(|_| to.weapon == from.weapon);
    to.talents = from.talents;
    to.tweaks = from.tweaks.clone();
    to.extras = from.extras.clone();
    to
}

// ---------------------------------------------------------------------------
// Atributos
// ---------------------------------------------------------------------------

/// Atributo principal pela chave, no custo do encaixe.
pub fn main_stat<'a>(es: &'a EchoSystem, cost: u8, key: Option<&str>) -> Option<&'a EchoStat> {
    let key = key?;
    es.cost(cost)?.stats.iter().find(|s| s.key == key)
}

/// Sub-atributos já liberados no nível do eco (os de cima ficam guardados).
pub fn open_subs<'a>(es: &EchoSystem, s: &'a Slot) -> &'a [Sub] {
    let n = es.open_subs(s.level).min(s.subs.len());
    &s.subs[..n]
}

/// Faixa do valor de um sub-atributo: (degrau 1..=n, n). `None` sem valor ou fora da lista.
pub fn tier(es: &EchoSystem, x: &Sub) -> Option<(usize, usize)> {
    let st = es.sub(&x.key)?;
    let v = x.value?;
    let i = st.rolls.iter().position(|r| (r - v).abs() < 1e-6)?;
    Some((i + 1, st.rolls.len()))
}

/// Qualidade média dos sub-atributos liberados com valor: 0% = todos no menor degrau.
pub fn quality(es: &EchoSystem, s: &Slot) -> Option<u32> {
    let t: Vec<f64> = open_subs(es, s).iter().filter_map(|x| tier(es, x)).filter(|(_, n)| *n > 1).map(|(t, n)| (t - 1) as f64 / (n - 1) as f64).collect();
    (!t.is_empty()).then(|| (t.iter().sum::<f64>() / t.len() as f64 * 100.0).round() as u32)
}

/// Primeiro número de um texto ("ATQ aumentado em 4.20%." → 4,2).
fn first_number(s: &str) -> Option<f64> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let tail = &s[start..];
    let end = tail.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(tail.len());
    tail[..end].replace(',', ".").trim_end_matches('.').parse().ok()
}

/// Valor da meta do guia ("1700", "67.0%").
pub fn target_value(amount: &str) -> Option<f64> {
    first_number(amount)
}

// ---------------------------------------------------------------------------
// Nomes
// ---------------------------------------------------------------------------

/// Nome do atributo em português, no vocabulário do jogo (os termos dos ecos na Encore).
pub fn stat_label(lib: &Library, key: &str) -> String {
    let s = match key {
        "8%" => "Taxa crít.",
        "9%" => "Dano crít.",
        "11%" => "Regen. de Energia",
        "35%" => "Bônus de cura",
        "14%" => "Bônus de Dano de Habilidade de Ressonância",
        "17%" => "Bônus de Dano de ATQ Básico",
        "18%" => "Bônus de Dano de ATQ Pesado",
        "19%" => "Bônus de Dano de Liberação de Ressonância",
        "10002" => "HP",
        "10002%" => "HP%",
        "10007" => "ATQ",
        "10007%" => "ATQ%",
        "10010" => "DEF",
        "10010%" => "DEF%",
        _ => {
            if let Some(el) = element_of_key(key).and_then(|id| lib.element(id)) {
                return format!("Bônus de Dano {}", super::super::loc(&el.name));
            }
            return key.to_string();
        }
    };
    s.to_string()
}

/// O mesmo nome para caixa estreita: "Dano Pneumático". Sem isso o corte levava o elemento, que é
/// o que diferencia.
pub fn stat_short(lib: &Library, key: &str) -> String {
    let s = stat_label(lib, key);
    s.strip_prefix("Bônus de Dano").map_or(s.clone(), |rest| format!("Dano{rest}"))
}

/// `"22%"` … `"27%"` → elemento 1 … 6 (`DamageChangeElementN`).
pub fn element_of_key(key: &str) -> Option<u32> {
    let p: u32 = key.strip_suffix('%')?.parse().ok()?;
    (22..=27).contains(&p).then(|| p - 21)
}

/// Tipo de habilidade dos guias (inglês) → o tipo das fichas em português (mesmo `SkillId` na
/// Encore nas duas línguas).
pub fn skill_kind_pt(en: &str) -> Option<&'static str> {
    Some(match en {
        "Normal Attack" => "ATQ Normal",
        "Resonance Skill" => "Habilidade de Ressonância",
        "Resonance Liberation" => "Liberação de Ressonância",
        "Forte Circuit" => "Circuito Ressonante",
        "Intro Skill" => "Habilidade Intro",
        "Outro Skill" => "Habilidade Outro",
        "Inherent Skill" => "Habilidade Inerente",
        _ => return None,
    })
}

/// `22` → `"22,0%"` / `2280` → `"2.280"`.
pub fn fmt(v: f64, pct: bool) -> String {
    if pct {
        format!("{:.1}%", (v * 10.0).round() / 10.0).replace('.', ",")
    } else {
        super::super::fmt_thousands(v.round().max(0.0) as u64)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tethys_sync::model::*;

    fn stat(key: &str, pct: bool, base: f64) -> EchoStat {
        EchoStat { key: key.into(), pct, element_id: None, base, rolls: vec![] }
    }

    fn es() -> EchoSystem {
        EchoSystem {
            total_cost: 12,
            max_level: 25,
            sub_unlock: vec![5, 10, 15, 20, 25],
            growth: (0..=25).map(|l| 1.0 + 0.16 * l as f64).collect(),
            costs: vec![
                CostStats { cost: 4, stats: vec![stat("8%", true, 4.4), stat("9%", true, 8.8)], fixed: stat("10007", false, 30.0) },
                CostStats { cost: 3, stats: vec![stat("10007%", true, 6.0)], fixed: stat("10007", false, 20.0) },
                CostStats { cost: 1, stats: vec![stat("10002%", true, 4.56)], fixed: stat("10002", false, 456.0) },
            ],
            subs: vec![EchoStat { rolls: vec![12.6, 13.8, 15.0, 16.2, 17.4, 18.6, 19.8, 21.0], ..stat("9%", true, 0.0) }],
            rolls_source: "teste".into(),
        }
    }

    #[test]
    fn limpar_tira_os_ecos_e_guarda_o_resto() {
        let full = Slot { cost: 3, echo: Some(999_999), sonata: Some(1), main: Some("10007%".into()), level: 10, subs: vec![Sub { key: "8%".into(), value: Some(6.3) }] };
        let mut d = Draft { slots: vec![full; 5], weapon: Some(4), rank: Some(5), chain: Some(2), ..Default::default() };
        d.tweaks.insert("eco2.1".into(), Default::default());
        d.tweaks.insert("arma.1".into(), Default::default());
        assert!(has_echoes(&d));
        clear(&lib(), None, &mut d);
        assert!(!has_echoes(&d));
        assert!(d.slots.iter().all(|s| (s.cost, s.level) == (3, 25)));
        assert_eq!((d.weapon, d.rank, d.chain), (Some(4), Some(5), Some(2)));
        assert_eq!(d.tweaks.keys().collect::<Vec<_>>(), ["arma.1"]);
    }

    #[test]
    fn custo_que_o_jogo_nao_tem_cabe_no_limite() {
        let es = es();
        // Um custo 2 (o jogo não tem) que deixaria 13 de 12: vira 1.
        assert_eq!(fit_costs(Some(&es), &[4, 3, 3, 2, 1]), vec![4, 3, 3, 1, 1]);
        // Com folga, o válido mais perto que cabe (empate entre 1 e 3: o maior).
        assert_eq!(fit_costs(Some(&es), &[4, 2, 1, 1, 1]), vec![4, 3, 1, 1, 1]);
        // Custos válidos não mudam, mesmo passando do limite.
        assert_eq!(fit_costs(Some(&es), &[4, 4, 4, 1]), vec![4, 4, 4, 1]);
        // Nada cabe: o menor válido.
        assert_eq!(fit_costs(Some(&es), &[4, 4, 4, 2]), vec![4, 4, 4, 1]);
        assert_eq!(fit_costs(None, &[2]), vec![2]);
    }

    fn echo(id: u32, class: u8, cost: u8, sonatas: &[u32]) -> Echo {
        Echo { id, name: [("pt".into(), format!("Eco {id}"))].into(), class, element_id: None, icon: None, sonatas: sonatas.to_vec(), source_order: id, has_detail: true, cost: Some(cost), equippable: true }
    }

    pub fn lib() -> Library {
        let mut l = Library {
            schema: LIBRARY_SCHEMA,
            meta: LibraryMeta { synced_at_unix: 0, langs: vec!["pt".into()], sources: vec![] },
            elements: vec![],
            weapon_types: vec![],
            resonators: vec![],
            weapons: vec![],
            items: vec![],
            echoes: vec![echo(1, 3, 4, &[7]), echo(2, 1, 3, &[7]), echo(3, 1, 3, &[8]), echo(4, 0, 1, &[7, 8]), echo(5, 0, 1, &[8])],
            sonatas: vec![Sonata { id: 7, name: Default::default(), icon: None, effects: vec![] }, Sonata { id: 8, name: Default::default(), icon: None, effects: vec![] }],
            monsters: vec![],
            regions: vec![],
            echo_system: None,
            measured: vec![],
            index: Default::default(),
        };
        l.build_index();
        l
    }

    fn guide() -> GuideBuild {
        let key = |k: &str| Some(StatRef { key: Some(k.into()), en: String::new() });
        GuideBuild {
            echoes: vec![GuideEchoes {
                sets: vec![(7, 5)],
                main_echo: Some(1),
                main_cost: Some(4),
                slots: vec![
                    GuideSlot { cost: 4, main: key("8%"), fixed: None },
                    GuideSlot { cost: 3, main: key("10007%"), fixed: None },
                    GuideSlot { cost: 3, main: key("10007%"), fixed: None },
                    GuideSlot { cost: 1, main: key("10002%"), fixed: None },
                    GuideSlot { cost: 1, main: key("10002%"), fixed: None },
                ],
            }],
            skills: vec![SkillStep { kind: "Resonance Skill".into(), level: Some(10), link: 4 }],
            ..Default::default()
        }
    }

    #[test]
    fn guia_vira_rascunho_com_o_principal_no_custo_dele() {
        let (l, e) = (lib(), es());
        let d = guide_draft(&l, Some(&e), &guide(), 0);
        assert_eq!(d.slots[0].echo, Some(1));
        // 5 peças da sonata 7: o principal conta uma; as outras quatro vão onde há eco dela.
        assert!(d.slots.iter().all(|s| s.sonata == Some(7)));
        assert!(d.slots.iter().all(|s| s.level == 25 && s.subs.is_empty()));
        assert_eq!(d.skills, vec![10]);
        assert_eq!(total_cost(&l, &d), 12);
    }

    /// Trocar de guia: valem as escolhas do novo, com o nível e os sub-atributos que são seus.
    #[test]
    fn trocar_de_guia_guarda_nivel_e_sub_atributos() {
        let (l, e) = (lib(), es());
        let mut d = guide_draft(&l, Some(&e), &guide(), 0);
        d.slots[0].level = 10;
        d.slots[0].subs = vec![Sub { key: "9%".into(), value: Some(16.2) }];
        let mut other = guide();
        other.guide_id = 9;
        other.echoes[0].slots[0].main = Some(StatRef { key: Some("9%".into()), en: String::new() });
        let to = carry(&d, guide_draft(&l, Some(&e), &other, 0));
        assert_eq!((to.guide, to.slots[0].main.as_deref()), (Some(9), Some("9%")));
        assert_eq!((to.slots[0].level, to.slots[0].subs.len()), (10, 1));
        // Build guardada por uma versão anterior, sem o campo do guia.
        let old: Draft = serde_json::from_str(r#"{"base":0,"slots":[],"skills":[]}"#).unwrap();
        assert_eq!((old.guide, old.base), (None, Some(0)));
    }

    #[test]
    fn contas_da_formacao() {
        let (l, e) = (lib(), es());
        let mut d = guide_draft(&l, Some(&e), &guide(), 0);
        d.slots[0].subs = vec![Sub { key: "9%".into(), value: Some(16.2) }];
        // Sub-atributo acima do nível do eco não conta.
        d.slots[0].level = 4;
        assert!(open_subs(&e, &d.slots[0]).is_empty());
        assert_eq!(tier(&e, &Sub { key: "9%".into(), value: Some(21.0) }), Some((8, 8)));
        d.slots[0].level = 25;
        assert_eq!(quality(&e, &d.slots[0]), Some(43));
        // Trocar a base mantém nível e sub-atributos.
        let back = carry(&d, guide_draft(&l, Some(&e), &guide(), 0));
        assert_eq!(back.slots[0].subs.len(), 1);
        assert_eq!(cost_free(&l, &e, &d, 0), 4);
    }

    #[test]
    fn numeros_no_jeito_brasileiro() {
        assert_eq!(fmt(22.0, true), "22,0%");
        assert_eq!(fmt(2280.0, false), "2.280");
        assert_eq!(element_of_key("24%"), Some(3));
        assert_eq!(element_of_key("8%"), None);
        assert_eq!(target_value("67.0%"), Some(67.0));
        assert_eq!(target_value("1700"), Some(1700.0));
    }
}
