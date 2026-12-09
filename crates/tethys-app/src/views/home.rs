//! Antigo Início: painel do arquivo. O Início agora é o Céu do Tethys (`views::sky`); este
//! módulo fica fora do roteamento, guardado para reaproveitar os blocos (leituras, recentes,
//! composição do arquivo).
#![allow(dead_code)]

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align2, FontId, Pos2};

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8 + 8, right: S5 as i8 + 8, top: S5 as i8 + 4, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(lib) = cx.store.library.clone() else {
                empty_state(ui, "Arquivo vazio", "Sincronize em Fontes de dados para preencher a biblioteca.");
                if ui.button("⟳ Sincronizar agora").clicked() {
                    cx.actions.push(Action::Sync { force_assets: false });
                }
                return;
            };
            let last = cx.store.manifest.as_ref().and_then(|m| m.last_sync.clone());

            // --- saudação ---
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 22.0, with_alpha(SKY, 0.10));
                ui.painter().circle_stroke(r.center(), 22.0, Stroke::new(1.0, with_alpha(SKY, 0.4)));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "✿", FontId::proportional(22.0), SKY);
                ui.add_space(S2);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(theme::title("Arquivo da Black Shores", FS_PAGE));
                    let sources = lib.meta.sources.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ");
                    ui.label(RichText::new(format!("Sistema Tethys · {} Resonators · fonte: {sources}", lib.resonators.len())).color(MUTED));
                });
            });
            ui.add_space(S5);

            if cx.sky {
                sky_map(ui, cx, &lib);
                ui.add_space(S2);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = ui.add(egui::Button::new(RichText::new("Abrir o céu em tela cheia →").size(FS_LABEL + 1.0).color(STAR)).frame(false));
                    if super::action_tip(b, "Céu do Tethys: zoom, busca e camadas de equipe, quem leva, farm e armas", None).clicked() {
                        cx.actions.push(Action::Go(View::Sky));
                    }
                });
                ui.add_space(S4);
            }

            // --- leituras ---
            let five = lib.resonators.iter().filter(|r| r.rarity == 5).count();
            let four = lib.resonators.iter().filter(|r| r.rarity == 4).count();
            let assets = cx.store.manifest.as_ref().map(|m| m.assets.len()).unwrap_or(0);
            let details = lib.resonators.iter().filter(|r| r.has_detail).count();
            let cards: [(&str, String, String, Color32); 4] = [
                ("Resonators", lib.resonators.len().to_string(), format!("{five} de 5★ · {four} de 4★"), SKY),
                // "Fichas completas" repetia o total de Resonators (todos têm ficha); agora o card
                // mostra o resto do acervo. Fichas faltando viram aviso na linha de apoio.
                (
                    "Armas",
                    lib.weapons.len().to_string(),
                    if details < lib.resonators.len() {
                        format!("{} Echoes · {} fichas faltando", lib.echoes.len(), lib.resonators.len() - details)
                    } else {
                        format!("{} Echoes catalogados", lib.echoes.len())
                    },
                    CALM,
                ),
                ("Assets na pasta", assets.to_string(), human_bytes(cx.store.assets_bytes()), SIGNAL),
                (
                    "Último sync",
                    last.as_ref().map(|s| ago(s.synced_at_unix)).unwrap_or_else(|| "—".into()),
                    last.as_ref().map(|s| format!("{:.1} s · {} baixados · {} reaproveitados", s.duration_ms as f64 / 1000.0, s.assets_downloaded, s.assets_reused).replacen('.', ",", 1)).unwrap_or_default(),
                    MUTED,
                ),
            ];
            let gap = S3;
            let cw = ((ui.available_width() - gap * 3.0) / 4.0 - 0.5).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, value, sub, accent) in cards {
                    let (r, resp) = ui.allocate_exact_size(vec2(cw, 96.0), Sense::hover());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
                    let p = ui.painter();
                    p.rect_filled(r, R_PANEL, mix(PANEL, CONTROL, hov * 0.6));
                    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(accent, 0.5), hov)), egui::StrokeKind::Inside);
                    p.rect_filled(Rect::from_min_size(r.min + vec2(S4, S4), vec2(6.0, 6.0)), 1.0, accent);
                    p.text(r.min + vec2(S4 + 12.0, S4 + 3.0), Align2::LEFT_CENTER, label.to_uppercase(), FontId::proportional(11.0), FAINT);
                    p.text(pos2(r.left() + S4, r.center().y + 4.0), Align2::LEFT_CENTER, value, FontId::new(FS_PAGE, theme::display()), STAR);
                    p.with_clip_rect(r.shrink(4.0)).text(pos2(r.left() + S4, r.bottom() - S3), Align2::LEFT_BOTTOM, sub, FontId::proportional(FS_LABEL), MUTED);
                }
            });

            // --- continuar de onde parou ---
            let recent: Vec<&Resonator> = cx.recent.iter().filter_map(|id| lib.resonator(*id)).collect();
            let (title, list): (&str, Vec<&Resonator>) = if recent.is_empty() {
                let mut v: Vec<&Resonator> = lib.resonators.iter().collect();
                v.sort_by_key(|r| std::cmp::Reverse(r.source_order));
                ("Mais recentes na fonte", v.into_iter().take(6).collect())
            } else {
                ("Vistos recentemente", recent)
            };
            heading(ui, title, None);
            let n = 6.0;
            let cw = ((ui.available_width() - S3 * (n - 1.0)) / n - 0.5).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = S3;
                for r in list.iter().take(6) {
                    let tint = element_color(&element_key(&lib, r));
                    let (rect, resp) = ui.allocate_exact_size(vec2(cw, 76.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
                    let p = ui.painter();
                    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
                    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(tint, 0.7), hov)), egui::StrokeKind::Inside);
                    let ar = Rect::from_center_size(pos2(rect.left() + S3 + 22.0, rect.center().y), Vec2::splat(44.0));
                    avatar(ui, cx.store, ar, r.icon.as_deref(), with_alpha(tint, 0.6 + 0.4 * hov));
                    let p = ui.painter_at(rect.shrink(2.0));
                    p.text(pos2(ar.right() + S3, rect.center().y - 8.0), Align2::LEFT_CENTER, loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), STAR);
                    p.text(pos2(ar.right() + S3, rect.center().y + 10.0), Align2::LEFT_CENTER, "★".repeat(r.rarity as usize), FontId::proportional(10.0), rarity_color(r.rarity));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        cx.actions.push(Action::Go(View::Resonator(r.id)));
                    }
                }
            });

            // --- distribuição ---
            heading(ui, "Composição do arquivo", None);
            let half = ((ui.available_width() - S3) / 2.0 - 0.5).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = S3;
                let total = lib.resonators.len().max(1) as f32;
                let el: Vec<_> = lib
                    .elements
                    .iter()
                    .map(|e| (e.icon.clone(), loc(&e.name).to_string(), lib.resonators.iter().filter(|r| r.element_id == e.id).count(), element_color(&e.key)))
                    .collect();
                let wp: Vec<_> =
                    lib.weapon_types.iter().map(|w| (w.icon.clone(), loc(&w.name).to_string(), lib.resonators.iter().filter(|r| r.weapon_type_id == w.id).count(), SKY)).collect();
                for (title, rows) in [("Por elemento", el), ("Por arma", wp)] {
                    ui.allocate_ui_with_layout(vec2(half, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        theme::panel_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(theme::label(title));
                            ui.add_space(S2);
                            let max = rows.iter().map(|r| r.2).max().unwrap_or(1).max(1) as f32;
                            for (icon, name, count, color) in rows {
                                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                                if let Some(i) = icon {
                                    super::paint_icon(ui, &cx.store.asset_uri(&i), Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), Vec2::splat(18.0)), Color32::WHITE);
                                }
                                let p = ui.painter();
                                p.text(pos2(r.left() + 26.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(FS_CONTROL), mix(TEXT, STAR, hov));
                                let track = Rect::from_min_max(pos2(r.left() + 140.0, r.center().y - 3.0), pos2(r.right() - 64.0, r.center().y + 3.0));
                                p.rect_filled(track, 3.0, CONTROL);
                                let grow = ui.ctx().animate_value_with_time(resp.id.with("bar"), count as f32 / max, 0.6);
                                p.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * grow, track.height())), 3.0, with_alpha(color, 0.75 + 0.25 * hov));
                                p.text(
                                    pos2(r.right(), r.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("{count}  {:>3.0}%", count as f32 / total * 100.0),
                                    FontId::monospace(FS_LABEL),
                                    MUTED,
                                );
                            }
                        });
                    });
                }
            });

            // --- novidades do último sync ---
            if let Some(sum) = &last {
                heading(ui, "Novidades do último sync", Some(ago(sum.synced_at_unix)));
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if sum.added.is_empty() && sum.removed.is_empty() {
                        ui.label(RichText::new("Nada mudou na fonte desde a sincronização anterior.").color(MUTED));
                    }
                    ui.horizontal_wrapped(|ui| {
                        for n in &sum.added {
                            ui.label(RichText::new(format!("+ {n}")).color(CALM));
                        }
                        for n in &sum.removed {
                            ui.label(RichText::new(format!("− {n}")).color(LAMENT));
                        }
                    });
                });
            }
        });
    });
}

/// Céu do Tethys: cada Resonator é uma estrela. Horizontal = ordem na fonte (aproxima o
/// lançamento), altura = elemento, tamanho = raridade. Perto do cursor uma lente afasta as
/// estrelas e as transforma em retratos. A constelação desenhada é a **equipe recomendada**
/// (guias oficiais) da estrela em foco; sem cursor, a do último Resonator visto. Favoritos pulsam.
fn sky_map(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library) {
    use crate::backdrop::{radial, Rng};
    let h = 300.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter_at(rect);
    let night = theme::hex_color("#070B16").unwrap_or(BASE);
    p.rect_filled(rect, R_PANEL, night);
    vgradient(&p, rect, theme::hex_color("#0B1326").unwrap_or(BASE), night);
    // Poeira de fundo (decorativa, fixa).
    let mut rng = Rng::new(77);
    let mut dust = egui::Mesh::default();
    for _ in 0..220 {
        let q = pos2(rect.left() + rng.next() * rect.width(), rect.top() + rng.next() * rect.height());
        dust.add_colored_rect(Rect::from_center_size(q, Vec2::splat(0.6 + rng.next())), with_alpha(STAR, 0.05 + 0.14 * rng.next()));
    }
    p.add(dust);
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);

    let label_w = 104.0;
    let plot = Rect::from_min_max(pos2(rect.left() + label_w, rect.top() + 38.0), pos2(rect.right() - 36.0, rect.bottom() - 30.0));
    p.text(rect.left_top() + vec2(S4, S3), Align2::LEFT_TOP, "CÉU DO TETHYS", FontId::proportional(11.0), FAINT);
    p.text(
        pos2(rect.right() - S4, rect.top() + S3),
        Align2::RIGHT_TOP,
        "cada estrela é um Resonator · → ordem na fonte · ↕ elemento · maior = 5★ · linhas = equipe recomendada",
        FontId::proportional(FS_LABEL),
        FAINT,
    );
    let mut order: Vec<&Resonator> = lib.resonators.iter().collect();
    order.sort_by_key(|r| r.source_order);
    let n = order.len().max(2) as f32;
    let els = &lib.elements;
    let ne = els.len().max(1) as f32;
    let row_y = |i: usize| plot.top() + (i as f32 + 0.5) / ne * plot.height();
    for (i, e) in els.iter().enumerate() {
        let y = row_y(i);
        p.hline(plot.left()..=plot.right(), y, Stroke::new(1.0, with_alpha(element_color(&e.key), 0.06)));
        if let Some(icon) = &e.icon {
            super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(rect.left() + S4 + 7.0, y), Vec2::splat(14.0)), with_alpha(Color32::WHITE, 0.7));
        }
        let g = p.text(pos2(rect.left() + S4 + 20.0, y), Align2::LEFT_CENTER, loc(&e.name), FontId::proportional(FS_LABEL), MUTED);
        let count = lib.resonators.iter().filter(|r| r.element_id == e.id).count();
        p.text(pos2(g.right() + 5.0, y), Align2::LEFT_CENTER, count.to_string(), FontId::monospace(FS_LABEL - 1.0), FAINT);
    }
    let now = ui.input(|i| i.time) as f32;
    let reduced = theme::reduced(ui.ctx());
    let newest = order.last().map(|r| r.id);

    struct Star<'a> {
        r: &'a Resonator,
        base: Pos2,
        size: f32,
        color: Color32,
    }
    let mut stars: Vec<Star> = vec![];
    for (k, r) in order.iter().enumerate() {
        let Some(ei) = els.iter().position(|e| e.id == r.element_id) else { continue };
        // Leve desalinhamento fixo: céu, não gráfico de linhas.
        let jitter = (Rng::new(r.id as u64).next() - 0.5) * (plot.height() / ne) * 0.42;
        let base = pos2(plot.left() + k as f32 / (n - 1.0) * plot.width(), row_y(ei) + jitter);
        stars.push(Star { r, base, size: if r.rarity >= 5 { 3.4 } else { 2.3 }, color: element_color(&els[ei].key) });
    }

    // --- Lente: perto do cursor as estrelas se afastam (olho de peixe) e viram retratos ---
    const LENS: f32 = 120.0;
    let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q));
    let lens_id = ui.scope_id().with("sky_lens");
    let lens_a = ui.ctx().animate_bool_with_time(lens_id, ptr.is_some(), 0.2);
    // Último ponto do cursor (a lente fecha no lugar, sem pular para o canto).
    let last_ptr = ui.ctx().data(|d| d.get_temp::<Pos2>(lens_id)).unwrap_or(rect.center());
    let lp = ptr.unwrap_or(last_ptr);
    if let Some(q) = ptr {
        ui.ctx().data_mut(|d| d.insert_temp(lens_id, q));
    }
    let lens = |s: &Star| -> (Pos2, f32) {
        let d = s.base - lp;
        let f = {
            let x = (1.0 - d.length() / LENS).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x) * lens_a
        };
        (lp + d * (1.0 + 0.55 * f), f)
    };
    let shown: Vec<(Pos2, f32)> = stars.iter().map(lens).collect();
    // Estrela sob o cursor: a mais próxima a até 22 px (depois da lente).
    let hovered = ptr.and_then(|q| shown.iter().enumerate().map(|(i, (pos, _))| (i, pos.distance(q))).filter(|(_, d)| *d < 22.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i));
    let hit = ui.interact(rect, ui.scope_id().with("sky_hit"), Sense::click());
    if hovered.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // --- Constelação de equipe: a equipe recomendada do Resonator em foco ---
    // Em foco: o que está sob o cursor; sem cursor, o último visto (ou o mais recente).
    let rest = cx.recent.first().copied().or(newest);
    let focus_id = hovered.map(|i| stars[i].r.id).or(rest);
    let mut lit: Vec<(usize, &'static str)> = vec![];
    if let Some(fid) = focus_id {
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with(("sky_team", fid)), true, 0.35);
        let grow = if reduced { 1.0 } else { k };
        if let (Some(fi), Some(d)) = (stars.iter().position(|s| s.r.id == fid), cx.store.detail(fid)) {
            if let Some(t) = &d.team {
                let from = shown[fi].0;
                let c = stars[fi].color;
                for (slot, sl) in t.slots.iter().enumerate() {
                    let Some(ti) = stars.iter().position(|s| s.r.id == sl.main) else { continue };
                    let to = shown[ti].0;
                    let end = from.lerp(to, grow);
                    // Linha da constelação com um brilho que corre até o colega.
                    p.line_segment([from, end], Stroke::new(1.2, with_alpha(mix(c, STAR, 0.3), 0.55)));
                    radial(&p, end, Vec2::splat(10.0), with_alpha(STAR, 0.25 * (1.0 - grow) + 0.05));
                    lit.push((ti, if slot == 0 { "vaga 1" } else { "vaga 2" }));
                    // Alternativas: tracejado tênue.
                    for alt in &sl.alternatives {
                        if let Some(ai) = stars.iter().position(|s| s.r.id == *alt) {
                            let pts = [to, to.lerp(shown[ai].0, grow)];
                            p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, with_alpha(STAR, 0.16)), 3.0, 5.0));
                        }
                    }
                }
                lit.push((fi, ""));
                if grow < 1.0 {
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    // --- Estrelas (de trás para a frente: as mais ampliadas por cima) ---
    let mut idx: Vec<usize> = (0..stars.len()).collect();
    idx.sort_by(|a, b| shown[*a].1.total_cmp(&shown[*b].1));
    let mut any_fav = false;
    for i in idx {
        let s = &stars[i];
        let (pos, f) = shown[i];
        let fav = cx.favorites.contains(&s.r.id);
        any_fav |= fav;
        let on = lit.iter().any(|(j, _)| *j == i);
        let pulse = if fav && !reduced { (now * 2.4 + s.r.id as f32).sin() * 0.5 + 0.5 } else { 0.0 };
        let r = s.size + 1.2 * pulse + if on { 1.2 } else { 0.0 };
        let core = mix(s.color, STAR, 0.55);
        radial(&p, pos, Vec2::splat(r * 5.0 + 10.0 * f), with_alpha(s.color, 0.16 + 0.14 * f + if on { 0.16 } else { 0.0 } + if fav { 0.18 * pulse + 0.1 } else { 0.0 }));
        // Retrato: cresce de ponto a avatar conforme entra na lente.
        let pr = egui::lerp(r..=(if s.r.rarity >= 5 { 15.0 } else { 12.0 }), f);
        if f > 0.06 && s.r.icon.is_some() {
            let a = ((f - 0.06) / 0.5).clamp(0.0, 1.0);
            p.circle_filled(pos, pr, mix(CONTROL, core, 1.0 - a));
            if let Some(icon) = &s.r.icon {
                super::paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(icon), Rect::from_center_size(pos, Vec2::splat(pr * 2.0)), with_alpha(Color32::WHITE, a));
            }
            let ring = if hovered == Some(i) { STAR } else { s.color };
            p.circle_stroke(pos, pr, Stroke::new(if hovered == Some(i) { 2.0 } else { 1.3 }, with_alpha(ring, 0.5 + 0.5 * a)));
        } else {
            p.circle_filled(pos, r, core);
        }
        if fav {
            p.circle_stroke(pos, pr.max(r) + 4.0, Stroke::new(1.0, with_alpha(SIGNAL, 0.5)));
        }
    }

    // --- Rótulos: estrela em foco, colegas de equipe, e nomes dentro da lente ---
    let label = |pos: Pos2, rad: f32, text: &str, sub: &str, strong: bool| {
        let font = FontId::new(FS_LABEL + if strong { 1.0 } else { 0.0 }, if strong { theme::strong() } else { egui::FontFamily::Proportional });
        let g = p.layout_no_wrap(text.to_owned(), font, if strong { STAR } else { TEXT });
        let sg = (!sub.is_empty()).then(|| p.layout_no_wrap(sub.to_owned(), FontId::proportional(FS_LABEL - 1.0), FAINT));
        let w = g.size().x + sg.as_ref().map_or(0.0, |s| s.size().x + 6.0) + 12.0;
        let mut br = Rect::from_center_size(pos2(pos.x, pos.y - rad - 15.0), vec2(w, 20.0));
        // Dentro do painel.
        let dx = (plot.left() - 8.0 - br.left()).max(0.0) + (rect.right() - 8.0 - br.right()).min(0.0);
        br = br.translate(vec2(dx, if br.top() < rect.top() + 30.0 { rad * 2.0 + 30.0 } else { 0.0 }));
        p.rect(br, 10.0, with_alpha(BASE, 0.86), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        let x = br.left() + 6.0;
        let gw = g.size().x;
        p.galley(pos2(x, br.center().y - g.size().y / 2.0), g, STAR);
        if let Some(sg) = sg {
            p.galley(pos2(x + gw + 6.0, br.center().y - sg.size().y / 2.0), sg, FAINT);
        }
    };
    let mut labeled: Vec<usize> = vec![];
    for (i, tag) in &lit {
        let (pos, f) = shown[*i];
        let rad = egui::lerp(stars[*i].size..=15.0, f);
        let sub = if tag.is_empty() { if hovered == Some(*i) { "equipe recomendada" } else if Some(stars[*i].r.id) == newest { "mais recente" } else { "visto por último" } } else { tag };
        label(pos, rad, loc(&stars[*i].r.name), sub, tag.is_empty());
        labeled.push(*i);
    }
    // Sem equipe para mostrar, o mais recente ainda ganha rótulo.
    if lit.is_empty() {
        if let Some(i) = stars.iter().position(|s| Some(s.r.id) == newest) {
            label(shown[i].0, stars[i].size, loc(&stars[i].r.name), "mais recente", true);
            labeled.push(i);
        }
    }
    // Na lente, o nome do que está sob o cursor (se ainda não tem rótulo).
    if let Some(i) = hovered.filter(|i| !labeled.contains(i)) {
        label(shown[i].0, 15.0, loc(&stars[i].r.name), "", true);
    }

    // Eixo: primeiro e mais recente pelo nome, não só "primeiros/mais recentes".
    let first = order.first().map(|r| loc(&r.name)).unwrap_or("—");
    let last_name = order.last().map(|r| loc(&r.name)).unwrap_or("—");
    let ay = rect.bottom() - S3;
    p.text(pos2(plot.left(), ay), Align2::LEFT_BOTTOM, format!("← primeiro na fonte · {first}"), FontId::proportional(FS_LABEL), FAINT);
    p.text(pos2(plot.right(), ay), Align2::RIGHT_BOTTOM, format!("{last_name} · mais recente →"), FontId::proportional(FS_LABEL), FAINT);
    let mid = if hovered.is_some() { "clique para abrir" } else { "passe o mouse: a lente mostra os retratos e a equipe recomendada" };
    p.text(pos2(plot.center().x, ay), Align2::CENTER_BOTTOM, mid, FontId::proportional(FS_LABEL), with_alpha(FAINT, 0.8));

    if hit.clicked() {
        if let Some(i) = hovered {
            cx.actions.push(Action::Go(View::Resonator(stars[i].r.id)));
        }
    }
    // Mover o mouse já redesenha; só a abertura/fechamento da lente precisa pedir quadros.
    if lens_a > 0.0 && lens_a < 1.0 {
        ui.ctx().request_repaint();
    } else if any_fav && !reduced {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn heading(ui: &mut egui::Ui, title: &str, aside: Option<String>) {
    ui.add_space(S5 + S2);
    ui.horizontal(|ui| {
        ui.label(theme::label(title));
        if let Some(a) = aside {
            ui.label(RichText::new(a).color(FAINT).size(FS_LABEL));
        }
    });
    ui.add_space(S2);
}
