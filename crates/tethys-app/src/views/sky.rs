//! Céu do Tethys — a tela de Início. Cada Resonator é uma estrela; o mapa ocupa a tela toda e os
//! controles flutuam por cima (vidro escuro), sem roubar espaço do céu.
//!
//! Três arranjos, com as estrelas voando de um para o outro:
//! - **Sinergia**: grafo de forças; dois Resonators se atraem quanto mais aparecem juntos nos
//!   guias oficiais da Kuro;
//! - **Linha do tempo**: → ordem na fonte (aproxima o lançamento), ↕ elemento;
//! - **Elementos**: um aglomerado por elemento, em espiral do primeiro ao mais recente.
//!
//! Camadas desenham as relações da estrela em foco, todas de dado real, **uma ligação por par**
//! (equipe, quem leva, armas e farm do mesmo par viram um arco só, com o rótulo somando os papéis):
//! Equipe, Quem leva, Armas (as recomendadas orbitam a estrela como planetas), Farm em comum e
//! Favoritos. Shift+clique traça a rota de sinergia entre duas estrelas.
//!
//! Movimento: entrada com uma varredura de calibração que acende as estrelas do centro para fora;
//! voo entre arranjos; luzes correndo nos arcos da estrela selecionada. Parado, sem estrela
//! selecionada, o céu não pede quadros.
//!
//! A barra lateral mostra o "Observatório" (mini-mapa, foco e camadas) a partir de
//! [`SkyCard`], publicado aqui a cada quadro; o que o usuário faz nele volta por [`SkyCmd`].

use super::*;
use crate::app::{Action, Call, Ctx, Store, View};
use crate::backdrop::{radial, Rng};
use egui::{pos2, vec2, Align2, FontId, Pos2};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

mod ambience;
mod astrolabe;
mod canvas;
mod chrono;
pub mod cinema;
mod depth;
mod draw;
mod fib;
mod fib_paint;
mod fib_view;
pub mod handoff;
mod feats;
mod footer;
mod galaxy;
mod games;
mod gravity;
mod hud;
mod inspector;
pub mod link;
mod meta;
#[cfg(test)]
mod palco;
mod pieces;
mod relations;
mod split;
mod summon;
mod synergy;
mod system;

use ambience::*;
use canvas::*;
use draw::*;
use footer::*;
use hud::*;
use inspector::*;
use pieces::*;
use relations::*;
use summon::*;
pub use synergy::{constellations, emblem_texture, Constellation, Synergy};
use synergy::*;

/// Cor da sinergia (arranjo e ligações de "aparecem juntos").
pub const SYN: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);
/// Paleta das constelações (uma cor por grupo, suaves para conviver com as cores de elemento).
const CONSTELLATION: [Color32; 8] = [
    Color32::from_rgb(0xA7, 0x8B, 0xFA),
    Color32::from_rgb(0x5E, 0xEA, 0xD4),
    Color32::from_rgb(0xF9, 0xA8, 0xD4),
    Color32::from_rgb(0xFC, 0xD3, 0x4D),
    Color32::from_rgb(0x93, 0xC5, 0xFD),
    Color32::from_rgb(0xFD, 0xBA, 0x74),
    Color32::from_rgb(0x86, 0xEF, 0xAC),
    Color32::from_rgb(0xC4, 0xB5, 0xFD),
];

/// Cor das armas (camada e planetas).
const WEP: Color32 = Color32::from_rgb(0x7D, 0xD3, 0xFC);
/// Cor da relação Mesma build (eco principal e sonata do guia).
const BUILD: Color32 = Color32::from_rgb(0xBE, 0xF2, 0x64);
/// Disco de acreção do buraco negro (quente, para contrastar com a noite fria).
const HOLE: Color32 = Color32::from_rgb(0xFF, 0xB0, 0x6B);
/// Segundo time na Constelação do Sentinela (o primeiro usa a cor de estrela).
const TEAM2: Color32 = Color32::from_rgb(0xC4, 0xB5, 0xFD);
/// Cor da rota entre duas estrelas.
const ROUTE: Color32 = Color32::from_rgb(0x5E, 0xEA, 0xD4);

const CARD_ID: &str = "sky_card";
const CMD_ID: &str = "sky_cmd";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    /// Teia de sinergia: as ligações de fundo do grafo, o tamanho por centralidade e os mais
    /// ligados. Desligada, o céu fica só com estrelas e constelações.
    Synergy,
    /// Comunidades desenhadas como constelações (traço, névoa e nome).
    Constellations,
    /// Via Láctea, cintilação e estrelas cadentes.
    Ambience,
    /// O buraco negro do centro engole: a constelação arrastada até ele (com Ctrl, só a estrela);
    /// quem não tem laço nos guias já orbita o disco. Clique num ponto do disco para devolver.
    BlackHole,
    /// Os membros de cada constelação orbitam devagar a estrela do centro.
    Orbits,
    /// As 5★ do histórico de convocações: crateras e o "Reviver".
    Meteors,
    /// Agenda de banners: halo em quem está em banner, contagem para quem vem.
    Horizon,
    /// Névoa sobre quem você não tem.
    Fog,
    /// Materiais dos planos de farm marcados, em órbita do céu.
    Belt,
    /// Guias com time ganhos ou perdidos desde o sync anterior.
    Trend,
    Team,
    Calls,
    Weapons,
    Farm,
    Favorites,
    /// Quem você tem aceso (o resto apagado) e os seus times de Equipes como figuras.
    Mine,
    /// Quem divide o eco principal ou a sonata de 5 peças da build do guia com a estrela em foco.
    /// Fica no fim para não mudar o índice das outras nos links e nas preferências guardadas.
    Builds,
}

pub const N_LAYERS: usize = 17;
/// Camadas antes de Mesma build.
const PRE_BUILD_LAYERS: usize = 16;
/// Camadas antes de Meus times.
const PRE_MINE_LAYERS: usize = 10;
/// Camadas antes de Meteoros, Banners, Névoa, Cinturão e Em alta (entram depois das Órbitas).
const PRE_FEAT_LAYERS: usize = 11;
/// Velocidades das Órbitas (multiplicador, rótulo).
const ORBIT_SPEEDS: [(f32, &str); 3] = [(1.0, "1×"), (2.0, "2×"), (4.0, "4×")];
/// Camadas do grupo "Céu" (o que o céu desenha); as demais são relações da estrela em foco.
pub const SKY_LAYERS: usize = 10;
/// Camadas antes das Órbitas.
const PRE_ORBIT_LAYERS: usize = 9;
/// Camadas que existiam antes de Sinergia, Constelações e Céu vivo virarem camadas.
const OLD_LAYERS: usize = 5;
/// Camadas antes do Buraco negro.
const PRE_HOLE_LAYERS: usize = 8;

impl Layer {
    pub const ALL: [Layer; N_LAYERS] = [Layer::Synergy, Layer::Constellations, Layer::Ambience, Layer::BlackHole, Layer::Orbits, Layer::Meteors, Layer::Horizon, Layer::Fog, Layer::Belt, Layer::Trend, Layer::Team, Layer::Calls, Layer::Weapons, Layer::Farm, Layer::Favorites, Layer::Mine, Layer::Builds];
    pub fn label(self) -> &'static str {
        match self {
            Layer::Synergy => "Sinergia",
            Layer::Constellations => "Constelações",
            Layer::Ambience => "Céu vivo",
            Layer::BlackHole => "Buraco negro",
            Layer::Orbits => "Órbitas",
            Layer::Meteors => "Meteoros",
            Layer::Horizon => "Banners",
            Layer::Fog => "Névoa",
            Layer::Belt => "Cinturão",
            Layer::Trend => "Em alta",
            Layer::Team => "Equipe",
            Layer::Calls => "Outros times",
            Layer::Weapons => "Armas",
            Layer::Farm => "Farm em comum",
            Layer::Favorites => "Favoritos",
            Layer::Mine => "Meus times",
            Layer::Builds => "Mesma build",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Layer::Synergy => "Teia de sinergia: quem aparece junto nos mesmos guias (cosseno: guias juntos ÷ √(guias de cada um)). Liga as linhas de fundo, o tamanho por centralidade (PageRank, ◆) e os mais ligados. Desligue tudo para um céu limpo, só com as constelações.",
            Layer::Constellations => "Facções do jogo (a Afiliação do perfil oficial) como constelações: cada uma na sua região, traço curto entre vizinhas (árvore mínima), névoa e o nome da facção. ✦ = as 3 maiores. Com uma estrela em foco e a Equipe ligada, surgem as Constelações do Sentinela: o Time 1 e o Time 2 dela, unindo as facções de onde vêm. Clique no nome para voar até lá.",
            Layer::Ambience => "Via Láctea ao fundo, estrelas cintilando e, de tempos em tempos, uma estrela cadente que cai em alguém de verdade.",
            Layer::BlackHole => "O buraco negro do centro passa a engolir. No Céu, arraste uma constelação até ele e ela entra inteira; segurando Ctrl, vai só a estrela que você pegou. Em Elementos, entra uma estrela de cada vez. Clique num ponto do disco para devolver e dê um duplo clique no buraco para devolver tudo. Quem não tem laço nenhum nos guias (ninguém leva para o time) já orbita o disco. Segure B para uma lente gravitacional no cursor.",
            Layer::Orbits => "Tudo gira devagar em volta do buraco negro do centro. No Céu, cada constelação gira rígida em volta da estrela-guia e orbita o centro. Em Elementos, cada aglomerado faz o mesmo giro. Indisponível na Linha do tempo. Desligue para o céu parado.",
            Layer::Meteors => "As 5★ de personagem do seu histórico de convocações (a conta importada por último no Convene): um anel por cópia e uma rachadura se alguma veio de 50/50 perdido. \"Reviver convocações\", na barra de baixo, toca o histórico em ordem, um meteoro por 5★.",
            Layer::Horizon => "A agenda de banners do Convene: halo pulsando em quem está em banner agora (com a data de fim), anel girando e contagem em quem já tem banner marcado, cauda apagada em quem espera reprise. Só 5★ em destaque têm data.",
            Layer::Fog => "Névoa sobre quem você ainda não tem (histórico de convocações, Rover e as marcações em Equipes). Quem chegou desde a última visita ao céu estoura numa supernova.",
            Layer::Belt => "Os materiais específicos dos seus planos de farm marcados giram em volta do céu, com um fio até cada Resonator dos planos que os gasta. Passe o mouse num material para ver todo mundo que o usa.",
            Layer::Trend => "Quanto cada Resonator ganhou ou perdeu em guias com time desde o sync anterior. Precisa de dois syncs guardados; o primeiro só tira o retrato.",
            Layer::Team => "Constelações do Sentinela da estrela em foco: Time 1 (guia oficial mais curtido) e Time 2 (o guia mais curtido com outros titulares), cada um como uma figura de três estrelas. Tracejado: alternativas de cada vaga.",
            Layer::Calls => "Todos os times de outros Resonators (guias oficiais) em que a estrela em foco entra. Arco cheio: no time do guia mais curtido, com o colega de vaga ligado por um fio; tracejado: só em outros guias.",
            Layer::Weapons => "As armas recomendadas pelo jogo orbitam a estrela como planetas; as linhas vão a quem tem armas recomendadas em comum.",
            Layer::Farm => "Quem gasta os mesmos materiais específicos de ascensão e habilidades. Materiais que mais de um terço dos Resonators usam ficam de fora.",
            Layer::Favorites => "Apaga o céu e deixa acesos só os seus favoritos.",
            Layer::Mine => "Deixa acesos só os Resonators que você tem (histórico de convocações, Rover e as suas marcações em Equipes) e desenha os times montados em Equipes: linha cheia entre quem você tem, tracejada até quem falta.",
            Layer::Builds => "Quem usa o mesmo eco principal ou a mesma sonata de 5 peças na build do guia (a formação principal) da estrela em foco. Linha cheia: divide os dois; tracejada: só um. Quem não tem build no guia fica de fora.",
        }
    }
    /// Uma linha sobre o que a camada desenha (no menu Camadas; o texto inteiro fica no hover).
    fn short(self) -> &'static str {
        match self {
            Layer::Synergy => "Linhas de quem aparece junto nos guias",
            Layer::Constellations => "Facções do jogo como constelações",
            Layer::Ambience => "Via Láctea, cintilação e estrelas cadentes",
            Layer::BlackHole => "O centro engole o que você arrasta até ele",
            Layer::Orbits => "O céu gira em volta do centro",
            Layer::Meteors => "Suas 5★ convocadas, como crateras",
            Layer::Horizon => "Quem está ou vai entrar em banner",
            Layer::Fog => "Névoa em quem você não tem",
            Layer::Belt => "Materiais dos seus planos de farm",
            Layer::Trend => "Guias ganhos desde o sync anterior",
            Layer::Team => "Time 1 e Time 2 dos guias oficiais",
            Layer::Calls => "Times de outros em que ela entra",
            Layer::Weapons => "Armas recomendadas, como planetas",
            Layer::Farm => "Quem gasta os mesmos materiais",
            Layer::Favorites => "Deixa acesos só os seus favoritos",
            Layer::Mine => "Quem você tem e os seus times",
            Layer::Builds => "Mesmo eco principal ou sonata no guia",
        }
    }
    pub fn color(self) -> Color32 {
        match self {
            Layer::Synergy => SYN,
            Layer::Constellations => CONSTELLATION[1],
            Layer::Ambience => mix(SYN, STAR, 0.6),
            Layer::BlackHole => HOLE,
            Layer::Orbits => CONSTELLATION[4],
            Layer::Meteors => rarity_color(5),
            Layer::Horizon => SIGNAL,
            Layer::Fog => Color32::from_rgb(0x8A, 0x93, 0xA8),
            Layer::Belt => mix(CALM, WEP, 0.4),
            Layer::Trend => mix(CALM, SYN, 0.5),
            Layer::Team => STAR,
            Layer::Calls => SIGNAL,
            Layer::Weapons => WEP,
            Layer::Farm => CALM,
            Layer::Favorites => Color32::from_rgb(0xF4, 0x72, 0xB6),
            Layer::Mine => mix(CALM, STAR, 0.25),
            Layer::Builds => BUILD,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    /// O céu: estrelas no arranjo de sinergia (quem anda junto fica perto), com as constelações.
    Synergy,
    Timeline,
    Elements,
    /// Sua galáxia de convocações: as estrelas vão para os braços dos banners (ver `galaxy.rs`).
    Galaxy,
}

impl Mode {
    const ALL: [Mode; 4] = [Mode::Synergy, Mode::Timeline, Mode::Elements, Mode::Galaxy];
    fn label(self) -> &'static str {
        match self {
            Mode::Synergy => "Céu",
            Mode::Timeline => "Linha do tempo",
            Mode::Elements => "Elementos",
            Mode::Galaxy => "Convocações",
        }
    }
    /// Rótulo curto (celular).
    fn short_label(self) -> &'static str {
        match self {
            Mode::Timeline => "Tempo",
            Mode::Galaxy => "Convene",
            m => m.label(),
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Mode::Synergy => "Cada facção do jogo ocupa uma região do céu, com quem anda junto nos guias mais perto. Ligue a camada Sinergia para ver a teia por trás. Arraste com o botão direito para inclinar: quem tem mais guias sobe. A tecla O troca as constelações pela Galáxia, em que todos orbitam o buraco negro.",
            Mode::Timeline => "Horizontal = ordem na fonte (aproxima o lançamento); vertical = elemento.",
            Mode::Elements => "Um aglomerado por elemento, em espiral do primeiro (centro) ao mais recente (borda). Arraste com o botão direito para inclinar: quem tem mais guias sobe.",
            Mode::Galaxy => "Suas convocações em espiral: um braço por banner, do primeiro tiro (centro) ao mais recente (borda). Cada estrela fica onde você a tirou; quem falta, no halo.",
        }
    }
}

// ---------------------------------------------------------------------------
// Estado, cartão da barra lateral e comandos
// ---------------------------------------------------------------------------

/// O que a barra lateral mostra no "Observatório" (publicado a cada quadro pelo céu).
#[derive(Clone)]
pub struct SkyCard {
    pub focus: Option<u32>,
    pub why: &'static str,
    /// Estrelas em coordenadas 0–1 do quadro, com a cor e se estão acesas.
    pub dots: Vec<(Pos2, Color32, bool)>,
    /// Posição (0–1) e cor da estrela em foco.
    pub focus_at: Option<(Pos2, Color32)>,
    /// Parte do quadro visível (0–1).
    pub view: Rect,
    pub layers: [bool; N_LAYERS],
    /// Quantas relações a estrela em foco tem em cada camada.
    pub counts: [usize; N_LAYERS],
    pub mode: &'static str,
    /// Pulso de entrada: origem (0–1), cor e progresso (1 = terminou).
    pub sweep: (Pos2, Color32, f32),
    /// Ligações da estrela em foco (0–1, cor da camada), para o mini-mapa.
    pub links: Vec<(Pos2, Pos2, Color32)>,
    /// Proporção do quadro do céu (largura / altura), para o mini-mapa não deformar.
    pub aspect: f32,
}

/// Pedidos da barra lateral para o céu.
#[derive(Clone, Copy, Debug)]
pub enum SkyCmd {
    Toggle(usize),
    PanTo(Pos2),
    Fit,
    /// Seleciona a estrela e voa até ela (clique no nome de uma constelação).
    Focus(u32),
}

const PULSE_KEY: &str = "sky_pulse_on";

/// Aurora do Céu vivo: duas cortinas de luz no alto do céu, ondulando devagar. Cada cortina é uma
/// faixa de malha com a borda de baixo acesa e a de cima sumindo; dobras de brilho correm ao
/// longo dela. `t` parado (movimento reduzido) congela as ondas; `w` é o peso da camada.
fn aurora(p: &egui::Painter, rect: Rect, pan: Vec2, t: f32, w: f32) {
    if w <= 0.01 {
        return;
    }
    const N: u32 = 72;
    // (altura da base no céu, intensidade, cor A, cor B, fase)
    let curtains = [(0.16_f32, 1.0_f32, ROUTE, SYN, 0.0_f32), (0.25, 0.65, SYN, WEP, 2.4)];
    for (base, gain, ca, cb, ph) in curtains {
        let mut m = egui::Mesh::default();
        for k in 0..=N {
            let u = k as f32 / N as f32;
            let x = rect.left() - 40.0 + u * (rect.width() + 80.0);
            // Paralaxe bem leve: a aurora está "longe", anda menos que as estrelas.
            let xs = x - pan.x * 0.08;
            let y = rect.top() + rect.height() * base + pan.y * 0.06 + 26.0 * (xs * 0.0045 + t * 0.13 + ph).sin() + 12.0 * (xs * 0.013 - t * 0.21 + ph * 1.7).sin();
            let h = 60.0 + 55.0 * (0.5 + 0.5 * (xs * 0.007 + t * 0.09 + ph).sin());
            let fold = 0.4 + 0.6 * (0.5 + 0.5 * (xs * 0.021 + t * 0.35 + ph).sin()).powf(1.6);
            let ends = (u * 5.0).min((1.0 - u) * 5.0).min(1.0);
            let col = mix(ca, cb, 0.5 + 0.5 * (xs * 0.0032 + t * 0.07 + ph).sin());
            let a = 0.08 * gain * w * fold * ends;
            m.colored_vertex(pos2(x, y + 12.0), Color32::TRANSPARENT);
            m.colored_vertex(pos2(x, y), with_alpha(col, a));
            m.colored_vertex(pos2(x, y - h * 0.35), with_alpha(col, a * 0.5));
            m.colored_vertex(pos2(x, y - h), Color32::TRANSPARENT);
            if k > 0 {
                let (a0, b0) = ((k - 1) * 4, k * 4);
                for r in 0..3 {
                    m.add_triangle(a0 + r, b0 + r, a0 + r + 1);
                    m.add_triangle(a0 + r + 1, b0 + r, b0 + r + 1);
                }
            }
        }
        p.add(m);
    }
}

/// Pulso de entrada ligado? (conta.db; padrão ligado)
fn pulse_enabled(ctx: &egui::Context) -> bool {
    crate::user::get_or_migrate::<bool>(ctx, PULSE_KEY, egui::Id::unique(PULSE_KEY)).unwrap_or(true)
}

pub fn card(ctx: &egui::Context) -> Option<SkyCard> {
    ctx.data(|d| d.get_temp::<SkyCard>(egui::Id::unique(CARD_ID)))
}

pub fn send(ctx: &egui::Context, cmd: SkyCmd) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(CMD_ID), cmd));
    ctx.request_repaint();
}

/// Preferências do céu salvas entre sessões: arranjo, barra/painel recolhidos, camadas e filtros.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct SkyPrefs {
    mode: u8,
    hud_min: bool,
    insp_min: bool,
    inspector: bool,
    /// Vec (e não array) para ler as preferências antigas, de 5 camadas e 4 arranjos.
    layers: Vec<bool>,
    hidden: Vec<u32>,
    rarity: u8,
    /// Estrelas jogadas no buraco negro (escondidas) e esquecidas resgatadas de lá.
    #[serde(default)]
    swallowed: Vec<u32>,
    #[serde(default)]
    rescued: Vec<u32>,
    /// Quanto o céu já girou (s de órbita, arredondado): ao voltar ao céu ou reabrir o app, as
    /// constelações continuam de onde pararam em vez de voltar à posição inicial.
    #[serde(default)]
    orbit_s: u32,
    /// Estrelas novas já vistas e o sync (`synced_at_unix`) a que a lista se refere.
    #[serde(default)]
    new_seen: Vec<u32>,
    #[serde(default)]
    new_sync: u64,
    /// Índice em `ORBIT_SPEEDS`.
    #[serde(default)]
    orbit_speed: u8,
    /// Constelações inteiras dentro do buraco negro (pelo nome).
    #[serde(default)]
    eaten_sets: Vec<String>,
    /// No Céu: a Galáxia no lugar das constelações, e o dia (desde 1970) em que a entrada dela
    /// tocou por extenso pela última vez.
    #[serde(default)]
    galaxy: bool,
    #[serde(default)]
    galaxy_day: u32,
}

const PREFS_KEY: &str = "sky_prefs";

impl SkyState {
    fn prefs(&self) -> SkyPrefs {
        SkyPrefs {
            mode: Mode::ALL.iter().position(|m| *m == self.mode).unwrap_or(0) as u8,
            hud_min: self.hud_min,
            insp_min: self.insp_min,
            inspector: self.inspector,
            layers: self.layers.to_vec(),
            hidden: self.hidden.clone(),
            rarity: self.rarity,
            swallowed: self.swallowed.clone(),
            rescued: self.rescued.clone(),
            orbit_s: self.orbit_t.max(0.0) as u32,
            new_seen: self.new_seen.clone(),
            new_sync: self.new_sync,
            orbit_speed: self.orbit_speed,
            eaten_sets: self.eaten.clone(),
            galaxy: self.galaxy,
            galaxy_day: self.galaxy_day,
        }
    }
    fn apply(&mut self, p: SkyPrefs) {
        // Formato antigo: 5 camadas (sem Sinergia) e 4 arranjos (Céu, Sinergia, Linha, Elementos).
        let old = p.layers.len() == OLD_LAYERS;
        let mode = if old { (p.mode as usize).saturating_sub(1) } else { p.mode as usize };
        self.mode = Mode::ALL.get(mode).copied().unwrap_or(Mode::Synergy);
        self.mode_from = self.mode;
        self.hud_min = p.hud_min;
        // Painel recolhido virou o padrão junto com o formato novo: quem vem do antigo começa assim.
        self.insp_min = p.insp_min || old;
        self.inspector = p.inspector;
        let mut layers = p.layers;
        if old {
            layers.splice(0..0, [p.mode == 1, true, true]);
        }
        if layers.len() == PRE_HOLE_LAYERS {
            layers.insert(Layer::BlackHole as usize, true);
        }
        if layers.len() == PRE_ORBIT_LAYERS {
            layers.insert(Layer::Orbits as usize, true);
        }
        if layers.len() == PRE_MINE_LAYERS {
            layers.push(false);
        }
        if layers.len() == PRE_FEAT_LAYERS {
            layers.splice(Layer::Meteors as usize..Layer::Meteors as usize, [true, true, false, false, false]);
        }
        if layers.len() == PRE_BUILD_LAYERS {
            layers.push(false);
        }
        self.swallowed = p.swallowed;
        self.rescued = p.rescued;
        self.orbit_t = p.orbit_s as f64;
        self.new_seen = p.new_seen;
        self.new_sync = p.new_sync;
        self.orbit_speed = p.orbit_speed.min(ORBIT_SPEEDS.len() as u8 - 1);
        self.eaten = p.eaten_sets;
        self.galaxy = p.galaxy;
        self.galaxy_day = p.galaxy_day;
        if layers.len() == N_LAYERS {
            self.layers.copy_from_slice(&layers);
        }
        self.hidden = p.hidden;
        self.rarity = p.rarity;
    }
}

/// Traçado guardado de uma constelação: ids dos membros (na ordem do quadro) e as ligações
/// entre posições dessa lista.
type Bones = (Vec<u32>, Vec<(usize, usize)>);

/// Como o quadro das constelações se comporta debaixo da Galáxia.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Under {
    /// Sozinho na tela: mouse, teclas e estrelas são dele.
    #[default]
    Awake,
    /// A Galáxia está entrando: as estrelas já são as dela.
    Falling,
    /// A Galáxia está saindo: as estrelas voltam, mas ninguém mexe ainda.
    Rising,
}

/// Estado da tela (o que não está em `SkyPrefs` não persiste entre sessões).
#[derive(Clone)]
pub struct SkyState {
    zoom: f32,
    zoom_t: f32,
    pan: Vec2,
    pan_t: Vec2,
    /// Inclinação do plano e paralaxe (ver `depth`).
    depth: depth::Depth,
    /// Arrasto com o botão direito: começou agora (para distinguir de um clique que nivela).
    tilt_drag: bool,
    /// Zoom infinito: o sistema da estrela (ver `system`).
    sys: system::Sys,
    sel: Option<u32>,
    layers: [bool; N_LAYERS],
    query: String,
    mode: Mode,
    mode_from: Mode,
    mode_t0: f64,
    /// Onde cada estrela estava na tela (em unidades do céu) quando o arranjo mudou: o voo sai
    /// daqui, não do começo do arranjo antigo. Trocar no meio do voo não dá salto.
    mode_snap: HashMap<u32, Pos2>,
    /// Posição mostrada no quadro anterior (fonte do `mode_snap`).
    last_u: HashMap<u32, Pos2>,
    inspector: bool,
    graph: Option<Arc<Synergy>>,
    enter_t: f64,
    last_t: f64,
    /// `Ctx::entered` da última entrada vista (detecta navegação, não intervalo sem quadros).
    entered: f64,
    /// Carimbo que os caches do céu usam (conta, histórico, meta, galáxia). Na volta de uma ficha
    /// fica o da entrada anterior até a animação acabar: refazer tudo (e reler o conta.db) no
    /// primeiro quadro travava a volta.
    data_stamp: f64,
    /// Fase acumulada das órbitas (segundos com a camada ligada).
    orbit_t: f64,
    /// Velocidade das órbitas (índice em `ORBIT_SPEEDS`).
    orbit_speed: u8,
    /// Início da onda de choque da ejeção do buraco negro.
    hole_burst: Option<f64>,
    /// Inércia do arrasto (px/s): soltar o céu com o mouse em movimento faz ele deslizar e parar.
    fling: Vec2,
    /// Último fragmento escrito na URL (web): outro diferente na barra é um link colado.
    link_last: String,
    /// Modo cinema rodando (ver `cinema.rs`).
    cinema: Option<cinema::Cinema>,
    /// Último gesto no céu (para o cinema ligar sozinho).
    idle_t: f64,
    /// A gravidade das constelações, cada uma um corpo só (ver `gravity.rs`).
    grav: gravity::Gravity,
    /// Constelações inteiras dentro do buraco negro, pelo nome (quem entrou só, em `swallowed`).
    eaten: Vec<String>,
    /// No Céu, a Galáxia no lugar das constelações (guardado mesmo em outro arranjo).
    galaxy: bool,
    /// Dia (desde 1970) em que a entrada da Galáxia tocou por extenso.
    galaxy_day: u32,
    /// A Galáxia: anéis, gravidade e câmera (ver `fib`), e a mão nela (ver `fib_view`).
    fib: fib::Fib,
    fib_hand: fib_view::Hand,
    under: Under,
    /// Voltando da Galáxia: as constelações saem do centro (desde quando, e se já foram chamadas).
    emerge: Option<(f64, bool)>,
    /// Máquina do tempo aberta (a data do céu).
    chrono: Option<chrono::Chrono>,
    /// Quem ainda não existia na data da máquina do tempo (refeito por quadro).
    absent: std::collections::HashSet<u32>,
    /// Astrolábio de times aberto.
    astro: Option<astrolabe::Astro>,
    /// Céu dividido (lâmina e lente).
    split: Option<split::Split>,
    ripple: Option<(u32, f64)>,
    /// Rota de sinergia (Shift+clique): de → até.
    route: Option<(u32, u32)>,
    /// Elementos apagados pelo filtro.
    hidden: Vec<u32>,
    /// 0 = todas as raridades; 4 ou 5 = só essa.
    rarity: u8,
    /// Centralizar a câmera nesta estrela no próximo quadro.
    fly: Option<u32>,
    pan_to: Option<Pos2>,
    /// Câmera presa a uma estrela que se move (modo Órbitas): id e deslocamento (em unidades do
    /// céu) do ponto focado em relação a ela. Arrastar ou dar zoom solta.
    follow: Option<(u32, Vec2)>,
    /// Áreas dos controles flutuantes no quadro anterior (o céu não reage embaixo delas).
    blocked: Vec<Rect>,
    /// Abertura da ficha (duplo clique): estrela e início. Um cometa cai nela, a câmera mergulha
    /// e o retrato voa até o hero.
    warp: Option<(u32, f64)>,
    /// Arma em foco (clique num planeta): acende quem a tem como recomendada.
    weapon: Option<u32>,
    /// O pulso de entrada já tocou nesta sessão.
    pulsed: bool,
    /// Barra de cima recolhida: só marca e arranjos (camadas e filtros ficam no Observatório).
    hud_min: bool,
    /// Painel da direita recolhido num mini-card (retrato, nome e "Abrir ficha").
    insp_min: bool,
    /// Sugestões da busca: aberta e item marcado pelas setas.
    sugg_open: bool,
    sugg: usize,
    /// Câmera antes da convocação (a volta restaura) e a ficha aberta por ela.
    pre_cam: Option<(f32, Vec2)>,
    opened: Option<u32>,
    /// Volta ao céu depois da ficha: estrela, início e se a câmera já foi posta no mergulho.
    ret: Option<(u32, f64, bool)>,
    /// Preferências já lidas do disco nesta sessão.
    prefs_loaded: bool,
    /// Estrela cadente do modo Céu: início, de onde vem e em qual estrela cai.
    meteor: Option<(f64, Pos2, u32)>,
    next_meteor: f64,
    /// Buraco negro: estrelas jogadas nele, esquecidas resgatadas, a estrela sendo arrastada e
    /// as transições (id → início, entrando?).
    swallowed: Vec<u32>,
    rescued: Vec<u32>,
    drag_star: Option<u32>,
    hole_anim: HashMap<u32, (f64, bool)>,
    /// Constelação em foco e quando entrou em foco (o emblema se desenha nesse instante).
    fig_focus: Option<(usize, f64)>,
    /// Traçado de cada constelação no quadro anterior (membros e ligações). Só troca quando o
    /// novo é bem mais curto: com as estrelas se mexendo, duas ligações de tamanho quase igual
    /// trocavam de lugar a cada quadro e o traço piscava.
    bones: HashMap<usize, Bones>,
    /// Enquadrar o céu inteiro no próximo quadro (ao entrar na tela e com 0/F).
    fit_req: bool,
    /// Quando se entrou na tela por último (`Ctx::entered`), para enquadrar e mostrar os atalhos.
    last_entered: f64,
    /// Lista de atalhos do rodapé: aparece por alguns segundos ao entrar; o "?" a fixa.
    hints_t0: f64,
    hints_pin: bool,
    /// Legenda das linhas aberta.
    legend_open: bool,
    /// Lado do nome do buraco negro (0 embaixo, 1 em cima, 2 direita, 3 esquerda).
    hole_side: usize,
    /// Passeio guiado: posição na ordem das constelações e início da parada atual.
    tour: Option<(usize, f64)>,
    /// Estrelas novas do último sync já vistas (focadas ou abertas) e de qual sync é a lista.
    new_seen: Vec<u32>,
    new_sync: u64,
    /// Minijogo aberto (clique no buraco negro).
    game: Option<games::Game>,
    /// Camadas abertas dentro da barra de cima.
    layers_open: bool,
    /// Clique simples no buraco negro esperando para ver se vira duplo (ejetar) antes de abrir o
    /// jogo: quando e onde.
    hole_click: Option<(f64, Pos2)>,
    /// Recursos que cruzam outras telas (convocações, banners, farm, Equipes).
    feats: feats::FeatState,
}

impl SkyState {
    /// Troca de arranjo: o voo parte de onde as estrelas estão agora.
    fn switch_mode(&mut self, m: Mode, t: f64) {
        if m == self.mode {
            return;
        }
        self.mode_from = self.mode;
        self.mode = m;
        self.mode_t0 = t;
        self.mode_snap = self.last_u.clone();
        // Convocações é um objeto só (o disco): a câmera o enquadra ao entrar.
        if m == Mode::Galaxy {
            self.fit();
        }
    }
}

impl Default for SkyState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            zoom_t: 1.0,
            pan: Vec2::ZERO,
            pan_t: Vec2::ZERO,
            depth: depth::Depth::default(),
            tilt_drag: false,
            sys: system::Sys::default(),
            sel: None,
            layers: [true, true, true, true, true, true, true, false, false, false, true, true, false, false, false, false, false],
            query: String::new(),
            mode: Mode::Synergy,
            mode_from: Mode::Synergy,
            mode_t0: -10.0,
            mode_snap: HashMap::new(),
            last_u: HashMap::new(),
            inspector: true,
            graph: None,
            enter_t: 0.0,
            last_t: -10.0,
            entered: -1.0,
            data_stamp: -1.0,
            orbit_t: 0.0,
            orbit_speed: 0,
            hole_burst: None,
            fling: Vec2::ZERO,
            link_last: String::new(),
            cinema: None,
            idle_t: 0.0,
            grav: gravity::Gravity::default(),
            eaten: vec![],
            galaxy: false,
            galaxy_day: 0,
            fib: fib::Fib::default(),
            fib_hand: fib_view::Hand::default(),
            under: Under::Awake,
            emerge: None,
            chrono: None,
            absent: Default::default(),
            astro: None,
            split: None,
            ripple: None,
            route: None,
            hidden: vec![],
            rarity: 0,
            fly: None,
            pan_to: None,
            follow: None,
            blocked: vec![],
            warp: None,
            weapon: None,
            pulsed: false,
            hud_min: false,
            insp_min: true,
            sugg_open: false,
            sugg: 0,
            pre_cam: None,
            opened: None,
            ret: None,
            prefs_loaded: false,
            meteor: None,
            next_meteor: 6.0,
            swallowed: vec![],
            rescued: vec![],
            drag_star: None,
            fig_focus: None,
            bones: HashMap::new(),
            fit_req: false,
            last_entered: -1.0,
            hints_t0: 0.0,
            hints_pin: false,
            legend_open: false,
            hole_side: 0,
            tour: None,
            new_seen: vec![],
            new_sync: 0,
            hole_anim: HashMap::new(),
            game: None,
            layers_open: false,
            hole_click: None,
            feats: feats::FeatState::default(),
        }
    }
}

impl SkyState {
    /// Camada ligada E disponível no arranjo atual.
    fn on(&self, l: Layer) -> bool {
        self.layers[l as usize] && self.available(l)
    }
    /// Na Linha do tempo a posição é a data: órbitas, buraco negro e constelações embaralhariam
    /// a leitura. Em Elementos os grupos já são os aglomerados de elemento, então constelações
    /// (por região) cruzariam o céu inteiro. Ficam desabilitados ali (a escolha do usuário é
    /// guardada e volta no Céu).
    ///
    /// Camadas que repetem outra também saem: a Névoa apaga quem você não tem, o que Meus times já
    /// faz (com ela ligada, a Névoa fica desabilitada).
    ///
    /// Na Galáxia a posição é o peso nos guias, e escolher alguém já traz os parceiros para os anéis
    /// de dentro: teia, constelações e as relações da estrela em foco repetiriam isso em linhas.
    fn available(&self, l: Layer) -> bool {
        if l == Layer::Fog && self.layers[Layer::Mine as usize] {
            return false;
        }
        if self.in_galaxy() {
            return matches!(l, Layer::Ambience | Layer::Meteors | Layer::Horizon | Layer::Fog | Layer::Trend | Layer::Favorites | Layer::Mine);
        }
        match self.mode {
            // O cinturão contorna o céu inteiro; na faixa da Linha do tempo ele só atrapalharia.
            Mode::Timeline => !matches!(l, Layer::Orbits | Layer::BlackHole | Layer::Constellations | Layer::Belt),
            // Na galáxia a posição é o tiro: a teia de sinergia cruzaria os braços inteiros.
            Mode::Galaxy => !matches!(l, Layer::Orbits | Layer::BlackHole | Layer::Constellations | Layer::Belt | Layer::Synergy),
            Mode::Elements => l != Layer::Constellations,
            Mode::Synergy => true,
        }
    }
    fn select(&mut self, id: Option<u32>, now: f64) {
        if self.sel != id {
            self.sel = id;
            self.ripple = id.map(|x| (x, now));
            self.weapon = None;
        }
    }
    /// O arranjo da tela é a Galáxia? (vale só no Céu; nos outros arranjos a escolha espera)
    fn in_galaxy(&self) -> bool {
        self.galaxy && self.mode == Mode::Synergy
    }
    /// Zoom da câmera do arranjo de agora (o alvo).
    fn cam_zoom(&self) -> f32 {
        if self.in_galaxy() { self.fib.zoom_target() } else { self.zoom_t }
    }
    /// Enquadra o céu: o zoom e o centro saem das estrelas visíveis (no próximo quadro, que
    /// sabe onde elas estão).
    fn fit(&mut self) {
        if self.in_galaxy() {
            self.fib.settle();
            return;
        }
        self.fit_req = true;
        self.follow = None;
        self.fling = Vec2::ZERO;
    }
    /// Abre a máquina do tempo em hoje, ou fecha (o céu volta para hoje).
    fn toggle_chrono(&mut self) {
        // A régua é das constelações: na Galáxia, abre lá.
        self.galaxy &= self.mode != Mode::Synergy || self.chrono.is_some();
        self.chrono = match self.chrono {
            Some(_) => None,
            None => Some(chrono::Chrono { t: crate::views::convene::now_unix() as f64, playing: false }),
        };
    }
    fn zoom_by(&mut self, f: f32) {
        if self.in_galaxy() {
            self.fib.zoom_at(f, None);
            return;
        }
        let z1 = (self.zoom_t * f).clamp(0.5, system::MAX_ZOOM);
        self.pan_t *= z1 / self.zoom_t;
        self.zoom_t = z1;
    }
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

/// Posições de uma estrela nos três arranjos (0–1 no quadro).
struct Star<'a> {
    r: &'a Resonator,
    tl: Pos2,
    syn: Pos2,
    el: Pos2,
    /// Arranjo Convocações (galáxia).
    gx: Pos2,
    size: f32,
    color: Color32,
    /// Atraso próprio (voo entre arranjos).
    delay: f32,
}

fn show_empty_sky(ui: &mut egui::Ui, cx: &mut Ctx, now: f64) {
    egui::Frame::new().inner_margin(48).show(ui, |ui| {
        theme::panel_frame().inner_margin(S5 as i8).show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.spacing_mut().item_spacing.y = S2;

            let pulse = if cx.sync.running && !theme::reduced(ui.ctx()) {
                ui.ctx().request_repaint();
                0.55 + 0.45 * ((now as f32 * 3.0).sin() * 0.5 + 0.5)
            } else {
                0.45
            };
            let (mark_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            crate::icon::paint(ui, mark_rect, theme::with_alpha(Color32::WHITE, pulse));

            if cx.sync.running {
                ui.ctx().request_repaint();
                ui.label(theme::title("Sincronizando biblioteca", FS_PANEL_TITLE));
                match cx.sync.stage {
                    Some(tethys_sync::Stage::Assets) if cx.sync.total > 0 => {
                        let s = cx.sync;
                        ui.label(RichText::new("Baixando imagens e ícones para a pasta local…").color(MUTED));
                        let frac = s.done as f32 / s.total as f32;
                        ui.add(egui::ProgressBar::new(frac).desired_height(4.0).fill(SKY));
                        let mut line = format!("{} de {} assets · {} baixados · {} reaproveitados", s.done, s.total, s.downloaded, s.reused);
                        if s.failed > 0 {
                            line.push_str(&format!(" · {} falhas", s.failed));
                        }
                        ui.label(RichText::new(line).monospace().size(FS_LABEL).color(TEXT));
                    }
                    Some(tethys_sync::Stage::Writing) => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0).color(STAR));
                            ui.label(RichText::new("Gravando índice e imagens em tethys.db…").color(MUTED));
                        });
                    }
                    _ => {
                        let msg = if cx.sync.fetched_files > 0 {
                            format!(
                                "Consultando {} · {} documentos recebidos…",
                                cx.sync.source.as_deref().unwrap_or("fontes"),
                                cx.sync.fetched_files
                            )
                        } else {
                            "Conectando às fontes de dados…".to_string()
                        };
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0).color(STAR));
                            ui.label(RichText::new(msg).color(MUTED));
                        });
                    }
                }
            } else if let Some(err) = cx.sync.last_error.as_deref().or(cx.store.error.as_deref()) {
                ui.label(theme::title("Não foi possível sincronizar", FS_PANEL_TITLE));
                ui.label(RichText::new(err).color(LAMENT).size(FS_CONTROL));
                let hint = if cfg!(target_arch = "wasm32") { "Verifique a conexão de rede e tente de novo." } else { "Verifique a conexão de rede ou altere a pasta em Fontes de dados." };
                ui.label(RichText::new(hint).color(MUTED).size(FS_LABEL));
            } else {
                ui.label(theme::title("Céu vazio", FS_PANEL_TITLE));
                ui.label(RichText::new("Baixe os dados e assets das fontes para preencher o arquivo local.").color(MUTED));
            }

            ui.add_space(S1);
            let rule = ui.available_rect_before_wrap();
            ui.painter().hline(rule.x_range(), rule.top(), Stroke::new(1.0, LINE));
            ui.add_space(S1);
            let place = if cfg!(target_arch = "wasm32") { "Guardado neste navegador".to_string() } else { format!("Pasta: {}", cx.store.data_dir.display()) };
            ui.label(RichText::new(place).monospace().size(FS_LABEL).color(FAINT));

            ui.add_space(S1);
            ui.horizontal(|ui| {
                if !cx.sync.running && pill(ui, &with_icon(theme::icon::REFRESH, "Sincronizar agora"), Btn::Primary, true).clicked() {
                    cx.actions.push(Action::Sync { force_assets: false });
                }
                if pill(ui, "Fontes de dados", Btn::Ghost, true).clicked() {
                    cx.actions.push(Action::Go(View::Sources));
                }
                if !cfg!(target_arch = "wasm32") && pill(ui, "Abrir pasta", Btn::Ghost, true).clicked() {
                    cx.actions.push(Action::OpenFolder(cx.store.data_dir.clone()));
                }
            });
        });
    });
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SkyState) {
    let now = ui.input(|i| i.time);
    // Preferências salvas: lidas uma vez; gravadas quando mudam (fim de `show`).
    // Ficam no conta.db (veja `user.rs`); a primeira leitura traz as antigas da memória da UI.
    crate::user::init(ui.ctx(), &cx.store.data_dir);
    if !st.prefs_loaded {
        st.prefs_loaded = true;
        if let Some(p) = crate::user::get_or_migrate::<SkyPrefs>(ui.ctx(), PREFS_KEY, egui::Id::unique(PREFS_KEY)) {
            st.apply(p);
        }
    }
    let before = st.prefs();
    // Os caches do céu leem `cx.entered`; aqui ele vira o carimbo do céu (`data_stamp`), que só
    // avança quando a volta de uma ficha termina. O valor real volta no fim.
    let real = cx.entered;
    show_inner(ui, cx, st, now);
    cx.entered = real;
    let after = st.prefs();
    if after != before {
        crate::user::set(ui.ctx(), PREFS_KEY, &after);
    }
}

fn show_inner(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SkyState, now: f64) {
    // Pulso de entrada inteligente: toca na primeira entrada da sessão e ao voltar depois de 45 s
    // fora; voltas rápidas (abrir uma ficha e voltar) entram direto. Pode ser desligado.
    let pulse_on = pulse_enabled(ui.ctx());
    // Entrada = a navegação abriu o céu (minimizar/restaurar a janela não conta).
    if st.entered != cx.entered {
        st.entered = cx.entered;
        let away = now - st.last_t;
        st.enter_t = if pulse_on && (!st.pulsed || away > 45.0) { now } else { -100.0 };
        st.pulsed = true;
        // Voltando de uma ficha (aberta pela convocação, pela lista, por voltar ou pelo menu): o
        // caminho inverso, no lugar do pulso. Vale toda vez, não só depois de uma convocação.
        let from = st.opened.take().or(cx.came_from);
        if from.is_none() {
            st.pre_cam = None;
        }
        if let Some(id) = from {
            // A ficha de onde se volta fica selecionada (em foco no céu).
            st.sel = Some(id);
            if !theme::reduced(ui.ctx()) {
                st.ret = Some((id, now, false));
                st.enter_t = -100.0;
            }
        }
    }
    st.last_t = now;
    // Carimbo dos caches: o da entrada, menos durante a volta de uma ficha (aí fica o anterior,
    // e o céu se refaz uma vez no fim da animação). Sem carimbo anterior, nada a reaproveitar.
    if st.ret.is_none() || st.data_stamp < 0.0 {
        st.data_stamp = st.entered;
    }
    cx.entered = st.data_stamp;
    // Qualquer gesto no céu durante o pulso termina o pulso (nada espera a animação).
    if now - st.enter_t < 1.7 && ui.input(|i| i.pointer.any_pressed() || i.smooth_scroll_delta.y != 0.0 || !i.keys_down.is_empty()) {
        st.enter_t = -100.0;
    }
    let Some(lib) = cx.store.library.clone() else {
        show_empty_sky(ui, cx, now);
        return;
    };
    if st.graph.is_none() {
        st.graph = Some(Arc::new(build_synergy(cx.store, &lib)));
    }
    // Pedidos da barra lateral.
    let cmd_id = egui::Id::unique(CMD_ID);
    if let Some(cmd) = ui.ctx().data_mut(|d| {
        let c = d.get_temp::<SkyCmd>(cmd_id);
        d.remove::<SkyCmd>(cmd_id);
        c
    }) {
        match cmd {
            SkyCmd::Toggle(i) if i < N_LAYERS && st.available(Layer::ALL[i]) => st.layers[i] = !st.layers[i],
            SkyCmd::PanTo(u) => st.pan_to = Some(u),
            SkyCmd::Fit => st.fit(),
            SkyCmd::Focus(id) => {
                st.select(Some(id), now);
                st.fly = Some(id);
            }
            _ => {}
        }
    }
    link::sync(st, now);
    let reduced = theme::reduced(ui.ctx());
    // Ao entrar no céu o relógio do "parado" recomeça (o cinema não liga logo ao voltar).
    if st.entered != st.last_entered {
        st.idle_t = now;
    }
    cinema::update(ui, st, now, reduced);
    let area = ui.max_rect();
    ui.allocate_rect(area, Sense::hover());

    // Entrou na tela: os atalhos do rodapé aparecem por uns segundos; na primeira vez na sessão,
    // o céu também se enquadra (depois, a câmera fica onde você deixou).
    if st.entered != st.last_entered {
        if st.last_entered < 0.0 {
            st.fit_req = true;
        }
        st.last_entered = st.entered;
        st.hints_t0 = ui.input(|i| i.time);
    }
    // Atalhos (fora de campos de texto).
    // Com um minijogo aberto, as teclas são dele (1–4, Enter, R, Esc).
    let typing = ui.memory(|m| m.focused().is_some()) || st.game.is_some();
    if !typing {
        ui.input(|i| {
            if !i.modifiers.command {
                if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    st.zoom_by(1.4);
                }
                if i.key_pressed(egui::Key::Minus) {
                    st.zoom_by(1.0 / 1.4);
                }
                if i.key_pressed(egui::Key::Num0) || i.key_pressed(egui::Key::F) {
                    st.fit();
                }
                if i.key_pressed(egui::Key::I) {
                    st.inspector = !st.inspector;
                }
                if i.key_pressed(egui::Key::C) && st.cinema.is_none() {
                    cinema::start(st, i.time, false);
                }
                if i.key_pressed(egui::Key::A) {
                    match (st.astro.as_ref().is_some_and(astrolabe::active), st.sel) {
                        (true, _) => astrolabe::close(st, i.time),
                        (false, Some(id)) if !astrolabe::open(st, id, i.time) => {
                            st.feats.toast = Some(("Sem parceiros nos guias para montar o astrolábio".into(), i.time));
                        }
                        _ => {}
                    }
                }
                if i.key_pressed(egui::Key::Questionmark) {
                    st.hints_pin = !st.hints_pin;
                }
                if i.key_pressed(egui::Key::H) {
                    st.hud_min = !st.hud_min;
                }
                if i.key_pressed(egui::Key::L) {
                    st.layers_open = !st.layers_open;
                    st.hud_min = false;
                }
                if i.key_pressed(egui::Key::M) {
                    st.insp_min = !st.insp_min;
                }
                if i.key_pressed(egui::Key::P) {
                    st.toggle_chrono();
                }
                // Constelações ↔ Galáxia; de outro arranjo, vai para o Céu já na Galáxia.
                if i.key_pressed(egui::Key::O) && st.warp.is_none() {
                    st.galaxy = !st.in_galaxy();
                    st.switch_mode(Mode::Synergy, i.time);
                }
                for (k, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].into_iter().enumerate() {
                    if i.key_pressed(key) {
                        st.switch_mode(Mode::ALL[k], i.time);
                    }
                }
            }
        });
    }
    if st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if st.astro.as_ref().is_some_and(astrolabe::active) {
            astrolabe::close(st, now);
        } else if st.split.is_some_and(|s| s.closing.is_none()) {
            if let Some(s) = st.split.as_mut() {
                split::close(s, now);
            }
        } else if st.chrono.is_some() {
            st.chrono = None;
        } else if st.tour.is_some() {
            st.tour = None;
        } else if st.sys.pick.is_some() {
            st.sys.pick = None;
        } else if st.sys.w > 0.0 && st.in_galaxy() {
            st.fib.zoom_to(fib::FOCUS_ZOOM);
        } else if st.sys.w > 0.0 {
            // Fora do sistema: a câmera volta exatamente para onde estava antes do mergulho.
            let (z, pan) = st.sys.back.unwrap_or((system::ENTER * 0.6, st.pan_t * 0.6 / st.zoom_t.max(1.0)));
            st.zoom_t = z;
            st.pan_t = pan;
            st.follow = None;
            st.fling = Vec2::ZERO;
        } else if st.feats.picking.is_some() {
            st.feats.picking = None;
        } else if st.feats.compare.is_some() {
            st.feats.compare = None;
        } else if st.feats.well_open {
            st.feats.well_open = false;
        } else if st.layers_open {
            st.layers_open = false;
        } else if !st.query.is_empty() {
            st.query.clear();
        } else if st.weapon.is_some() {
            st.weapon = None;
        } else if st.route.is_some() {
            st.route = None;
        } else if st.sel.is_none() && st.in_galaxy() {
            st.fib.settle();
        } else if st.sel.is_none() && st.depth.tilt_t > 0.0 {
            st.depth.tilt_t = 0.0;
        } else {
            st.select(None, now);
        }
    }

    // Pergunte ao céu: "quem combina com Lucy e eu tenho" responde com as estrelas e uma frase.
    let asked = feats::ask(cx.store, &lib, &feats::data(ui.ctx(), cx, &lib), &st.query);
    let matches = match &asked {
        Some((ids, _)) => ids.clone(),
        None => search(&lib, &st.query, st.graph.as_deref()),
    };
    st.feats.answer = asked.map(|a| a.1);

    // Inspetor: flutua por cima do céu, à direita; o quadro das estrelas abre espaço para ele.
    // Recolhido, vira um mini-card no alto e devolve a largura ao céu.
    let wide = area.width() >= 900.0;
    let dur = if reduced { 0.0 } else { 0.32 };
    let pk_raw = ui.ctx().animate_bool_with_time(ui.make_persistent_id("sky_insp"), st.inspector && wide, dur);
    let pk = ease_out(pk_raw);
    let mn_raw = ui.ctx().animate_bool_with_time(ui.make_persistent_id("sky_insp_min"), st.insp_min, dur);
    let mn = crate::motion::ease_in_out(mn_raw);
    let hk_raw = ui.ctx().animate_bool_with_time(ui.make_persistent_id("sky_hud_min"), !st.hud_min, if reduced { 0.0 } else { 0.28 });
    if (pk_raw > 0.0 && pk_raw < 1.0) || (mn_raw > 0.0 && mn_raw < 1.0) || (hk_raw > 0.0 && hk_raw < 1.0) {
        ui.ctx().request_repaint();
    }
    let insp_w = 332.0;
    let reserve = (insp_w + 16.0) * pk * (1.0 - mn);
    // Observatório flutuante (canto de baixo à esquerda): as estrelas abrem espaço para ele.
    let obs = ui.ctx().data(|d| d.get_temp::<Rect>(egui::Id::unique(crate::sidebar::OBS_RECT))).filter(|r| area.intersects(*r));
    // Celular: não há largura para abrir espaço ao Observatório; o céu usa a tela toda e as
    // estrelas passam por baixo dele.
    let compact = theme::compact(ui.ctx());
    let left = if compact { area.left() + 20.0 } else { obs.map(|r| r.right() + 32.0).unwrap_or(area.left() + 56.0).max(area.left() + 56.0) };
    let top = area.top() + egui::lerp(76.0..=128.0, ease_out(hk_raw));
    let (rm, bm) = if compact { (20.0, 140.0) } else { (64.0 + reserve, 64.0) };
    let mut plot = Rect::from_min_max(pos2(left, top), pos2(area.right() - rm, area.bottom() - bm));
    if plot.width() < 120.0 || plot.height() < 120.0 {
        plot = area.shrink(16.0);
    }

    let (focus, why) = crate::perf::span("céu · canvas (total)", || fib_view::frame(ui, cx, &lib, st, area, plot, &matches));

    st.blocked.clear();
    st.blocked.extend(obs);
    // Cartão do céu: sem controles por cima, só o título; a captura deixa o Observatório de fora.
    let fd = feats::data(ui.ctx(), cx, &lib);
    let hist = meta::history(ui.ctx(), cx, &lib);
    let tl = chrono::line(ui.ctx(), cx, &lib, &fd, &hist);
    // Com a máquina do tempo aberta, os painéis também contam a data escolhida.
    let fd = match st.chrono {
        Some(c) => chrono::apply(&fd, &tl, c.t as i64),
        None => fd,
    };
    let shot = Rect::from_min_max(pos2(obs.map_or(area.left(), |r| r.right() + 8.0), area.top()), area.max);
    if feats::poster(ui, st, &fd, shot, super::teams::saved(ui.ctx()).len()) {
        return;
    }
    // Cinema: nada de controles; só o céu, as barras e o título.
    if st.cinema.is_some() {
        cinema::overlay(ui, &lib, st, now);
        return;
    }
    let mut laps = crate::perf::Laps::start();
    let feat_rects = feats::panels(ui, cx, &lib, st, &fd, area, if pk * (1.0 - mn) > 0.0 { reserve } else { 0.0 });
    st.blocked.extend(feat_rects);
    let chrono_rect = chrono::panel(ui, st, &lib, &tl, area);
    st.blocked.extend(chrono_rect);
    laps.lap("painéis (feats, tempo)");
    hud(ui, cx, &lib, st, area, &matches, ease_out(hk_raw));
    laps.lap("hud");
    zoom_controls(ui, st, area, if pk * (1.0 - mn) > 0.0 { reserve } else { 0.0 });
    if st.astro.is_some() {
        let r = astrolabe::controls(ui, cx, &lib, st, now);
        st.blocked.extend(r);
    }
    if pk > 0.001 {
        let full_h = area.height() - 70.0 - 16.0;
        let h = egui::lerp(full_h..=MINI_H, mn);
        let r = Rect::from_min_size(pos2(area.right() - 16.0 - insp_w + (1.0 - pk) * (insp_w + 24.0), area.top() + 70.0), vec2(insp_w, h));
        st.blocked.push(r);
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.multiply_opacity(pk);
            ui.set_clip_rect(ui.clip_rect().intersect(r.expand(2.0)));
            if mn > 0.5 {
                mini_inspector(ui, cx, &lib, st, focus, why, r);
            } else {
                inspector(ui, cx, &lib, st, focus, why);
            }
        });
    }
    tour_panel(ui, &lib, st, plot, now);
    // Sugestões da busca por último: ficam por cima do painel (desenho e cliques).
    if st.sugg_open {
        if let Some(anchor) = ui.ctx().data(|d| d.get_temp::<Rect>(egui::Id::unique("sky_search_rect"))) {
            search_dropdown(ui, cx, &lib, st, &matches, anchor, now);
        }
    } else if let (Some(ans), Some(anchor)) = (&st.feats.answer, ui.ctx().data(|d| d.get_temp::<Rect>(egui::Id::unique("sky_search_rect")))) {
        // Resposta da pergunta com a busca fechada: um cartão embaixo dela, texto inteiro.
        let g = ui.painter().layout(ans.clone(), FontId::proportional(FS_LABEL), SYN, anchor.width() - 24.0);
        let r = Rect::from_min_size(pos2(anchor.left(), anchor.bottom() + 6.0), vec2(anchor.width(), g.size().y + 14.0));
        st.blocked.push(r);
        ui.painter().rect(r, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.92), Stroke::new(1.0, with_alpha(SYN, 0.35)), egui::StrokeKind::Inside);
        ui.painter().galley(r.min + vec2(12.0, 7.0), g, SYN);
    }
    games::show(ui, cx, &lib, st, area, ui.input(|i| i.time));
}

/// Quanto tempo o passeio fica em cada constelação (s).
const TOUR_STEP: f64 = 6.0;

/// Vai para a parada `k` do passeio: foca a estrela-guia e a câmera voa até ela (o emblema se
/// desenha ao entrar em foco).
fn tour_go(st: &mut SkyState, k: usize, now: f64) {
    let Some(graph) = st.graph.clone() else { return };
    let n = graph.groups.len();
    if n == 0 {
        st.tour = None;
        return;
    }
    let k = k % n;
    let hub = graph.groups[k].0;
    // O passeio é pelas constelações: da Galáxia, volta para elas.
    st.galaxy = false;
    st.tour = Some((k, now));
    st.select(Some(hub), now);
    st.fly = Some(hub);
}

/// Passeio guiado pelas constelações, da maior para a menor, como num planetário: cartão
/// embaixo com a região, a guia e os membros, barra do tempo da parada e ◀ ▶ ✕. Para com Esc
/// ou quando outra estrela entra em foco.
fn tour_panel(ui: &mut egui::Ui, lib: &Library, st: &mut SkyState, plot: Rect, now: f64) {
    let Some((k, t0)) = st.tour else { return };
    let Some(graph) = st.graph.clone() else {
        st.tour = None;
        return;
    };
    let n = graph.groups.len();
    let Some((hub, members, name)) = graph.groups.get(k) else {
        st.tour = None;
        return;
    };
    if st.sel.is_some_and(|s| s != *hub) || st.sel.is_none() {
        st.tour = None;
        return;
    }
    if now - t0 >= TOUR_STEP {
        tour_go(st, k + 1, now);
        return;
    }
    ui.ctx().request_repaint();
    let col = CONSTELLATION[k % CONSTELLATION.len()];
    let a = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_tour_a"), true, 0.25);
    let r = Rect::from_center_size(pos2(plot.center().x, plot.bottom() - 46.0), vec2(440.0, 84.0));
    st.blocked.push(r);
    let p = ui.painter().clone();
    p.add(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: with_alpha(Color32::BLACK, 0.45 * a) }.as_shape(r, 14.0));
    p.rect(r, 14.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94 * a), Stroke::new(1.0, with_alpha(col, 0.45 * a)), egui::StrokeKind::Inside);
    let x = r.left() + 18.0;
    p.text(pos2(x, r.top() + 14.0), Align2::LEFT_CENTER, format!("PASSEIO · {}/{}", k + 1, n), FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, a));
    let title = p.text(pos2(x, r.top() + 34.0), Align2::LEFT_CENTER, name, FontId::new(FS_PANEL_TITLE, theme::strong()), with_alpha(mix(col, STAR, 0.35), a));
    let guide = lib.resonator(*hub).map(|r| loc(&r.name)).unwrap_or("—");
    p.text(pos2(title.right() + 10.0, r.top() + 35.0), Align2::LEFT_CENTER, format!("{} · ✦ {guide}", plural(members.len(), "estrela", "estrelas")), FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, a));
    let names: Vec<&str> = members.iter().filter(|m| *m != hub).filter_map(|m| lib.resonator(*m)).map(|r| loc(&r.name)).collect();
    let more = names.len().saturating_sub(6);
    let list = format!("{}{}", names.iter().take(6).copied().collect::<Vec<_>>().join(" · "), if more > 0 { format!(" · +{more}") } else { String::new() });
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping { max_width: r.width() - 130.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') },
        ..egui::text::LayoutJob::simple_singleline(list, FontId::proportional(FS_LABEL - 1.0), with_alpha(TEXT, 0.85 * a))
    };
    p.galley(pos2(x, r.top() + 50.0), p.layout_job(job), TEXT);
    // Tempo da parada.
    let prog = ((now - t0) / TOUR_STEP).clamp(0.0, 1.0) as f32;
    let bar = Rect::from_min_size(pos2(r.left() + 14.0, r.bottom() - 7.0), vec2(r.width() - 28.0, 2.0));
    p.rect_filled(bar, 1.0, with_alpha(LINE, a));
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * prog, 2.0)), 1.0, with_alpha(col, 0.9 * a));
    // ◀ ▶ ✕ à direita.
    // Setas do teclado = ◀ ▶. Só não valem com um campo de texto em edição (a busca usa as setas
    // para o cursor); um botão em foco, como o ✦ recém-clicado, não bloqueia.
    let mut act: Option<i32> = if !ui.ctx().text_edit_focused() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                Some(-1)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                Some(1)
            } else {
                None
            }
        })
    } else {
        None
    };
    for (j, (glyph, tip, key, code)) in [(theme::icon::CHEVRON_LEFT, "Anterior", "←", -1), (theme::icon::CHEVRON_RIGHT, "Próxima", "→", 1), (theme::icon::X, "Parar o passeio", "Esc", 0)].into_iter().enumerate() {
        let b = Rect::from_center_size(pos2(r.right() - 90.0 + j as f32 * 32.0, r.center().y - 4.0), Vec2::splat(28.0));
        let resp = ui.interact(b, egui::Id::unique(("sky_tour_btn", j)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        p.circle_filled(b.center(), 13.0, with_alpha(STAR, (0.05 + 0.10 * hov) * a));
        theme::paint_icon(&p, b.center(), glyph, 14.0, with_alpha(mix(MUTED, STAR, hov), a));
        if action_tip(resp, tip, Some(key)).clicked() {
            act = Some(code);
        }
    }
    match act {
        Some(0) => st.tour = None,
        Some(d) => tour_go(st, (k as i32 + d).rem_euclid(n as i32) as usize, now),
        None => {}
    }
}

/// Altura do painel da direita recolhido.
const MINI_H: f32 = 76.0;

/// Busca do céu. Aceita nome (começo do nome, começo de uma palavra, depois qualquer trecho),
/// elemento ("fusão", "aero") e raridade ("5★", "4"). Ordem: nome antes de elemento/raridade.
/// Constelação cujo nome começa com a busca (3+ letras, sem acento): "rinas" → Rinascita.
fn region_query(graph: &Synergy, query: &str) -> Option<usize> {
    let q = fold(query.trim());
    if q.chars().count() < 3 {
        return None;
    }
    graph.groups.iter().position(|(_, _, name)| fold(name).starts_with(&q) || fold(name).split([' ', '-']).any(|w| w.starts_with(&q)))
}

fn search(lib: &Library, query: &str, graph: Option<&Synergy>) -> Vec<u32> {
    let q = fold(query.trim());
    if q.is_empty() {
        return vec![];
    }
    // Nome de uma constelação: os membros dela, a estrela-guia primeiro (Enter voa até ela e o
    // emblema se desenha), depois quem bater pelo nome.
    if let Some(g) = graph.and_then(|gr| region_query(gr, query).map(|g| (gr, g))) {
        let (gr, g) = g;
        let mut out: Vec<u32> = gr.groups[g].1.clone();
        for id in search(lib, query, None) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        return out;
    }
    let rarity: Option<u8> = match q.trim_end_matches(['★', '*', 'e', ' ']) {
        "5" => Some(5),
        "4" => Some(4),
        _ => None,
    };
    let mut scored: Vec<(u8, String, u32)> = vec![];
    for r in &lib.resonators {
        let name = fold(loc(&r.name));
        let el = element(lib, r.element_id).map(|e| fold(loc(&e.name))).unwrap_or_default();
        let s = if name.starts_with(&q) {
            0
        } else if name.split([' ', '-']).any(|w| w.starts_with(&q)) {
            1
        } else if name.contains(&q) {
            2
        } else if !el.is_empty() && el.starts_with(&q) {
            3
        } else if rarity == Some(r.rarity) {
            4
        } else {
            continue;
        };
        scored.push((s, name, r.id));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|x| x.2).collect()
}

/// Painel da direita recolhido: retrato, nome, elemento e "Abrir ficha"; a seta expande.
fn mini_inspector(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, focus: Option<u32>, why: &'static str, r: Rect) {
    let now = ui.input(|i| i.time);
    let p = ui.painter().clone();
    p.rect(r, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.9), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    // Expandir (à direita).
    let er = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), Vec2::splat(28.0));
    let eresp = ui.interact(er, egui::Id::unique("sky_insp_expand"), Sense::click());
    let eh = ui.ctx().animate_bool_with_time(eresp.id, eresp.hovered(), crate::motion::QUICK);
    p.rect_filled(er, 8.0, with_alpha(STAR, 0.04 + 0.08 * eh));
    theme::icon_rotated(&p, er.center(), theme::icon::CHEVRON_DOWN, 15.0, mix(MUTED, STAR, eh), 0.0);
    if super::action_tip(eresp, "Expandir o painel", Some("M")).clicked() {
        st.insp_min = false;
    }
    let Some(res) = focus.and_then(|id| lib.resonator(id)) else {
        // Sem foco: um ponto de partida em vez de um aviso vazio — a temporada (a região do
        // Resonator mais novo). Clique voa até ele.
        let season = st.graph.as_ref().and_then(|g| g.season.map(|(sg, sid)| (g.groups.get(sg).map(|x| x.2.clone()).unwrap_or_default(), sid)));
        let Some((reg, sr)) = season.and_then(|(reg, sid)| lib.resonator(sid).map(|x| (reg, x))) else {
            p.text(pos2(r.left() + 16.0, r.center().y - 8.0), Align2::LEFT_CENTER, "Nenhuma estrela em foco", FontId::proportional(FS_LABEL + 1.0), MUTED);
            p.text(pos2(r.left() + 16.0, r.center().y + 9.0), Align2::LEFT_CENTER, "Passe o mouse ou clique numa estrela", FontId::proportional(FS_LABEL - 1.0), FAINT);
            return;
        };
        let col = element_color(&element_key(lib, sr));
        let hit = Rect::from_min_max(r.min, pos2(er.left() - 6.0, r.bottom()));
        let resp = ui.interact(hit, egui::Id::unique("sky_mini_season"), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let ar = Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), Vec2::splat(38.0));
        radial(&p, ar.center(), Vec2::splat(60.0), with_alpha(col, 0.12 + 0.08 * hov));
        avatar(ui, cx.store, ar, sr.icon.as_deref(), col);
        let tx = ar.right() + 12.0;
        let maxw = hit.right() - 8.0 - tx;
        super::text_elided(&p, pos2(tx, r.center().y - 17.0), &format!("TEMPORADA · {}", reg.to_uppercase()), FontId::proportional(FS_LABEL - 1.0), mix(FAINT, col, 0.4), maxw);
        super::text_elided(&p, pos2(tx, r.center().y - 1.0), &format!("{} · o mais novo", loc(&sr.name)), FontId::new(FS_LABEL + 1.0, theme::strong()), mix(TEXT, STAR, hov), maxw);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::action_tip(resp, "Nenhuma estrela em foco. Clique para ir até a temporada", None).clicked() {
            send(ui.ctx(), SkyCmd::Focus(sr.id));
        }
        return;
    };
    let col = element_color(&element_key(lib, res));
    let ar = Rect::from_center_size(pos2(r.left() + 38.0, r.center().y), Vec2::splat(46.0));
    radial(&p, ar.center(), Vec2::splat(70.0), with_alpha(col, 0.18));
    avatar(ui, cx.store, ar, res.icon.as_deref(), col);
    // Botão "Abrir ficha" compacto (mesma animação do duplo clique).
    let br = Rect::from_min_size(pos2(er.left() - 8.0 - 86.0, r.center().y - 15.0), vec2(86.0, 30.0));
    let bresp = ui.interact(br, egui::Id::unique("sky_mini_open"), Sense::click());
    let bh = ui.ctx().animate_bool_with_time(bresp.id, bresp.hovered(), crate::motion::QUICK);
    p.rect_filled(br, 8.0, mix(with_alpha(STAR, 0.92), STAR, bh));
    p.text(br.center(), Align2::CENTER_CENTER, "Abrir ficha", FontId::new(FS_LABEL, theme::strong()), ON_SKY);
    let tx = ar.right() + 12.0;
    let maxw = br.left() - 8.0 - tx;
    super::text_elided(&p, pos2(tx, r.center().y - 17.0), loc(&res.name), FontId::new(FS_CONTROL, theme::strong()), STAR, maxw);
    let el = element(lib, res.element_id).map(|e| loc(&e.name)).unwrap_or("—");
    super::text_elided(&p, pos2(tx, r.center().y + 2.0), &format!("{el} · {}", why), FontId::proportional(FS_LABEL - 1.0), mix(MUTED, col, 0.5), maxw);
    if bresp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if super::action_tip(bresp, &format!("Abrir a ficha de {}", loc(&res.name)), Some("duplo clique na estrela")).clicked() {
        open_sheet(st, cx, res.id, now, theme::reduced(ui.ctx()));
    }
}

/// Abre a ficha com a animação de convocação (ou direto, com movimento reduzido).
fn open_sheet(st: &mut SkyState, cx: &mut Ctx, id: u32, now: f64, reduced: bool) {
    if reduced {
        cx.actions.push(Action::Go(View::Resonator(id)));
    } else if st.warp.is_none() {
        st.select(Some(id), now);
        st.pre_cam = Some((st.zoom_t, st.pan_t));
        st.warp = Some((id, now));
    }
}
