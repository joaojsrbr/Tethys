//! Navegador: os bancos (`tethys.db`, `conta.db`) moram no `memvfs` do SQLite, em memória, com o
//! mesmo código de leitura e escrita do desktop. Daqui o app tira a imagem inteira de um banco
//! para guardar no armazenamento do navegador e a devolve ao abrir a página.
//!
//! A imagem entra e sai em pedaços de [`PIECE`] bytes. Copiar o banco inteiro de uma vez dobrava a
//! memória do WebAssembly, que nunca volta para o navegador.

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

/// Quanto do banco passa de cada vez entre o navegador e a memória do app.
pub const PIECE: usize = 4 * 1024 * 1024;

/// Põe na memória um banco de `size` bytes (substitui o que houver). `read(de, destino)` enche cada
/// pedaço, em ordem. O banco só passa a existir depois do último: se faltar um, nada fica pela metade.
pub async fn import_from(name: &str, size: u64, mut read: impl AsyncFnMut(u64, &mut [u8]) -> Result<()>) -> Result<()> {
    let u = util()?;
    let _ = u.remove(name);
    let err = |e| anyhow!("importar {name}: {e}");
    let mut to = u.begin_import(name, size).map_err(err)?;
    let mut buf = vec![0; PIECE.min(size as usize)];
    let mut at = 0;
    while at < size {
        let n = (size - at).min(PIECE as u64) as usize;
        read(at, &mut buf[..n]).await?;
        to.write(&buf[..n]).map_err(err)?;
        at += n as u64;
    }
    to.finish().map_err(err)
}

/// Entrega a imagem do banco `name` em pedaços, em ordem e sem pausa: ninguém grava no meio.
pub fn export_to(name: &str, mut piece: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let err = |e| anyhow!("exportar {name}: {e}");
    let u = util()?;
    let mut from = u.begin_export(name).map_err(err)?;
    let mut buf = vec![0; PIECE.min(from.size() as usize)];
    loop {
        match from.read(&mut buf).map_err(err)? {
            0 => return Ok(()),
            n => piece(&buf[..n])?,
        }
    }
}

/// Põe na memória a imagem de um banco pequeno, já inteira em `bytes` (substitui a que houver).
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

/// Imagem inteira de um banco pequeno (`conta.db`).
pub fn export(name: &str) -> Result<Vec<u8>> {
    util()?.export_db(name).map_err(|e| anyhow!("exportar {name}: {e}"))
}
