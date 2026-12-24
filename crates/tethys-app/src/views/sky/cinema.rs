//! Modo cinema: o céu sem controles, como num planetário. A câmera passa de constelação em
//! constelação (da maior para a menor), aproximando devagar; barras de cinema em cima e embaixo,
//! o nome da constelação grande em serifa, a guia e os membros, e o progresso em traços.
//!
//! - **Liga:** "Modo cinema" no menu do Céu, tecla C, ou sozinho depois de
//!   [`IDLE_S`] parado no céu (só com a janela em foco e sem "Reduzir movimento").
//! - **Sai:** qualquer tecla, clique, rolagem ou um movimento de mouse de verdade.
//! - **Janela fora de foco:** pausa (não pede quadros e o relógio da parada não anda).

use super::*;

/// Parado no céu por tanto tempo (s), o cinema começa sozinho.
pub(super) const IDLE_S: f64 = 120.0;
/// Tempo em cada constelação (s).
const STEP: f64 = 9.0;
/// Entrada das barras (s).
const BARS_IN: f32 = 0.9;
/// Quanto o mouse precisa andar (pontos) para sair: tremidas não contam.
const MOVE_EXIT: f32 = 10.0;

#[derive(Clone)]
pub(super) struct Cinema {
    k: usize,
    /// Início da parada atual.
    t0: f64,
    /// Início do cinema (as barras entram a partir daqui; antes de 0,6 s nada tira).
    began: f64,
    /// Mouse andado desde o começo.
    moved: f32,
    /// Começou sozinho (o aviso de saída é outro).
    auto: bool,
}

/// Flag em `ctx.data` para o app esconder o botão Menu enquanto o cinema roda.
pub const FLAG: &str = "sky_cinema_on";

pub fn active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(FLAG))).unwrap_or(false)
}

pub(super) fn start(st: &mut SkyState, now: f64, auto: bool) {
    let Some(graph) = st.graph.clone() else { return };
    if graph.groups.is_empty() {
        return;
    }
    st.galaxy = false;
    st.switch_mode(Mode::Synergy, now);
    st.tour = None;
    st.menu_open = false;
    st.sugg_open = false;
    st.cinema = Some(Cinema { k: 0, t0: now, began: now, moved: 0.0, auto });
    go(st, 0, now);
}

fn go(st: &mut SkyState, k: usize, now: f64) {
    let Some(graph) = st.graph.clone() else { return };
    let n = graph.groups.len().max(1);
    let k = k % n;
    let hub = graph.groups[k].0;
    st.select(Some(hub), now);
    st.fly = Some(hub);
    st.zoom_t = 2.1;
    if let Some(c) = st.cinema.as_mut() {
        c.k = k;
        c.t0 = now;
    }
}

/// A cada quadro, antes de desenhar: conta o tempo parado, liga sozinho, sai com um gesto e
/// anda as paradas. Devolve se o cinema está rodando.
pub(super) fn update(ui: &egui::Ui, st: &mut SkyState, now: f64, reduced: bool) -> bool {
    let (gesture, delta, focused, dt) = ui.input(|i| {
        let pressed = i.pointer.any_pressed() || i.smooth_scroll_delta != Vec2::ZERO || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)));
        (pressed, i.pointer.delta().length(), i.viewport().focused.unwrap_or(true), i.stable_dt.min(0.1) as f64)
    });
    if gesture || delta > 0.0 {
        st.idle_t = now;
    }
    let typing = ui.memory(|m| m.focused().is_some());
    if st.cinema.is_none() {
        // A Galáxia já se move sozinha: parado nela, ninguém é levado para as constelações.
        // Com a barra do app aberta, quem parou está olhando para ela.
        let menu = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique(crate::sidebar::MENU_K))).unwrap_or(0.0) > 0.0;
        let calm = !menu && !st.in_galaxy() && st.game.is_none() && st.tour.is_none() && st.feats.poster.is_none() && !typing && st.drag_star.is_none() && st.grav.hold.is_none();
        if focused && !reduced && calm && now - st.idle_t > IDLE_S {
            start(st, now, true);
        }
    }
    let Some(c) = st.cinema.as_mut() else {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(FLAG), false));
        return false;
    };
    c.moved += delta;
    let settled = now - c.began > 0.6;
    if settled && (gesture || c.moved > MOVE_EXIT) {
        st.cinema = None;
        st.idle_t = now;
        // O gesto que tirou do cinema não vira atalho (a tecla L não troca de lente etc.).
        ui.ctx().input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(FLAG), false));
        return false;
    }
    if !settled {
        c.moved = 0.0;
    }
    if !focused {
        // Pausado: a parada não corre e nada pede quadro.
        c.t0 += dt;
        c.began += dt;
    } else {
        ui.ctx().request_repaint();
    }
    let (k, t0) = (c.k, c.t0);
    if now - t0 >= STEP {
        go(st, k + 1, now);
    } else if !reduced && focused {
        // Aproximação lenta (Ken Burns): ~2% por segundo.
        st.zoom_t = (st.zoom_t * (1.0 + 0.02 * dt as f32)).min(3.2);
    }
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(FLAG), true));
    true
}

/// Barras, título e progresso, por cima de tudo (inclusive do cabeçalho do app).
pub(super) fn overlay(ui: &egui::Ui, lib: &Library, st: &SkyState, now: f64) {
    let (Some(c), Some(graph)) = (st.cinema.as_ref(), st.graph.as_ref()) else { return };
    let Some((hub, members, name)) = graph.groups.get(c.k) else { return };
    let n = graph.groups.len();
    let screen = ui.ctx().content_rect();
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("sky_cinema")));
    let col = CONSTELLATION[c.k % CONSTELLATION.len()];

    // Barras de cinema: entram juntas, com ease-out.
    let bars = ease_out(((now - c.began) as f32 / BARS_IN).clamp(0.0, 1.0));
    let bh = (screen.height() * 0.095).max(64.0) * bars;
    let top = Rect::from_min_size(screen.min, vec2(screen.width(), bh));
    let bot = Rect::from_min_max(pos2(screen.left(), screen.bottom() - bh), screen.max);
    p.rect_filled(top, 0.0, Color32::BLACK);
    p.rect_filled(bot, 0.0, Color32::BLACK);
    // Sombra que desce das barras para o céu (o quadro não termina num corte seco).
    for (edge, dir) in [(top.bottom(), 1.0f32), (bot.top(), -1.0)] {
        let mut m = egui::Mesh::default();
        let (y0, y1) = (edge, edge + dir * 90.0 * bars);
        m.colored_vertex(pos2(screen.left(), y0), with_alpha(Color32::BLACK, 0.55 * bars));
        m.colored_vertex(pos2(screen.right(), y0), with_alpha(Color32::BLACK, 0.55 * bars));
        m.colored_vertex(pos2(screen.right(), y1), Color32::TRANSPARENT);
        m.colored_vertex(pos2(screen.left(), y1), Color32::TRANSPARENT);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(m);
    }

    // Barra de cima: rótulo e parada.
    let ty = top.center().y;
    p.text(pos2(screen.left() + 28.0, ty), Align2::LEFT_CENTER, "CÉU DO TETHYS · CINEMA", FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(FAINT, bars));
    p.text(pos2(screen.right() - 28.0, ty), Align2::RIGHT_CENTER, format!("{:02} / {:02}", c.k + 1, n), FontId::monospace(FS_LABEL), with_alpha(MUTED, bars));

    // Título: entra subindo 10 px depois que a câmera chega; sai antes da próxima parada.
    let e = (now - c.t0) as f32;
    let fin = ease_out(((e - 1.0) / 1.1).clamp(0.0, 1.0));
    let fout = 1.0 - ((e - (STEP as f32 - 1.3)) / 0.9).clamp(0.0, 1.0);
    let a = fin * fout;
    if a > 0.001 {
        let base_y = bot.top() - 38.0 + 10.0 * (1.0 - fin);
        let x = screen.left() + 56.0;
        let label = p.layout_no_wrap(format!("CONSTELAÇÃO {:02}", c.k + 1), FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(mix(col, STAR, 0.3), 0.9 * a));
        let title = p.layout_no_wrap(name.to_string(), FontId::new(46.0, theme::display()), with_alpha(STAR, a));
        let guide = lib.resonator(*hub).map(|r| loc(&r.name)).unwrap_or("—");
        let sub = p.layout_no_wrap(format!("✦ {guide}  ·  {}", super::plural(members.len(), "estrela", "estrelas")), FontId::proportional(FS_BODY), with_alpha(mix(col, STAR, 0.55), 0.95 * a));
        let names: Vec<&str> = members.iter().filter(|m| *m != hub).filter_map(|m| lib.resonator(*m)).map(|r| loc(&r.name)).take(6).collect();
        let list = p.layout_no_wrap(names.join("   "), FontId::proportional(FS_LABEL), with_alpha(MUTED, 0.85 * a));
        let y_list = base_y - list.size().y;
        let y_sub = y_list - 8.0 - sub.size().y;
        let y_title = y_sub - 4.0 - title.size().y;
        let y_label = y_title - 2.0 - label.size().y;
        // Fio na cor da constelação, crescendo da esquerda.
        p.line_segment([pos2(x, y_label - 10.0), pos2(x + 120.0 * fin, y_label - 10.0)], Stroke::new(1.5, with_alpha(col, 0.9 * a)));
        p.galley(pos2(x, y_label), label, STAR);
        p.galley(pos2(x - 2.0, y_title), title, STAR);
        p.galley(pos2(x, y_sub), sub, STAR);
        p.galley(pos2(x, y_list), list, STAR);
    }

    // Barra de baixo: um traço por constelação; o atual enche com o tempo da parada.
    let by = bot.center().y;
    let seg = ((screen.width() * 0.34) / n.max(1) as f32).clamp(6.0, 34.0);
    let gap = 5.0;
    let total = n as f32 * seg + (n as f32 - 1.0) * gap;
    let x0 = screen.right() - 28.0 - total;
    let prog = (e / STEP as f32).clamp(0.0, 1.0);
    for j in 0..n {
        let r = Rect::from_min_size(pos2(x0 + j as f32 * (seg + gap), by - 1.0), vec2(seg, 2.0));
        let cj = CONSTELLATION[j % CONSTELLATION.len()];
        let fill = if j < c.k { 1.0 } else if j == c.k { prog } else { 0.0 };
        p.rect_filled(r, 1.0, with_alpha(LINE_STRONG, 0.9 * bars));
        if fill > 0.0 {
            p.rect_filled(Rect::from_min_size(r.min, vec2(seg * fill, 2.0)), 1.0, with_alpha(mix(cj, STAR, 0.2), bars));
        }
    }
    // Aviso de saída nos primeiros segundos.
    let hint = 1.0 - (((now - c.began) as f32 - 3.5) / 0.8).clamp(0.0, 1.0);
    if hint > 0.0 {
        let txt = if c.auto { "O céu ficou parado e entrou em modo cinema · mexa o mouse ou aperte uma tecla para voltar" } else { "Mexa o mouse ou aperte uma tecla para sair" };
        p.text(pos2(screen.left() + 28.0, by), Align2::LEFT_CENTER, txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, hint * bars));
    }
}
