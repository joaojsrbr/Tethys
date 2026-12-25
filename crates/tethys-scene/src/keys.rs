//! Quadros-chave: instantes, valores por canal e a curva entre um quadro e o próximo.

use crate::read::Reader;
use crate::{bad, Result};

/// Curva de um quadro até o próximo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    Step,
    /// Primeiro item da tabela de pontos de controle (um item por canal).
    Bezier(u32),
}

/// Instantes e curvas (o que toda trilha tem).
#[derive(Clone, Debug, Default)]
pub struct Times {
    pub t: Vec<f32>,
    pub curve: Vec<Curve>,
    /// Pontos de controle (x1, y1, x2, y2).
    pub ctrl: Vec<[f32; 4]>,
}

/// Onde o instante caiu.
pub enum Spot {
    /// Antes do primeiro quadro: vale a pose de base.
    Before,
    /// No quadro (o último, um passo, ou em cima dele).
    At(usize),
    /// Entre o quadro e o seguinte.
    Between(usize),
}

impl Times {
    pub fn end(&self) -> f32 {
        self.t.last().copied().unwrap_or(0.0)
    }

    pub fn spot(&self, t: f32) -> Spot {
        let n = self.t.partition_point(|k| *k <= t);
        if n == 0 {
            Spot::Before
        } else if n == self.t.len() || self.curve[n - 1] == Curve::Step {
            Spot::At(n - 1)
        } else {
            Spot::Between(n - 1)
        }
    }

    /// Lê o instante do próximo quadro (sempre em ordem).
    pub fn push(&mut self, r: &mut Reader) -> Result<()> {
        let t = r.float()?;
        if self.t.last().is_some_and(|last| t < *last) {
            return bad("quadros fora de ordem");
        }
        self.t.push(t);
        Ok(())
    }

    /// Lê a curva do quadro (um conjunto de pontos de controle por canal).
    pub fn read_curve(&mut self, r: &mut Reader, channels: usize) -> Result<()> {
        self.curve.push(match r.byte()? {
            1 => Curve::Step,
            2 => {
                let at = self.ctrl.len() as u32;
                for _ in 0..channels {
                    self.ctrl.push(r.floats()?);
                }
                Curve::Bezier(at)
            }
            _ => Curve::Linear,
        });
        Ok(())
    }

    /// Valor entre `v0` (no quadro `i`) e `v1` (no seguinte) para o canal `ch`.
    pub fn between(&self, i: usize, ch: usize, t: f32, v0: f32, v1: f32) -> f32 {
        let (t0, t1) = (self.t[i], self.t[i + 1]);
        match self.curve[i] {
            Curve::Bezier(at) => bezier(t, (t0, v0), self.ctrl[at as usize + ch], (t1, v1)),
            _ => v0 + (v1 - v0) * ((t - t0) / (t1 - t0).max(1e-9)),
        }
    }
}

/// Altura da curva cúbica no instante `t`. A curva é trocada por dez trechos retos, que é como o
/// editor da cena a mostra (e o que a referência usa).
fn bezier(t: f32, a: (f32, f32), c: [f32; 4], b: (f32, f32)) -> f32 {
    let at = |u: f32| {
        let w = 1.0 - u;
        let (k0, k1, k2, k3) = (w * w * w, 3.0 * w * w * u, 3.0 * w * u * u, u * u * u);
        (k0 * a.0 + k1 * c[0] + k2 * c[2] + k3 * b.0, k0 * a.1 + k1 * c[1] + k2 * c[3] + k3 * b.1)
    };
    let mut p = a;
    for k in 1..=10 {
        let q = if k == 10 { b } else { at(k as f32 * 0.1) };
        if q.0 >= t || k == 10 {
            let d = q.0 - p.0;
            return if d.abs() < 1e-9 { q.1 } else { p.1 + (q.1 - p.1) * ((t - p.0) / d) };
        }
        p = q;
    }
    b.1
}

/// Trilha de `N` valores por quadro.
#[derive(Clone, Debug)]
pub struct Keys<const N: usize> {
    pub times: Times,
    pub v: Vec<[f32; N]>,
}

impl<const N: usize> Keys<N> {
    /// A curva de um quadro vem no arquivo depois do instante e dos valores do quadro seguinte.
    /// `extra` lê o que alguns tipos de trilha guardam a mais por quadro.
    pub fn read(r: &mut Reader, frames: usize, mut value: impl FnMut(&mut Reader) -> Result<[f32; N]>, mut extra: impl FnMut(&mut Reader) -> Result<()>) -> Result<Self> {
        let mut k = Keys { times: Times::default(), v: vec![] };
        k.times.push(r)?;
        k.v.push(value(r)?);
        for i in 0..frames {
            extra(r)?;
            if i + 1 < frames {
                k.times.push(r)?;
                k.v.push(value(r)?);
                k.times.read_curve(r, N)?;
            }
        }
        k.times.curve.push(Curve::Linear);
        Ok(k)
    }

    pub fn sample(&self, t: f32) -> Option<[f32; N]> {
        match self.times.spot(t) {
            Spot::Before => None,
            Spot::At(i) => Some(self.v[i]),
            Spot::Between(i) => {
                let (a, b) = (&self.v[i], &self.v[i + 1]);
                Some(std::array::from_fn(|c| self.times.between(i, c, t, a[c], b[c])))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(curve: Curve, ctrl: Vec<[f32; 4]>) -> Keys<1> {
        Keys { times: Times { t: vec![1.0, 2.0, 4.0], curve: vec![curve, Curve::Linear, Curve::Linear], ctrl }, v: vec![[0.0], [10.0], [30.0]] }
    }

    #[test]
    fn antes_do_primeiro_quadro_vale_a_base() {
        assert_eq!(keys(Curve::Linear, vec![]).sample(0.5), None);
        assert_eq!(keys(Curve::Linear, vec![]).sample(9.0), Some([30.0]));
    }

    #[test]
    fn reta_passo_e_curva() {
        assert_eq!(keys(Curve::Linear, vec![]).sample(1.5), Some([5.0]));
        assert_eq!(keys(Curve::Step, vec![]).sample(1.9), Some([0.0]));
        // Pontos de controle em cima da reta: a curva é a reta.
        let [v] = keys(Curve::Bezier(0), vec![[1.0 + 1.0 / 3.0, 10.0 / 3.0, 1.0 + 2.0 / 3.0, 20.0 / 3.0]]).sample(1.25).unwrap();
        assert!((v - 2.5).abs() < 1e-4, "{v}");
    }
}
