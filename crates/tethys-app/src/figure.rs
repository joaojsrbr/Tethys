//! A figura: a arte de um Resonator feita de poeira (`gpu::dust`), e o voo dela entre o Céu e a ficha.
//!
//! O Céu desenha a figura de quem está em cena e diz a cada quadro onde ela ficou ([`seat`]). Abrir a
//! ficha faz a mesma figura voar até a arte da página ([`depart`], [`land`]); voltar faz o caminho
//! contrário, a partir do lugar que a página registrou. A arte é a mesma nas duas pontas: ela não é
//! trocada no meio do caminho.
//!
//! Sem GPU, ou com "Reduzir movimento", a arte aparece com uma transição simples de opacidade.

use crate::app::Store;
use crate::assets::{self, Fit};
use crate::gpu::dust::{self, Kind};
use crate::motion::ease_in_out;
use crate::theme::{self, element_color, with_alpha};
use crate::views::element_key;
use egui::{pos2, vec2, Color32, Id, Painter, Pos2, Rect, Vec2};
use tethys_sync::model::{Library, Resonator};

/// Quanto a figura leva para voar do Céu até a ficha, e de volta (s).
const GO: f32 = 0.7;
const BACK: f32 = 0.6;

/// O que se desenha de cada pessoa: a arte de corpo ou, sem ela, o retrato.
#[derive(Clone, Debug)]
pub struct Look {
    pub id: u32,
    uri: String,
    /// Tamanho original da imagem (px).
    size: Vec2,
    pub body: bool,
    pub color: Color32,
    pub kind: Kind,
}

pub fn look(store: &Store, lib: &Library, r: &Resonator) -> Option<Look> {
    let key = element_key(lib, r);
    let detail = store.detail(r.id);
    let art = detail.as_deref().map(|d| &d.art);
    let card = art.and_then(|a| a.card.as_deref());
    let face = art.and_then(|a| a.portrait.as_deref()).or(r.icon.as_deref());
    let uri = store.asset_uri(card.or(face)?);
    let size = assets::original_size(&uri)?;
    Some(Look { id: r.id, uri, size, body: card.is_some(), color: element_color(&key), kind: Kind::of(&key) })
}

impl Look {
    /// O retângulo da imagem inteira dentro de `slot`: o corpo encosta embaixo; o retrato, menor,
    /// fica no meio (ampliado até o tamanho de um corpo ele ficaria mole).
    pub fn fit(&self, slot: Rect) -> Rect {
        let k = (slot.width() / self.size.x).min(slot.height() / self.size.y);
        if self.body {
            let size = self.size * k;
            Rect::from_min_size(pos2(slot.center().x - size.x / 2.0, slot.bottom() - size.y), size)
        } else {
            Rect::from_center_size(slot.center() - vec2(0.0, slot.height() * 0.06), self.size * k * 0.62)
        }
    }
    /// O retângulo da imagem inteira quando ela cobre `r` com o ponto `focus` (0–1) no lugar dele
    /// (o recorte que a ficha usa).
    pub fn cover(&self, r: Rect, focus: Vec2) -> Rect {
        let size = self.size * (r.width() / self.size.x).max(r.height() / self.size.y);
        Rect::from_min_size(r.min + (r.size() - size) * focus, size)
    }
}

/// Como a figura está num quadro.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// A imagem inteira, em pontos.
    pub rect: Rect,
    /// De onde a poeira sai e para onde volta.
    pub star: Pos2,
    /// 0 = tudo na estrela; 1 = formada.
    pub k: f32,
    pub alpha: f32,
    /// Onde a cena acaba embaixo e quanto antes a figura começa a sumir.
    pub floor: Option<(f32, f32)>,
    /// Largura do lado esquerdo que se desfaz (0–1).
    pub left: f32,
}

/// Lado esquerdo no Céu e na ficha (que põe o nome em cima dele).
pub const LEFT_SKY: f32 = 0.10;
pub const LEFT_PAGE: f32 = 0.40;

/// A arte já está na memória? (pede para carregar se não)
pub fn ready(ctx: &egui::Context, look: &Look) -> bool {
    texture(ctx, look).is_some()
}

fn texture(ctx: &egui::Context, look: &Look) -> Option<egui::TextureId> {
    // Sempre o original: a figura muda de tamanho o tempo todo, e trocar de resolução no meio piscaria.
    assets::texture(ctx, &look.uri, look.size / ctx.pixels_per_point(), Fit::Contain).map(|t| t.id)
}

/// Desenha a figura. `clip` é a área da tela em que ela pode aparecer.
pub fn paint(p: &Painter, clip: Rect, look: &Look, pose: &Pose, t: f32) {
    let ctx = p.ctx();
    if pose.k <= 0.0 || pose.alpha <= 0.0 {
        return;
    }
    let Some(texture) = texture(ctx, look) else { return };
    let clip = clip.intersect(ctx.content_rect());
    if theme::reduced(ctx) || !dust::ready() {
        return plain(&p.with_clip_rect(clip), texture, pose);
    }
    let grains = (pose.rect.height() / 720.0).clamp(0.35, 1.3) * grains(ctx, pose.k > 0.02 && pose.k < 0.98);
    p.add(dust::figure(clip, dust::Figure { texture, rect: pose.rect, star: pose.star, color: look.color, kind: look.kind, k: pose.k, alpha: pose.alpha, soft: 1.0, left: pose.left, floor: pose.floor, stencil: false, turn: 0.0, grains: grains as u32, t }));
}

/// Sem poeira: a imagem numa malha, sumindo nas bordas como no shader.
fn plain(p: &Painter, texture: egui::TextureId, pose: &Pose) {
    let mut m = egui::Mesh::with_texture(texture);
    let xs = [0.0, pose.left.max(0.01), 0.90, 1.0];
    const ROWS: u32 = 16;
    for j in 0..=ROWS {
        // A primeira faixa é curta: é onde a arte encosta no alto.
        let v = if j == 1 { 0.035 } else { j as f32 / ROWS as f32 };
        let y = pose.rect.top() + v * pose.rect.height();
        let low = (1.0 - smooth((v - 0.74) / 0.24)) * if j == 0 { 0.0 } else { 1.0 };
        let floor = pose.floor.map_or(1.0, |(end, span)| 1.0 - smooth((y - end + span) / span.max(1.0)));
        for (i, u) in xs.iter().enumerate() {
            let side = if i == 0 || i == 3 { 0.0 } else { 1.0 };
            m.vertices.push(egui::epaint::Vertex { pos: pos2(pose.rect.left() + u * pose.rect.width(), y), uv: pos2(*u, v), color: with_alpha(Color32::WHITE, pose.alpha * pose.k * side * low * floor) });
        }
        if j > 0 {
            for i in 0..3 {
                let (a, b) = ((j - 1) * 4 + i, j * 4 + i);
                m.add_triangle(a, a + 1, b);
                m.add_triangle(a + 1, b + 1, b);
            }
        }
    }
    p.add(m);
}

/// Quantos grãos por figura: 40 mil, 15 mil em tela pequena, e menos quando os quadros atrasam
/// enquanto ela se forma (`forming`). A conta fica com a tela: quem é lento uma vez continua com menos.
pub fn grains(ctx: &egui::Context, forming: bool) -> f32 {
    let id = Id::unique("figure_quality");
    let (mut q, mut late): (f32, f32) = ctx.data(|d| d.get_temp(id)).unwrap_or((1.0, 0.0));
    if forming {
        let dt = ctx.input(|i| i.unstable_dt);
        // Mais de um quarto de segundo é aba em segundo plano ou uma carga, não a placa.
        late = match dt {
            dt if dt > 0.25 => late,
            dt if dt > 0.030 => late + 1.0,
            _ => (late - 0.5).max(0.0),
        };
        if late >= 10.0 {
            (q, late) = ((q * 0.6).max(0.25), 0.0);
        }
        ctx.data_mut(|d| d.insert_temp(id, (q, late)));
    }
    let base = if theme::compact(ctx) || ctx.content_rect().width() < 900.0 { 15_000.0 } else { 40_000.0 };
    base * q
}

// ---------------------------------------------------------------------------
// O voo entre o Céu e a ficha
// ---------------------------------------------------------------------------

/// Onde a figura de alguém ficou no último quadro de uma tela.
#[derive(Clone)]
pub struct Seat {
    pub id: u32,
    pub pose: Pose,
    nr: u64,
}

#[derive(Clone)]
struct Flight {
    id: u32,
    from: Option<Pose>,
    star: Pos2,
    /// Tempo voado (s): anda quadro a quadro, então um quadro lento atrasa o voo em vez de pular.
    run: f32,
    nr: u64,
}

const SEAT: &str = "figure_seat";
const FLIGHT: &str = "figure_flight";

/// A tela diz onde a figura está neste quadro.
pub fn seat(ctx: &egui::Context, id: u32, pose: Pose) {
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(Id::unique(SEAT), Seat { id, pose, nr }));
}

/// Onde a figura de `id` estava no quadro que acabou de passar.
pub fn seated(ctx: &egui::Context, id: u32) -> Option<Pose> {
    let nr = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Seat>(Id::unique(SEAT))).filter(|s| s.id == id && s.nr + 2 >= nr).map(|s| s.pose)
}

/// Do Céu para a ficha de `id`: a figura sai de onde está; sem figura, se forma a caminho, a partir
/// da estrela. Falso = não há de onde sair.
pub fn depart(ctx: &egui::Context, id: u32, star: Option<Pos2>) -> bool {
    let from = seated(ctx, id);
    let Some(star) = from.map(|f| f.star).or(star).filter(|_| !theme::reduced(ctx)) else {
        ctx.data_mut(|d| d.remove::<Flight>(Id::unique(FLIGHT)));
        return false;
    };
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(Id::unique(FLIGHT), Flight { id, from, star, run: 0.0, nr }));
    ctx.request_repaint();
    true
}

/// Há uma figura voando para a ficha de `id`?
pub fn flying(ctx: &egui::Context, id: u32) -> bool {
    ctx.data(|d| d.get_temp::<Flight>(Id::unique(FLIGHT))).is_some_and(|f| f.id == id)
}

/// A figura no caminho entre dois lugares: `e` = 0 na origem, 1 no destino.
fn between(a: &Pose, b: &Pose, screen: Rect, e: f32) -> Pose {
    let far = (screen.bottom() + 200.0, 200.0);
    let (fa, fb) = (a.floor.unwrap_or(far), b.floor.unwrap_or(far));
    let mix = |x: f32, y: f32| egui::lerp(x..=y, e);
    Pose {
        rect: Rect::from_min_max(a.rect.min.lerp(b.rect.min, e), a.rect.max.lerp(b.rect.max, e)),
        star: a.star,
        k: mix(a.k, b.k),
        alpha: mix(a.alpha, b.alpha),
        floor: Some((mix(fa.0, fb.0), mix(fa.1, fb.1))),
        left: mix(a.left, b.left),
    }
}

/// O pouso na ficha: `to` é onde a arte da página está. Devolve a opacidade da arte da própria página
/// (0 enquanto a figura voa; no fim as duas coincidem e a página assume).
pub fn land(ctx: &egui::Context, id: u32, look: Option<&Look>, to: Pose) -> f32 {
    let key = Id::unique(FLIGHT);
    let Some(mut f) = ctx.data(|d| d.get_temp::<Flight>(key)) else { return 1.0 };
    let nr = ctx.cumulative_frame_nr();
    // Voo de outra ficha, ou de uma página que saiu da tela antes de ele acabar.
    let Some(look) = look.filter(|_| f.id == id && f.nr + 3 >= nr && f.run < GO) else {
        ctx.data_mut(|d| d.remove::<Flight>(key));
        return 1.0;
    };
    if ready(ctx, look) {
        f.run += ctx.input(|i| i.unstable_dt).min(0.05);
    }
    f.nr = nr;
    let x = (f.run / GO).clamp(0.0, 1.0);
    let from = f.from.unwrap_or(Pose { k: 0.0, star: f.star, ..to });
    let screen = ctx.content_rect();
    let mut pose = between(&from, &to, screen, ease_in_out(x));
    // Quem sai pela metade termina de se formar no caminho, sem esperar a curva do voo.
    pose.k = (from.k + (1.0 - from.k) * (x / 0.86).min(1.0)).min(1.0);
    pose.alpha = 1.0 - smooth((x - 0.88) / 0.12);
    // Por cima dos painéis: ela cruza a barra lateral e o cabeçalho.
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("figure_flight_layer")));
    paint(&p, screen, look, &pose, ctx.input(|i| i.time) as f32);
    ctx.data_mut(|d| d.insert_temp(key, f));
    ctx.request_repaint();
    smooth((x - 0.72) / 0.16)
}

/// A volta ao Céu: a pose no caminho da ficha (`from`) até o lugar dela no céu, depois de `run`
/// segundos. `None` = chegou.
pub fn back(ctx: &egui::Context, from: &Pose, to: &Pose, run: f32) -> Option<Pose> {
    if run >= BACK || theme::reduced(ctx) {
        return None;
    }
    let e = ease_in_out(run / BACK);
    Some(Pose { star: to.star, ..between(from, to, ctx.content_rect(), e) })
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(w: f32, h: f32, body: bool) -> Look {
        Look { id: 1, uri: String::new(), size: vec2(w, h), body, color: Color32::WHITE, kind: Kind::Plain }
    }

    #[test]
    fn o_corpo_encosta_embaixo_e_o_retrato_fica_no_meio() {
        let slot = Rect::from_min_size(pos2(100.0, 50.0), vec2(600.0, 720.0));
        let b = look(524.0, 720.0, true).fit(slot);
        assert!((b.bottom() - slot.bottom()).abs() < 0.01 && (b.height() - 720.0).abs() < 0.01);
        assert!((b.center().x - slot.center().x).abs() < 0.01);
        let f = look(256.0, 256.0, false).fit(slot);
        assert!(slot.contains_rect(f) && f.width() < b.width());
    }

    #[test]
    fn cobrir_a_area_da_ficha_nunca_deixa_borda() {
        let l = look(524.0, 720.0, true);
        for r in [vec2(504.0, 380.0), vec2(200.0, 380.0), vec2(560.0, 300.0)] {
            let r = Rect::from_min_size(pos2(900.0, 40.0), r);
            let c = l.cover(r, vec2(0.5, 0.12));
            assert!(c.expand(0.01).contains_rect(r), "{c:?} não cobre {r:?}");
            assert!((c.width() / c.height() - 524.0 / 720.0).abs() < 1e-3, "a arte não deforma");
        }
    }

    #[test]
    fn o_voo_sai_de_um_lugar_e_chega_no_outro() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
        let a = Pose { rect: Rect::from_min_size(pos2(800.0, 100.0), vec2(500.0, 700.0)), star: pos2(10.0, 10.0), k: 1.0, alpha: 1.0, floor: None, left: LEFT_SKY };
        let b = Pose { rect: Rect::from_min_size(pos2(900.0, 0.0), vec2(510.0, 701.0)), floor: Some((340.0, 170.0)), left: LEFT_PAGE, ..a };
        let (x, y) = (between(&a, &b, screen, 0.0), between(&a, &b, screen, 1.0));
        assert!(x.rect.min.distance(a.rect.min) < 0.01 && x.rect.max.distance(a.rect.max) < 0.01 && x.floor.unwrap().0 > 900.0);
        assert!(y.rect.min.distance(b.rect.min) < 0.01 && y.floor.unwrap().0 == 340.0 && y.left == LEFT_PAGE);
    }
}
