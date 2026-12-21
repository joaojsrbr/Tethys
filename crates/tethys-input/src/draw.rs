//! Desenho do overlay: as cores, os ícones e as teclas acendendo. A linha do tempo fica em
//! [`crate::timeline`].

use crate::input::{pad_index, Btn, Live, KEYS, PAD_LT, PAD_RT};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use std::sync::Arc;

// Cores do TETHYS (theme.rs do app).
pub const BASE: Color32 = Color32::from_rgb(0x09, 0x09, 0x0B);
pub const LINE: Color32 = Color32::from_rgb(0x3F, 0x3F, 0x46);
pub const STAR: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
pub const TEXT: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE7);
pub const MUTED: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xAA);

/// Ícones Lucide (o mesmo recorte do app, `theme::icon`).
pub mod icon {
    pub const X: &str = "\u{e1b1}";
    pub const CHECK: &str = "\u{e070}";
    pub const ROTATE: &str = "\u{e14b}";
    pub const MOVE: &str = "\u{e124}";
    pub const ARROW_UP: &str = "\u{e04e}";
    pub const ARROW_DOWN: &str = "\u{e046}";
    pub const ARROW_LEFT: &str = "\u{e04c}";
    pub const ARROW_RIGHT: &str = "\u{e04d}";
}

/// Pulso do toque (ms).
pub const PULSE_MS: f32 = 240.0;
/// Soltou: a tecla apaga nisso (ms). Toque de 30 ms cabe entre dois quadros e sumiria sem isso.
const AFTERGLOW_MS: f32 = 140.0;

/// Tamanho de uma tecla e o passo entre teclas.
const U: f32 = 34.0;
const STEP: f32 = 39.0;
/// Área do teclado (4 fileiras, até a ponta do Espaço) e do mouse ao lado.
pub const KB_W: f32 = 5.0 * STEP - 5.0;
pub const KB_H: f32 = 4.0 * STEP - 5.0;
const MOUSE_W: f32 = 62.0;
const MOUSE_GAP: f32 = 16.0;
pub const PAD_W: f32 = 270.0;
pub fn strong() -> FontFamily {
    FontFamily::Name("inter-semibold".into())
}

pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../tethys-app/assets/fonts/Inter-Regular.ttf"))));
    f.font_data.insert("inter-semibold".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../tethys-app/assets/fonts/Inter-SemiBold.ttf"))));
    f.font_data.insert("lucide".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../tethys-app/assets/icons/lucide-subset.ttf"))));
    f.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    f.families.insert(strong(), vec!["inter-semibold".into(), "inter".into()]);
    f.families.insert(icons(), vec!["lucide".into(), "inter".into()]);
    ctx.set_fonts(f);
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * a) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ícone Lucide com a tinta no centro (o Lucide centra no quadrado de 1 em, não na linha),
/// alinhado ao pixel.
pub fn paint_icon(p: &Painter, center: Pos2, glyph: &str, size: f32, color: Color32) {
    let g = p.layout_no_wrap(glyph.to_owned(), FontId::new(size, icons()), color);
    let half = match g.rows.first().and_then(|r| r.row.glyphs.first()) {
        Some(gl) => vec2(gl.pos.x + gl.advance_width / 2.0, gl.pos.y - size / 2.0),
        None => g.size() / 2.0,
    };
    let ppp = p.pixels_per_point();
    let pos = center - half;
    p.galley(pos2((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp), g, color);
}

/// Degradê vertical num retângulo arredondado (o topo um pouco mais claro: a peça tem volume).
fn rounded_vgradient(p: &Painter, r: Rect, radius: f32, top: Color32, bottom: Color32) {
    // Faixas horizontais finas recortadas pelo arredondado: simples e sem serrilhado visível.
    let mut path = Vec::new();
    let n = 10;
    let rad = radius.min(r.height() / 2.0).min(r.width() / 2.0);
    for i in 0..=n {
        let a = std::f32::consts::PI + i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        path.push(pos2(r.left() + rad + rad * a.cos(), r.top() + rad + rad * a.sin()));
    }
    for i in 0..=n {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        path.push(pos2(r.right() - rad + rad * a.cos(), r.top() + rad + rad * a.sin()));
    }
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        path.push(pos2(r.right() - rad + rad * a.cos(), r.bottom() - rad + rad * a.sin()));
    }
    for i in 0..=n {
        let a = std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
        path.push(pos2(r.left() + rad + rad * a.cos(), r.bottom() - rad + rad * a.sin()));
    }
    let mut mesh = egui::Mesh::default();
    let c = r.center();
    let col = |y: f32| mix(top, bottom, (y - r.top()) / r.height().max(1.0));
    mesh.colored_vertex(c, col(c.y));
    for q in &path {
        mesh.colored_vertex(*q, col(q.y));
    }
    let n = path.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(mesh);
}

// ---------------------------------------------------------------------------
// Medidas
// ---------------------------------------------------------------------------

/// Qual esquema aparece agora.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Keys,
    Pad,
    /// Troca sozinho com o último usado: o espaço é o do maior dos dois.
    Both,
}

pub fn diagram_w(shown: Shown, mouse: bool) -> f32 {
    let kb = KB_W + if mouse { MOUSE_GAP + MOUSE_W } else { 0.0 };
    match shown {
        Shown::Keys => kb,
        Shown::Pad => PAD_W,
        Shown::Both => kb.max(PAD_W),
    }
}

// ---------------------------------------------------------------------------
// Teclas
// ---------------------------------------------------------------------------

/// Quanto o comando está aceso: 1 apertado, e apagando logo depois de soltar.
fn lit(b: &Btn, now: i64) -> f32 {
    if b.since.is_some() {
        1.0
    } else {
        1.0 - ease_out((now - b.up) as f32 / AFTERGLOW_MS)
    }
}

/// Pulso do toque: anel que sai da borda e some (o instante em que o dedo desceu).
fn pulse(p: &Painter, r: Rect, radius: CornerRadius, b: &Btn, now: i64, color: Color32, a: f32) {
    let k = (now - b.hit) as f32 / PULSE_MS;
    if !(0.0..1.0).contains(&k) {
        return;
    }
    let e = ease_out(k);
    p.rect_stroke(r.expand(1.0 + 6.0 * e), radius, Stroke::new(1.5, alpha(color, (1.0 - e) * 0.8 * a)), egui::StrokeKind::Outside);
}

/// Segurando: a base da tecla enche em 1 s (o mesmo tempo do jogo para "segurar").
fn hold_bar(p: &Painter, r: Rect, b: &Btn, now: i64) {
    if let Some(s) = b.since {
        let k = ((now - s) as f32 / 1_000.0).clamp(0.0, 1.0);
        if now - s >= 120 {
            let bar = Rect::from_min_size(pos2(r.left() + 5.0, r.bottom() - 4.5), vec2((r.width() - 10.0) * k, 2.0));
            p.rect_filled(bar, 1.0, alpha(BASE, 0.85));
        }
    }
}

/// Tecla: legenda no canto superior esquerdo, como nas teclas de verdade. Acesa, ganha a cor de
/// quem está em campo.
fn keycap(p: &Painter, r: Rect, cap: &str, b: &Btn, now: i64, accent: Color32, a: f32) {
    let on = lit(b, now);
    let r = r.translate(vec2(0.0, 1.5 * on));
    let rest_top = alpha(mix(BASE, LINE, 0.35), 0.82 * a);
    let rest_bottom = alpha(BASE, 0.82 * a);
    rounded_vgradient(p, r, 7.0, mix(rest_top, alpha(mix(accent, STAR, 0.35), a), on), mix(rest_bottom, alpha(accent, 0.95 * a), on));
    p.rect_stroke(r, 7.0, Stroke::new(1.0, alpha(mix(alpha(STAR, 0.14), accent, on), a)), egui::StrokeKind::Inside);
    let size = if cap.chars().count() > 1 { 10.5 } else { 13.0 };
    p.text(r.left_top() + vec2(7.0, 5.0), Align2::LEFT_TOP, cap, FontId::new(size, strong()), alpha(mix(TEXT, BASE, on), a));
    hold_bar(p, r, b, now);
    pulse(p, r, CornerRadius::same(7), b, now, accent, a);
}

pub fn keyboard(p: &Painter, o: Pos2, l: &Live, mouse: bool, accent: Color32, now: i64, a: f32) {
    for (i, d) in KEYS.iter().enumerate() {
        let r = Rect::from_min_size(o + vec2(d.col * STEP, d.row * STEP), vec2(d.w * STEP - 5.0, U));
        keycap(p, r, d.cap, &l.keys[i], now, accent, a);
    }
    if !mouse {
        return;
    }
    // Mouse: corpo com os dois botões no alto e a roda no meio, na altura das fileiras 1–3.
    let body = Rect::from_min_size(o + vec2(KB_W + MOUSE_GAP, STEP - 4.0), vec2(MOUSE_W, 3.0 * STEP - 1.0));
    let split = body.top() + body.height() * 0.44;
    let rad = MOUSE_W / 2.0;
    rounded_vgradient(p, body, rad, alpha(mix(BASE, LINE, 0.35), 0.82 * a), alpha(BASE, 0.82 * a));
    p.rect_stroke(body, CornerRadius::same(rad as u8), Stroke::new(1.0, alpha(STAR, 0.14 * a)), egui::StrokeKind::Inside);
    for (i, left) in [(0usize, true), (1, false)] {
        let b = &l.mouse[i];
        let on = lit(b, now);
        let x0 = if left { body.left() } else { body.center().x };
        let r = Rect::from_min_max(pos2(x0, body.top()), pos2(x0 + MOUSE_W / 2.0, split)).shrink(2.5);
        let big = (rad - 2.5) as u8;
        let cr = if left { CornerRadius { nw: big, ne: 3, sw: 3, se: 3 } } else { CornerRadius { nw: 3, ne: big, sw: 3, se: 3 } };
        p.rect_filled(r, cr, alpha(accent, 0.95 * on * a));
        hold_bar(p, r, b, now);
        pulse(p, r, cr, b, now, accent, a);
    }
    p.vline(body.center().x, body.top() + 2.0..=split, Stroke::new(1.0, alpha(STAR, 0.12 * a)));
    p.hline(body.left() + 2.0..=body.right() - 2.0, split, Stroke::new(1.0, alpha(STAR, 0.12 * a)));
    // Roda (botão do meio).
    let wheel = Rect::from_center_size(pos2(body.center().x, body.top() + body.height() * 0.24), vec2(8.0, 18.0));
    let on = lit(&l.mouse[2], now);
    p.rect(wheel, 4.0, mix(alpha(BASE, a), alpha(accent, a), on), Stroke::new(1.0, alpha(mix(LINE, accent, on), a)), egui::StrokeKind::Inside);
}

/// Controle no formato de um controle de Xbox, numa caixa de 270 × 151: gatilhos e ombros no
/// alto, analógico esquerdo e A/B/X/Y na altura do meio, direcional e analógico direito embaixo.
pub fn gamepad(p: &Painter, o: Pos2, l: &Live, accent: Color32, now: i64, a: f32) {
    let s = l.pad_state;
    let at = |x: f32, y: f32| o + vec2(x, y);
    let rest = alpha(BASE, 0.8 * a);
    let face = |r: Rect, radius: f32, name: &str, b: &Btn, size: f32| {
        let on = lit(b, now);
        p.rect(r, radius, mix(rest, alpha(accent, 0.95 * a), on), Stroke::new(1.0, alpha(mix(alpha(STAR, 0.16), accent, on), a)), egui::StrokeKind::Inside);
        if !name.is_empty() {
            p.text(r.center(), Align2::CENTER_CENTER, name, FontId::new(size, strong()), alpha(mix(TEXT, BASE, on), a));
        }
        pulse(p, r, CornerRadius::same(radius as u8), b, now, accent, a);
    };
    let btn = |name: &str| &l.pad[pad_index(name)];
    // Gatilhos: enchem com o quanto estão puxados (analógico).
    for (x, v, i, name) in [(10.0, s.lt, PAD_LT, "LT"), (PAD_W - 70.0, s.rt, PAD_RT, "RT")] {
        let r = Rect::from_min_size(at(x, 0.0), vec2(60.0, 14.0));
        let k = v as f32 / 255.0;
        p.rect(r, 7.0, rest, Stroke::new(1.0, alpha(mix(alpha(STAR, 0.16), accent, k), a)), egui::StrokeKind::Inside);
        if v > 0 {
            p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * k).max(r.height()), r.height())), 7.0, alpha(accent, 0.9 * a));
        }
        p.text(r.center(), Align2::CENTER_CENTER, name, FontId::new(9.5, strong()), alpha(if k > 0.55 { BASE } else { TEXT }, a));
        pulse(p, r, CornerRadius::same(7), &l.pad[i], now, accent, a);
    }
    face(Rect::from_min_size(at(10.0, 20.0), vec2(60.0, 14.0)), 7.0, "LB", btn("LB"), 9.5);
    face(Rect::from_min_size(at(PAD_W - 70.0, 20.0), vec2(60.0, 14.0)), 7.0, "RB", btn("RB"), 9.5);
    face(Rect::from_center_size(at(121.0, 60.0), vec2(20.0, 11.0)), 5.5, "", btn("Exibir"), 9.0);
    face(Rect::from_center_size(at(149.0, 60.0), vec2(20.0, 11.0)), 5.5, "", btn("Menu"), 9.0);
    // Analógicos: o ponto vai até onde o polegar empurrou.
    let stick = |c: Pos2, r: f32, x: i16, y: i16, b: &Btn| {
        let on = lit(b, now);
        p.circle(c, r, rest, Stroke::new(1.0, alpha(mix(alpha(STAR, 0.16), accent, on), a)));
        let v = vec2(x as f32 / 32_767.0, -(y as f32) / 32_767.0);
        let knob = r * 0.4;
        let d = c + v.clamp(Vec2::splat(-1.0), Vec2::splat(1.0)) * (r - knob - 1.0);
        let push = v.length().min(1.0);
        p.line_segment([c, d], Stroke::new(1.0, alpha(accent, 0.45 * push * a)));
        p.circle(d, knob, mix(alpha(MUTED, 0.45 * a), alpha(accent, 0.95 * a), on.max(push)), Stroke::NONE);
        let k = (now - b.hit) as f32 / PULSE_MS;
        if (0.0..1.0).contains(&k) {
            let e = ease_out(k);
            p.circle_stroke(c, r + 1.0 + 6.0 * e, Stroke::new(1.5, alpha(accent, (1.0 - e) * 0.8 * a)));
        }
    };
    stick(at(52.0, 76.0), 22.0, s.lx, s.ly, btn("L3"));
    stick(at(172.0, 122.0), 20.0, s.rx, s.ry, btn("R3"));
    // A/B/X/Y em losango.
    let c = at(218.0, 76.0);
    for (name, dx, dy) in [("Y", 0.0, -21.0), ("X", -21.0, 0.0), ("B", 21.0, 0.0), ("A", 0.0, 21.0)] {
        face(Rect::from_center_size(c + vec2(dx, dy), Vec2::splat(22.0)), 11.0, name, btn(name), 11.0);
    }
    // Direcional em cruz.
    let c = at(100.0, 122.0);
    for (name, dx, dy, w, h) in [("Cima", 0.0, -13.0, 12.0, 14.0), ("Baixo", 0.0, 13.0, 12.0, 14.0), ("Esquerda", -13.0, 0.0, 14.0, 12.0), ("Direita", 13.0, 0.0, 14.0, 12.0)] {
        face(Rect::from_center_size(c + vec2(dx, dy), vec2(w, h)), 3.0, "", btn(name), 9.0);
    }
}

/// Retrato redondo: um leque de triângulos com a textura recortada em círculo.
pub fn circle_mesh(mesh: &mut egui::Mesh, r: Rect, color: Color32) {
    const N: u32 = 32;
    let c = r.center();
    let rad = r.width() / 2.0;
    mesh.vertices.push(egui::epaint::Vertex { pos: c, uv: pos2(0.5, 0.5), color });
    for i in 0..=N {
        let ang = i as f32 / N as f32 * std::f32::consts::TAU;
        let d = vec2(ang.cos(), ang.sin());
        mesh.vertices.push(egui::epaint::Vertex { pos: c + d * rad, uv: pos2(0.5 + d.x / 2.0, 0.5 + d.y / 2.0), color });
    }
    for i in 1..=N {
        mesh.add_triangle(0, i, i + 1);
    }
}
