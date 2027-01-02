//! Rotação alvo: a sequência que a pessoa quer fazer ([`Target`]) e quem acompanha os apertos e diz
//! qual é o próximo ([`Guide`]).
//!
//! - Só entram os comandos de luta ([`crate::run::combat`]): esquivar, pular e andar nunca são erro.
//! - O guia perdoa o que não muda a rotação: ataque a mais, apertar a mesma tecla de novo e trocar
//!   para quem já está em campo. Pulou um passo, ele segue de onde a pessoa está.
//! - Ficam em `overlay/alvos.json`: o app escreve, o overlay relê quando muda.

use crate::overlay::{read_json, write_json, Cmd};
use crate::run::{combat, slot_of, Run};
use crate::series::{self, Tap, AGAIN_MS, HOLD_MS};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::Path;

pub const FILE: &str = "alvos.json";
/// Passos de um alvo e alvos guardados: o que passa disso é arquivo estragado.
pub const MAX_STEPS: usize = 400;
const MAX_TARGETS: usize = 50;
/// Ataques que um passo cobra: daí em diante são ataques a mais, que nunca são erro.
const MAX_HITS: u32 = 20;
/// O maior tempo que um passo cobra, entre um e outro ou segurando (ms).
pub const MAX_MS: u32 = 60_000;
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
    /// Quanto segurar (ms; 0 = só tocar). Nunca menos que [`HOLD_MS`].
    pub hold: u32,
    /// Tempo desde o último toque do passo anterior (ms; 0 = sem cobrar tempo).
    pub gap: u32,
}

impl Step {
    pub fn new(cmd: Cmd) -> Step {
        Step { cmd, n: 1, hold: 0, gap: 0 }
    }

    /// Por quanto tempo segurar já vale (ms): um pouco menos que o pedido, que ninguém solta no
    /// milésimo.
    fn need(&self) -> i64 {
        (self.hold as i64 * 9 / 10).max(HOLD_MS)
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
    /// Quanto segurar em cada passo (ms). Separado dos passos: um alvo de antes disso abre igual, e
    /// um de agora abre no app antigo.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    holds: Vec<u32>,
}

impl From<Raw> for Target {
    fn from(r: Raw) -> Self {
        let holds = r.holds.into_iter().chain(std::iter::repeat(0));
        let steps = r.steps.into_iter().zip(holds).take(MAX_STEPS).filter_map(|((c, n, hold, gap), ms)| {
            let cmd = Cmd::ALL.into_iter().find(|x| x.key() == c && combat(*x))?;
            let hold = if hold && slot_of(cmd).is_none() { ms.clamp(HOLD_MS as u32, MAX_MS) } else { 0 };
            Some(Step { cmd, n: if cmd == Cmd::Attack && hold == 0 { n.clamp(1, MAX_HITS) } else { 1 }, hold, gap: gap.min(MAX_MS) })
        });
        Target { name: r.name.chars().take(60).collect(), team: r.team, slot: r.slot.filter(|s| *s < 3), repeat: r.repeat, steps: steps.collect() }
    }
}

impl From<Target> for Raw {
    fn from(t: Target) -> Self {
        let holds = if t.steps.iter().any(|s| s.hold > 0) { t.steps.iter().map(|s| s.hold).collect() } else { Vec::new() };
        let steps = t.steps.iter().map(|s| (s.cmd.key().to_owned(), s.n, s.hold > 0, s.gap)).collect();
        Raw { name: t.name, team: t.team, slot: t.slot, repeat: t.repeat, steps, holds }
    }
}

impl Target {
    /// A sequência de um trecho da luta (ms): um passo por série de toques ([`crate::series`]), na
    /// ordem em que começaram. Ataques seguidos viram um passo só.
    pub fn from_run(r: &Run, from: u32, to: u32) -> Target {
        let mut slot = r.slot;
        let mut start = None;
        // Os toques que entram, e o comando de cada um.
        let (mut taps, mut cmds) = (Vec::new(), Vec::new());
        for p in r.presses.iter().take_while(|p| p.t < to) {
            let Some(c) = r.cmd(p.src).filter(|c| combat(*c)) else { continue };
            let enters = slot_of(c);
            let moved = enters.is_some() && enters != slot;
            if p.t >= from {
                start.get_or_insert(slot);
            }
            if moved {
                slot = enters;
            }
            if p.t < from || (enters.is_some() && !moved) {
                continue;
            }
            // Segurar a tecla da troca é só trocar.
            let (t, ms) = (p.t as i64, if enters.is_some() { 0 } else { p.ms as i64 });
            taps.push(Tap { key: c as usize, window: series::window(Some(c)), slot, t, end: t + ms });
            cmds.push(c);
        }
        let mut steps: Vec<Step> = Vec::new();
        // O último toque do passo anterior.
        let mut last = 0;
        for s in series::group(taps) {
            let c = cmds[s.first];
            let hold = if s.hold { ((s.end - s.t0()) as u32).min(MAX_MS) } else { 0 };
            let room = steps.len() < MAX_STEPS;
            match steps.last_mut() {
                Some(p) if p.cmd == c && c == Cmd::Attack && hold == 0 && p.hold == 0 => p.n = (p.n + s.n()).min(MAX_HITS),
                _ if !room => break,
                // Começou com o anterior ainda em andamento: não há tempo a cobrar.
                p => {
                    let gap = if p.is_some() { (s.t0() - last).max(0) as u32 } else { 0 };
                    steps.push(Step { cmd: c, n: if c == Cmd::Attack { s.n().min(MAX_HITS) } else { 1 }, hold, gap });
                }
            }
            last = s.t1();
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
    /// O último toque de cada comando e se a série dele já foi aceita. Insistir na tecla não conta
    /// de novo, nem como passo nem como erro.
    tapped: [Option<(i64, bool)>; Cmd::N],
    /// Os comandos apertados agora: desde quando, e se soltar cedo é perdoado (insistência).
    down: [Option<(i64, bool)>; Cmd::N],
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
        self.tick(t);
        if self.last.is_some_and(|l| t - l > IDLE_MS) {
            self.restart();
        }
        let enters = slot_of(c);
        if enters.is_some() && enters != slot {
            self.tapped = Default::default();
        }
        let wrong = self.tally.wrong;
        // Atacar a mais ou insistir no passo que acabou de sair: o tempo até o próximo conta daqui.
        let held_on = self.past.back().and_then(|p| self.step(p.0)).is_some_and(|s| s.cmd == c) && self.hits == 0;
        let same = self.tapped[c as usize].filter(|x| t - x.0 < AGAIN_MS && c != Cmd::Attack && enters.is_none());
        self.down[c as usize] = enters.is_none().then_some((t, same.is_some()));
        match same {
            // Insistindo na que já foi, mas agora o passo é segurar a mesma: pode ser este toque.
            Some((_, true)) if self.step(self.at).is_some_and(|s| s.cmd == c && s.hold > 0) => self.take(c, slot, t),
            Some((_, true)) => {}
            Some((_, false)) if self.step(self.at).is_none_or(|s| s.cmd != c) => {}
            _ => self.take(c, slot, t),
        }
        if held_on && self.last.is_some() && !self.done {
            self.last = Some(t);
        }
        let taken = same.is_some_and(|x| x.1) || self.tally.wrong == wrong;
        self.tapped[c as usize] = Some((t, taken));
        // Quem saiu levou junto o que segurava.
        if enters.is_some() && enters != slot {
            self.down = Default::default();
        }
    }

    /// Um comando subiu.
    pub fn release(&mut self, c: Cmd, t: i64) {
        if self.target.is_none() {
            return;
        }
        self.tick(t);
        let Some((t0, forgiven)) = self.down[c as usize].take() else { return };
        if t - t0 >= HOLD_MS {
            // Segurou, mas soltou antes do pedido.
            if let Some(k) = self.holds(c) {
                self.held(k, t0, t, Mark::Late);
            }
        } else if self.step(self.at).is_some_and(|s| s.cmd == c && s.hold > 0) && c != Cmd::Attack && !forgiven && !self.done {
            // Só tocou onde era para segurar. O ataque não: esse é só um ataque a mais.
            self.err(t);
            self.tapped[c as usize] = Some((t0, false));
        }
    }

    /// O tempo passou: fecha o passo de segurar que já durou o pedido. `true` se fechou.
    pub fn tick(&mut self, t: i64) -> bool {
        let Some((c, k, t0, need)) = self.holding() else { return false };
        if t - t0 < need {
            return false;
        }
        self.held(k, t0, t0 + need, Mark::Ok);
        // Segurar fecha a série: o próximo toque da mesma tecla é outro uso.
        (self.tapped[c as usize], self.down[c as usize]) = (None, None);
        true
    }

    /// Quanto do passo de segurar já foi (0–1), enquanto está apertado.
    pub fn charge(&self, t: i64) -> Option<f32> {
        let (_, k, t0, need) = self.holding()?;
        (k == 0).then(|| ((t - t0) as f32 / need as f32).clamp(0.0, 1.0))
    }

    /// O comando do passo de segurar, se está apertado: ele, a quantos passos está, desde quando e
    /// por quanto tempo.
    fn holding(&self) -> Option<(Cmd, usize, i64, i64)> {
        let s = self.step(self.at)?;
        let (t0, k) = (self.down[s.cmd as usize]?.0, self.holds(s.cmd)?);
        Some((s.cmd, k, t0, self.step(self.ahead(k)?)?.need()))
    }

    /// A quantos passos está o de segurar este comando: é o de agora ou, com algum ataque já dado, o
    /// seguinte (os ataques que faltavam não são cobrados).
    fn holds(&self, c: Cmd) -> Option<usize> {
        let asks = |k: usize| self.ahead(k).and_then(|i| self.step(i)).is_some_and(|s| s.cmd == c && s.hold > 0);
        if asks(0) {
            Some(0)
        } else {
            (c == Cmd::Attack && self.hits > 0 && self.step(self.at)?.cmd == c && asks(1)).then_some(1)
        }
    }

    /// Fecha o passo de segurar que está a `k` passos, apertado em `t0`.
    fn held(&mut self, k: usize, t0: i64, t: i64, m: Mark) {
        for _ in 0..k {
            self.next(self.mark.unwrap_or(Mark::Ok), t);
        }
        let late = self.mark == Some(Mark::Late);
        self.last = Some(t0);
        self.strikes = 0;
        self.next(if late { Mark::Late } else { m }, t);
    }

    fn err(&mut self, t: i64) {
        self.tally.wrong += 1;
        self.wrong = Some(t);
        self.strikes += 1;
    }

    /// O próximo passo chegou com o de segurar ainda apertado. Vale se o alvo também é assim (o
    /// seguinte entra antes de soltar) ou se já segurou o bastante.
    fn let_go(&mut self, c: Cmd, t: i64) {
        let Some(s) = self.step(self.at).filter(|s| s.hold > 0 && s.cmd != c && !self.done) else { return };
        let Some(next) = self.ahead(1).and_then(|i| self.step(i)).filter(|n| n.cmd == c) else { return };
        let Some((t0, _)) = self.down[s.cmd as usize] else { return };
        let need = if next.gap > 0 { s.need().min(next.gap as i64 * 9 / 10) } else { s.need() };
        if t - t0 >= need {
            self.held(0, t0, t, Mark::Ok);
        } else if t - t0 >= HOLD_MS {
            self.held(0, t0, t, Mark::Late);
        }
    }

    /// Um comando novo, e não a insistência num que já foi.
    fn take(&mut self, c: Cmd, slot: Option<u8>, t: i64) {
        self.let_go(c, t);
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
            self.let_go(c, t);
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
        self.err(t);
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
        // Segurar só vale depois de segurar: quem fecha é o tempo ([`Guide::tick`]).
        if s.hold > 0 {
            return;
        }
        // Este toque já foi um passo: não é também o de segurar que vem depois. O ataque pode ser:
        // tocar uma vez a menos e já segurar é a mesma sequência.
        if s.cmd != Cmd::Attack {
            self.down[s.cmd as usize] = None;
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
        // Descer e subir em ordem; no mesmo instante, soltar vem antes de apertar de novo.
        let mut edges: Vec<(u32, bool, Cmd)> = Vec::with_capacity(r.presses.len() * 2);
        for p in &r.presses {
            if let Some(c) = r.cmd(p.src) {
                edges.extend([(p.t, true, c), (p.t + p.ms.max(1), false, c)]);
            }
        }
        edges.sort_by_key(|e| (e.0, e.1));
        for (t, down, c) in edges {
            if down {
                g.press(c, slot, t as i64);
                slot = slot_of(c).or(slot);
            } else {
                g.release(c, t as i64);
            }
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
        g.set(Some(Target { steps: steps.iter().map(|(cmd, n, gap)| Step { cmd: *cmd, n: *n, hold: 0, gap: *gap }).collect(), repeat, ..Target::default() }));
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
        assert_eq!(got, vec![(Cmd::Attack, 2, 0, 0), (Cmd::Attack, 1, 700, 600), (Cmd::Slot2, 1, 0, 1_600), (Cmd::Resonance, 1, 0, 500)]);
        assert_eq!(t.slots(), vec![Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!(serde_json::from_str::<Target>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
        // A própria luta contra o alvo dela sai inteira.
        assert_eq!(Guide::judge(&t, &r), Tally { ok: 4, ..Tally::default() });
    }

    /// Apertando rápido, com a habilidade e o Eco no meio do ataque: um passo por comando, e a
    /// própria luta continua valendo inteira contra o alvo dela.
    #[test]
    fn quem_aperta_rapido_tem_um_alvo_limpo() {
        let mash = |from: u32, n: u32, every: u32, c: Cmd| (0..n).map(move |i| Press { t: from + i * every, ms: 80, src: Src::Key(c) });
        let mut presses: Vec<Press> = mash(0, 40, 170, Cmd::Attack).collect();
        presses.extend(mash(1_000, 12, 200, Cmd::Resonance));
        presses.extend(mash(2_900, 4, 210, Cmd::Echo));
        presses.extend(mash(7_500, 3, 200, Cmd::Slot2));
        presses.extend(mash(8_600, 25, 170, Cmd::Attack));
        presses.extend(mash(9_000, 9, 190, Cmd::Liberation));
        let r = Run { slot: Some(0), presses, ..Run::default() }.seal().unwrap();
        let t = Target::from_run(&r, 0, r.ms);
        let got: Vec<_> = t.steps.iter().map(|s| (s.cmd, s.n)).collect();
        assert_eq!(got, vec![(Cmd::Attack, 20), (Cmd::Resonance, 1), (Cmd::Echo, 1), (Cmd::Slot2, 1), (Cmd::Attack, 20), (Cmd::Liberation, 1)]);
        assert_eq!(Guide::judge(&t, &r), Tally { ok: 6, ..Tally::default() });
    }

    #[test]
    fn insistir_no_erro_e_um_erro_so() {
        let mut g = guide(&[(Cmd::Resonance, 1, 0), (Cmd::Slot2, 1, 0), (Cmd::Slot3, 1, 0)], false);
        for i in 0..6 {
            g.press(Cmd::Liberation, None, i * 200);
        }
        assert_eq!((g.at, g.tally.wrong), (0, 1));
    }

    fn holds(c: Cmd, hold: u32) -> Guide {
        let mut g = Guide::default();
        let steps = vec![Step { n: 3, ..Step::new(Cmd::Attack) }, Step { hold, ..Step::new(c) }, Step::new(Cmd::Echo), Step::new(Cmd::Slot2)];
        g.set(Some(Target { steps, ..Target::default() }));
        for i in 0..3 {
            g.press(Cmd::Attack, Some(0), i * 200);
            g.release(Cmd::Attack, i * 200 + 80);
        }
        assert_eq!((g.at, g.tally.ok), (1, 1));
        g
    }

    #[test]
    fn segurar_so_vale_segurando() {
        // Tocar não basta, e é um erro só por mais que insista.
        let mut g = holds(Cmd::Resonance, 1_000);
        for i in 0..3 {
            g.press(Cmd::Resonance, Some(0), 1_000 + i * 200);
            g.release(Cmd::Resonance, 1_080 + i * 200);
        }
        assert_eq!((g.at, g.tally.wrong), (1, 1));
        // Segurando, fecha no tempo pedido, ainda com a tecla embaixo.
        g.press(Cmd::Resonance, Some(0), 2_000);
        assert!(!g.tick(2_500) && g.charge(2_450) == Some(0.5));
        assert!(g.tick(2_950));
        assert_eq!((g.at, g.tally.ok), (2, 2));
        // Soltou antes do pedido: conta, mas fora do tempo.
        let mut g = holds(Cmd::Resonance, 1_000);
        g.press(Cmd::Resonance, Some(0), 1_000);
        g.release(Cmd::Resonance, 1_500);
        assert_eq!((g.at, g.tally.late, g.tally.wrong), (2, 1, 0));
        // No ataque, tocar é só atacar a mais.
        let mut g = holds(Cmd::Attack, 600);
        g.press(Cmd::Attack, Some(0), 600);
        g.release(Cmd::Attack, 680);
        assert_eq!((g.at, g.tally.wrong), (1, 0));
        // Nunca segurou e seguiu: pulou o passo.
        g.press(Cmd::Echo, Some(0), 900);
        assert_eq!((g.at, g.tally.missed), (3, 1));
    }

    /// Segurar depois de insistir, com outro comando no meio e com a mesma tecla logo depois: a luta
    /// vira um passo para cada, e continua inteira contra o próprio alvo.
    #[test]
    fn segurar_no_meio_de_tudo_vira_um_passo_proprio() {
        let keys = [
            (0, 80, Cmd::Resonance),
            (200, 80, Cmd::Resonance),
            (400, 900, Cmd::Resonance),
            (1_400, 80, Cmd::Resonance),
            (2_600, 2_000, Cmd::Attack),
            (3_100, 80, Cmd::Liberation),
            (5_000, 80, Cmd::Attack),
            (5_200, 1_500, Cmd::Attack),
            (5_300, 80, Cmd::Echo),
        ];
        let r = Run { slot: Some(0), presses: keys.iter().map(|(t, ms, c)| Press { t: *t, ms: *ms, src: Src::Key(*c) }).collect(), ..Run::default() }.seal().unwrap();
        let t = Target::from_run(&r, 0, r.ms);
        let got: Vec<_> = t.steps.iter().map(|s| (s.cmd, s.n, s.hold)).collect();
        use Cmd::*;
        assert_eq!(got, vec![(Resonance, 1, 0), (Resonance, 1, 900), (Resonance, 1, 0), (Attack, 1, 2_000), (Liberation, 1, 0), (Attack, 1, 0), (Attack, 1, 1_500), (Echo, 1, 0)]);
        assert_eq!(Guide::judge(&t, &r), Tally { ok: 8, ..Tally::default() });
        assert_eq!(serde_json::from_str::<Target>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
    }

    #[test]
    fn alvo_de_antes_do_tempo_de_segurar_abre() {
        let t: Target = serde_json::from_str(r#"{"steps":[["attack",1,true,0],["resonance",1,false,500]]}"#).unwrap();
        assert_eq!(t.steps.iter().map(|s| s.hold).collect::<Vec<_>>(), vec![HOLD_MS as u32, 0]);
    }
}
