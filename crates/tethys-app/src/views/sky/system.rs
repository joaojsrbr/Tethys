//! Zoom infinito: chegando bem perto de uma estrela, ela vira um sistema, no próprio céu.
//!
//! Não é uma tela por cima: é a mesma câmera. De 8× a 12× o sistema se monta, anel por anel, em
//! volta da estrela (a selecionada ou a que estava sob o mouse), e rolar para fora desmonta na
//! ordem inversa. Tudo vem da ficha (`ResonatorDetail`) e do histórico:
//!
//! - **Centro:** o retrato, na cor do elemento.
//! - **Anel de sequência:** S1–S6 (`chain`), acesos até a sequência que você tem pelo histórico.
//! - **Planetas de habilidade:** `skills`, um por habilidade, na ordem da fonte.
//! - **Luas de arma:** `recommended_weapons` (até 3, a primeira é a mais recomendada).
//! - **Luas do time:** as vagas do Time 1 dos guias, com a ligação mais forte quanto mais guias
//!   citam o colega (`presence`).
//! - **Cinturão de materiais:** os itens de ascensão e de habilidade, com quanto custa cada um.
//!
//! Clique num planeta ou num nó de sequência abre o cartão com o texto real (e os
//! multiplicadores por nível, numa régua). Passar de 28× num planeta abre o cartão dele sozinho.
//! ← → trocam de planeta, Enter abre a ficha, Esc fecha o cartão e depois volta a câmera de antes.
//! Sem ficha, o sistema diz isso; sem kit (sync antigo), mostra só o que tem.

use super::*;
use tethys_sync::model::ResonatorDetail;

/// Zoom em que o sistema começa a se montar, em que está inteiro e o máximo da câmera.
pub(super) const ENTER: f32 = 8.0;
pub(super) const FULL: f32 = 12.0;
pub(super) const MAX_ZOOM: f32 = 64.0;
/// Zoom em que o planeta mais perto abre o cartão sozinho.
const CARD_ZOOM: f32 = 28.0;

/// O que está aberto no cartão.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pick {
    Skill(usize),
    Chain(usize),
}

/// O que está sob o mouse no sistema (o clique vai para o céu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit {
    Center,
    Skill(usize),
    Chain(usize),
    Weapon(u32),
    Mate(u32),
    Item(u32),
}

/// Estado do sistema (dentro do `SkyState`).
#[derive(Clone, Default)]
pub(super) struct Sys {
    /// Estrela do sistema (fica a mesma enquanto ele estiver aberto).
    pub(super) id: Option<u32>,
    /// Peso do quadro anterior (0 = fechado).
    pub(super) w: f32,
    pub(super) pick: Option<Pick>,
    /// Nível da habilidade no cartão (1 = primeiro).
    pub(super) level: usize,
    /// Giro das órbitas (para quando o mouse está em cima, para dar para clicar).
    spin: f32,
    /// Câmera antes de entrar (zoom e pan), para o Esc voltar exatamente lá.
    pub(super) back: Option<(f32, Vec2)>,
    zoom_prev: f32,
    /// A câmera já trouxe esta estrela para o meio (uma vez por mergulho).
    pub(super) centered: bool,
    /// Posição da estrela sem a câmera no quadro anterior: com as Órbitas girando, a câmera
    /// anda junto e o sistema não escorrega pela tela.
    pub(super) u_prev: Option<Vec2>,
}

/// Peso do sistema pelo zoom: 0 até 8×, 1 a partir de 12×.
pub(super) fn weight(zoom: f32) -> f32 {
    smooth((zoom - ENTER) / (FULL - ENTER))
}

/// Entrada de cada anel (0 = centro, 5 = cinturão): os de fora chegam depois e saem antes.
fn ring_k(w: f32, k: usize) -> f32 {
    ease_out(((w - k as f32 * 0.1) / 0.5).clamp(0.0, 1.0))
}

/// Um material do cinturão: id, raridade, ícone, total na ascensão, total de uma habilidade do
/// nível 1 ao máximo.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mat {
    pub id: u32,
    pub rarity: u8,
    pub icon: Option<String>,
    pub ascension: u32,
    pub per_skill: u32,
}

/// Materiais da ficha, somados por item: raros primeiro, depois os mais pedidos.
pub(super) fn belt(d: &ResonatorDetail) -> Vec<Mat> {
    let mut out: Vec<Mat> = vec![];
    let mut add = |id: u32, rarity: u8, icon: &Option<String>, asc: u32, skill: u32| match out.iter_mut().find(|m| m.id == id) {
        Some(m) => {
            m.ascension += asc;
            m.per_skill += skill;
        }
        None => out.push(Mat { id, rarity, icon: icon.clone(), ascension: asc, per_skill: skill }),
    };
    for a in &d.ascension {
        for it in &a.items {
            add(it.id, it.rarity, &it.icon, it.count, 0);
        }
    }
    for c in &d.skill_costs {
        for it in &c.items {
            add(it.id, it.rarity, &it.icon, 0, it.count);
        }
    }
    out.sort_by(|a, b| b.rarity.cmp(&a.rarity).then((b.ascension + b.per_skill).cmp(&(a.ascension + a.per_skill))).then(a.id.cmp(&b.id)));
    out
}

/// Zoom a partir do qual a estrela do mergulho já é escolhida (antes do sistema aparecer): a
/// mais perto do mouse fica presa, e o sistema nasce nela mesmo que ela saia do quadro.
pub(super) const PRELOCK: f32 = 4.0;

/// Escolhe a estrela do sistema: a selecionada (se está no quadro); senão a que já estava (se
/// ainda existe); senão a do quadro mais perto do mouse.
pub(super) fn choose(sel: Option<u32>, cur: Option<u32>, visible: &[(u32, Pos2)], exists: impl Fn(u32) -> bool, at: Pos2) -> Option<u32> {
    if let Some(s) = sel.filter(|s| visible.iter().any(|x| x.0 == *s)) {
        return Some(s);
    }
    if let Some(c) = cur.filter(|c| exists(*c)) {
        return Some(c);
    }
    visible.iter().min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|x| x.0)
}

/// Teclas do sistema aberto: ← → trocam de planeta, Enter abre a ficha. Devolve o id a abrir.
pub(super) fn keys(ui: &egui::Ui, s: &mut Sys, n_skills: usize) -> Option<u32> {
    if s.w < 0.5 || ui.ctx().text_edit_focused() {
        return None;
    }
    let (left, right, enter) = ui.input_mut(|i| {
        (
            n_skills > 0 && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
            n_skills > 0 && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if left || right {
        let cur = match s.pick {
            Some(Pick::Skill(k)) => k as i32,
            _ => if right { -1 } else { 0 },
        };
        let n = n_skills as i32;
        s.pick = Some(Pick::Skill((cur + if right { 1 } else { -1 }).rem_euclid(n) as usize));
    }
    enter.then_some(s.id).flatten()
}

/// Ícone do elemento; sem o asset (a web não traz todos), uma marca curta no lugar.
fn glyph(ui: &egui::Ui, store: &Store, icon: Option<&str>, r: Rect, tint: Color32, mark: &str, object: bool) {
    match icon.filter(|i| store.has_asset(i)) {
        Some(i) if object => paint_object(ui, &store.asset_uri(i), r, tint),
        Some(i) => paint_icon(ui, &store.asset_uri(i), r, tint),
        None => {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, mark, FontId::new((r.height() * 0.42).clamp(8.0, 22.0), theme::strong()), tint);
        }
    }
}

/// Iniciais de um nome ("Liberação de Ressonância" → "LR"), para a marca sem ícone.
fn initials(s: &str) -> String {
    s.split_whitespace().filter(|w| w.chars().next().is_some_and(|c| c.is_uppercase())).filter_map(|w| w.chars().next()).take(2).collect()
}

/// Rótulo pequeno ao lado de um elemento (nome e detalhe): à direita, ou à esquerda sem espaço.
fn tag(p: &egui::Painter, at: Pos2, gap: f32, text: String, col: Color32, bounds: Rect) {
    let g = p.layout_no_wrap(text, FontId::proportional(FS_LABEL), STAR);
    let size = g.size() + vec2(14.0, 8.0);
    let mut r = Rect::from_min_size(at + vec2(gap, -size.y / 2.0), size);
    if r.right() > bounds.right() - 8.0 {
        r = r.translate(vec2(-(size.x + gap * 2.0), 0.0));
    }
    let r = r.translate(vec2((bounds.left() + 8.0 - r.left()).max(0.0), 0.0));
    p.rect(r, 9.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94), Stroke::new(1.0, with_alpha(col, 0.55)), egui::StrokeKind::Inside);
    p.galley(r.min + vec2(7.0, 4.0), g, STAR);
}

/// Desenha o sistema da estrela `id` em `at` e devolve o que está sob o mouse.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, at: Pos2, rect: Rect, plot: Rect, zoom: f32, ptr: Option<Pos2>, dt: f32, reduced: bool) -> Option<Hit> {
    let w = weight(zoom);
    let s = &mut st.sys;
    let zoom_prev = std::mem::replace(&mut s.zoom_prev, zoom);
    s.w = w;
    let id = s.id.filter(|_| w > 0.001)?;
    let r = lib.resonator(id)?;
    let p = ui.painter_at(rect);
    let col = lib.element(r.element_id).map_or(STAR, |e| element_color(&e.key));
    let detail = cx.store.detail(id);
    let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
    // Unidade do sistema: cresce com o zoom (é zoom de verdade), 4% da altura a 8×.
    let u = plot.height() * 0.04 * zoom / ENTER;
    let ring = |k: usize| ring_k(w, k);

    // Véu: o céu em volta escurece, o sistema fica legível sobre estrelas e rótulos vizinhos.
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    radial(&p, at, Vec2::splat(u * 9.5), with_alpha(night, 0.96 * w));
    radial(&p, at, Vec2::splat(u * 6.0), with_alpha(night, 0.7 * w));
    radial(&p, at, Vec2::splat(u * 2.4), with_alpha(col, 0.16 * w));

    let mut hit: Option<(Hit, Pos2, String, Color32)> = None;
    let near = |q: Pos2, rr: f32| ptr.is_some_and(|m| m.distance(q) <= rr.max(9.0));
    let spin_on = !reduced && s.pick.is_none();
    let ang0 = -FRAC_PI_2;

    // --- Centro ---
    let k0 = ring(0);
    let r0 = u * 0.72 * (0.6 + 0.4 * k0);
    let portrait = detail.as_ref().and_then(|d| d.art.portrait.clone()).filter(|i| cx.store.has_asset(i)).or_else(|| r.icon.clone());
    p.circle_filled(at, r0 + 3.0, with_alpha(night, k0));
    if let Some(icon) = portrait.as_deref() {
        paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(at, Vec2::splat(r0 * 2.0)), with_alpha(Color32::WHITE, k0));
    }
    p.circle_stroke(at, r0, Stroke::new(1.6, with_alpha(col, 0.9 * k0)));
    if near(at, r0) {
        hit = Some((Hit::Center, at, format!("{} · abrir a ficha", loc(&r.name)), col));
    }

    // Nome, situação e dica, embaixo do sistema.
    let seq = ro.sequence(id);
    let have = ro.has(id);
    let name_y = at.y + u * 4.45;
    let kn = ring(1);
    p.text(pos2(at.x, name_y), Align2::CENTER_TOP, loc(&r.name).to_uppercase(), FontId::new(FS_READOUT, theme::strong()), with_alpha(STAR, kn));
    let status = match (detail.is_some(), have, seq) {
        (false, _, _) => "sem ficha desta estrela nesta biblioteca".to_string(),
        (true, true, Some(n)) => format!("você tem · S{n}"),
        (true, true, None) => "você tem".to_string(),
        (true, false, _) => "você não tem".to_string(),
    };
    p.text(pos2(at.x, name_y + 26.0), Align2::CENTER_TOP, status, FontId::proportional(FS_LABEL), with_alpha(MUTED, kn));
    p.text(pos2(at.x, name_y + 44.0), Align2::CENTER_TOP, "clique num planeta · ← → · Enter abre a ficha · Esc volta", FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, kn * 0.9));

    let Some(d) = detail else {
        return hit.map(|h| h.0);
    };
    if d.skills.is_empty() && d.chain.is_empty() {
        p.text(at + vec2(0.0, -u * 1.3), Align2::CENTER_BOTTOM, "sem kit nesta biblioteca", FontId::proportional(FS_LABEL), with_alpha(FAINT, kn));
    }

    // --- Anel de sequência (S1–S6) ---
    let k1 = ring(1);
    if k1 > 0.0 && !d.chain.is_empty() {
        let rr = u * 1.25;
        p.circle_stroke(at, rr, Stroke::new(1.0, with_alpha(col, 0.14 * k1)));
        let n = d.chain.len().max(1);
        for (j, node) in d.chain.iter().enumerate() {
            let a = ang0 + j as f32 / n as f32 * TAU;
            let q = at + vec2(a.cos(), a.sin()) * rr;
            let nr = u * 0.17 * (0.5 + 0.5 * k1);
            let lit = seq.is_some_and(|sq| node.index <= sq);
            let picked = s.pick == Some(Pick::Chain(j));
            p.circle_filled(q, nr, with_alpha(if lit { mix(night, col, 0.45) } else { night }, k1));
            glyph(ui, cx.store, node.icon.as_deref(), Rect::from_center_size(q, Vec2::splat(nr * 1.4)), with_alpha(Color32::WHITE, k1 * if lit { 1.0 } else { 0.45 }), &format!("{}", node.index), false);
            p.circle_stroke(q, nr, Stroke::new(if picked { 1.8 } else { 1.0 }, with_alpha(if picked { STAR } else { col }, if lit { 0.95 } else { 0.4 } * k1)));
            if u > 34.0 {
                p.text(q + vec2(0.0, nr + 3.0), Align2::CENTER_TOP, format!("S{}", node.index), FontId::proportional(FS_LABEL - 1.0), with_alpha(if lit { STAR } else { FAINT }, k1));
            }
            if hit.is_none() && near(q, nr * 1.2) {
                hit = Some((Hit::Chain(j), q, format!("S{} · {}{}", node.index, node.name, if lit { " · você tem" } else { "" }), col));
            }
        }
    }

    // --- Planetas de habilidade ---
    let k2 = ring(2);
    let mut skill_at: Vec<Pos2> = vec![];
    if k2 > 0.0 && !d.skills.is_empty() {
        let rr = u * 2.05;
        p.circle_stroke(at, rr, Stroke::new(1.0, with_alpha(STAR, 0.07 * k2)));
        let n = d.skills.len();
        for (j, sk) in d.skills.iter().enumerate() {
            let a = ang0 + s.spin + (j as f32 + 0.5) / n as f32 * TAU;
            let q = at + vec2(a.cos(), a.sin()) * rr * (0.7 + 0.3 * k2);
            skill_at.push(q);
            let pr = u * 0.27;
            let picked = s.pick == Some(Pick::Skill(j));
            radial(&p, q, Vec2::splat(pr * 2.6), with_alpha(col, 0.18 * k2));
            p.circle_filled(q, pr, with_alpha(theme::hex_color("#10131C").unwrap_or(CONTROL), k2));
            let mark = initials(&sk.kind);
            glyph(ui, cx.store, sk.icon.as_deref(), Rect::from_center_size(q, Vec2::splat(pr * 1.35)), with_alpha(mix(STAR, col, 0.25), k2), if mark.is_empty() { "✦" } else { &mark }, false);
            p.circle_stroke(q, pr, Stroke::new(if picked { 2.0 } else { 1.2 }, with_alpha(if picked { STAR } else { col }, 0.85 * k2)));
            if picked {
                p.circle_stroke(q, pr + 5.0, Stroke::new(1.0, with_alpha(STAR, 0.35 * k2)));
            }
            if hit.is_none() && near(q, pr * 1.15) {
                hit = Some((Hit::Skill(j), q, format!("{} · {}", sk.kind, sk.name), col));
            }
        }
    }

    // --- Luas de arma ---
    let k3 = ring(3);
    if k3 > 0.0 {
        let rr = u * 2.8;
        let ws: Vec<_> = d.recommended_weapons.iter().filter_map(|wid| lib.weapon(*wid)).take(3).collect();
        for (j, wp) in ws.iter().enumerate() {
            let a = ang0 + 0.35 - s.spin * 0.6 + j as f32 * 0.42;
            let q = at + vec2(a.cos(), a.sin()) * rr;
            let mr = u * if j == 0 { 0.24 } else { 0.19 };
            let wc = theme::rarity_gradient(wp.rarity).0;
            p.circle_filled(q, mr, with_alpha(theme::hex_color("#10131C").unwrap_or(CONTROL), k3));
            glyph(ui, cx.store, wp.icon.as_deref(), Rect::from_center_size(q, Vec2::splat(mr * 1.7)), with_alpha(Color32::WHITE, k3), &initials(loc(&wp.name)), true);
            p.circle_stroke(q, mr, Stroke::new(1.0, with_alpha(wc, 0.8 * k3)));
            let have_w = ro.refinement(wp.id).map(|n| format!(" · você tem R{n}")).unwrap_or_default();
            if hit.is_none() && near(q, mr * 1.2) {
                hit = Some((Hit::Weapon(wp.id), q, format!("Arma recomendada nº {} · {}{have_w}", j + 1, loc(&wp.name)), wc));
            }
        }
    }

    // --- Luas do time (Time 1 dos guias) ---
    let k4 = ring(4);
    if let Some(t) = d.team.as_ref().filter(|_| k4 > 0.0) {
        let rr = u * 3.4;
        let n = t.slots.len().max(1);
        for (j, slot) in t.slots.iter().enumerate() {
            let Some(m) = lib.resonator(slot.main) else { continue };
            let mc = lib.element(m.element_id).map_or(STAR, |e| element_color(&e.key));
            let a = ang0 + PI + (j as f32 - (n as f32 - 1.0) / 2.0) * 0.55 + s.spin * 0.4;
            let q = at + vec2(a.cos(), a.sin()) * rr;
            let cites = t.presence.iter().find(|x| x.0 == slot.main).map_or(0, |x| x.1);
            let f = if t.guides > 0 { (cites as f32 / t.guides as f32).clamp(0.0, 1.0) } else { 0.0 };
            let mr = u * 0.26;
            p.line_segment([at + (q - at).normalized() * (u * 2.4), q - (q - at).normalized() * mr], Stroke::new(0.8 + 1.6 * f, with_alpha(mc, (0.15 + 0.5 * f) * k4)));
            p.circle_filled(q, mr + 2.0, with_alpha(night, k4));
            if let Some(icon) = m.icon.as_deref() {
                paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(q, Vec2::splat(mr * 2.0)), with_alpha(Color32::WHITE, k4));
            }
            p.circle_stroke(q, mr, Stroke::new(1.3, with_alpha(mc, 0.9 * k4)));
            if hit.is_none() && near(q, mr * 1.15) {
                let guias = if t.guides > 0 { format!(" · em {cites} de {} guias", t.guides) } else { String::new() };
                hit = Some((Hit::Mate(m.id), q, format!("Time 1 · {}{guias}", loc(&m.name)), mc));
            }
        }
    }

    // --- Cinturão de materiais ---
    let k5 = ring(5);
    let mats = belt(&d);
    if k5 > 0.0 && !mats.is_empty() {
        let rr = u * 3.95;
        let n = mats.len().min(16);
        p.circle_stroke(at, rr, Stroke::new(1.0, with_alpha(STAR, 0.05 * k5)));
        for (j, m) in mats.iter().take(n).enumerate() {
            let a = ang0 - s.spin * 0.25 + (j as f32 + 0.25) / n as f32 * TAU;
            let q = at + vec2(a.cos(), a.sin()) * rr;
            let ir = u * 0.15;
            let rc = theme::rarity_gradient(m.rarity).0;
            p.circle_filled(q, ir, with_alpha(theme::hex_color("#10131C").unwrap_or(CONTROL), 0.9 * k5));
            let mark = cx.store.item(m.id).map(|x| initials(loc(&x.name))).unwrap_or_default();
            glyph(ui, cx.store, m.icon.as_deref(), Rect::from_center_size(q, Vec2::splat(ir * 1.7)), with_alpha(Color32::WHITE, k5), &mark, false);
            p.circle_stroke(q, ir, Stroke::new(1.0, with_alpha(rc, 0.5 * k5)));
            if hit.is_none() && near(q, ir * 1.3) {
                let name = cx.store.item(m.id).map(|x| loc(&x.name).to_string()).unwrap_or_else(|| format!("Item {}", m.id));
                let mut parts: Vec<String> = vec![];
                if m.ascension > 0 {
                    parts.push(format!("ascensão {}", m.ascension));
                }
                if m.per_skill > 0 {
                    parts.push(format!("{} por habilidade até o máximo", m.per_skill));
                }
                hit = Some((Hit::Item(m.id), q, format!("{name} · {}", parts.join(" · ")), rc));
            }
        }
    }

    // Giro: só sem cartão aberto e sem o mouse em cima de algo (dá para clicar).
    if spin_on && hit.is_none() {
        s.spin = (s.spin + dt * 0.05) % TAU;
        crate::motion::ambient(ui.ctx(), 33);
    }

    // Mergulho num planeta: passar de 28× abre o cartão do planeta mais perto do mouse.
    if zoom_prev < CARD_ZOOM && zoom >= CARD_ZOOM && s.pick.is_none() {
        let m = ptr.unwrap_or(at);
        s.pick = skill_at.iter().enumerate().min_by(|a, b| a.1.distance(m).total_cmp(&b.1.distance(m))).map(|(j, _)| Pick::Skill(j));
    }

    if let Some((h, q, text, c)) = &hit {
        let gap = match h {
            Hit::Center => r0,
            Hit::Skill(_) | Hit::Mate(_) => u * 0.3,
            Hit::Weapon(_) | Hit::Chain(_) => u * 0.22,
            Hit::Item(_) => u * 0.18,
        } + 8.0;
        tag(&p, *q, gap, text.clone(), *c, rect);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // --- Cartão do que está aberto ---
    if let Some(pick) = s.pick {
        let anchor = match pick {
            Pick::Skill(j) => skill_at.get(j).copied(),
            Pick::Chain(j) => {
                let n = d.chain.len().max(1);
                let a = ang0 + j as f32 / n as f32 * TAU;
                Some(at + vec2(a.cos(), a.sin()) * u * 1.25)
            }
        };
        let card_k = ring(2);
        if let (Some(q), true) = (anchor, card_k > 0.3) {
            if let Some(r) = card(ui, cx, &d, s, pick, q, at, rect, col, card_k) {
                st.blocked.push(r);
            }
        }
    }
    hit.map(|h| h.0)
}

/// O cartão do planeta (habilidade) ou do nó (sequência): texto real e multiplicadores por nível.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, cx: &Ctx, d: &ResonatorDetail, s: &mut Sys, pick: Pick, q: Pos2, center: Pos2, rect: Rect, col: Color32, a: f32) -> Option<Rect> {
    const W: f32 = 340.0;
    let (kicker, title, body, attrs, icon) = match pick {
        Pick::Skill(j) => {
            let sk = d.skills.get(j)?;
            (sk.kind.clone(), sk.name.clone(), sk.description.clone(), Some(&sk.attributes), sk.icon.clone())
        }
        Pick::Chain(j) => {
            let n = d.chain.get(j)?;
            (format!("Sequência S{}", n.index), n.name.clone(), n.description.clone(), None, n.icon.clone())
        }
    };
    // Do lado de fora do sistema (o planeta à esquerda do centro abre o cartão à esquerda), para
    // não cobrir o retrato; sem espaço desse lado, vai para o outro.
    let fits_r = q.x + 40.0 + W < rect.right() - 16.0;
    let fits_l = q.x - 40.0 - W > rect.left() + 16.0;
    let right = if q.x >= center.x { fits_r || !fits_l } else { !fits_l && fits_r };
    let x = if right { q.x + 40.0 } else { q.x - 40.0 - W };
    let top = (q.y - 80.0).clamp(rect.top() + 70.0, (rect.bottom() - 360.0).max(rect.top() + 70.0));
    let area = Rect::from_min_size(pos2(x.clamp(rect.left() + 16.0, rect.right() - 16.0 - W), top), vec2(W, (rect.bottom() - top - 16.0).max(120.0)));
    let id = ui.make_persistent_id(("sky_sys_card", d.id, format!("{pick:?}")));
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(area).id_salt(id), |ui| {
            ui.set_opacity(a);
            glass()
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(W - 28.0);
                    ui.horizontal(|ui| {
                        let (b, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().circle_filled(b.center(), 17.0, with_alpha(col, 0.18));
                        let mark = initials(&kicker);
                        glyph(ui, cx.store, icon.as_deref(), b.shrink(6.0), STAR, if mark.is_empty() { "✦" } else { &mark }, false);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(egui::RichText::new(kicker.to_uppercase()).size(FS_LABEL - 1.5).color(SKY).extra_letter_spacing(1.0));
                            ui.label(theme::title(&title, FS_PANEL_TITLE));
                        });
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().id_salt(id.with("txt")).max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                        rich_text(ui, &body, FS_LABEL + 1.0, TEXT, egui::FontFamily::Proportional);
                    });
                    if let Some(attrs) = attrs.filter(|a| !a.is_empty()) {
                        let max = attrs.iter().map(|a| a.values.len()).max().unwrap_or(0).min(10);
                        if max > 0 {
                            ui.add_space(6.0);
                            let l = ui.available_rect_before_wrap();
                            ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
                            ui.add_space(8.0);
                            if s.level == 0 || s.level > max {
                                s.level = max;
                            }
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Nível").size(FS_LABEL).color(MUTED));
                                ui.label(egui::RichText::new(format!("{}", s.level)).size(FS_CONTROL).color(STAR));
                                ui.spacing_mut().slider_width = 180.0;
                                ui.add(egui::Slider::new(&mut s.level, 1..=max).show_value(false));
                                ui.label(egui::RichText::new(format!("de {max}")).size(FS_LABEL - 1.0).color(FAINT));
                            });
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical().id_salt(id.with("attrs")).max_height(160.0).auto_shrink([false, true]).show(ui, |ui| {
                                for at in attrs {
                                    let v = at.values.get(s.level - 1).or(at.values.last()).cloned().unwrap_or_default();
                                    ui.horizontal(|ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(egui::RichText::new(&at.name).size(FS_LABEL).color(MUTED));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(egui::RichText::new(v).size(FS_LABEL).color(STAR).monospace());
                                        });
                                    });
                                }
                            });
                        }
                    }
                })
                .response
                .rect
        })
        .inner;
    // Fio do cartão até o planeta.
    let edge = if right { pos2(out.left(), (q.y).clamp(out.top() + 14.0, out.bottom() - 14.0)) } else { pos2(out.right(), (q.y).clamp(out.top() + 14.0, out.bottom() - 14.0)) };
    ui.painter().line_segment([q, edge], Stroke::new(1.0, with_alpha(col, 0.5 * a)));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::{Ascension, ItemCost, LevelCost};

    fn item(id: u32, count: u32, rarity: u8) -> ItemCost {
        ItemCost { id, count, rarity, icon: None }
    }

    #[test]
    fn peso_pelo_zoom() {
        assert_eq!(weight(4.0), 0.0);
        assert_eq!(weight(ENTER), 0.0);
        assert_eq!(weight(FULL), 1.0);
        assert!(weight(10.0) > 0.0 && weight(10.0) < 1.0);
        // Os anéis de fora chegam depois.
        assert!(ring_k(0.3, 0) > ring_k(0.3, 5));
        assert_eq!(ring_k(1.0, 5), 1.0);
    }

    #[test]
    fn cinturao_soma_por_item() {
        let d = ResonatorDetail {
            ascension: vec![Ascension { level_limit: 40, gold: 0, items: vec![item(1, 4, 2), item(2, 3, 4)] }, Ascension { level_limit: 50, gold: 0, items: vec![item(1, 8, 2)] }],
            skill_costs: vec![LevelCost { level: 2, items: vec![item(1, 2, 2), item(3, 1, 5)] }],
            ..Default::default()
        };
        let b = belt(&d);
        assert_eq!(b.iter().map(|m| m.id).collect::<Vec<_>>(), vec![3, 2, 1], "raros primeiro");
        let m1 = b.iter().find(|m| m.id == 1).unwrap();
        assert_eq!((m1.ascension, m1.per_skill), (12, 2));
        assert!(belt(&ResonatorDetail::default()).is_empty());
    }

    #[test]
    fn escolhe_selecionada_depois_a_atual_depois_a_mais_perto() {
        let stars = [(1, pos2(0.0, 0.0)), (2, pos2(100.0, 0.0)), (3, pos2(200.0, 0.0))];
        let exists = |id: u32| id <= 5;
        assert_eq!(choose(Some(3), Some(2), &stars, exists, pos2(0.0, 0.0)), Some(3));
        assert_eq!(choose(None, Some(2), &stars, exists, pos2(0.0, 0.0)), Some(2));
        assert_eq!(choose(None, None, &stars, exists, pos2(190.0, 5.0)), Some(3));
        // Selecionada fora do quadro não vale; a presa fora do quadro continua.
        assert_eq!(choose(Some(5), None, &stars, exists, pos2(90.0, 0.0)), Some(2));
        assert_eq!(choose(None, Some(5), &stars, exists, pos2(90.0, 0.0)), Some(5));
        assert_eq!(choose(None, Some(9), &stars, exists, pos2(90.0, 0.0)), Some(2));
    }
}
