//! A linha do tempo, nos dois estilos:
//! - **Trilho**: uma linha fina com o "agora" na direita; cada comando é um nó redondo (como os
//!   botões de habilidade do HUD do jogo) com o ícone da habilidade de quem estava em campo, na
//!   posição do tempo em que foi apertado. Da troca em diante o trilho fica na cor do elemento de
//!   quem entrou. Segurar estica o nó numa cápsula do tamanho do tempo segurado.
//! - **Lista**: coluna com a mais nova em cima, cada linha com o nó, o nome da ação e a tecla.
//!
//! Sem time escolhido, o nó mostra a tecla no lugar do ícone e o trilho fica neutro. Antes da
//! primeira troca não se sabe quem está em campo, e nada é inventado.

use crate::draw::{alpha, circle_mesh, ease_out, icon, mix, paint_icon, smoothstep, strong, BASE, MUTED, STAR, TEXT};
use crate::input::{Device, Lane, Live, Mark, HOLD_MS, TRAIL_LIFE};
use crate::team::Team;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};

/// Pontos por segundo no trilho: a largura dele diz quantos segundos aparecem.
pub const PX_PER_S: f32 = 64.0;
const RAIL_PAD_L: f32 = 26.0;
/// À direita do "agora": o rótulo.
const RAIL_PAD_R: f32 = 42.0;
pub const RAIL_H: f32 = 92.0;
/// Altura do trilho dentro da área (o nível de cima fica acima dele).
const RAIL_Y: f32 = 58.0;
const NODE_R: f32 = 15.0;
const PORTRAIT_R: f32 = 19.0;
/// Quanto um nó sobe quando o lugar no trilho está ocupado.
const LIFT: f32 = 38.0;

pub const LIST_W: f32 = 290.0;
pub const ROW_H: f32 = 32.0;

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
const ROWS_PER_S: f32 = 1.2;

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

enum Item<'a> {
    Switch(i64, u8),
    Press(Chip<'a>),
}

impl Item<'_> {
    fn t0(&self) -> i64 {
        match self {
            Item::Switch(t, _) => *t,
            Item::Press(c) => c.first.t0,
        }
    }
    fn end(&self) -> i64 {
        match self {
            Item::Switch(t, _) => *t,
            Item::Press(c) => c.end,
        }
    }
}

/// Quais comandos entram: os do aparelho escolhido na aba, ou (`None`, automático) todos, do
/// teclado e do controle juntos.
fn shown(device: Option<Device>, lane: Lane) -> bool {
    match device {
        Some(Device::Keys) => Lane::KEYS.contains(&lane),
        Some(Device::Pad) => Lane::PAD.contains(&lane),
        None => true,
    }
}

/// Tudo o que cabe na janela de tempo, do mais velho ao mais novo.
fn items(l: &Live, device: Option<Device>, from: i64, now: i64) -> Vec<Item<'_>> {
    let mut chips: Vec<Chip> = Vec::new();
    for m in l.marks.iter().filter(|m| shown(device, m.lane) && m.t1.unwrap_or(now) >= from) {
        let end = m.t1.unwrap_or(now);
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
    out.extend(l.switches.iter().filter(|s| s.0 >= from).map(|s| Item::Switch(s.0, s.1)));
    out.sort_by_key(Item::t0);
    out
}

/// Quem estava em campo no instante `t` (a última troca até ele).
fn on_field(l: &Live, t: i64) -> Option<u8> {
    l.switches.iter().take_while(|s| s.0 <= t).last().map(|s| s.1)
}

// ---------------------------------------------------------------------------
// Peças
// ---------------------------------------------------------------------------

/// Leque com uma cor no centro e outra na borda (o volume dos nós).
fn radial(p: &Painter, c: Pos2, r: f32, inner: Color32, outer: Color32) {
    const N: u32 = 28;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c + vec2(0.0, -r * 0.25), inner);
    for i in 0..=N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(c + vec2(a.cos(), a.sin()) * r, outer);
    }
    for i in 1..=N {
        mesh.add_triangle(0, i, i + 1);
    }
    p.add(mesh);
}

/// Faixa escura e suave atrás do que se lê (sem caixa nem borda): some nas pontas.
/// `horizontal` some para cima e para baixo e nas pontas da esquerda e da direita.
fn vignette(p: &Painter, r: Rect, strength: f32, fade_x: (f32, f32)) {
    let xs = [r.left(), r.left() + fade_x.0, r.right() - fade_x.1, r.right()];
    let ys = [r.top(), r.center().y - r.height() * 0.18, r.center().y + r.height() * 0.18, r.bottom()];
    let mut mesh = egui::Mesh::default();
    for (j, y) in ys.iter().enumerate() {
        for (i, x) in xs.iter().enumerate() {
            let k = if (1..=2).contains(&i) && (1..=2).contains(&j) { 1.0 } else { 0.0 };
            mesh.colored_vertex(pos2(*x, *y), alpha(BASE, strength * k));
        }
    }
    for j in 0..3u32 {
        for i in 0..3u32 {
            let a = j * 4 + i;
            mesh.add_triangle(a, a + 1, a + 4);
            mesh.add_triangle(a + 1, a + 5, a + 4);
        }
    }
    p.add(mesh);
}

/// Nome do botão do controle como ele aparece no nó (o direcional vira seta).
fn pad_face(cap: &str) -> Result<&'static str, &str> {
    match cap {
        "Cima" => Ok(icon::ARROW_UP),
        "Baixo" => Ok(icon::ARROW_DOWN),
        "Esquerda" => Ok(icon::ARROW_LEFT),
        "Direita" => Ok(icon::ARROW_RIGHT),
        other => Err(other),
    }
}

/// Qual botão do mouse a tecla é: 0 esquerdo, 1 direito, 2 meio.
fn mouse_side(cap: &str) -> Option<u8> {
    match cap {
        "ESQ" => Some(0),
        "DIR" => Some(1),
        "MEIO" => Some(2),
        _ => None,
    }
}

/// Mouse desenhado (altura `h`), com o botão apertado aceso: diz "clique" sem escrever.
fn mouse_glyph(p: &Painter, c: Pos2, h: f32, side: u8, lit: Color32, a: f32) {
    let w = h * 0.68;
    let body = Rect::from_center_size(c, vec2(w, h));
    let rad = w / 2.0;
    let split = body.top() + h * 0.44;
    let line = Stroke::new((h * 0.08).max(1.0), alpha(STAR, 0.9 * a));
    // Metade de cima acesa do lado do botão (o meio acende a rodinha).
    let half = |left: bool| {
        let x0 = if left { body.left() } else { c.x };
        let x1 = if left { c.x } else { body.right() };
        let cr = if left { egui::CornerRadius { nw: rad as u8, ..Default::default() } } else { egui::CornerRadius { ne: rad as u8, ..Default::default() } };
        (Rect::from_min_max(pos2(x0, body.top()), pos2(x1, split)), cr)
    };
    match side {
        0 | 1 => {
            let (r, cr) = half(side == 0);
            p.rect_filled(r, cr, alpha(lit, a));
        }
        _ => {
            p.rect_filled(Rect::from_center_size(pos2(c.x, body.top() + h * 0.22), vec2(w * 0.2, h * 0.24)), w * 0.1, alpha(lit, a));
        }
    }
    p.rect_stroke(body, rad, line, egui::StrokeKind::Middle);
    p.line_segment([pos2(body.left(), split), pos2(body.right(), split)], line);
    if side != 2 {
        p.line_segment([pos2(c.x, body.top()), pos2(c.x, split)], line);
    }
}

/// Tempo entre um comando e o próximo ("0,32 s"), embaixo do trilho.
fn gap_text(ms: i64) -> String {
    if ms < 1_000 {
        format!("{:.2} s", ms as f32 / 1_000.0).replace('.', ",")
    } else {
        format!("{:.1} s", ms as f32 / 1_000.0).replace('.', ",")
    }
}

/// Nó de comando: círculo com volume na cor de quem estava em campo, anel fino e, dentro, o
/// ícone da habilidade (ou a tecla, sem time; o clique vira o mouse desenhado).
fn node(p: &Painter, c: Pos2, r: f32, color: Color32, tex: Option<&TextureHandle>, cap: &str, a: f32) {
    radial(p, c, r, alpha(mix(BASE, color, 0.62), 0.97 * a), alpha(mix(BASE, color, 0.2), 0.97 * a));
    p.circle_stroke(c, r - 0.75, Stroke::new(1.5, alpha(mix(color, STAR, 0.3), 0.95 * a)));
    p.circle_stroke(c, r + 2.5, Stroke::new(1.0, alpha(STAR, 0.13 * a)));
    match tex {
        Some(t) => {
            let ir = Rect::from_center_size(c, Vec2::splat(r * 1.36));
            p.image(t.id(), ir, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), alpha(Color32::WHITE, a));
        }
        None if mouse_side(cap).is_some() => mouse_glyph(p, c, r * 1.12, mouse_side(cap).unwrap_or(0), mix(color, STAR, 0.55), a),
        None => match pad_face(cap) {
            Ok(arrow) => paint_icon(p, c, arrow, r * 0.95, alpha(STAR, a)),
            Err(cap) => {
                let size = match cap.chars().count() {
                    1 => r * 0.95,
                    2 => r * 0.75,
                    3 => r * 0.6,
                    _ => r * 0.5,
                };
                let g = p.layout_no_wrap(cap.to_string(), FontId::new(size, strong()), Color32::PLACEHOLDER);
                p.galley(c - g.size() / 2.0, g, alpha(STAR, a));
            }
        },
    }
}

/// Plaquinha da tecla no canto de baixo do nó (só quando o nó mostra o ícone).
fn key_badge(p: &Painter, anchor: Pos2, cap: &str, color: Color32, a: f32) {
    if let Some(side) = mouse_side(cap) {
        // Clique: plaquinha redonda com o mouse, o botão aceso.
        p.circle_filled(anchor, 7.5, alpha(BASE, 0.95 * a));
        p.circle_stroke(anchor, 7.5, Stroke::new(1.0, alpha(mix(color, STAR, 0.2), 0.8 * a)));
        mouse_glyph(p, anchor, 9.5, side, mix(color, STAR, 0.4), a);
        return;
    }
    let g = p.layout_no_wrap(cap.to_string(), FontId::new(8.5, strong()), Color32::PLACEHOLDER);
    let r = Rect::from_center_size(anchor, vec2(g.size().x + 7.0, 12.0));
    p.rect(r, 4.0, alpha(BASE, 0.95 * a), Stroke::new(1.0, alpha(mix(color, STAR, 0.2), 0.8 * a)), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, alpha(TEXT, a));
}

/// Retrato de quem entrou, com o anel do elemento.
fn portrait(p: &Painter, c: Pos2, r: f32, slot: u8, team: &Team, a: f32) {
    let who = team.slot(Some(slot));
    let color = who.map_or(MUTED, |s| s.color);
    p.circle_stroke(c, r + 3.5, Stroke::new(3.0, alpha(color, 0.22 * a)));
    p.circle_filled(c, r, alpha(mix(BASE, color, 0.3), a));
    match who.and_then(|s| s.avatar.as_ref()) {
        Some(tex) => {
            let mut mesh = egui::Mesh::with_texture(tex.id());
            circle_mesh(&mut mesh, Rect::from_center_size(c, Vec2::splat(2.0 * r - 3.0)), alpha(Color32::WHITE, a));
            p.add(mesh);
            key_badge(p, c + vec2(r * 0.72, r * 0.72), &format!("{}", slot + 1), color, a);
        }
        None => {
            let g = p.layout_no_wrap(format!("{}", slot + 1), FontId::new(r * 0.85, strong()), Color32::PLACEHOLDER);
            p.galley(c - g.size() / 2.0, g, alpha(STAR, a));
        }
    }
    p.circle_stroke(c, r - 1.0, Stroke::new(2.0, alpha(color, a)));
}

/// Anel que sai do nó novo e some (o instante do toque).
fn pulse(p: &Painter, c: Pos2, r: f32, color: Color32, age: i64, a: f32) {
    let k = age as f32 / PULSE_MS;
    if (0.0..1.0).contains(&k) {
        let e = ease_out(k);
        p.circle_stroke(c, r + 2.0 + 12.0 * e, Stroke::new(1.5, alpha(mix(color, STAR, 0.3), (1.0 - e) * 0.7 * a)));
    }
}

fn slot_color(team: &Team, slot: Option<u8>) -> Color32 {
    team.slot(slot).map_or(Color32::from_gray(140), |s| s.color)
}

// ---------------------------------------------------------------------------
// Trilho
// ---------------------------------------------------------------------------

/// Trilho horizontal; devolve true enquanto algo se mexe nele.
#[allow(clippy::too_many_arguments)]
pub fn rail(p: &Painter, rect: Rect, l: &Live, team: &Team, device: Option<Device>, span_ms: i64, adjust: bool, now: i64, a: f32) -> bool {
    let from = now - span_ms;
    let list = items(l, device, from, now);
    let newest_age = list.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    // O trilho aparece com o primeiro comando e some depois do último.
    let life = if adjust { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    let a_all = a * life;
    if a_all <= 0.01 {
        return false;
    }
    let rail_y = rect.top() + RAIL_Y;
    let x_now = rect.right() - RAIL_PAD_R;
    let x_left = rect.left() + 6.0;
    let x_of = |t: i64| x_now - (now - t) as f32 * PX_PER_S / 1_000.0;
    vignette(p, Rect::from_x_y_ranges(rect.x_range(), rect.top() + 6.0..=rect.bottom()), 0.5 * a_all, (60.0, 12.0));

    // O trilho em trechos de 6 pt: a cor é de quem estava em campo, e a ponta esquerda some.
    let mut x = x_left;
    while x < x_now {
        let x1 = (x + 6.0).min(x_now);
        let t = now - ((x_now - (x + x1) / 2.0) * 1_000.0 / PX_PER_S) as i64;
        let who = on_field(l, t);
        let (color, k) = match team.slot(who) {
            Some(s) => (s.color, 0.9),
            None if who.is_some() => (STAR, 0.55),
            None => (MUTED, 0.35),
        };
        let edge = ((x - x_left) / 70.0).clamp(0.0, 1.0);
        p.line_segment([pos2(x, rail_y), pos2(x1, rail_y)], Stroke::new(2.0, alpha(color, k * edge * a_all)));
        x = x1;
    }
    // Segundos: riscos curtos que andam junto.
    let mut s = from.div_euclid(1_000) + 1;
    while s * 1_000 <= now {
        let sx = x_of(s * 1_000);
        let edge = ((sx - x_left) / 70.0).clamp(0.0, 1.0);
        p.vline(sx, rail_y - 3.0..=rail_y + 3.0, Stroke::new(1.0, alpha(STAR, 0.28 * edge * a_all)));
        s += 1;
    }
    // Agora: o fim do trilho.
    p.vline(x_now, rail_y - 9.0..=rail_y + 9.0, Stroke::new(2.0, alpha(STAR, 0.85 * a_all)));
    p.text(pos2(x_now + 6.0, rail_y), Align2::LEFT_CENTER, "agora", FontId::new(9.5, FontFamily::Proportional), alpha(MUTED, a_all));

    if list.is_empty() {
        if adjust {
            p.text(pos2((x_left + x_now) / 2.0, rail_y - 18.0), Align2::CENTER_CENTER, "Aperte um comando", FontId::new(12.0, FontFamily::Proportional), alpha(MUTED, a));
        }
        return false;
    }

    // Lugar de cada nó: no trilho ou, se ocupado, um nível acima (com uma haste até o trilho).
    let mut right = [f32::MIN; 2];
    let mut prev: Option<(f32, i64)> = None;
    let n = list.len();
    for (i, it) in list.iter().enumerate() {
        let newest = i + 1 == n;
        let age = now - it.t0();
        let enter = if newest { ease_out(age as f32 / ENTER_MS) } else { 1.0 };
        let grow = 0.6 + 0.4 * enter;
        let fade_t = 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);
        let x0 = x_of(it.t0());
        let fade_x = ((x0 - x_left) / 50.0).clamp(0.0, 1.0);
        let ia = a * enter * fade_t * fade_x;
        // Tempo entre o comando anterior e este, no vão entre os dois (só se couber).
        if let Some((px, pt)) = prev {
            let gap = it.t0() - pt;
            let free = x0 - px - 2.0 * NODE_R;
            if gap >= 60 && free >= 46.0 && ia > 0.01 {
                let at = pos2((px + x0) / 2.0, rail_y + 11.0);
                p.text(at, Align2::CENTER_CENTER, gap_text(gap), FontId::new(9.0, FontFamily::Proportional), alpha(MUTED, 0.9 * ia));
            }
        }
        prev = Some((x_of(it.end()).max(x0), it.end()));
        match it {
            Item::Switch(t, slot) => {
                let c = pos2(x_of(*t), rail_y);
                right[0] = right[0].max(c.x + PORTRAIT_R + 2.0);
                if ia > 0.01 {
                    portrait(p, c, PORTRAIT_R * grow, *slot, team, ia);
                    if newest {
                        pulse(p, c, PORTRAIT_R, slot_color(team, Some(*slot)), age, ia);
                    }
                    // O nome embaixo do retrato (em cima fica o nível de cima dos nós).
                    if let Some(s) = team.slot(Some(*slot)) {
                        p.text(c + vec2(0.0, PORTRAIT_R + 12.0), Align2::CENTER_CENTER, &s.name, FontId::new(10.0, strong()), alpha(mix(s.color, STAR, 0.35), ia));
                    }
                }
            }
            Item::Press(c) => {
                let m = c.first;
                let color = slot_color(team, m.slot);
                let capsule = c.n == 1 && c.longest >= CAPSULE_MS;
                let x1 = if capsule { x_of(c.end).max(x0) } else { x0 };
                let foot0 = x0 - NODE_R;
                let foot1 = x1 + NODE_R + if c.n > 1 { 16.0 } else { 0.0 };
                let level = if foot0 >= right[0] + 2.0 {
                    0
                } else if foot0 >= right[1] + 2.0 {
                    1
                } else {
                    0
                };
                right[level] = right[level].max(foot1);
                if ia <= 0.01 {
                    continue;
                }
                let cy = rail_y - LIFT * level as f32;
                if level == 1 {
                    p.line_segment([pos2(x0, cy + NODE_R + 2.0), pos2(x0, rail_y - 2.0)], Stroke::new(1.0, alpha(color, 0.45 * ia)));
                }
                if capsule {
                    // Cápsula do tamanho do tempo segurado, atrás do nó.
                    let body = Rect::from_min_max(pos2(x0 - NODE_R, cy - NODE_R * 0.62), pos2(x1 + NODE_R * 0.62, cy + NODE_R * 0.62));
                    p.rect(body, NODE_R * 0.62, alpha(mix(BASE, color, 0.32), 0.9 * ia), Stroke::new(1.0, alpha(mix(color, STAR, 0.3), 0.7 * ia)), egui::StrokeKind::Inside);
                    if c.held {
                        let k = ((now % 700) as f32 / 700.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                        p.circle_filled(pos2(x1, cy), 3.0 + 1.5 * k, alpha(STAR, ia));
                    }
                }
                let tex = team.icon(m.slot, m.skill);
                let nc = pos2(x0, cy);
                node(p, nc, NODE_R * grow, color, tex, m.cap, ia);
                if tex.is_some() {
                    key_badge(p, nc + vec2(NODE_R * 0.75, NODE_R * 0.8), m.cap, color, ia);
                }
                if c.n > 1 {
                    p.text(pos2(x0 + NODE_R + 3.0, cy - NODE_R + 2.0), Align2::LEFT_CENTER, format!("×{}", c.n), FontId::new(11.0, strong()), alpha(STAR, ia));
                }
                if newest {
                    pulse(p, nc, NODE_R, color, age, ia);
                }
            }
        }
    }
    true
}

/// Legenda do trilho: o nome da última ação e de quem está em campo, encostada no "agora".
pub fn caption(p: &Painter, right_top: Pos2, l: &Live, team: &Team, now: i64, a: f32) {
    let Some(t) = l.trail.back() else { return };
    let age = now - t.last;
    if age > TRAIL_LIFE {
        return;
    }
    let a = a * (1.0 - smoothstep(TRAIL_LIFE as f32 * 0.7, TRAIL_LIFE as f32, age as f32));
    let mut job = egui::text::LayoutJob::default();
    let fmt = |size: f32, family: FontFamily, color: Color32| egui::TextFormat { font_id: FontId::new(size, family), color, valign: egui::Align::Center, ..Default::default() };
    if let Some(s) = team.slot(l.active) {
        job.append(&s.name, 0.0, fmt(12.0, FontFamily::Proportional, alpha(mix(s.color, STAR, 0.35), a)));
        job.append("·", 6.0, fmt(12.0, FontFamily::Proportional, alpha(MUTED, a)));
    }
    job.append(t.label, if job.text.is_empty() { 0.0 } else { 6.0 }, fmt(13.0, strong(), alpha(STAR, a)));
    if t.n > 1 {
        job.append(&format!("×{}", t.n), 5.0, fmt(12.0, FontFamily::Proportional, alpha(MUTED, a)));
    }
    let g = p.layout_job(job);
    let pos = pos2(right_top.x - g.size().x, right_top.y + (CAPTION_H - g.size().y) / 2.0);
    vignette(p, Rect::from_min_size(pos - vec2(24.0, 2.0), g.size() + vec2(40.0, 4.0)), 0.55 * a, (20.0, 12.0));
    p.galley(pos, g, STAR);
}

// ---------------------------------------------------------------------------
// Lista
// ---------------------------------------------------------------------------

/// Lista vertical, a mais nova em cima; devolve true enquanto algo se mexe nela.
#[allow(clippy::too_many_arguments)]
pub fn list(p: &Painter, rect: Rect, l: &Live, team: &Team, device: Option<Device>, span_ms: i64, adjust: bool, now: i64, a: f32) -> bool {
    let from = now - span_ms;
    let all = items(l, device, from, now);
    let rows = (rect.height() / ROW_H).ceil() as usize;
    let newest_age = all.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    let life = if adjust { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    if a * life <= 0.01 {
        return false;
    }
    vignette(p, rect.expand2(vec2(10.0, 8.0)), 0.78 * a * life, (14.0, rect.width() * 0.35));
    if all.is_empty() {
        if adjust {
            p.text(pos2(rect.left() + 14.0, rect.top() + ROW_H / 2.0), Align2::LEFT_CENTER, "Aperte um comando", FontId::new(12.0, FontFamily::Proportional), alpha(MUTED, a));
        }
        return false;
    }
    let clip = p.with_clip_rect(rect.expand2(vec2(8.0, 0.0)).intersect(p.clip_rect()));
    let newest = all.last().unwrap();
    let enter = ease_out((now - newest.t0()) as f32 / ENTER_MS);
    // A nova entra em cima e empurra as outras uma linha para baixo.
    let shift = -(1.0 - enter) * ROW_H;
    for (i, it) in all.iter().rev().take(rows + 1).enumerate() {
        let y = rect.top() + i as f32 * ROW_H + shift;
        let cy = y + ROW_H / 2.0;
        let depth = 1.0 - 0.55 * (i as f32 / rows as f32);
        let fade_t = 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);
        let bottom = ((rect.bottom() - y - ROW_H) / ROW_H + 1.0).clamp(0.0, 1.0);
        let ia = a * depth * fade_t * bottom * if i == 0 { enter } else { 1.0 };
        if ia <= 0.01 {
            continue;
        }
        let nx = rect.left() + 18.0;
        let tx = nx + 22.0;
        let (key, color) = match it {
            Item::Switch(_, slot) => {
                portrait(&clip, pos2(nx, cy), 13.0, *slot, team, ia);
                let (text, color) = match team.slot(Some(*slot)) {
                    Some(s) => (format!("{} entrou", s.name), mix(s.color, STAR, 0.35)),
                    None => (format!("Troca {}", slot + 1), TEXT),
                };
                clip.text(pos2(tx, cy), Align2::LEFT_CENTER, text, FontId::new(13.0, strong()), alpha(color, ia));
                (format!("{}", slot + 1), slot_color(team, Some(*slot)))
            }
            Item::Press(c) => {
                let m = c.last;
                let color = slot_color(team, m.slot);
                node(&clip, pos2(nx, cy), 12.0, color, team.icon(m.slot, m.skill), m.cap, ia);
                let mut job = egui::text::LayoutJob::default();
                let fmt = |size: f32, family: FontFamily, color: Color32| egui::TextFormat { font_id: FontId::new(size, family), color, valign: egui::Align::Center, ..Default::default() };
                job.append(m.label, 0.0, fmt(13.0, strong(), alpha(if i == 0 { STAR } else { TEXT }, ia)));
                if c.n > 1 {
                    job.append(&format!("×{}", c.n), 6.0, fmt(12.0, FontFamily::Proportional, alpha(MUTED, ia)));
                }
                // Segurado: quanto tempo (o que a ficha do personagem pede para segurar).
                if c.n == 1 && c.longest >= HOLD_MS {
                    job.append(&format!("{:.1} s", c.longest as f32 / 1_000.0).replace('.', ","), 6.0, fmt(12.0, FontFamily::Proportional, alpha(MUTED, ia)));
                }
                let g = clip.layout_job(job);
                clip.galley(pos2(tx, cy - g.size().y / 2.0), g, STAR);
                (m.cap.to_string(), color)
            }
        };
        // A tecla, à direita, como uma tecla (o clique, com o mouse desenhado).
        let g = clip.layout_no_wrap(key.clone(), FontId::new(10.0, strong()), Color32::PLACEHOLDER);
        let kw = if mouse_side(&key).is_some() { 22.0 } else { (g.size().x + 12.0).max(22.0) };
        let kr = Rect::from_min_size(pos2(rect.right() - 8.0 - kw, cy - 10.0), vec2(kw, 20.0));
        clip.rect(kr, 5.0, alpha(BASE, 0.7 * ia), Stroke::new(1.0, alpha(mix(color, STAR, 0.3), 0.55 * ia)), egui::StrokeKind::Inside);
        match mouse_side(&key) {
            Some(side) => mouse_glyph(&clip, kr.center(), 13.0, side, mix(color, STAR, 0.4), ia),
            None => clip.galley(kr.center() - g.size() / 2.0, g, alpha(TEXT, ia)),
        }
        // Quanto depois do comando anterior.
        if let Some(older) = all.len().checked_sub(i + 2).map(|k| &all[k]) {
            let gap = it.t0() - older.end();
            if gap >= 0 {
                clip.text(pos2(kr.left() - 8.0, cy), Align2::RIGHT_CENTER, format!("+{}", gap_text(gap)), FontId::new(10.5, FontFamily::Proportional), alpha(MUTED, 0.85 * ia));
            }
        }
    }
    true
}
