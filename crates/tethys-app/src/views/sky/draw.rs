//! Matemática de desenho do Céu: curvas de easing, arcos entre estrelas, o buraco negro e o vidro
//! dos painéis flutuantes.

use super::*;

pub(super) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Linha em degradê: opacidade `a0` → `a1` e espessura `w` → 45% ao longo do caminho; `halo`
/// acende um brilho largo só no primeiro terço (perto da estrela em foco).
pub(super) fn grad_line(p: &egui::Painter, pts: &[Pos2], w: f32, c: Color32, a0: f32, a1: f32, halo: bool) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut shapes = Vec::with_capacity(n * 2);
    for j in 0..n - 1 {
        let t = j as f32 / (n - 1) as f32;
        let a = egui::lerp(a0..=a1, smooth(t));
        if halo && t < 0.4 {
            let h = (1.0 - t / 0.4) * 0.10;
            shapes.push(egui::Shape::line_segment([pts[j], pts[j + 1]], Stroke::new(w * 4.0, with_alpha(c, h))));
        }
        shapes.push(egui::Shape::line_segment([pts[j], pts[j + 1]], Stroke::new(w * egui::lerp(1.0..=0.45, t), with_alpha(c, a))));
    }
    p.extend(shapes);
}

/// Buraco negro visto quase de lado: halo escuro, disco de acreção em elipse (metade de trás,
/// horizonte negro por cima, metade da frente), anel de fótons e, com `target`, um anel pulsando
/// avisando que dá para soltar a estrela ali. O lado que vem na nossa direção brilha mais
/// (Doppler) e o disco tem estrias que giram com `t`.
pub(super) fn paint_black_hole(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool) {
    paint_hole_tinted(p, c, hr, a, t, target, HOLE);
}

pub(super) fn paint_hole_tinted(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool, tint: Color32) {
    let void = theme::hex_color("#020306").unwrap_or(Color32::BLACK);
    radial(p, c, Vec2::splat(hr * 9.0), with_alpha(void, 0.55 * a));
    radial(p, c, Vec2::splat(hr * 6.0), with_alpha(tint, 0.05 * a));
    let hot = mix(tint, STAR, 0.65);
    let disk = |front: bool| {
        let mut m = egui::Mesh::default();
        let rings = [(hr * 1.25, 0.95), (hr * 2.0, 0.45), (hr * 3.6, 0.0)];
        let n = 48;
        for j in 0..=n {
            // Metade de trás: ângulos de π a 2π (em cima na tela); da frente: 0 a π.
            let th = if front { 0.0 } else { PI } + j as f32 / n as f32 * PI;
            let dop = 0.55 + 0.45 * (-th.cos());
            let streak = 0.72 + 0.28 * (5.0 * th - 1.6 * t).sin();
            for (k, (r, al)) in rings.iter().enumerate() {
                let q = c + vec2(th.cos() * r, th.sin() * r * 0.42);
                let col = if k == 0 { hot } else { tint };
                m.colored_vertex(q, with_alpha(col, (al * dop * streak * a).clamp(0.0, 1.0)));
            }
        }
        for j in 0..n as u32 {
            for k in 0..2u32 {
                let (v0, v1) = (j * 3 + k, (j + 1) * 3 + k);
                m.add_triangle(v0, v1, v0 + 1);
                m.add_triangle(v1, v1 + 1, v0 + 1);
            }
        }
        p.add(m);
    };
    disk(false);
    // Imagem do disco dobrada por cima do horizonte (a luz de trás contorna o buraco).
    p.add(egui::Shape::line(
        (0..=24).map(|j| { let th = PI + j as f32 / 24.0 * PI; c + vec2(th.cos() * hr * 1.18, th.sin() * hr * 1.18) }).collect(),
        Stroke::new(2.2, with_alpha(hot, 0.55 * a)),
    ));
    p.circle_filled(c, hr, with_alpha(void, a));
    disk(true);
    p.circle_stroke(c, hr * 1.04, Stroke::new(1.0, with_alpha(hot, 0.7 * a)));
    if target {
        let ph = (t * 3.0).sin() * 0.5 + 0.5;
        p.circle_stroke(c, hr * (4.0 + 0.4 * ph), Stroke::new(1.2, with_alpha(tint, (0.35 + 0.35 * ph) * a)));
    }
}

/// Singularidade central: o buraco negro supermassivo em volta do qual o Céu inteiro gira.
/// Tudo em vetor, sem arquivo de terceiros. De fora para dentro: vazio escuro que "come" o fundo;
/// dois braços de matéria caindo em espiral logarítmica (partículas que esquentam do azul-petróleo
/// ao branco conforme se aproximam e somem no horizonte); anel de Einstein tênue com leve
/// cintilação; o disco de acreção inclinado (mesmo desenho do buraco de engolir, em tom frio) e
/// dois jatos polares bem fracos, pulsando devagar.
pub(super) fn core_singularity(p: &egui::Painter, c: Pos2, a: f32, t: f32) {
    let teal = CONSTELLATION[1];
    let pale = mix(teal, STAR, 0.6);
    let void = theme::hex_color("#010204").unwrap_or(Color32::BLACK);
    radial(p, c, Vec2::splat(150.0), with_alpha(void, 0.7 * a));
    radial(p, c, Vec2::splat(90.0), with_alpha(teal, 0.05 * a));
    // Braços de matéria em queda (espiral logarítmica r = r0·(ri/r0)^u), contínuos e girando
    // devagar; cada braço esquenta do azul-petróleo ao branco perto do horizonte e leva alguns
    // grãos brilhantes descendo por ele (o fluxo nunca para).
    let r_out = 74.0f32;
    let r_in = 18.0f32;
    let at = |arm: usize, u: f32| {
        let r = r_out * (r_in / r_out).powf(u);
        let th = arm as f32 * PI + u * 2.6 * PI - t * 0.2;
        c + vec2(th.cos() * r, th.sin() * r * 0.5)
    };
    for arm in 0..2 {
        let n = 64;
        for j in 0..n {
            let (u0, u1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
            let fade = (u0 * 3.0).min(1.0) * 0.32;
            p.line_segment([at(arm, u0), at(arm, u1)], Stroke::new(0.6 + 1.2 * u0, with_alpha(mix(teal, STAR, u0 * u0), fade * a)));
        }
        for k in 0..5 {
            let u = (k as f32 / 5.0 + t * 0.05).fract();
            let al = (u * 4.0).min(1.0) * (1.0 - ((u - 0.85) / 0.15).clamp(0.0, 1.0));
            p.circle_filled(at(arm, u), 1.0 + 0.8 * u, with_alpha(mix(teal, STAR, u), 0.8 * al * a));
        }
    }
    // Anel de Einstein: luz das estrelas de trás dobrada em volta do horizonte.
    let shimmer = 0.5 + 0.5 * (t * 1.3).sin();
    p.circle_stroke(c, 24.0, Stroke::new(0.7, with_alpha(pale, (0.14 + 0.1 * shimmer) * a)));
    paint_hole_tinted(p, c, 11.0, a, t, false, teal);
}

/// Ease-out com um leve passo além do fim (o retrato "chega" com peso).
pub(super) fn back_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.4;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ponto de uma curva quadrática de `a` a `b`, curvada para o lado por `bend`.
pub(super) fn arc_at(a: Pos2, b: Pos2, bend: f32, t: f32) -> Pos2 {
    let d = b - a;
    let c = a.lerp(b, 0.5) + vec2(-d.y, d.x) * bend;
    let u = 1.0 - t;
    pos2(u * u * a.x + 2.0 * u * t * c.x + t * t * b.x, u * u * a.y + 2.0 * u * t * c.y + t * t * b.y)
}

pub(super) fn arc_pts(a: Pos2, b: Pos2, bend: f32, upto: f32) -> Vec<Pos2> {
    let n = 28;
    (0..=n).map(|i| arc_at(a, b, bend, i as f32 / n as f32 * upto)).collect()
}

/// Curvatura de um par: sempre do mesmo lado, seja qual for a ordem dos pontos.
pub(super) fn pair_bend(a: u32, b: u32) -> f32 {
    let s = if (a.min(b) + a.max(b)).is_multiple_of(2) { 0.13 } else { -0.13 };
    if a < b { s } else { -s }
}

/// Vidro dos controles flutuantes.
pub(super) fn glass() -> egui::Frame {
    egui::Frame::new()
        .fill(with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.82))
        .stroke(Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7)))
        .corner_radius(12)
        .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(110) })
}
