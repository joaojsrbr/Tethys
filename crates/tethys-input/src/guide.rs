//! A rotação alvo por cima do jogo (o que apertar agora, o que vem depois e como saíram os últimos
//! passos) e há quanto tempo cada um usou a habilidade, a Liberação e o Eco.

use crate::draw::{alpha, cap_width, ease_out, icon, mix, paint_cap, paint_icon, strong, Look, BASE, MUTED, STAR, TEXT};
use crate::input::{def, Device, Live, TIMED};
use crate::team::Team;
use crate::timeline::{gap_text, node, portrait, vignette, Face};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use tethys_sync::overlay::{pad_name, Cmd};
use tethys_sync::series::HOLD_MS;
use tethys_sync::target::{Mark, Step};

pub const GUIDE_H: f32 = 66.0;
/// Espaço de cada passo.
const CELL: f32 = 50.0;
/// Passos que já foram, à esquerda do de agora.
const PAST: usize = 2;
const SLIDE_MS: f32 = 170.0;
/// Quanto o erro fica marcado (ms).
const WRONG_MS: f32 = 600.0;
const RED: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
const AMBER: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
const GREEN: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);

const TIMER_ROW: f32 = 28.0;
/// Menor largura para os três lado a lado; abaixo disso, um embaixo do outro.
const TIMERS_WIDE: f32 = 440.0;
/// Depois disso (ms) o tempo não diz mais nada.
const TIMER_MAX: i64 = 180_000;

pub fn timers_h(w: f32) -> f32 {
    if w < TIMERS_WIDE { 3.0 * TIMER_ROW } else { TIMER_ROW }
}

/// O que apertar para este comando, no aparelho em uso.
fn cap(l: &Live, c: Cmd) -> &'static str {
    match l.device {
        Device::Keys => l.cap(c),
        Device::Pad => l.pad_binds.get(c).map_or("", |b| pad_name(b, l.pad_labels)),
    }
}

/// O desenho de um passo: o retrato de quem entra ou o nó da habilidade.
#[allow(clippy::too_many_arguments)]
fn step_node(p: &Painter, c: Pos2, r: f32, s: Step, slot: Option<u8>, key: &str, team: &Team, look: &Look, a: f32) {
    let d = def(s.cmd);
    if let Some(n) = d.switch {
        portrait(p, c, r, n, team, look, a);
        return;
    }
    let face = match (team.icon(slot, d.skill), d.icon) {
        (Some(t), _) => Face::Skill(t),
        (None, Some(i)) => Face::Action(i),
        _ => Face::Cap(key),
    };
    node(p, c, r, look.color(team, slot), face, a);
}

/// Plaquinha com texto, centrada em `c`.
fn plate(p: &Painter, c: Pos2, text: &str, size: f32, a: f32) {
    if text.is_empty() {
        return;
    }
    let r = Rect::from_center_size(c, vec2((cap_width(p, text, size) + size * 0.9).max(size * 1.7), size * 1.65));
    p.rect(r, 5.0, alpha(BASE, 0.94 * a), Stroke::new(1.0, alpha(STAR, 0.35 * a)), egui::StrokeKind::Inside);
    paint_cap(p, r.center(), text, size, alpha(STAR, a), alpha(STAR, a));
}

pub fn strip(p: &Painter, rect: Rect, l: &Live, team: &Team, look: &Look) {
    let a = look.a;
    if a <= 0.01 {
        return;
    }
    vignette(p, rect.expand2(vec2(0.0, 4.0)), look.back.max(0.35) * a, (30.0, 90.0), 14.0);
    let g = &l.guide;
    let cy = rect.top() + 28.0;
    let text = |s: &str| {
        p.text(pos2(rect.left() + 14.0, cy), Align2::LEFT_CENTER, s, FontId::new(13.0, strong()), alpha(STAR, a));
    };
    let Some(t) = g.target() else { return text("Nenhuma rotação alvo escolhida") };
    if g.done {
        return text(&format!("Rotação completa · {:.0}% na ordem", g.tally.score() * 100.0));
    }
    let slide = CELL * (1.0 - ease_out((look.now - g.moved) as f32 / SLIDE_MS));
    let x0 = rect.left() + 26.0 + PAST as f32 * CELL;
    // Some nas pontas em vez de aparecer cortado.
    let edge = |x: f32| ((x - rect.left() - 8.0) / 24.0).clamp(0.0, 1.0) * ((rect.right() - 12.0 - x) / 40.0).clamp(0.0, 1.0);

    for (k, (i, m)) in g.past.iter().rev().take(PAST + 1).enumerate() {
        let x = x0 - (k + 1) as f32 * CELL + slide;
        let ia = a * edge(x) * 0.65;
        if ia <= 0.01 {
            continue;
        }
        step_node(p, pos2(x, cy), 13.0, t.steps[*i], g.slot(*i), cap(l, t.steps[*i].cmd), team, look, ia * 0.7);
        let (glyph, color) = match m {
            Mark::Ok => (icon::CHECK, GREEN),
            Mark::Late => (icon::CLOCK, AMBER),
            Mark::Missed => (icon::X, RED),
        };
        let c = pos2(x, cy + 23.0);
        p.circle_filled(c, 8.0, alpha(BASE, 0.9 * ia));
        paint_icon(p, c, glyph, 11.0, alpha(color, ia.max(0.8 * a * edge(x))));
    }

    let count = ((rect.right() - x0) / CELL) as usize + 1;
    // De trás para a frente: o de agora fica por cima.
    for k in (0..count.min(t.steps.len())).rev() {
        let Some(i) = g.ahead(k) else { continue };
        let s = t.steps[i];
        let x = x0 + k as f32 * CELL + slide;
        let now = k == 0;
        let ia = a * edge(x) * if now { 1.0 } else { (0.85 - 0.08 * k as f32).max(0.35) };
        if ia <= 0.01 {
            continue;
        }
        let (c, r) = (pos2(x, cy), if now { 20.0 } else { 14.0 });
        let key = cap(l, s.cmd);
        step_node(p, c, r, s, g.slot(i), key, team, look, ia);
        if now {
            let off = g.wrong.map_or(1.0, |w| (look.now - w) as f32 / WRONG_MS);
            let ring = if (0.0..1.0).contains(&off) { mix(RED, STAR, off * off) } else { STAR };
            // Segurando, o anel enche até dar o tempo pedido.
            match g.charge(look.now) {
                Some(k) => {
                    const N: usize = 48;
                    p.circle_stroke(c, r + 3.5, Stroke::new(3.0, alpha(STAR, 0.25 * ia)));
                    let arc = |i: usize| c + (r + 3.5) * Vec2::angled((i as f32 / N as f32 * k - 0.25) * std::f32::consts::TAU);
                    p.line((0..=N).map(arc).collect(), Stroke::new(3.0, alpha(STAR, ia)));
                }
                None => {
                    p.circle_stroke(c, r + 3.0, Stroke::new(2.0, alpha(ring, ia)));
                }
            }
        }
        plate(p, pos2(x, cy + r + if now { 10.0 } else { 9.0 }), key, if now { 11.0 } else { 9.0 }, ia);
        let left = if now { s.n.saturating_sub(g.hits) } else { s.n };
        let hold = s.hold > 0;
        // No de agora, também quanto segurar; nos outros só cabe o aviso.
        let more = match left {
            _ if hold && now && s.hold as i64 > HOLD_MS => format!("segure {}", gap_text(s.hold as i64)),
            _ if hold => "segure".to_owned(),
            2.. => format!("×{left}"),
            _ => String::new(),
        };
        plate(p, pos2(x + if hold { 0.0 } else { r * 0.85 }, cy - r - if hold { 1.0 } else { -3.0 }), &more, 8.5, ia);
    }
}

/// Há quanto tempo cada um usou os três comandos que têm recarga. É só o tempo contado: o overlay
/// não sabe se a recarga acabou.
pub fn timers(p: &Painter, rect: Rect, l: &Live, team: &Team, look: &Look) {
    let a = look.a;
    if a <= 0.01 {
        return;
    }
    vignette(p, rect.expand2(vec2(0.0, 2.0)), look.back * a, (20.0, 40.0), 8.0);
    let wide = rect.width() >= TIMERS_WIDE;
    let gw = if wide { rect.width() / 3.0 } else { rect.width() };
    for n in 0..3u8 {
        let k = n as f32;
        let o = if wide { pos2(rect.left() + k * gw, rect.top()) } else { pos2(rect.left(), rect.top() + k * TIMER_ROW) };
        let cy = o.y + TIMER_ROW / 2.0;
        let here = l.active == Some(n);
        let ga = a * if here { 1.0 } else { 0.7 };
        portrait(p, pos2(o.x + 16.0, cy), 11.0, n, team, look, ga);
        let step = ((gw - 34.0) / 3.0).min(56.0);
        for (j, cmd) in TIMED.into_iter().enumerate() {
            let c = pos2(o.x + 42.0 + j as f32 * step, cy);
            step_node(p, c, 9.0, Step::new(cmd), Some(n), cap(l, cmd), team, look, ga);
            let age = l.uses[n as usize][j].map(|t| (look.now - t).max(0)).filter(|t| *t < TIMER_MAX);
            let text = age.map_or("–".to_owned(), |t| if t < 100_000 { format!("{}", t / 1_000) } else { crate::rec::clock(t) });
            // Usado agora há pouco: claro; ao longo do tempo, mais apagado.
            let color = if age.is_some() { mix(TEXT, STAR, 0.6) } else { MUTED };
            p.text(c + vec2(13.0, 0.0), Align2::LEFT_CENTER, text, FontId::new(12.0, if age.is_some() { strong() } else { FontFamily::Proportional }), alpha(color, ga));
        }
    }
}
