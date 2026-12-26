//! As camadas, uma a uma. A lente liga um conjunto delas de uma vez; aqui se liga e desliga cada uma,
//! por cima da lente. O que foi trocado à mão fica em `SkyState::flips` (um bit por camada).
//!
//! Constelações não está aqui: ela é o próprio desenho do Céu, e quem escolhe é o seletor de cima
//! (Constelações · Galáxia). Nesse desenho ela está sempre ligada.

use super::*;

/// As que são o próprio Céu, e não de uma lente: a escolha nelas atravessa a troca de lente.
const SKY: [Layer; 3] = [Layer::Ambience, Layer::BlackHole, Layer::Orbits];
/// As que valem para o céu todo.
const ALL_SKY: [Layer; 10] =
    [Layer::Orbits, Layer::BlackHole, Layer::Ambience, Layer::Synergy, Layer::Horizon, Layer::Trend, Layer::Fog, Layer::Meteors, Layer::Favorites, Layer::Mine];
/// As que ligam alguém em foco aos outros (o cinturão liga materiais a quem os gasta).
const OF_STAR: [Layer; 6] = [Layer::Team, Layer::Calls, Layer::Weapons, Layer::Builds, Layer::Farm, Layer::Belt];

pub(super) const fn bit(l: Layer) -> u32 {
    1 << l as u32
}

/// Liga ou desliga uma camada, por cima da lente.
pub(super) fn set(st: &mut SkyState, l: Layer, on: bool) {
    if st.on(l) != on {
        st.flips ^= bit(l);
    }
}

/// O que a troca de lente não desfaz.
pub(super) fn kept(flips: u32) -> u32 {
    flips & SKY.iter().map(|l| bit(*l)).sum::<u32>()
}

/// As trocas guardadas por uma versão em que Constelações se desligava: ela volta a aparecer.
pub(super) fn known(flips: u32) -> u32 {
    flips & !bit(Layer::Constellations)
}

/// Um conjunto qualquer de camadas, como lente mais o que difere dela.
pub(super) fn split(on: impl Fn(Layer) -> bool) -> (Lens, u32) {
    let lens = Lens::from_layers(&on);
    (lens, flips_from(lens, on))
}

/// O que se troca numa lente para ela mostrar exatamente `on`.
pub(super) fn flips_from(lens: Lens, on: impl Fn(Layer) -> bool) -> u32 {
    known(Layer::ALL.into_iter().filter(|l| on(*l) != lens.shows(*l)).map(bit).sum())
}

impl Layer {
    pub fn label(self) -> &'static str {
        match self {
            Layer::Synergy => "Sinergia",
            Layer::Constellations => "Constelações",
            Layer::Ambience => "Céu vivo",
            Layer::BlackHole => "Buraco negro",
            Layer::Orbits => "Órbitas",
            Layer::Meteors => "Meteoros",
            Layer::Horizon => "Banners",
            Layer::Fog => "Névoa",
            Layer::Belt => "Cinturão",
            Layer::Trend => "Em alta",
            Layer::Team => "Equipe",
            Layer::Calls => "Outros times",
            Layer::Weapons => "Armas",
            Layer::Farm => "Farm em comum",
            Layer::Favorites => "Favoritos",
            Layer::Mine => "Meus times",
            Layer::Builds => "Mesma build",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Layer::Synergy => "A teia de quem aparece junto nos mesmos guias. O tamanho de cada estrela passa a ser o quanto ela liga as outras.",
            Layer::Constellations => "As regiões e casas do jogo como constelações, com o traço, a névoa e o nome. Clique no nome para ir até lá.",
            Layer::Ambience => "Quem tem novidade cintila. Com o céu parado, uma estrela cadente cai em alguém e diz por quê: primeiro as novidades, depois quem guia cada constelação. A aurora tem a cor de quem está em banner.",
            Layer::BlackHole => "O centro engole o que você arrasta até ele: a constelação inteira ou, com Ctrl, só a estrela. Clique num ponto do disco para devolver.",
            Layer::Orbits => "O céu gira devagar em volta do centro. Desligue para ele ficar parado.",
            Layer::Meteors => "As suas 5★ do histórico de convocações: um anel por cópia, com uma rachadura se alguma veio depois de um 50/50 perdido.",
            Layer::Horizon => "Halo em quem está em banner agora, anel tracejado em quem já tem banner marcado.",
            Layer::Fog => "Névoa sobre quem você ainda não tem (histórico de convocações, Rover e o que você marcou na Oficina).",
            Layer::Belt => "Os materiais dos seus planos de farm em volta do céu, com um fio até quem os gasta.",
            Layer::Trend => "Quem ganhou ou perdeu guias com time desde o último sync. Precisa de dois syncs guardados.",
            Layer::Team => "Os dois times dos guias oficiais de quem está em foco. Tracejado: as alternativas de cada vaga.",
            Layer::Calls => "Os times de outros Resonators em que essa pessoa entra.",
            Layer::Weapons => "As armas que o jogo recomenda, em volta da estrela, e quem tem recomendação em comum.",
            Layer::Farm => "Quem gasta os mesmos materiais de ascensão e de habilidades.",
            Layer::Favorites => "Um coração junto dos seus favoritos.",
            Layer::Mine => "Os times que você montou na Oficina: linha cheia entre quem você tem, tracejada até quem falta.",
            Layer::Builds => "Quem usa o mesmo Echo principal ou a mesma sonata de 5 peças no guia.",
        }
    }
}

/// Por que a camada não vale no arranjo de agora.
fn unavailable(st: &SkyState) -> &'static str {
    match st.mode {
        _ if st.in_galaxy() => "Na Galáxia, escolher alguém já acende os fios até quem joga junto.",
        Mode::Elements => "Em Elementos os grupos já são os elementos.",
        Mode::Summit => "Em Convocações a posição já diz quando cada estrela veio e quanto custou.",
        _ => "Na Linha do tempo a posição das estrelas já é a ordem de chegada.",
    }
}

/// Quantas relações quem está em foco tem em cada camada. A conta só se refaz quando o foco muda.
fn counts(ctx: &egui::Context, cx: &Ctx, lib: &Library, st: &SkyState) -> [usize; N_LAYERS] {
    let mut n = [0; N_LAYERS];
    let Some(id) = st.sel else { return n };
    let key = egui::Id::unique("sky_layer_counts");
    if let Some(kept) = ctx.data(|d| d.get_temp::<(u32, [usize; N_LAYERS])>(key)).filter(|x| x.0 == id) {
        return kept.1;
    }
    let rel = relations(cx.store, lib, id);
    n[Layer::Team as usize] = rel.team.len() + rel.team2.iter().filter(|m| !rel.team.iter().any(|t| t.0 == **m)).count();
    n[Layer::Calls as usize] = rel.calls.len();
    n[Layer::Weapons as usize] = rel.weapons.len();
    n[Layer::Builds as usize] = rel.builds.len();
    n[Layer::Farm as usize] = rel.farm.len();
    ctx.data_mut(|d| d.insert_temp(key, (id, n)));
    n
}

const BUTTON: &str = "sky_layers_btn";

/// O botão, no desenho das lentes. O número é quantas camadas estão à vista.
pub(super) fn button(ui: &mut egui::Ui, st: &mut SkyState, h: f32) {
    let on = ALL_SKY.iter().chain(&OF_STAR).filter(|l| st.on(**l)).count();
    let p = ui.painter().clone();
    let name = p.layout_no_wrap("Camadas".to_owned(), FontId::proportional(FS_LABEL + 1.0), STAR);
    let num = p.layout_no_wrap(on.to_string(), FontId::monospace(FS_LABEL), STAR);
    let (r, resp) = ui.allocate_exact_size(vec2(name.size().x + num.size().x + 50.0, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, st.layers_open, "Camadas"));
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(BUTTON), r));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), st.layers_open, crate::motion::SETTLE);
    let lit = hov.max(k);
    p.rect(r, h / 2.0, with_alpha(mix(lens::night(), CONTROL, lit), 0.86), Stroke::new(1.0, mix(LINE, LINE_STRONG, lit)), egui::StrokeKind::Inside);
    let ink = mix(mix(MUTED, TEXT, hov), STAR, k);
    theme::paint_icon(&p, pos2(r.left() + 17.0, r.center().y), theme::icon::EYE, 15.0, ink);
    let nx = r.left() + 29.0 + name.size().x + 7.0;
    p.galley_with_override_text_color(pos2(r.left() + 29.0, r.center().y - name.size().y / 2.0), name, ink);
    // O que foi trocado à mão aparece no número, na cor da lente.
    p.galley_with_override_text_color(pos2(nx, r.center().y - num.size().y / 2.0), num, if st.flips != 0 { st.lens.color() } else { FAINT });
    crate::motion::focus_ring(ui, &resp, r, (h / 2.0) as u8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if action_tip(resp, "Ligar e desligar cada camada do céu", Some("V")).clicked() {
        st.layers_open = !st.layers_open;
    }
}

/// O painel das camadas, embaixo dos botões. Clique fora ou Esc fecham.
pub(super) fn tray(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, area: Rect, top: f32) {
    let ctx = ui.ctx().clone();
    let k = ctx.animate_bool_with_time(egui::Id::unique("sky_layers_a"), st.layers_open, if theme::reduced(&ctx) { 0.0 } else { crate::motion::SETTLE });
    if k <= 0.0 {
        return;
    }
    let e = ease_out(k);
    let edge = if theme::compact(&ctx) { 12.0 } else { 16.0 };
    let wide = 480.0_f32.min(area.width() - 2.0 * edge);
    let n = counts(&ctx, cx, lib, st);
    let tall_id = egui::Id::unique("sky_layers_h");
    let tall: f32 = ctx.data(|x| x.get_temp(tall_id)).unwrap_or(260.0);
    let r = Rect::from_min_size(pos2(area.left() + edge, top - 8.0 * (1.0 - e)), vec2(wide, tall));
    st.blocked.push(r);
    ui.interact(r, egui::Id::unique("sky_layers_body"), Sense::click_and_drag());
    let mut turned = None;
    let used = ui
        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.multiply_opacity(e);
            ui.painter().rect(r, R_PANEL, with_alpha(lens::night(), 0.96), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
            egui::Frame::new()
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(wide - 28.0);
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let who = st.sel.and_then(|id| lib.resonator(id)).map(|r| loc(&r.name).to_owned());
                    let of = who.map_or("De quem está em foco (escolha uma estrela)".to_owned(), |w| format!("De {w}"));
                    for (title, layers) in [("O céu todo".to_owned(), &ALL_SKY[..]), (of, &OF_STAR[..])] {
                        ui.label(RichText::new(title).size(FS_LABEL).color(MUTED));
                        ui.horizontal_wrapped(|ui| {
                            for l in layers {
                                if chip(ui, st, *l, n[*l as usize]) {
                                    turned = Some(*l);
                                }
                            }
                        });
                        if layers.contains(&Layer::Orbits) && st.available(Layer::Orbits) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Giro do céu").size(FS_LABEL + 1.0).color(TEXT));
                                ui.add_space(4.0);
                                orbit_seg(ui, st);
                            });
                        }
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        let what = match (st.flips, st.lens) {
                            (0, Lens::None) => "Sem lente: só o próprio céu.".to_owned(),
                            (0, l) => format!("É o conjunto da lente {}.", l.label()),
                            (_, Lens::None) => "Escolhidas por você.".to_owned(),
                            (_, l) => format!("Lente {}, com trocas suas.", l.label()),
                        };
                        ui.label(RichText::new(what).size(FS_LABEL).color(MUTED));
                        if st.flips != 0 && ui.add(egui::Button::new(RichText::new("Desfazer trocas").size(FS_LABEL).color(STAR)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            st.flips = 0;
                        }
                    });
                })
                .response
                .rect
                .height()
        })
        .inner;
    if (used - tall).abs() > 0.5 {
        ctx.data_mut(|x| x.insert_temp(tall_id, used));
        ctx.request_repaint();
    }
    if let Some(l) = turned {
        st.flips ^= bit(l);
    }
    let button = ctx.data(|x| x.get_temp::<Rect>(egui::Id::unique(BUTTON))).unwrap_or(Rect::NOTHING);
    if st.layers_open && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !button.contains(q))) {
        st.layers_open = false;
    }
}

/// Uma camada: o ponto na cor dela, o nome e quantas relações há. Devolve se foi clicada.
fn chip(ui: &mut egui::Ui, st: &SkyState, l: Layer, n: usize) -> bool {
    let (ok, on, c) = (st.available(l), st.on(l), l.color());
    let h = if theme::compact(ui.ctx()) { 36.0 } else { 28.0 };
    let name = ui.painter().layout_no_wrap(l.label().to_owned(), FontId::proportional(FS_LABEL + 1.0), STAR);
    let num = (n > 0 && ok).then(|| ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL), STAR));
    let w = name.size().x + 34.0 + num.as_ref().map_or(0.0, |g| g.size().x + 7.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), if ok { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ok, on, l.label()));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && ok, crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
    let p = ui.painter();
    let a = if ok { 1.0 } else { 0.4 };
    p.rect(r, h / 2.0, with_alpha(mix(mix(lens::night(), CONTROL, 0.35 + 0.65 * hov), c, 0.18 * k), a), Stroke::new(1.0, mix(LINE, with_alpha(c, 0.7), k.max(0.25 * hov))), egui::StrokeKind::Inside);
    let dot = pos2(r.left() + 14.0, r.center().y);
    p.circle_stroke(dot, 3.5, Stroke::new(1.0, with_alpha(c, (0.35 + 0.65 * k) * a)));
    p.circle_filled(dot, 3.5 * k, with_alpha(c, a));
    let ink = with_alpha(mix(mix(MUTED, TEXT, hov), STAR, k), a);
    let x = r.left() + 23.0;
    let nx = x + name.size().x + 7.0;
    p.galley_with_override_text_color(pos2(x, r.center().y - name.size().y / 2.0), name, ink);
    if let Some(g) = num {
        p.galley_with_override_text_color(pos2(nx, r.center().y - g.size().y / 2.0), g, mix(FAINT, c, k));
    }
    crate::motion::focus_ring(ui, &resp, r, (h / 2.0) as u8);
    if resp.hovered() && ok {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let body = if ok { l.hint().to_owned() } else { format!("{} {}", l.hint(), unavailable(st)) };
    let does = match (ok, on) {
        (false, _) => "Não vale neste arranjo",
        (_, true) => "Clique para desligar",
        (_, false) => "Clique para ligar",
    };
    rich_tip(resp, None, l.label(), &body, Some(does)).clicked() && ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_camada_tem_um_botao_menos_o_desenho_do_ceu() {
        let mut all: Vec<usize> = ALL_SKY.iter().chain(&OF_STAR).map(|l| *l as usize).collect();
        all.sort_unstable();
        assert_eq!(all, (0..N_LAYERS).filter(|l| *l != Layer::Constellations as usize).collect::<Vec<_>>());
    }

    #[test]
    fn constelacoes_se_escolhe_so_no_seletor() {
        // Um link ou uma preferência de antes, com ela desligada.
        let (lens, flips) = split(|l| l == Layer::Synergy);
        assert!(SkyState { lens, flips, ..Default::default() }.on(Layer::Constellations));
        assert_eq!(known(bit(Layer::Constellations) | bit(Layer::Fog)), bit(Layer::Fog));
        // Na Galáxia e nos outros arranjos ela não existe.
        for mode in [Mode::Timeline, Mode::Elements, Mode::Summit] {
            assert!(!SkyState { mode, ..Default::default() }.on(Layer::Constellations));
        }
    }

    #[test]
    fn um_conjunto_antigo_volta_igual() {
        let want = [Layer::Synergy, Layer::Constellations, Layer::Team, Layer::Horizon, Layer::Meteors];
        let on = |l: Layer| want.contains(&l);
        let (lens, flips) = split(on);
        let st = SkyState { lens, flips, ..Default::default() };
        for l in Layer::ALL {
            assert_eq!(st.on(l), on(l), "{l:?}");
        }
    }

    #[test]
    fn trocar_de_lente_so_guarda_o_que_e_do_ceu() {
        let mut st = SkyState { lens: Lens::Times, flips: bit(Layer::Orbits) | bit(Layer::Horizon), ..Default::default() };
        assert!(!st.on(Layer::Orbits) && st.on(Layer::Horizon) && st.on(Layer::Team));
        st.look_through(Lens::Mine, 0.0);
        assert!(!st.on(Layer::Orbits), "o céu parado continua parado");
        assert!(!st.on(Layer::Horizon) && st.on(Layer::Fog), "o resto é o conjunto da lente nova");
    }
}
