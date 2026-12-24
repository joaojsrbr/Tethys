//! Respostas brutas das fontes (`raw/`): proveniência e reconstrução sem rede.
//!
//! - Cada resposta é guardada comprimida (`<caminho>.gz`); só a última de cada caminho fica.
//!   O arquivo antigo sem compressão é apagado quando o novo é gravado.
//! - [`Recorder`] anota, durante o sync, qual pedido (método + URL + cabeçalhos) trouxe cada
//!   conteúdo. Juntando com o que a `raw_sink` gravou sai o `raw/index.json`: pedido → arquivo.
//! - [`Replay`] responde os mesmos pedidos a partir desses arquivos. Com ele, uma mudança de
//!   esquema do `tethys.db` reconstrói a biblioteca sem internet (`rebuild_offline`).

use crate::http::Http;
use anyhow::{Context, Result};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;

pub const INDEX: &str = "raw/index.json";

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Chave de um pedido: o mesmo pedido sempre dá a mesma chave.
pub fn key(method: &str, url: &str, headers: &[(&str, &str)]) -> String {
    let mut h: Vec<String> = headers.iter().map(|(k, v)| format!("{}={v}", k.to_ascii_lowercase())).collect();
    h.sort();
    format!("{method} {url} {}", h.join("&"))
}

/// Grava `bytes` comprimido em `<dir>/<rel>.gz` e apaga o `<rel>` sem compressão, se houver.
pub fn write(dir: &Path, rel: &str, bytes: &[u8]) -> Result<()> {
    let mut enc = GzEncoder::new(Vec::with_capacity(bytes.len() / 6), Compression::default());
    enc.write_all(bytes)?;
    let gz = enc.finish()?;
    let path = dir.join(format!("{rel}.gz"));
    crate::write_atomic(&path, &gz)?;
    let _ = std::fs::remove_file(dir.join(rel));
    Ok(())
}

/// Conteúdo de `<dir>/<rel>`: o `.gz` ou, de syncs antigos, o arquivo sem compressão.
pub fn read(dir: &Path, rel: &str) -> Option<Vec<u8>> {
    if let Ok(gz) = std::fs::read(dir.join(format!("{rel}.gz"))) {
        let mut out = Vec::with_capacity(gz.len() * 6);
        return GzDecoder::new(gz.as_slice()).read_to_end(&mut out).ok().map(|_| out);
    }
    std::fs::read(dir.join(rel)).ok()
}

/// Anota o conteúdo (sha256) de cada resposta bem-sucedida, pela chave do pedido.
pub struct Recorder<'a> {
    inner: &'a dyn Http,
    seen: Mutex<HashMap<String, Vec<String>>>,
    before: Option<Replay<'a>>,
}

impl<'a> Recorder<'a> {
    pub fn new(inner: &'a dyn Http) -> Self {
        Self { inner, seen: Mutex::new(HashMap::new()), before: None }
    }

    /// Deixa as fontes consultarem ([`Http::previous`]) o que o último sync guardou em `dir`.
    pub fn with_previous(mut self, dir: &'a Path) -> Self {
        self.before = Replay::load(dir).ok().flatten();
        self
    }

    fn note(&self, key: String, body: &[u8]) {
        self.seen.lock().unwrap().entry(sha(body)).or_default().push(key);
    }

    /// Índice pedido → arquivo, a partir do que a `raw_sink` gravou (`rel` → conteúdo).
    pub fn index(&self, written: &HashMap<String, String>) -> BTreeMap<String, String> {
        let seen = self.seen.lock().unwrap();
        let mut idx = BTreeMap::new();
        for (rel, s) in written {
            for k in seen.get(s).into_iter().flatten() {
                idx.insert(k.clone(), rel.clone());
            }
        }
        idx
    }
}

impl Http for Recorder<'_> {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        let body = self.inner.get(url, headers)?;
        self.note(key("GET", url, headers), &body);
        Ok(body)
    }

    fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>> {
        self.inner.post_json(url, body)
    }

    fn previous(&self, url: &str, headers: &[(&str, &str)]) -> Option<Vec<u8>> {
        let body = self.before.as_ref()?.get(url, headers).ok()?;
        // Reaproveitada também entra no índice (se a fonte a gravar de novo).
        self.note(key("GET", url, headers), &body);
        Some(body)
    }
}

/// Anota, para o índice, o conteúdo de cada arquivo gravado pela `raw_sink`.
#[derive(Default)]
pub struct Written(Mutex<HashMap<String, String>>);

impl Written {
    pub fn note(&self, rel: &str, bytes: &[u8]) {
        self.0.lock().unwrap().insert(rel.to_string(), sha(bytes));
    }

    pub fn into_inner(self) -> HashMap<String, String> {
        self.0.into_inner().unwrap()
    }
}

pub fn save_index(dir: &Path, idx: &BTreeMap<String, String>) -> Result<()> {
    crate::write_atomic(&dir.join(INDEX), &serde_json::to_vec(idx)?)
}

/// Responde os pedidos de um sync anterior a partir da `raw/`, sem rede.
pub struct Replay<'a> {
    dir: &'a Path,
    index: BTreeMap<String, String>,
}

impl<'a> Replay<'a> {
    /// `None` se a pasta não tem índice (nunca sincronizou com esta versão).
    pub fn load(dir: &'a Path) -> Result<Option<Self>> {
        let Ok(b) = std::fs::read(dir.join(INDEX)) else { return Ok(None) };
        let index = serde_json::from_slice(&b).context("ler raw/index.json")?;
        Ok(Some(Self { dir, index }))
    }
}

impl Http for Replay<'_> {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        let rel = self.index.get(&key("GET", url, headers)).with_context(|| format!("sem cópia de {url}"))?;
        read(self.dir, rel).with_context(|| format!("sem o arquivo {rel}"))
    }

    fn post_json(&self, url: &str, _body: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("sem cópia de POST {url}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;
    impl Http for Fixed {
        fn get(&self, url: &str, _h: &[(&str, &str)]) -> Result<Vec<u8>> {
            Ok(format!("corpo de {url}").into_bytes())
        }
        fn post_json(&self, _url: &str, _b: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
    }

    #[test]
    fn grava_comprimido_le_e_responde_sem_rede() {
        let dir = std::env::temp_dir().join(format!("tethys-raw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Arquivo antigo sem compressão: some quando o novo é gravado.
        std::fs::create_dir_all(dir.join("raw/x")).unwrap();
        std::fs::write(dir.join("raw/x/a.json"), b"velho").unwrap();

        let rec = Recorder::new(&Fixed);
        let written = Written::default();
        for (url, rel) in [("https://h/a", "raw/x/a.json"), ("https://h/b", "raw/x/b.json")] {
            let body = rec.get(url, &[("X-Language", "en")]).unwrap();
            write(&dir, rel, &body).unwrap();
            written.note(rel, &body);
        }
        save_index(&dir, &rec.index(&written.into_inner())).unwrap();

        assert!(!dir.join("raw/x/a.json").exists());
        assert_eq!(read(&dir, "raw/x/a.json").unwrap(), b"corpo de https://h/a");
        let replay = Replay::load(&dir).unwrap().unwrap();
        // Cabeçalho sem diferenciar maiúsculas; pedido desconhecido falha.
        assert_eq!(replay.get("https://h/b", &[("x-language", "en")]).unwrap(), b"corpo de https://h/b");
        assert!(replay.get("https://h/c", &[]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
