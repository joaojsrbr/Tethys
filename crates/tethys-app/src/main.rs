#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account_io;
mod app;
mod assets;
#[cfg(not(target_arch = "wasm32"))]
mod assoc;
mod backdrop;
mod figure;
mod gif;
mod icon;
mod gpu;
mod motion;
mod offscreen;
mod perf;
mod roster;
mod scene;
mod shutter;
mod sidebar;
mod sync_ctl;
mod route;
mod theme;
mod updater;
mod user;
mod views;
#[cfg(target_arch = "wasm32")]
mod web;

/// Conta a memória do app (o medidor F3 separa o heap do app do driver de vídeo).
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOC: perf::Counting = perf::Counting;

/// O título da janela, pelo qual um segundo `tethys.exe` acha a que já está aberta.
#[cfg(not(target_arch = "wasm32"))]
const TITLE: &str = "TETHYS — Arquivo da Black Shores";

/// Navegador: restaura os bancos guardados e abre o app no `<canvas>` da página.
#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // `--export-icon <pasta>`: grava o ícone (.ico + PNGs) e sai, sem abrir janela.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--export-icon") {
        let dir = args.get(i + 1).map(std::path::PathBuf::from).unwrap_or_else(|| "crates/tethys-app/assets/icon".into());
        if let Err(e) = icon::export(&dir) {
            eprintln!("ícone: {e:#}");
            std::process::exit(1);
        }
        println!("ícone gravado em {}", dir.display());
        return Ok(());
    }
    let base_data_dir = tethys_sync::default_data_dir();
    // Dois cliques num arquivo de luta: quem mostra é a janela que já está aberta, se houver.
    if let Some(f) = assoc::file_arg(&args) {
        let _ = tethys_sync::overlay::request_open(&base_data_dir, &f);
        if assoc::show_open(TITLE) {
            return Ok(());
        }
    }
    // Portátil recém-atualizado: conta a abertura (e volta a versão antiga se a nova caiu).
    updater::boot();
    let _ = std::fs::create_dir_all(&base_data_dir);
    // O app.ron morava na pasta padrão do eframe (`%APPDATA%\TETHYS\data`). Primeira abertura com a
    // pasta nova: traz a cópia antiga, para preferências, favoritos e planos não sumirem.
    let app_ron = base_data_dir.join("app.ron");
    if !app_ron.exists() {
        if let Some(old) = eframe::storage_dir("TETHYS").map(|d| d.join("app.ron")).filter(|p| p.is_file()) {
            let _ = std::fs::copy(old, &app_ron);
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(std::sync::Arc::new(icon::window_icon()))
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            // Barra de título própria (integrada ao app); bordas de redimensionar feitas no app.
            .with_decorations(false),
        persist_window: true,
        persistence_path: Some(app_ron),
        ..Default::default()
    };
    eframe::run_native("TETHYS", options, Box::new(|cc| Ok(Box::new(app::TethysApp::new(cc)))))
}
