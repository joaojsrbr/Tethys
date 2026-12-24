//! Fundo vivo do Céu: a poeira em três profundidades, a Via Láctea com a aurora e a estrela
//! cadente que cai numa estrela de verdade.

use super::*;

/// Poeira com paralaxe e, com o Céu vivo, cintilação e umas poucas estrelas distantes com raios.
#[allow(clippy::too_many_arguments)]
pub(super) fn dust(ui: &egui::Ui, p: &egui::Painter, st: &SkyState, rect: Rect, c0: Pos2, zoom: f32, pan: Vec2, now: f32, reduced: bool) {
    // Poeira: três profundidades (paralaxe com a câmera). Com o Céu vivo, um terço dela cintila,
    // cada grão no seu ritmo, e umas poucas estrelas distantes brilham com raios em cruz.
    let alive = if reduced { 0.0 } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", Layer::Ambience as usize)), st.on(Layer::Ambience), 0.35) };
    let wrap = |q: Pos2| pos2(rect.left() + (q.x - rect.left()).rem_euclid(rect.width()), rect.top() + (q.y - rect.top()).rem_euclid(rect.height()));
    let mut rng = Rng::new(77);
    let mut dust = egui::Mesh::default();
    for k in 0..420 {
        let w = pos2(rect.left() + rng.next() * rect.width(), rect.top() + rng.next() * rect.height());
        let depth = 0.1 + 0.35 * rng.next();
        let q = wrap(c0 + (w - c0) * (1.0 + (zoom - 1.0) * depth) + pan * depth);
        let (size, base) = (0.5 + rng.next() * 1.1, 0.03 + 0.13 * rng.next());
        let tw = if k % 3 == 0 && alive > 0.0 { 1.0 - alive * 0.6 * (0.5 + 0.5 * (now * (0.5 + 1.8 * rng.next()) + k as f32 * 2.17).sin()) } else { 1.0 };
        dust.add_colored_rect(Rect::from_center_size(q, Vec2::splat(size)), with_alpha(STAR, base * tw));
    }
    p.add(dust);
    if alive > 0.01 {
        let mut rg = Rng::new(9031);
        for k in 0..14 {
            let w = pos2(rect.left() + rg.next() * rect.width(), rect.top() + rg.next() * rect.height());
            let q = wrap(c0 + (w - c0) * (1.0 + (zoom - 1.0) * 0.06) + pan * 0.06);
            let tint = [STAR, WEP, HOLE, SYN][k % 4];
            let breathe = 0.55 + 0.45 * (now * (0.35 + 0.4 * rg.next()) + k as f32 * 1.7).sin();
            let a = alive * breathe * (0.35 + 0.4 * rg.next());
            let l = 5.0 + 7.0 * rg.next();
            let col = with_alpha(mix(tint, STAR, 0.6), 0.5 * a);
            radial(p, q, Vec2::splat(l * 0.9), with_alpha(tint, 0.18 * a));
            p.line_segment([q - vec2(l, 0.0), q + vec2(l, 0.0)], Stroke::new(0.7, col));
            p.line_segment([q - vec2(0.0, l * 1.3), q + vec2(0.0, l * 1.3)], Stroke::new(0.7, col));
            p.circle_filled(q, 1.1, with_alpha(STAR, 0.9 * a));
        }
    }
}

/// Via Láctea (faixa diagonal de névoa, paralaxe leve) e a aurora, no peso `w_amb` do Céu vivo.
pub(super) fn milky_way(ui: &egui::Ui, p: &egui::Painter, rect: Rect, pan: Vec2, now: f32, reduced: bool, w_amb: f32) {
    // Céu vivo: Via Láctea (faixa diagonal de névoa, com paralaxe leve).
    if w_amb > 0.01 {
        let a0 = pos2(rect.left() - 80.0, rect.bottom() - rect.height() * 0.1);
        let a1 = pos2(rect.right() + 80.0, rect.top() + rect.height() * 0.15);
        let mut rg = Rng::new(404);
        for j in 0..30 {
            let t = j as f32 / 29.0;
            let q = a0.lerp(a1, t) + vec2(0.0, (rg.next() - 0.5) * 110.0) + pan * 0.2;
            radial(p, q, Vec2::splat(150.0 + 140.0 * rg.next()), with_alpha(mix(SYN, STAR, 0.4), 0.022 * w_amb));
        }
        aurora(p, rect, pan, if reduced { 0.0 } else { now }, w_amb);
        if !reduced {
            crate::motion::ambient(ui.ctx(), 40);
        }
    }
}

/// Devolve o lugar da etiqueta, para os outros rótulos darem espaço.
#[allow(clippy::too_many_arguments)]
pub(super) fn meteor(ui: &egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, t_now: f64, reduced: bool, w_amb: f32, stars: &[Star], screen: &[Pos2], idx_of: impl Fn(u32) -> Option<usize>) -> Option<Rect> {
    let mut tag = None;
    // Estrela cadente (Céu vivo): de tempos em tempos um meteoro cruza o céu e cai numa estrela
    // de verdade; ela acende e mostra quem é. Uma forma de topar com alguém que você não abre há
    // tempos. Só com o céu em repouso (nada selecionado).
    if w_amb > 0.9 && !reduced && (st.sel.is_none() || st.meteor.is_some()) {
        // No descanso é o aro que apresenta as pessoas, uma de cada vez.
        if st.meteor.is_none() && t_now > st.next_meteor && st.rest.is_none() {
            let mut rg = Rng::new((t_now * 1000.0) as u64);
            let cand: Vec<usize> = stars.iter().enumerate().filter(|(i, s)| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && rect.shrink(60.0).contains(screen[*i])).map(|(i, _)| i).collect();
            if !cand.is_empty() {
                let i = cand[((rg.next() * cand.len() as f32) as usize).min(cand.len() - 1)];
                let ang = -2.4 + rg.next() * 0.8;
                st.meteor = Some((t_now, pos2(ang.cos(), ang.sin()), stars[i].r.id));
            }
            st.next_meteor = t_now + 9.0 + 9.0 * Rng::new(t_now as u64 + 7).next() as f64;
        }
        if let Some((t0, dir, mid)) = st.meteor {
            let k = (t_now - t0) as f32;
            match idx_of(mid) {
                Some(i) if k < 4.2 => {
                    let to = screen[i];
                    let col = stars[i].color;
                    let from = to - dir.to_vec2() * -420.0;
                    let kt = (k / 0.9).min(1.0);
                    let kt = kt * kt;
                    if kt < 1.0 {
                        for j in 0..16 {
                            let t = (kt - j as f32 * 0.025).max(0.0);
                            let q = from.lerp(to, t);
                            p.circle_filled(q, 2.4 * (1.0 - j as f32 / 18.0), with_alpha(if j < 2 { STAR } else { col }, 0.85 * (1.0 - j as f32 / 16.0)));
                        }
                        radial(p, from.lerp(to, kt), Vec2::splat(30.0), with_alpha(col, 0.5));
                    } else {
                        let ka = ((k - 0.9) / 0.8).min(1.0);
                        p.circle_stroke(to, 6.0 + 60.0 * ease_out(ka), Stroke::new(1.5 * (1.0 - ka), with_alpha(mix(col, STAR, 0.5), 0.9 * (1.0 - ka))));
                        let la = ((k - 0.9) / 0.25).min(1.0) * (1.0 - ((k - 3.6) / 0.6).clamp(0.0, 1.0));
                        radial(p, to, Vec2::splat(46.0), with_alpha(col, 0.35 * la));
                        let txt = format!("estrela cadente · {}", loc(&stars[i].r.name));
                        let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(STAR, la));
                        let br = Rect::from_center_size(pos2(to.x, to.y + 26.0), g.size() + vec2(16.0, 8.0));
                        p.rect(br, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.85 * la), Stroke::new(1.0, with_alpha(col, 0.6 * la)), egui::StrokeKind::Inside);
                        p.galley(br.min + vec2(8.0, 4.0), g, STAR);
                        tag = Some(br);
                    }
                    ui.ctx().request_repaint();
                }
                _ => st.meteor = None,
            }
        }
    }
    tag
}
