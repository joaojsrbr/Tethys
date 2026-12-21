//! # tethys-input
//!
//! Overlay de botões do TETHYS: mostra por cima do jogo os comandos que você aperta, no teclado
//! e mouse ou no controle (XInput), numa linha do tempo com o ícone da habilidade de quem está em
//! campo (o time vem da aba Overlay no jogo, do app). Dois estilos: Trilho e Lista.
//!
//! - Roda à parte e como administrador: o jogo roda elevado, e o Windows não entrega o estado do
//!   teclado de uma janela elevada a um processo comum. O TETHYS continua sem privilégio.
//! - Lê só os comandos do esquema padrão do jogo ([`input::KEYS`], [`input::MOUSE`],
//!   [`input::PAD`]) e só enquanto a janela do jogo está na frente (mais Ctrl+Shift+O, o atalho
//!   do modo Ajustar). Digitação em outro programa não é lida nem guardada.
//! - Nada é gravado: o que aparece some sozinho.
//! - O que aparece, o tamanho e o lugar vêm de `overlay/` ([`tethys_sync::overlay`]), relidos
//!   quando mudam. No modo Ajustar o overlay pega o mouse: arrastar move, a borda muda a duração
//!   e o canto (ou a roda) o tamanho.
//! - Fecha quando o TETHYS pede (`overlay/.parar`), quando o TETHYS fecha ou pelo X da barra.
//!
//! `tethys-input --data <pasta do app> [--parent <pid>]`

// Sem console, nem no build de desenvolvimento (a janela preta aparecia junto com o overlay).
#![windows_subsystem = "windows"]

mod bar;
mod draw;
mod input;
mod team;
mod timeline;
mod win;

use draw::{alpha, ease_out, Shown, MUTED, STAR};
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};
use input::{now_ms, Device, Live, TRAIL_LIFE};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tethys_sync::overlay::{self, Config, Layout as Pieces, Place, Style};

/// Título da janela (o overlay acha a própria janela por ele).
const TITLE: &str = "TETHYS — botões";
/// Sem comando por isso (ms), o overlay recua para quase transparente.
const IDLE_MS: i64 = 5_000;
/// Margem em volta de tudo e espaço entre as partes.
const MARGIN: f32 = 6.0;
const GAP: f32 = 10.0;
/// Tamanho de quem abre pela primeira vez (sem `lugar.json`).
const DEFAULT_SCALE: f32 = 1.3;
/// Cor das teclas acesas sem time escolhido.
const NEUTRAL: Color32 = STAR;
/// A dica do atalho fica isso (ms) depois do Pronto e da primeira vez no jogo.
const HINT_MS: i64 = 4_000;

/// Onde cada parte fica, em pontos (antes da escala), a partir da margem.
struct Layout {
    shown: Shown,
    diagram: Option<Vec2>,
    timeline: Rect,
    caption: Option<f32>,
    size: Vec2,
}

fn layout(c: &Config) -> Layout {
    let shown = match c.device {
        overlay::Device::Keyboard => Shown::Keys,
        overlay::Device::Gamepad => Shown::Pad,
        overlay::Device::Auto => Shown::Both,
    };
    // No alto, a barra do modo Ajustar ou, fora dele, a faixa da alça discreta e da dica.
    let top_h = if c.adjust { bar::BAR_H } else { bar::CHROME_H };
    let y0 = top_h + GAP;
    let full = c.layout == Pieces::Full;
    let dw = draw::diagram_w(shown, c.mouse);
    let diagram = full.then_some(vec2(0.0, y0));
    let (timeline, caption, w, h) = match c.style {
        // Trilho: embaixo das teclas, a legenda encostada no "agora".
        Style::Rail => {
            let top = if full { y0 + draw::KB_H + GAP } else { y0 };
            let r = Rect::from_min_size(pos2(0.0, top), timeline::rail_size(c.timeline_secs));
            let cap = c.words.then_some(r.bottom() + 2.0);
            let h = cap.map_or(r.bottom(), |y| y + timeline::CAPTION_H);
            (r, cap, r.width().max(if full { dw } else { 0.0 }), h)
        }
        // Lista: ao lado das teclas (ela já diz o nome de cada ação; não leva legenda).
        Style::List => {
            let left = if full { dw + 2.0 * GAP } else { 0.0 };
            let r = Rect::from_min_size(pos2(left, y0), timeline::list_size(c.timeline_secs));
            (r, None, r.right(), r.bottom().max(if full { y0 + draw::KB_H } else { 0.0 }))
        }
    };
    let w = w.max(if c.adjust { bar::BAR_W } else { 0.0 });
    Layout { shown, diagram, timeline, caption, size: vec2(w, h) + Vec2::splat(2.0 * MARGIN) }
}

/// Redimensionar por uma borda ou canto, como uma janela comum. Tudo em pixels da tela (a escala
/// muda durante o gesto, os pontos não servem de régua).
#[derive(Clone, Copy)]
struct Drag {
    /// Lados puxados: x (-1 esquerda, 1 direita, 0 nenhum) e y (-1 cima, 1 baixo).
    edges: (i8, i8),
    /// A janela no começo do gesto.
    start: Rect,
    /// O ponteiro no começo do gesto.
    from: Pos2,
}

/// Pixels por ponto da tela, sem a escala do overlay.
fn native_ppp(ctx: &egui::Context) -> f32 {
    ctx.pixels_per_point() / ctx.zoom_factor()
}

/// Escala e duração que fazem o overlay ocupar `size_px`, mexendo só no que o lado puxado
/// controla. Trilho: largura = duração, altura = tamanho. Lista: largura = tamanho, altura =
/// duração.
fn solve(c: &Config, scale: f32, size_px: Vec2, native: f32, edges: (i8, i8)) -> (f32, f32) {
    let pts = size_px / native;
    let (mut scale, mut secs) = (scale, c.timeline_secs);
    let (size_axis, secs_axis) = match c.style {
        Style::Rail => (edges.1 != 0, edges.0 != 0),
        Style::List => (edges.0 != 0, edges.1 != 0),
    };
    if size_axis {
        let base = layout(c).size;
        let s = match c.style {
            Style::Rail => pts.y / base.y,
            Style::List => pts.x / base.x,
        };
        scale = ((s * 20.0).round() / 20.0).clamp(*Place::SCALE.start(), *Place::SCALE.end());
    }
    if secs_axis {
        let at = pts / scale;
        let s = match c.style {
            Style::Rail => (at.x - 2.0 * MARGIN - timeline::rail_size(0.0).x) / timeline::PX_PER_S,
            Style::List => {
                let top = layout(c).timeline.top();
                (at.y - 2.0 * MARGIN - top) / timeline::ROW_H / 1.2
            }
        };
        secs = ((s * 2.0).round() / 2.0).clamp(*Config::SECS.start(), *Config::SECS.end());
    }
    (scale, secs)
}

struct App {
    live: Arc<Mutex<Live>>,
    data: PathBuf,
    config: Config,
    team: team::Team,
    place: Option<Place>,
    /// Quadros que ainda tentam acertar a janela (ela some se o estilo "layered" volta sem
    /// atributos, o que acontece a cada troca de "o clique atravessa").
    fix_frames: u8,
    passthrough: Option<bool>,
    sent_size: Option<Vec2>,
    sent_pos: Option<Pos2>,
    /// Arrastando a janela (o sistema move; ao soltar, o lugar é salvo).
    moving: bool,
    drag: Option<Drag>,
    /// Quando o jogo apareceu na frente pela primeira vez (para a dica do atalho).
    game_seen: Option<i64>,
    /// Troca teclado ↔ controle (0 = teclado, 1 = controle), animada.
    dev_k: f32,
}

impl App {
    /// Posição atual como fração do monitor (o que vai para `lugar.json`).
    fn place_now(&self, ctx: &egui::Context, scale: f32) -> Option<Place> {
        let (outer, m) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        let (r, m) = (outer?, m?);
        Some(Place { x: (r.min.x / m.x).clamp(0.0, 0.98), y: (r.min.y / m.y).clamp(0.0, 0.98), scale: scale.clamp(*Place::SCALE.start(), *Place::SCALE.end()) })
    }

    fn save_place(&mut self, ctx: &egui::Context, scale: f32) {
        if let Some(p) = self.place_now(ctx, scale) {
            let _ = overlay::save_place(&self.data, &p);
            self.place = Some(p);
        }
    }

    fn save_config(&self) {
        let _ = overlay::save_config(&self.data, &self.config);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let live = self.live.clone();
        let mut l = live.lock().unwrap();
        if l.stop {
            overlay::clear(&self.data);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Puxando uma alça, o que está em memória manda (o arquivo é o do começo do gesto).
        if l.reload && self.drag.is_none() {
            l.reload = false;
            self.config = overlay::load_config(&self.data);
            self.place = overlay::load_place(&self.data);
            self.team = team::load(&ctx, &self.data);
        }
        let now = now_ms();
        if std::mem::take(&mut l.toggle_adjust) {
            self.config.adjust = !self.config.adjust;
            if !self.config.adjust {
                self.config.hint_until = now + HINT_MS;
            }
            self.save_config();
        }
        if l.game && self.game_seen.is_none() {
            self.game_seen = Some(now);
        }
        let c = self.config;
        let scale = self.place.map_or(DEFAULT_SCALE, |p| p.scale);
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
            // A escala vale do próximo quadro em diante: só então tamanho e lugar (em pontos)
            // viram os pixels certos.
            self.sent_size = None;
            self.sent_pos = None;
            ctx.request_repaint();
            return;
        }
        // Ajustar: o overlay pega o mouse. Fora disso, o clique atravessa para o jogo.
        if self.passthrough != Some(!c.adjust) {
            self.passthrough = Some(!c.adjust);
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!c.adjust));
            self.fix_frames = 6;
        }
        if self.fix_frames > 0 && win::fix_overlay_window(TITLE) {
            self.fix_frames -= 1;
        }
        let lay = layout(&c);
        if self.sent_size != Some(lay.size) {
            self.sent_size = Some(lay.size);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(lay.size));
            // O recorte da janela (sem a fileira clara do alto) acompanha o tamanho novo.
            self.fix_frames = self.fix_frames.max(6);
        }
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            // Padrão: canto inferior esquerdo (o HUD de habilidades fica à direita, a vida no meio).
            let target = match self.place {
                Some(p) => pos2(p.x * m.x, p.y * m.y),
                None => pos2(m.x * 0.025, m.y * 0.8 - lay.size.y),
            }
            .round();
            if self.moving && !pointer_down {
                // Soltou depois de arrastar: o lugar novo fica salvo.
                self.moving = false;
                self.save_place(&ctx, scale);
                self.sent_pos = self.place.map(|p| pos2(p.x * m.x, p.y * m.y).round());
            } else if self.sent_pos != Some(target) && (!pointer_down || self.drag.is_some()) && !self.moving {
                self.sent_pos = Some(target);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target));
            }
        }
        let full = ui.max_rect();
        if c.adjust {
            let r = ui.interact(full, egui::Id::unique("arrastar"), egui::Sense::drag());
            if r.drag_started() {
                self.moving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if r.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            let wheel: f32 = ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
            if wheel != 0.0 {
                self.save_place(&ctx, ((scale + 0.1 * wheel.signum()) * 10.0).round() / 10.0);
            }
        }

        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let device = match lay.shown {
            Shown::Keys => Device::Keys,
            Shown::Pad => Device::Pad,
            Shown::Both => l.device,
        };
        let target = if device == Device::Pad { 1.0 } else { 0.0 };
        self.dev_k += (target - self.dev_k).signum() * (dt / 0.24).min((target - self.dev_k).abs());
        // Fora do jogo, nada; parado, recua para quase transparente. Ajustando, sempre à vista.
        let busy = l.busy();
        let idle = if busy { 0 } else { now - l.last_input };
        let presence = if c.adjust {
            1.0
        } else if !l.game {
            0.0
        } else {
            1.0 - 0.65 * ((idle - IDLE_MS) as f32 / 600.0).clamp(0.0, 1.0)
        } * c.opacity;
        let accent = self.team.slot(l.active).map_or(NEUTRAL, |s| s.color);
        let p = ui.painter();
        let o = full.min + Vec2::splat(MARGIN);
        let inner_w = lay.size.x - 2.0 * MARGIN;
        if let Some(at) = lay.diagram {
            let kb = ease_out(1.0 - self.dev_k);
            let gp = ease_out(self.dev_k);
            if kb > 0.01 {
                draw::keyboard(p, o + at + vec2(-10.0 * (1.0 - kb), 0.0), &l, c.mouse, accent, now, presence * kb);
            }
            if gp > 0.01 {
                draw::gamepad(p, o + at + vec2(10.0 * (1.0 - gp), 0.0), &l, accent, now, presence * gp);
            }
        }
        let span = (c.timeline_secs * 1_000.0) as i64;
        let tl = lay.timeline.translate(o.to_vec2());
        // No automático, a linha do tempo mostra tudo (teclado e controle); só o desenho troca.
        let only = (lay.shown != Shown::Both).then_some(device);
        let timeline_live = match c.style {
            Style::Rail => timeline::rail(p, tl, &l, &self.team, only, span, c.adjust, now, presence),
            Style::List => timeline::list(p, tl, &l, &self.team, only, span, c.adjust, now, presence),
        };
        if let Some(y) = lay.caption {
            timeline::caption(p, pos2(tl.right() - 40.0, o.y + y), &l, &self.team, now, presence);
        }
        // Dica do atalho: depois do Pronto e na primeira vez que o jogo aparece.
        let fade = |until: i64| ((until - now) as f32 / 400.0).clamp(0.0, 1.0);
        let hint = if c.adjust { 0.0 } else { fade(c.hint_until).max(self.game_seen.map_or(0.0, |s| fade(s + HINT_MS))) };
        if !c.adjust {
            bar::chrome(p, o, hint, presence);
        }
        if c.adjust {
            // Contorno tracejado: a área inteira que o overlay ocupa (e que dá para arrastar).
            let f = full.shrink(1.0);
            let pts = [f.left_top(), f.right_top(), f.right_bottom(), f.left_bottom(), f.left_top()];
            p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, alpha(MUTED, 0.6)), 5.0, 4.0));
            for a in bar::show(ui, o, inner_w, &c) {
                match a {
                    bar::Action::Style(s) => self.config.style = s,
                    bar::Action::Layout(x) => self.config.layout = x,
                    bar::Action::Reset => {
                        overlay::reset_place(&self.data);
                        self.place = None;
                        self.sent_pos = None;
                    }
                    bar::Action::Done => {
                        // Guarda o lugar mesmo sem ter arrastado: da próxima vez abre direto no jogo.
                        self.save_place(&ctx, scale);
                        self.config.adjust = false;
                        self.config.hint_until = now + HINT_MS;
                    }
                    bar::Action::Close => l.stop = true,
                }
                self.save_config();
                ctx.request_repaint();
            }
            self.handles(ui, scale, pointer_down);
        }
        #[cfg(debug_assertions)]
        if std::env::var_os("TETHYS_INPUT_DEBUG").is_some() {
            eprintln!("[overlay] rect {:?} game {} presence {presence:.2} marks {} switches {} team {}", full, l.game, l.marks.len(), l.switches.len(), self.team.slots.len());
        }
        let animating = busy
            || timeline_live
            || hint > 0.0
            || l.trail.iter().any(|t| now - t.last < TRAIL_LIFE)
            || l.keys.iter().chain(&l.mouse).chain(&l.pad).any(|b| (now - b.hit) < draw::PULSE_MS as i64 + 200)
            || (self.dev_k - target).abs() > 0.001
            || self.fix_frames > 0
            || self.drag.is_some()
            || (l.game && idle > IDLE_MS && idle < IDLE_MS + 700);
        drop(l);
        // Parado não gasta CPU: só acorda com a leitura (ou de segundo em segundo, para fechar).
        ctx.request_repaint_after(if animating { Duration::from_millis(16) } else { Duration::from_secs(1) });
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

impl App {
    /// Modo Ajustar: as quatro bordas e os quatro cantos redimensionam, como numa janela comum
    /// (esquerda e cima puxam a janela junto). O balão mostra tamanho e duração.
    fn handles(&mut self, ui: &egui::Ui, scale: f32, pointer_down: bool) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let ppp = ctx.pixels_per_point();
        let native = native_ppp(&ctx);
        let (inner, monitor) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().monitor_size));
        let origin = inner.map_or(Pos2::ZERO, |r| r.min);
        // Ponteiro na tela, em pixels (a janela mexe embaixo dele durante o gesto).
        let pointer = ctx.input(|i| i.pointer.latest_pos()).map(|q| ((origin.to_vec2() + q.to_vec2()) * ppp).to_pos2());
        const EDGE: f32 = 7.0;
        const CORNER: f32 = 16.0;
        let zones: [((i8, i8), Rect); 8] = [
            ((-1, -1), Rect::from_min_size(full.left_top(), Vec2::splat(CORNER))),
            ((1, -1), Rect::from_min_size(full.right_top() - vec2(CORNER, 0.0), Vec2::splat(CORNER))),
            ((-1, 1), Rect::from_min_size(full.left_bottom() - vec2(0.0, CORNER), Vec2::splat(CORNER))),
            ((1, 1), Rect::from_min_size(full.right_bottom() - Vec2::splat(CORNER), Vec2::splat(CORNER))),
            ((-1, 0), Rect::from_x_y_ranges(full.left()..=full.left() + EDGE, full.top() + CORNER..=full.bottom() - CORNER)),
            ((1, 0), Rect::from_x_y_ranges(full.right() - EDGE..=full.right(), full.top() + CORNER..=full.bottom() - CORNER)),
            ((0, -1), Rect::from_x_y_ranges(full.left() + CORNER..=full.right() - CORNER, full.top()..=full.top() + EDGE)),
            ((0, 1), Rect::from_x_y_ranges(full.left() + CORNER..=full.right() - CORNER, full.bottom() - EDGE..=full.bottom())),
        ];
        let p = ui.painter();
        let mut hovered = None;
        for (edges, r) in zones {
            let resp = ui.interact(r, egui::Id::unique(("borda", edges.0, edges.1)), egui::Sense::drag());
            if resp.hovered() {
                hovered = Some(edges);
            }
            if resp.drag_started() {
                if let Some(from) = pointer {
                    self.drag = Some(Drag { edges, start: Rect::from_min_size((origin.to_vec2() * ppp).to_pos2(), full.size() * ppp), from });
                }
            }
        }
        let active = self.drag.map(|d| d.edges).or(hovered);
        if let Some(e) = active {
            ctx.set_cursor_icon(match e {
                (0, _) => egui::CursorIcon::ResizeVertical,
                (_, 0) => egui::CursorIcon::ResizeHorizontal,
                (a, b) if a == b => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
        // Os cantos com colchetes e o meio de cada borda com um traço: dá para ver onde pegar.
        let f = full.shrink(1.5);
        let lit = |e: (i8, i8)| ctx.animate_bool_with_time(egui::Id::unique(("borda_luz", e.0, e.1)), active == Some(e), 0.1);
        for (e, c) in [((-1i8, -1i8), f.left_top()), ((1, -1), f.right_top()), ((-1, 1), f.left_bottom()), ((1, 1), f.right_bottom())] {
            let k = lit(e);
            let s = Stroke::new(2.0 + k, draw::mix(alpha(STAR, 0.55), STAR, k));
            let len = 12.0 + 4.0 * k;
            p.line_segment([c, c + vec2(-(e.0 as f32) * len, 0.0)], s);
            p.line_segment([c, c + vec2(0.0, -(e.1 as f32) * len)], s);
        }
        for (e, c, horizontal) in [((-1i8, 0i8), f.left_center(), false), ((1, 0), f.right_center(), false), ((0, -1), f.center_top(), true), ((0, 1), f.center_bottom(), true)] {
            let k = lit(e);
            let s = Stroke::new(3.0 + k, draw::mix(alpha(STAR, 0.4), STAR, k));
            let half = if horizontal { vec2(10.0 + 4.0 * k, 0.0) } else { vec2(0.0, 10.0 + 4.0 * k) };
            p.line_segment([c - half, c + half], s);
        }
        let (Some(d), Some(q)) = (self.drag, pointer) else { return };
        let delta = q - d.from;
        let mut r = d.start;
        match d.edges.0 {
            -1 => r.min.x += delta.x,
            1 => r.max.x += delta.x,
            _ => {}
        }
        match d.edges.1 {
            -1 => r.min.y += delta.y,
            1 => r.max.y += delta.y,
            _ => {}
        }
        let (new_scale, secs) = solve(&self.config, scale, r.size(), native, d.edges);
        self.config.timeline_secs = secs;
        // Tamanho que de fato sai (passos de 5% e 0,5 s) e o lado oposto ao puxado fica parado.
        let size = layout(&self.config).size * new_scale * native;
        let x = if d.edges.0 == -1 { d.start.max.x - size.x } else { d.start.min.x };
        let y = if d.edges.1 == -1 { d.start.max.y - size.y } else { d.start.min.y };
        if let Some(m) = monitor {
            let m = m * ppp;
            self.place = Some(Place { x: (x / m.x).clamp(0.0, 0.98), y: (y / m.y).clamp(0.0, 0.98), scale: new_scale });
        }
        let text = format!("{}% · {} s", (new_scale * 100.0).round(), format!("{:.1}", secs).replace(".0", "").replace('.', ","));
        bar::bubble(p, full.center() + vec2(0.0, 18.0), &text);
        if !pointer_down {
            // Soltou: o que mudou fica salvo.
            self.save_config();
            if let Some(pl) = self.place {
                let _ = overlay::save_place(&self.data, &pl);
            }
            self.drag = None;
        }
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // Aberto à mão, sem ser administrador: pede e reabre elevado (sem isso, com o jogo na
    // frente, o Windows não entrega as teclas). A demonstração de desenvolvimento não precisa.
    let demo = cfg!(debug_assertions) && args.iter().any(|a| a == "--demo");
    if !demo && !win::is_admin() && win::elevate(&args[1..]) {
        return Ok(());
    }
    let data =arg(&args, "--data").map(PathBuf::from).unwrap_or_else(tethys_sync::default_data_dir);
    let parent = arg(&args, "--parent").and_then(|p| p.parse().ok());
    // Já tem um aberto: não abre outro.
    if overlay::alive(&data, now_ms()).is_some_and(|a| a.pid != std::process::id()) {
        return Ok(());
    }
    let _ = overlay::take_stop(&data);
    // Só no build de desenvolvimento: monta um time direto do banco do app, para conferir os
    // ícones sem abrir o app (`--demo-time 1205,1107,1503`).
    #[cfg(debug_assertions)]
    if let Some(ids) = arg(&args, "--demo-time") {
        let ids: Vec<u32> = ids.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if let Err(e) = overlay::team_from_db(&tethys_sync::default_data_dir(), &data, &ids) {
            eprintln!("[overlay] time: {e:#}");
        }
    }
    let mut config = overlay::load_config(&data);
    // Primeira vez (sem lugar salvo): abre no modo Ajustar, com a barra à vista.
    if overlay::load_place(&data).is_none() && !config.adjust {
        config.adjust = true;
        let _ = overlay::save_config(&data, &config);
    }
    let scale = overlay::load_place(&data).map_or(DEFAULT_SCALE, |p| p.scale);
    // A janela já nasce no tamanho final (com a escala): sem redimensionar logo depois de criada.
    let size = layout(&config).size * scale;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size(size)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(!config.adjust)
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "tethys-input",
        options,
        Box::new(move |cc| {
            draw::fonts(&cc.egui_ctx);
            // Nada de fundo de painel: só o que o overlay desenha aparece sobre o jogo.
            cc.egui_ctx.all_styles_mut(|s| {
                s.visuals.panel_fill = Color32::TRANSPARENT;
                s.visuals.window_fill = Color32::TRANSPARENT;
            });
            let live = Arc::new(Mutex::new(Live::default()));
            let (l, ctx, d) = (live.clone(), cc.egui_ctx.clone(), data.clone());
            std::thread::spawn(move || input::read(d, parent, l, ctx, demo));
            Ok(Box::new(App {
                live,
                data,
                config,
                team: team::Team::default(),
                place: None,
                fix_frames: 6,
                passthrough: Some(!config.adjust),
                sent_size: None,
                sent_pos: None,
                moving: false,
                drag: None,
                game_seen: None,
                dev_k: 0.0,
            }))
        }),
    )
}
