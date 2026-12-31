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
use std::sync::Arc;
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

    pub fn weapon_summary(&self, d: &WeaponDetail) -> String {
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

    pub fn summary(&self, d: &ResonatorDetail) -> String {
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
    fn label(self) -> &'static str {
        match self {
            Use::Ascension => "Ascensão",
            Use::Skills => "Habilidades",
            Use::Inherent => "Habilidades inerentes",
            Use::Nodes => "Nós de atributo",
            Use::Exp => "EXP de nível",
        }
    }
}

/// Grupo do total, pelo que o material sobe. Um material de ascensão que também entra nas
/// habilidades fica num grupo próprio, para não aparecer duas vezes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Group {
    Ascension,
    Both,
    Skills,
    Exp,
}

impl Group {
    fn of(uses: &BTreeMap<Use, u64>) -> Group {
        let asc = uses.contains_key(&Use::Ascension);
        let sk = uses.contains_key(&Use::Skills) || uses.contains_key(&Use::Nodes) || uses.contains_key(&Use::Inherent);
        match (asc, sk) {
            (true, true) => Group::Both,
            (true, false) => Group::Ascension,
            (false, true) => Group::Skills,
            (false, false) => Group::Exp,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Group::Ascension => "Ascensão",
            Group::Both => "Ascensão e habilidades",
            Group::Skills => "Habilidades, inerentes e nós",
            Group::Exp => "EXP de nível",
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
const WEAPON_NOTE: &str = "Soma a ascensão e os créditos. O EXP de nível da arma fica fora: nenhuma fonte traz a tabela de EXP por nível das armas.";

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

// ---------------------------------------------------------------------------
// Plano de farm (todos os Resonators marcados)
// ---------------------------------------------------------------------------

/// De quem é um card do plano.
enum Subject {
    Res(Arc<ResonatorDetail>),
    Weapon(Arc<WeaponDetail>),
}

/// Um card do plano (Resonator ou arma), já com o que falta.
struct Row {
    id: u32,
    name: String,
    icon: Option<String>,
    /// Raridade, quando é arma (o card troca o retrato redondo pelo quadro da arma).
    weapon_rarity: Option<u8>,
    tint: Color32,
    subject: Subject,
    total: Vec<ItemCost>,
    summary: String,
    parts: Vec<(Use, ItemCost)>,
    exp: u64,
}

impl Row {
    #[allow(clippy::too_many_arguments)]
    fn new(id: u32, name: String, icon: Option<String>, weapon_rarity: Option<u8>, tint: Color32, subject: Subject, parts: Vec<(Use, ItemCost)>, summary: String, exp: u64) -> Row {
        let mut total = sum_costs(parts.iter().map(|(_, c)| c));
        sort_items(&mut total);
        Row { id, name, icon, weapon_rarity, tint, subject, total, summary, parts, exp }
    }
}

pub fn show_plan(ui: &mut egui::Ui, cx: &mut Ctx) {
    egui::ScrollArea::vertical().id_salt("farm_plan").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S5 as i8, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            page_header(ui, "Plano de farm", "Soma o que falta de cada Resonator e arma marcados na Mesa de farm. Ajuste o plano de cada um aqui mesmo.", |_| {});
            ui.add_space(S4);
            let Some(lib) = cx.store.library.clone() else {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    empty_sync(ui, cx, "Biblioteca vazia", "Os custos de nível e habilidade vêm das fontes. Sincronize para montar o plano.");
                });
                return;
            };
            if let Some(id) = undo_take::<u32>(ui.ctx(), "farm_remove") {
                if let Some(p) = cx.farm.get_mut(&id) {
                    p.tracked = true;
                }
            }
            let potions = cx.store.exp_items(ExpKind::Resonator);
            let tracked: Vec<(u32, FarmPlan)> = cx.farm.iter().filter(|(_, p)| p.tracked).map(|(i, p)| (*i, p.clone())).collect();
            let mut rows: Vec<Row> = vec![];
            for (id, mut plan) in tracked {
                if let (Some(r), Some(d)) = (lib.resonator(id), cx.store.detail(id)) {
                    plan.normalize(&d);
                    let parts = plan.parts(&d, &potions);
                    let summary = plan.summary(&d);
                    let exp = plan.exp_needed(&d).unwrap_or(0);
                    let tint = element_color(&element_key(&lib, r));
                    rows.push(Row::new(id, loc(&r.name).to_owned(), r.icon.clone(), None, tint, Subject::Res(d), parts, summary, exp));
                } else if let (Some(w), Some(d)) = (lib.weapon(id), cx.store.weapon_detail(id)) {
                    plan.normalize_weapon(&d);
                    let parts = plan.weapon_parts(&d);
                    let summary = plan.weapon_summary(&d);
                    let tint = theme::rarity_gradient(w.rarity).0;
                    rows.push(Row::new(id, loc(&w.name).to_owned(), w.icon.clone(), Some(w.rarity), tint, Subject::Weapon(d), parts, summary, 0));
                }
            }
            // Resonators primeiro, depois as armas (cada grupo na ordem em que foi marcado no mapa).
            rows.sort_by_key(|r| matches!(r.subject, Subject::Weapon(_)));
            let n_weap = rows.iter().filter(|r| matches!(r.subject, Subject::Weapon(_))).count();
            let n_res = rows.len() - n_weap;
            if rows.is_empty() {
                empty_plan(ui, cx, &lib);
                return;
            }
            // Materiais marcados como prontos (o que já tem no jogo). Guardado entre sessões.
            // No conta.db (veja `user.rs`).
            crate::user::init(ui.ctx(), &cx.store.data_dir);
            let mut done: std::collections::BTreeSet<u32> = crate::user::get_or_migrate(ui.ctx(), "farm_done", egui::Id::unique("farm_done")).unwrap_or_default();
            let done_before = done.clone();
            // Quanto já tem de cada material, quando não é tudo (ex.: 10 de 46).
            let mut have: Have = crate::user::get(ui.ctx(), "farm_have").unwrap_or_default();
            let have_before = have.clone();
            if let Some(b) = undo_take::<(std::collections::BTreeSet<u32>, Have)>(ui.ctx(), "farm_clear") {
                (done, have) = b;
            }
            let mut all = sum_costs(rows.iter().flat_map(|row| row.total.iter()));
            sort_items(&mut all);
            let gold = all.iter().find(|i| i.id == GOLD).map_or(0, |g| g.count as u64);
            let mats: Vec<&ItemCost> = all.iter().filter(|i| i.id != GOLD).collect();
            // De que parte do plano vem cada material (soma de todos os Resonators e armas).
            let mut uses: BTreeMap<u32, BTreeMap<Use, u64>> = BTreeMap::new();
            for row in &rows {
                for (u, c) in &row.parts {
                    *uses.entry(c.id).or_default().entry(*u).or_default() += c.count as u64;
                }
            }
            let group_of = |id: u32| uses.get(&id).map_or(Group::Exp, Group::of);
            let exp: u64 = rows.iter().map(|row| row.exp).sum();
            let potions_n: u64 = mats.iter().filter(|i| group_of(i.id) == Group::Exp).map(|i| i.count as u64).sum();
            let ready = mats.iter().filter(|i| is_ready(&done, &have, i)).count();
            summary_strip(ui, cx.store, gold, exp, potions_n, (ready, mats.len()), (n_res, n_weap));
            ui.add_space(S4);
            // "Só o que falta" some com os prontos da lista.
            let missing_id = egui::Id::unique("farm_only_missing");
            let mut only_missing: bool = ui.ctx().data(|d| d.get_temp(missing_id)).unwrap_or(false);
            let w = ui.available_width();
            let mut remove: Option<u32> = None;
            // Um card aberto por vez: editar aqui mesmo, sem ir até a página do Resonator.
            let open_id = egui::Id::unique("farm_plan_open");
            let editing_any = ui.ctx().data(|d| d.get_temp::<Option<u32>>(open_id)).flatten().is_some();
            // Duas colunas só quando a da esquerda tem o que mostrar (vários planos ou um aberto
            // para editar). Com poucos planos, os cards ficam lado a lado em cima e os materiais
            // usam a largura toda: sem coluna quase vazia ao lado de outra cheia.
            let two_cols = w >= 980.0 && (rows.len() >= 4 || editing_any);
            let lw = if two_cols { (w * 0.36).floor() } else { w };
            // Largura de cada card quando ficam lado a lado (sem as duas colunas).
            let card_w = if two_cols { lw } else { fill_width(w, 420.0, S3) };
            let now = ui.input(|i| i.time);
            let left = |ui: &mut egui::Ui, cx: &mut Ctx, remove: &mut Option<u32>, done: &std::collections::BTreeSet<u32>, have: &Have| {
                let mut open: Option<u32> = ui.ctx().data(|d| d.get_temp(open_id)).flatten();
                ui.label(theme::label(format!("No plano · {}", rows.len())));
                ui.add_space(S2);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(S3, S2);
                    for r in &rows {
                        // O card aberto para editar ocupa a linha inteira (a mesa precisa de espaço).
                        let cw = if open == Some(r.id) && !two_cols { w } else { card_w };
                        ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(cw);
                            let tint = r.tint;
                            let editing = open == Some(r.id);
                            let frame = if editing { theme::panel_frame().stroke(Stroke::new(1.0, with_alpha(tint, 0.6))) } else { theme::panel_frame() };
                            frame.show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                                    match r.weapon_rarity {
                                        // Arma: quadro na cor da raridade, como na grade de armas.
                                        Some(rarity) => {
                                            let (t, b) = theme::rarity_gradient(rarity);
                                            ui.painter().rect_filled(ar, R_CONTROL, SHELL);
                                            theme::gradient_rounded(ui.painter(), ar, R_CONTROL, with_alpha(t, 0.25), with_alpha(b, 0.5), false);
                                            if let Some(i) = &r.icon {
                                                super::paint_icon(ui, &cx.store.asset_uri(i), ar.shrink(3.0), Color32::WHITE);
                                            }
                                            ui.painter().rect_stroke(ar, R_CONTROL, Stroke::new(1.0, with_alpha(t, 0.7)), egui::StrokeKind::Inside);
                                        }
                                        None => {
                                            ui.painter().circle_filled(ar.center(), 20.0, CONTROL);
                                            if let Some(i) = &r.icon {
                                                paint_round_image(ui.ctx(), ui.painter(), &cx.store.asset_uri(i), ar, Color32::WHITE);
                                            }
                                            ui.painter().circle_stroke(ar.center(), 20.0, Stroke::new(1.0, tint));
                                        }
                                    }
                                    // Nome e resumo cortam com reticências antes dos botões (tela
                                    // estreita), com o texto inteiro no hover.
                                    let text_w = (ui.available_width() - 3.0 * 28.0 - 4.0 * S2).max(60.0);
                                    ui.allocate_ui_with_layout(vec2(text_w, 40.0), Layout::top_down(Align::Min), |ui| {
                                        ui.set_width(text_w);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add(egui::Label::new(theme::title(&r.name, FS_CONTROL + 1.0)).truncate());
                                        ui.add(egui::Label::new(RichText::new(&r.summary).color(MUTED).size(FS_LABEL)).truncate());
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if icon_btn(ui, theme::icon::X, "Tirar do plano (os ajustes ficam guardados)", None, true).clicked() {
                                            *remove = Some(r.id);
                                            undo_offer(ui.ctx(), "farm_remove", format!("{} saiu do plano", r.name), r.id);
                                        }
                                        let (go, tip) = match r.subject {
                                            Subject::Res(_) => (View::Resonator(r.id), "Ir para a página do Resonator"),
                                            Subject::Weapon(_) => (View::Weapon(r.id), "Ir para a página da arma"),
                                        };
                                        if icon_btn(ui, theme::icon::ARROW_UP_RIGHT, tip, None, true).clicked() {
                                            cx.actions.push(Action::Go(go));
                                        }
                                        let (glyph, tip) = if editing { (theme::icon::CHEVRON_UP, "Fechar os ajustes") } else { (theme::icon::SLIDERS, "Ajustar níveis e habilidades") };
                                        if icon_btn(ui, glyph, tip, None, true).clicked() {
                                            open = if editing { None } else { Some(r.id) };
                                        }
                                    });
                                });
                                if !editing {
                                    ui.add_space(S2);
                                    mats_strip(ui, cx.store, &r.total, done, have, tint);
                                    let mine: Vec<&ItemCost> = r.total.iter().filter(|i| i.id != GOLD).collect();
                                    let ok = mine.iter().filter(|i| is_ready(done, have, i)).count();
                                    let line = if mine.is_empty() {
                                        "Nada a farmar neste intervalo".to_owned()
                                    } else if ok == mine.len() {
                                        "Todos os materiais prontos".to_owned()
                                    } else {
                                        format!("{ok} de {} {}", plural(mine.len(), "material", "materiais"), if ok == 1 { "pronto" } else { "prontos" })
                                    };
                                    ui.add_space(S1);
                                    ui.label(RichText::new(line).size(FS_LABEL).color(if ok > 0 && ok == mine.len() { CALM } else { FAINT }));
                                }
                                if editing {
                                    ui.add_space(S3);
                                    let line = ui.available_rect_before_wrap();
                                    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, LINE));
                                    ui.add_space(S3);
                                    match &r.subject {
                                        Subject::Res(d) => {
                                            let key = egui::Id::unique(("farm_plan_mesa", r.id));
                                            let mut st: MesaUi = ui.ctx().data(|m| m.get_temp(key)).unwrap_or_default();
                                            st.in_plan = true;
                                            mesa(ui, cx, &lib, r.id, d, &mut st, tint, now);
                                            ui.ctx().data_mut(|m| m.insert_temp(key, st));
                                        }
                                        Subject::Weapon(d) => weapon_mesa(ui, cx, r.id, d, true, tint),
                                    }
                                }
                            });
                        });
                    }
                });
                ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
            };
            let mut right = |ui: &mut egui::Ui, store: &crate::app::Store, done: &mut std::collections::BTreeSet<u32>, have: &mut Have| {
                ui.label(theme::label(format!("Materiais · {}", mats.len())));
                ui.add_space(S2);

                let mut clear = false;
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(S3, S2);
                        if super::chip(ui, store, only_missing, None, None, "Só o que falta", Some(mats.len() - ready)).clicked() {
                            only_missing = !only_missing;
                        }
                        ui.label(RichText::new("Clique num material para dizer quanto já tem.").size(FS_LABEL).color(FAINT));
                        if (ready > 0 || !have.is_empty()) && link(ui, "Desmarcar todos") {
                            clear = true;
                        }
                    });
                    if only_missing && ready == mats.len() {
                        ui.add_space(S3);
                        ui.label(RichText::new("Todos os materiais do plano estão prontos.").color(CALM));
                    }
                    for g in [Group::Ascension, Group::Both, Group::Skills, Group::Exp] {
                        let mut items: Vec<&ItemCost> = mats.iter().copied().filter(|i| group_of(i.id) == g).collect();
                        let (total, ok) = (items.len(), items.iter().filter(|i| is_ready(done, have, i)).count());
                        // O que falta primeiro; os prontos descem para o fim do grupo.
                        items.sort_by_key(|i| is_ready(done, have, i));
                        if only_missing {
                            items.truncate(total - ok);
                        }
                        if items.is_empty() {
                            continue;
                        }
                        ui.add_space(S3);
                        group_head(ui, g.title(), total, ok);
                        ui.add_space(S2);
                        let cw = fill_width(ui.available_width(), 250.0, S2);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(S2, S1);
                            for it in items {
                                let got = got_of(done, have, it);
                                let is_done = got >= it.count;
                                let resp = total_tile(ui, store, it, cw, got);
                                let name = item_name(store, it.id);
                                let resp = resp.on_hover_ui(|ui| {
                                    super::tip_title(ui, &name, Some(if is_done { "Material · pronto" } else { "Material" }));
                                    if let Some(u) = uses.get(&it.id) {
                                        super::tip_section(ui, "Para quê");
                                        for (k, n) in u {
                                            tip_line(ui, k.label(), *n);
                                        }
                                    }
                                    if rows.len() > 1 {
                                        super::tip_section(ui, "De cada um no plano");
                                        for row in &rows {
                                            if let Some(x) = row.total.iter().find(|x| x.id == it.id) {
                                                tip_line(ui, &row.name, x.count as u64);
                                            }
                                        }
                                    }
                                    ui.add_space(S1);
                                    ui.label(RichText::new("Clique para dizer quanto já tem.").size(FS_LABEL).color(FAINT));
                                });
                                have_popup(&resp, it, done, have);
                            }
                        });
                    }
                    ui.add_space(S3);
                    if n_res > 0 {
                        ui.label(RichText::new(exp_note(exp > 0 || !potions.is_empty(), !potions.is_empty())).color(FAINT).size(FS_LABEL));
                    }
                    if n_weap > 0 {
                        ui.label(RichText::new(WEAPON_NOTE).color(FAINT).size(FS_LABEL));
                    }
                });
                if clear {
                    undo_offer(ui.ctx(), "farm_clear", "Quantidades que você já tem zeradas", (std::mem::take(done), std::mem::take(have)));
                }
            };
            if lw < w {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = S4;
                    ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(lw);
                        left(ui, cx, &mut remove, &done, &have);
                    });
                    let rw = ui.available_width();
                    ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(rw);
                        right(ui, cx.store, &mut done, &mut have);
                    });
                });
            } else {
                left(ui, cx, &mut remove, &done, &have);
                ui.add_space(S4);
                right(ui, cx.store, &mut done, &mut have);
            }
            ui.ctx().data_mut(|d| d.insert_temp(missing_id, only_missing));
            if done != done_before {
                crate::user::set(ui.ctx(), "farm_done", &done);
            }
            if have != have_before {
                crate::user::set(ui.ctx(), "farm_have", &have);
            }
            if let Some(id) = remove {
                if let Some(p) = cx.farm.get_mut(&id) {
                    p.tracked = false;
                }
            }
        });
    });
}

fn item_icon(store: &crate::app::Store, it: &ItemCost) -> Option<String> {
    it.icon.clone().or_else(|| store.item(it.id).and_then(|i| i.icon.clone())).map(|i| store.asset_uri(&i))
}

/// Ícone de material no degradê da raridade (igual ao `item_tile`, mas só pintura: quem chama
/// cuida do clique). `done` apaga o tile e põe um visto.
fn paint_mat(ui: &egui::Ui, store: &crate::app::Store, it: &ItemCost, r: Rect, done: bool, hov: f32) {
    let (t, b) = theme::rarity_gradient(it.rarity);
    let p = ui.painter_at(r.expand(4.0));
    let rad = if r.width() < 32.0 { 4 } else { R_CONTROL };
    p.rect_filled(r, rad, SHELL);
    theme::gradient_rounded(&p, r, rad, with_alpha(t, 0.30 + 0.15 * hov), with_alpha(b, 0.55 + 0.15 * hov), false);
    if let Some(uri) = item_icon(store, it) {
        paint_rounded_image(ui, &uri, r.shrink(1.0), rad.saturating_sub(1));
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

/// Quanto já tem de cada material (id → quantidade), quando não é tudo. "Tudo" fica em `farm_done`.
pub type Have = BTreeMap<u32, u32>;

/// O que a pessoa já marcou que tem: os materiais prontos e as quantidades parciais.
#[cfg(not(target_arch = "wasm32"))]
pub fn stock(ctx: &egui::Context) -> (std::collections::BTreeSet<u32>, Have) {
    (crate::user::get(ctx, "farm_done").unwrap_or_default(), crate::user::get(ctx, "farm_have").unwrap_or_default())
}

/// Quanto já tem deste material, até o que o plano pede.
pub fn got_of(done: &std::collections::BTreeSet<u32>, have: &Have, it: &ItemCost) -> u32 {
    if done.contains(&it.id) {
        it.count
    } else {
        have.get(&it.id).copied().unwrap_or(0).min(it.count)
    }
}

fn is_ready(done: &std::collections::BTreeSet<u32>, have: &Have, it: &ItemCost) -> bool {
    got_of(done, have, it) >= it.count
}

/// Popover do material (abre no clique): quanto já tem, com "Tenho tudo" e "Zerar".
fn have_popup(resp: &egui::Response, it: &ItemCost, done: &mut std::collections::BTreeSet<u32>, have: &mut Have) {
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

/// Uma célula do total: ícone, nome, quanto falta e quanto já tem. O clique abre [`have_popup`].
fn total_tile(ui: &mut egui::Ui, store: &crate::app::Store, it: &ItemCost, w: f32, got: u32) -> egui::Response {
    let done = got >= it.count;
    let (cell, resp) = ui.allocate_exact_size(vec2(w, 58.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if hov > 0.0 {
        ui.painter().rect_filled(cell, R_CONTROL, with_alpha(STAR, 0.035 * hov));
    }
    let ir = Rect::from_min_size(pos2(cell.left() + 5.0, cell.center().y - 24.0), Vec2::splat(48.0));
    paint_mat(ui, store, it, ir, done, hov);
    let p = ui.painter_at(cell);
    let tx = ir.right() + S3;
    let name = item_name(store, it.id);
    let nr = text_elided(&p, pos2(tx, cell.center().y - 17.0), &name, FontId::proportional(FS_LABEL + 1.0), if done { FAINT } else { TEXT }, cell.right() - tx - 6.0);
    let line_y = cell.center().y + 10.0;
    if done {
        p.hline(nr.x_range(), nr.center().y + 1.0, Stroke::new(1.0, with_alpha(FAINT, 0.8)));
        p.text(pos2(tx, line_y), Align2::LEFT_CENTER, format!("× {} · pronto", fmt_thousands(it.count as u64)), FontId::monospace(FS_LABEL), FAINT);
    } else {
        // O número grande é o que ainda falta; ao lado, de quanto e quanto já tem.
        let left = it.count - got;
        let r = p.text(pos2(tx, line_y), Align2::LEFT_CENTER, format!("× {}", fmt_thousands(left as u64)), FontId::monospace(FS_LABEL + 1.0), rarity_color(it.rarity.max(1)));
        if got > 0 {
            let room = cell.right() - r.right() - S2 - 6.0;
            text_elided(&p, pos2(r.right() + S2, line_y - 6.0), &format!("de {} · tenho {}", fmt_thousands(it.count as u64), fmt_thousands(got as u64)), FontId::proportional(FS_LABEL), FAINT, room);
            // Barra fina do progresso, sob o texto.
            let bar = Rect::from_min_max(pos2(tx, cell.bottom() - 7.0), pos2(cell.right() - 10.0, cell.bottom() - 5.0));
            p.rect_filled(bar, 1.0, CONTROL);
            let fill = Rect::from_min_size(bar.min, vec2(bar.width() * got as f32 / it.count as f32, bar.height()));
            p.rect_filled(fill, 1.0, with_alpha(rarity_color(it.rarity.max(1)), 0.8));
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Cabeçalho de grupo: nome, quantos e um fio que some até a direita (sem corte seco).
fn group_head(ui: &mut egui::Ui, title: &str, n: usize, ready: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let p = ui.painter_at(r);
    let g = p.layout_no_wrap(title.to_owned(), FontId::proportional(FS_LABEL), MUTED);
    let gw = g.size().x;
    p.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, MUTED);
    let cnt = if ready > 0 { format!("{ready}/{n}") } else { n.to_string() };
    let cr = p.text(pos2(r.left() + gw + S2, r.center().y), Align2::LEFT_CENTER, cnt, FontId::monospace(FS_LABEL - 1.0), FAINT);
    let line = Rect::from_min_max(pos2(cr.right() + S2, r.center().y), pos2(r.right(), r.center().y + 1.0));
    if line.width() > 4.0 {
        theme::gradient(&p, line, LINE, with_alpha(LINE, 0.0), true);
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

/// Faixa com os números do plano: prontos (com barra), crédito, EXP e quantos estão no plano.
fn summary_strip(ui: &mut egui::Ui, store: &crate::app::Store, gold: u64, exp: u64, potions_n: u64, (ready, total): (usize, usize), (n_res, n_weap): (usize, usize)) {
    let n: usize = 4;
    // Em coluna estreita, dois por linha: quatro lado a lado cortavam os próprios números.
    let cols = if ui.available_width() < 560.0 { 2 } else { n };
    let bh = 82.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bh * n.div_ceil(cols) as f32), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, R_PANEL, PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let bw = rect.width() / cols as f32;
    let gold_name = item_name(store, GOLD);
    let frac = if total == 0 { 0.0 } else { ready as f32 / total as f32 };
    for i in 0..n {
        let cell = Rect::from_min_size(pos2(rect.left() + (i % cols) as f32 * bw, rect.top() + (i / cols) as f32 * bh), vec2(bw, bh));
        let b = cell.shrink2(vec2(S4, S3));
        if i % cols > 0 {
            // Divisória que some nas pontas.
            let x = cell.left();
            let top = Rect::from_min_max(pos2(x, cell.top() + S3), pos2(x + 1.0, cell.center().y));
            let bot = Rect::from_min_max(pos2(x, cell.center().y), pos2(x + 1.0, cell.bottom() - S3));
            theme::gradient(&p, top, with_alpha(LINE, 0.0), LINE, false);
            theme::gradient(&p, bot, LINE, with_alpha(LINE, 0.0), false);
        }
        let kick = |t: &str, x: f32| {
            text_elided(&p, pos2(x, b.top()), t, FontId::proportional(FS_LABEL), MUTED, b.right() - x);
        };
        let val_y = b.top() + 18.0;
        let sub_y = b.bottom() - 13.0;
        let val = |t: String, c: Color32| {
            text_elided(&p, pos2(b.left(), val_y), &t, FontId::monospace(FS_READOUT), c, b.width());
        };
        let sub = |t: &str| {
            text_elided(&p, pos2(b.left(), sub_y), t, FontId::proportional(FS_LABEL), MUTED, b.width());
        };
        match i {
            0 => {
                kick("Prontos", b.left());
                val(format!("{ready} de {total}"), if total > 0 && ready == total { SIGNAL } else { STAR });
                let bar = Rect::from_min_size(pos2(b.left(), sub_y + 4.0), vec2(b.width(), 4.0));
                p.rect_filled(bar, 2.0, CONTROL);
                if frac > 0.0 {
                    let fill = Rect::from_min_size(bar.min, vec2((bar.width() * frac).max(4.0), bar.height()));
                    p.rect_filled(fill, 2.0, if ready == total { SIGNAL } else { STAR });
                }
            }
            1 => {
                let mut x = b.left();
                if let Some(uri) = store.item(GOLD).and_then(|i| i.icon.clone()).map(|i| store.asset_uri(&i)) {
                    super::paint_icon(ui, &uri, Rect::from_min_size(pos2(x, b.top() - 2.0), Vec2::splat(14.0)), Color32::WHITE);
                    x += 18.0;
                }
                kick(&gold_name, x);
                val(if gold > 0 { fmt_thousands(gold) } else { "—".into() }, SIGNAL);
                sub("ascensão e habilidades");
            }
            2 => {
                kick("EXP de nível", b.left());
                val(if exp > 0 { fmt_thousands(exp) } else { "—".into() }, STAR);
                sub(&if potions_n > 0 { format!("em {}", plural(potions_n, "poção", "poções")) } else if exp > 0 { "sem poções na fonte".into() } else { "nada no intervalo".into() });
            }
            _ => {
                kick("No plano", b.left());
                val((n_res + n_weap).to_string(), STAR);
                sub(&match (n_res, n_weap) {
                    (r, 0) => plural(r, "Resonator", "Resonators"),
                    (0, w) => plural(w, "arma", "armas"),
                    (r, w) => format!("{} · {}", plural(r, "Resonator", "Resonators"), plural(w, "arma", "armas")),
                });
            }
        }
    }
}

/// Os materiais de um Resonator numa fileira de ícones pequenos (a contagem de prontos vem na
/// linha de baixo do card).
fn mats_strip(ui: &mut egui::Ui, store: &crate::app::Store, total: &[ItemCost], done: &std::collections::BTreeSet<u32>, have: &Have, tint: Color32) {
    let mats: Vec<&ItemCost> = total.iter().filter(|i| i.id != GOLD).collect();
    if mats.is_empty() {
        return;
    }
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter_at(row);
    let (sz, gap) = (24.0, 4.0);
    let fit = (((row.width() + gap) / (sz + gap)).floor() as usize).max(1);
    let shown = if mats.len() > fit { fit.saturating_sub(1) } else { mats.len() };
    let mut x = row.left();
    for it in mats.iter().take(shown) {
        paint_mat(ui, store, it, Rect::from_min_size(pos2(x, row.center().y - sz / 2.0), Vec2::splat(sz)), is_ready(done, have, it), 0.0);
        x += sz + gap;
    }
    if shown < mats.len() {
        let r = Rect::from_min_size(pos2(x, row.center().y - sz / 2.0), Vec2::splat(sz));
        p.rect(r, 4.0, with_alpha(tint, 0.14), Stroke::new(1.0, with_alpha(tint, 0.35)), egui::StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, format!("+{}", mats.len() - shown), FontId::monospace(FS_LABEL - 1.0), TEXT);
    }
}

// ---------------------------------------------------------------------------
// Plano vazio: como funciona, prévia do total e atalhos para começar
// ---------------------------------------------------------------------------

/// Plano vazio. Em vez de um aviso solto: os três passos, uma prévia apagada de como o total
/// fica e Resonators para somar com um clique (o card já abre em Editar).
fn empty_plan(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library) {
    let w = ui.available_width();
    if w >= 900.0 {
        let lw = ((w - S4) * 0.46).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S4;
            let lh = ui
                .allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(lw);
                    how_it_works(ui, cx);
                })
                .response
                .rect
                .height();
            let rw = ui.available_width();
            plan_preview(ui, vec2(rw, lh));
        });
    } else {
        how_it_works(ui, cx);
        ui.add_space(S4);
        plan_preview(ui, vec2(w, 240.0));
    }
    ui.add_space(S4);
    starters_card(ui, cx, lib);
}

fn how_it_works(ui: &mut egui::Ui, cx: &mut Ctx) {
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::title("Nenhum Resonator no plano", FS_PANEL_TITLE));
        ui.add_space(S1);
        ui.label(RichText::new("Três passos e a lista de materiais se monta sozinha.").color(MUTED));
        ui.add_space(S4);
        let steps = [
            ("Escolha um Resonator", "Na página dele, desça até a Mesa de farm."),
            ("Marque “+ Plano de farm”", "Ajuste o nível, as habilidades e os nós que faltam. Dá para mudar depois, aqui mesmo."),
            ("Veja a soma aqui", "Os materiais de todos os marcados viram uma lista só, com o crédito e o EXP em poções."),
        ];
        for (i, (t, b)) in steps.iter().enumerate() {
            step_row(ui, i + 1, t, b, i + 1 < steps.len());
        }
        ui.add_space(S1);
        if pill(ui, "Ver Resonators", Btn::Primary, true).clicked() {
            cx.actions.push(Action::Go(View::Catalog));
        }
    });
}

/// Um passo: número num círculo e um fio até o próximo, para ler como sequência.
fn step_row(ui: &mut egui::Ui, n: usize, title: &str, body: &str, more: bool) {
    const D: f32 = 26.0;
    let row = ui.horizontal_top(|ui| {
        let (c, _) = ui.allocate_exact_size(Vec2::splat(D), Sense::hover());
        let p = ui.painter();
        p.circle_filled(c.center(), D / 2.0, CONTROL);
        p.circle_stroke(c.center(), D / 2.0, Stroke::new(1.0, LINE_STRONG));
        p.text(c.center(), Align2::CENTER_CENTER, n.to_string(), FontId::monospace(FS_CONTROL), STAR);
        ui.add_space(S2);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(4.0);
            ui.label(RichText::new(title).family(theme::strong()).size(FS_BODY).color(TEXT));
            ui.label(RichText::new(body).size(FS_LABEL + 1.0).color(MUTED));
        });
        c
    });
    let gap = S3;
    if more {
        let c = row.inner;
        let next_top = row.response.rect.bottom() + ui.spacing().item_spacing.y + gap;
        ui.painter().vline(c.center().x, (c.bottom() + 4.0)..=(next_top - 4.0), Stroke::new(1.0, LINE));
    }
    ui.add_space(gap);
}

/// Como o total fica, sem dado nenhum: células apagadas que somem num degradê, com o texto
/// sobre a parte apagada.
fn plan_preview(ui: &mut egui::Ui, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, R_PANEL, PANEL);
    let inner = rect.shrink(S4);
    p.text(inner.left_top(), Align2::LEFT_TOP, "Prévia do total", FontId::proportional(FS_LABEL), MUTED);

    // Mesmas medidas das células do total de verdade.
    let (cw, ch, gx, gy) = (200.0, 52.0, S3, S2);
    let cols = (((inner.width() + gx) / (cw + gx)).floor() as usize).max(1);
    let cw = (inner.width() - gx * (cols as f32 - 1.0)) / cols as f32;
    let top = inner.top() + 26.0;
    let rows = (((inner.bottom() - top + gy) / (ch + gy)).ceil() as usize).max(1);
    for row in 0..rows {
        let a = (1.0 - row as f32 * 0.22).max(0.15);
        for col in 0..cols {
            let cell = Rect::from_min_size(pos2(inner.left() + col as f32 * (cw + gx), top + row as f32 * (ch + gy)), vec2(cw, ch));
            let sq = Rect::from_min_size(pos2(cell.left(), cell.center().y - 24.0), Vec2::splat(48.0));
            p.rect_filled(sq, R_CONTROL, with_alpha(CONTROL, a));
            p.rect_stroke(sq, R_CONTROL, Stroke::new(1.0, with_alpha(LINE, a)), egui::StrokeKind::Inside);
            // Nome e quantidade: barras de larguras diferentes para não parecer carimbo.
            let k = ((row * 7 + col * 3) % 5) as f32;
            let tx = sq.right() + S3;
            let room = (cell.right() - tx).max(20.0);
            let nb = Rect::from_min_size(pos2(tx, cell.center().y - 12.0), vec2(room * (0.55 + k * 0.08).min(0.9), 8.0));
            let qb = Rect::from_min_size(pos2(tx, cell.center().y + 6.0), vec2(room * 0.28, 8.0));
            p.rect_filled(nb, 4.0, with_alpha(LINE, a));
            p.rect_filled(qb, 4.0, with_alpha(LINE, a * 0.7));
        }
    }
    // Degradê até o fundo do card (sem corte seco), e o texto por cima dele.
    let fade = Rect::from_min_max(pos2(rect.left() + 1.0, rect.top() + rect.height() * 0.30), pos2(rect.right() - 1.0, rect.bottom() - R_PANEL as f32));
    theme::gradient(&p, fade, with_alpha(PANEL, 0.0), PANEL, false);
    p.rect_filled(Rect::from_min_max(pos2(rect.left() + 1.0, fade.bottom()), pos2(rect.right() - 1.0, rect.bottom() - 1.0)), egui::CornerRadius { nw: 0, ne: 0, sw: R_PANEL, se: R_PANEL }, PANEL);

    let wrap = (inner.width() - S5 * 2.0).min(420.0);
    let t = p.layout("O total aparece aqui".to_owned(), FontId::new(FS_PANEL_TITLE, theme::strong()), STAR, wrap);
    // Parágrafo centrado linha a linha: com `halign` central o galley se ancora no meio.
    let mut job = egui::text::LayoutJob::simple(
        "Ascensão, habilidades, nós e EXP em poções, somados de todos os marcados. Passe o mouse num material para ver de qual Resonator ele vem.".to_owned(),
        FontId::proportional(FS_LABEL + 1.0),
        MUTED,
        wrap,
    );
    job.halign = Align::Center;
    let b = p.layout_job(job);
    let h = t.size().y + S1 + b.size().y;
    let y = (rect.bottom() - S5 - h).max(rect.top() + rect.height() * 0.45);
    let cx = rect.center().x;
    p.galley(pos2(cx - t.size().x / 2.0, y), t.clone(), STAR);
    p.galley(pos2(cx, y + t.size().y + S1), b, MUTED);
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
}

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
        if out.iter().any(|(i, _)| *i == id) || lib.resonator(id).is_none() || !cx.store.detail(id).is_some_and(|d| has_costs(&d)) {
            continue;
        }
        out.push((id, cx.farm.contains_key(&id)));
    }
    out
}

fn starters_card(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library) {
    let mut add: Option<u32> = None;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Uma linha cheia no desktop (até 12); no celular, duas ou três linhas cheias.
        let w = ui.available_width();
        let cols = super::fill_cols(w, 92.0, S2);
        let list = starters(cx, lib, if cols >= 8.0 { cols.min(12.0) as usize } else { cols as usize * 2 });
        if list.is_empty() {
            return;
        }
        let cw = ((w - S2 * (cols.min(12.0) - 1.0)) / cols.min(12.0)).floor() - 0.5;
        ui.label(theme::label("Comece por um destes"));
        ui.add_space(S1);
        ui.label(RichText::new("Um clique soma ao plano e já abre para ajustar o nível, as habilidades e os nós.").color(MUTED).size(FS_LABEL));
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            for (id, saved) in &list {
                let Some(r) = lib.resonator(*id) else { continue };
                let tint = element_color(&element_key(lib, r));
                let (cell, resp) = ui.allocate_exact_size(vec2(cw, 108.0), Sense::click());
                let hov = resp.hovered();
                let p = ui.painter();
                if hov {
                    p.rect_filled(cell, R_CONTROL, with_alpha(tint, 0.10));
                }
                let c = pos2(cell.center().x, cell.top() + 38.0);
                p.circle_filled(c, 28.0, CONTROL);
                if let Some(i) = &r.icon {
                    paint_round_image(ui.ctx(), p, &cx.store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(56.0)), Color32::WHITE);
                }
                p.circle_stroke(c, 28.0, Stroke::new(if hov { 1.5 } else { 1.0 }, if hov { tint } else { with_alpha(tint, 0.5) }));
                // Selo "+": diz o que o clique faz.
                let bc = c + vec2(20.0, 20.0);
                p.circle_filled(bc, 9.0, if hov { tint } else { LINE_STRONG });
                p.circle_stroke(bc, 9.0, Stroke::new(2.0, PANEL));
                p.text(bc, Align2::CENTER_CENTER, "+", FontId::proportional(FS_CONTROL), STAR);
                centered_elided(p, pos2(cell.center().x, cell.top() + 74.0), loc(&r.name), FontId::proportional(FS_LABEL + 1.0), if hov { STAR } else { TEXT }, cell.width() - 6.0);
                let (sub, col) = if *saved { ("ajustes guardados".to_owned(), MUTED) } else { (format!("{}★", r.rarity), rarity_color(r.rarity.max(1))) };
                centered_elided(p, pos2(cell.center().x, cell.top() + 92.0), &sub, FontId::proportional(FS_LABEL), col, cell.width() - 6.0);
                let body = if *saved {
                    "Volta para o plano com os ajustes que ficaram guardados."
                } else {
                    "Entra no plano do nível 1 ao máximo, com todas as habilidades e nós. Ajuste em **Editar**."
                };
                if super::rich_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), Some("Plano de farm"), loc(&r.name), body, None).clicked() {
                    add = Some(*id);
                }
            }
        });
    });
    if let Some(id) = add {
        cx.farm.entry(id).or_default().tracked = true;
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("farm_plan_open"), Some(id)));
    }
}

/// Uma linha centrada em `top`, com "…" quando não cabe.
fn centered_elided(p: &egui::Painter, top: egui::Pos2, text: &str, font: FontId, color: Color32, max_w: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = p.layout_job(job);
    p.galley(pos2(top.x - g.size().x / 2.0, top.y), g, color);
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
