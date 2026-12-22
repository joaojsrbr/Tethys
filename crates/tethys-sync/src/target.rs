//! Rotação alvo: a sequência que a pessoa quer fazer ([`Target`]) e quem acompanha os apertos e diz
//! qual é o próximo ([`Guide`]).
//!
//! - Só entram os comandos de luta ([`crate::run::combat`]): esquivar, pular e andar nunca são erro.
//! - O guia perdoa o que não muda a rotação: ataque a mais, apertar a mesma tecla de novo e trocar
//!   para quem já está em campo. Pulou um passo, ele segue de onde a pessoa está.
//! - Ficam em `overlay/alvos.json`: o app escreve, o overlay relê quando muda.

use crate::overlay::{read_json, write_json, Cmd};
use crate::run::{combat, slot_of, Run};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::Path;

pub const FILE: &str = "alvos.json";
/// Passos de um alvo e alvos guardados: o que passa disso é arquivo estragado.
pub const MAX_STEPS: usize = 400;
const MAX_TARGETS: usize = 50;
/// Segurar a partir disso (ms) é golpe segurado (o mesmo do overlay).
const HOLD_MS: u32 = 300;
/// A mesma tecla de novo dentro disso (ms) é a mesma ação.
const AGAIN_MS: i64 = 1_000;
/// Sem golpe por isso (ms), a rotação recomeça.
const IDLE_MS: i64 = 20_000;
/// Quantos passos à frente o guia procura quando o aperto não é o esperado.
const AHEAD: usize = 4;
/// Erros seguidos até o guia desistir da posição e procurar a pessoa na sequência toda.
const STRIKES: u32 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub cmd: Cmd,
    /// Quantos toques (só o ataque passa de 1).
    pub n: u32,
    pub hold: bool,
    /// Tempo desde o último toque do passo anterior (ms; 0 = sem cobrar tempo).
    pub gap: u32,
}

impl Step {
    pub fn new(cmd: Cmd) -> Step {
        Step { cmd, n: 1, hold: false, gap: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(from = "Raw", into = "Raw")]
pub struct Target {
    pub name: String,
    pub team: [u32; 3],
    /// Quem está em campo no começo.
    pub slot: Option<u8>,
    /// No fim, volta ao primeiro passo.
    pub repeat: bool,
    pub steps: Vec<Step>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Raw {
    name: String,
    team: [u32; 3],
    slot: Option<u8>,
    repeat: bool,
    /// (comando, toques, segurado, tempo)
    steps: Vec<(String, u32, bool, u32)>,
}

impl From<Raw> for Target {
    fn from(r: Raw) -> Self {
        let steps = r.steps.into_iter().take(MAX_STEPS).filter_map(|(c, n, hold, gap)| {
            let cmd = Cmd::ALL.into_iter().find(|x| x.key() == c && combat(*x))?;
            Some(Step { cmd, n: if cmd == Cmd::Attack { n.clamp(1, 20) } else { 1 }, hold, gap: gap.min(60_000) })
        });
        Target { name: r.name.chars().take(60).collect(), team: r.team, slot: r.slot.filter(|s| *s < 3), repeat: r.repeat, steps: steps.collect() }
    }
}

impl From<Target> for Raw {
    fn from(t: Target) -> Self {
        Raw { name: t.name, team: t.team, slot: t.slot, repeat: t.repeat, steps: t.steps.iter().map(|s| (s.cmd.key().to_owned(), s.n, s.hold, s.gap)).collect() }
    }
}

impl Target {
    /// A sequência de um trecho da luta (ms). Ataques seguidos viram um passo só.
    pub fn from_run(r: &Run, from: u32, to: u32) -> Target {
        let mut slot = r.slot;
        let mut steps: Vec<Step> = Vec::new();
        let mut start = None;
        // O último toque que entrou.
        let mut last = 0u32;
        for p in r.presses.iter().take_while(|p| p.t < to) {
            let Some(c) = r.cmd(p.src).filter(|c| combat(*c)) else { continue };
            let enters = slot_of(c);
            let moved = enters.is_some() && enters != slot;
            if p.t >= from {
                start.get_or_insert(slot);
                let hold = p.ms >= HOLD_MS && enters.is_none();
                let (first, room) = (steps.is_empty(), steps.len() < MAX_STEPS);
                match steps.last_mut() {
                    _ if enters.is_some() && !moved => {}
                    Some(s) if s.cmd == c && c == Cmd::Attack && s.hold == hold && !hold && s.n < 20 => {
                        s.n += 1;
                        last = p.t;
                    }
                    Some(s) if s.cmd == c && c != Cmd::Attack && ((p.t - last) as i64) < AGAIN_MS => last = p.t,
                    _ if room => {
                        let gap = if first { 0 } else { p.t - last };
                        steps.push(Step { cmd: c, n: 1, hold, gap });
                        last = p.t;
                    }
                    _ => break,
                }
            }
            if moved {
                slot = enters;
            }
        }
        Target { name: r.name.clone(), team: r.team, slot: start.flatten(), repeat: false, steps }
    }

    /// Quem está em campo em cada passo (na troca, quem entra).
    pub fn slots(&self) -> Vec<Option<u8>> {
        let mut slot = self.slot;
        self.steps
            .iter()
            .map(|s| {
                slot = slot_of(s.cmd).or(slot);
                slot
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Targets {
    pub active: usize,
    pub list: Vec<Target>,
}

impl Targets {
    pub fn load(data_dir: &Path) -> Targets {
        let mut t: Targets = read_json(&crate::overlay::dir(data_dir).join(FILE)).unwrap_or_default();
        t.list.truncate(MAX_TARGETS);
        t.active = t.active.min(t.list.len().saturating_sub(1));
        t
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        write_json(&crate::overlay::dir(data_dir).join(FILE), self)
    }

    /// Entra na lista e passa a ser o ativo. `false`: não cabe mais nenhum.
    pub fn add(&mut self, t: Target) -> bool {
        if self.list.len() >= MAX_TARGETS {
            return false;
        }
        self.list.push(t);
        self.active = self.list.len() - 1;
        true
    }

    pub fn current(&self) -> Option<&Target> {
        self.list.get(self.active)
    }
}

// ---------------------------------------------------------------------------
// Acompanhar
// ---------------------------------------------------------------------------

/// Como foi um passo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Ok,
    Late,
    Missed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tally {
    pub ok: u32,
    pub late: u32,
    pub missed: u32,
    /// Apertos fora da ordem.
    pub wrong: u32,
}

impl Tally {
    /// Quanto do alvo saiu na ordem (0–1), contando os apertos errados.
    pub fn score(&self) -> f32 {
        let done = self.ok + self.late;
        done as f32 / (done + self.missed + self.wrong).max(1) as f32
    }
}

#[derive(Default)]
pub struct Guide {
    target: Option<Target>,
    slots: Vec<Option<u8>>,
    /// O passo esperado agora e quantos toques dele já foram.
    pub at: usize,
    pub hits: u32,
    /// Os últimos passos que ficaram para trás: (índice, como foi).
    pub past: VecDeque<(usize, Mark)>,
    /// Quando o passo esperado mudou pela última vez (para o desenho deslizar).
    pub moved: i64,
    /// O último aperto errado: quando.
    pub wrong: Option<i64>,
    pub tally: Tally,
    /// Chegou ao fim (sem repetir).
    pub done: bool,
    last: Option<i64>,
    /// Como foi o passo de agora, já com algum toque.
    mark: Option<Mark>,
    strikes: u32,
}

impl Guide {
    /// Troca o alvo; o mesmo de antes não perde a posição.
    pub fn set(&mut self, t: Option<Target>) {
        let t = t.filter(|t| !t.steps.is_empty());
        if t != self.target {
            let slots = t.as_ref().map(Target::slots).unwrap_or_default();
            *self = Guide { target: t, slots, ..Guide::default() };
        }
    }

    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    /// Quem está em campo no passo `i`.
    pub fn slot(&self, i: usize) -> Option<u8> {
        self.slots.get(i).copied().flatten()
    }

    /// Volta ao primeiro passo.
    pub fn restart(&mut self) {
        let (target, slots) = (self.target.take(), std::mem::take(&mut self.slots));
        *self = Guide { target, slots, ..Guide::default() };
    }

    /// O passo `k` à frente do de agora (`None`: a sequência acaba antes).
    pub fn ahead(&self, k: usize) -> Option<usize> {
        let t = self.target.as_ref()?;
        let i = self.at + k;
        match i < t.steps.len() {
            true if !self.done => Some(i),
            false if t.repeat && !self.done => Some(i % t.steps.len()),
            _ => None,
        }
    }

    /// Fecha o passo de agora.
    fn next(&mut self, m: Mark, t: i64) {
        match m {
            Mark::Ok => self.tally.ok += 1,
            Mark::Late => self.tally.late += 1,
            Mark::Missed => self.tally.missed += 1,
        }
        self.past.push_back((self.at, m));
        if self.past.len() > 8 {
            self.past.pop_front();
        }
        (self.hits, self.mark, self.moved) = (0, None, t);
        match self.ahead(1) {
            Some(i) => self.at = i,
            None => self.done = true,
        }
    }

    /// Um comando desceu. `slot`: quem estava em campo antes dele.
    pub fn press(&mut self, c: Cmd, slot: Option<u8>, t: i64) {
        if self.target.is_none() || !combat(c) {
            return;
        }
        if self.last.is_some_and(|l| t - l > IDLE_MS) {
            self.restart();
        }
        let here = |x: Cmd| slot.is_some() && slot_of(x) == slot;
        // O passo pede para trocar para quem já está em campo: está feito, apertando ou não.
        if self.step(self.at).is_some_and(|s| here(s.cmd) && s.cmd != c) && !here(c) && !self.done {
            self.next(Mark::Ok, t);
        }
        let Some(step) = self.step(self.at).filter(|_| !self.done) else { return };
        if here(c) && step.cmd != c {
            return;
        }
        if step.cmd == c {
            self.hit(step, t);
            return;
        }
        let since = self.last.map_or(i64::MAX, |l| t - l);
        // Os ataques que faltavam não são cobrados: já houve algum, a rotação seguiu.
        if self.hits > 0 {
            self.next(self.mark.unwrap_or(Mark::Ok), t);
            if self.done {
                return;
            }
            if let Some(s) = self.step(self.at).filter(|s| s.cmd == c) {
                self.hit(s, t);
                return;
            }
        }
        let again = self.past.back().and_then(|p| self.step(p.0)).is_some_and(|s| s.cmd == c) && since < AGAIN_MS;
        if c == Cmd::Attack || again {
            return;
        }
        // Pulou algum passo: segue dali.
        if let Some(k) = (1..=AHEAD).find(|k| self.ahead(*k).and_then(|i| self.step(i)).is_some_and(|s| s.cmd == c)) {
            for _ in 0..k {
                self.next(Mark::Missed, t);
            }
            self.jump_in(t);
            return;
        }
        self.tally.wrong += 1;
        self.wrong = Some(t);
        self.strikes += 1;
        if self.strikes >= STRIKES {
            // Perdeu a sequência: procura este comando no resto dela e continua de lá.
            let n = self.target.as_ref().map_or(0, |t| t.steps.len());
            if let Some(i) = (1..n).map(|k| (self.at + k) % n).find(|i| self.step(*i).is_some_and(|s| s.cmd == c)) {
                self.at = i;
                self.moved = t;
                self.past.clear();
                self.jump_in(t);
            }
        }
    }

    fn step(&self, i: usize) -> Option<Step> {
        self.target.as_ref()?.steps.get(i).copied()
    }

    /// Entrou no meio da sequência: o tempo até aqui não é comparável.
    fn jump_in(&mut self, t: i64) {
        self.last = None;
        if let Some(s) = self.step(self.at) {
            self.hit(s, t);
        }
    }

    fn hit(&mut self, s: Step, t: i64) {
        if self.hits == 0 {
            let late = self.last.is_some_and(|l| s.gap > 0 && t - l > s.gap as i64 + (s.gap as i64 / 2).max(600));
            self.mark = Some(if late { Mark::Late } else { Mark::Ok });
        }
        self.hits += 1;
        self.last = Some(t);
        self.strikes = 0;
        if self.hits >= s.n {
            self.next(self.mark.unwrap_or(Mark::Ok), t);
        }
    }

    /// Uma luta gravada contra o alvo.
    pub fn judge(target: &Target, r: &Run) -> Tally {
        let mut g = Guide::default();
        g.set(Some(target.clone()));
        let mut slot = r.slot;
        for p in &r.presses {
            let Some(c) = r.cmd(p.src) else { continue };
            g.press(c, slot, p.t as i64);
            slot = slot_of(c).or(slot);
        }
        g.tally
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Press, Src};

    fn guide(steps: &[(Cmd, u32, u32)], repeat: bool) -> Guide {
        let mut g = Guide::default();
        g.set(Some(Target { steps: steps.iter().map(|(cmd, n, gap)| Step { cmd: *cmd, n: *n, hold: false, gap: *gap }).collect(), repeat, ..Target::default() }));
        g
    }

    #[test]
    fn segue_a_ordem_e_perdoa_o_que_nao_importa() {
        let mut g = guide(&[(Cmd::Slot2, 1, 0), (Cmd::Attack, 3, 500), (Cmd::Resonance, 1, 500)], true);
        g.press(Cmd::Slot2, Some(0), 0);
        g.press(Cmd::Evade, Some(1), 50);
        g.press(Cmd::Slot2, Some(1), 100);
        g.press(Cmd::Attack, Some(1), 400);
        assert_eq!((g.at, g.hits), (1, 1));
        // Dois ataques a menos: a habilidade fecha o passo.
        g.press(Cmd::Resonance, Some(1), 800);
        assert_eq!((g.at, g.tally), (0, Tally { ok: 3, ..Tally::default() }));
        // Apertar de novo e atacar a mais não é erro.
        g.press(Cmd::Resonance, Some(1), 900);
        g.press(Cmd::Attack, Some(1), 1_000);
        assert_eq!(g.tally.wrong, 0);
    }

    #[test]
    fn pulou_atrasou_errou() {
        let mut g = guide(&[(Cmd::Resonance, 1, 0), (Cmd::Echo, 1, 500), (Cmd::Liberation, 1, 500), (Cmd::Slot2, 1, 500)], false);
        g.press(Cmd::Resonance, None, 0);
        g.press(Cmd::Liberation, None, 500);
        assert_eq!((g.at, g.tally), (3, Tally { ok: 2, missed: 1, ..Tally::default() }));
        g.press(Cmd::Break, None, 700);
        assert_eq!((g.at, g.tally.wrong), (3, 1));
        g.press(Cmd::Slot2, None, 5_000);
        assert!(g.done && g.tally.late == 1);
        // Parado tempo bastante, recomeça.
        g.press(Cmd::Resonance, None, 60_000);
        assert!(!g.done && g.at == 1);
    }

    #[test]
    fn trocar_para_quem_ja_esta_em_campo_nao_e_pulo() {
        let steps = [(Cmd::Slot1, 1, 0), (Cmd::Resonance, 1, 0), (Cmd::Slot2, 1, 0)];
        // Sem apertar o 1: a habilidade vale.
        let mut g = guide(&steps, true);
        g.press(Cmd::Resonance, Some(0), 0);
        assert_eq!((g.at, g.tally), (2, Tally { ok: 2, ..Tally::default() }));
        // Apertando o 1 mesmo assim, também.
        let mut g = guide(&steps, true);
        g.press(Cmd::Slot1, Some(0), 0);
        g.press(Cmd::Resonance, Some(0), 300);
        assert_eq!((g.at, g.tally), (2, Tally { ok: 2, ..Tally::default() }));
    }

    #[test]
    fn perdido_encontra_de_novo() {
        let far = [Cmd::Resonance, Cmd::Slot1, Cmd::Slot2, Cmd::Slot3, Cmd::Slot1, Cmd::Slot2, Cmd::Echo, Cmd::Liberation];
        let mut g = guide(&far.map(|c| (c, 1, 0)), true);
        for i in 0..3 {
            g.press(Cmd::Echo, None, 2_000 * i);
        }
        assert_eq!(g.at, 7);
    }

    #[test]
    fn da_luta_para_o_alvo_e_do_arquivo() {
        let keys = [(0, 80, Cmd::Attack), (300, 80, Cmd::Attack), (600, 80, Cmd::Evade), (900, 700, Cmd::Attack), (2_000, 80, Cmd::Slot1), (2_500, 80, Cmd::Slot2), (3_000, 80, Cmd::Resonance), (3_200, 80, Cmd::Resonance)];
        let r = Run { slot: Some(0), presses: keys.iter().map(|(t, ms, c)| Press { t: *t, ms: *ms, src: Src::Key(*c) }).collect(), ..Run::default() }.seal().unwrap();
        let t = Target::from_run(&r, 0, r.ms);
        let got: Vec<_> = t.steps.iter().map(|s| (s.cmd, s.n, s.hold, s.gap)).collect();
        assert_eq!(got, vec![(Cmd::Attack, 2, false, 0), (Cmd::Attack, 1, true, 600), (Cmd::Slot2, 1, false, 1_600), (Cmd::Resonance, 1, false, 500)]);
        assert_eq!(t.slots(), vec![Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!(serde_json::from_str::<Target>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
        // A própria luta contra o alvo dela sai inteira.
        assert_eq!(Guide::judge(&t, &r), Tally { ok: 4, ..Tally::default() });
    }
}
