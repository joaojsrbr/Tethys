//! Os arquivos de uma cena, do disco (ou da rede, na primeira vez) até a memória.
//!
//! Só se baixa a cena de quem a pessoa abriu, e uma vez: no desktop ela fica em `scenes/`, na pasta do
//! app; na web, no cache do navegador. São o esqueleto, o mapa do recorte e a folha de imagem (de 1 a
//! 9 MB no total). Alguns retratos têm duas folhas: elas viram uma só, empilhadas.
//!
//! Sem rede, ou com arquivo que não abre, a cena fica como `Failed` e a tela usa o fundo de sempre. Depois
//! de [`RETRY`] segundos, abrir a ficha de novo tenta outra vez.

use super::cast::Role;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tethys_scene::Scene;
use web_time::Instant;

const SOURCE: &str = "/resource/Data/Game/Aki/UI/UIResources/";
/// Espera (s) antes de tentar de novo depois de uma falha.
const RETRY: f32 = 30.0;
/// Cenas baixando ao mesmo tempo: quem passa rápido por várias fichas não enche a fila.
const AT_ONCE: usize = 2;
/// Lado maior da folha de imagem na placa. Duas cenas publicam o dobro disso, sem ganho na tela.
pub const SHEET_MAX: u32 = 4096;

pub enum State {
    Loading,
    Ready(Arc<Loaded>),
    Failed(Instant),
}

pub struct Loaded {
    pub scene: Scene,
    /// A animação de repouso e a duração do laço dela (s).
    pub idle: usize,
    pub period: f32,
    /// A folha de imagem, até ir para a placa.
    pub sheet: Mutex<Option<Sheet>>,
    on_gpu: AtomicBool,
    /// A folha original, que troca a reduzida quando chega (`fine`, só no desktop).
    pub fine: Mutex<Fine>,
}

/// Em que pé está a folha original de uma cena.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Fine {
    None,
    /// Vale a pena pedir a partir deste instante.
    Due(Instant),
    Working,
    /// Na memória, a caminho da placa.
    Ready(Sheet),
    /// Na tela desde este instante.
    Shown(Instant),
}

impl Loaded {
    /// A folha já está inteira na placa: a cena pode aparecer.
    pub fn on_gpu(&self) -> bool {
        self.on_gpu.load(Ordering::Relaxed)
    }

    pub fn sent(&self) {
        self.on_gpu.store(true, Ordering::Relaxed);
    }
}

/// A folha pronta para a placa: RGBA com a cor já multiplicada pela opacidade.
#[cfg(not(target_arch = "wasm32"))]
pub struct Sheet {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// Na web a imagem fica com o navegador, que a manda direto para a placa ([`with_bitmap`]).
#[cfg(target_arch = "wasm32")]
pub struct Sheet {
    pub size: [u32; 2],
}

fn all() -> &'static Mutex<HashMap<u32, State>> {
    static ALL: OnceLock<Mutex<HashMap<u32, State>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

/// A cena de `role`, pedindo os arquivos se ainda não estiverem aqui.
pub fn want(ctx: &egui::Context, role: &'static Role) -> Option<Arc<Loaded>> {
    let mut m = all().lock().ok()?;
    match m.get(&role.id) {
        Some(State::Ready(l)) => return Some(l.clone()),
        Some(State::Loading) => return None,
        Some(State::Failed(t)) if t.elapsed().as_secs_f32() < RETRY => return None,
        _ => {}
    }
    if m.values().filter(|s| matches!(s, State::Loading)).count() < AT_ONCE {
        m.insert(role.id, State::Loading);
        drop(m);
        start(ctx.clone(), role);
    }
    None
}

/// A última tentativa falhou há pouco.
pub fn failed(id: u32) -> bool {
    all().lock().is_ok_and(|m| matches!(m.get(&id), Some(State::Failed(t)) if t.elapsed().as_secs_f32() < RETRY))
}

/// A cena já está na memória ou no disco: abre logo, sem rede.
pub fn near(role: &Role) -> bool {
    all().lock().is_ok_and(|m| matches!(m.get(&role.id), Some(State::Ready(_)))) || stored(role)
}

pub fn forget(id: u32) {
    if let Ok(mut m) = all().lock() {
        if matches!(m.get(&id), Some(State::Ready(_))) {
            m.remove(&id);
        }
    }
    #[cfg(target_arch = "wasm32")]
    BITMAPS.with(|b| b.borrow_mut().remove(&id));
}

fn finish(ctx: &egui::Context, role: &Role, r: anyhow::Result<Loaded>) {
    let state = match r {
        Ok(l) => State::Ready(Arc::new(l)),
        Err(e) => {
            let msg = format!("[cena] {}: {e:#} (fica o fundo de sempre)", role.file);
            #[cfg(target_arch = "wasm32")]
            web_sys::console::warn_1(&msg.into());
            #[cfg(not(target_arch = "wasm32"))]
            eprintln!("{msg}");
            State::Failed(Instant::now())
        }
    };
    if let Ok(mut m) = all().lock() {
        m.insert(role.id, state);
    }
    ctx.request_repaint();
}

fn open(skel: &[u8], atlas: &str, sheet: Sheet) -> anyhow::Result<Loaded> {
    let scene = Scene::parse(skel, atlas)?;
    // Quem tem apresentação própria guarda o repouso em `idle1`; `animation` devolve a primeira quando
    // o nome não existe.
    let idle = scene.animation_named("idle1").or(scene.animation_named("idle")).unwrap_or(0);
    let period = scene.duration(idle).max(0.1);
    Ok(Loaded { scene, idle, period, sheet: Mutex::new(Some(sheet)), on_gpu: AtomicBool::new(false), fine: Mutex::new(Fine::None) })
}

// ---------------------------------------------------------------------------
// Desktop
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
pub(super) mod disk {
    use super::*;
    use anyhow::Context as _;
    use std::path::{Path, PathBuf};
    use tethys_sync::http::{native::Reqwest, Http};

    static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
    /// Um arquivo maior que isso não é uma cena.
    const TOO_BIG: usize = 48 << 20;

    pub fn set_dir(data: &Path) {
        if let Ok(mut d) = DIR.lock() {
            *d = Some(data.join("scenes"));
        }
    }

    pub fn dir() -> anyhow::Result<PathBuf> {
        DIR.lock().ok().and_then(|d| d.clone()).context("pasta do app desconhecida")
    }

    pub fn stored(role: &Role) -> bool {
        let stem = role.file.rsplit('/').next().unwrap_or("cena");
        dir().is_ok_and(|d| d.join(format!("{stem}.skel")).is_file())
    }

    pub fn start(ctx: egui::Context, role: &'static Role) {
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| load(role)).unwrap_or_else(|_| Err(anyhow::anyhow!("o arquivo não pôde ser lido")));
            finish(&ctx, role, r);
        });
    }

    fn load(role: &Role) -> anyhow::Result<Loaded> {
        let dir = dir()?;
        let from_disk = files(role, |name| Ok(std::fs::read(dir.join(name))?)).and_then(|f| decode(&f));
        if let Ok(l) = from_disk {
            return Ok(l);
        }
        let http = Reqwest::patient(120)?;
        let (folder, _) = role.file.rsplit_once('/').unwrap_or(("", role.file));
        let got = files(role, |name| {
            let b = http.get(&format!("{}{SOURCE}{}{folder}/{name}", tethys_sync::encore::BASE_URL, role.dir()), &[])?;
            anyhow::ensure!(b.len() <= TOO_BIG, "arquivo grande demais ({} bytes)", b.len());
            Ok(b)
        })?;
        // Só guarda o que abriu.
        let loaded = decode(&got)?;
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| got.iter().try_for_each(|(name, b)| replace(&dir.join(name), b))) {
            eprintln!("[cena] não deu para guardar {}: {e}", role.file);
        }
        Ok(loaded)
    }

    /// Os arquivos de uma cena, com o nome de cada um: esqueleto, mapa do recorte e as folhas de imagem. A
    /// primeira folha tem o nome da cena; as outras, se houver, o mapa diz quais são.
    fn files(role: &Role, get: impl Fn(&str) -> anyhow::Result<Vec<u8>> + Sync) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
        let stem = role.file.rsplit('/').next().unwrap_or("cena");
        let get = |name: String| get(&name).map(|b| (name, b));
        let mut out = std::thread::scope(|s| {
            let jobs = ["skel", "atlas", "webp"].map(|e| s.spawn(move || get(format!("{stem}.{e}"))));
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a leitura falhou")))).collect::<anyhow::Result<Vec<_>>>()
        })?;
        for page in tethys_scene::pages(std::str::from_utf8(&out[1].1)?)?.iter().skip(1) {
            let page = page.rsplit_once('.').map_or(page.as_str(), |(n, _)| n);
            // O nome vem de fora e vira nome de arquivo: só letras, números, `_` e `-`.
            anyhow::ensure!(!page.is_empty() && page.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')), "nome de folha inesperado");
            out.push(get(format!("{page}.webp"))?);
        }
        Ok(out)
    }

    /// Grava ao lado e troca: uma queda no meio não deixa um arquivo pela metade.
    pub fn replace(path: &Path, b: &[u8]) -> std::io::Result<()> {
        let part = path.with_extension("part");
        std::fs::write(&part, b)?;
        std::fs::rename(&part, path)
    }

    /// A cor multiplicada pela opacidade, como a placa espera.
    pub fn premultiply(img: &mut image::RgbaImage) {
        for p in img.pixels_mut() {
            let a = p.0[3] as u16;
            for c in &mut p.0[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }

    pub fn page(webp: &[u8]) -> anyhow::Result<image::RgbaImage> {
        let mut r = image::ImageReader::with_format(std::io::Cursor::new(webp), image::ImageFormat::WebP);
        let mut limits = image::Limits::default();
        (limits.max_image_width, limits.max_image_height) = (Some(8192), Some(8192));
        r.limits(limits);
        Ok(r.decode()?.into_rgba8())
    }

    fn decode(files: &[(String, Vec<u8>)]) -> anyhow::Result<Loaded> {
        let [(_, skel), (_, atlas), (_, first), rest @ ..] = files else { anyhow::bail!("faltam arquivos") };
        let mut img = page(first)?;
        for (_, webp) in rest {
            let below = page(webp)?;
            anyhow::ensure!(below.width() == img.width() && img.height() + below.height() <= 16_384, "as folhas não se encaixam");
            // Linha a linha, uma folha continua a outra.
            let (w, h) = (img.width(), img.height() + below.height());
            let mut all = img.into_raw();
            all.extend_from_slice(&below);
            img = image::RgbaImage::from_raw(w, h, all).context("as folhas não se encaixam")?;
        }
        premultiply(&mut img);
        let (w, h) = img.dimensions();
        if w.max(h) > SHEET_MAX {
            let k = SHEET_MAX as f32 / w.max(h) as f32;
            img = image::imageops::resize(&img, (w as f32 * k) as u32, (h as f32 * k) as u32, image::imageops::FilterType::Triangle);
        }
        let size = [img.width(), img.height()];
        super::open(skel, std::str::from_utf8(atlas)?,Sheet { size, rgba: img.into_raw() })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use disk::set_dir;
#[cfg(not(target_arch = "wasm32"))]
use disk::{start, stored};

// ---------------------------------------------------------------------------
// Navegador
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
thread_local! {
    static BITMAPS: std::cell::RefCell<HashMap<u32, web_sys::ImageBitmap>> = Default::default();
}

/// Entrega a imagem guardada pelo navegador, e a solta depois.
#[cfg(target_arch = "wasm32")]
pub fn with_bitmap(id: u32, f: impl FnOnce(&web_sys::ImageBitmap)) {
    if let Some(b) = BITMAPS.with(|m| m.borrow_mut().remove(&id)) {
        f(&b);
        b.close();
    }
}

#[cfg(target_arch = "wasm32")]
pub fn set_dir(_: &std::path::Path) {}

/// O cache do navegador só responde depois: aqui conta o que está na memória.
#[cfg(target_arch = "wasm32")]
fn stored(_: &Role) -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
fn start(ctx: egui::Context, role: &'static Role) {
    wasm_bindgen_futures::spawn_local(async move {
        let url = format!("{}{SOURCE}{}{}", tethys_sync::encore::BASE_URL, role.dir(), role.file);
        let r = async {
            let (skel, atlas, bitmap) = crate::web::scene_files(&url, SHEET_MAX).await?;
            let l = open(&skel, &atlas, Sheet { size: [bitmap.width(), bitmap.height()] })?;
            BITMAPS.with(|m| m.borrow_mut().insert(role.id, bitmap));
            Ok(l)
        }
        .await;
        finish(&ctx, role, r);
    });
}
