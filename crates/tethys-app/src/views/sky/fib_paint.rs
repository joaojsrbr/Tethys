//! A Galáxia desenhada: a noite, a luz do bojo, os fios de quem joga junto, o buraco negro, os retratos
//! e os nomes.
//!
//! Aqui só se pinta. Onde cada estrela está é conta do `fib`; o que está aceso, e o que cada gesto
//! faz, é do `fib_view`; a galáxia (a imagem e as estrelas miúdas) é do `disk`.

use super::fib::{Fib, Stage, View, R1};
use super::*;
use crate::assets::{self, Fit};

/// Raio (pontos) a partir do qual a estrela mostra o rosto; abaixo disso é só luz.
const FACE_FROM: f32 = 6.0;
/// Maior raio de um rosto na tela: de perto quem cresce é o espaço entre eles.
const FACE_MAX: f32 = 30.0;
/// Pontos do contorno de um rosto e trechos de um fio.
const RIM: usize = 36;
const THREAD: usize = 28;
/// Quantos parceiros ganham fio: os que mais jogam com a pessoa.
const THREADS: usize = 12;

/// Quem é a estrela, na mesma ordem de `Fib::orbs`.
pub(super) struct Body<'a> {
    pub r: &'a Resonator,
    pub color: Color32,
    /// Opacidade das camadas e da passagem entre telas (a de foco e filtro fica em `Orb::lit`).
    pub alpha: f32,
}

/// Onde a estrela aparece.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub at: Pos2,
    /// Raio na tela.
    pub r: f32,
    /// 0 (longe) a 1 (perto da câmera).
    pub near: f32,
    /// Do lado de cá do buraco negro.
    pub front: bool,
}

/// Onde cada estrela aparece com a câmera `v`.
pub(super) fn spots(f: &Fib, v: &View) -> Vec<Spot> {
    let tame = f.tame();
    let one = |o: &fib::Orb| {
        let (at, k) = v.at(o.p, f.lift(o.p));
        Spot { at, r: (o.size * k * tame).min(FACE_MAX), near: v.depth(k), front: v.front(o.p) > 0.0 }
    };
    f.orbs.iter().map(one).collect()
}

/// O quadro de agora.
pub(super) struct Shot<'a> {
    pub p: &'a egui::Painter,
    pub rect: Rect,
    pub f: &'a Fib,
    pub v: View,
    pub spots: &'a [Spot],
    pub bodies: &'a [Body<'a>],
    /// Centro e raio do horizonte.
    pub hole: Pos2,
    pub h: f32,
    /// Peso do Céu vivo.
    pub alive: f32,
    /// Peso do sistema da estrela em foco: com ele aberto, os outros recuam.
    pub sys: f32,
}

impl Shot<'_> {
    /// Opacidade final da estrela.
    pub fn light(&self, i: usize) -> f32 {
        let o = &self.f.orbs[i];
        let back = if self.f.focus == Some(i) { 1.0 } else { 1.0 - 0.9 * self.sys };
        o.alpha * o.lit * self.bodies[i].alpha * back * (1.0 - self.f.sinking()) * self.f.veil()
    }

    /// O que está na galáxia: nasce com ela, some primeiro na saída.
    fn born(&self) -> f32 {
        let k = match self.f.stage {
            Stage::Off => 0.0,
            Stage::In(t, _) => smooth((t - 1.3) / 0.5),
            Stage::Out(..) => 1.0 - self.f.sinking(),
            _ => 1.0,
        };
        k * self.f.veil()
    }

    /// Quanto a galáxia aparece agora: recua com o sistema de alguém aberto.
    pub fn shine(&self) -> f32 {
        self.born() * (1.0 - 0.85 * self.sys)
    }

    /// A noite, com a poeira de longe entortada pela gravidade: em volta do horizonte sobra um anel
    /// escuro e a luz se amontoa na beira dele.
    pub fn night(&self) {
        let (p, w) = (self.p, self.f.veil());
        let night = theme::hex_color("#05070E").unwrap_or(BASE);
        vgradient(p, self.rect, with_alpha(theme::hex_color("#0A1122").unwrap_or(BASE), w), with_alpha(night, w));
        let c = self.rect.center();
        let drift = (self.hole - c) * 0.12;
        let grow = 1.0 + (self.f.zoom() - 1.0).clamp(-0.3, 12.0) * 0.06;
        let far = self.rect.size().length() * 0.6;
        let turn = self.v.az() * 0.35;
        let now = self.f.wall;
        let mut g = Rng::new(77);
        let mut m = egui::Mesh::default();
        for k in 0..if self.f.small { 260 } else { 520 } {
            let (a, d, size, base, beat) = (g.next() * TAU + turn, g.next().sqrt() * far * grow, 0.6 + 1.1 * g.next(), 0.05 + 0.2 * g.next(), g.next());
            let d = c + drift + vec2(a.cos(), a.sin()) * d - self.hole;
            let q = self.hole + d * (1.0 + 3.0 * self.h * self.h / d.length_sq().max(1.0)).min(60.0);
            if !self.rect.contains(q) {
                continue;
            }
            let tw = if k % 3 == 0 { 1.0 - self.alive * 0.6 * (0.5 + 0.5 * (now * (0.5 + 1.8 * beat) + k as f32 * 2.17).sin()) } else { 1.0 };
            m.add_colored_rect(Rect::from_center_size(q, Vec2::splat(size)), with_alpha(STAR, base * tw * w));
        }
        p.add(m);
    }

    /// O bojo é uma bola, e não um disco: a luz dele não se achata com a câmera.
    pub fn bulge(&self, w: f32) {
        let (front, _) = self.f.unfurl();
        let r = R1 * self.v.s * self.f.squeeze();
        let w = w * smooth(front / 0.3);
        // Soma luz em vez de cobrir: os braços e a poeira da imagem continuam à vista por baixo.
        let glow = |reach: f32, c: Color32, w: f32| {
            let [cr, cg, cb] = [c.r(), c.g(), c.b()].map(|x| (f32::from(x) * w) as u8);
            radial(self.p, self.hole, Vec2::splat(r * reach), Color32::from_rgba_premultiplied(cr, cg, cb, 0));
        };
        glow(0.42, HOLE, 0.22 * w);
        glow(0.16, mix(HOLE, STAR, 0.5), 0.5 * w);
    }

    /// Os fios de luz de `from` até quem mais joga com ela: mais grosso e mais claro, mais guias em
    /// comum. `k` = quanto eles já cresceram (0–1).
    pub fn threads(&self, from: usize, k: f32) {
        let mates: Vec<(usize, u32)> = self.f.partners(from).take(THREADS).collect();
        let Some(top) = mates.first().map(|m| m.1.max(1) as f32) else { return };
        let (a, ca) = (self.spots[from].at, self.bodies[from].color);
        let zoom = self.v.s.sqrt().clamp(0.8, 1.5);
        let mut m = egui::Mesh::default();
        for (rank, (j, n)) in mates.into_iter().enumerate() {
            // Saem em leque, do que mais pesa ao que menos pesa.
            let grow = ease_out((k * 1.5 - 0.5 * rank as f32 / THREADS as f32).clamp(0.0, 1.0));
            let w = grow * self.light(j).min(1.0) * self.light(from).min(1.0) * (1.0 - self.sys);
            if w < 0.01 {
                continue;
            }
            let share = n as f32 / top;
            let b = self.spots[j].at;
            let mid = a + (b - a) * 0.5;
            // A curva passa por fora do buraco negro.
            let out = mid - self.hole;
            let l = out.length();
            let dir = if l > 1.0 { out / l } else { (b - a).rot90() / (b - a).length().max(1.0) };
            let c = mid + dir * (0.16 * a.distance(b) + 2.0 * (self.h * 2.6 - l).max(0.0));
            let at = |u: f32| a + (c - a) * (2.0 * u * (1.0 - u)) + (b - a) * (u * u);
            let half = (0.7 + 2.6 * share * share) * zoom;
            let base = m.vertices.len() as u32;
            for s in 0..=THREAD {
                let u = s as f32 / THREAD as f32 * grow;
                let d = at((u + 0.02).min(1.0)) - at((u - 0.02).max(0.0));
                let side = d.rot90() / d.length().max(0.01) * half;
                let col = mix(mix(ca, self.bodies[j].color, u), STAR, 0.18);
                let g = w * (0.25 + 0.7 * share);
                let lit = Color32::from_rgba_premultiplied((col.r() as f32 * g) as u8, (col.g() as f32 * g) as u8, (col.b() as f32 * g) as u8, 0);
                let q = at(u);
                m.colored_vertex(q - side, Color32::TRANSPARENT);
                m.colored_vertex(q, lit);
                m.colored_vertex(q + side, Color32::TRANSPARENT);
                if s > 0 {
                    let (o, n) = (base + 3 * (s as u32 - 1), base + 3 * s as u32);
                    for e in 0..2 {
                        m.add_triangle(o + e, n + e, o + e + 1);
                        m.add_triangle(o + e + 1, n + e, n + e + 1);
                    }
                }
            }
        }
        self.p.add(m);
    }

    /// A crista de cada onda gravitacional.
    pub fn waves(&self) {
        for w in &self.f.waves {
            let a = 0.3 * (-1.6 * w.age).exp() * (w.amp / 40.0).min(1.2) * self.f.veil() * (1.0 - self.sys);
            if a < 0.004 {
                continue;
            }
            let pts: Vec<Pos2> = (0..64)
                .map(|k| {
                    let q = w.at + Vec2::angled(k as f32 / 64.0 * TAU) * w.front();
                    self.v.at(q, self.f.lift(q)).0
                })
                .collect();
            self.p.add(egui::Shape::closed_line(pts, Stroke::new(1.4, with_alpha(mix(HOLE, STAR, 0.3), a))));
        }
    }

    /// O brilho em volta das estrelas, numa chamada só; sem GPU, o halo em malha.
    pub fn glows(&self) {
        let gpu = crate::gpu::ready();
        let mut list = vec![];
        for (i, s) in self.spots.iter().enumerate() {
            let a = self.light(i);
            if a < 0.01 || s.r < 0.3 || !self.rect.expand(60.0).contains(s.at) {
                continue;
            }
            let face = ((s.r - FACE_FROM) / 3.0).clamp(0.0, 1.0);
            // Quem mais pesa brilha mais: é a mesma ordem da distância e do tamanho.
            let weight = 1.35 - 0.7 * self.f.orbs[i].seat.map_or(1.0, |s| s.u);
            let (reach, glow) = (egui::lerp(4.5..=2.1, face) * s.r, egui::lerp(0.26..=0.24 * weight, face) * a);
            if gpu {
                list.push(crate::gpu::Glow { center: s.at, radius: reach * 1.35, color: with_alpha(self.bodies[i].color, (glow * 2.0).min(1.0)), spikes: 0.0 });
            } else {
                radial(self.p, s.at, Vec2::splat(reach), with_alpha(self.bodies[i].color, glow));
            }
        }
        if gpu {
            self.p.add(crate::gpu::glows(self.rect, list));
        }
    }

    /// O buraco negro: poeira por trás, luz, horizonte, anel de fótons e a poeira da frente. Quem
    /// está no disco tinge um terço dos grãos com a sua cor. `k` = peso da camada dele.
    pub fn black_hole(&self, k: f32) {
        let (p, f, c, h, w) = (self.p, self.f, self.hole, self.h, self.f.veil() * k);
        if w <= 0.004 {
            return;
        }
        let (seam, flare) = (f.seam(), f.flare());
        // Emenda com o das constelações: mesmo tamanho de disco e mesmo achatamento.
        let (reach, wide, tall) = (egui::lerp(2.9..=1.55, seam), egui::lerp(1.25..=1.5, seam), egui::lerp(1.25 * self.v.flat().max(0.24)..=0.5, seam));
        let eaten: Vec<Color32> = f.orbs.iter().zip(self.bodies).filter(|(o, _)| o.eaten).map(|(_, b)| b.color).collect();
        let n = ((h * 26.0) as usize).clamp(240, grains().len());
        let size = (h / 26.0).clamp(0.62, 2.0);
        let (mut back, mut front) = (Vec::with_capacity(n / 2), Vec::with_capacity(n / 2));
        for (j, g) in grains()[..n].iter().enumerate() {
            let u = (g.phase + f.fall).fract();
            let r = 1.12 + reach * (1.0 - u).powf(1.4);
            let (s, co) = (g.ang + 9.0 * u + 9.0 * u * u * u).sin_cos();
            let a = (u * 5.0).min(1.0) * ((1.0 - u) * 25.0).min(1.0) * (0.3 + 0.7 * g.lum) * (1.0 - 0.3 * co) * flare * w;
            let q = c + vec2(co * r * wide, s * r * tall) * h;
            let dust = if j % 3 == 0 && !eaten.is_empty() { mix(HOLE, eaten[j / 3 % eaten.len()], 0.75) } else { HOLE };
            let dot = egui::Shape::circle_filled(q, ((0.55 + 0.6 * g.lum) * size).min(1.7), with_alpha(mix(dust, STAR, 0.45 * u * u), a.min(1.0)));
            if s > 0.0 { front.push(dot) } else { back.push(dot) }
        }
        // Um poço de sombra no meio do bojo: sem ele, o disco de poeira se perderia na luz.
        radial(p, c, Vec2::splat(h * 2.5), with_alpha(void(), 0.92 * w));
        radial(p, c, Vec2::splat(h * 5.0), with_alpha(HOLE, 0.18 * flare.min(1.9) * w));
        p.extend(back);
        p.circle_filled(c, h, with_alpha(void(), w));
        let ring = Stroke::new((h * 0.045).clamp(1.0, 2.4) * flare.min(2.4), with_alpha(mix(HOLE, STAR, 0.7), 0.95 * w));
        p.circle_stroke(c, h * 1.05, ring);
        p.extend(front);
    }

    /// As estrelas de um dos lados do buraco negro, da mais longe à mais perto.
    pub fn stars(&self, ctx: &egui::Context, store: &Store, front: bool, sel: Option<u32>) {
        let mut ix: Vec<usize> = (0..self.spots.len()).filter(|i| self.spots[*i].front == front).collect();
        ix.sort_by(|a, b| self.spots[*a].near.total_cmp(&self.spots[*b].near));
        for i in ix {
            let (s, b, a) = (self.spots[i], &self.bodies[i], self.light(i));
            if a < 0.004 || s.r < 0.3 || !self.rect.expand(s.r + 2.0).contains(s.at) {
                continue;
            }
            // Longe da câmera, um pouco mais escura: a profundidade se lê mesmo com tudo parado.
            let dim = 0.72 + 0.28 * s.near;
            let face = ((s.r - FACE_FROM) / 2.5).clamp(0.0, 1.0);
            if face < 1.0 {
                self.p.circle_filled(s.at, s.r.min(4.5) * 0.8, with_alpha(mix(b.color, STAR, 0.55), a * dim * (1.0 - face)));
            }
            if face <= 0.0 {
                continue;
            }
            let a = a * face;
            // Um respiro de noite em volta: o rosto se separa da galáxia e dos fios.
            let rim = self.outline(i, s);
            self.p.add(egui::Shape::convex_polygon(self.outline(i, Spot { r: s.r + 3.0, ..s }), with_alpha(theme::hex_color("#05070E").unwrap_or(CONTROL), 0.9 * a), Stroke::NONE));
            if let Some(m) = b.r.icon.as_ref().and_then(|icon| portrait(ctx, &store.asset_uri(icon), s, &rim, with_alpha(mix(void(), Color32::WHITE, dim), a))) {
                self.p.add(m);
            }
            let hot = sel == Some(b.r.id) || self.f.hover == Some(i) || self.f.grab.is_some_and(|g| g.0 == i);
            let edge = if hot { Stroke::new(2.0, with_alpha(STAR, a)) } else { Stroke::new(1.5, with_alpha(b.color, a * (0.65 + 0.35 * s.near))) };
            self.p.add(egui::Shape::closed_line(rim, edge));
        }
    }

    /// Contorno do rosto: um círculo, esticado na direção do buraco negro na beira dele.
    fn outline(&self, i: usize, s: Spot) -> Vec<Pos2> {
        rim(s, self.hole, self.f.stretch(i))
    }

    /// Quantas estrelas o buraco negro guarda. Vazio, ele não precisa de nome.
    pub fn hole_name(&self) -> Rect {
        let n = self.f.orbs.iter().filter(|o| o.eaten && !o.off).count();
        if n == 0 {
            return Rect::from_center_size(self.hole, Vec2::splat(self.h * 2.6));
        }
        let txt = format!("buraco negro · {n}");
        let a = 0.85 * self.born() * (1.0 - self.sys) * (1.0 - self.f.dive * 3.0).max(0.0);
        let g = self.p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(mix(FAINT, HOLE, 0.35), a));
        let y = self.h * (1.12 + 2.9) * 1.25 * self.v.flat().max(0.24);
        let r = Rect::from_center_size(self.hole + vec2(0.0, y.max(self.h * 1.3) + 9.0), g.size());
        self.p.galley(r.min, g, STAR);
        r
    }
}

/// O escuro do mergulho: fecha ao chegar no horizonte e abre do outro lado.
pub(super) fn dark(p: &egui::Painter, rect: Rect, f: &Fib) {
    let a = match f.stage {
        Stage::Out(t, true) => 1.0 - smooth((t - 0.54) / 0.46),
        _ => smooth((f.dive - 0.55) / 0.45),
    };
    if a > 0.0 {
        p.rect_filled(rect, 0.0, with_alpha(void(), a));
    }
}

/// O contorno de um rosto: um círculo que estica `e` (0 a 1) na direção de `hole`. O ponto `k` é sempre
/// o do ângulo `k` da tela: o `portrait` recorta a imagem nessa ordem, e assim o rosto fica em pé.
fn rim(s: Spot, hole: Pos2, e: f32) -> Vec<Pos2> {
    let to = hole - s.at;
    let x = if to.length() > 1.0 { to / to.length() } else { vec2(1.0, 0.0) };
    let (long, thin) = (1.0 + 1.3 * e, 1.0 - 0.5 * e);
    (0..RIM)
        .map(|k| {
            let d = Vec2::angled(k as f32 / RIM as f32 * TAU);
            s.at + (x * d.dot(x) * long + x.rot90() * d.dot(x.rot90()) * thin) * s.r
        })
        .collect()
}

/// O rosto recortado no contorno `rim`. `None` enquanto a imagem carrega.
fn portrait(ctx: &egui::Context, uri: &str, s: Spot, rim: &[Pos2], tint: Color32) -> Option<egui::Mesh> {
    let tex = assets::texture(ctx, uri, Vec2::splat(s.r * 2.0), Fit::Cover)?;
    // O maior quadrado da imagem, puxado para o alto dela: é onde está o rosto.
    let (w, h) = (tex.size.x.max(1.0), tex.size.y.max(1.0));
    let side = w.min(h);
    let half = vec2(side / w, side / h) * 0.5;
    let mid = pos2(0.5, (1.0 - 2.0 * half.y) * 0.2 + half.y);
    let mut m = egui::Mesh::with_texture(tex.id);
    let mut put = |pos: Pos2, uv: Pos2| m.vertices.push(egui::epaint::Vertex { pos, uv, color: tint });
    put(s.at, mid);
    for (k, q) in rim.iter().enumerate() {
        put(*q, mid + Vec2::angled(k as f32 / RIM as f32 * TAU) * half);
    }
    let n = rim.len() as u32;
    for k in 0..n {
        m.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    Some(m)
}

/// Um nome a mostrar.
pub(super) struct Name {
    pub i: usize,
    pub sub: String,
    pub sub_color: Color32,
    /// O da estrela em foco: nunca sai.
    pub strong: bool,
}

/// Escreve os nomes embaixo das estrelas (ou em cima, se embaixo não couber). Quem não cabe em lugar
/// nenhum (outro nome ou um rosto no caminho) some aos poucos, e volta do mesmo jeito; `seen` guarda
/// quanto cada um está à vista e de que lado.
pub(super) fn names(sh: &Shot, list: &[Name], seen: &mut HashMap<u32, (f32, bool)>, mut taken: Vec<Rect>, dt: f32) {
    let mut keep: HashMap<u32, (f32, bool)> = HashMap::new();
    for n in list {
        let (s, b) = (sh.spots[n.i], &sh.bodies[n.i]);
        let font = FontId::new(FS_LABEL + if n.strong { 1.0 } else { 0.0 }, if n.strong { theme::strong() } else { egui::FontFamily::Proportional });
        let g = sh.p.layout_no_wrap(loc(&b.r.name).to_owned(), font.clone(), STAR);
        let sg = (!n.sub.is_empty()).then(|| sh.p.layout_no_wrap(n.sub.clone(), FontId::proportional(FS_LABEL - 1.0), STAR));
        let w = g.size().x + sg.as_ref().map_or(0.0, |s| s.size().x + 6.0) + 14.0;
        let place = |up: bool| Rect::from_center_size(s.at + vec2(0.0, (s.r + 15.0) * if up { -1.0 } else { 1.0 }), vec2(w, 20.0));
        let (was, mut up) = seen.get(&b.r.id).copied().unwrap_or((0.0, false));
        let fits = |up: bool| {
            // Quem já está à vista precisa de um pouco mais de aperto para sair: não pisca na beira.
            let near = place(up).expand(if was > 0.5 { -2.0 } else { 3.0 });
            let clash = taken.iter().any(|t| t.intersects(near)) || sh.spots.iter().enumerate().any(|(j, o)| j != n.i && o.r > FACE_FROM && sh.light(j) > 0.2 && near.distance_to_pos(o.at) < o.r * 0.8);
            sh.rect.shrink(4.0).contains_rect(place(up)) && (n.strong || !clash)
        };
        let mut ok = fits(up);
        // O outro lado do retrato, quando este não serve: só troca com o nome já apagado.
        if !ok && (was < 0.05 || dt >= 1.0) && fits(!up) {
            (ok, up) = (true, !up);
        }
        let r = place(up);
        let now = if dt >= 1.0 { f32::from(ok) } else { was + (f32::from(ok) - was) * (1.0 - (-dt * 12.0).exp()) };
        keep.insert(b.r.id, (now, up));
        if ok {
            taken.push(r);
        }
        let a = now * (sh.light(n.i) * 1.6).min(1.0) * (1.0 - sh.sys).powi(3);
        if a < 0.02 {
            continue;
        }
        let edge = if n.strong { with_alpha(STAR, 0.5 * a) } else { with_alpha(LINE, 0.9 * a) };
        sh.p.rect(r, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.82 * a), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let x = r.left() + 7.0;
        let gw = g.size().x;
        sh.p.galley_with_override_text_color(pos2(x, r.center().y - g.size().y / 2.0), g, with_alpha(STAR, a));
        if let Some(sg) = sg {
            sh.p.galley_with_override_text_color(pos2(x + gw + 6.0, r.center().y - sg.size().y / 2.0), sg, with_alpha(mix(MUTED, n.sub_color, 0.55), a));
        }
    }
    *seen = keep;
}

/// Raio do horizonte das constelações na tela (a entrada sai dele e a saída volta a ele).
pub(super) fn core_radius(zoom: f32) -> f32 {
    (CORE_R * zoom.sqrt()).clamp(11.0, 26.0)
}

/// Onde o buraco negro está e o raio dele na tela.
pub(super) fn hole_at(f: &Fib, v: &View, zoom: f32) -> (Pos2, f32) {
    (v.at(Vec2::ZERO, 0.0).0, f.hole_px(v, core_radius(zoom)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACE: Spot = Spot { at: pos2(100.0, 50.0), r: 20.0, near: 1.0, front: true };

    /// O rosto fica em pé onde quer que a estrela esteja em volta do buraco negro.
    #[test]
    fn o_contorno_nao_gira_com_a_estrela() {
        for turn in 0..12 {
            let hole = FACE.at + Vec2::angled(turn as f32 / 12.0 * TAU) * 300.0;
            for (k, q) in rim(FACE, hole, 0.0).iter().enumerate() {
                let want = FACE.at + Vec2::angled(k as f32 / RIM as f32 * TAU) * FACE.r;
                assert!(q.distance(want) < 0.01, "volta {turn}, ponto {k}: {q:?} em vez de {want:?}");
            }
        }
    }

    /// Na beira do buraco negro o rosto estica para ele, sem trocar o alto pelo lado.
    #[test]
    fn na_beira_o_rosto_estica_para_o_buraco_negro() {
        let pts = rim(FACE, FACE.at + vec2(0.0, 300.0), 1.0);
        let (right, down) = (pts[0] - FACE.at, pts[RIM / 4] - FACE.at);
        assert!((right - vec2(FACE.r * 0.5, 0.0)).length() < 0.01, "{right:?}");
        assert!((down - vec2(0.0, FACE.r * 2.3)).length() < 0.01, "{down:?}");
    }
}
