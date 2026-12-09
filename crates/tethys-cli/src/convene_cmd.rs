//! `tethys-sync convene …`: importa, mostra e exporta o histórico de Convene guardado no
//! `tethys.db`. O histórico só cresce: nenhum comando daqui apaga tiros.

use anyhow::{bail, Context, Result};
use clap::{Subcommand, ValueEnum};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use tethys_sync::convene::{self, ConveneEvent, FiftyFifty, NextFive, Profile};

#[derive(Subcommand)]
pub enum Cmd {
    /// Histórico de Convene (convocações) da conta.
    Convene {
        #[command(subcommand)]
        cmd: ConveneCmd,
    },
}

#[derive(Subcommand)]
pub enum ConveneCmd {
    /// Importa o histórico. Sem opções, acha a URL nos logs do jogo (abra Convocar → Histórico
    /// no jogo antes). Tiros já guardados não são duplicados nem apagados.
    Import {
        /// URL do histórico. Use `-` para ler da entrada padrão (o token não fica no histórico
        /// do terminal).
        #[arg(long, conflicts_with = "log")]
        url: Option<String>,
        /// Arquivo de log do jogo (Client.log ou debug.log).
        #[arg(long)]
        log: Option<PathBuf>,
    },
    /// Lista os logs do jogo achados e se cada um tem a URL do histórico (sem mostrar o token).
    Logs,
    /// Mostra o pity atual de cada banner de cada conta guardada.
    Status {
        /// Só esta conta (player_id).
        #[arg(long)]
        player: Option<String>,
    },
    /// Exporta todos os tiros guardados.
    Export {
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
        /// Arquivo de saída. Padrão: saída padrão.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Só esta conta (player_id).
        #[arg(long)]
        player: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Json,
    Csv,
}

pub fn run(cmd: Cmd, data_dir: &Path) -> Result<()> {
    let Cmd::Convene { cmd } = cmd;
    eprintln!("Pasta do app: {}", data_dir.display());
    match cmd {
        ConveneCmd::Import { url, log } => import(data_dir, url, log),
        ConveneCmd::Logs => {
            let logs = convene::find_logs();
            if logs.is_empty() {
                println!("Nenhum log do jogo achado.");
            }
            for l in logs {
                let has = convene::url_from_log(&l).is_ok();
                println!("{} {}", if has { "com URL " } else { "sem URL " }, l.display());
            }
            Ok(())
        }
        ConveneCmd::Status { player } => status(data_dir, player.as_deref()),
        ConveneCmd::Export { format, out, player } => export(data_dir, format, out.as_deref(), player.as_deref()),
    }
}

fn on_event(e: ConveneEvent) {
    match e {
        ConveneEvent::SearchingLogs => eprintln!("» procurando o log do jogo…"),
        ConveneEvent::FoundLog(p) => eprintln!("» URL achada em {}", p.display()),
        ConveneEvent::Catalog => eprintln!("» lista oficial de banners…"),
        ConveneEvent::Pool { done, total, name, records } => eprintln!("  banner {done} de {total} · {name}: {records} registros"),
        ConveneEvent::Saving => eprintln!("» gravando em tethys.db…"),
    }
}

fn import(data_dir: &Path, url: Option<String>, log: Option<PathBuf>) -> Result<()> {
    let s = match (url, log) {
        (Some(u), _) => {
            let u = if u == "-" {
                let mut line = String::new();
                std::io::stdin().lock().read_line(&mut line).context("ler a URL da entrada padrão")?;
                line
            } else {
                u
            };
            convene::import_url(data_dir, &u, "url", &on_event)?
        }
        (None, Some(log)) => convene::import_log(data_dir, &log, &on_event)?,
        (None, None) => convene::import_from_game(data_dir, &on_event)?,
    };
    eprintln!(
        "OK · conta {} ({}) · {} tiros novos, {} já guardados · {} de {} banners com registros{}",
        convene::mask_id(&s.player_id),
        s.region,
        s.new_pulls,
        s.duplicates,
        s.pools_with_records,
        s.pools_total,
        if s.catalog_fallback { " · lista oficial de banners indisponível, usei a conhecida" } else { "" }
    );
    Ok(())
}

fn selected(conn: &rusqlite::Connection, player: Option<&str>) -> Result<Vec<Profile>> {
    let all = convene::profiles(conn)?;
    let out: Vec<Profile> = all.into_iter().filter(|p| player.is_none_or(|id| p.player_id == id)).collect();
    if out.is_empty() {
        match player {
            Some(id) => bail!("nenhum histórico guardado para a conta {}", convene::mask_id(id)),
            None => bail!("nenhum histórico guardado ainda: rode `tethys-sync convene import`"),
        }
    }
    Ok(out)
}

fn ago(unix: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let s = (now - unix).max(0);
    match s {
        0..=59 => "agora".into(),
        60..=3599 => format!("há {} min", s / 60),
        3600..=86_399 => format!("há {} h", s / 3600),
        _ => format!("há {} d", s / 86_400),
    }
}

fn status(data_dir: &Path, player: Option<&str>) -> Result<()> {
    let conn = convene::open(data_dir)?;
    for p in selected(&conn, player)? {
        println!("Conta {} · {} · {} tiros guardados · importada {}", convene::mask_id(&p.player_id), p.region, p.pulls, ago(p.last_imported_at));
        let pulls = convene::load_pulls(&conn, p.id)?;
        for pool in convene::load_pools(&conn, p.id)? {
            let s = convene::pool_stats(&pool, &pulls);
            if s.total == 0 {
                continue;
            }
            let pity = if s.partial { format!("≥{}", s.pity5) } else { s.pity5.to_string() };
            let next = match s.next {
                NextFive::Guaranteed => " · Garantido",
                NextFive::FiftyFifty => " · 50/50",
                NextFive::Unknown | NextFive::NotApplicable => "",
            };
            let avg = s.avg5.map(|a| format!(" · média {a:.1}")).unwrap_or_default();
            println!(
                "  {:<22} {:>4}/{:<3} 4★ {}/{}{next}{avg} · {} tiros ({}★5 {}★4)",
                pool.short_name,
                pity,
                pool.hard_pity,
                s.pity4,
                convene::PITY4,
                s.total,
                s.count5,
                s.count4
            );
            let fives: Vec<String> = s
                .fives
                .iter()
                .map(|f| {
                    let cost = f.cost.map_or("?".into(), |c| c.to_string());
                    let ff = match f.fifty_fifty {
                        Some(FiftyFifty::Lost) => ", perdeu o 50/50",
                        Some(FiftyFifty::Guaranteed) => ", garantida",
                        _ => "",
                    };
                    format!("{} ({cost}{ff})", f.pull.name)
                })
                .collect();
            if !fives.is_empty() {
                println!("      5★: {}", fives.join(" · "));
            }
        }
    }
    Ok(())
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn export(data_dir: &Path, format: Format, out: Option<&Path>, player: Option<&str>) -> Result<()> {
    let conn = convene::open(data_dir)?;
    let profiles = selected(&conn, player)?;
    let mut w: Box<dyn Write> = match out {
        Some(p) => Box::new(std::io::BufWriter::new(std::fs::File::create(p).with_context(|| format!("criar {}", p.display()))?)),
        None => Box::new(std::io::stdout().lock()),
    };
    let mut total = 0;
    match format {
        Format::Json => {
            let mut accounts = vec![];
            for p in &profiles {
                let pools = convene::load_pools(&conn, p.id)?;
                let pulls = convene::load_pulls(&conn, p.id)?;
                total += pulls.len();
                accounts.push(serde_json::json!({ "profile": p, "pools": pools, "pulls": pulls }));
            }
            serde_json::to_writer_pretty(&mut w, &serde_json::json!({ "format": "tethys-convene/1", "accounts": accounts }))?;
            writeln!(w)?;
        }
        Format::Csv => {
            writeln!(w, "player_id,pool_type,pool,obtained_at,rarity,resource_type,resource_id,name,quantity")?;
            for p in &profiles {
                let pools = convene::load_pools(&conn, p.id)?;
                let pulls = convene::load_pulls(&conn, p.id)?;
                total += pulls.len();
                for u in &pulls {
                    let pool = pools.iter().find(|x| x.pool_type == u.pool_type).map_or("", |x| x.name.as_str());
                    writeln!(
                        w,
                        "{},{},{},{},{},{},{},{},{}",
                        csv_field(&p.player_id),
                        u.pool_type,
                        csv_field(pool),
                        csv_field(&u.obtained_at),
                        u.rarity,
                        csv_field(&u.resource_type),
                        csv_field(&u.resource_id),
                        csv_field(&u.name),
                        u.quantity
                    )?;
                }
            }
        }
    }
    w.flush()?;
    eprintln!("{total} tiros exportados de {} conta(s)", profiles.len());
    Ok(())
}
