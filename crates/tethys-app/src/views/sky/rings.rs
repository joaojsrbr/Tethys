//! A terceira altura do Céu: a pessoa no meio, de corpo inteiro, e a vida dela em volta, em anéis
//! deitados que passam por trás e pela frente dela.
//!
//! De dentro para fora: sequência (S1–S6), habilidades, armas recomendadas, Time 1 e materiais. Cada coisa
//! tem lugar certo, com o nome embaixo, e o mesmo para todo mundo: os corpos ficam dos dois lados da
//! pessoa ([`Plane::beside`]), nunca em cima dela; numa tela em pé, em leque abaixo do rosto. O que se mexe é a profundidade: com o mouse, quem está na
//! frente anda mais do que quem está atrás.
//!
//! As regras (o que cada anel tem, zoom, teclas e cartão) estão em `system`; aqui fica o desenho e o que o
//! mouse encontra.

use super::system::{belt, card, glyph, initials, ring_k, short, sides, tag, weight, Arrival, Hit, Pick, Sys, CARD_ZOOM, ENTER, FULL, LAND, NEAR};
use super::*;
use tethys_sync::model::ResonatorDetail;

/// Raio de cada anel, em unidades do sistema (`u`).
const RINGS: [f32; 5] = [5.7, 7.7, 9.7, 11.7, 13.3];
const CHAIN: usize = 0;
const SKILLS: usize = 1;
const WEAPONS: usize = 2;
const TEAM: usize = 3;
const BELT: usize = 4;
/// Quanto os anéis estão deitados (altura ÷ largura).
const FLAT: f32 = 0.42;
/// De que altura a que altura cada anel é ocupado, dos dois lados (rad; 0 = na horizontal, para baixo é a
/// frente). No meio fica a pessoa e, embaixo dela, o nome.
const SPAN: [(f32, f32); 5] = [(0.02, 0.80), (-0.74, 0.84), (-0.36, 0.46), (-0.34, 0.24), (-0.46, 0.80)];
/// Numa tela em pé não há lugar dos lados: tudo passa na frente da pessoa, em leque, abaixo do rosto. As
/// armas e o time dividem o mesmo anel, cada um do seu lado.
const SLIM: f32 = 0.7;
const SLIM_RINGS: [f32; 5] = [4.8, 7.4, 10.4, 10.4, 12.9];
const SLIM_SPAN: [(f32, f32); 5] = [(0.35, 1.33), (-0.12, 1.36), (0.30, 1.20), (0.45, 1.10), (0.25, 1.38)];
/// A partir do pouso a figura cresce só mais este tanto: mais perto, quem cresce são os planetas, e ela
/// recua (de um zoom ao outro) até sobrar esta parte.
const SWELL: f32 = 1.2;
const THIN: (f32, f32) = (16.0, 28.0);
const LEFT: f32 = 0.55;
/// Raio máximo de um planeta (pt): dali em diante o ícone não tem mais o que mostrar.
const BIGGEST: f32 = 56.0;
/// Quanto quem está bem na frente anda com o mouse (unidades do sistema).
const DEEP: Vec2 = vec2(0.42, 0.20);

/// O plano dos anéis: centro, unidade, o quanto ele se estreita numa tela em pé e o quanto o mouse o
/// inclina.
#[derive(Clone, Copy)]
struct Plane {
    at: Pos2,
    u: f32,
    wide: f32,
    tall: f32,
    lean: Vec2,
}

impl Plane {
    /// O lugar no anel de raio `r` (unidades), e a profundidade: 1 = bem na frente, -1 = bem atrás.
    fn at(&self, r: f32, a: f32) -> (Pos2, f32) {
        let (s, c) = a.sin_cos();
        let near = -self.lean * DEEP * (s * r / RINGS[BELT] * self.u);
        (self.at + vec2(c * r * self.u * self.wide, s * r * self.u * FLAT * self.tall) + near, s)
    }
    fn slim(&self) -> bool {
        self.wide < SLIM
    }
    /// O raio do anel `ring` nesta tela.
    fn ring(&self, ring: usize) -> f32 {
        (if self.slim() { SLIM_RINGS } else { RINGS })[ring]
    }
    /// O ângulo de quem é o `i` de `n`, de cima para baixo, num dos lados do anel `ring`.
    fn beside(&self, ring: usize, left: bool, i: usize, n: usize) -> f32 {
        let (mut from, to) = (if self.slim() { SLIM_SPAN } else { SPAN })[ring];
        if self.slim() && ring == SKILLS {
            // O leque se enche de baixo para cima: com poucas, ninguém fica solto no alto.
            from = from.max(to - 0.37 * n.saturating_sub(1) as f32);
        }
        let a = egui::lerp(from..=to, if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 });
        if left { PI - a } else { a }
    }
}

/// Unidade do sistema no zoom 1: 4% do quadro a 8×.
pub(super) fn unit(rect: Rect) -> f32 {
    (rect.height() - 192.0).max(200.0) * 0.04 / ENTER
}

/// Um corpo num anel.
struct Body {
    hit: Hit,
    /// Lugar na lista de origem (habilidade, arma, colega, material).
    i: usize,
    ring: usize,
    at: Pos2,
    depth: f32,
    r: f32,
    /// Quanto já chegou (0–1).
    k: f32,
    /// Por onde veio na chegada, do lugar de agora para trás (vazio = já no lugar).
    path: Vec<Pos2>,
}

/// Desenha o sistema de quem está em `star` e devolve o que está sob o mouse.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, star: Pos2, rect: Rect, plot: Rect, zoom: f32, ptr: Option<Pos2>, dt: f32, reduced: bool) -> Option<Hit> {
    // Fora do `st` durante o desenho: a figura do meio também é dele.
    let mut s = std::mem::take(&mut st.sys);
    let out = body(ui, cx, lib, st, &mut s, star, rect, plot, zoom, ptr, dt, reduced);
    st.sys = s;
    out
}

#[allow(clippy::too_many_arguments)]
fn body(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, s: &mut Sys, star: Pos2, rect: Rect, plot: Rect, zoom: f32, ptr: Option<Pos2>, dt: f32, reduced: bool) -> Option<Hit> {
    let w = weight(zoom);
    let zoom_prev = std::mem::replace(&mut s.zoom_prev, zoom);
    (s.w, s.shift) = (w, Vec2::ZERO);
    let id = s.id.filter(|_| w > 0.001)?;
    let r = lib.resonator(id)?;
    let p = ui.painter_at(rect);
    if s.of != Some(id) {
        (s.of, s.born, s.goal, s.beat) = (Some(id), 0.0, None, None);
    }
    // Um quadro lento atrasa a montagem em vez de pular um pedaço dela.
    s.born = if reduced { Arrival::DONE } else { Arrival::tick(s.born, w, dt.min(0.05)) };
    let arrival = Arrival(s.born);
    if s.born > 0.0 && s.born < Arrival::DONE {
        ui.ctx().request_repaint();
    }
    let col = lib.element(r.element_id).map_or(STAR, |e| element_color(&e.key));
    let detail = cx.store.detail(id);
    let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    let slate = theme::hex_color("#10131C").unwrap_or(CONTROL);

    let compact = theme::compact(ui.ctx());
    // A unidade cresce com o zoom até o kit encostar nas bordas; a da pessoa, só até um pouco depois do
    // pouso.
    let unit = unit(rect);
    let u = unit * zoom.min(NEAR);
    let body_u = unit * zoom.min(LAND * SWELL);
    // Numa tela em pé os anéis se fecham dos lados e se abrem para cima e para baixo.
    let wide = ((rect.width() * 0.5 - 26.0) / (ascent::TRACK * unit * FULL)).clamp(0.2, 1.0);
    // Embaixo da régua de nível vêm o nome, os atributos e o botão do plano: a altura desse bloco.
    let foot = if compact { 214.0 } else { 166.0 };
    let rest = unit * LAND;
    let top = rect.top() + if compact { 98.0 } else { 54.0 };
    // No pouso a régua cabe entre a pessoa e esse bloco, então os anéis só se abrem até onde dá.
    let room = (rect.bottom() - foot - 26.0 - top - cast::OVER * rest) / (rest * ascent::TRACK * FLAT);
    let tall = (1.0 + (1.0 - wide) * 0.6).min(room).max(0.5);
    let under = |u: f32| u * ascent::TRACK * FLAT * tall + 26.0;
    // A cabeça da pessoa e o pé do bloco ficam à mesma distância das bordas livres. Chegando, o sistema
    // desliza do lugar da estrela até lá.
    let mid = pos2(if st.details { plot.center().x } else { rect.center().x }, (top + cast::OVER * rest + rect.bottom() - foot - under(rest)) / 2.0);
    s.shift = (mid - plot.center()) * smooth(w * 1.4);
    let at = star + s.shift;
    let plane = Plane { at, u, wide, tall, lean: st.cast.lean() * smooth((w - 0.6) / 0.4) };
    let ring = |k: usize| ring_k(w, k);
    // Mais perto que o pouso, quem conta são os planetas: o nome, a régua e os atributos dão lugar.
    let calm = 1.0 - smooth((zoom - LAND - 0.8) / 4.0);

    // Véu: o céu inteiro se apaga (sobra um resto das estrelas), e a cor da pessoa fica atrás dela.
    p.rect_filled(rect, 0.0, with_alpha(night, 0.93 * smooth(w * 1.3)));
    // A cena viva, se ela tem uma: a mesma da ficha, que segue de uma tela para a outra sem corte.
    let alpha = egui::lerp(1.0..=LEFT, smooth((zoom - THIN.0) / (THIN.1 - THIN.0)));
    let orbit = plane.ring(CHAIN) * u * vec2(plane.wide, FLAT * plane.tall);
    let stand = cast::Stand { at, u: body_u, orbit, w, alpha };
    let scene = crate::scene::paint(&p, "ceu", id, rect, stand.shot(rect, orbit.y), smooth(w * 3.0));
    radial(&p, at - vec2(0.0, body_u), vec2(9.0, 8.4) * body_u, with_alpha(col, 0.16 * w * (1.0 - scene)));

    // --- Quem está em cada anel, e onde ---
    let empty = std::sync::Arc::new(ResonatorDetail::default());
    let d = detail.as_ref().unwrap_or(&empty);
    let dial = if calm > 0.05 { ascent::dial(ui, cx, d, s, at, ascent::TRACK * u * vec2(wide, FLAT * plane.tall), arrival.dial() * smooth((w - 0.6) / 0.4)) } else { None };
    let need = dial.as_ref().and_then(|x| x.need(d));
    let weapons: Vec<_> = d.recommended_weapons.iter().filter_map(|x| lib.weapon(*x)).take(3).collect();
    let mates: Vec<_> = d.team.iter().flat_map(|t| &t.slots).filter_map(|x| lib.resonator(x.main)).collect();
    let mats: Vec<_> = belt(d).into_iter().take(if plane.slim() { 10 } else { 16 }).collect();
    // Em leque os corpos são um pouco menores, para caberem lado a lado.
    let fit = if plane.slim() { 0.85 } else { 1.0 };
    let mut bodies: Vec<Body> = vec![];
    let mut place = |ring: usize, size: f32, i: usize, n: usize, a: f32, hit: Hit| {
        // A sequência é o anel 1 na ordem de chegada; o 0 é a própria pessoa.
        let kw = ring_k(w, ring + 1);
        let came = arrival.body(ring, i, n);
        if kw <= 0.0 || came <= 0.0 {
            return;
        }
        let full = plane.ring(ring) * (0.6 + 0.4 * kw);
        // Os colegas vêm da estrela de cada um (ou da beira da tela, se ela ficou para trás); os outros
        // saem do centro em espiral. A sequência e os materiais acendem no próprio lugar.
        let home = if let Hit::Mate(x) = hit { handoff::star_at(ui.ctx(), x) } else { None };
        let at = |x: f32| -> (Pos2, f32) {
            let e = ease_out(x);
            let (q, depth) = plane.at(full, a);
            match (ring, home) {
                (TEAM, Some(from)) => {
                    let far = from - at;
                    let from = at + far * (rect.size().length() * 0.6 / far.length().max(1.0)).min(1.0);
                    let bow = (q - from).rot90() * 0.18 * (PI * e).sin();
                    (from.lerp(q, e) + bow, depth)
                }
                (SKILLS | WEAPONS | TEAM, _) => plane.at(full * e, a + a.cos().signum() * 1.9 * (1.0 - e).powi(2)),
                _ => (q, depth),
            }
        };
        let (q, depth) = at(came);
        let path = if came < 1.0 && matches!(ring, SKILLS | WEAPONS | TEAM) { (0..=10).map(|j| at((came - 0.022 * j as f32).max(0.0)).0).collect() } else { vec![] };
        // Quem acende no lugar passa um pouco do tamanho e volta.
        let pop = if came < 1.0 && path.is_empty() { smooth(came * 1.6) * (1.0 + 0.5 * (PI * came).sin()) } else { 0.4 + 0.6 * smooth(came) };
        bodies.push(Body { hit, i, ring, at: q, depth, r: (size * fit * u).min(BIGGEST) * (1.0 + 0.13 * depth) * (0.5 + 0.5 * kw) * pop, k: kw * smooth(came * 1.8), path });
    };
    // A sequência desce pela esquerda e sobe pela direita, passando na frente da pessoa.
    let nodes = d.chain.len();
    let half = nodes.div_ceil(2);
    let node = |i: usize| if i < half { plane.beside(CHAIN, true, i, half) } else { plane.beside(CHAIN, false, nodes - 1 - i, nodes - half) };
    for i in 0..nodes {
        place(CHAIN, 0.30, i, nodes, node(i), Hit::Chain(i));
    }
    let (fight, quiet) = sides(d);
    for (left, list) in [(true, &fight), (false, &quiet)] {
        for (n, i) in list.iter().enumerate() {
            place(SKILLS, 0.42, *i, d.skills.len(), plane.beside(SKILLS, left, n, list.len()), Hit::Skill(*i));
        }
    }
    for (i, x) in weapons.iter().enumerate() {
        place(WEAPONS, 0.46, i, weapons.len(), plane.beside(WEAPONS, true, i, weapons.len()), Hit::Weapon(x.id));
    }
    for (i, x) in mates.iter().enumerate() {
        place(TEAM, 0.56, i, mates.len(), plane.beside(TEAM, false, i, mates.len()), Hit::Mate(x.id));
    }
    // Os materiais, do mais raro ao mais comum, alternando os lados.
    for (i, x) in mats.iter().enumerate() {
        place(BELT, 0.25, i, mats.len(), plane.beside(BELT, i % 2 == 0, i / 2, mats.len().div_ceil(2)), Hit::Item(x.id));
    }
    bodies.sort_by(|a, b| a.depth.total_cmp(&b.depth));

    // --- O que o mouse encontra: de frente para trás; atrás da pessoa, nada ---
    let over = ptr.and_then(|m| {
        let on = |b: &&Body| m.distance(b.at) <= (b.r * 1.15).max(if compact { 16.0 } else { 10.0 });
        let covered = stand.covers(m);
        bodies.iter().rev().filter(|b| b.k > 0.5 && (b.depth >= 0.0 || !covered)).find(on).map(|b| b.hit).or(dial.as_ref().and_then(|x| x.over(m)).map(Hit::Level)).or((covered && w > 0.5).then_some(Hit::Center))
    });

    // Onde fica o bloco do nome, embaixo dos anéis: quem passa por ele se apaga enquanto ele se lê.
    let kn = ring(1) * calm;
    let name_y = (at.y + under(u)).min(rect.bottom() - foot);
    let clear = |b: &Body| {
        let half = vec2((rect.width() * 0.5 - 12.0).min(240.0), foot * 0.5 - 14.0);
        let d = (b.at - pos2(at.x, name_y + half.y)).abs() - half - Vec2::splat(b.r);
        1.0 - kn * smooth(1.0 - (d.x / 34.0).max(d.y / 16.0).clamp(0.0, 1.0))
    };

    let have = |i: usize| ro.sequence(id).is_some_and(|sq| d.chain[i].index <= sq);
    let pick = s.pick;
    // O nome de cada um, embaixo dele; em leque não cabe, e o toque o diz.
    let named = if plane.slim() { 0.0 } else { smooth((u - 28.0) / 6.0) * smooth((zoom / LAND - 0.8) / 0.15) * smooth((s.born - Arrival::DONE * 0.6) / 0.5) };
    // Atrás, a luz é menor.
    let light = |b: &Body| b.k * egui::lerp(0.7..=1.0, (b.depth + 0.8).clamp(0.0, 1.0)) * clear(b);
    let name = |b: &Body| {
        let text = match b.ring {
            SKILLS => short(&d.skills[b.i].kind),
            WEAPONS => loc(&weapons[b.i].name),
            TEAM => loc(&mates[b.i].name),
            _ => return,
        };
        let on = over == Some(b.hit) || (b.ring == SKILLS && pick == Some(Pick::Skill(b.i)));
        canvas::soft_text(&p, b.at + vec2(0.0, b.r + 4.0), text, FontId::proportional(FS_LABEL), if on { STAR } else { TEXT }, light(b) * named, 104.0);
    };
    let paint = |ui: &egui::Ui, b: &Body| {
        let a = light(b);
        let hot = over == Some(b.hit);
        // Chegando, cada um deixa o rastro do caminho que fez.
        tail(&p, &b.path, b.r * 0.55, mix(col, STAR, 0.35), 0.55 * b.k);
        let disc = |fill: Color32, edge: Color32, width: f32| {
            p.circle_filled(b.at, b.r, with_alpha(fill, a));
            p.circle_stroke(b.at, b.r, Stroke::new(if hot { width + 0.8 } else { width }, with_alpha(if hot { STAR } else { edge }, a)));
        };
        let square = |k: f32| Rect::from_center_size(b.at, Vec2::splat(b.r * k));
        match b.ring {
            CHAIN => {
                let (node, lit, open) = (&d.chain[b.i], have(b.i), pick == Some(Pick::Chain(b.i)));
                disc(if lit { mix(night, col, 0.45) } else { night }, if open { STAR } else { with_alpha(col, if lit { 0.95 } else { 0.4 }) }, if open { 1.8 } else { 1.1 });
                glyph(ui, cx.store, node.icon.as_deref(), square(1.4), with_alpha(Color32::WHITE, a * if lit { 1.0 } else { 0.45 }), &node.index.to_string(), false);
                // Em cima do nó: embaixo passam as habilidades.
                if u > 30.0 {
                    canvas::soft_text(&p, b.at - vec2(0.0, b.r + 17.0), &format!("S{}", node.index), FontId::new(FS_LABEL - 1.0, theme::strong()), if lit { STAR } else { TEXT }, a, 60.0);
                }
            }
            SKILLS => {
                let (sk, open) = (&d.skills[b.i], pick == Some(Pick::Skill(b.i)));
                disc(slate, if open { STAR } else { with_alpha(col, 0.85) }, if open { 2.0 } else { 1.2 });
                let mark = initials(&sk.kind);
                glyph(ui, cx.store, sk.icon.as_deref(), square(1.35), with_alpha(mix(STAR, col, 0.25), a), if mark.is_empty() { "✦" } else { &mark }, false);
                if open {
                    p.circle_stroke(b.at, b.r + 5.0, Stroke::new(1.0, with_alpha(STAR, 0.35 * a)));
                }
            }
            WEAPONS => {
                let x = weapons[b.i];
                disc(slate, with_alpha(theme::rarity_gradient(x.rarity).0, 0.8), 1.1);
                glyph(ui, cx.store, x.icon.as_deref(), square(1.7), with_alpha(Color32::WHITE, a), &initials(loc(&x.name)), true);
            }
            TEAM => {
                let m = mates[b.i];
                let mc = lib.element(m.element_id).map_or(STAR, |e| element_color(&e.key));
                disc(night, with_alpha(mc, 0.35), 1.3);
                if let Some(icon) = m.icon.as_deref() {
                    paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), square(2.0), with_alpha(Color32::WHITE, a));
                }
                // O aro cheio é a parte dos guias que põe os dois no mesmo time.
                if let Some(f) = d.team.as_ref().map(|t| cites(t, m.id)).filter(|c| c.1 > 0).map(|c| (c.0 as f32 / c.1 as f32).clamp(0.0, 1.0)) {
                    let n = (40.0 * f).ceil().max(1.0) as usize;
                    let arc: Vec<Pos2> = (0..=n).map(|j| b.at + Vec2::angled(-FRAC_PI_2 + TAU * f * j as f32 / n as f32) * (b.r + 1.0)).collect();
                    p.add(egui::Shape::line(arc, Stroke::new(2.2, with_alpha(if hot { STAR } else { mc }, a))));
                }
            }
            _ => {
                let m = &mats[b.i];
                // Com a régua na mão, fica aceso o que a subida pede, com a quantia.
                let count = need.as_ref().map(|n| n.get(&m.id).copied().unwrap_or(0));
                let a = if count == Some(0) { a * 0.28 } else { a };
                let disc = |fill: Color32, edge: Color32, width: f32| {
                    p.circle_filled(b.at, b.r, with_alpha(fill, a));
                    p.circle_stroke(b.at, b.r, Stroke::new(if hot { width + 0.8 } else { width }, with_alpha(if hot { STAR } else { edge }, a)));
                };
                if let Some(n) = count.filter(|n| *n > 0 && u > 24.0) {
                    let text = if n >= 10_000 { format!("{} mil", fmt_thousands(n as u64 / 1000)) } else { fmt_thousands(n as u64) };
                    canvas::soft_text(&p, b.at + vec2(0.0, b.r + 2.0), &text, FontId::new(FS_LABEL, theme::strong()), STAR, a, 80.0);
                }
                disc(slate, with_alpha(theme::rarity_gradient(m.rarity).0, 0.5), 1.0);
                let mark = cx.store.item(m.id).map(|x| initials(loc(&x.name))).unwrap_or_default();
                glyph(ui, cx.store, m.icon.as_deref(), square(1.7), with_alpha(Color32::WHITE, a), &mark, false);
            }
        }
    };
    // Um anel sem ninguém não se desenha.
    let stocked = [nodes > 0, !d.skills.is_empty(), !weapons.is_empty(), !mates.is_empty(), !mats.is_empty()];
    // Metade de um anel: a de trás é mais fraca, e as duas se encontram sem emenda nos lados.
    let line = |front: bool| {
        for (j, stocked) in stocked.iter().enumerate() {
            let (r, k, open) = (plane.ring(j), ring(j + 1), arrival.orbit(j));
            if k <= 0.0 || open <= 0.0 || !stocked {
                continue;
            }
            // Abrindo, a órbita sai do aro da pessoa, acesa, e se apaga ao chegar no lugar.
            let r = egui::lerp(plane.ring(CHAIN)..=r, open) * (0.6 + 0.4 * k);
            let c = if j == CHAIN { col } else { mix(STAR, col, 1.0 - open) };
            let a = if front { 0.17 } else { 0.08 } + 0.5 * (1.0 - open);
            let pts: Vec<Pos2> = (0..=40).map(|n| plane.at(r, if front { 0.0 } else { PI } + n as f32 / 40.0 * PI).0).collect();
            let stroke = Stroke::new(1.0 + 0.8 * (1.0 - open), with_alpha(c, k * a));
            if !front && scene > 0.5 {
                // A cena já está pintada: a metade de trás não passa por cima da pessoa.
                for run in pts.split(|q| stand.covers(*q)).filter(|run| run.len() > 1) {
                    p.add(egui::Shape::line(run.to_vec(), stroke));
                }
            } else {
                p.add(egui::Shape::line(pts, stroke));
            }
        }
    };
    // A sequência que você tem acende a órbita, do primeiro nó ao último seu.
    let owned = (0..nodes).filter(|i| have(*i)).count();
    let path = || -> Vec<Pos2> {
        let (from, to) = (node(0), node(owned - 1));
        (0..=36).map(|n| plane.at(plane.ring(CHAIN) * (0.6 + 0.4 * ring(1)), egui::lerp(from..=to, n as f32 / 36.0)).0).collect()
    };

    // --- Atrás, a pessoa, na frente ---
    line(false);
    for b in bodies.iter().filter(|b| b.depth < 0.0) {
        paint(ui, b);
    }
    let k0 = ring(0);
    if !cast::stand(ui, &p, cx, lib, st, id, stand, scene) {
        // Sem a figura (desligada no menu, ou a arte ainda chegando): o retrato.
        let r0 = body_u * 1.5 * (0.6 + 0.4 * k0);
        let k0 = k0 * (1.0 - scene);
        let face = detail.as_ref().and_then(|d| d.art.portrait.clone()).filter(|i| cx.store.has_asset(i)).or_else(|| r.icon.clone());
        p.circle_filled(at, r0 + 3.0, with_alpha(night, k0));
        if let Some(icon) = face.as_deref() {
            paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(at, Vec2::splat(r0 * 2.0)), with_alpha(Color32::WHITE, k0));
        }
        p.circle_stroke(at, r0, Stroke::new(1.6, with_alpha(col, 0.9 * k0)));
    }
    line(true);
    if owned > 1 {
        p.add(egui::Shape::line(path(), Stroke::new(2.4, with_alpha(mix(col, STAR, 0.4), 0.85 * ring(1) * smooth((s.born - 0.5) / 0.6)))));
    }
    if let Some(x) = &dial {
        x.draw(ui, &p, s, col, ring(5) * calm, dt);
    }
    for b in bodies.iter().filter(|b| b.depth >= 0.0) {
        paint(ui, b);
    }
    // Os nomes por cima de todo mundo; e o de cada anel, escrito na órbita, logo depois do primeiro dele.
    if named > 0.0 {
        bodies.iter().for_each(name);
        for (j, left, text) in [(SKILLS, true, "Habilidades"), (WEAPONS, true, "Armas"), (TEAM, false, "Time 1"), (BELT, true, "Materiais")] {
            if let Some(b) = bodies.iter().filter(|b| b.ring == j && (b.at.x < at.x) == left).min_by(|a, b| a.at.y.total_cmp(&b.at.y)) {
                orbit_name(&p, plane, plane.ring(j) * (0.6 + 0.4 * ring(j + 1)), plane.beside(j, left, 0, 2), left, b.r + 12.0, text, with_alpha(MUTED, 0.9 * named * b.k));
            }
        }
    }

    // --- Nome e situação, embaixo dos anéis ---
    let y = name_y;
    radial(&p, pos2(at.x, y + 26.0), vec2(230.0, 62.0), with_alpha(night, 0.85 * kn));
    let status = match (detail.is_some(), ro.has(id), ro.sequence(id)) {
        (false, _, _) => "sem ficha desta estrela nesta biblioteca".to_string(),
        (true, true, Some(n)) => format!("você tem · S{n}"),
        (true, true, None) => "você tem".to_string(),
        (true, false, _) => "você não tem".to_string(),
    };
    let status = if detail.is_some() && d.skills.is_empty() && d.chain.is_empty() { format!("{status} · sem kit nesta biblioteca") } else { status };
    let title = p.text(pos2(at.x, y), Align2::CENTER_TOP, loc(&r.name), FontId::new(if compact { 24.0 } else { 32.0 }, theme::display()), with_alpha(STAR, kn));
    let status = p.text(pos2(at.x, title.bottom() + 1.0), Align2::CENTER_TOP, status, FontId::proportional(FS_LABEL), with_alpha(MUTED, kn));
    if let Some(b) = dial.as_ref().and_then(|x| x.sheet(ui, cx, d, pos2(at.x, status.bottom() + 3.0), col, ring(5) * calm)) {
        st.blocked.push(b);
    }

    // Mergulho num planeta: passar de 28× abre o cartão do mais perto do mouse.
    if zoom_prev < CARD_ZOOM && zoom >= CARD_ZOOM && s.pick.is_none() {
        let m = ptr.unwrap_or(at);
        s.pick = bodies.iter().filter(|b| b.ring == SKILLS).min_by(|a, b| a.at.distance(m).total_cmp(&b.at.distance(m))).map(|b| Pick::Skill(b.i));
    }

    let of = |pick: Pick| match pick {
        Pick::Skill(i) => Hit::Skill(i),
        Pick::Chain(i) => Hit::Chain(i),
    };
    // Com o cartão dele aberto, o nome já está lá.
    if let (Some(h), Some(m)) = (over.filter(|h| s.pick.map(of) != Some(*h)), ptr) {
        let (text, c) = match h {
            Hit::Center => (format!("{} · abrir a ficha", loc(&r.name)), col),
            Hit::Level(l) => (format!("Nível {l}"), col),
            Hit::Chain(i) => (format!("S{} · {}{}", d.chain[i].index, d.chain[i].name, if have(i) { " · você tem" } else { "" }), col),
            Hit::Skill(i) => (format!("{} · {}", d.skills[i].kind, d.skills[i].name), col),
            Hit::Weapon(x) => {
                let n = weapons.iter().position(|y| y.id == x).unwrap_or(0);
                let mine = ro.refinement(x).map(|n| format!(" · você tem R{n}")).unwrap_or_default();
                (format!("Arma recomendada nº {} · {}{mine}", n + 1, loc(&weapons[n].name)), theme::rarity_gradient(weapons[n].rarity).0)
            }
            Hit::Mate(x) => {
                let m = mates.iter().find(|m| m.id == x);
                let (with, of) = d.team.as_ref().map_or((0, 0), |t| cites(t, x));
                let guides = if of > 0 { format!(" · em {with} de {of} guias") } else { String::new() };
                (format!("Time 1 · {}{guides}", m.map_or("—", |m| loc(&m.name))), m.and_then(|m| lib.element(m.element_id)).map_or(STAR, |e| element_color(&e.key)))
            }
            Hit::Item(x) => {
                let name = cx.store.item(x).map(|i| loc(&i.name).to_string()).unwrap_or_else(|| format!("Item {x}"));
                let m = mats.iter().find(|m| m.id == x);
                let parts = m.map(|m| [(m.ascension > 0).then(|| format!("ascensão {}", m.ascension)), (m.per_skill > 0).then(|| format!("{} por habilidade até o máximo", m.per_skill))]).into_iter().flatten().flatten();
                (std::iter::once(name).chain(parts).collect::<Vec<_>>().join(" · "), theme::rarity_gradient(m.map_or(1, |m| m.rarity)).0)
            }
        };
        let (q, gap) = bodies.iter().find(|b| b.hit == h).map_or((m, 16.0), |b| (b.at, b.r + 8.0));
        tag(&p, q, gap, text, c, rect);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // --- Cartão do que está aberto ---
    if let Some((pick, b)) = s.pick.filter(|_| ring(2) > 0.3).and_then(|pick| Some((pick, bodies.iter().find(|b| b.hit == of(pick))?))) {
        if let Some(r) = card(ui, cx, d, s, pick, (b.at, b.r), at, rect, col, ring(2)) {
            st.blocked.push(r);
        }
    }
    over
}

/// A cauda de luz de quem chega: larga e acesa junto do corpo, some para trás, com a borda macia.
pub(super) fn tail(p: &egui::Painter, path: &[Pos2], half: f32, col: Color32, a: f32) {
    if path.len() < 2 || a <= 0.0 {
        return;
    }
    let mut m = egui::Mesh::default();
    for (j, q) in path.iter().enumerate() {
        let u = 1.0 - j as f32 / (path.len() - 1) as f32;
        let along = path[(j + 1).min(path.len() - 1)] - path[j.saturating_sub(1)];
        let side = along.normalized().rot90() * half * u;
        for (d, k) in [(-1.0, 0.0), (0.0, u * u), (1.0, 0.0)] {
            m.colored_vertex(*q + side * d, with_alpha(col, a * k));
        }
        if j > 0 {
            let v = 3 * j as u32;
            for k in [0, 1] {
                m.add_triangle(v - 3 + k, v - 2 + k, v + k);
                m.add_triangle(v - 2 + k, v + 1 + k, v + k);
            }
        }
    }
    p.add(m);
}

/// O nome de um anel, letra a letra ao longo da órbita, por fora dela. Lê-se da esquerda para a direita:
/// do lado esquerdo começa em `a`, do direito termina ali (com a folga `gap`, em pt).
#[allow(clippy::too_many_arguments)]
fn orbit_name(p: &egui::Painter, plane: Plane, r: f32, a: f32, left: bool, gap: f32, text: &str, col: Color32) {
    let font = FontId::proportional(FS_LABEL);
    let glyphs: Vec<_> = text.chars().map(|c| p.layout_no_wrap(c.to_string(), font.clone(), col)).collect();
    let track = 1.5;
    let long: f32 = glyphs.iter().map(|g| g.size().x + track).sum();
    // Quanto se anda na órbita, em ângulo, para andar `px` na tela. A elipse não tem passo igual.
    let walk = |a: f32, px: f32| (0..8).fold(a, |a, _| a + px / 8.0 / ((plane.at(r, a + 0.01).0 - plane.at(r, a - 0.01).0).length() / 0.02).max(1.0));
    let mut a = if left { walk(a, gap) } else { walk(a, -(gap + long)) };
    for g in glyphs {
        let (next, half) = (walk(a, g.size().x + track), walk(a, g.size().x / 2.0));
        let (q, dir) = (plane.at(r, half).0, (plane.at(r, half + 0.01).0 - plane.at(r, half - 0.01).0).normalized());
        // Para fora da órbita é para cima, na metade de trás.
        let mid = q + vec2(dir.y, -dir.x) * (font.size * 0.5 + 3.0);
        let corner = mid - dir * g.size().x / 2.0 - vec2(-dir.y, dir.x) * g.size().y / 2.0;
        p.add(egui::epaint::TextShape::new(corner, g, col).with_angle(dir.angle()));
        a = next;
    }
}

/// Em quantos guias com time o colega aparece, e de quantos.
fn cites(t: &tethys_sync::model::TeamRec, id: u32) -> (u32, u32) {
    (t.presence.iter().find(|x| x.0 == id).map_or(0, |x| x.1), t.guides)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(wide: f32) -> Plane {
        Plane { at: pos2(700.0, 480.0), u: 42.0, wide, tall: 1.0 + (1.0 - wide) * 0.6, lean: Vec2::ZERO }
    }

    #[test]
    fn os_aneis_passam_atras_e_na_frente_sem_se_tocar() {
        let p = plane(1.0);
        for (a, b) in RINGS.iter().zip(&RINGS[1..]) {
            for n in 0..48 {
                let x = n as f32 / 48.0 * TAU;
                assert!(p.at(*a, x).0.distance(p.at.lerp(p.at(*b, x).0, 1.0)) > 0.3 * p.u);
            }
        }
        assert!(p.at(8.0, FRAC_PI_2).1 > 0.99 && p.at(8.0, FRAC_PI_2).0.y > p.at.y, "embaixo é a frente");
        assert!(p.at(8.0, -FRAC_PI_2).1 < -0.99 && p.at(8.0, -FRAC_PI_2).0.y < p.at.y);
        // Em pé, o anel de fora cabe na largura e fica mais redondo.
        let (n, w) = (plane(0.35), plane(1.0));
        assert!(n.at(13.3, 0.0).0.x < w.at(13.3, 0.0).0.x && n.at(13.3, 1.5).0.y > w.at(13.3, 1.5).0.y);
    }

    #[test]
    fn cada_corpo_tem_o_seu_lugar_ao_lado_da_pessoa() {
        let p = plane(1.0);
        // O caso mais cheio da biblioteca: 6 nós, 5 habilidades de cada lado, 3 armas, 2 colegas.
        let mut all: Vec<(Pos2, f32)> = vec![];
        let mut put = |ring: usize, left: bool, n: usize, r: f32| all.extend((0..n).map(|i| (p.at(p.ring(ring), p.beside(ring, left, i, n)).0, r * p.u)));
        for left in [true, false] {
            put(CHAIN, left, 3, 0.30);
            put(SKILLS, left, 5, 0.42);
            put(BELT, left, 8, 0.25);
        }
        put(WEAPONS, true, 3, 0.46);
        put(TEAM, false, 2, 0.56);
        for (i, (a, ra)) in all.iter().enumerate() {
            assert!((a.x - p.at.x).abs() - ra > 3.4 * p.u, "{i}: em cima da pessoa, em {a:?}");
            for (b, rb) in &all[i + 1..] {
                assert!(a.distance(*b) > ra + rb + 4.0, "{a:?} e {b:?} se tocam");
            }
        }
        // De cima para baixo, nos dois lados.
        assert!(p.beside(SKILLS, false, 0, 5).sin() < p.beside(SKILLS, false, 4, 5).sin() && p.beside(SKILLS, true, 0, 5).sin() < p.beside(SKILLS, true, 4, 5).sin());
    }

    #[test]
    fn numa_tela_em_pe_tudo_cabe_em_leque_na_frente_da_pessoa() {
        // As medidas de um celular de 390×844 no pouso.
        let p = Plane { at: pos2(195.0, 450.0), u: 38.0, wide: 0.33, tall: 0.79, lean: Vec2::ZERO };
        let mut all: Vec<(Pos2, f32)> = vec![];
        let mut put = |ring: usize, left: bool, n: usize, r: f32| {
            all.extend((0..n).map(|i| p.at(p.ring(ring), p.beside(ring, left, i, n))).map(|(q, depth)| (q, r * 0.85 * p.u * (1.0 + 0.13 * depth))));
        };
        for left in [true, false] {
            put(CHAIN, left, 3, 0.30);
            put(SKILLS, left, 5, 0.42);
            put(BELT, left, 5, 0.25);
        }
        put(WEAPONS, true, 3, 0.46);
        put(TEAM, false, 2, 0.56);
        for (i, (a, ra)) in all.iter().enumerate() {
            assert!(a.x - ra > 6.0 && a.x + ra < 384.0 && a.y > p.at.y - 20.0, "{a:?} fora do leque");
            for (b, rb) in &all[i + 1..] {
                assert!(a.distance(*b) > ra + rb, "{a:?} e {b:?} se tocam: {} < {}", a.distance(*b), ra + rb);
            }
        }
    }

    #[test]
    fn com_o_mouse_a_frente_anda_mais_que_o_fundo() {
        let (still, moved) = (plane(1.0), Plane { lean: vec2(1.0, 0.0), ..plane(1.0) });
        let walk = |a: f32| moved.at(13.3, a).0.x - still.at(13.3, a).0.x;
        assert!(walk(FRAC_PI_2) < -10.0 && walk(-FRAC_PI_2) > 10.0 && walk(0.0).abs() < 0.01);
    }
}
