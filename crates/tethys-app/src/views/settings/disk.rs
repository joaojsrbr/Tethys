//! Quanto a pasta do app ocupa, dividido pelo que há nela. Medido numa thread, a cada entrada na
//! tela: a pasta tem milhares de arquivos pequenos.

use super::super::calc::bits;
use super::super::*;
use egui::{pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// O que vai em cada parte: arquivos da raiz (pelo começo do nome) e pastas. Só o que é do app: se
/// a pasta escolhida tiver outras coisas, elas não entram na conta.
const PARTS: [(&str, &[&str], &[&str]); 5] = [
    ("Biblioteca e imagens", &["tethys.db"], &[]),
    ("Cenas animadas", &[], &["scenes"]),
    ("Respostas das fontes", &[], &["raw"]),
    ("Sua conta e as cópias", &["conta.db"], &["backups"]),
    ("Ajustes", &["app.ron", "banners.json", "agente-uso.json", "agente.db"], &["overlay"]),
];
/// Tons da barra, na ordem de `PARTS`.
const TONES: [f32; 5] = [0.92, 0.62, 0.42, 0.28, 0.18];

type Sizes = [u64; PARTS.len()];
/// Entrada na tela, sync e conta: quando um muda, mede de novo.
type Stamp = (f64, u64, bool);

#[derive(Default)]
pub struct Gauge {
    at: Option<(PathBuf, Stamp)>,
    /// A última medida fica à vista enquanto a nova não chega.
    sizes: Arc<Mutex<Option<Sizes>>>,
}

impl Gauge {
    pub fn refresh(&mut self, ctx: &egui::Context, dir: &Path, stamp: Stamp) {
        if self.at.as_ref().is_some_and(|(d, s)| d == dir && *s == stamp) {
            return;
        }
        self.at = Some((dir.to_owned(), stamp));
        let (dir, out, ctx) = (dir.to_owned(), self.sizes.clone(), ctx.clone());
        // Sem thread, a tela só fica sem a medida.
        let _ = std::thread::Builder::new().name("tethys-disk".into()).spawn(move || {
            let v = measure(&dir);
            if let Ok(mut o) = out.lock() {
                *o = Some(v);
            }
            ctx.request_repaint();
        });
    }
}

fn measure(dir: &Path) -> Sizes {
    PARTS.map(|(_, files, dirs)| {
        let loose: u64 = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_str().is_some_and(|n| files.iter().any(|f| n.starts_with(f))))
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum();
        loose + dirs.iter().map(|d| tree(&dir.join(d))).sum::<u64>()
    })
}

/// Soma de uma pasta (não segue atalhos: `metadata` da entrada é a do próprio atalho).
fn tree(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => tree(&e.path()),
            Ok(m) if m.is_file() => m.len(),
            _ => 0,
        })
        .sum()
}

pub fn show(ui: &mut egui::Ui, g: &Gauge) {
    let sizes = g.sizes.lock().ok().and_then(|s| *s);
    let total: u64 = sizes.iter().flatten().sum();
    // Lista de altura fixa (as partes são sempre as mesmas): a página não pula quando a medida chega.
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter();
    let value = if sizes.is_some() { human_bytes(total) } else { "…".into() };
    let num = p.text(head.left_center(), egui::Align2::LEFT_CENTER, value, egui::FontId::new(FS_READOUT, theme::display()), STAR);
    p.text(pos2(num.right() + 6.0, head.center().y + 2.0), egui::Align2::LEFT_CENTER, "no disco", bits::sans(FS_CONTROL), MUTED);
    ui.add_space(S1);

    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(bar, 2.0, CONTROL);
    let mut x = bar.left();
    for (size, tone) in sizes.iter().flatten().zip(TONES) {
        let w = bar.width() * *size as f32 / total.max(1) as f32;
        // Um vão de 1 ponto separa as partes; a que não chega a isso fica só na lista.
        if w > 1.5 {
            p.rect_filled(Rect::from_min_max(pos2(x, bar.top()), pos2(x + w - 1.0, bar.bottom())), 2.0, with_alpha(STAR, tone));
        }
        x += w;
    }
    ui.add_space(S2);
    // Em duas colunas quando cabem, na ordem da barra (a primeira coluna desce antes).
    let cols = if ui.available_width() >= 480.0 { 2 } else { 1 };
    let rows = PARTS.len().div_ceil(cols);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * 20.0), Sense::hover());
    let w = (area.width() - S5 * (cols as f32 - 1.0)) / cols as f32;
    let p = ui.painter();
    for (i, (name, _, _)) in PARTS.iter().enumerate() {
        let at = area.min + vec2((w + S5) * (i / rows) as f32, 20.0 * (i % rows) as f32);
        let r = Rect::from_min_size(at, vec2(w, 20.0));
        p.rect_filled(Rect::from_center_size(pos2(r.left() + 4.0, r.center().y), Vec2::splat(8.0)), 2.0, with_alpha(STAR, TONES[i]));
        p.text(pos2(r.left() + S4, r.center().y), egui::Align2::LEFT_CENTER, *name, bits::sans(FS_LABEL), MUTED);
        let v = sizes.map_or("…".into(), |s| human_bytes(s[i]));
        p.text(r.right_center(), egui::Align2::RIGHT_CENTER, v, bits::sans(FS_LABEL), TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conta_so_o_que_e_do_app() {
        let dir = std::env::temp_dir().join(format!("tethys-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("raw/encore")).unwrap();
        std::fs::create_dir_all(dir.join("fotos")).unwrap();
        for (f, n) in [("tethys.db", 100), ("tethys.db-wal", 20), ("conta.db", 7), ("raw/index.json", 3), ("raw/encore/a.json", 5), ("fotos/x.jpg", 999), ("notas.txt", 999)] {
            std::fs::write(dir.join(f), vec![0u8; n]).unwrap();
        }
        assert_eq!(measure(&dir), [120, 0, 8, 7, 0]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(measure(&dir), [0; 5]);
    }
}
