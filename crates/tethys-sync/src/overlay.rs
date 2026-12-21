//! Overlay de botões: o que o app e o `tethys-input` combinam pela pasta do app.
//!
//! O `tethys-input` roda elevado (o jogo roda como administrador), então o app comum não pode
//! fechá-lo nem perguntar a ele direto. A conversa é por arquivos em `<pasta>/overlay/`:
//! - `.ativo`: o batimento do overlay (`{pid, beat, game}`), regravado a cada segundo;
//! - `.parar`: o app pede para fechar;
//! - `config.json` ([`Config`]): o que aparece e como. O app escreve (aba Overlay no jogo) e o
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
    /// Quanto tempo a linha do tempo mostra (s).
    pub timeline_secs: f32,
    /// Opacidade de tudo (0,3–1).
    pub opacity: f32,
    /// Modo Ajustar: o overlay pega o mouse e aparece fora do jogo também.
    pub adjust: bool,
    /// Até quando (Unix ms) o overlay mostra a dica "Ctrl+Shift+O para ajustar".
    pub hint_until: i64,
}

impl Default for Config {
    fn default() -> Self {
        Config { layout: Layout::Full, style: Style::Rail, device: Device::Auto, mouse: true, words: true, timeline_secs: 6.0, opacity: 1.0, adjust: false, hint_until: 0 }
    }
}

impl Config {
    pub const SECS: std::ops::RangeInclusive<f32> = 2.0..=15.0;
    pub const OPACITY: std::ops::RangeInclusive<f32> = 0.3..=1.0;

    /// Valores fora da faixa (arquivo editado à mão) voltam para dentro dela.
    pub fn clamped(mut self) -> Self {
        self.timeline_secs = self.timeline_secs.clamp(*Self::SECS.start(), *Self::SECS.end());
        self.opacity = self.opacity.clamp(*Self::OPACITY.start(), *Self::OPACITY.end());
        self
    }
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

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Grava inteiro de uma vez (arquivo temporário + troca), para o outro lado nunca ler pela metade.
fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_config(data_dir: &Path) -> Config {
    read_json::<Config>(&dir(data_dir).join(CONFIG)).unwrap_or_default().clamped()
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
}

impl Skill {
    pub const ALL: [Skill; 4] = [Skill::Attack, Skill::Resonance, Skill::Liberation, Skill::Intro];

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
/// `db_dir` é a pasta do `tethys.db`; `out_dir`, a pasta onde fica `overlay/`.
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
        let Some(r) = lib.resonator(id) else { continue };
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
        slots.push((TeamSlot { id, name, color: element_rgb(&key), ..Default::default() }, images));
    }
    save_team(out_dir, slots)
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
        write_alive(&tmp, &Alive { pid: 7, beat: 10_000, game: true }).unwrap();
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
        save_place(&tmp, &Place { x: 0.1, y: 0.7, scale: 9.0 }).unwrap();
        assert_eq!(load_place(&tmp).map(|p| p.scale), Some(2.5));
        reset_place(&tmp);
        assert!(load_place(&tmp).is_none());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn time_do_overlay() {
        assert_eq!(Skill::from_kind("ATQ Normal"), Some(Skill::Attack));
        assert_eq!(Skill::from_kind("Habilidade de Ressonância"), Some(Skill::Resonance));
        assert_eq!(Skill::from_kind("Liberação de Ressonância"), Some(Skill::Liberation));
        assert_eq!(Skill::from_kind("Resonance Liberation"), Some(Skill::Liberation));
        assert_eq!(Skill::from_kind("Habilidade Intro"), Some(Skill::Intro));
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
