//! A moldura do overlay: onde cada parte fica e as contas de mover e redimensionar.
//!
//! A moldura é um retângulo em pixels da tela, dono do lugar e do tamanho. Uma direção dela manda
//! no tamanho de tudo (escala) e a outra na duração da linha do tempo, então ela segue o mouse
//! nos dois eixos:
//! - Trilho: altura = tamanho, largura = duração;
//! - Lista: largura = tamanho, altura = duração.

use crate::draw::{self, Shown};
use crate::{bar, guide, rail, timeline};
use egui::{pos2, vec2, Pos2, Rect, Vec2};
use tethys_sync::overlay::{self, Config, Layout as Pieces, Place, Style};

/// Margem em volta de tudo e espaço entre as partes.
pub const MARGIN: f32 = 6.0;
const GAP: f32 = 10.0;
/// Tamanho de quem abre pela primeira vez (sem `lugar.json`).
pub const DEFAULT_SCALE: f32 = 1.3;
/// Quanto da moldura (px) nunca sai da tela.
const KEEP: f32 = 60.0;

/// Onde cada parte fica, em pontos (antes da escala), a partir da margem.
pub struct Layout {
    pub shown: Shown,
    pub diagram: Option<Vec2>,
    pub timeline: Rect,
    /// Duração que cabe na linha do tempo (com as teclas, ela nunca fica menor que elas).
    pub secs: f32,
    pub caption: Option<f32>,
    /// A rotação alvo, em cima de tudo, e os tempos desde o último uso, embaixo.
    pub guide: Option<Rect>,
    pub timers: Option<Rect>,
    pub size: Vec2,
}

impl Layout {
    /// Onde o conteúdo começa, abaixo da faixa da alça.
    pub const TOP: f32 = bar::CHROME_H + GAP;
}

pub fn layout(c: &Config) -> Layout {
    let shown = match c.device {
        overlay::Device::Keyboard => Shown::Keys,
        overlay::Device::Gamepad => Shown::Pad,
        overlay::Device::Auto => Shown::Both,
    };
    // No alto, a faixa da alça discreta e da dica. É a mesma no modo Ajustar: nada pula ao sair.
    let y0 = Layout::TOP + if c.guide { guide::GUIDE_H + GAP } else { 0.0 };
    let full = c.layout == Pieces::Full;
    let dw = if full { draw::diagram_w(shown, c.mouse) } else { 0.0 };
    let (timeline, secs, caption, w, h) = match c.style {
        // Trilho: embaixo das teclas, a legenda encostada no "agora".
        Style::Rail => {
            let top = if full { y0 + draw::KB_H + GAP } else { y0 };
            let size = rail::size(c.timeline_secs);
            let r = Rect::from_min_size(pos2(0.0, top), vec2(size.x.max(dw), size.y));
            let cap = c.words.then_some(r.bottom() + 2.0);
            let h = cap.map_or(r.bottom(), |y| y + timeline::CAPTION_H);
            (r, rail::secs(r.width()), cap, r.width(), h)
        }
        // Lista: ao lado das teclas (ela já diz o nome de cada ação; não leva legenda).
        Style::List => {
            let left = if full { dw + 2.0 * GAP } else { 0.0 };
            let size = timeline::list_size(c.timeline_secs);
            let r = Rect::from_min_size(pos2(left, y0), vec2(size.x, size.y.max(if full { draw::KB_H } else { 0.0 })));
            (r, timeline::list_secs(r.height()), None, r.right(), r.bottom())
        }
    };
    // No meio do trilho; ao lado da lista.
    let x = if c.style == Style::Rail { (w - dw) / 2.0 } else { 0.0 };
    let diagram = full.then_some(vec2(x, y0));
    let guide = c.guide.then(|| Rect::from_min_size(pos2(0.0, Layout::TOP), vec2(w, guide::GUIDE_H)));
    let timers = c.timers.then(|| Rect::from_min_size(pos2(0.0, h + GAP), vec2(w, guide::timers_h(w))));
    let h = timers.map_or(h, |r| r.bottom());
    Layout { shown, diagram, timeline, secs, caption, guide, timers, size: vec2(w, h) + Vec2::splat(2.0 * MARGIN) }
}

/// A moldura na tela. `unit`: pixels por ponto do sistema, sem a escala do overlay.
pub fn frame(c: &Config, place: Option<Place>, default_scale: f32, screen: Vec2, unit: f32) -> Rect {
    let size = layout(c).size;
    match place {
        Some(p) => Rect::from_min_size(pos2(p.x * screen.x, p.y * screen.y).round(), (size * p.scale * unit).round()),
        // Padrão: canto inferior esquerdo (o HUD de habilidades fica à direita, a vida no meio).
        None => {
            let s = (size * default_scale * unit).round();
            Rect::from_min_size(pos2(screen.x * 0.025, screen.y * 0.8 - s.y).round(), s)
        }
    }
}

pub fn place(at: Pos2, scale: f32, screen: Vec2) -> Place {
    Place { x: at.x / screen.x, y: at.y / screen.y, scale }
}

/// Puxou a moldura de `start` por `d` px. Devolve o canto novo, a escala e a duração.
pub fn resize(c: &Config, scale: f32, start: Rect, edges: (i8, i8), d: Vec2, unit: f32) -> (Pos2, f32, f32) {
    let want = start.size() + vec2(d.x * edges.0 as f32, d.y * edges.1 as f32);
    let now = layout(c);
    let base = now.size;
    // O lado que não foi puxado guarda a medida que tinha; a duração se acerta para isso.
    let (sized, s) = match c.style {
        Style::Rail => (edges.1 != 0, want.y / (base.y * unit)),
        Style::List => (edges.0 != 0, want.x / (base.x * unit)),
    };
    let scale = if sized { ((s * 100.0).round() / 100.0).clamp(*Place::SCALE.start(), *Place::SCALE.end()) } else { scale };
    let inner = want / (scale * unit) - Vec2::splat(2.0 * MARGIN);
    let secs = match c.style {
        Style::Rail => rail::secs(inner.x),
        // Tudo o que não é a lista tem altura fixa.
        Style::List => timeline::list_secs(inner.y - (base.y - 2.0 * MARGIN - now.timeline.height())),
    }
    .clamp(*Config::SECS.start(), *Config::SECS.end());
    let size = (layout(&Config { timeline_secs: secs, ..*c }).size * scale * unit).round();
    // O lado oposto ao puxado fica parado.
    let x = if edges.0 < 0 { start.right() - size.x } else { start.left() };
    let y = if edges.1 < 0 { start.bottom() - size.y } else { start.top() };
    (pos2(x, y), scale, secs)
}

/// Arrastou a moldura inteira: segue o mouse, sem deixar que ela suma da tela.
pub fn moved(start: Rect, d: Vec2, screen: Vec2) -> Pos2 {
    let p = start.min + d;
    let hi = (screen - Vec2::splat(KEEP)).max(Vec2::ZERO);
    pos2(p.x.clamp((KEEP - start.width()).min(0.0), hi.x), p.y.clamp((KEEP - start.height()).min(0.0), hi.y)).round()
}

/// Onde a barra fica: acima da moldura; sem espaço, embaixo; sem nenhum dos dois, dentro dela.
pub fn bar_at(f: Rect, bar: Vec2, screen: Vec2, gap: f32) -> Pos2 {
    let x = f.left().min(screen.x - bar.x - gap).max(gap);
    let y = if f.top() - gap - bar.y >= gap {
        f.top() - gap - bar.y
    } else if f.bottom() + gap + bar.y <= screen.y - gap {
        f.bottom() + gap
    } else {
        f.top().max(0.0) + gap
    };
    pos2(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = vec2(1920.0, 1080.0);

    fn all() -> Vec<Config> {
        let mut v = Vec::new();
        for style in [Style::Rail, Style::List] {
            for layout in [Pieces::Full, Pieces::TimelineOnly] {
                for on in [false, true] {
                    v.push(Config { style, layout, guide: on, timers: on, ..Config::default() });
                }
            }
        }
        v
    }

    /// Cada lado puxado: a moldura segue o mouse e o lado oposto não sai do lugar.
    #[test]
    fn a_moldura_segue_o_mouse_em_todos_os_lados() {
        for c in all() {
            let start = frame(&c, Some(Place { x: 0.3, y: 0.3, scale: 1.3 }), 1.3, SCREEN, 1.0);
            for edges in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                // 40 px para fora no lado puxado.
                let d = vec2(edges.0 as f32, edges.1 as f32) * 40.0;
                let (at, scale, secs) = resize(&c, 1.3, start, edges, d, 1.0);
                let r = frame(&Config { timeline_secs: secs, ..c }, Some(place(at, scale, SCREEN)), 1.3, SCREEN, 1.0);
                let grow = r.size() - start.size();
                let want = vec2((edges.0 as f32).abs(), (edges.1 as f32).abs()) * 40.0;
                assert!((grow - want).length() < 6.0, "{:?} {:?} {edges:?}: cresceu {grow:?}, era {want:?}", c.style, c.layout);
                let fixed_x = if edges.0 < 0 { r.right() - start.right() } else { r.left() - start.left() };
                let fixed_y = if edges.1 < 0 { r.bottom() - start.bottom() } else { r.top() - start.top() };
                assert!(fixed_x.abs() <= 1.0 && fixed_y.abs() <= 1.0, "{edges:?}: o lado parado andou {fixed_x} {fixed_y}");
            }
        }
    }

    #[test]
    fn encolher_para_no_minimo_e_nao_empurra() {
        for c in all() {
            let start = frame(&c, Some(Place { x: 0.3, y: 0.3, scale: 1.3 }), 1.3, SCREEN, 1.0);
            let (at, scale, secs) = resize(&c, 1.3, start, (-1, -1), vec2(3_000.0, 3_000.0), 1.0);
            let r = frame(&Config { timeline_secs: secs, ..c }, Some(place(at, scale, SCREEN)), 1.3, SCREEN, 1.0);
            assert!((r.max - start.max).length() < 2.0);
            assert!(r.width() > 50.0 && r.height() > 40.0);
        }
    }

    #[test]
    fn mover_nao_perde_a_moldura() {
        let f = Rect::from_min_size(pos2(100.0, 100.0), vec2(400.0, 300.0));
        assert_eq!(moved(f, vec2(33.0, -20.0), SCREEN), pos2(133.0, 80.0));
        for d in [vec2(-9e3, -9e3), vec2(9e3, 9e3)] {
            let r = Rect::from_min_size(moved(f, d, SCREEN), f.size());
            assert!(r.intersect(Rect::from_min_size(Pos2::ZERO, SCREEN)).width() >= KEEP - 1.0);
        }
    }
}
