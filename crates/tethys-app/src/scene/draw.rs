//! A cena na placa de vídeo, em dois passos: as malhas do instante vão para uma tela à parte, e essa tela
//! entra no quadro com a opacidade, a íris e o véu. Sem a tela à parte, uma cena a meio
//! caminho de aparecer mostraria as camadas de trás através das da frente.

use super::cast::Role;
use super::load::{self, Fine, Loaded, Sheet};
use super::Shot;
use crate::gpu::{bytes, clamp, compile, log_err, rgba, Canvas};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::Rect;
use std::collections::hash_map::{Entry, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tethys_scene::{Blend, Mesh, Pose, Vertex};
use web_time::Instant;

static BROKEN: AtomicBool = AtomicBool::new(false);
static STUDIO: Mutex<Option<Studio>> = Mutex::new(None);

/// A tela à parte não passa disto (lado maior, lado menor): numa janela 4K a cena é reduzida aqui e
/// ampliada na hora de entrar.
const CANVAS_MAX: [f32; 2] = [2560.0, 1440.0];
/// Quanto da folha de imagem sobe por quadro (bytes): tudo de uma vez engasgaria a transição.
#[cfg(not(target_arch = "wasm32"))]
const PART: u32 = 8 << 20;
/// Cenas na placa ao mesmo tempo, e quanto uma fica sem uso (s).
const KEEP: usize = 3;
const IDLE: f32 = 45.0;
/// Uma folha original ocupa 100 MB na placa. Fora as que estão juntas na tela, só fica a última: a outra
/// sai depois deste tempo (s), que cobre a troca entre duas telas.
const FINE_SPARE: f32 = 6.0;
/// Quanto a folha original leva para entrar no lugar da reduzida (s).
pub const SWAP: f32 = 0.24;
/// Quanto uma tela à parte fica sem uso (s).
const SPARE: f32 = 5.0;

pub fn ready() -> bool {
    crate::gpu::ready() && !BROKEN.load(Ordering::Relaxed)
}

/// Em que tela à parte a cena é montada. Cada uma guarda o tamanho dela: com uma só, quem mostra várias
/// cenas no mesmo quadro a refaria a cada uma.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    /// A cena que acompanha a pessoa pelas telas do app.
    Live,
    /// Uma de várias lado a lado.
    Side(u8),
    /// Uma miniatura: só é montada de novo quando o enquadramento ou o instante muda.
    Still(u8),
    /// O que vira arquivo.
    File(u8),
}

/// O que desenhar neste quadro.
#[derive(Clone)]
pub struct Take {
    pub screen: Screen,
    pub role: &'static Role,
    pub loaded: Arc<Loaded>,
    pub rect: Rect,
    pub shot: Shot,
    /// Instante do laço (s).
    pub t: f32,
    pub alpha: f32,
}

pub fn shape(take: Take) -> egui::Shape {
    let rect = take.rect;
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        if BROKEN.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = unsafe { render(painter.gl(), &info, painter.intermediate_fbo(), &take) } {
            give_up(&e);
        }
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

/// Desenha a cena em `frame` (`None` = a tela).
pub unsafe fn render(gl: &glow::Context, info: &egui::PaintCallbackInfo, frame: Option<glow::Framebuffer>, take: &Take) -> Result<(), String> {
    let Ok(mut slot) = STUDIO.lock() else { return Ok(()) };
    let s = match slot.as_mut() {
        Some(s) => s,
        None => slot.insert(unsafe { Studio::new(gl) }?),
    };
    unsafe { s.show(gl, info, frame, take) }
}

fn give_up(e: &str) {
    log_err(&format!("cena: {e}"));
    BROKEN.store(true, Ordering::Relaxed);
}

/// Solta da placa (e da memória) as cenas que ninguém vê há um tempo.
pub fn gc(gl: &glow::Context) {
    let Ok(mut slot) = STUDIO.lock() else { return };
    let Some(s) = slot.as_mut() else { return };
    let mut by_age: Vec<(u32, f32)> = s.sheets.iter().map(|(id, x)| (*id, x.used.elapsed().as_secs_f32())).collect();
    by_age.sort_by(|a, b| a.1.total_cmp(&b.1));
    let last_fine = by_age.iter().find(|(id, _)| s.sheets[id].heavy()).map(|x| x.1);
    for (i, (id, age)) in by_age.into_iter().enumerate() {
        let spare = s.sheets[&id].heavy() && last_fine.is_some_and(|t| age - t > FINE_SPARE);
        if age > IDLE || (i >= KEEP && age > 1.0) || spare {
            if let Some(x) = s.sheets.remove(&id) {
                unsafe { x.free(gl) };
            }
            load::forget(id);
        }
    }
    let none = s.sheets.is_empty();
    let old: Vec<Screen> = s.stands.iter().filter(|(_, c)| none || c.used.elapsed().as_secs_f32() > SPARE).map(|(k, _)| *k).collect();
    for k in old {
        if let Some(c) = s.stands.remove(&k) {
            unsafe { c.canvas.free(gl) };
        }
    }
}

/// Uma folha de imagem na placa.
struct OnGpu {
    tex: glow::Texture,
    used: Instant,
    /// Linhas já enviadas; `None` = completa.
    rows: Option<u32>,
    fine: Swap,
}

/// A folha original no lugar da reduzida.
enum Swap {
    No,
    /// Subindo: a textura nova e as linhas já enviadas.
    Rising(glow::Texture, u32),
    /// A nova já é a `tex`; a antiga some por cima dela desde este instante.
    Mixing(glow::Texture, Instant),
    Done,
}

impl OnGpu {
    fn heavy(&self) -> bool {
        !matches!(self.fine, Swap::No)
    }

    unsafe fn free(self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.tex);
            if let Swap::Rising(t, _) | Swap::Mixing(t, _) = self.fine {
                gl.delete_texture(t);
            }
        }
    }
}

/// O que as malhas leem: a folha e, durante a troca, a antiga com o quanto da nova já se vê.
#[derive(Clone, Copy)]
struct Paper {
    tex: glow::Texture,
    was: Option<glow::Texture>,
    k: f32,
    /// Para saber que uma miniatura parada precisa ser refeita.
    mark: f32,
}

/// Uma tela à parte e o que está nela.
struct Stand {
    canvas: Canvas,
    used: Instant,
    /// O enquadramento e o instante desenhados, para as que ficam paradas.
    holds: Option<[f32; 8]>,
}

struct Studio {
    actors: glow::Program,
    lens: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    tri: glow::Buffer,
    stands: HashMap<Screen, Stand>,
    sheets: HashMap<u32, OnGpu>,
    pose: Pose,
    mesh: Mesh,
}

const ACTORS_VS: &str = "
ATTR vec2 a_pos;
ATTR vec2 a_uv;
ATTR vec4 a_col;
VARY vec2 v_uv;
VARY vec4 v_col;
uniform vec4 u_place;
void main() {
    v_uv = a_uv;
    v_col = a_col;
    gl_Position = vec4(a_pos * u_place.xy + u_place.zw, 0.0, 1.0);
}
";

const ACTORS_FS: &str = "
VARY vec2 v_uv;
VARY vec4 v_col;
uniform sampler2D u_tex;
uniform sampler2D u_was;
uniform float u_k;
void main() {
    vec4 c = texture(u_tex, v_uv);
    if (u_k < 1.0) c = mix(texture(u_was, v_uv), c, u_k);
    o_color = c * v_col;
}
";

const LENS_VS: &str = "
ATTR vec2 a_pos;
VARY vec2 v_uv;
void main() { v_uv = a_pos * 0.5 + 0.5; gl_Position = vec4(a_pos, 0.0, 1.0); }
";

const LENS_FS: &str = "
VARY vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_area;
uniform vec3 u_iris;
uniform vec3 u_night;
uniform vec4 u_veil;
uniform vec2 u_floor;
uniform float u_soft;
uniform float u_alpha;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
void main() {
    vec2 at = vec2(v_uv.x, 1.0 - v_uv.y);
    vec4 c = texture(u_tex, v_uv);
    // O véu: noite inteira, da esquerda (atrás do texto), do pé (atrás do conteúdo) e, com a página rolada,
    // de um piso para baixo.
    float left = u_veil.y * (1.0 - smoothstep(0.02, 0.60, at.x));
    float from = u_veil.w;
    float foot = u_veil.z * (0.72 * smoothstep(from, from + 0.42, at.y) + 0.28 * smoothstep(from + 0.2, 1.0, at.y));
    float under = u_floor.x * smoothstep(u_floor.y - 12.0 / u_area.y, u_floor.y + 2.0 / u_area.y, at.y);
    float d = 1.0 - (1.0 - u_veil.x) * (1.0 - left) * (1.0 - foot) * (1.0 - under);
    c = vec4(c.rgb * (1.0 - d) + u_night * d, c.a + (1.0 - c.a) * d);
    // O degradê escuro em 8 bits faria faixas.
    c.rgb += (hash(at * u_area) - 0.5) / 255.0 * c.a;
    float r = distance(at * u_area, u_iris.xy);
    float mask = 1.0 - smoothstep(u_iris.z * u_soft, u_iris.z, r);
    o_color = max(c, 0.0) * mask * u_alpha;
}
";

impl Studio {
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let v = egui_glow::ShaderVersion::get(gl);
            if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                return Err(format!("GLSL antigo ({v:?})"));
            }
            let actors = compile(gl, v, ACTORS_VS, ACTORS_FS, &["a_pos", "a_uv", "a_col"])?;
            let lens = compile(gl, v, LENS_VS, LENS_FS, &["a_pos"])?;
            #[cfg(not(target_arch = "wasm32"))]
            super::fine::set_room(gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(0) as u32);
            let vao = gl.create_vertex_array()?;
            let (vertices, indices, tri) = (gl.create_buffer()?, gl.create_buffer()?, gl.create_buffer()?);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 3.0, -1.0, -1.0, 3.0]), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { actors, lens, vao, vertices, indices, tri, stands: HashMap::new(), sheets: HashMap::new(), pose: Pose::default(), mesh: Mesh::default() })
        }
    }

    /// A folha de `take` pronta para usar, ou `None` enquanto ela sobe.
    unsafe fn sheet(&mut self, gl: &glow::Context, take: &Take) -> Result<Option<Paper>, String> {
        let id = take.role.id;
        if let Entry::Vacant(slot) = self.sheets.entry(id) {
            let Some(size) = take.loaded.sheet.lock().ok().and_then(|s| s.as_ref().map(|s| s.size)) else { return Ok(None) };
            slot.insert(OnGpu { tex: unsafe { blank(gl, size) }?, used: Instant::now(), rows: Some(0), fine: Swap::No });
        }
        let Some(x) = self.sheets.get_mut(&id) else { return Ok(None) };
        x.used = Instant::now();
        let Some(done) = x.rows else {
            unsafe { swap(gl, x, take) };
            let (was, k) = match x.fine {
                Swap::Mixing(old, t0) => (Some(old), (t0.elapsed().as_secs_f32() / SWAP).min(1.0)),
                _ => (None, 1.0),
            };
            let mark = if matches!(x.fine, Swap::Mixing(..) | Swap::Done) { 1.0 + k } else { 0.0 };
            return Ok(Some(Paper { tex: x.tex, was, k, mark }));
        };
        let Ok(mut sheet) = take.loaded.sheet.lock() else { return Ok(None) };
        let Some(s) = sheet.as_ref() else { return Ok(None) };
        let next = unsafe { rise(gl, x.tex, id, s, done) };
        x.rows = next;
        if next.is_none() {
            *sheet = None;
            take.loaded.sent();
            return Ok(Some(Paper { tex: x.tex, was: None, k: 1.0, mark: 0.0 }));
        }
        Ok(None)
    }

    /// As malhas do instante na tela à parte.
    unsafe fn actors(&mut self, gl: &glow::Context, take: &Take, sheet: Paper, fbo: glow::Framebuffer, size: [i32; 2]) {
        unsafe {
            self.pose.seek(&take.loaded.scene, take.loaded.idle, take.t);
            self.pose.mesh(&take.loaded.scene, &mut self.mesh);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.disable(glow::SCISSOR_TEST);
            gl.viewport(0, 0, size[0], size[1]);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.use_program(Some(self.actors));
            gl.bind_vertex_array(Some(self.vao));
            if let Some(was) = sheet.was {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(was));
                gl.active_texture(glow::TEXTURE0);
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(sheet.tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.actors, "u_tex").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(self.actors, "u_was").as_ref(), sheet.was.is_some() as i32);
            gl.uniform_1_f32(gl.get_uniform_location(self.actors, "u_k").as_ref(), sheet.k);
            let [sx, sy, ox, oy] = place(take.role, &take.shot, take.rect);
            gl.uniform_4_f32(gl.get_uniform_location(self.actors, "u_place").as_ref(), sx, sy, ox, oy);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, raw(&self.mesh.vertices), glow::STREAM_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, raw(&self.mesh.indices), glow::STREAM_DRAW);
            let stride = size_of::<Vertex>() as i32;
            for (i, (n, at)) in [(2, 0), (2, 8), (4, 16)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, stride, at);
            }
            for (blend, run) in &self.mesh.runs {
                match blend {
                    Blend::Over => gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA),
                    Blend::Multiply => gl.blend_func(glow::DST_COLOR, glow::ONE_MINUS_SRC_ALPHA),
                    Blend::Screen => gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR),
                }
                gl.draw_elements(glow::TRIANGLES, (run.end - run.start) as i32, glow::UNSIGNED_INT, run.start as i32 * 4);
            }
            for i in 1..3 {
                gl.disable_vertex_attrib_array(i);
            }
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
        }
    }

    unsafe fn show(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, frame: Option<glow::Framebuffer>, take: &Take) -> Result<(), String> {
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            let Some(sheet) = self.sheet(gl, take)? else { return Ok(()) };
            if take.alpha <= 0.0 || !take.rect.is_positive() {
                return Ok(());
            }
            let full = take.rect.size() * info.pixels_per_point;
            let k = (CANVAS_MAX[0] / full.max_elem()).min(CANVAS_MAX[1] / full.min_elem()).min(1.0);
            let size = [(full.x * k).round().max(1.0) as i32, (full.y * k).round().max(1.0) as i32];
            if self.stands.get(&take.screen).is_none_or(|c| c.canvas.size != size) {
                if let Some(c) = self.stands.remove(&take.screen) {
                    c.canvas.free(gl);
                }
                let canvas = Canvas::new(gl, size);
                gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
                self.stands.insert(take.screen, Stand { canvas: canvas?, used: Instant::now(), holds: None });
            }
            let Some(stand) = self.stands.get_mut(&take.screen) else { return Ok(()) };
            stand.used = Instant::now();
            let face = take.shot.face - take.rect.min;
            let now = [take.role.id as f32, take.t, face.x, face.y, take.shot.tall, take.rect.width(), take.rect.height(), sheet.mark];
            let held = matches!(take.screen, Screen::Still(_)) && stand.holds == Some(now);
            stand.holds = Some(now);
            let (fbo, tex) = (stand.canvas.fbo, stand.canvas.tex);

            gl.bind_vertex_array(Some(self.vao));
            gl.enable(glow::BLEND);
            if !held {
                self.actors(gl, take, sheet, fbo, size);
            }

            // A tela à parte no quadro.
            gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
            let v = info.viewport_in_pixels();
            gl.viewport(v.left_px, v.from_bottom_px, v.width_px, v.height_px);
            let c = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(c.left_px, c.from_bottom_px, c.width_px, c.height_px);
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let p = self.lens;
            let at = |n: &str| gl.get_uniform_location(p, n);
            let (s, veil) = (&take.shot, &take.shot.veil);
            let iris = s.iris - take.rect.min;
            let [r, g, b, _] = rgba(crate::theme::BASE);
            gl.use_program(Some(p));
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            gl.uniform_2_f32(at("u_area").as_ref(), take.rect.width(), take.rect.height());
            gl.uniform_3_f32(at("u_iris").as_ref(), iris.x, iris.y, s.open.max(0.01));
            gl.uniform_3_f32(at("u_night").as_ref(), r, g, b);
            gl.uniform_4_f32(at("u_veil").as_ref(), veil.dim, veil.left, veil.foot, veil.from);
            gl.uniform_2_f32(at("u_floor").as_ref(), veil.under, veil.floor);
            // Onde a borda da íris começa a sumir.
            gl.uniform_1_f32(at("u_soft").as_ref(), 1.0 - s.feather.clamp(0.01, 1.0));
            gl.uniform_1_f32(at("u_alpha").as_ref(), take.alpha.min(1.0));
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

/// Mundo da cena → recorte da tela à parte: escala e deslocamento de cada eixo.
fn place(role: &Role, s: &Shot, rect: Rect) -> [f32; 4] {
    let k = s.tall / role.tall;
    let (w, h) = (rect.width(), rect.height());
    let f = s.face - rect.min;
    [2.0 * k / w, 2.0 * k / h, (f.x - role.face.0 * k) / w * 2.0 - 1.0, 1.0 - (f.y + role.face.1 * k) / h * 2.0]
}

fn raw<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: só `Vertex` (`repr(C)`, oito f32) e u32 passam por aqui: sem bytes de enchimento.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

/// Uma textura vazia para uma folha de `size`.
unsafe fn blank(gl: &glow::Context, size: [u32; 2]) -> Result<glow::Texture, String> {
    unsafe {
        let tex = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0] as i32, size[1] as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        clamp(gl);
        // Só duas reduções: além delas uma peça da folha encostaria na vizinha.
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 2);
        Ok(tex)
    }
}

/// Mais um pedaço da folha em `tex`: devolve as linhas já enviadas, ou `None` quando ela está pronta.
unsafe fn rise(gl: &glow::Context, tex: glow::Texture, id: u32, s: &Sheet, done: u32) -> Option<u32> {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        let next = send(gl, id, s, done);
        if next < s.size[1] {
            return Some(next);
        }
        gl.generate_mipmap(glow::TEXTURE_2D);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        None
    }
}

/// Sobe a folha original, se ela chegou, e a põe no lugar da reduzida. O recorte é em frações da folha,
/// então as malhas servem para as duas.
unsafe fn swap(gl: &glow::Context, x: &mut OnGpu, take: &Take) {
    if let Swap::Mixing(old, t0) = x.fine {
        if t0.elapsed().as_secs_f32() >= SWAP {
            unsafe { gl.delete_texture(old) };
            x.fine = Swap::Done;
        }
        return;
    }
    let Ok(mut fine) = take.loaded.fine.lock() else { return };
    let Fine::Ready(s) = &*fine else { return };
    let (tex, done) = match x.fine {
        Swap::Rising(tex, done) => (tex, done),
        Swap::No => match unsafe { blank(gl, s.size) } {
            Ok(tex) => (tex, 0),
            Err(_) => return,
        },
        _ => return,
    };
    x.fine = match unsafe { rise(gl, tex, take.role.id, s, done) } {
        Some(next) => Swap::Rising(tex, next),
        None => {
            let now = Instant::now();
            *fine = Fine::Shown(now);
            Swap::Mixing(std::mem::replace(&mut x.tex, tex), now)
        }
    };
}

/// Manda mais um pedaço da folha e devolve quantas linhas já foram.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn send(gl: &glow::Context, _: u32, s: &Sheet, done: u32) -> u32 {
    let line = s.size[0] as usize * 4;
    let rows = (PART / line as u32).max(1).min(s.size[1] - done);
    let part = &s.rgba[done as usize * line..(done + rows) as usize * line];
    unsafe {
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, done as i32, s.size[0] as i32, rows as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(part)));
    }
    done + rows
}

/// O navegador copia a imagem inteira dentro da placa.
#[cfg(target_arch = "wasm32")]
unsafe fn send(gl: &glow::Context, id: u32, s: &Sheet, _: u32) -> u32 {
    load::with_bitmap(id, |b| unsafe { gl.tex_sub_image_2d_with_image_bitmap(glow::TEXTURE_2D, 0, 0, 0, glow::RGBA, glow::UNSIGNED_BYTE, b) });
    s.size[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn o_rosto_cai_onde_a_tela_pede() {
        let role = super::super::cast::role(1304).unwrap();
        let rect = Rect::from_min_size(pos2(200.0, 50.0), vec2(1000.0, 800.0));
        let shot = Shot::full(rect, pos2(870.0, 274.0), 800.0);
        let [sx, sy, ox, oy] = place(role, &shot, rect);
        let to_screen = |x: f32, y: f32| pos2(rect.left() + (x * sx + ox + 1.0) / 2.0 * rect.width(), rect.top() + (1.0 - (y * sy + oy)) / 2.0 * rect.height());
        assert!(to_screen(role.face.0, role.face.1).distance(shot.face) < 0.01);
        // `tall` da tabela ocupa `tall` pontos, na mesma escala nos dois eixos.
        assert!((to_screen(role.face.0, role.face.1 - role.tall).y - shot.face.y - 800.0).abs() < 0.01);
        assert!((to_screen(role.face.0 + role.tall, role.face.1).x - shot.face.x - 800.0).abs() < 0.01);
    }
}
