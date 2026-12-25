//! A poeira do Céu na GPU: os emblemas ([`emblems`]). Cada grão lê um ponto do emblema de uma região e
//! viaja da estrela-guia até o lugar dele, onde fica cintilando.
//!
//! A placa calcula cada grão sozinha a partir do número dele: nada é guardado entre os quadros, e o
//! processador só manda uma dúzia de números. Se o shader não compilar, só a poeira some (`ready()`
//! vira falso, e o emblema fica no desenho de sempre).

use super::{bytes, compile, log_err, rgba};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Pos2, Rect, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static BROKEN: AtomicBool = AtomicBool::new(false);
static DUST: Mutex<Option<Dust>> = Mutex::new(None);

/// A placa desenha poeira (ou ainda não foi testada).
pub fn ready() -> bool {
    super::ready() && !BROKEN.load(Ordering::Relaxed)
}

/// Um emblema feito de poeira.
#[derive(Clone, Copy)]
pub struct Emblem {
    pub texture: egui::TextureId,
    /// Onde a imagem inteira cai, em pontos.
    pub rect: Rect,
    /// De onde a poeira sai e para onde ela volta.
    pub star: Pos2,
    pub color: Color32,
    /// 0 = tudo na estrela; 1 = o emblema formado.
    pub k: f32,
    pub alpha: f32,
    /// Giro da imagem em volta do meio (rad).
    pub turn: f32,
    /// Grãos da imagem inteira.
    pub grains: u32,
    pub t: f32,
}

/// Os emblemas, para `painter.add`, numa chamada só. `rect` é a área da tela em que podem aparecer.
pub fn emblems(rect: Rect, all: Vec<Emblem>) -> egui::Shape {
    shape(rect, move |d, gl, painter| {
        for f in &all {
            if let Some(tex) = painter.texture(f.texture) {
                unsafe { d.emblem(gl, rect, f, tex) }
            }
        }
    })
}

fn shape(rect: Rect, f: impl Fn(&Dust, &glow::Context, &egui_glow::Painter) + Send + Sync + 'static) -> egui::Shape {
    let cb = egui_glow::CallbackFn::new(move |_, painter| {
        if BROKEN.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mut slot) = DUST.lock() else { return };
        let gl = painter.gl();
        if slot.is_none() {
            match unsafe { Dust::new(gl) } {
                Ok(d) => *slot = Some(d),
                Err(e) => {
                    log_err(&format!("poeira: {e}"));
                    BROKEN.store(true, Ordering::Relaxed);
                    return;
                }
            }
        }
        if let Some(d) = slot.as_ref() {
            f(d, gl, painter);
        }
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

struct Dust {
    emblem: glow::Program,
    vao: glow::VertexArray,
    quad: glow::Buffer,
}

/// Sorteio por número do grão: o mesmo grão dá sempre o mesmo valor (0–1).
pub(super) const RANDOM: &str = "
uint mixed(uint v) { uint s = v * 747796405u + 2891336453u; uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
float rnd(uint n) { return float(mixed(n) >> 8u) / 16777216.0; }
const float PI = 3.14159265;
";

/// Os grãos do emblema.
const EMBLEM_VS: &str = "
ATTR vec2 a_corner;
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_cut;
uniform sampler2D u_tex;
uniform vec4 u_rect;
uniform vec2 u_star;
uniform vec3 u_ink;
uniform vec2 u_grid;
uniform vec2 u_turn;
uniform float u_k;
uniform float u_t;
uniform float u_alpha;
void main() {
    uint n = uint(gl_InstanceID);
    float f = float(gl_InstanceID);
    float a = rnd(n), b = rnd(n + 1000003u), c = rnd(n + 2000029u);
    vec2 size = u_rect.zw;
    vec2 cell = vec2(mod(f, u_grid.x), floor(f / u_grid.x));
    vec2 uv = (cell + 0.5 + (vec2(a, b) - 0.5) * 1.3) / u_grid;
    vec4 px = textureLod(u_tex, uv, 0.0);
    v_c = a_corner;
    v_cut = 0.0;
    if (px.a < 0.05) { v_col = vec4(0.0); gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }
    vec2 o = (uv - 0.5) * size;
    vec2 dst = u_rect.xy + 0.5 * size + vec2(u_turn.x * o.x - u_turn.y * o.y, u_turn.y * o.x + u_turn.x * o.y);

    // O emblema se monta de baixo para cima.
    float e = clamp((u_k - (1.0 - uv.y) * 0.34 - c * 0.24) / 0.42, 0.0, 1.0);
    float al = smoothstep(0.0, 0.12, e) * smoothstep(0.05, 0.4, px.a) * u_alpha;
    e = e * e * (3.0 - 2.0 * e);
    vec2 src = u_star + (vec2(a, c) - 0.5) * 26.0;
    vec2 way = dst - src;
    vec2 p = mix(src, dst, e) + vec2(-way.y, way.x) * 0.16 * sin(e * PI) * (b - 0.3);
    p += vec2(sin(u_t * 0.7 + f * 0.13), cos(u_t * 0.6 + f * 0.21)) * (0.35 + 1.6 * (1.0 - e));

    // Grãos miúdos, cada um cintilando no seu ritmo; uns poucos brilham mais.
    vec3 col = mix(u_ink * (0.55 + 0.6 * c), u_ink, smoothstep(0.45, 1.0, e));
    float shine = 0.45 + 0.55 * sin(u_t * (0.8 + 1.7 * a) + f) + 0.9 * step(0.97, b);
    v_col = vec4(col * al * max(shine, 0.0), 0.0);
    gl_Position = to_ndc(p + a_corner * (0.55 + 0.9 * c * c * c));
}
";

/// O grão: um ponto macio, ou um losango (os cristais).
const GRAIN_FS: &str = "
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_cut;
void main() {
    float d = mix(length(v_c), abs(v_c.x) + abs(v_c.y), v_cut);
    float k = 1.0 - smoothstep(0.55, 1.0, d);
    if (k <= 0.0) { discard; }
    o_color = v_col * k;
}
";

impl Dust {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            let vs = |s: &str| format!("{RANDOM}{s}");
            let emblem = compile(gl, v, &vs(EMBLEM_VS), GRAIN_FS, &["a_corner"])?;
            let vao = gl.create_vertex_array()?;
            let quad = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { emblem, vao, quad })
        }
    }

    unsafe fn begin(&self, gl: &glow::Context, prog: glow::Program, rect: Rect) {
        unsafe {
            gl.use_program(Some(prog));
            two(gl, prog, "u_origin", rect.min.to_vec2());
            two(gl, prog, "u_size", rect.size().max(Vec2::splat(1.0)));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
        }
    }

    unsafe fn end(&self, gl: &glow::Context) {
        unsafe {
            gl.disable_vertex_attrib_array(0);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }

    unsafe fn emblem(&self, gl: &glow::Context, rect: Rect, f: &Emblem, tex: glow::Texture) {
        let [r, g, b, _] = rgba(f.color.to_opaque());
        let rows = (f.grains.max(64) as f32 * f.rect.height() / f.rect.width().max(1.0)).sqrt().max(1.0).round();
        let cols = (f.grains as f32 / rows).max(1.0).round();
        unsafe {
            let p = self.emblem;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            self.begin(gl, p, rect);
            let at = |n: &str| gl.get_uniform_location(p, n);
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            gl.uniform_4_f32(at("u_rect").as_ref(), f.rect.min.x, f.rect.min.y, f.rect.width(), f.rect.height());
            gl.uniform_3_f32(at("u_ink").as_ref(), r, g, b);
            two(gl, p, "u_star", f.star.to_vec2());
            two(gl, p, "u_grid", Vec2::new(cols, rows));
            two(gl, p, "u_turn", Vec2::angled(f.turn));
            one(gl, p, "u_k", f.k);
            one(gl, p, "u_t", f.t);
            one(gl, p, "u_alpha", f.alpha);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (cols * rows) as i32);
            self.end(gl);
        }
    }
}

pub(super) unsafe fn one(gl: &glow::Context, p: glow::Program, name: &str, v: f32) {
    unsafe { gl.uniform_1_f32(gl.get_uniform_location(p, name).as_ref(), v) }
}

pub(super) unsafe fn two(gl: &glow::Context, p: glow::Program, name: &str, v: Vec2) {
    unsafe { gl.uniform_2_f32(gl.get_uniform_location(p, name).as_ref(), v.x, v.y) }
}
