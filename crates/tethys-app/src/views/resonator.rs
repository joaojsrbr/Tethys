//! Página do Resonator.
//!
//! Atrás da página inteira fica a cena viva da pessoa ([`crate::scene`]), que responde à rolagem
//! ([`stage`]). Quem não tem cena publicada fica com o fundo de sempre: o hero com a arte do banner.
//!
//! Hero colapsável (sliver): começa expandido e encolhe numa barra compacta fixa ao rolar. Logo abaixo,
//! a navegação de seções fica presa no topo (pin) com scrollspy e
//! some no padrão "headroom": desliza para trás do hero ao rolar para baixo e volta ao rolar para
//! cima, com o mouse perto do topo ou ao pular de seção.
//! Todo o conteúdo vem de `details/<id>.json`; o que a fonte não trouxe aparece como indisponível.

mod guide;
mod lazy;
#[cfg(test)]
mod palco;
mod stage;
mod still;
mod want;

use super::crew::Place;
use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout, Pos2};
use tethys_sync::model::{ResonatorDetail, Stat, StatPoint};

const HERO_MAX: f32 = 340.0;
const HERO_MIN: f32 = 64.0;
const NAV_H: f32 = 44.0;
/// Largura do bloco de funções embaixo do nome: mais que isto, ele atravessa a arte.
const TAGS_W: f32 = 420.0;
const AVATAR_MAX: f32 = 120.0;
const AVATAR_MIN: f32 = 36.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sec {
    Overview,
    Weapons,
    Stats,
    Skills,
    Chain,
    Materials,
    Profile,
}

impl Sec {
    const ALL: [Sec; 7] = [Sec::Overview, Sec::Weapons, Sec::Stats, Sec::Skills, Sec::Chain, Sec::Materials, Sec::Profile];
    fn title(self) -> &'static str {
        match self {
            Sec::Overview => "Visão geral",
            Sec::Weapons => "Equipe e armas",
            Sec::Stats => "Atributos",
            Sec::Materials => "Materiais",
            Sec::Skills => "Habilidades",
            Sec::Chain => "Cadeia",
            Sec::Profile => "Perfil e história",
        }
    }
}

/// Chave (memória temporária do egui) onde a barra lateral publica, a cada quadro, o retângulo
/// do slot do avatar no card de Recentes. O avatar do hero voa até lá ao colapsar.
pub const DOCK_SLOT: &str = "resonator_dock_slot";

/// Chave onde a barra lateral guarda o último retângulo do avatar de cada Resonator listado
/// (Favoritos/Recentes). Usada no voo cruzado da troca de personagem.
pub const RECENT_RECTS: &str = "resonator_recent_rects";

/// O que a barra lateral precisa para desenhar o card "Aberto agora".
#[derive(Clone, Copy)]
pub struct Dock {
    pub id: u32,
    /// Progresso do colapso do hero (0 = aberto, 1 = recolhido).
    pub p: f32,
    /// Progresso de leitura da página inteira (0 a 1), usado no anel da barra recolhida.
    pub read: f32,
    /// Seção ativa (índice em `sections()`).
    pub active: usize,
    /// Quanto de cada seção já foi lido (0 a 1).
    pub fills: [f32; 7],
}

/// Voo cruzado ao trocar de Resonator: o avatar antigo volta para o item dele na lista
/// enquanto o novo sai do item dele e vem para o hero.
struct Swap {
    old_id: u32,
    old_face: Option<String>,
    from: Rect,
    t0: f64,
}

/// Progresso do voo do avatar: só entre 20% e 80% do colapso (passa menos tempo no caminho).
pub fn flight_q(p: f32) -> f32 {
    ((p - 0.2) / 0.6).clamp(0.0, 1.0)
}

/// Altura (pt) do véu de cor da ficha: desce do topo e some até o fundo normal.
const WASH_H: f32 = 520.0;

/// Tons do véu a partir da paleta do banner: a matiz da dominante com saturação contida e bem
/// escura (cor, não imagem: o banner desfocado atrás da página virava mancha, e amarelo
/// escurecido vira oliva sujo), e um segundo tom, do destaque, para a luz do canto.
fn wash_tones(p: [Color32; 4]) -> (Color32, Color32) {
    let tone = |c: Color32, s_max: f32, v: f32| {
        let mut h = egui::ecolor::Hsva::from(c);
        h.s = h.s.clamp(0.12, s_max);
        h.v = v;
        h.a = 1.0;
        Color32::from(h)
    };
    (tone(p[0], 0.55, 0.30), tone(p[2], 0.6, 0.42))
}

/// Opacidade do véu na altura `y` (cai em curva até zero em `WASH_H`).
fn wash_a(area: Rect, y: f32) -> f32 {
    let t = ((y - area.top()) / WASH_H).clamp(0.0, 1.0);
    0.9 * (1.0 - t).powi(2)
}

/// Véu de cor: faixas finas (malha com cor por vértice) do tom cheio no topo até transparente,
/// mais uma luz suave do destaque no alto à direita, atrás da arte do personagem.
fn paint_wash(p: &egui::Painter, area: Rect, tone: Color32, glow: Color32, alpha: f32) {
    if alpha <= 0.001 {
        return;
    }
    let mut m = egui::Mesh::default();
    let n = 24;
    for j in 0..=n {
        let y = area.top() + WASH_H * j as f32 / n as f32;
        let c = with_alpha(tone, wash_a(area, y) * alpha);
        m.colored_vertex(pos2(area.left(), y), c);
        m.colored_vertex(pos2(area.right(), y), c);
    }
    for j in 0..n as u32 {
        let (a, b) = (j * 2, j * 2 + 2);
        m.add_triangle(a, a + 1, b);
        m.add_triangle(a + 1, b + 1, b);
    }
    p.add(m);
    crate::backdrop::radial(p, pos2(area.right() - area.width() * 0.22, area.top() + 120.0), vec2(area.width() * 0.45, 360.0), with_alpha(glow, 0.14 * alpha));
}

/// Títulos das seções, na ordem da página (índice usado por `Action::JumpSection`).
pub fn sections() -> [&'static str; 7] {
    Sec::ALL.map(Sec::title)
}

/// Estado da página; zera quando muda o Resonator.
#[derive(Default)]
pub struct PageState {
    id: u32,
    /// Altura do hero aberto (com cena viva ele é maior) e da barra de seções à vista no último quadro.
    hero: f32,
    /// Altura do hero recolhido: a barra de sempre ou, com cena viva, a faixa com o rosto.
    min: f32,
    nav_shown: f32,
    /// Título da barra compacta: a seção que saiu, a que entrou e quando.
    crumb: Option<(Sec, Sec, f64)>,
    scroll_y: f32,
    max_scroll: f32,
    /// Rolagem animada: (de, para, início).
    anim: Option<(f32, f32, f64)>,
    tops: Vec<(Sec, f32)>,
    stat_level: Option<u32>,
    stat_sel: usize,
    skill_level: Option<usize>,
    chain_sel: usize,
    /// Quem está falando dela, no fim da página, e desde quando.
    heard: (usize, f64),
    // Snap do colapso: último y visto, quando mexeu, direção e última inversão de direção.
    last_y: f32,
    last_move: f64,
    last_dir: f32,
    dir_change: f64,
    snap_armed: bool,
    /// Avatar acoplado ao card "Aberto agora" (a barra de abas do topo some).
    docked: bool,
    /// Último retângulo e retrato do avatar (ponto de partida do voo cruzado).
    last_fly: Option<Rect>,
    /// O último quadro em que a ficha apareceu: se ele não é o anterior, a pessoa veio de outra tela.
    last_pass: u64,
    last_face: Option<String>,
    swap: Option<Swap>,
    /// Pedido de "voltar ao topo" (clique no item atual em Recentes).
    want_top: bool,
    /// Texto pedido por uma fala do Arquivo, e quando ele foi aberto no leitor.
    want_text: Option<(crate::archive::Source, String, Option<f64>)>,
    /// Topo de cada habilidade (coordenada do conteúdo) e pulso de borda após navegar.
    skill_tops: Vec<f32>,
    flash: Option<(usize, f64)>,
    /// Pulso no item da navegação de seções (atalhos de teclado).
    pulse: Option<(Sec, f64)>,
    keys_open: bool,
    last_g: f64,
    /// Mesa de farm: material escolhido e pulso vindo do link "custo".
    mesa: super::farm::MesaUi,
    /// A mesa está na coluna fixa (tela larga) e não dentro de Materiais.
    rail: bool,
    /// Barra de seções no padrão "headroom": some ao rolar para baixo (depois do hero recolher)
    /// e volta ao rolar para cima. `nav_acc` soma a rolagem na direção atual; `nav_prev_y` é o
    /// y do quadro anterior.
    nav_hidden: bool,
    nav_acc: f32,
    nav_prev_y: f32,
    /// Onde cada termo em destaque aparece: (habilidade, termo, y no conteúdo), do quadro anterior.
    term_pos: Vec<(usize, String, f32)>,
    /// Link de termo esperando a posição exata (a habilidade acabou de abrir).
    seek: Option<(usize, String)>,
    /// Termo de chegada piscando: (habilidade, termo, início).
    flash_term: Option<(usize, String, f64)>,
    /// Abertura da ficha (animação de entrada) e último quadro em que a página foi desenhada
    /// (voltar a ela depois de outra tela toca a entrada de novo).
    opened: f64,
    seen: f64,
    /// Fundo vivo pelo banner: o ambiente em uso e o da ficha anterior, que derrete por cima
    /// do novo (início marcado quando o novo fica pronto).
    bg: Option<crate::assets::Ambience>,
    bg_prev: Option<(crate::assets::Ambience, Option<f64>)>,
    /// Chegou de outra ficha: o fundo novo entra cheio (o derretimento faz a transição).
    bg_swapped: bool,
}

/// Derretimento do fundo ao trocar de Resonator.
const BG_SWAP: f64 = 0.4;

/// Duração da entrada da ficha.
const ENTER: f32 = 1.1;

/// Largura de conteúdo a partir da qual a Mesa de farm vira coluna fixa à direita.
const RAIL_FROM: f32 = 1400.0;

impl PageState {
    fn reset_for(&mut self, id: u32, now: f64) {
        if self.id != id {
            let swap = if self.id != 0 {
                self.last_fly.map(|from| Swap { old_id: self.id, old_face: self.last_face.take(), from, t0: now })
            } else {
                None
            };
            let bg_prev = self.bg.take().map(|a| (a, None));
            let bg_swapped = bg_prev.is_some();
            // A primeira ficha da sessão abre no alto (o egui lembraria a rolagem da última vez).
            let want_top = self.want_top || self.id == 0;
            *self = PageState { id, hero: HERO_MAX, min: HERO_MIN, nav_shown: NAV_H, swap, bg_prev, bg_swapped, want_top, want_text: self.want_text.take(), ..Default::default() };
            // Dev: `--scroll <px>` abre a página já rolada (capturas de tela).
            let args: Vec<String> = std::env::args().collect();
            if let Some(y) = args.iter().position(|a| a == "--scroll").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()) {
                // t0 no futuro: segura a posição (a memória do egui restauraria a rolagem antiga).
                self.anim = Some((y, y, 1e9));
                self.want_top = false;
            }
        }
    }

    /// A próxima ficha abre no alto, onde a cena é o assunto. Voltar pelo histórico não passa por aqui:
    /// quem volta encontra a leitura onde parou.
    pub fn open_top(&mut self) {
        self.scroll_y = 0.0;
        self.want_top = true;
    }

    /// Abre a ficha neste texto: o leitor o escolhe e a página rola até ele.
    pub fn open_text(&mut self, source: crate::archive::Source, title: String) {
        self.want_text = Some((source, title, None));
    }

    fn scroll_to(&mut self, y: f32, now: f64) {
        let to = y.clamp(0.0, self.max_scroll.max(0.0));
        self.anim = Some((self.scroll_y, to, now));
    }

    /// Quanto o hero já recolheu (0 = aberto, 1 = barra compacta).
    fn fold(&self) -> f32 {
        (self.scroll_y / (self.hero.max(HERO_MAX) - self.min)).clamp(0.0, 1.0)
    }

    /// Volta ao topo no próximo quadro (o hero reabre e o avatar volta ao lugar).
    pub fn request_top(&mut self) {
        self.want_top = true;
    }

    /// Estado para o card de Recentes na barra lateral (só para o Resonator desta página).
    pub fn dock(&self, id: u32) -> Option<Dock> {
        if self.id != id {
            return None;
        }
        let p = self.fold();
        let read = if self.max_scroll > 0.0 { (self.scroll_y / self.max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let active = Sec::ALL.iter().position(|s| *s == self.active()).unwrap_or(0);
        // Leitura por seção: quanto da seção já passou pela linha logo abaixo do cabeçalho fixo.
        let probe = self.scroll_y + self.header();
        let mut fills = [0.0; 7];
        for (i, (_, start)) in self.tops.iter().enumerate().take(7) {
            fills[i] = match self.tops.get(i + 1) {
                Some((_, end)) => ((probe - start) / (end - start).max(1.0)).clamp(0.0, 1.0),
                None => {
                    let s0 = start - self.header();
                    if self.max_scroll > s0 { ((self.scroll_y - s0) / (self.max_scroll - s0)).clamp(0.0, 1.0) } else { (probe >= *start) as u8 as f32 }
                }
            };
        }
        Some(Dock { id, p, read, active, fills })
    }

    /// Altura do cabeçalho fixo quando recolhido (sem a barra de abas se o avatar acoplou).
    fn header(&self) -> f32 {
        self.min + if self.docked { 0.0 } else { NAV_H }
    }

    /// Pula para a seção `i` (clique no índice do card na barra lateral).
    pub fn jump_index(&mut self, i: usize, now: f64) {
        if let Some(s) = Sec::ALL.get(i) {
            self.jump(*s, now);
        }
    }

    fn jump(&mut self, s: Sec, now: f64) {
        let top = self.tops.iter().find(|(t, _)| *t == s).map(|(_, y)| *y).unwrap_or(0.0);
        let y = if s == Sec::Overview { 0.0 } else { top - self.header() };
        self.scroll_to(y, now);
        self.pulse = Some((s, now));
    }

    fn active(&self) -> Sec {
        if self.max_scroll > 0.0 && self.scroll_y >= self.max_scroll - 2.0 {
            if let Some((s, _)) = self.tops.last() {
                return *s;
            }
        }
        let probe = self.scroll_y + self.min + NAV_H + 80.0;
        self.tops.iter().rev().find(|(_, top)| *top <= probe).map(|(s, _)| *s).unwrap_or(Sec::Overview)
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, page: &mut PageState, id: u32) {
    let now = ui.input(|i| i.time);
    let reduced = theme::reduced(ui.ctx());
    // Entrada nova só quando a navegação abriu a ficha (outra ficha ou volta de outra tela);
    // minimizar e restaurar a janela não conta.
    let fresh = page.id != id || page.seen != cx.entered;
    let pass = ui.ctx().cumulative_pass_nr();
    if page.id != id && (crate::shutter::busy(ui.ctx()) || page.last_pass + 1 < pass) {
        // Veio da grade, do Céu ou do Convene, não de outra ficha: quem estava aberto antes não aparece na chegada.
        (page.last_fly, page.bg) = (None, None);
    }
    page.reset_for(id, now);
    page.last_pass = pass;
    if fresh {
        page.opened = now;
        stage::opened(ui.ctx(), now);
    }
    page.seen = cx.entered;
    // Entrada (0 → 1): a arte assenta e o nome sobe; os blocos chegam sozinhos (`stage::arrive`).
    let ent = if reduced { 1.0 } else { crate::motion::progress(ui.ctx(), page.opened, ENTER) };
    let phase = |from: f32, dur: f32| crate::motion::ease_out((ent * ENTER - from) / dur);
    let Some(lib) = cx.store.library.clone() else {
        return;
    };
    let Some(r) = lib.resonator(id) else {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            empty_state(ui, "Registro não encontrado", "Este Resonator não está na biblioteca sincronizada atual.");
            ui.add_space(S3);
            if pill(ui, &with_icon(theme::icon::ARROW_LEFT, "Voltar à lista"), Btn::Ghost, true).clicked() {
                cx.actions.push(Action::Go(View::Catalog));
            }
        });
        return;
    };
    let detail = cx.store.detail(id);
    let d = detail.as_deref();
    let tint = element_color(&element_key(&lib, r));
    let area = ui.available_rect_before_wrap();
    // Tema do elemento: seleção de texto e preenchimentos ativos na cor do elemento.
    ui.visuals_mut().selection.bg_fill = with_alpha(tint, 0.38);

    // --- Fundo vivo pelo banner -------------------------------------------
    // Um véu na cor do banner desce do hero e some em `WASH_H` (a base do hero se funde nele);
    // a paleta também tinge a aurora do hero. O mouse move banner e personagem alguns pixels
    // (profundidade); trocar de Resonator mistura a cor antiga na nova.
    if let Some(a) = d.and_then(|d| d.art.banner.as_deref()).and_then(|b| crate::assets::ambience(ui.ctx(), &cx.store.asset_uri(b))) {
        page.bg = Some(a);
    }
    let par = {
        let target = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|q| area.contains(*q))
            .map(|q| ((q - area.center()) / (area.size() * 0.5).max(Vec2::splat(1.0))).clamp(Vec2::splat(-1.0), Vec2::splat(1.0)))
            .unwrap_or(Vec2::ZERO);
        if reduced {
            Vec2::ZERO
        } else {
            let x = ui.ctx().animate_value_with_time(ui.scope_id().with("bg_par_x"), target.x, 0.45);
            let y = ui.ctx().animate_value_with_time(ui.scope_id().with("bg_par_y"), target.y, 0.45);
            vec2(x, y)
        }
    };
    let palette = page.bg.as_ref().map(|a| a.palette);
    let appear = if page.bg_swapped { 1.0 } else { phase(0.0, 0.8) };
    // Tons do véu (com a troca de Resonator misturando a cor antiga na nova).
    let mut wash: Option<(Color32, Color32, f32)> = palette.map(|p| {
        let (t, g) = wash_tones(p);
        (t, g, appear)
    });
    if let Some((old, t0)) = &mut page.bg_prev {
        // Só começa a misturar quando o novo está pronto (sem passar pelo fundo vazio).
        if t0.is_none() && (page.bg.is_some() || d.is_some_and(|d| d.art.banner.is_none())) {
            *t0 = Some(now);
        }
        let k = t0.map(|t| ((now - t) / BG_SWAP) as f32).unwrap_or(0.0);
        if k < 1.0 {
            let e = 1.0 - crate::motion::ease_in_out(k.clamp(0.0, 1.0));
            let (ot, og) = wash_tones(old.palette);
            wash = Some(match wash {
                Some((t, g, _)) => (mix(t, ot, e), mix(g, og, e), 1.0),
                None => (ot, og, e),
            });
            ui.ctx().request_repaint();
        } else {
            page.bg_prev = None;
        }
    }
    // Tela larga: a sobra vira a Mesa de farm, fixa à direita enquanto se lê a página.
    let rail_w = if area.width() >= RAIL_FROM && d.is_some_and(super::farm::has_costs) { (area.width() * 0.27).clamp(360.0, 460.0) } else { 0.0 };
    page.rail = rail_w > 0.0;

    // --- Cena viva ---------------------------------------------------------
    // `cover` = quanto dela já se vê; o fundo de sempre sai na mesma medida.
    let live = crate::scene::has(id);
    let phone = theme::compact(ui.ctx());
    page.hero = stage::hero_max(area, live, phone);
    page.min = if live { stage::STRIP } else { HERO_MIN };
    let (hero_max, hero_min, cover) = (page.hero, page.min, crate::scene::cover(ui.ctx(), id));
    if let Some((tone, glow, a)) = wash {
        paint_wash(&ui.painter_at(area), area, tone, glow, a * (1.0 - cover));
    }
    if cover > 0.0 {
        // Onde a cena não chega, o banner oficial no escuro continua o cenário dela.
        ui.painter().rect_filled(area, 0.0, with_alpha(BASE, cover));
        if let Some(b) = d.and_then(|d| d.art.banner.as_deref()) {
            let br = Rect::from_center_size(area.center() - par * 5.0, area.size() + Vec2::splat(24.0));
            paint_cover(ui, &cx.store.asset_uri(b), br, area, vec2(0.5, 0.35), with_alpha(Color32::WHITE, 0.30 * cover * (1.0 - 0.6 * page.fold())));
        }
    }
    {
        // Sem cena também passa por aqui: é o que apaga a de quem estava aberto antes.
        let depth = if page.max_scroll > 0.0 { (page.scroll_y / page.max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let depth = ui.ctx().animate_value_with_time(ui.scope_id().with("scene_depth"), depth, if reduced { 0.0 } else { 0.5 });
        let head = (page.hero - page.scroll_y).clamp(page.min, page.hero);
        let to = stage::shot(area, page.rail, phone, stage::Scroll { fold: page.fold(), depth, head, strip: page.min }, par);
        crate::scene::paint(&ui.painter_at(area), "ficha", id, area, to, 1.0);
    }
    if std::mem::take(&mut page.want_top) {
        page.scroll_to(0.0, now);
        ui.ctx().request_repaint();
    }
    keyboard(ui, cx, page, id, now);

    // --- Rolagem (com animação suave ao pular de seção) --------------------
    if ui.input(|i| i.smooth_scroll_delta().y != 0.0) {
        page.anim = None;
    }
    // Vale também no quadro em que ela acaba: o último passo ainda é do pulo, não da pessoa.
    let gliding = page.anim.is_some();
    let mut scroll = egui::ScrollArea::vertical().id_salt(("resonator", id)).auto_shrink([false, false]);
    if let Some((from, to, t0)) = page.anim {
        let k = if reduced { 1.0 } else { ((now - t0) / 0.45).clamp(0.0, 1.0) as f32 };
        let e = 1.0 - (1.0 - k).powi(3);
        scroll = scroll.vertical_scroll_offset(from + (to - from) * e);
        if k >= 1.0 {
            page.anim = None;
        } else {
            ui.ctx().request_repaint();
        }
    }

    let mut tops = vec![];
    let out = scroll.show(ui, |ui| {
        let origin = ui.min_rect().top();
        // O cabeçalho deixa ver a cena, então o conteúdo acaba onde ele começa em vez de passar por baixo.
        let below = area.top() + (hero_max - (area.top() - origin)).clamp(hero_min, hero_max) + page.nav_shown;
        ui.set_clip_rect(ui.clip_rect().intersect(Rect::everything_below(below)));
        ui.add_space(hero_max + NAV_H);
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S2 as i8, bottom: 64 }).show(ui, |ui| {
            ui.set_width(ui.available_width() - if rail_w > 0.0 { rail_w + S5 } else { 0.0 });
            let Some(d) = d else {
                ui.add_space(S5);
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_sync(ui, cx, "Ficha ainda não baixada", "O detalhe deste Resonator vem na próxima sincronização.");
                });
                return;
            };
            let key = crate::motion::key_of([
                ui.available_width().to_bits() as u64,
                ui.ctx().pixels_per_point().to_bits() as u64,
                std::sync::Arc::as_ptr(&lib) as usize as u64,
                d as *const ResonatorDetail as usize as u64,
            ]);
            let mut lazy = lazy::Lazy::begin(ui, egui::Id::unique(("ficha_secs", id)), key);
            for (k, s) in Sec::ALL.into_iter().enumerate() {
                tops.push((s, ui.cursor().top() - origin));
                // Na abertura, a segunda seção à vista chega um pouco depois da primeira.
                let after = if now - page.opened < 0.6 { k as f32 * 0.09 } else { 0.0 };
                // Um pulo até um termo precisa das habilidades montadas para saber onde ele está. Um texto
                // pedido pelo Arquivo precisa da página inteira: quem o abre é a última seção, e o lugar
                // dela depende da altura das outras.
                let force = page.want_text.is_some() || (s == Sec::Skills && page.seek.is_some());
                lazy.show(ui, k, force, |ui| stage::arrive(ui, k, after, 30.0, |ui| match s {
                    Sec::Overview => {
                        want::show(ui, cx, &lib, page, r, d, now);
                        overview(ui, cx.store, &lib, r, d);
                    }
                    Sec::Weapons => weapons_sec(ui, cx, &lib, r, d),
                    Sec::Stats => stats(ui, cx.store, page, d, tint),
                    Sec::Materials => materials(ui, cx, &lib, page, d, tint, now),
                    Sec::Skills => skills(ui, cx.store, page, d, tint, origin, now),
                    Sec::Chain => chain(ui, cx.store, page, d, tint),
                    Sec::Profile => profile(ui, cx, page, d, origin, now),
                }));
            }
            lazy.end(ui.ctx());
        });
    });
    page.scroll_y = out.state.clamped_offset().y;
    page.max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
    page.tops = tops;
    snap(ui, page, now);

    // --- Hero colapsável --------------------------------------------------
    let h = (hero_max - page.scroll_y).clamp(hero_min, hero_max);
    let t = (h - hero_min) / (hero_max - hero_min); // 1 = expandido, 0 = recolhido
    let hero = Rect::from_min_size(area.min, vec2(area.width(), h));
    // Card "Aberto agora" na barra lateral: com ele, o avatar pousa lá e a barra de abas some
    // ao recolher (o índice do card substitui as abas).
    let slot = ui.ctx().data(|m| m.get_temp::<Rect>(egui::Id::unique(DOCK_SLOT)));
    page.docked = slot.is_some();
    let dk = if page.docked { 1.0 - t } else { 0.0 };
    // Headroom: só a rolagem do usuário esconde a barra (pulos de seção a mantêm, porque o
    // usuário está navegando por ela). 48 px para baixo escondem; 16 px para cima mostram.
    let dy = page.scroll_y - page.nav_prev_y;
    page.nav_prev_y = page.scroll_y;
    let past_hero = page.scroll_y >= hero_max - hero_min + NAV_H;
    let near_top = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| area.x_range().contains(p.x) && p.y >= hero.top() && p.y <= hero.bottom() + NAV_H);
    if gliding || page.anim.is_some() || !past_hero || near_top {
        page.nav_hidden = false;
        page.nav_acc = 0.0;
    } else if dy != 0.0 {
        if dy.signum() != page.nav_acc.signum() {
            page.nav_acc = 0.0;
        }
        page.nav_acc += dy;
        if page.nav_acc > 48.0 {
            page.nav_hidden = true;
        } else if page.nav_acc < -16.0 {
            page.nav_hidden = false;
        }
    }
    let hide = ui.ctx().animate_bool_with_time(ui.scope_id().with(("nav_hide", id)), page.nav_hidden, if reduced { 0.0 } else { 0.18 });
    let hide = hide * hide * (3.0 - 2.0 * hide);
    let nav_full = NAV_H * (1.0 - dk);
    // Altura visível: a barra desliza para trás do hero (não encolhe o texto).
    let nav_h = nav_full * (1.0 - hide);
    page.nav_shown = nav_h;
    let nav = Rect::from_min_size(pos2(area.left(), hero.bottom() + nav_h - nav_full), vec2(area.width(), nav_full));
    let nav_clip = Rect::from_min_size(pos2(area.left(), hero.bottom()), vec2(area.width(), nav_h));
    // Bloqueia o conteúdo que passa por baixo.
    crate::motion::shield(ui, hero.union(nav_clip), ui.scope_id().with(("hero_block", id)));

    // O hero de sempre: a arte parada do banner. Com cena viva, só aparece enquanto ela carrega.
    if cover < 1.0 {
        // A arte da pessoa espera: se a cena já está guardada, ela chega antes, e a pessoa não aparece duas
        // vezes. Quando a cena chega, a arte sai na primeira metade.
        let art_in = if live {
            let waited = (now - page.opened) as f32;
            if waited < 1.2 {
                ui.ctx().request_repaint();
            }
            crate::motion::ease_out((waited - 0.7) / 0.5) * (1.0 - 2.0 * cover).max(0.0)
        } else {
            phase(0.12, 0.8)
        };
        let s = still::Still { area, hero, max: hero_max, t, tint, wash, pointer: par, banner_in: phase(0.0, 0.8), art_in, detail: d };
        crate::motion::with_opacity(ui, 1.0 - cover, |ui| still::paint(ui, cx.store, &lib, r, &s));
    }
    let p = ui.painter_at(area);
    // Com cena, o cabeçalho recolhido é a faixa onde ela continua, e uma linha diz onde o conteúdo começa.
    let edge = cover * (1.0 - t);
    if edge > 0.0 {
        let bar = hero.union(nav_clip);
        p.hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, with_alpha(STAR, 0.10 * edge)));
    }

    // Avatar: sai do hero e pousa no card "Aberto agora". Primeiro desce até a altura do card
    // (ainda sobre o conteúdo), depois entra na barra pelo lado: nunca cruza o menu.
    let home = Rect::from_center_size(pos2(hero.left() + S5 + 4.0 + AVATAR_MAX / 2.0, hero.bottom() - S5 - AVATAR_MAX / 2.0 - 24.0), Vec2::splat(AVATAR_MAX));
    let compact = Rect::from_center_size(pos2(hero.left() + S4 + AVATAR_MIN / 2.0, hero.top() + hero_min / 2.0), Vec2::splat(AVATAR_MIN));
    let target = slot.unwrap_or(compact);
    let q = flight_q(1.0 - t);
    let (fly, fly_a) = if reduced {
        // Movimento reduzido: sem voo, só troca de opacidade entre o hero e o card.
        (if q < 0.5 { home } else { target }, (1.0 - 2.0 * q).abs())
    } else {
        let ey = ease_in_out_cubic((q / 0.65).min(1.0));
        let ex = ease_in_out_cubic(((q - 0.35) / 0.65).max(0.0));
        let c = pos2(egui::lerp(home.center().x..=target.center().x, ex), egui::lerp(home.center().y..=target.center().y, ey));
        (Rect::from_center_size(c, Vec2::splat(egui::lerp(home.width()..=target.width(), ease_in_out_cubic(q)))), 1.0)
    };
    // Âncora do nome: ao lado do retrato no hero; recolhido, no começo da barra compacta. Quando o retrato
    // vai para a barra lateral, o nome some no próprio lugar (andar para a esquerda passaria por cima dele).
    let anchor_c = if page.docked { Rect::from_x_y_ranges(home.x_range(), compact.y_range()) } else { compact };
    let arect = Rect::from_min_max(anchor_c.min.lerp(home.min, t), anchor_c.max.lerp(home.max, t));
    let face = d.and_then(|d| d.art.portrait.as_deref()).or(r.icon.as_deref());
    // O avatar viaja numa camada acima dos painéis, para poder cruzar até a barra lateral.
    let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("hero_avatar")));
    let draw_avatar = |rect: Rect, face: Option<&str>, a: f32, glow: f32| {
        if glow > 0.0 {
            lp.circle_filled(rect.center(), rect.width() / 2.0 + 6.0 * glow, with_alpha(tint, 0.10 * glow * a));
        }
        lp.circle_filled(rect.center(), rect.width() / 2.0 + 2.0, with_alpha(BASE, a));
        lp.circle_filled(rect.center(), rect.width() / 2.0, with_alpha(CONTROL, a));
        if let Some(f) = face {
            paint_round_image(ui.ctx(), &lp, &cx.store.asset_uri(f), rect, with_alpha(Color32::WHITE, a));
        }
        lp.circle_stroke(rect.center(), rect.width() / 2.0, Stroke::new(1.5, with_alpha(tint, (0.6 + 0.4 * glow) * a)));
    };
    // Troca de personagem: voo cruzado (400 ms, arcos em direções opostas).
    let swap_k = page.swap.as_ref().map(|sw| ((now - sw.t0) / 0.4) as f32).unwrap_or(1.0);
    // Veio de um card do catálogo: o retrato voa do card até aqui (no lugar do voo cruzado).
    let land_a = face.map(|f| crate::motion::land(ui.ctx(), &cx.store.asset_uri(f), fly, fly.width() / 2.0)).unwrap_or(1.0);
    // Veio do Céu: o avatar é o ícone que saiu do aro, e solta uma onda ao pousar.
    let from_sky = crate::figure::land(ui.ctx(), id, fly);
    if let Some((at, wave)) = from_sky {
        page.swap = None;
        draw_avatar(at, face, 1.0, t);
        if wave > 0.0 && wave < 1.0 {
            let e = crate::motion::ease_out(wave);
            for (k, reach) in [(1.0, 54.0), (0.6, 28.0)] {
                lp.circle_stroke(fly.center(), fly.width() / 2.0 + 2.0 + reach * e, Stroke::new(2.0 * (1.0 - e), with_alpha(tint, 0.8 * k * (1.0 - e))));
            }
        }
    } else if swap_k < 1.0 && !reduced && land_a >= 1.0 {
        let sw = page.swap.as_ref().expect("swap");
        let rects = ui.ctx().data(|m| m.get_temp::<std::collections::HashMap<u32, Rect>>(egui::Id::unique(RECENT_RECTS))).unwrap_or_default();
        let e = ease_in_out_cubic(swap_k);
        let arc = (std::f32::consts::PI * e).sin() * 30.0;
        let lerp_rect = |a: Rect, b: Rect| Rect::from_center_size(a.center().lerp(b.center(), e), Vec2::splat(egui::lerp(a.width()..=b.width(), e)));
        let old_to = rects.get(&sw.old_id).copied().unwrap_or(Rect::from_center_size(sw.from.center(), Vec2::splat(4.0)));
        let new_from = rects.get(&id).copied().unwrap_or(Rect::from_center_size(fly.center(), Vec2::splat(4.0)));
        let old_face = sw.old_face.as_deref().map(|f| f.to_owned());
        draw_avatar(lerp_rect(sw.from, old_to).translate(vec2(0.0, -arc)), old_face.as_deref(), 1.0 - 0.3 * e, 0.0);
        draw_avatar(lerp_rect(new_from, fly).translate(vec2(0.0, arc)), face, 1.0, t * e);
        ui.ctx().request_repaint();
    } else {
        page.swap = None;
        // Ele é pintado por cima da foto da tela anterior: cresce no próprio lugar quando ela já saiu.
        let born = crate::shutter::settled(ui.ctx());
        draw_avatar(Rect::from_center_size(fly.center(), fly.size() * egui::lerp(0.82..=1.0, born)), face, fly_a * land_a * born, t);
    }
    // A volta ao Céu sai daqui, esteja o avatar no hero ou no "Aberto agora".
    crate::figure::seat(ui.ctx(), id, fly);
    page.last_fly = Some(fly);
    page.last_face = face.map(str::to_owned);

    // Ponteiro sobre o "Aberto agora": linha na cor do elemento no topo da seção atual
    // ("você está aqui"), logo abaixo do cabeçalho fixo se a seção começou acima dele.
    let over = ui.ctx().data(|m| m.get_temp::<f32>(egui::Id::unique(crate::motion::OPEN_HOVER))).unwrap_or(0.0);
    if over > 0.01 && page.docked {
        let active = page.active();
        if let Some((_, top)) = page.tops.iter().find(|(s, _)| *s == active) {
            let y = (area.top() - page.scroll_y + top).max(hero.bottom() + nav_h + S2);
            let x1 = area.right() - S5 - if rail_w > 0.0 { rail_w + S5 } else { 0.0 };
            p.line_segment([pos2(area.left() + S5, y), pos2(x1, y)], Stroke::new(2.0, with_alpha(tint, over)));
        }
    }

    // No celular o nome fica sobre a pessoa, não ao lado dela: a base da arte escurece para ele ser lido,
    // e volta ao normal embaixo das abas.
    if phone && t > 0.0 {
        let top = hero.bottom() - 220.0;
        let dark = with_alpha(BASE, 0.78 * t);
        theme::gradient(&p, Rect::from_min_max(pos2(hero.left(), top), pos2(hero.right(), hero.bottom() - 60.0)), with_alpha(BASE, 0.0), dark, false);
        p.rect_filled(Rect::from_min_max(pos2(hero.left(), hero.bottom() - 60.0), hero.max), 0.0, dark);
        theme::gradient(&p, Rect::from_min_size(hero.left_bottom(), vec2(hero.width(), NAV_H)), dark, with_alpha(BASE, 0.0), false);
    }

    // Nome e metadados
    let name_size = egui::lerp(18.0..=36.0, t);
    // Acoplado: o nome some antes da seção ativa aparecer (sem sobreposição).
    // O ícone que vem do Céu chega pela direita: o texto só acende quando ele já saiu da frente.
    let clear = from_sky.map_or(1.0, |(at, _)| 1.0 - crate::figure::smooth((at.right() - arect.right()) / 60.0));
    let name_in = phase(0.18, 0.55) * clear;
    let meta_in = phase(0.3, 0.55) * clear;
    let name_a = if page.docked { ((t - 0.25) / 0.35).clamp(0.0, 1.0) } else { 1.0 } * name_in;
    let sec_a = if page.docked { ((0.25 - t) / 0.25).clamp(0.0, 1.0) } else { 0.0 };
    let nx = arect.right() + egui::lerp(S3..=S5, t);
    let set = |size: f32| p.layout_no_wrap(loc(&r.name).to_string(), FontId::new(size, theme::display()), with_alpha(STAR, name_a));
    let mut name = set(name_size);
    // Nome comprido em tela estreita: a letra encolhe até caber, em vez de sair cortado na borda.
    let room = hero.right() - S4 - nx;
    if name.size().x > room && room > 0.0 {
        name = set((name_size * room / name.size().x).floor().max(16.0));
    }
    let two = if live && !page.docked { 9.0 } else { 0.0 };
    let ny = egui::lerp((arect.center().y - two - name.size().y / 2.0)..=(arect.top() - 2.0), t) + 16.0 * (1.0 - name_in);
    let name_w = name.size().x;
    let name_h = name.size().y;
    if name_a > 0.0 {
        p.galley(pos2(nx, ny), name, STAR);
    }
    if sec_a > 0.0 {
        // Acoplado: o nome e as ★ já estão no card; a barra compacta mostra a seção ativa. Ao mudar de
        // seção o título desliza no sentido da leitura: o que passou sai, o novo entra atrás dele.
        const SLIDE: f32 = 0.26;
        let on = page.active();
        let (was, _, t0) = match page.crumb {
            Some(c) if c.1 == on => c,
            Some((_, last, _)) => (last, on, now),
            None => (on, on, now - 1.0),
        };
        page.crumb = Some((was, on, t0));
        let k = if reduced { 1.0 } else { crate::motion::ease_out(crate::motion::progress(ui.ctx(), t0, SLIDE)) };
        let order = |s: Sec| Sec::ALL.iter().position(|x| *x == s).unwrap_or(0);
        let way = if order(on) >= order(was) { 1.0 } else { -1.0 };
        let mid = pos2(hero.left() + S5, hero.top() + hero_min / 2.0);
        let hp = ui.painter_at(hero);
        // Na faixa com o rosto cabem os dois: quem é, e em que parte da ficha se está.
        let (at, size, color) = if live { (mid + vec2(0.0, 18.0), FS_BODY, MUTED) } else { (mid, 18.0, STAR) };
        if live {
            hp.text(mid - vec2(0.0, 10.0), Align2::LEFT_CENTER, loc(&r.name), FontId::new(26.0, theme::display()), with_alpha(STAR, sec_a));
        }
        let title = |s: Sec, dy: f32, a: f32| {
            let font = if live { FontId::proportional(size) } else { FontId::new(size, theme::display()) };
            hp.text(at + vec2(0.0, dy * way), Align2::LEFT_CENTER, s.title(), font, with_alpha(color, a * sec_a));
        };
        if k < 1.0 {
            title(was, -size * k, 1.0 - k);
        }
        title(on, size * (1.0 - k), k);
    } else {
        page.crumb = None;
    }
    if t > 0.05 {
        let a = if page.docked { name_a.min(meta_in) } else { ((t - 0.05) / 0.6).clamp(0.0, 1.0) * meta_in };
        let mut y = ny + name_h + 2.0 + 10.0 * (1.0 - meta_in) - 16.0 * (1.0 - name_in);
        if let Some(en) = r.name.get("en").filter(|en| en.as_str() != loc(&r.name)) {
            p.text(pos2(nx, y), Align2::LEFT_TOP, en, FontId::proportional(FS_BODY), with_alpha(MUTED, a));
            y += 22.0;
        }
        y += 4.0;
        let mut x = nx;
        // Sem espaço na linha (celular), o item desce para a linha de baixo.
        let line_end = hero.right() - S4;
        let row = |x: &mut f32, y: &mut f32, icon: Option<&str>, text: &str, color: Color32| {
            let tw = p.layout_no_wrap(text.to_owned(), FontId::proportional(FS_CONTROL), color).size().x + if icon.is_some() { 22.0 } else { 0.0 };
            if *x > nx && *x + tw > line_end {
                *x = nx;
                *y += 22.0;
            }
            if let Some(i) = icon {
                let ir = Rect::from_min_size(pos2(*x, *y), Vec2::splat(18.0));
                super::paint_icon(ui, &cx.store.asset_uri(i), ir, with_alpha(Color32::WHITE, a));
                *x += 22.0;
            }
            let rr = p.text(pos2(*x, *y + 9.0), Align2::LEFT_CENTER, text, FontId::proportional(FS_CONTROL), with_alpha(color, a));
            *x = rr.right() + S4;
        };
        row(&mut x, &mut y, None, &"★".repeat(r.rarity as usize), rarity_color(r.rarity));
        if let Some(e) = element(&lib, r.element_id) {
            row(&mut x, &mut y, e.icon.as_deref(), loc(&e.name), element_color(&e.key));
        }
        if let Some(w) = weapon(&lib, r.weapon_type_id) {
            row(&mut x, &mut y, w.icon.as_deref(), loc(&w.name), TEXT);
        }
        // Funções (tags) como pílulas. Quebram em até duas linhas dentro da área livre à esquerda
        // da arte do personagem (antes iam numa linha só e passavam por cima da arte e para fora
        // da tela com 7 funções, ex.: Lynae). O que não cabe vira "+N", com a lista no hover.
        if let Some(d) = d {
            let art_w = (hero.width() * 0.42).min(560.0);
            let max_x = (hero.right() - art_w - S4).clamp(nx + 320.0, nx + TAGS_W).min(hero.right() - S4);
            let (row_h, gap) = (22.0, 6.0);
            let mut x = nx;
            let mut y = y + 30.0;
            let mut row = 0;
            let font = FontId::proportional(FS_LABEL);
            let pill_w = |text: &str| p.layout_no_wrap(text.to_owned(), font.clone(), MUTED).size().x + 22.0;
            for (k, tag) in d.tags.iter().enumerate() {
                let w = pill_w(&tag.name);
                let rest = d.tags.len() - k;
                // Na última linha, guarda lugar para o "+N" se ainda vier mais depois desta.
                let more_w = if rest > 1 { pill_w(&format!("+{}", rest - 1)) + S2 } else { 0.0 };
                let fits = |x: f32| x + w + if row == 1 { more_w } else { 0.0 } <= max_x;
                if !fits(x) && x > nx {
                    if row == 1 {
                        // Sem lugar: "+N" com as funções restantes no hover.
                        let names: Vec<&str> = d.tags[k..].iter().map(|t| t.name.as_str()).collect();
                        let label = format!("+{}", names.len());
                        let pr = Rect::from_min_size(pos2(x, y), vec2(pill_w(&label), row_h));
                        p.rect_filled(pr, 11.0, with_alpha(CONTROL, 0.8 * a));
                        p.rect_stroke(pr, 11.0, Stroke::new(1.0, with_alpha(LINE_STRONG, a)), egui::StrokeKind::Inside);
                        p.text(pr.center(), Align2::CENTER_CENTER, label, font.clone(), with_alpha(TEXT, a));
                        let more = ui.interact(pr, ui.scope_id().with(("more_tags", id)), Sense::hover());
                        super::rich_tip(more, None, "Outras funções", &names.join("\n"), None);
                        break;
                    }
                    row += 1;
                    x = nx;
                    y += row_h + gap;
                }
                let c = tag.color.as_deref().and_then(hex_color).unwrap_or(MUTED);
                // Pílula sozinha mais larga que a linha (celular): o texto termina em "…".
                let mut job = egui::text::LayoutJob::simple_singleline(tag.name.clone(), font.clone(), with_alpha(c, a));
                job.wrap = egui::text::TextWrapping { max_width: (max_x - x - 22.0).max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                let g = p.layout_job(job);
                let pr = Rect::from_min_size(pos2(x, y), vec2(g.size().x + 22.0, row_h));
                // Fundo escuro por baixo da cor: sobre a cena, só a cor clara não daria leitura.
                p.rect_filled(pr, 11.0, with_alpha(SHELL, 0.72 * a));
                p.rect(pr, 11.0, with_alpha(c, 0.10 * a), Stroke::new(1.0, with_alpha(c, 0.35 * a)), egui::StrokeKind::Inside);
                p.circle_filled(pos2(pr.left() + 10.0, pr.center().y), 3.0, with_alpha(c, a));
                p.galley(pos2(pr.left() + 17.0, pr.center().y - g.size().y / 2.0), g, c);
                x = pr.right() + S2;
            }
        }
    }
    // Barra compacta: estrelas e elemento ao lado do nome (só sem o card na barra lateral).
    if t < 0.6 && !page.docked {
        let a = 1.0 - t / 0.6;
        // Na faixa com o rosto há altura para uma segunda linha, e a largura fica para a pessoa.
        let (mut x, y) = if live { (nx, arect.center().y + 14.0) } else { (nx + name_w + S3, arect.center().y) };
        if let Some(e) = element(&lib, r.element_id) {
            if let Some(i) = &e.icon {
                super::paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(pos2(x + 8.0, y), Vec2::splat(16.0)), with_alpha(Color32::WHITE, a));
                x += 22.0;
            }
        }
        p.text(pos2(x, y), Align2::LEFT_CENTER, "★".repeat(r.rarity as usize), FontId::proportional(FS_LABEL), with_alpha(rarity_color(r.rarity), a));
    }

    // Favoritar + proveniência (canto superior direito)
    let fav = cx.favorites.contains(&r.id);
    let fr = Rect::from_center_size(pos2(hero.right() - S4 - 16.0, egui::lerp((hero.top() + hero_min / 2.0)..=(hero.top() + S4 + 16.0), t)), Vec2::splat(32.0));
    let fresp = ui.interact(fr, ui.scope_id().with(("fav", id)), Sense::click());
    let fresp = super::action_tip(fresp, if fav { "Remover dos favoritos" } else { "Favoritar" }, None);
    let hov = ui.ctx().animate_bool(fresp.id, fresp.hovered());
    ui.painter().circle_filled(fr.center(), 16.0, with_alpha(SHELL, 0.75 + 0.15 * hov));
    ui.painter().circle_stroke(fr.center(), 16.0, Stroke::new(1.0, mix(LINE_STRONG, SIGNAL, if fav { 0.6 } else { hov * 0.4 })));
    theme::paint_icon(ui.painter(), fr.center(), theme::icon::STAR, 15.0, if fav { SIGNAL } else { mix(MUTED, STAR, hov) });
    if fresp.clicked() {
        cx.actions.push(Action::ToggleFavorite(r.id));
    }
    // Atalhos ao lado do favorito, sempre à mão (o cabeçalho é fixo): a build e o time dele.
    let mut tools_left = fr.left();
    for (key, glyph, tip, act) in [
        ("hero_team", theme::icon::USERS, "Montar time na Oficina", Action::BuildTeam(r.id)),
        ("hero_build", theme::icon::HAMMER, "Abrir a build e o dano na Oficina", Action::OpenBuild(r.id)),
    ] {
        let br = fr.translate(vec2(tools_left - S2 - fr.right(), 0.0));
        let resp = super::action_tip(ui.interact(br, ui.scope_id().with((key, id)), Sense::click()), tip, None);
        let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
        ui.painter().circle(br.center(), 16.0, with_alpha(SHELL, 0.75 + 0.15 * hov), Stroke::new(1.0, mix(LINE_STRONG, STAR, hov * 0.4)));
        theme::paint_icon(ui.painter(), br.center(), glyph, 15.0, mix(MUTED, STAR, hov));
        if resp.clicked() {
            cx.actions.push(act);
        }
        tools_left = br.left();
    }
    // O time principal: ao lado do nome, ou como mais um botão quando ali não cabe.
    let seat_a = ((t - 0.3) / 0.4).clamp(0.0, 1.0) * name_a.min(meta_in);
    let pill = super::crew::size(ui.painter(), id, Place::Page);
    let at = pos2(nx + name_w + S4, ny + name_h / 2.0 - pill.y / 2.0 + 2.0);
    if at.x + pill.x < hero.right() - S5 {
        if seat_a > 0.01 {
            super::crew::control(ui, cx.store, cx.actions, id, at, Place::Page, fly, seat_a);
        }
    } else {
        let s = super::crew::size(ui.painter(), id, Place::Icon);
        let br = Rect::from_center_size(pos2(tools_left - S2 - 16.0, fr.center().y), s);
        super::crew::control(ui, cx.store, cx.actions, id, br.min, Place::Icon, fly, 1.0);
        tools_left = br.left();
    }
    if t > 0.3 {
        let a = (t - 0.3) / 0.7;
        let source = lib.meta.sources.iter().find(|s| s.id == r.source).map(|s| s.name.as_str()).unwrap_or("—");
        let g = p.layout_no_wrap(format!("#{}  ·  {source}  ·  {}", r.id, ago(lib.meta.synced_at_unix)), FontId::monospace(FS_LABEL), with_alpha(MUTED, a));
        let gr = Rect::from_min_size(pos2(tools_left - S3 - g.size().x - 2.0 * S2, fr.center().y - 12.0), vec2(g.size().x + 2.0 * S2, 24.0));
        // No celular os botões ficam com o espaço (a fonte também está no rodapé da ficha).
        if gr.left() > hero.left() + S4 {
            p.rect_filled(gr, 12.0, with_alpha(SHELL, 0.7 * a));
            p.galley(pos2(gr.left() + S2, gr.center().y - g.size().y / 2.0), g, MUTED);
        }
    }

    // --- Navegação de seções (fixa, com scrollspy) ------------------------
    let pinned = 1.0 - t;
    if page.docked && pinned > 0.5 {
        let br = Rect::from_center_size(pos2(tools_left - S3 - 40.0, hero.top() + hero_min / 2.0), vec2(80.0, 32.0));
        let resp = ui.interact(br, ui.scope_id().with("to_top_compact"), Sense::click());
        let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
        // O mesmo fundo dos botões ao lado: por trás pode estar a parte clara da cena.
        let a = (pinned - 0.5) * 2.0;
        ui.painter().rect(br, 16.0, with_alpha(SHELL, (0.75 + 0.15 * hov) * a), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, STAR, hov * 0.4), a)), egui::StrokeKind::Inside);
        let g = ui.painter().layout_job(theme::ic(theme::icon::ARROW_UP, "Topo", FS_LABEL, Some(with_alpha(mix(MUTED, STAR, hov), a))));
        ui.painter().galley(br.center() - g.size() / 2.0, g, STAR);
        if resp.clicked() {
            page.scroll_to(0.0, now);
            ui.ctx().request_repaint();
        }
    }
    // Sombra embaixo do que estiver fixo (barra ou, escondida, o próprio hero).
    if pinned > 0.0 {
        let sh = Rect::from_min_size(nav_clip.left_bottom(), vec2(nav.width(), 14.0));
        vgradient(&ui.painter_at(area), sh, Color32::from_black_alpha((70.0 * pinned * (1.0 - cover)) as u8), Color32::TRANSPARENT);
    }
    let mut p = ui.painter_at(nav_clip);
    // Enquanto a página se abre a partir de uma estrela, só a cena aparece na janela que cresce.
    let settled = crate::shutter::settled(ui.ctx());
    p.multiply_opacity((1.0 - dk) * settled);
    // Sobre a cena a barra não tem fundo: o véu dela já deixa os nomes legíveis.
    p.rect_filled(nav, 0.0, with_alpha(mix(BASE, SHELL, pinned), 1.0 - cover));
    p.line_segment([nav.left_bottom(), nav.right_bottom()], Stroke::new(1.0, with_alpha(mix(LINE, LINE_STRONG, pinned), 1.0 - cover)));
    // Escondida, a barra não recebe cliques (os itens ficariam atrás do hero).
    if d.is_some() && nav_h > 4.0 && hide < 0.5 {
        let active = page.active();
        // Tela estreita (celular): as abas não cabem; a faixa desliza para manter a seção ativa
        // no meio, com as vizinhas à vista dos dois lados.
        let x0 = nav.left() + S5 - S3;
        let room = nav.right() - if pinned > 0.5 { S4 + 80.0 + S2 } else { S3 } - x0;
        let widths: Vec<f32> = Sec::ALL.iter().map(|s| p.layout_no_wrap(s.title().to_string(), FontId::proportional(FS_CONTROL), TEXT).size().x + 2.0 * S3).collect();
        let total = widths.iter().sum::<f32>() + S1 * (widths.len() as f32 - 1.0);
        let ai = Sec::ALL.iter().position(|s| *s == active).unwrap_or(0);
        let off_t = if total > room {
            let left = widths[..ai].iter().sum::<f32>() + S1 * ai as f32;
            (left + widths[ai] / 2.0 - room / 2.0).clamp(0.0, total - room)
        } else {
            0.0
        };
        let off = ui.ctx().animate_value_with_time(ui.scope_id().with("nav_off"), off_t, if reduced { 0.0 } else { 0.25 });
        let strip = Rect::from_x_y_ranges((x0 - S2)..=(x0 + room), nav.y_range());
        let p = p.with_clip_rect(p.clip_rect().intersect(strip));
        let mut x = x0 - off;
        let mut under: Option<(f32, f32)> = None;
        for s in Sec::ALL {
            let g = p.layout_no_wrap(s.title().to_string(), FontId::proportional(FS_CONTROL), TEXT);
            let pr = Rect::from_min_size(pos2(x, nav.center().y - 14.0), vec2(g.size().x + 2.0 * S3, 28.0));
            let resp = ui.interact(pr.intersect(strip), ui.scope_id().with(("nav", s.title())), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            if hov > 0.0 {
                p.rect_filled(pr, R_CONTROL, with_alpha(STAR, 0.05 * hov));
            }
            let on = s == active;
            if let Some((_, t0)) = page.pulse.filter(|(ps, _)| *ps == s) {
                let k = ((now - t0) / 0.3) as f32;
                if k < 1.0 {
                    p.rect_filled(pr, R_CONTROL, with_alpha(tint, 0.28 * (1.0 - k)));
                    ui.ctx().request_repaint();
                } else {
                    page.pulse = None;
                }
            }
            // Sobre a cena não há fundo para esmaecer as bordas da faixa: quem some é o próprio nome.
            let inside = (pr.intersect(strip).width() / pr.width()).clamp(0.0, 1.0);
            let ink = with_alpha(if on { STAR } else { mix(mix(MUTED, TEXT, cover * 0.7), STAR, hov) }, egui::lerp(1.0..=inside.powi(3), cover));
            p.galley_with_override_text_color(pos2(pr.left() + S3, pr.center().y - g.size().y / 2.0), g, ink);
            if on {
                under = Some((pr.left() + S3, pr.width() - 2.0 * S3));
            }
            if resp.clicked() {
                page.jump(s, now);
                ui.ctx().request_repaint();
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            x = pr.right() + S1;
        }
        if let Some((ux, uw)) = under {
            let ux = ui.ctx().animate_value_with_time(ui.scope_id().with("nav_ux"), ux, 0.2);
            let uw = ui.ctx().animate_value_with_time(ui.scope_id().with("nav_uw"), uw, 0.2);
            // Sublinhado da seção ativa na cor do elemento.
            p.rect_filled(Rect::from_min_size(pos2(ux, nav.bottom() - 2.0), vec2(uw, 2.0)), 1.0, tint);
        }
        if total > room {
            // Bordas esmaecidas onde há mais abas.
            let fade = with_alpha(mix(BASE, SHELL, pinned), 1.0 - cover);
            if off > 1.0 {
                hgradient(&p, Rect::from_x_y_ranges(strip.left()..=(strip.left() + 28.0), (nav.top() + 1.0)..=(nav.bottom() - 1.0)), fade, with_alpha(fade, 0.0));
            }
            if off < total - room - 1.0 {
                hgradient(&p, Rect::from_x_y_ranges((strip.right() - 28.0)..=strip.right(), (nav.top() + 1.0)..=(nav.bottom() - 1.0)), with_alpha(fade, 0.0), fade);
            }
        }
        // Voltar ao topo quando recolhido
        if pinned > 0.5 {
            let br = Rect::from_center_size(pos2(nav.right() - S4 - 40.0, nav.center().y), vec2(80.0, 26.0));
            let resp = ui.interact(br, ui.scope_id().with("to_top"), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            // Fora da faixa das abas (que tem recorte próprio).
            let mut bp = ui.painter_at(nav_clip);
            bp.multiply_opacity(1.0 - dk);
            bp.rect_filled(br, R_CONTROL, with_alpha(STAR, 0.03 + 0.05 * hov));
            let g = bp.layout_job(theme::ic(theme::icon::ARROW_UP, "Topo", FS_LABEL, Some(with_alpha(mix(MUTED, STAR, hov), (pinned - 0.5) * 2.0))));
            bp.galley(br.center() - g.size() / 2.0, g, STAR);
            if resp.clicked() {
                page.scroll_to(0.0, now);
                ui.ctx().request_repaint();
            }
        }
    }
    // --- Mesa de farm na coluna fixa (tela larga) -------------------------
    // Acompanha o conteúdo até o cabeçalho recolher e depois fica presa logo abaixo dele.
    if let Some(d) = d.filter(|_| rail_w > 0.0) {
        let top = hero.bottom() + nav_h + S4;
        let rr = Rect::from_min_max(pos2(area.right() - S5 - rail_w, top), pos2(area.right() - S5, area.bottom() - S3));
        if rr.height() > 140.0 {
            let mut ru = ui.new_child(egui::UiBuilder::new().max_rect(rr).layout(Layout::top_down(Align::Min)));
            ru.set_clip_rect(rr.expand(2.0).intersect(area));
            ru.multiply_opacity(settled);
            theme::panel_frame().show(&mut ru, |ui| {
                egui::ScrollArea::vertical().id_salt(("farm_rail", id)).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    super::farm::mesa(ui, cx, &lib, id, d, &mut page.mesa, tint, now);
                });
            });
        }
    }
    if page.keys_open {
        keys_help(ui, page);
    }
}

/// Snap do colapso: parado por 140 ms no meio do caminho (15–85%), completa o movimento no sentido em que
/// a rolagem ia (um toque na roda recolhe ou reabre, nunca devolve a página).
/// Não briga com o trackpad: espera 300 ms depois de uma inversão de direção.
fn snap(ui: &egui::Ui, page: &mut PageState, now: f64) {
    let y = page.scroll_y;
    if (y - page.last_y).abs() > 0.1 {
        let dir = (y - page.last_y).signum();
        if page.last_dir != 0.0 && dir != page.last_dir {
            page.dir_change = now;
        }
        page.last_dir = dir;
        page.last_y = y;
        page.last_move = now;
        page.snap_armed = page.anim.is_none();
    }
    let range = page.hero - page.min;
    // Sem a barra de seções, o recolhido acaba com a primeira seção encostada no cabeçalho: parar antes
    // deixaria o vão dela.
    let end = if page.docked { range + NAV_H } else { range };
    let p = y / range;
    let past = if page.docked && page.last_dir > 0.0 { y >= end - 1.0 } else { p >= 0.85 };
    if !page.snap_armed || page.anim.is_some() || p <= 0.15 || past {
        return;
    }
    let held = ui.input(|i| i.pointer.any_down());
    let wait = (0.14 - (now - page.last_move)).max(0.3 - (now - page.dir_change));
    if held {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    } else if wait > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
    } else {
        page.snap_armed = false;
        page.scroll_to(if page.last_dir < 0.0 { 0.0 } else { end }, now);
        ui.ctx().request_repaint();
    }
}

/// Atalhos da página (ignorados com texto em edição ou Ctrl/Alt/Cmd).
fn keyboard(ui: &egui::Ui, cx: &mut Ctx, page: &mut PageState, id: u32, now: f64) {
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let keys: Vec<(egui::Key, egui::Modifiers)> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    for (key, m) in keys {
        // Qualquer tecla cancela um snap pendente.
        page.snap_armed = false;
        if m.ctrl || m.alt || m.command || m.mac_cmd {
            continue;
        }
        if page.keys_open {
            if key == egui::Key::Escape {
                page.keys_open = false;
            }
            continue;
        }
        let idx = Sec::ALL.iter().position(|s| *s == page.active()).unwrap_or(0);
        use egui::Key::*;
        match key {
            J => page.jump(Sec::ALL[(idx + 1).min(Sec::ALL.len() - 1)], now),
            K => page.jump(Sec::ALL[idx.saturating_sub(1)], now),
            Num1 | Num2 | Num3 | Num4 | Num5 | Num6 | Num7 => {
                let n = [Num1, Num2, Num3, Num4, Num5, Num6, Num7].iter().position(|k| *k == key).unwrap_or(0);
                page.jump(Sec::ALL[n], now);
            }
            G => {
                if now - page.last_g < 0.5 {
                    page.scroll_to(0.0, now);
                    page.last_g = 0.0;
                } else {
                    page.last_g = now;
                }
            }
            OpenBracket | CloseBracket => {
                let list = cx.recent;
                if let Some(i) = list.iter().position(|r| *r == id).filter(|_| list.len() > 1) {
                    let n = list.len();
                    let j = if key == CloseBracket { (i + 1) % n } else { (i + n - 1) % n };
                    cx.actions.push(Action::Switch(View::Resonator(list[j])));
                }
            }
            Questionmark => page.keys_open = true,
            Slash if m.shift => page.keys_open = true,
            _ => {}
        }
        ui.ctx().request_repaint();
    }
}

/// Lista de atalhos (`?`); fecha com Esc ou clique fora.
fn keys_help(ui: &egui::Ui, page: &mut PageState) {
    let modal = egui::Modal::new(egui::Id::unique("resonator_keys")).show(ui.ctx(), |ui| {
        ui.set_width(360.0);
        ui.label(theme::title("Atalhos de teclado", FS_PANEL_TITLE));
        ui.add_space(S3);
        egui::Grid::new("keys_grid").num_columns(2).spacing(vec2(S4, S2)).show(ui, |ui| {
            for (k, what) in [
                ("J  K", "Próxima e anterior seção"),
                ("1 … 7", "Ir direto para a seção"),
                ("G  G", "Voltar ao topo"),
                ("[  ]", "Resonator anterior e próximo em Recentes"),
                ("?", "Abrir esta lista"),
                ("Esc", "Fechar"),
            ] {
                ui.label(RichText::new(k).monospace().color(STAR));
                ui.label(RichText::new(what).color(MUTED));
                ui.end_row();
            }
        });
    });
    if modal.should_close() {
        page.keys_open = false;
    }
}

// ---------------------------------------------------------------------------
// Peças
// ---------------------------------------------------------------------------

fn head(ui: &mut egui::Ui, title: &str) {
    ui.add_space(S5 + S2);
    ui.label(theme::title(title, FS_READOUT));
    ui.add_space(S3);
}

/// Título de seção com a ação dela na mesma linha, encostada na direita.
fn head_link(ui: &mut egui::Ui, title: &str, action: &str) -> egui::Response {
    ui.add_space(S5 + S2);
    let r = ui.horizontal(|ui| {
        ui.label(theme::title(title, FS_READOUT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| link(ui, &format!("{action} {}", theme::icon::ARROW_RIGHT))).inner
    });
    ui.add_space(S3);
    r.inner
}

/// Botão pequeno de uma fileira em que um fica ligado (níveis do gráfico, abas do leitor).
fn tab_btn(ui: &mut egui::Ui, text: &str, on: bool) -> egui::Response {
    let font = FontId::new(FS_LABEL, if on { theme::strong() } else { egui::FontFamily::Proportional });
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 2.0 * S2 + 4.0).max(30.0), 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, R_CONTROL, if on { ACTIVE } else { mix(BASE, CONTROL, hov) }, Stroke::new(1.0, if on { LINE_STRONG } else { LINE }), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, if on { STAR } else { mix(MUTED, TEXT, hov) });
    resp
}

fn unavailable(ui: &mut egui::Ui, what: &str) {
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("Dado indisponível nesta versão — {what}.")).color(MUTED));
    });
}

/// Rótulo de um painel: o mesmo das outras telas.
fn kicker(ui: &mut egui::Ui, text: &str) {
    ui.label(theme::label(text));
}

/// Duas colunas que empilham em janelas estreitas. A segunda chega logo depois da primeira.
fn two_cols(ui: &mut egui::Ui, ratio: f32, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    let salt = ui.next_auto_id();
    if w < 820.0 {
        left(ui);
        ui.add_space(S4);
        stage::arrive(ui, salt, 0.0, 24.0, right);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S4;
        let lw = ((w - S4) * ratio).floor();
        let rw = w - S4 - lw;
        ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(lw);
            left(ui);
        });
        ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rw);
            stage::arrive(ui, salt, 0.09, 24.0, right);
        });
    });
}

fn icon_disc(ui: &egui::Ui, store: &Store, rect: Rect, icon: Option<&str>, ring: Color32) {
    let p = ui.painter();
    p.circle_filled(rect.center(), rect.width() / 2.0, CONTROL);
    if let Some(i) = icon {
        super::paint_icon(ui, &store.asset_uri(i), rect.shrink(rect.width() * 0.12), Color32::WHITE);
    }
    p.circle_stroke(rect.center(), rect.width() / 2.0, Stroke::new(1.0, ring));
}

fn fmt_num(v: f64) -> String {
    if v.abs() >= 1000.0 {
        let n = v.round() as i64;
        let s = n.abs().to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push('.');
            }
            out.push(ch);
        }
        if n < 0 { format!("-{out}") } else { out }
    } else if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

pub(super) fn point_at(stat: &Stat, level: u32) -> Option<&StatPoint> {
    stat.levels.iter().rev().find(|p| p.level <= level).or_else(|| stat.levels.first())
}

pub(crate) fn stat_text(p: &StatPoint) -> String {
    // Vírgula decimal em todo o app: a fonte manda "24.30%", o resto da interface usa "587,5".
    if p.display.is_empty() { fmt_num(p.value) } else { p.display.replace('.', ",") }
}

// ---------------------------------------------------------------------------
// Seções
// ---------------------------------------------------------------------------

/// Visão geral em duas colunas da mesma altura: à esquerda, a introdução como abertura (serifa
/// grande, aspas) e as funções em combate como blocos; à direita, a ficha com ícones e as vozes.
/// O prato especial mora em "Perfil e história".
fn overview(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, d: &ResonatorDetail) {
    head(ui, "Visão geral");
    let tint = element_color(&element_key(lib, r));
    let wide = ui.available_width() >= 820.0;
    let hid = ui.make_persistent_id(("overview_h", d.id));
    let min_h = if wide { ui.ctx().data(|m| m.get_temp::<f32>(hid)).unwrap_or(0.0) } else { 0.0 };
    let (mut h1, mut h2) = (0.0f32, 0.0f32);
    two_cols(ui, 0.62, |ui| h1 = overview_lead(ui, store, d, tint, min_h), |ui| h2 = overview_sheet(ui, store, lib, r, d, tint, min_h));
    let max_h = h1.max(h2);
    if wide && (max_h - min_h).abs() > 0.5 {
        ui.ctx().data_mut(|m| m.insert_temp(hid, max_h));
        ui.ctx().request_repaint();
    }
}

/// Introdução + funções em combate. Devolve a altura natural do conteúdo.
fn overview_lead(ui: &mut egui::Ui, store: &Store, d: &ResonatorDetail, tint: Color32, min_h: f32) -> f32 {
    let mut h = 0.0;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(min_h);
        let top = ui.cursor().top();
        // Aspas grandes e tênues marcam a abertura; o texto entra recuado ao lado delas.
        let quote_at = ui.cursor().min;
        ui.painter().text(quote_at + vec2(-4.0, -10.0), Align2::LEFT_TOP, "“", FontId::new(64.0, theme::serif()), with_alpha(tint, 0.35));
        ui.horizontal_top(|ui| {
            ui.add_space(34.0);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().min(680.0));
                kicker(ui, "Introdução");
                ui.add_space(S2);
                match &d.intro {
                    Some(intro) => rich_text(ui, intro, 18.0, TEXT, theme::serif()),
                    None => {
                        ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
                    }
                }
            });
        });
        if !d.tags.is_empty() {
            ui.add_space(S5);
            ui.horizontal(|ui| {
                kicker(ui, "Funções em combate");
                ui.label(RichText::new(d.tags.len().to_string()).monospace().size(FS_LABEL).color(FAINT));
            });
            ui.add_space(S2);
            role_tiles(ui, store, d);
        }
        h = ui.cursor().top() - top;
    });
    h
}

/// Funções oficiais em blocos lado a lado (ícone, nome na cor da função, descrição), todos com
/// a mesma altura.
fn role_tiles(ui: &mut egui::Ui, store: &Store, d: &ResonatorDetail) {
    let w = ui.available_width();
    let gap = S2;
    let cols = if w >= 620.0 { d.tags.len().clamp(1, 3) } else if w >= 380.0 { d.tags.len().clamp(1, 2) } else { 1 };
    let hid = ui.make_persistent_id(("role_tile_h", d.id, cols));
    let min_h = ui.ctx().data(|m| m.get_temp::<f32>(hid)).unwrap_or(0.0);
    let mut max_h = 0.0f32;
    let mut rest = &d.tags[..];
    for n in super::balanced(d.tags.len(), cols) {
        let (row, tail) = rest.split_at(n);
        rest = tail;
        let tw = ((w - gap * (n as f32 - 1.0)) / n as f32).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for tag in row {
                let c = tag.color.as_deref().and_then(hex_color).unwrap_or(MUTED);
                let resp = ui
                    .allocate_ui_with_layout(vec2(tw, 0.0), Layout::top_down(Align::Min), |ui| {
                        egui::Frame::new().fill(with_alpha(c, 0.05)).stroke(Stroke::new(1.0, with_alpha(c, 0.20))).corner_radius(R_CONTROL).inner_margin(S3 as i8).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(min_h);
                            let top = ui.cursor().top();
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                ui.painter().circle_filled(rect.center(), 15.0, with_alpha(c, 0.16));
                                if let Some(i) = &tag.icon {
                                    super::paint_icon(ui, &store.asset_uri(i), rect.shrink(6.0), c);
                                }
                                ui.add(egui::Label::new(RichText::new(&tag.name).family(theme::strong()).color(c)).wrap());
                            });
                            ui.add_space(S1);
                            ui.add(egui::Label::new(RichText::new(&tag.description).color(MUTED).size(FS_CONTROL)).wrap());
                            max_h = max_h.max(ui.cursor().top() - top);
                        })
                    })
                    .response;
                super::rich_tip(resp, Some("Função oficial"), &tag.name, &tag.description, None);
            }
        });
        ui.add_space(gap);
    }
    if (max_h - min_h).abs() > 0.5 {
        ui.ctx().data_mut(|m| m.insert_temp(hid, max_h));
        ui.ctx().request_repaint();
    }
}

/// Ficha: elemento e arma com ícone, raridade em estrelas, os fatos da fonte e as vozes em
/// blocos. Devolve a altura natural do conteúdo.
fn overview_sheet(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, d: &ResonatorDetail, tint: Color32, min_h: f32) -> f32 {
    let mut h = 0.0;
    theme::panel_frame().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: S4 as i8, bottom: S4 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(min_h);
        let top = ui.cursor().top();
        kicker(ui, "Ficha");
        ui.add_space(S2);
        let key_w = (ui.available_width() * 0.38).clamp(96.0, 150.0);
        // Linha da ficha: rótulo à esquerda; à direita, ícone opcional + valor.
        let row = |ui: &mut egui::Ui, k: &str, icon: Option<&str>, v: &str, color: Color32| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(vec2(key_w, 22.0), Sense::hover());
                ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, k, FontId::proportional(FS_CONTROL), FAINT);
                if let Some(i) = icon {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    super::paint_icon(ui, &store.asset_uri(i), ir.shrink(2.0), Color32::WHITE);
                }
                // Uma linha de 22, como o rótulo e o ícone: os três ficam no mesmo centro.
                let mut job = egui::text::LayoutJob::simple(v.to_owned(), FontId::proportional(FS_BODY), color, ui.available_width());
                job.sections.iter_mut().for_each(|s| s.format.line_height = Some(22.0));
                // `wrap`: numa linha horizontal o egui não quebra, e uma afiliação longa alargava a coluna.
                ui.add(egui::Label::new(job).wrap());
            });
            ui.add_space(4.0);
        };
        if let Some(e) = element(lib, r.element_id) {
            row(ui, "Elemento", e.icon.as_deref(), loc(&e.name), tint);
        }
        if let Some(w) = weapon(lib, r.weapon_type_id) {
            row(ui, "Arma", w.icon.as_deref(), loc(&w.name), TEXT);
        }
        row(ui, "Raridade", None, &"★".repeat(r.rarity as usize), rarity_color(r.rarity));
        let facts: Vec<_> = d.profile.iter().filter(|f| f.key != "talent_doc" && !f.key.starts_with("cv_")).collect();
        let mut skip = vec![];
        for (i, f) in facts.iter().enumerate() {
            if skip.contains(&i) {
                continue;
            }
            // Fatos seguidos com o mesmo valor (ex.: origem e afiliação) viram uma linha só.
            match facts.get(i + 1).filter(|g| g.value == f.value) {
                Some(g) => {
                    skip.push(i + 1);
                    row(ui, &format!("{} e {}", f.label, g.label.to_lowercase()), None, &f.value, TEXT);
                }
                None => row(ui, &f.label, None, &f.value, TEXT),
            }
        }
        let voices: Vec<_> = d.profile.iter().filter(|f| f.key.starts_with("cv_")).collect();
        if !voices.is_empty() {
            ui.add_space(S3);
            let l = ui.available_rect_before_wrap();
            ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
            ui.add_space(S3);
            kicker(ui, "Vozes");
            ui.add_space(S2);
            // Blocos de voz em duas colunas: idioma como tecla, nome do dublador ao lado.
            let w = ui.available_width();
            let cols = if w >= 300.0 { 2 } else { 1 };
            let bw = ((w - S2 * (cols as f32 - 1.0)) / cols as f32).floor();
            for pair in voices.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = S2;
                    for f in pair {
                        let lang = f.label.trim_start_matches("Voz (").trim_end_matches(')');
                        let (br, resp) = ui.allocate_exact_size(vec2(bw, 36.0), Sense::hover());
                        let p = ui.painter_at(br);
                        p.rect(br, R_CONTROL, CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                        let key = Rect::from_min_size(br.min + vec2(7.0, 8.0), vec2(28.0, 20.0));
                        p.rect(key, 4.0, SHELL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
                        p.text(key.center(), Align2::CENTER_CENTER, lang, FontId::monospace(FS_LABEL - 1.0), SKY);
                        text_elided(&p, pos2(key.right() + 8.0, br.center().y - 8.0), &f.value, FontId::proportional(FS_CONTROL), TEXT, br.right() - key.right() - 16.0);
                        super::rich_tip(resp, Some(f.label.as_str()), &f.value, "Dublagem do Resonator neste idioma.", None);
                    }
                });
                ui.add_space(S2);
            }
        }
        h = ui.cursor().top() - top;
    });
    h
}

fn stats(ui: &mut egui::Ui, store: &Store, page: &mut PageState, d: &ResonatorDetail, tint: Color32) {
    head(ui, "Atributos por nível");
    if d.stats.is_empty() {
        return unavailable(ui, "atributos");
    }
    let max_level = d.stats.iter().filter_map(|s| s.levels.last()).map(|p| p.level).max().unwrap_or(1).max(1);
    let level = page.stat_level.get_or_insert(max_level);
    page.stat_sel = page.stat_sel.min(d.stats.len() - 1);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Os níveis de marco cabem ao lado do controle; no celular vão para a linha de baixo (numa
        // linha só, eles alargavam a página inteira e tudo abaixo passava da tela).
        let one_row = ui.available_width() >= 560.0;
        let marks = |ui: &mut egui::Ui, level: &mut u32| {
            for q in [1, 20, 40, 50, 60, 70, 80, 90].into_iter().filter(|q| *q <= max_level) {
                if tab_btn(ui, &q.to_string(), *level == q).clicked() {
                    *level = q;
                }
            }
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new("Nível").color(MUTED));
            ui.label(theme::title(format!("{level}"), FS_READOUT));
            ui.add_space(S2);
            let room = ui.available_width() - if one_row { 360.0 } else { S2 };
            ui.spacing_mut().slider_width = room.clamp(120.0, 420.0);
            ui.add(egui::Slider::new(level, 1..=max_level).show_value(false));
            if one_row {
                ui.add_space(S2);
                marks(ui, level);
            }
        });
        if !one_row {
            ui.add_space(S1);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(S1);
                marks(ui, level);
            });
        }
        ui.add_space(S3);
        // Leituras: um cartão por atributo (clique escolhe o gráfico). Linhas cheias em qualquer largura.
        let gap = S2;
        let w = ui.available_width();
        let mut i0 = 0;
        for n in super::balanced(d.stats.len(), super::fill_cols(w, 104.0, gap) as usize) {
            let cw = super::fill_width(w, (w - gap * (n as f32 - 1.0)) / n as f32 - 1.0, gap);
            let from = i0;
            i0 += n;
            if from > 0 {
                ui.add_space(gap);
            }
            ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, s) in d.stats.iter().enumerate().skip(from).take(n) {
                let (rect, resp) = ui.allocate_exact_size(vec2(cw, 68.0), Sense::click());
                let sel = page.stat_sel == i;
                let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
                let selt = ui.ctx().animate_bool(resp.id.with("sel"), sel);
                let p = ui.painter();
                p.rect_filled(rect, R_PANEL, mix(BASE, CONTROL, (hov * 0.5).max(selt)));
                p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE, tint, selt)), egui::StrokeKind::Inside);
                if let Some(icon) = &s.icon {
                    super::paint_icon(ui, &store.asset_uri(icon), Rect::from_min_size(rect.min + vec2(S3, S3), Vec2::splat(16.0)), mix(MUTED, STAR, selt));
                }
                p.text(rect.min + vec2(S3 + 22.0, S3 + 8.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(FS_LABEL), MUTED);
                let v = point_at(s, *level).map(stat_text).unwrap_or_else(|| "—".into());
                p.text(pos2(rect.left() + S3, rect.bottom() - S3), Align2::LEFT_BOTTOM, v, FontId::new(FS_READOUT, theme::display()), STAR);
                if resp.clicked() {
                    page.stat_sel = i;
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
            });
        }
        ui.add_space(S3);
        let drawn = ease_in_out_cubic(stage::arrival(ui, "growth", ui.cursor().top() + 60.0, 0.1, 0.9));
        growth_chart(ui, &d.stats[page.stat_sel], level, max_level, tint, drawn);
    });
}

/// Curva de crescimento do atributo escolhido; arrastar sobre o gráfico muda o nível. `drawn` é quanto
/// da curva já foi traçado (0–1, da esquerda para a direita).
pub(super) fn growth_chart(ui: &mut egui::Ui, stat: &Stat, level: &mut u32, max_level: u32, tint: Color32, drawn: f32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, R_PANEL, SHELL);
    let plot = Rect::from_min_max(rect.min + vec2(56.0, S4), rect.max - vec2(S4, 28.0));
    let vmax = stat.levels.iter().map(|p| p.value).fold(0.0_f64, f64::max).max(1e-9) * 1.08;
    let x_of = |lv: f32| plot.left() + (lv - 1.0) / ((max_level as f32 - 1.0).max(1.0)) * plot.width();
    let y_of = |v: f64| plot.bottom() - (v / vmax) as f32 * plot.height();
    for k in 0..=4 {
        let v = vmax * k as f64 / 4.0;
        let y = y_of(v);
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, LINE));
        p.text(pos2(plot.left() - S2, y), Align2::RIGHT_CENTER, fmt_num(v), FontId::monospace(FS_LABEL - 1.0), FAINT);
    }
    for lv in [1, 20, 40, 60, 80, 90].into_iter().filter(|l| *l <= max_level) {
        p.text(pos2(x_of(lv as f32), plot.bottom() + 6.0), Align2::CENTER_TOP, lv.to_string(), FontId::monospace(FS_LABEL - 1.0), FAINT);
    }
    let pts: Vec<Pos2> = stat.levels.iter().map(|sp| pos2(x_of(sp.level as f32), y_of(sp.value))).collect();
    if pts.len() >= 2 {
        let mut mesh = egui::Mesh::default();
        for w in pts.windows(2) {
            let i = mesh.vertices.len() as u32;
            mesh.colored_vertex(w[0], with_alpha(tint, 0.22));
            mesh.colored_vertex(w[1], with_alpha(tint, 0.22));
            mesh.colored_vertex(pos2(w[0].x, plot.bottom()), with_alpha(tint, 0.0));
            mesh.colored_vertex(pos2(w[1].x, plot.bottom()), with_alpha(tint, 0.0));
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 2, i + 3);
        }
        let p = p.with_clip_rect(rect.intersect(Rect::everything_left_of(plot.left() + (plot.width() + 2.0) * drawn)));
        p.add(mesh);
        p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, tint)));
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        let lv = 1.0 + ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0) * (max_level as f32 - 1.0);
        *level = lv.round() as u32;
    }
    let x = x_of(*level as f32);
    // O marcador aparece quando o traço passa por ele.
    if let Some(sp) = point_at(stat, *level).filter(|_| x <= plot.left() + plot.width() * drawn + 0.5) {
        let y = y_of(sp.value);
        p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, LINE_STRONG));
        p.circle_filled(pos2(x, y), 7.0, with_alpha(tint, 0.25));
        p.circle_filled(pos2(x, y), 4.0, STAR);
        let label = format!("{} · Nv. {}  {}", stat.name, level, stat_text(sp));
        let right = x > plot.center().x;
        // Longe do ponto (raio 7) mesmo quando ele está no topo do gráfico.
        let off = 7.0 + S2;
        p.text(pos2(if right { x - off } else { x + off }, plot.top()), if right { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, label, FontId::proportional(FS_LABEL), TEXT);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
}

#[allow(clippy::too_many_arguments)]
fn skills(ui: &mut egui::Ui, store: &Store, page: &mut PageState, d: &ResonatorDetail, tint: Color32, origin: f32, now: f64) {
    page.skill_tops.clear();
    head(ui, "Habilidades");
    if d.skills.is_empty() {
        return unavailable(ui, "habilidades");
    }
    let max = d.skills.iter().flat_map(|s| s.attributes.iter().map(|a| a.values.len())).max().unwrap_or(0);
    if max > 0 {
        let max = max.min(10);
        let lv = page.skill_level.get_or_insert(max);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Nível da habilidade").color(MUTED));
            ui.label(theme::title(format!("{lv}"), FS_PANEL_TITLE));
            // Cabe no que sobra da linha (no celular, 240 fixos alargavam a página toda).
            ui.spacing_mut().slider_width = (ui.available_width() - 64.0).clamp(80.0, 240.0);
            ui.add(egui::Slider::new(lv, 1..=max).show_value(false));
            ui.label(RichText::new(format!("de {max}")).color(FAINT).size(FS_LABEL));
        });
        ui.add_space(S2);
    }
    let lv = page.skill_level.unwrap_or(1);
    // Índice dos termos em negrito: em quais habilidades cada um aparece (só dados da fonte;
    // a Encore não traz glossário, então não há definição a mostrar).
    let terms: Vec<std::collections::BTreeSet<String>> = d
        .skills
        .iter()
        .map(|s| s.description.split("**").skip(1).step_by(2).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect())
        .collect();
    let emph = mix(STAR, tint, 0.6);
    // Links precisos: o pulo vai até a ocorrência do termo na habilidade de destino (não só ao
    // topo dela) e o termo pisca lá. Cliques seguidos percorrem as ocorrências em ordem.
    let mut jump: Option<(usize, String)> = None;
    let mut term_pos: Vec<(usize, String, f32)> = vec![];
    let flash_term = page.flash_term.clone();
    // Posição de cada habilidade na Mesa de farm (só as que sobem de nível).
    let lev = super::farm::levelable(d);
    let has_cost = !d.skill_costs.is_empty();
    let mut cost_click: Option<usize> = None;
    for (i, s) in d.skills.iter().enumerate() {
        let sid = egui::Id::unique(("skill", d.id, i));
        let top = ui.cursor().top();
        page.skill_tops.push(top - origin);
        let mesa_k = lev.iter().position(|x| *x == i).filter(|_| has_cost);
        // Uma a uma, na ordem da leitura.
        stage::arrive(ui, ("skill", i), (i % 3) as f32 * 0.06, 18.0, |ui| collapsible(
            ui,
            sid,
            i == 0,
            |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                icon_disc(ui, store, rect, s.icon.as_deref(), with_alpha(tint, 0.5));
                ui.add_space(S1);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(theme::label(s.kind.as_str()).color(SKY));
                    ui.label(theme::title(&s.name, FS_PANEL_TITLE));
                });
                if !s.attributes.is_empty() {
                    // Sem lugar ao lado do nome, fica só o link (a contagem se vê ao abrir).
                    let roomy = ui.available_width() >= 180.0;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // "Custo" leva à linha desta habilidade na Mesa de farm.
                        if let Some(k) = mesa_k {
                            if super::action_tip(link(ui, "custo"), "Ver quanto falta para subir esta habilidade na Mesa de farm", None).clicked() {
                                cost_click = Some(k);
                            }
                            if roomy {
                                ui.label(RichText::new("·").color(FAINT).size(FS_LABEL));
                            }
                        }
                        if roomy {
                            ui.label(RichText::new(plural(s.attributes.len(), "multiplicador", "multiplicadores")).color(FAINT).size(FS_LABEL));
                        }
                    });
                }
            },
            |ui| {
                rich_text_terms(ui, sid, &s.description, FS_BODY, TEXT, emph, |ui, term, resp| {
                    let others: Vec<usize> = terms.iter().enumerate().filter(|(j, set)| *j != i && set.contains(term)).map(|(j, _)| j).collect();
                    let hov = resp.hovered();
                    let r = resp.rect;
                    term_pos.push((i, term.to_string(), r.top() - origin));
                    // Chegada por link: o termo pisca na cor do elemento.
                    if let Some((_, _, t0)) = flash_term.as_ref().filter(|(fj, ft, _)| *fj == i && ft == term) {
                        let k = ((now - t0) / 1.4) as f32;
                        if k < 1.0 {
                            let a = if k < 0.15 { k / 0.15 } else { (1.0 - k) / 0.85 };
                            let hr = r.shrink2(vec2(-3.0, r.height() * 0.12));
                            ui.painter().rect(hr, 4.0, with_alpha(tint, 0.20 * a), Stroke::new(1.0, with_alpha(tint, 0.8 * a)), egui::StrokeKind::Outside);
                            ui.ctx().request_repaint();
                        }
                    }
                    // Sublinhado colado no texto (não no pé da linha alta), sólido só nos que levam a algum lugar.
                    let uy = r.center().y + FS_BODY * 0.62;
                    let ua = if others.is_empty() { 0.18 } else if hov { 0.95 } else { 0.45 };
                    ui.painter().line_segment([pos2(r.left(), uy), pos2(r.right(), uy)], Stroke::new(if hov { 1.5 } else { 1.0 }, with_alpha(tint, ua)));
                    if hov && !others.is_empty() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    // Próxima ocorrência depois desta habilidade (volta ao começo no fim).
                    let next = others.iter().find(|j| **j > i).or(others.first()).copied();
                    if resp.clicked() {
                        if let Some(j) = next {
                            jump = Some((j, term.to_string()));
                        }
                    }
                    resp.on_hover_ui(|ui| {
                        super::tip_title(ui, term, Some(&s.kind));
                        if others.is_empty() {
                            super::tip_body(ui, "Aparece só nesta habilidade.");
                            return;
                        }
                        super::tip_section(ui, &format!("Também em {}", plural(others.len(), "habilidade", "habilidades")));
                        for j in &others {
                            let o = &d.skills[*j];
                            if super::tip_link(ui, &o.kind, &o.name, Some(*j) == next) {
                                jump = Some((*j, term.to_string()));
                            }
                        }
                        super::tip_hint(ui, "Clique no termo: vai direto até ele na próxima habilidade");
                    });
                });
                if !s.attributes.is_empty() {
                    ui.add_space(S3);
                    egui::Frame::new().fill(SHELL).corner_radius(R_PANEL).inner_margin(egui::Margin::symmetric(S3 as i8, S2 as i8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (k, a) in s.attributes.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                            if k % 2 == 1 {
                                ui.painter().rect_filled(rect, R_CONTROL, with_alpha(STAR, 0.02));
                            }
                            if resp.hovered() {
                                ui.painter().rect_filled(rect, R_CONTROL, with_alpha(SKY, 0.06));
                            }
                            ui.painter().text(rect.left_center() + vec2(S2, 0.0), Align2::LEFT_CENTER, &a.name, FontId::proportional(FS_CONTROL), MUTED);
                            let v = a.values.get(lv.saturating_sub(1)).or(a.values.last()).map_or("—".into(), |v| super::multiplier(v));
                            ui.painter().text(rect.right_center() - vec2(S2, 0.0), Align2::RIGHT_CENTER, v, FontId::monospace(FS_CONTROL), STAR);
                        }
                    });
                }
            },
        ));
        // Borda pisca na cor do elemento ao chegar por uma palavra-chave.
        if let Some((_, t0)) = page.flash.filter(|(fi, _)| *fi == i) {
            let k = ((now - t0) / 0.6) as f32;
            if k < 1.0 {
                let card = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.min_rect().bottom());
                let a = if k < 0.25 { k / 0.25 } else { (1.0 - k) / 0.75 };
                ui.painter().rect_stroke(card, R_PANEL, Stroke::new(1.5, with_alpha(tint, a)), egui::StrokeKind::Inside);
                ui.ctx().request_repaint();
            } else {
                page.flash = None;
            }
        }
        ui.add_space(S2);
    }
    if let Some(k) = cost_click {
        page.mesa.focus = Some((k, now));
        // Sem a coluna fixa, a mesa está em Materiais: rola até lá.
        if !page.rail {
            page.jump(Sec::Materials, now);
        }
        ui.ctx().request_repaint();
    }
    page.term_pos = term_pos;
    // O termo fica a ~1/4 da tela abaixo do cabeçalho fixo, com a frase em volta visível.
    let lead = page.header() + 110.0;
    let at = |page: &PageState, j: usize, term: &str| page.term_pos.iter().find(|(k, t, _)| *k == j && t == term).map(|p| p.2);
    if let Some((j, term)) = jump {
        let sid = egui::Id::unique(("skill", d.id, j));
        let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), sid, j == 0);
        st.set_open(true);
        st.store(ui.ctx());
        match at(page, j, &term) {
            Some(y) => page.scroll_to(y - lead, now),
            None => {
                // Habilidade fechada: vai ao topo dela e refina quando o termo for desenhado.
                if let Some(y) = page.skill_tops.get(j).copied() {
                    page.scroll_to(y - page.header() - S2, now);
                }
                page.seek = Some((j, term.clone()));
            }
        }
        page.flash = Some((j, now));
        page.flash_term = Some((j, term, now));
        ui.ctx().request_repaint();
    } else if let Some((j, term)) = page.seek.clone() {
        if let Some(y) = at(page, j, &term) {
            page.seek = None;
            page.scroll_to(y - lead, now);
            if let Some(f) = page.flash_term.as_mut() {
                f.2 = now;
            }
            ui.ctx().request_repaint();
        }
    }
    if !d.stat_nodes.is_empty() {
        ui.add_space(S3);
        kicker(ui, "Nós de atributo do circuito");
        ui.add_space(S1);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            // 268 cabe "Bônus de Dano Pneumático" inteiro; as colunas enchem a linha.
            let w = ui.available_width();
            let nw = if w < 2.0 * 230.0 { w } else { super::fill_width(w, 268.0, S2) };
            for n in &d.stat_nodes {
                let (rect, resp) = ui.allocate_exact_size(vec2(nw, 52.0), Sense::hover());
                let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
                ui.painter().rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
                ui.painter().rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                icon_disc(ui, store, Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(32.0)), n.icon.as_deref(), LINE_STRONG);
                ui.painter().text(pos2(rect.left() + 50.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &n.title, FontId::new(FS_CONTROL, theme::strong()), STAR);
                let desc = super::prose(&n.description.replace("**", ""));
                text_elided(&ui.painter_at(rect), pos2(rect.left() + 50.0, rect.center().y + 1.0), &desc, FontId::proportional(FS_LABEL), MUTED, nw - 50.0 - S2);
                super::rich_tip(resp, Some("Nó de atributo"), &n.title, &n.description, None);
            }
        });
    }
}

fn chain(ui: &mut egui::Ui, store: &Store, page: &mut PageState, d: &ResonatorDetail, tint: Color32) {
    head(ui, "Cadeia de Ressonância");
    if d.chain.is_empty() {
        return unavailable(ui, "cadeia de ressonância");
    }
    page.chain_sel = page.chain_sel.min(d.chain.len() - 1);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
        let p = ui.painter_at(rect);
        // Constelação: estrelas de fundo determinísticas
        for k in 0..36u32 {
            let fx = ((k * 7919) % 1000) as f32 / 1000.0;
            let fy = ((k * 104_729) % 1000) as f32 / 1000.0;
            p.circle_filled(pos2(rect.left() + fx * rect.width(), rect.top() + fy * rect.height()), if k % 5 == 0 { 1.2 } else { 0.7 }, with_alpha(STAR, 0.18));
        }
        let n = d.chain.len();
        let step = rect.width() / n as f32;
        let centers: Vec<Pos2> = (0..n).map(|i| pos2(rect.left() + step * (i as f32 + 0.5), rect.center().y - 10.0 + if i % 2 == 0 { -8.0 } else { 8.0 })).collect();
        // Ao aparecer, a linha corre da S1 à última e cada nó acende quando ela chega nele.
        let run = stage::arrival(ui, "chain", rect.top() + 40.0, 0.1, 0.26 * n as f32) * n as f32;
        let upto = |to: f32| {
            let full = (to.max(0.0).floor() as usize).min(n - 1);
            let mut line = centers[..=full].to_vec();
            if full + 1 < n {
                line.push(centers[full].lerp(centers[full + 1], to.max(0.0) - full as f32));
            }
            line
        };
        p.add(egui::Shape::line(upto(run), Stroke::new(1.0, LINE_STRONG)));
        let prog = ui.ctx().animate_value_with_time(ui.scope_id().with(("chain_prog", d.id)), page.chain_sel as f32, 0.25);
        p.add(egui::Shape::line(upto(prog.min(run)), Stroke::new(2.0, tint)));
        for (i, c) in d.chain.iter().enumerate() {
            let born = crate::motion::ease_out((run - i as f32 + 0.35).clamp(0.0, 1.0));
            let mut p = p.clone();
            p.multiply_opacity(born);
            let cr = Rect::from_center_size(centers[i], Vec2::splat(52.0));
            let resp = ui.interact(cr, ui.scope_id().with(("chain", d.id, i)), Sense::click());
            let hov = ui.ctx().animate_bool(resp.id, resp.hovered());
            let on = i <= page.chain_sel;
            let sel = ui.ctx().animate_bool(resp.id.with("sel"), i == page.chain_sel);
            if sel > 0.0 {
                p.circle_filled(cr.center(), 26.0 + 10.0 * sel, with_alpha(tint, 0.12 * sel));
            }
            p.circle_filled(cr.center(), 26.0, if on { mix(CONTROL, ACTIVE, 0.5) } else { PANEL });
            if let Some(icon) = &c.icon {
                super::paint_icon(ui, &store.asset_uri(icon), cr.shrink(9.0), with_alpha(Color32::WHITE, if on { born } else { 0.45 * born }));
            }
            p.circle_stroke(cr.center(), 26.0, Stroke::new(1.0 + sel, mix(mix(if on { with_alpha(tint, 0.6) } else { LINE_STRONG }, STAR, hov * 0.4), tint, sel)));
            p.text(pos2(cr.center().x, cr.bottom() + S2), Align2::CENTER_TOP, format!("S{}", c.index), FontId::monospace(FS_LABEL), if i == page.chain_sel { STAR } else { FAINT });
            if resp.clicked() {
                page.chain_sel = i;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            super::rich_tip(resp, Some(&format!("Sequência {}", c.index)), &c.name, "", Some("Clique para ver o efeito."));
        }
        ui.add_space(S2);
        let c = &d.chain[page.chain_sel];
        ui.separator();
        ui.add_space(S2);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("S{}", c.index)).monospace().color(tint));
            // A fonte quebra alguns nomes em duas linhas; aqui há lugar para uma.
            ui.label(theme::title(c.name.split_whitespace().collect::<Vec<_>>().join(" "), FS_PANEL_TITLE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sel = page.chain_sel;
                if icon_btn(ui, theme::icon::CHEVRON_RIGHT, "Próximo nó", None, sel + 1 < d.chain.len()).clicked() {
                    page.chain_sel += 1;
                }
                if icon_btn(ui, theme::icon::CHEVRON_LEFT, "Nó anterior", None, sel > 0).clicked() {
                    page.chain_sel -= 1;
                }
            });
        });
        ui.add_space(S1);
        rich_text(ui, &d.chain[page.chain_sel].description, FS_BODY, TEXT, egui::FontFamily::Proportional);
    });
}

fn profile(ui: &mut egui::Ui, cx: &mut Ctx, page: &mut PageState, d: &ResonatorDetail, origin: f32, now: f64) {
    let store = cx.store;
    head(ui, "Perfil e história");
    let doc = d.profile.iter().find(|f| f.key == "talent_doc");
    if doc.is_none() && d.stories.is_empty() && d.voice_lines.is_empty() && d.keepsakes.is_empty() && d.special_dish.is_none() {
        return unavailable(ui, "perfil e histórias");
    }
    // --- Linha 1: avaliação (laudo) + prato especial, mesma altura ---
    let wide = ui.available_width() >= 900.0;
    let hid = ui.make_persistent_id(("profile_row_h", d.id));
    let min_h = ui.ctx().data(|m| m.get_temp::<f32>(hid)).unwrap_or(0.0);
    let mut max_h = 0.0f32;
    let doc_panel = |ui: &mut egui::Ui, f: &tethys_sync::model::Fact, min_h: f32| -> f32 {
        let mut h = 0.0;
        theme::panel_frame().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S4 as i8, bottom: S4 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(min_h);
            let top = ui.cursor().top();
            ui.horizontal(|ui| {
                kicker(ui, &f.label);
                ui.label(RichText::new("· laudo do Tethys").size(FS_LABEL).color(FAINT));
            });
            ui.add_space(S2);
            // Parágrafos com respiro; medida de leitura limitada.
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width().min(760.0));
                for (i, para) in f.value.split("\n").map(str::trim).filter(|s| !s.is_empty()).enumerate() {
                    if i > 0 {
                        ui.add_space(S2);
                    }
                    rich_text(ui, para, FS_BODY + 1.0, TEXT, theme::serif());
                }
            });
            h = ui.cursor().top() - top;
        });
        h
    };
    let dish_panel = |ui: &mut egui::Ui, dish: &tethys_sync::model::Dish, min_h: f32| -> f32 {
        let mut h = 0.0;
        theme::panel_frame().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: S4 as i8, bottom: S4 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(min_h);
            let top = ui.cursor().top();
            // O prato é o protagonista: ícone grande num disco, nome embaixo. Sem
            // imagem no banco, nada de disco oco: o nome abre o painel.
            let art = dish.icon.as_ref().map(|i| store.asset_uri(i)).filter(|u| u != crate::assets::MISSING);
            if let Some(uri) = &art {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 112.0), Sense::hover());
                let c = r.center();
                ui.painter().circle_filled(c, 52.0, SHELL);
                ui.painter().circle_stroke(c, 52.0, Stroke::new(1.0, LINE_STRONG));
                super::paint_object(ui, uri, Rect::from_center_size(c, Vec2::splat(84.0)), Color32::WHITE);
                ui.add_space(S2);
            }
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Prato especial").size(FS_LABEL).color(MUTED));
                ui.label(theme::title(&dish.name, FS_PANEL_TITLE));
            });
            ui.add_space(S2);
            rich_text(ui, &dish.description, FS_CONTROL, MUTED, theme::serif());
            h = ui.cursor().top() - top;
        });
        h
    };
    match (doc, &d.special_dish) {
        (Some(f), Some(dish)) if wide => {
            let (mut h1, mut h2) = (0.0f32, 0.0f32);
            two_cols(ui, 0.64, |ui| h1 = doc_panel(ui, f, min_h), |ui| h2 = dish_panel(ui, dish, min_h));
            max_h = h1.max(h2);
        }
        _ => {
            if let Some(f) = doc {
                doc_panel(ui, f, 0.0);
                ui.add_space(S3);
            }
            if let Some(dish) = &d.special_dish {
                dish_panel(ui, dish, 0.0);
            }
        }
    }
    if wide && (max_h - min_h).abs() > 0.5 {
        ui.ctx().data_mut(|m| m.insert_temp(hid, max_h));
        ui.ctx().request_repaint();
    }

    // --- Linha 2: leitor unificado (Histórias, Lembranças e capítulos de Falas) ---
    if !d.stories.is_empty() || !d.keepsakes.is_empty() || !d.voice_lines.is_empty() {
        ui.add_space(S4);
        story_reader(ui, page, d, origin, now);
    }
    heard(ui, cx, page, d.id, now);
}

/// O que os outros dizem da pessoa: uma fala por vez, e a porta para todas no Arquivo.
fn heard(ui: &mut egui::Ui, cx: &mut Ctx, page: &mut PageState, id: u32, now: f64) {
    let store = cx.store;
    let Some(r) = store.library.as_ref().and_then(|l| l.resonator(id)) else { return };
    let name = crate::archive::base_name(loc(&r.name));
    let Some(all) = store.archive() else {
        // O índice se monta aos poucos, só quando alguém chega até aqui.
        store.warm_archive(std::time::Duration::from_millis(4));
        ui.ctx().request_repaint();
        return;
    };
    let Some(s) = all.find(&crate::route::slug(name)).map(|i| &all.subjects[i]).filter(|s| s.theme == crate::archive::Theme::Person) else { return };
    // Uma voz por pessoa: a fala que é sobre ela, se houver. Quem é ela mesma, em outra variante, fica de fora.
    let mut who: Vec<usize> = vec![];
    for (i, v) in s.voices.iter().enumerate() {
        if all.person(v.who).is_none_or(|p| p.name == name) {
            continue;
        }
        match who.iter_mut().find(|k| s.voices[**k].who == v.who) {
            Some(k) if s.voices[*k].about.is_none() && v.about.as_deref() == Some(name) => *k = i,
            Some(_) => {}
            None => who.push(i),
        }
    }
    let Some(at) = who.get(page.heard.0.min(who.len().saturating_sub(1))).copied() else { return };
    ui.add_space(S4);
    theme::panel_frame().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S4 as i8, bottom: S4 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::title(format!("O que dizem de {name}"), FS_PANEL_TITLE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let l = link(ui, &format!("Ouvir no Arquivo {}", theme::icon::ARROW_RIGHT));
                if action_tip(l, &format!("{} sobre {name}", plural(s.voices.len(), "trecho", "trechos")), None).clicked() {
                    cx.actions.push(Action::Hear { key: s.key.clone(), voice: at });
                }
            });
        });
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            for (k, i) in who.iter().enumerate() {
                let v = &s.voices[*i];
                let person = store.library.as_ref().and_then(|l| l.resonator(v.who));
                let (ar, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                let label = all.person(v.who).map_or("", |p| p.name.as_str());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *i == at, label));
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), *i == at, crate::motion::QUICK);
                let seen = ui.opacity();
                ui.set_opacity(seen * (0.55 + 0.45 * on.max(hov)));
                super::avatar(ui, store, ar.shrink(2.0), person.and_then(|p| p.icon.as_deref()), mix(LINE_STRONG, STAR, on));
                ui.set_opacity(seen);
                crate::motion::focus_ring(ui, &resp, ar, 22);
                if action_tip(resp, label, None).clicked() {
                    page.heard = (k, now);
                }
            }
        });
        ui.add_space(S3);
        let v = &s.voices[at];
        let born = crate::motion::ease_out(crate::motion::progress(ui.ctx(), page.heard.1, crate::motion::SETTLE));
        crate::motion::with_opacity(ui, born, |ui| {
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width().min(760.0));
                rich_text(ui, &v.text, FS_BODY + 1.0, TEXT, theme::serif());
            });
            ui.add_space(S2);
            let who = all.person(v.who).map_or("", |p| p.name.as_str());
            ui.label(RichText::new(format!("{who}  ·  {}, {}", v.title, v.source.title().to_lowercase())).size(FS_LABEL).color(MUTED));
        });
    });
}

/// Tempo de leitura estimado (≈ 1.000 caracteres por minuto em português), nunca menos de 1.
fn read_min(text: &str) -> usize {
    (text.chars().count() as f32 / 1000.0).ceil().max(1.0) as usize
}

/// Texto rico com entrelinha ajustável (usado nas falas para manter leitura densa sem esticar).
fn rich_compact(ui: &mut egui::Ui, text: &str, size: f32, color: Color32, family: egui::FontFamily, lh: f32) {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    for (i, part) in super::prose(text).split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let emph = i % 2 == 1;
        let fmt = TextFormat {
            font_id: FontId::new(size, if emph { super::emph_family(&family) } else { family.clone() }),
            color: if emph { STAR } else { color },
            line_height: Some(size * lh),
            ..Default::default()
        };
        job.append(part, 0.0, fmt);
    }
    job.wrap.max_width = ui.available_width();
    ui.label(job);
}

/// Leitor unificado e contido na altura da janela: índice lateral à esquerda (ou barra compacta de
/// categorias + fichas abaixo de 760 px) e painel de leitura à direita com cabeçalho/filtro fixos,
/// miolo rolável em 1/2/3 colunas responsivas e rodapé de navegação fixo.
fn story_reader(ui: &mut egui::Ui, page_state: &mut PageState, d: &ResonatorDetail, origin: f32, now: f64) {
    let reader_top = ui.cursor().top() - origin;
    let all = reader_entries(d);
    if all.is_empty() {
        return;
    }
    let avail_w = ui.available_width();
    let reader_wide = avail_w >= 760.0;
    let viewport_h = ui.ctx().content_rect().height();
    let panel_h = reader_height(viewport_h, page_state.header(), reader_wide);

    let sid = ui.make_persistent_id(("story_sel", d.id));
    let mut sel = ui.ctx().data(|m| m.get_temp::<usize>(sid)).unwrap_or(0).min(all.len() - 1);
    let qid = ui.make_persistent_id(("voice_filter", d.id));
    let mut query = ui.ctx().data(|m| m.get_temp::<String>(qid)).unwrap_or_default();
    let rst_id = ui.make_persistent_id(("story_body_rst", d.id));
    let reset_body = ui.ctx().data_mut(|m| {
        let v = m.get_temp::<bool>(rst_id).unwrap_or(false);
        if v {
            m.insert_temp(rst_id, false);
        }
        v
    });
    let mut pick: Option<usize> = None;
    let mut filter_changed = false;
    if let Some((source, title, since)) = &mut page_state.want_text {
        if since.is_none() {
            (sel, query) = find_text(&all, *source, title).unwrap_or((sel, String::new()));
            ui.ctx().data_mut(|m| {
                m.insert_temp(sid, sel);
                m.insert_temp(qid, query.clone());
            });
            filter_changed = true;
        }
        // As seções de cima ainda se medem nos primeiros quadros: o alvo é corrigido até a página parar.
        let since = *since.get_or_insert(now);
        page_state.want_top = false;
        if page_state.max_scroll > 0.0 {
            let to = reader_top - page_state.header() - S3;
            if page_state.anim.is_none_or(|a| (a.1 - to.clamp(0.0, page_state.max_scroll)).abs() > 1.0) {
                page_state.scroll_to(to, now);
            }
        }
        if now - since > 0.8 {
            page_state.want_text = None;
        }
        ui.ctx().request_repaint();
    }

    let toc_row = |ui: &mut egui::Ui, k: usize, sel: usize, pick: &mut Option<usize>| {
        let on = k == sel;
        let (kind_label, idx, title, sub, story_style) = match &all[k] {
            ReaderEntry::Single { section, index, entry, .. } => {
                let is_story = *section == "História";
                let sub = if is_story {
                    format!("~{} min de leitura", read_min(&entry.content))
                } else {
                    entry.content.replace("**", "").replace('\n', " ")
                };
                (*section, *index, entry.title.as_str(), sub, is_story)
            }
            ReaderEntry::Voices { index, title, subtitle, .. } => ("Falas", *index, *title, subtitle.clone(), false),
        };
        let h = if story_style { 42.0 } else { 50.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter();
        p.rect(r, R_CONTROL, if on { CONTROL } else { with_alpha(CONTROL, 0.5 * hov) }, Stroke::new(1.0, if on { LINE_STRONG } else { Color32::TRANSPARENT }), egui::StrokeKind::Inside);
        if on {
            p.rect_filled(Rect::from_min_size(pos2(r.left() + 1.0, r.top() + 9.0), vec2(2.0, r.height() - 18.0)), 1.0, STAR);
        }
        p.text(pos2(r.left() + 12.0, r.top() + 14.0), Align2::LEFT_CENTER, format!("{:02}", idx + 1), FontId::monospace(FS_LABEL), if on { STAR } else { FAINT });
        let tp = ui.painter_at(r.shrink(2.0));
        let x = r.left() + 38.0;
        let room = (r.right() - x - 6.0).max(20.0);
        let title_rect = text_elided(&tp, pos2(x, r.top() + 5.0), title, FontId::new(FS_CONTROL, theme::strong()), if on { STAR } else { mix(TEXT, STAR, hov) }, room);
        let sub_elided = if story_style {
            tp.text(pos2(x, r.top() + 29.0), Align2::LEFT_CENTER, &sub, FontId::proportional(FS_LABEL - 1.0), FAINT);
            false
        } else {
            let sr = text_elided(&tp, pos2(x, r.top() + 25.0), &sub, FontId::proportional(FS_LABEL - 0.5), MUTED, room);
            sr.width() + 4.0 >= room
        };
        if resp.hovered() && !on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let clicked = resp.clicked();
        if title_rect.width() + 4.0 >= room || (kind_label == "Falas" && sub_elided) {
            super::rich_tip(resp, Some(kind_label), title, &sub, None);
        }
        if clicked {
            *pick = Some(k);
        }
    };

    let toc_sidebar = |ui: &mut egui::Ui, sel: usize, pick: &mut Option<usize>| {
        let inner_h = (panel_h - 16.0).max(200.0);
        theme::panel_frame().inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);
            egui::ScrollArea::vertical()
                .id_salt(("reader_toc", d.id))
                .max_height(inner_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut last = "";
                    for (k, item) in all.iter().enumerate() {
                        let kind = item.section_key();
                        if kind != last {
                            if !last.is_empty() {
                                ui.add_space(6.0);
                            }
                            let (heading, extra) = match kind {
                                "História" => {
                                    let total: usize = d.stories.iter().map(|e| read_min(&e.content)).sum();
                                    ("Histórias", format!("{} · ~{total} min", d.stories.len()))
                                }
                                "Lembrança" => ("Lembranças", d.keepsakes.len().to_string()),
                                _ => ("Falas", d.voice_lines.len().to_string()),
                            };
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                ui.label(theme::label(heading));
                                ui.label(RichText::new(extra).size(FS_LABEL).color(FAINT));
                            });
                            ui.add_space(3.0);
                            last = kind;
                        }
                        toc_row(ui, k, sel, pick);
                    }
                });
        });
    };

    let toc_compact_bar = |ui: &mut egui::Ui, sel: usize, pick: &mut Option<usize>| {
        let active_sec = all[sel].section_key();
        theme::panel_frame().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (sec_key, label, count) in [
                    ("História", "Histórias", d.stories.len()),
                    ("Lembrança", "Lembranças", d.keepsakes.len()),
                    ("Falas", "Falas", d.voice_lines.len()),
                ] {
                    if count == 0 {
                        continue;
                    }
                    let on = active_sec == sec_key;
                    if tab_btn(ui, &format!("{label} {count}"), on).clicked() && !on {
                        if let Some(first) = all.iter().position(|x| x.section_key() == sec_key) {
                            *pick = Some(first);
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_btn(ui, theme::icon::CHEVRON_RIGHT, "Próxima", None, sel + 1 < all.len()).clicked() {
                        *pick = Some(sel + 1);
                    }
                    if icon_btn(ui, theme::icon::CHEVRON_LEFT, "Anterior", None, sel > 0).clicked() {
                        *pick = Some(sel - 1);
                    }
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::horizontal()
                .id_salt(("reader_chips", d.id, active_sec))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (k, item) in all.iter().enumerate().filter(|(_, it)| it.section_key() == active_sec) {
                            let on = k == sel;
                            let idx = match item {
                                ReaderEntry::Single { index, .. } | ReaderEntry::Voices { index, .. } => *index + 1,
                            };
                            if tab_btn(ui, &format!("{idx:02}  {}", item.nav_title()), on).clicked() {
                                *pick = Some(k);
                            }
                        }
                    });
                });
        });
    };

    let page = |ui: &mut egui::Ui, sel: usize, query: &mut String, pick: &mut Option<usize>, filter_changed: &mut bool| {
        // Margem vertical total = 20 + 14 = 34.0.
        let inner_h = (panel_h - 34.0).max(220.0);
        let pad_x = if ui.available_width() >= 520.0 { 24 } else { 16 };
        theme::panel_frame().inner_margin(egui::Margin { left: pad_x, right: pad_x, top: 20, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_max_width(ui.available_width());
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);
            let top_y = ui.cursor().top();

            // --- 1. Cabeçalho fixo (título + filtro quando em Falas) ---
            match &all[sel] {
                ReaderEntry::Single { section, index, total, entry } => {
                    ui.horizontal(|ui| {
                        ui.label(theme::label(format!("{section} {} de {total}", index + 1)));
                        ui.label(RichText::new(format!("· ~{} min", read_min(&entry.content))).size(FS_LABEL).color(FAINT));
                    });
                    ui.add_space(2.0);
                    ui.label(RichText::new(&entry.title).size(22.0).family(theme::serif()).color(STAR));
                }
                ReaderEntry::Voices { chapter, index, total, title, entries, .. } => {
                    let filtered_n = filter_voices(entries, query).len();
                    let has_q = !query.trim().is_empty();
                    let count_meta = if has_q {
                        format!("· {filtered_n} de {}", plural(entries.len(), "fala", "falas"))
                    } else if *chapter == VoiceChapter::Profile {
                        let chars: usize = entries.iter().map(|v| v.content.chars().count()).sum();
                        let mins = ((chars as f32) / 1000.0).ceil().max(1.0) as usize;
                        format!("· {} · ~{mins} min", plural(entries.len(), "fala", "falas"))
                    } else {
                        format!("· {}", plural(entries.len(), "fala", "falas"))
                    };
                    let header_wide = ui.available_width() >= 480.0;
                    let filter_w = (ui.available_width() * 0.30).clamp(150.0, 210.0);
                    if header_wide {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(theme::label(format!("Falas {} de {total}", index + 1)));
                                    ui.label(RichText::new(&count_meta).size(FS_LABEL).color(FAINT));
                                });
                                ui.add_space(2.0);
                                ui.label(RichText::new(*title).size(22.0).family(theme::serif()).color(STAR));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let before = query.clone();
                                search_field(ui, query, "Filtrar falas", filter_w);
                                *filter_changed |= *query != before;
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(theme::label(format!("Falas {} de {total}", index + 1)));
                            ui.label(RichText::new(&count_meta).size(FS_LABEL).color(FAINT));
                        });
                        ui.add_space(2.0);
                        ui.label(RichText::new(*title).size(20.0).family(theme::serif()).color(STAR));
                        ui.add_space(6.0);
                        let before = query.clone();
                        search_field(ui, query, "Filtrar falas", f32::INFINITY);
                        *filter_changed |= *query != before;
                    }
                }
            }
            ui.add_space(S2 + 2.0);
            let hl = ui.available_rect_before_wrap();
            ui.painter().hline(hl.x_range(), hl.top(), Stroke::new(1.0, with_alpha(LINE, 0.75)));
            ui.add_space(S2 + 2.0);

            // --- 2. Miolo rolável (altura exata restante acima do rodapé fixo) ---
            let used_top = ui.cursor().top() - top_y;
            // Rodapé: intervalo depois do miolo, dois respiros em volta do fio e a linha de links.
            // Altura exata: o painel precisa fechar na mesma linha do índice ao lado.
            const NAV_H: f32 = 28.0;
            let footer_h = ui.spacing().item_spacing.y + 2.0 * S2 + NAV_H;
            let body_h = (inner_h - used_top - footer_h).max(100.0);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), body_h), Layout::top_down(Align::Min), |ui| {
                ui.set_height(body_h);
                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(("reader_body", d.id, sel))
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded);
                if reset_body || *filter_changed {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, |ui| {
                    let body_w = (ui.available_width() - 6.0).max(120.0);
                    ui.set_width(body_w);
                    match &all[sel] {
                        ReaderEntry::Single { entry, .. } => {
                            ui.scope(|ui| {
                                ui.set_max_width(body_w.min(720.0));
                                for (j, para) in entry.content.split('\n').map(str::trim).filter(|s| !s.is_empty()).enumerate() {
                                    if j > 0 {
                                        ui.add_space(S2 + 2.0);
                                    }
                                    rich_text(ui, para, FS_BODY + 0.5, TEXT, theme::serif());
                                }
                            });
                        }
                        ReaderEntry::Voices { chapter, entries, .. } => {
                            let filtered = filter_voices(entries, query);
                            if filtered.is_empty() {
                                let other = all.iter().enumerate().find_map(|(ok, item)| match item {
                                    ReaderEntry::Voices { title: otitle, entries: oentries, .. } if ok != sel => {
                                        let n = filter_voices(oentries, query).len();
                                        (n > 0).then_some((ok, *otitle, n))
                                    }
                                    _ => None,
                                });
                                egui::Frame::new()
                                    .fill(with_alpha(CONTROL, 0.45))
                                    .stroke(Stroke::new(1.0, LINE))
                                    .corner_radius(R_CONTROL)
                                    .inner_margin(egui::Margin::symmetric(S4 as i8, S3 as i8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(RichText::new(format!("Nenhuma fala corresponde a “{}” neste capítulo.", query.trim())).color(MUTED));
                                        ui.add_space(S2);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = S3;
                                            if let Some((ok, otitle, n)) = other {
                                                let lbl = format!("Ver {n} em {otitle}");
                                                if link(ui, &format!("{lbl} {}", theme::icon::ARROW_RIGHT)).clicked() {
                                                    *pick = Some(ok);
                                                }
                                            }
                                            if link(ui, &with_icon(theme::icon::X, "Limpar filtro")).clicked() {
                                                query.clear();
                                                *filter_changed = true;
                                            }
                                        });
                                    });
                            } else if *chapter == VoiceChapter::Profile {
                                let draw_col = |ui: &mut egui::Ui, part: &[&tethys_sync::model::TextEntry]| {
                                    for (i, v) in part.iter().enumerate() {
                                        if i > 0 {
                                            ui.add_space(S2);
                                            let l = ui.available_rect_before_wrap();
                                            ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, with_alpha(LINE, 0.55)));
                                            ui.add_space(S2);
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(RichText::new(&v.title).size(FS_CONTROL).color(STAR).family(theme::strong()));
                                            if let Some(h) = v.hint.as_deref() {
                                                ui.label(RichText::new(format!("· {h}")).size(FS_LABEL - 1.0).color(FAINT));
                                            }
                                        });
                                        ui.add_space(2.0);
                                        rich_compact(ui, &v.content, FS_CONTROL + 0.5, TEXT, theme::serif(), 1.45);
                                    }
                                };
                                let cols = voice_cols(VoiceChapter::Profile, body_w, filtered.len());
                                let ranges = split_columns(&filtered, cols, |v| v.title.len() + v.content.len() + 72);
                                if ranges.len() <= 1 {
                                    draw_col(ui, &filtered);
                                } else {
                                    let n_cols = ranges.len();
                                    let gap = S4;
                                    let cw = ((body_w - gap * (n_cols as f32 - 1.0)) / n_cols as f32).floor().max(140.0);
                                    let row = ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for (ci, rg) in ranges.iter().enumerate() {
                                            let w_col = if ci + 1 == n_cols {
                                                (body_w - (cw + gap) * (n_cols as f32 - 1.0)).max(120.0)
                                            } else {
                                                cw
                                            };
                                            ui.allocate_ui_with_layout(vec2(w_col, 0.0), Layout::top_down(Align::Min), |ui| {
                                                ui.set_width(w_col);
                                                draw_col(ui, &filtered[rg.clone()]);
                                            });
                                        }
                                    });
                                    let rr = row.response.rect;
                                    for ci in 1..n_cols {
                                        let x = rr.left() + cw * ci as f32 + gap * (ci as f32 - 0.5);
                                        ui.painter().vline(x, rr.y_range(), Stroke::new(1.0, LINE));
                                    }
                                }
                            } else {
                                let draw_combat = |ui: &mut egui::Ui, part: &[&tethys_sync::model::TextEntry]| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    for (i, v) in part.iter().enumerate() {
                                        egui::Frame::new()
                                            .fill(if i % 2 == 0 { with_alpha(CONTROL, 0.55) } else { Color32::TRANSPARENT })
                                            .corner_radius(R_CONTROL)
                                            .inner_margin(egui::Margin::symmetric(10, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.label(RichText::new(&v.title).size(FS_LABEL - 0.5).color(MUTED).family(theme::strong()));
                                                    if let Some(h) = v.hint.as_deref() {
                                                        ui.label(RichText::new(format!("· {h}")).size(FS_LABEL - 1.0).color(FAINT));
                                                    }
                                                });
                                                ui.add_space(1.0);
                                                rich_compact(ui, &v.content, FS_CONTROL + 0.5, TEXT, theme::serif(), 1.35);
                                            });
                                    }
                                };
                                let cols = voice_cols(VoiceChapter::Combat, body_w, filtered.len());
                                let ranges = split_columns(&filtered, cols, |v| v.title.len() + v.content.len() + 36);
                                if ranges.len() <= 1 {
                                    draw_combat(ui, &filtered);
                                } else {
                                    let n_cols = ranges.len();
                                    let gap = S3;
                                    let cw = ((body_w - gap * (n_cols as f32 - 1.0)) / n_cols as f32).floor().max(110.0);
                                    let row = ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for (ci, rg) in ranges.iter().enumerate() {
                                            let w_col = if ci + 1 == n_cols {
                                                (body_w - (cw + gap) * (n_cols as f32 - 1.0)).max(100.0)
                                            } else {
                                                cw
                                            };
                                            ui.allocate_ui_with_layout(vec2(w_col, 0.0), Layout::top_down(Align::Min), |ui| {
                                                ui.set_width(w_col);
                                                draw_combat(ui, &filtered[rg.clone()]);
                                            });
                                        }
                                    });
                                    let rr = row.response.rect;
                                    for ci in 1..n_cols {
                                        let x = rr.left() + cw * ci as f32 + gap * (ci as f32 - 0.5);
                                        ui.painter().vline(x, rr.y_range(), Stroke::new(1.0, LINE));
                                    }
                                }
                            }
                        }
                    }
                });
            });

            // --- 3. Rodapé fixo (Anterior / Próxima) ---
            ui.add_space(S2);
            let fl = ui.available_rect_before_wrap();
            ui.painter().hline(fl.x_range(), fl.top(), Stroke::new(1.0, LINE));
            ui.add_space(S2);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), NAV_H), Layout::left_to_right(Align::Center), |ui| {
                ui.set_height(NAV_H);
                let nav = |ui: &mut egui::Ui, k: usize, back: bool| -> bool {
                    let t = all[k].nav_title();
                    let text = if back { with_icon(theme::icon::ARROW_LEFT, t) } else { format!("{t} {}", theme::icon::ARROW_RIGHT) };
                    super::action_tip(link(ui, &text),if back { "Anterior" } else { "Próxima" }, None).clicked()
                };
                if sel > 0 && nav(ui, sel - 1, true) {
                    *pick = Some(sel - 1);
                }
                if sel + 1 < all.len() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if nav(ui, sel + 1, false) {
                            *pick = Some(sel + 1);
                        }
                    });
                }
            });
        });
    };

    if reader_wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let tw = (avail_w * 0.28).clamp(224.0, 316.0);
            ui.allocate_ui_with_layout(vec2(tw, panel_h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(tw);
                toc_sidebar(ui, sel, &mut pick);
            });
            let rw = (avail_w - tw - S3).max(260.0);
            ui.allocate_ui_with_layout(vec2(rw, panel_h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(rw);
                page(ui, sel, &mut query, &mut pick, &mut filter_changed);
            });
        });
    } else {
        toc_compact_bar(ui, sel, &mut pick);
        ui.add_space(S2);
        page(ui, sel, &mut query, &mut pick, &mut filter_changed);
    }
    ui.ctx().data_mut(|m| m.insert_temp(qid, query));
    if let Some(k) = pick {
        sel = k;
        ui.ctx().data_mut(|m| {
            m.insert_temp(sid, sel);
            m.insert_temp(rst_id, true);
        });
        let top_target = (reader_top - page_state.header() - S3).max(0.0);
        if page_state.scroll_y > top_target + 24.0 {
            page_state.scroll_to(top_target, now);
        }
        ui.ctx().request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Armas e materiais
// ---------------------------------------------------------------------------

/// Armas do Resonator, em três níveis: a assinatura em destaque, as outras recomendadas pelo
/// jogo numa lista curta ao lado, e as demais do mesmo tipo num carrossel na largura toda.
fn weapons_sec(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, r: &Resonator, d: &ResonatorDetail) {
    guide::show(ui, cx, lib, r, d);
    if called_by_block(ui, cx, lib, r) {
        ui.add_space(S5 * 1.5);
    }
    // Título diz o que a seção responde (quais armas servem), não repete só o nome da aba.
    head(ui, "Armas compatíveis");
    let wt = weapon(lib, r.weapon_type_id);
    let wt_name = wt.map(|w| loc(&w.name).to_string()).unwrap_or_else(|| "Arma".into());
    let find = |id: u32| lib.weapons.iter().find(|w| w.id == id);
    // Assinatura: derivada só da fonte (ver `Store::signature_weapon`); sem Nanoka, cai no
    // `InitWeaponItemId` da Encore quando ele é uma 5★.
    let sig = cx.store.signature_weapon(r, d).or_else(|| d.init_weapon.filter(|id| find(*id).is_some_and(|w| w.rarity == 5))).and_then(find);
    let recs: Vec<&tethys_sync::model::Weapon> = d.recommended_weapons.iter().filter_map(|id| find(*id)).filter(|w| sig.is_none_or(|s| s.id != w.id)).collect();
    let mut list: Vec<&tethys_sync::model::Weapon> = lib
        .weapons
        .iter()
        .filter(|w| w.weapon_type_id == r.weapon_type_id && w.rarity >= 4 && sig.is_none_or(|s| s.id != w.id) && !recs.iter().any(|p| p.id == w.id))
        .collect();
    list.sort_by(|a, b| b.rarity.cmp(&a.rarity).then(a.source_order.cmp(&b.source_order)));
    // Os cards do carrossel enchem a linha: ele termina na mesma borda do painel de cima.
    let cw = super::fill_width(ui.available_width(), 112.0, S2);
    let card = vec2(cw, cw + super::CARD_TEXT_H);

    // --- topo: assinatura em destaque + recomendadas ---
    if sig.is_some() || !recs.is_empty() {
        if let Some(id) = arsenal_top(ui, cx.store, lib, sig, &recs) {
            cx.actions.push(Action::Go(View::Weapon(id)));
        }
        ui.add_space(S5);
    }
    {
        // --- Mesmo tipo: carrossel limitado à largura da página, com setas e bordas esmaecidas ---
        // A janela tem um número inteiro de cards (nenhum fica cortado na borda); as setas andam
        // de página em página e o título/setas se alinham à borda do último card visível.
        let pitch = card.x + S2;
        let per_page = ((ui.available_width() + S2) / pitch).floor().max(1.0);
        let rest = per_page * pitch - S2;
        ui.vertical(|ui| {
            ui.set_width(rest);
            let cid = ui.make_persistent_id(("res_weapons", r.id));
            // (deslocamento atual, deslocamento máximo, largura visível) do quadro anterior
            let (cur, max_x, _) = ui.ctx().data(|d| d.get_temp::<(f32, f32, f32)>(cid)).unwrap_or((0.0, 0.0, rest));
            let mut goto: Option<f32> = None;
            ui.horizontal(|ui| {
                small_icon(ui, cx.store, wt.and_then(|w| w.icon.as_deref()), 18.0);
                let more = if sig.is_none() && recs.is_empty() { "" } else { "outras " };
                ui.label(RichText::new(format!("{wt_name}: {more}5★ e 4★ · {}", list.len())).color(TEXT).size(FS_CONTROL));
                // Na tela estreita só as setas cabem ao lado (Armas está a um toque, no menu).
                if rest >= 440.0 && link(ui, &format!("Ver todas as armas {}", theme::icon::ARROW_RIGHT)).clicked() {
                    cx.actions.push(Action::Go(View::Weapons));
                }
                if max_x > 1.0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Sempre para no começo de um card (ou no fim da lista).
                        let step = per_page * pitch;
                        let snap = |x: f32| ((x / pitch).round() * pitch).clamp(0.0, max_x);
                        if carousel_arrow(ui, theme::icon::CHEVRON_RIGHT,cur < max_x - 1.0).clicked() {
                            goto = Some(snap(cur + step));
                        }
                        if carousel_arrow(ui, theme::icon::CHEVRON_LEFT,cur > 1.0).clicked() {
                            goto = Some(snap(cur - step));
                        }
                    });
                }
            });
            ui.add_space(S2);
            if list.is_empty() {
                ui.label(RichText::new("Nenhuma arma deste tipo na biblioteca sincronizada.").color(MUTED));
                return;
            }
            // Rolagem suave até o alvo das setas.
            let target_id = cid.with("target");
            if let Some(g) = goto {
                ui.ctx().data_mut(|d| d.insert_temp(target_id, g));
            }
            let target = ui.ctx().data(|d| d.get_temp::<f32>(target_id));
            let mut sa = egui::ScrollArea::horizontal()
                .id_salt(("res_weapons", r.id))
                .max_width(rest)
                .max_height(card.y + 8.0)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(t) = target {
                let k = if crate::theme::reduced(ui.ctx()) { 1.0 } else { 0.22 };
                let x = cur + (t - cur) * k;
                if (t - x).abs() < 0.5 {
                    ui.ctx().data_mut(|d| d.remove::<f32>(target_id));
                    sa = sa.horizontal_scroll_offset(t);
                } else {
                    sa = sa.horizontal_scroll_offset(x);
                    ui.ctx().request_repaint();
                }
            }
            let out = sa.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = S2;
                    for wp in &list {
                        let (rect, resp) = ui.allocate_exact_size(card, Sense::click());
                        let (hov, grow, rect) = crate::motion::card(ui, &resp, rect);
                        super::weapons::weapon_card(ui, cx.store, lib, wp, rect, hov, grow);
                        crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            crate::motion::launch(ui.ctx(), Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(rect.width() - 10.0)), R_CONTROL as f32);
                            cx.actions.push(Action::Go(View::Weapon(wp.id)));
                        }
                    }
                });
            });
            let vr = out.inner_rect;
            let max = (out.content_size.x - vr.width()).max(0.0);
            let off = out.state.clamped_offset().x;
            // Sem bordas esmaecidas: os cards visíveis estão sempre inteiros; as setas dizem que há mais.
            ui.ctx().data_mut(|d| d.insert_temp(cid, (off, max, vr.width())));
        });
    }
}

/// A equipe do guia escolhido. Três cards altos na largura toda (o Resonator e as duas vagas) com
/// a arte de corpo, elemento, funções oficiais e alternativas; embaixo, o que a equipe cobre
/// (funções somadas dos três). Segue `docs/DESIGN_QUALITY.md`.
fn team_block(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, r: &Resonator, t: &tethys_sync::model::TeamRec) {
    let find = |id: u32| lib.resonators.iter().find(|x| x.id == id);
    // Vagas com titular conhecido na biblioteca (ids que a biblioteca não tem ficam de fora).
    let slots: Vec<(&Resonator, Vec<&Resonator>)> = t.slots.iter().filter_map(|s| Some((find(s.main)?, s.alternatives.iter().filter_map(|a| find(*a)).collect()))).collect();
    if slots.is_empty() {
        return;
    }
    let b = head_link(ui, "Equipe do guia", "Montar esta equipe");
    let names: Vec<&str> = slots.iter().map(|(m, _)| loc(&m.name)).collect();
    if super::action_tip(b, &format!("Abre a Oficina com {}, {}", loc(&r.name), names.join(" e ")), None).clicked() {
        cx.actions.push(Action::NewTeam(r.id, slots.iter().map(|(m, _)| m.id).collect()));
    }
    let seen = |id: u32| t.presence.iter().find(|(x, _)| *x == id).map_or(0, |p| p.1);
    // Colegas frequentes fora da equipe principal (vão no card do próprio Resonator).
    let in_team: Vec<u32> = slots.iter().flat_map(|(m, a)| std::iter::once(m.id).chain(a.iter().map(|x| x.id))).collect();
    let also: Vec<&Resonator> = t.presence.iter().filter(|(id, _)| !in_team.contains(id) && *id != r.id).filter_map(|(id, _)| find(*id)).take(4).collect();

    let mut go: Option<u32> = None;
    let w = ui.available_width();
    let gap = S4;
    let narrow = w < 760.0;
    let cw = if narrow { w } else { ((w - 2.0 * gap) / 3.0).floor() };
    let art_h = (cw * 0.62).clamp(200.0, 300.0);
    // Altura igual para os três: o maior corpo do quadro anterior vira o mínimo de todos.
    let hid = ui.make_persistent_id(("team_h", r.id));
    let min_body = ui.ctx().data(|d| d.get_temp::<f32>(hid)).unwrap_or(0.0);
    let mut max_body = 0.0f32;
    let mut cards: Vec<(Option<usize>, &Resonator, Vec<&Resonator>)> = vec![(None, r, also)];
    cards.extend(slots.iter().enumerate().map(|(k, (m, a))| (Some(k), *m, a.clone())));
    // Quantos membros têm cada função (os cards marcam as compartilhadas).
    let team_ids: Vec<&Resonator> = cards.iter().map(|(_, m, _)| *m).collect();
    let shared_cover = team_cover(cx.store, &team_ids);
    let share = |name: &str| shared_cover.iter().find(|(t, _)| t.name == name).map_or(0, |(_, w)| w.len());
    let layout = if narrow { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Min) };
    ui.with_layout(layout, |ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for (k, (slot, m, alts)) in cards.iter().enumerate() {
            ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(cw);
                let after = if narrow { 0.0 } else { k as f32 * 0.07 };
                let (body_h, clicked) = stage::arrive(ui, ("team", k), after, 24.0, |ui| team_card(ui, cx.store, lib, t, *slot, m, alts, art_h, min_body, &seen, &share));
                max_body = max_body.max(body_h);
                if let Some(id) = clicked {
                    go = Some(id);
                }
            });
        }
    });
    if (max_body - min_body).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(hid, max_body));
        ui.ctx().request_repaint();
    }

    // --- Funções da equipe: matriz função × membro, compartilhadas primeiro ---
    ui.add_space(S3);
    team_matrix(ui, cx.store, lib, &team_ids, &shared_cover);
    ui.add_space(S2);
    let by = t.author.as_deref().map(|a| format!(" de {a}")).unwrap_or_default();
    ui.label(
        RichText::new(format!("Fonte: guia{by} na plataforma oficial da Kuro. A contagem no card diz em quantos dos {} deste Resonator cada colega aparece. Funções: Encore.", plural(t.guides, "guia", "guias")))
            .color(FAINT)
            .size(FS_LABEL),
    );
    if let Some(id) = go {
        cx.actions.push(Action::Go(View::Resonator(id)));
    }
}

/// Papel de quem leva: titular de uma vaga, alternativa, ou só citado nos guias.
fn call_role(c: &crate::app::Call) -> (String, Color32) {
    match c.slot {
        Some(k) => (format!("Titular · vaga {}", k + 1), SIGNAL),
        None if c.alt => ("Alternativa".into(), STAR),
        None => ("Citado nos guias".into(), MUTED),
    }
}

/// "Outros times" (antes "Quem leva"): o inverso da equipe recomendada. Para suportes que entram em muitas equipes
/// (ex.: Guardiã da Costa), mostra todos os Resonators cujos guias oficiais o levam, num mural
/// de retratos agrupado pelo papel (titular, alternativa, outros guias). O anel de cada retrato
/// é a fração dos guias dele que levam este Resonator. Devolve se desenhou algo.
fn called_by_block(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, r: &Resonator) -> bool {
    let calls = cx.store.calls();
    let find = |id: u32| lib.resonators.iter().find(|x| x.id == id);
    let rows: Vec<(&Resonator, &crate::app::Call)> = calls.get(&r.id).map(|v| v.iter().filter_map(|c| Some((find(c.by)?, c))).collect()).unwrap_or_default();
    if rows.is_empty() {
        return false;
    }
    let name = loc(&r.name);
    head(ui, &format!("Times com {name}"));
    let store = cx.store;
    let mut go = None;
    let n_main = rows.iter().filter(|(_, c)| c.slot.is_some()).count();
    let n_alt = rows.iter().filter(|(_, c)| c.slot.is_none() && c.alt).count();
    let n_other = rows.len() - n_main - n_alt;
    let all_id = ui.make_persistent_id(("call_all", r.id));
    let all = ui.ctx().data(|m| m.get_temp::<bool>(all_id)).unwrap_or(false);
    const FEW: usize = 18;
    theme::panel_frame().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S4 as i8, bottom: S4 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let w = ui.available_width();
        let side = if w >= 640.0 { 196.0 } else { w };
        let body = |ui: &mut egui::Ui, go: &mut Option<u32>| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (m, call) in rows.iter().take(if all { rows.len() } else { FEW }) {
                    if call_pill(ui, store, lib, r, m, call) {
                        *go = Some(m.id);
                    }
                }
                if rows.len() > FEW {
                    let label = if all { "mostrar menos".to_string() } else { format!("+{}", plural(rows.len() - FEW, "Resonator", "Resonators")) };
                    let (pr, resp) = ui.allocate_exact_size(vec2(ui.painter().layout_no_wrap(label.clone(), FontId::proportional(FS_LABEL + 1.0), TEXT).size().x + 24.0, 34.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect(pr, 17.0, with_alpha(STAR, 0.03 + 0.05 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
                    ui.painter().text(pr.center(), Align2::CENTER_CENTER, label, FontId::proportional(FS_LABEL + 1.0), mix(MUTED, STAR, hov));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        ui.ctx().data_mut(|m| m.insert_temp(all_id, !all));
                    }
                }
            });
        };
        // Resumo à esquerda (número + composição); retratos à direita.
        let summary = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(rows.len().to_string()).size(30.0).family(theme::display()).color(STAR));
                ui.label(RichText::new(if rows.len() == 1 { "time de outro\nResonator" } else { "times de outros\nResonators" }).size(FS_LABEL).color(MUTED));
            });
            ui.add_space(S1);
            for (label, n, c) in [("titular", n_main, SIGNAL), ("alternativa", n_alt, STAR), ("outros guias", n_other, MUTED)] {
                if n == 0 {
                    continue;
                }
                ui.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 3.0, c);
                    ui.label(RichText::new(format!("{n} {label}")).size(FS_LABEL).color(MUTED));
                });
            }
        };
        if side < w {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(side, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(side);
                    summary(ui);
                });
                // Separador vertical entre o resumo e os retratos.
                let (sr, _) = ui.allocate_exact_size(vec2(1.0, 92.0), Sense::hover());
                ui.painter().vline(sr.center().x, sr.y_range(), Stroke::new(1.0, LINE));
                ui.add_space(S4);
                ui.vertical(|ui| body(ui, &mut go));
            });
        } else {
            summary(ui);
            ui.add_space(S3);
            body(ui, &mut go);
        }
        ui.add_space(S3);
        ui.label(RichText::new("O anel de cada retrato é a fração dos guias dele que levam este Resonator. Fonte: guias oficiais da Kuro.").color(FAINT).size(FS_LABEL));
    });
    if let Some(id) = go {
        cx.actions.push(Action::Go(View::Resonator(id)));
    }
    true
}

/// Pílula de quem leva: retrato com anel da fração de guias, nome, papel (v1/v2, alt., guias)
/// e N/M. Titulares com contorno dourado leve.
fn call_pill(ui: &mut egui::Ui, store: &Store, lib: &Library, me: &Resonator, m: &Resonator, call: &crate::app::Call) -> bool {
    let col = element_color(&element_key(lib, m));
    let name = loc(&m.name);
    let (role, rc) = match call.slot {
        Some(k) => (format!("v{}", k + 1), SIGNAL),
        None if call.alt => ("alt.".to_string(), STAR),
        None => ("guias".to_string(), MUTED),
    };
    let font = FontId::new(FS_LABEL + 1.0, theme::strong());
    let small = FontId::proportional(FS_LABEL - 1.0);
    let nw = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), TEXT).size().x;
    let rw = ui.painter().layout_no_wrap(role.clone(), small.clone(), rc).size().x;
    let count = format!("{}/{}", call.seen, call.guides);
    let cw = ui.painter().layout_no_wrap(count.clone(), FontId::monospace(FS_LABEL - 1.0), FAINT).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(4.0 + 28.0 + 8.0 + nw + 8.0 + rw + 8.0 + cw + 12.0, 34.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    let border = if call.slot.is_some() { mix(with_alpha(SIGNAL, 0.35), with_alpha(col, 0.8), k) } else { mix(LINE, with_alpha(col, 0.8), k) };
    p.rect(r, 17.0, mix(CONTROL, with_alpha(col, 0.16), k), Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let c = pos2(r.left() + 3.0 + 14.0, r.center().y);
    avatar(ui, store, Rect::from_center_size(c, Vec2::splat(24.0)), m.icon.as_deref(), Color32::TRANSPARENT);
    // Anel: trilho + arco da fração dos guias.
    p.circle_stroke(c, 13.0, Stroke::new(1.5, with_alpha(col, 0.18)));
    let share = call.share().clamp(0.0, 1.0);
    if share > 0.0 {
        let steps = (40.0 * share).ceil().max(2.0) as usize;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / steps as f32 * share * std::f32::consts::TAU;
                c + vec2(a.cos(), a.sin()) * 13.0
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.8, col)));
    }
    let mut x = r.left() + 4.0 + 28.0 + 8.0;
    p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, name, font, mix(TEXT, STAR, k));
    x += nw + 8.0;
    p.text(pos2(x, r.center().y + 1.0), Align2::LEFT_CENTER, role, small, rc);
    x += rw + 8.0;
    p.text(pos2(x, r.center().y + 1.0), Align2::LEFT_CENTER, count, FontId::monospace(FS_LABEL - 1.0), FAINT);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    call_tip(resp, m, call, loc(&me.name)).clicked()
}

/// Texto do tooltip de quem leva.
fn call_tip(resp: egui::Response, m: &Resonator, c: &crate::app::Call, me: &str) -> egui::Response {
    let (role, _) = call_role(c);
    let body = match c.slot {
        Some(k) => format!("Titular da vaga {} na equipe do guia mais curtido de {}. Aparece em **{} de {}** guias.", k + 1, loc(&m.name), c.seen, c.guides),
        None if c.alt => format!("Alternativa de uma vaga no guia mais curtido de {}. Aparece em **{} de {}** guias.", loc(&m.name), c.seen, c.guides),
        None => format!("Fora da equipe do guia mais curtido, mas {me} aparece em **{} de {}** guias de {}.", c.seen, c.guides, loc(&m.name)),
    };
    super::rich_tip(resp, Some(&role), loc(&m.name), &body, Some("Clique para abrir."))
}

/// Card de um membro da equipe: arte de corpo com véu (nome, elemento, estrelas), selo da vaga e
/// concordância dos guias; corpo com as funções oficiais e as alternativas (ou, no card do próprio
/// Resonator, os colegas que também aparecem nos guias). Devolve (altura do corpo, id clicado).
#[allow(clippy::too_many_arguments)]
fn team_card(
    ui: &mut egui::Ui,
    store: &Store,
    lib: &Library,
    t: &tethys_sync::model::TeamRec,
    slot: Option<usize>,
    m: &Resonator,
    alts: &[&Resonator],
    art_h: f32,
    min_body: f32,
    seen: &dyn Fn(u32) -> u32,
    share: &dyn Fn(&str) -> usize,
) -> (f32, Option<u32>) {
    let me = slot.is_none();
    let c = element_color(&element_key(lib, m));
    let d = store.detail(m.id);
    let mut go = None;
    let mut natural = 0.0;
    // Hover do card inteiro (quadro anterior): a borda acende na cor do elemento.
    let hid = ui.make_persistent_id(("team_card_hov", m.id));
    let card_hov = ui.ctx().animate_bool_with_time(hid, !me && ui.ctx().data(|d| d.get_temp::<bool>(hid)).unwrap_or(false), crate::motion::QUICK);
    let border = if me { with_alpha(c, 0.60) } else { mix(LINE, with_alpha(c, 0.70), card_hov) };
    let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, border)).corner_radius(R_PANEL).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // --- arte: sangra até a borda do card; os cantos de cima seguem o raio do card ---
        let (art, resp) = ui.allocate_exact_size(vec2(ui.available_width(), art_h), if me { Sense::hover() } else { Sense::click() });
        let hov = card_hov;
        let p = ui.painter_at(art);
        let corner = egui::CornerRadius { nw: R_PANEL, ne: R_PANEL, sw: 0, se: 0 };
        p.rect_filled(art, corner, SHELL);
        theme::gradient_rounded(&p, art, R_PANEL, with_alpha(c, 0.04), with_alpha(c, 0.26), false);
        let zoom = art.expand2(art.size() * 0.025 * hov);
        let drawn = d.as_ref().and_then(|d| d.art.card.as_deref()).is_some_and(|a| crate::assets::paint(&p, &store.asset_uri(a), zoom, crate::assets::Fit::Cover, vec2(0.5, 0.12), R_PANEL as f32, Color32::WHITE));
        if !drawn {
            // Sem a arte do card, o retrato preenche o quadro (solto no meio, o corte da imagem aparece).
            let face = d.as_ref().and_then(|d| d.art.portrait.as_deref()).or(m.icon.as_deref());
            if let Some(i) = face {
                crate::assets::paint(&p, &store.asset_uri(i), zoom, crate::assets::Fit::Cover, vec2(0.5, 0.2), R_PANEL as f32, Color32::WHITE);
            }
        }
        // Véu termina na cor do card: a arte se funde ao corpo, sem emenda nem cantos.
        let veil = Rect::from_min_max(pos2(art.left(), art.bottom() - art.height() * 0.55), art.max + vec2(0.0, 1.0));
        theme::gradient(&p, veil, with_alpha(PANEL, 0.0), PANEL, false);
        // Brilho do elemento subindo do pé da arte.
        theme::glow(&p, pos2(art.center().x, art.bottom()), vec2(art.width() * 0.9, art.height() * 0.5), with_alpha(c, 0.10 + 0.10 * hov));
        // Selos no topo: vaga à esquerda, concordância à direita.
        let pill = |text: &str, color: Color32, right: bool| {
            let g = p.layout_no_wrap(text.to_owned(), FontId::proportional(FS_LABEL), color);
            let size = g.size() + vec2(14.0, 8.0);
            let min = if right { pos2(art.right() - 8.0 - size.x, art.top() + 8.0) } else { art.min + Vec2::splat(8.0) };
            let br = Rect::from_min_size(min, size);
            p.rect(br, R_CONTROL, with_alpha(BASE, 0.80), Stroke::new(1.0, with_alpha(color, 0.35)), egui::StrokeKind::Inside);
            p.galley(br.min + vec2(7.0, 4.0), g, color);
        };
        match slot {
            None => pill("Este Resonator", c, false),
            Some(k) => {
                pill(&format!("Vaga {}", k + 1), TEXT, false);
                let s = seen(m.id);
                pill(&format!("{s}/{} guias", t.guides), if s == t.guides { SIGNAL } else { MUTED }, true);
            }
        }
        // Nome, elemento e raridade sobre o véu.
        let x = art.left() + 12.0;
        text_elided(&p, pos2(x, art.bottom() - 54.0), loc(&m.name), FontId::new(20.0, theme::strong()), mix(STAR, Color32::WHITE, hov), art.width() - 24.0);
        let my = art.bottom() - 18.0;
        let mut mx = x;
        if let Some(e) = element(lib, m.element_id) {
            if let Some(i) = &e.icon {
                super::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(mx + 8.0, my), Vec2::splat(16.0)), Color32::WHITE);
                mx += 21.0;
            }
            let g = p.text(pos2(mx, my), Align2::LEFT_CENTER, loc(&e.name), FontId::proportional(FS_LABEL + 1.0), c);
            mx = g.right() + 10.0;
        }
        p.text(pos2(mx, my), Align2::LEFT_CENTER, "★".repeat(m.rarity as usize), FontId::proportional(FS_LABEL), rarity_color(m.rarity));
        if !me {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if super::action_tip(resp, &format!("Abrir {}", loc(&m.name)), None).clicked() {
                go = Some(m.id);
            }
        }

        // --- corpo: funções em cima, alternativas presas no pé (os três cards fecham na mesma linha) ---
        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 4, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let y0 = ui.cursor().top();
            let tags = d.as_ref().map(|d| d.tags.clone()).unwrap_or_default();
            let n_shared = tags.iter().filter(|g| share(&g.name) > 1).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Funções").size(FS_LABEL).color(MUTED));
                let mut extra = format!("{}", tags.len());
                if n_shared > 0 {
                    extra += &format!(" · {n_shared} em comum");
                }
                ui.label(RichText::new(extra).size(FS_LABEL).color(if n_shared > 0 { STAR } else { FAINT }));
            });
            ui.add_space(6.0);
            if tags.is_empty() {
                ui.label(RichText::new("A fonte não trouxe as funções.").color(MUTED).size(FS_LABEL));
            }
            // Compartilhadas primeiro (preenchidas, com ×N); as próprias depois (contorno).
            let mut order: Vec<&tethys_sync::model::RoleTag> = tags.iter().collect();
            order.sort_by_key(|g| std::cmp::Reverse(share(&g.name)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for tag in order {
                    role_chip(ui, store, tag, share(&tag.name));
                }
            });
            let y1 = ui.cursor().top();

            // Pé: medido sem o espaçador; o espaçador completa até a altura do maior card.
            let foot = |ui: &mut egui::Ui, go: &mut Option<u32>| {
                let l = ui.available_rect_before_wrap();
                ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
                ui.add_space(S3);
                let label = if me { "Também aparecem nos guias" } else { "Alternativas para a vaga" };
                ui.label(RichText::new(label).size(FS_LABEL).color(MUTED));
                ui.add_space(6.0);
                if alts.is_empty() {
                    ui.label(RichText::new(if me { "Os guias usam sempre a mesma equipe." } else { "Nenhuma: os guias usam sempre este titular." }).color(MUTED).size(FS_LABEL));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for a in alts {
                        if alt_chip(ui, store, lib, a, seen(a.id), t.guides) {
                            *go = Some(a.id);
                        }
                    }
                });
            };
            let fid = ui.make_persistent_id(("team_foot", m.id));
            let foot_h = ui.ctx().data(|d| d.get_temp::<f32>(fid)).unwrap_or(0.0);
            natural = (y1 - y0) + S4 + foot_h;
            ui.add_space(S4 + (min_body - natural).max(0.0));
            let f0 = ui.cursor().top();
            foot(ui, &mut go);
            let h = ui.cursor().top() - f0;
            if (h - foot_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(fid, h));
                ui.ctx().request_repaint();
            }
        });
    });
    // A borda do `Frame` fica embaixo do conteúdo: a arte (que sangra até a borda) e o véu opaco
    // a cobriam nas laterais, e ela só reaparecia abaixo da arte, como um traço solto. Redesenhada
    // por cima, contorna o card inteiro.
    ui.painter().rect_stroke(frame.response.rect, R_PANEL, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let hovered = frame.response.contains_pointer();
    ui.ctx().data_mut(|d| d.insert_temp(hid, hovered));
    (natural, go)
}

/// Função oficial como ficha: ícone + nome. Compartilhada com outro membro (`n > 1`): preenchida
/// na cor da função e com "×N"; própria: só contorno. A descrição vai no tooltip.
fn role_chip(ui: &mut egui::Ui, store: &Store, tag: &tethys_sync::model::RoleTag, n: usize) {
    let tc = tag.color.as_deref().and_then(hex_color).unwrap_or(MUTED);
    let shared = n > 1;
    let font = FontId::new(FS_LABEL + 1.0, theme::strong());
    let badge = shared.then(|| ui.painter().layout_no_wrap(format!("×{n}"), FontId::new(FS_LABEL - 1.0, theme::strong()), BASE));
    let bw = badge.as_ref().map_or(0.0, |g| g.size().x + 10.0 + 6.0);
    let room = ui.available_width();
    let name_w = ui.painter().layout_no_wrap(tag.name.clone(), font.clone(), tc).size().x;
    let w = (8.0 + 18.0 + 6.0 + name_w + 10.0 + bw).min(room);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(r);
    let fill = if shared { with_alpha(tc, 0.16 + 0.06 * hov) } else { with_alpha(tc, 0.04 + 0.06 * hov) };
    p.rect(r, 15.0, fill, Stroke::new(1.0, with_alpha(tc, if shared { 0.55 } else { 0.22 + 0.2 * hov })), egui::StrokeKind::Inside);
    let ic = Rect::from_center_size(pos2(r.left() + 8.0 + 9.0, r.center().y), Vec2::splat(18.0));
    if let Some(i) = &tag.icon {
        super::paint_icon(ui, &store.asset_uri(i), ic, tc);
    }
    let tx = ic.right() + 6.0;
    text_elided(&p, pos2(tx, r.center().y - 8.0), &tag.name, font, tc, r.right() - tx - 10.0 - bw);
    if let Some(g) = badge {
        let br = Rect::from_min_size(pos2(r.right() - 6.0 - g.size().x - 10.0, r.center().y - 9.0), vec2(g.size().x + 10.0, 18.0));
        p.rect_filled(br, 9.0, tc);
        p.galley(pos2(br.left() + 5.0, br.center().y - g.size().y / 2.0), g, BASE);
    }
    let hint = shared.then(|| format!("Em comum: {n} membros da equipe têm esta função."));
    super::rich_tip(resp, Some("Função oficial"), &tag.name, &tag.description, hint.as_deref());
}

/// Funções oficiais (`tags` da Encore) da equipe: cada função com os membros que a têm, as
/// compartilhadas (mais membros) primeiro, depois na ordem da equipe.
fn team_cover<'a>(store: &Store, team: &[&'a Resonator]) -> Vec<(tethys_sync::model::RoleTag, Vec<&'a Resonator>)> {
    let mut cover: Vec<(tethys_sync::model::RoleTag, Vec<&Resonator>)> = vec![];
    for m in team {
        if let Some(d) = store.detail(m.id) {
            for tag in &d.tags {
                match cover.iter_mut().find(|(t, _)| t.name == tag.name) {
                    Some((_, who)) => who.push(m),
                    None => cover.push((tag.clone(), vec![m])),
                }
            }
        }
    }
    // Estável: dentro do mesmo número de membros, mantém a ordem da equipe.
    cover.sort_by_key(|(_, who)| std::cmp::Reverse(who.len()));
    cover
}

/// Matriz função × membro. Cabeçalho com o avatar de cada membro; uma linha por função, com o
/// marcador na coluna de quem a tem, a contagem (N/3) e a descrição oficial. As compartilhadas
/// ficam num grupo destacado em cima; as exclusivas embaixo.
fn team_matrix(ui: &mut egui::Ui, store: &Store, lib: &Library, team: &[&Resonator], cover: &[(tethys_sync::model::RoleTag, Vec<&Resonator>)]) {
    let shared: Vec<_> = cover.iter().filter(|(_, w)| w.len() > 1).collect();
    let solo: Vec<_> = cover.iter().filter(|(_, w)| w.len() == 1).collect();
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            kicker(ui, "Funções da equipe");
            ui.label(RichText::new(format!("{} · {} · funções oficiais de cada Resonator", plural(shared.len(), "compartilhada", "compartilhadas"), plural(solo.len(), "exclusiva", "exclusivas"))).color(FAINT).size(FS_LABEL));
        });
        ui.add_space(S3);
        if cover.is_empty() {
            ui.label(RichText::new("A fonte não trouxe as funções destes Resonators.").color(MUTED).size(FS_LABEL));
            return;
        }
        let w = ui.available_width();
        // No celular, as colunas encolhem até o retrato e a contagem sai (as marcas já a mostram).
        let slim = w < 170.0 + 68.0 * team.len() as f32 + 52.0;
        let (col, count_w) = if slim { (44.0, 0.0) } else { (68.0, 52.0) };
        let name_w = if slim { w - col * team.len() as f32 } else { (w * 0.26).clamp(170.0, 260.0) };
        let desc_x = name_w + col * team.len() as f32 + count_w + S3;
        let show_desc = w - desc_x >= 160.0;
        let colx = |i: usize| name_w + col * (i as f32 + 0.5);

        // Cabeçalho: avatar + nome curto de cada membro, centrados na coluna.
        let (hr, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
        let p = ui.painter_at(hr);
        p.text(pos2(hr.left() + 8.0, hr.bottom() - 10.0), Align2::LEFT_CENTER, "Função", FontId::proportional(FS_LABEL), FAINT);
        if !slim {
            p.text(pos2(hr.left() + name_w + col * team.len() as f32 + count_w / 2.0, hr.bottom() - 10.0), Align2::CENTER_CENTER, "Quem", FontId::proportional(FS_LABEL), FAINT);
        }
        if show_desc {
            p.text(pos2(hr.left() + desc_x, hr.bottom() - 10.0), Align2::LEFT_CENTER, "O que faz", FontId::proportional(FS_LABEL), FAINT);
        }
        for (i, m) in team.iter().enumerate() {
            let c = element_color(&element_key(lib, m));
            let cx = hr.left() + colx(i);
            avatar(ui, store, Rect::from_center_size(pos2(cx, hr.top() + 17.0), Vec2::splat(32.0)), m.icon.as_deref(), with_alpha(c, 0.85));
            if !slim {
                text_elided(&p, pos2(cx - col / 2.0 + 4.0, hr.bottom() - 18.0), loc(&m.name), FontId::proportional(FS_LABEL - 1.0), MUTED, col - 8.0);
            }
        }
        ui.painter().hline(hr.x_range(), hr.bottom(), Stroke::new(1.0, LINE));
        ui.add_space(S1);

        let group = |ui: &mut egui::Ui, label: &str, rows: &[&(tethys_sync::model::RoleTag, Vec<&Resonator>)], hi: bool| {
            if rows.is_empty() {
                return;
            }
            ui.add_space(S2);
            ui.label(theme::label(label).color(if hi { SIGNAL } else { MUTED }));
            ui.add_space(4.0);
            for (tag, who) in rows {
                let c = tag.color.as_deref().and_then(hex_color).unwrap_or(MUTED);
                let (rr, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let p = ui.painter_at(rr);
                let base = if hi { with_alpha(c, 0.07) } else { Color32::TRANSPARENT };
                p.rect(rr.shrink2(vec2(0.0, 2.0)), R_CONTROL, mix(base, with_alpha(c, 0.12), hov), Stroke::new(1.0, if hi { with_alpha(c, 0.22) } else { Color32::TRANSPARENT }), egui::StrokeKind::Inside);
                // Função: ícone + nome.
                let ic = Rect::from_center_size(pos2(rr.left() + 22.0, rr.center().y), Vec2::splat(26.0));
                p.circle_filled(ic.center(), 13.0, with_alpha(c, 0.16));
                if let Some(i) = &tag.icon {
                    super::paint_icon(ui, &store.asset_uri(i), ic.shrink(5.0), c);
                }
                // Até duas linhas: cortar no fim esconde justo o que separa uma função da outra.
                super::card_name(&p, pos2(ic.right() + 8.0, rr.center().y - super::CARD_NAME_H / 2.0), &tag.name, c, name_w - 50.0);
                // Linha que liga os membros que compartilham a função.
                let idx: Vec<usize> = team.iter().enumerate().filter(|(_, m)| who.iter().any(|x| x.id == m.id)).map(|(i, _)| i).collect();
                if let (Some(a), Some(b)) = (idx.first(), idx.last()) {
                    if a != b {
                        p.line_segment([pos2(rr.left() + colx(*a), rr.center().y), pos2(rr.left() + colx(*b), rr.center().y)], Stroke::new(2.0, with_alpha(c, 0.45)));
                    }
                }
                for (i, _) in team.iter().enumerate() {
                    let ctr = pos2(rr.left() + colx(i), rr.center().y);
                    if idx.contains(&i) {
                        p.circle_filled(ctr, 9.0, c);
                        p.circle_stroke(ctr, 12.0, Stroke::new(1.0, with_alpha(c, 0.35 + 0.3 * hov)));
                    } else {
                        p.circle_stroke(ctr, 5.0, Stroke::new(1.0, with_alpha(FAINT, 0.6)));
                    }
                }
                let n = who.len();
                if !slim {
                    p.text(pos2(rr.left() + name_w + col * team.len() as f32 + count_w / 2.0, rr.center().y), Align2::CENTER_CENTER, format!("{n}/{}", team.len()), FontId::monospace(FS_LABEL), if n == team.len() { SIGNAL } else if n > 1 { STAR } else { MUTED });
                }
                if show_desc {
                    let one = tag.description.lines().next().unwrap_or("");
                    text_elided(&p, pos2(rr.left() + desc_x, rr.center().y - 8.0), one, FontId::proportional(FS_LABEL + 1.0), MUTED, w - desc_x - 8.0);
                }
                let names: Vec<&str> = who.iter().map(|m| loc(&m.name)).collect();
                let kick = if who.len() > 1 { "Função compartilhada" } else { "Função exclusiva" };
                super::rich_tip(resp, Some(kick), &tag.name, &tag.description, Some(&format!("Quem tem: {}", names.join(" · "))));
            }
        };
        group(ui, "Compartilhadas", &shared, true);
        group(ui, "Exclusivas", &solo, false);
    });
}

/// Alternativa: avatar + nome + em quantos guias aparece, numa pílula clicável.
fn alt_chip(ui: &mut egui::Ui, store: &Store, lib: &Library, a: &Resonator, n: u32, total: u32) -> bool {
    let c = element_color(&element_key(lib, a));
    let name = loc(&a.name);
    let font = FontId::proportional(FS_LABEL + 1.0);
    let tw = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), TEXT).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(4.0 + 26.0 + 6.0 + tw + 10.0, 32.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, 16.0, mix(CONTROL, with_alpha(c, 0.18), hov), Stroke::new(1.0, mix(LINE, with_alpha(c, 0.7), hov)), egui::StrokeKind::Inside);
    avatar(ui, store, Rect::from_min_size(r.min + vec2(3.0, 3.0), Vec2::splat(26.0)), a.icon.as_deref(), with_alpha(c, 0.8));
    p.text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, name, font, mix(TEXT, STAR, hov));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::rich_tip(resp, Some("Alternativa"), name, &format!("Aparece em **{n} de {total}** guias deste Resonator."), Some("Clique para abrir.")).clicked()
}

/// Atributos de uma arma no nível máximo: (ícone, nome, valor).
fn max_stats(d: &tethys_sync::model::WeaponDetail) -> Vec<(Option<&str>, &str, String)> {
    let lv = d.stats.iter().filter_map(|s| s.levels.last()).map(|p| p.level).max().unwrap_or(1);
    d.stats.iter().map(|s| (s.icon.as_deref(), s.name.as_str(), point_at(s, lv).map(stat_text).unwrap_or_else(|| "—".into()))).collect()
}

/// Topo do arsenal num painel só: a assinatura em destaque à esquerda (arte grande, atributos no
/// nível máximo, passiva) e as outras recomendadas pelo jogo à direita, separadas por um divisor
/// da altura toda. Abaixo de 760 px as duas partes empilham. Devolve o id da arma clicada.
fn arsenal_top(ui: &mut egui::Ui, store: &Store, lib: &Library, sig: Option<&tethys_sync::model::Weapon>, recs: &[&tethys_sync::model::Weapon]) -> Option<u32> {
    let mut go = None;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let w = ui.available_width();
        let both = sig.is_some() && !recs.is_empty();
        let wide = w >= 760.0;
        let gap = S5;
        let lw = if both && wide { ((w - gap) * 0.58).floor() } else { w };
        let rw = if both && wide { w - gap - lw } else { w };
        let title = if sig.is_some() { "Também recomendadas pelo jogo" } else { "Recomendadas pelo jogo" };
        let list = |ui: &mut egui::Ui, go: &mut Option<u32>| {
            ui.horizontal(|ui| {
                super::rich_tip(ui.label(theme::label(title)), Some("Fonte: Nanoka"), title, "As armas que o próprio jogo sugere para este Resonator, **na ordem dele**.", None);
                ui.label(RichText::new(format!("· {}", recs.len())).color(FAINT).size(FS_LABEL));
            });
            ui.add_space(S2);
            for (i, wp) in recs.iter().enumerate() {
                if weapon_row(ui, store, wp,i + if sig.is_some() { 2 } else { 1 }) {
                    *go = Some(wp.id);
                }
            }
        };
        if both && wide {
            let row = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(lw);
                    go = go.or(signature_block(ui, store, lib, sig.unwrap()));
                });
                ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(rw);
                    list(ui, &mut go);
                });
            });
            let r = row.response.rect;
            let x = r.left() + lw + gap / 2.0;
            ui.painter().vline(x, r.y_range(), Stroke::new(1.0, LINE));
        } else {
            if let Some(s) = sig {
                go = go.or(signature_block(ui, store, lib, s));
            }
            if !recs.is_empty() {
                if sig.is_some() {
                    ui.add_space(S3);
                    let l = ui.available_rect_before_wrap();
                    ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
                    ui.add_space(S3);
                }
                list(ui, &mut go);
            }
        }
    });
    go
}

/// Arma assinatura: arte grande (objeto centrado pelo alfa), nome, raridade e tipo, atributos no
/// nível máximo e a passiva. Devolve o id se o usuário pediu para abrir a arma.
fn signature_block(ui: &mut egui::Ui, store: &Store, lib: &Library, wp: &tethys_sync::model::Weapon) -> Option<u32> {
    let (top, bottom) = theme::rarity_gradient(wp.rarity);
    let det = store.weapon_detail(wp.id);
    let mut open = false;
    let side = if ui.available_width() >= 520.0 { 196.0 } else { 132.0 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S4;
        let (art, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter();
        p.rect_filled(art, R_PANEL, SHELL);
        theme::gradient_rounded(p, art, R_PANEL, with_alpha(top, 0.05), with_alpha(bottom, 0.30 + 0.1 * hov), false);
        theme::glow(p, art.center(), art.size() * 0.55, with_alpha(top, 0.20 + 0.12 * hov));
        if let Some(a) = det.as_ref().and_then(|d| d.art.as_deref()).or(wp.icon.as_deref()) {
            super::paint_object(ui, &store.asset_uri(a), art.shrink(art.width() * (0.10 - 0.03 * hov)), Color32::WHITE);
        }
        ui.painter().rect_stroke(art, R_PANEL, Stroke::new(1.0, with_alpha(top, 0.45 + 0.4 * hov)), egui::StrokeKind::Inside);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        open |= super::action_tip(resp, "Abrir a arma", None).clicked();
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            kicker(ui, "Arma assinatura");
            ui.label(theme::title(loc(&wp.name), FS_PANEL_TITLE));
            ui.horizontal(|ui| {
                ui.label(RichText::new("★".repeat(wp.rarity as usize)).color(top).size(FS_LABEL));
                let t = weapon(lib, wp.weapon_type_id);
                small_icon(ui, store, t.and_then(|t| t.icon.as_deref()), 14.0);
                ui.label(RichText::new(t.map(|t| loc(&t.name)).unwrap_or("—")).color(MUTED).size(FS_LABEL));
            });
            if let Some(d) = &det {
                // Atributos no nível máximo, como fatos.
                let stats = max_stats(d);
                if !stats.is_empty() {
                    ui.add_space(S2);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(S2, S2);
                        for (icon, name, v) in &stats {
                            egui::Frame::new().fill(CONTROL).stroke(Stroke::new(1.0, LINE)).corner_radius(R_CONTROL).inner_margin(egui::Margin { left: 8, right: 10, top: 5, bottom: 5 }).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    small_icon(ui, store, *icon, 16.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.label(RichText::new(*name).color(FAINT).size(FS_LABEL - 1.0));
                                        ui.label(RichText::new(v).color(STAR).size(FS_CONTROL).family(theme::strong()));
                                    });
                                });
                            });
                        }
                        ui.label(RichText::new("Nv. máx.").monospace().color(FAINT).size(FS_LABEL));
                    });
                }
                if d.passive_name.is_some() || d.passive.is_some() {
                    ui.add_space(S2);
                    if let Some(n) = &d.passive_name {
                        ui.label(RichText::new(n).color(top).size(FS_CONTROL).family(theme::strong()));
                    }
                    if let Some(t) = &d.passive {
                        let r = rich_clamped(ui, t, FS_LABEL + 1.0, MUTED, 4);
                        passive_tip(r, d, None);
                    }
                }
            }
            ui.add_space(S1);
            open |= link(ui, &format!("Abrir arma {}", theme::icon::ARROW_RIGHT)).clicked();
        });
    });
    open.then_some(wp.id)
}

/// Linha de arma recomendada: posição na ordem do jogo, arte centrada, nome, raridade, atributos
/// no nível máximo e o nome da passiva. Devolve true no clique.
fn weapon_row(ui: &mut egui::Ui, store: &Store, wp: &tethys_sync::model::Weapon, rank: usize) -> bool {
    let (top, bottom) = theme::rarity_gradient(wp.rarity);
    let det = store.weapon_detail(wp.id);
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(row, R_CONTROL, mix(with_alpha(CONTROL, 0.35), CONTROL, hov), Stroke::new(1.0, mix(LINE, with_alpha(top, 0.5), hov)), egui::StrokeKind::Inside);
    p.text(pos2(row.left() + 16.0, row.center().y), Align2::CENTER_CENTER, format!("{rank}"), FontId::monospace(FS_LABEL), FAINT);
    let ic = Rect::from_min_size(pos2(row.left() + 30.0, row.center().y - 26.0), Vec2::splat(52.0));
    p.rect_filled(ic, R_CONTROL, SHELL);
    theme::gradient_rounded(p, ic, R_CONTROL, with_alpha(top, 0.05), with_alpha(bottom, 0.35), false);
    if let Some(i) = det.as_ref().and_then(|d| d.art.as_deref()).or(wp.icon.as_deref()) {
        super::paint_object(ui, &store.asset_uri(i), ic.shrink(ic.width() * (0.10 - 0.03 * hov)), Color32::WHITE);
    }
    ui.painter().rect_stroke(ic, R_CONTROL, Stroke::new(1.0, with_alpha(top, 0.35 + 0.4 * hov)), egui::StrokeKind::Inside);
    let tp = ui.painter_at(row);
    let x = ic.right() + S3;
    let room = row.right() - x - S3;
    let name = text_elided(&tp, pos2(x, row.top() + 10.0), loc(&wp.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov), room - 60.0);
    tp.text(pos2(name.right() + 8.0, name.center().y), Align2::LEFT_CENTER, "★".repeat(wp.rarity as usize), FontId::proportional(FS_LABEL - 1.0), top);
    if let Some(d) = &det {
        let stats: Vec<String> = max_stats(d).into_iter().map(|(_, n, v)| format!("{n} {v}")).collect();
        if !stats.is_empty() {
            text_elided(&tp, pos2(x, row.center().y - 3.0), &stats.join("  ·  "), FontId::proportional(FS_LABEL + 1.0), MUTED, room);
        }
        if let Some(n) = &d.passive_name {
            text_elided(&tp, pos2(x, row.bottom() - 22.0), n, FontId::proportional(FS_LABEL), with_alpha(top, 0.9), room);
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    match &det {
        Some(d) if d.passive.is_some() => passive_tip(resp, d, Some("Clique para abrir a arma.")).clicked(),
        _ => super::action_tip(resp, "Abrir a arma", None).clicked(),
    }
}

/// `rich_text` limitado a `rows` linhas (termina em "…").
fn rich_clamped(ui: &mut egui::Ui, text: &str, size: f32, color: Color32, rows: usize) -> egui::Response {
    use egui::text::{LayoutJob, TextFormat, TextWrapping};
    let mut job = LayoutJob::default();
    for (i, part) in text.split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let emph = i % 2 == 1;
        let fmt = TextFormat { font_id: FontId::new(size, if emph { theme::strong() } else { egui::FontFamily::Proportional }), color: if emph { STAR } else { color }, line_height: Some(size * 1.5), ..Default::default() };
        job.append(part, 0.0, fmt);
    }
    job.wrap = TextWrapping { max_width: ui.available_width(), max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    // Sem o tooltip automático do egui (texto cru): quem chama põe um tooltip rico.
    ui.add(egui::Label::new(job).show_tooltip_when_elided(false).sense(Sense::hover()))
}

/// Tooltip da passiva de arma: nome, texto inteiro com destaques e como ler os valores.
fn passive_tip(resp: egui::Response, d: &tethys_sync::model::WeaponDetail, hint: Option<&str>) -> egui::Response {
    let Some(body) = d.passive.as_deref() else {
        return resp;
    };
    let tiers = body.contains('/');
    let read = tiers.then_some("Valores com / são do refinamento: R1/R2/R3/R4/R5.");
    let hint = match (read, hint) {
        (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
        (a, b) => a.map(str::to_owned).or(b.map(str::to_owned)),
    };
    super::rich_tip(resp, Some("Passiva"), d.passive_name.as_deref().unwrap_or("Efeito passivo"), body, hint.as_deref())
}

/// Botão de seta do carrossel (desativado no fim).
fn carousel_arrow(ui: &mut egui::Ui, glyph: &str, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    let hov = ui.ctx().animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect(r, R_CONTROL, mix(BASE, CONTROL, 0.5 + 0.5 * hov), Stroke::new(1.0, if enabled { mix(LINE, LINE_STRONG, hov) } else { LINE }), egui::StrokeKind::Inside);
    theme::paint_icon(p, r.center(), glyph, 14.0, if enabled { mix(TEXT, STAR, hov) } else { FAINT });
    resp
}

fn materials(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, page: &mut PageState, d: &ResonatorDetail, tint: Color32, now: f64) {
    head(ui, "Materiais");
    if d.ascension.is_empty() && d.skill_costs.is_empty() {
        unavailable(ui, "a fonte não trouxe os custos deste Resonator");
        return;
    }
    // Tela estreita: a Mesa de farm abre a seção (na larga ela está na coluna fixa).
    if !page.rail {
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            super::farm::mesa(ui, cx, lib, d.id, d, &mut page.mesa, tint, now);
        });
        ui.add_space(S4);
    }
    let store = cx.store;
    ui.label(RichText::new("Custo de cada passo, como a fonte traz.").color(MUTED).size(FS_LABEL));
    ui.add_space(S2);
    let row_label = |ui: &mut egui::Ui, text: String| {
        let (r, _) = ui.allocate_exact_size(vec2(64.0, 46.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, FontId::monospace(FS_LABEL), SKY);
    };
    // Lado a lado, os dois painéis terminam na mesma linha (a altura do mais alto, medida no
    // quadro anterior), como em "Visão geral".
    let wide = ui.available_width() >= 820.0;
    let hid = ui.make_persistent_id(("materials_h", d.id));
    let min_h = if wide { ui.ctx().data(|m| m.get_temp::<f32>(hid)).unwrap_or(0.0) } else { 0.0 };
    let (mut h1, mut h2) = (0.0f32, 0.0f32);
    two_cols(
        ui,
        0.5,
        |ui| {
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(min_h);
                let top = ui.cursor().top();
                ui.label(theme::label("Ascensão"));
                ui.add_space(S2);
                if d.ascension.is_empty() {
                    ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
                }
                // A fonte às vezes lista fora de ordem: vale a do nível.
                let mut steps: Vec<_> = d.ascension.iter().collect();
                steps.sort_by_key(|a| a.level_limit);
                for a in steps {
                    ui.horizontal(|ui| {
                        row_label(ui, format!("→ Nv.{}", a.level_limit));
                        for it in &a.items {
                            item_tile(ui, store, it, 46.0);
                        }
                    });
                }
                h1 = ui.cursor().top() - top;
            });
        },
        |ui| {
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(min_h);
                let top = ui.cursor().top();
                ui.label(theme::label("Cada habilidade"));
                ui.add_space(S2);
                if d.skill_costs.is_empty() {
                    ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
                }
                for c in &d.skill_costs {
                    ui.horizontal(|ui| {
                        row_label(ui, format!("Nv. {}", c.level));
                        for it in &c.items {
                            item_tile(ui, store, it, 46.0);
                        }
                    });
                }
                h2 = ui.cursor().top() - top;
            });
        },
    );
    let max_h = h1.max(h2);
    if wide && (max_h - min_h).abs() > 0.5 {
        ui.ctx().data_mut(|m| m.insert_temp(hid, max_h));
        ui.ctx().request_repaint();
    }
    // Os totais saíram daqui: a Mesa de farm soma só o que falta, no intervalo escolhido.
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum VoiceChapter {
    Profile,
    Combat,
}

enum ReaderEntry<'a> {
    Single {
        section: &'static str,
        index: usize,
        total: usize,
        entry: &'a tethys_sync::model::TextEntry,
    },
    Voices {
        chapter: VoiceChapter,
        index: usize,
        total: usize,
        title: &'static str,
        subtitle: String,
        entries: Vec<&'a tethys_sync::model::TextEntry>,
    },
}

impl<'a> ReaderEntry<'a> {
    fn section_key(&self) -> &'static str {
        match self {
            Self::Single { section, .. } => section,
            Self::Voices { .. } => "Falas",
        }
    }

    fn nav_title(&self) -> &str {
        match self {
            Self::Single { entry, .. } => &entry.title,
            Self::Voices { title, .. } => title,
        }
    }
}

fn voice_is_combat(v: &tethys_sync::model::TextEntry) -> bool {
    if let Some(k) = v.kind {
        return k == 2;
    }
    let head = super::fold(v.title.split(':').next().unwrap_or(&v.title).trim());
    const PREFIXES: &[&str] = &[
        "atq ",
        "ataque ",
        "habilidade ",
        "liberacao ",
        "circuito ",
        "contra-",
        "esquiv",
        "atacado",
        "ferido",
        "derrotado",
        "caido",
        "golpe",
        "acerto",
        "perder o controle",
        "aparo ",
        "arremet",
        "investida",
        "invoca",
        "chamar de volta",
        "transforma",
        "inimigos ",
        "planad",
        "planar",
        "arpeu",
        "corrida na parede",
        "salto sobre",
        "sensor",
        "bau de suprimentos",
    ];
    PREFIXES.iter().any(|p| head.starts_with(p))
}

fn reader_entries(d: &ResonatorDetail) -> Vec<ReaderEntry<'_>> {
    let mut out = Vec::with_capacity(d.stories.len() + d.keepsakes.len() + 2);
    for (i, entry) in d.stories.iter().enumerate() {
        out.push(ReaderEntry::Single { section: "História", index: i, total: d.stories.len(), entry });
    }
    for (i, entry) in d.keepsakes.iter().enumerate() {
        out.push(ReaderEntry::Single { section: "Lembrança", index: i, total: d.keepsakes.len(), entry });
    }
    let mut profile = Vec::new();
    let mut combat = Vec::new();
    for v in &d.voice_lines {
        if voice_is_combat(v) {
            combat.push(v);
        } else {
            profile.push(v);
        }
    }
    let total = usize::from(!profile.is_empty()) + usize::from(!combat.is_empty());
    let mut idx = 0;
    if !profile.is_empty() {
        let chars: usize = profile.iter().map(|e| e.content.chars().count()).sum();
        let mins = ((chars as f32) / 1000.0).ceil().max(1.0) as usize;
        let n = profile.len();
        out.push(ReaderEntry::Voices {
            chapter: VoiceChapter::Profile,
            index: idx,
            total,
            title: "Conversas e perfil",
            subtitle: format!("{n} {} · ~{mins} min de leitura", if n == 1 { "fala" } else { "falas" }),
            entries: profile,
        });
        idx += 1;
    }
    if !combat.is_empty() {
        let n = combat.len();
        out.push(ReaderEntry::Voices {
            chapter: VoiceChapter::Combat,
            index: idx,
            total,
            title: "Combate e exploração",
            subtitle: format!("{n} {} · habilidades, eco e mundo", if n == 1 { "fala" } else { "falas" }),
            entries: combat,
        });
    }
    out
}

/// Onde um texto está no leitor, e o filtro que o deixa sozinho entre as falas.
fn find_text(all: &[ReaderEntry], source: crate::archive::Source, title: &str) -> Option<(usize, String)> {
    use crate::archive::Source;
    all.iter().enumerate().find_map(|(k, e)| match e {
        ReaderEntry::Voices { entries, .. } => (source == Source::Line && entries.iter().any(|t| t.title == title)).then(|| (k, title.to_owned())),
        ReaderEntry::Single { section, entry, .. } => (*section == source.title() && entry.title == title).then(|| (k, String::new())),
    })
}

fn filter_voices<'a>(entries: &[&'a tethys_sync::model::TextEntry], query: &str) -> Vec<&'a tethys_sync::model::TextEntry> {
    let q = super::fold(query.trim());
    if q.is_empty() {
        return entries.to_vec();
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    entries
        .iter()
        .copied()
        .filter(|v| {
            let t = super::fold(&v.title);
            let c = super::fold(&v.content.replace("**", ""));
            let h = v.hint.as_deref().map(super::fold).unwrap_or_default();
            tokens.iter().all(|tok| t.contains(tok) || c.contains(tok) || h.contains(tok))
        })
        .collect()
}

fn split_balanced<T>(items: &[T], weight: impl Fn(&T) -> usize) -> usize {
    if items.len() <= 1 {
        return items.len();
    }
    let weights: Vec<usize> = items.iter().map(&weight).collect();
    let total: usize = weights.iter().sum();
    let mut acc = 0usize;
    let mut best_split = 1usize;
    let mut best_diff = usize::MAX;
    for (i, w) in weights.iter().enumerate().take(items.len() - 1) {
        acc += *w;
        let right = total.saturating_sub(acc);
        let diff = acc.abs_diff(right);
        if diff < best_diff {
            best_diff = diff;
            best_split = i + 1;
        }
    }
    best_split
}

fn voice_cols(chapter: VoiceChapter, inner_w: f32, count: usize) -> usize {
    if count <= 1 {
        return 1;
    }
    let cols = match chapter {
        VoiceChapter::Profile => {
            if inner_w >= 960.0 {
                3
            } else if inner_w >= 480.0 {
                2
            } else {
                1
            }
        }
        VoiceChapter::Combat => {
            if inner_w >= 720.0 {
                3
            } else if inner_w >= 400.0 {
                2
            } else {
                1
            }
        }
    };
    cols.min(count)
}

fn split_columns<T>(items: &[T], cols: usize, weight: impl Fn(&T) -> usize) -> Vec<std::ops::Range<usize>> {
    let n = items.len();
    if n == 0 {
        return vec![];
    }
    let cols = cols.clamp(1, n);
    if cols == 1 {
        return std::iter::once(0..n).collect();
    }
    if cols == 2 {
        let s = split_balanced(items, weight);
        return vec![0..s, s..n];
    }
    // 3 colunas contíguas: minimiza a coluna mais alta e desempata pela variância e queda suave.
    let mut pref = Vec::with_capacity(n + 1);
    pref.push(0usize);
    for it in items {
        pref.push(pref.last().copied().unwrap_or(0) + weight(it));
    }
    let total = pref[n];
    let mut best = (1usize, 2usize);
    let mut best_key = (usize::MAX, u128::MAX, true);
    for s1 in 1..=(n - 2) {
        let w0 = pref[s1];
        for s2 in (s1 + 1)..=(n - 1) {
            let w1 = pref[s2] - pref[s1];
            let w2 = total - pref[s2];
            let max_w = w0.max(w1).max(w2);
            // 3 * desvio quadrático (evita divisão inteira).
            let d0 = (3 * w0).abs_diff(total) as u128;
            let d1 = (3 * w1).abs_diff(total) as u128;
            let d2 = (3 * w2).abs_diff(total) as u128;
            let var = d0 * d0 + d1 * d1 + d2 * d2;
            let valley = w2 > w1;
            let key = (max_w, var, valley);
            if key < best_key {
                best_key = key;
                best = (s1, s2);
            }
        }
    }
    vec![0..best.0, best.0..best.1, best.1..n]
}

fn reader_height(viewport_h: f32, header_h: f32, wide: bool) -> f32 {
    if wide {
        (viewport_h - header_h - 48.0).clamp(460.0, 680.0)
    } else {
        (viewport_h - header_h - 110.0).clamp(360.0, 560.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::TextEntry;

    #[test]
    fn classifica_falas_pela_fonte_e_por_fallback_sem_tipo() {
        let p = TextEntry { title: "Pensamentos: I".into(), content: "Texto longo".into(), kind: Some(1), hint: None };
        let c = TextEntry { title: "ATQ Pesado: I".into(), content: "Pereça.".into(), kind: Some(2), hint: None };
        assert!(!voice_is_combat(&p));
        assert!(voice_is_combat(&c));

        // Sem `kind` (banco antigo sem pasta raw): usa o gatilho do título.
        let p_legacy = TextEntry { title: "Sobre a Costa Negra".into(), content: "…".into(), kind: None, hint: None };
        let c_legacy = TextEntry { title: "Liberação de Ressonância: III".into(), content: "Modulação astral.".into(), kind: None, hint: None };
        let chest = TextEntry { title: "Baú de Suprimentos: I".into(), content: "…".into(), kind: None, hint: None };
        assert!(!voice_is_combat(&p_legacy));
        assert!(voice_is_combat(&c_legacy));
        assert!(voice_is_combat(&chest));
    }

    #[test]
    fn monta_entradas_do_leitor_com_historias_lembrancas_e_dois_capitulos_de_falas() {
        let d = ResonatorDetail {
            stories: vec![TextEntry { title: "H1".into(), content: "texto".into(), ..Default::default() }],
            keepsakes: vec![TextEntry { title: "L1".into(), content: "disco".into(), ..Default::default() }],
            voice_lines: vec![
                TextEntry { title: "Pensamentos: I".into(), content: "conversa".into(), kind: Some(1), hint: None },
                TextEntry { title: "ATQ Pesado: I".into(), content: "Pereça.".into(), kind: Some(2), hint: None },
            ],
            ..Default::default()
        };
        let items = reader_entries(&d);
        assert_eq!(items.len(), 4);
        assert!(matches!(items[0], ReaderEntry::Single { section: "História", index: 0, total: 1, .. }));
        assert!(matches!(items[1], ReaderEntry::Single { section: "Lembrança", index: 0, total: 1, .. }));
        assert!(matches!(items[2], ReaderEntry::Voices { chapter: VoiceChapter::Profile, index: 0, total: 2, title: "Conversas e perfil", .. }));
        assert!(matches!(items[3], ReaderEntry::Voices { chapter: VoiceChapter::Combat, index: 1, total: 2, title: "Combate e exploração", .. }));
    }

    #[test]
    fn filtra_falas_sem_acento_por_titulo_texto_e_condicao() {
        let a = TextEntry {
            title: "Desejos de Aniversário".into(),
            content: "Feliz aniversário, **Rover**.".into(),
            kind: Some(1),
            hint: None,
        };
        let b = TextEntry {
            title: "Pensamentos: II".into(),
            content: "O tempo muda tudo.".into(),
            kind: Some(1),
            hint: Some("Desbloqueado em Intimidade Nv. 1".into()),
        };
        let list = [&a, &b];
        assert_eq!(filter_voices(&list, "  aniversario rover ").len(), 1);
        assert_eq!(filter_voices(&list, "intimidade nv. 1").len(), 1);
        assert_eq!(filter_voices(&list, "").len(), 2);
    }

    #[test]
    fn divide_colunas_pelo_peso_sem_deixar_coluna_vazia() {
        let weights = [800usize, 100, 100];
        assert_eq!(split_balanced(&weights, |w| *w), 1);
        let even = [200usize, 200, 200, 200];
        assert_eq!(split_balanced(&even, |w| *w), 2);
        assert_eq!(split_columns(&[100usize, 100, 100, 100, 100, 100], 3, |w| *w), vec![0..2, 2..4, 4..6]);
        assert_eq!(split_columns(&[600usize, 100, 100, 200, 200], 3, |w| *w), vec![0..1, 1..4, 4..5]);
    }

    #[test]
    fn escolhe_numero_de_colunas_responsivo_mesmo_com_mesa_de_farm_aberta() {
        // Com Mesa de farm aberta (largura interna ~615 px), Conversas já abre em 2 colunas.
        assert_eq!(voice_cols(VoiceChapter::Profile, 615.0, 31), 2);
        assert_eq!(voice_cols(VoiceChapter::Profile, 1020.0, 31), 3);
        assert_eq!(voice_cols(VoiceChapter::Profile, 420.0, 31), 1);
        // Combate usa 3 colunas em tela larga, 2 em média e 1 no estreito, limitado pela contagem.
        assert_eq!(voice_cols(VoiceChapter::Combat, 800.0, 29), 3);
        assert_eq!(voice_cols(VoiceChapter::Combat, 520.0, 29), 2);
        assert_eq!(voice_cols(VoiceChapter::Combat, 800.0, 2), 2);
    }

    #[test]
    fn calcula_altura_do_leitor_proporcional_a_janela_com_limites() {
        // 1080p com escala 125% (~832 px de janela útil): cabe inteiro na tela.
        let h = reader_height(832.0, 108.0, true);
        assert!((460.0..=680.0).contains(&h));
        // Monitor 4K não estica além do teto; notebook baixo não esmaga abaixo do piso.
        assert_eq!(reader_height(1400.0, 64.0, true), 680.0);
        assert_eq!(reader_height(500.0, 108.0, true), 460.0);
        assert_eq!(reader_height(600.0, 108.0, false), 382.0);
    }
}
