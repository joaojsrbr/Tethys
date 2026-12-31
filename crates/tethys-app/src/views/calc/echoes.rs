//! Os cinco ecos: cada atributo com o quanto rende. Clicar numa linha abre a lista do que o jogo
//! permite ali (o principal do custo, os degraus de cada sorteio, o nível): nada se digita, porque o
//! jogo não dá outro valor. Clicar no eco abre o editor logo abaixo, com tudo à vista.

use super::super::*;
use super::bits;
use super::draft::{self, Draft, Sub};
use super::model::{self, EchoWorth};
use super::{meter, pick, CalcState, Work};
use crate::app::{Ctx, Store};
use crate::motion::{QUICK, SETTLE};
use egui::{pos2, vec2, Align, Align2, Id, Layout};
use tethys_calc::run::echo_value;
use tethys_calc::tune;
use tethys_sync::model::{Echo, EchoSystem, Library};

/// O que cada atributo rende, por encaixe, guardado enquanto a conta não muda.
pub type Cache = [Gains; tune::SUBS];

#[derive(Default)]
pub struct Gains {
    key: (u64, u32, usize),
    /// Trocar o principal por este.
    mains: Vec<f64>,
    /// Ter este sorteio: o valor de agora, ou o do meio.
    subs: Vec<f64>,
}

const LINE_H: f32 = 23.0;
/// A mesma linha no celular, com altura para o dedo.
const LINE_TOUCH: f32 = 36.0;
const ART: f32 = 92.0;

pub fn show(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work) {
    if head(ui, cx, w) {
        st.import.open(w.now);
    }
    ui.add_space(S3);
    let full = ui.available_width();
    if full < 560.0 {
        tiles(ui, cx, st, w);
    } else {
        cards(ui, cx, st, w, if full >= 780.0 { 5 } else { 3 });
    }
    let n = w.me().map_or(0, |p| p.d.slots.len());
    let i = st.edit.filter(|i| *i < n).or((full < 560.0 && n > 0).then_some(0));
    if let Some(i) = i {
        let k = if w.reduced { 1.0 } else { ui.ctx().animate_value_with_time(Id::unique(("calc_edit", w.me().map(|p| p.id), i)), 1.0, SETTLE) };
        ui.add_space(S3);
        crate::motion::with_opacity(ui, k, |ui| editor(ui, cx, st, w, i));
    }
}

/// Título, custo e as sonatas, com o que cada uma liga. `true` se a pessoa quer importar os ecos.
fn head(ui: &mut egui::Ui, cx: &Ctx, w: &mut Work) -> bool {
    let (lib, report, who) = (w.lib, w.report.clone(), w.who());
    let max = w.es.map_or(12, |e| e.total_cost);
    let Some(p) = w.me() else { return false };
    let mut import = false;
    let cost = draft::total_cost(lib, &p.d);
    let picks = model::picks(lib, w.es, &p.d);
    let forms = p.guide().map_or(0, |g| g.echoes.len());
    let bare = w.es.is_some() && p.d.slots.iter().any(|s| s.subs.is_empty()) && p.d.slots.iter().any(|s| !s.subs.is_empty());
    let base = p.d.base.unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S1);
        ui.label(theme::title("Ecos", FS_PANEL_TITLE));
        ui.label(RichText::new(format!("custo {cost} de {max}")).size(FS_LABEL).color(if cost > max { LAMENT } else { MUTED }));
        for (sid, n) in tethys_calc::run::sonata_pieces(&picks) {
            let Some(so) = lib.sonata(sid) else { continue };
            let gain = who.map_or(1.0, |o| {
                let mine = report.run.pieces.iter().enumerate().filter(|(_, x)| x.owner == o && x.src == tethys_calc::kit::Src::Sonata(sid));
                mine.map(|(i, _)| 1.0 + report.worth(i)).product::<f64>()
            }) - 1.0;
            let on = so.effects.iter().filter_map(|e| e.pieces).any(|k| k <= n);
            let text = if on && gain > 0.0005 { format!("{n}  {}", bits::gain(gain)) } else { n.to_string() };
            let g = ui.painter().layout_no_wrap(text, bits::bold(FS_LABEL), if on { STAR } else { MUTED });
            let (r, resp) = ui.allocate_exact_size(vec2(24.0 + g.size().x + 6.0, 26.0), Sense::hover());
            if let Some(i) = &so.icon {
                paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(pos2(r.left() + 11.0, r.center().y), Vec2::splat(22.0)), with_alpha(Color32::WHITE, if on { 1.0 } else { 0.5 }));
            }
            let c = if on { STAR } else { MUTED };
            ui.painter().galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, c);
            let body = so.effects.iter().map(|e| format!("{}{}", e.pieces.map_or(String::new(), |k| format!("**{k} peças{}** ", if k <= n { "" } else { " (falta)" })), unfilled_params(&e.text).0)).collect::<Vec<_>>().join("\n");
            rich_tip(resp, Some(&plural(n, "peça", "peças")), loc(&so.name), &body, None);
        }
        import = action_tip(link(ui, &with_icon(theme::icon::IMAGE, "Importar imagem")), "Lê os cinco ecos do cartão que o bot da Kuro faz no Discord (/create)", None).clicked();
        let some = w.me().is_some_and(|p| draft::has_echoes(&p.d));
        if some && action_tip(link(ui, &with_icon(theme::icon::X, "Limpar")), "Tira os cinco ecos desta build. A arma e os níveis ficam.", None).clicked() {
            let es = w.es;
            if let Some(p) = w.me_mut() {
                draft::clear(lib, es, &mut p.d);
                undo_offer(ui.ctx(), "calc", "Ecos tirados", ());
            }
        }
        if bare && link(ui, "Preencher os vazios com medianos").clicked() {
            meter::fill(w);
        }
        if forms > 1 {
            if let Some(b) = segmented(ui, "calc_form", &["Principal", "Alternativa"], base.min(1)) {
                let es = w.es;
                if let Some(p) = w.me_mut() {
                    if let Some(g) = p.guide().cloned() {
                        p.d = draft::carry(&p.d, draft::guide_draft(lib, es, &g, b));
                    }
                }
            }
        }
    });
    import
}

fn worth_of(w: &Work, i: usize) -> EchoWorth {
    w.focus.as_ref().and_then(|f| f.echoes.get(i)).cloned().unwrap_or_default()
}

/// O maior ganho de uma linha só, para as barras terem a mesma medida nos cinco.
fn peak(w: &Work) -> f64 {
    w.focus.as_ref().map_or(0.0, |f| f.echoes.iter().flat_map(|e| e.subs.iter().chain([&e.main, &e.fixed])).copied().fold(0.0, f64::max))
}

fn toggle(st: &mut CalcState, i: usize) {
    st.edit = if st.edit == Some(i) { None } else { Some(i) };
}

/// Cinco colunas numa moldura só (ou três por linha, na janela média).
fn cards(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, cols: usize) {
    let n = w.me().map_or(0, |p| p.d.slots.len());
    let rows = n.div_ceil(cols);
    let col_h = S3 + ART + 8.0 + 20.0 + 24.0 + 7.0 * LINE_H + 10.0 + S3;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), col_h * rows as f32), Sense::hover());
    let p = ui.painter();
    p.rect(area, R_PANEL, PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let cw = area.width() / cols as f32;
    for r in 1..rows {
        p.hline(area.x_range(), area.top() + col_h * r as f32, Stroke::new(1.0, LINE));
    }
    let peak = peak(w);
    for i in 0..n {
        let (c, r) = (i % cols, i / cols);
        let rect = Rect::from_min_size(area.min + vec2(cw * c as f32, col_h * r as f32), vec2(cw, col_h));
        if c > 0 {
            ui.painter().vline(rect.left(), rect.y_range(), Stroke::new(1.0, LINE));
        }
        card(ui, cx.store, st, w, i, rect, peak);
    }
}

fn card(ui: &mut egui::Ui, store: &Store, st: &mut CalcState, w: &mut Work, i: usize, rect: Rect, peak: f64) {
    let (lib, es) = (w.lib, w.es);
    let Some(pid) = w.me().map(|p| p.id) else { return };
    let id = Id::unique(("calc_echo", pid, i));
    let resp = ui.interact(rect, id, Sense::click());
    let on = st.edit == Some(i);
    let hov = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered() || resp.has_focus(), QUICK);
    let k = ui.ctx().animate_bool_with_time(id.with("on"), on, QUICK);
    let inner = rect.shrink(1.0);
    ui.painter().rect_filled(inner, R_PANEL - 1, mix(with_alpha(STAR, 0.025 * hov), with_alpha(STAR, 0.06), k));
    let worth = worth_of(w, i);
    let tint = w.tint(pid);
    // As listas dizem quanto cada escolha rende.
    if let Some(es) = es.filter(|_| egui::Popup::is_any_open(ui.ctx())) {
        refresh(st, w, es, i);
    }
    let gains = &st.echoes[i.min(tune::SUBS - 1)];
    let Some(p) = w.me_mut() else { return };
    let s = p.d.slots[i].clone();
    let e = s.echo.and_then(|x| lib.echo(x));
    let so = s.sonata.and_then(|x| lib.sonata(x));
    let m = S3;
    let ar = Rect::from_center_size(pos2(rect.center().x, rect.top() + S3 + ART / 2.0), Vec2::new(rect.width() - 2.0 * m, ART));
    match e {
        Some(e) => {
            if let Some(icon) = &e.icon {
                let grow = if w_reduced(ui) { 0.0 } else { 3.0 * hov };
                bits::medal(ui, store, icon, ar.expand(grow), CONTROL, Color32::WHITE);
            }
        }
        None => {
            let q = Rect::from_center_size(ar.center(), Vec2::splat(ART - 16.0));
            dashed_circle(ui.painter(), q.center(), q.width() / 2.0, Stroke::new(1.0, mix(LINE_STRONG, STAR, 0.4 * hov)));
            if let Some(icon) = so.and_then(|s| s.icon.as_deref()) {
                paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(q.center(), Vec2::splat(36.0)), with_alpha(Color32::WHITE, 0.55));
            } else {
                theme::paint_icon(ui.painter(), q.center(), theme::icon::PLUS, 18.0, MUTED);
            }
        }
    }
    if let (Some(icon), true) = (so.and_then(|s| s.icon.as_deref()), e.is_some()) {
        let c = pos2(rect.right() - m - 10.0, rect.top() + m + 10.0);
        ui.painter().circle_filled(c, 12.0, PANEL);
        paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(c, Vec2::splat(20.0)), Color32::WHITE);
    }
    let (x0, x1) = (rect.left() + m, rect.right() - m);
    let mut y = rect.top() + S3 + ART + 8.0;
    let name = e.map_or("Escolher eco", |e| loc(&e.name));
    text_elided(ui.painter(), pos2(x0, y), name, bits::bold(FS_CONTROL), if e.is_some() { STAR } else { MUTED }, x1 - x0);
    y += 20.0;
    let cost = draft::slot_cost(lib, &s);
    let lead = if i == 0 { "Principal · " } else { "" };
    let g = ui.painter().layout_no_wrap(bits::gain(worth.all), bits::bold(FS_CONTROL), bits::gain_color(worth.all));
    let gw = g.size().x;
    ui.painter().galley(pos2(x1 - gw, y - 1.0), g, STAR);
    let line = |lead: &str| ui.painter().layout_no_wrap(format!("{lead}C{cost} · "), bits::sans(FS_LABEL), MUTED);
    // Cartão estreito: o nível e o ganho precisam da linha, e o primeiro já é o principal.
    let lead = Some(line(lead)).filter(|g| x0 + g.size().x + LEVEL + gw <= x1).unwrap_or_else(|| line(""));
    let lx = x0 + lead.size().x;
    ui.painter().galley(pos2(x0, y), lead, MUTED);
    if let Some(es) = es {
        level_pick(ui, es, &mut p.d, i, id.with("lv"), pos2(lx, y));
    }
    y += 24.0;
    lines(ui, lib, es, &mut p.d, id, i, Rect::from_min_max(pos2(x0, y), pos2(x1, rect.bottom())), LINE_H, &worth, gains, peak, tint);
    crate::motion::focus_ring(ui, &resp, rect.shrink(4.0), R_CONTROL);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Eco {}: {name}", i + 1)));
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        if e.is_none() {
            st.sheet = Some(pick::Sheet::new(pick::Kind::Echo(i), ui.input(|i| i.time)));
        } else {
            toggle(st, i);
        }
    }
}

fn w_reduced(ui: &egui::Ui) -> bool {
    theme::reduced(ui.ctx())
}

/// Largura do nível no card ("+25" e a seta), com a folga até o ganho.
const LEVEL: f32 = 44.0;

/// O nível no card: clicar abre os degraus que liberam sorteio.
fn level_pick(ui: &mut egui::Ui, es: &EchoSystem, d: &mut Draft, i: usize, id: Id, at: egui::Pos2) {
    let lv = d.slots[i].level;
    let g = ui.painter().layout_no_wrap(format!("+{lv}"), bits::bold(FS_LABEL), Color32::PLACEHOLDER);
    let r = Rect::from_min_size(at, g.size() + vec2(14.0, 0.0));
    let resp = ui.interact(r.expand2(vec2(3.0, 3.0)), id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
    let c = mix(TEXT, STAR, hov);
    ui.painter().galley(at, g, c);
    theme::paint_icon(ui.painter(), pos2(r.right() - 5.0, r.center().y), theme::icon::CHEVRON_DOWN, 10.0, mix(FAINT, STAR, hov));
    crate::motion::focus_ring(ui, &resp, r.expand(3.0), 4);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Nível do eco: {lv}")));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    egui::Popup::menu(&resp).width(210.0).show(|ui| {
        ui.set_width(210.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for l in es.sub_unlock.iter().rev().copied().chain([0]) {
            let n = es.open_subs(l);
            let text = if n == 0 { "nenhum sorteio".to_owned() } else { plural(n, "sorteio", "sorteios") };
            if choice(ui, &format!("Nível {l}"), &text, None, l == lv, true, TEXT).clicked() {
                d.slots[i].level = l;
            }
        }
    });
}

/// Altura de uma linha de lista; no celular, com espaço para o dedo.
fn row_h(ui: &egui::Ui) -> f32 {
    if theme::compact(ui.ctx()) { 34.0 } else { 27.0 }
}

/// Uma linha de lista: o nome, o valor e o quanto rende. A escolhida leva o visto no lugar do ganho.
fn choice(ui: &mut egui::Ui, name: &str, value: &str, gain: Option<f64>, on: bool, enabled: bool, color: Color32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h(ui)), if enabled { Sense::click() } else { Sense::hover() });
    let hov = if enabled { bits::wash(ui, &resp, r, on) } else { 0.0 };
    let r = r.shrink2(vec2(8.0, 0.0));
    let p = ui.painter();
    let a = if enabled { 1.0 } else { 0.4 };
    let v = p.layout_no_wrap(value.to_owned(), bits::bold(FS_LABEL), Color32::PLACEHOLDER);
    let vx = r.right() - 50.0 - v.size().x;
    text_elided(p, pos2(r.left(), r.center().y - 8.0), name, bits::sans(FS_LABEL), with_alpha(mix(color, STAR, hov * 0.4), a), vx - r.left() - S1);
    p.galley(pos2(vx, r.center().y - v.size().y / 2.0), v, with_alpha(if on { STAR } else { MUTED }, a));
    if on {
        theme::paint_icon(p, pos2(r.right() - 8.0, r.center().y), theme::icon::CHECK, 13.0, STAR);
    } else if let Some(g) = gain {
        p.text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, bits::gain(g), bits::sans(FS_LABEL), with_alpha(bits::gain_color(g), a));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, on, format!("{name} {value}")));
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// Os atributos principais que o custo permite, com o valor no nível de agora.
fn main_list(ui: &mut egui::Ui, lib: &Library, es: &EchoSystem, d: &mut Draft, i: usize, gains: &Gains) {
    let cost = draft::slot_cost(lib, &d.slots[i]);
    let lv = d.slots[i].level;
    let Some(c) = es.cost(cost) else {
        bits::note(ui, &format!("O jogo não tem eco de custo {cost}."), SIGNAL);
        return;
    };
    for (n, m) in c.stats.iter().enumerate() {
        let on = d.slots[i].main.as_deref() == Some(m.key.as_str());
        let color = m.element_id.and_then(|e| lib.element(e)).map_or(TEXT, |e| mix(TEXT, element_color(&e.key), 0.8));
        let value = bits::stat_value(&m.key, echo_value(es, m, lv));
        if choice(ui, &bits::sub_name(lib, &m.key), &value, gains.mains.get(n).copied(), on, true, color).clicked() {
            d.slots[i].main = Some(m.key.clone());
        }
    }
}

/// Um sorteio: em cima os valores do atributo escolhido, embaixo os atributos.
fn sub_list(ui: &mut egui::Ui, lib: &Library, es: &EchoSystem, d: &mut Draft, i: usize, n: usize, gains: &Gains) {
    let at = es.sub_unlock.get(n).copied().unwrap_or(es.max_level);
    if d.slots[i].level < at {
        bits::note(ui, &format!("Este sorteio abre no nível {at} do eco."), MUTED);
        ui.add_space(S2);
        if pill_small(ui, &format!("Subir para +{at}"), Btn::Ghost, true).clicked() {
            d.slots[i].level = at;
        }
        return;
    }
    let cur = d.slots[i].subs.get(n).filter(|x| !x.key.is_empty()).cloned();
    if let Some((x, st)) = cur.as_ref().and_then(|x| Some((x, es.sub(&x.key)?))) {
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            ui.label(RichText::new(bits::sub_name(lib, &x.key)).size(FS_CONTROL).family(theme::strong()).color(STAR));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Tirar").clicked() {
                    put_sub(&mut d.slots[i], n, Sub::default());
                    ui.close();
                }
            });
        });
        let cell = vec2(((ui.available_width() - 3.0 * S1) / 4.0).floor(), 30.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S1);
            for v in &st.rolls {
                let on = x.value.is_some_and(|c| (c - v).abs() < 1e-6);
                let (r, resp) = ui.allocate_exact_size(cell, Sense::click());
                bits::wash(ui, &resp, r, on);
                ui.painter().rect_stroke(r, R_CONTROL, Stroke::new(1.0, if on { with_alpha(STAR, 0.7) } else { LINE }), egui::StrokeKind::Inside);
                let text = bits::stat_value(&x.key, *v);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, &text, bits::bold(FS_LABEL), if on { STAR } else { TEXT });
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, text.clone()));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    put_sub(&mut d.slots[i], n, Sub { key: x.key.clone(), value: Some(*v) });
                    ui.close();
                }
            }
        });
        ui.add_space(S2);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, LINE));
        ui.add_space(S1);
    }
    // Os 13 à vista; em tela baixa a última linha fica cortada, para mostrar que a lista rola.
    let rh = row_h(ui);
    let all = rh * es.subs.len() as f32;
    let room = ui.ctx().content_rect().height() * 0.5;
    let h = if all <= room { all } else { ((room / rh).floor() - 0.5) * rh };
    egui::ScrollArea::vertical().max_height(h).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, st) in es.subs.iter().enumerate() {
            let on = cur.as_ref().is_some_and(|x| x.key == st.key);
            // Um eco não repete atributo entre os sorteios.
            let taken = !on && d.slots[i].subs.iter().any(|x| x.key == st.key);
            let span = match (st.rolls.first(), st.rolls.last()) {
                _ if taken => "já está neste eco".to_owned(),
                (Some(a), Some(b)) => format!("{} a {}", bits::stat_value(&st.key, *a).trim_end_matches('%'), bits::stat_value(&st.key, *b)),
                _ => String::new(),
            };
            let gain = gains.subs.get(k).copied().filter(|_| !taken);
            if choice(ui, &bits::sub_name(lib, &st.key), &span, gain, on, !taken, TEXT).clicked() && !on {
                let value = same_step(es, cur.as_ref(), &st.rolls).or(Some(model::middle(es, &st.key)));
                put_sub(&mut d.slots[i], n, Sub { key: st.key.clone(), value });
            }
        }
    });
}

/// Trocar de atributo mantém o degrau, quando os dois têm o mesmo número deles.
fn same_step(es: &EchoSystem, was: Option<&Sub>, rolls: &[f64]) -> Option<f64> {
    let (k, of) = draft::tier(es, was?)?;
    rolls.get(k - 1).copied().filter(|_| rolls.len() == of)
}

/// Põe o sorteio no lugar `n` (vazio = tira), sem mexer na ordem dos outros.
fn put_sub(s: &mut draft::Slot, n: usize, x: Sub) {
    if s.subs.len() <= n {
        s.subs.resize(n + 1, Sub::default());
    }
    s.subs[n] = x;
    while s.subs.last().is_some_and(|x| x.key.is_empty()) {
        s.subs.pop();
    }
}

/// O que uma linha mostra.
struct Line<'a> {
    name: &'a str,
    value: &'a str,
    gain: Option<f64>,
    /// No lugar do ganho, quando o sorteio ainda não conta.
    aside: Option<String>,
    /// Muda quando o valor muda: a linha pisca.
    key: u64,
    /// Dá para escolher outro.
    pick: bool,
}

/// Os atributos de um eco, um por linha: nome, valor, quanto rende, e a barra do ganho.
#[allow(clippy::too_many_arguments)]
fn lines(ui: &mut egui::Ui, lib: &Library, es: Option<&EchoSystem>, d: &mut Draft, id: Id, i: usize, area: Rect, line_h: f32, worth: &EchoWorth, gains: &Gains, peak: f64, tint: Color32) {
    let Some(es) = es else {
        text_elided(ui.painter(), area.min, "Sincronize as tabelas do jogo", bits::sans(FS_LABEL), SIGNAL, area.width());
        return;
    };
    let s = d.slots[i].clone();
    let cost = draft::slot_cost(lib, &s);
    let gain_w = 42.0;
    let row = |ui: &mut egui::Ui, y: f32, n: usize, l: Line| -> Response {
        let pad = (line_h - LINE_H) / 2.0;
        let r = Rect::from_min_size(pos2(area.left(), y + pad), vec2(area.width(), LINE_H));
        let hit = Rect::from_min_max(r.min - vec2(5.0, 1.0 + pad), pos2(r.right() + 5.0, r.bottom() - 1.0 + pad));
        let resp = ui.interact(hit, id.with(("line", n)), if l.pick { Sense::click() } else { Sense::hover() });
        let hov = if l.pick { bits::wash(ui, &resp, hit, egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp))) } else { 0.0 };
        let fl = bits::flash(ui.ctx(), id.with(("fl", n)), l.key);
        if fl > 0.0 {
            ui.painter().rect_filled(hit, 4.0, with_alpha(CALM, 0.22 * fl));
        }
        let p = ui.painter();
        let dim = l.gain.is_none_or(|g| g <= 0.0005);
        let v = p.layout_no_wrap(l.value.to_owned(), bits::bold(FS_LABEL), Color32::PLACEHOLDER);
        // A seta diz que ali se escolhe. O fixo não tem: vem do custo e do nível.
        let vx = r.right() - gain_w - 13.0 - v.size().x;
        let c = if l.value.is_empty() { mix(MUTED, STAR, hov) } else { mix(if dim { FAINT } else { TEXT }, STAR, hov) };
        text_elided(p, pos2(r.left(), r.top() + 2.0), l.name, bits::sans(FS_LABEL), c, if l.value.is_empty() { r.width() - gain_w } else { vx - r.left() - 3.0 });
        p.galley(pos2(vx, r.top() + 2.0), v, if dim { MUTED } else { STAR });
        if l.pick && !l.value.is_empty() {
            theme::paint_icon(p, pos2(r.right() - gain_w - 6.0, r.top() + 10.5), theme::icon::CHEVRON_DOWN, 10.0, mix(FAINT, STAR, hov));
        }
        let aside = l.aside.or(l.gain.map(bits::gain));
        if let Some(t) = aside {
            p.text(pos2(r.right(), r.top() + 9.5), Align2::RIGHT_CENTER, t, bits::sans(FS_LABEL - 1.0), if dim { FAINT } else { MUTED });
        }
        let f = l.gain.filter(|_| peak > 0.0).map_or(0.0, |g| (g / peak).clamp(0.0, 1.0) as f32);
        let f = ui.ctx().animate_value_with_time(id.with(("bar", n)), f, SETTLE);
        if f > 0.005 {
            ui.painter().hline(r.left()..=r.left() + r.width() * f, r.top() + 19.0, Stroke::new(1.5, with_alpha(tint, 0.75)));
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(if l.pick { egui::Role::ComboBox } else { egui::Role::Label }, true, format!("{} {}", l.name, l.value)));
        if l.pick { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
    };
    let hash = |k: &str, v: f64| crate::motion::key_of(k.bytes().map(u64::from).chain([(v * 100.0).round() as u64]));

    // Principal e fixo: os dois saem do custo e do nível.
    let mut y = area.top();
    let line = match draft::main_stat(es, cost, s.main.as_deref()) {
        Some(m) => {
            let v = echo_value(es, m, s.level);
            row(ui, y, 0, Line { name: &bits::tiny_name(lib, &m.key), value: &bits::stat_value(&m.key, v), gain: Some(worth.main), aside: None, key: hash(&m.key, v), pick: true })
        }
        None => row(ui, y, 0, Line { name: "Escolher principal", value: "", gain: None, aside: None, key: 0, pick: true }),
    };
    list(&line, |ui| main_list(ui, lib, es, d, i, gains), egui::PopupCloseBehavior::CloseOnClick);
    y += line_h;
    if let Some(m) = es.cost(cost).map(|c| &c.fixed) {
        let v = echo_value(es, m, s.level);
        let line = row(ui, y, 1, Line { name: &bits::tiny_name(lib, &m.key), value: &bits::stat_value(&m.key, v), gain: Some(worth.fixed), aside: None, key: hash(&m.key, v), pick: false });
        action_tip(line, &format!("Vem sempre com um eco de custo {cost}, e cresce com o nível"), None);
    }
    y += line_h + 2.0;
    ui.painter().hline(area.x_range(), y, Stroke::new(1.0, LINE));
    y += 6.0;
    let open = es.open_subs(s.level);
    let mut seen = 0;
    // Os cinco lugares aparecem sempre, mesmo os que a peça ainda não tem na lista.
    for n in 0..tune::SUBS {
        let at = es.sub_unlock.get(n).copied().unwrap_or(es.max_level);
        let line = match s.subs.get(n).filter(|x| !x.key.is_empty() && es.sub(&x.key).is_some()) {
            Some(x) => {
                // Sorteio que o nível ainda não abriu fica guardado, mas não conta.
                let g = (n < open && x.value.is_some()).then(|| {
                    seen += 1;
                    worth.subs.get(seen - 1).copied().unwrap_or(0.0)
                });
                let v = x.value.unwrap_or(0.0);
                let aside = g.is_none().then(|| format!("+{at}"));
                row(ui, y, 2 + n, Line { name: &bits::tiny_name(lib, &x.key), value: &bits::stat_value(&x.key, v), gain: g, aside, key: hash(&x.key, v), pick: true })
            }
            None if n < open => row(ui, y, 2 + n, Line { name: "Escolher sorteio", value: "", gain: None, aside: None, key: 0, pick: true }),
            None => row(ui, y, 2 + n, Line { name: &format!("Libera no +{at}"), value: "", gain: None, aside: None, key: 0, pick: true }),
        };
        list(&line, |ui| sub_list(ui, lib, es, d, i, n, gains), egui::PopupCloseBehavior::CloseOnClickOutside);
        y += line_h;
    }
}

/// A lista que abre numa linha.
fn list(resp: &Response, f: impl FnOnce(&mut egui::Ui), close: egui::PopupCloseBehavior) {
    egui::Popup::menu(resp).width(272.0).close_behavior(close).show(|ui| {
        ui.set_width(272.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        f(ui);
    });
}

/// No celular: os cinco como botões, e o escolhido aberto embaixo.
fn tiles(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &Work) {
    let Some(p) = w.me() else { return };
    let n = p.d.slots.len().max(1);
    let gap = S1;
    let side = (ui.available_width() - gap * (n - 1) as f32) / n as f32;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), side + 24.0), Sense::hover());
    let cur = st.edit.unwrap_or(0);
    for (i, s) in p.d.slots.iter().enumerate() {
        let r = Rect::from_min_size(pos2(area.left() + i as f32 * (side + gap), area.top()), vec2(side, area.height()));
        let resp = ui.interact(r, Id::unique(("calc_tile", p.id, i)), Sense::click());
        let on = cur == i;
        bits::wash(ui, &resp, r, on);
        ui.painter().rect_stroke(r, R_CONTROL, Stroke::new(1.0, if on { LINE_STRONG } else { LINE }), egui::StrokeKind::Inside);
        let ar = Rect::from_min_size(r.min, Vec2::splat(side)).shrink(5.0);
        let e = s.echo.and_then(|e| w.lib.echo(e));
        match e.and_then(|e| e.icon.as_deref()) {
            Some(i) => bits::medal(ui, cx.store, i, ar, CONTROL, Color32::WHITE),
            None => {
                if let Some(i) = s.sonata.and_then(|x| w.lib.sonata(x)).and_then(|x| x.icon.as_deref()) {
                    paint_icon(ui, &cx.store.asset_uri(i), ar.shrink(ar.width() * 0.22), with_alpha(Color32::WHITE, 0.6));
                } else {
                    theme::paint_icon(ui.painter(), ar.center(), theme::icon::PLUS, 16.0, MUTED);
                }
            }
        }
        let g = worth_of(w, i).all;
        ui.painter().text(pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, bits::gain(g), bits::bold(FS_LABEL), bits::gain_color(g));
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, e.map_or(format!("Eco {}", i + 1), |e| loc(&e.name).to_owned())));
        if resp.clicked() {
            st.edit = Some(i);
        }
    }
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

fn editor(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, i: usize) {
    let Some(es) = w.es else {
        bits::note(ui, "Esta biblioteca não tem as tabelas de eco do jogo. Sincronize com \"Tabelas do jogo\" ligadas.", SIGNAL);
        return;
    };
    refresh(st, w, es, i);
    egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(R_PANEL).inner_margin(S4 as i8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let full = ui.available_width();
        let gap = S5;
        if full >= 820.0 {
            let a = (full * 0.27).clamp(230.0, 300.0);
            let b = (full * 0.27).clamp(210.0, 280.0);
            let c = full - a - b - 2.0 * gap;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                column(ui, a, |ui| {
                    identity(ui, cx, st, w, es, i);
                    nature(ui, cx, w, i);
                });
                column(ui, b, |ui| mains(ui, st, w, es, i));
                column(ui, c, |ui| subs(ui, st, w, es, i));
            });
        } else if full >= 560.0 {
            identity(ui, cx, st, w, es, i);
            nature(ui, cx, w, i);
            ui.add_space(S4);
            let a = ((full - gap) * 0.4).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                column(ui, a, |ui| mains(ui, st, w, es, i));
                column(ui, full - gap - a, |ui| subs(ui, st, w, es, i));
            });
        } else {
            identity(ui, cx, st, w, es, i);
            ui.add_space(S4);
            part(ui, "Atributos", "toque para escolher");
            ui.add_space(S1);
            let (area, _) = ui.allocate_exact_size(vec2(full, 7.0 * LINE_TOUCH + 10.0), Sense::hover());
            let (worth, peak, lib) = (worth_of(w, i), peak(w), w.lib);
            let Some((pid, tint)) = w.me().map(|p| (p.id, w.tint(p.id))) else { return };
            if let Some(p) = w.me_mut() {
                lines(ui, lib, Some(es), &mut p.d, Id::unique(("calc_echo", pid, i)), i, area, LINE_TOUCH, &worth, &st.echoes[i.min(tune::SUBS - 1)], peak, tint);
            }
            ui.add_space(S3);
            fill_row(ui, w, es, i);
            nature(ui, cx, w, i);
        }
    });
}

fn column(ui: &mut egui::Ui, width: f32, f: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(S2, 0.0);
        f(ui);
    });
}

/// Refaz os ganhos do encaixe quando a conta muda.
fn refresh(st: &mut CalcState, w: &Work, es: &EchoSystem, i: usize) {
    let at = i.min(tune::SUBS - 1);
    let (Some(p), Some(who)) = (w.me(), w.who()) else {
        st.echoes[at] = Gains::default();
        return;
    };
    let key = (w.report.seq, p.id, i);
    if st.echoes[at].key == key {
        return;
    }
    let run = &w.report.run;
    let total = w.report.total.max(1.0);
    let cost = draft::slot_cost(w.lib, &p.d.slots[i]);
    let mains = es.cost(cost).map(|c| c.stats.iter().map(|s| tune::main_gain(run, es, who, i, s) / total).collect()).unwrap_or_default();
    let now = tune::current(run, es, who, i);
    let subs = es
        .subs
        .iter()
        .map(|s| {
            // Quem já está no eco vale o que dá hoje; quem não está, o que daria no valor do meio.
            if now.subs.iter().any(|x| x.0 == s.key) {
                let mut q = now.clone();
                q.subs.retain(|x| x.0 != s.key);
                total / tune::total_with_plans(run, es, who, &[(i, q)]).max(1.0) - 1.0
            } else {
                tune::sub_gain(run, es, who, i, &s.key, model::middle(es, &s.key)) / total
            }
        })
        .collect();
    st.echoes[at] = Gains { key, mains, subs };
}

fn part(ui: &mut egui::Ui, title: &str, aside: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let g = ui.painter().layout_no_wrap(title.to_owned(), bits::bold(FS_CONTROL), STAR);
    let gw = g.size().x;
    ui.painter().galley(r.min, g, STAR);
    let a = ui.painter().layout_no_wrap(aside.to_owned(), bits::sans(FS_LABEL), MUTED);
    if gw + a.size().x + S2 <= r.width() {
        ui.painter().galley(pos2(r.right() - a.size().x, r.top() + 1.0), a, MUTED);
    }
}

fn identity(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, es: &EchoSystem, i: usize) {
    let lib = w.lib;
    let now = w.now;
    let Some(p) = w.me_mut() else { return };
    let e: Option<&Echo> = p.d.slots[i].echo.and_then(|x| lib.echo(x));
    let cost = draft::slot_cost(lib, &p.d.slots[i]);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S3;
        let (ar, resp) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::click());
        match e {
            Some(e) => bits::echo_art(ui, cx.store, e, ar, Color32::WHITE),
            None => dashed_circle(ui.painter(), ar.center(), ar.width() / 2.0 - 1.0, Stroke::new(1.0, LINE_STRONG)),
        }
        crate::motion::focus_ring(ui, &resp, ar, (ar.width() / 2.0) as u8);
        if action_tip(resp, "Trocar o eco", None).clicked() {
            st.sheet = Some(pick::Sheet::new(pick::Kind::Echo(i), now));
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(RichText::new(e.map_or("Nenhum eco", |e| loc(&e.name))).size(FS_BODY).family(theme::strong()).color(STAR)).wrap());
            let class = e.map_or("escolha um ou deixe só os atributos", |e| draft::class_name(e.class));
            ui.label(RichText::new(if e.is_some() { format!("{class} · custo {cost}") } else { class.to_owned() }).size(FS_LABEL).color(MUTED));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(S1);
                if pill_small(ui, if e.is_some() { "Trocar" } else { "Escolher eco" }, if e.is_some() { Btn::Ghost } else { Btn::Primary }, true).clicked() {
                    st.sheet = Some(pick::Sheet::new(pick::Kind::Echo(i), now));
                }
                if e.is_some() && pill_small(ui, "Tirar", Btn::Ghost, true).clicked() {
                    draft::forget_echo(&mut p.d, i);
                    p.d.slots[i].cost = cost;
                    p.d.slots[i].echo = None;
                }
                if i > 0 && e.is_some() && action_tip(pill_small(ui, "Pôr de principal", Btn::Ghost, true), "O bônus do eco só vale no primeiro encaixe", None).clicked() {
                    draft::lead(&mut p.d, i);
                    st.edit = Some(0);
                }
            });
        });
    });
    // Sem eco escolhido, o custo é o planejado.
    if e.is_none() {
        ui.add_space(S3);
        let mut costs: Vec<u8> = es.costs.iter().map(|c| c.cost).collect();
        costs.sort_unstable_by(|a, b| b.cmp(a));
        let labels: Vec<String> = costs.iter().map(|c| format!("Custo {c}")).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        if let Some(k) = segmented(ui, "calc_cost", &refs, costs.iter().position(|c| *c == cost).unwrap_or(0)) {
            draft::forget_echo(&mut p.d, i);
            p.d.slots[i].cost = costs[k];
            if draft::main_stat(es, costs[k], p.d.slots[i].main.as_deref()).is_none() {
                p.d.slots[i].main = None;
            }
        }
    }
    ui.add_space(S4);
    let open = es.open_subs(p.d.slots[i].level);
    part(ui, "Nível", &format!("{open} de {} sorteios", es.sub_unlock.len()));
    level(ui, es, &mut p.d, i, Id::unique(("calc_elevel", p.id, i)));

}

/// De onde a peça vem: a sonata e, no primeiro encaixe, o bônus do eco.
fn nature(ui: &mut egui::Ui, cx: &Ctx, w: &mut Work, i: usize) {
    let lib = w.lib;
    let guide = w.me().and_then(|p| p.guide().cloned());
    let Some(p) = w.me_mut() else { return };
    let e: Option<&Echo> = p.d.slots[i].echo.and_then(|x| lib.echo(x));
    // As sonatas do eco, ou as que o guia pede.
    let opts: Vec<u32> = match e {
        Some(e) => e.sonatas.clone(),
        None => {
            let mut v: Vec<u32> = guide.iter().flat_map(|g| &g.echoes).flat_map(|e| e.sets.iter().map(|s| s.0)).chain(p.d.slots.iter().filter_map(|s| s.sonata)).collect();
            let mut seen = std::collections::HashSet::new();
            v.retain(|x| seen.insert(*x));
            v
        }
    };
    if !opts.is_empty() {
        ui.add_space(S3);
        part(ui, "Sonata", "");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S1);
            for sid in opts {
                let Some(so) = lib.sonata(sid) else { continue };
                if chip(ui, cx.store, p.d.slots[i].sonata == Some(sid), so.icon.as_deref(), None, loc(&so.name), None).clicked() {
                    p.d.slots[i].sonata = Some(sid);
                }
            }
        });
    }
    if let Some(sk) = e.filter(|_| i == 0).and_then(|e| cx.store.echo_detail(e.id)).and_then(|d| d.skill_short.clone().or(d.skill.clone())) {
        ui.add_space(S3);
        part(ui, "Bônus do principal", "");
        rich_text(ui, &unfilled_params(&sk).0, FS_LABEL, TEXT, egui::FontFamily::Proportional);
    }
}

/// Régua do nível: arraste ou clique; cada losango libera um sorteio.
fn level(ui: &mut egui::Ui, es: &EchoSystem, d: &mut Draft, i: usize, id: Id) {
    let max = es.max_level.max(1);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let resp = ui.interact(r, id, Sense::click_and_drag());
    let pad = 8.0;
    let track = r.left() + pad..=r.right() - pad - 34.0;
    let x_of = |l: u32| egui::lerp(track.clone(), l as f32 / max as f32);
    if resp.clicked() || resp.dragged() {
        if let Some(p) = resp.interact_pointer_pos() {
            d.slots[i].level = (egui::remap_clamp(p.x, track.clone(), 0.0..=max as f32)).round() as u32;
        }
    }
    let step = bits::ruler_step(ui, &resp);
    if step != 0 {
        d.slots[i].level = d.slots[i].level.saturating_add_signed(step).min(max);
    }
    let lv = d.slots[i].level.min(max);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.dragged(), QUICK);
    let p = ui.painter();
    let y = r.top() + 12.0;
    p.hline(track.clone(), y, Stroke::new(3.0, CONTROL));
    p.hline(*track.start()..=x_of(lv), y, Stroke::new(3.0, STAR));
    for &l in &es.sub_unlock {
        let c = pos2(x_of(l), y);
        let on = l <= lv;
        let s = 4.5;
        let pts = vec![c + vec2(0.0, -s), c + vec2(s, 0.0), c + vec2(0.0, s), c + vec2(-s, 0.0)];
        p.add(egui::Shape::convex_polygon(pts, if on { STAR } else { PANEL }, Stroke::new(1.0, if on { STAR } else { LINE_STRONG })));
        p.text(pos2(c.x, y + 9.0), Align2::CENTER_TOP, l.to_string(), bits::sans(FS_LABEL - 1.0), if on { MUTED } else { FAINT });
    }
    p.circle(pos2(x_of(lv), y), 6.5 + 1.5 * hov, STAR, Stroke::new(2.0, PANEL));
    p.text(pos2(r.right(), y), Align2::RIGHT_CENTER, format!("+{lv}"), bits::bold(FS_BODY), STAR);
    action_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), "Clique ou arraste para o nível do eco", Some("← →"));
}

fn mains(ui: &mut egui::Ui, st: &CalcState, w: &mut Work, es: &EchoSystem, i: usize) {
    let lib = w.lib;
    let Some(p) = w.me_mut() else { return };
    part(ui, "Atributo principal", &format!("no +{}", p.d.slots[i].level));
    main_list(ui, lib, es, &mut p.d, i, &st.echoes[i.min(tune::SUBS - 1)]);
}

/// Os 13 sorteios do jogo com os valores de cada um: clique num valor para pôr, no mesmo para tirar.
fn subs(ui: &mut egui::Ui, st: &CalcState, w: &mut Work, es: &EchoSystem, i: usize) {
    let lib = w.lib;
    let gains = &st.echoes[i.min(tune::SUBS - 1)];
    let Some(p) = w.me_mut() else { return };
    let have = p.d.slots[i].subs.iter().filter(|s| !s.key.is_empty()).count();
    let open = es.open_subs(p.d.slots[i].level);
    let q = draft::quality(es, &p.d.slots[i]).map_or(String::new(), |q| format!(" · qualidade {q}%"));
    part(ui, &format!("Sorteios  {have} de {}", tune::SUBS), &format!("quanto rende{q}"));
    let full = have >= tune::SUBS;
    let peak = gains.subs.iter().copied().fold(0.0, f64::max);
    for (n, s) in es.subs.iter().enumerate() {
        let at = p.d.slots[i].subs.iter().position(|x| x.key == s.key);
        let cur = at.and_then(|k| p.d.slots[i].subs[k].value).and_then(|v| s.rolls.iter().position(|r| (r - v).abs() < 1e-6));
        let live = at.is_none_or(|k| k < open);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
        let enabled = at.is_some() || !full;
        let name_w = (r.width() * 0.32).clamp(92.0, 150.0);
        let gain_w = 50.0;
        let g = gains.subs.get(n).copied().unwrap_or(0.0);
        let c = if at.is_some() { STAR } else if enabled { MUTED } else { FAINT };
        let font = if at.is_some() { bits::bold(FS_LABEL) } else { bits::sans(FS_LABEL) };
        text_elided(ui.painter(), pos2(r.left(), r.center().y - 8.0), &bits::sub_name(lib, &s.key), font, c, name_w - S1);
        // Os valores que o jogo sorteia, do menor ao maior.
        let track = Rect::from_min_max(pos2(r.left() + name_w, r.top()), pos2(r.right() - gain_w, r.bottom()));
        let k = s.rolls.len().max(1);
        // Quem tem menos degraus (ATQ e DEF fixos) ocupa a mesma largura.
        let cell = track.width() / k as f32;
        let resp = ui.interact(track, Id::unique(("calc_sub", p.id, i, &s.key)), if enabled { Sense::click() } else { Sense::hover() });
        let hover = ui.input(|x| x.pointer.hover_pos()).filter(|q| enabled && resp.hovered() && track.contains(*q)).map(|q| (((q.x - track.left()) / cell) as usize).min(k - 1));
        for (j, v) in s.rolls.iter().enumerate() {
            let cr = Rect::from_min_size(pos2(track.left() + cell * j as f32 + 1.0, r.top() + 2.0), vec2(cell - 2.0, r.height() - 4.0));
            let (on, hot) = (cur == Some(j), hover == Some(j));
            let fill = match (on, hot) {
                (true, _) => with_alpha(STAR, if live { 0.95 } else { 0.35 }),
                (_, true) => with_alpha(STAR, 0.12),
                _ => with_alpha(CONTROL, if enabled { 0.8 } else { 0.35 }),
            };
            ui.painter().rect_filled(cr, 4.0, fill);
            let c = if on { ON_SKY } else if hot { STAR } else if enabled { MUTED } else { FAINT };
            let text = if s.pct { bits::short(*v) } else { bits::full(*v) };
            ui.painter().text(cr.center(), Align2::CENTER_CENTER, text, if on { bits::bold(FS_LABEL - 1.0) } else { bits::sans(FS_LABEL - 1.0) }, c);
        }
        let mut set = None;
        if resp.clicked() {
            if let Some(q) = resp.interact_pointer_pos() {
                let j = (((q.x - track.left()) / cell).max(0.0) as usize).min(k - 1);
                set = Some((cur != Some(j)).then_some(j));
            }
        }
        let step = if enabled { bits::ruler_step(ui, &resp) } else { 0 };
        if step != 0 {
            let j = cur.map_or(-1, |c| c as i32) + step;
            set = Some((j >= 0).then_some((j as usize).min(k - 1)));
        }
        let (text, col) = if live { (bits::gain(g), if at.is_some() && g > 0.0005 { CALM } else { mix(FAINT, TEXT, (g / peak.max(1e-9)) as f32) }) } else { (format!("no +{}", at.and_then(|k| es.sub_unlock.get(k)).copied().unwrap_or(25)), FAINT) };
        ui.painter().text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, text, bits::sans(FS_LABEL), col);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Slider, enabled, at.is_some(), draft::stat_label(lib, &s.key)));
        let tip = if !enabled { "Já há cinco sorteios. Tire um para pôr este.".to_owned() } else if at.is_some() { "Clique num valor para mudar, no mesmo para tirar".into() } else { format!("Clique num valor para pôr. No do meio dá {}.", bits::gain(g)) };
        let resp = if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        action_tip(resp, &tip, None);
        if let Some(j) = set {
            let subs = &mut p.d.slots[i].subs;
            match (at, j) {
                (Some(k), Some(j)) => subs[k].value = s.rolls.get(j).copied(),
                (Some(k), None) => {
                    subs.remove(k);
                }
                (None, Some(j)) => {
                    subs.retain(|x| !x.key.is_empty());
                    subs.push(Sub { key: s.key.clone(), value: s.rolls.get(j).copied() });
                }
                (None, None) => {}
            }
        }
    }
    ui.add_space(S3);
    fill_row(ui, w, es, i);
}

/// Preencher os cinco de uma vez, e de onde vêm os valores.
fn fill_row(ui: &mut egui::Ui, w: &mut Work, es: &EchoSystem, i: usize) {
    let (who, report) = (w.who(), w.report.clone());
    let Some(p) = w.me_mut() else { return };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        if let Some(who) = who {
            let b = pill_small(ui, "Os 5 que mais rendem", Btn::Ghost, true);
            if action_tip(b, "Escolhe os cinco e põe cada um no valor do meio", None).clicked() {
                p.d.slots[i].subs = model::good_subs(&report.run, es, who, i).into_iter().map(|(key, v)| Sub { key, value: Some(v) }).collect();
            }
            if action_tip(pill_small(ui, "No máximo", Btn::Ghost, true), "Os cinco que mais rendem, todos no maior valor", None).clicked() {
                p.d.slots[i].subs = tune::best_subs(&report.run, es, who, i).into_iter().map(|(key, v)| Sub { key, value: Some(v) }).collect();
            }
        }
        if !p.d.slots[i].subs.is_empty() && link(ui, "Limpar").clicked() {
            p.d.slots[i].subs.clear();
        }
    });
    ui.add_space(S1);
    bits::note(ui, &format!("Só entram os valores que o jogo sorteia. O cliente não traz essa lista; ela vem da comunidade ({}).", es.rolls_source), FAINT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorteio_no_lugar_certo() {
        let sub = |k: &str| Sub { key: k.into(), value: Some(1.0) };
        let mut s = draft::Slot::default();
        put_sub(&mut s, 2, sub("8%"));
        assert_eq!(s.subs, [Sub::default(), Sub::default(), sub("8%")]);
        put_sub(&mut s, 0, sub("9%"));
        put_sub(&mut s, 2, Sub::default());
        assert_eq!(s.subs, [sub("9%")]);
        put_sub(&mut s, 0, Sub::default());
        assert!(s.subs.is_empty());
    }
}
