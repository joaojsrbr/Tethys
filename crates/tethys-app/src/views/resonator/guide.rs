//! Os guias na ficha: a escolha do guia e, com ele, a equipe e a build que ele recomenda.

use super::*;
use crate::views::calc::bits::echo_art;
use crate::views::calc::draft::{element_of_key, skill_kind_pt, stat_short};
use crate::views::{balanced, guides, plural, segmented, two_cols};
use tethys_sync::model::{GuideBuild, GuideEchoes, StatRef, TeamRec};

/// Altura das caixas de encaixe e de meta.
const TILE_H: f32 = 84.0;

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, r: &Resonator, d: &ResonatorDetail) {
    let list = guides::all(d);
    let Some(g) = guides::picked(ui.ctx(), r.id, &list) else { return };
    head(ui, "Guias da comunidade");
    let total = g.guides.max(list.len() as u32);
    let intro = if list.len() > 1 { "O guia escolhido monta a equipe e a build abaixo. Do mais curtido ao menos." } else { "O único deste Resonator na plataforma oficial da Kuro." };
    ui.add(egui::Label::new(RichText::new(intro).size(FS_CONTROL).color(MUTED)).wrap());
    if d.guides.is_empty() && total as usize > list.len() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Esta biblioteca guardou só {} dos {total} guias.", list.len())).size(FS_CONTROL).color(SIGNAL));
            if link(ui, "Sincronizar para ver todos").clicked() {
                cx.actions.push(Action::Sync { force_assets: false });
            }
        });
    }
    ui.add_space(S3);
    if let Some(id) = guides::grid(ui, cx.store, lib, r.id, &list, g.guide_id) {
        guides::pick(ui.ctx(), r.id, &list, id);
        let now = ui.input(|i| i.time);
        ui.ctx().data_mut(|m| m.insert_temp(egui::Id::unique(("guide_t0", r.id)), now));
        ui.ctx().request_repaint();
    }

    // Ao trocar de guia, a equipe e a build entram de novo; na abertura da ficha, não.
    let t0 = ui.ctx().data(|m| m.get_temp::<f64>(egui::Id::unique(("guide_t0", r.id))));
    let k = match t0 {
        Some(t0) if !theme::reduced(ui.ctx()) => crate::motion::ease_out(crate::motion::progress(ui.ctx(), t0, crate::motion::SETTLE)),
        _ => 1.0,
    };
    crate::motion::with_opacity(ui, k, |ui| {
        if let (Some(t), false) = (&d.team, g.team.is_empty()) {
            let t = TeamRec { guide_id: g.guide_id, author: g.author.clone(), likes: g.likes, slots: g.team.clone(), second: vec![], ..t.clone() };
            team_block(ui, cx, lib, r, &t);
        }
        if g.has_build() {
            build(ui, cx, lib, r, d, g);
        }
    });
}

/// "Build do guia": ecos e armas em cima, metas de atributo e ordem das habilidades embaixo.
fn build(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, r: &Resonator, d: &ResonatorDetail, g: &GuideBuild) {
    let b = head_link(ui, "Build do guia", "Montar esta build");
    if super::super::action_tip(b, &format!("Abre a Oficina com {} e este guia de ponto de partida", loc(&r.name)), None).clicked() {
        cx.actions.push(Action::OpenBuild(r.id));
    }
    let mut go: Option<Action> = None;
    let weapons: Vec<_> = g.weapons.iter().filter_map(|id| lib.weapon(*id)).collect();
    let store = cx.store;
    match (g.echoes.is_empty(), weapons.is_empty()) {
        (false, false) => {
            let (mut a, mut b) = (None, None);
            two_cols(ui, "guide_top", 0.5, |ui, extra| a = echoes(ui, store, lib, g, extra), |ui, extra| b = arms(ui, store, &weapons, extra));
            go = go.or(a).or(b);
        }
        (false, true) => go = echoes(ui, store, lib, g, 0.0),
        (true, false) => go = arms(ui, store, &weapons, 0.0),
        (true, true) => {}
    }
    match (g.targets.is_empty(), g.skills.is_empty()) {
        (false, false) => {
            ui.add_space(S4);
            two_cols(ui, "guide_low", 0.5, |ui, extra| targets(ui, lib, g, extra), |ui, extra| skills(ui, store, d, g, extra));
        }
        (false, true) => {
            ui.add_space(S4);
            targets(ui, lib, g, 0.0);
        }
        (true, false) => {
            ui.add_space(S4);
            skills(ui, store, d, g, 0.0);
        }
        (true, true) => {}
    }
    cx.actions.extend(go);
}

/// Painel com título e, à direita dele, `right`. `extra` iguala a altura à do painel ao lado.
fn panel<R>(ui: &mut egui::Ui, title: &str, extra: f32, right: impl FnOnce(&mut egui::Ui), body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    theme::panel_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_height(28.0);
                ui.label(theme::title(title, FS_PANEL_TITLE));
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
            ui.add_space(S2);
            let out = body(ui);
            ui.add_space(extra);
            out
        })
        .inner
}

/// `n` caixas iguais na largura toda, com pelo menos `min` cada e `h` de altura; quando não cabem
/// em uma linha, quebram em linhas equilibradas.
fn tiles(ui: &mut egui::Ui, n: usize, min: f32, h: f32, mut paint: impl FnMut(&mut egui::Ui, Rect, usize)) {
    let w = ui.available_width();
    let fit = ((w + S2) / (min + S2)).floor().max(1.0) as usize;
    let mut i = 0;
    ui.spacing_mut().item_spacing = Vec2::splat(S2);
    for row in balanced(n, fit) {
        ui.horizontal(|ui| {
            let tw = ((w - S2 * (row as f32 - 1.0)) / row as f32).floor();
            for _ in 0..row {
                let (rect, _) = ui.allocate_exact_size(vec2(tw, h), Sense::hover());
                ui.painter().rect(rect, R_CONTROL, with_alpha(CONTROL, 0.35), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                paint(ui, rect, i);
                i += 1;
            }
        });
    }
}

/// Nome do atributo em português, na cor do elemento quando é bônus de um; sem chave conhecida,
/// como o guia escreveu.
fn stat(lib: &Library, s: &StatRef) -> (String, Color32) {
    let Some(k) = s.key.as_deref() else { return (s.en.clone(), TEXT) };
    let c = element_of_key(k).and_then(|id| lib.element(id)).map_or(TEXT, |e| element_color(&e.key));
    (stat_short(lib, k), c)
}

fn echoes(ui: &mut egui::Ui, store: &Store, lib: &Library, g: &GuideBuild, extra: f32) -> Option<Action> {
    let key = egui::Id::unique(("guide_formation", g.guide_id));
    let mut sel = ui.ctx().data(|m| m.get_temp::<usize>(key)).unwrap_or(0).min(g.echoes.len() - 1);
    let two = g.echoes.len() > 1;
    let right = |ui: &mut egui::Ui| {
        if two {
            if let Some(i) = segmented(ui, "guide_formation", &["Principal", "Alternativa"], sel) {
                sel = i;
                ui.ctx().data_mut(|m| m.insert_temp(key, i));
            }
        }
    };
    // O título desenha antes do corpo: a troca vale no quadro seguinte.
    let e: &GuideEchoes = &g.echoes[ui.ctx().data(|m| m.get_temp::<usize>(key)).unwrap_or(0).min(g.echoes.len() - 1)];
    panel(ui, "Ecos", extra, right, |ui| {
        let mut go = None;
        ui.spacing_mut().item_spacing.y = S2;
        if let Some(echo) = e.main_echo.and_then(|id| lib.echo(id)) {
            let sub = match e.main_cost {
                Some(c) => format!("Eco principal · custo {c}"),
                None => "Eco principal".into(),
            };
            let resp = row(ui, 60.0, loc(&echo.name), &sub, |ui, r| echo_art(ui, store, echo, r, Color32::WHITE));
            if super::super::action_tip(resp, "Abrir o eco", None).clicked() {
                go = Some(Action::Go(View::Echo(echo.id)));
            }
        }
        for (id, n) in &e.sets {
            let Some(s) = lib.sonata(*id) else { continue };
            let resp = row(ui, 44.0, loc(&s.name), &plural(*n, "peça", "peças"), |ui, r| {
                if let Some(i) = &s.icon {
                    super::super::paint_icon(ui, &store.asset_uri(i), r, Color32::WHITE);
                }
            });
            // O que cada quantidade de peças faz, sem sair da ficha.
            let resp = resp.on_hover_ui(|ui| {
                super::super::tip_title(ui, loc(&s.name), None);
                for f in s.effects.iter().filter(|f| f.pieces.is_none_or(|p| p <= *n)) {
                    let (text, _) = super::super::unfilled_params(&f.text);
                    super::super::tip_body(ui, &match f.pieces {
                        Some(p) => format!("**{}** {text}", plural(p, "peça", "peças")),
                        None => text,
                    });
                }
                super::super::tip_hint(ui, "Clique para ver os ecos desta Sonata.");
            });
            if resp.clicked() {
                go = Some(Action::OpenSonata(s.id));
            }
        }
        if !e.slots.is_empty() {
            ui.label(theme::label("Custo e atributo principal de cada encaixe"));
            tiles(ui, e.slots.len(), 84.0, TILE_H, |ui, r, i| {
                let s = &e.slots[i];
                let p = ui.painter();
                p.text(pos2(r.center().x, r.top() + 22.0), Align2::CENTER_CENTER, s.cost.to_string(), FontId::new(20.0, theme::display()), STAR);
                let (text, c) = s.main.as_ref().map_or_else(|| ("Não informado".to_string(), FAINT), |m| stat(lib, m));
                caption(ui, r, &text, c);
            });
        }
        go
    })
}

/// Nome da caixa: até duas linhas, centradas embaixo do número ou do ícone.
fn caption(ui: &egui::Ui, r: Rect, text: &str, c: Color32) {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(FS_LABEL), c, r.width() - S2);
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    job.halign = Align::Center;
    let g = ui.painter().layout_job(job);
    // Centrada na horizontal, a galley cresce para os dois lados do ponto de origem.
    ui.painter().galley(pos2(r.center().x, r.top() + 58.0 - g.size().y / 2.0), g, c);
}

/// Linha clicável: figura, nome e a linha de apoio.
fn row(ui: &mut egui::Ui, h: f32, name: &str, sub: &str, art: impl FnOnce(&egui::Ui, Rect)) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {sub}")));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    ui.painter().rect(r, R_CONTROL, mix(with_alpha(CONTROL, 0.35), CONTROL, hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    let side = h - 12.0;
    art(ui, Rect::from_min_size(r.min + Vec2::splat(6.0), Vec2::splat(side)));
    let p = ui.painter();
    let x = r.left() + 6.0 + side + S3;
    if h > 50.0 {
        text_elided(p, pos2(x, r.center().y - 18.0), name, FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov), r.right() - x - S3);
        p.text(pos2(x, r.center().y + 10.0), Align2::LEFT_CENTER, sub, FontId::proportional(FS_LABEL), MUTED);
    } else {
        let s = p.text(pos2(r.right() - S3, r.center().y), Align2::RIGHT_CENTER, sub, FontId::proportional(FS_LABEL), MUTED);
        let g = p.layout_no_wrap("Ág".into(), FontId::new(FS_CONTROL, theme::strong()), TEXT).size().y;
        text_elided(p, pos2(x, r.center().y - g / 2.0), name, FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov), s.left() - x - S3);
    }
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn arms(ui: &mut egui::Ui, store: &Store, list: &[&tethys_sync::model::Weapon], extra: f32) -> Option<Action> {
    panel(ui, "Armas, na ordem do guia", extra, |_| {}, |ui| {
        ui.spacing_mut().item_spacing.y = S2;
        let mut go = None;
        for (i, w) in list.iter().enumerate() {
            if weapon_row(ui, store, w, i + 1) {
                go = Some(Action::Go(View::Weapon(w.id)));
            }
        }
        go
    })
}

fn targets(ui: &mut egui::Ui, lib: &Library, g: &GuideBuild, extra: f32) {
    panel(ui, "Metas de atributo", extra, |_| {}, |ui| {
        tiles(ui, g.targets.len(), 104.0, TILE_H, |ui, r, i| {
            let t = &g.targets[i];
            let (text, c) = stat(lib, &t.stat);
            let amount = t.amount.replace(".0%", "%").replace('.', ",");
            ui.painter().text(pos2(r.center().x, r.top() + 22.0), Align2::CENTER_CENTER, amount, FontId::new(20.0, theme::display()), STAR);
            caption(ui, r, &text, c);
        });
    });
}

fn skills(ui: &mut egui::Ui, store: &Store, d: &ResonatorDetail, g: &GuideBuild, extra: f32) {
    panel(ui, "Ordem das habilidades", extra, |_| {}, |ui| {
        tiles(ui, g.skills.len(), 84.0, TILE_H + 24.0, |ui, r, i| {
            let s = &g.skills[i];
            let kind = skill_kind_pt(&s.kind);
            let sk = kind.and_then(|k| d.skills.iter().find(|x| x.kind == k));
            let c = pos2(r.center().x, r.top() + 22.0);
            match sk.and_then(|x| x.icon.as_deref()) {
                Some(icon) => super::super::paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(c, Vec2::splat(28.0)), Color32::WHITE),
                None => {
                    ui.painter().text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(20.0, theme::display()), STAR);
                }
            }
            // A ordem é da esquerda para a direita; o número tira a dúvida quando quebra a linha.
            ui.painter().text(r.min + vec2(S2, 14.0), Align2::LEFT_CENTER, (i + 1).to_string(), FontId::proportional(FS_LABEL), MUTED);
            caption(ui, r, kind.unwrap_or(&s.kind), TEXT);
            if let Some(l) = s.level {
                ui.painter().text(pos2(r.center().x, r.bottom() - 16.0), Align2::CENTER_CENTER, format!("Nv. {l}"), FontId::new(FS_LABEL, theme::strong()), STAR);
            }
            if let Some(x) = sk {
                let resp = ui.interact(r, egui::Id::unique(("guide_skill", g.guide_id, i)), Sense::hover());
                let body = match s.level {
                    Some(l) => format!("Subir até o nível **{l}**."),
                    None => "O guia não diz até que nível subir.".into(),
                };
                super::super::rich_tip(resp, kind, &x.name, &body, None);
            }
        });
    });
}
