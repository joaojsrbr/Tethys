//! A Galáxia na tela: entra e sai, e traduz cada gesto. A conta dos braços, da gravidade e da câmera
//! está em `fib`; o desenho, em `fib_paint` e `gas`.
//!
//! - **Estrela:** o mouse nela para a galáxia e puxa os fios até quem joga junto; clique segura os
//!   fios; arrastar puxa e arremessa (no buraco negro, ela entra); duplo clique abre a ficha; rolar perto
//!   dela vai até o sistema.
//! - **Nome de um braço:** o mouse acende o elemento; clique o deixa aceso, outro clique apaga.
//! - **Buraco negro:** segurar puxa a galáxia; rolar em cima atravessa até as constelações; clique
//!   num ponto do disco devolve; duplo clique devolve todas; um clique abre os minijogos.
//! - **Vazio:** arrastar gira e inclina; duplo clique enquadra.
//!
//! O disco é o mesmo das constelações: quem está nele lá está aqui, e vice-versa. Enquanto a Galáxia
//! entra ou sai, o quadro das constelações é desenhado por baixo dela (ver `Under`).
//!
//! Quem pesa, e portanto quem fica perto do centro, é escolha da lente (`lens::weigh`).

use super::fib::{Event, Fib, Stage};
use super::fib_paint::{self as paint, Arm, Body, Name, Shot, Spot};
use super::footer::GalaxyOver;
use super::*;

const UNDO: &str = "sky_galaxy";
/// Quanto tempo o botão fica no buraco negro antes de puxar (s): menos que isso é um clique.
const HOLD: f64 = 0.18;
/// Zoom em que rolar perto de uma estrela a escolhe.
const LOCK: f32 = 2.4;

/// O que está sob o mouse.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Over {
    Star(usize),
    /// Uma estrela no disco do buraco negro.
    Dot(usize),
    /// O nome de um braço.
    Arm(usize),
    Hole,
    Void,
}

/// Os corpos que estão nos braços e de onde vieram: outra biblioteca, outra lente ou outro dado da conta
/// refaz a conta.
struct Kept {
    graph: Arc<Synergy>,
    data: Arc<feats::Data>,
    lens: Lens,
    by: lens::Weights,
}

/// A mão na Galáxia, entre um quadro e outro.
#[derive(Clone, Default)]
pub(super) struct Hand {
    /// Onde o botão desceu. Decide o gesto: com a galáxia girando, meio segundo depois já é outra
    /// estrela que está ali.
    press: Option<Over>,
    /// O botão já puxou a galáxia: soltar não é um clique.
    held: bool,
    /// Quanto cada nome está à vista, e se ele fica em cima do retrato.
    names: HashMap<u32, (f32, bool)>,
    /// O nome de cada braço, na ordem de `Fib::arms`, e quanto cada um está aceso.
    tags: Vec<paint::Tag>,
    lit: Vec<f32>,
    /// O elemento escolhido pelo nome do braço (posição na biblioteca).
    pub pin: Option<usize>,
    /// De quem saem os fios de luz e quanto eles já cresceram.
    thread: (Option<u32>, f32),
    kept: Option<Arc<Kept>>,
    /// Até quando a roda ainda é a do mergulho: ao sair do outro lado, o resto da rolagem não vira
    /// zoom nas constelações. Só uma pausa devolve a roda ao céu.
    through: f64,
}

#[cfg(test)]
impl Hand {
    /// A linha em que o nome de cada braço está escrito (vazia = fora da vista).
    pub fn names_of_arms(&self) -> Vec<Vec<Pos2>> {
        self.tags.iter().map(|t| t.line.clone()).collect()
    }
}

/// Um quadro do Céu: as constelações, a Galáxia ou a passagem entre as duas.
pub(super) fn frame(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, plot: Rect, matches: &[u32]) -> (Option<u32>, &'static str) {
    let ctx = ui.ctx().clone();
    let (t, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.05)));
    let reduced = theme::reduced(&ctx);
    let compact = theme::compact(&ctx);
    // A galáxia é um disco só e pode ocupar quase a tela toda; com os detalhes abertos, para antes deles.
    let panel = (area.right() - plot.right() - 56.0).max(0.0);
    let quad = if compact { plot } else { Rect::from_min_max(pos2(plot.left() - 38.0, plot.top() - 8.0), pos2(plot.right() + (38.0 - panel).max(0.0), area.bottom() - 44.0)) };
    st.fib.small = compact;
    st.fib.frame(quad);
    st.fib.core = depth::foot(plot.center() + st.pan, plot.center(), st.depth.tilt, plot.height() * 1.4);
    if let Some(id) = super::undo_take::<u32>(&ctx, UNDO) {
        free_one(st, id);
    }

    if t < st.fib_hand.through && ui.input(|i| i.smooth_scroll_delta != Vec2::ZERO) {
        st.fib_hand.through = st.fib_hand.through.max(t + 0.25);
        ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    }

    let here = matches!(st.fib.stage, Stage::In(..) | Stage::On);
    let fd = feats::data(&ctx, cx, lib);
    match (st.in_galaxy(), here) {
        (true, false) => enter(&ctx, cx, lib, st, &fd, t, reduced),
        (false, true) => leave(st, reduced),
        _ => {}
    }
    if !st.fib.showing() {
        return canvas(ui, cx, lib, st, area, plot, matches);
    }
    let on = matches!(st.fib.stage, Stage::In(..) | Stage::On);
    st.gas.brew(&ctx, if reduced { 1.0 } else { dt });
    if on {
        if load(cx, lib, st, &fd) && st.fib.stage == Stage::On && !reduced {
            // Outra lente, outros pesos: a onda sai de quem está em foco (ou do buraco negro) e cada
            // estrela viaja pelo braço até o lugar novo dela.
            let from = st.fib.focus.map_or(Vec2::ZERO, |i| st.fib.orbs[i].p);
            st.fib.wave(from, 40.0);
        }
        sift(lib, st);
    }

    // --- Mão, teclas e física ---
    let resp = on.then(|| ui.interact(area, ui.make_persistent_id("sky_galaxy"), Sense::click_and_drag()));
    let free = st.fib.stage == Stage::On && st.game.is_none();
    let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| free && st.rest.is_none() && area.contains(*q) && !st.blocked.iter().any(|b| b.contains(*q)));
    let mut over = Over::Void;
    match &resp {
        Some(resp) if free => {
            over = hands(ui, st, resp, area, ptr, t, reduced);
            keys(ui, cx, st, t);
        }
        Some(resp) if resp.hovered() && ui.input(|i| i.pointer.any_pressed() || i.smooth_scroll_delta.y != 0.0) => st.fib.cut(),
        _ => {}
    }
    if !free {
        st.fib.release();
        st.fib.hold = false;
        st.fib.hover = None;
        st.fib.wait = false;
    }
    if on {
        go(lib, st, t);
        st.fib.set_focus(st.sel);
    }
    if reduced { st.fib.still_frame() } else { st.fib.advance(dt) }
    for e in std::mem::take(&mut st.fib.events) {
        match e {
            Event::Eaten(id) => {
                if !st.swallowed.contains(&id) {
                    st.swallowed.push(id);
                }
                st.rescued.retain(|x| *x != id);
                if st.sel == Some(id) {
                    st.select(None, t);
                }
                super::undo_offer(&ctx, UNDO, format!("{} entrou no buraco negro", name(lib, id)), id);
            }
            Event::Emerge => st.emerge = Some((t, false)),
        }
    }

    // --- As constelações, por baixo, enquanto a noite da Galáxia não cobre tudo ---
    let mut out = (None, "");
    if st.fib.veil() < 1.0 {
        st.under = match st.fib.stage {
            Stage::In(..) => Under::Falling,
            Stage::Out(..) => Under::Rising,
            _ => Under::Awake,
        };
        let galaxy = std::mem::take(&mut st.galaxy);
        out = canvas(ui, cx, lib, st, area, plot, matches);
        st.galaxy = galaxy;
        st.under = Under::Awake;
        if !st.fib.showing() {
            return out;
        }
    }
    let Some(mut bodies) = bodies(lib, &st.fib) else {
        // Biblioteca trocada no meio da saída: não há mais quem desenhar.
        st.fib.fade(true);
        return out;
    };

    // --- O que está aceso ---
    let tl = chrono::line(&ctx, cx, lib, &fd, &meta::history(&ctx, cx, lib));
    let graph = st.graph.clone();
    let ro = &fd.roster;
    let settled = st.fib.stage == Stage::On;
    let w_on = if reduced { f32::from(settled) } else { ctx.animate_bool_with_time(egui::Id::unique("sky_galaxy_on"), settled, 0.4) };
    // Só as camadas da Galáxia: as das constelações guardam o peso delas para a volta.
    let k: [f32; N_LAYERS] = std::array::from_fn(|i| {
        let l = Layer::ALL[i];
        if !matches!(l, Layer::Ambience | Layer::Meteors | Layer::Horizon | Layer::Fog | Layer::Trend | Layer::Favorites) {
            0.0
        } else if reduced {
            f32::from(st.on(l))
        } else {
            ctx.animate_bool_with_time(egui::Id::unique(("sky_layer_k", i)), st.on(l), 0.35)
        }
    });
    let (alive, fog) = (k[Layer::Ambience as usize], k[Layer::Fog as usize]);
    let k = k.map(|w| w * w_on);
    let v = st.fib.view();
    let (spots, ports) = placed(&st.fib, &v, &st.cast);
    let bend = |q: Pos2| ports.iter().fold(q, |q, (at, port)| cast::apart(q, *at, *port));
    let (hole, h) = paint::hole_at(&st.fib, &v, st.zoom);
    let (hover, focus) = (st.fib.hover, st.fib.focus);
    if let Some((id, i)) = st.cast.id().and_then(|id| Some((id, st.fib.index(id)?))) {
        st.cast.measure(id, spots[i].r);
    }
    let zoom = st.fib.zoom();
    let sys = if on { st.sys.w } else { 0.0 };
    let searching = !st.query.trim().is_empty();
    let mine = st.on(Layer::Mine);
    let ease = if reduced { 1.0 } else { 1.0 - (-dt * 10.0).exp() };
    // O braço em destaque: o que está sob o mouse ou o escolhido.
    let hot = match over {
        Over::Arm(a) => Some(a),
        _ => st.fib_hand.pin.and_then(|el| st.fib.arms.iter().position(|x| *x == el)),
    };
    let who = hover.or(focus);
    for i in 0..bodies.len() {
        let id = st.fib.orbs[i].m.id;
        let lit = if searching && !matches.contains(&id) {
            0.14
        } else if let Some(h) = hover.filter(|h| *h != i) {
            if st.fib.tie(h, i) > 0 { 1.0 } else { 0.3 }
        } else if let (Some(a), None) = (hot, hover) {
            if st.fib.arm(i) == Some(a) || st.fib.orbs[i].eaten { 1.0 } else { 0.2 }
        } else if let Some(f) = focus.filter(|f| *f != i && hover != Some(i)) {
            if st.fib.tie(f, i) > 0 || st.fib.orbs[i].eaten { 1.0 } else { 0.3 }
        } else {
            1.0
        };
        st.fib.orbs[i].lit += (lit - st.fib.orbs[i].lit) * ease;
        // O ícone dela ainda vem da ficha: o lugar o espera vazio.
        if st.cast.arriving() == Some(id) {
            st.cast.measure(id, spots[i].r);
            st.fib.orbs[i].lit = 0.0;
        }
        let b = &mut bodies[i];
        b.alpha = feats::star_alpha(&st.feats, &fd, t, 0.0, id, fog, 0.0);
        if on && !st.fib.orbs[i].off {
            b.alpha *= handoff::star(&ctx, id, spots[i].at, b.color);
        }
    }
    // O gás segue a mesma pergunta: o braço em destaque clareia, e com alguém em foco todos recuam.
    let own = who.and_then(|i| st.fib.arm(i));
    st.fib_hand.lit.resize(st.fib.arms.len(), 1.0);
    let count: Vec<usize> = (0..st.fib.arms.len()).map(|a| st.fib.crew(a).count()).collect();
    for (a, w) in st.fib_hand.lit.iter_mut().enumerate() {
        let to = match (hot.filter(|_| hover.is_none()), who) {
            _ if count[a] == 0 => 0.0,
            (Some(h), _) => if h == a { 1.4 } else { 0.22 },
            (None, Some(_)) => if own == Some(a) { 0.7 } else { 0.38 },
            _ if searching => 0.4,
            _ => 1.0,
        };
        *w += (to - *w) * ease * 0.6_f32.max(f32::from(reduced));
    }
    let lit = st.fib_hand.lit.clone();
    let arms: Vec<Arm> = st.fib.arms.iter().enumerate().filter_map(|(a, el)| lib.elements.get(*el).map(|el| Arm { el, color: element_color(&el.key), count: count[a], lit: lit[a], hot: hot == Some(a) })).collect();
    if arms.len() != st.fib.arms.len() {
        st.fib.fade(true);
        return out;
    }
    // Os fios de luz: crescem ao escolher alguém e, sem ninguém, se recolhem.
    let to = who.filter(|_| settled && st.fib.grab.is_none()).map(|i| st.fib.orbs[i].m.id);
    let (from, k_thread) = &mut st.fib_hand.thread;
    if to.is_some() && *from != to {
        (*from, *k_thread) = (to, 0.0);
    }
    *k_thread = if reduced { f32::from(to.is_some()) } else { (*k_thread + dt / if to.is_some() { 0.55 } else { -0.25 }).clamp(0.0, 1.0) };
    let thread = from.and_then(|id| st.fib.index(id)).filter(|i| st.fib.orbs[*i].live()).map(|i| (i, *k_thread));

    // --- Desenho ---
    let p = ui.painter_at(area);
    let why = match (hover, st.sel) {
        (Some(_), _) => "em foco",
        (None, Some(_)) => "selecionado",
        _ => "",
    };
    let fresh = if settled { unseen(cx, lib, st, &tl.debut(&lib.resonators.iter().map(|r| (r.id, r.source_order, r.rarity)).collect::<Vec<_>>())) } else { vec![] };
    let live: Vec<usize> = (0..bodies.len()).filter(|i| st.fib.orbs[*i].live() && st.fib.orbs[*i].alpha > 0.5).collect();
    let (ids, pos): (Vec<u32>, Vec<Pos2>) = live.iter().map(|i| (st.fib.orbs[*i].m.id, spots[*i].at)).unzip();
    let (color, radius): (Vec<Color32>, Vec<f32>) = live.iter().map(|i| (bodies[*i].color, spots[*i].r)).unzip();
    let order = vec![0.0; ids.len()];
    let scene = feats::Scene { rect: area, plot: quad, t, reduced, ids: &ids, pos: &pos, color: &color, radius: &radius, order: &order, ptr, k: &k, timeline: 0.0, cam: (quad.center(), 1.0, Vec2::ZERO), tails: false };
    if let Some(resp) = resp.as_ref().filter(|_| free && st.fib.grab.is_none()) {
        if feats::lasso(ui, cx, resp, &mut st.feats, &scene) {
            ctx.request_repaint();
        }
    }
    {
        let sh = Shot { p: &p, rect: area, f: &st.fib, v, spots: &spots, bodies: &bodies, arms: &arms, hole, h, alive, sys, bend: &bend };
        sh.night();
        let gas = sh.gas();
        st.gas.paint(&p, &st.fib, &v, &arms.iter().map(|a| (a.color, a.lit * gas)).collect::<Vec<_>>());
        sh.disc();
        sh.waves();
        if settled {
            feats::under(&p, ui, cx, lib, &mut st.feats, &fd, &scene);
            if mine {
                team_lines(&p, &super::teams::saved(&ctx), ro, w_on * (1.0 - sys), |id| st.fib.index(id).filter(|i| st.fib.orbs[*i].live()).map(|i| spots[i].at));
            }
        }
        if let Some((i, k)) = thread.filter(|x| x.1 > 0.0) {
            sh.threads(i, k);
        }
        sh.glows();
        sh.stars(&ctx, cx.store, false, st.sel);
        sh.black_hole();
        sh.stars(&ctx, cx.store, true, st.sel);
        let favs = k[Layer::Favorites as usize] * (1.0 - sys);
        for i in (0..spots.len()).filter(|i| favs > 0.02 && spots[*i].r > 5.0 && st.fib.orbs[*i].live() && cx.favorites.contains(&st.fib.orbs[*i].m.id)) {
            heart(&p, spots[i].at, spots[i].r, favs * sh.light(i));
        }
        if let Some((id, t0)) = st.ripple {
            let e = ((t - t0) / 0.7) as f32;
            match st.fib.index(id).filter(|_| e < 1.0 && !reduced) {
                Some(i) => {
                    let (at, r) = (spots[i].at, spots[i].r);
                    p.circle_stroke(at, r + 52.0 * ease_out(e), Stroke::new(1.6 * (1.0 - e), with_alpha(bodies[i].color, 0.8 * (1.0 - e))));
                    p.circle_stroke(at, r + 26.0 * ease_out(e), Stroke::new(1.0, with_alpha(STAR, 0.5 * (1.0 - e))));
                }
                None => st.ripple = None,
            }
        }
        // De perto, o nome do braço já ficou para trás.
        if on && zoom < 3.0 {
            let ports: Vec<Rect> = ports.iter().map(|(at, x)| Rect::from_center_size(*at, Vec2::splat(2.0 * x.r))).collect();
            sh.arm_names(ui, cx.store, &mut st.fib_hand.tags, &[&st.blocked[..], &ports].concat(), if reduced { 1.0 } else { dt });
        } else {
            st.fib_hand.tags.clear();
        }
        if settled {
            feats::over(&p, ui, lib, &mut st.feats, &fd, &scene);
            for i in fresh.iter().filter_map(|id| st.fib.index(*id)).filter(|i| st.fib.orbs[*i].live() && spots[*i].r > 5.0 && sys < 0.1) {
                new_tag(ui, &p, spots[i].at, spots[i].r, bodies[i].color, (t - st.enter_t.max(st.entered)) as f32, reduced);
            }
            let mut taken = st.blocked.clone();
            taken.push(sh.hole_name());
            // Atrás da pessoa que sai do aro, nome nenhum.
            taken.extend(ports.iter().map(|(at, x)| Rect::from_min_max(*at - vec2(x.r, x.r * 1.7), *at + Vec2::splat(x.r))));
            taken.extend(st.fib_hand.tags.iter().flat_map(|x| x.line.iter().step_by(8)).map(|q| Rect::from_center_size(*q, Vec2::splat(18.0))));
            paint::names(&sh, &names(st, matches, searching, why, hot),&mut st.fib_hand.names, taken, if reduced { 1.0 } else { dt });
            if let Some(i) = hover.filter(|_| st.fib.grab.is_none()).or(match over {
                Over::Dot(i) => Some(i),
                _ => None,
            })
            .filter(|i| !st.cast.named(st.fib.orbs[*i].m.id))
            {
                let (lines, last) = card_lines(lib, st, &fd, graph.as_deref(), i);
                star_card(&p, area, spots[i].at, spots[i].r, loc(&bodies[i].r.name), bodies[i].color, &lines, last);
            }
            if let (Some((i, hand)), Some(q)) = (st.fib.grab, ui.input(|i| i.pointer.interact_pos())) {
                if hand.length() < fib::HOLE_R * 1.4 {
                    hand_note(&p, q, format!("Solte: {} entra no buraco negro", loc(&bodies[i].r.name)), HOLE);
                }
            }
        }
    }
    if settled && over == Over::Hole && !resp.as_ref().is_some_and(|r| r.is_pointer_button_down_on()) {
        hole_tip(ui, lib, st, hole, h, reduced);
    }
    if on && st.sys.w < 0.5 {
        let by = st.fib_hand.kept.clone();
        let arm = hot.filter(|_| hover.is_none()).map(|a| arm_line(&st.fib, &bodies, loc(&arms[a].el.name), a, compact));
        let mean = arm.as_deref().unwrap_or_else(|| by.as_ref().map_or("", |x| lens::arms_mean(&x.by, x.graph.by_guides, compact)));
        let items = by.as_ref().is_some_and(|x| x.by.by_items);
        let who = who.filter(|_| arm.is_none()).map(|f| (loc(&bodies[f].r.name), st.fib.partners(f).next().is_some(), items));
        let on = match over {
            Over::Star(_) => GalaxyOver::Star,
            Over::Arm(_) => GalaxyOver::Arm,
            Over::Hole => GalaxyOver::Hole,
            _ => GalaxyOver::Void,
        };
        galaxy_footer(ui, &p, st, area, on, t, mean, who);
    }

    // --- A estrela cadente, a mesma das constelações; só cai em quem está nos braços ---
    if settled && st.fib.zoom() < 1.6 && st.fib.grab.is_none() {
        let stars: Vec<Star> = bodies.iter().zip(&spots).map(|(b, s)| Star { r: b.r, tl: Pos2::ZERO, syn: Pos2::ZERO, el: Pos2::ZERO, size: s.r, color: b.color, here: 1.0, delay: 0.0 }).collect();
        let at: Vec<Pos2> = st.fib.orbs.iter().zip(&spots).map(|(o, s)| if o.live() { s.at } else { Pos2::new(-1e4, -1e4) }).collect();
        meteor(ui, &p, st, area, t, reduced, alive * w_on, &stars, &at, |i| stars[i].size, |id| stars.iter().position(|s| s.r.id == id));
    }

    // --- O sistema da estrela em foco ---
    let deep = focus.filter(|_| settled && zoom >= system::ENTER);
    let hit = match deep {
        Some(f) => {
            st.sys.id = Some(st.fib.orbs[f].m.id);
            rings::draw(ui, cx, lib, st, spots[f].at, area, quad, zoom, ptr, dt, reduced)
        }
        None => {
            st.sys = system::Sys::default();
            None
        }
    };
    // Dentro do sistema de alguém os gestos são os dele.
    if on && st.sys.w >= 0.5 {
        footer(ui, &p, st, area, &[], None, t, 0.0, 0.0);
    }
    paint::dark(&p, area, &st.fib);
    if let Some(resp) = resp.filter(|_| free) {
        clicks(ui, cx, lib, st, &resp, hit, hole, t);
    }
    // Um nome ou um fio a meio caminho ainda pede quadros.
    let growing = to.is_some() && st.fib_hand.thread.1 < 1.0 || to.is_none() && st.fib_hand.thread.1 > 0.0;

    // --- O que o resto do app lê daqui ---
    if on {
        publish(&ctx, st, area, plot, &spots, &bodies);
        out = (hover.map(|i| st.fib.orbs.get(i).map(|o| o.m.id)).unwrap_or(st.sel), why);
    }
    if reduced {
        // Parada: só a troca de foco pede outro quadro, e ela já o pediu.
    } else if !settled || growing || st.fib.busy() {
        ctx.request_repaint();
    } else {
        crate::motion::ambient(&ctx, 16);
    }
    out
}

/// Onde cada estrela está na tela, com lugar para o aro de quem está em cena, e os aros que pedem lugar.
fn placed(f: &Fib, v: &fib::View, cast: &cast::Cast) -> (Vec<Spot>, Vec<(Pos2, cast::Port)>) {
    let mut spots = paint::spots(f, v);
    let ports: Vec<(usize, cast::Port)> = cast.ports().filter(|x| x.room > 0.0).filter_map(|x| Some((f.index(x.id).filter(|i| f.orbs[*i].live())?, x))).collect();
    let ports: Vec<(usize, Pos2, cast::Port)> = ports.into_iter().map(|(i, x)| (i, spots[i].at, x)).collect();
    for (o, at, port) in &ports {
        for i in (0..spots.len()).filter(|i| i != o && f.orbs[*i].live()) {
            spots[i].at = cast::apart(spots[i].at, *at, *port);
        }
    }
    (spots, ports.into_iter().map(|(_, at, port)| (at, port)).collect())
}

fn name(lib: &Library, id: u32) -> &str {
    lib.resonator(id).map_or("Resonator", |r| loc(&r.name))
}

/// Quem é cada corpo. `None` = algum deles não está mais na biblioteca.
fn bodies<'a>(lib: &'a Library, f: &Fib) -> Option<Vec<Body<'a>>> {
    let one = |o: &fib::Orb| {
        let r = lib.resonator(o.m.id)?;
        let key = &element(lib, r.element_id)?.key;
        Some(Body { r, color: element_color(key), alpha: 1.0 })
    };
    f.orbs.iter().map(one).collect()
}

// --- Entrar, sair e quem está em cena ---

/// Os corpos pesam o que a lente pergunta (`lens::weigh`). Devolve se foi uma troca de pesos entre os
/// mesmos corpos (outra lente, outro dado da conta), e não uma biblioteca nova.
fn load(cx: &Ctx, lib: &Library, st: &mut SkyState, fd: &Arc<feats::Data>) -> bool {
    let Some(graph) = st.graph.clone() else { return false };
    let was = st.fib_hand.kept.clone().filter(|k| Arc::ptr_eq(&k.graph, &graph) && bodies(lib, &st.fib).is_some());
    if was.as_ref().is_some_and(|k| Arc::ptr_eq(&k.data, fd) && k.lens == st.lens) {
        return false;
    }
    let by = lens::weigh(cx, lib, st.lens, fd, &graph);
    let moved = was.is_some_and(|k| k.by != by);
    st.fib.load(&by.masses, &by.ties);
    // Os lugares na lista mudaram: o que a mão apontava não vale mais.
    st.fib_hand = Hand { kept: Some(Arc::new(Kept { graph, data: fd.clone(), lens: st.lens, by })), names: std::mem::take(&mut st.fib_hand.names), pin: st.fib_hand.pin, thread: st.fib_hand.thread, through: st.fib_hand.through, ..Default::default() };
    moved
}

/// Quem está no buraco negro: as que entraram sozinhas e as constelações inteiras.
fn eaten(st: &SkyState) -> Vec<u32> {
    let mut ids = st.swallowed.clone();
    if let Some(g) = &st.graph {
        ids.extend(g.groups.iter().filter(|x| st.eaten.contains(&x.2)).flat_map(|x| x.1.iter().copied()));
    }
    ids
}

/// Os filtros e o disco valem aqui como nas constelações.
fn sift(lib: &Library, st: &mut SkyState) {
    let eaten = eaten(st);
    let (hidden, rarity) = (&st.hidden, st.rarity);
    let off = |id: u32| lib.resonator(id).is_none_or(|r| hidden.contains(&r.element_id) || (rarity != 0 && r.rarity != rarity));
    st.fib.sift(off, |id| eaten.contains(&id));
}

/// Devolve uma estrela ao braço dela. Se ela entrou com a constelação, as outras continuam no disco.
fn free_one(st: &mut SkyState, id: u32) {
    let set = st.graph.as_ref().and_then(|g| g.groups.iter().find(|x| x.1.contains(&id) && st.eaten.contains(&x.2)).cloned());
    if let Some((_, members, name)) = set {
        st.eaten.retain(|e| *e != name);
        for m in members {
            if !st.swallowed.contains(&m) {
                st.swallowed.push(m);
            }
        }
    }
    st.swallowed.retain(|x| *x != id);
    st.fib.free(&[id]);
}

fn enter(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &mut SkyState, fd: &Arc<feats::Data>, t: f64, reduced: bool) {
    load(cx, lib, st, fd);
    sift(lib, st);
    // O que é das constelações fecha; a câmera delas volta de dentro de um sistema.
    st.grav.clear();
    st.emerge = None;
    st.chrono = None;
    st.absent.clear();
    st.astro = None;
    st.tour = None;
    st.route = None;
    st.weapon = None;
    st.news.hush(t);
    st.hole_click = None;
    st.feats.picking = None;
    st.follow = None;
    if let Some((z, pan)) = st.sys.back.filter(|_| st.zoom_t >= system::PRELOCK) {
        (st.zoom_t, st.pan_t) = (z, pan);
    }
    st.sys = system::Sys::default();
    st.enter_t = -100.0;
    st.hints_t0 = t;
    // A entrada inteira toca uma vez por dia; depois, a curta. Vindo de outra tela, já existe uma
    // passagem em curso: duas ao mesmo tempo só atrapalhariam.
    let today = (crate::views::convene::now_unix() / 86_400) as u32;
    let brisk = st.galaxy_day == today || t - st.mode_t0 < 0.5;
    let calm = reduced || st.cast.landing() || handoff::to_sky(ctx);
    if !calm {
        st.galaxy_day = today;
    }
    st.fib.enter(|id| handoff::star_at(ctx, id), brisk, calm);
}

fn leave(st: &mut SkyState, reduced: bool) {
    st.sys = system::Sys::default();
    st.hole_click = None;
    st.fib_hand.press = None;
    if st.mode == Mode::Synergy { st.fib.leave(false, reduced) } else { st.fib.fade(reduced) }
}

// --- A mão ---

/// O que está em `q`. `wide` = folga em volta de cada alvo (maior no toque); `deep` = o sistema de
/// uma estrela cobre a tela, e nada atrás dele responde.
#[allow(clippy::too_many_arguments)]
fn pick(f: &Fib, spots: &[Spot], tags: &[paint::Tag], hole: Pos2, h: f32, q: Pos2, wide: f32, deep: bool) -> Over {
    if deep {
        return Over::Void;
    }
    let gap = |i: usize| spots[i].at.distance(q) - spots[i].r;
    let behind = |i: usize| !spots[i].front && spots[i].at.distance(hole) < h;
    let star = (0..spots.len()).filter(|i| !f.orbs[*i].off && f.orbs[*i].alpha > 0.3 && f.orbs[*i].lit > 0.1 && !behind(*i) && gap(*i) < wide).min_by(|a, b| gap(*a).total_cmp(&gap(*b)));
    match star {
        Some(i) if f.orbs[i].eaten => Over::Dot(i),
        Some(i) => Over::Star(i),
        None if hole.distance(q) < h * 1.3 + wide * 0.5 => Over::Hole,
        None => tags.iter().position(|x| x.line.iter().any(|p| p.distance(q) < 9.0 + wide * 0.5)).map_or(Over::Void, Over::Arm),
    }
}

/// Arrastar, segurar, girar e rolar. Devolve o que está sob o mouse.
fn hands(ui: &egui::Ui, st: &mut SkyState, resp: &egui::Response, area: Rect, ptr: Option<Pos2>, t: f64, reduced: bool) -> Over {
    let v = st.fib.view();
    let (spots, _) = placed(&st.fib, &v, &st.cast);
    let (hole, h) = paint::hole_at(&st.fib, &v, st.zoom);
    // O aro aberto, e quem sai dele, é a própria estrela.
    let own = |st: &SkyState, q: Pos2| st.cast.over(q).and_then(|id| st.fib.index(id)).filter(|i| st.sys.w <= 0.3 && st.fib.orbs[*i].live()).map(Over::Star);
    let (deep, wide) = (st.sys.w > 0.3, if st.fib.small { 14.0 } else { 6.0 });
    let (pressed, at, origin, since) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.pointer.press_origin(), i.pointer.press_start_time()));
    let (primary, moved, shift, cmd) = ui.input(|i| (i.pointer.primary_down(), i.pointer.delta() != Vec2::ZERO || i.pointer.any_down(), i.modifiers.shift, i.modifiers.command));
    let (dy, zd, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.multi_touch().map(|m| m.center_pos)));
    if moved {
        st.fib.still = 0.0;
    }
    if pressed {
        let q = origin.or(at).filter(|q| area.contains(*q));
        st.fib_hand.press = q.map(|q| own(st, q).unwrap_or_else(|| pick(&st.fib, &spots, &st.fib_hand.tags, hole, h, q, wide, deep)));
        st.fib_hand.held = false;
    }
    let press = st.fib_hand.press;
    let over = ptr.map_or(Over::Void, |q| own(st, q).unwrap_or_else(|| pick(&st.fib, &spots, &st.fib_hand.tags, hole, h, q, wide, deep)));
    let lasso = shift || !st.feats.lasso.is_empty();

    // Estrela na mão: vale a que estava ali quando o botão desceu.
    if let (Some(Over::Star(i)), true) = (press, resp.drag_started_by(egui::PointerButton::Primary) && !lasso) {
        st.fib.grab = Some((i, st.fib.orbs[i].p));
    }
    if st.fib.grab.is_some() && !primary {
        st.fib.release();
    }
    if let (Some(g), Some(q)) = (&mut st.fib.grab, at) {
        g.1 = v.plane(q);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    // Segurar o buraco negro puxa a galáxia inteira; soltar devolve com uma onda.
    let hold = primary && !reduced && press == Some(Over::Hole) && resp.is_pointer_button_down_on() && since.is_some_and(|s| t - s > HOLD);
    if st.fib.hold && !hold {
        st.fib.wave(Vec2::ZERO, 40.0);
    }
    st.fib.hold = hold;
    st.fib_hand.held |= hold;

    // Girar: o vazio com o botão da esquerda, qualquer lugar com os outros.
    let void = matches!(press, Some(Over::Void | Over::Dot(_) | Over::Arm(_)));
    let turning = !lasso && pinch.is_none() && (void && resp.dragged_by(egui::PointerButton::Primary) || resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle));
    if turning {
        st.fib.turn(resp.drag_delta());
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if over != Over::Void && st.fib.grab.is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    st.fib.hover = match over {
        Over::Star(i) if st.fib.grab.is_none() && !turning && !lasso => Some(i),
        _ => None,
    };

    st.fib.wait = matches!(over, Over::Arm(_)) && !turning;

    // Roda e pinça. Em cima do buraco negro a roda mergulha; perto de uma estrela, vai até ela.
    let zoom = if (zd - 1.0).abs() > 1e-4 && !cmd { Some((zd, pinch.or(ptr))) } else { ptr.filter(|_| dy != 0.0 && !cmd).map(|q| (1.0 + dy * 0.0022, Some(q))) };
    if let Some((f, q)) = zoom {
        let plunge = !reduced && pinch.is_none() && (st.fib.dive > 0.0 || over == Over::Hole && dy > 0.0);
        if plunge {
            st.fib.plunge_in(dy * 0.004);
        } else {
            let z = st.fib.zoom_target();
            st.fib.zoom_at(st.land.step(z, z * f.clamp(0.3, 3.0), t) / z, q);
            if let (None, Some(q), true) = (st.sel, q, f > 1.0 && st.fib.zoom_target() > LOCK) {
                let near = (0..spots.len()).filter(|i| st.fib.orbs[*i].live()).min_by(|a, b| spots[*a].at.distance(q).total_cmp(&spots[*b].at.distance(q)));
                if let Some(i) = near.filter(|i| spots[*i].at.distance(q) < 60.0) {
                    st.select(Some(st.fib.orbs[i].m.id), t);
                }
            }
        }
        if st.fib.dive >= 1.0 {
            // Do outro lado do buraco negro estão as constelações.
            st.galaxy = false;
            st.sys = system::Sys::default();
            st.fib.leave(true, reduced);
            st.fib_hand.through = t + 0.6;
        }
    }
    over
}

/// Setas: de estrela em estrela pelo peso (← →) ou pelo braço (↑ para o centro, ↓ para a ponta). No sistema, são dele.
fn keys(ui: &egui::Ui, cx: &mut Ctx, st: &mut SkyState, t: f64) {
    if let Some(id) = system::keys(ui, &mut st.sys, cx.store) {
        open_sheet(st, cx, id, t);
    }
    let Some(id) = st.sel.filter(|_| st.sys.w < 0.5 && !ui.ctx().text_edit_focused()) else { return };
    let step = ui.input_mut(|i| {
        let arrows = [(egui::Key::ArrowLeft, -1, 0), (egui::Key::ArrowRight, 1, 0), (egui::Key::ArrowUp, 0, -1), (egui::Key::ArrowDown, 0, 1)];
        arrows.into_iter().find(|a| i.consume_key(egui::Modifiers::NONE, a.0))
    });
    if let Some(to) = step.and_then(|(_, rank, along)| st.fib.step(id, rank, along)) {
        st.select(Some(to), t);
    }
}

/// Pedidos de fora (a busca, os painéis e o mini-mapa): uma estrela.
fn go(lib: &Library, st: &mut SkyState, t: f64) {
    // Aqui a câmera gira em volta do centro: um ponto vazio do mini-mapa não leva a lugar nenhum.
    st.pan_to = None;
    if let Some(id) = st.fly.take() {
        st.select(Some(id), t);
        if st.fib.index(id).is_some_and(|i| st.fib.orbs[i].eaten) {
            st.feats.toast = Some((format!("{} está no buraco negro. Clique no ponto do disco para devolver.", name(lib, id)), t));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn clicks(ui: &egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, resp: &egui::Response, hit: Option<system::Hit>, hole: Pos2, t: f64) {
    // Um clique no buraco negro espera um instante: pode ser o primeiro de dois.
    if let Some((t0, at)) = st.hole_click {
        if t - t0 > 0.32 {
            st.hole_click = None;
            st.game = Some(games::Game::new(games::Kind::Orbit, at, t, lib));
        } else {
            ui.ctx().request_repaint();
        }
    }
    let press = st.fib_hand.press.unwrap_or(Over::Void);
    let id = |i: usize| st.fib.orbs[i].m.id;
    if st.fib_hand.held || ui.input(|i| i.modifiers.shift) {
        return;
    }
    if resp.secondary_clicked() {
        st.select(None, t);
        st.fib.settle();
    } else if let Some(h) = hit.filter(|_| resp.clicked()) {
        sys_click(st, cx, h, t);
    } else if resp.double_clicked() {
        match press {
            Over::Star(i) => open_sheet(st, cx, id(i), t),
            Over::Hole => {
                st.hole_click = None;
                let all = eaten(st);
                st.eaten.clear();
                st.swallowed.clear();
                st.fib.free(&all);
            }
            Over::Void if st.sys.w > 0.0 => {}
            Over::Void => st.fib.settle(),
            Over::Dot(_) | Over::Arm(_) => {}
        }
    } else if resp.clicked() {
        match press {
            Over::Star(i) => {
                let to = id(i);
                match st.feats.picking {
                    // Comparar: o clique escolhe o par.
                    Some(from) if from != to => {
                        st.feats.compare = Some((from, to));
                        st.feats.picking = None;
                    }
                    Some(_) => {}
                    // Com o aro aberto, clicar na pessoa é abrir a ficha.
                    None if st.cast.named(to) => open_sheet(st, cx, to, t),
                    None => st.select(Some(to), t),
                }
            }
            Over::Dot(i) => free_one(st, id(i)),
            Over::Hole => st.hole_click = Some((t, hole)),
            Over::Void if st.sys.w > 0.0 => st.sys.pick = None,
            Over::Void => {
                st.fib_hand.pin = None;
                st.select(None, t);
            }
            // Aceso: o elemento inteiro com nome, e a frase do rodapé sobre ele.
            Over::Arm(a) => {
                let el = st.fib.arms.get(a).copied();
                st.select(None, t);
                st.fib_hand.pin = el.filter(|_| st.fib_hand.pin != el);
            }
        }
    }
}

// --- Palavras ---

/// Quem o braço em destaque leva, do centro para a ponta, para a linha do rodapé.
fn arm_line(f: &Fib, bodies: &[Body], el: &str, arm: usize, compact: bool) -> String {
    let crew: Vec<&str> = f.crew(arm).map(|i| loc(&bodies[i].r.name)).collect();
    let n = super::plural(crew.len(), "Resonator", "Resonators");
    match &crew[..] {
        [] => format!("{el}: ninguém nos braços agora"),
        [one] => format!("{el}: só {one}"),
        _ if compact => format!("{el}: {n}"),
        [a, b] => format!("{el}: {a} e {b}"),
        [a, b, c, ..] => format!("{el}: {n}. Mais perto do centro: {a}, {b} e {c}"),
    }
}

/// Quem leva nome: a estrela em foco e quem mais joga com ela; na busca, os achados; com um braço em
/// destaque, ele inteiro; em repouso, quem mais pesa e o primeiro de cada braço. Quem está no aro aberto
/// já tem o nome na legenda dele.
fn names(st: &SkyState, matches: &[u32], searching: bool, why: &str, arm: Option<usize>) -> Vec<Name> {
    let f = &st.fib;
    let (one, many) = if st.fib_hand.kept.as_ref().is_some_and(|k| k.by.by_items) { ("material", "materiais") } else { ("guia", "guias") };
    let mut out: Vec<Name> = vec![];
    let mut put = |i: usize, sub: String, sub_color: Color32, strong: bool| {
        if f.orbs[i].live() && !st.cast.named(f.orbs[i].m.id) && !out.iter().any(|n| n.i == i) {
            out.push(Name { i, sub, sub_color, strong });
        }
    };
    if let Some(i) = f.hover.or(f.focus) {
        put(i, why.to_string(), FAINT, true);
    }
    if let Some(i) = f.hover.or(f.focus) {
        for (j, k) in f.partners(i).take(if f.small { 4 } else { 8 }) {
            put(j, super::plural(k as usize, one, many), SYN, false);
        }
    }
    if let Some(i) = f.focus {
        put(i, String::new(), FAINT, false);
    }
    if searching {
        for i in matches.iter().take(16).filter_map(|id| f.index(*id)) {
            put(i, String::new(), FAINT, false);
        }
    } else if let (Some(a), None) = (arm, f.hover) {
        for i in f.crew(a) {
            put(i, String::new(), FAINT, false);
        }
    } else if f.focus.or(f.hover).is_none() {
        let top = (0..f.orbs.len()).filter(|i| f.orbs[*i].live()).take(if f.small { 3 } else { 5 });
        for i in top.chain((0..f.arms.len()).filter_map(|a| f.crew(a).next())) {
            put(i, String::new(), FAINT, false);
        }
    }
    out
}

/// As três linhas do cartão junto da estrela e a cor da última (a da região dela).
fn card_lines(lib: &Library, st: &SkyState, fd: &feats::Data, graph: Option<&Synergy>, i: usize) -> ([String; 3], Color32) {
    let f = &st.fib;
    let m = f.orbs[i].m;
    let el = lib.resonator(m.id).and_then(|r| element(lib, r.element_id)).map_or("—", |e| loc(&e.name));
    let kept = st.fib_hand.kept.as_ref();
    let items = kept.is_some_and(|k| k.by.by_items);
    let weight = match f.focus.filter(|x| *x != i) {
        Some(x) => match (f.tie(x, i), items) {
            (0, false) => format!("nenhum guia em comum com {}", name(lib, f.orbs[x].m.id)),
            (0, true) => format!("quase nenhum material em comum com {}", name(lib, f.orbs[x].m.id)),
            (k, false) => format!("{} em comum com {}", super::plural(k as usize, "guia", "guias"), name(lib, f.orbs[x].m.id)),
            (k, true) => format!("{} em comum com {}", super::plural(k as usize, "material", "materiais"), name(lib, f.orbs[x].m.id)),
        },
        None => kept.zip(lib.resonator(m.id)).map_or(String::new(), |(k, r)| lens::weight_line(fd, &k.by, r, &m, f.place(i), k.graph.by_guides)),
    };
    let g = graph.and_then(|g| g.groups.iter().position(|x| x.1.contains(&m.id)));
    let home = match (f.orbs[i].eaten, g.and_then(|k| graph.map(|g| g.groups[k].2.as_str()))) {
        (true, _) => "no buraco negro · clique para devolver".to_string(),
        (_, Some(n)) => format!("constelação {n}"),
        _ => "sem constelação".to_string(),
    };
    let col = if f.orbs[i].eaten { HOLE } else { g.map_or(MUTED, |k| CONSTELLATION[k % CONSTELLATION.len()]) };
    ([format!("{el} · {}", "★".repeat(m.rarity as usize)), weight, home], col)
}

fn hole_tip(ui: &egui::Ui, lib: &Library, st: &SkyState, hole: Pos2, h: f32, reduced: bool) {
    let inside: Vec<&str> = st.fib.orbs.iter().filter(|o| o.eaten).map(|o| name(lib, o.m.id)).collect();
    let resp = ui.interact(Rect::from_center_size(hole, Vec2::splat(h * 2.6)), egui::Id::unique("sky_galaxy_hole"), Sense::hover());
    resp.on_hover_ui(|ui| {
        super::tip_title(ui, "Buraco negro", Some(&format!("{} no disco", inside.len())));
        let list = match inside.len() {
            0 => "Os braços da galáxia saem dele. Nenhuma estrela no disco agora.".to_string(),
            n if n > 8 => format!("No disco: {} e mais {}.", inside[..8].join(", "), n - 8),
            _ => format!("No disco: {}.", inside.join(", ")),
        };
        super::tip_body(ui, &list);
        super::tip_section(ui, "O que dá para fazer");
        let pull = if reduced { "" } else { "**Segure:** puxa a galáxia inteira.\n**Role em cima dele:** atravessa até as constelações.\n" };
        super::tip_body(ui, &format!("{pull}**Arraste uma estrela até ele:** ela entra.\n**Clique num ponto do disco:** devolve.\n**Duplo clique:** devolve todas.\n**Clique:** minijogos."));
    });
}

// --- O que o resto do app lê ---

/// Onde cada estrela está: para o voo até outro arranjo, para o aro de quem está em cena e para a
/// passagem até a grade de Resonators.
fn publish(ctx: &egui::Context, st: &mut SkyState, area: Rect, plot: Rect, spots: &[Spot], bodies: &[Body]) {
    let f = &st.fib;
    let c0 = plot.center();
    st.last_u.clear();
    let mut seen = vec![];
    for (i, (s, b)) in spots.iter().zip(bodies).enumerate() {
        let w = c0 + (s.at - c0 - st.pan) / st.zoom;
        st.last_u.insert(b.r.id, ((w - plot.min) / plot.size()).to_pos2());
        if !f.orbs[i].off && area.contains(s.at) {
            seen.push((b.r.id, s.at, b.color, f.orbs[i].lit));
        }
    }
    handoff::record_stars(ctx, seen);
    // O mini-mapa: a galáxia vista de cima, inteira, e a parte dela que está na tela.
    let v = f.view();
    let aspect = plot.width() / plot.height().max(1.0);
    let on_map = |q: Vec2| {
        let u = v.above(q) / (fib::R1 * 2.15);
        pos2(0.5 + u.x / aspect, 0.5 + u.y)
    };
    let half = Vec2::splat(0.5 / f.zoom().max(1.0));
    let mid = if f.zoom() <= fib::FOCUS_ZOOM * 0.8 { pos2(0.5, 0.5) } else { on_map(v.plane(area.center())) };
    let lit = |i: usize| f.focus.is_none_or(|x| x == i || f.tie(x, i) > 0);
    st.shot = map::Shot {
        dots: (0..bodies.len()).filter(|i| f.orbs[*i].live()).map(|i| (bodies[i].r.id, on_map(f.orbs[i].p), bodies[i].color, lit(i))).collect(),
        view: Rect::from_min_max(mid - half, mid + half),
        hole: Some(pos2(0.5, 0.5)),
        aspect,
    };
}
