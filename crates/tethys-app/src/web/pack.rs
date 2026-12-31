//! As imagens da biblioteca, fora da memória: pacotes no armazenamento do navegador (veja
//! `tethys_sync::pack`). Daqui o carregador de imagens tira o pedaço de cada uma, sem que os bytes
//! passem pela memória do app.

use super::{fetch_file, js_err, log, opfs_name, opfs_remove, opfs_save, read_piece, reload_once, store, take, to_blob};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use tethys_sync::pack::{self, Slot};
use wasm_bindgen::JsCast;
use web_sys::Blob;

thread_local! {
    /// Pacotes à mão, pelo nome. Um `File` só aponta para o disco; o conteúdo é lido por pedaço.
    static FILES: RefCell<HashMap<String, Blob>> = RefCell::new(HashMap::new());
}

/// Pasta da biblioteca pronta, publicada com a página.
const LIBRARY: &str = "./library/";
/// Um pacote sem uso só é apagado depois deste tempo (ms): outra aba pode estar terminando de gravá-lo.
const ORPHAN: u64 = 3_600_000;

pub fn attach(name: String, file: Blob) {
    FILES.with(|f| f.borrow_mut().insert(name, file));
}

fn now() -> u64 {
    js_sys::Date::now() as u64
}

/// O pedaço do pacote onde está a imagem, sem ler nada ainda.
pub fn slice(slot: &Slot) -> Option<Blob> {
    let file = FILES.with(|f| f.borrow().get(&slot.file).cloned())?;
    file.slice_with_f64_and_f64(slot.at as f64, (slot.at + slot.len) as f64).ok()
}

/// Os bytes da imagem, para quem precisa deles e não da textura.
pub async fn bytes(slot: &Slot) -> anyhow::Result<Vec<u8>> {
    let part = slice(slot).ok_or_else(|| anyhow::anyhow!("pacote {} fora do lugar", slot.file))?;
    Ok(take(read_piece(&part, 0.0, slot.len as f64).await.map_err(js_err)?))
}

/// Tira do banco as imagens que ainda estão nele e guarda num pacote novo. `false` = não havia nenhuma.
/// Sem onde guardar o pacote, o banco fica como estava.
async fn shelve(conn: &mut rusqlite::Connection) -> anyhow::Result<bool> {
    let parts = js_sys::Array::new();
    let mut buf = Vec::new();
    let moved = pack::gather(conn, |b| {
        if buf.len() + b.len() > tethys_sync::web::PIECE {
            parts.push(&to_blob(&buf));
            buf.clear();
        }
        buf.extend_from_slice(b);
        Ok(())
    })?;
    if moved.is_empty() {
        return Ok(false);
    }
    parts.push(&to_blob(&buf));
    let name = pack::name(now());
    let file: Blob = opfs_save(&name, parts).await.map_err(js_err)?.unchecked_into();
    attach(name.clone(), file);
    pack::commit(conn, &name, &moved)?;
    Ok(true)
}

/// Apaga do armazenamento os pacotes que o banco deixou de usar.
async fn sweep(conn: &rusqlite::Connection) -> anyhow::Result<()> {
    let used = pack::files(conn)?;
    let old: Vec<String> = FILES.with(|f| f.borrow().keys().filter(|n| !used.contains(*n) && pack::made_at(n).is_some_and(|t| t + ORPHAN < now())).cloned().collect());
    for name in old {
        opfs_remove(&name).await.map_err(js_err)?;
        FILES.with(|f| f.borrow_mut().remove(&name));
    }
    Ok(())
}

/// Depois de um sync: as imagens novas vão para um pacote, e o banco é guardado já sem elas.
pub async fn settle(dir: &Path, conn: &mut rusqlite::Connection) {
    if let Err(e) = shelve(conn).await {
        log(&format!("TETHYS: as imagens ficaram no banco: {e:#}"));
    }
    match store(&tethys_sync::db::db_path(dir)).await {
        // Só agora: enquanto o banco guardado for o de antes, os pacotes dele ainda valem.
        Ok(()) => {
            if let Err(e) = sweep(conn).await {
                log(&format!("TETHYS: pacote antigo ficou guardado: {e:#}"));
            }
        }
        Err(e) => log(&format!("TETHYS: não deu para guardar a biblioteca: {e:#}")),
    }
}

/// Ao abrir a página, com o banco já na memória: confere os pacotes que ele usa e converte o banco de
/// antes, que trazia as imagens dentro. `false` = a página vai recarregar, não abra o app.
pub async fn ready(dir: &Path) -> bool {
    match prepare(dir).await {
        Ok(go) => go,
        Err(e) => {
            log(&format!("TETHYS: imagens fora do lugar: {e:#}"));
            true
        }
    }
}

async fn prepare(dir: &Path) -> anyhow::Result<bool> {
    let Some(mut conn) = tethys_sync::db::open_read(dir)? else { return Ok(true) };
    for name in pack::files(&conn)? {
        if FILES.with(|f| f.borrow().contains_key(&name)) {
            continue;
        }
        // Primeira visita, ou a anterior fechou no meio: vem da página. Sem ele, o próximo sync refaz.
        let v = fetch_file(&format!("{LIBRARY}{name}"), &opfs_name(&name), "Baixando as imagens").await;
        match v.dyn_into::<Blob>() {
            Ok(file) => attach(name, file),
            Err(_) => pack::forget(&mut conn, &name)?,
        }
    }
    if shelve(&mut conn).await? {
        let saved = store(&tethys_sync::db::db_path(dir)).await;
        // A memória do WebAssembly não encolhe: só uma página nova devolve o espaço do banco antigo.
        if saved.is_ok() && reload_once() {
            return Ok(false);
        }
        saved?;
    }
    sweep(&conn).await?;
    Ok(true)
}
