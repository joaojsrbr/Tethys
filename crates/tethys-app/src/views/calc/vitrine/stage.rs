//! A arte do cartão: a cena viva de cada pessoa na faixa dela, sobre o banner escurecido, ou a arte parada
//! de quem não tem cena.

use super::super::super::*;
use super::card::{Format, View};
use super::data::{Card, Face};
use super::pen::Pen;
use crate::assets::{self, Fit};
use crate::scene::{self, Screen, Shot, Take};
use egui::{lerp, pos2, vec2, Context, Pos2};

/// O cartão num instante da passagem de um formato para outro: tamanho, enquadramento e onde a faixa de
/// cada pessoa começa e termina (fração da largura).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub w: f32,
    pub h: f32,
    /// De quem é o enquadramento `view`; as outras faixas usam o do time.
    pub who: usize,
    pub view: View,
    pub team: View,
    pub cut: [f32; 4],
}

impl Frame {
    /// `n` pessoas no time.
    pub fn new(f: Format, who: usize, n: usize, view: View, team: View) -> Frame {
        let [w, h] = f.size();
        let cut = std::array::from_fn(|i| if f == Format::Team { (i as f32 / n.max(1) as f32).min(1.0) } else if i > who { 1.0 } else { 0.0 });
        Frame { w, h, who, view, team, cut }
    }
    pub fn towards(self, to: Frame, e: f32) -> Frame {
        let f = |a: f32, b: f32| lerp(a..=b, e);
        let v = |a: View, b: View| View { x: f(a.x, b.x), y: f(a.y, b.y), z: a.z * (b.z / a.z).powf(e) };
        Frame { w: f(self.w, to.w), h: f(self.h, to.h), who: to.who, view: v(self.view, to.view), team: v(self.team, to.team), cut: std::array::from_fn(|i| f(self.cut[i], to.cut[i])) }
    }
    /// A faixa de `i`, em unidades do cartão, se dá para ver.
    fn lane(&self, i: usize) -> Option<Rect> {
        let r = Rect::from_min_max(pos2(self.cut[i.min(3)] * self.w, 0.0), pos2(self.cut[(i + 1).min(3)] * self.w, self.h));
        (r.width() > 1.0).then_some(r)
    }
    fn view(&self, i: usize) -> View {
        if i == self.who { self.view } else { self.team }
    }
}

/// O que há de animado de `f`, se ainda pode aparecer.
fn living(f: &Face) -> Option<scene::Living> {
    scene::living(f.id)
}

/// Quanto dura a volta da cena de `f` (s).
pub fn period(ctx: &Context, f: &Face) -> Option<f32> {
    scene::period(ctx, living(f)?.id)
}

/// As cenas do instante `at` (0–1) de uma volta de `secs`, com o canto do cartão em `o` e `k` pontos por
/// unidade, e de quem é cada uma. Numa volta comum a várias, cada cena dá um número inteiro de voltas
/// dela: o fim emenda no começo.
#[allow(clippy::too_many_arguments)]
pub fn takes(ctx: &Context, card: &Card, fr: &Frame, o: Pos2, k: f32, at: f64, secs: f32, screen: impl Fn(u8) -> Screen) -> Vec<(usize, Take)> {
    let lanes = card.faces.iter().enumerate().filter_map(|(i, f)| Some((i, f, fr.lane(i)?)));
    lanes.filter_map(|(i, f, lane)| Some((i, take(ctx, f, lane, fr.view(i), fr.h, o, k, at, secs, screen(i as u8))?))).collect()
}

#[allow(clippy::too_many_arguments)]
fn take(ctx: &Context, f: &Face, lane: Rect, v: View, h: f32, o: Pos2, k: f32, at: f64, secs: f32, screen: Screen) -> Option<Take> {
    let live = living(f)?;
    let area = Rect::from_min_size(o + lane.min.to_vec2() * k, lane.size() * k);
    let own = scene::period(ctx, live.id).unwrap_or(1.0);
    let laps = (secs / own).round().max(1.0) as f64;
    let shot = Shot::full(area, area.min + vec2(v.x * lane.width(), v.y * h) * k, 900.0 * v.z * k);
    scene::take(ctx, screen, live.id, area, shot, ((at * laps).fract() * own as f64) as f32)
}

/// Todas as cenas que o cartão mostra já estão na placa?
pub fn ready(ctx: &Context, card: &Card, fr: &Frame) -> bool {
    card.faces.iter().enumerate().filter(|(i, _)| fr.lane(*i).is_some()).all(|(_, f)| living(f).is_none_or(|l| scene::period(ctx, l.id).is_some()))
}

/// O fundo parado: noite, o banner escurecido e, em quem não tem nada animado, a arte inteira.
pub fn back(pen: &Pen, card: &Card, fr: &Frame) {
    pen.fill(0.0, 0.0, fr.w, fr.h, 0.0, BASE);
    for (i, f) in card.faces.iter().enumerate() {
        if let Some(lane) = fr.lane(i) {
            ground(pen, f, lane, fr.view(i), fr.h);
        }
    }
}

pub fn ground(pen: &Pen, f: &Face, lane: Rect, v: View, h: f32) {
    let clip = pen.p.with_clip_rect(pen.rect(lane.left(), 0.0, lane.width(), h).intersect(pen.p.clip_rect()));
    let pen = &Pen { p: &clip, ..*pen };
    if let Some(b) = &f.back {
        Pen { alpha: pen.alpha * 0.34, ..*pen }.image(b, lane, Fit::Cover, 0.0);
    }
    if living(f).is_some() {
        return;
    }
    // A arte de formação: o rosto fica perto do alto, no meio.
    if let Some((a, size)) = f.art.as_ref().and_then(|a| Some((a, assets::original_size(a)?))) {
        let tall = 900.0 * v.z * ART_TALL;
        let s = vec2(tall * size.x / size.y, tall);
        let face = lane.min + vec2(v.x * lane.width(), v.y * h);
        pen.image(a, Rect::from_min_size(face - s * ART_FACE, s), Fit::Contain, 0.0);
    }
}

/// Altura da arte de formação em relação à da cena, e onde o rosto está nela.
const ART_TALL: f32 = 1.05;
const ART_FACE: Vec2 = Vec2::new(0.5, 0.22);
