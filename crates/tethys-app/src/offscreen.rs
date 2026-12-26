//! Tira uma foto do que o egui pinta, no tamanho que se quiser, sem passar pela janela.
//!
//! O que é parado entra uma vez, em duas camadas (atrás e na frente da cena viva); a cena entra a cada
//! foto, no instante pedido. É assim que um cartão de 1080 × 1920 sai inteiro de uma janela pequena, e que
//! um GIF de 130 quadros não monta o texto 130 vezes.
//!
//! O trabalho com a placa de vídeo só pode ser feito na hora em que o egui pinta: quem quer fotos deixa os
//! pedidos num [`Roll`] e pinta [`shape`] a cada quadro enquanto espera.

use crate::gpu::{bytes, compile, Canvas};
use crate::scene::{self, Take};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::epaint::{ClippedShape, Primitive, Vertex};
use egui::{Color32, Rect};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use web_time::{Duration, Instant};

static LAB: Mutex<Option<Lab>> = Mutex::new(None);
/// Quanto do quadro as fotos podem tomar: a tela continua respondendo enquanto um GIF é gravado.
const BUDGET: Duration = Duration::from_millis(12);
/// Fotos prontas à espera de quem as pediu.
const WAITING: usize = 2;
/// Quanto as telas à parte ficam sem uso (s).
const IDLE: f32 = 4.0;

/// O que é parado numa foto: formas pintadas com a origem em (0, 0).
#[derive(Default)]
pub struct Still {
    pub back: Vec<ClippedShape>,
    pub front: Vec<ClippedShape>,
}

/// Os pedidos de foto e as fotos.
pub struct Roll {
    /// Diz de que [`Still`] são as camadas que já estão na placa.
    id: u64,
    size: [i32; 2],
    still: Option<Still>,
    todo: VecDeque<Vec<Take>>,
    /// RGBA, de cima para baixo, na ordem dos pedidos.
    pub done: VecDeque<Vec<u8>>,
    pub error: Option<String>,
}

impl Roll {
    pub fn new(ctx: &egui::Context, size: [u32; 2], still: Still) -> Arc<Mutex<Roll>> {
        let count = egui::Id::unique("offscreen_roll");
        let id = ctx.data_mut(|d| {
            let n = d.get_temp_mut_or_default::<u64>(count);
            *n += 1;
            *n
        });
        Arc::new(Mutex::new(Roll { id, size: size.map(|v| v as i32), still: Some(still), todo: VecDeque::new(), done: VecDeque::new(), error: None }))
    }
    /// Pede uma foto com estas cenas.
    pub fn ask(&mut self, takes: Vec<Take>) {
        self.todo.push_back(takes);
    }
}

/// Junta o que `paint` pinta, em vez de mostrar.
pub fn record(ctx: &egui::Context, size: egui::Vec2, paint: impl FnOnce(&egui::Painter)) -> Vec<ClippedShape> {
    let layer = egui::LayerId::new(egui::Order::Background, egui::Id::unique("offscreen"));
    paint(&egui::Painter::new(ctx.clone(), layer, Rect::from_min_size(egui::Pos2::ZERO, size)));
    ctx.graphics_mut(|g| std::mem::take(g.entry(layer))).all_entries().cloned().collect()
}

/// Enquanto está na tela, atende os pedidos de `roll`. Não pinta nada em `rect`, que só precisa estar à
/// vista.
pub fn shape(ctx: &egui::Context, rect: Rect, roll: Arc<Mutex<Roll>>) -> egui::Shape {
    let ctx = ctx.clone();
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        let (Ok(mut roll), Ok(mut lab)) = (roll.lock(), LAB.lock()) else { return };
        let t0 = Instant::now();
        while roll.error.is_none() && roll.done.len() < WAITING && t0.elapsed() < BUDGET {
            let Some(takes) = roll.todo.pop_front() else { break };
            let shot = unsafe { Lab::get(&mut lab, painter.gl()).and_then(|l| l.shoot(&ctx, painter, &mut roll, &takes, info.pixels_per_point)) };
            match shot {
                Ok(px) => roll.done.push_back(px),
                Err(e) => {
                    eprintln!("[foto] {e}");
                    roll.error = Some("a placa de vídeo não conseguiu tirar a foto".into());
                }
            }
        }
        // O egui não sabe que o destino mudou.
        unsafe { painter.gl().bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo()) };
        ctx.request_repaint();
    });
    egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
}

/// Solta da placa o que ninguém usa há um tempo.
pub fn gc(frame: &eframe::Frame) {
    let (Some(gl), Ok(mut lab)) = (frame.gl(), LAB.lock()) else { return };
    if lab.as_ref().is_some_and(|l| l.used.elapsed().as_secs_f32() > IDLE) {
        if let Some(l) = lab.take() {
            unsafe { l.free(gl) };
        }
    }
}

struct Lab {
    paper: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    /// Atrás, na frente e a foto.
    sheets: Option<[Canvas; 3]>,
    /// De que [`Roll`] são as duas primeiras.
    roll: u64,
    used: Instant,
}

const VS: &str = "
ATTR vec2 a_pos;
ATTR vec2 a_uv;
ATTR vec4 a_col;
VARY vec2 v_uv;
VARY vec4 v_col;
uniform vec2 u_page;
void main() {
    v_uv = a_uv;
    v_col = a_col;
    gl_Position = vec4(2.0 * a_pos.x / u_page.x - 1.0, 1.0 - 2.0 * a_pos.y / u_page.y, 0.0, 1.0);
}
";

/// O mesmo que o egui faz: a cor já vem com a opacidade multiplicada.
const FS: &str = "
VARY vec2 v_uv;
VARY vec4 v_col;
uniform sampler2D u_tex;
void main() { o_color = texture(u_tex, v_uv) * v_col; }
";

impl Lab {
    unsafe fn get<'a>(slot: &'a mut Option<Lab>, gl: &glow::Context) -> Result<&'a mut Lab, String> {
        if slot.is_none() {
            unsafe {
                let v = egui_glow::ShaderVersion::get(gl);
                if matches!(v, egui_glow::ShaderVersion::Es100 | egui_glow::ShaderVersion::Gl120) {
                    return Err(format!("GLSL antigo ({v:?})"));
                }
                let paper = compile(gl, v, VS, FS, &["a_pos", "a_uv", "a_col"])?;
                *slot = Some(Lab { paper, vao: gl.create_vertex_array()?, vertices: gl.create_buffer()?, indices: gl.create_buffer()?, sheets: None, roll: 0, used: Instant::now() });
            }
        }
        slot.as_mut().ok_or_else(|| "sem laboratório".into())
    }

    unsafe fn free(self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.paper);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
            gl.delete_buffer(self.indices);
            for s in self.sheets.into_iter().flatten() {
                s.free(gl);
            }
        }
    }

    unsafe fn shoot(&mut self, ctx: &egui::Context, painter: &egui_glow::Painter, roll: &mut Roll, takes: &[Take], ppp: f32) -> Result<Vec<u8>, String> {
        let gl = painter.gl();
        let size = roll.size;
        self.used = Instant::now();
        unsafe {
            if self.sheets.as_ref().is_none_or(|s| s[0].size != size) {
                for s in self.sheets.take().into_iter().flatten() {
                    s.free(gl);
                }
                self.sheets = Some([Canvas::new(gl, size)?, Canvas::new(gl, size)?, Canvas::new(gl, size)?]);
                self.roll = 0;
            }
            let Some([back, front, photo]) = self.sheets.as_ref().map(|s| s.each_ref().map(|c| (c.fbo, c.tex))) else { return Err("sem tela à parte".into()) };
            if let Some(still) = roll.still.take() {
                for (fbo, shapes) in [(back.0, still.back), (front.0, still.front)] {
                    clear(gl, fbo, size, [0.0; 4]);
                    // Recortar em triângulos só aqui: o atlas de letras deste quadro já está na placa.
                    for c in ctx.tessellate(shapes, ppp) {
                        if let Primitive::Mesh(m) = &c.primitive {
                            let tex = painter.texture(m.texture_id).ok_or("uma imagem saiu da placa no meio do caminho")?;
                            scissor(gl, c.clip_rect, ppp, size);
                            self.mesh(gl, tex, &m.vertices, &m.indices, [size[0] as f32 / ppp, size[1] as f32 / ppp]);
                        }
                    }
                }
                self.roll = roll.id;
            }
            if self.roll != roll.id {
                return Err("as camadas do cartão saíram da placa".into());
            }

            clear(gl, photo.0, size, [0.0, 0.0, 0.0, 1.0]);
            self.sheet(gl, back.1, size);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32));
            for t in takes {
                let info = egui::PaintCallbackInfo { viewport: t.rect, clip_rect: t.rect.intersect(screen), pixels_per_point: 1.0, screen_size_px: size.map(|v| v as u32) };
                scene::render(gl, &info, Some(photo.0), t)?;
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(photo.0));
            gl.viewport(0, 0, size[0], size[1]);
            self.sheet(gl, front.1, size);

            let line = size[0] as usize * 4;
            let mut px = vec![0u8; line * size[1] as usize];
            gl.read_pixels(0, 0, size[0], size[1], glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            // A placa conta de baixo para cima.
            let h = size[1] as usize;
            for y in 0..h / 2 {
                let (a, b) = px.split_at_mut((h - 1 - y) * line);
                a[y * line..(y + 1) * line].swap_with_slice(&mut b[..line]);
            }
            Ok(px)
        }
    }

    /// Uma camada inteira por cima do que já está na foto.
    unsafe fn sheet(&self, gl: &glow::Context, tex: glow::Texture, size: [i32; 2]) {
        let [w, h] = size.map(|v| v as f32);
        let v = |x: f32, y: f32| Vertex { pos: egui::pos2(x * w, y * h), uv: egui::pos2(x, 1.0 - y), color: Color32::WHITE };
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            self.mesh(gl, tex, &[v(0.0, 0.0), v(1.0, 0.0), v(0.0, 1.0), v(1.0, 1.0)], &[0, 1, 2, 1, 2, 3], [w, h]);
        }
    }

    unsafe fn mesh(&self, gl: &glow::Context, tex: glow::Texture, vertices: &[Vertex], indices: &[u32], size: [f32; 2]) {
        let mut raw = Vec::with_capacity(vertices.len() * 20);
        for v in vertices {
            raw.extend_from_slice(&bytes(&[v.pos.x, v.pos.y, v.uv.x, v.uv.y]));
            raw.extend_from_slice(&v.color.to_array());
        }
        let order: Vec<u8> = indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
            gl.use_program(Some(self.paper));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.paper, "u_tex").as_ref(), 0);
            gl.uniform_2_f32(gl.get_uniform_location(self.paper, "u_page").as_ref(), size[0], size[1]);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &raw, glow::STREAM_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &order, glow::STREAM_DRAW);
            for (i, (n, kind, unit, at)) in [(2, glow::FLOAT, false, 0), (2, glow::FLOAT, false, 8), (4, glow::UNSIGNED_BYTE, true, 16)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, kind, unit, 20, at);
            }
            gl.draw_elements(glow::TRIANGLES, indices.len() as i32, glow::UNSIGNED_INT, 0);
            for i in 0..3 {
                gl.disable_vertex_attrib_array(i);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
        }
    }
}

unsafe fn clear(gl: &glow::Context, fbo: glow::Framebuffer, size: [i32; 2], [r, g, b, a]: [f32; 4]) {
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.viewport(0, 0, size[0], size[1]);
        gl.disable(glow::SCISSOR_TEST);
        gl.color_mask(true, true, true, true);
        gl.clear_color(r, g, b, a);
        gl.clear(glow::COLOR_BUFFER_BIT);
    }
}

unsafe fn scissor(gl: &glow::Context, r: Rect, ppp: f32, size: [i32; 2]) {
    let px = |v: f32, max: i32| ((v * ppp).round() as i32).clamp(0, max);
    let (x0, y0, x1, y1) = (px(r.left(), size[0]), px(r.top(), size[1]), px(r.right(), size[0]), px(r.bottom(), size[1]));
    unsafe {
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(x0, size[1] - y1, x1 - x0, y1 - y0);
    }
}
