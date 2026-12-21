//! O teclado e o mouse. As teclas ficam no lugar físico delas (a mão já sabe onde olhar): as dos
//! comandos inteiras, as vizinhas só insinuadas, sumindo para a direita, onde o teclado continua.

use crate::draw::{alpha, art, badge, cap_size, glow, hold_bar, image, lit, mix, paint_cap, paint_icon, pulse, rounded_vgradient, smoothstep, Art, Look, Strip, BASE, FACE_BOTTOM, FACE_TOP, LINE, SIDE, STAR, TEXT};
use crate::input::{Btn, Live};
use crate::team::Team;
use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use tethys_sync::overlay::{Binds, Cmd};

/// O passo entre teclas e o espaço entre elas.
const STEP: f32 = 37.0;
const GAP: f32 = 3.0;
const RADIUS: f32 = 7.0;
/// O teclado (5 fileiras de até 7 teclas) e o mouse ao lado.
pub const KB_W: f32 = 7.0 * STEP - GAP;
pub const KB_H: f32 = 190.0;
const MOUSE: Vec2 = vec2(84.0, 142.0);
const MOUSE_GAP: f32 = 18.0;

pub fn width(mouse: bool) -> f32 {
    KB_W + if mouse { MOUSE_GAP + MOUSE.x } else { 0.0 }
}

/// A metade esquerda do teclado: código, coluna, fileira e largura (em teclas).
const KEYS: [(u16, f32, f32, f32); 30] = [
    (0xC0, 0.0, 0.0, 1.0),
    (0x31, 1.0, 0.0, 1.0),
    (0x32, 2.0, 0.0, 1.0),
    (0x33, 3.0, 0.0, 1.0),
    (0x34, 4.0, 0.0, 1.0),
    (0x35, 5.0, 0.0, 1.0),
    (0x36, 6.0, 0.0, 1.0),
    (0x09, 0.0, 1.0, 1.5),
    (0x51, 1.5, 1.0, 1.0),
    (0x57, 2.5, 1.0, 1.0),
    (0x45, 3.5, 1.0, 1.0),
    (0x52, 4.5, 1.0, 1.0),
    (0x54, 5.5, 1.0, 1.0),
    (0x14, 0.0, 2.0, 1.75),
    (0x41, 1.75, 2.0, 1.0),
    (0x53, 2.75, 2.0, 1.0),
    (0x44, 3.75, 2.0, 1.0),
    (0x46, 4.75, 2.0, 1.0),
    (0x47, 5.75, 2.0, 1.0),
    (0xA0, 0.0, 3.0, 2.25),
    (0x5A, 2.25, 3.0, 1.0),
    (0x58, 3.25, 3.0, 1.0),
    (0x43, 4.25, 3.0, 1.0),
    (0x56, 5.25, 3.0, 1.0),
    (0xA2, 0.0, 4.0, 1.25),
    (0x5B, 1.25, 4.0, 1.25),
    (0xA4, 2.5, 4.0, 1.25),
    (0x20, 3.75, 4.0, 3.25),
    // Só para a fileira não acabar no meio.
    (0, 6.5, 1.0, 0.5),
    (0, 6.25, 3.0, 0.75),
];

/// Os botões que o desenho do mouse tem.
fn on_mouse(vk: u16) -> bool {
    matches!(vk, 1 | 2 | 4 | 5 | 6)
}

/// Qual comando acende em cada tecla de [`KEYS`]. Tecla que fica fora deste pedaço do teclado
/// (setas, teclado numérico) ocupa uma vizinha livre, com o nome dela.
fn commands(b: &Binds) -> [Option<Cmd>; KEYS.len()] {
    let mut out = [None; KEYS.len()];
    let mut away = Vec::new();
    for c in Cmd::ALL {
        let vk = b.get(c);
        if vk == 0 || on_mouse(vk) {
            continue;
        }
        match KEYS.iter().position(|k| k.0 == vk) {
            // Duas funções na mesma tecla: vale a primeira.
            Some(i) => out[i] = out[i].or(Some(c)),
            None if !away.iter().any(|o| b.get(*o) == vk) => away.push(c),
            None => {}
        }
    }
    // As livres mais à direita primeiro: é para lá que o resto do teclado está.
    let mut free: Vec<usize> = (0..KEYS.len()).filter(|i| out[*i].is_none() && KEYS[*i].0 != 0 && KEYS[*i].3 == 1.0).collect();
    free.sort_by(|a, b| KEYS[*b].1.total_cmp(&KEYS[*a].1));
    for (c, i) in away.into_iter().zip(free) {
        out[i] = Some(c);
    }
    out
}

/// Vizinha sem comando: só a forma dela.
fn ghost(p: &Painter, r: Rect, a: f32) {
    p.rect(r, RADIUS, alpha(BASE, 0.26 * a), Stroke::new(1.0, alpha(STAR, 0.06 * a)), egui::StrokeKind::Inside);
}

/// Tecla de perfil alto: a base escura e, por cima, a face (menor) que afunda ao apertar e acende
/// na cor de quem está em campo.
#[allow(clippy::too_many_arguments)]
fn key(p: &Painter, r: Rect, cap: &str, art: Art, quiet: bool, b: &Btn, accent: Color32, look: &Look) {
    let on = lit(b, look.now);
    // As de andar ficam um pouco mais apagadas: a rotação é que importa.
    let a = look.a * if quiet { 0.72 + 0.28 * on } else { 1.0 };
    glow(p, r, RADIUS, accent, 0.55 * on * a);
    p.rect(r, RADIUS, alpha(mix(SIDE, mix(accent, BASE, 0.5), on), 0.95 * a), Stroke::new(1.0, alpha(mix(alpha(STAR, 0.10), accent, on), a)), egui::StrokeKind::Inside);
    let f = Rect::from_min_max(r.min + vec2(2.5, 1.5), r.max - vec2(2.5, 5.0)).translate(vec2(0.0, 2.5 * on));
    let fr = RADIUS - 1.5;
    rounded_vgradient(p, f, fr, alpha(mix(FACE_TOP, mix(accent, STAR, 0.45), on), a), alpha(mix(FACE_BOTTOM, accent, on), a));
    // A luz de cima na quina da face.
    p.hline(f.left() + fr..=f.right() - fr, f.top() + 0.5, Stroke::new(1.0, alpha(STAR, (0.16 + 0.3 * on) * a)));
    let ink = mix(TEXT, BASE, on);
    // Com desenho dentro, o nome da tecla vai para a plaquinha no canto.
    let corner = |color| badge(p, r.right_bottom() - vec2(7.0, 6.0), cap, color, a);
    match art {
        Art::Face(tex, color, active) => {
            // Quem está em campo aparece inteiro; os outros, apagados até entrar.
            let k = if active { 1.0f32 } else { 0.5 + 0.5 * on };
            let whole = r.shrink(1.5);
            if active {
                glow(p, r, RADIUS, color, 0.4 * a);
            }
            image(p, whole, RADIUS - 1.0, tex, alpha(mix(Color32::BLACK, Color32::WHITE, k), a));
            let edge = if active { color } else { mix(alpha(STAR, 0.18), color, on) };
            p.rect_stroke(r, RADIUS, Stroke::new(if active { 2.0 } else { 1.0 }, alpha(edge, a)), egui::StrokeKind::Inside);
            corner(color);
            pulse(p, r, CornerRadius::same(RADIUS as u8), b, color, look);
            return;
        }
        Art::Skill(tex) => {
            image(p, Rect::from_center_size(f.center() - vec2(1.0, 0.0), Vec2::splat(f.height() * 0.92)), 0.0, tex, alpha(mix(Color32::WHITE, BASE, on), a));
            corner(LINE);
        }
        // Nas teclas largas (Shift, Espaço) cabem o ícone e o nome lado a lado.
        Art::Action(i) if r.width() > 60.0 => {
            let size = cap_size(p, cap, 12.0, f.width() - 34.0);
            let w = crate::draw::cap_width(p, cap, size);
            let x = f.center().x - (14.0 + 6.0 + w) / 2.0;
            paint_icon(p, pos2(x + 7.0, f.center().y), i, 14.0, alpha(ink, 0.85 * a));
            paint_cap(p, pos2(x + 20.0 + w / 2.0, f.center().y), cap, size, alpha(ink, a), alpha(ink, a));
        }
        Art::Action(i) => {
            paint_icon(p, f.center() - vec2(1.0, 1.0), i, 16.0, alpha(ink, a));
            corner(LINE);
        }
        Art::None => paint_cap(p, f.center(), cap, cap_size(p, cap, 13.0, f.width() - 8.0), alpha(ink, a), alpha(mix(accent, ink, on), a)),
    }
    hold_bar(p, f, b, look);
    pulse(p, r, CornerRadius::same(RADIUS as u8), b, accent, look);
}

pub fn keyboard(p: &Painter, o: Pos2, l: &Live, team: &Team, mouse: bool, look: &Look) {
    let accent = look.color(team, l.active);
    let cmds = commands(&l.binds);
    let rect = |(_, col, row, w): (u16, f32, f32, f32)| Rect::from_min_size(o + vec2(col * STEP, row * STEP + 2.0), vec2(w * STEP - GAP, STEP - GAP));
    for (k, _) in KEYS.iter().zip(&cmds).filter(|x| x.1.is_none()) {
        ghost(p, rect(*k), look.a * (1.0 - 0.85 * smoothstep(4.0, 7.2, k.1 + k.3)));
    }
    for (k, c) in KEYS.iter().zip(&cmds) {
        if let Some(c) = *c {
            let quiet = matches!(c, Cmd::Up | Cmd::Left | Cmd::Down | Cmd::Right);
            key(p, rect(*k), l.cap(c), art(c, l, team, look), quiet, l.cmd(c), accent, look);
        }
    }
    if mouse {
        mouse_body(p, Rect::from_min_size(o + vec2(KB_W + MOUSE_GAP, (KB_H - MOUSE.y) / 2.0), MOUSE), l, team, accent, look);
    }
}

/// A silhueta do mouse, de cima para baixo: altura e meia largura (frações).
const BODY: [(f32, f32); 13] = [(0.0, 0.40), (0.015, 0.58), (0.06, 0.77), (0.15, 0.89), (0.30, 0.93), (0.46, 0.89), (0.60, 0.92), (0.72, 0.96), (0.83, 0.90), (0.915, 0.73), (0.965, 0.52), (0.99, 0.30), (1.0, 0.12)];

/// O mouse: os dois botões, a roda e os dois laterais. Cada um mostra o comando que está nele.
fn mouse_body(p: &Painter, r: Rect, l: &Live, team: &Team, accent: Color32, look: &Look) {
    let a = look.a;
    let (cx, half) = (r.center().x, r.width() / 2.0);
    let body = Strip::smooth(BODY.iter().map(|(t, w)| (r.top() + t * r.height(), cx - w * half, cx + w * half)), true);
    let at = |vk: u16| Cmd::ALL.into_iter().find(|c| l.binds.get(*c) == vk);
    let none = Btn::default();
    let btn = |vk: u16| at(vk).map_or(&none, |c| l.cmd(c));
    // Laterais (M4 em cima, M5 embaixo): saem um pouco da borda, por baixo do corpo.
    for (vk, t) in [(5u16, 0.44), (6, 0.585)] {
        let on = lit(btn(vk), look.now);
        let side = Rect::from_min_size(pos2(r.left() - 1.5, r.top() + t * r.height()), vec2(12.0, 0.125 * r.height()));
        glow(p, side, 4.0, accent, 0.5 * on * a);
        p.rect(side, 4.0, alpha(mix(FACE_TOP, accent, on), a), Stroke::new(1.0, alpha(mix(alpha(STAR, 0.2), accent, on), a)), egui::StrokeKind::Inside);
    }
    body.fill(p, |y, _| alpha(mix(FACE_TOP, SIDE, smoothstep(r.top(), r.bottom() + 20.0, y)), 0.97 * a));
    let split = r.top() + r.height() * 0.45;
    for (vk, left) in [(1u16, true), (2, false)] {
        let b = btn(vk);
        let on = lit(b, look.now);
        let part = body.cut(r.top(), split, |lo, hi| if left { (lo + 2.0, (cx - 1.2).max(lo + 2.0)) } else { ((cx + 1.2).min(hi - 2.0), hi - 2.0) });
        part.fill(p, |y, _| alpha(mix(mix(FACE_TOP, STAR, 0.07), mix(accent, STAR, 0.35 * (1.0 - (y - r.top()) / (split - r.top()))), on), 0.97 * a));
        let c = pos2(cx + if left { -0.47 } else { 0.47 } * half, r.top() + r.height() * 0.27);
        let ink = alpha(mix(Color32::WHITE, BASE, on), a);
        match at(vk).map(|c| art(c, l, team, look)) {
            Some(Art::Skill(t)) => image(p, Rect::from_center_size(c, Vec2::splat(25.0)), 0.0, t, ink),
            Some(Art::Action(i)) => paint_icon(p, c, i, 16.0, ink),
            _ => {}
        }
        // Segurando: a barra enche na base do botão.
        hold_bar(p, Rect::from_center_size(pos2(c.x, split - 8.0), vec2(half * 0.75, 12.0)), b, look);
        let k = (look.now - b.hit) as f32 / crate::draw::PULSE_MS;
        if (0.0..1.0).contains(&k) {
            part.outline(p, Stroke::new(2.0, alpha(accent, (1.0 - k) * a)));
        }
    }
    let seam = Stroke::new(1.5, alpha(BASE, 0.85 * a));
    let (lo, hi) = body.at(split);
    p.hline(lo + 1.0..=hi - 1.0, split + 0.5, seam);
    p.vline(cx, r.top() + 1.0..=split, seam);
    body.outline(p, Stroke::new(1.5, alpha(LINE, 0.95 * a)));
    // Roda (botão do meio), com as ranhuras.
    let on = lit(btn(4), look.now);
    let wheel = Rect::from_center_size(pos2(cx, r.top() + r.height() * 0.23), vec2(11.0, 27.0));
    p.rect_filled(wheel.expand(2.0), 7.5, alpha(BASE, 0.95 * a));
    glow(p, wheel, 5.5, accent, 0.6 * on * a);
    rounded_vgradient(p, wheel, 5.5, alpha(mix(LINE, accent, on), a), alpha(mix(FACE_BOTTOM, accent, on), a));
    for i in -2..=2 {
        p.hline(wheel.left() + 2.5..=wheel.right() - 2.5, wheel.center().y + i as f32 * 4.0, Stroke::new(1.0, alpha(BASE, 0.7 * a)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_comando_tem_a_sua_tecla() {
        let mut b = Binds::default();
        let shown = |b: &Binds| commands(b).into_iter().flatten().count();
        // Do padrão, só o que está no mouse e a tecla extra (vazia) ficam de fora do teclado.
        assert_eq!(shown(&b), Cmd::N - 4);
        let at = |b: &Binds, c: Cmd| commands(b).iter().position(|x| *x == Some(c)).map(|i| KEYS[i].0);
        assert_eq!((at(&b, Cmd::Break), at(&b, Cmd::Evade)), (Some(0x46), Some(0xA0)));
        // Longe da metade esquerda: ocupa uma vizinha livre, sem tirar ninguém do lugar.
        b.set(Cmd::Attack, 0x25);
        b.set(Cmd::Extra, 0x61);
        assert_eq!(shown(&b), Cmd::N - 2);
        assert!(at(&b, Cmd::Attack).is_some() && at(&b, Cmd::Attack) != at(&b, Cmd::Extra));
        b.set(Cmd::Echo, 0);
        assert_eq!(at(&b, Cmd::Echo), None);
    }

    #[test]
    fn as_teclas_nao_se_sobrepoem() {
        for (i, x) in KEYS.iter().enumerate() {
            assert!((x.1 + x.3) * STEP - GAP <= KB_W + 0.1);
            assert!((x.2 + 1.0) * STEP + 2.0 <= KB_H);
            for y in &KEYS[i + 1..] {
                assert!(x.2 != y.2 || x.1 + x.3 <= y.1 + 0.01 || y.1 + y.3 <= x.1 + 0.01);
            }
        }
    }
}
