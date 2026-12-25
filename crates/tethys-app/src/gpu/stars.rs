//! As estrelas da Galáxia na GPU: milhares de pontos com altura, em volta do plano dela.
//!
//! A estrela `n` fica a `n` ângulos áureos da primeira, como as sementes de um girassol: sem fila e sem
//! buraco, com qualquer quantidade. A cor e o brilho saem da imagem da galáxia no lugar em que ela passa,
//! então elas acendem dentro dos braços e somem na poeira. A altura é o que dá volume: ao girar ou
//! inclinar, as de cima correm mais que as de baixo.
//!
//! A placa faz a conta inteira a partir do número da estrela; o processador só manda a câmera. Se o
//! shader não compilar, ficam só as estrelas que já estão na imagem.

use super::dust::{one, two, RANDOM};
use super::{bytes, compile, log_err};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Pos2, Rect, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static BROKEN: AtomicBool = AtomicBool::new(false);
static STARS: Mutex<Option<Stars>> = Mutex::new(None);

/// Ondas ao mesmo tempo (o tamanho do uniforme no shader).
pub const WAVES: usize = 4;

/// O que muda de um quadro para o outro.
#[derive(Clone, Copy)]
pub struct Shot {
    /// A imagem da galáxia, e metade do lado dela em raios.
    pub texture: egui::TextureId,
    pub reach: f32,
    pub count: u32,
    /// Centro na tela, pontos por unidade do plano e o raio da galáxia.
    pub center: Pos2,
    pub scale: f32,
    pub radius: f32,
    /// Seno e cosseno da inclinação, giro da câmera e distância focal.
    pub optics: [f32; 4],
    /// Giro da galáxia, quanto falta desenrolar, até onde já nasceu e quanto o puxão a encolhe.
    pub turned: f32,
    pub twist: f32,
    pub front: f32,
    pub squeeze: f32,
    /// Ondas: centro (x, y), raio da frente e altura; e a largura da crista.
    pub waves: [[f32; 4]; WAVES],
    pub crest: f32,
    pub alpha: f32,
    pub t: f32,
}

/// As estrelas, para `painter.add`, numa chamada só.
pub fn stars(rect: Rect, s: Shot) -> egui::Shape {
    let cb = egui_glow::CallbackFn::new(move |_, painter| {
        if BROKEN.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mut slot) = STARS.lock() else { return };
        let gl = painter.gl();
        if slot.is_none() {
            match unsafe { Stars::new(gl) } {
                Ok(d) => *slot = Some(d),
                Err(e) => {
                    log_err(&format!("estrelas: {e}"));
                    BROKEN.store(true, Ordering::Relaxed);
                    return;
                }
            }
        }
        if let (Some(d), Some(tex)) = (slot.as_ref(), painter.texture(s.texture)) {
            unsafe { d.draw(gl, rect, &s, tex) }
        }
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

struct Stars {
    prog: glow::Program,
    vao: glow::VertexArray,
    quad: glow::Buffer,
}

const VS: &str = "
ATTR vec2 a_corner;
VARY vec2 v_c;
VARY vec3 v_col;
uniform sampler2D u_tex;
uniform vec4 u_cam;
uniform vec4 u_lens;
uniform vec4 u_spin;
uniform vec4 u_wave[4];
uniform float u_crest;
uniform float u_reach;
uniform float u_n;
uniform float u_alpha;
uniform float u_t;
const float TAU = 6.2831853;
void main() {
    uint n = uint(gl_InstanceID);
    float f = float(gl_InstanceID);
    float a = rnd(n), b = rnd(n + 1000003u), c = rnd(n + 2000029u), d = rnd(n + 3000017u);
    v_c = a_corner;
    v_col = vec3(0.0);

    // O lugar: um angulo aureo por estrela, com o meio mais cheio que a beira. O sorteio desmancha a
    // regularidade, que de perto viraria um desenho.
    float r = 1.12 * pow((f + 0.5) / u_n, 0.72) * (1.0 + 0.07 * (b - 0.5));
    float ang = fract(f * 0.38196601) * TAU + 0.5 * (a - 0.5);
    // Voltas inteiras a mais que a galaxia: no fim da volta dela, nada salta.
    ang += u_spin.x * (r < 0.45 ? 2.0 : 1.0);
    if (r > u_spin.z) { gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }

    // A cor e a da imagem ali.
    vec2 at = vec2(cos(ang), sin(ang)) * r;
    vec3 ink = textureLod(u_tex, 0.5 + vec2(0.5, -0.5) * at / u_reach, 2.0).rgb;
    float lum = dot(ink, vec3(0.3, 0.6, 0.1));
    // Poucas brilham muito.
    float mag = pow(c, 9.0);
    float halo = step(0.955, d);
    float glow = mix(0.10 + 1.15 * lum, 0.34, halo);
    vec3 col = mix(ink / max(max(ink.r, max(ink.g, ink.b)), 0.05), vec3(1.0, 0.95, 0.88), 0.35);
    float beat = 1.0 - 0.35 * step(0.6, b) * (0.5 + 0.5 * sin(u_t * (0.5 + 1.8 * a) + f));
    v_col = col * glow * (0.30 + 0.9 * mag) * beat * u_alpha * smoothstep(0.0, 0.15, u_spin.z - r);

    // A altura: um disco fino, um bojo redondo no meio e umas poucas soltas em volta.
    float up = (a + b + d) / 1.5 - 1.0;
    float z = u_cam.w * up * (0.055 + 0.16 * exp(-r * r / 0.03)) * (1.0 + 4.0 * halo);
    float w = ang + u_spin.x - u_spin.y * r;
    vec2 q = vec2(cos(w), sin(w)) * (r * u_cam.w * u_spin.w);
    for (int k = 0; k < 4; k++) {
        float far = (length(q - u_wave[k].xy) - u_wave[k].z) / u_crest;
        z += u_wave[k].w * exp(-0.5 * far * far);
    }
    float s = sin(u_lens.z), co = cos(u_lens.z);
    q = vec2(q.x * co - q.y * s, q.x * s + q.y * co);
    float near = max(u_lens.w - (q.y * u_lens.x + z * u_lens.y), u_lens.w * 0.1);
    float k = u_lens.w / near;
    vec2 p = u_cam.xy + vec2(q.x, q.y * u_lens.y - z * u_lens.x) * (k * u_cam.z);
    float size = (0.62 + 1.5 * mag) * k * clamp(sqrt(u_cam.z * 1.6), 0.75, 2.0);
    gl_Position = to_ndc(p + a_corner * size);
}
";

const FS: &str = "
VARY vec2 v_c;
VARY vec3 v_col;
void main() {
    float k = 1.0 - smoothstep(0.35, 1.0, length(v_c));
    if (k <= 0.0) { discard; }
    o_color = vec4(v_col * k, 0.0);
}
";

impl Stars {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            let prog = compile(gl, v, &format!("{RANDOM}{VS}"), FS, &["a_corner"])?;
            let vao = gl.create_vertex_array()?;
            let quad = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { prog, vao, quad })
        }
    }

    unsafe fn draw(&self, gl: &glow::Context, rect: Rect, s: &Shot, tex: glow::Texture) {
        unsafe {
            let p = self.prog;
            gl.use_program(Some(p));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let at = |n: &str| gl.get_uniform_location(p, n);
            two(gl, p, "u_origin", rect.min.to_vec2());
            two(gl, p, "u_size", rect.size().max(Vec2::splat(1.0)));
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            gl.uniform_4_f32(at("u_cam").as_ref(), s.center.x, s.center.y, s.scale, s.radius);
            gl.uniform_4_f32_slice(at("u_lens").as_ref(), &s.optics);
            gl.uniform_4_f32(at("u_spin").as_ref(), s.turned, s.twist, s.front, s.squeeze);
            gl.uniform_4_f32_slice(at("u_wave[0]").as_ref(), s.waves.as_flattened());
            one(gl, p, "u_crest", s.crest);
            one(gl, p, "u_reach", s.reach);
            one(gl, p, "u_n", s.count as f32);
            one(gl, p, "u_alpha", s.alpha);
            one(gl, p, "u_t", s.t);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, s.count as i32);
            gl.disable_vertex_attrib_array(0);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }
}
