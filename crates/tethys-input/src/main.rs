//! # tethys-input
//!
//! Overlay de botões do TETHYS: mostra por cima do jogo os comandos que você aperta, no teclado
//! e mouse ou no controle (XInput), numa linha do tempo com o ícone da habilidade de quem está em
//! campo (o time vem da aba Overlay no jogo, do app). Dois estilos: Trilho e Lista.
//!
//! - Roda à parte e como administrador: o jogo roda elevado, e o Windows não entrega o estado do
//!   teclado de uma janela elevada a um processo comum. O TETHYS continua sem privilégio.
//! - Lê só os comandos do esquema padrão do jogo ([`input::KEYS`], [`input::MOUSE`],
//!   [`input::PAD`]) e só com a janela do jogo na frente, ou com o próprio overlay na frente no
//!   modo Ajustar (para testar sem o jogo). Fora disso, só o atalho Ctrl+Shift+O. Digitação em
//!   outro programa não é lida nem guardada.
//! - Nada é gravado: o que aparece some sozinho.
//! - O que aparece, o tamanho e o lugar vêm de `overlay/` ([`tethys_sync::overlay`]), relidos
//!   quando mudam.
//! - No jogo, a janela tem o tamanho do overlay e o clique atravessa. No modo Ajustar ela cobre a
//!   tela inteira e o overlay é uma moldura dentro dela ([`geom`]): mover e redimensionar não
//!   mexem na janela, então nada pisca nem se perde no meio do gesto.
//! - Fecha quando o TETHYS pede (`overlay/.parar`), quando o TETHYS fecha ou pelo X da barra.
//!
//! `tethys-input --data <pasta do app> [--parent <pid>]`

// Sem console, nem no build de desenvolvimento (a janela preta aparecia junto com o overlay).
#![windows_subsystem = "windows"]

mod bar;
mod draw;
#[cfg(debug_assertions)]
mod gesture_demo;
mod geom;
mod input;
mod team;
mod timeline;
mod win;

use draw::{alpha, ease_out, Shown, BASE, STAR};
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke, Vec2};
use input::{now_ms, Device, Live, TRAIL_LIFE};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tethys_sync::overlay::{self, Config, Place, Style};

/// Título da janela (o overlay acha a própria janela por ele).
const TITLE: &str = "TETHYS — botões";
/// Sem comando por isso (ms), o overlay recua para quase transparente.
const IDLE_MS: i64 = 5_000;
/// Tamanho de quem abre pela primeira vez (sem `lugar.json`).
const DEFAULT_SCALE: f32 = 1.3;
/// Cor das teclas acesas sem time escolhido.
const NEUTRAL: Color32 = STAR;
/// A dica do atalho fica isso (ms) depois do Pronto e da primeira vez no jogo.
const HINT_MS: i64 = 4_000;

/// Os oito lados e cantos que redimensionam: x (-1 esquerda, 1 direita) e y (-1 cima, 1 baixo).
/// Os cantos vêm depois: onde os dois se cruzam, o canto ganha.
const SIDES: [(i8, i8); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];

/// Mover ou redimensionar em andamento. Tudo em pixels da tela.
#[derive(Clone, Copy)]
struct Gesture {
    /// Lados puxados; (0, 0) = mover.
    edges: (i8, i8),
    /// A moldura no começo do gesto.
    start: Rect,
    scale: f32,
    /// O mouse no começo do gesto.
    from: Pos2,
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
    /// Onde a janela está (px): a moldura, ou a tela inteira no modo Ajustar.
    window: [i32; 4],
    gesture: Option<Gesture>,
    /// Quando o jogo apareceu na frente pela primeira vez (para a dica do atalho).
    game_seen: Option<i64>,
    /// Troca teclado ↔ controle (0 = teclado, 1 = controle), animada.
    dev_k: f32,
    #[cfg(debug_assertions)]
    script: Option<gesture_demo::Script>,
}

impl App {
    fn save_config(&self) {
        let _ = overlay::save_config(&self.data, &self.config);
    }

    fn save_place(&self) {
        if let Some(p) = &self.place {
            let _ = overlay::save_place(&self.data, p);
        }
    }

    /// Sai do modo Ajustar: guarda o lugar e devolve o teclado para o jogo (com o foco preso no
    /// overlay, o jogo não recebia as teclas e a leitura ficava parada até um clique).
    fn leave_adjust(&mut self, frame: Rect, scale: f32, screen: Vec2, behind: isize) {
        self.gesture = None;
        self.place = Some(geom::place(frame.min, scale, screen));
        self.save_place();
        self.config.adjust = false;
        self.config.hint_until = now_ms() + HINT_MS;
        self.save_config();
        win::focus(behind);
    }

    /// O mouse na tela (px).
    fn cursor(&self) -> Option<Pos2> {
        #[cfg(debug_assertions)]
        if let Some(s) = &self.script {
            return Some(s.cursor);
        }
        win::cursor().map(|c| pos2(c[0] as f32, c[1] as f32))
    }
}

impl eframe::App for App {
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(s) = &mut self.script {
            s.feed(raw, ctx.pixels_per_point());
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let live = self.live.clone();
        let mut l = live.lock().unwrap();
        if l.stop {
            overlay::clear(&self.data);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (screen_px, unit) = win::screen();
        let screen = vec2(screen_px[0] as f32, screen_px[1] as f32);
        // No meio de um gesto, o que está em memória manda (o arquivo é o do começo dele).
        if l.reload && self.gesture.is_none() {
            l.reload = false;
            self.config = overlay::load_config(&self.data);
            self.place = overlay::load_place(&self.data);
            self.team = team::load(&ctx, &self.data);
        }
        let now = now_ms();
        let toggled = std::mem::take(&mut l.toggle_adjust);
        let escape = self.config.adjust && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if toggled || escape {
            if self.config.adjust {
                let scale = self.place.map_or(DEFAULT_SCALE, |p| p.scale);
                let f = geom::frame(&self.config, self.place, DEFAULT_SCALE, screen, unit);
                self.leave_adjust(f, scale, screen, l.behind);
            } else {
                self.config.adjust = true;
                self.save_config();
            }
        }
        if l.game && self.game_seen.is_none() {
            self.game_seen = Some(now);
        }
        l.adjust = self.config.adjust;

        // Gesto em andamento: primeiro a moldura vai para onde o mouse está, depois se desenha.
        let ppp = ctx.pixels_per_point();
        let down = ctx.input(|i| i.pointer.primary_down());
        if let (Some(g), Some(at)) = (self.gesture, self.cursor()) {
            let d = at - g.from;
            if g.edges == (0, 0) {
                self.place = Some(geom::place(geom::moved(g.start, d, screen), g.scale, screen));
            } else {
                // Sempre a partir do começo do gesto (as contas não acumulam arredondamento).
                let (min, scale, secs) = geom::resize(&self.config, g.scale, g.start, g.edges, d, unit);
                self.config.timeline_secs = secs;
                self.place = Some(geom::place(min, scale, screen));
            }
            if !down {
                self.gesture = None;
                self.save_config();
                self.save_place();
            }
        }

        let c = self.config;
        let scale = self.place.map_or(DEFAULT_SCALE, |p| p.scale);
        let lay = geom::layout(&c);
        let f = geom::frame(&c, self.place, DEFAULT_SCALE, screen, unit);
        #[cfg(debug_assertions)]
        if let Some(s) = &mut self.script {
            s.tick(f, scale, c.timeline_secs, &self.data);
        }
        // A escala vale do próximo quadro em diante; num gesto a diferença é de 1%.
        let zoom = scale * unit / ctx.native_pixels_per_point().unwrap_or(1.0);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
            ctx.request_repaint();
        }
        // Ajustar: o overlay pega o mouse e o teclado. Fora disso, o clique atravessa para o jogo.
        if self.passthrough != Some(!c.adjust) {
            self.passthrough = Some(!c.adjust);
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!c.adjust));
            if c.adjust {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            self.fix_frames = 6;
        }
        // Tela inteira menos uma fileira: janela do tamanho exato da tela vira "tela cheia" para
        // o Windows, e o fundo transparente fica preto em algumas placas de vídeo.
        let window = if c.adjust { [0, 0, screen_px[0], screen_px[1] - 1] } else { [f.left() as i32, f.top() as i32, f.width() as i32, f.height() as i32] };
        let resized = window != self.window;
        if (resized || self.fix_frames > 0) && win::fix_overlay_window(TITLE, window) {
            self.window = window;
            self.fix_frames = self.fix_frames.saturating_sub(1);
        }
        if resized {
            // A tela deste quadro ainda é a do tamanho antigo: desenha no próximo.
            ctx.request_repaint();
            return;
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
        let full = ui.max_rect();
        let p = ui.painter();
        // A moldura dentro da janela, em pontos.
        let fr = Rect::from_min_size(if c.adjust { (f.min.to_vec2() / ppp).to_pos2() } else { full.min }, f.size() / ppp);
        if c.adjust {
            // O resto da tela escurece: dá para ver que é o modo Ajustar e onde o overlay fica.
            let dim = alpha(BASE, 0.45);
            for r in [
                Rect::from_min_max(full.min, pos2(full.right(), fr.top())),
                Rect::from_min_max(pos2(full.left(), fr.bottom()), full.max),
                Rect::from_min_max(pos2(full.left(), fr.top()), fr.left_bottom()),
                Rect::from_min_max(fr.right_top(), pos2(full.right(), fr.bottom())),
            ] {
                if r.is_positive() {
                    p.rect_filled(r, 0.0, dim);
                }
            }
        }
        let o = fr.min + Vec2::splat(geom::MARGIN);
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
        let span = (lay.secs * 1_000.0) as i64;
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
        l.mouse_busy = false;
        if c.adjust {
            // Tudo do modo Ajustar tem tamanho fixo na tela, qualquer que seja a escala.
            let k = unit / ppp;
            let over = self.handles(ui, f, fr, scale, k);
            let at = geom::bar_at(f, vec2(bar::BAR_W, bar::BAR_H) * unit, screen, 16.0 * unit);
            let at = (at.to_vec2() / ppp).to_pos2();
            let bar_rect = Rect::from_min_size(at, vec2(bar::BAR_W, bar::BAR_H) * k);
            l.mouse_busy = over || ctx.input(|i| i.pointer.latest_pos()).is_some_and(|q| bar_rect.contains(q));
            for a in bar::show(ui, at, k, &c) {
                match a {
                    bar::Action::Style(s) => self.config.style = s,
                    bar::Action::Layout(x) => self.config.layout = x,
                    bar::Action::Reset => {
                        overlay::reset_place(&self.data);
                        self.place = None;
                        self.config.timeline_secs = Config::default().timeline_secs;
                    }
                    bar::Action::Done => self.leave_adjust(f, scale, screen, l.behind),
                    bar::Action::Close => {
                        // Da próxima vez abre pronto para o jogo, não no modo Ajustar.
                        self.leave_adjust(f, scale, screen, l.behind);
                        l.stop = true;
                    }
                }
                self.save_config();
                ctx.request_repaint();
            }
        } else {
            bar::chrome(p, o, hint, presence);
        }
        let animating = busy
            || timeline_live
            || hint > 0.0
            || l.trail.iter().any(|t| now - t.last < TRAIL_LIFE)
            || l.keys.iter().chain(&l.mouse).chain(&l.pad).any(|b| (now - b.hit) < draw::PULSE_MS as i64 + 200)
            || (self.dev_k - target).abs() > 0.001
            || self.fix_frames > 0
            || self.gesture.is_some()
            || (l.game && idle > IDLE_MS && idle < IDLE_MS + 700);
        #[cfg(debug_assertions)]
        let animating = animating || self.script.is_some();
        drop(l);
        // Parado não gasta CPU: só acorda com a leitura (ou de segundo em segundo, para fechar).
        ctx.request_repaint_after(if animating { Duration::from_millis(16) } else { Duration::from_secs(1) });
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

impl App {
    /// A moldura no modo Ajustar: arrastar dentro move; os quatro lados e os quatro cantos
    /// redimensionam; a roda muda o tamanho. `true` com o mouse nela. `f` é a moldura em pixels da
    /// tela e `fr` em pontos; `k` desfaz a escala.
    fn handles(&mut self, ui: &egui::Ui, f: Rect, fr: Rect, scale: f32, k: f32) -> bool {
        let ctx = ui.ctx().clone();
        let pressed = ctx.input(|i| i.pointer.primary_pressed());
        // A faixa que pega cada lado passa um pouco da linha, para dentro e para fora.
        let (out, inn, corner) = (10.0 * k, 6.0 * k, 22.0 * k);
        let zone = |e: (i8, i8)| {
            let span = |s: i8, lo: f32, hi: f32| {
                let t = if e.0 != 0 && e.1 != 0 { corner } else { inn };
                match s {
                    -1 => (lo - out, lo + t),
                    1 => (hi - t, hi + out),
                    _ => (lo + inn, hi - inn),
                }
            };
            let (x, y) = (span(e.0, fr.left(), fr.right()), span(e.1, fr.top(), fr.bottom()));
            Rect::from_x_y_ranges(x.0..=x.1, y.0..=y.1)
        };
        let mut over = None;
        let mut grab = None;
        for e in std::iter::once((0, 0)).chain(SIDES) {
            let r = if e == (0, 0) { fr } else { zone(e) };
            let resp = ui.interact(r, egui::Id::unique(("moldura", e.0, e.1)), egui::Sense::drag());
            if resp.hovered() {
                over = Some(e);
            }
            if pressed && resp.is_pointer_button_down_on() {
                grab = Some(e);
            }
        }
        if let (Some(edges), Some(from), None) = (grab, self.cursor(), self.gesture) {
            self.gesture = Some(Gesture { edges, start: f, scale, from });
        }
        let active = self.gesture.map(|g| g.edges).or(over);
        if let Some(e) = active {
            ctx.set_cursor_icon(match e {
                (0, 0) if self.gesture.is_some() => egui::CursorIcon::Grabbing,
                (0, 0) => egui::CursorIcon::Grab,
                (0, _) => egui::CursorIcon::ResizeVertical,
                (_, 0) => egui::CursorIcon::ResizeHorizontal,
                (a, b) if a == b => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
        // Roda: 5% por passo, com o canto de cima parado.
        let wheel: f32 = ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
        if wheel != 0.0 && over.is_some() && self.gesture.is_none() {
            let s = ((scale + 0.05 * wheel.signum()) * 100.0).round() / 100.0;
            let (screen, _) = win::screen();
            self.place = Some(geom::place(f.min, s.clamp(*Place::SCALE.start(), *Place::SCALE.end()), vec2(screen[0] as f32, screen[1] as f32)));
            self.save_place();
        }

        let p = ui.painter();
        p.rect_stroke(fr, 0.0, Stroke::new(k, alpha(STAR, 0.5)), egui::StrokeKind::Middle);
        for e in SIDES {
            let lit = ctx.animate_bool_with_time(egui::Id::unique(("moldura_luz", e.0, e.1)), active == Some(e), 0.1);
            let c = pos2(
                match e.0 {
                    -1 => fr.left(),
                    1 => fr.right(),
                    _ => fr.center().x,
                },
                match e.1 {
                    -1 => fr.top(),
                    1 => fr.bottom(),
                    _ => fr.center().y,
                },
            );
            // Cantos: quadrados; lados: traços. Brancos com contorno escuro, visíveis em tudo.
            let size = match e {
                (_, 0) => vec2(6.0, 24.0),
                (0, _) => vec2(24.0, 6.0),
                _ => vec2(11.0, 11.0),
            } * k * (1.0 + 0.25 * lit);
            let r = Rect::from_center_size(c, size);
            p.rect(r, 3.0 * k, STAR, Stroke::new(1.5 * k, alpha(BASE, 0.9)), egui::StrokeKind::Outside);
        }
        if self.gesture.is_some_and(|g| g.edges != (0, 0)) {
            let secs = format!("{:.1}", geom::layout(&self.config).secs).replace(".0", "").replace('.', ",");
            bar::bubble(p, fr.center(), k, &format!("{}% · {secs} s", (scale * 100.0).round()));
        }
        active.is_some()
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // Só no build de desenvolvimento: `--demo` aperta teclas de mentira, `--demo-gesto` puxa a
    // moldura com um mouse de mentira e anota o resultado (`gesture_demo`).
    let flag = |name: &str| cfg!(debug_assertions) && args.iter().any(|a| a == name);
    let (demo, script) = (flag("--demo"), flag("--demo-gesto"));
    // Aberto à mão, sem ser administrador: pede e reabre elevado (sem isso, com o jogo na
    // frente, o Windows não entrega as teclas). As demonstrações não precisam.
    if !demo && !script && !flag("--sem-admin") && !win::is_admin() && win::elevate(&args[1..]) {
        return Ok(());
    }
    let data = arg(&args, "--data").map(PathBuf::from).unwrap_or_else(tethys_sync::default_data_dir);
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
    let options = eframe::NativeOptions {
        // O tamanho e o lugar de verdade vêm no primeiro quadro (`win::fix_overlay_window`).
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size(vec2(320.0, 200.0))
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(!config.adjust)
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(config.adjust),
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
                window: [0; 4],
                gesture: None,
                game_seen: None,
                dev_k: 0.0,
                #[cfg(debug_assertions)]
                script: script.then(gesture_demo::Script::default),
            }))
        }),
    )
}
