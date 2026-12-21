//! O controle: silhueta de controle de Xbox, com gatilhos e ombros encaixados no corpo. Botão com
//! comando mostra a habilidade ou o retrato de quem entra, com o nome dele do lado.

use crate::draw::{alpha, art, cap_width, circle_mesh, ease_out, glow, image, lit, mix, paint_cap, paint_icon, pulse, radial, Art, Look, Strip, BASE, FACE_BOTTOM, FACE_TOP, LINE, PULSE_MS, SIDE, STAR, TEXT};
use crate::input::{Btn, Gamepad, Live, PAD_LT, PAD_RT};
use crate::team::Team;
use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use tethys_sync::overlay::pad_name;

pub const PAD_W: f32 = 300.0;

/// (x, topo, base) da ponta esquerda ao meio; a direita é o espelho.
const HALF: [(f32, f32, f32); 13] = [
    (0.0, 126.0, 131.0),
    (2.0, 106.0, 151.0),
    (6.0, 88.0, 167.0),
    (13.0, 71.0, 180.0),
    (22.0, 57.0, 187.0),
    (34.0, 46.0, 189.0),
    (46.0, 39.0, 184.0),
    (58.0, 35.0, 173.0),
    (72.0, 34.0, 162.0),
    (88.0, 35.0, 155.0),
    (106.0, 38.0, 151.0),
    (126.0, 40.0, 150.0),
    (150.0, 40.0, 150.0),
];

/// Nome de botão que tem cor própria no controle de verdade.
fn own_color(name: &str) -> Color32 {
    match name {
        "A" => Color32::from_rgb(0x7A, 0xD0, 0x72),
        "B" => Color32::from_rgb(0xEC, 0x6E, 0x66),
        "X" => Color32::from_rgb(0x6A, 0xA9, 0xF2),
        "Y" => Color32::from_rgb(0xF0, 0xC4, 0x55),
        "Cruz" => Color32::from_rgb(0x92, 0xB4, 0xF2),
        "Círculo" => Color32::from_rgb(0xF0, 0x7C, 0x80),
        "Quadrado" => Color32::from_rgb(0xE6, 0x9E, 0xCC),
        "Triângulo" => Color32::from_rgb(0x66, 0xD2, 0xB4),
        _ => TEXT,
    }
}

pub fn gamepad(p: &Painter, o: Pos2, l: &Live, team: &Team, look: &Look) {
    let (a, now) = (look.a, look.now);
    let accent = look.color(team, l.active);
    let s: Gamepad = l.pad_state;
    let at = |x: f32, y: f32| o + vec2(x, y);
    let name = |i: usize| pad_name(i, l.pad_labels);
    let art_of = |i: usize| l.pad_binds.cmd(i).map_or(Art::None, |c| art(c, l, team, look));
    let body = Strip::smooth(HALF.into_iter().chain(HALF.into_iter().rev().skip(1).map(|(x, t, b)| (PAD_W - x, t, b))).map(|(x, t, b)| (o.x + x, o.y + t, o.y + b)), false);

    // Gatilhos e ombros saem de trás do corpo e seguem a curva dele. O gatilho enche com o quanto
    // está puxado (analógico).
    for (left, trigger, bumper, v) in [(true, PAD_LT, 4usize, s.lt), (false, PAD_RT, 5, s.rt)] {
        let mirror = |x: f32| if left { o.x + x } else { o.x + PAD_W - x };
        // Uma faixa sobre a borda de cima do corpo, com as pontas arredondadas.
        let band = |x0: f32, x1: f32, lift: f32, tall: f32, power: i32| {
            const N: usize = 28;
            let mut rows: Vec<(f32, f32, f32)> = (0..=N)
                .map(|i| {
                    let u = i as f32 / N as f32 * 2.0 - 1.0;
                    let x = mirror((x0 + x1) / 2.0 + u * (x1 - x0) / 2.0);
                    let base = body.at(x).0 - lift;
                    (x, base - tall * (1.0 - u.abs().powi(power)).max(0.0).sqrt(), base)
                })
                .collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            Strip(rows, false)
        };
        let label = |c: Pos2, i: usize, on: f32, size: f32| {
            let ink = mix(TEXT, BASE, on);
            let w = cap_width(p, name(i), size);
            let side = size * 1.65;
            let icon = art_of(i);
            let x = if matches!(icon, Art::None) { c.x - w / 2.0 } else { c.x - (w + 4.0 + side) / 2.0 };
            paint_cap(p, pos2(x + w / 2.0, c.y), name(i), size, alpha(ink, a), alpha(ink, a));
            let ic = pos2(x + w + 4.0 + side / 2.0, c.y);
            match icon {
                Art::Skill(t) => image(p, Rect::from_center_size(ic, Vec2::splat(side)), 0.0, t, alpha(mix(Color32::WHITE, BASE, on), a)),
                Art::Action(g) => paint_icon(p, ic, g, side * 0.8, alpha(ink, a)),
                Art::Face(t, ..) => image(p, Rect::from_center_size(ic, Vec2::splat(side)), side / 2.0, t, alpha(Color32::WHITE, a)),
                Art::None => {}
            }
        };
        let k = v as f32 / 255.0;
        let pulled = |b: &Btn| {
            let k = (now - b.hit) as f32 / PULSE_MS;
            (0.0..1.0).contains(&k).then(|| Stroke::new(2.0, alpha(accent, (1.0 - k) * a)))
        };
        let shape = band(38.0, 96.0, 14.0, 20.0, 4);
        shape.fill(p, |y, _| alpha(mix(FACE_TOP, FACE_BOTTOM, (y - o.y) / 24.0), a));
        if v > 0 {
            band(38.0, 96.0, 14.0, 20.0 * k, 4).fill(p, |_, _| alpha(accent, 0.95 * a));
        }
        shape.outline(p, Stroke::new(1.25, alpha(mix(LINE, accent, k), a)));
        if let Some(st) = pulled(&l.pad[trigger]) {
            shape.outline(p, st);
        }
        label(pos2(mirror(67.0), body.at(mirror(67.0)).0 - 22.5), trigger, if k > 0.55 { 1.0 } else { 0.0 }, 9.5);
        let on = lit(&l.pad[bumper], now);
        let shape = band(24.0, 112.0, -3.0, 15.0, 8);
        shape.fill(p, |_, _| alpha(mix(FACE_TOP, accent, on), a));
        shape.outline(p, Stroke::new(1.25, alpha(mix(LINE, accent, on), a)));
        if let Some(st) = pulled(&l.pad[bumper]) {
            shape.outline(p, st);
        }
        label(pos2(mirror(67.0), body.at(mirror(67.0)).0 - 5.5), bumper, on, 8.5);
    }

    // Corpo: luz em cima, escuro nos cabos.
    body.fill(p, |y, _| alpha(mix(mix(FACE_TOP, STAR, 0.03), SIDE, ((y - o.y - 34.0) / 140.0).clamp(0.0, 1.0)), a));
    body.outline(p, Stroke::new(1.5, alpha(LINE, a)));
    let rim: Vec<Pos2> = body.0.iter().filter(|r| (r.0 - o.x - PAD_W / 2.0).abs() < 124.0).map(|r| pos2(r.0, r.1 + 2.0)).collect();
    p.add(egui::Shape::line(rim, Stroke::new(1.0, alpha(STAR, 0.14 * a))));

    // Meio: o botão central, Exibir e Menu.
    p.circle(at(150.0, 58.0), 9.0, alpha(BASE, 0.7 * a), Stroke::new(1.0, alpha(STAR, 0.16 * a)));
    p.circle_filled(at(150.0, 58.0), 3.5, alpha(STAR, 0.22 * a));
    for (i, x) in [(12usize, 130.0), (13, 170.0)] {
        let b = &l.pad[i];
        let on = lit(b, now);
        let c = at(x, 80.0);
        p.circle(c, 7.5, alpha(mix(BASE, accent, on), 0.9 * a), Stroke::new(1.0, alpha(mix(alpha(STAR, 0.18), accent, on), a)));
        let ink = Stroke::new(1.0, alpha(mix(TEXT, BASE, on), 0.85 * a));
        if i == 12 {
            p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, -1.0), vec2(5.0, 4.0)), 0.0, ink, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + vec2(1.0, 1.0), vec2(5.0, 4.0)), 0.0, ink, egui::StrokeKind::Middle);
        } else {
            for dy in [-2.5, 0.0, 2.5] {
                p.hline(c.x - 3.0..=c.x + 3.0, c.y + dy, ink);
            }
        }
        pulse(p, Rect::from_center_size(c, Vec2::splat(15.0)), CornerRadius::same(8), b, accent, look);
    }

    // Analógicos: a cabeça vai até onde o polegar empurrou; apertar (L3, R3) acende inteira.
    let stick = |c: Pos2, r: f32, x: i16, y: i16, b: &Btn| {
        let on = lit(b, now);
        let v = vec2(x as f32, -(y as f32)) / 32_767.0;
        let push = v.length().min(1.0);
        let live = on.max(push);
        glow(p, Rect::from_center_size(c, Vec2::splat(2.0 * r)), r, accent, 0.4 * live * a);
        p.circle(c, r, alpha(BASE, 0.95 * a), Stroke::new(1.5, alpha(mix(LINE, accent, live), a)));
        let d = c + v.clamp(Vec2::splat(-1.0), Vec2::splat(1.0)) * (r * 0.32);
        let head = r * 0.76;
        radial(p, d, head, alpha(mix(LINE, accent, 0.9 * on), a), alpha(mix(FACE_BOTTOM, accent, 0.7 * on), a));
        p.circle_stroke(d, head - 0.5, Stroke::new(1.0, alpha(mix(alpha(STAR, 0.22), accent, live), a)));
        // O côncavo onde o dedo apoia.
        radial(p, d, head * 0.68, alpha(mix(SIDE, accent, 0.8 * on), a), alpha(mix(FACE_TOP, accent, 0.9 * on), a));
        let k = (now - b.hit) as f32 / PULSE_MS;
        if (0.0..1.0).contains(&k) {
            let e = ease_out(k);
            p.circle_stroke(c, r + 1.0 + 6.0 * e, Stroke::new(1.5, alpha(accent, (1.0 - e) * 0.8 * a)));
        }
    };
    stick(at(68.0, 84.0), 25.0, s.lx, s.ly, &l.pad[6]);
    stick(at(191.0, 121.0), 23.0, s.rx, s.ry, &l.pad[7]);

    // Direcional: uma cruz só, com cada braço acendendo.
    let c = at(110.0, 121.0);
    let (arm, reach) = (18.0, 25.0);
    p.circle_filled(c, reach + 2.0, alpha(BASE, 0.45 * a));
    for v in [vec2(arm, 2.0 * reach), vec2(2.0 * reach, arm)] {
        p.rect(Rect::from_center_size(c, v), 4.0, alpha(FACE_TOP, a), Stroke::new(1.0, alpha(LINE, a)), egui::StrokeKind::Inside);
    }
    p.rect_filled(Rect::from_center_size(c, Vec2::splat(arm - 2.0)), 0.0, alpha(FACE_TOP, a));
    for (i, dir) in [(8usize, vec2(0.0, -1.0)), (9, vec2(0.0, 1.0)), (10, vec2(-1.0, 0.0)), (11, vec2(1.0, 0.0))] {
        let b = &l.pad[i];
        let on = lit(b, now);
        let r = Rect::from_center_size(c + dir * (reach - arm / 2.0 + 0.5), Vec2::splat(arm - 1.0));
        p.rect_filled(r, 4.0, alpha(accent, on * a));
        match art_of(i) {
            Art::Face(t, color, active) => {
                let mut m = egui::Mesh::with_texture(t.id());
                circle_mesh(&mut m, r.shrink(0.5), alpha(mix(Color32::BLACK, Color32::WHITE, if active { 1.0 } else { 0.6 + 0.4 * on }), a));
                p.add(m);
                p.circle_stroke(r.center(), r.width() / 2.0, Stroke::new(1.5, alpha(if active { color } else { mix(LINE, color, on) }, a)));
            }
            Art::Skill(t) => image(p, r.shrink(1.0), 0.0, t, alpha(mix(Color32::WHITE, BASE, on), a)),
            Art::Action(g) => paint_icon(p, r.center(), g, 11.0, alpha(mix(TEXT, BASE, on), a)),
            Art::None => {
                // Uma ponta de seta discreta.
                let tip = r.center() + dir * 4.0;
                let side = vec2(-dir.y, dir.x) * 3.5;
                let back = tip - dir * 5.0;
                p.add(egui::Shape::convex_polygon(vec![tip, back + side, back - side], alpha(mix(LINE, BASE, on), a), Stroke::NONE));
            }
        }
        pulse(p, r, CornerRadius::same(4), b, accent, look);
    }

    // A/B/X/Y em losango: com comando, a habilidade no botão e a letra (na cor dela) por fora.
    let c = at(232.0, 82.0);
    for (i, dir) in [(3usize, vec2(0.0, -1.0)), (2, vec2(-1.0, 0.0)), (1, vec2(1.0, 0.0)), (0, vec2(0.0, 1.0))] {
        let b = &l.pad[i];
        let on = lit(b, now);
        let (q, r) = (c + dir * 22.5, 13.5);
        let own = own_color(name(i));
        glow(p, Rect::from_center_size(q, Vec2::splat(2.0 * r)), r, accent, 0.6 * on * a);
        p.circle_filled(q + vec2(0.0, 1.5), r, alpha(BASE, 0.8 * a));
        radial(p, q, r, alpha(mix(LINE, mix(accent, STAR, 0.4), on), a), alpha(mix(FACE_BOTTOM, accent, on), a));
        p.circle_stroke(q, r - 0.5, Stroke::new(1.0, alpha(mix(alpha(STAR, 0.2), accent, on), a)));
        let ink = mix(Color32::WHITE, BASE, on);
        let icon = art_of(i);
        let plain = matches!(icon, Art::None);
        match icon {
            Art::Skill(t) => image(p, Rect::from_center_size(q, Vec2::splat(20.0)), 0.0, t, alpha(ink, a)),
            Art::Action(g) => paint_icon(p, q, g, 13.0, alpha(ink, a)),
            Art::Face(t, color, _) => {
                image(p, Rect::from_center_size(q, Vec2::splat(2.0 * r - 3.0)), r, t, alpha(Color32::WHITE, a));
                p.circle_stroke(q, r - 0.5, Stroke::new(1.5, alpha(color, a)));
            }
            Art::None => paint_cap(p, q, name(i), 12.5, alpha(mix(own, BASE, on), a), alpha(own, a)),
        }
        if !plain {
            let t = q + dir * (r + 1.0);
            p.circle(t, 6.0, alpha(BASE, 0.96 * a), Stroke::new(1.0, alpha(own, 0.55 * a)));
            paint_cap(p, t, name(i), 8.0, alpha(own, a), alpha(own, a));
        }
        pulse(p, Rect::from_center_size(q, Vec2::splat(2.0 * r)), CornerRadius::same(14), b, accent, look);
    }
}
