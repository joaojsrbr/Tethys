//! Roda o motor `tethys-sync` em segundo plano e expõe o progresso para a UI. No desktop, numa
//! thread; no navegador, com a rede no Web Worker (`crate::web::worker`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tethys_sync::model::SyncSummary;
use tethys_sync::{SourceSet, Stage, SyncEvent};

#[derive(Debug, Clone, Default)]
pub struct SyncStatus {
    pub running: bool,
    pub stage: Option<Stage>,
    pub source: Option<String>,
    pub fetched_files: usize,
    pub done: usize,
    pub total: usize,
    pub downloaded: usize,
    pub reused: usize,
    pub failed: usize,
    pub last_error: Option<String>,
    /// Sinal para a UI recarregar a biblioteca da pasta do app.
    pub finished: Option<SyncSummary>,
}

#[derive(Clone, Default)]
pub struct SyncController {
    status: Arc<Mutex<SyncStatus>>,
}

/// Aplica um evento do motor ao progresso mostrado.
pub fn apply(status: &Mutex<SyncStatus>, e: SyncEvent) {
    let mut s = status.lock().unwrap();
    match e {
        SyncEvent::Stage(st) => s.stage = Some(st),
        SyncEvent::Fetching { source, files } => {
            s.source = Some(source);
            s.fetched_files = files;
        }
        SyncEvent::Assets { done, total, downloaded, reused, failed } => (s.done, s.total, s.downloaded, s.reused, s.failed) = (done, total, downloaded, reused, failed),
        SyncEvent::Finished(_) => {}
    }
}

/// Fim do sync (com resumo ou erro).
pub fn done(status: &Mutex<SyncStatus>, result: anyhow::Result<SyncSummary>) {
    let mut s = status.lock().unwrap();
    s.running = false;
    s.stage = None;
    match result {
        Ok(sum) => s.finished = Some(sum),
        Err(e) => s.last_error = Some(format!("{e:#}")),
    }
}

impl SyncController {
    pub fn status(&self) -> SyncStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn take_finished(&self) -> Option<SyncSummary> {
        self.status.lock().unwrap().finished.take()
    }

    pub fn start(&self, data_dir: PathBuf, force_assets: bool, sources: SourceSet, ctx: egui::Context) {
        {
            let mut s = self.status.lock().unwrap();
            if s.running {
                return;
            }
            *s = SyncStatus { running: true, ..Default::default() };
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::worker::start_sync(self.status.clone(), data_dir, force_assets, sources, ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let status = self.status.clone();
            std::thread::Builder::new()
                .name("tethys-sync".into())
                .spawn(move || {
                    let opts = tethys_sync::SyncOptions { data_dir, force_assets, sources, ..Default::default() };
                    let on_event = |e: SyncEvent| {
                        apply(&status, e);
                        ctx.request_repaint();
                    };
                    let result = tethys_sync::sync(&opts, &on_event);
                    done(&status, result);
                    ctx.request_repaint();
                })
                .expect("thread de sync");
        }
    }
}
