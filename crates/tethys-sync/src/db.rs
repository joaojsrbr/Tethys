//! Banco SQLite da pasta do app (`tethys.db`).
//!
//! ```text
//! meta              chave → valor (metadados da biblioteca)
//! element … monster id do jogo → registro (JSON), com a ordem da fonte em `ord`
//! *_detail          id do jogo → ficha completa (JSON), lida sob demanda pela UI
//! asset             caminho → url, sha256, bytes  (vários caminhos podem apontar pro mesmo sha)
//! blob              sha256 → bytes da imagem + largura × altura  (deduplicado pelo conteúdo)
//! sync_run          histórico de sincronizações (resumo em JSON)
//! ```
//!
//! O sync grava tudo numa transação só: ou a biblioteca nova entra inteira, ou a anterior fica.
//! A UI abre o banco só para leitura enquanto o sync escreve (modo WAL).

use crate::model::*;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Transaction};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const DB_FILE: &str = "tethys.db";
/// Versão do esquema (`PRAGMA user_version`).
///
/// 2: tipo de cada dano (`ResonatorDetail::damage`) e sequências dos guias (`GuideBuild::combos`).
const SCHEMA_VERSION: i64 = 2;

/// Tabelas de entidades da lista (registro + ordem da fonte).
const LIST_TABLES: [&str; 8] = ["element", "weapon_type", "resonator", "weapon", "item", "echo", "sonata", "monster"];
const DETAIL_TABLES: [&str; 3] = ["resonator_detail", "weapon_detail", "echo_detail"];

pub fn db_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DB_FILE)
}

/// Abre (e cria, se preciso) o banco para escrita.
pub fn open(data_dir: &Path) -> Result<Connection> {
    crate::http::ensure_dir(data_dir)?;
    let conn = Connection::open(db_path(data_dir)).context("abrir tethys.db")?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
    migrate(&conn)?;
    Ok(conn)
}

/// Abre para leitura (a UI e o carregador de imagens não escrevem). `None` se o banco ainda não
/// existe. Sem `READ_ONLY` de propósito: em modo WAL, uma conexão só-leitura não consegue criar o
/// `-shm` quando nenhum outro processo está com o banco aberto.
pub fn open_read(data_dir: &Path) -> Result<Option<Connection>> {
    let path = db_path(data_dir);
    if !crate::http::db_exists(&path) {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .with_context(|| format!("abrir {}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    anyhow::ensure!(v == SCHEMA_VERSION, "tethys.db com esquema {v}, esperado {SCHEMA_VERSION}: sincronize de novo");
    // Ao abrir, o WAL que sobrou da última sessão volta para o arquivo (sem leitores ainda).
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    Ok(Some(conn))
}

fn migrate(conn: &Connection) -> Result<()> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v == SCHEMA_VERSION {
        return Ok(());
    }
    // Esquema anterior (ou nenhum): recria as tabelas da biblioteca. O próximo sync refaz os
    // dados a partir da `raw/`, sem rede (`rebuild_offline`), ou baixa de novo.
    // `blob` e `asset` (imagens por conteúdo) ficam: é o que deixa a reconstrução sem rede. Se um
    // dia o formato delas mudar, entram na lista de baixo nessa versão.
    // As `convene_*` (histórico da conta, que a API não devolve de novo) nunca podem entrar
    // nesta lista. Veja `convene.rs`.
    let mut sql = String::from("BEGIN;\n");
    for t in LIST_TABLES.iter().chain(&DETAIL_TABLES).chain(&["meta", "sync_run"]) {
        sql += &format!("DROP TABLE IF EXISTS {t};\n");
    }
    sql += "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\n";
    for t in LIST_TABLES {
        sql += &format!("CREATE TABLE {t} (id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, data TEXT NOT NULL);\n");
    }
    for t in DETAIL_TABLES {
        sql += &format!("CREATE TABLE {t} (id INTEGER PRIMARY KEY, data TEXT NOT NULL);\n");
    }
    sql += "CREATE TABLE IF NOT EXISTS blob (sha256 TEXT PRIMARY KEY, data BLOB NOT NULL, width INTEGER NOT NULL, height INTEGER NOT NULL);\n";
    sql += "CREATE TABLE IF NOT EXISTS asset (path TEXT PRIMARY KEY, url TEXT NOT NULL, sha256 TEXT NOT NULL REFERENCES blob(sha256), bytes INTEGER NOT NULL);\n";
    sql += "CREATE INDEX IF NOT EXISTS asset_sha ON asset(sha256);\n";
    sql += "CREATE TABLE sync_run (id INTEGER PRIMARY KEY AUTOINCREMENT, synced_at_unix INTEGER NOT NULL, summary TEXT NOT NULL);\n";
    sql += &format!("PRAGMA user_version = {SCHEMA_VERSION};\nCOMMIT;");
    conn.execute_batch(&sql).context("criar esquema do tethys.db")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Leitura
// ---------------------------------------------------------------------------

fn list<T: DeserializeOwned>(conn: &Connection, table: &str) -> Result<Vec<T>> {
    let mut st = conn.prepare(&format!("SELECT data FROM {table} ORDER BY ord"))?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|s| -> Result<T> { serde_json::from_str(&s?).with_context(|| format!("ler {table}")) }).collect()
}

fn by_id<T: DeserializeOwned>(conn: &Connection, table: &str, id: u32) -> Result<Option<T>> {
    let s: Option<String> = conn.query_row(&format!("SELECT data FROM {table} WHERE id = ?1"), [id], |r| r.get(0)).optional()?;
    s.map(|s| serde_json::from_str(&s).with_context(|| format!("ler {table} {id}"))).transpose()
}

fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

/// Regiões e seus emblemas. Sync antigo: vazio.
pub fn regions(conn: &Connection) -> Result<Vec<Region>> {
    Ok(meta_get(conn, "regions")?.map(|s| serde_json::from_str(&s)).transpose()?.unwrap_or_default())
}

/// Biblioteca inteira (listas). `None` se nunca houve sync.
pub fn load_library(conn: &Connection) -> Result<Option<Library>> {
    let Some(meta) = meta_get(conn, "library_meta")? else { return Ok(None) };
    let mut lib = Library {
        schema: LIBRARY_SCHEMA,
        meta: serde_json::from_str(&meta)?,
        elements: list(conn, "element")?,
        weapon_types: list(conn, "weapon_type")?,
        resonators: list(conn, "resonator")?,
        weapons: list(conn, "weapon")?,
        items: list(conn, "item")?,
        echoes: list(conn, "echo")?,
        sonatas: list(conn, "sonata")?,
        monsters: list(conn, "monster")?,
        // Fica em `meta` (lista pequena): não muda o esquema versionado. Sync antigo: vazio.
        regions: regions(conn)?,
        // Também em `meta`: um registro só. Sync antigo, ou sem a fonte: `None`.
        echo_system: meta_get(conn, "echo_system")?.and_then(|s| serde_json::from_str(&s).ok()),
        measured: meta_get(conn, "measured")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
        index: Default::default(),
    };
    // A fonte lista bichos que o jogo ainda não batizou: no lugar do nome vem a chave do texto.
    lib.echoes.retain(|e| named(&e.name));
    lib.monsters.retain(|m| named(&m.name));
    let lang = lib.meta.langs.first().map_or("en", String::as_str);
    crate::echo_element::settle(lang, &lib.elements, &lib.monsters, &echo_skills(conn)?, &mut lib.echoes);
    lib.build_index();
    Ok(Some(lib))
}

/// Tem nome de verdade em algum idioma (e não só `MonsterInfo_340000111_Name`)?
fn named(name: &Localized) -> bool {
    name.values().any(|n| !n.is_empty() && !(n.starts_with("MonsterInfo_") && n.ends_with("_Name")))
}

/// O texto da habilidade de cada eco, sem ler a ficha inteira.
fn echo_skills(conn: &Connection) -> Result<HashMap<u32, String>> {
    let mut st = conn.prepare("SELECT id, json_extract(data, '$.skill') FROM echo_detail WHERE json_extract(data, '$.skill') IS NOT NULL")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn load_detail(conn: &Connection, id: u32) -> Result<Option<ResonatorDetail>> {
    by_id(conn, "resonator_detail", id)
}
pub fn load_weapon_detail(conn: &Connection, id: u32) -> Result<Option<WeaponDetail>> {
    by_id(conn, "weapon_detail", id)
}
pub fn load_echo_detail(conn: &Connection, id: u32) -> Result<Option<EchoDetail>> {
    by_id(conn, "echo_detail", id)
}

/// Assets guardados + último sync, no formato do antigo `manifest.json`.
pub fn load_manifest(conn: &Connection) -> Result<Manifest> {
    let mut st = conn.prepare("SELECT path, url, bytes, sha256 FROM asset")?;
    let assets = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, AssetEntry { url: r.get(1)?, bytes: r.get::<_, i64>(2)? as u64, sha256: r.get(3)? })))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let last: Option<String> = conn.query_row("SELECT summary FROM sync_run ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional()?;
    Ok(Manifest { schema: MANIFEST_SCHEMA, assets, last_sync: last.map(|s| serde_json::from_str(&s)).transpose()? })
}

/// Imagem guardada: conteúdo (sha256) e tamanho original em pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRef {
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

/// Caminho do asset → imagem guardada (só os que têm blob).
pub fn asset_index(conn: &Connection) -> Result<HashMap<AssetPath, AssetRef>> {
    let mut st = conn.prepare("SELECT a.path, b.sha256, b.width, b.height FROM asset a JOIN blob b ON b.sha256 = a.sha256")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, AssetRef { sha256: r.get(1)?, width: r.get(2)?, height: r.get(3)? })))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Caminho do asset → registro gravado (url, sha256, bytes), só os que têm blob.
pub fn asset_entries(conn: &Connection) -> Result<HashMap<AssetPath, AssetEntry>> {
    let mut st = conn.prepare("SELECT a.path, a.url, a.sha256, a.bytes FROM asset a JOIN blob b ON b.sha256 = a.sha256")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, AssetEntry { url: r.get(1)?, sha256: r.get(2)?, bytes: r.get::<_, i64>(3)? as u64 })))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Bytes de uma imagem pelo sha256. `None` também se ela foi para um pacote (`pack`, só na web).
pub fn read_blob(conn: &Connection, sha256: &str) -> Result<Option<Vec<u8>>> {
    Ok(conn.query_row("SELECT data FROM blob WHERE sha256 = ?1 AND length(data) > 0", [sha256], |r| r.get(0)).optional()?)
}

/// Ambiente de uma arte (fundo dinâmico da ficha): 4 cores RGB (12 bytes) e uma miniatura
/// desfocada em PNG. Derivado do conteúdo (chave = sha256 do blob), então vale entre syncs e
/// não entra no esquema versionado: a tabela é criada na primeira vez que alguém precisa dela.
fn ensure_ambience(conn: &Connection) -> Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS ambience (sha256 TEXT PRIMARY KEY, colors BLOB NOT NULL, thumb BLOB NOT NULL);")?;
    Ok(())
}

pub fn read_ambience(conn: &Connection, sha256: &str) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    ensure_ambience(conn)?;
    Ok(conn.query_row("SELECT colors, thumb FROM ambience WHERE sha256 = ?1", [sha256], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

pub fn write_ambience(conn: &Connection, sha256: &str, colors: &[u8], thumb: &[u8]) -> Result<()> {
    ensure_ambience(conn)?;
    conn.execute("INSERT OR REPLACE INTO ambience (sha256, colors, thumb) VALUES (?1, ?2, ?3)", rusqlite::params![sha256, colors, thumb])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Escrita (sync)
// ---------------------------------------------------------------------------

/// Asset recém-baixado, a guardar.
pub struct NewAsset {
    pub path: AssetPath,
    pub entry: AssetEntry,
    pub bytes: Vec<u8>,
}

/// Tudo o que um sync produz.
pub struct Snapshot<'a> {
    pub library: &'a Library,
    pub details: &'a [ResonatorDetail],
    pub weapon_details: &'a [WeaponDetail],
    pub echo_details: &'a [EchoDetail],
    /// Todos os assets válidos deste sync (reaproveitados e novos).
    pub assets: &'a BTreeMap<AssetPath, AssetEntry>,
    pub new_blobs: Vec<NewAsset>,
    pub summary: &'a SyncSummary,
}

/// Substitui a biblioteca inteira numa transação. Blobs sem nenhum caminho apontando são apagados.
pub fn write_snapshot(conn: &mut Connection, s: Snapshot) -> Result<()> {
    let tx = conn.transaction()?;
    for t in LIST_TABLES.iter().chain(&DETAIL_TABLES).chain(&["asset"]) {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    put_meta(&tx, "library_meta", &s.library.meta)?;
    put_meta(&tx, "regions", &s.library.regions)?;
    put_meta(&tx, "measured", &s.library.measured)?;
    tx.execute("DELETE FROM meta WHERE key = 'echo_system'", [])?;
    if let Some(es) = &s.library.echo_system {
        put_meta(&tx, "echo_system", es)?;
    }
    let lib = s.library;
    put_list(&tx, "element", lib.elements.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "weapon_type", lib.weapon_types.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "resonator", lib.resonators.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "weapon", lib.weapons.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "item", lib.items.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "echo", lib.echoes.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "sonata", lib.sonatas.iter().map(|x| (x.id, x)))?;
    put_list(&tx, "monster", lib.monsters.iter().map(|x| (x.id, x)))?;
    put_details(&tx, "resonator_detail", s.details.iter().map(|d| (d.id, d)))?;
    put_details(&tx, "weapon_detail", s.weapon_details.iter().map(|d| (d.id, d)))?;
    put_details(&tx, "echo_detail", s.echo_details.iter().map(|d| (d.id, d)))?;
    {
        let mut put_blob = tx.prepare("INSERT OR IGNORE INTO blob (sha256, data, width, height) VALUES (?1, ?2, ?3, ?4)")?;
        for a in &s.new_blobs {
            let (w, h) = dimensions(&a.bytes);
            put_blob.execute(params![a.entry.sha256, a.bytes, w, h])?;
        }
        let mut put_asset = tx.prepare("INSERT INTO asset (path, url, sha256, bytes) VALUES (?1, ?2, ?3, ?4)")?;
        for (path, e) in s.assets {
            put_asset.execute(params![path, e.url, e.sha256, e.bytes as i64])?;
        }
    }
    tx.execute("DELETE FROM blob WHERE sha256 NOT IN (SELECT sha256 FROM asset)", [])?;
    tx.execute(
        "INSERT INTO sync_run (synced_at_unix, summary) VALUES (?1, ?2)",
        params![s.summary.synced_at_unix as i64, serde_json::to_string(s.summary)?],
    )?;
    tx.commit()?;
    compact(conn);
    Ok(())
}

/// Depois de um sync: junta o WAL ao arquivo (o `-wal` volta a zero) e, se as imagens apagadas
/// deixaram mais de 15% do arquivo vazio, devolve esse espaço ao disco. Falha aqui não é erro (a
/// UI pode estar lendo; tenta de novo no próximo sync ou ao abrir).
pub fn compact(conn: &Connection) {
    let free = conn.query_row("SELECT (SELECT freelist_count FROM pragma_freelist_count) * 1.0 / max(1, (SELECT page_count FROM pragma_page_count))", [], |r| r.get::<_, f64>(0)).unwrap_or(0.0);
    if free > 0.15 {
        let _ = conn.execute_batch("VACUUM;");
    }
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;");
}

/// O blob com esse sha256 já está guardado?
pub fn has_blob(conn: &Connection, sha256: &str) -> Result<bool> {
    Ok(conn.query_row("SELECT 1 FROM blob WHERE sha256 = ?1", [sha256], |_| Ok(())).optional()?.is_some())
}

fn put_meta<T: Serialize>(tx: &Transaction, key: &str, v: &T) -> Result<()> {
    tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![key, serde_json::to_string(v)?])?;
    Ok(())
}

/// Um registro por id: se a fonte repetir o id, fica a primeira ocorrência (mesma regra dos assets).
fn put_list<'a, T: Serialize + 'a>(tx: &Transaction, table: &str, rows: impl Iterator<Item = (u32, &'a T)>) -> Result<()> {
    let mut st = tx.prepare(&format!("INSERT OR IGNORE INTO {table} (id, ord, data) VALUES (?1, ?2, ?3)"))?;
    for (ord, (id, x)) in rows.enumerate() {
        st.execute(params![id, ord as i64, serde_json::to_string(x)?])?;
    }
    Ok(())
}

fn put_details<'a, T: Serialize + 'a>(tx: &Transaction, table: &str, rows: impl Iterator<Item = (u32, &'a T)>) -> Result<()> {
    let mut st = tx.prepare(&format!("INSERT OR IGNORE INTO {table} (id, data) VALUES (?1, ?2)"))?;
    for (id, x) in rows {
        st.execute(params![id, serde_json::to_string(x)?])?;
    }
    Ok(())
}

/// Largura × altura lidas do cabeçalho (sem decodificar a imagem). 0 × 0 se não reconhecer.
pub fn dimensions(bytes: &[u8]) -> (u32, u32) {
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tethys-db-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn png_1x2() -> Vec<u8> {
        let mut out = vec![];
        let img = image::RgbaImage::from_pixel(1, 2, image::Rgba([255, 0, 0, 255]));
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn chave_de_texto_nao_e_nome() {
        let n = |t: &str| Localized::from([("en".to_owned(), t.to_owned())]);
        assert!(named(&n("R8-DIO LDR600")));
        assert!(!named(&n("MonsterInfo_60200501_Name")));
        assert!(!named(&n("")));
        assert!(!named(&Localized::default()));
    }

    #[test]
    fn snapshot_roundtrip_dedup() {
        let dir = tmp_dir("roundtrip");
        let mut conn = open(&dir).unwrap();
        let item = |id| Item { id, name: [("pt".into(), format!("Item {id}"))].into(), rarity: 1, icon: Some("assets/a.png".into()), exp: None, tag: None, sources: vec![] };
        let mut lib = Library {
            schema: LIBRARY_SCHEMA,
            meta: LibraryMeta { synced_at_unix: 1, langs: vec!["pt".into()], sources: vec![] },
            elements: vec![],
            weapon_types: vec![],
            resonators: vec![],
            weapons: vec![],
            // Id repetido pela fonte: fica a primeira ocorrência.
            items: vec![item(7), item(3), item(7)],
            echoes: vec![],
            sonatas: vec![],
            monsters: vec![],
            regions: vec![Region { id: 1, name: [("pt".into(), "Huanglong".into())].into(), logo: Some("assets/a.png".into()) }],
            echo_system: None,
            measured: vec![],
            index: Default::default(),
        };
        lib.build_index();
        let bytes = png_1x2();
        let sha = "abc".to_string();
        let entry = |url: &str| AssetEntry { url: url.into(), bytes: bytes.len() as u64, sha256: sha.clone() };
        // Dois caminhos, mesmo conteúdo: um blob só.
        let assets: BTreeMap<_, _> = [("assets/a.png".to_string(), entry("u1")), ("assets/b.png".to_string(), entry("u2"))].into();
        let new_blobs = vec![NewAsset { path: "assets/a.png".into(), entry: entry("u1"), bytes: bytes.clone() }];
        let summary = SyncSummary { synced_at_unix: 1, ..Default::default() };
        let detail = EchoDetail { id: 9, lang: "pt".into(), ..Default::default() };
        write_snapshot(
            &mut conn,
            Snapshot { library: &lib, details: &[], weapon_details: &[], echo_details: std::slice::from_ref(&detail), assets: &assets, new_blobs, summary: &summary },
        )
        .unwrap();
        drop(conn);

        let r = open_read(&dir).unwrap().unwrap();
        let back = load_library(&r).unwrap().unwrap();
        assert_eq!(back.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![7, 3]);
        assert_eq!(back.item(3).map(|i| i.id), Some(3));
        assert_eq!(back.regions, lib.regions);
        assert_eq!(load_echo_detail(&r, 9).unwrap(), Some(detail));
        assert_eq!(load_echo_detail(&r, 10).unwrap(), None);
        let idx = asset_index(&r).unwrap();
        assert_eq!(idx.len(), 2);
        assert_eq!(idx["assets/b.png"], AssetRef { sha256: sha.clone(), width: 1, height: 2 });
        assert_eq!(r.query_row("SELECT count(*) FROM blob", [], |x| x.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(read_blob(&r, &sha).unwrap(), Some(bytes));
        assert_eq!(load_manifest(&r).unwrap().last_sync.map(|s| s.synced_at_unix), Some(1));
        drop(r);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Confere um `tethys.db` importado contra os JSON da mesma pasta:
    /// `TETHYS_CHECK_DIR=<pasta> cargo test -p tethys-sync -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn check_imported_dir() {
        let dir = PathBuf::from(std::env::var("TETHYS_CHECK_DIR").expect("TETHYS_CHECK_DIR"));
        let r = open_read(&dir).unwrap().expect("tethys.db");
        let lib = load_library(&r).unwrap().unwrap();
        let json: Library = serde_json::from_slice(&std::fs::read(dir.join("library.json")).unwrap()).unwrap();
        assert_eq!(lib.resonators, json.resonators);
        assert_eq!(lib.weapons, json.weapons);
        assert_eq!(lib.items, json.items);
        assert_eq!(lib.echoes, json.echoes);
        assert_eq!(lib.sonatas, json.sonatas);
        assert_eq!(lib.monsters, json.monsters);
        for r0 in &json.resonators {
            let f = dir.join("details").join(format!("{}.json", r0.id));
            if let Ok(b) = std::fs::read(f) {
                let d: ResonatorDetail = serde_json::from_slice(&b).unwrap();
                assert_eq!(load_detail(&r, r0.id).unwrap().as_ref(), Some(&d), "detalhe {}", r0.id);
            }
        }
        let count = |t: &str| r.query_row(&format!("SELECT count(*) FROM {t}"), [], |x| x.get::<_, i64>(0)).unwrap();
        let zero: i64 = r.query_row("SELECT count(*) FROM blob WHERE width = 0", [], |x| x.get(0)).unwrap();
        println!(
            "resonators {} · weapons {} · echoes {} · details {}/{}/{} · assets {} → blobs {} · sem dimensão {zero}",
            lib.resonators.len(),
            lib.weapons.len(),
            lib.echoes.len(),
            count("resonator_detail"),
            count("weapon_detail"),
            count("echo_detail"),
            count("asset"),
            count("blob")
        );
        assert_eq!(zero, 0);
    }
}
