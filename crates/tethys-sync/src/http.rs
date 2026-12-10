//! Rede e plataforma: o que muda entre o desktop e o navegador.
//!
//! - [`Http`]: as fontes só pedem "GET esta URL e me dê os bytes". No desktop é o `reqwest`
//!   bloqueante ([`native`]); no navegador, um `XMLHttpRequest` síncrono dentro do Web Worker
//!   (`tethys-worker`), onde bloquear não trava a tela.
//! - [`par_for_each`]: os pedidos em paralelo das fontes. No navegador não há threads, então
//!   roda em sequência.
//! - [`ensure_dir`] / [`db_exists`]: no navegador os bancos moram no `memvfs` do SQLite, sem pastas.

use anyhow::Result;
use std::path::Path;
use std::sync::Mutex;

/// Cliente HTTP mínimo que as fontes usam. Erros de status (4xx/5xx) viram `Err`.
pub trait Http: Sync {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>>;
    fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>>;
}

/// Roda `f` em cada item, com até `workers` ao mesmo tempo (no navegador, um de cada vez).
pub fn par_for_each<T: Send>(items: Vec<T>, workers: usize, f: impl Fn(T) + Sync) {
    if cfg!(target_arch = "wasm32") || workers <= 1 {
        items.into_iter().for_each(f);
        return;
    }
    let queue = Mutex::new(items);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let Some(it) = queue.lock().unwrap().pop() else { break };
                f(it);
            });
        }
    });
}

/// Cria a pasta do app (no navegador não há pastas: nada a fazer).
pub fn ensure_dir(dir: &Path) -> Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use anyhow::Context;
        std::fs::create_dir_all(dir).with_context(|| format!("criar pasta do app {}", dir.display()))?;
    }
    #[cfg(target_arch = "wasm32")]
    let _ = dir;
    Ok(())
}

/// O banco em `path` já existe?
pub fn db_exists(path: &Path) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        path.is_file()
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::contains(&path.to_string_lossy())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod native {
    use super::Http;
    use anyhow::Result;
    use std::time::Duration;

    pub struct Reqwest(pub reqwest::blocking::Client);

    impl Reqwest {
        pub fn new() -> Result<Self> {
            Ok(Self(reqwest::blocking::Client::builder().user_agent(concat!("TETHYS/", env!("CARGO_PKG_VERSION"))).timeout(Duration::from_secs(30)).build()?))
        }
    }

    impl Http for Reqwest {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
            let mut req = self.0.get(url);
            for (k, v) in headers {
                req = req.header(*k, *v);
            }
            Ok(req.send()?.error_for_status()?.bytes()?.to_vec())
        }

        fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>> {
            let resp = self.0.post(url).header("Content-Type", "application/json").header("Accept", "application/json").body(body.to_vec()).send()?;
            anyhow::ensure!(resp.status().is_success(), "o servidor respondeu HTTP {}", resp.status().as_u16());
            Ok(resp.bytes()?.to_vec())
        }
    }
}
