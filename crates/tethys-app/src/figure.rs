//! A figura: a arte de um Resonator dentro do aro da estrela dela ([`through`]), e a viagem do ícone dela
//! entre o Céu e a ficha.
//!
//! Quem viaja é o retrato redondo: ele sai do aro (ou da estrela) e pousa no avatar da página, e na volta
//! sai do avatar e encolhe até a estrela. Cada tela diz a cada quadro onde o retrato está ([`seat`]); a
//! ida é [`depart`] e [`land`], a volta é [`back`]. O avatar da página é o próprio ícone que voa: não há
//! troca de imagem no fim.

use crate::app::Store;
use crate::assets::{self, Fit};
use crate::motion::ease_in_out;
use crate::theme::{self, element_color, with_alpha};
use crate::views::element_key;
use egui::{pos2, vec2, Color32, Id, Painter, Pos2, Rect, Vec2};
use tethys_sync::model::{Library, Resonator};

/// Quanto o ícone leva do Céu até a ficha, e de volta (s).
const GO: f32 = 0.62;
const BACK: f32 = 0.62;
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
    pub body: bool,
    pub color: Color32,
}

pub fn look(store: &Store, lib: &Library, r: &Resonator) -> Option<Look> {
    let key = element_key(lib, r);
    let detail = store.detail(r.id);
    let art = detail.as_deref().map(|d| &d.art);
    let card = art.and_then(|a| a.card.as_deref());
    let face = art.and_then(|a| a.portrait.as_deref()).or(r.icon.as_deref());
    let uri = store.asset_uri(card.or(face)?);
    let size = assets::original_size(&uri)?;
    Some(Look { id: r.id, uri, size, body: card.is_some(), color: element_color(&key) })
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

/// Por onde a figura aparece: o furo redondo de um aro. Embaixo do meio, o aro a corta; em cima, ela sai
/// inteira para fora dele.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub at: Pos2,
    pub r: f32,
    /// 0 = só pelo furo; 1 = o furo se abriu e a figura está inteira.
    pub open: f32,
}

impl Hole {
    /// Meia largura do que se vê na altura `y`. `wide` = metade da imagem.
    fn half(&self, y: f32, wide: f32) -> f32 {
        let d = y - self.at.y;
        let through = if d >= 0.0 { (self.r * self.r - d * d).max(0.0).sqrt() } else { egui::lerp(self.r..=self.r.max(wide), smooth(-d / (self.r * 0.7))) };
        egui::lerp(through..=wide, self.open)
    }
}

/// A figura saindo do furo de um aro: `rect` é onde a imagem inteira cairia.
pub fn through(p: &Painter, look: &Look, rect: Rect, hole: Hole, alpha: f32) {
    let Some(texture) = texture(p.ctx(), look, rect.height()).filter(|_| alpha > 0.0 && hole.r > 1.0) else { return };
    let mut ys: Vec<f32> = vec![rect.top(), rect.top() + rect.height() * 0.03];
    const UP: usize = 16;
    const DOWN: usize = 14;
    let first = ys[1];
    ys.extend((1..=UP).map(|j| egui::lerp(first..=hole.at.y.max(first), j as f32 / UP as f32)));
    // No arco de baixo as alturas seguem o círculo: a borda sai redonda.
    ys.extend((1..=DOWN).map(|j| hole.at.y + hole.r * (std::f32::consts::FRAC_PI_2 * j as f32 / DOWN as f32).sin()));
    if hole.open > 0.0 {
        let from = hole.at.y + hole.r;
        ys.extend((1..=10).map(|j| egui::lerp(from..=rect.bottom().max(from), j as f32 / 10.0)));
    }
    ys.retain(|y| *y >= rect.top() && *y <= rect.bottom());
    let mut m = egui::Mesh::with_texture(texture);
    let wide = rect.width() / 2.0;
    for (j, y) in ys.iter().enumerate() {
        let half = hole.half(*y, wide);
        let x = egui::lerp(hole.at.x..=rect.center().x, hole.open);
        let above = *y < hole.at.y;
        // Dentro do aro a borda é seca (o aro a cobre); fora dele, a imagem some aos poucos.
        let soft = if above { 1.5 + (half - hole.r).max(0.0).max(hole.r * 0.22 * smooth((hole.at.y - y) / hole.r)) } else { 1.5 };
        let soft = egui::lerp(soft..=wide * 0.2, hole.open).min(half);
        let v = (y - rect.top()) / rect.height().max(1.0);
        let low = 1.0 - smooth((v - 0.74) / 0.24) * hole.open;
        let a = alpha * low * if j == 0 { 0.0 } else { 1.0 };
        for (x, a) in [(x - half, 0.0), (x - half + soft, a), (x + half - soft, a), (x + half, 0.0)] {
            // A imagem não vai além dela mesma.
            let x = x.clamp(rect.left(), rect.right());
            m.vertices.push(egui::epaint::Vertex { pos: pos2(x, *y), uv: pos2((x - rect.left()) / rect.width().max(1.0), v), color: with_alpha(Color32::WHITE, a) });
        }
    }
    // Liga as linhas de quatro vértices.
    for j in 1..ys.len() as u32 {
        for i in 0..3 {
            let (a, b) = ((j - 1) * 4 + i, j * 4 + i);
            m.add_triangle(a, a + 1, b);
            m.add_triangle(a + 1, b + 1, b);
        }
    }
    p.add(m);
}

// ---------------------------------------------------------------------------
// A viagem do ícone entre o Céu e a ficha
// ---------------------------------------------------------------------------

/// Onde o retrato de alguém ficou no último quadro de uma tela.
#[derive(Clone)]
struct Seat {
    id: u32,
    at: Rect,
    nr: u64,
}

#[derive(Clone)]
struct Flight {
    id: u32,
    from: Rect,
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

/// A tela diz onde o retrato está neste quadro.
pub fn seat(ctx: &egui::Context, id: u32, at: Rect) {
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(Id::unique(SEAT), Seat { id, at, nr }));
}

/// Onde o retrato de `id` estava no quadro que acabou de passar.
pub fn seated(ctx: &egui::Context, id: u32) -> Option<Rect> {
    let nr = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Seat>(Id::unique(SEAT))).filter(|s| s.id == id && s.nr + 2 >= nr).map(|s| s.at)
}

/// Do Céu para a ficha de `id`: o ícone sai do aro ou, sem aro, da estrela. Sem lugar de onde sair, a
/// página só entra.
pub fn depart(ctx: &egui::Context, id: u32, star: Option<Pos2>) {
    let from = seated(ctx, id).or(star.map(|q| disc(q, DOT))).filter(|_| !theme::reduced(ctx));
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| match from {
        Some(from) => {
            d.insert_temp(Id::unique(FLIGHT), Flight { id, from, run: 0.0, nr });
        }
        None => d.remove::<Flight>(Id::unique(FLIGHT)),
    });
    ctx.request_repaint();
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
    let key = Id::unique(FLIGHT);
    let mut f = ctx.data(|d| d.get_temp::<Flight>(key))?;
    let nr = ctx.cumulative_frame_nr();
    // Voo de outra ficha, ou de uma página que saiu da tela antes de ele acabar.
    if f.id != id || f.nr + 3 < nr || f.run >= GO + WAVE {
        ctx.data_mut(|d| d.remove::<Flight>(key));
        return None;
    }
    f.run += ctx.input(|i| i.unstable_dt).min(0.05);
    f.nr = nr;
    let out = (along(f.from, to, ease_in_out((f.run / GO).min(1.0))), ((f.run - GO) / WAVE).clamp(0.0, 1.0));
    ctx.data_mut(|d| d.insert_temp(key, f));
    ctx.request_repaint();
    Some(out)
}

/// A volta ao Céu: onde o ícone está depois de `run` segundos, do avatar (`from`) até a estrela (`to`), e
/// quanto dele se vê. `None` = chegou.
pub fn back(from: Rect, to: Rect, run: f32) -> Option<(Rect, f32)> {
    let x = run / BACK;
    (x < 1.0).then(|| (along(from, to, ease_in_out(x)), 1.0 - smooth((x - NEAR) / (1.0 - NEAR))))
}

/// O ícone ainda está longe da estrela? (dali em diante, o retrato do mapa aparece por baixo dele)
pub fn away(run: f32) -> bool {
    run < BACK * NEAR
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_aro_corta_embaixo_e_solta_em_cima() {
        let h = Hole { at: pos2(0.0, 0.0), r: 50.0, open: 0.0 };
        assert_eq!((h.half(0.0, 70.0), h.half(50.0, 70.0), h.half(80.0, 70.0)), (50.0, 0.0, 0.0));
        assert!(h.half(30.0, 70.0) < 50.0 && h.half(-60.0, 70.0) > 69.0, "os ombros passam do aro");
        let whole = Hole { open: 1.0, ..h };
        assert!([-80.0, 0.0, 49.0, 200.0].iter().all(|y| whole.half(*y, 70.0) == 70.0), "aberto, nada a corta");
    }

    #[test]
    fn o_icone_sai_de_um_lugar_e_chega_no_outro() {
        let (star, avatar) = (disc(pos2(900.0, 500.0), 80.0), disc(pos2(310.0, 190.0), 56.0));
        assert!(along(star, avatar, 0.0).center().distance(star.center()) < 0.01 && along(star, avatar, 1.0).center().distance(avatar.center()) < 0.01);
        assert!((along(star, avatar, 1.0).width() - 112.0).abs() < 0.01);
        let mid = along(star, avatar, 0.5);
        assert!(mid.center().y < star.center().lerp(avatar.center(), 0.5).y && mid.width() > 112.0 && mid.width() < 160.0, "em arco, mudando de tamanho no caminho");
        let (at, a) = back(avatar, star, 0.0).unwrap();
        assert!(at == avatar && a == 1.0 && back(avatar, star, BACK).is_none());
    }
}
