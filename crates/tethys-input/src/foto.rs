//! Só no build de desenvolvimento: `--foto <png>` tira uma foto do overlay com as teclas de
//! mentira e fecha. A janela fica fora da tela e sem foco, então conferir o desenho não atrapalha
//! quem está usando o PC. `--foto-fase <ms>` escolhe o instante da demonstração; com `--foto-luta
//! <arquivo.tethysrun>`, o da luta gravada, que toca no lugar dela.

use std::path::{Path, PathBuf};
use tethys_input::input::{now_ms, DEMO_MS};
use tethys_input::rec::Player;

/// Quanto a janela sai para a esquerda da tela (px).
pub const AWAY: i32 = -8_000;

pub struct Foto {
    out: PathBuf,
    /// Instante do ciclo da demonstração (ms).
    pub phase: i64,
    pub freeze: bool,
    /// `--foto-mouse x,y` (pontos): o mouse parado aí, para conferir o balão da linha do tempo.
    pub mouse: Option<egui::Pos2>,
    pub fight: Option<Player>,
    start: i64,
    asked: bool,
}

impl Foto {
    pub fn new(out: PathBuf, phase: i64, freeze: bool, mouse: Option<String>, fight: Option<String>) -> Foto {
        let fight = fight.and_then(|f| tethys_sync::run::decode(&std::fs::read(f).ok()?).ok()?.0.into_iter().next()).map(Player::new);
        let mouse = mouse.and_then(|v| {
            let (x, y) = v.split_once(',')?;
            Some(egui::pos2(x.parse().ok()?, y.parse().ok()?))
        });
        Foto { out, phase, freeze, mouse, fight, start: now_ms(), asked: false }
    }

    /// Um quadro: pede a foto na hora certa, depois que o desenho assentou e a linha do tempo
    /// encheu.
    pub fn tick(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        let t = now_ms();
        // `--foto -`: só a janela, fora da tela, para medir o estado dela.
        let wait = if self.fight.is_some() { 5_000 } else { 2_500 };
        if self.out == Path::new("-") || self.asked || t - self.start < wait || (self.fight.is_none() && (t - self.phase).rem_euclid(DEMO_MS) >= 60) {
            return;
        }
        self.asked = true;
        let (out, ctx2) = (self.out.clone(), ctx.clone());
        ctx.request_screenshot(move |img| {
            save(&img, &out);
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
        });
    }
}

/// Sobre um cenário claro à esquerda e escuro à direita (o alfa já vem multiplicado).
fn save(img: &egui::ColorImage, out: &Path) {
    let [w, h] = img.resolution();
    let mut png = image::RgbImage::new(w as u32, h as u32);
    for (i, c) in img.pixels().iter().enumerate() {
        let k = (i % w) as f32 / w as f32;
        let sky = [150.0 - 110.0 * k, 165.0 - 115.0 * k, 175.0 - 110.0 * k];
        let a = 1.0 - c.a() as f32 / 255.0;
        let px = |v: u8, s: f32| (v as f32 + s * a).min(255.0) as u8;
        png.put_pixel((i % w) as u32, (i / w) as u32, image::Rgb([px(c.r(), sky[0]), px(c.g(), sky[1]), px(c.b(), sky[2])]));
    }
    let _ = png.save(out);
}
