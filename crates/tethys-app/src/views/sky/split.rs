//! Céu dividido: uma lâmina vertical arrastável corta o céu. À esquerda, o céu inteiro; à
//! direita, uma lente:
//!
//! - **O que eu tenho:** quem você não tem vira um buraco escuro com contorno tracejado; quem
//!   você tem ganha um anel aceso.
//! - **Favoritos:** o mesmo com a lista de favoritos.
//!
//! A estrela que passa pela lâmina se estica (um rastro horizontal), como luz atravessando um
//! vidro. Clicar no rótulo da direita troca a lente.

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
}

pub(super) fn open(now: f64) -> Split {
    Split { x: 0.5, lens: Lens::Owned, opened: now }
}

/// Desenha a lente, a lâmina e os rótulos. A alça e o rótulo vêm depois do céu, então ganham
/// o clique e o arrasto sobre ele.
pub(super) fn draw(p: &egui::Painter, ui: &egui::Ui, sp: &mut Split, sc: &feats::Scene, roster: &crate::roster::Roster, favorites: &std::collections::BTreeSet<u32>, now: f64) {
    let plot = sc.rect;
    let reduced = sc.reduced;
    let k = if reduced { 1.0 } else { ease_out(((now - sp.opened) as f32 / 0.6).clamp(0.0, 1.0)) };
    // A lâmina entra deslizando do lado direito.
    let x = egui::lerp(plot.right()..=(plot.left() + plot.width() * sp.x), k);
    let right = Rect::from_min_max(pos2(x, plot.top()), plot.max);
    // Lado da lente: um véu frio.
    p.rect_filled(right, 0.0, with_alpha(theme::hex_color("#050812").unwrap_or(BASE), 0.35 * k));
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
        if has(*id) {
            p.circle_stroke(q, r + 5.0, Stroke::new(1.4, with_alpha(lens_col, 0.75 * k)));
        } else {
            // Buraco: cobre a estrela com o fundo e deixa só o contorno tracejado.
            p.circle_filled(q, r + 3.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.92 * k));
            let n = 10;
            for j in 0..n {
                let a0 = j as f32 / n as f32 * TAU;
                let a1 = a0 + TAU / (n as f32 * 2.0);
                p.line_segment([q + vec2(a0.cos(), a0.sin()) * (r + 3.0), q + vec2(a1.cos(), a1.sin()) * (r + 3.0)], Stroke::new(0.8, with_alpha(sc.color[i], 0.45 * k)));
            }
        }
    }
    // A lâmina: fio de luz com brilho, e a alça no meio.
    let glow = with_alpha(mix(lens_col, STAR, 0.5), 0.12 * k);
    p.rect_filled(Rect::from_min_max(pos2(x - 6.0, plot.top()), pos2(x + 6.0, plot.bottom())), 0.0, glow);
    p.vline(x, plot.y_range(), Stroke::new(1.2, with_alpha(STAR, 0.8 * k)));
    let handle = Rect::from_center_size(pos2(x, plot.center().y), vec2(26.0, 44.0));
    let hresp = ui.interact(handle.expand(6.0), egui::Id::unique("sky_split_handle"), Sense::drag());
    let hov = ui.ctx().animate_bool_with_time(hresp.id, hresp.hovered() || hresp.dragged(), crate::motion::QUICK);
    p.rect(handle, 13.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.95 * k), Stroke::new(1.0 + hov, with_alpha(mix(LINE_STRONG, STAR, hov), k)), egui::StrokeKind::Inside);
    p.text(handle.center(), Align2::CENTER_CENTER, "⇔", FontId::proportional(14.0), with_alpha(mix(MUTED, STAR, hov), k));
    if hresp.hovered() || hresp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if hresp.dragged() {
        sp.x = ((x + hresp.drag_delta().x - plot.left()) / plot.width()).clamp(0.08, 0.92);
    }
    // Rótulos no alto de cada lado; o da direita troca a lente.
    let ty = plot.top() + 16.0;
    p.text(pos2(x - 14.0, ty), Align2::RIGHT_CENTER, "TODO O CÉU", FontId::new(FS_LABEL - 2.0, theme::strong()), with_alpha(FAINT, k));
    let (name, n_has) = match sp.lens {
        Lens::Owned => ("O QUE EU TENHO", sc.ids.iter().filter(|i| roster.has(**i)).count()),
        Lens::Favorites => ("FAVORITOS", sc.ids.iter().filter(|i| favorites.contains(*i)).count()),
    };
    let g = p.layout_no_wrap(format!("{name} · {n_has}  ⟳"), FontId::new(FS_LABEL - 2.0, theme::strong()), Color32::PLACEHOLDER);
    let lr = Rect::from_min_size(pos2(x + 10.0, ty - g.size().y / 2.0 - 4.0), g.size() + vec2(12.0, 8.0));
    let lresp = ui.interact(lr, egui::Id::unique("sky_split_lens"), Sense::click());
    let lh = ui.ctx().animate_bool_with_time(lresp.id, lresp.hovered(), crate::motion::QUICK);
    p.rect_filled(lr, 8.0, with_alpha(lens_col, (0.10 + 0.12 * lh) * k));
    p.galley(lr.min + vec2(6.0, 4.0), g, with_alpha(mix(lens_col, STAR, 0.5 + 0.3 * lh), k));
    if lresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if lresp.on_hover_text("Trocar a lente: o que eu tenho ↔ favoritos").clicked() {
        sp.lens = if sp.lens == Lens::Owned { Lens::Favorites } else { Lens::Owned };
    }
    if k < 1.0 {
        ui.ctx().request_repaint();
    }
}
