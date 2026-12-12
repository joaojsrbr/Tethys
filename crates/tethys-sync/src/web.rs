//! Navegador: os bancos (`tethys.db`, `conta.db`) moram no `memvfs` do SQLite, em memória, com o
//! mesmo código de leitura e escrita do desktop. Daqui o app tira a imagem inteira de um banco
//! para guardar no armazenamento do navegador e a devolve ao abrir a página.

use anyhow::{anyhow, Result};
use sqlite_wasm_rs::vfs::memvfs::MemVfsUtil;
use sqlite_wasm_rs::vfs::transfer::DbTransfer;
use sqlite_wasm_rs::vfs::VfsFilesManager;

fn util() -> Result<MemVfsUtil> {
    // O memvfs é registrado na inicialização do SQLite.
    unsafe {
        sqlite_wasm_rs::sqlite3_initialize();
        MemVfsUtil::get().map_err(|e| anyhow!("memvfs: {e}"))
    }
}

/// O banco `name` (o caminho como o app o abre, ex.: `tethys/tethys.db`) já está na memória?
pub fn contains(name: &str) -> bool {
    util().and_then(|u| u.contains(name).map_err(|e| anyhow!("{e:?}"))).unwrap_or(false)
}

/// Nomes de todos os bancos na memória.
pub fn names() -> Vec<String> {
    util().and_then(|u| u.names().map_err(|e| anyhow!("{e:?}"))).unwrap_or_default()
}

/// Põe na memória a imagem de um banco guardada antes (substitui a que houver).
pub fn import(name: &str, bytes: &[u8]) -> Result<()> {
    let u = util()?;
    let _ = u.remove(name);
    u.import_db(name, bytes).map_err(|e| anyhow!("importar {name}: {e}"))
}

/// Tira o banco `name` da memória (se estiver lá).
pub fn remove(name: &str) {
    if let Ok(u) = util() {
        let _ = u.remove(name);
    }
}

/// Imagem inteira do banco `name`, para guardar fora da memória.
pub fn export(name: &str) -> Result<Vec<u8>> {
    util()?.export_db(name).map_err(|e| anyhow!("exportar {name}: {e}"))
}
