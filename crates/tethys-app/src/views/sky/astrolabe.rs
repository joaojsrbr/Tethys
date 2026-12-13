//! Astrolábio de times: um instrumento de três anéis em volta da estrela escolhida. O centro é a
//! principal; os dois anéis de fora são as duas vagas, com os parceiros que mais aparecem com
//! ela nos guias. Girar um anel (arrastar, rolar ou clicar num nome) põe outro candidato sob o
//! ponteiro do alto. Quando o trio tem afinidade perto da melhor possível, os anéis travam e
//! acendem. "Salvar em Equipes" cria o time.
//!
//! A afinidade é só o que os guias dizem: quantas vezes cada par aparece junto (principal com
//! cada parceiro e os dois parceiros entre si). Não é dano nem pontuação inventada.

use super::*;

/// Candidatos por anel.
const CANDS: usize = 10;
/// Raios dos anéis (centro, vaga 1, vaga 2).
const R: [f32; 3] = [58.0, 132.0, 196.0];
/// Trava quando a afinidade passa desta fração da melhor dupla possível.
const LOCK: f32 = 0.85;

#[derive(Clone)]
pub(super) struct Ring {
    cands: Vec<u32>,
    /// Candidato sob o ponteiro.
    idx: usize,
    /// Giro mostrado (rad) e giro arrastado em andamento.
    ang: f32,
    drag: Option<f32>,
}

#[derive(Clone)]
pub(super) struct Astro {
    main: u32,
    rings: [Ring; 2],
    opened: f64,
    /// Quando travou (para o pulso).
    locked_at: Option<f64>,
}

/// Abre o astrolábio na estrela `main` (precisa de parceiros nos guias).
pub(super) fn open(st: &mut SkyState, main: u32, now: f64) -> bool {
    let Some(graph) = st.graph.clone() else { return false };
    let cands: Vec<u32> = graph.neighbors(main).into_iter().map(|x| x.0).take(CANDS).collect();
    if cands.len() < 2 {
        return false;
    }
    let pair = pair_map(&graph);
    // Começa no melhor trio (o instrumento já abre travado; girar mostra as alternativas).
    let (i, j) = best(&pair, main, &cands).1;
    let ring = |idx: usize| Ring { cands: cands.clone(), idx, ang: 0.0, drag: None };
    st.astro = Some(Astro { main, rings: [ring(i), ring(j)], opened: now, locked_at: None });
    true
}

fn pair_map(g: &Synergy) -> HashMap<(u32, u32), u32> {
    g.edges.iter().map(|(a, b, w)| ((*a.min(b), *a.max(b)), *w)).collect()
}

fn pw(pair: &HashMap<(u32, u32), u32>, a: u32, b: u32) -> u32 {
    pair.get(&(a.min(b), a.max(b))).copied().unwrap_or(0)
}

/// Afinidade do trio: os três pares, com o par principal–parceiro valendo o dobro.
fn affinity(pair: &HashMap<(u32, u32), u32>, main: u32, a: u32, b: u32) -> f32 {
    if a == b {
        return 0.0;
    }
    (2 * pw(pair, main, a) + 2 * pw(pair, main, b) + pw(pair, a, b)) as f32
}

/// Melhor afinidade possível entre os candidatos e o par de índices.
fn best(pair: &HashMap<(u32, u32), u32>, main: u32, c: &[u32]) -> (f32, (usize, usize)) {
    let mut out = (0.0, (0, 1.min(c.len().saturating_sub(1))));
    for i in 0..c.len() {
        for j in (i + 1)..c.len() {
            let s = affinity(pair, main, c[i], c[j]);
            if s > out.0 {
                out = (s, (i, j));
            }
        }
    }
    out
}

/// Ângulo de cada candidato no anel (o escolhido fica no alto, em −90°).
fn slot_angle(k: usize, n: usize) -> f32 {
    k as f32 / n as f32 * TAU
}

/// Desenha e opera o instrumento. Devolve o retângulo ocupado (o céu não reage embaixo).
pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, roster: &crate::roster::Roster, plot: Rect, now: f64) -> Option<Rect> {
    let graph = st.graph.clone()?;
    let pair = pair_map(&graph);
    let reduced = theme::reduced(ui.ctx());
    let a = st.astro.as_mut()?;
    let center = plot.center();
    let area = Rect::from_center_size(center, Vec2::splat(R[2] * 2.0 + 150.0));
    let open_k = if reduced { 1.0 } else { ease_out(((now - a.opened) as f32 / 0.5).clamp(0.0, 1.0)) };
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let p = ui.painter().clone();

    // Fundo: o céu escurece em volta do instrumento.
    radial(&p, center, Vec2::splat(R[2] + 190.0), with_alpha(Color32::BLACK, 0.78 * open_k));
    p.circle_filled(center, (R[2] + 40.0) * open_k, with_alpha(theme::hex_color("#06080F").unwrap_or(BASE), 0.82 * open_k));

    let main = a.main;
    let (score_best, _) = best(&pair, main, &a.rings[0].cands);
    let pick = |r: &Ring| r.cands[r.idx];
    let score = affinity(&pair, main, pick(&a.rings[0]), pick(&a.rings[1]));
    let k_score = if score_best > 0.0 { score / score_best } else { 0.0 };
    let locked = k_score >= LOCK;
    match (locked, a.locked_at) {
        (true, None) => a.locked_at = Some(now),
        (false, Some(_)) => a.locked_at = None,
        _ => {}
    }
    let lock_k = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_astro_lock"), locked, if reduced { 0.0 } else { 0.35 });
    let gold = SIGNAL;
    let ptr = ui.input(|i| i.pointer.hover_pos());
    let mut busy = open_k < 1.0;

    // Anéis.
    for (ri, ring) in a.rings.iter_mut().enumerate() {
        let rr = R[ri + 1] * (0.6 + 0.4 * open_k);
        let n = ring.cands.len();
        // Giro alvo: o escolhido no alto; o mostrado persegue com mola (ou segue o arrasto).
        let target = -FRAC_PI_2 - slot_angle(ring.idx, n);
        let goal = ring.drag.unwrap_or(target);
        let mut diff = (goal - ring.ang).rem_euclid(TAU);
        if diff > PI {
            diff -= TAU;
        }
        if reduced {
            ring.ang = goal;
        } else {
            ring.ang += diff * (1.0 - (-dt * 12.0).exp());
            busy |= diff.abs() > 0.002;
        }
        let ring_col = mix(LINE_STRONG, gold, 0.25 + 0.6 * lock_k);
        p.circle_stroke(center, rr, Stroke::new(1.0 + lock_k, with_alpha(ring_col, 0.9 * open_k)));
        p.circle_stroke(center, rr + 16.0, Stroke::new(0.6, with_alpha(ring_col, 0.35 * open_k)));
        // Graduação: traços finos a cada 5°, maiores a cada 30°, girando com o anel.
        for t in 0..72 {
            let ang = ring.ang + t as f32 / 72.0 * TAU;
            let long = t % 6 == 0;
            let (r0, r1) = (rr + 2.0, rr + if long { 12.0 } else { 6.0 });
            let d = vec2(ang.cos(), ang.sin());
            p.line_segment([center + d * r0, center + d * r1], Stroke::new(if long { 1.0 } else { 0.6 }, with_alpha(ring_col, (if long { 0.7 } else { 0.35 }) * open_k)));
        }
        // Candidatos.
        for (k, id) in ring.cands.iter().enumerate() {
            let Some(res) = lib.resonator(*id) else { continue };
            let ang = ring.ang + slot_angle(k, n);
            let q = center + vec2(ang.cos(), ang.sin()) * rr;
            let chosen = k == ring.idx;
            let col = element_color(&element_key(lib, res));
            let owned = roster.has(*id);
            let pr = if chosen { 17.0 } else { 12.0 };
            let hit = Rect::from_center_size(q, Vec2::splat(pr * 2.4));
            let hov = ptr.is_some_and(|m| hit.contains(m)) && ring.drag.is_none();
            if chosen {
                radial(&p, q, Vec2::splat(pr * 3.2), with_alpha(mix(col, gold, lock_k), 0.35 * open_k));
            }
            p.circle_filled(q, pr, with_alpha(CONTROL, open_k));
            if let Some(icon) = &res.icon {
                let tint = if owned { Color32::WHITE } else { Color32::from_gray(150) };
                super::super::paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(q, Vec2::splat(pr * 2.0)), with_alpha(tint, open_k * if chosen || hov { 1.0 } else { 0.7 }));
            }
            p.circle_stroke(q, pr, Stroke::new(if chosen { 1.8 } else { 1.0 }, with_alpha(if chosen { mix(col, gold, lock_k) } else { col }, (if chosen || hov { 0.95 } else { 0.5 }) * open_k)));
            if chosen || hov {
                let out = vec2(ang.cos(), ang.sin());
                let lp = q + out * (pr + 14.0);
                let al = if out.x.abs() < 0.3 { Align2::CENTER_CENTER } else if out.x > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
                let name = format!("{}{}", loc(&res.name), if owned { "" } else { " · não tenho" });
                p.text(lp, al, name, FontId::new(FS_LABEL, theme::strong()), with_alpha(if chosen { STAR } else { TEXT }, open_k));
            }
            if hov {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if ui.input(|i| i.pointer.primary_clicked()) {
                    ring.idx = k;
                }
            }
        }
    }

    // Arrastar ou rolar sobre um anel gira ele.
    let resp = ui.interact(area, egui::Id::unique("sky_astro"), Sense::click_and_drag());
    let ring_at = |q: Pos2| {
        let d = q.distance(center);
        (0..2).find(|r| (d - R[r + 1]).abs() < 26.0)
    };
    if let Some(q) = ptr {
        if let Some(ri) = ring_at(q) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 8.0 && !ui.ctx().is_being_dragged(resp.id) {
                let ring = &mut a.rings[ri];
                let n = ring.cands.len();
                ring.idx = if dy < 0.0 { (ring.idx + 1) % n } else { (ring.idx + n - 1) % n };
            }
        }
    }
    if resp.drag_started() {
        if let Some(ri) = ui.input(|i| i.pointer.press_origin()).and_then(ring_at) {
            let ring = &mut a.rings[ri];
            ring.drag = Some(ring.ang);
        }
    }
    if resp.dragged() {
        if let (Some(q), Some(ring)) = (ptr, a.rings.iter_mut().find(|r| r.drag.is_some())) {
            let prev = q - resp.drag_delta() - center;
            let cur = q - center;
            let dang = cur.y.atan2(cur.x) - prev.y.atan2(prev.x);
            let dang = if dang > PI { dang - TAU } else if dang < -PI { dang + TAU } else { dang };
            ring.drag = ring.drag.map(|g| g + dang);
            busy = true;
        }
    }
    if resp.drag_stopped() {
        for ring in a.rings.iter_mut() {
            if let Some(g) = ring.drag.take() {
                // Solta: o candidato mais perto do alto fica.
                let n = ring.cands.len();
                let k = ((-FRAC_PI_2 - g) / TAU * n as f32).round().rem_euclid(n as f32) as usize;
                ring.idx = k % n;
                ring.ang = g;
            }
        }
    }

    // Ponteiro no alto (agulha dourada) e o trio ligado por linhas de luz.
    let tip = center + vec2(0.0, -(R[2] + 30.0) * (0.6 + 0.4 * open_k));
    let tri = [tip, tip + vec2(-7.0, -11.0), tip + vec2(7.0, -11.0)];
    p.add(egui::Shape::convex_polygon(tri.to_vec(), with_alpha(gold, open_k), Stroke::NONE));
    let top = |ri: usize| center + vec2(0.0, -R[ri + 1] * (0.6 + 0.4 * open_k));
    let tri_pts = [center + vec2(0.0, -R[0]), top(0), top(1)];
    let line_col = with_alpha(mix(SYN, gold, lock_k), (0.35 + 0.5 * lock_k) * open_k);
    p.line_segment([tri_pts[0], tri_pts[1]], Stroke::new(1.2 + lock_k, line_col));
    p.line_segment([tri_pts[1], tri_pts[2]], Stroke::new(1.2 + lock_k, line_col));
    // Pulso ao travar.
    if let Some(t0) = a.locked_at {
        let e = ((now - t0) as f32 / 0.9).clamp(0.0, 1.0);
        if e < 1.0 && !reduced {
            p.circle_stroke(center, R[2] * (0.5 + 0.7 * e), Stroke::new(2.0 * (1.0 - e), with_alpha(gold, 0.8 * (1.0 - e))));
            busy = true;
        }
    }

    // Centro: a principal.
    if let Some(res) = lib.resonator(main) {
        let col = element_color(&element_key(lib, res));
        radial(&p, center, Vec2::splat(R[0] * 2.0), with_alpha(mix(col, gold, lock_k), 0.3 * open_k));
        p.circle_filled(center, R[0] - 10.0, with_alpha(CONTROL, open_k));
        if let Some(icon) = &res.icon {
            super::super::paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(center, Vec2::splat((R[0] - 10.0) * 2.0)), with_alpha(Color32::WHITE, open_k));
        }
        p.circle_stroke(center, R[0] - 10.0, Stroke::new(2.0, with_alpha(mix(col, gold, lock_k), open_k)));
        p.circle_stroke(center, R[0], Stroke::new(1.0, with_alpha(mix(LINE_STRONG, gold, lock_k), 0.8 * open_k)));
    }

    // Leitura embaixo: os três pares reais e o estado.
    let (x, y) = (pick(&a.rings[0]), pick(&a.rings[1]));
    let nm = |id: u32| lib.resonator(id).map(|r| loc(&r.name)).unwrap_or("—");
    let info_y = center.y + R[2] + 44.0 * open_k;
    let head = if x == y {
        "Escolha dois parceiros diferentes".to_string()
    } else if locked {
        "Alinhado · um dos trios mais fortes nos guias".to_string()
    } else {
        format!("Afinidade {:.0}% da melhor", k_score * 100.0)
    };
    p.text(pos2(center.x, info_y), Align2::CENTER_CENTER, head, FontId::new(FS_BODY, theme::strong()), with_alpha(if locked { mix(gold, STAR, 0.4) } else { STAR }, open_k));
    let pairs = format!("{} + {}: {}   ·   {} + {}: {}   ·   {} + {}: {}   (vezes juntos nos guias)", nm(main), nm(x), pw(&pair, main, x), nm(main), nm(y), pw(&pair, main, y), nm(x), nm(y), pw(&pair, x, y));
    p.text(pos2(center.x, info_y + 20.0), Align2::CENTER_CENTER, pairs, FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, open_k));

    // Botões: salvar e fechar.
    let mut close = false;
    let by = info_y + 50.0;
    for (j, (label, tip)) in [("Salvar em Equipes", "Cria o time em Equipes com estas três"), ("Fechar", "Fecha o astrolábio (Esc)")].into_iter().enumerate() {
        let g = p.layout_no_wrap(label.into(), FontId::proportional(FS_LABEL), Color32::PLACEHOLDER);
        let w = g.size().x + 26.0;
        let bx = if j == 0 { center.x - w - 4.0 } else { center.x + 4.0 };
        let r = Rect::from_min_size(pos2(bx, by - 14.0), vec2(w, 28.0));
        let br = ui.interact(r, egui::Id::unique(("sky_astro_btn", j)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(br.id, br.hovered(), crate::motion::QUICK);
        let primary = j == 0;
        let fill = if primary { mix(STAR, gold, 0.25 * lock_k) } else { with_alpha(STAR, 0.06 + 0.08 * hov) };
        p.rect_filled(r, 14.0, with_alpha(fill, open_k * if primary { 0.85 + 0.15 * hov } else { 1.0 }));
        p.galley(r.center() - g.size() / 2.0, g, with_alpha(if primary { ON_SKY } else { mix(MUTED, STAR, hov) }, open_k));
        if br.on_hover_text(tip).clicked() {
            if primary && x != y {
                cx.actions.push(crate::app::Action::NewTeam(main, vec![x, y]));
            }
            close = true;
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        st.astro = None;
    }
    if busy {
        ui.ctx().request_repaint();
    }
    Some(area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melhor_trio_pelos_pares_dos_guias() {
        // Principal 1; candidatos 2, 3, 4. 1–2 e 1–3 fortes, mas 3–4 muito juntos.
        let pair: HashMap<(u32, u32), u32> = [((1, 2), 10), ((1, 3), 9), ((1, 4), 2), ((2, 3), 1), ((3, 4), 30)].into_iter().collect();
        let (s, (i, j)) = best(&pair, 1, &[2, 3, 4]);
        assert_eq!((i, j), (1, 2), "3 + 4: 2·9 + 2·2 + 30 = 52 > 2 + 3: 2·10 + 2·9 + 1 = 39");
        assert_eq!(s, 52.0);
        assert_eq!(affinity(&pair, 1, 2, 2), 0.0);
    }
}
