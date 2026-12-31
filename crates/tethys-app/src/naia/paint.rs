//! A Náia na placa de vídeo: duas tintas de luz e sombra, contorno, e o rosto desenhado no shader.
//!
//! Ela é pintada numa tela à parte com profundidade e bordas suavizadas, que entra no quadro como imagem.
//! Quadro com a mesma pose reaproveita a imagem.

use super::glb::{Kind, Mat, Model, STRIDE};
use crate::gpu::{compile, Canvas};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::Rect;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const MAX_BONES: usize = 20;
const SAMPLES: i32 = 4;
/// Sem ninguém ver por este tempo (s), a placa solta tudo.
const IDLE: f32 = 20.0;

static BROKEN: AtomicBool = AtomicBool::new(false);
static STUDIO: Mutex<Option<Studio>> = Mutex::new(None);

/// A placa aceita desenhar.
pub fn ready() -> bool {
    !BROKEN.load(Ordering::Relaxed)
}

/// O rosto num instante.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// 0 = olhos fechados, 1 = abertos.
    pub open: f32,
    /// Olhos fechados para cima, de quem sorri.
    pub glad: f32,
    /// Para onde olha, de -1 a 1 (x para a direita da tela, y para cima).
    pub gaze: [f32; 2],
    /// Quanto as sobrancelhas sobem, e quanto as pontas de dentro sobem sozinhas (preocupação).
    pub brow: f32,
    pub worry: f32,
    pub smile: f32,
    pub mouth: f32,
}

/// Um quadro dela.
#[derive(Clone, PartialEq)]
pub struct Shot {
    pub bones: Vec<Mat>,
    pub look: Look,
    /// Para onde o rosto está virado.
    pub front: [f32; 3],
    /// Câmera: para onde olha, a distância e a altura do quadro (m).
    pub center: [f32; 3],
    pub far: f32,
    pub tall: f32,
}

pub fn shape(rect: Rect, model: Arc<Model>, shot: Shot, alpha: f32) -> egui::Shape {
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        if !ready() {
            return;
        }
        let gl = painter.gl();
        let Ok(mut slot) = STUDIO.lock() else { return };
        let done = unsafe {
            if slot.is_none() {
                match Studio::new(gl, &model) {
                    Ok(s) => *slot = Some(s),
                    Err(e) => return give_up(&e),
                }
            }
            slot.as_mut().map_or(Ok(()), |s| s.show(gl, &info, painter.intermediate_fbo(), rect, &shot, alpha))
        };
        if let Err(e) = done {
            give_up(&e);
        }
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

fn give_up(e: &str) {
    crate::gpu::log_err(&format!("Náia: {e}"));
    BROKEN.store(true, Ordering::Relaxed);
}

pub fn gc(gl: &glow::Context) {
    let Ok(mut slot) = STUDIO.lock() else { return };
    if slot.as_ref().is_some_and(|s| s.used.elapsed().as_secs_f32() > IDLE) {
        if let Some(s) = slot.take() {
            unsafe { s.free(gl) };
        }
    }
}

/// A tela com várias amostras por ponto, e a imagem pronta.
struct Stage {
    fbo: glow::Framebuffer,
    color: glow::Renderbuffer,
    depth: glow::Renderbuffer,
    out: Canvas,
    holds: Option<Shot>,
}

struct Studio {
    body: glow::Program,
    copy: glow::Program,
    vao: glow::VertexArray,
    blank: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    parts: Vec<(Kind, std::ops::Range<u32>)>,
    stage: Option<Stage>,
    used: web_time::Instant,
}

const BODY_VS: &str = "
ATTR vec3 a_pos;
ATTR vec3 a_normal;
ATTR vec4 a_col;
ATTR vec2 a_uv;
ATTR vec4 a_joint;
ATTR vec4 a_weight;
VARY vec3 v_p;
VARY vec3 v_n;
VARY vec4 v_col;
VARY vec2 v_uv;
uniform vec4 u_bones[60];
uniform vec3 u_center;
uniform vec4 u_lens;
uniform float u_ink;
void bone(float j, float w, inout vec3 p, inout vec3 n) {
    int i = int(j + 0.5) * 3;
    vec4 q = vec4(a_pos, 1.0);
    p += w * vec3(dot(u_bones[i], q), dot(u_bones[i + 1], q), dot(u_bones[i + 2], q));
    n += w * vec3(dot(u_bones[i].xyz, a_normal), dot(u_bones[i + 1].xyz, a_normal), dot(u_bones[i + 2].xyz, a_normal));
}
void main() {
    vec3 p = vec3(0.0); vec3 n = vec3(0.0);
    bone(a_joint.x, a_weight.x, p, n);
    bone(a_joint.y, a_weight.y, p, n);
    bone(a_joint.z, a_weight.z, p, n);
    bone(a_joint.w, a_weight.w, p, n);
    float sum = max(a_weight.x + a_weight.y + a_weight.z + a_weight.w, 0.001);
    p /= sum;
    n = normalize(n);
    v_col = a_col; v_uv = a_uv; v_n = n;
    vec3 q = p + n * u_ink - u_center;
    v_p = p - u_center;
    // u_lens: distância, 2 / largura, 2 / altura (na distância do centro), alcance da profundidade.
    float w = u_lens.x - q.z;
    gl_Position = vec4(q.x * u_lens.y * u_lens.x, q.y * u_lens.z * u_lens.x, -q.z / u_lens.w * w, w);
}
";

const BODY_FS: &str = "
VARY vec3 v_p;
VARY vec3 v_n;
VARY vec4 v_col;
VARY vec2 v_uv;
uniform float u_kind;
uniform float u_ink;
uniform float u_far;
uniform vec3 u_fwd;
uniform vec4 u_eye;
uniform vec4 u_face;

float line(float d, float w, float aa) { return 1.0 - smoothstep(w - aa, w + aa, abs(d)); }
float below(float d, float aa) { return 1.0 - smoothstep(-aa, aa, d); }

// O rosto, em centímetros a partir do queixo: x para a esquerda dela, y para cima.
vec3 face(vec3 c, vec3 skin_dark) {
    vec2 p = vec2(v_uv.x * 10.0, v_uv.y * 21.5);
    float aa = clamp(fwidth(p.y) * 0.8, 0.004, 0.3);
    float open = u_eye.x, glad = u_eye.y;
    vec3 lash = vec3(0.20, 0.105, 0.09);
    // Bochecha.
    vec2 b = (vec2(abs(p.x), p.y) - vec2(4.70, 6.05)) / vec2(1.60, 0.85);
    c = mix(c, vec3(0.95, 0.60, 0.53), 0.42 * smoothstep(1.0, 0.0, length(b)));

    float s = p.x < 0.0 ? -1.0 : 1.0;
    vec2 q = vec2(p.x * s - 3.46, p.y - 8.80);
    float e = q.x / 1.90;
    float a = abs(e);
    float lean = 0.20 * e;
    float shut = mix(-0.62, 0.55, glad) * (1.0 - e * e) - 0.30 * (1.0 - glad) + lean;
    float up = mix(shut, 1.30 * (1.0 - pow(a, 3.2)) + lean + 0.10, open);
    float low = mix(shut, -1.38 * (1.0 - pow(a, 3.6)) + lean * 0.6, open);
    float wide = below(a - 1.0, aa / 1.90);
    float eye = below(q.y - up, aa) * below(low - q.y, aa) * wide * smoothstep(0.02, 0.10, open);
    // O branco, com a sombra da pálpebra.
    vec3 w = mix(vec3(0.985, 0.975, 0.97), vec3(0.72, 0.70, 0.78), 1.0 - smoothstep(0.10, 0.75, up - q.y));
    // A íris: escura em cima, clara embaixo, com aro e pupila.
    vec2 g = vec2(u_eye.z * 0.42 * s, u_eye.w * 0.30);
    vec2 i = (q - g - vec2(-0.10, 0.10)) / vec2(1.16, 1.50);
    float d = length(i);
    float ia = aa / 1.1;
    vec3 iris = mix(vec3(0.05, 0.27, 0.27), vec3(0.45, 0.86, 0.72), smoothstep(0.55, -0.95, i.y));
    iris = mix(iris, vec3(0.75, 0.97, 0.82), 0.55 * smoothstep(0.55, 0.0, length((i - vec2(0.0, -0.62)) / vec2(0.75, 0.42))));
    iris = mix(iris, vec3(0.03, 0.15, 0.17), smoothstep(0.80 - ia, 0.90 + ia, d));
    iris = mix(iris, vec3(0.02, 0.10, 0.12), below(length(i / vec2(0.40, 0.44)) - 1.0, ia * 2.4));
    iris = mix(iris, vec3(0.03, 0.13, 0.15), 0.62 * (1.0 - smoothstep(0.05, 0.75, up - q.y)));
    w = mix(w, iris, below(d - 1.0, ia));
    // A luz vem do mesmo lado nos dois olhos.
    vec2 h = vec2((q.x - g.x) * s, q.y - g.y);
    w = mix(w, vec3(1.0), below(length((h - vec2(-0.42, 0.52)) / vec2(0.32, 0.38)) - 1.0, aa * 3.0));
    w = mix(w, vec3(0.92, 1.0, 0.97), 0.85 * below(length((h - vec2(0.42, -0.62)) / vec2(0.17, 0.15)) - 1.0, aa * 6.0));
    c = mix(c, w, eye);
    // Os cílios: grossos fora, com a ponta para cima; embaixo, só o canto.
    float thick = mix(0.16, 0.50, smoothstep(-1.0, 0.70, e)) * mix(0.72, 1.0, open);
    float ln = below(abs(q.y - up - thick * 0.45) - thick * 0.55, aa) * below(a - 1.04, aa);
    // A ponta: um triângulo que continua o traço, para fora e para cima.
    float tip = (q.x - 1.45) / 0.95;
    float mid = mix(shut, 0.52, open) + tip * mix(0.05, 0.52, open);
    float wing = below(abs(q.y - mid) - 0.30 * (1.0 - tip), aa) * step(1.45, q.x) * step(tip, 1.0);
    c = mix(c, lash, max(ln, wing * 0.98));
    float under = line(q.y - low + 0.03, 0.055, aa) * smoothstep(-0.25, 0.75, e) * below(a - 1.0, aa) * open;
    c = mix(c, lash, 0.80 * under);
    float fold = line(q.y - (1.30 * (1.0 - pow(a, 2.4)) + lean + 1.00), 0.045, aa) * smoothstep(0.98, 0.55, a) * smoothstep(0.35, 0.9, open);
    c = mix(c, skin_dark * 0.82, 0.75 * fold);
    // Sobrancelha.
    float bx = (p.x * s - 3.55) / 1.75;
    float by = 11.95 + u_face.x * 0.55 + 0.42 * (1.0 - bx * bx) - 0.10 * bx + u_face.w * (0.35 - 0.55 * (bx + 1.0) * 0.5);
    c = mix(c, vec3(0.50, 0.22, 0.13), 0.92 * below(abs(p.y - by) - 0.19 * (1.0 - 0.55 * bx), aa) * below(abs(bx) - 1.0, aa));
    // Nariz: só a sombra embaixo da ponta.
    c = mix(c, skin_dark * 0.90, 0.8 * below(length((p - vec2(0.05, 5.75)) / vec2(0.24, 0.075)) - 1.0, aa * 6.0));
    // Boca.
    float half_w = mix(1.02, 0.78, u_face.z);
    float m = p.x / half_w;
    float base = 3.30 + u_face.y * 0.34 * (m * m - 0.45);
    float gap = u_face.z * 0.95 * sqrt(max(1.0 - m * m, 0.0));
    float in_m = below(p.y - base - 0.02, aa) * below(base - gap - p.y, aa) * below(abs(m) - 1.0, aa);
    vec3 inside = mix(vec3(0.42, 0.12, 0.13), vec3(0.88, 0.44, 0.42), below(length((p - vec2(0.0, base - gap)) / vec2(0.55, 0.38)) - 1.0, aa * 3.0));
    c = mix(c, inside, in_m * step(0.02, u_face.z));
    c = mix(c, vec3(0.45, 0.16, 0.14), line(p.y - base, 0.065 * (1.15 - m * m * 0.7), aa) * below(abs(m) - 1.0, aa));
    c = mix(c, vec3(0.92, 0.62, 0.55), 0.55 * line(p.y - base + gap + 0.52, 0.05, aa) * below(abs(p.x) - 0.28, aa * 2.0));
    return c;
}

void main() {
    vec3 c = v_col.rgb;
    if (u_ink > 0.0) {
        // O contorno é a própria cor, mais escura.
        o_color = vec4(c * c * vec3(0.34, 0.26, 0.30), 1.0);
        return;
    }
    vec3 n = normalize(v_n);
    vec3 v = normalize(vec3(0.0, 0.0, u_far) - v_p);
    if (dot(n, v) < 0.0) n = reflect(n, v);
    vec3 l = normalize(vec3(-0.46, 0.56, 0.70));
    float ao = v_col.a;
    float k = dot(n, l);
    float rim = smoothstep(0.62, 0.78, 1.0 - max(dot(n, v), 0.0)) * smoothstep(-0.1, 0.5, n.y * 0.5 + n.x * 0.6 + 0.2);
    vec3 dark;
    if (u_kind < 1.5) {
        // Pele: a sombra é rosada, e no rosto a luz ignora o relevo pequeno.
        if (u_kind < 0.5) k = dot(normalize(mix(n, u_fwd, 0.45)), l);
        dark = c * vec3(0.86, 0.66, 0.66);
        float lit = smoothstep(0.10, 0.20, k) * smoothstep(0.30, 0.55, ao);
        c = mix(dark, c, lit);
        c = mix(c, c * vec3(0.90, 0.74, 0.74), 1.0 - smoothstep(0.0, 0.35, ao));
        if (u_kind < 0.5) c = face(c, dark);
        c += 0.10 * rim;
    } else if (u_kind < 2.5) {
        dark = c * vec3(0.63, 0.47, 0.52);
        float lit = smoothstep(0.12, 0.22, k * mix(0.55, 1.0, ao));
        c = mix(dark, c, lit);
        c = mix(c, dark * 0.78, 1.0 - smoothstep(0.05, 0.42, ao));
        // O brilho corre na altura em que a luz bate, e quebra em cada mecha.
        float band = dot(n, normalize(v + vec3(-0.25, 0.95, 0.0)));
        c = mix(c, vec3(1.0, 0.80, 0.56), 0.62 * smoothstep(0.978, 0.988, band) * lit);
        c += vec3(0.16, 0.11, 0.09) * rim;
    } else if (u_kind < 3.5) {
        dark = c * vec3(0.56, 0.62, 0.74);
        float lit = smoothstep(0.08, 0.20, k * mix(0.6, 1.0, ao));
        vec3 light = c * mix(1.0, 1.16, smoothstep(0.55, 0.95, k));
        c = mix(dark, light, lit);
        c *= mix(0.62, 1.0, smoothstep(0.0, 0.7, ao));
        c += (0.05 + 0.14 * c) * rim;
    } else {
        vec3 r = reflect(-v, n);
        float y = r.y * 0.75 - r.x * 0.35;
        dark = c * vec3(0.46, 0.36, 0.34);
        c = mix(dark, c, smoothstep(-0.30, -0.12, y));
        c = mix(c, vec3(1.0, 0.95, 0.80), 0.85 * smoothstep(0.62, 0.72, y));
        c *= mix(0.75, 1.0, ao);
    }
    o_color = vec4(min(c, 1.0), 1.0);
}
";

const COPY_VS: &str = "
VARY vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

const COPY_FS: &str = "
VARY vec2 v_uv;
uniform sampler2D u_tex;
uniform float u_alpha;
void main() { o_color = texture(u_tex, v_uv) * u_alpha; }
";

impl Studio {
    unsafe fn new(gl: &glow::Context, model: &Model) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            if model.bones.len() > MAX_BONES {
                return Err(format!("{} ossos, e cabem {MAX_BONES}", model.bones.len()));
            }
            let body = compile(gl, v, BODY_VS, BODY_FS, &["a_pos", "a_normal", "a_col", "a_uv", "a_joint", "a_weight"])?;
            let copy = compile(gl, v, COPY_VS, COPY_FS, &[])?;
            let (vao, blank) = (gl.create_vertex_array()?, gl.create_vertex_array()?);
            let (vertices, indices) = (gl.create_buffer()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &model.vertices, glow::STATIC_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
            let list: Vec<u8> = model.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &list, glow::STATIC_DRAW);
            let fields = [(3, glow::FLOAT, false, 0), (3, glow::BYTE, true, 12), (4, glow::UNSIGNED_BYTE, true, 16), (2, glow::FLOAT, false, 20), (4, glow::UNSIGNED_BYTE, false, 28), (4, glow::UNSIGNED_BYTE, true, 32)];
            for (i, (n, kind, unit, at)) in fields.into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, kind, unit, STRIDE as i32, at);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            Ok(Self { body, copy, vao, blank, vertices, indices, parts: model.parts.clone(), stage: None, used: web_time::Instant::now() })
        }
    }

    unsafe fn free(mut self, gl: &glow::Context) {
        unsafe {
            if let Some(s) = self.stage.take() {
                s.free(gl);
            }
            gl.delete_program(self.body);
            gl.delete_program(self.copy);
            gl.delete_vertex_array(self.vao);
            gl.delete_vertex_array(self.blank);
            gl.delete_buffer(self.vertices);
            gl.delete_buffer(self.indices);
        }
    }

    unsafe fn show(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, frame: Option<glow::Framebuffer>, rect: Rect, shot: &Shot, alpha: f32) -> Result<(), String> {
        let full = rect.size() * info.pixels_per_point;
        let size = [full.x.round().max(1.0) as i32, full.y.round().max(1.0) as i32];
        self.used = web_time::Instant::now();
        unsafe {
            if self.stage.as_ref().is_none_or(|s| s.out.size != size) {
                if let Some(s) = self.stage.take() {
                    s.free(gl);
                }
                let s = Stage::new(gl, size);
                gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
                self.stage = Some(s?);
            }
            let Some(mut stage) = self.stage.take() else { return Ok(()) };
            if stage.holds.as_ref() != Some(shot) {
                self.body(gl, &stage, shot);
                stage.holds = Some(shot.clone());
            }
            let stage = self.stage.insert(stage);
            gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
            let v = info.viewport_in_pixels();
            gl.viewport(v.left_px, v.from_bottom_px, v.width_px, v.height_px);
            let c = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(c.left_px, c.from_bottom_px, c.width_px, c.height_px);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
            gl.use_program(Some(self.copy));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(stage.out.tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.copy, "u_tex").as_ref(), 0);
            gl.uniform_1_f32(gl.get_uniform_location(self.copy, "u_alpha").as_ref(), alpha.clamp(0.0, 1.0));
            gl.bind_vertex_array(Some(self.blank));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
        }
        Ok(())
    }

    unsafe fn body(&self, gl: &glow::Context, stage: &Stage, shot: &Shot) {
        let p = self.body;
        let [w, h] = stage.out.size;
        unsafe {
            let at = |n: &str| gl.get_uniform_location(p, n);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(stage.fbo));
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.viewport(0, 0, w, h);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(p));
            gl.bind_vertex_array(Some(self.vao));
            let bones: Vec<f32> = shot.bones.iter().flatten().flatten().copied().collect();
            gl.uniform_4_f32_slice(at("u_bones[0]").as_ref(), &bones);
            let wide = shot.tall * w as f32 / h as f32;
            gl.uniform_3_f32(at("u_center").as_ref(), shot.center[0], shot.center[1], shot.center[2]);
            gl.uniform_4_f32(at("u_lens").as_ref(), shot.far, 2.0 / wide, 2.0 / shot.tall, 1.0);
            gl.uniform_1_f32(at("u_far").as_ref(), shot.far);
            let l = &shot.look;
            gl.uniform_4_f32(at("u_eye").as_ref(), l.open, l.glad, l.gaze[0], l.gaze[1]);
            gl.uniform_4_f32(at("u_face").as_ref(), l.brow, l.smile, l.mouth, l.worry);
            gl.uniform_3_f32(at("u_fwd").as_ref(), shot.front[0], shot.front[1], shot.front[2]);
            // O contorno: a malha inchada, só pelas costas.
            let ink = shot.tall / h as f32 * (h as f32 / 620.0).clamp(0.9, 2.2);
            gl.enable(glow::CULL_FACE);
            gl.front_face(glow::CCW);
            for (pass, width) in [(glow::BACK, 0.0), (glow::FRONT, ink)] {
                gl.cull_face(pass);
                gl.uniform_1_f32(at("u_ink").as_ref(), width);
                for (kind, run) in &self.parts {
                    gl.uniform_1_f32(at("u_kind").as_ref(), *kind as i32 as f32);
                    gl.draw_elements(glow::TRIANGLES, (run.end - run.start) as i32, glow::UNSIGNED_INT, run.start as i32 * 4);
                }
            }
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(None);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(stage.fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(stage.out.fbo));
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
        }
    }
}

impl Stage {
    unsafe fn new(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        unsafe {
            let out = Canvas::new(gl, size)?;
            let many = SAMPLES.min(gl.get_parameter_i32(glow::MAX_SAMPLES));
            let (color, depth) = (gl.create_renderbuffer()?, gl.create_renderbuffer()?);
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            for (rb, format, at) in [(color, glow::RGBA8, glow::COLOR_ATTACHMENT0), (depth, glow::DEPTH_COMPONENT24, glow::DEPTH_ATTACHMENT)] {
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, many, format, size[0], size[1]);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, at, glow::RENDERBUFFER, Some(rb));
            }
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            let s = Self { fbo, color, depth, out, holds: None };
            if status != glow::FRAMEBUFFER_COMPLETE {
                s.free(gl);
                return Err(format!("tela à parte incompleta ({status:#x})"));
            }
            Ok(s)
        }
    }

    unsafe fn free(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.fbo);
            gl.delete_renderbuffer(self.color);
            gl.delete_renderbuffer(self.depth);
            self.out.free(gl);
        }
    }
}
