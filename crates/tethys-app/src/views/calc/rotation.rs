//! A rotação do time em ordem: cada aperto é uma coluna, os bônus que mais pesam correm por baixo no
//! trecho em que valem, e a sequência de quem está aberto se edita na lista (arrastar, trocar as
//! vezes, tirar, pôr outro golpe).

use super::super::*;
use super::bits::{self, Field};
use super::{model, moves, CalcState, Tab, Work};
use crate::app::Ctx;
use crate::motion::{QUICK, SETTLE};
use egui::{pos2, vec2, Align, Align2, Id, Key, Layout, UiBuilder};
use tethys_calc::kit::{tune_break, Group, Kit, Move, SWAP, TUNE_BREAK};
use tethys_calc::negative;
use tethys_calc::run::{Run, Step};

#[derive(Default)]
pub struct Open {
    /// Linha sendo arrastada: de onde saiu e onde está o ponteiro.
    drag: Option<(usize, f32)>,
    /// Passo apontado no gráfico, para a lista mostrar o mesmo: (pessoa, posição).
    hot: Option<(u32, usize)>,
}

const BARS: f32 = 128.0;
const LANE: f32 = 25.0;
const LANES: usize = 7;
const ROW: f32 = 36.0;

pub fn show(ui: &mut egui::Ui, _cx: &Ctx, st: &mut CalcState, w: &mut Work) {
    let Some(who) = w.who() else { return };
    let report = w.report.clone();
    st.rotation.hot = None;
    if report.run.steps.is_empty() {
        bits::note(ui, "Ninguém tem golpe na sequência. Ponha um abaixo.", MUTED);
    } else {
        lap_bar(ui, st, w);
        chart(ui, st, w);
    }
    ui.add_space(S5);
    editor(ui, st, w, who);
}

// ---------------------------------------------------------------------------
// O gráfico
// ---------------------------------------------------------------------------

/// Qual das rotações o gráfico mostra. Some quando todas saem iguais.
fn lap_bar(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work) {
    let run = &w.report.run;
    if run.laps.len() < 2 {
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = S1;
        for i in 0..run.laps.len() {
            let on = i == w.lap;
            let name = bits::lap_name(run, i);
            let a = ui.painter().layout_no_wrap(name.clone(), bits::sans(FS_LABEL), Color32::PLACEHOLDER);
            let b = ui.painter().layout_no_wrap(bits::dmg(run.lap_total(i)), bits::bold(FS_LABEL), Color32::PLACEHOLDER);
            let (r, resp) = ui.allocate_exact_size(vec2(a.size().x + b.size().x + S2 + 20.0, 28.0), Sense::click());
            bits::wash(ui, &resp, r, on);
            let c = if on { STAR } else { MUTED };
            let y = r.center().y - a.size().y / 2.0;
            let bx = r.left() + 10.0 + a.size().x + S2;
            ui.painter().galley(pos2(r.left() + 10.0, y), a, c);
            ui.painter().galley(pos2(bx, y), b, if on { STAR } else { TEXT });
            crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name.clone()));
            let tip = if i == 0 { "Quem abre entra sem Intro, e nenhum bônus chega de antes." } else { "Quem abre recebe a Outro da última pessoa e entra com Intro." };
            if rich_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), None, &name, tip, None).clicked() && !on {
                st.lap = (i + 1 < run.laps.len()).then_some(i);
                st.play = None;
            }
        }
    });
    ui.add_space(S3);
}

/// Os bônus que ligam no meio da rotação e mais pesam nela.
fn lanes(w: &Work) -> Vec<usize> {
    let run = &w.report.run;
    let mut v: Vec<(usize, f64)> = (0..run.pieces.len()).filter(|i| super::buffs::on(&run.pieces[*i]) && !run.pieces[*i].always()).map(|i| (i, w.report.worth(i))).filter(|x| x.1 > 0.001).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(LANES);
    v.into_iter().map(|x| x.0).collect()
}

/// Quantos acúmulos da peça valem no passo.
fn held(run: &Run, s: &Step, piece: usize) -> u32 {
    run.shots[s.shots.clone()].iter().filter_map(|x| x.pieces.iter().find(|p| p.0 as usize == piece)).map(|p| p.1).max().unwrap_or(0)
}

fn chart(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work) {
    let report = w.report.clone();
    let run = &report.run;
    let steps = report.steps(w.lap);
    let n = steps.len();
    let whole = run.lap_total(w.lap).max(1.0);
    let full = ui.available_width();
    let cw = (full / n as f32).clamp(11.0, 56.0);
    let list = lanes(w);
    let totals: Vec<f64> = steps.iter().map(|s| run.step_total(s)).collect();
    let peak = totals.iter().copied().fold(1.0, f64::max);
    let size = vec2(cw * n as f32, BARS + 26.0 + LANE * list.len() as f32 + if list.is_empty() { 0.0 } else { S2 });
    egui::ScrollArea::horizontal().id_salt("calc_chart").auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let base = area.top() + BARS;
        let col = |i: usize| Rect::from_min_max(pos2(area.left() + cw * i as f32, area.top()), pos2(area.left() + cw * (i + 1) as f32, base));
        // De quem é cada trecho.
        let mut i = 0;
        while i < n {
            let o = steps[i].owner;
            let j = (i..n).find(|k| steps[*k].owner != o).unwrap_or(n);
            let id = run.members[o].id;
            let (tint, name) = (w.tint(id), w.name(id).to_owned());
            let seg = Rect::from_min_max(pos2(col(i).left(), base), pos2(col(j - 1).right() - 2.0, base + 22.0));
            let resp = ui.interact(seg, Id::unique(("calc_seg", i)), Sense::click());
            let on = o == w.who().unwrap_or(usize::MAX);
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
            ui.painter().hline(seg.x_range(), seg.top() + 1.0, Stroke::new(1.5, with_alpha(tint, if on { 1.0 } else { 0.45 + 0.4 * hov })));
            // Trecho curto demais para o nome: a dica diz de quem é, em vez de colar no vizinho.
            let g = ui.painter().layout_no_wrap(name.clone(), bits::sans(FS_LABEL), mix(if on { STAR } else { MUTED }, STAR, hov));
            let fits = g.size().x + S1 <= seg.width();
            if fits {
                ui.painter().galley(pos2(seg.left(), seg.top() + 5.0), g, STAR);
            }
            crate::motion::focus_ring(ui, &resp, seg, 4);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Abrir a sequência de {name}")));
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let resp = if fits { resp } else { action_tip(resp, &name, None) };
            if resp.clicked() {
                if let Some(s) = w.slot_of(id) {
                    st.play = None;
                    st.select(st.crew.sel, s);
                }
            }
            i = j;
        }
        for (i, s) in steps.iter().enumerate() {
            let c = col(i);
            let id = run.members[s.owner].id;
            let tint = w.tint(id);
            let resp = ui.interact(c, Id::unique(("calc_step", i)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
            // Tocando: o que já saiu fica aceso, o de agora sobe, o resto espera apagado.
            let (grow, lit) = match w.playing {
                None => (1.0, 1.0),
                Some((at, _)) if i < at => (1.0, 1.0),
                Some((at, k)) if i == at => (crate::motion::ease_out((k * 1.8).min(1.0)), 1.0),
                _ => (1.0, 0.22),
            };
            let t = if w.reduced || ui.input(|i| i.pointer.any_down()) { 0.0 } else { SETTLE };
            let f = ui.ctx().animate_value_with_time(resp.id.with("v"), (totals[i] / peak) as f32, t);
            if hov > 0.0 {
                ui.painter().rect_filled(c, 3.0, with_alpha(STAR, 0.05 * hov));
            }
            let h = (f * (BARS - 8.0) * grow).max(2.0);
            let gap = (cw * 0.14).clamp(1.0, 5.0);
            let bar = Rect::from_min_max(pos2(c.left() + gap, base - h), pos2(c.right() - gap, base));
            let color = if totals[i] > 0.0 { mix(tint, STAR, 0.35 * hov) } else { LINE_STRONG };
            ui.painter().rect_filled(bar, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, with_alpha(color, lit));
            crate::motion::focus_ring(ui, &resp, c, 4);
            if resp.hovered() || resp.has_focus() {
                st.rotation.hot = s.at.map(|a| (id, a));
            }
            let times = if s.times > 1 { format!(" {}×", s.times) } else { String::new() };
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}{times}: {}", s.name, bits::full(totals[i]))));
            let clicked = resp.clicked();
            resp.on_hover_ui(|ui| {
                tip_title(ui, &format!("{}{times}", s.name), Some(w.name(id)));
                let share = totals[i] / whole * 100.0;
                tip_body(ui, &if totals[i] > 0.0 { format!("**{}**, {}% da rotação.", bits::full(totals[i]), bits::short(share)) } else { bits::missing(run, s.owner, &s.key).unwrap_or_else(|| "Não dá dano.".into()) });
                if s.at.is_none() {
                    tip_hint(ui, "Sai sozinho na troca.");
                }
                let mut names: Vec<&str> = vec![];
                for l in &s.lit {
                    let x = run.pieces[*l as usize].label.as_str();
                    if !names.contains(&x) {
                        names.push(x);
                    }
                }
                if !names.is_empty() {
                    tip_body(ui, &format!("Liga: {}.", names.join(", ")));
                }
                tip_hint(ui, "Clique para abrir a conta deste golpe.");
            });
            if clicked {
                if let Some(slot) = w.slot_of(id) {
                    st.play = None;
                    st.select(st.crew.sel, slot);
                    if !s.shots.is_empty() {
                        st.tab = Tab::Moves;
                        st.moves = moves::Open::at(id, &s.key);
                    }
                }
            }
        }
        // Cada bônus no trecho em que vale: mais cheio, mais acúmulos.
        let view = ui.clip_rect();
        for (k, piece) in list.iter().enumerate() {
            let p = &run.pieces[*piece];
            let y = base + 26.0 + S2 + LANE * k as f32;
            let tint = w.tint(run.members[p.owner].id);
            let r = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), LANE));
            let max = steps.iter().map(|s| held(run, s, *piece)).max().unwrap_or(1).max(1);
            let mut first = None;
            for (i, s) in steps.iter().enumerate() {
                let have = held(run, s, *piece);
                if have > 0 {
                    first.get_or_insert(i);
                    let c = col(i);
                    let a = 0.35 + 0.65 * have as f32 / max as f32;
                    ui.painter().hline(c.left()..=c.right() + 0.5, y + 19.0, Stroke::new(3.0, with_alpha(tint, a)));
                }
            }
            ui.painter().hline(r.x_range(), y + 19.0, Stroke::new(1.0, with_alpha(STAR, 0.05)));
            let text = format!("{}  {}", p.label, bits::gain(report.worth(*piece)));
            let g = ui.painter().layout_no_wrap(text, bits::sans(FS_LABEL), Color32::PLACEHOLDER);
            let x = col(first.unwrap_or(0)).left().max(view.left()).min(view.right().min(area.right()) - g.size().x).max(view.left());
            let resp = ui.interact(Rect::from_min_size(pos2(x, y), g.size()), Id::unique(("calc_lane", &p.id)), Sense::hover());
            let c = if resp.hovered() { STAR } else { MUTED };
            ui.painter().galley(pos2(x, y), g, c);
            let body = format!("**{} {}**, {}.\n\n{}", bits::effect_name(w.lib, &p.effect), bits::worth(p.effect.zone, p.value), bits::when_name(p), bits::source_text(p));
            rich_tip(resp, Some(&format!("{} · {}", bits::src_name(p.src), w.name(run.members[p.owner].id))), &p.label, body.trim(), None);
        }
        if let Some((at, k)) = w.playing {
            let x = area.left() + cw * (at as f32 + k).min(n as f32);
            ui.painter().vline(x, area.y_range(), Stroke::new(1.0, with_alpha(STAR, 0.7)));
        }
    });
}

// ---------------------------------------------------------------------------
// A sequência de quem está aberto
// ---------------------------------------------------------------------------

/// Tira a linha `from` e a põe na posição `to`.
fn shift<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

fn editor(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, who: usize) {
    let report = w.report.clone();
    let run = &report.run;
    let kit = run.kits[who].clone();
    let Some(p) = w.me() else { return };
    let pid = p.id;
    let name = w.name(pid).to_owned();
    let tint = w.tint(pid);
    let mut route = run.members[who].route.clone();
    let was = route.clone();
    let from = if p.d.route.is_some() {
        "Montada por você. Sem uma Intro escrita, sai a primeira da ficha."
    } else if !kit.plans.is_empty() {
        "Escrita com os golpes da ficha, a partir do guia e da planilha da comunidade. Ajuste como você joga."
    } else if p.guide().is_some_and(|g| !g.combos.is_empty()) {
        "Do guia, que fala em botões: cada passo foi casado com um golpe da ficha. Confira e ajuste."
    } else {
        "Uma rotação simples, porque o guia não traz sequência."
    };
    let auto = p.d.route.is_none();
    let mut set: Option<Option<Vec<(String, u32)>>> = None;
    bits::block_head(ui, &format!("Sequência de {name}"), from, |ui| {
        let add = pill_small(ui, &with_icon(theme::icon::PLUS, "Golpe"), Btn::Ghost, !kit.moves.is_empty());
        if let Some(k) = add_menu(&add, &kit, run.move_of(who, "eco").map(|m| m.name), negative::offers(run.applies())) {
            route.push((k, 1));
        }
        set = source_menu(ui, w, &kit);
    });
    ui.add_space(S2);

    let n = route.len();
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW * n as f32), Sense::hover());
    let sums: Vec<f64> = (0..n).map(|i| report.steps(w.lap).iter().filter(|s| s.owner == who && s.at == Some(i)).map(|s| run.step_total(s)).sum()).collect();
    let peak = sums.iter().copied().fold(1.0, f64::max);
    let slim = area.width() < 520.0;
    let target = st.rotation.drag.map(|(from, y)| (from, (((y - area.top()) / ROW).floor().max(0.0) as usize).min(n.saturating_sub(1))));
    let mut drop = None;
    let mut out = None;
    let order: Vec<usize> = (0..n).filter(|i| target.is_none_or(|t| t.0 != *i)).chain(target.map(|t| t.0).filter(|i| *i < n)).collect();
    for i in order {
        let id = Id::unique(("calc_row", pid, i));
        // Enquanto uma linha viaja, as outras abrem espaço para ela.
        let moved = match target {
            Some((f, t)) if i > f && i <= t => -1.0,
            Some((f, t)) if i < f && i >= t => 1.0,
            _ => 0.0,
        };
        let t = if target.is_some() && !w.reduced { 0.15 } else { 0.0 };
        let dy = ui.ctx().animate_value_with_time(id.with("dy"), moved * ROW, t);
        let held = target.is_some_and(|t| t.0 == i);
        let mut y = area.top() + ROW * i as f32 + dy;
        if let (true, Some((_, py))) = (held, st.rotation.drag) {
            y = (py - ROW / 2.0).clamp(area.top(), (area.bottom() - ROW).max(area.top()));
        }
        let r = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), ROW));
        let resp = ui.interact(r, id, Sense::hover());
        let hot = st.rotation.hot == Some((pid, i));
        let hov = ui.ctx().animate_bool_with_time(id.with("h"), hot || (resp.contains_pointer() && target.is_none()), QUICK);
        if held {
            ui.painter().rect(r.expand2(vec2(S2, 0.0)), R_CONTROL, ACTIVE, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(r.expand2(vec2(S2, 0.0)), R_CONTROL, with_alpha(STAR, 0.04 * hov));
        }
        // A alça: arrastar, ou ↑ ↓ com ela em foco.
        let gr = Rect::from_min_size(r.min, vec2(26.0, ROW));
        let g = ui.interact(gr, id.with("grip"), Sense::click_and_drag());
        theme::paint_icon(ui.painter(), gr.center(), theme::icon::GRIP, 14.0, if g.hovered() || held { STAR } else { FAINT });
        crate::motion::focus_ring(ui, &g, gr.shrink(3.0), 4);
        g.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Mover o passo {}", i + 1)));
        if g.dragged() {
            if let Some(q) = g.interact_pointer_pos() {
                st.rotation.drag = Some((i, q.y));
            }
        }
        if g.drag_stopped() {
            drop = target;
        }
        if g.has_focus() {
            let lock = egui::EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(g.id, lock));
            let step = ui.input(|i| i.key_pressed(Key::ArrowDown) as i32 - i.key_pressed(Key::ArrowUp) as i32);
            let to = i as i32 + step;
            if step != 0 && to >= 0 && (to as usize) < n {
                drop = Some((i, to as usize));
                ui.memory_mut(|m| m.request_focus(Id::unique(("calc_row", pid, to as usize)).with("grip")));
            }
        }
        if !g.dragged() {
            action_tip(g.on_hover_cursor(egui::CursorIcon::Grab), "Arraste para mudar a ordem", Some("↑ ↓"));
        }

        // Onde ela sai e volta a campo não é golpe: sem dano, sem vezes e sem barra.
        let swap = route[i].0 == SWAP;
        // À direita: tirar, dano e vezes.
        let x_btn = r.right() - 30.0;
        let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("x")).max_rect(Rect::from_min_max(pos2(x_btn, r.top()), r.max)).layout(Layout::right_to_left(Align::Center)));
        if icon_btn(&mut c, theme::icon::X, "Tirar este passo", None, true).clicked() {
            out = Some(i);
        }
        let dx = x_btn - S2;
        ui.painter().text(pos2(dx, r.center().y), Align2::RIGHT_CENTER, if sums[i] > 0.0 { bits::dmg(sums[i]) } else if swap { String::new() } else { "—".into() }, bits::bold(FS_CONTROL), if sums[i] > 0.0 { STAR } else { FAINT });
        let nx = dx - 74.0;
        let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("n")).max_rect(Rect::from_min_max(pos2(nx - 48.0, r.top()), pos2(nx, r.bottom()))).layout(Layout::right_to_left(Align::Center)));
        c.spacing_mut().item_spacing.x = 1.0;
        if !swap {
            c.label(RichText::new("×").size(FS_CONTROL).color(MUTED));
        }
        let mut v = route[i].1 as f64;
        if !swap && bits::field(&mut c, id.with("times"), &mut v, Field { speed: 0.05, ..Field::int(1, 60) }).changed() {
            route[i].1 = v as u32;
        }
        let bx = if slim { nx - 52.0 } else { nx - 52.0 - (area.width() * 0.26).min(280.0) };
        if !slim && !swap {
            let f = ui.ctx().animate_value_with_time(id.with("bar"), (sums[i] / peak) as f32, if target.is_some() { 0.0 } else { SETTLE });
            bits::bar(ui.painter(), Rect::from_min_max(pos2(bx, r.center().y - 1.5), pos2(nx - 60.0, r.center().y + 1.5)), f, tint);
        }
        let mv = run.move_of(who, &route[i].0);
        // Sem colega não há troca: a Intro e a volta a campo ficam na lista, esperando um.
        let waits = run.alone() && (swap || mv.as_ref().is_some_and(|m| m.group == Group::Intro));
        let stuck = bits::missing(run, who, &route[i].0);
        let waits = waits || stuck.is_some();
        let label = if swap { "Sai e volta a campo depois das outras" } else { mv.as_ref().map_or("Golpe que a ficha não tem mais", |m| m.name.as_str()) };
        let tr = Rect::from_min_max(pos2(gr.right() + S1, r.top() + 4.0), pos2(bx - S3, r.bottom() - 4.0));
        let tresp = ui.interact(tr, id.with("name"), if mv.is_some() { Sense::click() } else { Sense::hover() });
        let th = ui.ctx().animate_bool_with_time(tresp.id, tresp.hovered() || tresp.has_focus(), QUICK);
        text_elided(ui.painter(), pos2(tr.left(), r.center().y - 8.5), label, bits::sans(FS_CONTROL), if mv.is_some() && !waits { mix(TEXT, STAR, th) } else if swap || waits { MUTED } else { FAINT }, tr.width());
        crate::motion::focus_ring(ui, &tresp, tr, 4);
        tresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, mv.is_some(), format!("Abrir a conta de {label}")));
        let tresp = tresp.on_hover_cursor(if mv.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default });
        let tresp = match &stuck {
            Some(why) => rich_tip(tresp, None, label, why, None),
            None => tresp,
        };
        if mv.is_some() && tresp.clicked() {
            st.tab = Tab::Moves;
            st.moves = moves::Open::at(pid, &route[i].0);
        }
    }
    if n == 0 {
        bits::note(ui, "Sem golpes: só entra, dá os bônus e sai.", MUTED);
    }
    if let Some((a, b)) = drop {
        shift(&mut route, a, b);
    }
    if let Some(i) = out {
        route.remove(i);
    }
    if !ui.input(|i| i.pointer.any_down()) {
        st.rotation.drag = None;
    }
    let Some(p) = w.me_mut() else { return };
    match set {
        Some(r) => p.d.route = r,
        None if route != was => p.d.route = Some(route),
        None => {}
    }
    ui.add_space(S3);
    if run.alone() && was.iter().any(|x| x.0 == SWAP || run.move_of(who, &x.0).is_some_and(|m| m.group == Group::Intro)) {
        bits::note(ui, "Sem colegas ninguém troca de personagem: a Intro e a volta a campo ficam na lista, mas não contam.", FAINT);
        ui.add_space(S1);
    }
    bits::note(ui, "A conta não confere se a energia e o Concerto fecham nesta ordem: o jogo não publica os dois por golpe.", FAINT);
    if auto && was.iter().any(|x| x.0 == TUNE_BREAK) {
        ui.add_space(S1);
        bits::note(ui, "A Ruptura de Sintonia do fim é a que a Dissonância cheia libera: conta uma por rotação, com quem entra por último, como faz a planilha da comunidade.", FAINT);
    }
    if !negative::offers(run.applies()).is_empty() {
        ui.add_space(S1);
        bits::note(ui, "O time aplica efeito negativo. O jogo não publica quantas vezes ele age numa rotação, então o dano próprio dele só entra como passo: ponha em Golpe, com os acúmulos e as vezes que você vê.", FAINT);
    }
}

/// De onde a sequência vem. `Some(None)` = a do guia; `Some(Some(…))` = outra pronta.
fn source_menu(ui: &mut egui::Ui, w: &mut Work, kit: &Kit) -> Option<Option<Vec<(String, u32)>>> {
    let b = pill_small(ui, &with_icon(theme::icon::ROTATE, "Recomeçar de"), Btn::Ghost, true);
    let mut out = None;
    egui::Popup::menu(&b).width(280.0).show(|ui| {
        ui.set_width(280.0);
        let all = model::choices(w.me().and_then(|p| p.guide()), kit);
        for (i, c) in all.iter().enumerate() {
            if super::menu_item(ui, theme::icon::BOOK_OPEN, &c.name, &plural(c.route.len(), "passo", "passos"), !c.route.is_empty()).clicked() {
                if let Some(p) = w.me_mut() {
                    p.d.plan = Some(i);
                }
                out = Some(None);
            }
        }
        if super::menu_item(ui, theme::icon::LIST, "Uma rotação simples", "Cada habilidade uma vez e uma sequência de básicos", !kit.moves.is_empty()).clicked() {
            out = Some(Some(kit.plain_route()));
        }
        if super::menu_item(ui, theme::icon::X, "Sequência vazia", "Para montar do zero", true).clicked() {
            out = Some(Some(vec![]));
        }
    });
    out
}

/// Todos os golpes da ficha, por habilidade, o eco e os efeitos negativos do time. Devolve o escolhido.
fn add_menu(b: &Response, kit: &Kit, echo: Option<String>, effects: Vec<Move>) -> Option<String> {
    let mut pick = None;
    egui::Popup::menu(b).width(280.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(280.0);
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let groups = [Group::Basic, Group::Skill, Group::Forte, Group::Liberation, Group::Tune, Group::Inherent];
            let break_ = tune_break(kit.element);
            for g in groups {
                let list: Vec<_> = kit.moves.iter().chain([&break_]).filter(|m| m.group == g).collect();
                if list.is_empty() {
                    continue;
                }
                ui.add_space(S2);
                ui.label(RichText::new(moves::group_name(g)).size(FS_LABEL).color(MUTED));
                for m in list {
                    if super::menu_item(ui, theme::icon::PLUS, &m.name, "", true).clicked() {
                        pick = Some(m.key.clone());
                    }
                }
            }
            if let Some(e) = echo {
                ui.add_space(S2);
                ui.label(RichText::new("Eco principal").size(FS_LABEL).color(MUTED));
                if super::menu_item(ui, theme::icon::PLUS, &e, "", true).clicked() {
                    pick = Some("eco".into());
                }
            }
            ui.add_space(S2);
            ui.label(RichText::new("Campo").size(FS_LABEL).color(MUTED));
            if super::menu_item(ui, theme::icon::PLUS, "Sai e volta a campo", "Ela entra de novo depois que todas passaram", true).clicked() {
                pick = Some(SWAP.into());
            }
            if !effects.is_empty() {
                ui.add_space(S2);
                ui.label(RichText::new(moves::group_name(Group::Negative)).size(FS_LABEL).color(MUTED));
                for m in effects {
                    if super::menu_item(ui, theme::icon::PLUS, &m.name, "", true).clicked() {
                        pick = Some(m.key);
                    }
                }
            }
        });
    });
    pick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passo_muda_de_lugar() {
        let mut v = vec!["a", "b", "c", "d"];
        shift(&mut v, 0, 2);
        assert_eq!(v, ["b", "c", "a", "d"]);
        shift(&mut v, 3, 0);
        assert_eq!(v, ["d", "b", "c", "a"]);
        shift(&mut v, 9, 0);
        shift(&mut v, 0, 9);
        assert_eq!(v, ["d", "b", "c", "a"]);
    }
}
