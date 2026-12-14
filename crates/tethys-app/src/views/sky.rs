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

mod astrolabe;
mod chrono;
pub mod cinema;
mod depth;
pub mod handoff;
mod feats;
mod galaxy;
mod games;
mod gravity;
pub mod link;
mod meta;
mod split;
mod system;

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
    /// Buraco negro: quem não tem laço nos guias orbita o disco; arraste estrelas até ele para
    /// escondê-las, clique no disco para resgatar.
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
}

pub const N_LAYERS: usize = 16;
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
    pub const ALL: [Layer; N_LAYERS] = [Layer::Synergy, Layer::Constellations, Layer::Ambience, Layer::BlackHole, Layer::Orbits, Layer::Meteors, Layer::Horizon, Layer::Fog, Layer::Belt, Layer::Trend, Layer::Team, Layer::Calls, Layer::Weapons, Layer::Farm, Layer::Favorites, Layer::Mine];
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
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Layer::Synergy => "Teia de sinergia: quem aparece junto nos mesmos guias (cosseno: guias juntos ÷ √(guias de cada um)). Liga as linhas de fundo, o tamanho por centralidade (PageRank, ◆) e os mais ligados. Desligue tudo para um céu limpo, só com as constelações.",
            Layer::Constellations => "Facções do jogo (a Afiliação do perfil oficial) como constelações: cada uma na sua região, traço curto entre vizinhas (árvore mínima), névoa e o nome da facção. ✦ = as 3 maiores. Com uma estrela em foco e a Equipe ligada, surgem as Constelações do Sentinela: o Time 1 e o Time 2 dela, unindo as facções de onde vêm. Clique no nome para voar até lá.",
            Layer::Ambience => "Via Láctea ao fundo, estrelas cintilando e, de tempos em tempos, uma estrela cadente que cai em alguém de verdade.",
            Layer::BlackHole => "Quem não tem laço nenhum nos guias (ninguém leva para o time) orbita o disco do buraco negro. Arraste uma estrela até ele para escondê-la; clique numa estrela do disco para resgatá-la. Segure B para uma lente gravitacional no cursor. Em Elementos ele vai para o centro e os aglomerados orbitam em volta dele.",
            Layer::Orbits => "Tudo gira devagar em volta da singularidade central. No Céu, cada constelação gira rígida em volta da estrela-guia e orbita o centro; em Elementos, cada aglomerado faz o mesmo. Indisponível na Linha do tempo. Desligue para o céu parado.",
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
        }
    }
    /// Uma linha sobre o que a camada desenha (no menu Camadas; o texto inteiro fica no hover).
    fn short(self) -> &'static str {
        match self {
            Layer::Synergy => "Linhas de quem aparece junto nos guias",
            Layer::Constellations => "Facções do jogo como constelações",
            Layer::Ambience => "Via Láctea, cintilação e estrelas cadentes",
            Layer::BlackHole => "Quem não tem laço orbita o disco",
            Layer::Orbits => "O céu gira em volta da singularidade",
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
    fn hint(self) -> &'static str {
        match self {
            Mode::Synergy => "Cada facção do jogo ocupa uma região do céu (empacotamento de círculos), com quem anda junto nos guias mais perto. Ligue a camada Sinergia para ver a teia por trás. Arraste com o botão direito para inclinar: quem tem mais guias sobe.",
            Mode::Timeline => "Horizontal = ordem na fonte (aproxima o lançamento); vertical = elemento.",
            Mode::Elements => "Um aglomerado por elemento, em espiral do primeiro (centro) ao mais recente (borda). Arraste com o botão direito para inclinar: quem tem mais guias sobe.",
            Mode::Galaxy => "Sua galáxia: um braço por banner, do primeiro tiro (centro) ao mais recente (borda). Cada estrela fica onde você a tirou; quem falta, no halo.",
        }
    }
}

// ---------------------------------------------------------------------------
// Grafo de sinergia
// ---------------------------------------------------------------------------

/// Grafo de sinergia: posições (0–1) do arranjo de forças e as ligações com peso.
pub struct Synergy {
    pos: HashMap<u32, Pos2>,
    /// (a, b, guias em que aparecem juntos, somando os guias de a e de b)
    edges: Vec<(u32, u32, u32)>,
    max_w: u32,
    /// Aglomerado de cada Resonator no arranjo (a facção, ou ele sozinho).
    comm: HashMap<u32, usize>,
    /// Constelações = facções do jogo com 2+ estrelas: (estrela-guia = a mais votada, membros,
    /// nome da facção).
    groups: Vec<(u32, Vec<u32>, String)>,
    /// "região" ou "casa" (mesma ordem de `groups`): de onde veio a constelação.
    kinds: Vec<&'static str>,
    /// Casa (Afiliação) de cada Resonator, quando conhecida.
    house: HashMap<u32, String>,
    /// Por qual caminho do dado a estrela entrou na constelação (ver `sky_groups`).
    why: HashMap<u32, &'static str>,
    /// Traçado de cada constelação (mesma ordem de `groups`): árvore geradora máxima na
    /// associação, (a, b, força 0–1; 0 = sem laço, ligado pelo vizinho mais perto).
    bones: Vec<Vec<(u32, u32, f32)>>,
    /// Centralidade (PageRank no grafo normalizado), 0–1 relativa à maior.
    rank: HashMap<u32, f32>,
    /// Posição no ranking de centralidade (1 = mais central).
    place: HashMap<u32, usize>,
    /// Figura de cada constelação (mesma ordem de `groups`), quando a região tem emblema oficial.
    figures: Vec<Option<Figure>>,
    /// Pontes entre constelações (índices em `groups`, força 0–1): soma da associação dos guias
    /// entre membros de uma e da outra, relativa à maior ponte.
    bridges: Vec<(usize, usize, f32)>,
    /// Temporada: constelação do Resonator mais recente (maior `source_order`) que está numa
    /// constelação, e quem é ele. O fundo do céu ganha a cor dela.
    season: Option<(usize, u32)>,
    /// Altura (0–1) de cada Resonator no céu inclinado: guias com time (ou raridade, sem guias).
    /// A constelação inteira fica na média dos membros.
    height: HashMap<u32, f32>,
    /// A altura veio dos guias (`false` = raridade, sem guias na biblioteca).
    by_guides: bool,
}

/// Constelação desenhada no emblema oficial da região (Encore, `IconForceLogo`): as estrelas
/// ficam em pontos do contorno da silhueta e o emblema aparece fraco por trás, como as figuras de
/// uma carta celeste. Sem emblema no dado, a constelação fica no arranjo de sempre.
pub struct Figure {
    /// Asset do emblema (branco com transparência).
    logo: String,
    /// Onde cada estrela fica no emblema (0–1, y para baixo).
    at: HashMap<u32, Pos2>,
}

/// Emblemas que vêm com o app, para constelações sem emblema no dado sincronizado: (nome da
/// constelação, PNG branco com transparência, quadrado). Imagens fornecidas pelo usuário. O
/// `Figure.logo` delas é `BUNDLED_PREFIX` + nome.
const BUNDLED: &[(&str, &[u8])] = &[
    ("Fractiverso", include_bytes!("../../assets/emblems/fractiverso.png")),
    ("Colaboração", include_bytes!("../../assets/emblems/colaboracao.png")),
    ("Mengzhou", include_bytes!("../../assets/emblems/mengzhou.png")),
];
const BUNDLED_PREFIX: &str = "app:";

fn bundled(name: &str) -> Option<&'static [u8]> {
    BUNDLED.iter().find(|b| b.0.to_lowercase() == name.to_lowercase()).map(|b| b.1)
}

/// Textura do emblema de uma figura: do banco (asset do sync) ou embutido no app (decodificado
/// uma vez e guardado no contexto).
fn figure_texture(ctx: &egui::Context, store: &Store, logo: &str) -> Option<egui::TextureId> {
    let Some(name) = logo.strip_prefix(BUNDLED_PREFIX) else {
        return crate::assets::texture(ctx, &store.asset_uri(logo), Vec2::splat(256.0), crate::assets::Fit::Contain).map(|t| t.id);
    };
    let id = egui::Id::unique(("sky_bundled_emblem", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t.id());
    }
    let img = image::load_from_memory(bundled(name)?).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
    let t = ctx.load_texture(format!("sky_emblem_{name}"), color, egui::TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    Some(tid)
}

/// Constelação para as outras telas agruparem: nome, emblema (quando há) e membros (o guia
/// primeiro).
pub struct Constellation {
    pub name: String,
    pub logo: Option<String>,
    pub members: Vec<u32>,
}

/// As constelações do Céu (regiões e casas), na ordem do Céu (maiores primeiro). Montadas uma vez
/// por biblioteca e guardadas no contexto.
pub fn constellations(ctx: &egui::Context, store: &Store, lib: &Arc<Library>) -> Arc<Vec<Constellation>> {
    let key = Arc::as_ptr(lib) as usize;
    let id = egui::Id::unique("sky_constellations");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<(usize, Arc<Vec<Constellation>>)>(id)) {
        if k == key {
            return v;
        }
    }
    let g = build_synergy(store, lib);
    // O emblema sai direto da região (ou do que vem no app), sem depender da figura do Céu: na
    // web os bytes do emblema não estão à mão para montar a figura, mas a textura carrega.
    let logo_of = |kind: &str, name: &str| {
        let key = name.to_lowercase();
        let synced = lib.regions.iter().filter(|_| kind == "região").find(|r| r.name.values().any(|v| v.to_lowercase() == key)).and_then(|r| r.logo.clone());
        synced.or_else(|| bundled(name).map(|_| format!("{BUNDLED_PREFIX}{name}")))
    };
    let v: Arc<Vec<Constellation>> = Arc::new(
        g.groups
            .iter()
            .zip(&g.kinds)
            .map(|((_, m, name), kind)| Constellation { name: name.clone(), logo: logo_of(kind, name), members: m.clone() })
            .collect(),
    );
    ctx.data_mut(|d| d.insert_temp(id, (key, v.clone())));
    v
}

/// Textura de um emblema de constelação (do sync ou embutido no app).
pub fn emblem_texture(ctx: &egui::Context, store: &Store, logo: &str) -> Option<egui::TextureId> {
    figure_texture(ctx, store, logo)
}

/// Folga extra (unidades do arranjo, antes de normalizar) entre a constelação do centro e as
/// outras.
const CENTER_GAP: f32 = 0.1;

/// Na órbita, duas constelações ficam a pelo menos essa fração da soma dos raios: abaixo de 1,
/// as bordas podem se tocar de leve, sem uma cobrir a outra.
const DISK_TOUCH: f32 = 0.9;

/// Pontes mais fracas que isso (relativas à maior) não aparecem: viraria uma teia.
const BRIDGE_MIN: f32 = 0.2;

/// Quanto o desenho de um emblema ocupa além do raio das suas estrelas, no empacotamento.
const FIG_ROOM: f32 = 1.3;

/// Menor constelação com figura. Com poucas estrelas o contorno não se lê sozinho, mas o emblema
/// ao fundo (encaixado nelas) mostra a forma; duas estrelas já fixam posição, escala e giro.
const FIGURE_MIN: usize = 2;

/// Pinta o emblema de uma figura onde as estrelas estão agora. `at` = (ponto no emblema 0–1,
/// posição na tela) de cada estrela visível. A transformação é a semelhança (translação, escala
/// e rotação) que melhor leva os pontos do emblema às estrelas (Procrustes, mínimos quadrados):
/// o desenho acompanha a órbita, o giro do céu e o zoom sem se deformar.
#[derive(Clone, Copy)]
struct Fit {
    /// Centro dos pontos no emblema (0–1) e na tela.
    bc: Vec2,
    qc: Vec2,
    /// Escala × (cos, sen) do giro: um lado do emblema mede `|(cs, sn)|` pontos na tela.
    cs: f32,
    sn: f32,
}

impl Fit {
    fn map(&self, u: Vec2) -> Pos2 {
        let d = u - self.bc;
        (self.qc + vec2(self.cs * d.x - self.sn * d.y, self.sn * d.x + self.cs * d.y)).to_pos2()
    }
    fn side(&self) -> f32 {
        self.cs.hypot(self.sn)
    }
    /// Giro do emblema na tela (rad).
    fn angle(&self) -> f32 {
        self.sn.atan2(self.cs)
    }
}

/// Semelhança que leva os pontos do emblema às estrelas (ver `paint_figure`).
fn figure_fit(at: &[(Pos2, Pos2)]) -> Option<Fit> {
    if at.len() < 2 {
        return None;
    }
    let k = at.len() as f32;
    let bc = at.iter().fold(Vec2::ZERO, |s, (b, _)| s + b.to_vec2()) / k;
    let qc = at.iter().fold(Vec2::ZERO, |s, (_, q)| s + q.to_vec2()) / k;
    let (mut dot, mut cross, mut norm) = (0.0, 0.0, 0.0);
    for (b, q) in at {
        let (b, q) = (b.to_vec2() - bc, q.to_vec2() - qc);
        dot += b.x * q.x + b.y * q.y;
        cross += b.x * q.y - b.y * q.x;
        norm += b.length_sq();
    }
    if norm < 1e-6 {
        return None;
    }
    let fit = Fit { bc, qc, cs: dot / norm, sn: cross / norm };
    (fit.side() >= 8.0).then_some(fit)
}

/// Pinta o emblema no encaixe `fit`. `sweep` < 1 desenha só a fatia de um giro de ponteiro (a
/// partir do alto, no sentido horário) com a borda de tinta acesa: o emblema "se desenha".
fn paint_figure(ctx: &egui::Context, p: &egui::Painter, logo: &str, tex: Option<egui::TextureId>, fit: Fit, tint: Color32, sweep: f32) {
    if tint.a() == 0 || sweep <= 0.0 {
        return;
    }
    // Sempre a mesma resolução (o emblema tem 256 px): sem troca de faixa no meio do zoom. E entra
    // com um esmaecimento curto quando a textura fica pronta, em vez de surgir de repente.
    let fade = ctx.animate_bool_with_time(egui::Id::unique(("figura", logo)), tex.is_some(), 0.4);
    let Some(tex) = tex else { return };
    let tint = tint.gamma_multiply(fade);
    let mut mesh = egui::Mesh::with_texture(tex);
    let vert = |u: Vec2| egui::epaint::Vertex { pos: fit.map(u), uv: u.to_pos2(), color: tint };
    if sweep >= 1.0 {
        for u in [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)] {
            mesh.vertices.push(vert(u));
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        p.add(egui::Shape::mesh(mesh));
        return;
    }
    // Leque a partir do meio: cada raio vai até a borda do quadrado (os cantos entram inteiros).
    let to_edge = |a: f32| -> Vec2 {
        let d = vec2(a.sin(), -a.cos());
        let t = 0.5 / d.x.abs().max(d.y.abs()).max(1e-4);
        vec2(0.5, 0.5) + d * t
    };
    let steps = 72;
    let end = sweep * TAU;
    mesh.vertices.push(vert(vec2(0.5, 0.5)));
    for k in 0..=steps {
        mesh.vertices.push(vert(to_edge(end * k as f32 / steps as f32)));
    }
    for k in 0..steps as u32 {
        mesh.indices.extend([0, k + 1, k + 2]);
    }
    p.add(egui::Shape::mesh(mesh));
    // Borda de tinta: o raio que avança, aceso e esmaecendo para fora.
    let (c, e) = (fit.map(vec2(0.5, 0.5)), fit.map(to_edge(end)));
    let ink = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 255);
    p.line_segment([c, e], Stroke::new(3.0, with_alpha(ink, 0.12)));
    p.line_segment([c, e], Stroke::new(1.0, with_alpha(ink, 0.55)));
    p.circle_filled(e, 2.2, with_alpha(ink, 0.8));
}

/// Nome da região em arco por cima da figura, letra a letra e espaçado, como nas cartas celestes
/// antigas. Gira junto com o emblema e fica sempre de pé (lê da esquerda para a direita).
/// Devolve as caixas das letras: os rótulos das estrelas desviam delas.
fn paint_arc_name(p: &egui::Painter, fit: Fit, name: &str, col: Color32) -> Vec<Rect> {
    let mut boxes = vec![];
    let side = fit.side();
    if side < 70.0 || col.a() == 0 {
        return boxes;
    }
    let c = fit.map(vec2(0.5, 0.5));
    let r = side * 0.56 + 8.0;
    let font = FontId::new((side * 0.055).clamp(9.0, 13.0), theme::strong());
    let glyphs: Vec<std::sync::Arc<egui::Galley>> = name.to_uppercase().chars().map(|ch| p.layout_no_wrap(ch.to_string(), font.clone(), col)).collect();
    let track = font.size * 0.45;
    let total: f32 = glyphs.iter().map(|g| g.size().x + track).sum::<f32>() - track;
    if total > r * PI * 0.9 {
        return boxes;
    }
    // Topo do emblema na tela: segue o giro, mas o texto vira se ficaria de cabeça para baixo.
    let up = fit.angle() - FRAC_PI_2;
    let flip = up.sin() > 0.35;
    let mid = if flip { up + PI } else { up };
    let dir = if flip { -1.0 } else { 1.0 };
    let mut a = mid - dir * total / 2.0 / r;
    for g in glyphs {
        let w = g.size().x;
        let at = a + dir * w / 2.0 / r;
        let pos = c + vec2(at.cos(), at.sin()) * r;
        let rot = at + dir * FRAC_PI_2;
        let off = vec2(-w / 2.0, -g.size().y / 2.0);
        let (s, co) = rot.sin_cos();
        let corner = pos + vec2(off.x * co - off.y * s, off.x * s + off.y * co);
        boxes.push(Rect::from_center_size(pos, Vec2::splat(g.size().x.max(g.size().y))).expand(2.0));
        p.add(egui::epaint::TextShape::new(corner, g, col).with_angle(rot));
        a += dir * (w + track) / r;
    }
    boxes
}

/// `n` pontos do contorno da silhueta de um emblema (alfa), bem espalhados, e o centro de massa
/// do desenho, tudo em 0–1. Os traços finos são engrossados 1 px antes, para o contorno seguir a
/// forma e não cada fio do desenho. A escolha é a do mais distante (começa no ponto mais alto e
/// cada próximo é o mais longe dos já escolhidos): pega as pontas primeiro e é determinística.
fn emblem_points(bytes: &[u8], n: usize) -> Option<(Vec<Pos2>, Pos2)> {
    const S: usize = 96;
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let small = image::imageops::resize(&img, S as u32, S as u32, image::imageops::FilterType::Triangle);
    let solid: Vec<bool> = small.pixels().map(|p| p[3] > 110).collect();
    let at = |m: &[bool], x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < S && (y as usize) < S && m[y as usize * S + x as usize];
    let mut fat = vec![false; S * S];
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            fat[y as usize * S + x as usize] = (-1..=1).any(|dy| (-1..=1).any(|dx| at(&solid, x + dx, y + dy)));
        }
    }
    let (mut edge, mut sum, mut cnt) = (vec![], Vec2::ZERO, 0.0);
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            if !at(&fat, x, y) {
                continue;
            }
            let q = vec2(x as f32 + 0.5, y as f32 + 0.5) / S as f32;
            sum += q;
            cnt += 1.0;
            if !at(&fat, x - 1, y) || !at(&fat, x + 1, y) || !at(&fat, x, y - 1) || !at(&fat, x, y + 1) {
                edge.push(q.to_pos2());
            }
        }
    }
    if edge.len() < n * 3 {
        return None;
    }
    let mut dist = vec![f32::INFINITY; edge.len()];
    let mut next = 0; // `edge` está em ordem de linha: o primeiro é o mais alto.
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let q = edge[next];
        out.push(q);
        for (d, e) in dist.iter_mut().zip(&edge) {
            *d = d.min(e.distance_sq(q));
        }
        next = (0..edge.len()).max_by(|a, b| dist[*a].total_cmp(&dist[*b])).unwrap_or(0);
    }
    Some((out, (sum / cnt).to_pos2()))
}

impl Synergy {
    fn neighbors(&self, id: u32) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = self.edges.iter().filter_map(|(a, b, w)| if *a == id { Some((*b, *w)) } else if *b == id { Some((*a, *w)) } else { None }).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    /// Rota de sinergia mais forte entre duas estrelas (Dijkstra, custo = 1 / peso).
    fn route(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let mut ids: Vec<u32> = self.pos.keys().copied().collect();
        ids.sort_unstable();
        let ix: HashMap<u32, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let n = ids.len();
        let mut adj: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
        for (a, b, w) in &self.edges {
            let (Some(&i), Some(&j)) = (ix.get(a), ix.get(b)) else { continue };
            let c = 1.0 / *w as f32;
            adj[i].push((j, c));
            adj[j].push((i, c));
        }
        let (s, t) = (*ix.get(&from)?, *ix.get(&to)?);
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[s] = 0.0;
        for _ in 0..n {
            let u = (0..n).filter(|i| !done[*i]).min_by(|a, b| dist[*a].total_cmp(&dist[*b]))?;
            if dist[u].is_infinite() {
                break;
            }
            done[u] = true;
            if u == t {
                break;
            }
            for &(v, c) in &adj[u] {
                if dist[u] + c < dist[v] {
                    dist[v] = dist[u] + c;
                    prev[v] = u;
                }
            }
        }
        if dist[t].is_infinite() {
            return None;
        }
        let mut path = vec![ids[t]];
        let mut cur = t;
        while cur != s {
            cur = prev[cur];
            path.push(ids[cur]);
        }
        path.reverse();
        Some(path)
    }

    fn weight(&self, a: u32, b: u32) -> u32 {
        self.edges.iter().find(|(x, y, _)| (*x == a && *y == b) || (*x == b && *y == a)).map_or(0, |e| e.2)
    }
}

/// Facção a partir da "Afiliação" do perfil: (chave para agrupar, nome para mostrar). Fica com a
/// primeira afiliação quando há várias ("A; B"), tira aspas e artigo inicial ("O Fractiverso" e
/// "Fractiverso" são a mesma). Desconhecida ou censurada (▉█) não forma constelação.
fn faction_key(raw: &str) -> Option<(String, String)> {
    let first = raw.split(';').next()?.trim().trim_matches(|c| matches!(c, '"' | '“' | '”')).trim();
    let shown = ["O ", "A ", "Os ", "As "].iter().find_map(|a| first.strip_prefix(a)).unwrap_or(first).trim();
    let key = shown.to_lowercase();
    if key.is_empty() || key == "desconhecido" || key == "desconhecida" || !shown.chars().any(char::is_alphabetic) {
        return None;
    }
    Some((key, shown.to_string()))
}

/// Monta o grafo de sinergia (equipes dos guias), as constelações (facções do jogo) e o arranjo
/// em dois níveis (determinístico). ~60 nós: roda uma vez e fica guardado.
fn build_synergy(store: &Store, lib: &Library) -> Synergy {
    let mut w: HashMap<(u32, u32), u32> = HashMap::new();
    for r in &lib.resonators {
        let Some(d) = store.detail(r.id) else { continue };
        let Some(t) = &d.team else { continue };
        for (id, n) in &t.presence {
            if *id != r.id && lib.resonator(*id).is_some() {
                *w.entry((r.id.min(*id), r.id.max(*id))).or_default() += n;
            }
        }
    }
    let mut edges: Vec<(u32, u32, u32)> = w.into_iter().map(|((a, b), n)| (a, b, n)).collect();
    edges.sort_unstable();
    let max_w = edges.iter().map(|e| e.2).max().unwrap_or(1).max(1);
    let mut degree: HashMap<u32, u32> = HashMap::new();
    for (a, b, n) in &edges {
        *degree.entry(*a).or_default() += n;
        *degree.entry(*b).or_default() += n;
    }

    let mut ids: Vec<u32> = lib.resonators.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    let n = ids.len().max(1);
    let index: HashMap<u32, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();

    // 1) Associação normalizada (cosseno): s = w / √(Wa·Wb). A contagem crua favorece quem entra
    // em tudo (suportes populares puxariam o céu inteiro); o cosseno mede o quanto o par é
    // específico um do outro.
    let strength = |id: u32| *degree.get(&id).unwrap_or(&1) as f32;
    let assoc: Vec<(usize, usize, f32)> = edges.iter().filter_map(|(a, b, w)| Some((*index.get(a)?, *index.get(b)?, *w as f32 / (strength(*a) * strength(*b)).sqrt()))).collect();
    let max_s = assoc.iter().map(|e| e.2).fold(0.0, f32::max).max(1e-6);
    let mut adj: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
    for &(a, b, s) in &assoc {
        adj[a].push((b, s / max_s));
        adj[b].push((a, s / max_s));
    }
    let k_of: Vec<f32> = adj.iter().map(|v| v.iter().map(|e| e.1).sum()).collect();

    // 2) Centralidade: PageRank ponderado (amortecimento 0,85) no grafo normalizado.
    let mut pr = vec![1.0 / n as f32; n];
    for _ in 0..60 {
        let mut next = vec![0.15 / n as f32; n];
        for i in 0..n {
            if k_of[i] <= 0.0 {
                for v in next.iter_mut() {
                    *v += 0.85 * pr[i] / n as f32;
                }
                continue;
            }
            for &(j, w) in &adj[i] {
                next[j] += 0.85 * pr[i] * w / k_of[i];
            }
        }
        pr = next;
    }
    let max_pr = pr.iter().copied().fold(0.0, f32::max).max(1e-9);
    let rank: HashMap<u32, f32> = ids.iter().zip(&pr).map(|(id, v)| (*id, v / max_pr)).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| pr[*b].total_cmp(&pr[*a]).then(a.cmp(b)));
    let place: HashMap<u32, usize> = order.iter().enumerate().map(|(k, i)| (ids[*i], k + 1)).collect();
    // 3) Constelações = facções do jogo: a "Afiliação" do perfil oficial de cada Resonator
    // (Jinzhou, Costa Negra, Septimont, Trupe dos Tolos, Família Montelli, Academia Tochestrela,
    // Fractiverso...). Facção com 2+ membros vira constelação; quem está sozinho na sua (ou tem
    // afiliação desconhecida) fica como estrela solta. A estrela que brilha (✦) é a mais votada
    // da facção (curtidas do guia mais curtido; empate: guias, depois centralidade).
    let votes: Vec<(u32, u32)> = ids.iter().map(|id| store.detail(*id).and_then(|d| d.team.as_ref().map(|t| (t.likes, t.guides))).unwrap_or((0, 0))).collect();
    let raw = |id: u32, key: &str| store.detail(id).and_then(|d| d.profile.iter().find(|f| f.key == key).map(|f| f.value.clone())).unwrap_or_default();
    let lore: Vec<Lore> = ids
        .iter()
        .map(|id| {
            let name = lib.resonator(*id).map(|r| loc(&r.name).to_string()).unwrap_or_default();
            let base = name.split_once(':').map(|(b, _)| b.trim().to_lowercase()).unwrap_or_default();
            let mates = store.detail(*id).and_then(|d| d.team.as_ref().map(|t| t.slots.iter().filter_map(|s| index.get(&s.main).copied()).collect())).unwrap_or_default();
            let pin = lib.resonator(*id).and_then(|r| r.name.get("en")).and_then(|en| pin_of(en));
            Lore { region: faction_key(&raw(*id, "country")), house: faction_key(&raw(*id, "influence")), affiliation: raw(*id, "influence").to_lowercase(), base, mates, pin }
        })
        .collect();
    let house: HashMap<u32, String> = ids.iter().zip(&lore).filter_map(|(id, l)| Some((*id, l.house.as_ref()?.1.clone()))).collect();
    let (found, why_of) = sky_groups(&lore);
    let why: HashMap<u32, &'static str> = ids.iter().zip(&why_of).filter_map(|(id, w)| Some((*id, (*w)?))).collect();
    // Aglomerados do arranjo: as constelações (maiores primeiro) e depois cada estrela solta.
    type Named = Option<(String, &'static str)>;
    let mut clusters: Vec<(Named, Vec<usize>)> = found.into_iter().map(|(name, kind, m)| (Some((name, kind)), m)).collect();
    clusters.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let in_cl: std::collections::HashSet<usize> = clusters.iter().flat_map(|c| c.1.iter().copied()).collect();
    clusters.extend((0..n).filter(|i| !in_cl.contains(i)).map(|i| (None, vec![i])));
    let mut comm_of: HashMap<u32, usize> = HashMap::new();
    let mut groups: Vec<(u32, Vec<u32>, String)> = vec![];
    let mut kinds: Vec<&'static str> = vec![];
    for (c, (name, members)) in clusters.iter_mut().enumerate() {
        // A mais votada da região fica no centro (é em volta dela que as outras orbitam).
        members.sort_by(|a, b| votes[*b].cmp(&votes[*a]).then(pr[*b].total_cmp(&pr[*a])).then(a.cmp(b)));
        for i in members.iter() {
            comm_of.insert(ids[*i], c);
        }
        if let Some((name, kind)) = name {
            groups.push((ids[members[0]], members.iter().map(|i| ids[*i]).collect(), name.clone()));
            kinds.push(kind);
        }
    }

    // 4) Arranjo em dois níveis: cada facção ganha a sua região do céu e nunca se mistura com
    // outra. Os aglomerados se arranjam por forças (Fruchterman–Reingold) com colisão entre os
    // discos; facções que jogam juntas (soma da associação entre membros) se atraem e ficam
    // vizinhas. Dentro de cada uma, as estrelas se abrem em girassol (ângulo de ouro) a partir da
    // mais votada, com um tremor estável pelo id.
    let nc = clusters.len();
    let cl_of: Vec<usize> = {
        let mut v = vec![0; n];
        for (c, (_, m)) in clusters.iter().enumerate() {
            for i in m {
                v[*i] = c;
            }
        }
        v
    };
    let radius: Vec<f32> = clusters.iter().map(|(_, m)| if m.len() > 1 { 0.045 * (m.len() as f32).sqrt() } else { 0.018 }).collect();
    // Emblemas: região cujo país o sync traz com emblema (o nome da constelação comparado com o do
    // país em qualquer idioma do sync) ou constelação com emblema que vem no app (`BUNDLED`).
    let mut shapes: Vec<Option<(String, Vec<Pos2>, Pos2)>> = groups
        .iter()
        .enumerate()
        .map(|(g, (_, members, name))| {
            if kinds[g] == "personagem" || members.len() < FIGURE_MIN {
                return None;
            }
            let key = name.to_lowercase();
            let synced = lib.regions.iter().filter(|_| kinds[g] == "região").find(|r| r.name.values().any(|v| v.to_lowercase() == key)).and_then(|r| r.logo.clone());
            let (logo, bytes) = match synced {
                Some(logo) => {
                    let b = store.asset_bytes(&logo)?;
                    (logo, b)
                }
                None => (format!("{BUNDLED_PREFIX}{name}"), bundled(name)?.to_vec()),
            };
            let (pts, center) = emblem_points(&bytes, members.len())?;
            Some((logo, pts, center))
        })
        .collect();
    // Espaço que cada aglomerado ocupa no empacotamento: com figura, o desenho do emblema passa
    // um pouco das estrelas, então reserva mais (as estrelas continuam no `radius`).
    let room: Vec<f32> = radius.iter().enumerate().map(|(c, r)| if shapes.get(c).is_some_and(Option::is_some) { r * FIG_ROOM } else { *r }).collect();
    let mut cw: HashMap<(usize, usize), f32> = HashMap::new();
    for &(a, b, s) in &assoc {
        let (ca, cb) = (cl_of[a], cl_of[b]);
        if ca != cb {
            *cw.entry((ca.min(cb), ca.max(cb))).or_default() += s / max_s;
        }
    }
    let max_cw = cw.values().copied().fold(0.0, f32::max).max(1e-6);
    let mut cw: Vec<((usize, usize), f32)> = cw.into_iter().map(|(k, w)| (k, w / max_cw)).collect();
    cw.sort_by_key(|e| e.0);
    // Pontes: só entre constelações (os aglomerados nomeados vêm primeiro, mesma ordem de `groups`).
    let bridges: Vec<(usize, usize, f32)> = {
        let v: Vec<(usize, usize, f32)> = cw.iter().filter(|((a, b), _)| *a < groups.len() && *b < groups.len()).map(|((a, b), w)| (*a, *b, *w)).collect();
        let top = v.iter().map(|e| e.2).fold(0.0, f32::max).max(1e-6);
        v.into_iter().map(|(a, b, w)| (a, b, w / top)).collect()
    };
    let ax = 1.8;
    let center = vec2(ax / 2.0, 0.5);
    // Empacotamento guloso de círculos: a maior facção no centro; cada aglomerado seguinte (na
    // ordem: constelações por tamanho, depois as estrelas soltas) encosta num já posto, no lugar
    // livre que melhor equilibra "perto do centro" (medido numa elipse larga, como a tela) e
    // "perto de quem joga junto". Ninguém se sobrepõe e sobra folga para o nome de cada facção.
    let w_of = |a: usize, b: usize| cw.iter().find(|e| e.0 == (a.min(b), a.max(b))).map_or(0.0, |e| e.1);
    // A maior (no centro, em volta do buraco negro) ganha uma faixa livre a mais: as outras
    // ficam afastadas do centro gravitacional e a do meio respira.
    let gap_of = |a: usize, b: usize| (if clusters[a].1.len() > 1 && clusters[b].1.len() > 1 { 0.075 } else { 0.03 }) + if a == 0 || b == 0 { CENTER_GAP } else { 0.0 };
    let mut cp: Vec<Vec2> = vec![center; nc];
    for c in 1..nc {
        let mut best: Option<(Vec2, f32)> = None;
        for d in 0..c {
            for k in 0..48 {
                let ang = k as f32 / 48.0 * TAU;
                let q = cp[d] + vec2(ang.cos(), ang.sin()) * (room[c] + room[d] + gap_of(c, d));
                if (0..c).any(|e| (q - cp[e]).length() < room[c] + room[e] + gap_of(c, e) - 1e-4) {
                    continue;
                }
                let off = q - center;
                let far = vec2(off.x / 1.7, off.y).length();
                let pull: f32 = (0..c).map(|e| w_of(c, e) * (-(q - cp[e]).length() / 0.25).exp()).sum();
                let score = far - 0.12 * pull;
                if best.is_none_or(|b| score < b.1) {
                    best = Some((q, score));
                }
            }
        }
        cp[c] = best.map_or(center, |b| b.0);
    }
    let mut p = vec![Vec2::ZERO; n];
    let mut figures: Vec<Option<Figure>> = (0..groups.len()).map(|_| None).collect();
    // Dentro da região, cada casa (afiliação) ganha uma fatia do disco proporcional ao tamanho, e
    // os membros preenchem a fatia (raio ~ √ da ordem, ângulo pela razão áurea dentro dela): a
    // região se lê inteira e as casas aparecem como gomos vizinhos. Região com emblema: as
    // estrelas vão para o contorno do emblema (ver `Figure`).
    for (c, (_, m)) in clusters.iter().enumerate() {
        let rot = Rng::new(c as u64 * 31 + 5).next() * TAU;
        let step = radius[c] / (m.len() as f32).sqrt().max(1.0);
        p[m[0]] = cp[c];
        let rest = &m[1..];
        if rest.is_empty() {
            continue;
        }
        let mut houses: Vec<(String, Vec<usize>)> = vec![];
        for i in rest {
            let h = house.get(&ids[*i]).cloned().unwrap_or_default();
            match houses.iter_mut().find(|x| x.0 == h) {
                Some(x) => x.1.push(*i),
                None => houses.push((h, vec![*i])),
            }
        }
        houses.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        if let Some((logo, pts, center)) = shapes.get_mut(c).and_then(Option::take) {
            // A estrela-guia fica no ponto mais perto do centro do desenho; as outras seguem o
            // contorno em volta dele, casa por casa (as casas viram trechos vizinhos da figura).
            let hub_k = (0..pts.len()).min_by(|a, b| pts[*a].distance_sq(center).total_cmp(&pts[*b].distance_sq(center))).unwrap_or(0);
            let ang = |q: &Pos2| (q.y - center.y).atan2(q.x - center.x);
            let mut ring: Vec<Pos2> = pts.iter().enumerate().filter(|(k, _)| *k != hub_k).map(|(_, q)| *q).collect();
            ring.sort_by(|a, b| ang(a).total_cmp(&ang(b)));
            let mut at: HashMap<u32, Pos2> = HashMap::new();
            at.insert(ids[m[0]], pts[hub_k]);
            for (i, q) in houses.iter().flat_map(|h| h.1.iter()).zip(&ring) {
                at.insert(ids[*i], *q);
            }
            // O ponto mais longe do meio da figura encosta na borda do disco do aglomerado.
            let mid = Rect::from_points(&pts).center();
            let reach = at.values().map(|q| q.distance(mid)).fold(0.0, f32::max).max(1e-3);
            for i in m {
                if let Some(q) = at.get(&ids[*i]) {
                    p[*i] = cp[c] + (*q - mid) * (radius[c] / reach);
                }
            }
            figures[c] = Some(Figure { logo, at });
            continue;
        }
        let mut start = rot;
        for (_, hm) in &houses {
            let width = TAU * hm.len() as f32 / rest.len() as f32;
            for (k, i) in hm.iter().enumerate() {
                let rr = radius[c] * (0.35 + 0.65 * ((k as f32 + 0.6) / hm.len() as f32).sqrt());
                let a = start + width * (0.1 + 0.8 * ((k as f32 * 0.618_034 + 0.5).fract()));
                let mut rg = Rng::new(ids[*i] as u64 * 7 + 3);
                let jitter = vec2(rg.next() - 0.5, rg.next() - 0.5) * step * 0.35;
                p[*i] = cp[c] + vec2(a.cos(), a.sin()) * rr + jitter;
            }
            start += width;
        }
    }
    // Normaliza para 0–1 com escala única (os discos não viram elipses).
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for v in &p {
        x0 = x0.min(v.x);
        x1 = x1.max(v.x);
        y0 = y0.min(v.y);
        y1 = y1.max(v.y);
    }
    let s = ((x1 - x0) / ax).max(y1 - y0).max(1e-3);
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let pos: HashMap<u32, Pos2> = ids.iter().zip(&p).map(|(id, v)| (*id, pos2(0.5 + (v.x - mx) / (s * ax), 0.5 + (v.y - my) / s))).collect();

    // 5) Traçado de cada constelação: árvore geradora mínima euclidiana (Prim) entre os membros,
    // como numa carta celeste: traços curtos e que nunca se cruzam (a árvore mínima no plano é
    // sempre plana). Cada traço leva a força do laço nos guias (0 = só história, sem time junto).
    let season = lib
        .resonators
        .iter()
        .filter_map(|r| Some((r.source_order, groups.iter().position(|(_, m, _)| m.contains(&r.id))?, r.id)))
        .max_by_key(|x| x.0)
        .map(|(_, g, id)| (g, id));
    let link: HashMap<(usize, usize), f32> =assoc.iter().flat_map(|&(a, b, s)| [((a, b), s / max_s), ((b, a), s / max_s)]).collect();
    let bones: Vec<Vec<(u32, u32, f32)>> = groups
        .iter()
        .map(|(_, members, _)| {
            let m: Vec<usize> = members.iter().map(|id| index[id]).collect();
            let pts: Vec<Pos2> = m.iter().map(|i| p[*i].to_pos2()).collect();
            prim_tree(&pts).into_iter().map(|(u, v)| (ids[m[u]], ids[m[v]], link.get(&(m[u], m[v])).copied().unwrap_or(0.0))).collect()
        })
        .collect();
    // 6) Altura no céu inclinado (ver `depth`): guias com time; constelação na média dos membros.
    let rows: Vec<(u32, u32, u8)> = ids.iter().zip(&votes).map(|(id, v)| (*id, v.1, lib.resonator(*id).map_or(4, |r| r.rarity))).collect();
    let (z, by_guides) = depth::heights(&rows);
    let mut height: HashMap<u32, f32> = ids.iter().copied().zip(z).collect();
    for (_, members, _) in &groups {
        let mean = members.iter().filter_map(|m| height.get(m)).sum::<f32>() / members.len().max(1) as f32;
        for m in members {
            height.insert(*m, mean);
        }
    }
    Synergy { pos, edges, max_w, comm: comm_of, groups, kinds, house, why, bones, rank, place, figures, bridges, season, height, by_guides }
}

/// O que o perfil oficial diz de cada estrela, para montar as constelações.
#[derive(Default, Clone)]
struct Lore {
    /// Origem (chave, nome para mostrar).
    region: Option<(String, String)>,
    /// Primeira Afiliação (chave, nome para mostrar).
    house: Option<(String, String)>,
    /// Afiliação inteira, em minúsculas (pode citar uma região: "...; Mengzhou - ...").
    affiliation: String,
    /// Nome antes de ":" ("Rover: Fotônico" → "rover"), para juntar variantes.
    base: String,
    /// Titulares do Time 1 (índices).
    mates: Vec<usize>,
    /// Constelação fixada em `PINNED` (nome, tipo): vale antes de qualquer passo do perfil.
    pin: Option<(&'static str, &'static str)>,
}

/// Constelações fixadas: (nome do Resonator em inglês, constelação, tipo). Conferidas nas
/// categorias "… Resonators" da navegação da wiki (wutheringwaves.fandom.com) e decididas pelo
/// usuário onde a wiki e o perfil divergem:
/// - Mengzhou: Hsin, Suoming, Jingran e Qingxiao (a página Mengzhou da wiki lista os quatro;
///   a categoria os põe em Huanglong, de que Mengzhou é província).
/// - Lily: New Federation Resonators (o perfil dá só "Cidade da Federação").
/// - Lucy e Rebecca: Collaboration Resonators (Cyberpunk: Edgerunners), não Lahai-Roi.
/// - Denia e Phrolova: Fractiverso.
const PINNED: &[(&str, &str, &str)] = &[
    ("Hsin", "Mengzhou", "região"),
    ("Suoming", "Mengzhou", "região"),
    ("Jingran", "Mengzhou", "região"),
    ("Qingxiao", "Mengzhou", "região"),
    ("Lily", "Nova Federação", "região"),
    ("Lucy", "Colaboração", "casa"),
    ("Rebecca", "Colaboração", "casa"),
    ("Denia", "Fractiverso", "casa"),
    ("Phrolova", "Fractiverso", "casa"),
];

fn pin_of(en: &str) -> Option<(&'static str, &'static str)> {
    PINNED.iter().find(|p| p.0.eq_ignore_ascii_case(en.trim())).map(|p| (p.1, p.2))
}

/// Cada estrela entra numa constelação pelo primeiro caminho que o dado sustenta; o caminho fica
/// guardado (`why`) para a interface explicar. Nada é chutado: sem caminho, a estrela fica solta.
/// 0. "fixada": está em `PINNED` (conferida na wiki).
/// 1. "região": a Origem tem 2+ estrelas.
/// 2. "afiliação": a Afiliação cita o nome de uma região ("Prefeitura de Mengzhou").
/// 3. "região": uma Origem solitária ganha a estrela quando alguém já está lá pelo passo 2.
/// 4. "casa": vai para a região onde a sua casa mais vive.
/// 5. "nome": variantes do mesmo personagem ("Rover: X") ficam juntas.
/// 6. "time": sem região e sem casa, segue a dupla mútua (uma é Time 1 da outra).
/// 7. A casa vira a constelação de quem sobrou, se tiver 2+ estrelas.
///
/// Devolve (nome, tipo do grupo, membros) e o caminho de cada estrela.
type SkyGroups = (Vec<(String, &'static str, Vec<usize>)>, Vec<Option<&'static str>>);
fn sky_groups(l: &[Lore]) -> SkyGroups {
    use std::collections::BTreeMap;
    let n = l.len();
    let mut shown: BTreeMap<String, String> = BTreeMap::new();
    let mut size: BTreeMap<String, usize> = BTreeMap::new();
    for (k, s) in l.iter().filter_map(|x| x.region.clone()) {
        *size.entry(k.clone()).or_default() += 1;
        shown.entry(k).or_insert(s);
    }
    let mut at: Vec<Option<(String, &'static str)>> = vec![None; n];
    // 0) Fixadas (`PINNED`): a chave é a mesma que o perfil geraria, então juntam-se a quem já está
    // na região pelo perfil.
    for i in 0..n {
        if let Some((name, kind)) = l[i].pin {
            let Some((k, _)) = faction_key(name) else { continue };
            let k = if kind == "casa" { format!("casa:{k}") } else { k };
            shown.entry(k.clone()).or_insert_with(|| name.to_string());
            at[i] = Some((k, "fixada"));
        }
    }
    // 1) Origem com 2+.
    for i in 0..n {
        if at[i].is_some() {
            continue;
        }
        if let Some((k, _)) = l[i].region.as_ref().filter(|r| size[&r.0] >= 2) {
            at[i] = Some((k.clone(), "região"));
        }
    }
    // 2) A Afiliação cita uma região (palavra inteira; a mais longa ganha).
    let mentions = |text: &str, k: &str| {
        text.match_indices(k).any(|(p, _)| {
            let before = text[..p].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = text[p + k.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            before && after
        })
    };
    for i in 0..n {
        if at[i].is_none() {
            if let Some(k) = shown.keys().filter(|k| k.chars().count() >= 4 && mentions(&l[i].affiliation, k)).max_by_key(|k| k.len()) {
                at[i] = Some((k.clone(), "afiliação"));
            }
        }
    }
    // 3) Origem solitária que alguém já ocupa.
    for i in 0..n {
        if at[i].is_none() {
            if let Some((k, _)) = &l[i].region {
                if at.iter().flatten().any(|(x, _)| x == k) {
                    at[i] = Some((k.clone(), "região"));
                }
            }
        }
    }
    // 4) Região onde a casa mais vive.
    for i in 0..n {
        if at[i].is_some() {
            continue;
        }
        let Some((hk, _)) = &l[i].house else { continue };
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for j in (0..n).filter(|j| *j != i && l[*j].house.as_ref().is_some_and(|h| &h.0 == hk)) {
            if let Some((k, _)) = &at[j] {
                *count.entry(k.clone()).or_default() += 1;
            }
        }
        if let Some((k, _)) = count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))) {
            at[i] = Some((k, "casa"));
        }
    }
    // 5) Variantes do mesmo nome: com quem já tem lugar, ou um grupo próprio.
    for i in 0..n {
        if at[i].is_some() || l[i].base.is_empty() {
            continue;
        }
        let twins: Vec<usize> = (0..n).filter(|j| *j != i && l[*j].base == l[i].base).collect();
        if twins.is_empty() {
            continue;
        }
        at[i] = Some(match twins.iter().find_map(|j| at[*j].clone().filter(|a| !a.0.starts_with("nome:"))) {
            Some((k, _)) => (k, "nome"),
            None => (format!("nome:{}", l[i].base), "nome"),
        });
    }
    // 6) Dupla mútua de Time 1, só para quem não tem região nem casa.
    for i in 0..n {
        if at[i].is_none() && l[i].region.is_none() && l[i].house.is_none() {
            if let Some(k) = l[i].mates.iter().filter(|j| l[**j].mates.contains(&i)).find_map(|j| at[*j].clone()) {
                at[i] = Some((k.0, "time"));
            }
        }
    }
    // 7) Casa como constelação de quem sobrou.
    let mut house_n: BTreeMap<String, usize> = BTreeMap::new();
    for i in (0..n).filter(|i| at[*i].is_none()) {
        if let Some((hk, _)) = &l[i].house {
            *house_n.entry(hk.clone()).or_default() += 1;
        }
    }
    for i in 0..n {
        if at[i].is_none() {
            if let Some((hk, s)) = l[i].house.as_ref().filter(|h| house_n[&h.0] >= 2) {
                shown.entry(format!("casa:{hk}")).or_insert(s.clone());
                at[i] = Some((format!("casa:{hk}"), "casa"));
            }
        }
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, a) in at.iter().enumerate() {
        if let Some((k, _)) = a {
            groups.entry(k.clone()).or_default().push(i);
        }
    }
    groups.retain(|_, m| m.len() >= 2);
    let why: Vec<Option<&'static str>> = at.iter().map(|a| a.as_ref().filter(|(k, _)| groups.contains_key(k)).map(|(_, w)| *w)).collect();
    let out = groups
        .into_iter()
        .map(|(k, m)| {
            let (name, kind) = if let Some(b) = k.strip_prefix("nome:") {
                (l[m[0]].base_shown(b), "personagem")
            } else if k.starts_with("casa:") {
                (shown.get(&k).cloned().unwrap_or_default(), "casa")
            } else {
                (shown.get(&k).cloned().unwrap_or_default(), "região")
            };
            (name, kind, m)
        })
        .collect();
    (out, why)
}

impl Lore {
    /// Nome de um grupo de variantes, com a grafia original ("Rover").
    fn base_shown(&self, base: &str) -> String {
        let mut c = base.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

/// Árvore geradora mínima euclidiana (Prim, O(n²)): pares de índices em `pts`. No plano ela
/// nunca se cruza, por isso serve de traçado de constelação.
fn prim_tree(pts: &[Pos2]) -> Vec<(usize, usize)> {
    let n = pts.len();
    let mut out = vec![];
    if n < 2 {
        return out;
    }
    let mut inside = vec![false; n];
    inside[0] = true;
    for _ in 1..n {
        let mut best: Option<(usize, usize, f32)> = None;
        for u in (0..n).filter(|u| inside[*u]) {
            for v in (0..n).filter(|v| !inside[*v]) {
                let d = pts[u].distance(pts[v]);
                if best.is_none_or(|b| d < b.2) {
                    best = Some((u, v, d));
                }
            }
        }
        let Some((u, v, _)) = best else { break };
        inside[v] = true;
        out.push((u, v));
    }
    out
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
        self.swallowed = p.swallowed;
        self.rescued = p.rescued;
        self.orbit_t = p.orbit_s as f64;
        self.new_seen = p.new_seen;
        self.new_sync = p.new_sync;
        self.orbit_speed = p.orbit_speed.min(ORBIT_SPEEDS.len() as u8 - 1);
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
    /// Molas da sinergia (ver `gravity.rs`).
    grav: gravity::Gravity,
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
    /// Minijogo aberto (clique na singularidade ou no buraco negro).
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
            layers: [true, true, true, true, true, true, true, false, false, false, true, true, false, false, false, false],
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
            orbit_t: 0.0,
            orbit_speed: 0,
            hole_burst: None,
            fling: Vec2::ZERO,
            link_last: String::new(),
            cinema: None,
            idle_t: 0.0,
            grav: gravity::Gravity::default(),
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
    fn available(&self, l: Layer) -> bool {
        if l == Layer::Fog && self.layers[Layer::Mine as usize] {
            return false;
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
    /// Enquadra o céu: o zoom e o centro saem das estrelas visíveis (no próximo quadro, que
    /// sabe onde elas estão).
    fn fit(&mut self) {
        self.fit_req = true;
        self.follow = None;
        self.fling = Vec2::ZERO;
    }
    /// Abre a máquina do tempo em hoje, ou fecha (o céu volta para hoje).
    fn toggle_chrono(&mut self) {
        self.chrono = match self.chrono {
            Some(_) => None,
            None => Some(chrono::Chrono { t: crate::views::convene::now_unix() as f64, playing: false }),
        };
    }
    fn zoom_by(&mut self, f: f32) {
        let z1 = (self.zoom_t * f).clamp(0.5, system::MAX_ZOOM);
        self.pan_t *= z1 / self.zoom_t;
        self.zoom_t = z1;
    }
}

// ---------------------------------------------------------------------------
// Relações (uma por par)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Rel {
    /// (titular, vaga, alternativas)
    team: Vec<(u32, usize, Vec<u32>)>,
    /// Titulares do segundo time (outro guia, outros titulares).
    team2: Vec<u32>,
    /// Curtidas do guia do time principal e do segundo.
    likes: (u32, u32),
    calls: Vec<Call>,
    /// Colega de vaga em cada outro time (quem leva → o outro titular do time dele).
    mates: HashMap<u32, u32>,
    farm: Vec<(u32, usize)>,
    weapons: Vec<(u32, usize)>,
    /// Armas recomendadas (ids da biblioteca), na ordem da fonte.
    rec_weapons: Vec<u32>,
}

fn relations(store: &Store, lib: &Library, id: u32) -> Rel {
    let mut rel = Rel::default();
    let Some(d) = store.detail(id) else { return rel };
    let has = |x: u32| lib.resonator(x).is_some();
    if let Some(t) = &d.team {
        for (k, s) in t.slots.iter().enumerate().filter(|(_, s)| has(s.main) && s.main != id) {
            rel.team.push((s.main, k, s.alternatives.iter().copied().filter(|a| has(*a) && *a != id).collect()));
        }
        rel.team2 = t.second.iter().map(|s| s.main).filter(|m| has(*m) && *m != id).collect();
        rel.likes = (t.likes, t.second_likes);
    }
    rel.calls = store.calls().get(&id).map(|v| v.iter().filter(|c| has(c.by)).cloned().collect()).unwrap_or_default();
    // Colega de time: no time do guia mais curtido de quem leva, a outra vaga.
    for c in &rel.calls {
        let Some(t) = store.detail(c.by).and_then(|d| d.team.clone()) else { continue };
        let k = c.slot.or_else(|| c.alt.then(|| t.slots.iter().position(|s| s.alternatives.contains(&id))).flatten());
        if let Some(m) = k.and_then(|k| t.slots.get(1 - k.min(1))).map(|s| s.main).filter(|m| *m != id && has(*m)) {
            rel.mates.insert(c.by, m);
        }
    }
    let usage = store.usage();
    let total = lib.resonators.len().max(1);
    let mut mats: Vec<u32> = d.ascension.iter().flat_map(|a| &a.items).chain(d.skill_costs.iter().flat_map(|c| &c.items)).chain(d.stat_nodes.iter().flat_map(|n| &n.cost)).map(|i| i.id).collect();
    mats.sort_unstable();
    mats.dedup();
    let mut farm: HashMap<u32, usize> = HashMap::new();
    for m in mats {
        if let Some(u) = usage.get(&m).filter(|u| u.resonators.len() * 3 <= total) {
            for r in u.resonators.iter().filter(|r| **r != id && has(**r)) {
                *farm.entry(*r).or_default() += 1;
            }
        }
    }
    rel.farm = farm.into_iter().collect();
    rel.farm.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut weps: HashMap<u32, usize> = HashMap::new();
    for w in d.recommended_weapons.iter().filter(|w| lib.weapon(**w).is_some()) {
        rel.rec_weapons.push(*w);
        if let Some(u) = usage.get(w) {
            for r in u.recommended_by.iter().filter(|r| **r != id && has(**r)) {
                *weps.entry(*r).or_default() += 1;
            }
        }
    }
    rel.weapons = weps.into_iter().collect();
    rel.weapons.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rel
}

/// Ligação da estrela em foco com um vizinho, juntando todas as camadas ligadas.
#[derive(Default, Clone)]
struct Link {
    id: u32,
    slot: Option<usize>,
    /// Titular do segundo time.
    second: bool,
    call: Option<Call>,
    weapons: usize,
    farm: usize,
}

impl Link {
    fn color(&self) -> Color32 {
        if self.slot.is_some() {
            STAR
        } else if self.second {
            TEAM2
        } else if self.call.is_some() {
            SIGNAL
        } else if self.weapons > 0 {
            WEP
        } else {
            CALM
        }
    }
    fn strength(&self) -> f32 {
        let mut s: f32 = 0.0;
        if self.slot.is_some() {
            s = s.max(1.0);
        }
        if self.second {
            s = s.max(0.8);
        }
        if let Some(c) = &self.call {
            s = s.max(0.35 + 0.65 * c.share());
        }
        s.max((self.weapons as f32 * 0.25).min(0.7)).max((self.farm as f32 * 0.08).min(0.6))
    }
    /// Rótulo curto somando os papéis: "vaga 1 · leva 6/6".
    fn tag(&self) -> String {
        let mut parts = vec![];
        if let Some(k) = self.slot {
            parts.push(format!("time 1 · vaga {}", k + 1));
        }
        if self.second {
            parts.push("time 2".to_string());
        }
        if let Some(c) = &self.call {
            parts.push(format!("time · {}/{} guias", c.seen, c.guides));
        }
        if self.weapons > 0 {
            parts.push(format!("{} arma{}", self.weapons, if self.weapons == 1 { "" } else { "s" }));
        }
        if self.farm > 0 {
            parts.push(format!("{} mat.", self.farm));
        }
        parts.join(" · ")
    }
}

fn links(rel: &Rel, st: &SkyState) -> Vec<Link> {
    fn get(m: &mut Vec<Link>, id: u32) -> &mut Link {
        let i = match m.iter().position(|l| l.id == id) {
            Some(i) => i,
            None => {
                m.push(Link { id, ..Default::default() });
                m.len() - 1
            }
        };
        &mut m[i]
    }
    let mut m: Vec<Link> = vec![];
    if st.on(Layer::Team) {
        for (main, slot, _) in &rel.team {
            get(&mut m, *main).slot = Some(*slot);
        }
        for main in &rel.team2 {
            get(&mut m, *main).second = true;
        }
    }
    if st.on(Layer::Calls) {
        for c in &rel.calls {
            get(&mut m, c.by).call = Some(c.clone());
        }
    }
    if st.on(Layer::Weapons) {
        for (id, k) in rel.weapons.iter().take(12) {
            get(&mut m, *id).weapons = *k;
        }
    }
    if st.on(Layer::Farm) {
        for (id, k) in rel.farm.iter().take(12) {
            get(&mut m, *id).farm = *k;
        }
    }
    m
}

// ---------------------------------------------------------------------------
// Matemática de desenho
// ---------------------------------------------------------------------------

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Linha em degradê: opacidade `a0` → `a1` e espessura `w` → 45% ao longo do caminho; `halo`
/// acende um brilho largo só no primeiro terço (perto da estrela em foco).
fn grad_line(p: &egui::Painter, pts: &[Pos2], w: f32, c: Color32, a0: f32, a1: f32, halo: bool) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut shapes = Vec::with_capacity(n * 2);
    for j in 0..n - 1 {
        let t = j as f32 / (n - 1) as f32;
        let a = egui::lerp(a0..=a1, smooth(t));
        if halo && t < 0.4 {
            let h = (1.0 - t / 0.4) * 0.10;
            shapes.push(egui::Shape::line_segment([pts[j], pts[j + 1]], Stroke::new(w * 4.0, with_alpha(c, h))));
        }
        shapes.push(egui::Shape::line_segment([pts[j], pts[j + 1]], Stroke::new(w * egui::lerp(1.0..=0.45, t), with_alpha(c, a))));
    }
    p.extend(shapes);
}

/// Buraco negro visto quase de lado: halo escuro, disco de acreção em elipse (metade de trás,
/// horizonte negro por cima, metade da frente), anel de fótons e, com `target`, um anel pulsando
/// avisando que dá para soltar a estrela ali. O lado que vem na nossa direção brilha mais
/// (Doppler) e o disco tem estrias que giram com `t`.
fn paint_black_hole(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool) {
    paint_hole_tinted(p, c, hr, a, t, target, HOLE);
}

fn paint_hole_tinted(p: &egui::Painter, c: Pos2, hr: f32, a: f32, t: f32, target: bool, tint: Color32) {
    let void = theme::hex_color("#020306").unwrap_or(Color32::BLACK);
    radial(p, c, Vec2::splat(hr * 9.0), with_alpha(void, 0.55 * a));
    radial(p, c, Vec2::splat(hr * 6.0), with_alpha(tint, 0.05 * a));
    let hot = mix(tint, STAR, 0.65);
    let disk = |front: bool| {
        let mut m = egui::Mesh::default();
        let rings = [(hr * 1.25, 0.95), (hr * 2.0, 0.45), (hr * 3.6, 0.0)];
        let n = 48;
        for j in 0..=n {
            // Metade de trás: ângulos de π a 2π (em cima na tela); da frente: 0 a π.
            let th = if front { 0.0 } else { PI } + j as f32 / n as f32 * PI;
            let dop = 0.55 + 0.45 * (-th.cos());
            let streak = 0.72 + 0.28 * (5.0 * th - 1.6 * t).sin();
            for (k, (r, al)) in rings.iter().enumerate() {
                let q = c + vec2(th.cos() * r, th.sin() * r * 0.42);
                let col = if k == 0 { hot } else { tint };
                m.colored_vertex(q, with_alpha(col, (al * dop * streak * a).clamp(0.0, 1.0)));
            }
        }
        for j in 0..n as u32 {
            for k in 0..2u32 {
                let (v0, v1) = (j * 3 + k, (j + 1) * 3 + k);
                m.add_triangle(v0, v1, v0 + 1);
                m.add_triangle(v1, v1 + 1, v0 + 1);
            }
        }
        p.add(m);
    };
    disk(false);
    // Imagem do disco dobrada por cima do horizonte (a luz de trás contorna o buraco).
    p.add(egui::Shape::line(
        (0..=24).map(|j| { let th = PI + j as f32 / 24.0 * PI; c + vec2(th.cos() * hr * 1.18, th.sin() * hr * 1.18) }).collect(),
        Stroke::new(2.2, with_alpha(hot, 0.55 * a)),
    ));
    p.circle_filled(c, hr, with_alpha(void, a));
    disk(true);
    p.circle_stroke(c, hr * 1.04, Stroke::new(1.0, with_alpha(hot, 0.7 * a)));
    if target {
        let ph = (t * 3.0).sin() * 0.5 + 0.5;
        p.circle_stroke(c, hr * (4.0 + 0.4 * ph), Stroke::new(1.2, with_alpha(tint, (0.35 + 0.35 * ph) * a)));
    }
}

/// Singularidade central: o buraco negro supermassivo em volta do qual o Céu inteiro gira.
/// Tudo em vetor, sem arquivo de terceiros. De fora para dentro: vazio escuro que "come" o fundo;
/// dois braços de matéria caindo em espiral logarítmica (partículas que esquentam do azul-petróleo
/// ao branco conforme se aproximam e somem no horizonte); anel de Einstein tênue com leve
/// cintilação; o disco de acreção inclinado (mesmo desenho do buraco de engolir, em tom frio) e
/// dois jatos polares bem fracos, pulsando devagar.
fn core_singularity(p: &egui::Painter, c: Pos2, a: f32, t: f32) {
    let teal = CONSTELLATION[1];
    let pale = mix(teal, STAR, 0.6);
    let void = theme::hex_color("#010204").unwrap_or(Color32::BLACK);
    radial(p, c, Vec2::splat(150.0), with_alpha(void, 0.7 * a));
    radial(p, c, Vec2::splat(90.0), with_alpha(teal, 0.05 * a));
    // Braços de matéria em queda (espiral logarítmica r = r0·(ri/r0)^u), contínuos e girando
    // devagar; cada braço esquenta do azul-petróleo ao branco perto do horizonte e leva alguns
    // grãos brilhantes descendo por ele (o fluxo nunca para).
    let r_out = 74.0f32;
    let r_in = 18.0f32;
    let at = |arm: usize, u: f32| {
        let r = r_out * (r_in / r_out).powf(u);
        let th = arm as f32 * PI + u * 2.6 * PI - t * 0.2;
        c + vec2(th.cos() * r, th.sin() * r * 0.5)
    };
    for arm in 0..2 {
        let n = 64;
        for j in 0..n {
            let (u0, u1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
            let fade = (u0 * 3.0).min(1.0) * 0.32;
            p.line_segment([at(arm, u0), at(arm, u1)], Stroke::new(0.6 + 1.2 * u0, with_alpha(mix(teal, STAR, u0 * u0), fade * a)));
        }
        for k in 0..5 {
            let u = (k as f32 / 5.0 + t * 0.05).fract();
            let al = (u * 4.0).min(1.0) * (1.0 - ((u - 0.85) / 0.15).clamp(0.0, 1.0));
            p.circle_filled(at(arm, u), 1.0 + 0.8 * u, with_alpha(mix(teal, STAR, u), 0.8 * al * a));
        }
    }
    // Anel de Einstein: luz das estrelas de trás dobrada em volta do horizonte.
    let shimmer = 0.5 + 0.5 * (t * 1.3).sin();
    p.circle_stroke(c, 24.0, Stroke::new(0.7, with_alpha(pale, (0.14 + 0.1 * shimmer) * a)));
    paint_hole_tinted(p, c, 11.0, a, t, false, teal);
}

/// Ease-out com um leve passo além do fim (o retrato "chega" com peso).
fn back_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.4;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ponto de uma curva quadrática de `a` a `b`, curvada para o lado por `bend`.
fn arc_at(a: Pos2, b: Pos2, bend: f32, t: f32) -> Pos2 {
    let d = b - a;
    let c = a.lerp(b, 0.5) + vec2(-d.y, d.x) * bend;
    let u = 1.0 - t;
    pos2(u * u * a.x + 2.0 * u * t * c.x + t * t * b.x, u * u * a.y + 2.0 * u * t * c.y + t * t * b.y)
}

fn arc_pts(a: Pos2, b: Pos2, bend: f32, upto: f32) -> Vec<Pos2> {
    let n = 28;
    (0..=n).map(|i| arc_at(a, b, bend, i as f32 / n as f32 * upto)).collect()
}

/// Curvatura de um par: sempre do mesmo lado, seja qual for a ordem dos pontos.
fn pair_bend(a: u32, b: u32) -> f32 {
    let s = if (a.min(b) + a.max(b)).is_multiple_of(2) { 0.13 } else { -0.13 };
    if a < b { s } else { -s }
}

/// Vidro dos controles flutuantes.
fn glass() -> egui::Frame {
    egui::Frame::new()
        .fill(with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.82))
        .stroke(Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7)))
        .corner_radius(12)
        .shadow(egui::Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(110) })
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
                if !cx.sync.running {
                    let btn = egui::Button::new(RichText::new("⟳ Sincronizar agora").color(ON_SKY)).fill(SKY);
                    if ui.add(btn).clicked() {
                        cx.actions.push(Action::Sync { force_assets: false });
                    }
                }
                if ui.button("Fontes de dados").clicked() {
                    cx.actions.push(Action::Go(View::Sources));
                }
                if !cfg!(target_arch = "wasm32") && ui.button("Abrir pasta").clicked() {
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
    show_inner(ui, cx, st, now);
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
        // Voltando de uma ficha aberta pela convocação: o caminho inverso (no lugar do pulso).
        if let Some(id) = st.opened.take() {
            // A ficha de onde se volta fica selecionada (em foco no céu).
            st.sel = Some(id);
            if !theme::reduced(ui.ctx()) {
                st.ret = Some((id, now, false));
                st.enter_t = -100.0;
            }
        }
    }
    st.last_t = now;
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
    if cx.entered != st.last_entered {
        st.idle_t = now;
    }
    cinema::update(ui, st, now, reduced);
    let area = ui.max_rect();
    ui.allocate_rect(area, Sense::hover());

    // Entrou na tela: os atalhos do rodapé aparecem por uns segundos; na primeira vez na sessão,
    // o céu também se enquadra (depois, a câmera fica onde você deixou).
    if cx.entered != st.last_entered {
        if st.last_entered < 0.0 {
            st.fit_req = true;
        }
        st.last_entered = cx.entered;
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
    let left = obs.map(|r| r.right() + 32.0).unwrap_or(area.left() + 56.0).max(area.left() + 56.0);
    let top = area.top() + egui::lerp(76.0..=128.0, ease_out(hk_raw));
    let plot = Rect::from_min_max(pos2(left, top), pos2(area.right() - 64.0 - reserve, area.bottom() - 64.0));

    let (focus, why) = crate::perf::span("céu · canvas (total)", || canvas(ui, cx, &lib, st, area, plot, &matches));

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
    p.text(pos2(x, r.top() + 14.0), Align2::LEFT_CENTER, format!("PASSEIO · {}/{}", k + 1, n), FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, a));
    let title = p.text(pos2(x, r.top() + 34.0), Align2::LEFT_CENTER, name, FontId::new(FS_PANEL_TITLE, theme::strong()), with_alpha(mix(col, STAR, 0.35), a));
    let guide = lib.resonator(*hub).map(|r| loc(&r.name)).unwrap_or("—");
    p.text(pos2(title.right() + 10.0, r.top() + 35.0), Align2::LEFT_CENTER, format!("{} estrelas · ✦ {guide}", members.len()), FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, a));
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
    for (j, (glyph, tip, code)) in [("◀", "Anterior (←)", -1), ("▶", "Próxima (→)", 1), ("✕", "Parar o passeio (Esc)", 0)].into_iter().enumerate() {
        let b = Rect::from_center_size(pos2(r.right() - 90.0 + j as f32 * 32.0, r.center().y - 4.0), Vec2::splat(28.0));
        let resp = ui.interact(b, egui::Id::unique(("sky_tour_btn", j)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        p.circle_filled(b.center(), 13.0, with_alpha(STAR, (0.05 + 0.10 * hov) * a));
        p.text(b.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(13.0), with_alpha(mix(MUTED, STAR, hov), a));
        if resp.on_hover_text(tip).clicked() {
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
        super::text_elided(&p, pos2(tx, r.center().y - 17.0), &format!("TEMPORADA · {}", reg.to_uppercase()), FontId::proportional(FS_LABEL - 2.0), mix(FAINT, col, 0.4), maxw);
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

/// Desenha o céu e trata câmera, cliques e lente. Devolve a estrela em foco e por quê.
fn canvas(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, rect: Rect, plot: Rect, matches: &[u32]) -> (Option<u32>, &'static str) {
    let resp = ui.interact(rect, ui.make_persistent_id("sky_canvas"), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    let reduced = theme::reduced(ui.ctx());
    let t_now = ui.input(|i| i.time);
    let now = t_now as f32;
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let graph = st.graph.clone().expect("grafo montado em show");
    // Minijogo aberto: o céu segue vivo embaixo, mas não reage ao mouse.
    let ptr_raw = ui.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q) && st.game.is_none());
    let ptr = ptr_raw.filter(|q| !st.blocked.iter().any(|b| b.contains(*q)));

    let mut laps = crate::perf::Laps::start();
    // --- Fundo: noite profunda, vinheta e poeira em paralaxe ---
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    p.rect_filled(rect, 0.0, night);
    vgradient(&p, rect, theme::hex_color("#0A1122").unwrap_or(BASE), night);
    radial(&p, plot.center(), plot.size() * 0.75, with_alpha(SYN, 0.035));

    laps.lap("céu · fundo");
    // --- Câmera: zoom suave em volta do cursor, arrasto, voo até uma estrela ---
    let c0 = plot.center();
    if let Some(q) = ptr {
        let (dy, cmd) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command));
        if dy.abs() > 0.0 && !cmd {
            // Enquanto o sistema se monta (8×–12×), o zoom mira a estrela dele (já no meio), não o
            // mouse: senão ela escorrega para fora do quadro no mergulho.
            let q = if st.sys.id.is_some() && st.sys.w > 0.0 && st.sys.w < 1.0 { c0 } else { q };
            let z1 = (st.zoom_t * (1.0 + dy * 0.0022)).clamp(0.5, system::MAX_ZOOM);
            let world = c0 + (q - c0 - st.pan_t) / st.zoom_t;
            st.pan_t = q - c0 - (world - c0) * z1;
            st.zoom_t = z1;
            st.follow = None;
            st.fling = Vec2::ZERO;
        }
    }
    // Arrastando uma estrela (até o buraco negro) ou o laço (Shift) o céu não se move.
    let fd = feats::data(ui.ctx(), cx, lib);
    // Máquina do tempo: o céu como era na data (quem já tinha chegado, banners, a sua conta, o meta).
    let hist = meta::history(ui.ctx(), cx, lib);
    let tl = chrono::line(ui.ctx(), cx, lib, &fd, &hist);
    chrono::keys(ui, st, &tl);
    let when = st.chrono.map(|c| c.t as i64);
    let fd = match when {
        Some(t) => chrono::apply(&fd, &tl, t),
        None => fd,
    };
    st.absent = when.map(|t| chrono::absent(&tl, t)).unwrap_or_default();
    let meta_v = when.and_then(|t| chrono::meta_pos(&tl.shots, t)).map(|pos| meta::MetaView { pos });
    let lassoing = ui.input(|i| i.modifiers.shift) || !st.feats.lasso.is_empty();
    // Botão direito: inclina o plano (só onde a posição não é uma data: Sinergia e Elementos).
    let tiltable = matches!(st.mode, Mode::Synergy | Mode::Elements) && st.game.is_none();
    if resp.dragged_by(egui::PointerButton::Secondary) && ptr_raw.is_some() && tiltable {
        let dy = resp.drag_delta().y;
        if dy.abs() > 0.0 {
            st.tilt_drag = true;
            st.depth.tilt_t = (st.depth.tilt_t - dy * 0.006).clamp(0.0, depth::MAX_TILT);
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
    }
    if resp.drag_stopped_by(egui::PointerButton::Secondary) {
        st.tilt_drag = false;
    } else if resp.secondary_clicked() && !st.tilt_drag {
        st.depth.tilt_t = 0.0;
    }
    if !tiltable {
        st.depth.tilt_t = 0.0;
    }
    let panning = resp.dragged_by(egui::PointerButton::Primary) || resp.dragged_by(egui::PointerButton::Middle);
    if panning && ptr_raw.is_some() && st.drag_star.is_none() && st.grav.grab.is_none() && !lassoing {
        st.follow = None;
        let d = resp.drag_delta();
        st.pan_t += d;
        st.pan = st.pan_t;
        // Velocidade do arrasto, suavizada: um quadro parado no fim já "freia" a inércia.
        let v = d / dt.max(1.0 / 240.0);
        st.fling += (v - st.fling) * 0.4;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if reduced || resp.is_pointer_button_down_on() {
        st.fling = Vec2::ZERO;
    } else if st.fling.length() > 12.0 {
        // Soltou com o céu em movimento: desliza e para (atrito exponencial, ~0,6 s).
        st.pan_t += st.fling * dt;
        st.pan = st.pan_t;
        st.fling *= (-dt * 5.5).exp();
        ui.ctx().request_repaint();
    } else {
        st.fling = Vec2::ZERO;
    }

    // Zoom infinito: guarda a câmera de fora (o Esc volta para ela) e trata as teclas do sistema.
    // Só com a câmera parada: é onde a pessoa estava antes de começar a rolar.
    let settled = (st.zoom - st.zoom_t).abs() < st.zoom_t * 0.002 && (st.pan - st.pan_t).length() < 0.5;
    if st.zoom_t < system::PRELOCK && settled {
        st.sys.back = Some((st.zoom_t, st.pan_t));
    }
    let n_skills = st.sys.id.and_then(|id| cx.store.detail(id)).map_or(0, |d| d.skills.len());
    if let Some(id) = system::keys(ui, &mut st.sys, n_skills) {
        open_sheet(st, cx, id, t_now, reduced);
    }
    laps.lap("céu · câmera");
    // --- Arranjos: posições 0–1 em cada um ---
    let els = &lib.elements;
    let ne = els.len().max(1) as f32;
    let aspect = (plot.width() / plot.height().max(1.0)).max(0.5);
    let mut order: Vec<&Resonator> = lib.resonators.iter().collect();
    order.sort_by_key(|r| r.source_order);
    let n = order.len().max(2) as f32;
    let mut per_el: HashMap<u32, usize> = HashMap::new();
    let gxl = galaxy::layout(ui.ctx(), cx, lib);
    let mut stars: Vec<Star> = vec![];
    for (k, r) in order.iter().enumerate() {
        let Some(ei) = els.iter().position(|e| e.id == r.element_id) else { continue };
        let jitter = (Rng::new(r.id as u64).next() - 0.5) * 0.42 / ne;
        let tl = pos2(k as f32 / (n - 1.0), (ei as f32 + 0.5) / ne + jitter);
        let syn = graph.pos.get(&r.id).copied().unwrap_or(tl);
        // Elementos: centros numa elipse; cada aglomerado em espiral (girassol) pela ordem.
        let j = per_el.entry(r.element_id).or_default();
        let a_e = -FRAC_PI_2 + (ei as f32 + 0.5) / ne * TAU;
        let ce = pos2(0.5 + 0.34 * a_e.cos(), 0.5 + 0.36 * a_e.sin());
        let rr = 0.032 * (*j as f32 + 0.6).sqrt();
        let a = *j as f32 * 2.399_963;
        let el = ce + vec2(a.cos() * rr / aspect, a.sin() * rr);
        *j += 1;
        stars.push(Star { r, tl, syn, el, gx: gxl.unit(r.id, aspect), size: if r.rarity >= 5 { 3.6 } else { 2.4 }, color: element_color(&els[ei].key), delay: Rng::new(r.id as u64 + 3).next() * 0.3 });
    }
    let star_ix: HashMap<u32, usize> = stars.iter().enumerate().map(|(i, s)| (s.r.id, i)).collect();
    let idx_of = |id: u32| star_ix.get(&id).copied();

    // Voo entre arranjos.
    let mk = if reduced { 1.0 } else { ((t_now - st.mode_t0) as f32 / 1.15).clamp(0.0, 1.0) };
    let unit_in = |m: Mode, s: &Star| match m {
        Mode::Synergy => s.syn,
        Mode::Timeline => s.tl,
        Mode::Elements => s.el,
        Mode::Galaxy => s.gx,
    };
    // Peso de cada arranjo para a decoração (faixas, rótulos, singularidade). Cada um anima
    // sozinho a partir do valor atual: trocar no meio do voo continua de onde estava.
    let mode_w = |m: Mode| if reduced { if st.mode == m { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_mode_w", m as usize)), st.mode == m, 1.15) };
    // As posições são calculadas no arranjo de destino (órbitas incluídas); o voo mistura no fim,
    // a partir do retrato de onde cada estrela estava na tela quando o arranjo mudou.
    let fly_k = |s: &Star| smooth((mk - s.delay) / 0.7);
    let fly_from = |s: &Star| st.mode_snap.get(&s.r.id).copied().unwrap_or_else(|| unit_in(st.mode_from, s));
    let world_of = |u: Pos2| plot.min + u.to_vec2() * plot.size();
    let mut units: Vec<Pos2> = stars.iter().map(|s| unit_in(st.mode, s)).collect();

    // Voo da câmera pedido (busca, painel, mini-mapa).
    if let Some(id) = st.fly.take() {
        if let Some(i) = idx_of(id) {
            st.zoom_t = st.zoom_t.max(1.8);
            st.pan_t = -(world_of(units[i]) - c0) * st.zoom_t;
            st.follow = Some((id, Vec2::ZERO));
        }
    }
    if let Some(u) = st.pan_to.take() {
        if st.zoom_t < 1.5 {
            st.zoom_t = 2.0;
        }
        st.pan_t = -(world_of(u) - c0) * st.zoom_t;
        // Prende a câmera na estrela mais perto do ponto (a constelação gira no modo Órbitas).
        let near = (0..stars.len()).min_by(|a, b| (units[*a] - u).length().total_cmp(&(units[*b] - u).length()));
        st.follow = near.map(|i| (stars[i].r.id, u - units[i]));
    }
    // Enquadrar: as estrelas visíveis ocupam a área livre (com folga para os nomes embaixo e o
    // giro das órbitas), em vez do zoom fixo que deixava o céu miúdo no meio da tela.
    if std::mem::take(&mut st.fit_req) {
        // Em Convocações o quadro é o disco com a legenda (quem falta fica ao fundo, fora dele).
        let pts: Vec<Pos2> = if st.mode == Mode::Galaxy {
            gxl.frame(aspect).into_iter().map(world_of).collect()
        } else {
            stars.iter().zip(&units).filter(|(s, _)| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && (st.rarity == 0 || s.r.rarity == st.rarity)).map(|(_, u)| world_of(*u)).collect()
        };
        if pts.len() >= 2 {
            let b = Rect::from_points(&pts);
            let z = (plot.width() * 0.80 / b.width().max(1.0)).min(plot.height() * 0.74 / b.height().max(1.0)).clamp(0.5, 3.0);
            st.zoom_t = z;
            st.pan_t = -(b.center() - c0) * z;
        } else {
            st.zoom_t = 1.0;
            st.pan_t = Vec2::ZERO;
        }
    }
    // No zoom infinito, a estrela da borda do céu também precisa chegar ao meio do quadro.
    let slack = if st.sys.id.is_some() && st.zoom_t >= system::PRELOCK { plot.size() * 0.6 } else { Vec2::ZERO };
    let lim = plot.size() * (st.zoom_t - 1.0).max(0.0) / 2.0 + vec2(160.0, 120.0) + slack;
    let free = st.pan_t;
    st.pan_t = vec2(st.pan_t.x.clamp(-lim.x, lim.x), st.pan_t.y.clamp(-lim.y, lim.y));
    // Bateu na borda: a inércia daquele eixo acaba ali (sem empurrar contra o limite).
    if free.x != st.pan_t.x {
        st.fling.x = 0.0;
    }
    if free.y != st.pan_t.y {
        st.fling.y = 0.0;
    }
    // A câmera seguindo uma estrela (busca, setas, voo) manda sozinha.
    if st.follow.is_some() {
        st.fling = Vec2::ZERO;
    }
    let a = if reduced { 1.0 } else { 1.0 - (-dt * 11.0).exp() };
    st.zoom += (st.zoom_t - st.zoom) * a;
    st.pan += (st.pan_t - st.pan) * a;
    let moving = (st.zoom - st.zoom_t).abs() > 0.002 || (st.pan - st.pan_t).length() > 0.3;
    if !moving {
        st.zoom = st.zoom_t;
        st.pan = st.pan_t;
    }
    let (zoom, pan) = (st.zoom, st.pan);
    let to_screen = |w: Pos2| c0 + (w - c0) * zoom + pan;
    let mut screen: Vec<Pos2> = units.iter().map(|u| to_screen(world_of(*u))).collect();

    // Poeira: três profundidades (paralaxe com a câmera). Com o Céu vivo, um terço dela cintila,
    // cada grão no seu ritmo, e umas poucas estrelas distantes brilham com raios em cruz.
    let alive = if reduced { 0.0 } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", Layer::Ambience as usize)), st.on(Layer::Ambience), 0.35) };
    let wrap = |q: Pos2| pos2(rect.left() + (q.x - rect.left()).rem_euclid(rect.width()), rect.top() + (q.y - rect.top()).rem_euclid(rect.height()));
    let mut rng = Rng::new(77);
    let mut dust = egui::Mesh::default();
    for k in 0..420 {
        let w = pos2(rect.left() + rng.next() * rect.width(), rect.top() + rng.next() * rect.height());
        let depth = 0.1 + 0.35 * rng.next();
        let q = wrap(c0 + (w - c0) * (1.0 + (zoom - 1.0) * depth) + pan * depth);
        let (size, base) = (0.5 + rng.next() * 1.1, 0.03 + 0.13 * rng.next());
        let tw = if k % 3 == 0 && alive > 0.0 { 1.0 - alive * 0.6 * (0.5 + 0.5 * (now * (0.5 + 1.8 * rng.next()) + k as f32 * 2.17).sin()) } else { 1.0 };
        dust.add_colored_rect(Rect::from_center_size(q, Vec2::splat(size)), with_alpha(STAR, base * tw));
    }
    p.add(dust);
    if alive > 0.01 {
        let mut rg = Rng::new(9031);
        for k in 0..14 {
            let w = pos2(rect.left() + rg.next() * rect.width(), rect.top() + rg.next() * rect.height());
            let q = wrap(c0 + (w - c0) * (1.0 + (zoom - 1.0) * 0.06) + pan * 0.06);
            let tint = [STAR, WEP, HOLE, SYN][k % 4];
            let breathe = 0.55 + 0.45 * (now * (0.35 + 0.4 * rg.next()) + k as f32 * 1.7).sin();
            let a = alive * breathe * (0.35 + 0.4 * rg.next());
            let l = 5.0 + 7.0 * rg.next();
            let col = with_alpha(mix(tint, STAR, 0.6), 0.5 * a);
            radial(&p, q, Vec2::splat(l * 0.9), with_alpha(tint, 0.18 * a));
            p.line_segment([q - vec2(l, 0.0), q + vec2(l, 0.0)], Stroke::new(0.7, col));
            p.line_segment([q - vec2(0.0, l * 1.3), q + vec2(0.0, l * 1.3)], Stroke::new(0.7, col));
            p.circle_filled(q, 1.1, with_alpha(STAR, 0.9 * a));
        }
    }

    laps.lap("céu · arranjos");
    // --- Entrada: pulso de calibração que sai da estrela em foco (selecionada ou vista por
    // último), na cor dela, e acende as outras conforme passa ---
    let since = (t_now - st.enter_t) as f32;
    let (sw_o, sw_c) = st.sel.and_then(idx_of).map(|i| (screen[i], stars[i].color)).unwrap_or((c0, SYN));
    let reach = [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].iter().map(|q| q.distance(sw_o)).fold(0.0, f32::max) + 90.0;
    // Vindo da grade de Resonators, quem acende as estrelas são os cards voltando (`handoff`).
    let handing = handoff::to_sky(ui.ctx());
    let sweep_r = if reduced || handing { f32::MAX } else { ease_out(since / 1.4) * reach };
    if !reduced && !handing && since < 1.7 {
        let a = (1.0 - since / 1.7).clamp(0.0, 1.0);
        // Estalo na origem.
        let burst = (1.0 - since / 0.6).clamp(0.0, 1.0);
        radial(&p, sw_o, Vec2::splat(30.0 + 90.0 * (1.0 - burst)), with_alpha(sw_c, 0.55 * burst));
        p.circle_stroke(sw_o, sweep_r, Stroke::new(1.2, with_alpha(mix(sw_c, STAR, 0.3), 0.6 * a)));
        p.circle_stroke(sw_o, (sweep_r - 12.0).max(0.0), Stroke::new(10.0, with_alpha(sw_c, 0.07 * a)));
        p.circle_stroke(sw_o, (sweep_r * 0.62).max(0.0), Stroke::new(1.0, with_alpha(sw_c, 0.18 * a)));
        for k in 0..72 {
            let ang = k as f32 / 72.0 * TAU;
            let l = if k % 6 == 0 { 9.0 } else { 4.0 };
            let d = vec2(ang.cos(), ang.sin());
            p.line_segment([sw_o + d * sweep_r, sw_o + d * (sweep_r - l)], Stroke::new(1.0, with_alpha(sw_c, 0.45 * a)));
        }
        ui.ctx().request_repaint();
    }

    laps.lap("céu · entrada");
    // --- Decoração de cada arranjo ---
    let w_tl = mode_w(Mode::Timeline);
    let w_el = mode_w(Mode::Elements);
    // Camadas do Céu com transição (ligar/desligar esmaece em vez de piscar).
    let layer_k = |l: Layer| if reduced { if st.on(l) { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", l as usize)), st.on(l), 0.35) };
    // As camadas do Céu valem em qualquer arranjo (Linha do tempo e Elementos também): o que muda
    // é onde as estrelas estão, não o que se desenha sobre elas.
    let w_web = layer_k(Layer::Synergy);
    let w_con = layer_k(Layer::Constellations);
    let w_amb = layer_k(Layer::Ambience);
    let w_bh = layer_k(Layer::BlackHole);
    // Órbitas valem no Céu (constelações) e em Elementos (aglomerados); na Linha do tempo, não.
    // Posições: só o arranjo de destino (o voo cuida da passagem). Desenho: peso animado.
    let to_w = |m: Mode| if st.mode == m { 1.0 } else { 0.0 };
    let w_orb = if reduced { 0.0 } else { layer_k(Layer::Orbits) * (to_w(Mode::Synergy) + to_w(Mode::Elements)) };
    let w_orb_draw = if reduced { 0.0 } else { layer_k(Layer::Orbits) * (mode_w(Mode::Synergy) + mode_w(Mode::Elements)).min(1.0) };
    // Em Elementos o buraco negro ocupa o centro (é ele que os aglomerados orbitam).
    let hole_center = mode_w(Mode::Elements);
    // Pesos dos passes de órbita (calculados aqui: o bloco das órbitas escreve em `st`).
    let k_orb = if reduced { 0.0 } else { layer_k(Layer::Orbits) };
    let (w_orb_sky, w_orb_el) = (k_orb * to_w(Mode::Synergy), k_orb * to_w(Mode::Elements));
    // Convocações: o sulco com a onda dos tiros e a legenda, no mesmo mapa (anda com zoom e arrasto).
    let w_gx = mode_w(Mode::Galaxy);
    let gx_glows = galaxy::under(&p, &gxl, w_gx, aspect, &|u| to_screen(world_of(u)), zoom, (!reduced).then_some(now));

    laps.lap("céu · decoração");
    // --- Buraco negro ---
    // Quem não tem laço nenhum nos guias (ninguém leva para o time) e quem você jogou nele orbitam
    // o disco de acreção, num canto do arranjo longe das estrelas. Entrar é uma espiral; o
    // resgate (clique) devolve a estrela ao lugar dela pelo caminho inverso.
    // Sem nenhum laço no grafo (guias não sincronizados, como na web, onde o servidor deles bloqueia
    // o navegador) não há como saber quem ficou de fora: ninguém é esquecido.
    let forgotten = |id: u32| !graph.edges.is_empty() && graph.neighbors(id).is_empty() && !st.rescued.contains(&id);
    let in_hole: Vec<usize> = if w_bh > 0.01 { stars.iter().enumerate().filter(|(_, s)| st.swallowed.contains(&s.r.id) || forgotten(s.r.id)).map(|(i, _)| i).collect() } else { vec![] };
    let hole_u = {
        // Canto mais vazio do arranjo atual (o de destino, para não pular no meio do voo).
        let free = |u: Pos2| stars.iter().enumerate().filter(|(i, _)| !in_hole.contains(i)).map(|(_, s)| unit_in(st.mode, s).distance(u)).fold(f32::MAX, f32::min);
        let corner = [pos2(0.05, 0.93), pos2(0.95, 0.93), pos2(0.95, 0.07), pos2(0.05, 0.07)].into_iter().max_by(|a, b| free(*a).total_cmp(&free(*b))).unwrap_or(pos2(0.95, 0.93));
        // Em Elementos ele desliza do canto para o centro (e volta), junto com o voo do arranjo.
        corner.lerp(pos2(0.5, 0.5), smooth(hole_center))
    };
    let hole = to_screen(world_of(hole_u));
    let hr = (12.0 * zoom.sqrt()).clamp(9.0, 24.0);
    let orbit = |k: usize, m: usize, id: u32| -> Pos2 {
        let ring = (k % 3) as f32;
        let rr = hr * (2.2 + 0.9 * ring);
        let w = if reduced { 0.0 } else { 0.45 / (1.0 + 0.6 * ring) };
        let a = k as f32 / m.max(1) as f32 * TAU + Rng::new(id as u64 + 11).next() * 0.7 + now * w;
        hole + vec2(a.cos() * rr, a.sin() * rr * 0.42)
    };
    st.hole_anim.retain(|_, (t0, _)| t_now - *t0 < 1.3);
    let spiral = |from: Pos2, to: Pos2, k: f32| -> Pos2 {
        let e = smooth(k);
        let d = to - from;
        from + d * e + vec2(-d.y, d.x).normalized() * (PI * e).sin() * 0.18 * d.length()
    };
    for (k, &i) in in_hole.iter().enumerate() {
        let id = stars[i].r.id;
        let target = orbit(k, in_hole.len(), id);
        let pos = match st.hole_anim.get(&id) {
            // Solta perto do buraco: entra em espiral de fora do disco até a órbita.
            Some((t0, true)) => spiral(hole + (target - hole) * 2.2, target, ((t_now - t0) / 1.1) as f32),
            _ => target,
        };
        screen[i] = screen[i].lerp(pos, w_bh);
    }
    // Resgatadas voltando para o lugar.
    for (id, (t0, entering)) in st.hole_anim.iter() {
        if !*entering {
            if let Some(i) = idx_of(*id).filter(|i| !in_hole.contains(i)) {
                let from = orbit(0, 1, *id);
                screen[i] = spiral(from, screen[i], ((t_now - t0) / 1.1) as f32);
            }
        }
    }
    if !st.hole_anim.is_empty() {
        ui.ctx().request_repaint();
    }
    laps.lap("céu · buraco negro");
    // --- Órbitas: no Céu, os membros de cada constelação giram em volta da estrela do centro,
    // com a velocidade de Kepler (ω ∝ r^-1,5: os de perto mais rápidos). A fase acumula só com a
    // camada ligada; desligando, as estrelas voltam suavemente ao lugar do arranjo.
    // Dois níveis, como um sistema de verdade: (1) os membros giram em volta da estrela-guia da
    // constelação; (2) cada constelação inteira (e cada estrela solta) gira em volta do núcleo
    // Tethys, no centro do céu, numa elipse do formato da tela. Kepler nos dois: ω ∝ r^-1,5.
    let core = to_screen(world_of(pos2(0.5, 0.5)));
    let squash = (plot.width() / plot.height().max(1.0)).max(1.0);
    // Centro de cada grupo na tela (já na posição final), cor e raio do grupo.
    let mut tracks: Vec<(Pos2, Color32, f32)> = vec![];
    if w_orb > 0.001 {
        // Convocação e volta da ficha congelam o céu: a estrela fica parada sob a câmera.
        if st.warp.is_none() && st.ret.is_none() {
            // Velocidade escolhida no menu Camadas; a troca acelera suave (sem tranco).
            let target = ORBIT_SPEEDS[(st.orbit_speed as usize).min(ORBIT_SPEEDS.len() - 1)].0;
            let speed = ui.ctx().animate_value_with_time(egui::Id::unique("sky_orbit_speed"), target, 0.8);
            st.orbit_t += dt as f64 * w_orb as f64 * speed as f64;
        }
        let phase = st.orbit_t as f32;
        let held = |i: usize| in_hole.contains(&i) || st.drag_star == Some(stars[i].r.id);
        let mut done = vec![false; stars.len()];
        let mut shifts: Vec<(Pos2, Vec2)> = vec![];
        // Grupo de cada deslocamento em `shifts` (mesma ordem).
        let mut shift_g: Vec<usize> = vec![];
        // Gira `q` em volta de `c` por `ang`, numa elipse achatada por `sq` (x / sq).
        let spin = |q: Pos2, c: Pos2, ang: f32, sq: f32| -> Pos2 {
            let d = q - c;
            let (s, co) = ang.sin_cos();
            let (x, y) = (d.x / sq, d.y);
            c + vec2((x * co - y * s) * sq, x * s + y * co)
        };
        // Grupos que orbitam, por arranjo: no Céu, as constelações; em Elementos, um aglomerado
        // por elemento (guia = a estrela mais perto do centro do aglomerado, o miolo da espiral).
        // Na troca de arranjo, os dois passes se misturam pelo peso de cada um: nada salta.
        let sky_groups: Vec<(u32, Vec<u32>, Color32)> =
            graph.groups.iter().enumerate().map(|(g, (h, m, _))| (*h, m.clone(), CONSTELLATION[g % CONSTELLATION.len()])).collect();
        let el_groups: Vec<(u32, Vec<u32>, Color32)> = {
            let mut by: Vec<(u32, Vec<usize>)> = vec![];
            for (i, s) in stars.iter().enumerate() {
                match by.iter_mut().find(|(e, _)| *e == s.r.element_id) {
                    Some((_, v)) => v.push(i),
                    None => by.push((s.r.element_id, vec![i])),
                }
            }
            by.into_iter()
                .filter(|(_, v)| v.len() >= 2)
                .filter_map(|(_, v)| {
                    let c = v.iter().fold(Vec2::ZERO, |a, i| a + unit_in(Mode::Elements, &stars[*i]).to_vec2()) / v.len() as f32;
                    let hub = *v.iter().min_by(|a, b| (unit_in(Mode::Elements, &stars[**a]).to_vec2() - c).length().total_cmp(&(unit_in(Mode::Elements, &stars[**b]).to_vec2() - c).length()))?;
                    Some((stars[hub].r.id, v.iter().map(|i| stars[*i].r.id).collect(), stars[hub].color))
                })
                .collect()
        };
        let passes = [(sky_groups, w_orb_sky), (el_groups, w_orb_el)];
        let main_pass = if w_orb_el > w_orb_sky { 1 } else { 0 };
        for (pi, (groups, w)) in passes.iter().enumerate() {
            let w = *w;
            if w <= 0.001 {
                continue;
            }
            for (g, (hub, members, _)) in groups.iter().enumerate() {
                let Some(hi) = idx_of(*hub).filter(|i| !held(*i)) else { continue };
                // (1) a figura balança em volta da guia como um corpo rígido (todos os membros com
                // o mesmo ângulo: a forma nunca muda). É uma oscilação de poucos graus, não um giro
                // contínuo: girar sem parar fazia constelações grandes (Huanglong) varrerem as
                // vizinhas. Fase própria por grupo, para não balançarem em uníssono.
                let sway = 0.16 * (phase * 0.035 + g as f32 * 1.7).sin() * if g % 2 == 0 { 1.0 } else { -1.0 };
                for m in members.iter().filter(|m| *m != hub) {
                    let Some(i) = idx_of(*m).filter(|i| !held(*i)) else { continue };
                    let rot = spin(screen[i], screen[hi], sway, 1.0);
                    screen[i] = screen[i].lerp(rot, w);
                }
                // (2) o grupo inteiro em volta do centro, com o MESMO ângulo para todos: o céu gira
                // como um disco. Kepler (cada raio na sua velocidade) fazia as de dentro alcançarem
                // e atravessarem as de fora com o tempo; assim a distância entre constelações nunca
                // muda. Uma volta a cada ~10 min.
                let ang = phase * 0.0105;
                let before = screen[hi];
                let after = spin(before, core, ang, squash);
                let shift = (after - before) * w;
                for m in members.iter() {
                    if let Some(i) = idx_of(*m).filter(|i| !held(*i)) {
                        screen[i] += shift;
                        done[i] = true;
                    }
                }
                if pi == main_pass {
                    shifts.push((units[hi], shift));
                    shift_g.push(g);
                }
            }
        }
        // (3) Constelações nunca se encostam. A elipse da órbita aproxima do centro quem passa em
        // cima ou embaixo, mas o tamanho da constelação não encolhe junto. Cada uma vira um disco
        // (estrelas, emblema e o nome embaixo) e os discos se empurram até sobrar folga; o peso é
        // o número de estrelas, então a grande do centro quase não se mexe. Só depende das
        // posições do quadro, então o movimento segue contínuo.
        let w_main = passes[main_pass].1;
        let pass_is_sky = main_pass == 0;
        let w_con_orb = if pass_is_sky { w_con } else { 0.0 };
        let disks: Vec<(usize, Vec<usize>, Pos2, f32, f32)> = passes[main_pass]
            .0
            .iter()
            .enumerate()
            .filter_map(|(g, (_, members, _))| {
                let ids: Vec<usize> = members.iter().filter_map(|m| idx_of(*m)).filter(|i| !held(*i)).collect();
                if ids.len() < 2 {
                    return None;
                }
                let c = (ids.iter().fold(Vec2::ZERO, |a, i| a + screen[*i].to_vec2()) / ids.len() as f32).to_pos2();
                // Raio = estrela mais longe + o tamanho dela na tela: acompanha o zoom (de longe e
                // de perto a folga tem a mesma proporção, sem pixels fixos).
                let r_stars = ids.iter().map(|i| screen[*i].distance(c) + stars[*i].size * zoom.sqrt().clamp(0.8, 2.4)).fold(0.0, f32::max);
                // Com a camada Constelações, o disco é o que se vê: emblema, nome no arco (raio
                // `paint_arc_name`) e a etiqueta embaixo. Sem isso as estrelas não se tocavam, mas
                // os desenhos se cobriam; sem a camada, vale só o disco das estrelas. Mistura pelo
                // peso da camada: ligar e desligar não dá salto.
                let r_fig = (pass_is_sky && g < graph.figures.len())
                    .then(|| graph.figures[g].as_ref())
                    .flatten()
                    .and_then(|f| {
                        let at: Vec<(Pos2, Pos2)> = graph.groups[g].1.iter().filter_map(|m| Some((*f.at.get(m)?, screen[idx_of(*m)?]))).collect();
                        let fit = figure_fit(&at)?;
                        Some(fit.map(vec2(0.5, 0.5)).distance(c) + fit.side() * 0.56 + 22.0)
                    })
                    .unwrap_or(0.0);
                let r_seen = r_stars.max(r_fig) + 18.0;
                let r = r_stars + (r_seen - r_stars) * w_con_orb;
                let mass = ids.len() as f32;
                Some((g, ids, c, r, mass))
            })
            .collect();
        laps.lap("céu · órb: giro+discos");
        let mut push = vec![Vec2::ZERO; disks.len()];
        for _ in 0..8 {
            let mut moved = false;
            for a in 0..disks.len() {
                for b in a + 1..disks.len() {
                    let (ca, cb) = (disks[a].2 + push[a], disks[b].2 + push[b]);
                    // Podem se encostar de leve (as bordas das figuras se tocam), nunca se cobrir.
                    let need = (disks[a].3 + disks[b].3) * DISK_TOUCH;
                    let d = cb - ca;
                    let len = d.length();
                    if len >= need {
                        continue;
                    }
                    let dir = if len > 0.01 { d / len } else { vec2(1.0, 0.0) };
                    let (ma, mb) = (disks[a].4, disks[b].4);
                    let over = (need - len) * 0.5;
                    push[a] -= dir * over * 2.0 * mb / (ma + mb);
                    push[b] += dir * over * 2.0 * ma / (ma + mb);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        for ((g, ids, ..), off) in disks.iter().zip(&push) {
            let off = *off * w_main;
            for i in ids {
                screen[*i] += off;
            }
            if let Some(k) = shift_g.iter().position(|x| x == g) {
                shifts[k].1 += off;
            }
        }
        // Estrelas soltas não têm órbita própria (velocidade diferente = atravessar as vizinhas):
        // viajam como satélites da constelação mais próxima, com o mesmo deslocamento dela.
        for i in (0..stars.len()).filter(|i| !done[*i] && !held(*i)) {
            let near = shifts.iter().min_by(|a, b| (a.0 - units[i]).length().total_cmp(&(b.0 - units[i]).length()));
            match near {
                Some((_, shift)) => screen[i] += *shift,
                None => {
                    let rot = spin(screen[i], core, phase * 0.0105, squash);
                    screen[i] = screen[i].lerp(rot, w_orb);
                }
            }
        }
        // A elipse da órbita achata as distâncias num sentido; um passe de separação garante que
        // dois ícones nunca ocupem o mesmo lugar (empurra os dois pela metade da sobreposição).
        let scale = zoom.sqrt().clamp(0.8, 2.4);
        let free: Vec<usize> = (0..stars.len()).filter(|i| !held(*i)).collect();
        for _ in 0..4 {
            let mut moved = false;
            for (a, &i) in free.iter().enumerate() {
                for &j in &free[a + 1..] {
                    // Folga de respiro: estrelas não encostam nem no brilho da vizinha.
                    let need = (stars[i].size + stars[j].size) * scale + 14.0;
                    let d = screen[j] - screen[i];
                    let len = d.length();
                    if len >= need {
                        continue;
                    }
                    let dir = if len > 0.01 { d / len } else { vec2(((i * 7 + j) as f32).cos(), ((i * 7 + j) as f32).sin()) };
                    let push = dir * ((need - len) * 0.5 * w_orb);
                    screen[i] -= push;
                    screen[j] += push;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        // Zona proibida da singularidade: ninguém fica em cima do buraco negro central (a elipse
        // segue o disco, mais larga que alta); quem cai dentro é empurrado para a borda.
        for &i in &free {
            let d = screen[i] - core;
            let (ex, ey) = (64.0 + stars[i].size * scale, 34.0 + stars[i].size * scale);
            let k = ((d.x / ex).powi(2) + (d.y / ey).powi(2)).sqrt();
            if k < 1.0 {
                let dir = if d.length() > 0.5 { d } else { vec2(1.0, -0.4) };
                let kk = ((dir.x / ex).powi(2) + (dir.y / ey).powi(2)).sqrt().max(1e-4);
                let edge = core + dir / kk;
                screen[i] = screen[i].lerp(edge, w_orb);
            }
        }
        // Trilhos: medidos onde cada grupo FICOU (depois do empurrão entre discos e da separação),
        // não na estrela-guia antes disso. Antes o trilho passava ao lado da constelação.
        for (_, members, col) in passes[main_pass].0.iter() {
            let ids: Vec<usize> = members.iter().filter_map(|m| idx_of(*m)).filter(|i| !held(*i)).collect();
            if ids.is_empty() {
                continue;
            }
            let c = (ids.iter().fold(Vec2::ZERO, |a, i| a + screen[*i].to_vec2()) / ids.len() as f32).to_pos2();
            let spread = ids.iter().map(|i| screen[*i].distance(c)).fold(0.0, f32::max) + 18.0 * zoom.sqrt();
            tracks.push((c, *col, spread));
        }
        crate::motion::ambient(ui.ctx(), 33);
    }
    // Voo entre arranjos: de onde a estrela estava (retrato na troca) até onde ela está agora no
    // arranjo novo, com um arco leve para cima. Escalonado pelo `delay` de cada estrela.
    if mk < 1.0 {
        for (i, s) in stars.iter().enumerate() {
            let ks = fly_k(s);
            let a = fly_from(s);
            let lift = (ks * PI).sin() * -0.03 * plot.height() * zoom;
            screen[i] = to_screen(world_of(a)).lerp(screen[i], ks) + vec2(0.0, lift);
            units[i] = a.lerp(units[i], ks);
        }
    }
    // Retrato do quadro (antes da lente do buraco negro, que é refeita a cada quadro).
    st.last_u.clear();
    for (i, s) in stars.iter().enumerate() {
        let w = c0 + (screen[i] - c0 - pan) / zoom;
        st.last_u.insert(s.r.id, ((w - plot.min) / plot.size()).to_pos2());
    }
    // Câmera presa ao foco: o alvo é onde a estrela está AGORA (depois das órbitas), não a
    // posição fixa do arranjo — senão o zoom mira um lugar de onde a constelação já saiu.
    if let Some((id, off)) = st.follow {
        match idx_of(id) {
            Some(i) if w_orb > 0.001 => {
                let target = screen[i] + off * plot.size() * zoom;
                st.pan_t = st.pan + (c0 - target);
            }
            Some(_) => {}
            None => st.follow = None,
        }
    }
    // --- Profundidade: paralaxe no arrasto e o plano inclinado (ver `depth`) ---
    // Tudo depois daqui (constelações, teia, rótulos, hit-test) lê `screen` já projetado.
    if st.depth.step(pan, dt, reduced) {
        ui.ctx().request_repaint();
    }
    let (tilt, focal) = (st.depth.tilt, plot.height() * 1.4);
    let par = if tiltable { st.depth.par } else { Vec2::ZERO };
    let lift_px = plot.height() * 0.12 * zoom.sqrt();
    let plane = |q: Pos2| depth::foot(q, c0, tilt, focal);
    if tilt > 1e-4 || par != Vec2::ZERO {
        let tk = (tilt / depth::MAX_TILT).clamp(0.0, 1.0);
        let on = |s: &Star| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && (st.rarity == 0 || s.r.rarity == st.rarity);
        for (i, s) in stars.iter_mut().enumerate() {
            let z = graph.height.get(&s.r.id).copied().unwrap_or(0.0);
            let q = screen[i] + par * (z - 0.5);
            let (pt, k) = depth::project(q, z * lift_px, c0, tilt, focal);
            // Haste fina do chão até a estrela: a altura se lê sem legenda.
            if tk > 0.02 && z > 0.02 && on(s) && rect.contains(pt) {
                let ft = plane(q);
                p.line_segment([ft, pt], Stroke::new(1.0, with_alpha(s.color, 0.38 * tk)));
                p.circle_filled(ft, 1.4, with_alpha(s.color, 0.5 * tk));
            }
            screen[i] = pt;
            s.size *= k;
        }
    }
    // O buraco negro fica no chão do plano (desenho e alvo de soltar a estrela).
    let hole = plane(hole);
    // Zoom infinito: qual estrela vira sistema (a selecionada, a de antes ou a mais perto do mouse).
    // A partir de 4× a estrela do mergulho já é escolhida (a mais perto do mouse, no quadro); com
    // o sistema aparecendo (8×), ela fica presa e a câmera a traz para o meio uma vez.
    let w_sys = system::weight(zoom);
    if zoom >= system::PRELOCK {
        let cands: Vec<(u32, Pos2)> = stars
            .iter()
            .zip(&screen)
            .filter(|(s, q)| plot.contains(**q) && !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && (st.rarity == 0 || s.r.rarity == st.rarity))
            .map(|(s, q)| (s.r.id, *q))
            .collect();
        let exists = |id: u32| idx_of(id).is_some();
        let at = ptr.unwrap_or(c0);
        // Antes do sistema: a mais perto do mouse, trocando livremente; num trecho vazio, fica a
        // última. Com o sistema aparecendo: presa.
        let id = if w_sys > 0.0 { system::choose(st.sel, st.sys.id, &cands, exists, at) } else { system::choose(st.sel, None, &cands, exists, at).or(st.sys.id.filter(|id| exists(*id))) };
        if id != st.sys.id {
            st.sys.pick = None;
            st.sys.centered = false;
            st.sys.u_prev = None;
        }
        st.sys.id = id;
        match id.and_then(idx_of).filter(|_| w_sys > 0.0) {
            Some(i) => {
                // Posição da estrela sem a câmera; o pan-alvo vale no zoom-alvo (no meio do gesto,
                // o zoom do quadro ainda está a caminho dele).
                let u = (screen[i] - c0 - pan) / zoom;
                if !st.sys.centered {
                    st.pan_t = -u * st.zoom_t;
                    st.fling = Vec2::ZERO;
                    st.follow = None;
                    st.sys.centered = true;
                } else if let Some(up) = st.sys.u_prev {
                    st.pan_t -= (u - up) * st.zoom_t;
                }
                st.sys.u_prev = Some(u);
            }
            None => st.sys.u_prev = None,
        }
    } else {
        st.sys.id = None;
        st.sys.pick = None;
        st.sys.centered = false;
        st.sys.u_prev = None;
    }
    // Singularidade central (buraco negro supermassivo) e os trilhos das órbitas em volta dela.
    if w_orb_draw > 0.01 {
        let a = w_orb_draw;
        // Cada grupo deixa uma esteira atrás de si, no sentido do giro: começa na borda do grupo
        // (nunca atravessa as estrelas dele) e some aos poucos. O anel inteiro fica só sugerido,
        // pontilhado e bem fraco; anéis de raio quase igual se fundem num só.
        let ell = |r: f32, t: f32| plane(core + vec2(t.cos() * r * squash, t.sin() * r));
        let mut rings: Vec<f32> = vec![];
        laps.lap("céu · órb: empurrão+separação");
        for (c, col, spread) in &tracks {
            let d = *c - core;
            let r = (d.x / squash).hypot(d.y);
            if r < 30.0 {
                continue;
            }
            let a0 = d.y.atan2(d.x / squash);
            if !rings.iter().any(|x| (x - r).abs() < 10.0) {
                rings.push(r);
                let pts: Vec<Pos2> = (0..=120).map(|j| ell(r, j as f32 / 120.0 * TAU)).collect();
                p.extend(egui::Shape::dashed_line(&pts, Stroke::new(0.7, with_alpha(STAR, 0.045 * a)), 1.5, 9.0));
            }
            let gap = (spread / r).min(1.2);
            let span = 0.9_f32;
            let n = 40;
            for j in 0..n {
                let u0 = j as f32 / n as f32;
                let u1 = (j + 1) as f32 / n as f32;
                let t0 = a0 - gap - span * u0;
                let t1 = a0 - gap - span * u1;
                let fade = (1.0 - u0).powf(1.6);
                p.line_segment([ell(r, t0), ell(r, t1)], Stroke::new(0.6 + 1.2 * fade, with_alpha(*col, 0.38 * fade * a)));
            }
        }
        let tt = if reduced { 0.0 } else { now };
        // Em Elementos, com a camada Buraco negro, o próprio buraco negro (o de engolir) é o
        // centro: a singularidade decorativa some para não haver dois.
        let sa = a * (1.0 - smooth(hole_center) * w_bh);
        if sa > 0.01 {
            core_singularity(&p, plane(core), sa, tt);
        }
        let hit = Rect::from_center_size(core, Vec2::splat(44.0));
        let cresp = ui.interact(hit, egui::Id::unique("sky_tethys_core"), Sense::click());
        if cresp.hovered() && sa > 0.01 {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if cresp
            .on_hover_text("Singularidade central\nO buraco negro supermassivo no centro do Céu: cada constelação gira em volta dele e, dentro dela, as estrelas giram em volta da estrela-guia (velocidade de Kepler: as de perto mais rápido). Estrelas soltas acompanham a constelação mais próxima. Camada Órbitas desliga.\n\n• Clique: minijogo \"Quem é essa estrela?\"")
            .clicked()
            && sa > 0.01
        {
            st.game = Some(games::Game::new(games::Kind::Quiz, core, t_now, lib));
        }
    }
    // Com o buraco negro ligado, ele pesa: (1) lente fraca permanente — as estrelas perto do
    // horizonte se afastam um pouco e giram de leve em volta dele (arrasto de referencial);
    // (2) quem entra é esticado (espaguetificação) e o buraco solta dois jatos relativísticos;
    // (3) duplo clique nele ejeta todo mundo de volta, com onda de choque; (4) passar o mouse
    // mostra o nome de quem orbita o disco.
    if w_bh > 0.01 {
        let reach = hr * 9.0;
        for i in (0..screen.len()).filter(|i| !in_hole.contains(i) && st.drag_star != Some(stars[*i].r.id)) {
            let d = screen[i] - hole;
            let dist = d.length().max(1.0);
            if dist < reach {
                let fall = 1.0 - dist / reach;
                let n = d / dist;
                let push = (hr * hr * 2.2 / dist).min(hr * 1.4) * fall * w_bh;
                let swirl = vec2(-n.y, n.x) * hr * 0.9 * fall * fall * w_bh;
                screen[i] += n * push + swirl;
            }
        }
        // Jatos e esticamento de quem está entrando.
        let mut jet = 0.0f32;
        for (k, &i) in in_hole.iter().enumerate() {
            let id = stars[i].r.id;
            if let Some((t0, true)) = st.hole_anim.get(&id) {
                let kk = ((t_now - t0) / 1.1) as f32;
                jet = jet.max((1.0 - (kk - 0.6).abs() / 0.5).clamp(0.0, 1.0));
                let target = orbit(k, in_hole.len(), id);
                let from = hole + (target - hole) * 2.2;
                let tail: Vec<Pos2> = (0..10).map(|j| spiral(from, target, (kk - j as f32 * 0.03).max(0.0))).collect();
                p.add(egui::Shape::line(tail, Stroke::new(2.0, with_alpha(mix(stars[i].color, HOLE, 0.5), 0.5 * (1.0 - kk).max(0.0)))));
            }
        }
        if jet > 0.0 {
            for s in [-1.0f32, 1.0] {
                let tip = hole + vec2(0.0, s * hr * (6.0 + 10.0 * jet));
                p.line_segment([hole, tip], Stroke::new(5.0 * jet, with_alpha(mix(HOLE, STAR, 0.6), 0.12 * jet)));
                p.line_segment([hole, tip], Stroke::new(1.4, with_alpha(STAR, 0.7 * jet)));
                radial(&p, tip, Vec2::splat(26.0 * jet), with_alpha(HOLE, 0.35 * jet));
            }
            ui.ctx().request_repaint();
        }
        // Onda de choque da ejeção.
        if let Some(t0) = st.hole_burst {
            let k = ((t_now - t0) / 0.9) as f32;
            if k < 1.0 {
                p.circle_stroke(hole, hr * (1.5 + 14.0 * ease_out(k)), Stroke::new(2.0 * (1.0 - k), with_alpha(mix(HOLE, STAR, 0.5), 0.8 * (1.0 - k))));
                radial(&p, hole, Vec2::splat(hr * (4.0 + 10.0 * k)), with_alpha(HOLE, 0.25 * (1.0 - k)));
                ui.ctx().request_repaint();
            } else {
                st.hole_burst = None;
            }
        }
    }
    let mut hole_hover = false;
    // Lugar do nome do buraco negro (os nomes das constelações desviam dele).
    let mut hole_label: Option<Rect> = None;
    if w_bh > 0.01 {
        paint_black_hole(&p, hole, hr, w_bh, if reduced { 0.0 } else { now }, st.drag_star.is_some());
        let n_in = in_hole.len();
        let g = p.layout_no_wrap(if n_in == 0 { "buraco negro".to_string() } else { format!("buraco negro · {n_in}") }, FontId::proportional(FS_LABEL - 2.0), with_alpha(mix(FAINT, HOLE, 0.35), 0.85 * w_bh));
        // Embaixo, em cima ou dos lados: o lado com menos estrelas por perto (antes ficava
        // sempre embaixo, em cima da constelação vizinha).
        let sz = g.size();
        let off = hr * 1.6 + 12.0;
        let cands = [
            Rect::from_center_size(hole + vec2(0.0, off + sz.y / 2.0), sz),
            Rect::from_center_size(hole - vec2(0.0, off + sz.y / 2.0), sz),
            Rect::from_center_size(hole + vec2(off + sz.x / 2.0, 0.0), sz),
            Rect::from_center_size(hole - vec2(off + sz.x / 2.0, 0.0), sz),
        ];
        let crowd = |r: &Rect| screen.iter().enumerate().filter(|(i, q)| !in_hole.contains(i) && r.expand(18.0).contains(**q)).count() + usize::from(!rect.shrink(4.0).contains_rect(*r)) * 100;
        // Só troca de lado com folga (senão, com as estrelas girando, o nome pularia de lado).
        let best = (0..4).min_by_key(|k| crowd(&cands[*k])).unwrap_or(0);
        if crowd(&cands[best]) + 1 < crowd(&cands[st.hole_side.min(3)]) {
            st.hole_side = best;
        }
        let lr = cands[st.hole_side.min(3)];
        p.galley(lr.min, g, STAR);
        hole_label = Some(lr);
        // Só o horizonte é alvo (as estrelas do disco continuam clicáveis para o resgate).
        let core_r = Rect::from_center_size(hole, Vec2::splat(hr * 2.4));
        let hresp = ui.interact(core_r, egui::Id::unique("sky_black_hole"), Sense::click());
        hole_hover = ptr.is_some_and(|q| q.distance(hole) < hr * 4.5);
        if hresp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Clique simples abre o minijogo; espera um instante para ver se não é o duplo (ejetar).
        if hresp.clicked() && !hresp.double_clicked() {
            st.hole_click = Some((t_now, hole));
        }
        if hresp.double_clicked() {
            st.hole_click = None;
        }
        if let Some((t0, at)) = st.hole_click {
            if t_now - t0 > 0.32 {
                st.hole_click = None;
                st.game = Some(games::Game::new(games::Kind::Orbit, at, t_now, lib));
            } else {
                ui.ctx().request_repaint();
            }
        }
        if hresp.double_clicked() && !in_hole.is_empty() {
            for &i in &in_hole {
                let id = stars[i].r.id;
                if !st.swallowed.contains(&id) && !st.rescued.contains(&id) {
                    st.rescued.push(id);
                }
                st.hole_anim.insert(id, (t_now, false));
            }
            st.swallowed.clear();
            st.hole_burst = Some(t_now);
        }
        hresp.on_hover_text(format!(
            "Buraco negro · {} no disco\n\nOrbitam aqui quem não tem laço nos guias (ninguém leva para o time) e quem você arrastou até ele. Perto do horizonte a luz das outras estrelas se curva.\n\n• Clique no buraco: minijogo \"Pôr em órbita\".\n• Arraste uma estrela até ele: ela entra em espiral (e o buraco solta jatos).\n• Clique numa estrela do disco: resgata.\n• Duplo clique no buraco: ejeta todas de volta.\n• Segure B: lente gravitacional no cursor.",
            in_hole.len()
        ));
        if !reduced {
            crate::motion::ambient(ui.ctx(), 33);
        }
    }
    // Céu vivo: Via Láctea (faixa diagonal de névoa, com paralaxe leve).
    if w_amb > 0.01 {
        let a0 = pos2(rect.left() - 80.0, rect.bottom() - rect.height() * 0.1);
        let a1 = pos2(rect.right() + 80.0, rect.top() + rect.height() * 0.15);
        let mut rg = Rng::new(404);
        for j in 0..30 {
            let t = j as f32 / 29.0;
            let q = a0.lerp(a1, t) + vec2(0.0, (rg.next() - 0.5) * 110.0) + pan * 0.2;
            radial(&p, q, Vec2::splat(150.0 + 140.0 * rg.next()), with_alpha(mix(SYN, STAR, 0.4), 0.022 * w_amb));
        }
        aurora(&p, rect, pan, if reduced { 0.0 } else { now }, w_amb);
        if !reduced {
            crate::motion::ambient(ui.ctx(), 40);
        }
    }
    // Estrela cadente (Céu vivo): de tempos em tempos um meteoro cruza o céu e cai numa estrela
    // de verdade; ela acende e mostra quem é. Uma forma de topar com alguém que você não abre há
    // tempos. Só com o céu em repouso (nada selecionado).
    if w_amb > 0.9 && !reduced && st.warp.is_none() && st.ret.is_none() && (st.sel.is_none() || st.meteor.is_some()) {
        if st.meteor.is_none() && t_now > st.next_meteor {
            let mut rg = Rng::new((t_now * 1000.0) as u64);
            let cand: Vec<usize> = stars.iter().enumerate().filter(|(i, s)| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && rect.shrink(60.0).contains(screen[*i])).map(|(i, _)| i).collect();
            if !cand.is_empty() {
                let i = cand[((rg.next() * cand.len() as f32) as usize).min(cand.len() - 1)];
                let ang = -2.4 + rg.next() * 0.8;
                st.meteor = Some((t_now, pos2(ang.cos(), ang.sin()), stars[i].r.id));
            }
            st.next_meteor = t_now + 9.0 + 9.0 * Rng::new(t_now as u64 + 7).next() as f64;
        }
        if let Some((t0, dir, mid)) = st.meteor {
            let k = (t_now - t0) as f32;
            match idx_of(mid) {
                Some(i) if k < 4.2 => {
                    let to = screen[i];
                    let col = stars[i].color;
                    let from = to - dir.to_vec2() * -420.0;
                    let kt = (k / 0.9).min(1.0);
                    let kt = kt * kt;
                    if kt < 1.0 {
                        for j in 0..16 {
                            let t = (kt - j as f32 * 0.025).max(0.0);
                            let q = from.lerp(to, t);
                            p.circle_filled(q, 2.4 * (1.0 - j as f32 / 18.0), with_alpha(if j < 2 { STAR } else { col }, 0.85 * (1.0 - j as f32 / 16.0)));
                        }
                        radial(&p, from.lerp(to, kt), Vec2::splat(30.0), with_alpha(col, 0.5));
                    } else {
                        let ka = ((k - 0.9) / 0.8).min(1.0);
                        p.circle_stroke(to, 6.0 + 60.0 * ease_out(ka), Stroke::new(1.5 * (1.0 - ka), with_alpha(mix(col, STAR, 0.5), 0.9 * (1.0 - ka))));
                        let la = ((k - 0.9) / 0.25).min(1.0) * (1.0 - ((k - 3.6) / 0.6).clamp(0.0, 1.0));
                        radial(&p, to, Vec2::splat(46.0), with_alpha(col, 0.35 * la));
                        let txt = format!("estrela cadente · {}", loc(&stars[i].r.name));
                        let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(STAR, la));
                        let br = Rect::from_center_size(pos2(to.x, to.y + 26.0), g.size() + vec2(16.0, 8.0));
                        p.rect(br, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.85 * la), Stroke::new(1.0, with_alpha(col, 0.6 * la)), egui::StrokeKind::Inside);
                        p.galley(br.min + vec2(8.0, 4.0), g, STAR);
                    }
                    ui.ctx().request_repaint();
                }
                _ => st.meteor = None,
            }
        }
    }
    if w_tl > 0.01 {
        for (i, e) in els.iter().enumerate() {
            let y = to_screen(world_of(pos2(0.5, (i as f32 + 0.5) / ne))).y;
            let x0 = to_screen(world_of(pos2(0.0, 0.0))).x - 30.0;
            let x1 = to_screen(world_of(pos2(1.0, 0.0))).x + 30.0;
            p.hline(x0..=x1, y, Stroke::new(1.0, with_alpha(element_color(&e.key), 0.08 * w_tl)));
            let lx = (x0 - 8.0).max(rect.left() + 12.0);
            if let Some(icon) = &e.icon {
                super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(lx - 8.0, y), Vec2::splat(14.0)), with_alpha(Color32::WHITE, 0.6 * w_tl));
            }
        }
        let a0 = to_screen(world_of(pos2(0.0, 1.0)));
        let a1 = to_screen(world_of(pos2(1.0, 1.0)));
        let ay = a0.y + 26.0;
        p.line_segment([pos2(a0.x, ay), pos2(a1.x, ay)], Stroke::new(1.0, with_alpha(LINE_STRONG, 0.6 * w_tl)));
        let first = order.first().map(|r| loc(&r.name)).unwrap_or("—");
        let last = order.last().map(|r| loc(&r.name)).unwrap_or("—");
        p.text(pos2(a0.x, ay + 6.0), Align2::LEFT_TOP, format!("← {first}"), FontId::proportional(FS_LABEL), with_alpha(FAINT, w_tl));
        p.text(pos2(a1.x, ay + 6.0), Align2::RIGHT_TOP, format!("{last} · mais recente →"), FontId::proportional(FS_LABEL), with_alpha(FAINT, w_tl));
    }
    // Constelações = facções do jogo, como numa carta celeste: cada uma na sua região do céu,
    // traço curto entre vizinhas (árvore mínima, nunca se cruza), névoa própria e brilho nos
    // membros. Traço mais forte onde os dois também jogam juntos nos guias. O nome da facção vai
    // embaixo do grupo, desenhado depois dos nomes das estrelas e só onde couber. As 3 maiores
    // ganham ✦. Com uma estrela em foco, as outras facções recuam.
    let focus_comm = st.sel.and_then(|id| graph.comm.get(&id).copied());
    laps.lap("céu · órb: trilhos e meio");
    // Constelação em foco: guarda quando entrou, para o emblema se desenhar naquele instante.
    let focus_g = focus_comm.and_then(|fc| graph.groups.iter().position(|(h, _, _)| graph.comm.get(h) == Some(&fc)));
    let clock = ui.input(|i| i.time);
    if st.fig_focus.map(|f| f.0) != focus_g {
        st.fig_focus = focus_g.map(|g| (g, clock));
    }
    // Busca com o nome de uma constelação: ela acende.
    let search_g = region_query(&graph, &st.query);
    // Facções que o Time 1 e o Time 2 da selecionada tocam (Constelações do Sentinela): ficam
    // meio acesas, mostrando de onde o time vem.
    let sentinel_comms: Vec<usize> = if st.on(Layer::Team) {
        let mains: Vec<u32> = st.sel.and_then(|id| cx.store.detail(id)).and_then(|d| d.team.as_ref().map(|t| t.slots.iter().chain(&t.second).map(|s| s.main).collect())).unwrap_or_default();
        mains.iter().filter_map(|m| graph.comm.get(m).copied()).collect()
    } else {
        vec![]
    };
    // (contorno do grupo na tela, estrela-guia, índice do grupo, cor, membros visíveis, top 3, alfa)
    let mut const_labels: Vec<(Rect, u32, usize, Color32, usize, bool, f32)> = vec![];
    // Disco de cada constelação desenhada (centro, raio, cor), para as pontes.
    let mut g_disk: HashMap<usize, (Pos2, f32, Color32)> = HashMap::new();
    // Constelações que já têm o nome escrito em arco sobre o emblema: a etiqueta embaixo não
    // repete o nome, só a contagem (e continua clicável).
    let mut arc_named: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut arc_boxes: Vec<Rect> = vec![];
    // Céu sazonal: a região do Resonator mais recente tinge o fundo (névoa ampla e bem fraca) e
    // respira devagar; perto da constelação dela, um pouco mais forte.
    if let Some((sg, _)) = graph.season.filter(|_| w_con > 0.01) {
        let col = CONSTELLATION[sg % CONSTELLATION.len()];
        let breath = if reduced { 1.0 } else { 0.85 + 0.15 * ((ui.input(|i| i.time) * 0.25) as f32).sin() };
        radial(&p, plot.center(), plot.size() * 0.75, with_alpha(col, 0.045 * w_con * breath));
        let pts: Vec<Pos2> = graph.groups[sg].1.iter().filter_map(|id| idx_of(*id)).map(|i| screen[i]).collect();
        if !pts.is_empty() {
            let c = (pts.iter().fold(Vec2::ZERO, |a, q| a + q.to_vec2()) / pts.len() as f32).to_pos2();
            let reach = pts.iter().map(|q| q.distance(c)).fold(0.0, f32::max);
            radial(&p, c, Vec2::splat(reach * 3.2 + 80.0), with_alpha(col, 0.06 * w_con * breath));
        }
    }
    // Fora do `st` durante o laço (o filtro `on` empresta o `st`); volta no fim.
    let mut bones_cache = std::mem::take(&mut st.bones);
    if w_con > 0.01 {
        let on = |s: &Star| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && (st.rarity == 0 || s.r.rarity == st.rarity);
        for (g, (hub, members, _)) in graph.groups.iter().enumerate() {
            let ids: Vec<usize> = members.iter().filter_map(|id| idx_of(*id)).filter(|i| on(&stars[*i]) && !in_hole.contains(i)).collect();
            if ids.len() < 2 {
                continue;
            }
            let pts: Vec<Pos2> = ids.iter().map(|i| screen[*i]).collect();
            let c = (pts.iter().fold(Vec2::ZERO, |acc, q| acc + q.to_vec2()) / pts.len() as f32).to_pos2();
            let spread = pts.iter().map(|q| q.distance(c)).sum::<f32>() / pts.len() as f32;
            let col = CONSTELLATION[g % CONSTELLATION.len()];
            let mine = focus_comm.is_some_and(|fc| graph.comm.get(hub) == Some(&fc));
            let allied = graph.comm.get(hub).is_some_and(|c| sentinel_comms.contains(c));
            let dim = if (focus_comm.is_none() && sentinel_comms.is_empty()) || mine { 1.0 } else if allied { 0.75 } else { 0.35 };
            let top3 = g < 3;
            let a = w_con * dim;
            // Névoa em duas camadas, centrada no grupo.
            g_disk.insert(g, (c, pts.iter().map(|q| q.distance(c)).fold(0.0, f32::max) + 14.0, col));
            radial(&p, c, Vec2::splat(spread * 2.4 + 40.0), with_alpha(col, 0.05 * a));
            radial(&p, c, Vec2::splat(spread * 1.1 + 16.0), with_alpha(col, 0.045 * a));
            if let Some(f) = graph.figures.get(g).and_then(Option::as_ref) {
                let at: Vec<(Pos2, Pos2)> = ids.iter().filter_map(|i| Some((*f.at.get(&stars[*i].r.id)?, screen[*i]))).collect();
                if let Some(fit) = figure_fit(&at) {
                    let tex = figure_texture(ui.ctx(), cx.store, &f.logo);
                    let lit = mine || search_g == Some(g);
                    paint_figure(ui.ctx(), &p, &f.logo, tex, fit,with_alpha(mix(col, STAR, 0.3), (if lit { 0.2 } else { 0.13 }) * a), 1.0);
                    // Em foco: o emblema se desenha por cima, mais aceso, num giro de ~1,1 s.
                    if let Some((_, t0)) = st.fig_focus.filter(|f| f.0 == g && !reduced) {
                        let t = ((clock - t0) / 1.1) as f32;
                        if t < 1.0 {
                            ui.ctx().request_repaint();
                            paint_figure(ui.ctx(), &p, &f.logo, tex, fit,with_alpha(mix(col, STAR, 0.5), 0.32 * a), ease_out(t.max(0.01)));
                        }
                    }
                    arc_boxes.extend(paint_arc_name(&p, fit, &graph.groups[g].2, with_alpha(mix(col, STAR, 0.45), (if lit { 0.75 } else { 0.42 }) * a)));
                    arc_named.insert(g);
                }
            }
            // Traçado da figura (árvore mínima, calculada uma vez no grafo). Linha fina sempre;
            // onde os dois também jogam juntos nos guias, mais grossa e com brilho. Cada traço
            // para a 7 px das estrelas, como numa carta celeste.
            let la = if mine { 0.62 } else if top3 { 0.45 } else { 0.34 };
            // A árvore é refeita na tela (Prim), então vale em qualquer arranjo e sem cruzar; a
            // força do traço vem do grafo (quem também joga junto).
            let bone_s = |ua: u32, ub: u32| -> f32 {
                graph.bones.get(g).and_then(|b| b.iter().find(|(x, y, _)| (*x == ua && *y == ub) || (*x == ub && *y == ua)).map(|b| b.2)).unwrap_or_else(|| {
                    graph.edges.iter().find(|(x, y, _)| (*x == ua && *y == ub) || (*x == ub && *y == ua)).map_or(0.0, |e| e.2 as f32 / graph.max_w.max(1) as f32)
                })
            };
            // Mesmo traçado do quadro anterior enquanto ele continuar bom (até 4% mais longo
            // que a árvore nova): sem isso, ligações de tamanho quase igual se revezavam e o
            // traço piscava com o movimento das estrelas.
            let key: Vec<u32> = ids.iter().map(|i| stars[*i].r.id).collect();
            let fresh = prim_tree(&pts);
            let span = |t: &[(usize, usize)]| t.iter().map(|(x, y)| pts[*x].distance(pts[*y])).sum::<f32>();
            let keep = bones_cache.get(&g).is_some_and(|(k, t)| *k == key && span(t) <= span(&fresh) * 1.04);
            let tree = if keep {
                bones_cache[&g].1.clone()
            } else {
                bones_cache.insert(g, (key, fresh.clone()));
                fresh
            };
            let mut shapes = vec![];
            for (ia, ib) in tree.into_iter().map(|(a, b)| (ids[a], ids[b])) {
                let s = bone_s(stars[ia].r.id, stars[ib].r.id);
                let (pu, pv) = (screen[ia], screen[ib]);
                let d = pv - pu;
                let len = d.length();
                if len < 18.0 {
                    continue;
                }
                let n = d / len;
                let (q0, q1) = (pu + n * 7.0, pv - n * 7.0);
                let line_c = with_alpha(mix(col, STAR, 0.2), la * a * (0.6 + 0.4 * s.sqrt()));
                if s <= 0.0 {
                    shapes.push(egui::Shape::line_segment([q0, q1], Stroke::new(0.8, line_c)));
                    continue;
                }
                shapes.push(egui::Shape::line_segment([q0, q1], Stroke::new(3.0 + 3.0 * s, with_alpha(col, 0.05 * a))));
                shapes.push(egui::Shape::line_segment([q0, q1], Stroke::new(0.7 + 1.3 * s.sqrt() + if mine { 0.3 } else { 0.0 }, line_c)));
            }
            p.extend(shapes);
            for q in &pts {
                radial(&p, *q, Vec2::splat(if top3 { 20.0 } else { 15.0 }), with_alpha(col, (if top3 { 0.15 } else { 0.10 }) * a));
            }
            // Estrela-nome: quem dá nome ao grupo; se estiver filtrada, a mais central visível.
            let Some(ni) = idx_of(*hub).filter(|i| ids.contains(i)).or_else(|| ids.iter().copied().max_by(|x, y| graph.rank.get(&stars[*x].r.id).copied().unwrap_or(0.0).total_cmp(&graph.rank.get(&stars[*y].r.id).copied().unwrap_or(0.0)))) else { continue };
            // Brilho de quatro pontas na estrela-nome.
            let q = screen[ni];
            let s4 = if top3 { 13.0 } else { 10.0 };
            for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                p.line_segment([q - d * s4, q + d * s4], Stroke::new(1.0, with_alpha(mix(col, STAR, 0.5), 0.55 * a)));
            }
            const_labels.push((Rect::from_points(&pts), stars[ni].r.id, g, col, pts.len(), top3, (0.6 + 0.4 * dim) * w_con));
        }
        // Pontes entre regiões: constelações cujos Resonators jogam juntos nos guias. Curva suave
        // de borda a borda (arqueada para fora do centro do céu), nas cores das duas pontas, mais
        // grossa quanto mais forte. Acende quando uma das pontas está em foco; as fracas somem.
        laps.lap("céu · constelações (figuras, traço)");
        for &(ga, gb, w) in graph.bridges.iter().filter(|e| e.2 >= BRIDGE_MIN) {
            let (Some(&(ca, ra, cola)), Some(&(cb, rb, colb))) = (g_disk.get(&ga), g_disk.get(&gb)) else { continue };
            let d = cb - ca;
            let len = d.length();
            if len < ra + rb + 12.0 {
                continue;
            }
            let dir = d / len;
            let (s, e) = (ca + dir * ra, cb - dir * rb);
            let mid = s.lerp(e, 0.5);
            let out = (mid - core).normalized();
            let ctrl = mid + if out.is_finite() { out } else { dir.rot90() } * (s.distance(e) * 0.18);
            let lit = focus_g.is_some_and(|f| f == ga || f == gb);
            let alpha = w_con * (if lit { 0.55 } else if focus_g.is_some() { 0.08 } else { 0.16 + 0.2 * w });
            let width = 0.8 + 2.2 * w;
            let n = 28;
            let pts: Vec<Pos2> = (0..=n)
                .map(|k| {
                    let t = k as f32 / n as f32;
                    let u = 1.0 - t;
                    (s.to_vec2() * u * u + ctrl.to_vec2() * 2.0 * u * t + e.to_vec2() * t * t).to_pos2()
                })
                .collect();
            for k in 0..n {
                let t = (k as f32 + 0.5) / n as f32;
                // Esmaece nas pontas: a ponte nasce e morre na névoa de cada constelação.
                // E some ao passar por cima de outra constelação (antes cortava o meio dela).
                let mp = pts[k].lerp(pts[k + 1], 0.5);
                let through = g_disk.iter().filter(|(g, _)| **g != ga && **g != gb).map(|(_, (c, r, _))| ((mp.distance(*c) - r - 2.0) / 22.0).clamp(0.0, 1.0)).fold(1.0f32, f32::min);
                let fade = (t * (1.0 - t) * 4.0).min(1.0).sqrt() * through * through;
                let base = mix(cola, colb, t);
                let c = with_alpha(base, alpha * fade);
                if lit {
                    p.line_segment([pts[k], pts[k + 1]], Stroke::new(width + 4.0, with_alpha(base, 0.25 * alpha * fade)));
                }
                p.line_segment([pts[k], pts[k + 1]], Stroke::new(width, c));
            }
            // Força no meio da ponte: um ponto que cresce com a força, só na ponte acesa.
            if lit {
                let m = pts[n / 2];
                p.circle_filled(m, 2.0 + 2.0 * w, with_alpha(mix(cola, colb, 0.5), 0.8 * w_con));
            }
        }
    }
    st.bones = bones_cache;
    if w_el > 0.01 {
        // Nebulosas de verdade na GPU (ruído com filamentos e faixas escuras, escorrendo devagar);
        // sem GPU, os dois halos de antes.
        let gpu = crate::gpu::ready();
        let mut nebulae: Vec<crate::gpu::Nebula> = vec![];
        // Lugar reservado: a nebulosa fica atrás dos contornos e nomes desenhados no laço.
        let neb_slot = p.add(egui::Shape::Noop);
        for (k, e) in els.iter().enumerate() {
            let pts: Vec<Pos2> = stars.iter().zip(&screen).filter(|(s, _)| s.r.element_id == e.id).map(|(_, q)| *q).collect();
            if pts.is_empty() {
                continue;
            }
            let c = (pts.iter().fold(Vec2::ZERO, |acc, q| acc + q.to_vec2()) / pts.len() as f32).to_pos2();
            let spread = (pts.iter().map(|q| q.distance(c)).fold(0.0, f32::max)).max(24.0);
            let col = element_color(&e.key);
            // Nebulosa: forte nos aglomerados, sutil na sinergia (mostra onde o elemento se junta).
            let na = 0.09 * w_el;
            if gpu {
                nebulae.push(crate::gpu::Nebula { center: c, radius: spread * 1.6 + 30.0, color: col, intensity: 0.42 * w_el, seed: k as f32 + e.id as f32 * 0.37 });
            } else {
                radial(&p, c, Vec2::splat(spread * 2.2), with_alpha(col, na));
                radial(&p, c, Vec2::splat(spread * 1.1), with_alpha(col, na * 0.8));
            }
            if w_el > 0.01 {
                p.circle_stroke(c, spread + 14.0, Stroke::new(1.0, with_alpha(col, 0.16 * w_el)));
                let ly = c.y + spread + 30.0;
                if let Some(icon) = &e.icon {
                    super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(c.x, ly - 18.0), Vec2::splat(16.0)), with_alpha(Color32::WHITE, 0.8 * w_el));
                }
                p.text(pos2(c.x, ly), Align2::CENTER_TOP, format!("{} · {}", loc(&e.name), pts.len()), FontId::proportional(FS_LABEL), with_alpha(col, 0.9 * w_el));
            }
        }
        if gpu && !nebulae.is_empty() {
            p.set(neb_slot, crate::gpu::nebulae(rect, &nebulae, if reduced { 0.0 } else { now }, Vec2::ZERO));
            if !reduced {
                crate::motion::ambient(ui.ctx(), 50);
            }
        }
    }

    laps.lap("céu · órbitas+constelações");
    // --- Lente (perto do cursor as estrelas se afastam e viram retratos) ---
    let lens_r = 110.0;
    let lens_id = ui.make_persistent_id("sky_lens");
    let lens_a = ui.ctx().animate_bool_with_time(lens_id, ptr.is_some() && !resp.dragged(), 0.2);
    let last_ptr = ui.ctx().data(|d| d.get_temp::<Pos2>(lens_id)).unwrap_or(rect.center());
    let lp = ptr.unwrap_or(last_ptr);
    if let Some(q) = ptr {
        ui.ctx().data_mut(|d| d.insert_temp(lens_id, q));
    }
    let zoom_f = ((zoom - 1.7) / 1.3).clamp(0.0, 1.0);
    let (hidden_els, rarity_f, absent) = (st.hidden.clone(), st.rarity, st.absent.clone());
    let visible = |s: &Star| !hidden_els.contains(&s.r.element_id) && !absent.contains(&s.r.id) && (rarity_f == 0 || s.r.rarity == rarity_f);
    // Setas com uma estrela em foco: ← → passam para a anterior/próxima; ↑ ↓ pulam de grupo.
    // No Céu com Constelações a ordem é a das constelações (a mais votada primeiro, depois os
    // membros) e, ao passar da última, segue para a constelação seguinte. Fora disso, a ordem do
    // arranjo: data na Linha do tempo, elemento e data em Elementos.
    if let Some(cur) = st.sel.filter(|_| st.game.is_none() && ui.memory(|m| m.focused().is_none())) {
        let (right, left, down, up) = ui.input(|i| (i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
        if right || left || down || up {
            let ok = |id: u32| stars.iter().find(|s| s.r.id == id).is_some_and(visible);
            // Grupos na ordem de navegação; cada grupo é uma lista de ids.
            let groups: Vec<Vec<u32>> = if st.mode == Mode::Synergy {
                let mut g: Vec<Vec<u32>> = graph.groups.iter().map(|(_, m, _)| m.iter().copied().filter(|id| ok(*id)).collect()).collect();
                let inside: std::collections::HashSet<u32> = g.iter().flatten().copied().collect();
                let loose: Vec<u32> = stars.iter().filter(|s| visible(s) && !inside.contains(&s.r.id)).map(|s| s.r.id).collect();
                g.push(loose);
                g
            } else {
                let mut v: Vec<&Star> = stars.iter().filter(|s| visible(s)).collect();
                let by_el = st.mode == Mode::Elements;
                v.sort_by_key(|s| (if by_el { s.r.element_id } else { 0 }, s.r.source_order));
                let mut g: Vec<Vec<u32>> = vec![];
                for s in v {
                    match g.last_mut() {
                        Some(last) if !by_el || stars.iter().find(|x| x.r.id == last[0]).is_some_and(|x| x.r.element_id == s.r.element_id) => last.push(s.r.id),
                        _ => g.push(vec![s.r.id]),
                    }
                }
                g
            };
            let groups: Vec<Vec<u32>> = groups.into_iter().filter(|g| !g.is_empty()).collect();
            let flat: Vec<u32> = groups.iter().flatten().copied().collect();
            if let (Some(pos), false) = (flat.iter().position(|id| *id == cur), flat.is_empty()) {
                let gi = groups.iter().position(|g| g.contains(&cur)).unwrap_or(0);
                let ng = groups.len();
                let next = if right {
                    flat[(pos + 1) % flat.len()]
                } else if left {
                    flat[(pos + flat.len() - 1) % flat.len()]
                } else if down {
                    groups[(gi + 1) % ng][0]
                } else {
                    groups[(gi + ng - 1) % ng][0]
                };
                st.select(Some(next), t_now);
                st.fly = Some(next);
            } else if let Some(first) = flat.first() {
                st.select(Some(*first), t_now);
                st.fly = Some(*first);
            }
        }
    }
    // Lente gravitacional (segure B, com o buraco negro ligado): uma massa invisível no cursor
    // empurra a luz das estrelas para fora (deslocamento ~ re²/d, o raio de Einstein `re`), e quem
    // passa perto vira retrato.
    let typing = ui.memory(|m| m.focused().is_some());
    let b_down = w_bh > 0.5 && !typing && ptr.is_some() && ui.input(|i| i.key_down(egui::Key::B));
    let lens_b = if reduced { if b_down { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique("sky_lens_b"), b_down, 0.25) };
    let re = 70.0;
    let shown: Vec<(Pos2, f32)> = screen
        .iter()
        .map(|sp| {
            let d = *sp - lp;
            let x = (1.0 - d.length() / lens_r).clamp(0.0, 1.0);
            let f = x * x * (3.0 - 2.0 * x) * lens_a * (1.0 - zoom_f * 0.6);
            let mut q = lp + d * (1.0 + 0.5 * f);
            let mut f = f.max(zoom_f);
            if lens_b > 0.0 {
                let dist = d.length().max(1.0);
                let fall = (1.0 - dist / (re * 4.0)).clamp(0.0, 1.0);
                let push = (re * re / dist).min(re * 1.6) * fall * lens_b;
                q += d / dist * push;
                f = f.max(fall * lens_b);
            }
            (q, f)
        })
        .collect();
    // Nada de ícones empilhados: cada estrela visível ocupa uma caixa do tamanho que ela tem
    // DE FATO na tela (retrato que cresce com o zoom + a faixa do nome em cima). Caixas que se
    // sobrepõem são afastadas pelo eixo de menor sobreposição, metade para cada lado. É função
    // só das posições do quadro, então o movimento continua contínuo (órbitas, voo, lente).
    let mut shown = shown;
    laps.lap("céu · lente");
    // --- Gravidade de sinergia (arranjo Céu): pegar uma estrela puxa a constelação ---
    if st.mode == Mode::Synergy && !reduced {
        if st.grav.grab.is_none() && w_bh <= 0.5 && resp.drag_started() && st.warp.is_none() && !lassoing && st.drag_star.is_none() {
            let o = ui.input(|i| i.pointer.press_origin());
            let hit = o.and_then(|o| shown.iter().enumerate().filter(|(i, _)| visible(&stars[*i]) && !in_hole.contains(i)).map(|(i, (q, _))| (i, q.distance(o))).filter(|(_, d)| *d < 22.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));
            if let Some(i) = hit {
                st.grav.grab = Some(stars[i].r.id);
                st.pan_t -= resp.drag_delta();
                st.pan = st.pan_t;
                st.fling = Vec2::ZERO;
            }
        }
        if st.grav.grab.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            st.grav.grab = None;
        }
        // Quem chegou desde a última visita cai do alto (uma vez por sessão).
        if !st.grav.seeded {
            st.grav.seeded = true;
            for (k, id) in fd.newcomers.iter().enumerate() {
                st.grav.drop_in(*id, vec2(0.0, -rect.height() * (0.55 + 0.1 * k as f32)));
            }
        }
        if st.grav.busy() {
            let max_w = graph.max_w.max(1) as f32;
            let edges: Vec<(u32, u32, f32)> = graph.edges.iter().map(|(a, b, w)| (*a, *b, (*w as f32 / max_w).powf(0.7))).filter(|e| e.2 >= 0.18).collect();
            let held = st.grav.grab.and_then(|id| {
                let i = idx_of(id)?;
                let q = ui.input(|inp| inp.pointer.interact_pos())?;
                Some((id, q - shown[i].0))
            });
            st.grav.step(&edges, dt, held);
            for (i, s) in stars.iter().enumerate() {
                shown[i].0 += st.grav.offset(s.r.id);
            }
            if st.grav.grab.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            ui.ctx().request_repaint();
        }
    } else {
        st.grav.clear();
    }
    laps.lap("céu · gravidade");
    // --- Astrolábio: os parceiros voam do lugar até o anel em volta da estrela em foco ---
    if st.astro.as_ref().is_some_and(|a| astrolabe::active(a) && st.sel != Some(a.main)) {
        astrolabe::close(st, t_now);
    }
    if st.astro.as_ref().is_some_and(|a| astrolabe::done(a, t_now, reduced)) {
        st.astro = None;
    }
    let astro_w = st.astro.as_ref().map_or(0.0, |a| astrolabe::weight(a, t_now, reduced));
    let astro_c = st.astro.as_ref().and_then(|a| idx_of(a.main)).map(|mi| shown[mi].0);
    if let (Some(a), Some(c)) = (st.astro.as_mut(), astro_c) {
        a.center = Some(c);
        for (id, q, kk) in astrolabe::targets(a, c, astro_w) {
            if let Some(i) = idx_of(id) {
                shown[i].0 = shown[i].0 + (q - shown[i].0) * kk;
                shown[i].1 = shown[i].1.max(kk);
            }
        }
        if let Some(mi) = idx_of(a.main) {
            shown[mi].1 = shown[mi].1.max(astro_w);
        }
        astrolabe::under(&p, st, c, astro_w, t_now, reduced);
        if astro_w > 0.0 && astro_w < 1.0 {
            ui.ctx().request_repaint();
        }
    }
    let astro_ids: Vec<u32> = if astro_w > 0.0 { stars.iter().map(|s| s.r.id).filter(|id| st.astro.as_ref().is_some_and(|a| astrolabe::part(a, *id))).collect() } else { vec![] };
    let in_astro = |id: u32| astro_ids.contains(&id);
    {
        let scale = zoom.sqrt().clamp(0.8, 2.4);
        let grabbed = st.grav.grab;
        let free: Vec<usize> = (0..stars.len()).filter(|i| visible(&stars[*i]) && !in_hole.contains(i) && st.drag_star != Some(stars[*i].r.id) && grabbed != Some(stars[*i].r.id) && !in_astro(stars[*i].r.id)).collect();
        let fs: Vec<f32> = shown.iter().map(|s| s.1).collect();
        let half = |i: usize| -> Vec2 {
            let f = fs[i];
            let r = stars[i].size * scale;
            let max_pr = if stars[i].r.rarity >= 5 { 16.0 } else { 13.0 } * (1.0 + zoom_f * 0.4);
            let pr = egui::lerp(r..=max_pr, f);
            // Com retrato à mostra, o nome fica em cima: reserva largura e altura para ele.
            if f > 0.3 { vec2(pr.max(26.0) + 3.0, pr + 12.0) } else { Vec2::splat(r + 6.0) }
        };
        for _ in 0..6 {
            let mut moved = false;
            for (a, &i) in free.iter().enumerate() {
                for &j in &free[a + 1..] {
                    let (hi, hj) = (half(i), half(j));
                    let d = shown[j].0 - shown[i].0;
                    let ox = hi.x + hj.x - d.x.abs();
                    let oy = hi.y + hj.y - d.y.abs();
                    if ox <= 0.0 || oy <= 0.0 {
                        continue;
                    }
                    let push = if ox < oy {
                        vec2(if d.x >= 0.0 { ox } else { -ox }, 0.0)
                    } else {
                        vec2(0.0, if d.y >= 0.0 { oy } else { -oy })
                    } * 0.5;
                    shown[i].0 -= push;
                    shown[j].0 += push;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }
    if lens_b > 0.01 {
        let void = theme::hex_color("#020306").unwrap_or(Color32::BLACK);
        radial(&p, lp, Vec2::splat(re * 1.4), with_alpha(void, 0.7 * lens_b));
        p.circle_filled(lp, re * 0.32 * lens_b, with_alpha(void, 0.95 * lens_b));
        p.circle_stroke(lp, re, Stroke::new(1.6, with_alpha(mix(HOLE, STAR, 0.5), 0.55 * lens_b)));
        p.circle_stroke(lp, re + 4.0, Stroke::new(6.0, with_alpha(HOLE, 0.06 * lens_b)));
        if lens_b < 1.0 {
            ui.ctx().request_repaint();
        }
    }
    let hovered = ptr
        .filter(|_| !resp.dragged())
        .and_then(|q| shown.iter().enumerate().filter(|(i, _)| visible(&stars[*i])).map(|(i, (pos, _))| (i, pos.distance(q))).filter(|(_, d)| *d < 22.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));

    laps.lap("céu · astrolábio");
    // --- Arrastar uma estrela até o buraco negro (esconde) ---
    if st.drag_star.is_some() && w_bh < 0.5 {
        st.drag_star = None;
    }
    if w_bh > 0.5 && resp.drag_started() && st.warp.is_none() && !lassoing {
        let o = ui.input(|i| i.pointer.press_origin());
        let hit = o.and_then(|o| shown.iter().enumerate().filter(|(i, _)| visible(&stars[*i]) && !in_hole.contains(i)).map(|(i, (q, _))| (i, q.distance(o))).filter(|(_, d)| *d < 22.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));
        if let Some(i) = hit {
            st.drag_star = Some(stars[i].r.id);
            // Desfaz o pedaço de arrasto que já moveu o céu neste quadro.
            st.pan_t -= resp.drag_delta();
            st.pan = st.pan_t;
        }
    }
    if let Some(did) = st.drag_star {
        let at = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
        let near = at.is_some_and(|q| q.distance(hole) < hr * 4.5);
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            if near && !st.swallowed.contains(&did) {
                st.swallowed.push(did);
                st.rescued.retain(|x| *x != did);
                st.hole_anim.insert(did, (t_now, true));
                if st.sel == Some(did) {
                    st.select(None, t_now);
                }
            }
            st.drag_star = None;
        } else if let (Some(q), Some(i)) = (at, idx_of(did)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let col = stars[i].color;
            p.extend(egui::Shape::dashed_line(&[shown[i].0, q], Stroke::new(1.0, with_alpha(col, 0.45)), 3.0, 4.0));
            radial(&p, q, Vec2::splat(26.0), with_alpha(col, 0.35));
            p.circle_filled(q, 4.0, mix(col, STAR, 0.6));
            if near {
                p.line_segment([q, hole], Stroke::new(1.2, with_alpha(HOLE, 0.6)));
            }
            let txt = if near { format!("soltar: {} entra no buraco negro", loc(&stars[i].r.name)) } else { format!("{} · leve até o buraco negro", loc(&stars[i].r.name)) };
            let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), STAR);
            let br = Rect::from_min_size(q + vec2(14.0, 10.0), g.size() + vec2(14.0, 8.0));
            p.rect(br, 9.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.9), Stroke::new(1.0, with_alpha(if near { HOLE } else { col }, 0.6)), egui::StrokeKind::Inside);
            p.galley(br.min + vec2(7.0, 4.0), g, STAR);
            ui.ctx().request_repaint();
        }
    }

    laps.lap("céu · arrastar");
    // --- Foco ---
    // Só a estrela selecionada (ou sob o ponteiro) fica em foco; sem seleção, nenhuma (o céu não
    // puxa mais o "visto por último" sozinho).
    let (focus_id, why) = match (hovered, st.sel) {
        (Some(i), _) => (Some(stars[i].r.id), "em foco"),
        (None, Some(s)) => (Some(s), "selecionado"),
        _ => (None, ""),
    };
    let explicit = hovered.is_some() || st.sel.is_some();
    let fi = focus_id.and_then(idx_of);
    let searching = !st.query.trim().is_empty();
    let rel = focus_id.map(|id| relations(cx.store, lib, id)).unwrap_or_default();
    // Dentro do sistema as ligações da estrela cruzariam os planetas: o próprio sistema já mostra o time.
    let lk = if st.sys.w > 0.0 { vec![] } else { links(&rel, st) };
    let route: Vec<u32> = st.route.and_then(|(a, b)| graph.route(a, b)).unwrap_or_default();

    // Sinergia ao fundo: todas as ligações, tênues; as da estrela em foco que não têm arco de
    // camada acendem como linha reta (nunca dois traços no mesmo par).
    if w_web > 0.01 {
        // Em repouso, a teia inteira cruzava o céu de ponta a ponta (com as constelações girando,
        // virava um novelo). Sem foco: linhas dentro de cada constelação, entre constelações só as
        // mais fortes, e as longas somem aos poucos.
        let group_of: HashMap<u32, usize> = graph.groups.iter().enumerate().flat_map(|(g, (_, m, _))| m.iter().map(move |id| (*id, g))).collect();
        let diag = plot.size().length() * zoom;
        let mut lines: Vec<egui::Shape> = vec![];
        for (a_id, b_id, w) in &graph.edges {
            let (Some(ia), Some(ib)) = (idx_of(*a_id), idx_of(*b_id)) else { continue };
            if !visible(&stars[ia]) || !visible(&stars[ib]) || in_hole.contains(&ia) || in_hole.contains(&ib) {
                continue;
            }
            let wn = *w as f32 / graph.max_w as f32;
            let mine = focus_id == Some(*a_id) || focus_id == Some(*b_id);
            if mine && lk.iter().any(|l| l.id == *a_id || l.id == *b_id) {
                continue;
            }
            let alpha = if mine { 0.18 + 0.4 * wn } else if explicit { 0.015 + 0.05 * wn } else { 0.025 + 0.14 * wn };
            let tidy = if mine {
                1.0
            } else {
                let same = group_of.get(a_id).is_some_and(|g| group_of.get(b_id) == Some(g));
                let len = shown[ia].0.distance(shown[ib].0) / diag.max(1.0);
                let across = if same || w_con < 0.01 { 1.0 } else if wn >= 0.55 { 0.6 } else { 1.0 - w_con };
                across * (1.0 - ((len - 0.18) / 0.25).clamp(0.0, 1.0) * 0.85)
            };
            let alpha = alpha * w_web * tidy;
            if alpha < 0.012 {
                continue;
            }
            lines.push(egui::Shape::line_segment([shown[ia].0, shown[ib].0], Stroke::new(0.6 + 1.0 * wn, with_alpha(SYN, alpha))));
        }
        p.extend(lines);
    }

    laps.lap("céu · foco");
    // --- Ligações da estrela em foco: um arco por par, luzes correndo ---
    let mut lit: Vec<(usize, String, Color32)> = vec![];
    // (onde vai o nome, cor, time 1 ou 2, facções que o time une, curtidas do guia)
    let mut sentinel: Vec<(Pos2, Color32, usize, Vec<String>, u32)> = vec![];
    let mut flowing = false;
    if let Some(fi) = fi {
        let from = shown[fi].0;
        let grow_raw = if reduced { 1.0 } else { ui.ctx().animate_bool_with_time(ui.make_persistent_id(("sky_rel", focus_id, st.layers)), true, 0.5) };
        let grow = ease_out(grow_raw);
        if grow_raw < 1.0 {
            ui.ctx().request_repaint();
        }
        let fid = stars[fi].r.id;
        let mut mates_lit: Vec<(usize, String, Color32)> = vec![];
        for l in &lk {
            let Some(i) = idx_of(l.id) else { continue };
            if !visible(&stars[i]) {
                continue;
            }
            let to = shown[i].0;
            let c = l.color();
            let s = l.strength();
            let bend = pair_bend(fid, l.id);
            // De quem para quem? Equipe: do foco para o colega; quem leva: do colega para o foco.
            let outward = l.slot.is_some() || l.second;
            let inward = l.call.as_ref().is_some_and(|c| c.slot.is_some() || c.alt);
            let (a, b) = (from, to);
            let pts = arc_pts(a, b, bend, grow);
            let dashed = l.slot.is_none() && l.call.as_ref().is_some_and(|c| c.slot.is_none() && !c.alt) && l.weapons == 0 && l.farm == 0;
            // Fracas mais apagadas e frias; fortes acesas. Degradê: cheio junto da estrela em foco,
            // esmaecendo até o colega, com espessura afinando no caminho.
            let alpha = 0.16 + 0.62 * s * s.sqrt();
            let c = mix(mix(c, MUTED, 0.45), c, s);
            if dashed {
                p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, with_alpha(c, alpha * 0.7)), 4.0, 5.0));
            } else {
                grad_line(&p, &pts, 1.0 + 1.6 * s, c, alpha, alpha * 0.35, s > 0.55);
            }
            // Pouso: anel fino na estrela de chegada.
            if grow >= 1.0 {
                p.circle_stroke(to, 5.0 + 2.0 * s, Stroke::new(1.0, with_alpha(c, 0.25 + 0.35 * s)));
            }
            if explicit && !reduced && grow >= 1.0 && (outward || inward) {
                flowing = true;
                let seed = Rng::new(l.id as u64 * 31 + 5).next();
                let beads = |rev: bool, off: f32| {
                    let t = (now * 0.38 + seed + off).fract();
                    let t = if rev { 1.0 - t } else { t };
                    let q = arc_at(a, b, bend, t);
                    let fade = (t * (1.0 - t) * 4.0).clamp(0.0, 1.0);
                    radial(&p, q, Vec2::splat(13.0), with_alpha(c, 0.45 * fade));
                    p.circle_filled(q, 1.7, with_alpha(STAR, 0.95 * fade));
                };
                if outward {
                    beads(false, 0.0);
                }
                if inward {
                    beads(true, 0.5);
                }
            }
            lit.push((i, l.tag(), c));
            // Outros times: fio fino de quem leva até o colega de vaga dele (o time inteiro).
            if l.call.is_some() {
                if let Some(mi) = rel.mates.get(&l.id).and_then(|m| idx_of(*m)).filter(|mi| visible(&stars[*mi]) && *mi != fi) {
                    let pts = arc_pts(to, shown[mi].0, pair_bend(l.id, stars[mi].r.id) * 0.5, grow);
                    p.add(egui::Shape::line(pts, Stroke::new(1.0, with_alpha(SIGNAL, 0.16 + 0.12 * s))));
                    mates_lit.push((mi, format!("no time de {}", loc(&stars[i].r.name)), with_alpha(SIGNAL, 0.8)));
                }
            }
        }
        for m in mates_lit {
            if !lit.iter().any(|(j, _, _)| *j == m.0) {
                lit.push(m);
            }
        }
        // Alternativas de cada vaga: tracejado do titular até elas.
        if st.on(Layer::Team) {
            for (main, _, alts) in &rel.team {
                let Some(ti) = idx_of(*main) else { continue };
                for al in alts {
                    if let Some(ai) = idx_of(*al).filter(|ai| visible(&stars[*ai])) {
                        let pts = arc_pts(shown[ti].0, shown[ai].0, pair_bend(*main, *al) * 0.6, grow);
                        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, with_alpha(STAR, 0.22)), 3.0, 5.0));
                        if !lit.iter().any(|(j, _, _)| *j == ai) {
                            lit.push((ai, format!("alternativa de {}", loc(&stars[ti].r.name)), MUTED));
                        }
                    }
                }
            }
        }
        // Constelações do Sentinela: o Time 1 e o Time 2 da estrela em foco viram figuras de três
        // estrelas no mesmo traço das facções (os arcos já ligam o foco a cada titular; aqui
        // fecha-se o triângulo entre os dois titulares, com névoa própria). O nome diz de quais
        // facções o time vem: é onde as duas ideias se encontram.
        if st.on(Layer::Team) {
            let faction_of = |id: u32| graph.groups.iter().find(|(_, m, _)| m.contains(&id)).map(|g| g.2.clone());
            let t1: Vec<u32> = rel.team.iter().map(|t| t.0).collect();
            for (k, (mains, col, likes)) in [(t1, STAR, rel.likes.0), (rel.team2.clone(), TEAM2, rel.likes.1)].into_iter().enumerate() {
                let ix: Vec<usize> = mains.iter().filter_map(|m| idx_of(*m)).filter(|i| visible(&stars[*i])).collect();
                if ix.is_empty() {
                    continue;
                }
                let mut pts = vec![from];
                pts.extend(ix.iter().map(|i| shown[*i].0));
                let c = (pts.iter().fold(Vec2::ZERO, |acc, q| acc + q.to_vec2()) / pts.len() as f32).to_pos2();
                let spread = pts.iter().map(|q| q.distance(c)).sum::<f32>() / pts.len() as f32;
                radial(&p, c, Vec2::splat(spread * 1.6 + 30.0), with_alpha(col, 0.045 * grow));
                if let [a, b] = ix[..] {
                    let (pa, pb) = (shown[a].0, shown[b].0);
                    let d = pb - pa;
                    if d.length() > 18.0 {
                        let n = d.normalized();
                        let seg = [pa + n * 7.0, pa + n * 7.0 + (d - n * 14.0) * grow];
                        if k == 0 {
                            p.line_segment(seg, Stroke::new(1.1, with_alpha(col, 0.5)));
                        } else {
                            p.extend(egui::Shape::dashed_line(&seg, Stroke::new(1.0, with_alpha(col, 0.5)), 5.0, 4.0));
                        }
                    }
                }
                let mut uniq: Vec<String> = vec![];
                for f in std::iter::once(fid).chain(mains.iter().copied()).filter_map(faction_of) {
                    if !uniq.contains(&f) {
                        uniq.push(f);
                    }
                }
                let away = (c - from).normalized();
                sentinel.push((c + away * (spread * 0.5 + 26.0), col, k + 1, uniq, likes));
            }
        }
        lit.push((fi, String::new(), STAR));
    }

    // Mouse no buraco negro: o nome de cada estrela do disco acende junto dela.
    if hole_hover {
        for &i in &in_hole {
            if !lit.iter().any(|(j, _, _)| *j == i) {
                lit.push((i, "no disco".to_string(), HOLE));
            }
        }
    }

    // Rota de sinergia (Shift+clique).
    if route.len() > 1 {
        let pts: Vec<Pos2> = route.iter().filter_map(|id| idx_of(*id)).map(|i| shown[i].0).collect();
        p.add(egui::Shape::line(pts.clone(), Stroke::new(7.0, with_alpha(ROUTE, 0.10))));
        p.add(egui::Shape::line(pts.clone(), Stroke::new(1.8, with_alpha(ROUTE, 0.85))));
        if !reduced {
            flowing = true;
            let total = pts.len() as f32 - 1.0;
            let t = (now * 0.25).fract() * total;
            let seg = (t.floor() as usize).min(pts.len() - 2);
            let q = pts[seg].lerp(pts[seg + 1], t - seg as f32);
            radial(&p, q, Vec2::splat(18.0), with_alpha(ROUTE, 0.6));
            p.circle_filled(q, 2.2, STAR);
        }
        for (k, id) in route.iter().enumerate() {
            if let Some(i) = idx_of(*id) {
                let sub = match k {
                    0 => "início da rota".to_string(),
                    k if k == route.len() - 1 => "fim da rota".to_string(),
                    k => format!("passo {k}"),
                };
                lit.push((i, sub, ROUTE));
            }
        }
    }

    // Arma em foco (clique num planeta): quem a tem como recomendada acende.
    let wep_users: Vec<u32> = st.weapon.and_then(|w| cx.store.usage().get(&w).map(|u| u.recommended_by.clone())).unwrap_or_default();
    let wep_first: Vec<u32> = st.weapon.and_then(|w| cx.store.usage().get(&w).map(|u| u.first_for.clone())).unwrap_or_default();
    for id in &wep_users {
        if let Some(i) = idx_of(*id).filter(|i| Some(stars[*i].r.id) != focus_id && !lit.iter().any(|(j, _, _)| j == i)) {
            lit.push((i, if wep_first.contains(id) { "1ª arma recomendada".to_string() } else { "arma recomendada".to_string() }, WEP));
        }
    }

    laps.lap("céu · ligações");
    // --- Meus times: quem você tem aceso e os times de Equipes como figuras ---
    let mine = st.on(Layer::Mine);
    let roster = mine.then(|| crate::roster::get(ui.ctx(), cx.store, cx.entered));
    let my_teams = if mine { super::teams::saved(ui.ctx()) } else { vec![] };
    if let Some(ro) = &roster {
        let mc = Layer::Mine.color();
        for t in &my_teams {
            let Some(mi) = t.main.and_then(idx_of) else { continue };
            let a = shown[mi].0;
            for m in t.mates.iter().flatten() {
                let Some(j) = idx_of(*m) else { continue };
                let b = shown[j].0;
                let both = ro.has(stars[mi].r.id) && ro.has(*m);
                let stroke = Stroke::new(if both { 1.6 } else { 1.1 }, with_alpha(mc, if both { 0.55 } else { 0.35 }));
                if both {
                    p.line_segment([a, b], stroke);
                } else {
                    p.extend(egui::Shape::dashed_line(&[a, b], stroke, 5.0, 4.0));
                }
            }
        }
    }

    laps.lap("céu · meus times");
    // --- Recursos que cruzam outras telas (feats.rs): névoa, banners, cinturão, laço ---
    let feat_k: [f32; N_LAYERS] = std::array::from_fn(|i| {
        let l = Layer::ALL[i];
        if reduced { if st.on(l) { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", i)), st.on(l), 0.35) }
    });
    let sc_idx: Vec<usize> = (0..stars.len()).filter(|i| visible(&stars[*i]) && !in_hole.contains(i)).collect();
    let sc_ids: Vec<u32> = sc_idx.iter().map(|i| stars[*i].r.id).collect();
    let sc_pos: Vec<Pos2> = sc_idx.iter().map(|i| shown[*i].0).collect();
    let sc_col: Vec<Color32> = sc_idx.iter().map(|i| stars[*i].color).collect();
    let sc_scale = zoom.sqrt().clamp(0.8, 2.4);
    let sc_rad: Vec<f32> = sc_idx.iter().map(|i| egui::lerp(stars[*i].size * sc_scale..=if stars[*i].r.rarity >= 5 { 16.0 } else { 13.0 }, shown[*i].1)).collect();
    let sc_ord: Vec<f32> = sc_idx.iter().map(|i| stars[*i].tl.x).collect();
    let scene = feats::Scene { rect, plot, t: t_now, reduced, ids: &sc_ids, pos: &sc_pos, color: &sc_col, radius: &sc_rad, order: &sc_ord, ptr, k: &feat_k, timeline: w_tl, cam: (c0, zoom, pan) };
    if st.drag_star.is_none() && feats::lasso(ui, cx, &resp, &mut st.feats, &scene) {
        ui.ctx().request_repaint();
    }
    feats::under(&p, ui, cx, lib, &mut st.feats, &fd, &scene);
    // Máquina do tempo: o meta da data muda o tamanho das estrelas e mostra a teia da época.
    meta::draw(&p, meta_v.as_ref(), &hist, &scene);
    let (fog_k, bang_tl) = (feat_k[Layer::Fog as usize], w_tl);

    laps.lap("céu · feats");
    // --- Estrelas ---
    let favs = st.on(Layer::Favorites);
    let syn_near: Vec<u32> = if w_web > 0.5 && explicit { focus_id.map(|f| graph.neighbors(f).into_iter().map(|x| x.0).collect()).unwrap_or_default() } else { vec![] };
    let mut idx: Vec<usize> = (0..stars.len()).collect();
    idx.sort_by(|a, b| shown[*a].1.total_cmp(&shown[*b].1));
    let scale = zoom.sqrt().clamp(0.8, 2.4);
    let mut entering = false;
    let mut card_dots: Vec<(Pos2, Color32, bool)> = vec![];
    // Brilho das estrelas: na GPU, um bloom aditivo de verdade (núcleo, halo e raios), todo numa
    // chamada atrás dos núcleos; sem GPU, o halo em malha de antes.
    let gpu = crate::gpu::ready();
    let glow_slot = p.add(egui::Shape::Noop);
    let mut glows: Vec<crate::gpu::Glow> = gx_glows;
    // Onde cada estrela visível ficou neste quadro (para a passagem até a grade de Resonators).
    let mut handoff_rec: Vec<(u32, Pos2, Color32, f32)> = vec![];
    for i in idx {
        let s = &stars[i];
        // Máquina do tempo: quem ainda não tinha chegado não existe no céu da data.
        if absent.contains(&s.r.id) {
            continue;
        }
        let (pos, f) = shown[i];
        let on = lit.iter().any(|(j, _, _)| *j == i) || syn_near.contains(&s.r.id);
        let fav = cx.favorites.contains(&s.r.id);
        let vis = visible(s);
        let mut alpha = 1.0;
        if !vis {
            alpha = 0.08;
        } else if searching && !matches.contains(&s.r.id) {
            alpha = 0.14;
        } else if (favs && !fav) || roster.as_ref().is_some_and(|ro| !ro.has(s.r.id)) {
            alpha = 0.2;
        } else if (explicit || !route.is_empty()) && !on {
            alpha = 0.38;
        }
        // Convocações: quem você nunca tirou fica ao fundo, apagado.
        if w_gx > 0.0 && !gxl.pulled(s.r.id) {
            alpha *= 1.0 - 0.86 * w_gx;
        }
        // Astrolábio aberto: quem não está no instrumento recua.
        if astro_w > 0.0 && !in_astro(s.r.id) {
            alpha *= 1.0 - 0.8 * astro_w;
        }
        card_dots.push((units[i], s.color, on || (searching && matches.contains(&s.r.id))));
        if !rect.expand(40.0).contains(pos) {
            continue;
        }
        // Entrada: a estrela acende quando a varredura passa por ela.
        let e = if reduced { 1.0 } else { ease_out((sweep_r - pos.distance(sw_o)) / 90.0) };
        if e < 1.0 {
            entering = true;
        }
        if e <= 0.0 {
            continue;
        }
        alpha *= e * feats::star_alpha(&st.feats, &fd, t_now, s.tl.x, s.r.id, fog_k, bang_tl);
        handoff_rec.push((s.r.id, pos, s.color, alpha));
        alpha *= handoff::star(ui.ctx(), s.r.id, pos, s.color);
        if alpha <= 0.002 {
            continue;
        }
        let dd = sweep_r - pos.distance(sw_o);
        let flash = if reduced { 0.0 } else { (dd / 90.0).clamp(0.0, 1.0) * (1.0 - ((dd - 90.0) / 160.0).clamp(0.0, 1.0)) };
        // Cintilação: discreta nos arranjos; no modo Céu, mais viva e cada estrela no seu ritmo.
        let amp = 0.12 + 0.22 * w_amb;
        let speed = 1.7 + w_amb * (1.5 * Rng::new(s.r.id as u64 * 5 + 1).next());
        let tw = (1.0 - amp) + amp * (now * speed + s.r.id as f32 * 1.31).sin();
        let pulse = if favs && fav && !reduced { (now * 2.4 + s.r.id as f32).sin() * 0.5 + 0.5 } else { 0.0 };
        // Na sinergia, o tamanho segue a centralidade (PageRank): 70% a 160%.
        let central = 1.0 + w_web * (0.9 * graph.rank.get(&s.r.id).copied().unwrap_or(0.0) - 0.3);
        let r = s.size * scale * central * meta::star_scale(meta_v.as_ref(), &hist, s.r.id) + 1.2 * pulse + if on { 1.3 } else { 0.0 };
        let core = with_alpha(mix(s.color, STAR, 0.55), alpha);
        let halo_r = r * 5.5 + 10.0 * f + 14.0 * flash;
        let halo_a = (0.16 + 0.14 * f + if on { 0.18 } else { 0.0 } + 0.2 * pulse + 0.14 * flash) * alpha * tw;
        if gpu {
            let spikes = if s.r.rarity >= 5 { 0.9 } else { 0.25 } * (1.0 - f) * alpha.min(1.0);
            glows.push(crate::gpu::Glow { center: pos, radius: halo_r * 1.35, color: with_alpha(s.color, (halo_a * 2.4).min(1.0)), spikes });
        } else {
            radial(&p, pos, Vec2::splat(halo_r), with_alpha(s.color, halo_a));
        }
        let max_pr = if s.r.rarity >= 5 { 16.0 } else { 13.0 } * (1.0 + zoom_f * 0.4);
        let pr = egui::lerp(r..=max_pr, f);
        let sel = hovered == Some(i) || st.sel == Some(s.r.id);
        if f > 0.06 && s.r.icon.is_some() {
            let a = ((f - 0.06) / 0.5).clamp(0.0, 1.0) * alpha;
            p.circle_filled(pos, pr, mix(CONTROL, core, 1.0 - a));
            if let Some(icon) = &s.r.icon {
                super::paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(pos, Vec2::splat(pr * 2.0)), with_alpha(Color32::WHITE, a));
            }
            p.circle_stroke(pos, pr, Stroke::new(if sel { 2.0 } else { 1.3 }, with_alpha(if sel { STAR } else { s.color }, (0.5 + 0.5 * a) * alpha.max(0.35))));
        } else {
            p.circle_filled(pos, r, with_alpha(core, tw));
            if s.r.rarity >= 5 && alpha > 0.3 && !gpu {
                let l = r * 3.4;
                let sc = with_alpha(mix(s.color, STAR, 0.7), 0.28 * alpha * tw);
                p.line_segment([pos - vec2(l, 0.0), pos + vec2(l, 0.0)], Stroke::new(0.8, sc));
                p.line_segment([pos - vec2(0.0, l), pos + vec2(0.0, l)], Stroke::new(0.8, sc));
            }
        }
        if favs && fav {
            p.circle_stroke(pos, pr.max(r) + 4.0, Stroke::new(1.0, with_alpha(Layer::Favorites.color(), 0.65)));
        }
        if roster.as_ref().is_some_and(|ro| ro.has(s.r.id)) {
            p.circle_stroke(pos, pr.max(r) + if favs && fav { 7.0 } else { 4.0 }, Stroke::new(1.0, with_alpha(Layer::Mine.color(), 0.6 * alpha)));
        }
        if st.sel == Some(s.r.id) {
            let rr = pr.max(r) + 7.0;
            let rot = if reduced { 0.0 } else { now * 0.6 };
            for k in 0..12 {
                let a0 = rot + k as f32 / 12.0 * TAU;
                let a1 = a0 + TAU / 24.0;
                p.line_segment([pos + vec2(a0.cos(), a0.sin()) * rr, pos + vec2(a1.cos(), a1.sin()) * rr], Stroke::new(1.2, with_alpha(STAR, 0.7)));
            }
        }
    }

    handoff::record_stars(ui.ctx(), handoff_rec);
    if gpu {
        p.set(glow_slot, crate::gpu::glows(rect, glows));
    }
    galaxy::over(&p, &gxl, w_gx, &scene);

    laps.lap("céu · estrelas");
    // --- Planetas: armas recomendadas orbitando a estrela em foco ---
    let mut planet_hit: Option<(Rect, u32)> = None;
    let mut wep_at: Option<(Pos2, f32)> = None;
    if let (Some(fi), true) = (fi, st.on(Layer::Weapons) && st.sys.w < 0.3) {
        let c = shown[fi].0;
        let base_r = egui::lerp(stars[fi].size * scale..=16.0, shown[fi].1).max(8.0);
        let grow = if reduced { 1.0 } else { ease_out(ui.ctx().animate_bool_with_time(ui.make_persistent_id(("sky_planets", focus_id)), true, 0.6)) };
        for (k, wid) in rel.rec_weapons.iter().take(5).enumerate() {
            let Some(w) = lib.weapon(*wid) else { continue };
            let orbit = (base_r + 22.0 + 17.0 * k as f32) * grow;
            p.circle_stroke(c, orbit, Stroke::new(1.0, with_alpha(WEP, 0.10 + 0.04 * (k == 0) as u8 as f32)));
            let speed = 0.35 / (1.0 + k as f32 * 0.5);
            let ang = if reduced { -FRAC_PI_2 + k as f32 * 1.3 } else { now * speed + k as f32 * 2.1 + Rng::new(*wid as u64).next() * TAU };
            let q = c + vec2(ang.cos(), ang.sin()) * orbit;
            let pr = if k == 0 { 11.0 } else { 9.0 };
            let col = theme::rarity_gradient(w.rarity).0;
            radial(&p, q, Vec2::splat(pr * 3.0), with_alpha(col, 0.25 * grow));
            p.circle_filled(q, pr, with_alpha(theme::hex_color("#10131C").unwrap_or(CONTROL), grow));
            if let Some(icon) = &w.icon {
                super::paint_object(ui, &cx.store.asset_uri(icon), Rect::from_center_size(q, Vec2::splat(pr * 1.7)), with_alpha(Color32::WHITE, grow));
            }
            p.circle_stroke(q, pr, Stroke::new(1.0, with_alpha(col, 0.7 * grow)));
            let hr = Rect::from_center_size(q, Vec2::splat(pr * 2.4));
            if ptr.is_some_and(|m| hr.contains(m)) {
                planet_hit = Some((hr, *wid));
                p.circle_stroke(q, pr + 3.0, Stroke::new(1.5, with_alpha(STAR, 0.8)));
            }
            if st.weapon == Some(*wid) {
                wep_at = Some((q, pr));
            }
            if !reduced && explicit {
                flowing = true;
            }
        }
    }

    // Arma em foco: raios do planeta (ou da estrela selecionada, se o planeta saiu) até cada
    // Resonator que a tem como recomendada; anel pulsando no planeta.
    if st.weapon.is_some() {
        let origin = wep_at.map(|w| w.0).or_else(|| st.sel.and_then(idx_of).map(|i| shown[i].0));
        if let Some(o) = origin {
            let grow = if reduced { 1.0 } else { ease_out(ui.ctx().animate_bool_with_time(ui.make_persistent_id(("sky_wep", st.weapon)), true, 0.5)) };
            for id in &wep_users {
                let Some(i) = idx_of(*id).filter(|i| visible(&stars[*i])) else { continue };
                let first = wep_first.contains(id);
                let pts = arc_pts(o, shown[i].0, 0.08, grow);
                p.add(egui::Shape::line(pts, Stroke::new(if first { 1.6 } else { 1.0 }, with_alpha(WEP, if first { 0.7 } else { 0.4 }))));
            }
            if let Some((q, pr)) = wep_at {
                let ph = if reduced { 0.5 } else { (now * 2.2).sin() * 0.5 + 0.5 };
                p.circle_stroke(q, pr + 4.0 + 3.0 * ph, Stroke::new(1.4, with_alpha(WEP, 0.9 - 0.4 * ph)));
                flowing = true;
            }
        }
    }

    // Ondulação do clique.
    if let Some((rid, t0)) = st.ripple {
        let k = ((t_now - t0) / 0.7) as f32;
        match idx_of(rid) {
            Some(i) if k < 1.0 => {
                let q = shown[i].0;
                p.circle_stroke(q, 8.0 + 52.0 * ease_out(k), Stroke::new(1.6 * (1.0 - k), with_alpha(stars[i].color, 0.8 * (1.0 - k))));
                p.circle_stroke(q, 6.0 + 28.0 * ease_out(k), Stroke::new(1.0, with_alpha(STAR, 0.5 * (1.0 - k))));
                ui.ctx().request_repaint();
            }
            _ => st.ripple = None,
        }
    }

    // Meteoros, supernovas, datas de banner, Em alta e o Big Bang, por cima das estrelas.
    feats::over(&p, ui, lib, &mut st.feats, &fd, &scene);
    if let Some(t) = when.filter(|_| !reduced) {
        chrono::births(&p, &tl, t, &scene);
    }
    let mut split_rects: Vec<Rect> = vec![];
    if let Some(mut sp) = st.split {
        let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
        let r = split::draw(&p, ui, &mut sp, &scene, &ro, cx.favorites, t_now);
        split_rects.extend(r.iter().flatten().map(|r| r.expand(4.0)));
        st.split = r.map(|_| sp);
    }

    laps.lap("céu · planetas");
    // --- Rótulos (sem sobreposição; o primeiro a pedir o lugar fica) ---
    let mut taken: Vec<Rect> = st.blocked.clone();
    taken.extend(split_rects);
    taken.extend(hole_label.map(|r| r.expand(4.0)));
    // Nomes das constelações em arco: nenhum rótulo de estrela por cima deles.
    taken.extend(arc_boxes.iter().copied());
    // `must`: rótulo que não pode sumir (o ranking da sinergia). Sem lugar em cima, tenta embaixo,
    // à direita e à esquerda; sem nenhum livre, fica em cima mesmo assim.
    let mut label = |pos: Pos2, rad: f32, text: &str, sub: &str, sub_c: Color32, strong: bool, must: bool| {
        let font = FontId::new(FS_LABEL + if strong { 1.0 } else { 0.0 }, if strong { theme::strong() } else { egui::FontFamily::Proportional });
        let g = p.layout_no_wrap(text.to_owned(), font, STAR);
        // Apoio em tom neutro puxado para a cor da relação; a cor cheia fica num ponto à esquerda.
        let sub_t = mix(MUTED, sub_c, 0.55);
        let sg = (!sub.is_empty()).then(|| p.layout_no_wrap(sub.to_owned(), FontId::proportional(FS_LABEL - 1.0), sub_t));
        let dot = !strong && sub_c != FAINT;
        let w = g.size().x + sg.as_ref().map_or(0.0, |s| s.size().x + 6.0) + 12.0 + if dot { 10.0 } else { 0.0 };
        let fit = |br: Rect| {
            let dx = (rect.left() + 8.0 - br.left()).max(0.0) + (rect.right() - 8.0 - br.right()).min(0.0);
            let dy = (rect.top() + 6.0 - br.top()).max(0.0) + (rect.bottom() - 6.0 - br.bottom()).min(0.0);
            br.translate(vec2(dx, dy))
        };
        let size = vec2(w, 20.0);
        // Em cima, embaixo, ao lado; para os que não podem sumir, também um degrau mais longe e
        // nas diagonais (com uma linha fina até a estrela).
        let side = rad + 8.0 + w / 2.0;
        let spots = [
            pos2(pos.x, pos.y - rad - 15.0),
            pos2(pos.x, pos.y + rad + 15.0),
            pos2(pos.x + side, pos.y),
            pos2(pos.x - side, pos.y),
            pos2(pos.x, pos.y - rad - 39.0),
            pos2(pos.x, pos.y + rad + 39.0),
            pos2(pos.x + side, pos.y - rad - 20.0),
            pos2(pos.x - side, pos.y - rad - 20.0),
            pos2(pos.x + side, pos.y + rad + 20.0),
            pos2(pos.x - side, pos.y + rad + 20.0),
        ];
        let n_spots = if must { spots.len() } else { 4 };
        let free = |br: &Rect| !taken.iter().any(|t| t.expand(2.0).intersects(*br));
        let first = fit(Rect::from_center_size(spots[0], size));
        let br = if strong {
            first
        } else {
            match spots[..n_spots].iter().map(|c| fit(Rect::from_center_size(*c, size))).find(free) {
                Some(b) => b,
                None if must => first,
                None => return,
            }
        };
        // Longe da estrela: um fio liga o rótulo a ela.
        if br.distance_to_pos(pos) > rad + 26.0 {
            let a = br.center() + (pos - br.center()).normalized() * (br.size().min_elem() / 2.0);
            p.line_segment([a, pos + (br.center() - pos).normalized() * (rad + 3.0)], Stroke::new(0.8, with_alpha(LINE_STRONG, 0.9)));
        }
        taken.push(br);
        p.rect(br, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.82), Stroke::new(1.0, if strong { with_alpha(STAR, 0.5) } else { with_alpha(LINE, 0.9) }), egui::StrokeKind::Inside);
        let mut x = br.left() + 6.0;
        if dot {
            p.circle_filled(pos2(x + 3.0, br.center().y), 3.0, sub_c);
            x += 10.0;
        }
        let gw = g.size().x;
        p.galley(pos2(x, br.center().y - g.size().y / 2.0), g, STAR);
        if let Some(sg) = sg {
            p.galley(pos2(x + gw + 6.0, br.center().y - sg.size().y / 2.0), sg, sub_t);
        }
    };
    let rad_of = |i: usize| egui::lerp(stars[i].size * scale..=15.0, shown[i].1);
    let mut done: Vec<usize> = vec![];
    if let Some(&(fi, _, _)) = lit.iter().rev().find(|(_, s, _)| s.is_empty()) {
        label(shown[fi].0, rad_of(fi), loc(&stars[fi].r.name), why, FAINT, true, true);
        done.push(fi);
    }
    // Muitas ligações: o detalhe ("time · 9/9 guias") só nas 10 primeiras; as demais levam o nome
    // e o ponto de cor (o detalhe aparece no hover e no painel).
    for (n, (i, sub, c)) in lit.iter().filter(|(_, s, _)| !s.is_empty()).enumerate() {
        if !done.contains(i) {
            label(shown[*i].0, rad_of(*i), loc(&stars[*i].r.name), if n < 10 { sub } else { "" }, *c, false, false);
            done.push(*i);
        }
    }
    for id in matches.iter().take(16) {
        if let Some(i) = idx_of(*id).filter(|i| !done.contains(i)) {
            label(shown[i].0, rad_of(i), loc(&stars[i].r.name), "", FAINT, false, false);
            done.push(i);
        }
    }
    if w_web > 0.6 && !explicit && !searching {
        // Os 5 mais centrais (PageRank), com a posição no ranking.
        let mut hubs: Vec<(&u32, &usize)> = graph.place.iter().collect();
        hubs.sort_by_key(|h| *h.1);
        for (id, k) in hubs.into_iter().take(5) {
            if let Some(i) = idx_of(*id).filter(|i| !done.contains(i)) {
                label(shown[i].0, rad_of(i), loc(&stars[i].r.name), &format!("◆ #{k}"), SYN, false, true);
                done.push(i);
            }
        }
    }
    for (i, (pos, f)) in shown.iter().enumerate() {
        if *f > 0.75 && !done.contains(&i) && rect.contains(*pos) && visible(&stars[i]) {
            label(*pos, rad_of(i), loc(&stars[i].r.name), "", FAINT, false, false);
        }
    }
    // Estrelas novas (o último sync trouxe): brilho de nascimento ao entrar no céu e, até serem
    // vistas (focadas ou abertas), um anel pulsando com a etiqueta "novo". A lista de vistas é
    // por sync: um sync novo recomeça.
    if let Some(last) = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()) {
        if st.new_sync != last.synced_at_unix {
            st.new_sync = last.synced_at_unix;
            st.new_seen.clear();
        }
        let t_now = ui.input(|i| i.time);
        for (i, s) in stars.iter().enumerate() {
            if !s.r.name.values().any(|n| last.added.contains(n)) || !visible(s) {
                continue;
            }
            if st.sel == Some(s.r.id) || st.opened == Some(s.r.id) {
                if !st.new_seen.contains(&s.r.id) {
                    st.new_seen.push(s.r.id);
                }
                continue;
            }
            if st.new_seen.contains(&s.r.id) {
                continue;
            }
            let (q, r) = (shown[i].0, rad_of(i));
            if !rect.contains(q) {
                continue;
            }
            // Nascimento: dois anéis que se abrem nos primeiros 2,4 s depois de entrar no céu.
            let since = (t_now - st.enter_t.max(st.entered)) as f32;
            if (0.0..2.4).contains(&since) && !reduced {
                for k in 0..2 {
                    let t = ((since - k as f32 * 0.5) / 1.6).clamp(0.0, 1.0);
                    if t > 0.0 && t < 1.0 {
                        p.circle_stroke(q, r + 6.0 + 60.0 * ease_out(t), Stroke::new(2.0 * (1.0 - t), with_alpha(s.color, 0.8 * (1.0 - t))));
                    }
                }
                radial(&p, q, Vec2::splat(r * 6.0 * (1.0 - since / 2.4)), with_alpha(mix(s.color, STAR, 0.5), 0.3 * (1.0 - since / 2.4)));
                ui.ctx().request_repaint();
            }
            let pulse = if reduced { 0.6 } else { 0.5 + 0.5 * ((t_now * 2.4) as f32).sin() };
            p.circle_stroke(q, r + 5.0 + 2.0 * pulse, Stroke::new(1.2, with_alpha(SIGNAL, 0.35 + 0.4 * pulse)));
            let tag = p.layout_no_wrap("novo".into(), FontId::new(FS_LABEL - 3.0, theme::strong()), STAR);
            let tr = Rect::from_min_size(q + vec2(r * 0.7 + 2.0, -r - 12.0), tag.size() + vec2(10.0, 4.0));
            p.rect_filled(tr, 6.0, with_alpha(SIGNAL, 0.85));
            p.galley(tr.min + vec2(5.0, 2.0), tag, STAR);
            crate::motion::ambient(ui.ctx(), 50);
        }
    }
    // Nomes das constelações: junto da estrela-nome (abaixo, à direita, à esquerda ou acima),
    // no primeiro lugar livre; sem lugar, não aparece (o nome nunca fica longe da estrela).
    // Clique: seleciona e voa até ela.
    let const_count = const_labels.len();
    for (bounds, id, g, col, count, top3, a) in const_labels {
        let Some(faction) = graph.groups.get(g).map(|x| x.2.as_str()) else { continue };
        let guide = lib.resonator(id).map(|r| loc(&r.name)).unwrap_or("—");
        let font = FontId::new(FS_LABEL - 1.0, if top3 { theme::strong() } else { egui::FontFamily::Proportional });
        // Com o nome em arco, a etiqueta diz só "✦ 18 estrelas" (o nome já está no céu).
        let arc = arc_named.contains(&g);
        let text = if arc { format!("{}{count} estrelas", if top3 { "✦ " } else { "" }) } else { format!("{}{faction}", if top3 { "✦ " } else { "" }) };
        let gal = p.layout_no_wrap(text, font, with_alpha(mix(col, STAR, 0.4), a));
        let cnt = p.layout_no_wrap(if arc { String::new() } else { count.to_string() }, FontId::monospace(FS_LABEL - 2.0), with_alpha(col, 0.9 * a));
        let size = vec2(gal.size().x + if arc { 18.0 } else { cnt.size().x + 26.0 }, 19.0);
        // Embaixo do grupo (como o nome numa carta celeste); sem lugar, em cima, depois dos lados.
        let c = bounds.center();
        let cands = [
            Rect::from_center_size(pos2(c.x, bounds.bottom() + 16.0 + size.y / 2.0), size),
            Rect::from_center_size(pos2(c.x, bounds.top() - 34.0 - size.y / 2.0), size),
            Rect::from_min_size(pos2(bounds.right() + 16.0, c.y - size.y / 2.0), size),
            Rect::from_min_size(pos2(bounds.left() - 16.0 - size.x, c.y - size.y / 2.0), size),
        ];
        let Some(lr) = cands.into_iter().find(|r| rect.shrink(4.0).contains_rect(*r) && !taken.iter().any(|t| t.expand(3.0).intersects(*r))) else { continue };
        taken.push(lr);
        let resp = ui.interact(lr, egui::Id::unique(("sky_const_label", id)), Sense::click());
        let hov = resp.hovered();
        // Fundo quase opaco: as pontes e traços que passam por baixo não atravessam o texto.
        p.rect(lr, 9.5, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.93 * a.max(0.5)), Stroke::new(1.0, with_alpha(col, (if hov { 0.9 } else if top3 { 0.5 } else { 0.3 }) * a)), egui::StrokeKind::Inside);
        p.galley(pos2(lr.left() + 9.0, lr.center().y - gal.size().y / 2.0), gal, STAR);
        if !arc {
            let cr = Rect::from_min_size(pos2(lr.right() - cnt.size().x - 12.0, lr.top() + 2.5), vec2(cnt.size().x + 8.0, 14.0));
            p.rect_filled(cr, 7.0, with_alpha(col, 0.16 * a));
            p.galley(pos2(cr.left() + 4.0, cr.center().y - cnt.size().y / 2.0), cnt, STAR);
        }
        if hov {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let src = match graph.kinds.get(g).copied() {
            Some("casa") => "casa: a Afiliação do perfil oficial, para quem não tem região conhecida",
            Some("personagem") => "variantes do mesmo personagem",
            _ => "região: a Origem do perfil oficial; sem Origem, entra pela afiliação, pela casa ou pela dupla de time — o hover de cada estrela diz o caminho",
        };
        let season = match graph.season {
            Some((sg, sid)) if sg == g => format!("\nTemporada: é a região de {}, o Resonator mais recente; o fundo do céu ganha a cor dela.", lib.resonator(sid).map(|r| loc(&r.name)).unwrap_or("—")),
            _ => String::new(),
        };
        if resp.on_hover_text(format!("{faction}: {count} estrelas ({src}). ✦ {guide}, a mais votada, no centro. Clique para ir até lá.{season}")).clicked() {
            send(ui.ctx(), SkyCmd::Focus(id));
        }
    }

    // Nomes das Constelações do Sentinela: "Time 1 · Jinzhou × Ragunna", do lado de fora da
    // figura; sem lugar livre, tenta um pouco mais longe e desiste (nunca cobre outro nome).
    for (at, col, n, factions, likes) in sentinel {
        let unite = if factions.is_empty() { "sem facção".to_string() } else { factions.join(" × ") };
        let gal = p.layout_no_wrap(format!("Time {n}"), FontId::new(FS_LABEL - 1.0, theme::strong()), col);
        let sub = p.layout_no_wrap(unite.clone(), FontId::proportional(FS_LABEL - 2.0), mix(MUTED, col, 0.4));
        let size = vec2(gal.size().x + sub.size().x + 30.0, 19.0);
        let Some(lr) = [0.0, 24.0, -24.0, 48.0].into_iter().map(|dy| Rect::from_center_size(at + vec2(0.0, dy), size)).find(|r| rect.shrink(4.0).contains_rect(*r) && !taken.iter().any(|t| t.expand(3.0).intersects(*r))) else { continue };
        taken.push(lr);
        p.rect(lr, 9.5, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.84), Stroke::new(1.0, with_alpha(col, 0.55)), egui::StrokeKind::Inside);
        // Losango do Sentinela à esquerda.
        let dc = pos2(lr.left() + 10.0, lr.center().y);
        p.add(egui::Shape::convex_polygon(vec![dc + vec2(0.0, -4.0), dc + vec2(4.0, 0.0), dc + vec2(0.0, 4.0), dc + vec2(-4.0, 0.0)], with_alpha(col, 0.9), Stroke::NONE));
        let gw = gal.size().x;
        p.galley(pos2(lr.left() + 19.0, lr.center().y - gal.size().y / 2.0), gal, col);
        p.galley(pos2(lr.left() + 25.0 + gw, lr.center().y - sub.size().y / 2.0), sub, MUTED);
        let which = if n == 1 { "o guia oficial mais curtido" } else { "o guia mais curtido com outros titulares" };
        ui.interact(lr, egui::Id::unique(("sky_sentinel", n)), Sense::hover())
            .on_hover_text(format!("Constelação do Sentinela · Time {n}\nDe {which} ({likes} curtidas).\nUne: {unite}."));
    }

    laps.lap("céu · rótulos");
    // --- Cartão de hover junto da estrela ---
    if let Some(i) = hovered {
        let s = &stars[i];
        let calls = cx.store.calls().get(&s.r.id).map_or(0, |v| v.len());
        let near = graph.neighbors(s.r.id).len();
        let el = element(lib, s.r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
        let hub = graph.groups.iter().find(|(_, m, _)| m.contains(&s.r.id)).map(|(_, _, name)| name.as_str());
        let place = graph.place.get(&s.r.id).copied().unwrap_or(0);
        // Na máquina do tempo, quem não tem banner datado (4★, Rover) fica desde o começo: o cartão diz.
        let undated = if when.is_some() && !tl.arrival.contains_key(&s.r.id) { " · sem data de chegada" } else { "" };
        let lines = [
            format!("{el} · {}{undated}", "★".repeat(s.r.rarity as usize)),
            format!("em {calls} outros times · {near} ligações"),
            match hub {
                _ if in_hole.contains(&i) => "no buraco negro · clique para resgatar".to_string(),
                // Diz por qual caminho do perfil a estrela entrou (nada fica sem explicação).
                Some(h) => {
                    let c = graph.house.get(&s.r.id).filter(|c| *c != h);
                    match (graph.why.get(&s.r.id).copied(), c) {
                        (Some("fixada"), _) => format!("{h} · conferida na wiki"),
                        (Some("afiliação"), _) => format!("{h} · citada na afiliação"),
                        (Some("casa"), Some(c)) => format!("{h} · pela casa {c}"),
                        (Some("nome"), _) => format!("{h} · mesmo personagem"),
                        (Some("time"), _) => format!("{h} · dupla de Time 1"),
                        (_, Some(c)) => format!("{h} · {c} · #{place}"),
                        _ => format!("constelação {h} · #{place}"),
                    }
                }
                None => match graph.house.get(&s.r.id) {
                    Some(c) => format!("estrela solta · {c} · #{place}"),
                    None => format!("estrela solta · centralidade #{place}"),
                },
            },
        ];
        let w = 236.0;
        let mut cr = Rect::from_min_size(shown[i].0 + vec2(22.0, 10.0), vec2(w, 82.0));
        if cr.right() > rect.right() - 8.0 {
            cr = cr.translate(vec2(-w - 44.0, 0.0));
        }
        if cr.bottom() > rect.bottom() - 8.0 {
            cr = cr.translate(vec2(0.0, -102.0));
        }
        p.rect(cr, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94), Stroke::new(1.0, with_alpha(s.color, 0.5)), egui::StrokeKind::Inside);
        p.text(cr.min + vec2(12.0, 10.0), Align2::LEFT_TOP, loc(&s.r.name), FontId::new(FS_CONTROL, theme::strong()), STAR);
        p.text(cr.min + vec2(12.0, 30.0), Align2::LEFT_TOP, &lines[0], FontId::proportional(FS_LABEL), s.color);
        p.text(cr.min + vec2(12.0, 46.0), Align2::LEFT_TOP, &lines[1], FontId::proportional(FS_LABEL - 1.0), MUTED);
        p.text(cr.min + vec2(12.0, 62.0), Align2::LEFT_TOP, &lines[2], FontId::proportional(FS_LABEL - 1.0), with_alpha(SYN, 0.9));
    }
    if let Some((_, wid)) = planet_hit {
        if let Some(w) = lib.weapon(wid) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let q = ptr.unwrap_or(rect.center()) + vec2(14.0, 14.0);
            let g = p.layout_no_wrap(format!("{} · {}", loc(&w.name), "★".repeat(w.rarity as usize)), FontId::proportional(FS_LABEL), STAR);
            let br = Rect::from_min_size(q, g.size() + vec2(16.0, 10.0));
            p.rect(br, 8.0, with_alpha(BASE, 0.94), Stroke::new(1.0, with_alpha(WEP, 0.6)), egui::StrokeKind::Inside);
            p.galley(br.min + vec2(8.0, 5.0), g, STAR);
        }
    } else if hovered.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Dica de rodapé (esquerda).
    // Dica de rodapé: teclas em "keycaps", e o que fazem.
    let steps = format!("rota de sinergia · {} passos", route.len().saturating_sub(1));
    let hint: Vec<(&str, &str)> = if !route.is_empty() {
        vec![("", steps.as_str()), ("Esc", "limpa")]
    } else if st.tour.is_some() {
        vec![("← →", "constelação anterior / próxima"), ("T", "para"), ("Esc", "sai")]
    } else if hovered.is_some() {
        vec![("clique", "seleciona"), ("duplo clique", "abre a ficha"), ("Shift+clique", "rota até a selecionada")]
    } else if !st.hints_pin && t_now - st.hints_t0 > 10.0 {
        // Depois dos primeiros segundos na tela, a lista vira só um "?" (clique ou ? a fixa).
        vec![("?", "atalhos")]
    } else {
        if !st.hints_pin {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((10.05 - (t_now - st.hints_t0)).max(0.05)));
        }
        // Na entrada, só o essencial (quatro gestos); a lista inteira fica no "?".
        if !st.hints_pin {
            vec![("roda", "zoom"), ("arraste", "mover"), ("0", "enquadrar"), ("/", "busca"), ("?", "mais atalhos")]
        } else {
            let mut h = vec![
                ("roda", "zoom"),
                ("arraste", "mover"),
                ("0", "enquadrar"),
                ("1–4", "arranjos"),
                ("/", "busca"),
                ("T", "passeio"),
                ("L", "camadas"),
                ("H", "recolher barra"),
                ("I", "painel"),
                ("M", "recolher painel"),
                ("C", "cinema"),
                ("A", "astrolábio"),
                ("F3", "desempenho"),
                ("◆", "pontos de ligação"),
            ];
            if w_bh > 0.5 {
                h.push(("B", "lente"));
            }
            h.push(("?", "esconder"));
            h
        }
    };
    let y = rect.bottom() - 20.0;
    // Começa depois do que flutua no canto de baixo à esquerda (Observatório, botão Menu).
    let mut x = st.blocked.iter().filter(|b| b.bottom() > y - 14.0 && b.left() < rect.left() + 80.0).map(|b| b.right() + 18.0).fold(rect.left() + 20.0, f32::max);
    // Termina antes do que ocupa a faixa de baixo mais à direita (cartão do passeio, painel): em
    // tela estreita, as últimas dicas somem inteiras em vez de passar por baixo.
    let stop = st.blocked.iter().filter(|b| b.top() < y + 9.0 && b.bottom() > y - 9.0 && b.left() > x).map(|b| b.left() - 14.0).fold(rect.right() - 20.0, f32::min);
    for (key, what) in hint {
        let font = FontId::proportional(FS_LABEL - 1.0);
        let need = if key.is_empty() { 0.0 } else { p.layout_no_wrap(key.to_owned(), font.clone(), MUTED).size().x + 15.0 } + p.layout_no_wrap(what.to_owned(), font, FAINT).size().x;
        if x + need > stop {
            break;
        }
        if !key.is_empty() {
            let g = p.layout_no_wrap(key.to_owned(), FontId::proportional(FS_LABEL - 1.0), MUTED);
            let kr = Rect::from_min_size(pos2(x, y - 9.0), vec2(g.size().x + 10.0, 18.0));
            p.rect(kr, 5.0, with_alpha(CONTROL, 0.7), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8)), egui::StrokeKind::Inside);
            p.galley(pos2(kr.left() + 5.0, y - g.size().y / 2.0), g, MUTED);
            x = kr.right() + 5.0;
        }
        let r = p.text(pos2(x, y), Align2::LEFT_CENTER, what, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, 0.9));
        // O "?" é clicável: fixa ou esconde a lista de atalhos.
        if key == "?" {
            let hit = Rect::from_min_max(pos2(x - 26.0, y - 10.0), pos2(r.right() + 2.0, y + 10.0));
            let resp = ui.interact(hit, egui::Id::unique("sky_hints_toggle"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                st.hints_pin = !st.hints_pin;
            }
        }
        x = r.right() + 14.0;
    }

    // Legenda das linhas (só no Céu, com as constelações à vista): o que é traço fino, traço
    // com brilho, ponte e estrela-guia. Recolhida, é uma pílula no canto.
    if w_con > 0.5 && st.mode == Mode::Synergy {
        let left = st.blocked.iter().filter(|b| b.bottom() > rect.bottom() - 60.0 && b.left() < rect.left() + 80.0).map(|b| b.right() + 18.0).fold(rect.left() + 20.0, f32::max);
        let pill = Rect::from_min_size(pos2(left, rect.bottom() - 62.0), vec2(92.0, 24.0));
        let resp = ui.interact(pill, egui::Id::unique("sky_legend"), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let open = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_legend_open"), st.legend_open, crate::motion::QUICK);
        p.rect(pill, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.85), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.6 + 0.4 * hov)), egui::StrokeKind::Inside);
        p.text(pill.center(), Align2::CENTER_CENTER, if st.legend_open { "Legenda  ⌃" } else { "Legenda  ⌄" }, FontId::proportional(FS_LABEL - 1.0), mix(MUTED, STAR, hov));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            st.legend_open = !st.legend_open;
        }
        if open > 0.01 {
            let rows: Vec<(u8, &str)> = {
                let mut v = vec![(0u8, "Mesma constelação (região ou casa)"), (1, "Também jogam juntos nos guias"), (2, "Ponte: as duas constelações jogam juntas"), (3, "Estrela-guia: a mais votada da constelação")];
                if w_bh > 0.5 {
                    v.push((4, "Buraco negro: sem laço nos guias"));
                }
                v
            };
            let h = 14.0 + rows.len() as f32 * 22.0;
            let panel = Rect::from_min_size(pos2(left, pill.top() - 8.0 - h), vec2(300.0, h));
            let a = open;
            p.rect(panel, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.92 * a), Stroke::new(1.0, with_alpha(LINE, a)), egui::StrokeKind::Inside);
            let col = with_alpha(mix(SYN, STAR, 0.3), a);
            for (k, (kind, txt)) in rows.iter().enumerate() {
                let cy = panel.top() + 18.0 + k as f32 * 22.0;
                let (s0, s1) = (pos2(panel.left() + 14.0, cy), pos2(panel.left() + 50.0, cy));
                match kind {
                    0 => {
                        p.line_segment([s0, s1], Stroke::new(0.8, with_alpha(col, 0.6 * a)));
                    }
                    1 => {
                        p.line_segment([s0, s1], Stroke::new(6.0, with_alpha(col, 0.08 * a)));
                        p.line_segment([s0, s1], Stroke::new(2.0, with_alpha(col, 0.9 * a)));
                    }
                    2 => {
                        let pts: Vec<Pos2> = (0..=12).map(|j| {
                            let t = j as f32 / 12.0;
                            pos2(egui::lerp(s0.x..=s1.x, t), cy + 5.0 - (t * (1.0 - t) * 4.0) * 9.0)
                        }).collect();
                        p.add(egui::Shape::line(pts, Stroke::new(1.6, with_alpha(mix(CONSTELLATION[0], CONSTELLATION[1], 0.5), 0.8 * a))));
                    }
                    3 => {
                        let c = pos2((s0.x + s1.x) / 2.0, cy);
                        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                            p.line_segment([c - d * 8.0, c + d * 8.0], Stroke::new(1.0, with_alpha(STAR, 0.7 * a)));
                        }
                        p.circle_filled(c, 2.5, with_alpha(STAR, a));
                    }
                    _ => {
                        let c = pos2((s0.x + s1.x) / 2.0, cy);
                        p.circle_filled(c, 6.0, with_alpha(BASE, a));
                        p.circle_stroke(c, 7.5, Stroke::new(1.2, with_alpha(HOLE, 0.8 * a)));
                    }
                }
                p.text(pos2(panel.left() + 62.0, cy), Align2::LEFT_CENTER, *txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(TEXT, a));
            }
        }
    }

    let card_links: Vec<(Pos2, Pos2, Color32)> = fi.map(|fi| lk.iter().filter_map(|l| idx_of(l.id).filter(|i| visible(&stars[*i])).map(|i| (units[fi], units[i], l.color()))).collect()).unwrap_or_default();

    laps.lap("céu · hover");
    // --- Abertura da ficha (duplo clique ou "Abrir ficha"): convocação ---
    // 0–0,30: um cometa na cor do elemento cai na estrela; 0,30: impacto (anéis e clarão);
    // 0,32–0,62: o retrato do Resonator nasce da estrela (cresce com um leve passo além do
    // tamanho final), cercado por órbitas com satélites e raios que giram; o nome, o elemento e as
    // estrelas de raridade sobem embaixo; 0,5–1: a câmera mergulha, as estrelas viram riscos e a
    // noite fecha atrás do retrato; no fim, o próprio retrato voa até o hero da ficha.
    const WARP: f32 = 1.3;
    if let Some((wid, t0)) = st.warp {
        let k = ((t_now - t0) as f32 / WARP).clamp(0.0, 1.0);
        match idx_of(wid) {
            Some(i) => {
                let pos = shown[i].0;
                let col = stars[i].color;
                let hot = mix(col, STAR, 0.55);
                // Câmera: centra na estrela; depois do impacto, mergulha.
                st.zoom_t = if k < 0.5 { st.zoom_t.max(2.2) } else { 6.5 };
                // Mira onde a estrela está agora (com órbitas ela não está no lugar do arranjo).
                let w_now = c0 + (screen[i] - c0 - pan) / zoom;
                st.pan_t = -(w_now - c0) * st.zoom_t;
                st.follow = None;
                // Cometa.
                if k < 0.32 {
                    let kc = (k / 0.30).min(1.0);
                    let kc = kc * kc; // acelera ao cair
                    let from = pos + vec2(-rect.width() * 0.28, -rect.height() * 0.42);
                    let along = |t: f32| {
                        let d = pos - from;
                        let n = vec2(-d.y, d.x).normalized();
                        from + d * t + n * (PI * t).sin() * 46.0
                    };
                    for j in (0..18).rev() {
                        let t = (kc - j as f32 * 0.028).max(0.0);
                        let a = (1.0 - j as f32 / 18.0) * 0.8;
                        p.circle_filled(along(t), 3.2 * (1.0 - j as f32 / 22.0), with_alpha(if j < 3 { hot } else { col }, a));
                    }
                    let head = along(kc);
                    radial(&p, head, Vec2::splat(46.0), with_alpha(col, 0.55));
                    p.circle_filled(head, 3.4, STAR);
                }
                // Impacto.
                if (0.29..0.75).contains(&k) {
                    let ki = (k - 0.29) / 0.46;
                    p.circle_stroke(pos, 10.0 + 220.0 * ease_out(ki), Stroke::new(2.4 * (1.0 - ki), with_alpha(hot, 0.85 * (1.0 - ki))));
                    p.circle_stroke(pos, 6.0 + 120.0 * ease_out(ki), Stroke::new(1.0, with_alpha(col, 0.6 * (1.0 - ki))));
                    radial(&p, pos, Vec2::splat(60.0 + 200.0 * ki), with_alpha(col, 0.5 * (1.0 - ki)));
                }
                // Mergulho: riscos de velocidade saindo da estrela.
                if k > 0.5 {
                    let e = ((k - 0.5) / 0.5).powi(2);
                    let mut rng = Rng::new(wid as u64 * 13 + 1);
                    let mut streaks = vec![];
                    for _ in 0..72 {
                        let a = rng.next() * TAU;
                        let d0 = (18.0 + rng.next() * 380.0) * (1.0 + 3.2 * e);
                        let len = 12.0 + 300.0 * e * (0.4 + rng.next());
                        let dir = vec2(a.cos(), a.sin());
                        let c = if rng.next() < 0.3 { col } else { STAR };
                        streaks.push(egui::Shape::line_segment([pos + dir * d0, pos + dir * (d0 + len)], Stroke::new(0.6 + 1.2 * e, with_alpha(c, 0.55 * (1.0 - (e - 0.6).max(0.0) / 0.4)))));
                    }
                    p.extend(streaks);
                }
                // A noite fecha atrás do retrato (a ficha abre sobre ela).
                if k > 0.62 {
                    let v = ((k - 0.62) / 0.38).clamp(0.0, 1.0);
                    p.rect_filled(rect, 0.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.92 * v * v));
                    radial(&p, pos, Vec2::splat(180.0), with_alpha(col, 0.35 * v));
                }
                // Convocação: o retrato nasce da estrela.
                let ks = ((k - 0.32) / 0.30).clamp(0.0, 1.0);
                let size = 112.0 * back_out(ks);
                if ks > 0.0 {
                    let spin = (t_now - t0) as f32;
                    // Raios girando devagar, mais fortes na chegada.
                    let ray_a = 0.30 * (1.0 - (ks - 1.0).abs()).max(0.4) * (1.0 - ((k - 0.85) / 0.15).clamp(0.0, 1.0));
                    let rays: Vec<egui::Shape> = (0..14)
                        .map(|j| {
                            let a = j as f32 / 14.0 * TAU + spin * 0.35;
                            let d = vec2(a.cos(), a.sin());
                            let l = if j % 2 == 0 { 150.0 } else { 96.0 };
                            egui::Shape::line_segment([pos + d * (size * 0.6), pos + d * (size * 0.6 + l * ks)], Stroke::new(1.0, with_alpha(if j % 2 == 0 { hot } else { col }, ray_a)))
                        })
                        .collect();
                    p.extend(rays);
                    radial(&p, pos, Vec2::splat(size * 2.4), with_alpha(col, 0.45 * ks));
                    // Três órbitas com um satélite cada, em velocidades e sentidos diferentes.
                    for (j, (rr, sp)) in [(0.70, 1.4), (0.86, -0.9), (1.04, 0.6)].into_iter().enumerate() {
                        let orb = size * rr;
                        p.circle_stroke(pos, orb, Stroke::new(1.0, with_alpha(col, (0.55 - 0.13 * j as f32) * ks)));
                        let a = spin * sp + j as f32 * 2.1;
                        let sat = pos + vec2(a.cos(), a.sin()) * orb;
                        radial(&p, sat, Vec2::splat(18.0), with_alpha(hot, 0.6 * ks));
                        p.circle_filled(sat, 2.4, with_alpha(STAR, ks));
                    }
                    let ar = Rect::from_center_size(pos, Vec2::splat(size.max(2.0)));
                    p.circle_filled(pos, size * 0.5 + 3.0, theme::hex_color("#05070E").unwrap_or(BASE));
                    avatar(ui, cx.store, ar, stars[i].r.icon.as_deref(), col);
                    // Brilho que passa pelo retrato logo depois de nascer.
                    if (0.0..1.0).contains(&((k - 0.5) / 0.14)) {
                        let kb = (k - 0.5) / 0.14;
                        p.circle_stroke(pos, size * 0.5 + 2.0 + 10.0 * kb, Stroke::new(2.0 * (1.0 - kb), with_alpha(STAR, 0.8 * (1.0 - kb))));
                    }
                    // Nome, elemento e raridade sobem embaixo.
                    let kn = ((k - 0.48) / 0.22).clamp(0.0, 1.0);
                    if kn > 0.0 {
                        let e = ease_out(kn);
                        let y = pos.y + size * 0.62 + 18.0 + (1.0 - e) * 14.0;
                        p.text(pos2(pos.x, y), Align2::CENTER_TOP, loc(&stars[i].r.name).to_uppercase(), FontId::new(FS_READOUT, theme::strong()), with_alpha(STAR, e));
                        let el = element(lib, stars[i].r.element_id).map(|x| loc(&x.name)).unwrap_or("");
                        let sub = format!("{el}  {}", "★".repeat(stars[i].r.rarity as usize));
                        p.text(pos2(pos.x, y + 30.0), Align2::CENTER_TOP, sub, FontId::proportional(FS_LABEL + 1.0), with_alpha(mix(col, STAR, 0.3), e * 0.9));
                    }
                }
                ui.ctx().request_repaint();
                if k >= 1.0 {
                    st.warp = None;
                    st.opened = Some(wid);
                    // O retrato convocado é o que voa para o hero da ficha.
                    let (from, r) = if size > 4.0 { (Rect::from_center_size(pos, Vec2::splat(size)), size * 0.5) } else { (Rect::from_center_size(pos, Vec2::splat(rad_of(i).max(14.0) * 2.0)), rad_of(i).max(14.0)) };
                    crate::motion::launch(ui.ctx(), from, r);
                    cx.actions.push(Action::Go(View::Resonator(wid)));
                }
            }
            None => st.warp = None,
        }
    }

    laps.lap("céu · convocação");
    // --- Volta da ficha: o caminho inverso da convocação ---
    // A câmera começa no mergulho (colada na estrela) e recua até onde estava; o retrato chega
    // grande, cercado pelas órbitas, e encolhe girando de volta para dentro da estrela; a noite
    // abre; no fim a estrela devolve a luz: onda de choque e faíscas na cor do elemento.
    const RET: f32 = 1.15;
    if let Some((rid, t0, init)) = st.ret {
        let k = ((t_now - t0) as f32 / RET).clamp(0.0, 1.0);
        match idx_of(rid) {
            Some(i) => {
                if !init {
                    let (z, pan_back) = st.pre_cam.take().unwrap_or((1.0, Vec2::ZERO));
                    st.zoom = 6.5;
                    // Onde a estrela está de fato (órbitas, lente do buraco negro), não o arranjo.
                    let w_now = c0 + (screen[i] - c0 - pan) / zoom;
                    st.pan = -(w_now - c0) * 6.5;
                    st.follow = None;
                    st.zoom_t = z;
                    st.pan_t = pan_back;
                    st.ret = Some((rid, t0, true));
                }
                let pos = shown[i].0;
                let col = stars[i].color;
                let hot = mix(col, STAR, 0.55);
                let spin = (t_now - t0) as f32;
                // Noite abrindo.
                let veil = 1.0 - smooth(k / 0.5);
                if veil > 0.0 {
                    p.rect_filled(rect, 0.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.9 * veil));
                }
                // Retrato encolhendo de volta (acelera no fim) com as órbitas fechando.
                let ks = (k / 0.55).clamp(0.0, 1.0);
                let size = 112.0 * (1.0 - ks * ks * ks);
                if size > 2.0 {
                    radial(&p, pos, Vec2::splat(size * 2.2), with_alpha(col, 0.4 * (1.0 - ks)));
                    for (j, (rr, sp)) in [(0.70, 3.2), (0.86, -2.4), (1.04, 1.6)].into_iter().enumerate() {
                        let orb = size * rr * (1.0 - 0.3 * ks);
                        p.circle_stroke(pos, orb, Stroke::new(1.0, with_alpha(col, (0.5 - 0.12 * j as f32) * (1.0 - ks))));
                        let a = spin * sp * (1.0 + 2.0 * ks) + j as f32 * 2.1;
                        p.circle_filled(pos + vec2(a.cos(), a.sin()) * orb, 2.2, with_alpha(STAR, 1.0 - ks));
                    }
                    p.circle_filled(pos, size * 0.5 + 3.0, with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 1.0 - ks * 0.5));
                    avatar(ui, cx.store, Rect::from_center_size(pos, Vec2::splat(size)), stars[i].r.icon.as_deref(), col);
                    let kn = 1.0 - (k / 0.3).min(1.0);
                    if kn > 0.0 {
                        p.text(pos2(pos.x, pos.y + size * 0.62 + 18.0 - (1.0 - kn) * 12.0), Align2::CENTER_TOP, loc(&stars[i].r.name).to_uppercase(), FontId::new(FS_READOUT, theme::strong()), with_alpha(STAR, kn));
                    }
                }
                // A estrela devolve a luz.
                if k > 0.5 {
                    let kr = (k - 0.5) / 0.5;
                    p.circle_stroke(pos, 8.0 + 180.0 * ease_out(kr), Stroke::new(2.0 * (1.0 - kr), with_alpha(hot, 0.8 * (1.0 - kr))));
                    radial(&p, pos, Vec2::splat(40.0 + 90.0 * (1.0 - kr)), with_alpha(col, 0.55 * (1.0 - kr)));
                    let mut rng = Rng::new(rid as u64 * 7 + 3);
                    for _ in 0..14 {
                        let a = rng.next() * TAU;
                        let d = (24.0 + 70.0 * rng.next()) * ease_out(kr);
                        p.circle_filled(pos + vec2(a.cos(), a.sin()) * d, 1.6 * (1.0 - kr) + 0.4, with_alpha(if rng.next() < 0.5 { hot } else { col }, 1.0 - kr));
                    }
                }
                ui.ctx().request_repaint();
                if k >= 1.0 {
                    st.ret = None;
                    st.ripple = Some((rid, t_now));
                }
            }
            None => st.ret = None,
        }
    }

    laps.lap("céu · volta");
    // --- Zoom infinito: o sistema da estrela, por cima de tudo ---
    let sys_hit = match st.sys.id.and_then(idx_of) {
        Some(i) => system::draw(ui, cx, lib, st, shown[i].0, rect, plot, zoom, ptr, dt, reduced),
        None => {
            st.sys.w = 0.0;
            None
        }
    };
    laps.lap("céu · sistema");
    // --- Cliques ---
    let shift = ui.input(|i| i.modifiers.shift);
    if st.warp.is_some() {
        // Durante a abertura, o céu não reage a cliques.
    } else if let Some(h) = sys_hit.filter(|_| resp.clicked()) {
        match h {
            system::Hit::Center => {
                if let Some(id) = st.sys.id {
                    open_sheet(st, cx, id, t_now, reduced);
                }
            }
            system::Hit::Skill(j) => st.sys.pick = if st.sys.pick == Some(system::Pick::Skill(j)) { None } else { Some(system::Pick::Skill(j)) },
            system::Hit::Chain(j) => st.sys.pick = if st.sys.pick == Some(system::Pick::Chain(j)) { None } else { Some(system::Pick::Chain(j)) },
            system::Hit::Weapon(w) => cx.actions.push(Action::Go(View::Weapon(w))),
            // Colega do time: a câmera viaja até ele, que vira o sistema.
            system::Hit::Mate(m) => {
                st.select(Some(m), t_now);
                st.fly = Some(m);
            }
            system::Hit::Item(_) => {}
        }
    } else if let Some((hr, wid)) = planet_hit.filter(|_| resp.clicked() || resp.double_clicked()) {
        if resp.double_clicked() {
            crate::motion::launch(ui.ctx(), hr.shrink(hr.width() * 0.15), hr.width() * 0.35);
            cx.actions.push(Action::Go(View::Weapon(wid)));
        } else {
            // Um clique: minifoco na arma (quem a tem como recomendada acende).
            if st.sel != focus_id {
                st.select(focus_id, t_now);
            }
            st.weapon = if st.weapon == Some(wid) { None } else { Some(wid) };
        }
    } else if resp.double_clicked() {
        match hovered {
            Some(i) if reduced => cx.actions.push(Action::Go(View::Resonator(stars[i].r.id))),
            Some(i) => open_sheet(st, cx, stars[i].r.id, t_now, false),
            None => st.fit(),
        }
    } else if let (Some(from), true) = (st.feats.picking, resp.clicked() && ptr.is_some()) {
        // Estrela binária: o clique escolhe o par.
        if let Some(i) = hovered.filter(|i| stars[*i].r.id != from) {
            st.feats.compare = Some((from, stars[i].r.id));
            st.feats.picking = None;
        }
    } else if resp.clicked() && ptr.is_some() {
        match (hovered, shift, st.sel) {
            // Clique numa estrela do disco: resgata (volta ao lugar pelo caminho inverso).
            (Some(i), _, _) if in_hole.contains(&i) => {
                let id = stars[i].r.id;
                if st.swallowed.contains(&id) {
                    st.swallowed.retain(|x| *x != id);
                } else if !st.rescued.contains(&id) {
                    st.rescued.push(id);
                }
                st.hole_anim.insert(id, (t_now, false));
            }
            // Astrolábio: clicar num parceiro do anel troca a escolha (não muda o foco).
            (Some(i), _, _) if astrolabe::click(st, stars[i].r.id) => {}
            (Some(i), true, Some(from)) if from != stars[i].r.id => st.route = Some((from, stars[i].r.id)),
            (Some(i), _, _) => {
                st.route = None;
                st.select(Some(stars[i].r.id), t_now);
            }
            (None, _, _) => {
                st.route = None;
                st.sys.pick = None;
                st.select(None, t_now);
            }
        }
    }

    laps.lap("céu · cliques");
    // --- Cartão do Observatório (barra lateral) ---
    let inv = |s: Pos2| ((c0 + (s - c0 - pan) / zoom) - plot.min) / plot.size();
    let v0 = inv(rect.min);
    let v1 = inv(rect.max);
    let counts = [
        focus_id.map_or(0, |f| graph.neighbors(f).len()),
        const_count,
        0,
        in_hole.len(),
        const_count,
        fd.meteors.len(),
        fd.schedule.as_ref().map_or(0, |s| lib.resonators.iter().filter(|r| matches!(s.when(r.name.get("en").map(String::as_str).unwrap_or_default(), fd.now), tethys_sync::convene::When::Open(_) | tethys_sync::convene::When::Next(_))).count()),
        lib.resonators.iter().filter(|r| !fd.roster.has(r.id)).count(),
        fd.belt.len(),
        fd.trend.len(),
        rel.team.len() + rel.team2.len(),
        rel.calls.len(),
        rel.rec_weapons.len(),
        rel.farm.len(),
        cx.favorites.len(),
        roster.as_ref().map_or(0, |ro| ro.owned.len()),
    ];
    let card = SkyCard {
        focus: focus_id,
        why,
        dots: card_dots,
        focus_at: fi.map(|i| (units[i], stars[i].color)),
        view: Rect::from_min_max(v0.to_pos2(), v1.to_pos2()),
        // O Observatório mostra o efetivo: camada indisponível no arranjo aparece desligada.
        layers: std::array::from_fn(|i| st.on(Layer::ALL[i])),
        counts,
        mode: st.mode.label(),
        sweep: (inv(sw_o).to_pos2(), sw_c, if reduced { 1.0 } else { (since / 1.4).min(1.0) }),
        links: card_links,
        aspect: plot.width() / plot.height().max(1.0),
    };
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(CARD_ID), card));

    // Quadros: contínuos só enquanto algo se mexe; luzes a ~30 fps com estrela selecionada.
    let mode_anim = mk < 1.0;
    let animating = (lens_a > 0.0 && lens_a < 1.0) || resp.dragged() || moving || entering || mode_anim;
    if animating {
        ui.ctx().request_repaint();
    } else if !reduced && (flowing || (favs && !cx.favorites.is_empty()) || st.feats.compare.is_some() || [Layer::Horizon, Layer::Fog, Layer::Belt, Layer::Trend].iter().any(|l| st.on(*l))) {
        crate::motion::ambient(ui.ctx(), 33);
    }
    (focus_id, why)
}

// ---------------------------------------------------------------------------
// Controles flutuantes
// ---------------------------------------------------------------------------

/// Barra superior: título, arranjos, camadas e filtros à esquerda; busca à direita.
#[allow(clippy::too_many_arguments)]
fn hud(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, matches: &[u32], hk: f32) {
    let now = ui.input(|i| i.time);
    let row2_key = egui::Id::unique("sky_hud_row2");
    let row2: Vec2 = ui.ctx().data(|d| d.get_temp(row2_key)).unwrap_or(vec2(640.0, 30.0));
    // --- Esquerda: título + arranjos; embaixo, camadas e filtros ---
    let left = Rect::from_min_size(area.min + vec2(16.0, 14.0), vec2((area.width() - 32.0 - 300.0).max(300.0), 120.0));
    let counts = card(ui.ctx()).map(|c| c.counts).unwrap_or_default();
    let shown = lib.resonators.iter().filter(|r| !st.hidden.contains(&r.element_id) && !st.absent.contains(&r.id) && (st.rarity == 0 || r.rarity == st.rarity)).count();
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            let mut split = 0.0;
            // Fio acima das camadas abertas (y e abertura), de ponta a ponta como o de cima.
            let mut split2: Option<(f32, f32)> = None;
            let fr = glass()
                .inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 })
                .show(ui, |ui| {
                    // Linha 1: marca, contagem e arranjos.
                    let row1 = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (d, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                            ui.painter().circle_filled(d.center(), 12.0, with_alpha(SYN, 0.10));
                            ui.painter().circle_stroke(d.center(), 12.0, Stroke::new(1.0, with_alpha(SYN, 0.45)));
                            // Satélite no anel da marca.
                            let a = -0.8f32;
                            ui.painter().circle_filled(d.center() + vec2(a.cos(), a.sin()) * 12.0, 1.6, STAR);
                            ui.painter().text(d.center(), Align2::CENTER_CENTER, "✦", FontId::proportional(13.0), STAR);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(RichText::new("Céu do Tethys").family(theme::strong()).size(FS_BODY + 1.0).color(STAR));
                                let sub = if shown == lib.resonators.len() { format!("{shown} estrelas") } else { format!("{shown} de {} estrelas", lib.resonators.len()) };
                                ui.label(RichText::new(sub).size(FS_LABEL - 1.0).color(FAINT));
                            });
                            ui.add_space(14.0);
                            let labels: Vec<&str> = Mode::ALL.iter().map(|m| m.label()).collect();
                            let cur = Mode::ALL.iter().position(|m| *m == st.mode).unwrap_or(0);
                            if let Some(i) = segmented(ui, &labels, cur, &Mode::ALL.map(|m| m.hint())) {
                                st.switch_mode(Mode::ALL[i], now);
                            }
                            // Recolher/expandir a barra (camadas e filtros também estão no Observatório).
                            ui.add_space(2.0);
                            let (b, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                            ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.03 + 0.08 * hov));
                            // Seta lateral: a barra recolhe para a esquerda (←) e abre para a direita (→);
                            // gira suave entre os dois sentidos.
                            theme::icon_rotated(ui.painter(), b.center(), theme::icon::CHEVRON_RIGHT, 16.0, mix(MUTED, STAR, hov), PI * hk);
                            let tip = if st.hud_min { "Mostrar camadas e filtros" } else { "Recolher a barra (camadas e filtros seguem no Observatório)" };
                            if super::action_tip(resp, tip, Some("H")).clicked() {
                                st.hud_min = !st.hud_min;
                            }
                        })
                        .response
                        .rect;
                    split = row1.bottom() + 6.0;
                    if hk <= 0.01 {
                        return;
                    }
                    // Linha 2 (abre e fecha com altura e largura animadas): camadas (com quantas
                    // relações a estrela em foco tem em cada) e filtros.
                    // Recolher corre da direita para a esquerda: primeiro a largura encolhe até a
                    // linha de cima, depois a altura fecha (expandir faz o caminho inverso).
                    // Largura = a das duas linhas (Céu + Filtrar; Relações embaixo).
                    let maxw = ui.available_width();
                    let kw = smooth(((hk - 0.3) / 0.7).clamp(0.0, 1.0));
                    let kh = ease_out((hk / 0.3).min(1.0));
                    let w = egui::lerp(row1.width()..=row2.x.clamp(row1.width(), maxw), kw);
                    // Camadas abertas: o próprio vidro cresce para baixo e mostra as cápsulas
                    // (em vez de um menu solto por cima do céu).
                    let lk_raw = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_layers_open"), st.layers_open, if theme::reduced(ui.ctx()) { 0.0 } else { 0.26 });
                    let lk = crate::motion::ease_in_out(lk_raw);
                    if lk_raw > 0.0 && lk_raw < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let lay_key = egui::Id::unique("sky_hud_layers_h");
                    let lay_h: f32 = ui.ctx().data(|d| d.get_temp(lay_key)).unwrap_or(86.0);
                    let row2_h = row2.y.clamp(30.0, 120.0);
                    let (slot, _) = ui.allocate_exact_size(vec2(w, (12.0 + row2_h + lk * (12.0 + lay_h)) * kh), Sense::hover());
                    let inner = Rect::from_min_size(slot.min + vec2(0.0, 12.0), vec2(maxw, 30.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)));
                    child.set_clip_rect(ui.clip_rect().intersect(slot.expand2(vec2(2.0, 2.0))));
                    child.multiply_opacity(kh * (0.35 + 0.65 * kw));
                    // Painel das camadas, logo abaixo da linha 2 (desliza um pouco ao abrir).
                    let lay_top = inner.top() + row2_h + 12.0;
                    let lay_rect = Rect::from_min_size(pos2(slot.left(), lay_top - 6.0 * (1.0 - lk)), vec2(w, lay_h));
                    let mut lay = ui.new_child(egui::UiBuilder::new().max_rect(lay_rect).layout(egui::Layout::top_down(egui::Align::Min)));
                    lay.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(pos2(slot.left() - 2.0, lay_top - 7.0), slot.max + vec2(2.0, 2.0))));
                    lay.multiply_opacity(kh * lk);
                    let ui = &mut child;
                    ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
                    let r2 = ui.scope(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        // Três cápsulas que quebram em duas linhas: o que o céu desenha e os
                        // filtros em cima; as relações da estrela em foco embaixo (contagem só
                        // nelas: é o número da estrela em foco).
                        // Uma linha só: as camadas (o que o céu desenha e as relações da estrela
                        // em foco) num menu, e os filtros à vista. Antes eram três grupos de
                        // chips em duas linhas, mais pesados que o próprio céu.
                        ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        let n_on = Layer::ALL.iter().filter(|l| st.available(**l) && st.on(**l)).count();
                        let n_ok = Layer::ALL.iter().filter(|l| st.available(**l)).count();
                        // Botão que abre as camadas dentro do próprio vidro; a seta gira.
                        let b = ui.add(
                            egui::Button::new(RichText::new(format!("Camadas  {n_on}/{n_ok}      ")).size(FS_LABEL).color(TEXT))
                                .fill(with_alpha(STAR, 0.04 + 0.05 * lk))
                                .stroke(Stroke::new(1.0, with_alpha(mix(LINE_STRONG, STAR, 0.3 * lk), 0.7 + 0.3 * lk)))
                                .corner_radius(8)
                                .min_size(vec2(0.0, 30.0)),
                        );
                        theme::icon_rotated(ui.painter(), pos2(b.rect.right() - 15.0, b.rect.center().y), theme::icon::CHEVRON_RIGHT, 14.0, mix(MUTED, STAR, lk), FRAC_PI_2 - PI * lk);
                        if b.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if super::action_tip(b, if st.layers_open { "Fechar as camadas" } else { "O que o céu desenha e as relações da estrela em foco" }, Some("L")).clicked() {
                            st.layers_open = !st.layers_open;
                        }
                        hud_group(ui, "Filtrar", |ui| {
                            element_tray(ui, cx, lib, st);
                            let (sep, _) = ui.allocate_exact_size(vec2(9.0, 30.0), Sense::hover());
                            ui.painter().vline(sep.center().x, sep.y_range().shrink(8.0), Stroke::new(1.0, LINE));
                            rarity_tray(ui, st);
                            if !st.hidden.is_empty() || st.rarity != 0 {
                                let (b, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                                ui.painter().circle_filled(b.center(), 11.0, with_alpha(STAR, 0.04 + 0.08 * hov));
                                ui.painter().text(b.center(), Align2::CENTER_CENTER, "×", FontId::proportional(16.0), mix(MUTED, STAR, hov));
                                if super::action_tip(resp, "Limpar filtros", None).clicked() {
                                    st.hidden.clear();
                                    st.rarity = 0;
                                }
                            }
                        });
                        });
                    });
                    let sz = r2.response.rect.size();
                    ui.ctx().data_mut(|d| d.insert_temp(row2_key, sz));
                    // Camadas: dois grupos, rótulo à esquerda e as cápsulas ao lado.
                    if lk > 0.001 {
                        let top = lay.max_rect().top();
                        split2 = Some((top - 6.0, lk));
                        lay.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        for (gi, (title, note, ls, with_n)) in [
                            ("CÉU", None, &Layer::ALL[..SKY_LAYERS], false),
                            ("RELAÇÕES DA ESTRELA EM FOCO", st.sel.is_none().then_some("escolha uma estrela no céu"), &Layer::ALL[SKY_LAYERS..], true),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if gi > 0 {
                                lay.add_space(S1);
                            }
                            // Título do grupo; o aviso vai na mesma linha, mais apagado.
                            lay.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(RichText::new(title).size(FS_LABEL - 1.0).color(FAINT).extra_letter_spacing(1.0));
                                if let Some(n) = note {
                                    ui.label(RichText::new(n).size(FS_LABEL - 1.0).color(with_alpha(FAINT, 0.6)));
                                }
                            });
                            // Quebra de linha dentro da largura do vidro (nunca corta a última cápsula).
                            lay.scope(|ui| {
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.set_max_width(w);
                                    for l in ls {
                                        let ok = st.available(*l);
                                        let on = st.on(*l);
                                        let n = if with_n { counts[*l as usize] } else { 0 };
                                        // `add_enabled_ui` cria um sub-Ui que não quebra linha: a
                                        // quebra é decidida aqui, com a largura medida antes.
                                        if layer_chip_w(ui, *l, n) > ui.available_size_before_wrap().x {
                                            ui.end_row();
                                        }
                                        let resp = ui.add_enabled_ui(ok, |ui| layer_chip(ui, *l, on, n)).inner;
                                        let why = if st.mode == Mode::Elements { "em Elementos (os grupos são os aglomerados de elemento)" } else { "na Linha do tempo (a posição das estrelas é a data)" };
                                        let resp = resp.on_disabled_hover_text(format!("{}: indisponível {why}.", l.label()));
                                        if ok && resp.clicked() {
                                            st.layers[*l as usize] = !st.layers[*l as usize];
                                        }
                                        // Órbitas ligadas: a velocidade fica colada na cápsula.
                                        if *l == Layer::Orbits && on {
                                            orbit_speed_seg(ui, st);
                                        }
                                    }
                                });
                            });
                        }
                        let h = lay.min_rect().bottom() - top;
                        ui.ctx().data_mut(|d| d.insert_temp(lay_key, h));
                    }
                })
                .response
                .rect;
            // Fio entre as duas linhas, de ponta a ponta do vidro.
            if hk > 0.01 {
                ui.painter().hline((fr.left() + 1.0)..=(fr.right() - 1.0), split, Stroke::new(1.0, with_alpha(LINE, 0.8 * hk)));
            }
            if let Some((y, k)) = split2 {
                ui.painter().hline((fr.left() + 1.0)..=(fr.right() - 1.0), y, Stroke::new(1.0, with_alpha(LINE, 0.8 * hk * k)));
            }
            fr
        })
        .inner;
    st.blocked.push(r);

    // --- Direita: busca + painel ---
    let right = Rect::from_min_size(pos2(area.right() - 16.0 - 300.0, area.top() + 14.0), vec2(300.0, 44.0));
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            glass().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    // Não é a busca do app (barra de título, Ctrl+K): esta leva a câmera até a
                    // estrela. Ícone e texto próprios para as duas não parecerem a mesma coisa.
                    ui.painter().text(ir.center(), Align2::CENTER_CENTER, "✦", FontId::proportional(13.0), MUTED);
                    let before = st.query.clone();
                    let search = ui.add(egui::TextEdit::singleline(&mut st.query).id(egui::Id::unique("sky_search")).hint_text("Achar no céu: estrela, região, 5★  ( / )").frame(egui::Frame::NONE).desired_width(168.0));
                    if st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::Slash)) && ui.memory(|m| m.focused().is_none()) {
                        search.request_focus();
                    }
                    if st.query != before {
                        st.sugg = 0;
                    }
                    if search.has_focus() {
                        st.sugg_open = true;
                        // Setas: percorrem as sugestões e a câmera passeia até cada uma (prévia).
                        let (down, up) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
                        let n = suggestions(cx, lib, st, matches).len();
                        if n > 0 && (down || up) {
                            st.sugg = if down { (st.sugg + 1) % n } else { (st.sugg + n - 1) % n };
                            st.fly = suggestions(cx, lib, st, matches).get(st.sugg).copied();
                        }
                    }
                    // Enter: a sugestão marcada (setas) ganha foco e a câmera vai até ela;
                    // Shift+Enter abre a ficha direto (com a animação).
                    if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let list = suggestions(cx, lib, st, matches);
                        if let Some(id) = list.get(st.sugg.min(list.len().saturating_sub(1))).copied() {
                            if ui.input(|i| i.modifiers.shift) {
                                open_sheet(st, cx, id, now, theme::reduced(ui.ctx()));
                            } else {
                                st.select(Some(id), now);
                                st.fly = Some(id);
                            }
                        }
                        st.sugg_open = false;
                    }
                    if !st.query.is_empty() {
                        ui.label(RichText::new(matches.len().to_string()).monospace().size(FS_LABEL).color(if matches.is_empty() { LAMENT } else { SIGNAL }));
                    }
                    // Passeio guiado pelas constelações.
                    let (tr, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    let touring = st.tour.is_some();
                    ui.painter().rect_filled(tr, 8.0, with_alpha(STAR, if touring { 0.12 } else { 0.04 * hov }));
                    ui.painter().text(tr.center(), Align2::CENTER_CENTER, if touring { "■" } else { "✦" }, FontId::proportional(13.0), if touring { STAR } else { MUTED });
                    if super::action_tip(resp, if touring { "Parar o passeio" } else { "Passeio pelas constelações" }, Some("T")).clicked() || (st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::T)) && !ui.ctx().text_edit_focused()) {
                        if touring {
                            st.tour = None;
                        } else {
                            tour_go(st, 0, now);
                        }
                    }
                    let (br, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(br, 8.0, with_alpha(STAR, if st.inspector { 0.12 } else { 0.04 * hov }));
                    ui.painter().text(br.center(), Align2::CENTER_CENTER, theme::icon::PANEL_LEFT_OPEN, FontId::new(15.0, theme::icons()), if st.inspector { STAR } else { MUTED });
                    if super::action_tip(resp, if st.inspector { "Esconder painel" } else { "Mostrar painel" }, Some("I")).clicked() {
                        st.inspector = !st.inspector;
                    }
                });
            })
            .response
            .rect
        })
        .inner;
    st.blocked.push(r);
    // As sugestões são desenhadas no fim de `show`, por cima do painel da direita.
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("sky_search_rect"), r));
}

/// O que a busca sugere: com o campo vazio, os vistos por último; senão, os resultados.
fn suggestions(cx: &Ctx, lib: &Library, st: &SkyState, matches: &[u32]) -> Vec<u32> {
    let src: Vec<u32> = if st.query.trim().is_empty() { cx.recent.to_vec() } else { matches.to_vec() };
    src.into_iter().filter(|id| lib.resonator(*id).is_some()).take(7).collect()
}

/// Sugestões abaixo da busca: retrato, nome, elemento, raridade e a posição da estrela no
/// ranking de centralidade. Clique foca e leva a câmera; duplo clique abre a ficha.
fn search_dropdown(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, matches: &[u32], anchor: Rect, now: f64) {
    let list = suggestions(cx, lib, st, matches);
    let focused = ui.memory(|m| m.has_focus(egui::Id::unique("sky_search")));
    let empty = st.query.trim().is_empty();
    let row_h = 44.0;
    let head_h = 28.0;
    let foot_h = 26.0;
    let n = list.len();
    let h = head_h + row_h * n.max(1) as f32 + foot_h + 8.0;
    let r = Rect::from_min_size(pos2(anchor.left(), anchor.bottom() + 6.0), vec2(anchor.width(), h));
    let a = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_sugg_a"), true, 0.14);
    let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p));
    let p = ui.painter().clone();
    p.add(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: with_alpha(Color32::BLACK, 0.45 * a) }.as_shape(r, 12.0));
    p.rect(r, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.96 * a), Stroke::new(1.0, with_alpha(LINE, a)), egui::StrokeKind::Inside);
    let title = if empty { "Vistos por último".to_string() } else if n == 0 { "Nada encontrado".to_string() } else { format!("{} estrela{}", matches.len(), if matches.len() == 1 { "" } else { "s" }) };
    match &st.feats.answer {
        // Pergunta: a resposta vira o cabeçalho (o texto inteiro fica no Céu, embaixo da busca).
        Some(ans) => {
            super::text_elided(&p, pos2(r.left() + 14.0, r.top() + head_h / 2.0 - 6.0), ans, FontId::proportional(FS_LABEL - 1.0), with_alpha(SYN, a), r.width() - 28.0);
        }
        None => {
            p.text(pos2(r.left() + 14.0, r.top() + head_h / 2.0 + 2.0), Align2::LEFT_CENTER, title.to_uppercase(), FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, a));
        }
    }
    let graph = st.graph.clone();
    let mut y = r.top() + head_h;
    let mut chosen: Option<(u32, bool)> = None;
    for (k, id) in list.iter().enumerate() {
        let Some(res) = lib.resonator(*id) else { continue };
        let row = Rect::from_min_size(pos2(r.left() + 4.0, y), vec2(r.width() - 8.0, row_h));
        y += row_h;
        let resp = ui.interact(row, egui::Id::unique(("sky_sugg", *id)), Sense::click());
        if resp.hovered() {
            st.sugg = k;
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let on = ui.ctx().animate_bool_with_time(resp.id, k == st.sugg, crate::motion::QUICK);
        let col = element_color(&element_key(lib, res));
        p.rect_filled(row, 8.0, with_alpha(col, 0.10 * on * a));
        // Marcador da sugestão ativa (a que Enter escolhe).
        p.line_segment([pos2(row.left() + 2.0, row.top() + 10.0), pos2(row.left() + 2.0, row.bottom() - 10.0)], Stroke::new(2.0, with_alpha(col, on * a)));
        avatar(ui, cx.store, Rect::from_center_size(pos2(row.left() + 26.0, row.center().y), Vec2::splat(30.0)), res.icon.as_deref(), col);
        let tx = row.left() + 50.0;
        // Nome com o trecho buscado em destaque (na cor do elemento).
        let name = loc(&res.name);
        let q = st.query.trim().to_lowercase();
        let font = FontId::new(FS_CONTROL, theme::strong());
        let mut job = egui::text::LayoutJob::default();
        let hit = (!q.is_empty()).then(|| name.to_lowercase().find(&q)).flatten().filter(|s| name.is_char_boundary(*s) && name.is_char_boundary(s + q.len()));
        let fmt = |c: Color32| egui::TextFormat { font_id: font.clone(), color: with_alpha(c, a), ..Default::default() };
        match hit {
            Some(s) => {
                job.append(&name[..s], 0.0, fmt(STAR));
                job.append(&name[s..s + q.len()], 0.0, egui::TextFormat { underline: Stroke::new(1.0, with_alpha(col, 0.7 * a)), ..fmt(mix(col, STAR, 0.35)) });
                job.append(&name[s + q.len()..], 0.0, fmt(STAR));
            }
            None => job.append(name, 0.0, fmt(STAR)),
        }
        job.wrap = egui::text::TextWrapping { max_width: row.right() - tx - 56.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        p.galley(pos2(tx, row.center().y - 16.0), p.layout_job(job), STAR);
        // Elemento (ícone + nome) e raridade.
        let e = element(lib, res.element_id);
        let mut ex = tx;
        if let Some(icon) = e.and_then(|e| e.icon.as_ref()) {
            super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(tx + 6.0, row.center().y + 9.5), Vec2::splat(13.0)), with_alpha(Color32::WHITE, 0.85 * a));
            ex += 16.0;
        }
        let g = p.text(pos2(ex, row.center().y + 3.0), Align2::LEFT_TOP, e.map(|e| loc(&e.name)).unwrap_or("—"), FontId::proportional(FS_LABEL - 1.0), with_alpha(mix(MUTED, col, 0.6), a));
        p.text(pos2(g.right() + 6.0, row.center().y + 3.0), Align2::LEFT_TOP, "★".repeat(res.rarity as usize), FontId::proportional(FS_LABEL - 2.0), with_alpha(rarity_color(res.rarity), a));
        // À direita: a sugestão ativa mostra a tecla (↵); as outras, a posição no ranking de
        // centralidade.
        if on > 0.5 {
            kbd(&p, pos2(row.right() - 10.0, row.center().y), "↵", a, Align2::RIGHT_CENTER);
        } else if let Some(place) = graph.as_ref().and_then(|g| g.place.get(id)) {
            p.text(pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, format!("#{place}"), FontId::monospace(FS_LABEL - 1.0), with_alpha(FAINT, a));
        }
        let resp = super::action_tip(resp, "Clique foca · duplo clique abre a ficha", Some("Enter · Shift+Enter"));
        if resp.double_clicked() {
            chosen = Some((*id, true));
        } else if resp.clicked() {
            chosen = Some((*id, false));
        }
    }
    if n == 0 {
        p.text(pos2(r.left() + 14.0, y + row_h / 2.0), Align2::LEFT_CENTER, if empty { "Abra fichas para elas aparecerem aqui" } else { "Tente um nome, um elemento ou 5★" }, FontId::proportional(FS_LABEL), with_alpha(FAINT, a));
    }
    // Rodapé com os atalhos.
    let fy = r.bottom() - foot_h / 2.0 - 4.0;
    p.hline((r.left() + 10.0)..=(r.right() - 10.0), r.bottom() - foot_h - 4.0, Stroke::new(1.0, with_alpha(LINE, 0.7 * a)));
    // Atalhos como teclas: [↑↓] passear · [↵] focar · [Shift ↵] abrir · [Esc] fechar.
    let mut x = r.left() + 12.0;
    for (k, what) in [("↑↓", "passear"), ("↵", "focar"), ("Shift ↵", "abrir"), ("Esc", "fechar")] {
        let kr = kbd(&p, pos2(x, fy), k, a, Align2::LEFT_CENTER);
        let t = p.text(pos2(kr.right() + 4.0, fy), Align2::LEFT_CENTER, what, FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, 0.9 * a));
        x = t.right() + 10.0;
    }
    st.blocked.push(r);
    if let Some((id, open)) = chosen {
        if open {
            open_sheet(st, cx, id, now, theme::reduced(ui.ctx()));
        } else {
            st.select(Some(id), now);
            st.fly = Some(id);
        }
        st.sugg_open = false;
    } else if !focused && !over {
        st.sugg_open = false;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
}

/// Tecla desenhada (keycap pequena) ancorada em `at`; devolve o retângulo.
fn kbd(p: &egui::Painter, at: Pos2, key: &str, a: f32, align: Align2) -> Rect {
    let g = p.layout_no_wrap(key.to_owned(), FontId::proportional(FS_LABEL - 2.5), with_alpha(MUTED, a));
    let size = vec2((g.size().x + 10.0).max(18.0), 17.0);
    let r = align.anchor_size(at, size);
    p.rect(r, 4.0, with_alpha(STAR, 0.05 * a), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8 * a)), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, MUTED);
    r
}

/// Controles de zoom no canto de baixo: −, nível (clique enquadra), +.
fn zoom_controls(ui: &mut egui::Ui, st: &mut SkyState, area: Rect, right_pad: f32) {
    // Nivelar: só existe com o céu inclinado; mostra o ângulo e explica de onde vem a altura.
    let tilted = st.depth.tilt_t > 0.0 || st.depth.tilt > 0.01;
    let lv = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_level"), tilted, if theme::reduced(ui.ctx()) { 0.0 } else { 0.22 });
    let lv_w = 58.0 * lv;
    let w = 196.0 + lv_w;
    let r = Rect::from_min_size(pos2(area.right() - 16.0 - right_pad - w, area.bottom() - 16.0 - 40.0), vec2(w, 40.0));
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            glass().inner_margin(egui::Margin::symmetric(4, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let btn = |ui: &mut egui::Ui, glyph: &str, w: f32, tip: &str, key: &str| -> bool {
                        let (b, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                        ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                        ui.painter().text(b.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(if glyph.len() > 2 { FS_LABEL } else { 17.0 }), mix(MUTED, STAR, hov));
                        super::action_tip(resp, tip, Some(key)).clicked()
                    };
                    // Pulso de entrada: liga/desliga (o "aceso" fica na cor da sinergia).
                    let on = pulse_enabled(ui.ctx());
                    let (b, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                    let pc = if on { SYN } else { mix(FAINT, STAR, hov * 0.5) };
                    ui.painter().circle_filled(b.center(), 2.2, pc);
                    ui.painter().circle_stroke(b.center(), 6.0, Stroke::new(1.0, with_alpha(pc, 0.8)));
                    ui.painter().circle_stroke(b.center(), 10.0, Stroke::new(1.0, with_alpha(pc, if on { 0.4 } else { 0.2 })));
                    if !on {
                        ui.painter().line_segment([b.center() + vec2(-8.0, 8.0), b.center() + vec2(8.0, -8.0)], Stroke::new(1.2, with_alpha(FAINT, 0.9)));
                    }
                    let tip = if on { "Pulso de entrada ligado: toca na 1ª visita e ao voltar depois de 45 s; qualquer gesto o encerra. Clique para desligar." } else { "Pulso de entrada desligado. Clique para ligar." };
                    if super::action_tip(resp, tip, None).clicked() {
                        crate::user::set(ui.ctx(), PULSE_KEY, &!on);
                    }
                    let (sep, _) = ui.allocate_exact_size(vec2(5.0, 30.0), Sense::hover());
                    ui.painter().vline(sep.center().x, sep.y_range().shrink(7.0), Stroke::new(1.0, LINE_STRONG));
                    if btn(ui, "−", 30.0, "Afastar", "−") {
                        st.zoom_by(1.0 / 1.4);
                    }
                    let pct = format!("{:.0}%", st.zoom_t * 100.0);
                    if btn(ui, &pct, 56.0, "Enquadrar o céu todo", "0") {
                        st.fit();
                    }
                    if btn(ui, "+", 30.0, "Aproximar", "+") {
                        st.zoom_by(1.4);
                    }
                    let (b, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                    // Ícone de enquadrar: quatro cantos.
                    let c = b.center();
                    let s = 6.0;
                    let st_ = Stroke::new(1.3, mix(MUTED, STAR, hov));
                    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let k = c + vec2(dx * s, dy * s);
                        ui.painter().line_segment([k, k - vec2(dx * 4.0, 0.0)], st_);
                        ui.painter().line_segment([k, k - vec2(0.0, dy * 4.0)], st_);
                    }
                    if super::action_tip(resp, "Enquadrar", Some("0")).clicked() {
                        st.fit();
                    }
                    if lv > 0.01 {
                        let (b, resp) = ui.allocate_exact_size(vec2(lv_w - 2.0, 30.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                        ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov * lv));
                        // Glifo: o plano inclinado no ângulo atual, com o grau ao lado.
                        let ang = st.depth.tilt;
                        let col = with_alpha(mix(MUTED, STAR, hov), lv);
                        let g = pos2(b.left() + 6.0, b.center().y + 5.0);
                        ui.painter().line_segment([g, g + vec2(16.0, 0.0)], Stroke::new(1.0, with_alpha(FAINT, 0.6 * lv)));
                        ui.painter().line_segment([g, g + vec2(ang.cos(), -ang.sin()) * 16.0], Stroke::new(1.4, col));
                        ui.painter().text(pos2(b.left() + 26.0, b.center().y), Align2::LEFT_CENTER, format!("{:.0}°", ang.to_degrees()), FontId::proportional(FS_LABEL), col);
                        let by_guides = st.graph.as_ref().is_some_and(|g| g.by_guides);
                        let tip = if by_guides {
                            "Céu inclinado: a altura de cada estrela é quantos guias com time a citam (a constelação fica na média dos membros). Clique, ou clique direito no céu, para nivelar."
                        } else {
                            "Céu inclinado: sem guias nesta biblioteca, a altura é a raridade (5★ no alto). Clique, ou clique direito no céu, para nivelar."
                        };
                        if super::action_tip(resp, tip, None).clicked() {
                            st.depth.tilt_t = 0.0;
                        }
                    }
                });
            })
            .response
            .rect
        })
        .inner;
    st.blocked.push(out);
}

/// Controle segmentado com pílula deslizante; devolve o índice clicado.
fn segmented(ui: &mut egui::Ui, labels: &[&str], sel: usize, tips: &[&str]) -> Option<usize> {
    let font = FontId::proportional(FS_LABEL + 1.0);
    let ws: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + 22.0).collect();
    let (r, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 6.0, 30.0), Sense::hover());
    ui.painter().rect(r, 15.0, with_alpha(CONTROL, 0.7), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let id = ui.make_persistent_id(("sky_seg", labels.len()));
    let x_sel: f32 = 3.0 + ws[..sel].iter().sum::<f32>();
    let x = ui.ctx().animate_value_with_time(id, x_sel, 0.25);
    let w = ui.ctx().animate_value_with_time(id.with("w"), ws[sel], 0.25);
    let pill = Rect::from_min_size(pos2(r.left() + x, r.top() + 3.0), vec2(w, r.height() - 6.0));
    ui.painter().rect(pill, 12.0, with_alpha(SYN, 0.10), Stroke::new(1.0, with_alpha(SYN, 0.35)), egui::StrokeKind::Inside);
    let mut out = None;
    let mut cx = r.left() + 3.0;
    for (i, l) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(cx, r.top()), vec2(ws[i], r.height()));
        let resp = ui.interact(cell, id.with(i), Sense::click());
        let col = if i == sel { STAR } else if resp.hovered() { TEXT } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *l, font.clone(), col);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::rich_tip(resp, Some("Arranjo do céu"), l, tips.get(i).copied().unwrap_or(""), Some(&format!("Tecla {}", i + 1))).clicked() && i != sel {
            out = Some(i);
        }
        cx += ws[i];
    }
    out
}

/// Chip de camada: desligado é só texto; ligado ganha a cor da camada. À direita, quantas
/// relações a estrela em foco tem nela.
/// Grupo da barra: uma cápsula com o título dentro, à esquerda, e os controles em seguida. Quebra
/// de linha acontece entre grupos, nunca no meio de um.
fn hud_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let bg = ui.painter().add(egui::Shape::Noop);
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(11.0);
            let g = ui.painter().layout_no_wrap(title.to_uppercase(), FontId::proportional(FS_LABEL - 2.5), FAINT);
            let (lr, _) = ui.allocate_exact_size(vec2(g.size().x + 6.0, 30.0), Sense::hover());
            ui.painter().galley(pos2(lr.left(), lr.center().y - g.size().y / 2.0), g, FAINT);
            add(ui);
            ui.add_space(3.0);
        })
        .response
        .rect;
    ui.painter().set(bg, egui::epaint::RectShape::new(r, 15.0, with_alpha(CONTROL, 0.45), Stroke::new(1.0, LINE), egui::StrokeKind::Inside));
}

/// Cápsula de camada: desligada = só o texto (fundo no hover); ligada = fundo tingido e borda
/// fina na cor da camada. A frase curta do que ela desenha vai no topo do hover.
/// Largura que `layer_chip` vai ocupar (para decidir a quebra de linha antes de alocar).
fn layer_chip_w(ui: &egui::Ui, l: Layer, n: usize) -> f32 {
    let tw = ui.painter().layout_no_wrap(l.label().to_owned(), FontId::proportional(FS_LABEL), TEXT).size().x;
    let nw = if n > 0 { ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL - 2.0), TEXT).size().x + 8.0 + 5.0 } else { 0.0 };
    20.0 + tw + nw + 8.0
}

fn layer_chip(ui: &mut egui::Ui, l: Layer, on: bool, n: usize) -> egui::Response {
    let c = l.color();
    let font = FontId::proportional(FS_LABEL);
    let ng = (n > 0).then(|| ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL - 2.0), TEXT));
    let (slot, resp) = ui.allocate_exact_size(vec2(layer_chip_w(ui, l, n), 30.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
    let p = ui.painter();
    let r = slot.shrink2(vec2(0.0, 3.0));
    p.rect(r, 12.0, mix(with_alpha(STAR, 0.05 * hov), with_alpha(c, 0.11 + 0.04 * hov), k), Stroke::new(1.0, with_alpha(c, 0.30 * k)), egui::StrokeKind::Inside);
    let dot = pos2(r.left() + 11.0, r.center().y);
    p.circle_filled(dot, 3.0, mix(with_alpha(FAINT, 0.55), c, k));
    if k < 1.0 {
        p.circle_stroke(dot, 3.0, Stroke::new(1.0, with_alpha(FAINT, 0.6 * (1.0 - k))));
    }
    p.text(pos2(dot.x + 9.0, r.center().y), Align2::LEFT_CENTER, l.label(), font, mix(MUTED, STAR, k.max(hov * 0.6)));
    if let Some(g) = ng {
        let br = Rect::from_min_size(pos2(r.right() - 4.0 - g.size().x - 8.0, r.center().y - 7.5), vec2(g.size().x + 8.0, 15.0));
        p.rect_filled(br, 7.5, mix(with_alpha(STAR, 0.06), with_alpha(c, 0.14), k));
        p.galley(pos2(br.left() + 4.0, br.center().y - g.size().y / 2.0), g, mix(FAINT, TEXT, k));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let sub = if n > 0 { format!("{} {n} relações da estrela em foco nesta camada.", l.hint()) } else { l.hint().to_owned() };
    super::rich_tip(resp, Some(l.short()), l.label(), &sub, Some(if on { "Ligada · clique para desligar." } else { "Desligada · clique para ligar." }))
}

/// Velocidade das Órbitas: três segmentos (1× 2× 4×) num trilho, com o marcador deslizando.
fn orbit_speed_seg(ui: &mut egui::Ui, st: &mut SkyState) {
    let c = Layer::Orbits.color();
    let font = FontId::proportional(FS_LABEL - 1.0);
    let seg_w = 28.0;
    let (slot, _) = ui.allocate_exact_size(vec2(seg_w * ORBIT_SPEEDS.len() as f32 + 4.0, 30.0), Sense::hover());
    let r = slot.shrink2(vec2(0.0, 4.0));
    let p = ui.painter();
    p.rect(r, 11.0, with_alpha(STAR, 0.03), Stroke::new(1.0, with_alpha(c, 0.22)), egui::StrokeKind::Inside);
    let k = ui.ctx().animate_value_with_time(egui::Id::unique("sky_orbit_seg"), st.orbit_speed as f32, crate::motion::QUICK * 1.6);
    let mark = Rect::from_min_size(pos2(r.left() + 2.0 + k * seg_w, r.top() + 2.0), vec2(seg_w, r.height() - 4.0));
    ui.painter().rect_filled(mark, 9.0, with_alpha(c, 0.22));
    for (i, (_, label)) in ORBIT_SPEEDS.iter().enumerate() {
        let sr = Rect::from_min_size(pos2(r.left() + 2.0 + i as f32 * seg_w, r.top()), vec2(seg_w, r.height()));
        let resp = ui.interact(sr, egui::Id::unique(("sky_orbit_speed_btn", i)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let sel = (k - i as f32).abs().min(1.0);
        ui.painter().text(sr.center(), Align2::CENTER_CENTER, *label, font.clone(), mix(mix(MUTED, TEXT, hov), STAR, 1.0 - sel));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::action_tip(resp, &format!("Órbitas a {label}"), None).clicked() {
            st.orbit_speed = i as u8;
        }
    }
}

/// Bandeja de elementos: um ícone por elemento; apagado fica fosco, aceso ganha um ponto na cor.
fn element_tray(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState) {
    let n = lib.elements.len();
    let cell = 34.0;
    let (tr, _) = ui.allocate_exact_size(vec2(n as f32 * cell + 4.0, 30.0), Sense::hover());
    for (k, e) in lib.elements.iter().enumerate() {
        let r = Rect::from_min_size(pos2(tr.left() + 2.0 + k as f32 * cell, tr.top()), vec2(cell, 30.0));
        let resp = ui.interact(r, ui.make_persistent_id(("sky_el", e.id)), Sense::click());
        let off = st.hidden.contains(&e.id);
        let col = element_color(&e.key);
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), !off, crate::motion::QUICK);
        let c = r.center() - vec2(0.0, 1.5);
        if hov > 0.0 {
            ui.painter().circle_filled(c, 13.0, with_alpha(col, 0.14 * hov));
        }
        if let Some(i) = &e.icon {
            super::paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(21.0)), with_alpha(Color32::WHITE, 0.2 + 0.75 * on.max(hov * 0.5)));
        }
        ui.painter().circle_filled(pos2(c.x, r.bottom() - 3.5), 1.5, with_alpha(col, on));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let tip = if off { "Apagado: clique para acender" } else { "Aceso: clique para apagar" };
        if super::rich_tip(resp, Some("Filtro de elemento"), loc(&e.name), tip, Some("Shift+clique: só este")).clicked() {
            if ui.input(|i| i.modifiers.shift) {
                st.hidden = lib.elements.iter().map(|x| x.id).filter(|x| *x != e.id).collect();
            } else if off {
                st.hidden.retain(|x| *x != e.id);
            } else {
                st.hidden.push(e.id);
            }
        }
    }
}

/// Raridade como controle segmentado pequeno: Todas · 5★ · 4★, com pílula deslizante.
fn rarity_tray(ui: &mut egui::Ui, st: &mut SkyState) {
    let opts: [(u8, &str); 3] = [(0, "Todas"), (5, "5★"), (4, "4★")];
    let font = FontId::proportional(FS_LABEL);
    let ws: Vec<f32> = opts.iter().map(|(_, l)| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + 18.0).collect();
    let (tr, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 4.0, 30.0), Sense::hover());
    let sel = opts.iter().position(|(r, _)| *r == st.rarity).unwrap_or(0);
    let id = ui.make_persistent_id("sky_rarity");
    let x = ui.ctx().animate_value_with_time(id, 2.0 + ws[..sel].iter().sum::<f32>(), 0.22);
    let w = ui.ctx().animate_value_with_time(id.with("w"), ws[sel], 0.22);
    let col = if st.rarity == 0 { STAR } else { rarity_color(st.rarity) };
    let pill = Rect::from_min_size(pos2(tr.left() + x, tr.top() + 3.0), vec2(w, 24.0));
    ui.painter().rect(pill, 12.0, with_alpha(col, 0.08), Stroke::new(1.0, with_alpha(col, 0.32)), egui::StrokeKind::Inside);
    let mut cxp = tr.left() + 2.0;
    for (i, (rar, l)) in opts.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(cxp, tr.top()), vec2(ws[i], 30.0));
        cxp += ws[i];
        let resp = ui.interact(cell, id.with(i), Sense::click());
        let c = if i == sel { col } else if resp.hovered() { TEXT } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *l, font.clone(), c);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let sub = if *rar == 0 { "Mostra as estrelas de todas as raridades.".to_string() } else { format!("Apaga as estrelas que não são {rar}★.") };
        if super::rich_tip(resp, Some("Filtro de raridade"), l, &sub, None).clicked() {
            st.rarity = *rar;
        }
    }
}

// ---------------------------------------------------------------------------
// Inspetor (painel flutuante à direita)
// ---------------------------------------------------------------------------

fn person(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, sub: &str, sub_c: Color32, right: &str) -> egui::Response {
    let col = element_color(&element_key(lib, r));
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(col, 0.10 * k));
    avatar(ui, store, Rect::from_center_size(pos2(rr.left() + 18.0, rr.center().y), Vec2::splat(28.0)), r.icon.as_deref(), with_alpha(col, 0.8));
    let rw = p.layout_no_wrap(right.to_owned(), FontId::monospace(FS_LABEL), MUTED).size().x;
    let tw = rr.width() - 40.0 - rw - 12.0;
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y - 15.0), loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y + 1.0), sub, FontId::proportional(FS_LABEL - 1.0), sub_c, tw);
    p.text(pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, right, FontId::monospace(FS_LABEL), MUTED);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Ir até {} no céu", loc(&r.name)), None)
}

/// Um "outro time": retrato de quem leva com o do colega de vaga encostado, o papel da estrela em
/// foco nesse time e em quantos guias dele ela aparece.
fn team_row(ui: &mut egui::Ui, store: &Store, lib: &Library, by: &Resonator, mate: Option<&Resonator>, c: &Call) -> egui::Response {
    let col = element_color(&element_key(lib, by));
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(STAR, 0.05 * k));
    let a0 = pos2(rr.left() + 18.0, rr.center().y);
    avatar(ui, store, Rect::from_center_size(a0, Vec2::splat(28.0)), by.icon.as_deref(), with_alpha(col, 0.8));
    let mut x = rr.left() + 38.0;
    if let Some(m) = mate {
        let a1 = pos2(rr.left() + 40.0, rr.center().y + 6.0);
        p.circle_filled(a1, 12.0, theme::hex_color("#0B0D14").unwrap_or(BASE));
        avatar(ui, store, Rect::from_center_size(a1, Vec2::splat(20.0)), m.icon.as_deref(), with_alpha(element_color(&element_key(lib, m)), 0.8));
        x += 16.0;
    }
    let (role, rc) = match c.slot {
        Some(k) => (format!("titular, vaga {}", k + 1), SIGNAL),
        None if c.alt => ("alternativa".to_string(), STAR),
        None => ("só em outros guias".to_string(), MUTED),
    };
    let sub = match mate {
        Some(m) => format!("{role} · com {}", loc(&m.name)),
        None => role,
    };
    let right = format!("{}/{}", c.seen, c.guides);
    let rw = p.layout_no_wrap(right.clone(), FontId::monospace(FS_LABEL), MUTED).size().x;
    let tw = rr.right() - x - rw - 14.0;
    text_elided(&p, pos2(x, rr.center().y - 15.0), &format!("Time de {}", loc(&by.name)), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(x, rr.center().y + 1.0), &sub, FontId::proportional(FS_LABEL - 1.0), rc, tw);
    p.text(pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, right, FontId::monospace(FS_LABEL), MUTED);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Ir até {0} no céu · aparece em {1} de {2} guias de {0}", loc(&by.name), c.seen, c.guides), None)
}

fn weapon_line(ui: &mut egui::Ui, store: &Store, w: &tethys_sync::model::Weapon, sub: &str) -> egui::Response {
    let col = theme::rarity_gradient(w.rarity).0;
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(col, 0.10 * k));
    let c = pos2(rr.left() + 18.0, rr.center().y);
    radial(&p, c, Vec2::splat(30.0), with_alpha(col, 0.18));
    p.circle(c, 15.0, theme::hex_color("#10131C").unwrap_or(CONTROL), Stroke::new(1.0, with_alpha(col, 0.6)));
    if let Some(i) = &w.icon {
        super::paint_object(ui, &store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(26.0)), Color32::WHITE);
    }
    let tw = rr.width() - 46.0;
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y - 15.0), loc(&w.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y + 1.0), &format!("{} · {sub}", "★".repeat(w.rarity as usize)), FontId::proportional(FS_LABEL - 1.0), col, tw);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Abrir {}", loc(&w.name)), None)
}

fn sec_head(ui: &mut egui::Ui, c: Color32, title: &str, n: usize) {
    ui.add_space(S4);
    ui.horizontal(|ui| {
        let (d, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        radial(ui.painter(), d.center(), Vec2::splat(12.0), with_alpha(c, 0.4));
        ui.painter().circle_filled(d.center(), 3.5, c);
        ui.label(RichText::new(title.to_uppercase()).size(FS_LABEL - 1.0).color(FAINT).extra_letter_spacing(1.0));
        ui.label(RichText::new(n.to_string()).monospace().size(FS_LABEL).color(MUTED));
    });
    ui.add_space(2.0);
}

/// Painel sem estrela em foco: um resumo do céu em vez de um aviso vazio. Constelações e
/// pontes levam até lá no clique.
fn sky_summary(ui: &mut egui::Ui, lib: &Library, st: &SkyState) {
    ui.label(theme::title("O céu agora", FS_PANEL_TITLE));
    ui.label(RichText::new("Passe o mouse ou clique numa estrela: as camadas ligadas desenham as relações dela e a lista aparece aqui.").size(FS_LABEL).color(FAINT));
    let Some(g) = st.graph.as_ref() else { return };
    let in_groups: std::collections::HashSet<u32> = g.groups.iter().flat_map(|x| x.1.iter().copied()).collect();
    let loose = lib.resonators.iter().filter(|r| !in_groups.contains(&r.id)).count();
    ui.add_space(S3);
    ui.label(RichText::new(format!("{} estrelas · {} constelações · {loose} soltas", lib.resonators.len(), g.groups.len())).monospace().size(FS_LABEL).color(MUTED));
    // Uma linha clicável: ponto na cor, texto e um número à direita.
    let row = |ui: &mut egui::Ui, col: Color32, text: &str, n: &str, tip: &str| -> bool {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter_at(r);
        if hov > 0.0 {
            p.rect_filled(r, 6.0, with_alpha(STAR, 0.05 * hov));
        }
        p.circle_filled(pos2(r.left() + 10.0, r.center().y), 3.5, col);
        super::text_elided(&p, pos2(r.left() + 22.0, r.center().y - 8.0), text, FontId::proportional(FS_LABEL + 1.0), mix(TEXT, STAR, hov), r.width() - 70.0);
        p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, n, FontId::monospace(FS_LABEL), FAINT);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        super::action_tip(resp, tip, None).clicked()
    };
    if let Some((sg, sid)) = g.season {
        if let (Some((_, _, name)), Some(r)) = (g.groups.get(sg), lib.resonator(sid)) {
            ui.add_space(S3);
            ui.label(theme::label("TEMPORADA"));
            if row(ui, CONSTELLATION[sg % CONSTELLATION.len()], &format!("{name} · {}", loc(&r.name)), "nova", "A região do Resonator mais novo; o fundo do céu ganha a cor dela. Clique para ir até lá.") {
                send(ui.ctx(), SkyCmd::Focus(sid));
            }
        }
    }
    let mut big: Vec<usize> = (0..g.groups.len()).collect();
    big.sort_by_key(|i| std::cmp::Reverse(g.groups[*i].1.len()));
    ui.add_space(S3);
    ui.label(theme::label("MAIORES CONSTELAÇÕES"));
    for i in big.into_iter().take(5) {
        let (hub, members, name) = &g.groups[i];
        if row(ui, CONSTELLATION[i % CONSTELLATION.len()], name, &members.len().to_string(), "Clique para ir até lá") {
            send(ui.ctx(), SkyCmd::Focus(*hub));
        }
    }
    let mut br: Vec<&(usize, usize, f32)> = g.bridges.iter().filter(|b| b.2 >= BRIDGE_MIN).collect();
    br.sort_by(|a, b| b.2.total_cmp(&a.2));
    if !br.is_empty() {
        ui.add_space(S3);
        ui.label(theme::label("PONTES MAIS FORTES"));
        for &&(a, b, w) in br.iter().take(3) {
            let (Some(ga), Some(gb)) = (g.groups.get(a), g.groups.get(b)) else { continue };
            if row(ui, mix(CONSTELLATION[a % CONSTELLATION.len()], CONSTELLATION[b % CONSTELLATION.len()], 0.5), &format!("{} × {}", ga.2, gb.2), &format!("{:.0}%", w * 100.0), "Os Resonators das duas jogam juntos nos guias (força relativa à maior ponte). Clique para ir até a primeira.") {
                send(ui.ctx(), SkyCmd::Focus(ga.0));
            }
        }
    }
}

fn inspector(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, focus: Option<u32>, why: &'static str) {
    let now = ui.input(|i| i.time);
    glass().inner_margin(0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(ui.available_height());
        let Some(r) = focus.and_then(|id| lib.resonator(id)) else {
            egui::Frame::new().inner_margin(S4 as i8).show(ui, |ui| sky_summary(ui, lib, st));
            return;
        };
        let rel = relations(cx.store, lib, r.id);
        let col = element_color(&element_key(lib, r));
        let graph = st.graph.clone();
        let near = graph.as_ref().map(|g| g.neighbors(r.id)).unwrap_or_default();
        let d = cx.store.detail(r.id);

        // --- Cabeçalho com a arte do Resonator (some no vidro) ---
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 168.0), Sense::hover());
        let p = ui.painter_at(hr);
        let corner = egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
        p.rect_filled(hr, corner, with_alpha(col, 0.08));
        radial(&p, pos2(hr.center().x, hr.bottom()), vec2(hr.width(), hr.height() * 0.8), with_alpha(col, 0.22));
        let drew = d.as_ref().and_then(|d| d.art.card.clone()).is_some_and(|a| crate::assets::paint(&p, &cx.store.asset_uri(&a), hr, crate::assets::Fit::Cover, vec2(0.5, 0.15), 12.0, Color32::WHITE));
        if !drew {
            avatar(ui, cx.store, Rect::from_center_size(hr.center() - vec2(0.0, 14.0), Vec2::splat(84.0)), r.icon.as_deref(), col);
        }
        let bg = theme::hex_color("#0B0D14").unwrap_or(BASE);
        vgradient(&p, Rect::from_min_max(pos2(hr.left(), hr.top() + hr.height() * 0.35), hr.max), with_alpha(bg, 0.0), with_alpha(bg, 0.96));
        let fav = cx.favorites.contains(&r.id);
        p.text(pos2(hr.left() + 16.0, hr.bottom() - 40.0), Align2::LEFT_BOTTOM, loc(&r.name), FontId::new(FS_READOUT, theme::strong()), STAR);
        let el = element(lib, r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
        let g = p.text(pos2(hr.left() + 16.0, hr.bottom() - 20.0), Align2::LEFT_BOTTOM, el, FontId::proportional(FS_LABEL + 1.0), col);
        p.text(pos2(g.right() + 8.0, hr.bottom() - 20.0), Align2::LEFT_BOTTOM, "★".repeat(r.rarity as usize), FontId::proportional(FS_LABEL), rarity_color(r.rarity));
        // Motivo do foco, no alto à esquerda.
        let tag = p.layout_no_wrap(why.to_uppercase(), FontId::proportional(FS_LABEL - 2.0), STAR);
        let tr = Rect::from_min_size(hr.min + vec2(12.0, 12.0), tag.size() + vec2(14.0, 8.0));
        p.rect(tr, 9.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(col, 0.5)), egui::StrokeKind::Inside);
        p.galley(tr.min + vec2(7.0, 4.0), tag, STAR);
        // Favoritar no alto à direita.
        let fr = Rect::from_center_size(pos2(hr.right() - 26.0, hr.top() + 26.0), Vec2::splat(30.0));
        let fresp = ui.interact(fr, ui.make_persistent_id(("sky_fav", r.id)), Sense::click());
        let fc = if fav { SIGNAL } else if fresp.hovered() { STAR } else { MUTED };
        p.circle(fr.center(), 15.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(fc, 0.6)));
        p.text(fr.center(), Align2::CENTER_CENTER, if fav { "★" } else { "☆" }, FontId::proportional(15.0), fc);
        if super::action_tip(fresp, if fav { "Tirar dos favoritos" } else { "Favoritar" }, None).clicked() {
            cx.actions.push(Action::ToggleFavorite(r.id));
        }
        // Recolher num mini-card (ao lado do favoritar).
        let mr = Rect::from_center_size(pos2(fr.center().x - 36.0, fr.center().y), Vec2::splat(30.0));
        let mresp = ui.interact(mr, egui::Id::unique("sky_insp_min_btn"), Sense::click());
        let mc = if mresp.hovered() { STAR } else { MUTED };
        p.circle(mr.center(), 15.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(mc, 0.6)));
        theme::icon_rotated(&p, mr.center(), theme::icon::CHEVRON_DOWN, 15.0, mc, PI);
        if super::action_tip(mresp, "Recolher o painel", Some("M")).clicked() {
            st.insp_min = true;
        }

        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 4, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Números rápidos.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let cw = (ui.available_width() - 12.0) / 3.0;
                for (v, l, c) in [(rel.calls.len(), "outros times", SIGNAL), (near.len(), "ligações", SYN), (rel.rec_weapons.len(), "armas rec.", WEP)] {
                    let (b, _) = ui.allocate_exact_size(vec2(cw, 46.0), Sense::hover());
                    ui.painter().rect(b, 8.0, with_alpha(c, 0.06), Stroke::new(1.0, with_alpha(c, 0.22)), egui::StrokeKind::Inside);
                    ui.painter().text(pos2(b.left() + 10.0, b.top() + 8.0), Align2::LEFT_TOP, v.to_string(), FontId::new(FS_READOUT - 2.0, theme::strong()), STAR);
                    ui.painter().text(pos2(b.left() + 10.0, b.bottom() - 7.0), Align2::LEFT_BOTTOM, l, FontId::proportional(FS_LABEL - 1.0), MUTED);
                }
            });
            ui.add_space(S2);
            ui.horizontal(|ui| {
                let bw = ui.available_width();
                if ui.add_sized(vec2(bw * 0.62, 32.0), egui::Button::new(RichText::new("Abrir ficha").color(ON_SKY).family(theme::strong())).fill(STAR).corner_radius(8)).clicked() {
                    open_sheet(st, cx, r.id, now, theme::reduced(ui.ctx()));
                }
                let centered = ui.add_sized(vec2(ui.available_width(), 32.0), egui::Button::new(RichText::new("Centralizar").color(TEXT)).fill(with_alpha(CONTROL, 0.8)).corner_radius(8));
                if super::action_tip(centered, "Levar a câmera até esta estrela", None).clicked() {
                    st.fly = Some(r.id);
                }
            });
            ui.add_space(S1);
            let build = ui.add_sized(vec2(ui.available_width(), 30.0), egui::Button::new(RichText::new("Montar time com ela").color(TEXT)).fill(with_alpha(CONTROL, 0.6)).stroke(Stroke::new(1.0, with_alpha(Layer::Mine.color(), 0.35))).corner_radius(8));
            if super::action_tip(build, &format!("Abre Equipes com {} de principal e os colegas dos guias", loc(&r.name)), None).clicked() {
                cx.actions.push(Action::BuildTeam(r.id));
            }
            ui.add_space(S1);
            ui.horizontal(|ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                let picking = st.feats.picking == Some(r.id);
                let cmp = ui.add_sized(vec2(half, 30.0), egui::Button::new(RichText::new(if picking { "Escolha a outra…" } else { "Comparar" }).color(TEXT)).fill(with_alpha(CONTROL, if picking { 0.9 } else { 0.6 })).stroke(Stroke::new(1.0, with_alpha(STAR, 0.25))).corner_radius(8));
                if super::action_tip(cmp, "Estrela binária: clique em outra estrela para comparar as duas", Some("Esc cancela")).clicked() {
                    st.feats.picking = if picking { None } else { Some(r.id) };
                    st.feats.compare = None;
                }
                let fd = feats::data(ui.ctx(), cx, lib);
                let wished = fd.wishes.contains(&r.id);
                let well = ui.add_sized(vec2(ui.available_width(), 30.0), egui::Button::new(RichText::new(if wished { "Tirar do poço" } else { "Pôr no poço" }).color(TEXT)).fill(with_alpha(CONTROL, 0.6)).stroke(Stroke::new(1.0, with_alpha(rarity_color(5), 0.35))).corner_radius(8));
                if super::action_tip(well, "Poço dos desejos: cruza a agenda de banners com o seu pity e o planejador do Convene", None).clicked() {
                    let mut w = fd.wishes.clone();
                    if wished {
                        w.retain(|x| *x != r.id);
                    } else {
                        w.push(r.id);
                        st.feats.well_open = true;
                    }
                    feats::set_wishes(ui.ctx(), &w);
                }
            });

            egui::ScrollArea::vertical().id_salt("sky_insp_scroll").auto_shrink([false, false]).show(ui, |ui| {
                let mut pick = None;
                // Arma em foco (clique num planeta): a arma e quem a tem como recomendada.
                if let Some(w) = st.weapon.and_then(|w| lib.weapon(w)) {
                    let usage = cx.store.usage();
                    let u = usage.get(&w.id);
                    let users: Vec<u32> = u.map(|u| u.recommended_by.clone()).unwrap_or_default();
                    sec_head(ui, WEP, "Arma em foco · recomendada para", users.len());
                    if weapon_line(ui, cx.store, w, "duplo clique no planeta abre a arma").clicked() {
                        cx.actions.push(Action::Go(View::Weapon(w.id)));
                    }
                    for id in &users {
                        if let Some(m) = lib.resonator(*id) {
                            let first = u.is_some_and(|u| u.first_for.contains(id));
                            if person(ui, cx.store, lib, m, if first { "1ª recomendada" } else { "recomendada" }, if first { WEP } else { MUTED }, "").clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                // Rota de sinergia.
                if let (Some((a, b)), Some(g)) = (st.route, graph.as_ref()) {
                    if let Some(path) = g.route(a, b) {
                        sec_head(ui, ROUTE, "Rota de sinergia", path.len().saturating_sub(1));
                        for (k, id) in path.iter().enumerate() {
                            if let Some(m) = lib.resonator(*id) {
                                let sub = if k == 0 { "início".to_string() } else { format!("{} guias juntos com o anterior", g.weight(path[k - 1], *id)) };
                                if person(ui, cx.store, lib, m, &sub, ROUTE, &format!("{}", k + 1)).clicked() {
                                    pick = Some(m.id);
                                }
                            }
                        }
                    }
                } else if st.sel.is_some() {
                    ui.add_space(S2);
                    ui.label(RichText::new("Shift+clique em outra estrela traça a rota de sinergia até ela.").color(FAINT).size(FS_LABEL));
                }
                if st.on(Layer::Team) && !rel.team.is_empty() {
                    sec_head(ui, Layer::Team.color(), "Equipe recomendada", rel.team.len());
                    for (main, slot, alts) in &rel.team {
                        if let Some(m) = lib.resonator(*main) {
                            let names: Vec<&str> = alts.iter().filter_map(|a| lib.resonator(*a)).map(|a| loc(&a.name)).collect();
                            let sub = if names.is_empty() { format!("vaga {}", slot + 1) } else { format!("vaga {} · ou {}", slot + 1, names.join(", ")) };
                            if person(ui, cx.store, lib, m, &sub, MUTED, "").clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Weapons) && !rel.rec_weapons.is_empty() {
                    sec_head(ui, WEP, "Armas recomendadas", rel.rec_weapons.len());
                    for (k, wid) in rel.rec_weapons.iter().enumerate() {
                        if let Some(w) = lib.weapon(*wid) {
                            let users = cx.store.usage().get(wid).map_or(0, |u| u.recommended_by.len());
                            let sub = if k == 0 { format!("1ª recomendada · {users} Resonators") } else { format!("{users} Resonators") };
                            if weapon_line(ui, cx.store, w, &sub).clicked() {
                                cx.actions.push(Action::Go(View::Weapon(*wid)));
                            }
                        }
                    }
                }
                if st.mode == Mode::Synergy && st.on(Layer::Synergy) && !near.is_empty() {
                    sec_head(ui, SYN, "Mais ligados · guias juntos", near.len());
                    // Barra = guias em que aparecem juntos, relativa ao mais ligado.
                    let top = near.first().map_or(1, |x| x.1).max(1) as f32;
                    for (id, w) in near.iter().take(6) {
                        if let Some(m) = lib.resonator(*id) {
                            let resp = person(ui, cx.store, lib, m, "", MUTED, &w.to_string());
                            let rr = resp.rect;
                            let track = Rect::from_min_size(pos2(rr.left() + 40.0, rr.center().y + 6.0), vec2(rr.width() - 40.0 - 40.0, 3.0));
                            ui.painter().rect_filled(track, 1.5, with_alpha(SYN, 0.10));
                            ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * (*w as f32 / top), 3.0)), 1.5, with_alpha(SYN, 0.7));
                            if resp.clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Calls) && !rel.calls.is_empty() {
                    sec_head(ui, Layer::Calls.color(), "Outros times", rel.calls.len());
                    for c in &rel.calls {
                        if let Some(m) = lib.resonator(c.by) {
                            let mate = rel.mates.get(&c.by).and_then(|x| lib.resonator(*x));
                            if team_row(ui, cx.store, lib, m, mate, c).clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Farm) && !rel.farm.is_empty() {
                    sec_head(ui, Layer::Farm.color(), "Farm em comum", rel.farm.len());
                    for (id, k) in rel.farm.iter().take(6) {
                        if let Some(m) = lib.resonator(*id) {
                            if person(ui, cx.store, lib, m, "materiais específicos em comum", MUTED, &k.to_string()).clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if let Some(id) = pick {
                    st.select(Some(id), now);
                    st.fly = Some(id);
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anel de 64 px: os pontos saem do contorno, espalhados e na quantidade pedida.
    #[test]
    fn emblema_vira_pontos_no_contorno() {
        let img = image::RgbaImage::from_fn(64, 64, |x, y| {
            let d = ((x as f32 - 31.5).powi(2) + (y as f32 - 31.5).powi(2)).sqrt();
            image::Rgba([255, 255, 255, if (18.0..26.0).contains(&d) { 255 } else { 0 }])
        });
        let mut png = vec![];
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let (pts, c) = emblem_points(&png, 8).unwrap();
        assert_eq!(pts.len(), 8);
        assert!(c.distance(pos2(0.5, 0.5)) < 0.02);
        let min_gap = (0..8).flat_map(|i| (i + 1..8).map(move |j| (i, j))).map(|(i, j)| pts[i].distance(pts[j])).fold(f32::MAX, f32::min);
        assert!(min_gap > 0.1, "pontos amontoados: {min_gap}");
        assert!(emblem_points(&png, 400).is_none(), "mais estrelas que contorno não vira figura");
    }

    /// Facções: artigo, aspas e afiliações múltiplas não separam a mesma facção; desconhecida e
    /// censurada não formam constelação.
    #[test]
    fn faccao_normaliza_o_nome() {
        assert_eq!(faction_key("O Fractiverso"), faction_key("Fractiverso"));
        assert_eq!(faction_key("A Família Montelli").map(|f| f.1), Some("Família Montelli".into()));
        assert_eq!(faction_key("“Sabujos Fantasmas”").map(|f| f.1), Some("Sabujos Fantasmas".into()));
        assert_eq!(faction_key("Pacto dos Dez Selos; Mengzhou - Ministério das Sentinelas").map(|f| f.1), Some("Pacto dos Dez Selos".into()));
        assert_eq!(faction_key("Desconhecido"), None);
        assert_eq!(faction_key("▉█"), None);
    }

    /// Região primeiro; sem região (ou sozinho nela) entra pela casa na região onde a casa vive;
    /// sem isso, a casa vira constelação; o resto fica solto.
    #[test]
    fn constelacao_por_regiao_depois_casa() {
        let l = |region: &str, aff: &str, name: &str, mates: Vec<usize>| Lore {
            region: faction_key(region),
            house: faction_key(aff),
            affiliation: aff.to_lowercase(),
            base: name.split_once(':').map(|(b, _)| b.trim().to_lowercase()).unwrap_or_default(),
            mates,
            pin: None,
        };
        let stars = vec![
            l("Rinascita", "Ragunna", "Cartethyia", vec![]),                          // 0 região
            l("Rinascita", "A Família Montelli", "Zani", vec![]),                      // 1 região
            l("Ragunna", "Família Montelli", "Carlotta", vec![]),                      // 2 casa → Rinascita
            l("Lahai-Roi", "Academia Tochestrela", "Aemeath", vec![]),                 // 3 região
            l("Lahai-Roi", "Tribo Roya", "Sigrika", vec![]),                           // 4 região
            l("Desconhecido", "Lahai-Roi", "Lucy", vec![6]),                           // 5 afiliação → Lahai-Roi
            l("Desconhecido", "Desconhecido", "Rebecca", vec![5]),                     // 6 dupla → Lahai-Roi
            l("Desconhecido", "Prefeitura de Mengzhou", "Hsin", vec![]),               // 7 afiliação → Mengzhou
            l("Mengzhou", "Pacto dos Dez Selos; Mengzhou - Ministério", "Suoming", vec![]), // 8 região
            l("Desconhecido", "Desconhecido", "Rover: Fotônico", vec![]),              // 9 nome
            l("Desconhecido", "Desconhecido", "Rover: Voltaico", vec![]),              // 10 nome
            l("▉█", "Fractiverso", "Denia", vec![]),                                   // 11 casa
            l("Desconhecido", "O Fractiverso", "Phrolova", vec![]),                    // 12 casa
            l("Cidade da Federação", "Aliança dos Médicos", "Lily", vec![7]),          // 13 solta
        ];
        let (g, why) = sky_groups(&stars);
        let find = |name: &str| g.iter().find(|x| x.0 == name).map(|x| (x.1, x.2.clone()));
        assert_eq!(find("Rinascita"), Some(("região", vec![0, 1, 2])));
        assert_eq!(find("Lahai-Roi"), Some(("região", vec![3, 4, 5, 6])));
        assert_eq!(find("Mengzhou"), Some(("região", vec![7, 8])));
        assert_eq!(find("Rover"), Some(("personagem", vec![9, 10])));
        assert_eq!(find("Fractiverso"), Some(("casa", vec![11, 12])));
        assert_eq!(g.len(), 5);
        assert_eq!((why[2], why[5], why[6], why[7], why[13]), (Some("casa"), Some("afiliação"), Some("time"), Some("afiliação"), None));
    }

    /// `PINNED` vence o perfil e junta a estrela a quem já está na região pelo perfil.
    #[test]
    fn fixadas_vencem_o_perfil() {
        let l = |region: &str, en: &str| Lore { region: faction_key(region), pin: pin_of(en), ..Default::default() };
        let stars = vec![
            l("Nova Federação", "Lynae"),        // 0 região
            l("Nova Federação", "Mornye"),       // 1 região
            l("Cidade da Federação", "Lily"),    // 2 fixada → Nova Federação
            l("Lahai-Roi", "Aemeath"),           // 3 região
            l("Lahai-Roi", "Sigrika"),           // 4 região
            l("Lahai-Roi", "Lucy"),              // 5 fixada → Colaboração
            l("Desconhecido", "Rebecca"),        // 6 fixada → Colaboração
            l("Huanglong", "Jingran"),           // 7 fixada → Mengzhou
            l("Desconhecido", "Hsin"),           // 8 fixada → Mengzhou
        ];
        let (g, why) = sky_groups(&stars);
        let find = |name: &str| g.iter().find(|x| x.0 == name).map(|x| (x.1, x.2.clone()));
        assert_eq!(find("Nova Federação"), Some(("região", vec![0, 1, 2])));
        assert_eq!(find("Lahai-Roi"), Some(("região", vec![3, 4])));
        assert_eq!(find("Colaboração"), Some(("casa", vec![5, 6])));
        assert_eq!(find("Mengzhou"), Some(("região", vec![7, 8])));
        assert_eq!((why[2], why[0]), (Some("fixada"), Some("região")));
    }

    /// Diagnóstico com os dados reais (só leitura): `cargo test -p tethys-app constelacoes_reais
    /// -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn constelacoes_reais() {
        let dir = std::env::var_os("TETHYS_DATA_DIR").map(std::path::PathBuf::from).unwrap_or_else(tethys_sync::default_data_dir);
        let store = Store::load(dir.clone());
        let Some(lib) = store.library.clone() else {
            println!("sem biblioteca em {}", dir.display());
            return;
        };
        let g = build_synergy(&store, &lib);
        let details = lib.resonators.iter().filter(|r| store.detail(r.id).is_some()).count();
        let teams = lib.resonators.iter().filter(|r| store.detail(r.id).is_some_and(|d| d.team.is_some())).count();
        println!("{} · {} Resonators · {details} fichas · {teams} com time · {} laços · erro: {:?}", dir.display(), lib.resonators.len(), g.edges.len(), store.error);
        let name = |id: u32| lib.resonator(id).map(|r| loc(&r.name).to_string()).unwrap_or_default();
        println!("{} constelações (região, ou casa para quem não tem região)", g.groups.len());
        for (k, (hub, m, faction)) in g.groups.iter().enumerate() {
            let real = g.bones[k].iter().filter(|b| b.2 > 0.0).count();
            println!("  [{}] {faction} · ✦ {} · {} estrelas · {real}/{} traços também jogam juntos · {}", g.kinds[k], name(*hub), m.len(), g.bones[k].len(), m.iter().map(|i| name(*i)).collect::<Vec<_>>().join(", "));
            for (a, b, w) in g.bridges.iter().filter(|e| e.0 == k && e.2 >= BRIDGE_MIN) {
                println!("      ponte {} ↔ {} · {w:.2}", g.groups[*a].2, g.groups[*b].2);
            }
            if let Some(f) = &g.figures[k] {
                println!("      figura: {} ({} estrelas no emblema)", f.logo, f.at.len());
            }
        }
        let open: Vec<String> = lib.sonatas.iter().flat_map(|s| s.effects.iter().filter(|e| crate::views::unfilled_params(&e.text).1).map(move |e| format!("{}: {}", loc(&s.name), e.text))).collect();
        println!("\nefeitos de Sonata com marcador sem valor: {}", open.len());
        for o in open.iter().take(5) {
            println!("  {o}");
        }
        let soltas: Vec<String> = lib.resonators.iter().filter(|r| !g.groups.iter().any(|x| x.1.contains(&r.id))).map(|r| name(r.id)).collect();
        println!("estrelas soltas: {}", soltas.join(", "));
        for (id, w) in &g.why {
            if *w != "região" {
                println!("  {} entrou por: {w}", name(*id));
            }
        }
        println!("\ntimes (titular [alternativas]) por Resonator:");
        for r in &lib.resonators {
            match store.detail(r.id).and_then(|d| d.team.clone()) {
                Some(t) => println!("  {} {}: {}", r.id, name(r.id), t.slots.iter().map(|s| format!("{}{:?}", name(s.main), s.alternatives)).collect::<Vec<_>>().join(" + ")),
                None => println!("  {} {}: SEM TIME", r.id, name(r.id)),
            }
        }
    }
}
