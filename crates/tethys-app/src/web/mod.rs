//! Versão web (WebAssembly).
//!
//! - Os bancos (`tethys.db`, `conta.db`) rodam no `memvfs` do SQLite, com o mesmo código do
//!   desktop. Ao abrir a página, a última cópia guardada no armazenamento privado do navegador
//!   (OPFS) volta para a memória; depois de gravar, a cópia é atualizada ([`persist`]).
//! - As imagens ficam no OPFS e são lidas de lá, uma a uma ([`pack`]).
//! - A rede do sync e da importação roda no Web Worker `tethys-worker` ([`worker`]); a página
//!   baixa as imagens com `fetch` e grava tudo.

pub mod pack;
pub mod worker;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[wasm_bindgen(module = "/src/web/glue.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn opfs_files() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn read_piece(file: &web_sys::Blob, from: f64, n: f64) -> Result<JsValue, JsValue>;
    fn release(bytes: &js_sys::Uint8Array);
    pub fn to_blob(bytes: &[u8]) -> web_sys::Blob;
    #[wasm_bindgen(catch)]
    async fn opfs_save(name: &str, parts: js_sys::Array) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn fetch_bytes(url: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn pick_file_tail(max: f64, accept: &str) -> Result<JsValue, JsValue>;
    fn download_bytes(name: &str, bytes: &[u8]);
    #[wasm_bindgen(catch)]
    async fn scene_load(base: &str, max_side: u32) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn opfs_remove(name: &str) -> Result<JsValue, JsValue>;
    fn reload_once() -> bool;
    async fn fetch_file(url: &str, name: &str, what: &str) -> JsValue;
    fn page_ready();
    fn page_error(msg: &str);
}

/// Nome do arquivo no OPFS (sem `/`) para o caminho do banco no `memvfs`.
fn opfs_name(path: &str) -> String {
    path.replace(['/', '\\'], "~")
}

fn js_err(e: JsValue) -> anyhow::Error {
    anyhow::anyhow!("{}", e.as_string().or_else(|| e.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message()))).unwrap_or_else(|| format!("{e:?}")))
}

/// Traz para o app os bytes que o JavaScript entregou e solta a cópia de lá.
fn take(v: JsValue) -> Vec<u8> {
    let bytes: js_sys::Uint8Array = v.unchecked_into();
    let out = bytes.to_vec();
    release(&bytes);
    out
}

/// GET pelo `fetch` do navegador.
pub async fn fetch(url: &str) -> anyhow::Result<Vec<u8>> {
    Ok(take(fetch_bytes(url).await.map_err(js_err)?))
}

/// Uma cena do convene, do cache do navegador ou da rede: esqueleto, mapa do recorte e folha de imagem
/// (cor já multiplicada pela opacidade, lado maior até `max_side`).
pub async fn scene_files(base: &str, max_side: u32) -> anyhow::Result<(Vec<u8>, String, web_sys::ImageBitmap)> {
    let v = js_sys::Array::from(&scene_load(base, max_side).await.map_err(js_err)?);
    let bitmap = v.get(2).dyn_into().map_err(js_err)?;
    Ok((take(v.get(0)), v.get(1).as_string().unwrap_or_default(), bitmap))
}

/// Seletor de arquivo do navegador: (nome, últimos `max` bytes), ou `None` se cancelar.
/// `accept` filtra os tipos (ex.: `".log,text/plain"`).
pub async fn pick_file(max: u64, accept: &str) -> anyhow::Result<Option<(String, Vec<u8>)>> {
    let v = pick_file_tail(max as f64, accept).await.map_err(js_err)?;
    if v.is_null() || v.is_undefined() {
        return Ok(None);
    }
    let pair = js_sys::Array::from(&v);
    Ok(Some((pair.get(0).as_string().unwrap_or_default(), take(pair.get(1)))))
}

/// Baixa `bytes` como o arquivo `name` (pasta de downloads do navegador).
pub fn download(name: &str, bytes: &[u8]) {
    download_bytes(name, bytes);
}

/// Guarda `bytes` no armazenamento do navegador com o nome `name` (sem `/`).
pub async fn save_copy(name: &str, bytes: &[u8]) -> anyhow::Result<()> {
    opfs_save(name, js_sys::Array::of1(&to_blob(bytes))).await.map(|_| ()).map_err(js_err)
}

/// Traz de volta para a memória os bancos guardados. `false` = a página vai recarregar, não abra o app.
async fn restore() -> bool {
    let v = opfs_files().await.unwrap_or_else(|_| js_sys::Array::new().into());
    for pair in js_sys::Array::from(&v).iter() {
        let pair = js_sys::Array::from(&pair);
        let Some(name) = pair.get(0).as_string() else { continue };
        if tethys_sync::pack::made_at(&name).is_some() {
            pack::attach(name, pair.get(1).unchecked_into());
            continue;
        }
        let path = name.replace('~', "/");
        if let Err(e) = load(&path, pair.get(1).unchecked_into()).await {
            log(&format!("TETHYS: não deu para abrir {path}: {e:#}"));
        }
    }
    // Primeira abertura (ou dados do site limpos): a biblioteca pronta da página no lugar do sync
    // inteiro. Sem ela, o app abre vazio e sincroniza como antes.
    let dir = tethys_sync::default_data_dir();
    let lib = tethys_sync::db::db_path(&dir).to_string_lossy().to_string();
    if !tethys_sync::web::contains(&lib) {
        let v = fetch_file(LIBRARY_URL, &opfs_name(&lib), "Baixando a biblioteca").await;
        let Ok(file) = v.dyn_into::<web_sys::Blob>() else { return true };
        if let Err(e) = load(&lib, file).await {
            log(&format!("TETHYS: biblioteca pronta inválida: {e:#}"));
        }
    }
    pack::ready(&dir).await
}

/// Lê um banco guardado para a memória, um pedaço de cada vez.
async fn load(path: &str, file: web_sys::Blob) -> anyhow::Result<()> {
    tethys_sync::web::import_from(path, file.size() as u64, async |from, to: &mut [u8]| {
        let bytes: js_sys::Uint8Array = read_piece(&file, from as f64, to.len() as f64).await.map_err(js_err)?.unchecked_into();
        anyhow::ensure!(bytes.length() as usize == to.len(), "o arquivo acabou antes da hora");
        bytes.copy_to(to);
        release(&bytes);
        Ok(())
    })
    .await
}

/// Biblioteca pronta publicada junto com a página (veja `web.yml`).
const LIBRARY_URL: &str = "./library/dados.db.gz";

fn log(msg: &str) {
    web_sys::console::warn_1(&JsValue::from_str(msg));
}

/// Guarda já a cópia do banco em `path` no armazenamento do navegador. Falha vai para o console.
pub async fn persist_now(path: &Path) {
    if let Err(e) = store(path).await {
        log(&format!("TETHYS: não deu para guardar {}: {e:#}", path.display()));
    }
}

async fn store(path: &Path) -> anyhow::Result<()> {
    let name = path.to_string_lossy().to_string();
    let parts = js_sys::Array::new();
    tethys_sync::web::export_to(&name, |piece| {
        parts.push(&to_blob(piece));
        Ok(())
    })?;
    opfs_save(&opfs_name(&name), parts).await.map(|_| ()).map_err(js_err)
}

thread_local! {
    /// Bancos alterados ainda não guardados → instante (s) da última alteração.
    static DIRTY: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
}

/// Marca o banco em `path` como alterado; ele é guardado ~1 s depois da última alteração.
pub fn persist(path: &Path) {
    let now = js_sys::Date::now() / 1000.0;
    DIRTY.with(|d| d.borrow_mut().insert(path.to_string_lossy().to_string(), now));
}

/// A cada quadro: guarda os bancos que pararam de mudar.
fn tick(ctx: &egui::Context) {
    let now = js_sys::Date::now() / 1000.0;
    let due: Vec<String> = DIRTY.with(|d| {
        let mut d = d.borrow_mut();
        let due: Vec<String> = d.iter().filter(|(_, &t)| now - t > 1.0).map(|(k, _)| k.clone()).collect();
        for k in &due {
            d.remove(k);
        }
        if !d.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(1100));
        }
        due
    });
    for name in due {
        wasm_bindgen_futures::spawn_local(async move { persist_now(Path::new(&name)).await });
    }
}

/// O app de sempre, com o salvamento dos bancos a cada quadro.
struct WebApp(crate::app::TethysApp);

impl eframe::App for WebApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        tick(ui.ctx());
        self.0.ui(ui, frame);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.0.save(storage);
    }

    fn clear_color(&self, v: &egui::Visuals) -> [f32; 4] {
        self.0.clear_color(v)
    }
}

pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        if !restore().await {
            return;
        }
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("tethys"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = canvas else {
            page_error("Não achei o <canvas id=\"tethys\"> da página.");
            return;
        };
        let started = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(WebApp(crate::app::TethysApp::new(cc))))))
            .await;
        match started {
            Ok(()) => page_ready(),
            Err(e) => page_error(&format!("O TETHYS não abriu neste navegador (precisa de WebGL): {:#}", js_err(e))),
        }
    });
}
