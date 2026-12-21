//! A barra do modo Ajustar (mover, estilo, só a linha do tempo, restaurar, pronto, fechar) e o
//! balão do valor; fora do modo Ajustar, a alça discreta e os avisos com o atalho de verdade.
//!
//! A barra não acompanha o tamanho do overlay: `k` desfaz a escala (ela é sempre legível).

use crate::draw::{alpha, cap_width, icon, mix, paint_cap, paint_icon, strong, BASE, LINE, MUTED, STAR, TEXT};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use tethys_sync::overlay::{Config, Hotkey, Layout, Style};

/// Largura da barra: cabe tudo sem nada se encostar.
pub const BAR_W: f32 = 624.0;
pub const BAR_H: f32 = 44.0;
/// Faixa de cima do overlay: a alça discreta e a dica.
pub const CHROME_H: f32 = 24.0;

pub enum Action {
    Style(Style),
    Layout(Layout),
    Reset,
    Done,
    Close,
}

/// Botão desenhado à mão: devolve (clicou, quanto o mouse está em cima, 0–1).
fn hit(ui: &Ui, r: Rect, id: &str) -> (bool, f32) {
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (resp.clicked(), hov)
}

fn icon_btn(ui: &Ui, p: &Painter, r: Rect, k: f32, glyph: &str, id: &str) -> bool {
    let (click, hov) = hit(ui, r, id);
    p.rect_filled(r, 8.0 * k, alpha(STAR, 0.08 * hov));
    paint_icon(p, r.center(), glyph, 15.0 * k, mix(TEXT, STAR, hov));
    click
}

/// Duas opções lado a lado, a escolhida com fundo claro.
fn pair(ui: &Ui, p: &Painter, left: Pos2, k: f32, labels: [&str; 2], sel: usize, id: &str) -> (Option<usize>, f32) {
    let font = FontId::new(12.0 * k, strong());
    let ws: Vec<f32> = labels.iter().map(|l| p.layout_no_wrap((*l).into(), font.clone(), TEXT).size().x + 22.0 * k).collect();
    let (h, pad) = (30.0 * k, 2.0 * k);
    let all = Rect::from_min_size(pos2(left.x, left.y - h / 2.0), vec2(ws[0] + ws[1] + 2.0 * pad, h));
    p.rect(all, 8.0 * k, alpha(STAR, 0.04), Stroke::new(k, alpha(STAR, 0.1)), egui::StrokeKind::Inside);
    let mut x = all.left() + pad;
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, all.top() + pad), vec2(ws[i], h - 2.0 * pad));
        let (click, hov) = hit(ui, r, &format!("{id}{i}"));
        let on = i == sel;
        p.rect_filled(r, 6.0 * k, if on { STAR } else { alpha(STAR, 0.07 * hov) });
        p.text(r.center(), Align2::CENTER_CENTER, *l, font.clone(), if on { BASE } else { mix(MUTED, STAR, hov) });
        if click && !on {
            out = Some(i);
        }
        x += ws[i];
    }
    (out, all.width())
}

/// A barra em `top_left`; `k` = pontos por ponto de barra (1 / escala do overlay).
pub fn show(ui: &Ui, top_left: Pos2, k: f32, c: &Config) -> Vec<Action> {
    let p = ui.painter();
    let mut out = Vec::new();
    let bar = Rect::from_min_size(top_left, vec2(BAR_W, BAR_H) * k);
    // O fundo segura o clique: apertar a barra não arrasta o que está atrás dela.
    ui.interact(bar, ui.scope_id().with("barra"), Sense::click_and_drag());
    p.rect(bar, 12.0 * k, alpha(BASE, 0.96), Stroke::new(k, alpha(STAR, 0.14)), egui::StrokeKind::Inside);
    let cy = bar.center().y;
    // Mover: a moldura toda arrasta, a barra só diz como.
    paint_icon(p, pos2(bar.left() + 20.0 * k, cy), icon::MOVE, 15.0 * k, STAR);
    let r = p.text(pos2(bar.left() + 36.0 * k, cy), Align2::LEFT_CENTER, "Arraste para mover", FontId::new(12.5 * k, strong()), STAR);
    let mut x = r.right() + 16.0 * k;
    let (pick, w) = pair(ui, p, pos2(x, cy), k, ["Trilho", "Lista"], if c.style == Style::Rail { 0 } else { 1 }, "estilo");
    if let Some(i) = pick {
        out.push(Action::Style(if i == 0 { Style::Rail } else { Style::List }));
    }
    x += w + 8.0 * k;
    let (pick, _) = pair(ui, p, pos2(x, cy), k, ["Com teclas", "Só a linha"], if c.layout == Layout::Full { 0 } else { 1 }, "layout");
    if let Some(i) = pick {
        out.push(Action::Layout(if i == 0 { Layout::Full } else { Layout::TimelineOnly }));
    }

    let btn = 32.0 * k;
    let sq = |right: f32| Rect::from_min_size(pos2(right - btn, cy - btn / 2.0), Vec2::splat(btn));
    let mut x = bar.right() - 6.0 * k;
    if icon_btn(ui, p, sq(x), k, icon::X, "fechar") {
        out.push(Action::Close);
    }
    x -= btn + 4.0 * k;
    // Pronto: o único botão cheio (é o que se faz ao terminar).
    let label = p.layout_no_wrap("Pronto".into(), FontId::new(12.5 * k, strong()), Color32::PLACEHOLDER);
    let done = Rect::from_min_max(pos2(x - 42.0 * k - label.size().x, cy - btn / 2.0), pos2(x, cy + btn / 2.0));
    let (click, hov) = hit(ui, done, "pronto");
    p.rect_filled(done, 8.0 * k, mix(mix(STAR, TEXT, 0.35), STAR, hov));
    paint_icon(p, pos2(done.left() + 17.0 * k, cy), icon::CHECK, 14.0 * k, BASE);
    p.galley(pos2(done.left() + 30.0 * k, cy - label.size().y / 2.0), label, BASE);
    if click {
        out.push(Action::Done);
    }
    x = done.left() - 4.0 * k;
    if icon_btn(ui, p, sq(x), k, icon::ROTATE, "restaurar") {
        out.push(Action::Reset);
    }
    out
}

/// Balão com o valor durante o gesto ("130% · 6 s").
pub fn bubble(p: &Painter, at: Pos2, k: f32, text: &str) {
    let g = p.layout_no_wrap(text.to_owned(), FontId::new(12.0 * k, strong()), Color32::PLACEHOLDER);
    let r = Rect::from_center_size(at, g.size() + vec2(18.0, 10.0) * k);
    p.rect(r, r.height() / 2.0, alpha(STAR, 0.97), Stroke::NONE, egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, BASE);
}

/// O vermelho da gravação.
const REC: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

/// O ponto da gravação: cheio enquanto a luta corre, só o aro esperando o primeiro golpe.
pub fn rec_dot(p: &Painter, c: Pos2, on: bool, a: f32) {
    if on {
        p.circle_filled(c, 4.0, alpha(REC, a));
    } else {
        p.circle_stroke(c, 3.5, Stroke::new(1.25, alpha(REC, a)));
    }
}

/// Fora do modo Ajustar: a alça discreta (o clique atravessa; ela só lembra que dá para mover) e,
/// com a gravação ligada (`rec`), o ponto com o tempo da luta.
pub fn chrome(p: &Painter, left: Pos2, a: f32, rec: Option<Option<i64>>) {
    let cy = left.y + CHROME_H / 2.0;
    paint_icon(p, pos2(left.x + 9.0, cy), icon::MOVE, 12.0, alpha(STAR, 0.35 * a));
    let Some(ms) = rec else { return };
    rec_dot(p, pos2(left.x + 28.0, cy), ms.is_some(), a);
    let text = ms.map_or("Espera o primeiro golpe".to_owned(), crate::rec::clock);
    let g = p.layout_no_wrap(text, FontId::new(11.5, strong()), Color32::PLACEHOLDER);
    let at = pos2(left.x + 38.0, cy - g.size().y / 2.0);
    // Contorno escuro: sem fundo, o texto some em cena clara.
    p.galley(at + vec2(0.0, 1.0), g.clone(), alpha(BASE, 0.8 * a));
    p.galley(at, g, alpha(if ms.is_some() { STAR } else { MUTED }, a));
}

/// Aviso na faixa de cima: um ícone, as teclas do atalho e o que ele faz ("Ctrl Shift O para
/// ajustar"). Sem atalho escolhido, só o texto do que está acontecendo.
pub fn notice(p: &Painter, left: Pos2, glyph: &str, state: &str, key: Hotkey, verb: &str, a: f32) {
    if a <= 0.01 {
        return;
    }
    let cy = left.y + CHROME_H / 2.0;
    let body = |s: &str| p.layout_no_wrap(s.into(), FontId::new(11.5, FontFamily::Proportional), Color32::PLACEHOLDER);
    let parts = key.parts();
    let state = (!state.is_empty()).then(|| p.layout_no_wrap(state.into(), FontId::new(11.5, strong()), Color32::PLACEHOLDER));
    let verb = (!parts.is_empty()).then(|| body(verb));
    let caps: Vec<f32> = parts.iter().map(|k| (cap_width(p, k, 10.5) + 12.0).max(18.0)).collect();
    let mut w = 28.0;
    w += state.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    w += caps.iter().map(|c| c + 4.0).sum::<f32>();
    w += verb.as_ref().map_or(0.0, |g| g.size().x + 12.0);
    p.rect(Rect::from_min_size(pos2(left.x, cy - 12.0), vec2(w, 24.0)), 8.0, alpha(BASE, 0.92 * a), Stroke::new(1.0, alpha(STAR, 0.14 * a)), egui::StrokeKind::Inside);
    if glyph == icon::DOT {
        rec_dot(p, pos2(left.x + 14.0, cy), false, a);
    } else {
        paint_icon(p, pos2(left.x + 14.0, cy), glyph, 12.0, alpha(STAR, a));
    }
    let mut x = left.x + 26.0;
    if let Some(g) = state {
        let gw = g.size().x;
        p.galley(pos2(x, cy - g.size().y / 2.0), g, alpha(STAR, a));
        x += gw + 8.0;
    }
    for (cap, w) in parts.iter().zip(caps) {
        let r = Rect::from_min_size(pos2(x, cy - 9.0), vec2(w, 18.0));
        p.rect(r, 4.0, alpha(LINE, 0.6 * a), Stroke::new(1.0, alpha(STAR, 0.25 * a)), egui::StrokeKind::Inside);
        paint_cap(p, r.center(), cap, 10.5, alpha(STAR, a), alpha(STAR, a));
        x = r.right() + 4.0;
    }
    if let Some(g) = verb {
        p.galley(pos2(x + 2.0, cy - g.size().y / 2.0), g, alpha(TEXT, a));
    }
}
