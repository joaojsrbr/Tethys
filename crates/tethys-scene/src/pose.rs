//! A cena num instante: valores animados, ossos no mundo, camadas e ordem de pintura.

use crate::constraints::{IkNow, PathNow, Rig};
use crate::data::{BoneTrack, Scene, Step, Track};
use crate::keys::Spot;

#[derive(Clone, Default)]
pub(crate) struct SlotNow {
    pub color: [f32; 4],
    pub shown: Option<usize>,
    /// Diferenças (dx, dy) por ponto da malha à mostra; vazio = nenhuma.
    pub deform: Vec<f32>,
    /// Imagem da sequência, se ela está rodando.
    pub frame: Option<usize>,
}

/// Tudo o que muda com o tempo. A memória é reaproveitada de um quadro para o outro.
#[derive(Default)]
pub struct Pose {
    pub(crate) rig: Rig,
    pub(crate) slots: Vec<SlotNow>,
    pub(crate) order: Vec<u16>,
    ik: Vec<IkNow>,
    transform: Vec<[f32; 6]>,
    path: Vec<PathNow>,
}

impl Pose {
    /// Leva a cena ao instante `t` (s) da animação, que se repete.
    pub fn seek(&mut self, s: &Scene, animation: usize, t: f32) {
        self.rest(s);
        if let Some(a) = s.animations.get(animation) {
            let t = if a.duration > 0.0 { t.rem_euclid(a.duration) } else { 0.0 };
            for k in &a.tracks {
                self.apply(s, k, t);
            }
        }
        // A pose animada é o ponto de partida; os vínculos mexem nela pelo caminho, e um osso
        // calculado de novo guarda o que eles mudaram.
        for step in &s.steps {
            match *step {
                Step::Bone(b) => self.rig.place(s, b, self.rig.local[b]),
                Step::Ik(i) => self.rig.ik(s, &s.ik[i], &self.ik[i]),
                Step::Transform(i) => self.rig.transform(s, &s.transform[i], &self.transform[i]),
                Step::Path(i) => {
                    let slot = &self.slots[s.path[i].slot];
                    self.rig.path(s, &s.path[i], slot.shown, &slot.deform, &self.path[i]);
                }
            }
        }
    }

    /// Onde está um osso agora.
    pub fn bone(&self, b: usize) -> (f32, f32) {
        self.rig.world.get(b).map_or((0.0, 0.0), |m| (m.tx, m.ty))
    }

    /// Volta à pose de base.
    fn rest(&mut self, s: &Scene) {
        self.rig.local.clear();
        self.rig.local.extend(s.bones.iter().map(|b| b.setup));
        self.rig.world.resize(s.bones.len(), crate::affine::Affine::ID);
        self.slots.resize(s.slots.len(), SlotNow::default());
        for (now, slot) in self.slots.iter_mut().zip(&s.slots) {
            now.color = slot.color;
            now.shown = slot.shown;
            now.deform.clear();
            now.frame = None;
        }
        self.order.clear();
        self.order.extend(0..s.slots.len() as u16);
        self.ik.clear();
        self.ik.extend(s.ik.iter().map(|c| IkNow { mix: c.mix, soft: c.soft, bend: c.bend, compress: c.compress, stretch: c.stretch }));
        self.transform.clear();
        self.transform.extend(s.transform.iter().map(|c| c.mix));
        self.path.clear();
        self.path.extend(s.path.iter().map(|c| PathNow { at: c.at, gap: c.gap, mix: c.mix }));
    }

    fn apply(&mut self, s: &Scene, k: &Track, t: f32) {
        match k {
            Track::Show { slot, t: ts, what } => {
                if let Some(i) = ts.partition_point(|x| *x <= t).checked_sub(1) {
                    self.slots[*slot].shown = what[i];
                }
            }
            Track::Rgba(slot, k) => {
                if let Some(v) = k.sample(t) {
                    self.slots[*slot].color = v.map(unit);
                }
            }
            Track::Rgb(slot, k) => {
                if let Some(v) = k.sample(t) {
                    self.slots[*slot].color[..3].copy_from_slice(&v.map(unit));
                }
            }
            Track::Alpha(slot, k) => {
                if let Some([v]) = k.sample(t) {
                    self.slots[*slot].color[3] = unit(v);
                }
            }
            Track::Bone(b, k) => self.bone_track(s, *b, k, t),
            Track::Ik(i, k, flags) => {
                if let Some([mix, soft]) = k.sample(t) {
                    let at = k.times.t.partition_point(|x| *x <= t).saturating_sub(1);
                    let (bend, compress, stretch) = flags[at];
                    self.ik[*i] = IkNow { mix, soft, bend, compress, stretch };
                }
            }
            Track::Transform(i, k) => {
                if let Some(v) = k.sample(t) {
                    self.transform[*i] = v;
                }
            }
            Track::PathAt(i, k) => {
                if let Some([v]) = k.sample(t) {
                    self.path[*i].at = v;
                }
            }
            Track::PathGap(i, k) => {
                if let Some([v]) = k.sample(t) {
                    self.path[*i].gap = v;
                }
            }
            Track::PathMix(i, k) => {
                if let Some(v) = k.sample(t) {
                    self.path[*i].mix = v;
                }
            }
            Track::Deform { slot, of, times, frames } => {
                let now = &mut self.slots[*slot];
                if now.shown.is_none_or(|a| s.attachments[a].deform_of != *of) {
                    return;
                }
                let (i, p) = match times.spot(t) {
                    Spot::Before => return,
                    Spot::At(i) => (i, 0.0),
                    Spot::Between(i) => (i, times.between(i, 0, t, 0.0, 1.0)),
                };
                now.deform.clear();
                now.deform.resize(s.attachments[*of].points.offsets() * 2, 0.0);
                let mut add = |f: &crate::data::Deform, k: f32| {
                    for (o, d) in now.deform[f.from..].iter_mut().zip(&f.d) {
                        *o += d * k;
                    }
                };
                add(&frames[i], 1.0 - p);
                if p != 0.0 {
                    add(&frames[i + 1], p);
                }
            }
            Track::Frames { slot, of, t: ts, v } => {
                let now = &mut self.slots[*slot];
                let Some(a) = now.shown.filter(|a| s.attachments[*a].deform_of == *of) else { return };
                let crate::data::Shape::Mesh { uvs, .. } = &s.attachments[a].shape else { return };
                if let Some(i) = ts.partition_point(|x| *x <= t).checked_sub(1) {
                    let (mode, at, delay) = v[i];
                    let run = if mode > 0 && delay > 0.0 { ((t - ts[i]) / delay + 1e-4) as usize } else { 0 };
                    now.frame = Some(frame_of(mode, at + run, uvs.len()));
                }
            }
            Track::Order { t: ts, v } => {
                if let Some(Some(o)) = ts.partition_point(|x| *x <= t).checked_sub(1).map(|i| &v[i]) {
                    self.order.clone_from(o);
                }
            }
        }
    }

    fn bone_track(&mut self, s: &Scene, b: usize, k: &BoneTrack, t: f32) {
        let (l, z) = (&mut self.rig.local[b], &s.bones[b].setup);
        use BoneTrack::*;
        // Giro, posição e inclinação somam à pose de base; a escala multiplica.
        match k {
            Rotate(k) => set(k.sample(t), |[v]| l.rot = z.rot + v),
            Move(k) => set(k.sample(t), |[x, y]| (l.x, l.y) = (z.x + x, z.y + y)),
            MoveX(k) => set(k.sample(t), |[v]| l.x = z.x + v),
            MoveY(k) => set(k.sample(t), |[v]| l.y = z.y + v),
            Scale(k) => set(k.sample(t), |[x, y]| (l.sx, l.sy) = (z.sx * x, z.sy * y)),
            ScaleX(k) => set(k.sample(t), |[v]| l.sx = z.sx * v),
            ScaleY(k) => set(k.sample(t), |[v]| l.sy = z.sy * v),
            Shear(k) => set(k.sample(t), |[x, y]| (l.kx, l.ky) = (z.kx + x, z.ky + y)),
            ShearX(k) => set(k.sample(t), |[v]| l.kx = z.kx + v),
            ShearY(k) => set(k.sample(t), |[v]| l.ky = z.ky + v),
        }
    }
}

/// Cor entre 0 e 1 (a curva entre dois quadros pode passar da conta).
fn unit(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn set<const N: usize>(v: Option<[f32; N]>, f: impl FnOnce([f32; N])) {
    if let Some(v) = v {
        f(v);
    }
}

/// Imagem da sequência de `n` no passo `i`: parada, uma vez, em laço, vai e volta, e as mesmas de
/// trás para a frente.
fn frame_of(mode: u32, i: usize, n: usize) -> usize {
    let last = n - 1;
    let bounce = |i: usize| {
        let round = (last * 2).max(1);
        let k = i % round;
        if k <= last { k } else { round - k }
    };
    match mode {
        1 => i.min(last),
        2 => i % n,
        3 => bounce(i),
        4 => last.saturating_sub(i),
        5 => last - i % n,
        6 => bounce(i + last),
        _ => i.min(last),
    }
}

#[cfg(test)]
mod tests {
    use super::frame_of;

    #[test]
    fn sequencia_anda_como_o_modo_pede() {
        let run = |m| (0..8).map(|i| frame_of(m, i, 4)).collect::<Vec<_>>();
        assert_eq!(run(1), [0, 1, 2, 3, 3, 3, 3, 3]);
        assert_eq!(run(2), [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(run(3), [0, 1, 2, 3, 2, 1, 0, 1]);
        assert_eq!(run(5), [3, 2, 1, 0, 3, 2, 1, 0]);
    }
}
