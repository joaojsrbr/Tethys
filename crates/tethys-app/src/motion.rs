//! Linguagem de movimento do TETHYS: "tudo vem de algum lugar".
//!
//! Movimento só existe para dizer de onde algo veio ou para onde foi. Sem brilho, sem mola,
//! sem passar do ponto. Três durações e duas curvas para o app inteiro:
//!
//! - `QUICK` (120 ms, ease-out): hover e pressão — só cor e contorno.
//! - `SETTLE` (240 ms, ease-out): algo chega ou muda de estado.
//! - `TRAVEL` (420 ms, ease-in-out): um objeto viaja entre dois lugares.
//!
//! Com "Reduzir movimento", `SETTLE` e `TRAVEL` viram só uma troca de opacidade de `FADE`.

use crate::theme::{self, with_alpha};
use egui::{CornerRadius, Id, Pos2, Rect, Response, Stroke, Vec2};
use std::collections::HashMap;

pub const QUICK: f32 = 0.12;
pub const SETTLE: f32 = 0.24;
pub const TRAVEL: f32 = 0.42;
/// Troca de opacidade usada no lugar dos deslocamentos com "Reduzir movimento".
pub const FADE: f32 = 0.12;
/// Pressão de um card (encolhe para 98%).
pub const PRESS: f32 = 0.08;

/// Chegada: ease-out cúbico.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Viagem: ease-in-out cúbico.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// Uma pessoa indo do Céu para a ficha, ou voltando: a cena, a arte, o ícone e a foto da tela
/// que sai usam a mesma duração (s) e a mesma curva ([`glide`]), então andam como uma coisa só.
pub const HERO: f32 = 0.62;

/// A curva de [`HERO`]: responde logo ao clique e pousa devagar.
pub fn glide(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0).powf(0.62);
    t * t * (3.0 - 2.0 * t)
}

/// Progresso linear (0 a 1) de uma animação que começou em `t0`; pede repintura enquanto anda.
pub fn progress(ctx: &egui::Context, t0: f64, dur: f32) -> f32 {
    if dur <= 0.0 {
        return 1.0;
    }
    let k = ((ctx.input(|i| i.time) - t0) / dur as f64).clamp(0.0, 1.0) as f32;
    if k < 1.0 {
        ctx.request_repaint();
    }
    k
}

/// Próximo quadro de uma animação de ambiente (céu vivo, brilhos, órbitas): `ms` com a janela em
/// foco; com ela em segundo plano, um quarto dos quadros; minimizada, ou com a cena dormindo
/// ([`tempo`]), nenhum. Movimento que responde ao usuário (arrasto, voo, entrada) continua usando
/// `request_repaint` direto, e o que a pessoa deixou correndo, [`steady`].
pub fn ambient(ctx: &egui::Context, ms: u64) {
    if tempo(ctx) > 0.0 {
        steady(ctx, ms);
    }
}

/// [`ambient`] que não dorme: o que anda porque alguém mandou (uma luta tocando, a sincronização).
pub fn steady(ctx: &egui::Context, ms: u64) {
    let (focused, minimized) = ctx.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false)));
    if minimized {
        return;
    }
    let ms = if focused { ms } else { ms * 4 };
    ctx.request_repaint_after(std::time::Duration::from_millis(ms));
}

/// Quanto tempo (s) sem mexer antes de a cena passar a meio passo.
const CALM_AFTER: f64 = 3.0;

/// [`ambient`] de uma cena grande que se move devagar: 60 quadros por segundo com a pessoa mexendo e 30
/// depois de [`CALM_AFTER`]. Cada quadro refaz a tela inteira, e a cena era o maior gasto do app parado.
pub fn breathe(ctx: &egui::Context) {
    ambient(ctx, pace(resting(ctx)));
}

fn pace(rest: f64) -> u64 {
    if rest < CALM_AFTER {
        16
    } else {
        33
    }
}

/// Parado por tanto tempo (s), a cena desacelera e para: ninguém está olhando.
const SLEEP_AFTER: f64 = 60.0;
/// No Céu em foco a pessoa pode estar vendo o descanso dele passar: espera bem mais.
const SLEEP_AFTER_SHOW: f64 = 600.0;
/// Quanto dura a freada e a volta (s).
const DOZE: f64 = 2.0;
const WAKE: f64 = 0.4;
/// O maior passo do relógio da cena (s): depois de uma pausa ele continua de onde estava.
const STEP: f64 = 0.25;

/// O relógio das cenas: anda com o do app, desacelera e para com a tela esquecida.
#[derive(Clone, Copy)]
struct Scene {
    at: f64,
    /// Velocidade (0 a 1).
    pace: f64,
    seen: f64,
    /// Último quadro em que uma tela pediu para dormir mais tarde.
    show: u64,
}

impl Scene {
    fn tick(&mut self, now: f64, rest: f64, limit: f64) {
        let dt = (now - self.seen).clamp(0.0, STEP);
        self.seen = now;
        self.pace = if rest > limit { (self.pace - dt / DOZE).max(0.0) } else { (self.pace + dt.min(0.05) / WAKE).min(1.0) };
        self.at += dt * self.pace;
    }
}

const SCENE: &str = "motion_scene";

fn scene(ctx: &egui::Context) -> Option<Scene> {
    ctx.data(|d| d.get_temp(Id::unique(SCENE)))
}

/// As horas (s) para tudo que respira sozinho. Use no lugar de `i.time`, para não pular ao acordar.
pub fn clock(ctx: &egui::Context) -> f64 {
    scene(ctx).map_or_else(|| ctx.input(|i| i.time), |s| s.at)
}

/// A que velocidade (0 a 1) a cena anda agora: 0 = dormindo. Para quem soma o próprio tempo.
pub fn tempo(ctx: &egui::Context) -> f32 {
    scene(ctx).map_or(1.0, |s| s.pace as f32)
}

/// Chamar a cada quadro de uma tela feita para ser assistida: ela demora mais para dormir.
pub fn watched(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        if let Some(mut s) = d.get_temp::<Scene>(Id::unique(SCENE)) {
            s.show = pass;
            d.insert_temp(Id::unique(SCENE), s);
        }
    });
}

/// Quantas vezes [`beacon`] pulsa antes de ficar aceso, e quanto dura cada pulso (s).
const BLINKS: f64 = 3.0;
const BLINK: f64 = 1.3;

/// O brilho (0 a 1) de uma marca que chama atenção: pulsa três vezes quando aparece e fica acesa.
/// Quem olhou já viu, e um ponto pulsando para sempre refaz a tela inteira para sempre.
pub fn beacon(ctx: &egui::Context, id: Id) -> f32 {
    if theme::reduced(ctx) {
        return 1.0;
    }
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let t0 = ctx.data_mut(|d| {
        let (t0, last) = d.get_temp_mut_or(id.with("beacon"), (now, pass));
        // Sumiu e voltou: chama de novo.
        if pass > *last + 1 {
            *t0 = now;
        }
        *last = pass;
        *t0
    });
    let k = (now - t0) / BLINK;
    if k >= BLINKS {
        return 1.0;
    }
    steady(ctx, 33);
    (0.5 + 0.5 * (k * std::f64::consts::TAU).cos()) as f32
}

const LAST_INPUT: &str = "motion_last_input";

/// Anota se a pessoa mexeu em algo neste quadro (mouse, toque, tecla, rolagem) e acerta o relógio das cenas.
fn listen(ctx: &egui::Context) {
    let (now, input, focused) = ctx.input(|i| (i.time, !i.events.is_empty() || i.pointer.is_moving(), i.viewport().focused.unwrap_or(true)));
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let last = d.get_temp_mut_or(Id::unique(LAST_INPUT), now);
        if input {
            *last = now;
        }
        let rest = now - *last;
        let mut s = d.get_temp(Id::unique(SCENE)).unwrap_or(Scene { at: now, pace: 1.0, seen: now, show: 0 });
        let show = focused && s.show > 0 && s.show + 2 >= pass;
        s.tick(now, rest, if show { SLEEP_AFTER_SHOW } else { SLEEP_AFTER });
        d.insert_temp(Id::unique(SCENE), s);
    });
}

/// Há quantos segundos ninguém mexe no app.
pub fn resting(ctx: &egui::Context) -> f64 {
    let now = ctx.input(|i| i.time);
    now - ctx.data(|d| d.get_temp::<f64>(Id::unique(LAST_INPUT))).unwrap_or(now)
}

// ---------------------------------------------------------------------------
// Foco de teclado
// ---------------------------------------------------------------------------

const KEYBOARD: &str = "motion_keyboard_nav";
const RINGED: &str = "motion_ringed";
const SCROLL_TO: &str = "motion_scroll_to";
const LAST_FOCUS: &str = "motion_last_focus";

/// Segura o clique em `rect` para ele não passar ao conteúdo de trás (heros por cima da rolagem).
/// Não é botão: fica sem cursor de mão e fora do Tab. Só clique, porque sentir arrasto travaria a
/// rolagem com o dedo que começa ali.
pub fn shield(ui: &egui::Ui, rect: egui::Rect, id: Id) {
    ui.interact(rect, id, egui::Sense::CLICK);
    ui.ctx().data_mut(|d| d.insert_temp(id.with(SHIELD), true));
}

const SHIELD: &str = "motion_shield";

/// Chamado uma vez no fim do quadro: vale para **todo** item clicável do app, inclusive os
/// desenhados à mão, sem cada tela precisar lembrar.
///
/// - foco de teclado: anel no item em foco (quem já desenhou o seu com [`focus_ring`] fica com
///   ele) e rolagem até ele quando está fora da vista;
/// - cursor de mão em cima do que dá para clicar, se a tela não escolheu outro cursor.
pub fn end_frame(ctx: &egui::Context) {
    // Área que também arrasta (mapa, faixas) escolhe o próprio cursor; e um clique que cobre
    // quase a tela toda é "clicar fora", não um botão.
    let screen = ctx.content_rect();
    let over: Vec<Id> = ctx.viewport(|v| {
        let click = |id: &Id| {
            v.this_pass.widgets.get(*id).is_some_and(|w| w.enabled && w.sense.senses_click() && !w.sense.senses_drag() && w.interact_rect.area() < 0.4 * screen.area())
        };
        v.interact_widgets.hovered.iter().copied().filter(click).collect()
    });
    let hand = over.iter().any(|id| ctx.data(|d| d.get_temp::<bool>(id.with(SHIELD))).is_none());
    if hand {
        ctx.output_mut(|o| {
            if o.cursor_icon == egui::CursorIcon::Default {
                o.cursor_icon = egui::CursorIcon::PointingHand;
            }
        });
    }

    let focused = ctx.memory(|m| m.focused());
    let last = ctx.data(|d| d.get_temp::<Id>(Id::unique(LAST_FOCUS)));
    let Some(id) = focused.filter(|_| keyboard_nav(ctx)) else {
        if last.is_some() && focused.is_none() {
            ctx.data_mut(|d| d.remove::<Id>(Id::unique(LAST_FOCUS)));
        }
        return;
    };
    let Some(w) = ctx.viewport(|v| v.this_pass.widgets.get(id).copied()) else { return };
    if last != Some(id) {
        ctx.data_mut(|d| {
            d.insert_temp(Id::unique(LAST_FOCUS), id);
            if !w.interact_rect.expand(0.5).contains_rect(w.rect) {
                d.insert_temp(Id::unique(SCROLL_TO), id);
            }
        });
        ctx.request_repaint();
    }
    let pass = ctx.cumulative_pass_nr();
    let drawn = ctx.data(|d| d.get_temp::<(Id, u64)>(Id::unique(RINGED))) == Some((id, pass));
    // Campo de texto já mostra o foco na borda dele.
    if drawn || ctx.text_edit_focused() || !w.interact_rect.is_positive() {
        return;
    }
    // O item cortado pela rolagem não desenha o anel por cima do que está em volta.
    let p = ctx.layer_painter(w.layer_id).with_clip_rect(w.interact_rect.expand(4.0));
    let radius = (theme::R_CONTROL as f32 + 2.0).min(w.rect.height() / 2.0 + 2.0);
    p.rect_stroke(w.rect.expand(2.0), radius, Stroke::new(2.0, theme::STAR), egui::StrokeKind::Middle);
}

/// Chamado uma vez por quadro: Tab liga o modo teclado; mexer ou clicar o mouse desliga.
pub fn track_input(ctx: &egui::Context) {
    listen(ctx);
    // O foco foi parar num item fora da área visível no quadro anterior: pede à rolagem dele que
    // o traga (o mesmo pedido que um leitor de tela faria).
    let want = ctx.data_mut(|d| {
        let id = d.get_temp::<Id>(Id::unique(SCROLL_TO));
        d.remove::<Id>(Id::unique(SCROLL_TO));
        id
    });
    if let Some(id) = want {
        use egui::accesskit::{Action, ActionRequest, TreeId};
        ctx.input_mut(|i| {
            i.events.push(egui::Event::AccessKitActionRequest(ActionRequest { action: Action::ScrollIntoView, target_tree: TreeId::ROOT, target_node: id.accesskit_id(), data: None }));
        });
    }
    let (tab, pointer) = ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.pointer.any_pressed() || i.pointer.delta() != Vec2::ZERO));
    if tab || pointer {
        ctx.data_mut(|d| d.insert_temp(Id::unique(KEYBOARD), tab));
    }
}

/// Liga o modo teclado sem Tab (as setas de uma lista também são teclado).
pub fn keyboard_on(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(KEYBOARD), true));
}

pub fn keyboard_nav(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique(KEYBOARD))).unwrap_or(false)
}

/// Hover, pressão e foco de um card clicável. Devolve o hover (0 a 1, 120 ms), o quanto a
/// imagem cresce dentro da moldura (0 com "Reduzir movimento") e o retângulo com a pressão.
pub fn card(ui: &egui::Ui, resp: &Response, rect: Rect) -> (f32, f32, Rect) {
    let ctx = ui.ctx();
    let focused = resp.has_focus() && keyboard_nav(ctx);
    if resp.gained_focus() && focused {
        resp.scroll_to_me(None);
    }
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered() || focused, QUICK);
    if theme::reduced(ctx) {
        return (hov, 0.0, rect);
    }
    let press = ctx.animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on(), PRESS);
    (hov, hov, Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.02 * press)))
}

/// Anel de foco de teclado: 2 px brancos, afastado 2 px da borda. Aparece sem animação.
pub fn focus_ring(ui: &egui::Ui, resp: &Response, rect: Rect, radius: u8) {
    if resp.has_focus() && keyboard_nav(ui.ctx()) {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique(RINGED), (resp.id, pass)));
        let r = CornerRadius::same(radius.saturating_add(3));
        ui.painter().rect_stroke(rect.expand(3.0), r, Stroke::new(2.0, theme::STAR), egui::StrokeKind::Middle);
    }
}

// ---------------------------------------------------------------------------
// Grades: cascata na abertura e deslize ao filtrar/ordenar
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct GridMem {
    pass: u64,
    mount_t0: f64,
    key: u64,
    change_t0: f64,
    /// Posições (relativas à origem do conteúdo) antes da última troca de filtro/ordem.
    from: HashMap<u64, Vec2>,
    /// Posições deste quadro.
    cur: HashMap<u64, Vec2>,
}

/// Movimento de uma grade de cards. Chame `begin` dentro da rolagem, `item` para cada card
/// visível (na ordem) e `end` no fim.
pub struct Grid {
    id: Id,
    mem: GridMem,
    now: f64,
    reduced: bool,
    origin: Pos2,
    n: usize,
    active: bool,
}

/// Atraso entre um card e o próximo na cascata; a cascata para no 12º.
const STAGGER: f64 = 0.018;
const STAGGER_MAX: usize = 12;
const ENTER: f32 = 0.20;
const RISE: f32 = 6.0;

impl Grid {
    /// `key`: identidade do conteúdo (ids na ordem mostrada). Mudou → os cards deslizam.
    pub fn begin(ui: &egui::Ui, salt: &'static str, key: u64) -> Self {
        let ctx = ui.ctx();
        let id = Id::unique(("motion_grid", salt));
        let pass = ctx.cumulative_pass_nr();
        let now = ctx.input(|i| i.time);
        let mut mem: GridMem = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        let last = std::mem::take(&mut mem.cur);
        if mem.pass == 0 || mem.pass + 1 < pass {
            // A grade não estava na tela: abriu agora.
            // Voltando de uma ficha, a grade já está lá por baixo dela.
            mem.mount_t0 = if crate::shutter::busy(ctx) { now - 60.0 } else { now };
            mem.change_t0 = f64::MIN;
            mem.from.clear();
            mem.key = key;
        } else if mem.key != key {
            mem.key = key;
            mem.change_t0 = now;
            mem.from = last;
        }
        mem.pass = pass;
        Grid { id, mem, now, reduced: theme::reduced(ctx), origin: ui.min_rect().min, n: 0, active: false }
    }

    /// Retângulo e opacidade do card neste quadro.
    pub fn item(&mut self, item: u64, rect: Rect) -> (Rect, f32) {
        let rel = rect.min - self.origin;
        self.mem.cur.insert(item, rel);
        let i = self.n.min(STAGGER_MAX);
        self.n += 1;
        if self.reduced {
            return (rect, 1.0);
        }
        let k = (((self.now - self.mem.mount_t0 - STAGGER * i as f64) / ENTER as f64).clamp(0.0, 1.0)) as f32;
        let e = ease_out(k);
        let mut r = rect.translate(Vec2::new(0.0, RISE * (1.0 - e)));
        let mut a = e;
        let since = (self.now - self.mem.change_t0) as f32;
        if since < SETTLE {
            match self.mem.from.get(&item) {
                Some(prev) => r = r.translate((*prev - rel) * (1.0 - ease_in_out(since / SETTLE))),
                None => a *= (since / FADE).clamp(0.0, 1.0),
            }
            self.active = true;
        }
        if k < 1.0 {
            self.active = true;
        }
        (r, a)
    }

    pub fn end(self, ctx: &egui::Context) {
        if self.active {
            ctx.request_repaint();
        }
        let (id, mem) = (self.id, self.mem);
        ctx.data_mut(|d| d.insert_temp(id, mem));
    }
}

/// Identidade de uma lista de ids (para `Grid::begin`).
pub fn key_of(ids: impl IntoIterator<Item = u64>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for i in ids {
        i.hash(&mut h);
    }
    h.finish()
}

/// Desenha `f` com a opacidade multiplicada por `a` (sem alocar espaço no layout).
pub fn with_opacity<R>(ui: &mut egui::Ui, a: f32, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let old = ui.opacity();
    ui.set_opacity(old * a);
    let out = f(ui);
    ui.set_opacity(old);
    out
}

// ---------------------------------------------------------------------------
// Voo do card para a página (elemento compartilhado)
// ---------------------------------------------------------------------------

const FLIGHT: &str = "motion_flight";

#[derive(Clone, Copy)]
struct Launch {
    from: Rect,
    radius: f32,
    t0: f64,
}

/// Clique num card que abre uma página: guarda de onde a imagem sai.
pub fn launch(ctx: &egui::Context, from: Rect, radius: f32) {
    let t0 = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(Id::unique(FLIGHT), Launch { from, radius, t0 }));
}

/// Pouso na página: pinta a imagem `uri` voando do card até `to` (420 ms, ease-in-out, arco
/// de 24 px) numa camada acima dos painéis. Devolve a opacidade da imagem da própria página
/// (0 enquanto voa). Com "Reduzir movimento" não há voo.
pub fn land(ctx: &egui::Context, uri: &str, to: Rect, to_radius: f32) -> f32 {
    // Onde a imagem da página está agora: a tela de origem usa no voo de volta (`landed`).
    ctx.data_mut(|d| d.insert_temp(Id::unique(LANDED), Landed { uri: uri.to_owned(), to, radius: to_radius }));
    let key = Id::unique(FLIGHT);
    let Some(f) = ctx.data(|d| d.get_temp::<Launch>(key)) else {
        return 1.0;
    };
    let k = progress(ctx, f.t0, TRAVEL);
    if k >= 1.0 || theme::reduced(ctx) {
        ctx.data_mut(|d| d.remove::<Launch>(key));
        return 1.0;
    }
    let e = ease_in_out(k);
    let arc = (std::f32::consts::PI * e).sin() * 24.0;
    let c = f.from.center().lerp(to.center(), e) - Vec2::new(0.0, arc);
    let size = f.from.size() + (to.size() - f.from.size()) * e;
    let r = egui::lerp(f.radius..=to_radius, e);
    // Entra rápido (a página anterior já saiu): nada de imagem surgindo do nada no meio da tela.
    let a = (k / 0.15).clamp(0.0, 1.0);
    let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("motion_flight_layer")));
    paint_fit(ctx, &lp, uri, Rect::from_center_size(c, size), r, a);
    0.0
}

const LANDED: &str = "motion_landed";

/// A última imagem que uma página pousou (`land`), com o lugar dela no último quadro.
#[derive(Clone)]
pub struct Landed {
    pub uri: String,
    pub to: Rect,
    pub radius: f32,
}

/// Para o voo de volta: a imagem da página que acabou de ser deixada e onde ela estava.
pub fn landed(ctx: &egui::Context) -> Option<Landed> {
    ctx.data(|d| d.get_temp::<Landed>(Id::unique(LANDED)))
}

/// Voo de volta (página → card): pinta `l` indo de onde estava na página até `to`, com a mesma
/// curva e duração da ida. Devolve `false` quando terminou (ou com "Reduzir movimento").
pub fn fly_back(ctx: &egui::Context, l: &Landed, to: Rect, to_radius: f32, t0: f64) -> bool {
    let k = progress(ctx, t0, TRAVEL);
    if k >= 1.0 || theme::reduced(ctx) {
        return false;
    }
    let e = ease_in_out(k);
    let arc = (std::f32::consts::PI * e).sin() * 24.0;
    let c = l.to.center().lerp(to.center(), e) - Vec2::new(0.0, arc);
    let size = l.to.size() + (to.size() - l.to.size()) * e;
    let r = egui::lerp(l.radius..=to_radius, e);
    // Some no fim, onde o card já mostra a própria arte.
    let a = ((1.0 - k) / 0.2).clamp(0.0, 1.0);
    let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("motion_flight_layer")));
    paint_fit(ctx, &lp, &l.uri, Rect::from_center_size(c, size), r, a);
    true
}

/// Imagem ajustada para caber (centralizada), com cantos `radius`, num `Painter` qualquer.
/// Sem alinhamento ao pixel: a imagem está voando (o snap faria tremer). A faixa de resolução
/// acompanha o tamanho e, enquanto a próxima decodifica, a mais próxima pronta é usada.
pub fn paint_fit(_ctx: &egui::Context, painter: &egui::Painter, uri: &str, rect: Rect, radius: f32, a: f32) {
    use crate::assets::{paint_ex, Fit};
    // `Trim`: o objeto (arma, Echo) voa do tamanho e lugar em que é pintado na origem e no destino;
    // imagens sem margem transparente (retratos) ficam iguais a `Contain`.
    paint_ex(painter, uri, rect, Fit::Trim, Vec2::splat(0.5), radius, with_alpha(egui::Color32::WHITE, a), false);
}

// ---------------------------------------------------------------------------
// "Aberto agora" de arma/Echo: o ícone do topo pousa no card da barra lateral
// ---------------------------------------------------------------------------

/// Retângulo da miniatura do card "Aberto agora" (publicado pela barra lateral a cada quadro).
pub const OPEN_SLOT: &str = "open_slot";
/// Hover sobre o card "Aberto agora" (0 a 1), para a página marcar onde se está.
pub const OPEN_HOVER: &str = "open_hover";

/// O ícone do topo da página (`home`) voa até a miniatura do card conforme o topo sai da tela.
/// Segue a rolagem (não o relógio): primeiro desce, depois entra na barra pelo lado.
/// Devolve a opacidade do ícone da própria página.
pub fn dock_icon(ctx: &egui::Context, uri: &str, home: Rect, radius: f32) -> f32 {
    let Some(slot) = ctx.data(|d| d.get_temp::<Rect>(Id::unique(OPEN_SLOT))) else {
        return 1.0;
    };
    let p = ctx.data(|d| d.get_temp::<(f32, f32)>(Id::unique(crate::views::OPEN_SCROLL))).map(|x| x.0).unwrap_or(0.0);
    let q = crate::views::resonator::flight_q(p);
    if q <= 0.0 {
        return 1.0;
    }
    let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::unique("motion_dock_layer")));
    if theme::reduced(ctx) {
        // Sem voo: o ícone some do topo e aparece no card.
        paint_fit(ctx, &lp, uri, slot, theme::R_CONTROL as f32, (2.0 * q - 1.0).max(0.0));
        return (1.0 - 2.0 * q).max(0.0);
    }
    let ey = ease_in_out((q / 0.65).min(1.0));
    let ex = ease_in_out(((q - 0.35) / 0.65).max(0.0));
    let c = egui::pos2(egui::lerp(home.center().x..=slot.center().x, ex), egui::lerp(home.center().y..=slot.center().y, ey));
    let e = ease_in_out(q);
    let size = home.size() + (slot.size() - home.size()) * e;
    paint_fit(ctx, &lp, uri, Rect::from_center_size(c, size), egui::lerp(radius..=theme::R_CONTROL as f32, e), 1.0);
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{CursorIcon, Event, RawInput, Sense, pos2, vec2};

    #[test]
    fn a_cena_sossega_sem_ninguem_mexer_e_acorda_na_hora() {
        let ctx = egui::Context::default();
        let at = |time: f64, events: Vec<Event>| {
            let input = RawInput { time: Some(time), events, ..Default::default() };
            let mut ms = 0;
            let mut out = ctx.run_ui(input, |ui| {
                track_input(ui.ctx());
                ms = pace(resting(ui.ctx()));
            });
            out.textures_delta.clear();
            ms
        };
        assert_eq!(at(10.0, vec![]), 16, "acabou de abrir");
        assert_eq!(at(12.0, vec![]), 16);
        assert_eq!(at(14.0, vec![]), 33, "parado");
        assert_eq!(at(20.0, vec![Event::PointerMoved(pos2(5.0, 5.0))]), 16, "mexeu");
        assert_eq!(at(21.0, vec![Event::Text("a".into())]), 16, "digitou");
        assert_eq!(at(25.0, vec![]), 33);
    }

    #[test]
    fn a_cena_dorme_freando_e_acorda_de_onde_parou() {
        let mut s = Scene { at: 0.0, pace: 1.0, seen: 0.0, show: 0 };
        let run = |s: &mut Scene, from: f64, to: f64, rest: f64| {
            let mut t = from;
            while t < to {
                t += 0.033;
                let before = s.at;
                s.tick(t, rest + t - from, SLEEP_AFTER);
                assert!(s.at >= before && s.at - before < 0.034, "sem salto nem volta");
            }
        };
        run(&mut s, 0.0, 59.0, 0.0);
        assert_eq!(s.pace, 1.0);
        run(&mut s, 59.0, 61.0, 59.0);
        assert!(s.pace > 0.2 && s.pace < 0.8, "freando: {}", s.pace);
        run(&mut s, 61.0, 64.0, 61.0);
        assert_eq!(s.pace, 0.0, "dormindo");
        // Uma hora depois alguém mexe: anda um passo, não uma hora.
        let asleep = s.at;
        s.tick(3600.0, 0.0, SLEEP_AFTER);
        assert!(s.pace > 0.0 && s.at - asleep < STEP);
    }

    #[test]
    fn a_marca_pulsa_tres_vezes_e_para() {
        let ctx = egui::Context::default();
        let at = |time: f64, show: bool| {
            let mut v = 0.0;
            let mut out = ctx.run_ui(RawInput { time: Some(time), ..Default::default() }, |ui| {
                if show {
                    v = beacon(ui.ctx(), Id::unique("x"));
                }
            });
            out.textures_delta.clear();
            v
        };
        assert_eq!(at(10.0, true), 1.0, "começa acesa");
        assert!(at(10.0 + BLINK / 2.0, true) < 0.01);
        assert_eq!(at(10.0 + BLINK * BLINKS, true), 1.0);
        assert_eq!(at(10.0 + BLINK * (BLINKS + 0.5), true), 1.0, "parou");
        // Sumiu por um tempo e voltou: chama de novo.
        at(30.0, false);
        at(31.0, false);
        at(32.0, true);
        assert!(at(32.0 + BLINK / 2.0, true) < 0.01);
    }

    /// O cursor com o mouse em `at`: um hero de 400×200 com um botão no canto, numa tela de 1000×800.
    fn cursor_at(at: egui::Pos2) -> CursorIcon {
        let ctx = egui::Context::default();
        let mut icon = CursorIcon::Default;
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 800.0))),
                events: vec![Event::PointerMoved(at)],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                shield(ui, Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 200.0)), Id::unique("hero"));
                ui.interact(Rect::from_min_size(pos2(300.0, 20.0), vec2(40.0, 40.0)), Id::unique("botao"), Sense::click());
                end_frame(ui.ctx());
            });
            out.textures_delta.clear();
            icon = out.platform_output.cursor_icon;
        }
        icon
    }

    #[test]
    fn a_mao_so_aparece_no_botao_e_nao_no_hero() {
        assert_eq!(cursor_at(pos2(100.0, 150.0)), CursorIcon::Default);
        assert_eq!(cursor_at(pos2(320.0, 40.0)), CursorIcon::PointingHand);
    }
}
