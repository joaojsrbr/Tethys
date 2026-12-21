//! Os comandos do jogo e a leitura deles (teclado, mouse e controle), a cada 4 ms.
//!
//! Só os comandos do esquema padrão entram, e só com a janela do jogo na frente.

use crate::win;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tethys_sync::overlay::{self, Skill};

/// Intervalo de leitura: 4 ms pega até toque rápido de 30 ms.
const POLL: Duration = Duration::from_millis(4);
/// Segurado a partir disso (ms) vira a ação de segurar (ataque pesado, corrida).
pub const HOLD_MS: i64 = 300;
/// Quanto cada ação fica na linha de palavras (ms).
pub const TRAIL_LIFE: i64 = 3_200;
/// Mesma ação dentro disso (ms) soma no "×n" em vez de abrir outra.
const TRAIL_MERGE: i64 = 1_400;
const TRAIL_MAX: usize = 6;
/// A linha do tempo guarda até isso (ms): o máximo que ela mostra.
const HISTORY_MS: i64 = 16_000;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Grupo do comando (a sequência mostra os do esquema em uso: teclado e mouse ou controle).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    Attack,
    Resonance,
    Liberation,
    Echo,
    Evade,
    PadFace,
    PadShoulder,
    PadDpad,
    PadStick,
}

impl Lane {
    pub const KEYS: [Lane; 5] = [Lane::Attack, Lane::Resonance, Lane::Liberation, Lane::Echo, Lane::Evade];
    pub const PAD: [Lane; 4] = [Lane::PadFace, Lane::PadShoulder, Lane::PadDpad, Lane::PadStick];
}

/// Uma tecla do teclado no lugar dela: coluna e linha em unidades de tecla, largura idem.
pub struct KeyDef {
    pub vk: i32,
    pub cap: &'static str,
    pub col: f32,
    pub row: f32,
    pub w: f32,
    /// Ação ao tocar (`None`: movimento, que não entra na linha de palavras).
    pub tap: Option<&'static str>,
    /// Ação ao segurar, quando muda.
    pub hold: Option<&'static str>,
    pub lane: Option<Lane>,
    /// Habilidade do personagem em campo que a tecla manda (para o ícone).
    pub skill: Option<Skill>,
    /// Troca para a vaga (0–2).
    pub switch: Option<u8>,
}

#[allow(clippy::too_many_arguments)]
const fn k(vk: i32, cap: &'static str, col: f32, row: f32, w: f32, tap: Option<&'static str>, hold: Option<&'static str>, lane: Option<Lane>, skill: Option<Skill>, switch: Option<u8>) -> KeyDef {
    KeyDef { vk, cap, col, row, w, tap, hold, lane, skill, switch }
}

/// O esquema padrão do PC, nas posições de um teclado de verdade (cada fileira deslocada como no
/// teclado). Só as teclas que o jogo usa em combate.
pub const KEYS: [KeyDef; 12] = [
    k(0x31, "1", 0.0, 0.0, 1.0, Some("Troca 1"), None, None, None, Some(0)),
    k(0x32, "2", 1.0, 0.0, 1.0, Some("Troca 2"), None, None, None, Some(1)),
    k(0x33, "3", 2.0, 0.0, 1.0, Some("Troca 3"), None, None, None, Some(2)),
    k(0x51, "Q", 0.5, 1.0, 1.0, Some("Eco"), Some("Eco segurado"), Some(Lane::Echo), None, None),
    k(0x57, "W", 1.5, 1.0, 1.0, None, None, None, None, None),
    k(0x45, "E", 2.5, 1.0, 1.0, Some("Habilidade"), Some("Habilidade segurada"), Some(Lane::Resonance), Some(Skill::Resonance), None),
    k(0x52, "R", 3.5, 1.0, 1.0, Some("Libertação"), None, Some(Lane::Liberation), Some(Skill::Liberation), None),
    k(0x41, "A", 0.75, 2.0, 1.0, None, None, None, None, None),
    k(0x53, "S", 1.75, 2.0, 1.0, None, None, None, None, None),
    k(0x44, "D", 2.75, 2.0, 1.0, None, None, None, None, None),
    k(0xA0, "Shift", 0.0, 3.0, 1.9, Some("Esquiva"), Some("Corrida"), Some(Lane::Evade), None, None),
    k(0x20, "Espaço", 1.9, 3.0, 3.1, Some("Pulo"), None, Some(Lane::Evade), None, None),
];

/// Mouse: esquerdo, direito, meio. A legenda é a da linha do tempo.
pub const MOUSE: [KeyDef; 3] = [
    k(0x01, "ESQ", 0.0, 0.0, 0.0, Some("Ataque"), Some("Ataque pesado"), Some(Lane::Attack), Some(Skill::Attack), None),
    k(0x02, "DIR", 0.0, 0.0, 0.0, Some("Esquiva"), None, Some(Lane::Evade), None, None),
    k(0x04, "MEIO", 0.0, 0.0, 0.0, Some("Mirar alvo"), None, None, None, None),
];

/// Botões do controle (bits do XInput) e o nome escrito neles. O controle não leva nome de ação
/// nem ícone: o esquema do controle muda por opção do jogo, e o nome do botão nunca erra.
pub struct PadDef {
    pub bit: u16,
    pub name: &'static str,
    pub lane: Lane,
}

pub const PAD: [PadDef; 14] = [
    PadDef { bit: 0x1000, name: "A", lane: Lane::PadFace },
    PadDef { bit: 0x2000, name: "B", lane: Lane::PadFace },
    PadDef { bit: 0x4000, name: "X", lane: Lane::PadFace },
    PadDef { bit: 0x8000, name: "Y", lane: Lane::PadFace },
    PadDef { bit: 0x0100, name: "LB", lane: Lane::PadShoulder },
    PadDef { bit: 0x0200, name: "RB", lane: Lane::PadShoulder },
    PadDef { bit: 0x0040, name: "L3", lane: Lane::PadStick },
    PadDef { bit: 0x0080, name: "R3", lane: Lane::PadStick },
    PadDef { bit: 0x0001, name: "Cima", lane: Lane::PadDpad },
    PadDef { bit: 0x0002, name: "Baixo", lane: Lane::PadDpad },
    PadDef { bit: 0x0004, name: "Esquerda", lane: Lane::PadDpad },
    PadDef { bit: 0x0008, name: "Direita", lane: Lane::PadDpad },
    PadDef { bit: 0x0020, name: "Exibir", lane: Lane::PadDpad },
    PadDef { bit: 0x0010, name: "Menu", lane: Lane::PadDpad },
];
/// Gatilhos (LT, RT) contam como botão a partir disso (0–255), como o XInput sugere.
const TRIGGER_ON: u8 = 30;
pub const PAD_LT: usize = PAD.len();
pub const PAD_RT: usize = PAD.len() + 1;
pub const PAD_N: usize = PAD.len() + 2;

pub fn pad_name(i: usize) -> &'static str {
    match i {
        PAD_LT => "LT",
        PAD_RT => "RT",
        _ => PAD[i].name,
    }
}

pub fn pad_index(name: &str) -> usize {
    (0..PAD_N).find(|i| pad_name(*i) == name).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Estado
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Device {
    #[default]
    Keys,
    Pad,
}

/// Uma ação na linha de palavras.
#[derive(Clone)]
pub struct Trail {
    pub label: &'static str,
    pub n: u32,
    pub last: i64,
    /// Quem abriu a entrada (para trocar por "segurado" ao soltar).
    src: usize,
}

/// Uma marca na linha do tempo: o comando, quando desceu e quando subiu.
#[derive(Clone, Debug)]
pub struct Mark {
    pub lane: Lane,
    pub cap: &'static str,
    pub skill: Option<Skill>,
    /// A ação, como a lista mostra ("Ataque", "Ataque pesado"; no controle, o botão).
    pub label: &'static str,
    /// Vaga em campo quando apertou (`None` = ainda não se sabe quem está em campo).
    pub slot: Option<u8>,
    pub t0: i64,
    pub t1: Option<i64>,
    src: usize,
}

/// Um comando: apertado desde quando, o último toque (para o pulso) e quando soltou.
#[derive(Clone, Copy, Default)]
pub struct Btn {
    pub since: Option<i64>,
    pub hit: i64,
    pub up: i64,
}

/// O que a leitura publica para o desenho.
pub struct Live {
    pub keys: [Btn; KEYS.len()],
    pub mouse: [Btn; MOUSE.len()],
    pub pad: [Btn; PAD_N],
    pub pad_state: win::Gamepad,
    pub trail: VecDeque<Trail>,
    pub marks: VecDeque<Mark>,
    /// Trocas de personagem: quando e para qual vaga.
    pub switches: VecDeque<(i64, u8)>,
    /// Quem está em campo (só se sabe depois da primeira troca).
    pub active: Option<u8>,
    pub device: Device,
    pub last_input: i64,
    pub game: bool,
    pub stop: bool,
    /// Config, time ou lugar mudaram no disco.
    pub reload: bool,
    /// Ctrl+Shift+O: liga ou desliga o modo Ajustar.
    pub toggle_adjust: bool,
    /// Modo Ajustar ligado (quem desenha avisa): com o próprio overlay na frente, os comandos
    /// também aparecem, para testar sem o jogo.
    pub adjust: bool,
    /// O mouse está mexendo na moldura ou na barra: esses cliques não são comandos.
    pub mouse_busy: bool,
    /// A última janela na frente que não era o overlay (o foco volta para ela no Pronto).
    pub behind: isize,
}

impl Default for Live {
    fn default() -> Self {
        Live {
            keys: [Btn::default(); KEYS.len()],
            mouse: [Btn::default(); MOUSE.len()],
            pad: [Btn::default(); PAD_N],
            pad_state: win::Gamepad::default(),
            trail: VecDeque::new(),
            marks: VecDeque::new(),
            switches: VecDeque::new(),
            active: None,
            device: Device::Keys,
            last_input: 0,
            game: false,
            stop: false,
            reload: true,
            toggle_adjust: false,
            adjust: false,
            mouse_busy: false,
            behind: 0,
        }
    }
}

impl Live {
    fn push_word(&mut self, label: &'static str, src: usize, t: i64) {
        match self.trail.back_mut() {
            Some(last) if last.label == label && t - last.last < TRAIL_MERGE => {
                last.n += 1;
                last.last = t;
            }
            _ => self.trail.push_back(Trail { label, n: 1, last: t, src }),
        }
        while self.trail.len() > TRAIL_MAX {
            self.trail.pop_front();
        }
    }

    /// Soltou depois de segurar: o último toque daquele comando vira a ação de segurar.
    fn held_word(&mut self, label: &'static str, src: usize, t: i64) {
        match self.trail.back_mut() {
            Some(last) if last.src == src && last.n == 1 => {
                last.label = label;
                last.last = t;
            }
            Some(last) if last.src == src => {
                last.n -= 1;
                self.push_word(label, src, t);
            }
            _ => self.push_word(label, src, t),
        }
    }

    fn mark_down(&mut self, lane: Lane, cap: &'static str, skill: Option<Skill>, label: &'static str, src: usize, t: i64) {
        self.marks.push_back(Mark { lane, cap, skill, label, slot: self.active, t0: t, t1: None, src });
    }

    /// Soltou; `held` troca o nome da ação quando segurar muda o que ela é.
    fn mark_up(&mut self, src: usize, t: i64, held: Option<&'static str>) {
        if let Some(m) = self.marks.iter_mut().rev().find(|m| m.src == src && m.t1.is_none()) {
            m.t1 = Some(t);
            if let Some(h) = held {
                m.label = h;
            }
        }
    }

    fn switch_to(&mut self, slot: u8, t: i64) {
        if self.active != Some(slot) {
            self.active = Some(slot);
            self.switches.push_back((t, slot));
        }
    }

    fn prune(&mut self, t: i64) {
        while self.marks.front().is_some_and(|m| m.t1.is_some_and(|e| t - e > HISTORY_MS)) {
            self.marks.pop_front();
        }
        // A última troca antiga fica: ela diz quem estava em campo no começo da janela.
        while self.switches.len() > 1 && self.switches.get(1).is_some_and(|s| t - s.0 > HISTORY_MS) {
            self.switches.pop_front();
        }
    }

    /// Algum comando apertado agora.
    pub fn busy(&self) -> bool {
        self.keys.iter().chain(&self.mouse).chain(&self.pad).any(|b| b.since.is_some())
    }
}

/// Atualiza um comando com o estado lido: `Some(true)` desceu, `Some(false)` subiu.
fn step(b: &mut Btn, down: bool, t: i64) -> Option<bool> {
    match (b.since, down) {
        (None, true) => {
            b.since = Some(t);
            b.hit = t;
            Some(true)
        }
        (Some(_), false) => {
            b.since = None;
            b.up = t;
            Some(false)
        }
        _ => None,
    }
}

/// Fonte de cada comando: teclado 0.., mouse 100.., controle 200..
const SRC_MOUSE: usize = 100;
const SRC_PAD: usize = 200;

/// Tecla ou botão do mouse: desceu/subiu, com palavras, marcas e trocas.
fn key_event(l: &mut Live, d: &KeyDef, src: usize, ev: Option<bool>, held_for: Option<i64>, t: i64) -> bool {
    match ev {
        Some(true) => {
            if let Some(s) = d.switch {
                l.switch_to(s, t);
            }
            if let Some(a) = d.tap {
                l.push_word(a, src, t);
            }
            if let Some(lane) = d.lane {
                l.mark_down(lane, d.cap, d.skill, d.tap.unwrap_or(d.cap), src, t);
            }
            l.device = Device::Keys;
            l.last_input = t;
            true
        }
        Some(false) => {
            let held = d.hold.filter(|_| held_for.is_some_and(|h| h >= HOLD_MS));
            if let Some(a) = held {
                l.held_word(a, src, t);
            }
            l.mark_up(src, t, held);
            true
        }
        None => false,
    }
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn read(data: PathBuf, parent: Option<u32>, live: Arc<Mutex<Live>>, ctx: egui::Context, demo_mode: bool) {
    let parent = parent.and_then(win::Process::open);
    let (mut fg, mut game, mut own) = (0isize, false, false);
    let mut pad_user: Option<u32> = None;
    let mut last_scan = i64::MIN;
    let mut last_beat = i64::MIN;
    let mut last_files = i64::MIN;
    let watched = [overlay::CONFIG, overlay::TEAM, overlay::PLACE].map(|f| overlay::dir(&data).join(f));
    let mut stamps = watched.clone().map(|p| mtime(&p));
    // Atalho do modo Ajustar. Funciona fora do jogo também (para trazer a barra de volta na área
    // de trabalho); lê só essas três teclas.
    let mut hotkey = false;
    loop {
        let t = now_ms();
        let h = win::foreground();
        if h != fg {
            fg = h;
            own = win::is_own(h);
            game = win::is_game(h);
        } else if !game && !own && t.saturating_sub(last_beat) >= 1_000 {
            // O jogo cria a janela antes de pôr o título: confere de novo a cada segundo.
            game = win::is_game(h);
        }
        #[cfg(debug_assertions)]
        let fake = demo_mode.then(|| demo(t));
        #[cfg(not(debug_assertions))]
        let fake: Option<(Vec<i32>, Option<win::Gamepad>)> = {
            let _ = demo_mode;
            None
        };
        let game = game || fake.is_some();
        let key_down = |vk: i32| match &fake {
            Some((keys, _)) => keys.contains(&vk),
            None => win::down(vk),
        };
        // Controle: procurar um ligado custa (o XInput demora com porta vazia), então só a cada 1 s.
        let real_pad = match pad_user {
            Some(u) => win::pad(u).or_else(|| {
                pad_user = None;
                None
            }),
            None if t.saturating_sub(last_scan) > 1_000 => {
                last_scan = t;
                (0..4).find_map(|u| win::pad(u).map(|p| (u, p))).map(|(u, p)| {
                    pad_user = Some(u);
                    p
                })
            }
            None => None,
        };
        let mut l = live.lock().unwrap();
        if h != 0 && !own {
            l.behind = h;
        }
        // Lê com o jogo na frente ou, no modo Ajustar, com o overlay na frente (para testar).
        let reading = game || (own && l.adjust);
        let pad = match &fake {
            Some((_, p)) => p.unwrap_or_default(),
            None => real_pad.filter(|_| reading).unwrap_or_default(),
        };
        let mut changed = l.game != game;
        l.game = game;
        let combo = win::down(0x11) && win::down(0x10) && win::down(0x4F);
        if combo && !hotkey {
            l.toggle_adjust = true;
            changed = true;
        }
        hotkey = combo;
        for (i, d) in KEYS.iter().enumerate() {
            let held_for = l.keys[i].since.map(|s| t - s);
            // Shift com Ctrl é o atalho do modo Ajustar, não esquiva.
            let shortcut = d.vk == 0xA0 && key_down(0x11);
            let ev = step(&mut l.keys[i], reading && key_down(d.vk) && !shortcut, t);
            changed |= key_event(&mut l, d, i, ev, held_for, t);
        }
        for (i, d) in MOUSE.iter().enumerate() {
            let held_for = l.mouse[i].since.map(|s| t - s);
            // No teste, os cliques na moldura e na barra são de ajuste, não comandos.
            let on = reading && key_down(d.vk) && (game || !l.mouse_busy);
            let ev = step(&mut l.mouse[i], on, t);
            changed |= key_event(&mut l, d, SRC_MOUSE + i, ev, held_for, t);
        }
        let pad_down = |i: usize| match i {
            PAD_LT => pad.lt >= TRIGGER_ON,
            PAD_RT => pad.rt >= TRIGGER_ON,
            _ => pad.buttons & PAD[i].bit != 0,
        };
        for i in 0..PAD_N {
            match step(&mut l.pad[i], pad_down(i), t) {
                Some(true) => {
                    l.push_word(pad_name(i), SRC_PAD + i, t);
                    let lane = if i >= PAD.len() { Lane::PadShoulder } else { PAD[i].lane };
                    l.mark_down(lane, pad_name(i), None, pad_name(i), SRC_PAD + i, t);
                    l.device = Device::Pad;
                    l.last_input = t;
                    changed = true;
                }
                Some(false) => {
                    l.mark_up(SRC_PAD + i, t, None);
                    changed = true;
                }
                None => {}
            }
        }
        // Analógicos: redesenha quando mexem de verdade (passos de ~3%). Só contam como "usando o
        // controle" ao sair do repouso para bem longe dele: controle com drift (analógico ou
        // gatilho que nunca volta a zero) não rouba o lugar do teclado.
        let q = |v: i16| v / 1024;
        let old = l.pad_state;
        if (q(old.lx), q(old.ly), q(old.rx), q(old.ry), old.lt / 8, old.rt / 8) != (q(pad.lx), q(pad.ly), q(pad.rx), q(pad.ry), pad.lt / 8, pad.rt / 8) {
            let far = |p: &win::Gamepad| {
                let s = |x: i16, y: i16| ((x as f32).hypot(y as f32)) > 24_000.0;
                s(p.lx, p.ly) || s(p.rx, p.ry)
            };
            if far(&pad) && !far(&old) {
                l.device = Device::Pad;
                l.last_input = t;
            }
            l.pad_state = pad;
            changed = true;
        }
        l.prune(t);
        // Arquivos que o app escreve: relidos quando mudam (4×/s, barato).
        if t.saturating_sub(last_files) >= 250 {
            last_files = t;
            let now_stamps = watched.clone().map(|p| mtime(&p));
            if now_stamps != stamps {
                stamps = now_stamps;
                l.reload = true;
                changed = true;
            }
        }
        if t.saturating_sub(last_beat) >= 1_000 {
            last_beat = t;
            if overlay::take_stop(&data) || parent.as_ref().is_some_and(win::Process::exited) {
                overlay::clear(&data);
                l.stop = true;
                drop(l);
                ctx.request_repaint();
                return;
            }
            let _ = overlay::write_alive(&data, &overlay::Alive { pid: std::process::id(), beat: t, game });
        }
        drop(l);
        if changed {
            ctx.request_repaint();
        }
        std::thread::sleep(POLL);
    }
}

/// Só no build de desenvolvimento: uma sequência fixa de Torre (teclado, depois controle), para
/// conferir o desenho sem o jogo aberto.
#[cfg(debug_assertions)]
fn demo(t: i64) -> (Vec<i32>, Option<win::Gamepad>) {
    // (início em ms no ciclo, duração, tecla)
    const SEQ: [(i64, i64, i32); 21] = [
        (200, 70, 0x31),
        (300, 90, 0x45),
        (700, 60, 0x01),
        (950, 60, 0x01),
        (1_200, 60, 0x01),
        (1_450, 60, 0x01),
        (1_800, 700, 0x01),
        (2_800, 80, 0xA0),
        (3_300, 90, 0x52),
        (3_900, 70, 0x51),
        (4_500, 80, 0x32),
        (4_900, 650, 0x45),
        (5_000, 1_400, 0x57),
        (5_200, 900, 0x41),
        (6_000, 80, 0x20),
        (6_300, 60, 0x02),
        (6_700, 60, 0x01),
        (6_950, 60, 0x01),
        (7_300, 80, 0x33),
        (7_500, 90, 0x45),
        (7_800, 120, 0x52),
    ];
    let c = t.rem_euclid(16_000);
    let keys = SEQ.iter().filter(|(s, d, _)| c >= *s && c < s + d).map(|x| x.2).collect();
    let pad = (c >= 10_000).then(|| {
        let s = (c - 10_000) as f32 / 1_000.0;
        let on = |a: f32, b: f32| s >= a && s < b;
        let mut buttons = 0u16;
        for (a, b, bit) in [(0.3, 0.4, 0x4000u16), (0.6, 0.7, 0x4000), (0.9, 1.0, 0x4000), (1.4, 1.5, 0x0200), (2.2, 2.3, 0x2000), (3.0, 3.1, 0x1000), (3.6, 3.7, 0x8000), (4.2, 4.3, 0x0001)] {
            if on(a, b) {
                buttons |= bit;
            }
        }
        let lt = if on(1.8, 2.6) { (((s - 1.8) / 0.8).min(1.0) * 255.0) as u8 } else { 0 };
        let ang = s * 2.4;
        let push = if on(0.0, 3.0) { 0.85 } else { 0.0 };
        win::Gamepad { buttons, lt, rt: if on(4.6, 5.4) { 255 } else { 0 }, lx: (ang.cos() * push * 32_767.0) as i16, ly: (ang.sin() * push * 32_767.0) as i16, rx: if on(3.2, 4.0) { 20_000 } else { 0 }, ry: 0 }
    });
    (keys, pad)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(l: &mut Live, d: &KeyDef, src: usize, t0: i64, t1: i64) {
        let mut b = Btn::default();
        let ev = step(&mut b, true, t0);
        key_event(l, d, src, ev, None, t0);
        let held = b.since.map(|s| t1 - s);
        let ev = step(&mut b, false, t1);
        key_event(l, d, src, ev, held, t1);
    }

    #[test]
    fn troca_define_quem_esta_em_campo() {
        let mut l = Live::default();
        let e = &KEYS[5];
        press(&mut l, e, 5, 0, 80);
        // Antes da primeira troca não se sabe quem está em campo.
        assert_eq!(l.marks[0].slot, None);
        press(&mut l, &KEYS[1], 1, 100, 160);
        press(&mut l, e, 5, 200, 300);
        assert_eq!(l.active, Some(1));
        assert_eq!(l.marks[1].slot, Some(1));
        assert_eq!(l.marks[1].skill, Some(Skill::Resonance));
        assert_eq!(l.marks[1].t1, Some(300));
        // Apertar a vaga que já está em campo não é troca.
        press(&mut l, &KEYS[1], 1, 400, 450);
        assert_eq!(l.switches.len(), 1);
    }

    #[test]
    fn segurar_vira_outra_palavra_e_repeticao_soma() {
        let mut l = Live::default();
        let lmb = &MOUSE[0];
        press(&mut l, lmb, SRC_MOUSE, 0, 60);
        press(&mut l, lmb, SRC_MOUSE, 200, 260);
        press(&mut l, lmb, SRC_MOUSE, 400, 1_000);
        let words: Vec<(&str, u32)> = l.trail.iter().map(|t| (t.label, t.n)).collect();
        assert_eq!(words, vec![("Ataque", 2), ("Ataque pesado", 1)]);
        // O movimento não entra nem nas palavras nem na linha do tempo.
        press(&mut l, &KEYS[4], 4, 1_100, 1_500);
        assert_eq!(l.trail.len(), 2);
        assert_eq!(l.marks.len(), 3);
    }

    #[test]
    fn historico_antigo_sai() {
        let mut l = Live::default();
        press(&mut l, &KEYS[0], 0, 0, 50);
        press(&mut l, &KEYS[5], 5, 100, 150);
        press(&mut l, &KEYS[1], 1, 20_000, 20_050);
        l.prune(40_000);
        assert!(l.marks.is_empty());
        // A troca mais recente fica (diz quem está em campo no começo da janela).
        assert_eq!(l.switches.len(), 1);
        assert_eq!(l.switches[0].1, 1);
    }
}
