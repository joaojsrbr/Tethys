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

/// Um grão do disco: fase da queda (0–1), ângulo de partida e brilho.
pub(super) struct Grain {
    pub phase: f32,
    pub ang: f32,
    pub lum: f32,
}

/// Grãos do disco de poeira, sorteados uma vez só.
pub(super) fn grains() -> &'static [Grain] {
    static G: std::sync::OnceLock<Vec<Grain>> = std::sync::OnceLock::new();
    G.get_or_init(|| {
        let mut r = Rng::new(0x5EA);
        (0..900).map(|_| Grain { phase: r.next(), ang: r.next() * TAU, lum: r.next() }).collect()
    })
}

/// Onde o grão está na queda `u` (0 = borda do disco, 1 = horizonte): raio em horizontes e giro
/// acumulado desde a borda. O giro depende só da queda, e não do relógio: a velocidade cresce
/// perto do horizonte e nunca dispara com o app aberto por horas.
fn grain_fall(u: f32) -> (f32, f32) {
    (1.12 + 1.55 * (1.0 - u).powf(1.4), 9.0 * u + 9.0 * u * u * u)
}

/// Buraco negro: horizonte preto, um anel fino de luz e um disco de poeira que cai em espiral,
/// passando por trás e pela frente dele. O lado que vem na nossa direção brilha mais (Doppler).
/// Com `target`, um anel pulsando avisa que dá para soltar a estrela ali.
pub(super) fn paint_black_hole(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool) {
    hole_halo(p, c, hr, a);
    hole_disc(p, c, hr, a, t, target);
}

/// Cor do horizonte.
pub(super) fn void() -> Color32 {
    theme::hex_color("#020308").unwrap_or(Color32::BLACK)
}

/// O escuro e a luz fraca em volta do buraco negro. No Céu, vai atrás das constelações.
pub(super) fn hole_halo(p: &egui::Painter, c: Pos2, hr: f32, a: f32) {
    if a > 0.0 {
        radial(p, c, Vec2::splat(hr * 7.0), with_alpha(void(), 0.55 * a));
        radial(p, c, Vec2::splat(hr * 5.0), with_alpha(HOLE, 0.16 * a));
    }
}

/// O horizonte e o disco. No Céu, vai na frente dos emblemas: por cima dele, o preto virava cinza.
pub(super) fn hole_disc(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool) {
    if a <= 0.0 {
        return;
    }
    let rim = mix(HOLE, STAR, 0.7);
    // Mais grãos quanto maior o buraco: a densidade na tela fica parecida.
    let n = ((hr * 26.0) as usize).clamp(200, grains().len());
    let size = (hr / 26.0).clamp(0.55, 1.0);
    let (mut back, mut front) = (Vec::with_capacity(n / 2), Vec::with_capacity(n / 2));
    for g in &grains()[..n] {
        let u = (g.phase + t * 0.035).fract();
        let (r, turn) = grain_fall(u);
        let (s, co) = (g.ang + turn).sin_cos();
        // Nasce aos poucos na borda e some ao tocar o horizonte.
        let al = (u * 5.0).min(1.0) * ((1.0 - u) * 25.0).min(1.0) * (0.3 + 0.7 * g.lum) * (1.0 - 0.3 * co);
        let q = c + vec2(co * r * 1.5, s * r * 0.5) * hr;
        let dot = egui::Shape::circle_filled(q, (0.55 + 0.6 * g.lum) * size.max(0.7), with_alpha(mix(HOLE, STAR, 0.45 * u * u), (al * a).clamp(0.0, 1.0)));
        if s > 0.0 { front.push(dot) } else { back.push(dot) }
    }
    p.extend(back);
    p.circle_filled(c, hr, with_alpha(void(), a));
    p.circle_stroke(c, hr * 1.05, Stroke::new((hr * 0.045).clamp(1.0, 1.8), with_alpha(rim, 0.95 * a)));
    p.extend(front);
    if target {
        let ph = (t * 3.0).sin() * 0.5 + 0.5;
        p.circle_stroke(c, hr * (4.0 + 0.4 * ph), Stroke::new(1.2, with_alpha(HOLE, (0.35 + 0.35 * ph) * a)));
    }
}

/// O fio de poeira entre a estrela na mão e o mouse: os grãos correm para ela, e o fio fica mais
/// ralo quanto mais a constelação resiste.
pub(super) fn hold_thread(p: &egui::Painter, star: Pos2, hand: Pos2, col: Color32, t: f32) {
    let d = hand - star;
    let len = d.length();
    if len < 14.0 {
        return;
    }
    let side = d.rot90() / len;
    let n = (len / 7.0).clamp(4.0, 60.0) as usize;
    let grains = (0..n).map(|i| {
        let u = (i as f32 / n as f32 + 1.0 - (t * 0.7).fract() / n as f32).fract();
        let bow = (u * PI).sin();
        let q = star + d * u + side * ((i as f32 * 2.4 + t * 5.0).sin() * 2.4 * bow);
        egui::Shape::circle_filled(q, 0.8 + 0.5 * bow, with_alpha(mix(col, STAR, 0.35), 0.25 + 0.6 * bow))
    });
    p.extend(grains.collect::<Vec<_>>());
}

/// Raio do horizonte do buraco negro do centro (com zoom 1×), em volta do qual o Céu inteiro gira.
/// O disco cabe na zona proibida das órbitas (64 × 34 pontos): nenhuma estrela passa por cima dele.
pub(super) const CORE_R: f32 = 16.0;

/// Até quantos raios do centro soltar uma estrela conta como jogar no buraco negro.
pub(super) const HOLE_REACH: f32 = 3.4;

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

/// Tem mais texto rolando para cima ou para baixo: a borda se desfaz na cor do fundo, sem corte seco.
pub(super) fn soft_edges<R>(p: &egui::Painter, out: &egui::scroll_area::ScrollAreaOutput<R>, fill: Color32) {
    let (r, off) = (out.inner_rect, out.state.clamped_offset().y);
    let left = out.content_size.y - r.height() - off;
    let h = 22.0_f32.min(r.height() / 3.0);
    let side = |edge: f32, inner: f32, more: f32| {
        let k = (more / h).clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let mut m = egui::Mesh::default();
        for (y, c) in [(edge, with_alpha(fill, k)), (inner, with_alpha(fill, 0.0))] {
            m.colored_vertex(pos2(r.left(), y), c);
            m.colored_vertex(pos2(r.right(), y), c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        p.add(m);
    };
    side(r.top(), r.top() + h, off);
    side(r.bottom(), r.bottom() - h, left);
}

/// Vidro dos controles flutuantes.
pub(super) fn glass() -> egui::Frame {
    egui::Frame::new()
        .fill(with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.82))
        .stroke(Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7)))
        .corner_radius(12)
        .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(110) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disco_cabe_na_zona_livre_e_acelera_para_dentro() {
        let (r, _) = grain_fall(0.0);
        assert!(r * 1.5 * CORE_R <= 65.0 && r * 0.5 * CORE_R <= 34.0, "disco invade as órbitas: {r}");
        let turn = |u: f32| grain_fall(u + 0.01).1 - grain_fall(u).1;
        let mut last = (f32::MAX, 0.0);
        for k in 0..99 {
            let u = k as f32 / 100.0;
            let now = (grain_fall(u).0, turn(u));
            assert!(now.0 < last.0 && now.1 > last.1, "cai e acelera em u = {u}");
            last = now;
        }
        assert!(grain_fall(1.0).0 > 1.0, "some antes de entrar no horizonte");
    }
}
