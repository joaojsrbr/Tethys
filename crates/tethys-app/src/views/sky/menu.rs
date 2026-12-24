//! O menu do Céu: filtros, giro, a opção da pessoa na estrela e o que se faz de vez em quando (passeio,
//! máquina do tempo, minijogos, compartilhar). O que se usa o tempo todo fica à vista, em `hud`.

use super::*;
use theme::icon;

const WIDE: f32 = 300.0;
/// Retângulo (temp) do botão que abre o menu: o clique nele não conta como clique fora.
pub(super) const BUTTON: &str = "sky_menu_open_btn";

/// Uma ação do menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Do {
    Layers,
    Details,
    Tour,
    Time,
    Replay,
    BigBang,
    Quiz,
    Orbit,
    Card,
    Link,
    Cinema,
    Keys,
}

struct Row {
    act: Do,
    icon: &'static str,
    label: &'static str,
    tip: &'static str,
    key: Option<&'static str>,
    on: bool,
}

/// O que cabe agora: cada linha só aparece onde faz alguma coisa. `None` separa os grupos.
fn rows(st: &SkyState, d: &feats::Data, compact: bool) -> Vec<Option<Row>> {
    let row = |act, icon, label, tip, key, on| Some(Row { act, icon, label, tip, key, on });
    let plain = !st.in_galaxy();
    let mut out = vec![];
    // Na tela larga, as camadas têm botão junto das lentes.
    if compact {
        out.push(row(Do::Layers, icon::EYE, "Camadas", "Ligar e desligar cada camada do céu", None, st.flips != 0));
    }
    out.push(row(Do::Details, icon::PANEL_LEFT_OPEN, "Detalhes", "Relações, times e materiais de quem está em cena", Some("M"), st.details));
    if plain {
        out.push(row(Do::Tour, icon::COMPASS, "Passeio guiado", "De constelação em constelação, seis segundos em cada", Some("T"), st.tour.is_some()));
        // Onde a régua já faz parte do arranjo, não há o que abrir.
        if !st.mode.dated() {
            out.push(row(Do::Time, icon::HISTORY, "Máquina do tempo", "Leva o céu para uma data: quem já tinha chegado, os banners abertos e a sua conta naquele dia", Some("P"), st.chrono.is_some()));
        }
        out.push(row(Do::BigBang, icon::PLAY, "Big Bang", "O jogo desde o primeiro banner, versão por versão, em vinte segundos", None, st.mode == Mode::Timeline && st.chrono.is_some_and(|c| c.playing)));
    }
    if !d.meteors.is_empty() {
        out.push(row(Do::Replay, icon::SPARKLES, "Reviver convocações", "Um meteoro por 5★ sua, na ordem em que vieram", None, st.feats.replay.is_some()));
    }
    out.push(None);
    out.push(row(Do::Quiz, icon::GAMEPAD, "Quem é essa estrela?", "Dez silhuetas para reconhecer", None, false));
    out.push(row(Do::Orbit, icon::ROTATE, "Pôr em órbita", "Estilingue em volta do buraco negro", None, false));
    out.push(None);
    out.push(row(Do::Card, icon::IMAGE, "Salvar como imagem", "O céu como está, sem os controles", None, false));
    // Endereço só existe na web.
    if cfg!(target_arch = "wasm32") {
        out.push(row(Do::Link, icon::LINK, "Copiar link", "Arranjo, lente e quem está em foco", None, false));
    }
    if !compact {
        if plain {
            out.push(row(Do::Cinema, icon::CLAPPERBOARD, "Cinema", "O céu sem controles. Começa sozinho depois de dois minutos parado", Some("C"), false));
        }
        out.push(row(Do::Keys, icon::KEYBOARD, "Atalhos no rodapé", "A lista inteira de teclas", Some("?"), st.hints_pin));
    }
    out
}

/// O menu, embaixo do botão dele. Clique fora ou Esc fecham.
pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, d: &feats::Data, area: Rect, now: f64) {
    let ctx = ui.ctx().clone();
    let k = ctx.animate_bool_with_time(egui::Id::unique("sky_menu_a"), st.menu_open, if theme::reduced(&ctx) { 0.0 } else { crate::motion::SETTLE });
    if k <= 0.0 {
        return;
    }
    let compact = theme::compact(&ctx);
    let edge = if compact { 12.0 } else { 16.0 };
    let top = area.top() + if compact { 54.0 } else { 56.0 };
    let tall_id = egui::Id::unique("sky_menu_h");
    let tall: f32 = ctx.data(|x| x.get_temp(tall_id)).unwrap_or(420.0);
    let room = area.bottom() - top - 12.0;
    let r = Rect::from_min_size(pos2(area.right() - edge - WIDE, top - 8.0 * (1.0 - ease_out(k))), vec2(WIDE, tall.min(room)));
    st.blocked.push(r);
    // Um clique no vão entre duas linhas não é um clique no céu.
    ui.interact(r, egui::Id::unique("sky_menu_body"), Sense::click_and_drag());
    let mut acted = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.multiply_opacity(ease_out(k));
        ui.painter().rect(r, R_PANEL, with_alpha(lens::night(), 0.96), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        let inner = egui::ScrollArea::vertical().id_salt("sky_menu").max_height(r.height()).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(WIDE - 24.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                filters(ui, cx, lib, st);
                rule(ui);
                figure(ui, st);
                if !compact {
                    setting(ui, "Mini-mapa", 30.0, |ui| {
                        switch(ui, &mut st.map_on);
                    });
                }
                if st.available(Layer::Orbits) {
                    setting(ui, "Giro das constelações", 30.0, |ui| orbit_speed_seg(ui, st));
                }
                rule(ui);
                for x in rows(st, d, compact) {
                    match x {
                        None => rule(ui),
                        Some(x) => {
                            if line(ui, &x, if compact { 40.0 } else { 32.0 }) {
                                acted = Some(x.act);
                            }
                        }
                    }
                }
            })
            .response
            .rect
            .height()
        });
        if (inner.inner - tall).abs() > 0.5 {
            ctx.data_mut(|x| x.insert_temp(tall_id, inner.inner));
            ctx.request_repaint();
        }
    });
    if let Some(a) = acted {
        run(&ctx, lib, st, area, a, now);
    }
    let button = ctx.data(|x| x.get_temp::<Rect>(egui::Id::unique(BUTTON))).unwrap_or(Rect::NOTHING);
    if st.menu_open && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !button.contains(q))) {
        st.menu_open = false;
    }
}

fn run(ctx: &egui::Context, lib: &Library, st: &mut SkyState, area: Rect, a: Do, now: f64) {
    // Os interruptores deixam o menu aberto; o resto acontece no céu, e o menu sai da frente.
    st.menu_open = a == Do::Keys;
    match a {
        Do::Layers => st.layers_open = true,
        Do::Details => st.details = !st.details,
        Do::Tour => toggle_tour(st, now),
        Do::Time => st.toggle_chrono(),
        Do::Replay => {
            st.look_through(Lens::Mine, now);
            st.feats.replay = if st.feats.replay.is_some() { None } else { Some(now) };
        }
        // Na Linha do tempo, tocando do começo (a régua para no primeiro dia que ela conhece).
        Do::BigBang if st.mode == Mode::Timeline && st.chrono.is_some_and(|c| c.playing) => st.go_today(),
        Do::BigBang => {
            st.switch_mode(Mode::Timeline, now);
            st.fit();
            st.chrono = Some(chrono::Chrono { t: 0.0, playing: true });
        }
        Do::Quiz => st.game = Some(games::Game::new(games::Kind::Quiz, area.right_top() + vec2(-40.0, 60.0), now, lib)),
        Do::Orbit => st.game = Some(games::Game::new(games::Kind::Orbit, area.right_top() + vec2(-40.0, 60.0), now, lib)),
        Do::Card => st.feats.poster = Some((now, false)),
        Do::Link => {
            ctx.copy_text(link::url(st));
            st.feats.toast = Some(("Link do céu copiado".into(), now));
        }
        Do::Cinema => cinema::start(st, now, false),
        Do::Keys => st.hints_pin = !st.hints_pin,
    }
}

/// Passeio guiado: começa pela maior constelação, ou para.
pub(super) fn toggle_tour(st: &mut SkyState, now: f64) {
    if st.tour.is_some() {
        st.tour = None;
    } else {
        tour_go(st, 0, now);
    }
}

fn rule(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, LINE));
}

/// Elementos e raridade à vista, e o que está apagado.
fn filters(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Mostrar").size(FS_CONTROL).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if (!st.hidden.is_empty() || st.rarity != 0) && ui.add(egui::Button::new(RichText::new("Limpar").size(FS_LABEL).color(STAR)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                clear(st);
            }
        });
    });
    element_tray(ui, cx, lib, st);
    rarity_tray(ui, st);
}

pub(super) fn clear(st: &mut SkyState) {
    st.hidden.clear();
    st.rarity = 0;
}

/// Uma opção: o nome à esquerda e o controle à direita.
fn setting(ui: &mut egui::Ui, label: &str, h: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(h);
        ui.label(RichText::new(label).size(FS_CONTROL).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

/// A pessoa em foco sai de dentro da estrela dela, ou fica no retrato pequeno.
fn figure(ui: &mut egui::Ui, st: &mut SkyState) {
    setting(ui, "Personagem na estrela", 30.0, |ui| {
        switch(ui, &mut st.cast.on);
    });
    let what = if st.cast.on { "Quem está em foco sai de dentro do próprio aro." } else { "Quem está em foco fica no retrato pequeno, parado." };
    ui.label(RichText::new(what).size(FS_LABEL).color(MUTED));
}

/// Uma linha do menu: ícone, nome e a tecla. A linha inteira é o botão.
fn line(ui: &mut egui::Ui, x: &Row, h: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, x.on, x.label));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), x.on, crate::motion::QUICK);
    let p = ui.painter();
    p.rect_filled(r.expand2(vec2(4.0, 0.0)), 8.0, with_alpha(STAR, 0.06 * hov + 0.07 * on));
    theme::paint_icon(p, pos2(r.left() + 10.0, r.center().y), x.icon, 15.0, mix(MUTED, STAR, hov.max(on)));
    p.text(pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, x.label, FontId::proportional(FS_CONTROL), mix(TEXT, STAR, hov.max(on)));
    if let Some(key) = x.key.filter(|_| h < 36.0) {
        kbd(p, pos2(r.right() - 2.0, r.center().y), key, 1.0, Align2::RIGHT_CENTER);
    }
    crate::motion::focus_ring(ui, &resp, r.expand2(vec2(4.0, 0.0)), 8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action_tip(resp, x.tip, None).clicked()
}
