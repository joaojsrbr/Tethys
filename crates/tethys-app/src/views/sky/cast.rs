//! Quem está em cena no Céu mora na própria estrela: em volta dela se abre um aro, com o mesmo retrato
//! redondo da ficha.
//!
//! - **em foco:** quem você selecionou;
//! - **na constelação em cena:** quem está sob o mouse, num aro do tamanho do retrato;
//! - **protagonista:** sem ninguém em foco, quem o Céu escolheu nesta visita, e por quê ([`choose`]).
//!   Qualquer gesto fora dele o devolve ao céu.
//!
//! O aro é um dado: os seis pedaços são a sequência, acesos até onde você tem. As vizinhas abrem espaço
//! ([`apart`]), e embaixo ficam o nome, o motivo e o que dá para fazer. Chegando perto, o mesmo aro deita
//! e vira a primeira órbita do sistema (`rings`), e do rosto cresce a pessoa de corpo inteiro. Clicar nela,
//! ou Enter, abre a ficha: do aro, o ícone voa até o avatar da página; do sistema, é a arte de corpo que
//! voa até a da página. Na volta, cada um faz o caminho dele de novo.
//!
//! Ninguém fica em cena sem você pedir: soltar alguém, sair do sistema dele ou voltar da ficha fecha o aro
//! pelo mesmo caminho por onde ele se abriu, e a estrela responde com uma onda.
//!
//! No descanso (`rest`) os protagonistas se alternam sozinhos ([`parade`]), num aro maior e sem botões.
//!
//! Desligado no menu do Céu, nenhum aro se abre: fica o retrato pequeno, com o nome.
//!
//! Cada aro guarda o quanto já se abriu, e não a hora em que começou: um quadro lento o atrasa em vez de
//! fazê-lo pular, e trocar de ideia no meio continua de onde ele está.

use super::*;
use crate::figure::{self, Frame, Look, HEAD};
use crate::motion::{glide, HERO};
use crate::scene::{Shot, Veil};

/// Abrir o aro (s): em foco; na primeira abertura do dia (e para quem acabou de chegar na conta).
const OPEN: f32 = 0.75;
const OPEN_LONG: f32 = 1.6;
/// Fechar (s): para dar lugar a outra pessoa; e quando ninguém fica em cena, a tempo de se ver.
const CLOSE: f32 = 0.32;
const CLOSE_SOFT: f32 = 0.62;
/// Entre o aro e o retrato (pt).
const GAP: f32 = 4.0;
/// No meio do sistema: altura da figura (unidades do sistema) e em que altura dela passa o plano dos
/// anéis (fração, de cima para baixo).
const TALL: f32 = 13.0;
const WAIST: f32 = 0.56;
/// Quanto da figura fica acima do plano dos anéis (unidades do sistema).
pub(super) const OVER: f32 = TALL * WAIST;
/// Altura da legenda embaixo do aro.
const PLATE: f32 = 96.0;

// ---------------------------------------------------------------------------
// O protagonista
// ---------------------------------------------------------------------------

/// Por que o Céu escolheu alguém. O número é o fim do banner (unix, s), se a agenda diz.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Why {
    Arrived,
    Wished(Option<i64>),
    Debut,
    Banner(Option<i64>),
    /// Tem banner marcado: quando começa (unix, s).
    Soon(i64),
    /// Quantos guias com time ganhou desde o sync anterior.
    Rising(i32),
    Recent,
    Newest,
    /// Só no descanso: a estrela-guia de uma constelação, e quem subiu em Convocações.
    Guide(usize),
    Climbed,
}

impl Why {
    /// É novidade (algo mudou), e não só uma apresentação.
    pub fn urgent(self) -> bool {
        matches!(self, Why::Arrived | Why::Wished(_) | Why::Debut | Why::Banner(_) | Why::Soon(_) | Why::Rising(_))
    }

    pub fn text(self, graph: Option<&Synergy>) -> String {
        let until = |e: Option<i64>| e.map(|e| format!(" até {}", feats::ddmm(e))).unwrap_or_default();
        match self {
            Why::Arrived => "Chegou na sua conta desde a última visita".into(),
            Why::Wished(e) => format!("Está nos seus desejos e em banner{}", until(e)),
            Why::Debut => "Estreia no jogo".into(),
            Why::Banner(e) => format!("Em banner agora{}", until(e)),
            Why::Soon(t) => format!("Banner marcado para {}", feats::ddmm(t)),
            Why::Rising(n) => format!("Ganhou {} desde o último sync", super::plural(n.max(0) as usize, "guia", "guias")),
            Why::Recent => "A última ficha que você abriu".into(),
            Why::Newest => "A chegada mais recente da biblioteca".into(),
            Why::Guide(g) => graph.and_then(|x| x.groups.get(g)).map_or_else(String::new, |x| format!("Estrela-guia de {} · {}", x.2, super::plural(x.1.len(), "estrela", "estrelas"))),
            Why::Climbed => "Veio das suas convocações".into(),
        }
    }
}

/// O que há nos seus dados para cada motivo, na ordem em que valem.
#[derive(Clone, Default, Debug)]
pub(super) struct Motives {
    pub arrived: Vec<u32>,
    pub wished: Vec<(u32, Option<i64>)>,
    pub debut: Vec<u32>,
    pub banner: Vec<(u32, Option<i64>)>,
    pub soon: Vec<(u32, i64)>,
    pub rising: Vec<(u32, i32)>,
    pub recent: Option<u32>,
    pub newest: Option<u32>,
}

/// Quantos dos que mais ganharam guias são notícia.
const TOP_RISING: usize = 3;

/// O protagonista: o primeiro motivo com alguém. Empate muda a cada visita.
pub(super) fn choose(m: &Motives, visit: u32) -> Option<(u32, Why)> {
    fn turn<T: Copy>(v: &[T], visit: u32) -> Option<T> {
        (!v.is_empty()).then(|| v[visit as usize % v.len()])
    }
    turn(&m.arrived, visit)
        .map(|id| (id, Why::Arrived))
        .or_else(|| turn(&m.wished, visit).map(|(id, e)| (id, Why::Wished(e))))
        .or_else(|| turn(&m.debut, visit).map(|id| (id, Why::Debut)))
        .or_else(|| turn(&m.banner, visit).map(|(id, e)| (id, Why::Banner(e))))
        .or(m.recent.map(|id| (id, Why::Recent)))
        .or(m.newest.map(|id| (id, Why::Newest)))
}

fn motives(cx: &Ctx, lib: &Library, st: &SkyState, d: &feats::Data, debut: &[u32]) -> Motives {
    use tethys_sync::convene::When;
    let known = |id: &u32| lib.resonator(*id).is_some();
    let banner: Vec<(u32, Option<i64>)> = lib.resonators.iter().filter_map(|r| if let Some(When::Open(b)) = d.when(r) { Some((r.id, b.end)) } else { None }).collect();
    let mut soon: Vec<(u32, i64)> = lib.resonators.iter().filter_map(|r| if let Some(When::Next(b)) = d.when(r) { Some((r.id, b.start)) } else { None }).collect();
    soon.sort_by_key(|x| (x.1, x.0));
    let mut rising: Vec<(u32, i32)> = d.trend.iter().filter(|(id, n)| **n > 0 && known(id)).map(|(id, n)| (*id, *n)).collect();
    rising.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    rising.truncate(TOP_RISING);
    Motives {
        soon,
        rising,
        arrived: d.newcomers.iter().copied().filter(known).collect(),
        wished: banner.iter().copied().filter(|b| d.wishes.contains(&b.0) && !d.roster.has(b.0)).collect(),
        debut: fresh(cx, lib, debut).into_iter().filter(|id| !st.new_seen.contains(id)).collect(),
        banner,
        recent: cx.recent.iter().copied().find(known),
        newest: lib.resonators.iter().max_by_key(|r| r.source_order).map(|r| r.id),
    }
}

/// O que a agenda e a sua conta dizem agora, e quem estreia.
fn facts(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> (Arc<feats::Data>, Vec<u32>) {
    let d = feats::data(ctx, cx, lib);
    let tl = chrono::line(ctx, cx, lib, &d, &meta::history(ctx, cx, lib));
    let debut = tl.debut(&lib.resonators.iter().map(|r| (r.id, r.source_order, r.rarity)).collect::<Vec<_>>());
    (d, debut)
}

/// Todos os que têm um motivo, na ordem em que eles valem, cada um uma vez só.
fn everyone(m: &Motives) -> Vec<(u32, Why)> {
    let mut all: Vec<(u32, Why)> = m.arrived.iter().map(|id| (*id, Why::Arrived)).collect();
    all.extend(m.wished.iter().map(|(id, e)| (*id, Why::Wished(*e))));
    all.extend(m.debut.iter().map(|id| (*id, Why::Debut)));
    all.extend(m.banner.iter().map(|(id, e)| (*id, Why::Banner(*e))));
    all.extend(m.soon.iter().map(|(id, t)| (*id, Why::Soon(*t))));
    all.extend(m.rising.iter().map(|(id, n)| (*id, Why::Rising(*n))));
    all.extend(m.recent.map(|id| (id, Why::Recent)));
    all.extend(m.newest.map(|id| (id, Why::Newest)));
    once(all)
}

/// Cada pessoa uma vez, pelo primeiro motivo dela.
fn once(mut all: Vec<(u32, Why)>) -> Vec<(u32, Why)> {
    let mut seen = std::collections::HashSet::new();
    all.retain(|x| seen.insert(x.0));
    all
}

/// Quem se alterna no descanso (`rest`): quem tem um motivo e, depois, a estrela-guia de cada constelação.
/// Na Linha do tempo, de quem chegou por último para trás; em Convocações, quem subiu, na ordem em que
/// veio. Só entra quem está à vista.
pub(super) fn parade(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &SkyState) -> Vec<(u32, Why)> {
    let (d, debut) = facts(ctx, cx, lib);
    let groups = st.graph.as_ref().map(|g| g.groups.as_slice()).unwrap_or_default();
    let mode = if st.in_galaxy() { Mode::Synergy } else { st.mode };
    let mut all = if mode == Mode::Summit {
        summit::cached(ctx, cx, lib).all.iter().filter(|c| c.first).filter_map(|c| Some((c.id?, Why::Climbed))).collect()
    } else {
        let mut v = everyone(&motives(cx, lib, st, &d, &debut));
        v.extend(groups.iter().enumerate().map(|(g, x)| (x.0, Why::Guide(g))));
        once(v)
    };
    let eaten = |id: u32| groups.iter().any(|x| st.eaten.contains(&x.2) && x.1.contains(&id));
    all.retain(|(id, _)| there(lib, st, *id) && !eaten(*id));
    if mode == Mode::Timeline {
        all.sort_by_key(|x| std::cmp::Reverse(lib.resonator(x.0).map(|r| r.source_order)));
    }
    all
}

/// As notícias do Céu vivo (`ambience`): os mesmos motivos, menos a última ficha aberta, que você já sabe.
/// Na Galáxia não há constelações, e por isso ninguém é apresentado como a guia de uma.
pub(super) fn news(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &SkyState) -> Vec<(u32, Why)> {
    let mut all = parade(ctx, cx, lib, st);
    all.retain(|x| x.1 != Why::Recent && !(st.in_galaxy() && matches!(x.1, Why::Guide(_))));
    all
}

/// No céu de agora: não está no buraco negro, nem apagado por um filtro, nem ainda por chegar.
fn there(lib: &Library, st: &SkyState, id: u32) -> bool {
    !st.absent.contains(&id) && !st.swallowed.contains(&id) && lib.resonator(id).is_some_and(|r| !st.hidden.contains(&r.element_id) && (st.rarity == 0 || r.rarity == st.rarity))
}

// ---------------------------------------------------------------------------
// Em cena
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Fig {
    look: Look,
    /// 0 = o retrato na estrela; 1 = o aro aberto.
    k: f32,
    /// Quanto da arte de corpo já apareceu: ela espera a imagem chegar, e até lá fica o retrato.
    up: f32,
    dur: f32,
    /// Quanto ela está em cena de fato (1), e não só de passagem sob o mouse (0): abre o aro grande, as
    /// vizinhas dão lugar e a legenda aparece.
    firm: f32,
    /// Raio do retrato na estrela, de onde o aro cresce.
    face: f32,
    /// Raio do aro no último quadro.
    r: f32,
    /// Onde a estrela estava no último quadro (de onde ela se fecha).
    at: Option<Pos2>,
    /// Por que o Céu a escolheu, se foi ele.
    why: Option<Why>,
}

/// Quem volta da ficha: o ícone, de onde estava lá até a estrela, ou a arte de corpo (`art`), até o meio do
/// sistema. Há quanto tempo voa e o raio do retrato no mapa.
#[derive(Clone, Copy)]
struct Air {
    id: u32,
    from: Rect,
    art: Option<Frame>,
    run: f32,
    face: f32,
}

/// De onde se volta: a ficha de quem, e onde estavam nela o ícone e a arte de corpo (se à vista).
#[derive(Clone, Copy)]
pub(super) struct Home {
    pub id: u32,
    pub icon: Option<Rect>,
    pub art: Option<Frame>,
}

/// A pessoa no meio do sistema dela: o centro dos anéis, a unidade deles, os raios da primeira órbita,
/// quanto o sistema já se montou e quanto da figura se vê (de muito perto ela dá lugar aos planetas).
#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub at: Pos2,
    pub u: f32,
    pub orbit: Vec2,
    pub w: f32,
    pub alpha: f32,
}

impl Stand {
    /// A silhueta: onde o clique é na pessoa, e o que passa atrás dela não se vê.
    pub fn covers(&self, q: Pos2) -> bool {
        let c = self.at - vec2(0.0, (WAIST - 0.5) * TALL * self.u);
        let d = (q - c) / vec2(TALL * 0.17 * self.u, TALL * 0.46 * self.u);
        self.alpha > 0.5 && d.x.abs().powi(3) + d.y.abs().powi(3) < 1.0
    }
    /// O rosto: de onde o ícone sai para a ficha.
    fn head(&self) -> Rect {
        figure::disc(self.at - vec2(0.0, TALL * (WAIST - HEAD.0) * self.u), TALL * HEAD.1 * self.u)
    }

    /// A cena viva dela, com o rosto no lugar do da figura. Ela se abre do aro (`ring`, o raio dele) numa
    /// íris de borda larga: no meio é a cena, e os planetas dos lados ficam na noite.
    pub fn shot(&self, area: Rect, ring: f32) -> Shot {
        let tall = TALL * 1.5 * self.u;
        let open = smooth(self.w);
        let mut shot = Shot::full(area, self.head().center(), tall);
        shot.iris = self.at.lerp(shot.face, 0.35 * open);
        shot.open = egui::lerp(ring * (1.0 - open)..=1.02 * tall, open);
        shot.feather = egui::lerp(0.35..=0.80, open);
        shot.veil = Veil { dim: 0.10 + 0.45 * (1.0 - self.alpha), foot: 0.90 * open, from: 0.56, ..Veil::NONE };
        shot
    }
}

/// Um aro aberto no mapa: de quem é, o raio dele agora e quanto as vizinhas cedem (0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Port {
    pub id: u32,
    pub r: f32,
    pub room: f32,
}

#[derive(Clone)]
pub(super) struct Cast {
    /// Quem está em cena abre um aro (desliga no menu do Céu).
    pub on: bool,
    now: Option<Fig>,
    old: Option<Fig>,
    /// O protagonista desta visita, enquanto ninguém o dispensa.
    lead: Option<(u32, Why)>,
    /// Entrou agora: falta escolher o protagonista (a biblioteca pode demorar a chegar).
    choosing: bool,
    /// Voltou da ficha de alguém.
    home: Option<Home>,
    air: Option<Air>,
    /// O aro que se fecha não dá lugar a ninguém: ele vai devagar.
    soft: bool,
    /// Já esteve dentro do sistema de quem está em foco: ao sair dele, a pessoa volta ao céu.
    deep: bool,
    /// Onde está o rosto de quem está de pé no sistema, neste quadro.
    head: Option<Rect>,
    /// A figura já foi desenhada neste quadro (no meio do sistema, entre os anéis).
    painted: bool,
    /// Raio do aro aberto nesta tela e o quanto a figura acompanha o mouse.
    full: f32,
    lean: Vec2,
    /// Onde a legenda respondeu ao mouse no último quadro.
    plate: Option<Rect>,
    /// Visitas ao Céu e o dia (desde 1970) da última abertura por extenso.
    pub visit: u32,
    pub day: u32,
}

impl Default for Cast {
    fn default() -> Self {
        Self { on: true, now: None, old: None, lead: None, choosing: false, home: None, air: None, soft: false, deep: false, head: None, painted: false, full: 42.0, lean: Vec2::ZERO, plate: None, visit: 0, day: 0 }
    }
}

impl Cast {
    /// O quanto quem está no meio do sistema acompanha o mouse (-1 a 1 em cada eixo).
    pub fn lean(&self) -> Vec2 {
        self.lean
    }
    /// O Céu abriu. `from` = a ficha de onde se volta.
    pub fn enter(&mut self, from: Option<Home>) {
        self.old = None;
        self.now = None;
        self.air = None;
        self.home = from;
        self.choosing = self.home.is_none();
        self.lead = None;
        if self.choosing {
            self.visit = self.visit.wrapping_add(1);
        }
    }
    /// O ícone está vindo da ficha.
    pub fn landing(&self) -> bool {
        self.home.is_some() || self.air.is_some()
    }
    /// De quem é o ícone que ainda voa: até ele chegar, a estrela é só a luz.
    pub fn arriving(&self) -> Option<u32> {
        self.home.map(|h| h.id).or(self.air.filter(|a| figure::away(a.run)).map(|a| a.id))
    }
    /// Quem está em cena.
    pub fn id(&self) -> Option<u32> {
        self.now.as_ref().map(|f| f.look.id)
    }
    pub fn lead(&self) -> Option<u32> {
        self.lead.map(|l| l.0)
    }
    /// O descanso diz quem é a pessoa da vez (ou que a de agora volta para a estrela).
    pub fn star(&mut self, who: Option<(u32, Why)>) {
        self.lead = who;
    }
    /// Os aros abertos: o de quem está em cena e o que está se fechando.
    pub fn ports(&self) -> impl Iterator<Item = Port> + '_ {
        self.now.iter().chain(&self.old).filter(|f| f.k > 0.0).map(|f| Port { id: f.look.id, r: f.r, room: f.firm * figure::smooth(f.k / 0.6) })
    }
    /// De quem é o aro aberto, se `q` está nele.
    pub fn over(&self, q: Pos2) -> Option<u32> {
        let f = self.now.as_ref().filter(|f| f.k > 0.6 && f.firm > 0.5)?;
        (q.distance(f.at?) <= f.r + 2.0).then_some(f.look.id)
    }
    /// O mesmo, contando a legenda (o nome e os botões): rolar ali também é ir até ela.
    pub fn near(&self, q: Pos2) -> Option<u32> {
        self.over(q).or(self.now.as_ref().filter(|_| self.plate.is_some_and(|r| r.contains(q))).map(|f| f.look.id))
    }
    /// A legenda já diz o nome dela: o mapa não o escreve de novo.
    pub fn named(&self, id: u32) -> bool {
        let closing = self.old.iter().filter(|f| self.soft && f.k > 0.4);
        self.now.iter().chain(closing).any(|f| f.look.id == id && f.firm > 0.5)
    }
    /// O mapa diz o raio do retrato de alguém neste quadro.
    pub fn measure(&mut self, id: u32, r: f32) {
        if let Some(a) = self.air.as_mut().filter(|a| a.id == id) {
            a.face = r;
        }
        for f in self.now.iter_mut().chain(&mut self.old).filter(|f| f.look.id == id) {
            f.face = r;
        }
    }
}

/// O lugar de uma vizinha com o aro de `port` aberto em `at`: quem estava perto vai para mais longe, na
/// mesma direção, e quem já estava longe não se mexe. Para baixo cabe a legenda.
pub(super) fn apart(q: Pos2, at: Pos2, port: Port) -> Pos2 {
    let d = q - at;
    let span = vec2(port.r * 1.5 + 16.0, if d.y < 0.0 { port.r * 1.2 + 16.0 } else { port.r + PLATE + 12.0 });
    let n = (d / span).length();
    if !(1e-3..2.0).contains(&n) || port.room <= 0.0 {
        return q;
    }
    q + d * ((1.0 + n / 2.0) / n - 1.0) * port.room
}

/// Passa um pouco do lugar e volta.
fn spring(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * x.powi(3) + 1.4 * x.powi(2)
}

/// Antes do mapa: decide quem está em cena e anda o aro.
pub(super) fn update(ui: &egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, area: Rect) {
    let ctx = ui.ctx();
    let reduced = theme::reduced(ctx);
    let dt = ui.input(|i| i.unstable_dt.min(0.05));
    let look = |id: u32| lib.resonator(id).and_then(|r| figure::look(cx.store, lib, r));
    let now = ui.input(|i| i.time);
    st.cast.head = None;

    // --- Saiu do sistema de alguém: nada pede que o aro fique aberto ---
    if st.sys.w > 0.5 {
        st.cast.deep = true;
    } else if st.cast.deep && st.sys.w <= 0.0 && (!st.in_galaxy() || st.fib.zoom_target() <= fib::FOCUS_ZOOM * 1.3) {
        st.cast.deep = false;
        let held = st.details || st.tour.is_some() || st.astro.is_some() || st.feats.picking.is_some() || st.feats.compare.is_some();
        if !held {
            st.select(None, now);
        }
    }

    // --- O protagonista desta visita ---
    let mut first = None;
    if st.cast.choosing && st.rest.is_none() {
        st.cast.choosing = false;
        let (d, debut) = facts(ctx, cx, lib);
        st.cast.lead = choose(&motives(cx, lib, st, &d, &debut), st.cast.visit).filter(|_| st.cast.on);
        let today = (crate::views::convene::now_unix() / 86_400) as u32;
        let long = st.cast.day != today || st.cast.lead.is_some_and(|l| l.1 == Why::Arrived);
        st.cast.day = today;
        first = Some(if long { OPEN_LONG } else { OPEN });
    }
    if let Some((id, _)) = st.cast.lead {
        // Rolar em cima do protagonista é ir até ele; qualquer gesto fora dele o devolve ao céu.
        let (at, wheel) = ui.input(|i| (i.pointer.hover_pos(), i.smooth_scroll_delta.y > 0.0));
        if wheel && at.and_then(|q| st.cast.over(q)) == Some(id) && st.sel.is_none() {
            st.sel = Some(id);
        }
        if st.sel.is_some() || !st.cast.on || poked(ui, &st.cast) {
            st.cast.lead = None;
        }
    }

    // --- Quem deveria estar em cena ---
    // No sistema, a pessoa do meio; na constelação, quem você escolheu nela ou quem está sob o mouse.
    let scene = st.alt.w;
    let kin = |id: u32| st.alt.g.zip(st.graph.as_ref()).is_some_and(|(g, gr)| gr.groups.get(g).is_some_and(|x| x.1.contains(&id)));
    let sure = st.sys.id.filter(|_| st.sys.w > 0.0).or(st.sel.filter(|id| scene < 0.5 || kin(*id)));
    // No descanso o mouse não conta: a vez é de quem ele escolheu.
    let resting = st.rest.is_some();
    let passing = st.alt.who.filter(|_| scene > 0.0 && sure.is_none() && !resting);
    // Quem está no buraco negro, ou apagado pelo filtro, não abre aro nenhum.
    // Nem quem o arranjo apagou (em Convocações, quem ainda não subiu): um aro que ninguém vê ainda
    // empurraria as vizinhas.
    let seen = |id: &u32| st.mode == Mode::Synergy || st.last_look.get(id).is_none_or(|l| l.a > 0.25);
    // Com as estrelas viajando para a Galáxia (ou de volta), o aro espera cada uma chegar.
    let trip = matches!(st.fib.stage, fib::Stage::In(..) | fib::Stage::Out(..));
    // Em Convocações o quadro é da sua conta: ninguém abre nele sem você escolher (no descanso, só quem
    // subiu).
    let summit = st.mode == Mode::Summit && !st.in_galaxy();
    let lead = st.cast.lead().filter(|_| !summit || resting);
    let want = sure.or(passing).or(lead).filter(|id| st.cast.on && !trip && seen(id) && there(lib, st, *id));
    let firm = f32::from(passing.is_none());
    // Quem só está de passagem se abre com a roda; os outros, com o tempo.
    let top = if passing.is_some() { st.alt.dust() } else { 1.0 };
    let side = area.size().min_elem();
    // No descanso o aro cresce: é para ser visto de longe. (Em Convocações ele cobriria as colunas do lado.)
    let far = ctx.animate_bool_with_time(egui::Id::unique("sky_rest_ring"), resting && !summit, if reduced { 0.0 } else { 0.9 });
    let usual = (side * 0.052).clamp(34.0, 52.0) * (1.0 + 0.15 * scene);
    st.cast.full = usual * (1.0 + 0.6 * figure::smooth(far));
    let new = |look: Look, k: f32, dur: f32| Fig { look, k, up: k, dur, firm, face: 12.0, r: 12.0, at: None, why: None };
    if let Some(h) = st.cast.home.take() {
        // De volta para dentro do sistema: a pessoa já está de pé nele, e é a arte de corpo (ou a cena viva)
        // que volta. O ícone fica na ficha: voando até o rosto, seria ela duas vezes.
        let inside = want == Some(h.id) && st.sys.w > 0.5;
        if want == Some(h.id) {
            st.cast.now = look(h.id).map(|look| new(look, 1.0, OPEN));
        }
        let art = h.art.filter(|_| inside && st.cast.now.as_ref().is_some_and(|f| f.look.body));
        st.cast.air = h.icon.filter(|_| !reduced && (!inside || art.is_some())).map(|from| Air { id: h.id, from, art, run: 0.0, face: 12.0 });
    }
    if let Some(a) = st.cast.air.as_mut() {
        a.run += dt;
        ctx.request_repaint();
    }
    if st.cast.id() != want {
        let leaving = st.cast.now.take();
        let again = st.cast.old.take_if(|o| Some(o.look.id) == want);
        st.cast.now = again.or_else(|| want.and_then(look).map(|look| new(look, 0.0, first.unwrap_or(if resting { OPEN_LONG } else { OPEN }))));
        if let Some(f) = leaving.filter(|f| f.k > 0.0) {
            st.cast.soft = want.is_none() && f.firm > 0.5;
            st.cast.old = Some(f);
        }
        st.cast.soft &= want.is_none();
    }
    let lead = st.cast.lead;
    if let Some(f) = st.cast.now.as_mut() {
        f.why = lead.filter(|l| l.0 == f.look.id).map(|l| l.1);
    }

    // O ícone que voa até a ficha é o retrato grande: ele já precisa estar aqui quando você a abrir.
    if let Some(face) = st.cast.id().or(st.sel).and_then(|id| face(cx, lib, id)) {
        crate::assets::texture(ctx, &face, Vec2::splat((st.cast.full * 2.0).max(112.0)), crate::assets::Fit::Cover);
    }

    // --- O tempo do aro ---
    let fast = if reduced { 0.15 } else { f32::INFINITY };
    // A arte de corpo já vem vindo com o aro aberto: chegando perto, ela está pronta.
    let tall = TALL * rings::unit(area) * system::LAND;
    if let Some(f) = st.cast.now.as_mut() {
        if f.k < top {
            f.k = (f.k + dt / f.dur.min(fast)).min(top);
            ctx.request_repaint();
        } else if f.k > top {
            f.k = (f.k - dt / CLOSE.min(fast)).max(top);
            ctx.request_repaint();
        }
        // A imagem chegando avisa sozinha.
        if f.up < 1.0 && f.k >= top && f.look.body && figure::ready(ctx, &f.look, tall) {
            f.up = (f.up + dt / 0.3).min(1.0);
            ctx.request_repaint();
        }
        if f.firm != firm {
            f.firm += (firm - f.firm).clamp(-dt / 0.35, dt / 0.35);
            ctx.request_repaint();
        }
    }
    let shut = if st.cast.soft { CLOSE_SOFT } else { CLOSE };
    if let Some(o) = st.cast.old.as_mut() {
        o.k -= dt / shut.min(fast);
        ctx.request_repaint();
        if o.k <= 0.0 {
            // A pessoa voltou para dentro: a estrela responde.
            if st.cast.soft {
                st.ripple = Some((o.look.id, now));
            }
            st.cast.old = None;
        }
    }
    for f in st.cast.now.iter_mut().chain(&mut st.cast.old) {
        // De passagem, o aro é pouco maior que o retrato: as outras continuam no lugar.
        // Perto da borda do quadro ele não cresce além do tamanho de sempre.
        let room = f.at.or_else(|| handoff::star_at(ctx, f.look.id)).map_or(f32::INFINITY, |q| (q.x - area.left()).min(area.right() - q.x) - 16.0);
        let to = egui::lerp(f.face * 1.35..=st.cast.full.min(room.max(usual)), figure::smooth(f.firm));
        let e = if reduced { 1.0 } else { spring(f.k / 0.55) };
        f.r = (f.face + (to - f.face) * e).max(1.0);
    }

    // --- A profundidade: a figura acompanha o mouse de leve ---
    let to = match (st.cast.now.as_ref().and_then(|f| f.at), ui.input(|i| i.pointer.hover_pos())) {
        (Some(at), Some(q)) if !reduced => ((q - at) / (area.size() * 0.5)).clamp(-Vec2::splat(1.0), Vec2::splat(1.0)),
        _ => Vec2::ZERO,
    };
    let gap = to - st.cast.lean;
    if gap.length() > 0.01 {
        st.cast.lean += gap * (1.0 - (-dt * 8.0).exp());
        if st.cast.now.is_some() {
            ctx.request_repaint();
        }
    }
}

/// Um gesto fora do aro: o protagonista volta para o céu.
fn poked(ui: &egui::Ui, cast: &Cast) -> bool {
    ui.input(|i| {
        let away = |q: Pos2| cast.over(q).is_none() && !cast.plate.is_some_and(|r| r.contains(q));
        let press = i.pointer.any_pressed() && i.pointer.interact_pos().is_none_or(away);
        let key = i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, key, .. } if !matches!(key, egui::Key::Enter | egui::Key::Tab)));
        press || key || i.smooth_scroll_delta != Vec2::ZERO || (i.zoom_delta() - 1.0).abs() > 1e-3
    })
}

// ---------------------------------------------------------------------------
// O aro
// ---------------------------------------------------------------------------

/// O que o aro diz: você tem (e até que sequência, se o histórico conta) ou não tem.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mark {
    Unknown,
    Missing,
    Have(Option<u32>),
}

fn mark(ui: &egui::Ui, cx: &Ctx, lib: &Library, id: u32) -> Mark {
    let d = feats::data(ui.ctx(), cx, lib);
    match (d.known(), d.roster.has(id)) {
        (false, _) => Mark::Unknown,
        (true, false) => Mark::Missing,
        (true, true) => Mark::Have(d.roster.sequence(id)),
    }
}

/// O contorno do aro, só a metade de trás (`front` = falso) ou a da frente: seis pedaços, um por nó da
/// sequência, de cima no sentido do relógio. `grow` = quanto já se fechou, de baixo para cima.
#[allow(clippy::too_many_arguments)]
fn arcs(p: &egui::Painter, at: Pos2, rad: Vec2, mark: Mark, col: Color32, grow: f32, a: f32, front: bool) {
    let whole = matches!(mark, Mark::Unknown | Mark::Have(None));
    let (n, gap) = if whole { (1, 0.0) } else { (6, 0.055) };
    let step = TAU / n as f32;
    let steps = 72 / n;
    for s in 0..n {
        let lit = matches!(mark, Mark::Have(Some(sq)) if (s as u32) < sq);
        let stroke = match mark {
            Mark::Missing => Stroke::new(1.4, with_alpha(mix(MUTED, col, 0.3), 0.6 * a)),
            _ if lit => Stroke::new(3.2, with_alpha(mix(col, STAR, 0.55), a)),
            _ => Stroke::new(if whole { 2.0 } else { 1.8 }, with_alpha(col, if whole { 0.95 } else { 0.55 } * a)),
        };
        let mut run: Vec<Pos2> = vec![];
        for j in 0..=steps {
            let x = -FRAC_PI_2 + s as f32 * step + gap + (step - 2.0 * gap) * j as f32 / steps as f32;
            let (sin, cos) = x.sin_cos();
            // Do pé do aro, os dois braços sobem até se encontrar em cima.
            let from_foot = ((x - FRAC_PI_2 + PI).rem_euclid(TAU) - PI).abs();
            if (if front { sin >= -1e-3 } else { sin <= 1e-3 }) && from_foot <= PI * grow + 1e-3 {
                run.push(at + vec2(cos * rad.x, sin * rad.y));
            } else if !run.is_empty() {
                p.add(egui::Shape::line(std::mem::take(&mut run), stroke));
            }
        }
        if run.len() > 1 {
            p.add(egui::Shape::line(run, stroke));
        }
    }
}

/// O retrato redondo, igual ao avatar da ficha (o contorno é de quem chama).
fn icon(p: &egui::Painter, face: Option<&str>, at: Rect, a: f32) {
    p.circle_filled(at.center(), at.width() / 2.0, with_alpha(CONTROL, a));
    if let Some(face) = face {
        paint_round_image(p.ctx(), p, face, at, with_alpha(Color32::WHITE, a));
    }
}

/// Um aro aberto, com o retrato dentro. `air` = a arte de corpo que ainda vem da ficha, e quanto dela já
/// chegou. `scene` = quanto da cena viva já se vê: ela toma o lugar da arte e do retrato. Devolve onde a
/// figura está de pé, quando ela aparece.
fn portal(p: &egui::Painter, f: &mut Fig, at: Pos2, mark: Mark, stand: Option<Stand>, air: Option<(Frame, f32)>, scene: f32) -> Option<Frame> {
    let reduced = theme::reduced(p.ctx());
    f.at = Some(at);
    let (r, k, look) = (f.r, f.k, &f.look);
    let (grow, shown) = if reduced { (1.0, k) } else { (figure::smooth(k / 0.55), figure::smooth(k / 0.25)) };
    // Chegando ao sistema, o aro deita até virar a primeira órbita, e do rosto cresce a pessoa de pé.
    let w = stand.map_or(0.0, |s| s.w);
    let e = figure::smooth(w * 1.4);
    let rad = stand.map_or(Vec2::splat(r), |s| Vec2::splat(r) + (s.orbit - Vec2::splat(r)) * e);
    let ring = shown * (1.0 - figure::smooth(w / 0.6));
    let disc = figure::disc(at, (r - GAP * shown).max(1.0));
    let body = if look.body && stand.is_some() { figure::smooth(e / 0.45) * f.up } else { 0.0 };

    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    radial(p, at, Vec2::splat(1.8 * r), with_alpha(night, 0.6 * ring));
    arcs(p, at, rad, mark, look.color, grow, ring, false);
    let mut out = None;
    if let Some(s) = stand.filter(|_| body > 0.0) {
        let size = look.sized(TALL * s.u);
        let place = Frame::face(look, disc, HEAD).towards(Frame::standing(Rect::from_min_size(s.at - vec2(size.x * 0.5, size.y * WAIST), size)), e);
        let (frame, a) = air.map_or((place, body * s.alpha), |(from, x)| {
            let now = from.towards(place, glide(x));
            if scene < 0.5 {
                figure::hold(p.ctx(), &from, &now);
            }
            (now, egui::lerp(1.0..=body * s.alpha, x))
        });
        figure::paint(p, look, frame, a * (1.0 - scene));
        out = (w > 0.5 && scene < 0.5).then_some(frame);
    }
    if body < 1.0 && air.is_none() {
        // O rosto do aro vai até onde fica o da figura e se apaga nele; sem arte de corpo, fica no meio.
        let to = stand.map_or(disc, |s| if look.body { s.head() } else { figure::disc(s.at, 1.9 * s.u) });
        let at = Rect::from_min_max(disc.min.lerp(to.min, e), disc.max.lerp(to.max, e));
        icon(p, look.face.as_deref(), at, shown * (1.0 - body) * stand.map_or(1.0, |s| s.alpha) * (1.0 - scene * e));
    }
    arcs(p, at, rad, mark, look.color, grow, ring, true);
    out
}

/// A pessoa no meio do sistema, entre a metade de trás e a da frente dos anéis. Falso = não há quem
/// desenhar (a opção desligada): os anéis põem o retrato no lugar. `scene` = quanto da cena viva se vê.
#[allow(clippy::too_many_arguments)]
pub(super) fn stand(ui: &egui::Ui, p: &egui::Painter, cx: &Ctx, lib: &Library, st: &mut SkyState, id: u32, stand: Stand, scene: f32) -> bool {
    // O ícone sai do rosto dela; antes de o sistema se montar, do aro.
    let k = figure::smooth(stand.w * 1.4);
    let ring = figure::disc(stand.at, st.cast.now.as_ref().map_or(stand.u * 1.5, |f| f.r));
    let head = Rect::from_min_max(ring.min.lerp(stand.head().min, k), ring.max.lerp(stand.head().max, k));
    st.cast.head = Some(head);
    figure::seat(p.ctx(), id, head);
    let air = st.cast.air.filter(|a| a.id == id).and_then(|a| Some((a.art?, (a.run / HERO).min(1.0))));
    let Some(f) = st.cast.now.as_mut().filter(|f| f.look.id == id) else { return false };
    st.cast.painted = true;
    // O retrato não se vê aqui dentro, mas volta a aparecer na saída: sem isto ele seria descartado.
    if let Some(face) = &f.look.face {
        crate::assets::texture(p.ctx(), face, Vec2::splat(2.0 * st.cast.full), crate::assets::Fit::Cover);
    }
    // Daqui, quem voa até a ficha é a figura inteira; com a cena viva, é ela que viaja, e o ícone sai do rosto.
    if let Some(at) = portal(p, f, stand.at, mark(ui, cx, lib, id), Some(stand), air, scene) {
        figure::seat_art(p.ctx(), id, at);
    }
    true
}

/// O retrato do avatar da ficha de alguém.
fn face(cx: &Ctx, lib: &Library, id: u32) -> Option<String> {
    let face = cx.store.detail(id).and_then(|d| d.art.portrait.clone()).or(lib.resonator(id)?.icon.clone())?;
    Some(cx.store.asset_uri(&face))
}

/// O ícone voltando da ficha, por cima de tudo, até a estrela (ou o rosto de quem está no sistema).
fn fly_home(ui: &egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, now: f64) {
    let Some(a) = st.cast.air else { return };
    let ctx = ui.ctx();
    // A arte de corpo é o próprio sistema que desenha, entre os anéis.
    if a.art.is_some() {
        st.cast.air = st.cast.air.filter(|a| a.run < HERO && st.sys.w > 0.5);
        return;
    }
    let to = st.cast.head.filter(|_| st.sys.id == Some(a.id) && st.sys.w > 0.5).or(handoff::star_at(ctx, a.id).map(|q| figure::disc(q, a.face)));
    let Some((r, res)) = to.and_then(|to| figure::back(a.from, to, a.run)).zip(lib.resonator(a.id)) else {
        // Pousou: a estrela responde.
        st.cast.air = None;
        st.ripple = Some((a.id, now));
        ctx.request_repaint();
        return;
    };
    let (r, alpha) = r;
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("sky_fly_home")));
    let col = element_color(&element_key(lib, res));
    icon(&p, face(cx, lib, a.id).as_deref(), r, alpha);
    p.circle_stroke(r.center(), r.width() / 2.0, Stroke::new(2.0, with_alpha(col, alpha)));
}

/// Depois do mapa: o aro que se fecha, o de quem está em cena e a legenda dele. `bare` = sem legenda (a
/// captura do céu). Devolve o lugar da legenda.
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, now: f64, bare: bool) -> Option<Rect> {
    let ctx = ui.ctx().clone();
    let p = ui.painter_at(area);
    st.cast.plate = None;
    if st.sys.w <= 0.001 {
        // Voltou da ficha para o mapa: a cena se fecha na estrela dela.
        crate::scene::home(&p, "ceu", area, |id| handoff::star_at(&ctx, id));
        // Sem cena, é a própria página que se fecha nela.
        if let Some(id) = crate::shutter::leaving(&ctx).filter(|id| crate::scene::presence(&ctx, *id) < 0.5) {
            if let Some(at) = handoff::star_at(&ctx, id) {
                crate::shutter::into(&ctx, crate::shutter::Hole::disc(at, 16.0, 12.0));
            }
        }
    }
    if let Some(o) = st.cast.old.as_mut() {
        if let Some(at) = handoff::star_at(&ctx, o.look.id).or(o.at) {
            portal(&p, o, at, mark(ui, cx, lib, o.look.id), None, None, 0.0);
        }
    }
    fly_home(ui, cx, lib, st, now);
    let painted = std::mem::take(&mut st.cast.painted);
    let resting = st.rest.is_some();
    let Some(f) = st.cast.now.as_mut() else {
        // Ninguém fica em cena: a legenda some com o aro dela.
        let o = st.cast.old.as_ref().filter(|o| st.cast.soft && !bare && st.sys.w <= 0.0 && o.firm > 0.5);
        if let Some((o, at)) = o.and_then(|o| Some((o.clone(), o.at?))) {
            if let Some(r) = lib.resonator(o.look.id) {
                legend(ui, cx, lib, st, r, o.look.color, at, o.r, area, figure::smooth((o.k - 0.45) / 0.55), now, o.why, if resting { Plate::Rest } else { Plate::Closing });
            }
        }
        return None;
    };
    if !painted {
        let at = handoff::star_at(&ctx, f.look.id)?;
        portal(&p, f, at, mark(ui, cx, lib, f.look.id), None, None, 0.0);
        figure::seat(&ctx, f.look.id, figure::disc(at, f.r - GAP));
    }
    // No sistema, o nome e o que fazer estão junto dos anéis.
    if bare || st.sys.w > 0.3 || f.firm < 0.5 {
        return None;
    }
    let (id, col, at, r) = (f.look.id, f.look.color, f.at?, f.r);
    let a = figure::smooth((f.k - 0.55) / 0.45) * (f.firm * 2.0 - 1.0) * (1.0 - figure::smooth(st.sys.w / 0.3));
    let why = f.why;
    let r_ = lib.resonator(id)?;
    let plate = legend(ui, cx, lib, st, r_, col, at, r, area, a, now, why, if resting { Plate::Rest } else { Plate::Live });
    st.cast.plate = Some(plate);
    Some(plate)
}

/// Como a legenda aparece: com os botões; a de um aro que se fecha, que só some; e a do descanso, maior e
/// sem botões.
#[derive(Clone, Copy, PartialEq)]
enum Plate {
    Live,
    Closing,
    Rest,
}

/// Junto do aro: o nome, por que ela está ali (ou de onde é e se você tem) e o que dá para fazer.
#[allow(clippy::too_many_arguments)]
fn legend(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, r: &Resonator, col: Color32, at: Pos2, ring: f32, area: Rect, a: f32, now: f64, why: Option<Why>, how: Plate) -> Rect {
    let compact = theme::compact(ui.ctx());
    let p = ui.painter_at(area);
    // Em Convocações, o que se quer saber é o quanto custou.
    let cost = (st.mode == Mode::Summit && !st.in_galaxy()).then(|| summit::cached(ui.ctx(), cx, lib)).and_then(|s| s.all.iter().find(|c| c.first && c.id == Some(r.id)).map(summit::story));
    let what = match (cost, why) {
        (Some(cost), _) => cost,
        (None, Some(why)) => why.text(st.graph.as_deref()),
        (None, None) => {
            let el = element(lib, r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
            let home = st.graph.as_ref().and_then(|g| g.groups.iter().find(|x| x.1.contains(&r.id))).map(|x| format!(" · {}", x.2)).unwrap_or_default();
            let have = match mark(ui, cx, lib, r.id) {
                Mark::Unknown => String::new(),
                Mark::Missing => " · você não tem".into(),
                Mark::Have(Some(s)) => format!(" · você tem, S{s}"),
                Mark::Have(None) => " · você tem".into(),
            };
            format!("{el} · {}★{home}{have}", r.rarity)
        }
    };
    let rest = how == Plate::Rest;
    let name = p.layout_no_wrap(loc(&r.name).to_owned(), FontId::new(if rest { 34.0 } else { 22.0 }, theme::display()), STAR);
    let sub = p.layout_no_wrap(what, FontId::proportional(if rest { FS_BODY } else { FS_LABEL }), mix(TEXT, col, 0.35));
    let (bh, gap) = (if rest { 0.0 } else if compact { 36.0 } else { 28.0 }, 6.0);
    let labels: &[(&str, f32)] = if rest { &[] } else { &[("Abrir ficha", 98.0), ("Detalhes", 78.0)] };
    let bw: f32 = labels.iter().map(|l| l.1).sum::<f32>() + gap;
    let size = vec2(name.size().x.max(sub.size().x).max(bw) + 16.0, name.size().y + sub.size().y + bh + 14.0);
    // Embaixo do aro; sem espaço ali, do lado que tiver; numa tela estreita, em cima dele.
    let low = area.bottom() - if compact { 62.0 } else { 40.0 };
    let beside = ring * 1.15 + 10.0 + size.x;
    let (right, left) = (at.x + beside < area.right() - 8.0, at.x - beside > area.left() + 8.0);
    let c = if at.y + ring + size.y + 8.0 <= low {
        pos2(at.x, at.y + ring + 8.0 + size.y / 2.0)
    } else if right || left {
        pos2(at.x + (beside - size.x / 2.0) * if right { 1.0 } else { -1.0 }, (at.y + ring * 0.3).min(low - size.y / 2.0))
    } else {
        pos2(at.x, at.y - ring - 8.0 - size.y / 2.0)
    };
    let x = c.x.clamp(area.left() + 8.0 + size.x / 2.0, (area.right() - 8.0 - size.x / 2.0).max(area.left() + 8.0 + size.x / 2.0));
    let plate = Rect::from_center_size(pos2(x, c.y), size);
    if a <= 0.0 {
        return plate;
    }
    // Um clique entre os botões não é um clique no céu.
    let sense = if how == Plate::Live { Sense::click() } else { Sense::hover() };
    ui.interact(plate, egui::Id::unique("sky_plate_body"), sense);
    radial(&p, plate.center(), size * vec2(0.72, 0.85), with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.86 * a));
    let y = plate.top() + 6.0 * (1.0 - a);
    p.galley_with_override_text_color(pos2(x - name.size().x / 2.0, y), name.clone(), with_alpha(STAR, a));
    p.galley_with_override_text_color(pos2(x - sub.size().x / 2.0, y + name.size().y), sub, with_alpha(mix(TEXT, col, 0.35), a));
    let mut bx = x - bw / 2.0;
    for (j, (label, w)) in labels.iter().copied().enumerate() {
        let b = Rect::from_min_size(pos2(bx, plate.bottom() - bh), vec2(w, bh));
        bx += w + gap;
        let resp = ui.interact(b, egui::Id::unique(("sky_plate", j)), sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        if j == 0 {
            p.rect_filled(b, 8.0, with_alpha(STAR, (0.90 + 0.10 * hov) * a));
            p.text(b.center(), Align2::CENTER_CENTER, label, FontId::new(FS_CONTROL, theme::strong()), with_alpha(ON_SKY, a));
        } else {
            let on = st.details;
            p.rect(b, 8.0, with_alpha(mix(CONTROL, STAR, 0.08 * hov), 0.88 * a), Stroke::new(1.0, with_alpha(if on { SKY } else { LINE_STRONG }, a)), egui::StrokeKind::Inside);
            p.text(b.center(), Align2::CENTER_CENTER, label, FontId::proportional(FS_CONTROL), with_alpha(mix(TEXT, STAR, hov), a));
        }
        crate::motion::focus_ring(ui, &resp, b, 8);
        let (tip, key) = if j == 0 { (format!("Abrir a ficha de {}", loc(&r.name)), "Enter") } else { ("Relações, times e materiais".to_string(), "M") };
        if super::action_tip(resp, &tip, Some(key)).clicked() {
            if j == 0 {
                open_sheet(st, cx, r.id, now);
            } else {
                st.details = !st.details || st.sel != Some(r.id);
                st.select(Some(r.id), now);
            }
        }
    }
    plate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Motives {
        Motives { arrived: vec![1, 2], wished: vec![(3, Some(0))], debut: vec![4], banner: vec![(3, Some(0)), (5, None)], recent: Some(6), newest: Some(7), ..Default::default() }
    }

    #[test]
    fn vale_o_primeiro_motivo_que_existir() {
        let mut m = all();
        assert_eq!(choose(&m, 0), Some((1, Why::Arrived)));
        m.arrived.clear();
        assert_eq!(choose(&m, 0), Some((3, Why::Wished(Some(0)))));
        m.wished.clear();
        assert_eq!(choose(&m, 0), Some((4, Why::Debut)));
        m.debut.clear();
        assert_eq!(choose(&m, 0), Some((3, Why::Banner(Some(0)))));
        m.banner.clear();
        assert_eq!(choose(&m, 0), Some((6, Why::Recent)));
        m.recent = None;
        assert_eq!(choose(&m, 9), Some((7, Why::Newest)));
        assert_eq!(choose(&Motives::default(), 3), None, "biblioteca vazia não tem protagonista");
    }

    #[test]
    fn empate_muda_a_cada_visita() {
        let m = all();
        assert_ne!(choose(&m, 0), choose(&m, 1));
        assert_eq!(choose(&m, 0), choose(&m, 2));
    }

    #[test]
    fn no_descanso_cada_um_passa_uma_vez_pelo_primeiro_motivo() {
        let ids: Vec<u32> = everyone(&all()).iter().map(|x| x.0).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(everyone(&all())[2].1, Why::Wished(Some(0)), "quem está nos desejos e em banner entra pelo desejo");
        let more = everyone(&Motives { soon: vec![(5, 0), (8, 0)], rising: vec![(8, 2), (9, 3)], ..all() });
        assert_eq!(more.iter().map(|x| x.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 8, 9, 6, 7], "o que vem e quem sobe, antes das apresentações");
        assert_eq!(more[5].1, Why::Soon(0));
        assert!(everyone(&Motives::default()).is_empty());
    }

    #[test]
    fn o_motivo_diz_ate_quando() {
        assert_eq!(Why::Banner(Some(0)).text(None), "Em banner agora até 01/01");
        assert_eq!(Why::Banner(None).text(None), "Em banner agora");
        assert_eq!(Why::Soon(0).text(None), "Banner marcado para 01/01");
        assert_eq!(Why::Rising(1).text(None), "Ganhou 1 guia desde o último sync");
    }

    #[test]
    fn as_vizinhas_abrem_espaco_sem_trocar_de_lugar() {
        let at = pos2(500.0, 400.0);
        let port = Port { id: 1, r: 70.0, room: 1.0 };
        // De perto para longe, na mesma direção: ninguém ultrapassa ninguém, e longe nada muda.
        for dir in 0..16 {
            let d = Vec2::angled(dir as f32 / 16.0 * TAU);
            let far = |n: f32| apart(at + d * n, at, port).distance(at);
            assert!(far(20.0) > 70.0, "{dir}: quem estava embaixo do aro sai dele ({})", far(20.0));
            assert!((1..60).all(|n| far(n as f32 * 10.0 + 10.0) > far(n as f32 * 10.0)), "{dir}");
            assert!((far(700.0) - 700.0).abs() < 0.01);
        }
        assert_eq!(apart(at + vec2(30.0, 0.0), at, Port { room: 0.0, ..port }), at + vec2(30.0, 0.0), "de passagem ninguém se mexe");
    }

    #[test]
    fn o_aro_passa_do_lugar_e_volta() {
        assert!(spring(0.0).abs() < 1e-6 && (spring(1.0) - 1.0).abs() < 1e-6);
        assert!((0..100).map(|n| spring(n as f32 / 100.0)).fold(0.0, f32::max) > 1.02);
    }
}
