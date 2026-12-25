//! Transformação plana: matriz 2×2 (colunas = eixos x e y do osso) + posição.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Eixo x do osso no mundo.
    pub xx: f32,
    pub xy: f32,
    /// Eixo y do osso no mundo.
    pub yx: f32,
    pub yy: f32,
    pub tx: f32,
    pub ty: f32,
}

/// Posição, giro (graus), escala e inclinação (graus) de um osso em relação ao pai.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub kx: f32,
    pub ky: f32,
}

/// Quanto do pai o osso herda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inherit {
    All,
    Translation,
    NoRotation,
    NoScale,
    NoScaleOrReflection,
}

/// Ângulo (graus) na faixa −180..180.
pub fn wrap_deg(a: f32) -> f32 {
    a - (a / 360.0).round() * 360.0
}

/// Ângulo (rad) na faixa −π..π.
pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if a > PI {
        a - TAU
    } else if a < -PI {
        a + TAU
    } else {
        a
    }
}

/// Vetor de tamanho `len` na direção `deg` (graus).
fn polar(deg: f32, len: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (c * len, s * len)
}

impl Affine {
    pub const ID: Affine = Affine { xx: 1.0, xy: 0.0, yx: 0.0, yy: 1.0, tx: 0.0, ty: 0.0 };

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.xx + y * self.yx + self.tx, x * self.xy + y * self.yy + self.ty)
    }

    pub fn det(&self) -> f32 {
        self.xx * self.yy - self.yx * self.xy
    }

    /// Ponto do mundo no espaço do osso (`None` se a matriz é degenerada).
    pub fn inverse_apply(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let d = self.det();
        if d.abs() <= 1e-4 {
            return None;
        }
        let (x, y) = (x - self.tx, y - self.ty);
        Some(((x * self.yy - y * self.yx) / d, (y * self.xx - x * self.xy) / d))
    }

    /// Gira os eixos (rad), sem mexer na posição.
    pub fn rotate(&mut self, r: f32) {
        let (s, c) = r.sin_cos();
        (self.xx, self.xy) = (c * self.xx - s * self.xy, s * self.xx + c * self.xy);
        (self.yx, self.yy) = (c * self.yx - s * self.yy, s * self.yx + c * self.yy);
    }

    /// Osso com a pose `l` dentro do pai.
    pub fn child(parent: Option<&Affine>, l: &Local, inherit: Inherit) -> Affine {
        let Some(p) = parent else {
            let (xx, xy) = polar(l.rot + l.kx, l.sx);
            let (yx, yy) = polar(l.rot + 90.0 + l.ky, l.sy);
            return Affine { xx, xy, yx, yy, tx: l.x, ty: l.y };
        };
        let (tx, ty) = p.apply(l.x, l.y);
        // Eixos do osso dentro de uma base (colunas `bx`, `by`).
        let within = |bx: (f32, f32), by: (f32, f32), rx: f32, ry: f32| {
            let (u, v) = (polar(rx, l.sx), polar(ry, l.sy));
            Affine { xx: bx.0 * u.0 + by.0 * u.1, xy: bx.1 * u.0 + by.1 * u.1, yx: bx.0 * v.0 + by.0 * v.1, yy: bx.1 * v.0 + by.1 * v.1, tx, ty }
        };
        let (rx, ry) = (l.rot + l.kx, l.rot + 90.0 + l.ky);
        match inherit {
            Inherit::All => within((p.xx, p.xy), (p.yx, p.yy), rx, ry),
            Inherit::Translation => within((1.0, 0.0), (0.0, 1.0), rx, ry),
            Inherit::NoRotation => {
                // Base do pai com o giro desfeito: o eixo x fica, o y vira o perpendicular com a
                // mesma área.
                let len2 = p.xx * p.xx + p.xy * p.xy;
                let (bx, by, turn) = if len2 > 1e-4 {
                    let s = p.det().abs() / len2;
                    ((p.xx, p.xy), (-p.xy * s, p.xx * s), p.xy.atan2(p.xx).to_degrees())
                } else {
                    ((0.0, 0.0), (p.yx, p.yy), 90.0 - p.yy.atan2(p.yx).to_degrees())
                };
                within(bx, by, rx - turn, ry - turn)
            }
            Inherit::NoScale | Inherit::NoScaleOrReflection => {
                // Só a direção do giro sobrevive: eixo x normalizado e y perpendicular a ele.
                let (c, s) = polar(l.rot, 1.0);
                let (zx, zy) = (p.xx * c + p.yx * s, p.xy * c + p.yy * s);
                let n = (zx * zx + zy * zy).sqrt();
                let k = if n > 1e-5 { 1.0 / n } else { n };
                let (zx, zy) = (zx * k, zy * k);
                let flip = if inherit == Inherit::NoScale && p.det() < 0.0 { -1.0 } else { 1.0 };
                within((zx, zy), (-zy * flip, zx * flip), l.kx, 90.0 + l.ky)
            }
        }
    }

    /// A pose local que, herdando tudo do pai, dá esta matriz (depois que um vínculo mexeu nela).
    pub fn local_in(&self, parent: Option<&Affine>) -> Local {
        let (m, x, y) = match parent {
            None => (*self, self.tx, self.ty),
            Some(p) => {
                let k = 1.0 / p.det();
                let to = |x: f32, y: f32| ((x * p.yy - y * p.yx) * k, (y * p.xx - x * p.xy) * k);
                let (u, v, t) = (to(self.xx, self.xy), to(self.yx, self.yy), to(self.tx - p.tx, self.ty - p.ty));
                (Affine { xx: u.0, xy: u.1, yx: v.0, yy: v.1, tx: 0.0, ty: 0.0 }, t.0, t.1)
            }
        };
        let sx = (m.xx * m.xx + m.xy * m.xy).sqrt();
        if sx > 1e-4 {
            let det = m.det();
            Local { x, y, rot: m.xy.atan2(m.xx).to_degrees(), sx, sy: m.yx.hypot(m.yy).copysign(det), kx: 0.0, ky: -((m.xx * m.yx + m.xy * m.yy) * det.signum()).atan2(det.abs()).to_degrees() }
        } else {
            Local { x, y, rot: 90.0 - m.yy.atan2(m.yx).to_degrees(), sx: 0.0, sy: (m.yx * m.yx + m.yy * m.yy).sqrt(), kx: 0.0, ky: 0.0 }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_local_volta_da_matriz() {
        let pai = Affine::child(None, &Local { x: 5.0, y: -3.0, rot: 30.0, sx: 2.0, sy: 1.5, kx: 0.0, ky: 10.0 }, Inherit::All);
        for sy in [1.2, -1.2] {
            let l = Local { x: 4.0, y: 7.0, rot: -50.0, sx: 0.5, sy, kx: 0.0, ky: -8.0 };
            let v = Affine::child(Some(&pai), &l, Inherit::All).local_in(Some(&pai));
            for (a, b) in [(l.x, v.x), (l.y, v.y), (l.rot, v.rot), (l.sx, v.sx), (l.sy, v.sy), (l.ky, v.ky)] {
                assert!((a - b).abs() < 1e-3, "{l:?} {v:?}");
            }
        }
    }

    #[test]
    fn ponto_vai_e_volta() {
        let m = Affine::child(None, &Local { x: 1.0, y: 2.0, rot: 77.0, sx: 3.0, sy: 0.4, kx: 5.0, ky: 0.0 }, Inherit::All);
        let (x, y) = m.apply(9.0, -4.0);
        let (u, v) = m.inverse_apply(x, y).unwrap();
        assert!((u - 9.0).abs() < 1e-3 && (v + 4.0).abs() < 1e-3);
    }
}
