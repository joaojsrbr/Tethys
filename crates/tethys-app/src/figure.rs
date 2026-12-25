//! A figura de um Resonator e as viagens dela entre o Céu e a ficha. São duas, e cada uma é a mesma
//! imagem nas duas pontas, então não há troca no fim:
//!
//! - **O ícone:** do aro (ou da estrela) no Céu ao avatar da página, e de volta. Cada tela diz a cada
//!   quadro onde o retrato está ([`seat`]); a ida é [`depart`] e [`land`], a volta é [`back`].
//! - **A arte de corpo:** de dentro do sistema de alguém, onde ela está de pé no meio, até a arte grande à
//!   direita da página, e de volta. O lugar dela é um [`Frame`] ([`seat_art`]); a ida é [`depart`] e
//!   [`land_art`], e a volta quem desenha é o próprio sistema ([`Frame::towards`]).

use crate::app::Store;
use crate::assets::{self, Fit};
use crate::motion::{glide, HERO};
use crate::shutter::{self, between};
use crate::theme::{self, element_color, with_alpha};
use crate::views::element_key;
use egui::{pos2, vec2, Color32, Id, Painter, Pos2, Rect, Vec2};
use tethys_sync::model::{Library, Resonator};

/// Onde fica o rosto na arte de corpo e o raio dele (frações da altura).
pub const HEAD: (f32, f32) = (0.16, 0.12);
/// Quanto a página leva para assumir a arte dela depois do pouso (s).
pub const HAND: f32 = 0.18;
/// Fração da volta em que ele já está em cima da estrela.
const NEAR: f32 = 0.86;
/// Quanto dura a onda do pouso (s).
const WAVE: f32 = 0.55;
/// Raio de quem sai de uma estrela sem aro.
const DOT: f32 = 12.0;

/// O que se desenha de cada pessoa: a arte de corpo ou, sem ela, o retrato.
#[derive(Clone, Debug)]
pub struct Look {
    pub id: u32,
    uri: String,
    /// Tamanho original da imagem (px).
    size: Vec2,
    /// O retrato redondo, o mesmo do avatar da ficha.
    pub face: Option<String>,
    pub body: bool,
    pub color: Color32,
}

pub fn look(store: &Store, lib: &Library, r: &Resonator) -> Option<Look> {
    let key = element_key(lib, r);
    let detail = store.detail(r.id);
    let art = detail.as_deref().map(|d| &d.art);
    let card = art.and_then(|a| a.card.as_deref());
    let face = art.and_then(|a| a.portrait.as_deref()).or(r.icon.as_deref()).map(|f| store.asset_uri(f));
    let uri = card.map(|c| store.asset_uri(c)).or(face.clone())?;
    let size = assets::original_size(&uri)?;
    Some(Look { id: r.id, uri, size, face, body: card.is_some(), color: element_color(&key) })
}

impl Look {
    /// O tamanho da imagem inteira com `tall` de altura.
    pub fn sized(&self, tall: f32) -> Vec2 {
        self.size * (tall / self.size.y.max(1.0))
    }
}

/// A arte já está na memória, para desenhar com `tall` pontos de altura? (pede para carregar se não)
pub fn ready(ctx: &egui::Context, look: &Look, tall: f32) -> bool {
    texture(ctx, look, tall).is_some()
}

/// A arte na resolução de quem a desenha com `tall` pontos de altura. As resoluções são poucas: enquanto
/// ela cresce, a troca de uma para a outra não se vê.
fn texture(ctx: &egui::Context, look: &Look, tall: f32) -> Option<egui::TextureId> {
    let size = look.size * (tall / look.size.y).min(1.0 / ctx.pixels_per_point());
    assets::texture(ctx, &look.uri, size, Fit::Contain).map(|t| t.id)
}

/// Como a arte de corpo aparece: onde a imagem inteira cairia, o pedaço dela que se vê e em quantos pontos
/// cada borda desse pedaço some (esquerda, direita, cima, baixo).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub rect: Rect,
    pub view: Rect,
    pub fade: [f32; 4],
}

impl Frame {
    /// De pé e inteira em `rect`, com as pernas se perdendo na noite.
    pub fn standing(rect: Rect) -> Self {
        let (w, h) = (rect.width(), rect.height());
        Self { rect, view: rect, fade: [w * 0.10, w * 0.10, h * 0.03, h * 0.26] }
    }
    /// Só o rosto, num quadrado de borda macia do tamanho de `face`: de onde a figura cresce. `head` = onde
    /// fica o rosto na arte e o raio dele (frações da altura).
    pub fn face(look: &Look, face: Rect, head: (f32, f32)) -> Self {
        let size = look.sized(face.height() / 2.0 / head.1);
        let min = face.center() - vec2(size.x / 2.0, size.y * head.0);
        Self { rect: Rect::from_min_size(min, size), view: face, fade: [face.width() * 0.4; 4] }
    }
    /// Cobrindo `area` com o ponto `focus` da imagem à vista, recortada em `clip`, sumindo na fração
    /// `left` da esquerda: o mesmo enquadramento de `paint_cover_faded`.
    pub fn cover(look: &Look, area: Rect, clip: Rect, focus: Vec2, left: f32) -> Self {
        let size = look.size * (area.width() / look.size.x.max(1.0)).max(area.height() / look.size.y.max(1.0));
        let rect = Rect::from_min_size(area.min - (size - area.size()) * focus, size);
        Self { rect, view: area.intersect(clip), fade: [area.width() * left, 0.0, 0.0, 0.0] }
    }
    /// A caminho de `to`, com `e` de 0 a 1.
    pub fn towards(self, to: Self, e: f32) -> Self {
        Self {
            rect: between(self.rect, to.rect, e),
            view: between(self.view, to.view, e),
            fade: std::array::from_fn(|i| egui::lerp(self.fade[i]..=to.fade[i], e)),
        }
    }
    fn cam(&self) -> shutter::Cam {
        shutter::Cam { at: self.rect.min, size: self.rect.height() }
    }
}

/// A arte de corpo como `f` manda.
pub fn paint(p: &Painter, look: &Look, f: Frame, alpha: f32) {
    let v = f.view.intersect(f.rect);
    if alpha <= 0.0 || !v.is_positive() {
        return;
    }
    let Some(texture) = texture(p.ctx(), look, f.rect.height()) else { return };
    // Cada borda que some vira uma escadinha de colunas (ou linhas), para o degradê ser curvo.
    let stops = |lo: f32, hi: f32, from: f32, to: f32| -> Vec<(f32, f32)> {
        const N: usize = 6;
        let (from, to) = (from.min((hi - lo) / 2.0), to.min((hi - lo) / 2.0));
        let mut out: Vec<(f32, f32)> = vec![];
        for j in 0..=N {
            let x = j as f32 / N as f32;
            out.push((lo + from * x, if from > 0.5 { smooth(x) } else { 1.0 }));
        }
        for j in (0..=N).rev() {
            let x = j as f32 / N as f32;
            out.push((hi - to * x, if to > 0.5 { smooth(x) } else { 1.0 }));
        }
        out
    };
    let (xs, ys) = (stops(v.left(), v.right(), f.fade[0], f.fade[1]), stops(v.top(), v.bottom(), f.fade[2], f.fade[3]));
    let mut m = egui::Mesh::with_texture(texture);
    let wide = xs.len() as u32;
    for (j, (y, ay)) in ys.iter().enumerate() {
        for (x, ax) in &xs {
            let uv = ((pos2(*x, *y) - f.rect.min) / f.rect.size()).to_pos2();
            m.vertices.push(egui::epaint::Vertex { pos: pos2(*x, *y), uv, color: with_alpha(Color32::WHITE, alpha * ax * ay) });
        }
        if j > 0 {
            for i in 0..wide - 1 {
                let (a, b) = ((j as u32 - 1) * wide + i, j as u32 * wide + i);
                m.add_triangle(a, a + 1, b);
                m.add_triangle(a + 1, b + 1, b);
            }
        }
    }
    p.add(m);
}

// ---------------------------------------------------------------------------
// As viagens entre o Céu e a ficha
// ---------------------------------------------------------------------------

/// Onde alguém ficou no último quadro de uma tela (o retrato, ou a arte de corpo).
#[derive(Clone)]
struct Seat<T> {
    id: u32,
    at: T,
    nr: u64,
}

#[derive(Clone)]
struct Flight<T> {
    id: u32,
    from: T,
    /// Tempo voado (s): anda quadro a quadro, então um quadro lento atrasa o voo em vez de pular.
    run: f32,
    nr: u64,
}

const SEAT: &str = "figure_seat";
const FLIGHT: &str = "figure_flight";

/// O quadrado de um retrato redondo.
pub fn disc(at: Pos2, r: f32) -> Rect {
    Rect::from_center_size(at, Vec2::splat(2.0 * r))
}

fn sit<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: u32, at: T) {
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(Id::unique(SEAT), Seat { id, at, nr }));
}

fn sat<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: u32) -> Option<T> {
    let nr = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Seat<T>>(Id::unique(SEAT))).filter(|s| s.id == id && s.nr + 2 >= nr).map(|s| s.at)
}

/// A tela diz onde o retrato está neste quadro.
pub fn seat(ctx: &egui::Context, id: u32, at: Rect) {
    sit(ctx, id, at);
}

/// Onde o retrato de `id` estava no quadro que acabou de passar.
pub fn seated(ctx: &egui::Context, id: u32) -> Option<Rect> {
    sat(ctx, id)
}

/// O mesmo, para a arte de corpo.
pub fn seat_art(ctx: &egui::Context, id: u32, at: Frame) {
    sit(ctx, id, at);
}

pub fn seated_art(ctx: &egui::Context, id: u32) -> Option<Frame> {
    sat(ctx, id)
}

/// Do Céu para a ficha de `id`. De dentro do sistema dela (`inside`), quem voa é a arte de corpo ou, com a
/// cena viva, a própria cena ([`crate::scene`]): um ícone saindo do rosto dela seria a pessoa duas vezes.
/// De fora, voa o ícone, que sai do aro ou, sem aro, da estrela. Sem lugar de onde sair, a página só entra.
pub fn depart(ctx: &egui::Context, id: u32, star: Option<Pos2>, inside: bool) {
    let still = theme::reduced(ctx);
    let art = seated_art(ctx, id).filter(|_| !still && inside);
    let icon = seated(ctx, id).or(star.map(|q| disc(q, DOT))).filter(|_| !still && !inside);
    let nr = ctx.cumulative_frame_nr();
    let key = Id::unique(FLIGHT);
    ctx.data_mut(|d| {
        d.remove::<Flight<Rect>>(key);
        d.remove::<Flight<Frame>>(key);
        if let Some(from) = art {
            d.insert_temp(key, Flight { id, from, run: 0.0, nr });
        } else if let Some(from) = icon {
            d.insert_temp(key, Flight { id, from, run: 0.0, nr });
        }
    });
    ctx.request_repaint();
}

/// O voo de `id`, um quadro adiante. `None` = ninguém está chegando.
fn advance<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: u32, whole: f32) -> Option<Flight<T>> {
    let key = Id::unique(FLIGHT);
    let mut f = ctx.data(|d| d.get_temp::<Flight<T>>(key))?;
    let nr = ctx.cumulative_frame_nr();
    // Voo de outra ficha, ou de uma página que saiu da tela antes de ele acabar.
    if f.id != id || f.nr + 3 < nr || f.run >= whole {
        ctx.data_mut(|d| d.remove::<Flight<T>>(key));
        return None;
    }
    f.run += ctx.input(|i| i.unstable_dt).min(0.05);
    f.nr = nr;
    ctx.data_mut(|d| d.insert_temp(key, f.clone()));
    ctx.request_repaint();
    Some(f)
}

/// Onde o ícone está no caminho de `a` até `b`, com `e` de 0 a 1: um arco, tanto maior quanto a viagem.
fn along(a: Rect, b: Rect, e: f32) -> Rect {
    let way = b.center() - a.center();
    let bow = vec2(0.0, -(way.length() * 0.10).min(90.0)) * (std::f32::consts::PI * e).sin();
    Rect::from_center_size(a.center().lerp(b.center(), e) + bow, a.size() + (b.size() - a.size()) * e)
}

/// O avatar da página de `id` neste quadro, com o lugar dele em `to`: onde desenhá-lo e, depois de pousar,
/// quanto da onda já passou (0–1). `None` = ninguém está chegando.
pub fn land(ctx: &egui::Context, id: u32, to: Rect) -> Option<(Rect, f32)> {
    let f = advance::<Rect>(ctx, id, HERO + WAVE)?;
    Some((along(f.from, to, glide(f.run / HERO)), ((f.run - HERO) / WAVE).clamp(0.0, 1.0)))
}

/// A arte grande da página, com o lugar dela em `to`: desenha a que vem do Céu, por cima de tudo, e devolve
/// quanto a página mostra da dela. Ela só aparece quando a outra já está no mesmo lugar, e a outra some por
/// cima. `None` = ninguém está chegando.
pub fn land_art(ctx: &egui::Context, look: &Look, to: Frame) -> Option<f32> {
    let f = advance::<Frame>(ctx, look.id, HERO + HAND)?;
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("hero_art")));
    let here = f.run >= HERO;
    let now = f.from.towards(to, glide(f.run / HERO));
    hold(ctx, &f.from, &now);
    paint(&p, look, now, 1.0 - smooth((f.run - HERO) / HAND));
    Some(f32::from(here))
}

/// A foto da tela que saiu anda com a arte, que saiu de `from` e está em `now`.
pub fn hold(ctx: &egui::Context, from: &Frame, now: &Frame) {
    shutter::follow(ctx, from.cam(), now.cam());
}

/// A volta ao Céu: onde o ícone está depois de `run` segundos, do avatar (`from`) até a estrela (`to`), e
/// quanto dele se vê. `None` = chegou.
pub fn back(from: Rect, to: Rect, run: f32) -> Option<(Rect, f32)> {
    let x = run / HERO;
    (x < 1.0).then(|| (along(from, to, glide(x)), 1.0 - smooth((x - NEAR) / (1.0 - NEAR))))
}

/// O ícone ainda está longe da estrela? (dali em diante, o retrato do mapa aparece por baixo dele)
pub fn away(run: f32) -> bool {
    run < HERO * NEAR
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art() -> Look {
        Look { id: 7, uri: String::new(), size: vec2(800.0, 1200.0), face: None, body: true, color: Color32::WHITE }
    }

    #[test]
    fn a_arte_da_pagina_cobre_o_lugar_dela_e_o_voo_acaba_nele() {
        let (area, hero) = (Rect::from_min_size(pos2(840.0, 40.0), vec2(560.0, 400.0)), Rect::from_min_size(pos2(240.0, 60.0), vec2(1160.0, 340.0)));
        let page = Frame::cover(&art(), area, hero, vec2(0.5, 0.12), 0.4);
        assert!(page.rect.contains_rect(area) && (page.rect.width() - 560.0).abs() < 0.01, "a proporção é a da imagem: {:?}", page.rect);
        assert!((page.rect.aspect_ratio() - 800.0 / 1200.0).abs() < 1e-3);
        assert_eq!(page.view, area.intersect(hero));
        // Do meio do sistema até lá, sem deformar no caminho.
        let sky = Frame::standing(Rect::from_min_size(pos2(500.0, 100.0), art().sized(560.0)));
        assert!(sky.towards(page, 0.0) == sky && sky.towards(page, 1.0) == page);
        assert!((sky.towards(page, 0.4).rect.aspect_ratio() - 800.0 / 1200.0).abs() < 1e-3);
    }

    #[test]
    fn a_figura_cresce_a_partir_do_rosto() {
        let ring = disc(pos2(400.0, 300.0), 40.0);
        let f = Frame::face(&art(), ring, (0.16, 0.12));
        // O rosto da arte cai no meio do aro, do tamanho dele.
        assert!((f.rect.top() + f.rect.height() * 0.16 - 300.0).abs() < 0.01 && (f.rect.height() * 0.12 - 40.0).abs() < 0.01);
        assert!((f.rect.center().x - 400.0).abs() < 0.01 && f.view == ring);
    }

    #[test]
    fn o_icone_sai_de_um_lugar_e_chega_no_outro() {
        let (star, avatar) = (disc(pos2(900.0, 500.0), 80.0), disc(pos2(310.0, 190.0), 56.0));
        assert!(along(star, avatar, 0.0).center().distance(star.center()) < 0.01 && along(star, avatar, 1.0).center().distance(avatar.center()) < 0.01);
        assert!((along(star, avatar, 1.0).width() - 112.0).abs() < 0.01);
        let mid = along(star, avatar, 0.5);
        assert!(mid.center().y < star.center().lerp(avatar.center(), 0.5).y && mid.width() > 112.0 && mid.width() < 160.0, "em arco, mudando de tamanho no caminho");
        let (at, a) = back(avatar, star, 0.0).unwrap();
        assert!(at == avatar && a == 1.0 && back(avatar, star, HERO).is_none());
    }

    #[test]
    fn de_dentro_do_sistema_quem_voa_e_a_arte() {
        let ctx = egui::Context::default();
        let icon = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<Flight<Rect>>(Id::unique(FLIGHT))).is_some();
        let body = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<Flight<Frame>>(Id::unique(FLIGHT))).is_some();
        seat(&ctx, 7, disc(pos2(100.0, 100.0), 40.0));
        depart(&ctx, 7, None, false);
        assert!(icon(&ctx) && !body(&ctx), "do aro, o ícone");
        depart(&ctx, 7, None, true);
        assert!(!icon(&ctx) && !body(&ctx), "do sistema com a cena viva, ninguém voa: a cena continua");
        seat_art(&ctx, 7, Frame::standing(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 500.0))));
        depart(&ctx, 7, None, true);
        assert!(!icon(&ctx) && body(&ctx), "do sistema, a arte, e só ela");
        depart(&ctx, 8, None, false);
        assert!(!icon(&ctx) && !body(&ctx), "outra pessoa, sem lugar de onde sair");
    }
}
