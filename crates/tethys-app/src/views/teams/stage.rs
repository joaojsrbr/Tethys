//! O palco de Montar: o time como uma constelação.
//!
//! - **Céu do palco**: noite com nebulosas na cor do elemento de cada membro e estrelas que
//!   cintilam e derivam devagar (a mesma linguagem do Céu do Tethys).
//! - **Três lâminas inclinadas** com a arte de corpo inteiro (o principal mais largo). A arte é
//!   mapeada numa malha própria (`assets::texture`), então o corte diagonal é da própria imagem,
//!   não uma máscara por cima. Hover faz paralaxe; quem entra numa vaga chega com um feixe de luz.
//! - **Trilho de sinergia**: uma estrela por membro, ligada ao principal por arcos cuja espessura
//!   é a parte dos guias que leva aquele colega; pulsos de luz correm pelos arcos. À esquerda,
//!   quantos você tem; à direita, a média dos guias (conta subindo ao entrar).
//!
//! Tudo respeita o movimento reduzido: sem deriva, sem pulsos, sem entrada animada.

use super::*;
use crate::assets::{self, Fit};
use egui::epaint::{PathShape, PathStroke, Vertex};
use egui::{Mesh, Shape};
use std::f32::consts::TAU;

/// Altura do trilho de sinergia sob as lâminas. No palco estreito os números descem uma linha,
/// para não bater nos arcos.
const RAIL_H: f32 = 112.0;
const RAIL_SLIM_H: f32 = 136.0;
/// Abaixo desta largura as lâminas ficam estreitas demais para o texto do palco largo: nome em
/// até duas linhas, elemento só no ícone e a porcentagem só no arco.
const SLIM_W: f32 = 620.0;
/// Duração da entrada do palco (cada lâmina) e do desenho dos arcos (s).
const STAGE_IN: f32 = 0.55;
const ARC_IN: f32 = 0.7;

/// Uma lâmina: paralelogramo inclinado para a direita (topo deslocado `s`).
#[derive(Clone, Copy)]
struct Blade {
    x0: f32,
    w: f32,
    top: f32,
    bot: f32,
    s: f32,
}

impl Blade {
    fn left_at(&self, y: f32) -> f32 {
        self.x0 + self.s * (self.bot - y) / (self.bot - self.top).max(1.0)
    }
    fn quad(&self) -> [Pos2; 4] {
        [pos2(self.x0 + self.s, self.top), pos2(self.x0 + self.w + self.s, self.top), pos2(self.x0 + self.w, self.bot), pos2(self.x0, self.bot)]
    }
    /// Faixa horizontal da lâmina entre `y0` e `y1` (para veios e degradês).
    fn band(&self, y0: f32, y1: f32) -> [Pos2; 4] {
        let (l0, l1) = (self.left_at(y0), self.left_at(y1));
        [pos2(l0, y0), pos2(l0 + self.w, y0), pos2(l1 + self.w, y1), pos2(l1, y1)]
    }
    fn bbox(&self) -> Rect {
        Rect::from_min_max(pos2(self.x0, self.top), pos2(self.x0 + self.w + self.s, self.bot))
    }
    fn contains(&self, p: Pos2) -> bool {
        p.y >= self.top && p.y <= self.bot && {
            let l = self.left_at(p.y);
            p.x >= l && p.x <= l + self.w
        }
    }
    fn translate(self, dx: f32, dy: f32) -> Blade {
        Blade { x0: self.x0 + dx, top: self.top + dy, bot: self.bot + dy, ..self }
    }
    /// Ponto no contorno, `t` de 0 a 1 (sentido horário a partir do canto de cima à esquerda).
    fn perimeter(&self, t: f32) -> Pos2 {
        let q = self.quad();
        let lens: Vec<f32> = (0..4).map(|i| q[i].distance(q[(i + 1) % 4])).collect();
        let total: f32 = lens.iter().sum();
        let mut d = t.rem_euclid(1.0) * total;
        for i in 0..4 {
            if d <= lens[i] {
                return q[i] + (q[(i + 1) % 4] - q[i]) * (d / lens[i].max(1e-3));
            }
            d -= lens[i];
        }
        q[0]
    }
}

/// Quadrilátero de cor chapada ou degradê vertical (cores por vértice: tl, tr, br, bl).
fn quad_fill(p: &egui::Painter, q: [Pos2; 4], c: [Color32; 4]) {
    let mut m = Mesh::default();
    for (pt, col) in q.iter().zip(c) {
        m.colored_vertex(*pt, col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Arte "cover" mapeada na lâmina. `false` enquanto a imagem carrega.
fn blade_art(ui: &egui::Ui, uri: &str, b: &Blade, focus: Vec2, tint: Color32) -> bool {
    let bb = b.bbox();
    let Some(tex) = assets::texture(ui.ctx(), uri, bb.size(), Fit::Cover) else { return false };
    let (iw, ih) = (tex.size.x.max(1.0), tex.size.y.max(1.0));
    let scale = (bb.width() / iw).max(bb.height() / ih);
    let (vw, vh) = (bb.width() / (iw * scale), bb.height() / (ih * scale));
    let u0 = ((1.0 - vw) * focus.x).clamp(0.0, (1.0 - vw).max(0.0));
    let v0 = ((1.0 - vh) * focus.y).clamp(0.0, (1.0 - vh).max(0.0));
    let mut m = Mesh::with_texture(tex.id);
    for pt in b.quad() {
        let u = u0 + (pt.x - bb.left()) / bb.width() * vw;
        let v = v0 + (pt.y - bb.top()) / bb.height() * vh;
        m.vertices.push(Vertex { pos: pt, uv: pos2(u, v), color: tint });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter().add(m);
    true
}

fn closed(p: &egui::Painter, q: [Pos2; 4], stroke: Stroke) {
    p.add(Shape::Path(PathShape { points: q.to_vec(), closed: true, fill: Color32::TRANSPARENT, stroke: PathStroke::from(stroke) }));
}

/// Hash estável (posições das estrelas do fundo).
fn h01(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Curva do trilho: sai do principal, desce e chega no colega.
fn arc_point(a: Pos2, b: Pos2, dip: f32, t: f32) -> Pos2 {
    let c1 = pos2(a.x + (b.x - a.x) * 0.25, a.y + dip);
    let c2 = pos2(a.x + (b.x - a.x) * 0.75, b.y + dip);
    let u = 1.0 - t;
    let x = u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x;
    let y = u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y;
    pos2(x, y)
}

/// Estrela de quatro pontas (membro que você tem).
fn star(p: &egui::Painter, c: Pos2, r: f32, col: Color32, a: f32) {
    crate::backdrop::radial(p, c, Vec2::splat(r * 6.0), with_alpha(col, 0.35 * a));
    p.circle_filled(c, r, with_alpha(mix(col, STAR, 0.6), a));
    let l = r * 3.2;
    let sc = Stroke::new(1.0, with_alpha(mix(col, STAR, 0.7), 0.7 * a));
    p.line_segment([c - vec2(l, 0.0), c + vec2(l, 0.0)], sc);
    p.line_segment([c - vec2(0.0, l), c + vec2(0.0, l)], sc);
}

/// Anel giratório de 12 traços (o mesmo da estrela selecionada no Céu).
fn select_ring(p: &egui::Painter, c: Pos2, r: f32, rot: f32, a: f32) {
    for k in 0..12 {
        let a0 = rot + k as f32 / 12.0 * TAU;
        let a1 = a0 + TAU / 24.0;
        p.line_segment([c + vec2(a0.cos(), a0.sin()) * r, c + vec2(a1.cos(), a1.sin()) * r], Stroke::new(1.3, with_alpha(STAR, 0.75 * a)));
    }
}

#[derive(Default)]
struct Out {
    pick: Option<usize>,
    remove: Option<usize>,
    swap: Option<(usize, u32)>,
}

/// O palco inteiro. Devolve `true` se pediram para apagar o time.
pub(super) fn stage(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster, sch: Option<&Schedule>, now: i64) -> bool {
    let reduced = theme::reduced(ui.ctx());
    let t = st.teams[st.sel].clone();
    let time = ui.input(|i| i.time);
    let tf = time as f32;
    let since = (time - st.stage_t0) as f32;
    let members: Vec<Option<&Resonator>> = (0..SLOTS).map(|i| t.slot(i).and_then(|id| lib.resonator(id))).collect();
    let colors: Vec<Color32> = members.iter().map(|m| m.map_or(LINE_STRONG, |r| element_color(&element_key(lib, r)))).collect();
    let main_tint = colors[0];
    let tint_a = ui.ctx().animate_value_with_time(egui::Id::unique(("teams_tint", st.sel)), if members[0].is_some() { 1.0 } else { 0.0 }, crate::motion::TRAVEL);

    let w = ui.available_width();
    let slim = w < SLIM_W;
    let rail_h = if slim { RAIL_SLIM_H } else { RAIL_H };
    let art_h = (w * 0.34).clamp(340.0, 520.0);
    // O Tab para em cada lâmina, não no palco inteiro.
    let (area, resp) = ui.allocate_exact_size(vec2(w, art_h + rail_h), Sense::CLICK);
    let p = ui.painter_at(area);

    // --- Céu do palco ---
    p.rect_filled(area, R_PANEL + 4, theme::hex_color("#070912").unwrap_or(SHELL));
    let pad = if slim { S3 } else { S4 };
    let top = area.top() + pad;
    let bot = area.top() + art_h;
    let s = (art_h - pad) * if slim { 0.07 } else { 0.16 };
    let gap = if slim { S2 } else { S3 };
    let avail = w - 2.0 * pad - s - 2.0 * gap;
    let mw = (avail * if slim { 0.38 } else { 0.46 }).floor();
    let ow = ((avail - mw) / 2.0).floor();
    let mut blades = [Blade { x0: 0.0, w: 0.0, top, bot, s }; SLOTS];
    let mut x = area.left() + pad;
    for (i, b) in blades.iter_mut().enumerate() {
        b.x0 = x;
        b.w = if i == 0 { mw } else { ow };
        x += b.w + gap;
    }
    // Nebulosas: uma por membro, na cor do elemento (somem/acendem com quem entra).
    for (i, b) in blades.iter().enumerate() {
        let a = ui.ctx().animate_value_with_time(egui::Id::unique(("teams_neb", st.sel, i)), if members[i].is_some() { 1.0 } else { 0.0 }, crate::motion::TRAVEL);
        let c = b.bbox().center() + vec2(0.0, art_h * 0.18);
        let breathe = if reduced { 0.0 } else { (tf * 0.35 + i as f32 * 1.7).sin() * 0.5 + 0.5 };
        crate::backdrop::radial(&p, c, vec2(b.w * (0.9 + 0.08 * breathe), art_h * 0.75), with_alpha(colors[i], (if i == 0 { 0.22 } else { 0.14 }) * a * tint_a.max(0.4)));
    }
    // Estrelas do fundo: cintilam e derivam para a esquerda, bem devagar.
    for k in 0..90u32 {
        let drift = if reduced { 0.0 } else { tf * (3.0 + 5.0 * h01(k, 3)) };
        let sx = area.left() + (h01(k, 1) * area.width() - drift).rem_euclid(area.width());
        let sy = area.top() + h01(k, 2) * area.height();
        let tw = if reduced { 0.7 } else { 0.45 + 0.55 * ((tf * (0.8 + 1.6 * h01(k, 4)) + k as f32).sin() * 0.5 + 0.5) };
        let r = 0.5 + 1.1 * h01(k, 5);
        p.circle_filled(pos2(sx, sy), r, with_alpha(STAR, (0.12 + 0.45 * h01(k, 6)) * tw));
    }

    // --- Lâminas ---
    let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| area.contains(*q));
    let mut out = Out::default();
    let mut hovered: Option<usize> = None;
    let mut animating = !reduced;
    for i in 0..SLOTS {
        // Entrada: o principal vem da esquerda, os colegas da direita, um depois do outro.
        let k = if reduced { 1.0 } else { ease_out((since - 0.08 * i as f32) / STAGE_IN) };
        let dir = if i == 0 { -1.0 } else { 1.0 };
        let b = blades[i].translate(dir * 46.0 * (1.0 - k), 0.0);
        let hov_now = k > 0.9 && ptr.is_some_and(|q| blades[i].contains(q));
        if hov_now {
            hovered = Some(i);
        }
        // Teclado: Tab chega à lâmina, Enter passa a lista de baixo para ela, Delete esvazia.
        let bl = &blades[i];
        let inner = Rect::from_min_max(pos2(bl.x0 + bl.s, bl.top), pos2(bl.x0 + bl.w, bl.bot)).shrink(S2);
        let kresp = ui.interact(inner, egui::Id::unique(("teams_blade", i)), Sense::focusable_noninteractive());
        kresp.widget_info(|| {
            let who = members[i].map_or("vazia", |r| loc(&r.name));
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Vaga {}: {who}", i + 1))
        });
        let focused = kresp.has_focus();
        if focused {
            if ui.input(|inp| inp.key_pressed(egui::Key::Enter) || inp.key_pressed(egui::Key::Space)) {
                out.pick = Some(i);
                // Solta o foco: a próxima seta já anda pela lista de candidatos.
                kresp.surrender_focus();
            } else if ui.input(|inp| inp.key_pressed(egui::Key::Delete)) && t.slot(i).is_some() {
                out.remove = Some(i);
            }
        }
        let hov = ui.ctx().animate_bool_with_time(egui::Id::unique(("teams_blade_h", st.sel, i)), hov_now || focused, crate::motion::QUICK);
        let on = ui.ctx().animate_bool_with_time(egui::Id::unique(("teams_blade_on", st.sel, i)), st.slot == i, crate::motion::SETTLE);
        let b = b.translate(0.0, -4.0 * hov);
        let id = t.slot(i);
        if st.slot_anim[i].0 != id {
            st.slot_anim[i] = (id, time);
        }
        let enter = if reduced { 1.0 } else { ((time - st.slot_anim[i].1) as f32 / 0.6).clamp(0.0, 1.0) };
        if k <= 0.0 {
            continue;
        }
        let pa = ui.painter().clone();
        let p = pa.with_clip_rect(area);
        let alpha = k;
        match members[i] {
            Some(r) => {
                let has = roster.has(r.id);
                let ec = colors[i];
                // Paralaxe: a arte segue o cursor de leve.
                let px = ptr.filter(|_| hov_now).map_or(0.5, |q| ((q.x - b.bbox().left()) / b.bbox().width()).clamp(0.0, 1.0));
                let fx = ui.ctx().animate_value_with_time(egui::Id::unique(("teams_par", st.sel, i)), 0.5 + (px - 0.5) * 0.12, 0.35);
                // Quem você não tem fica dessaturado, mas legível (a arte ainda é a protagonista).
                let tint = if has { with_alpha(Color32::WHITE, alpha) } else { with_alpha(Color32::from_gray(185), 0.82 * alpha) };
                let art = cx.store.detail(r.id).and_then(|d| d.art.card.clone());
                let drawn = art.is_some_and(|a| blade_art(ui, &cx.store.asset_uri(&a), &b, vec2(fx, 0.12), tint));
                if !drawn {
                    // Carregando (ou sem arte): a lâmina pulsa no tom do elemento e mostra o ícone.
                    let pulse = if reduced { 0.5 } else { (tf * 3.0).sin() * 0.5 + 0.5 };
                    quad_fill(&p, b.quad(), [with_alpha(mix(CONTROL, ec, 0.12 + 0.06 * pulse), alpha); 4]);
                    if let Some(ic) = &r.icon {
                        paint_icon(ui, &cx.store.asset_uri(ic), Rect::from_center_size(b.bbox().center() - vec2(0.0, 30.0), Vec2::splat(b.w * 0.45)), tint);
                    }
                }
                // Veio escuro embaixo (o texto mora nele) e um véu fino no topo.
                let y_mid = b.bot - (b.bot - b.top) * 0.55;
                let clear = with_alpha(SHELL, 0.0);
                let dark = with_alpha(SHELL, 0.97 * alpha);
                quad_fill(&p, b.band(y_mid, b.bot), [clear, clear, dark, dark]);
                let y_top = b.top + (b.bot - b.top) * 0.18;
                quad_fill(&p, b.band(b.top, y_top), [with_alpha(SHELL, 0.55 * alpha), with_alpha(SHELL, 0.55 * alpha), clear, clear]);
                // Feixe de chegada: atravessa a lâmina na diagonal, na cor do elemento.
                if enter < 1.0 {
                    let e = ease_in_out(enter);
                    let bx = b.x0 - 80.0 + (b.w + 160.0) * e;
                    let (l0, l1) = ((bx - 40.0).clamp(b.x0, b.x0 + b.w), (bx + 40.0).clamp(b.x0, b.x0 + b.w));
                    if l1 > l0 {
                        let band = [pos2(l0 + b.s, b.top), pos2(l1 + b.s, b.top), pos2(l1, b.bot), pos2(l0, b.bot)];
                        let c = with_alpha(mix(ec, STAR, 0.5), 0.35 * (1.0 - e));
                        quad_fill(&p, band, [c; 4]);
                    }
                    animating = true;
                }
                // Texto, de baixo para cima.
                let inset = match (slim, i) {
                    (true, _) => S2,
                    (false, 0) => S5,
                    _ => S4,
                };
                let tx = b.x0 + inset;
                let maxw = b.w - 2.0 * inset;
                let mut y = b.bot - inset;
                let ta = alpha;
                if i > 0 && !has {
                    if let Some((alt, sn, g)) = t.main.and_then(|m| swap_for(cx.store, roster, m, &t, r.id)) {
                        if let Some(a) = lib.resonator(alt) {
                            // Estreito: o rosto já diz por quem; o nome inteiro está na dica.
                            let label = if slim { "Trocar".to_string() } else { format!("Trocar por {}", loc(&a.name)) };
                            let gl = p.layout_no_wrap(label.clone(), FontId::proportional(FS_LABEL), TEXT);
                            let br = Rect::from_min_size(pos2(tx, y - 30.0), vec2((gl.size().x + 44.0).min(maxw), 30.0));
                            let bresp = ui.interact(br, egui::Id::unique(("teams_swap", st.sel, i)), Sense::click());
                            let bh = ui.ctx().animate_bool_with_time(bresp.id, bresp.hovered(), crate::motion::QUICK);
                            p.rect(br, 15.0, with_alpha(mix(BASE, with_alpha(CALM, 0.25), bh), 0.92 * ta), Stroke::new(1.0, with_alpha(mix(with_alpha(CALM, 0.45), CALM, bh), ta)), egui::StrokeKind::Inside);
                            avatar(ui, cx.store, Rect::from_center_size(pos2(br.left() + 16.0, br.center().y), Vec2::splat(22.0)), a.icon.as_deref(), CALM);
                            text_elided(&p, pos2(br.left() + 32.0, br.center().y - 8.0), &label, FontId::proportional(FS_LABEL), with_alpha(mix(TEXT, STAR, bh), ta), br.width() - 40.0);
                            if action_tip(bresp, &format!("{} você tem e aparece em {sn} de {}", loc(&a.name), plural(g, "guia", "guias")), None).clicked() {
                                out.swap = Some((i, alt));
                            }
                            y = br.top() - S2;
                        }
                    }
                }
                let status = match roster.source(r.id) {
                    Some(_) if slim => ("você tem".to_string(), CALM),
                    None if slim => ("não tenho".to_string(), MUTED),
                    Some(src) => (format!("você tem · {}", src.label()), CALM),
                    None => (format!("não tenho · {}", when_text(sch, r, now)), MUTED),
                };
                let g = text_elided(&p, pos2(tx, y - 16.0), &status.0, FontId::proportional(FS_LABEL), with_alpha(status.1, ta), maxw);
                y = g.top() - 6.0;
                // Elemento (ícone + nome) e estrelas.
                let mut ex = tx;
                if let Some(e) = element(lib, r.element_id) {
                    if let Some(ic) = &e.icon {
                        paint_icon(ui, &cx.store.asset_uri(ic), Rect::from_center_size(pos2(ex + 9.0, y - 9.0), Vec2::splat(18.0)), with_alpha(Color32::WHITE, ta));
                        ex += 24.0;
                    }
                    if !slim {
                        let g = p.text(pos2(ex, y - 9.0), Align2::LEFT_CENTER, loc(&e.name), FontId::proportional(FS_CONTROL), with_alpha(mix(TEXT, ec, 0.5), ta));
                        ex = g.right() + S2;
                    }
                }
                let stars = if slim { format!("{}★", r.rarity) } else { "★".repeat(r.rarity as usize) };
                p.text(pos2(ex, y - 9.0), Align2::LEFT_CENTER, stars, FontId::proportional(FS_LABEL), with_alpha(rarity_color(r.rarity), ta));
                y -= 24.0;
                if slim {
                    let mut job = egui::text::LayoutJob::simple(loc(&r.name).to_string(), FontId::new(if i == 0 { 20.0 } else { 16.0 }, theme::display()), with_alpha(STAR, ta), maxw);
                    job.wrap.max_rows = 2;
                    let g = p.layout_job(job);
                    p.galley(pos2(tx, y - 2.0 - g.size().y), g, STAR);
                } else {
                    let ns = if i == 0 { 44.0 } else { 28.0 };
                    text_elided(&p, pos2(tx, y - ns - 2.0), loc(&r.name), FontId::new(ns, theme::display()), with_alpha(STAR, ta), maxw);
                }
                // % dos guias do colega, grande, no topo (o "encaixe" da referência).
                if let (true, Some(m)) = (i > 0 && !slim, t.main) {
                    if let Some((sn, g)) = presence(cx.store, m, r.id) {
                        let shown = if reduced { pct(sn, g) as f32 } else { pct(sn, g) as f32 * ease_out((since - 0.3) / 0.9) };
                        let big = p.layout_no_wrap(format!("{:.0}%", shown), FontId::new(30.0, theme::display()), Color32::PLACEHOLDER);
                        let small = p.layout_no_wrap(format!("em {sn} de {}", plural(g, "guia", "guias")), FontId::proportional(FS_LABEL - 1.0), Color32::PLACEHOLDER);
                        let right = b.x0 + b.w + b.s - S4;
                        p.galley(pos2(right - big.size().x, b.top + S3), big.clone(), with_alpha(STAR, ta));
                        p.galley(pos2(right - small.size().x, b.top + S3 + big.size().y), small, with_alpha(MUTED, ta));
                    }
                }
            }
            None => {
                // Vaga aberta: lâmina de vidro tracejada, com um "+" que respira se for a ativa.
                quad_fill(&p, b.quad(), [with_alpha(STAR, 0.025 * alpha); 4]);
                let q = b.quad();
                let st_ = Stroke::new(1.0, with_alpha(mix(LINE_STRONG, STAR, 0.6 * on.max(hov)), alpha));
                p.extend(Shape::dashed_line(&[q[0], q[1], q[2], q[3], q[0]], st_, 7.0, 6.0));
                let breathe = if reduced || st.slot != i { 0.0 } else { (tf * 2.2).sin() * 0.5 + 0.5 };
                let c = b.bbox().center() - vec2(0.0, 20.0);
                crate::backdrop::radial(&p, c, Vec2::splat(70.0 + 20.0 * breathe), with_alpha(STAR, (0.04 + 0.07 * breathe) * on));
                p.circle_stroke(c, 24.0 + 3.0 * breathe, Stroke::new(1.0, with_alpha(mix(LINE_STRONG, STAR, on.max(hov)), alpha)));
                p.text(c, Align2::CENTER_CENTER, "+", FontId::proportional(24.0), with_alpha(mix(FAINT, STAR, on.max(hov)), alpha));
                let title = match (slim, i) {
                    (true, _) => "Escolher",
                    (false, 0) => "Escolha o principal",
                    _ => "Escolha um colega",
                };
                p.text(c + vec2(0.0, 42.0), Align2::CENTER_TOP, title, FontId::new(FS_BODY, theme::strong()), with_alpha(mix(MUTED, TEXT, on.max(hov)), alpha));
                let hint = if i == 0 { "quem você tem aparece primeiro" } else { "os guias dizem quem combina" };
                if !slim {
                    p.text(c + vec2(0.0, 64.0), Align2::CENTER_TOP, hint, FontId::proportional(FS_LABEL), with_alpha(FAINT, alpha));
                }
            }
        }
        // Papel, no canto de cima (segue a inclinação).
        let role = if i == 0 { "Principal".to_string() } else { format!("Colega {i}") };
        let g = p.layout_no_wrap(role, FontId::new(FS_LABEL, theme::strong()), Color32::PLACEHOLDER);
        let rx = b.x0 + b.s + if slim { S2 } else { S3 };
        let rr = Rect::from_min_size(pos2(rx, b.top + S3), g.size() + vec2(14.0, 8.0));
        p.rect(rr, 4.0, with_alpha(mix(BASE, colors[i], 0.25), 0.85 * alpha), Stroke::new(1.0, with_alpha(colors[i], 0.45 * alpha)), egui::StrokeKind::Inside);
        p.galley(rr.min + vec2(7.0, 4.0), g, with_alpha(STAR, alpha));
        // Contorno: a vaga ativa acende e um cometa corre pela borda.
        let q = b.quad();
        closed(&p, q, Stroke::new(1.0 + 0.6 * on, with_alpha(mix(mix(with_alpha(LINE, 0.9), LINE_STRONG, hov), STAR, on), alpha)));
        if on > 0.01 && !reduced {
            let head = tf * 0.22 + i as f32 * 0.31;
            for n in 0..14 {
                let a0 = b.perimeter(head - n as f32 * 0.006);
                let a1 = b.perimeter(head - (n as f32 + 1.0) * 0.006);
                let fade = 1.0 - n as f32 / 14.0;
                p.line_segment([a0, a1], Stroke::new(2.2 * fade, with_alpha(mix(colors[i], STAR, 0.6), 0.9 * fade * on * alpha)));
            }
        }
        // Tirar da vaga (aparece no hover, no canto de baixo à direita).
        if id.is_some() {
            // Na lâmina estreita o texto ocupa a base toda: o botão sobe para baixo do papel.
            let xy = if slim { b.top + S3 + 48.0 } else { b.bot - 22.0 };
            let xx = if slim { b.left_at(xy) } else { b.x0 };
            let xr = Rect::from_center_size(pos2(xx + b.w - 22.0, xy), Vec2::splat(28.0));
            let xresp = ui.interact(xr, egui::Id::unique(("teams_x", st.sel, i)), Sense::click());
            let xh = ui.ctx().animate_bool_with_time(xresp.id, xresp.hovered(), crate::motion::QUICK);
            let xa = hov.max(xh).max(if xresp.has_focus() { 1.0 } else { 0.0 }) * alpha;
            if xa > 0.01 {
                p.circle_filled(xr.center(), 14.0, with_alpha(BASE, (0.75 + 0.2 * xh) * xa));
                p.circle_stroke(xr.center(), 14.0, Stroke::new(1.0, with_alpha(mix(LINE_STRONG, LAMENT, xh), xa)));
                theme::paint_icon(&p, xr.center(), theme::icon::X, 13.0, with_alpha(mix(MUTED, STAR, xh), xa));
                if action_tip(xresp, "Tirar da vaga", Some("Delete")).clicked() {
                    out.remove = Some(i);
                }
            }
        }
    }

    // --- Trilho de sinergia ---
    let ry = bot + 30.0;
    let nodes: Vec<Pos2> = blades.iter().map(|b| pos2(b.x0 + b.w / 2.0, ry)).collect();
    let pr = ui.painter_at(area);
    let arc_k = if reduced { 1.0 } else { ease_in_out((since - 0.25) / ARC_IN) };
    let mut pcts: Vec<f32> = vec![];
    for i in 1..SLOTS {
        let (Some(m), Some(r)) = (members[0], members[i]) else { continue };
        let (sn, g) = presence(cx.store, m.id, r.id).unwrap_or((0, 0));
        let share = if g == 0 { 0.0 } else { sn as f32 / g as f32 };
        pcts.push(share * 100.0);
        let both = roster.has(m.id) && roster.has(r.id);
        let dip = if i == 1 { 34.0 } else { 58.0 };
        let col = mix(colors[0], colors[i], 0.5);
        let n = 48;
        let pts: Vec<Pos2> = (0..=n).map(|j| arc_point(nodes[0], nodes[i], dip, arc_k * j as f32 / n as f32)).collect();
        let width = 1.0 + 2.6 * share;
        let stroke = Stroke::new(width, with_alpha(mix(col, STAR, 0.25), if both { 0.85 } else { 0.55 }));
        if both {
            pr.add(Shape::line(pts.clone(), stroke));
        } else {
            pr.extend(Shape::dashed_line(&pts, stroke, 6.0, 5.0));
        }
        // Pulsos de luz do principal para o colega (mais rápidos quanto mais os guias concordam).
        if !reduced && arc_k >= 1.0 && share > 0.0 {
            for k in 0..2 {
                let u = (tf * (0.18 + 0.22 * share) + k as f32 * 0.5 + i as f32 * 0.21).rem_euclid(1.0);
                let q = arc_point(nodes[0], nodes[i], dip, u);
                let fade = (u * (1.0 - u) * 4.0).min(1.0);
                crate::backdrop::radial(&pr, q, Vec2::splat(14.0), with_alpha(mix(col, STAR, 0.5), 0.5 * fade * if both { 1.0 } else { 0.5 }));
                pr.circle_filled(q, 1.8, with_alpha(STAR, 0.9 * fade));
            }
        }
        // O número no fundo do arco.
        if arc_k >= 0.99 && g > 0 {
            let q = arc_point(nodes[0], nodes[i], dip, 0.5);
            let gl = pr.layout_no_wrap(format!("{}%", pct(sn, g)), FontId::monospace(FS_LABEL - 1.0), TEXT);
            let br = Rect::from_center_size(q + vec2(0.0, 0.75 * dip * 0.0), gl.size() + vec2(12.0, 6.0));
            pr.rect(br, 9.0, theme::hex_color("#070912").unwrap_or(SHELL), Stroke::new(1.0, with_alpha(col, 0.5)), egui::StrokeKind::Inside);
            pr.galley(br.min + vec2(6.0, 3.0), gl, TEXT);
        }
    }
    // Estrelas dos membros (estouram ao entrar; a vaga ativa ganha o anel giratório).
    for (i, c) in nodes.iter().enumerate() {
        let pop = if reduced { 1.0 } else { ease_out((since - 0.15 - 0.08 * i as f32) / 0.4) };
        let over = 1.0 + 0.35 * (1.0 - pop) * pop * 4.0;
        if pop <= 0.0 {
            continue;
        }
        match members[i] {
            Some(r) if roster.has(r.id) => star(&pr, *c, 4.5 * over, colors[i], pop),
            Some(_) => {
                pr.circle_stroke(*c, 5.0 * over, Stroke::new(1.2, with_alpha(colors[i], 0.8 * pop)));
                pr.circle_filled(*c, 1.6, with_alpha(colors[i], 0.6 * pop));
            }
            None => {
                pr.circle_stroke(*c, 4.0, Stroke::new(1.0, with_alpha(LINE_STRONG, pop)));
            }
        }
        if st.slot == i {
            let rot = if reduced { 0.0 } else { tf * 0.7 };
            select_ring(&pr, *c, 12.0, rot, pop);
        }
        let label = match members[i] {
            Some(r) => loc(&r.name).to_string(),
            None => if i == 0 { "principal".into() } else { "colega".into() },
        };
        let gl = pr.layout_no_wrap(label, FontId::proportional(FS_LABEL - 1.0), Color32::PLACEHOLDER);
        let lw = gl.size().x;
        pr.galley(pos2(c.x - lw / 2.0, c.y - 26.0), gl, with_alpha(MUTED, pop));
    }
    // Esquerda: quantos você tem. Direita: a média dos guias (conta subindo).
    let have = t.members().filter(|m| roster.has(*m)).count();
    let lx = area.left() + pad;
    let ly = bot + rail_h - 34.0;
    let (txt, col) = if t.full() && have == SLOTS {
        ("Fecha com quem você tem".to_string(), CALM)
    } else if t.full() {
        (format!("Você tem {have} de 3"), TEXT)
    } else {
        (format!("{} de 3 vagas", t.members().count()), MUTED)
    };
    pr.text(pos2(lx, ly), Align2::LEFT_CENTER, txt, FontId::new(FS_BODY, theme::strong()), col);
    for k in 0..SLOTS {
        let seg = Rect::from_min_size(pos2(lx + k as f32 * 30.0, ly + 14.0), vec2(26.0, 4.0));
        pr.rect_filled(seg, 2.0, with_alpha(LINE_STRONG, 0.6));
        let target = match t.slot(k) {
            Some(m) if roster.has(m) => 1.0,
            Some(_) => 0.4,
            None => 0.0,
        };
        let f = ui.ctx().animate_value_with_time(egui::Id::unique(("teams_have", st.sel, k)), target, crate::motion::TRAVEL);
        if f > 0.0 {
            pr.rect_filled(Rect::from_min_size(seg.min, vec2(seg.width() * f.clamp(0.0, 1.0), seg.height())), 2.0, if target >= 1.0 { CALM } else { MUTED });
        }
    }
    if !pcts.is_empty() {
        let avg = pcts.iter().sum::<f32>() / pcts.len() as f32;
        let shown = if reduced { avg } else { avg * ease_out((since - 0.3) / 1.1) };
        let rx = area.right() - pad;
        let g = pr.text(pos2(rx, ly + 4.0), Align2::RIGHT_CENTER, format!("{shown:.0}%"), FontId::new(34.0, theme::display()), STAR);
        let label_y = if slim { ly + 4.0 } else { ly - 4.0 };
        pr.text(pos2(g.left() - S2, label_y), Align2::RIGHT_CENTER, "Sinergia dos guias", FontId::new(FS_LABEL, theme::strong()), FAINT);
        if !slim {
            pr.text(pos2(g.left() - S2, ly + 12.0), Align2::RIGHT_CENTER, "média de quantos guias levam os colegas", FontId::proportional(FS_LABEL - 1.0), FAINT);
        }
    }
    // Borda do palco.
    ui.painter().rect_stroke(area, R_PANEL + 4, Stroke::new(1.0, mix(LINE, with_alpha(main_tint, 0.5), tint_a)), egui::StrokeKind::Inside);

    // Clique: escolhe a vaga sob o cursor; duplo clique abre a ficha.
    if let Some(i) = hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if resp.double_clicked() {
            if let Some(id) = t.slot(i) {
                cx.actions.push(Action::Go(View::Resonator(id)));
            }
        } else if resp.clicked() {
            out.pick = Some(i);
        }
    }
    if hovered.is_some() {
        let tip = match hovered.and_then(|i| members[i]) {
            Some(r) => format!("Trocar {} pela lista de baixo", loc(&r.name)),
            None => "Escolher pela lista de baixo".into(),
        };
        action_tip(resp, &tip, Some("duplo clique abre a ficha"));
    }
    if since < 2.0 {
        ui.ctx().request_repaint();
    } else if animating {
        crate::motion::ambient(ui.ctx(), 33);
    }

    // Aplica o que foi pedido.
    if let Some(i) = out.pick {
        st.slot = i;
    }
    if let Some(i) = out.remove {
        st.teams[st.sel].set(i, None);
        st.slot = i;
    }
    if let Some((i, alt)) = out.swap {
        st.teams[st.sel].set(i, Some(alt));
    }
    ui.add_space(S3);
    actions(ui, cx, st, lib, roster)
}

/// Ações do time, sob o palco. Devolve `true` se pediram para apagar.
fn actions(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TeamsState, lib: &Library, roster: &Roster) -> bool {
    let t = st.teams[st.sel].clone();
    let main = t.main.and_then(|m| lib.resonator(m));
    let rec = main.and_then(|m| cx.store.detail(m.id)).and_then(|d| d.team.clone());
    let guide: Vec<u32> = rec.as_ref().map(|r| r.slots.iter().map(|s| s.main).take(2).collect()).unwrap_or_default();
    let same = !guide.is_empty() && guide.iter().enumerate().all(|(k, g)| t.mates[k] == Some(*g));
    let fill = main.map(|m| best_owned(cx.store, roster, m.id, &t)).unwrap_or([None, None]);
    let changes = fill.iter().enumerate().any(|(k, f)| f.is_some() && *f != t.mates[k]);
    let members: Vec<u32> = t.members().collect();
    let tracked = !members.is_empty() && members.iter().all(|m| cx.farm.get(m).is_some_and(|p| p.tracked));
    let mut delete = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        let names: Vec<String> = guide.iter().filter_map(|g| lib.resonator(*g)).map(|r| loc(&r.name).to_string()).collect();
        let tip = match (&rec, names.is_empty()) {
            (Some(rec), false) => format!("Guia mais curtido ({}): {}", plural(rec.likes, "curtida", "curtidas"), names.join(" + ")),
            _ => "Os guias ainda não trazem time para este principal".into(),
        };
        let r = pill(ui, "Usar o time do guia", Btn::Ghost, !guide.is_empty() && !same);
        if action_tip(r, &tip, None).clicked() {
            for (k, g) in guide.iter().enumerate() {
                st.teams[st.sel].mates[k] = Some(*g);
            }
        }
        let r = pill(ui, "Completar com quem eu tenho", Btn::Primary, changes);
        if action_tip(r, "Cada vaga vazia ou com alguém que você não tem recebe o colega que você tem mais citado nos guias", None).clicked() {
            for (k, f) in fill.iter().enumerate() {
                if f.is_some() {
                    st.teams[st.sel].mates[k] = *f;
                }
            }
        }
        if tracked {
            if action_tip(pill(ui, &with_icon(theme::icon::CHECK, "No plano de farm"), Btn::Ghost, true), "Abrir o plano de farm", None).clicked() {
                cx.actions.push(Action::Go(View::Farm));
            }
        } else if action_tip(pill(ui, "Pôr no plano de farm", Btn::Ghost, !members.is_empty()), "Marca o time todo no plano de farm", None).clicked() {
            for m in &members {
                cx.farm.entry(*m).or_default().tracked = true;
            }
        }
        // O overlay só existe no programa instalado.
        if !cfg!(target_arch = "wasm32") {
            let r = pill(ui, "Usar na Rotação ao vivo", Btn::Ghost, !members.is_empty());
            if action_tip(r, "Leva este time para o overlay, na ordem das vagas", None).clicked() {
                cx.actions.push(Action::LiveTeam([t.main, t.mates[0], t.mates[1]]));
            }
        }
    });
    ui.add_space(S2);
    let builds = |ui: &mut egui::Ui, cx: &mut Ctx| {
        if members.is_empty() {
            return;
        }
        ui.label(RichText::new("Abrir a build de").size(FS_LABEL).color(MUTED));
        for r in members.iter().filter_map(|m| lib.resonator(*m)) {
            if chip(ui, cx.store, false, r.icon.as_deref(), None, loc(&r.name), None).clicked() {
                cx.actions.push(Action::OpenBuild(r.id));
            }
        }
    };
    if theme::compact(ui.ctx()) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            builds(ui, cx);
            delete = link(ui, "Apagar time").clicked();
        });
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            builds(ui, cx);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                delete = link(ui, "Apagar time").clicked();
            });
        });
    }
    delete
}
