//! Builds: monte a build de cada Resonator com o sistema de ecos do jogo.
//!
//! - **Arquivo** (coluna da esquerda): os Resonators, com as sonatas da build e a marca de
//!   editada. Em janela estreita, vira um botão no cabeçalho que abre a mesma lista em folha.
//! - **Bancada** (centro): personagem e arma, os cinco encaixes com custo, atributos e sonata, o
//!   andamento de cada sonata, a soma dos atributos dos ecos e a ordem das habilidades.
//! - **Inspetor** (direita): edita o que estiver selecionado (personagem, arma ou encaixe).
//! - **Biblioteca** (folha larga sobre a bancada): todos os ecos equipáveis, as armas do tipo ou
//!   os Resonators, com busca e filtros. Abre ao clicar num encaixe vazio ou em "Escolher eco".
//!
//! Dados: a build do guia escolhido ou do mais curtido (guias da Kuro, `views::guides`) e o sistema de
//! ecos (tabelas do cliente, `Library::echo_system`). O que é seu fica no `conta.db` (`builds`).

mod bench;
pub mod draft;
mod inspect;
mod sheet;

use super::*;
use crate::app::Ctx;
use crate::motion::{ease_out, progress};
use draft::{Draft, Saved, KEY_BUILDS};
use egui::{pos2, vec2, Align2, FontId, Key, Pos2};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use tethys_sync::model::{Echo, EchoSystem, GuideBuild, Library, ResonatorDetail};

/// Entrada de uma troca (Resonator, alvo do inspetor, folha), em segundos.
const ENTER: f32 = 0.30;
/// Larguras das colunas laterais.
const LIST_W: f32 = 252.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Target {
    #[default]
    Char,
    Weapon,
    Slot(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SheetKind {
    Echo(usize),
    Weapon,
    Resonator,
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub kind: SheetKind,
    pub q: String,
    pub cost: Option<u8>,
    pub sonata: Option<u32>,
    pub rarity: Option<u8>,
    pub t0: f64,
    pub focus: bool,
}

#[derive(Default)]
pub struct BuildsState {
    loaded: Option<PathBuf>,
    saved: Saved,
    persisted: Saved,
    pub sel: Option<u32>,
    target: Target,
    query: String,
    els: BTreeSet<u32>,
    sheet: Option<Sheet>,
    /// Lista só com as builds que você mexeu.
    mine: bool,
    sel_t0: f64,
    target_t0: f64,
    /// Chave de cada encaixe no quadro anterior e quando mudou (o card acende ao trocar).
    slot_keys: Vec<(String, f64)>,
}

impl BuildsState {
    fn load(&mut self, ctx: &egui::Context, store: &crate::app::Store, lib: &Library) {
        let dir = store.data_dir.as_path();
        if self.loaded.as_deref() == Some(dir) {
            return;
        }
        crate::user::init(ctx, dir);
        self.saved = crate::user::get(ctx, KEY_BUILDS).unwrap_or_default();
        self.persisted = self.saved.clone();
        // Versões antigas guardavam a build só de abrir um encaixe: igual à do guia não é sua.
        let es = lib.echo_system.as_ref();
        self.saved.retain(|id, d| {
            tidy(d);
            let list = store.detail(*id).map(|x| with_build(&x)).unwrap_or_default();
            // Antes de a build lembrar o guia, ela só podia ter saído do mais curtido.
            if d.guide.is_none() && d.base.is_some() {
                d.guide = list.first().map(|g| g.guide_id);
            }
            let guide = list.iter().find(|g| Some(g.guide_id) == d.guide).or(list.first());
            *d != draft_of(&Saved::default(), lib, es, guide, *id)
        });
        self.loaded = Some(dir.to_path_buf());
    }

    /// Abre a tela já com este Resonator (vem da ficha ou de um endereço).
    pub fn open(&mut self, id: u32) {
        if self.sel != Some(id) {
            self.sel = Some(id);
            self.target = Target::Char;
            self.sheet = None;
            self.sel_t0 = 0.0;
        }
    }

    fn select(&mut self, id: u32, now: f64) {
        if self.sel == Some(id) {
            return;
        }
        self.sel = Some(id);
        self.target = Target::Char;
        self.sheet = None;
        self.sel_t0 = now;
        self.target_t0 = now;
        self.slot_keys.clear();
    }

    fn set_target(&mut self, t: Target, now: f64) {
        if self.target != t {
            self.target = t;
            self.target_t0 = now;
        }
    }

    /// Abre a biblioteca sem filtros (a sonata da peça vira o grupo "Sugeridos", não um filtro).
    fn open_sheet(&mut self, kind: SheetKind, now: f64, _piece: Option<u32>) {
        self.sheet = Some(Sheet { kind, q: String::new(), cost: None, sonata: None, rarity: None, t0: now, focus: true });
    }
}

/// Tudo o que os painéis leem de um Resonator, montado uma vez por quadro.
pub struct Env<'a> {
    pub lib: &'a Library,
    pub es: Option<&'a EchoSystem>,
    pub r: &'a tethys_sync::model::Resonator,
    pub detail: Option<Arc<ResonatorDetail>>,
    pub guide: Option<GuideBuild>,
    /// Os guias entre os quais dá para trocar.
    pub guides: Vec<GuideBuild>,
    pub base: Draft,
    pub pool: Vec<&'a Echo>,
    pub now: f64,
    pub reduced: bool,
}

impl Env<'_> {
    pub fn tint(&self) -> Color32 {
        element_color(&element_key(self.lib, self.r))
    }
    pub fn has_guide(&self) -> bool {
        self.guide.as_ref().is_some_and(|g| !g.echoes.is_empty())
    }
    /// Maior nível de habilidade: o último custo da ficha (10 no jogo); sem ficha, o maior do guia.
    pub fn max_skill(&self) -> u32 {
        let from_costs = self.detail.as_ref().and_then(|d| d.skill_costs.iter().map(|c| c.level).max());
        let from_guide = self.guide.as_ref().and_then(|g| g.skills.iter().filter_map(|s| s.level).max());
        from_costs.or(from_guide).unwrap_or(10).max(1)
    }
}

/// Os guias que trazem a formação de ecos (o que Builds usa de base), do mais curtido ao menos.
fn with_build(d: &ResonatorDetail) -> Vec<GuideBuild> {
    guides::all(d).iter().filter(|g| !g.echoes.is_empty()).cloned().collect()
}

/// O guia da build de um Resonator: o de onde a sua saiu ou, sem build sua, o escolhido.
fn guide_of<'a>(ctx: &egui::Context, saved: &Saved, list: &'a [GuideBuild], id: u32) -> Option<&'a GuideBuild> {
    match saved.get(&id) {
        Some(d) => list.iter().find(|g| Some(g.guide_id) == d.guide).or(list.first()),
        None => guides::picked(ctx, id, list),
    }
}

/// Rascunho guardado ou, sem nada seu, o do guia (sem gravar: o guia pode mudar no próximo sync).
fn draft_of(saved: &Saved, lib: &Library, es: Option<&EchoSystem>, g: Option<&GuideBuild>, id: u32) -> Draft {
    if let Some(d) = saved.get(&id) {
        return d.clone();
    }
    let mut d = match g {
        Some(g) if !g.echoes.is_empty() => draft::guide_draft(lib, es, g, 0),
        _ => draft::blank(es),
    };
    if let Some(g) = g {
        d.skills.resize(g.skills.len(), 0);
    }
    d
}

/// Tira os sub-atributos vazios do fim, que o inspetor cria só de abrir um encaixe.
fn tidy(d: &mut Draft) {
    for s in &mut d.slots {
        while s.subs.last().is_some_and(|x| x.key.is_empty()) {
            s.subs.pop();
        }
    }
}

/// "Desfazer" de uma mudança grande: guarda a build inteira de antes.
pub fn offer_undo(ctx: &egui::Context, id: u32, text: &str, before: &Draft) {
    undo_offer(ctx, "build", text, (id, before.clone()));
}

/// ← → numa régua em foco: −1, 0 ou +1. As setas ficam com ela em vez de trocar o foco.
pub fn ruler_step(ui: &egui::Ui, resp: &Response) -> i32 {
    if !resp.has_focus() {
        return 0;
    }
    let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
    crate::motion::focus_ring(ui, resp, resp.rect, R_CONTROL);
    ui.input(|i| i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32)
}

// ---------------------------------------------------------------------------
// Peças visuais comuns
// ---------------------------------------------------------------------------

/// Rótulo que diz a qual coisa o valor ao lado pertence (o encaixe, o custo). Não serve de
/// enfeite acima de título.
pub fn kicker(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(FS_LABEL).color(MUTED));
}

/// Cabeçalho de bloco: título à esquerda, `right` à direita.
pub fn block_head(ui: &mut egui::Ui, title: &str, note: Option<&str>, right: impl FnOnce(&mut egui::Ui)) {
    let head = |ui: &mut egui::Ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(theme::title(title, FS_PANEL_TITLE));
            if let Some(n) = note {
                ui.label(RichText::new(n).size(FS_LABEL).color(MUTED));
            }
        });
    };
    // Tela estreita: o lado direito desce para uma linha própria em vez de espremer o título.
    if theme::compact(ui.ctx()) {
        head(ui);
        ui.add_space(S2);
        ui.horizontal(right);
        return;
    }
    ui.horizontal(|ui| {
        head(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

/// Nota de rodapé (fonte, limite, o que falta).
pub fn note(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(FS_LABEL).color(color)).wrap());
}

/// Estrelas na cor da raridade.
pub fn stars(n: u8) -> String {
    "★".repeat(n as usize)
}

/// Linha clicável de opção (ícone + título + linha de apoio + marca à direita). `art` pinta o
/// ícone no quadrado de 40 px.
pub fn opt_row(ui: &mut egui::Ui, id: egui::Id, on: bool, title: &str, sub: &str, tag: Option<&str>, art: impl FnOnce(&egui::Ui, Rect)) -> Response {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let p = ui.painter();
    p.rect(rect, R_CONTROL, mix(mix(with_alpha(PANEL, 0.6), CONTROL, hov), ACTIVE, sel), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.35), sel)), egui::StrokeKind::Inside);
    let ar = Rect::from_min_size(rect.min + vec2(7.0, 7.0), Vec2::splat(40.0));
    art(ui, ar);
    let tx = ar.right() + S3;
    let right = tag.map_or(0.0, |t| ui.painter().layout_no_wrap(t.to_owned(), FontId::proportional(FS_LABEL - 1.0), FAINT).size().x + S3);
    let p = ui.painter();
    let max = rect.right() - tx - S3 - right;
    text_elided(p, pos2(tx, rect.top() + 9.0), title, FontId::new(FS_CONTROL, theme::strong()), STAR, max);
    text_elided(p, pos2(tx, rect.top() + 29.0), sub, FontId::proportional(FS_LABEL - 0.5), MUTED, max);
    if let Some(t) = tag {
        p.text(pos2(rect.right() - S3, rect.center().y), Align2::RIGHT_CENTER, t, FontId::proportional(FS_LABEL - 1.0), mix(FAINT, STAR, sel));
    }
    resp
}

/// Ícone de eco sobre o fundo do quadro (o objeto ocupa o quadro).
pub fn echo_art(ui: &egui::Ui, store: &crate::app::Store, e: &Echo, r: Rect, tint: Color32) {
    ui.painter().rect_filled(r, R_CONTROL, CONTROL);
    if let Some(i) = &e.icon {
        paint_object(ui, &store.asset_uri(i), r.shrink(r.width() * 0.06), tint);
    }
}

/// Ícone de arma sobre o degradê da raridade.
pub fn weapon_art(ui: &egui::Ui, store: &crate::app::Store, w: &tethys_sync::model::Weapon, r: Rect) {
    let (a, b) = theme::rarity_gradient(w.rarity);
    let p = ui.painter();
    p.rect_filled(r, R_CONTROL, SHELL);
    theme::gradient_rounded(p, r, R_CONTROL, with_alpha(a, 0.45), with_alpha(b, 0.25), false);
    if let Some(i) = &w.icon {
        paint_object(ui, &store.asset_uri(i), r.shrink(r.width() * 0.08), Color32::WHITE);
    }
    p.rect_stroke(r, R_CONTROL, Stroke::new(1.0, with_alpha(a, 0.35)), egui::StrokeKind::Inside);
}

/// Primeiro e segundo atributo da arma no nível máximo (ATQ base e o secundário).
pub fn weapon_stats(store: &crate::app::Store, id: u32) -> Vec<(String, String)> {
    let Some(d) = store.weapon_detail(id) else { return vec![] };
    d.stats
        .iter()
        .filter_map(|s| {
            let last = s.levels.last()?;
            let v = if !last.display.is_empty() { last.display.replace('.', ",") } else { fmt_thousands(last.value.round() as u64) };
            Some((s.name.clone(), v))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState) {
    let Some(lib) = cx.store.library.clone() else {
        empty_page(ui, cx, "Builds", "Biblioteca vazia", "As builds usam os guias, as armas e os ecos que a sincronização baixa.");
        return;
    };
    st.load(ui.ctx(), cx.store, &lib);
    let now = ui.input(|i| i.time);
    if let Some((id, d)) = undo_take::<(u32, Draft)>(ui.ctx(), "build") {
        st.saved.insert(id, d);
        st.select(id, now);
    }
    if st.sel_t0 < cx.entered {
        st.sel_t0 = now;
        st.target_t0 = now;
    }
    // Primeira vez: o primeiro Resonator com build no guia (na ordem de lançamento, do mais novo).
    let order = list_order(&lib);
    if st.sel.is_none_or(|id| lib.resonator(id).is_none()) {
        st.sel = order.iter().copied().find(|id| cx.store.detail(*id).is_some_and(|d| d.build.is_some())).or(order.first().copied());
    }
    let Some(r) = st.sel.and_then(|id| lib.resonator(id)) else { return };
    let detail = cx.store.detail(r.id);
    let es = lib.echo_system.as_ref();
    let list = detail.as_ref().map(|d| with_build(d)).unwrap_or_default();
    let guide = guide_of(ui.ctx(), &st.saved, &list, r.id).cloned();
    let mut d = draft_of(&st.saved, &lib, es, guide.as_ref(), r.id);
    let fresh = draft_of(&Saved::default(), &lib, es, guide.as_ref(), r.id);
    let base = draft::base_of(&lib, es, guide.as_ref(), &d);
    let env = Env { lib: &lib, es, r, detail, guide, guides: list, base, pool: draft::pool(&lib), now, reduced: theme::reduced(ui.ctx()) };
    let before = d.clone();

    // Teclado: Esc limpa a busca da folha, depois a fecha (ou volta ao personagem); ↑/↓ trocam de
    // Resonator. Menu aberto fica com o Esc para ele.
    if ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
        match &mut st.sheet {
            Some(sh) if !sh.q.is_empty() => {
                sh.q.clear();
                sh.focus = true;
            }
            Some(_) => st.sheet = None,
            None => st.set_target(Target::Char, now),
        }
    }

    let full = ui.max_rect();
    let wide = full.width() >= 1240.0;
    let two = full.width() >= 900.0;
    let list_w = if wide { LIST_W } else { 0.0 };
    let insp_w = if two { (full.width() * 0.27).clamp(340.0, 420.0) } else { 0.0 };
    let list_r = Rect::from_min_size(full.min, vec2(list_w, full.height()));
    let insp_r = Rect::from_min_max(pos2(full.right() - insp_w, full.top()), full.max);
    let mid_r = Rect::from_min_max(pos2(list_r.right(), full.top()), pos2(insp_r.left(), full.bottom()));

    if wide {
        ui.scope_builder(egui::UiBuilder::new().max_rect(list_r), |ui| list_column(ui, cx, st, &lib, &order, now));
        ui.painter().vline(list_r.right(), full.y_range(), Stroke::new(1.0, LINE));
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(mid_r), |ui| {
        if st.sheet.is_some() {
            sheet::show(ui, cx, st, &env, &mut d);
        } else {
            let k = if env.reduced { 1.0 } else { ease_out(progress(ui.ctx(), st.sel_t0, ENTER)) };
            egui::ScrollArea::vertical().id_salt(("builds_bench", r.id)).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: (S5 + 10.0 * (1.0 - k)) as i8, bottom: S5 as i8 }).show(ui, |ui| {
                    crate::motion::with_opacity(ui, k, |ui| {
                        bench::show(ui, cx, st, &env, &mut d, !wide);
                        if !two {
                            ui.add_space(S5);
                            inspect::show(ui, cx, st, &env, &mut d);
                        }
                    });
                });
            });
        }
    });
    if two {
        ui.painter().vline(insp_r.left(), full.y_range(), Stroke::new(1.0, LINE));
        ui.scope_builder(egui::UiBuilder::new().max_rect(insp_r), |ui| {
            let k = if env.reduced { 1.0 } else { ease_out(progress(ui.ctx(), st.target_t0.max(st.sel_t0), ENTER)) };
            egui::ScrollArea::vertical().id_salt(("builds_insp", r.id, format!("{:?}", st.target))).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.add_space(8.0 * (1.0 - k));
                crate::motion::with_opacity(ui, k, |ui| inspect::show(ui, cx, st, &env, &mut d));
            });
        });
    }

    tidy(&mut d);
    let swapped = env.guides.iter().find(|g| d.guide != env.guide.as_ref().map(|x| x.guide_id) && Some(g.guide_id) == d.guide);
    if let Some(g) = swapped {
        // Guia trocado no cabeçalho: é o escolhido também na ficha. Sem nada seu por cima, a build
        // acompanha o guia em vez de ficar guardada.
        guides::pick(ui.ctx(), r.id, &env.guides, g.guide_id);
        if d == draft_of(&Saved::default(), &lib, es, Some(g), r.id) {
            st.saved.remove(&r.id);
        } else {
            st.saved.insert(r.id, d);
        }
        st.sel_t0 = now;
    } else if d == fresh {
        // Igual à do guia deixa de ser sua: volta a acompanhar o guia.
        if st.saved.remove(&r.id).is_some() {
            if let Some(g) = &env.guide {
                guides::pick(ui.ctx(), r.id, &env.guides, g.guide_id);
            }
        }
    } else if d != before {
        st.saved.insert(r.id, d);
    }
    if st.saved != st.persisted {
        crate::user::set(ui.ctx(), KEY_BUILDS, &st.saved);
        st.persisted = st.saved.clone();
    }
}

/// Ordem do arquivo: do lançamento mais novo ao mais antigo.
fn list_order(lib: &Library) -> Vec<u32> {
    let mut v: Vec<&tethys_sync::model::Resonator> = lib.resonators.iter().collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.source_order));
    v.into_iter().map(|r| r.id).collect()
}

/// Sonatas da build (a sua, se editou; senão a do guia), até duas.
fn row_sets(ctx: &egui::Context, st: &BuildsState, cx: &Ctx, id: u32) -> Vec<u32> {
    let mut out: Vec<u32> = vec![];
    match st.saved.get(&id) {
        Some(d) => {
            for s in d.slots.iter().filter_map(|s| s.sonata) {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        None => {
            if let Some(d) = cx.store.detail(id) {
                out = guides::picked(ctx, id, &with_build(&d)).and_then(|b| b.echoes.first()).map(|e| e.sets.iter().map(|s| s.0).collect()).unwrap_or_default();
            }
        }
    }
    out.truncate(2);
    out
}

fn visible(lib: &Library, order: &[u32], query: &str, els: &BTreeSet<u32>) -> Vec<u32> {
    let q = fold(query.trim());
    order
        .iter()
        .copied()
        .filter(|id| {
            let Some(r) = lib.resonator(*id) else { return false };
            (q.is_empty() || r.name.values().any(|n| fold(n).contains(&q))) && (els.is_empty() || els.contains(&r.element_id))
        })
        .collect()
}

fn list_column(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, lib: &Library, order: &[u32], now: f64) {
    let with_build = order.iter().filter(|id| cx.store.detail(**id).is_some_and(|d| d.build.is_some())).count();
    egui::Frame::new().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: S5 as i8, bottom: S3 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::title("Builds", FS_PAGE));
        note(ui, &format!("{with_build} de {} com build nos guias oficiais da Kuro", plural(order.len(), "Resonator", "Resonators")), MUTED);
        ui.add_space(S3);
        search_field(ui, &mut st.query, "Buscar Resonator", f32::INFINITY);
        ui.add_space(S2);
        element_filter(ui, cx, lib, &mut st.els);
        ui.add_space(S2);
        let resp = chip(ui, cx.store, st.mine, None, None, "Minhas", Some(st.saved.len()));
        if action_tip(resp, "Só as builds que você mudou", None).clicked() {
            st.mine = !st.mine;
        }
    });
    let mut list = visible(lib, order, &st.query, &st.els);
    list.retain(|id| !st.mine || st.saved.contains_key(id));
    // ↑/↓ percorrem a lista filtrada (sem campo de texto em foco).
    if !ui.ctx().egui_wants_keyboard_input() && st.sheet.is_none() {
        let step = ui.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
        if step != 0 {
            if let Some(i) = st.sel.and_then(|s| list.iter().position(|x| *x == s)) {
                let j = (i as i32 + step).clamp(0, list.len() as i32 - 1) as usize;
                st.select(list[j], now);
            }
        }
    }
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, LINE));
    egui::ScrollArea::vertical().id_salt("builds_list").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(S2 as i8, S2 as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if list.is_empty() {
                let text = if st.mine && st.saved.is_empty() {
                    "Nenhuma build sua ainda. Mude a arma, um eco ou um nível e ela aparece aqui."
                } else {
                    "Nenhum Resonator passa na busca e nos filtros."
                };
                note(ui, text, MUTED);
                ui.add_space(S2);
                if link(ui, &with_icon(theme::icon::X, "Limpar filtros")).clicked() {
                    st.query.clear();
                    st.els.clear();
                    st.mine = false;
                }
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            for id in list {
                if resonator_row(ui, cx, st, lib, id) {
                    st.select(id, now);
                }
            }
        });
    });
}

/// Filtro de elemento: os seis ícones, alternáveis.
fn element_filter(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, els: &mut BTreeSet<u32>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for e in &lib.elements {
            let on = els.contains(&e.id);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
            let c = element_color(&e.key);
            let p = ui.painter();
            p.circle(rect.center(), 14.5, mix(mix(BASE, CONTROL, hov), with_alpha(c, 0.22), k), Stroke::new(1.0, mix(LINE, c, k)));
            if let Some(i) = &e.icon {
                let tint = if els.is_empty() || on { Color32::WHITE } else { with_alpha(Color32::WHITE, 0.45 + 0.3 * hov) };
                paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(rect.center(), Vec2::splat(18.0)), tint);
            }
            if action_tip(resp, &format!("{} · só este elemento", loc(&e.name)), None).clicked() && !els.remove(&e.id) {
                els.insert(e.id);
            }
        }
    });
}

fn resonator_row(ui: &mut egui::Ui, cx: &Ctx, st: &BuildsState, lib: &Library, id: u32) -> bool {
    let Some(r) = lib.resonator(id) else { return false };
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 52.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }
    let on = st.sel == Some(id);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let has_build = cx.store.detail(id).is_some_and(|d| d.build.is_some());
    let edited = st.saved.contains_key(&id);
    let dim = if has_build || edited { 1.0 } else { 0.55 };
    let tint = element_color(&element_key(lib, r));
    let p = ui.painter();
    p.rect_filled(rect, R_CONTROL, mix(with_alpha(STAR, 0.035 * hov), ACTIVE, k));
    if on {
        p.rect_stroke(rect, R_CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    }
    let ar = Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(36.0));
    avatar(ui, cx.store, ar, r.icon.as_deref(), mix(with_alpha(tint, 0.35), tint, k));
    let sets = row_sets(ui.ctx(), st, cx, id);
    let right = sets.len() as f32 * 22.0 + 6.0;
    let tx = ar.right() + S3;
    let p = ui.painter();
    text_elided(p, pos2(tx, rect.top() + 9.0), loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), with_alpha(mix(TEXT, STAR, k), dim), rect.right() - tx - right - 6.0);
    // Elemento e de quem é a build.
    let el = lib.element(r.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default();
    p.circle_filled(pos2(tx + 3.0, rect.top() + 36.0), 3.0, with_alpha(tint, dim));
    let g = p.layout_no_wrap(format!("{el} · "), FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, dim));
    let gw = g.size().x;
    p.galley(pos2(tx + 10.0, rect.top() + 29.0), g, MUTED);
    let (whose, wc) = match (edited, has_build) {
        (true, _) => ("sua", STAR),
        (false, true) => ("do guia", MUTED),
        (false, false) => ("sem guia", FAINT),
    };
    text_elided(p, pos2(tx + 10.0 + gw, rect.top() + 29.0), whose, FontId::proportional(FS_LABEL - 1.0), with_alpha(wc, dim), rect.right() - tx - 10.0 - gw - right);
    for (i, sid) in sets.iter().enumerate() {
        if let Some(icon) = lib.sonata(*sid).and_then(|s| s.icon.as_deref()) {
            let c = pos2(rect.right() - 14.0 - i as f32 * 22.0, rect.center().y);
            ui.painter().circle_filled(c, 10.0, CONTROL);
            paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(c, Vec2::splat(18.0)), with_alpha(Color32::WHITE, dim));
        }
    }
    let sub = match (has_build, edited) {
        (_, true) => "Sua build editada",
        (true, false) => "Build do guia mais curtido",
        (false, false) => "Sem guia: build do zero",
    };
    rich_tip(resp, Some(&el), loc(&r.name), sub, Some("Clique para abrir · ↑ ↓ trocam")).clicked()
}
