//! O time principal visto de fora: quem está nele e quanto do dano é de cada pessoa, para o menu,
//! Resonators e a ficha ([`crate::views::crew`]). A conta é a mesma da Oficina, refeita só quando o
//! time, uma build ou o alvo mudam.

use super::*;
use crate::views::crew::{self, Glance, Seat};
use std::sync::Arc;

/// Desfazer uma mudança feita no time de outra tela.
const UNDO: &str = "main_team";

/// O que entrou na última conta. Igual, não há o que refazer.
#[derive(Clone, PartialEq)]
struct Seen {
    team: Option<SavedTeam>,
    builds: Vec<(u32, Draft)>,
    foe: Enemy,
}

#[derive(Default)]
pub(super) struct Cache {
    /// Com o que a pessoa tem, que muda a sequência de cada um.
    seen: Option<(Seen, Arc<Roster>)>,
    report: Option<Rc<Report>>,
}

impl CalcState {
    /// Publica o time principal deste quadro.
    pub fn glance(&mut self, ctx: &egui::Context, store: &Store, stamp: f64) {
        let Some(lib) = store.library.clone() else {
            crew::publish(ctx, Glance::default());
            return;
        };
        self.load(ctx, store);
        if let Some(teams) = undo_take::<Vec<SavedTeam>>(ctx, UNDO) {
            self.crew.teams = teams;
            self.crew.sel = self.crew.sel.min(self.crew.teams.len().saturating_sub(1));
            self.crew.persist(ctx);
        }
        // Arrastando um número, o menu espera soltar.
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let roster = roster::get(ctx, store, stamp);
        let team = self.crew.star().map(|i| self.crew.teams[i].clone());
        let mut lab = self.take_lab(store, &lib);
        let people: [Option<Person>; SLOTS] = std::array::from_fn(|i| {
            let id = team.as_ref()?.slot(i).filter(|id| lib.resonator(*id).is_some())?;
            Some(self.person(ctx, store, &lib, &mut lab, id))
        });
        let builds = people.iter().flatten().map(|p| (p.id, p.d.clone())).collect();
        let seen = Seen { team, builds, foe: self.foe };
        if !self.glance.seen.as_ref().is_some_and(|(s, r)| *s == seen && Arc::ptr_eq(r, &roster)) {
            for p in people.iter().flatten() {
                lab.need(store, &lib, p.id, &p.d);
            }
            let g = match &seen.team {
                Some(t) => self.look(store, &lib, &roster, &lab, t, &people),
                None => Glance::default(),
            };
            crew::publish(ctx, g);
            self.glance.seen = Some((seen, roster));
        }
        self.lab = lab;
    }

    fn look(&mut self, store: &Store, lib: &Library, roster: &Roster, lab: &Lab, t: &SavedTeam, people: &[Option<Person>; SLOTS]) -> Glance {
        let es = lib.echo_system.as_ref();
        let order = t.order(teams::ranks(store, t));
        let team = model::team_of(lib, es, roster, &lab.dex, self.foe, order.iter().filter_map(|i| people[*i].as_ref()));
        // A Oficina aberta neste time já fez a conta.
        let done = [&self.report, &self.glance.report].into_iter().flatten().find(|r| r.team == team).cloned();
        let r = done.unwrap_or_else(|| Rc::new(Report::new(&lab.dex, es, team, 0)));
        let dealt = r.run.dealt();
        let share = |id: u32| r.who(id).filter(|_| r.total > 0.0).map(|o| dealt[o] / r.total);
        // Quem fecha a rotação é o número 1, e as vagas livres ficam no fim.
        let mut seats: Vec<Seat> = order.iter().rev().map(|s| Seat { slot: *s, id: t.slot(*s), share: t.slot(*s).and_then(share) }).collect();
        seats.extend((0..SLOTS).filter(|s| t.slot(*s).is_none()).map(|s| Seat { slot: s, id: None, share: None }));
        let g = Glance { lead: t.main, seats: seats.try_into().unwrap_or_default(), dealt: r.total / f64::from(r.run.rounds()) };
        self.glance.report = Some(r);
        g
    }

    /// A bancada da conta, zerada quando a biblioteca muda. Quem pega devolve em `self.lab`.
    pub(super) fn take_lab(&mut self, store: &Store, lib: &Library) -> Lab {
        let mut lab = std::mem::take(&mut self.lab);
        if lab.sync(&store.data_dir, lib) {
            self.report = None;
            self.focus = None;
            self.best = None;
            self.glance = Cache::default();
        }
        lab
    }

    /// Abre a Oficina no time principal, com a vaga `slot` à vista.
    pub fn open_star(&mut self, ctx: &egui::Context, store: &Store, slot: usize) {
        self.load(ctx, store);
        self.arrive();
        match self.crew.star() {
            Some(i) => (self.crew.sel, self.crew.slot) = (i, slot.min(SLOTS - 1)),
            None => self.page = Page::New,
        }
    }

    /// Põe alguém no time principal: na vaga pedida ou na primeira livre.
    pub fn join(&mut self, ctx: &egui::Context, store: &Store, id: u32, slot: Option<usize>) -> bool {
        let out = |st: &Self| slot.and_then(|s| st.crew.teams[st.crew.star()?].slot(s));
        self.change(ctx, store, |st, name| {
            let out = out(st);
            st.crew.join(id, slot).then(|| match out {
                Some(o) => format!("{} entrou no lugar de {}", name(id), name(o)),
                None => format!("{} entrou no time principal", name(id)),
            })
        })
    }

    /// Tira alguém do time principal.
    pub fn leave(&mut self, ctx: &egui::Context, store: &Store, id: u32) -> bool {
        self.change(ctx, store, |st, name| st.crew.leave(id).then(|| format!("{} saiu do time principal", name(id))))
    }

    fn change(&mut self, ctx: &egui::Context, store: &Store, f: impl FnOnce(&mut Self, &dyn Fn(u32) -> String) -> Option<String>) -> bool {
        let Some(lib) = store.library.clone() else { return false };
        self.load(ctx, store);
        let before = self.crew.teams.clone();
        let Some(text) = f(self, &|id| lib.resonator(id).map_or("Quem saiu".into(), |r| loc(&r.name).to_owned())) else { return false };
        self.crew.persist(ctx);
        // O que se fez de fora não entra no desfazer de dentro da Oficina.
        self.rebase = true;
        undo_offer(ctx, UNDO, text, before);
        true
    }
}
