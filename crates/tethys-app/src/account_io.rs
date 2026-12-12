//! Levar a conta (`conta.db`: favoritos, planos de farm, o que já tem, histórico de convocações)
//! para outro computador ou navegador: exportar num arquivo e importar de volta.
//!
//! Importar troca a conta atual pela do arquivo ([`tethys_sync::account::restore_from`], numa
//! transação); antes, a atual ganha uma cópia (no desktop em `backups/`, na web no armazenamento do
//! navegador). O resultado chega pela caixa [`AccountIo::poll`], que avisa quando o app precisa
//! reler a conta.

use std::path::Path;
use std::sync::{Arc, Mutex};
use tethys_sync::account::Restored;

/// Nome sugerido para o arquivo exportado.
pub const FILE_NAME: &str = "tethys-conta.db";

#[derive(Clone)]
pub enum Outcome {
    Exported(String),
    Imported(Restored),
    Failed(String),
    /// A pessoa fechou o seletor de arquivo.
    Cancelled,
}

#[derive(Default)]
pub struct AccountIo {
    /// Importação/exportação em andamento (na web o seletor de arquivo é assíncrono).
    pub busy: bool,
    /// Último resultado, para a linha embaixo dos botões.
    pub last: Option<Outcome>,
    inbox: Arc<Mutex<Option<Outcome>>>,
}

impl AccountIo {
    /// A cada quadro: devolve `true` se uma importação acabou de dar certo (reler a conta).
    pub fn poll(&mut self) -> bool {
        let Some(out) = self.inbox.lock().ok().and_then(|mut b| b.take()) else { return false };
        self.busy = false;
        let imported = matches!(out, Outcome::Imported(_));
        if !matches!(out, Outcome::Cancelled) {
            self.last = Some(out);
        }
        imported
    }

    fn post(inbox: &Arc<Mutex<Option<Outcome>>>, out: Outcome) {
        if let Ok(mut b) = inbox.lock() {
            *b = Some(out);
        }
    }

    pub fn export(&mut self, dir: &Path) {
        self.busy = true;
        let out = export(dir).unwrap_or_else(|e| Outcome::Failed(format!("{e:#}")));
        Self::post(&self.inbox, out);
    }

    pub fn import(&mut self, dir: &Path, ctx: &egui::Context) {
        self.busy = true;
        import(dir.to_path_buf(), self.inbox.clone(), ctx.clone());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn export(dir: &Path) -> anyhow::Result<Outcome> {
    let Some(dest) = rfd::FileDialog::new().set_title("Exportar conta do TETHYS").set_file_name(FILE_NAME).add_filter("Conta do TETHYS", &["db"]).save_file() else {
        return Ok(Outcome::Cancelled);
    };
    tethys_sync::account::export_to(dir, &dest)?;
    Ok(Outcome::Exported(dest.display().to_string()))
}

#[cfg(target_arch = "wasm32")]
fn export(dir: &Path) -> anyhow::Result<Outcome> {
    drop(tethys_sync::account::open(dir)?);
    let path = tethys_sync::account::account_path(dir);
    let bytes = tethys_sync::web::export(&path.to_string_lossy())?;
    crate::web::download(FILE_NAME, &bytes);
    Ok(Outcome::Exported("a pasta de downloads do navegador".into()))
}

#[cfg(not(target_arch = "wasm32"))]
fn import(dir: std::path::PathBuf, inbox: Arc<Mutex<Option<Outcome>>>, ctx: egui::Context) {
    let out = (|| -> anyhow::Result<Outcome> {
        let Some(src) = rfd::FileDialog::new().set_title("Importar conta do TETHYS").add_filter("Conta do TETHYS", &["db"]).pick_file() else {
            return Ok(Outcome::Cancelled);
        };
        tethys_sync::account::backup(&dir)?;
        Ok(Outcome::Imported(tethys_sync::account::restore_from(&dir, &src)?))
    })()
    .unwrap_or_else(|e| Outcome::Failed(format!("{e:#}")));
    AccountIo::post(&inbox, out);
    ctx.request_repaint();
}

#[cfg(target_arch = "wasm32")]
fn import(dir: std::path::PathBuf, inbox: Arc<Mutex<Option<Outcome>>>, ctx: egui::Context) {
    wasm_bindgen_futures::spawn_local(async move {
        let out = import_web(&dir).await.unwrap_or_else(|e| Outcome::Failed(format!("{e:#}")));
        AccountIo::post(&inbox, out);
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
async fn import_web(dir: &Path) -> anyhow::Result<Outcome> {
    let Some((_, bytes)) = crate::web::pick_file(u64::MAX, ".db").await? else {
        return Ok(Outcome::Cancelled);
    };
    let account = tethys_sync::account::account_path(dir).to_string_lossy().to_string();
    // Cópia da conta atual antes de trocar (não termina em .db: não volta sozinha ao abrir).
    drop(tethys_sync::account::open(dir)?);
    let current = tethys_sync::web::export(&account)?;
    crate::web::save_copy(&format!("{}.bak", account.replace(['/', '\\'], "~")), &current).await?;
    let tmp = dir.join("conta-import.db").to_string_lossy().to_string();
    tethys_sync::web::import(&tmp, &bytes)?;
    let r = tethys_sync::account::restore_from(dir, Path::new(&tmp));
    tethys_sync::web::remove(&tmp);
    let r = r?;
    crate::web::persist_now(Path::new(&account)).await;
    Ok(Outcome::Imported(r))
}
