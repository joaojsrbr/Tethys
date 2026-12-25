//! Controles flutuantes do Céu, soltos sobre as estrelas: os arranjos, as lentes com a resposta delas, a
//! busca, o zoom e as bandejas de elemento e raridade (que moram no menu, ver `menu`).
//!
//! Depois de uns segundos com o mouse parado, o que não é preciso o tempo todo se apaga; qualquer
//! movimento traz de volta.

use super::*;

/// Quanto os controles estão à vista (0–1), para quem os desenha fora do Céu.
const CHROME: &str = "sky_chrome_k";
/// Segundos de mouse parado até os controles se apagarem.
const QUIET: f64 = 4.0;

pub fn chrome(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(egui::Id::unique(CHROME))).unwrap_or(1.0)
}

/// Anda o apagar dos controles. Só com mouse: no toque não há o que os traga de volta sem agir no céu.
pub(super) fn quiet(ui: &egui::Ui, st: &SkyState, area: Rect, now: f64) -> f32 {
    let ctx = ui.ctx();
    let mouse = ui.input(|i| i.pointer.hover_pos().filter(|_| !i.any_touches()));
    let busy = theme::compact(ctx)
        || st.menu_open
        || st.layers_open
        || st.details
        || st.sugg_open
        || !st.query.is_empty()
        || st.past().is_some()
        || st.tour.is_some()
        || st.game.is_some()
        || st.astro.is_some()
        || st.legend_open
        || st.hints_pin
        || st.feats.well_open
        || st.feats.compare.is_some()
        || st.feats.picking.is_some()
        || ui.memory(|m| m.focused().is_some())
        || mouse.is_none_or(|q| !area.contains(q) || st.blocked.iter().any(|b| b.contains(q)));
    // Descansando, nada fica à vista.
    let rest = st.rest.is_some();
    let left = if rest { 0.0 } else { QUIET - (now - st.idle_t) };
    let busy = busy && !rest;
    if !busy && left > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left + 0.02));
    }
    let k = ctx.animate_bool_with_time(egui::Id::unique("sky_quiet"), busy || left > 0.0, if theme::reduced(ctx) { 0.0 } else { 0.4 });
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(CHROME), k));
    k
}

/// Os botões de cima, a busca e a resposta da lente. `k` = quanto o que se apaga está à vista. Devolve
/// onde eles terminam, para os painéis começarem embaixo.
#[allow(clippy::too_many_arguments)]
pub(super) fn hud(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, fd: &Arc<feats::Data>, area: Rect, matches: &[u32], k: f32, now: f64) -> f32 {
    let compact = theme::compact(ui.ctx());
    let (edge, h) = if compact { (12.0, 36.0) } else { (16.0, 32.0) };
    let mut at = area.min + vec2(edge, if compact { 10.0 } else { 14.0 });
    let wide = area.width() - 2.0 * edge;
    let pad = if !compact { 22.0 } else if area.width() < 350.0 { 8.0 } else { 14.0 };
    let row = |ui: &mut egui::Ui, at: Pos2, k: f32, add: &mut dyn FnMut(&mut egui::Ui)| -> Rect {
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(wide, h))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.multiply_opacity(k);
            ui.spacing_mut().item_spacing.x = 6.0;
            add(ui);
            ui.min_rect()
        })
        .inner
    };

    // --- A busca e o menu, à direita ---
    let right = tools(ui, cx, lib, st, area, matches, edge, h, now);
    st.blocked.push(right);

    // --- Os arranjos ---
    if !(compact && st.search_open) {
        let labels: Vec<&str> = Mode::ALL.iter().map(|m| if compact { m.short_label() } else { m.label() }).collect();
        let cur = Mode::ALL.iter().position(|m| *m == st.mode).unwrap_or(0);
        let r = row(ui, at, 1.0, &mut |ui| {
            if let Some(i) = segmented(ui, "Arranjo do céu", &labels, cur, &Mode::ALL.map(|m| m.hint()), &["Tecla 1", "Tecla 2", "Tecla 3", "Tecla 4"], pad) {
                st.switch_mode(Mode::ALL[i], now);
            }
        });
        st.blocked.push(r);
    }

    // --- O desenho do Céu, as lentes e o filtro ligado ---
    at.y += h + 8.0;
    // Dentro do sistema de alguém não há o que filtrar: no lugar delas, a volta.
    let away = st.sys.w;
    if away >= 0.5 {
        let r = row(ui, at, (away - 0.5) * 2.0, &mut |ui| {
            if back_chip(ui, h) {
                st.surface();
            }
        });
        st.blocked.push(r);
        return at.y + h;
    }
    let k = k * (1.0 - away * 2.0);
    let r = row(ui, at, k, &mut |ui| {
        // As mesmas estrelas, lidas por origem ou por peso.
        if st.mode == Mode::Synergy {
            let tips = [
                "Cada estrela na constelação da sua região ou casa. A gravidade move a constelação inteira.",
                "Todas em volta do buraco negro, em anéis de Fibonacci: quem mais pesa na lente fica mais perto do centro.",
            ];
            if let Some(i) = segmented(ui, "Desenho do Céu", &["Constelações", "Galáxia"], st.in_galaxy() as usize, &tips, &["Tecla O", "Tecla O"], pad) {
                st.galaxy = i == 1;
            }
            ui.add_space(if compact { 0.0 } else { 6.0 });
        }
        for l in Lens::CHIPS {
            if lens_chip(ui, l, st.lens == l, h, compact) {
                st.look_through(if st.lens == l { Lens::None } else { l }, now);
            }
        }
        // No celular ele mora no menu: a linha não tem onde pôr mais um.
        if !compact {
            layers::button(ui, st, h);
        }
        if let Some(what) = filter_text(lib, st).filter(|_| !compact) {
            if filter_chip(ui, &what, h) {
                menu::clear(st);
            }
        }
    });
    st.blocked.push(r);
    at.y += h + 9.0;

    // --- A resposta (a bandeja de camadas abre em cima dela) ---
    if st.layers_open {
        return at.y;
    }
    let line = lens::line(ui, cx, lib, st, fd, at, if compact { wide } else { (area.width() * 0.5).min(680.0) }, k, now);
    st.blocked.extend(line);
    line.map_or(at.y, |r| r.bottom())
}

/// De dentro do sistema de alguém, a volta para o céu de antes.
fn back_chip(ui: &mut egui::Ui, h: f32) -> bool {
    let g = ui.painter().layout_no_wrap("Voltar ao céu".to_owned(), FontId::proportional(FS_LABEL + 1.0), TEXT);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 44.0, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Voltar ao céu"));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let (p, ink) = (ui.painter(), mix(TEXT, STAR, hov));
    p.rect(r, h / 2.0, with_alpha(mix(lens::night(), CONTROL, hov), 0.86), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    theme::paint_icon(p, pos2(r.left() + 18.0 - 2.0 * hov, r.center().y), theme::icon::ARROW_LEFT, 15.0, ink);
    p.galley_with_override_text_color(pos2(r.left() + 31.0, r.center().y - g.size().y / 2.0), g, ink);
    crate::motion::focus_ring(ui, &resp, r, (h / 2.0) as u8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action_tip(resp, "Voltar para onde você estava no mapa", Some("Esc")).clicked()
}

/// A lente: ícone e nome (só o ícone no celular). Ligada, leva a cor dela.
fn lens_chip(ui: &mut egui::Ui, l: Lens, on: bool, h: f32, compact: bool) -> bool {
    let font = FontId::proportional(FS_LABEL + 1.0);
    let name = ui.painter().layout_no_wrap(l.label().to_owned(), font, STAR);
    let w = if compact { h } else { name.size().x + 40.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, l.label()));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let c = l.color();
    let p = ui.painter();
    p.rect(r, h / 2.0, with_alpha(mix(mix(lens::night(), CONTROL, hov), c, 0.20 * k), 0.86), Stroke::new(1.0, mix(LINE, with_alpha(c, 0.75), k.max(0.25 * hov))), egui::StrokeKind::Inside);
    let ink = mix(mix(MUTED, TEXT, hov), STAR, k);
    let ix = if compact { r.center().x } else { r.left() + 17.0 };
    theme::paint_icon(p, pos2(ix, r.center().y), l.icon(), 15.0, mix(ink, c, 0.7 * k));
    if !compact {
        p.galley_with_override_text_color(pos2(r.left() + 29.0, r.center().y - name.size().y / 2.0), name, ink);
    }
    crate::motion::focus_ring(ui, &resp, r, (h / 2.0) as u8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    rich_tip(resp, Some(l.label()), l.question(), l.draws(), Some(if on { "Clique para o céu sem lente · L troca" } else { "Tecla L" })).clicked()
}

/// O que o filtro deixa à vista, em poucas palavras. `None` = nada apagado.
pub(super) fn filter_text(lib: &Library, st: &SkyState) -> Option<String> {
    let shown: Vec<&str> = lib.elements.iter().filter(|e| !st.hidden.contains(&e.id)).map(|e| loc(&e.name)).collect();
    let hidden = lib.elements.len() - shown.len();
    let el = match (hidden, shown.len()) {
        (0, _) => None,
        (_, 0) => Some("nenhum elemento".to_owned()),
        (_, 1 | 2) => Some(shown.join(" e ")),
        (n, _) => Some(format!("sem {}", plural(n, "elemento", "elementos"))),
    };
    let rar = (st.rarity != 0).then(|| format!("{}★", st.rarity));
    let parts: Vec<String> = el.into_iter().chain(rar).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Um filtro ligado nunca fica escondido no menu: ele aparece aqui, e o clique o limpa.
fn filter_chip(ui: &mut egui::Ui, what: &str, h: f32) -> bool {
    let g = ui.painter().layout_no_wrap(what.to_owned(), FontId::proportional(FS_LABEL + 1.0), STAR);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 56.0, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Limpar filtro: {what}")));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, h / 2.0, with_alpha(mix(lens::night(), CONTROL, hov), 0.86), Stroke::new(1.0, mix(LINE_STRONG, STAR, 0.3 * hov)), egui::StrokeKind::Inside);
    theme::paint_icon(p, pos2(r.left() + 16.0, r.center().y), theme::icon::FILTER, 13.0, MUTED);
    p.galley(pos2(r.left() + 28.0, r.center().y - g.size().y / 2.0), g, STAR);
    theme::paint_icon(p, pos2(r.right() - 15.0, r.center().y), theme::icon::X, 13.0, mix(MUTED, STAR, hov));
    crate::motion::focus_ring(ui, &resp, r, (h / 2.0) as u8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action_tip(resp, "Mostrar todas de novo", None).clicked()
}

/// Botão redondo com um ícone. `dot` = há algo ligado lá dentro que não se vê daqui.
#[allow(clippy::too_many_arguments)]
fn round(ui: &egui::Ui, id: &str, r: Rect, glyph: &str, label: &str, key: Option<&str>, on: bool, dot: bool) -> bool {
    let resp = ui.interact(r, egui::Id::unique(id), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, r.height() / 2.0, with_alpha(mix(lens::night(), CONTROL, hov.max(k)), 0.86), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov.max(k))), egui::StrokeKind::Inside);
    theme::paint_icon(p, r.center(), glyph, 16.0, mix(MUTED, STAR, hov.max(k)));
    if dot {
        p.circle_filled(r.right_top() + vec2(-5.0, 5.0), 3.5, SIGNAL);
    }
    crate::motion::focus_ring(ui, &resp, r, (r.height() / 2.0) as u8);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action_tip(resp, label, key).clicked()
}

/// A busca e o botão do menu, no canto de cima. No celular a busca é um ícone, que abre o campo na
/// largura toda.
#[allow(clippy::too_many_arguments)]
fn tools(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, matches: &[u32], edge: f32, h: f32, now: f64) -> Rect {
    let compact = theme::compact(ui.ctx());
    let y = area.top() + if compact { 10.0 } else { 14.0 };
    let menu = Rect::from_min_size(pos2(area.right() - edge - h, y), Vec2::splat(h));
    let slash = st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::Slash)) && ui.memory(|m| m.focused().is_none());
    st.search_open &= compact;
    let filtered = !st.hidden.is_empty() || st.rarity != 0;
    if round(ui, "sky_menu_open", menu, theme::icon::SLIDERS, "Opções do céu", None, st.menu_open, filtered && compact) {
        st.menu_open = !st.menu_open;
    }
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(menu::BUTTON), menu));
    let mut focus = slash;
    if compact && !st.search_open {
        let r = Rect::from_min_size(pos2(menu.left() - 6.0 - h, y), Vec2::splat(h));
        if round(ui, "sky_search_open", r, theme::icon::SEARCH, "Achar no céu", Some("/"), !st.query.is_empty(), !st.query.is_empty()) || slash {
            st.search_open = true;
            st.menu_open = false;
            focus = true;
            ui.ctx().request_repaint();
        }
        if !st.search_open {
            return r.union(menu);
        }
    }
    let left = if compact { area.left() + edge } else { menu.left() - 6.0 - 262.0 };
    let r = Rect::from_min_max(pos2(left, y), pos2(menu.left() - 6.0, y + h));
    field(ui, cx, lib, st, r, matches, focus, now);
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("sky_search_rect"), r.union(menu)));
    r.union(menu)
}

/// O campo da busca do céu. Não é a do app (barra de título, Ctrl+K): esta leva a câmera até a estrela.
#[allow(clippy::too_many_arguments)]
fn field(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, r: Rect, matches: &[u32], focus: bool, now: f64) {
    let compact = theme::compact(ui.ctx());
    let id = egui::Id::unique("sky_search");
    let live = ui.memory(|m| m.has_focus(id));
    let hov = ui.ctx().animate_bool_with_time(id.with("live"), live, crate::motion::QUICK);
    let p = ui.painter().clone();
    p.rect(r, r.height() / 2.0, with_alpha(lens::night(), 0.86), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    theme::paint_icon(&p, pos2(r.left() + 17.0, r.center().y), theme::icon::SEARCH, 14.0, mix(MUTED, STAR, hov));
    // À direita do texto: quantas achou e o ×.
    let mut end = r.right() - 14.0;
    if !st.query.is_empty() || st.search_open {
        let x = Rect::from_center_size(pos2(r.right() - r.height() / 2.0, r.center().y), Vec2::splat(r.height() - 4.0));
        let resp = ui.interact(x, id.with("x"), Sense::click());
        theme::paint_icon(&p, x.center(), theme::icon::X, 14.0, if resp.hovered() { STAR } else { MUTED });
        if action_tip(resp, "Limpar a busca", Some("Esc")).clicked() {
            st.query.clear();
            st.search_open = false;
            st.sugg_open = false;
        }
        end = x.left() - 2.0;
        if !st.query.is_empty() {
            let n = p.text(pos2(end, r.center().y), Align2::RIGHT_CENTER, matches.len().to_string(), FontId::monospace(FS_LABEL), if matches.is_empty() { LAMENT } else { SIGNAL });
            end = n.left() - 8.0;
        }
    }
    let before = st.query.clone();
    let slot = Rect::from_min_max(pos2(r.left() + 32.0, r.top()), pos2(end.max(r.left() + 60.0), r.bottom()));
    let hint = if compact { "Estrela, região ou 5★" } else { "Achar no céu  ( / )" };
    let edit = egui::TextEdit::singleline(&mut st.query).id(id).hint_text(hint).frame(egui::Frame::NONE).align(Align2::LEFT_CENTER).desired_width(slot.width());
    let search = ui.put(slot, edit);
    if focus {
        search.request_focus();
    }
    if st.query != before {
        st.sugg = 0;
    }
    if search.has_focus() {
        st.sugg_open = true;
        // Setas: percorrem as sugestões e a câmera passeia até cada uma (prévia).
        let (down, up) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
        let list = suggestions(cx, lib, st, matches);
        if !list.is_empty() && (down || up) {
            let n = list.len();
            st.sugg = if down { (st.sugg + 1) % n } else { (st.sugg + n - 1) % n };
            st.fly = list.get(st.sugg).copied();
        }
    }
    // Enter: a sugestão marcada ganha foco e a câmera vai até ela; Shift+Enter abre a ficha direto.
    if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let list = suggestions(cx, lib, st, matches);
        if let Some(id) = list.get(st.sugg.min(list.len().saturating_sub(1))).copied() {
            if ui.input(|i| i.modifiers.shift) {
                open_sheet(st, cx, id, now);
            } else {
                st.select(Some(id), now);
                st.fly = Some(id);
            }
        }
        st.sugg_open = false;
        st.search_open = false;
    }
}

/// O que a busca sugere: com o campo vazio, os vistos por último; senão, os resultados.
pub(super) fn suggestions(cx: &Ctx, lib: &Library, st: &SkyState, matches: &[u32]) -> Vec<u32> {
    let src: Vec<u32> = if st.query.trim().is_empty() { cx.recent.to_vec() } else { matches.to_vec() };
    src.into_iter().filter(|id| lib.resonator(*id).is_some()).take(7).collect()
}

/// Sugestões abaixo da busca: retrato, nome, elemento, raridade e a posição da estrela no
/// ranking de centralidade. Clique foca e leva a câmera; duplo clique abre a ficha.
pub(super) fn search_dropdown(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, matches: &[u32], anchor: Rect, now: f64) {
    let list = suggestions(cx, lib, st, matches);
    let focused = ui.memory(|m| m.has_focus(egui::Id::unique("sky_search")));
    let empty = st.query.trim().is_empty();
    let row_h = 44.0;
    let head_h = 28.0;
    // No celular não há teclas para lembrar.
    let foot_h = if theme::compact(ui.ctx()) { 0.0 } else { 26.0 };
    let n = list.len();
    let h = head_h + row_h * n.max(1) as f32 + foot_h + 8.0;
    let r = Rect::from_min_size(pos2(anchor.left(), anchor.bottom() + 6.0), vec2(anchor.width(), h));
    let a = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_sugg_a"), true, 0.14);
    let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p));
    let p = ui.painter().clone();
    p.add(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: with_alpha(Color32::BLACK, 0.45 * a) }.as_shape(r, 12.0));
    p.rect(r, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.96 * a), Stroke::new(1.0, with_alpha(LINE, a)), egui::StrokeKind::Inside);
    let title = if empty { "Vistos por último".to_string() } else if n == 0 { "Nada encontrado".to_string() } else { format!("{} estrela{}", matches.len(), if matches.len() == 1 { "" } else { "s" }) };
    match &st.feats.answer {
        // Pergunta: a resposta vira o cabeçalho (o texto inteiro fica no Céu, embaixo da busca).
        Some(ans) => {
            super::text_elided(&p, pos2(r.left() + 14.0, r.top() + head_h / 2.0 - 6.0), ans, FontId::proportional(FS_LABEL - 1.0), with_alpha(SYN, a), r.width() - 28.0);
        }
        None => {
            p.text(pos2(r.left() + 14.0, r.top() + head_h / 2.0 + 2.0), Align2::LEFT_CENTER, title.to_uppercase(), FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, a));
        }
    }
    let graph = st.graph.clone();
    let mut y = r.top() + head_h;
    let mut chosen: Option<(u32, bool)> = None;
    for (k, id) in list.iter().enumerate() {
        let Some(res) = lib.resonator(*id) else { continue };
        let row = Rect::from_min_size(pos2(r.left() + 4.0, y), vec2(r.width() - 8.0, row_h));
        y += row_h;
        let resp = ui.interact(row, egui::Id::unique(("sky_sugg", *id)), Sense::click());
        if resp.hovered() {
            st.sugg = k;
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let on = ui.ctx().animate_bool_with_time(resp.id, k == st.sugg, crate::motion::QUICK);
        let col = element_color(&element_key(lib, res));
        p.rect_filled(row, 8.0, with_alpha(col, 0.10 * on * a));
        // Marcador da sugestão ativa (a que Enter escolhe).
        p.line_segment([pos2(row.left() + 2.0, row.top() + 10.0), pos2(row.left() + 2.0, row.bottom() - 10.0)], Stroke::new(2.0, with_alpha(col, on * a)));
        avatar(ui, cx.store, Rect::from_center_size(pos2(row.left() + 26.0, row.center().y), Vec2::splat(30.0)), res.icon.as_deref(), col);
        let tx = row.left() + 50.0;
        // Nome com o trecho buscado em destaque (na cor do elemento).
        let name = loc(&res.name);
        let q = st.query.trim().to_lowercase();
        let font = FontId::new(FS_CONTROL, theme::strong());
        let mut job = egui::text::LayoutJob::default();
        let hit = (!q.is_empty()).then(|| name.to_lowercase().find(&q)).flatten().filter(|s| name.is_char_boundary(*s) && name.is_char_boundary(s + q.len()));
        let fmt = |c: Color32| egui::TextFormat { font_id: font.clone(), color: with_alpha(c, a), ..Default::default() };
        match hit {
            Some(s) => {
                job.append(&name[..s], 0.0, fmt(STAR));
                job.append(&name[s..s + q.len()], 0.0, egui::TextFormat { underline: Stroke::new(1.0, with_alpha(col, 0.7 * a)), ..fmt(mix(col, STAR, 0.35)) });
                job.append(&name[s + q.len()..], 0.0, fmt(STAR));
            }
            None => job.append(name, 0.0, fmt(STAR)),
        }
        job.wrap = egui::text::TextWrapping { max_width: row.right() - tx - 56.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        p.galley(pos2(tx, row.center().y - 16.0), p.layout_job(job), STAR);
        // Elemento (ícone + nome) e raridade.
        let e = element(lib, res.element_id);
        let mut ex = tx;
        if let Some(icon) = e.and_then(|e| e.icon.as_ref()) {
            super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(tx + 6.0, row.center().y + 9.5), Vec2::splat(13.0)), with_alpha(Color32::WHITE, 0.85 * a));
            ex += 16.0;
        }
        let g = p.text(pos2(ex, row.center().y + 3.0), Align2::LEFT_TOP, e.map(|e| loc(&e.name)).unwrap_or("—"), FontId::proportional(FS_LABEL - 1.0), with_alpha(mix(MUTED, col, 0.6), a));
        p.text(pos2(g.right() + 6.0, row.center().y + 3.0), Align2::LEFT_TOP, "★".repeat(res.rarity as usize), FontId::proportional(FS_LABEL - 1.0), with_alpha(rarity_color(res.rarity), a));
        // À direita: a sugestão ativa mostra a tecla (↵); as outras, a posição no ranking de
        // centralidade.
        if on > 0.5 {
            kbd(&p, pos2(row.right() - 10.0, row.center().y), "↵", a, Align2::RIGHT_CENTER);
        } else if let Some(place) = graph.as_ref().and_then(|g| g.place.get(id)) {
            p.text(pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, format!("#{place}"), FontId::monospace(FS_LABEL - 1.0), with_alpha(FAINT, a));
        }
        let resp = super::action_tip(resp, "Clique foca · duplo clique abre a ficha", Some("Enter · Shift+Enter"));
        if resp.double_clicked() {
            chosen = Some((*id, true));
        } else if resp.clicked() {
            chosen = Some((*id, false));
        }
    }
    if n == 0 {
        p.text(pos2(r.left() + 14.0, y + row_h / 2.0), Align2::LEFT_CENTER, if empty { "Abra fichas para elas aparecerem aqui" } else { "Tente um nome, um elemento ou 5★" }, FontId::proportional(FS_LABEL), with_alpha(FAINT, a));
    }
    // Rodapé com os atalhos, como teclas: [↑↓] passear · [↵] focar · [Shift ↵] abrir · [Esc] fechar.
    if foot_h > 0.0 {
        let fy = r.bottom() - foot_h / 2.0 - 4.0;
        p.hline((r.left() + 10.0)..=(r.right() - 10.0), r.bottom() - foot_h - 4.0, Stroke::new(1.0, with_alpha(LINE, 0.7 * a)));
        let mut x = r.left() + 12.0;
        for (k, what) in [("↑↓", "passear"), ("↵", "focar"), ("Shift ↵", "abrir"), ("Esc", "fechar")] {
            let kr = kbd(&p, pos2(x, fy), k, a, Align2::LEFT_CENTER);
            let t = p.text(pos2(kr.right() + 4.0, fy), Align2::LEFT_CENTER, what, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, 0.9 * a));
            x = t.right() + 8.0;
        }
    }
    st.blocked.push(r);
    if let Some((id, open)) = chosen {
        if open {
            open_sheet(st, cx, id, now);
        } else {
            st.select(Some(id), now);
            st.fly = Some(id);
        }
        st.sugg_open = false;
        // No celular o campo cobre os arranjos: achou, ele sai da frente.
        if std::mem::take(&mut st.search_open) {
            st.query.clear();
        }
    } else if !focused && !over {
        st.sugg_open = false;
    }
    crate::motion::ambient(ui.ctx(), 120);
}

/// Tecla desenhada (keycap pequena) ancorada em `at`; devolve o retângulo.
pub(super) fn kbd(p: &egui::Painter, at: Pos2, key: &str, a: f32, align: Align2) -> Rect {
    let g = p.layout_no_wrap(key.to_owned(), FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, a));
    let size = vec2((g.size().x + 10.0).max(18.0), 17.0);
    let r = align.anchor_size(at, size);
    p.rect(r, 4.0, with_alpha(STAR, 0.05 * a), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8 * a)), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, MUTED);
    r
}

/// Controles de zoom no canto de baixo: −, nível (clique enquadra), +.
pub(super) fn zoom_controls(ui: &mut egui::Ui, st: &mut SkyState, area: Rect, right_pad: f32) {
    // Nivelar: só existe com o céu inclinado; mostra o ângulo e explica de onde vem a altura.
    let tilted = !st.in_galaxy() && (st.depth.tilt_t > 0.0 || st.depth.tilt > 0.01);
    let whole = if st.in_galaxy() { "Enquadrar a galáxia" } else { "Enquadrar o céu todo" };
    let lv = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_level"), tilted, if theme::reduced(ui.ctx()) { 0.0 } else { 0.22 });
    let lv_w = 58.0 * lv;
    let w = 157.0 + lv_w;
    let r = Rect::from_min_size(pos2(area.right() - 16.0 - right_pad - w, area.bottom() - 16.0 - 40.0), vec2(w, 40.0));
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.multiply_opacity(chrome(ui.ctx()));
            glass().inner_margin(egui::Margin::symmetric(4, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let btn = |ui: &mut egui::Ui, glyph: &str, w: f32, tip: &str, key: &str| -> bool {
                        let (b, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                        ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                        ui.painter().text(b.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(if glyph.len() > 2 { FS_LABEL } else { 17.0 }), mix(MUTED, STAR, hov));
                        super::action_tip(resp, tip, Some(key)).clicked()
                    };
                    if btn(ui, "−", 30.0, "Afastar", "−") {
                        st.zoom_by(1.0 / 1.4);
                    }
                    let pct = format!("{:.0}%", st.cam_zoom() * 100.0);
                    if btn(ui, &pct, 56.0, whole, "0") {
                        st.fit();
                    }
                    if btn(ui, "+", 30.0, "Aproximar", "+") {
                        st.zoom_by(1.4);
                    }
                    let (b, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                    // Ícone de enquadrar: quatro cantos.
                    let c = b.center();
                    let s = 6.0;
                    let st_ = Stroke::new(1.3, mix(MUTED, STAR, hov));
                    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let k = c + vec2(dx * s, dy * s);
                        ui.painter().line_segment([k, k - vec2(dx * 4.0, 0.0)], st_);
                        ui.painter().line_segment([k, k - vec2(0.0, dy * 4.0)], st_);
                    }
                    if super::action_tip(resp, "Enquadrar", Some("0")).clicked() {
                        st.fit();
                    }
                    if lv > 0.01 {
                        let (b, resp) = ui.allocate_exact_size(vec2(lv_w - 2.0, 30.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                        ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov * lv));
                        // Glifo: o plano inclinado no ângulo atual, com o grau ao lado.
                        let ang = st.depth.tilt;
                        let col = with_alpha(mix(MUTED, STAR, hov), lv);
                        let g = pos2(b.left() + 6.0, b.center().y + 5.0);
                        ui.painter().line_segment([g, g + vec2(16.0, 0.0)], Stroke::new(1.0, with_alpha(FAINT, 0.6 * lv)));
                        ui.painter().line_segment([g, g + vec2(ang.cos(), -ang.sin()) * 16.0], Stroke::new(1.4, col));
                        ui.painter().text(pos2(b.left() + 26.0, b.center().y), Align2::LEFT_CENTER, format!("{:.0}°", ang.to_degrees()), FontId::proportional(FS_LABEL), col);
                        let by_guides = st.graph.as_ref().is_some_and(|g| g.by_guides);
                        let tip = if by_guides {
                            "Céu inclinado: a altura de cada estrela é quantos guias com time a citam (a constelação fica na média dos membros). Clique, ou clique direito no céu, para nivelar."
                        } else {
                            "Céu inclinado: sem guias nesta biblioteca, a altura é a raridade (5★ no alto). Clique, ou clique direito no céu, para nivelar."
                        };
                        if super::action_tip(resp, tip, None).clicked() {
                            st.depth.tilt_t = 0.0;
                        }
                    }
                });
            })
            .response
            .rect
        })
        .inner;
    st.blocked.push(out);
}

/// Controle segmentado com pílula deslizante; devolve o índice clicado. `kicker` é o que a dica
/// diz que ele escolhe, `keys` a tecla de cada opção e `pad` a folga em volta de cada nome.
fn segmented(ui: &mut egui::Ui, kicker: &str, labels: &[&str], sel: usize, tips: &[&str], keys: &[&str], pad: f32) -> Option<usize> {
    let font = FontId::proportional(FS_LABEL + 1.0);
    let ws: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + pad).collect();
    let h = ui.available_height().clamp(30.0, 36.0);
    let (r, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 6.0, h), Sense::hover());
    ui.painter().rect(r, h / 2.0, with_alpha(lens::night(), 0.86), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let id = ui.make_persistent_id(("sky_seg", labels.len()));
    let x_sel: f32 = 3.0 + ws[..sel].iter().sum::<f32>();
    let x = ui.ctx().animate_value_with_time(id, x_sel, 0.25);
    let w = ui.ctx().animate_value_with_time(id.with("w"), ws[sel], 0.25);
    let pill = Rect::from_min_size(pos2(r.left() + x, r.top() + 3.0), vec2(w, r.height() - 6.0));
    ui.painter().rect(pill, pill.height() / 2.0, with_alpha(STAR, 0.13), Stroke::NONE, egui::StrokeKind::Inside);
    let mut out = None;
    let mut cx = r.left() + 3.0;
    for (i, l) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(cx, r.top()), vec2(ws[i], r.height()));
        let resp = ui.interact(cell, id.with(i), Sense::click());
        let col = if i == sel { STAR } else if resp.hovered() { TEXT } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *l, font.clone(), col);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::rich_tip(resp, Some(kicker), l, tips.get(i).copied().unwrap_or(""), keys.get(i).copied()).clicked() && i != sel {
            out = Some(i);
        }
        cx += ws[i];
    }
    out
}

/// O giro do céu, num trilho só: parado, 1×, 2× ou 4×, com o marcador deslizando. Parado é a camada
/// Órbitas desligada; escolher uma velocidade a liga. Vale nas constelações e na Galáxia.
pub(super) fn orbit_seg(ui: &mut egui::Ui, st: &mut SkyState) {
    if theme::reduced(ui.ctx()) {
        ui.label(RichText::new("parado por Reduzir movimento").size(FS_LABEL).color(MUTED));
        return;
    }
    let c = Layer::Orbits.color();
    let font = FontId::proportional(FS_LABEL);
    let (seg_w, h) = if theme::compact(ui.ctx()) { (44.0, 36.0) } else { (34.0, 30.0) };
    let (slot, _) = ui.allocate_exact_size(vec2(seg_w * (ORBIT_SPEEDS.len() + 1) as f32 + 4.0, h), Sense::hover());
    let r = slot.shrink2(vec2(0.0, 2.0));
    let round = r.height() / 2.0;
    ui.painter().rect(r, round, with_alpha(STAR, 0.03), Stroke::new(1.0, with_alpha(c, 0.22)), egui::StrokeKind::Inside);
    let now = if st.on(Layer::Orbits) { st.orbit_speed as usize + 1 } else { 0 };
    let k = ui.ctx().animate_value_with_time(slot_id(ui, "mark"), now as f32, crate::motion::QUICK * 1.6);
    let mark = Rect::from_min_size(pos2(r.left() + 2.0 + k * seg_w, r.top() + 2.0), vec2(seg_w, r.height() - 4.0));
    ui.painter().rect_filled(mark, round - 2.0, with_alpha(c, 0.22));
    for i in 0..=ORBIT_SPEEDS.len() {
        let sr = Rect::from_min_size(pos2(r.left() + 2.0 + i as f32 * seg_w, r.top()), vec2(seg_w, r.height()));
        let label = i.checked_sub(1).map(|s| ORBIT_SPEEDS[s].1);
        let does = label.map_or("Para o giro".to_owned(), |l| format!("Gira a {l}"));
        let resp = ui.interact(sr, slot_id(ui, ("btn", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == now, &does));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let ink = mix(mix(MUTED, TEXT, hov), STAR, 1.0 - (k - i as f32).abs().min(1.0));
        match label {
            Some(l) => {
                ui.painter().text(sr.center(), Align2::CENTER_CENTER, l, font.clone(), ink);
            }
            None => {
                theme::paint_icon(ui.painter(), sr.center(), theme::icon::PAUSE, 13.0, ink);
            }
        }
        crate::motion::focus_ring(ui, &resp, sr.shrink(2.0), (round - 2.0) as u8);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::action_tip(resp, &does, None).clicked() {
            layers::set(st, Layer::Orbits, i > 0);
            st.orbit_speed = i.checked_sub(1).map_or(st.orbit_speed, |s| s as u8);
        }
    }
}

/// O trilho aparece em dois painéis: a identidade é a do painel.
fn slot_id(ui: &egui::Ui, what: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    ui.make_persistent_id(("sky_orbit_seg", what))
}

/// Bandeja de elementos: um ícone por elemento; apagado fica fosco, aceso ganha um ponto na cor.
pub(super) fn element_tray(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState) {
    let n = lib.elements.len();
    let cell = 34.0;
    let (tr, _) = ui.allocate_exact_size(vec2(n as f32 * cell + 4.0, 30.0), Sense::hover());
    for (k, e) in lib.elements.iter().enumerate() {
        let r = Rect::from_min_size(pos2(tr.left() + 2.0 + k as f32 * cell, tr.top()), vec2(cell, 30.0));
        let resp = ui.interact(r, ui.make_persistent_id(("sky_el", e.id)), Sense::click());
        let off = st.hidden.contains(&e.id);
        let col = element_color(&e.key);
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), !off, crate::motion::QUICK);
        let c = r.center() - vec2(0.0, 1.5);
        if hov > 0.0 {
            ui.painter().circle_filled(c, 13.0, with_alpha(col, 0.14 * hov));
        }
        if let Some(i) = &e.icon {
            super::paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(21.0)), with_alpha(Color32::WHITE, 0.2 + 0.75 * on.max(hov * 0.5)));
        }
        ui.painter().circle_filled(pos2(c.x, r.bottom() - 3.5), 1.5, with_alpha(col, on));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let tip = if off { "Apagado: clique para acender" } else { "Aceso: clique para apagar" };
        if super::rich_tip(resp, Some("Filtro de elemento"), loc(&e.name), tip, Some("Shift+clique: só este")).clicked() {
            if ui.input(|i| i.modifiers.shift) {
                st.hidden = lib.elements.iter().map(|x| x.id).filter(|x| *x != e.id).collect();
            } else if off {
                st.hidden.retain(|x| *x != e.id);
            } else {
                st.hidden.push(e.id);
            }
        }
    }
}

/// Raridade como controle segmentado pequeno: Todas · 5★ · 4★, com pílula deslizante.
pub(super) fn rarity_tray(ui: &mut egui::Ui, st: &mut SkyState) {
    let opts: [(u8, &str); 3] = [(0, "Todas"), (5, "5★"), (4, "4★")];
    let font = FontId::proportional(FS_LABEL);
    let ws: Vec<f32> = opts.iter().map(|(_, l)| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + 18.0).collect();
    let (tr, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 4.0, 30.0), Sense::hover());
    let sel = opts.iter().position(|(r, _)| *r == st.rarity).unwrap_or(0);
    let id = ui.make_persistent_id("sky_rarity");
    let x = ui.ctx().animate_value_with_time(id, 2.0 + ws[..sel].iter().sum::<f32>(), 0.22);
    let w = ui.ctx().animate_value_with_time(id.with("w"), ws[sel], 0.22);
    let col = if st.rarity == 0 { STAR } else { rarity_color(st.rarity) };
    let pill = Rect::from_min_size(pos2(tr.left() + x, tr.top() + 3.0), vec2(w, 24.0));
    ui.painter().rect(pill, 12.0, with_alpha(col, 0.08), Stroke::new(1.0, with_alpha(col, 0.32)), egui::StrokeKind::Inside);
    let mut cxp = tr.left() + 2.0;
    for (i, (rar, l)) in opts.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(cxp, tr.top()), vec2(ws[i], 30.0));
        cxp += ws[i];
        let resp = ui.interact(cell, id.with(i), Sense::click());
        let c = if i == sel { col } else if resp.hovered() { TEXT } else { MUTED };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *l, font.clone(), c);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let sub = if *rar == 0 { "Mostra as estrelas de todas as raridades.".to_string() } else { format!("Apaga as estrelas que não são {rar}★.") };
        if super::rich_tip(resp, Some("Filtro de raridade"), l, &sub, None).clicked() {
            st.rarity = *rar;
        }
    }
}
