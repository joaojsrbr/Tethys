//! Imagens fora do banco (web).
//!
//! No navegador o `tethys.db` mora inteiro na memória, e quatro quintos dele são imagens. Aqui elas
//! saem para um arquivo à parte, um pacote: os bytes em sequência, sem cabeçalho. O banco fica com o
//! endereço de cada uma na tabela `packed` (arquivo, começo e tamanho) e `blob.data` vazio.
//!
//! - **Ordem:** [`gather`] copia as imagens para o pacote, quem chama guarda o arquivo, e só então
//!   [`commit`] tira os bytes do banco. Interrompido no meio, o banco ainda tem tudo.
//! - **Cada gravação é um pacote novo.** Um pacote nunca muda: quem o está lendo não se perde. O que
//!   ninguém mais usa é apagado ([`files`]).
//! - **Fica no banco** o que o app precisa ler na hora, sem esperar: os emblemas das regiões.
//!
//! No desktop nada disso é usado: lá o SQLite lê do disco.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::{io::Write, path::Path};

/// Onde está uma imagem empacotada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub file: String,
    pub at: u64,
    pub len: u64,
}

/// Uma imagem já copiada para um pacote, à espera do [`commit`].
#[derive(Debug, Clone)]
pub struct Moved {
    sha256: String,
    at: u64,
    len: u64,
}

/// Nome de um pacote feito agora (`ms` desde 1970).
pub fn name(ms: u64) -> String {
    format!("imagens-{ms}.pack")
}

/// Quando o pacote `file` foi feito (`ms` desde 1970). `None` se não é um pacote.
pub fn made_at(file: &str) -> Option<u64> {
    file.strip_prefix("imagens-")?.strip_suffix(".pack")?.parse().ok()
}

fn ensure(conn: &Connection) -> Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS packed (sha256 TEXT PRIMARY KEY, file TEXT NOT NULL, at INTEGER NOT NULL, len INTEGER NOT NULL);")?;
    Ok(())
}

/// Conteúdo que fica no banco: os emblemas das regiões, que o céu lê na hora de se arrumar.
fn kept(conn: &Connection) -> Result<BTreeSet<String>> {
    let logos: Vec<String> = crate::db::regions(conn)?.into_iter().filter_map(|r| r.logo).collect();
    let mut st = conn.prepare("SELECT sha256 FROM asset WHERE path = ?1")?;
    let mut out = BTreeSet::new();
    for path in logos {
        out.extend(st.query_row([path], |r| r.get::<_, String>(0)).optional()?);
    }
    Ok(out)
}

/// Copia para `piece`, em sequência, toda imagem que ainda está no banco e pode sair.
pub fn gather(conn: &Connection, mut piece: impl FnMut(&[u8]) -> Result<()>) -> Result<Vec<Moved>> {
    ensure(conn)?;
    let kept = kept(conn)?;
    let mut st = conn.prepare("SELECT sha256, data FROM blob WHERE length(data) > 0 ORDER BY rowid")?;
    let mut rows = st.query([])?;
    let (mut out, mut at) = (vec![], 0);
    while let Some(r) = rows.next()? {
        let sha256: String = r.get(0)?;
        if kept.contains(&sha256) {
            continue;
        }
        let data = r.get_ref(1)?.as_blob().context("imagem fora do formato")?;
        piece(data)?;
        out.push(Moved { sha256, at, len: data.len() as u64 });
        at += data.len() as u64;
    }
    Ok(out)
}

/// O pacote `file` já está guardado com o que [`gather`] copiou: tira os bytes do banco e devolve o espaço.
pub fn commit(conn: &mut Connection, file: &str, moved: &[Moved]) -> Result<()> {
    let tx = conn.transaction()?;
    {
        let mut put = tx.prepare("INSERT OR REPLACE INTO packed (sha256, file, at, len) VALUES (?1, ?2, ?3, ?4)")?;
        let mut empty = tx.prepare("UPDATE blob SET data = x'' WHERE sha256 = ?1")?;
        for m in moved {
            put.execute(params![m.sha256, file, m.at as i64, m.len as i64])?;
            empty.execute([&m.sha256])?;
        }
    }
    tx.commit()?;
    crate::db::compact(conn);
    Ok(())
}

/// Onde está a imagem `sha256`, se ela saiu do banco.
pub fn find(conn: &Connection, sha256: &str) -> Result<Option<Slot>> {
    ensure(conn)?;
    let mut st = conn.prepare_cached("SELECT file, at, len FROM packed WHERE sha256 = ?1")?;
    Ok(st.query_row([sha256], |r| Ok(Slot { file: r.get(0)?, at: r.get::<_, i64>(1)? as u64, len: r.get::<_, i64>(2)? as u64 })).optional()?)
}

/// Pacotes que o banco usa. Esquece antes o endereço das imagens que um sync apagou.
pub fn files(conn: &Connection) -> Result<BTreeSet<String>> {
    ensure(conn)?;
    conn.execute("DELETE FROM packed WHERE sha256 NOT IN (SELECT sha256 FROM blob)", [])?;
    let mut st = conn.prepare("SELECT DISTINCT file FROM packed")?;
    let rows = st.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// O pacote `file` se perdeu: as imagens dele deixam de existir, e o próximo sync as baixa de novo.
pub fn forget(conn: &mut Connection, file: &str) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM asset WHERE sha256 IN (SELECT sha256 FROM packed WHERE file = ?1)", [file])?;
    tx.execute("DELETE FROM blob WHERE sha256 IN (SELECT sha256 FROM packed WHERE file = ?1)", [file])?;
    tx.execute("DELETE FROM packed WHERE file = ?1", [file])?;
    tx.commit()?;
    Ok(())
}

/// Escreve em `out` a biblioteca pronta que a página publica: `dados.db`, sem imagens, e o pacote delas.
/// Devolve quantas imagens foram e quantos bytes somam. O banco de `data_dir` não muda.
#[cfg(not(target_arch = "wasm32"))]
pub fn publish(data_dir: &Path, out: &Path) -> Result<(usize, u64)> {
    let from = crate::db::open_read(data_dir)?.context("não há tethys.db para publicar")?;
    std::fs::create_dir_all(out)?;
    let to = out.join("dados.db");
    if to.exists() {
        std::fs::remove_file(&to)?;
    }
    // Uma cópia compacta e sem WAL: um arquivo só, que o navegador abre direto.
    from.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    let mut conn = Connection::open(&to)?;
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
    let file = name(ms);
    let mut images = std::io::BufWriter::new(std::fs::File::create(out.join(&file))?);
    let moved = gather(&conn, |b| Ok(images.write_all(b)?))?;
    images.flush()?;
    commit(&mut conn, &file, &moved)?;
    Ok((moved.len(), moved.iter().map(|m| m.len).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tethys-pack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Três imagens: um emblema de região (fica), e duas que saem.
    fn sample(dir: &Path) -> Connection {
        let conn = crate::db::open(dir).unwrap();
        conn.execute_batch(
            r#"INSERT INTO meta VALUES ('regions', '[{"id":1,"name":{"pt":"Huanglong"},"logo":"logo.webp"}]');
               INSERT INTO blob VALUES ('logo', x'0101', 1, 1), ('a', x'AABBCC', 1, 1), ('b', x'DD', 1, 1);
               INSERT INTO asset VALUES ('logo.webp', 'u', 'logo', 2), ('a.webp', 'u', 'a', 3), ('b.webp', 'u', 'b', 1);"#,
        )
        .unwrap();
        conn
    }

    #[test]
    fn as_imagens_saem_do_banco_e_voltam_iguais() {
        let dir = tmp("ida");
        let mut conn = sample(&dir);
        let mut file = vec![];
        let moved = gather(&conn, |b| {
            file.extend_from_slice(b);
            Ok(())
        })
        .unwrap();
        assert_eq!(moved.len(), 2, "o emblema fica");
        // Sem o `commit`, o banco ainda tem tudo.
        assert_eq!(crate::db::read_blob(&conn, "a").unwrap(), Some(vec![0xAA, 0xBB, 0xCC]));
        assert_eq!(find(&conn, "a").unwrap(), None);
        commit(&mut conn, "imagens-1.pack", &moved).unwrap();
        for (sha, want) in [("a", vec![0xAA, 0xBB, 0xCC]), ("b", vec![0xDD])] {
            let s = find(&conn, sha).unwrap().unwrap();
            assert_eq!(file[s.at as usize..(s.at + s.len) as usize], want);
            assert_eq!(crate::db::read_blob(&conn, sha).unwrap(), None);
        }
        assert_eq!(crate::db::read_blob(&conn, "logo").unwrap(), Some(vec![1, 1]));
        assert_eq!(crate::db::asset_index(&conn).unwrap().len(), 3, "as telas seguem achando as três");
        // De novo, não há o que tirar: abrir a página outra vez não refaz nada.
        assert!(gather(&conn, |_| Ok(())).unwrap().is_empty());
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pacote_perdido_faz_o_sync_baixar_de_novo() {
        let dir = tmp("perdido");
        let mut conn = sample(&dir);
        let moved = gather(&conn, |_| Ok(())).unwrap();
        commit(&mut conn, "imagens-1.pack", &moved).unwrap();
        assert_eq!(files(&conn).unwrap(), ["imagens-1.pack".to_string()].into());
        forget(&mut conn, "imagens-1.pack").unwrap();
        assert!(files(&conn).unwrap().is_empty());
        let left: HashMap<_, _> = crate::db::asset_index(&conn).unwrap();
        assert_eq!(left.keys().collect::<Vec<_>>(), ["logo.webp"]);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imagem_apagada_no_sync_solta_o_pacote() {
        let dir = tmp("solta");
        let mut conn = sample(&dir);
        let moved = gather(&conn, |_| Ok(())).unwrap();
        commit(&mut conn, "imagens-1.pack", &moved).unwrap();
        conn.execute_batch("DELETE FROM asset WHERE sha256 IN ('a','b'); DELETE FROM blob WHERE sha256 IN ('a','b');").unwrap();
        assert!(files(&conn).unwrap().is_empty());
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Publica uma biblioteca de verdade e confere imagem por imagem:
    /// `TETHYS_CHECK_DIR=<pasta do app> TETHYS_PACK_DIR=<saída> cargo test -p tethys-sync pack -- --ignored`.
    #[test]
    #[ignore]
    fn biblioteca_real_sai_e_volta_igual() {
        let dir = std::path::PathBuf::from(std::env::var("TETHYS_CHECK_DIR").expect("TETHYS_CHECK_DIR"));
        let out = std::path::PathBuf::from(std::env::var("TETHYS_PACK_DIR").expect("TETHYS_PACK_DIR"));
        publish(&dir, &out).unwrap();
        let (before, after) = (crate::db::open_read(&dir).unwrap().unwrap(), Connection::open(out.join("dados.db")).unwrap());
        let packs: HashMap<String, Vec<u8>> = files(&after).unwrap().into_iter().map(|f| (f.clone(), std::fs::read(out.join(f)).unwrap())).collect();
        let index = crate::db::asset_index(&before).unwrap();
        assert_eq!(index, crate::db::asset_index(&after).unwrap());
        for a in index.values() {
            let want = crate::db::read_blob(&before, &a.sha256).unwrap().unwrap();
            let got = match find(&after, &a.sha256).unwrap() {
                Some(s) => packs[&s.file][s.at as usize..(s.at + s.len) as usize].to_vec(),
                None => crate::db::read_blob(&after, &a.sha256).unwrap().unwrap(),
            };
            assert!(want == got, "{} mudou", a.sha256);
        }
        println!("{} caminhos conferidos", index.len());
    }

    #[test]
    fn a_biblioteca_publicada_tem_as_mesmas_imagens() {
        let (dir, out) = (tmp("publica"), tmp("publica-web"));
        drop(sample(&dir));
        assert_eq!(publish(&dir, &out).unwrap(), (2, 4));
        let conn = Connection::open(out.join("dados.db")).unwrap();
        let s = find(&conn, "a").unwrap().unwrap();
        assert!(made_at(&s.file).is_some());
        let pack = std::fs::read(out.join(&s.file)).unwrap();
        assert_eq!(pack[s.at as usize..(s.at + s.len) as usize], [0xAA, 0xBB, 0xCC]);
        assert!(!out.join("dados.db-wal").exists());
        drop(conn);
        let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(&out));
    }
}
