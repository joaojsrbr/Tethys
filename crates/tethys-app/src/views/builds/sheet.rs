//! Biblioteca: folha larga no lugar da bancada, com todos os ecos equipáveis, as armas do tipo do
//! Resonator ou a lista de Resonators (janela estreita). Busca, filtros e grade grande, porque o
//! catálogo inteiro não cabe numa aba lateral.

use super::draft::{self, Draft};
use super::*;

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft) {
    let Some(mut sh) = st.sheet.clone() else { return };
    let k = if env.reduced { 1.0 } else { ease_out(progress(ui.ctx(), sh.t0, ENTER)) };
    // Fundo opaco imediato (a bancada não aparece por trás) e o conteúdo subindo.
    ui.painter().rect_filled(ui.max_rect(), 0.0, with_alpha(SHELL, 0.55 + 0.45 * k.min(1.0)));
    let mut close = false;
    let mut picked = false;
    let top = egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: (S5 + 10.0 * (1.0 - k)) as i8, bottom: S3 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        crate::motion::with_opacity(ui, k, |ui| {
            let (label, title) = match sh.kind {
                SheetKind::Echo(i) => {
                    let free = env.es.map(|es| format!(" · custo livre {} de {}", draft::cost_free(env.lib, es, d, i), es.total_cost)).unwrap_or_default();
                    (format!("Encaixe {:02}{free}", i + 1), "Biblioteca de ecos")
                }
                SheetKind::Weapon => (format!("Arma de {}", loc(&env.r.name)), "Arsenal"),
                SheetKind::Resonator => ("Arquivo de builds".to_string(), "Resonators"),
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    kicker(ui, &label);
                    ui.label(RichText::new(title).size(FS_PAGE - 2.0).family(theme::display()).color(STAR));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_btn(ui, theme::icon::X, "Voltar à bancada", Some("Esc"), true).clicked() {
                        close = true;
                    }
                });
            });
            let sub = match sh.kind {
                SheetKind::Echo(_) => format!("{} que podem sair dourados (5★). Qualquer um serve em qualquer encaixe; o custo total da formação não pode passar do limite.", plural(env.pool.len(), "eco", "ecos")),
                SheetKind::Weapon => "Armas do mesmo tipo do Resonator, da maior raridade para a menor.".to_string(),
                SheetKind::Resonator => "Escolha de quem montar a build.".to_string(),
            };
            note(ui, &sub, MUTED);
            ui.add_space(S3);
            let hint = match sh.kind {
                SheetKind::Echo(_) => "Buscar eco pelo nome",
                SheetKind::Weapon => "Buscar arma pelo nome",
                SheetKind::Resonator => "Buscar Resonator",
            };
            let search = search_field(ui, &mut sh.q, hint, f32::INFINITY);
            if sh.focus {
                search.request_focus();
                sh.focus = false;
            }
            // ↓ sai da busca direto para a grade (`ListKeys` pega a mesma seta).
            if search.has_focus() && ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                search.surrender_focus();
            }
            ui.add_space(S2);
            match sh.kind {
                SheetKind::Echo(_) => echo_filters(ui, cx, env, d, &mut sh),
                SheetKind::Weapon => weapon_filters(ui, env, &mut sh),
                SheetKind::Resonator => {}
            }
        });
    });
    let line_y = top.response.rect.bottom();
    ui.painter().hline(ui.max_rect().x_range(), line_y, Stroke::new(1.0, LINE));
    egui::ScrollArea::vertical().id_salt(("builds_sheet", format!("{:?}", sh.kind))).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S3 as i8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut keys = ListKeys::begin(ui, &format!("builds_sheet{:?}", sh.kind));
            crate::motion::with_opacity(ui, k, |ui| match sh.kind {
                SheetKind::Echo(i) => picked = echo_results(ui, cx, st, env, d, &mut sh, i, &mut keys),
                SheetKind::Weapon => picked = weapon_results(ui, cx, st, env, d, &mut sh, &mut keys),
                SheetKind::Resonator => picked = resonator_results(ui, cx, st, env, &mut sh, &mut keys),
            });
            if !picked {
                keys.end(ui.ctx());
            }
        });
    });
    if close || picked {
        st.sheet = None;
    } else if st.sheet.is_some() {
        st.sheet = Some(sh);
    }
}

// ---------------------------------------------------------------------------
// Ecos
// ---------------------------------------------------------------------------

fn echo_matches(env: &Env, sh: &Sheet, e: &Echo) -> bool {
    let q = fold(sh.q.trim());
    (q.is_empty() || e.name.values().any(|n| fold(n).contains(&q))) && sh.cost.is_none_or(|c| draft::echo_cost(e) == c) && sh.sonata.is_none_or(|s| e.sonatas.contains(&s)) && env.pool.iter().any(|p| p.id == e.id)
}

fn echo_filters(ui: &mut egui::Ui, cx: &Ctx, env: &Env, d: &Draft, sh: &mut Sheet) {
    let costs = [None, Some(4u8), Some(3), Some(1)];
    let count = |c: Option<u8>| env.pool.iter().filter(|e| c.is_none_or(|c| draft::echo_cost(e) == c)).count();
    let labels: Vec<String> = costs.iter().map(|c| match c {
        None => format!("Todos  {}", count(None)),
        Some(c) => format!("Custo {c}  {}", count(Some(*c))),
    }).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let cur = costs.iter().position(|c| *c == sh.cost).unwrap_or(0);
    if let Some(i) = segmented(ui, "builds_sheet_cost", &refs, cur) {
        sh.cost = costs[i];
    }
    ui.add_space(S2);
    // Sonatas: ícones redondos (a da peça marcada); a escolhida mostra o nome.
    let piece = match sh.kind {
        SheetKind::Echo(i) => d.slots.get(i).and_then(|s| s.sonata),
        _ => None,
    };
    let mut sons: Vec<&tethys_sync::model::Sonata> = env.lib.sonatas.iter().filter(|s| env.pool.iter().any(|e| e.sonatas.contains(&s.id))).collect();
    sons.sort_by_key(|s| (Some(s.id) != piece, std::cmp::Reverse(s.id)));
    ui.horizontal_wrapped(|ui| {
        ui.set_max_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        if chip(ui, cx.store, sh.sonata.is_none(), None, None, "Todas as sonatas", None).clicked() {
            sh.sonata = None;
        }
        for so in sons {
            let on = sh.sonata == Some(so.id);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
            let p = ui.painter();
            p.circle(rect.center(), 14.5, mix(mix(BASE, CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(if Some(so.id) == piece { with_alpha(STAR, 0.45) } else { LINE }, STAR, k)));
            if let Some(i) = &so.icon {
                paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(rect.center(), Vec2::splat(20.0)), Color32::WHITE);
            }
            let kick = if Some(so.id) == piece { "Sonata · desta peça" } else { "Sonata" };
            let body = so.effects.iter().map(|e| format!("{}{}", e.pieces.map_or(String::new(), |n| format!("**{n} peças** ")), unfilled_params(&e.text).0)).collect::<Vec<_>>().join("\n");
            if rich_tip(resp, Some(kick), loc(&so.name), &body, Some("Clique para filtrar")).clicked() {
                sh.sonata = if on { None } else { Some(so.id) };
            }
        }
    });
    if let Some(so) = sh.sonata.and_then(|s| env.lib.sonata(s)) {
        ui.add_space(S1);
        ui.label(RichText::new(format!("Só {}", loc(&so.name))).size(FS_LABEL).color(TEXT));
    }
}

/// Uma grade de ecos. Devolve o escolhido.
#[allow(clippy::too_many_arguments)]
fn echo_grid(ui: &mut egui::Ui, grid: &str, cx: &Ctx, env: &Env, d: &Draft, i: usize, list: &[&Echo], guide_echo: Option<u32>, free: Option<i64>, keys: &mut ListKeys) -> Option<u32> {
    let w = fill_width(ui.available_width(), 136.0, S2);
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for e in list {
            let cost = draft::echo_cost(e);
            let elsewhere = d.slots.iter().enumerate().find(|(j, s)| *j != i && s.echo == Some(e.id)).map(|(j, _)| j);
            let over = free.is_some_and(|f| cost as i64 > f);
            let current = d.slots.get(i).and_then(|s| s.echo) == Some(e.id);
            // Arte + nome + linha de classe/sonatas, com a mesma margem em cima e embaixo.
            let side = (w - 20.0).min(118.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w, 10.0 + side + 8.0 + 26.0 + 19.0), Sense::hover());
            // Id da grade + eco: o mesmo eco aparece em "Sugeridos" e no grupo do custo dele, e as
            // duas grades dividem o `scope_id`. Com id repetido, só o último recebe o clique.
            let resp = ui.interact(rect, ui.scope_id().with(("builds_tile", grid, e.id)), Sense::click());
            keys.item(ui, e.id, &resp);
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let a = if over { 0.5 } else { 1.0 };
            let r = rect.translate(vec2(0.0, -2.0 * hov));
            let p = ui.painter();
            p.rect(r, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, if current { 1.0 } else { 0.0 }), Stroke::new(1.0, mix(LINE, with_alpha(STAR, 0.4), hov.max(if current { 1.0 } else { 0.0 }))), egui::StrokeKind::Inside);
            let ar = Rect::from_center_size(pos2(r.center().x, r.top() + 10.0 + side / 2.0), Vec2::splat(side));
            if let Some(icon) = &e.icon {
                paint_object(ui, &cx.store.asset_uri(icon), ar.shrink(side * 0.06), with_alpha(Color32::WHITE, a));
            }
            let p = ui.painter();
            let tag = if Some(e.id) == guide_echo { Some("guia".to_string()) } else { elsewhere.map(|j| format!("no {:02}", j + 1)) };
            if let Some(t) = tag {
                let g = p.layout_no_wrap(t, FontId::proportional(FS_LABEL - 1.0), STAR);
                let tr = Rect::from_min_size(r.min + vec2(7.0, 7.0), g.size() + vec2(10.0, 4.0));
                p.rect(tr, 8.0, with_alpha(BASE, 0.85), Stroke::new(1.0, with_alpha(STAR, 0.2)), egui::StrokeKind::Inside);
                p.galley(tr.min + vec2(5.0, 2.0), g, STAR);
            }
            let y = ar.bottom() + 8.0;
            text_elided(p, pos2(r.left() + 10.0, y), loc(&e.name), FontId::new(FS_LABEL + 0.5, theme::strong()), with_alpha(STAR, a), r.width() - 20.0);
            // Classe e custo à esquerda; as sonatas do eco na mesma linha, encostadas à direita.
            let sons_n = e.sonatas.iter().take(4).count() as f32;
            let row_y = y + 26.0;
            text_elided(p, pos2(r.left() + 10.0, row_y - 7.0), &format!("{} · C{cost}", draft::class_name(e.class)), FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, a), (r.width() - 24.0 - sons_n * 20.0).max(24.0));
            for (k, sid) in e.sonatas.iter().take(4).enumerate() {
                if let Some(icon) = env.lib.sonata(*sid).and_then(|s| s.icon.as_deref()) {
                    let c = pos2(r.right() - 18.0 - (sons_n - 1.0 - k as f32) * 20.0, row_y);
                    ui.painter().circle_filled(c, 9.0, CONTROL);
                    paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(c, Vec2::splat(15.0)), with_alpha(Color32::WHITE, a));
                }
            }
            let skill =cx.store.echo_detail(e.id).filter(|_| resp.hovered()).and_then(|x| x.skill_short.clone()).map(|s| unfilled_params(&s).0).unwrap_or_default();
            let sons = e.sonatas.iter().filter_map(|s| env.lib.sonata(*s)).map(|s| loc(&s.name)).collect::<Vec<_>>().join(", ");
            let body = if over { format!("**Passa do custo livre** (custo {cost}).\n{skill}") } else { format!("{skill}\n\nSonatas: {sons}") };
            if rich_tip(resp, Some(&format!("{} · custo {cost}", draft::class_name(e.class))), loc(&e.name), body.trim(), Some("Clique para pôr no encaixe")).clicked() {
                out = Some(e.id);
            }
        }
    });
    out
}

fn group_label(ui: &mut egui::Ui, title: &str, aside: &str) {
    ui.add_space(S3);
    ui.horizontal(|ui| {
        ui.label(theme::label(title).color(TEXT));
        ui.label(RichText::new(aside).size(FS_LABEL).color(FAINT));
    });
    ui.add_space(S2);
}

#[allow(clippy::too_many_arguments)]
fn echo_results(ui: &mut egui::Ui, cx: &Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, sh: &mut Sheet, i: usize, keys: &mut ListKeys) -> bool {
    let free = env.es.map(|es| draft::cost_free(env.lib, es, d, i));
    let guide_echo = env.base.slots.get(i).and_then(|b| b.echo);
    let piece = d.slots.get(i).and_then(|s| s.sonata);
    let planned = d.slots.get(i).map_or(0, |s| s.cost);
    let sort = |v: &mut Vec<&Echo>| v.sort_by(|a, b| b.class.cmp(&a.class).then_with(|| loc(&a.name).cmp(loc(&b.name))));
    let mut pick = None;
    let unfiltered = sh.q.trim().is_empty() && sh.cost.is_none() && sh.sonata.is_none();
    if unfiltered {
        // Sugeridos: o do guia e os da sonata desta peça no custo planejado.
        let mut sug: Vec<&Echo> = env.pool.iter().copied().filter(|e| Some(e.id) == guide_echo || piece.is_some_and(|s| e.sonatas.contains(&s) && draft::echo_cost(e) == planned)).collect();
        sug.sort_by(|a, b| (Some(a.id) != guide_echo).cmp(&(Some(b.id) != guide_echo)).then(b.class.cmp(&a.class)).then_with(|| loc(&a.name).cmp(loc(&b.name))));
        if !sug.is_empty() {
            let aside = piece.and_then(|s| env.lib.sonata(s)).map_or(String::new(), |s| format!("o do guia e os de {} no custo {planned}", loc(&s.name)));
            group_label(ui, "Sugeridos para esta peça", &aside);
            pick = pick.or(echo_grid(ui, "sugeridos", cx, env, d, i, &sug, guide_echo, free, keys));
        }
        for c in [4u8, 3, 1] {
            let mut v: Vec<&Echo> = env.pool.iter().copied().filter(|e| draft::echo_cost(e) == c).collect();
            sort(&mut v);
            group_label(ui, &format!("Custo {c}"), &plural(v.len(), "eco", "ecos"));
            pick = pick.or(echo_grid(ui, "todos", cx, env, d, i, &v, guide_echo, free, keys));
        }
    } else {
        let mut v: Vec<&Echo> = env.pool.iter().copied().filter(|e| echo_matches(env, sh, e)).collect();
        sort(&mut v);
        group_label(ui, "Resultados", &format!("{} de {}", v.len(), env.pool.len()));
        if v.is_empty() && empty_filtered(ui, "Nenhum eco", "Nada passa na busca e nos filtros escolhidos.") {
            sh.q.clear();
            sh.cost = None;
            sh.sonata = None;
        }
        pick = echo_grid(ui, "todos", cx, env, d, i, &v, guide_echo, free, keys);
    }
    match pick {
        Some(id) => {
            draft::assign_echo(env.lib, env.es, &env.base, d, i, id);
            st.set_target(Target::Slot(i), env.now);
            true
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Armas
// ---------------------------------------------------------------------------

fn weapon_filters(ui: &mut egui::Ui, env: &Env, sh: &mut Sheet) {
    let mut rars: Vec<u8> = env.lib.weapons.iter().filter(|w| w.weapon_type_id == env.r.weapon_type_id).map(|w| w.rarity).collect();
    rars.sort_unstable_by(|a, b| b.cmp(a));
    rars.dedup();
    let opts: Vec<Option<u8>> = std::iter::once(None).chain(rars.into_iter().map(Some)).collect();
    let labels: Vec<String> = opts.iter().map(|r| r.map_or("Todas".to_string(), |r| format!("{r}★"))).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let cur = opts.iter().position(|r| *r == sh.rarity).unwrap_or(0);
    if let Some(i) = segmented(ui, "builds_sheet_rar", &refs, cur) {
        sh.rarity = opts[i];
    }
}

fn weapon_results(ui: &mut egui::Ui, cx: &Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, sh: &mut Sheet, keys: &mut ListKeys) -> bool {
    let q = fold(sh.q.trim());
    let mut list: Vec<&tethys_sync::model::Weapon> = env
        .lib
        .weapons
        .iter()
        .filter(|w| w.weapon_type_id == env.r.weapon_type_id && sh.rarity.is_none_or(|r| w.rarity == r) && (q.is_empty() || w.name.values().any(|n| fold(n).contains(&q))))
        .collect();
    list.sort_by_key(|w| (std::cmp::Reverse(w.rarity), w.source_order));
    group_label(ui, "Armas", &format!("{} do tipo", list.len()));
    if list.is_empty() {
        if empty_filtered(ui, "Nenhuma arma", "Nada passa na busca e na raridade escolhida.") {
            sh.q.clear();
            sh.rarity = None;
        }
        return false;
    }
    let guide: Vec<u32> = env.guide.as_ref().map(|g| g.weapons.clone()).unwrap_or_default();
    let w = fill_width(ui.available_width(), 150.0, S2);
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for wp in list {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 196.0), Sense::hover());
            let resp = ui.interact(rect, ui.scope_id().with(("builds_wtile", wp.id)), Sense::click());
            keys.item(ui, wp.id, &resp);
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let current = d.weapon == Some(wp.id);
            let r = rect.translate(vec2(0.0, -2.0 * hov));
            ui.painter().rect(r, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, if current { 1.0 } else { 0.0 }), Stroke::new(1.0, mix(LINE, with_alpha(STAR, 0.4), hov)), egui::StrokeKind::Inside);
            let side = (w - 20.0).min(124.0);
            let ar = Rect::from_center_size(pos2(r.center().x, r.top() + 10.0 + side / 2.0), Vec2::splat(side));
            weapon_art(ui, cx.store, wp, ar);
            let p = ui.painter();
            if let Some(k) = guide.iter().position(|g| *g == wp.id) {
                let g = p.layout_no_wrap(format!("{}ª do guia", k + 1), FontId::proportional(FS_LABEL - 1.0), STAR);
                let tr = Rect::from_min_size(r.min + vec2(7.0, 7.0), g.size() + vec2(10.0, 4.0));
                p.rect(tr, 8.0, with_alpha(BASE, 0.85), Stroke::new(1.0, with_alpha(STAR, 0.2)), egui::StrokeKind::Inside);
                p.galley(tr.min + vec2(5.0, 2.0), g, STAR);
            }
            let y = ar.bottom() + 8.0;
            text_elided(p, pos2(r.left() + 10.0, y), loc(&wp.name), FontId::new(FS_LABEL + 0.5, theme::strong()), STAR, r.width() - 20.0);
            p.text(pos2(r.left() + 10.0, y + 18.0), Align2::LEFT_TOP, stars(wp.rarity), FontId::proportional(FS_LABEL - 1.0), theme::rarity_color(wp.rarity));
            let stats = weapon_stats(cx.store, wp.id);
            let line = stats.iter().take(2).map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(" · ");
            text_elided(ui.painter(), pos2(r.left() + 10.0, y + 34.0), &line, FontId::proportional(FS_LABEL - 1.0), MUTED, r.width() - 20.0);
            let det = cx.store.weapon_detail(wp.id).filter(|_| resp.hovered());
            let body = det.as_ref().and_then(|x| x.passive.clone()).map(|t| unfilled_params(&t).0).unwrap_or_else(|| line.clone());
            let kick = det.as_ref().and_then(|x| x.passive_name.clone()).unwrap_or_else(|| stars(wp.rarity));
            if rich_tip(resp, Some(&kick), loc(&wp.name), &body, Some("Clique para equipar")).clicked() {
                pick = Some(wp.id);
            }
        }
    });
    match pick {
        Some(id) => {
            d.weapon = Some(id);
            st.set_target(Target::Weapon, env.now);
            true
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Resonators (janela estreita, sem a coluna do arquivo)
// ---------------------------------------------------------------------------

fn resonator_results(ui: &mut egui::Ui, cx: &Ctx, st: &mut BuildsState, env: &Env, sh: &mut Sheet, keys: &mut ListKeys) -> bool {
    let order = list_order(env.lib);
    let list = visible(env.lib, &order, &sh.q, &BTreeSet::new());
    if list.is_empty() {
        if empty_filtered(ui, "Ninguém com esse nome", "Nenhum Resonator bate com a busca.") {
            sh.q.clear();
        }
        return false;
    }
    let w = fill_width(ui.available_width(), 120.0, S2);
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for id in list {
            let Some(r) = env.lib.resonator(id) else { continue };
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 112.0), Sense::click());
            keys.item(ui, id, &resp);
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let on = st.sel == Some(id);
            let tint = element_color(&element_key(env.lib, r));
            ui.painter().rect(rect, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, if on { 1.0 } else { 0.0 }), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
            avatar(ui, cx.store, Rect::from_center_size(pos2(rect.center().x, rect.top() + 38.0), Vec2::splat(56.0)), r.icon.as_deref(), tint);
            let p = ui.painter();
            let name = loc(&r.name);
            let g = p.layout_no_wrap(name.to_owned(), FontId::new(FS_LABEL + 0.5, theme::strong()), STAR);
            let nw = g.size().x.min(rect.width() - 12.0);
            text_elided(p, pos2(rect.center().x - nw / 2.0, rect.top() + 72.0), name, FontId::new(FS_LABEL + 0.5, theme::strong()), STAR, rect.width() - 12.0);
            // Com build sua, isso importa mais que a raridade (não há coluna do arquivo aqui).
            let (sub, c) = if st.saved.contains_key(&id) { ("sua build".to_string(), TEXT) } else { (stars(r.rarity), theme::rarity_color(r.rarity)) };
            p.text(pos2(rect.center().x, rect.top() + 90.0), Align2::CENTER_TOP, sub, FontId::proportional(FS_LABEL - 1.0), c);
            if resp.clicked() {
                pick = Some(id);
            }
        }
    });
    match pick {
        Some(id) => {
            st.select(id, env.now);
            true
        }
        None => false,
    }
}
