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
pub mod film;
pub mod game_input;
mod encore_more;
pub mod http;
pub mod dpr_sheet;
mod echo_element;
pub mod echo_tables;
pub mod kuro_guides;
pub mod model;
pub mod nanoka;
pub mod overlay;
pub mod pack;
pub mod raw;
pub mod run;
pub mod series;
pub mod source;
pub mod target;
pub mod text;
pub mod update;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod web_proto;

use anyhow::{Context, Result};
use http::Http;
use model::*;
use sha2::{Digest, Sha256};
use source::{AssetRequest, Source};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg_attr(target_arch = "wasm32", allow(unused_imports))]
use std::sync::Mutex;
use web_time::{Instant, SystemTime, UNIX_EPOCH};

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

/// Marcador que o instalador grava ao lado do exe: o auto-update usa isso para baixar o
/// instalador em vez do portátil.
pub const INSTALL_MARKER: &str = "tethys.installed";

/// Pasta padrão do app:
/// 1. `TETHYS_DATA_DIR`, quando definida;
/// 2. `<workspace>/data/app`, somente em desenvolvimento (exe dentro de `target/` do Cargo);
/// 3. `<pasta do exe>/data`, tanto na versão portátil quanto na instalada (dentro da própria
///    pasta onde o app está/foi instalado), se a pasta aceitar escrita;
/// 4. `%LOCALAPPDATA%\Tethys` (ou `./data/app`), somente como reserva se a pasta do executável
///    for somente-leitura (ex.: instalado em `Program Files` sem permissão de escrita).
pub fn default_data_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(l) = &local {
        rename_legacy_app_dir(l);
    }
    resolve_default_data_dir(std::env::var_os("TETHYS_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from), exe.as_deref(), local, dir_is_writable)
}

/// Nome da pasta de dados em `%LOCALAPPDATA%` (até a 0.1.4 era `TETHYS`).
pub const APP_DIR: &str = "Tethys";
const LEGACY_APP_DIR: &str = "TETHYS";

/// Renomeia `<local>\TETHYS` para `<local>\Tethys`. O Windows não diferencia maiúsculas, então
/// a troca de caixa passa por um nome temporário. Falhou (pasta em uso)? Fica como está: o nome
/// antigo continua achando a mesma pasta, e a próxima abertura tenta de novo.
pub fn rename_legacy_app_dir(local: &Path) {
    // `exists()` não diz a caixa do nome: só a listagem mostra o nome gravado no disco.
    let Ok(rd) = fs::read_dir(local) else { return };
    let legacy = rd.filter_map(|e| e.ok()).any(|e| e.file_name() == LEGACY_APP_DIR && e.path().is_dir());
    if !legacy {
        return;
    }
    let (old, new) = (local.join(LEGACY_APP_DIR), local.join(APP_DIR));
    // Sistema que diferencia maiúsculas com as duas pastas: não mistura.
    if fs::read_dir(local).is_ok_and(|rd| rd.filter_map(|e| e.ok()).any(|e| e.file_name() == APP_DIR)) {
        return;
    }
    let tmp = local.join(format!("{APP_DIR}.tmp-{}", std::process::id()));
    if fs::rename(&old, &tmp).is_ok() && fs::rename(&tmp, &new).is_err() {
        let _ = fs::rename(&tmp, &old);
    }
}

fn cargo_workspace_root(exe_path: &Path) -> Option<PathBuf> {
    for anc in exe_path.ancestors() {
        if anc.file_name().is_some_and(|n| n == "target") {
            if let Some(root) = anc.parent().filter(|p| p.join("Cargo.toml").is_file()) {
                return Some(root.to_path_buf());
            }
        }
    }
    None
}

// No navegador `File` é um tipo vazio (sem `Drop`); no desktop o `drop` fecha antes de apagar.
#[cfg_attr(target_arch = "wasm32", allow(clippy::drop_non_drop, dropping_references))]
fn dir_is_writable(dir: &Path) -> bool {
    let probe_dir = if dir.is_dir() {
        dir
    } else {
        match dir.parent() {
            Some(p) if p.is_dir() => p,
            _ => return false,
        }
    };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let probe = probe_dir.join(format!(".tethys-write-probe-{}-{stamp}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn resolve_default_data_dir(
    env_dir: Option<PathBuf>,
    exe_path: Option<&Path>,
    local_app_data: Option<PathBuf>,
    is_writable: impl Fn(&Path) -> bool,
) -> PathBuf {
    if let Some(dir) = env_dir {
        return dir;
    }
    if let Some(exe) = exe_path {
        if let Some(root) = cargo_workspace_root(exe) {
            return root.join("data").join("app");
        }
        // Portátil e instalado: os dados ficam em `<pasta do exe>\data` (na pasta do portátil ou
        // na pasta onde o instalador colocou o app). Só cai para `%LOCALAPPDATA%\Tethys` se a
        // pasta do executável for somente-leitura (ex.: `C:\Program Files\Tethys` sem admin).
        if let Some(exe_dir) = exe.parent().filter(|p| !p.as_os_str().is_empty()) {
            let beside = exe_dir.join("data");
            if is_writable(&beside) {
                return beside;
            }
        }
    }
    local_app_data
        .map(|p| p.join(APP_DIR))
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
    /// Guias da plataforma oficial da Kuro: equipes e builds recomendadas.
    pub kuro_guides: bool,
    /// Tabelas do cliente do jogo (dump público): o sistema de ecos da Oficina.
    pub echo_tables: bool,
    /// Planilha da comunidade com o dano por rotação de cada time.
    pub dpr_sheet: bool,
}

impl Default for SourceSet {
    fn default() -> Self {
        Self { nanoka: true, kuro_guides: true, echo_tables: true, dpr_sheet: true }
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

/// As fontes ligadas em `set`, com a base (Encore) primeiro.
pub fn default_sources(set: SourceSet) -> Vec<Box<dyn Source>> {
    let mut sources: Vec<Box<dyn Source>> = vec![Box::new(encore::Encore::default())];
    if set.nanoka {
        sources.push(Box::new(nanoka::Nanoka::default()));
    }
    if set.kuro_guides {
        sources.push(Box::new(kuro_guides::KuroGuides::default()));
    }
    if set.echo_tables {
        sources.push(Box::new(echo_tables::EchoTables::default()));
    }
    if set.dpr_sheet {
        sources.push(Box::new(dpr_sheet::DprSheet::default()));
    }
    sources
}

/// Roda uma sincronização completa com as fontes padrão.
#[cfg(not(target_arch = "wasm32"))]
pub fn sync(opts: &SyncOptions, on_event: &(dyn Fn(SyncEvent) + Sync)) -> Result<SyncSummary> {
    sync_with(opts, &default_sources(opts.sources), on_event)
}

/// Sincronização completa no desktop: as três fases ([`collect`], assets, [`finish`]) com o
/// `reqwest` e downloads em paralelo. No navegador as fases rodam separadas (rede no Web Worker,
/// gravação na página).
#[cfg(not(target_arch = "wasm32"))]
pub fn sync_with(opts: &SyncOptions, sources: &[Box<dyn Source>], on_event: &(dyn Fn(SyncEvent) + Sync)) -> Result<SyncSummary> {
    let started = Instant::now();
    let dir = &opts.data_dir;
    http::ensure_dir(dir)?;
    // Biblioteca apagada por mudança de esquema (imagens mantidas): refaz da `raw/`, sem rede.
    if !opts.force_assets && needs_rebuild(dir)? {
        match rebuild_offline(opts, sources, started, on_event) {
            Ok(s) => return Ok(s),
            Err(e) => eprintln!("TETHYS: reconstrução sem rede não deu ({e:#}); sincronizando pela internet"),
        }
    }
    let net = http::native::Reqwest::new()?;
    // Respostas guardadas comprimidas, e o índice pedido → arquivo para reconstruir sem rede.
    let http = raw::Recorder::new(&net).with_previous(dir);
    let written = raw::Written::default();
    let raw_sink = |rel: &str, bytes: &[u8]| {
        written.note(rel, bytes);
        raw::write(dir, rel, bytes)
    };
    let collected = collect(&opts.langs, sources, &http, &raw_sink, on_event)?;
    if let Err(e) = raw::save_index(dir, &http.index(&written.into_inner())) {
        eprintln!("TETHYS: índice da raw/ não gravado: {e:#}");
    }

    // 2. Assets: reaproveita o que já está no banco (mesmo URL e blob presente)
    on_event(SyncEvent::Stage(Stage::Assets));
    // Pasta ainda no formato antigo: importa antes, para reaproveitar os assets sem baixar de novo.
    import_legacy(dir)?;
    let mut conn = db::open(dir)?;
    let plan = plan_assets(&conn, &collected.wanted, opts.force_assets)?;
    let total = collected.wanted.len();
    let downloads = Mutex::new(Downloads::reusing(plan.reuse));
    on_event(downloads.lock().unwrap().event(total));
    http::par_for_each(plan.download, opts.concurrency.max(1), |req| {
        let got = download(&http, &req.url);
        let ev = {
            let mut d = downloads.lock().unwrap();
            d.add(&req, got);
            d.event(total)
        };
        on_event(ev);
    });
    finish(&mut conn, &opts.langs, collected, downloads.into_inner().unwrap(), started, on_event)
}

/// O banco está sem biblioteca mas ainda tem as imagens de antes (o esquema mudou e só as
/// tabelas da biblioteca foram refeitas), e a `raw/` tem o índice do último sync.
#[cfg(not(target_arch = "wasm32"))]
fn needs_rebuild(dir: &Path) -> Result<bool> {
    if !dir.join(raw::INDEX).is_file() || !db::db_path(dir).is_file() {
        return Ok(false);
    }
    let conn = db::open(dir)?;
    let kept: i64 = conn.query_row("SELECT count(*) FROM asset", [], |r| r.get(0))?;
    Ok(kept > 0 && db::load_library(&conn)?.is_none())
}

/// Refaz a biblioteca com as respostas guardadas na `raw/` e as imagens que ficaram no banco,
/// sem rede. Falha (sem gravar nada) se a fonte principal não tiver cópia ou faltar imagem.
#[cfg(not(target_arch = "wasm32"))]
pub fn rebuild_offline(opts: &SyncOptions, sources: &[Box<dyn Source>], started: Instant, on_event: &(dyn Fn(SyncEvent) + Sync)) -> Result<SyncSummary> {
    let dir = &opts.data_dir;
    let replay = raw::Replay::load(dir)?.context("sem raw/index.json")?;
    // Falhas parciais aqui são as mesmas do último sync (só ele está guardado).
    let mut collected = collect(&opts.langs, sources, &replay, &|_, _| Ok(()), on_event)?;
    // Os dados são do último sync de verdade (quando o índice foi gravado), não de agora.
    if let Some(t) = std::fs::metadata(dir.join(raw::INDEX)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
        collected.library.meta.synced_at_unix = t.as_secs();
    }
    on_event(SyncEvent::Stage(Stage::Assets));
    let mut conn = db::open(dir)?;
    let plan = plan_assets(&conn, &collected.wanted, false)?;
    // Algumas imagens a fonte nunca entrega (404 em todo sync): as que o último sync viu faltar na
    // fonte continuam assim; o resto vira falha. Faltando muitas, as imagens não ficaram no banco:
    // melhor baixar.
    let tolerated = (collected.wanted.len() / 100).max(5);
    anyhow::ensure!(plan.download.len() <= tolerated, "faltam {} imagens no banco", plan.download.len());
    let known_missing: BTreeSet<String> = db::load_manifest(&conn).ok().and_then(|m| m.last_sync).map(|s| s.assets_missing.into_iter().collect()).unwrap_or_default();
    let mut downloads = Downloads::reusing(plan.reuse);
    for req in &plan.download {
        if known_missing.contains(&req.url) {
            downloads.add_missing(req);
        } else {
            downloads.add(req, Err(anyhow::anyhow!("sem cópia no banco")));
        }
    }
    on_event(downloads.event(collected.wanted.len()));
    finish(&mut conn, &opts.langs, collected, downloads, started, on_event)
}

/// Fase 1 do sync: o que as fontes trouxeram, já juntado, e os assets que a biblioteca usa.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Collected {
    pub library: Library,
    pub details: Vec<ResonatorDetail>,
    pub details_failed: Vec<String>,
    pub weapon_details: Vec<WeaponDetail>,
    pub echo_details: Vec<EchoDetail>,
    pub wanted: Vec<AssetRequest>,
}

/// Fase 1: consulta as fontes (a primeira é a base) e junta tudo. `raw_sink` guarda as respostas
/// brutas (no navegador, nada).
pub fn collect(
    langs: &[String],
    sources: &[Box<dyn Source>],
    http: &dyn Http,
    raw_sink: &(dyn Fn(&str, &[u8]) -> Result<()> + Sync),
    on_event: &(dyn Fn(SyncEvent) + Sync),
) -> Result<Collected> {
    on_event(SyncEvent::Stage(Stage::FetchingSources));
    let mut lib = Library {
        schema: LIBRARY_SCHEMA,
        meta: LibraryMeta { synced_at_unix: now_unix(), langs: langs.to_vec(), sources: vec![] },
        elements: vec![],
        weapon_types: vec![],
        resonators: vec![],
        weapons: vec![],
        items: vec![],
        echoes: vec![],
        sonatas: vec![],
        monsters: vec![],
        regions: vec![],
        echo_system: None,
        measured: vec![],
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
    let mut item_origin = vec![];
    let mut measured = vec![];
    for (i, src) in sources.iter().enumerate() {
        let src_info = src.info(langs);
        let src_name = src_info.name.clone();
        let fetched = AtomicUsize::new(0);
        let sink = |rel: &str, bytes: &[u8]| {
            raw_sink(rel, bytes)?;
            let n = fetched.fetch_add(1, Ordering::Relaxed) + 1;
            on_event(SyncEvent::Fetching { source: src_name.clone(), files: n });
            Ok(())
        };
        // A primeira fonte é a base: se falhar, o sync falha. As outras só complementam; uma
        // falha delas vira aviso e o resto do arquivo segue.
        let batch = match src.fetch(http, langs, &sink) {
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
        item_origin.extend(batch.item_origin);
        measured.extend(batch.measured);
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
        if batch.echo_system.is_some() {
            lib.echo_system = batch.echo_system;
        }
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
        for g in x.guides.iter_mut().chain(x.build.as_mut()) {
            kuro_guides::canon_slots(&mut g.team, x.id, &canon);
        }
    }
    // Quem a fonte principal ainda não traduziu fica com o texto em inglês, e o que não tem texto nem número sai.
    for d in &mut details {
        let texts = extras.iter().find(|x| x.id == d.id && !x.skill_texts.is_empty()).map(|x| x.skill_texts.as_slice()).unwrap_or_default();
        encore::fill_texts(d, texts);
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
            if d.build.is_none() {
                d.build = x.build;
            }
            if d.guides.is_empty() {
                d.guides = x.guides;
            }
            if d.damage.is_empty() {
                d.damage = x.damage;
            }
            d.tune_boost = d.tune_boost.max(x.tune_boost);
        }
    }
    for (id, exp) in item_exp {
        if let Some(it) = lib.items.iter_mut().find(|it| it.id == id) {
            it.exp.get_or_insert(exp);
        }
    }
    for o in item_origin {
        if let Some(it) = lib.items.iter_mut().find(|it| it.id == o.id) {
            it.tag = it.tag.or(o.tag);
            if it.sources.is_empty() {
                it.sources = o.sources;
            }
        }
    }
    // A planilha escreve nomes: só com todo mundo na lista dá para saber quem é quem.
    lib.measured = dpr_sheet::resolve(measured, &lib.resonators);
    Ok(Collected { library: lib, details, details_failed, weapon_details, echo_details, wanted: wanted.into_values().collect() })
}

/// Fase 2a: o que dá para reaproveitar do banco (mesmo URL e blob ainda presente) e o que precisa
/// baixar.
pub struct AssetPlan {
    pub reuse: BTreeMap<AssetPath, AssetEntry>,
    pub download: Vec<AssetRequest>,
}

pub fn plan_assets(conn: &rusqlite::Connection, wanted: &[AssetRequest], force: bool) -> Result<AssetPlan> {
    let previous = db::load_manifest(conn)?;
    let stored: BTreeSet<String> = db::asset_index(conn)?.into_values().map(|a| a.sha256).collect();
    let mut plan = AssetPlan { reuse: BTreeMap::new(), download: vec![] };
    for req in wanted {
        match previous.assets.get(&req.path).filter(|e| !force && e.url == req.url && stored.contains(&e.sha256)) {
            Some(e) => {
                plan.reuse.insert(req.path.clone(), e.clone());
            }
            None => plan.download.push(req.clone()),
        }
    }
    Ok(plan)
}

/// Fase 2b: o resultado dos assets, montado conforme os downloads terminam.
#[derive(Default)]
pub struct Downloads {
    entries: BTreeMap<AssetPath, AssetEntry>,
    /// Conteúdo novo, deduplicado pelo sha256 (a fonte repete a mesma imagem em caminhos diferentes).
    new_blobs: HashMap<String, db::NewAsset>,
    failed: Vec<String>,
    /// URLs que a própria fonte não tem (404): não é falha nossa, nem de rede.
    missing: Vec<String>,
    downloaded: usize,
    reused: usize,
}

/// Erro de "não existe" (HTTP 404), no texto do `ureq` (desktop) ou do `fetch` (web).
fn is_not_found(e: &anyhow::Error) -> bool {
    let s = format!("{e:#}");
    s.contains("404 Not Found") || s.contains("HTTP 404")
}

impl Downloads {
    pub fn reusing(reuse: BTreeMap<AssetPath, AssetEntry>) -> Self {
        Self { reused: reuse.len(), entries: reuse, ..Default::default() }
    }

    pub fn add(&mut self, req: &AssetRequest, got: Result<Vec<u8>>) {
        match got {
            Ok(bytes) => {
                let entry = AssetEntry { url: req.url.clone(), bytes: bytes.len() as u64, sha256: sha256_hex(&bytes) };
                self.entries.insert(req.path.clone(), entry.clone());
                self.new_blobs.entry(entry.sha256.clone()).or_insert(db::NewAsset { path: req.path.clone(), entry, bytes });
                self.downloaded += 1;
            }
            Err(e) if is_not_found(&e) => self.missing.push(req.url.clone()),
            Err(e) => self.failed.push(format!("{}: {e:#}", req.url)),
        }
    }

    /// Imagem que a fonte não tem (sabido de antes, sem pedir de novo).
    pub fn add_missing(&mut self, req: &AssetRequest) {
        self.missing.push(req.url.clone());
    }

    pub fn event(&self, total: usize) -> SyncEvent {
        SyncEvent::Assets {
            done: self.reused + self.downloaded + self.failed.len() + self.missing.len(),
            total,
            downloaded: self.downloaded,
            reused: self.reused,
            failed: self.failed.len(),
        }
    }
}

/// Fase 3: limpa referências a assets que falharam, calcula as novidades e grava o banco.
pub fn finish(
    conn: &mut rusqlite::Connection,
    langs: &[String],
    collected: Collected,
    downloads: Downloads,
    started: Instant,
    on_event: &(dyn Fn(SyncEvent) + Sync),
) -> Result<SyncSummary> {
    let Collected { library: mut lib, mut details, details_failed, mut weapon_details, mut echo_details, wanted } = collected;
    let total = wanted.len();
    let old_library = db::load_library(conn)?;
    let Downloads { mut entries, new_blobs, failed, missing, downloaded, reused } = downloads;
    let new_blobs: Vec<db::NewAsset> = new_blobs.into_values().collect();

    // Ficha que não veio neste sync (tempo esgotado, rede caída) fica a do sync anterior, com as
    // imagens que ela já tinha: uma falha de rede não apaga dado real. O aviso continua no resumo.
    let have: BTreeSet<u32> = details.iter().map(|d| d.id).collect();
    let lost: Vec<u32> = lib.resonators.iter().filter(|r| !have.contains(&r.id)).map(|r| r.id).collect();
    if !lost.is_empty() {
        let old_assets = db::asset_entries(conn)?;
        for id in lost {
            let Some(mut d) = db::load_detail(conn, id)? else { continue };
            for p in d.assets_mut().into_iter().flatten() {
                if !entries.contains_key(p) {
                    if let Some(e) = old_assets.get(p) {
                        entries.insert(p.clone(), e.clone());
                    }
                }
            }
            if let Some(r) = lib.resonators.iter_mut().find(|r| r.id == id) {
                r.has_detail = true;
            }
            details.push(d);
        }
        details.sort_by_key(|d| d.id);
    }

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
    let primary = langs.first().cloned().unwrap_or_else(|| "en".into());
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
        assets_downloaded: downloaded,
        assets_reused: reused,
        assets_failed: failed,
        assets_missing: missing,
        details: details.len(),
        details_failed,
        weapons: lib.weapons.len(),
        echoes: lib.echoes.len(),
        monsters: lib.monsters.len(),
        added,
        removed,
    };
    db::write_snapshot(
        conn,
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

#[cfg(not(target_arch = "wasm32"))]
fn download(http: &dyn Http, url: &str) -> Result<Vec<u8>> {
    let mut last = None;
    for attempt in 0..3 {
        match http.get(url, &[]) {
            Ok(b) => return Ok(b),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(300 * (attempt + 1)));
            }
        }
    }
    Err(last.unwrap())
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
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
        // No navegador não há sistema de arquivos (`Unsupported`): é o mesmo que não existir.
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::Unsupported) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Batch;

    #[test]
    fn default_data_dir_cria_pasta_data_ao_lado_do_exe_na_release() {
        let exe = Path::new(r"D:\projetos\TETHYS\dist\0.1.2\tethys-0.1.2-windows-x64\tethys.exe");
        let got = resolve_default_data_dir(None, Some(exe), Some(PathBuf::from(r"C:\Users\u\AppData\Local")), |_| true);
        assert_eq!(got, PathBuf::from(r"D:\projetos\TETHYS\dist\0.1.2\tethys-0.1.2-windows-x64\data"));
    }

    #[test]
    fn default_data_dir_cai_para_localappdata_se_pasta_do_exe_somente_leitura() {
        let exe = Path::new(r"C:\Program Files\TETHYS\tethys.exe");
        let got = resolve_default_data_dir(None, Some(exe), Some(PathBuf::from(r"C:\Users\u\AppData\Local")), |_| false);
        assert_eq!(got, PathBuf::from(r"C:\Users\u\AppData\Local\Tethys"));
    }

    #[test]
    fn default_data_dir_usa_data_app_quando_roda_de_target_do_cargo() {
        let root = std::env::temp_dir().join(format!("tethys-dir-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let exe_dir = root.join("target").join("debug");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        let exe = exe_dir.join("tethys.exe");

        let got = resolve_default_data_dir(None, Some(&exe), Some(PathBuf::from(r"C:\Users\u\AppData\Local")), |_| true);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(got, root.join("data").join("app"));
    }

    #[test]
    fn portatil_usa_pasta_propria_mesmo_com_biblioteca_no_localappdata() {
        let root = std::env::temp_dir().join(format!("tethys-dir-port-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let local = root.join("Local");
        fs::create_dir_all(local.join(APP_DIR)).unwrap();
        fs::write(local.join(APP_DIR).join(db::DB_FILE), b"").unwrap();
        let exe = root.join("portatil").join("tethys.exe");
        let got = resolve_default_data_dir(None, Some(&exe), Some(local), |_| true);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(got, root.join("portatil").join("data"));
    }

    #[test]
    fn versao_instalada_guarda_os_dados_dentro_da_pasta_onde_instalou() {
        let root = std::env::temp_dir().join(format!("tethys-dir-inst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let prog = root.join("Programs").join("Tethys");
        fs::create_dir_all(&prog).unwrap();
        fs::write(prog.join(INSTALL_MARKER), b"").unwrap();
        let local = root.join("Local");
        let got = resolve_default_data_dir(None, Some(&prog.join("tethys.exe")), Some(local), |_| true);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(got, prog.join("data"));
    }

    #[test]
    fn versao_instalada_somente_leitura_cai_para_localappdata() {
        let root = std::env::temp_dir().join(format!("tethys-dir-inst-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let prog = root.join("Program Files").join("Tethys");
        fs::create_dir_all(&prog).unwrap();
        fs::write(prog.join(INSTALL_MARKER), b"").unwrap();
        let local = root.join("Local");
        let got = resolve_default_data_dir(None, Some(&prog.join("tethys.exe")), Some(local.clone()), |_| false);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(got, local.join(APP_DIR));
    }

    #[test]
    fn pasta_antiga_em_maiusculas_vira_tethys_sem_perder_nada() {
        let local = std::env::temp_dir().join(format!("tethys-dir-case-{}", std::process::id()));
        let _ = fs::remove_dir_all(&local);
        let old = local.join(LEGACY_APP_DIR);
        fs::create_dir_all(old.join("raw")).unwrap();
        for (f, c) in [(db::DB_FILE, "lib"), ("conta.db", "conta"), ("raw/x.json", "{}")] {
            fs::write(old.join(f), c).unwrap();
        }
        rename_legacy_app_dir(&local);
        let names: Vec<_> = fs::read_dir(&local).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from(APP_DIR)]);
        let new = local.join(APP_DIR);
        assert_eq!(fs::read_to_string(new.join(db::DB_FILE)).unwrap(), "lib");
        assert_eq!(fs::read_to_string(new.join("conta.db")).unwrap(), "conta");
        assert_eq!(fs::read_to_string(new.join("raw/x.json")).unwrap(), "{}");
        // Segunda abertura: nada a fazer.
        rename_legacy_app_dir(&local);
        assert!(new.join("conta.db").is_file());
        let _ = fs::remove_dir_all(&local);
    }

    #[test]
    fn default_data_dir_respeita_tethys_data_dir() {
        let exe = Path::new(r"D:\tethys\tethys.exe");
        let got = resolve_default_data_dir(Some(PathBuf::from(r"E:\custom-data")), Some(exe), None, |_| true);
        assert_eq!(got, PathBuf::from(r"E:\custom-data"));
    }

    #[test]
    fn imagem_que_a_fonte_nao_tem_nao_conta_como_falha() {
        let req = |n: &str| AssetRequest { url: format!("https://h/{n}.webp"), path: format!("assets/{n}.webp") };
        let mut d = Downloads::default();
        d.add(&req("a"), Err(anyhow::anyhow!("HTTP status client error (404 Not Found) for url (https://h/a.webp)")));
        d.add(&req("b"), Err(anyhow::anyhow!("HTTP 404")));
        d.add(&req("c"), Err(anyhow::anyhow!("tempo esgotado")));
        d.add(&req("d"), Ok(b"x".to_vec()));
        assert_eq!(d.missing, vec!["https://h/a.webp", "https://h/b.webp"]);
        assert_eq!(d.failed.len(), 1);
        assert!(matches!(d.event(4), SyncEvent::Assets { done: 4, failed: 1, downloaded: 1, .. }));
    }

    /// Fonte que de fato pede algo pela rede (para gravar e depois reconstruir sem rede).
    struct AskingSource;
    impl Source for AskingSource {
        fn info(&self, _langs: &[String]) -> SourceInfo {
            SourceInfo { id: "asking".into(), name: "Asking".into(), base_url: "https://h".into(), endpoints: vec![] }
        }
        fn fetch(&self, http: &dyn Http, _langs: &[String], raw_sink: source::RawSink) -> Result<Batch> {
            let body = http.get("https://h/lista", &[("x-language", "en")])?;
            raw_sink("raw/asking/lista.json", &body)?;
            Ok(Batch::default())
        }
    }

    struct Net;
    impl Http for Net {
        fn get(&self, _url: &str, _h: &[(&str, &str)]) -> Result<Vec<u8>> {
            Ok(b"{\"ok\":true}".to_vec())
        }
        fn post_json(&self, _url: &str, _b: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
    }

    #[test]
    fn reconstroi_sem_rede_a_partir_da_raw() {
        let dir = std::env::temp_dir().join(format!("tethys-rebuild-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sources: Vec<Box<dyn Source>> = vec![Box::new(AskingSource)];
        let langs = vec!["pt".to_string()];
        // "Sync" com rede: grava a resposta e o índice.
        let rec = raw::Recorder::new(&Net);
        let written = raw::Written::default();
        let sink = |rel: &str, b: &[u8]| {
            written.note(rel, b);
            raw::write(&dir, rel, b)
        };
        collect(&langs, &sources, &rec, &sink, &|_| {}).unwrap();
        raw::save_index(&dir, &rec.index(&written.into_inner())).unwrap();

        let opts = SyncOptions { data_dir: dir.clone(), langs, force_assets: false, concurrency: 1, sources: SourceSet { nanoka: false, kuro_guides: false, echo_tables: false, dpr_sheet: false } };
        let s = rebuild_offline(&opts, &sources, Instant::now(), &|_| {}).unwrap();
        assert!(db::load_library(&db::open(&dir).unwrap()).unwrap().is_some());
        assert_eq!(s.assets_downloaded, 0);

        // Sem o arquivo guardado, a fonte principal falha e nada é reconstruído.
        fs::remove_file(dir.join("raw/asking/lista.json.gz")).unwrap();
        assert!(rebuild_offline(&opts, &sources, Instant::now(), &|_| {}).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mudanca_de_esquema_mantem_imagens_e_pede_reconstrucao() {
        let dir = std::env::temp_dir().join(format!("tethys-schema-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        {
            let conn = db::open(&dir).unwrap();
            conn.execute_batch(
                "INSERT INTO blob VALUES ('abc', x'00', 1, 1); INSERT INTO asset VALUES ('a.png', 'https://h/a.png', 'abc', 1);
                 INSERT INTO meta VALUES ('library_meta', '{}'); PRAGMA user_version = 0;",
            )
            .unwrap();
        }
        fs::create_dir_all(dir.join("raw")).unwrap();
        fs::write(dir.join(raw::INDEX), b"{}").unwrap();
        // Reabrir com esquema antigo refaz a biblioteca (some) e deixa as imagens.
        assert!(needs_rebuild(&dir).unwrap());
        let conn = db::open(&dir).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM asset JOIN blob USING (sha256)", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        drop(conn);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Fonte com um Resonator cuja ficha só vem quando `with_detail` está ligado.
    struct FlakySource {
        with_detail: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }
    impl Source for FlakySource {
        fn info(&self, _langs: &[String]) -> SourceInfo {
            SourceInfo { id: "flaky".into(), name: "Flaky".into(), base_url: "https://example.invalid".into(), endpoints: vec![] }
        }
        fn fetch(&self, _http: &dyn Http, _langs: &[String], _raw_sink: source::RawSink) -> Result<Batch> {
            let mut b = Batch::default();
            let detail = self.with_detail.load(Ordering::Relaxed);
            b.resonators.push(Resonator {
                id: 1506,
                variants: vec![],
                source_order: 0,
                rarity: 5,
                name: [("pt".to_string(), "Phoebe".to_string())].into(),
                element_id: 0,
                weapon_type_id: 0,
                icon: None,
                source: "flaky".into(),
                has_detail: detail,
            });
            if detail {
                b.details.push(ResonatorDetail { id: 1506, ..Default::default() });
            } else {
                b.details_failed.push("https://example.invalid/character/1506: operation timed out".into());
            }
            Ok(b)
        }
    }

    #[test]
    fn ficha_que_nao_veio_fica_a_do_sync_anterior() {
        let dir = std::env::temp_dir().join(format!("tethys-keep-detail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let opts = SyncOptions { data_dir: dir.clone(), langs: vec!["pt".into()], force_assets: false, concurrency: 1, sources: SourceSet { nanoka: false, kuro_guides: false, echo_tables: false, dpr_sheet: false } };
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let sources: Vec<Box<dyn Source>> = vec![Box::new(FlakySource { with_detail: flag.clone() })];
        sync_with(&opts, &sources, &|_| {}).unwrap();
        // Segundo sync: a rede falha só na ficha.
        flag.store(false, Ordering::Relaxed);
        let s = sync_with(&opts, &sources, &|_| {}).unwrap();
        assert_eq!(s.details_failed.len(), 1, "o aviso da falha continua no resumo");
        let conn = db::open(&dir).unwrap();
        assert!(db::load_detail(&conn, 1506).unwrap().is_some());
        let lib = db::load_library(&conn).unwrap().unwrap();
        assert!(lib.resonators[0].has_detail);
        drop(conn);
        let _ = fs::remove_dir_all(&dir);
    }

    struct FakeSource;
    impl Source for FakeSource {
        fn info(&self, _langs: &[String]) -> SourceInfo {
            SourceInfo { id: "fake".into(), name: "Fake Source".into(), base_url: "https://example.invalid".into(), endpoints: vec![] }
        }
        fn fetch(&self, _http: &dyn Http, _langs: &[String], raw_sink: source::RawSink) -> Result<Batch> {
            raw_sink("raw/fake/a.json", b"{}")?;
            raw_sink("raw/fake/b.json", b"{}")?;
            Ok(Batch::default())
        }
    }

    #[test]
    fn sync_emite_progresso_de_fontes_durante_fetching() {
        let dir = std::env::temp_dir().join(format!("tethys-sync-fetch-ev-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let opts = SyncOptions {
            data_dir: dir.clone(),
            langs: vec!["pt".into()],
            force_assets: false,
            concurrency: 1,
            sources: SourceSet { nanoka: false, kuro_guides: false, echo_tables: false, dpr_sheet: false },
        };
        let events: Mutex<Vec<(String, usize)>> = Mutex::new(vec![]);
        let sources: Vec<Box<dyn Source>> = vec![Box::new(FakeSource)];
        sync_with(&opts, &sources, &|ev| {
            if let SyncEvent::Fetching { source, files } = ev {
                events.lock().unwrap().push((source, files));
            }
        })
        .unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(*events.lock().unwrap(), vec![("Fake Source".to_string(), 1), ("Fake Source".to_string(), 2)]);
    }
}
