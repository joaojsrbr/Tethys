//! A página conversando com o Web Worker (`tethys-worker`): o sync e a importação de convocações.
//!
//! Um Worker por tarefa (sync, convocações), criado quando ela começa e encerrado quando termina: parado,
//! ele seguraria a memória do que baixou até a página fechar. O Worker faz a rede e devolve
//! o resultado; a página baixa as imagens com `fetch` (8 de cada vez) e grava nos bancos.

use crate::sync_ctl::{self, SyncStatus};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tethys_sync::convene::{self, ConveneEvent, ImportSummary, Schedule};
use tethys_sync::source::AssetRequest;
use tethys_sync::web_proto::{FromWorker, ToWorker};
use tethys_sync::{Collected, Downloads, SourceSet, Stage, SyncEvent, SyncOptions};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Arquivo que o Trunk gera para carregar o Worker (`data-loader-shim`).
const WORKER_JS: &str = "./tethys-worker_loader.js";
/// Imagens baixadas ao mesmo tempo.
const LANES: usize = 8;

type Handler = Box<dyn FnMut(FromWorker)>;

thread_local! {
    static WORKERS: RefCell<HashMap<&'static str, web_sys::Worker>> = RefCell::new(HashMap::new());
    static HANDLERS: RefCell<HashMap<&'static str, Handler>> = RefCell::new(HashMap::new());
    /// Pedido feito antes de o Worker avisar que está pronto (`FromWorker::Ready`).
    static PENDING: RefCell<HashMap<&'static str, String>> = RefCell::new(HashMap::new());
    static READY: RefCell<HashMap<&'static str, bool>> = RefCell::new(HashMap::new());
}

fn worker(kind: &'static str) -> anyhow::Result<web_sys::Worker> {
    if let Some(w) = WORKERS.with(|m| m.borrow().get(kind).cloned()) {
        return Ok(w);
    }
    let w = web_sys::Worker::new(WORKER_JS).map_err(|e| anyhow::anyhow!("não deu para iniciar o Worker: {e:?}"))?;
    let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
        let Some(txt) = e.data().as_string() else { return };
        let msg = serde_json::from_str::<FromWorker>(&txt).unwrap_or_else(|e| FromWorker::Error(format!("resposta inválida do Worker: {e}")));
        if matches!(msg, FromWorker::Ready) {
            READY.with(|r| r.borrow_mut().insert(kind, true));
            if let (Some(p), Some(w)) = (PENDING.with(|p| p.borrow_mut().remove(kind)), WORKERS.with(|m| m.borrow().get(kind).cloned())) {
                let _ = w.post_message(&JsValue::from_str(&p));
            }
            return;
        }
        let last = matches!(msg, FromWorker::Collected(_) | FromWorker::Convene(_) | FromWorker::Error(_));
        // O handler pode trocar o próprio handler (ex.: terminar): tira, chama, devolve.
        let h = HANDLERS.with(|m| m.borrow_mut().remove(kind));
        if let Some(mut h) = h {
            h(msg);
            // Terminou, e ninguém pediu outra coisa enquanto isso: o Worker já pode ir.
            if last && !HANDLERS.with(|m| m.borrow().contains_key(kind)) {
                dismiss(kind);
                return;
            }
            HANDLERS.with(|m| {
                m.borrow_mut().entry(kind).or_insert(h);
            });
        }
    });
    w.set_onmessage(Some(on_message.into_js_value().unchecked_ref()));
    WORKERS.with(|m| m.borrow_mut().insert(kind, w.clone()));
    Ok(w)
}

/// Encerra o Worker de `kind`. O próximo pedido cria outro.
fn dismiss(kind: &'static str) {
    READY.with(|r| r.borrow_mut().remove(kind));
    if let Some(w) = WORKERS.with(|m| m.borrow_mut().remove(kind)) {
        w.set_onmessage(None);
        w.terminate();
    }
}

fn send(kind: &'static str, msg: &ToWorker, handler: impl FnMut(FromWorker) + 'static) -> anyhow::Result<()> {
    let w = worker(kind)?;
    HANDLERS.with(|m| m.borrow_mut().insert(kind, Box::new(handler)));
    let txt = serde_json::to_string(msg)?;
    if READY.with(|r| r.borrow().get(kind).copied().unwrap_or(false)) {
        w.post_message(&JsValue::from_str(&txt)).map_err(|e| anyhow::anyhow!("{e:?}"))
    } else {
        PENDING.with(|p| p.borrow_mut().insert(kind, txt));
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Sync
// ---------------------------------------------------------------------------

pub fn start_sync(status: Arc<Mutex<SyncStatus>>, data_dir: PathBuf, force_assets: bool, sources: SourceSet, ctx: egui::Context) {
    let langs = SyncOptions::default().langs;
    let started = web_time::Instant::now();
    sync_ctl::apply(&status, SyncEvent::Stage(Stage::FetchingSources));
    let (st, c2, l2) = (status.clone(), ctx.clone(), langs.clone());
    let r = send("sync", &ToWorker::Sync { langs, sources }, move |m| match m {
        FromWorker::Fetching { source, files } => {
            sync_ctl::apply(&st, SyncEvent::Fetching { source, files });
            c2.request_repaint();
        }
        FromWorker::Collected(c) => {
            let (st, c2, dir, langs) = (st.clone(), c2.clone(), data_dir.clone(), l2.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let r = assets_and_finish(*c, &dir, force_assets, &langs, started, &st, &c2).await;
                sync_ctl::done(&st, r);
                c2.request_repaint();
            });
        }
        FromWorker::Error(e) => {
            sync_ctl::done(&st, Err(anyhow::anyhow!(e)));
            c2.request_repaint();
        }
        _ => {}
    });
    if let Err(e) = r {
        sync_ctl::done(&status, Err(e));
    }
}

async fn assets_and_finish(
    c: Collected,
    dir: &Path,
    force: bool,
    langs: &[String],
    started: web_time::Instant,
    status: &Arc<Mutex<SyncStatus>>,
    ctx: &egui::Context,
) -> anyhow::Result<tethys_sync::model::SyncSummary> {
    sync_ctl::apply(status, SyncEvent::Stage(Stage::Assets));
    let mut conn = tethys_sync::db::open(dir)?;
    let plan = tethys_sync::plan_assets(&conn, &c.wanted, force)?;
    let total = c.wanted.len();
    let downloads = RefCell::new(Downloads::reusing(plan.reuse));
    sync_ctl::apply(status, downloads.borrow().event(total));
    let queue = RefCell::new(plan.download);
    let lanes: Vec<_> = (0..LANES).map(|_| lane(&queue, &downloads, total, status, ctx)).collect();
    futures_util::future::join_all(lanes).await;
    let on_event = |e: SyncEvent| sync_ctl::apply(status, e);
    let summary = tethys_sync::finish(&mut conn, langs, c, downloads.into_inner(), started, &on_event)?;
    drop(conn);
    crate::web::persist_now(&tethys_sync::db::db_path(dir)).await;
    Ok(summary)
}

async fn lane(queue: &RefCell<Vec<AssetRequest>>, downloads: &RefCell<Downloads>, total: usize, status: &Arc<Mutex<SyncStatus>>, ctx: &egui::Context) {
    loop {
        let Some(req) = queue.borrow_mut().pop() else { break };
        let mut got = crate::web::fetch(&req.url).await;
        if got.is_err() {
            got = crate::web::fetch(&req.url).await;
        }
        let ev = {
            let mut d = downloads.borrow_mut();
            d.add(&req, got);
            d.event(total)
        };
        sync_ctl::apply(status, ev);
        ctx.request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Convocações
// ---------------------------------------------------------------------------

/// Importa pela URL do histórico: a rede no Worker, a gravação aqui (no `conta.db`).
pub fn import_convene(
    data_dir: PathBuf,
    url: String,
    on_step: impl Fn(ConveneEvent) + Sync + 'static,
    done: impl FnOnce(anyhow::Result<ImportSummary>) + 'static,
) {
    let prepared = (|| -> anyhow::Result<_> {
        let cred = convene::parse_history_url(&url)?;
        let conn = convene::open(&data_dir)?;
        let stored = convene::stored_pools(&conn, &cred.player_id)?;
        Ok((cred, stored))
    })();
    let (cred, stored) = match prepared {
        Ok(x) => x,
        Err(e) => return done(Err(e)),
    };
    type Done = Box<dyn FnOnce(anyhow::Result<ImportSummary>)>;
    let done: std::rc::Rc<RefCell<Option<Done>>> = std::rc::Rc::new(RefCell::new(Some(Box::new(done))));
    let d2 = done.clone();
    let r = send("convene", &ToWorker::Convene { url, stored }, move |m| {
        if let Some(ev) = m.convene_event() {
            on_step(ev);
            return;
        }
        let result = match m {
            FromWorker::Convene(f) => (|| {
                let mut conn = convene::open(&data_dir)?;
                let sum = convene::save_fetched(&mut conn, &cred, &f, "url", &on_step)?;
                crate::web::persist(&tethys_sync::account::account_path(&data_dir));
                Ok(sum)
            })(),
            FromWorker::Error(e) => Err(anyhow::anyhow!(e)),
            _ => return,
        };
        let d = d2.borrow_mut().take();
        if let Some(d) = d {
            d(result);
        }
    });
    if let Err(e) = r {
        let d = done.borrow_mut().take();
        if let Some(d) = d {
            d(Err(e));
        }
    }
}

/// Importa pelo log do jogo que a pessoa escolher no seletor do navegador (`Client.log` ou
/// `debug.log`): a URL do histórico sai do fim do arquivo, como no desktop, e segue o caminho
/// da URL colada.
pub fn import_convene_from_log(
    data_dir: PathBuf,
    on_step: impl Fn(ConveneEvent) + Sync + 'static,
    done: impl FnOnce(anyhow::Result<ImportSummary>) + 'static,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let picked = match crate::web::pick_file(convene::MAX_LOG_TAIL, ".log,text/plain").await {
            Ok(Some(p)) => p,
            Ok(None) => return done(Err(anyhow::anyhow!("nenhum arquivo escolhido"))),
            Err(e) => return done(Err(e)),
        };
        let (name, bytes) = picked;
        on_step(ConveneEvent::FoundLog(PathBuf::from(&name)));
        match convene::url_from_log_bytes(&name, &bytes) {
            Some(url) => import_convene(data_dir, url, on_step, done),
            None => done(Err(anyhow::anyhow!(
                "a URL do histórico não está em {name}: abra o histórico de Convocar no jogo e escolha o arquivo de novo"
            ))),
        }
    });
}

/// Calendário de banners (o arquivo público aceita pedido do navegador).
pub fn refresh_banners(done: impl FnOnce(anyhow::Result<Schedule>) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        let now = js_sys::Date::now() as u64 / 1000;
        let r = match crate::web::fetch(convene::SCHEDULE_URL).await {
            Ok(body) => convene::parse_schedule(&body, now),
            Err(e) => Err(e),
        };
        done(r);
    });
}
