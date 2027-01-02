//! Mesa de farm: quanto material falta para levar um Resonator ou uma arma de um ponto a outro.
//!
//! Só soma o que as fontes trazem:
//! - Resonator: ascensão, custo de nível de habilidade, habilidades inerentes e nós de atributo
//!   (Encore) e o EXP por nível com o EXP de cada poção (Nanoka).
//! - Arma: ascensão e créditos (Encore). O EXP de nível das armas fica fora: nenhuma fonte traz a
//!   tabela de EXP por nível delas.
//!
//! Resonators e armas dividem o mesmo mapa de planos (os ids não se cruzam: armas têm 8 dígitos).

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tethys_sync::model::{ExpKind, ItemCost, Library, ResonatorDetail, WeaponDetail};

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
    /// Habilidades inerentes que ainda faltam (mesma ordem de [`inherent`]).
    pub inherent: Vec<bool>,
    /// Entra na soma da tela "Plano de farm".
    pub tracked: bool,
}

impl Default for FarmPlan {
    fn default() -> Self {
        // `to = 0` vira o nível máximo da ficha em `normalize`.
        Self { from: 1, to: 0, skills: vec![], nodes: vec![], inherent: vec![], tracked: false }
    }
}

/// Habilidades com custo único de desbloqueio (as inerentes de combate), na ordem da ficha.
pub fn inherent(d: &ResonatorDetail) -> Vec<usize> {
    d.skills.iter().enumerate().filter(|(_, s)| !s.cost.is_empty()).map(|(i, _)| i).collect()
}

/// Nível máximo da arma (o último ponto dos atributos; sem eles, o último marco de ascensão).
pub fn weapon_max(d: &WeaponDetail) -> u32 {
    d.stats.iter().filter_map(|s| s.levels.last()).map(|p| p.level).max().or_else(|| d.ascension.iter().map(|a| a.level_limit).max()).unwrap_or(1).max(1)
}

/// Marcos de nível da arma: 1, cada nível em que ela ascende (nas armas, `level_limit` é o nível
/// em que se ascende: 20, 40 … 80) e o nível máximo.
pub fn weapon_caps(d: &WeaponDetail) -> Vec<u32> {
    let top = weapon_max(d);
    let mut v: Vec<u32> = d.ascension.iter().map(|a| a.level_limit).filter(|l| *l > 1 && *l < top).collect();
    v.push(1);
    v.push(top);
    v.sort_unstable();
    v.dedup();
    v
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
    !d.ascension.is_empty() || !d.skill_costs.is_empty() || d.stat_nodes.iter().any(|n| !n.cost.is_empty()) || d.skills.iter().any(|s| !s.cost.is_empty())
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
        self.inherent.resize(inherent(d).len(), true);
    }

    /// Ajusta o plano de uma arma: só o intervalo de nível vale (sem habilidades nem nós).
    pub fn normalize_weapon(&mut self, d: &WeaponDetail) {
        let caps = weapon_caps(d);
        let top = caps.last().copied().unwrap_or(1);
        if !caps.contains(&self.to) {
            self.to = top;
        }
        if !caps.contains(&self.from) {
            self.from = 1;
        }
        if self.from > self.to {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        self.skills.clear();
        self.nodes.clear();
        self.inherent.clear();
    }

    /// Custos da arma no intervalo: cada ascensão feita entre `from` e `to` (a de nível `L` entra
    /// quando `from ≤ L < to`), com os créditos como item `GOLD`.
    pub fn weapon_parts(&self, d: &WeaponDetail) -> Vec<(Use, ItemCost)> {
        let mut out: Vec<(Use, ItemCost)> = vec![];
        let mut gold = 0u64;
        for a in &d.ascension {
            if self.from <= a.level_limit && a.level_limit < self.to {
                out.extend(a.items.iter().map(|i| (Use::Ascension, i.clone())));
                gold += a.gold;
            }
        }
        if gold > 0 {
            out.push((Use::Ascension, ItemCost { id: GOLD, count: gold.min(u32::MAX as u64) as u32, rarity: 1, icon: None }));
        }
        out
    }

    pub(super) fn weapon_summary(&self, d: &WeaponDetail) -> String {
        let n = d.ascension.iter().filter(|a| self.from <= a.level_limit && a.level_limit < self.to).count();
        format!("Nv. {} → {} · {n} {}", self.from, self.to, if n == 1 { "ascensão" } else { "ascensões" })
    }

    /// EXP para ir do nível `from` ao `to` (tabela `level_exp` da fonte). `None` sem a tabela.
    pub fn exp_needed(&self, d: &ResonatorDetail) -> Option<u64> {
        if d.level_exp.is_empty() {
            return None;
        }
        let (a, b) = (self.from as usize, (self.to as usize).min(d.level_exp.len()));
        Some(d.level_exp.get(a..b).map_or(0, |s| s.iter().map(|x| *x as u64).sum()))
    }

    /// Cada custo do intervalo com a parte do plano de onde vem: ascensões no intervalo, níveis
    /// de habilidade, nós marcados e o EXP convertido em `potions` (do que dá mais EXP para o
    /// que dá menos). O crédito da ascensão entra como item `GOLD`.
    pub fn parts(&self, d: &ResonatorDetail, potions: &[(ItemCost, u32)]) -> Vec<(Use, ItemCost)> {
        let mut asc: Vec<_> = d.ascension.iter().collect();
        asc.sort_by_key(|a| a.level_limit);
        let mut out: Vec<(Use, ItemCost)> = vec![];
        let mut gold = 0u64;
        let mut prev = BASE_CAP;
        for a in asc {
            // A ascensão que tira o limite de `prev` é feita no nível `prev`.
            if self.from <= prev && self.to > prev {
                out.extend(a.items.iter().map(|i| (Use::Ascension, i.clone())));
                gold += a.gold;
            }
            prev = a.level_limit;
        }
        for &(cur, tgt) in &self.skills {
            for c in &d.skill_costs {
                if c.level > cur as u32 && c.level <= tgt as u32 {
                    out.extend(c.items.iter().map(|i| (Use::Skills, i.clone())));
                }
            }
        }
        for (n, on) in d.stat_nodes.iter().zip(&self.nodes) {
            if *on {
                out.extend(n.cost.iter().map(|i| (Use::Nodes, i.clone())));
            }
        }
        for (si, on) in inherent(d).into_iter().zip(&self.inherent) {
            if *on {
                out.extend(d.skills[si].cost.iter().map(|i| (Use::Inherent, i.clone())));
            }
        }
        if let Some(e) = self.exp_needed(d) {
            out.extend(exp_to_items(e, potions).into_iter().map(|i| (Use::Exp, i)));
        }
        if gold > 0 {
            out.push((Use::Ascension, ItemCost { id: GOLD, count: gold.min(u32::MAX as u64) as u32, rarity: 1, icon: None }));
        }
        out
    }

    /// Soma do que falta (todas as partes juntas, por item).
    pub fn total(&self, d: &ResonatorDetail, potions: &[(ItemCost, u32)]) -> Vec<ItemCost> {
        let parts = self.parts(d, potions);
        let mut out = sum_costs(parts.iter().map(|(_, c)| c));
        sort_items(&mut out);
        out
    }

    pub(super) fn summary(&self, d: &ResonatorDetail) -> String {
        let mut s = format!("Nv. {} → {}", self.from, self.to);
        // Sem habilidades com níveis na ficha, "0 de 0" só confunde: fica fora.
        if !self.skills.is_empty() {
            let up = self.skills.iter().filter(|(c, t)| t > c).count();
            s += &format!(" · {up} de {} habilidades", self.skills.len());
        }
        if !d.stat_nodes.is_empty() {
            s += &format!(" · {} de {} nós", self.nodes.iter().filter(|n| **n).count(), d.stat_nodes.len());
        }
        if !self.inherent.is_empty() {
            s += &format!(" · {} de {} inerentes", self.inherent.iter().filter(|n| **n).count(), self.inherent.len());
        }
        s
    }
}

/// De que parte do plano vem um custo.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Use {
    Ascension,
    Skills,
    Inherent,
    Nodes,
    Exp,
}

impl Use {
    pub(super) fn label(self) -> &'static str {
        match self {
            Use::Ascension => "Ascensão",
            Use::Skills => "Habilidades",
            Use::Inherent => "Habilidades inerentes",
            Use::Nodes => "Nós de atributo",
            Use::Exp => "EXP de nível",
        }
    }
}

/// Rodapé honesto: o que entrou e o que ficou fora da soma.
fn exp_note(exp_known: bool, has_potions: bool) -> &'static str {
    match (exp_known, has_potions) {
        (true, true) => "O EXP de nível entra convertido em poções (a maior que cabe primeiro).",
        (true, false) => "O EXP de nível está somado, mas as poções não vieram na última sincronização: sincronize de novo para vê-las na lista.",
        (false, _) => "Sem EXP de nível: ligue a Nanoka em Configurações → Dados do jogo e sincronize para somar o EXP.",
    }
}

/// Rodapé da arma: o EXP de nível dela não vem em fonte nenhuma.
pub(super) const WEAPON_NOTE: &str = "Soma a ascensão e os créditos. O EXP de nível da arma fica fora: nenhuma fonte traz a tabela de EXP por nível das armas.";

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

/// Estado da mesa que não é salvo: material escolhido e pulso numa habilidade (link "custo").
#[derive(Default, Clone)]
pub struct MesaUi {
    pub sel: Option<u32>,
    pub focus: Option<(usize, f64)>,
    /// Aberta dentro do Plano de farm: sem o botão de marcar (o card já tem "Tirar") e sem a
    /// nota do EXP (o total ao lado já mostra).
    pub in_plan: bool,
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
    if !st.in_plan {
        ui.horizontal(|ui| {
            ui.label(theme::label("Mesa de farm"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = plan_btn(ui, plan.tracked);
                if super::rich_tip(b, Some("Plano de farm"), "Somar ao plano", "Soma este Resonator na tela **Plano de farm**, junto com os outros marcados.", None).clicked() {
                    plan.tracked = !plan.tracked;
                }
            });
        });
        ui.add_space(S3);
    }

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

    // --- habilidades inerentes (desbloqueio único, com custo próprio) ---
    let inh = inherent(d);
    if !inh.is_empty() {
        ui.horizontal(|ui| {
            sub(ui, "Habilidades inerentes", &format!("{} de {} faltando", plan.inherent.iter().filter(|n| **n).count(), inh.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Todas") {
                    plan.inherent.iter_mut().for_each(|n| *n = true);
                }
                if link(ui, "Nenhuma") {
                    plan.inherent.iter_mut().for_each(|n| *n = false);
                }
            });
        });
        for (k, &si) in inh.iter().enumerate() {
            let s = &d.skills[si];
            let on = plan.inherent[k];
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            let p = ui.painter_at(row);
            if hov > 0.0 {
                p.rect_filled(row, R_CONTROL, with_alpha(STAR, 0.035 * hov));
            }
            // O ícone da habilidade num quadro que acende quando falta (mesmo código dos nós).
            let ir = Rect::from_min_size(pos2(row.left() + 2.0, row.center().y - 15.0), Vec2::splat(30.0));
            p.rect(ir, R_CONTROL, if on { with_alpha(tint, 0.22) } else { mix(SHELL, CONTROL, hov) }, Stroke::new(1.0, if on { with_alpha(tint, 0.7) } else { LINE }), egui::StrokeKind::Inside);
            if let Some(i) = &s.icon {
                super::paint_icon(ui, &store.asset_uri(i), ir.shrink(5.0), with_alpha(Color32::WHITE, if on { 1.0 } else { 0.3 + 0.3 * hov }));
            }
            // Nome e, à direita, o custo em ícones pequenos (o que ela pede de verdade).
            let mats: Vec<&ItemCost> = s.cost.iter().filter(|i| i.id != GOLD).collect();
            let (sz, gap) = (22.0, 4.0);
            let cost_w = mats.len() as f32 * (sz + gap);
            text_elided(&p, pos2(ir.right() + S2, row.center().y - 8.0), &s.name, FontId::proportional(FS_LABEL + 1.0), if on { TEXT } else { FAINT }, row.width() - ir.width() - cost_w - S3 * 2.0);
            let mut x = row.right() - cost_w;
            for it in &mats {
                paint_mat(ui, store, it, Rect::from_min_size(pos2(x, row.center().y - sz / 2.0), Vec2::splat(sz)), !on, 0.0);
                x += sz + gap;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let cost = s.cost.iter().map(|i| format!("{} × **{}**", item_name(store, i.id), fmt_thousands(i.count as u64))).collect::<Vec<_>>().join("\n");
            let hint = if on { "Falta: entra na soma. Clique se já tem." } else { "Já tem: fora da soma. Clique se falta." };
            if super::rich_tip(resp, Some("Habilidade inerente"), &s.name, &cost, Some(hint)).clicked() {
                plan.inherent[k] = !on;
            }
        }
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
    if let Some(exp) = plan.exp_needed(d).filter(|e| *e > 0) {
        ui.add_space(S1);
        ui.horizontal(|ui| {
            ui.label(RichText::new("EXP de nível").color(MUTED).size(FS_LABEL));
            ui.label(RichText::new(fmt_thousands(exp)).monospace().color(STAR));
        });
    }
    if !st.in_plan {
        ui.add_space(S2);
        ui.label(RichText::new(exp_note(!d.level_exp.is_empty(), !potions.is_empty())).color(FAINT).size(FS_LABEL));
    }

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
            ui.label(RichText::new(format!("Farmar isso também adianta {} e {}.", plural(rs.len(), "Resonator", "Resonators"), plural(ws.len(), "arma", "armas"))).color(MUTED).size(FS_LABEL));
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

/// Mesa de farm da arma: o intervalo de nível (marcos de ascensão) e o que falta farmar nele.
/// Na página da arma tem o botão de somar ao plano; dentro do Plano de farm (`in_plan`), não.
pub fn weapon_mesa(ui: &mut egui::Ui, cx: &mut Ctx, wid: u32, d: &WeaponDetail, in_plan: bool, tint: Color32) {
    if d.ascension.is_empty() {
        ui.label(theme::label("Mesa de farm"));
        ui.label(RichText::new("A fonte não trouxe a ascensão desta arma.").color(MUTED));
        return;
    }
    let mut plan = cx.farm.get(&wid).cloned().unwrap_or_default();
    plan.normalize_weapon(d);
    let before = plan.clone();
    let store = cx.store;

    if !in_plan {
        ui.horizontal(|ui| {
            ui.label(theme::label("Mesa de farm"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = plan_btn(ui, plan.tracked);
                if super::rich_tip(b, Some("Plano de farm"), "Somar ao plano", "Soma esta arma na tela **Plano de farm**, junto com os Resonators e as armas marcados.", None).clicked() {
                    plan.tracked = !plan.tracked;
                }
            });
        });
        ui.add_space(S3);
    }

    sub(ui, "Nível", &format!("de {} até {}", plan.from, plan.to));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for c in weapon_caps(d) {
            let on = c >= plan.from && c <= plan.to;
            let end = c == plan.from || c == plan.to;
            if super::action_tip(chip(ui, &c.to_string(), on, end, tint), "Mover a ponta mais próxima do intervalo", None).clicked() {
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

    let line = ui.available_rect_before_wrap();
    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, LINE));
    ui.add_space(S3);
    let mut total = sum_costs(plan.weapon_parts(d).iter().map(|(_, c)| c));
    sort_items(&mut total);
    let (gold, items): (Vec<&ItemCost>, Vec<&ItemCost>) = total.iter().partition(|i| i.id == GOLD);
    sub(ui, "Falta farmar", if items.is_empty() && gold.is_empty() { "nada neste intervalo" } else { "" });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for it in &items {
            let t = item_tile(ui, store, it, 46.0);
            let resp = ui.interact(t.rect, ui.make_persistent_id(("wfarm_item", wid, it.id)), Sense::hover());
            super::rich_tip(resp, Some("Material"), &item_name(store, it.id), &format!("Falta **{}**.", fmt_thousands(it.count as u64)), None);
        }
    });
    if let Some(g) = gold.first() {
        ui.add_space(S2);
        ui.horizontal(|ui| {
            if let Some(i) = store.item(GOLD).and_then(|i| i.icon.clone()) {
                super::small_icon(ui, store, Some(&i), 20.0);
            }
            ui.label(RichText::new(item_name(store, GOLD)).color(MUTED).size(FS_LABEL));
            ui.label(RichText::new(fmt_thousands(g.count as u64)).monospace().color(SIGNAL));
        });
    }
    if !in_plan {
        ui.add_space(S2);
        ui.label(RichText::new(WEAPON_NOTE).color(FAINT).size(FS_LABEL));
    }
    if plan != before {
        cx.farm.insert(wid, plan);
    }
}

/// Rótulo de grupo com uma nota curta ao lado.
fn sub(ui: &mut egui::Ui, title: &str, note: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(TEXT).size(FS_CONTROL));
        ui.label(RichText::new(note).color(FAINT).size(FS_LABEL));
    });
}

/// "+ Plano de farm" / "✓ No plano de farm": o mesmo na Mesa e no topo da ficha da arma.
pub fn plan_btn(ui: &mut egui::Ui, tracked: bool) -> Response {
    let (glyph, text) = if tracked { (theme::icon::CHECK, "No plano de farm") } else { (theme::icon::PLUS, "Plano de farm") };
    pill_small(ui, &with_icon(glyph, text), if tracked { Btn::Primary } else { Btn::Ghost }, true)
}

fn link(ui: &mut egui::Ui, text: &str) -> bool {
    super::link(ui, text).clicked()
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

fn item_icon(store: &crate::app::Store, it: &ItemCost) -> Option<String> {
    it.icon.clone().or_else(|| store.item(it.id).and_then(|i| i.icon.clone())).filter(|i| store.has_asset(i)).map(|i| store.asset_uri(&i))
}

/// Ícone de material no degradê da raridade (igual ao `item_tile`, mas só pintura: quem chama
/// cuida do clique). `done` apaga o tile e põe um visto.
pub(crate) fn paint_mat(ui: &egui::Ui, store: &crate::app::Store, it: &ItemCost, r: Rect, done: bool, hov: f32) {
    let (t, b) = theme::rarity_gradient(it.rarity);
    let p = ui.painter_at(r.expand(4.0));
    let rad = if r.width() < 32.0 { 4 } else { R_CONTROL };
    p.rect_filled(r, rad, SHELL);
    theme::gradient_rounded(&p, r, rad, with_alpha(t, 0.30 + 0.15 * hov), with_alpha(b, 0.55 + 0.15 * hov), false);
    if let Some(uri) = item_icon(store, it) {
        paint_rounded_image(ui, &uri, r.shrink(1.0), rad.saturating_sub(1));
    } else {
        // A fonte ainda não publicou a imagem: um sinal disso, em vez de um quadro vazio.
        theme::paint_icon(&p, r.center(), theme::icon::IMAGE, r.width() * 0.36, with_alpha(STAR, 0.35));
    }
    p.rect_stroke(r, rad, Stroke::new(1.0, with_alpha(t, 0.25 + 0.5 * hov)), egui::StrokeKind::Inside);
    if done {
        p.rect_filled(r, rad, with_alpha(SHELL, 0.68));
        let rr = (r.width() * 0.2).clamp(5.0, 9.0);
        let c = r.right_bottom() - vec2(rr - 1.0, rr - 1.0);
        p.circle_filled(c, rr, STAR);
        p.circle_stroke(c, rr, Stroke::new(1.5, PANEL));
        // Visto desenhado (a fonte da UI não garante o glifo ✓ em todo tamanho).
        let s = rr * 0.5;
        p.line_segment([c + vec2(-s, 0.0), c + vec2(-s * 0.25, s * 0.7)], Stroke::new(1.6, SHELL));
        p.line_segment([c + vec2(-s * 0.25, s * 0.7), c + vec2(s, -s * 0.6)], Stroke::new(1.6, SHELL));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::{Ascension, Skill};

    fn item(id: u32, count: u32) -> ItemCost {
        ItemCost { id, count, rarity: 2, icon: None }
    }

    fn arma() -> WeaponDetail {
        let asc = |l, g, id| Ascension { level_limit: l, gold: g, items: vec![item(id, 1)] };
        WeaponDetail { ascension: vec![asc(20, 100, 11), asc(40, 200, 12), asc(80, 400, 16)], ..Default::default() }
    }

    #[test]
    fn arma_soma_so_as_ascensoes_do_intervalo() {
        let d = arma();
        // Sem atributos por nível, o máximo é o último marco de ascensão.
        assert_eq!(weapon_caps(&d), vec![1, 20, 40, 80]);
        let p = FarmPlan { from: 20, to: 80, ..Default::default() };
        let ids: Vec<u32> = p.weapon_parts(&d).iter().map(|(_, c)| c.id).collect();
        assert_eq!(ids, vec![11, 12, GOLD]);
        assert_eq!(p.weapon_parts(&d).last().unwrap().1.count, 300);
        let nada = FarmPlan { from: 80, to: 80, ..Default::default() };
        assert!(nada.weapon_parts(&d).is_empty());
    }

    #[test]
    fn inerentes_marcadas_entram_no_plano() {
        let sk = |cost: Vec<ItemCost>| Skill { kind: "Habilidade Inerente".into(), name: "x".into(), description: String::new(), icon: None, attributes: vec![], cost };
        let d = ResonatorDetail { skills: vec![sk(vec![]), sk(vec![item(7, 3)]), sk(vec![item(8, 1)])], ..Default::default() };
        assert_eq!(inherent(&d), vec![1, 2]);
        let p = FarmPlan { from: 1, to: 1, inherent: vec![false, true], ..Default::default() };
        let got: Vec<(Use, u32)> = p.parts(&d, &[]).iter().map(|(u, c)| (*u, c.id)).collect();
        assert_eq!(got, vec![(Use::Inherent, 8)]);
    }
}
