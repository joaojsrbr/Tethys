//! Mesa de farm: quanto material falta para levar um Resonator de um ponto a outro.
//!
//! Só soma o que as fontes trazem: ascensão, custo de nível de habilidade e nós de atributo
//! (Encore) e o EXP por nível com o EXP de cada poção (Nanoka). Nada é estimado: habilidades
//! inerentes não vêm em fonte nenhuma, então não entram.

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tethys_sync::model::{ExpKind, ItemCost, Library, ResonatorDetail};

/// Id do crédito (ouro) nos custos da fonte.
pub const GOLD: u32 = 2;
/// Nível máximo sem ascensão (a primeira ascensão da fonte já leva a 40).
const BASE_CAP: u32 = 20;

/// Planos por Resonator (salvos entre sessões).
pub type Plans = BTreeMap<u32, FarmPlan>;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct FarmPlan {
    /// Nível atual (ainda sem a próxima ascensão) e nível alvo; sempre marcos de `caps`.
    pub from: u32,
    pub to: u32,
    /// (atual, alvo) de cada habilidade com níveis, na ordem da ficha.
    pub skills: Vec<(u8, u8)>,
    /// Nós de atributo que ainda faltam (mesma ordem de `stat_nodes`).
    pub nodes: Vec<bool>,
    /// Entra na soma da tela "Plano de farm".
    pub tracked: bool,
}

impl Default for FarmPlan {
    fn default() -> Self {
        // `to = 0` vira o nível máximo da ficha em `normalize`.
        Self { from: 1, to: 0, skills: vec![], nodes: vec![], tracked: false }
    }
}

/// Marcos de nível: 1, 20 e o limite de cada ascensão (a fonte manda fora de ordem).
pub fn caps(d: &ResonatorDetail) -> Vec<u32> {
    let mut l: Vec<u32> = d.ascension.iter().map(|a| a.level_limit).filter(|x| *x > BASE_CAP).collect();
    l.sort_unstable();
    l.dedup();
    let mut v = vec![1, BASE_CAP];
    v.extend(l);
    v
}

/// Habilidades que sobem de nível: as que têm multiplicadores por nível.
pub fn levelable(d: &ResonatorDetail) -> Vec<usize> {
    d.skills.iter().enumerate().filter(|(_, s)| !s.attributes.is_empty()).map(|(i, _)| i).collect()
}

fn max_skill(d: &ResonatorDetail) -> u8 {
    d.skill_costs.iter().map(|c| c.level).max().unwrap_or(10).clamp(1, 20) as u8
}

/// A ficha traz algum custo? Sem isso a mesa não tem o que somar.
pub fn has_costs(d: &ResonatorDetail) -> bool {
    !d.ascension.is_empty() || !d.skill_costs.is_empty() || d.stat_nodes.iter().any(|n| !n.cost.is_empty())
}

impl FarmPlan {
    /// Ajusta o plano à ficha (quantidade de habilidades e nós, marcos válidos).
    pub fn normalize(&mut self, d: &ResonatorDetail) {
        let caps = caps(d);
        let top = caps.last().copied().unwrap_or(BASE_CAP);
        if !caps.contains(&self.to) {
            self.to = top;
        }
        if !caps.contains(&self.from) {
            self.from = 1;
        }
        if self.from > self.to {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        let mx = max_skill(d);
        self.skills.resize(levelable(d).len(), (1, mx));
        for s in &mut self.skills {
            s.0 = s.0.clamp(1, mx);
            s.1 = s.1.clamp(s.0, mx);
        }
        self.nodes.resize(d.stat_nodes.len(), true);
    }

    /// EXP para ir do nível `from` ao `to` (tabela `level_exp` da fonte). `None` sem a tabela.
    pub fn exp_needed(&self, d: &ResonatorDetail) -> Option<u64> {
        if d.level_exp.is_empty() {
            return None;
        }
        let (a, b) = (self.from as usize, (self.to as usize).min(d.level_exp.len()));
        Some(d.level_exp.get(a..b).map_or(0, |s| s.iter().map(|x| *x as u64).sum()))
    }

    /// Soma do que falta: ascensões no intervalo, níveis de habilidade, nós marcados e o EXP
    /// convertido em `potions` (do que dá mais EXP para o que dá menos).
    pub fn total(&self, d: &ResonatorDetail, potions: &[(ItemCost, u32)]) -> Vec<ItemCost> {
        let mut asc: Vec<_> = d.ascension.iter().collect();
        asc.sort_by_key(|a| a.level_limit);
        let mut parts: Vec<&ItemCost> = vec![];
        let mut gold = 0u64;
        let mut prev = BASE_CAP;
        for a in asc {
            // A ascensão que tira o limite de `prev` é feita no nível `prev`.
            if self.from <= prev && self.to > prev {
                parts.extend(&a.items);
                gold += a.gold;
            }
            prev = a.level_limit;
        }
        for &(cur, tgt) in &self.skills {
            for c in &d.skill_costs {
                if c.level > cur as u32 && c.level <= tgt as u32 {
                    parts.extend(&c.items);
                }
            }
        }
        for (n, on) in d.stat_nodes.iter().zip(&self.nodes) {
            if *on {
                parts.extend(&n.cost);
            }
        }
        let exp_parts = self.exp_needed(d).map(|e| exp_to_items(e, potions)).unwrap_or_default();
        let mut out = sum_costs(parts.into_iter().chain(&exp_parts));
        if gold > 0 {
            match out.iter_mut().find(|x| x.id == GOLD) {
                Some(x) => x.count += gold as u32,
                None => out.push(ItemCost { id: GOLD, count: gold as u32, rarity: 1, icon: None }),
            }
        }
        sort_items(&mut out);
        out
    }

    fn summary(&self, d: &ResonatorDetail) -> String {
        let up = self.skills.iter().filter(|(c, t)| t > c).count();
        let nodes = self.nodes.iter().filter(|n| **n).count();
        format!("Nv. {} → {} · {} de {} habilidades · {} de {} nós", self.from, self.to, up, self.skills.len(), nodes, d.stat_nodes.len())
    }
}

/// Rodapé honesto: o que entrou e o que ficou fora da soma.
fn exp_note(has_exp: bool) -> &'static str {
    if has_exp {
        "O EXP de nível entra convertido em poções (a maior que cabe primeiro). Habilidades inerentes ficam fora: a fonte não traz esse custo."
    } else {
        "Sem EXP de nível nem habilidades inerentes: ligue a Nanoka em Configurações → Fontes de dados e sincronize para somar o EXP."
    }
}

/// EXP → materiais de EXP: o maior que cabe primeiro (como o "auto" do jogo); o resto que não
/// fecha um item menor vira mais um do menor, para nunca faltar.
pub fn exp_to_items(exp: u64, potions: &[(ItemCost, u32)]) -> Vec<ItemCost> {
    let mut left = exp;
    let mut out = vec![];
    for (it, amount) in potions {
        let n = left / *amount as u64;
        if n > 0 {
            out.push(ItemCost { count: n as u32, ..it.clone() });
            left -= n * *amount as u64;
        }
    }
    if left > 0 {
        if let Some((it, _)) = potions.last() {
            match out.iter_mut().find(|x| x.id == it.id) {
                Some(x) => x.count += 1,
                None => out.push(ItemCost { count: 1, ..it.clone() }),
            }
        }
    }
    out
}

/// Raridade maior primeiro; crédito no fim (vai numa linha própria).
pub fn sort_items(v: &mut [ItemCost]) {
    v.sort_by(|a, b| (a.id == GOLD).cmp(&(b.id == GOLD)).then(b.rarity.cmp(&a.rarity)).then(a.id.cmp(&b.id)));
}

fn item_name(store: &crate::app::Store, id: u32) -> String {
    store.item(id).map(|x| loc(&x.name).to_string()).unwrap_or_else(|| format!("Item {id}"))
}

/// Estado da mesa que não é salvo: material escolhido e pulso numa habilidade (link "custo").
#[derive(Default, Clone)]
pub struct MesaUi {
    pub sel: Option<u32>,
    pub focus: Option<(usize, f64)>,
}

// ---------------------------------------------------------------------------
// Mesa (página do Resonator)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn mesa(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, rid: u32, d: &ResonatorDetail, st: &mut MesaUi, tint: Color32, now: f64) {
    if !has_costs(d) {
        ui.label(theme::label("Mesa de farm"));
        ui.label(RichText::new("A fonte não trouxe os custos deste Resonator.").color(MUTED));
        return;
    }
    let mut plan = cx.farm.get(&rid).cloned().unwrap_or_default();
    plan.normalize(d);
    let before = plan.clone();
    let store = cx.store;

    // --- cabeçalho ---
    ui.horizontal(|ui| {
        ui.label(theme::label("Mesa de farm"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (txt, col, fill) = if plan.tracked { ("✓ No plano de farm", STAR, with_alpha(tint, 0.28)) } else { ("+ Plano de farm", TEXT, CONTROL) };
            let b = ui.add(egui::Button::new(RichText::new(txt).size(FS_LABEL).color(col)).fill(fill).corner_radius(R_CONTROL));
            if super::rich_tip(b, Some("Plano de farm"), "Somar ao plano", "Soma este Resonator na tela **Plano de farm**, junto com os outros marcados.", None).clicked() {
                plan.tracked = !plan.tracked;
            }
        });
    });
    ui.add_space(S3);

    // --- nível ---
    let caps = caps(d);
    sub(ui, "Nível", &format!("de {} até {}", plan.from, plan.to));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for c in &caps {
            let c = *c;
            let on = c >= plan.from && c <= plan.to;
            let end = c == plan.from || c == plan.to;
            if super::action_tip(chip(ui, &c.to_string(), on, end, tint), "Mover a ponta mais próxima do intervalo", None).clicked() {
                // Move a ponta mais perto do clique (empate: o alvo).
                if c.abs_diff(plan.from) < c.abs_diff(plan.to) {
                    plan.from = c;
                } else {
                    plan.to = c;
                }
                if plan.from > plan.to {
                    std::mem::swap(&mut plan.from, &mut plan.to);
                }
            }
        }
    });
    ui.add_space(S3);

    // --- habilidades ---
    let lev = levelable(d);
    let mx = max_skill(d);
    if !lev.is_empty() && !d.skill_costs.is_empty() {
        ui.horizontal(|ui| {
            sub(ui, "Habilidades", "atual → alvo");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Todas no máximo") {
                    plan.skills.iter_mut().for_each(|s| s.1 = mx);
                }
                if link(ui, "Nenhuma") {
                    plan.skills.iter_mut().for_each(|s| s.1 = s.0);
                }
            });
        });
        for (k, &si) in lev.iter().enumerate() {
            let s = &d.skills[si];
            let (row, rresp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if let Some((_, t0)) = st.focus.filter(|(fk, _)| *fk == k) {
                let q = ((now - t0) / 1.4) as f32;
                if q < 1.0 {
                    let a = if q < 0.2 { q / 0.2 } else { (1.0 - q) / 0.8 };
                    ui.painter().rect_filled(row, R_CONTROL, with_alpha(tint, 0.30 * a));
                    ui.ctx().request_repaint();
                } else {
                    st.focus = None;
                }
            }
            let p = ui.painter_at(row);
            let nr = text_elided(&p, pos2(row.left() + 2.0, row.center().y - 8.0), &s.kind, FontId::proportional(FS_LABEL + 1.0), TEXT, row.width() - 170.0);
            if rresp.hovered() && nr.width() > 0.0 {
                super::rich_tip(rresp, Some(&s.kind), &s.name, "", None);
            }
            let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
            cu.spacing_mut().item_spacing.x = 4.0;
            let (cur, tgt) = &mut plan.skills[k];
            stepper(&mut cu, ("farm_tgt", rid, k), tgt, *cur, mx);
            cu.label(RichText::new("→").color(FAINT));
            stepper(&mut cu, ("farm_cur", rid, k), cur, 1, mx);
            if *tgt < *cur {
                *tgt = *cur;
            }
        }
        ui.add_space(S3);
    }

    // --- nós de atributo ---
    if !d.stat_nodes.is_empty() {
        ui.horizontal(|ui| {
            sub(ui, "Nós de atributo", &format!("{} de {} faltando", plan.nodes.iter().filter(|n| **n).count(), d.stat_nodes.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Todos") {
                    plan.nodes.iter_mut().for_each(|n| *n = true);
                }
                if link(ui, "Nenhum") {
                    plan.nodes.iter_mut().for_each(|n| *n = false);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, n) in d.stat_nodes.iter().enumerate() {
                let on = plan.nodes[i];
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                let p = ui.painter();
                p.rect(r, R_CONTROL, if on { with_alpha(tint, 0.22) } else { mix(SHELL, CONTROL, hov) }, Stroke::new(1.0, if on { with_alpha(tint, 0.7) } else { LINE }), egui::StrokeKind::Inside);
                if let Some(i) = &n.icon {
                    super::paint_icon(ui, &store.asset_uri(i), r.shrink(5.0), with_alpha(Color32::WHITE, if on { 1.0 } else { 0.3 + 0.3 * hov }));
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let hint = if on { "Falta: entra na soma. Clique se já tem." } else { "Já tem: fora da soma. Clique se falta." };
                if super::rich_tip(resp, Some("Nó de atributo"), &n.title, &n.description, Some(hint)).clicked() {
                    plan.nodes[i] = !on;
                }
            }
        });
        ui.add_space(S3);
    }

    // --- total ---
    let line = ui.available_rect_before_wrap();
    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, LINE));
    ui.add_space(S3);
    let potions = store.exp_items(ExpKind::Resonator);
    let total = plan.total(d, &potions);
    let (gold, items): (Vec<&ItemCost>, Vec<&ItemCost>) = total.iter().partition(|i| i.id == GOLD);
    sub(ui, "Falta farmar", if items.is_empty() && gold.is_empty() { "nada neste intervalo" } else { "clique num material" });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for it in &items {
            let t = item_tile(ui, store, it, 46.0);
            let resp = ui.interact(t.rect, ui.make_persistent_id(("farm_item", rid, it.id)), Sense::click());
            if st.sel == Some(it.id) {
                ui.painter().rect_stroke(t.rect.expand(2.0), R_CONTROL, Stroke::new(1.5, tint), egui::StrokeKind::Outside);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let hint = if st.sel == Some(it.id) { "Clique para fechar quem mais usa." } else { "Clique para ver quem mais usa este material." };
            if super::rich_tip(resp, Some("Material"), &item_name(store, it.id), &format!("Falta **{}**.", fmt_thousands(it.count as u64)), Some(hint)).clicked() {
                st.sel = if st.sel == Some(it.id) { None } else { Some(it.id) };
            }
        }
    });
    if let Some(g) = gold.first() {
        ui.add_space(S2);
        ui.horizontal(|ui| {
            let icon = g.icon.clone().or_else(|| store.item(GOLD).and_then(|i| i.icon.clone()));
            if let Some(i) = icon {
                super::small_icon(ui, store, Some(&i), 20.0);
            }
            ui.label(RichText::new(item_name(store, GOLD)).color(MUTED).size(FS_LABEL));
            ui.label(RichText::new(fmt_thousands(g.count as u64)).monospace().color(SIGNAL));
        });
    }
    if let Some(exp) = plan.exp_needed(d).filter(|e| *e > 0 && !potions.is_empty()) {
        ui.add_space(S1);
        ui.horizontal(|ui| {
            ui.label(RichText::new("EXP de nível").color(MUTED).size(FS_LABEL));
            ui.label(RichText::new(fmt_thousands(exp)).monospace().color(STAR));
        });
    }
    ui.add_space(S2);
    ui.label(RichText::new(exp_note(!d.level_exp.is_empty() && !potions.is_empty())).color(FAINT).size(FS_LABEL));

    // --- quem mais usa ---
    if let Some(id) = st.sel.filter(|id| items.iter().any(|i| i.id == *id)) {
        ui.add_space(S3);
        egui::Frame::new().fill(SHELL).corner_radius(R_PANEL).inner_margin(egui::Margin::same(S3 as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Quem mais usa · {}", item_name(store, id))).color(STAR).size(FS_CONTROL));
            ui.add_space(S1);
            let usage = store.usage();
            let (rs, ws): (Vec<u32>, Vec<u32>) = usage.get(&id).map(|u| (u.resonators.iter().copied().filter(|r| *r != rid).collect(), u.weapons.clone())).unwrap_or_default();
            if rs.is_empty() && ws.is_empty() {
                ui.label(RichText::new("Só este Resonator usa este material.").color(MUTED).size(FS_LABEL));
                return;
            }
            ui.label(RichText::new(format!("Farmar isso também adianta {} Resonators e {} armas.", rs.len(), ws.len())).color(MUTED).size(FS_LABEL));
            ui.add_space(S2);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for r in rs.iter().filter_map(|x| lib.resonator(*x)) {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    let c = element_color(&element_key(lib, r));
                    ui.painter().circle_filled(rect.center(), 16.0, CONTROL);
                    if let Some(i) = &r.icon {
                        paint_round_image(ui.ctx(), ui.painter(), &store.asset_uri(i), rect, Color32::WHITE);
                    }
                    ui.painter().circle_stroke(rect.center(), 16.0, Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, with_alpha(c, 0.8)));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if super::rich_tip(resp, Some("Resonator"), loc(&r.name), "", Some("Clique para abrir.")).clicked() {
                        cx.actions.push(Action::Go(View::Resonator(r.id)));
                    }
                }
                for w in ws.iter().filter_map(|x| lib.weapon(*x)) {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    let (t, _) = theme::rarity_gradient(w.rarity);
                    ui.painter().rect(rect, R_CONTROL, SHELL, Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, with_alpha(t, 0.7)), egui::StrokeKind::Inside);
                    if let Some(i) = &w.icon {
                        super::paint_icon(ui, &store.asset_uri(i), rect.shrink(2.0), Color32::WHITE);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if super::rich_tip(resp, Some("Arma"), loc(&w.name), "", Some("Clique para abrir.")).clicked() {
                        cx.actions.push(Action::Go(View::Weapon(w.id)));
                    }
                }
            });
        });
    }

    if plan != before {
        cx.farm.insert(rid, plan);
    }
}

/// Rótulo de grupo com uma nota curta ao lado.
fn sub(ui: &mut egui::Ui, title: &str, note: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(TEXT).size(FS_CONTROL));
        ui.label(RichText::new(note).color(FAINT).size(FS_LABEL));
    });
}

fn link(ui: &mut egui::Ui, text: &str) -> bool {
    let r = ui.add(egui::Button::new(RichText::new(text).color(SKY).size(FS_LABEL)).frame(false));
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r.clicked()
}

fn chip(ui: &mut egui::Ui, text: &str, on: bool, end: bool, tint: Color32) -> Response {
    let font = FontId::monospace(FS_LABEL);
    let w = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(w + 16.0, 24.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let fill = if on { with_alpha(tint, if end { 0.50 } else { 0.18 }) } else { mix(CONTROL, LINE_STRONG, hov * 0.5) };
    let p = ui.painter();
    p.rect(r, R_CONTROL, fill, Stroke::new(1.0, if on { with_alpha(tint, 0.7) } else { LINE }), egui::StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, text, font, if on { STAR } else { mix(MUTED, TEXT, hov) });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// [−] valor [+] num controle só; respeita `lo..=hi`.
fn stepper(ui: &mut egui::Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, v: &mut u8, lo: u8, hi: u8) {
    let (r, _) = ui.allocate_exact_size(vec2(72.0, 24.0), Sense::hover());
    ui.painter().rect(r, R_CONTROL, SHELL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    for (delta, glyph) in [(-1i32, "−"), (1, "+")] {
        let br = if delta < 0 { Rect::from_min_size(r.min, vec2(22.0, 24.0)) } else { Rect::from_min_size(pos2(r.right() - 22.0, r.top()), vec2(22.0, 24.0)) };
        let enabled = if delta < 0 { *v > lo } else { *v < hi };
        let resp = ui.interact(br, ui.make_persistent_id((salt, delta)), if enabled { Sense::click() } else { Sense::hover() });
        let hov = ui.ctx().animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.1);
        if hov > 0.0 {
            ui.painter().rect_filled(br.shrink(1.0), R_CONTROL, with_alpha(STAR, 0.08 * hov));
        }
        ui.painter().text(br.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(FS_CONTROL), if enabled { mix(MUTED, STAR, hov) } else { FAINT });
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if enabled && resp.clicked() {
            *v = (*v as i32 + delta) as u8;
        }
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, v.to_string(), FontId::monospace(FS_CONTROL), STAR);
}

// ---------------------------------------------------------------------------
// Plano de farm (todos os Resonators marcados)
// ---------------------------------------------------------------------------

pub fn show_plan(ui: &mut egui::Ui, cx: &mut Ctx) {
    egui::ScrollArea::vertical().id_salt("farm_plan").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8 + 8, right: S5 as i8 + 8, top: S5 as i8 + 4, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let t = ui.label(theme::title("Plano de farm", FS_PAGE));
            theme::accent_bar(ui.painter(), Rect::from_min_size(t.rect.left_bottom() + vec2(0.0, 4.0), vec2(36.0, 3.0)), true);
            ui.add_space(S3);
            ui.label(RichText::new("Soma o que falta de cada Resonator marcado na Mesa de farm. Use Editar para ajustar o plano de cada um aqui mesmo.").color(MUTED));
            ui.add_space(S5);
            let Some(lib) = cx.store.library.clone() else {
                return;
            };
            let potions = cx.store.exp_items(ExpKind::Resonator);
            let tracked: Vec<(u32, FarmPlan)> = cx.farm.iter().filter(|(_, p)| p.tracked).map(|(i, p)| (*i, p.clone())).collect();
            let mut rows = vec![];
            for (id, mut plan) in tracked {
                let (Some(r), Some(d)) = (lib.resonator(id), cx.store.detail(id)) else { continue };
                plan.normalize(&d);
                let total = plan.total(&d, &potions);
                let summary = plan.summary(&d);
                rows.push((r, d, total, summary));
            }
            if rows.is_empty() {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_state(ui, "Nenhum Resonator no plano", "Abra um Resonator e use “+ Plano de farm” na Mesa de farm. A soma de todos aparece aqui.");
                    if ui.button("Ver Resonators").clicked() {
                        cx.actions.push(Action::Go(View::Catalog));
                    }
                });
                return;
            }
            let w = ui.available_width();
            let lw = if w >= 980.0 { (w * 0.36).floor() } else { w };
            let mut remove: Option<u32> = None;
            // Um card aberto por vez: editar aqui mesmo, sem ir até a página do Resonator.
            let open_id = egui::Id::unique("farm_plan_open");
            let now = ui.input(|i| i.time);
            let left = |ui: &mut egui::Ui, cx: &mut Ctx, remove: &mut Option<u32>| {
                let mut open: Option<u32> = ui.ctx().data(|d| d.get_temp(open_id)).flatten();
                ui.label(theme::label(format!("No plano · {}", rows.len())));
                ui.add_space(S2);
                for (r, d, total, summary) in &rows {
                    let tint = element_color(&element_key(&lib, r));
                    let editing = open == Some(r.id);
                    let frame = if editing { theme::panel_frame().stroke(Stroke::new(1.0, with_alpha(tint, 0.6))) } else { theme::panel_frame() };
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                            ui.painter().circle_filled(ar.center(), 20.0, CONTROL);
                            if let Some(i) = &r.icon {
                                paint_round_image(ui.ctx(), ui.painter(), &cx.store.asset_uri(i), ar, Color32::WHITE);
                            }
                            ui.painter().circle_stroke(ar.center(), 20.0, Stroke::new(1.0, tint));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(theme::title(loc(&r.name), FS_CONTROL + 1.0));
                                ui.label(RichText::new(summary).color(MUTED).size(FS_LABEL));
                                let n = total.iter().filter(|i| i.id != GOLD).count();
                                ui.label(RichText::new(format!("{n} materiais diferentes")).color(FAINT).size(FS_LABEL));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if super::action_tip(ui.button("Tirar"), "Tira do plano (os ajustes ficam guardados)", None).clicked() {
                                    *remove = Some(r.id);
                                }
                                if super::action_tip(ui.button("Abrir"), "Ir para a página do Resonator", None).clicked() {
                                    cx.actions.push(Action::Go(View::Resonator(r.id)));
                                }
                                let label = if editing { RichText::new("Fechar").color(STAR) } else { RichText::new("Editar") };
                                let fill = if editing { with_alpha(tint, 0.28) } else { CONTROL };
                                if ui.add(egui::Button::new(label).fill(fill)).clicked() {
                                    open = if editing { None } else { Some(r.id) };
                                }
                            });
                        });
                        if editing {
                            ui.add_space(S3);
                            let line = ui.available_rect_before_wrap();
                            ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, LINE));
                            ui.add_space(S3);
                            let key = egui::Id::unique(("farm_plan_mesa", r.id));
                            let mut st: MesaUi = ui.ctx().data(|m| m.get_temp(key)).unwrap_or_default();
                            mesa(ui, cx, &lib, r.id, d, &mut st, tint, now);
                            ui.ctx().data_mut(|m| m.insert_temp(key, st));
                        }
                    });
                    ui.add_space(S2);
                }
                ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
            };
            let right = |ui: &mut egui::Ui, store: &crate::app::Store| {
                let all = sum_costs(rows.iter().flat_map(|(_, _, t, _)| t.iter()));
                let mut all = all;
                sort_items(&mut all);
                ui.label(theme::label(format!("Total do plano · {} materiais", all.iter().filter(|i| i.id != GOLD).count())));
                ui.add_space(S2);
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(S3, S2);
                        for it in &all {
                            let (cell, cresp) = ui.allocate_exact_size(vec2(230.0, 52.0), Sense::hover());
                            let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(Layout::left_to_right(Align::Center)));
                            let mut shown = it.clone();
                            if shown.icon.is_none() {
                                shown.icon = store.item(it.id).and_then(|i| i.icon.clone());
                            }
                            item_tile(&mut cu, store, &shown, 48.0);
                            let name = item_name(store, it.id);
                            let tr = Rect::from_min_max(pos2(cell.left() + 58.0, cell.top()), cell.max);
                            let p = ui.painter_at(tr);
                            text_elided(&p, pos2(tr.left(), cell.center().y - 17.0), &name, FontId::proportional(FS_LABEL + 1.0), TEXT, tr.width() - 4.0);
                            p.text(pos2(tr.left(), cell.center().y + 10.0), Align2::LEFT_CENTER, format!("× {}", fmt_thousands(it.count as u64)), FontId::monospace(FS_LABEL), rarity_color(it.rarity.max(1)));
                            // Quanto vem de cada Resonator.
                            cresp.on_hover_ui(|ui| {
                                super::tip_title(ui, &name, Some("Material"));
                                super::tip_section(ui, "Quanto vem de cada Resonator");
                                for (r, _, t, _) in &rows {
                                    if let Some(x) = t.iter().find(|x| x.id == it.id) {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(loc(&r.name)).size(FS_LABEL + 1.0).color(TEXT));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(RichText::new(format!("× {}", fmt_thousands(x.count as u64))).monospace().size(FS_LABEL).color(STAR));
                                            });
                                        });
                                    }
                                }
                            });
                        }
                    });
                    ui.add_space(S2);
                    ui.label(RichText::new(exp_note(!potions.is_empty())).color(FAINT).size(FS_LABEL));
                });
            };
            if lw < w {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = S4;
                    ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(lw);
                        left(ui, cx, &mut remove);
                    });
                    let rw = ui.available_width();
                    ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(rw);
                        right(ui, cx.store);
                    });
                });
            } else {
                left(ui, cx, &mut remove);
                ui.add_space(S4);
                right(ui, cx.store);
            }
            if let Some(id) = remove {
                if let Some(p) = cx.farm.get_mut(&id) {
                    p.tracked = false;
                }
            }
        });
    });
}
