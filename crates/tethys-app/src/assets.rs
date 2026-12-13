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
    let trim = if fit == Fit::Trim { content_bounds(ctx, uri) } else { None };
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
            let content = img * uv.size();
            let s = scale_for(content, rect.size(), fit);
            (Rect::from_center_size(rect.center(), content * s), uv)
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
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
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
    /// Caixa do conteúdo visível (alfa > `TRIM_ALPHA`) de cada original, em UV 0–1, por sha256.
    /// Artes de arma vêm numa tela grande e quase toda transparente, com a arma num canto:
    /// `Fit::Trim` centraliza e escala o conteúdo, não a tela.
    bounds: Mutex<HashMap<String, Rect>>,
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
    use image::ImageEncoder;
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
            let (w, h) = orig.dimensions();
            let th = ((h as f32 / w.max(1) as f32) * AMB_W as f32).round().max(1.0) as u32;
            let small = image::imageops::thumbnail(orig.as_ref(), AMB_W, th);
            let soft = image::imageops::blur(&small, 1.4);
            let palette = palette_of(&small);
            let colors: Vec<u8> = palette.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
            let mut png = vec![];
            if image::codecs::png::PngEncoder::new(&mut png).write_image(soft.as_raw(), soft.width(), soft.height(), image::ExtendedColorType::Rgba8).is_ok() {
                if let Ok(c) = open_conn(s, conn) {
                    let _ = tethys_sync::db::write_ambience(c, sha, &colors, &png);
                }
            }
            palette
        }
    };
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

/// Caixa (UV 0–1) dos pixels com alfa > `TRIM_ALPHA`. Imagem toda transparente → a imagem inteira.
fn alpha_bounds(img: &image::RgbaImage) -> Rect {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > TRIM_ALPHA {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    Rect::from_min_max(pos2(x0 as f32 / w as f32, y0 as f32 / h as f32), pos2(x1 as f32 / w as f32, y1 as f32 / h as f32))
}

/// Caixa do conteúdo visível de `uri` (UV), se o original já foi decodificado.
pub fn content_bounds(ctx: &Context, uri: &str) -> Option<Rect> {
    let p = parse(base(uri))?;
    shared(ctx)?.bounds.lock().unwrap().get(p.sha).copied()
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

/// Navegador (sem threads): decodifica na própria página, até ~8 ms por quadro.
#[cfg(target_arch = "wasm32")]
fn pump(s: &Shared) {
    let t0 = js_sys::Date::now();
    WEB_CONN.with(|c| {
        let mut conn = c.borrow_mut();
        while js_sys::Date::now() - t0 < 8.0 {
            let Some(uri) = s.queue.lock().unwrap().pop_front() else { break };
            process(s, &mut conn, uri);
        }
    });
    if !s.queue.lock().unwrap().is_empty() {
        s.ctx.request_repaint();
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
    let mut img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgba8();
    for px in img.pixels_mut() {
        let a = px[3] as u16;
        for c in 0..3 {
            px[c] = ((px[c] as u16 * a + 127) / 255) as u8;
        }
    }
    s.bounds.lock().unwrap().insert(sha.to_owned(), alpha_bounds(&img));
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
