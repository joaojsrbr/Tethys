//! Os bônus que chegam em quem está aberto: de onde vêm, quando valem, quanto rendem. Dá para
//! desligar, mudar o valor e os acúmulos, ligar o que depende de situação e pôr um à mão.

use super::super::*;
use super::bits::{self, Field};
use super::{CalcState, Work};
use crate::app::Ctx;
use crate::motion::QUICK;
use egui::{pos2, vec2, Align, Align2, Id, Layout, UiBuilder};
use std::collections::HashMap;
use tethys_calc::effect::{Kinds, Trigger, Who};
use tethys_calc::formula::Zone;
use tethys_calc::kit::Src;
use tethys_calc::run::{Extra, Piece, Run, Tweak};

/// Onde os ajustes que vêm da ficha do jogo guardam os bônus deles (ver `stats`).
pub const FROM_SHEET: u32 = 9000;

#[derive(Default)]
pub struct Open {
    /// Quanto renderia ligar cada bônus desligado: (conta, peça → ganho). Poucos por quadro.
    seq: u64,
    gains: HashMap<usize, f64>,
}

pub fn on(p: &Piece) -> bool {
    !p.off() && !p.waiting()
}

/// Liga ou desliga, voltando ao normal da peça quando dá.
fn flip(t: &mut Tweak, p: &Piece, want: bool) {
    let manual = p.effect.on == Trigger::MANUAL;
    t.on = match (want, manual) {
        (true, true) => Some(true),
        (true, false) => p.twin.then_some(true),
        (false, true) => None,
        (false, false) => Some(false),
    };
}

/// Uma parcela da conta: ligar, quem dá, quando vale, valor e ganho. `n` = acúmulos valendo agora.
pub fn piece_row(ui: &mut egui::Ui, w: &mut Work, i: usize, n: Option<u32>, gain: Option<f64>, salt: &str) {
    let report = w.report.clone();
    let p = &report.run.pieces[i];
    let owner = report.run.members[p.owner].id;
    let id = Id::unique(("calc_piece", salt, &p.id));
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    if !ui.is_rect_visible(r) {
        return;
    }
    let live = on(p);
    let a = if live { 1.0 } else { 0.55 };
    let hov = ui.ctx().animate_bool_with_time(id, resp.contains_pointer(), QUICK);
    ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), R_CONTROL, with_alpha(STAR, 0.03 * hov));
    let at = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom()));

    let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("sw")).max_rect(at(r.left(), r.left() + 38.0)).layout(Layout::left_to_right(Align::Center)));
    let mut sw = live;
    if ui::switch(&mut c, &mut sw) {
        w.tweak(&p.id, |t| flip(t, p, sw));
    }

    // À direita: o ganho, o valor e os acúmulos.
    let gx = r.right() - 48.0;
    if let Some(g) = gain {
        let text = if live { bits::gain(g) } else { format!("{}?", bits::gain(g)) };
        ui.painter().text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, text, bits::bold(FS_LABEL), if live { bits::gain_color(g) } else { MUTED });
    }
    let zone = p.effect.zone;
    let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("v")).max_rect(at(gx - 128.0, gx - S2)).layout(Layout::right_to_left(Align::Center)));
    c.set_opacity(ui.opacity() * a);
    c.spacing_mut().item_spacing.x = 3.0;
    // O atributo de um eco se escolhe no próprio eco, entre os valores do jogo.
    let fixed = matches!(p.src, tethys_calc::kit::Src::Echo(_)) && p.key.is_some();
    if fixed {
        c.label(RichText::new(bits::worth(zone, p.value)).size(FS_CONTROL).family(theme::strong()).color(STAR));
    }
    let mut v = p.value;
    let f = Field { range: (-9999.0, 99_999.0), ..Field::of(zone) };
    if !fixed && bits::field(&mut c, id.with("value"), &mut v, f.edited(p.edited && (p.value - p.source).abs() > 0.004)).changed() {
        let v = (v * 100.0).round() / 100.0;
        w.tweak(&p.id, |t| t.v = Some(v).filter(|v| (v - p.source).abs() > 0.004));
    }
    if p.effect.max > 1 {
        c.label(RichText::new("×").size(FS_LABEL).color(MUTED));
        let mut m = p.stacks.or(n).unwrap_or(p.effect.max) as f64;
        let max = p.effect.max;
        let b = bits::field(&mut c, id.with("stacks"), &mut m, Field { speed: 0.05, ..Field::int(1, max) }.edited(p.stacks.is_some()));
        if b.changed() {
            w.tweak(&p.id, |t| t.n = Some(m as u32));
        }
        action_tip(b, &format!("Acúmulos, até {max}. Sem mexer, valem os que a rotação junta."), None);
    }
    let left = c.min_rect().left();

    // O nome e o que ele diz.
    let x = r.left() + 38.0 + S3;
    let max = left - x - S2;
    let who = if w.me().is_some_and(|m| m.id == owner) { String::new() } else { format!(" · {}", w.name(owner)) };
    text_elided(ui.painter(), pos2(x, r.top() + 5.0), &format!("{}{who}", p.label), bits::bold(FS_LABEL), with_alpha(STAR, a), max);
    let line = format!("{} · {}", bits::effect_name(w.lib, &p.effect), bits::when_name(p));
    text_elided(ui.painter(), pos2(x, r.top() + 24.0), &line, bits::sans(FS_LABEL - 0.5), with_alpha(MUTED, a), max);
    let hit = ui.interact(Rect::from_min_max(pos2(x, r.top()), pos2(left - S2, r.bottom())), id.with("tip"), Sense::hover());
    let kick = format!("{} · {}", bits::src_name(p.src), bits::who_name(p.effect.who));
    let mut body = format!("**{}**, {}.", bits::effect_name(w.lib, &p.effect), bits::when_name(p));
    let text = bits::source_text(p);
    if !text.is_empty() {
        body += &format!("\n\n{text}");
    }
    if p.edited {
        body += &format!("\n\nNo jogo: **{}**", bits::worth(zone, p.source));
    }
    rich_tip(hit, Some(&kick), &p.label, &body, None);
}

pub fn show(ui: &mut egui::Ui, _cx: &Ctx, st: &mut CalcState, w: &mut Work) {
    let (Some(who), Some(pid)) = (w.who(), w.me().map(|p| p.id)) else { return };
    let report = w.report.clone();
    let run = &report.run;
    let name = w.name(pid).to_owned();
    // Atributos de eco, da árvore e de todo personagem moram em outras partes da tela.
    let mine: Vec<usize> = (0..run.pieces.len()).filter(|i| run.pieces[*i].key.is_none() && run.reaches(*i, who)).collect();
    if st.buffs.seq != report.seq {
        st.buffs = Open { seq: report.seq, gains: HashMap::new() };
    }
    let (mut live, mut off): (Vec<usize>, Vec<usize>) = mine.iter().partition(|i| on(&run.pieces[**i]));
    live.sort_by(|a, b| report.worth(*b).total_cmp(&report.worth(*a)));
    off.sort_by_key(|i| (run.pieces[*i].twin, run.pieces[*i].owner != who, *i));
    // Ligar um bônus pede outra conta: duas por quadro, enquanto a tela não termina a lista.
    let todo: Vec<usize> = off.iter().copied().filter(|i| !st.buffs.gains.contains_key(i) && !run.pieces[*i].twin).take(2).collect();
    for i in &todo {
        let mut t = report.team.clone();
        t.tweaks.entry(run.pieces[*i].id.clone()).or_default().on = Some(true);
        let g = if report.total > 0.0 { Run::new(&w.lab.dex, w.es, &t).total() / report.total - 1.0 } else { 0.0 };
        st.buffs.gains.insert(*i, g);
    }
    if !todo.is_empty() {
        ui.ctx().request_repaint();
    }

    let waiting: Vec<String> = off.iter().map(|i| &run.pieces[*i]).filter(|p| p.waiting()).map(|p| p.id.clone()).collect();
    let mut touched = false;
    bits::block_head(ui, &format!("Bônus que valem para {name}"), "Do kit, da arma, dos ecos e do time, na rotação de agora. A porcentagem é o quanto cada um rende para o time.", |ui| {
        if let Some(p) = w.me() {
            touched = !p.d.tweaks.is_empty() || !p.d.extras.is_empty();
        }
        if touched && action_tip(link(ui, "Voltar ao jogo"), &format!("Tira os ajustes e os bônus à mão da build de {name}"), None).clicked() {
            if let Some(p) = w.me_mut() {
                p.d.tweaks.clear();
                p.d.extras.clear();
                undo_offer(ui.ctx(), "calc", "Ajustes tirados", ());
            }
        }
        add_menu(ui, w);
    });
    extras(ui, w);
    ui.add_space(S2);
    let wide = ui.available_width() >= 900.0;
    grid(ui, wide, &live, |ui, i| {
        let n = run.shots.iter().filter(|s| s.owner == who).filter_map(|s| s.pieces.iter().find(|x| x.0 as usize == i)).map(|x| x.1).max();
        piece_row(ui, w, i, n, Some(report.worth(i)), "aba");
    });
    if live.is_empty() {
        bits::note(ui, "Nenhum bônus ligado.", MUTED);
    }
    if !off.is_empty() {
        ui.add_space(S4);
        bits::block_head(ui, "Fora da conta", "Os que dependem de uma situação que a rotação não mostra (vida baixa, alvo com um estado, posição). Ligue os que acontecem no seu jogo.", |ui| {
            if waiting.len() > 1 && pill_small(ui, "Ligar todas as situações", Btn::Ghost, true).clicked() {
                for id in &waiting {
                    w.tweak(id, |t| t.on = Some(true));
                }
            }
        });
        ui.add_space(S2);
        grid(ui, wide, &off, |ui, i| piece_row(ui, w, i, None, st.buffs.gains.get(&i).copied(), "aba"));
    }
}

/// A lista em uma ou duas colunas.
fn grid(ui: &mut egui::Ui, two: bool, list: &[usize], mut f: impl FnMut(&mut egui::Ui, usize)) {
    if !two {
        ui.spacing_mut().item_spacing.y = 0.0;
        for i in list {
            f(ui, *i);
        }
        return;
    }
    let gap = S5 + S2;
    let cw = (ui.available_width() - gap) / 2.0;
    for pair in list.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in pair {
                ui.allocate_ui_with_layout(vec2(cw, 46.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(cw);
                    f(ui, *i);
                });
            }
        });
    }
}

/// Um bônus que a conta não conhece (comida, evento, um efeito que o texto do jogo não diz em número).
fn add_menu(ui: &mut egui::Ui, w: &mut Work) {
    let b = pill_small(ui, &with_icon(theme::icon::PLUS, "Bônus à mão"), Btn::Ghost, true);
    let element = w.me().and_then(|p| w.lib.resonator(p.id)).map(|r| r.element_id);
    let el = element.and_then(|e| w.lib.element(e)).map(|e| loc(&e.name).to_owned()).unwrap_or_default();
    egui::Popup::menu(&b).width(230.0).show(|ui| {
        ui.set_width(230.0);
        let opts: [(String, Zone, Option<u32>, f64); 9] = [
            ("ATQ%".into(), Zone::Atk, None, 10.0),
            ("ATQ fixo".into(), Zone::AtkFlat, None, 100.0),
            (format!("Dano {el}"), Zone::Bonus, element, 10.0),
            ("Todo dano".into(), Zone::Bonus, None, 10.0),
            ("Amplificação".into(), Zone::Amp, None, 10.0),
            ("Taxa crít.".into(), Zone::Crit, None, 10.0),
            ("Dano crít.".into(), Zone::CritDmg, None, 20.0),
            ("Menos DEF no alvo".into(), Zone::DefDown, None, 10.0),
            ("Menos RES no alvo".into(), Zone::ResDown, None, 10.0),
        ];
        for (text, zone, element, value) in opts {
            if super::menu_item(ui, theme::icon::PLUS, &text, "", true).clicked() {
                if let Some(p) = w.me_mut() {
                    let id = p.d.extras.iter().map(|x| x.id).filter(|x| *x < FROM_SHEET).max().map_or(1, |x| x + 1);
                    p.d.extras.push(Extra { id, owner: p.id, team: false, zone, value, element, kinds: Kinds::default().0 });
                }
            }
        }
    });
}

/// Os bônus à mão podem ser apagados e estendidos ao time.
fn extras(ui: &mut egui::Ui, w: &mut Work) {
    let Some(p) = w.me_mut() else { return };
    if p.d.extras.is_empty() {
        return;
    }
    let mut out = None;
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S1);
        ui.label(RichText::new("À mão:").size(FS_LABEL).color(MUTED));
        for x in &mut p.d.extras {
            let name = if x.id >= FROM_SHEET { format!("{} da sua ficha", bits::zone_name(x.zone)) } else { format!("{} {}", bits::zone_name(x.zone), bits::worth(x.zone, x.value)) };
            if x.id < FROM_SHEET && link(ui, &format!("{name} · {}", if x.team { "para o time" } else { "só para si" })).clicked() {
                x.team = !x.team;
            } else if x.id >= FROM_SHEET {
                ui.label(RichText::new(name).size(FS_LABEL).color(TEXT));
            }
            if icon_btn(ui, theme::icon::X, "Tirar este bônus", None, true).clicked() {
                out = Some(x.id);
            }
        }
    });
    if let Some(id) = out {
        p.d.extras.retain(|x| x.id != id);
        p.d.tweaks.remove(&format!("extra.{id}"));
    }
}

/// A ordem em que um golpe lê os bônus: primeiro os que mais rendem.
pub fn by_source(p: &Piece) -> u8 {
    match (p.src, p.effect.who) {
        (Src::Base, _) => 0,
        (Src::Nodes, _) => 1,
        (Src::Echo(_), _) => 2,
        (Src::Weapon, Who::Me) => 3,
        (_, Who::Me) => 4,
        _ => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_calc::effect::Effect;

    fn piece(on: Trigger) -> Piece {
        let mut effect = Effect::new(Zone::Bonus, 10.0, "");
        effect.on = on;
        Piece { id: "1:arma.0".into(), owner: 0, src: Src::Weapon, label: String::new(), effect, value: 10.0, source: 10.0, stacks: None, forced: None, edited: false, key: None, twin: false, met: false }
    }

    #[test]
    fn interruptor_volta_ao_normal_da_peca() {
        let mut t = Tweak::default();
        // Depende da rotação: desligar guarda, ligar de novo não deixa nada guardado.
        let p = piece(Trigger::SKILL);
        assert!(on(&p));
        flip(&mut t, &p, false);
        assert_eq!(t.on, Some(false));
        flip(&mut t, &p, true);
        assert!(t.is_empty());
        // Depende de situação: é o contrário.
        let p = piece(Trigger::MANUAL);
        assert!(!on(&p));
        flip(&mut t, &p, true);
        assert_eq!(t.on, Some(true));
        flip(&mut t, &p, false);
        assert!(t.is_empty());
    }
}
