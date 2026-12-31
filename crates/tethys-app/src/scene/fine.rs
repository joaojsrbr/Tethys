//! A folha original de uma cena, por cima da reduzida. Só no desktop.
//!
//! A Encore publica a folha de imagem com um sétimo dos pixels que o jogo tem, e numa janela grande a cena
//! fica borrada. O repositório `Yumeo0/wuwa-assets` tem a original (8192 × 4096, de 18 a 43 MB). Ela só
//! é buscada quando a cena está grande na tela e a pessoa parou nela, uma por vez, e a da Encore continua
//! à vista até a troca. Se algo falhar, nada muda na tela.
//!
//! O que se guarda em `scenes/` é a folha já no tamanho de uso ([`SIZE`]), sem perda.

use super::cast::{Role, PORTRAIT};
use super::load::{disk, Fine, Loaded, Sheet};
use anyhow::Context as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tethys_sync::http::{native::Reqwest, Http};

const SOURCE: &str = "https://raw.githubusercontent.com/Yumeo0/wuwa-assets/master/UI/UIResources/";
/// Como a folha é publicada, e como fica na placa: três quartos. Cheia, seriam 134 MB por cena.
const ORIGINAL: [u32; 2] = [8192, 4096];
pub const SIZE: [u32; 2] = [6144, 3072];
/// Quanto a cena fica em uso antes de valer o download: quem folheia as fichas não baixa nada.
const LINGER: Duration = Duration::from_secs(2);
/// Espera antes de tentar de novo depois de uma falha.
const RETRY: Duration = Duration::from_secs(600);
const TOO_BIG: usize = 64 << 20;

static ON: AtomicBool = AtomicBool::new(true);
static BUSY: AtomicBool = AtomicBool::new(false);
/// O maior lado que a placa aceita (0 = ainda não se sabe).
static ROOM: AtomicU32 = AtomicU32::new(0);

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn set_on(v: bool) {
    ON.store(v, Ordering::Relaxed);
}

pub fn set_room(side: u32) {
    ROOM.store(side, Ordering::Relaxed);
}

/// Pede a folha original de `role`. Chame a cada quadro em que a cena está grande na tela.
pub fn want(ctx: &egui::Context, role: &'static Role, loaded: &Arc<Loaded>) {
    if !on() || role.id & PORTRAIT != 0 || ROOM.load(Ordering::Relaxed) < SIZE[0] {
        return;
    }
    let Ok(mut fine) = loaded.fine.lock() else { return };
    let due = match &*fine {
        Fine::None => {
            // A que já está guardada não precisa esperar.
            let saved = disk::dir().is_ok_and(|d| d.join(name(role)).exists());
            let due = Instant::now() + if saved { Duration::ZERO } else { LINGER };
            *fine = Fine::Due(due);
            due
        }
        Fine::Due(t) => *t,
        Fine::Working | Fine::Ready(_) | Fine::Shown(_) => return,
    };
    let wait = due.saturating_duration_since(Instant::now());
    if !wait.is_zero() {
        ctx.request_repaint_after(wait);
        return;
    }
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    *fine = Fine::Working;
    drop(fine);
    // Quem sai antes de a folha chegar solta a cena; o arquivo fica guardado para a volta.
    let (ctx, loaded) = (ctx.clone(), Arc::downgrade(loaded));
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(|| fetch(role)).unwrap_or_else(|_| Err(anyhow::anyhow!("a imagem não pôde ser lida")));
        BUSY.store(false, Ordering::Relaxed);
        let next = match r {
            Ok(sheet) => Fine::Ready(sheet),
            Err(e) => {
                eprintln!("[cena] {} em alta: {e:#} (fica a reduzida)", role.file);
                Fine::Due(Instant::now() + RETRY)
            }
        };
        if let Some(l) = loaded.upgrade() {
            if let Ok(mut f) = l.fine.lock() {
                *f = next;
            }
        }
        ctx.request_repaint();
    });
}

fn name(role: &Role) -> String {
    format!("{}.alta.webp", stem(role))
}

fn stem(role: &Role) -> &str {
    role.file.rsplit('/').next().unwrap_or("cena")
}

fn fetch(role: &Role) -> anyhow::Result<Sheet> {
    let dir = disk::dir()?;
    let path = dir.join(name(role));
    if let Ok(s) = saved(&path) {
        return Ok(s);
    }
    let http = Reqwest::patient(900)?;
    let url = |ext: &str| format!("{SOURCE}{}{}.{ext}", role.dir(), role.file);
    // As duas fontes extraem o jogo em dias diferentes: se o recorte não é o mesmo, a folha não serve.
    let theirs = http.get(&url("atlas"), &[])?;
    let ours = std::fs::read(dir.join(format!("{}.atlas", stem(role)))).context("sem o recorte da cena")?;
    anyhow::ensure!(same_cut(&ours, &theirs), "o recorte da folha original é outro");
    let png = http.get(&url("png"), &[])?;
    anyhow::ensure!(png.len() <= TOO_BIG, "arquivo grande demais ({} bytes)", png.len());
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(&png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(ORIGINAL[0]), Some(ORIGINAL[1]));
    r.limits(limits);
    let mut img = r.decode()?.into_rgba8();
    drop(png);
    anyhow::ensure!(img.dimensions() == ORIGINAL.into(), "tamanho inesperado ({} × {})", img.width(), img.height());
    disk::premultiply(&mut img);
    let rgba = three_quarters(&img, ORIGINAL[0] as usize);
    drop(img);
    if let Err(e) = keep(&path, &rgba) {
        eprintln!("[cena] não deu para guardar {} em alta: {e:#}", role.file);
    }
    Ok(Sheet { size: SIZE, rgba })
}

/// A folha guardada já está no tamanho e com a cor multiplicada.
fn saved(path: &Path) -> anyhow::Result<Sheet> {
    let img = disk::page(&std::fs::read(path)?)?;
    anyhow::ensure!(img.dimensions() == SIZE.into(), "tamanho inesperado");
    Ok(Sheet { size: SIZE, rgba: img.into_raw() })
}

fn keep(path: &Path, rgba: &[u8]) -> anyhow::Result<()> {
    let mut out = vec![];
    image::codecs::webp::WebPEncoder::new_lossless(&mut out).encode(rgba, SIZE[0], SIZE[1], image::ExtendedColorType::Rgba8)?;
    Ok(disk::replace(path, &out)?)
}

/// O mesmo recorte, a menos do nome da imagem (uma fonte publica `.webp`, a outra `.png`).
fn same_cut(a: &[u8], b: &[u8]) -> bool {
    let lines = |x: &[u8]| -> Vec<String> {
        let image = |l: &&str| ![".png", ".webp"].iter().any(|e| l.ends_with(e));
        String::from_utf8_lossy(x).lines().map(str::trim).filter(|l| !l.is_empty()).filter(image).map(str::to_owned).collect()
    };
    let (a, b) = (lines(a), lines(b));
    !a.is_empty() && a == b
}

/// Reduz a imagem RGBA de largura `w` para três quartos em cada direção: cada 4 × 4 vira 3 × 3, pesando
/// pela área. Feito à mão porque o redutor da `image` gasta 400 MB no meio do caminho com esta folha.
fn three_quarters(src: &[u8], w: usize) -> Vec<u8> {
    // O peso, em quartos, dos dois pixels que cada um dos três de saída cobre.
    const PART: [[(usize, u32); 2]; 3] = [[(0, 3), (1, 1)], [(1, 2), (2, 2)], [(2, 1), (3, 3)]];
    let line = w * 4;
    let mut out = Vec::with_capacity(src.len() / 16 * 9);
    for rows in src.chunks_exact(line * 4) {
        for up in PART {
            for x in (0..w / 4).map(|x| x * 16) {
                for across in PART {
                    for c in 0..4 {
                        let mut sum = 8;
                        for (dy, wy) in up {
                            for (dx, wx) in across {
                                sum += rows[dy * line + x + dx * 4 + c] as u32 * wy * wx;
                            }
                        }
                        out.push((sum / 16) as u8);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reducao_guarda_a_cor_e_o_lugar() {
        let (w, h) = (8, 4);
        // Cor lisa continua a mesma, e um degrau continua onde estava.
        let flat = three_quarters(&[200, 100, 50, 255].repeat(w * h), w);
        assert_eq!(flat, [200, 100, 50, 255].repeat(6 * 3));
        let half: Vec<u8> = (0..w * h).flat_map(|i| [if i % w < 4 { 0 } else { 255 }; 4]).collect();
        let small = three_quarters(&half, w);
        assert!((0..6 * 3).all(|i| small[i * 4] == if i % 6 < 3 { 0 } else { 255 }), "{small:?}");
    }

    #[test]
    fn so_serve_a_folha_com_o_mesmo_recorte() {
        let ours = b"c_xin_01.webp\nsize:8192,4096\nfilter:Linear,Linear\npma:false\nbraco\nbounds:2,2,100,200\n";
        let theirs = b"\r\nc_xin_01.png\r\nsize:8192,4096\r\nfilter:Linear,Linear\r\npma:false\r\nbraco\r\nbounds:2,2,100,200\r\n";
        assert!(same_cut(ours, theirs));
        assert!(!same_cut(ours, b"c_xin_01.png\nsize:8192,4096\nfilter:Linear,Linear\npma:false\nbraco\nbounds:9,2,100,200\n"));
        assert!(!same_cut(b"", b""));
    }

    /// O caminho inteiro na placa de vídeo, com uma janela que não aparece: a cena com a folha reduzida, a
    /// original chegando e entrando. Usa a rede e baixa até 43 MB por pessoa, então só roda a pedido:
    ///
    /// `TETHYS_ALTA=<pasta de teste> TETHYS_ALTA_QUEM=1311 cargo test -p tethys-app a_original_entra -- --ignored --nocapture`
    ///
    /// Deixa `<pessoa>-antes.png` e `<pessoa>-depois.png` na pasta. Com `TETHYS_ALTA_SEM_REDE=1` (e a rede
    /// cortada por `HTTPS_PROXY`), confere que a cena continua na tela.
    #[cfg(windows)]
    #[test]
    #[ignore = "usa a rede e a placa de vídeo"]
    fn a_original_entra_no_lugar_da_reduzida() {
        use winit::platform::windows::EventLoopBuilderExtWindows as _;
        let dir = std::path::PathBuf::from(std::env::var("TETHYS_ALTA").expect("TETHYS_ALTA"));
        let who: Vec<u32> = std::env::var("TETHYS_ALTA_QUEM").unwrap_or("1311".into()).split(',').map(|x| x.parse().unwrap()).collect();
        let offline = std::env::var("TETHYS_ALTA_SEM_REDE").is_ok();
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_visible(false).with_active(false),
            event_loop_builder: Some(Box::new(|b| {
                b.with_any_thread(true);
            })),
            ..Default::default()
        };
        let done = Arc::new(AtomicBool::new(false));
        let end = done.clone();
        let _ = eframe::run_native(
            "tethys-teste",
            options,
            Box::new(move |cc| {
                let gl = cc.gl.clone().ok_or("sem placa")?;
                for id in who {
                    unsafe { swap_on_gpu(&gl, &dir, id, offline) };
                }
                end.store(true, Ordering::Relaxed);
                Err("fim".into())
            }),
        );
        assert!(done.load(Ordering::Relaxed), "não chegou ao fim");
    }

    #[cfg(windows)]
    unsafe fn swap_on_gpu(gl: &eframe::glow::Context, dir: &Path, id: u32, offline: bool) {
        use super::super::{draw, load, Screen, Shot, Take};
        use crate::gpu::Canvas;
        use eframe::glow::{self, HasContext as _};
        use egui::{pos2, vec2, Rect};
        load::set_dir(dir);
        let ctx = egui::Context::default();
        let role = super::super::cast::role(id).unwrap();
        let t0 = Instant::now();
        let loaded = loop {
            assert!(!load::failed(id) && t0.elapsed().as_secs() < 90, "a cena não veio");
            match load::want(&ctx, role) {
                Some(l) => break l,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        println!("{id}: cena reduzida em {:.2} s", t0.elapsed().as_secs_f32());
        let size = [1600, 1200];
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32));
        let take = Take { screen: Screen::Live, role, loaded: loaded.clone(), rect, shot: Shot::full(rect, pos2(800.0, 420.0), 1200.0), t: 1.0, alpha: 1.0 };
        let info = egui::PaintCallbackInfo { viewport: rect, clip_rect: rect, pixels_per_point: 1.0, screen_size_px: size.map(|v| v as u32) };
        let canvas = unsafe { Canvas::new(gl, size) }.unwrap();
        // Um quadro, com a placa esperada até o fim: quanto ele custa.
        let frame = || unsafe {
            let t = Instant::now();
            draw::render(gl, &info, Some(canvas.fbo), &take).unwrap();
            gl.finish();
            assert_eq!(gl.get_error(), glow::NO_ERROR);
            t.elapsed().as_secs_f32() * 1e3
        };
        let photo = |name: &str| unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(canvas.fbo));
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear(glow::COLOR_BUFFER_BIT);
            frame();
            let mut px = vec![0u8; (size[0] * size[1] * 4) as usize];
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(canvas.fbo));
            gl.read_pixels(0, 0, size[0], size[1], glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            let img = image::imageops::flip_vertical(&image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, px).unwrap());
            img.save(dir.join(format!("{id}-{name}.png"))).unwrap();
            img
        };
        while !loaded.on_gpu() {
            frame();
        }
        let before = photo("antes");
        let calm = (0..20).map(|_| frame()).sum::<f32>() / 20.0;

        let t0 = Instant::now();
        let (mut worst, mut rising) = (0.0f32, 0);
        loop {
            want(&ctx, role, &loaded);
            let ready = matches!(&*loaded.fine.lock().unwrap(), Fine::Ready(_));
            let ms = frame();
            if ready {
                rising += 1;
                worst = worst.max(ms);
            }
            match &*loaded.fine.lock().unwrap() {
                Fine::Shown(t) if t.elapsed().as_secs_f32() > draw::SWAP * 1.5 => break,
                Fine::Due(_) if t0.elapsed() > LINGER + Duration::from_secs(1) => break,
                _ => {}
            }
            assert!(t0.elapsed().as_secs() < 300, "a original não veio");
            std::thread::sleep(Duration::from_millis(4));
        }
        let took = t0.elapsed().as_secs_f32();
        let after = photo("depois");
        let calm2 = (0..20).map(|_| frame()).sum::<f32>() / 20.0;
        let shown = matches!(&*loaded.fine.lock().unwrap(), Fine::Shown(_));
        println!("{id}: original na tela: {shown}, {took:.1} s depois; subiu em {rising} quadros, o pior com {worst:.1} ms; quadro parado {calm:.2} → {calm2:.2} ms");
        assert_eq!(shown, !offline);
        // A mesma cena, no mesmo lugar: só o detalhe muda.
        let mean = |i: &image::RgbaImage| i.pixels().map(|p| p.0[..3].iter().map(|c| *c as f64).sum::<f64>()).sum::<f64>() / i.pixels().len() as f64 / 3.0;
        let gap = before.pixels().zip(after.pixels()).map(|(a, b)| (0..3).map(|c| a.0[c].abs_diff(b.0[c]) as f64).sum::<f64>()).sum::<f64>() / before.pixels().len() as f64 / 3.0;
        println!("{id}: brilho médio {:.2} → {:.2}; diferença média por pixel {gap:.2}; detalhe {:.2} → {:.2}", mean(&before), mean(&after), detail(&before), detail(&after));
        assert!((mean(&before) - mean(&after)).abs() < 2.0 && mean(&before) > 1.0);
        unsafe { canvas.free(gl) };
    }

    /// Quanto um pixel difere, em média, dos vizinhos da direita e de baixo.
    #[cfg(windows)]
    fn detail(i: &image::RgbaImage) -> f64 {
        let (w, h) = i.dimensions();
        let at = |x, y| i.get_pixel(x, y).0[1] as f64;
        let mut sum = 0.0;
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                sum += (at(x, y) - at(x + 1, y)).abs() + (at(x, y) - at(x, y + 1)).abs();
            }
        }
        sum / ((w - 1) * (h - 1)) as f64
    }
}
