//! O overlay inteiro (teclas, linha do tempo e legenda) desenhado num ponto. É a mesma função no
//! jogo e na prévia do app.

use crate::draw::{self, ease_out, Look, Shown};
use crate::geom::Layout;
use crate::guide;
use crate::input::{Device, Live};
use crate::pad::PAD_W;
use crate::team::Team;
use crate::{rail, timeline};
use egui::{pos2, vec2, Painter, Pos2};
use tethys_sync::overlay::{Config, Style};

/// Qual aparelho o desenho das teclas mostra agora.
pub fn device(shown: Shown, l: &Live) -> Device {
    match shown {
        Shown::Keys => Device::Keys,
        Shown::Pad => Device::Pad,
        Shown::Both => l.device,
    }
}

/// Desenha em `o` (o canto da área, já dentro da margem). `dev_k`: 0 = teclado, 1 = controle, e no
/// meio a troca animada. `true` enquanto a linha do tempo se mexe.
#[allow(clippy::too_many_arguments)]
pub fn paint(p: &Painter, o: Pos2, lay: &Layout, l: &Live, team: &Team, c: &Config, dev_k: f32, look: &Look) -> bool {
    if let Some(at) = lay.diagram {
        let kb = ease_out(1.0 - dev_k);
        let gp = ease_out(dev_k);
        if kb > 0.01 {
            draw::keyboard(p, o + at + vec2(-10.0 * (1.0 - kb), 0.0), l, team, c.mouse, &look.faded(kb));
        }
        if gp > 0.01 {
            // No automático, o espaço é o do teclado (mais largo): o controle fica no meio dele.
            let mid = (draw::diagram_w(lay.shown, c.mouse) - PAD_W) / 2.0;
            draw::gamepad(p, o + at + vec2(mid + 10.0 * (1.0 - gp), 0.0), l, team, &look.faded(gp));
        }
    }
    if let Some(r) = lay.guide {
        guide::strip(p, r.translate(o.to_vec2()), l, team, look);
    }
    if let Some(r) = lay.timers {
        guide::timers(p, r.translate(o.to_vec2()), l, team, look);
    }
    let span = (lay.secs * 1_000.0) as i64;
    let tl = lay.timeline.translate(o.to_vec2());
    // No automático, a linha do tempo mostra tudo (teclado e controle); só o desenho troca.
    let only = (lay.shown != Shown::Both).then_some(device(lay.shown, l));
    // Antes da linha do tempo: a dica do mouse, que é dela, fica por cima.
    if let Some(y) = lay.caption {
        timeline::caption(p, pos2(tl.right() - rail::PAD_R + 2.0, o.y + y), l, team, look);
    }
    match c.style {
        Style::Rail => rail::rail(p, tl, l, team, only, span, look),
        Style::List => timeline::list(p, tl, l, team, only, span, look),
    }
}
