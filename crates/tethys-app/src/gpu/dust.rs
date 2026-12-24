//! A poeira do Céu na GPU, em dois desenhos:
//!
//! - **Figura** ([`figure`]): cada grão lê um ponto de uma imagem e viaja da estrela até o lugar dele
//!   nela, do jeito do elemento. No fim a imagem de verdade aparece por baixo, e a borda dela continua
//!   se desfazendo, para o corte da arte não se notar.
//! - **Enxame** ([`swarm`]): poeira solta em volta de pontos do céu (rastros, climas, trocas).
//!
//! A placa calcula cada grão sozinha a partir do número dele: nada é guardado entre os quadros, e o
//! processador só manda uma dúzia de números. Se o shader não compilar, só a poeira some (`ready()`
//! vira falso e quem chama mostra a imagem com uma transição simples).

use super::{bytes, compile, log_err, rgba};
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Pos2, Rect, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static BROKEN: AtomicBool = AtomicBool::new(false);
static DUST: Mutex<Option<Dust>> = Mutex::new(None);

/// Pontos por chamada do enxame (tamanho dos vetores no shader).
const HOSTS: usize = 48;

/// A placa desenha poeira (ou ainda não foi testada).
pub fn ready() -> bool {
    super::ready() && !BROKEN.load(Ordering::Relaxed)
}

/// O jeito de se mover da poeira de cada elemento.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// Sem elemento: só deriva.
    #[default]
    Plain = 0,
    /// Cristais que caem devagar.
    Glacio = 1,
    /// Brasas que sobem.
    Fusion = 2,
    /// Saltos em arco.
    Electro = 3,
    /// Redemoinho.
    Aero = 4,
    /// Raios retos.
    Spectro = 5,
    /// Puxada para dentro.
    Havoc = 6,
}

impl Kind {
    pub fn of(key: &str) -> Kind {
        match key {
            "glacio" => Kind::Glacio,
            "fusion" => Kind::Fusion,
            "electro" => Kind::Electro,
            "aero" => Kind::Aero,
            "spectro" => Kind::Spectro,
            "havoc" => Kind::Havoc,
            _ => Kind::Plain,
        }
    }
}

/// Uma imagem feita de poeira.
#[derive(Clone, Copy)]
pub struct Figure {
    pub texture: egui::TextureId,
    /// Onde a imagem inteira cai, em pontos.
    pub rect: Rect,
    /// De onde a poeira sai e para onde ela volta.
    pub star: Pos2,
    pub color: Color32,
    pub kind: Kind,
    /// 0 = tudo na estrela; 1 = a imagem formada.
    pub k: f32,
    pub alpha: f32,
    /// Quanto da borda se desfaz (1 = bordas em poeira; 0 = a imagem crua, até o corte).
    pub soft: f32,
    /// Quanto da largura a borda da esquerda leva para se acender (0–1).
    pub left: f32,
    /// Onde a cena acaba embaixo: a altura em que nada mais aparece e quanto antes começa a sumir.
    pub floor: Option<(f32, f32)>,
    /// Verdadeiro: a imagem é só um contorno (emblemas); os grãos ficam na cor, miúdos e cintilando, e
    /// a imagem em si nunca aparece. Falso: arte colorida.
    pub stencil: bool,
    /// Giro da imagem em volta do meio (rad); só com `stencil`.
    pub turn: f32,
    /// Grãos da imagem inteira.
    pub grains: u32,
    pub t: f32,
}

/// Um punhado de poeira num ponto do céu.
#[derive(Clone, Copy)]
pub struct Host {
    pub at: Pos2,
    pub radius: f32,
    /// Para onde a poeira fica para trás (o rastro), em pontos.
    pub tail: Vec2,
    pub color: Color32,
    pub kind: Kind,
}

/// A figura, para `painter.add`. `rect` é a área da tela em que ela pode aparecer.
pub fn figure(rect: Rect, f: Figure) -> egui::Shape {
    figures(rect, vec![f])
}

/// Várias figuras numa chamada só.
pub fn figures(rect: Rect, all: Vec<Figure>) -> egui::Shape {
    shape(rect, move |d, gl, painter| {
        for f in &all {
            if let Some(tex) = painter.texture(f.texture) {
                unsafe { d.figure(gl, rect, f, tex) }
            }
        }
    })
}

/// O enxame, para `painter.add`: `per` grãos em cada ponto.
pub fn swarm(rect: Rect, hosts: Vec<Host>, per: u32, t: f32) -> egui::Shape {
    shape(rect, move |d, gl, _| {
        for h in hosts.chunks(HOSTS) {
            unsafe { d.swarm(gl, rect, h, per, t) }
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
    grains: glow::Program,
    image: glow::Program,
    swarm: glow::Program,
    vao: glow::VertexArray,
    quad: glow::Buffer,
}

/// Sorteio por número do grão: o mesmo grão dá sempre o mesmo valor (0–1).
const RANDOM: &str = "
uint mixed(uint v) { uint s = v * 747796405u + 2891336453u; uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
float rnd(uint n) { return float(mixed(n) >> 8u) / 16777216.0; }
const float PI = 3.14159265;
";

/// Grãos da imagem. `u_edge` = 1 desenha só os que se soltam da borda da imagem já formada.
const GRAIN_VS: &str = "
ATTR vec2 a_corner;
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_cut;
uniform sampler2D u_tex;
uniform vec4 u_rect;
uniform vec2 u_star;
uniform vec3 u_el;
uniform vec2 u_grid;
uniform float u_k;
uniform float u_t;
uniform float u_image;
uniform float u_alpha;
uniform float u_kind;
uniform float u_edge;
uniform float u_stencil;
uniform vec2 u_turn;
uniform vec2 u_floor;
void main() {
    uint n = uint(gl_InstanceID);
    float f = float(gl_InstanceID);
    float a = rnd(n), b = rnd(n + 1000003u), c = rnd(n + 2000029u);
    int kind = int(u_kind + 0.5);
    vec2 size = u_rect.zw;
    vec2 uv;
    if (u_edge > 0.5) {
        // Metade embaixo, o resto dos lados: onde a arte acaba.
        uv = c < 0.55 ? vec2(0.12 + 0.76 * a, 0.70 + 0.26 * b) : vec2(c < 0.775 ? 0.03 + 0.16 * a : 0.81 + 0.16 * a, 0.22 + 0.62 * b);
    } else {
        vec2 cell = vec2(mod(f, u_grid.x), floor(f / u_grid.x));
        uv = (cell + 0.5 + (vec2(a, b) - 0.5) * 1.3) / u_grid;
    }
    vec4 px = textureLod(u_tex, uv, 0.0);
    v_c = a_corner;
    v_cut = kind == 1 ? 1.0 : 0.0;
    if (px.a < 0.05) { v_col = vec4(0.0); gl_Position = vec4(2.0, 2.0, 0.0, 1.0); return; }
    vec3 ink = px.rgb / px.a;
    float lum = dot(ink, vec3(0.3, 0.59, 0.11));
    vec2 dst = u_rect.xy + uv * size;
    vec2 mid = u_rect.xy + vec2(0.5, 0.45) * size;
    if (u_stencil > 0.5) {
        vec2 o = (uv - 0.5) * size;
        dst = u_rect.xy + 0.5 * size + vec2(u_turn.x * o.x - u_turn.y * o.y, u_turn.y * o.x + u_turn.x * o.y);
    }

    // Ordem de chegada: cada elemento monta a figura por um lado.
    float turn = 1.0 - uv.y;
    if (kind == 1) { turn = 1.0 - uv.y; }
    else if (kind == 3) { turn = rnd(uint(floor(uv.x * 9.0)) + 31u * uint(floor(uv.y * 13.0)) + 77u); }
    else if (kind == 4) { turn = 1.0 - uv.y * 0.8; }
    else if (kind == 5) { turn = uv.y; }
    else if (kind == 6) { turn = 1.0 - clamp(length((uv - vec2(0.5, 0.45)) * vec2(1.6, 1.2)), 0.0, 1.0); }
    float e = clamp((u_k - turn * 0.34 - c * 0.24) / 0.42, 0.0, 1.0);
    float live = u_edge > 0.5 ? 1.0 : smoothstep(0.0, 0.12, e);
    e = e * e * (3.0 - 2.0 * e);
    float air = sin(e * PI);
    vec2 src = u_star + (vec2(a, c) - 0.5) * 26.0;
    vec2 way = dst - src;
    vec2 p = mix(src, dst, e);
    vec2 axis = vec2(1.0, 0.0);
    vec2 grow = vec2(1.0);
    float hot = 0.0;
    if (kind == 1) {
        p += vec2(sin(u_t * 0.9 + f * 0.7) * 26.0, -size.y * (0.30 + 0.45 * b)) * air;
        float r = c * PI + (1.0 - e) * (2.0 + 3.0 * a) + u_t * 0.3 * a;
        axis = vec2(cos(r), sin(r));
        grow = vec2(1.0 + 0.6 * air, 1.0);
    } else if (kind == 2) {
        p += vec2(sin(u_t * 2.1 + f) * 22.0 * (0.3 + a), size.y * (0.22 + 0.36 * b)) * air;
        hot = air * (0.5 + 0.5 * sin(u_t * 9.0 + f * 1.7));
        axis = vec2(0.0, 1.0);
        grow = vec2(1.0 + 1.2 * air, 1.0);
    } else if (kind == 3) {
        float hops = 5.0;
        float q = e * hops;
        float hop = (floor(q) + smoothstep(0.55, 1.0, fract(q))) / hops;
        vec2 side = normalize(vec2(-way.y, way.x) + 0.001);
        float kick = rnd(uint(floor(q)) * 7919u + uint(floor(turn * 97.0)) * 104729u) - 0.5;
        p = mix(src, dst, hop) + side * kick * length(way) * 0.42 * sin(hop * PI);
        hot = air * step(0.55, fract(q));
        axis = normalize(way + 0.001);
        grow = vec2(1.0 + 5.0 * hot, 1.0);
    } else if (kind == 4) {
        float th = (1.0 - e) * (5.0 + 3.0 * c) + a * 0.6;
        p = mix(mix(src, mid, smoothstep(0.0, 0.5, e)), dst, e) + vec2(cos(th), sin(th) * 0.34) * size.x * (0.35 + 0.35 * b) * air;
        axis = normalize(vec2(-sin(th), cos(th) * 0.34));
        grow = vec2(1.0 + 1.6 * air, 1.0);
    } else if (kind == 5) {
        axis = normalize(way + 0.001);
        grow = vec2(1.0 + 13.0 * air * (0.35 + 0.65 * c), 1.0);
        hot = air * 0.7;
    } else if (kind == 6) {
        vec2 out_ = normalize(dst - mid + (vec2(a, b) - 0.5) * 30.0 + 0.001);
        vec2 ring = mid + (out_ + vec2(-out_.y, out_.x) * 0.55 * (1.0 - e)) * size.x * (0.62 + 0.25 * c);
        p = mix(mix(src, ring, smoothstep(0.0, 0.45, e)), dst, smoothstep(0.35, 1.0, e));
        axis = normalize(dst - ring + 0.001);
        grow = vec2(1.0 + 2.2 * air, 1.0);
    } else {
        p += vec2(-way.y, way.x) * 0.16 * air * (b - 0.3);
    }
    p += vec2(sin(u_t * 0.7 + f * 0.13), cos(u_t * 0.6 + f * 0.21)) * (0.35 + 1.6 * (1.0 - e));

    float look = smoothstep(0.45, 1.0, e);
    float al = live;
    if (u_edge > 0.5) {
        // Solta-se da borda, no sentido do elemento, e renasce.
        float ph = fract(u_t * (0.10 + 0.10 * a) + b * 7.0);
        vec2 away = vec2(uv.x - 0.5, 0.25);
        if (kind == 1) { away = vec2(0.10 * sin(u_t + f), 1.0); }
        else if (kind == 2) { away = vec2(0.18 * sin(u_t * 1.7 + f), -1.0); }
        else if (kind == 3) { ph = floor(ph * 6.0) / 6.0; away = vec2(a - 0.5, c - 0.5) * 1.6; hot = 0.6; }
        else if (kind == 4) { float th = u_t * 0.6 + f; away = vec2(cos(th), 0.4 * sin(th)); }
        else if (kind == 5) { away = normalize(uv - vec2(0.5, 0.45)); axis = away; grow = vec2(4.0, 1.0); }
        else if (kind == 6) { ph = 1.0 - ph; away = normalize(uv - vec2(0.5, 0.45)); }
        p = dst + away * ph * size.y * 0.085;
        al = sin(ph * PI) * smoothstep(0.55, 1.0, u_k) * (0.35 + 0.5 * c);
        look = 0.35;
    } else {
        al *= mix(1.0, step(0.985, c) * 0.5, u_image);
    }
    vec3 col = mix(u_el * (0.55 + 0.6 * c), u_stencil > 0.5 ? u_el : ink * 1.12 + 0.02, look);
    col = mix(col, vec3(1.0), hot * 0.55);
    al *= smoothstep(0.05, 0.4, px.a) * u_alpha * (1.0 - smoothstep(u_floor.x - u_floor.y, u_floor.x, p.y));
    float cover = u_stencil > 0.5 || u_edge > 0.5 ? 0.0 : look * 0.85;
    v_col = vec4(col * al, al * cover);
    float s = size.y / u_grid.y * (0.62 + 0.42 * lum) * mix(0.75, 1.0, e);
    if (u_edge > 0.5) { s = 0.7 + 1.1 * c * c; }
    if (u_stencil > 0.5) {
        // Emblema: grãos miúdos, cada um cintilando no seu ritmo; uns poucos brilham mais.
        s = 0.55 + 0.9 * c * c * c;
        v_col *= 0.45 + 0.55 * sin(u_t * (0.8 + 1.7 * a) + f) + 0.9 * step(0.97, b);
        v_col = max(v_col, vec4(0.0));
    }
    vec2 q = axis * a_corner.x * s * grow.x + vec2(-axis.y, axis.x) * a_corner.y * s * grow.y;
    gl_Position = to_ndc(p + q);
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

const IMAGE_VS: &str = "
ATTR vec2 a_corner;
VARY vec2 v_uv;
VARY float v_y;
uniform vec4 u_rect;
void main() {
    v_uv = a_corner * 0.5 + 0.5;
    v_y = u_rect.y + v_uv.y * u_rect.w;
    gl_Position = to_ndc(u_rect.xy + v_uv * u_rect.zw);
}
";

/// A imagem de verdade: aparece por um ruído fino, como poeira que assenta, e se desfaz embaixo e dos
/// lados.
const IMAGE_FS: &str = "
VARY vec2 v_uv;
VARY float v_y;
uniform float u_left;
uniform vec2 u_floor;
uniform sampler2D u_tex;
uniform float u_show;
uniform float u_alpha;
uniform float u_soft;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
void main() {
    vec4 c = texture(u_tex, v_uv);
    float n = noise(v_uv * vec2(46.0, 63.0)) * 0.6 + noise(v_uv * vec2(150.0, 206.0)) * 0.4;
    float w = (n - 0.5) * 0.16;
    float fade = (1.0 - smoothstep(0.74, 0.98, v_uv.y + w)) * smoothstep(0.0, u_left, v_uv.x + w * 0.5) * (1.0 - smoothstep(0.90, 1.0, v_uv.x + w * 0.5)) * smoothstep(0.0, 0.035, v_uv.y);
    float show = smoothstep(n * 0.7, n * 0.7 + 0.3, u_show);
    float k = mix(1.0, fade, u_soft) * show * u_alpha * (1.0 - smoothstep(u_floor.x - u_floor.y, u_floor.x, v_y));
    o_color = c * k;
}
";

/// Poeira em volta de cada ponto, com o jeito do elemento, e o rastro que ela deixa.
const SWARM_VS: &str = "
ATTR vec2 a_corner;
VARY vec2 v_c;
VARY vec4 v_col;
VARY float v_cut;
uniform vec4 u_at[48];
uniform vec4 u_how[48];
uniform vec4 u_ink[48];
uniform float u_n;
uniform float u_t;
void main() {
    int host = gl_InstanceID % int(u_n + 0.5);
    uint n = uint(gl_InstanceID);
    float f = float(gl_InstanceID);
    float a = rnd(n), b = rnd(n + 1000003u), c = rnd(n + 2000029u);
    vec4 at = u_at[host];
    vec4 how = u_how[host];
    vec4 ink = u_ink[host];
    int kind = int(how.z + 0.5);
    float life = fract(u_t * (0.16 + 0.16 * a) + b * 9.0);
    float r = at.z;
    float ang = a * 2.0 * PI;
    vec2 axis = vec2(1.0, 0.0);
    vec2 grow = vec2(1.0);
    vec2 o;
    float hot = 0.0;
    if (kind == 1) {
        o = vec2((a - 0.5) * 2.0 * r + sin(u_t * 0.8 + f) * r * 0.08, (life * 2.0 - 1.0) * r);
        float th = u_t * (0.4 + c) + f;
        axis = vec2(cos(th), sin(th));
    } else if (kind == 2) {
        o = vec2((a - 0.5) * 1.5 * r * (1.0 - 0.45 * life) + sin(u_t * 2.0 + f) * r * 0.08, (1.0 - life * 2.0) * r);
        hot = 1.0 - life;
        axis = vec2(0.0, 1.0);
        grow = vec2(1.7, 1.0);
    } else if (kind == 3) {
        // Um arco por punhado de grãos: todos no mesmo traço, que pula de lugar.
        uint bolt = n / 480u;
        float beat = floor(u_t * 2.6 + float(bolt % 5u) * 0.37);
        uint seed = bolt * 13u + uint(host) * 7919u + uint(beat) * 104729u;
        float g0 = rnd(seed) * 2.0 * PI, g1 = g0 + 0.7 + 1.3 * rnd(seed + 5u);
        vec2 p0 = vec2(cos(g0), sin(g0)) * r * (0.35 + 0.6 * rnd(seed + 9u)), p1 = vec2(cos(g1), sin(g1)) * r * (0.35 + 0.6 * rnd(seed + 11u));
        vec2 side = normalize(vec2(-(p1 - p0).y, (p1 - p0).x) + 0.001);
        float jag = rnd(seed + 17u + uint(floor(a * 7.0))) - 0.5;
        o = mix(p0, p1, a) + side * (jag * 0.20 * r + sin(a * PI) * 0.16 * r);
        float since = fract(u_t * 2.6 + float(bolt % 5u) * 0.37);
        life = 0.5; hot = 1.0;
        ink.a *= exp(-since * 5.0) * 1.5;
        axis = normalize(p1 - p0 + 0.001);
        grow = vec2(3.0, 0.8);
    } else if (kind == 4) {
        float rad = r * (0.25 + 0.75 * c);
        float th = ang + u_t * 1.5 / (0.35 + c);
        o = vec2(cos(th), sin(th) * 0.55) * rad;
        axis = normalize(vec2(-sin(th), cos(th) * 0.55));
        grow = vec2(3.2, 0.8);
        life = 0.5;
    } else if (kind == 5) {
        float th = floor(a * 12.0) / 12.0 * 2.0 * PI + 0.13 + u_t * 0.03;
        axis = vec2(cos(th), sin(th));
        o = axis * r * (0.15 + 0.95 * life) + vec2(-axis.y, axis.x) * (c - 0.5) * r * 0.05;
        grow = vec2(6.0, 0.7);
        hot = 0.4;
    } else if (kind == 6) {
        float th = ang + life * life * 2.4;
        o = vec2(cos(th), sin(th)) * r * (1.0 - life * 0.9);
        axis = normalize(o + 0.001);
        grow = vec2(1.0 + 2.0 * life, 1.0);
    } else {
        o = vec2(cos(ang), sin(ang)) * r * sqrt(c) + vec2(sin(u_t * 0.7 + f), cos(u_t * 0.6 + f)) * r * 0.06;
    }
    float behind = c * c;
    vec2 p = at.xy + o * (1.0 - 0.45 * behind * step(1.0, dot(how.xy, how.xy))) + how.xy * behind;
    float al = ink.a * sin(clamp(life, 0.02, 0.98) * PI) * (0.35 + 0.65 * b) * (1.0 - 0.75 * behind * step(1.0, dot(how.xy, how.xy)));
    vec3 col = mix(ink.rgb, vec3(1.0), hot * 0.45);
    v_c = a_corner;
    v_cut = kind == 1 ? 1.0 : 0.0;
    v_col = vec4(col * al, 0.0);
    float s = 0.55 + 0.95 * c * c * c + how.w;
    vec2 q = axis * a_corner.x * s * grow.x + vec2(-axis.y, axis.x) * a_corner.y * s * grow.y;
    gl_Position = to_ndc(p + q);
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
            let grains = compile(gl, v, &vs(GRAIN_VS), GRAIN_FS, &["a_corner"])?;
            let image = compile(gl, v, IMAGE_VS, IMAGE_FS, &["a_corner"])?;
            let swarm = compile(gl, v, &vs(SWARM_VS), GRAIN_FS, &["a_corner"])?;
            let vao = gl.create_vertex_array()?;
            let quad = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]), glow::STATIC_DRAW);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(Self { grains, image, swarm, vao, quad })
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

    unsafe fn figure(&self, gl: &glow::Context, rect: Rect, f: &Figure, tex: glow::Texture) {
        // A imagem só entra quando os grãos já estão quase todos no lugar.
        let show = if f.stencil { 0.0 } else { ((f.k - 0.70) / 0.30).clamp(0.0, 1.0) };
        let [r, g, b, _] = rgba(f.color.to_opaque());
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let common = |p: glow::Program| {
                let at = |n: &str| gl.get_uniform_location(p, n);
                gl.uniform_1_i32(at("u_tex").as_ref(), 0);
                gl.uniform_4_f32(at("u_rect").as_ref(), f.rect.min.x, f.rect.min.y, f.rect.width(), f.rect.height());
                gl.uniform_3_f32(at("u_el").as_ref(), r, g, b);
                one(gl, p, "u_alpha", f.alpha);
                one(gl, p, "u_stencil", f32::from(f.stencil));
                let (end, span) = f.floor.unwrap_or((1e7, 1.0));
                two(gl, p, "u_floor", Vec2::new(end, span.max(1.0)));
            };
            if show > 0.0 {
                self.begin(gl, self.image, rect);
                common(self.image);
                one(gl, self.image, "u_show", show);
                one(gl, self.image, "u_soft", f.soft);
                one(gl, self.image, "u_left", f.left.max(0.01));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            }
            self.begin(gl, self.grains, rect);
            common(self.grains);
            let p = self.grains;
            let rows = (f.grains.max(64) as f32 * f.rect.height() / f.rect.width().max(1.0)).sqrt().max(1.0).round();
            let cols = (f.grains as f32 / rows).max(1.0).round();
            two(gl, p, "u_grid", Vec2::new(cols, rows));
            two(gl, p, "u_turn", Vec2::angled(f.turn));
            two(gl, p, "u_star", f.star.to_vec2());
            one(gl, p, "u_k", f.k);
            one(gl, p, "u_t", f.t);
            one(gl, p, "u_image", show * show);
            one(gl, p, "u_kind", f.kind as u8 as f32);
            one(gl, p, "u_edge", 0.0);
            if show < 1.0 {
                gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (cols * rows) as i32);
            }
            if f.k > 0.55 && f.soft > 0.0 {
                one(gl, p, "u_edge", 1.0);
                one(gl, p, "u_alpha", f.alpha * f.soft);
                gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (f.grains / 14).clamp(300, 2600) as i32);
            }
            self.end(gl);
        }
    }

    unsafe fn swarm(&self, gl: &glow::Context, rect: Rect, hosts: &[Host], per: u32, t: f32) {
        if hosts.is_empty() || per == 0 {
            return;
        }
        let (mut at, mut how, mut ink) = ([0.0f32; HOSTS * 4], [0.0f32; HOSTS * 4], [0.0f32; HOSTS * 4]);
        for (i, h) in hosts.iter().enumerate() {
            let k = i * 4;
            at[k..k + 4].copy_from_slice(&[h.at.x, h.at.y, h.radius, 0.0]);
            // Nuvens grandes (os climas) pedem grãos um pouco maiores.
            how[k..k + 4].copy_from_slice(&[h.tail.x, h.tail.y, h.kind as u8 as f32, (h.radius / 260.0).min(0.7)]);
            ink[k..k + 4].copy_from_slice(&rgba(h.color));
        }
        unsafe {
            let p = self.swarm;
            self.begin(gl, p, rect);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p, "u_at[0]").as_ref(), &at);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p, "u_how[0]").as_ref(), &how);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p, "u_ink[0]").as_ref(), &ink);
            one(gl, p, "u_n", hosts.len() as f32);
            one(gl, p, "u_t", t);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (hosts.len() as u32 * per) as i32);
            self.end(gl);
        }
    }
}

unsafe fn one(gl: &glow::Context, p: glow::Program, name: &str, v: f32) {
    unsafe { gl.uniform_1_f32(gl.get_uniform_location(p, name).as_ref(), v) }
}

unsafe fn two(gl: &glow::Context, p: glow::Program, name: &str, v: Vec2) {
    unsafe { gl.uniform_2_f32(gl.get_uniform_location(p, name).as_ref(), v.x, v.y) }
}
