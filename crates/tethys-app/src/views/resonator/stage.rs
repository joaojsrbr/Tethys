//! O palco da ficha: onde a cena viva fica atrás da página, como ela responde à rolagem e como os blocos
//! chegam quando entram na tela.

use super::HERO_MAX;
use crate::motion::{self, ease_out};
use crate::scene::{Shot, Veil};
use crate::theme;
use egui::emath::TSTransform;
use egui::{lerp, pos2, vec2, Id, Rect, Vec2};
use std::collections::HashMap;

/// Altura do cabeçalho aberto. Com cena ele cede mais tela a ela; sem cena, o de sempre.
pub fn hero_max(area: Rect, live: bool, phone: bool) -> f32 {
    match (live, phone) {
        (false, _) => HERO_MAX,
        (true, false) => (area.height() * 0.42).clamp(HERO_MAX, 470.0),
        (true, true) => (area.height() * 0.54).clamp(HERO_MAX, 480.0),
    }
}

/// A rolagem, do ponto de vista da câmera.
#[derive(Clone, Copy)]
pub struct Scroll {
    /// Quanto o cabeçalho já recolheu (0–1).
    pub fold: f32,
    /// Quanto da página já passou (0–1).
    pub depth: f32,
    /// Altura do cabeçalho neste quadro, e a dele recolhido.
    pub head: f32,
    pub strip: f32,
}

/// O cabeçalho recolhido com cena: uma faixa da altura do rosto.
pub const STRIP: f32 = 112.0;

/// Onde a cena fica. No alto da página ela é o assunto. Conforme o cabeçalho recolhe, a câmera sobe com a
/// leitura até o rosto ficar na faixa que sobra, nítido e vivo, e o conteúdo embaixo fica no escuro liso.
/// Dali em diante ela anda devagar para o lado, no ritmo da página.
pub fn shot(area: Rect, rail: bool, phone: bool, s: Scroll, pointer: Vec2) -> Shot {
    let (w, h) = (area.width(), area.height());
    let x = if phone { 0.5 } else if rail { 0.60 } else { 0.70 };
    let y = if phone { 0.25 } else { 0.235 };
    let k = motion::ease_in_out(s.fold);
    let at = pos2(area.left() + w * (x + if phone { 0.07 * k } else { -0.06 * s.depth }), area.top() + lerp(h * y..=s.strip * 0.44, k));
    // Na faixa baixa o mouse mexe só para os lados: para cima ele tiraria o rosto dela.
    let face = at + pointer * vec2(-9.0, -6.0 * (1.0 - k));
    // Janela larga e baixa: a cena cresce até a pessoa não parecer pequena no meio dela.
    let tall = if phone { h * 0.80 } else { h.max(w * 0.52) };
    let mut shot = Shot::full(area, face, tall * (1.0 - 0.22 * k + 0.08 * s.depth));
    let floor = s.head / h.max(1.0);
    // Recolhida, ela escurece um pouco: há cenas claras, e a faixa não pode chamar mais que o texto.
    let read = Veil { dim: 0.20 * k, under: 0.96 * k, floor, ..Veil::NONE };
    shot.veil = if phone {
        Veil { left: 0.80 * k, foot: 0.94 * (1.0 - k), from: 0.20, ..read }
    } else {
        Veil { left: 0.90, foot: 0.80 * (1.0 - k), from: 0.16, ..read }
    };
    shot
}

// ---------------------------------------------------------------------------
// Blocos que chegam com a rolagem
// ---------------------------------------------------------------------------

/// Quanto um bloco leva para chegar (s), e quanto dele precisa estar à vista para começar.
const ARRIVE: f32 = 0.52;
const PEEK: f32 = 36.0;

/// Os blocos que já chegaram nesta abertura da ficha.
#[derive(Clone, Default)]
struct Arrived {
    opened: f64,
    at: HashMap<Id, f64>,
}

/// Abriu a ficha: todos os blocos voltam a chegar.
pub fn opened(ctx: &egui::Context, now: f64) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("ficha_arrived"), Arrived { opened: now, at: HashMap::new() }));
}

/// Quanto do bloco `salt`, com o topo em `top`, já chegou (0–1, sem curva). Ele começa na primeira vez que
/// entra na tela, `after` segundos depois, e não repete.
pub fn arrival(ui: &egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, top: f32, after: f32, whole: f32) -> f32 {
    let ctx = ui.ctx();
    if theme::reduced(ctx) {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    let id = Id::unique(("ficha_block", salt));
    let seen = top < ui.clip_rect().bottom() - PEEK;
    let t0 = ctx.data_mut(|d| {
        let a = d.get_temp_mut_or_default::<Arrived>(Id::unique("ficha_arrived"));
        if seen {
            // Na abertura, os primeiros esperam o nome entrar.
            Some(*a.at.entry(id).or_insert(now.max(a.opened + 0.22) + after as f64))
        } else {
            a.at.get(&id).copied()
        }
    });
    t0.map_or(0.0, |t0| motion::progress(ctx, t0, whole))
}

/// Desenha `f` como um bloco que chega: sobe `rise` pontos e acende. O lugar dele na página já é o final,
/// então nada em volta se mexe.
pub fn arrive<R>(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, after: f32, rise: f32, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let k = ease_out(arrival(ui, salt, ui.cursor().top(), after, ARRIVE));
    if k >= 1.0 {
        // O mesmo `scope` de `with_visual_transform`: os ids de dentro não mudam no fim.
        return ui.scope(f).inner;
    }
    let up = TSTransform::from_translation(vec2(0.0, (1.0 - k) * rise));
    ui.with_visual_transform(up, |ui| motion::with_opacity(ui, k, f)).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_desce_e_o_veu_fecha_conforme_a_leitura() {
        let area = Rect::from_min_size(pos2(236.0, 44.0), vec2(1684.0, 1036.0));
        let at = |fold: f32, depth: f32| shot(area, true, false, Scroll { fold, depth, head: lerp(430.0..=STRIP, fold), strip: STRIP }, Vec2::ZERO);
        let (top, read) = (at(0.0, 0.0), at(1.0, 1.0));
        // O rosto acaba no meio da faixa, e dela para baixo é escuro.
        assert!(read.face.y > area.top() + STRIP * 0.35 && read.face.y < area.top() + STRIP * 0.6, "{:?}", read.face);
        assert!(top.veil.under == 0.0 && read.veil.under > 0.9 && (read.veil.floor * area.height() - STRIP).abs() < 0.5 && top.veil.dim == 0.0 && read.veil.dim < 0.3);
        // Com a Mesa de farm à direita, o rosto fica à esquerda dela.
        assert!(top.face.x < area.right() - 460.0 - 24.0);
    }

    #[test]
    fn um_bloco_chega_uma_vez_quando_aparece() {
        let ctx = egui::Context::default();
        let run = |time: f64, top: f32| {
            let mut k = 0.0;
            let input = egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))), ..Default::default() };
            let mut first = true;
            let mut out = ctx.run_ui(input, |ui| {
                if std::mem::take(&mut first) {
                    k = arrival(ui, "x", top, 0.0, 0.5);
                }
            });
            out.textures_delta.clear();
            k
        };
        opened(&ctx, 1.0);
        assert_eq!(run(2.0, 900.0), 0.0, "abaixo da tela, espera");
        assert_eq!(run(5.0, 900.0), 0.0);
        assert!(run(6.0, 100.0) < 0.05, "apareceu agora");
        assert_eq!(run(7.0, 100.0), 1.0);
        assert_eq!(run(8.0, 900.0), 1.0, "saiu e voltou: não repete");
        opened(&ctx, 9.0);
        assert!(run(9.1, 100.0) < 0.05, "abriu de novo");
    }
}
