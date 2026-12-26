//! Astrolábio de times, no próprio mapa. A estrela em foco vira o centro de um instrumento: os
//! parceiros que mais aparecem com ela nos guias saem do lugar e voam até o anel de fora, com o
//! retrato à mostra. Os dois escolhidos descem para o anel de dentro e formam o trio (linhas de
//! luz). Clicar num parceiro do anel troca a escolha; quando o trio chega perto do melhor
//! possível, o instrumento trava e acende em ouro. "Abrir na Oficina" cria o time.
//!
//! A afinidade é só o que os guias dizem: quantas vezes cada par aparece junto (principal com
//! cada parceiro e os dois parceiros entre si). Não é dano nem pontuação inventada.

use super::*;

/// Candidatos no anel.
const CANDS: usize = 10;
/// Raio do anel de dentro (os dois escolhidos) e do anel de fora (os candidatos), em pixels.
const R_IN: f32 = 92.0;
const R_OUT: f32 = 172.0;
/// Trava quando a afinidade passa desta fração do melhor trio possível.
const LOCK: f32 = 0.85;
/// Duração da abertura (o voo das estrelas) e do fechamento.
const OPEN_S: f32 = 0.85;
const CLOSE_S: f32 = 0.5;

#[derive(Clone)]
pub(super) struct Astro {
    pub(super) main: u32,
    cands: Vec<u32>,
    /// Índices (em `cands`) dos dois escolhidos; o mais antigo sai quando chega outro.
    picks: [usize; 2],
    opened: f64,
    closing: Option<f64>,
    locked_at: Option<f64>,
    /// Onde a principal está na tela (atualizado pelo céu a cada quadro).
    pub(super) center: Option<Pos2>,
}

/// Abre o astrolábio na estrela `main` (precisa de parceiros nos guias). A câmera voa até ela.
pub(super) fn open(st: &mut SkyState, main: u32, now: f64) -> bool {
    let Some(graph) = st.graph.clone() else { return false };
    let cands: Vec<u32> = graph.neighbors(main).into_iter().map(|x| x.0).take(CANDS).collect();
    if cands.len() < 2 {
        return false;
    }
    // O instrumento é das constelações: na Galáxia, abre lá.
    st.galaxy &= st.mode != Mode::Synergy;
    let pair = pair_map(&graph);
    // Começa no melhor trio (abre já travado; trocar mostra as alternativas).
    let (i, j) = best(&pair, main, &cands).1;
    st.astro = Some(Astro { main, cands, picks: [i, j], opened: now, closing: None, locked_at: None, center: None });
    st.fly = Some(main);
    true
}

/// Fecha com animação (as estrelas voltam ao lugar).
pub(super) fn close(st: &mut SkyState, now: f64) {
    if let Some(a) = st.astro.as_mut() {
        if a.closing.is_none() {
            a.closing = Some(now);
        }
    }
}

/// Peso do instrumento (0–1): sobe na abertura, desce no fechamento.
pub(super) fn weight(a: &Astro, now: f64, reduced: bool) -> f32 {
    if reduced {
        return if a.closing.is_some() { 0.0 } else { 1.0 };
    }
    match a.closing {
        Some(t0) => 1.0 - ease_out(((now - t0) as f32 / CLOSE_S).clamp(0.0, 1.0)),
        None => ((now - a.opened) as f32 / OPEN_S).clamp(0.0, 1.0),
    }
}

/// Aberto e não fechando.
pub(super) fn active(a: &Astro) -> bool {
    a.closing.is_none()
}

/// Acabou de fechar (pode sair do estado)?
pub(super) fn done(a: &Astro, now: f64, reduced: bool) -> bool {
    a.closing.is_some() && weight(a, now, reduced) <= 0.0
}

/// A estrela faz parte do instrumento (principal ou candidata)?
pub(super) fn part(a: &Astro, id: u32) -> bool {
    id == a.main || a.cands.contains(&id)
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

/// Ângulo de cada candidato no anel de fora (os escolhidos descem para o de dentro, nos
/// ângulos −150° e −30°: o trio é um triângulo com a principal embaixo).
fn slot(a: &Astro, k: usize) -> (f32, f32) {
    if k == a.picks[0] {
        return (-150f32.to_radians(), R_IN);
    }
    if k == a.picks[1] {
        return (-30f32.to_radians(), R_IN);
    }
    let rest: Vec<usize> = (0..a.cands.len()).filter(|i| !a.picks.contains(i)).collect();
    let j = rest.iter().position(|i| *i == k).unwrap_or(0);
    // O anel de fora cobre a volta toda, começando embaixo (o alto é do trio).
    (FRAC_PI_2 + (j as f32 + 0.5) / rest.len().max(1) as f32 * TAU, R_OUT)
}

/// Para onde cada candidata voa (em tela), com o peso de voo de cada uma (atrasos em cascata).
pub(super) fn targets(a: &Astro, center: Pos2, w: f32) -> Vec<(u32, Pos2, f32)> {
    a.cands
        .iter()
        .enumerate()
        .map(|(k, id)| {
            let (ang, r) = slot(a, k);
            let delay = k as f32 / a.cands.len() as f32 * 0.35;
            let kk = smooth(((w - delay) / (1.0 - 0.35)).clamp(0.0, 1.0));
            (*id, center + vec2(ang.cos(), ang.sin()) * r, kk)
        })
        .collect()
}

/// Clique numa estrela com o instrumento aberto. Devolve se o clique foi do instrumento.
pub(super) fn click(st: &mut SkyState, id: u32) -> bool {
    let Some(a) = st.astro.as_mut() else { return false };
    if a.closing.is_some() {
        return false;
    }
    if id == a.main {
        return true;
    }
    let Some(k) = a.cands.iter().position(|c| *c == id) else { return false };
    if !a.picks.contains(&k) {
        a.picks = [a.picks[1], k];
    }
    true
}

/// Instrumento por baixo das estrelas: véu, anéis graduados, o trio em linhas de luz e o
/// medidor de afinidade em arco.
pub(super) fn under(p: &egui::Painter, st: &mut SkyState, center: Pos2, w: f32, now: f64, reduced: bool) {
    let Some(graph) = st.graph.clone() else { return };
    let Some(a) = st.astro.as_mut() else { return };
    if w <= 0.002 {
        return;
    }
    let pair = pair_map(&graph);
    let (score_best, _) = best(&pair, a.main, &a.cands);
    let (x, y) = (a.cands[a.picks[0]], a.cands[a.picks[1]]);
    let score = affinity(&pair, a.main, x, y);
    let k_score = if score_best > 0.0 { score / score_best } else { 0.0 };
    let locked = k_score >= LOCK;
    match (locked, a.locked_at) {
        (true, None) => a.locked_at = Some(now),
        (false, Some(_)) => a.locked_at = None,
        _ => {}
    }
    let gold = SIGNAL;
    let lock_k = if locked { 1.0 } else { 0.0 } * w;
    let e = ease_out(w);
    // Véu: o resto do céu recua para o instrumento aparecer.
    radial(p, center, Vec2::splat(R_OUT + 260.0), with_alpha(Color32::BLACK, 0.55 * e));
    p.circle_filled(center, (R_OUT + 34.0) * (0.85 + 0.15 * e), with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.62 * e));
    let ring_col = mix(LINE_STRONG, gold, 0.2 + 0.6 * lock_k);
    // Anel de fora: graduação girando devagar (5° finos, 30° longos).
    let rot = if reduced { 0.0 } else { (now * 0.05) as f32 };
    let ro = R_OUT * (0.7 + 0.3 * e);
    p.circle_stroke(center, ro, Stroke::new(1.0, with_alpha(ring_col, 0.7 * e)));
    p.circle_stroke(center, ro + 24.0, Stroke::new(0.6, with_alpha(ring_col, 0.28 * e)));
    for t in 0..72 {
        let ang = rot + t as f32 / 72.0 * TAU;
        let long = t % 6 == 0;
        let d = vec2(ang.cos(), ang.sin());
        p.line_segment([center + d * (ro + 24.0), center + d * (ro + if long { 12.0 } else { 18.0 })], Stroke::new(if long { 1.0 } else { 0.6 }, with_alpha(ring_col, (if long { 0.6 } else { 0.3 }) * e)));
    }
    // Anel de dentro e o medidor: o arco dourado enche até a afinidade do trio.
    let ri = R_IN * (0.7 + 0.3 * e);
    p.circle_stroke(center, ri, Stroke::new(1.0, with_alpha(ring_col, 0.55 * e)));
    let shown_k = k_score.clamp(0.0, 1.0);
    let arc_r = ri + 9.0;
    let a0 = FRAC_PI_2 + 0.35;
    let span = TAU - 0.7;
    let n = 96;
    let pts = |frac: f32| -> Vec<Pos2> { (0..=((n as f32 * frac) as usize).max(1)).map(|i| a0 + span * (i as f32 / n as f32).min(frac)).map(|ang| center + vec2(ang.cos(), ang.sin()) * arc_r).collect() };
    p.add(egui::Shape::line(pts(1.0), Stroke::new(3.0, with_alpha(STAR, 0.06 * e))));
    p.add(egui::Shape::line(pts(shown_k * e), Stroke::new(3.0, with_alpha(mix(SYN, gold, lock_k), 0.85 * e))));
    // O trio: linhas de luz da principal aos dois escolhidos e entre eles.
    let at = |k: usize| {
        let (ang, r) = slot(a, k);
        center + vec2(ang.cos(), ang.sin()) * r * (0.7 + 0.3 * e)
    };
    let (pa, pb) = (at(a.picks[0]), at(a.picks[1]));
    let lc = with_alpha(mix(SYN, gold, lock_k), (0.3 + 0.5 * lock_k) * e);
    for (u, v) in [(center, pa), (center, pb), (pa, pb)] {
        p.line_segment([u, v], Stroke::new(5.0, with_alpha(lc, 0.12 * e)));
        p.line_segment([u, v], Stroke::new(1.2 + lock_k, lc));
    }
    // Fios finos até os candidatos de fora (quem mais aparece junto, mais forte).
    let maxw = a.cands.iter().map(|c| pw(&pair, a.main, *c)).max().unwrap_or(1).max(1) as f32;
    for (k, c) in a.cands.iter().enumerate() {
        if a.picks.contains(&k) {
            continue;
        }
        let q = at(k);
        let s = pw(&pair, a.main, *c) as f32 / maxw;
        p.line_segment([center + (q - center) * 0.62, q], Stroke::new(0.8, with_alpha(SYN, (0.08 + 0.25 * s) * e)));
    }
    // Pulso ao travar.
    if let Some(t0) = a.locked_at {
        let k = ((now - t0) as f32 / 0.9).clamp(0.0, 1.0);
        if k < 1.0 && !reduced {
            p.circle_stroke(center, R_IN + (R_OUT - R_IN + 40.0) * ease_out(k), Stroke::new(2.4 * (1.0 - k), with_alpha(gold, 0.8 * (1.0 - k))));
        }
    }
}

/// Leitura e botões embaixo do instrumento. Devolve o retângulo ocupado.
pub(super) fn controls(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, now: f64) -> Option<Rect> {
    let graph = st.graph.clone()?;
    let reduced = theme::reduced(ui.ctx());
    let a = st.astro.as_ref()?;
    let center = a.center?;
    let w = ease_out(weight(a, now, reduced));
    if w <= 0.01 {
        return None;
    }
    let pair = pair_map(&graph);
    let (score_best, _) = best(&pair, a.main, &a.cands);
    let (main, x, y) = (a.main, a.cands[a.picks[0]], a.cands[a.picks[1]]);
    let k_score = if score_best > 0.0 { affinity(&pair, main, x, y) / score_best } else { 0.0 };
    let locked = k_score >= LOCK;
    let gold = SIGNAL;
    let nm = |id: u32| lib.resonator(id).map(|r| loc(&r.name)).unwrap_or("—");
    let p = ui.painter().clone();
    let top = center.y + R_OUT + 44.0 + 10.0 * (1.0 - w);
    let head = if locked { "Alinhado · um dos trios mais fortes nos guias".to_string() } else { format!("Afinidade {:.0}% do melhor trio", k_score * 100.0) };
    let hg = p.layout_no_wrap(head, FontId::new(FS_BODY, theme::strong()), STAR);
    let pairs = format!("{} + {}: {}  ·  {} + {}: {}  ·  {} + {}: {}  (vezes juntos nos guias)", nm(main), nm(x), pw(&pair, main, x), nm(main), nm(y), pw(&pair, main, y), nm(x), nm(y), pw(&pair, x, y));
    let pg = p.layout_no_wrap(pairs, FontId::proportional(FS_LABEL - 1.0), MUTED);
    let hint = p.layout_no_wrap("Clique num parceiro do anel para trocar".to_owned(), FontId::proportional(FS_LABEL - 1.0), FAINT);
    let cw = hg.size().x.max(pg.size().x).max(320.0) + 32.0;
    let card = Rect::from_min_size(pos2(center.x - cw / 2.0, top), vec2(cw, 112.0));
    p.rect(card, 14.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.9 * w), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, gold, if locked { 0.5 } else { 0.0 }), w)), egui::StrokeKind::Inside);
    p.galley(pos2(center.x - hg.size().x / 2.0, card.top() + 12.0), hg, with_alpha(if locked { mix(gold, STAR, 0.4) } else { STAR }, w));
    p.galley(pos2(center.x - pg.size().x / 2.0, card.top() + 36.0), pg, with_alpha(MUTED, w));
    p.galley(pos2(center.x - hint.size().x / 2.0, card.top() + 54.0), hint, with_alpha(FAINT, w));
    let mut close_now = false;
    let by = card.top() + 90.0;
    for (j, (label, tip)) in [("Abrir na Oficina", "Guarda o time com estas três e mostra o dano"), ("Fechar", "As estrelas voltam ao lugar (Esc)")].into_iter().enumerate() {
        let g = p.layout_no_wrap(label.into(), FontId::proportional(FS_LABEL), Color32::PLACEHOLDER);
        let bw = g.size().x + 26.0;
        let bx = if j == 0 { center.x - bw - 4.0 } else { center.x + 4.0 };
        let r = Rect::from_min_size(pos2(bx, by - 14.0), vec2(bw, 28.0));
        let br = ui.interact(r, egui::Id::unique(("sky_astro_btn", j)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(br.id, br.hovered(), crate::motion::QUICK);
        let primary = j == 0;
        let fill = if primary { mix(STAR, gold, if locked { 0.25 } else { 0.0 }) } else { with_alpha(STAR, 0.06 + 0.08 * hov) };
        p.rect_filled(r, 14.0, with_alpha(fill, w * if primary { 0.85 + 0.15 * hov } else { 1.0 }));
        p.galley(r.center() - g.size() / 2.0, g, with_alpha(if primary { ON_SKY } else { mix(MUTED, STAR, hov) }, w));
        if br.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::action_tip(br, tip, None).clicked() {
            if primary {
                cx.actions.push(crate::app::Action::NewTeam(main, vec![x, y]));
                st.feats.toast = Some((format!("Time salvo na Oficina: {} + {} + {}", nm(main), nm(x), nm(y)), now));
            }
            close_now = true;
        }
    }
    if close_now {
        close(st, now);
    }
    Some(card)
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

    #[test]
    fn escolher_troca_o_mais_antigo() {
        let mut a = Astro { main: 1, cands: vec![2, 3, 4, 5], picks: [0, 1], opened: 0.0, closing: None, locked_at: None, center: None };
        // Os escolhidos ficam no anel de dentro; o resto no de fora.
        assert_eq!(slot(&a, 0).1, R_IN);
        assert_eq!(slot(&a, 2).1, R_OUT);
        a.picks = [a.picks[1], 3];
        assert_eq!(a.picks, [1, 3]);
        assert_eq!(slot(&a, 0).1, R_OUT);
    }
}
