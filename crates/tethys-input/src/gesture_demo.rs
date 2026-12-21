//! Só no build de desenvolvimento: um mouse de mentira que move e puxa a moldura por todos os
//! lados, pela mesma entrada do mouse de verdade, e anota onde ela foi parar em
//! `overlay/gesto.log`. Confere o gesto inteiro sem tomar o mouse de quem está usando o PC.

use egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::io::Write;
use std::path::Path;

/// Lado puxado ((0, 0) = mover) e quanto o mouse anda (px).
const STEPS: [((i8, i8), Vec2); 12] = [
    ((0, 0), vec2(260.0, -120.0)),
    ((1, 0), vec2(150.0, 0.0)),
    ((1, 0), vec2(-100.0, 0.0)),
    ((-1, 0), vec2(-90.0, 0.0)),
    ((0, 1), vec2(0.0, 80.0)),
    ((0, -1), vec2(0.0, 60.0)),
    ((1, 1), vec2(110.0, 70.0)),
    ((-1, -1), vec2(-60.0, -50.0)),
    ((1, -1), vec2(70.0, -40.0)),
    ((-1, 1), vec2(50.0, -60.0)),
    ((0, 0), vec2(-3_000.0, 0.0)),
    ((0, 0), vec2(400.0, 60.0)),
];
/// Quadros de cada passo: chega, aperta, anda, solta, espera.
const PRESS: u32 = 4;
const MOVE_END: u32 = 24;
const RELEASE: u32 = 28;
const END: u32 = 40;
/// Quadros até a janela assentar antes do primeiro passo.
const WARMUP: i64 = -60;

pub struct Script {
    pub cursor: Pos2,
    step: usize,
    frame: i64,
    from: Pos2,
    before: Rect,
    down: bool,
}

impl Default for Script {
    fn default() -> Self {
        Script { cursor: pos2(5.0, 5.0), step: 0, frame: WARMUP, from: Pos2::ZERO, before: Rect::NOTHING, down: false }
    }
}

impl Script {
    /// Troca o mouse de verdade pelo de mentira na entrada do egui.
    pub fn feed(&mut self, raw: &mut egui::RawInput, ppp: f32) {
        raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::PointerGone | egui::Event::MouseMoved(_) | egui::Event::MouseWheel { .. }));
        // No modo Ajustar a janela começa em (0, 0): a tela é a própria janela.
        let pos = (self.cursor.to_vec2() / ppp).to_pos2();
        raw.events.push(egui::Event::PointerMoved(pos));
        let want = self.step < STEPS.len() && (PRESS as i64..RELEASE as i64).contains(&self.frame);
        if want != self.down {
            self.down = want;
            raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: want, modifiers: egui::Modifiers::NONE });
        }
    }

    /// Um quadro: `f` é a moldura agora (px).
    pub fn tick(&mut self, f: Rect, scale: f32, secs: f32, data: &Path) {
        let Some((edges, d)) = STEPS.get(self.step).copied() else { return };
        self.frame += 1;
        if self.frame == 1 {
            self.before = f;
            let at = |s: i8, lo: f32, hi: f32| match s {
                -1 => lo,
                1 => hi,
                _ => (lo + hi) / 2.0,
            };
            self.from = pos2(at(edges.0, f.left(), f.right()), at(edges.1, f.top(), f.bottom()));
            self.cursor = self.from;
        }
        if self.frame > PRESS as i64 + 1 {
            let k = ((self.frame - PRESS as i64) as f32 / (MOVE_END - PRESS) as f32).clamp(0.0, 1.0);
            self.cursor = self.from + d * k;
        }
        if self.frame >= END as i64 {
            let b = self.before;
            let line = format!(
                "{edges:?} mouse {:+.0},{:+.0} | esq {:+.0} dir {:+.0} cima {:+.0} baixo {:+.0} | {:.0}x{:.0} em {:.0},{:.0} | {:.0}% {secs:.2} s\n",
                d.x, d.y, f.left() - b.left(), f.right() - b.right(), f.top() - b.top(), f.bottom() - b.bottom(), f.width(), f.height(), f.left(), f.top(), scale * 100.0
            );
            if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(tethys_sync::overlay::dir(data).join("gesto.log")) {
                let _ = o.write_all(line.as_bytes());
            }
            self.step += 1;
            self.frame = 0;
        }
    }
}
