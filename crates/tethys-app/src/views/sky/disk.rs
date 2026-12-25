//! A galáxia em si: a imagem dela deitada no plano e as estrelas vivas em volta.
//!
//! A imagem (`assets/sky/galaxia.webp`) é nossa, desenhada pelo shader que está ao lado dela: braços em
//! espiral áurea, bojo quente, faixas de poeira e nuvens de hidrogênio. Aqui ela vira uma malha em
//! anéis: por isso se curva com as ondas, encolhe com o puxão do buraco negro e se desenrola na entrada,
//! sem custar quase nada por quadro. As estrelas são da placa (`gpu::stars`).
//!
//! A imagem abre fora da tela enquanto a Galáxia entra, e acende quando fica pronta.

use super::fib::{Fib, View, R1, WAVE_W};
use super::*;
use crate::gpu::stars;
use egui::{TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};

const IMAGE: &[u8] = include_bytes!("../../../assets/sky/galaxia.webp");
/// Metade do lado da imagem, em raios da galáxia.
const REACH: f32 = 1.2;
/// Anéis da malha, e pontos em cada um.
const RINGS: usize = 40;
const SPOKES: usize = 96;
/// Estrelas vivas na tela grande e no celular.
const STARS: (u32, u32) = (16_000, 6_000);

#[derive(Clone, Default)]
pub(super) struct Disk {
    opening: Option<crate::assets::Light>,
    tex: Option<TextureHandle>,
    /// Quanto já se acendeu desde que ficou pronta.
    k: f32,
}

impl Disk {
    /// Abre a imagem na primeira vez e a acende aos poucos. `dt` = o tempo do quadro.
    pub fn load(&mut self, ctx: &egui::Context, small: bool, dt: f32) {
        if self.tex.is_some() {
            self.k = (self.k + dt * 1.6).min(1.0);
            return;
        }
        let opening = self.opening.get_or_insert_with(|| crate::assets::light(ctx, IMAGE, if small { 1024 } else { 2048 }));
        let img = opening.lock().ok().and_then(|mut x| x.take());
        if let Some(img) = img {
            // Longe, a imagem aparece bem menor do que é: sem os níveis reduzidos, ela cintilaria ao girar.
            let how = TextureOptions { magnification: TextureFilter::Linear, minification: TextureFilter::Linear, wrap_mode: TextureWrapMode::ClampToEdge, mipmap_mode: Some(TextureFilter::Linear) };
            self.tex = Some(ctx.load_texture("sky_galaxy", img, how));
            self.opening = None;
            ctx.request_repaint();
        }
    }

    /// A galáxia, com o peso `w` (0–1).
    pub fn paint(&self, p: &egui::Painter, rect: Rect, f: &Fib, v: &View, w: f32) {
        let Some(tex) = self.tex.as_ref().filter(|_| w > 0.004) else { return };
        let w = w * self.k;
        let (front, twist) = f.unfurl();
        let turned = f.turned();
        let mut m = egui::Mesh::with_texture(tex.id());
        for ring in 0..=RINGS {
            // Mais anéis perto do centro, onde a entrada torce mais.
            let r = REACH * (ring as f32 / RINGS as f32).powf(1.3);
            let k = (w * smooth((front - r) / 0.22) * 255.0) as u8;
            let color = Color32::from_rgba_premultiplied(k, k, k, k);
            for s in 0..=SPOKES {
                let a = s as f32 / SPOKES as f32 * TAU;
                let d = Vec2::angled(a) * (0.5 * r / REACH);
                let q = Vec2::angled(a + turned - twist * r) * (r * R1 * f.squeeze());
                m.vertices.push(egui::epaint::Vertex { pos: v.at(q, f.lift(q)).0, uv: pos2(0.5 + d.x, 0.5 - d.y), color });
            }
            if ring > 0 {
                let n = SPOKES as u32 + 1;
                let (a, b) = ((ring as u32 - 1) * n, ring as u32 * n);
                for s in 0..SPOKES as u32 {
                    m.add_triangle(a + s, b + s, a + s + 1);
                    m.add_triangle(a + s + 1, b + s, b + s + 1);
                }
            }
        }
        p.add(m);
        if !crate::gpu::ready() {
            return;
        }
        let mut waves = [[0.0, 0.0, 0.0, 0.0]; stars::WAVES];
        for (to, x) in waves.iter_mut().zip(f.waves.iter().rev()) {
            *to = [x.at.x, x.at.y, x.front(), x.crest() * f.swell()];
        }
        let count = if f.small { STARS.1 } else { STARS.0 };
        let shot = stars::Shot { texture: tex.id(), reach: REACH, count, center: v.c, scale: v.s, radius: R1, optics: v.optics(), turned, twist, front, squeeze: f.squeeze(), waves, crest: WAVE_W, alpha: w, t: f.wall };
        p.add(stars::stars(rect, shot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_imagem_abre_uma_vez_e_acende_aos_poucos() {
        let (ctx, mut d) = (egui::Context::default(), Disk::default());
        for _ in 0..600 {
            d.load(&ctx, true, 0.0);
            if d.tex.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(d.tex.is_some() && d.opening.is_none() && d.k == 0.0);
        for _ in 0..60 {
            d.load(&ctx, true, 0.016);
        }
        assert!(d.k > 0.9);
    }

    /// O centro da imagem é o mais claro, e a beira dela é preta: a galáxia não tem borda.
    #[test]
    fn a_imagem_some_antes_da_beira() {
        let img = image::load_from_memory(IMAGE).unwrap().to_rgb8();
        let n = img.width();
        assert_eq!(n, img.height());
        let lum = |x: u32, y: u32| img.get_pixel(x, y).0.iter().map(|c| *c as u32).sum::<u32>();
        assert!(lum(n / 2, n / 2) > 600);
        assert!((0..n).all(|k| lum(k, 0) + lum(k, n - 1) + lum(0, k) + lum(n - 1, k) < 40));
    }
}
