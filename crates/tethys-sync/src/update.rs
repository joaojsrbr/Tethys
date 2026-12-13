//! Atualização do app: o manifesto `latest.json` que o `scripts/release.js` publica em cada
//! release, a comparação de versões e o download conferido.
//!
//! Aqui fica só o que não depende de UI nem de Windows (testável em qualquer lugar). A troca dos
//! arquivos e o relançamento ficam no app (`tethys-app/src/updater.rs`). Plano completo:
//! `docs/AUTO_UPDATE_PLAN.md`.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::cmp::Ordering;

/// Repositório dos releases.
pub const REPO: &str = "joaojsrbr/Tethys";

/// Manifesto do último release (o GitHub redireciona para o asset do release mais recente; sem
/// API nem token, sem limite de taxa).
pub fn manifest_url() -> String {
    format!("https://github.com/{REPO}/releases/latest/download/latest.json")
}

/// Formato do manifesto que este app entende.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Manifest {
    pub schema: u32,
    pub app: String,
    pub version: String,
    #[serde(default = "stable")]
    pub channel: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
}

fn stable() -> String {
    "stable".into()
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Artifact {
    /// `portable` ou `installer`. Manifestos antigos (0.1.4 e antes) não têm: era só o zip.
    #[serde(default)]
    pub kind: Option<String>,
    pub target: String,
    pub file: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Forma em que o app foi distribuído.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Portable,
    Installer,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Portable => "portable",
            Kind::Installer => "installer",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Portable => "portátil",
            Kind::Installer => "instalado",
        }
    }
    /// Pela pasta do exe: o instalador deixa o `INSTALL_MARKER` ao lado dele.
    pub fn of_exe_dir(dir: &std::path::Path) -> Self {
        if dir.join(crate::INSTALL_MARKER).is_file() {
            Kind::Installer
        } else {
            Kind::Portable
        }
    }
}

/// Versão semver `MAJOR.MINOR.PATCH[-pre]`. Uma pré-versão vem antes da versão final
/// (`0.2.0-beta.1 < 0.2.0`); entre pré-versões, compara o texto por partes (números como número).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('v');
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (s, None),
        };
        let core = core.split('+').next()?;
        let mut it = core.split('.').map(|x| x.parse::<u64>().ok());
        let v = Version { major: it.next()??, minor: it.next()??, patch: it.next()??, pre };
        it.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(p) = &self.pre {
            write!(f, "-{p}")?;
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(o.major, o.minor, o.patch)).then_with(|| match (&self.pre, &o.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => {
                let (pa, pb): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
                for (x, y) in pa.iter().zip(&pb) {
                    let c = match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(m), Ok(n)) => m.cmp(&n),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        _ => x.cmp(y),
                    };
                    if c != Ordering::Equal {
                        return c;
                    }
                }
                pa.len().cmp(&pb.len())
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Uma versão nova disponível, já com o pacote certo para este app.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub version: Version,
    pub artifact: Artifact,
    /// URL absoluta do pacote.
    pub url: String,
    pub published_at: Option<String>,
}

/// Lê o manifesto e diz se há o que atualizar: versão maior que `current`, mesmo canal, mesmo
/// `target` e o pacote da mesma forma (`kind`). Manifesto de outro app ou de schema desconhecido
/// é erro (melhor não atualizar do que atualizar errado).
pub fn offer(manifest: &[u8], current: &str, channel: &str, target: &str, kind: Kind) -> Result<Option<Offer>> {
    let m: Manifest = serde_json::from_slice(manifest).context("latest.json inválido")?;
    if m.app != "tethys" {
        bail!("manifesto de outro app ({})", m.app);
    }
    if m.schema != SCHEMA {
        bail!("manifesto com formato {} (este app entende o {SCHEMA})", m.schema);
    }
    if m.channel != channel {
        return Ok(None);
    }
    let (Some(new), Some(cur)) = (Version::parse(&m.version), Version::parse(current)) else {
        bail!("versão ilegível no manifesto ({}) ou no app ({current})", m.version);
    };
    if new <= cur {
        return Ok(None);
    }
    // Sem `kind` (manifesto antigo), o único pacote era o portátil.
    let Some(a) = m.artifacts.iter().find(|a| a.target == target && a.kind.as_deref().unwrap_or("portable") == kind.key()) else {
        return Ok(None);
    };
    let url = if a.url.starts_with("https://") { a.url.clone() } else { format!("https://github.com/{REPO}/releases/download/v{}/{}", m.version, a.url) };
    Ok(Some(Offer { version: new, artifact: a.clone(), url, published_at: m.published_at.clone() }))
}

/// `sha256` em hexadecimal minúsculo.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Rede do updater (desktop): baixar o manifesto e o pacote, com progresso e retomada.
#[cfg(not(target_arch = "wasm32"))]
pub mod net {
    use super::*;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AO};
    use std::time::Duration;

    fn client(total: Duration) -> Result<reqwest::blocking::Client> {
        Ok(reqwest::blocking::Client::builder()
            .user_agent(concat!("TETHYS/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .timeout(total)
            .build()?)
    }

    /// Baixa o `latest.json` do último release.
    pub fn fetch_manifest() -> Result<Vec<u8>> {
        let r = client(Duration::from_secs(30))?.get(manifest_url()).send()?.error_for_status()?;
        Ok(r.bytes()?.to_vec())
    }

    /// Baixa o pacote para `dir` e confere tamanho e `sha256`. Retoma um `.part` que já exista
    /// (pedido com `Range`); `done` acompanha os bytes, para a barra de progresso. `cancel` para
    /// no meio, deixando o `.part` para a próxima vez. Devolve o arquivo final, conferido.
    pub fn download(offer: &Offer, dir: &Path, done: &AtomicU64, cancel: &AtomicBool) -> Result<PathBuf> {
        std::fs::create_dir_all(dir).with_context(|| format!("criar {}", dir.display()))?;
        let a = &offer.artifact;
        let fin = dir.join(&a.file);
        // Já baixado e certo (ex.: o app fechou entre baixar e aplicar).
        if fin.is_file() && std::fs::metadata(&fin)?.len() == a.size && sha256_hex(&std::fs::read(&fin)?) == a.sha256 {
            done.store(a.size, AO::Relaxed);
            return Ok(fin);
        }
        let part = dir.join(format!("{}.part", a.file));
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0).min(a.size);
        let mut req = client(Duration::from_secs(15 * 60))?.get(&offer.url);
        if have > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let mut resp = req.send()?.error_for_status()?;
        // 206: o servidor continuou de onde parou; 200: mandou tudo de novo.
        let resumed = have > 0 && resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut file = std::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
        let mut got = if resumed { have } else { 0 };
        done.store(got, AO::Relaxed);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if cancel.load(AO::Relaxed) {
                bail!("download cancelado");
            }
            let n = resp.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            got += n as u64;
            done.store(got, AO::Relaxed);
            if got > a.size {
                break;
            }
        }
        file.flush()?;
        drop(file);
        let bytes = std::fs::read(&part)?;
        if bytes.len() as u64 != a.size || sha256_hex(&bytes) != a.sha256 {
            // Corrompido ou trocado: não aproveita nada desta tentativa.
            let _ = std::fs::remove_file(&part);
            bail!("o pacote baixado não confere com o manifesto (tamanho ou sha256)");
        }
        std::fs::rename(&part, &fin)?;
        Ok(fin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versoes_comparam_como_semver() {
        assert!(v("0.1.10") > v("0.1.9"));
        assert!(v("v1.0.0") > v("0.9.9"));
        assert!(v("0.2.0-beta.1") < v("0.2.0"));
        assert!(v("0.2.0-beta.2") > v("0.2.0-beta.1"));
        assert!(v("0.2.0-beta.10") > v("0.2.0-beta.9"));
        assert!(v("0.2.0-alpha") < v("0.2.0-beta"));
        assert_eq!(v("0.1.4"), v("0.1.4"));
        assert!(Version::parse("0.1").is_none());
        assert!(Version::parse("0.1.x").is_none());
        assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
    }

    fn manifest(version: &str, kinds: &[&str]) -> Vec<u8> {
        let arts: Vec<String> = kinds
            .iter()
            .map(|k| {
                let kind = if k.is_empty() { String::new() } else { format!(r#""kind":"{k}","#) };
                format!(r#"{{{kind}"target":"windows-x64","file":"f-{k}","url":"f-{k}","size":3,"sha256":"x"}}"#)
            })
            .collect();
        format!(r#"{{"schema":1,"app":"tethys","version":"{version}","channel":"stable","artifacts":[{}]}}"#, arts.join(",")).into_bytes()
    }

    #[test]
    fn oferta_escolhe_o_pacote_da_mesma_forma() {
        let m = manifest("0.1.5", &["portable", "installer"]);
        let o = offer(&m, "0.1.4", "stable", "windows-x64", Kind::Installer).unwrap().unwrap();
        assert_eq!(o.artifact.file, "f-installer");
        assert_eq!(o.url, "https://github.com/joaojsrbr/Tethys/releases/download/v0.1.5/f-installer");
        let o = offer(&m, "0.1.4", "stable", "windows-x64", Kind::Portable).unwrap().unwrap();
        assert_eq!(o.artifact.file, "f-portable");
    }

    #[test]
    fn sem_oferta_quando_nao_ha_o_que_atualizar() {
        let m = manifest("0.1.5", &["portable"]);
        assert!(offer(&m, "0.1.5", "stable", "windows-x64", Kind::Portable).unwrap().is_none());
        assert!(offer(&m, "0.2.0", "stable", "windows-x64", Kind::Portable).unwrap().is_none());
        assert!(offer(&m, "0.1.4", "beta", "windows-x64", Kind::Portable).unwrap().is_none());
        assert!(offer(&m, "0.1.4", "stable", "linux-x64", Kind::Portable).unwrap().is_none());
        // Instalado não "atualiza" para o portátil.
        assert!(offer(&m, "0.1.4", "stable", "windows-x64", Kind::Installer).unwrap().is_none());
    }

    #[test]
    fn manifesto_antigo_sem_kind_vale_como_portatil() {
        let m = manifest("0.1.5", &[""]);
        assert!(offer(&m, "0.1.4", "stable", "windows-x64", Kind::Portable).unwrap().is_some());
        assert!(offer(&m, "0.1.4", "stable", "windows-x64", Kind::Installer).unwrap().is_none());
    }

    #[test]
    fn manifesto_estranho_e_erro() {
        let m = String::from_utf8(manifest("0.1.5", &["portable"])).unwrap();
        assert!(offer(m.replace(r#""schema":1"#, r#""schema":9"#).as_bytes(), "0.1.4", "stable", "windows-x64", Kind::Portable).is_err());
        assert!(offer(m.replace("tethys", "outro").as_bytes(), "0.1.4", "stable", "windows-x64", Kind::Portable).is_err());
        assert!(offer(b"{", "0.1.4", "stable", "windows-x64", Kind::Portable).is_err());
    }
}
