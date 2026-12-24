//! A Galáxia desenhada: a noite, os braços e as estrelas miúdas que passam por eles, os fios de quem
//! joga junto, o buraco negro, os retratos e os nomes.
//!
//! Aqui só se pinta. Onde cada estrela está é conta do `fib`; o que está aceso, e o que cada gesto
//! faz, é do `fib_view`; o gás dos braços é do `gas`.

use super::fib::{spine, Fib, Stage, View, R1};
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

/// Um braço, na ordem de `Fib::arms`: o elemento, quantas pessoas há nele e quanto está aceso (0–1).
pub(super) struct Arm<'a> {
    pub el: &'a Element,
    pub color: Color32,
    pub count: usize,
    pub lit: f32,
    /// O mouse está no nome, ou ele foi escolhido.
    pub hot: bool,
}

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

/// Uma estrela miúda do plano: ângulo, raio (em raios de fora), brilho e o ângulo dela contado a partir
/// da curva do primeiro braço.
struct Speck {
    a: f32,
    r: f32,
    lum: f32,
    from: f32,
}

/// As estrelas miúdas, sorteadas uma vez só.
fn specks() -> &'static [Speck] {
    static S: std::sync::OnceLock<Vec<Speck>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        let mut g = Rng::new(0xF1B);
        let mut one = || {
            let (a, r, lum) = (g.next() * TAU, 0.16 + 0.98 * g.next().powf(0.7), g.next());
            Speck { a, r, lum, from: a - spine(0, 1, r * R1) }
        };
        (0..1300).map(|_| one()).collect()
    })
}

/// O quadro de agora.
pub(super) struct Shot<'a> {
    pub p: &'a egui::Painter,
    pub rect: Rect,
    pub f: &'a Fib,
    pub v: View,
    pub spots: &'a [Spot],
    pub bodies: &'a [Body<'a>],
    pub arms: &'a [Arm<'a>],
    /// Centro e raio do horizonte.
    pub hole: Pos2,
    pub h: f32,
    /// Peso do Céu vivo.
    pub alive: f32,
    /// Peso do sistema da estrela em foco: com ele aberto, os outros recuam.
    pub sys: f32,
    /// O lugar de um ponto da tela com o aro de quem está em cena aberto (`cast::apart`): as estrelas
    /// miúdas cedem junto com os retratos. O gás não: dobrado, viraria um laço.
    pub bend: &'a dyn Fn(Pos2) -> Pos2,
}

impl Shot<'_> {
    /// Opacidade final da estrela.
    pub fn light(&self, i: usize) -> f32 {
        let o = &self.f.orbs[i];
        let back = if self.f.focus == Some(i) { 1.0 } else { 1.0 - 0.9 * self.sys };
        o.alpha * o.lit * self.bodies[i].alpha * back * (1.0 - self.f.sinking()) * self.f.veil()
    }

    /// O que está nos braços: nasce com eles, some primeiro na saída.
    fn born(&self) -> f32 {
        let k = match self.f.stage {
            Stage::Off => 0.0,
            Stage::In(t, _) => smooth((t - 1.3) / 0.5),
            Stage::Out(..) => 1.0 - self.f.sinking(),
            _ => 1.0,
        };
        k * self.f.veil()
    }

    /// Quanto o gás aparece agora: nasce com os braços e recua com o sistema de alguém aberto.
    pub fn gas(&self) -> f32 {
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

    /// O bojo e as estrelas miúdas. Elas correm mais que os braços e acendem, na cor dele, ao passar por
    /// um: é assim que um braço de verdade brilha, e é nelas que se vê uma onda passar.
    pub fn disc(&self) {
        let (f, w, n) = (self.f, self.gas(), self.arms.len());
        if w <= 0.01 || n == 0 {
            return;
        }
        let (front, twist) = f.unfurl();
        let warm = mix(HOLE, STAR, 0.35);
        let haze = vec2(1.0, self.v.flat().max(0.2)) * (R1 * self.v.s * f.squeeze());
        radial(self.p, self.hole, haze * 0.66, with_alpha(warm, 0.08 * w));
        radial(self.p, self.hole, haze * 0.32, with_alpha(warm, 0.2 * w));
        let size = self.v.s.sqrt().clamp(0.7, 1.8);
        let turned = f.turned();
        let gap = TAU / n as f32;
        let mut m = egui::Mesh::default();
        for s in &specks()[..if f.small { 600 } else { 1300 }] {
            let seen = smooth((front - s.r) / 0.15);
            if seen <= 0.0 {
                continue;
            }
            // Voltas inteiras a mais que a galáxia: no fim da volta dela, nada salta.
            let ahead = turned * if s.r < 0.45 { 3.0 } else { 2.0 };
            let q = Vec2::angled(s.a + ahead) * (s.r * R1 * f.squeeze());
            let (at, scale) = self.v.at(q, f.lift(q));
            let at = (self.bend)(at);
            if !self.rect.contains(at) {
                continue;
            }
            // O braço mais perto dali e o quanto ela está dentro dele.
            let x = (s.from + ahead - turned + twist * s.r) / gap;
            let arm = &self.arms[(x.round() as i32).rem_euclid(n as i32) as usize];
            let off = (x - x.round()) * gap * 1.5;
            let hit = (-(off / 0.42) * (off / 0.42)).exp() * arm.lit.min(1.3);
            let a = (0.05 + 0.3 * s.lum * s.lum) * (0.3 + 1.7 * hit) * (0.6 + 0.4 * self.v.depth(scale));
            let col = mix(mix(warm, STAR, 0.5), arm.color, 0.6 * hit.min(1.0) * smooth((s.r - 0.2) / 0.3));
            m.add_colored_rect(Rect::from_center_size(at, Vec2::splat((0.9 + 0.9 * s.lum) * size)), with_alpha(col, (a * w * seen).min(1.0)));
        }
        self.p.add(m);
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

    /// O nome de cada braço, escrito na curva dele, entre um braço e o outro. Quando o lugar fica tapado
    /// (um painel, a beira da tela), o nome some e reaparece noutro ponto do mesmo braço.
    pub fn arm_names(&self, ui: &egui::Ui, store: &Store, tags: &mut Vec<Tag>, blocked: &[Rect], dt: f32) {
        tags.resize_with(self.arms.len(), Tag::default);
        let show = self.born() * smooth((self.f.unfurl().0 - 1.1) / 0.25) * (1.0 - self.sys).powi(2);
        for (i, (arm, tag)) in self.arms.iter().zip(tags.iter_mut()).enumerate() {
            let text = Curved::new(self.p, loc(&arm.el.name), arm.count, if self.f.small { FS_LABEL - 1.0 } else { FS_CONTROL });
            let ok = |line: &[Pos2]| {
                line.iter().all(|q| self.rect.shrink(16.0).contains(*q) && !blocked.iter().any(|b| b.expand(12.0).contains(*q)) && !self.spots.iter().enumerate().any(|(j, s)| self.light(j) > 0.1 && s.at.distance(*q) < s.r + 9.0))
            };
            let line = |slot: usize| self.along(i, SLOTS[slot], text.wide);
            let mut now = line(tag.slot);
            let fits = arm.count > 0 && ok(&now);
            if !fits && tag.a < 0.02 {
                if let Some((slot, l)) = (0..SLOTS.len()).map(|s| (s, line(s))).find(|(_, l)| ok(l)) {
                    (tag.slot, now) = (slot, l);
                }
            }
            tag.a += (f32::from(fits) - tag.a) * (1.0 - (-dt * 7.0).exp());
            let a = tag.a * show * (0.25 + 0.75 * arm.lit).min(1.0);
            tag.line = if fits && a > 0.2 { now.clone() } else { vec![] };
            if a > 0.02 {
                let col = if arm.hot { STAR } else { mix(arm.color, STAR, 0.45) };
                text.paint(ui, self.p, store, arm.el, &now, with_alpha(col, a), a);
            }
        }
    }

    /// `wide` pontos de tela na curva do braço em volta do lugar `slot`, da esquerda para a direita.
    fn along(&self, arm: usize, (r, off): (f32, f32), wide: f32) -> Vec<Pos2> {
        let at = |r: f32| self.v.at(self.f.on_arm(arm, r, off), 0.0).0;
        let mid = r * R1;
        // Um lado e o outro, em passos curtos, até ter a largura do nome.
        let walk = |sign: f32| {
            let (mut out, mut len, mut r) = (vec![at(mid)], 0.0, mid);
            while len < wide / 2.0 && out.len() < 60 {
                let last = out[out.len() - 1];
                r += sign * 1.2 / self.v.s.max(0.05);
                let q = at(r);
                let d = q.distance(last);
                len += d;
                out.push(if len > wide / 2.0 && d > 0.0 { last + (q - last) * (1.0 - (len - wide / 2.0) / d) } else { q });
            }
            out
        };
        let mut line = walk(-1.0);
        line.reverse();
        line.extend(walk(1.0).into_iter().skip(1));
        if line[line.len() - 1].x < line[0].x {
            line.reverse();
        }
        line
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
    /// está no disco tinge um terço dos grãos com a sua cor.
    pub fn black_hole(&self) {
        let (p, f, c, h, w) = (self.p, self.f, self.hole, self.h, self.f.veil());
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
        radial(p, c, Vec2::splat(h * 7.0), with_alpha(void(), 0.5 * w));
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
            // Um respiro de noite em volta: o rosto se separa do gás e dos fios.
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
        let e = self.f.stretch(i);
        let to = self.hole - s.at;
        let x = if to.length() > 1.0 { to / to.length() } else { vec2(1.0, 0.0) };
        let (long, thin) = (1.0 + 1.3 * e, 1.0 - 0.5 * e);
        (0..RIM)
            .map(|k| {
                let d = Vec2::angled(k as f32 / RIM as f32 * TAU);
                s.at + (x * d.x * long + x.rot90() * d.y * thin) * s.r
            })
            .collect()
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

/// Onde o nome de um braço pode ficar: distância do centro (em raios de fora) e afastamento da curva.
const SLOTS: [(f32, f32); 6] = [(0.86, 62.0), (0.72, 52.0), (0.97, 64.0), (0.58, 44.0), (0.86, -56.0), (0.72, -48.0)];

/// O nome de um braço, entre um quadro e outro.
#[derive(Clone, Default)]
pub(super) struct Tag {
    /// Qual dos [`SLOTS`], e quanto o nome está à vista.
    slot: usize,
    a: f32,
    /// A linha em que ele está escrito (vazia = fora da vista): é onde o mouse o encontra.
    pub line: Vec<Pos2>,
}

/// Um texto que segue uma curva, com o ícone do elemento na frente e a conta de pessoas no fim.
struct Curved {
    font: FontId,
    /// Cada letra, o meio dela na linha e se é da conta.
    chars: Vec<(char, f32, bool)>,
    wide: f32,
}

/// O ícone do elemento e o espaço até a primeira letra.
const MARK: f32 = 17.0;
const MARK_GAP: f32 = 6.0;

impl Curved {
    fn new(p: &egui::Painter, name: &str, count: usize, size: f32) -> Self {
        let font = FontId::new(size, theme::strong());
        let text = format!("{name}  {count}");
        let g = p.layout_no_wrap(text, font.clone(), STAR);
        let own = name.chars().count();
        let row = g.rows.first();
        let chars = row.into_iter().flat_map(|r| r.row.glyphs.iter()).enumerate().map(|(k, gl)| (gl.chr, MARK + MARK_GAP + gl.pos.x + gl.advance_width / 2.0, k >= own)).collect();
        Curved { font, chars, wide: MARK + MARK_GAP + g.size().x }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, ui: &egui::Ui, p: &egui::Painter, store: &Store, el: &Element, line: &[Pos2], col: Color32, a: f32) {
        // O ponto a `x` do começo da linha e a direção dela ali.
        let on = |x: f32| {
            let mut left = x;
            for w in line.windows(2) {
                let (d, l) = (w[1] - w[0], w[0].distance(w[1]));
                if left <= l {
                    return w[0] + d * (left / l.max(1e-3));
                }
                left -= l;
            }
            line[line.len() - 1]
        };
        if let Some(icon) = &el.icon {
            super::super::paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(on(MARK / 2.0), Vec2::splat(MARK)), with_alpha(Color32::WHITE, a));
        }
        for (ch, x, count) in self.chars.iter().filter(|c| !c.0.is_whitespace()) {
            let dir = (on(x + 5.0) - on(x - 5.0)).angle();
            let g = p.layout_no_wrap(ch.to_string(), self.font.clone(), STAR);
            let pos = on(*x) - egui::emath::Rot2::from_angle(dir) * (g.size() / 2.0);
            let put = |d: Vec2, c: Color32| {
                p.add(egui::epaint::TextShape::new(pos + d, g.clone(), c).with_angle(dir).with_override_text_color(c));
            };
            put(vec2(0.0, 1.2), with_alpha(void(), 0.8 * a));
            put(Vec2::ZERO, if *count { with_alpha(MUTED, a) } else { col });
        }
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
