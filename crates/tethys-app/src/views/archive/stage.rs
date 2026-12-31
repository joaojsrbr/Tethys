//! O palco do Arquivo: a cena viva de quem fala, na tela inteira.
//!
//! Quem passa a falar abre um círculo a partir de onde se clicou (o retrato na régua, um nome no texto) e a
//! cena de antes fica por baixo até ele cobrir tudo. O círculo espera a arte chegar, por pouco tempo: sem
//! ela, abre com a arte parada e a cena entra por cima quando fica pronta.
//!
//! Uma cena tem de 1 a 9 MB. Quem só passa pelas vozes não baixa nada: a cena que ainda não está aqui é
//! pedida depois de [`PARK`] segundos na mesma pessoa.

use crate::app::Store;
use crate::assets::{self, Fit};
use crate::scene::{self, Screen, Shot};
use crate::theme::{self, *};
use crate::{motion, views};
use egui::{lerp, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Vec2};

/// Quanto a abertura do círculo dura, e o raio (pt) de onde ele sai.
const OPEN: f32 = 0.62;
const SEED: f32 = 20.0;
/// Quanto a borda do círculo leva para sumir (pt): só o bastante para não serrilhar.
const RIM: f32 = 1.5;
/// Quanto o círculo espera a arte (s).
const WAIT: f64 = 0.45;
/// Parada na mesma voz antes de baixar a cena (s).
const PARK: f64 = 0.4;
/// Camadas vivas ao mesmo tempo: a que está inteira e as que se abrem.
const LAYERS: usize = 3;

struct Layer {
    who: u32,
    at: Pos2,
    /// A tela à parte em que a cena dela é montada.
    slot: u8,
    asked: f64,
    /// Quando o círculo começou a abrir. `None` = ainda esperando a arte.
    open: Option<f64>,
}

#[derive(Default)]
pub struct Stage {
    layers: Vec<Layer>,
    /// Quem fala e desde quando.
    parked: (u32, f64),
    pass: u64,
}

impl Stage {
    /// Pinta `who` em `area`. `from` é de onde o círculo sai quando a pessoa muda; `text`, onde a fala
    /// começa: no celular a noite sobe até ela.
    pub fn paint(&mut self, p: &Painter, store: &Store, area: Rect, who: u32, from: Option<Pos2>, text: f32) {
        let ctx = p.ctx();
        let (now, still) = (ctx.input(|i| i.time), theme::reduced(ctx));
        let pass = ctx.cumulative_pass_nr();
        if self.pass + 1 < pass || still {
            // Chegou de outra tela, ou sem movimento: a pessoa já está lá.
            self.layers.retain(|l| l.who == who && l.open.is_some());
        }
        self.pass = pass;
        if self.parked.0 != who {
            self.parked = (who, now);
        }
        self.call(who, from.unwrap_or_else(|| home(area)), now);

        // Quantas ainda se abrem: a próxima espera a vez, e só a última pedida conta.
        let growing = self.layers.iter().filter(|l| l.open.is_some_and(|t| now - t < OPEN as f64)).count();
        if let Some(l) = self.layers.last_mut().filter(|l| l.open.is_none()) {
            let ready = still || arrived(ctx, store, l.who, area) || now - l.asked > WAIT;
            if ready && growing < LAYERS - 1 {
                l.open = Some(now);
            }
            ctx.request_repaint();
        }
        // Quem já cobriu tudo dispensa as de baixo.
        if let Some(full) = self.layers.iter().rposition(|l| l.open.is_some_and(|t| now - t >= OPEN as f64)) {
            self.layers.drain(..full);
        }
        p.rect_filled(area, 0.0, BASE);
        for (i, l) in self.layers.iter().enumerate() {
            let want = if l.who == who { now - self.parked.1 } else { 0.0 };
            match l.open {
                Some(t) => {
                    let k = ((now - t) as f32 / OPEN).clamp(0.0, 1.0);
                    if k < 1.0 {
                        ctx.request_repaint();
                    }
                    let far = [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()].iter().map(|c| c.distance(l.at)).fold(0.0, f32::max);
                    let disc = (k < 1.0 && !(i == 0 && self.layers.len() == 1)).then(|| (l.at, lerp(SEED..=far + 4.0, 1.0 - (1.0 - k).powi(4))));
                    layer(p, store, area, l, disc, want);
                }
                None => warm(p, area, l, want),
            }
        }
        let text = ctx.animate_value_with_time(egui::Id::unique("archive_veil"), text, if still { 0.0 } else { motion::SETTLE });
        veil(p, area, theme::compact(ctx).then_some(text));
    }

    /// `who` no topo da pilha. Quem ainda não tinha começado a abrir dá o lugar.
    fn call(&mut self, who: u32, at: Pos2, now: f64) {
        if self.layers.last().is_some_and(|l| l.who == who) {
            return;
        }
        self.layers.pop_if(|l| l.open.is_none());
        if self.layers.last().is_some_and(|l| l.who == who) {
            return;
        }
        let first = self.layers.is_empty();
        let slot = (0..LAYERS as u8 + 1).find(|s| self.layers.iter().all(|l| l.slot != *s)).unwrap_or(0);
        self.layers.push(Layer { who, at, slot, asked: now, open: first.then_some(now - OPEN as f64) });
    }
}

/// De onde o círculo sai quando não houve clique (setas do teclado): o rosto.
fn home(area: Rect) -> Pos2 {
    pos2(area.left() + area.width() * 0.66, area.top() + area.height() * 0.3)
}

fn shot(area: Rect, phone: bool) -> Shot {
    let (w, h) = (area.width(), area.height());
    let (at, tall) = if phone { (vec2(w * 0.5, h * 0.21), h * 0.8) } else { (vec2(w * 0.63, h * 0.34), (h * 1.32).max(w * 0.86)) };
    Shot::full(area, area.min + at, tall)
}

/// A cena de `who`, se há uma e já é hora de pedi-la.
fn living(ctx: &egui::Context, who: u32, parked: f64) -> Option<scene::Living> {
    let l = scene::living(who)?;
    if parked > PARK || scene::near(l.id) {
        return Some(l);
    }
    if parked > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(PARK - parked + 0.01));
    }
    None
}

/// A arte de `who` já pode aparecer: a cena, se ela está aqui, ou a parada.
fn arrived(ctx: &egui::Context, store: &Store, who: u32, area: Rect) -> bool {
    match scene::living(who).filter(|l| scene::near(l.id)) {
        Some(l) => scene::period(ctx, l.id).is_some(),
        None => still_art(store, who).0.is_none_or(|u| assets::texture(ctx, &u, vec2(1.0, 1.0) * area.height(), Fit::Contain).is_some()),
    }
}

/// A arte de corpo e o banner oficial.
fn still_art(store: &Store, who: u32) -> (Option<String>, Option<String>) {
    let d = store.detail(who);
    let uri = |a: &Option<String>| a.as_deref().filter(|a| store.has_asset(a)).map(|a| store.asset_uri(a));
    d.map_or((None, None), |d| (uri(&d.art.card), uri(&d.art.banner)))
}

fn take(ctx: &egui::Context, l: &Layer, live: scene::Living, area: Rect, disc: Option<(Pos2, f32)>) -> Option<scene::Take> {
    let period = scene::period(ctx, live.id).unwrap_or(1.0) as f64;
    let t = if theme::reduced(ctx) { 0.0 } else { ctx.input(|i| i.time % period) as f32 };
    let mut s = shot(area, theme::compact(ctx));
    if let Some((at, r)) = disc {
        (s.iris, s.open, s.feather) = (at, r, RIM / r);
    }
    scene::take(ctx, Screen::Side(l.slot), live.id, area, s, t)
}

/// Quem espera a vez: os arquivos sobem para a placa sem aparecer.
fn warm(p: &Painter, area: Rect, l: &Layer, parked: f64) {
    if let Some(t) = living(p.ctx(), l.who, parked).and_then(|live| take(p.ctx(), l, live, area, None)) {
        scene::warm(p, t);
    }
}

/// Uma pessoa, inteira ou dentro de `disc`.
fn layer(p: &Painter, store: &Store, area: Rect, l: &Layer, disc: Option<(Pos2, f32)>, parked: f64) {
    let ctx = p.ctx();
    match disc {
        Some((c, r)) => p.circle_filled(c, r - RIM, BASE),
        None => p.rect_filled(area, 0.0, BASE),
    };
    let phone = theme::compact(ctx);
    let live = living(ctx, l.who, parked);
    let seen = live.map_or(0.0, |s| scene::presence(ctx, s.id));
    let (card, banner) = still_art(store, l.who);
    let back = if live.is_some_and(|s| s.set) { 1.0 - seen } else { 1.0 };
    if let Some(b) = banner.filter(|_| back > 0.0) {
        image(p, &b, area, area, Fit::Cover, vec2(0.7, 0.35), 0.5 * back, disc, 0.0);
    }
    if let Some(c) = card.filter(|_| seen < 1.0) {
        let h = area.height();
        let r = if phone { Rect::from_min_size(pos2(area.left() - area.width() * 0.02, area.top() + h * 0.05), vec2(area.width() * 1.1, h * 0.64)) } else { Rect::from_min_max(pos2(area.right() - area.width() * 0.08 - h * 0.72, area.top() + h * 0.04), pos2(area.right() - area.width() * 0.08, area.bottom())) };
        image(p, &c, r, area, Fit::Contain, vec2(0.5, if phone { 0.0 } else { 1.0 }), 1.0 - seen, disc, 0.09);
    }
    if let Some(t) = live.and_then(|s| take(ctx, l, s, area, disc)) {
        if scene::pose(p, t, 1.0) > 0.0 && !theme::reduced(ctx) {
            motion::ambient(ctx, 16);
        }
    }
}

/// `uri` em `rect`, sem sair de `area` nem de `disc`, com os lados sumindo em `fade` da largura. O egui só
/// recorta em retângulo: a imagem vira uma grade, e as casas na borda do círculo são cortadas por ele.
#[allow(clippy::too_many_arguments)]
fn image(p: &Painter, uri: &str, rect: Rect, area: Rect, fit: Fit, focus: Vec2, alpha: f32, disc: Option<(Pos2, f32)>, fade: f32) {
    let ctx = p.ctx();
    let tex = assets::texture(ctx, uri, rect.size(), fit);
    let a = alpha * ctx.animate_bool_with_time(egui::Id::unique(("archive_art", uri)), tex.is_some(), motion::SETTLE);
    let Some(tex) = tex.filter(|_| a > 0.0) else { return };
    let img = tex.size.max(Vec2::splat(1.0));
    let k = rect.size() / img;
    let k = if fit == Fit::Cover { k.max_elem() } else { k.min_elem() };
    let full = Rect::from_min_size(rect.min + (rect.size() - img * k) * focus, img * k);
    let vis = full.intersect(area);
    if !vis.is_positive() {
        return;
    }
    let side = |x: f32| if fade > 0.0 { views::ease_in_out_cubic((((x - full.left()).min(full.right() - x)) / (full.width() * fade)).clamp(0.0, 1.0)) } else { 1.0 };
    let mut m = Mesh::with_texture(tex.id);
    let n = if disc.is_some() || fade > 0.0 { 28 } else { 1 };
    let at = |i: usize, j: usize| vis.min + vis.size() * vec2(i as f32, j as f32) / n as f32;
    for j in 0..n {
        for i in 0..n {
            let quad = vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let poly = match disc {
                Some((c, r)) => cut(quad, c, r),
                None => quad,
            };
            let base = m.vertices.len() as u32;
            for q in &poly {
                m.vertices.push(egui::epaint::Vertex { pos: *q, uv: ((*q - full.min) / full.size()).to_pos2(), color: Color32::WHITE.gamma_multiply(a * side(q.x)) });
            }
            for k in 1..(poly.len() as u32).saturating_sub(1) {
                m.add_triangle(base, base + k, base + k + 1);
            }
        }
    }
    p.with_clip_rect(area.intersect(p.clip_rect())).add(m);
}

/// A parte de `poly` (convexo e pequeno) dentro do círculo. Nesse tamanho a borda é uma reta entre os dois
/// pontos em que ele corta os lados.
fn cut(poly: Vec<Pos2>, c: Pos2, r: f32) -> Vec<Pos2> {
    let inside = |q: Pos2| q.distance(c) <= r;
    let n = poly.iter().filter(|q| inside(**q)).count();
    if n == poly.len() {
        return poly;
    }
    if n == 0 {
        // Um círculo menor que a casa: ele inteiro, se o meio está nela.
        let b = Rect::from_points(&poly);
        let hit = b.contains(c) && r * 2.0 < b.width().min(b.height());
        return if hit { (0..12).map(|k| c + Vec2::angled(k as f32 / 12.0 * std::f32::consts::TAU) * r).map(|q| b.clamp(q)).collect() } else { vec![] };
    }
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if inside(*a) {
            out.push(*a);
        }
        if inside(*a) != inside(b) {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                if inside(a.lerp(b, mid)) == inside(*a) { lo = mid } else { hi = mid }
            }
            out.push(a.lerp(b, lo));
        }
    }
    out
}

/// A noite atrás do texto: à esquerda e no pé, ou só do pé no celular, a partir de `phone`, o alto da fala.
fn veil(p: &Painter, area: Rect, phone: Option<f32>) {
    let (w, h) = (area.width(), area.height());
    if let Some(text) = phone {
        let t = ((text - area.top()) / h).clamp(0.16, 0.5);
        ramp(p, area, false, &[(0.0, 0.0), (t - 0.10, 0.0), (t + 0.01, 0.66), (t + 0.16, 0.92), (0.72, 1.0), (1.0, 1.0)]);
        return;
    }
    let reach = (0.62 * w).max(900.0).min(w);
    ramp(p, Rect::from_min_size(area.min, vec2(reach, h)), true, &[(0.0, 0.95), (0.42, 0.86), (0.72, 0.46), (1.0, 0.0)]);
    let foot = (h * 0.27).max(300.0).min(h);
    ramp(p, Rect::from_min_max(pos2(area.left(), area.bottom() - foot), area.max), false, &[(0.0, 0.0), (0.62, 0.90), (1.0, 1.0)]);
}

/// Um degradê da cor de fundo com paradas (onde, quanto), suave entre elas.
fn ramp(p: &Painter, r: Rect, across: bool, stops: &[(f32, f32)]) {
    const STEPS: usize = 40;
    let mut m = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let j = stops.iter().rposition(|s| s.0 <= t).unwrap_or(0).min(stops.len() - 2);
        let ((t0, a0), (t1, a1)) = (stops[j], stops[j + 1]);
        let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
        let c = with_alpha(BASE, lerp(a0..=a1, k * k * (3.0 - 2.0 * k)));
        let (a, b) = if across { let x = lerp(r.x_range(), t); (pos2(x, r.top()), pos2(x, r.bottom())) } else { let y = lerp(r.y_range(), t); (pos2(r.left(), y), pos2(r.right(), y)) };
        m.colored_vertex(a, c);
        m.colored_vertex(b, c);
        if i > 0 {
            let v = i as u32 * 2;
            m.add_triangle(v - 2, v - 1, v);
            m.add_triangle(v - 1, v, v + 1);
        }
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_casa_na_borda_do_circulo_e_cortada() {
        let q = || vec![pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
        assert_eq!(cut(q(), pos2(5.0, 5.0), 50.0).len(), 4);
        assert!(cut(q(), pos2(100.0, 5.0), 20.0).is_empty());
        let part = cut(q(), pos2(0.0, 5.0), 8.0);
        assert!(part.iter().all(|p| p.distance(pos2(0.0, 5.0)) < 8.01) && part.len() >= 4);
    }

    #[test]
    fn trocas_rapidas_nao_empilham() {
        let mut s = Stage::default();
        s.call(1, Pos2::ZERO, 0.0);
        assert!(s.layers[0].open.is_some(), "a primeira já entra inteira");
        for who in 2..20 {
            s.call(who, Pos2::ZERO, 1.0);
        }
        assert_eq!(s.layers.iter().map(|l| l.who).collect::<Vec<_>>(), [1, 19]);
        assert!(s.layers[0].slot != s.layers[1].slot);
        // Voltou para quem ainda está na tela antes de a outra abrir: nada se move.
        s.call(1, Pos2::ZERO, 1.1);
        assert_eq!(s.layers.len(), 1);
    }
}
