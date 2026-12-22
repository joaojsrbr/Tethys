//! O que os desenhos do overlay têm em comum: cores, ícones, letras, brilhos e volumes. As peças
//! ficam em [`crate::keys`] (teclado e mouse), [`crate::pad`] (controle) e [`crate::timeline`].

use crate::input::{def, Btn, Live};
use crate::team::Team;
use egui::{pos2, vec2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use std::sync::Arc;
use tethys_sync::overlay::{Cmd, Config, Tint};

pub use crate::keys::{keyboard, KB_H};
pub use crate::pad::gamepad;

// Cores do TETHYS (theme.rs do app).
pub const BASE: Color32 = Color32::from_rgb(0x09, 0x09, 0x0B);
pub const LINE: Color32 = Color32::from_rgb(0x3F, 0x3F, 0x46);
pub const STAR: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
pub const TEXT: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE7);
pub const MUTED: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xAA);
/// Face das peças em repouso (em cima e embaixo) e a base delas.
pub const FACE_TOP: Color32 = Color32::from_rgb(0x36, 0x36, 0x3D);
pub const FACE_BOTTOM: Color32 = Color32::from_rgb(0x22, 0x22, 0x27);
pub const SIDE: Color32 = Color32::from_rgb(0x12, 0x12, 0x15);

/// Ícones Lucide (o mesmo recorte do app, `theme::icon`).
pub mod icon {
    pub const X: &str = "\u{e1b1}";
    pub const CHECK: &str = "\u{e070}";
    pub const ROTATE: &str = "\u{e14b}";
    pub const MOVE: &str = "\u{e124}";
    pub const PAUSE: &str = "\u{e131}";
    pub const CLOCK: &str = "\u{e08b}";
    pub const EYE_OFF: &str = "\u{e0bf}";
    /// Sem glifo: o ponto da gravação, que os avisos desenham ([`crate::bar::rec_dot`]).
    pub const DOT: &str = "";
    /// Eco (o mesmo da seção Ecos do app), esquiva, pulo e mirar.
    pub const ECHO: &str = "\u{e55f}";
    pub const WIND: &str = "\u{e1af}";
    pub const JUMP: &str = "\u{e078}";
    pub const AIM: &str = "\u{e0b0}";
    /// Ruptura de Sintonia (sem o time escolhido) e a ferramenta de exploração.
    pub const BREAK: &str = "\u{e2b3}";
    pub const TOOL: &str = "\u{e09f}";
    pub const ARROW_UP: &str = "\u{e04e}";
    pub const ARROW_DOWN: &str = "\u{e046}";
    pub const ARROW_LEFT: &str = "\u{e04c}";
    pub const ARROW_RIGHT: &str = "\u{e04d}";
}

/// Pulso do toque (ms).
pub const PULSE_MS: f32 = 240.0;
/// Soltou: a tecla apaga nisso (ms). Toque de 30 ms cabe entre dois quadros e sumiria sem isso.
const AFTERGLOW_MS: f32 = 140.0;

/// Os nomes das fontes são os do app, que usa este desenho na prévia.
pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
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

/// Como tudo aparece neste quadro.
#[derive(Clone, Copy)]
pub struct Look {
    /// Presença (0 = nada, 1 = inteiro).
    pub a: f32,
    pub now: i64,
    /// O que a linha do tempo diz vazia. Sem nada, ela some quando os comandos acabam.
    pub empty: Option<&'static str>,
    /// O mouse, para a linha do tempo contar os tempos do nó embaixo dele.
    pub mouse: Option<Pos2>,
    pub gaps: bool,
    pub back: f32,
    pub key_icons: bool,
    pub tint: Tint,
}

impl Look {
    pub fn new(c: &Config, now: i64, a: f32) -> Look {
        Look { a, now, empty: None, mouse: None, gaps: c.gaps, back: c.back, key_icons: c.key_icons, tint: c.tint }
    }

    pub fn faded(&self, k: f32) -> Look {
        Look { a: self.a * k, ..*self }
    }

    /// A cor de quem está na vaga: a do elemento ou, sem time ou no branco, um cinza claro.
    pub fn color(&self, team: &Team, slot: Option<u8>) -> Color32 {
        match team.slot(slot) {
            Some(s) if self.tint == Tint::Element => s.color,
            _ => Color32::from_rgb(0xC4, 0xC4, 0xCC),
        }
    }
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

pub fn image(p: &Painter, r: Rect, radius: f32, tex: &TextureHandle, tint: Color32) {
    p.add(egui::epaint::RectShape::filled(r, radius, tint).with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
}

// ---------------------------------------------------------------------------
// Volumes
// ---------------------------------------------------------------------------

/// Degradê vertical num retângulo arredondado (o topo um pouco mais claro: a peça tem volume).
pub fn rounded_vgradient(p: &Painter, r: Rect, radius: f32, top: Color32, bottom: Color32) {
    let mut path = Vec::new();
    let n = 10;
    let rad = radius.min(r.height() / 2.0).min(r.width() / 2.0);
    for (cx, cy, from) in [(r.left() + rad, r.top() + rad, 2.0f32), (r.right() - rad, r.top() + rad, 3.0), (r.right() - rad, r.bottom() - rad, 0.0), (r.left() + rad, r.bottom() - rad, 1.0)] {
        for i in 0..=n {
            let a = (from + i as f32 / n as f32) * std::f32::consts::FRAC_PI_2;
            path.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
        }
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

/// Leque com uma cor perto do alto e outra na borda (o volume das peças redondas).
pub fn radial(p: &Painter, c: Pos2, r: f32, inner: Color32, outer: Color32) {
    const N: u32 = 36;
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

/// Luz em volta de uma peça acesa.
pub fn glow(p: &Painter, r: Rect, radius: f32, color: Color32, strength: f32) {
    if strength > 0.02 {
        p.add(egui::epaint::Shadow { offset: [0, 0], blur: 14, spread: 1, color: alpha(color, strength) }.as_shape(r, radius));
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

/// Uma forma livre em fatias: cada uma com a posição e os dois limites. `true`: fatias deitadas
/// (posição em y, limites em x); `false`: em pé (posição em x, limites em y).
pub struct Strip(pub Vec<(f32, f32, f32)>, pub bool);

impl Strip {
    /// Curva suave pelos pontos dados (Catmull-Rom).
    pub fn smooth(points: impl Iterator<Item = (f32, f32, f32)>, rows: bool) -> Strip {
        const STEPS: usize = 6;
        let pts: Vec<_> = points.collect();
        let mut out = Vec::with_capacity(pts.len() * STEPS);
        for i in 0..pts.len() - 1 {
            let g = |k: isize| pts[(i as isize + k).clamp(0, pts.len() as isize - 1) as usize];
            let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
            for s in 0..STEPS {
                let t = s as f32 / STEPS as f32;
                let c = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                out.push((c(p0.0, p1.0, p2.0, p3.0), c(p0.1, p1.1, p2.1, p3.1), c(p0.2, p1.2, p2.2, p3.2)));
            }
        }
        out.push(pts[pts.len() - 1]);
        Strip(out, rows)
    }

    /// Os limites na posição `v`.
    pub fn at(&self, v: f32) -> (f32, f32) {
        let i = self.0.partition_point(|s| s.0 < v).clamp(1, self.0.len() - 1);
        let (a, b) = (self.0[i - 1], self.0[i]);
        let t = ((v - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0);
        (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
    }

    /// O pedaço entre duas posições, com os limites ajustados por `f`.
    pub fn cut(&self, from: f32, to: f32, f: impl Fn(f32, f32) -> (f32, f32)) -> Strip {
        let ends = [from, to].map(|v| (v, self.at(v).0, self.at(v).1));
        let mid = self.0.iter().copied().filter(|s| s.0 > from + 0.01 && s.0 < to - 0.01);
        let all = std::iter::once(ends[0]).chain(mid).chain(std::iter::once(ends[1]));
        let fit = |(v, lo, hi)| {
            let (lo, hi) = f(lo, hi);
            (v, lo, hi)
        };
        Strip(all.map(fit).collect(), self.1)
    }

    fn ends(&self, s: (f32, f32, f32)) -> (Pos2, Pos2) {
        if self.1 {
            (pos2(s.1, s.0), pos2(s.2, s.0))
        } else {
            (pos2(s.0, s.1), pos2(s.0, s.2))
        }
    }

    /// `color(y, x)` em cada ponto da borda.
    pub fn fill(&self, p: &Painter, color: impl Fn(f32, f32) -> Color32) {
        let mut mesh = egui::Mesh::default();
        for s in &self.0 {
            let (a, b) = self.ends(*s);
            mesh.colored_vertex(a, color(a.y, a.x));
            mesh.colored_vertex(b, color(b.y, b.x));
        }
        for i in 0..self.0.len() as u32 - 1 {
            let k = i * 2;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        p.add(mesh);
    }

    /// O contorno; também alisa a beirada da malha.
    pub fn outline(&self, p: &Painter, stroke: Stroke) {
        let mut line: Vec<Pos2> = self.0.iter().map(|s| self.ends(*s).0).chain(self.0.iter().rev().map(|s| self.ends(*s).1)).collect();
        line.dedup_by(|a, b| a.distance(*b) < 0.1);
        p.add(egui::Shape::closed_line(line, stroke));
    }
}

// ---------------------------------------------------------------------------
// O que está escrito nas teclas
// ---------------------------------------------------------------------------

/// Nome que vira desenho: as setas (do teclado e do direcional).
fn arrow(cap: &str) -> Option<&'static str> {
    match cap {
        "Cima" => Some(icon::ARROW_UP),
        "Baixo" => Some(icon::ARROW_DOWN),
        "Esquerda" => Some(icon::ARROW_LEFT),
        "Direita" => Some(icon::ARROW_RIGHT),
        _ => None,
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
fn mouse_glyph(p: &Painter, c: Pos2, h: f32, side: u8, line: Color32, lit: Color32) {
    let w = h * 0.68;
    let body = Rect::from_center_size(c, vec2(w, h));
    let rad = w / 2.0;
    let split = body.top() + h * 0.44;
    let stroke = Stroke::new((h * 0.08).max(1.0), line);
    if side == 2 {
        p.rect_filled(Rect::from_center_size(pos2(c.x, body.top() + h * 0.22), vec2(w * 0.24, h * 0.26)), w * 0.12, lit);
    } else {
        let left = side == 0;
        let (x0, x1) = if left { (body.left(), c.x) } else { (c.x, body.right()) };
        let r = rad as u8;
        let cr = if left { CornerRadius { nw: r, ..Default::default() } } else { CornerRadius { ne: r, ..Default::default() } };
        p.rect_filled(Rect::from_min_max(pos2(x0, body.top()), pos2(x1, split)), cr, lit);
        p.line_segment([pos2(c.x, body.top()), pos2(c.x, split)], stroke);
    }
    p.rect_stroke(body, rad, stroke, egui::StrokeKind::Middle);
    p.line_segment([pos2(body.left(), split), pos2(body.right(), split)], stroke);
}

/// Os quatro símbolos do PlayStation; `false` se o nome não é um deles.
fn ps_symbol(p: &Painter, c: Pos2, r: f32, name: &str, color: Color32) -> bool {
    let s = Stroke::new((r * 0.22).max(1.2), color);
    match name {
        "Cruz" => {
            let d = r * 0.72;
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
            p.line_segment([c + vec2(d, -d), c + vec2(-d, d)], s);
        }
        "Círculo" => {
            p.circle_stroke(c, r * 0.88, s);
        }
        "Quadrado" => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(r * 1.5)), 0.0, s, egui::StrokeKind::Middle);
        }
        "Triângulo" => {
            // O centro do triângulo fica abaixo do meio da altura dele.
            let c = c + vec2(0.0, r * 0.16);
            let pts = [-90.0f32, 30.0, 150.0].map(|a| c + vec2(a.to_radians().cos(), a.to_radians().sin()) * r);
            p.add(egui::Shape::closed_line(pts.to_vec(), s));
        }
        _ => return false,
    }
    true
}

/// Largura do que [`paint_cap`] desenha.
pub fn cap_width(p: &Painter, cap: &str, size: f32) -> f32 {
    if mouse_side(cap).is_some() {
        size * 0.9
    } else if arrow(cap).is_some() || matches!(cap, "Cruz" | "Círculo" | "Quadrado" | "Triângulo") {
        size
    } else {
        p.layout_no_wrap(cap.to_owned(), FontId::new(size, strong()), Color32::PLACEHOLDER).size().x
    }
}

/// O nome da tecla ou do botão, no centro: letra, seta, símbolo do PlayStation ou o mouse com o
/// botão aceso em `lit`.
pub fn paint_cap(p: &Painter, c: Pos2, cap: &str, size: f32, color: Color32, lit: Color32) {
    if let Some(side) = mouse_side(cap) {
        mouse_glyph(p, c, size * 1.3, side, color, lit);
    } else if let Some(a) = arrow(cap) {
        paint_icon(p, c, a, size * 1.1, color);
    } else if !ps_symbol(p, c, size * 0.42, cap, color) {
        let g = p.layout_no_wrap(cap.to_owned(), FontId::new(size, strong()), Color32::PLACEHOLDER);
        p.galley(c - g.size() / 2.0, g, color);
    }
}

/// Tamanho da letra para o nome caber numa peça de largura `w`.
pub fn cap_size(p: &Painter, cap: &str, want: f32, w: f32) -> f32 {
    let at = cap_width(p, cap, want);
    if at > w {
        (want * w / at).max(6.0)
    } else {
        want
    }
}

/// Plaquinha da tecla no canto de uma peça que já mostra um ícone.
pub fn badge(p: &Painter, c: Pos2, cap: &str, color: Color32, a: f32) {
    let size = 8.5;
    let w = (cap_width(p, cap, size) + 7.0).max(14.0);
    let r = Rect::from_center_size(c, vec2(w, 14.0));
    p.rect(r, 5.0, alpha(BASE, 0.94 * a), Stroke::new(1.0, alpha(mix(color, STAR, 0.2), 0.7 * a)), egui::StrokeKind::Inside);
    paint_cap(p, r.center(), cap, size, alpha(TEXT, a), alpha(mix(color, STAR, 0.4), a));
}

// ---------------------------------------------------------------------------
// Apertar
// ---------------------------------------------------------------------------

/// Quanto o comando está aceso: 1 apertado, e apagando logo depois de soltar.
pub fn lit(b: &Btn, now: i64) -> f32 {
    if b.since.is_some() {
        1.0
    } else {
        1.0 - ease_out((now - b.up) as f32 / AFTERGLOW_MS)
    }
}

/// Pulso do toque: anel que sai da borda e some (o instante em que o dedo desceu).
pub fn pulse(p: &Painter, r: Rect, radius: CornerRadius, b: &Btn, color: Color32, look: &Look) {
    let k = (look.now - b.hit) as f32 / PULSE_MS;
    if (0.0..1.0).contains(&k) {
        let e = ease_out(k);
        p.rect_stroke(r.expand(1.0 + 6.0 * e), radius, Stroke::new(1.5, alpha(color, (1.0 - e) * 0.8 * look.a)), egui::StrokeKind::Outside);
    }
}

/// Segurando: a base da peça enche em 1 s.
pub fn hold_bar(p: &Painter, r: Rect, b: &Btn, look: &Look) {
    if let Some(s) = b.since.filter(|s| look.now - s >= 120) {
        let k = ((look.now - s) as f32 / 1_000.0).clamp(0.0, 1.0);
        let bar = Rect::from_min_size(pos2(r.left() + 5.0, r.bottom() - 4.0), vec2((r.width() - 10.0) * k, 2.0));
        p.rect_filled(bar, 1.0, alpha(BASE, 0.85 * look.a));
    }
}

/// O que a peça mostra além do nome dela.
pub enum Art<'a> {
    None,
    /// O ícone da habilidade de quem está em campo.
    Skill(&'a TextureHandle),
    /// O ícone da ação (eco, mirar).
    Action(&'static str),
    /// O retrato de quem entra; `true` se já está em campo.
    Face(&'a TextureHandle, Color32, bool),
}

pub fn art<'a>(c: Cmd, l: &Live, team: &'a Team, look: &Look) -> Art<'a> {
    if !look.key_icons {
        return Art::None;
    }
    let d = def(c);
    if let Some((t, s)) = d.switch.and_then(|s| Some((team.slot(Some(s))?.avatar.as_ref()?, s))) {
        Art::Face(t, look.color(team, Some(s)), l.active == Some(s))
    } else if let Some(t) = team.icon(l.active, d.skill) {
        Art::Skill(t)
    } else {
        d.icon.map_or(Art::None, Art::Action)
    }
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
    let kb = crate::keys::width(mouse);
    match shown {
        Shown::Keys => kb,
        Shown::Pad => crate::pad::PAD_W,
        Shown::Both => kb.max(crate::pad::PAD_W),
    }
}
