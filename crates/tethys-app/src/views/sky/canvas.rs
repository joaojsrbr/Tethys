//! O quadro do Céu: câmera, arranjos, camadas, estrelas, cliques e lente, num passe por quadro.

use super::*;
use crate::gpu::dust;

/// Desenha o céu e trata câmera, cliques e lente. Devolve a estrela em foco e por quê.
pub(super) fn canvas(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, rect: Rect, plot: Rect, matches: &[u32]) -> (Option<u32>, &'static str) {
    // Coberto pela Galáxia (a entrada e a saída dela): só desenha, sem mouse nem teclas. Na entrada
    // as estrelas já são as dela, a caminho do centro; daqui ficam só as linhas e os nomes.
    let asleep = st.under != Under::Awake;
    let hush = st.under == Under::Falling;
    let resp = ui.interact(rect, ui.make_persistent_id("sky_canvas"), if asleep { Sense::hover() } else { Sense::click_and_drag() });
    let p = ui.painter_at(rect);
    let reduced = theme::reduced(ui.ctx());
    let t_now = ui.input(|i| i.time);
    let now = t_now as f32;
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let graph = st.graph.clone().expect("grafo montado em show");
    // Minijogo aberto, ou o céu descansando: ele segue vivo embaixo, mas não reage ao mouse.
    let ptr_raw = ui.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q) && st.game.is_none() && st.rest.is_none() && !asleep);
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
    // No túnel do Tempo, a roda, a pinça e o arrasto andam por ele. Em cima de quem está escolhido a
    // roda entra no sistema dessa pessoa, como nos outros arranjos.
    let on_sel = |st: &SkyState, q: Pos2| st.cast.over(q).is_some() || st.sel.and_then(|id| handoff::star_at(ui.ctx(), id)).is_some_and(|s| s.distance(q) < 40.0);
    let strolls = st.mode == Mode::Timeline && st.zoom_t <= 1.001;
    let z_min = st.min_zoom();
    if let Some(q) = ptr {
        let (dy, cmd) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command));
        if dy.abs() > 0.0 && !cmd && strolls && !(dy > 0.0 && on_sel(st, q)) {
            st.stroll().wheel(dy);
        } else if dy.abs() > 0.0 && !cmd {
            // Enquanto o sistema se monta (8×–12×), o zoom mira a estrela dele (já no meio), não o
            // mouse: senão ela escorrega para fora do quadro no mergulho.
            let q = if st.sys.id.is_some() && st.sys.w > 0.0 && st.sys.w < 1.0 { c0 } else { q - st.sys.shift };
            // Em volta do mouse; nas constelações, trazendo para o meio a que toma a cena (`heights`).
            let z1 = st.land.step(st.zoom_t, (st.zoom_t * (1.0 + dy * 0.0022)).clamp(z_min, system::MAX_ZOOM), t_now);
            if z1 > st.zoom_t {
                let away = |u: &Pos2| (c0 + (plot.min + u.to_vec2() * plot.size() - c0) * st.zoom + st.pan).distance(q);
                let over = st.last_u.iter().map(|(id, u)| (*id, away(u))).filter(|x| x.1 < 30.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
                st.alt.plunge(over, t_now);
            }
            st.pan_t = st.alt.aim(st.zoom_t, z1, st.pan_t, q - c0);
            st.zoom_t = z1;
            st.follow = None;
            st.fling = Vec2::ZERO;
        }
    }
    // Pinça (dois dedos no celular, ou no trackpad): zoom em volta do meio dos dedos. Com Ctrl é
    // a escala da interface (tratada no app), não o céu.
    let (zd, pinch_at, cmd) = ui.input(|i| (i.zoom_delta(), i.multi_touch().map(|m| m.center_pos), i.modifiers.command));
    if (zd - 1.0).abs() > 1e-4 && !cmd && st.game.is_none() && !asleep {
        if pinch_at.or(ptr).is_some_and(|q| rect.contains(q) && strolls && !(zd > 1.0 && on_sel(st, q))) {
            st.stroll().push(zd.ln() * 2.2);
        } else if let Some(q) = pinch_at.or(ptr).filter(|q| rect.contains(*q)) {
            let z1 = st.land.step(st.zoom_t, (st.zoom_t * zd).clamp(z_min, system::MAX_ZOOM), t_now);
            st.pan_t = st.alt.aim(st.zoom_t, z1, st.pan_t, q - st.sys.shift - c0);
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
    // Quem anda no túnel leva a régua junto, e a régua leva quem anda.
    let rings = tunnel::cached(ui.ctx(), &tl, lib);
    let held_walk = resp.dragged() || pinch_at.is_some();
    if let Some(c) = st.chrono.as_mut().filter(|_| st.mode == Mode::Timeline) {
        c.t = c.t.clamp(tl.t0 as f64, tl.t1.max(tl.t0) as f64);
        if st.walk.step(&rings, &mut c.t, held_walk, dt, reduced) {
            ui.ctx().request_repaint();
        }
    }
    let when = st.past();
    let fd = match when {
        Some(t) => chrono::apply(&fd, &tl, t),
        None => fd,
    };
    // Nos arranjos de data, quem ainda não chegou tem o seu lugar (e se apaga nele): ninguém some.
    let undone = when.filter(|_| !st.mode.dated());
    st.absent = undone.map(|t| chrono::absent(&tl, t)).unwrap_or_default();
    let meta_v = undone.and_then(|t| chrono::meta_pos(&tl.shots, t)).map(|pos| meta::MetaView { pos });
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
    if panning && ptr_raw.is_some() && strolls && !lassoing {
        if !resp.drag_started() {
            st.stroll().drag(resp.drag_delta());
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if panning && ptr_raw.is_some() && st.grav.hold.is_none() && !lassoing {
        st.follow = None;
        // No quadro em que o arrasto começa o céu espera: primeiro se vê se a mão pegou uma estrela
        // (com o céu já andando, ela escapava de um gesto rápido). Ninguém pego: anda lá embaixo.
        // Com o sistema de alguém inteiro na tela, não há para onde levar o céu.
        let whole = st.sys.w > 0.0 && st.zoom_t <= system::LAND * 1.001;
        let d = if resp.drag_started() || whole { Vec2::ZERO } else { resp.drag_delta() };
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
        open_sheet(st, cx, id, t_now);
    }
    laps.lap("céu · câmera");
    // --- Arranjos: o lugar de cada estrela (0–1 no quadro) no de agora ---
    let els = &lib.elements;
    let mut order: Vec<&Resonator> = lib.resonators.iter().collect();
    order.sort_by_key(|r| r.source_order);
    let mut stars: Vec<Star> = vec![];
    for r in &order {
        let Some(e) = els.iter().find(|e| e.id == r.element_id) else { continue };
        let syn = graph.pos.get(&r.id).copied().unwrap_or(pos2(0.5, 0.5));
        stars.push(Star { r, syn, size: if r.rarity >= 5 { 3.6 } else { 2.4 }, color: element_color(&e.key), here: 1.0, delay: Rng::new(r.id as u64 + 3).next() * 0.3 });
    }
    let star_ix: HashMap<u32, usize> = stars.iter().enumerate().map(|(i, s)| (s.r.id, i)).collect();
    let idx_of = |id: u32| star_ix.get(&id).copied();
    // O Céu tem o arranjo dele; os outros três dão lugar, rosto e força a cada uma (ver `stage`).
    let staged = st.mode != Mode::Synergy;
    let mouth = tunnel::Mouth::new(plot, &st.walk);
    if st.mode == Mode::Timeline && !reduced {
        let to = ptr.map_or(Vec2::ZERO, |q| (q - c0) / plot.size() * -34.0);
        if st.walk.look(to, dt) {
            ui.ctx().request_repaint();
        }
    }
    let peak = summit::cached(ui.ctx(), cx, lib);
    let low = summit::ground(&peak, &stars.iter().map(|s| s.r.id).collect::<Vec<_>>());
    let slope = summit::Slope::new(plot, &peak, low.len());
    let risen = summit::risen(&peak, when, st.chrono.is_some_and(|c| c.playing));
    let el_ids: Vec<u32> = els.iter().map(|e| e.id).collect();
    let climates = climate::map(&el_ids, &stars.iter().map(|s| (s.r.id, s.r.element_id, graph.height.get(&s.r.id).copied().unwrap_or(0.0), s.r.source_order)).collect::<Vec<_>>(), plot);
    let five = |id: u32| lib.resonator(id).is_some_and(|r| r.rarity >= 5);
    let spots: HashMap<u32, stage::Spot> = match st.mode {
        Mode::Synergy => HashMap::new(),
        Mode::Timeline => tunnel::spots(&rings, &st.walk, &mouth, plot, &tl, when),
        Mode::Elements => climates.spots(plot, st.orbit_t as f32 * 0.02, st.zoom, &five),
        Mode::Summit => summit::spots(&peak, &low, &slope, plot, &risen),
    };
    let spot_of = |id: u32| spots.get(&id).copied().unwrap_or_default();

    // Voo entre arranjos.
    let mk = if reduced { 1.0 } else { ((t_now - st.mode_t0) as f32 / 1.15).clamp(0.0, 1.0) };
    // Peso de cada arranjo para a decoração (faixas, rótulos, singularidade). Cada um anima
    // sozinho a partir do valor atual: trocar no meio do voo continua de onde estava.
    let mode = st.mode;
    let mode_w = |m: Mode| if reduced { f32::from(mode == m) } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_mode_w", m as usize)), mode == m, 1.15) };
    // As posições são calculadas no arranjo de destino (órbitas incluídas); o voo mistura no fim,
    // a partir do retrato de onde cada estrela estava na tela quando o arranjo mudou.
    let fly_k = |s: &Star| smooth((mk - s.delay) / 0.7);
    let world_of = |u: Pos2| plot.min + u.to_vec2() * plot.size();
    let mut units: Vec<Pos2> = stars.iter().map(|s| if staged { spot_of(s.r.id).u } else { s.syn }).collect();
    for s in stars.iter_mut() {
        let to = if staged { spot_of(s.r.id).a } else { 1.0 };
        s.here = st.mode_snap.get(&s.r.id).filter(|_| mk < 1.0).map_or(to, |x| egui::lerp(x.1.a..=to, smooth(fly_k(s))));
    }
    let kin = Kin::of(st.mode, &graph, &climates, lib, plot);

    // Voo da câmera pedido (busca, painel, mini-mapa). Quem tem constelação aparece nela inteira.
    let set_of: HashMap<u32, usize> = graph.groups.iter().enumerate().flat_map(|(g, (_, m, _))| m.iter().map(move |id| (*id, g))).collect();
    let scenic = st.mode == Mode::Synergy && st.on(Layer::Constellations);
    if let Some(id) = st.fly.take() {
        // De dentro de um sistema a viagem é até o sistema do outro, sem sair do zoom.
        let seen = |id: &&u32| idx_of(**id).is_some_and(|i| !st.hidden.contains(&stars[i].r.element_id) && !st.absent.contains(*id) && (st.rarity == 0 || stars[i].r.rarity == st.rarity));
        let whole = |g: &usize| scenic && st.sys.w <= 0.0 && !st.eaten.contains(&graph.groups[*g].2) && graph.groups[*g].1.iter().filter(seen).count() >= 2;
        if let Some(g) = set_of.get(&id).copied().filter(whole) {
            // Já está à vista, na constelação em cena: a câmera fica.
            let q = handoff::star_at(ui.ctx(), id);
            if st.alt.scene(g) < 0.9 || st.zoom_t > system::PRELOCK || !q.is_some_and(|q| plot.shrink(24.0).contains(q)) {
                st.alt.go = Some(g);
            }
        } else if let Some(i) = idx_of(id) {
            // No túnel, ir até alguém é andar até a versão em que essa pessoa chegou.
            if let Some(ring) = rings.of(id).filter(|_| st.mode == Mode::Timeline) {
                st.stroll().go(ring);
            }
            if staged && st.zoom_t <= 1.001 {
                // Já está tudo no quadro.
                st.follow = None;
            } else {
                st.zoom_t = st.zoom_t.max(1.8);
                st.pan_t = -(world_of(units[i]) - c0) * st.zoom_t;
                st.follow = Some((id, Vec2::ZERO));
            }
        }
    }
    // Um ponto do mini-mapa vai para o meio da tela, preso à estrela mais perto dele (o céu gira).
    if let Some(u) = st.pan_to.take() {
        st.zoom_t = if st.zoom_t < 1.5 { 2.0 } else { st.zoom_t.min(system::PRELOCK * 0.9) };
        st.pan_t = -(world_of(u) - c0) * st.zoom_t;
        st.alt.go = None;
        st.follow = st.last_u.iter().min_by(|a, b| a.1.distance(u).total_cmp(&b.1.distance(u))).map(|(id, at)| (*id, u - *at));
    }
    // Enquadrar: as estrelas visíveis ocupam a área livre (com folga para os nomes embaixo e o
    // giro das órbitas), em vez do zoom fixo que deixava o céu miúdo no meio da tela.
    if std::mem::take(&mut st.fit_req) {
        // Os outros arranjos já são feitos do tamanho do quadro.
        let pts: Vec<Pos2> = if staged {
            vec![]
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
        if st.mode == Mode::Synergy {
            st.alt.frame(st.zoom_t, st.pan_t);
        }
        // Debaixo da Galáxia a câmera já está no lugar quando as constelações aparecem.
        if asleep {
            (st.zoom, st.pan) = (st.zoom_t, st.pan_t);
        }
    }
    // A caminho de uma constelação, ela pode andar (o céu gira): o alvo vai junto.
    if let Some(pan) = st.alt.chase() {
        st.pan_t = pan;
    }
    // Perto, uma estrela ou uma constelação da borda do céu também precisa chegar ao meio do quadro.
    let slack = plot.size() * 0.6 * if st.sys.id.is_some() && st.zoom_t >= system::PRELOCK { 1.0 } else { st.alt.slack() };
    // Tela estreita (celular): o quadro, descontados os painéis, pode ficar com largura negativa;
    // o limite nunca fica negativo (clamp com mínimo > máximo derrubava o app).
    let lim = (plot.size().max(Vec2::ZERO) * (st.zoom_t - 1.0).max(0.0) / 2.0 + vec2(160.0, 120.0) + slack.max(Vec2::ZERO)).max(Vec2::ZERO);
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
    // Descansando, a viagem é para ser vista.
    let pace = if st.rest.is_some() { 2.6 } else { 11.0 };
    let a = if reduced { 1.0 } else { 1.0 - (-dt * pace).exp() };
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

    dust(ui, &p, st, rect, c0, zoom, pan, now, reduced);

    laps.lap("céu · arranjos");
    // --- Entrada: as estrelas acendem em sequência, a partir de quem está em cena ---
    let since = (t_now - st.enter_t) as f32;
    let sw_o = st.sel.or(st.cast.lead()).and_then(idx_of).map_or(c0, |i| screen[i]);
    let reach = [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].iter().map(|q| q.distance(sw_o)).fold(0.0, f32::max) + 90.0;
    // Vindo da grade de Resonators, quem acende as estrelas são os cards voltando (`handoff`).
    let handing = handoff::to_sky(ui.ctx());
    let sweep_r = if reduced || handing { f32::MAX } else { ease_out(since / 1.4) * reach };
    if !reduced && !handing && since < 1.7 {
        ui.ctx().request_repaint();
    }

    laps.lap("céu · entrada");
    // --- Decoração de cada arranjo ---
    let w_tl = mode_w(Mode::Timeline);
    let w_el = mode_w(Mode::Elements);
    // Camadas do Céu com transição (ligar/desligar esmaece em vez de piscar).
    let layer_k = |l: Layer| if reduced { if st.on(l) { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", l as usize)), st.on(l), 0.35) };
    // Uma camada vale onde faz sentido (ver `SkyState::available`), com o mesmo desenho em todos.
    let w_web = layer_k(Layer::Synergy);
    let w_con = layer_k(Layer::Constellations);
    let w_amb = layer_k(Layer::Ambience);
    let w_bh = layer_k(Layer::BlackHole);
    // Órbitas: no Céu, as constelações em volta do centro; em Elementos, cada clima em volta do centro
    // dele (já está em `spots`; aqui só anda a fase). Posições: só o arranjo de destino (o voo cuida da
    // passagem). Desenho: peso animado.
    let k_orb = if reduced { 0.0 } else { layer_k(Layer::Orbits) };
    let w_orb = if staged { 0.0 } else { k_orb };
    let w_orb_draw = k_orb * mode_w(Mode::Synergy);
    if st.mode == Mode::Elements && k_orb > 0.0 {
        st.orbit_t += (dt * k_orb * orbit_pace(ui.ctx(), st)) as f64;
        crate::motion::ambient(ui.ctx(), 33);
    }
    let w_pk = mode_w(Mode::Summit);

    laps.lap("céu · decoração");
    // --- Buraco negro ---
    // Quem não tem laço nenhum nos guias (ninguém leva para o time) e quem você jogou nele orbitam
    // o disco de acreção. Entrar é uma espiral; o resgate (clique) devolve a estrela ao lugar dela
    // pelo caminho inverso.
    // Sem nenhum laço no grafo (guias não sincronizados, como na web, onde o servidor deles bloqueia
    // o navegador) não há como saber quem ficou de fora: ninguém é esquecido.
    // Arrastar leva o conjunto inteiro (a constelação ou o clima: `st.eaten`, na parte da gravidade);
    // com Ctrl, vai só aquela estrela (`st.swallowed`). Quem tem conjunto nunca é esquecido.
    let sky = st.mode == Mode::Synergy;
    let bodied = matches!(st.mode, Mode::Synergy | Mode::Elements);
    let forgotten = |id: u32| !graph.edges.is_empty() && graph.neighbors(id).is_empty() && !st.rescued.contains(&id);
    let sinks = |id: u32| st.swallowed.contains(&id) || (forgotten(id) && !kin.of.contains_key(&id));
    let mut in_hole: Vec<usize> = if w_bh > 0.01 { stars.iter().enumerate().filter(|(_, s)| sinks(s.r.id)).map(|(i, _)| i).collect() } else { vec![] };
    // Um só, no centro: o céu gira em volta dele e é ele que engole.
    let hole = to_screen(world_of(pos2(0.5, 0.5)));
    let hr = (CORE_R * zoom.sqrt()).clamp(11.0, 26.0);
    // Lugar no disco da k-ésima estrela, espalhadas pelo ângulo áureo: ninguém muda de lugar
    // quando chega mais gente.
    let orbit = |k: usize, id: u32| -> Pos2 {
        let ring = (k % 3) as f32;
        let rr = hr * (1.75 + 0.7 * ring);
        let w = if reduced { 0.0 } else { 0.45 / (1.0 + 0.6 * ring) };
        let a = k as f32 * 2.399_963 + Rng::new(id as u64 + 11).next() * 0.7 + now * w;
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
        let target = orbit(k, id);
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
                let from = orbit(0, *id);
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
        // Com uma constelação em cena, o céu para de girar em volta dela.
        st.orbit_t += (dt * w_orb * orbit_pace(ui.ctx(), st) * (1.0 - st.alt.w)) as f64;
        let phase = st.orbit_t as f32;
        let held = |i: usize| in_hole.contains(&i);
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
        let groups: Vec<(u32, &[u32], Color32)> = graph.groups.iter().enumerate().map(|(g, (h, m, _))| (*h, m.as_slice(), CONSTELLATION[g % CONSTELLATION.len()])).collect();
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
                screen[i] = screen[i].lerp(rot, w_orb);
            }
            // (2) o grupo inteiro em volta do centro, com o MESMO ângulo para todos: o céu gira
            // como um disco. Kepler (cada raio na sua velocidade) fazia as de dentro alcançarem
            // e atravessarem as de fora com o tempo; assim a distância entre constelações nunca
            // muda. Uma volta a cada ~10 min.
            let ang = phase * 0.0105;
            let before = screen[hi];
            let after = spin(before, core, ang, squash);
            let shift = (after - before) * w_orb;
            for m in members.iter() {
                if let Some(i) = idx_of(*m).filter(|i| !held(*i)) {
                    screen[i] += shift;
                    done[i] = true;
                }
            }
            shifts.push((units[hi], shift));
            shift_g.push(g);
        }
        // (3) Constelações nunca se encostam. A elipse da órbita aproxima do centro quem passa em
        // cima ou embaixo, mas o tamanho da constelação não encolhe junto. Cada uma vira um disco
        // (estrelas, emblema e o nome embaixo) e os discos se empurram até sobrar folga; o peso é
        // o número de estrelas, então a grande do centro quase não se mexe. Só depende das
        // posições do quadro, então o movimento segue contínuo.
        let disks: Vec<(usize, Vec<usize>, Pos2, f32, f32)> = groups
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
                let r_fig = graph
                    .figures
                    .get(g)
                    .and_then(Option::as_ref)
                    .and_then(|f| {
                        let at: Vec<(Pos2, Pos2)> = graph.groups[g].1.iter().filter_map(|m| Some((*f.at.get(m)?, screen[idx_of(*m)?]))).collect();
                        let fit = figure_fit(&at)?;
                        Some(fit.map(vec2(0.5, 0.5)).distance(c) + fit.side() * 0.56 + 22.0)
                    })
                    .unwrap_or(0.0);
                let r_seen = r_stars.max(r_fig) + 18.0;
                let r = r_stars + (r_seen - r_stars) * w_con;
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
            let off = *off * w_orb;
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
            let grow = hr / CORE_R;
            let (ex, ey) = (64.0 * grow + stars[i].size * scale, 34.0 * grow + stars[i].size * scale);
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
        for (_, members, col) in groups.iter() {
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
    let mut fly: Vec<f32> = vec![1.0; stars.len()];
    if mk < 1.0 {
        for (i, s) in stars.iter().enumerate() {
            let Some((a, look)) = st.mode_snap.get(&s.r.id).copied() else { continue };
            let (from, to) = (to_screen(world_of(a)), screen[i]);
            let path = |k: f32| from.lerp(to, k) + vec2(0.0, (k * PI).sin() * -0.03 * plot.height() * zoom);
            fly[i] = fly_k(s);
            stage::trail(&p, path, fly[i], s.color, s.here.max(look.a * (1.0 - fly[i])));
            screen[i] = path(fly[i]);
            units[i] = a.lerp(units[i], fly[i]);
        }
    }
    // Câmera presa ao foco: o alvo é onde a estrela está AGORA (depois das órbitas), não a
    // posição fixa do arranjo — senão o zoom mira um lugar de onde a constelação já saiu.
    if let Some((id, off)) = st.follow {
        match idx_of(id) {
            Some(i) if w_orb > 0.001 || staged => {
                let target = screen[i] + off * plot.size() * zoom;
                st.pan_t = st.pan + (c0 - target);
            }
            Some(_) => {}
            None => st.follow = None,
        }
    }
    // A constelação em cena fica parada na tela: a câmera acompanha o giro do céu e o quadro que muda
    // de tamanho. Medido em repouso, antes da mão (puxar uma estrela não leva a câmera).
    let still = {
        let g = st.alt.g.filter(|_| scenic && st.follow.is_none() && st.sys.w <= 0.0);
        let ids: Vec<usize> = g.map(|g| graph.groups[g].1.iter().filter_map(|id| idx_of(*id)).filter(|i| !in_hole.contains(i)).collect()).unwrap_or_default();
        let mid = (!ids.is_empty()).then(|| ids.iter().fold(Vec2::ZERO, |a, i| a + (screen[*i] - c0 - pan) / zoom) / ids.len() as f32);
        let d = st.alt.drift(mid);
        st.pan -= d * st.zoom;
        st.pan_t -= d * st.zoom_t * st.alt.bound(st.zoom_t);
        d == Vec2::ZERO && !moving
    };
    // --- Gravidade: cada constelação (no Céu) e cada clima (em Elementos) é um corpo só (ver `gravity`).
    // No Tempo e em Convocações o lugar é um dado: ninguém puxa ninguém ---
    // Antes de tudo que lê `screen`: linhas, emblema, nome e cliques vão junto com as estrelas.
    let lift_px = plot.height() * 0.12 * zoom.sqrt();
    let focal = plot.height() * 1.4;
    let to_sky = |q: Pos2| (q - c0 - pan) / zoom;
    // Quanto cada estrela está fora do buraco negro (1 = no lugar dela) e quanto o conjunto dela
    // está parado (1 = em repouso): em movimento, a separação entre estrelas não empurra ninguém.
    let mut pres = vec![1.0f32; stars.len()];
    let mut calm = vec![1.0f32; stars.len()];
    // Com Ctrl, o puxão é numa estrela só: a mão larga o conjunto (ele volta ao lugar) sem soltar a
    // estrela, e largar a tecla o traz de novo.
    // Quanto a mão tirou cada uma do lugar (na tela).
    let mut body_off = vec![Vec2::ZERO; stars.len()];
    let solo = bodied && w_bh > 0.5 && ui.input(|i| i.modifiers.command);
    let sky_ptr = st.grav.hold.filter(|_| !solo).and_then(|h| {
        let q = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()))?;
        Some(to_sky(depth::unproject(q, graph.height.get(&h.star).copied().unwrap_or(0.0) * lift_px, c0, st.depth.tilt, focal)))
    });
    if !bodied {
        st.grav.clear();
    }
    if !sky {
        st.emerge = None;
    }
    // Os conjuntos só são montados quando algo se move (ou alguém está no buraco negro).
    // Quem já está no disco por conta própria fica fora do conjunto: a figura se mexe sem ela.
    let alone = in_hole.clone();
    let mut sets: Vec<gravity::Set> = vec![];
    let mut set_ix: Vec<Vec<usize>> = vec![];
    if bodied {
        if sky && !st.grav.seeded && !asleep {
            // Quem chegou desde a última visita cai do alto no lugar da figura (uma vez por sessão).
            st.grav.seeded = true;
            for (k, id) in fd.newcomers.iter().enumerate().filter(|_| !reduced) {
                st.grav.drop_in(*id, vec2(0.0, -rect.height() * (0.55 + 0.1 * k as f32) / zoom));
            }
        }
        if st.grav.busy() || !st.eaten.is_empty() || st.emerge.is_some() {
            (sets, set_ix) = star_sets(&kin, &stars, sky.then_some(&st.bones), &alone, |i| to_sky(screen[i]));
        }
        // Voltando da Galáxia: as constelações saem do centro, uma de cada vez e já em conjunto.
        match st.emerge {
            Some((t0, false)) => {
                let mut k = 0;
                for (g, s) in sets.iter().enumerate().filter(|(_, s)| !s.ids.is_empty()) {
                    let first = graph.groups.get(g);
                    if first.is_none_or(|x| w_bh <= 0.01 || !st.eaten.contains(&x.2)) {
                        st.grav.pass(g, s, first.map(|x| x.0), false, t0 + 0.06 * k as f64);
                        k += 1;
                    }
                }
                st.emerge = Some((t0, true));
            }
            Some((t0, true)) if t_now - t0 > 0.1 && !st.grav.busy() => st.emerge = None,
            _ => {}
        }
    }
    // Quem sai do centro sai dele mesmo com a camada Buraco negro desligada.
    let w_pass = if st.emerge.is_some() { 1.0 } else { w_bh };
    if !sets.is_empty() {
        let eaten = |g: usize| w_bh > 0.01 && kin.name(g).is_some_and(|x| st.eaten.iter().any(|e| e == x));
        let gone: Vec<usize> = (0..sets.len()).filter(|g| eaten(*g) || sets[*g].ids.is_empty()).collect();
        if !reduced {
            // Só as constelações se inclinam umas para as outras (é quem joga junto); os climas só abrem
            // passagem.
            st.grav.step(&sets, if sky { &graph.bridges } else { &[] }, sky_ptr, &gone, dt, t_now);
        }
        let w_sky = mode_w(st.mode);
        // Quantas já têm lugar no disco (as que entraram sozinhas vêm primeiro).
        let mut seats = alone.len();
        for g in 0..sets.len() {
            let off = if reduced { vec![Vec2::ZERO; sets[g].ids.len()] } else { st.grav.offsets(g, &sets[g]) };
            let inside = eaten(g);
            for (k, &i) in set_ix[g].iter().enumerate() {
                body_off[i] = off[k] * zoom;
                screen[i] += body_off[i];
                calm[i] = (1.0 - off[k].length() * zoom / 40.0).clamp(0.0, 1.0);
                let here = if reduced { f32::from(!inside) } else { st.grav.presence(g, k, inside, t_now) };
                if here >= 1.0 || w_pass <= 0.01 {
                    continue;
                }
                let seat = orbit(seats, stars[i].r.id);
                seats += 1;
                pres[i] = 1.0 - w_pass * w_sky * (1.0 - here);
                // Espiral até o disco: o raio encolhe e o ângulo acelera perto do fim.
                let q = 1.0 - pres[i];
                let d = Vec2::angled((screen[i] - hole).angle() + q * q * 3.4) * (screen[i] - hole).length();
                screen[i] = hole + d * pres[i] + (seat - hole) * q;
                stars[i].size *= egui::lerp(0.5..=1.0, pres[i]);
                calm[i] = 0.0;
                if pres[i] < 0.02 {
                    in_hole.push(i);
                }
            }
        }
        if st.grav.busy() {
            ui.ctx().request_repaint();
        }
    }
    let in_hole = in_hole;
    // Retrato do quadro (antes da lente do buraco negro, que é refeita a cada quadro).
    st.last_u.clear();
    for (i, s) in stars.iter().enumerate() {
        let w = c0 + (screen[i] - c0 - pan) / zoom;
        st.last_u.insert(s.r.id, ((w - plot.min) / plot.size()).to_pos2());
    }
    // --- Profundidade: paralaxe no arrasto e o plano inclinado (ver `depth`) ---
    // Tudo depois daqui (constelações, teia, rótulos, hit-test) lê `screen` já projetado.
    if st.depth.step(pan, dt, reduced) {
        ui.ctx().request_repaint();
    }
    let tilt = st.depth.tilt;
    let par = if tiltable { st.depth.par } else { Vec2::ZERO };
    let plane = |q: Pos2| depth::foot(q, c0, tilt, focal);
    if tilt > 1e-4 || par != Vec2::ZERO {
        let tk = (tilt / depth::MAX_TILT).clamp(0.0, 1.0);
        let on = |s: &Star| !st.hidden.contains(&s.r.element_id) && !st.absent.contains(&s.r.id) && (st.rarity == 0 || s.r.rarity == st.rarity);
        for (i, s) in stars.iter_mut().enumerate() {
            // No disco do buraco negro, a estrela fica no chão com ele.
            let z = graph.height.get(&s.r.id).copied().unwrap_or(0.0) * pres[i];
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
    // --- As três alturas: qual constelação está em cena e quem mostra o rosto (ver `heights`) ---
    let (hidden_els, rarity_f, absent) = (st.hidden.clone(), st.rarity, st.absent.clone());
    let passes = |s: &Star| !hidden_els.contains(&s.r.element_id) && !absent.contains(&s.r.id) && (rarity_f == 0 || s.r.rarity == rarity_f);
    // No túnel, quem está longe demais (ou já passou pela câmera) não responde ao mouse.
    let visible = |s: &Star| passes(s) && s.here > 0.2;
    // Quem está de fato em cada constelação neste quadro, e o disco que cabe as estrelas e o emblema.
    let crews: Vec<Vec<usize>> = graph.groups.iter().map(|(_, m, _)| m.iter().filter_map(|id| idx_of(*id)).filter(|i| visible(&stars[*i]) && !in_hole.contains(i)).collect()).collect();
    let disc_of = |g: usize, at: &[Pos2]| -> Option<heights::Disc> {
        let ids = &crews[g];
        if ids.len() < 2 || ids.iter().any(|i| pres[*i] < 0.7) {
            return None;
        }
        let mut b = Rect::from_points(&ids.iter().map(|i| at[*i]).collect::<Vec<_>>());
        let fit = graph.figures.get(g).and_then(Option::as_ref).and_then(|f| figure_fit(&ids.iter().filter_map(|i| Some((*f.at.get(&stars[*i].r.id)?, at[*i]))).collect::<Vec<_>>()));
        if let Some(fit) = fit {
            b = b.union(Rect::from_center_size(fit.map(vec2(0.5, 0.5)), Vec2::splat(fit.side() * 0.86)));
        }
        let c = b.center();
        Some(heights::Disc { at: c, r: ids.iter().map(|i| at[*i].distance(c)).fold(fit.map_or(0.0, |f| f.side() * 0.43), f32::max) })
    };
    let discs: Vec<Option<heights::Disc>> = if scenic && !asleep && w_con > 0.5 { (0..crews.len()).map(|g| disc_of(g, &screen)).collect() } else { vec![] };
    let side = plot.size().min_elem().max(1.0);
    let cam = heights::Cam { c0, zoom, pan };
    let hand = st.grav.hold.is_some() || st.grav.busy();
    st.alt.step(&discs, cam, side, pinch_at.or(ptr).filter(|_| !panning), st.sel.and_then(|id| set_of.get(&id).copied()), still && !hand, dt, reduced);
    st.alt.tick(t_now);
    if !scenic {
        st.alt.go = None;
    } else if !discs.is_empty() {
        if let Some((g, d)) = st.alt.go.take().and_then(|g| Some((g, discs[g]?))) {
            (st.zoom_t, st.pan_t) = st.alt.enter(g, d, cam, side);
            st.follow = None;
            st.fling = Vec2::ZERO;
        }
    }
    if st.alt.busy() {
        ui.ctx().request_repaint();
    }
    let hushed: Vec<f32> = stars.iter().map(|s| st.alt.hush(set_of.get(&s.r.id).copied())).collect();
    let in_scene: Vec<f32> = stars.iter().map(|s| set_of.get(&s.r.id).map_or(0.0, |g| st.alt.scene(*g))).collect();
    // Meia largura do nome de cada um na constelação em cena.
    let name_w: Vec<f32> = stars.iter().map(|s| set_of.get(&s.r.id).map_or(46.0, |g| heights::cell(crews[*g].len(), plot.size()))).collect();
    // O rosto de cada estrela: quanto aparece e o raio dele inteiro. Fora das constelações, a lente do
    // mouse e o zoom mandam; nelas, só a guia tem rosto até a constelação se acender ou entrar em cena.
    let zoom_f = ((zoom - 1.7) / 1.3).clamp(0.0, 1.0);
    let grow = zoom.sqrt().clamp(0.8, 2.4);
    let mut faces: Vec<(f32, f32)> = vec![];
    for (i, s) in stars.iter().enumerate() {
        let own = if s.r.rarity >= 5 { 16.0 } else { 13.0 } * (1.0 + zoom_f * 0.4);
        let group = set_of.get(&s.r.id).copied().filter(|_| w_con > 0.0);
        let Some((g, d)) = group.and_then(|g| Some((g, discs.get(g).copied().flatten()?))) else {
            faces.push((zoom_f * (1.0 - hushed[i]), own));
            continue;
        };
        let guide = graph.groups[g].0 == s.r.id;
        let n = crews[g].len();
        // No Céu, o rosto cabe no espaço que a constelação dá a cada um.
        let far = (d.r * (0.30 / n as f32).sqrt()).clamp(9.0, own) * if guide { 1.12 } else { 1.0 };
        let near = heights::portrait(n, d.r) * if guide { 1.2 } else { 1.0 };
        let shown = st.alt.face(Some(g), guide).max(zoom_f * (1.0 - hushed[i]));
        faces.push((shown * w_con, egui::lerp(far..=near, in_scene[i])));
    }
    // Nos outros arranjos o rosto é o que o lugar pede. Na viagem de um para o outro, ela é luz.
    for (i, s) in stars.iter().enumerate() {
        if staged {
            let sp = spot_of(s.r.id);
            faces[i] = (sp.face, (sp.r * zoom.powf(0.6)).min(sp.r.max(64.0)) * if pres[i] < 1.0 { egui::lerp(0.4..=1.0, pres[i]) } else { 1.0 });
        }
        if let Some((_, from)) = st.mode_snap.get(&s.r.id).filter(|_| fly[i] < 1.0) {
            let l = stage::Look::between(*from, stage::Look { face: faces[i].0, r: faces[i].1, a: s.here }, fly[i]);
            faces[i] = (l.face, l.r);
        }
        if in_hole.contains(&i) {
            faces[i].0 = 0.0;
        }
    }
    // Andou no tempo e deixou para trás quem estava em foco: solta.
    if st.mode == Mode::Timeline && mk >= 1.0 && !moving && st.sel.and_then(idx_of).is_some_and(|i| stars[i].here < 0.12 && st.walk.at == st.walk.to) {
        st.select(None, t_now);
    }
    st.last_look = stars.iter().zip(&faces).map(|(s, f)| (s.r.id, stage::Look { face: f.0, r: f.1, a: s.here })).collect();
    // Nada de rostos empilhados, e as linhas e o emblema leem o lugar final de cada um.
    let mut boxes = None;
    if !discs.is_empty() {
        let free: Vec<usize> = (0..stars.len()).filter(|i| visible(&stars[*i]) && !in_hole.contains(i) && calm[*i] > 0.0).collect();
        let half: Vec<Vec2> = (0..stars.len())
            .map(|i| {
                let pr = egui::lerp(stars[i].size * grow..=faces[i].1, faces[i].0);
                // Em cena, cada um tem o nome embaixo.
                Vec2::splat(pr + 4.0) + vec2((name_w[i] - pr).max(0.0), 9.0) * in_scene[i]
            })
            .collect();
        spread(&mut screen, &free, &half, &calm);
        boxes = Some((free, half));
    }
    // --- Quem está em cena abre o aro da estrela (ver `cast`): as vizinhas dão lugar ---
    let ports: Vec<(usize, cast::Port)> = st.cast.ports().filter_map(|x| Some((idx_of(x.id)?, x))).collect();
    // Em Convocações a altura é o dado: ninguém sai da sua coluna.
    for (o, port) in ports.iter().filter(|x| x.1.room > 0.0 && st.mode != Mode::Summit) {
        let at = screen[*o];
        for i in (0..stars.len()).filter(|i| i != o && !in_hole.contains(i)) {
            screen[i] = cast::apart(screen[i], at, *port);
        }
    }
    // Dar lugar aperta quem já estava perto da borda: as vizinhas se afastam de novo entre si.
    if let Some((mut free, half)) = boxes.filter(|_| ports.iter().any(|x| x.1.room > 0.0)) {
        free.retain(|i| ports.iter().all(|x| x.0 != *i || x.1.room <= 0.0));
        spread(&mut screen, &free, &half, &calm);
    }
    let port_r = |i: usize| ports.iter().filter(|x| x.0 == i).map(|x| x.1.r).fold(0.0, f32::max);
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
        // Quem a rolada mirou desde o Céu, se ninguém está escolhido.
        let mark = st.alt.mark(t_now).filter(|_| st.sel.is_none());
        let id = if w_sys > 0.0 { system::choose(st.sel, st.sys.id, &cands, exists, at) } else { system::choose(st.sel, mark, &cands, exists, at).or(st.sys.id.filter(|id| exists(*id))) };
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
                // No pouso a pessoa fica no meio, venha a rolada de onde vier; mais perto, a câmera anda
                // só o que o zoom abriu para os lados.
                if st.zoom_t >= system::ENTER {
                    let room = plot.size() * 0.5 * (st.zoom_t / system::LAND - 1.0).max(0.0);
                    let off = u * st.zoom_t + st.pan_t;
                    st.pan_t += off.clamp(-room, room) - off;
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
    // Buracos negros deste quadro (centro, raio, opacidade, alvo de soltar): só o halo sai aqui; o
    // disco espera os emblemas, para tapar o que está atrás dele.
    let mut holes: Vec<(Pos2, f32, f32, bool)> = vec![];
    // Um aro aberto em cima do centro do céu: o buraco negro dá a vez a quem está em cena.
    let clear = 1.0 - ports.iter().map(|(o, x)| x.room * smooth((x.r * 1.9 - screen[*o].distance(hole)) / (x.r * 0.6))).fold(0.0, f32::max);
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
        // Sem a camada Buraco negro, ele fica só como o eixo do giro: o mesmo desenho, sem engolir.
        let sa = a * (1.0 - w_bh) * (1.0 - st.alt.w) * clear;
        if sa > 0.01 {
            hole_halo(&p, hole, hr, sa);
            holes.push((hole, hr, sa, false));
            let hit = Rect::from_center_size(hole, Vec2::splat(44.0));
            let cresp = ui.interact(hit, egui::Id::unique("sky_tethys_core"), Sense::click());
            if cresp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let what = "Tudo gira em volta dele. Com a camada **Buraco negro** ligada, ele também engole o que você arrasta até aqui.\nA camada **Órbitas** desliga o giro.";
            if super::rich_tip(cresp, Some("Centro do Céu"), "Buraco negro", what, Some("Clique: minijogos")).clicked() {
                st.game = Some(games::Game::new(games::Kind::Quiz, hole, t_now, lib));
            }
        }
    }
    // Com o buraco negro ligado, ele pesa: (1) lente fraca permanente — as estrelas perto do
    // horizonte se afastam um pouco e giram de leve em volta dele (arrasto de referencial);
    // (2) quem entra é esticado (espaguetificação) e o buraco solta dois jatos relativísticos;
    // (3) duplo clique nele ejeta todo mundo de volta, com onda de choque; (4) passar o mouse
    // mostra o nome de quem orbita o disco.
    if w_bh > 0.01 {
        let reach = hr * 9.0;
        // Só as soltas: dobrar uma estrela sozinha rasgaria o conjunto dela.
        for i in (0..screen.len()).filter(|i| !in_hole.contains(i) && pres[*i] >= 1.0 && !kin.of.contains_key(&stars[*i].r.id)) {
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
                let target = orbit(k, id);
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
    let mut on_core = false;
    // Lugar do nome do buraco negro (os nomes das constelações desviam dele).
    let mut hole_label: Option<Rect> = None;
    // Com uma constelação em cena, o centro do céu sai do caminho: ele ficaria no meio dos retratos.
    let w_hole = w_bh * (1.0 - st.alt.w) * clear;
    if w_hole > 0.01 {
        hole_halo(&p, hole, hr, w_hole);
        holes.push((hole, hr, w_hole, st.grav.hold.is_some()));
        let n_in = in_hole.len();
        let g = p.layout_no_wrap(if n_in == 0 { "buraco negro".to_string() } else { format!("buraco negro · {n_in}") }, FontId::proportional(FS_LABEL - 1.0), with_alpha(mix(FAINT, HOLE, 0.35), 0.85 * w_hole));
        // Embaixo, em cima ou dos lados: o lado com menos estrelas por perto (antes ficava
        // sempre embaixo, em cima da constelação vizinha).
        let sz = g.size();
        // O disco é deitado: dos lados ele vai mais longe.
        let (off, side) = (hr * 1.6 + 12.0, hr * 3.0 + 10.0);
        let cands = [
            Rect::from_center_size(hole + vec2(0.0, off + sz.y / 2.0), sz),
            Rect::from_center_size(hole - vec2(0.0, off + sz.y / 2.0), sz),
            Rect::from_center_size(hole + vec2(side + sz.x / 2.0, 0.0), sz),
            Rect::from_center_size(hole - vec2(side + sz.x / 2.0, 0.0), sz),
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
        on_core = hresp.hovered();
        if on_core {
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
            for &i in &alone {
                let id = stars[i].r.id;
                if !st.swallowed.contains(&id) && !st.rescued.contains(&id) {
                    st.rescued.push(id);
                }
                st.hole_anim.insert(id, (t_now, false));
            }
            for name in st.eaten.clone() {
                free_set(st, &kin, &stars, &alone, &name, t_now);
            }
            st.swallowed.clear();
            st.hole_burst = Some(t_now);
        }
        hresp.on_hover_ui(|ui| {
            super::tip_title(ui, "Buraco negro", Some(&format!("{n_in} no disco")));
            super::tip_body(ui, if sky { "Orbita aqui o que você arrastou até ele: constelações inteiras ou uma estrela só. Quem não tem constelação nem laço nos guias também cai no disco." } else { "Orbita aqui o que você arrastou até ele: um clima inteiro ou uma estrela só." });
            super::tip_section(ui, "O que dá para fazer");
            let set = if sky { "**Arraste uma constelação até ele:** ela entra inteira." } else { "**Arraste um clima até ele:** ele entra inteiro." };
            super::tip_body(ui, &format!("{set}\n**Arraste segurando Ctrl:** vai só aquela estrela.\n**Clique num ponto do disco:** devolve.\n**Duplo clique no buraco:** devolve tudo.\n**Clique no buraco:** minijogos.\n**Segure B:** lente gravitacional no cursor."));
        });
        if !reduced {
            crate::motion::ambient(ui.ctx(), 33);
        }
    }
    milky_way(ui, &p, rect, pan, now, reduced, w_amb);
    // No túnel ela cairia em quem não se vê; em Convocações, em cima dos números.
    let fallen = if st.mode.dated() { None } else { meteor(ui, &p, st, rect, t_now, reduced, w_amb, &stars, &screen, idx_of) };
    // --- O que cada arranjo desenha atrás das estrelas (no sistema de alguém, recua com o céu) ---
    let back = 1.0 - 0.94 * w_sys;
    let color_of = |id: u32| idx_of(id).map_or(STAR, |i| stars[i].color);
    if let Some(ring) = tunnel::under(ui, &p, &rings, &st.walk, &mouth, w_tl * back, &tunnel::Cam { to: &to_screen, zoom, reduced }, &color_of).filter(|_| st.mode == Mode::Timeline) {
        st.stroll().go(ring);
    }
    let sel_k = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_climb_dim"), st.sel.is_some(), if reduced { 0.0 } else { crate::motion::QUICK });
    let climb_col = |c: &summit::Climb| match (c.id.and_then(idx_of), c.weapon) {
        (Some(i), _) => (stars[i].color, if passes(&stars[i]) { 1.0 } else { 0.12 }),
        // Um filtro de elemento é de pessoas: as armas recuam.
        _ => (theme::rarity_gradient(5).0, if hidden_els.is_empty() && rarity_f != 4 { 1.0 } else { 0.12 }),
    };
    summit::foot(&p, &peak, &slope, plot, w_pk * back, 1.0 - sel_k, &to_screen);
    let climbed = summit::under(ui, &p, cx.store, &peak, &slope, &risen, &summit::Cam { to: &to_screen, zoom, k: w_pk * back, dim: 1.0 - 0.62 * sel_k }, &climb_col);
    if peak.pulls.is_empty() && st.mode == Mode::Summit && w_sys < 0.5 && summit::empty(ui, plot, &slope, w_pk) {
        cx.actions.push(Action::Go(View::Section(crate::app::Section::Convene)));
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
    let mut g_disk: HashMap<usize, (Pos2, f32, Color32, f32)> = HashMap::new();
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
    // Raio do que se vê de cada estrela (a luz, ou o rosto) e até onde o mouse a pega.
    let own_eye = |i: usize, f: f32| egui::lerp(stars[i].size * grow..=faces[i].1, f);
    for (i, port) in &ports {
        st.cast.measure(port.id, own_eye(*i, faces[*i].0));
    }
    let arriving = st.cast.arriving();
    if let Some((id, i)) = arriving.and_then(|id| Some((id, idx_of(id)?))) {
        st.cast.measure(id, own_eye(i, faces[i].0));
    }
    let eye = |i: usize, f: f32| own_eye(i, f).max(port_r(i));
    let reach = |i: usize, f: f32| 22.0f32.max(eye(i, f) + 2.0);
    let mut dusty: Vec<dust::Emblem> = vec![];
    let dusty_slot = p.add(egui::Shape::Noop);
    if w_con > 0.01 {
        for (g, (hub, members, _)) in graph.groups.iter().enumerate() {
            let ids = &crews[g];
            if ids.len() < 2 {
                continue;
            }
            // Com outra em cena, esta recua.
            let calm_down = (1.0 - 0.86 * st.alt.hush(Some(g))) * (1.0 - 0.9 * w_sys);
            // Atravessando o buraco negro: o emblema e o nome só valem com a figura inteira; cada
            // linha vai até onde as duas pontas dela ainda estão.
            let least = members.iter().filter_map(|id| idx_of(*id)).map(|i| pres[i]).fold(1.0, f32::min);
            let whole = ((least - 0.7) / 0.3).clamp(0.0, 1.0);
            let pts: Vec<Pos2> = ids.iter().map(|i| screen[*i]).collect();
            let c = (pts.iter().fold(Vec2::ZERO, |acc, q| acc + q.to_vec2()) / pts.len() as f32).to_pos2();
            let spread = pts.iter().map(|q| q.distance(c)).sum::<f32>() / pts.len() as f32;
            let col = CONSTELLATION[g % CONSTELLATION.len()];
            let mine = focus_comm.is_some_and(|fc| graph.comm.get(hub) == Some(&fc));
            let allied = graph.comm.get(hub).is_some_and(|c| sentinel_comms.contains(c));
            let dim = if (focus_comm.is_none() && sentinel_comms.is_empty()) || mine { 1.0 } else if allied { 0.75 } else { 0.35 };
            let top3 = g < 3;
            let a = w_con * dim * calm_down;
            // Névoa em duas camadas, centrada no grupo.
            g_disk.insert(g, (c, pts.iter().map(|q| q.distance(c)).fold(0.0, f32::max) + 14.0, col, whole));
            radial(&p, c, Vec2::splat(spread * 2.4 + 40.0), with_alpha(col, 0.05 * a * whole));
            radial(&p, c, Vec2::splat(spread * 1.1 + 16.0), with_alpha(col, 0.045 * a * whole));
            if let Some(f) = graph.figures.get(g).and_then(Option::as_ref).filter(|_| whole > 0.0) {
                let a = a * whole;
                let at: Vec<(Pos2, Pos2)> = ids.iter().filter_map(|i| Some((*f.at.get(&stars[*i].r.id)?, screen[*i]))).collect();
                if let Some(fit) = figure_fit(&at) {
                    let tex = figure_texture(ui.ctx(), cx.store, &f.logo);
                    let lit = mine || search_g == Some(g);
                    // Acesa pelo mouse ou em cena, a poeira sai da guia e forma o emblema.
                    let k = st.alt.emblem(g) * whole;
                    let grain = tex.filter(|_| k > 0.0 && !reduced && dust::ready());
                    let base = if lit { 0.2 } else { 0.13 } * (1.0 + 0.5 * k) * if grain.is_some() { 1.0 - 0.45 * k } else { 1.0 };
                    paint_figure(ui.ctx(), &p, &f.logo, tex, fit, with_alpha(mix(col, STAR, 0.3), base * a), 1.0);
                    if let Some(texture) = grain {
                        let side = Vec2::splat(fit.side());
                        dusty.push(dust::Emblem {
                            texture,
                            rect: Rect::from_center_size(fit.map(vec2(0.5, 0.5)), side),
                            star: idx_of(*hub).map_or(c, |i| screen[i]),
                            color: mix(col, STAR, 0.35),
                            k,
                            alpha: a * k.sqrt() * 0.62,
                            turn: fit.angle(),
                            grains: (side.x * side.x * 0.055).clamp(1200.0, 16_000.0) as u32,
                            t: now,
                        });
                    }
                    // Em foco: o emblema se desenha por cima, mais aceso, num giro de ~1,1 s.
                    if let Some((_, t0)) = st.fig_focus.filter(|f| f.0 == g && !reduced) {
                        let t = ((clock - t0) / 1.1) as f32;
                        if t < 1.0 {
                            ui.ctx().request_repaint();
                            paint_figure(ui.ctx(), &p, &f.logo, tex, fit,with_alpha(mix(col, STAR, 0.5), 0.32 * a), ease_out(t.max(0.01)));
                        }
                    }
                    let faces_at: Vec<(Pos2, f32)> = ids.iter().map(|i| (screen[*i], eye(*i, faces[*i].0) * faces[*i].0)).filter(|x| x.1 > 1.0).collect();
                    arc_boxes.extend(paint_arc_name(&p, fit, &graph.groups[g].2, with_alpha(mix(col, STAR, 0.45), (if lit { 0.75 } else { 0.42 }) * a), &faces_at));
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
            } else if let Some((k, t)) = bones_cache.get(&g).filter(|_| least < 1.0) {
                // Entrando ou saindo do buraco negro: as mesmas linhas de antes, sem refazer.
                let at = |x: usize| k.get(x).and_then(|id| key.iter().position(|o| o == id));
                t.iter().filter_map(|(a, b)| Some((at(*a)?, at(*b)?))).collect()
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
                // Para antes da luz (ou do rosto) de cada ponta.
                let n = d / len;
                let (ru, rv) = (7.0f32.max(eye(ia, faces[ia].0) + 2.0), 7.0f32.max(eye(ib, faces[ib].0) + 2.0));
                if len < ru + rv + 4.0 {
                    continue;
                }
                let (q0, q1) = (pu + n * ru, pv - n * rv);
                let a = a * (pres[ia].min(pres[ib]) * 4.0 - 3.0).max(0.0);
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
            // Quatro pontas na guia, saindo do rosto dela.
            let (q, r) = (screen[ni], eye(ni, faces[ni].0));
            let s4 = if top3 { 7.0 } else { 5.0 };
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                p.line_segment([q + d * (r + 1.0), q + d * (r + s4)], Stroke::new(1.0, with_alpha(mix(col, STAR, 0.5), 0.55 * a)));
            }
            if whole > 0.0 && calm_down > 0.5 {
                const_labels.push((Rect::from_points(&pts), stars[ni].r.id, g, col, pts.len(), top3, (0.6 + 0.4 * dim) * w_con * whole));
            }
        }
        // Pontes entre regiões: constelações cujos Resonators jogam juntos nos guias. Curva suave
        // de borda a borda (arqueada para fora do centro do céu), nas cores das duas pontas, mais
        // grossa quanto mais forte. Acende quando uma das pontas está em foco; as fracas somem.
        laps.lap("céu · constelações (figuras, traço)");
        for &(ga, gb, w) in graph.bridges.iter().filter(|e| e.2 >= BRIDGE_MIN) {
            let (Some(&(ca, ra, cola, wa)), Some(&(cb, rb, colb, wb))) = (g_disk.get(&ga), g_disk.get(&gb)) else { continue };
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
            let alpha = w_con * wa * wb * (1.0 - 0.8 * st.alt.w) * (if lit { 0.55 } else if focus_g.is_some() { 0.08 } else { 0.16 + 0.2 * w });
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
                let through = g_disk.iter().filter(|(g, _)| **g != ga && **g != gb).map(|(_, (c, r, ..))| ((mp.distance(*c) - r - 2.0) / 22.0).clamp(0.0, 1.0)).fold(1.0f32, f32::min);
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
    if !dusty.is_empty() {
        crate::motion::ambient(ui.ctx(), 33);
        p.set(dusty_slot, dust::emblems(rect, dusty));
    }
    // Os climas de Elementos: o tempo que faz em cada um, e o nome embaixo.
    let mut climate_boxes: Vec<Rect> = vec![];
    if w_el > 0.01 {
        let r = climates.reach * zoom;
        let at: Vec<(Pos2, f32, usize)> = climates
            .all
            .iter()
            .map(|c| {
                let ids: Vec<usize> = c.ids.iter().filter_map(|id| idx_of(*id)).collect();
                // O clima vai com o corpo dele: o quanto a mão o levou do lugar.
                let out: Vec<usize> = ids.iter().copied().filter(|i| !in_hole.contains(i)).collect();
                let off = out.iter().fold(Vec2::ZERO, |a, i| a + body_off[*i]) / out.len().max(1) as f32;
                let here = ids.iter().map(|i| if in_hole.contains(i) { 0.0 } else { pres[*i] }).sum::<f32>() / ids.len().max(1) as f32;
                (plane(to_screen(world_of(c.center)) + off), smooth(here * 3.0), ids.iter().filter(|i| visible(&stars[**i]) && !in_hole.contains(i)).count())
            })
            .collect();
        let over = ptr.filter(|_| st.grav.hold.is_none()).and_then(|q| at.iter().position(|(c, here, _)| *here > 0.5 && c.distance(q) < r + 12.0));
        let lit: Vec<f32> = (0..at.len()).map(|k| if reduced { f32::from(over == Some(k)) } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_climate_lit", k)), over == Some(k), 0.25) }).collect();
        let most = lit.iter().copied().fold(0.0, f32::max);
        let now_all: Vec<climate::Now> = climates
            .all
            .iter()
            .zip(&at)
            .enumerate()
            .filter_map(|(k, (c, (at, here, count)))| {
                let e = els.iter().find(|e| e.id == c.element)?;
                Some(climate::Now { at: *at, r, color: element_color(&e.key), key: &e.key, icon: e.icon.clone(), name: loc(&e.name), count: *count, here: *here, lit: lit[k], hush: (most - lit[k]).max(0.0) })
            })
            .collect();
        climate::weather(&p, rect, &now_all, w_el * back, now, reduced);
        // Os nomes chegam depois das estrelas.
        let named = smooth((w_el - 0.6) / 0.4) * back;
        let discs: Vec<(Pos2, f32)> = if ports.is_empty() { vec![] } else { (0..stars.len()).filter(|i| visible(&stars[*i]) && !in_hole.contains(i)).map(|i| (screen[i], faces[i].1.max(port_r(i)))).collect() };
        let (hit, boxes) = climate::names(ui, &p, cx.store, &now_all, &discs, named, st.mode == Mode::Elements && w_sys < 0.5);
        climate_boxes = boxes;
        if let Some(k) = hit {
            (st.zoom_t, st.pan_t) = climates.frame(k, plot);
            st.follow = None;
            st.fling = Vec2::ZERO;
        }
        if !reduced {
            crate::motion::ambient(ui.ctx(), 33);
        }
    }

    for (c, r, a, target) in holes {
        hole_disc(&p, c, r, a, if reduced { 0.0 } else { now }, target);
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
    // Setas com uma estrela em foco: ← → passam para a anterior/próxima; ↑ ↓ pulam de grupo.
    // No Céu com Constelações a ordem é a das constelações (a mais votada primeiro, depois os
    // membros) e, ao passar da última, segue para a constelação seguinte. Fora disso, a ordem do
    // arranjo.
    if let Some(cur) = st.sel.filter(|_| st.game.is_none() && !asleep && ui.memory(|m| m.focused().is_none())) {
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
                // Tempo: anel a anel (também os que ainda não estão à vista). Elementos: clima a clima.
                // Convocações: a ordem em que vieram, depois o chão.
                let by: Vec<Vec<u32>> = match st.mode {
                    Mode::Timeline => rings.list.iter().map(|r| r.ids.clone()).collect(),
                    Mode::Elements => climates.all.iter().map(|c| c.ids.clone()).collect(),
                    _ => vec![peak.all.iter().filter(|c| c.first).filter_map(|c| c.id).collect(), low.clone()],
                };
                by.into_iter().map(|g| g.into_iter().filter(|id| idx_of(*id).is_some_and(|i| passes(&stars[i]))).collect()).collect()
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
    // Quanto a lente do mouse chega em cada estrela. Numa constelação ela não afasta ninguém: a figura
    // é de todos, e quem acende os rostos é a constelação.
    let lens: Vec<f32> = screen.iter().map(|q| smooth(1.0 - q.distance(lp) / lens_r) * lens_a).collect();
    let shown: Vec<(Pos2, f32)> = screen
        .iter()
        .enumerate()
        .map(|(i, sp)| {
            let d = *sp - lp;
            // Nos outros arranjos o lugar e o rosto já são os do arranjo.
            let free = if !staged && (discs.is_empty() || !set_of.contains_key(&stars[i].r.id)) { 1.0 } else { 0.0 };
            let f = lens[i] * (1.0 - zoom_f * 0.6) * (1.0 - hushed[i]) * free;
            let mut q = lp + d * (1.0 + 0.5 * f);
            let mut f = f.max(faces[i].0);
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
    // --- Pegar uma constelação ou um clima: qualquer estrela dele serve; ele inteiro vem junto (com
    // Ctrl, só a estrela) ---
    if bodied && st.grav.hold.is_none() && resp.drag_started_by(egui::PointerButton::Primary) && !lassoing {
        let o = ui.input(|i| i.pointer.press_origin());
        let hit = o.and_then(|o| shown.iter().enumerate().filter(|(i, _)| visible(&stars[*i]) && !in_hole.contains(i) && pres[*i] >= 1.0).map(|(i, (q, f))| (i, q.distance(o) - reach(i, *f))).filter(|(_, d)| *d < 0.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));
        if let (Some(i), Some(o)) = (hit, o) {
            let id = stars[i].r.id;
            // O elástico parte de onde a estrela está agora: pegar no meio da volta não dá salto.
            let z = graph.height.get(&id).copied().unwrap_or(0.0) * lift_px;
            let now_at = |q: Pos2| to_sky(depth::unproject(q, z, c0, tilt, focal));
            if sets.is_empty() {
                (sets, set_ix) = star_sets(&kin, &stars, sky.then_some(&st.bones), &alone, |i| now_at(screen[i]));
            }
            if let Some((g, k)) = set_ix.iter().enumerate().find_map(|(g, v)| Some((g, v.iter().position(|x| *x == i)?))) {
                let off = st.grav.offsets(g, &sets[g])[k];
                st.grav.grab(g, &sets[g], id, now_at(o) - sets[g].rest[k] - off);
            }
            st.fling = Vec2::ZERO;
        }
    }
    let held = st.grav.hold.is_some();
    if let Some((h, i)) = st.grav.hold.and_then(|h| Some((h, idx_of(h.star)?))) {
        let at = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos())).unwrap_or(shown[i].0);
        let near = w_hole > 0.5 && at.distance(hole) < hr * HOLE_REACH;
        // Estrela sem conjunto vai sozinha, com ou sem Ctrl.
        let set = kin.name(h.set).map(str::to_owned).filter(|_| !solo);
        // "Huanglong entra inteira", "o clima Fusão entra inteiro".
        let whole = |n: &str, verb: &str| if sky { format!("{n} {verb}") } else { format!("o clima {n} {verb}") };
        let one = loc(&stars[i].r.name);
        if !ui.input(|i| i.pointer.primary_down()) {
            st.grav.hold = None;
            match set {
                Some(n) if near => {
                    if !st.eaten.contains(&n) {
                        st.eaten.push(n.clone());
                    }
                    st.grav.pass(h.set, &sets[h.set], Some(h.star), true, t_now);
                    if st.sel.is_some_and(|s| kin.of.get(&s) == Some(&h.set)) {
                        st.select(None, t_now);
                    }
                    st.feats.toast = Some((format!("{} entrou no buraco negro. Clique num ponto do disco para devolver.", if sky { n } else { format!("O clima {n}") }), t_now));
                }
                None if near => swallow_one(st, h.star, one, t_now),
                _ => {}
            }
        } else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if solo {
                hand_star(&p, shown[i].0, at, stars[i].color);
            } else {
                hold_thread(&p, shown[i].0, at, stars[i].color, if reduced { 0.0 } else { now });
            }
            let ctrl = if ui.ctx().os().is_mac() { "⌘" } else { "Ctrl" };
            let txt = match &set {
                Some(n) if near => Some(format!("Solte: {}  ·  com {ctrl}, só {one}", whole(n, if sky { "entra inteira" } else { "entra inteiro" }))),
                None if near => Some(format!("Solte: só {one} entra")),
                None if solo => Some(format!("Só {one}  ·  leve até o buraco negro")),
                _ => None,
            };
            if let Some(txt) = txt {
                hand_note(&p, at, txt, HOLE);
            }
        }
        ui.ctx().request_repaint();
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
        // Conjunto em movimento não empurra nem é empurrado: a figura não se desmancha ao passar
        // por outra (`calm` volta aos poucos, então nada salta quando ele assenta). Quem está numa
        // constelação já tem o lugar final (as linhas o leram).
        let free: Vec<usize> = (0..stars.len()).filter(|i| visible(&stars[*i]) && !in_hole.contains(i) && calm[*i] > 0.0 && !staged && !in_astro(stars[*i].r.id) && (discs.is_empty() || !set_of.contains_key(&stars[*i].r.id))).collect();
        let half: Vec<Vec2> = (0..stars.len())
            .map(|i| {
                let f = shown[i].1;
                let pr = eye(i, f);
                // Com retrato à mostra, o nome fica em cima: reserva largura e altura para ele.
                if f > 0.3 { vec2(pr.max(26.0) + 3.0, pr + 12.0) } else { Vec2::splat(stars[i].size * grow + 6.0) }
            })
            .collect();
        let mut at: Vec<Pos2> = shown.iter().map(|s| s.0).collect();
        spread(&mut at, &free, &half, &calm);
        for (s, q) in shown.iter_mut().zip(at) {
            s.0 = q;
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
    // Dentro do sistema de alguém, o que responde ao mouse é ele.
    let hovered = ptr
        .filter(|_| !resp.dragged() && w_sys < 0.5)
        .and_then(|q| {
            // A pessoa que saiu do aro também é a estrela dela.
            let out = st.cast.over(q).and_then(idx_of);
            out.or_else(|| shown.iter().enumerate().filter(|(i, _)| visible(&stars[*i])).map(|(i, (pos, f))| (i, pos.distance(q) - reach(i, *f))).filter(|(_, d)| *d < 0.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i))
        });
    // Na constelação em cena, abre o aro de quem está sob o mouse (sem ninguém, o da guia).
    if let Some(g) = st.alt.g {
        let guide = idx_of(graph.groups[g].0).filter(|i| crews[g].contains(i)).or(crews[g].first().copied());
        let over = hovered.filter(|i| crews[g].contains(i));
        let id = |i: usize| stars[i].r.id;
        st.alt.point(over.map(id), guide.map(id), dt);
    }
    // Quem virou o sistema é quem fica ao lado na volta.
    if let Some(id) = st.sys.id.filter(|id| st.alt.g.is_some() && set_of.get(id).copied() == st.alt.g) {
        st.alt.who = Some(id);
    }

    laps.lap("céu · astrolábio");
    // A mão não pegou ninguém: o primeiro pedaço do arrasto é do céu (no túnel, do passeio).
    if resp.drag_started() && panning && ptr_raw.is_some() && !held && !lassoing {
        if strolls {
            st.stroll().drag(resp.drag_delta());
        } else {
            st.pan_t += resp.drag_delta();
            st.pan = st.pan_t;
        }
        ui.ctx().request_repaint();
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
        let grow_raw = if reduced { 1.0 } else { ui.ctx().animate_bool_with_time(ui.make_persistent_id(("sky_rel", focus_id, st.lens.key())), true, 0.5) };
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
            // Mesma build só pela metade (eco ou sonata) também é laço fraco.
            let half_build = l.build.is_some_and(|t| !(t.echo && t.sonata));
            let weak_call = l.call.as_ref().is_some_and(|c| c.slot.is_none() && !c.alt);
            let dashed = l.slot.is_none() && (weak_call || l.call.is_none() && half_build) && (l.build.is_none() || half_build) && l.weapons == 0 && l.farm == 0;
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
        team_lines(&p, &my_teams, ro, 1.0, |id| idx_of(id).map(|i| shown[i].0));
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
    let sc_rad: Vec<f32> = sc_idx.iter().map(|i| eye(*i, shown[*i].1)).collect();
    let scene = feats::Scene { rect, plot, t: t_now, reduced, ids: &sc_ids, pos: &sc_pos, color: &sc_col, radius: &sc_rad, ptr, k: &feat_k, cam: (c0, zoom, pan), tails: !staged };
    if st.grav.hold.is_none() && feats::lasso(ui, cx, &resp, &mut st.feats, &scene) {
        ui.ctx().request_repaint();
    }
    feats::under(&p, ui, cx, lib, &mut st.feats, &fd, &scene);
    // Máquina do tempo: o meta da data muda o tamanho das estrelas e mostra a teia da época.
    meta::draw(&p, meta_v.as_ref(), &hist, &scene);
    let fog_k = feat_k[Layer::Fog as usize];

    laps.lap("céu · feats");
    // --- Estrelas ---
    let favs = st.on(Layer::Favorites);
    // Trocar de lente: uma onda sai de quem está em foco e acende cada estrela ao passar por ela.
    let wave = ((t_now - st.lens_t0) / 0.6) as f32;
    let front = (!reduced && (0.0..1.0).contains(&wave)).then(|| (fi.map_or(c0, |i| shown[i].0), ease_out(wave) * rect.size().length() * 0.8, 1.0 - wave));
    if let Some((o, r, a)) = front {
        p.circle_stroke(o, r, Stroke::new(1.4, with_alpha(st.lens.color(), 0.35 * a)));
        ui.ctx().request_repaint();
    }
    let wave_at = |q: Pos2| front.map_or(0.0, |(o, r, a)| (1.0 - (q.distance(o) - r).abs() / 90.0).max(0.0) * a);
    let syn_near: Vec<u32> = if w_web > 0.5 && explicit { focus_id.map(|f| graph.neighbors(f).into_iter().map(|x| x.0).collect()).unwrap_or_default() } else { vec![] };
    let mut idx: Vec<usize> = (0..stars.len()).collect();
    // Rostos por cima das luzes, e os maiores (os da frente, no túnel) por cima dos menores.
    idx.sort_by(|a, b| shown[*a].1.total_cmp(&shown[*b].1).then(faces[*a].1.total_cmp(&faces[*b].1)));
    let mut entering = false;
    // Os outros recuam com alguém em foco. Em Convocações só com a escolha: passar o mouse é ler a conta.
    let focal = explicit && (st.sel.is_some() || st.mode != Mode::Summit);
    // Brilho das estrelas: na GPU, um bloom aditivo de verdade (núcleo, halo e raios), todo numa
    // chamada atrás dos núcleos; sem GPU, o halo em malha de antes.
    let gpu = crate::gpu::ready();
    let glow_slot = p.add(egui::Shape::Noop);
    let mut glows: Vec<crate::gpu::Glow> = vec![];
    // Onde cada estrela visível ficou neste quadro (para a passagem até a grade de Resonators).
    let mut handoff_rec: Vec<(u32, Pos2, Color32, f32)> = vec![];
    for i in idx {
        let s = &stars[i];
        // Máquina do tempo: quem ainda não tinha chegado não existe no céu da data.
        if hush || absent.contains(&s.r.id) {
            continue;
        }
        let (pos, f) = shown[i];
        let f = if arriving == Some(s.r.id) { 0.0 } else { f };
        let on = lit.iter().any(|(j, _, _)| *j == i) || syn_near.contains(&s.r.id);
        let vis = passes(s);
        let mut alpha = 1.0;
        if !vis {
            alpha = 0.08;
        } else if searching && !matches.contains(&s.r.id) {
            alpha = 0.14;
        } else if (focal || !route.is_empty()) && !on {
            alpha = 0.38;
        }
        // A força dela no arranjo (longe no túnel, ou ainda por subir, quase nada).
        alpha *= s.here;
        // Com uma constelação em cena, o resto do céu recua; no sistema de alguém, o céu todo.
        alpha *= (1.0 - 0.8 * hushed[i]) * (1.0 - 0.94 * w_sys);
        // Astrolábio aberto: quem não está no instrumento recua.
        if astro_w > 0.0 && !in_astro(s.r.id) {
            alpha *= 1.0 - 0.8 * astro_w;
        }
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
        alpha *= e * feats::star_alpha(&fd, s.r.id, fog_k);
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
        // Na sinergia, o tamanho segue a centralidade (PageRank): 70% a 160%.
        let central = 1.0 + w_web * (0.9 * graph.rank.get(&s.r.id).copied().unwrap_or(0.0) - 0.3);
        let r = s.size * grow * central * meta::star_scale(meta_v.as_ref(), &hist, s.r.id) + if on { 1.3 } else { 0.0 };
        let core = with_alpha(mix(s.color, STAR, 0.55), alpha);
        let halo_r = r * 5.5 + 10.0 * f + 14.0 * flash;
        let halo_a = (0.16 + 0.14 * f + if on { 0.18 } else { 0.0 } + 0.14 * flash + 0.3 * wave_at(pos)) * alpha * tw;
        if gpu {
            let spikes = if s.r.rarity >= 5 { 0.9 } else { 0.25 } * (1.0 - f) * alpha.min(1.0);
            glows.push(crate::gpu::Glow { center: pos, radius: halo_r * 1.35, color: with_alpha(s.color, (halo_a * 2.4).min(1.0)), spikes });
        } else {
            radial(&p, pos, Vec2::splat(halo_r), with_alpha(s.color, halo_a));
        }
        let pr = egui::lerp(r..=faces[i].1, f);
        let sel = hovered == Some(i) || st.sel == Some(s.r.id);
        if f > 0.06 && s.r.icon.is_some() {
            let a = ((f - 0.06) / 0.5).clamp(0.0, 1.0) * alpha;
            p.circle_filled(pos, pr, mix(mix(CONTROL, s.color, 0.14), core, 1.0 - a));
            // Enquanto o retrato não chega, o disco é da cor do elemento (sem o cinza de "carregando").
            let face = s.r.icon.as_ref().map(|i| cx.store.asset_uri(i));
            if let Some(uri) = face.filter(|u| crate::assets::texture(ui.ctx(), u, Vec2::splat(pr * 2.0), crate::assets::Fit::Cover).is_some()) {
                super::paint_round_image(ui.ctx(), &p, &uri, Rect::from_center_size(pos, Vec2::splat(pr * 2.0)), with_alpha(Color32::WHITE, a));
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
        if favs && cx.favorites.contains(&s.r.id) {
            heart(&p, pos, pr.max(r).max(port_r(i)), alpha);
        }
        // Com o aro aberto, ele já diz quem está em foco.
        if st.sel == Some(s.r.id) && port_r(i) <= 0.0 {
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

    laps.lap("céu · estrelas");
    // --- Planetas: armas recomendadas orbitando a estrela em foco ---
    let mut planet_hit: Option<(Rect, u32)> = None;
    let mut wep_at: Option<(Pos2, f32)> = None;
    if let (Some(fi), true) = (fi, st.on(Layer::Weapons) && st.sys.w < 0.3) {
        let c = shown[fi].0;
        let base_r = eye(fi, shown[fi].1).max(8.0);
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

    // Meteoros, supernovas, datas de banner e Em alta, por cima das estrelas.
    feats::over(&p, ui, lib, &mut st.feats, &fd, &scene);
    // (Nos outros arranjos a chegada já é o movimento deles.)
    if let Some(t) = when.filter(|_| !reduced && !staged) {
        chrono::births(&p, &tl, t, &scene);
    }

    laps.lap("céu · planetas");
    // --- Rótulos (sem sobreposição; o primeiro a pedir o lugar fica) ---
    let mut taken: Vec<Rect> = st.blocked.clone();
    // A pessoa que sai do aro: nenhum nome por trás dela.
    taken.extend(ports.iter().filter(|x| x.1.room > 0.3).map(|(i, x)| Rect::from_min_max(shown[*i].0 - vec2(x.r, x.r * 1.7), shown[*i].0 + Vec2::splat(x.r))));
    taken.extend(hole_label.map(|r| r.expand(4.0)));
    // Nomes das constelações em arco: nenhum rótulo de estrela por cima deles.
    taken.extend(arc_boxes.iter().copied());
    taken.extend(climate_boxes);
    taken.extend(fallen);
    let rad_of = |i: usize| eye(i, shown[i].1);
    // Estrelas novas. No disco do buraco negro a etiqueta não cabe (várias se empilhavam nele):
    // volta quando a estrela voltar.
    let newest: Vec<usize> = if hush || w_sys >= 0.3 {
        vec![]
    } else {
        let debut = tl.debut(&lib.resonators.iter().map(|r| (r.id, r.source_order, r.rarity)).collect::<Vec<_>>());
        unseen(cx, lib, st, &debut).into_iter().filter_map(idx_of).filter(|i| visible(&stars[*i]) && !in_hole.contains(i) && pres[*i] >= 1.0 && rect.contains(shown[*i].0) && hushed[*i] < 0.5).collect()
    };
    taken.extend(newest.iter().map(|i| new_rect(shown[*i].0, rad_of(*i))));
    // Dentro do sistema de alguém, o céu não tem nomes.
    // Quem está em cena tem o nome na legenda do aro.
    let mut done: Vec<usize> = if w_sys > 0.3 { (0..stars.len()).collect() } else { ports.iter().filter(|x| st.cast.named(x.1.id)).map(|x| x.0).collect() };
    // Na constelação em cena (e onde o arranjo dá lugar para o nome) todos têm nome, embaixo do retrato
    // e sem etiqueta; o laço com quem está em foco vai na linha de baixo.
    let name_k: Vec<f32> = (0..stars.len()).map(|i| if staged { spot_of(stars[i].r.id).name * fly[i] * stars[i].here } else { smooth((in_scene[i] - 0.45) / 0.55) }).collect();
    if (st.alt.w > 0.0 || staged) && !hush && w_sys <= 0.3 {
        let named = done.clone();
        for i in (0..stars.len()).filter(|i| (in_scene[*i] > 0.01 || name_k[*i] > 0.01) && visible(&stars[*i]) && !in_hole.contains(i) && !named.contains(i)) {
            let (at, own) = (shown[i].0, focus_id == Some(stars[i].r.id));
            let tie = lit.iter().find(|(j, s, _)| *j == i && !s.is_empty());
            // O nome chega por último, quando cada um já tem o seu espaço.
            let a = name_k[i] * (1.0 - w_sys) * if own || !explicit || tie.is_some() { 1.0 } else { 0.5 };
            if a <= 0.02 || !rect.contains(at) {
                continue;
            }
            let font = FontId::new(FS_CONTROL, if own { theme::strong() } else { egui::FontFamily::Proportional });
            let mut y = at.y + rad_of(i) + 4.0;
            let lines = [Some((loc(&stars[i].r.name), font, if own { STAR } else { mix(TEXT, STAR, 0.5) })), tie.map(|(_, s, c)| (s.as_str(), FontId::proportional(FS_LABEL - 1.0), mix(MUTED, *c, 0.7)))];
            for (text, font, col) in lines.into_iter().flatten() {
                let r = soft_text(&p, pos2(at.x, y), text, font, col, a, name_w[i] * 2.56);
                y = r.bottom();
                taken.push(r);
            }
            done.push(i);
        }
    }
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
        // Na borda de baixo ficam as teclas, o menu e o zoom: quem está para lá para em cima deles.
        let floor = rect.bottom() - if theme::compact(ui.ctx()) { 62.0 } else { 38.0 };
        let fit = |br: Rect| {
            let dx = (rect.left() + 8.0 - br.left()).max(0.0) + (rect.right() - 8.0 - br.right()).min(0.0);
            let dy = (rect.top() + 6.0 - br.top()).max(0.0) + (floor - br.bottom()).min(0.0);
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
    if let Some(&(fi, _, _)) = lit.iter().rev().find(|(i, s, _)| s.is_empty() && !done.contains(i)) {
        // Nos outros arranjos o cartão do mouse, logo ao lado, já diz quem é.
        if !staged || hovered != Some(fi) {
            label(shown[fi].0, rad_of(fi), loc(&stars[fi].r.name), why, FAINT, true, true);
        }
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
    if w_web > 0.6 && !explicit && !searching && st.rest.is_none() {
        // Os 5 mais centrais (PageRank), com a posição no ranking.
        let mut hubs: Vec<(&u32, &usize)> = graph.place.iter().collect();
        hubs.sort_by_key(|h| *h.1);
        for (id, k) in hubs.into_iter().take(5) {
            if let Some(i) = idx_of(*id).filter(|i| !done.contains(i) && pres[*i] >= 1.0) {
                label(shown[i].0, rad_of(i), loc(&stars[i].r.name), &format!("◆ #{k}"), SYN, false, true);
                done.push(i);
            }
        }
    }
    for (i, (pos, f)) in shown.iter().enumerate() {
        // Numa constelação acesa, só quem está perto do mouse (o nome de todos cobriria o emblema).
        let near = !staged && (discs.is_empty() || !set_of.contains_key(&stars[i].r.id) || lens[i] > 0.6);
        if *f > 0.75 && near && hushed[i] < 0.5 && !done.contains(&i) && rect.contains(*pos) && visible(&stars[i]) {
            label(*pos, rad_of(i), loc(&stars[i].r.name), "", FAINT, false, false);
        }
    }
    for i in newest {
        new_tag(ui, &p, shown[i].0, rad_of(i), stars[i].color, (t_now - st.enter_t.max(st.entered)) as f32, reduced);
    }
    // Nomes das constelações: junto da estrela-nome (abaixo, à direita, à esquerda ou acima),
    // no primeiro lugar livre; sem lugar, não aparece (o nome nunca fica longe da estrela).
    // Clique: seleciona e voa até ela.
    for (bounds, id, g, col, count, top3, a) in const_labels {
        // Em cena, a constelação já diz o nome em arco e o de cada pessoa: a plaquinha sobra.
        let a = a * (1.0 - st.alt.scene(g) * 1.4).max(0.0);
        let Some(faction) = graph.groups.get(g).map(|x| x.2.as_str()).filter(|_| a > 0.02) else { continue };
        let guide = lib.resonator(id).map(|r| loc(&r.name)).unwrap_or("—");
        let font = FontId::new(FS_LABEL - 1.0, if top3 { theme::strong() } else { egui::FontFamily::Proportional });
        // Com o nome em arco, a etiqueta diz só "✦ 18 estrelas" (o nome já está no céu).
        let arc = arc_named.contains(&g);
        let text = if arc { format!("{}{}", if top3 { "✦ " } else { "" }, super::plural(count, "estrela", "estrelas")) } else { format!("{}{faction}", if top3 { "✦ " } else { "" }) };
        let gal = p.layout_no_wrap(text, font, with_alpha(mix(col, STAR, 0.4), a));
        let cnt = p.layout_no_wrap(if arc { String::new() } else { count.to_string() }, FontId::monospace(FS_LABEL - 1.0), with_alpha(col, 0.9 * a));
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
            Some((sg, sid)) if sg == g => format!("\n**Temporada:** é a região de {}, o Resonator mais recente; o fundo do céu ganha a cor dela.", lib.resonator(sid).map(|r| loc(&r.name)).unwrap_or("—")),
            _ => String::new(),
        };
        if super::rich_tip(resp, Some(&super::plural(count, "estrela", "estrelas")), faction, &format!("**{guide}**, a mais votada, fica no centro.\nAgrupadas por {src}.{season}"), Some("Clique para ver de perto")).clicked() {
            st.alt.go = Some(g);
            ui.ctx().request_repaint();
        }
    }

    // Nomes das Constelações do Sentinela: "Time 1 · Jinzhou × Ragunna", do lado de fora da
    // figura; sem lugar livre, tenta um pouco mais longe e desiste (nunca cobre outro nome).
    for (at, col, n, factions, likes) in sentinel {
        let unite = if factions.is_empty() { "sem facção".to_string() } else { factions.join(" × ") };
        let gal = p.layout_no_wrap(format!("Time {n}"), FontId::new(FS_LABEL - 1.0, theme::strong()), col);
        let sub = p.layout_no_wrap(unite.clone(), FontId::proportional(FS_LABEL - 1.0), mix(MUTED, col, 0.4));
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
        let resp = ui.interact(lr, egui::Id::unique(("sky_sentinel", n)), Sense::hover());
        super::rich_tip(resp, Some("Constelação do Sentinela"), &format!("Time {n}"), &format!("De {which} ({}).\nUne: {unite}.", super::plural(likes, "curtida", "curtidas")), None);
    }

    laps.lap("céu · rótulos");
    // --- Cartão de hover junto da estrela ---
    // Em cima do horizonte quem fala é o buraco negro (o clique é dele): uma estrela do disco que
    // passa sob o mouse não abre um segundo cartão por cima.
    // Nem quem está em cena: a legenda do aro já diz quem é.
    if let Some(i) = hovered.filter(|i| !on_core && !st.cast.named(stars[*i].r.id)) {
        let s = &stars[i];
        let calls = cx.store.calls().get(&s.r.id).map_or(0, |v| v.len());
        let near = graph.neighbors(s.r.id).len();
        let el = element(lib, s.r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
        let hub = graph.groups.iter().find(|(_, m, _)| m.contains(&s.r.id)).map(|(_, _, name)| name.as_str());
        let place = graph.place.get(&s.r.id).copied().unwrap_or(0);
        // Na máquina do tempo, quem não tem banner datado (4★, Rover) fica desde o começo: o cartão diz.
        let undated = if undone.is_some() && !tl.arrival.contains_key(&s.r.id) { " · sem data de chegada" } else { "" };
        let body = kin.of.get(&s.r.id).and_then(|g| kin.name(*g));
        let lines = [
            format!("{el} · {}{undated}", "★".repeat(s.r.rarity as usize)),
            format!("em {calls} outros times · {near} ligações"),
            match hub {
                _ if in_hole.contains(&i) && !alone.contains(&i) => format!("{} no buraco negro · clique para devolver", body.unwrap_or("o conjunto")),
                _ if in_hole.contains(&i) => "no buraco negro · clique para resgatar".to_string(),
                // Nos arranjos de data, a linha é a da data.
                _ if st.mode == Mode::Timeline => match (tl.arrival.get(&s.r.id), rings.of(s.r.id).map(|k| rings.list[k].kind)) {
                    (Some(a), _) => format!("{} em {}", if *a > tl.t1 { "estreia" } else { "estreou" }, chrono::date_txt(*a)),
                    (None, Some(tunnel::Kind::Soon)) => "chegando · a agenda ainda não tem a data".to_string(),
                    _ => "a agenda não tem a data de chegada".to_string(),
                },
                _ if st.mode == Mode::Summit => match peak.all.iter().find(|c| c.first && c.id == Some(s.r.id)) {
                    Some(c) => summit::story(c),
                    None if peak.pulls.is_empty() => "sem histórico importado".to_string(),
                    None if peak.pulled.contains(&s.r.id) => "você já tirou".to_string(),
                    None => "ainda não veio nas suas convocações".to_string(),
                },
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
                // Sem ficha não há Origem nem Afiliação: a estrela está solta por falta de dado,
                // não por ser sozinha no jogo. Diz isso, e o que resolve.
                None if !s.r.has_detail => "solta · a ficha não veio no último sync".to_string(),
                None => match graph.house.get(&s.r.id) {
                    Some(c) => format!("estrela solta · {c} · #{place}"),
                    None => format!("estrela solta · centralidade #{place}"),
                },
            },
        ];
        star_card(&p, rect, shown[i].0, rad_of(i), loc(&s.r.name), s.color, &lines, SYN);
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
    }
    // A constelação debaixo do mouse, fora da que já está em cena: o clique no vazio dela a traz.
    let inside = ptr.filter(|_| hovered.is_none() && planet_hit.is_none() && !on_core && st.sys.w <= 0.0).and_then(|q| {
        let gap = |g: usize| discs[g].map_or(f32::INFINITY, |d| d.at.distance(q) - d.r);
        (0..discs.len()).filter(|g| st.alt.scene(*g) < 0.5 && gap(*g) <= 6.0).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
    });
    if (hovered.is_some() || inside.is_some()) && planet_hit.is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    laps.lap("céu · hover");
    // --- Zoom infinito: o sistema da estrela, por cima de tudo ---
    let sys_hit = match st.sys.id.and_then(idx_of) {
        Some(i) => rings::draw(ui, cx, lib, st, shown[i].0, rect, plot, zoom, ptr, dt, reduced),
        None => {
            (st.sys.w, st.sys.born, st.sys.shift) = (0.0, 0.0, Vec2::ZERO);
            None
        }
    };
    laps.lap("céu · sistema");
    if !asleep {
        footer(ui, &p, st, rect, &route, hovered, t_now, w_bh, w_con);
    }
    // --- Cliques ---
    if let Some(c) = climbed.and_then(|k| peak.all.get(k)) {
        match (c.weapon, c.id) {
            (Some(w), _) => cx.actions.push(Action::Go(View::Weapon(w))),
            (_, id) => st.select(id, t_now),
        }
    }
    let shift = ui.input(|i| i.modifiers.shift);
    if let Some(h) = sys_hit.filter(|_| resp.clicked()) {
        sys_click(st, cx, h, t_now);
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
        st.alt.untouch();
        match hovered {
            Some(i) => open_sheet(st, cx, stars[i].r.id, t_now),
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
            // Clique numa estrela do disco: devolve o que entrou com ela (a constelação inteira ou só
            // ela), pelo caminho inverso.
            (Some(i), _, _) if in_hole.contains(&i) => {
                let id = stars[i].r.id;
                let set = kin.of.get(&id).filter(|_| !alone.contains(&i)).and_then(|g| kin.name(*g));
                if let Some(name) = set {
                    free_set(st, &kin, &stars, &alone, name, t_now);
                } else {
                    if st.swallowed.contains(&id) {
                        st.swallowed.retain(|x| *x != id);
                    } else if !st.rescued.contains(&id) {
                        st.rescued.push(id);
                    }
                    st.hole_anim.insert(id, (t_now, false));
                }
            }
            // Astrolábio: clicar num parceiro do anel troca a escolha (não muda o foco).
            (Some(i), _, _) if astrolabe::click(st, stars[i].r.id) => {}
            (Some(i), true, Some(from)) if from != stars[i].r.id => st.route = Some((from, stars[i].r.id)),
            // O aro já está aberto: o clique na pessoa vai até a ficha dela.
            (Some(i), _, _) if st.cast.named(stars[i].r.id) && port_r(i) > 0.0 => open_sheet(st, cx, stars[i].r.id, t_now),
            (Some(i), _, _) => {
                st.route = None;
                st.select(Some(stars[i].r.id), t_now);
                // Com uma constelação em cena, escolher alguém de outra leva até ela.
                if let Some(g) = set_of.get(&stars[i].r.id).copied().filter(|g| st.alt.w > 0.5 && st.alt.scene(*g) < 0.5) {
                    st.alt.go = Some(g);
                }
            }
            // Fora dos planetas, dentro do sistema: só fecha o cartão.
            (None, _, _) if w_sys > 0.5 => st.sys.pick = None,
            (None, _, _) => {
                st.route = None;
                st.sys.pick = None;
                st.select(None, t_now);
                // No vazio de uma constelação: ver de perto (um instante depois, se não for o toque
                // duplo que enquadra o céu).
                st.alt.touch(inside, t_now);
                ui.ctx().request_repaint();
            }
        }
    }

    laps.lap("céu · cliques");
    if !asleep {
        let on_map = |q: Pos2| (((c0 + (q - c0 - pan) / zoom) - plot.min) / plot.size()).to_pos2();
        let seen = |i: &usize| !hush && !absent.contains(&stars[*i].r.id);
        st.shot = map::Shot {
            dots: (0..stars.len()).filter(seen).filter_map(|i| Some((stars[i].r.id, *st.last_u.get(&stars[i].r.id)?, stars[i].color, visible(&stars[i]) && (focus_id.is_none() || lit.iter().any(|l| l.0 == i))))).collect(),
            view: Rect::from_min_max(on_map(rect.min), on_map(rect.max)),
            hole: (w_orb_draw.max(w_bh) > 0.01).then_some(pos2(0.5, 0.5)),
            aspect: plot.width() / plot.height().max(1.0),
        };
    }
    // Quadros: contínuos só enquanto algo se mexe; luzes a ~30 fps com estrela selecionada.
    let mode_anim = mk < 1.0;
    let animating = (lens_a > 0.0 && lens_a < 1.0) || resp.dragged() || moving || entering || mode_anim;
    if animating {
        ui.ctx().request_repaint();
    } else if !reduced && (flowing || st.feats.compare.is_some() || [Layer::Horizon, Layer::Fog, Layer::Belt, Layer::Trend].iter().any(|l| st.on(*l))) {
        crate::motion::ambient(ui.ctx(), 33);
    }
    (focus_id, why)
}

/// Afasta quem se sobrepõe: cada um ocupa uma caixa (`half` = meia largura e meia altura), e o par se
/// separa pelo lado de menor sobreposição, metade para cada um. Depende só das posições do quadro,
/// então o movimento continua contínuo.
fn spread(at: &mut [Pos2], free: &[usize], half: &[Vec2], calm: &[f32]) {
    for _ in 0..14 {
        let mut moved = false;
        for (a, &i) in free.iter().enumerate() {
            for &j in &free[a + 1..] {
                let d = at[j] - at[i];
                let o = half[i] + half[j] - d.abs();
                if o.x <= 0.0 || o.y <= 0.0 {
                    continue;
                }
                let push = if o.x < o.y { vec2(o.x.copysign(d.x), 0.0) } else { vec2(0.0, o.y.copysign(d.y)) } * (0.5 * calm[i].min(calm[j]));
                at[i] -= push;
                at[j] += push;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

/// Quem se move junto no arranjo de agora: as constelações no Céu, os climas em Elementos. No Tempo e em
/// Convocações, ninguém.
#[derive(Default)]
struct Kin {
    sets: Vec<Body>,
    of: HashMap<u32, usize>,
}

/// Nome do conjunto, de quem a fila sai, e as linhas entre eles.
type Body = (String, u32, Vec<(u32, u32)>);

impl Kin {
    fn of(mode: Mode, graph: &Synergy, climates: &climate::Map, lib: &Library, plot: Rect) -> Self {
        let mut k = Self::default();
        match mode {
            Mode::Synergy => {
                for (g, (first, ids, name)) in graph.groups.iter().enumerate() {
                    k.of.extend(ids.iter().map(|id| (*id, g)));
                    k.sets.push((name.clone(), *first, graph.bones.get(g).map(|b| b.iter().map(|(a, b, _)| (*a, *b)).collect()).unwrap_or_default()));
                }
            }
            Mode::Elements => {
                // Parados e sem zoom: as linhas (por onde o puxão corre) não mudam com o giro.
                let at = climates.spots(plot, 0.0, 1.0, &|_| true);
                for (g, c) in climates.all.iter().enumerate() {
                    k.of.extend(c.ids.iter().map(|id| (*id, g)));
                    let pts: Vec<Pos2> = c.ids.iter().map(|id| (at[id].u.to_vec2() * plot.size()).to_pos2()).collect();
                    let name = element(lib, c.element).map(|e| loc(&e.name)).unwrap_or("—").to_string();
                    k.sets.push((name, c.ids.first().copied().unwrap_or(0), prim_tree(&pts).into_iter().map(|(a, b)| (c.ids[a], c.ids[b])).collect()));
                }
            }
            _ => {}
        }
        k
    }

    fn name(&self, g: usize) -> Option<&str> {
        self.sets.get(g).map(|s| s.0.as_str())
    }
}

/// Velocidade do giro escolhida no menu; a troca acelera suave (sem tranco).
fn orbit_pace(ctx: &egui::Context, st: &SkyState) -> f32 {
    ctx.animate_value_with_time(egui::Id::unique("sky_orbit_speed"), ORBIT_SPEEDS[(st.orbit_speed as usize).min(ORBIT_SPEEDS.len() - 1)].0, 0.8)
}

/// Os conjuntos neste quadro, na ordem de `kin` e depois as estrelas soltas (cada uma é um conjunto
/// de uma), e os índices em `stars` de cada um. `alone` = quem está sozinho no buraco negro e fica de
/// fora. `at` dá o lugar de repouso, em pontos do céu. As linhas são as que estão desenhadas (`bones`);
/// sem elas, as de `kin`.
fn star_sets(kin: &Kin, stars: &[Star], bones: Option<&HashMap<usize, Bones>>, alone: &[usize], at: impl Fn(usize) -> Vec2) -> (Vec<gravity::Set>, Vec<Vec<usize>>) {
    let mut ix: Vec<Vec<usize>> = vec![vec![]; kin.sets.len()];
    let mut loose: Vec<Vec<usize>> = vec![];
    for (i, s) in stars.iter().enumerate().filter(|(i, _)| !alone.contains(i)) {
        match kin.of.get(&s.r.id) {
            Some(g) => ix[*g].push(i),
            None => loose.push(vec![i]),
        }
    }
    ix.extend(loose);
    let sets = ix
        .iter()
        .enumerate()
        .map(|(g, v)| {
            let ids: Vec<u32> = v.iter().map(|i| stars[*i].r.id).collect();
            let pos = |id: u32| ids.iter().position(|x| *x == id);
            let drawn = bones.and_then(|b| b.get(&g)).filter(|(k, _)| k.len() == ids.len());
            let lines = match drawn {
                Some((k, t)) => t.iter().filter_map(|(a, b)| Some((pos(*k.get(*a)?)?, pos(*k.get(*b)?)?))).collect(),
                None => kin.sets.get(g).map(|s| s.2.iter().filter_map(|(a, b)| Some((pos(*a)?, pos(*b)?))).collect()).unwrap_or_default(),
            };
            gravity::Set { rest: v.iter().map(|i| at(*i)).collect(), ids, lines }
        })
        .collect();
    (sets, ix)
}

/// Devolve ao céu um conjunto que está no buraco negro: ele sai inteiro, em fila, na ordem das linhas a
/// partir da guia. O que entrou noutro arranjo fica: só sai por lá.
fn free_set(st: &mut SkyState, kin: &Kin, stars: &[Star], alone: &[usize], name: &str, t: f64) {
    let Some(g) = kin.sets.iter().position(|x| x.0 == name) else { return };
    st.eaten.retain(|e| e != name);
    let (sets, _) = star_sets(kin, stars, None, alone, |_| Vec2::ZERO);
    st.grav.pass(g, &sets[g], Some(kin.sets[g].1), false, t);
}

/// Texto solto sobre o céu, centrado em `top.x`: um contorno de noite o separa do que passa atrás, sem
/// etiqueta. Quebra em duas linhas se passar de `wide`.
pub(super) fn soft_text(p: &egui::Painter, top: Pos2, text: &str, font: FontId, col: Color32, a: f32, wide: f32) -> Rect {
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    let lay = |c: Color32| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font.clone(), c, wide);
        job.halign = egui::Align::Center;
        p.layout_job(job)
    };
    let shade = lay(with_alpha(night, 0.85 * a));
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(0.0, 2.0)] {
        p.galley(top + d, shade.clone(), night);
    }
    let g = lay(with_alpha(col, a));
    let r = g.rect.translate(top.to_vec2());
    p.galley(top, g, col);
    r
}

/// O coração de quem é favorito, no canto de cima da estrela.
pub(super) fn heart(p: &egui::Painter, at: Pos2, r: f32, a: f32) {
    let q = at + vec2(1.0, -1.0) * (r * 0.72 + 3.0);
    p.circle_filled(q, 7.5, with_alpha(lens::night(), 0.9 * a));
    theme::paint_icon(p, q, theme::icon::HEART, 10.0, with_alpha(Layer::Favorites.color(), a));
}

/// Uma estrela só entra no buraco negro: cai em espiral até o disco.
fn swallow_one(st: &mut SkyState, id: u32, name: &str, t: f64) {
    if !st.swallowed.contains(&id) {
        st.swallowed.push(id);
    }
    st.rescued.retain(|x| *x != id);
    st.hole_anim.insert(id, (t, true));
    if st.sel == Some(id) {
        st.select(None, t);
    }
    st.feats.toast = Some((format!("{name} entrou no buraco negro. Clique num ponto do disco para devolver."), t));
}

/// Uma estrela só na mão: a luz dela no mouse, presa por um tracejado ao lugar de onde saiu.
fn hand_star(p: &egui::Painter, from: Pos2, at: Pos2, col: Color32) {
    p.extend(egui::Shape::dashed_line(&[from, at], Stroke::new(1.0, with_alpha(col, 0.45)), 3.0, 4.0));
    radial(p, at, Vec2::splat(26.0), with_alpha(col, 0.35));
    p.circle_filled(at, 4.0, mix(col, STAR, 0.6));
}

/// O que acontece se soltar agora, ao lado do mouse (sem sair da tela).
pub(super) fn hand_note(p: &egui::Painter, at: Pos2, txt: String, edge: Color32) {
    let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), STAR);
    let size = g.size() + vec2(14.0, 8.0);
    let clip = p.clip_rect().shrink(8.0);
    let min = at + vec2(16.0, 12.0);
    let br = Rect::from_min_size(pos2(min.x.min(clip.right() - size.x).max(clip.left()), min.y.min(clip.bottom() - size.y)), size);
    p.rect(br, 9.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.92), Stroke::new(1.0, with_alpha(edge, 0.6)), egui::StrokeKind::Inside);
    p.galley(br.min + vec2(7.0, 4.0), g, STAR);
}
