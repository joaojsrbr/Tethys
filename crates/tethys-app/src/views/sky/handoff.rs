//! Passagem entre o Céu do Tethys e a grade de Resonators.
//!
//! - **Céu → Resonators:** cada estrela sai do ponto em que estava no céu, voa em arco até o card
//!   do mesmo Resonator e se abre nele (um contorno de luz cresce do ponto até o card, e o card
//!   acende por dentro). Em cascata, na ordem da grade. A noite do céu se desfaz por cima da tela
//!   nova, e as estrelas sem card à vista se apagam onde estão.
//! - **Resonators → Céu:** o contrário: cada card se fecha num ponto de luz e voa de volta para a
//!   sua estrela, que acende quando ele pousa (no lugar da varredura de entrada do céu).
//!
//! Quem desenha as telas só registra onde está cada coisa (`record_stars`, `card`, `star`); o voo
//! é pintado por cima de tudo em `paint`. Com "Reduzir movimento" não há voo.

use crate::theme::{mix, with_alpha, R_PANEL, STAR};
use egui::{vec2, Color32, Id, Pos2, Rect, Stroke};
use std::collections::HashMap;
use std::sync::Arc;

/// Duração do voo de cada luz (s).
const FLY: f32 = 0.66;
/// Atraso entre uma luz e a próxima, e o atraso máximo (a cascata não se arrasta).
const STAGGER: f32 = 0.016;
const STAGGER_MAX: f32 = 0.34;
/// Quanto a noite do céu leva para se desfazer sobre a grade (s).
const VEIL: f32 = 0.42;

#[derive(Clone, Copy)]
struct Light {
    /// Retângulo (um ponto, para estrela).
    rect: Rect,
    color: Color32,
    alpha: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    ToGrid,
    ToSky,
}

#[derive(Clone)]
struct Run {
    dir: Dir,
    t0: f64,
    from: Arc<HashMap<u32, Light>>,
    /// Ordem da cascata: na ordem em que a tela nova registrou cada alvo.
    order: HashMap<u32, usize>,
}

/// Onde cada coisa está num quadro.
#[derive(Clone, Default)]
struct Frame {
    nr: u64,
    at: HashMap<u32, Light>,
}

fn key(s: &str) -> Id {
    Id::unique(("sky_handoff", s))
}

fn frame_nr(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr()
}

/// Guarda um registro do quadro atual (zera o mapa quando o quadro muda).
fn put(ctx: &egui::Context, k: Id, id: u32, l: Light) {
    let nr = frame_nr(ctx);
    ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(k);
        if f.nr != nr {
            f.nr = nr;
            f.at.clear();
        }
        f.at.insert(id, l);
    });
}

/// O céu, uma vez por quadro: onde cada estrela visível está (tela), a cor e a opacidade.
pub fn record_stars(ctx: &egui::Context, list: Vec<(u32, Pos2, Color32, f32)>) {
    let at = list.into_iter().map(|(id, p, c, a)| (id, Light { rect: Rect::from_center_size(p, vec2(0.0, 0.0)), color: c, alpha: a })).collect();
    // O número do quadro sai antes: ler o contexto dentro do `data_mut` trava (a trava não é
    // reentrante).
    let nr = frame_nr(ctx);
    ctx.data_mut(|d| d.insert_temp(key("stars"), Frame { nr, at }));
}

/// Onde a estrela `id` estava no último quadro do céu (tela), se estava visível.
pub fn star_at(ctx: &egui::Context, id: u32) -> Option<egui::Pos2> {
    ctx.data(|d| d.get_temp::<Frame>(key("stars"))).and_then(|f| f.at.get(&id).filter(|l| l.alpha > 0.05).map(|l| l.rect.center()))
}

/// Começa a passagem (chamado na troca de tela). Parte do último quadro da tela que saiu.
pub fn start(ctx: &egui::Context, dir: Dir, reduced: bool) {
    let src = match dir {
        Dir::ToGrid => key("stars"),
        Dir::ToSky => key("cards"),
    };
    let from = ctx.data(|d| d.get_temp::<Frame>(src)).map(|f| f.at).unwrap_or_default();
    if reduced || from.is_empty() {
        ctx.data_mut(|d| d.remove::<Run>(key("run")));
        return;
    }
    let t0 = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(key("run"), Run { dir, t0, from: Arc::new(from), order: HashMap::new() }));
    ctx.request_repaint();
}

fn run(ctx: &egui::Context, dir: Dir) -> Option<Run> {
    let r = ctx.data(|d| d.get_temp::<Run>(key("run")))?;
    (r.dir == dir).then_some(r)
}

/// Passagem para o céu em curso (o céu deixa a varredura de entrada de lado).
pub fn to_sky(ctx: &egui::Context) -> bool {
    run(ctx, Dir::ToSky).is_some()
}

/// Progresso (0–1) do voo de `id`, já com o atraso da cascata.
fn progress(r: &Run, now: f64, idx: usize) -> f32 {
    let delay = (idx as f32 * STAGGER).min(STAGGER_MAX);
    ((now - r.t0) as f32 - delay) / FLY
}

/// Registra o alvo `id` neste quadro e devolve a opacidade de quem está lá (0 até a luz chegar).
fn target(ctx: &egui::Context, dir: Dir, id: u32, l: Light) -> f32 {
    let Some(mut r) = run(ctx, dir) else { return 1.0 };
    let n = r.order.len();
    let idx = *r.order.entry(id).or_insert(n);
    if r.order.len() != n {
        ctx.data_mut(|d| d.insert_temp(key("run"), r.clone()));
    }
    put(ctx, key("to"), id, l);
    let now = ctx.input(|i| i.time);
    let k = progress(&r, now, idx);
    ctx.request_repaint();
    if r.from.contains_key(&id) {
        crate::motion::ease_out(((k - 0.74) / 0.26).clamp(0.0, 1.0))
    } else {
        // Sem luz de origem (estava fora da tela): só acende, no seu tempo da cascata.
        crate::motion::ease_out(((k - 0.25) / 0.45).clamp(0.0, 1.0))
    }
}

/// A grade, para cada card visível: registra onde ele está (para a volta ao céu) e devolve a
/// opacidade do card durante a chegada do céu.
pub fn card(ctx: &egui::Context, id: u32, rect: Rect, color: Color32) -> f32 {
    let l = Light { rect, color, alpha: 1.0 };
    put(ctx, key("cards"), id, l);
    target(ctx, Dir::ToGrid, id, l)
}

/// O céu, para cada estrela: a opacidade dela durante a volta da grade.
pub fn star(ctx: &egui::Context, id: u32, pos: Pos2, color: Color32) -> f32 {
    target(ctx, Dir::ToSky, id, Light { rect: Rect::from_center_size(pos, vec2(0.0, 0.0)), color, alpha: 1.0 })
}

/// Ponto de luz (estrela em trânsito).
fn spark(p: &egui::Painter, c: Pos2, col: Color32, a: f32) {
    if a <= 0.003 {
        return;
    }
    super::radial(p, c, vec2(26.0, 26.0), with_alpha(col, 0.32 * a));
    super::radial(p, c, vec2(9.0, 9.0), with_alpha(mix(col, STAR, 0.5), 0.7 * a));
    p.circle_filled(c, 2.2, with_alpha(mix(col, STAR, 0.7), a));
}

/// Contorno de luz entre o ponto e o card (`o` = 0 ponto, 1 card inteiro).
fn outline(p: &egui::Painter, center: Pos2, card: Rect, col: Color32, o: f32, a: f32) {
    if a <= 0.003 {
        return;
    }
    let e = crate::motion::ease_in_out(o);
    let size = vec2(egui::lerp(10.0..=card.width(), e), egui::lerp(10.0..=card.height(), e));
    let c = center + (card.center() - center) * e;
    let r = Rect::from_center_size(c, size);
    let rad = egui::lerp(5.0..=R_PANEL as f32, e);
    p.rect_filled(r, rad, with_alpha(col, 0.16 * a * (1.0 - 0.5 * e)));
    p.rect_stroke(r, rad, Stroke::new(1.2, with_alpha(mix(col, STAR, 0.45), 0.8 * a)), egui::StrokeKind::Inside);
}

/// Pinta a passagem por cima de tudo. Chamar uma vez por quadro, depois das telas.
pub fn paint(ctx: &egui::Context) {
    let Some(r) = ctx.data(|d| d.get_temp::<Run>(key("run"))) else { return };
    let now = ctx.input(|i| i.time);
    let elapsed = (now - r.t0) as f32;
    if elapsed > STAGGER_MAX + FLY + 0.15 {
        ctx.data_mut(|d| d.remove::<Run>(key("run")));
        return;
    }
    ctx.request_repaint();
    let nr = frame_nr(ctx);
    let to = ctx.data(|d| d.get_temp::<Frame>(key("to"))).filter(|f| f.nr == nr).map(|f| f.at).unwrap_or_default();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, key("layer")));
    match r.dir {
        Dir::ToGrid => {
            // A noite do céu se desfaz sobre a tela nova.
            let v = 1.0 - crate::motion::ease_out((elapsed / VEIL).min(1.0));
            if v > 0.0 {
                p.rect_filled(ctx.content_rect(), 0.0, with_alpha(Color32::from_rgb(7, 9, 18), 0.88 * v));
            }
            for (id, f) in r.from.iter() {
                let a0 = f.alpha.min(1.0);
                let Some(t) = to.get(id) else {
                    // Sem card à vista: a estrela se apaga onde está.
                    spark(&p, f.rect.center(), f.color, a0 * (1.0 - elapsed / 0.35).max(0.0));
                    continue;
                };
                let k = progress(&r, now, r.order.get(id).copied().unwrap_or(0));
                if k >= 1.0 {
                    continue;
                }
                if k <= 0.0 {
                    spark(&p, f.rect.center(), f.color, a0);
                    continue;
                }
                // Viagem em arco até o centro do card; perto do fim, o contorno se abre nele.
                let q = crate::motion::ease_in_out((k / 0.7).min(1.0));
                let (a, b) = (f.rect.center(), t.rect.center());
                let side = if id % 2 == 0 { 1.0 } else { -1.0 };
                let n = vec2(-(b - a).y, (b - a).x).normalized() * side * 0.12 * a.distance(b);
                let at = a + (b - a) * q + n * (q * std::f32::consts::PI).sin();
                let open = ((k - 0.58) / 0.42).clamp(0.0, 1.0);
                let lit = a0.max(0.5);
                spark(&p, at, f.color, lit * (1.0 - open));
                if open > 0.0 {
                    outline(&p, b, t.rect, f.color, open, lit * (1.0 - ((k - 0.85) / 0.15).clamp(0.0, 1.0)));
                }
            }
        }
        Dir::ToSky => {
            for (id, f) in r.from.iter() {
                let Some(t) = to.get(id) else { continue };
                let k = progress(&r, now, r.order.get(id).copied().unwrap_or(0));
                if k >= 1.0 {
                    continue;
                }
                let k = k.max(0.0);
                // O card se fecha num ponto e o ponto voa para a estrela.
                let close = (k / 0.34).min(1.0);
                if close < 1.0 {
                    outline(&p, f.rect.center(), f.rect, f.color, 1.0 - close, 1.0);
                }
                let q = crate::motion::ease_in_out(((k - 0.26) / 0.74).clamp(0.0, 1.0));
                let (a, b) = (f.rect.center(), t.rect.center());
                let side = if id % 2 == 0 { 1.0 } else { -1.0 };
                let n = vec2(-(b - a).y, (b - a).x).normalized() * side * 0.12 * a.distance(b);
                let at = a + (b - a) * q + n * (q * std::f32::consts::PI).sin();
                let fade = 1.0 - ((k - 0.86) / 0.14).clamp(0.0, 1.0);
                spark(&p, at, f.color, ((k - 0.18) / 0.12).clamp(0.0, 1.0) * fade);
            }
        }
    }
}
