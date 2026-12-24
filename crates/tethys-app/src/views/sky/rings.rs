//! A terceira altura do Céu: a pessoa no meio, de corpo inteiro, e a vida dela em volta, em anéis
//! deitados que passam por trás e pela frente dela.
//!
//! De dentro para fora: sequência (S1–S6, sempre à frente), habilidades, armas recomendadas, Time 1 e
//! materiais. As regras (o que cada anel tem, zoom, teclas e cartão) estão em `system`; aqui fica o
//! desenho e o que o mouse encontra.

use super::system::{belt, card, glyph, initials, ring_k, tag, weight, Hit, Pick, Sys, CARD_ZOOM, ENTER, FULL};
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
/// Quem gira passa mais tempo na frente, onde se lê, do que atrás da pessoa.
const LEAN: f32 = 0.45;
/// Giro de cada anel que gira (rad/s): vizinhos em sentidos contrários.
const SPIN: [f32; 5] = [0.0, 0.05, -0.036, 0.026, -0.018];
/// Onde para o planeta aberto: na frente, de um lado ou do outro (o cartão abre desse lado).
const FRONT: [f32; 2] = [0.61, PI - 0.61];
/// Zoom em que a figura começa a dar lugar aos planetas, e quanto dela sobra no fim.
const THIN: (f32, f32) = (16.0, 28.0);
const LEFT: f32 = 0.35;

/// O plano dos anéis: centro, unidade e o quanto ele se estreita numa tela em pé.
#[derive(Clone, Copy)]
struct Plane {
    at: Pos2,
    u: f32,
    wide: f32,
    tall: f32,
}

impl Plane {
    /// O lugar no anel de raio `r` (unidades), e a profundidade: 1 = bem na frente, -1 = bem atrás.
    fn at(&self, r: f32, a: f32) -> (Pos2, f32) {
        let (s, c) = a.sin_cos();
        (self.at + vec2(c * r * self.u * self.wide, s * r * self.u * FLAT * self.tall), s)
    }
}

/// Ângulo na tela de quem está em `a` no anel (ver [`LEAN`]), e o caminho de volta.
fn lean(a: f32) -> f32 {
    a + LEAN * a.cos()
}
fn unlean(to: f32) -> f32 {
    (0..24).fold(to, |a, _| to - LEAN * a.cos())
}

/// Volta mais curta de `a` até `b`.
fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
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
}

/// Desenha o sistema de quem está em `star` e devolve o que está sob o mouse.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, star: Pos2, rect: Rect, plot: Rect, zoom: f32, ptr: Option<Pos2>, dt: f32, reduced: bool) -> Option<Hit> {
    // Fora do `st` durante o desenho: a figura do meio também é dele.
    let mut s = std::mem::take(&mut st.sys);
    let out = body(ui, cx, lib, st, &mut s, star, rect, plot, zoom, ptr, dt, reduced);
    st.sys = s;
    out
}

#[allow(clippy::too_many_arguments)]
fn body(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, s: &mut Sys, star: Pos2, rect: Rect, plot: Rect, zoom: f32, ptr: Option<Pos2>, dt: f32, reduced: bool) -> Option<Hit> {
    let w = weight(zoom);
    let zoom_prev = std::mem::replace(&mut s.zoom_prev, zoom);
    (s.w, s.shift) = (w, Vec2::ZERO);
    let id = s.id.filter(|_| w > 0.001)?;
    let r = lib.resonator(id)?;
    let p = ui.painter_at(rect);
    let t = ui.input(|i| i.time) as f32;
    let col = lib.element(r.element_id).map_or(STAR, |e| element_color(&e.key));
    let detail = cx.store.detail(id);
    let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
    let night = theme::hex_color("#05070E").unwrap_or(BASE);
    let slate = theme::hex_color("#10131C").unwrap_or(CONTROL);

    // O sistema fica no meio da tela, e não no meio do quadro das estrelas (que cede um lado à figura):
    // chegando, os dois deslizam juntos do lugar da estrela até lá.
    let mid = pos2(if st.details { plot.center().x } else { rect.center().x }, (plot.top() + rect.bottom() - if theme::compact(ui.ctx()) { 130.0 } else { 64.0 }) / 2.0);
    s.shift = (mid - plot.center()) * smooth(w * 1.4);
    let at = star + s.shift;
    // Unidade do sistema: cresce com o zoom (é zoom de verdade), 4% do quadro a 8×.
    let unit = (rect.height() - 192.0).max(200.0) * 0.04 / ENTER;
    let u = unit * zoom;
    // Numa tela em pé os anéis se fecham dos lados e se abrem para cima e para baixo.
    let wide = ((rect.width() * 0.5 - 16.0) / (RINGS[BELT] * unit * FULL)).clamp(0.2, 1.0);
    let plane = Plane { at, u, wide, tall: 1.0 + (1.0 - wide) * 0.6 };
    let ring = |k: usize| ring_k(w, k);

    // Véu: o céu em volta escurece, e a cor da pessoa fica atrás dela.
    radial(&p, at, vec2(17.0, 12.0) * u, with_alpha(night, 0.96 * w));
    radial(&p, at, vec2(11.0, 8.0) * u, with_alpha(night, 0.8 * w));
    radial(&p, at - vec2(0.0, u), vec2(5.6, 7.4) * u, with_alpha(col, 0.15 * w));

    // --- Quem está em cada anel, e onde ---
    let empty = std::sync::Arc::new(ResonatorDetail::default());
    let d = detail.as_ref().unwrap_or(&empty);
    let weapons: Vec<_> = d.recommended_weapons.iter().filter_map(|x| lib.weapon(*x)).take(3).collect();
    let mates: Vec<_> = d.team.iter().flat_map(|t| &t.slots).filter_map(|x| lib.resonator(x.main)).collect();
    let mats: Vec<_> = belt(d).into_iter().take(if wide < 0.7 { 11 } else { 16 }).collect();
    // O planeta aberto vem para a frente e espera ali.
    if let Some(Pick::Skill(j)) = s.pick.filter(|_| !d.skills.is_empty()) {
        let here = (j as f32 + 0.5) / d.skills.len() as f32 * TAU + s.spin[SKILLS];
        let go = FRONT.iter().map(|f| turn(here, unlean(*f))).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
        s.spin[SKILLS] += go * if reduced { 1.0 } else { 1.0 - (-dt * 5.0).exp() };
        if go.abs() > 0.002 {
            ui.ctx().request_repaint();
        }
    }
    let mut bodies: Vec<Body> = vec![];
    let mut place = |ring: usize, size: f32, i: usize, a: f32, hit: Hit| {
        // A sequência é o anel 1 na ordem de chegada; o 0 é a própria pessoa.
        let k = ring_k(w, ring + 1);
        let (q, depth) = plane.at(RINGS[ring] * (0.6 + 0.4 * k), a);
        if k > 0.0 {
            bodies.push(Body { hit, i, ring, at: q, depth, r: size * u * (1.0 + 0.13 * depth) * (0.5 + 0.5 * k), k });
        }
    };
    let around = |ring: usize, i: usize, n: usize| lean((i as f32 + 0.5) / n.max(1) as f32 * TAU + s.spin[ring]);
    let nodes = d.chain.len();
    for i in 0..nodes {
        let x = if nodes > 1 { i as f32 / (nodes - 1) as f32 } else { 0.5 };
        place(CHAIN, 0.30, i, egui::lerp(PI * 0.89..=PI * 0.11, x), Hit::Chain(i));
    }
    for i in 0..d.skills.len() {
        place(SKILLS, 0.45, i, around(SKILLS, i, d.skills.len()), Hit::Skill(i));
    }
    for (i, x) in weapons.iter().enumerate() {
        place(WEAPONS, if i == 0 { 0.46 } else { 0.38 }, i, around(WEAPONS, i, weapons.len()), Hit::Weapon(x.id));
    }
    for (i, x) in mates.iter().enumerate() {
        place(TEAM, 0.50, i, around(TEAM, i, mates.len()), Hit::Mate(x.id));
    }
    for (i, x) in mats.iter().enumerate() {
        place(BELT, 0.25, i, around(BELT, i, mats.len()), Hit::Item(x.id));
    }
    bodies.sort_by(|a, b| a.depth.total_cmp(&b.depth));

    // --- O que o mouse encontra: de frente para trás; atrás da pessoa, nada ---
    let alpha = egui::lerp(1.0..=LEFT, smooth((zoom - THIN.0) / (THIN.1 - THIN.0)));
    let stand = cast::Stand { at, u, w, alpha: alpha * (w / 0.25).min(1.0) };
    let over = ptr.and_then(|m| {
        let on = |b: &&Body| m.distance(b.at) <= (b.r * 1.15).max(if theme::compact(ui.ctx()) { 16.0 } else { 10.0 });
        let covered = stand.covers(m);
        bodies.iter().rev().filter(|b| b.k > 0.5 && (b.depth >= 0.0 || !covered)).find(on).map(|b| b.hit).or((covered && w > 0.5).then_some(Hit::Center))
    });

    // Onde fica o nome, embaixo dos anéis: quem passa por ele quase se apaga (o nome se lê sempre).
    let kn = ring(1);
    let compact = theme::compact(ui.ctx());
    let name_y = (at.y + u * (RINGS[BELT] * FLAT * plane.tall + 0.75)).min(rect.bottom() - if compact { 186.0 } else { 122.0 });
    let name_half = 0.5 * p.layout_no_wrap(loc(&r.name).to_owned(), FontId::new(if compact { 24.0 } else { 32.0 }, theme::display()), STAR).size().x;
    let clear = |b: &Body| {
        let d = b.at - pos2(at.x, name_y + 26.0);
        let out = ((d.x.abs() - name_half - b.r) / 34.0).max((d.y.abs() - 28.0 - b.r) / 20.0);
        1.0 - 0.86 * kn * smooth(1.0 - out.clamp(0.0, 1.0))
    };

    let have = |i: usize| ro.sequence(id).is_some_and(|sq| d.chain[i].index <= sq);
    let paint = |ui: &egui::Ui, b: &Body| {
        // Atrás, a luz é menor.
        let a = b.k * egui::lerp(0.42..=1.0, (b.depth * 0.8 + 0.8).clamp(0.0, 1.0)) * clear(b);
        let hot = over == Some(b.hit);
        let disc = |fill: Color32, edge: Color32, width: f32| {
            p.circle_filled(b.at, b.r, with_alpha(fill, a));
            p.circle_stroke(b.at, b.r, Stroke::new(if hot { width + 0.8 } else { width }, with_alpha(if hot { STAR } else { edge }, a)));
        };
        let square = |k: f32| Rect::from_center_size(b.at, Vec2::splat(b.r * k));
        match b.ring {
            CHAIN => {
                let (node, lit, open) = (&d.chain[b.i], have(b.i), s.pick == Some(Pick::Chain(b.i)));
                disc(if lit { mix(night, col, 0.45) } else { night }, if open { STAR } else { with_alpha(col, if lit { 0.95 } else { 0.4 }) }, if open { 1.8 } else { 1.1 });
                glyph(ui, cx.store, node.icon.as_deref(), square(1.4), with_alpha(Color32::WHITE, a * if lit { 1.0 } else { 0.45 }), &node.index.to_string(), false);
                if u > 30.0 {
                    p.text(b.at + vec2(0.0, b.r + 3.0), Align2::CENTER_TOP, format!("S{}", node.index), FontId::proportional(FS_LABEL - 1.0), with_alpha(if lit { STAR } else { MUTED }, a));
                }
            }
            SKILLS => {
                let (sk, open) = (&d.skills[b.i], s.pick == Some(Pick::Skill(b.i)));
                radial(&p, b.at, Vec2::splat(b.r * 2.4), with_alpha(col, 0.16 * a));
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
                disc(slate, with_alpha(theme::rarity_gradient(m.rarity).0, 0.5), 1.0);
                let mark = cx.store.item(m.id).map(|x| initials(loc(&x.name))).unwrap_or_default();
                glyph(ui, cx.store, m.icon.as_deref(), square(1.7), with_alpha(Color32::WHITE, a), &mark, false);
            }
        }
    };
    // Metade de um anel: a de trás é mais fraca, e as duas se encontram sem emenda nos lados.
    let line = |front: bool| {
        for (j, r) in RINGS.iter().enumerate() {
            let k = ring(j + 1);
            if k <= 0.0 || !bodies.iter().any(|b| b.ring == j) {
                continue;
            }
            let c = if j == CHAIN { col } else { STAR };
            let pts: Vec<Pos2> = (0..=40).map(|n| plane.at(r * (0.6 + 0.4 * k), if front { 0.0 } else { PI } + n as f32 / 40.0 * PI).0).collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.0, with_alpha(c, k * if front { 0.17 } else { 0.08 }))));
        }
    };

    // --- Atrás, a pessoa, na frente ---
    line(false);
    for b in bodies.iter().filter(|b| b.depth < 0.0) {
        paint(ui, b);
    }
    let k0 = ring(0);
    if !cast::figure_now(&p, st, rect, Some(stand), t) {
        // Sem a figura (os detalhes abertos no lugar dela, ou a arte ainda chegando): o retrato.
        let r0 = u * 1.5 * (0.6 + 0.4 * k0);
        let face = detail.as_ref().and_then(|d| d.art.portrait.clone()).filter(|i| cx.store.has_asset(i)).or_else(|| r.icon.clone());
        p.circle_filled(at, r0 + 3.0, with_alpha(night, k0));
        if let Some(icon) = face.as_deref() {
            paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(at, Vec2::splat(r0 * 2.0)), with_alpha(Color32::WHITE, k0));
        }
        p.circle_stroke(at, r0, Stroke::new(1.6, with_alpha(col, 0.9 * k0)));
    }
    line(true);
    for b in bodies.iter().filter(|b| b.depth >= 0.0) {
        paint(ui, b);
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
    p.text(pos2(at.x, title.bottom() + 1.0), Align2::CENTER_TOP, status, FontId::proportional(FS_LABEL), with_alpha(MUTED, kn));

    // --- O giro: para com o mouse em cima de algo (dá para clicar) e com um cartão aberto ---
    if !reduced && s.pick.is_none() && over.is_none_or(|h| h == Hit::Center) {
        for (a, v) in s.spin.iter_mut().zip(SPIN) {
            *a = (*a + v * dt) % TAU;
        }
        crate::motion::ambient(ui.ctx(), 33);
    }

    // Mergulho num planeta: passar de 28× abre o cartão do mais perto do mouse.
    if zoom_prev < CARD_ZOOM && zoom >= CARD_ZOOM && s.pick.is_none() {
        let m = ptr.unwrap_or(at);
        s.pick = bodies.iter().filter(|b| b.ring == SKILLS).min_by(|a, b| a.at.distance(m).total_cmp(&b.at.distance(m))).map(|b| Pick::Skill(b.i));
    }

    if let (Some(h), Some(m)) = (over, ptr) {
        let (text, c) = match h {
            Hit::Center => (format!("{} · abrir a ficha", loc(&r.name)), col),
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
    let of = |pick: Pick| match pick {
        Pick::Skill(i) => Hit::Skill(i),
        Pick::Chain(i) => Hit::Chain(i),
    };
    if let Some((pick, b)) = s.pick.filter(|_| ring(2) > 0.3).and_then(|pick| Some((pick, bodies.iter().find(|b| b.hit == of(pick))?))) {
        if let Some(r) = card(ui, cx, d, s, pick, b.at, at, rect, col, ring(2)) {
            st.blocked.push(r);
        }
    }
    over
}

/// Em quantos guias com time o colega aparece, e de quantos.
fn cites(t: &tethys_sync::model::TeamRec, id: u32) -> (u32, u32) {
    (t.presence.iter().find(|x| x.0 == id).map_or(0, |x| x.1), t.guides)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(wide: f32) -> Plane {
        Plane { at: pos2(700.0, 480.0), u: 42.0, wide, tall: 1.0 + (1.0 - wide) * 0.6 }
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
    fn a_frente_dura_mais_que_as_costas() {
        let front = (0..360).filter(|n| lean((*n as f32).to_radians()).sin() > 0.0).count();
        assert!(front > 200, "de 360 lugares, {front} estão à frente");
        for a in [-3.0f32, -1.0, 0.2, 0.61, 1.5, 2.53] {
            assert!((lean(unlean(a)) - a).abs() < 1e-3);
        }
    }

    #[test]
    fn a_volta_mais_curta() {
        assert!((turn(0.1, TAU - 0.1) + 0.2).abs() < 1e-4);
        assert!((turn(TAU - 0.1, 0.1) - 0.2).abs() < 1e-4);
        assert!((turn(1.0, 2.0) - 1.0).abs() < 1e-6);
    }
}
