//! Controles flutuantes do Céu: a barra de cima (arranjos, camadas e filtros), a busca, o zoom e
//! as bandejas de elemento e raridade.

use super::*;

/// Barra superior: título, arranjos, camadas e filtros à esquerda; busca à direita.
#[allow(clippy::too_many_arguments)]
pub(super) fn hud(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, matches: &[u32], hk: f32) {
    let now = ui.input(|i| i.time);
    let row2_key = egui::Id::unique("sky_hud_row2");
    let row2: Vec2 = ui.ctx().data(|d| d.get_temp(row2_key)).unwrap_or(vec2(640.0, 30.0));
    // --- Esquerda: título + arranjos; embaixo, camadas e filtros ---
    // Celular: a barra ocupa a largura toda e a busca desce para baixo dela.
    let compact = theme::compact(ui.ctx());
    let left = if compact {
        Rect::from_min_size(area.min + vec2(12.0, 10.0), vec2(area.width() - 24.0, 120.0))
    } else {
        Rect::from_min_size(area.min + vec2(16.0, 14.0), vec2((area.width() - 32.0 - 300.0).max(300.0), 120.0))
    };
    let counts = card(ui.ctx()).map(|c| c.counts).unwrap_or_default();
    let shown = lib.resonators.iter().filter(|r| !st.hidden.contains(&r.element_id) && !st.absent.contains(&r.id) && (st.rarity == 0 || r.rarity == st.rarity)).count();
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            let mut split = 0.0;
            // Fio acima das camadas abertas (y e abertura), de ponta a ponta como o de cima.
            let mut split2: Option<(f32, f32)> = None;
            let fr = glass()
                .inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 })
                .show(ui, |ui| {
                    // Linha 1: marca, contagem e arranjos.
                    let row1 = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            // Celular: o nome já está no cabeçalho do app; a linha fica só com os
                            // arranjos (que sozinhos já ocupam a largura).
                            if !compact {
                                let (d, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                                ui.painter().circle_filled(d.center(), 12.0, with_alpha(SYN, 0.10));
                                ui.painter().circle_stroke(d.center(), 12.0, Stroke::new(1.0, with_alpha(SYN, 0.45)));
                                // Satélite no anel da marca.
                                let a = -0.8f32;
                                ui.painter().circle_filled(d.center() + vec2(a.cos(), a.sin()) * 12.0, 1.6, STAR);
                                theme::paint_icon(ui.painter(), d.center(), theme::icon::SPARKLES, 13.0, STAR);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.label(RichText::new("Céu do Tethys").family(theme::strong()).size(FS_BODY + 1.0).color(STAR));
                                    let sub = if shown == lib.resonators.len() { super::plural(shown, "estrela", "estrelas") } else { format!("{shown} de {} estrelas", lib.resonators.len()) };
                                    ui.label(RichText::new(sub).size(FS_LABEL - 1.0).color(FAINT));
                                });
                                ui.add_space(14.0);
                            }
                            // Celular: rótulos curtos para os quatro arranjos caberem numa linha.
                            let labels: Vec<&str> = Mode::ALL.iter().map(|m| if compact { m.short_label() } else { m.label() }).collect();
                            let cur = Mode::ALL.iter().position(|m| *m == st.mode).unwrap_or(0);
                            if let Some(i) = segmented(ui, "Arranjo do céu", &labels, cur, &Mode::ALL.map(|m| m.hint()), &["Tecla 1", "Tecla 2", "Tecla 3", "Tecla 4"]) {
                                st.switch_mode(Mode::ALL[i], now);
                            }
                            // Recolher/expandir a barra (camadas e filtros também estão no Observatório).
                            ui.add_space(2.0);
                            let (b, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                            ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.03 + 0.08 * hov));
                            // Seta lateral: a barra recolhe para a esquerda (←) e abre para a direita (→);
                            // gira suave entre os dois sentidos.
                            theme::icon_rotated(ui.painter(), b.center(), theme::icon::CHEVRON_RIGHT, 16.0, mix(MUTED, STAR, hov), PI * hk);
                            let tip = if st.hud_min { "Mostrar camadas e filtros" } else { "Recolher a barra (camadas e filtros seguem no Observatório)" };
                            if super::action_tip(resp, tip, Some("H")).clicked() {
                                st.hud_min = !st.hud_min;
                            }
                        })
                        .response
                        .rect;
                    split = row1.bottom() + 6.0;
                    if hk <= 0.01 {
                        return;
                    }
                    // Linha 2 (abre e fecha com altura e largura animadas): camadas (com quantas
                    // relações a estrela em foco tem em cada) e filtros.
                    // Recolher corre da direita para a esquerda: primeiro a largura encolhe até a
                    // linha de cima, depois a altura fecha (expandir faz o caminho inverso).
                    // Largura = a das duas linhas (Céu + Filtrar; Relações embaixo).
                    let maxw = ui.available_width();
                    let kw = smooth(((hk - 0.3) / 0.7).clamp(0.0, 1.0));
                    let kh = ease_out((hk / 0.3).min(1.0));
                    let w = egui::lerp(row1.width()..=row2.x.clamp(row1.width(), maxw), kw);
                    // Camadas abertas: o próprio vidro cresce para baixo e mostra as cápsulas
                    // (em vez de um menu solto por cima do céu).
                    let lk_raw = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_layers_open"), st.layers_open, if theme::reduced(ui.ctx()) { 0.0 } else { 0.26 });
                    let lk = crate::motion::ease_in_out(lk_raw);
                    if lk_raw > 0.0 && lk_raw < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let lay_key = egui::Id::unique("sky_hud_layers_h");
                    let lay_h: f32 = ui.ctx().data(|d| d.get_temp(lay_key)).unwrap_or(86.0);
                    let row2_h = row2.y.clamp(30.0, 120.0);
                    let (slot, _) = ui.allocate_exact_size(vec2(w, (12.0 + row2_h + lk * (12.0 + lay_h)) * kh), Sense::hover());
                    let inner = Rect::from_min_size(slot.min + vec2(0.0, 12.0), vec2(maxw, 30.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)));
                    child.set_clip_rect(ui.clip_rect().intersect(slot.expand2(vec2(2.0, 2.0))));
                    child.multiply_opacity(kh * (0.35 + 0.65 * kw));
                    // Painel das camadas, logo abaixo da linha 2 (desliza um pouco ao abrir).
                    let lay_top = inner.top() + row2_h + 12.0;
                    let lay_rect = Rect::from_min_size(pos2(slot.left(), lay_top - 6.0 * (1.0 - lk)), vec2(w, lay_h));
                    let mut lay = ui.new_child(egui::UiBuilder::new().max_rect(lay_rect).layout(egui::Layout::top_down(egui::Align::Min)));
                    lay.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(pos2(slot.left() - 2.0, lay_top - 7.0), slot.max + vec2(2.0, 2.0))));
                    lay.multiply_opacity(kh * lk);
                    let ui = &mut child;
                    ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
                    let r2 = ui.scope(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        // Três cápsulas que quebram em duas linhas: o que o céu desenha e os
                        // filtros em cima; as relações da estrela em foco embaixo (contagem só
                        // nelas: é o número da estrela em foco).
                        // Uma linha só: as camadas (o que o céu desenha e as relações da estrela
                        // em foco) num menu, e os filtros à vista. Antes eram três grupos de
                        // chips em duas linhas, mais pesados que o próprio céu.
                        // Celular: "Filtrar" desce para a linha de baixo quando não cabe.
                        let body = |ui: &mut egui::Ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        // O Céu tem duas formas de ler as mesmas estrelas: por origem ou por peso.
                        if st.mode == Mode::Synergy {
                            let tips = [
                                "Cada estrela na constelação da sua região ou casa. A gravidade move a constelação inteira.",
                                "Todas em volta do buraco negro, em anéis de Fibonacci: quem mais aparece nos guias fica mais perto do centro.",
                            ];
                            if let Some(i) = segmented(ui, "Desenho do Céu", &["Constelações", "Galáxia"], st.in_galaxy() as usize, &tips, &["Tecla O", "Tecla O"]) {
                                st.galaxy = i == 1;
                            }
                        }
                        let n_on = Layer::ALL.iter().filter(|l| st.available(**l) && st.on(**l)).count();
                        let n_ok = Layer::ALL.iter().filter(|l| st.available(**l)).count();
                        // Botão que abre as camadas dentro do próprio vidro; a seta gira.
                        let b = ui.add(
                            egui::Button::new(RichText::new(format!("Camadas  {n_on}/{n_ok}      ")).size(FS_LABEL).color(TEXT))
                                .fill(with_alpha(STAR, 0.04 + 0.05 * lk))
                                .stroke(Stroke::new(1.0, with_alpha(mix(LINE_STRONG, STAR, 0.3 * lk), 0.7 + 0.3 * lk)))
                                .corner_radius(8)
                                .min_size(vec2(0.0, 30.0)),
                        );
                        theme::icon_rotated(ui.painter(), pos2(b.rect.right() - 15.0, b.rect.center().y), theme::icon::CHEVRON_RIGHT, 14.0, mix(MUTED, STAR, lk), FRAC_PI_2 - PI * lk);
                        if b.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if super::action_tip(b, if st.layers_open { "Fechar as camadas" } else { "O que o céu desenha e as relações da estrela em foco" }, Some("L")).clicked() {
                            st.layers_open = !st.layers_open;
                        }
                        if compact {
                            ui.end_row();
                        }
                        let rarity_and_clear = |ui: &mut egui::Ui, st: &mut SkyState| {
                            rarity_tray(ui, st);
                            if !st.hidden.is_empty() || st.rarity != 0 {
                                let (b, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                                ui.painter().circle_filled(b.center(), 11.0, with_alpha(STAR, 0.04 + 0.08 * hov));
                                theme::paint_icon(ui.painter(), b.center(), theme::icon::X, 13.0, mix(MUTED, STAR, hov));
                                if super::action_tip(resp, "Limpar filtros", None).clicked() {
                                    st.hidden.clear();
                                    st.rarity = 0;
                                }
                            }
                        };
                        hud_group(ui, "Filtrar", |ui| {
                            element_tray(ui, cx, lib, st);
                            if !compact {
                                let (sep, _) = ui.allocate_exact_size(vec2(9.0, 30.0), Sense::hover());
                                ui.painter().vline(sep.center().x, sep.y_range().shrink(8.0), Stroke::new(1.0, LINE));
                                rarity_and_clear(ui, st);
                            }
                        });
                        // Celular: a raridade ganha uma linha própria (os dois juntos passam da tela).
                        if compact {
                            ui.end_row();
                            hud_group(ui, "Raridade", |ui| rarity_and_clear(ui, st));
                        }
                        };
                        if compact {
                            ui.horizontal_wrapped(body);
                        } else {
                            ui.horizontal(body);
                        }
                    });
                    let sz = r2.response.rect.size();
                    ui.ctx().data_mut(|d| d.insert_temp(row2_key, sz));
                    // Camadas: dois grupos, rótulo à esquerda e as cápsulas ao lado.
                    if lk > 0.001 {
                        let top = lay.max_rect().top();
                        split2 = Some((top - 6.0, lk));
                        lay.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        for (gi, (title, note, ls, with_n)) in [
                            ("CÉU", None, &Layer::ALL[..SKY_LAYERS], false),
                            ("RELAÇÕES DA ESTRELA EM FOCO", st.sel.is_none().then_some("escolha uma estrela no céu"), &Layer::ALL[SKY_LAYERS..], true),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if gi > 0 {
                                lay.add_space(S1);
                            }
                            // Título do grupo; o aviso vai na mesma linha, mais apagado.
                            lay.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(RichText::new(title).size(FS_LABEL - 1.0).color(FAINT).extra_letter_spacing(1.0));
                                if let Some(n) = note {
                                    ui.label(RichText::new(n).size(FS_LABEL - 1.0).color(with_alpha(FAINT, 0.6)));
                                }
                            });
                            // Quebra de linha dentro da largura do vidro (nunca corta a última cápsula).
                            lay.scope(|ui| {
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.set_max_width(w);
                                    for l in ls {
                                        let ok = st.available(*l);
                                        let on = st.on(*l);
                                        let n = if with_n { counts[*l as usize] } else { 0 };
                                        // `add_enabled_ui` cria um sub-Ui que não quebra linha: a
                                        // quebra é decidida aqui, com a largura medida antes.
                                        if layer_chip_w(ui, *l, n) > ui.available_size_before_wrap().x {
                                            ui.end_row();
                                        }
                                        let resp = ui.add_enabled_ui(ok, |ui| layer_chip(ui, *l, on, n)).inner;
                                        let why = if st.in_galaxy() {
                                            "na Galáxia (a posição já é o peso nos guias, e os parceiros vêm para os anéis de dentro)"
                                        } else if st.mode == Mode::Elements { "em Elementos (os grupos são os aglomerados de elemento)" } else { "na Linha do tempo (a posição das estrelas é a data)" };
                                        let resp = resp.on_disabled_hover_text(format!("{}: indisponível {why}.", l.label()));
                                        if ok && resp.clicked() {
                                            st.layers[*l as usize] = !st.layers[*l as usize];
                                        }
                                        // Órbitas ligadas: a velocidade fica colada na cápsula.
                                        if *l == Layer::Orbits && on {
                                            orbit_speed_seg(ui, st);
                                        }
                                    }
                                });
                            });
                        }
                        let h = lay.min_rect().bottom() - top;
                        ui.ctx().data_mut(|d| d.insert_temp(lay_key, h));
                    }
                })
                .response
                .rect;
            // Fio entre as duas linhas, de ponta a ponta do vidro.
            if hk > 0.01 {
                ui.painter().hline((fr.left() + 1.0)..=(fr.right() - 1.0), split, Stroke::new(1.0, with_alpha(LINE, 0.8 * hk)));
            }
            if let Some((y, k)) = split2 {
                ui.painter().hline((fr.left() + 1.0)..=(fr.right() - 1.0), y, Stroke::new(1.0, with_alpha(LINE, 0.8 * hk * k)));
            }
            fr
        })
        .inner;
    st.blocked.push(r);

    // --- Direita: busca + painel ---
    let right = if compact {
        Rect::from_min_size(pos2(left.left(), r.bottom() + 8.0), vec2(left.width(), 44.0))
    } else {
        Rect::from_min_size(pos2(area.right() - 16.0 - 300.0, area.top() + 14.0), vec2(300.0, 44.0))
    };
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            glass().inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    // Não é a busca do app (barra de título, Ctrl+K): esta leva a câmera até a
                    // estrela. Ícone e texto próprios para as duas não parecerem a mesma coisa.
                    theme::paint_icon(ui.painter(), ir.center(), theme::icon::STAR, 14.0, MUTED);
                    let before = st.query.clone();
                    let search = ui.add(egui::TextEdit::singleline(&mut st.query).id(egui::Id::unique("sky_search")).hint_text("Achar no céu: estrela, região, 5★  ( / )").frame(egui::Frame::NONE).desired_width(if compact { (ui.available_width() - 100.0).max(120.0) } else { 168.0 }));
                    if st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::Slash)) && ui.memory(|m| m.focused().is_none()) {
                        search.request_focus();
                    }
                    if st.query != before {
                        st.sugg = 0;
                    }
                    if search.has_focus() {
                        st.sugg_open = true;
                        // Setas: percorrem as sugestões e a câmera passeia até cada uma (prévia).
                        let (down, up) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
                        let n = suggestions(cx, lib, st, matches).len();
                        if n > 0 && (down || up) {
                            st.sugg = if down { (st.sugg + 1) % n } else { (st.sugg + n - 1) % n };
                            st.fly = suggestions(cx, lib, st, matches).get(st.sugg).copied();
                        }
                    }
                    // Enter: a sugestão marcada (setas) ganha foco e a câmera vai até ela;
                    // Shift+Enter abre a ficha direto (com a animação).
                    if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let list = suggestions(cx, lib, st, matches);
                        if let Some(id) = list.get(st.sugg.min(list.len().saturating_sub(1))).copied() {
                            if ui.input(|i| i.modifiers.shift) {
                                open_sheet(st, cx, id, now, theme::reduced(ui.ctx()));
                            } else {
                                st.select(Some(id), now);
                                st.fly = Some(id);
                            }
                        }
                        st.sugg_open = false;
                    }
                    if !st.query.is_empty() {
                        ui.label(RichText::new(matches.len().to_string()).monospace().size(FS_LABEL).color(if matches.is_empty() { LAMENT } else { SIGNAL }));
                    }
                    // Passeio guiado pelas constelações.
                    let (tr, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    let touring = st.tour.is_some();
                    ui.painter().rect_filled(tr, 8.0, with_alpha(STAR, if touring { 0.12 } else { 0.04 * hov }));
                    theme::paint_icon(ui.painter(), tr.center(), if touring { theme::icon::SQUARE } else { theme::icon::PLAY }, 15.0, if touring { STAR } else { MUTED });
                    if super::action_tip(resp, if touring { "Parar o passeio" } else { "Passeio pelas constelações" }, Some("T")).clicked() || (st.game.is_none() && ui.input(|i| i.key_pressed(egui::Key::T)) && !ui.ctx().text_edit_focused()) {
                        if touring {
                            st.tour = None;
                        } else {
                            tour_go(st, 0, now);
                        }
                    }
                    let (br, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(br, 8.0, with_alpha(STAR, if st.inspector { 0.12 } else { 0.04 * hov }));
                    ui.painter().text(br.center(), Align2::CENTER_CENTER, theme::icon::PANEL_LEFT_OPEN, FontId::new(15.0, theme::icons()), if st.inspector { STAR } else { MUTED });
                    if super::action_tip(resp, if st.inspector { "Esconder painel" } else { "Mostrar painel" }, Some("I")).clicked() {
                        st.inspector = !st.inspector;
                    }
                });
            })
            .response
            .rect
        })
        .inner;
    st.blocked.push(r);
    // As sugestões são desenhadas no fim de `show`, por cima do painel da direita.
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("sky_search_rect"), r));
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
    let foot_h = 26.0;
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
    // Rodapé com os atalhos.
    let fy = r.bottom() - foot_h / 2.0 - 4.0;
    p.hline((r.left() + 10.0)..=(r.right() - 10.0), r.bottom() - foot_h - 4.0, Stroke::new(1.0, with_alpha(LINE, 0.7 * a)));
    // Atalhos como teclas: [↑↓] passear · [↵] focar · [Shift ↵] abrir · [Esc] fechar.
    let mut x = r.left() + 12.0;
    for (k, what) in [("↑↓", "passear"), ("↵", "focar"), ("Shift ↵", "abrir"), ("Esc", "fechar")] {
        let kr = kbd(&p, pos2(x, fy), k, a, Align2::LEFT_CENTER);
        let t = p.text(pos2(kr.right() + 4.0, fy), Align2::LEFT_CENTER, what, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, 0.9 * a));
        x = t.right() + 8.0;
    }
    st.blocked.push(r);
    if let Some((id, open)) = chosen {
        if open {
            open_sheet(st, cx, id, now, theme::reduced(ui.ctx()));
        } else {
            st.select(Some(id), now);
            st.fly = Some(id);
        }
        st.sugg_open = false;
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
    let w = 196.0 + lv_w;
    let r = Rect::from_min_size(pos2(area.right() - 16.0 - right_pad - w, area.bottom() - 16.0 - 40.0), vec2(w, 40.0));
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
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
                    // Pulso de entrada: liga/desliga (o "aceso" fica na cor da sinergia).
                    let on = pulse_enabled(ui.ctx());
                    let (b, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                    ui.painter().rect_filled(b, 8.0, with_alpha(STAR, 0.08 * hov));
                    let pc = if on { SYN } else { mix(FAINT, STAR, hov * 0.5) };
                    ui.painter().circle_filled(b.center(), 2.2, pc);
                    ui.painter().circle_stroke(b.center(), 6.0, Stroke::new(1.0, with_alpha(pc, 0.8)));
                    ui.painter().circle_stroke(b.center(), 10.0, Stroke::new(1.0, with_alpha(pc, if on { 0.4 } else { 0.2 })));
                    if !on {
                        ui.painter().line_segment([b.center() + vec2(-8.0, 8.0), b.center() + vec2(8.0, -8.0)], Stroke::new(1.2, with_alpha(FAINT, 0.9)));
                    }
                    let tip = if on { "Pulso de entrada ligado: toca na 1ª visita e ao voltar depois de 45 s; qualquer gesto o encerra. Clique para desligar." } else { "Pulso de entrada desligado. Clique para ligar." };
                    if super::action_tip(resp, tip, None).clicked() {
                        crate::user::set(ui.ctx(), PULSE_KEY, &!on);
                    }
                    let (sep, _) = ui.allocate_exact_size(vec2(5.0, 30.0), Sense::hover());
                    ui.painter().vline(sep.center().x, sep.y_range().shrink(7.0), Stroke::new(1.0, LINE_STRONG));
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
/// diz que ele escolhe, e `keys` a tecla de cada opção.
pub(super) fn segmented(ui: &mut egui::Ui, kicker: &str, labels: &[&str], sel: usize, tips: &[&str], keys: &[&str]) -> Option<usize> {
    let font = FontId::proportional(FS_LABEL + 1.0);
    let ws: Vec<f32> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + 22.0).collect();
    let (r, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 6.0, 30.0), Sense::hover());
    ui.painter().rect(r, 15.0, with_alpha(CONTROL, 0.7), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let id = ui.make_persistent_id(("sky_seg", labels.len()));
    let x_sel: f32 = 3.0 + ws[..sel].iter().sum::<f32>();
    let x = ui.ctx().animate_value_with_time(id, x_sel, 0.25);
    let w = ui.ctx().animate_value_with_time(id.with("w"), ws[sel], 0.25);
    let pill = Rect::from_min_size(pos2(r.left() + x, r.top() + 3.0), vec2(w, r.height() - 6.0));
    ui.painter().rect(pill, 12.0, with_alpha(SYN, 0.10), Stroke::new(1.0, with_alpha(SYN, 0.35)), egui::StrokeKind::Inside);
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

/// Chip de camada: desligado é só texto; ligado ganha a cor da camada. À direita, quantas
/// relações a estrela em foco tem nela.
/// Grupo da barra: uma cápsula com o título dentro, à esquerda, e os controles em seguida. Quebra
/// de linha acontece entre grupos, nunca no meio de um.
pub(super) fn hud_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let bg = ui.painter().add(egui::Shape::Noop);
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(11.0);
            let g = ui.painter().layout_no_wrap(title.to_uppercase(), FontId::proportional(FS_LABEL - 1.0), FAINT);
            let (lr, _) = ui.allocate_exact_size(vec2(g.size().x + 6.0, 30.0), Sense::hover());
            ui.painter().galley(pos2(lr.left(), lr.center().y - g.size().y / 2.0), g, FAINT);
            add(ui);
            ui.add_space(3.0);
        })
        .response
        .rect;
    ui.painter().set(bg, egui::epaint::RectShape::new(r, 15.0, with_alpha(CONTROL, 0.45), Stroke::new(1.0, LINE), egui::StrokeKind::Inside));
}

/// Cápsula de camada: desligada = só o texto (fundo no hover); ligada = fundo tingido e borda
/// fina na cor da camada. A frase curta do que ela desenha vai no topo do hover.
/// Largura que `layer_chip` vai ocupar (para decidir a quebra de linha antes de alocar).
pub(super) fn layer_chip_w(ui: &egui::Ui, l: Layer, n: usize) -> f32 {
    let tw = ui.painter().layout_no_wrap(l.label().to_owned(), FontId::proportional(FS_LABEL), TEXT).size().x;
    let nw = if n > 0 { ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL - 1.0), TEXT).size().x + 8.0 + 5.0 } else { 0.0 };
    20.0 + tw + nw + 8.0
}

pub(super) fn layer_chip(ui: &mut egui::Ui, l: Layer, on: bool, n: usize) -> egui::Response {
    let c = l.color();
    let font = FontId::proportional(FS_LABEL);
    let ng = (n > 0).then(|| ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL - 1.0), TEXT));
    let (slot, resp) = ui.allocate_exact_size(vec2(layer_chip_w(ui, l, n), 30.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
    let p = ui.painter();
    let r = slot.shrink2(vec2(0.0, 3.0));
    p.rect(r, 12.0, mix(with_alpha(STAR, 0.05 * hov), with_alpha(c, 0.11 + 0.04 * hov), k), Stroke::new(1.0, with_alpha(c, 0.30 * k)), egui::StrokeKind::Inside);
    let dot = pos2(r.left() + 11.0, r.center().y);
    p.circle_filled(dot, 3.0, mix(with_alpha(FAINT, 0.55), c, k));
    if k < 1.0 {
        p.circle_stroke(dot, 3.0, Stroke::new(1.0, with_alpha(FAINT, 0.6 * (1.0 - k))));
    }
    p.text(pos2(dot.x + 9.0, r.center().y), Align2::LEFT_CENTER, l.label(), font, mix(MUTED, STAR, k.max(hov * 0.6)));
    if let Some(g) = ng {
        let br = Rect::from_min_size(pos2(r.right() - 4.0 - g.size().x - 8.0, r.center().y - 7.5), vec2(g.size().x + 8.0, 15.0));
        p.rect_filled(br, 7.5, mix(with_alpha(STAR, 0.06), with_alpha(c, 0.14), k));
        p.galley(pos2(br.left() + 4.0, br.center().y - g.size().y / 2.0), g, mix(FAINT, TEXT, k));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let sub = if n > 0 { format!("{} {} da estrela em foco nesta camada.", l.hint(), super::plural(n, "relação", "relações")) } else { l.hint().to_owned() };
    super::rich_tip(resp, Some(l.short()), l.label(), &sub, Some(if on { "Ligada · clique para desligar." } else { "Desligada · clique para ligar." }))
}

/// Velocidade das Órbitas: três segmentos (1× 2× 4×) num trilho, com o marcador deslizando.
pub(super) fn orbit_speed_seg(ui: &mut egui::Ui, st: &mut SkyState) {
    let c = Layer::Orbits.color();
    let font = FontId::proportional(FS_LABEL - 1.0);
    let seg_w = 28.0;
    let (slot, _) = ui.allocate_exact_size(vec2(seg_w * ORBIT_SPEEDS.len() as f32 + 4.0, 30.0), Sense::hover());
    let r = slot.shrink2(vec2(0.0, 4.0));
    let p = ui.painter();
    p.rect(r, 11.0, with_alpha(STAR, 0.03), Stroke::new(1.0, with_alpha(c, 0.22)), egui::StrokeKind::Inside);
    let k = ui.ctx().animate_value_with_time(egui::Id::unique("sky_orbit_seg"), st.orbit_speed as f32, crate::motion::QUICK * 1.6);
    let mark = Rect::from_min_size(pos2(r.left() + 2.0 + k * seg_w, r.top() + 2.0), vec2(seg_w, r.height() - 4.0));
    ui.painter().rect_filled(mark, 9.0, with_alpha(c, 0.22));
    for (i, (_, label)) in ORBIT_SPEEDS.iter().enumerate() {
        let sr = Rect::from_min_size(pos2(r.left() + 2.0 + i as f32 * seg_w, r.top()), vec2(seg_w, r.height()));
        let resp = ui.interact(sr, egui::Id::unique(("sky_orbit_speed_btn", i)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let sel = (k - i as f32).abs().min(1.0);
        ui.painter().text(sr.center(), Align2::CENTER_CENTER, *label, font.clone(), mix(mix(MUTED, TEXT, hov), STAR, 1.0 - sel));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if super::action_tip(resp, &format!("Órbitas a {label}"), None).clicked() {
            st.orbit_speed = i as u8;
        }
    }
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
