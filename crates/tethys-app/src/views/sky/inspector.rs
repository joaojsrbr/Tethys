//! Inspetor do Céu: o painel flutuante à direita com a estrela em foco (time, armas, resumo).

use super::*;

pub(super) fn person(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, sub: &str, sub_c: Color32, right: &str) -> egui::Response {
    let col = element_color(&element_key(lib, r));
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(col, 0.10 * k));
    avatar(ui, store, Rect::from_center_size(pos2(rr.left() + 18.0, rr.center().y), Vec2::splat(28.0)), r.icon.as_deref(), with_alpha(col, 0.8));
    let rw = p.layout_no_wrap(right.to_owned(), FontId::monospace(FS_LABEL), MUTED).size().x;
    let tw = rr.width() - 40.0 - rw - 12.0;
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y - 15.0), loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y + 1.0), sub, FontId::proportional(FS_LABEL - 1.0), sub_c, tw);
    p.text(pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, right, FontId::monospace(FS_LABEL), MUTED);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Ir até {} no céu", loc(&r.name)), None)
}

/// Um "outro time": retrato de quem leva com o do colega de vaga encostado, o papel da estrela em
/// foco nesse time e em quantos guias dele ela aparece.
pub(super) fn team_row(ui: &mut egui::Ui, store: &Store, lib: &Library, by: &Resonator, mate: Option<&Resonator>, c: &Call) -> egui::Response {
    let col = element_color(&element_key(lib, by));
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(STAR, 0.05 * k));
    let a0 = pos2(rr.left() + 18.0, rr.center().y);
    avatar(ui, store, Rect::from_center_size(a0, Vec2::splat(28.0)), by.icon.as_deref(), with_alpha(col, 0.8));
    let mut x = rr.left() + 38.0;
    if let Some(m) = mate {
        let a1 = pos2(rr.left() + 40.0, rr.center().y + 6.0);
        p.circle_filled(a1, 12.0, theme::hex_color("#0B0D14").unwrap_or(BASE));
        avatar(ui, store, Rect::from_center_size(a1, Vec2::splat(20.0)), m.icon.as_deref(), with_alpha(element_color(&element_key(lib, m)), 0.8));
        x += 16.0;
    }
    let (role, rc) = match c.slot {
        Some(k) => (format!("titular, vaga {}", k + 1), SIGNAL),
        None if c.alt => ("alternativa".to_string(), STAR),
        None => ("só em outros guias".to_string(), MUTED),
    };
    let sub = match mate {
        Some(m) => format!("{role} · com {}", loc(&m.name)),
        None => role,
    };
    let right = format!("{}/{}", c.seen, c.guides);
    let rw = p.layout_no_wrap(right.clone(), FontId::monospace(FS_LABEL), MUTED).size().x;
    let tw = rr.right() - x - rw - 14.0;
    text_elided(&p, pos2(x, rr.center().y - 15.0), &format!("Time de {}", loc(&by.name)), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(x, rr.center().y + 1.0), &sub, FontId::proportional(FS_LABEL - 1.0), rc, tw);
    p.text(pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, right, FontId::monospace(FS_LABEL), MUTED);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Ir até {0} no céu · aparece em {1} de {2} guias de {0}", loc(&by.name), c.seen, c.guides), None)
}

pub(super) fn weapon_line(ui: &mut egui::Ui, store: &Store, w: &tethys_sync::model::Weapon, sub: &str) -> egui::Response {
    let col = theme::rarity_gradient(w.rarity).0;
    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter_at(rr);
    p.rect_filled(rr.shrink2(vec2(0.0, 1.0)), R_CONTROL, with_alpha(col, 0.10 * k));
    let c = pos2(rr.left() + 18.0, rr.center().y);
    radial(&p, c, Vec2::splat(30.0), with_alpha(col, 0.18));
    p.circle(c, 15.0, theme::hex_color("#10131C").unwrap_or(CONTROL), Stroke::new(1.0, with_alpha(col, 0.6)));
    if let Some(i) = &w.icon {
        super::paint_object(ui, &store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(26.0)), Color32::WHITE);
    }
    let tw = rr.width() - 46.0;
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y - 15.0), loc(&w.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, k), tw);
    text_elided(&p, pos2(rr.left() + 40.0, rr.center().y + 1.0), &format!("{} · {sub}", "★".repeat(w.rarity as usize)), FontId::proportional(FS_LABEL - 1.0), col, tw);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    super::action_tip(resp, &format!("Abrir {}", loc(&w.name)), None)
}

pub(super) fn sec_head(ui: &mut egui::Ui, c: Color32, title: &str, n: usize) {
    ui.add_space(S4);
    ui.horizontal(|ui| {
        let (d, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        radial(ui.painter(), d.center(), Vec2::splat(12.0), with_alpha(c, 0.4));
        ui.painter().circle_filled(d.center(), 3.5, c);
        ui.label(RichText::new(title.to_uppercase()).size(FS_LABEL - 1.0).color(FAINT).extra_letter_spacing(1.0));
        ui.label(RichText::new(n.to_string()).monospace().size(FS_LABEL).color(MUTED));
    });
    ui.add_space(2.0);
}

/// Painel sem estrela em foco: um resumo do céu em vez de um aviso vazio. Constelações e
/// pontes levam até lá no clique.
pub(super) fn sky_summary(ui: &mut egui::Ui, lib: &Library, st: &SkyState) {
    ui.label(theme::title("O céu agora", FS_PANEL_TITLE));
    ui.label(RichText::new("Passe o mouse ou clique numa estrela: as camadas ligadas desenham as relações dela e a lista aparece aqui.").size(FS_LABEL).color(FAINT));
    let Some(g) = st.graph.as_ref() else { return };
    let in_groups: std::collections::HashSet<u32> = g.groups.iter().flat_map(|x| x.1.iter().copied()).collect();
    let loose = lib.resonators.iter().filter(|r| !in_groups.contains(&r.id)).count();
    ui.add_space(S3);
    ui.label(RichText::new(format!("{} estrelas · {} constelações · {loose} soltas", lib.resonators.len(), g.groups.len())).monospace().size(FS_LABEL).color(MUTED));
    // Uma linha clicável: ponto na cor, texto e um número à direita.
    let row = |ui: &mut egui::Ui, col: Color32, text: &str, n: &str, tip: &str| -> bool {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter_at(r);
        if hov > 0.0 {
            p.rect_filled(r, 6.0, with_alpha(STAR, 0.05 * hov));
        }
        p.circle_filled(pos2(r.left() + 10.0, r.center().y), 3.5, col);
        super::text_elided(&p, pos2(r.left() + 22.0, r.center().y - 8.0), text, FontId::proportional(FS_LABEL + 1.0), mix(TEXT, STAR, hov), r.width() - 70.0);
        p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, n, FontId::monospace(FS_LABEL), FAINT);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        super::action_tip(resp, tip, None).clicked()
    };
    if let Some((sg, sid)) = g.season {
        if let (Some((_, _, name)), Some(r)) = (g.groups.get(sg), lib.resonator(sid)) {
            ui.add_space(S3);
            ui.label(theme::label("TEMPORADA"));
            if row(ui, CONSTELLATION[sg % CONSTELLATION.len()], &format!("{name} · {}", loc(&r.name)), "nova", "A região do Resonator mais novo; o fundo do céu ganha a cor dela. Clique para ir até lá.") {
                send(ui.ctx(), SkyCmd::Focus(sid));
            }
        }
    }
    let mut big: Vec<usize> = (0..g.groups.len()).collect();
    big.sort_by_key(|i| std::cmp::Reverse(g.groups[*i].1.len()));
    ui.add_space(S3);
    ui.label(theme::label("MAIORES CONSTELAÇÕES"));
    for i in big.into_iter().take(5) {
        let (hub, members, name) = &g.groups[i];
        if row(ui, CONSTELLATION[i % CONSTELLATION.len()], name, &members.len().to_string(), "Clique para ir até lá") {
            send(ui.ctx(), SkyCmd::Focus(*hub));
        }
    }
    let mut br: Vec<&(usize, usize, f32)> = g.bridges.iter().filter(|b| b.2 >= BRIDGE_MIN).collect();
    br.sort_by(|a, b| b.2.total_cmp(&a.2));
    if !br.is_empty() {
        ui.add_space(S3);
        ui.label(theme::label("PONTES MAIS FORTES"));
        for &&(a, b, w) in br.iter().take(3) {
            let (Some(ga), Some(gb)) = (g.groups.get(a), g.groups.get(b)) else { continue };
            if row(ui, mix(CONSTELLATION[a % CONSTELLATION.len()], CONSTELLATION[b % CONSTELLATION.len()], 0.5), &format!("{} × {}", ga.2, gb.2), &format!("{:.0}%", w * 100.0), "Os Resonators das duas jogam juntos nos guias (força relativa à maior ponte). Clique para ir até a primeira.") {
                send(ui.ctx(), SkyCmd::Focus(ga.0));
            }
        }
    }
}

pub(super) fn inspector(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, focus: Option<u32>, why: &'static str) {
    let now = ui.input(|i| i.time);
    glass().inner_margin(0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(ui.available_height());
        let Some(r) = focus.and_then(|id| lib.resonator(id)) else {
            egui::Frame::new().inner_margin(S4 as i8).show(ui, |ui| sky_summary(ui, lib, st));
            return;
        };
        let rel = relations(cx.store, lib, r.id);
        let col = element_color(&element_key(lib, r));
        let graph = st.graph.clone();
        let near = graph.as_ref().map(|g| g.neighbors(r.id)).unwrap_or_default();
        let d = cx.store.detail(r.id);

        // --- Cabeçalho com a arte do Resonator (some no vidro) ---
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 168.0), Sense::hover());
        let p = ui.painter_at(hr);
        let corner = egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
        p.rect_filled(hr, corner, with_alpha(col, 0.08));
        radial(&p, pos2(hr.center().x, hr.bottom()), vec2(hr.width(), hr.height() * 0.8), with_alpha(col, 0.22));
        let drew = d.as_ref().and_then(|d| d.art.card.clone()).is_some_and(|a| crate::assets::paint(&p, &cx.store.asset_uri(&a), hr, crate::assets::Fit::Cover, vec2(0.5, 0.15), 12.0, Color32::WHITE));
        if !drew {
            avatar(ui, cx.store, Rect::from_center_size(hr.center() - vec2(0.0, 14.0), Vec2::splat(84.0)), r.icon.as_deref(), col);
        }
        let bg = theme::hex_color("#0B0D14").unwrap_or(BASE);
        vgradient(&p, Rect::from_min_max(pos2(hr.left(), hr.top() + hr.height() * 0.35), hr.max), with_alpha(bg, 0.0), with_alpha(bg, 0.96));
        let fav = cx.favorites.contains(&r.id);
        p.text(pos2(hr.left() + 16.0, hr.bottom() - 40.0), Align2::LEFT_BOTTOM, loc(&r.name), FontId::new(FS_READOUT, theme::strong()), STAR);
        let el = element(lib, r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
        let g = p.text(pos2(hr.left() + 16.0, hr.bottom() - 20.0), Align2::LEFT_BOTTOM, el, FontId::proportional(FS_LABEL + 1.0), col);
        p.text(pos2(g.right() + 8.0, hr.bottom() - 20.0), Align2::LEFT_BOTTOM, "★".repeat(r.rarity as usize), FontId::proportional(FS_LABEL), rarity_color(r.rarity));
        // Motivo do foco, no alto à esquerda.
        let tag = p.layout_no_wrap(why.to_uppercase(), FontId::proportional(FS_LABEL - 2.0), STAR);
        let tr = Rect::from_min_size(hr.min + vec2(12.0, 12.0), tag.size() + vec2(14.0, 8.0));
        p.rect(tr, 9.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(col, 0.5)), egui::StrokeKind::Inside);
        p.galley(tr.min + vec2(7.0, 4.0), tag, STAR);
        // Favoritar no alto à direita.
        let fr = Rect::from_center_size(pos2(hr.right() - 26.0, hr.top() + 26.0), Vec2::splat(30.0));
        let fresp = ui.interact(fr, ui.make_persistent_id(("sky_fav", r.id)), Sense::click());
        let fc = if fav { SIGNAL } else if fresp.hovered() { STAR } else { MUTED };
        p.circle(fr.center(), 15.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(fc, 0.6)));
        p.text(fr.center(), Align2::CENTER_CENTER, if fav { "★" } else { "☆" }, FontId::proportional(15.0), fc);
        if super::action_tip(fresp, if fav { "Tirar dos favoritos" } else { "Favoritar" }, None).clicked() {
            cx.actions.push(Action::ToggleFavorite(r.id));
        }
        // Recolher num mini-card (ao lado do favoritar).
        let mr = Rect::from_center_size(pos2(fr.center().x - 36.0, fr.center().y), Vec2::splat(30.0));
        let mresp = ui.interact(mr, egui::Id::unique("sky_insp_min_btn"), Sense::click());
        let mc = if mresp.hovered() { STAR } else { MUTED };
        p.circle(mr.center(), 15.0, with_alpha(BASE, 0.8), Stroke::new(1.0, with_alpha(mc, 0.6)));
        theme::icon_rotated(&p, mr.center(), theme::icon::CHEVRON_DOWN, 15.0, mc, PI);
        if super::action_tip(mresp, "Recolher o painel", Some("M")).clicked() {
            st.insp_min = true;
        }

        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 4, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Números rápidos.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let cw = (ui.available_width() - 12.0) / 3.0;
                for (v, l, c) in [(rel.calls.len(), "outros times", SIGNAL), (near.len(), "ligações", SYN), (rel.rec_weapons.len(), "armas rec.", WEP)] {
                    let (b, _) = ui.allocate_exact_size(vec2(cw, 46.0), Sense::hover());
                    ui.painter().rect(b, 8.0, with_alpha(c, 0.06), Stroke::new(1.0, with_alpha(c, 0.22)), egui::StrokeKind::Inside);
                    ui.painter().text(pos2(b.left() + 10.0, b.top() + 8.0), Align2::LEFT_TOP, v.to_string(), FontId::new(FS_READOUT - 2.0, theme::strong()), STAR);
                    ui.painter().text(pos2(b.left() + 10.0, b.bottom() - 7.0), Align2::LEFT_BOTTOM, l, FontId::proportional(FS_LABEL - 1.0), MUTED);
                }
            });
            ui.add_space(S2);
            ui.horizontal(|ui| {
                let bw = ui.available_width();
                if ui.add_sized(vec2(bw * 0.62, 32.0), egui::Button::new(RichText::new("Abrir ficha").color(ON_SKY).family(theme::strong())).fill(STAR).corner_radius(8)).clicked() {
                    open_sheet(st, cx, r.id, now, theme::reduced(ui.ctx()));
                }
                let centered = ui.add_sized(vec2(ui.available_width(), 32.0), egui::Button::new(RichText::new("Centralizar").color(TEXT)).fill(with_alpha(CONTROL, 0.8)).corner_radius(8));
                if super::action_tip(centered, "Levar a câmera até esta estrela", None).clicked() {
                    st.fly = Some(r.id);
                }
            });
            ui.add_space(S1);
            let build = ui.add_sized(vec2(ui.available_width(), 30.0), egui::Button::new(RichText::new("Montar time com ela").color(TEXT)).fill(with_alpha(CONTROL, 0.6)).stroke(Stroke::new(1.0, with_alpha(Layer::Mine.color(), 0.35))).corner_radius(8));
            if super::action_tip(build, &format!("Abre Equipes com {} de principal e os colegas dos guias", loc(&r.name)), None).clicked() {
                cx.actions.push(Action::BuildTeam(r.id));
            }
            ui.add_space(S1);
            let ob = ui.add_sized(vec2(ui.available_width(), 30.0), egui::Button::new(RichText::new("Montar build").color(TEXT)).fill(with_alpha(CONTROL, 0.6)).stroke(Stroke::new(1.0, LINE)).corner_radius(8));
            if super::action_tip(ob, &format!("Abre Builds com {}: ecos, sonatas, arma e habilidades do guia", loc(&r.name)), None).clicked() {
                cx.actions.push(Action::OpenBuild(r.id));
            }
            ui.add_space(S1);
            ui.horizontal(|ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                let picking = st.feats.picking == Some(r.id);
                let cmp = ui.add_sized(vec2(half, 30.0), egui::Button::new(RichText::new(if picking { "Escolha a outra…" } else { "Comparar" }).color(TEXT)).fill(with_alpha(CONTROL, if picking { 0.9 } else { 0.6 })).stroke(Stroke::new(1.0, with_alpha(STAR, 0.25))).corner_radius(8));
                if super::action_tip(cmp, "Estrela binária: clique em outra estrela para comparar as duas", Some("Esc cancela")).clicked() {
                    st.feats.picking = if picking { None } else { Some(r.id) };
                    st.feats.compare = None;
                }
                let fd = feats::data(ui.ctx(), cx, lib);
                let wished = fd.wishes.contains(&r.id);
                let well = ui.add_sized(vec2(ui.available_width(), 30.0), egui::Button::new(RichText::new(if wished { "Tirar do poço" } else { "Pôr no poço" }).color(TEXT)).fill(with_alpha(CONTROL, 0.6)).stroke(Stroke::new(1.0, with_alpha(rarity_color(5), 0.35))).corner_radius(8));
                if super::action_tip(well, "Poço dos desejos: cruza a agenda de banners com o seu pity e o planejador do Convene", None).clicked() {
                    let mut w = fd.wishes.clone();
                    if wished {
                        w.retain(|x| *x != r.id);
                    } else {
                        w.push(r.id);
                        st.feats.well_open = true;
                    }
                    feats::set_wishes(ui.ctx(), &w);
                }
            });

            egui::ScrollArea::vertical().id_salt("sky_insp_scroll").auto_shrink([false, false]).show(ui, |ui| {
                let mut pick = None;
                // Arma em foco (clique num planeta): a arma e quem a tem como recomendada.
                if let Some(w) = st.weapon.and_then(|w| lib.weapon(w)) {
                    let usage = cx.store.usage();
                    let u = usage.get(&w.id);
                    let users: Vec<u32> = u.map(|u| u.recommended_by.clone()).unwrap_or_default();
                    sec_head(ui, WEP, "Arma em foco · recomendada para", users.len());
                    if weapon_line(ui, cx.store, w, "duplo clique no planeta abre a arma").clicked() {
                        cx.actions.push(Action::Go(View::Weapon(w.id)));
                    }
                    for id in &users {
                        if let Some(m) = lib.resonator(*id) {
                            let first = u.is_some_and(|u| u.first_for.contains(id));
                            if person(ui, cx.store, lib, m, if first { "1ª recomendada" } else { "recomendada" }, if first { WEP } else { MUTED }, "").clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                // Rota de sinergia.
                if let (Some((a, b)), Some(g)) = (st.route, graph.as_ref()) {
                    if let Some(path) = g.route(a, b) {
                        sec_head(ui, ROUTE, "Rota de sinergia", path.len().saturating_sub(1));
                        for (k, id) in path.iter().enumerate() {
                            if let Some(m) = lib.resonator(*id) {
                                let sub = if k == 0 { "início".to_string() } else { format!("{} guias juntos com o anterior", g.weight(path[k - 1], *id)) };
                                if person(ui, cx.store, lib, m, &sub, ROUTE, &format!("{}", k + 1)).clicked() {
                                    pick = Some(m.id);
                                }
                            }
                        }
                    }
                } else if st.sel.is_some() {
                    ui.add_space(S2);
                    ui.label(RichText::new("Shift+clique em outra estrela traça a rota de sinergia até ela.").color(FAINT).size(FS_LABEL));
                }
                if st.on(Layer::Team) && !rel.team.is_empty() {
                    sec_head(ui, Layer::Team.color(), "Equipe recomendada", rel.team.len());
                    for (main, slot, alts) in &rel.team {
                        if let Some(m) = lib.resonator(*main) {
                            let names: Vec<&str> = alts.iter().filter_map(|a| lib.resonator(*a)).map(|a| loc(&a.name)).collect();
                            let sub = if names.is_empty() { format!("vaga {}", slot + 1) } else { format!("vaga {} · ou {}", slot + 1, names.join(", ")) };
                            if person(ui, cx.store, lib, m, &sub, MUTED, "").clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Weapons) && !rel.rec_weapons.is_empty() {
                    sec_head(ui, WEP, "Armas recomendadas", rel.rec_weapons.len());
                    for (k, wid) in rel.rec_weapons.iter().enumerate() {
                        if let Some(w) = lib.weapon(*wid) {
                            let users = cx.store.usage().get(wid).map_or(0, |u| u.recommended_by.len());
                            let sub = if k == 0 { format!("1ª recomendada · {users} Resonators") } else { format!("{users} Resonators") };
                            if weapon_line(ui, cx.store, w, &sub).clicked() {
                                cx.actions.push(Action::Go(View::Weapon(*wid)));
                            }
                        }
                    }
                }
                if st.mode == Mode::Synergy && st.on(Layer::Synergy) && !near.is_empty() {
                    sec_head(ui, SYN, "Mais ligados · guias juntos", near.len());
                    // Barra = guias em que aparecem juntos, relativa ao mais ligado.
                    let top = near.first().map_or(1, |x| x.1).max(1) as f32;
                    for (id, w) in near.iter().take(6) {
                        if let Some(m) = lib.resonator(*id) {
                            let resp = person(ui, cx.store, lib, m, "", MUTED, &w.to_string());
                            let rr = resp.rect;
                            let track = Rect::from_min_size(pos2(rr.left() + 40.0, rr.center().y + 6.0), vec2(rr.width() - 40.0 - 40.0, 3.0));
                            ui.painter().rect_filled(track, 1.5, with_alpha(SYN, 0.10));
                            ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * (*w as f32 / top), 3.0)), 1.5, with_alpha(SYN, 0.7));
                            if resp.clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Calls) && !rel.calls.is_empty() {
                    sec_head(ui, Layer::Calls.color(), "Outros times", rel.calls.len());
                    for c in &rel.calls {
                        if let Some(m) = lib.resonator(c.by) {
                            let mate = rel.mates.get(&c.by).and_then(|x| lib.resonator(*x));
                            if team_row(ui, cx.store, lib, m, mate, c).clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Farm) && !rel.farm.is_empty() {
                    sec_head(ui, Layer::Farm.color(), "Farm em comum", rel.farm.len());
                    for (id, k) in rel.farm.iter().take(6) {
                        if let Some(m) = lib.resonator(*id) {
                            if person(ui, cx.store, lib, m, "materiais específicos em comum", MUTED, &k.to_string()).clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                }
                if st.on(Layer::Builds) {
                    let (echo, sonata) = rel.build_main;
                    let echo = echo.and_then(|e| lib.echo(e));
                    let sonata = sonata.and_then(|s| lib.sonata(s));
                    sec_head(ui, Layer::Builds.color(), "Mesma build", rel.builds.len());
                    if echo.is_none() && sonata.is_none() {
                        ui.label(RichText::new("O guia dela não traz eco principal nem sonata de 5 peças.").size(FS_LABEL).color(FAINT));
                    } else {
                        // O que é dividido: o eco principal e a sonata, com a arte do jogo.
                        let objs: Vec<(Option<&tethys_sync::model::AssetPath>, &str, &str)> = echo.map(|e| (e.icon.as_ref(), loc(&e.name), "eco principal")).into_iter().chain(sonata.map(|s| (s.icon.as_ref(), loc(&s.name), "sonata · 5 peças"))).collect();
                        for (icon, name, what) in objs {
                            let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                            let c = pos2(rr.left() + 14.0, rr.center().y);
                            ui.painter().circle(c, 12.0, theme::hex_color("#10131C").unwrap_or(CONTROL), Stroke::new(1.0, with_alpha(BUILD, 0.45)));
                            if let Some(i) = icon {
                                super::paint_object(ui, &cx.store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(22.0)), Color32::WHITE);
                            }
                            let p = ui.painter_at(rr);
                            let tw = rr.width() - 34.0;
                            text_elided(&p, pos2(rr.left() + 32.0, rr.center().y - 13.0), name, FontId::new(FS_LABEL, theme::strong()), TEXT, tw);
                            text_elided(&p, pos2(rr.left() + 32.0, rr.center().y + 1.0), what, FontId::proportional(FS_LABEL - 1.0), FAINT, tw);
                        }
                        if rel.builds.is_empty() {
                            ui.label(RichText::new("Ninguém mais usa esse eco nem essa sonata na build do guia.").size(FS_LABEL).color(FAINT));
                        }
                    }
                    for t in rel.builds.iter().take(8) {
                        if let Some(m) = lib.resonator(t.id) {
                            let sub_c = if t.echo && t.sonata { BUILD } else { MUTED };
                            if person(ui, cx.store, lib, m, t.label(), sub_c, "").clicked() {
                                pick = Some(m.id);
                            }
                        }
                    }
                    if rel.builds.len() > 8 {
                        ui.label(RichText::new(format!("e mais {} com a mesma build", rel.builds.len() - 8)).size(FS_LABEL).color(FAINT));
                    }
                }
                if let Some(id) = pick {
                    st.select(Some(id), now);
                    st.fly = Some(id);
                }
            });
        });
    });
}
