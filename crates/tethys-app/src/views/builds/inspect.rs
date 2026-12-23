//! Inspetor: edita o que está selecionado na bancada (personagem, arma ou um encaixe).

use super::draft::{self, Draft, Sub};
use super::*;
use crate::app::{Action, View};

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft) {
    match st.target {
        Target::Char => char_panel(ui, cx, st, env, d),
        Target::Weapon => weapon_panel(ui, cx, st, env, d),
        Target::Slot(i) if i < d.slots.len() => slot_panel(ui, cx, st, env, d, i),
        Target::Slot(_) => st.target = Target::Char,
    }
}

fn body<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: S4 as i8, bottom: S5 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

/// Seção do inspetor: rótulo com um complemento à direita, conteúdo abaixo.
fn sec(ui: &mut egui::Ui, label: &str, aside: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(S4);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
    let p = ui.painter();
    p.text(r.left_center(), Align2::LEFT_CENTER, label.to_uppercase(), FontId::proportional(FS_LABEL - 1.0), FAINT);
    if let Some(a) = aside {
        p.text(r.right_center(), Align2::RIGHT_CENTER, a, FontId::proportional(FS_LABEL - 1.0), MUTED);
    }
    ui.add_space(S2);
    add(ui);
}

/// Meta do guia com a sua build: nome, "sua / meta", uma régua fina do quanto já chegou e quanto
/// falta (verde quando chegou).
fn meta_row(ui: &mut egui::Ui, k: &str, kc: Color32, have: &str, goal: &str, frac: f32, missing: Option<String>) {
    let w = ui.available_width();
    // Quem ainda não chegou ganha uma linha a mais com o que falta.
    let (r, resp) = ui.allocate_exact_size(vec2(w, if missing.is_some() { 50.0 } else { 36.0 }), Sense::hover());
    let p = ui.painter();
    let done = missing.is_none();
    let goal_g = p.layout_no_wrap(format!(" / {goal}"), FontId::monospace(FS_LABEL), FAINT);
    let have_g = p.layout_no_wrap(have.to_owned(), FontId::monospace(FS_CONTROL), if done { CALM } else { STAR });
    let gx = r.right() - goal_g.size().x;
    let ty = r.top() + 12.0;
    p.galley(pos2(gx, ty - goal_g.size().y / 2.0), goal_g, FAINT);
    let hw = have_g.size().x;
    p.galley(pos2(gx - hw, ty - have_g.size().y / 2.0), have_g, STAR);
    text_elided(p, pos2(r.left(), ty - 8.0), k, FontId::proportional(FS_CONTROL), kc, r.width() - (r.right() - gx) - hw - S3);
    let track = Rect::from_min_size(pos2(r.left(), r.top() + 26.0), vec2(w, 3.0));
    p.rect_filled(track, 1.5, with_alpha(LINE_STRONG, 0.5));
    let fill = Rect::from_min_size(track.min, vec2(w * frac.clamp(0.0, 1.0), 3.0));
    p.rect_filled(fill, 1.5, if done { CALM } else { with_alpha(kc, 0.85) });
    if let Some(m) = &missing {
        p.text(pos2(r.right(), track.bottom() + 3.0), Align2::RIGHT_TOP, format!("faltam {m}"), FontId::new(FS_LABEL, theme::strong()), SIGNAL);
    }
    rich_tip(resp, Some("Meta do guia"), k, &format!("Sua build: **{have}** · meta: **{goal}**{}", missing.as_ref().map_or(" · chegou".to_string(), |m| format!(" · faltam {m}"))), None);
}

/// Linha chave → valor.
fn kv(ui: &mut egui::Ui, k: &str, v: &str, kc: Color32) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    let p = ui.painter();
    let vg = p.layout_no_wrap(v.to_owned(), FontId::monospace(FS_CONTROL), STAR);
    let vw = vg.size().x;
    p.galley(pos2(r.right() - vw, r.center().y - vg.size().y / 2.0), vg, STAR);
    text_elided(p, pos2(r.left(), r.center().y - 8.0), k, FontId::proportional(FS_CONTROL), kc, r.width() - vw - S3);
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0, with_alpha(LINE, 0.6)));
}

// ---------------------------------------------------------------------------
// Personagem
// ---------------------------------------------------------------------------

fn char_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &Draft) {
    let r = env.r;
    let tint = env.tint();
    // Arte de corpo inteiro no topo, sumindo no fundo do painel.
    let w = ui.available_width();
    let (art, _) = ui.allocate_exact_size(vec2(w, 300.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(art, 0.0, with_alpha(tint, 0.06));
    let pic = env.detail.as_ref().and_then(|d| d.art.card.clone().or_else(|| d.art.portrait.clone()));
    if let Some(a) = pic {
        paint_cover(ui, &cx.store.asset_uri(&a), art, art, vec2(0.5, 0.15), Color32::WHITE);
    }
    vgradient(ui.painter(), Rect::from_min_max(pos2(art.left(), art.bottom() - 120.0), art.max), with_alpha(SHELL, 0.0), SHELL);
    body(ui, |ui| {
        ui.add_space(-56.0);
        kicker(ui, "Personagem");
        ui.label(RichText::new(loc(&r.name)).size(FS_PAGE - 4.0).family(theme::display()).color(STAR));
        ui.horizontal(|ui| {
            let el = env.lib.element(r.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default();
            ui.label(RichText::new(el).color(tint).size(FS_CONTROL));
            ui.label(RichText::new(stars(r.rarity)).color(theme::rarity_color(r.rarity)).size(FS_CONTROL));
        });
        sec(ui, "Resumo da build", None, |ui| {
            let mut sets: Vec<(u32, usize)> = vec![];
            for s in d.slots.iter().filter_map(|s| s.sonata) {
                match sets.iter_mut().find(|x| x.0 == s) {
                    Some(x) => x.1 += 1,
                    None => sets.push((s, 1)),
                }
            }
            let mut any = false;
            for (sid, n) in sets {
                let Some(so) = env.lib.sonata(sid) else { continue };
                any = true;
                let sub = format!("Sonata · {}", plural(n, "peça", "peças"));
                opt_row(ui, egui::Id::unique(("builds_sum_son", sid)), false, loc(&so.name), &sub, None, |ui, ar| {
                    ui.painter().rect_filled(ar, R_CONTROL, CONTROL);
                    if let Some(i) = &so.icon {
                        paint_icon(ui, &cx.store.asset_uri(i), ar.shrink(6.0), Color32::WHITE);
                    }
                });
                ui.add_space(S1);
            }
            if let Some(e) = d.slots.first().and_then(|s| s.echo).and_then(|id| env.lib.echo(id)) {
                any = true;
                let sub = format!("Encaixe 01 · {} · custo {}", draft::class_name(e.class), draft::echo_cost(e));
                if opt_row(ui, egui::Id::unique("builds_sum_main"), false, loc(&e.name), &sub, None, |ui, ar| echo_art(ui, cx.store, e, ar, Color32::WHITE)).clicked() {
                    st.set_target(Target::Slot(0), env.now);
                }
                ui.add_space(S1);
            }
            if let Some(w) = d.weapon.and_then(|id| env.lib.weapon(id)) {
                any = true;
                let stats = weapon_stats(cx.store, w.id);
                let sub = format!("Arma · {}", stats.first().map(|(n, v)| format!("{n} {v}")).unwrap_or_default());
                if opt_row(ui, egui::Id::unique("builds_sum_weapon"), false, loc(&w.name), &sub, None, |ui, ar| weapon_art(ui, cx.store, w, ar)).clicked() {
                    st.set_target(Target::Weapon, env.now);
                }
            }
            if !any {
                note(ui, "Nada escolhido ainda.", MUTED);
            }
        });
        if let Some(g) = env.guide.as_ref().filter(|g| !g.targets.is_empty()) {
            // Com a ficha e as tabelas dos ecos: a sua build ao lado de cada meta (total estimado).
            let est = match (env.es, env.detail.as_deref()) {
                (Some(es), Some(det)) => {
                    let wd = d.weapon.and_then(|w| cx.store.weapon_detail(w));
                    Some((draft::stats_base(env.lib, det, wd.as_deref()), draft::sums(env.lib, es, d)))
                }
                _ => None,
            };
            sec(ui, "Metas de atributo do guia", Some(if est.is_some() { "sua build / meta" } else { "build completa" }), |ui| {
                for t in &g.targets {
                    let label = t.stat.key.as_deref().map_or_else(|| t.stat.en.clone(), |k| draft::stat_label(env.lib, k));
                    let kc = t.stat.key.as_deref().and_then(draft::element_of_key).and_then(|id| env.lib.element(id)).map_or(TEXT, |e| element_color(&e.key));
                    let amount = t.amount.replace(".0%", "%").replace('.', ",");
                    match (&est, t.stat.key.as_deref(), draft::target_value(&t.amount)) {
                        (Some((base, rows)), Some(key), Some(goal)) if goal > 0.0 => {
                            let pct = t.amount.contains('%');
                            let have = draft::estimate(base, rows, key);
                            meta_row(ui, &label, kc, &draft::fmt(have, pct), &amount, (have / goal) as f32, if have + 1e-6 >= goal { None } else { Some(draft::fmt(goal - have, pct)) });
                        }
                        _ => kv(ui, &label, &amount, kc),
                    }
                }
                if est.is_some() {
                    ui.add_space(S2);
                    note(ui, "Estimativa: personagem e arma no nível 90, todos os nós de atributo e os ecos da sua build. Fora: efeitos de sonata, passiva da arma, cadeia e buffs.", FAINT);
                }
            });
        }
        ui.add_space(S4);
        if action_tip(pill(ui, "Abrir ficha completa", Btn::Ghost, true), "Kit, sequência, materiais e equipe", None).clicked() {
            cx.actions.push(Action::Go(View::Resonator(r.id)));
        }
    });
}

// ---------------------------------------------------------------------------
// Arma
// ---------------------------------------------------------------------------

fn weapons_of_type<'a>(env: &Env<'a>) -> Vec<&'a tethys_sync::model::Weapon> {
    env.lib.weapons.iter().filter(|w| w.weapon_type_id == env.r.weapon_type_id).collect()
}

fn weapon_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft) {
    let wp = d.weapon.and_then(|id| env.lib.weapon(id));
    let w = ui.available_width();
    let (art, _) = ui.allocate_exact_size(vec2(w, 220.0), Sense::hover());
    let p = ui.painter();
    match wp {
        Some(wp) => {
            let (a, b) = theme::rarity_gradient(wp.rarity);
            theme::gradient(p, art, with_alpha(a, 0.22), with_alpha(b, 0.06), false);
            let big = cx.store.weapon_detail(wp.id).and_then(|x| x.art.clone()).or_else(|| wp.icon.clone());
            if let Some(i) = big {
                paint_object(ui, &cx.store.asset_uri(&i), art.shrink(26.0), Color32::WHITE);
            }
        }
        None => {
            p.rect_filled(art, 0.0, CONTROL);
            p.text(art.center(), Align2::CENTER_CENTER, "Nenhuma arma escolhida", FontId::proportional(FS_CONTROL), FAINT);
        }
    }
    vgradient(ui.painter(), Rect::from_min_max(pos2(art.left(), art.bottom() - 60.0), art.max), with_alpha(SHELL, 0.0), SHELL);
    let list = weapons_of_type(env);
    body(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                kicker(ui, "Arma");
                ui.label(RichText::new(wp.map_or("Escolher arma", |w| loc(&w.name))).size(FS_PAGE - 6.0).family(theme::display()).color(STAR));
                if let Some(w) = wp {
                    ui.label(RichText::new(stars(w.rarity)).color(theme::rarity_color(w.rarity)));
                }
            });
            if wp.is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, "Remover", Btn::Ghost, true).clicked() {
                        offer_undo(ui.ctx(), env.r.id, "Arma removida", d);
                        d.weapon = None;
                    }
                });
            }
        });
        if let Some(w) = wp {
            let stats = weapon_stats(cx.store, w.id);
            let lvl = cx.store.weapon_detail(w.id).and_then(|x| x.stats.first().and_then(|s| s.levels.last()).map(|l| l.level));
            if !stats.is_empty() {
                sec(ui, "Atributos", lvl.map(|l| format!("Nv. {l}")).as_deref(), |ui| {
                    for (k, (n, v)) in stats.iter().enumerate() {
                        kv(ui, &if k == 0 { format!("{n} base") } else { n.clone() }, v, TEXT);
                    }
                });
            }
            if let Some(det) = cx.store.weapon_detail(w.id).filter(|x| x.passive.is_some()) {
                sec(ui, det.passive_name.as_deref().unwrap_or("Passiva"), Some("refinamento 1 a 5"), |ui| {
                    let (t, _) = unfilled_params(det.passive.as_deref().unwrap_or_default());
                    rich_text(ui, &t, FS_LABEL + 0.5, TEXT, egui::FontFamily::Proportional);
                });
            }
        }
        sec(ui, if wp.is_some() { "Trocar arma" } else { "Escolher arma" }, Some(&plural(list.len(), "arma do tipo", "armas do tipo")), |ui| {
            if pill(ui, &format!("Abrir arsenal  {}", list.len()), Btn::Primary, true).clicked() {
                st.open_sheet(SheetKind::Weapon, env.now, None);
            }
        });
        if let Some(g) = &env.guide {
            let guide: Vec<_> = g.weapons.iter().filter_map(|id| env.lib.weapon(*id)).collect();
            if !guide.is_empty() {
                sec(ui, "Armas do guia", Some("na ordem do guia"), |ui| {
                    for (k, gw) in guide.iter().enumerate() {
                        let stats = weapon_stats(cx.store, gw.id);
                        let sub = format!("{} · {}", stars(gw.rarity), stats.iter().take(2).map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(" · "));
                        if opt_row(ui, egui::Id::unique(("builds_gw", gw.id)), d.weapon == Some(gw.id), loc(&gw.name), &sub, Some(&format!("{}ª", k + 1)), |ui, ar| weapon_art(ui, cx.store, gw, ar)).clicked() {
                            d.weapon = Some(gw.id);
                        }
                        ui.add_space(S1);
                    }
                });
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Encaixe
// ---------------------------------------------------------------------------

fn slot_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, i: usize) {
    let e = d.slots[i].echo.and_then(|id| env.lib.echo(id));
    let so = d.slots[i].sonata.and_then(|id| env.lib.sonata(id));
    let cost = draft::slot_cost(env.lib, &d.slots[i]);
    let base_slot = env.base.slots.get(i).cloned();
    body(ui, |ui| {
        // Herói do encaixe: arte, nome, classe e sonata; trocar e remover.
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let (ar, _) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::hover());
            match e {
                Some(e) => echo_art(ui, cx.store, e, ar, Color32::WHITE),
                None => {
                    dashed_rect(ui.painter(), ar.shrink(2.0), Stroke::new(1.0, LINE_STRONG));
                    if let Some(icon) = so.and_then(|s| s.icon.as_deref()) {
                        paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(ar.center(), Vec2::splat(40.0)), with_alpha(Color32::WHITE, 0.6));
                    }
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                kicker(ui, &format!("Encaixe {:02} · custo {cost}", i + 1));
                ui.add(egui::Label::new(RichText::new(e.map_or("Sem eco", |e| loc(&e.name))).size(FS_PANEL_TITLE + 2.0).family(theme::display()).color(STAR)).wrap());
                let line = match (e, so) {
                    (Some(e), _) => draft::class_name(e.class).to_string(),
                    (None, Some(so)) => format!("O guia pede uma peça de {}", loc(&so.name)),
                    (None, None) => "Nenhum eco neste encaixe".into(),
                };
                ui.add(egui::Label::new(RichText::new(line).size(FS_LABEL).color(MUTED)).wrap());
                ui.add_space(S1);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(S2, S2);
                    let n = env.pool.len();
                    if action_tip(pill(ui, &format!("{}  {n}", if e.is_some() { "Trocar eco" } else { "Escolher eco" }), Btn::Primary, true), "Abrir a biblioteca de ecos", None).clicked() {
                        st.open_sheet(SheetKind::Echo(i), env.now, d.slots[i].sonata);
                    }
                    if e.is_some() && pill(ui, "Remover", Btn::Ghost, true).clicked() {
                        offer_undo(ui.ctx(), env.r.id, "Eco removido", d);
                        d.slots[i].echo = None;
                    }
                });
            });
        });
        let Some(es) = env.es else {
            ui.add_space(S4);
            note(ui, "Sem o sistema de ecos do jogo nesta biblioteca: nível, atributos e sub-atributos aparecem depois de sincronizar com \"Tabelas do jogo\" ligadas.", SIGNAL);
            sonata_sec(ui, cx, env, d, i);
            return;
        };
        level_sec(ui, es, d, i);
        main_sec(ui, env, es, d, i, cost, base_slot.as_ref());
        subs_sec(ui, env, es, d, i);
        if let Some(det) = e.and_then(|e| cx.store.echo_detail(e.id)) {
            if let Some(sk) = det.skill_short.as_deref().or(det.skill.as_deref()) {
                sec(ui, "Habilidade do eco", det.cooldown.map(|c| format!("recarga {c:.0} s")).as_deref(), |ui| {
                    let (t, _) = unfilled_params(sk);
                    rich_text(ui, &t, FS_LABEL + 0.5, TEXT, egui::FontFamily::Proportional);
                });
            }
        }
        sonata_sec(ui, cx, env, d, i);
        suggestions(ui, cx, st, env, d, i, cost, base_slot.as_ref());
    });
}

fn level_sec(ui: &mut egui::Ui, es: &EchoSystem, d: &mut Draft, i: usize) {
    let max = es.max_level;
    let lv = d.slots[i].level.min(max);
    let open = es.open_subs(lv);
    sec(ui, "Nível", Some(&format!("{open} de {} sub-atributos liberados", es.sub_unlock.len())), |ui| {
        ui.horizontal(|ui| {
            if icon_btn(ui, theme::icon::MINUS, "Um nível a menos", None, lv > 0).clicked() {
                d.slots[i].level = lv - 1;
            }
            ui.label(RichText::new(format!("+{lv}")).size(FS_READOUT).family(theme::display()).color(STAR));
            if icon_btn(ui, theme::icon::PLUS, "Um nível a mais", None, lv < max).clicked() {
                d.slots[i].level = lv + 1;
            }
            ui.label(RichText::new(format!("de +{max}")).size(FS_LABEL).color(FAINT));
        });
        // Régua: arraste ou clique; cada losango libera um sub-atributo.
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click_and_drag());
        let pad = 8.0;
        let x_of = |l: u32| r.left() + pad + (r.width() - 2.0 * pad) * l as f32 / max.max(1) as f32;
        if resp.clicked() || resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let f = ((p.x - r.left() - pad) / (r.width() - 2.0 * pad)).clamp(0.0, 1.0);
                d.slots[i].level = (f * max as f32).round() as u32;
            }
        }
        let step = ruler_step(ui, &resp);
        if step != 0 {
            d.slots[i].level = d.slots[i].level.saturating_add_signed(step).min(max);
        }
        let lv = d.slots[i].level.min(max);
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.dragged(), crate::motion::QUICK);
        let p = ui.painter();
        let y = r.top() + 14.0;
        p.line_segment([pos2(x_of(0), y), pos2(x_of(max), y)], Stroke::new(3.0, with_alpha(STAR, 0.10)));
        p.line_segment([pos2(x_of(0), y), pos2(x_of(lv), y)], Stroke::new(3.0, STAR));
        for &l in &es.sub_unlock {
            let c = pos2(x_of(l), y);
            let on = l <= lv;
            let s = 5.0;
            let pts = vec![c + vec2(0.0, -s), c + vec2(s, 0.0), c + vec2(0.0, s), c + vec2(-s, 0.0)];
            p.add(egui::Shape::convex_polygon(pts, if on { STAR } else { SHELL }, Stroke::new(1.0, if on { STAR } else { LINE_STRONG })));
            p.text(pos2(c.x, y + 12.0), Align2::CENTER_TOP, format!("+{l}"), FontId::monospace(FS_LABEL - 1.0), if on { TEXT } else { FAINT });
        }
        p.circle(pos2(x_of(lv), y), 7.0 + 1.5 * hov, STAR, Stroke::new(2.0, SHELL));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        action_tip(resp, "Clique ou arraste para o nível do eco", Some("← →"));
    });
}

fn main_sec(ui: &mut egui::Ui, env: &Env, es: &EchoSystem, d: &mut Draft, i: usize, cost: u8, base: Option<&draft::Slot>) {
    let lv = d.slots[i].level;
    sec(ui, "Atributo principal", Some(&format!("valor no +{lv}")), |ui| {
        let Some(c) = es.cost(cost) else {
            note(ui, &format!("O jogo não tem eco de custo {cost}: escolha um eco para este encaixe."), SIGNAL);
            return;
        };
        let w = ((ui.available_width() - S2) / 2.0).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            for m in &c.stats {
                let on = d.slots[i].main.as_deref() == Some(m.key.as_str());
                let (rect, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
                let resp = ui.interact(rect, egui::Id::unique(("builds_main", i, &m.key)), Sense::click());
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
                let p = ui.painter();
                p.rect(rect, R_CONTROL, mix(mix(with_alpha(PANEL, 0.7), CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.5), k)), egui::StrokeKind::Inside);
                let label = draft::stat_label(env.lib, &m.key);
                let lc = m.element_id.and_then(|id| env.lib.element(id)).map_or(TEXT, |e| element_color(&e.key));
                let is_guide = base.and_then(|b| b.main.as_deref()) == Some(m.key.as_str());
                let tag_w = if is_guide { 34.0 } else { 0.0 };
                text_elided(p, pos2(rect.left() + 10.0, rect.top() + 9.0), &label, FontId::proportional(FS_LABEL), lc, rect.width() - 20.0 - tag_w);
                p.text(pos2(rect.left() + 10.0, rect.top() + 28.0), Align2::LEFT_TOP, draft::fmt(es.value(m, lv), m.pct), FontId::new(FS_BODY, theme::strong()), STAR);
                if is_guide {
                    p.text(pos2(rect.right() - 10.0, rect.top() + 10.0), Align2::RIGHT_TOP, "guia", FontId::proportional(FS_LABEL - 1.0), MUTED);
                }
                if resp.clicked() {
                    d.slots[i].main = Some(m.key.clone());
                }
            }
        });
        ui.add_space(S2);
        let fixed = &c.fixed;
        kv(ui, &format!("{} · fixo do custo {cost}, sempre junto", draft::stat_label(env.lib, &fixed.key)), &draft::fmt(es.value(fixed, lv), fixed.pct), MUTED);
    });
}

fn subs_sec(ui: &mut egui::Ui, env: &Env, es: &EchoSystem, d: &mut Draft, i: usize) {
    let lv = d.slots[i].level;
    let open = es.open_subs(lv);
    let n = es.sub_unlock.len();
    let aside = match draft::quality(es, &d.slots[i]) {
        Some(q) => format!("qualidade média {q}%"),
        None => format!("{open} de {n} liberados"),
    };
    sec(ui, "Sub-atributos", Some(&aside), |ui| {
        if d.slots[i].subs.len() < n {
            d.slots[i].subs.resize(n, Sub::default());
        }
        for k in 0..n {
            let unlock = es.sub_unlock[k];
            let cur = d.slots[i].subs[k].clone();
            let stat = es.sub(&cur.key);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = S2;
                ui.add_sized(vec2(22.0, 28.0), egui::Label::new(RichText::new(format!("{}º", k + 1)).monospace().size(FS_LABEL).color(FAINT)));
                if unlock > lv {
                    let kept = stat.map(|_| format!(" · guardado: {}", draft::stat_label(env.lib, &cur.key))).unwrap_or_default();
                    ui.label(RichText::new(format!("Libera no +{unlock}{kept}")).size(FS_LABEL).color(FAINT));
                    return;
                }
                let used: Vec<String> = d.slots[i].subs.iter().enumerate().filter(|(j, x)| *j != k && !x.key.is_empty()).map(|(_, x)| x.key.clone()).collect();
                let avail = ui.available_width();
                let stat_w = (avail * 0.52).max(120.0);
                let text = stat.map_or("Escolher atributo".to_string(), |_| draft::stat_label(env.lib, &cur.key));
                let mut new_key: Option<String> = None;
                egui::ComboBox::from_id_salt(("builds_sub_stat", i, k)).width(stat_w).selected_text(RichText::new(text).size(FS_LABEL)).show_ui(ui, |ui| {
                    if ui.selectable_label(cur.key.is_empty(), "Nenhum").clicked() {
                        new_key = Some(String::new());
                    }
                    for o in &es.subs {
                        let taken = used.contains(&o.key);
                        if ui.add_enabled(!taken, egui::Button::selectable(o.key == cur.key, draft::stat_label(env.lib, &o.key))).clicked() {
                            new_key = Some(o.key.clone());
                        }
                    }
                });
                if let Some(nk) = new_key {
                    if nk != cur.key {
                        d.slots[i].subs[k] = Sub { key: nk, value: None };
                    }
                }
                if let Some(st) = es.sub(&d.slots[i].subs[k].key) {
                    let v = d.slots[i].subs[k].value;
                    let mut new_v: Option<f64> = None;
                    egui::ComboBox::from_id_salt(("builds_sub_val", i, k))
                        .width(74.0)
                        .selected_text(RichText::new(v.map_or("Valor".into(), |v| draft::fmt(v, st.pct))).monospace().size(FS_LABEL))
                        .show_ui(ui, |ui| {
                            for r in &st.rolls {
                                if ui.selectable_label(v.is_some_and(|v| (v - r).abs() < 1e-6), RichText::new(draft::fmt(*r, st.pct)).monospace()).clicked() {
                                    new_v = Some(*r);
                                }
                            }
                        });
                    if new_v.is_some() {
                        d.slots[i].subs[k].value = new_v;
                    }
                    // Faixa do valor: degrau k de n (1 = o menor do sorteio).
                    if let Some((t, n)) = draft::tier(es, &d.slots[i].subs[k]) {
                        let (pr, resp) = ui.allocate_exact_size(vec2(n as f32 * 5.0, 12.0), Sense::hover());
                        let p = ui.painter();
                        for j in 0..n {
                            let r = Rect::from_min_size(pos2(pr.left() + j as f32 * 5.0, pr.top() + 2.0), vec2(3.0, 8.0));
                            p.rect_filled(r, 1.0, if j < t { STAR } else { with_alpha(STAR, 0.12) });
                        }
                        rich_tip(resp, Some("Faixa do sorteio"), &format!("{t} de {n}"), "1 = o menor valor possível deste sub-atributo; o último = o maior.", None);
                    }
                }
            });
        }
        ui.add_space(S2);
        note(ui, &format!("Valores fixos do sorteio: 8 por tipo (ATQ e DEF fixos têm 4). Lista da comunidade ({}), porque o cliente do jogo não traz essa tabela.", es.rolls_source), FAINT);
        if d.slots[i].subs.iter().any(|x| !x.key.is_empty()) && link(ui, "Limpar sub-atributos").clicked() {
            offer_undo(ui.ctx(), env.r.id, "Sub-atributos limpos", d);
            d.slots[i].subs.clear();
        }
    });
}

fn sonata_sec(ui: &mut egui::Ui, cx: &Ctx, env: &Env, d: &mut Draft, i: usize) {
    let e = d.slots[i].echo.and_then(|id| env.lib.echo(id));
    // Opções: as sonatas do eco; sem eco, a do guia para o encaixe e as da formação.
    let opts: Vec<u32> = match e {
        Some(e) => e.sonatas.clone(),
        None => {
            let mut v: Vec<u32> = env.base.slots.get(i).and_then(|b| b.sonata).into_iter().collect();
            for s in d.slots.iter().filter_map(|s| s.sonata) {
                if !v.contains(&s) {
                    v.push(s);
                }
            }
            v
        }
    };
    let aside = e.filter(|e| e.sonatas.len() > 1).map(|_| "o eco sai com uma delas");
    sec(ui, "Sonata desta peça", aside, |ui| {
        if opts.is_empty() {
            note(ui, "Escolha um eco para ver as sonatas dele.", MUTED);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for sid in &opts {
                let Some(so) = env.lib.sonata(*sid) else { continue };
                if chip(ui, cx.store, d.slots[i].sonata == Some(*sid), so.icon.as_deref(), None, loc(&so.name), None).clicked() {
                    d.slots[i].sonata = Some(*sid);
                }
            }
            if e.is_none() && d.slots[i].sonata.is_some() && chip(ui, cx.store, false, None, None, "Nenhuma", None).clicked() {
                d.slots[i].sonata = None;
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn suggestions(ui: &mut egui::Ui, cx: &Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, i: usize, cost: u8, base: Option<&draft::Slot>) {
    let guide_echo = base.and_then(|b| b.echo);
    let cur = d.slots[i].echo;
    let son = d.slots[i].sonata;
    let mut sugs: Vec<&Echo> = env.pool.iter().copied().filter(|e| Some(e.id) != cur && (Some(e.id) == guide_echo || son.is_some_and(|s| e.sonatas.contains(&s) && draft::echo_cost(e) == cost))).collect();
    sugs.sort_by(|a, b| (Some(a.id) != guide_echo).cmp(&(Some(b.id) != guide_echo)).then(b.class.cmp(&a.class)).then_with(|| loc(&a.name).cmp(loc(&b.name))));
    sugs.truncate(4);
    if sugs.is_empty() {
        return;
    }
    let aside = if guide_echo.is_some_and(|g| Some(g) != cur) { format!("o do guia e os da sonata no custo {cost}") } else { format!("os da sonata no custo {cost}") };
    sec(ui, "Sugestões rápidas", Some(&aside), |ui| {
        for e in sugs {
            let sub = format!("{} · custo {}", draft::class_name(e.class), draft::echo_cost(e));
            let tag = (Some(e.id) == guide_echo).then_some("guia");
            if opt_row(ui, egui::Id::unique(("builds_sug", i, e.id)), false, loc(&e.name), &sub, tag, |ui, ar| echo_art(ui, cx.store, e, ar, Color32::WHITE)).clicked() {
                draft::assign_echo(env.lib, env.es, &env.base, d, i, e.id);
            }
            ui.add_space(S1);
        }
        if link(ui, &with_icon(theme::icon::SEARCH, &format!("Abrir a biblioteca ({})", plural(env.pool.len(), "eco", "ecos")))).clicked() {
            st.open_sheet(SheetKind::Echo(i), env.now, son);
        }
    });
}
