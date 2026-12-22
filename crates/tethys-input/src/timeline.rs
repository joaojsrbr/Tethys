//! A linha do tempo, nos dois estilos:
//! - **Trilho**: uma linha fina com o "agora" na direita; cada comando é um nó redondo (como os
//!   botões de habilidade do HUD do jogo) com o ícone da habilidade de quem estava em campo, na
//!   posição do tempo em que foi apertado ou, apertando rápido, encostado no seguinte: nenhum
//!   cobre o outro. Da troca em diante o trilho fica na cor do elemento de quem entrou. Segurar
//!   estica o nó numa cápsula do tamanho do tempo segurado.
//! - **Lista**: o mesmo trilho em pé, a mais nova em cima, cada linha com o nome da ação, o tempo
//!   desde a anterior e a tecla.
//!
//! Embaixo do trilho, o tempo entre um comando e o próximo. Com o mouse em cima de um nó, um balão
//! conta os tempos dele.
//!
//! Sem time escolhido, o nó mostra a tecla no lugar do ícone e o trilho fica neutro. Com
//! time, até a primeira troca vale a vaga 1 ([`Live::assume`]).

use crate::draw::{alpha, badge, cap_size, cap_width, circle_mesh, ease_out, mix, paint_cap, paint_icon, radial, smoothstep, strong, Look, BASE, LINE, MUTED, STAR, TEXT};
use crate::input::{def, Device, Live, Mark, HOLD_MS, TRAIL_LIFE};
use crate::team::Team;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use tethys_sync::overlay::Cmd;

/// Pontos por segundo no trilho: a largura dele diz quantos segundos aparecem.
pub const PX_PER_S: f32 = 84.0;
const RAIL_PAD_L: f32 = 28.0;
/// À direita do "agora": meio nó, para o que acabou de ser apertado não ser cortado.
pub const RAIL_PAD_R: f32 = 24.0;
pub const RAIL_H: f32 = 82.0;
/// Altura do trilho dentro da área.
const RAIL_Y: f32 = 30.0;
/// A faixa dos tempos entre comandos, abaixo do trilho.
const GAP_Y: f32 = 36.0;
const NODE_R: f32 = 17.0;
const PORTRAIT_R: f32 = 21.0;
/// O menor espaço entre dois nós: o tempo entre eles sempre cabe embaixo.
const NODE_GAP: f32 = 7.0;

pub const LIST_W: f32 = 326.0;
pub const ROW_H: f32 = 36.0;
/// O centro dos nós da lista, a partir da esquerda.
const LIST_X: f32 = 22.0;

pub const CAPTION_H: f32 = 22.0;

/// Toques do mesmo comando mais perto que isso (ms) viram um só nó, com "×n".
const CLUSTER_MS: i64 = 450;
/// Segurar vira cápsula a partir disso (ms).
const CAPSULE_MS: i64 = 220;
const ENTER_MS: f32 = 170.0;
const PULSE_MS: f32 = 480.0;

pub fn rail_size(secs: f32) -> Vec2 {
    vec2(RAIL_PAD_L + secs * PX_PER_S + RAIL_PAD_R, RAIL_H)
}

/// Quantos segundos cabem num trilho dessa largura.
pub fn rail_secs(width: f32) -> f32 {
    (width - RAIL_PAD_L - RAIL_PAD_R) / PX_PER_S
}

/// Linhas da lista por segundo mostrado.
const ROWS_PER_S: f32 = 1.0;

pub fn list_size(secs: f32) -> Vec2 {
    vec2(LIST_W, secs * ROWS_PER_S * ROW_H)
}

/// Quantos segundos cabem numa lista dessa altura.
pub fn list_secs(height: f32) -> f32 {
    height / (ROWS_PER_S * ROW_H)
}

// ---------------------------------------------------------------------------
// O que entra
// ---------------------------------------------------------------------------

/// Toques seguidos do mesmo comando, juntos.
struct Chip<'a> {
    first: &'a Mark,
    last: &'a Mark,
    /// Fim do último toque (ou agora, se ainda apertado).
    end: i64,
    /// O toque mais longo (ms).
    longest: i64,
    n: u32,
    held: bool,
}

impl Chip<'_> {
    /// Um toque só, segurado: vira cápsula.
    fn capsule(&self) -> bool {
        self.n == 1 && self.longest >= CAPSULE_MS
    }
}

enum Item<'a> {
    /// Começo, quem ficou em campo e a última troca (várias coladas viram uma).
    Switch(i64, u8, i64),
    Press(Chip<'a>),
}

impl Item<'_> {
    fn radius(&self) -> f32 {
        match self {
            Item::Switch(..) => PORTRAIT_R,
            Item::Press(_) => NODE_R,
        }
    }
    /// Quem estava em campo (na troca, quem entrou).
    fn slot(&self) -> Option<u8> {
        match self {
            Item::Switch(_, s, _) => Some(*s),
            Item::Press(c) => c.first.slot,
        }
    }
    fn t0(&self) -> i64 {
        match self {
            Item::Switch(t, ..) => *t,
            Item::Press(c) => c.first.t0,
        }
    }
    fn end(&self) -> i64 {
        match self {
            Item::Switch(_, _, end) => *end,
            Item::Press(c) => c.end,
        }
    }
}

/// Tudo o que cabe na janela de tempo, do mais velho ao mais novo. `only`: só o aparelho escolhido
/// na aba, ou (`None`, automático) teclado e controle juntos.
fn items(l: &Live, only: Option<Device>, from: i64, now: i64) -> Vec<Item<'_>> {
    let mut chips: Vec<Chip> = Vec::new();
    for m in l.marks.iter().filter(|m| only.is_none_or(|d| d == m.device) && m.t1.unwrap_or(now) >= from) {
        // Congelada, a linha para no meio: o que soltou depois ainda conta como apertado.
        let end = m.t1.unwrap_or(now).min(now);
        match chips.last_mut() {
            // Só junta toques curtos: um segurado fica sozinho (a cápsula conta o tempo dele).
            Some(c) if c.first.cap == m.cap && c.first.slot == m.slot && !c.held && c.longest < CAPSULE_MS && m.t0 - c.end < CLUSTER_MS => {
                c.end = end;
                c.last = m;
                c.n += 1;
                c.longest = c.longest.max(end - m.t0);
                c.held = m.t1.is_none();
            }
            _ => chips.push(Chip { first: m, last: m, end, longest: end - m.t0, n: 1, held: m.t1.is_none() }),
        }
    }
    let mut out: Vec<Item> = chips.into_iter().map(Item::Press).collect();
    out.extend(l.switches.iter().filter(|s| s.0 <= now).map(|s| Item::Switch(s.0, s.1, s.0)));
    out.sort_by_key(Item::t0);
    // Trocas coladas, sem nenhum comando no meio, são uma só: a de quem ficou.
    out.dedup_by(|it, last| match (it, last) {
        (Item::Switch(t, slot, _), Item::Switch(_, kept, end)) if *t - *end < CLUSTER_MS => {
            (*kept, *end) = (*slot, *t);
            true
        }
        _ => false,
    });
    out.retain(|i| i.end() >= from);
    out
}

/// A cor do trilho com essa pessoa em campo, e a força dela (sem saber quem é, apagado).
fn track(look: &Look, team: &Team, who: Option<u8>) -> (Color32, f32) {
    match who {
        Some(_) => (look.color(team, who), 0.9),
        None => (MUTED, 0.35),
    }
}

// ---------------------------------------------------------------------------
// Peças
// ---------------------------------------------------------------------------

/// Faixa escura e suave atrás do que se lê (sem caixa nem borda): some nas pontas.
pub(crate) fn vignette(p: &Painter, r: Rect, strength: f32, fade_x: (f32, f32), fade_y: f32) {
    // Cada beirada em passos: com um só, a emenda dos triângulos aparecia nos cantos.
    const N: usize = 7;
    let axis = |lo: f32, hi: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        let k = |i: usize| i as f32 / N as f32;
        (0..=N).map(|i| (lo + a * k(i), smoothstep(0.0, 1.0, k(i)))).chain((0..=N).map(|i| (hi - b * (1.0 - k(i)), smoothstep(0.0, 1.0, 1.0 - k(i))))).collect()
    };
    let (xs, ys) = (axis(r.left(), r.right(), fade_x.0, fade_x.1), axis(r.top(), r.bottom(), fade_y, fade_y));
    let mut mesh = egui::Mesh::default();
    for (y, ky) in &ys {
        for (x, kx) in &xs {
            mesh.colored_vertex(pos2(*x, *y), alpha(BASE, strength * kx * ky));
        }
    }
    let w = xs.len() as u32;
    for j in 0..ys.len() as u32 - 1 {
        for i in 0..w - 1 {
            let a = j * w + i;
            mesh.add_triangle(a, a + 1, a + w);
            mesh.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    p.add(mesh);
}

/// O que vai dentro do nó: o ícone da habilidade de quem está em campo ou o da ação (eco, esquiva,
/// pulo). Sem nenhum dos dois, a própria tecla.
#[derive(Clone, Copy)]
pub(crate) enum Face<'a> {
    Skill(&'a TextureHandle),
    Action(&'static str),
    Cap(&'a str),
}

impl<'a> Face<'a> {
    fn of(m: &'a Mark, team: &'a Team) -> Face<'a> {
        match (team.icon(m.slot, m.skill), m.icon) {
            (Some(t), _) => Face::Skill(t),
            (None, Some(i)) => Face::Action(i),
            _ => Face::Cap(m.cap),
        }
    }
}

/// Tempo entre um comando e o próximo ("0,32 s").
fn gap_text(ms: i64) -> String {
    let s = ms as f32 / 1_000.0;
    if ms < 1_000 { format!("{s:.2} s") } else { format!("{s:.1} s") }.replace('.', ",")
}

/// Nó de comando: círculo com volume na cor de quem estava em campo, anel fino e, dentro, o
/// ícone (ou a tecla; o clique vira o mouse desenhado).
pub(crate) fn node(p: &Painter, c: Pos2, r: f32, color: Color32, face: Face, a: f32) {
    // Contorno escuro por fora: o nó se destaca do trilho e de qualquer cenário.
    p.circle_filled(c, r + 2.0, alpha(BASE, 0.55 * a));
    radial(p, c, r, alpha(mix(BASE, color, 0.58), 0.98 * a), alpha(mix(BASE, color, 0.2), 0.98 * a));
    p.circle_stroke(c, r - 0.75, Stroke::new(1.5, alpha(mix(color, STAR, 0.25), 0.95 * a)));
    match face {
        Face::Skill(t) => {
            let ir = Rect::from_center_size(c, Vec2::splat(r * 1.4));
            p.image(t.id(), ir, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), alpha(Color32::WHITE, a));
        }
        Face::Action(i) => paint_icon(p, c, i, r * 1.05, alpha(STAR, a)),
        Face::Cap(cap) => paint_cap(p, c, cap, cap_size(p, cap, r * 0.86, r * 1.55), alpha(STAR, a), alpha(mix(color, STAR, 0.55), a)),
    }
}

/// Retrato de quem entrou, com o anel do elemento.
pub(crate) fn portrait(p: &Painter, c: Pos2, r: f32, slot: u8, team: &Team, look: &Look, a: f32) {
    let color = look.color(team, Some(slot));
    p.circle_filled(c, r + 3.0, alpha(BASE, 0.55 * a));
    p.circle_filled(c, r, alpha(mix(BASE, color, 0.3), a));
    match team.slot(Some(slot)).and_then(|s| s.avatar.as_ref()) {
        Some(tex) => {
            let mut mesh = egui::Mesh::with_texture(tex.id());
            circle_mesh(&mut mesh, Rect::from_center_size(c, Vec2::splat(2.0 * r - 3.0)), alpha(Color32::WHITE, a));
            p.add(mesh);
        }
        None => {
            let g = p.layout_no_wrap(format!("{}", slot + 1), FontId::new(r * 0.85, strong()), Color32::PLACEHOLDER);
            p.galley(c - g.size() / 2.0, g, alpha(STAR, a));
        }
    }
    p.circle_stroke(c, r - 0.5, Stroke::new(2.0, alpha(color, a)));
}

/// Anel que sai do nó novo e some (o instante do toque).
fn pulse(p: &Painter, c: Pos2, r: f32, color: Color32, age: i64, a: f32) {
    let k = age as f32 / PULSE_MS;
    if (0.0..1.0).contains(&k) {
        let e = ease_out(k);
        p.circle_stroke(c, r + 2.0 + 12.0 * e, Stroke::new(1.5, alpha(mix(color, STAR, 0.3), (1.0 - e) * 0.7 * a)));
    }
}

fn empty_hint(p: &Painter, at: Pos2, align: Align2, text: &str, a: f32) {
    p.text(at, align, text, FontId::new(12.0, FontFamily::Proportional), alpha(MUTED, a));
}

/// O nome do que está num nó ("Ataque ×3", "Changli entrou").
fn title(it: &Item, team: &Team) -> String {
    match it {
        Item::Switch(_, slot, _) => team.slot(Some(*slot)).map_or_else(|| format!("Troca {}", slot + 1), |s| format!("{} entrou", s.name)),
        Item::Press(c) if c.n > 1 => format!("{} ×{}", c.last.label, c.n),
        Item::Press(c) => c.last.label.to_owned(),
    }
}

/// O balão do nó embaixo do mouse: o que foi, por quanto tempo e quanto depois do anterior.
/// Fica em cima do nó ou, sem espaço, embaixo dele; nunca sai da área.
fn tip(p: &Painter, node: Rect, it: &Item, before: Option<&Item>, team: &Team, look: &Look) {
    let color = look.color(team, it.slot());
    let a = look.a;
    let mut lines: Vec<(&str, String)> = Vec::new();
    if let Item::Press(c) = it {
        if c.n > 1 {
            lines.push(("Do primeiro ao último", gap_text(c.end - c.first.t0)));
        } else {
            lines.push((if c.held { "Segurando há" } else { "Apertado por" }, gap_text(c.longest)));
        }
    }
    let after = before.map(|b| {
        let who = match b {
            Item::Switch(_, slot, _) => team.slot(Some(*slot)).map_or("trocar".to_owned(), |s| format!("{} entrar", s.name)),
            Item::Press(_) => title(b, team),
        };
        (format!("Depois de {who}"), gap_text((it.t0() - b.end()).max(0)))
    });
    if let Some((k, v)) = &after {
        lines.push((k, v.clone()));
    }
    lines.push(("Há", gap_text(look.now - it.t0())));

    let small = |s: &str, f: FontFamily| p.layout_no_wrap(s.to_owned(), FontId::new(11.0, f), Color32::PLACEHOLDER);
    let head = p.layout_no_wrap(title(it, team), FontId::new(13.0, strong()), Color32::PLACEHOLDER);
    let rows: Vec<_> = lines.iter().map(|(k, v)| (small(k, FontFamily::Proportional), small(v, strong()))).collect();
    let (pad, row_h) = (10.0, 16.0);
    let w = rows.iter().map(|(k, v)| k.size().x + 16.0 + v.size().x).fold(head.size().x, f32::max) + 2.0 * pad;
    let size = vec2(w, 2.0 * pad + head.size().y + 4.0 + rows.len() as f32 * row_h);
    let area = p.clip_rect().shrink(4.0);
    let above = node.top() - 8.0 - size.y;
    let y = if above >= area.top() { above } else { (node.bottom() + 8.0).min(area.bottom() - size.y) };
    let x = (node.center().x - w / 2.0).min(area.right() - w).max(area.left());
    let r = Rect::from_min_size(pos2(x, y), size);
    p.rect(r, 8.0, alpha(BASE, a), Stroke::new(1.0, alpha(LINE, a)), egui::StrokeKind::Inside);
    let mut y = r.top() + pad;
    let hh = head.size().y;
    p.galley(pos2(r.left() + pad, y), head, alpha(mix(color, STAR, 0.55), a));
    y += hh + 4.0;
    for (k, v) in rows {
        let cy = y + row_h / 2.0;
        p.galley(pos2(r.left() + pad, cy - k.size().y / 2.0), k, alpha(MUTED, a));
        p.galley(pos2(r.right() - pad - v.size().x, cy - v.size().y / 2.0), v, alpha(STAR, a));
        y += row_h;
    }
}

// ---------------------------------------------------------------------------
// Trilho
// ---------------------------------------------------------------------------

/// Trilho horizontal; devolve true enquanto algo se mexe nele.
pub fn rail(p: &Painter, rect: Rect, l: &Live, team: &Team, only: Option<Device>, span_ms: i64, look: &Look) -> bool {
    let Look { a, now, .. } = *look;
    let from = now - span_ms;
    let list = items(l, only, from, now);
    let newest_age = list.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    // O trilho aparece com o primeiro comando e some depois do último.
    let life = if look.empty.is_some() { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    let a_all = a * life;
    if a_all <= 0.01 {
        return false;
    }
    let rail_y = rect.top() + RAIL_Y;
    let x_now = rect.right() - RAIL_PAD_R;
    let x_left = rect.left() + 6.0;
    let x_of = |t: i64| x_now - (now - t) as f32 * PX_PER_S / 1_000.0;
    // A sombra acaba junto do "agora", sem vazar para o que está ao lado.
    let shade = Rect::from_min_max(rect.min - vec2(0.0, 6.0), pos2(x_now + 10.0, rect.bottom() + 6.0));
    vignette(p, shade, look.back * a_all, (130.0, 60.0), rect.height() * 0.42);

    // Lugar de cada nó (começo e fim), do mais novo ao mais velho: o do tempo dele ou, se não
    // couber, encostado no seguinte. Apertando rápido vira uma sequência; a pausa continua à vista.
    let time = |ms: i64| p.layout_no_wrap(gap_text(ms), FontId::new(12.0, strong()), Color32::PLACEHOLDER);
    let enter = |it: &Item| ease_out((now - it.t0()) as f32 / ENTER_MS);
    let mut at = vec![(0.0f32, 0.0f32); list.len()];
    let mut next: Option<(f32, f32, f32)> = None;
    for (it, at) in list.iter().zip(&mut at).rev() {
        let r = it.radius();
        let x = x_of(it.t0());
        let len = match it {
            Item::Press(c) if c.capsule() => {
                // O tempo segurado sempre cabe; a cápsula cresce até isso, sem pular.
                let room = time(c.longest).size().x + if c.held { 21.0 } else { 11.0 };
                (x_of(c.end) - x).max(room * smoothstep(0.0, ENTER_MS, (now - c.first.t0 - CAPSULE_MS) as f32))
            }
            _ => 0.0,
        };
        let mut x1 = (x + len).min(x_now);
        if let Some((nx, nr, k)) = next {
            // O espaço abre junto com a entrada do nó novo: os antigos deslizam.
            x1 = x1.min(nx - (r + nr + NODE_GAP) * k);
        }
        *at = (x1 - len, x1);
        next = Some((at.0, r, enter(it)));
    }

    // O trilho em trechos de 6 pt: a cor é a do último nó antes dali, e a ponta esquerda some.
    let mut x = x_left;
    while x < x_now {
        let x1 = (x + 6.0).min(x_now);
        let before = at.partition_point(|n| n.0 <= x1);
        let (color, k) = track(look, team, before.checked_sub(1).and_then(|i| list[i].slot()));
        let edge = ((x - x_left) / 70.0).clamp(0.0, 1.0);
        p.line_segment([pos2(x, rail_y), pos2(x1, rail_y)], Stroke::new(3.0, alpha(color, k * edge * a_all)));
        x = x1;
    }
    // Agora: o fim do trilho.
    p.vline(x_now, rail_y - 10.0..=rail_y + 10.0, Stroke::new(2.0, alpha(STAR, 0.9 * a_all)));

    if list.is_empty() {
        if let Some(text) = look.empty {
            empty_hint(p, pos2((x_left + x_now) / 2.0, rail_y - 18.0), Align2::CENTER_CENTER, text, a);
        }
        return false;
    }

    let cy = rail_y;
    let mut over: Option<(Rect, usize)> = None;
    for (i, it) in list.iter().enumerate() {
        let (x0, x1) = at[i];
        let enter = enter(it);
        let grow = 0.6 + 0.4 * enter;
        let fade_t = 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);
        let fade_x = ((x0 - x_left) / 50.0).clamp(0.0, 1.0);
        let ia = a * enter * fade_t * fade_x;
        if ia <= 0.01 {
            continue;
        }
        // Tempo entre o comando anterior e este: na faixa de baixo, como uma cota de desenho. Quem
        // foi apertado com o anterior ainda segurado não tem intervalo.
        if let Some(k) = i.checked_sub(1).filter(|k| look.gaps && it.t0() > list[*k].end()) {
            let px = at[k].1;
            let g = time(it.t0() - list[k].end());
            let (mid, half) = ((px + x0) / 2.0, g.size().x / 2.0);
            let y = rail_y + GAP_Y;
            // Perto da ponta esquerda o tempo some inteiro, em vez de aparecer cortado.
            let ia = ia * ((mid - half - x_left) / 24.0).clamp(0.0, 1.0);
            // A cota só com folga: apertada, os riscos se misturam com o número.
            if x0 - px > 2.0 * half + 36.0 {
                let line = Stroke::new(1.0, alpha(STAR, 0.3 * ia));
                for (x, end) in [(px + 2.0, mid - half - 4.0), (x0 - 2.0, mid + half + 4.0)] {
                    p.vline(x, y - 3.5..=y + 3.5, line);
                    p.hline(x.min(end)..=x.max(end), y, line);
                }
            }
            // Contorno escuro: dá para ler por cima de uma tela branca.
            let o = pos2(mid - half, y - g.size().y / 2.0);
            for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                p.galley(o + d, g.clone(), alpha(BASE, 0.6 * ia));
            }
            p.galley(o, g, alpha(STAR, ia));
        }
        let hit = Rect::from_min_max(pos2(x0, cy), pos2(x1, cy)).expand(it.radius());
        if look.mouse.is_some_and(|q| hit.contains(q)) {
            over = Some((hit, i));
        }
        let nc = pos2(x0, cy);
        match it {
            Item::Switch(_, slot, t) => {
                pulse(p, nc, PORTRAIT_R, look.color(team, Some(*slot)), now - t, ia);
                portrait(p, nc, PORTRAIT_R * grow, *slot, team, look, ia);
                // O nome embaixo do retrato, se ali não ficam os tempos.
                if let Some(s) = team.slot(Some(*slot)).filter(|_| !look.gaps) {
                    p.text(nc + vec2(0.0, PORTRAIT_R + 11.0), Align2::CENTER_CENTER, &s.name, FontId::new(10.5, strong()), alpha(mix(look.color(team, Some(*slot)), STAR, 0.4), ia));
                }
            }
            Item::Press(c) => {
                let m = c.first;
                let color = look.color(team, m.slot);
                if c.capsule() {
                    // Cápsula do tamanho do tempo segurado, atrás do nó.
                    let h = NODE_R * 0.66;
                    let body = Rect::from_min_max(pos2(x0 - h, cy - h), pos2(x1 + h, cy + h));
                    p.rect_filled(body.expand(2.0), h + 2.0, alpha(BASE, 0.55 * ia));
                    p.rect(body, h, alpha(mix(BASE, color, 0.38), 0.95 * ia), Stroke::new(1.5, alpha(mix(color, STAR, 0.25), 0.8 * ia)), egui::StrokeKind::Inside);
                    if c.held {
                        p.circle_filled(pos2(x1, cy), 4.0, alpha(STAR, ia));
                    }
                    // Quanto tempo segurou, assim que a cápsula abre.
                    let (lo, hi) = (x0 + NODE_R + 1.0, x1 + h - if c.held { 14.0 } else { 3.0 });
                    let g = time(c.longest);
                    if g.size().x <= hi - lo {
                        p.galley(pos2((lo + hi) / 2.0, cy) - g.size() / 2.0, g, alpha(STAR, ia));
                    }
                }
                // A repetição pulsa no mesmo nó.
                pulse(p, nc, NODE_R, color, now - c.last.t0, ia);
                let face = Face::of(m, team);
                node(p, nc, NODE_R * grow, color, face, ia);
                if !matches!(face, Face::Cap(_)) {
                    badge(p, nc + vec2(0.0, NODE_R + 1.0), m.cap, color, ia);
                }
                if c.n > 1 {
                    badge(p, nc + vec2(NODE_R * 0.8, -NODE_R * 0.85), &format!("×{}", c.n), color, ia);
                }
            }
        }
    }
    if let Some((r, i)) = over {
        p.rect_stroke(r.expand(3.0), r.height() / 2.0 + 3.0, Stroke::new(1.5, alpha(STAR, a)), egui::StrokeKind::Outside);
        tip(p, r.expand(4.0), &list[i], i.checked_sub(1).map(|k| &list[k]), team, look);
    }
    true
}

/// Legenda do trilho: o nome da última ação e de quem está em campo, encostada no "agora".
pub fn caption(p: &Painter, right_top: Pos2, l: &Live, team: &Team, look: &Look) {
    let Some(t) = l.trail.back() else { return };
    let age = look.now - t.last;
    if age > TRAIL_LIFE {
        return;
    }
    let a = look.a * (1.0 - smoothstep(TRAIL_LIFE as f32 * 0.7, TRAIL_LIFE as f32, age as f32));
    let mut job = egui::text::LayoutJob::default();
    // Na troca, quem entrou é a ação: "Rebecca entrou", e não "Rebecca Troca 2".
    let switch = [Cmd::Slot1, Cmd::Slot2, Cmd::Slot3].into_iter().map(def).find(|d| d.tap == Some(t.label));
    let (label, n) = match switch {
        Some(d) if team.slot(d.switch).is_some() => ("entrou", 1),
        _ => (t.label, t.n),
    };
    if let Some(s) = team.slot(switch.map_or(l.active, |d| d.switch)) {
        job.append(&s.name, 0.0, fmt(12.5, FontFamily::Proportional, alpha(mix(look.color(team, l.active), STAR, 0.4), a)));
    }
    job.append(label, if job.text.is_empty() { 0.0 } else { 8.0 }, fmt(13.5, strong(), alpha(STAR, a)));
    if n > 1 {
        job.append(&format!("×{n}"), 5.0, fmt(12.5, FontFamily::Proportional, alpha(MUTED, a)));
    }
    let g = p.layout_job(job);
    let pos = pos2(right_top.x - g.size().x, right_top.y + (CAPTION_H - g.size().y) / 2.0);
    vignette(p, Rect::from_min_size(pos - vec2(24.0, 2.0), g.size() + vec2(40.0, 4.0)), (look.back * 1.1).min(0.9) * a, (20.0, 12.0), 5.0);
    p.galley(pos, g, STAR);
}

fn fmt(size: f32, family: FontFamily, color: Color32) -> egui::TextFormat {
    egui::TextFormat { font_id: FontId::new(size, family), color, valign: egui::Align::Center, ..Default::default() }
}

// ---------------------------------------------------------------------------
// Lista
// ---------------------------------------------------------------------------

/// Lista vertical, a mais nova em cima; devolve true enquanto algo se mexe nela.
pub fn list(p: &Painter, rect: Rect, l: &Live, team: &Team, only: Option<Device>, span_ms: i64, look: &Look) -> bool {
    let Look { a, now, .. } = *look;
    let from = now - span_ms;
    let all = items(l, only, from, now);
    let rows = (rect.height() / ROW_H).floor().max(1.0) as usize;
    let newest_age = all.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    let life = if look.empty.is_some() { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    if a * life <= 0.01 {
        return false;
    }
    // O fundo só vai até onde há linhas (uma lista curta não escurece a tela à toa).
    let filled = if all.is_empty() { 1 } else if look.empty.is_some() { rows } else { all.len().min(rows) } as f32 * ROW_H;
    let bg = Rect::from_min_size(rect.min, vec2(rect.width(), filled)).expand2(vec2(10.0, 8.0));
    vignette(p, bg, (look.back * 1.5).min(0.95) * a * life, (14.0, rect.width() * 0.3), 14.0);
    if all.is_empty() {
        if let Some(text) = look.empty {
            empty_hint(p, pos2(rect.left() + 14.0, rect.top() + ROW_H / 2.0), Align2::LEFT_CENTER, text, a);
        }
        return false;
    }
    let clip = p.with_clip_rect(rect.expand2(vec2(10.0, 4.0)).intersect(p.clip_rect()));
    let newest = all.last().unwrap();
    let enter = ease_out((now - newest.t0()) as f32 / ENTER_MS);
    // A nova entra em cima e empurra as outras uma linha para baixo.
    let shift = -(1.0 - enter) * ROW_H;
    let nx = rect.left() + LIST_X;
    // Quanto cada linha aparece: some com a idade, no fim da coluna e entrando.
    let shows = |i: usize, it: &Item| {
        let y = rect.top() + i as f32 * ROW_H + shift;
        let depth = 1.0 - 0.5 * (i as f32 / rows as f32);
        let fade_t = 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);
        let bottom = ((rect.bottom() - y - ROW_H) / ROW_H + 1.0).clamp(0.0, 1.0);
        a * depth * fade_t * bottom * if i == 0 { enter } else { 1.0 }
    };
    let seen: Vec<(&Item, f32)> = all.iter().rev().take(rows + 1).enumerate().map(|(i, it)| (it, shows(i, it))).collect();
    // O trilho em pé, ligando os nós, na cor de quem estava em campo entre um e outro.
    for (i, pair) in seen.windows(2).enumerate() {
        let y = rect.top() + (i as f32 + 0.5) * ROW_H + shift;
        let (color, k) = track(look, team, pair[1].0.slot());
        clip.line_segment([pos2(nx, y), pos2(nx, y + ROW_H)], Stroke::new(3.0, alpha(color, 0.7 * k * pair[1].1)));
    }
    let mut over = None;
    for (i, (it, ia)) in seen.iter().enumerate() {
        let ia = *ia;
        if ia <= 0.01 {
            continue;
        }
        let cy = rect.top() + (i as f32 + 0.5) * ROW_H + shift;
        let row = Rect::from_x_y_ranges(rect.x_range(), cy - ROW_H / 2.0..=cy + ROW_H / 2.0);
        if look.mouse.is_some_and(|q| row.contains(q)) {
            clip.rect_filled(row.shrink2(vec2(0.0, 1.0)), 8.0, alpha(STAR, 0.09 * a));
            over = Some((row, i));
        }
        let tx = nx + 25.0;
        let first = i == 0;
        let age = now - it.t0();
        let (cap, color) = match it {
            Item::Switch(_, slot, _) => {
                let color = look.color(team, Some(*slot));
                if first {
                    pulse(&clip, pos2(nx, cy), 15.0, color, age, ia);
                }
                portrait(&clip, pos2(nx, cy), 15.0, *slot, team, look, ia);
                let name = team.slot(Some(*slot)).map_or_else(|| format!("Troca {}", slot + 1), |s| s.name.clone());
                clip.text(pos2(tx, cy), Align2::LEFT_CENTER, name, FontId::new(14.0, strong()), alpha(mix(color, STAR, 0.35), ia));
                (None, color)
            }
            Item::Press(c) => {
                let m = c.last;
                let color = look.color(team, m.slot);
                if first {
                    pulse(&clip, pos2(nx, cy), 13.5, color, age, ia);
                }
                node(&clip, pos2(nx, cy), 13.5, color, Face::of(m, team), ia);
                let mut job = egui::text::LayoutJob::default();
                job.append(m.label, 0.0, fmt(14.0, strong(), alpha(if first { STAR } else { TEXT }, ia)));
                if c.n > 1 {
                    job.append(&format!("×{}", c.n), 6.0, fmt(13.0, strong(), alpha(mix(color, STAR, 0.4), ia)));
                }
                // Segurado: quanto tempo (o que a ficha do personagem pede para segurar).
                if c.n == 1 && c.longest >= HOLD_MS {
                    job.append(&gap_text(c.longest), 6.0, fmt(12.0, FontFamily::Proportional, alpha(mix(color, STAR, 0.4), ia)));
                }
                let g = clip.layout_job(job);
                clip.galley(pos2(tx, cy - g.size().y / 2.0), g, STAR);
                (Some(m.cap), color)
            }
        };
        // A tecla, à direita, como uma tecla.
        let mut x = rect.right() - 8.0;
        if let Some(cap) = cap {
            let kw = (cap_width(&clip, cap, 11.0) + 13.0).max(24.0);
            let kr = Rect::from_min_size(pos2(x - kw, cy - 12.0), vec2(kw, 22.0));
            clip.rect_filled(kr.translate(vec2(0.0, 2.0)), 6.0, alpha(BASE, 0.9 * ia));
            clip.rect(kr, 6.0, alpha(Color32::from_rgb(0x2A, 0x2A, 0x30), 0.95 * ia), Stroke::new(1.0, alpha(STAR, 0.16 * ia)), egui::StrokeKind::Inside);
            paint_cap(&clip, kr.center(), cap, 11.0, alpha(TEXT, ia), alpha(mix(color, STAR, 0.4), ia));
            x = kr.left() - 8.0;
        } else {
            x -= 32.0;
        }
        // Quanto depois do comando anterior.
        if let Some(older) = all.len().checked_sub(i + 2).map(|k| &all[k]).filter(|_| look.gaps) {
            let gap = it.t0() - older.end();
            if gap >= 0 {
                clip.text(pos2(x, cy), Align2::RIGHT_CENTER, format!("+{}", gap_text(gap)), FontId::new(12.0, strong()), alpha(TEXT, 0.95 * ia));
            }
        }
    }
    if let Some((r, i)) = over {
        let k = all.len() - 1 - i;
        tip(p, r, &all[k], k.checked_sub(1).map(|k| &all[k]), team, look);
    }
    true
}
