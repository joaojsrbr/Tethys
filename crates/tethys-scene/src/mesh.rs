//! Da pose para os triângulos: vértices no mundo, cor de cada camada e o recorte.

use crate::affine::Affine;
use crate::data::{Points, Scene, Shape, SlotBlend};
use crate::pose::Pose;

/// Vértice pronto para a placa: posição no mundo da cena (y para cima), lugar na folha e cor já
/// multiplicada pela opacidade. Luz somada sai com alfa 0 (não cobre o que está atrás).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

/// Como um trecho de triângulos se mistura com o fundo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Cobertura e luz somada (a diferença está no alfa do vértice).
    Over,
    Multiply,
    Screen,
}

/// Triângulos de um instante, na ordem de pintura.
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Trechos de `indices` com a mesma mistura.
    pub runs: Vec<(Blend, std::ops::Range<u32>)>,
}

impl Mesh {
    fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.runs.clear();
    }

    fn close(&mut self, blend: Blend, from: usize) {
        let (from, to) = (from as u32, self.indices.len() as u32);
        if from == to {
            return;
        }
        match self.runs.last_mut() {
            Some((b, r)) if *b == blend => r.end = to,
            _ => self.runs.push((blend, from..to)),
        }
    }

    /// Menor retângulo com todos os vértices visíveis: (x mínimo, y mínimo, x máximo, y máximo).
    pub fn bounds(&self) -> [f32; 4] {
        self.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| [b[0].min(v.pos[0]), b[1].min(v.pos[1]), b[2].max(v.pos[0]), b[3].max(v.pos[1])])
    }
}

/// Vértice `i` no mundo, com a deformação do momento.
pub(crate) fn world_point(world: &[Affine], bone: usize, points: &Points, deform: &[f32], i: usize) -> (f32, f32) {
    let off = |k: usize| (deform.get(k * 2).copied().unwrap_or(0.0), deform.get(k * 2 + 1).copied().unwrap_or(0.0));
    match points {
        Points::Fixed(p) => {
            let d = off(i);
            world[bone].apply(p[i][0] + d.0, p[i][1] + d.1)
        }
        Points::Weighted { ends, by } => {
            let from = if i == 0 { 0 } else { ends[i - 1] as usize };
            let mut sum = (0.0, 0.0);
            for (k, (b, x, y, w)) in by.iter().enumerate().take(ends[i] as usize).skip(from) {
                let d = off(k);
                let p = world[*b as usize].apply(x + d.0, y + d.1);
                sum.0 += p.0 * w;
                sum.1 += p.1 * w;
            }
            sum
        }
    }
}

type P2 = (f32, f32);

fn cross(a: P2, b: P2, c: P2) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Divide o contorno em triângulos no sentido anti-horário (corta uma orelha por vez).
fn triangulate(mut p: Vec<P2>) -> Vec<[P2; 3]> {
    let area: f32 = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    if area < 0.0 {
        p.reverse();
    }
    let mut out = vec![];
    while p.len() > 3 {
        let n = p.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            cross(a, b, c) > 0.0
                && !(0..n).any(|k| {
                    let q = p[k];
                    k != i && k != (i + 1) % n && k != (i + n - 1) % n && cross(a, b, q) >= 0.0 && cross(b, c, q) >= 0.0 && cross(c, a, q) >= 0.0
                })
        });
        // Contorno que se cruza: corta onde estiver.
        let i = ear.unwrap_or(0);
        out.push([p[(i + n - 1) % n], p[i], p[(i + 1) % n]]);
        p.remove(i);
    }
    if let [a, b, c] = p[..] {
        out.push([a, b, c]);
    }
    out.retain(|t| cross(t[0], t[1], t[2]) > 0.0);
    out
}

/// A parte de `poly` dentro do triângulo `t` (anti-horário).
fn cut(poly: &mut Vec<Vertex>, tmp: &mut Vec<Vertex>, t: &[P2; 3]) {
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        tmp.clear();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dp, dq) = (cross(a, b, p.pos.into()), cross(a, b, q.pos.into()));
            if dp >= 0.0 {
                tmp.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let k = dp / (dp - dq);
                let mix = |x: f32, y: f32| x + (y - x) * k;
                tmp.push(Vertex { pos: [mix(p.pos[0], q.pos[0]), mix(p.pos[1], q.pos[1])], uv: [mix(p.uv[0], q.uv[0]), mix(p.uv[1], q.uv[1])], color: p.color });
            }
        }
        std::mem::swap(poly, tmp);
        if poly.len() < 3 {
            poly.clear();
            return;
        }
    }
}

impl Pose {
    /// Refaz os triângulos da pose atual em `out` (a memória é reaproveitada).
    pub fn mesh(&self, s: &Scene, out: &mut Mesh) {
        out.clear();
        let mut clip: Option<(usize, Vec<[P2; 3]>)> = None;
        let (mut poly, mut tmp) = (vec![], vec![]);
        for &si in &self.order {
            let si = si as usize;
            let (slot, now) = (&s.slots[si], &self.slots[si]);
            if let Some(a) = now.shown.map(|a| &s.attachments[a]) {
                let world = &self.rig.world;
                match &a.shape {
                    Shape::Clip { until } if clip.is_none() => {
                        let p = (0..a.points.len()).map(|i| world_point(world, slot.bone, &a.points, &now.deform, i)).collect();
                        clip = Some((*until, triangulate(p)));
                    }
                    Shape::Mesh { uvs, tris, color, first } => {
                        let alpha = now.color[3] * color[3];
                        if alpha > 0.002 {
                            let mut c: [f32; 4] = std::array::from_fn(|k| if k == 3 { alpha } else { now.color[k] * color[k] * alpha });
                            let blend = match slot.blend {
                                SlotBlend::Normal => Blend::Over,
                                SlotBlend::Add => {
                                    c[3] = 0.0;
                                    Blend::Over
                                }
                                SlotBlend::Multiply => Blend::Multiply,
                                SlotBlend::Screen => Blend::Screen,
                            };
                            let uv = &uvs[now.frame.unwrap_or(*first).min(uvs.len() - 1)];
                            let (base, from) = (out.vertices.len(), out.indices.len());
                            out.vertices.extend((0..a.points.len()).map(|i| {
                                let p = world_point(world, slot.bone, &a.points, &now.deform, i);
                                Vertex { pos: [p.0, p.1], uv: uv[i], color: c }
                            }));
                            match &clip {
                                None => out.indices.extend(tris.iter().map(|i| base as u32 + *i as u32)),
                                Some((_, zone)) => {
                                    let own = out.vertices.split_off(base);
                                    for t in tris.as_chunks::<3>().0 {
                                        for z in zone {
                                            poly.clear();
                                            poly.extend(t.iter().map(|i| own[*i as usize]));
                                            cut(&mut poly, &mut tmp, z);
                                            let at = out.vertices.len() as u32;
                                            out.vertices.extend_from_slice(&poly);
                                            out.indices.extend((2..poly.len() as u32).flat_map(|k| [at, at + k - 1, at + k]));
                                        }
                                    }
                                }
                            }
                            out.close(blend, from);
                        }
                    }
                    _ => {}
                }
            }
            if clip.as_ref().is_some_and(|(until, _)| *until == si) {
                clip = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> Vertex {
        Vertex { pos: [x, y], uv: [x / 10.0, y / 10.0], color: [1.0; 4] }
    }

    fn area(p: &[Vertex]) -> f32 {
        (0..p.len()).map(|i| (p[i].pos, p[(i + 1) % p.len()].pos)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>().abs() / 2.0
    }

    #[test]
    fn contorno_concavo_vira_triangulos_com_a_mesma_area() {
        // Um L.
        let l = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (2.0, 2.0), (2.0, 4.0), (0.0, 4.0)];
        for p in [l.clone(), l.into_iter().rev().collect()] {
            let t = triangulate(p);
            let sum: f32 = t.iter().map(|t| cross(t[0], t[1], t[2]) / 2.0).sum();
            assert!((sum - 12.0).abs() < 1e-3, "{sum}");
        }
    }

    #[test]
    fn recorte_guarda_so_o_que_esta_dentro() {
        let mut p = vec![v(0.0, 0.0), v(10.0, 0.0), v(0.0, 10.0)];
        cut(&mut p, &mut vec![], &[(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)]);
        assert!((area(&p) - 12.5).abs() < 1e-3);
        // O lugar na folha acompanha a posição.
        assert!(p.iter().all(|v| (v.uv[0] - v.pos[0] / 10.0).abs() < 1e-5));
        let mut fora = vec![v(20.0, 20.0), v(30.0, 20.0), v(20.0, 30.0)];
        cut(&mut fora, &mut vec![], &[(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)]);
        assert!(fora.is_empty());
    }
}
