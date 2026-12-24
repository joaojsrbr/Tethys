//! O anel de nível: a órbita de fora do sistema é uma régua do nível 1 ao máximo, que se arrasta.
//!
//! A alça leva o número. Conforme ela anda, os atributos embaixo do nome são os daquele nível, e os
//! materiais em volta mostram quanto cada um pede até lá (quem não entra na subida se apaga). O botão
//! leva a meta para o plano de farm. Tudo vem da ficha: `stats`, `ascension` e `level_exp`.

use super::system::Sys;
use super::*;
use crate::views::farm::{caps, FarmPlan, GOLD};
use crate::views::resonator::stat_text;
use tethys_sync::model::ResonatorDetail;

/// Raio da régua, em unidades do sistema: por fora dos materiais.
pub(super) const TRACK: f32 = 14.5;
/// Onde a régua começa (nível 1, à esquerda) e acaba (o máximo, à direita): passa pela frente.
const FROM: f32 = PI * 0.95;
const TO: f32 = PI * 0.05;
/// Quanto a alça gruda num marco de ascensão (níveis).
const MAGNET: f32 = 1.4;

/// O que a régua precisa saber neste quadro.
pub(super) struct Dial {
    id: u32,
    at: Pos2,
    rad: Vec2,
    top: u32,
    caps: Vec<u32>,
    /// De onde a conta parte: o nível do plano de farm, ou 1.
    from: u32,
    /// O nível escolhido, e o que se vê agora (chegando, a alça vem do 1 até ele).
    pub level: u32,
    shown: f32,
    /// Alguém mexeu na régua: os materiais respondem a ela.
    pub live: bool,
    held: bool,
    /// Quanto a régua já se abriu (0–1).
    k: f32,
}

/// O nível no ponto `q`, com a régua de centro `at`, raios `rad` e máximo `top`.
fn level_at(q: Pos2, at: Pos2, rad: Vec2, top: u32) -> f32 {
    let v = (q - at) / rad;
    let a = v.y.atan2(v.x);
    // Atrás da pessoa não há régua: vale a ponta do mesmo lado.
    let a = if a < 0.0 { if v.x < 0.0 { FROM } else { TO } } else { a };
    egui::lerp(1.0..=top as f32, ((FROM - a) / (FROM - TO)).clamp(0.0, 1.0))
}

/// Gruda no marco mais perto.
fn snap(level: f32, caps: &[u32], top: u32) -> u32 {
    let near = caps.iter().copied().min_by(|a, b| (*a as f32 - level).abs().total_cmp(&(*b as f32 - level).abs()));
    near.filter(|c| (*c as f32 - level).abs() <= MAGNET).unwrap_or(level.round() as u32).clamp(1, top)
}

/// O primeiro marco que cobre o nível: é até onde o plano de farm conta.
fn cap_of(level: u32, caps: &[u32]) -> u32 {
    caps.iter().copied().find(|c| *c >= level).or(caps.last().copied()).unwrap_or(level)
}

/// Só o nível: sem habilidades, nós nem inerentes.
fn climb(d: &ResonatorDetail, from: u32, to: u32) -> FarmPlan {
    let bare = FarmPlan { from, to, skills: vec![], nodes: vec![], inherent: vec![], tracked: false };
    let n = crate::views::farm::levelable(d).len();
    FarmPlan { skills: vec![(1, 1); n], nodes: vec![false; d.stat_nodes.len()], inherent: vec![false; crate::views::farm::inherent(d).len()], ..bare }
}

/// Quanto de cada item a subida pede.
fn needs(d: &ResonatorDetail, from: u32, to: u32) -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    for (_, it) in climb(d, from, to).parts(d, &[]) {
        *out.entry(it.id).or_insert(0) += it.count;
    }
    out
}

/// A régua de `d` neste quadro: lê a alça, as setas e o plano. `None` = a ficha não traz níveis.
#[allow(clippy::too_many_arguments)]
pub(super) fn dial(ui: &egui::Ui, cx: &Ctx, d: &ResonatorDetail, s: &mut Sys, at: Pos2, rad: Vec2, k: f32) -> Option<Dial> {
    let top = d.stats.iter().filter_map(|x| x.levels.last()).map(|p| p.level).max().filter(|t| *t > 1)?;
    let caps: Vec<u32> = caps(d).into_iter().filter(|c| *c <= top).collect();
    let plan = cx.farm.get(&d.id).filter(|p| p.tracked);
    let mut level = s.goal.or(plan.map(|p| p.to).filter(|t| *t > 1)).unwrap_or(top).clamp(1, top);
    let mut dial = Dial { id: d.id, at, rad, top, from: plan.map_or(1, |p| p.from), level, shown: 1.0, live: false, held: false, k, caps };
    if k >= 1.0 {
        let step = std::mem::take(&mut s.step);
        if step != 0 {
            let next = if step > 0 { dial.caps.iter().copied().find(|c| *c > level) } else { dial.caps.iter().rev().copied().find(|c| *c < level) };
            level = next.unwrap_or(level);
            s.goal = Some(level);
        }
        let id = egui::Id::unique("sky_level_grip");
        let grip = ui.interact(Rect::from_center_size(dial.spot(level as f32), Vec2::splat(44.0)), id, Sense::click_and_drag());
        grip.widget_info(|| egui::WidgetInfo::slider(true, level as f64, "Nível"));
        if let Some(q) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
            level = snap(level_at(q, at, rad, top), &dial.caps, top);
            s.goal = Some(level);
        }
        if grip.hovered() || grip.dragged() {
            ui.ctx().set_cursor_icon(if grip.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        dial.held = grip.hovered() || grip.dragged();
        if dial.caps.contains(&level) && level != dial.level {
            s.beat = Some((level, 0.0));
        }
    }
    dial.level = level;
    dial.live = s.goal.is_some();
    dial.shown = egui::lerp(1.0..=level as f32, k);
    Some(dial)
}

impl Dial {
    /// Onde o nível fica na régua.
    fn spot(&self, level: f32) -> Pos2 {
        let x = (level - 1.0) / (self.top - 1).max(1) as f32;
        self.at + Vec2::angled(egui::lerp(FROM..=TO, x)) * self.rad
    }

    /// O nível sob o mouse, se ele está em cima da régua.
    pub fn over(&self, q: Pos2) -> Option<u32> {
        let l = level_at(q, self.at, self.rad, self.top);
        (self.k >= 1.0 && self.spot(l).distance(q) < 11.0).then(|| snap(l, &self.caps, self.top))
    }

    /// A mão está na alça: os anéis esperam.
    pub fn held(&self) -> bool {
        self.held
    }

    /// Quanto cada item pede até o nível escolhido. `None` = ninguém mexeu na régua.
    pub fn need(&self, d: &ResonatorDetail) -> Option<HashMap<u32, u32>> {
        self.live.then(|| needs(d, self.from.min(self.level), self.level))
    }

    pub fn draw(&self, ui: &egui::Ui, p: &egui::Painter, s: &mut Sys, col: Color32, a: f32, dt: f32) {
        if a <= 0.0 || self.k <= 0.0 {
            return;
        }
        let end = 1.0 + (self.top - 1) as f32 * self.k;
        let arc = |from: f32, to: f32| -> Vec<Pos2> {
            let n = ((to - from).abs() / 1.5).ceil().max(1.0) as usize;
            (0..=n).map(|j| self.spot(egui::lerp(from..=to, j as f32 / n as f32))).collect()
        };
        p.add(egui::Shape::line(arc(1.0, end), Stroke::new(2.0, with_alpha(STAR, 0.16 * a))));
        if self.shown > 1.0 {
            p.add(egui::Shape::line(arc(1.0, self.shown), Stroke::new(3.0, with_alpha(mix(col, STAR, 0.2), 0.95 * a))));
        }
        // Os marcos: onde se ascende. O número fica por fora.
        let grip = self.spot(self.shown);
        for c in self.caps.iter().filter(|c| **c > 1 && **c as f32 <= end) {
            let q = self.spot(*c as f32);
            let on = *c as f32 <= self.shown;
            p.circle_filled(q, if on { 4.0 } else { 3.2 }, with_alpha(if on { STAR } else { mix(BASE, STAR, 0.45) }, a));
            let far = smooth((grip.distance(q) - 20.0) / 14.0);
            let out = (q - self.at).normalized() * 15.0;
            p.text(q + out, Align2::CENTER_CENTER, c.to_string(), FontId::proportional(FS_LABEL - 1.0), with_alpha(if on { TEXT } else { MUTED }, a * far));
        }
        // Passar por um marco: ele responde uma vez.
        if let Some((c, t)) = &mut s.beat {
            *t += dt / 0.45;
            let e = ease_out(t.min(1.0));
            p.circle_stroke(self.spot(*c as f32), 14.0 + 22.0 * e, Stroke::new(1.6 * (1.0 - e), with_alpha(col, 0.8 * (1.0 - e) * a)));
            if *t >= 1.0 || theme::reduced(ui.ctx()) {
                s.beat = None;
            }
            ui.ctx().request_repaint();
        }
        let hov = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_level_hot"), self.held, crate::motion::QUICK);
        let r = 15.0 + 2.0 * hov;
        p.circle_filled(grip, r, with_alpha(lens::night(), a));
        p.circle_stroke(grip, r, Stroke::new(2.0, with_alpha(mix(col, STAR, 0.3 + 0.7 * hov), a)));
        p.text(grip, Align2::CENTER_CENTER, format!("{:.0}", self.shown), FontId::new(FS_CONTROL, theme::strong()), with_alpha(STAR, a));
    }

    /// Embaixo do nome: os atributos neste nível, o que a subida custa e o botão do plano. Devolve o
    /// lugar do botão.
    pub fn sheet(&self, ui: &mut egui::Ui, cx: &mut Ctx, d: &ResonatorDetail, top: Pos2, col: Color32, a: f32) -> Option<Rect> {
        if a <= 0.0 {
            return None;
        }
        let compact = theme::compact(ui.ctx());
        let p = ui.painter().clone();
        let now = self.shown.round() as u32;
        // Os que não mudam com o nível (a chance e o dano crítico) não têm o que contar aqui.
        let grows: Vec<_> = d.stats.iter().filter(|x| x.levels.first().map(|l| l.value) != x.levels.last().map(|l| l.value)).take(4).collect();
        let cell = |x: &tethys_sync::model::Stat| x.levels.iter().rev().find(|l| l.level <= now).or(x.levels.first()).map(stat_text).unwrap_or_default();
        let (name_f, num_f) = (FontId::proportional(FS_LABEL), FontId::new(FS_BODY, theme::strong()));
        // A largura de cada um é a do valor mais largo ("635,3" passa de "1.112"): nada dança nem
        // encosta no nome enquanto a alça anda.
        let parts: Vec<_> = grows
            .iter()
            .map(|x| {
                let wide = |s: &String| s.chars().map(|c| if c.is_ascii_digit() { 2 } else { 1 }).sum::<u32>();
                let widest = x.levels.iter().map(stat_text).max_by_key(wide).unwrap_or_default();
                let w = p.layout_no_wrap(widest, num_f.clone(), STAR).size().x.max(p.layout_no_wrap(cell(x), num_f.clone(), STAR).size().x);
                (p.layout_no_wrap(x.name.clone(), name_f.clone(), MUTED), w, cell(x))
            })
            .collect();
        let gap = if compact { 14.0 } else { 22.0 };
        let total: f32 = parts.iter().map(|x| x.0.size().x + 6.0 + x.1).sum::<f32>() + gap * parts.len().saturating_sub(1) as f32;
        let mut x = top.x - total / 2.0;
        let y = top.y + 9.0;
        for (name, w, v) in parts {
            let nw = name.size().x;
            p.galley_with_override_text_color(pos2(x, y - name.size().y / 2.0), name, with_alpha(MUTED, a));
            p.text(pos2(x + nw + 6.0 + w, y), Align2::RIGHT_CENTER, v, num_f.clone(), with_alpha(STAR, a));
            x += nw + 6.0 + w + gap;
        }
        if d.ascension.is_empty() || self.k < 1.0 {
            return None;
        }

        // --- A meta ---
        let to = cap_of(self.level, &self.caps);
        let from = self.from.min(to);
        let plan = cx.farm.get(&self.id).filter(|x| x.tracked);
        let there = plan.is_some_and(|x| x.to == to);
        let (icon, label) = if there { (theme::icon::CHECK, format!("No plano até o {to}")) } else { (theme::icon::BACKPACK, format!("Planejar até o {to}")) };
        let g = p.layout_no_wrap(label.clone(), FontId::proportional(FS_CONTROL), STAR);
        let h = if compact { 36.0 } else { 28.0 };
        let b = Rect::from_center_size(pos2(top.x, y + 15.0 + h / 2.0), vec2(g.size().x + 44.0, h));
        let resp = ui.interact(b, egui::Id::unique("sky_level_plan"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        p.rect(b, h / 2.0, with_alpha(mix(lens::night(), CONTROL, 0.4 + 0.6 * hov), 0.92 * a), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, if there { STAR } else { col }, if there { 0.3 * hov } else { 0.4 + 0.6 * hov }), a)), egui::StrokeKind::Inside);
        theme::paint_icon(&p, pos2(b.left() + 18.0, b.center().y), icon, 14.0, with_alpha(if there { STAR } else { mix(TEXT, STAR, hov) }, a));
        p.galley_with_override_text_color(pos2(b.left() + 31.0, b.center().y - g.size().y / 2.0), g, with_alpha(mix(TEXT, STAR, hov), a));
        crate::motion::focus_ring(ui, &resp, b, (h / 2.0) as u8);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let tip = if there { "Abre o plano de farm, onde ficam também as habilidades e os nós.".to_owned() } else { format!("{}\n\nEntra no plano de farm. Habilidades e nós você acerta lá.", price(d, from, to)) };
        if rich_tip(resp, Some("Subida"), &format!("Do nível {from} ao {to}"), &tip, None).clicked() {
            if there {
                cx.actions.push(Action::Go(View::Farm));
            } else {
                let fresh = climb(d, 1, to);
                let e = cx.farm.entry(self.id).or_insert(fresh);
                (e.to, e.tracked) = (to, true);
                e.normalize(d);
            }
        }
        Some(b)
    }
}

/// O preço da subida numa frase: ascensões, EXP e créditos.
fn price(d: &ResonatorDetail, from: u32, to: u32) -> String {
    let steps = caps(d).into_iter().filter(|c| *c > 1 && *c >= from && *c < to).count();
    let mut out = vec![];
    if steps > 0 {
        out.push(plural(steps, "ascensão", "ascensões"));
    }
    if let Some(e) = climb(d, from, to).exp_needed(d).filter(|e| *e > 0) {
        out.push(format!("{} de EXP", fmt_thousands(e)));
    }
    if let Some(g) = needs(d, from, to).get(&GOLD).filter(|g| **g > 0) {
        out.push(format!("{} créditos", fmt_thousands(*g as u64)));
    }
    if out.is_empty() { "Nada a juntar neste trecho.".into() } else { format!("{}.", out.join(" · ")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::{Ascension, ItemCost};

    fn sheet() -> ResonatorDetail {
        let asc = |level_limit: u32, count: u32| Ascension { level_limit, gold: 0, items: vec![ItemCost { id: 7, count, rarity: 3, icon: None }, ItemCost { id: GOLD, count: count * 1000, rarity: 1, icon: None }] };
        // A fonte manda fora de ordem.
        ResonatorDetail { ascension: vec![asc(40, 4), asc(60, 12), asc(50, 8)], level_exp: vec![0, 100, 200, 300], ..Default::default() }
    }

    #[test]
    fn a_regua_vai_e_volta() {
        let (at, rad) = (pos2(700.0, 400.0), vec2(600.0, 250.0));
        let dial = Dial { id: 1, at, rad, top: 90, caps: vec![1, 20, 40], from: 1, level: 1, shown: 1.0, live: false, held: false, k: 1.0 };
        for l in 1..=90 {
            let q = dial.spot(l as f32);
            assert!((level_at(q, at, rad, 90) - l as f32).abs() < 0.01, "{l}");
            assert!(q.y > at.y, "a régua passa pela frente");
        }
        // Por trás da pessoa, vale a ponta do mesmo lado.
        assert_eq!((level_at(at + vec2(-300.0, -50.0), at, rad, 90), level_at(at + vec2(300.0, -50.0), at, rad, 90)), (1.0, 90.0));
        assert_eq!(dial.over(dial.spot(39.0)), Some(40), "perto de um marco, é o marco");
        assert_eq!(dial.over(at), None);
    }

    #[test]
    fn a_subida_pede_so_o_que_ela_atravessa() {
        let d = sheet();
        let of = |a, b| needs(&d, a, b).get(&7).copied().unwrap_or(0);
        assert_eq!((of(1, 20), of(1, 21), of(1, 40), of(1, 41), of(1, 60), of(40, 60)), (0, 4, 4, 12, 24, 20));
        assert_eq!(needs(&d, 1, 60)[&GOLD], 24_000);
        assert_eq!((cap_of(21, &caps(&d)), cap_of(40, &caps(&d)), cap_of(99, &caps(&d))), (40, 40, 60));
        assert_eq!(price(&d, 1, 20), "600 de EXP.");
    }
}
