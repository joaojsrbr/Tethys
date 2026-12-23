//! A Galáxia na tela: entra e sai, e traduz cada gesto. A conta dos anéis, da gravidade e da câmera
//! está em `fib`; o desenho, em `fib_paint`.
//!
//! - **Estrela:** clique traz os parceiros para os anéis de dentro; arrastar puxa e arremessa (no
//!   buraco negro, ela entra); duplo clique abre a ficha; rolar perto dela vai até o sistema.
//! - **Buraco negro:** segurar puxa a galáxia; rolar em cima atravessa até as constelações; clique
//!   num ponto do disco devolve; duplo clique devolve todas; um clique abre os minijogos.
//! - **Vazio:** arrastar gira e inclina; duplo clique enquadra.
//!
//! O disco é o mesmo das constelações: quem está nele lá está aqui, e vice-versa. Enquanto a Galáxia
//! entra ou sai, o quadro das constelações é desenhado por baixo dela (ver `Under`).

use super::fib::{Event, Fib, Mass, Stage, FOCUS_ZOOM, R1};
use super::fib_paint::{self as paint, Body, Name, Shot, Spot};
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
    Hole,
    Void,
}

/// A mão na Galáxia, entre um quadro e outro.
#[derive(Clone, Default)]
pub(super) struct Hand {
    /// Onde o botão desceu. Decide o gesto: com a galáxia girando, meio segundo depois já é outra
    /// estrela que está ali.
    press: Option<Over>,
    /// O botão já puxou a galáxia: soltar não é um clique.
    held: bool,
    /// Quanto cada nome está à vista.
    names: HashMap<u32, f32>,
    /// De qual grafo vieram os corpos (outro grafo = biblioteca nova).
    graph: Option<Arc<Synergy>>,
    /// Até quando a roda ainda é a do mergulho: ao sair do outro lado, o resto da rolagem não vira
    /// zoom nas constelações. Só uma pausa devolve a roda ao céu.
    through: f64,
}

/// Um quadro do Céu: as constelações, a Galáxia ou a passagem entre as duas.
pub(super) fn frame(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, plot: Rect, matches: &[u32]) -> (Option<u32>, &'static str) {
    let ctx = ui.ctx().clone();
    let (t, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.05)));
    let reduced = theme::reduced(&ctx);
    let compact = theme::compact(&ctx);
    // A galáxia é um disco só e pode ocupar quase a tela toda; dos lados, encosta no Observatório e
    // no trilho de botões sem passar por baixo deles (`plot` já guarda 32 pt e 64 pt).
    let quad = if compact { plot } else { Rect::from_min_max(pos2(plot.left() - 38.0, plot.top() - 8.0), pos2(plot.right() + 8.0, area.bottom() - 44.0)) };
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
    match (st.in_galaxy(), here) {
        (true, false) => enter(&ctx, cx, lib, st, t, reduced),
        (false, true) => leave(st, reduced),
        _ => {}
    }
    if !st.fib.showing() {
        return canvas(ui, cx, lib, st, area, plot, matches);
    }
    let on = matches!(st.fib.stage, Stage::In(..) | Stage::On);
    if on {
        load(cx, lib, st);
        sift(lib, st);
    }

    // --- Mão, teclas e física ---
    let resp = on.then(|| ui.interact(area, ui.make_persistent_id("sky_galaxy"), Sense::click_and_drag()));
    let free = st.fib.stage == Stage::On && st.warp.is_none() && st.ret.is_none() && st.game.is_none();
    let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| free && area.contains(*q) && !st.blocked.iter().any(|b| b.contains(*q)));
    let mut over = Over::Void;
    match &resp {
        Some(resp) if free => {
            over = hands(ui, st, resp, area, ptr, t, reduced);
            keys(ui, cx, st, t, reduced);
        }
        Some(resp) if resp.hovered() && ui.input(|i| i.pointer.any_pressed() || i.smooth_scroll_delta.y != 0.0) => st.fib.cut(),
        _ => {}
    }
    if !free {
        st.fib.release();
        st.fib.hold = false;
        st.fib.hover = None;
    }
    if on {
        go(lib, st, plot, t);
        st.fib.set_focus(st.sel);
        // Abrindo a ficha, a câmera vai até a estrela; na volta, sai de perto dela.
        st.fib.plunge = st.warp.and_then(|(id, t0)| Some((st.fib.index(id)?, if t - t0 < 0.65 { st.fib.zoom_target().max(2.2) } else { 5.0 })));
        if let Some((id, _, false)) = st.ret {
            if let Some(i) = st.fib.index(id).filter(|i| st.fib.orbs[*i].live()) {
                st.fib.start_close(i, 4.5);
            }
        }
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
    let fd = feats::data(&ctx, cx, lib);
    let tl = chrono::line(&ctx, cx, lib, &fd, &meta::history(&ctx, cx, lib));
    let graph = st.graph.clone();
    let ro = crate::roster::get(&ctx, cx.store, cx.entered);
    let settled = st.fib.stage == Stage::On;
    let w_on = if reduced { f32::from(settled) } else { ctx.animate_bool_with_time(egui::Id::unique("sky_galaxy_on"), settled, 0.4) };
    // Só as camadas da Galáxia: as das constelações guardam o peso delas para a volta.
    let k: [f32; N_LAYERS] = std::array::from_fn(|i| {
        let l = Layer::ALL[i];
        if !matches!(l, Layer::Ambience | Layer::Meteors | Layer::Horizon | Layer::Fog | Layer::Trend) {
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
    let mut spots = paint::spots(&st.fib, &v);
    let (hole, h) = paint::hole_at(&st.fib, &v, st.zoom);
    let (hover, focus) = (st.fib.hover, st.fib.focus);
    let zoom = st.fib.zoom();
    let sys = if on { st.sys.w } else { 0.0 };
    // No sistema, a estrela fica do tamanho do retrato do centro dele.
    if let Some(f) = focus.filter(|_| sys > 0.0) {
        let r0 = quad.height() * 0.04 * zoom / system::ENTER * 0.72;
        spots[f].r = egui::lerp(spots[f].r..=r0 * 0.9, smooth(sys / 0.2));
    }
    let searching = !st.query.trim().is_empty();
    let (favs, mine) = (st.on(Layer::Favorites), st.on(Layer::Mine));
    let region = |id: u32| graph.as_ref().and_then(|g| g.groups.iter().position(|x| x.1.contains(&id)));
    let home = hover.and_then(|i| region(st.fib.orbs[i].m.id));
    let ease = if reduced { 1.0 } else { 1.0 - (-dt * 10.0).exp() };
    for i in 0..bodies.len() {
        let id = st.fib.orbs[i].m.id;
        let lit = if searching && !matches.contains(&id) {
            0.14
        } else if (favs && !cx.favorites.contains(&id)) || (mine && !ro.has(id)) {
            0.2
        } else if let Some(h) = hover.filter(|h| *h != i) {
            if st.fib.tie(h, i) > 0 || (home.is_some() && region(id) == home) { 1.0 } else { 0.45 }
        } else if let Some(f) = focus.filter(|f| *f != i && hover != Some(i)) {
            if st.fib.tie(f, i) > 0 || st.fib.orbs[i].eaten { 1.0 } else { 0.34 }
        } else {
            1.0
        };
        st.fib.orbs[i].lit += (lit - st.fib.orbs[i].lit) * ease;
        let b = &mut bodies[i];
        b.alpha = feats::star_alpha(&st.feats, &fd, t, 0.0, id, fog, 0.0);
        if on && !st.fib.orbs[i].off {
            b.alpha *= handoff::star(&ctx, id, spots[i].at, b.color);
        }
    }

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
        let sh = Shot { p: &p, rect: area, f: &st.fib, v, spots: &spots, bodies: &bodies, hole, h, alive, sys };
        sh.night();
        sh.disc();
        sh.waves();
        if settled {
            feats::under(&p, ui, cx, lib, &mut st.feats, &fd, &scene);
            if mine {
                team_lines(&p, &super::teams::saved(&ctx), &ro, w_on * (1.0 - sys), |id| st.fib.index(id).filter(|i| st.fib.orbs[*i].live()).map(|i| spots[i].at));
            }
        }
        sh.trails();
        sh.glows();
        let ring = |i: usize| {
            let id = sh.f.orbs[i].m.id;
            if hover != Some(i) && home.is_some() && region(id) == home {
                home.map(|g| CONSTELLATION[g % CONSTELLATION.len()])
            } else if favs && cx.favorites.contains(&id) {
                Some(Layer::Favorites.color())
            } else {
                (mine && ro.has(id)).then_some(Layer::Mine.color())
            }
        };
        sh.stars(&ctx, cx.store, false, st.sel, ring);
        sh.black_hole();
        sh.stars(&ctx, cx.store, true, st.sel, ring);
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
        if settled {
            feats::over(&p, ui, lib, &mut st.feats, &fd, &scene);
            for i in fresh.iter().filter_map(|id| st.fib.index(*id)).filter(|i| st.fib.orbs[*i].live() && spots[*i].r > 5.0 && sys < 0.1) {
                new_tag(ui, &p, spots[i].at, spots[i].r, bodies[i].color, (t - st.enter_t.max(st.entered)) as f32, reduced);
            }
            let mut taken = st.blocked.clone();
            taken.push(sh.hole_name());
            paint::names(&sh, &names(st, matches, searching, why), &mut st.fib_hand.names, taken, if reduced { 1.0 } else { dt });
            if let Some(i) = hover.filter(|_| st.fib.grab.is_none()).or(match over {
                Over::Dot(i) => Some(i),
                _ => None,
            }) {
                let (lines, last) = card_lines(lib, st, graph.as_deref(), i);
                star_card(&p, area, spots[i].at, loc(&bodies[i].r.name), bodies[i].color, &lines, last);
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
    if on {
        galaxy_footer(ui, &p, st, area, matches!(over, Over::Star(_)), over == Over::Hole, t, graph.as_ref().is_some_and(|g| g.by_guides), focus.map(|f| (loc(&bodies[f].r.name), st.fib.partners(f).next().is_some())));
    }

    // --- Passagens que são do Céu inteiro: a estrela cadente, a ficha e a volta dela ---
    if on {
        let stars: Vec<Star> = bodies.iter().zip(&spots).map(|(b, s)| Star { r: b.r, tl: Pos2::ZERO, syn: Pos2::ZERO, el: Pos2::ZERO, gx: Pos2::ZERO, size: s.r, color: b.color, delay: 0.0 }).collect();
        passages(ui, cx, lib, st, &p, area, quad, t, reduced, &stars, &spots, alive * w_on);
    }

    // --- O sistema da estrela em foco ---
    let deep = focus.filter(|_| settled && zoom >= system::ENTER && st.warp.is_none());
    let hit = match deep {
        Some(f) => {
            st.sys.id = Some(st.fib.orbs[f].m.id);
            system::draw(ui, cx, lib, st, spots[f].at, area, quad, zoom, ptr, dt, reduced)
        }
        None => {
            st.sys = system::Sys::default();
            None
        }
    };
    paint::dark(&p, area, &st.fib);
    if let Some(resp) = resp.filter(|_| free) {
        clicks(ui, cx, lib, st, &resp, hit, hole, t, reduced);
    }

    // --- O que o resto do app lê daqui ---
    if on {
        publish(&ctx, cx, lib, st, area, plot, &spots, &bodies, &fd, why);
        out = (hover.map(|i| st.fib.orbs.get(i).map(|o| o.m.id)).unwrap_or(st.sel), why);
    }
    if reduced {
        // Parada: só a troca de foco pede outro quadro, e ela já o pediu.
    } else if !settled || st.fib.busy() {
        ctx.request_repaint();
    } else {
        crate::motion::ambient(&ctx, 16);
    }
    out
}

fn name(lib: &Library, id: u32) -> &str {
    lib.resonator(id).map_or("Resonator", |r| loc(&r.name))
}

/// Quem é cada corpo. `None` = algum deles não está mais na biblioteca.
fn bodies<'a>(lib: &'a Library, f: &Fib) -> Option<Vec<Body<'a>>> {
    let one = |o: &fib::Orb| {
        let r = lib.resonator(o.m.id)?;
        Some(Body { r, color: element_color(&element(lib, r.element_id)?.key), alpha: 1.0 })
    };
    f.orbs.iter().map(one).collect()
}

// --- Entrar, sair e quem está em cena ---

/// Os corpos saem dos guias: quantos com time cada Resonator tem, e quem divide guias com quem.
fn load(cx: &Ctx, lib: &Library, st: &mut SkyState) {
    let Some(graph) = st.graph.clone() else { return };
    if st.fib_hand.graph.as_ref().is_some_and(|g| Arc::ptr_eq(g, &graph)) && bodies(lib, &st.fib).is_some() {
        return;
    }
    let mass = |r: &Resonator| Mass { id: r.id, guides: cx.store.detail(r.id).and_then(|d| d.team.as_ref().map(|t| t.guides)).unwrap_or(0), rarity: r.rarity, order: r.source_order };
    let masses: Vec<Mass> = lib.resonators.iter().filter(|r| element(lib, r.element_id).is_some()).map(mass).collect();
    st.fib.load(&masses, &graph.edges);
    st.fib_hand = Hand { graph: Some(graph), ..Default::default() };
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

/// Devolve uma estrela aos anéis. Se ela entrou com a constelação, as outras continuam no disco.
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

fn enter(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &mut SkyState, t: f64, reduced: bool) {
    load(cx, lib, st);
    sift(lib, st);
    // O que é das constelações fecha; a câmera delas volta de dentro de um sistema.
    st.grav.clear();
    st.emerge = None;
    st.chrono = None;
    st.absent.clear();
    st.astro = None;
    st.split = None;
    st.tour = None;
    st.route = None;
    st.weapon = None;
    st.drag_star = None;
    st.meteor = None;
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
    let calm = reduced || st.ret.is_some() || handoff::to_sky(ctx);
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
fn pick(f: &Fib, spots: &[Spot], hole: Pos2, h: f32, q: Pos2, wide: f32, deep: bool) -> Over {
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
        None => Over::Void,
    }
}

/// Arrastar, segurar, girar e rolar. Devolve o que está sob o mouse.
fn hands(ui: &egui::Ui, st: &mut SkyState, resp: &egui::Response, area: Rect, ptr: Option<Pos2>, t: f64, reduced: bool) -> Over {
    let v = st.fib.view();
    let spots = paint::spots(&st.fib, &v);
    let (hole, h) = paint::hole_at(&st.fib, &v, st.zoom);
    let (deep, wide) = (st.sys.w > 0.3, if st.fib.small { 14.0 } else { 6.0 });
    let (pressed, at, origin, since) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.pointer.press_origin(), i.pointer.press_start_time()));
    let (primary, moved, shift, cmd) = ui.input(|i| (i.pointer.primary_down(), i.pointer.delta() != Vec2::ZERO || i.pointer.any_down(), i.modifiers.shift, i.modifiers.command));
    let (dy, zd, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.multi_touch().map(|m| m.center_pos)));
    if moved {
        st.fib.still = 0.0;
    }
    if pressed {
        let q = origin.or(at).filter(|q| area.contains(*q));
        st.fib_hand.press = q.map(|q| pick(&st.fib, &spots, hole, h, q, wide, deep));
        st.fib_hand.held = false;
    }
    let press = st.fib_hand.press;
    let over = ptr.map_or(Over::Void, |q| pick(&st.fib, &spots, hole, h, q, wide, deep));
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
    let void = matches!(press, Some(Over::Void | Over::Dot(_)));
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

    // Roda e pinça. Em cima do buraco negro a roda mergulha; perto de uma estrela, vai até ela.
    let zoom = if (zd - 1.0).abs() > 1e-4 && !cmd { Some((zd, pinch.or(ptr))) } else { ptr.filter(|_| dy != 0.0 && !cmd).map(|q| (1.0 + dy * 0.0022, Some(q))) };
    if let Some((f, q)) = zoom {
        let plunge = !reduced && pinch.is_none() && (st.fib.dive > 0.0 || over == Over::Hole && dy > 0.0);
        if plunge {
            st.fib.plunge_in(dy * 0.004);
        } else {
            st.fib.zoom_at(f.clamp(0.3, 3.0), q);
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

/// Setas: de estrela em estrela pelo peso (← →) ou de anel em anel (↑ ↓). No sistema, são dele.
fn keys(ui: &egui::Ui, cx: &mut Ctx, st: &mut SkyState, t: f64, reduced: bool) {
    let skills = st.sys.id.and_then(|id| cx.store.detail(id)).map_or(0, |d| d.skills.len());
    if let Some(id) = system::keys(ui, &mut st.sys, skills) {
        open_sheet(st, cx, id, t, reduced);
    }
    let Some(id) = st.sel.filter(|_| st.sys.w < 0.5 && !ui.ctx().text_edit_focused()) else { return };
    let step = ui.input_mut(|i| {
        let arrows = [(egui::Key::ArrowLeft, -1, 0), (egui::Key::ArrowRight, 1, 0), (egui::Key::ArrowUp, 0, -1), (egui::Key::ArrowDown, 0, 1)];
        arrows.into_iter().find(|a| i.consume_key(egui::Modifiers::NONE, a.0))
    });
    if let Some(to) = step.and_then(|(_, along, across)| st.fib.step(id, along, across)) {
        st.select(Some(to), t);
    }
}

/// Pedidos de fora: a busca e os painéis (uma estrela) e o mini-mapa (um ponto).
fn go(lib: &Library, st: &mut SkyState, plot: Rect, t: f64) {
    let mut to = st.fly.take();
    if let Some(u) = st.pan_to.take() {
        let v = st.fib.view();
        let far = |i: &usize| (on_map(&v, st.fib.orbs[*i].p, plot) - u).length();
        to = (0..st.fib.orbs.len()).filter(|i| st.fib.orbs[*i].live()).min_by(|a, b| far(a).total_cmp(&far(b))).map(|i| st.fib.orbs[i].m.id);
    }
    if let Some(id) = to {
        st.select(Some(id), t);
        if st.fib.index(id).is_some_and(|i| st.fib.orbs[i].eaten) {
            st.feats.toast = Some((format!("{} está no buraco negro. Clique no ponto do disco para devolver.", name(lib, id)), t));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn clicks(ui: &egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, resp: &egui::Response, hit: Option<system::Hit>, hole: Pos2, t: f64, reduced: bool) {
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
    if st.fib_hand.held || st.warp.is_some() || ui.input(|i| i.modifiers.shift) {
        return;
    }
    if resp.secondary_clicked() {
        st.select(None, t);
        st.fib.settle();
    } else if let Some(h) = hit.filter(|_| resp.clicked()) {
        sys_click(st, cx, h, t, reduced);
    } else if resp.double_clicked() {
        match press {
            Over::Star(i) => open_sheet(st, cx, id(i), t, reduced),
            Over::Hole => {
                st.hole_click = None;
                let all = eaten(st);
                st.eaten.clear();
                st.swallowed.clear();
                st.fib.free(&all);
            }
            Over::Void if st.sys.w > 0.0 => {}
            Over::Void => st.fib.settle(),
            Over::Dot(_) => {}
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
                    None => st.select(Some(to), t),
                }
            }
            Over::Dot(i) => free_one(st, id(i)),
            Over::Hole => st.hole_click = Some((t, hole)),
            Over::Void if st.sys.w > 0.0 => st.sys.pick = None,
            Over::Void => st.select(None, t),
        }
    }
}

// --- Palavras ---

/// Quem leva nome: a estrela em foco e os parceiros dela; na busca, os achados; em repouso, os dois
/// anéis de dentro.
fn names(st: &SkyState, matches: &[u32], searching: bool, why: &str) -> Vec<Name> {
    let f = &st.fib;
    let mut out: Vec<Name> = vec![];
    let mut put = |i: usize, sub: String, sub_color: Color32, strong: bool| {
        if f.orbs[i].live() && !out.iter().any(|n| n.i == i) {
            out.push(Name { i, sub, sub_color, strong });
        }
    };
    if let Some(i) = f.hover.or(f.focus) {
        put(i, why.to_string(), FAINT, true);
    }
    if let Some(i) = f.focus {
        put(i, String::new(), FAINT, false);
        for (j, k) in f.partners(i).filter(|x| f.ring(x.0).is_some_and(|m| m <= 2)) {
            put(j, super::plural(k as usize, "guia", "guias"), SYN, false);
        }
    }
    if searching {
        for i in matches.iter().take(16).filter_map(|id| f.index(*id)) {
            put(i, String::new(), FAINT, false);
        }
    } else if f.focus.is_none() {
        for i in (0..f.orbs.len()).filter(|i| f.ring(*i).is_some_and(|m| m <= 1)) {
            put(i, String::new(), FAINT, false);
        }
    }
    out
}

/// As três linhas do cartão junto da estrela e a cor da última (a da região dela).
fn card_lines(lib: &Library, st: &SkyState, graph: Option<&Synergy>, i: usize) -> ([String; 3], Color32) {
    let f = &st.fib;
    let m = f.orbs[i].m;
    let el = lib.resonator(m.id).and_then(|r| element(lib, r.element_id)).map_or("—", |e| loc(&e.name));
    let weight = match f.focus.filter(|x| *x != i) {
        Some(x) => match f.tie(x, i) {
            0 => format!("nenhum guia em comum com {}", name(lib, f.orbs[x].m.id)),
            k => format!("{} em comum com {}", super::plural(k as usize, "guia", "guias"), name(lib, f.orbs[x].m.id)),
        },
        None if graph.is_some_and(|g| g.by_guides) => format!("em {} com time · {}º em peso", super::plural(m.guides as usize, "guia", "guias"), f.place(i)),
        None => format!("{}º por raridade e lançamento", f.place(i)),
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
            0 => "Todos os anéis giram em volta dele. Nenhuma estrela no disco agora.".to_string(),
            n if n > 8 => format!("No disco: {} e mais {}.", inside[..8].join(", "), n - 8),
            _ => format!("No disco: {}.", inside.join(", ")),
        };
        super::tip_body(ui, &list);
        super::tip_section(ui, "O que dá para fazer");
        let pull = if reduced { "" } else { "**Segure:** puxa a galáxia inteira.\n**Role em cima dele:** atravessa até as constelações.\n" };
        super::tip_body(ui, &format!("{pull}**Arraste uma estrela até ele:** ela entra.\n**Clique num ponto do disco:** devolve.\n**Duplo clique:** devolve todas.\n**Clique:** minijogos."));
    });
}

// --- Passagens e o que o resto do app lê ---

/// A estrela cadente, a abertura da ficha e a volta dela são as mesmas das constelações: recebem as
/// estrelas daqui, e a câmera que mexerem (a das constelações) volta como estava.
#[allow(clippy::too_many_arguments)]
fn passages(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, p: &egui::Painter, area: Rect, quad: Rect, t: f64, reduced: bool, stars: &[Star], spots: &[Spot], alive: f32) {
    let index = |id: u32| stars.iter().position(|s| s.r.id == id);
    if st.fib.stage == Stage::On && st.fib.zoom() < 1.6 && st.fib.grab.is_none() {
        // Só cai em quem está nos anéis.
        let at: Vec<Pos2> = st.fib.orbs.iter().zip(spots).map(|(o, s)| if o.live() { s.at } else { Pos2::new(-1e4, -1e4) }).collect();
        meteor(ui, p, st, area, t, reduced, alive, stars, &at, index);
    }
    if st.warp.is_none() && st.ret.is_none() {
        return;
    }
    let cam = (st.zoom, st.zoom_t, st.pan, st.pan_t, st.follow);
    let shown: Vec<(Pos2, f32)> = spots.iter().map(|s| (s.at, 1.0)).collect();
    let screen: Vec<Pos2> = spots.iter().map(|s| s.at).collect();
    summon(ui, cx, lib, st, p, area, t, index, &shown, stars, &screen, quad.center(), Vec2::ZERO, 1.0, |i| spots[i].r);
    homecoming(ui, cx, st, p, area, t, index, &shown, stars, &screen, quad.center(), Vec2::ZERO, 1.0);
    (st.zoom, st.zoom_t, st.pan, st.pan_t, st.follow) = cam;
}

/// Onde um ponto do plano fica no mini-mapa (0–1): a galáxia vista de cima, inteira.
fn on_map(v: &fib::View, q: Vec2, plot: Rect) -> Pos2 {
    let u = v.above(q) / (R1 * 2.15);
    pos2(0.5 + u.x * plot.height() / plot.width().max(1.0), 0.5 + u.y)
}

/// O mini-mapa e as contagens do Observatório, e onde cada estrela está (para o voo até outro
/// arranjo e para a passagem até a grade de Resonators).
#[allow(clippy::too_many_arguments)]
fn publish(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &mut SkyState, area: Rect, plot: Rect, spots: &[Spot], bodies: &[Body], fd: &feats::Data, why: &'static str) {
    let f = &st.fib;
    let v = f.view();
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
    let live = |i: &usize| f.orbs[*i].live();
    let at = |i: usize| on_map(&v, f.orbs[i].p, plot);
    let focus = f.hover.or(f.focus);
    let mut counts = [0; N_LAYERS];
    counts[Layer::Meteors as usize] = fd.meteors.len();
    counts[Layer::Horizon as usize] = fd.schedule.as_ref().map_or(0, |s| lib.resonators.iter().filter(|r| matches!(s.when(r.name.get("en").map(String::as_str).unwrap_or_default(), fd.now), tethys_sync::convene::When::Open(_) | tethys_sync::convene::When::Next(_))).count());
    counts[Layer::Fog as usize] = lib.resonators.iter().filter(|r| !fd.roster.has(r.id)).count();
    counts[Layer::Trend as usize] = fd.trend.len();
    counts[Layer::Favorites as usize] = cx.favorites.len();
    counts[Layer::Mine as usize] = fd.roster.owned.len();
    // O que a tela mostra: em volta do ponto do plano que está no meio dela.
    let half = Vec2::splat(0.5 / f.zoom().max(1.0));
    let mid = if f.zoom() <= FOCUS_ZOOM * 0.8 { pos2(0.5, 0.5) } else { on_map(&v, v.plane(area.center()), plot) };
    let card = SkyCard {
        focus: focus.map(|i| f.orbs[i].m.id).or(st.sel),
        why,
        dots: (0..bodies.len()).filter(live).map(|i| (at(i), bodies[i].color, focus.is_some_and(|x| x == i || f.tie(x, i) > 0))).collect(),
        focus_at: focus.map(|i| (at(i), bodies[i].color)),
        view: Rect::from_min_max(mid - half, mid + half).intersect(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))),
        layers: std::array::from_fn(|i| st.on(Layer::ALL[i])),
        counts,
        mode: "Galáxia",
        sweep: (pos2(0.5, 0.5), HOLE, 1.0),
        links: focus.map(|i| f.partners(i).map(|(j, _)| (at(i), at(j), SYN)).collect()).unwrap_or_default(),
        aspect: plot.width() / plot.height().max(1.0),
    };
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(CARD_ID), card));
}
