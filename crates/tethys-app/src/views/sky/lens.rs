//! As quatro lentes: uma pergunta por vez. Cada lente acende as camadas que respondem à pergunta dela,
//! escreve a resposta em uma linha embaixo dos botões e, na Galáxia, decide quem pesa.
//!
//! | Lente | Pergunta | Camadas |
//! |---|---|---|
//! | Times | Quem joga junto? | Sinergia, Equipe, Outros times |
//! | Meus | O que eu tenho? | Névoa, Meus times, Favoritos, Meteoros |
//! | Agora | O que está acontecendo? | Banners, Em alta |
//! | Preparo | O que preciso para montar? | Armas, Mesma build, Farm em comum, Cinturão |
//!
//! Constelações, Céu vivo, Buraco negro e Órbitas não são de lente nenhuma: são o próprio Céu. Cada
//! camada também liga e desliga sozinha, por cima da lente (ver `layers`), menos Constelações, que se
//! escolhe no seletor de cima.
//! Sem o dado que a pergunta pede, a lente diz o que falta e a Galáxia fica com os pesos dos guias.

use super::feats::Data;
use super::fib::Mass;
use super::*;
use tethys_sync::convene::{BannerKind, When};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Lens {
    None,
    #[default]
    Times,
    Mine,
    Now,
    Prep,
}

impl Lens {
    /// As que têm botão, na ordem da barra e da tecla L.
    pub const CHIPS: [Lens; 4] = [Lens::Times, Lens::Mine, Lens::Now, Lens::Prep];

    pub fn label(self) -> &'static str {
        match self {
            Lens::None => "Nenhuma",
            Lens::Times => "Times",
            Lens::Mine => "Meus",
            Lens::Now => "Agora",
            Lens::Prep => "Preparo",
        }
    }

    pub fn question(self) -> &'static str {
        match self {
            Lens::None => "",
            Lens::Times => "Quem joga junto?",
            Lens::Mine => "O que eu tenho?",
            Lens::Now => "O que está acontecendo?",
            Lens::Prep => "O que preciso para montar?",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Lens::None => theme::icon::EYE_OFF,
            Lens::Times => theme::icon::USERS,
            Lens::Mine => theme::icon::CIRCLE_CHECK,
            Lens::Now => theme::icon::CLOCK,
            Lens::Prep => theme::icon::HAMMER,
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Lens::None => MUTED,
            Lens::Times => SYN,
            Lens::Mine => Layer::Mine.color(),
            Lens::Now => SIGNAL,
            Lens::Prep => WEP,
        }
    }

    /// O que ela desenha, para a dica do botão.
    pub fn draws(self) -> &'static str {
        match self {
            Lens::None => "",
            Lens::Times => "**No céu todo:** a teia de quem aparece junto nos guias oficiais.\n**Com alguém em foco:** os dois times dos guias e os times de outros em que essa pessoa entra.",
            Lens::Mine => "Acende quem você tem e deixa na névoa quem falta. Mostra uma cratera por cópia, os times montados em Equipes e um coração nos favoritos.",
            Lens::Now => "**Halo:** em banner agora. **Anel tracejado:** banner marcado. **Setas:** guias ganhos ou perdidos desde o último sync. O Poço dos desejos mora aqui.",
            Lens::Prep => "**No céu todo:** o cinturão com os materiais dos seus planos de farm.\n**Com alguém em foco:** as armas recomendadas e quem divide materiais, armas ou a build com essa pessoa.",
        }
    }

    fn layers(self) -> &'static [Layer] {
        match self {
            Lens::None => &[],
            Lens::Times => &[Layer::Synergy, Layer::Team, Layer::Calls],
            Lens::Mine => &[Layer::Fog, Layer::Mine, Layer::Favorites, Layer::Meteors],
            Lens::Now => &[Layer::Horizon, Layer::Trend],
            Lens::Prep => &[Layer::Weapons, Layer::Builds, Layer::Farm, Layer::Belt],
        }
    }

    pub fn shows(self, l: Layer) -> bool {
        matches!(l, Layer::Constellations | Layer::Ambience | Layer::BlackHole | Layer::Orbits) || self.layers().contains(&l)
    }

    /// A lente que mais se parece com um conjunto de camadas antigas (links e preferências de antes):
    /// a que tem a maior parte das camadas dela ligada. Empate: a primeira da barra.
    pub fn from_layers(on: impl Fn(Layer) -> bool) -> Lens {
        let part = |l: Lens| l.layers().iter().filter(|x| on(**x)).count() as f32 / l.layers().len() as f32;
        Lens::CHIPS.into_iter().filter(|l| part(*l) > 0.0).rev().max_by(|a, b| part(*a).total_cmp(&part(*b))).unwrap_or(Lens::None)
    }

    /// O nome dela em links e preferências.
    pub fn key(self) -> &'static str {
        match self {
            Lens::None => "nenhuma",
            Lens::Times => "times",
            Lens::Mine => "meus",
            Lens::Now => "agora",
            Lens::Prep => "preparo",
        }
    }

    pub fn of_key(k: &str) -> Option<Lens> {
        [Lens::None, Lens::Times, Lens::Mine, Lens::Now, Lens::Prep].into_iter().find(|l| l.key() == k)
    }
}

// ---------------------------------------------------------------------------
// Quem pesa na Galáxia
// ---------------------------------------------------------------------------

/// Os corpos da Galáxia pela lente. `by` = a lente que de fato pesou (`None` = os guias, também quando
/// a lente não tem dado para isso).
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Weights {
    pub by: Lens,
    /// Materiais em comum no lugar de guias em comum.
    pub by_items: bool,
    pub masses: Vec<Mass>,
    /// (uma, outra, quantos guias ou materiais dividem).
    pub ties: Vec<(u32, u32, u32)>,
}

/// Materiais específicos divididos, a partir de quantos dois Resonators contam como parceiros: com
/// menos que isso, quase todo mundo seria parceiro de quase todo mundo.
const SHARED_ITEMS: u32 = 3;

pub(super) fn weigh(cx: &Ctx, lib: &Library, lens: Lens, fd: &Data, graph: &Synergy) -> Weights {
    let guides = |id: u32| cx.store.detail(id).and_then(|d| d.team.as_ref().map(|t| t.guides)).unwrap_or(0);
    let all: Vec<&Resonator> = lib.resonators.iter().filter(|r| element(lib, r.element_id).is_some()).collect();
    let calls = cx.store.calls();
    let w = |r: &Resonator| -> u32 {
        match lens {
            Lens::None => 0,
            Lens::Times => calls.get(&r.id).map_or(0, |c| c.len() as u32),
            Lens::Mine if fd.known() && fd.roster.has(r.id) => fd.roster.copies.get(&r.id).copied().unwrap_or(0).max(1),
            Lens::Mine => 0,
            Lens::Now => match fd.when(r) {
                Some(When::Open(_)) => 100,
                Some(When::Next(b)) => 60 - ((b.start - fd.now) / 86_400).clamp(0, 45) as u32,
                _ => fd.trend.get(&r.id).copied().unwrap_or(0).clamp(0, 9) as u32,
            },
            Lens::Prep => fd.belt.iter().filter(|(_, _, users)| users.contains(&r.id)).count() as u32,
        }
    };
    let ws: Vec<u32> = all.iter().map(|r| w(r)).collect();
    let by = if ws.iter().any(|x| *x > 0) { lens } else { Lens::None };
    let masses = all
        .iter()
        .zip(ws)
        .map(|(r, w)| {
            let guides = guides(r.id);
            Mass { id: r.id, w: if by == Lens::None { guides } else { w }, guides, rarity: r.rarity, order: r.source_order, el: lib.elements.iter().position(|e| e.id == r.element_id).unwrap_or(0) }
        })
        .collect();
    let items = if lens == Lens::Prep { shared_items(cx, lib) } else { vec![] };
    let by_items = !items.is_empty();
    Weights { by, by_items, masses, ties: if by_items { items } else { graph.edges.clone() } }
}

/// Pares que gastam os mesmos materiais específicos (até um terço dos Resonators), e quantos.
fn shared_items(cx: &Ctx, lib: &Library) -> Vec<(u32, u32, u32)> {
    let total = lib.resonators.len().max(1);
    let mut n: HashMap<(u32, u32), u32> = HashMap::new();
    for u in cx.store.usage().values().filter(|u| u.resonators.len() > 1 && u.resonators.len() * 3 <= total) {
        for (k, a) in u.resonators.iter().enumerate() {
            for b in &u.resonators[k + 1..] {
                *n.entry((*a.min(b), *a.max(b))).or_default() += 1;
            }
        }
    }
    let mut out: Vec<(u32, u32, u32)> = n.into_iter().filter(|(p, k)| p.0 != p.1 && *k >= SHARED_ITEMS).map(|((a, b), k)| (a, b, k)).collect();
    out.sort_unstable();
    out
}

/// Por que esta estrela está a essa distância do centro, em poucas palavras (o cartão junto do mouse).
pub(super) fn weight_line(fd: &Data, w: &Weights, r: &Resonator, m: &Mass, place: usize, by_guides: bool) -> String {
    let nth = |s: String| format!("{s} · {place}º em peso");
    match w.by {
        Lens::Times => nth(format!("entra no time de {}", plural(m.w as usize, "Resonator", "Resonators"))),
        Lens::Mine if m.w == 0 => "ainda não está com você".into(),
        Lens::Mine => match fd.roster.copies.get(&m.id) {
            Some(n) => nth(plural(*n as usize, "cópia tirada", "cópias tiradas")),
            None => nth(fd.roster.source(m.id).map_or("você tem", |s| s.label()).to_owned()),
        },
        Lens::Now if m.w > 0 => fd.news(r),
        Lens::Prep if m.w > 0 => nth(format!("gasta {} dos seus planos", plural(m.w as usize, "material", "materiais"))),
        _ if by_guides => nth(format!("em {} com time", plural(m.guides as usize, "guia", "guias"))),
        _ => format!("{place}º por raridade e lançamento"),
    }
}

/// O que a distância ao centro quer dizer agora, em uma linha.
pub(super) fn seats_mean(w: &Weights, by_guides: bool, compact: bool) -> &'static str {
    match (w.by, compact) {
        (Lens::Times, false) => "Maior e mais perto do centro: entra nos times de mais gente",
        (Lens::Times, true) => "Perto: entra em mais times",
        (Lens::Mine, false) => "Maior e mais perto do centro: mais cópias. Quem falta fica na ponta",
        (Lens::Mine, true) => "Perto: mais cópias",
        (Lens::Now, false) => "Do centro para a ponta: em banner, os próximos e quem ganhou guias",
        (Lens::Now, true) => "Perto: em banner",
        (Lens::Prep, false) => "Maior e mais perto do centro: gasta mais materiais dos seus planos",
        (Lens::Prep, true) => "Perto: gasta o que você junta",
        (Lens::None, false) if by_guides => "Maior e mais perto do centro: mais guias oficiais com time",
        (Lens::None, true) if by_guides => "Mais guias, mais perto",
        (Lens::None, false) => "Do centro para a ponta: raridade e lançamento (esta biblioteca não tem guias)",
        (Lens::None, true) => "Por raridade e lançamento",
    }
}

// ---------------------------------------------------------------------------
// A resposta
// ---------------------------------------------------------------------------

/// O próximo passo que a resposta oferece.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    /// Astrolábio: escolher o trio ali mesmo.
    Trio,
    /// Montar em Equipes (na Galáxia não há astrolábio).
    Team(u32),
    Convene,
    Well,
    Wish(u32),
    Farm,
    Build(u32),
    Sources,
}

#[derive(Clone, PartialEq, Debug)]
struct Answer {
    text: String,
    act: Option<(&'static str, &'static str, Act)>,
}

fn say(text: impl Into<String>, act: Option<(&'static str, &'static str, Act)>) -> Answer {
    Answer { text: text.into(), act }
}

/// "A", "A e B", "A, B e C".
fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} e {last}", rest.join(", ")),
    }
}

fn name(lib: &Library, id: u32) -> String {
    lib.resonator(id).map_or_else(|| "Resonator".into(), |r| loc(&r.name).to_owned())
}

/// A resposta da lente, sobre quem está em foco ou, sem foco, sobre o céu todo.
fn answer(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &SkyState, fd: &Data) -> Option<Answer> {
    let focus = st.sel.and_then(|id| lib.resonator(id));
    Some(match st.lens {
        Lens::None => return None,
        Lens::Times => times(cx, lib, st, focus),
        Lens::Mine => mine(ctx, lib, fd, focus),
        Lens::Now => now(lib, fd, focus),
        Lens::Prep => prep(cx, lib, fd, focus),
    })
}

fn times(cx: &Ctx, lib: &Library, st: &SkyState, focus: Option<&Resonator>) -> Answer {
    let calls = cx.store.calls();
    let Some(r) = focus else {
        let mut top: Vec<(u32, usize)> = calls.iter().filter(|(id, _)| lib.resonator(**id).is_some()).map(|(id, c)| (*id, c.len())).collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        if top.is_empty() {
            return say("Esta biblioteca não tem guias com time. Sincronize com a Kuro para ver quem joga junto.", Some((theme::icon::DATABASE, "Fontes de dados", Act::Sources)));
        }
        let names: Vec<String> = top.iter().take(3).map(|(id, n)| format!("{} ({n})", name(lib, *id))).collect();
        return say(format!("Quem mais entra nos times dos outros: {}.", list(&names)), None);
    };
    let who = loc(&r.name);
    let rel = relations(cx.store, lib, r.id);
    let mut mates: Vec<u32> = rel.team.iter().map(|t| t.0).collect();
    mates.extend(rel.team2.iter().filter(|m| !rel.team.iter().any(|t| t.0 == **m)));
    let names: Vec<String> = mates.iter().take(4).map(|m| name(lib, *m)).collect();
    let others = match rel.calls.len() {
        0 => String::new(),
        n => format!("{} no time de {}.", if names.is_empty() { format!("{who} entra") } else { " Entra também".into() }, plural(n, "Resonator", "Resonators")),
    };
    let text = match names.is_empty() {
        true if others.is_empty() => format!("Nenhum guia desta biblioteca põe {who} num time."),
        true => others,
        false => format!("Com {who}, os guias levam {}.{others}", list(&names)),
    };
    let pairs = st.graph.as_ref().is_some_and(|g| g.neighbors(r.id).len() >= 2);
    let act = match (pairs, st.in_galaxy()) {
        (false, _) => None,
        (true, false) => Some((theme::icon::COMPASS, "Montar trio", Act::Trio)),
        (true, true) => Some((theme::icon::USERS, "Montar em Equipes", Act::Team(r.id))),
    };
    say(text, act)
}

fn mine(ctx: &egui::Context, lib: &Library, fd: &Data, focus: Option<&Resonator>) -> Answer {
    let ro = &fd.roster;
    let import = Some((theme::icon::HISTORY, "Importar no Convene", Act::Convene));
    if !fd.known() {
        return say("Ainda não dá para saber quem você tem. Importe o histórico de convocações ou marque em Equipes.", import);
    }
    let teams = super::super::teams::saved(ctx);
    let Some(r) = focus else {
        let have = lib.resonators.iter().filter(|r| ro.has(r.id)).count();
        let of = format!("{have} de {} Resonators", lib.resonators.len());
        let made = match teams.len() {
            0 => String::new(),
            n => format!(" e {} em Equipes", plural(n, "time montado", "times montados")),
        };
        return if ro.has_history {
            say(format!("Você tem {of}{made}."), None)
        } else {
            say(format!("Você marcou {of} em Equipes. O histórico de convocações completa o resto."), import)
        };
    };
    let who = loc(&r.name);
    let inside = teams.iter().filter(|t| t.members().any(|m| m == r.id)).count();
    let inside = if inside > 0 { format!(" Está em {}.", plural(inside, "time seu", "times seus")) } else { String::new() };
    match ro.source(r.id) {
        None => {
            let wished = fd.wishes.contains(&r.id);
            let act = if wished { (theme::icon::X, "Tirar do poço", Act::Wish(r.id)) } else { (theme::icon::WAND, "Pôr no poço", Act::Wish(r.id)) };
            say(format!("{who} ainda não está com você.{}{inside}", if wished { " Está no Poço dos desejos." } else { "" }), Some(act))
        }
        Some(s) => {
            let how = match (s, ro.copies.get(&r.id), ro.sequence(r.id)) {
                (crate::roster::Source::Rover, ..) => format!("{who} vem com a conta."),
                (_, Some(n), Some(s)) if *n > 1 => format!("Você tem {who}: {n} cópias tiradas, sequência {s}."),
                (_, Some(_), _) => format!("Você tem {who}: uma cópia tirada, sem sequência ainda."),
                _ => format!("Você tem {who}: marcação sua em Equipes."),
            };
            say(format!("{how}{inside}"), None)
        }
    }
}

fn now(lib: &Library, fd: &Data, focus: Option<&Resonator>) -> Answer {
    let well = Some((theme::icon::WAND, "Poço dos desejos", Act::Well));
    if let Some(r) = focus {
        let news = fd.news(r);
        return say(format!("{}: {news}.", loc(&r.name)), well);
    }
    let Some(sch) = &fd.schedule else {
        return say("A agenda de banners ainda não foi baixada nesta máquina.", well);
    };
    let open: Vec<&Resonator> = lib.resonators.iter().filter(|r| matches!(fd.when(r), Some(When::Open(_)))).collect();
    let next: Vec<(i64, &Resonator)> = lib.resonators.iter().filter_map(|r| if let Some(When::Next(b)) = fd.when(r) { Some((b.start, r)) } else { None }).collect();
    let first = next.iter().map(|x| x.0).min();
    let soon: Vec<String> = next.iter().filter(|x| Some(x.0) == first).take(3).map(|x| loc(&x.1.name).to_owned()).collect();
    let then = first.map(|t| format!(" Depois: {}, {}.", list(&soon), feats::days_left(t - fd.now))).unwrap_or_default();
    if !open.is_empty() {
        let end = open.iter().filter_map(|r| if let Some(When::Open(b)) = fd.when(r) { b.end } else { None }).min();
        let names: Vec<String> = open.iter().take(4).map(|r| loc(&r.name).to_owned()).collect();
        return say(format!("Em banner{}: {}.{then}", end.map(|e| format!(" até {}", feats::ddmm(e))).unwrap_or_default(), list(&names)), well);
    }
    if !then.is_empty() {
        return say(format!("Nenhum banner aberto agora.{then}"), well);
    }
    let until = sch.banners.iter().filter(|b| b.kind == BannerKind::Resonator).filter_map(|b| b.end).max();
    say(until.map_or_else(|| "A agenda baixada não tem banner com data.".into(), |t| format!("A agenda baixada só vai até {}: não há banner conhecido hoje.", feats::ddmm(t))), well)
}

fn prep(cx: &Ctx, lib: &Library, fd: &Data, focus: Option<&Resonator>) -> Answer {
    if let Some(r) = focus {
        let rel = relations(cx.store, lib, r.id);
        let who = loc(&r.name);
        let parts: Vec<String> = [("materiais", rel.farm.len()), ("armas", rel.weapons.len()), ("a build", rel.builds.len())].iter().filter(|x| x.1 > 0).map(|(what, n)| format!("{what} com {n}")).collect();
        let act = Some((theme::icon::HAMMER, "Montar a build", Act::Build(r.id)));
        return if parts.is_empty() { say(format!("{who} não divide materiais, armas nem build com ninguém desta biblioteca."), act) } else { say(format!("{who} divide {}.", list(&parts)), act) };
    }
    let act = Some((theme::icon::BACKPACK, "Plano de farm", Act::Farm));
    let plans = cx.farm.values().filter(|p| p.tracked).count();
    match fd.belt.first() {
        Some((it, mine, all)) => {
            let what = lib.item(*it).map_or("—", |i| loc(&i.name));
            say(format!("Nos seus {}, o material mais disputado é {what}: {} e {} no jogo todo.", plural(plans, "plano", "planos"), plural(mine.len(), "plano gasta", "planos gastam"), plural(all.len(), "Resonator", "Resonators")), act)
        }
        None if plans > 0 => say("Os seus planos não gastam nenhum material específico. Escolha alguém para ver com quem divide.", act),
        None => say("Sem planos de farm. Marque Resonators no plano para ver os materiais deles em volta do céu, ou escolha alguém.", act),
    }
}

/// Linha guardada: a conta só se refaz quando a pergunta, o foco ou os dados mudam.
#[derive(Clone)]
struct Kept {
    key: (Lens, Option<u32>, bool, usize, usize),
    line: Option<Answer>,
}

/// A resposta embaixo dos botões, e o botão do próximo passo ao lado (ou embaixo, se não couber).
/// `k` = quanto os controles estão à vista. Devolve o espaço ocupado.
#[allow(clippy::too_many_arguments)]
pub(super) fn line(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, fd: &Arc<Data>, at: Pos2, wide: f32, k: f32, t: f64) -> Option<Rect> {
    let ctx = ui.ctx().clone();
    let teams = super::super::teams::saved(&ctx).len();
    let plans = cx.farm.values().filter(|p| p.tracked).count();
    let key = (st.lens, st.sel, st.in_galaxy(), Arc::as_ptr(fd) as usize, teams * 1000 + plans);
    let id = egui::Id::unique("sky_lens_line");
    let kept = ctx.data(|d| d.get_temp::<Kept>(id)).filter(|x| x.key == key).unwrap_or_else(|| {
        let x = Kept { key, line: answer(&ctx, cx, lib, st, fd) };
        ctx.data_mut(|d| d.insert_temp(id, x.clone()));
        x
    });
    let line = kept.line?;
    // Trocar de pergunta ou de foco: a linha nova entra.
    let shown = id.with("t");
    let (was, t0) = ctx.data(|d| d.get_temp::<((Lens, Option<u32>), f64)>(shown)).unwrap_or(((Lens::None, None), t - 1.0));
    let t0 = if was != (st.lens, st.sel) {
        ctx.data_mut(|d| d.insert_temp(shown, ((st.lens, st.sel), t)));
        t
    } else {
        t0
    };
    let e = if theme::reduced(&ctx) { 1.0 } else { ease_out(((t - t0) / 0.3) as f32) };
    if e < 1.0 {
        ctx.request_repaint();
    }
    let a = k * e;
    let p = ui.painter().clone();
    let bg = p.layout_job(theme::ic(line.act.map_or("", |x| x.0), line.act.map_or("", |x| x.1), FS_LABEL, Some(STAR)));
    let bw = if line.act.is_some() { bg.size().x + 22.0 } else { 0.0 };
    // O botão fica na mesma linha quando o texto cabe ao lado; senão, embaixo.
    let one = p.layout_no_wrap(line.text.clone(), FontId::proportional(FS_CONTROL), TEXT).size().x;
    let beside = one + bw + 14.0 <= wide;
    let under = p.add(egui::Shape::Noop);
    let text = shaded(&p, at + vec2(0.0, 5.0 * (1.0 - e)), &line.text, FontId::proportional(FS_CONTROL), mix(TEXT, STAR, 0.35), a, if beside { wide } else { wide.max(120.0) });
    // Na Galáxia, um braço claro pode passar por aqui: a frase ganha o fundo escuro do rodapé.
    if st.in_galaxy() {
        p.set(under, egui::Shape::rect_filled(text.expand2(vec2(7.0, 3.0)), 9.0, with_alpha(BASE, 0.72 * a)));
    }
    let Some((_, label, act)) = line.act else { return Some(text) };
    let br = Rect::from_min_size(if beside { pos2(text.right() + 12.0, text.center().y - 13.0) } else { pos2(at.x, text.bottom() + 6.0) }, vec2(bw, 26.0));
    let resp = ui.interact(br, id.with("act"), if k > 0.5 { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let on = match act {
        Act::Trio => st.astro.as_ref().is_some_and(astrolabe::active),
        Act::Well => st.feats.well_open,
        _ => false,
    };
    p.rect(br, 13.0, with_alpha(mix(night(), CONTROL, hov), 0.88 * a), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, st.lens.color(), if on { 0.9 } else { 0.35 + 0.4 * hov }), a)), egui::StrokeKind::Inside);
    p.galley_with_override_text_color(br.center() - bg.size() / 2.0, bg, with_alpha(mix(TEXT, STAR, hov), a));
    let keys = match act {
        Act::Trio => Some("A"),
        _ => None,
    };
    let tip = match act {
        Act::Trio => "Os parceiros vão para um anel em volta: escolha dois",
        Act::Team(_) => "Abre um time com essa pessoa de principal",
        Act::Convene => "Abre as Convocações para importar o histórico",
        Act::Well => "Quem você quer, a agenda e se o seu pity dá conta",
        Act::Wish(_) => "O Poço compara quem você quer com a agenda e o seu pity",
        Act::Farm => "Abre o plano de farm",
        Act::Build(_) => "Abre a build dessa pessoa",
        Act::Sources => "Abre as fontes para sincronizar",
    };
    if super::super::action_tip(resp, tip, keys).clicked() {
        run(&ctx, cx, st, fd, act, t);
    }
    Some(text.union(br))
}

fn run(ctx: &egui::Context, cx: &mut Ctx, st: &mut SkyState, fd: &Data, act: Act, t: f64) {
    match act {
        Act::Trio => toggle_trio(st, t),
        Act::Team(id) => cx.actions.push(Action::BuildTeam(id)),
        Act::Convene => cx.actions.push(Action::Go(View::Section(crate::app::Section::Convene))),
        Act::Well => st.feats.well_open = !st.feats.well_open,
        Act::Wish(id) => {
            let mut w = fd.wishes.clone();
            match w.iter().position(|x| *x == id) {
                Some(i) => drop(w.remove(i)),
                None => w.push(id),
            }
            feats::set_wishes(ctx, &w);
        }
        Act::Farm => cx.actions.push(Action::Go(View::Farm)),
        Act::Build(id) => cx.actions.push(Action::OpenBuild(id)),
        Act::Sources => cx.actions.push(Action::Go(View::Sources)),
    }
}

/// Astrolábio: abre em volta de quem está em foco (é da lente Times) ou fecha.
pub(super) fn toggle_trio(st: &mut SkyState, t: f64) {
    match (st.astro.as_ref().is_some_and(astrolabe::active), st.sel) {
        (true, _) => astrolabe::close(st, t),
        (false, Some(id)) => {
            st.galaxy &= st.mode != Mode::Synergy;
            st.look_through(Lens::Times, t);
            if !astrolabe::open(st, id, t) {
                st.feats.toast = Some(("Sem parceiros nos guias para montar um trio".into(), t));
            }
        }
        (false, None) => st.feats.toast = Some(("Escolha uma estrela para montar o trio em volta dela".into(), t)),
    }
}

pub(super) fn night() -> Color32 {
    theme::hex_color("#0B0D14").unwrap_or(BASE)
}

/// Texto solto sobre o céu, alinhado à esquerda: um contorno de noite o separa do que passa atrás.
fn shaded(p: &egui::Painter, at: Pos2, text: &str, font: FontId, col: Color32, a: f32, wide: f32) -> Rect {
    let lay = |c: Color32| p.layout(text.to_owned(), font.clone(), c, wide);
    let dark = theme::hex_color("#05070E").unwrap_or(BASE);
    let shade = lay(with_alpha(dark, 0.85 * a));
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(0.0, 2.0)] {
        p.galley(at + d, shade.clone(), dark);
    }
    let g = lay(with_alpha(col, a));
    let r = Rect::from_min_size(at, g.size());
    p.galley(at, g, col);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camadas_antigas_viram_a_lente_mais_parecida() {
        let of = |on: &[Layer]| Lens::from_layers(|l| on.contains(&l));
        // O padrão de antes: teia, equipe, outros times, meteoros e banners.
        assert_eq!(of(&[Layer::Synergy, Layer::Constellations, Layer::Ambience, Layer::BlackHole, Layer::Orbits, Layer::Meteors, Layer::Horizon, Layer::Team, Layer::Calls]), Lens::Times);
        assert_eq!(of(&[Layer::Constellations, Layer::Ambience]), Lens::None);
        assert_eq!(of(&[Layer::Mine, Layer::Favorites]), Lens::Mine);
        assert_eq!(of(&[Layer::Horizon]), Lens::Now);
        assert_eq!(of(&[Layer::Weapons, Layer::Belt, Layer::Synergy]), Lens::Prep);
        // Empate: a primeira da barra.
        assert_eq!(of(&[Layer::Synergy, Layer::Team, Layer::Calls, Layer::Horizon, Layer::Trend]), Lens::Times);
    }

    #[test]
    fn toda_camada_mora_num_lugar_so() {
        for l in Layer::ALL {
            let homes = Lens::CHIPS.iter().filter(|x| x.layers().contains(&l)).count();
            assert_eq!(homes, usize::from(!Lens::None.shows(l)), "{l:?}");
        }
    }

    #[test]
    fn nome_da_lente_ida_e_volta() {
        for l in Lens::CHIPS.into_iter().chain([Lens::None]) {
            assert_eq!(Lens::of_key(l.key()), Some(l));
        }
        assert_eq!(Lens::of_key("camadas"), None);
    }

    #[test]
    fn nomes_em_frase() {
        let v = |n: &[&str]| list(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!((v(&["A"]), v(&["A", "B"]), v(&["A", "B", "C"])), ("A".into(), "A e B".into(), "A, B e C".into()));
    }
}
