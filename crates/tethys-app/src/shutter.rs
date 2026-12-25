//! A foto da tela que sai.
//!
//! O egui só desenha a tela nova: sem isto, a antiga some de um quadro para o outro e toda passagem parece um
//! corte. No quadro em que a tela troca, a placa de vídeo copia o que acabou de desenhar ([`take`]), e a
//! passagem usa essa foto por cima da tela nova. São quatro:
//!
//! - **abrir** ([`open`]): a foto fica parada e um buraco cresce nela, da estrela até a página inteira. A
//!   tela nova aparece por dentro dele.
//! - **passar** ([`through`]): a foto escurece e a tela nova acende no lugar dela. É a da grade com a ficha:
//!   as duas nunca se leem ao mesmo tempo, e nada viaja de uma para a outra.
//! - **sumir** ([`fade`]): a foto se apaga, andando junto com a câmera de quem viaja ([`follow`]). O que
//!   estava em volta da pessoa sai no mesmo movimento que ela, sem deixar um fantasma no lugar antigo.
//! - **fechar** ([`into`]): a foto encolhe até um ponto (a volta a uma estrela de quem não tem cena).
//!
//! Sem placa de vídeo, ou com "Reduzir movimento", não há foto e a tela nova só acende.

use crate::figure::smooth;
use crate::gpu::{bytes, compile, log_err};
use crate::motion::{glide, HERO};
use crate::theme;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{lerp, Context, Id, Pos2, Rect, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use web_time::Instant;

/// Quanto a foto leva para sumir quando a pessoa viaja (s).
const FADE: f32 = 0.30;
/// A passagem pelo escuro (s), e a fração dela em que a foto já escureceu.
const THROUGH: f32 = 0.38;
const DARK: f32 = 0.42;
/// A foto fica na placa este tempo sem uso (s).
const IDLE: f32 = 4.0;

/// Uma janela de cantos redondos (ou um círculo) com a borda sumindo nos últimos `soft` pontos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub rect: Rect,
    pub round: f32,
    pub soft: f32,
}

impl Hole {
    pub fn disc(at: Pos2, r: f32, soft: f32) -> Self {
        Self { rect: Rect::from_center_size(at, Vec2::splat(2.0 * r)), round: r, soft }
    }
    fn towards(self, to: Self, e: f32) -> Self {
        Self { rect: between(self.rect, to.rect, e), round: lerp(self.round..=to.round, e), soft: lerp(self.soft..=to.soft, e) }
    }
}

pub fn between(a: Rect, b: Rect, e: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, e), a.max.lerp(b.max, e))
}

/// Um ponto da imagem que viaja e o tamanho dela: dois destes dizem quanto a câmera andou.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub at: Pos2,
    pub size: f32,
}

#[derive(Clone, Copy)]
enum Way {
    Open { from: Hole, to: Hole, zoom: f32 },
    Through,
    Fade,
    Into(Hole),
}

impl Way {
    fn whole(self) -> f32 {
        match self {
            Way::Open { .. } | Way::Into(_) => HERO,
            Way::Through => THROUGH,
            Way::Fade => FADE,
        }
    }
}

#[derive(Clone, Copy)]
struct Run {
    way: Way,
    /// De quem é a ficha que saiu ou entrou.
    who: u32,
    /// Tempo passado (s): anda quadro a quadro, então um quadro lento atrasa a passagem em vez de pular.
    run: f32,
    cam: Option<(Cam, Cam)>,
    /// A área da tela na foto: só ela anda com a câmera (a barra lateral e o cabeçalho ficam).
    page: Rect,
}

fn key(s: &'static str) -> Id {
    Id::unique(("shutter", s))
}

fn run(ctx: &Context) -> Option<Run> {
    ctx.data(|d| d.get_temp(key("run")))
}

/// A tela diz a cada quadro onde fica a área dela.
pub fn page(ctx: &Context, area: Rect) {
    ctx.data_mut(|d| d.insert_temp(key("page"), area));
}

/// A tela vai trocar no próximo quadro: guarda a foto deste.
pub fn take(ctx: &Context) {
    if theme::reduced(ctx) || !ready() {
        return;
    }
    let nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.remove::<Run>(key("run"));
        d.insert_temp(key("taken"), nr);
    });
    let cb = egui_glow::CallbackFn::new(|info, painter| with(painter.gl(), |s, gl| unsafe { s.copy(gl, info.screen_size_px) }));
    let rect = ctx.content_rect();
    ctx.layer_painter(egui::LayerId::debug()).add(egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) }));
    ctx.request_repaint();
}

fn start(ctx: &Context, who: u32, way: Way) -> bool {
    let nr = ctx.cumulative_frame_nr();
    let (taken, page) = ctx.data(|d| (d.get_temp::<u64>(key("taken")), d.get_temp::<Rect>(key("page"))));
    let fresh = taken.is_some_and(|t| t + 2 >= nr) && ready() && !theme::reduced(ctx);
    if fresh {
        let page = page.unwrap_or(ctx.content_rect());
        ctx.data_mut(|d| d.insert_temp(key("run"), Run { way, who, run: 0.0, cam: None, page }));
        ctx.request_repaint();
    }
    fresh
}

/// A tela nova aparece por dentro de `from`, que cresce até `to`. `zoom` = quanto a foto se aproxima.
pub fn open(ctx: &Context, who: u32, from: Hole, to: Hole, zoom: f32) -> bool {
    start(ctx, who, Way::Open { from, to, zoom })
}

/// A foto escurece e a tela nova acende.
pub fn through(ctx: &Context, who: u32) -> bool {
    start(ctx, who, Way::Through)
}

/// A foto se apaga por cima da tela nova.
pub fn fade(ctx: &Context, who: u32) -> bool {
    start(ctx, who, Way::Fade)
}

/// A foto que se apaga passa a se fechar em `to`.
pub fn into(ctx: &Context, to: Hole) {
    ctx.data_mut(|d| {
        if let Some(mut r) = d.get_temp::<Run>(key("run")) {
            if !matches!(r.way, Way::Open { .. }) {
                r.way = Way::Into(to);
                d.insert_temp(key("run"), r);
            }
        }
    });
}

/// Quem viaja diz de onde saiu e onde está: a foto anda junto.
pub fn follow(ctx: &Context, from: Cam, now: Cam) {
    ctx.data_mut(|d| {
        if let Some(mut r) = d.get_temp::<Run>(key("run")) {
            r.cam = Some((from, now));
            d.insert_temp(key("run"), r);
        }
    });
}

/// Há uma passagem com foto agora: a tela nova não precisa da entrada dela.
pub fn busy(ctx: &Context) -> bool {
    run(ctx).is_some()
}

/// De quem é a ficha que está sumindo.
pub fn leaving(ctx: &Context) -> Option<u32> {
    run(ctx).filter(|r| !matches!(r.way, Way::Open { .. })).map(|r| r.who)
}

/// Quanto se vê do que chega por último na tela nova (0–1): o que é pintado por cima da foto, ou que se
/// leria junto com ela.
pub fn settled(ctx: &Context) -> f32 {
    run(ctx).map_or(1.0, |r| smooth((r.run / r.way.whole() - 0.5) / 0.45))
}

/// O que a placa desenha neste quadro.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// A janela, e de que lado dela a foto aparece (1 = fora, -1 = dentro, 0 = em todo lugar).
    hole: Hole,
    side: f32,
    alpha: f32,
    dim: f32,
    /// O ponto `from` da foto cai em `at`, com ela `scale` vezes maior.
    from: Pos2,
    at: Pos2,
    scale: f32,
}

/// `None` = acabou.
fn frame(r: &Run) -> Option<Look> {
    let whole = Hole { rect: r.page, round: 0.0, soft: 1.0 };
    let still = Look { hole: whole, side: 0.0, alpha: 1.0, dim: 0.0, from: r.page.center(), at: r.page.center(), scale: 1.0 };
    let x = r.run / r.way.whole();
    if x >= 1.0 {
        return None;
    }
    let e = glide(x);
    Some(match r.way {
        Way::Open { from, to, zoom } => {
            let c = from.rect.center();
            Look { hole: from.towards(to, e), side: 1.0, alpha: 1.0 - smooth((x - 0.45) / 0.55), dim: 0.5 * e, from: c, at: c, scale: lerp(1.0..=zoom, e) }
        }
        Way::Through => Look { dim: smooth(x / DARK), alpha: 1.0 - smooth((x - DARK) / (1.0 - DARK)), ..still },
        Way::Fade => {
            let (from, now) = r.cam.unwrap_or((Cam { at: still.at, size: 1.0 }, Cam { at: still.at, size: 1.0 }));
            Look { alpha: 1.0 - smooth(x), from: from.at, at: now.at, scale: now.size / from.size.max(1e-3), ..still }
        }
        Way::Into(to) => {
            let hole = whole.towards(to, e);
            let small = (to.rect.width() / r.page.width().max(1.0)).max(0.05);
            Look { hole, side: -1.0, alpha: 1.0 - smooth((x - 0.35) / 0.55), at: hole.rect.center(), scale: small.powf(e), ..still }
        }
    })
}

/// Uma vez por quadro, depois da tela: a foto por cima dela, e por baixo de quem voa.
pub fn paint(ctx: &Context) {
    let Some(mut r) = run(ctx) else { return };
    r.run += ctx.input(|i| i.unstable_dt).min(0.05);
    let Some(look) = frame(&r) else {
        ctx.data_mut(|d| d.remove::<Run>(key("run")));
        return;
    };
    ctx.data_mut(|d| d.insert_temp(key("run"), r));
    ctx.request_repaint();
    let (rect, page) = (ctx.content_rect(), r.page);
    let cb = egui_glow::CallbackFn::new(move |_, painter| with(painter.gl(), |s, gl| unsafe { s.show(gl, rect, page, &look) }));
    ctx.layer_painter(egui::LayerId::background()).add(egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) }));
}

// ---------------------------------------------------------------------------
// Placa de vídeo
// ---------------------------------------------------------------------------

static BROKEN: AtomicBool = AtomicBool::new(false);
static SLOT: Mutex<Option<Darkroom>> = Mutex::new(None);

fn ready() -> bool {
    crate::gpu::ready() && !BROKEN.load(Ordering::Relaxed)
}

struct Darkroom {
    program: glow::Program,
    vao: glow::VertexArray,
    tri: glow::Buffer,
    photo: Option<glow::Texture>,
    used: Instant,
}

fn with(gl: &glow::Context, f: impl FnOnce(&mut Darkroom, &glow::Context) -> Result<(), String>) {
    if BROKEN.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut slot) = SLOT.lock() else { return };
    let r = match slot.as_mut() {
        Some(s) => f(s, gl),
        None => unsafe { Darkroom::new(gl) }.and_then(|s| f(slot.insert(s), gl)),
    };
    if let Err(e) = r {
        log_err(&format!("foto da tela: {e}"));
        BROKEN.store(true, Ordering::Relaxed);
    }
}

/// Solta a foto que ninguém usa há um tempo.
pub fn gc(gl: &glow::Context) {
    let Ok(mut slot) = SLOT.lock() else { return };
    if let Some(s) = slot.as_mut().filter(|s| s.used.elapsed().as_secs_f32() > IDLE) {
        if let Some(t) = s.photo.take() {
            unsafe { gl.delete_texture(t) };
        }
    }
}

const VS: &str = "
ATTR vec2 a_pos;
VARY vec2 v_uv;
void main() { v_uv = a_pos * 0.5 + 0.5; gl_Position = vec4(a_pos, 0.0, 1.0); }
";

const FS: &str = "
VARY vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_area;
uniform vec4 u_page;
uniform vec4 u_hole;
uniform vec2 u_edge;
uniform vec3 u_side;
uniform vec4 u_cam;
uniform float u_scale;
void main() {
    vec2 at = vec2(v_uv.x, 1.0 - v_uv.y) * u_area;
    vec2 src = at;
    float a = u_side.y;
    float dim = 0.0;
    // Só a área da tela anda e escurece; em volta dela a foto fica parada.
    if (all(greaterThanEqual(at, u_page.xy)) && all(lessThanEqual(at, u_page.zw))) {
        dim = u_side.z;
        src = (at - u_cam.zw) / u_scale + u_cam.xy;
        vec2 in_ = min(src - u_page.xy, u_page.zw - src);
        a *= smoothstep(-1.0, 0.0, min(in_.x, in_.y));
    }
    vec2 q = abs(at - u_hole.xy) - u_hole.zw + u_edge.x;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - u_edge.x;
    float out_ = smoothstep(-u_edge.y, 0.0, d);
    a *= u_side.x > 0.5 ? out_ : (u_side.x < -0.5 ? 1.0 - out_ : 1.0);
    vec3 c = texture(u_tex, vec2(src.x / u_area.x, 1.0 - src.y / u_area.y)).rgb * (1.0 - dim);
    o_color = vec4(c * a, a);
}
";

impl Darkroom {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            let program = compile(gl, v, VS, FS, &["a_pos"])?;
            let (vao, tri) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 3.0, -1.0, -1.0, 3.0]), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { program, vao, tri, photo: None, used: Instant::now() })
        }
    }

    unsafe fn copy(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<(), String> {
        unsafe {
            let tex = match self.photo {
                Some(t) => t,
                None => gl.create_texture()?,
            };
            self.photo = Some(tex);
            self.used = Instant::now();
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            // Sem opacidade: a janela pode não ter esse canal.
            gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB8, 0, 0, size[0] as i32, size[1] as i32, 0);
            for (k, v) in [(glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_MIN_FILTER, glow::LINEAR)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
        Ok(())
    }

    unsafe fn show(&mut self, gl: &glow::Context, area: Rect, page: Rect, l: &Look) -> Result<(), String> {
        let Some(tex) = self.photo else { return Ok(()) };
        self.used = Instant::now();
        unsafe {
            let p = self.program;
            let at = |n: &str| gl.get_uniform_location(p, n);
            let o = area.min.to_vec2();
            let (h, c) = (l.hole.rect.size() * 0.5, l.hole.rect.center() - o);
            gl.use_program(Some(p));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            gl.uniform_2_f32(at("u_area").as_ref(), area.width(), area.height());
            gl.uniform_4_f32(at("u_page").as_ref(), page.left() - o.x, page.top() - o.y, page.right() - o.x, page.bottom() - o.y);
            gl.uniform_4_f32(at("u_hole").as_ref(), c.x, c.y, h.x, h.y);
            gl.uniform_2_f32(at("u_edge").as_ref(), l.hole.round.min(h.x).min(h.y), l.hole.soft.max(1.0));
            gl.uniform_3_f32(at("u_side").as_ref(), l.side, l.alpha.clamp(0.0, 1.0), l.dim);
            gl.uniform_4_f32(at("u_cam").as_ref(), l.from.x - o.x, l.from.y - o.y, l.at.x - o.x, l.at.y - o.y);
            gl.uniform_1_f32(at("u_scale").as_ref(), l.scale.max(1e-3));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.tri));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.disable_vertex_attrib_array(0);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        Ok(())
    }
}

/// O círculo em volta de `at` que cobre `area` inteira, com a borda macia fora dela.
pub fn around(area: Rect, at: Pos2) -> Hole {
    let far = [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()].iter().map(|c| c.distance(at)).fold(0.0, f32::max);
    let soft = far * 0.35;
    Hole::disc(at, far + soft, soft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn at(way: Way, run: f32) -> Option<Look> {
        frame(&Run { way, who: 7, run, cam: None, page: page() })
    }
    fn page() -> Rect {
        Rect::from_min_max(pos2(240.0, 48.0), pos2(1440.0, 860.0))
    }

    #[test]
    fn a_janela_sai_da_estrela_e_chega_na_pagina() {
        let star = Hole::disc(pos2(900.0, 500.0), 40.0, 6.0);
        let end = around(page(), star.rect.center());
        let way = Way::Open { from: star, to: end, zoom: 1.35 };
        let (a, b) = (at(way, 0.0).unwrap(), at(way, HERO * 0.999).unwrap());
        assert!(a.hole == star && a.alpha == 1.0 && a.side == 1.0 && a.scale == 1.0);
        assert!((b.hole.rect.width() - end.rect.width()).abs() < 1.0 && b.alpha < 0.01);
        assert!(at(way, HERO).is_none());
    }

    #[test]
    fn entre_a_grade_e_a_ficha_passa_pelo_escuro() {
        // Enquanto a tela nova aparece, da antiga só sobra o escuro.
        for i in 0..100 {
            let l = at(Way::Through, THROUGH * i as f32 / 100.0).unwrap();
            assert!((l.alpha == 1.0 || l.dim == 1.0) && l.scale == 1.0 && l.side == 0.0);
        }
        assert!(at(Way::Through, 0.0).unwrap().dim == 0.0 && at(Way::Through, THROUGH * 0.99).unwrap().alpha < 0.01);
    }

    #[test]
    fn o_circulo_da_estrela_cobre_a_tela_no_fim() {
        let star = pos2(900.0, 500.0);
        let end = around(page(), star);
        for c in [page().left_top(), page().right_top(), page().left_bottom(), page().right_bottom()] {
            assert!(c.distance(star) <= end.round - end.soft + 0.01, "a borda macia fica fora da tela");
        }
    }

    #[test]
    fn a_foto_anda_com_a_camera_e_se_apaga() {
        let cam = |x: f32, size: f32| Cam { at: pos2(x, 300.0), size };
        let r = Run { way: Way::Fade, who: 7, run: FADE * 0.5, cam: Some((cam(700.0, 400.0), cam(800.0, 600.0))), page: page() };
        let l = frame(&r).unwrap();
        assert!(l.from.x == 700.0 && l.at.x == 800.0 && (l.scale - 1.5).abs() < 1e-5 && (l.alpha - 0.5).abs() < 0.01);
        // Sem ninguém viajando ela fica no lugar.
        let l = at(Way::Fade, 0.1).unwrap();
        assert!(l.from == l.at && l.scale == 1.0);
        let l = at(Way::Into(Hole::disc(pos2(600.0, 400.0), 14.0, 8.0)), HERO * 0.8).unwrap();
        assert!(l.side == -1.0 && l.scale < 0.2 && l.alpha < 0.2);
    }
}
