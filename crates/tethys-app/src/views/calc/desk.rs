//! A Oficina para quem não está nela: a agente lê a build de alguém, mede uma troca antes de fazer e
//! muda a build ou o time principal. A conta e as regras são as da tela; aqui não há número novo.

use super::teams;
use super::*;
use serde::{Deserialize, Serialize};
use tethys_calc::kit::Group;
use tethys_calc::run::Tweaks;

/// O que a agente pode mudar numa build. `None` é "no padrão da tela", como em [`Draft`].
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Knobs {
    pub level: Option<u32>,
    pub chain: Option<u8>,
    pub weapon: Option<u32>,
    pub weapon_level: Option<u32>,
    pub rank: Option<u8>,
    /// Os ajustes da arma, que saem com ela.
    pub tweaks: Tweaks,
}

impl Knobs {
    fn of(d: &Draft) -> Knobs {
        let tweaks = d.tweaks.iter().filter(|(k, _)| k.starts_with("arma.")).map(|(k, v)| (k.clone(), *v)).collect();
        Knobs { level: d.level, chain: d.chain, weapon: d.weapon, weapon_level: d.weapon_level, rank: d.rank, tweaks }
    }

    fn put(&self, d: &mut Draft) {
        (d.level, d.chain, d.weapon, d.weapon_level, d.rank) = (self.level, self.chain, self.weapon, self.weapon_level, self.rank);
        d.tweaks.retain(|k, _| !k.starts_with("arma."));
        d.tweaks.extend(self.tweaks.clone());
    }
}

/// O que se quer trocar numa build; `None` fica como está.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Wish {
    pub level: Option<u32>,
    pub chain: Option<u8>,
    pub weapon: Option<u32>,
    pub weapon_level: Option<u32>,
    pub rank: Option<u8>,
}

impl Wish {
    pub fn is_empty(&self) -> bool {
        *self == Wish::default()
    }

    fn put(&self, d: &mut Draft, roster: &Roster, id: u32) {
        if let Some(w) = self.weapon {
            draft::equip(d, Some(w));
        }
        // Igual ao padrão não fica guardado, como na tela.
        if let Some(l) = self.level {
            d.level = Some(l).filter(|l| *l != model::TOP);
        }
        if let Some(l) = self.weapon_level {
            d.weapon_level = Some(l).filter(|l| *l != model::TOP);
        }
        if let Some(c) = self.chain {
            d.chain = None;
            d.chain = Some(c).filter(|c| *c != model::chain(d, roster, id));
        }
        if let Some(r) = self.rank {
            d.rank = None;
            d.rank = Some(r).filter(|r| *r != model::rank(d, roster));
        }
    }
}

/// A build de alguém, com os números que a Oficina mostra.
pub struct Sheet {
    pub level: u32,
    pub chain: u8,
    pub weapon: Option<u32>,
    pub weapon_level: u32,
    pub rank: u8,
    /// (habilidade, nível).
    pub talents: Vec<(&'static str, u8)>,
    /// Mudada pela pessoa; senão é a do guia.
    pub mine: bool,
    /// (encaixe, o que há nele).
    pub echoes: Vec<(String, String)>,
    /// (atributo, valor), fora de luta.
    pub stats: Vec<(String, String)>,
    /// O time em que a conta foi feita, dano de uma rotação e a parte dela.
    pub team: Vec<u32>,
    pub dealt: f64,
    pub share: Option<f64>,
}

/// O dano de uma rotação antes e depois de uma troca, e em que time.
pub struct Weighed {
    pub team: Vec<u32>,
    pub before: f64,
    pub after: f64,
}

/// Cada pessoa e a parte dela no dano; `None` sem conta.
pub type Shares = Vec<(u32, Option<f64>)>;

const TALENTS: [&str; 5] = ["Ataque normal", "Habilidade", "Circuito", "Liberação", "Intro"];

/// O mesmo time para quem olha: trio e ordem. A estrela pode ter trocado de lugar.
fn alike(a: &SavedTeam, b: &SavedTeam) -> bool {
    (a.main, a.mates, a.turn) == (b.main, b.mates, b.turn)
}

impl CalcState {
    /// O time em que a conta de `id` é feita: o principal, outro em que ela está, ou ela sozinha.
    fn team_with(&self, id: u32) -> SavedTeam {
        let star = self.crew.star().map(|i| &self.crew.teams[i]).filter(|t| t.place(id).is_some());
        star.or_else(|| self.crew.teams.iter().find(|t| t.place(id).is_some())).cloned().unwrap_or(SavedTeam { main: Some(id), ..Default::default() })
    }

    /// A conta de um time, com a build de alguém trocada se `swap` disser.
    #[allow(clippy::too_many_arguments)]
    fn count(&self, ctx: &egui::Context, store: &Store, lib: &Library, roster: &Roster, lab: &mut Lab, t: &SavedTeam, swap: Option<&Person>) -> Report {
        let people: [Option<Person>; SLOTS] = std::array::from_fn(|i| {
            let id = t.slot(i).filter(|id| lib.resonator(*id).is_some())?;
            Some(match swap.filter(|p| p.id == id) {
                Some(p) => Person { id, d: p.d.clone(), guides: p.guides.clone(), guide: p.guide, mine: p.mine },
                None => self.person(ctx, store, lib, lab, id),
            })
        });
        for p in people.iter().flatten() {
            lab.need(store, lib, p.id, &p.d);
        }
        let es = lib.echo_system.as_ref();
        let order = t.order(teams::ranks(store, t));
        let team = model::team_of(lib, es, roster, &lab.dex, self.foe, order.iter().filter_map(|i| people[*i].as_ref()));
        Report::new(&lab.dex, es, team, 0)
    }

    /// A build de alguém. `None` = a biblioteca não tem essa pessoa.
    pub fn sheet(&mut self, ctx: &egui::Context, store: &Store, stamp: f64, id: u32) -> Option<Sheet> {
        let lib = store.library.clone()?;
        lib.resonator(id)?;
        self.load(ctx, store);
        let roster = roster::get(ctx, store, stamp);
        let mut lab = self.take_lab(store, &lib);
        let p = self.person(ctx, store, &lib, &mut lab, id);
        let team = self.team_with(id);
        let r = self.count(ctx, store, &lib, &roster, &mut lab, &team, None);
        self.lab = lab;
        let who = r.who(id);
        let stats = who.map(|w| stats::lines(&r.run, w)).unwrap_or_default();
        let own = |l: &stats::Line| p.d.extras.iter().find(|x| x.id == stats::slot_of(&l.key)).map_or(0.0, |x| x.value);
        let stats = stats
            .iter()
            .map(|l| (l, l.sheet + own(l)))
            .filter(|(_, v)| v.abs() >= 0.005)
            .map(|(l, v)| (if l.zone.flat() { bits::zone_name(l.zone).to_owned() } else { bits::sub_name(&lib, &l.key) }, bits::worth(l.zone, v)))
            .collect();
        let talents = model::talents(&p.d, p.guide());
        debug_assert_eq!(Group::LEVELED.len(), TALENTS.len());
        Some(Sheet {
            level: model::level(&p.d),
            chain: model::chain(&p.d, &roster, id),
            weapon: p.d.weapon,
            weapon_level: model::weapon_level(&p.d),
            rank: model::rank(&p.d, &roster),
            talents: TALENTS.into_iter().zip(talents).collect(),
            mine: p.mine,
            echoes: p.d.slots.iter().enumerate().map(|(i, s)| (format!("Eco {}", i + 1), echo_line(&lib, s))).collect(),
            stats,
            team: team.members().collect(),
            dealt: r.total / f64::from(r.run.rounds()),
            share: who.filter(|_| r.total > 0.0).map(|w| r.run.dealt()[w] / r.total),
        })
    }

    /// O time principal: dano de uma rotação e a parte de cada pessoa, de quem fecha para quem abre.
    pub fn main_count(&mut self, ctx: &egui::Context, store: &Store, stamp: f64) -> Option<(f64, Shares)> {
        let lib = store.library.clone()?;
        let team = self.main_team(ctx, store)?;
        let roster = roster::get(ctx, store, stamp);
        let mut lab = self.take_lab(store, &lib);
        let r = self.count(ctx, store, &lib, &roster, &mut lab, &team, None);
        self.lab = lab;
        let dealt = r.run.dealt();
        let share = |id: u32| r.who(id).filter(|_| r.total > 0.0).map(|o| dealt[o] / r.total);
        let seats = team.order(teams::ranks(store, &team)).into_iter().rev().filter_map(|s| team.slot(s)).map(|id| (id, share(id))).collect();
        Some((r.total / f64::from(r.run.rounds()), seats))
    }

    /// Quanto o time de `id` faz com e sem a troca. Não muda nada.
    pub fn weigh(&mut self, ctx: &egui::Context, store: &Store, stamp: f64, id: u32, wish: &Wish) -> Option<Weighed> {
        let lib = store.library.clone()?;
        lib.resonator(id)?;
        self.load(ctx, store);
        let roster = roster::get(ctx, store, stamp);
        let mut lab = self.take_lab(store, &lib);
        let mut p = self.person(ctx, store, &lib, &mut lab, id);
        let team = self.team_with(id);
        let was = self.count(ctx, store, &lib, &roster, &mut lab, &team, None);
        wish.put(&mut p.d, &roster, id);
        let now = self.count(ctx, store, &lib, &roster, &mut lab, &team, Some(&p));
        self.lab = lab;
        let lap = |r: &Report| r.total / f64::from(r.run.rounds());
        Some(Weighed { team: team.members().collect(), before: lap(&was), after: lap(&now) })
    }

    /// Como a build de alguém está agora, no que a agente pode mudar.
    pub fn knobs(&mut self, ctx: &egui::Context, store: &Store, id: u32) -> Option<Knobs> {
        self.edit_build(ctx, store, id, |_| {}).map(|k| k.0)
    }

    /// Faz a troca e guarda. Devolve como estava e como ficou.
    pub fn adjust(&mut self, ctx: &egui::Context, store: &Store, stamp: f64, id: u32, wish: &Wish) -> Option<(Knobs, Knobs)> {
        let roster = roster::get(ctx, store, stamp);
        self.edit_build(ctx, store, id, |d| wish.put(d, &roster, id))
    }

    /// Volta a build ao que era. O que a agente não mexe (ecos, habilidades) fica como está.
    pub fn restore(&mut self, ctx: &egui::Context, store: &Store, id: u32, to: &Knobs) -> bool {
        self.edit_build(ctx, store, id, |d| to.put(d)).is_some()
    }

    fn edit_build(&mut self, ctx: &egui::Context, store: &Store, id: u32, f: impl FnOnce(&mut Draft)) -> Option<(Knobs, Knobs)> {
        let lib = store.library.clone()?;
        lib.resonator(id)?;
        self.load(ctx, store);
        let mut lab = self.take_lab(store, &lib);
        let was = self.person(ctx, store, &lib, &mut lab, id);
        self.lab = lab;
        let mut now = Person { id, d: was.d.clone(), guides: was.guides.clone(), guide: was.guide, mine: was.mine };
        f(&mut now.d);
        let out = (Knobs::of(&was.d), Knobs::of(&now.d));
        if now.d != was.d {
            self.keep(ctx, &lib, &was, &now);
            crate::user::set(ctx, KEY_BUILDS, &self.builds);
            self.saved_builds = self.builds.clone();
            self.outside();
        }
        Some(out)
    }

    /// O time principal guardado.
    pub fn main_team(&mut self, ctx: &egui::Context, store: &Store) -> Option<SavedTeam> {
        self.load(ctx, store);
        self.crew.star().map(|i| self.crew.teams[i].clone())
    }

    /// Mexe no time principal. Devolve como estava e como ficou; `None` se nada mudou.
    pub fn edit_main(&mut self, ctx: &egui::Context, store: &Store, f: impl FnOnce(&mut TeamsState) -> bool) -> Option<(Option<SavedTeam>, SavedTeam)> {
        let before = self.main_team(ctx, store);
        if !f(&mut self.crew) {
            return None;
        }
        self.crew.persist(ctx);
        self.outside();
        Some((before, self.main_team(ctx, store)?))
    }

    /// Volta o time que está como `now` ao que era (`None` = ele não existia). Sem nenhum assim, não
    /// faz nada e devolve `false`.
    pub fn restore_team(&mut self, ctx: &egui::Context, store: &Store, now: &SavedTeam, to: Option<&SavedTeam>) -> bool {
        self.load(ctx, store);
        let star = self.crew.star().filter(|i| alike(&self.crew.teams[*i], now));
        let Some(i) = star.or_else(|| self.crew.teams.iter().position(|t| alike(t, now))) else { return false };
        match to {
            Some(t) => self.crew.teams[i] = SavedTeam { star: self.crew.teams[i].star, ..t.clone() },
            None => {
                self.crew.teams.remove(i);
                self.crew.sel = 0;
            }
        }
        self.crew.persist(ctx);
        self.outside();
        true
    }

    /// Guarda `t` como um time novo e o torna o principal, sem mexer nos outros.
    pub fn add_main(&mut self, ctx: &egui::Context, store: &Store, t: &SavedTeam) {
        self.load(ctx, store);
        let i = self.crew.teams.iter().position(|x| alike(x, t)).unwrap_or_else(|| self.crew.push(t.clone()));
        self.crew.set_star(i);
        self.crew.persist(ctx);
        self.outside();
    }

    /// O que se fez de fora não entra no desfazer de dentro da Oficina.
    fn outside(&mut self) {
        self.rebase = true;
        self.report = None;
        self.focus = None;
    }
}

/// O que há num encaixe: eco, sonata, atributo principal, nível e sorteios.
fn echo_line(lib: &Library, s: &draft::Slot) -> String {
    let mut out = vec![];
    if let Some(e) = s.echo.and_then(|id| lib.echo(id)) {
        out.push(loc(&e.name).to_owned());
    }
    if let Some(x) = s.sonata.and_then(|id| lib.sonata(id)) {
        out.push(loc(&x.name).to_owned());
    }
    if let Some(m) = &s.main {
        out.push(format!("principal {}", bits::sub_name(lib, m)));
    }
    if out.is_empty() {
        return format!("vazio, custo {}", s.cost);
    }
    out.push(format!("nível {}", s.level));
    out.extend(s.subs.iter().filter_map(|x| Some(format!("{} {}", bits::sub_name(lib, &x.key), bits::stat_value(&x.key, x.value?)))));
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Draft {
        let on = tethys_calc::run::Tweak { n: Some(2), ..Default::default() };
        Draft { weapon: Some(1), rank: Some(3), tweaks: [("arma.1".to_owned(), on), ("cadeia.2".to_owned(), on)].into(), ..Default::default() }
    }

    #[test]
    fn desfazer_devolve_a_build_inteira() {
        let was = draft();
        let mut d = was.clone();
        let wish = Wish { weapon: Some(2), level: Some(80), rank: Some(5), ..Default::default() };
        wish.put(&mut d, &Roster::default(), 7);
        assert_eq!((d.weapon, d.level, d.rank), (Some(2), Some(80), Some(5)));
        assert!(!d.tweaks.contains_key("arma.1") && d.tweaks.contains_key("cadeia.2"));
        // A pessoa mexeu num eco depois: ele fica.
        d.slots.push(draft::Slot { cost: 4, ..Default::default() });
        Knobs::of(&was).put(&mut d);
        assert_eq!(d.slots.len(), 1);
        d.slots.clear();
        assert_eq!(d, was);
    }

    #[test]
    fn valor_igual_ao_padrao_nao_fica_guardado() {
        let mut d = draft();
        Wish { level: Some(model::TOP), weapon_level: Some(model::TOP), chain: Some(0), ..Default::default() }.put(&mut d, &Roster::default(), 7);
        assert_eq!((d.level, d.weapon_level, d.chain), (None, None, None));
    }

    #[test]
    fn o_time_volta_mesmo_se_a_estrela_mudou() {
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir().join(format!("tethys-mesa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::load(dir.clone());
        let mut st = CalcState::default();
        // Sem biblioteca a Oficina não carrega: os times ficam só na memória.
        st.crew.teams = vec![SavedTeam { main: Some(1), ..Default::default() }];
        let (before, after) = st.edit_main(&ctx, &store, |c| c.join(2, None)).unwrap();
        assert_eq!((before.as_ref().map(|t| t.mates), after.mates), (Some([None, None]), [Some(2), None]));
        // A pessoa fez de outro time o principal: o que volta é o que a agente mudou.
        st.add_main(&ctx, &store, &SavedTeam { main: Some(9), ..Default::default() });
        assert!(st.restore_team(&ctx, &store, &after, before.as_ref()));
        assert_eq!(st.crew.teams[0].mates, [None, None]);
        assert_eq!(st.main_team(&ctx, &store).unwrap().main, Some(9));
        // Já não há time como ela deixou.
        assert!(!st.restore_team(&ctx, &store, &after, before.as_ref()));
        let _ = std::fs::remove_dir_all(dir);
    }
}
