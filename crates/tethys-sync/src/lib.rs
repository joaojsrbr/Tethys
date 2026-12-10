//! # tethys-sync
//!
//! Motor único de sincronização do TETHYS.
//!
//! ```text
//! Fontes (Encore, ...) ──► normaliza ──► pasta do app ──► UI
//!                                         ├─ tethys.db  (SQLite: entidades por id, fichas, assets
//!                                         │              deduplicados pelo sha256, histórico de sync)
//!                                         └─ raw/...    (respostas brutas, para proveniência)
//! ```
//!
//! A UI nunca embute dado nem imagem de jogo: lê só daqui.

pub mod account;
pub mod convene;
pub mod db;
pub mod encore;
mod encore_more;
pub mod kuro_guides;
pub mod model;
pub mod nanoka;
pub mod source;
pub mod text;

use anyhow::{Context, Result};
use model::*;
use sha2::{Digest, Sha256};
use source::{AssetRequest, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Formato antigo (JSON + arquivos). Só lido uma vez, para importar no banco.
const LEGACY_LIBRARY: &str = "library.json";
const LEGACY_MANIFEST: &str = "manifest.json";
const LEGACY_DIRS: [&str; 3] = ["details", "weapons", "echoes"];

/// Importa a pasta no formato antigo (`library.json`, `details/`, `assets/`…) para o `tethys.db`,
/// sem rede. Só roda se o banco ainda não tem biblioteca. Os arquivos antigos não são apagados.
/// Devolve `true` se importou.
pub fn import_legacy(data_dir: &Path) -> Result<bool> {
    let Some(library) = read_json::<Library>(&data_dir.join(LEGACY_LIBRARY))? else { return Ok(false) };
    let mut conn = db::open(data_dir)?;
    if db::load_library(&conn)?.is_some() {
        return Ok(false);
    }
    let manifest = read_json::<Manifest>(&data_dir.join(LEGACY_MANIFEST))?.unwrap_or_default();
    let read_dir = |dir: &str| -> Vec<Vec<u8>> {
        fs::read_dir(data_dir.join(dir))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| fs::read(e.path()).ok())
            .collect()
    };
    let details: Vec<ResonatorDetail> = read_dir(LEGACY_DIRS[0]).iter().filter_map(|b| serde_json::from_slice(b).ok()).collect();
    let weapon_details: Vec<WeaponDetail> = read_dir(LEGACY_DIRS[1]).iter().filter_map(|b| serde_json::from_slice(b).ok()).collect();
    let echo_details: Vec<EchoDetail> = read_dir(LEGACY_DIRS[2]).iter().filter_map(|b| serde_json::from_slice(b).ok()).collect();
    // Assets: o conteúdo do arquivo é a verdade (sha recalculado); os que sumiram da pasta ficam de fora.
    let mut assets = BTreeMap::new();
    let mut new_blobs = vec![];
    for (path, e) in &manifest.assets {
        let Ok(bytes) = fs::read(data_dir.join(path)) else { continue };
        let entry = AssetEntry { url: e.url.clone(), bytes: bytes.len() as u64, sha256: sha256_hex(&bytes) };
        assets.insert(path.clone(), entry.clone());
        new_blobs.push(db::NewAsset { path: path.clone(), entry, bytes });
    }
    let summary = manifest.last_sync.clone().unwrap_or_else(|| SyncSummary { synced_at_unix: library.meta.synced_at_unix, ..Default::default() });
    db::write_snapshot(
        &mut conn,
        db::Snapshot {
            library: &library,
            details: &details,
            weapon_details: &weapon_details,
            echo_details: &echo_details,
            assets: &assets,
            new_blobs,
            summary: &summary,
        },
    )?;
    Ok(true)
}

/// Pasta padrão do app no Windows: `%LOCALAPPDATA%\TETHYS`. Fora do Windows: `./data/app`.
pub fn default_data_dir() -> PathBuf {
    std::env::var_os("TETHYS_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("TETHYS")))
        .unwrap_or_else(|| PathBuf::from("data/app"))
}

#[derive(Debug, Clone)]
pub struct SyncOptions {
    pub data_dir: PathBuf,
    /// Primeiro idioma = idioma principal (nomes em "Novidades").
    pub langs: Vec<String>,
    /// Baixa de novo mesmo os assets que já estão na pasta.
    pub force_assets: bool,
    pub concurrency: usize,
    /// Fontes ligadas. A Encore é a base (nomes, textos, imagens) e está sempre ligada.
    pub sources: SourceSet,
}

/// Quais fontes complementares entram no sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SourceSet {
    /// Nanoka: armas recomendadas, EXP por nível e EXP dos materiais.
    pub nanoka: bool,
    /// Guias da plataforma oficial da Kuro: equipes recomendadas.
    pub kuro_guides: bool,
}

impl Default for SourceSet {
    fn default() -> Self {
        Self { nanoka: true, kuro_guides: true }
    }
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self { data_dir: default_data_dir(), langs: vec!["pt".into(), "en".into()], force_assets: false, concurrency: 12, sources: SourceSet::default() }
    }
}

#[derive(Debug, Clone)]
pub enum SyncEvent {
    Stage(Stage),
    Fetching { source: String, files: usize },
    Assets { done: usize, total: usize, downloaded: usize, reused: usize, failed: usize },
    Finished(SyncSummary),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    FetchingSources,
    Assets,
    Writing,
}

/// Roda uma sincronização completa com as fontes padrão.
pub fn sync(opts: &SyncOptions, on_event: &(dyn Fn(SyncEvent) + Sync)) -> Result<SyncSummary> {
    let mut sources: Vec<Box<dyn Source>> = vec![Box::new(encore::Encore::default())];
    if opts.sources.nanoka {
        sources.push(Box::new(nanoka::Nanoka::default()));
    }
    if opts.sources.kuro_guides {
        sources.push(Box::new(kuro_guides::KuroGuides::default()));
    }
    sync_with(opts, &sources, on_event)
}

pub fn sync_with(opts: &SyncOptions, sources: &[Box<dyn Source>], on_event: &(dyn Fn(SyncEvent) + Sync)) -> Result<SyncSummary> {
    let started = Instant::now();
    let dir = &opts.data_dir;
    fs::create_dir_all(dir).with_context(|| format!("criar pasta do app {}", dir.display()))?;
    let http = reqwest::blocking::Client::builder()
        .user_agent(concat!("TETHYS/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()?;

    // 1. Fontes
    on_event(SyncEvent::Stage(Stage::FetchingSources));
    let mut lib = Library {
        schema: LIBRARY_SCHEMA,
        meta: LibraryMeta { synced_at_unix: now_unix(), langs: opts.langs.clone(), sources: vec![] },
        elements: vec![],
        weapon_types: vec![],
        resonators: vec![],
        weapons: vec![],
        items: vec![],
        echoes: vec![],
        sonatas: vec![],
        monsters: vec![],
        regions: vec![],
        index: Default::default(),
    };
    let mut details: Vec<ResonatorDetail> = vec![];
    let mut details_failed: Vec<String> = vec![];
    let mut weapon_details: Vec<WeaponDetail> = vec![];
    let mut echo_details: Vec<EchoDetail> = vec![];
    let mut wanted: BTreeMap<AssetPath, AssetRequest> = BTreeMap::new();
    let mut extras: Vec<source::ResonatorExtra> = vec![];
    let mut aliases: Vec<(u32, u32)> = vec![];
    let mut item_exp = vec![];
    for (i, src) in sources.iter().enumerate() {
        let src_info = src.info(&opts.langs);
        let src_name = src_info.name.clone();
        let fetched = AtomicUsize::new(0);
        let raw_sink = |rel: &str, bytes: &[u8]| {
            write_atomic(&dir.join(rel), bytes)?;
            let n = fetched.fetch_add(1, Ordering::Relaxed) + 1;
            on_event(SyncEvent::Fetching { source: src_name.clone(), files: n });
            Ok(())
        };
        // A primeira fonte é a base: se falhar, o sync falha. As outras só complementam; uma
        // falha delas vira aviso e o resto do arquivo segue.
        let batch = match src.fetch(&http, &opts.langs, &raw_sink) {
            Ok(b) => b,
            Err(e) if i > 0 => {
                details_failed.push(format!("{src_name}: {e:#}"));
                continue;
            }
            Err(e) => return Err(e),
        };
        lib.meta.sources.push(src_info);
        extras.extend(batch.resonator_extras);
        aliases.extend(batch.id_aliases);
        item_exp.extend(batch.item_exp);
        lib.elements.extend(batch.elements);
        lib.weapon_types.extend(batch.weapon_types);
        lib.resonators.extend(batch.resonators);
        details.extend(batch.details);
        lib.weapons.extend(batch.weapons);
        weapon_details.extend(batch.weapon_details);
        lib.items.extend(batch.items);
        lib.echoes.extend(batch.echoes);
        lib.sonatas.extend(batch.sonatas);
        lib.monsters.extend(batch.monsters);
        lib.regions.extend(batch.regions);
        echo_details.extend(batch.echo_details);
        details_failed.extend(batch.details_failed);
        for a in batch.assets {
            wanted.entry(a.path.clone()).or_insert(a);
        }
    }

    // Ids que só uma fonte usa (a outra variante do Rover, por exemplo) viram o equivalente que a
    // biblioteca conhece, no dono do complemento e dentro dos times.
    let known: BTreeSet<u32> = lib.resonators.iter().map(|r| r.id).collect();
    let canon = |id: u32| -> u32 {
        if known.contains(&id) {
            return id;
        }
        aliases.iter().find_map(|&(a, b)| if a == id && known.contains(&b) { Some(b) } else if b == id && known.contains(&a) { Some(a) } else { None }).unwrap_or(id)
    };
    for x in extras.iter_mut() {
        x.id = canon(x.id);
        if let Some(t) = x.team.as_mut() {
            kuro_guides::canon_team(t, x.id, &canon);
        }
    }
    // Complementos por id (só preenchem campos vazios; nunca trocam o que a base trouxe).
    for x in extras {
        if let Some(d) = details.iter_mut().find(|d| d.id == x.id) {
            if d.recommended_weapons.is_empty() {
                d.recommended_weapons = x.recommended_weapons;
            }
            if d.level_exp.is_empty() {
                d.level_exp = x.level_exp;
            }
            if d.team.is_none() {
                d.team = x.team;
            }
        }
    }
    for (id, exp) in item_exp {
        if let Some(it) = lib.items.iter_mut().find(|it| it.id == id) {
            it.exp.get_or_insert(exp);
        }
    }

    // 2. Assets: reaproveita o que já está no banco (mesmo URL e blob presente)
    on_event(SyncEvent::Stage(Stage::Assets));
    // Pasta ainda no formato antigo: importa antes, para reaproveitar os assets sem baixar de novo.
    import_legacy(dir)?;
    let mut conn = db::open(dir)?;
    let old_library = db::load_library(&conn)?;
    let previous = db::load_manifest(&conn)?;
    // Só os assets cujo blob ainda existe contam como reaproveitáveis.
    let stored: BTreeSet<String> = db::asset_index(&conn)?.into_values().map(|a| a.sha256).collect();
    let total = wanted.len();
    let (done, downloaded, reused) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let entries: Mutex<BTreeMap<AssetPath, AssetEntry>> = Mutex::new(BTreeMap::new());
    // Conteúdo novo, deduplicado pelo sha256 (a fonte repete a mesma imagem em caminhos diferentes).
    let new_blobs: Mutex<HashMap<String, db::NewAsset>> = Mutex::new(HashMap::new());
    let failed: Mutex<Vec<String>> = Mutex::new(vec![]);
    let queue: Mutex<Vec<&AssetRequest>> = Mutex::new(wanted.values().collect());
    let report = || {
        on_event(SyncEvent::Assets {
            done: done.load(Ordering::Relaxed),
            total,
            downloaded: downloaded.load(Ordering::Relaxed),
            reused: reused.load(Ordering::Relaxed),
            failed: failed.lock().unwrap().len(),
        })
    };
    report();
    std::thread::scope(|s| {
        for _ in 0..opts.concurrency.max(1) {
            s.spawn(|| loop {
                let Some(req) = queue.lock().unwrap().pop() else { break };
                let cached = previous.assets.get(&req.path).filter(|e| e.url == req.url && stored.contains(&e.sha256));
                match (cached, opts.force_assets) {
                    (Some(e), false) => {
                        entries.lock().unwrap().insert(req.path.clone(), e.clone());
                        reused.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => match download(&http, &req.url) {
                        Ok(bytes) => {
                            let entry = AssetEntry { url: req.url.clone(), bytes: bytes.len() as u64, sha256: sha256_hex(&bytes) };
                            entries.lock().unwrap().insert(req.path.clone(), entry.clone());
                            let mut blobs = new_blobs.lock().unwrap();
                            if !blobs.contains_key(&entry.sha256) {
                                blobs.insert(entry.sha256.clone(), db::NewAsset { path: req.path.clone(), entry, bytes });
                            }
                            downloaded.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(e) => failed.lock().unwrap().push(format!("{}: {e:#}", req.url)),
                    },
                }
                done.fetch_add(1, Ordering::Relaxed);
                report();
            });
        }
    });
    let entries = entries.into_inner().unwrap();
    let new_blobs: Vec<db::NewAsset> = new_blobs.into_inner().unwrap().into_values().collect();
    let failed = failed.into_inner().unwrap();

    // Referência a asset que falhou vira None: a UI mostra o estado "sem imagem", nunca um placeholder inventado.
    let ok = |p: &mut Option<AssetPath>| {
        if p.as_ref().is_some_and(|p| !entries.contains_key(p)) {
            *p = None;
        }
    };
    lib.elements.iter_mut().for_each(|e| ok(&mut e.icon));
    lib.weapon_types.iter_mut().for_each(|w| ok(&mut w.icon));
    lib.resonators.iter_mut().for_each(|r| ok(&mut r.icon));
    for d in &mut details {
        d.assets_mut().into_iter().for_each(ok);
    }
    lib.weapons.iter_mut().for_each(|w| ok(&mut w.icon));
    lib.items.iter_mut().for_each(|w| ok(&mut w.icon));
    lib.echoes.iter_mut().for_each(|w| ok(&mut w.icon));
    lib.sonatas.iter_mut().for_each(|w| ok(&mut w.icon));
    lib.monsters.iter_mut().for_each(|m| {
        ok(&mut m.icon);
        ok(&mut m.element_icon);
    });
    lib.regions.iter_mut().for_each(|r| ok(&mut r.logo));
    for d in &mut echo_details {
        d.assets_mut().into_iter().for_each(ok);
    }
    for d in &mut weapon_details {
        d.assets_mut().into_iter().for_each(ok);
    }

    // 3. Diferença com a sincronização anterior ("Novidades")
    on_event(SyncEvent::Stage(Stage::Writing));
    let primary = opts.langs.first().cloned().unwrap_or_else(|| "en".into());
    let name_of = |r: &Resonator| r.name.get(&primary).or_else(|| r.name.values().next()).cloned().unwrap_or_default();
    let (added, removed) = match old_library {
        Some(old) => {
            let old_ids: BTreeSet<u32> = old.resonators.iter().map(|r| r.id).collect();
            let new_ids: BTreeSet<u32> = lib.resonators.iter().map(|r| r.id).collect();
            (
                lib.resonators.iter().filter(|r| !old_ids.contains(&r.id)).map(name_of).collect(),
                old.resonators.iter().filter(|r| !new_ids.contains(&r.id)).map(name_of).collect(),
            )
        }
        None => (vec![], vec![]),
    };

    let summary = SyncSummary {
        synced_at_unix: lib.meta.synced_at_unix,
        duration_ms: started.elapsed().as_millis() as u64,
        resonators: lib.resonators.len(),
        assets_total: total,
        assets_downloaded: downloaded.into_inner(),
        assets_reused: reused.into_inner(),
        assets_failed: failed,
        details: details.len(),
        details_failed,
        weapons: lib.weapons.len(),
        echoes: lib.echoes.len(),
        monsters: lib.monsters.len(),
        added,
        removed,
    };
    db::write_snapshot(
        &mut conn,
        db::Snapshot {
            library: &lib,
            details: &details,
            weapon_details: &weapon_details,
            echo_details: &echo_details,
            assets: &entries,
            new_blobs,
            summary: &summary,
        },
    )
    .context("gravar tethys.db")?;
    on_event(SyncEvent::Finished(summary.clone()));
    Ok(summary)
}

fn download(http: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    let mut last = None;
    for attempt in 0..3 {
        match http.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()) {
            Ok(b) => return Ok(b.to_vec()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(300 * (attempt + 1)));
            }
        }
    }
    Err(last.unwrap().into())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).with_context(|| format!("escrever {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("mover para {}", path.display()))?;
    Ok(())
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(serde_json::from_slice(&b).with_context(|| format!("ler {}", path.display()))?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
