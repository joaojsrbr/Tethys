//! Os atributos de quem está aberto, para comparar com a ficha do jogo: o valor fora de luta (dá para
//! digitar o que o jogo mostra, e a conta passa a usá-lo), a meta do guia, até onde ele chega na
//! rotação e quanto rende mais um sorteio daquele atributo.

use super::super::*;
use super::bits::{self, Field};
use super::buffs::FROM_SHEET;
use super::draft::{self, Draft};
use super::{model, CalcState, Work};
use crate::motion::SETTLE;
use egui::{pos2, vec2, Align2, Id};
use tethys_calc::effect::Kinds;
use tethys_calc::formula::{Stat, Zone};
use tethys_calc::kit::zone_of_key;
use tethys_calc::run::{Delta, Extra, Run};

/// Uma linha da ficha: a chave do atributo nos ecos diz tudo dela.
pub(super) struct Line {
    /// Chave que o jogo usa para este atributo num eco.
    pub key: String,
    /// Onde cai o que a pessoa digita.
    pub zone: Zone,
    pub element: Option<u32>,
    pub kinds: Kinds,
    /// Fora de luta, sem o que foi posto à mão.
    pub sheet: f64,
}

pub(super) fn lines(run: &Run, who: usize) -> Vec<Line> {
    let s = run.sheet(who);
    let el = run.kits[who].element;
    let bonus = |e: Option<u32>, k: Kinds| s.bonus.iter().filter(|x| x.0 == e && x.1 == k).map(|x| x.2).sum::<i64>() as f64 / 100.0;
    let plain = |key: &str, zone, sheet| Line { key: key.into(), zone, element: None, kinds: Kinds::default(), sheet };
    let mut out = vec![
        plain("10007%", Zone::AtkFlat, s.atk),
        plain("10002%", Zone::HpFlat, s.hp),
        plain("10010%", Zone::DefFlat, s.def),
        plain("8%", Zone::Crit, s.crit as f64 / 100.0),
        plain("9%", Zone::CritDmg, s.crit_dmg as f64 / 100.0),
        plain("11%", Zone::Er, s.er as f64 / 100.0),
        plain("35%", Zone::Heal, s.heal as f64 / 100.0),
    ];
    for key in [format!("{}%", el + 21), "17%".into(), "18%".into(), "14%".into(), "19%".into()] {
        if let Some((zone, element, kinds)) = zone_of_key(&key) {
            out.push(Line { sheet: bonus(element, kinds), key, zone, element, kinds });
        }
    }
    out
}

/// O maior valor que o atributo alcança nos golpes dela, e em qual.
fn in_fight(run: &Run, who: usize, l: &Line) -> Option<(f64, String)> {
    let stat = match l.zone {
        Zone::AtkFlat => Some(Stat::Atk),
        Zone::HpFlat => Some(Stat::Hp),
        Zone::DefFlat => Some(Stat::Def),
        _ => None,
    };
    let read = |s: &tethys_calc::run::Shot| -> Option<f64> {
        let f = run.factors(s);
        match l.zone {
            _ if stat.is_some() => (Some(s.stat) == stat).then_some(f.attr),
            Zone::Crit => Some(f.crit_raw * 100.0),
            Zone::CritDmg => Some(f.crit_dmg * 100.0),
            Zone::Bonus if l.element == Some(s.element) => Some((f.bonus - 1.0) * 100.0),
            _ => None,
        }
    };
    run.shots.iter().filter(|s| s.owner == who).filter_map(|s| Some((read(s)?, s))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(v, s)| (v, s.name.clone()))
}

pub(super) fn slot_of(key: &str) -> u32 {
    FROM_SHEET + key.trim_end_matches('%').parse::<u32>().unwrap_or(0)
}

/// Guarda a diferença entre o que a pessoa vê no jogo e o que a conta deu.
fn set_sheet(d: &mut Draft, owner: u32, l: &Line, want: Option<f64>) {
    let id = slot_of(&l.key);
    d.extras.retain(|x| x.id != id);
    d.tweaks.remove(&format!("extra.{id}"));
    let diff = want.map_or(0.0, |v| ((v - l.sheet) * 100.0).round() / 100.0);
    if diff.abs() > 0.004 {
        d.extras.push(Extra { id, owner, team: false, zone: l.zone, value: diff, element: l.element, kinds: l.kinds.0 });
    }
}

pub fn show(ui: &mut egui::Ui, _st: &mut CalcState, w: &mut Work) {
    let (Some(who), Some(pid)) = (w.who(), w.me().map(|p| p.id)) else { return };
    let report = w.report.clone();
    let run = &report.run;
    let targets: Vec<(String, f64)> = w.me().and_then(|p| p.guide()).map(|g| g.targets.iter().filter_map(|t| Some((t.stat.key.clone()?, draft::target_value(&t.amount)?))).collect()).unwrap_or_default();
    let touched = w.me().is_some_and(|p| p.d.extras.iter().any(|x| x.id >= FROM_SHEET));
    bits::block_head(ui, "Atributos fora de luta", "Os mesmos da ficha do jogo. Se lá o número é outro, digite o seu aqui: a conta passa a usar ele.", |ui| {
        if touched && link(ui, "Voltar ao calculado").clicked() {
            if let Some(p) = w.me_mut() {
                p.d.extras.retain(|x| x.id < FROM_SHEET);
            }
        }
    });
    ui.add_space(S3);

    let full = ui.available_width();
    let slim = full < 600.0;
    // Larguras: valor na ficha, na luta e mais um sorteio.
    let (c1, c2, c3) = if slim { (74.0, 70.0, 56.0) } else { (92.0, 92.0, 116.0) };
    let name_w = if slim { full - c1 - c2 - c3 } else { 176.0 };
    let (r, _) = ui.allocate_exact_size(vec2(full, 20.0), Sense::hover());
    let cap = |x: f32, t: &str| {
        ui.painter().text(pos2(x, r.center().y), Align2::RIGHT_CENTER, t, bits::sans(FS_LABEL - 1.0), FAINT);
    };
    cap(r.left() + name_w + c1, "Na ficha");
    cap(r.right() - c3, "Na luta");
    cap(r.right(), if slim { "+1 sorteio" } else { "Mais um sorteio" });

    let mut gains: Vec<Option<f64>> = vec![];
    let all = lines(run, who);
    for l in &all {
        let v = w.es.map_or(0.0, |es| model::middle(es, &l.key));
        gains.push(Delta::of_key(&l.key, v).filter(|_| v > 0.0 && report.total > 0.0).map(|d| run.total_with(who, &[d]) / report.total - 1.0));
    }
    let top = gains.iter().flatten().copied().fold(0.0, f64::max);
    let tint = w.tint(pid);
    for (l, gain) in all.iter().zip(&gains) {
        let goal = targets.iter().find(|t| t.0 == l.key || t.0 == l.key.trim_end_matches('%')).map(|t| t.1);
        let own = w.me().and_then(|p| p.d.extras.iter().find(|x| x.id == slot_of(&l.key))).map(|x| x.value);
        let sheet = l.sheet + own.unwrap_or(0.0);
        let fight = in_fight(run, who, l);
        // Atributo que ela não tem, não usa e o guia não pede não vira linha.
        if goal.is_none() && own.is_none() && sheet.abs() < 0.005 && gain.is_none_or(|g| g < 0.0005) {
            continue;
        }
        let id = Id::unique(("calc_stat", pid, &l.key));
        let (r, _) = ui.allocate_exact_size(vec2(full, if slim { 50.0 } else { 38.0 }), Sense::hover());
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        let cy = if slim { r.top() + 18.0 } else { r.center().y };
        let name = if l.zone.flat() { bits::zone_name(l.zone).to_owned() } else { bits::sub_name(w.lib, &l.key) };
        text_elided(ui.painter(), pos2(r.left(), cy - 8.5), &name, bits::sans(FS_CONTROL), TEXT, name_w - S2);

        let vr = Rect::from_min_max(pos2(r.left() + name_w, cy - 13.0), pos2(r.left() + name_w + c1, cy + 13.0));
        let mut v = sheet;
        let f = Field { speed: if l.zone.flat() { 2.0 } else { 0.1 }, ..Field::of(l.zone) }.edited(own.is_some());
        let resp = bits::field_at(ui, vr, true, id.with("v"), &mut v, f);
        if resp.changed() {
            let v = if l.zone.flat() { v.round() } else { (v * 10.0).round() / 10.0 };
            if let Some(p) = w.me_mut() {
                set_sheet(&mut p.d, pid, l, Some(v));
            }
        }
        if own.is_some() {
            action_tip(resp, &format!("Posto por você. A conta dá {}.", bits::worth(l.zone, l.sheet)), None);
        }

        let fv = fight.as_ref().map(|f| f.0);
        match &fight {
            Some((v, mv)) => {
                let tr = ui.painter().text(pos2(r.right() - c3, cy), Align2::RIGHT_CENTER, bits::worth(l.zone, *v), bits::bold(FS_CONTROL), if *v > sheet + 0.05 { STAR } else { MUTED });
                let what = if l.zone == Zone::Bonus { "Aqui se somam todos os bônus de dano que pegam no golpe: elemento, tipo e gerais." } else { "O ponto mais alto da rotação, com os bônus dela e do time." };
                rich_tip(ui.interact(tr.expand(4.0), id.with("fight"), Sense::hover()), None, &format!("{name} na luta"), &format!("{what}\n\nEm **{mv}**."), None);
            }
            None => {
                ui.painter().text(pos2(r.right() - c3, cy), Align2::RIGHT_CENTER, "—", bits::sans(FS_CONTROL), FAINT);
            }
        }
        if let Some(g) = gain {
            let best = *g > 0.0005 && *g >= top - 1e-9;
            let tr = ui.painter().text(pos2(r.right(), cy), Align2::RIGHT_CENTER, bits::gain(*g), if best { bits::bold(FS_CONTROL) } else { bits::sans(FS_CONTROL) }, if best { CALM } else if *g > 0.0005 { TEXT } else { FAINT });
            let v = w.es.map_or(0.0, |es| model::middle(es, &l.key));
            action_tip(ui.interact(tr.expand(4.0), id.with("gain"), Sense::hover()), &format!("Um sorteio de valor médio ({}) muda o dano do time em {}", bits::stat_value(&l.key, v), bits::gain(*g)), None);
        }

        // A régua: cheio até a ficha, claro até a luta, risco na meta do guia.
        let track = if slim { Rect::from_min_max(pos2(r.left(), r.bottom() - 12.0), pos2(r.right(), r.bottom() - 8.0)) } else { Rect::from_min_max(pos2(vr.right() + S5, cy - 2.0), pos2(r.right() - c3 - c2, cy + 2.0)) };
        let mut max = sheet.max(goal.unwrap_or(0.0)).max(fv.unwrap_or(0.0)) * 1.04;
        if l.zone == Zone::Crit {
            max = max.max(100.0);
        }
        if track.width() < 30.0 || max <= 0.0 {
            continue;
        }
        let t = if w.reduced || ui.input(|i| i.pointer.any_down()) { 0.0 } else { SETTLE };
        let a = ui.ctx().animate_value_with_time(id.with("a"), (sheet / max).max(0.0) as f32, t);
        let b = ui.ctx().animate_value_with_time(id.with("b"), (fv.unwrap_or(sheet).max(sheet) / max).max(0.0) as f32, t);
        bits::bar(ui.painter(), track, b, mix(CONTROL, tint, 0.38));
        if a > 0.004 {
            ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * a, track.height())), 2.0, tint);
        }
        if let Some(g) = goal {
            let x = track.left() + track.width() * (g / max) as f32;
            let c = if sheet + 0.05 >= g { CALM } else { STAR };
            ui.painter().vline(x, track.y_range().expand(5.0), Stroke::new(1.5, c));
            let hit = Rect::from_center_size(pos2(x, track.center().y), vec2(14.0, 24.0));
            let left = g - sheet;
            let text = if left > 0.05 { format!("Meta do guia: {}. Faltam {}.", bits::worth(l.zone, g), bits::worth(l.zone, left)) } else { format!("Meta do guia: {}. Batida.", bits::worth(l.zone, g)) };
            action_tip(ui.interact(hit, id.with("goal"), Sense::hover()), &text, None);
        }
    }
    ui.add_space(S3);
    let legend = if targets.is_empty() { "Barra cheia: na ficha. Clara: o quanto sobe na luta." } else { "Barra cheia: na ficha. Clara: o quanto sobe na luta. Risco: a meta do guia, verde quando batida." };
    bits::note(ui, legend, FAINT);
    skill_order(ui, w);
}

/// Em que ordem o guia manda subir as habilidades. O nível se muda na aba Golpes.
fn skill_order(ui: &mut egui::Ui, w: &Work) {
    let Some(g) = w.me().and_then(|p| p.guide()).filter(|g| !g.skills.is_empty()) else { return };
    ui.add_space(S5);
    bits::block_head(ui, "Ordem das habilidades no guia", "O nível de cada uma se muda na aba Golpes.", |_| {});
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S1);
        for (i, s) in g.skills.iter().enumerate() {
            if i > 0 {
                ui.label(theme::ic(theme::icon::CHEVRON_RIGHT, "", FS_LABEL, Some(FAINT)));
            }
            ui.label(RichText::new(draft::skill_kind_pt(&s.kind).unwrap_or(&s.kind)).size(FS_CONTROL).color(TEXT));
            if let Some(l) = s.level {
                ui.label(RichText::new(l.to_string()).size(FS_CONTROL).family(theme::strong()).color(STAR));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_do_jogo_vira_diferenca() {
        let l = Line { key: "10007%".into(), zone: Zone::AtkFlat, element: None, kinds: Kinds::default(), sheet: 1990.0 };
        let mut d = Draft::default();
        set_sheet(&mut d, 7, &l, Some(2000.0));
        assert_eq!((d.extras.len(), d.extras[0].value, d.extras[0].id), (1, 10.0, FROM_SHEET + 10007));
        set_sheet(&mut d, 7, &l, Some(1980.0));
        assert_eq!((d.extras.len(), d.extras[0].value), (1, -10.0));
        // Igual ao calculado: nada guardado.
        set_sheet(&mut d, 7, &l, Some(1990.0));
        assert!(d.extras.is_empty());
    }
}
