//! Céu dividido: uma lâmina vertical arrastável corta o céu. À esquerda, o céu inteiro; à
//! direita, uma lente:
//!
//! - **O que eu tenho:** quem você não tem recua (um véu da cor da noite por cima); quem você tem
//!   ganha um anel aceso.
//! - **Favoritos:** o mesmo com a lista de favoritos.
//!
//! A estrela que passa pela lâmina se estica (um rastro horizontal), como luz atravessando um
//! vidro. Os rótulos ficam presos à alça (andam com ela); clicar no da direita troca a lente.
//! Abrir faz a lâmina entrar pela direita; fechar (Esc ou o trilho) a leva de volta.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lens {
    Owned,
    Favorites,
}

#[derive(Clone, Copy)]
pub(super) struct Split {
    /// Posição da lâmina (0–1 na largura do quadro).
    pub x: f32,
    pub lens: Lens,
    pub opened: f64,
    /// Fechando desde (a lâmina volta para a direita e some).
    pub closing: Option<f64>,
}

const IN_S: f32 = 0.6;
const OUT_S: f32 = 0.45;

pub(super) fn open(now: f64) -> Split {
    Split { x: 0.5, lens: Lens::Owned, opened: now, closing: None }
}

/// Pede para fechar (anima a saída).
pub(super) fn close(sp: &mut Split, now: f64) {
    if sp.closing.is_none() {
        sp.closing = Some(now);
    }
}

/// Peso da lâmina (0–1).
fn weight(sp: &Split, now: f64, reduced: bool) -> f32 {
    if reduced {
        return if sp.closing.is_some() { 0.0 } else { 1.0 };
    }
    match sp.closing {
        Some(t0) => 1.0 - ease_out(((now - t0) as f32 / OUT_S).clamp(0.0, 1.0)),
        None => ease_out(((now - sp.opened) as f32 / IN_S).clamp(0.0, 1.0)),
    }
}

/// Desenha a lente, a lâmina e os rótulos. Devolve `None` quando terminou de fechar; senão, o
/// que a alça e os rótulos ocupam (os nomes das estrelas desviam deles). A alça e o rótulo vêm
/// depois do céu, então ganham o clique e o arrasto sobre ele.
pub(super) fn draw(p: &egui::Painter, ui: &egui::Ui, sp: &mut Split, sc: &feats::Scene, roster: &crate::roster::Roster, favorites: &std::collections::BTreeSet<u32>, now: f64) -> Option<[Rect; 3]> {
    let plot = sc.rect;
    let k = weight(sp, now, sc.reduced);
    if sp.closing.is_some() && k <= 0.0 {
        return None;
    }
    // A lâmina entra deslizando do lado direito (e volta por ele ao fechar).
    let x = egui::lerp(plot.right()..=(plot.left() + plot.width() * sp.x), k);
    let right = Rect::from_min_max(pos2(x, plot.top()), plot.max);
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    // Lado da lente: um véu frio.
    p.rect_filled(right, 0.0, with_alpha(theme::hex_color("#050812").unwrap_or(BASE), 0.32 * k));
    let has = |id: u32| match sp.lens {
        Lens::Owned => roster.has(id),
        Lens::Favorites => favorites.contains(&id),
    };
    let lens_col = match sp.lens {
        Lens::Owned => CALM,
        Lens::Favorites => SIGNAL,
    };
    for (i, id) in sc.ids.iter().enumerate() {
        let q = sc.pos[i];
        let r = sc.radius[i];
        // Atravessando a lâmina: rastro esticado dos dois lados.
        let d = q.x - x;
        if d.abs() < 26.0 {
            let s = 1.0 - d.abs() / 26.0;
            let len = 18.0 * s;
            let c = sc.color[i];
            p.line_segment([q - vec2(len, 0.0), q + vec2(len, 0.0)], Stroke::new(r * 1.4, with_alpha(mix(c, STAR, 0.4), 0.35 * s * k)));
        }
        if q.x <= x || !plot.contains(q) {
            continue;
        }
        // Entra com a lâmina: quem está logo atrás dela muda primeiro.
        let e = ((x - q.x).abs() / 60.0).clamp(0.0, 1.0) * k;
        if has(*id) {
            radial(p, q, Vec2::splat(r + 14.0), with_alpha(lens_col, 0.16 * e));
            p.circle_stroke(q, r + 5.0, Stroke::new(1.4, with_alpha(lens_col, 0.8 * e)));
        } else {
            // Recua: véu macio da cor da noite por cima (sem buraco nem tracejado).
            radial(p, q, Vec2::splat(r * 2.6 + 6.0), with_alpha(night, 0.78 * e));
            p.circle_filled(q, r * 0.55, with_alpha(mix(sc.color[i], MUTED, 0.7), 0.45 * e));
        }
    }
    // A lâmina: fio de luz com brilho, e a alça no meio.
    let glow = with_alpha(mix(lens_col, STAR, 0.5), 0.12 * k);
    p.rect_filled(Rect::from_min_max(pos2(x - 6.0, plot.top()), pos2(x + 6.0, plot.bottom())), 0.0, glow);
    p.vline(x, plot.y_range(), Stroke::new(1.2, with_alpha(STAR, 0.8 * k)));
    let handle = Rect::from_center_size(pos2(x, plot.center().y), vec2(26.0, 44.0));
    let hresp = ui.interact(handle.expand(6.0), egui::Id::unique("sky_split_handle"), Sense::drag());
    let hov = ui.ctx().animate_bool_with_time(hresp.id, hresp.hovered() || hresp.dragged(), crate::motion::QUICK);
    let panel = theme::hex_color("#0B0D14").unwrap_or(BASE);
    p.rect(handle, 13.0, with_alpha(panel, 0.95 * k), Stroke::new(1.0 + hov, with_alpha(mix(LINE_STRONG, STAR, hov), k)), egui::StrokeKind::Inside);
    p.text(handle.center(), Align2::CENTER_CENTER, "⇔", FontId::proportional(14.0), with_alpha(mix(MUTED, STAR, hov), k));
    if hresp.hovered() || hresp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if hresp.dragged() && sp.closing.is_none() {
        sp.x = ((x + hresp.drag_delta().x - plot.left()) / plot.width()).clamp(0.08, 0.92);
    }
    // Rótulos presos à alça, um de cada lado (andam com a lâmina, nunca embaixo de um painel).
    let cy = handle.center().y;
    let lg = p.layout_no_wrap("Todo o céu".to_owned(), FontId::proportional(FS_LABEL - 1.0), Color32::PLACEHOLDER);
    let lr = Rect::from_min_size(pos2(handle.left() - 10.0 - lg.size().x - 16.0, cy - 12.0), vec2(lg.size().x + 16.0, 24.0));
    p.rect(lr, 12.0, with_alpha(panel, 0.88 * k), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8 * k)), egui::StrokeKind::Inside);
    p.galley(pos2(lr.left() + 8.0, cy - lg.size().y / 2.0), lg, with_alpha(MUTED, k));
    let (name, n_has) = match sp.lens {
        Lens::Owned => ("O que eu tenho", sc.ids.iter().filter(|i| roster.has(**i)).count()),
        Lens::Favorites => ("Favoritos", sc.ids.iter().filter(|i| favorites.contains(*i)).count()),
    };
    let g = p.layout_no_wrap(format!("{name} · {n_has}"), FontId::new(FS_LABEL - 1.0, theme::strong()), Color32::PLACEHOLDER);
    let rr = Rect::from_min_size(pos2(handle.right() + 10.0, cy - 12.0), vec2(g.size().x + 44.0, 24.0));
    let lresp = ui.interact(rr, egui::Id::unique("sky_split_lens"), Sense::click());
    let lh = ui.ctx().animate_bool_with_time(lresp.id, lresp.hovered(), crate::motion::QUICK);
    p.rect(rr, 12.0, with_alpha(mix(panel, lens_col, 0.18 + 0.12 * lh), 0.92 * k), Stroke::new(1.0, with_alpha(lens_col, (0.45 + 0.3 * lh) * k)), egui::StrokeKind::Inside);
    p.circle_filled(pos2(rr.left() + 11.0, cy), 3.0, with_alpha(lens_col, k));
    p.galley(pos2(rr.left() + 20.0, cy - g.size().y / 2.0), g, with_alpha(mix(lens_col, STAR, 0.6 + 0.3 * lh), k));
    p.text(pos2(rr.right() - 12.0, cy), Align2::CENTER_CENTER, "⟳", FontId::proportional(FS_LABEL), with_alpha(mix(MUTED, STAR, lh), k));
    if lresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if action_tip(lresp, "Trocar a lente: o que eu tenho ↔ favoritos", None).clicked() {
        sp.lens = if sp.lens == Lens::Owned { Lens::Favorites } else { Lens::Owned };
    }
    let busy = if sp.closing.is_some() { k > 0.0 } else { k < 1.0 };
    if busy {
        ui.ctx().request_repaint();
    }
    Some([handle, lr, rr])
}
