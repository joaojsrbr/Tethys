//! O gás dos braços da Galáxia.
//!
//! Uma imagem só, em tons de cinza, com várias faixas de nuvem: cada braço é uma fita de malha que segue a
//! espiral, leva uma faixa e a cor do elemento. Como é malha, o gás se curva com as ondas, encolhe com o
//! puxão do buraco negro e se desenrola na entrada, e custa quase nada por quadro.
//!
//! A imagem é sorteada uma vez, algumas linhas por quadro, enquanto a Galáxia entra.

use super::fib::{spine, Fib, View, R0, R1};
use super::*;
use egui::{ColorImage, TextureHandle, TextureOptions};

/// Faixas de nuvem na imagem, e o tamanho de cada uma (ao longo do braço × de lado a lado).
const BANDS: usize = 6;
const LONG: usize = 1024;
const WIDE: usize = 112;
/// Linhas sorteadas por quadro.
const ROWS: usize = 14;
/// Trechos e colunas da fita de cada braço.
const STEPS: usize = 72;
const COLS: usize = 6;
/// Metade da largura do braço, em fração da distância do centro.
const HALF: f32 = 0.2;

#[derive(Clone, Default)]
pub(super) struct Gas {
    px: Vec<u8>,
    tex: Option<TextureHandle>,
    /// Quanto já se acendeu desde que ficou pronto.
    k: f32,
}

/// Ruído de valor suave em 2D (0–1).
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let hash = |i: f32, j: f32| {
        let mut h = (i as i32 as u32).wrapping_mul(0x9E37_79B1) ^ (j as i32 as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f32 / u32::MAX as f32
    };
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - x0), s(y - y0));
    egui::lerp(egui::lerp(hash(x0, y0)..=hash(x0 + 1.0, y0), u)..=egui::lerp(hash(x0, y0 + 1.0)..=hash(x0 + 1.0, y0 + 1.0), u), v)
}

/// Soma de oitavas (0–1).
fn cloud(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f) = (0.0, 0.5, 1.0);
    for o in 0..4 {
        sum += amp * noise(x * f, y * f, seed + o);
        amp *= 0.5;
        f *= 2.03;
    }
    sum / 0.9375
}

/// A luz do braço em (`u` ao longo, 0–1; `v` de lado, −1 a 1): nuvens rasgadas em volta da curva, uma
/// faixa de poeira escura na beira de dentro e, em volta, só uma névoa.
fn light(u: f32, v: f32, band: u32) -> f32 {
    let seed = 17 + band * 101;
    // Um passo em `v` vale uns 38 em `u`: as nuvens saem só um pouco esticadas ao longo do braço, que
    // serpenteia e solta farrapos para os lados.
    let bend = (cloud(u * 9.0, v * 0.7, seed + 40) - 0.5) * 0.85 + (cloud(u * 34.0, v * 2.0, seed + 55) - 0.5) * 0.4;
    let v = v + bend;
    let body = (-(v / 0.4).powi(2)).exp();
    let puffs = smooth((cloud(u * 25.0 + v * 1.5, v * 2.4, seed) - 0.3) / 0.42);
    let threads = 1.0 - (2.0 * cloud(u * 40.0 - v * 3.0, v * 4.4, seed + 70) - 1.0).abs();
    let lane = (-((v + 0.27 + 0.3 * (cloud(u * 16.0, 3.0, seed + 90) - 0.5)) / 0.09).powi(2)).exp() * smooth((cloud(u * 12.0, 7.0, seed + 95) - 0.35) / 0.2);
    let gas = body * (0.07 + 0.72 * puffs) * (0.35 + 0.8 * threads.powi(4));
    let core = (-(v / 0.17).powi(2)).exp() * (0.05 + 0.34 * puffs);
    ((gas + core) * (1.0 - 0.8 * lane)).clamp(0.0, 1.0)
}

impl Gas {
    /// Sorteia mais um pedaço; no último, a imagem vai para a tela. `dt` = o tempo do quadro: o gás se
    /// acende aos poucos quando fica pronto.
    pub fn brew(&mut self, ctx: &egui::Context, dt: f32) {
        if self.tex.is_some() {
            self.k = (self.k + dt * 1.6).min(1.0);
            return;
        }
        for _ in 0..ROWS {
            let row = self.px.len() / LONG;
            let (band, j) = (row / WIDE, row % WIDE);
            let v = 2.0 * (j as f32 + 0.5) / WIDE as f32 - 1.0;
            // Some antes da beira da faixa: a fita não tem borda.
            let edge = smooth((1.0 - v.abs()) / 0.3);
            self.px.extend((0..LONG).map(|i| (light((i as f32 + 0.5) / LONG as f32, v, band as u32) * edge * 255.0) as u8));
        }
        if self.px.len() == LONG * WIDE * BANDS {
            let img = ColorImage::from_gray([LONG, WIDE * BANDS], &self.px);
            self.tex = Some(ctx.load_texture("sky_galaxy_gas", img, TextureOptions::LINEAR));
            self.px = vec![];
        }
        ctx.request_repaint();
    }

    /// Os braços, com a cor e o peso de cada um.
    pub fn paint(&self, p: &egui::Painter, f: &Fib, v: &View, arms: &[(Color32, f32)]) {
        let Some(tex) = &self.tex else { return };
        let (front, twist) = f.unfurl();
        let turned = f.turned();
        let warm = mix(HOLE, STAR, 0.35);
        let (r0, r1) = (R0 * 0.42, R1 * 1.13);
        for (arm, (col, w)) in arms.iter().enumerate().filter(|(_, a)| a.1 > 0.005) {
            let mut m = egui::Mesh::with_texture(tex.id());
            let band = arm % BANDS;
            for s in 0..=STEPS {
                let u = s as f32 / STEPS as f32;
                // Passos iguais na curva: mais curtos perto do centro.
                let r = r0 * (r1 / r0).powf(u);
                let reach = r / R1;
                let seen = smooth((front - reach) / 0.22) * smooth(u / 0.16) * (1.0 - smooth((u - 0.8) / 0.2));
                let a = spine(arm, arms.len(), r) + turned - twist * reach;
                // Perto do centro os braços se fundem numa luz quente; para fora, cada um tem a sua cor.
                let tint = mix(warm, *col, smooth((reach - 0.12) / 0.3));
                let k = w * self.k * seen * (1.3 - 0.4 * reach);
                let c = Color32::from_rgba_premultiplied((tint.r() as f32 * k).min(255.0) as u8, (tint.g() as f32 * k).min(255.0) as u8, (tint.b() as f32 * k).min(255.0) as u8, 0);
                for j in 0..=COLS {
                    let side = 2.0 * j as f32 / COLS as f32 - 1.0;
                    let q = Vec2::angled(a) * (r * (1.0 + HALF * side) * f.squeeze());
                    let y = (band as f32 + (0.5 + side * 0.5) * (1.0 - 2.0 / WIDE as f32) + 1.0 / WIDE as f32) / BANDS as f32;
                    m.vertices.push(egui::epaint::Vertex { pos: v.at(q, f.lift(q)).0, uv: pos2(u, y), color: c });
                }
                if s > 0 {
                    let n = COLS as u32 + 1;
                    let (a, b) = ((s as u32 - 1) * n, s as u32 * n);
                    for j in 0..COLS as u32 {
                        m.add_triangle(a + j, b + j, a + j + 1);
                        m.add_triangle(a + j + 1, b + j, b + j + 1);
                    }
                }
            }
            p.add(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_imagem_fica_pronta_aos_poucos_e_uma_vez_so() {
        let (ctx, mut g) = (egui::Context::default(), Gas::default());
        for k in 0..BANDS * WIDE / ROWS {
            assert!(g.tex.is_none(), "{k}");
            g.brew(&ctx, 0.016);
        }
        assert!(g.tex.is_some() && g.px.is_empty() && g.k == 0.0);
        for _ in 0..60 {
            g.brew(&ctx, 0.016);
        }
        assert!(g.px.is_empty() && g.k > 0.9, "sorteada uma vez, e acende aos poucos");
    }

    #[test]
    fn a_luz_mora_na_curva_do_braco() {
        let mean = |v: f32| (0..200).map(|i| light(i as f32 / 200.0, v, 0)).sum::<f32>() / 200.0;
        assert!(mean(0.1) > 3.0 * mean(0.95), "{} {}", mean(0.1), mean(0.95));
        assert!((0..200).all(|i| (0.0..=1.0).contains(&light(i as f32 / 200.0, -0.3, 2))));
    }
}
