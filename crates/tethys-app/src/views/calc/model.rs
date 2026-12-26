//! A ponte entre o que a pessoa guardou (time e builds) e a conta (`tethys-calc`), sem interface.
//!
//! - [`Lab`]: as fichas já lidas pelo motor. Cada uma entra uma vez, quando alguém a usa.
//! - [`member_of`]: a build guardada vira a pessoa que o motor joga.
//! - [`Report`]: as rotações jogadas, refeitas só quando algo muda.
//! - [`Focus`]: o que a tela pergunta sobre os ecos de quem está aberto (régua, ganhos, teto).

use super::draft::{self, Draft};
use crate::app::Store;
use crate::roster::Roster;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use tethys_calc::formula::Enemy;
use tethys_calc::kit::{Dex, Group, Kit};
use tethys_calc::run::{EchoPick, Member, Run, Step, Team, Tweak};
use tethys_calc::tune::{self, Plan};
use tethys_sync::model::{EchoSystem, GuideBuild, Library};

/// Nível máximo de personagem, de arma e de habilidade.
pub const TOP: u32 = 90;
pub const TALENT: u8 = 10;
/// Quantas rotações seguidas o dano em destaque soma: as que cabem em dois minutos de luta.
pub const LAPS: u32 = 4;

#[derive(Default)]
pub struct Lab {
    pub dex: Dex,
    /// De que biblioteca veio: outra (depois de um sync) recomeça do zero.
    from: Option<(std::path::PathBuf, usize, u64)>,
    guides: HashMap<u32, Rc<Vec<GuideBuild>>>,
}

impl Lab {
    /// Devolve `true` quando recomeçou.
    pub fn sync(&mut self, dir: &Path, lib: &Library) -> bool {
        let now = (dir.to_path_buf(), lib as *const Library as usize, lib.meta.synced_at_unix);
        if self.from.as_ref() == Some(&now) {
            return false;
        }
        *self = Lab { dex: Dex::new(lib), from: Some(now), guides: HashMap::new() };
        true
    }

    /// Lê as fichas que esta build usa.
    pub fn need(&mut self, store: &Store, lib: &Library, id: u32, d: &Draft) {
        if !self.dex.kits.contains_key(&id) {
            if let Some(x) = store.detail(id) {
                self.dex.add_resonator(lib, &x);
            }
        }
        if let Some(w) = d.weapon {
            self.weapon(store, lib, w);
        }
        for e in d.slots.iter().filter_map(|s| s.echo) {
            self.echo(store, lib, e);
        }
    }
    pub fn weapon(&mut self, store: &Store, lib: &Library, id: u32) {
        if !self.dex.weapons.contains_key(&id) {
            if let Some(x) = store.weapon_detail(id) {
                self.dex.add_weapon(lib, &x);
            }
        }
    }
    pub fn echo(&mut self, store: &Store, lib: &Library, id: u32) {
        if !self.dex.echoes.contains_key(&id) {
            if let Some(x) = store.echo_detail(id) {
                self.dex.add_echo(lib, &x);
            }
        }
    }

    /// Os guias que trazem a formação de ecos (o ponto de partida), do mais curtido ao menos.
    pub fn guides(&mut self, store: &Store, id: u32) -> Rc<Vec<GuideBuild>> {
        if let Some(g) = self.guides.get(&id) {
            return g.clone();
        }
        let Some(d) = store.detail(id) else { return Rc::default() };
        let g: Rc<Vec<GuideBuild>> = Rc::new(crate::views::guides::all(&d).iter().filter(|g| !g.echoes.is_empty()).cloned().collect());
        self.guides.insert(id, g.clone());
        g
    }
}

/// Alguém do time, com a build em uso.
#[derive(Clone)]
pub struct Person {
    pub id: u32,
    pub d: Draft,
    pub guides: Rc<Vec<GuideBuild>>,
    /// Posição do guia de onde a build saiu.
    pub guide: Option<usize>,
    /// A build é da pessoa, e não a do guia.
    pub mine: bool,
}

impl Person {
    pub fn guide(&self) -> Option<&GuideBuild> {
        self.guides.get(self.guide?)
    }
}

/// O rascunho de quem não mexeu em nada: o do guia, ou o do zero.
pub fn fresh(lib: &Library, es: Option<&EchoSystem>, g: Option<&GuideBuild>) -> Draft {
    match g {
        Some(g) => draft::guide_draft(lib, es, g, 0),
        None => draft::blank(es),
    }
}

pub fn level(d: &Draft) -> u32 {
    d.level.unwrap_or(TOP)
}
pub fn weapon_level(d: &Draft) -> u32 {
    d.weapon_level.unwrap_or(TOP)
}
/// A cadeia: a que a pessoa pôs, senão a que o histórico de convocações mostra.
pub fn chain(d: &Draft, roster: &Roster, id: u32) -> u8 {
    d.chain.unwrap_or_else(|| roster.sequence(id).unwrap_or(0) as u8).min(6)
}
pub fn rank(d: &Draft, roster: &Roster) -> u8 {
    d.rank.unwrap_or_else(|| d.weapon.and_then(|w| roster.refinement(w)).unwrap_or(1) as u8).clamp(1, 5)
}

/// Nível das cinco habilidades: o da pessoa, senão o que o guia manda, senão 10.
pub fn talents(d: &Draft, g: Option<&GuideBuild>) -> [u8; 5] {
    d.talents.unwrap_or_else(|| {
        Group::LEVELED.map(|k| {
            let at = g.and_then(|g| g.skills.iter().position(|s| s.kind == k.en()));
            at.and_then(|i| d.skills.get(i)).copied().filter(|l| *l > 0).map_or(TALENT, |l| l.min(TALENT as u32) as u8)
        })
    })
}

/// A sequência em uso: a da pessoa, a do guia, ou uma rotação simples.
pub fn route(d: &Draft, g: Option<&GuideBuild>, kit: &Kit) -> Vec<(String, u32)> {
    if let Some(r) = &d.route {
        return r.clone();
    }
    guide_route(d, g, kit).unwrap_or_else(|| kit.plain_route())
}

pub fn guide_route(d: &Draft, g: Option<&GuideBuild>, kit: &Kit) -> Option<Vec<(String, u32)>> {
    let c = &g?.combos;
    c.get(d.combo).or(c.first()).map(|c| kit.route(&c.steps)).filter(|r| !r.is_empty())
}

/// Os cinco ecos do rascunho no formato da conta. Só entram os sorteios que o nível já liberou.
pub fn picks(lib: &Library, es: Option<&EchoSystem>, d: &Draft) -> Vec<EchoPick> {
    d.slots
        .iter()
        .map(|s| EchoPick {
            echo: s.echo,
            cost: draft::slot_cost(lib, s),
            sonata: s.sonata,
            main: s.main.clone(),
            level: s.level,
            subs: es.map(|es| draft::open_subs(es, s).iter().filter_map(|x| Some((x.key.clone(), x.value?))).filter(|x| !x.0.is_empty()).collect()).unwrap_or_default(),
        })
        .collect()
}

pub fn member_of(lib: &Library, es: Option<&EchoSystem>, roster: &Roster, kit: &Kit, p: &Person) -> Member {
    let d = &p.d;
    Member {
        id: p.id,
        level: level(d),
        chain: chain(d, roster, p.id),
        weapon: d.weapon,
        weapon_level: weapon_level(d),
        rank: rank(d, roster),
        skills: talents(d, p.guide()),
        echoes: picks(lib, es, d),
        route: route(d, p.guide(), kit),
    }
}

/// O time na ordem em que entra. Quem ainda não tem ficha fica de fora.
pub fn team_of<'a>(lib: &Library, es: Option<&EchoSystem>, roster: &Roster, dex: &Dex, foe: Enemy, turn: impl Iterator<Item = &'a Person>) -> Team {
    let mut t = Team { enemy: foe, laps: LAPS, ..Default::default() };
    for p in turn {
        let Some(kit) = dex.kits.get(&p.id) else { continue };
        t.members.push(member_of(lib, es, roster, kit, p));
        // Atributo de eco só tem os valores do jogo: um número à mão, de antes disso, não vale.
        t.tweaks.extend(p.d.tweaks.iter().map(|(k, v)| (format!("{}:{k}", p.id), Tweak { v: v.v.filter(|_| !k.starts_with("eco")), ..*v })));
        t.extras.extend(p.d.extras.iter().cloned().map(|mut x| {
            x.owner = p.id;
            x
        }));
    }
    t
}

/// As rotações jogadas e o que se lê delas.
pub struct Report {
    pub team: Team,
    pub run: Run,
    pub total: f64,
    /// De quem é o dano, contando o que uma rende nos golpes das outras.
    pub credit: Vec<f64>,
    /// Muda a cada conta refeita.
    pub seq: u64,
    gains: RefCell<HashMap<usize, f64>>,
}

impl Report {
    pub fn new(dex: &Dex, es: Option<&EchoSystem>, team: Team, seq: u64) -> Report {
        let run = Run::new(dex, es, &team);
        Report { total: run.total(), credit: run.credit(), team, run, seq, gains: RefCell::default() }
    }
    pub fn who(&self, id: u32) -> Option<usize> {
        self.run.members.iter().position(|m| m.id == id)
    }
    /// Os passos de uma das rotações diferentes.
    pub fn steps(&self, lap: usize) -> &[Step] {
        self.run.laps.get(lap).map_or(&[], |l| &self.run.steps[l.steps.clone()])
    }
    /// Quanto o time perde sem a peça, como fração do que sobra.
    pub fn worth(&self, piece: usize) -> f64 {
        *self.gains.borrow_mut().entry(piece).or_insert_with(|| {
            let t = self.run.without(piece);
            if t > 0.0 { self.total / t - 1.0 } else { 0.0 }
        })
    }
}

/// A troca que mais rende nos ecos de agora.
#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub slot: usize,
    pub main: bool,
    /// O atributo que sai (`None` = entra num lugar vazio) e o que entra.
    pub out: Option<String>,
    pub key: String,
    pub value: f64,
    pub gain: f64,
}

/// O que cada linha de um eco rende, como fração do total sem ela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EchoWorth {
    pub all: f64,
    pub main: f64,
    pub fixed: f64,
    pub subs: Vec<f64>,
}

/// A régua e os ganhos dos ecos de uma pessoa.
pub struct Focus {
    pub seq: u64,
    pub id: u32,
    pub who: usize,
    /// Total do time sem nenhum eco dela.
    pub bare: f64,
    /// Total com os ecos do guia e cinco sorteios medianos bons em cada um.
    pub guide: Option<f64>,
    pub echoes: Vec<EchoWorth>,
    /// O teto e a melhor troca. Vem depois, quando a tela descansa.
    pub best: RefCell<Option<Best>>,
}

#[derive(Clone)]
pub struct Best {
    pub perfect: f64,
    pub swap: Option<Swap>,
}

/// O valor do meio de um sorteio.
pub fn middle(es: &EchoSystem, key: &str) -> f64 {
    es.sub(key).and_then(|s| s.rolls.get(s.rolls.len().saturating_sub(1) / 2)).copied().unwrap_or(0.0)
}

/// Os melhores sorteios do encaixe, no valor do meio.
pub fn good_subs(run: &Run, es: &EchoSystem, who: usize, i: usize) -> Vec<(String, f64)> {
    tune::best_subs(run, es, who, i).into_iter().map(|(k, _)| { let v = middle(es, &k); (k, v) }).collect()
}

/// Preenche os encaixes sem sorteio nenhum com cinco medianos que rendem. Devolve quantos mudou.
pub fn fill_subs(dex: &Dex, es: &EchoSystem, team: &Team, id: u32, d: &mut Draft) -> usize {
    let mut t = team.clone();
    let mut n = 0;
    for i in 0..d.slots.len() {
        if !d.slots[i].subs.is_empty() {
            continue;
        }
        let run = Run::new(dex, Some(es), &t);
        let (Some(who), Some(m)) = (run.members.iter().position(|m| m.id == id), t.members.iter_mut().find(|m| m.id == id)) else { return n };
        let subs = good_subs(&run, es, who, i);
        d.slots[i].subs = subs.iter().map(|(k, v)| draft::Sub { key: k.clone(), value: Some(*v) }).collect();
        if let Some(e) = m.echoes.get_mut(i) {
            e.subs = subs;
            e.subs.truncate(es.open_subs(d.slots[i].level));
        }
        n += 1;
    }
    n
}

impl Focus {
    pub fn new(dex: &Dex, lib: &Library, es: &EchoSystem, r: &Report, p: &Person) -> Option<Focus> {
        let who = r.who(p.id)?;
        let run = &r.run;
        let frac = |t: f64| if t > 0.0 { r.total / t - 1.0 } else { 0.0 };
        let without = |i: usize, f: &dyn Fn(&mut Plan)| {
            let mut q = tune::current(run, es, who, i);
            f(&mut q);
            frac(tune::total_with_plans(run, es, who, &[(i, q)]))
        };
        let piece = |i: usize, tail: &str| run.pieces.iter().position(|x| x.owner == who && x.id.ends_with(&format!(":eco{i}.{tail}")));
        let echoes = (0..run.members[who].echoes.len())
            .map(|i| {
                let subs = run.members[who].echoes[i].subs.iter().map(|s| without(i, &|q| q.subs.retain(|x| x.0 != s.0))).collect();
                let fixed = piece(i, "f").map_or(0.0, |k| r.worth(k));
                // O eco inteiro: tudo o que ele traz de atributo.
                let d: Vec<_> = run.pieces.iter().filter(|x| x.owner == who && x.src == tethys_calc::kit::Src::Echo(i as u8) && !x.off()).filter_map(|x| tethys_calc::run::Delta::of_key(x.key.as_deref()?, x.value).map(|d| d.minus())).collect();
                EchoWorth { all: frac(run.total_with(who, &d)), main: without(i, &|q| q.main = None), fixed, subs }
            })
            .collect();
        let guide = p.guide().map(|g| {
            let mut d = Draft { ..draft::guide_draft(lib, Some(es), g, p.d.base.unwrap_or(0)) };
            let mut t = r.team.clone();
            if let Some(m) = t.members.iter_mut().find(|m| m.id == p.id) {
                m.echoes = picks(lib, Some(es), &d);
            }
            fill_subs(dex, es, &t, p.id, &mut d);
            if let Some(m) = t.members.iter_mut().find(|m| m.id == p.id) {
                m.echoes = picks(lib, Some(es), &d);
            }
            Run::new(dex, Some(es), &t).total()
        });
        // Sem ecos nenhum: nem atributo, nem sonata, nem o bônus do principal.
        let mut t = r.team.clone();
        if let Some(m) = t.members.iter_mut().find(|m| m.id == p.id) {
            for e in &mut m.echoes {
                *e = EchoPick { cost: e.cost, ..Default::default() };
            }
        }
        let bare = Run::new(dex, None, &t).total();
        Some(Focus { seq: r.seq, id: p.id, who, bare, guide, echoes, best: RefCell::default() })
    }

    /// O teto e a melhor troca: a parte mais demorada.
    pub fn search(&self, es: &EchoSystem, r: &Report) {
        let run = &r.run;
        let (_, perfect) = tune::perfect(run, es, self.who);
        *self.best.borrow_mut() = Some(Best { perfect, swap: best_swap(run, es, self.who) });
    }
}

fn best_swap(run: &Run, es: &EchoSystem, who: usize) -> Option<Swap> {
    let total = run.total();
    let mut best: Option<Swap> = None;
    let mut test = |s: Swap| {
        if best.as_ref().is_none_or(|b| s.gain > b.gain) {
            best = Some(s);
        }
    };
    for i in 0..run.members[who].echoes.len() {
        let e = &run.members[who].echoes[i];
        let now = tune::current(run, es, who, i);
        let free = now.subs.len() < es.open_subs(e.level).min(tune::SUBS);
        let outs: Vec<Option<usize>> = if free { vec![None] } else { (0..now.subs.len()).map(Some).collect() };
        for st in es.subs.iter().filter(|s| !now.subs.iter().any(|x| x.0 == s.key)) {
            let v = middle(es, &st.key);
            for out in &outs {
                let mut q = now.clone();
                match out {
                    Some(k) => q.subs[*k] = (st.key.clone(), v),
                    None => q.subs.push((st.key.clone(), v)),
                }
                let gain = tune::total_with_plans(run, es, who, &[(i, q)]) / total - 1.0;
                test(Swap { slot: i, main: false, out: out.map(|k| now.subs[k].0.clone()), key: st.key.clone(), value: v, gain });
            }
        }
        for st in es.cost(e.cost).map(|c| c.stats.as_slice()).unwrap_or_default().iter().filter(|s| Some(&s.key) != e.main.as_ref()) {
            let gain = tune::main_gain(run, es, who, i, st) / total;
            test(Swap { slot: i, main: true, out: e.main.clone(), key: st.key.clone(), value: tethys_calc::run::echo_value(es, st, e.level), gain });
        }
    }
    best.filter(|b| b.gain.is_finite() && b.gain > 0.0005)
}

#[cfg(test)]
mod tests {
    use super::super::draft::{Slot, Sub};
    use super::*;
    use tethys_sync::model::SkillStep;

    fn guide() -> GuideBuild {
        let step = |k: &str, l| SkillStep { kind: k.into(), level: l, link: 0 };
        GuideBuild { skills: vec![step("Resonance Liberation", Some(10)), step("Normal Attack", Some(6)), step("Intro Skill", None)], ..Default::default() }
    }

    #[test]
    fn habilidades_seguem_o_guia_ate_a_pessoa_mexer() {
        let g = guide();
        let mut d = Draft { skills: vec![10, 6, 0], ..Default::default() };
        // Básico no 6 do guia; o que ele não diz fica no 10.
        assert_eq!(talents(&d, Some(&g)), [6, 10, 10, 10, 10]);
        // Build antiga, com o nível guardado na ordem do guia.
        d.skills = vec![7, 6, 3];
        assert_eq!(talents(&d, Some(&g)), [6, 10, 10, 7, 3]);
        d.talents = Some([1, 2, 3, 4, 5]);
        assert_eq!(talents(&d, Some(&g)), [1, 2, 3, 4, 5]);
        assert_eq!(talents(&Draft::default(), None), [10; 5]);
    }

    #[test]
    fn cadeia_e_refinamento_vem_do_historico() {
        let mut r = Roster::default();
        r.copies.insert(5, 3);
        r.weapon_copies.insert(9, 2);
        let mut d = Draft { weapon: Some(9), ..Default::default() };
        assert_eq!((chain(&d, &r, 5), chain(&d, &r, 6), rank(&d, &r)), (2, 0, 2));
        d.chain = Some(0);
        d.rank = Some(5);
        assert_eq!((chain(&d, &r, 5), rank(&d, &r)), (0, 5));
    }

    #[test]
    fn so_entra_o_sorteio_que_o_nivel_liberou() {
        let es = EchoSystem { total_cost: 12, max_level: 25, sub_unlock: vec![5, 10, 15, 20, 25], growth: vec![], costs: vec![], subs: vec![], rolls_source: String::new() };
        let lib = super::super::draft::tests::lib();
        let sub = |k: &str, v| Sub { key: k.into(), value: v };
        let d = Draft { slots: vec![Slot { cost: 4, level: 10, subs: vec![sub("8%", Some(6.3)), sub("9%", None), sub("11%", Some(6.8))], ..Default::default() }], ..Default::default() };
        // O segundo está vazio e o terceiro só abre no +15.
        assert_eq!(picks(&lib, Some(&es), &d)[0].subs, vec![("8%".to_string(), 6.3)]);
    }
}
