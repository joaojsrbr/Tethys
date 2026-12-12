//! Ícone do app: **o Pilar do Tethys** — torre de luz com três colares de "olho" e órbitas em
//! volta, branca sobre fundo transparente. A arte é `assets/icon/tethys.png` (1024 px, embutida no
//! executável); daqui saem o ícone da janela e da barra de tarefas, a marca dentro do app e o
//! `--export-icon`. O ícone do `.exe` (Explorer, atalhos) é o `assets/icon/tethys.ico`, gravado no
//! executável pelo `build.rs`.
//!
//! `tethys.exe --export-icon <pasta>` grava `tethys.ico` (16–256 px) e os PNGs.

/// Arte mestre (RGBA, 1024×1024, fundo transparente).
const MASTER: &[u8] = include_bytes!("../assets/icon/tethys.png");

/// Ícone RGBA (não pré-multiplicado) de `size`×`size`, reduzido da arte mestre.
pub fn rgba(size: u32) -> Vec<u8> {
    let Ok(img) = image::load_from_memory_with_format(MASTER, image::ImageFormat::Png) else {
        return vec![0; (size * size * 4) as usize];
    };
    img.resize_exact(size, size, image::imageops::FilterType::Lanczos3).to_rgba8().into_raw()
}

/// Ícone da janela e da barra de tarefas.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn window_icon() -> egui::IconData {
    let size = 256;
    egui::IconData { rgba: rgba(size), width: size, height: size }
}

/// O ícone como textura, reduzido para o tamanho exato em pixels físicos (fica nítido em vez de
/// a GPU encolher a imagem grande). Fica em cache por tamanho.
pub fn texture(ctx: &egui::Context, size_pt: f32) -> egui::TextureHandle {
    let px = (size_pt * ctx.pixels_per_point()).round().clamp(16.0, 512.0) as u32;
    let id = egui::Id::unique(("tethys_app_icon_tex", px));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba(px));
    let t = ctx.load_texture(format!("tethys_app_icon_{px}"), img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Pinta o ícone em `rect` (quadrado), com `tint` multiplicando as cores.
pub fn paint(ui: &egui::Ui, rect: egui::Rect, tint: egui::Color32) {
    let tex = texture(ui.ctx(), rect.width());
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), rect, uv, tint);
}

/// Grava `tethys.ico` (entradas PNG de 16 a 256 px) e `tethys-<n>.png` em `dir`.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn export(dir: &std::path::Path) -> anyhow::Result<()> {
    use image::ImageEncoder;
    std::fs::create_dir_all(dir)?;
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs: Vec<(u32, Vec<u8>)> = vec![];
    for s in sizes {
        let mut buf = vec![];
        image::codecs::png::PngEncoder::new(&mut buf).write_image(&rgba(s), s, s, image::ExtendedColorType::Rgba8)?;
        std::fs::write(dir.join(format!("tethys-{s}.png")), &buf)?;
        pngs.push((s, buf));
    }
    // ICO com entradas PNG (aceito pelo Windows Vista em diante).
    let mut ico: Vec<u8> = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (s, data) in &pngs {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        ico.extend_from_slice(&[b, b, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &pngs {
        ico.extend_from_slice(data);
    }
    std::fs::write(dir.join("tethys.ico"), ico)?;
    Ok(())
}
