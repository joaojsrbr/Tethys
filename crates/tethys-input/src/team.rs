//! O time escolhido no app (`overlay/time.json` + imagens em `overlay/time/`), já como texturas.

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::Path;
use tethys_sync::overlay::{self, Skill};

/// Ícones maiores que isso são reduzidos (o overlay desenha a 16–20 pt, até 2,5×).
const ICON_PX: u32 = 128;

pub struct Slot {
    pub name: String,
    pub color: Color32,
    pub avatar: Option<TextureHandle>,
    pub icons: HashMap<Skill, TextureHandle>,
}

#[derive(Default)]
pub struct Team {
    /// As vagas 1, 2 e 3; `None` = ninguém escolhido nela.
    pub slots: Vec<Option<Slot>>,
}

impl Team {
    pub fn slot(&self, n: Option<u8>) -> Option<&Slot> {
        n.and_then(|n| self.slots.get(n as usize)?.as_ref())
    }

    pub fn icon(&self, n: Option<u8>, s: Option<Skill>) -> Option<&TextureHandle> {
        self.slot(n)?.icons.get(&s?)
    }
}

fn texture(ctx: &egui::Context, dir: &Path, file: &str) -> Option<TextureHandle> {
    // Só o nome do arquivo: nada de sair da pasta do time.
    let name = Path::new(file).file_name()?;
    let bytes = std::fs::read(dir.join(name)).ok()?;
    let mut img = image::load_from_memory(&bytes).ok()?;
    if img.width() > ICON_PX || img.height() > ICON_PX {
        img = img.resize(ICON_PX, ICON_PX, image::imageops::FilterType::Lanczos3);
    }
    let rgba = img.to_rgba8();
    let ci = ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    // Desenhado bem menor que a imagem: sem os níveis reduzidos (mipmap) as bordas serrilham.
    let smooth = TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    Some(ctx.load_texture(format!("time/{}", name.to_string_lossy()), ci, smooth))
}

pub fn load(ctx: &egui::Context, data: &Path) -> Team {
    let t = overlay::load_team(data);
    let dir = overlay::team_dir(data);
    let slots = t
        .slots
        .iter()
        .take(3)
        .map(|s| {
            (s.id != 0).then(|| Slot {
                name: s.name.clone(),
                color: Color32::from_rgb(s.color[0], s.color[1], s.color[2]),
                avatar: s.avatar.as_deref().and_then(|f| texture(ctx, &dir, f)),
                icons: Skill::ALL.iter().filter_map(|k| Some((*k, texture(ctx, &dir, s.icon(*k)?)?))).collect(),
            })
        })
        .collect();
    Team { slots }
}
