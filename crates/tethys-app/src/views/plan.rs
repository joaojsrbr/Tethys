//! Plano de farm: aonde ir buscar o que falta para quem está no plano.
//!
//! Em cima, as pessoas e as armas marcadas na Mesa de farm (`farm.rs`), que dá para ajustar aqui
//! mesmo. Embaixo, as paradas (`places.rs`): cada card é um lugar do jogo, o que pegar nele e para
//! quem. Quanto já se tem fica guardado no conta.db (`farm_done` e `farm_have`).

use super::farm::{has_costs, mesa, paint_mat, sort_items, weapon_mesa, FarmPlan, MesaUi, Use, GOLD, WEAPON_NOTE};
use super::places::{self, Kind, Stop};
use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tethys_sync::model::{ExpKind, ItemCost, ResonatorDetail, WeaponDetail};

/// De quem é uma linha do plano.
enum Subject {
    Res(Arc<ResonatorDetail>),
    Weapon(Arc<WeaponDetail>),
}

/// Um Resonator ou uma arma do plano, já com o que falta.
struct Row {
    id: u32,
    name: String,
    icon: Option<String>,
    /// Raridade, quando é arma (o retrato redondo vira o quadro da arma).
    weapon_rarity: Option<u8>,
    tint: Color32,
    subject: Subject,
    total: Vec<ItemCost>,
    summary: String,
    levels: (u32, u32),
    parts: Vec<(Use, ItemCost)>,
    /// A tabela de EXP por nível não veio: a soma sai sem as poções.
    no_exp: bool,
}

impl Row {
    fn new(cx: &Ctx, lib: &Library, id: u32, mut plan: FarmPlan) -> Option<Row> {
        let sum = |parts: &[(Use, ItemCost)]| {
            let mut total = sum_costs(parts.iter().map(|(_, c)| c));
            sort_items(&mut total);
            total
        };
        if let (Some(r), Some(d)) = (lib.resonator(id), cx.store.detail(id)) {
            plan.normalize(&d);
            let potions = cx.store.exp_items(ExpKind::Resonator);
            let parts = plan.parts(&d, &potions);
            return Some(Row {
                id,
                name: loc(&r.name).to_owned(),
                icon: r.icon.clone(),
                weapon_rarity: None,
                tint: element_color(&element_key(lib, r)),
                total: sum(&parts),
                summary: plan.summary(&d),
                levels: (plan.from, plan.to),
                no_exp: plan.from < plan.to && (d.level_exp.is_empty() || potions.is_empty()),
                parts,
                subject: Subject::Res(d),
            });
        }
        let (w, d) = (lib.weapon(id)?, cx.store.weapon_detail(id)?);
        plan.normalize_weapon(&d);
        let parts = plan.weapon_parts(&d);
        Some(Row {
            id,
            name: loc(&w.name).to_owned(),
            icon: w.icon.clone(),
            weapon_rarity: Some(w.rarity),
            tint: theme::rarity_gradient(w.rarity).0,
            total: sum(&parts),
            summary: plan.weapon_summary(&d),
            levels: (plan.from, plan.to),
            no_exp: false,
            parts,
            subject: Subject::Weapon(d),
        })
    }

    /// (prontos, todos), sem contar o crédito.
    fn ready(&self, done: &Done, have: &Have) -> (usize, usize) {
        let mats = self.total.iter().filter(|i| i.id != GOLD);
        (mats.clone().filter(|i| is_ready(done, have, i)).count(), mats.count())
    }
}

/// O que a pessoa pediu na faixa de cima ou nas paradas; aplicado depois de desenhar.
#[derive(Default)]
struct Ask {
    remove: Option<u32>,
    add: Option<u32>,
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx) {
    egui::ScrollArea::vertical().id_salt("farm_plan").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S5 as i8, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            page_header(ui, "Plano de farm", "Aonde ir buscar o que falta, parada por parada.", |_| {});
            ui.add_space(S4);
            let Some(lib) = cx.store.library.clone() else {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_sync(ui, cx, "Biblioteca vazia", "Os custos de nível e habilidade vêm das fontes. Sincronize para montar o plano.");
                });
                return;
            };
            page(ui, cx, &lib);
        });
    });
}

fn page(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library) {
    if let Some(p) = undo_take::<u32>(ui.ctx(), "farm_remove").and_then(|id| cx.farm.get_mut(&id)) {
        p.tracked = true;
    }
    let mut rows: Vec<Row> = cx.farm.iter().filter(|(_, p)| p.tracked).filter_map(|(id, p)| Row::new(cx, lib, *id, p.clone())).collect();
    if rows.is_empty() {
        empty_plan(ui, cx, lib);
        return;
    }
    // Resonators primeiro, depois as armas (cada grupo na ordem em que foi marcado).
    rows.sort_by_key(|r| r.weapon_rarity.is_some());

    crate::user::init(ui.ctx(), &cx.store.data_dir);
    let mut done: Done = crate::user::get_or_migrate(ui.ctx(), "farm_done", egui::Id::unique("farm_done")).unwrap_or_default();
    let mut have: Have = crate::user::get(ui.ctx(), "farm_have").unwrap_or_default();
    let before = (done.clone(), have.clone());
    if let Some(b) = undo_take::<(Done, Have)>(ui.ctx(), "farm_clear") {
        (done, have) = b;
    }

    // De quem ver (todos, sem escolha) e quem está aberto para ajustar.
    let (who_id, open_id) = (egui::Id::unique("farm_who"), egui::Id::unique("farm_plan_open"));
    let pick = |id: egui::Id| ui.ctx().data(|d| d.get_temp::<Option<u32>>(id)).flatten().filter(|x| rows.iter().any(|r| r.id == *x));
    let (mut who, mut open) = (pick(who_id), pick(open_id));
    let mut ask = Ask::default();

    people(ui, cx, lib, &rows, (&done, &have), &mut who, &mut open, &mut ask);
    ui.add_space(S5);

    let shown: Vec<&Row> = rows.iter().filter(|r| who.is_none_or(|w| w == r.id)).collect();
    let w = ui.available_width();
    if let Some(r) = rows.iter().find(|r| Some(r.id) == open) {
        // Com a mesa aberta, as paradas ficam ao lado: dá para ver o que cada ajuste muda.
        let wide = w >= 940.0;
        let mw = if wide { 400.0 } else { w };
        let edit = |ui: &mut egui::Ui, cx: &mut Ctx| {
            ui.allocate_ui_with_layout(vec2(mw, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(mw);
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(theme::title(&r.name, FS_PANEL_TITLE)).truncate());
                    ui.add_space(S3);
                    match &r.subject {
                        Subject::Res(d) => {
                            let key = egui::Id::unique(("farm_plan_mesa", r.id));
                            let mut st: MesaUi = ui.ctx().data(|m| m.get_temp(key)).unwrap_or_default();
                            st.in_plan = true;
                            let now = ui.input(|i| i.time);
                            mesa(ui, cx, lib, r.id, d, &mut st, r.tint, now);
                            ui.ctx().data_mut(|m| m.insert_temp(key, st));
                        }
                        Subject::Weapon(d) => weapon_mesa(ui, cx, r.id, d, true, r.tint),
                    }
                });
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = S4;
                edit(ui, cx);
                let rw = ui.available_width();
                ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(rw);
                    route(ui, cx, lib, &shown, &mut done, &mut have);
                });
            });
        } else {
            edit(ui, cx);
            ui.add_space(S5);
            route(ui, cx, lib, &shown, &mut done, &mut have);
        }
    } else {
        route(ui, cx, lib, &shown, &mut done, &mut have);
    }

    ui.ctx().data_mut(|d| {
        d.insert_temp(who_id, who);
        d.insert_temp(open_id, open);
    });
    if done != before.0 {
        crate::user::set(ui.ctx(), "farm_done", &done);
    }
    if have != before.1 {
        crate::user::set(ui.ctx(), "farm_have", &have);
    }
    if let Some(p) = ask.remove.and_then(|id| cx.farm.get_mut(&id)) {
        p.tracked = false;
    }
    if let Some(id) = ask.add {
        cx.farm.entry(id).or_default().tracked = true;
    }
}

// ---------------------------------------------------------------------------
// Quem está no plano
// ---------------------------------------------------------------------------

const PERSON_H: f32 = 72.0;

/// A faixa de quem está no plano. O clique no card mostra só as paradas dele; no fim da fila, quem
/// falta somar.
#[allow(clippy::too_many_arguments)]
fn people(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, rows: &[Row], (done, have): (&Done, &Have), who: &mut Option<u32>, open: &mut Option<u32>, ask: &mut Ask) {
    let w = ui.available_width();
    let cols = ((w + S3) / (330.0 + S3)).floor().max(1.0) as usize;
    let cw = (w - S3 * (cols as f32 - 1.0)) / cols as f32;
    // O convite ocupa o que sobra da última linha; sem sobra, uma linha só dele.
    let (n, rest) = (rows.len(), cols - rows.len() % cols);
    let lines = n / cols + 1;
    let (area, _) = ui.allocate_exact_size(vec2(w, lines as f32 * (PERSON_H + S3) - S3), Sense::hover());
    let at = |i: usize, span: usize| {
        let min = area.min + vec2((i % cols) as f32 * (cw + S3), (i / cols) as f32 * (PERSON_H + S3));
        Rect::from_min_size(min, vec2(cw * span as f32 + S3 * (span as f32 - 1.0), PERSON_H))
    };
    for (i, r) in rows.iter().enumerate() {
        person(ui, cx, r, at(i, 1), (done, have), n > 1, who, open, ask);
    }
    invite(ui, cx, lib, at(n, rest), ask);
}

#[allow(clippy::too_many_arguments)]
fn person(ui: &mut egui::Ui, cx: &mut Ctx, r: &Row, rect: Rect, (done, have): (&Done, &Have), many: bool, who: &mut Option<u32>, open: &mut Option<u32>, ask: &mut Ask) {
    let (on, editing) = (*who == Some(r.id), *open == Some(r.id));
    let (ok, all) = r.ready(done, have);
    let resp = ui.interact(rect, ui.scope_id().with(("farm_person", r.id)), if many { Sense::click() } else { Sense::hover() });
    let hov = if many { ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK) } else { 0.0 };
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::QUICK);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect(rect, R_PANEL, mix(PANEL, CONTROL, (hov * 0.5).max(sel)), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), MUTED, sel)), egui::StrokeKind::Inside);

    // O retrato com o anel do que já está pronto.
    let face = Rect::from_center_size(pos2(rect.left() + S3 + 22.0, rect.center().y), Vec2::splat(44.0));
    portrait(ui, cx.store, r, face.shrink(if r.weapon_rarity.is_some() { 0.0 } else { 3.0 }));
    if r.weapon_rarity.is_none() {
        let k = ui.ctx().animate_value_with_time(resp.id.with("ring"), ok as f32 / all.max(1) as f32, if theme::reduced(ui.ctx()) { 0.0 } else { 0.3 });
        p.circle_stroke(face.center(), 21.5, Stroke::new(2.0, LINE_STRONG));
        if k > 0.0 {
            let pts = (0..=40).map(|i| face.center() + Vec2::angled((i as f32 / 40.0 * k - 0.25) * std::f32::consts::TAU) * 21.5).collect();
            p.add(egui::Shape::line(pts, Stroke::new(2.0, r.tint)));
        }
    }

    // Os botões: ajustar, abrir a página e tirar.
    let mut bar = ui.new_child(egui::UiBuilder::new().id_salt(("farm_person_bar", r.id)).max_rect(rect.shrink2(vec2(S2, 0.0))).layout(Layout::right_to_left(Align::Center)));
    bar.spacing_mut().item_spacing.x = 2.0;
    if icon_btn(&mut bar, theme::icon::X, "Tirar do plano (os ajustes ficam guardados)", None, true).clicked() {
        ask.remove = Some(r.id);
        undo_offer(bar.ctx(), "farm_remove", format!("{} saiu do plano", r.name), r.id);
    }
    let (go, tip) = match r.subject {
        Subject::Res(_) => (View::Resonator(r.id), "Abrir a ficha"),
        Subject::Weapon(_) => (View::Weapon(r.id), "Abrir a arma"),
    };
    if icon_btn(&mut bar, theme::icon::ARROW_UP_RIGHT, tip, None, true).clicked() {
        cx.actions.push(Action::Go(go));
    }
    let (glyph, tip) = if editing { (theme::icon::CHEVRON_UP, "Fechar os ajustes") } else { (theme::icon::SLIDERS, "Ajustar o que falta") };
    if icon_btn(&mut bar, glyph, tip, None, true).clicked() {
        *open = (!editing).then_some(r.id);
    }
    let right = bar.min_rect().left() - S2;

    let x = face.right() + S3;
    text_elided(&p, pos2(x, rect.center().y - 19.0), &r.name, FontId::new(FS_BODY, theme::strong()), STAR, right - x);
    let status = if all == 0 {
        "nada a farmar".to_owned()
    } else if ok == all {
        "tudo pronto".to_owned()
    } else {
        format!("{ok} de {all}")
    };
    text_elided(&p, pos2(x, rect.center().y + 3.0), &format!("Nv. {} → {} · {status}", r.levels.0, r.levels.1), FontId::proportional(FS_LABEL), if all > 0 && ok == all { CALM } else { MUTED }, right - x);
    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
    named(&resp, many, &r.name);
    let hint = many.then_some(if on { "Clique para voltar a todos." } else { "Clique para ver só as paradas dele." });
    let body = format!("{}\n{} de {} prontos", r.summary, ok, plural(all, "material", "materiais"));
    let resp = rich_tip(resp, Some("No plano"), &r.name, &body, hint);
    if many && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *who = (!on).then_some(r.id);
    }
}

fn portrait(ui: &egui::Ui, store: &Store, r: &Row, rect: Rect) {
    let p = ui.painter();
    match r.weapon_rarity {
        Some(rarity) => {
            let (t, b) = theme::rarity_gradient(rarity);
            let rad = if rect.width() < 30.0 { 4 } else { R_CONTROL };
            p.rect_filled(rect, rad, SHELL);
            theme::gradient_rounded(p, rect, rad, with_alpha(t, 0.25), with_alpha(b, 0.5), false);
            if let Some(i) = &r.icon {
                paint_icon(ui, &store.asset_uri(i), rect.shrink(rect.width() * 0.07), Color32::WHITE);
            }
            p.rect_stroke(rect, rad, Stroke::new(1.0, with_alpha(t, 0.7)), egui::StrokeKind::Inside);
        }
        None => {
            p.circle_filled(rect.center(), rect.width() / 2.0, CONTROL);
            if let Some(i) = &r.icon {
                paint_round_image(ui.ctx(), p, &store.asset_uri(i), rect, Color32::WHITE);
            }
        }
    }
}

/// O lugar vazio no fim da fila: quem dá para somar com um clique.
fn invite(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, rect: Rect, ask: &mut Ask) {
    dashed_rect(ui.painter(), rect.shrink(0.5), Stroke::new(1.0, LINE_STRONG));
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("farm_invite").max_rect(rect.shrink2(vec2(S4, 0.0))).layout(Layout::left_to_right(Align::Center)));
    u.spacing_mut().item_spacing.x = S2;
    if rect.width() > 360.0 {
        u.label(RichText::new("Somar ao plano").size(FS_CONTROL).color(MUTED));
        u.add_space(S1);
    }
    let room = u.available_width() - 90.0;
    let fit = ((room / (40.0 + S2)).floor().max(1.0) as usize).min(8);
    for (id, _) in starters(cx, lib, fit) {
        if face_btn(&mut u, cx.store, lib, id, 40.0, "Somar ao plano do nível 1 ao máximo. Dá para ajustar depois.").clicked() {
            ask.add = Some(id);
        }
    }
    u.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if action_tip(pill_small(ui, "Todos", Btn::Ghost, true), "Abrir Resonators. O plano se marca na Mesa de farm da ficha", None).clicked() {
            cx.actions.push(Action::Go(View::Catalog));
        }
    });
}

fn face_btn(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, size: f32, body: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let Some(r) = lib.resonator(id) else { return resp };
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.circle_filled(rect.center(), size / 2.0, CONTROL);
    if let Some(i) = &r.icon {
        paint_round_image(ui.ctx(), p, &store.asset_uri(i), rect, Color32::WHITE);
    }
    p.circle_stroke(rect.center(), size / 2.0 - 0.5, Stroke::new(1.0, mix(LINE_STRONG, element_color(&element_key(lib, r)), hov)));
    crate::motion::focus_ring(ui, &resp, rect, (size / 2.0) as u8);
    named(&resp, true, loc(&r.name));
    rich_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), Some("Plano de farm"), loc(&r.name), body, None)
}

// ---------------------------------------------------------------------------
// As paradas
// ---------------------------------------------------------------------------

/// O que falta para estas pessoas, em paradas. Sem a origem na biblioteca (ela é de antes desta
/// versão ou sem a Nanoka), os materiais se juntam pelo que sobem.
fn stops_of(lib: &Library, rows: &[&Row]) -> (Vec<Stop>, bool) {
    let mut all = sum_costs(rows.iter().flat_map(|r| r.total.iter()));
    sort_items(&mut all);
    let stops = places::stops(lib, &all);
    if !stops.is_empty() || all.is_empty() {
        return (stops, true);
    }
    let skills = |id: u32| rows.iter().flat_map(|r| &r.parts).any(|(u, c)| c.id == id && !matches!(u, Use::Ascension | Use::Exp));
    let level = |id: u32| rows.iter().flat_map(|r| &r.parts).any(|(u, c)| c.id == id && *u == Use::Ascension);
    let exp = |id: u32| id == GOLD || rows.iter().flat_map(|r| &r.parts).any(|(u, c)| c.id == id && *u == Use::Exp);
    let group = |title: &str, keep: &dyn Fn(u32) -> bool| {
        let items: Vec<ItemCost> = all.iter().filter(|i| keep(i.id)).cloned().collect();
        (!items.is_empty()).then(|| Stop { kind: Kind::Other, title: title.to_owned(), others: vec![], monster: None, items })
    };
    let out = [
        group("Ascensão", &|id| !exp(id) && level(id) && !skills(id)),
        group("Ascensão e habilidades", &|id| !exp(id) && level(id) && skills(id)),
        group("Habilidades", &|id| !exp(id) && skills(id) && !level(id)),
        group("Crédito e EXP", &exp),
    ];
    (out.into_iter().flatten().collect(), false)
}

/// Pronta: todo material dela já está na mão. O crédito não conta, porque não se marca.
fn stop_ready(s: &Stop, done: &Done, have: &Have) -> bool {
    s.items.iter().filter(|i| i.id != GOLD).all(|i| is_ready(done, have, i))
}

fn route(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, rows: &[&Row], done: &mut Done, have: &mut Have) {
    let (stops, known) = stops_of(lib, rows);
    if stops.is_empty() {
        ui.label(RichText::new("Nada a farmar neste intervalo. Ajuste o nível ou as habilidades em quem está no plano.").color(MUTED));
        return;
    }
    let ready = stops.iter().filter(|s| stop_ready(s, done, have)).count();
    let missing_id = egui::Id::unique("farm_only_missing");
    let mut only: bool = ui.ctx().data(|d| d.get_temp(missing_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(theme::title("Paradas", FS_PANEL_TITLE));
        ui.label(RichText::new(format!("{ready} de {}", stops.len())).monospace().color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S3;
            if chip(ui, cx.store, only, None, None, "Só o que falta", None).clicked() {
                only = !only;
            }
            if (!done.is_empty() || !have.is_empty()) && link(ui, "Zerar").on_hover_text("Esquecer quanto você já tem de cada material").clicked() {
                undo_offer(ui.ctx(), "farm_clear", "Quantidades que você já tem zeradas", (std::mem::take(done), std::mem::take(have)));
            }
        });
    });
    ui.ctx().data_mut(|d| d.insert_temp(missing_id, only));
    ui.add_space(S2);
    progress(ui, &stops, done, have);
    ui.add_space(S4);
    if !known {
        unknown(ui, cx);
    }
    let shown: Vec<&Stop> = stops.iter().filter(|s| !only || !stop_ready(s, done, have)).collect();
    if shown.is_empty() {
        ui.label(RichText::new("Tudo pronto. Agora é subir o nível no jogo.").color(CALM));
    }
    grid(ui, cx, &shown, rows, done, have);
    ui.add_space(S3);
    if rows.iter().any(|r| r.no_exp) {
        ui.label(RichText::new("As poções de EXP ficaram fora da soma: a fonte não trouxe a tabela.").color(FAINT).size(FS_LABEL));
    }
    if rows.iter().any(|r| r.weapon_rarity.is_some()) {
        ui.label(RichText::new(WEAPON_NOTE).color(FAINT).size(FS_LABEL));
    }
}

/// Um traço por parada: o que já foi fica claro.
fn progress(ui: &mut egui::Ui, stops: &[Stop], done: &Done, have: &Have) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let gap = 4.0;
    let w = (r.width() - gap * (stops.len() as f32 - 1.0)) / stops.len() as f32;
    for (i, s) in stops.iter().enumerate() {
        let b = Rect::from_min_size(pos2(r.left() + i as f32 * (w + gap), r.top()), vec2(w, r.height()));
        let mats = s.items.iter().filter(|i| i.id != GOLD);
        let n = mats.clone().count().max(1) as f32;
        let k: f32 = if stop_ready(s, done, have) { 1.0 } else { mats.map(|i| got_of(done, have, i) as f32 / i.count.max(1) as f32).sum::<f32>() / n };
        let k = ui.ctx().animate_value_with_time(ui.scope_id().with(("farm_bar", i)), k, if theme::reduced(ui.ctx()) { 0.0 } else { 0.3 });
        ui.painter().rect_filled(b, 2.0, ACTIVE);
        if k > 0.0 {
            ui.painter().rect_filled(Rect::from_min_size(b.min, vec2((b.width() * k).max(4.0), b.height())), 2.0, STAR);
        }
    }
}

const TILE: f32 = 44.0;

/// Largura do card que sobra para os materiais: a luta contra um chefe deixa o lado direito para ele.
fn tiles_width(s: &Stop, w: f32) -> f32 {
    (if s.monster.is_some() { w * 0.62 } else { w }) - 2.0 * S4
}

fn tiles_per_row(s: &Stop, w: f32) -> usize {
    ((tiles_width(s, w) / 78.0).floor() as usize).clamp(1, 4)
}

fn stop_height(s: &Stop, w: f32) -> f32 {
    let n = s.items.iter().filter(|i| i.id != GOLD).count();
    // No celular cada linha é um card só: mais baixo, cabem mais paradas na tela.
    let air = if w < 380.0 { 0.0 } else { 20.0 };
    92.0 + air + n.div_ceil(tiles_per_row(s, w)) as f32 * (TILE + S2) + S2
}

fn grid(ui: &mut egui::Ui, cx: &mut Ctx, stops: &[&Stop], rows: &[&Row], done: &mut Done, have: &mut Have) {
    let w = ui.available_width();
    let max = (((w + S3) / (380.0 + S3)).floor() as usize).max(1);
    let mut left = stops;
    // Linhas cheias e equilibradas: seis paradas dão 3 + 3, não 4 + 2 com um buraco no fim.
    for n in balanced(stops.len(), max) {
        let (line, rest) = left.split_at(n);
        left = rest;
        let cw = (w - S3 * (n as f32 - 1.0)) / n as f32;
        let h = line.iter().map(|s| stop_height(s, cw)).fold(0.0, f32::max);
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        for (i, s) in line.iter().enumerate() {
            let card = Rect::from_min_size(pos2(r.left() + i as f32 * (cw + S3), r.top()), vec2(cw, h));
            if ui.is_rect_visible(card) {
                stop_card(ui, cx, s, rows, card, done, have);
            }
        }
        ui.add_space(S3);
    }
}

fn stop_card(ui: &mut egui::Ui, cx: &mut Ctx, s: &Stop, rows: &[&Row], rect: Rect, done: &mut Done, have: &mut Have) {
    let store = cx.store;
    let id = ui.scope_id().with(("farm_stop", s.kind as u8, &s.title));
    let monster = s.monster.and_then(|m| store.library.as_ref()?.monster(m));
    let all = stop_ready(s, done, have);
    let k = ui.ctx().animate_bool_with_time(id.with("done"), all, if theme::reduced(ui.ctx()) { 0.0 } else { crate::motion::QUICK });
    let resp = ui.interact(rect, id, if monster.is_some() { Sense::click() } else { Sense::hover() });
    let (hov, zoom, _) = if monster.is_some() { crate::motion::card(ui, &resp, rect) } else { (0.0, 0.0, rect) };
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect(rect, R_PANEL, PANEL, Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);

    // O chefe, encostado no canto, sumindo para o lado do texto.
    if let Some(i) = monster.and_then(|m| m.icon.as_ref()) {
        let side = (rect.height() - 2.0).min(rect.width() * 0.5);
        let base = Rect::from_min_max(rect.right_bottom() - Vec2::splat(side) - Vec2::splat(1.0), rect.right_bottom() - Vec2::splat(1.0));
        let art = Rect::from_min_max(base.min - Vec2::splat(side * 0.04 * zoom), base.max);
        let clip = rect.shrink(1.0).intersect(ui.clip_rect());
        paint_cover_faded(ui, &store.asset_uri(i), art, clip, vec2(0.5, 1.0), with_alpha(Color32::WHITE, 1.0 - 0.65 * k), 0.6);
    }

    // Sem origem, o tipo seria "Outros" em todos os cards: fica só o título.
    let kicker = if s.kind == places::Kind::Other { "" } else { s.kind.label() };
    let (x, top) = (rect.left() + S4, rect.top() + S3 + 2.0 - if kicker.is_empty() && rows.len() < 2 { 14.0 } else { 0.0 });
    let text_w = tiles_width(s, rect.width()) - if monster.is_some() { 0.0 } else { 36.0 };
    // O que é e, com mais gente no plano, para quem.
    let mut right = p.text(pos2(x, top), Align2::LEFT_TOP, kicker, FontId::proportional(FS_LABEL), MUTED).right();
    if rows.len() > 1 {
        right += if kicker.is_empty() { 0.0 } else { S2 };
        for r in rows.iter().filter(|r| r.total.iter().any(|t| t.id != GOLD && s.items.iter().any(|i| i.id == t.id))).take(6) {
            portrait(ui, store, r, Rect::from_center_size(pos2(right + 10.0, top + 8.0), Vec2::splat(20.0)));
            right += 24.0;
        }
    }
    let gold = s.items.iter().find(|i| i.id == GOLD);
    let note = match gold {
        Some(g) => Some(format!("{} de {}", fmt_thousands(g.count as u64), item_name(store, GOLD))),
        None if s.others.is_empty() => None,
        None => Some(format!("ou {}", s.others.join(" · "))),
    };
    // O nome do lugar: duas linhas quando não há outra coisa embaixo dele.
    let mut job = egui::text::LayoutJob::simple(s.title.clone(), FontId::new(FS_PANEL_TITLE, theme::strong()), mix(STAR, MUTED, k), text_w);
    job.wrap.max_rows = if note.is_some() { 1 } else { 2 };
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let y = top + 21.0;
    p.galley(pos2(x, y), g, STAR);
    if let Some(t) = &note {
        text_elided(&p, pos2(x, y + 23.0), t, FontId::proportional(FS_LABEL), if gold.is_some() { mix(SIGNAL, FAINT, k) } else { FAINT }, text_w);
    }
    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
    if let Some(m) = monster {
        named(&resp, true, loc(&m.name));
        if action_tip(resp, "Abrir o inimigo", None).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            cx.actions.push(Action::OpenMonster(m.id));
        }
    } else if !s.others.is_empty() {
        let lines = s.others.iter().map(|o| format!("• {o}")).collect::<Vec<_>>().join("\n");
        rich_tip(resp, Some(s.kind.label()), &s.title, &format!("Também dá para pegar em:\n{lines}"), None);
    }

    // Os materiais, colados embaixo: assim os cards da mesma linha alinham.
    let per = tiles_per_row(s, rect.width());
    let mats: Vec<&ItemCost> = s.items.iter().filter(|i| i.id != GOLD).collect();
    let lines = mats.len().div_ceil(per);
    let y0 = rect.bottom() - S4 - lines as f32 * (TILE + S2) + S2;
    let cell_w = if mats.len() == 1 { tiles_width(s, rect.width()) } else { tiles_width(s, rect.width()) / per.min(mats.len().max(3)) as f32 };
    for (i, it) in mats.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x + (i % per) as f32 * cell_w, y0 + (i / per) as f32 * (TILE + S2)), vec2(cell_w - S1, TILE));
        mat_cell(ui, store, it, rows, cell, id.with(it.id), mats.len() == 1, done, have);
    }
    if !mats.is_empty() {
        check(ui, s, Rect::from_center_size(pos2(rect.right() - S4 - 13.0, rect.top() + S3 + 13.0), Vec2::splat(28.0)), id.with("check"), all, k, done, have);
    }
}

/// O visto da parada: marca tudo dela como pronto, ou desmarca.
#[allow(clippy::too_many_arguments)]
fn check(ui: &mut egui::Ui, s: &Stop, r: Rect, id: egui::Id, all: bool, k: f32, done: &mut Done, have: &mut Have) {
    let resp = ui.interact(r, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.circle(r.center(), 13.0, mix(with_alpha(SHELL, 0.8), STAR, k), Stroke::new(1.0, mix(mix(LINE_STRONG, MUTED, hov), STAR, k)));
    theme::paint_icon(p, r.center(), theme::icon::CHECK, 14.0, mix(mix(FAINT, STAR, hov), SHELL, k));
    crate::motion::focus_ring(ui, &resp, r, 14);
    let tip = if all { "Desmarcar a parada" } else { "Já peguei tudo daqui" };
    named(&resp, true, &format!("{tip}: {}", s.title));
    if action_tip(resp, tip, None).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        // Marcar apaga as quantidades digitadas: dá para voltar.
        if !all && s.items.iter().any(|i| have.contains_key(&i.id)) {
            undo_offer(ui.ctx(), "farm_clear", format!("{}: tudo pronto", s.title), (done.clone(), have.clone()));
        }
        for i in s.items.iter().filter(|i| i.id != GOLD) {
            have.remove(&i.id);
            if all {
                done.remove(&i.id);
            } else {
                done.insert(i.id);
            }
        }
    }
}

/// Um material da parada: o ícone e quanto ainda falta. O clique diz quanto já tem.
#[allow(clippy::too_many_arguments)]
fn mat_cell(ui: &mut egui::Ui, store: &Store, it: &ItemCost, rows: &[&Row], cell: Rect, id: egui::Id, alone: bool, done: &mut Done, have: &mut Have) {
    let resp = ui.interact(cell, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), crate::motion::QUICK);
    let got = got_of(done, have, it);
    let ready = got >= it.count;
    let tile = Rect::from_min_size(cell.min, Vec2::splat(TILE));
    paint_mat(ui, store, it, tile, ready, hov);
    let p = ui.painter().with_clip_rect(cell.expand(2.0).intersect(ui.clip_rect()));
    let (x, room) = (tile.right() + S2, cell.right() - tile.right() - S2);
    let name = item_name(store, it.id);
    let big = if ready { "pronto".to_owned() } else { fmt_thousands((it.count - got) as u64) };
    let num = |p: &egui::Painter, y: f32| {
        let (font, c) = if ready { (FontId::proportional(FS_LABEL), FAINT) } else { (FontId::new(FS_PANEL_TITLE, theme::strong()), mix(TEXT, STAR, hov)) };
        p.text(pos2(x, y), Align2::LEFT_CENTER, &big, font, c)
    };
    if alone {
        text_elided(&p, pos2(x, cell.top() + 4.0), &name, FontId::proportional(FS_LABEL), if ready { FAINT } else { TEXT }, room);
        let r = num(&p, cell.bottom() - 12.0);
        if got > 0 && !ready {
            p.text(pos2(r.right() + 6.0, r.center().y + 1.0), Align2::LEFT_CENTER, format!("de {}", fmt_thousands(it.count as u64)), FontId::proportional(FS_LABEL), FAINT);
        }
    } else if got > 0 && !ready {
        num(&p, cell.center().y - 8.0);
        p.text(pos2(x, cell.center().y + 11.0), Align2::LEFT_CENTER, format!("de {}", fmt_thousands(it.count as u64)), FontId::proportional(FS_LABEL - 1.0), FAINT);
    } else {
        num(&p, cell.center().y);
    }
    crate::motion::focus_ring(ui, &resp, tile, R_CONTROL);
    named(&resp, true, &name);
    let resp = resp.on_hover_ui(|ui| {
        tip_title(ui, &name, Some(if ready { "Material · pronto" } else { "Material" }));
        let mut uses: BTreeMap<Use, u64> = BTreeMap::new();
        for (u, c) in rows.iter().flat_map(|r| &r.parts).filter(|(_, c)| c.id == it.id) {
            *uses.entry(*u).or_default() += c.count as u64;
        }
        tip_section(ui, "Para quê");
        for (u, n) in &uses {
            tip_line(ui, u.label(), *n);
        }
        if rows.len() > 1 {
            tip_section(ui, "Para quem");
            for r in rows {
                if let Some(c) = r.total.iter().find(|c| c.id == it.id) {
                    tip_line(ui, &r.name, c.count as u64);
                }
            }
        }
        where_tip(ui, store, it.id);
        tip_hint(ui, "Clique para dizer quanto já tem.");
    });
    have_popup(&resp, it, done, have);
}

/// A biblioteca é de antes de o app guardar a origem dos materiais.
fn unknown(ui: &mut egui::Ui, cx: &mut Ctx) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        ui.label(RichText::new("Sua biblioteca ainda não diz onde conseguir cada material.").color(MUTED));
        if cx.sync.running {
            ui.label(RichText::new("Sincronizando…").color(FAINT));
        } else if pill_small(ui, &with_icon(theme::icon::REFRESH, "Sincronizar"), Btn::Ghost, true).clicked() {
            cx.actions.push(Action::Sync { force_assets: false });
        }
    });
    ui.add_space(S3);
}

/// "Onde conseguir", para a dica de qualquer material.
pub(super) fn where_tip(ui: &mut egui::Ui, store: &Store, id: u32) {
    let list = store.library.as_ref().map(|l| places::of_item(l, id)).unwrap_or_default();
    if !list.is_empty() {
        tip_section(ui, "Onde conseguir");
        tip_body(ui, &list.iter().map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n"));
    }
}

fn tip_line(ui: &mut egui::Ui, label: &str, n: u64) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(FS_LABEL + 1.0).color(TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("× {}", fmt_thousands(n))).monospace().size(FS_LABEL).color(STAR));
        });
    });
}

// ---------------------------------------------------------------------------
// Quanto já tem
// ---------------------------------------------------------------------------

/// Materiais marcados como prontos (o que já tem no jogo).
type Done = BTreeSet<u32>;

/// Quanto já tem de cada material (id → quantidade), quando não é tudo. "Tudo" fica em `farm_done`.
type Have = BTreeMap<u32, u32>;

/// Quanto já tem deste material, até o que o plano pede.
fn got_of(done: &Done, have: &Have, it: &ItemCost) -> u32 {
    if done.contains(&it.id) {
        it.count
    } else {
        have.get(&it.id).copied().unwrap_or(0).min(it.count)
    }
}

fn is_ready(done: &Done, have: &Have, it: &ItemCost) -> bool {
    got_of(done, have, it) >= it.count
}

/// Popover do material (abre no clique): quanto já tem, com "Tenho tudo" e "Zerar".
fn have_popup(resp: &egui::Response, it: &ItemCost, done: &mut Done, have: &mut Have) {
    // Fechado: esquece o texto do campo (na próxima abertura ele volta focado e selecionado).
    if !egui::Popup::is_id_open(&resp.ctx, egui::Popup::default_response_id(resp)) {
        resp.ctx.data_mut(|d| d.remove::<String>(egui::Id::unique(("farm_have_buf", it.id))));
    }
    egui::Popup::menu(resp).width(220.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(220.0);
        ui.spacing_mut().item_spacing.y = S2;
        ui.label(RichText::new("Já tenho").size(FS_LABEL).color(MUTED));
        let mut n = got_of(done, have, it);
        let before = n;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_btn(ui, theme::icon::MINUS, "Um a menos", None, n > 0).clicked() {
                n -= 1;
            }
            // Campo de número: abre focado e com o texto selecionado (é só digitar e Enter).
            let buf_id = egui::Id::unique(("farm_have_buf", it.id));
            let first = ui.ctx().data(|d| d.get_temp::<String>(buf_id)).is_none();
            let mut text = ui.ctx().data(|d| d.get_temp::<String>(buf_id)).unwrap_or_else(|| n.to_string());
            let edit_id = egui::Id::unique(("farm_have_edit", it.id));
            let r = ui.add(egui::TextEdit::singleline(&mut text).id(edit_id).desired_width(64.0).align(Align2::CENTER_CENTER).font(FontId::monospace(FS_CONTROL)));
            if first {
                r.request_focus();
                if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), edit_id) {
                    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
                    st.cursor.set_char_range(Some(all));
                    st.store(ui.ctx(), edit_id);
                }
            }
            if r.changed() {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                n = digits.parse::<u64>().map_or(0, |v| v.min(it.count as u64) as u32);
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ui.close();
            }
            if icon_btn(ui, theme::icon::PLUS, "Um a mais", None, n < it.count).clicked() {
                n += 1;
            }
            ui.label(RichText::new(format!("de {}", fmt_thousands(it.count as u64))).monospace().color(FAINT));
            // O texto digitado vale enquanto o campo está em uso; os botões reescrevem o número.
            let shown = if r.changed() || r.has_focus() && n == before { text } else { n.to_string() };
            ui.ctx().data_mut(|d| d.insert_temp(buf_id, shown));
        });
        ui.horizontal(|ui| {
            if pill_small(ui, "Tenho tudo", Btn::Primary, true).clicked() {
                n = it.count;
                ui.close();
            }
            if pill_small(ui, "Zerar", Btn::Ghost, n > 0).clicked() {
                n = 0;
            }
        });
        if n != before {
            // Tudo vira "pronto" (continua pronto se o plano crescer); o resto guarda o número.
            have.remove(&it.id);
            done.remove(&it.id);
            if n >= it.count {
                done.insert(it.id);
            } else if n > 0 {
                have.insert(it.id, n);
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Ninguém no plano
// ---------------------------------------------------------------------------

/// Quem sugerir: planos com ajustes guardados, favoritos, vistos por último e, para completar,
/// os mais novos da fonte. Só quem tem custo na ficha (senão a mesa não tem o que somar).
fn starters(cx: &Ctx, lib: &Library, n: usize) -> Vec<(u32, bool)> {
    let mut newest: Vec<_> = lib.resonators.iter().filter(|r| r.has_detail).collect();
    newest.sort_by_key(|r| std::cmp::Reverse(r.source_order));
    let cands = cx.farm.keys().copied().chain(cx.favorites.iter().copied()).chain(cx.recent.iter().copied()).chain(newest.iter().map(|r| r.id));
    let mut out: Vec<(u32, bool)> = vec![];
    for id in cands {
        if out.len() >= n {
            break;
        }
        // Quem já está no plano não é sugestão; sem retrato, não dá para saber quem é.
        let known = lib.resonator(id).is_some_and(|r| r.icon.as_ref().is_some_and(|i| cx.store.has_asset(i)));
        if !known || cx.farm.get(&id).is_some_and(|p| p.tracked) || out.iter().any(|(i, _)| *i == id) || !cx.store.detail(id).is_some_and(|d| has_costs(&d)) {
            continue;
        }
        out.push((id, cx.farm.contains_key(&id)));
    }
    out
}

/// Sem ninguém no plano: escolher um rosto já mostra as paradas dele, de verdade, antes de somar.
fn empty_plan(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library) {
    let w = ui.available_width();
    let size = 56.0;
    let fit = ((w - 2.0 * S4 + S2) / (size + S2)).floor().max(1.0) as usize;
    let list = starters(cx, lib, fit.min(14));
    let pick_id = egui::Id::unique("farm_try");
    let mut pick = ui.ctx().data(|d| d.get_temp::<u32>(pick_id)).filter(|p| list.iter().any(|(i, _)| i == p)).or(list.first().map(|l| l.0));
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_title(ui, "Quem você vai subir?", "Escolha alguém e veja aonde ir. Nada entra no plano até você somar.");
        if list.is_empty() {
            ui.label(RichText::new("A fonte ainda não trouxe os custos de ninguém.").color(MUTED));
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            for (id, saved) in &list {
                let body = if *saved { "Volta com os ajustes que ficaram guardados." } else { "Do nível 1 ao máximo, com as habilidades e os nós." };
                let b = face_btn(ui, cx.store, lib, *id, size, body);
                if pick == Some(*id) {
                    ui.painter().circle_stroke(b.rect.center(), size / 2.0 + 1.0, Stroke::new(2.0, STAR));
                }
                if b.clicked() {
                    pick = Some(*id);
                }
            }
        });
    });
    let Some(id) = pick else { return };
    ui.ctx().data_mut(|d| d.insert_temp(pick_id, id));
    let Some(row) = Row::new(cx, lib, id, cx.farm.get(&id).cloned().unwrap_or_default()) else { return };
    ui.add_space(S5);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        ui.label(theme::title(format!("Paradas de {}", row.name), FS_PANEL_TITLE));
        if pill_small(ui, &with_icon(theme::icon::PLUS, "Somar ao plano"), Btn::Primary, true).clicked() {
            cx.farm.entry(id).or_default().tracked = true;
        }
        if link(ui, "Ver todos os Resonators").clicked() {
            cx.actions.push(Action::Go(View::Catalog));
        }
    });
    ui.add_space(S3);
    // A prévia mostra, mas não marca: o que se tem só vale com alguém no plano.
    let rows = [&row];
    let (stops, known) = stops_of(lib, &rows);
    if !known {
        unknown(ui, cx);
    }
    let (mut done, mut have) = (Done::new(), Have::new());
    grid(ui, cx, &stops.iter().collect::<Vec<_>>(), &rows, &mut done, &mut have);
}
