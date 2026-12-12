//! Mensagens entre a página e o Web Worker da versão web (JSON via `postMessage`).
//!
//! O Worker só faz rede (lá um pedido bloqueante não trava a tela); quem abre e grava os bancos é
//! a página, dona do `memvfs`.

use crate::convene::{ConveneEvent, Fetched, Pool};
use crate::{Collected, SourceSet};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub enum ToWorker {
    /// Fase 1 do sync: consultar as fontes.
    Sync { langs: Vec<String>, sources: SourceSet },
    /// Parte de rede da importação de convocações. `stored`: banners já guardados desse perfil.
    Convene { url: String, stored: Vec<Pool> },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum FromWorker {
    /// O Worker carregou e já escuta (mensagens mandadas antes disso se perderiam).
    Ready,
    Fetching { source: String, files: usize },
    Collected(Box<Collected>),
    ConveneCatalog,
    ConvenePool { done: usize, total: usize, name: String, records: usize },
    Convene(Box<Fetched>),
    Error(String),
}

impl FromWorker {
    /// O evento de importação equivalente, se for um.
    pub fn convene_event(&self) -> Option<ConveneEvent> {
        match self {
            Self::ConveneCatalog => Some(ConveneEvent::Catalog),
            Self::ConvenePool { done, total, name, records } => Some(ConveneEvent::Pool { done: *done, total: *total, name: name.clone(), records: *records }),
            _ => None,
        }
    }
}
