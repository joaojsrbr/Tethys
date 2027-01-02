//! O descanso: parado por dois minutos, o Céu se apresenta sozinho. Os controles somem, a câmera vai até
//! alguém, o aro se abre na estrela dessa pessoa e embaixo aparecem o nome e por que ela está ali
//! ([`cast::parade`]). Depois ela volta para dentro e a câmera segue para a próxima.
//!
//! - **Vale em qualquer arranjo,** no jeito dele: no Céu a câmera vai de constelação em constelação, no
//!   Tempo ela anda de quem chegou por último para trás, na Galáxia todos continuam em órbita.
//! - **Liga:** "Descanso" no menu do Céu, tecla C, ou sozinho depois de [`IDLE_S`] parado (só com a
//!   janela em foco e sem "Reduzir movimento").
//! - **Acaba** com qualquer tecla, toque, rolagem ou um movimento de mouse de verdade. A câmera, a data e
//!   quem estava em foco voltam a ser os de antes; tocar em quem está no aro fica com essa pessoa.
//! - **Janela fora de foco, ou dez minutos sem ninguém mexer:** pausa (não pede quadros e o relógio não
//!   anda).

use super::cast::Why;
use super::*;

/// Parado no céu por tanto tempo (s), o descanso começa sozinho.
const IDLE_S: f64 = 120.0;
/// Quanto dura cada pessoa (s), contando a viagem até ela.
const STAY: f64 = 11.0;
/// A viagem: o aro só se abre quando a câmera chega (s).
const TRAVEL: f64 = 1.7;
/// Antes disso, o gesto que começou o descanso não o termina (s).
const SETTLE: f64 = 0.6;
/// Quanto o mouse precisa andar (pontos) para acabar: tremidas não contam.
const MOVE_EXIT: f32 = 10.0;

#[derive(Clone)]
pub(super) struct Rest {
    /// Quem se alterna, e por quê. Montada no primeiro quadro.
    line: Option<Vec<(u32, Why)>>,
    k: usize,
    /// Início da pessoa atual e do descanso.
    t0: f64,
    began: f64,
    /// Mouse andado desde o começo.
    moved: f32,
    /// Começou sozinho (o aviso explica o que houve).
    auto: bool,
    back: Back,
}

/// O que você estava vendo.
#[derive(Clone)]
struct Back {
    mode: Mode,
    sel: Option<u32>,
    zoom: f32,
    pan: Vec2,
    follow: Option<(u32, Vec2)>,
    scene: Option<usize>,
    chrono: Option<chrono::Chrono>,
}

/// Flag em `ctx.data` para o app esconder o botão Menu enquanto o céu descansa.
const FLAG: &str = "sky_rest_on";

pub fn active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(FLAG))).unwrap_or(false)
}

fn flag(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(FLAG), on));
}

pub(super) fn start(st: &mut SkyState, now: f64, auto: bool) {
    if st.rest.is_some() || st.game.is_some() {
        return;
    }
    if st.sys.w > 0.0 {
        st.surface();
    }
    if st.astro.is_some() {
        astrolabe::close(st, now);
    }
    let back = Back { mode: st.mode, sel: st.sel, zoom: st.zoom_t, pan: st.pan_t, follow: st.follow, scene: st.alt.g.filter(|_| st.alt.w > 0.5), chrono: st.chrono };
    st.tour = None;
    st.sel = None;
    st.details = false;
    st.menu_open = false;
    st.layers_open = false;
    st.sugg_open = false;
    st.feats.picking = None;
    st.feats.compare = None;
    st.feats.well_open = false;
    st.news.hush(now);
    st.rest = Some(Rest { line: None, k: 0, t0: now, began: now, moved: 0.0, auto, back });
}

/// A câmera parte para a pessoa `k`. Quem estava em cena volta para dentro da estrela.
fn go(st: &mut SkyState, k: usize, now: f64) {
    let Some(r) = st.rest.as_mut() else { return };
    let Some(line) = r.line.as_ref().filter(|l| !l.is_empty()) else { return };
    (r.k, r.t0) = (k % line.len(), now);
    let id = line[r.k].0;
    if st.cast.lead() != Some(id) {
        st.cast.star(None);
    }
    // Na Galáxia a câmera já vê todos, e quem gira é a pessoa.
    if !st.in_galaxy() {
        st.fly = Some(id);
    }
}

/// Nada aberto que alguém possa estar lendo: só então o céu descansa sozinho, ou conta uma notícia.
pub(super) fn calm(ctx: &egui::Context, st: &SkyState) -> bool {
    let dock = ctx.data(|d| d.get_temp::<f32>(egui::Id::unique(crate::sidebar::MENU_K))).unwrap_or(0.0) > 0.0;
    let reading = dock || st.details || st.menu_open || st.layers_open || st.legend_open || st.sys.w > 0.0 || !st.query.is_empty() || ctx.text_edit_focused();
    let busy = st.game.is_some() || st.tour.is_some() || st.astro.is_some() || st.grav.hold.is_some() || st.cast.landing() || st.chrono.is_some_and(|c| c.playing);
    let feats = st.feats.poster.is_some() || st.feats.picking.is_some() || st.feats.compare.is_some() || st.feats.well_open || st.feats.replay.is_some();
    !reading && !busy && !feats
}

/// Ninguém vendo: a janela saiu de foco, ou o app inteiro dormiu (`motion::tempo`).
fn held(ctx: &egui::Context) -> bool {
    crate::motion::tempo(ctx) == 0.0 || !ctx.input(|i| i.viewport().focused.unwrap_or(true))
}

/// A cada quadro, antes de desenhar: conta o tempo parado, começa sozinho, passa de uma pessoa a outra e
/// acaba com um gesto.
pub(super) fn update(ui: &egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, now: f64, reduced: bool) {
    let ctx = ui.ctx();
    still(ctx, st);
    crate::motion::watched(ctx);
    let (gesture, delta, focused, dt) =ui.input(|i| {
        let pressed = i.pointer.any_pressed() || i.smooth_scroll_delta != Vec2::ZERO || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)));
        (pressed, i.pointer.delta().length(), i.viewport().focused.unwrap_or(true), i.stable_dt.min(0.1) as f64)
    });
    if gesture || delta > 0.0 || !focused {
        st.idle_t = now;
    }
    if st.rest.is_none() && focused && !reduced && calm(ctx, st) {
        let left = IDLE_S - (now - st.idle_t);
        if left <= 0.0 {
            start(st, now, true);
        } else {
            // Com todas as camadas desligadas nada mais pede quadros.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.02));
        }
    }
    flag(ctx, st.rest.is_some());
    let Some(r) = st.rest.as_mut() else { return };
    if now - r.began <= SETTLE {
        r.moved = 0.0;
    } else {
        r.moved += delta;
        if gesture || r.moved > MOVE_EXIT {
            return wake(ui, st, now);
        }
    }
    if held(ctx) {
        r.t0 += dt;
        r.began += dt;
        return;
    }
    if r.line.is_none() {
        let line = cast::parade(ctx, cx, lib, st);
        if let Some(r) = st.rest.as_mut() {
            r.line = Some(line);
        }
        go(st, 0, now);
    }
    let Some((who, k, n, t0)) = st.rest.as_ref().and_then(|r| r.line.as_ref().and_then(|l| Some((*l.get(r.k)?, r.k, l.len(), r.t0)))) else { return };
    if now - t0 >= STAY && n > 1 {
        go(st, k + 1, now);
    } else if now - t0 >= if reduced { 0.0 } else { TRAVEL } && st.cast.lead() != Some(who.0) {
        st.cast.star(Some(who));
    }
}

/// O resto da rolagem que acordou o céu não mexe na câmera que acabou de voltar.
fn still(ctx: &egui::Context, st: &mut SkyState) {
    if st.woke {
        st.woke = ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)) != Vec2::ZERO;
    }
}

/// Um gesto: o céu volta para onde você estava. Quem recebe o toque é a camada de [`overlay`], então
/// nada do que está embaixo dele é clicado.
fn wake(ui: &egui::Ui, st: &mut SkyState, now: f64) {
    let Some(r) = st.rest.take() else { return };
    st.idle_t = now;
    st.news.hush(now);
    flag(ui.ctx(), false);
    // A tecla que acordou o céu não vira atalho (L não troca de lente etc.).
    ui.ctx().input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    st.woke = true;
    still(ui.ctx(), st);
    let touched = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).and_then(|q| st.cast.over(q));
    if touched.is_some() {
        return st.select(touched, now);
    }
    st.cast.star(None);
    let b = r.back;
    if st.mode != b.mode {
        return;
    }
    st.chrono = b.chrono;
    st.sel = b.sel;
    st.fly = None;
    if st.in_galaxy() {
        return;
    }
    st.alt.halt();
    // O céu girou enquanto isso: a constelação que estava em cena é procurada de novo.
    if b.scene.is_some() {
        st.alt.go = b.scene;
    }
    (st.zoom_t, st.pan_t, st.follow) = (b.zoom, b.pan, b.follow);
}

/// O aviso dos primeiros segundos, o mouse fora da vista e a camada que recebe o gesto de acordar.
pub(super) fn overlay(ui: &egui::Ui, st: &SkyState, area: Rect, now: f64) {
    let Some(r) = st.rest.as_ref() else { return };
    let ctx = ui.ctx();
    ui.interact(area, egui::Id::unique("sky_rest_touch"), Sense::click_and_drag());
    let e = (now - r.began) as f32;
    if e > SETTLE as f32 {
        ctx.set_cursor_icon(egui::CursorIcon::None);
    }
    // Entre uma pessoa e outra o quadro inteiro se move; parado, basta o ritmo do ambiente.
    if now - r.t0 < TRAVEL + 2.0 && !held(ctx) {
        ctx.request_repaint();
    } else {
        crate::motion::ambient(ctx, 33);
    }
    let a = smooth((e - 0.5) / 0.4) * (1.0 - smooth((e - 5.0) / 0.8));
    if a > 0.0 {
        let how = if theme::compact(ctx) { "Toque para voltar" } else { "Mexa o mouse para voltar" };
        let text = if r.auto { format!("O céu está descansando. {how}") } else { how.to_owned() };
        soft_text(&ui.painter_at(area), pos2(area.center().x, area.bottom() - 34.0), &text, FontId::proportional(FS_LABEL), MUTED, a, area.width() - 32.0);
    }
}
