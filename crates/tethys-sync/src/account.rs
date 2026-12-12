//! Banco da conta (`conta.db`): só o que é seu e não volta de nenhuma fonte.
//!
//! ```text
//! convene_*   histórico de convocações (a API do jogo não devolve tiros antigos)
//! user_kv     preferências e marcações suas (chave → JSON)
//! ```
//!
//! O `tethys.db` é cache: dá para apagar e sincronizar de novo. Este aqui, não. Por isso fica
//! num arquivo próprio e ganha uma cópia em `backups/` antes de cada importação (as últimas
//! [`KEEP_BACKUPS`]).
//!
//! Instalações antigas guardavam o histórico no `tethys.db`: na primeira abertura, as tabelas
//! `convene_*` são copiadas para cá e, conferidas as contagens, apagadas de lá.

use crate::{convene, db};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const ACCOUNT_FILE: &str = "conta.db";
pub const BACKUP_DIR: &str = "backups";
/// Quantas cópias automáticas ficam guardadas.
pub const KEEP_BACKUPS: usize = 10;

/// Tabelas do histórico, na ordem em que podem ser copiadas (perfil antes do resto).
const CONVENE_TABLES: [&str; 4] = ["convene_profile", "convene_pool", "convene_pull", "convene_import"];

pub fn account_path(data_dir: &Path) -> PathBuf {
    data_dir.join(ACCOUNT_FILE)
}

/// Abre (e cria, se preciso) o banco da conta, já com o histórico antigo trazido do `tethys.db`.
pub fn open(data_dir: &Path) -> Result<Connection> {
    crate::http::ensure_dir(data_dir)?;
    let conn = Connection::open(account_path(data_dir)).context("abrir conta.db")?;
    conn.busy_timeout(Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
    convene::ensure_tables(&conn)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS user_kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
    migrate_from_library(data_dir, &conn)?;
    checkpoint(&conn);
    Ok(conn)
}

fn has_table(conn: &Connection, schema: &str, table: &str) -> Result<bool> {
    Ok(conn.query_row(&format!("SELECT 1 FROM {schema}.sqlite_master WHERE type = 'table' AND name = ?1"), [table], |_| Ok(())).optional()?.is_some())
}

fn count(conn: &Connection, schema: &str, table: &str) -> Result<i64> {
    Ok(conn.query_row(&format!("SELECT count(*) FROM {schema}.{table}"), [], |r| r.get(0))?)
}

/// Traz o histórico que instalações antigas guardavam no `tethys.db`. Copia só se a conta ainda
/// está vazia; apaga de lá só depois de conferir que tudo chegou.
fn migrate_from_library(data_dir: &Path, conn: &Connection) -> Result<()> {
    let lib = db::db_path(data_dir);
    if !lib.is_file() {
        return Ok(());
    }
    conn.execute("ATTACH DATABASE ?1 AS lib", [lib.to_string_lossy()]).context("abrir tethys.db para trazer o histórico")?;
    let r = (|| -> Result<()> {
        if !has_table(conn, "lib", "convene_pull")? {
            return Ok(());
        }
        if count(conn, "main", "convene_profile")? == 0 && count(conn, "lib", "convene_profile")? > 0 {
            conn.execute_batch("BEGIN")?;
            let copy = (|| -> Result<()> {
                for t in CONVENE_TABLES {
                    if has_table(conn, "lib", t)? {
                        conn.execute(&format!("INSERT OR IGNORE INTO main.{t} SELECT * FROM lib.{t}"), [])?;
                    }
                }
                Ok(())
            })();
            match copy {
                Ok(()) => conn.execute_batch("COMMIT")?,
                Err(e) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return Err(e.context("copiar o histórico de convocações para conta.db"));
                }
            }
        }
        // Só apaga do tethys.db o que já está inteiro aqui.
        let safe = CONVENE_TABLES.iter().try_fold(true, |ok, t| -> Result<bool> {
            Ok(ok && (!has_table(conn, "lib", t)? || count(conn, "main", t)? >= count(conn, "lib", t)?))
        })?;
        if safe {
            for t in CONVENE_TABLES.iter().rev() {
                conn.execute_batch(&format!("DROP TABLE IF EXISTS lib.{t}"))?;
            }
        }
        Ok(())
    })();
    let _ = conn.execute_batch("DETACH DATABASE lib");
    r
}

/// Valor guardado em `user_kv` (JSON).
pub fn kv_get<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>> {
    let s: Option<String> = conn.query_row("SELECT value FROM user_kv WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn kv_set<T: Serialize + ?Sized>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    conn.execute("INSERT OR REPLACE INTO user_kv (key, value) VALUES (?1, ?2)", rusqlite::params![key, serde_json::to_string(value)?])?;
    Ok(())
}

/// Todas as chaves de `user_kv` (a UI lê tudo de uma vez ao abrir).
pub fn kv_all(conn: &Connection) -> Result<Vec<(String, String)>> {
    let mut st = conn.prepare("SELECT key, value FROM user_kv")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Cópia consistente do banco da conta em `backups/conta-<unix>.db` (mesmo com o app aberto);
/// guarda as últimas [`KEEP_BACKUPS`]. Devolve o caminho da cópia.
pub fn backup(data_dir: &Path) -> Result<PathBuf> {
    let conn = open(data_dir)?;
    let dir = data_dir.join(BACKUP_DIR);
    std::fs::create_dir_all(&dir).with_context(|| format!("criar {}", dir.display()))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let dest = dir.join(format!("conta-{now}.db"));
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy()]).context("copiar conta.db")?;
    let mut old: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("conta-") && n.ends_with(".db")))
        .collect();
    old.sort();
    while old.len() > KEEP_BACKUPS {
        let _ = std::fs::remove_file(old.remove(0));
    }
    Ok(dest)
}

/// O que veio numa conta restaurada ([`restore_from`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restored {
    /// Preferências e marcações (`user_kv`).
    pub prefs: i64,
    /// Tiros do histórico de convocações.
    pub pulls: i64,
}

/// Cópia consistente da conta num arquivo só (para levar a outro computador ou navegador).
pub fn export_to(data_dir: &Path, dest: &Path) -> Result<()> {
    let conn = open(data_dir)?;
    if dest.exists() {
        std::fs::remove_file(dest).with_context(|| format!("substituir {}", dest.display()))?;
    }
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy()]).context("copiar conta.db")?;
    Ok(())
}

/// Troca a conta desta pasta pela do arquivo `src` (um `conta.db` exportado antes). Tudo numa
/// transação: ou entra inteira, ou nada muda. Arquivo de versão mais antiga também serve (copia
/// as colunas que existem nos dois). Quem chama guarda uma cópia da conta atual antes.
pub fn restore_from(data_dir: &Path, src: &Path) -> Result<Restored> {
    let conn = open(data_dir)?;
    conn.execute("ATTACH DATABASE ?1 AS src", [src.to_string_lossy()]).context("abrir o arquivo escolhido")?;
    let r = (|| -> Result<Restored> {
        // Arquivo que não é SQLite falha já aqui.
        let ok = has_table(&conn, "src", "user_kv").map_err(|_| anyhow::anyhow!("o arquivo escolhido não é uma conta do TETHYS"))?;
        if !ok && !has_table(&conn, "src", "convene_profile")? {
            anyhow::bail!("o arquivo escolhido não é uma conta do TETHYS (sem preferências nem convocações)");
        }
        let tables: Vec<&str> = CONVENE_TABLES.iter().copied().chain(["user_kv"]).collect();
        conn.execute_batch("BEGIN")?;
        let copy = (|| -> Result<()> {
            for t in tables.iter().rev() {
                conn.execute(&format!("DELETE FROM main.{t}"), [])?;
            }
            for t in &tables {
                if !has_table(&conn, "src", t)? {
                    continue;
                }
                let theirs = columns(&conn, "src", t)?;
                let cols: Vec<String> = columns(&conn, "main", t)?.into_iter().filter(|c| theirs.contains(c)).map(|c| format!("\"{c}\"")).collect();
                let cols = cols.join(", ");
                conn.execute(&format!("INSERT INTO main.{t} ({cols}) SELECT {cols} FROM src.{t}"), [])?;
            }
            Ok(())
        })();
        match copy {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e.context("trazer a conta do arquivo"));
            }
        }
        Ok(Restored { prefs: count(&conn, "main", "user_kv")?, pulls: count(&conn, "main", "convene_pull")? })
    })();
    let _ = conn.execute_batch("DETACH DATABASE src");
    checkpoint(&conn);
    r
}

fn columns(conn: &Connection, schema: &str, table: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare(&format!("PRAGMA {schema}.table_info({table})"))?;
    let rows = st.query_map([], |r| r.get::<_, String>(1))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Junta o WAL ao arquivo principal (o `-wal` volta a zero). Só funciona sem leitores abertos;
/// se houver, não faz nada.
pub fn checkpoint(conn: &Connection) {
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tethys_account_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn traz_o_historico_do_tethys_db_e_apaga_de_la() {
        let dir = tmp_dir("migra");
        std::fs::create_dir_all(&dir).unwrap();
        // Instalação antiga: histórico dentro do tethys.db.
        {
            let old = Connection::open(db::db_path(&dir)).unwrap();
            convene::ensure_tables(&old).unwrap();
            old.execute_batch(
                "INSERT INTO convene_profile VALUES (1, 'p', 's', 'r', 'pt', 1, 2);
                 INSERT INTO convene_pull VALUES (1, 1, 1, '1', 'r', 'a', 5, 1, '2025-01-01 10:00:00', 0, 1, 'f1');
                 INSERT INTO convene_pull VALUES (2, 1, 1, '2', 'r', 'b', 4, 1, '2025-01-01 10:00:00', 1, 1, 'f2');",
            )
            .unwrap();
        }
        let conn = open(&dir).unwrap();
        assert_eq!(count(&conn, "main", "convene_pull").unwrap(), 2);
        drop(conn);
        let old = Connection::open(db::db_path(&dir)).unwrap();
        assert!(!has_table(&old, "main", "convene_pull").unwrap());
        drop(old);
        // Abrir de novo não duplica nada.
        let conn = open(&dir).unwrap();
        assert_eq!(count(&conn, "main", "convene_pull").unwrap(), 2);
        kv_set(&conn, "x", &(1u32, true)).unwrap();
        assert_eq!(kv_get::<(u32, bool)>(&conn, "x").unwrap(), Some((1, true)));
        drop(conn);
        let b = backup(&dir).unwrap();
        assert!(b.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exporta_e_restaura_a_conta_em_outra_pasta() {
        let a = tmp_dir("exp_a");
        let b = tmp_dir("exp_b");
        let conn = open(&a).unwrap();
        conn.execute_batch(
            "INSERT INTO convene_profile VALUES (1, 'p', 's', 'r', 'pt', 1, 2);
             INSERT INTO convene_pull VALUES (1, 1, 1, '1', 'r', 'a', 5, 1, '2025-01-01 10:00:00', 0, 1, 'f1');",
        )
        .unwrap();
        kv_set(&conn, "favorites", &[1u32, 2]).unwrap();
        drop(conn);
        let file = std::env::temp_dir().join(format!("tethys_conta_export_{}.db", std::process::id()));
        export_to(&a, &file).unwrap();
        // A pasta de destino já tinha outra coisa: é trocada inteira.
        let other = open(&b).unwrap();
        kv_set(&other, "farm_done", &[9u32]).unwrap();
        drop(other);
        let r = restore_from(&b, &file).unwrap();
        assert_eq!(r, Restored { prefs: 1, pulls: 1 });
        let conn = open(&b).unwrap();
        assert_eq!(kv_get::<Vec<u32>>(&conn, "favorites").unwrap(), Some(vec![1, 2]));
        assert_eq!(kv_get::<Vec<u32>>(&conn, "farm_done").unwrap(), None);
        drop(conn);
        // Um arquivo qualquer não apaga nada.
        let junk = std::env::temp_dir().join(format!("tethys_conta_junk_{}.db", std::process::id()));
        std::fs::write(&junk, b"isto nao e sqlite").unwrap();
        assert!(restore_from(&b, &junk).is_err());
        assert_eq!(kv_get::<Vec<u32>>(&open(&b).unwrap(), "favorites").unwrap(), Some(vec![1, 2]));
        for p in [&file, &junk] {
            let _ = std::fs::remove_file(p);
        }
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }
}
