//! Os comandos do jogo e o estado deles. Quem lê as teclas de verdade é [`crate::reader`]; aqui
//! fica o que acontece com cada aperto (marcas, trocas, palavras) e a sequência de demonstração,
//! que a aba do app usa na prévia.

use crate::draw::icon;
use std::collections::VecDeque;
use tethys_sync::overlay::{pad_name, vk_name, Binds, Cmd, Config, PadBinds, PadLabels, Shortcut, Skill, PAD_BUTTONS};
use tethys_sync::run::{Press, Run, Src};
use tethys_sync::series::{AGAIN_MS, HOLD_MS};
use tethys_sync::target::{Guide, Target};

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

/// O que um comando é: a ação ao tocar e ao segurar, a habilidade que ele manda e a troca que faz.
#[derive(Clone, Copy)]
pub struct CmdDef {
    /// O nome na aba do app.
    pub name: &'static str,
    /// Ação ao tocar (`None`: movimento, que não entra na linha de palavras).
    pub tap: Option<&'static str>,
    /// Ação ao segurar, quando muda.
    pub hold: Option<&'static str>,
    /// Entra na linha do tempo como nó (a troca entra como retrato; o movimento, não).
    pub mark: bool,
    /// Habilidade do personagem em campo que a tecla manda (para o ícone).
    pub skill: Option<Skill>,
    /// Troca para a vaga (0–2).
    pub switch: Option<u8>,
    /// O ícone da ação, quando ela não é uma habilidade do personagem.
    pub icon: Option<&'static str>,
}

pub const fn def(c: Cmd) -> CmdDef {
    const fn d(name: &'static str, tap: Option<&'static str>, hold: Option<&'static str>, mark: bool, skill: Option<Skill>, switch: Option<u8>, icon: Option<&'static str>) -> CmdDef {
        CmdDef { name, tap, hold, mark, skill, switch, icon }
    }
    match c {
        Cmd::Slot1 => d("Trocar para o 1", Some("Troca 1"), None, false, None, Some(0), None),
        Cmd::Slot2 => d("Trocar para o 2", Some("Troca 2"), None, false, None, Some(1), None),
        Cmd::Slot3 => d("Trocar para o 3", Some("Troca 3"), None, false, None, Some(2), None),
        Cmd::Echo => d("Eco", Some("Eco"), Some("Eco segurado"), true, None, None, Some(icon::ECHO)),
        Cmd::Resonance => d("Habilidade de Ressonância", Some("Habilidade"), Some("Habilidade segurada"), true, Some(Skill::Resonance), None, None),
        Cmd::Liberation => d("Liberação de Ressonância", Some("Liberação"), Some("Liberação segurada"), true, Some(Skill::Liberation), None, None),
        Cmd::Attack => d("Ataque", Some("Ataque"), Some("Ataque pesado"), true, Some(Skill::Attack), None, None),
        Cmd::Evade => d("Esquiva e corrida", Some("Esquiva"), Some("Corrida"), true, None, None, Some(icon::WIND)),
        Cmd::Evade2 => d("Esquiva (segunda tecla)", Some("Esquiva"), None, true, None, None, Some(icon::WIND)),
        Cmd::Jump => d("Pulo", Some("Pulo"), None, true, None, None, Some(icon::JUMP)),
        Cmd::Lock => d("Mirar alvo", Some("Mirar alvo"), None, false, None, None, Some(icon::AIM)),
        Cmd::Break => d("Ruptura de Sintonia (Tune Break)", Some("Ruptura"), None, true, Some(Skill::Break), None, Some(icon::BREAK)),
        Cmd::Tool => d("Ferramenta de exploração", Some("Ferramenta"), None, true, None, None, Some(icon::TOOL)),
        Cmd::Extra => d("Tecla extra", None, None, true, None, None, None),
        Cmd::Up => d("Andar para a frente", None, None, false, None, None, None),
        Cmd::Left => d("Andar para a esquerda", None, None, false, None, None, None),
        Cmd::Down => d("Andar para trás", None, None, false, None, None, None),
        Cmd::Right => d("Andar para a direita", None, None, false, None, None, None),
    }
}

/// Bits do XInput, na ordem de [`PAD_BUTTONS`] (LT e RT são analógicos e vêm depois).
const PAD_BITS: [u16; 14] = [0x1000, 0x2000, 0x4000, 0x8000, 0x0100, 0x0200, 0x0040, 0x0080, 0x0001, 0x0002, 0x0004, 0x0008, 0x0020, 0x0010];
/// Gatilhos (LT, RT) contam como botão a partir disso (0–255), como o XInput sugere.
const TRIGGER_ON: u8 = 30;
pub const PAD_N: usize = PAD_BUTTONS.len();
pub const PAD_LT: usize = 14;
pub const PAD_RT: usize = 15;

/// O estado do controle, como o XInput entrega.
#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Gamepad {
    pub buttons: u16,
    pub lt: u8,
    pub rt: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

impl Gamepad {
    pub fn down(&self, i: usize) -> bool {
        match i {
            PAD_LT => self.lt >= TRIGGER_ON,
            PAD_RT => self.rt >= TRIGGER_ON,
            _ => self.buttons & PAD_BITS[i] != 0,
        }
    }

    /// O controle com estes botões apertados (na ordem de [`PAD_BUTTONS`]) e nada mais.
    pub fn pressing(on: &[bool]) -> Gamepad {
        let is = |i: usize| on.get(i).copied().unwrap_or(false);
        let buttons = PAD_BITS.iter().enumerate().filter(|(i, _)| is(*i)).fold(0, |b, (_, bit)| b | bit);
        let trigger = |i: usize| if is(i) { u8::MAX } else { 0 };
        Gamepad { buttons, lt: trigger(PAD_LT), rt: trigger(PAD_RT), ..Gamepad::default() }
    }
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
    /// Quem abriu a entrada (para trocar por "segurado").
    src: usize,
    slot: Option<u8>,
}

/// Uma marca na linha do tempo: o comando, quando desceu e quando subiu.
#[derive(Clone, Debug)]
pub struct Mark {
    /// Teclado e mouse ou controle.
    pub device: Device,
    /// `None`: botão do controle sem comando escolhido.
    pub cmd: Option<Cmd>,
    pub cap: &'static str,
    pub skill: Option<Skill>,
    pub icon: Option<&'static str>,
    /// A ação, como a lista mostra ("Ataque", "Ataque pesado"; botão do controle sem comando
    /// escolhido, o nome dele).
    pub label: &'static str,
    /// Vaga em campo quando apertou (`None` = ainda não se sabe quem está em campo).
    pub slot: Option<u8>,
    pub t0: i64,
    pub t1: Option<i64>,
    /// A tecla ou o botão.
    pub src: usize,
}

/// Um comando: apertado desde quando, o último toque (para o pulso) e quando soltou.
#[derive(Clone, Copy, Default)]
pub struct Btn {
    pub since: Option<i64>,
    pub hit: i64,
    pub up: i64,
    /// Já virou a ação de segurar.
    held: bool,
}

/// O que a leitura publica para o desenho.
pub struct Live {
    /// Os comandos no teclado e no mouse, na ordem de [`Cmd::ALL`].
    pub cmds: [Btn; Cmd::N],
    pub pad: [Btn; PAD_N],
    pub pad_state: Gamepad,
    pub trail: VecDeque<Trail>,
    pub marks: VecDeque<Mark>,
    /// Trocas de personagem: quando e para qual vaga.
    pub switches: VecDeque<(i64, u8)>,
    /// Quem está em campo (só se sabe de verdade depois da primeira troca).
    pub active: Option<u8>,
    /// `active` é palpite: ainda não houve troca.
    assumed: bool,
    pub device: Device,
    pub last_input: i64,
    /// Teclas, botões e nomes escolhidos na aba (vêm do `config.json`).
    pub binds: Binds,
    pub pad_binds: PadBinds,
    pub pad_labels: PadLabels,
    pub hotkeys: tethys_sync::overlay::Hotkeys,
    pub game: bool,
    /// Cresce a cada mudança que se vê (a página do OBS só desenha de novo com ela).
    pub rev: u64,
    pub stop: bool,
    /// Config, time ou lugar mudaram no disco.
    pub reload: bool,
    /// Atalhos apertados desde o último quadro.
    pub fired: [bool; Shortcut::N],
    /// Linha do tempo parada neste instante (atalho Congelar): nada novo entra.
    pub frozen: Option<i64>,
    /// Modo Ajustar ligado (quem desenha avisa): com o próprio overlay na frente, os comandos
    /// também aparecem, para testar sem o jogo.
    pub adjust: bool,
    /// O mouse está mexendo na moldura ou na barra: esses cliques não são comandos.
    pub mouse_busy: bool,
    /// A última janela na frente que não era o overlay (o foco volta para ela no Pronto).
    pub behind: isize,
    /// A gravação da luta, quando ligada.
    pub rec: crate::rec::Recorder,
    /// A rotação alvo e em que passo ela está.
    pub guide: Guide,
    /// Quando cada vaga usou cada comando de [`TIMED`] pela última vez: o primeiro toque, que
    /// insistir na tecla não muda.
    pub uses: [[Option<i64>; 3]; 3],
    /// O último toque de cada um deles.
    taps: [[Option<i64>; 3]; 3],
}

/// Os comandos com recarga, que o tempo desde o último uso acompanha.
pub const TIMED: [Cmd; 3] = [Cmd::Resonance, Cmd::Liberation, Cmd::Echo];

impl Default for Live {
    fn default() -> Self {
        Live {
            cmds: [Btn::default(); Cmd::N],
            pad: [Btn::default(); PAD_N],
            pad_state: Gamepad::default(),
            trail: VecDeque::new(),
            marks: VecDeque::new(),
            switches: VecDeque::new(),
            active: None,
            assumed: false,
            device: Device::Keys,
            last_input: 0,
            binds: Binds::default(),
            pad_binds: PadBinds::default(),
            pad_labels: PadLabels::default(),
            hotkeys: Default::default(),
            game: false,
            rev: 0,
            stop: false,
            reload: true,
            fired: [false; Shortcut::N],
            frozen: None,
            adjust: false,
            mouse_busy: false,
            behind: 0,
            rec: Default::default(),
            guide: Guide::default(),
            uses: [[None; 3]; 3],
            taps: [[None; 3]; 3],
        }
    }
}

/// Fonte de cada comando: teclado e mouse 0.., controle 100..
const SRC_PAD: usize = 100;

impl Live {
    /// O começo de uma luta gravada: quem estava em campo e com o que se jogava.
    pub fn starting(slot: Option<u8>, device: Device) -> Live {
        Live { active: slot, assumed: slot.is_some(), device, ..Live::default() }
    }

    pub fn set_config(&mut self, c: &Config) {
        self.binds = c.binds;
        self.pad_binds = c.pad;
        self.pad_labels = c.pad_labels;
        self.hotkeys = c.hotkeys;
    }

    pub fn cmd(&self, c: Cmd) -> &Btn {
        &self.cmds[c as usize]
    }

    /// O que está escrito na tecla do comando ("" sem tecla).
    pub fn cap(&self, c: Cmd) -> &'static str {
        vk_name(self.binds.get(c))
    }

    /// Atacar entre um toque e outro da habilidade não abre outra palavra: cada uma soma na sua.
    fn push_word(&mut self, label: &'static str, src: usize, t: i64) {
        let slot = self.active;
        match self.trail.iter_mut().rev().find(|w| w.label == label && w.slot == slot && t - w.last < TRAIL_MERGE) {
            Some(w) => {
                w.n += 1;
                w.last = t;
            }
            None => self.trail.push_back(Trail { label, n: 1, last: t, src, slot }),
        }
        while self.trail.len() > TRAIL_MAX {
            self.trail.pop_front();
        }
    }

    /// Passou de tocar a segurar: o último toque daquele comando vira a ação de segurar.
    fn held_word(&mut self, label: &'static str, src: usize, t: i64) {
        match self.trail.iter_mut().rev().find(|w| w.src == src) {
            Some(w) if w.n == 1 => {
                w.label = label;
                w.last = t;
            }
            w => {
                if let Some(w) = w {
                    w.n -= 1;
                }
                self.push_word(label, src, t);
            }
        }
    }

    /// A palavra da legenda: a última ação que entrou ou, parando nela, a que continua.
    pub fn word(&self, now: i64) -> Option<&Trail> {
        self.trail.iter().rev().find(|w| now - w.last < AGAIN_MS).or_else(|| self.trail.iter().max_by_key(|w| w.last))
    }

    /// Com um time escolhido, supõe a vaga 1 em campo até a primeira troca dizer quem é: os ícones
    /// aparecem desde o primeiro comando.
    pub fn assume(&mut self, team: bool) {
        if team && self.active.is_none() {
            (self.active, self.assumed) = (Some(0), true);
        } else if !team && self.assumed {
            (self.active, self.assumed) = (None, false);
        }
    }

    fn switch_to(&mut self, slot: u8, t: i64) {
        // A primeira troca aparece mesmo que confirme o palpite.
        if self.active != Some(slot) || std::mem::take(&mut self.assumed) {
            self.assumed = false;
            self.active = Some(slot);
            self.switches.push_back((t, slot));
        }
    }

    /// Um comando com o estado lido agora: desceu, subiu (com palavras, marcas e trocas) ou nada
    /// mudou (`false`).
    fn event(&mut self, src: usize, d: CmdDef, cap: &'static str, down: bool, t: i64) -> bool {
        let pad = src >= SRC_PAD;
        let b = if pad { &mut self.pad[src - SRC_PAD] } else { &mut self.cmds[src] };
        // Passou do tempo: já é segurar, sem esperar soltar.
        let held = b.since.is_some_and(|s| !b.held && t - s >= HOLD_MS);
        b.held |= held;
        if let Some(a) = d.hold.filter(|_| held) {
            self.held_word(a, src, t);
            if let Some(m) = self.marks.iter_mut().rev().find(|m| m.src == src) {
                m.label = a;
            }
        }
        let b = if pad { &mut self.pad[src - SRC_PAD] } else { &mut self.cmds[src] };
        match (b.since, down) {
            (None, true) => {
                b.since = Some(t);
                b.hit = t;
                b.held = false;
                let device = if pad { Device::Pad } else { Device::Keys };
                if let Some(s) = d.switch {
                    self.switch_to(s, t);
                }
                if let Some(a) = d.tap {
                    self.push_word(a, src, t);
                }
                if d.mark {
                    let cmd = if pad { self.pad_binds.cmd(src - SRC_PAD) } else { Some(Cmd::ALL[src]) };
                    self.marks.push_back(Mark { device, cmd, cap, skill: d.skill, icon: d.icon, label: d.tap.unwrap_or(cap), slot: self.active, t0: t, t1: None, src });
                }
                self.device = device;
                self.last_input = t;
                true
            }
            (Some(_), false) => {
                b.since = None;
                b.up = t;
                if let Some(m) = self.marks.iter_mut().rev().find(|m| m.src == src && m.t1.is_none()) {
                    m.t1 = Some(t);
                }
                true
            }
            _ => held,
        }
    }

    /// Uma leitura inteira: o que está apertado no teclado e no mouse e o estado do controle.
    /// `true` se algo mudou.
    pub fn feed(&mut self, down: impl Fn(Cmd) -> bool, pad: Gamepad, t: i64) -> bool {
        let mut changed = false;
        for (i, c) in Cmd::ALL.into_iter().enumerate() {
            let (is, was, before) = (down(c), self.cmds[i].since.is_some(), self.active);
            changed |= self.event(i, def(c), self.cap(c), is, t);
            self.guided(c, (was, is), before, t);
        }
        for i in 0..PAD_N {
            let name = pad_name(i, self.pad_labels);
            // Botão sem comando escolhido: aparece com o nome dele, que nunca erra.
            let d = match self.pad_binds.cmd(i) {
                Some(c) => def(c),
                None => CmdDef { name, tap: Some(name), hold: None, mark: true, skill: None, switch: None, icon: None },
            };
            let (is, was, before) = (pad.down(i), self.pad[i].since.is_some(), self.active);
            changed |= self.event(SRC_PAD + i, d, name, is, t);
            if let Some(c) = self.pad_binds.cmd(i) {
                self.guided(c, (was, is), before, t);
            }
        }
        changed |= self.guide.tick(t);
        // Analógicos: redesenha quando mexem de verdade (passos de ~3%). Só contam como "usando o
        // controle" ao sair do repouso para bem longe dele: controle com drift (analógico ou
        // gatilho que nunca volta a zero) não rouba o lugar do teclado.
        let q = |v: i16| v / 1024;
        let old = self.pad_state;
        if (q(old.lx), q(old.ly), q(old.rx), q(old.ry), old.lt / 8, old.rt / 8) != (q(pad.lx), q(pad.ly), q(pad.rx), q(pad.ry), pad.lt / 8, pad.rt / 8) {
            let far = |p: &Gamepad| {
                let s = |x: i16, y: i16| ((x as f32).hypot(y as f32)) > 24_000.0;
                s(p.lx, p.ly) || s(p.rx, p.ry)
            };
            if far(&pad) && !far(&old) {
                self.device = Device::Pad;
                self.last_input = t;
            }
            self.pad_state = pad;
            changed = true;
        }
        self.prune(t);
        changed
    }

    /// Um comando desceu ou subiu (`before`: quem estava em campo): anda a rotação alvo e zera o
    /// tempo dele.
    fn guided(&mut self, c: Cmd, (was, is): (bool, bool), before: Option<u8>, t: i64) {
        match (was, is) {
            (false, true) => self.guide.press(c, before, t),
            (true, false) => return self.guide.release(c, t),
            _ => return,
        }
        if let (Some(n), Some(k)) = (self.active, TIMED.iter().position(|x| *x == c)) {
            let last = self.taps[n as usize][k].replace(t);
            if last.is_none_or(|l| t - l >= AGAIN_MS) {
                self.uses[n as usize][k] = Some(t);
            }
        }
    }

    fn prune(&mut self, t: i64) {
        // Parada para ler, a linha do tempo não perde nada por mais que demore.
        if self.frozen.is_some() {
            return;
        }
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
        self.cmds.iter().chain(&self.pad).any(|b| b.since.is_some())
    }

    /// Algum toque dentro de `ms` (o pulso ainda está saindo).
    pub fn pulsing(&self, now: i64, ms: i64) -> bool {
        self.cmds.iter().chain(&self.pad).any(|b| now - b.hit < ms)
    }
}

// ---------------------------------------------------------------------------
// Demonstração
// ---------------------------------------------------------------------------

/// Uma rotação de mentira, em ciclos: 9 s de teclado e mouse e, com `pad`, mais 7 s de controle.
pub const DEMO_KEYS_MS: i64 = 9_000;
pub const DEMO_MS: i64 = 16_000;

/// O que está apertado no instante `t` do ciclo.
pub fn demo(t: i64) -> (Vec<Cmd>, Gamepad) {
    // (início em ms no ciclo, duração, comando)
    const SEQ: [(i64, i64, Cmd); 22] = [
        (6_420, 80, Cmd::Break),
        (200, 70, Cmd::Slot1),
        (600, 90, Cmd::Resonance),
        (1_150, 60, Cmd::Attack),
        (1_400, 60, Cmd::Attack),
        (1_650, 60, Cmd::Attack),
        (1_900, 60, Cmd::Attack),
        (2_450, 700, Cmd::Attack),
        (3_550, 80, Cmd::Evade),
        (4_050, 90, Cmd::Liberation),
        (4_650, 70, Cmd::Echo),
        (5_200, 80, Cmd::Slot2),
        (5_600, 550, Cmd::Resonance),
        (5_000, 1_400, Cmd::Up),
        (5_200, 900, Cmd::Left),
        (6_800, 80, Cmd::Jump),
        (7_100, 60, Cmd::Attack),
        (7_330, 60, Cmd::Attack),
        (7_560, 60, Cmd::Attack),
        (7_950, 80, Cmd::Slot3),
        (8_300, 90, Cmd::Resonance),
        (8_700, 120, Cmd::Liberation),
    ];
    let c = t.rem_euclid(DEMO_MS);
    let keys = SEQ.iter().filter(|(s, d, _)| c >= *s && c < s + d).map(|x| x.2).collect();
    if c < DEMO_KEYS_MS + 300 {
        return (keys, Gamepad::default());
    }
    let s = (c - DEMO_KEYS_MS) as f32 / 1_000.0;
    let on = |a: f32, b: f32| s >= a && s < b;
    let mut buttons = 0u16;
    for (a, b, bit) in [(0.6, 0.7, 0x4000u16), (0.9, 1.0, 0x4000), (1.2, 1.3, 0x4000), (1.8, 1.9, 0x0200), (2.8, 2.9, 0x2000), (3.5, 3.6, 0x1000), (4.1, 4.2, 0x8000), (4.7, 4.8, 0x0001)] {
        if on(a, b) {
            buttons |= bit;
        }
    }
    let lt = if on(2.2, 2.7) { (((s - 2.2) / 0.4).min(1.0) * 255.0) as u8 } else { 0 };
    let ang = s * 2.4;
    let push = if on(0.4, 3.4) { 0.85 } else { 0.0 };
    let rt = if on(5.2, 6.0) { 255 } else { 0 };
    (keys, Gamepad { buttons, lt, rt, lx: (ang.cos() * push * 32_767.0) as i16, ly: (ang.sin() * push * 32_767.0) as i16, rx: if on(3.6, 4.4) { 20_000 } else { 0 }, ry: 0 })
}

/// A demonstração tocando sozinha, para a prévia do app: o mesmo caminho das teclas de verdade.
#[derive(Default)]
pub struct Sim {
    pub live: Live,
    /// O instante até onde já tocou (ms do ciclo sem fim).
    pub t: i64,
    /// Com que teclas o alvo da demonstração foi montado.
    made: Option<(tethys_sync::overlay::Device, Binds, PadBinds)>,
}

impl Sim {
    /// Passo da simulação (ms): menor que o toque mais curto da sequência.
    const STEP: i64 = 16;

    /// O instante `t` no ciclo do aparelho escolhido.
    fn at(t: i64, c: &Config) -> i64 {
        use tethys_sync::overlay::Device as Want;
        // Só teclado ou só controle: o ciclo é só daquela parte.
        match c.device {
            Want::Auto => t.rem_euclid(DEMO_MS),
            Want::Keyboard => t.rem_euclid(DEMO_KEYS_MS),
            Want::Gamepad => DEMO_KEYS_MS + t.rem_euclid(DEMO_MS - DEMO_KEYS_MS),
        }
    }

    /// A própria demonstração como rotação alvo, para a prévia mostrar como o guia fica.
    fn target(c: &Config) -> Target {
        let mut r = Run { slot: Some(2), binds: c.binds, pad: c.pad, ..Run::default() };
        let mut open = [None::<usize>; Cmd::N + PAD_N];
        let mut t = 0;
        while t < DEMO_MS && (t == 0 || Self::at(t, c) > Self::at(t - Self::STEP, c)) {
            let (keys, pad) = demo(Self::at(t, c));
            for (i, o) in open.iter_mut().enumerate() {
                let (is, src) = if i < Cmd::N { (keys.contains(&Cmd::ALL[i]), Src::Key(Cmd::ALL[i])) } else { (pad.down(i - Cmd::N), Src::Pad((i - Cmd::N) as u8)) };
                match (is, *o) {
                    (true, None) => {
                        *o = Some(r.presses.len());
                        r.presses.push(Press { t: t as u32, ms: 1, src });
                    }
                    (true, Some(k)) => r.presses[k].ms = t as u32 - r.presses[k].t,
                    (false, _) => *o = None,
                }
            }
            t += Self::STEP;
        }
        Target { repeat: true, ..Target::from_run(&r, 0, u32::MAX) }
    }

    /// Toca até `t`. Pulo grande (tela que ficou fechada) recomeça só com o que ainda aparece.
    pub fn advance(&mut self, t: i64, c: &Config) {
        self.live.set_config(c);
        let made = c.guide.then_some((c.device, c.binds, c.pad));
        let again = made != self.made;
        self.made = made;
        if again || t < self.t || t - self.t > HISTORY_MS {
            self.live = Live::default();
            self.live.set_config(c);
            self.t = t - HISTORY_MS;
            if c.guide {
                self.live.guide.set(Some(Self::target(c)));
            }
        }
        while self.t < t {
            let before = Self::at(self.t, c);
            self.t = (self.t + Self::STEP).min(t);
            let at = Self::at(self.t, c);
            // Ciclo novo: o guia recomeça junto, mesmo que a prévia tenha entrado no meio dele.
            if at < before {
                self.live.guide.restart();
            }
            let (keys, pad) = demo(at);
            self.live.feed(|c| keys.contains(&c), pad, self.t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(l: &mut Live, c: Cmd, t0: i64, t1: i64) {
        l.event(c as usize, def(c), l.cap(c), true, t0);
        l.event(c as usize, def(c), l.cap(c), false, t1);
    }

    #[test]
    fn a_ordem_dos_comandos_e_a_do_indice() {
        for (i, c) in Cmd::ALL.into_iter().enumerate() {
            assert_eq!(c as usize, i);
        }
    }

    #[test]
    fn troca_define_quem_esta_em_campo() {
        let mut l = Live::default();
        press(&mut l, Cmd::Resonance, 0, 80);
        // Antes da primeira troca não se sabe quem está em campo.
        assert_eq!(l.marks[0].slot, None);
        press(&mut l, Cmd::Slot2, 100, 160);
        press(&mut l, Cmd::Resonance, 200, 300);
        assert_eq!(l.active, Some(1));
        assert_eq!(l.marks[1].slot, Some(1));
        assert_eq!(l.marks[1].skill, Some(Skill::Resonance));
        assert_eq!(l.marks[1].t1, Some(300));
        // Apertar a vaga que já está em campo não é troca.
        press(&mut l, Cmd::Slot2, 400, 450);
        assert_eq!(l.switches.len(), 1);
    }

    #[test]
    fn segurar_vira_outra_palavra_e_repeticao_soma() {
        let mut l = Live::default();
        press(&mut l, Cmd::Attack, 0, 60);
        press(&mut l, Cmd::Attack, 200, 260);
        press(&mut l, Cmd::Attack, 400, 1_000);
        let words: Vec<(&str, u32)> = l.trail.iter().map(|t| (t.label, t.n)).collect();
        assert_eq!(words, vec![("Ataque", 2), ("Ataque pesado", 1)]);
        // O movimento não entra nem nas palavras nem na linha do tempo.
        press(&mut l, Cmd::Up, 1_100, 1_500);
        assert_eq!(l.trail.len(), 2);
        assert_eq!(l.marks.len(), 3);
    }

    #[test]
    fn insistir_na_habilidade_atacando_nao_pisca_nem_zera_o_tempo() {
        let mut l = Live::starting(Some(0), Device::Keys);
        for t in 0..1_200 {
            let on = |from: i64, every: i64| t >= from && (t - from) % every < 80;
            l.feed(|c| (c == Cmd::Attack && on(0, 170)) || (c == Cmd::Resonance && on(100, 210)), Gamepad::default(), t);
        }
        let words: Vec<(&str, u32)> = l.trail.iter().map(|t| (t.label, t.n)).collect();
        assert_eq!(words, vec![("Ataque", 8), ("Habilidade", 6)]);
        assert_eq!(l.word(1_200).unwrap().label, "Habilidade");
        assert_eq!(l.uses[0][0], Some(100));
    }

    #[test]
    fn segurar_ganha_nome_antes_de_soltar() {
        let mut l = Live::starting(Some(0), Device::Keys);
        for t in 0..=HOLD_MS {
            l.feed(|c| c == Cmd::Liberation, Gamepad::default(), t);
        }
        assert_eq!((l.marks[0].label, l.marks[0].t1), ("Liberação segurada", None));
        assert_eq!(l.word(HOLD_MS).unwrap().label, "Liberação segurada");
    }

    #[test]
    fn historico_antigo_sai_mas_nao_congelado() {
        let mut l = Live::default();
        press(&mut l, Cmd::Slot1, 0, 50);
        press(&mut l, Cmd::Resonance, 100, 150);
        press(&mut l, Cmd::Slot2, 20_000, 20_050);
        l.frozen = Some(20_100);
        l.prune(40_000);
        assert_eq!(l.marks.len(), 1);
        l.frozen = None;
        l.prune(40_000);
        assert!(l.marks.is_empty());
        // A troca mais recente fica (diz quem está em campo no começo da janela).
        assert_eq!(l.switches.len(), 1);
        assert_eq!(l.switches[0].1, 1);
    }

    #[test]
    fn controle_com_comando_escolhido_ganha_nome_e_habilidade() {
        let mut l = Live::default();
        let x = Gamepad { buttons: 0x4000, ..Default::default() };
        l.feed(|_| false, x, 0);
        l.feed(|_| false, Gamepad::default(), 50);
        assert_eq!((l.marks[0].label, l.marks[0].skill), ("X", None));
        l.pad_binds.set(Cmd::Attack, Some(2));
        l.pad_binds.set(Cmd::Slot3, Some(PAD_RT));
        l.pad_labels = PadLabels::PlayStation;
        l.feed(|_| false, Gamepad { rt: 255, ..Default::default() }, 100);
        l.feed(|_| false, x, 150);
        assert_eq!(l.active, Some(2));
        let m = l.marks.back().unwrap();
        assert_eq!((m.label, m.cap, m.skill, m.slot), ("Ataque", "Quadrado", Some(Skill::Attack), Some(2)));
    }

    #[test]
    fn tecla_trocada_sai_com_o_nome_novo() {
        let mut l = Live::default();
        l.binds.set(Cmd::Echo, 0x05);
        press(&mut l, Cmd::Echo, 0, 50);
        assert_eq!((l.marks[0].cap, l.marks[0].label), ("M4", "Eco"));
    }

    #[test]
    fn a_previa_toca_nos_tres_aparelhos() {
        use tethys_sync::overlay::Device as Want;
        for (device, want) in [(Want::Keyboard, Device::Keys), (Want::Gamepad, Device::Pad)] {
            let mut s = Sim::default();
            s.advance(1_000_000, &Config { device, ..Default::default() });
            assert!(s.live.marks.len() > 5 && s.live.marks.iter().all(|m| m.device == want));
        }
    }
}
