//! Roda o motor `tethys-sync` em segundo plano e expõe o progresso para a UI.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tethys_sync::model::SyncSummary;
use tethys_sync::{SourceSet, Stage, SyncEvent, SyncOptions};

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
        let status = self.status.clone();
        std::thread::Builder::new()
            .name("tethys-sync".into())
            .spawn(move || {
                let opts = SyncOptions { data_dir, force_assets, sources, ..Default::default() };
                let on_event = |e: SyncEvent| {
                    let mut s = status.lock().unwrap();
                    match e {
                        SyncEvent::Stage(st) => s.stage = Some(st),
                        SyncEvent::Fetching { source, files } => {
                            s.source = Some(source);
                            s.fetched_files = files;
                        }
                        SyncEvent::Assets { done, total, downloaded, reused, failed } => {
                            (s.done, s.total, s.downloaded, s.reused, s.failed) = (done, total, downloaded, reused, failed)
                        }
                        SyncEvent::Finished(_) => {}
                    }
                    drop(s);
                    ctx.request_repaint();
                };
                let result = tethys_sync::sync(&opts, &on_event);
                let mut s = status.lock().unwrap();
                s.running = false;
                s.stage = None;
                match result {
                    Ok(sum) => s.finished = Some(sum),
                    Err(e) => s.last_error = Some(format!("{e:#}")),
                }
                drop(s);
                ctx.request_repaint();
            })
            .expect("thread de sync");
    }
}
