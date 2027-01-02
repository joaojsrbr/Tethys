//! Imagens do banco (`tethys.db`) na qualidade certa.
//!
//! - **URI = conteúdo:** `tethys://asset/<sha256>/<l>x<a>` (tamanho original no próprio endereço).
//!   Depois de um sync, só as imagens que mudaram ganham URI nova: nada pisca, nada a esquecer.
//! - **Resolução:** a arte de 524×720 não vai inteira para um avatar de 28 px (o GPU reduziria sem
//!   mipmap e serrilharia). `sized` escolhe a menor faixa (`BUCKETS`) que cobre o tamanho em
//!   pixels físicos, e o carregador reduz com Lanczos em alfa pré-multiplicado (sem halo escuro).
//!   Cada faixa é uma URI própria (`…@<lado maior>`), porque o cache de texturas do egui é por URI.
//! - **Sem buraco:** enquanto a faixa nova decodifica (numa thread), pinta a faixa mais próxima já pronta.
//! - **Proporção e pixel:** `paint` encaixa (`Fit::Contain`) ou cobre (`Fit::Cover`) sem esticar, e
//!   alinha o retângulo à grade de pixels físicos.

use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint, SizedTexture, TexturePoll};
use egui::{pos2, vec2, Color32, ColorImage, Context, CornerRadius, Painter, Rect, TextureOptions, Vec2};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use tethys_sync::db::AssetRef;

const SCHEME: &str = "tethys://asset/";
/// URI de asset que o banco não tem: não carrega (a UI mostra o estado "sem imagem").
pub const MISSING: &str = "tethys://asset/missing";
/// Lados maiores (px) em que as imagens são reduzidas. Passos de ~1,25–1,33×: o GPU nunca
/// reduz mais que isso, então o filtro linear basta.
const BUCKETS: [u32; 20] = [16, 20, 24, 32, 40, 48, 64, 80, 96, 128, 160, 192, 256, 320, 384, 512, 640, 768, 1024, 1280];
/// Originais decodificados guardados para gerar outras faixas sem decodificar de novo.
/// Originais decodificados guardados para gerar outros tamanhos sem reler o banco. Era 160 MB;
/// uma arte grande ocupa ~16 MB, então 24 MB cobrem a página aberta. O resto relê do SQLite
/// (rápido) quando precisa de outro tamanho.
const ORIGINALS_BUDGET: usize = 24 * 1024 * 1024;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const WORKERS: usize = 4;

pub fn uri(a: &AssetRef) -> String {
    format!("{SCHEME}{}/{}x{}", a.sha256, a.width, a.height)
}

struct Parsed<'a> {
    sha: &'a str,
    w: u32,
    h: u32,
    /// Lado maior pedido; `None` = original.
    px: Option<u32>,
}

fn parse(uri: &str) -> Option<Parsed<'_>> {
    let rest = uri.strip_prefix(SCHEME)?;
    let (sha, dims) = rest.split_once('/')?;
    let (dims, px) = match dims.split_once('@') {
        Some((d, p)) => (d, Some(p.parse().ok()?)),
        None => (dims, None),
    };
    let (w, h) = dims.split_once('x')?;
    Some(Parsed { sha, w: w.parse().ok()?, h: h.parse().ok()?, px })
}

/// URI sem a faixa (`…@px`).
fn base(uri: &str) -> &str {
    uri.split_once('@').map(|(b, _)| b).unwrap_or(uri)
}

/// Tamanho original da imagem (px), lido da URI.
pub fn original_size(uri: &str) -> Option<Vec2> {
    parse(uri).filter(|p| p.w > 0 && p.h > 0).map(|p| vec2(p.w as f32, p.h as f32))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// Inteira dentro do retângulo, centralizada (object-fit: contain).
    Contain,
    /// Cobre o retângulo, recortando o excesso (object-fit: cover).
    Cover,
    /// Como `Contain`, mas sobre o conteúdo visível (recorta a margem transparente): o objeto
    /// fica centralizado e do tamanho do quadro, mesmo que a tela original o tenha num canto.
    Trim,
}

fn scale_for(img: Vec2, size: Vec2, fit: Fit) -> f32 {
    let (sx, sy) = (size.x / img.x, size.y / img.y);
    match fit {
        Fit::Contain | Fit::Trim => sx.min(sy),
        Fit::Cover => sx.max(sy),
    }
}

/// URI da faixa certa para pintar `uri` em `size` pontos com `fit` (na escala atual da tela).
pub fn sized(ctx: &Context, uri: &str, size: Vec2, fit: Fit) -> String {
    let b = base(uri);
    let Some(p) = parse(b) else { return b.to_owned() };
    if p.w == 0 || p.h == 0 || size.x <= 0.0 || size.y <= 0.0 {
        return b.to_owned();
    }
    let long = p.w.max(p.h);
    let need = (long as f32 * scale_for(vec2(p.w as f32, p.h as f32), size, fit) * ctx.pixels_per_point()).ceil() as u32;
    match BUCKETS.iter().find(|&&x| x >= need) {
        Some(&px) if px < long => format!("{b}@{px}"),
        _ => b.to_owned(),
    }
}

/// Textura de `uri` para pintar em `size` pontos. Enquanto a faixa certa carrega, devolve a faixa
/// pronta mais próxima. O `size` devolvido é o **original** (proporção exata, não a da faixa).
pub fn texture(ctx: &Context, uri: &str, size: Vec2, fit: Fit) -> Option<SizedTexture> {
    let want = sized(ctx, uri, size, fit);
    let orig = original_size(uri);
    let s = shared(ctx);
    let poll = |u: &str| match ctx.try_load_texture(u, TextureOptions::LINEAR, SizeHint::default()) {
        Ok(TexturePoll::Ready { texture }) => {
            if let Some(s) = &s {
                s.used.lock().unwrap().insert(u.to_owned(), ctx.input(|i| i.time));
            }
            Some(SizedTexture { id: texture.id, size: orig.unwrap_or(texture.size) })
        }
        _ => None,
    };
    if let Some(t) = poll(&want) {
        return Some(t);
    }
    let fallback = s.as_ref().and_then(|s| {
        let p = parse(&want)?;
        let target = p.px.unwrap_or(u32::MAX);
        let ready = s.ready.lock().unwrap();
        let set = ready.get(p.sha)?;
        // A maior abaixo ou a menor acima: a mais próxima do pedido.
        let above = set.range(target..).next().copied();
        let below = set.range(..target).next_back().copied();
        above.or(below).map(|px| if px == u32::MAX { base(&want).to_owned() } else { format!("{}@{px}", base(&want)) })
    });
    fallback.and_then(|u| poll(&u))
}

/// Alinha o retângulo à grade de pixels físicos.
pub fn snap(ctx: &Context, r: Rect) -> Rect {
    let p = ctx.pixels_per_point();
    let f = |v: f32| (v * p).round() / p;
    Rect::from_min_max(pos2(f(r.min.x), f(r.min.y)), pos2(f(r.max.x), f(r.max.y)))
}

/// Pinta `uri` em `rect` sem esticar. `focus` (0–1) escolhe o recorte em `Fit::Cover`.
/// `radius` acompanha o retângulo pintado. Devolve `false` se a imagem ainda não está pronta.
pub fn paint(painter: &Painter, uri: &str, rect: Rect, fit: Fit, focus: Vec2, radius: f32, tint: Color32) -> bool {
    paint_ex(painter, uri, rect, fit, focus, radius, tint, true)
}

/// Como `paint`, com o alinhamento ao pixel opcional (desligar em coisas que voam: sem tremor).
#[allow(clippy::too_many_arguments)]
pub fn paint_ex(painter: &Painter, uri: &str, rect: Rect, fit: Fit, focus: Vec2, radius: f32, tint: Color32, pixel_snap: bool) -> bool {
    let ctx = painter.ctx();
    if !rect.is_positive() {
        return false;
    }
    // Recorte: a faixa de resolução é escolhida pelo tamanho que o conteúdo vai ocupar.
    let content = if fit == Fit::Trim { content(ctx, uri) } else { None };
    let trim = content.map(|c| c.bounds);
    let want = match trim {
        Some(b) => rect.size() / b.size().max(Vec2::splat(0.01)),
        None => rect.size(),
    };
    let Some(tex) = texture(ctx, uri, want, fit) else {
        skeleton(painter, uri, rect, want, fit, radius);
        return false;
    };
    let tint = tint.gamma_multiply(fade_in(ctx, uri));
    let img = vec2(tex.size.x.max(1.0), tex.size.y.max(1.0));
    let (dst, uv) = match fit {
        Fit::Contain | Fit::Trim => {
            let uv = trim.unwrap_or(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
            let shown = img * uv.size();
            let s = scale_for(shown, rect.size(), fit);
            (Rect::from_center_size(rect.center(), shown * s), uv)
        }
        Fit::Cover => {
            let s = scale_for(img, rect.size(), fit);
            let v = rect.size() / (img * s);
            let x0 = ((1.0 - v.x) * focus.x).clamp(0.0, (1.0 - v.x).max(0.0));
            let y0 = ((1.0 - v.y) * focus.y).clamp(0.0, (1.0 - v.y).max(0.0));
            (rect, Rect::from_min_size(pos2(x0, y0), v))
        }
    };
    let dst = if pixel_snap { snap(ctx, dst) } else { dst };
    if let Some(c) = content.filter(|c| c.cut.contains(&true)) {
        paint_dissolved(painter, tex.id, dst, uv, c.cut, tint);
        return true;
    }
    let cr = CornerRadius::same(radius.min(dst.width().min(dst.height()) / 2.0).clamp(0.0, 255.0).round() as u8);
    painter.add(egui::epaint::RectShape::filled(dst, cr, tint).with_texture(tex.id, uv));
    true
}

/// Entrada da imagem que chegou depois de a tela já estar aberta (s).
const FADE_IN: f64 = 0.22;
/// Menor lado (pt) a partir do qual o espaço da imagem pulsa enquanto ela carrega (ícones não).
const SKELETON_MIN: f32 = 40.0;

/// Opacidade (0–1) da imagem `uri`: quem já estava pronta na primeira pintura entra inteira; quem
/// chegou depois de esperar sobe em ~0,2 s, sem estalo (some o salto do vazio para a arte).
fn fade_in(ctx: &Context, uri: &str) -> f32 {
    let Some(s) = shared(ctx) else { return 1.0 };
    let key = base(uri);
    if !s.waited.lock().unwrap().remove(key) {
        let shown = s.shown.lock().unwrap().get(key).copied();
        return match shown {
            None => 1.0,
            Some(t0) => ramp(ctx, &s, key, t0),
        };
    }
    if crate::theme::reduced(ctx) {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    s.shown.lock().unwrap().insert(key.to_owned(), now);
    ramp(ctx, &s, key, now)
}

fn ramp(ctx: &Context, s: &Shared, key: &str, t0: f64) -> f32 {
    let k = ((ctx.input(|i| i.time) - t0) / FADE_IN) as f32;
    if k >= 1.0 {
        s.shown.lock().unwrap().remove(key);
        return 1.0;
    }
    ctx.request_repaint();
    // easeOutCubic: começa rápido (a arte aparece já) e assenta devagar.
    1.0 - (1.0 - k.max(0.0)).powi(3)
}

/// Enquanto a imagem carrega: o espaço dela pulsa de leve (o card não fica oco nem "quebrado").
/// Imagem que não existe no banco não pulsa: quem chamou mostra o estado "sem imagem".
fn skeleton(painter: &Painter, uri: &str, rect: Rect, want: Vec2, fit: Fit, radius: f32) {
    let ctx = painter.ctx();
    let Some(s) = shared(ctx) else { return };
    let pending = matches!(ctx.try_load_texture(&sized(ctx, uri, want, fit), TextureOptions::LINEAR, SizeHint::default()), Ok(TexturePoll::Pending { .. }));
    if !pending {
        return;
    }
    s.waited.lock().unwrap().insert(base(uri).to_owned());
    if rect.width().min(rect.height()) < SKELETON_MIN {
        return;
    }
    let t = ctx.input(|i| i.time);
    let a = if crate::theme::reduced(ctx) { 0.045 } else { 0.03 + 0.03 * (0.5 + 0.5 * (t * std::f64::consts::TAU / 1.6).sin() as f32) };
    let cr = CornerRadius::same(radius.min(rect.width().min(rect.height()) / 2.0).clamp(0.0, 255.0).round() as u8);
    painter.rect_filled(rect, cr, Color32::from_white_alpha((a * 255.0) as u8));
    crate::motion::steady(ctx, 50);
}

// ---------------------------------------------------------------------------
// Carregador
// ---------------------------------------------------------------------------

enum Entry {
    Pending,
    Ready(Arc<ColorImage>),
    Failed(String),
}

struct Shared {
    ctx: Context,
    /// Pasta do app + geração (muda ao trocar de pasta ou depois de um sync: reabre o banco).
    dir: Mutex<(PathBuf, u64)>,
    cache: Mutex<HashMap<String, Entry>>,
    queue: Mutex<VecDeque<String>>,
    wake: Condvar,
    /// Originais pré-multiplicados por sha256, em ordem de uso (mais recente no fim).
    originals: Mutex<Vec<(String, Arc<image::RgbaImage>)>>,
    /// Faixas já decodificadas por sha256 (`u32::MAX` = original), para o fallback.
    ready: Mutex<HashMap<String, BTreeSet<u32>>>,
    /// Última vez (s) em que cada textura foi pintada, para o `gc`.
    used: Mutex<HashMap<String, f64>>,
    last_gc: Mutex<f64>,
    /// Conteúdo visível de cada original, por sha256. Artes de arma vêm numa tela grande e quase toda
    /// transparente, com a arma num canto: `Fit::Trim` centraliza e escala o conteúdo, não a tela.
    bounds: Mutex<HashMap<String, Content>>,
    /// Ambientes (paleta + miniaturas desfocadas) por sha256.
    amb: Mutex<HashMap<String, AmbEntry>>,
    /// Imagens (URI sem faixa) pedidas e ainda não prontas: ao chegar, entram em fade.
    waited: Mutex<std::collections::HashSet<String>>,
    /// Imagens entrando em fade → instante em que apareceram.
    shown: Mutex<HashMap<String, f64>>,
}

// ---------------------------------------------------------------------------
// Ambiente: paleta e fundo desfocado de uma arte (banner da ficha)
// ---------------------------------------------------------------------------

/// Cores tiradas da arte: dominante, secundária, destaque (a mais saturada, avivada) e sombra.
#[derive(Clone, Copy)]
pub struct Ambience {
    pub palette: [Color32; 4],
}

enum AmbEntry {
    Pending,
    Ready([Color32; 4]),
    Failed,
}

const AMB_JOB: &str = "amb:";
/// Largura da miniatura guardada no banco (o fundo é desfocado: mais que isso não aparece).
const AMB_W: u32 = 112;

/// Ambiente da arte `uri`, se já calculado. Na primeira vez enfileira o cálculo numa thread de
/// imagens: lê do banco (`ambience`) ou, se não houver, decodifica a arte, calcula e grava lá.
pub fn ambience(ctx: &Context, uri: &str) -> Option<Ambience> {
    let sha = parse(base(uri))?.sha.to_owned();
    let s = shared(ctx)?;
    let mut amb = s.amb.lock().unwrap();
    match amb.get(&sha) {
        Some(AmbEntry::Ready(palette)) => Some(Ambience { palette: *palette }),
        Some(_) => None,
        None => {
            amb.insert(sha.clone(), AmbEntry::Pending);
            drop(amb);
            s.queue.lock().unwrap().push_back(format!("{AMB_JOB}{sha}"));
            s.wake.notify_one();
            #[cfg(target_arch = "wasm32")]
            s.ctx.request_repaint();
            None
        }
    }
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d <= 1e-5 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx <= 1e-5 { 0.0 } else { d / mx }, mx)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

/// Paleta por histograma de matiz (12 faixas de 30°) pesado pela cromaticidade (s·v): cores
/// vivas e grandes vencem, cinzas quase não contam. Sem faixa viva, cai na média da imagem.
fn palette_of(img: &image::RgbaImage) -> [Color32; 4] {
    let mut bins = [[0.0f32; 4]; 12]; // r, g, b, peso
    let mut sat = [0.0f32; 12];
    let mut avg = [0.0f32; 4];
    for p in img.pixels() {
        if p[3] < 128 {
            continue;
        }
        let a = p[3] as f32 / 255.0;
        let (r, g, b) = (p[0] as f32 / 255.0 / a, p[1] as f32 / 255.0 / a, p[2] as f32 / 255.0 / a);
        let (h, s, v) = rgb_to_hsv(r, g, b);
        let w = s * v + 0.02;
        let k = ((h / 30.0) as usize).min(11);
        bins[k][0] += r * w;
        bins[k][1] += g * w;
        bins[k][2] += b * w;
        bins[k][3] += w;
        sat[k] += s * w;
        avg[0] += r;
        avg[1] += g;
        avg[2] += b;
        avg[3] += 1.0;
    }
    let to_c = |c: [f32; 3]| Color32::from_rgb((c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8);
    let mean = if avg[3] > 0.0 { [avg[0] / avg[3], avg[1] / avg[3], avg[2] / avg[3]] } else { [0.3, 0.35, 0.45] };
    let mut order: Vec<usize> = (0..12).filter(|k| bins[*k][3] > 0.0).collect();
    order.sort_by(|a, b| bins[*b][3].total_cmp(&bins[*a][3]));
    let col = |k: usize| [bins[k][0] / bins[k][3], bins[k][1] / bins[k][3], bins[k][2] / bins[k][3]];
    let dom = order.first().map(|k| col(*k)).unwrap_or(mean);
    // Secundária: a próxima faixa forte a pelo menos 60° da dominante (senão, a própria dominante).
    let sec = order.iter().skip(1).find(|k| order.first().is_some_and(|d| { let dd = (**k as i32 - *d as i32).rem_euclid(12); dd.min(12 - dd) >= 2 })).map(|k| col(*k)).unwrap_or(dom);
    // Destaque: a faixa mais saturada entre as que têm peso, avivada para servir de acento.
    let acc_k = order.iter().take(6).max_by(|a, b| (sat[**a] / bins[**a][3]).total_cmp(&(sat[**b] / bins[**b][3]))).copied();
    let acc = acc_k.map(col).unwrap_or(dom);
    let (h, s, v) = rgb_to_hsv(acc[0], acc[1], acc[2]);
    let acc = hsv_to_rgb(h, s.clamp(0.45, 0.85), v.max(0.82));
    let shadow = [mean[0] * 0.22, mean[1] * 0.22, mean[2] * 0.26];
    [to_c(dom), to_c(sec), to_c(acc), to_c(shadow)]
}

fn compute_ambience(s: &Shared, conn: &mut Option<(u64, rusqlite::Connection)>, sha: &str) -> Result<[Color32; 4], String> {
    // 1) Do banco, se já calculado antes (não precisa decodificar a arte grande).
    let stored = {
        let c = open_conn(s, conn)?;
        tethys_sync::db::read_ambience(c, sha).ok().flatten()
    };
    let palette = match stored.and_then(|(colors, _)| (colors.len() == 12).then(|| std::array::from_fn(|i| Color32::from_rgb(colors[i * 3], colors[i * 3 + 1], colors[i * 3 + 2])))) {
        Some(p) => p,
        None => {
            // 2) Calcula a partir da arte e grava no banco.
            let orig = original(s, conn, sha)?;
            return ambience_from(s, conn, sha, orig.as_ref().clone());
        }
    };
    Ok(palette)
}

/// Paleta e miniatura desfocada a partir da arte (pré-multiplicada, como `original`), gravadas
/// no banco. Na web, a arte chega do navegador sem pré-multiplicar: multiplica aqui.
fn ambience_from(s: &Shared, conn: &mut Option<(u64, rusqlite::Connection)>, sha: &str, mut orig: image::RgbaImage) -> Result<[Color32; 4], String> {
    use image::ImageEncoder;
    if cfg!(target_arch = "wasm32") {
        // Reduz antes (o navegador entrega o original inteiro) e só então multiplica o alfa.
        let (w, h) = orig.dimensions();
        if w > AMB_W * 2 {
            let th = ((h as f32 / w.max(1) as f32) * (AMB_W * 2) as f32).round().max(1.0) as u32;
            orig = image::imageops::thumbnail(&orig, AMB_W * 2, th);
        }
        for px in orig.pixels_mut() {
            let a = px[3] as u16;
            for c in 0..3 {
                px[c] = ((px[c] as u16 * a + 127) / 255) as u8;
            }
        }
    }
    let (w, h) = orig.dimensions();
    let th = ((h as f32 / w.max(1) as f32) * AMB_W as f32).round().max(1.0) as u32;
    let small = image::imageops::thumbnail(&orig, AMB_W, th);
    let soft = image::imageops::blur(&small, 1.4);
    let palette = palette_of(&small);
    let colors: Vec<u8> = palette.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
    let mut png = vec![];
    if image::codecs::png::PngEncoder::new(&mut png).write_image(soft.as_raw(), soft.width(), soft.height(), image::ExtendedColorType::Rgba8).is_ok() {
        if let Ok(c) = open_conn(s, conn) {
            let _ = tethys_sync::db::write_ambience(c, sha, &colors, &png);
        }
    }
    Ok(palette)
}

/// Conexão do worker com o banco (reaberta quando a pasta ou a geração muda).
fn open_conn<'a>(s: &Shared, conn: &'a mut Option<(u64, rusqlite::Connection)>) -> Result<&'a rusqlite::Connection, String> {
    let (dir, generation) = s.dir.lock().unwrap().clone();
    if conn.as_ref().is_none_or(|(g, _)| *g != generation) {
        let c = tethys_sync::db::open_read(&dir).map_err(|e| format!("{e:#}"))?.ok_or("tethys.db ausente")?;
        *conn = Some((generation, c));
    }
    Ok(&conn.as_ref().expect("aberto acima").1)
}

/// Alfa mínimo para um pixel contar como conteúdo no recorte (`Fit::Trim`).
const TRIM_ALPHA: u8 = 10;

/// Alfa a partir do qual um pixel encostado na borda é desenho, e não o resto de uma sombra.
const EDGE_ALPHA: u8 = 40;
/// Fração de um lado ocupada por desenho: abaixo disso ele só encosta, acima a arte já nasceu quadrada.
const CUT: std::ops::Range<f32> = 0.04..0.7;

/// O que a imagem mostra de verdade.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Content {
    /// Caixa (UV 0–1) dos pixels com alfa > `TRIM_ALPHA`.
    pub bounds: Rect,
    /// Lados em que a fonte cortou o objeto (esquerda, topo, direita, pé). Arte que enche o quadro
    /// inteiro, como a dos Echoes, não conta como cortada.
    pub cut: [bool; 4],
    /// Enche o quadro ou termina numa linha reta ao longo de um lado (o busto de muitos Echoes):
    /// dentro de um círculo, quem corta tem de ser ele.
    pub square: bool,
    /// Do centro de `bounds` ao pixel mais longe dele, em frações do lado maior de `bounds`
    /// (0,5 num disco, 0,71 num quadrado).
    pub reach: f32,
}

/// Mede a imagem pelo alfa. Toda transparente → a imagem inteira.
fn measure(w: u32, h: u32, alpha: impl Iterator<Item = u8>) -> Content {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    let mut edge = [0u32; 4];
    // Onde o desenho começa e acaba em cada linha.
    let mut rows = vec![(w, 0u32); h as usize];
    for (i, a) in alpha.enumerate() {
        if a <= TRIM_ALPHA {
            continue;
        }
        let (x, y) = (i as u32 % w, i as u32 / w);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x + 1);
        y1 = y1.max(y + 1);
        let row = &mut rows[y as usize];
        *row = (row.0.min(x), row.1.max(x + 1));
        if a > EDGE_ALPHA {
            for (n, on) in edge.iter_mut().zip([x == 0, y == 0, x + 1 == w, y + 1 == h]) {
                *n += on as u32;
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Content { bounds: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), cut: [false; 4], square: true, reach: std::f32::consts::FRAC_1_SQRT_2 };
    }
    let part = [edge[0] as f32 / h as f32, edge[1] as f32 / w as f32, edge[2] as f32 / h as f32, edge[3] as f32 / w as f32];
    let whole = part.iter().any(|p| *p >= CUT.end);
    let bounds = Rect::from_min_max(pos2(x0 as f32 / w as f32, y0 as f32 / h as f32), pos2(x1 as f32 / w as f32, y1 as f32 / h as f32));
    let mid = vec2((x0 + x1) as f32, (y0 + y1) as f32) / 2.0;
    let far = |(y, (a, b)): (usize, &(u32, u32))| if b > a { vec2((mid.x - *a as f32).max(*b as f32 - mid.x), (y as f32 + 0.5 - mid.y).abs() + 0.5).length() } else { 0.0 };
    Content {
        bounds,
        square: whole || (bounds.width() > 0.97 && bounds.height() > 0.97),
        reach: rows.iter().enumerate().map(far).fold(0.0, f32::max) / (x1 - x0).max(y1 - y0) as f32,
        cut: part.map(|p| !whole && CUT.contains(&p)),
    }
}

/// O conteúdo visível de `uri`, se o original já foi decodificado.
pub fn content(ctx: &Context, uri: &str) -> Option<Content> {
    let p = parse(base(uri))?;
    shared(ctx)?.bounds.lock().unwrap().get(p.sha).copied()
}

/// Quanto do objeto some, em fração do lado, onde a fonte o cortou.
const FADE: f32 = 0.16;

/// Pinta a textura dissolvendo os lados cortados, para o objeto não terminar numa linha reta.
fn paint_dissolved(painter: &Painter, tex: egui::TextureId, dst: Rect, uv: Rect, cut: [bool; 4], tint: Color32) {
    const N: usize = 5;
    // Linhas da malha: apertadas nas duas pontas, onde a opacidade muda, e nada no meio.
    let stops: Vec<f32> = (0..=N).map(|i| FADE * i as f32 / N as f32).chain((0..=N).rev().map(|i| 1.0 - FADE * i as f32 / N as f32)).collect();
    let soft = |d: f32, on: bool| {
        let t = if on { (d / FADE).clamp(0.0, 1.0) } else { 1.0 };
        t * t * (3.0 - 2.0 * t)
    };
    let mut mesh = egui::Mesh::with_texture(tex);
    for &v in &stops {
        for &u in &stops {
            let a = soft(u, cut[0]) * soft(v, cut[1]) * soft(1.0 - u, cut[2]) * soft(1.0 - v, cut[3]);
            mesh.vertices.push(egui::epaint::Vertex { pos: dst.lerp_inside(vec2(u, v)), uv: uv.lerp_inside(vec2(u, v)), color: tint.gamma_multiply(a) });
        }
    }
    let n = stops.len() as u32;
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let a = y * n + x;
            mesh.add_triangle(a, a + 1, a + n);
            mesh.add_triangle(a + 1, a + n + 1, a + n);
        }
    }
    painter.add(mesh);
}

/// A imagem já está na resolução certa para `size` e inteira à vista? Quem vai gravar um arquivo espera por
/// isto. Imagem que falhou ou não existe conta como pronta: não há o que esperar.
pub fn settled(ctx: &Context, uri: &str, size: Vec2, fit: Fit) -> bool {
    if base(uri) == MISSING {
        return true;
    }
    let trim = if fit == Fit::Trim { content(ctx, uri).map(|c| c.bounds) } else { None };
    let want = sized(ctx, uri, trim.map_or(size, |b| size / b.size().max(Vec2::splat(0.01))), fit);
    match ctx.try_load_texture(&want, TextureOptions::LINEAR, SizeHint::default()) {
        Ok(TexturePoll::Pending { .. }) => false,
        Ok(TexturePoll::Ready { .. }) => {
            let now = ctx.input(|i| i.time);
            // Recém-chegada, a caixa do conteúdo pode ter mudado o tamanho pedido.
            let same = fit != Fit::Trim || trim.is_some();
            same && shared(ctx).is_none_or(|s| s.shown.lock().unwrap().get(base(uri)).is_none_or(|t0| now - t0 >= FADE_IN))
        }
        Err(_) => true,
    }
}

/// Texturas sem uso há tanto tempo (s) saem da memória de vídeo (ex.: faixas intermediárias
/// de um hero que encolheu, cards que saíram da tela há muito).
const IDLE_EVICT: f64 = 30.0;

/// Chamar uma vez por quadro. A cada poucos segundos, libera as texturas ociosas.
pub fn gc(ctx: &Context) {
    let Some(s) = shared(ctx) else { return };
    #[cfg(target_arch = "wasm32")]
    pump(&s);
    let now = ctx.input(|i| i.time);
    {
        let mut last = s.last_gc.lock().unwrap();
        if now - *last < 5.0 {
            return;
        }
        *last = now;
    }
    let idle: Vec<String> = {
        let mut used = s.used.lock().unwrap();
        let idle = used.iter().filter(|(_, &t)| now - t > IDLE_EVICT).map(|(u, _)| u.clone()).collect::<Vec<_>>();
        for u in &idle {
            used.remove(u);
        }
        idle
    };
    for u in idle {
        if let Some(p) = parse(&u) {
            if let Some(set) = s.ready.lock().unwrap().get_mut(p.sha) {
                set.remove(&p.px.unwrap_or(u32::MAX));
            }
        }
        ctx.forget_image(&u);
    }
}

/// Larga as cópias em CPU (originais decodificados e imagens prontas à espera de virar textura).
/// As texturas seguem na GPU; um original volta do banco só se uma faixa nova for pedida.
pub fn trim(ctx: &Context) {
    let Some(s) = shared(ctx) else { return };
    s.originals.lock().unwrap().clear();
    s.cache.lock().unwrap().retain(|_, e| matches!(e, Entry::Pending));
}

struct AssetLoader(Arc<Shared>);

fn shared(ctx: &Context) -> Option<Arc<Shared>> {
    ctx.data(|d| d.get_temp::<Arc<Shared>>(egui::Id::unique("tethys_assets")))
}

/// Registra o carregador (`tethys://asset/…`) e as threads de decodificação.
pub fn install(ctx: &Context, data_dir: &Path) {
    let s = Arc::new(Shared {
        ctx: ctx.clone(),
        dir: Mutex::new((data_dir.to_path_buf(), 0)),
        cache: Mutex::default(),
        queue: Mutex::default(),
        wake: Condvar::new(),
        originals: Mutex::default(),
        ready: Mutex::default(),
        used: Mutex::default(),
        last_gc: Mutex::new(0.0),
        bounds: Mutex::default(),
        amb: Mutex::default(),
        waited: Mutex::default(),
        shown: Mutex::default(),
    });
    // No navegador não há threads: a fila é processada a cada quadro (`gc` → `pump`).
    #[cfg(not(target_arch = "wasm32"))]
    for i in 0..WORKERS {
        let s = s.clone();
        std::thread::Builder::new().name(format!("tethys-img-{i}")).spawn(move || worker(&s)).expect("thread de imagens");
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("tethys_assets"), s.clone()));
    ctx.add_image_loader(Arc::new(AssetLoader(s)));
}

/// Pasta trocada ou sync terminado: reabre o banco e tenta de novo o que tinha falhado.
/// As imagens prontas continuam valendo (a URI é o conteúdo).
pub fn refresh(ctx: &Context, data_dir: &Path) {
    let Some(s) = shared(ctx) else { return };
    {
        let mut d = s.dir.lock().unwrap();
        d.0 = data_dir.to_path_buf();
        d.1 += 1;
    }
    s.cache.lock().unwrap().retain(|_, e| !matches!(e, Entry::Failed(_)));
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn worker(s: &Shared) {
    let mut conn: Option<(u64, rusqlite::Connection)> = None;
    loop {
        let uri = {
            let mut q = s.queue.lock().unwrap();
            loop {
                if let Some(u) = q.pop_front() {
                    break u;
                }
                q = s.wake.wait(q).unwrap();
            }
        };
        process(s, &mut conn, uri);
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static WEB_CONN: std::cell::RefCell<Option<(u64, rusqlite::Connection)>> = const { std::cell::RefCell::new(None) };
}

// Decodificações em andamento no navegador (limite para não pedir dezenas de uma vez).
#[cfg(target_arch = "wasm32")]
thread_local! {
    static WEB_INFLIGHT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(target_arch = "wasm32")]
const WEB_MAX_INFLIGHT: usize = 6;

/// Navegador (sem threads): a página só lê os bytes do banco e entrega ao navegador, que
/// decodifica e reduz fora da thread da página (`createImageBitmap`). Decodificar aqui em Rust
/// travava o quadro inteiro numa arte grande (PNG + Lanczos levam centenas de ms em wasm): era o
/// engasgo na entrada das fichas e na troca de tela.
#[cfg(target_arch = "wasm32")]
fn pump(s: &Arc<Shared>) {
    let t0 = js_sys::Date::now();
    WEB_CONN.with(|c| {
        let mut conn = c.borrow_mut();
        while js_sys::Date::now() - t0 < 4.0 && WEB_INFLIGHT.with(|n| n.get()) < WEB_MAX_INFLIGHT {
            let Some(uri) = s.queue.lock().unwrap().pop_front() else { break };
            web::start(s, &mut conn, uri);
        }
    });
    if !s.queue.lock().unwrap().is_empty() {
        s.ctx.request_repaint();
    }
}

/// Uma imagem do próprio app a caminho (ver [`light`]).
pub type Light = Arc<Mutex<Option<ColorImage>>>;

/// Abre fora da tela uma imagem opaca que vem com o app e a entrega como luz: alfa 0, que soma ao que
/// está atrás, e o preto some. `side` = o maior lado que interessa.
pub fn light(ctx: &Context, bytes: &'static [u8], side: u32) -> Light {
    let out = Light::default();
    let (slot, ctx) = (out.clone(), ctx.clone());
    let put = move |w: u32, h: u32, rgba: &[u8]| {
        let px = rgba.as_chunks::<4>().0.iter().map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], 0)).collect();
        *slot.lock().unwrap() = Some(ColorImage::new([w as usize, h as usize], px));
        ctx.request_repaint();
    };
    let here = move || -> Option<image::RgbaImage> {
        let img = image::load_from_memory(bytes).map_err(|e| crate::gpu::log_err(&e.to_string())).ok()?;
        Some(if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img }.to_rgba8())
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        if let Some(img) = here() {
            put(img.width(), img.height(), img.as_raw());
        }
    });
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        match web::decode(&crate::web::to_blob(bytes), Some((side, None))).await {
            Ok((w, h, rgba)) => put(w, h, &rgba),
            // O navegador não abriu: aqui mesmo, com um engasgo.
            Err(_) => {
                if let Some(img) = here() {
                    put(img.width(), img.height(), img.as_raw());
                }
            }
        }
    });
    out
}

/// Decodificação pelo navegador.
#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    fn err(e: wasm_bindgen::JsValue) -> String {
        e.as_string().unwrap_or_else(|| format!("{e:?}"))
    }

    /// Arquivo da imagem → RGBA não pré-multiplicado, já reduzido a `size` (largura e, sem altura,
    /// a proporcional).
    pub(super) async fn decode(image: &web_sys::Blob, size: Option<(u32, Option<u32>)>) -> Result<(u32, u32, Vec<u8>), String> {
        let opts = web_sys::ImageBitmapOptions::new();
        opts.set_premultiply_alpha(web_sys::PremultiplyAlpha::None);
        opts.set_color_space_conversion(web_sys::ColorSpaceConversion::None);
        if let Some((w, h)) = size {
            opts.set_resize_width(w);
            if let Some(h) = h {
                opts.set_resize_height(h);
            }
            opts.set_resize_quality(web_sys::ResizeQuality::High);
        }
        let window = web_sys::window().ok_or("sem window")?;
        let promise = window.create_image_bitmap_with_blob_and_image_bitmap_options(image, &opts).map_err(err)?;
        let bmp: web_sys::ImageBitmap = JsFuture::from(promise).await.map_err(err)?.dyn_into().map_err(err)?;
        let (w, h) = (bmp.width(), bmp.height());
        let canvas = web_sys::OffscreenCanvas::new(w, h).map_err(err)?;
        let ctx: web_sys::OffscreenCanvasRenderingContext2d = canvas.get_context("2d").map_err(err)?.ok_or("sem contexto 2d")?.dyn_into().map_err(|_| "contexto 2d inesperado".to_string())?;
        ctx.draw_image_with_image_bitmap(&bmp, 0.0, 0.0).map_err(err)?;
        bmp.close();
        let data = ctx.get_image_data(0.0, 0.0, w as f64, h as f64).map_err(err)?;
        Ok((w, h, data.data().0))
    }

    /// Um pedido da fila: aponta para a imagem, no pacote ou no banco, e o navegador lê e decodifica em
    /// segundo plano.
    /// Se o navegador falhar, cai na decodificação em Rust, como antes.
    pub(super) fn start(s: &Arc<Shared>, conn: &mut Option<(u64, rusqlite::Connection)>, uri: String) {
        let amb = uri.strip_prefix(AMB_JOB).map(str::to_owned);
        let sha = match &amb {
            Some(sha) => sha.clone(),
            None => match parse(&uri) {
                Some(p) => p.sha.to_owned(),
                None => return process(s, conn, uri),
            },
        };
        // Ambiente já calculado no banco: nem precisa da arte.
        if let Some(sha) = &amb {
            let stored = open_conn(s, conn).ok().and_then(|c| tethys_sync::db::read_ambience(c, sha).ok().flatten());
            if stored.is_some() {
                return process(s, conn, uri);
            }
        }
        let slot = open_conn(s, conn).ok().and_then(|c| tethys_sync::pack::find(c, &sha).ok().flatten());
        let image = match &slot {
            Some(slot) => crate::web::pack::slice(slot),
            None => open_conn(s, conn).ok().and_then(|c| tethys_sync::db::read_blob(c, &sha).ok().flatten()).map(|b| crate::web::to_blob(&b)),
        };
        let Some(image) = image else { return process(s, conn, uri) };
        let size = match &amb {
            // O ambiente só precisa de uma miniatura (o navegador já reduz).
            Some(_) => Some((AMB_W * 2, None)),
            None => parse(&uri).and_then(|p| {
                let px = p.px.filter(|px| *px < p.w.max(p.h))?;
                let k = px as f32 / p.w.max(p.h) as f32;
                Some((((p.w as f32 * k).round() as u32).max(1), Some(((p.h as f32 * k).round() as u32).max(1))))
            }),
        };
        WEB_INFLIGHT.with(|n| n.set(n.get() + 1));
        let s = s.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let out = decode(&image, size).await;
            WEB_INFLIGHT.with(|n| n.set(n.get().saturating_sub(1)));
            match (out, amb) {
                (Ok((w, h, rgba)), None) => {
                    s.bounds.lock().unwrap().entry(sha).or_insert_with(|| measure(w, h, rgba.as_chunks::<4>().0.iter().map(|p| p[3])));
                    let img = Arc::new(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba));
                    publish(&s, uri, Ok(img));
                }
                (Ok((w, h, rgba)), Some(sha)) => {
                    let e = match image::RgbaImage::from_raw(w, h, rgba) {
                        Some(img) => WEB_CONN.with(|c| match ambience_from(&s, &mut c.borrow_mut(), &sha, img) {
                            Ok(p) => AmbEntry::Ready(p),
                            Err(_) => AmbEntry::Failed,
                        }),
                        None => AmbEntry::Failed,
                    };
                    s.amb.lock().unwrap().insert(sha, e);
                    s.ctx.request_repaint();
                }
                // O navegador não abriu: o caminho antigo (síncrono) ainda resolve.
                (Err(_), _) => {
                    if let Some(slot) = &slot {
                        if let Ok(b) = crate::web::pack::bytes(slot).await {
                            let _ = keep_original(&s, &sha, &b);
                        }
                    }
                    WEB_CONN.with(|c| process(&s, &mut c.borrow_mut(), uri))
                }
            }
        });
    }
}

/// Um pedido da fila: decodifica (ou calcula o ambiente) e publica o resultado.
fn process(s: &Shared, conn: &mut Option<(u64, rusqlite::Connection)>, uri: String) {
    if let Some(sha) = uri.strip_prefix(AMB_JOB) {
        let e = match compute_ambience(s, conn, sha) {
            Ok(x) => AmbEntry::Ready(x),
            Err(_) => AmbEntry::Failed,
        };
        s.amb.lock().unwrap().insert(sha.to_owned(), e);
        s.ctx.request_repaint();
        return;
    }
    let result = decode(s, conn, &uri);
    publish(s, uri, result);
}

/// Guarda o resultado de uma decodificação (se ainda for esperada) e pede um quadro.
fn publish(s: &Shared, uri: String, result: Result<Arc<ColorImage>, String>) {
    let mut cache = s.cache.lock().unwrap();
    // Esquecida enquanto decodificava: descarta.
    if !matches!(cache.get(&uri), Some(Entry::Pending)) {
        return;
    }
    match result {
        Ok(img) => {
            if let Some(p) = parse(&uri) {
                s.ready.lock().unwrap().entry(p.sha.to_owned()).or_default().insert(p.px.unwrap_or(u32::MAX));
            }
            cache.insert(uri, Entry::Ready(img));
        }
        Err(e) => {
            cache.insert(uri, Entry::Failed(e));
        }
    }
    drop(cache);
    s.ctx.request_repaint();
}

fn decode(s: &Shared, conn: &mut Option<(u64, rusqlite::Connection)>, uri: &str) -> Result<Arc<ColorImage>, String> {
    let p = parse(uri).ok_or("URI de asset inválida")?;
    let orig = original(s, conn, p.sha)?;
    let (w, h) = orig.dimensions();
    let img = match p.px {
        Some(px) if px < w.max(h) => {
            let k = px as f32 / w.max(h) as f32;
            let (nw, nh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
            let mut out = image::imageops::resize(orig.as_ref(), nw, nh, image::imageops::FilterType::Lanczos3);
            // Lanczos pode passar da borda: em pré-multiplicado, cor nunca maior que o alfa.
            for px in out.pixels_mut() {
                let a = px[3];
                px[0] = px[0].min(a);
                px[1] = px[1].min(a);
                px[2] = px[2].min(a);
            }
            out
        }
        _ => orig.as_ref().clone(),
    };
    let size = [img.width() as usize, img.height() as usize];
    Ok(Arc::new(ColorImage::from_rgba_premultiplied(size, img.as_raw())))
}

/// Original decodificado e pré-multiplicado (do cache ou do banco).
fn original(s: &Shared, conn: &mut Option<(u64, rusqlite::Connection)>, sha: &str) -> Result<Arc<image::RgbaImage>, String> {
    {
        let mut o = s.originals.lock().unwrap();
        if let Some(i) = o.iter().position(|(k, _)| k == sha) {
            let hit = o.remove(i);
            let img = hit.1.clone();
            o.push(hit);
            return Ok(img);
        }
    }
    let c = open_conn(s, conn)?;
    let bytes = tethys_sync::db::read_blob(c, sha).map_err(|e| format!("{e:#}"))?.ok_or("asset fora do banco")?;
    keep_original(s, sha, &bytes)
}

/// Decodifica o original e o deixa à mão para outros tamanhos.
fn keep_original(s: &Shared, sha: &str, bytes: &[u8]) -> Result<Arc<image::RgbaImage>, String> {
    let mut img = image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8();
    for px in img.pixels_mut() {
        let a = px[3] as u16;
        for c in 0..3 {
            px[c] = ((px[c] as u16 * a + 127) / 255) as u8;
        }
    }
    s.bounds.lock().unwrap().insert(sha.to_owned(), measure(img.width(), img.height(), img.pixels().map(|p| p[3])));
    let img = Arc::new(img);
    let mut o = s.originals.lock().unwrap();
    o.push((sha.to_owned(), img.clone()));
    let mut total: usize = o.iter().map(|(_, i)| i.as_raw().len()).sum();
    while total > ORIGINALS_BUDGET && o.len() > 1 {
        total -= o.remove(0).1.as_raw().len();
    }
    Ok(img)
}

impl ImageLoader for AssetLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::AssetLoader")
    }

    fn load(&self, _ctx: &Context, uri: &str, _hint: SizeHint) -> ImageLoadResult {
        if !uri.starts_with(SCHEME) {
            return Err(LoadError::NotSupported);
        }
        if uri == MISSING {
            return Err(LoadError::Loading("sem imagem no banco".into()));
        }
        let mut cache = self.0.cache.lock().unwrap();
        match cache.get(uri) {
            // A textura fica no cache do egui; a cópia em CPU não é mais necessária.
            Some(Entry::Ready(_)) => match cache.remove(uri) {
                Some(Entry::Ready(image)) => Ok(ImagePoll::Ready { image }),
                _ => unreachable!(),
            },
            Some(Entry::Pending) => Ok(ImagePoll::Pending { size: original_size(uri) }),
            Some(Entry::Failed(e)) => Err(LoadError::Loading(e.clone())),
            None => {
                cache.insert(uri.to_owned(), Entry::Pending);
                drop(cache);
                self.0.queue.lock().unwrap().push_back(uri.to_owned());
                self.0.wake.notify_one();
                #[cfg(target_arch = "wasm32")]
                self.0.ctx.request_repaint();
                Ok(ImagePoll::Pending { size: original_size(uri) })
            }
        }
    }

    /// Só a cópia em CPU: a textura pode seguir viva no cache do egui (`reduce_texture_memory`).
    /// Quem tira uma faixa do conjunto `ready` é o `gc`, junto com a textura.
    fn forget(&self, uri: &str) {
        self.0.cache.lock().unwrap().remove(uri);
    }

    fn forget_all(&self) {
        self.0.cache.lock().unwrap().clear();
        self.0.ready.lock().unwrap().clear();
        self.0.originals.lock().unwrap().clear();
        self.0.amb.lock().unwrap().retain(|_, e| matches!(e, AmbEntry::Pending));
    }

    fn byte_size(&self) -> usize {
        let cache = self.0.cache.lock().unwrap();
        let ready: usize = cache.values().map(|e| if let Entry::Ready(i) = e { i.pixels().len() * 4 } else { 0 }).sum();
        ready + self.0.originals.lock().unwrap().iter().map(|(_, i)| i.as_raw().len()).sum::<usize>()
    }

    fn has_pending(&self) -> bool {
        self.0.cache.lock().unwrap().values().any(|e| matches!(e, Entry::Pending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corte_da_fonte_e_visto_so_onde_existe() {
        let see = |f: fn(u32, u32) -> bool| measure(20, 20, (0..400).map(move |i| if f(i % 20, i / 20) { 255 } else { 0 }));
        // Uma lâmina que sai pelo pé da imagem.
        let blade = see(|x, y| (8..12).contains(&x) && y > 3);
        assert_eq!(blade.cut, [false, false, false, true]);
        assert_eq!(blade.bounds, Rect::from_min_max(pos2(0.4, 0.2), pos2(0.6, 1.0)));
        // Objeto inteiro dentro da tela, e arte que já nasceu quadrada: nada a dissolver.
        assert_eq!(see(|x, y| (5..15).contains(&x) && (5..15).contains(&y)).cut, [false; 4]);
        assert_eq!(see(|_, _| true).cut, [false; 4]);
    }

    #[test]
    fn busto_cortado_reto_enche_o_circulo_e_objeto_solto_cabe_nele() {
        let see = |f: fn(u32, u32) -> bool| measure(20, 20, (0..400).map(move |i| if f(i % 20, i / 20) { 255 } else { 0 }));
        // Cabeça no meio e ombros de ponta a ponta no pé, com folga em cima.
        let bust = see(|x, y| y >= 15 || (y >= 3 && (6..14).contains(&x)));
        assert!(bust.square && !blade().square);
        fn blade() -> Content {
            measure(20, 20, (0..400).map(|i| if (i % 20 + i / 20) == 19 && (3..17).contains(&(i % 20)) { 255 } else { 0 }))
        }
        // Na diagonal, a ponta fica tão longe quanto o canto; num disco, à meia largura.
        assert!((blade().reach - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01, "{}", blade().reach);
        let disc = see(|x, y| (x as f32 - 9.5).hypot(y as f32 - 9.5) < 7.0);
        assert!(disc.reach < 0.56, "{}", disc.reach);
    }

    #[test]
    fn paleta_segue_a_arte() {
        // 70% azul vivo, 30% laranja: dominante azul, secundária laranja, sombra escura.
        let img = image::RgbaImage::from_fn(100, 10, |x, _| if x < 70 { image::Rgba([30, 80, 230, 255]) } else { image::Rgba([240, 140, 30, 255]) });
        let [dom, sec, acc, shadow] = palette_of(&img);
        assert!(dom.b() > dom.r() && dom.b() > 180, "dominante azul: {dom:?}");
        assert!(sec.r() > sec.b(), "secundária laranja: {sec:?}");
        assert!(acc.r().max(acc.g()).max(acc.b()) >= 200, "destaque avivado: {acc:?}");
        assert!(shadow.r().max(shadow.g()).max(shadow.b()) < 60, "sombra escura: {shadow:?}");
        // Cinza puro: sem faixa viva, nada de cor inventada.
        let gray = image::RgbaImage::from_pixel(8, 8, image::Rgba([120, 120, 120, 255]));
        let [g0, ..] = palette_of(&gray);
        assert_eq!((g0.r(), g0.g()), (g0.g(), g0.b()));
    }
}
