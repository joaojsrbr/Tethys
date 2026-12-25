//! Os vínculos entre ossos: cinemática inversa (o braço que alcança um alvo), cópia de transformação
//! e trajetória (a fita que segue uma curva). E a ordem em que tudo é calculado.

use crate::affine::{wrap, wrap_deg, Affine, Inherit, Local};
use crate::data::{Points, Scene, Shape, Step};
use crate::mesh::world_point;

/// Um ou dois ossos apontando para um alvo.
pub struct Ik {
    pub bones: Vec<usize>,
    pub target: usize,
    pub mix: f32,
    pub soft: f32,
    pub bend: f32,
    pub compress: bool,
    pub stretch: bool,
    pub uniform: bool,
}

/// Ossos que copiam parte da transformação de outro.
pub struct Transform {
    pub bones: Vec<usize>,
    pub target: usize,
    pub local: bool,
    pub relative: bool,
    /// Giro, x, y, escala x, escala y, inclinação.
    pub offset: [f32; 6],
    pub mix: [f32; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathSpacing {
    Length,
    Fixed,
    Percent,
    Proportional,
}

/// Ossos distribuídos ao longo de uma curva.
pub struct Path {
    pub bones: Vec<usize>,
    pub slot: usize,
    pub percent_at: bool,
    pub gap_mode: PathSpacing,
    /// Cada osso aponta para o próximo (senão, segue a tangente).
    pub chain: bool,
    pub chain_scale: bool,
    pub turn: f32,
    pub at: f32,
    pub gap: f32,
    /// Giro, x, y.
    pub mix: [f32; 3],
}

/// Ossos e vínculos na ordem em que dependem uns dos outros: um vínculo vem depois dos ossos que ele
/// lê, e tudo o que está abaixo dos ossos que ele move é calculado de novo depois dele.
pub fn steps(s: &Scene, order: &[Step]) -> Vec<Step> {
    let mut kids = vec![vec![]; s.bones.len()];
    for (i, b) in s.bones.iter().enumerate() {
        if let Some(p) = b.parent {
            kids[p].push(i);
        }
    }
    let mut o = Order { s, kids, done: vec![false; s.bones.len()], out: vec![] };
    for step in order {
        match *step {
            Step::Bone(_) => {}
            Step::Ik(i) => {
                let c = &s.ik[i];
                o.need(c.target);
                o.need(c.bones[0]);
                let last = *c.bones.last().unwrap_or(&c.bones[0]);
                if c.bones.len() > 1 {
                    o.need(last);
                }
                o.out.push(*step);
                o.redo_below(c.bones[0]);
                if c.bones.len() > 1 {
                    o.done[last] = true;
                }
            }
            Step::Transform(i) => {
                let c = &s.transform[i];
                o.need(c.target);
                for &b in &c.bones {
                    o.need(b);
                }
                o.moves(*step, &c.bones);
            }
            Step::Path(i) => {
                let c = &s.path[i];
                o.need(s.slots[c.slot].bone);
                for b in path_bones(s, c.slot) {
                    o.need(b);
                }
                for &b in &c.bones {
                    o.need(b);
                }
                o.moves(*step, &c.bones);
            }
        }
    }
    for b in 0..s.bones.len() {
        o.need(b);
    }
    o.out
}

/// Ossos que puxam os vértices da trajetória de uma camada.
fn path_bones(s: &Scene, slot: usize) -> Vec<usize> {
    let Some(a) = s.slots[slot].shown.map(|a| &s.attachments[a]) else { return vec![] };
    match &a.points {
        Points::Weighted { by, .. } => {
            let mut v: Vec<usize> = by.iter().map(|w| w.0 as usize).collect();
            v.sort_unstable();
            v.dedup();
            v
        }
        Points::Fixed(_) => vec![],
    }
}

struct Order<'a> {
    s: &'a Scene,
    kids: Vec<Vec<usize>>,
    done: Vec<bool>,
    out: Vec<Step>,
}

impl Order<'_> {
    fn need(&mut self, b: usize) {
        // Sobe até o ancestral já calculado e desce de volta.
        let mut chain = vec![];
        let mut at = Some(b);
        while let Some(i) = at.filter(|i| !self.done[*i]) {
            chain.push(i);
            at = self.s.bones[i].parent;
        }
        for i in chain.into_iter().rev() {
            self.done[i] = true;
            self.out.push(Step::Bone(i));
        }
    }

    fn redo_below(&mut self, b: usize) {
        let mut stack = self.kids[b].clone();
        while let Some(i) = stack.pop() {
            if self.done[i] {
                self.done[i] = false;
                stack.extend(&self.kids[i]);
            }
        }
    }

    fn moves(&mut self, step: Step, bones: &[usize]) {
        self.out.push(step);
        for &b in bones {
            self.redo_below(b);
        }
        for &b in bones {
            self.done[b] = true;
        }
    }
}

/// Os ossos no meio do cálculo: matriz no mundo e pose local em uso (já com o que os vínculos
/// mexeram).
#[derive(Default)]
pub struct Rig {
    pub world: Vec<Affine>,
    pub local: Vec<Local>,
}

impl Rig {
    fn parent(&self, s: &Scene, b: usize) -> Option<Affine> {
        s.bones[b].parent.map(|p| self.world[p])
    }

    /// Põe o osso na pose local `l`.
    pub fn place(&mut self, s: &Scene, b: usize, l: Local) {
        self.world[b] = Affine::child(self.parent(s, b).as_ref(), &l, s.bones[b].inherit);
        self.local[b] = l;
    }

    /// A matriz do osso mudou direto: refaz a pose local correspondente.
    fn settle(&mut self, s: &Scene, b: usize) {
        self.local[b] = self.world[b].local_in(self.parent(s, b).as_ref());
    }

    // --- Cinemática inversa -------------------------------------------------

    pub fn ik(&mut self, s: &Scene, c: &Ik, v: &IkNow) {
        if v.mix == 0.0 {
            return;
        }
        let t = self.world[c.target];
        match c.bones[..] {
            [b] => self.aim(s, b, (t.tx, t.ty), v.compress, v.stretch, c.uniform, v.mix),
            [a, b] => self.reach(s, a, b, (t.tx, t.ty), v, c.uniform),
            _ => {}
        }
    }

    /// Um osso só: gira para apontar ao alvo e, se pode, muda de tamanho para tocá-lo.
    #[allow(clippy::too_many_arguments)]
    fn aim(&mut self, s: &Scene, b: usize, t: (f32, f32), compress: bool, stretch: bool, uniform: bool, mix: f32) {
        let bone = &s.bones[b];
        let mut l = self.local[b];
        let mut p = self.parent(s, b).unwrap_or(Affine::ID);
        let free = (t.0 - self.world[b].tx, t.1 - self.world[b].ty);
        let mut turn = 0.0;
        if bone.inherit == Inherit::NoRotation {
            // Mesma base sem giro que o osso usa.
            let k = p.det().abs() / (p.xx * p.xx + p.xy * p.xy).max(1e-4);
            (p.yx, p.yy) = (-p.xy * k, p.xx * k);
            turn = p.xy.atan2(p.xx).to_degrees();
        }
        let d = match bone.inherit {
            Inherit::Translation => free,
            _ => p.inverse_apply(t.0, t.1).map_or((0.0, 0.0), |(x, y)| (x - l.x, y - l.y)),
        };
        let mut r = d.1.atan2(d.0).to_degrees() + turn - l.kx - l.rot;
        if l.sx < 0.0 {
            r += 180.0;
        }
        if compress || stretch {
            let d = if matches!(bone.inherit, Inherit::NoScale | Inherit::NoScaleOrReflection) { free } else { d };
            let (len, dist) = (bone.length * l.sx, d.0.hypot(d.1));
            if len > 1e-4 && ((compress && dist < len) || (stretch && dist > len)) {
                let k = (dist / len - 1.0) * mix + 1.0;
                l.sx *= k;
                if uniform {
                    l.sy *= k;
                }
            }
        }
        l.rot += wrap_deg(r) * mix;
        self.place(s, b, l);
    }

    /// Dois ossos (braço e antebraço): a lei dos cossenos dá a dobra; o que sobra gira o primeiro.
    fn reach(&mut self, s: &Scene, a: usize, b: usize, t: (f32, f32), v: &IkNow, uniform: bool) {
        let (mut la, lb) = (self.local[a], self.local[b]);
        let (sax, say, sbx) = (la.sx.abs(), la.sy.abs(), lb.sx.abs());
        let flip = if (la.sx < 0.0) != (la.sy < 0.0) { -1.0 } else { 1.0 };
        let (turn_a, turn_b) = (if la.sx < 0.0 { 180.0 } else { 0.0 }, if lb.sx < 0.0 { 180.0 } else { 0.0 });
        let even = (sax - say).abs() <= 1e-4;
        // Com a escala do primeiro osso desigual, a junta é tratada como se estivesse no eixo dele.
        let joint = if even && !v.stretch { (lb.x, lb.y) } else { (lb.x, 0.0) };
        let g = self.parent(s, a).unwrap_or(Affine::ID);
        let (jx, jy) = self.world[a].apply(joint.0, joint.1);
        let in_g = |x: f32, y: f32| g.inverse_apply(x, y).unwrap_or((0.0, 0.0));
        let j = in_g(jx, jy);
        let l1 = (j.0 - la.x).hypot(j.1 - la.y);
        let l2 = s.bones[b].length * sbx;
        if l1 < 1e-4 {
            self.aim(s, a, t, false, v.stretch, false, v.mix);
            self.place(s, b, Local { x: joint.0, y: joint.1, rot: 0.0, ..lb });
            return;
        }
        let e = in_g(t.0, t.1);
        let (mut tx, mut ty) = (e.0 - la.x, e.1 - la.y);
        let mut dist = tx.hypot(ty);
        if v.soft != 0.0 && dist > 0.0 {
            // Perto do limite, o alvo recua um pouco: o membro nunca trava esticado de repente.
            let soft = v.soft * sax * (sbx + 1.0) * 0.5;
            let over = dist - l1 - l2 * sax + soft;
            if over > 0.0 {
                let p = (over / (soft * 2.0)).min(1.0) - 1.0;
                let back = (over - soft * (1.0 - p * p)) / dist;
                tx -= back * tx;
                ty -= back * ty;
                dist = tx.hypot(ty);
            }
        }
        // A ponta do segundo osso descreve uma elipse em volta da junta: (l1 + ra·cos, rb·sen).
        // Procura o cosseno em que ela fica à distância `dist`.
        let (ra, rb) = (l2 * sax, l2 * if even { sax } else { say });
        let (qa, qb, qc) = (ra * ra - rb * rb, 2.0 * l1 * ra, l1 * l1 + rb * rb - dist * dist);
        let cos = if qa.abs() <= 1e-4 * ra * ra || qa == 0.0 {
            -qc / qb
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            let roots = (disc >= 0.0).then(|| {
                let q = -0.5 * (qb + disc.sqrt().copysign(qb));
                [q / qa, qc / q]
            });
            let good = roots.into_iter().flatten().filter(|c| c.abs() <= 1.0).min_by(|x, y| (l1 + ra * x).abs().total_cmp(&(l1 + ra * y).abs()));
            good.unwrap_or(if dist > l1 { 1.0 } else { -1.0 })
        };
        let fold = if cos >= 1.0 {
            if v.stretch && even {
                let k = (dist / (l1 + ra) - 1.0) * v.mix + 1.0;
                la.sx *= k;
                if uniform {
                    la.sy *= k;
                }
            }
            0.0
        } else {
            cos.max(-1.0).acos() * v.bend
        };
        let swing = ty.atan2(tx) - (rb * fold.sin()).atan2(l1 + ra * fold.cos());
        let lean = joint.1.atan2(joint.0) * flip;
        let ta = wrap_deg((swing - lean).to_degrees() + turn_a - la.rot);
        self.place(s, a, Local { rot: la.rot + ta * v.mix, kx: 0.0, ky: 0.0, ..la });
        let tb = wrap_deg(((fold + lean).to_degrees() - lb.kx) * flip + turn_b - lb.rot);
        self.place(s, b, Local { x: joint.0, y: joint.1, rot: lb.rot + tb * v.mix, ..lb });
    }

    // --- Cópia de transformação ---------------------------------------------

    pub fn transform(&mut self, s: &Scene, c: &Transform, mix: &[f32; 6]) {
        if mix.iter().all(|m| *m == 0.0) {
            return;
        }
        for &b in &c.bones {
            if c.local {
                self.copy_local(s, b, c, mix);
            } else {
                self.copy_world(s, b, c, mix);
            }
        }
    }

    fn copy_local(&mut self, s: &Scene, b: usize, c: &Transform, mix: &[f32; 6]) {
        let (t, o, mut l) = (self.local[c.target], &c.offset, self.local[b]);
        if c.relative {
            l.rot += (t.rot + o[0]) * mix[0];
            l.x += (t.x + o[1]) * mix[1];
            l.y += (t.y + o[2]) * mix[2];
            l.sx *= (t.sx - 1.0 + o[3]) * mix[3] + 1.0;
            l.sy *= (t.sy - 1.0 + o[4]) * mix[4] + 1.0;
            l.ky += (t.ky + o[5]) * mix[5];
        } else {
            l.rot += wrap_deg(t.rot - l.rot + o[0]) * mix[0];
            l.x += (t.x - l.x + o[1]) * mix[1];
            l.y += (t.y - l.y + o[2]) * mix[2];
            l.sx += (t.sx - l.sx + o[3]) * mix[3];
            l.sy += (t.sy - l.sy + o[4]) * mix[4];
            l.ky += wrap_deg(t.ky - l.ky + o[5]) * mix[5];
        }
        self.place(s, b, l);
    }

    fn copy_world(&mut self, s: &Scene, b: usize, c: &Transform, mix: &[f32; 6]) {
        let (t, o) = (self.world[c.target], &c.offset);
        let mut m = self.world[b];
        let mirror = if t.det() > 0.0 { 1.0 } else { -1.0 };
        let angle = |x: f32, y: f32| y.atan2(x);
        if mix[0] != 0.0 {
            let r = angle(t.xx, t.xy) + o[0].to_radians() * mirror - if c.relative { 0.0 } else { angle(m.xx, m.xy) };
            m.rotate(wrap(r) * mix[0]);
        }
        if mix[1] != 0.0 || mix[2] != 0.0 {
            let (x, y) = t.apply(o[1], o[2]);
            m.tx += (x - if c.relative { 0.0 } else { m.tx }) * mix[1];
            m.ty += (y - if c.relative { 0.0 } else { m.ty }) * mix[2];
        }
        // Fator de escala de um eixo do osso rumo ao do alvo.
        let grow = |own: f32, target: f32, off: f32, mix: f32| {
            if c.relative {
                (target - 1.0 + off) * mix + 1.0
            } else if own != 0.0 {
                (own + (target - own + off) * mix) / own
            } else {
                own
            }
        };
        if mix[3] != 0.0 {
            let k = grow(m.xx.hypot(m.xy), t.xx.hypot(t.xy), o[3], mix[3]);
            m.xx *= k;
            m.xy *= k;
        }
        if mix[4] != 0.0 {
            let k = grow(m.yx.hypot(m.yy), t.yx.hypot(t.yy), o[4], mix[4]);
            m.yx *= k;
            m.yy *= k;
        }
        if mix[5] != 0.0 {
            // Só o eixo y muda: a abertura entre os eixos vai para a do alvo.
            let own = angle(m.yx, m.yy);
            let open = angle(t.yx, t.yy) - angle(t.xx, t.xy);
            let k = o[5].to_radians() * mirror;
            let r = if c.relative { wrap(open) - std::f32::consts::FRAC_PI_2 + k } else { wrap(open - (own - angle(m.xx, m.xy))) + k };
            let (s, c) = (own + r * mix[5]).sin_cos();
            let len = m.yx.hypot(m.yy);
            (m.yx, m.yy) = (c * len, s * len);
        }
        self.world[b] = m;
        self.settle(s, b);
    }

    // --- Trajetória -----------------------------------------------------------

    pub fn path(&mut self, s: &Scene, c: &Path, shown: Option<usize>, deform: &[f32], v: &PathNow) {
        let Some(a) = shown.map(|a| &s.attachments[a]) else { return };
        let Shape::Path { closed, even, lengths } = &a.shape else { return };
        if v.mix.iter().all(|m| *m == 0.0) || a.points.len() < 6 {
            return;
        }
        let bone = s.slots[c.slot].bone;
        let pts: Vec<(f32, f32)> = (0..a.points.len()).map(|i| world_point(&self.world, bone, &a.points, deform, i)).collect();
        let curve = Track::new(&pts, *closed, *even, lengths);

        // Tamanho de cada osso no mundo e o espaço até o próximo.
        let n = c.bones.len() + c.chain as usize;
        let sizes: Vec<f32> = c.bones.iter().map(|&b| s.bones[b].length * self.world[b].xx.hypot(self.world[b].xy)).collect();
        let mut gaps = vec![0.0; n];
        for (g, (&b, size)) in gaps[1..].iter_mut().zip(c.bones.iter().zip(&sizes)) {
            let rest = s.bones[b].length;
            *g = match c.gap_mode {
                PathSpacing::Percent => v.gap * curve.length,
                _ if rest < 1e-5 => v.gap,
                PathSpacing::Length => (rest + v.gap) * size / rest,
                PathSpacing::Fixed => v.gap * size / rest,
                PathSpacing::Proportional => *size,
            };
        }
        if c.gap_mode == PathSpacing::Proportional {
            let sum: f32 = gaps.iter().sum();
            if sum > 0.0 {
                gaps.iter_mut().for_each(|g| *g *= v.gap * curve.length / sum);
            }
        }
        let mut at = v.at * if c.percent_at { curve.length } else { 1.0 };
        let spots: Vec<(f32, f32, f32)> = gaps
            .iter()
            .map(|g| {
                at += g;
                curve.at(at)
            })
            .collect();

        let tip = c.chain && !c.chain_scale && c.turn == 0.0;
        let slot_det = self.world[bone].det();
        let turn = c.turn.to_radians() * if slot_det > 0.0 { 1.0 } else { -1.0 };
        let (mut x, mut y) = (spots[0].0, spots[0].1);
        for (i, &b) in c.bones.iter().enumerate() {
            let mut m = self.world[b];
            m.tx += (x - m.tx) * v.mix[1];
            m.ty += (y - m.ty) * v.mix[2];
            let next = spots.get(i + 1).copied().unwrap_or(spots[i]);
            let (dx, dy) = (next.0 - x, next.1 - y);
            if c.chain_scale && sizes[i] != 0.0 {
                let k = (dx.hypot(dy) / sizes[i] - 1.0) * v.mix[0] + 1.0;
                m.xx *= k;
                m.xy *= k;
            }
            (x, y) = (next.0, next.1);
            if v.mix[0] > 0.0 {
                let dir = if !c.chain {
                    spots[i].2
                } else if gaps[i + 1] == 0.0 {
                    next.2
                } else {
                    dy.atan2(dx)
                };
                let mut r = dir - m.xy.atan2(m.xx);
                if tip {
                    // Com mistura parcial, o próximo osso parte da ponta deste, não da curva.
                    let (sin, cos) = r.sin_cos();
                    let len = s.bones[b].length;
                    x += (len * (cos * m.xx - sin * m.xy) - dx) * v.mix[0];
                    y += (len * (sin * m.xx + cos * m.xy) - dy) * v.mix[0];
                } else {
                    r += turn;
                }
                m.rotate(wrap(r) * v.mix[0]);
            }
            self.world[b] = m;
            self.settle(s, b);
        }
    }
}

/// Valores animados de uma cinemática.
#[derive(Clone, Copy)]
pub struct IkNow {
    pub mix: f32,
    pub soft: f32,
    pub bend: f32,
    pub compress: bool,
    pub stretch: bool,
}

/// Valores animados de uma trajetória.
#[derive(Clone, Copy)]
pub struct PathNow {
    pub at: f32,
    pub gap: f32,
    pub mix: [f32; 3],
}

/// A curva no mundo: cúbicas ligadas, com o comprimento acumulado de cada uma.
struct Track {
    curves: Vec<[(f32, f32); 4]>,
    ends: Vec<f32>,
    length: f32,
    closed: bool,
    /// Andar por comprimento de verdade (senão, em proporção dentro de cada trecho).
    even: bool,
}

/// Trechos retos por cúbica na medida do comprimento.
const CUTS: usize = 24;

impl Track {
    /// Cada nó são três pontos: chegada, nó, saída.
    fn new(p: &[(f32, f32)], closed: bool, even: bool, lengths: &[f32]) -> Track {
        let knots = p.len() / 3;
        let n = if closed { knots } else { knots - 1 };
        let curves: Vec<_> = (0..n)
            .map(|i| {
                let j = (i + 1) % knots;
                [p[i * 3 + 1], p[i * 3 + 2], p[j * 3], p[j * 3 + 1]]
            })
            .collect();
        let ends: Vec<f32> = if even || lengths.len() < n {
            let mut sum = 0.0;
            curves
                .iter()
                .map(|c| {
                    let mut a = c[0];
                    for k in 1..=CUTS {
                        let b = cubic(c, k as f32 / CUTS as f32);
                        sum += (b.0 - a.0).hypot(b.1 - a.1);
                        a = b;
                    }
                    sum
                })
                .collect()
        } else {
            lengths[..n].to_vec()
        };
        let length = ends.last().copied().unwrap_or(0.0);
        Track { curves, ends, length, closed, even }
    }

    /// Ponto e direção (rad) a `d` do começo. Fora de uma curva aberta, segue reto pela ponta.
    fn at(&self, d: f32) -> (f32, f32, f32) {
        let mut d = d;
        if self.closed && self.length > 0.0 {
            d = d.rem_euclid(self.length);
        } else if d < 0.0 {
            let c = &self.curves[0];
            let r = heading(c, 0.0);
            return (c[0].0 + d * r.cos(), c[0].1 + d * r.sin(), r);
        } else if d > self.length {
            let c = &self.curves[self.curves.len() - 1];
            let r = heading(c, 1.0);
            let over = d - self.length;
            return (c[3].0 + over * r.cos(), c[3].1 + over * r.sin(), r);
        }
        let i = self.ends.partition_point(|e| *e < d).min(self.curves.len() - 1);
        let from = if i == 0 { 0.0 } else { self.ends[i - 1] };
        let c = &self.curves[i];
        let span = self.ends[i] - from;
        let mut u = if span > 0.0 { (d - from) / span } else { 0.0 };
        if self.even {
            u = self.along(c, d - from);
        }
        let p = cubic(c, u);
        (p.0, p.1, heading(c, u))
    }

    /// Parâmetro da cúbica a `d` do começo dela, medido pelo comprimento.
    fn along(&self, c: &[(f32, f32); 4], d: f32) -> f32 {
        let (mut a, mut sum) = (c[0], 0.0);
        for k in 1..=CUTS {
            let b = cubic(c, k as f32 / CUTS as f32);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            if sum + len >= d && len > 0.0 {
                return (k as f32 - 1.0 + (d - sum) / len) / CUTS as f32;
            }
            sum += len;
            a = b;
        }
        1.0
    }
}

fn cubic(c: &[(f32, f32); 4], u: f32) -> (f32, f32) {
    let w = 1.0 - u;
    let k = [w * w * w, 3.0 * w * w * u, 3.0 * w * u * u, u * u * u];
    let sum = |f: fn(&(f32, f32)) -> f32| c.iter().zip(k).map(|(p, k)| f(p) * k).sum::<f32>();
    (sum(|p| p.0), sum(|p| p.1))
}

/// Direção da cúbica no ponto `u` (com o puxador colado no nó, olha para o ponto seguinte).
fn heading(c: &[(f32, f32); 4], u: f32) -> f32 {
    let w = 1.0 - u;
    let k = [w * w, 2.0 * w * u, u * u];
    let mut d = (0.0, 0.0);
    for i in 0..3 {
        d.0 += (c[i + 1].0 - c[i].0) * k[i];
        d.1 += (c[i + 1].1 - c[i].1) * k[i];
    }
    if d.0.hypot(d.1) < 1e-5 {
        let (a, b) = if u < 0.5 { (c[0], c[2]) } else { (c[1], c[3]) };
        d = (b.0 - a.0, b.1 - a.1);
    }
    d.1.atan2(d.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curva_reta_anda_pelo_comprimento() {
        // Uma reta de 0 a 30 com os puxadores amontoados no começo.
        let p = [(0.0, 0.0), (0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (30.0, 0.0), (30.0, 0.0)];
        let t = Track::new(&p, false, true, &[]);
        assert!((t.length - 30.0).abs() < 1e-3);
        for d in [0.0, 7.0, 15.0, 29.0] {
            assert!((t.at(d).0 - d).abs() < 0.05, "{d} {:?}", t.at(d));
        }
        // Além das pontas, segue reto.
        assert!((t.at(-5.0).0 + 5.0).abs() < 1e-3);
        assert!((t.at(40.0).0 - 40.0).abs() < 1e-3);
    }
}
