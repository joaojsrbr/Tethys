//! Pintura na GPU para o Céu: nebulosas volumétricas (ruído fractal com dobras e faixas escuras)
//! e brilho de estrela (bloom aditivo com raios). Roda dentro do quadro do egui por
//! `egui_glow::CallbackFn` — o mesmo caminho no Windows (OpenGL) e na web (WebGL2).
//!
//! Se a GPU não aceitar (WebGL1, driver sem VAO, shader que não compila), o estado vira
//! `FAILED` e quem chama volta para o desenho em malhas do egui (`ready()` = false).
//!
//! As cores saem com alfa 0 na mistura pré-multiplicada do egui (ONE, ONE_MINUS_SRC_ALPHA):
//! somam luz sem apagar o que está atrás. As faixas escuras das nebulosas usam alfa > 0 com cor 0.

use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Pos2, Rect};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

pub mod dust;
pub mod stars;

const UNKNOWN: u8 = 0;
const OK: u8 = 1;
const FAILED: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(UNKNOWN);
static GPU: Mutex<Option<Gpu>> = Mutex::new(None);

/// Máximo de nebulosas por quadro (uniform array no shader).
pub const MAX_NEBULAE: usize = 8;

/// A GPU pinta (ou ainda não foi testada). Falso: use o desenho em malhas.
pub fn ready() -> bool {
    STATE.load(Ordering::Relaxed) != FAILED
}

/// Uma nebulosa: centro e raio em pontos de tela, cor, intensidade 0–1 e semente da forma.
#[derive(Clone, Copy)]
pub struct Nebula {
    pub center: Pos2,
    pub radius: f32,
    pub color: Color32,
    pub intensity: f32,
    pub seed: f32,
}

/// Um brilho de estrela: centro e raio do halo em pontos, cor (já com a opacidade) e quanto de
/// raio em cruz (0 = sem).
#[derive(Clone, Copy)]
pub struct Glow {
    pub center: Pos2,
    pub radius: f32,
    pub color: Color32,
    pub spikes: f32,
}

/// Forma pronta para `painter.add`/`painter.set`: nebulosas sobre `rect`.
/// `t` é o tempo (parado com movimento reduzido); `drift` desloca o ruído com a câmera.
pub fn nebulae(rect: Rect, list: &[Nebula], t: f32, drift: egui::Vec2) -> egui::Shape {
    let list: Vec<Nebula> = list.iter().copied().take(MAX_NEBULAE).collect();
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        run(painter.gl(), |g, gl| unsafe { g.draw_nebulae(gl, &info, rect, &list, t, drift) });
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

/// Forma pronta para `painter.add`/`painter.set`: todos os brilhos numa chamada.
pub fn glows(rect: Rect, list: Vec<Glow>) -> egui::Shape {
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        run(painter.gl(), |g, gl| unsafe { g.draw_glows(gl, &info, rect, &list) });
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

fn run(gl: &Arc<glow::Context>, f: impl FnOnce(&mut Gpu, &glow::Context)) {
    if STATE.load(Ordering::Relaxed) == FAILED {
        return;
    }
    let Ok(mut slot) = GPU.lock() else { return };
    if slot.is_none() {
        match unsafe { Gpu::new(gl) } {
            Ok(g) => {
                *slot = Some(g);
                STATE.store(OK, Ordering::Relaxed);
            }
            Err(e) => {
                log_err(&e);
                STATE.store(FAILED, Ordering::Relaxed);
                return;
            }
        }
    }
    if let Some(g) = slot.as_mut() {
        f(g, gl);
    }
}

pub fn log_err(e: &str) {
    #[cfg(target_arch = "wasm32")]
    web_sys::console::warn_1(&format!("[gpu] {e} — usando o desenho em malhas").into());
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("[gpu] {e} — usando o desenho em malhas");
}

/// Uma tela à parte: o que se pinta nela pode entrar no quadro depois, ou virar arquivo.
pub struct Canvas {
    pub fbo: glow::Framebuffer,
    pub tex: glow::Texture,
    pub size: [i32; 2],
}

impl Canvas {
    pub unsafe fn new(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        unsafe {
            let tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0], size[1], 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            clamp(gl);
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("tela à parte incompleta ({status:#x})"));
            }
            Ok(Self { fbo, tex, size })
        }
    }

    pub unsafe fn free(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.fbo);
            gl.delete_texture(self.tex);
        }
    }
}

/// A textura ligada agora não repete e é suavizada.
pub unsafe fn clamp(gl: &glow::Context) {
    unsafe {
        for (k, v) in [(glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_MIN_FILTER, glow::LINEAR)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
    }
}

struct Gpu {
    neb: glow::Program,
    glow: glow::Program,
    vao: glow::VertexArray,
    tri: glow::Buffer,
    quads: glow::Buffer,
}

/// Cabeçalho comum: versão do GLSL e macros para escrever um shader só (GLSL 1.2/1.4, ES 1/3).
fn header(v: egui_glow::ShaderVersion, frag: bool) -> String {
    let mut s = v.version_declaration().to_string();
    if v.is_embedded() {
        s.push_str("precision highp float;\n");
    }
    if v.is_new_shader_interface() {
        s.push_str(if frag { "#define VARY in\nout vec4 o_color;\n" } else { "#define ATTR in\n#define VARY out\n" });
    } else {
        s.push_str(if frag { "#define VARY varying\n#define o_color gl_FragColor\n" } else { "#define ATTR attribute\n#define VARY varying\n" });
    }
    s
}

/// Pontos de tela → coordenadas do recorte (y para cima).
const TO_NDC: &str = "
uniform vec2 u_origin;
uniform vec2 u_size;
vec4 to_ndc(vec2 p) {
    vec2 k = (p - u_origin) / u_size;
    return vec4(k.x * 2.0 - 1.0, 1.0 - k.y * 2.0, 0.0, 1.0);
}
";

const NEB_VS: &str = "
ATTR vec2 a_pos;
VARY vec2 v_p;
void main() {
    vec2 k = a_pos * 0.5 + 0.5;
    v_p = u_origin + vec2(k.x, 1.0 - k.y) * u_size;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
";

const NEB_FS: &str = "
VARY vec2 v_p;
uniform float u_t;
uniform vec2 u_drift;
uniform float u_n;
uniform vec4 u_c[8];
uniform vec4 u_k[8];
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float s = 0.0; float a = 0.5;
    for (int o = 0; o < 4; o++) { s += a * noise(p); p = p * 2.03 + vec2(17.1, 9.2); a *= 0.5; }
    return s;
}
void main() {
    vec3 light = vec3(0.0);
    float dark = 0.0;
    for (int i = 0; i < 8; i++) {
        if (float(i) >= u_n) { break; }
        vec4 c = u_c[i];
        vec2 d = (v_p - c.xy) / c.z;
        float r2 = dot(d, d);
        if (r2 > 2.6) { continue; }
        float fall = exp(-r2 * 1.7);
        vec2 q = d * 2.4 + u_k[i].w * 13.7 + u_drift;
        // Domínio torcido: filamentos que escorrem devagar.
        vec2 w = vec2(fbm(q + vec2(0.0, u_t * 0.035)), fbm(q + vec2(5.2, 1.3) - u_t * 0.028));
        float n = fbm(q + 1.8 * w);
        float body = smoothstep(0.32, 0.86, n) * fall;
        float core = exp(-r2 * 6.0) * 0.35;
        float lane = smoothstep(0.52, 0.64, fbm(q * 2.6 + 3.7 + w)) * fall;
        vec3 col = u_k[i].rgb;
        light += col * (body + core * smoothstep(0.2, 0.7, n)) * c.w;
        light += mix(col, vec3(1.0), 0.6) * pow(max(body - 0.25, 0.0), 2.0) * 1.4 * c.w;
        dark += lane * 0.22 * c.w;
    }
    o_color = vec4(light * (1.0 - min(dark, 0.6)), min(dark, 0.45));
}
";

const GLOW_VS: &str = "
ATTR vec2 a_corner;
ATTR vec2 a_center;
ATTR float a_rad;
ATTR vec4 a_col;
ATTR float a_spike;
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_spike;
void main() {
    v_c = a_corner;
    v_col = a_col;
    v_spike = a_spike;
    gl_Position = to_ndc(a_center + a_corner * a_rad);
}
";

const GLOW_FS: &str = "
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_spike;
void main() {
    float d = length(v_c);
    if (d >= 1.0) { discard; }
    float edge = 1.0 - d;
    float halo = exp(-d * 4.2) * edge;
    float core = exp(-d * d * 60.0);
    float spike = (exp(-abs(v_c.x) * 55.0) + exp(-abs(v_c.y) * 55.0)) * edge * edge * edge * v_spike;
    float e = halo * 0.85 + core * 1.3 + spike * 0.9;
    o_color = vec4(v_col.rgb * v_col.a * e, 0.0);
}
";

pub unsafe fn compile(gl: &glow::Context, v: egui_glow::ShaderVersion, vs: &str, fs: &str, attrs: &[&str]) -> Result<glow::Program, String> {
    unsafe {
        let prog = gl.create_program()?;
        let srcs = [(glow::VERTEX_SHADER, format!("{}{TO_NDC}{vs}", header(v, false))), (glow::FRAGMENT_SHADER, format!("{}{fs}", header(v, true)))];
        let mut shaders = vec![];
        for (kind, src) in srcs {
            let sh = gl.create_shader(kind)?;
            gl.shader_source(sh, &src);
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) {
                return Err(format!("shader: {}", gl.get_shader_info_log(sh)));
            }
            gl.attach_shader(prog, sh);
            shaders.push(sh);
        }
        for (k, a) in attrs.iter().enumerate() {
            gl.bind_attrib_location(prog, k as u32, a);
        }
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) {
            return Err(format!("link: {}", gl.get_program_info_log(prog)));
        }
        for sh in shaders {
            gl.detach_shader(prog, sh);
            gl.delete_shader(sh);
        }
        Ok(prog)
    }
}

pub fn bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_ne_bytes()).collect()
}

/// Cor do egui (sRGB, pré-multiplicada) → rgb 0–1 sem a opacidade, e a opacidade à parte.
pub fn rgba(c: Color32) -> [f32; 4] {
    let a = c.a() as f32 / 255.0;
    if a <= 0.0 {
        return [0.0; 4];
    }
    [c.r() as f32 / 255.0 / a, c.g() as f32 / 255.0 / a, c.b() as f32 / 255.0 / a, a]
}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            let neb = compile(gl, v, NEB_VS, NEB_FS, &["a_pos"])?;
            let glow = compile(gl, v, GLOW_VS, GLOW_FS, &["a_corner", "a_center", "a_rad", "a_col", "a_spike"])?;
            let vao = gl.create_vertex_array()?;
            let tri = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 3.0, -1.0, -1.0, 3.0]), glow::STATIC_DRAW);
            let quads = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { neb, glow, vao, tri, quads })
        }
    }

    unsafe fn frame(&self, gl: &glow::Context, prog: glow::Program, rect: Rect) {
        unsafe {
            gl.use_program(Some(prog));
            gl.uniform_2_f32(gl.get_uniform_location(prog, "u_origin").as_ref(), rect.min.x, rect.min.y);
            gl.uniform_2_f32(gl.get_uniform_location(prog, "u_size").as_ref(), rect.width().max(1.0), rect.height().max(1.0));
            gl.bind_vertex_array(Some(self.vao));
        }
    }

    unsafe fn done(&self, gl: &glow::Context, attrs: u32) {
        unsafe {
            for k in 0..attrs {
                gl.disable_vertex_attrib_array(k);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }

    unsafe fn draw_nebulae(&mut self, gl: &glow::Context, _info: &egui::PaintCallbackInfo, rect: Rect, list: &[Nebula], t: f32, drift: egui::Vec2) {
        if list.is_empty() {
            return;
        }
        unsafe {
            self.frame(gl, self.neb, rect);
            let p = self.neb;
            let mut c = [0.0f32; MAX_NEBULAE * 4];
            let mut k = [0.0f32; MAX_NEBULAE * 4];
            for (i, n) in list.iter().enumerate() {
                c[i * 4..i * 4 + 4].copy_from_slice(&[n.center.x, n.center.y, n.radius.max(1.0), n.intensity]);
                let [r, g, b, _] = rgba(n.color.to_opaque());
                k[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, n.seed]);
            }
            gl.uniform_1_f32(gl.get_uniform_location(p, "u_t").as_ref(), t);
            gl.uniform_2_f32(gl.get_uniform_location(p, "u_drift").as_ref(), drift.x, drift.y);
            gl.uniform_1_f32(gl.get_uniform_location(p, "u_n").as_ref(), list.len() as f32);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p, "u_c[0]").as_ref(), &c);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p, "u_k[0]").as_ref(), &k);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.tri));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            self.done(gl, 1);
        }
    }

    unsafe fn draw_glows(&mut self, gl: &glow::Context, _info: &egui::PaintCallbackInfo, rect: Rect, list: &[Glow]) {
        if list.is_empty() {
            return;
        }
        // 6 vértices por estrela; cada um: canto(2) centro(2) raio(1) cor(4) raio-em-cruz(1).
        const STRIDE: usize = 10;
        let mut v: Vec<f32> = Vec::with_capacity(list.len() * 6 * STRIDE);
        for g in list {
            let col = rgba(g.color);
            for (cx, cy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                v.extend_from_slice(&[cx, cy, g.center.x, g.center.y, g.radius, col[0], col[1], col[2], col[3], g.spikes]);
            }
        }
        unsafe {
            self.frame(gl, self.glow, rect);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quads));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&v), glow::STREAM_DRAW);
            let s = (STRIDE * 4) as i32;
            for (k, (n, off)) in [(2, 0), (2, 2), (1, 4), (4, 5), (1, 9)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(k as u32);
                gl.vertex_attrib_pointer_f32(k as u32, n, glow::FLOAT, false, s, off * 4);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, (list.len() * 6) as i32);
            self.done(gl, 5);
        }
    }
}
