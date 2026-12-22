//! Gravar a luta ([`Recorder`], no overlay) e tocá-la de novo ([`Player`], no histórico do app).
//!
//! Com a gravação ligada, ninguém precisa lembrar de começar nem de parar: a luta abre no primeiro
//! golpe com o jogo na frente e fecha sozinha depois de [`IDLE_MS`] sem nenhum. O que é curto
//! demais para ser uma luta (cliques no menu, um golpe no mapa) não é guardado. Congelar ou
//! esconder o overlay não para a gravação.

use crate::draw::icon;
use crate::input::{Device, Gamepad, Live, PAD_N};
use std::path::PathBuf;
use std::thread::JoinHandle;
use tethys_sync::overlay::{Cmd, Config, Device as Want};
use tethys_sync::run::{self, Press, Run, Src};

/// Sem golpe por isso (ms), a luta acabou. Cobre as cenas da Liberação e a troca de fase.
const IDLE_MS: i64 = 20_000;
/// De quanto em quanto (ms) a luta em andamento vai para o disco.
const SAVE_MS: i64 = 5_000;
/// Quanto o aviso do que aconteceu fica (ms).
pub const SAID_MS: i64 = 3_500;
/// Teclado e mouse, na ordem de [`Cmd::ALL`], e depois os botões do controle.
const N: usize = Cmd::N + PAD_N;

fn src(i: usize) -> Src {
    if i < Cmd::N {
        Src::Key(Cmd::ALL[i])
    } else {
        Src::Pad((i - Cmd::N) as u8)
    }
}

/// Um aviso curto, para a faixa de cima do overlay.
pub struct Said {
    pub at: i64,
    pub icon: &'static str,
    pub text: String,
}

struct Take {
    run: Run,
    /// Quando começou e o último golpe (relógio do overlay, ms).
    t0: i64,
    last: i64,
    saved: i64,
    /// O aperto de cada tecla que ainda está apertada.
    open: [Option<usize>; N],
}

pub struct Recorder {
    /// A pasta do app; sem ela (prévia, demonstração) nada é gravado.
    data: Option<PathBuf>,
    on: bool,
    /// O que a próxima luta leva: time, nomes e teclas.
    base: Run,
    held: [bool; N],
    take: Option<Take>,
    writer: Option<JoinHandle<()>>,
    pub said: Option<Said>,
}

impl Default for Recorder {
    fn default() -> Self {
        Recorder { data: None, on: false, base: Run::default(), held: [false; N], take: None, writer: None, said: None }
    }
}

/// `m:ss`.
pub fn clock(ms: i64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1_000 % 60)
}

impl Recorder {
    pub fn new(data: PathBuf) -> Self {
        Recorder { data: Some(data), ..Recorder::default() }
    }

    /// Ligada? E há quanto tempo a luta de agora corre.
    pub fn state(&self, now: i64) -> Option<Option<i64>> {
        self.on.then(|| self.take.as_ref().map(|k| (now - k.t0).max(0)))
    }

    /// O que o app escolheu: gravar ou não, o time e as teclas. Outro time é outra luta.
    pub fn set(&mut self, c: &Config, team: [u32; 3], names: [String; 3], now: i64) {
        if team != self.base.team {
            self.finish(now, false);
        }
        self.base = Run { team, names, binds: c.binds, pad: c.pad, ..Run::default() };
        self.arm(c.record, now);
    }

    /// Liga ou desliga; desligar no meio guarda a luta até aqui.
    pub fn arm(&mut self, on: bool, now: i64) {
        if on == self.on {
            return;
        }
        self.on = on;
        if on {
            self.say(icon::DOT, "Gravação ligada: começa no primeiro golpe", now);
        } else if self.take.is_some() {
            self.finish(now, true);
        } else {
            self.say(icon::DOT, "Gravação desligada", now);
        }
    }

    fn say(&mut self, icon: &'static str, text: impl Into<String>, at: i64) {
        self.said = Some(Said { at, icon, text: text.into() });
    }

    /// Uma leitura. `slot`: quem está em campo. `true` se algo mudou na tela.
    pub fn feed(&mut self, down: impl Fn(Cmd) -> bool, pad: Gamepad, slot: Option<u8>, t: i64) -> bool {
        if self.data.is_none() {
            return false;
        }
        let was = self.take.is_some();
        for i in 0..N {
            let is = if i < Cmd::N { down(Cmd::ALL[i]) } else { pad.down(i - Cmd::N) };
            if is == self.held[i] {
                continue;
            }
            self.held[i] = is;
            if is {
                self.press(i, slot, t);
            } else if let Some(k) = &mut self.take {
                if let Some(n) = k.open[i].take() {
                    let p = &mut k.run.presses[n];
                    p.ms = (t - k.t0 - p.t as i64).max(1) as u32;
                    if k.run.is_combat(src(i)) {
                        k.last = t;
                    }
                }
            }
        }
        let Some(k) = &self.take else { return was };
        // Segurar um golpe não é estar parado.
        let holding = k.open.iter().enumerate().any(|(i, o)| o.is_some() && k.run.is_combat(src(i)));
        if (!holding && t - k.last > IDLE_MS) || t - k.t0 >= run::MAX_MS || k.run.presses.len() >= run::MAX_PRESSES {
            self.finish(t, false);
        } else if t - k.saved >= SAVE_MS {
            self.partial(t);
        }
        was != self.take.is_some()
    }

    fn press(&mut self, i: usize, slot: Option<u8>, t: i64) {
        let s = src(i);
        let combat = self.base.is_combat(s);
        if self.take.is_none() {
            if !self.on || !combat {
                return;
            }
            let run = Run { at: t, slot, ..self.base.clone() };
            self.take = Some(Take { run, t0: t, last: t, saved: t, open: [None; N] });
        }
        if let Some(k) = &mut self.take {
            k.open[i] = Some(k.run.presses.len());
            k.run.presses.push(Press { t: (t - k.t0).max(0) as u32, ms: 1, src: s });
            if combat {
                k.last = t;
            }
        }
    }

    /// A luta até `t`, com o que ainda está apertado fechado ali.
    fn snapshot(k: &Take, t: i64) -> Run {
        let mut r = k.run.clone();
        for n in k.open.iter().flatten() {
            r.presses[*n].ms = (t - k.t0 - r.presses[*n].t as i64).max(1) as u32;
        }
        r
    }

    /// Guarda a luta em andamento, em outra thread: a leitura das teclas não espera o disco.
    fn partial(&mut self, t: i64) {
        // A anterior ainda está gravando: fica para a próxima leitura.
        if self.writer.as_ref().is_some_and(|w| !w.is_finished()) {
            return;
        }
        let (Some(k), Some(data)) = (&mut self.take, self.data.clone()) else { return };
        k.saved = t;
        let r = Self::snapshot(k, t);
        self.writer = Some(std::thread::spawn(move || {
            if let Some(r) = r.seal() {
                let _ = run::save_partial(&data, &r);
            }
        }));
    }

    /// Fecha a luta e a põe no histórico. `asked`: a pessoa mandou parar (o que não entra no
    /// histórico é avisado; fechando sozinha, não).
    pub fn finish(&mut self, t: i64, asked: bool) {
        let (Some(k), Some(data)) = (self.take.take(), self.data.clone()) else { return };
        // O último parcial não pode chegar depois da luta pronta.
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
        match Self::snapshot(&k, t).seal().filter(Run::worth) {
            Some(r) => match run::save(&data, &r) {
                Ok(()) => {
                    run::clear_partial(&data);
                    self.say(icon::CHECK, format!("Luta guardada · {}", clock(r.ms as i64)), t);
                }
                // O parcial fica: ele entra no histórico quando der.
                Err(_) => {
                    let _ = run::save_partial(&data, &r);
                    self.say(icon::X, "Não deu para guardar a luta: confira o espaço em disco", t);
                }
            },
            None => {
                run::clear_partial(&data);
                if asked {
                    self.say(icon::X, "Curta demais: nada foi guardado", t);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tocar de novo
// ---------------------------------------------------------------------------

/// O começo do relógio do replay: longe do zero, para nada parecer recém-apertado.
const BASE: i64 = 1_000_000;

/// Uma luta tocando: os apertos passam pelo mesmo caminho das teclas de verdade.
pub struct Player {
    pub live: Live,
    run: Run,
    /// (instante, tecla, desceu), em ordem.
    edges: Vec<(i64, usize, bool)>,
    next: usize,
    held: [bool; N],
    t: i64,
}

impl Player {
    pub fn new(run: Run) -> Self {
        let mut edges = Vec::with_capacity(run.presses.len() * 2);
        for p in &run.presses {
            let i = match p.src {
                Src::Key(c) => c as usize,
                Src::Pad(b) => Cmd::N + b as usize,
            };
            edges.push((p.t as i64, i, true));
            edges.push((p.t as i64 + p.ms as i64, i, false));
        }
        // No mesmo instante, soltar vem antes de apertar de novo.
        edges.sort_by_key(|e| (e.0, e.2));
        let mut p = Player { live: Live::default(), run, edges, next: 0, held: [false; N], t: 0 };
        p.rewind();
        p
    }

    fn rewind(&mut self) {
        let device = if self.run.presses.first().is_some_and(|p| matches!(p.src, Src::Pad(_))) { Device::Pad } else { Device::Keys };
        self.live = Live::starting(self.run.slot, device);
        (self.next, self.held, self.t) = (0, [false; N], 0);
    }

    /// A aparência de agora com as teclas de quando a luta foi gravada.
    pub fn config(&self, c: &Config) -> Config {
        Config { binds: self.run.binds, pad: self.run.pad, device: Want::Auto, guide: false, ..*c }
    }

    /// Leva a luta até `t` (ms do começo dela) e devolve o relógio do desenho.
    pub fn seek(&mut self, t: i64, c: &Config) -> i64 {
        if t < self.t {
            self.rewind();
        }
        self.live.set_config(&self.config(c));
        while let Some((at, i, down)) = self.edges.get(self.next).copied().filter(|e| e.0 <= t) {
            self.next += 1;
            self.held[i] = down;
            self.feed(at);
        }
        self.t = t;
        self.feed(t);
        BASE + t
    }

    fn feed(&mut self, t: i64) {
        let held = &self.held;
        self.live.feed(|c| held[c as usize], Gamepad::pressing(&held[Cmd::N..]), BASE + t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_luta_abre_no_golpe_fecha_parada_e_toca_igual() {
        let data = std::env::temp_dir().join(format!("tethys-rec-{}", std::process::id()));
        let mut r = Recorder::new(data.clone());
        r.arm(true, 0);
        // Andar não começa; o primeiro golpe, sim.
        r.feed(|c| c == Cmd::Up, Gamepad::default(), None, 1_000);
        assert_eq!(r.state(1_000), Some(None));
        for i in 0..10 {
            let (t, k) = (2_000 + i * 1_000, [Cmd::Attack, Cmd::Slot2, Cmd::Resonance][i as usize % 3]);
            r.feed(|c| c == k, Gamepad::default(), Some(0), t);
            r.feed(|_| false, Gamepad::default(), Some(0), t + 100);
        }
        assert_eq!(r.state(12_000), Some(Some(10_000)));
        r.feed(|_| false, Gamepad::default(), Some(0), 40_000);
        assert_eq!(r.state(40_000), Some(None));
        let files = run::files(&data);
        assert_eq!(files.len(), 1);
        let saved = run::load(&files[0].0).unwrap();
        assert_eq!((saved.presses.len(), saved.ms), (10, 9_100));
        let mut p = Player::new(saved);
        p.seek(9_000, &Config::default());
        assert_eq!(p.live.active, Some(1));
        let full = p.live.marks.len();
        // Voltar e ir de novo dá no mesmo.
        p.seek(1_500, &Config::default());
        assert!(p.live.marks.len() < full);
        p.seek(9_000, &Config::default());
        assert_eq!(p.live.marks.len(), full);
        let _ = std::fs::remove_dir_all(data);
    }
}
