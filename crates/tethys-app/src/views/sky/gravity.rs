//! Sinergia como gravidade viva: no arranjo Céu, cada estrela tem uma mola até o lugar dela e
//! as ligações de sinergia viram molas entre estrelas (mais fortes quanto mais guias as põem
//! juntas). Arrastar uma estrela puxa a constelação; soltar, tudo balança e assenta.
//! Quem chegou desde a última visita cai do alto e arrasta os vizinhos junto.
//!
//! Só guarda o desvio (em pontos de tela) de quem está fora do lugar; parado, o mapa fica vazio
//! e nada pede quadro.

use egui::Vec2;
use std::collections::HashMap;

/// Mola até o lugar de cada estrela (1/s²): ~0,85 Hz.
const K_HOME: f32 = 28.0;
/// Mola das ligações (multiplica a força 0–1 da ligação).
const K_EDGE: f32 = 64.0;
/// Amortecimento: abaixo do crítico, para balançar duas ou três vezes.
const DAMP: f32 = 3.4;
/// Passo fixo da integração (s).
const H: f32 = 1.0 / 120.0;

#[derive(Clone, Default)]
pub(super) struct Gravity {
    /// Desvio e velocidade de cada estrela fora do lugar.
    off: HashMap<u32, (Vec2, Vec2)>,
    /// Estrela presa no mouse.
    pub grab: Option<u32>,
    /// Quem chegou desde a última visita já caiu (uma vez por sessão).
    pub seeded: bool,
}

impl Gravity {
    pub fn offset(&self, id: u32) -> Vec2 {
        self.off.get(&id).map_or(Vec2::ZERO, |o| o.0)
    }

    pub fn busy(&self) -> bool {
        !self.off.is_empty() || self.grab.is_some()
    }

    /// Estrela que cai do alto (`from` = desvio inicial).
    pub fn drop_in(&mut self, id: u32, from: Vec2) {
        self.off.insert(id, (from, Vec2::ZERO));
    }

    pub fn clear(&mut self) {
        self.off.clear();
        self.grab = None;
    }

    /// Avança `dt` segundos. `edges` = (a, b, força 0–1); `held` = estrela presa e o desvio que o
    /// mouse pede para ela.
    pub fn step(&mut self, edges: &[(u32, u32, f32)], dt: f32, held: Option<(u32, Vec2)>) {
        if self.off.is_empty() && held.is_none() {
            return;
        }
        if let Some((id, o)) = held {
            self.off.insert(id, (o, Vec2::ZERO));
        }
        // Quem está ligado a alguém fora do lugar entra na conta (começa parado no lugar).
        let moving: Vec<u32> = self.off.keys().copied().collect();
        for (a, b, _) in edges {
            if moving.contains(a) && !self.off.contains_key(b) {
                self.off.insert(*b, (Vec2::ZERO, Vec2::ZERO));
            } else if moving.contains(b) && !self.off.contains_key(a) {
                self.off.insert(*a, (Vec2::ZERO, Vec2::ZERO));
            }
        }
        let n = ((dt.min(0.1) / H).ceil() as usize).max(1);
        let h = dt.min(0.1) / n as f32;
        let mut force: HashMap<u32, Vec2> = HashMap::with_capacity(self.off.len());
        for _ in 0..n {
            force.clear();
            for (id, (o, v)) in &self.off {
                force.insert(*id, -K_HOME * *o - DAMP * *v);
            }
            for (a, b, w) in edges {
                let (Some(oa), Some(ob)) = (self.off.get(a).map(|x| x.0), self.off.get(b).map(|x| x.0)) else { continue };
                let f = K_EDGE * w * (ob - oa);
                *force.entry(*a).or_default() += f;
                *force.entry(*b).or_default() -= f;
            }
            for (id, (o, v)) in self.off.iter_mut() {
                if held.is_some_and(|(hid, _)| hid == *id) {
                    continue;
                }
                *v += force.get(id).copied().unwrap_or_default() * h;
                *o += *v * h;
            }
        }
        let grab = held.map(|h| h.0);
        self.off.retain(|id, (o, v)| Some(*id) == grab || o.length() > 0.25 || v.length() > 1.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puxa_o_vizinho_e_assenta() {
        let mut g = Gravity::default();
        let edges = [(1, 2, 1.0)];
        for _ in 0..30 {
            g.step(&edges, 1.0 / 60.0, Some((1, egui::vec2(100.0, 0.0))));
        }
        let pulled = g.offset(2).x;
        assert!(pulled > 30.0, "vizinho veio junto: {pulled}");
        for _ in 0..600 {
            g.step(&edges, 1.0 / 60.0, None);
        }
        assert!(!g.busy(), "assentou");
    }
}
