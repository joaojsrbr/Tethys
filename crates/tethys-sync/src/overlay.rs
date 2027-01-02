//! Overlay de botões: o que o app e o `tethys-input` combinam pela pasta do app.
//!
//! O `tethys-input` roda elevado (o jogo roda como administrador), então o app comum não pode
//! fechá-lo nem perguntar a ele direto. A conversa é por arquivos em `<pasta>/overlay/`:
//! - `.ativo`: o batimento do overlay (`{pid, beat, game}`), regravado a cada segundo;
//! - `.parar`: o app pede para fechar;
//! - `config.json` ([`Config`]): o que aparece e como. O app escreve (aba Rotação ao vivo) e o
//!   overlay também (modo Ajustar: estilo, duração, Pronto). Os dois releem quando muda;
//! - `lugar.json` ([`Place`]): posição e tamanho. Só o overlay escreve (você arrasta e puxa o
//!   canto no modo Ajustar); o app só apaga para restaurar;
//! - `time.json` + `time/` ([`Team`]): o time em campo, que o app monta do banco ([`team_from_db`]).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DIR: &str = "overlay";
pub const STOP: &str = ".parar";
pub const ALIVE: &str = ".ativo";
pub const CONFIG: &str = "config.json";
pub const PLACE: &str = "lugar.json";
pub const PROFILES: &str = "perfis.json";
pub const OPEN: &str = "abrir.json";
pub const OBS: &str = "obs.json";

/// Qual esquema o diagrama mostra.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device {
    /// O último usado (teclado e mouse ou controle).
    #[default]
    Auto,
    Keyboard,
    Gamepad,
}

/// O que aparece além da linha do tempo.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout {
    /// Linha do tempo e o teclado (ou o controle) acendendo.
    #[default]
    Full,
    /// Só a linha do tempo.
    TimelineOnly,
}

/// Como a linha do tempo se desenha.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    /// Trilho horizontal: cada comando um nó no tempo, "agora" na direita, o trilho na cor de
    /// quem está em campo.
    #[default]
    Rail,
    /// Lista vertical, a mais nova em cima, com o nome da ação.
    List,
}

/// De onde vem a cor do que acende.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tint {
    /// O elemento de quem está em campo.
    #[default]
    Element,
    /// Branco para todos.
    White,
}

/// Como os botões do controle se chamam.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PadLabels {
    #[default]
    Xbox,
    PlayStation,
}

/// O que o overlay mostra.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub layout: Layout,
    pub style: Style,
    pub device: Device,
    /// Mouse ao lado do teclado.
    pub mouse: bool,
    /// Legenda: o nome da última ação e de quem está em campo ("Changli · Ataque ×4").
    pub words: bool,
    /// Tempo entre um comando e o próximo ("0,32 s").
    pub gaps: bool,
    /// Retrato e ícone da habilidade dentro das teclas.
    pub key_icons: bool,
    pub tint: Tint,
    pub pad_labels: PadLabels,
    /// Sem comando por alguns segundos, o overlay recua.
    pub fade_idle: bool,
    /// Quanto o fundo atrás da linha do tempo escurece (0–1).
    pub back: f32,
    /// Quanto tempo a linha do tempo mostra (s).
    pub timeline_secs: f32,
    /// Opacidade de tudo (0,3–1).
    pub opacity: f32,
    /// Modo Ajustar: o overlay pega o mouse e aparece fora do jogo também.
    pub adjust: bool,
    /// Escondido pelo atalho ou pelo app (volta a aparecer ao abrir de novo).
    pub hidden: bool,
    /// Até quando (Unix ms) o overlay mostra a dica do atalho de ajustar.
    pub hint_until: i64,
    /// Guarda as lutas no histórico ([`crate::run`]). Desligado de início: quem escolhe é a pessoa.
    pub record: bool,
    /// Mostra a rotação alvo ([`crate::target`]): o próximo comando antes de ele ser apertado.
    pub guide: bool,
    /// Quanto faz que cada um usou a habilidade, a Liberação e o Eco.
    pub timers: bool,
    /// Teclas e botões acompanham o esquema do jogo ([`crate::game_input`]); trocar uma à mão
    /// desliga.
    pub follow_game: bool,
    pub binds: Binds,
    pub pad: PadBinds,
    pub hotkeys: Hotkeys,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            layout: Layout::Full,
            style: Style::Rail,
            device: Device::Auto,
            mouse: true,
            words: true,
            gaps: true,
            key_icons: true,
            tint: Tint::Element,
            pad_labels: PadLabels::Xbox,
            fade_idle: true,
            back: 0.5,
            timeline_secs: 6.0,
            opacity: 1.0,
            adjust: false,
            hidden: false,
            hint_until: 0,
            record: false,
            guide: false,
            timers: false,
            follow_game: true,
            binds: Binds::default(),
            pad: PadBinds::default(),
            hotkeys: Hotkeys::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Teclas de cada comando
// ---------------------------------------------------------------------------

/// Um comando do jogo que o overlay mostra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Slot1,
    Slot2,
    Slot3,
    Echo,
    Resonance,
    Liberation,
    /// Ruptura de Sintonia (Tune Break).
    Break,
    Attack,
    Evade,
    /// A segunda tecla da esquiva (o jogo aceita Shift e o botão direito).
    Evade2,
    Jump,
    Lock,
    /// A ferramenta de exploração equipada (gancho, levitador…).
    Tool,
    /// Uma tecla a mais, à escolha de quem usa.
    Extra,
    Up,
    Left,
    Down,
    Right,
}

impl Cmd {
    pub const N: usize = 18;
    pub const ALL: [Cmd; Cmd::N] = [
        Cmd::Slot1,
        Cmd::Slot2,
        Cmd::Slot3,
        Cmd::Echo,
        Cmd::Resonance,
        Cmd::Liberation,
        Cmd::Break,
        Cmd::Attack,
        Cmd::Evade,
        Cmd::Evade2,
        Cmd::Jump,
        Cmd::Lock,
        Cmd::Tool,
        Cmd::Extra,
        Cmd::Up,
        Cmd::Left,
        Cmd::Down,
        Cmd::Right,
    ];

    /// O nome no `config.json` e nas lutas gravadas ([`crate::run`]): não muda entre versões.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Cmd::Slot1 => "slot1",
            Cmd::Slot2 => "slot2",
            Cmd::Slot3 => "slot3",
            Cmd::Echo => "echo",
            Cmd::Resonance => "resonance",
            Cmd::Liberation => "liberation",
            Cmd::Attack => "attack",
            Cmd::Evade => "evade",
            Cmd::Evade2 => "evade2",
            Cmd::Jump => "jump",
            Cmd::Lock => "lock",
            Cmd::Break => "break",
            Cmd::Tool => "tool",
            Cmd::Extra => "extra",
            Cmd::Up => "up",
            Cmd::Left => "left",
            Cmd::Down => "down",
            Cmd::Right => "right",
        }
    }
}

type Map<T> = std::collections::BTreeMap<String, T>;

/// A tecla de cada comando (código virtual do Windows; 0 = sem tecla). No arquivo é um mapa pelo
/// nome do comando: o que faltar fica no padrão, o que sobrar é ignorado.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "Map<u16>", into = "Map<u16>")]
pub struct Binds([u16; Cmd::N]);

impl Default for Binds {
    /// O esquema padrão do jogo no PC.
    fn default() -> Self {
        Binds([0x31, 0x32, 0x33, 0x51, 0x45, 0x52, 0x46, 0x01, 0xA0, 0x02, 0x20, 0x04, 0x54, 0, 0x57, 0x41, 0x53, 0x44])
    }
}

impl From<Map<u16>> for Binds {
    fn from(m: Map<u16>) -> Self {
        let mut b = Binds::default();
        for (i, c) in Cmd::ALL.iter().enumerate() {
            if let Some(vk) = m.get(c.key()) {
                b.0[i] = if *vk < 0xFF { *vk } else { 0 };
            }
        }
        b
    }
}

impl From<Binds> for Map<u16> {
    fn from(b: Binds) -> Self {
        Cmd::ALL.iter().map(|c| (c.key().to_string(), b.get(*c))).collect()
    }
}

impl Binds {
    pub fn get(&self, c: Cmd) -> u16 {
        self.0[c as usize]
    }

    /// Troca a tecla. Se outro comando já usava essa, os dois trocam (devolve quem trocou).
    pub fn set(&mut self, c: Cmd, vk: u16) -> Option<Cmd> {
        let old = self.get(c);
        let other = Cmd::ALL.into_iter().find(|o| *o != c && vk != 0 && self.get(*o) == vk);
        if let Some(o) = other {
            self.0[o as usize] = old;
        }
        self.0[c as usize] = vk;
        other
    }

    /// Põe a tecla sem trocar com ninguém (o esquema do jogo repete teclas de propósito).
    pub fn put(&mut self, c: Cmd, vk: u16) {
        self.0[c as usize] = vk;
    }
}

/// Botões do controle, na ordem que o overlay usa: nome Xbox e PlayStation.
pub const PAD_BUTTONS: [(&str, &str); 16] = [
    ("A", "Cruz"),
    ("B", "Círculo"),
    ("X", "Quadrado"),
    ("Y", "Triângulo"),
    ("LB", "L1"),
    ("RB", "R1"),
    ("L3", "L3"),
    ("R3", "R3"),
    ("Cima", "Cima"),
    ("Baixo", "Baixo"),
    ("Esquerda", "Esquerda"),
    ("Direita", "Direita"),
    ("Exibir", "Create"),
    ("Menu", "Options"),
    ("LT", "L2"),
    ("RT", "R2"),
];

pub fn pad_name(i: usize, labels: PadLabels) -> &'static str {
    let (x, p) = PAD_BUTTONS[i.min(PAD_BUTTONS.len() - 1)];
    if labels == PadLabels::Xbox {
        x
    } else {
        p
    }
}

/// O botão do controle de cada comando. Começa vazio e vem do esquema do jogo
/// ([`crate::game_input`]) ou da escolha na aba. No arquivo é o nome (Xbox) do botão.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(from = "Map<String>", into = "Map<String>")]
pub struct PadBinds([Option<u8>; Cmd::N]);

impl From<Map<String>> for PadBinds {
    fn from(m: Map<String>) -> Self {
        let mut b = PadBinds::default();
        for (i, c) in Cmd::ALL.iter().enumerate() {
            b.0[i] = m.get(c.key()).and_then(|n| PAD_BUTTONS.iter().position(|p| p.0 == n)).map(|k| k as u8);
        }
        b
    }
}

impl From<PadBinds> for Map<String> {
    fn from(b: PadBinds) -> Self {
        Cmd::ALL.iter().filter_map(|c| Some((c.key().to_string(), PAD_BUTTONS[b.get(*c)?].0.to_string()))).collect()
    }
}

impl PadBinds {
    pub fn get(&self, c: Cmd) -> Option<usize> {
        self.0[c as usize].map(usize::from)
    }

    pub fn put(&mut self, c: Cmd, button: Option<usize>) {
        self.0[c as usize] = button.map(|b| b as u8);
    }

    /// O comando desse botão.
    pub fn cmd(&self, button: usize) -> Option<Cmd> {
        Cmd::ALL.into_iter().find(|c| self.get(*c) == Some(button))
    }

    /// Troca o botão; se outro comando já usava esse, os dois trocam (devolve quem trocou).
    pub fn set(&mut self, c: Cmd, button: Option<usize>) -> Option<Cmd> {
        let old = self.0[c as usize];
        let other = button.and_then(|b| self.cmd(b)).filter(|o| *o != c);
        if let Some(o) = other {
            self.0[o as usize] = old;
        }
        self.0[c as usize] = button.map(|b| b as u8);
        other
    }
}

// ---------------------------------------------------------------------------
// Atalhos do overlay
// ---------------------------------------------------------------------------

/// O que os atalhos fazem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shortcut {
    Adjust,
    Hide,
    /// Para a linha do tempo, para ler com calma.
    Freeze,
    Style,
    Keys,
    /// Liga e desliga a gravação das lutas.
    Record,
    /// A rotação alvo volta ao primeiro passo.
    Restart,
}

impl Shortcut {
    pub const N: usize = 7;
    pub const ALL: [Shortcut; Shortcut::N] = [Shortcut::Adjust, Shortcut::Hide, Shortcut::Freeze, Shortcut::Style, Shortcut::Keys, Shortcut::Record, Shortcut::Restart];

    fn key(self) -> &'static str {
        match self {
            Shortcut::Adjust => "adjust",
            Shortcut::Hide => "hide",
            Shortcut::Freeze => "freeze",
            Shortcut::Style => "style",
            Shortcut::Keys => "keys",
            Shortcut::Record => "record",
            Shortcut::Restart => "restart",
        }
    }
}

/// Uma combinação de teclas; `vk` 0 = sem atalho.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Hotkey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub vk: u16,
}

impl Hotkey {
    /// Serve de atalho: com Ctrl, Shift ou Alt, ou uma tecla F (as outras sozinhas são do jogo).
    pub fn valid(&self) -> bool {
        self.vk != 0 && (self.ctrl || self.shift || self.alt || (0x70..=0x87).contains(&self.vk))
    }

    /// As teclas, na ordem em que se escrevem ("Ctrl", "Shift", "O").
    pub fn parts(&self) -> Vec<&'static str> {
        if self.vk == 0 {
            return Vec::new();
        }
        [(self.ctrl, "Ctrl"), (self.shift, "Shift"), (self.alt, "Alt"), (true, vk_name(self.vk))].into_iter().filter(|x| x.0).map(|x| x.1).collect()
    }

    pub fn text(&self) -> String {
        self.parts().join("+")
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "Map<Hotkey>", into = "Map<Hotkey>")]
pub struct Hotkeys([Hotkey; Shortcut::N]);

impl Default for Hotkeys {
    fn default() -> Self {
        // Ctrl + F9 (ajustar), F10 (esconder), F11 (congelar), F7 (estilo), F8 (teclas),
        // F6 (gravar) e F5 (recomeçar o alvo). Nada de Ctrl+Shift+letra: são os atalhos do overlay
        // da AMD (Ctrl+Shift+O abre o dela).
        Hotkeys([0x78, 0x79, 0x7A, 0x76, 0x77, 0x75, 0x74].map(|vk| Hotkey { ctrl: true, shift: false, alt: false, vk }))
    }
}

impl From<Map<Hotkey>> for Hotkeys {
    fn from(m: Map<Hotkey>) -> Self {
        let mut h = Hotkeys::default();
        for (i, s) in Shortcut::ALL.iter().enumerate() {
            if let Some(k) = m.get(s.key()) {
                h.0[i] = if k.valid() { *k } else { Hotkey::default() };
            }
        }
        h
    }
}

impl From<Hotkeys> for Map<Hotkey> {
    fn from(h: Hotkeys) -> Self {
        Shortcut::ALL.iter().map(|s| (s.key().to_string(), h.get(*s))).collect()
    }
}

impl Hotkeys {
    pub fn get(&self, s: Shortcut) -> Hotkey {
        self.0[s as usize]
    }

    /// Troca a combinação; se outro atalho já usava essa, os dois trocam (devolve quem trocou).
    pub fn set(&mut self, s: Shortcut, k: Hotkey) -> Option<Shortcut> {
        let old = self.get(s);
        let other = Shortcut::ALL.into_iter().find(|o| *o != s && k.vk != 0 && self.get(*o) == k);
        if let Some(o) = other {
            self.0[o as usize] = old;
        }
        self.0[s as usize] = k;
        other
    }
}

/// O nome curto de uma tecla (código virtual do Windows), como sai no desenho dela.
pub fn vk_name(vk: u16) -> &'static str {
    const DIGITS: &str = "0123456789";
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const NUM: [&str; 16] = ["Num 0", "Num 1", "Num 2", "Num 3", "Num 4", "Num 5", "Num 6", "Num 7", "Num 8", "Num 9", "Num *", "Num +", "Num .", "Num -", "Num ,", "Num /"];
    const F: [&str; 24] = [
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
    ];
    let at = |base: u16| (vk - base) as usize;
    match vk {
        0 => "",
        0x01 => "ESQ",
        0x02 => "DIR",
        0x04 => "MEIO",
        0x05 => "M4",
        0x06 => "M5",
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0D => "Enter",
        0x10 | 0xA0 => "Shift",
        0x11 | 0xA2 => "Ctrl",
        0x12 | 0xA4 => "Alt",
        0xA1 => "Shift D",
        0xA3 => "Ctrl D",
        0xA5 => "AltGr",
        0x13 => "Pause",
        0x14 => "Caps",
        0x20 => "Espaço",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Esquerda",
        0x26 => "Cima",
        0x27 => "Direita",
        0x28 => "Baixo",
        0x2C => "PrtSc",
        0x2D => "Insert",
        0x2E => "Delete",
        0x30..=0x39 => &DIGITS[at(0x30)..at(0x30) + 1],
        0x41..=0x5A => &LETTERS[at(0x41)..at(0x41) + 1],
        0x60..=0x6F => NUM[at(0x60)],
        0x70..=0x87 => F[at(0x70)],
        0x90 => "NumLk",
        0x91 => "ScrLk",
        _ => symbol_name(vk),
    }
}

/// Teclas de símbolo: o que está escrito nelas depende do teclado (a mesma é "Ç" no brasileiro e
/// ";" no americano), então quem responde é o Windows.
fn symbol_name(vk: u16) -> &'static str {
    #[cfg(windows)]
    {
        use std::sync::Mutex;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
        }
        static SEEN: Mutex<Vec<(u16, &'static str)>> = Mutex::new(Vec::new());
        let mut seen = SEEN.lock().unwrap();
        if let Some(n) = seen.iter().find(|s| s.0 == vk) {
            return n.1;
        }
        // SAFETY: só consulta o layout do teclado; 2 = MAPVK_VK_TO_CHAR (o bit alto marca acento).
        let ch = char::from_u32(unsafe { MapVirtualKeyW(vk as u32, 2) } & 0xFFFF).filter(|c| !c.is_control() && *c != ' ');
        // Uma vez por tecla (são menos de 255): o nome fica para sempre.
        let name: &'static str = ch.map_or("Tecla", |c| Box::leak(c.to_uppercase().to_string().into_boxed_str()));
        seen.push((vk, name));
        name
    }
    #[cfg(not(windows))]
    {
        let _ = vk;
        "Tecla"
    }
}

impl Config {
    pub const SECS: std::ops::RangeInclusive<f32> = 2.0..=15.0;
    pub const OPACITY: std::ops::RangeInclusive<f32> = 0.3..=1.0;

    /// Valores fora da faixa (arquivo editado à mão) voltam para dentro dela.
    pub fn clamped(mut self) -> Self {
        self.timeline_secs = self.timeline_secs.clamp(*Self::SECS.start(), *Self::SECS.end());
        self.opacity = self.opacity.clamp(*Self::OPACITY.start(), *Self::OPACITY.end());
        self.back = self.back.clamp(0.0, 1.0);
        self
    }

    /// Esta configuração com a aparência de `from`. Teclas, atalhos, gravação e alvo não mudam.
    pub fn dressed(self, from: &Config) -> Config {
        Config {
            layout: from.layout,
            style: from.style,
            device: from.device,
            mouse: from.mouse,
            words: from.words,
            gaps: from.gaps,
            key_icons: from.key_icons,
            tint: from.tint,
            pad_labels: from.pad_labels,
            fade_idle: from.fade_idle,
            back: from.back,
            timeline_secs: from.timeline_secs,
            opacity: from.opacity,
            timers: from.timers,
            ..self
        }
        .clamped()
    }
}

/// Uma aparência guardada com nome, com o lugar e o tamanho na tela.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Profile {
    pub name: String,
    /// Só a aparência vale ([`Config::dressed`]).
    pub look: Config,
    pub place: Option<Place>,
}

pub fn load_profiles(data_dir: &Path) -> Vec<Profile> {
    read_json(&dir(data_dir).join(PROFILES)).unwrap_or_default()
}

pub fn save_profiles(data_dir: &Path, p: &[Profile]) -> Result<()> {
    write_json(&dir(data_dir).join(PROFILES), &p)
}

/// Posição (canto superior esquerdo, em fração do monitor) e tamanho (escala) do overlay.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

impl Place {
    pub const SCALE: std::ops::RangeInclusive<f32> = 0.5..=2.5;
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Grava inteiro de uma vez (arquivo temporário + troca), para o outro lado nunca ler pela metade.
pub(crate) fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Cópia de um `config.json` que não abriu (desligou no meio da gravação, edição à mão).
pub const CONFIG_BAD: &str = "config.corrompido.json";

/// A configuração guardada; sem arquivo, o padrão. Um arquivo que existe e não abre é posto de
/// lado em [`CONFIG_BAD`] antes: a próxima gravação não apaga o que a pessoa tinha escolhido.
pub fn load_config(data_dir: &Path) -> Config {
    let path = dir(data_dir).join(CONFIG);
    let c = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Config>(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&path, dir(data_dir).join(CONFIG_BAD));
            Config::default()
        }),
        Err(_) => Config::default(),
    };
    c.clamped()
}

pub fn save_config(data_dir: &Path, c: &Config) -> Result<()> {
    write_json(&dir(data_dir).join(CONFIG), c)
}

pub fn load_place(data_dir: &Path) -> Option<Place> {
    read_json::<Place>(&dir(data_dir).join(PLACE)).map(|p| Place { x: p.x.clamp(-1.0, 0.98), y: p.y.clamp(-1.0, 0.98), scale: p.scale.clamp(*Place::SCALE.start(), *Place::SCALE.end()) })
}

pub fn save_place(data_dir: &Path, p: &Place) -> Result<()> {
    write_json(&dir(data_dir).join(PLACE), p)
}

/// A Rotação ao vivo no OBS: o overlay entrega o desenho numa página deste PC. Desligado até a
/// pessoa ligar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Obs {
    pub on: bool,
    pub port: u16,
    /// Vai no endereço: sem ela, outro programa ou site não vê nada.
    pub key: String,
    /// Até quando (Unix ms) a página mostra a rotação de exemplo, para achar o lugar na cena.
    pub demo_until: i64,
}

impl Default for Obs {
    fn default() -> Self {
        Obs { on: false, port: 47_613, key: String::new(), demo_until: 0 }
    }
}

impl Obs {
    /// 32 dígitos hexadecimais. Arquivo mexido à mão, sem chave de verdade, não liga nada.
    pub fn ready(&self) -> bool {
        self.on && self.port >= 1_024 && self.key.len() == 32 && self.key.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

pub fn load_obs(data_dir: &Path) -> Obs {
    read_json(&dir(data_dir).join(OBS)).unwrap_or_default()
}

pub fn save_obs(data_dir: &Path, o: &Obs) -> Result<()> {
    write_json(&dir(data_dir).join(OBS), o)
}

/// Volta posição e tamanho para o padrão.
pub fn reset_place(data_dir: &Path) {
    let _ = std::fs::remove_file(dir(data_dir).join(PLACE));
}

// ---------------------------------------------------------------------------
// Time em campo
// ---------------------------------------------------------------------------

/// O time do overlay: a vaga 1, 2 e 3 do jogo. O app grava as imagens em `overlay/time/` (o
/// overlay roda elevado e não abre o banco do app) e este arquivo diz qual é qual.
pub const TEAM: &str = "time.json";
pub const TEAM_DIR: &str = "time";

/// Habilidades que têm tecla própria e ícone na ficha.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Skill {
    /// ATQ Normal (clique esquerdo).
    Attack,
    /// Habilidade de Ressonância (E).
    Resonance,
    /// Liberação de Ressonância (R).
    Liberation,
    /// Habilidade Intro (entra ao trocar).
    Intro,
    /// Ruptura de Sintonia (Tune Break).
    Break,
}

impl Skill {
    pub const ALL: [Skill; 5] = [Skill::Attack, Skill::Resonance, Skill::Liberation, Skill::Intro, Skill::Break];

    /// O tipo da habilidade como as fontes escrevem (português ou inglês).
    pub fn from_kind(kind: &str) -> Option<Skill> {
        let k = kind.to_lowercase();
        if k.contains("normal") {
            Some(Skill::Attack)
        } else if k.contains("liberação") || k.contains("liberation") {
            Some(Skill::Liberation)
        } else if k.contains("habilidade de ressonância") || k == "resonance skill" {
            Some(Skill::Resonance)
        } else if k.contains("intro") {
            Some(Skill::Intro)
        } else if k.contains("ruptura de sintonia") || k == "tune break" {
            Some(Skill::Break)
        } else {
            None
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Skill::Attack => "attack",
            Skill::Resonance => "resonance",
            Skill::Liberation => "liberation",
            Skill::Intro => "intro",
            Skill::Break => "break",
        }
    }
}

/// Uma vaga do time: quem é, a cor do elemento e os arquivos de imagem (nomes dentro de
/// `overlay/time/`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct TeamSlot {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    pub avatar: Option<String>,
    pub icons: std::collections::BTreeMap<String, String>,
}

impl TeamSlot {
    pub fn icon(&self, s: Skill) -> Option<&str> {
        self.icons.get(s.key()).map(String::as_str)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Team {
    pub slots: Vec<TeamSlot>,
}

pub fn team_dir(data_dir: &Path) -> PathBuf {
    dir(data_dir).join(TEAM_DIR)
}

pub fn load_team(data_dir: &Path) -> Team {
    read_json(&dir(data_dir).join(TEAM)).unwrap_or_default()
}

/// Imagem de uma vaga, como o app entrega: nome lógico (`avatar`, `attack`…), extensão do
/// arquivo original e os bytes.
pub struct TeamImage {
    pub name: &'static str,
    pub ext: String,
    pub bytes: Vec<u8>,
}

/// Troca o time do overlay: apaga as imagens antigas, grava as novas e o `time.json` por último
/// (o overlay só relê quando ele muda). `slots` vem com as imagens de cada vaga.
pub fn save_team(data_dir: &Path, slots: Vec<(TeamSlot, Vec<TeamImage>)>) -> Result<()> {
    let td = team_dir(data_dir);
    let _ = std::fs::remove_dir_all(&td);
    std::fs::create_dir_all(&td)?;
    let mut team = Team::default();
    for (n, (mut slot, images)) in slots.into_iter().enumerate() {
        slot.avatar = None;
        slot.icons.clear();
        for img in images {
            // Só letras e números no nome (o id e a extensão vêm do banco).
            let ext: String = img.ext.chars().filter(char::is_ascii_alphanumeric).take(5).collect();
            let file = format!("{}_{}_{}.{}", n + 1, slot.id, img.name, ext);
            std::fs::write(td.join(&file), &img.bytes)?;
            if img.name == "avatar" {
                slot.avatar = Some(file);
            } else {
                slot.icons.insert(img.name.to_string(), file);
            }
        }
        team.slots.push(slot);
    }
    write_json(&dir(data_dir).join(TEAM), &team)
}

/// Cor do elemento (a mesma de `theme::element_color` do app), para o overlay, que não tem tema.
pub fn element_rgb(key: &str) -> [u8; 3] {
    match key {
        "glacio" => [0x86, 0xCD, 0xEF],
        "fusion" => [0xEE, 0x8A, 0x5E],
        "electro" => [0xB9, 0x9A, 0xF0],
        "aero" => [0x6F, 0xDD, 0xB3],
        "spectro" => [0xE9, 0xD2, 0x7A],
        "havoc" => [0xD8, 0x6C, 0x96],
        _ => [0xA1, 0xA1, 0xAA],
    }
}

/// Monta o time do overlay a partir do banco do app: nome, cor do elemento, retrato e os ícones
/// das habilidades com tecla própria de cada vaga (na ordem 1, 2, 3 do jogo).
/// Id 0 é vaga vazia. `db_dir` é a pasta do `tethys.db`; `out_dir`, a pasta onde fica `overlay/`.
pub fn team_from_db(db_dir: &Path, out_dir: &Path, ids: &[u32]) -> Result<()> {
    let conn = crate::db::open_read(db_dir)?.ok_or_else(|| anyhow::anyhow!("banco do app não encontrado"))?;
    let lib = crate::db::load_library(&conn)?.ok_or_else(|| anyhow::anyhow!("biblioteca vazia"))?;
    let index = crate::db::asset_index(&conn)?;
    let blob = |rel: &str| -> Option<(String, Vec<u8>)> {
        let a = index.get(rel)?;
        let bytes = crate::db::read_blob(&conn, &a.sha256).ok().flatten()?;
        let ext = Path::new(rel).extension().and_then(|e| e.to_str()).unwrap_or("png").to_string();
        Some((ext, bytes))
    };
    let mut slots = Vec::new();
    for &id in ids.iter().take(3) {
        // Vaga vazia guarda o lugar dela: a 3 não pode virar a 2.
        let Some(r) = lib.resonator(id) else {
            slots.push((TeamSlot::default(), Vec::new()));
            continue;
        };
        let name = ["pt", "en"].iter().find_map(|k| r.name.get(*k)).or_else(|| r.name.values().next()).cloned().unwrap_or_default();
        let key = lib.element(r.element_id).map(|e| e.key.clone()).unwrap_or_default();
        let mut images = Vec::new();
        if let Some((ext, bytes)) = r.icon.as_deref().and_then(blob) {
            images.push(TeamImage { name: "avatar", ext, bytes });
        }
        if let Some(mut d) = crate::db::load_detail(&conn, id)? {
            crate::encore::enrich_detail_from_raw(&mut d, db_dir);
            for s in &d.skills {
                let Some(kind) = Skill::from_kind(&s.kind) else { continue };
                if images.iter().any(|i| i.name == kind.key()) {
                    continue;
                }
                if let Some((ext, bytes)) = s.icon.as_deref().and_then(blob) {
                    images.push(TeamImage { name: kind.key(), ext, bytes });
                }
            }
        }
        // A ficha de quem saiu antes da Ruptura de Sintonia não a traz: o ícone é o da arma.
        if !images.iter().any(|i| i.name == Skill::Break.key()) {
            if let Some((ext, bytes)) = break_icon(r.weapon_type_id).as_deref().and_then(blob) {
                images.push(TeamImage { name: Skill::Break.key(), ext, bytes });
            }
        }
        slots.push((TeamSlot { id, name, color: element_rgb(&key), ..Default::default() }, images));
    }
    save_team(out_dir, slots)
}

/// O ícone da Ruptura de Sintonia de cada tipo de arma (é o mesmo para todos que usam a arma).
pub fn break_icon(weapon_type_id: u32) -> Option<String> {
    let arm = match weapon_type_id {
        1 => "Sword",
        2 => "Knife",
        3 => "Gun",
        4 => "Fist",
        5 => "Magic",
        _ => return None,
    };
    Some(format!("assets/encore/Game/Aki/UI/UIResources/Common/Atlas/SkillIcon/SkillIconNor/SP_IconWeakPointBreak{arm}.webp"))
}

/// Tira o time do overlay.
pub fn clear_team(data_dir: &Path) {
    let _ = std::fs::remove_dir_all(team_dir(data_dir));
    let _ = std::fs::remove_file(dir(data_dir).join(TEAM));
}
/// Batimento mais velho que isso: o overlay não está rodando.
const STALE_MS: i64 = 3_000;

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

/// Batimento do overlay.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Alive {
    pub pid: u32,
    /// Unix ms do último batimento.
    pub beat: i64,
    /// A janela do jogo está na frente.
    pub game: bool,
    #[serde(default)]
    pub obs: ObsLink,
}

/// Como está a página do OBS.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObsLink {
    #[default]
    Off,
    /// No ar, sem ninguém pedindo o desenho.
    Waiting,
    Connected,
    /// Outro programa está usando a porta.
    Busy,
}

pub fn write_alive(data_dir: &Path, a: &Alive) -> Result<()> {
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join(ALIVE), serde_json::to_string(a)?)?;
    Ok(())
}

/// O overlay está aberto (batimento recente).
pub fn alive(data_dir: &Path, now_ms: i64) -> Option<Alive> {
    let a: Alive = serde_json::from_str(&std::fs::read_to_string(dir(data_dir).join(ALIVE)).ok()?).ok()?;
    (now_ms - a.beat < STALE_MS).then_some(a)
}

/// Pede ao overlay para fechar.
pub fn request_stop(data_dir: &Path) -> Result<()> {
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join(STOP), b"")?;
    Ok(())
}

/// O app pediu para fechar (e o pedido é consumido).
pub fn take_stop(data_dir: &Path) -> bool {
    let p = dir(data_dir).join(STOP);
    p.exists() && std::fs::remove_file(&p).is_ok()
}

/// Pede ao TETHYS para importar e mostrar um arquivo de luta (dois cliques nele no Windows).
pub fn request_open(data_dir: &Path, file: &Path) -> Result<()> {
    write_json(&dir(data_dir).join(OPEN), &file)
}

/// O arquivo que pediram para abrir (e o pedido é consumido).
pub fn take_open(data_dir: &Path) -> Option<PathBuf> {
    let p = dir(data_dir).join(OPEN);
    let file = read_json(&p)?;
    std::fs::remove_file(&p).ok()?;
    Some(file)
}

/// O overlay fechou: tira o batimento.
pub fn clear(data_dir: &Path) {
    let _ = std::fs::remove_file(dir(data_dir).join(ALIVE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batimento_e_pedido_de_parar() {
        let tmp = std::env::temp_dir().join(format!("tethys_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(alive(&tmp, 10_000).is_none());
        write_alive(&tmp, &Alive { pid: 7, beat: 10_000, game: true, obs: ObsLink::Waiting }).unwrap();
        assert_eq!(alive(&tmp, 11_000).map(|a| a.pid), Some(7));
        // Batimento velho = fechado (o processo caiu sem limpar).
        assert!(alive(&tmp, 14_000).is_none());
        assert!(!take_stop(&tmp));
        request_stop(&tmp).unwrap();
        assert!(take_stop(&tmp));
        assert!(!take_stop(&tmp));
        clear(&tmp);
        assert!(alive(&tmp, 11_000).is_none());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn config_e_lugar() {
        let tmp = std::env::temp_dir().join(format!("tethys_overlay_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        // Sem arquivo: padrão.
        assert_eq!(load_config(&tmp), Config::default());
        assert!(load_place(&tmp).is_none());
        let c = Config { words: false, timeline_secs: 99.0, opacity: 0.1, ..Default::default() };
        save_config(&tmp, &c).unwrap();
        let back = load_config(&tmp);
        assert!(!back.words);
        // Fora da faixa volta para dentro.
        assert_eq!(back.timeline_secs, 15.0);
        assert_eq!(back.opacity, 0.3);
        // Campo que faltar (ou que sobrar, de versão antiga) fica no padrão.
        std::fs::write(dir(&tmp).join(CONFIG), r#"{"style": "List", "diagram": false}"#).unwrap();
        let old = load_config(&tmp);
        assert_eq!(old.style, Style::List);
        assert_eq!(old.layout, Layout::Full);
        assert_eq!((old.binds, old.hotkeys, old.pad), Default::default());
        // Arquivo estragado: abre no padrão e o conteúdo fica guardado ao lado.
        std::fs::write(dir(&tmp).join(CONFIG), r#"{"style": "Li"#).unwrap();
        assert_eq!(load_config(&tmp), Config::default());
        save_config(&tmp, &Config::default()).unwrap();
        assert_eq!(std::fs::read_to_string(dir(&tmp).join(CONFIG_BAD)).unwrap(), r#"{"style": "Li"#);
        save_place(&tmp, &Place { x: 0.1, y: 0.7, scale: 9.0 }).unwrap();
        assert_eq!(load_place(&tmp).map(|p| p.scale), Some(2.5));
        reset_place(&tmp);
        assert!(load_place(&tmp).is_none());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn teclas_e_atalhos_trocados() {
        let mut c = Config::default();
        // Tecla que já é de outro comando: os dois trocam, nada fica sem tecla.
        assert_eq!(c.binds.set(Cmd::Echo, 0x45), Some(Cmd::Resonance));
        assert_eq!((c.binds.get(Cmd::Echo), c.binds.get(Cmd::Resonance)), (0x45, 0x51));
        assert_eq!(c.binds.set(Cmd::Liberation, 0x05), None);
        assert_eq!(c.pad.set(Cmd::Attack, Some(2)), None);
        assert_eq!(c.pad.set(Cmd::Echo, Some(2)), Some(Cmd::Attack));
        assert_eq!((c.pad.get(Cmd::Attack), c.pad.cmd(2)), (None, Some(Cmd::Echo)));
        let f9 = Hotkey { vk: 0x78, ..Default::default() };
        assert_eq!(c.hotkeys.set(Shortcut::Hide, f9), None);
        // Vai e volta pelo arquivo.
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        // Uma tecla sozinha não vira atalho (é do jogo); o resto do arquivo vale.
        let odd: Config = serde_json::from_str(r#"{"hotkeys": {"hide": {"vk": 72}, "nada": {}}, "binds": {"echo": 9999, "jump": 86}, "pad": {"jump": "Z"}}"#).unwrap();
        assert_eq!(odd.hotkeys.get(Shortcut::Hide), Hotkey::default());
        assert_eq!(odd.hotkeys.get(Shortcut::Adjust).text(), "Ctrl+F9");
        assert_eq!((odd.binds.get(Cmd::Echo), odd.binds.get(Cmd::Jump), odd.pad.get(Cmd::Jump)), (0, 86, None));
        assert_eq!([vk_name(0x37), vk_name(0x5A), vk_name(0x7B), vk_name(0x05)], ["7", "Z", "F12", "M4"]);
    }

    #[test]
    fn time_do_overlay() {
        assert_eq!(Skill::from_kind("ATQ Normal"), Some(Skill::Attack));
        assert_eq!(Skill::from_kind("Habilidade de Ressonância"), Some(Skill::Resonance));
        assert_eq!(Skill::from_kind("Liberação de Ressonância"), Some(Skill::Liberation));
        assert_eq!(Skill::from_kind("Resonance Liberation"), Some(Skill::Liberation));
        assert_eq!(Skill::from_kind("Habilidade Intro"), Some(Skill::Intro));
        assert_eq!(Skill::from_kind("Ruptura de Sintonia"), Some(Skill::Break));
        assert_eq!(Skill::from_kind("Habilidade Inerente"), None);
        assert_eq!(Skill::from_kind("Circuito Ressonante"), None);
        let tmp = std::env::temp_dir().join(format!("tethys_overlay_team_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let slot = TeamSlot { id: 1311, name: "Hsin".into(), color: [200, 120, 60], ..Default::default() };
        let imgs = vec![TeamImage { name: "avatar", ext: "webp".into(), bytes: vec![1, 2] }, TeamImage { name: "resonance", ext: "we/../bp".into(), bytes: vec![3] }];
        save_team(&tmp, vec![(slot, imgs)]).unwrap();
        let t = load_team(&tmp);
        assert_eq!(t.slots.len(), 1);
        assert_eq!(t.slots[0].avatar.as_deref(), Some("1_1311_avatar.webp"));
        // Extensão estranha vira só letras (nada de sair da pasta).
        assert_eq!(t.slots[0].icon(Skill::Resonance), Some("1_1311_resonance.webp"));
        assert!(team_dir(&tmp).join("1_1311_avatar.webp").is_file());
        clear_team(&tmp);
        assert!(load_team(&tmp).slots.is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
