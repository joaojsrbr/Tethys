//! Passagens entre o Céu e a ficha: a convocação (o duplo clique abre a ficha com cometa, impacto
//! e o retrato nascendo da estrela) e a volta (o caminho inverso, até a estrela devolver a luz).

use super::*;

/// Convocação ao abrir a ficha (`st.warp`): mexe na câmera e, no fim, abre a ficha.
#[allow(clippy::too_many_arguments)]
pub(super) fn summon(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, p: &egui::Painter, rect: Rect, t_now: f64, idx_of: impl Fn(u32) -> Option<usize>, shown: &[(Pos2, f32)], stars: &[Star], screen: &[Pos2], c0: Pos2, pan: Vec2, zoom: f32, rad_of: impl Fn(usize) -> f32) {
    // --- Abertura da ficha (duplo clique ou "Abrir ficha"): convocação ---
    // 0–0,30: um cometa na cor do elemento cai na estrela; 0,30: impacto (anéis e clarão);
    // 0,32–0,62: o retrato do Resonator nasce da estrela (cresce com um leve passo além do
    // tamanho final), cercado por órbitas com satélites e raios que giram; o nome, o elemento e as
    // estrelas de raridade sobem embaixo; 0,5–1: a câmera mergulha, as estrelas viram riscos e a
    // noite fecha atrás do retrato; no fim, o próprio retrato voa até o hero da ficha.
    const WARP: f32 = 1.3;
    if let Some((wid, t0)) = st.warp {
        let k = ((t_now - t0) as f32 / WARP).clamp(0.0, 1.0);
        match idx_of(wid) {
            Some(i) => {
                let pos = shown[i].0;
                let col = stars[i].color;
                let hot = mix(col, STAR, 0.55);
                // Câmera: centra na estrela; depois do impacto, mergulha.
                st.zoom_t = if k < 0.5 { st.zoom_t.max(2.2) } else { 6.5 };
                // Mira onde a estrela está agora (com órbitas ela não está no lugar do arranjo).
                let w_now = c0 + (screen[i] - c0 - pan) / zoom;
                st.pan_t = -(w_now - c0) * st.zoom_t;
                st.follow = None;
                // Cometa.
                if k < 0.32 {
                    let kc = (k / 0.30).min(1.0);
                    let kc = kc * kc; // acelera ao cair
                    let from = pos + vec2(-rect.width() * 0.28, -rect.height() * 0.42);
                    let along = |t: f32| {
                        let d = pos - from;
                        let n = vec2(-d.y, d.x).normalized();
                        from + d * t + n * (PI * t).sin() * 46.0
                    };
                    for j in (0..18).rev() {
                        let t = (kc - j as f32 * 0.028).max(0.0);
                        let a = (1.0 - j as f32 / 18.0) * 0.8;
                        p.circle_filled(along(t), 3.2 * (1.0 - j as f32 / 22.0), with_alpha(if j < 3 { hot } else { col }, a));
                    }
                    let head = along(kc);
                    radial(p, head, Vec2::splat(46.0), with_alpha(col, 0.55));
                    p.circle_filled(head, 3.4, STAR);
                }
                // Impacto.
                if (0.29..0.75).contains(&k) {
                    let ki = (k - 0.29) / 0.46;
                    p.circle_stroke(pos, 10.0 + 220.0 * ease_out(ki), Stroke::new(2.4 * (1.0 - ki), with_alpha(hot, 0.85 * (1.0 - ki))));
                    p.circle_stroke(pos, 6.0 + 120.0 * ease_out(ki), Stroke::new(1.0, with_alpha(col, 0.6 * (1.0 - ki))));
                    radial(p, pos, Vec2::splat(60.0 + 200.0 * ki), with_alpha(col, 0.5 * (1.0 - ki)));
                }
                // Mergulho: riscos de velocidade saindo da estrela.
                if k > 0.5 {
                    let e = ((k - 0.5) / 0.5).powi(2);
                    let mut rng = Rng::new(wid as u64 * 13 + 1);
                    let mut streaks = vec![];
                    for _ in 0..72 {
                        let a = rng.next() * TAU;
                        let d0 = (18.0 + rng.next() * 380.0) * (1.0 + 3.2 * e);
                        let len = 12.0 + 300.0 * e * (0.4 + rng.next());
                        let dir = vec2(a.cos(), a.sin());
                        let c = if rng.next() < 0.3 { col } else { STAR };
                        streaks.push(egui::Shape::line_segment([pos + dir * d0, pos + dir * (d0 + len)], Stroke::new(0.6 + 1.2 * e, with_alpha(c, 0.55 * (1.0 - (e - 0.6).max(0.0) / 0.4)))));
                    }
                    p.extend(streaks);
                }
                // A noite fecha atrás do retrato (a ficha abre sobre ela).
                if k > 0.62 {
                    let v = ((k - 0.62) / 0.38).clamp(0.0, 1.0);
                    p.rect_filled(rect, 0.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.92 * v * v));
                    radial(p, pos, Vec2::splat(180.0), with_alpha(col, 0.35 * v));
                }
                // Convocação: o retrato nasce da estrela.
                let ks = ((k - 0.32) / 0.30).clamp(0.0, 1.0);
                let size = 112.0 * back_out(ks);
                if ks > 0.0 {
                    let spin = (t_now - t0) as f32;
                    // Raios girando devagar, mais fortes na chegada.
                    let ray_a = 0.30 * (1.0 - (ks - 1.0).abs()).max(0.4) * (1.0 - ((k - 0.85) / 0.15).clamp(0.0, 1.0));
                    let rays: Vec<egui::Shape> = (0..14)
                        .map(|j| {
                            let a = j as f32 / 14.0 * TAU + spin * 0.35;
                            let d = vec2(a.cos(), a.sin());
                            let l = if j % 2 == 0 { 150.0 } else { 96.0 };
                            egui::Shape::line_segment([pos + d * (size * 0.6), pos + d * (size * 0.6 + l * ks)], Stroke::new(1.0, with_alpha(if j % 2 == 0 { hot } else { col }, ray_a)))
                        })
                        .collect();
                    p.extend(rays);
                    radial(p, pos, Vec2::splat(size * 2.4), with_alpha(col, 0.45 * ks));
                    // Três órbitas com um satélite cada, em velocidades e sentidos diferentes.
                    for (j, (rr, sp)) in [(0.70, 1.4), (0.86, -0.9), (1.04, 0.6)].into_iter().enumerate() {
                        let orb = size * rr;
                        p.circle_stroke(pos, orb, Stroke::new(1.0, with_alpha(col, (0.55 - 0.13 * j as f32) * ks)));
                        let a = spin * sp + j as f32 * 2.1;
                        let sat = pos + vec2(a.cos(), a.sin()) * orb;
                        radial(p, sat, Vec2::splat(18.0), with_alpha(hot, 0.6 * ks));
                        p.circle_filled(sat, 2.4, with_alpha(STAR, ks));
                    }
                    let ar = Rect::from_center_size(pos, Vec2::splat(size.max(2.0)));
                    p.circle_filled(pos, size * 0.5 + 3.0, theme::hex_color("#05070E").unwrap_or(BASE));
                    avatar(ui, cx.store, ar, stars[i].r.icon.as_deref(), col);
                    // Brilho que passa pelo retrato logo depois de nascer.
                    if (0.0..1.0).contains(&((k - 0.5) / 0.14)) {
                        let kb = (k - 0.5) / 0.14;
                        p.circle_stroke(pos, size * 0.5 + 2.0 + 10.0 * kb, Stroke::new(2.0 * (1.0 - kb), with_alpha(STAR, 0.8 * (1.0 - kb))));
                    }
                    // Nome, elemento e raridade sobem embaixo.
                    let kn = ((k - 0.48) / 0.22).clamp(0.0, 1.0);
                    if kn > 0.0 {
                        let e = ease_out(kn);
                        let y = pos.y + size * 0.62 + 18.0 + (1.0 - e) * 14.0;
                        p.text(pos2(pos.x, y), Align2::CENTER_TOP, loc(&stars[i].r.name).to_uppercase(), FontId::new(FS_READOUT, theme::strong()), with_alpha(STAR, e));
                        let el = element(lib, stars[i].r.element_id).map(|x| loc(&x.name)).unwrap_or("");
                        let sub = format!("{el}  {}", "★".repeat(stars[i].r.rarity as usize));
                        p.text(pos2(pos.x, y + 30.0), Align2::CENTER_TOP, sub, FontId::proportional(FS_LABEL + 1.0), with_alpha(mix(col, STAR, 0.3), e * 0.9));
                    }
                }
                ui.ctx().request_repaint();
                if k >= 1.0 {
                    st.warp = None;
                    st.opened = Some(wid);
                    // O retrato convocado é o que voa para o hero da ficha.
                    let (from, r) = if size > 4.0 { (Rect::from_center_size(pos, Vec2::splat(size)), size * 0.5) } else { (Rect::from_center_size(pos, Vec2::splat(rad_of(i).max(14.0) * 2.0)), rad_of(i).max(14.0)) };
                    crate::motion::launch(ui.ctx(), from, r);
                    cx.actions.push(Action::Go(View::Resonator(wid)));
                }
            }
            None => st.warp = None,
        }
    }
}

/// Volta da ficha (`st.ret`): a câmera recua do mergulho e o retrato encolhe de volta na estrela.
#[allow(clippy::too_many_arguments)]
pub(super) fn homecoming(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SkyState, p: &egui::Painter, rect: Rect, t_now: f64, idx_of: impl Fn(u32) -> Option<usize>, shown: &[(Pos2, f32)], stars: &[Star], screen: &[Pos2], c0: Pos2, pan: Vec2, zoom: f32) {
    // --- Volta da ficha: o caminho inverso da convocação ---
    // A câmera começa no mergulho (colada na estrela) e recua até onde estava; o retrato chega
    // grande, cercado pelas órbitas, e encolhe girando de volta para dentro da estrela; a noite
    // abre; no fim a estrela devolve a luz: onda de choque e faíscas na cor do elemento.
    const RET: f32 = 1.15;
    if let Some((rid, mut t0, init)) = st.ret {
        // Quadro que demorou (o primeiro de volta costuma ser o mais pesado): o relógio da volta
        // anda só um quadro, para a animação não pular o começo.
        let late = ui.input(|i| i.unstable_dt) as f64 - 1.0 / 60.0;
        if init && late > 0.05 {
            t0 += late;
            st.ret = Some((rid, t0, init));
        }
        let k = ((t_now - t0) as f32 / RET).clamp(0.0, 1.0);
        match idx_of(rid) {
            Some(i) => {
                if !init {
                    // Sem convocação antes (ficha aberta por outro caminho), a câmera volta para
                    // onde o céu estava.
                    let (z, pan_back) = st.pre_cam.take().unwrap_or((st.zoom_t, st.pan_t));
                    st.zoom = 6.5;
                    // Onde a estrela está de fato (órbitas, lente do buraco negro), não o arranjo.
                    let w_now = c0 + (screen[i] - c0 - pan) / zoom;
                    st.pan = -(w_now - c0) * 6.5;
                    st.follow = None;
                    st.zoom_t = z;
                    st.pan_t = pan_back;
                    st.ret = Some((rid, t0, true));
                }
                let pos = shown[i].0;
                let col = stars[i].color;
                let hot = mix(col, STAR, 0.55);
                let spin = (t_now - t0) as f32;
                // Noite abrindo.
                let veil = 1.0 - smooth(k / 0.5);
                if veil > 0.0 {
                    p.rect_filled(rect, 0.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.9 * veil));
                }
                // Retrato encolhendo de volta (acelera no fim) com as órbitas fechando.
                let ks = (k / 0.55).clamp(0.0, 1.0);
                let size = 112.0 * (1.0 - ks * ks * ks);
                if size > 2.0 {
                    radial(p, pos, Vec2::splat(size * 2.2), with_alpha(col, 0.4 * (1.0 - ks)));
                    for (j, (rr, sp)) in [(0.70, 3.2), (0.86, -2.4), (1.04, 1.6)].into_iter().enumerate() {
                        let orb = size * rr * (1.0 - 0.3 * ks);
                        p.circle_stroke(pos, orb, Stroke::new(1.0, with_alpha(col, (0.5 - 0.12 * j as f32) * (1.0 - ks))));
                        let a = spin * sp * (1.0 + 2.0 * ks) + j as f32 * 2.1;
                        p.circle_filled(pos + vec2(a.cos(), a.sin()) * orb, 2.2, with_alpha(STAR, 1.0 - ks));
                    }
                    p.circle_filled(pos, size * 0.5 + 3.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 1.0 - ks * 0.5));
                    avatar(ui, cx.store, Rect::from_center_size(pos, Vec2::splat(size)), stars[i].r.icon.as_deref(), col);
                    let kn = 1.0 - (k / 0.3).min(1.0);
                    if kn > 0.0 {
                        p.text(pos2(pos.x, pos.y + size * 0.62 + 18.0 - (1.0 - kn) * 12.0), Align2::CENTER_TOP, loc(&stars[i].r.name).to_uppercase(), FontId::new(FS_READOUT, theme::strong()), with_alpha(STAR, kn));
                    }
                }
                // A estrela devolve a luz.
                if k > 0.5 {
                    let kr = (k - 0.5) / 0.5;
                    p.circle_stroke(pos, 8.0 + 180.0 * ease_out(kr), Stroke::new(2.0 * (1.0 - kr), with_alpha(hot, 0.8 * (1.0 - kr))));
                    radial(p, pos, Vec2::splat(40.0 + 90.0 * (1.0 - kr)), with_alpha(col, 0.55 * (1.0 - kr)));
                    let mut rng = Rng::new(rid as u64 * 7 + 3);
                    for _ in 0..14 {
                        let a = rng.next() * TAU;
                        let d = (24.0 + 70.0 * rng.next()) * ease_out(kr);
                        p.circle_filled(pos + vec2(a.cos(), a.sin()) * d, 1.6 * (1.0 - kr) + 0.4, with_alpha(if rng.next() < 0.5 { hot } else { col }, 1.0 - kr));
                    }
                }
                ui.ctx().request_repaint();
                if k >= 1.0 {
                    st.ret = None;
                    st.ripple = Some((rid, t_now));
                }
            }
            None => st.ret = None,
        }
    }
}
