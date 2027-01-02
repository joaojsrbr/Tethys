//! Oficina: o time, a build de cada pessoa e o dano, numa tela só.
//!
//! - **Barra de cima:** os times guardados, desfazer, quem a pessoa tem e quando cada time fecha.
//! - **Time** (coluna da esquerda, `calc/team.rs`): três lâminas. A aberta mostra nível, cadeia, arma e
//!   guia, tudo editável ali; clicar em outra lâmina troca de quem a tela fala.
//! - **Conta** (direita): o medidor (`calc/meter.rs`), os cinco ecos (`calc/echoes.rs`) e quatro abas:
//!   golpes com a conta aberta, rotação, atributos e bônus.
//! - **Escolher** arma, eco ou pessoa troca só o lado direito (`calc/pick.rs`), com o quanto cada
//!   opção rende.
//! - **Importar** (`calc/import.rs`): os ecos lidos da imagem do bot da Kuro (`calc/scan.rs`).
//! - **Vitrine** (`calc/vitrine.rs`): a mesma build como um cartão, em imagem ou GIF.
//!
//! A conta é do `tethys-calc`; a ponte entre ela e o que a pessoa guardou é [`model`]. Times ficam em
//! `teams` e builds em `builds`, no `conta.db`.

pub mod bits;
mod buffs;
#[cfg(test)]
mod check;
pub mod draft;
mod echoes;
mod glance;
mod import;
mod measured;
mod meter;
pub mod model;
mod moves;
mod pick;
mod rotation;
mod scan;
mod stats;
mod team;
mod vitrine;

use super::teams::{SavedTeam, TeamsState, SLOTS};
use super::*;
use crate::app::{Action, Ctx, Store, View};
use crate::roster::{self, Roster};
use draft::{Draft, Saved, KEY_BUILDS};
use egui::{pos2, vec2, Id, Key, Modifiers};
use model::{Best, Focus, Lab, Person, Report};
use std::collections::BTreeMap;
use std::rc::Rc;
use tethys_calc::formula::Enemy;
use tethys_sync::model::{EchoSystem, Library};

const KEY_FOE: &str = "calc_foe";
const KEY_RIVAL: &str = "calc_rival";
const KEY_SHEET: &str = "calc_planilha";
/// Forma das builds guardadas. 2 = o eco principal mora no primeiro encaixe, como no jogo.
const KEY_BUILDS_V: &str = "builds_v";
/// Quanto a tela espera parada antes de procurar o teto e a melhor troca (s).
const CALM: f64 = 0.15;
/// Quanto dura cada aperto ao tocar a rotação (s).
const BEAT: f64 = 0.22;
/// Largura a partir da qual o time fica numa coluna ao lado da conta.
const WIDE: f32 = 940.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Page {
    #[default]
    Team,
    /// O cartão da build aberta.
    Show,
    Owned,
    When,
    New,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Tab {
    #[default]
    Moves,
    Rotation,
    Stats,
    Buffs,
}

const TABS: [(Tab, &str); 4] = [(Tab::Moves, "Golpes"), (Tab::Rotation, "Rotação"), (Tab::Stats, "Atributos"), (Tab::Buffs, "Bônus")];

/// O que dá para desfazer.
#[derive(Clone, PartialEq)]
struct Snap {
    teams: Vec<SavedTeam>,
    builds: Saved,
    foe: Enemy,
}

#[derive(Clone)]
struct Mark {
    snap: Snap,
    sel: usize,
    slot: usize,
}

#[derive(Clone, Copy)]
struct Play {
    t0: f64,
    /// Vaga que estava aberta antes de tocar.
    home: usize,
}

#[derive(Default)]
pub struct CalcState {
    crew: TeamsState,
    builds: Saved,
    saved_builds: Saved,
    foe: Enemy,
    saved_foe: Enemy,
    /// O inimigo da biblioteca escolhido de alvo. Não muda a conta: a fonte não traz a resistência dele.
    rival: Option<u32>,
    saved_rival: Option<u32>,
    /// O medidor mostra o que a planilha mediu, e não a conta.
    measured: bool,
    saved_measured: bool,
    page: Page,
    tab: Tab,
    /// Encaixe de eco aberto no editor.
    edit: Option<usize>,
    sheet: Option<pick::Sheet>,
    moves: moves::Open,
    rotation: rotation::Open,
    buffs: buffs::Open,
    echoes: echoes::Cache,
    lab: Lab,
    report: Option<Rc<Report>>,
    focus: Option<Rc<Focus>>,
    /// O último teto encontrado e de quem: continua à vista enquanto o novo não chega.
    best: Option<(u32, Best)>,
    seq: u64,
    /// Desde quando a conta está parada.
    calm_t0: f64,
    mark: Option<Mark>,
    past: Vec<Mark>,
    future: Vec<Mark>,
    /// A próxima mudança é de outra tela abrindo um time: não entra no desfazer.
    rebase: bool,
    play: Option<Play>,
    /// A rotação à vista. `None` = a que se repete, que é a última.
    lap: Option<usize>,
    pending_weapon: Option<u32>,
    import: import::Import,
    vitrine: vitrine::Vitrine,
    glance: glance::Cache,
}

/// Tudo o que os painéis leem e mudam num quadro.
pub(super) struct Work<'a> {
    pub lib: &'a Library,
    pub es: Option<&'a EchoSystem>,
    pub roster: &'a Roster,
    pub lab: &'a mut Lab,
    /// Quem está em cada vaga, com a build em uso.
    pub people: [Option<Person>; SLOTS],
    pub foe: Enemy,
    pub report: Rc<Report>,
    pub focus: Option<Rc<Focus>>,
    pub best: Option<Best>,
    /// Vaga aberta.
    pub slot: usize,
    /// A função de cada vaga, de onde sai a ordem de entrada.
    pub ranks: [u8; SLOTS],
    pub now: f64,
    pub reduced: bool,
    /// Até que passo a rotação já tocou, e quanto do seguinte.
    pub playing: Option<(usize, f32)>,
    /// Qual das rotações diferentes as abas mostram.
    pub lap: usize,
}

impl Work<'_> {
    pub fn me(&self) -> Option<&Person> {
        self.people[self.slot].as_ref()
    }
    pub fn me_mut(&mut self) -> Option<&mut Person> {
        self.people[self.slot].as_mut()
    }
    /// A posição de quem está aberto na conta (`None` sem ficha).
    pub fn who(&self) -> Option<usize> {
        self.report.who(self.me()?.id)
    }
    pub fn slot_of(&self, id: u32) -> Option<usize> {
        self.people.iter().position(|p| p.as_ref().is_some_and(|p| p.id == id))
    }
    pub fn name(&self, id: u32) -> &str {
        self.lib.resonator(id).map_or("—", |r| loc(&r.name))
    }
    pub fn tint(&self, id: u32) -> Color32 {
        self.lib.resonator(id).map_or(MUTED, |r| element_color(&element_key(self.lib, r)))
    }
    /// Muda o ajuste de uma peça da conta, onde quer que ela more ("1511:arma.1").
    pub fn tweak(&mut self, piece: &str, f: impl FnOnce(&mut tethys_calc::run::Tweak)) {
        let Some((id, code)) = piece.split_once(':') else { return };
        let Some(p) = id.parse().ok().and_then(|id: u32| self.slot_of(id)).and_then(|s| self.people[s].as_mut()) else { return };
        // O bônus posto à mão guarda o valor nele mesmo.
        let extra = code.strip_prefix("extra.").and_then(|n| n.parse::<u32>().ok());
        let mut t = p.d.tweaks.get(code).copied().unwrap_or_default();
        f(&mut t);
        if let (Some(n), Some(v)) = (extra, t.v) {
            if let Some(x) = p.d.extras.iter_mut().find(|x| x.id == n) {
                x.value = v;
            }
            t.v = None;
        }
        if t.is_empty() {
            p.d.tweaks.remove(code);
        } else {
            p.d.tweaks.insert(code.into(), t);
        }
    }
}

impl CalcState {
    /// De quem é a build aberta (o endereço `#build/<nome>`).
    pub fn open_id(&self) -> Option<u32> {
        self.crew.teams.get(self.crew.sel)?.slot(self.crew.slot)
    }

    fn arrive(&mut self) {
        self.page = Page::Team;
        self.sheet = None;
        self.import.close();
        self.edit = None;
        self.play = None;
        self.rebase = true;
    }

    /// Abre a build de alguém: no time em que ela está, ou sozinha.
    pub fn open(&mut self, ctx: &egui::Context, store: &Store, id: u32) {
        self.load(ctx, store);
        self.crew.start_build(id);
        self.arrive();
    }

    /// Abre um time pronto (o laço do Céu, a equipe de um guia).
    pub fn open_team(&mut self, ctx: &egui::Context, store: &Store, main: u32, mates: &[u32]) {
        self.load(ctx, store);
        self.crew.start_with_team(main, mates);
        self.arrive();
    }

    /// Começa um time com `id` de principal.
    pub fn new_team(&mut self, ctx: &egui::Context, store: &Store, id: u32) {
        self.load(ctx, store);
        self.crew.start_with(id);
        self.arrive();
    }

    /// Põe um inimigo da biblioteca de alvo do time aberto.
    pub fn face(&mut self, ctx: &egui::Context, store: &Store, monster: u32) {
        self.load(ctx, store);
        self.rival = Some(monster);
        if !self.crew.teams.is_empty() {
            self.arrive();
            // O alvo mora ao lado da conta, não da planilha.
            self.measured = false;
        }
    }

    /// Põe a arma na mão de quem a usa: alguém do time aberto, ou quem os guias mandam usar.
    pub fn try_weapon(&mut self, ctx: &egui::Context, store: &Store, weapon: u32) {
        self.load(ctx, store);
        let Some(lib) = store.library.clone() else { return };
        let Some(kind) = lib.weapon(weapon).map(|w| w.weapon_type_id) else { return };
        let fits = |id: &u32| lib.resonator(*id).is_some_and(|r| r.weapon_type_id == kind);
        let here = self.crew.teams.get(self.crew.sel).and_then(|t| (0..SLOTS).find(|s| t.slot(*s).as_ref().is_some_and(fits)));
        match here {
            Some(s) => self.crew.slot = s,
            None => {
                let likes = |id: u32| {
                    let d = store.detail(id)?;
                    guides::all(&d).iter().filter(|g| g.weapons.contains(&weapon)).map(|g| g.likes).max()
                };
                let roster = roster::get(ctx, store, 0.0);
                let best = lib.resonators.iter().filter(|r| r.weapon_type_id == kind).max_by_key(|r| (likes(r.id).is_some(), roster.has(r.id), likes(r.id), r.source_order));
                let Some(r) = best else { return };
                self.crew.start_build(r.id);
            }
        }
        self.arrive();
        self.pending_weapon = Some(weapon);
    }

    fn load(&mut self, ctx: &egui::Context, store: &Store) {
        let Some(lib) = store.library.clone() else { return };
        if !self.crew.load(ctx, &store.data_dir) {
            return;
        }
        let es = lib.echo_system.as_ref();
        self.builds = crate::user::get(ctx, KEY_BUILDS).unwrap_or_default();
        self.saved_builds = self.builds.clone();
        self.foe = crate::user::get(ctx, KEY_FOE).unwrap_or_default();
        self.saved_foe = self.foe;
        self.rival = crate::user::get(ctx, KEY_RIVAL).unwrap_or_default();
        self.saved_rival = self.rival;
        self.measured = crate::user::get(ctx, KEY_SHEET).unwrap_or_default();
        self.saved_measured = self.measured;
        let old = crate::user::get::<u32>(ctx, KEY_BUILDS_V).unwrap_or(1) < 2;
        self.builds.retain(|id, d| {
            tidy(d);
            let list: Vec<_> = store.detail(*id).map(|x| guides::all(&x).iter().filter(|g| !g.echoes.is_empty()).cloned().collect()).unwrap_or_default();
            // Antes de a build lembrar o guia, ela só podia ter saído do mais curtido.
            if d.guide.is_none() && d.base.is_some() {
                d.guide = list.first().map(|g| g.guide_id);
            }
            let guide = list.iter().find(|g| Some(g.guide_id) == d.guide).or(list.first().filter(|_| d.base.is_some()));
            if old {
                first_the_main(d, guide.and_then(|g| g.echoes.get(d.base.unwrap_or(0))).and_then(|e| e.main_echo));
            }
            // Versões antigas guardavam a build só de abrir um encaixe: igual à do guia não é sua.
            guide.is_none() || *d != model::fresh(&lib, es, guide)
        });
        if old {
            crate::user::set(ctx, KEY_BUILDS_V, &2u32);
        }
        self.mark = None;
        self.past.clear();
        self.future.clear();
        self.report = None;
        self.focus = None;
    }

    fn person(&self, ctx: &egui::Context, store: &Store, lib: &Library, lab: &mut Lab, id: u32) -> Person {
        let guides = lab.guides(store, id);
        let es = lib.echo_system.as_ref();
        match self.builds.get(&id) {
            Some(d) => {
                let guide = guides.iter().position(|g| Some(g.guide_id) == d.guide).or((d.base.is_some() && !guides.is_empty()).then_some(0));
                Person { id, d: d.clone(), guides, guide, mine: true }
            }
            None => {
                let want = guides::picked(ctx, id, &guides).map(|g| g.guide_id);
                let guide = guides.iter().position(|g| Some(g.guide_id) == want);
                let d = model::start(lib, es, guide.map(|i| &guides[i]), id);
                Person { id, d, guides, guide, mine: false }
            }
        }
    }

    /// Guarda o que mudou na build de alguém. Igual à do guia deixa de ser da pessoa e volta a
    /// acompanhar o guia.
    fn keep(&mut self, ctx: &egui::Context, lib: &Library, was: &Person, p: &Person) {
        if p.d == was.d {
            return;
        }
        let mut d = p.d.clone();
        tidy(&mut d);
        let g = p.guides.iter().find(|g| Some(g.guide_id) == d.guide);
        if let Some(g) = g.filter(|_| d.guide != was.d.guide) {
            guides::pick(ctx, p.id, &p.guides, g.guide_id);
        }
        if g.is_some() && d == model::fresh(lib, lib.echo_system.as_ref(), g) {
            self.builds.remove(&p.id);
        } else {
            self.builds.insert(p.id, d);
        }
    }

    fn snap(&self) -> Snap {
        Snap { teams: self.crew.teams.clone(), builds: self.builds.clone(), foe: self.foe }
    }

    /// Um passo de desfazer por gesto: arrastar um número conta como um só.
    fn remember(&mut self, ctx: &egui::Context) {
        let (sel, slot) = (self.crew.sel, self.crew.slot);
        let (teams, builds, foe) = (&self.crew.teams, &self.builds, self.foe);
        match &mut self.mark {
            Some(m) if m.snap.teams == *teams && m.snap.builds == *builds && m.snap.foe == foe => (m.sel, m.slot) = (sel, slot),
            Some(_) if !self.rebase => {
                if ctx.input(|i| i.pointer.any_down()) {
                    return;
                }
                let now = Mark { snap: self.snap(), sel, slot };
                if let Some(old) = self.mark.replace(now) {
                    self.past.push(old);
                }
                self.future.clear();
                if self.past.len() > 100 {
                    self.past.remove(0);
                }
            }
            _ => self.mark = Some(Mark { snap: self.snap(), sel, slot }),
        }
        self.rebase = false;
    }

    fn step_back(&mut self, forward: bool) {
        let from = if forward { &mut self.future } else { &mut self.past };
        let Some(m) = from.pop() else { return };
        self.crew.teams = m.snap.teams.clone();
        self.builds = m.snap.builds.clone();
        self.foe = m.snap.foe;
        (self.crew.sel, self.crew.slot) = (m.sel, m.slot);
        if let Some(now) = self.mark.replace(m) {
            if forward { self.past.push(now) } else { self.future.push(now) }
        }
        self.play = None;
        if self.page == Page::New && !self.crew.teams.is_empty() {
            self.page = Page::Team;
        }
    }

    fn persist(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.crew.persist(ctx);
        if self.builds != self.saved_builds {
            crate::user::set(ctx, KEY_BUILDS, &self.builds);
            self.saved_builds = self.builds.clone();
        }
        if self.foe != self.saved_foe {
            crate::user::set(ctx, KEY_FOE, &self.foe);
            self.saved_foe = self.foe;
        }
        if self.rival != self.saved_rival {
            crate::user::set(ctx, KEY_RIVAL, &self.rival);
            self.saved_rival = self.rival;
        }
        if self.measured != self.saved_measured {
            crate::user::set(ctx, KEY_SHEET, &self.measured);
            self.saved_measured = self.measured;
        }
    }

    fn go(&mut self, page: Page, now: f64) {
        self.page = page;
        self.sheet = None;
        self.import.close();
        self.play = None;
        if page == Page::When {
            self.crew.when_t0 = now;
        }
    }

    fn select(&mut self, team: usize, slot: usize) {
        if (self.crew.sel, self.crew.slot) != (team, slot) {
            (self.crew.sel, self.crew.slot) = (team, slot);
            self.edit = None;
            self.sheet = None;
            self.import.close();
            self.crew.query.clear();
        }
        if self.page != Page::Show {
            self.page = Page::Team;
        }
    }
}

/// Tira o que a tela cria só de abrir um lugar: sorteio vazio no fim, ajuste sem nada dentro.
fn tidy(d: &mut Draft) {
    for s in &mut d.slots {
        while s.subs.last().is_some_and(|x| x.key.is_empty()) {
            s.subs.pop();
        }
    }
    d.tweaks.retain(|_, t| !t.is_empty());
}

/// Builds de antes guardavam o eco principal no encaixe do custo dele. No jogo o bônus do eco só vale
/// no primeiro encaixe.
fn first_the_main(d: &mut Draft, main: Option<u32>) {
    if let Some(j) = main.and_then(|m| d.slots.iter().position(|s| s.echo == Some(m))) {
        d.slots[..=j].rotate_right(1);
    }
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState) {
    let Some(lib) = cx.store.library.clone() else {
        empty_page(ui, cx, "Oficina", "Biblioteca vazia", "A conta usa as fichas, os guias, as armas e os ecos que a sincronização baixa.");
        return;
    };
    let ctx = ui.ctx().clone();
    st.load(&ctx, cx.store);
    if let Some(m) = undo_take::<BTreeMap<u32, bool>>(&ctx, "roster_clear") {
        roster::replace_manual(&ctx, cx.store, &m);
    }
    if undo_take::<()>(&ctx, "calc").is_some() {
        st.step_back(false);
    }
    let roster = roster::get(&ctx, cx.store, cx.entered);
    let now = ui.input(|i| i.time);
    if st.crew.teams.is_empty() && matches!(st.page, Page::Team | Page::Show) {
        st.page = Page::New;
    }
    st.crew.sel = st.crew.sel.min(st.crew.teams.len().saturating_sub(1));
    st.crew.slot = st.crew.slot.min(SLOTS - 1);
    keyboard(&ctx, st, now);

    let full = ui.max_rect();
    let two_rows = full.width() < 760.0;
    let bar = Rect::from_min_size(full.min, vec2(full.width(), if two_rows { 92.0 } else { 54.0 }));
    let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
    top_bar(ui, cx, st, &lib, &roster, bar, two_rows, now);
    ui.painter().hline(full.x_range(), bar.bottom(), Stroke::new(1.0, LINE));
    ui.scope_builder(egui::UiBuilder::new().max_rect(body).scope_id(Id::unique("calc_body")), |ui| {
        ui.shrink_clip_rect(body);
        if st.page == Page::Team && !st.crew.teams.is_empty() {
            st.import.poll(&ctx, cx.store, &lib);
            if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                drop_veil(ui, "Solte para importar os ecos", "A imagem do /create, do bot da Kuro");
            }
        }
        match st.page {
            Page::Team | Page::Show => team_page(ui, cx, st, &lib, &roster, now),
            page => {
                egui::ScrollArea::vertical().id_salt(("calc_page", page as u8)).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    page_frame(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let done = match page {
                            Page::Owned => {
                                teams::roster_panel(ui, cx, &mut st.crew, &lib, &roster);
                                false
                            }
                            Page::When => teams::when_tab(ui, cx, &mut st.crew, &lib, &roster),
                            _ => teams::first_team(ui, cx, &mut st.crew, &lib, &roster),
                        };
                        if done {
                            if st.crew.teams.iter().all(|t| t.main.is_none()) && page == Page::When {
                                st.page = Page::New;
                            } else {
                                st.arrive();
                                st.rebase = false;
                            }
                        }
                    });
                });
            }
        }
    });
    st.remember(&ctx);
    st.persist(&ctx);
}

fn keyboard(ctx: &egui::Context, st: &mut CalcState, now: f64) {
    if ctx.text_edit_focused() {
        return;
    }
    let cmd = |m: Modifiers, k| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(m, k)));
    // Em "Quem eu tenho" o Ctrl+Z é do aviso daquela lista.
    if st.page != Page::Owned {
        if cmd(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || cmd(Modifiers::COMMAND, Key::Y) {
            st.step_back(true);
        } else if !st.past.is_empty() && cmd(Modifiers::COMMAND, Key::Z) {
            ui::undo_clear(ctx);
            st.step_back(false);
        }
    }
    if egui::Popup::is_any_open(ctx) {
        return;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        if st.sheet.as_ref().is_some_and(|s| !s.q.is_empty()) {
            if let Some(s) = &mut st.sheet {
                s.q.clear();
            }
        } else if !(st.page == Page::Show && st.vitrine.cancel()) && !st.import.close() && st.sheet.take().is_none() && st.play.take().is_none() && st.edit.take().is_none() && st.page != Page::Team && !st.crew.teams.is_empty() {
            st.go(Page::Team, now);
        }
    }
    if matches!(st.page, Page::Team | Page::Show) && st.sheet.is_none() && !st.import.is_open() && !st.vitrine.busy() && ctx.memory(|m| m.focused().is_none()) {
        let step = ctx.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
        if step != 0 && st.crew.teams.get(st.crew.sel).is_some_and(|t| t.slot(st.crew.slot).is_some()) {
            crate::motion::keyboard_on(ctx);
            let slot = (st.crew.slot as i32 + step).clamp(0, SLOTS as i32 - 1) as usize;
            st.select(st.crew.sel, slot);
        }
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if st.page == Page::Show {
                st.vitrine.toggle_play(ctx);
            } else {
                toggle_play(st, now);
            }
        }
    }
}

fn toggle_play(st: &mut CalcState, now: f64) {
    match st.play.take() {
        Some(p) => st.crew.slot = p.home,
        None if st.report.as_ref().is_some_and(|r| !r.run.steps.is_empty()) => {
            st.play = Some(Play { t0: now, home: st.crew.slot });
            st.edit = None;
        }
        None => {}
    }
}

// ---------------------------------------------------------------------------
// Barra de cima
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn top_bar(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, lib: &Library, roster: &Roster, bar: Rect, two_rows: bool, now: f64) {
    let m = side(ui) as f32;
    let (a, b) = if two_rows { bar.split_top_bottom_at_fraction(0.5) } else { (bar, bar) };
    let row = |ui: &mut egui::Ui, r: Rect, name: &str, right: bool| {
        let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
        ui.new_child(egui::UiBuilder::new().scope_id(Id::unique(("calc_bar", name))).max_rect(r.shrink2(vec2(m, 0.0))).layout(layout))
    };
    let mut c = row(ui, a, "title", false);
    c.spacing_mut().item_spacing.x = S3;
    // No celular a linha não cabe tudo: a barra do app já diz em que tela se está.
    if bar.width() >= 480.0 {
        c.label(theme::title("Oficina", FS_READOUT));
    }
    let has = !st.crew.teams.is_empty();
    let busy = st.vitrine.busy();
    if has {
        let sel = match st.page {
            Page::Team => Some(0),
            Page::Show => Some(1),
            _ => None,
        };
        let off = busy.then_some("Gravando");
        if let Some(i) = choice(&mut c, &Choice { id: "calc_page", labels: &["Montar", "Vitrine"], sel, height: 34.0, off, ..Default::default() }) {
            st.go(if i == 0 { Page::Team } else { Page::Show }, now);
        }
    }
    let title_right = c.min_rect().right();

    let mut c = row(ui, a, "tools", true);
    c.spacing_mut().item_spacing.x = S1;
    if st.page == Page::Show {
        people(&mut c, cx, st, lib, two_rows);
    } else if st.page != Page::Team && has {
        if pill_small(&mut c, &with_icon(theme::icon::X, if st.page == Page::New { "Voltar ao time" } else { "Fechar" }), Btn::Ghost, true).clicked() {
            st.go(Page::Team, now);
        }
    } else {
        if st.page == Page::Team && has {
            team_menu(&mut c, cx, st, lib, roster);
            star_btn(&mut c, st);
        }
        if icon_btn(&mut c, theme::icon::CLOCK, "Quando cada time fecha, pela agenda de banners", None, has).clicked() {
            st.go(Page::When, now);
        }
        if icon_btn(&mut c, theme::icon::USERS, "Quem eu tenho", None, true).clicked() {
            st.go(Page::Owned, now);
        }
    }
    let undo = st.page == Page::Team || st.page == Page::New;
    if undo && icon_btn(&mut c, theme::icon::ROTATE, "Desfazer (Ctrl+Y refaz)", Some("Ctrl+Z"), !st.past.is_empty()).clicked() {
        ui::undo_clear(c.ctx());
        st.step_back(false);
    }
    let tools_left = c.min_rect().left();

    let r = if two_rows { b } else { Rect::from_min_max(pos2(title_right + S4 - m, b.top()), pos2(tools_left - S3 + m, b.bottom())) };
    let mut c = row(ui, r, "teams", false);
    let mut go = None;
    egui::ScrollArea::horizontal().id_salt("calc_teams").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut c, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S1;
            for i in 0..st.crew.teams.len() {
                let star = st.crew.teams.len() > 1 && st.crew.star() == Some(i);
                if team_tab(ui, cx, lib, &st.crew.teams[i], st.page != Page::New && i == st.crew.sel, star).clicked() && !busy {
                    go = Some(i);
                }
            }
            if icon_btn(ui, theme::icon::PLUS, "Outro time", None, !busy).clicked() {
                st.go(Page::New, now);
            }
        });
    });
    if let Some(i) = go {
        let slot = if i == st.crew.sel { st.crew.slot } else { 0 };
        st.select(i, slot);
        st.play = None;
    }
}

/// Na Vitrine: de quem é o cartão. No cartão do time estão todas, e clicar leva ao de uma só.
fn people(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, lib: &Library, narrow: bool) {
    let t = st.crew.teams[st.crew.sel].clone();
    let team = st.vitrine.is_team(narrow);
    let mut go = None;
    // A linha corre da direita para a esquerda.
    for slot in (0..SLOTS).rev() {
        let Some(r) = t.slot(slot).and_then(|id| lib.resonator(id)) else { continue };
        let name = loc(&r.name);
        let on = team || slot == st.crew.slot;
        let g = ui.painter().layout_no_wrap(name.to_owned(), if on { bits::bold(FS_CONTROL) } else { bits::sans(FS_CONTROL) }, Color32::PLACEHOLDER);
        let size = if narrow { Vec2::splat(44.0) } else { vec2(5.0 + 26.0 + 8.0 + g.size().x + 11.0, 36.0) };
        let live = !st.vitrine.busy();
        let (rect, resp) = ui.allocate_exact_size(size, if live { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, live, on, format!("Cartão de {name}")));
        let hov = bits::wash(ui, &resp, rect, on);
        let c = if narrow { rect.center() } else { pos2(rect.left() + 5.0 + 13.0, rect.center().y) };
        avatar(ui, cx.store, Rect::from_center_size(c, Vec2::splat(26.0)), r.icon.as_deref(), with_alpha(element_color(&element_key(lib, r)), if on { 1.0 } else { 0.4 + 0.4 * hov }));
        if !narrow {
            ui.painter().galley(pos2(rect.left() + 39.0, rect.center().y - g.size().y / 2.0), g, if on { STAR } else { mix(MUTED, STAR, hov) });
        }
        if resp.clicked() {
            go = Some(slot);
        }
        if narrow {
            action_tip(resp, name, None);
        }
    }
    if let Some(slot) = go {
        st.select(st.crew.sel, slot);
        st.vitrine.person(narrow);
    }
}

/// Faz do time aberto o principal, o que o menu e as outras telas mostram.
fn star_btn(ui: &mut egui::Ui, st: &mut CalcState) {
    let sel = st.crew.sel;
    let on = st.crew.star() == Some(sel);
    let tip = if on { "Este é o time principal: o que aparece no menu e em Resonators" } else { "Tornar este o time principal" };
    let resp = icon_btn(ui, theme::icon::STAR, tip, None, true);
    if on {
        theme::paint_icon(ui.painter(), resp.rect.center(), theme::icon::STAR, 14.0, SIGNAL);
    }
    if resp.clicked() && !on {
        st.crew.set_star(sel);
    }
}

/// Um time guardado: os três rostos e, no aberto, o nome de quem comanda. O principal leva a estrela.
fn team_tab(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, t: &SavedTeam, on: bool, star: bool) -> Response {
    let who: Vec<&Resonator> = t.members().filter_map(|id| lib.resonator(id)).collect();
    let name = who.first().map_or("Time vazio", |r| loc(&r.name));
    // O último rosto termina em 20 + 17·(n − 1) + 12.
    let faces = who.len().max(1) as f32 * 17.0 + 16.0;
    let g = ui.painter().layout_no_wrap(name.to_owned(), bits::bold(FS_CONTROL), Color32::PLACEHOLDER);
    let k = ui.ctx().animate_bool_with_time(Id::unique(("calc_tab_w", t.main, t.mates)), on, if theme::reduced(ui.ctx()) { 0.0 } else { crate::motion::SETTLE });
    let (rect, resp) = ui.allocate_exact_size(vec2(faces + 8.0 + (g.size().x + 12.0) * k, 36.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("Time de {name}")));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = bits::wash(ui, &resp, rect, on);
    for (i, r) in who.iter().enumerate().rev() {
        let c = pos2(rect.left() + 20.0 + i as f32 * 17.0, rect.center().y);
        ui.painter().circle_filled(c, 14.0, if on { ACTIVE } else { BASE });
        avatar(ui, cx.store, Rect::from_center_size(c, Vec2::splat(24.0)), r.icon.as_deref(), with_alpha(element_color(&element_key(lib, r)), 0.5 + 0.5 * hov.max(k)));
    }
    if who.is_empty() {
        ui.painter().circle_stroke(pos2(rect.left() + 20.0, rect.center().y), 11.0, Stroke::new(1.0, LINE_STRONG));
    }
    if star {
        let c = pos2(rect.left() + 11.0, rect.top() + 9.0);
        ui.painter().circle_filled(c, 7.0, if on { ACTIVE } else { BASE });
        theme::paint_icon(ui.painter(), c, theme::icon::STAR, 10.0, SIGNAL);
    }
    if k > 0.01 {
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        p.galley(pos2(rect.left() + faces + 8.0, rect.center().y - g.size().y / 2.0), g, with_alpha(STAR, k));
    }
    let all = who.iter().map(|r| loc(&r.name)).collect::<Vec<_>>().join(", ");
    let all = if all.is_empty() { "Time vazio".to_owned() } else { all };
    action_tip(resp, &if star { format!("Time principal: {all}") } else { all }, None)
}

/// O que se faz com o time inteiro.
fn team_menu(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, lib: &Library, roster: &Roster) {
    let b = icon_btn(ui, theme::icon::ELLIPSIS, "Ações do time", None, true);
    let sel = st.crew.sel;
    let Some(t) = st.crew.teams.get(sel).cloned() else { return };
    let main = t.main.and_then(|m| lib.resonator(m));
    let rec = main.and_then(|m| cx.store.detail(m.id)).and_then(|d| d.team.clone());
    let guide: Vec<u32> = rec.as_ref().map(|r| r.slots.iter().map(|s| s.main).take(2).collect()).unwrap_or_default();
    let same = !guide.is_empty() && guide.iter().enumerate().all(|(k, g)| t.mates[k] == Some(*g));
    egui::Popup::menu(&b).width(270.0).show(|ui| {
        ui.set_width(270.0);
        let item = |ui: &mut egui::Ui, glyph: &str, text: &str, sub: &str, on: bool| menu_item(ui, glyph, text, sub, on).clicked();
        let names: Vec<&str> = guide.iter().filter_map(|g| lib.resonator(*g)).map(|r| loc(&r.name)).collect();
        let sub = if names.is_empty() { "Os guias não trazem time".into() } else { format!("Com {}", names.join(" e ")) };
        if item(ui, theme::icon::BOOK_OPEN, "Usar o time do guia", &sub, !guide.is_empty() && !same) {
            for (k, g) in guide.iter().enumerate() {
                st.crew.teams[sel].set(k + 1, Some(*g));
            }
        }
        let fill = main.map(|m| teams::best_owned(cx.store, roster, m.id, &t)).unwrap_or([None, None]);
        let changes = fill.iter().enumerate().any(|(k, f)| f.is_some() && *f != t.mates[k]);
        if item(ui, theme::icon::USERS, "Completar com quem eu tenho", "Os seus mais citados nos guias", changes) {
            for (k, f) in fill.iter().enumerate().filter(|(_, f)| f.is_some()) {
                st.crew.teams[sel].set(k + 1, *f);
            }
        }
        let members: Vec<u32> = t.members().collect();
        let tracked = !members.is_empty() && members.iter().all(|m| cx.farm.get(m).is_some_and(|p| p.tracked));
        if tracked {
            if item(ui, theme::icon::CHECK, "No plano de farm", "Abrir o plano", true) {
                cx.actions.push(Action::Go(View::Farm));
            }
        } else if item(ui, theme::icon::PLUS, "Pôr no plano de farm", "Marca o time todo", !members.is_empty()) {
            for m in &members {
                cx.farm.entry(*m).or_default().tracked = true;
            }
        }
        // O overlay só existe no programa instalado.
        if !cfg!(target_arch = "wasm32") && item(ui, theme::icon::PLAY, "Usar na Rotação ao vivo", "Leva o time para o overlay", !members.is_empty()) {
            cx.actions.push(Action::LiveTeam([t.main, t.mates[0], t.mates[1]]));
        }
        if item(ui, theme::icon::ROTATE, "Voltar à ordem automática", "Cura, suporte e dano, nessa ordem", t.turn.is_some()) {
            st.crew.teams[sel].turn = None;
        }
        if item(ui, theme::icon::COPY, "Duplicar o time", "Para comparar outra ideia", !members.is_empty()) {
            let mut x = t.clone();
            x.loose = false;
            x.star = false;
            st.crew.teams.insert(sel + 1, x);
            st.crew.sel = sel + 1;
        }
        if item(ui, theme::icon::X, "Apagar o time", "As builds continuam guardadas", true) {
            st.crew.teams.remove(sel);
            st.crew.sel = sel.saturating_sub(1);
            st.crew.slot = 0;
            st.edit = None;
            undo_offer(ui.ctx(), "calc", "Time apagado", ());
        }
    });
}

/// Linha de menu com ícone, nome e o que ela faz.
pub fn menu_item(ui: &mut egui::Ui, glyph: &str, text: &str, sub: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if sub.is_empty() { 34.0 } else { 46.0 }), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, text));
    let hov = if on { bits::wash(ui, &resp, r, false) } else { 0.0 };
    let a = if on { 1.0 } else { 0.4 };
    let p = ui.painter();
    theme::paint_icon(p, pos2(r.left() + 18.0, r.center().y), glyph, 15.0, with_alpha(mix(MUTED, STAR, hov), a));
    let y = if sub.is_empty() { r.center().y - 8.0 } else { r.top() + 6.0 };
    text_elided(p, pos2(r.left() + 38.0, y), text, bits::sans(FS_CONTROL), with_alpha(mix(TEXT, STAR, hov), a), r.width() - 46.0);
    if !sub.is_empty() {
        text_elided(p, pos2(r.left() + 38.0, r.top() + 25.0), sub, bits::sans(FS_LABEL), with_alpha(MUTED, a), r.width() - 46.0);
    }
    resp
}

// ---------------------------------------------------------------------------
// O time e a conta
// ---------------------------------------------------------------------------

fn team_page(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, lib: &Library, roster: &Roster, now: f64) {
    let ctx = ui.ctx().clone();
    let es = lib.echo_system.as_ref();
    let mut lab = st.take_lab(cx.store, lib);
    let t = st.crew.teams[st.crew.sel].clone();

    // A pessoa em cada vaga, com a build dela ou a do guia.
    let mut people: [Option<Person>; SLOTS] = Default::default();
    for (i, p) in people.iter_mut().enumerate() {
        *p = t.slot(i).filter(|id| lib.resonator(*id).is_some()).map(|id| st.person(&ctx, cx.store, lib, &mut lab, id));
    }
    if let Some(weapon) = st.pending_weapon.take() {
        if let Some(p) = &mut people[st.crew.slot] {
            let was = p.clone();
            draft::equip(&mut p.d, Some(weapon));
            st.keep(&ctx, lib, &was, p);
        }
    }
    if st.import.pending.as_ref().is_some_and(|x| t.slot(st.crew.slot) == Some(x.0)) {
        if let (Some((_, card, all)), Some(p)) = (st.import.pending.take(), &mut people[st.crew.slot]) {
            let was = p.clone();
            import::apply(&mut p.d, &card, es, all);
            st.keep(&ctx, lib, &was, p);
            undo_offer(&ctx, "calc", "Ecos importados", ());
        }
    }
    for p in people.iter().flatten() {
        lab.need(cx.store, lib, p.id, &p.d);
    }

    // As rotações, jogadas de novo só quando algo mudou.
    let ranks = teams::ranks(cx.store, &t);
    let order = t.order(ranks);
    let team = model::team_of(lib, es, roster, &lab.dex, st.foe, order.iter().filter_map(|i| people[*i].as_ref()));
    let report = match &st.report {
        Some(r) if r.team == team => r.clone(),
        _ => {
            st.seq += 1;
            st.calm_t0 = now;
            Rc::new(Report::new(&lab.dex, es, team, st.seq))
        }
    };
    st.report = Some(report.clone());

    let last = report.run.laps.len().saturating_sub(1);
    let lap = st.lap.unwrap_or(last).min(last);
    // Tocando: a lâmina aberta é a de quem está em campo.
    let mut playing = None;
    if let Some(p) = st.play {
        let at = ((now - p.t0) / BEAT).max(0.0);
        let n = report.steps(lap).len();
        if at as usize >= n + 3 || n == 0 {
            st.play = None;
            st.crew.slot = p.home;
        } else {
            let i = (at as usize).min(n - 1);
            if at as usize >= n {
                playing = Some((n, 0.0));
            } else {
                playing = Some((i, at.fract() as f32));
            }
            let id = report.run.members[report.steps(lap)[i].owner].id;
            if let Some(s) = people.iter().position(|x| x.as_ref().is_some_and(|x| x.id == id)) {
                st.crew.slot = s;
            }
            ctx.request_repaint();
        }
    }
    let slot = st.crew.slot;
    let focus = match (&st.focus, es, &people[slot]) {
        (Some(f), _, Some(p)) if f.seq == report.seq && f.id == p.id => Some(f.clone()),
        (_, Some(es), Some(p)) => {
            st.calm_t0 = now;
            Focus::new(&lab.dex, lib, es, &report, p).map(Rc::new)
        }
        _ => None,
    };
    st.focus = focus.clone();
    // O teto é a parte demorada: só com a tela parada.
    if let (Some(f), Some(es)) = (&focus, es) {
        if f.best.borrow().is_none() {
            let calm = now - st.calm_t0 >= CALM && !ctx.input(|i| i.pointer.any_down()) && st.play.is_none();
            if calm {
                f.search(es, &report);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
        }
        if let Some(b) = f.best.borrow().as_ref() {
            st.best = Some((f.id, b.clone()));
        }
    }
    let best = st.best.as_ref().filter(|b| people[slot].as_ref().is_some_and(|p| p.id == b.0)).map(|b| b.1.clone());

    let before = people.clone();
    let mut w = Work { lib, es, roster, lab: &mut lab, people, foe: st.foe, report, focus, best, slot, ranks, now, reduced: theme::reduced(&ctx), playing, lap };
    if st.page == Page::Show {
        vitrine::show(ui, cx, st, &mut w);
    } else {
        layout(ui, cx, st, &mut w);
    }

    st.foe = w.foe;
    let people = std::mem::take(&mut w.people);
    for (was, p) in before.iter().zip(&people) {
        if let (Some(was), Some(p)) = (was, p) {
            st.keep(&ctx, lib, was, p);
        }
    }
    st.lab = lab;
}

fn scroll(salt: impl std::hash::Hash + std::fmt::Debug) -> egui::ScrollArea {
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
}

fn layout(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let full = ui.max_rect();
    let importing = st.import.is_open() && w.me().is_some();
    let picking = st.sheet.is_some() || w.me().is_none();
    if full.width() >= WIDE {
        let lw = (full.width() * 0.235).clamp(290.0, 380.0).round();
        let left = Rect::from_min_size(full.min, vec2(lw, full.height()));
        let right = Rect::from_min_max(pos2(left.right(), full.top()), full.max);
        // Janela baixa: a coluna rola em vez de espremer a lâmina aberta.
        ui.scope_builder(egui::UiBuilder::new().max_rect(left).scope_id(Id::unique("calc_left")), |ui| {
            ui.shrink_clip_rect(left);
            scroll("calc_left_scroll").show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(lw, left.height().max(600.0)), Sense::hover());
                team::column(ui, cx, st, w, r);
            });
        });
        ui.painter().vline(left.right(), full.y_range(), Stroke::new(1.0, LINE));
        ui.scope_builder(egui::UiBuilder::new().max_rect(right).scope_id(Id::unique("calc_right")), |ui| {
            ui.shrink_clip_rect(right);
            if importing {
                import::show(ui, cx, st, w);
                return;
            }
            if picking {
                pick::show(ui, cx, st, w);
                return;
            }
            scroll(("calc_right_scroll", st.crew.sel)).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8, right: S5 as i8, top: S4 as i8, bottom: S5 as i8 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    sheet(ui, cx, st, w);
                });
            });
        });
        return;
    }
    if importing {
        import::show(ui, cx, st, w);
        return;
    }
    if picking && (st.sheet.is_some() || st.crew.teams[st.crew.sel].members().count() > 0) {
        pick::show(ui, cx, st, w);
        return;
    }
    scroll(("calc_one", st.crew.sel)).show(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(full.width(), 330.0 + team::more(w) + 2.0 * team::SHUT), Sense::hover());
        team::column(ui, cx, st, w, r);
        ui.painter().hline(full.x_range(), r.bottom(), Stroke::new(1.0, LINE));
        let m = side(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S4 as i8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if w.me().is_some() {
                sheet(ui, cx, st, w);
            } else {
                pick::people(ui, cx, st, w);
            }
        });
    });
}

/// O lado da conta: medidor, ecos e abas.
fn sheet(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let Some(id) = w.me().map(|p| p.id) else { return };
    if w.who().is_none() || w.report.run.kits[w.who().unwrap_or(0)].moves.is_empty() {
        let name = w.name(id).to_owned();
        bits::note(ui, &format!("A fonte ainda não publicou os golpes de {name}. A build fica guardada, mas não há dano para calcular."), SIGNAL);
        ui.add_space(S3);
    }
    meter::show(ui, cx, st, w);
    ui.add_space(S5);
    echoes::show(ui, cx, st, w);
    ui.add_space(S5);
    tabs(ui, st);
    ui.add_space(S4);
    let k = if w.reduced { 1.0 } else { ui.ctx().animate_value_with_time(Id::unique(("calc_tab_in", st.tab as u8)), 1.0, crate::motion::SETTLE) };
    crate::motion::with_opacity(ui, k, |ui| {
        ui.push_id((id, st.tab as u8), |ui| match st.tab {
            Tab::Moves => moves::show(ui, cx, st, w),
            Tab::Rotation => rotation::show(ui, cx, st, w),
            Tab::Stats => stats::show(ui, st, w),
            Tab::Buffs => buffs::show(ui, cx, st, w),
        });
    });
}

/// As quatro partes da conta: o traço corre de uma para a outra.
fn tabs(ui: &mut egui::Ui, st: &mut CalcState) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter().hline(area.x_range(), area.bottom() - 0.5, Stroke::new(1.0, LINE));
    let mut x = area.left();
    let mut line = None;
    for (tab, name) in TABS {
        let on = st.tab == tab;
        let g = ui.painter().layout_no_wrap(name.to_owned(), bits::bold(FS_BODY), Color32::PLACEHOLDER);
        let r = Rect::from_min_size(pos2(x, area.top()), vec2(g.size().x + 2.0 * S3, area.height()));
        x = r.right() + S1;
        let resp = ui.interact(r, Id::unique(("calc_tab", name)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), crate::motion::QUICK);
        let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
        ui.painter().galley(r.center() - g.size() / 2.0, g, mix(mix(MUTED, TEXT, hov), STAR, k));
        crate::motion::focus_ring(ui, &resp, r.shrink(2.0), R_CONTROL);
        if on {
            line = Some(r.x_range().shrink(S3));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            st.tab = tab;
        }
    }
    if let Some(l) = line {
        let t = if theme::reduced(ui.ctx()) || crate::motion::keyboard_nav(ui.ctx()) { 0.0 } else { 0.18 };
        // Guardado relativo à faixa: rolar ou redimensionar não faz o traço correr.
        let a = ui.ctx().animate_value_with_time(Id::unique("calc_tab_l"), l.min - area.left(), t) + area.left();
        let b = ui.ctx().animate_value_with_time(Id::unique("calc_tab_r"), l.max - area.left(), t) + area.left();
        ui.painter().hline(a..=b, area.bottom() - 1.0, Stroke::new(2.0, STAR));
    }
}

#[cfg(test)]
mod tests {
    use super::draft::{Slot, Sub};
    use super::*;

    #[test]
    fn eco_principal_vai_para_o_primeiro_encaixe() {
        let s = |e| Slot { echo: Some(e), ..Default::default() };
        let mut d = Draft { slots: vec![s(1), s(2), s(3), s(4)], ..Default::default() };
        first_the_main(&mut d, Some(3));
        assert_eq!(d.slots.iter().filter_map(|s| s.echo).collect::<Vec<_>>(), [3, 1, 2, 4]);
        // Já no lugar, ou eco que ela não usa: nada muda.
        let was = d.clone();
        first_the_main(&mut d, Some(3));
        first_the_main(&mut d, Some(9));
        first_the_main(&mut d, None);
        assert_eq!(d, was);
    }

    #[test]
    fn build_sem_o_que_a_tela_cria_sozinha() {
        let mut d = Draft { slots: vec![Slot { subs: vec![Sub { key: "8%".into(), value: Some(6.3) }, Sub::default()], ..Default::default() }], ..Default::default() };
        d.tweaks.insert("arma.0".into(), Default::default());
        tidy(&mut d);
        assert_eq!((d.slots[0].subs.len(), d.tweaks.len()), (1, 0));
    }

    #[test]
    fn desfazer_e_refazer_andam_um_gesto_por_vez() {
        let ctx = egui::Context::default();
        let mut st = CalcState::default();
        st.remember(&ctx);
        for level in [80, 70] {
            st.foe.level = level;
            st.remember(&ctx);
        }
        st.step_back(false);
        assert_eq!((st.foe.level, st.past.len(), st.future.len()), (80, 1, 1));
        st.step_back(true);
        assert_eq!((st.foe.level, st.past.len(), st.future.len()), (70, 2, 0));
        st.step_back(false);
        st.step_back(false);
        assert_eq!(st.foe.level, Enemy::default().level);
        // Mudar depois de voltar apaga o que havia para refazer.
        st.foe.level = 60;
        st.remember(&ctx);
        assert!(st.future.is_empty());
        // Abrir um time vindo de outra tela não é um passo.
        st.crew.start_with(5);
        st.arrive();
        st.remember(&ctx);
        assert_eq!(st.past.len(), 1);
    }
}
