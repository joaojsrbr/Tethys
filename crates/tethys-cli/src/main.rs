mod convene_cmd;

use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
use tethys_sync::{SyncEvent, SyncOptions};

/// Sincroniza a biblioteca do TETHYS (dados + assets) para a pasta do app.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Pasta do app. Padrão: pasta "data" ao lado do executável (ou TETHYS_DATA_DIR).
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Idiomas, o primeiro é o principal.
    #[arg(long, value_delimiter = ',', default_value = "pt,en")]
    langs: Vec<String>,
    /// Baixa de novo todos os assets.
    #[arg(long)]
    force_assets: bool,
    /// Não usa a Nanoka (armas recomendadas e EXP); fica só a Encore.
    #[arg(long)]
    no_nanoka: bool,
    /// Não usa os guias oficiais da Kuro (equipes recomendadas).
    #[arg(long)]
    no_guides: bool,
    /// Não usa as tabelas do cliente do jogo (sistema de ecos da Oficina).
    #[arg(long)]
    no_tables: bool,
    /// Não usa a planilha da comunidade (dano por rotação de cada time).
    #[arg(long)]
    no_dpr: bool,
    /// Depois do sync, escreve nesta pasta a biblioteca pronta da web: `dados.db` e o pacote de imagens.
    #[arg(long, value_name = "PASTA")]
    web_library: Option<PathBuf>,
    /// Sem subcomando: sincroniza a biblioteca.
    #[command(subcommand)]
    cmd: Option<convene_cmd::Cmd>,
}

fn main() -> Result<()> {
    let a = Args::parse();
    if let Some(cmd) = a.cmd {
        return convene_cmd::run(cmd, &a.data_dir.unwrap_or_else(tethys_sync::default_data_dir));
    }
    let mut opts = SyncOptions { langs: a.langs, force_assets: a.force_assets, ..Default::default() };
    opts.sources.nanoka = !a.no_nanoka;
    opts.sources.kuro_guides = !a.no_guides;
    opts.sources.echo_tables = !a.no_tables;
    opts.sources.dpr_sheet = !a.no_dpr;
    if let Some(d) = a.data_dir {
        opts.data_dir = d;
    }
    eprintln!("Pasta do app: {}", opts.data_dir.display());
    let summary = tethys_sync::sync(&opts, &|e| match e {
        SyncEvent::Stage(s) => eprintln!("» {s:?}"),
        SyncEvent::Fetching { source, files } if files == 1 || files.is_multiple_of(25) => eprintln!("  {source}: {files} documentos"),
        SyncEvent::Assets { done, total, .. } if done == total || done.is_multiple_of(25) => eprintln!("  assets {done}/{total}"),
        _ => {}
    })?;
    eprintln!(
        "OK em {} ms · {} Resonators · assets: {} baixados, {} reaproveitados, {} falharam, {} não existem na fonte · novos: {:?}",
        summary.duration_ms,
        summary.resonators,
        summary.assets_downloaded,
        summary.assets_reused,
        summary.assets_failed.len(),
        summary.assets_missing.len(),
        summary.added
    );
    for f in &summary.assets_failed {
        eprintln!("  falhou: {f}");
    }
    for f in &summary.assets_missing {
        eprintln!("  não existe na fonte: {f}");
    }
    if let Some(out) = a.web_library {
        let (images, bytes) = tethys_sync::pack::publish(&opts.data_dir, &out)?;
        eprintln!("Biblioteca da web em {}: {images} imagens, {:.1} MB", out.display(), bytes as f64 / 1_048_576.0);
    }
    Ok(())
}
