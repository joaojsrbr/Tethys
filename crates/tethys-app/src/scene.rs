//! A cena viva de um Resonator: a animação que o jogo mostra no convene, atrás da ficha e dentro do
//! sistema dele no Céu.
//!
//! As duas telas pintam a **mesma** cena, no mesmo instante do laço, e só dizem onde ela deve estar
//! ([`Shot`]). Quem passa de uma para a outra é este módulo: ao ver que a cena vinha de outra tela, ele a
//! leva do enquadramento antigo ao novo, então não há corte nem na ida nem na volta. O mesmo vale para
//! quem abre a ficha direto de uma estrela do mapa ([`seat`]) e volta para ela ([`home`]): a cena abre e
//! fecha como uma íris em volta da estrela.
//!
//! - [`cast`]: quem tem cena e como enquadrar.
//! - [`load`]: os arquivos (disco, cache do navegador ou rede).
//! - `fine`: a folha original no lugar da reduzida, só no desktop.
//! - [`draw`]: a placa de vídeo.

mod cast;
mod draw;
#[cfg(not(target_arch = "wasm32"))]
mod fine;
mod load;

use crate::motion::{self, glide, HERO};
use crate::{shutter, theme};
use cast::role;
pub use draw::{render, Screen, Take};
use egui::{lerp, Context, Id, Painter, Pos2, Rect};

/// Quanto a cena leva para aparecer depois de carregar, e para sumir quando troca de pessoa (s).
const APPEAR: f32 = 0.6;
const LEAVE: f32 = 0.45;
/// Quanto a câmera leva para assentar numa cena que acabou de entrar (s).
const ENTER: f32 = 1.1;

/// A noite por cima da cena, para o texto ler bem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    /// Por igual.
    pub dim: f32,
    /// Atrás do texto da esquerda.
    pub left: f32,
    /// Atrás do conteúdo, de `from` (fração da altura) para baixo.
    pub foot: f32,
    pub from: f32,
    /// Com a página rolada, a cena fica só na faixa do cabeçalho: a noite de `floor` (fração da altura) para
    /// baixo.
    pub under: f32,
    pub floor: f32,
}

impl Veil {
    pub const NONE: Self = Self { dim: 0.0, left: 0.0, foot: 0.0, from: 0.1, under: 0.0, floor: 1.0 };
}

/// Onde a cena está: o rosto na tela, a altura, a abertura da íris e o véu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub face: Pos2,
    /// Pontos que a altura de enquadramento da cena ocupa.
    pub tall: f32,
    pub iris: Pos2,
    /// Raio da íris, em pontos; nada se vê fora dele.
    pub open: f32,
    /// Fração do raio em que a borda some.
    pub feather: f32,
    pub veil: Veil,
}

impl Shot {
    /// Íris aberta: `area` inteira à vista.
    pub fn full(area: Rect, face: Pos2, tall: f32) -> Self {
        let far = [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()].iter().map(|c| c.distance(face)).fold(0.0, f32::max);
        Self { face, tall, iris: face, open: far * 1.5, feather: 0.3, veil: Veil::NONE }
    }

    /// Fechada em cima de um ponto.
    pub fn closed(area: Rect, at: Pos2, tall: f32) -> Self {
        Self { iris: at, open: 0.0, feather: 0.5, ..Self::full(area, at, tall) }
    }

    /// A caminho de `to`, com `e` de 0 a 1.
    pub fn towards(self, to: Self, e: f32) -> Self {
        let f = |a: f32, b: f32| lerp(a..=b, e);
        let (a, b) = (self.veil, to.veil);
        Self {
            face: self.face.lerp(to.face, e),
            // O tamanho anda por proporção: crescer de 100 a 200 leva o mesmo que de 200 a 400.
            tall: self.tall.max(1.0) * (to.tall.max(1.0) / self.tall.max(1.0)).powf(e),
            iris: self.iris.lerp(to.iris, e),
            open: f(self.open, to.open),
            feather: f(self.feather, to.feather),
            veil: Veil { dim: f(a.dim, b.dim), left: f(a.left, b.left), foot: f(a.foot, b.foot), from: f(a.from, b.from), under: f(a.under, b.under), floor: f(a.floor, b.floor) },
        }
    }
}

/// Onde a cena estava no último quadro em que alguém a pintou.
#[derive(Clone)]
struct Stage {
    id: u32,
    view: &'static str,
    shot: Shot,
    nr: u64,
    /// De onde ela vem, se está em viagem, e há quanto tempo (s).
    from: Option<(Shot, f32)>,
    /// Quem estava antes nesta tela, sumindo.
    leaving: Option<(u32, Shot, f64)>,
    /// Há quanto tempo (s) ela está em cena: quem abre a tela do nada entra acendendo e assentando.
    run: f32,
    /// Quanto da tela as cenas cobrem (0–1), somando a que entra e a que sai.
    cover: f32,
}

fn stage(ctx: &Context) -> Option<Stage> {
    let nr = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Stage>(Id::unique("scene_stage"))).filter(|s| s.nr + 3 >= nr)
}

fn keep(ctx: &Context, s: Stage) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("scene_stage"), s));
}

/// A pasta do app, onde as cenas ficam guardadas.
pub fn init(data: &std::path::Path) {
    load::set_dir(data);
}

/// Buscar a imagem original das cenas grandes (Configurações).
#[cfg(not(target_arch = "wasm32"))]
pub use fine::{on as sharp, set_on as set_sharp};

/// Na web a cena fica com a folha reduzida.
#[cfg(target_arch = "wasm32")]
pub fn sharp() -> bool {
    true
}

#[cfg(target_arch = "wasm32")]
pub fn set_sharp(_: bool) {}

/// Altura da cena, em pixels da tela, a partir da qual a folha reduzida aparece borrada.
#[cfg(not(target_arch = "wasm32"))]
const COARSE: f32 = 700.0;

/// Cuida da folha original de uma cena que está na tela: pede a que faz falta e mantém os quadros vindo
/// enquanto ela sobe para a placa e entra.
fn sharpen(ctx: &Context, take: &Take) {
    if !take.loaded.on_gpu() || matches!(take.screen, Screen::Still(_)) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if take.shot.tall * ctx.pixels_per_point() > COARSE {
        fine::want(ctx, take.role, &take.loaded);
    }
    let moving = take.loaded.fine.lock().is_ok_and(|f| match &*f {
        load::Fine::Ready(_) => true,
        load::Fine::Shown(t) => t.elapsed().as_secs_f32() < draw::SWAP,
        _ => false,
    });
    if moving {
        ctx.request_repaint();
    }
}

/// Uma vez por quadro: solta o que ninguém vê há um tempo.
pub fn gc(frame: &eframe::Frame) {
    if let Some(gl) = frame.gl() {
        draw::gc(gl);
        shutter::gc(gl);
    }
}

/// O que a fonte publica de animado desta pessoa: `Some(true)` a cena, `Some(false)` só o retrato
/// vivo. Não depende da placa nem do que já foi baixado.
pub fn published(id: u32) -> Option<bool> {
    if role(id).is_some() {
        Some(true)
    } else {
        role(id | cast::PORTRAIT).map(|_| false)
    }
}

/// Essa pessoa tem cena, e dá para mostrá-la (a placa aceita, e os arquivos não falharam agora há pouco).
pub fn has(id: u32) -> bool {
    role(id).is_some() && draw::ready() && !load::failed(id)
}

/// O que há de animado de uma pessoa: a cena do convene ou, sem ela, o retrato vivo (só a figura, sem
/// cenário). O id que volta serve para [`paint`] e [`presence`].
pub fn living(id: u32) -> Option<Living> {
    let portrait = id | cast::PORTRAIT;
    if role(id).is_some() {
        has(id).then_some(Living { id, set: true })
    } else {
        has(portrait).then_some(Living { id: portrait, set: false })
    }
}

/// A cena de `id` abre logo: já foi baixada nesta máquina (na web, já está na memória).
pub fn near(id: u32) -> bool {
    role(id).is_some_and(load::near)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Living {
    pub id: u32,
    /// Tem cenário e enche a área; sem ele, é preciso pintar um fundo atrás.
    pub set: bool,
}

/// Quanto da cena de `id` já apareceu depois de carregar (0–1). A arte parada sai na mesma medida.
pub fn presence(ctx: &Context, id: u32) -> f32 {
    let on = role(id).filter(|_| has(id)).and_then(|r| load::want(ctx, r)).is_some_and(|l| l.on_gpu());
    let k = ctx.animate_bool_with_time(Id::unique(("scene_on", id)), on, APPEAR);
    motion::ease_out(k)
}

/// Pinta a cena de `id` em `area`, indo para o lugar que `to` pede, e devolve quanto dela se vê.
/// `view` é o nome da tela: quando ele muda e a pessoa é a mesma, a cena viaja em vez de pular.
pub fn paint(p: &Painter, view: &'static str, id: u32, area: Rect, to: Shot, alpha: f32) -> f32 {
    let ctx = p.ctx();
    let still = theme::reduced(ctx);
    let (now, dt) = ctx.input(|i| (i.time, i.unstable_dt.min(0.05)));
    let nr = ctx.cumulative_frame_nr();
    let (mut from, mut leaving, mut run) = (None, None, 0.0);
    match stage(ctx) {
        Some(s) if s.id == id && s.view == view => (from, leaving, run) = (s.from, s.leaving, s.run),
        Some(s) if s.id == id && !still => (from, run) = (Some((s.shot, 0.0)), s.run),
        Some(s) if s.view == view && !still => leaving = Some((s.id, s.shot, now)),
        _ => {}
    }
    let mut shot = to;
    // Só conta depois que a cena carregou: quem espera a rede também a vê entrar.
    if presence(ctx, id) > 0.0 {
        run += dt;
    }
    if run < ENTER {
        shot.tall *= if still { 1.0 } else { lerp(1.07..=1.0, motion::ease_out(run / ENTER)) };
        ctx.request_repaint();
    }
    let alpha = alpha * motion::ease_out(run / APPEAR);
    let mut under = 0.0;
    if let Some((a, run)) = &mut from {
        *run += dt;
        shot = a.towards(to, glide(*run / HERO));
        if presence(ctx, id) > 0.0 {
            let cam = |s: &Shot| shutter::Cam { at: s.face, size: s.tall };
            shutter::follow(ctx, cam(a), cam(&shot));
        }
        ctx.request_repaint();
    }
    from = from.filter(|(_, run)| *run < HERO);
    if let Some((who, was, t0)) = leaving {
        let k = 1.0 - ((now - t0) as f32 / LEAVE).clamp(0.0, 1.0);
        if k > 0.0 && who != id {
            under = film(p, who, area, was, k);
            ctx.request_repaint();
        } else {
            leaving = None;
        }
    }
    let seen = film(p, id, area, shot, alpha);
    let cover = 1.0 - (1.0 - seen) * (1.0 - under);
    keep(ctx, Stage { id, view, shot, nr, from, leaving, run, cover });
    seen
}

/// Quanto da tela a cena de `id` cobria no último quadro (0–1), contando a de quem está saindo.
pub fn cover(ctx: &Context, id: u32) -> f32 {
    stage(ctx).filter(|s| s.id == id || s.leaving.is_none()).map_or(0.0, |s| s.cover)
}

/// A ficha de `id` vai abrir a partir da estrela dela: a cena sai de `at`.
pub fn seat(ctx: &Context, id: u32, at: Shot) {
    if has(id) {
        keep(ctx, Stage { id, view: "origem", shot: at, nr: ctx.cumulative_frame_nr(), from: None, leaving: None, run: ENTER, cover: 0.0 });
    }
}

/// A volta ao mapa: enquanto a íris se fecha, pinta quem veio de outra tela na direção da estrela dele.
pub fn home(p: &Painter, view: &'static str, area: Rect, star: impl FnOnce(u32) -> Option<Pos2>) {
    let ctx = p.ctx();
    if theme::reduced(ctx) {
        return;
    }
    let Some(s) = stage(ctx).filter(|s| s.view != view || s.from.is_some()) else { return };
    if let Some(at) = star(s.id) {
        paint(p, view, s.id, area, Shot::closed(area, at, (s.shot.tall * 0.4).min(area.height() * 0.35)), 1.0);
    }
}

/// Um quadro da cena, sem saber de onde ela vem.
fn film(p: &Painter, id: u32, area: Rect, shot: Shot, alpha: f32) -> f32 {
    let ctx = p.ctx();
    if !has(id) {
        return 0.0;
    }
    let Some(role) = role(id) else { return 0.0 };
    let seen = presence(ctx, id);
    let Some(loaded) = load::want(ctx, role) else { return 0.0 };
    // Todas as telas leem o mesmo relógio: a respiração não pula quando a cena muda de lugar.
    let still = theme::reduced(ctx);
    let t = if still { 0.0 } else { ctx.input(|i| i.time % loaded.period as f64) as f32 };
    if !loaded.on_gpu() {
        // Ainda subindo para a placa: o desenho é chamado mesmo sem nada a mostrar.
        ctx.request_repaint();
    } else if !still && alpha * seen > 0.0 {
        motion::breathe(ctx);
    }
    let alpha = alpha * seen;
    let take = Take { screen: Screen::Live, role, loaded, rect: area, shot, t, alpha };
    if alpha > 0.0 {
        sharpen(ctx, &take);
    }
    p.add(draw::shape(take));
    alpha
}

/// Quanto dura a volta da cena de `id` (s), se ela já está pronta para aparecer. Pede os arquivos se
/// ainda não estiverem aqui.
pub fn period(ctx: &Context, id: u32) -> Option<f32> {
    let role = role(id).filter(|_| has(id))?;
    load::want(ctx, role).filter(|l| l.on_gpu()).map(|l| l.period)
}

/// Um instante escolhido da cena de `id`, sem a viagem entre telas: quem pede manda no relógio. Serve para
/// pintar ([`pose`]) e para virar arquivo (`offscreen`).
pub fn take(ctx: &Context, screen: Screen, id: u32, area: Rect, shot: Shot, t: f32) -> Option<Take> {
    let role = role(id).filter(|_| has(id))?;
    Some(Take { screen, role, loaded: load::want(ctx, role)?, rect: area, shot, t, alpha: 1.0 })
}

/// Pinta `take` com a opacidade `alpha`, na medida em que a cena já apareceu, e devolve quanto se vê.
pub fn pose(p: &Painter, take: Take, alpha: f32) -> f32 {
    if !take.loaded.on_gpu() {
        p.ctx().request_repaint();
    }
    sharpen(p.ctx(), &take);
    let alpha = alpha * presence(p.ctx(), take.role.id);
    p.add(draw::shape(Take { alpha, ..take }));
    alpha
}

/// `take` vai para a placa sem aparecer: na primeira vez em que for mostrada, ela já está inteira.
pub fn warm(p: &Painter, take: Take) {
    if !take.loaded.on_gpu() {
        p.ctx().request_repaint();
        p.add(draw::shape(Take { alpha: 0.0, ..take }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn a_viagem_sai_de_um_lugar_e_chega_no_outro() {
        let area = Rect::from_min_size(pos2(240.0, 48.0), vec2(1160.0, 852.0));
        let (star, page) = (Shot::closed(area, pos2(700.0, 500.0), 200.0), Shot::full(area, pos2(960.0, 240.0), 850.0));
        assert_eq!(star.towards(page, 0.0), star);
        let end = star.towards(page, 1.0);
        assert!(end.face.distance(page.face) < 0.01 && (end.tall - page.tall).abs() < 0.1 && (end.open - page.open).abs() < 0.1);
        // Aberta, a íris deixa a área inteira à vista, com a borda macia fora dela.
        assert!(area.left_bottom().distance(page.iris) < page.open * (1.0 - page.feather));
    }

    #[test]
    fn a_mesma_pessoa_em_outra_tela_viaja_e_outra_pessoa_troca() {
        let ctx = Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
        let shot = |x: f32| Shot::full(area, pos2(x, 200.0), 700.0);
        let p = || Painter::new(ctx.clone(), egui::LayerId::background(), area);
        let at = |ctx: &Context| stage(ctx).unwrap();
        let moving = |ctx: &Context, id: u32| at(ctx).id == id && at(ctx).from.is_some();
        // Quem não tem cena (Verina) não baixa nada, mas o lugar dela conta do mesmo jeito.
        paint(&p(), "sky", 1503, area, shot(500.0), 1.0);
        assert!(at(&ctx).from.is_none());
        paint(&p(), "page", 1503, area, shot(700.0), 1.0);
        assert!(moving(&ctx, 1503) && at(&ctx).shot.face.x < 520.0, "sai de onde estava");
        for _ in 0..60 {
            paint(&p(), "page", 1503, area, shot(700.0), 1.0);
        }
        assert!(!moving(&ctx, 1503) && at(&ctx).shot.face.x == 700.0);
        paint(&p(), "page", 1501, area, shot(700.0), 1.0);
        assert!(at(&ctx).leaving.is_some_and(|l| l.0 == 1503) && !moving(&ctx, 1501));
    }
}
