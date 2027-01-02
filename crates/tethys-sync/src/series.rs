//! Toques que são o mesmo comando: quem joga aperta a habilidade cinco vezes para ela sair uma, e
//! ataca enquanto isso. A linha do tempo, os números da luta ([`crate::run`]) e a rotação alvo
//! ([`crate::target`]) juntam os toques por esta regra, e só por ela.
//!
//! - Cada comando tem a própria série: atacar no meio não parte a da habilidade.
//! - Segurar é outra ação: fica sozinho.
//! - Trocar de personagem fecha todas.
//!
//! Uma série diz o que foi apertado, não o que o jogo aceitou: isso as teclas não contam.

use crate::overlay::Cmd;

/// Segurado a partir disso (ms) vira a ação de segurar (ataque pesado, corrida).
pub const HOLD_MS: i64 = 300;
/// Do começo de um toque ao do próximo (ms), nos comandos que se repetem de verdade: uma pausa no
/// ataque já é outra sequência, e duas esquivas são duas esquivas.
const QUICK_MS: i64 = 550;
/// O mesmo, nos que têm recarga: o segundo toque só insiste no primeiro.
pub const AGAIN_MS: i64 = 1_000;

/// Até quanto depois (ms) um toque deste comando ainda é da mesma série. `None`: botão do controle
/// sem comando escolhido.
pub fn window(c: Option<Cmd>) -> i64 {
    match c {
        None | Some(Cmd::Attack | Cmd::Evade | Cmd::Evade2 | Cmd::Jump) => QUICK_MS,
        _ => AGAIN_MS,
    }
}

/// Um toque.
#[derive(Clone, Copy, Debug)]
pub struct Tap {
    /// O que foi apertado: toques com a mesma chave são do mesmo comando.
    pub key: usize,
    /// De [`window`].
    pub window: i64,
    /// Quem estava em campo (na troca, quem entrou).
    pub slot: Option<u8>,
    pub t: i64,
    /// Quando soltou (ou agora, se ainda apertado).
    pub end: i64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Series {
    pub key: usize,
    pub slot: Option<u8>,
    /// O primeiro e o último toque, na ordem em que entraram em [`group`].
    pub first: usize,
    pub last: usize,
    /// Quando cada toque desceu. Nunca vazio.
    pub taps: Vec<i64>,
    /// Quando o último soltou.
    pub end: i64,
    /// Um toque só, segurado.
    pub hold: bool,
}

impl Series {
    pub fn t0(&self) -> i64 {
        self.taps[0]
    }

    /// Quando o último toque desceu.
    pub fn t1(&self) -> i64 {
        self.taps[self.taps.len() - 1]
    }

    pub fn n(&self) -> u32 {
        self.taps.len() as u32
    }
}

/// As séries, na ordem em que começaram. Os toques vêm em ordem de tempo.
pub fn group(taps: impl IntoIterator<Item = Tap>) -> Vec<Series> {
    let mut out: Vec<Series> = Vec::new();
    // A série aberta de cada chave. São poucas: procurar uma a uma basta.
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut slot = None;
    for (i, t) in taps.into_iter().enumerate() {
        if i > 0 && t.slot != slot {
            open.clear();
        }
        slot = t.slot;
        let hold = t.end - t.t >= HOLD_MS;
        let at = open.iter().position(|o| o.0 == t.key);
        let joins = at.map(|k| open[k].1).filter(|s| !hold && t.t - out[*s].t1() < t.window);
        if let Some(s) = joins {
            let s = &mut out[s];
            s.taps.push(t.t);
            s.last = i;
            s.end = s.end.max(t.end);
            continue;
        }
        if let Some(k) = at {
            open.swap_remove(k);
        }
        if !hold {
            open.push((t.key, out.len()));
        }
        out.push(Series { key: t.key, slot: t.slot, first: i, last: i, taps: vec![t.t], end: t.end, hold });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(c: Cmd, slot: u8, t: i64, ms: i64) -> Tap {
        Tap { key: c as usize, window: window(Some(c)), slot: Some(slot), t, end: t + ms }
    }

    fn short(s: &[Series]) -> Vec<(usize, i64, i64, u32, bool)> {
        s.iter().map(|s| (s.key, s.t0(), s.t1(), s.n(), s.hold)).collect()
    }

    #[test]
    fn atacar_no_meio_nao_parte_a_habilidade() {
        let (a, e) = (Cmd::Attack, Cmd::Resonance);
        let taps = (0..20).map(|i| tap(if i % 2 == 0 { a } else { e }, 0, i * 100, 80));
        assert_eq!(short(&group(taps)), vec![(a as usize, 0, 1_800, 10, false), (e as usize, 100, 1_900, 10, false)]);
    }

    #[test]
    fn pausa_troca_e_segurar_fecham_a_serie() {
        let a = Cmd::Attack;
        let k = a as usize;
        // A pausa; e a habilidade, que tem recarga, aguenta uma maior.
        assert_eq!(group([tap(a, 0, 0, 80), tap(a, 0, 600, 80)]).len(), 2);
        assert_eq!(group([tap(Cmd::Echo, 0, 0, 80), tap(Cmd::Echo, 0, 600, 80)]).len(), 1);
        // A troca, mesmo voltando logo.
        assert_eq!(group([tap(a, 0, 0, 80), tap(Cmd::Slot2, 1, 100, 80), tap(Cmd::Slot1, 0, 200, 80), tap(a, 0, 300, 80)]).len(), 4);
        // O pesado fica sozinho, e o que vem depois é outra série.
        let held = group([tap(a, 0, 0, 80), tap(a, 0, 200, 80), tap(a, 0, 400, 500), tap(a, 0, 930, 80)]);
        assert_eq!(short(&held), vec![(k, 0, 200, 2, false), (k, 400, 400, 1, true), (k, 930, 930, 1, false)]);
    }
}
