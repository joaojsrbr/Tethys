//! O mini-mapa, no canto de baixo à esquerda, em cima do botão Menu: o céu inteiro em miniatura, com o
//! pedaço que a tela mostra. Clique numa estrela para ir até ela; arraste para andar com a câmera.
//!
//! `canvas` e `fib_view` guardam o retrato do quadro (`Shot`); aqui ele é desenhado e vira movimento.

use super::*;

const WIDE: f32 = 248.0;
/// Distância do mouse a uma estrela do mapa para valer como ela.
const NEAR: f32 = 11.0;

/// O quadro de agora em coordenadas 0–1.
#[derive(Clone)]
pub(super) struct Shot {
    /// (quem, onde, cor, está no mapa com força).
    pub dots: Vec<(u32, Pos2, Color32, bool)>,
    /// O que a tela mostra.
    pub view: Rect,
    pub hole: Option<Pos2>,
    /// Largura ÷ altura do quadro, para o mapa não deformar o céu.
    pub aspect: f32,
}

impl Default for Shot {
    fn default() -> Self {
        Self { dots: vec![], view: Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), hole: None, aspect: 1.8 }
    }
}

/// Onde o mapa fica: em cima do botão Menu ou, com a barra aberta (`menu`, 0–1), no canto que ele deixou.
/// O rodapé e os painéis de baixo contam com esse espaço.
fn place(area: Rect, aspect: f32, menu: f32) -> Rect {
    let h = (WIDE / aspect.clamp(1.2, 2.8)).clamp(104.0, 156.0);
    let floor = egui::lerp(crate::sidebar::sky_dock_rect(area).top() - 8.0..=area.bottom() - 16.0, ease_out(menu));
    Rect::from_min_size(pos2(area.left() + 16.0, floor - h), vec2(WIDE, h))
}

/// Desenha o mapa e devolve o espaço dele. `k` = quanto os controles estão à vista.
pub(super) fn show(ui: &mut egui::Ui, lib: &Library, st: &mut SkyState, area: Rect, k: f32, t: f64) -> Option<Rect> {
    let ctx = ui.ctx().clone();
    // De perto o mapa não diz nada: some enquanto o sistema de alguém toma a tela. Onde a régua do tempo
    // já é o mapa do arranjo, também.
    let on = st.map_on && !st.mode.dated() && !theme::compact(&ctx) && st.sys.w < 0.5 && area.height() > 480.0;
    let open = ctx.animate_bool_with_time(egui::Id::unique("sky_map_open"), on, if theme::reduced(&ctx) { 0.0 } else { crate::motion::SETTLE });
    if open <= 0.0 {
        return None;
    }
    let e = ease_out(open);
    let a = k * e;
    let menu = ctx.data(|d| d.get_temp::<f32>(egui::Id::unique(crate::sidebar::MENU_K))).unwrap_or(0.0);
    let r = place(area, st.shot.aspect, menu).translate(vec2(0.0, 10.0 * (1.0 - e)));
    let resp = ui.interact(r, egui::Id::unique("sky_minimap"), if on && k > 0.5 { Sense::click_and_drag() } else { Sense::hover() });
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(r);
    p.rect(r, R_PANEL, with_alpha(lens::night(), 0.86 * a), Stroke::new(1.0, with_alpha(mix(LINE, LINE_STRONG, hov), a)), egui::StrokeKind::Inside);

    // Escala igual nos dois eixos: o céu não deforma, só sobra margem.
    let room = r.shrink(12.0);
    let asp = st.shot.aspect.max(0.2);
    let size = if room.width() / room.height() > asp { vec2(room.height() * asp, room.height()) } else { vec2(room.width(), room.width() / asp) };
    let inner = Rect::from_center_size(room.center(), size);
    let at = |u: Pos2| inner.min + u.to_vec2() * inner.size();

    if let Some(h) = st.shot.hole {
        p.circle(at(h), 3.0, with_alpha(Color32::BLACK, a), Stroke::new(1.2, with_alpha(HOLE, 0.9 * a)));
    }
    let mouse = resp.hover_pos();
    let near = mouse.and_then(|q| st.shot.dots.iter().map(|d| (d, at(d.1).distance(q))).filter(|x| x.1 < NEAR).min_by(|x, y| x.1.total_cmp(&y.1)).map(|x| *x.0));
    for (id, u, col, lit) in &st.shot.dots {
        let focus = st.sel == Some(*id);
        let hot = near.is_some_and(|n| n.0 == *id);
        let q = at(*u);
        if !r.shrink(3.0).contains(q) {
            continue;
        }
        p.circle_filled(q, if focus || hot { 3.0 } else { 1.8 }, with_alpha(*col, if *lit || focus || hot { a } else { 0.3 * a }));
        if focus {
            p.circle_stroke(q, 6.0, Stroke::new(1.2, with_alpha(*col, a)));
        }
    }
    // O que a tela mostra, quando não é o céu inteiro.
    let v = Rect::from_min_max(at(st.shot.view.min), at(st.shot.view.max)).intersect(r.shrink(3.0));
    if v.is_positive() && (v.width() < inner.width() - 4.0 || v.height() < inner.height() - 4.0) {
        p.rect(v, 4.0, with_alpha(STAR, 0.05 * a), Stroke::new(1.0, with_alpha(STAR, 0.7 * a)), egui::StrokeKind::Inside);
    }
    // O nome de quem está sob o mouse, dentro do próprio mapa.
    if let Some((id, u, ..)) = near {
        if let Some(who) = lib.resonator(id) {
            let g = p.layout_no_wrap(loc(&who.name).to_owned(), FontId::proportional(FS_LABEL), STAR);
            let q = at(u);
            let tag = Rect::from_center_size(pos2(q.x, q.y - 16.0), g.size() + vec2(12.0, 5.0));
            let bound = r.shrink(4.0);
            let mut d = Vec2::ZERO;
            if tag.top() < bound.top() {
                d.y = 32.0;
            }
            d.x = (bound.left() - tag.left()).max(0.0) - (tag.right() - bound.right()).max(0.0);
            let tag = tag.translate(d);
            p.rect_filled(tag, 6.0, with_alpha(lens::night(), 0.95 * a));
            p.galley(tag.center() - g.size() / 2.0, g, STAR);
        }
    }

    // --- Movimento ---
    if resp.hovered() {
        ctx.set_cursor_icon(if near.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Crosshair });
    }
    let u_of = |q: Pos2| ((q - inner.min) / inner.size()).to_pos2();
    if resp.double_clicked() {
        st.fit();
    } else if resp.clicked() {
        match near {
            Some(n) => {
                st.select(Some(n.0), t);
                st.fly = Some(n.0);
            }
            None => st.pan_to = resp.interact_pointer_pos().map(u_of),
        }
    } else if resp.dragged() && !st.in_galaxy() {
        st.pan_to = resp.interact_pointer_pos().map(u_of);
    }
    // Esconder: só aparece com o mouse no mapa.
    if hov > 0.01 {
        let b = Rect::from_center_size(r.right_top() + vec2(-15.0, 15.0), Vec2::splat(22.0));
        let x = ui.interact(b, egui::Id::unique("sky_minimap_hide"), Sense::click());
        let xh = ctx.animate_bool_with_time(x.id, x.hovered(), crate::motion::QUICK);
        ui.painter().circle_filled(b.center(), 11.0, with_alpha(mix(lens::night(), CONTROL, xh), hov * a));
        theme::paint_icon(ui.painter(), b.center(), theme::icon::X, 13.0, with_alpha(mix(MUTED, STAR, xh), hov * a));
        if action_tip(x, "Esconder o mini-mapa (volta em Opções do céu)", Some("N")).clicked() {
            st.map_on = false;
        }
    }
    Some(r)
}
