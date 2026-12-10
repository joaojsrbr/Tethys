//! Fundos do app (escolhidos em Configurações).
//!
//! - **Cimática de ressonância**: a figura de Chladni que o som desenha na areia. Cada página tem a
//!   sua: a frequência da placa vem do id da tela (Resonator, arma, Echo, lista). Ao abrir a página
//!   os grãos se espalham e assentam nas linhas nodais; depois o quadro fica parado (sem custo).
//!
//! Nada aqui é dado do jogo; é ambiente. Respeita "Reduzir movimento".

use crate::theme::*;
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    Plain,
    Cymatics,
    #[default]
    Meridian,
    /// Fundos que saíram; ficam só para ler preferências antigas (viram Cimática).
    Sea,
    Clock,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Meridian, Mode::Cymatics, Mode::Plain];
    pub fn name(self) -> &'static str {
        match self {
            Mode::Plain => "Liso",
            Mode::Meridian => "Meridiano",
            Mode::Cymatics | Mode::Sea | Mode::Clock => "Cimática de ressonância",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Mode::Plain => "Fundo escuro, sem nada atrás do conteúdo.",
            Mode::Meridian => "Grade de coordenadas quase invisível e um meridiano celeste. A cada 10 s uma varredura de calibração passa pelo arco. Perto do cursor aparecem as marcas, losangos e coordenadas.",
            Mode::Cymatics | Mode::Sea | Mode::Clock => "A figura que a frequência da página desenha na areia. Cada Resonator, arma e Echo tem a sua.",
        }
    }
}

/// Tom do Meridiano: Modulação (aço frio, puxa a cor do elemento da página) ou Lamento (cinza
/// rosado com acento carmim, fixo).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tone {
    #[default]
    Modulation,
    Lament,
}

impl Tone {
    pub const ALL: [Tone; 2] = [Tone::Modulation, Tone::Lament];
    pub fn name(self) -> &'static str {
        match self {
            Tone::Modulation => "Modulação",
            Tone::Lament => "Lamento",
        }
    }
    /// (estrutura, acento). A estrutura desenha grade e arco; o acento só aparece na varredura e
    /// no holofote do cursor.
    pub fn colors(self, tint: Color32) -> (Color32, Color32) {
        match self {
            Tone::Modulation => (Color32::from_rgb(0xB8, 0xC6, 0xD8), mix(Color32::from_rgb(0x9C, 0xC8, 0xF0), tint, 0.40)),
            Tone::Lament => (Color32::from_rgb(0xD2, 0xA6, 0xA4), Color32::from_rgb(0xE5, 0x48, 0x4D)),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BgSettings {
    pub mode: Mode,
    /// 0.3 a 1.0
    pub intensity: f32,
    /// Mapa do céu (Resonators como estrelas) no Início.
    pub sky_home: bool,
    /// Tom do Meridiano.
    pub tone: Tone,
}

impl Default for BgSettings {
    fn default() -> Self {
        Self { mode: Mode::Meridian, intensity: 0.8, sky_home: true, tone: Tone::Modulation }
    }
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
        Self(if s == 0 { 1 } else { s })
    }
    /// 0..1
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Brilho radial suave (centro colorido, borda transparente).
pub fn radial(p: &Painter, c: Pos2, r: Vec2, color: Color32) {
    if color.a() == 0 || r.x <= 0.0 || r.y <= 0.0 {
        return;
    }
    let mut m = Mesh::default();
    m.colored_vertex(c, color);
    let n = 40;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos() * r.x, a.sin() * r.y), Color32::TRANSPARENT);
    }
    for i in 1..=n as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(m);
}

// ---------------------------------------------------------------------------
// Cimática (figuras de Chladni)
// ---------------------------------------------------------------------------

/// f(x, y) da placa quadrada e o gradiente. Linhas nodais: f = 0.
fn chladni(n: f32, m: f32, x: f32, y: f32) -> (f32, f32, f32) {
    let (a, b) = (n * PI, m * PI);
    let f = (a * x).cos() * (b * y).cos() - (b * x).cos() * (a * y).cos();
    let fx = -a * (a * x).sin() * (b * y).cos() + b * (b * x).sin() * (a * y).cos();
    let fy = -b * (a * x).cos() * (b * y).sin() + a * (b * x).cos() * (a * y).sin();
    (f, fx, fy)
}

/// Modo da placa (n, m) pela semente da página.
pub fn plate(seed: u64) -> (f32, f32) {
    let s = seed ^ (seed >> 7);
    let n = 2 + (s % 5) as u32;
    let m = n + 1 + ((s / 5) % 4) as u32;
    (n as f32, m as f32)
}

pub struct Grain {
    from: Pos2,
    to: Pos2,
    delay: f32,
    a: f32,
}

/// Grãos assentados nas linhas nodais (método de Newton a partir de pontos aleatórios).
pub fn grains(seed: u64, count: usize) -> Vec<Grain> {
    let (n, m) = plate(seed);
    let mut rng = Rng::new(seed.wrapping_add(17));
    let mut out = Vec::with_capacity(count);
    let mut tries = 0;
    while out.len() < count && tries < count * 5 {
        tries += 1;
        let (mut x, mut y) = (rng.next(), rng.next());
        let from = pos2(x, y);
        for _ in 0..10 {
            let (f, fx, fy) = chladni(n, m, x, y);
            let g2 = fx * fx + fy * fy;
            if g2 < 1e-6 {
                break;
            }
            let (mut dx, mut dy) = (f * fx / g2, f * fy / g2);
            let len = (dx * dx + dy * dy).sqrt();
            if len > 0.03 {
                dx *= 0.03 / len;
                dy *= 0.03 / len;
            }
            x -= dx;
            y -= dy;
        }
        let (f, fx, fy) = chladni(n, m, x, y);
        let g = (fx * fx + fy * fy).sqrt().max(1e-3);
        if (f / g).abs() > 0.0025 || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            continue;
        }
        // Areia: espalha um pouco para os dois lados da linha.
        let j = (rng.next() - 0.5) * 0.0055;
        out.push(Grain { from, to: pos2(x + j * fx / g, y + j * fy / g), delay: rng.next() * 0.7, a: 0.4 + 0.6 * rng.next() });
    }
    out
}

/// Desenha os grãos; `t` em segundos desde que a página abriu (>= 1.8 = assentados).
pub fn paint_cymatics(p: &Painter, rect: Rect, grains: &[Grain], t: f32, color: Color32, alpha: f32, size: f32) {
    let side = rect.width().max(rect.height()) * 1.04;
    let c = rect.center();
    let mut mesh = Mesh::default();
    for (i, g) in grains.iter().enumerate() {
        let k = ease_out_cubic((t - g.delay) / 0.95);
        let mut q = g.from.lerp(g.to, k);
        if k < 1.0 {
            // Vibração da placa enquanto a areia corre.
            let w = (1.0 - k) * 0.006;
            q += vec2((t * 37.0 + i as f32).sin() * w, (t * 41.0 + i as f32 * 1.7).cos() * w);
        }
        let pos = c + (q - pos2(0.5, 0.5)) * side;
        if !rect.expand(4.0).contains(pos) {
            continue;
        }
        mesh.add_colored_rect(Rect::from_center_size(pos, Vec2::splat(size)), with_alpha(color, alpha * g.a * (0.3 + 0.7 * k)));
    }
    p.add(mesh);
}

// ---------------------------------------------------------------------------
// Meridiano
// ---------------------------------------------------------------------------
//
// Camadas, de trás para a frente:
// 1. Grade de coordenadas: células de 44 px, uma linha maior a cada 4; quase invisível.
// 2. Meridiano: arco enorme com o centro fora da tela (embaixo à direita), um anel tracejado
//    paralelo, faixa entre os dois, marcas a cada 1°/5°/10° e graus a cada 10°.
// 3. Varredura de calibração: a cada 10 s (e ao abrir a página) um raio cruza o trecho visível
//    do arco em 2,6 s. As marcas por onde passa acendem e apagam devagar.
// 4. Holofote óptico: perto do cursor a grade acende localmente e aparecem cruzetas nas
//    interseções, losangos e coordenadas nas maiores. As marcas do arco também acendem.
//
// Alfas baixos de propósito: o fundo nunca disputa com o conteúdo.

const CELL: f32 = 44.0;
const MAJOR: i32 = 4;
const SPOT_R: f32 = 180.0;
const SWEEP_EVERY: f32 = 10.0;
const SWEEP_DUR: f32 = 2.6;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Segmento com alfa variando de `ca` (em `a`) a `cb` (em `b`).
fn fade_segment(p: &Painter, a: Pos2, b: Pos2, ca: Color32, cb: Color32, w: f32) {
    let d = b - a;
    let len = d.length();
    if len < 0.5 || (ca.a() == 0 && cb.a() == 0) {
        return;
    }
    let n = vec2(-d.y, d.x) / len * (w / 2.0);
    let mut m = Mesh::default();
    m.colored_vertex(a + n, ca);
    m.colored_vertex(a - n, ca);
    m.colored_vertex(b + n, cb);
    m.colored_vertex(b - n, cb);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
}

/// Linha que acende no meio e some nas pontas (grade sob o holofote).
fn glow_segment(p: &Painter, a: Pos2, b: Pos2, color: Color32) {
    let mid = a.lerp(b, 0.5);
    fade_segment(p, a, mid, Color32::TRANSPARENT, color, 1.0);
    fade_segment(p, mid, b, color, Color32::TRANSPARENT, 1.0);
}

/// Texto girado em torno do próprio centro.
fn text_rotated(p: &Painter, center: Pos2, text: String, font: egui::FontId, color: Color32, angle: f32) {
    let g = p.layout_no_wrap(text, font, color);
    let half = g.size() / 2.0;
    let (s, c) = angle.sin_cos();
    let off = vec2(-half.x * c + half.y * s, -half.x * s - half.y * c);
    p.add(egui::epaint::TextShape::new(center + off, g, color).with_angle(angle));
}

/// Desenha o Meridiano. `t`: segundos desde que a página abriu. `spot`: posição do holofote e
/// quanto ele está aceso (0..1). Devolve em quantos segundos precisa redesenhar (0 = já).
#[allow(clippy::too_many_arguments)]
pub fn paint_meridian(p: &Painter, rect: Rect, seed: u64, tone: Tone, tint: Color32, it: f32, t: f32, spot: Option<(Pos2, f32)>, sweep: bool) -> Option<f32> {
    let (line, accent) = tone.colors(tint);
    let la = |a: f32| with_alpha(line, a * it);
    let aa = |a: f32| with_alpha(accent, a * it);
    let spot = spot.filter(|(_, k)| *k > 0.005);
    // Quanto o holofote acende um ponto (0..1).
    let lit = |q: Pos2| spot.map_or(0.0, |(s, k)| smooth(1.0 - q.distance(s) / SPOT_R) * k);

    // --- 1. grade ---
    let o = rect.min.round();
    let nx = (rect.width() / CELL).ceil() as i32;
    let ny = (rect.height() / CELL).ceil() as i32;
    for i in 0..=nx {
        let x = o.x + i as f32 * CELL + 0.5;
        let a = if i % MAJOR == 0 { 0.040 } else { 0.018 };
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], egui::Stroke::new(1.0, la(a)));
    }
    for j in 0..=ny {
        let y = o.y + j as f32 * CELL + 0.5;
        let a = if j % MAJOR == 0 { 0.040 } else { 0.018 };
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], egui::Stroke::new(1.0, la(a)));
    }
    // Marcas fixas nas interseções maiores: o "registro" da prancheta.
    for i in (0..=nx).step_by(MAJOR as usize) {
        for j in (0..=ny).step_by(MAJOR as usize) {
            let q = pos2(o.x + i as f32 * CELL + 0.5, o.y + j as f32 * CELL + 0.5);
            let s = egui::Stroke::new(1.0, la(0.09));
            p.line_segment([q - vec2(3.0, 0.0), q + vec2(4.0, 0.0)], s);
            p.line_segment([q - vec2(0.0, 3.0), q + vec2(0.0, 4.0)], s);
        }
    }

    // --- 4a. holofote sobre a grade (antes do arco, que fica por cima) ---
    if let Some((sp, k)) = spot {
        radial(p, sp, Vec2::splat(SPOT_R * 1.15), aa(0.050 * k));
        // Linhas da grade acendem só dentro do círculo, com as pontas sumindo.
        let i0 = ((sp.x - SPOT_R - o.x) / CELL).floor() as i32;
        let i1 = ((sp.x + SPOT_R - o.x) / CELL).ceil() as i32;
        for i in i0.max(0)..=i1.min(nx) {
            let x = o.x + i as f32 * CELL + 0.5;
            let dx = (x - sp.x).abs();
            if dx >= SPOT_R {
                continue;
            }
            let h = (SPOT_R * SPOT_R - dx * dx).sqrt();
            let f = smooth(1.0 - dx / SPOT_R) * k;
            glow_segment(p, pos2(x, sp.y - h), pos2(x, sp.y + h), la((if i % MAJOR == 0 { 0.30 } else { 0.16 }) * f));
        }
        let j0 = ((sp.y - SPOT_R - o.y) / CELL).floor() as i32;
        let j1 = ((sp.y + SPOT_R - o.y) / CELL).ceil() as i32;
        for j in j0.max(0)..=j1.min(ny) {
            let y = o.y + j as f32 * CELL + 0.5;
            let dy = (y - sp.y).abs();
            if dy >= SPOT_R {
                continue;
            }
            let w = (SPOT_R * SPOT_R - dy * dy).sqrt();
            let f = smooth(1.0 - dy / SPOT_R) * k;
            glow_segment(p, pos2(sp.x - w, y), pos2(sp.x + w, y), la((if j % MAJOR == 0 { 0.30 } else { 0.16 }) * f));
        }
        // Interseções: cruzeta em todas; losango e coordenada nas maiores.
        let mono = egui::FontId::monospace(9.0);
        for i in i0.max(0)..=i1.min(nx) {
            for j in j0.max(0)..=j1.min(ny) {
                let q = pos2(o.x + i as f32 * CELL + 0.5, o.y + j as f32 * CELL + 0.5);
                let f = lit(q);
                if f < 0.02 {
                    continue;
                }
                let major = i % MAJOR == 0 && j % MAJOR == 0;
                let arm = if major { 6.0 } else { 3.5 };
                let s = egui::Stroke::new(1.0, la(0.55 * f));
                p.line_segment([q - vec2(arm, 0.0), q + vec2(arm + 1.0, 0.0)], s);
                p.line_segment([q - vec2(0.0, arm), q + vec2(0.0, arm + 1.0)], s);
                if major {
                    let d = 5.5;
                    let pts = vec![q + vec2(0.0, -d), q + vec2(d, 0.0), q + vec2(0.0, d), q + vec2(-d, 0.0)];
                    p.add(egui::Shape::closed_line(pts, egui::Stroke::new(1.0, aa(0.75 * f))));
                    p.text(q + vec2(9.0, 6.0), egui::Align2::LEFT_TOP, format!("{:02}.{:02}", i / MAJOR, j / MAJOR), mono.clone(), la(0.60 * f));
                } else if (i + j) % 2 == 0 {
                    // Losangos menores, alternados: textura sem virar xadrez.
                    let d = 2.0;
                    let pts = vec![q + vec2(0.0, -d), q + vec2(d, 0.0), q + vec2(0.0, d), q + vec2(-d, 0.0)];
                    p.add(egui::Shape::convex_polygon(pts, aa(0.35 * f), egui::Stroke::NONE));
                }
            }
        }
    }

    // --- 2. meridiano ---
    let mut rng = Rng::new(seed ^ 0x6D65_7269_6469);
    let diag = rect.width().hypot(rect.height());
    let c = pos2(rect.right() + rect.width() * (0.12 + 0.08 * rng.next()), rect.bottom() + rect.height() * (0.50 + 0.14 * rng.next()));
    let r = diag * (0.74 + 0.06 * rng.next());
    let r2 = r - 24.0;
    let at = |th: f32, rr: f32| c + vec2(th.cos(), th.sin()) * rr;
    // Trecho visível do arco (com folga para as marcas e os rótulos).
    let view = rect.expand(48.0);
    let deg = PI / 180.0;
    let (mut a0, mut a1) = (f32::MAX, f32::MIN);
    let mut th = PI * 0.95;
    while th <= PI * 1.55 {
        if view.contains(at(th, r)) || view.contains(at(th, r2)) {
            a0 = a0.min(th);
            a1 = a1.max(th);
        }
        th += 0.25 * deg;
    }
    let mut next: Option<f32> = None;
    if a0 < a1 {
        let step = 0.2 * deg;
        let n = ((a1 - a0) / step).ceil() as usize;
        let outer: Vec<Pos2> = (0..=n).map(|k| at(a0 + k as f32 * step, r)).collect();
        let inner: Vec<Pos2> = (0..=n).map(|k| at(a0 + k as f32 * step, r2)).collect();
        // Faixa entre o arco e o anel: dá corpo ao meridiano.
        let mut band = Mesh::default();
        for k in 0..=n {
            band.colored_vertex(outer[k], la(0.022));
            band.colored_vertex(inner[k], la(0.0));
        }
        for k in 0..n as u32 {
            let b = k * 2;
            band.add_triangle(b, b + 1, b + 2);
            band.add_triangle(b + 1, b + 2, b + 3);
        }
        p.add(band);
        p.add(egui::Shape::line(outer, egui::Stroke::new(1.2, with_alpha(mix(line, accent, 0.25), 0.17 * it))));
        p.extend(egui::Shape::dashed_line(&inner, egui::Stroke::new(1.0, la(0.07)), 3.0, 7.0));

        // Varredura: posição do raio (None fora da janela de 2,6 s).
        let sweep_th = if sweep && t >= 0.35 {
            let ph = (t - 0.35).rem_euclid(SWEEP_EVERY);
            if ph < SWEEP_DUR {
                next = Some(0.0);
                let k = ph / SWEEP_DUR;
                let e = if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) / 2.0 };
                Some(egui::lerp((a0 - 3.0 * deg)..=(a1 + 3.0 * deg), e))
            } else {
                next = Some(SWEEP_EVERY - ph);
                None
            }
        } else {
            None
        };
        // Brilho que a varredura deixa nas marcas por onde passou (some em ~5°).
        let wake = |th: f32| sweep_th.map_or(0.0, |s| if th <= s { (-(s - th) / (5.0 * deg)).exp() } else { 0.0 });

        // Marcas a cada 1°, maiores a cada 5° e 10°; graus a cada 10° do lado de fora.
        let mono = egui::FontId::monospace(9.5);
        let d0 = (a0 / deg).ceil() as i32;
        let d1 = (a1 / deg).floor() as i32;
        for dg in d0..=d1 {
            let th = dg as f32 * deg;
            let ten = dg % 10 == 0;
            let five = dg % 5 == 0;
            let len = if ten { 15.0 } else if five { 10.0 } else { 5.0 };
            let base = if ten { 0.20 } else if five { 0.13 } else { 0.07 };
            let tip = at(th, r);
            let boost = wake(th).max(lit(tip));
            let col = with_alpha(mix(line, accent, boost), (base + 0.55 * boost) * it);
            p.line_segment([tip, at(th, r - len)], egui::Stroke::new(1.0, col));
            if ten {
                let lc = with_alpha(mix(line, accent, boost * 0.6), (0.22 + 0.5 * boost) * it);
                text_rotated(p, at(th, r + 13.0), format!("{:03}°", dg.rem_euclid(360)), mono.clone(), lc, th + PI / 2.0);
            }
        }

        if let Some(s) = sweep_th {
            // Rastro: setor da faixa com alfa crescendo até o raio.
            let mut m = Mesh::default();
            let steps = 24;
            for k in 0..=steps {
                let f = k as f32 / steps as f32;
                let th = s - 9.0 * deg * (1.0 - f);
                let a = aa(0.08 * f * f);
                m.colored_vertex(at(th, r + 2.0), a);
                m.colored_vertex(at(th, r2 - 8.0), Color32::TRANSPARENT);
            }
            for k in 0..steps as u32 {
                let b = k * 2;
                m.add_triangle(b, b + 1, b + 2);
                m.add_triangle(b + 1, b + 2, b + 3);
            }
            p.add(m);
            // Raio: atravessa o arco e some para os dois lados.
            fade_segment(p, at(s, r * 0.86), at(s, r), Color32::TRANSPARENT, aa(0.55), 1.0);
            fade_segment(p, at(s, r), at(s, r + 40.0), aa(0.55), Color32::TRANSPARENT, 1.0);
            // Cabeça: losango no arco com um halo curto.
            let hq = at(s, r);
            radial(p, hq, Vec2::splat(26.0), aa(0.10));
            let d = 4.0;
            let pts = vec![hq + vec2(0.0, -d), hq + vec2(d, 0.0), hq + vec2(0.0, d), hq + vec2(-d, 0.0)];
            p.add(egui::Shape::convex_polygon(pts, aa(0.85), egui::Stroke::NONE));
        }
    }
    next
}

// ---------------------------------------------------------------------------
// Motor: escolhe e anima o fundo da tela atual
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Engine {
    seed: Option<u64>,
    t0: f64,
    cym: Option<(u64, Vec<Grain>)>,
    /// Holofote do Meridiano: posição suavizada, quanto está aceso e o último quadro.
    spot: Option<Pos2>,
    spot_a: f32,
    last: f64,
}

impl Engine {
    /// Desenha o fundo da área de conteúdo. `seed` identifica a tela.
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, s: &BgSettings, seed: u64, tint: Color32, reduced: bool) {
        let ctx = ui.ctx().clone();
        let p = ui.painter_at(rect);
        let now = ctx.input(|i| i.time);
        p.rect_filled(rect, 0.0, BASE);
        if self.seed != Some(seed) {
            self.seed = Some(seed);
            self.t0 = now;
        }
        let it = s.intensity.clamp(0.3, 1.0);
        match s.mode {
            Mode::Plain => {}
            Mode::Meridian => {
                let dt = (now - self.last).clamp(0.0, 0.1) as f32;
                self.last = now;
                let ptr = ctx.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q));
                let goal = if ptr.is_some() { 1.0 } else { 0.0 };
                // Acende em ~150 ms, apaga em ~400 ms; a posição segue o cursor com leve inércia.
                let rate = if goal > self.spot_a { 14.0 } else { 6.0 };
                self.spot_a = if reduced { goal } else { self.spot_a + (goal - self.spot_a) * (1.0 - (-dt * rate).exp()) };
                let mut moving = (goal - self.spot_a).abs() > 0.01;
                if let Some(q) = ptr {
                    let s = self.spot.get_or_insert(q);
                    *s = if reduced { q } else { s.lerp(q, 1.0 - (-dt * 18.0).exp()) };
                    moving |= s.distance(q) > 0.5;
                }
                let spot = self.spot.map(|s| (s, self.spot_a));
                let t = (now - self.t0) as f32;
                let next = paint_meridian(&p, rect, seed, s.tone, tint, it, t, spot, !reduced);
                if moving {
                    ctx.request_repaint();
                } else if let Some(n) = next {
                    if n <= 0.0 {
                        ctx.request_repaint();
                    } else {
                        ctx.request_repaint_after(std::time::Duration::from_secs_f32(n));
                    }
                }
            }
            Mode::Cymatics | Mode::Sea | Mode::Clock => {
                if self.cym.as_ref().map(|c| c.0) != Some(seed) {
                    self.cym = Some((seed, grains(seed, 3600)));
                }
                let t = if reduced { 10.0 } else { (now - self.t0) as f32 };
                if t < 2.0 {
                    ctx.request_repaint();
                }
                let color = mix(tint, STAR, 0.35);
                if let Some((_, g)) = &self.cym {
                    paint_cymatics(&p, rect, g, t, color, 0.30 * it, 1.5);
                }
            }
        }
    }
}
