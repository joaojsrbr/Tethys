//! A linha do tempo: o que os dois estilos dividem (o que entra nela, os nós, o balão e a legenda) e
//! a **lista**. O **trilho** fica em [`crate::rail`].
//!
//! Toques seguidos do mesmo comando são uma série só ([`tethys_sync::series`]), com "×n"; segurar
//! fica à parte, com o tempo.
//!
//! Na lista, cada linha tem o nome da ação, o tempo desde a anterior e a tecla; em cima, o que está
//! sendo apertado agora e o mais novo. Com o mouse em cima, um balão conta os tempos.
//!
//! Sem time escolhido, o nó mostra a tecla no lugar do ícone e o trilho fica neutro. Com
//! time, até a primeira troca vale a vaga 1 ([`Live::assume`]).

use crate::draw::{alpha, cap_size, cap_width, circle_mesh, ease_out, mix, paint_cap, paint_icon, radial, smoothstep, strong, Look, BASE, LINE, MUTED, STAR, TEXT};
use crate::input::{def, Device, Live, Mark, TRAIL_LIFE};
use crate::team::Team;
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2};
use tethys_sync::overlay::Cmd;
use tethys_sync::series::{self, Series, Tap, HOLD_MS};

pub const LIST_W: f32 = 326.0;
pub const ROW_H: f32 = 36.0;
/// O centro dos nós da lista, a partir da esquerda.
const LIST_X: f32 = 22.0;

pub const CAPTION_H: f32 = 22.0;

/// Trocas mais perto que isso (ms), sem nada no meio, são uma só.
const CLUSTER_MS: i64 = 450;
/// Sem outro toque por isso (ms), a série acabou: o nó volta do "agora" para o último toque. Quem
/// aperta mais devagar tem mais tempo, para ele não ir e voltar entre um toque e outro.
const GRACE_MS: i64 = 260;
const BACK_MS: f32 = 220.0;
pub(crate) const ENTER_MS: f32 = 170.0;
const PULSE_MS: f32 = 480.0;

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

/// Uma série de toques do mesmo comando.
pub(crate) struct Chip<'a> {
    pub first: &'a Mark,
    last: &'a Mark,
    pub s: Series,
    window: i64,
    /// Ainda apertado.
    pub open: bool,
    /// Quando a troca fechou a série (`i64::MAX`: nenhuma).
    closed: i64,
}

impl Chip<'_> {
    pub fn attack(&self) -> bool {
        self.first.cmd == Some(Cmd::Attack)
    }

    /// Por quanto tempo ficou apertado, num toque só (ms).
    pub fn dur(&self) -> i64 {
        self.s.end - self.s.t0()
    }

    /// O nome da ação.
    pub fn label(&self) -> &'static str {
        self.last.label
    }

    /// Pode continuar: o próximo toque ainda soma nesta série, ou ela está sendo segurada.
    fn going(&self, now: i64) -> bool {
        self.open || (!self.s.hold && now < (self.s.t1() + self.window).min(self.closed))
    }

    /// Onde fica a ponta da série no instante `now`: no "agora" enquanto a pessoa aperta; depois, no
    /// último toque. Um toque sozinho fica onde foi dado, e o segurado vai até soltar.
    pub fn head(&self, now: i64) -> i64 {
        let slide = |a: i64, b: i64, k: f32| a + ((b - a) as f32 * k) as i64;
        let (t0, taps) = (self.s.t0(), &self.s.taps);
        if self.s.hold {
            // Só vira segurar depois de um tempo: a faixa abre até ele em vez de aparecer pronta.
            return slide(t0, self.s.end, ease_out((now - t0 - HOLD_MS) as f32 / ENTER_MS));
        }
        let rest = |before: i64, t: i64, closed: i64, now: i64| {
            let until = (t + ((t - before) * 8 / 5).clamp(GRACE_MS, self.window)).min(closed.max(t));
            if now <= until { now } else { slide(until, t, ease_out((now - until) as f32 / BACK_MS)) }
        };
        match taps[..] {
            [] | [_] => t0,
            [.., before, t] => {
                // De onde ela estava quando este toque chegou.
                let from = taps.len().checked_sub(3).map_or(before, |k| rest(taps[k], before, i64::MAX, t));
                slide(from, rest(before, t, self.closed, now), ease_out((now - t) as f32 / ENTER_MS))
            }
        }
    }
}

pub(crate) enum Item<'a> {
    /// Começo, quem ficou em campo e a última troca (várias coladas viram uma).
    Switch(i64, u8, i64),
    Press(Chip<'a>),
}

impl Item<'_> {
    /// Quem estava em campo (na troca, quem entrou).
    pub fn slot(&self) -> Option<u8> {
        match self {
            Item::Switch(_, s, _) => Some(*s),
            Item::Press(c) => c.first.slot,
        }
    }

    pub fn t0(&self) -> i64 {
        match self {
            Item::Switch(t, ..) => *t,
            Item::Press(c) => c.s.t0(),
        }
    }

    /// Quando soltou o último toque.
    pub fn end(&self) -> i64 {
        match self {
            Item::Switch(_, _, end) => *end,
            Item::Press(c) => c.s.end,
        }
    }

    /// Até onde vai no trilho: o último toque ou, segurando, o fim.
    pub fn reach(&self) -> i64 {
        match self {
            Item::Press(c) if !c.s.hold => c.s.t1(),
            _ => self.end(),
        }
    }
}

/// Tudo o que aparece na janela de tempo, na ordem em que começou. `only`: só o aparelho escolhido
/// na aba, ou (`None`, automático) teclado e controle juntos.
pub(crate) fn items(l: &Live, only: Option<Device>, from: i64, now: i64) -> Vec<Item<'_>> {
    // As séries primeiro, a janela depois: os toques que saem dela não diminuem o "×n".
    let marks: Vec<&Mark> = l.marks.iter().filter(|m| only.is_none_or(|d| d == m.device) && m.t0 <= now).collect();
    // Congelada, a linha para no meio: o que soltou depois ainda conta como apertado.
    let end = |m: &Mark| m.t1.unwrap_or(now).min(now);
    let taps = marks.iter().map(|m| Tap { key: m.src, window: series::window(m.cmd), slot: m.slot, t: m.t0, end: end(m) });
    let chips = series::group(taps).into_iter().map(|s| {
        let (first, last) = (marks[s.first], marks[s.last]);
        let closed = l.switches.iter().map(|x| x.0).find(|t| *t > s.t1()).unwrap_or(i64::MAX);
        Chip { first, last, window: series::window(first.cmd), open: last.t1.is_none_or(|t| t > now), closed, s }
    });
    let mut out: Vec<Item> = chips.map(Item::Press).collect();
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
pub(crate) fn track(look: &Look, team: &Team, who: Option<u8>) -> (Color32, f32) {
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
    pub(crate) fn of(m: &'a Mark, team: &'a Team) -> Face<'a> {
        match (team.icon(m.slot, m.skill), m.icon) {
            (Some(t), _) => Face::Skill(t),
            (None, Some(i)) => Face::Action(i),
            _ => Face::Cap(m.cap),
        }
    }
}

/// Tempo em segundos ("0,32 s").
pub(crate) fn gap_text(ms: i64) -> String {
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
pub(crate) fn pulse(p: &Painter, c: Pos2, r: f32, color: Color32, age: i64, a: f32) {
    let k = age as f32 / PULSE_MS;
    if (0.0..1.0).contains(&k) {
        let e = ease_out(k);
        p.circle_stroke(c, r + 2.0 + 12.0 * e, Stroke::new(1.5, alpha(mix(color, STAR, 0.3), (1.0 - e) * 0.7 * a)));
    }
}

pub(crate) fn empty_hint(p: &Painter, at: Pos2, align: Align2, text: &str, a: f32) {
    p.text(at, align, text, FontId::new(12.0, FontFamily::Proportional), alpha(MUTED, a));
}

/// O nome do que está num nó ("Ataque ×3", "Changli entrou").
fn title(it: &Item, team: &Team) -> String {
    match it {
        Item::Switch(_, slot, _) => team.slot(Some(*slot)).map_or_else(|| format!("Troca {}", slot + 1), |s| format!("{} entrou", s.name)),
        Item::Press(c) if c.s.n() > 1 => format!("{} ×{}", c.label(), c.s.n()),
        Item::Press(c) => c.label().to_owned(),
    }
}

/// O balão do nó embaixo do mouse: o que foi, por quanto tempo e quanto depois do anterior.
/// Fica em cima do nó ou, sem espaço, embaixo dele; nunca sai da área.
pub(crate) fn tip(p: &Painter, node: Rect, it: &Item, before: Option<&Item>, team: &Team, look: &Look) {
    let color = look.color(team, it.slot());
    let a = look.a;
    let mut lines: Vec<(&str, String)> = Vec::new();
    if let Item::Press(c) = it {
        if c.s.n() > 1 {
            lines.push(("Do primeiro ao último toque", gap_text(c.s.t1() - c.s.t0())));
        } else {
            lines.push((if c.open { "Segurando há" } else { "Apertado por" }, gap_text(c.dur())));
        }
    }
    // Começou com o anterior ainda em andamento: não há tempo entre os dois.
    let after = before.filter(|b| it.t0() >= b.end()).map(|b| {
        let who = match b {
            Item::Switch(_, slot, _) => team.slot(Some(*slot)).map_or("trocar".to_owned(), |s| format!("{} entrar", s.name)),
            Item::Press(_) => title(b, team),
        };
        (format!("Depois de {who}"), gap_text(it.t0() - b.end()))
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

/// Legenda do trilho: o nome da última ação e de quem está em campo, encostada no "agora".
pub fn caption(p: &Painter, right_top: Pos2, l: &Live, team: &Team, look: &Look) {
    let Some(t) = l.word(look.now) else { return };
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

/// A ordem das linhas, de cima para baixo: o que ainda está sendo apertado, do que começou por
/// último ao primeiro, e depois o resto, pelo último toque.
fn rows(all: &[Item], now: i64) -> Vec<usize> {
    let going = |i: &usize| matches!(&all[*i], Item::Press(c) if c.going(now));
    let (mut top, mut rest): (Vec<usize>, Vec<usize>) = (0..all.len()).partition(going);
    top.reverse();
    rest.sort_by_key(|i| (std::cmp::Reverse(all[*i].reach()), std::cmp::Reverse(*i)));
    top.extend(rest);
    top
}

/// Lista vertical; devolve true enquanto algo se mexe nela.
pub fn list(p: &Painter, rect: Rect, l: &Live, team: &Team, only: Option<Device>, span_ms: i64, look: &Look) -> bool {
    let Look { a, now, .. } = *look;
    let all = items(l, only, now - span_ms, now);
    let order = rows(&all, now);
    let fit = (rect.height() / ROW_H).floor().max(1.0) as usize;
    let newest_age = all.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    let life = if look.empty.is_some() { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    if a * life <= 0.01 {
        return false;
    }
    // O fundo só vai até onde há linhas (uma lista curta não escurece a tela à toa).
    let filled = if all.is_empty() { 1 } else if look.empty.is_some() { fit } else { all.len().min(fit) } as f32 * ROW_H;
    let bg = Rect::from_min_size(rect.min, vec2(rect.width(), filled)).expand2(vec2(10.0, 8.0));
    vignette(p, bg, (look.back * 1.5).min(0.95) * a * life, (14.0, rect.width() * 0.3), 14.0);
    let Some(top) = order.first().map(|i| &all[*i]) else {
        if let Some(text) = look.empty {
            empty_hint(p, pos2(rect.left() + 14.0, rect.top() + ROW_H / 2.0), Align2::LEFT_CENTER, text, a);
        }
        return false;
    };
    let clip = p.with_clip_rect(rect.expand2(vec2(10.0, 4.0)).intersect(p.clip_rect()));
    let enter = ease_out((now - top.t0()) as f32 / ENTER_MS);
    // A nova entra em cima e empurra as outras uma linha para baixo.
    let shift = -(1.0 - enter) * ROW_H;
    let nx = rect.left() + LIST_X;
    // Quanto cada linha aparece: some com a idade, no fim da coluna e entrando.
    let shows = |i: usize, it: &Item| {
        let y = rect.top() + i as f32 * ROW_H + shift;
        let depth = 1.0 - 0.5 * (i as f32 / fit as f32);
        let fade_t = 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);
        let bottom = ((rect.bottom() - y - ROW_H) / ROW_H + 1.0).clamp(0.0, 1.0);
        a * depth * fade_t * bottom * if i == 0 { enter } else { 1.0 }
    };
    let seen: Vec<(usize, f32)> = order.iter().take(fit + 1).enumerate().map(|(i, k)| (*k, shows(i, &all[*k]))).collect();
    // O trilho em pé, ligando os nós, na cor de quem estava em campo entre um e outro.
    for (i, pair) in seen.windows(2).enumerate() {
        let y = rect.top() + (i as f32 + 0.5) * ROW_H + shift;
        let (color, k) = track(look, team, all[pair[1].0].slot());
        clip.line_segment([pos2(nx, y), pos2(nx, y + ROW_H)], Stroke::new(3.0, alpha(color, 0.7 * k * pair[1].1)));
    }
    let mut over = None;
    for (i, &(k, ia)) in seen.iter().enumerate() {
        if ia <= 0.01 {
            continue;
        }
        let it = &all[k];
        let cy = rect.top() + (i as f32 + 0.5) * ROW_H + shift;
        let row = Rect::from_x_y_ranges(rect.x_range(), cy - ROW_H / 2.0..=cy + ROW_H / 2.0);
        if look.mouse.is_some_and(|q| row.contains(q)) {
            clip.rect_filled(row.shrink2(vec2(0.0, 1.0)), 8.0, alpha(STAR, 0.09 * a));
            over = Some((row, k));
        }
        let tx = nx + 25.0;
        let first = i == 0;
        let (cap, color) = match it {
            Item::Switch(t, slot, _) => {
                let color = look.color(team, Some(*slot));
                if first {
                    pulse(&clip, pos2(nx, cy), 15.0, color, now - t, ia);
                }
                portrait(&clip, pos2(nx, cy), 15.0, *slot, team, look, ia);
                let name = team.slot(Some(*slot)).map_or_else(|| format!("Troca {}", slot + 1), |s| s.name.clone());
                clip.text(pos2(tx, cy), Align2::LEFT_CENTER, name, FontId::new(14.0, strong()), alpha(mix(color, STAR, 0.35), ia));
                (None, color)
            }
            Item::Press(c) => {
                let m = c.first;
                let color = look.color(team, m.slot);
                let going = c.going(now);
                if first || going {
                    pulse(&clip, pos2(nx, cy), 13.5, color, now - c.s.t1(), ia);
                }
                node(&clip, pos2(nx, cy), 13.5, color, Face::of(m, team), ia);
                let mut job = egui::text::LayoutJob::default();
                job.append(c.label(), 0.0, fmt(14.0, strong(), alpha(if first || going { STAR } else { TEXT }, ia)));
                if c.s.n() > 1 {
                    job.append(&format!("×{}", c.s.n()), 6.0, fmt(13.0, strong(), alpha(mix(color, STAR, 0.4), ia)));
                }
                // Segurado: quanto tempo (o que a ficha do personagem pede para segurar).
                if c.s.hold {
                    job.append(&gap_text(c.dur()), 6.0, fmt(12.0, FontFamily::Proportional, alpha(mix(color, STAR, 0.4), ia)));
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
        if let Some(older) = k.checked_sub(1).map(|k| &all[k]).filter(|_| look.gaps) {
            let gap = it.t0() - older.end();
            if gap >= 0 {
                clip.text(pos2(x, cy), Align2::RIGHT_CENTER, format!("+{}", gap_text(gap)), FontId::new(12.0, strong()), alpha(TEXT, 0.95 * ia));
            }
        }
    }
    if let Some((r, k)) = over {
        tip(p, r, &all[k], k.checked_sub(1).map(|k| &all[k]), team, look);
    }
    true
}
