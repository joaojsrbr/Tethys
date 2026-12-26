//! Escolher pessoa, arma ou eco. A folha ocupa só o lado da conta: o time continua à vista. Cada arma
//! e cada eco diz quanto o time ganha ou perde com ele, jogando as rotações de verdade com a troca feita.

use super::super::*;
use super::bits;
use super::draft::{self, Draft};
use super::{model, scroll, CalcState, Work};
use crate::app::Ctx;
use crate::motion::{ease_out, progress, Grid, QUICK};
use egui::{pos2, vec2, Align2, Id, Key};
use std::collections::HashMap;
use tethys_calc::run::Run;
use tethys_sync::model::{Echo, Weapon};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Person,
    Weapon,
    /// O encaixe que recebe o eco.
    Echo(usize),
}

pub struct Sheet {
    pub kind: Kind,
    pub q: String,
    cost: Option<u8>,
    sonata: Option<u32>,
    rarity: Option<u8>,
    t0: f64,
    /// A busca ganha o foco ao abrir (no toque não: o teclado cobriria a lista).
    focus: bool,
    /// Quanto cada opção rende, na conta `seq`.
    seq: u64,
    gains: HashMap<u32, f64>,
}

impl Sheet {
    pub fn new(kind: Kind, now: f64) -> Sheet {
        Sheet { kind, q: String::new(), cost: None, sonata: None, rarity: None, t0: now, focus: true, seq: 0, gains: HashMap::new() }
    }
}

/// Voltas jogadas por quadro enquanto a lista enche.
const PER_FRAME: usize = 8;
const ENTER: f32 = 0.22;

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    // Vaga vazia: a folha é a de pessoas, e não tem de onde voltar.
    let mut sh = st.sheet.take();
    let empty = w.me().is_none();
    let kind = if empty { Kind::Person } else { sh.as_ref().map_or(Kind::Person, |s| s.kind) };
    let t0 = sh.as_ref().map_or(0.0, |s| s.t0);
    let k = if w.reduced || empty { 1.0 } else { ease_out(progress(ui.ctx(), t0, ENTER)) };
    let mut close = false;
    let m = if ui.available_width() < 520.0 { side(ui) } else { S5 as i8 };
    let old = ui.opacity();
    ui.set_opacity(old * k);
    egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S4 as i8, bottom: S3 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = S2;
        let (title, note) = heading(w, kind, st.crew.slot);
        ui.horizontal(|ui| {
            if !empty && icon_btn(ui, theme::icon::ARROW_LEFT, "Voltar à conta", Some("Esc"), true).clicked() {
                close = true;
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(theme::title(title, FS_READOUT)).truncate());
                ui.add(egui::Label::new(RichText::new(note).size(FS_LABEL).color(MUTED)).wrap());
            });
        });
        match &mut sh {
            Some(s) if kind != Kind::Person => {
                let hint = if kind == Kind::Weapon { "Buscar arma" } else { "Buscar eco" };
                search(ui, &mut s.q, hint, &mut s.focus);
                match kind {
                    Kind::Weapon => weapon_filters(ui, w, s),
                    _ => echo_filters(ui, cx, w, s),
                }
            }
            _ => {
                let mut focus = sh.as_mut().is_some_and(|s| std::mem::take(&mut s.focus));
                search(ui, &mut st.crew.query, "Buscar pessoa", &mut focus);
                teams::candidate_filters(ui, cx, &mut st.crew, w.lib);
            }
        }
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, LINE));
    let mut done = false;
    scroll(("calc_pick", format!("{kind:?}"), w.slot)).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S3 as i8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            done = match (&mut sh, kind) {
                (Some(s), Kind::Weapon) => weapons(ui, cx, st, w, s),
                (Some(s), Kind::Echo(i)) => echoes(ui, cx, st, w, s, i),
                _ => people_grid(ui, cx, st, w),
            };
        });
    });
    ui.set_opacity(old);
    if !close && !done && !empty {
        st.sheet = sh;
    }
}

fn search(ui: &mut egui::Ui, q: &mut String, hint: &str, focus: &mut bool) {
    let r = search_field(ui, q, hint, f32::INFINITY);
    if std::mem::take(focus) && !theme::compact(ui.ctx()) {
        r.request_focus();
    }
    // ↓ sai da busca direto para a grade (`ListKeys` pega a mesma seta).
    if r.has_focus() && ui.input(|i| i.key_pressed(Key::ArrowDown)) {
        r.surrender_focus();
    }
}

fn heading(w: &Work, kind: Kind, slot: usize) -> (String, String) {
    let name = w.me().map(|p| w.name(p.id).to_owned()).unwrap_or_default();
    match kind {
        Kind::Person if w.me().is_none() => match slot {
            0 => ("Quem é o principal?".into(), "A pessoa que dá o dano. Os colegas vêm depois, na ordem dos guias.".into()),
            _ => ("Quem entra no time?".into(), "Na ordem em que os guias do principal citam cada um.".into()),
        },
        Kind::Person => (format!("Trocar {name}"), "A build de quem sai continua guardada.".into()),
        Kind::Weapon => (format!("Arma de {name}"), "A porcentagem é o quanto o time muda com ela no refinamento que você tem, ou em R1.".into()),
        Kind::Echo(i) => {
            let free = w.es.zip(w.me()).map(|(es, p)| draft::cost_free(w.lib, es, &p.d, i));
            let cost = free.map_or(String::new(), |f| format!(" Custo livre: {}.", f.max(0)));
            let lead = if i == 0 { "É o eco principal: a habilidade e o bônus dele entram na conta." } else { "Deste encaixe contam os atributos e a sonata." };
            (format!("Eco {} de {name}", i + 1), format!("{lead}{cost}"))
        }
    }
}

// ---------------------------------------------------------------------------
// Pessoas
// ---------------------------------------------------------------------------

/// Quem pode entrar na vaga, com busca e filtros, dentro da rolagem de quem chama.
pub fn people(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let (title, note) = heading(w, Kind::Person, st.crew.slot);
    bits::block_head(ui, &title, &note, |_| {});
    ui.add_space(S2);
    search(ui, &mut st.crew.query, "Buscar pessoa", &mut false);
    ui.add_space(S2);
    teams::candidate_filters(ui, cx, &mut st.crew, w.lib);
    ui.add_space(S3);
    people_grid(ui, cx, st, w);
}

fn people_grid(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) -> bool {
    if super::measured::suggest(ui, cx, st, w) {
        return true;
    }
    let now = crate::views::convene::now_unix();
    let (sch, _) = crate::views::convene::schedule(ui.ctx(), &cx.store.data_dir);
    let filling = w.me().is_none();
    let builds = &st.builds;
    let picked = teams::candidates(ui, cx, &mut st.crew, w.lib, w.roster, sch.as_deref(), now, |id| builds.contains_key(&id));
    if picked {
        let (sel, slot) = (st.crew.sel, st.crew.slot);
        // Montando o time: a próxima vaga vazia já abre.
        let t = &st.crew.teams[sel];
        let next = (0..super::SLOTS).find(|s| t.slot(*s).is_none()).filter(|_| filling);
        st.select(sel, next.unwrap_or(slot));
        st.crew.query.clear();
    }
    picked
}

// ---------------------------------------------------------------------------
// Quanto cada opção rende
// ---------------------------------------------------------------------------

/// O total do time com outra build em quem está aberto.
fn total_with(st: &CalcState, w: &Work, d: Draft) -> f64 {
    let Some(me) = w.me() else { return 0.0 };
    let changed = model::Person { d, ..me.clone() };
    let order = st.crew.teams[st.crew.sel].order(w.ranks);
    let turn = order.iter().filter_map(|i| if *i == w.slot { Some(&changed) } else { w.people[*i].as_ref() });
    let team = model::team_of(w.lib, w.es, w.roster, &w.lab.dex, w.foe, turn);
    Run::new(&w.lab.dex, w.es, &team).total()
}

/// Joga as rotações com mais algumas opções. Devolve `true` quando não falta nenhuma.
fn fill(ui: &egui::Ui, st: &CalcState, w: &mut Work, sh: &mut Sheet, ids: &[u32], try_on: impl Fn(&mut Work, u32) -> Draft) -> bool {
    if sh.seq != w.report.seq {
        sh.seq = w.report.seq;
        sh.gains.clear();
    }
    if w.report.total <= 0.0 {
        return true;
    }
    let todo: Vec<u32> = ids.iter().copied().filter(|id| !sh.gains.contains_key(id)).take(PER_FRAME).collect();
    for id in &todo {
        let d = try_on(w, *id);
        let g = total_with(st, w, d) / w.report.total - 1.0;
        sh.gains.insert(*id, g);
    }
    if !todo.is_empty() {
        ui.ctx().request_repaint();
    }
    todo.len() < PER_FRAME
}

/// O selo do ganho no canto da peça; nada enquanto a conta dela não chegou.
fn gain_tag(ui: &egui::Ui, r: Rect, g: Option<f64>, now: bool) {
    let (text, c) = match g {
        _ if now => ("em uso".to_owned(), STAR),
        Some(g) => (bits::gain(g), bits::gain_color(g)),
        None => return,
    };
    let p = ui.painter();
    let g = p.layout_no_wrap(text, bits::bold(FS_CONTROL), c);
    let q = Rect::from_min_size(pos2(r.right() - g.size().x - 20.0, r.top() + 7.0), g.size() + vec2(12.0, 5.0));
    p.rect_filled(q, 9.0, with_alpha(BASE, 0.88));
    p.galley(q.min + vec2(6.0, 2.5), g, c);
}

/// A caixa de uma opção, com o hover e o que está em uso.
fn tile(ui: &egui::Ui, resp: &Response, slot: Rect, on: bool, reduced: bool) -> Rect {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
    let r = if reduced { slot } else { slot.translate(vec2(0.0, -2.0 * hov)) };
    let k = if on { 1.0 } else { 0.0 };
    ui.painter().rect(r, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(LINE, with_alpha(STAR, 0.4), hov.max(k))), egui::StrokeKind::Inside);
    crate::motion::focus_ring(ui, resp, r, R_PANEL);
    r
}

fn group(ui: &mut egui::Ui, title: &str, aside: &str) {
    ui.add_space(S2);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(FS_CONTROL).family(theme::strong()).color(STAR));
        ui.label(RichText::new(aside).size(FS_LABEL).color(MUTED));
    });
    ui.add_space(S2);
}

// ---------------------------------------------------------------------------
// Armas
// ---------------------------------------------------------------------------

fn kind_of(w: &Work) -> u32 {
    w.me().and_then(|p| w.lib.resonator(p.id)).map_or(0, |r| r.weapon_type_id)
}

fn weapon_filters(ui: &mut egui::Ui, w: &Work, sh: &mut Sheet) {
    let kind = kind_of(w);
    let mut rars: Vec<u8> = w.lib.weapons.iter().filter(|x| x.weapon_type_id == kind).map(|x| x.rarity).collect();
    rars.sort_unstable_by(|a, b| b.cmp(a));
    rars.dedup();
    let opts: Vec<Option<u8>> = std::iter::once(None).chain(rars.into_iter().map(Some)).collect();
    let labels: Vec<String> = opts.iter().map(|r| r.map_or("Todas".to_owned(), |r| format!("{r}★"))).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let cur = opts.iter().position(|r| *r == sh.rarity).unwrap_or(0);
    if let Some(i) = segmented(ui, "calc_pick_rar", &refs, cur) {
        sh.rarity = opts[i];
    }
}

fn weapons(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, sh: &mut Sheet) -> bool {
    let (lib, roster) = (w.lib, w.roster);
    let kind = kind_of(w);
    let q = fold(sh.q.trim());
    let guide: Vec<u32> = w.me().and_then(|p| p.guide()).map(|g| g.weapons.clone()).unwrap_or_default();
    let now = w.me().and_then(|p| p.d.weapon);
    let mut list: Vec<&Weapon> = lib.weapons.iter().filter(|x| x.weapon_type_id == kind && sh.rarity.is_none_or(|r| x.rarity == r) && (q.is_empty() || x.name.values().any(|n| fold(n).contains(&q)))).collect();
    if list.is_empty() {
        if empty_filtered(ui, "Nenhuma arma", "Nada passa na busca e na raridade escolhida.") {
            sh.q.clear();
            sh.rarity = None;
        }
        return false;
    }
    let place = |id: u32| guide.iter().position(|g| *g == id).unwrap_or(usize::MAX);
    list.sort_by_key(|x| (place(x.id), std::cmp::Reverse(x.rarity), x.source_order));
    let store = cx.store;
    let ids: Vec<u32> = list.iter().map(|x| x.id).collect();
    let ready = fill(ui, st, w, sh, &ids, |w, id| {
        w.lab.weapon(store, w.lib, id);
        let mut d = w.me().map(|p| p.d.clone()).unwrap_or_default();
        draft::equip(&mut d, Some(id));
        d
    });
    // A ordem só muda quando todas as contas chegaram: a lista não anda debaixo do ponteiro.
    if ready {
        list.sort_by(|a, b| sh.gains.get(&b.id).unwrap_or(&0.0).total_cmp(sh.gains.get(&a.id).unwrap_or(&0.0)));
    }
    let tw = fill_width(ui.available_width(), 158.0, S2);
    let side = (tw - 20.0).min(112.0);
    let mut pick = None;
    let mut keys = ListKeys::begin(ui, "calc_weapons");
    let mut grid = Grid::begin(ui, "calc_weapons", crate::motion::key_of(list.iter().map(|x| x.id as u64)));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        for x in list {
            let (slot, _) = ui.allocate_exact_size(vec2(tw, side + 78.0), Sense::hover());
            let (slot, a) = grid.item(x.id as u64, slot);
            let resp = ui.interact(slot, Id::unique(("calc_wtile", x.id)), Sense::click());
            keys.item(ui, x.id, &resp);
            if !ui.is_rect_visible(slot) {
                continue;
            }
            let on = now == Some(x.id);
            crate::motion::with_opacity(ui, a, |ui| {
                let r = tile(ui, &resp, slot, on, w.reduced);
                let ar = Rect::from_center_size(pos2(r.center().x, r.top() + 10.0 + side / 2.0), Vec2::splat(side));
                bits::weapon_art(ui, store, x, ar);
                let at = place(x.id);
                if at != usize::MAX {
                    bits::tag(ui.painter(), r.min + Vec2::splat(7.0), &format!("{}ª do guia", at + 1));
                }
                gain_tag(ui, r, sh.gains.get(&x.id).copied(), on);
                let y = ar.bottom() + 8.0;
                let p = ui.painter();
                text_elided(p, pos2(r.left() + 10.0, y), loc(&x.name), bits::bold(FS_CONTROL), STAR, r.width() - 20.0);
                let s = p.text(pos2(r.left() + 10.0, y + 21.0), Align2::LEFT_TOP, bits::stars(x.rarity), bits::sans(FS_LABEL - 1.0), theme::rarity_color(x.rarity));
                if let Some(n) = roster.refinement(x.id) {
                    p.text(pos2(s.right() + S2, y + 20.0), Align2::LEFT_TOP, format!("sua, R{n}"), bits::sans(FS_LABEL), CALM);
                }
                if let Some(k) = w.lab.dex.weapons.get(&x.id) {
                    let sub = k.sub.as_ref().map(|(key, c)| format!(" · {} {}", bits::tiny_name(lib, key), bits::stat_value(key, c.at(model::TOP)))).unwrap_or_default();
                    text_elided(p, pos2(r.left() + 10.0, y + 39.0), &format!("ATQ {}{sub}", bits::full(k.atk.at(model::TOP).floor())), bits::sans(FS_LABEL), MUTED, r.width() - 20.0);
                }
            });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, loc(&x.name)));
            let det = store.weapon_detail(x.id).filter(|_| resp.hovered());
            let body = det.as_ref().and_then(|d| d.passive.clone()).map(|t| unfilled_params(&t).0).unwrap_or_default();
            let kick = det.as_ref().and_then(|d| d.passive_name.clone()).unwrap_or_else(|| bits::stars(x.rarity));
            if rich_tip(resp, Some(&kick), loc(&x.name), &body, Some("Clique para equipar")).clicked() {
                pick = Some(x.id);
            }
        }
    });
    grid.end(ui.ctx());
    if pick.is_none() {
        keys.end(ui.ctx());
    }
    let Some(id) = pick else { return false };
    if let Some(p) = w.me_mut() {
        draft::equip(&mut p.d, Some(id));
    }
    true
}

// ---------------------------------------------------------------------------
// Ecos
// ---------------------------------------------------------------------------

fn echo_filters(ui: &mut egui::Ui, cx: &Ctx, w: &Work, sh: &mut Sheet) {
    let Kind::Echo(i) = sh.kind else { return };
    let pool = draft::pool(w.lib);
    let costs = [None, Some(4u8), Some(3), Some(1)];
    let labels = costs.map(|c| c.map_or("Todos".to_owned(), |c| format!("Custo {c}")));
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let cur = costs.iter().position(|c| *c == sh.cost).unwrap_or(0);
    if let Some(k) = segmented(ui, "calc_pick_cost", &refs, cur) {
        sh.cost = costs[k];
    }
    // As sonatas da build vêm primeiro.
    let used: Vec<u32> = w.me().map(|p| p.d.slots.iter().filter_map(|s| s.sonata).collect()).unwrap_or_default();
    let piece = w.me().and_then(|p| p.d.slots.get(i)).and_then(|s| s.sonata);
    let mut sons: Vec<_> = w.lib.sonatas.iter().filter(|s| pool.iter().any(|e| e.sonatas.contains(&s.id))).collect();
    sons.sort_by_key(|s| (Some(s.id) != piece, !used.contains(&s.id), std::cmp::Reverse(s.id)));
    egui::ScrollArea::horizontal().id_salt("calc_pick_son").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S1;
            for so in sons {
                let on = sh.sonata == Some(so.id);
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
                let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, QUICK);
                ui.painter().circle(r.center(), 15.0, mix(mix(BASE, CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(if used.contains(&so.id) { LINE_STRONG } else { LINE }, STAR, k)));
                if let Some(icon) = &so.icon {
                    let a = if sh.sonata.is_none() || on { 1.0 } else { 0.45 + 0.4 * hov };
                    paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(r.center(), Vec2::splat(22.0)), with_alpha(Color32::WHITE, a));
                }
                crate::motion::focus_ring(ui, &resp, r, 16);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, loc(&so.name)));
                let body = so.effects.iter().map(|e| format!("{}{}", e.pieces.map_or(String::new(), |n| format!("**{n} peças** ")), unfilled_params(&e.text).0)).collect::<Vec<_>>().join("\n");
                let kick = if used.contains(&so.id) { "Sonata desta build" } else { "Sonata" };
                if rich_tip(resp, Some(kick), loc(&so.name), &body, Some(if on { "Clique para tirar o filtro" } else { "Clique para ver só estes" })).clicked() {
                    sh.sonata = if on { None } else { Some(so.id) };
                }
            }
        });
    });
}

/// Põe o eco no encaixe, com a sonata que a pessoa filtrou, se ele tem mais de uma.
fn put(w: &Work, d: &mut Draft, base: &Draft, i: usize, id: u32, sonata: Option<u32>) {
    if d.slots.get(i).is_some_and(|s| s.echo == Some(id)) {
        return;
    }
    draft::forget_echo(d, i);
    draft::assign_echo(w.lib, w.es, base, d, i, id);
    if let (Some(s), Some(e)) = (sonata, w.lib.echo(id)) {
        if e.sonatas.contains(&s) {
            d.slots[i].sonata = Some(s);
        }
    }
}

fn echoes(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, sh: &mut Sheet, i: usize) -> bool {
    let (lib, store) = (w.lib, cx.store);
    let Some(p) = w.me() else { return false };
    let base = draft::base_of(lib, w.es, p.guide(), &p.d);
    let d = p.d.clone();
    let guide_echo = base.slots.iter().find_map(|s| s.echo).filter(|_| i == 0);
    let free = w.es.map(|es| draft::cost_free(lib, es, &d, i));
    let piece = d.slots.get(i).and_then(|s| s.sonata);
    let planned = d.slots.get(i).map_or(0, |s| draft::slot_cost(lib, s));
    let q = fold(sh.q.trim());
    let mut list: Vec<&Echo> = draft::pool(lib)
        .into_iter()
        .filter(|e| (q.is_empty() || e.name.values().any(|n| fold(n).contains(&q))) && sh.cost.is_none_or(|c| draft::echo_cost(e) == c) && sh.sonata.is_none_or(|s| e.sonatas.contains(&s)))
        .collect();
    if list.is_empty() {
        if empty_filtered(ui, "Nenhum eco", "Nada passa na busca e nos filtros escolhidos.") {
            sh.q.clear();
            sh.cost = None;
            sh.sonata = None;
        }
        return false;
    }
    let over = |e: &Echo| free.is_some_and(|f| draft::echo_cost(e) as i64 > f);
    let fits = |e: &Echo| Some(e.id) == guide_echo || (piece.is_some_and(|s| e.sonatas.contains(&s)) && draft::echo_cost(e) == planned);
    list.sort_by(|a, b| over(a).cmp(&over(b)).then((Some(a.id) != guide_echo).cmp(&(Some(b.id) != guide_echo))).then(fits(b).cmp(&fits(a))).then(b.class.cmp(&a.class)).then_with(|| loc(&a.name).cmp(loc(&b.name))));
    let ids: Vec<u32> = list.iter().map(|e| e.id).collect();
    let sonata = sh.sonata;
    let ready = fill(ui, st, w, sh, &ids, |w, id| {
        w.lab.echo(store, w.lib, id);
        let mut x = d.clone();
        put(w, &mut x, &base, i, id, sonata);
        x
    });
    if ready {
        let g = |e: &Echo| (sh.gains.get(&e.id).copied().unwrap_or(0.0) * 2000.0).round() as i64;
        list.sort_by_key(|e| (over(e), std::cmp::Reverse(g(e))));
    }
    // Trocar o filtro de sonata muda com qual delas o eco entra.
    let salt = sonata.unwrap_or(0) as u64;
    let split = list.iter().position(|e| over(e)).unwrap_or(list.len());
    let mut pick = None;
    let mut keys = ListKeys::begin(ui, "calc_echoes");
    let mut grid = Grid::begin(ui, "calc_echoes", crate::motion::key_of(list.iter().map(|e| e.id as u64).chain([salt])));
    let (fit, big) = list.split_at(split);
    for (part, title) in [(fit, "Cabem no custo"), (big, "Passam do custo")] {
        if part.is_empty() {
            continue;
        }
        let aside = match (title, ready) {
            ("Passam do custo", _) => "troque outro eco antes",
            (_, true) => "do que mais rende ao que menos",
            _ => "calculando",
        };
        group(ui, title, &format!("{} · {aside}", part.len()));
        if let Some(id) = echo_grid(ui, cx, w, sh, &d, i, part, guide_echo, title == "Passam do custo", &mut keys, &mut grid) {
            pick = Some(id);
        }
        ui.add_space(S2);
    }
    grid.end(ui.ctx());
    if pick.is_none() {
        keys.end(ui.ctx());
    }
    let Some(id) = pick else { return false };
    let mut x = d;
    put(w, &mut x, &base, i, id, sonata);
    if let Some(p) = w.me_mut() {
        p.d = x;
    }
    st.edit = Some(i);
    true
}

#[allow(clippy::too_many_arguments)]
fn echo_grid(ui: &mut egui::Ui, cx: &Ctx, w: &Work, sh: &Sheet, d: &Draft, i: usize, list: &[&Echo], guide: Option<u32>, over: bool, keys: &mut ListKeys, grid: &mut Grid) -> Option<u32> {
    let (lib, store) = (w.lib, cx.store);
    let tw = fill_width(ui.available_width(), 138.0, S2);
    let side = (tw - 20.0).min(104.0);
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        for e in list {
            let (slot, _) = ui.allocate_exact_size(vec2(tw, side + 64.0), Sense::hover());
            let (slot, a) = grid.item(e.id as u64, slot);
            let resp = ui.interact(slot, Id::unique(("calc_etile", e.id)), Sense::click());
            keys.item(ui, e.id, &resp);
            if !ui.is_rect_visible(slot) {
                continue;
            }
            let cost = draft::echo_cost(e);
            let on = d.slots.get(i).and_then(|s| s.echo) == Some(e.id);
            let other = d.slots.iter().enumerate().find(|(j, s)| *j != i && s.echo == Some(e.id)).map(|x| x.0);
            crate::motion::with_opacity(ui, a * if over { 0.55 } else { 1.0 }, |ui| {
                let r = tile(ui, &resp, slot, on, w.reduced);
                let ar = Rect::from_center_size(pos2(r.center().x, r.top() + 12.0 + side / 2.0), Vec2::splat(side));
                if let Some(icon) = &e.icon {
                    paint_object(ui, &store.asset_uri(icon), ar, Color32::WHITE);
                }
                let tag = if Some(e.id) == guide { Some("guia".to_owned()) } else { other.map(|j| format!("no eco {}", j + 1)) };
                if let Some(t) = tag {
                    bits::tag(ui.painter(), r.min + Vec2::splat(7.0), &t);
                }
                gain_tag(ui, r, sh.gains.get(&e.id).copied(), on);
                let y = ar.bottom() + 6.0;
                text_elided(ui.painter(), pos2(r.left() + 10.0, y), loc(&e.name), bits::bold(FS_CONTROL), STAR, r.width() - 20.0);
                let sons: Vec<&str> = e.sonatas.iter().filter_map(|s| lib.sonata(*s)).filter_map(|s| s.icon.as_deref()).take(4).collect();
                let cy = y + 30.0;
                ui.painter().text(pos2(r.left() + 10.0, cy), Align2::LEFT_CENTER, format!("C{cost}"), bits::sans(FS_LABEL), MUTED);
                for (k, icon) in sons.iter().rev().enumerate() {
                    paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(pos2(r.right() - 19.0 - 20.0 * k as f32, cy), Vec2::splat(18.0)), Color32::WHITE);
                }
            });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, loc(&e.name)));
            let skill = store.echo_detail(e.id).filter(|_| resp.hovered()).and_then(|x| x.skill_short.clone()).map(|s| unfilled_params(&s).0).unwrap_or_default();
            let sons = e.sonatas.iter().filter_map(|s| lib.sonata(*s)).map(|s| loc(&s.name)).collect::<Vec<_>>().join(", ");
            let twin = if other.is_some() { "\n\n**Repetido:** o mesmo eco duas vezes conta uma peça só da sonata." } else { "" };
            let body = format!("{skill}\n\nSonatas: {sons}{twin}");
            if rich_tip(resp, Some(&format!("{} · custo {cost}", draft::class_name(e.class))), loc(&e.name), body.trim(), Some("Clique para pôr no encaixe")).clicked() {
                out = Some(e.id);
            }
        }
    });
    out
}
