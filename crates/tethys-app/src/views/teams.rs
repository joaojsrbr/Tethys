//! Equipes: monte times com quem você tem.
//!
//! - **Quem combina** vem só dos guias da comunidade na plataforma da Kuro (`TeamRec`): a
//!   porcentagem de um colega é a parte dos guias do principal que o leva. Nada é calculado a
//!   partir de habilidades (isso seria inventar).
//! - **Quem você tem** vem do `roster` (histórico de convocações, Rover e marcações suas).
//! - **Quando cada time fecha** cruza quem falta com a agenda de banners (só 5★ em destaque têm
//!   data; o resto fica em "sem data", nunca num palpite).
//!
//! Montar: a faixa dos times guardados, o **palco** (`stage`: o time como constelação, com as
//! três lâminas de arte e o trilho de sinergia) e a lista de quem pode entrar na vaga ativa.
//!
//! Os times ficam no `conta.db` (`user_kv`, chave `teams`).

mod stage;

use super::*;
use crate::app::{Action, Ctx, View};
use crate::motion::{ease_in_out, ease_out, progress};
use crate::roster::{self, Roster, Source};
use egui::{pos2, vec2, Align, Align2, FontId, Layout, Pos2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tethys_sync::convene::{Schedule, ScheduledBanner, When};
use tethys_sync::model::{Library, Resonator};

pub const KEY_TEAMS: &str = "teams";
/// Vagas de um time: o principal e dois colegas.
const SLOTS: usize = 3;
/// Entrada da aba (s).
const ENTER: f32 = 0.34;
/// Cascata da lista de baixo: duração de cada card, atraso entre cards e quantos cards atrasam.
const CASCADE: f32 = 0.30;
const CASCADE_STEP: f32 = 0.018;
const CASCADE_MAX: usize = 28;

/// Um time guardado. Vagas vazias são `None`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SavedTeam {
    pub main: Option<u32>,
    pub mates: [Option<u32>; 2],
}

impl SavedTeam {
    pub fn members(&self) -> impl Iterator<Item = u32> + '_ {
        self.main.into_iter().chain(self.mates.iter().flatten().copied())
    }
    fn slot(&self, i: usize) -> Option<u32> {
        if i == 0 { self.main } else { self.mates[i - 1] }
    }
    fn set(&mut self, i: usize, v: Option<u32>) {
        if i == 0 {
            self.main = v;
        } else {
            self.mates[i - 1] = v;
        }
    }
    fn full(&self) -> bool {
        self.main.is_some() && self.mates.iter().all(Option::is_some)
    }
}

/// Times guardados (para o Céu desenhar "Meus times").
pub fn saved(ctx: &egui::Context) -> Vec<SavedTeam> {
    crate::user::get(ctx, KEY_TEAMS).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Build,
    When,
}

#[derive(Default)]
pub struct TeamsState {
    loaded: Option<PathBuf>,
    teams: Vec<SavedTeam>,
    saved: Vec<SavedTeam>,
    sel: usize,
    /// Vaga que a lista de baixo preenche (0 = principal).
    slot: usize,
    tab: Tab,
    only_owned: bool,
    roster_open: bool,
    query: String,
    /// Filtros de "Quem você tem".
    roster_query: String,
    roster_els: Vec<u32>,
    roster_todo: bool,
    // --- Animação ---
    /// Entrada da aba atual e do time atual.
    tab_t0: f64,
    stage_t0: f64,
    shown_sel: Option<usize>,
    /// Quem está em cada vaga e desde quando (membro novo chega com um feixe de luz).
    slot_anim: [(Option<u32>, f64); SLOTS],
    /// Chave da lista de baixo e quando mudou (a lista entra em cascata).
    list_key: u64,
    list_t0: f64,
}

impl TeamsState {
    /// Abre a tela já montando um time com `id` como principal (vem do Céu).
    pub fn start_with(&mut self, ctx: &egui::Context, dir: &std::path::Path, id: u32) {
        self.load(ctx, dir);
        let i = match self.teams.iter().position(|t| t.main == Some(id)) {
            Some(i) => i,
            None => {
                self.teams.push(SavedTeam { main: Some(id), ..Default::default() });
                self.teams.len() - 1
            }
        };
        self.sel = i;
        self.slot = (1..SLOTS).find(|s| self.teams[i].slot(*s).is_none()).unwrap_or(1);
        self.tab = Tab::Build;
    }

    /// Abre a tela com um time novo já completo (o laço do Céu): `main` de principal e até dois
    /// colegas. Se o mesmo trio já existe, só o seleciona.
    pub fn start_with_team(&mut self, ctx: &egui::Context, dir: &std::path::Path, main: u32, mates: &[u32]) {
        self.load(ctx, dir);
        let mut t = SavedTeam { main: Some(main), ..Default::default() };
        for (k, m) in mates.iter().take(2).enumerate() {
            t.mates[k] = Some(*m);
        }
        let same = |a: &SavedTeam| {
            let mut x: Vec<u32> = a.mates.iter().flatten().copied().collect();
            let mut y: Vec<u32> = t.mates.iter().flatten().copied().collect();
            x.sort_unstable();
            y.sort_unstable();
            a.main == t.main && x == y
        };
        let i = match self.teams.iter().position(same) {
            Some(i) => i,
            None => {
                self.teams.push(t);
                self.teams.len() - 1
            }
        };
        self.sel = i;
        self.slot = (1..SLOTS).find(|s| self.teams[i].slot(*s).is_none()).unwrap_or(1);
        self.tab = Tab::Build;
    }

    fn load(&mut self, ctx: &egui::Context, dir: &std::path::Path) {
        if self.loaded.as_deref() == Some(dir) {
            return;
        }
        crate::user::init(ctx, dir);
        self.teams = saved(ctx);
        self.saved = self.teams.clone();
        self.loaded = Some(dir.to_path_buf());
        self.sel = 0;
        self.slot = 0;
    }
}

// ---------------------------------------------------------------------------
// Dados
// ---------------------------------------------------------------------------

/// Em quantos guias do principal `main` o colega `id` aparece: (vezes, guias).
fn presence(store: &Store, main: u32, id: u32) -> Option<(u32, u32)> {
    let d = store.detail(main)?;
    let t = d.team.as_ref()?;
    t.presence.iter().find(|p| p.0 == id).map(|p| (p.1, t.guides))
}

fn pct(seen: u32, of: u32) -> u32 {
    if of == 0 { 0 } else { ((seen as f32 / of as f32) * 100.0).round() as u32 }
}

fn en_name(r: &Resonator) -> &str {
    r.name.get("en").map(String::as_str).unwrap_or_default()
}

/// Dia/mês de um instante (UTC).
fn ddmm(unix: i64) -> String {
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}/{m:02}")
}

fn banner_label(b: &ScheduledBanner) -> String {
    if b.phase > 0 { format!("{} · fase {}", b.version, b.phase) } else { b.version.clone() }
}

/// Onde um Resonator que você não tem está na agenda, em uma frase curta.
fn when_text(sch: Option<&Schedule>, r: &Resonator, now: i64) -> String {
    let Some(sch) = sch else { return "agenda de banners ainda não baixada".into() };
    match sch.when(en_name(r), now) {
        When::Open(b) => match b.end {
            Some(e) => format!("em banner agora, até {}", ddmm(e)),
            None => "em banner agora".into(),
        },
        When::Next(b) => format!("volta em {} ({})", banner_label(b), ddmm(b.start)),
        When::Rerun(b) => format!("último banner em {}; reprise sem data", banner_label(b)),
        When::Unknown if r.rarity < 5 => "4★: sem data na agenda".into(),
        When::Unknown => "sem banner na agenda".into(),
    }
}

/// Para cada vaga de colega: quem você tem, mais citado nos guias do principal, para entrar no
/// lugar de uma vaga vazia ou de alguém que você não tem. `None` = a vaga fica como está.
fn best_owned(store: &Store, roster: &Roster, main: u32, t: &SavedTeam) -> [Option<u32>; 2] {
    let Some(rec) = store.detail(main).and_then(|d| d.team.clone()) else { return [None, None] };
    let mut taken: Vec<u32> = t.members().filter(|m| roster.has(*m)).collect();
    let mut out = [None, None];
    for k in 0..2 {
        if t.mates[k].is_some_and(|m| roster.has(m)) {
            continue;
        }
        if let Some((id, _)) = rec.presence.iter().find(|(id, _)| roster.has(*id) && !taken.contains(id) && *id != main) {
            out[k] = Some(*id);
            taken.push(*id);
        }
    }
    out
}

/// A troca sugerida para quem você não tem: o colega que você tem mais citado (e fora do time).
/// Quem você tem e pode ocupar a vaga de `missing`: só as alternativas que os guias dão para
/// AQUELA vaga (Time 1 ou Time 2). Antes era o colega mais citado de qualquer vaga, e o mesmo
/// nome (um sub-DPS) aparecia para trocar a curandeira e o sub-DPS. Sem alternativa sua para a
/// vaga, não há botão.
fn swap_for(store: &Store, roster: &Roster, main: u32, t: &SavedTeam, missing: u32) -> Option<(u32, u32, u32)> {
    let rec = store.detail(main).and_then(|d| d.team.clone())?;
    let taken: Vec<u32> = t.members().collect();
    let seen = |id: u32| rec.presence.iter().find(|p| p.0 == id).map_or(0, |p| p.1);
    rec.slots
        .iter()
        .chain(&rec.second)
        .filter(|s| s.main == missing || s.alternatives.contains(&missing))
        .flat_map(|s| std::iter::once(s.main).chain(s.alternatives.iter().copied()))
        .filter(|id| *id != missing && *id != main && roster.has(*id) && !taken.contains(id))
        .max_by_key(|id| seen(*id))
        .map(|id| (id, seen(id), rec.guides))
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState) {
    let Some(lib) = cx.store.library.clone() else {
        empty_page(ui, cx, "Equipes", "Biblioteca vazia", "Os times usam os Resonators e os guias que a sincronização baixa.");
        return;
    };
    st.load(ui.ctx(), &cx.store.data_dir);
    if let Some((i, t)) = undo_take::<(usize, SavedTeam)>(ui.ctx(), "team_delete") {
        st.sel = i.min(st.teams.len());
        st.teams.insert(st.sel, t);
        st.shown_sel = None;
    }
    if let Some(marks) = undo_take::<std::collections::BTreeMap<u32, bool>>(ui.ctx(), "roster_clear") {
        roster::replace_manual(ui.ctx(), cx.store, &marks);
    }
    if st.tab_t0 == 0.0 || st.tab_t0 < cx.entered {
        st.tab_t0 = ui.input(|i| i.time);
        st.shown_sel = None;
    }
    let roster = roster::get(ui.ctx(), cx.store, cx.entered);
    let reduced = theme::reduced(ui.ctx());
    egui::ScrollArea::vertical().id_salt("teams_scroll").auto_shrink([false, false]).show(ui, |ui| {
        page_frame(ui).show(ui, |ui| {
            header(ui, cx, st, &lib, &roster);
            ui.add_space(S4);
            // Troca de aba: o conteúdo sobe 10 px e acende.
            let k = if reduced { 1.0 } else { ease_out(progress(ui.ctx(), st.tab_t0, ENTER)) };
            ui.add_space(10.0 * (1.0 - k));
            crate::motion::with_opacity(ui, k, |ui| match st.tab {
                Tab::Build => build(ui, cx, st, &lib, &roster),
                Tab::When => when_tab(ui, cx, st, &lib, &roster),
            });
        });
    });
    if st.teams != st.saved {
        crate::user::set(ui.ctx(), KEY_TEAMS, &st.teams);
        st.saved = st.teams.clone();
    }
}

fn header(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    let total = lib.resonators.len();
    let have = roster.owned.len();
    let compact = theme::compact(ui.ctx());
    let roster_chip = |ui: &mut egui::Ui, st: &mut TeamsState| {
        let label = format!("Quem eu tenho · {have} de {total}");
        let resp = chip(ui, cx.store, st.roster_open, None, Some(if have > 0 { CALM } else { FAINT }), &label, None);
        if action_tip(resp, "Ver e ajustar quem você tem", None).clicked() {
            st.roster_open = !st.roster_open;
        }
    };
    let tabs = |ui: &mut egui::Ui, st: &mut TeamsState| {
        let closing = st.teams.iter().filter(|t| t.full() && t.members().all(|m| roster.has(m))).count();
        let when = if st.teams.is_empty() { "Quando cada time fecha".to_string() } else { format!("Quando fecha · {closing}/{}", st.teams.len()) };
        let cur = if st.tab == Tab::Build { 0 } else { 1 };
        if let Some(i) = segmented(ui, "tab", &["Montar", &when], cur) {
            st.tab = if i == 0 { Tab::Build } else { Tab::When };
            st.tab_t0 = ui.input(|i| i.time);
            st.shown_sel = None;
        }
    };
    page_header(ui, "Equipes", "Monte times com quem você já tem. Colegas e porcentagens vêm dos guias da comunidade (Kuro).", |ui| {
        // No desktop as ações entram da direita para a esquerda.
        if compact {
            tabs(ui, st);
            roster_chip(ui, st);
        } else {
            roster_chip(ui, st);
            tabs(ui, st);
        }
    });
    // "Quem você tem" abre e fecha com fade (a altura acompanha o conteúdo).
    let k = ui.ctx().animate_bool_with_time(egui::Id::unique("teams_roster_open"), st.roster_open, crate::motion::SETTLE);
    if k > 0.0 {
        ui.add_space(S3 * k);
        crate::motion::with_opacity(ui, ease_out(k), |ui| roster_panel(ui, cx, st, lib, roster));
    }
}

// ---------------------------------------------------------------------------
// Quem você tem
// ---------------------------------------------------------------------------

fn roster_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    // "Falta marcar": não consta como seu e você ainda não disse nada sobre ele.
    let todo = |r: &Resonator| !roster.has(r.id) && !roster.manual.contains_key(&r.id);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::title("Quem você tem", FS_PANEL_TITLE));
            ui.label(RichText::new(format!("{} de {}", roster.owned.len(), lib.resonators.len())).monospace().color(FAINT));
            if !roster.manual.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let n = roster.manual.len();
                    if action_tip(link(ui, "Tirar minhas marcações"), "Volta ao que o histórico de convocações diz", None).clicked() {
                        undo_offer(ui.ctx(), "roster_clear", plural(n, "marcação tirada", "marcações tiradas"), roster.manual.clone());
                        roster::clear_manual(ui.ctx(), cx.store);
                    }
                });
            }
        });
        ui.label(
            RichText::new("O histórico de convocações já conta, e o Rover vem com a conta. Clique para marcar quem veio de outro jeito (evento, missão, antes do histórico) ou para tirar alguém.")
                .color(MUTED)
                .size(FS_LABEL),
        );
        if let Some(e) = &roster.error {
            ui.label(RichText::new(format!("Não deu para ler o histórico: {e}")).color(LAMENT).size(FS_LABEL));
        }
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            search_field(ui, &mut st.roster_query, "Buscar nome", 180.0);
            for e in &lib.elements {
                let sel = st.roster_els.contains(&e.id);
                if chip(ui, cx.store, sel, e.icon.as_deref(), None, loc(&e.name), None).clicked() {
                    if sel {
                        st.roster_els.retain(|x| *x != e.id);
                    } else {
                        st.roster_els.push(e.id);
                    }
                }
            }
            let n = lib.resonators.iter().filter(|r| todo(r)).count();
            let resp = chip(ui, cx.store, st.roster_todo, None, None, "Falta marcar", Some(n));
            if action_tip(resp, "Só quem não consta como seu e você ainda não marcou", None).clicked() {
                st.roster_todo = !st.roster_todo;
            }
        });
        ui.add_space(S3);
        let q = fold(st.roster_query.trim());
        let mut list: Vec<&Resonator> = lib
            .resonators
            .iter()
            .filter(|r| q.is_empty() || fold(loc(&r.name)).contains(&q) || fold(en_name(r)).contains(&q))
            .filter(|r| st.roster_els.is_empty() || st.roster_els.contains(&r.element_id))
            .filter(|r| !st.roster_todo || todo(r))
            .collect();
        list.sort_by_key(|r| (std::cmp::Reverse(r.rarity), r.source_order));
        if list.is_empty() {
            let (title, body) = if st.roster_todo && q.is_empty() && st.roster_els.is_empty() {
                ("Tudo marcado", "Todos os Resonators já têm resposta: seus ou marcados como não.")
            } else {
                ("Ninguém nesse filtro", "Nenhum Resonator passa na busca e nos filtros escolhidos.")
            };
            if empty_filtered(ui, title, body) {
                st.roster_query.clear();
                st.roster_els.clear();
                st.roster_todo = false;
            }
            return;
        }
        let w = fill_width(ui.available_width(), 104.0, S2);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            for r in list {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 92.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let has = roster.has(r.id);
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let on = ui.ctx().animate_bool_with_time(resp.id.with("has"), has, crate::motion::SETTLE);
                let p = ui.painter();
                p.rect_filled(rect, R_CONTROL, with_alpha(STAR, 0.04 * hov));
                let ar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 26.0), Vec2::splat(42.0 + 2.0 * hov));
                let ring = mix(LINE, element_color(&element_key(lib, r)), on);
                p.circle_filled(ar.center(), ar.width() / 2.0, CONTROL);
                if let Some(i) = &r.icon {
                    let tint = mix(with_alpha(Color32::from_gray(150), 0.45), Color32::WHITE, on);
                    paint_round_image(ui.ctx(), ui.painter(), &cx.store.asset_uri(i), ar, tint);
                }
                let p = ui.painter();
                p.circle_stroke(ar.center(), ar.width() / 2.0, Stroke::new(1.0 + 0.5 * on, ring));
                if on > 0.01 {
                    let c = ar.right_bottom() - vec2(5.0, 5.0);
                    p.circle_filled(c, 6.5 * ease_out(on), CALM);
                    crate::theme::paint_icon(p, c, crate::theme::icon::CHECK, (9.0 * on).max(1.0), ON_SKY);
                }
                // Centralizados sob o retrato (o nome comprido encosta à esquerda e reticencia).
                let line = |y: f32, text: &str, size: f32, color: Color32| {
                    let max = rect.width() - 8.0;
                    let font = FontId::proportional(size);
                    let tw = p.layout_no_wrap(text.to_owned(), font.clone(), color).size().x.min(max);
                    text_elided(p, pos2(rect.center().x - tw / 2.0, y), text, font, color, max + 1.0);
                };
                line(rect.top() + 52.0, loc(&r.name), FS_LABEL, mix(MUTED, TEXT, on));
                if let Some(s) = roster.source(r.id) {
                    line(rect.top() + 70.0, s.label(), FS_LABEL - 1.0, FAINT);
                }
                let tip = if has { "Clique: não tenho" } else { "Clique: tenho" };
                if action_tip(resp, tip, None).clicked() {
                    let natural = roster.history.contains(&r.id) || roster.rover.contains(&r.id);
                    let want = !has;
                    let v = if want == natural { None } else { Some(want) };
                    roster::set_manual(ui.ctx(), cx.store, r.id, v);
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Primeiro time
// ---------------------------------------------------------------------------

/// Um time de guia pronto para abrir: o Resonator e os titulares do guia mais curtido dele.
#[derive(Clone, Debug, PartialEq)]
struct Starter {
    ids: [u32; SLOTS],
    likes: u32,
}

/// Do mais perto de fechar ao mais longe: quantos dos três você tem, depois se o principal é seu,
/// depois as curtidas do guia. O mesmo trio aparece uma vez só, com o principal mais bem colocado.
fn rank_starters(mut all: Vec<Starter>, has: impl Fn(u32) -> bool) -> Vec<Starter> {
    let owned = |s: &Starter| s.ids.iter().filter(|id| has(**id)).count();
    all.sort_by_key(|s| (std::cmp::Reverse(owned(s)), !has(s.ids[0]), std::cmp::Reverse(s.likes), s.ids[0]));
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|s| {
        let mut trio = s.ids;
        trio.sort_unstable();
        seen.insert(trio)
    });
    all
}

fn starters(store: &Store, lib: &Library, roster: &Roster) -> Vec<Starter> {
    let all = lib.resonators.iter().filter_map(|r| {
        let d = store.detail(r.id)?;
        let t = d.team.as_ref()?;
        let [a, b] = [t.slots.first()?.main, t.slots.get(1)?.main];
        let known = a != b && ![a, b].contains(&r.id) && lib.resonator(a).is_some() && lib.resonator(b).is_some();
        known.then_some(Starter { ids: [r.id, a, b], likes: t.likes })
    });
    rank_starters(all.collect(), |id| roster.has(id))
}

/// Sem time guardado: times dos guias prontos para abrir e ajustar, e a saída para montar do zero.
fn first_team(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    let list = starters(cx.store, lib, roster);
    let mut blank = false;
    if list.is_empty() {
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_state(ui, "Nenhum time ainda", "Escolha o principal e depois os dois colegas. Esta biblioteca não trouxe os times dos guias da Kuro.");
            ui.add_space(S3);
            blank = pill(ui, &with_icon(theme::icon::PLUS, "Montar um time"), Btn::Primary, true).clicked();
        });
    } else {
        // O Rover vem com a conta: só ele não diz quem a pessoa tem.
        let knows = roster.owned.len() > roster.rover.len();
        let sub = if knows { "Os mais perto de fechar com quem você tem vêm primeiro. Abra um e troque quem quiser." } else { "Do guia mais curtido de cada Resonator. Marque em “Quem eu tenho” quem é seu e a ordem se ajusta." };
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                blank = pill(ui, &with_icon(theme::icon::PLUS, "Montar do zero"), Btn::Ghost, true).clicked();
                ui.add_space(S3);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(theme::title("Comece por um time dos guias", FS_PANEL_TITLE));
                    ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
                });
            });
        });
        ui.add_space(S3);
        let avail = ui.available_width();
        let cols = fill_cols(avail, 320.0, S3) as usize;
        // Sem fileira pela metade: 12 cards arredondados para baixo na conta das colunas.
        let shown = list.len().min(12);
        let shown = if shown >= cols { shown / cols * cols } else { shown };
        let w = fill_width(avail, 320.0, S3);
        let mut grid = crate::motion::Grid::begin(ui, "teams_first", crate::motion::key_of(list[..shown].iter().map(|s| s.ids[0] as u64)));
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S3);
            for s in &list[..shown] {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 250.0), Sense::click());
                let (r, a) = grid.item(s.ids[0] as u64, rect);
                if ui.is_rect_visible(rect) {
                    let (hov, _, r) = crate::motion::card(ui, &resp, r);
                    crate::motion::with_opacity(ui, a, |ui| starter_card(ui, cx.store, lib, roster, s, knows, r, hov));
                    crate::motion::focus_ring(ui, &resp, r, R_PANEL);
                }
                let name = lib.resonator(s.ids[0]).map_or("—", |r| loc(&r.name));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Abrir o time de {name}")));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some(s.ids);
                }
            }
        });
        grid.end(ui.ctx());
        if let Some([main, a, b]) = pick {
            st.start_with_team(ui.ctx(), &cx.store.data_dir, main, &[a, b]);
        }
    }
    if blank {
        st.teams.push(SavedTeam::default());
        st.sel = 0;
        st.slot = 0;
    }
}

/// O trio em três lâminas (o principal mais larga) e, embaixo, de quem é o time e quem falta.
/// Quem a pessoa não tem fica apagado.
#[allow(clippy::too_many_arguments)]
fn starter_card(ui: &egui::Ui, store: &Store, lib: &Library, roster: &Roster, s: &Starter, knows: bool, rect: Rect, hov: f32) {
    let p = ui.painter();
    let who: Vec<&Resonator> = s.ids.iter().filter_map(|id| lib.resonator(*id)).collect();
    let Some(main) = who.first() else { return };
    let tint = element_color(&element_key(lib, main));
    p.rect(rect, R_PANEL, mix(PANEL, CONTROL, hov), Stroke::new(1.0, mix(LINE, with_alpha(tint, 0.8), hov)), egui::StrokeKind::Inside);
    let foot = 62.0;
    let art = Rect::from_min_max(rect.min + Vec2::splat(5.0), pos2(rect.right() - 5.0, rect.bottom() - foot));
    let gap = 3.0;
    let main_w = ((art.width() - 2.0 * gap) * 0.44).floor();
    let mate_w = (art.width() - 2.0 * gap - main_w) / 2.0;
    let mut x = art.left();
    for (k, r) in who.iter().enumerate() {
        let w = if k == 0 { main_w } else { mate_w };
        let blade = Rect::from_min_size(pos2(x, art.top()), vec2(w, art.height()));
        x += w + gap;
        let dim = if knows && !roster.has(r.id) { 0.42 + 0.3 * hov } else { 1.0 };
        p.rect_filled(blade, R_CONTROL, SHELL);
        let pic = store.detail(r.id).and_then(|d| d.art.card.clone());
        match pic {
            // O rosto fica no terço de cima da arte de corpo.
            Some(a) => {
                crate::assets::paint(p, &store.asset_uri(&a), blade, crate::assets::Fit::Cover, vec2(0.5, 0.10), R_CONTROL as f32, with_alpha(Color32::WHITE, dim));
            }
            // Sem arte de corpo na fonte: o retrato preenche a lâmina toda, em vez de um quadrado solto.
            None => {
                if let Some(i) = &r.icon {
                    crate::assets::paint(p, &store.asset_uri(i), blade, crate::assets::Fit::Cover, vec2(0.5, 0.5), R_CONTROL as f32, with_alpha(Color32::WHITE, dim));
                }
            }
        }
    }
    let (tx, tw) = (rect.left() + S3, rect.width() - 2.0 * S3);
    let missing: Vec<&str> = who.iter().filter(|r| !roster.has(r.id)).map(|r| loc(&r.name)).collect();
    let (status, sc) = if !knows {
        (plural(s.likes, "curtida", "curtidas"), FAINT)
    } else if missing.is_empty() {
        ("você tem os três".to_owned(), CALM)
    } else {
        (format!("falta {}", if missing.len() < 3 { missing.join(" e ") } else { "o trio".to_owned() }), MUTED)
    };
    let sg = p.layout_no_wrap(status, FontId::proportional(FS_LABEL), sc);
    let y1 = rect.bottom() - foot + S3;
    // O estado ao lado do nome quando cabe; senão ele cede e aparece embaixo, no lugar dos colegas.
    let name_w = p.layout_no_wrap(loc(&main.name).to_owned(), FontId::new(FS_BODY, theme::strong()), STAR).size().x;
    let beside = name_w + S3 + sg.size().x <= tw;
    text_elided(p, pos2(tx, y1), loc(&main.name), FontId::new(FS_BODY, theme::strong()), mix(TEXT, STAR, hov), tw);
    let mates = format!("com {}", who[1..].iter().map(|r| loc(&r.name)).collect::<Vec<_>>().join(" e "));
    if beside {
        p.galley(pos2(rect.right() - S3 - sg.size().x, y1 + 2.0), sg, sc);
        text_elided(p, pos2(tx, y1 + 21.0), &mates, FontId::proportional(FS_LABEL), MUTED, tw);
    } else {
        p.galley(pos2(tx, y1 + 21.0), sg, sc);
    }
}

// ---------------------------------------------------------------------------
// Montar
// ---------------------------------------------------------------------------

fn build(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    // Sem time, a faixa só teria o "+ Novo time" tracejado: o estado vazio já traz o botão.
    if !st.teams.is_empty() {
        team_strip(ui, cx, st, lib, roster);
        ui.add_space(S4);
    }
    if st.teams.is_empty() {
        first_team(ui, cx, st, lib, roster);
        return;
    }
    st.sel = st.sel.min(st.teams.len() - 1);
    let now_t = ui.input(|i| i.time);
    if st.shown_sel != Some(st.sel) {
        // Troca de time (ou volta à tela): o palco entra de novo; as vagas não fazem o feixe.
        st.shown_sel = Some(st.sel);
        st.stage_t0 = now_t;
        for i in 0..SLOTS {
            st.slot_anim[i] = (st.teams[st.sel].slot(i), -10.0);
        }
    }
    let now = crate::views::convene::now_unix();
    let (sch, _) = crate::views::convene::schedule(ui.ctx(), &cx.store.data_dir);
    let delete = stage::stage(ui, cx, st, lib, roster, sch.as_deref(), now);
    ui.add_space(S5);
    candidates(ui, cx, st, lib, roster, sch.as_deref(), now);
    if delete {
        let t = st.teams.remove(st.sel);
        if t.members().next().is_some() {
            let text = match t.main.and_then(|m| lib.resonator(m)) {
                Some(r) => format!("Time de {} apagado", loc(&r.name)),
                None => "Time apagado".to_string(),
            };
            undo_offer(ui.ctx(), "team_delete", text, (st.sel, t));
        }
        st.sel = st.sel.saturating_sub(1);
        st.slot = 0;
        st.shown_sel = None;
    }
}

/// Os times guardados: número, o trio sobreposto, o nome do principal e quantos você tem.
fn team_strip(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    let mut new = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for (i, t) in st.teams.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(232.0, 60.0), Sense::click());
            let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), i == st.sel, crate::motion::SETTLE);
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let main = t.main.and_then(|m| lib.resonator(m));
            let tint = main.map_or(LINE_STRONG, |r| element_color(&element_key(lib, r)));
            let r = rect.translate(vec2(0.0, -2.0 * hov));
            let p = ui.painter();
            p.rect(r, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, on), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(tint, 0.7), on)), egui::StrokeKind::Inside);
            if on > 0.0 {
                crate::backdrop::radial(p, pos2(r.left() + 58.0, r.center().y), vec2(70.0, 40.0), with_alpha(tint, 0.16 * on));
            }
            p.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, format!("{:02}", i + 1), FontId::monospace(FS_LABEL), mix(FAINT, STAR, on));
            // Trio: colegas atrás, o principal na frente.
            let cy = r.center().y;
            for (k, m) in t.mates.iter().enumerate().rev() {
                let c = pos2(r.left() + 66.0 + 18.0 * (k as f32 + 1.0), cy + 5.0);
                let mr = Rect::from_center_size(c, Vec2::splat(26.0));
                match m.and_then(|m| lib.resonator(m)) {
                    Some(x) => avatar(ui, cx.store, mr, x.icon.as_deref(), if roster.has(x.id) { LINE_STRONG } else { with_alpha(LINE, 0.6) }),
                    None => dashed_rect(ui.painter(), mr.shrink(2.0), Stroke::new(1.0, LINE_STRONG)),
                }
            }
            let ar = Rect::from_center_size(pos2(r.left() + 54.0, cy), Vec2::splat(36.0));
            match main {
                Some(x) => avatar(ui, cx.store, ar, x.icon.as_deref(), tint),
                None => {
                    ui.painter().circle_stroke(ar.center(), 17.0, Stroke::new(1.0, LINE_STRONG));
                    ui.painter().text(ar.center(), Align2::CENTER_CENTER, "+", FontId::proportional(16.0), FAINT);
                }
            }
            let tx = r.left() + 132.0;
            let p = ui.painter();
            text_elided(p, pos2(tx, cy - 16.0), main.map_or("Sem principal", |x| loc(&x.name)), FontId::new(FS_CONTROL, theme::strong()), if main.is_some() { STAR } else { FAINT }, r.right() - tx - 10.0);
            // Três tracinhos: verde = você tem, cinza = falta, apagado = vaga aberta.
            for k in 0..SLOTS {
                let seg = Rect::from_min_size(pos2(tx + k as f32 * 16.0, cy + 8.0), vec2(12.0, 3.0));
                let c = match t.slot(k) {
                    Some(m) if roster.has(m) => CALM,
                    Some(_) => MUTED,
                    None => with_alpha(LINE_STRONG, 0.6),
                };
                p.rect_filled(seg, 1.5, c);
            }
            let have = t.members().filter(|m| roster.has(*m)).count();
            p.text(pos2(tx + 52.0, cy + 9.5), Align2::LEFT_CENTER, format!("{have}/3"), FontId::monospace(FS_LABEL - 1.0), FAINT);
            if resp.clicked() && i != st.sel {
                st.sel = i;
                st.slot = (0..SLOTS).find(|s| st.teams[i].slot(*s).is_none()).unwrap_or(0);
            }
        }
        let (rect, resp) = ui.allocate_exact_size(vec2(132.0, 60.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter();
        p.rect_filled(rect, R_PANEL, with_alpha(STAR, 0.03 * hov));
        dashed_rect(p, rect.shrink(1.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.6), hov)));
        p.text(rect.center(), Align2::CENTER_CENTER, "+  Novo time", FontId::proportional(FS_CONTROL), mix(MUTED, STAR, hov));
        if resp.clicked() {
            new = true;
        }
    });
    if new {
        st.teams.push(SavedTeam::default());
        st.sel = st.teams.len() - 1;
        st.slot = 0;
    }
}

/// A lista de baixo: quem pode entrar na vaga ativa. Para colegas, na ordem dos guias do principal.
fn candidates(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster, sch: Option<&Schedule>, now: i64) {
    let t = st.teams[st.sel].clone();
    let main = t.main.and_then(|m| lib.resonator(m));
    let picking_main = st.slot == 0 || main.is_none();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let title = match (picking_main, main) {
                (true, _) => "Escolha o principal".to_string(),
                (false, Some(m)) => format!("Colega {} para {}", st.slot, loc(&m.name)),
                _ => String::new(),
            };
            ui.label(theme::title(title, FS_PANEL_TITLE));
            let sub = if picking_main { "Quem você tem vem primeiro." } else { "Na ordem dos guias. % = parte dos guias do principal que leva esse colega." };
            ui.label(RichText::new(sub).color(FAINT).size(FS_LABEL));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            if chip(ui, cx.store, st.only_owned, None, Some(CALM), "Só quem eu tenho", None).clicked() {
                st.only_owned = !st.only_owned;
            }
            // Com "Quem eu tenho" aberto, o "/" é da busca de lá: duas não brigam pela tecla.
            if st.roster_open {
                ui.add(egui::TextEdit::singleline(&mut st.query).hint_text("Buscar nome").desired_width(180.0));
            } else {
                search_field(ui, &mut st.query, "Buscar nome", 180.0);
            }
        });
    });
    ui.add_space(S3);
    let q = fold(st.query.trim());
    let mut list: Vec<(&Resonator, Option<(u32, u32)>)> = lib
        .resonators
        .iter()
        .filter(|r| !st.only_owned || roster.has(r.id))
        .filter(|r| q.is_empty() || fold(loc(&r.name)).contains(&q) || fold(en_name(r)).contains(&q))
        .map(|r| (r, if picking_main { None } else { main.and_then(|m| presence(cx.store, m.id, r.id)) }))
        .collect();
    if picking_main {
        list.sort_by_key(|(r, _)| (!roster.has(r.id), std::cmp::Reverse(r.rarity), r.source_order));
    } else {
        list.retain(|(r, _)| Some(r.id) != t.main);
        list.sort_by_key(|(r, p)| (p.is_none(), std::cmp::Reverse(p.map_or(0, |p| p.0)), !roster.has(r.id), r.source_order));
    }
    // A lista entra em cascata quando muda o que ela responde (vaga, time, filtro, busca).
    let key = crate::motion::key_of([st.sel as u64, st.slot as u64, st.only_owned as u64, picking_main as u64, t.main.unwrap_or(0) as u64, list.len() as u64]);
    let now_t = ui.input(|i| i.time);
    if key != st.list_key {
        st.list_key = key;
        st.list_t0 = now_t;
    }
    if list.is_empty() {
        let body = if st.only_owned { "Ninguém que você tem passa nesse filtro." } else { "Nenhum Resonator com esse nome." };
        if empty_filtered(ui, "Nada encontrado", body) {
            st.query.clear();
            st.only_owned = false;
        }
        return;
    }
    let reduced = theme::reduced(ui.ctx());
    let w = fill_width(ui.available_width(), 128.0, S2);
    let h = (w * 1.34).round();
    let members: Vec<u32> = t.members().collect();
    let mut picked: Option<u32> = None;
    let mut animating = false;
    let mut keys = ListKeys::begin(ui, "teams_pick");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for (n, (r, pres)) in list.into_iter().enumerate() {
            let (slot, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            keys.item(ui, r.id, &resp);
            if !ui.is_rect_visible(slot) {
                continue;
            }
            let k = if reduced { 1.0 } else { ease_in_out(((now_t - st.list_t0) as f32 - CASCADE_STEP * n.min(CASCADE_MAX) as f32) / CASCADE) };
            if k < 1.0 {
                animating = true;
            }
            if k <= 0.0 {
                continue;
            }
            let (hov, grow, rect) = crate::motion::card(ui, &resp, slot);
            let rect = rect.translate(vec2(0.0, 12.0 * (1.0 - k) - 3.0 * hov));
            let has = roster.has(r.id);
            let in_team = members.contains(&r.id);
            crate::motion::with_opacity(ui, k, |ui| {
                let ec = element_color(&element_key(lib, r));
                let p = ui.painter();
                if hov > 0.0 {
                    crate::backdrop::radial(p, rect.center_bottom(), vec2(rect.width() * 0.8, rect.height() * 0.5), with_alpha(ec, 0.18 * hov));
                }
                p.rect_filled(rect, R_PANEL, CONTROL);
                let tint = if has { Color32::WHITE } else { with_alpha(Color32::from_gray(150), 0.45) };
                let art = cx.store.detail(r.id).and_then(|d| d.art.card.clone());
                let zoom = rect.expand2(rect.size() * 0.03 * grow);
                let drawn = art.is_some_and(|a| paint_cover(ui, &cx.store.asset_uri(&a), zoom, rect, vec2(0.5, 0.1), tint));
                if !drawn {
                    if let Some(ic) = &r.icon {
                        paint_icon(ui, &cx.store.asset_uri(ic), Rect::from_min_size(rect.min, Vec2::splat(rect.width())), tint);
                    }
                }
                let cp = ui.painter_at(rect);
                let veil = Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * 0.42), rect.max);
                theme::gradient(&cp, veil, with_alpha(SHELL, 0.0), with_alpha(SHELL, 0.95), false);
                text_elided(&cp, pos2(rect.left() + 9.0, rect.bottom() - 38.0), loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), if has { STAR } else { MUTED }, rect.width() - 18.0);
                let sub = match (picking_main, pres) {
                    (true, _) => element(lib, r.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default(),
                    (false, Some((s, g))) => format!("em {s} de {g} guias"),
                    (false, None) => "sem guia com ele".into(),
                };
                text_elided(&cp, pos2(rect.left() + 9.0, rect.bottom() - 20.0), &sub, FontId::proportional(FS_LABEL - 1.0), mix(FAINT, ec, 0.5), rect.width() - 18.0);
                if let Some((s, g)) = pres {
                    let label = format!("{}%", pct(s, g));
                    let gl = cp.layout_no_wrap(label, FontId::new(FS_CONTROL, theme::strong()), STAR);
                    let br = Rect::from_min_size(pos2(rect.right() - 8.0 - gl.size().x - 12.0, rect.top() + 8.0), gl.size() + vec2(12.0, 6.0));
                    cp.rect(br, 10.0, with_alpha(BASE, 0.85), Stroke::new(1.0, with_alpha(ec, 0.4)), egui::StrokeKind::Inside);
                    cp.galley(br.min + vec2(6.0, 3.0), gl, STAR);
                }
                if in_team {
                    badge(&cp, pos2(rect.left() + 8.0, rect.top() + 8.0), "no time", CALM);
                } else if !has {
                    badge(&cp, pos2(rect.left() + 8.0, rect.top() + 8.0), "não tenho", FAINT);
                }
                let p = ui.painter();
                let border = if in_team { with_alpha(CALM, 0.7) } else { mix(with_alpha(LINE, 0.8), with_alpha(ec, 0.85), hov) };
                p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, border), egui::StrokeKind::Inside);
            });
            if resp.hovered() && in_team {
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            }
            let resp = resp.on_hover_ui(|ui| {
                tip_title(ui, loc(&r.name), Some(&"★".repeat(r.rarity as usize)));
                if let (Some((s, g)), Some(m)) = (pres, main) {
                    tip_body(ui, &format!("Em **{s} de {g}** guias de {}.", loc(&m.name)));
                } else if !picking_main {
                    tip_body(ui, "Nenhum guia do principal leva este colega.");
                }
                match roster.source(r.id) {
                    Some(Source::History) => tip_hint(ui, "Você tem (do histórico de convocações)."),
                    Some(s) => tip_hint(ui, &format!("Você tem ({}).", s.label())),
                    None => tip_hint(ui, &format!("Você não tem: {}.", when_text(sch, r, now))),
                }
            });
            if resp.clicked() && !in_team {
                picked = Some(r.id);
            }
        }
    });
    keys.end(ui.ctx());
    if animating {
        ui.ctx().request_repaint();
    }
    if let Some(id) = picked {
        let tm = &mut st.teams[st.sel];
        let slot = if picking_main { 0 } else { st.slot };
        tm.set(slot, Some(id));
        // Segue para a próxima vaga vazia (principal → colega 1 → colega 2).
        st.slot = (0..SLOTS).find(|s| tm.slot(*s).is_none()).unwrap_or(slot);
    }
}

// ---------------------------------------------------------------------------
// Quando cada time fecha
// ---------------------------------------------------------------------------

/// Colunas da linha do tempo.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Col {
    Now,
    Open,
    Next,
    Rerun,
    Unknown,
}

const COLS: [Col; 5] = [Col::Now, Col::Open, Col::Next, Col::Rerun, Col::Unknown];

fn col_of(r: &Resonator, roster: &Roster, sch: Option<&Schedule>, now: i64) -> (Col, Option<ScheduledBanner>) {
    if roster.has(r.id) {
        return (Col::Now, None);
    }
    let Some(sch) = sch else { return (Col::Unknown, None) };
    match sch.when(en_name(r), now) {
        When::Open(b) => (Col::Open, Some(b.clone())),
        When::Next(b) => (Col::Next, Some(b.clone())),
        When::Rerun(b) => (Col::Rerun, Some(b.clone())),
        When::Unknown => (Col::Unknown, None),
    }
}

fn when_tab(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
    let now = crate::views::convene::now_unix();
    let (sch, running) = crate::views::convene::schedule(ui.ctx(), &cx.store.data_dir);
    let sch = sch.as_deref();
    let reduced = theme::reduced(ui.ctx());
    let now_t = ui.input(|i| i.time);
    if st.teams.iter().all(|t| t.main.is_none()) {
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_state(ui, "Nenhum time montado", "Com um time montado, aqui aparece em que banner ele fica completo.");
            ui.add_space(S3);
            if pill(ui, "Montar um time", Btn::Primary, true).clicked() {
                if st.teams.is_empty() {
                    st.teams.push(SavedTeam::default());
                }
                st.tab = Tab::Build;
                st.tab_t0 = now_t;
                st.shown_sel = None;
            }
        });
        return;
    }
    let rows: Vec<(usize, &SavedTeam)> = st.teams.iter().enumerate().filter(|(_, t)| t.main.is_some()).collect();
    let closing = rows.iter().filter(|(_, t)| t.full() && t.members().all(|m| roster.has(m))).count();
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{closing}")).size(FS_PAGE).family(theme::display()).color(STAR));
        ui.label(RichText::new(format!("de {} {} com quem você já tem", plural(rows.len(), "time", "times"), if closing == 1 { "fecha" } else { "fecham" })).color(MUTED));
        if running {
            ui.add(egui::Spinner::new().size(12.0).color(FAINT));
        }
    });
    ui.add_space(S3);
    let mut open: Option<usize> = None;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let w = ui.available_width();
        let label_w = 210.0f32.min(w * 0.28);
        let cw = (w - label_w) / COLS.len() as f32;
        let open_end = sch.and_then(|s| s.current(now).iter().filter_map(|b| b.end).min());
        let next_start = sch.and_then(|s| s.banners.iter().filter(|b| b.start > now).map(|b| b.start).min());
        let heads: [(String, String); 5] = [
            ("Agora".into(), "quem você tem".into()),
            ("Banners abertos".into(), open_end.map_or("nada aberto".into(), |e| format!("até {}", ddmm(e)))),
            ("Confirmados".into(), next_start.map_or("nada confirmado".into(), |s| format!("a partir de {}", ddmm(s)))),
            ("Esperando reprise".into(), "já tiveram banner".into()),
            ("Sem data".into(), "4★ e fora da agenda".into()),
        ];
        let row_h = 62.0;
        let (hr, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
        let p = ui.painter();
        let band = Rect::from_min_max(pos2(hr.left() + label_w, hr.top()), pos2(hr.left() + label_w + cw, hr.bottom() + rows.len() as f32 * row_h));
        p.rect_filled(band, R_CONTROL, with_alpha(CALM, 0.05));
        for (k, (t, s)) in heads.iter().enumerate() {
            let x = hr.left() + label_w + cw * (k as f32 + 0.5);
            p.text(pos2(x, hr.top() + 12.0), Align2::CENTER_CENTER, t, FontId::new(FS_CONTROL, theme::strong()), if k == 0 { CALM } else { TEXT });
            text_elided(p, pos2(x - cw / 2.0 + 6.0, hr.top() + 24.0), s, FontId::proportional(FS_LABEL - 1.0), FAINT, cw - 12.0);
        }
        for (n, (i, t)) in rows.into_iter().enumerate() {
            let (rr, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
            // Cada linha entra 50 ms depois da anterior; a barra cresce até onde o time fecha.
            let k = if reduced { 1.0 } else { ease_out(((now_t - st.tab_t0) as f32 - 0.05 * n as f32) / ENTER) };
            let grow = if reduced { 1.0 } else { ease_in_out(((now_t - st.tab_t0) as f32 - 0.05 * n as f32 - 0.12) / 0.55) };
            if grow < 1.0 {
                ui.ctx().request_repaint();
            }
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            crate::motion::with_opacity(ui, k.max(0.0), |ui| {
                let p = ui.painter();
                p.rect_filled(rr, R_CONTROL, with_alpha(STAR, 0.03 * hov));
                p.hline(rr.x_range(), rr.top(), Stroke::new(1.0, with_alpha(LINE, 0.7)));
                let cy = rr.center().y;
                p.text(pos2(rr.left() + 8.0, cy), Align2::LEFT_CENTER, format!("{:02}", i + 1), FontId::monospace(FS_LABEL), FAINT);
                if let Some(m) = t.main.and_then(|m| lib.resonator(m)) {
                    let ar = Rect::from_center_size(pos2(rr.left() + 48.0, cy), Vec2::splat(32.0));
                    avatar(ui, cx.store, ar, m.icon.as_deref(), element_color(&element_key(lib, m)));
                    text_elided(ui.painter(), pos2(rr.left() + 72.0, cy - 9.0), loc(&m.name), FontId::new(FS_CONTROL, theme::strong()), STAR, label_w - 80.0);
                }
                let members: Vec<(&Resonator, Col, Option<ScheduledBanner>)> = t
                    .members()
                    .filter_map(|id| lib.resonator(id))
                    .map(|r| {
                        let (c, b) = col_of(r, roster, sch, now);
                        (r, c, b)
                    })
                    .collect();
                let worst = members.iter().map(|m| m.1).max().unwrap_or(Col::Now);
                let col_x = |c: Col| rr.left() + label_w + cw * (c as usize as f32 + 0.5);
                let bar_col = match worst {
                    Col::Now => CALM,
                    Col::Open => SIGNAL,
                    Col::Next => STAR,
                    _ => FAINT,
                };
                let x0 = rr.left() + label_w + 10.0;
                let x1 = egui::lerp(x0 + 20.0..=(col_x(worst) + 20.0).max(x0 + 20.0), grow);
                let bar = Rect::from_min_max(pos2(x0, cy - 15.0), pos2(x1, cy + 15.0));
                let p = ui.painter();
                p.rect(bar, 15.0, with_alpha(bar_col, 0.10), Stroke::new(1.0, with_alpha(bar_col, 0.35)), egui::StrokeKind::Inside);
                for c in COLS {
                    let here: Vec<&(&Resonator, Col, Option<ScheduledBanner>)> = members.iter().filter(|m| m.1 == c).collect();
                    let cnt = here.len() as f32;
                    for (j, (r, _, b)) in here.iter().enumerate() {
                        let x = col_x(c) + (j as f32 - (cnt - 1.0) / 2.0) * 24.0;
                        // O avatar só aparece quando a barra passa por ele.
                        let show = ((x1 - x + 12.0) / 24.0).clamp(0.0, 1.0);
                        if show <= 0.0 {
                            continue;
                        }
                        let ar = Rect::from_center_size(pos2(x, cy), Vec2::splat(26.0 * (0.7 + 0.3 * ease_out(show))));
                        let ring = if c == Col::Now { CALM } else { LINE_STRONG };
                        crate::motion::with_opacity(ui, show, |ui| avatar(ui, cx.store, ar, r.icon.as_deref(), ring));
                        let hr = ui.interact(ar, egui::Id::unique(("when_m", i, r.id)), Sense::hover());
                        hr.on_hover_ui(|ui| {
                            tip_title(ui, loc(&r.name), None);
                            match c {
                                Col::Now => tip_body(ui, "Você tem."),
                                _ => tip_body(ui, &format!("Você não tem: {}.", when_text(sch, r, now))),
                            }
                            if let Some(b) = b {
                                tip_hint(ui, &format!("Banner: {} · {}", if b.title.is_empty() { &b.featured } else { &b.title }, banner_label(b)));
                            }
                        });
                    }
                }
                let verdict = if !t.full() {
                    ("time incompleto".to_string(), FAINT)
                } else {
                    match worst {
                        Col::Now => ("fecha agora".into(), CALM),
                        Col::Open => ("fecha neste banner".into(), SIGNAL),
                        Col::Next => {
                            let b = members.iter().filter(|m| m.1 == Col::Next).filter_map(|m| m.2.as_ref()).max_by_key(|b| b.start);
                            (b.map_or("fecha num banner confirmado".into(), |b| format!("fecha em {} ({})", banner_label(b), ddmm(b.start))), STAR)
                        }
                        Col::Rerun => ("espera reprise".into(), MUTED),
                        Col::Unknown => ("sem data na agenda".into(), FAINT),
                    }
                };
                // A frase vai embaixo da barra, alinhada ao fim dela (sem sair da linha).
                let g = ui.painter().layout_no_wrap(verdict.0, FontId::proportional(FS_LABEL - 1.0), verdict.1);
                let vx = (x1 - g.size().x).clamp(x0, rr.right() - g.size().x - 4.0);
                ui.painter().galley(pos2(vx, cy + 16.0), g, verdict.1);
            });
            if action_tip(resp, "Abrir este time em Montar", None).clicked() {
                open = Some(i);
            }
        }
    });
    if let Some(i) = open {
        st.sel = i;
        st.tab = Tab::Build;
        st.tab_t0 = now_t;
        st.shown_sel = None;
    }
    ui.add_space(S2);
    let src = match sch {
        Some(s) => format!("Agenda com {}, baixada {}. Só 5★ em destaque têm data; 4★ aparecem em vários banners e ficam em Sem data.", plural(s.banners.len(), "banner confirmado", "banners confirmados"), ago(s.fetched_at)),
        None if running => "Baixando a agenda de banners…".into(),
        None => "Sem agenda de banners: tudo que falta fica em Sem data.".into(),
    };
    ui.label(RichText::new(src).color(FAINT).size(FS_LABEL));
}

#[cfg(test)]
mod tests {
    use super::{rank_starters, Starter};

    #[test]
    fn times_prontos_do_mais_perto_de_fechar() {
        let t = |a, b, c, likes| Starter { ids: [a, b, c], likes };
        let all = vec![t(1, 2, 3, 900), t(4, 5, 6, 10), t(5, 4, 6, 50), t(7, 4, 8, 999), t(4, 8, 9, 5)];
        let ids = |v: Vec<Starter>| v.into_iter().map(|s| s.ids).collect::<Vec<_>>();
        // Tem 4, 5 e 6: o trio fechado abre a lista, uma vez só; entre os que têm um, o principal da pessoa.
        assert_eq!(ids(rank_starters(all.clone(), |id| (4..=6).contains(&id))), [[5, 4, 6], [4, 8, 9], [7, 4, 8], [1, 2, 3]]);
        // Sem dizer quem tem, valem as curtidas do guia.
        assert_eq!(ids(rank_starters(all, |_| false))[..2], [[7, 4, 8], [1, 2, 3]]);
    }
}
