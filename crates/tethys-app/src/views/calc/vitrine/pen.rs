//! A caneta do cartão: mede e pinta em unidades dele (1600 × 900, 1080 × 1920…), em qualquer tamanho. A
//! mesma serve à tela, às miniaturas e ao arquivo, então o que se vê é o que sai.

use super::super::super::*;
use crate::assets::{self, Fit};
use egui::{pos2, vec2, FontId, Mesh, Painter, Pos2};
use std::cell::Cell;

/// O texto comum do cartão, e o que é só unidade ou rótulo.
pub const BODY: Color32 = Color32::from_rgb(0xCF, 0xCF, 0xD5);
pub const DIM: Color32 = MUTED;
/// O meio da linha fica acima da linha de base nesta medida do tamanho da letra (Inter).
const MID: f32 = 0.364;
/// Quanto da arte some no lado em que ela encosta na borda do arquivo.
const SOFT: f32 = 0.24;

#[derive(Clone, Copy)]
pub struct Ink {
    pub size: f32,
    pub bold: bool,
    pub color: Color32,
    /// Espaço entre letras, em relação ao tamanho.
    pub track: f32,
}

pub fn sans(size: f32, color: Color32) -> Ink {
    Ink { size, bold: false, color, track: 0.0 }
}
pub fn bold(size: f32, color: Color32) -> Ink {
    Ink { size, bold: true, color, track: 0.0 }
}
impl Ink {
    pub fn track(self, track: f32) -> Ink {
        Ink { track, ..self }
    }
}

#[derive(Clone, Copy)]
pub struct Pen<'a> {
    pub p: &'a Painter,
    /// Onde fica o (0, 0), em pontos, e quantos pontos vale uma unidade.
    pub o: Pos2,
    pub k: f32,
    pub alpha: f32,
    /// Miniatura: a letra vira um risco.
    pub mini: bool,
    /// Vira `true` quando uma imagem ainda não chegou na resolução certa.
    pub wait: &'a Cell<bool>,
}

impl<'a> Pen<'a> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.k
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k)
    }
    /// A mesma caneta com a origem em (x, y), o tamanho vezes `k` e a opacidade vezes `alpha`.
    pub fn moved(&self, x: f32, y: f32, k: f32, alpha: f32) -> Pen<'a> {
        Pen { o: self.at(x, y), k: self.k * k, alpha: self.alpha * alpha, ..*self }
    }
    pub fn color(&self, c: Color32) -> Color32 {
        c.gamma_multiply(self.alpha)
    }

    fn job(&self, s: &str, i: Ink) -> egui::text::LayoutJob {
        let size = i.size * self.k;
        let font_id = FontId::new(size, if i.bold { theme::strong() } else { egui::FontFamily::Proportional });
        let mut j = egui::text::LayoutJob::default();
        j.append(s, 0.0, egui::TextFormat { font_id, color: self.color(i.color), extra_letter_spacing: i.track * size, ..Default::default() });
        j
    }
    pub fn width(&self, s: &str, i: Ink) -> f32 {
        if self.mini {
            return s.chars().count() as f32 * i.size * 0.55;
        }
        self.p.layout_job(self.job(s, i)).size().x / self.k
    }

    /// Escreve com a linha de base em `base`, a partir de `x` (`side` 0 = para a direita, 0,5 = no meio,
    /// 1 = terminando em `x`). Devolve a largura.
    pub fn text(&self, x: f32, base: f32, side: f32, s: &str, i: Ink) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        if self.mini {
            let w = self.width(s, i);
            let r = self.rect(x - w * side, base - i.size * 0.6, w, i.size * 0.42);
            self.p.rect_filled(r, 0.0, self.color(i.color).gamma_multiply(0.5));
            return w;
        }
        let g = self.p.layout_job(self.job(s, i));
        let w = g.size().x;
        let up = g.rows.first().and_then(|r| r.row.glyphs.first()).map_or(0.0, |c| c.pos.y);
        self.p.galley(self.at(x, base) - vec2(w * side, up), g, i.color);
        w / self.k
    }
    /// O mesmo, dizendo o meio da linha em vez da base.
    pub fn line(&self, x: f32, mid: f32, side: f32, s: &str, i: Ink) -> f32 {
        self.text(x, mid + MID * i.size, side, s, i)
    }

    /// Quebra `s` em até `rows` linhas de `w`; o que não cabe termina em "…".
    pub fn wrap(&self, s: &str, i: Ink, w: f32, rows: usize) -> Vec<String> {
        if self.mini {
            return vec![s.chars().take((w / (i.size * 0.55)) as usize).collect()];
        }
        let mut j = self.job(s, i);
        j.wrap = egui::text::TextWrapping { max_width: w * self.k, max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
        self.p.layout_job(j).rows.iter().map(|r| r.row.glyphs.iter().map(|g| g.chr).collect::<String>().trim_end().to_owned()).collect()
    }

    /// Um número com a unidade menor e mais quieta: "77,8" e "%". `hold` guarda o lugar da unidade em quem
    /// não tem, para os números terminarem na mesma linha.
    #[allow(clippy::too_many_arguments)]
    pub fn figure(&self, x: f32, base: f32, side: f32, v: &str, i: Ink, unit: f32, hold: bool) -> f32 {
        let (n, pct) = v.strip_suffix('%').map_or((v, false), |n| (n, true));
        let u = Ink { color: DIM, track: 0.0, ..i };
        let u = Ink { size: i.size * unit, ..u };
        let (nw, gap) = (self.width(n, i), u.size * 0.06);
        let uw = if pct || hold { gap + self.width("%", u) } else { 0.0 };
        let left = x - (nw + uw) * side;
        self.text(left, base, 0.0, n, i);
        if pct {
            self.text(left + nw + gap, base, 0.0, "%", u);
        }
        nw + uw
    }

    /// Ícone Lucide com o meio em (x, y).
    pub fn glyph(&self, x: f32, y: f32, g: &str, size: f32, color: Color32) {
        if self.mini {
            return;
        }
        theme::paint_icon(self.p, self.at(x, y), g, size * self.k, self.color(color));
    }

    /// Uma imagem em `r` (unidades do cartão).
    pub fn image(&self, uri: &str, r: Rect, fit: Fit, radius: f32) {
        if uri.is_empty() {
            return;
        }
        let r = Rect::from_min_size(self.at(r.left(), r.top()), r.size() * self.k);
        assets::paint_ex(self.p, uri, r, fit, vec2(0.5, 0.2), radius * self.k, self.color(Color32::WHITE), false);
        if !assets::settled(self.p.ctx(), uri, r.size(), fit) {
            self.wait.set(true);
        }
    }

    /// Eco ou arma soltos no cartão. A arte do jogo às vezes vai até a borda do arquivo: inteira, ela
    /// parece cortada a faca, então some aos poucos nesse lado.
    pub fn relic(&self, uri: &str, r: Rect) {
        if uri.is_empty() {
            return;
        }
        let ctx = self.p.ctx();
        let b = assets::content(ctx, uri).map(|c| c.bounds);
        let cut = b.map_or([false; 4], |b| [b.min.x < 0.006, b.max.x > 0.994, b.min.y < 0.006, b.max.y > 0.994]);
        if !cut.contains(&true) {
            return self.image(uri, r.shrink(r.width() * 0.024), Fit::Trim, 0.0);
        }
        let r = Rect::from_min_size(self.at(r.left(), r.top()), r.size() * self.k);
        if !assets::settled(ctx, uri, r.size(), Fit::Contain) {
            self.wait.set(true);
        }
        let Some(tex) = assets::texture(ctx, uri, r.size(), Fit::Contain) else { return };
        let s = tex.size * (r.width() / tex.size.x).min(r.height() / tex.size.y);
        let r = Rect::from_center_size(r.center(), s);
        const N: usize = 13;
        let see = |t: f32, lo: bool, hi: bool| {
            let f = |on: bool, d: f32| if on { let u = ((d - 0.008) / SOFT).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) } else { 1.0 };
            f(lo, t) * f(hi, 1.0 - t)
        };
        let mut m = Mesh::with_texture(tex.id);
        for y in 0..N {
            for x in 0..N {
                let (u, v) = (x as f32 / (N - 1) as f32, y as f32 / (N - 1) as f32);
                let c = Color32::WHITE.gamma_multiply(self.alpha * see(u, cut[0], cut[1]) * see(v, cut[2], cut[3]));
                m.vertices.push(egui::epaint::Vertex { pos: r.min + vec2(u, v) * r.size(), uv: pos2(u, v), color: c });
            }
        }
        grid(&mut m, N, N);
        self.p.add(m);
    }

    /// Noite por cima da arte: opacidades em `ys` (de cima para baixo) e, se houver, multiplicadas pelas de
    /// `xs` (da esquerda para a direita).
    pub fn night(&self, xs: &[(f32, f32)], ys: &[(f32, f32)]) {
        let mut m = Mesh::default();
        for (y, a) in ys {
            for (x, b) in xs {
                m.colored_vertex(self.at(*x, *y), BASE.gamma_multiply(a * b * self.alpha));
            }
        }
        grid(&mut m, xs.len(), ys.len());
        self.p.add(m);
    }

    pub fn fill(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Color32) {
        self.p.rect_filled(self.rect(x, y, w, h), radius * self.k, self.color(c));
    }
    /// Um fio de 1 unidade; na tela pequena ele não some.
    pub fn hair(&self, x: f32, y: f32, w: f32, a: f32) {
        self.p.hline(self.at(x, 0.0).x..=self.at(x + w, 0.0).x, self.at(0.0, y).y, Stroke::new(self.k.max(0.5), self.color(with_alpha(STAR, a))));
    }
}

fn grid(m: &mut Mesh, nx: usize, ny: usize) {
    for y in 0..ny - 1 {
        for x in 0..nx - 1 {
            let i = (y * nx + x) as u32;
            let n = nx as u32;
            m.add_triangle(i, i + 1, i + n);
            m.add_triangle(i + 1, i + n, i + n + 1);
        }
    }
}

/// Arredonda os cantos do que já foi pintado em `r`, cobrindo-os com a cor de fora: a cena viva é um
/// retângulo.
pub fn round_off(p: &Painter, r: Rect, radius: f32, outside: Color32) {
    for (corner, sx, sy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
        let c = corner + vec2(sx, sy) * radius;
        let mut m = Mesh::default();
        // Meio ponto para fora: a borda suave da cena não aparece por trás.
        m.colored_vertex(corner - vec2(sx, sy) * 0.5, outside);
        for i in 0..=10 {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 10.0;
            m.colored_vertex(c - vec2(sx * a.cos(), sy * a.sin()) * radius, outside);
        }
        for i in 1..=10u32 {
            m.add_triangle(0, i, i + 1);
        }
        p.add(m);
    }
}
