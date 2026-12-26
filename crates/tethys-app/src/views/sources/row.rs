//! A linha de uma fonte: quem ela é à esquerda, o que ela trouxe à direita (embaixo, na tela
//! estreita). E as peças da amostra: a grade, o item e a faixa de rostos.

use super::super::calc::bits;
use super::super::*;
use egui::{pos2, vec2, Align, Layout};

/// Altura de um item da amostra e a largura mínima dele.
pub const CELL_H: f32 = 52.0;
pub const CELL_W: f32 = 216.0;
/// Lado do retrato nas portas da Encore e na faixa de rostos.
pub const FACE: f32 = 44.0;
/// Lado do retrato de um item.
pub const ART: f32 = 40.0;

/// Um grupo de fontes: um painel só, com um fio entre as linhas.
pub fn rows(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    theme::panel_frame().inner_margin(egui::Margin::symmetric(S4 as i8, 0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

/// Uma fonte. `cx` passa pelos dois lados, um de cada vez.
pub fn row<C: ?Sized>(ui: &mut egui::Ui, first: bool, cx: &mut C, who: impl FnOnce(&mut egui::Ui, &mut C), what: impl FnOnce(&mut egui::Ui, &mut C)) {
    let w = ui.available_width();
    if !first {
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
    }
    ui.add_space(S4);
    if w >= 780.0 {
        let lw = (w * 0.28).clamp(290.0, 400.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S5 * 1.5;
            let col = |ui: &mut egui::Ui, w: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = vec2(S2, S1);
                    add(ui);
                });
            };
            let (mut who, mut what) = (Some(who), Some(what));
            col(ui, lw, &mut |ui| if let Some(f) = who.take() { f(ui, cx) });
            col(ui, w - lw - S5 * 1.5, &mut |ui| if let Some(f) = what.take() { f(ui, cx) });
        });
    } else {
        who(ui, cx);
        ui.add_space(S2);
        what(ui, cx);
    }
    ui.add_space(S4);
}

/// Nome da fonte à esquerda; à direita, o que está acontecendo e o controle dela.
pub fn head(ui: &mut egui::Ui, title: &str, busy: bool, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            control(ui);
            if busy {
                ui.add(egui::Spinner::new().size(14.0).color(STAR));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(theme::title(title, FS_PANEL_TITLE)).truncate());
            });
        });
    });
}

/// Quando a fonte é consultada, no lugar do interruptor de quem não desliga.
pub fn when(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(FAINT).size(FS_LABEL));
}

pub fn text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

/// Uma ação em texto que começa na mesma margem do que vem em cima (o [`link`] comum tem uma folga
/// de cada lado). Tirar a folga com espaço negativo empurraria a página inteira para a esquerda.
pub fn act(ui: &mut egui::Ui, text: &str, glyph: &str) -> Response {
    let g = ui.painter().layout_job(theme::ic_after(text, glyph, FS_LABEL, None));
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x, 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), crate::motion::QUICK);
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, mix(SKY, STAR, hov));
    crate::motion::focus_ring(ui, &resp, r.expand2(vec2(4.0, 0.0)), R_CONTROL);
    resp
}

/// De onde vem, para abrir no navegador.
pub fn sites(ui: &mut egui::Ui, list: &[(&str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, 0.0);
        for (name, url) in list {
            if action_tip(act(ui, name, theme::icon::EXTERNAL_LINK), url, None).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
            }
        }
    });
}

/// Quantas colunas de `min` cabem.
pub fn cols(ui: &egui::Ui, min: f32) -> usize {
    (((ui.available_width() + S5) / (min + S5)).floor() as usize).clamp(1, 8)
}

/// Quantos itens mostrar: até duas fileiras, e a segunda só se passar da metade.
pub fn fit(len: usize, cols: usize) -> usize {
    let n = len.min(cols * 2);
    if n > cols && (n - cols) * 2 <= cols { cols } else { n }
}

/// Itens em `cols` colunas iguais, com o vão da página.
pub fn grid<T>(ui: &mut egui::Ui, items: &[T], cols: usize, mut add: impl FnMut(&mut egui::Ui, f32, usize, &T)) {
    let w = ((ui.available_width() - S5 * (cols as f32 - 1.0)) / cols as f32).floor();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(S5, S3);
        for (r, row) in items.chunks(cols).enumerate() {
            ui.horizontal_top(|ui| {
                for (k, it) in row.iter().enumerate() {
                    add(ui, w, r * cols + k, it);
                }
            });
        }
    });
}

/// Um item da amostra: a arte (`art` de largura, 0 = sem arte), o nome e uma linha de apoio.
pub fn cell(ui: &mut egui::Ui, w: f32, art: f32, title: &str, sub: &str, tone: Color32, paint: impl FnOnce(&egui::Ui, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, CELL_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title}, {sub}")));
    let hov = bits::wash(ui, &resp, r.expand2(vec2(S2, 0.0)), false);
    if art > 0.0 {
        paint(ui, Rect::from_min_size(pos2(r.left(), r.center().y - ART / 2.0), vec2(art, ART)));
    }
    let x = r.left() + if art > 0.0 { art + S3 } else { 0.0 };
    let room = r.right() - x;
    let p = ui.painter();
    text_elided(p, pos2(x, r.center().y - 18.0), title, bits::sans(FS_CONTROL), mix(TEXT, STAR, hov), room);
    text_elided(p, pos2(x, r.center().y + 1.0), sub, bits::sans(FS_LABEL), tone, room);
    resp
}

pub fn face(ui: &egui::Ui, store: &Store, lib: &Library, q: Rect, id: u32) {
    let r = lib.resonator(id);
    let ring = r.map_or(LINE_STRONG, |r| with_alpha(theme::element_color(&element_key(lib, r)), 0.6));
    avatar(ui, store, q, r.and_then(|r| r.icon.as_deref()), ring);
}

/// A arte da arma. Sem imagem na fonte, o símbolo do tipo dela, apagado, como no Convene.
pub fn arm(ui: &egui::Ui, store: &Store, lib: &Library, q: Rect, id: u32) {
    let Some(w) = lib.weapon(id) else { return avatar(ui, store, q, None, LINE_STRONG) };
    if let Some(rel) = &w.icon {
        paint_object(ui, &store.asset_uri(rel), q.shrink(2.0), Color32::WHITE);
    } else if let Some(rel) = lib.weapon_type(w.weapon_type_id).and_then(|t| t.icon.as_deref()) {
        paint_object(ui, &store.asset_uri(rel), q.shrink(6.0), MUTED);
    }
}

/// Rostos sobrepostos, o primeiro por cima.
pub fn faces(ui: &egui::Ui, store: &Store, lib: &Library, q: Rect, ids: &[u32]) {
    for (i, id) in ids.iter().enumerate().rev() {
        face(ui, store, lib, Rect::from_min_size(q.min + vec2(26.0 * i as f32, 0.0), Vec2::splat(ART)), *id);
    }
}

pub fn faces_w(n: usize) -> f32 {
    ART + 26.0 * n.saturating_sub(1) as f32
}

/// Uma faixa de rostos em até duas fileiras, cada um com o seu clique. Devolve quem foi clicado.
/// O que não coube vira "+N" no último lugar.
pub fn strip(ui: &mut egui::Ui, store: &Store, lib: &Library, ids: &[u32], tip: impl Fn(u32) -> &'static str) -> Option<u32> {
    let step = FACE + S2;
    let per = (((ui.available_width() + S2) / step).floor() as usize).max(1);
    let room = per * 2;
    let show = if ids.len() > room { room - 1 } else { ids.len() };
    let slots = show + usize::from(ids.len() > room);
    let rows = slots.div_ceil(per);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * step - S2), Sense::hover());
    let at = |i: usize| Rect::from_min_size(area.min + vec2((i % per) as f32 * step, (i / per) as f32 * step), Vec2::splat(FACE));
    let mut hit = None;
    for (i, id) in ids.iter().take(show).enumerate() {
        let q = at(i);
        let name = lib.resonator(*id).map_or("", |r| loc(&r.name));
        let resp = ui.interact(q, ui.scope_id().with(("strip", *id)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        face(ui, store, lib, q, *id);
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), crate::motion::QUICK);
        if hov > 0.0 {
            ui.painter().circle_stroke(q.center(), FACE / 2.0, Stroke::new(1.5, with_alpha(STAR, 0.8 * hov)));
        }
        if rich_tip(resp, None, name, tip(*id), Some("Clique para abrir a ficha")).clicked() {
            hit = Some(*id);
        }
    }
    if ids.len() > show {
        ui.painter().text(at(show).center(), egui::Align2::CENTER_CENTER, format!("+{}", ids.len() - show), bits::sans(FS_CONTROL), MUTED);
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segunda_fileira_so_se_passar_da_metade() {
        assert_eq!(fit(10, 4), 8);
        assert_eq!(fit(9, 5), 9);
        assert_eq!(fit(6, 4), 4);
        assert_eq!(fit(3, 4), 3);
        assert_eq!(fit(9, 1), 2);
        assert_eq!(fit(0, 3), 0);
    }
}
