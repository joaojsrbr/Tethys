//! Preferências e marcações suas (favoritos, planos de farm, céu, farm "Pronto", planejador da
//! convocação, recordes dos minijogos), guardadas no `conta.db` (`user_kv`) junto com o histórico de convocações, e não
//! na memória da interface (que um reset da biblioteca gráfica ou um `app.ron` corrompido
//! apagariam).
//!
//! Leitura: tudo é carregado uma vez por pasta do app e fica em memória. Escrita: vai para uma
//! thread que junta as mudanças seguidas da mesma chave (arrastar um número não grava a cada
//! quadro) e grava em lote.
//!
//! Chaves que antes ficavam na memória da interface são trazidas na primeira leitura
//! ([`get_or_migrate`]) e apagadas de lá.

use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Kv {
    dir: PathBuf,
    map: Arc<Mutex<HashMap<String, String>>>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    tx: Sender<(String, String)>,
}

fn id() -> egui::Id {
    egui::Id::unique("tethys_user_kv")
}

/// Liga as preferências à pasta do app (idempotente; chamado pelas telas que as usam).
pub fn init(ctx: &egui::Context, dir: &Path) {
    if ctx.data(|d| d.get_temp::<Kv>(id())).is_some_and(|k| k.dir == dir) {
        return;
    }
    let map: HashMap<String, String> = tethys_sync::account::open(dir).and_then(|c| tethys_sync::account::kv_all(&c)).map(|v| v.into_iter().collect()).unwrap_or_default();
    let (tx, rx) = channel::<(String, String)>();
    let wdir = dir.to_path_buf();
    // Navegador: sem threads; `set` grava na hora (`write_now`).
    #[cfg(target_arch = "wasm32")]
    drop((rx, wdir));
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::Builder::new()
        .name("tethys-user-kv".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                // Junta o que chegou em seguida (mesma chave = vale a última).
                std::thread::sleep(std::time::Duration::from_millis(400));
                let mut batch: HashMap<String, String> = HashMap::from([first]);
                batch.extend(rx.try_iter());
                if let Ok(conn) = tethys_sync::account::open(&wdir) {
                    let _ = conn.execute_batch("BEGIN");
                    for (k, v) in &batch {
                        let _ = conn.execute("INSERT OR REPLACE INTO user_kv (key, value) VALUES (?1, ?2)", rusqlite::params![k, v]);
                    }
                    let _ = conn.execute_batch("COMMIT");
                }
            }
        })
        .ok();
    ctx.data_mut(|d| d.insert_temp(id(), Kv { dir: dir.to_path_buf(), map: Arc::new(Mutex::new(map)), tx }));
}

/// Esquece o que foi lido da conta (depois de importar outra): o próximo [`init`] lê de novo.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Kv>(id()));
}

fn kv(ctx: &egui::Context) -> Option<Kv> {
    ctx.data(|d| d.get_temp::<Kv>(id()))
}

pub fn get<T: DeserializeOwned>(ctx: &egui::Context, key: &str) -> Option<T> {
    let kv = kv(ctx)?;
    let s = kv.map.lock().ok()?.get(key).cloned()?;
    serde_json::from_str(&s).ok()
}

pub fn set<T: Serialize>(ctx: &egui::Context, key: &str, value: &T) {
    let Some(kv) = kv(ctx) else { return };
    let Ok(s) = serde_json::to_string(value) else { return };
    if let Ok(mut m) = kv.map.lock() {
        if m.get(key) == Some(&s) {
            return;
        }
        m.insert(key.to_string(), s.clone());
    }
    #[cfg(target_arch = "wasm32")]
    write_now(&kv.dir, key, &s);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = kv.tx.send((key.to_string(), s));
}

/// Grava já, sem a fila (para o fechamento do app, quando a thread de escrita pode não ter tempo).
/// O valor em memória deve ter passado por [`set`] antes.
pub fn set_now<T: Serialize>(dir: &Path, key: &str, value: &T) {
    let Ok(s) = serde_json::to_string(value) else { return };
    #[cfg(target_arch = "wasm32")]
    write_now(dir, key, &s);
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(conn) = tethys_sync::account::open(dir) {
        let _ = conn.execute("INSERT OR REPLACE INTO user_kv (key, value) VALUES (?1, ?2)", rusqlite::params![key, s]);
    }
}

/// Lê `key`; sem valor guardado, grava `fallback` (o que vinha de outro lugar) e o devolve.
pub fn get_or_seed<T: Serialize + DeserializeOwned>(ctx: &egui::Context, key: &str, fallback: T) -> T {
    if let Some(v) = get::<T>(ctx, key) {
        return v;
    }
    set(ctx, key, &fallback);
    fallback
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static CONN: std::cell::RefCell<Option<(PathBuf, rusqlite::Connection)>> = const { std::cell::RefCell::new(None) };
}

/// Navegador: grava já no `conta.db` (em memória) e agenda a cópia no armazenamento do navegador.
#[cfg(target_arch = "wasm32")]
fn write_now(dir: &Path, key: &str, value: &str) {
    CONN.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().is_none_or(|(d, _)| d != dir) {
            *c = tethys_sync::account::open(dir).ok().map(|conn| (dir.to_path_buf(), conn));
        }
        if let Some((_, conn)) = c.as_ref() {
            let _ = conn.execute("INSERT OR REPLACE INTO user_kv (key, value) VALUES (?1, ?2)", rusqlite::params![key, value]);
        }
    });
    crate::web::persist(&tethys_sync::account::account_path(dir));
}

/// Como [`get`], mas na primeira vez traz o valor que ficava na memória da interface (`old`) e o
/// apaga de lá.
pub fn get_or_migrate<T: egui::util::id_type_map::SerializableAny>(ctx: &egui::Context, key: &str, old: egui::Id) -> Option<T> {
    if let Some(v) = get::<T>(ctx, key) {
        return Some(v);
    }
    kv(ctx)?;
    let v: T = ctx.data_mut(|d| d.get_persisted::<T>(old))?;
    set(ctx, key, &v);
    ctx.data_mut(|d| d.remove::<T>(old));
    Some(v)
}
