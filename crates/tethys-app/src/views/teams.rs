//! Equipes: monte times com quem você tem.
//!
//! - **Quem combina** vem só dos guias da comunidade na plataforma da Kuro (`TeamRec`): a
//!   porcentagem de um colega é a parte dos guias do principal que o leva. Nada é calculado a
//!   partir de habilidades (isso seria inventar).
//! - **Quem você tem** vem do `roster` (histórico de convocações, Rover e marcações suas).
//! - **Quando cada time fecha** cruza quem falta com a agenda de banners (só 5★ em destaque têm
//!   data; o resto fica em "sem data", nunca num palpite).
//!
//! A tela é a Oficina (`views::calc`): daqui ela usa os times guardados, a lista de quem pode
//! entrar em cada vaga, "Quem você tem", os times prontos dos guias e a agenda.
//!
//! Os times ficam no `conta.db` (`user_kv`, chave `teams`).

use super::*;
use crate::app::Ctx;
use crate::motion::{ease_in_out, ease_out};
use crate::roster::{self, Roster, Source};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tethys_sync::convene::{Schedule, ScheduledBanner, When};
use tethys_sync::model::{Library, Resonator};

pub const KEY_TEAMS: &str = "teams";
/// Vagas de um time: o principal e dois colegas.
pub const SLOTS: usize = 3;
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
    /// Ordem em que as vagas entram em campo, quando a pessoa a mudou. `None` = pela função de cada
    /// uma (ver [`ranks`]).
    #[serde(rename = "entrada", skip_serializing_if = "Option::is_none")]
    pub turn: Option<[u8; SLOTS]>,
    /// O time principal: o que o resto do app mostra. Sem nenhum marcado, vale o primeiro.
    #[serde(rename = "principal", skip_serializing_if = "std::ops::Not::not")]
    pub star: bool,
    /// Só uma pessoa, aberta de outra tela para ver a build: vira time guardado com o primeiro colega.
    #[serde(skip)]
    pub loose: bool,
}

impl SavedTeam {
    pub fn members(&self) -> impl Iterator<Item = u32> + '_ {
        self.main.into_iter().chain(self.mates.iter().flatten().copied())
    }
    pub fn slot(&self, i: usize) -> Option<u32> {
        if i == 0 { self.main } else { self.mates[i - 1] }
    }
    pub fn set(&mut self, i: usize, v: Option<u32>) {
        // A ordem à mão era para o trio de antes.
        if self.slot(i) != v {
            self.turn = None;
        }
        if i == 0 {
            self.main = v;
        } else {
            self.mates[i - 1] = v;
        }
        if self.members().count() > 1 {
            self.loose = false;
        }
    }
    pub fn full(&self) -> bool {
        self.main.is_some() && self.mates.iter().all(Option::is_some)
    }
    /// As vagas ocupadas, na ordem em que entram em campo. `ranks` é a função de cada vaga.
    pub fn order(&self, ranks: [u8; SLOTS]) -> Vec<usize> {
        let t = self.turn.unwrap_or_else(|| by_role(ranks));
        let mut out: Vec<usize> = t.iter().map(|x| *x as usize).filter(|i| *i < SLOTS).collect();
        out.extend(0..SLOTS);
        let mut seen = [false; SLOTS];
        out.retain(|i| !std::mem::replace(&mut seen[*i], true) && self.slot(*i).is_some());
        out
    }
    /// Troca a vaga `i` de lugar com a vizinha (`by` = −1 entra antes, +1 depois).
    pub fn shift(&mut self, i: usize, by: i32, ranks: [u8; SLOTS]) {
        let mut o = self.order(ranks);
        let Some(k) = o.iter().position(|x| *x == i) else { return };
        let j = k as i32 + by;
        if j < 0 || j as usize >= o.len() {
            return;
        }
        o.swap(k, j as usize);
        // Voltar à ordem automática à mão não guarda nada.
        let auto = SavedTeam { turn: None, ..self.clone() }.order(ranks);
        if o == auto {
            self.turn = None;
            return;
        }
        o.extend((0..SLOTS).filter(|s| self.slot(*s).is_none()));
        if let Ok(t) = <[usize; SLOTS]>::try_from(o) {
            self.turn = Some(t.map(|x| x as u8));
        }
    }
    /// A vaga em que `id` está.
    pub fn place(&self, id: u32) -> Option<usize> {
        (0..SLOTS).find(|s| self.slot(*s) == Some(id))
    }
    /// A primeira vaga sem ninguém.
    pub fn free(&self) -> Option<usize> {
        (0..SLOTS).find(|s| self.slot(*s).is_none())
    }
    /// O mesmo trio, com o mesmo principal.
    pub fn same(&self, o: &SavedTeam) -> bool {
        let trio = |t: &SavedTeam| {
            let mut m: Vec<u32> = t.mates.iter().flatten().copied().collect();
            m.sort_unstable();
            (t.main, m)
        };
        trio(self) == trio(o)
    }
}

/// Quem entra antes: quem só cura (0), quem cura e também bate (1), suporte e dano de apoio (2), por último
/// quem carrega o dano (3). Sai das etiquetas que o jogo põe na pessoa; a primeira é a função dela.
///
/// Entre duas que curam a ordem conta: a Chisa dá ATQ e DEF ignorada a quem entra depois, e a Suisui não
/// faz nada com isso.
pub fn role<'a>(mut tags: impl Iterator<Item = &'a str>) -> u8 {
    match tags.next() {
        Some("Sobrevivência e Cura") => tags.any(|t| t.starts_with("Dano de") || t == "Eficiência de Concerto") as u8,
        Some("DPS Principal") => 3,
        _ => 2,
    }
}

/// A função de cada vaga do time.
pub fn ranks(store: &Store, t: &SavedTeam) -> [u8; SLOTS] {
    std::array::from_fn(|i| t.slot(i).and_then(|id| store.detail(id)).map_or(2, |d| role(d.tags.iter().map(|t| t.name.as_str()))))
}

/// As vagas por função. Empate: o principal do time fecha.
fn by_role(ranks: [u8; SLOTS]) -> [u8; SLOTS] {
    let mut v = [2, 1, 0];
    v.sort_by_key(|i| ranks[*i as usize]);
    v
}

/// Times guardados (para o Céu desenhar "Meus times").
pub fn saved(ctx: &egui::Context) -> Vec<SavedTeam> {
    crate::user::get(ctx, KEY_TEAMS).unwrap_or_default()
}

#[derive(Default)]
pub struct TeamsState {
    loaded: Option<PathBuf>,
    pub teams: Vec<SavedTeam>,
    saved: Vec<SavedTeam>,
    pub sel: usize,
    /// Vaga aberta (0 = principal).
    pub slot: usize,
    /// Filtros de quem pode entrar.
    only_owned: bool,
    only_mine: bool,
    els: Vec<u32>,
    pub query: String,
    /// Filtros de "Quem você tem".
    roster_query: String,
    roster_els: Vec<u32>,
    roster_todo: bool,
    /// Quando a tela da agenda entrou, para as barras crescerem.
    pub when_t0: f64,
    /// Chave da lista de quem pode entrar e quando mudou (a lista entra em cascata).
    list_key: u64,
    list_t0: f64,
}

impl TeamsState {
    /// Abre a tela já montando um time com `id` como principal (vem do Céu).
    pub fn start_with(&mut self, id: u32) {
        self.sel = self.teams.iter().position(|t| t.main == Some(id)).unwrap_or_else(|| self.push(SavedTeam { main: Some(id), ..Default::default() }));
        self.teams[self.sel].loose = false;
        self.slot = 0;
    }

    /// Abre um time já completo (o laço do Céu, os prontos dos guias): `main` de principal e até
    /// dois colegas. Se o mesmo trio já existe, só o seleciona.
    pub fn start_with_team(&mut self, main: u32, mates: &[u32]) {
        let mut t = SavedTeam { main: Some(main), ..Default::default() };
        for (k, m) in mates.iter().take(2).enumerate() {
            t.mates[k] = Some(*m);
        }
        self.sel = self.teams.iter().position(|x| x.same(&t)).unwrap_or_else(|| self.push(t));
        self.slot = 0;
    }

    /// Abre a build de `id`: no time aberto, em outro time dela, ou sozinha.
    pub fn start_build(&mut self, id: u32) {
        let place = |t: &SavedTeam| t.place(id);
        let here = self.teams.get(self.sel).and_then(place).map(|s| (self.sel, s));
        let main = || self.teams.iter().position(|t| t.main == Some(id)).map(|i| (i, 0));
        let any = || self.teams.iter().enumerate().find_map(|(i, t)| Some((i, place(t)?)));
        (self.sel, self.slot) = here.or_else(main).or_else(any).unwrap_or_else(|| (self.push(SavedTeam { main: Some(id), loose: true, ..Default::default() }), 0));
    }

    /// O time principal: o marcado, ou o primeiro guardado.
    pub fn star(&self) -> Option<usize> {
        self.teams.iter().position(|t| t.star && !t.loose).or_else(|| self.teams.iter().position(|t| !t.loose))
    }

    pub fn set_star(&mut self, i: usize) {
        for (k, t) in self.teams.iter_mut().enumerate() {
            t.star = k == i;
        }
        if let Some(t) = self.teams.get_mut(i) {
            t.loose = false;
        }
    }

    /// Põe `id` no time principal: na vaga pedida ou na primeira livre. Sem time nenhum, começa um.
    /// Devolve `false` se não havia lugar ou a pessoa já estava lá.
    pub fn join(&mut self, id: u32, slot: Option<usize>) -> bool {
        let Some(i) = self.star() else {
            self.sel = self.push(SavedTeam { main: Some(id), ..Default::default() });
            self.slot = 0;
            return true;
        };
        let t = &mut self.teams[i];
        let Some(s) = slot.or_else(|| t.free()).filter(|_| t.place(id).is_none()) else { return false };
        t.set(s, Some(id));
        true
    }

    /// Tira `id` do time principal.
    pub fn leave(&mut self, id: u32) -> bool {
        let Some(t) = self.star().and_then(|i| self.teams.get_mut(i)) else { return false };
        let Some(s) = t.place(id) else { return false };
        t.set(s, None);
        true
    }

    /// Guarda no fim e devolve a posição. Só há um solto por vez.
    pub fn push(&mut self, t: SavedTeam) -> usize {
        self.teams.retain(|x| !x.loose);
        self.teams.push(t);
        self.teams.len() - 1
    }

    /// Devolve `true` quando acabou de ler.
    pub fn load(&mut self, ctx: &egui::Context, dir: &std::path::Path) -> bool {
        if self.loaded.as_deref() == Some(dir) {
            return false;
        }
        crate::user::init(ctx, dir);
        self.teams = saved(ctx);
        self.saved = self.teams.clone();
        self.loaded = Some(dir.to_path_buf());
        self.sel = 0;
        self.slot = 0;
        true
    }

    pub fn persist(&mut self, ctx: &egui::Context) {
        let keep: Vec<SavedTeam> = self.teams.iter().filter(|t| !t.loose).cloned().collect();
        if keep != self.saved {
            crate::user::set(ctx, KEY_TEAMS, &keep);
            self.saved = keep;
        }
    }
}

// ---------------------------------------------------------------------------
// Dados
// ---------------------------------------------------------------------------

/// Em quantos guias do principal `main` o colega `id` aparece: (vezes, guias).
pub fn presence(store: &Store, main: u32, id: u32) -> Option<(u32, u32)> {
    let d = store.detail(main)?;
    let t = d.team.as_ref()?;
    t.presence.iter().find(|p| p.0 == id).map(|p| (p.1, t.guides))
}

pub fn pct(seen: u32, of: u32) -> u32 {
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
pub fn when_text(sch: Option<&Schedule>, r: &Resonator, now: i64) -> String {
    let Some(sch) = sch else { return "agenda de banners ainda não baixada".into() };
    match sch.when(en_name(r), now) {
        When::Open(b) => match b.end {
            Some(e) => format!("em banner agora, até {}", ddmm(e)),
            None => "em banner agora".into(),
        },
        When::Next(b) if !b.rerun => format!("estreia em {} ({})", banner_label(b), ddmm(b.start)),
        When::Next(b) => format!("volta em {} ({})", banner_label(b), ddmm(b.start)),
        When::Rerun(b) => format!("último banner em {}; reprise sem data", banner_label(b)),
        When::Unknown if r.rarity < 5 => "4★: sem data na agenda".into(),
        When::Unknown => "sem banner na agenda".into(),
    }
}

/// Para cada vaga de colega: quem você tem, mais citado nos guias do principal, para entrar no
/// lugar de uma vaga vazia ou de alguém que você não tem. `None` = a vaga fica como está.
pub fn best_owned(store: &Store, roster: &Roster, main: u32, t: &SavedTeam) -> [Option<u32>; 2] {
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
pub fn swap_for(store: &Store, roster: &Roster, main: u32, t: &SavedTeam, missing: u32) -> Option<(u32, u32, u32)> {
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
// Quem você tem
// ---------------------------------------------------------------------------

pub fn roster_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) {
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

/// Times dos guias prontos para abrir e ajustar, e a saída para montar do zero. Devolve `true` quando
/// abriu um.
pub fn first_team(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) -> bool {
    let list = starters(cx.store, lib, roster);
    let (mut blank, mut opened) = (false, false);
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
            st.start_with_team(main, &[a, b]);
            opened = true;
        }
    }
    if blank {
        st.sel = st.push(SavedTeam::default());
        st.slot = 0;
    }
    blank || opened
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
    let dimming = crate::roster::dimming(ui.ctx());
    let mut x = art.left();
    for (k, r) in who.iter().enumerate() {
        let w = if k == 0 { main_w } else { mate_w };
        let blade = Rect::from_min_size(pos2(x, art.top()), vec2(w, art.height()));
        x += w + gap;
        let dim = if knows && !roster.has(r.id) { egui::lerp(1.0..=0.42 + 0.3 * hov, dimming) } else { 1.0 };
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

/// Os filtros de quem pode entrar: elemento, quem a pessoa tem e quem tem build dela.
pub fn candidate_filters(ui: &mut egui::Ui, cx: &Ctx, st: &mut TeamsState, lib: &Library) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S1);
        for e in &lib.elements {
            let on = st.els.contains(&e.id);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
            let c = element_color(&e.key);
            ui.painter().circle(rect.center(), 14.5, mix(mix(BASE, CONTROL, hov), with_alpha(c, 0.22), k), Stroke::new(1.0, mix(LINE, c, k)));
            if let Some(i) = &e.icon {
                let tint = if st.els.is_empty() || on { Color32::WHITE } else { with_alpha(Color32::WHITE, 0.45 + 0.3 * hov) };
                paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), tint);
            }
            crate::motion::focus_ring(ui, &resp, rect, 15);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, loc(&e.name)));
            if action_tip(resp, &format!("{} · só este elemento", loc(&e.name)), None).clicked() {
                if on {
                    st.els.retain(|x| *x != e.id);
                } else {
                    st.els.push(e.id);
                }
            }
        }
        ui.add_space(S2);
        if chip(ui, cx.store, st.only_owned, None, Some(CALM), "Só quem eu tenho", None).clicked() {
            st.only_owned = !st.only_owned;
        }
        if chip(ui, cx.store, st.only_mine, None, None, "Com build minha", None).clicked() {
            st.only_mine = !st.only_mine;
        }
    });
}

/// Quem pode entrar na vaga aberta. Para colegas, na ordem dos guias do principal. `mine` diz quem
/// tem build da pessoa. Devolve `true` quando alguém entrou.
#[allow(clippy::too_many_arguments)]
pub fn candidates(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster, sch: Option<&Schedule>, now: i64, mine: impl Fn(u32) -> bool) -> bool {
    let t = st.teams[st.sel].clone();
    let main = t.main.and_then(|m| lib.resonator(m));
    let picking_main = st.slot == 0 || main.is_none();
    let q = fold(st.query.trim());
    let mut list: Vec<(&Resonator, Option<(u32, u32)>)> = lib
        .resonators
        .iter()
        .filter(|r| !st.only_owned || roster.has(r.id))
        .filter(|r| !st.only_mine || mine(r.id))
        .filter(|r| st.els.is_empty() || st.els.contains(&r.element_id))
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
        if empty_filtered(ui, "Nada encontrado", "Ninguém passa na busca e nos filtros escolhidos.") {
            st.query.clear();
            st.only_owned = false;
            st.only_mine = false;
            st.els.clear();
        }
        return false;
    }
    let reduced = theme::reduced(ui.ctx());
    let w = fill_width(ui.available_width(), 128.0, S2);
    let h = (w * 1.34).round();
    let members: Vec<u32> = t.members().collect();
    let mut picked: Option<u32> = None;
    let mut animating = false;
    let dimming = crate::roster::dimming(ui.ctx());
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
                let tint = if has { Color32::WHITE } else { Color32::WHITE.lerp_to_gamma(with_alpha(Color32::from_gray(150), 0.45), dimming) };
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
        let slot = if picking_main { 0 } else { st.slot };
        st.teams[st.sel].set(slot, Some(id));
        st.slot = slot;
    }
    picked.is_some()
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

/// Em que banner cada time fica completo. Devolve `true` quando a pessoa abriu um deles.
pub fn when_tab(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) -> bool {
    let now = crate::views::convene::now_unix();
    let (sch, running) = crate::views::convene::schedule(ui.ctx(), &cx.store.data_dir);
    let sch = sch.as_deref();
    let reduced = theme::reduced(ui.ctx());
    let now_t = ui.input(|i| i.time);
    if st.teams.iter().all(|t| t.main.is_none()) {
        let mut go = false;
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_state(ui, "Nenhum time montado", "Com um time montado, aqui aparece em que banner ele fica completo.");
            ui.add_space(S3);
            go = pill(ui, "Montar um time", Btn::Primary, true).clicked();
        });
        return go;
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
            let k = if reduced { 1.0 } else { ease_out(((now_t - st.when_t0) as f32 - 0.05 * n as f32) / ENTER) };
            let grow = if reduced { 1.0 } else { ease_in_out(((now_t - st.when_t0) as f32 - 0.05 * n as f32 - 0.12) / 0.55) };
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
            if action_tip(resp, "Abrir este time na conta", None).clicked() {
                open = Some(i);
            }
        }
    });
    if let Some(i) = open {
        st.sel = i;
        st.slot = 0;
    }
    ui.add_space(S2);
    let src = match sch {
        Some(s) => format!("Agenda com {}, baixada {}. Só 5★ em destaque têm data; 4★ aparecem em vários banners e ficam em Sem data.", plural(s.banners.len(), "banner confirmado", "banners confirmados"), ago(s.fetched_at)),
        None if running => "Baixando a agenda de banners…".into(),
        None => "Sem agenda de banners: tudo que falta fica em Sem data.".into(),
    };
    ui.label(RichText::new(src).color(FAINT).size(FS_LABEL));
    open.is_some()
}

#[cfg(test)]
mod tests {
    use super::{rank_starters, role, SavedTeam, Starter, TeamsState};

    #[test]
    fn time_principal() {
        let mut st = TeamsState::default();
        assert_eq!(st.star(), None);
        // Sem time nenhum, a pessoa começa um.
        assert!(st.join(1, None));
        assert!(st.join(2, None) && st.join(3, None));
        assert_eq!((st.teams.len(), st.teams[0].mates), (1, [Some(2), Some(3)]));
        // Cheio: só entra no lugar de alguém, e ninguém entra duas vezes.
        assert!(!st.join(4, None) && !st.join(3, Some(0)));
        assert!(st.join(4, Some(2)) && st.leave(2));
        assert_eq!((st.teams[0].place(4), st.teams[0].free()), (Some(2), Some(1)));
        // Só um é o principal; apagado, vale o primeiro. A build solta nunca é.
        st.push(SavedTeam { main: Some(9), ..Default::default() });
        st.set_star(1);
        assert_eq!((st.star(), st.teams.iter().filter(|t| t.star).count()), (Some(1), 1));
        st.teams.remove(1);
        st.teams.insert(0, SavedTeam { main: Some(7), loose: true, ..Default::default() });
        assert_eq!(st.star(), Some(1));
        // Só o marcado grava a marca.
        assert!(!serde_json::to_string(&st.teams[1]).unwrap().contains("principal"));
    }

    #[test]
    fn ordem_de_entrada() {
        let mut t = SavedTeam { main: Some(1), mates: [Some(2), Some(3)], ..Default::default() };
        let eq = [1; 3];
        // Mesma função: os colegas preparam e o principal fecha.
        assert_eq!(t.order(eq), [2, 1, 0]);
        t.shift(0, -1, eq);
        assert_eq!(t.order(eq), [2, 0, 1]);
        // Fora da ponta não anda, e voltar ao padrão não guarda nada.
        t.shift(2, -1, eq);
        assert_eq!(t.order(eq), [2, 0, 1]);
        t.shift(0, 1, eq);
        assert_eq!(t.turn, None);
        // Vaga vazia não entra em campo.
        t.mates[1] = None;
        assert_eq!(t.order(eq), [1, 0]);
        // Time guardado por uma versão antiga.
        let old: SavedTeam = serde_json::from_str(r#"{"main":1,"mates":[2,null]}"#).unwrap();
        assert_eq!(old.order(eq), [1, 0]);
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"main":1,"mates":[2,null]}"#);
    }

    #[test]
    fn ordem_pela_funcao() {
        let [cure, sub, dps] = ["Sobrevivência e Cura", "Eficiência de Concerto", "DPS Principal"].map(|t| role([t].into_iter()));
        let chisa = role(["Sobrevivência e Cura", "Dano de Liberação de Ressonância"].into_iter());
        assert_eq!(SavedTeam { main: Some(1), mates: [Some(2), Some(3)], ..Default::default() }.order([dps, chisa, cure]), [2, 1, 0]);
        let mut t = SavedTeam { main: Some(1), mates: [Some(2), Some(3)], ..Default::default() };
        // Cura, suporte e dano, em qualquer vaga que estejam.
        assert_eq!(t.order([dps, cure, sub]), [1, 2, 0]);
        assert_eq!(t.order([cure, dps, sub]), [0, 2, 1]);
        assert_eq!(t.order([dps, dps, cure]), [2, 1, 0]);
        // A ordem à mão vale até o trio mudar.
        t.shift(0, -1, [dps, cure, sub]);
        assert_eq!(t.order([dps, cure, sub]), [1, 0, 2]);
        t.set(2, Some(3));
        assert!(t.turn.is_some());
        t.set(2, Some(4));
        assert_eq!(t.order([dps, cure, sub]), [1, 2, 0]);
        // Com uma vaga vazia, voltar ao automático também não guarda nada.
        t.set(2, None);
        t.shift(0, -1, [dps, cure, 1]);
        assert_eq!(t.order([dps, cure, 1]), [0, 1]);
        t.shift(0, 1, [dps, cure, 1]);
        assert_eq!(t.turn, None);
    }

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
