//! Modo Ajustar, no próprio overlay: a barra (mover, estilo, só a linha do tempo, restaurar,
//! pronto, fechar), as alças (borda = duração, canto = tamanho) com o balão do valor, e fora do
//! modo Ajustar a alça discreta e a dica do atalho Ctrl+Shift+O.

use crate::draw::{alpha, icon, mix, paint_icon, strong, BASE, LINE, MUTED, STAR, TEXT};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use tethys_sync::overlay::{Config, Layout, Style};

/// Largura mínima da janela no modo Ajustar: cabe a barra inteira sem nada se encostar.
pub const BAR_W: f32 = 668.0;
pub const BAR_H: f32 = 40.0;
/// Faixa de cima fora do modo Ajustar: a alça discreta e a dica.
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

fn icon_btn(ui: &Ui, p: &Painter, r: Rect, glyph: &str, id: &str) -> bool {
    let (click, hov) = hit(ui, r, id);
    p.rect_filled(r, 8.0, alpha(STAR, 0.08 * hov));
    paint_icon(p, r.center(), glyph, 15.0, mix(TEXT, STAR, hov));
    click
}

/// Duas opções lado a lado, a escolhida com fundo claro.
fn pair(ui: &Ui, p: &Painter, left: Pos2, labels: [&str; 2], sel: usize, id: &str) -> (Option<usize>, f32) {
    let font = FontId::new(12.0, strong());
    let ws: Vec<f32> = labels.iter().map(|l| p.layout_no_wrap((*l).into(), font.clone(), TEXT).size().x + 22.0).collect();
    let h = 28.0;
    let all = Rect::from_min_size(pos2(left.x, left.y - h / 2.0), vec2(ws[0] + ws[1] + 4.0, h));
    p.rect(all, 8.0, alpha(STAR, 0.04), Stroke::new(1.0, alpha(STAR, 0.1)), egui::StrokeKind::Inside);
    let mut x = all.left() + 2.0;
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, all.top() + 2.0), vec2(ws[i], h - 4.0));
        let (click, hov) = hit(ui, r, &format!("{id}{i}"));
        let on = i == sel;
        p.rect_filled(r, 6.0, if on { STAR } else { alpha(STAR, 0.07 * hov) });
        p.text(r.center(), Align2::CENTER_CENTER, *l, font.clone(), if on { BASE } else { mix(MUTED, STAR, hov) });
        if click && !on {
            out = Some(i);
        }
        x += ws[i];
    }
    (out, all.width())
}

pub fn show(ui: &Ui, top_left: Pos2, width: f32, c: &Config) -> Vec<Action> {
    let p = ui.painter();
    let mut out = Vec::new();
    let bar = Rect::from_min_size(top_left, vec2(width, BAR_H));
    p.rect(bar, 12.0, alpha(BASE, 0.94), Stroke::new(1.0, alpha(STAR, 0.1)), egui::StrokeKind::Inside);
    let cy = bar.center().y;
    // Mover: o ícone e o convite; a janela toda arrasta, a barra só diz como.
    paint_icon(p, pos2(bar.left() + 20.0, cy), icon::MOVE, 15.0, STAR);
    let r = p.text(pos2(bar.left() + 36.0, cy), Align2::LEFT_CENTER, "Arraste para mover", FontId::new(12.5, strong()), STAR);
    let mut x = r.right() + 16.0;
    let (pick, w) = pair(ui, p, pos2(x, cy), ["Trilho", "Lista"], if c.style == Style::Rail { 0 } else { 1 }, "estilo");
    if let Some(i) = pick {
        out.push(Action::Style(if i == 0 { Style::Rail } else { Style::List }));
    }
    x += w + 8.0;
    let (pick, _) = pair(ui, p, pos2(x, cy), ["Com teclas", "Só a linha"], if c.layout == Layout::Full { 0 } else { 1 }, "layout");
    if let Some(i) = pick {
        out.push(Action::Layout(if i == 0 { Layout::Full } else { Layout::TimelineOnly }));
    }

    let btn = 30.0;
    let sq = |right: f32| Rect::from_min_size(pos2(right - btn, cy - btn / 2.0), Vec2::splat(btn));
    let mut x = bar.right() - 5.0;
    if icon_btn(ui, p, sq(x), icon::X, "fechar") {
        out.push(Action::Close);
    }
    x -= btn + 4.0;
    // Pronto: o único botão cheio (é o que se faz ao terminar).
    let label = p.layout_no_wrap("Pronto".into(), FontId::new(12.5, strong()), Color32::PLACEHOLDER);
    let w = 10.0 + 14.0 + 6.0 + label.size().x + 12.0;
    let done = Rect::from_min_max(pos2(x - w, cy - btn / 2.0), pos2(x, cy + btn / 2.0));
    let (click, hov) = hit(ui, done, "pronto");
    p.rect_filled(done, 8.0, mix(mix(STAR, TEXT, 0.35), STAR, hov));
    paint_icon(p, pos2(done.left() + 10.0 + 7.0, cy), icon::CHECK, 14.0, BASE);
    p.galley(pos2(done.left() + 10.0 + 14.0 + 6.0, cy - label.size().y / 2.0), label, BASE);
    if click {
        out.push(Action::Done);
    }
    x = done.left() - 4.0;
    if icon_btn(ui, p, sq(x), icon::ROTATE, "restaurar") {
        out.push(Action::Reset);
    }
    out
}

/// Balão com o valor durante o arrasto ("130% · 6 s").
pub fn bubble(p: &Painter, at: Pos2, text: &str) {
    let g = p.layout_no_wrap(text.to_owned(), FontId::new(12.0, strong()), Color32::PLACEHOLDER);
    let r = Rect::from_center_size(at, g.size() + vec2(18.0, 10.0));
    p.rect(r, r.height() / 2.0, alpha(STAR, 0.97), Stroke::NONE, egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, BASE);
}

/// Fora do modo Ajustar: a alça discreta (o clique atravessa; ela só lembra que dá para mover) e,
/// quando é hora, a dica do atalho.
pub fn chrome(p: &Painter, left: Pos2, hint: f32, a: f32) {
    let cy = left.y + CHROME_H / 2.0;
    paint_icon(p, pos2(left.x + 9.0, cy), icon::MOVE, 12.0, alpha(STAR, 0.35 * a.max(hint)));
    if hint <= 0.01 {
        return;
    }
    // "Ctrl + Shift + O  para ajustar", com as teclas desenhadas como teclas.
    let font = FontId::new(10.5, strong());
    let mut x = left.x + 24.0;
    let chip_h = 18.0;
    let total = {
        let mut w = 0.0;
        for k in ["Ctrl", "Shift", "O"] {
            w += p.layout_no_wrap(k.into(), font.clone(), TEXT).size().x + 12.0 + 4.0;
        }
        w + p.layout_no_wrap("para ajustar".into(), FontId::new(11.5, FontFamily::Proportional), TEXT).size().x + 22.0
    };
    p.rect(Rect::from_min_size(pos2(x - 6.0, cy - 12.0), vec2(total, 24.0)), 12.0, alpha(BASE, 0.9 * hint), Stroke::new(1.0, alpha(STAR, 0.12 * hint)), egui::StrokeKind::Inside);
    for k in ["Ctrl", "Shift", "O"] {
        let g = p.layout_no_wrap(k.into(), font.clone(), Color32::PLACEHOLDER);
        let r = Rect::from_min_size(pos2(x, cy - chip_h / 2.0), vec2(g.size().x + 12.0, chip_h));
        p.rect(r, 4.0, alpha(LINE, 0.6 * hint), Stroke::new(1.0, alpha(STAR, 0.25 * hint)), egui::StrokeKind::Inside);
        p.galley(r.center() - g.size() / 2.0, g, alpha(STAR, hint));
        x = r.right() + 4.0;
    }
    p.text(pos2(x + 4.0, cy), Align2::LEFT_CENTER, "para ajustar", FontId::new(11.5, FontFamily::Proportional), alpha(TEXT, hint));
}
