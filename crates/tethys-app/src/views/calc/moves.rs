//! Os golpes da ficha, com o número que aparece na tela do jogo, e a conta aberta do escolhido: cada
//! fator, o que entra nele, e a caixa "vi outro número no jogo", que procura o que explica a diferença.

use super::super::*;
use super::bits::{self, Field};
use super::{buffs, model, CalcState, Work};
use crate::app::Ctx;
use crate::motion::{QUICK, SETTLE};
use egui::{pos2, vec2, Align, Align2, Id, Layout, UiBuilder};
use tethys_calc::effect::Kinds;
use tethys_calc::formula::{Stat, Zone};
use tethys_calc::kit::{Group, TUNE_BREAK};
use tethys_calc::run::{Run, Shot};

#[derive(Default)]
pub struct Open {
    /// De quem e qual golpe.
    mv: Option<(u32, String)>,
    /// Qual das vezes que ele sai na rotação.
    take: usize,
    /// Qual pedaço (um golpe pode bater com dois tipos de dano).
    part: usize,
    factor: Option<usize>,
    seen: String,
    /// Altura da conta aberta no quadro anterior: ela acompanha a rolagem sem passar do fim.
    tall: f32,
}

impl Open {
    /// A conta de um golpe, aberta de outra parte da tela.
    pub fn at(id: u32, key: &str) -> Open {
        Open { mv: Some((id, key.into())), ..Default::default() }
    }
}

/// Uma vez que o golpe sai, com os bônus daquele instante.
struct Use {
    step: Option<usize>,
    shots: Vec<Shot>,
}

impl Use {
    /// (sem crítico, com crítico, média) de um uso.
    fn sum(&self, run: &Run) -> (f64, f64, f64) {
        self.shots.iter().fold((0.0, 0.0, 0.0), |a, s| {
            let (n, c) = run.span(s);
            (a.0 + n, a.1 + c, a.2 + run.shot(s) / s.times.max(1) as f64)
        })
    }
    fn times(&self) -> u32 {
        self.shots.first().map_or(1, |s| s.times)
    }
}

/// Cada vez que `key` sai na rotação `lap`. Fora dela, uma vez só, com o que vale sempre.
fn uses(run: &Run, lap: usize, o: usize, key: &str) -> Vec<Use> {
    let mut out = vec![];
    let at = run.laps.get(lap).map_or(0..0, |l| l.steps.clone());
    for (i, s) in run.steps.iter().enumerate().filter(|(i, s)| at.contains(i) && s.owner == o && s.key == key) {
        let shots = &run.shots[s.shots.clone()];
        let Some(first) = shots.first() else { continue };
        // Os pedaços de um golpe não se repetem: o primeiro de novo é outra vez dele.
        let n = shots.iter().skip(1).position(|x| (x.kinds, x.element, x.stat) == (first.kinds, first.element, first.stat)).map_or(shots.len(), |k| k + 1);
        out.extend(shots.chunks(n).map(|c| Use { step: Some(i), shots: c.to_vec() }));
    }
    if out.is_empty() {
        let shots = run.still(o, key);
        if !shots.is_empty() {
            out.push(Use { step: None, shots });
        }
    }
    out
}

pub fn group_name(g: Group) -> &'static str {
    match g {
        Group::Basic => "ATQ Normal",
        Group::Skill => "Habilidade de Ressonância",
        Group::Forte => "Circuito Ressonante",
        Group::Liberation => "Liberação de Ressonância",
        Group::Intro => "Habilidade Intro",
        Group::Outro => "Habilidade Outro",
        Group::Tune => "Ruptura de Sintonia",
        Group::Inherent => "Habilidade Inerente",
        Group::Echo => "Eco principal",
        Group::Negative => "Dano de efeito negativo",
    }
}

pub fn show(ui: &mut egui::Ui, _cx: &Ctx, st: &mut CalcState, w: &mut Work) {
    let (Some(who), Some(pid)) = (w.who(), w.me().map(|p| p.id)) else { return };
    let report = w.report.clone();
    let run = &report.run;
    // O que mais pesa na rotação abre primeiro.
    let known = st.moves.mv.as_ref().is_some_and(|m| m.0 == pid && run.move_of(who, &m.1).is_some());
    if !known {
        let mut sums: Vec<(&str, f64)> = vec![];
        for s in report.steps(w.lap).iter().filter(|s| s.owner == who) {
            let v = run.step_total(s);
            match sums.iter_mut().find(|x| x.0 == s.key) {
                Some(x) => x.1 += v,
                None => sums.push((&s.key, v)),
            }
        }
        let best = sums.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0.to_owned()).or_else(|| run.kits[who].moves.iter().find(|m| !m.hits.is_empty()).map(|m| m.key.clone()));
        st.moves = Open { mv: best.map(|k| (pid, k)), ..Default::default() };
    }
    let full = ui.available_width();
    if full < 820.0 {
        list(ui, st, w, who, true);
        return;
    }
    let gap = S5;
    let side = (full * 0.40).clamp(330.0, 430.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.allocate_ui_with_layout(vec2(full - side - gap, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(full - side - gap);
            list(ui, st, w, who, false);
            ui.set_min_height(st.moves.tall);
        });
        // A conta fica à vista enquanto a lista rola.
        let top = ui.cursor().top();
        let tall = st.moves.tall;
        let clip = ui.clip_rect();
        let room = (ui.min_rect().bottom() - top - tall).max(0.0);
        let dy = if tall < clip.height() { (clip.top() + S3 - top).clamp(0.0, room) } else { 0.0 };
        let at = Rect::from_min_size(pos2(ui.cursor().left(), top + dy), vec2(side, tall.max(10.0)));
        let mut c = ui.new_child(UiBuilder::new().scope_id(Id::unique("calc_account")).max_rect(at).layout(Layout::top_down(Align::Min)));
        account(&mut c, st, w, who, true);
        st.moves.tall = c.min_rect().height();
        ui.allocate_space(vec2(side, 0.0));
    });
}

fn list(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, who: usize, inline: bool) {
    let report = w.report.clone();
    let run = &report.run;
    let kit = run.kits[who].clone();
    let Some(pid) = w.me().map(|p| p.id) else { return };
    let tint = w.tint(pid);
    let mut rows: Vec<(Group, Vec<(String, String)>)> = vec![];
    let groups = [Group::Basic, Group::Skill, Group::Forte, Group::Liberation, Group::Intro, Group::Outro, Group::Tune, Group::Inherent];
    for g in groups {
        let v: Vec<(String, String)> = kit.moves.iter().filter(|m| m.group == g && !m.hits.is_empty()).map(|m| (m.key.clone(), m.name.clone())).collect();
        if !v.is_empty() {
            rows.push((g, v));
        }
    }
    if let Some(m) = run.move_of(who, "eco").filter(|m| !m.hits.is_empty()) {
        rows.push((Group::Echo, vec![(m.key, m.name)]));
    }
    if let (Some(m), false) = (run.move_of(who, TUNE_BREAK), rows.iter().any(|r| r.0 == Group::Tune)) {
        rows.push((Group::Tune, vec![(m.key, m.name)]));
    } else if let Some(r) = rows.iter_mut().find(|r| r.0 == Group::Tune) {
        r.1.extend(run.move_of(who, TUNE_BREAK).map(|m| (m.key, m.name)));
    }
    // Os efeitos negativos só existem na sequência.
    let mut own: Vec<(String, String)> = vec![];
    for m in run.members[who].route.iter().filter_map(|x| tethys_calc::negative::move_of(&x.0)) {
        if !own.iter().any(|x| x.0 == m.key) {
            own.push((m.key, m.name));
        }
    }
    if !own.is_empty() {
        rows.push((Group::Negative, own));
    }
    // Quanto cada golpe dá na rotação inteira, para a barra.
    let steps = report.steps(w.lap);
    let sum = |key: &str| steps.iter().filter(|s| s.owner == who && s.key == key).map(|s| run.step_total(s)).sum::<f64>();
    let peak = rows.iter().flat_map(|r| &r.1).map(|m| sum(&m.0)).fold(0.0, f64::max);
    let full = ui.available_width();
    let slim = full < 470.0;
    // Colunas da direita: vezes, normal, crítico e média.
    let cols: [f32; 3] = if slim { [0.0, 62.0, 66.0] } else { [68.0, 72.0, 76.0] };
    let bar_w = if full > 560.0 { 96.0 } else if slim { 34.0 } else { 46.0 };
    for (n, (g, moves)) in rows.iter().enumerate() {
        if n > 0 {
            ui.add_space(S3);
        }
        let (r, _) = ui.allocate_exact_size(vec2(full, 26.0), Sense::hover());
        let mut c = ui.new_child(UiBuilder::new().scope_id(Id::unique(("calc_group", pid, n))).max_rect(r).layout(Layout::left_to_right(Align::Center)));
        c.spacing_mut().item_spacing.x = 4.0;
        c.label(RichText::new(group_name(*g)).size(FS_CONTROL).family(theme::strong()).color(STAR));
        if let Some(k) = Group::LEVELED.iter().position(|x| x == g) {
            c.add_space(S1);
            c.label(RichText::new("nível").size(FS_LABEL).color(MUTED));
            if let Some(p) = w.me_mut() {
                let mut all = model::talents(&p.d, p.guide());
                let mut v = all[k] as f64;
                let f = Field { speed: 0.06, ..Field::int(1, model::TALENT as u32) }.size(FS_LABEL).edited(p.d.talents.is_some_and(|t| t[k] != model::TALENT));
                if bits::field(&mut c, Id::unique(("calc_talent", pid, k)), &mut v, f).changed() {
                    all[k] = v as u8;
                    p.d.talents = Some(all);
                }
            }
        }
        if n == 0 {
            let mut x = r.right();
            for (cw, t) in cols.iter().zip(["Normal", "Crítico", "Média"]).rev() {
                if *cw > 0.0 {
                    ui.painter().text(pos2(x, r.center().y), Align2::RIGHT_CENTER, t, bits::sans(FS_LABEL - 1.0), FAINT);
                }
                x -= cw;
            }
        }
        for (key, name) in moves {
            let on = st.moves.mv.as_ref().is_some_and(|m| m.0 == pid && m.1 == *key);
            let us = uses(run, w.lap, who, key);
            // Na lista, a vez mais forte da rotação.
            let best = us.iter().map(|u| u.sum(run)).max_by(|a, b| a.2.total_cmp(&b.2));
            let times: u32 = us.iter().filter(|u| u.step.is_some()).map(Use::times).sum();
            let (r, resp) = ui.allocate_exact_size(vec2(full, 29.0), Sense::click());
            if ui.is_rect_visible(r) {
                let hit = r.expand2(vec2(S2, 0.0));
                bits::wash(ui, &resp, hit, on);
                let p = ui.painter();
                let mut x = r.right();
                match best {
                    Some((a, b, m)) => {
                        for (k, v) in [m, b, a].into_iter().enumerate() {
                            let cw = cols[2 - k];
                            if cw > 0.0 {
                                p.text(pos2(x, r.center().y), Align2::RIGHT_CENTER, bits::dmg(v), if k == 0 { bits::bold(FS_CONTROL) } else { bits::sans(FS_LABEL) }, if k == 0 { STAR } else { MUTED });
                            }
                            x -= cw;
                        }
                    }
                    None => {
                        p.text(pos2(x, r.center().y), Align2::RIGHT_CENTER, "sem dano", bits::sans(FS_LABEL), FAINT);
                        x -= cols.iter().sum::<f32>();
                    }
                }
                x -= S2;
                if times > 0 {
                    let track = Rect::from_min_max(pos2(x - bar_w, r.center().y - 1.5), pos2(x - 26.0, r.center().y + 1.5));
                    let f = if peak > 0.0 { (sum(key) / peak) as f32 } else { 0.0 };
                    let f = ui.ctx().animate_value_with_time(resp.id.with("bar"), f, SETTLE);
                    if track.width() > 12.0 {
                        bits::bar(ui.painter(), track, f, tint);
                    }
                    ui.painter().text(pos2(x, r.center().y), Align2::RIGHT_CENTER, format!("{times}×"), bits::sans(FS_LABEL), MUTED);
                }
                let c = if times > 0 { TEXT } else { MUTED };
                text_elided(ui.painter(), pos2(r.left(), r.center().y - 8.5), name, bits::sans(FS_CONTROL), if on { STAR } else { c }, x - bar_w - r.left() - S2);
            }
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name.clone()));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                st.moves = Open { mv: Some((pid, key.clone())), factor: st.moves.factor, tall: st.moves.tall, ..Default::default() };
            }
            if on && inline {
                ui.add_space(S2);
                account(ui, st, w, who, true);
                ui.add_space(S3);
            }
        }
    }
    if !slim {
        ui.add_space(S2);
        bits::note(ui, "Um uso de cada golpe, na vez mais forte da rotação. Os que não saem na rotação mostram só o que vale sempre.", FAINT);
    }
}

/// O que cada fator junta, na ordem em que a conta multiplica.
const FACTORS: [(&str, &[Zone]); 9] = [
    ("Atributo", &[Zone::Atk, Zone::AtkFlat]),
    ("Golpe", &[Zone::Mult]),
    ("Bônus de dano", &[Zone::Bonus]),
    ("Amplificação", &[Zone::Amp]),
    ("Crítico", &[Zone::Crit, Zone::CritDmg]),
    ("Defesa do alvo", &[Zone::Ignore, Zone::DefDown]),
    ("Resistência do alvo", &[Zone::ResDown]),
    ("Alvo recebe mais", &[Zone::Taken]),
    ("Bônus de Ruptura", &[Zone::Boost]),
];

fn account(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, who: usize, frame: bool) {
    let report = w.report.clone();
    let run = &report.run;
    let Some((pid, key)) = st.moves.mv.clone() else { return };
    let Some(mv) = run.move_of(who, &key) else { return };
    let us = uses(run, w.lap, who, &key);
    let n = us.len();
    st.moves.take = st.moves.take.min(n.saturating_sub(1));
    let f = if frame { egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(R_PANEL).inner_margin(S4 as i8) } else { egui::Frame::new() };
    f.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Label::new(RichText::new(&mv.name).size(FS_BODY + 1.0).family(theme::strong()).color(STAR)).wrap());
        ui.add_space(2.0);
        let Some(u) = us.get(st.moves.take) else {
            bits::note(ui, if mv.hits.is_empty() { "Não causa dano. Na rotação, liga os bônus que esperam por esta habilidade." } else { "A ficha não traz dano para este golpe." }, MUTED);
            return;
        };
        ui.horizontal(|ui| {
            ui.set_height(28.0);
            ui.spacing_mut().item_spacing.x = S1;
            let kinds = bits::kinds_name(u.shots.iter().fold(Kinds::default(), |a, s| a.with(s.kinds)));
            let when = if u.step.is_none() { "fora da rotação".to_owned() } else if n > 1 { format!("{}ª vez de {n}", st.moves.take + 1) } else { "na rotação".into() };
            let room = ui.available_width() - if n > 1 { 72.0 } else { 0.0 };
            let (r, resp) = ui.allocate_exact_size(vec2(room, 28.0), Sense::hover());
            text_elided(ui.painter(), pos2(r.left(), r.top() + 6.0), &format!("Conta como {kinds} · {when}"), bits::sans(FS_LABEL), MUTED, r.width());
            if !mv.sure {
                rich_tip(resp, None, "Tipo de dano não confirmado", "A tabela de danos do jogo não tem uma linha igual a esta. O tipo saiu da habilidade a que o golpe pertence.", None);
            }
            if n > 1 {
                if icon_btn(ui, theme::icon::CHEVRON_LEFT, "A vez de antes", None, st.moves.take > 0).clicked() {
                    st.moves.take -= 1;
                }
                if icon_btn(ui, theme::icon::CHEVRON_RIGHT, "A próxima vez", None, st.moves.take + 1 < n).clicked() {
                    st.moves.take += 1;
                }
            }
        });
        ui.add_space(S2);
        let (a, b, m) = u.sum(run);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        let id = Id::unique(("calc_acc", pid));
        for (k, (t, v)) in [("Normal", a), ("Crítico", b), ("Média", m)].into_iter().enumerate() {
            let x = match k {
                0 => r.left(),
                1 => r.left() + r.width() * 0.33,
                _ => r.right(),
            };
            let (al, bl) = if k == 2 { (Align2::RIGHT_TOP, Align2::RIGHT_BOTTOM) } else { (Align2::LEFT_TOP, Align2::LEFT_BOTTOM) };
            let v = bits::rolling(ui.ctx(), id.with(("sum", k)), v);
            ui.painter().text(pos2(x, r.top()), al, t, bits::sans(FS_LABEL), MUTED);
            ui.painter().text(pos2(x, r.bottom()), bl, bits::full(v), bits::bold(if k == 2 { FS_READOUT } else { FS_BODY + 1.0 }), if k == 2 { STAR } else { TEXT });
        }
        ui.add_space(S3);
        st.moves.part = st.moves.part.min(u.shots.len().saturating_sub(1));
        if u.shots.len() > 1 {
            let labels: Vec<String> = u.shots.iter().map(|s| bits::kinds_name(s.kinds)).collect();
            let same = labels.iter().all(|l| *l == labels[0]);
            let labels: Vec<String> = labels.into_iter().zip(&u.shots).map(|(l, s)| if same { w.lib.element(s.element).map_or(l, |e| loc(&e.name).to_owned()) } else { l }).collect();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(S1);
                for (k, l) in labels.iter().enumerate() {
                    let on = k == st.moves.part;
                    let g = ui.painter().layout_no_wrap(l.clone(), bits::sans(FS_LABEL), Color32::PLACEHOLDER);
                    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(18.0, 10.0), Sense::click());
                    bits::wash(ui, &resp, r, on);
                    ui.painter().galley(r.center() - g.size() / 2.0, g, if on { STAR } else { MUTED });
                    if resp.clicked() {
                        st.moves.part = k;
                    }
                }
            });
            ui.add_space(S2);
        }
        let shot = u.shots[st.moves.part].clone();
        factors(ui, st, w, &shot);
        ui.add_space(S3);
        seen(ui, st, w, &shot);
    });
}

fn factors(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, s: &Shot) {
    let report = w.report.clone();
    let run = &report.run;
    let f = run.factors(s);
    let owner = run.members[s.owner].id;
    let tint = w.tint(owner);
    let idle = run.idle(s);
    let (pct, flat) = s.stat.zones();
    let rate = s.hits.iter().map(|(r, _, n)| *r as f64 * *n as f64).sum::<f64>() / 100.0;
    let x = |v: f64| format!("{}×", bits::dec(v, 2));
    let avg = 1.0 + f.crit * (f.crit_dmg - 1.0);
    let values = [bits::full(f.attr), format!("{}%", bits::short(rate * f.mult)), x(f.bonus), x(f.amp), x(avg), x(f.def), x(f.res), x(f.taken), x(f.boost)];
    for (n, (name, zones)) in FACTORS.iter().enumerate() {
        let zones: Vec<Zone> = if n == 0 { vec![pct, flat] } else { zones.to_vec() };
        let inside = |i: &u16| zones.contains(&run.pieces[*i as usize].effect.zone);
        let mut live: Vec<(u16, u32)> = s.pieces.iter().copied().filter(|x| inside(&x.0)).collect();
        live.sort_by_key(|x| buffs::by_source(&run.pieces[x.0 as usize]));
        let off: Vec<u16> = idle.iter().copied().filter(inside).collect();
        // Fator neutro em que nada poderia entrar não ocupa linha.
        let shown = match n {
            0..=2 => true,
            4 => !s.stat.fixed(),
            5 | 6 => s.stat != Stat::Steady,
            _ => false,
        };
        if !shown && live.is_empty() && off.is_empty() {
            continue;
        }
        let name = match s.stat {
            _ if n > 0 => name,
            Stat::Tune | Stat::Steady => "Nível de quem bate",
            Stat::Negative(..) => "Acúmulos no alvo",
            _ => bits::zone_name(pct),
        };
        let open = st.moves.factor == Some(n);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
        let p = ui.painter();
        p.hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        let k = ui.ctx().animate_bool_with_time(resp.id.with("open"), open, if w.reduced { 0.0 } else { QUICK });
        chevron(p, pos2(r.left() + 6.0, r.center().y), k, mix(FAINT, STAR, hov));
        let ng = p.layout_no_wrap(name.to_owned(), bits::sans(FS_CONTROL), mix(TEXT, STAR, hov));
        let nx = r.left() + 18.0;
        let nw = ng.size().x;
        p.galley(pos2(nx, r.center().y - ng.size().y / 2.0), ng, TEXT);
        p.text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, &values[n], bits::bold(FS_CONTROL), STAR);
        // A barra: uma fatia por parcela, na medida do que ela soma.
        let track = Rect::from_min_max(pos2((nx + nw + S3).max(r.left() + r.width() * 0.44), r.center().y - 2.0), pos2(r.right() - 66.0, r.center().y + 2.0));
        let base = run.bases[s.owner].of(s.stat).max(1.0);
        let size = |i: u16, times: u32| {
            let p = &run.pieces[i as usize];
            let v = (p.value * times as f64).max(0.0);
            // Fixo e porcentagem na mesma medida, para as fatias do atributo se compararem.
            if p.effect.zone.flat() { v / base * 100.0 } else { v }
        };
        let total: f64 = live.iter().map(|x| size(x.0, x.1)).sum();
        if track.width() > 30.0 && total > 0.0 {
            let mut x0 = track.left();
            for (i, times) in &live {
                let sw = track.width() * (size(*i, *times) / total) as f32;
                if sw > 1.5 {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(x0, track.top()), vec2(sw - 1.5, track.height())), 1.0, mix(with_alpha(tint, 0.55), tint, hov));
                }
                x0 += sw;
            }
        }
        crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, format!("{name}: {}", values[n])));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            st.moves.factor = if open { None } else { Some(n) };
        }
        if !open {
            continue;
        }
        explain(ui, w, run, s, n, &f, rate);
        for (i, times) in live {
            buffs::piece_row(ui, w, i as usize, Some(times), Some(report.worth(i as usize)), "conta");
        }
        if !off.is_empty() {
            bits::note(ui, "Caberiam aqui e não estão valendo:", FAINT);
            for i in off {
                buffs::piece_row(ui, w, i as usize, None, None, "fora");
            }
        }
        ui.add_space(S2);
    }
}

/// A frase que diz como o fator sai.
fn explain(ui: &mut egui::Ui, w: &mut Work, run: &Run, s: &Shot, n: usize, f: &tethys_calc::formula::Factors, rate: f64) {
    let owner = run.members[s.owner].id;
    let text = match n {
        0 if s.stat == Stat::Steady => "Este dano não usa ATQ, HP nem DEF: a base sai de uma tabela por nível, com a Dissonância cheia de um Soberano. Ele também passa por cima da DEF e da resistência do alvo.".into(),
        0 if s.stat == Stat::Tune => "Este dano não usa ATQ, HP nem DEF: a base sai de uma tabela por nível, com a Dissonância cheia de um Soberano.".into(),
        0 if s.stat.fixed() => "Este dano não usa ATQ, HP nem DEF: a base sai dos acúmulos no alvo. Crítico e bônus comuns também não entram.".into(),
        0 => {
            // O valor base também se edita: a ficha do jogo arredonda, e a fonte tem erro de ±1.
            ui.horizontal(|ui| {
                ui.set_height(26.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                let code = match s.stat {
                    Stat::Hp => "hp",
                    Stat::Def => "def",
                    _ => "atk",
                };
                let kit = &run.kits[s.owner];
                let level = run.members[s.owner].level;
                let source = match code {
                    "atk" => kit.atk.at(level),
                    "hp" => kit.hp.at(level),
                    _ => kit.def.at(level),
                }
                .floor();
                let set = w.slot_of(owner).and_then(|i| w.people[i].as_ref()).and_then(|p| p.d.tweaks.get(code)).and_then(|t| t.v);
                ui.label(RichText::new("Base da ficha").size(FS_LABEL).color(MUTED));
                let mut v = set.unwrap_or(source);
                if bits::field(ui, Id::unique(("calc_base", owner, code)), &mut v, Field { speed: 1.0, ..Field::int(0, 99_999) }.size(FS_LABEL).edited(set.is_some())).changed() {
                    let v = v.round();
                    w.tweak(&format!("{owner}:{code}"), |t| t.v = Some(v).filter(|v| *v != source));
                }
                if code == "atk" {
                    let arm = f.base - set.unwrap_or(source);
                    ui.label(RichText::new(format!("+ {} da arma = {}", bits::full(arm), bits::full(f.base))).size(FS_LABEL).color(MUTED));
                }
            });
            return;
        }
        1 => {
            let hits: Vec<String> = s.hits.iter().map(|(r, x, k)| format!("{}%{}{}", bits::dec(*r as f64 / 100.0, 2), if *x > 0.0 { format!(" + {}", bits::full(*x)) } else { String::new() }, if *k > 1 { format!(" ×{k}") } else { String::new() })).collect();
            let more = if (f.mult - 1.0).abs() > 1e-9 { format!(", tudo {}×", bits::dec(f.mult, 2)) } else { String::new() };
            format!("{} no nível de agora: {}% somados{more}.", hits.join(" + "), bits::short(rate))
        }
        2 => "Elemento, tipo de golpe e bônus gerais caem na mesma soma.".into(),
        3 => "Multiplica por fora da soma de bônus: por isso rende mais quando ela já é alta.".into(),
        4 => {
            let over = if f.crit_raw > 1.0 { format!(" ({}% somados; passar de 100% não rende)", bits::short(f.crit_raw * 100.0)) } else { String::new() };
            format!("{}% de chance{over} de multiplicar por {}. A média dos dois é o que entra na conta.", bits::short(f.crit * 100.0), bits::dec(f.crit_dmg, 2))
        }
        5 => format!("Nível {} contra nível {}. Ignorar ou reduzir a DEF sobe este fator.", run.members[s.owner].level, run.enemy.level),
        6 => format!("O alvo tem {}% de resistência a este elemento. Abaixo de zero, cada ponto vale metade.", bits::short(run.enemy.res)),
        7 => "Vale para todo dano que o alvo sofre.".into(),
        _ => "Cada ponto dá 1% ao dano de Ruptura de Sintonia, de Hack e de Constância. Nos outros golpes ele não entra.".into(),
    };
    bits::note(ui, &text, MUTED);
    ui.add_space(S1);
}

/// "Vi outro número no jogo": procura qual acerto bate, ou qual bônus explica a diferença.
fn seen(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, s: &Shot) {
    let report = w.report.clone();
    let run = &report.run;
    ui.separator();
    ui.add_space(S2);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = S2;
        ui.label(RichText::new("O jogo mostrou").size(FS_LABEL).color(MUTED));
        ui.add(egui::TextEdit::singleline(&mut st.moves.seen).hint_text("12.345").desired_width(76.0).margin(egui::Margin::symmetric(S2 as i8, 5)));
        if !st.moves.seen.is_empty() && icon_btn(ui, theme::icon::X, "Limpar", None, true).clicked() {
            st.moves.seen.clear();
        }
    });
    let Some(v) = bits::parse(bits::Unit::Int, &st.moves.seen).filter(|v| *v > 0.0) else {
        ui.add_space(S1);
        let t = run.terms(s);
        let hits: Vec<String> = t.iter().take(4).map(|(_, n, a, b)| format!("{}{} ({} crít.)", bits::full(*a), if *n > 1 { format!(" ×{n}") } else { String::new() }, bits::full(*b))).collect();
        bits::note(ui, &format!("Cada acerto aqui: {}{}. Se no jogo saiu outro, digite acima e eu procuro o porquê.", hits.join(", "), if t.len() > 4 { "…" } else { "" }), FAINT);
        return;
    };
    ui.add_space(S1);
    match judge(run, s, v) {
        Verdict::Same { hit, crit } => bits::note(ui, &format!("Bate com o {}º acerto{}.", hit + 1, if crit { ", crítico" } else { ", sem crítico" }), CALM),
        Verdict::Piece { piece, on } => {
            let p = &run.pieces[piece as usize];
            let what = format!("{} ({})", p.label, bits::effect_name(w.lib, &p.effect));
            bits::note(ui, &if on { format!("Bate se {what} estiver valendo.") } else { format!("Bate se {what} não estiver valendo.") }, CALM);
            ui.add_space(S1);
            if pill_small(ui, if on { "Ligar" } else { "Desligar" }, Btn::Primary, true).clicked() {
                w.tweak(&p.id, |t| t.on = Some(on));
            }
        }
        Verdict::Off { by, crit } => {
            let kind = if crit { "crítico" } else { "normal" };
            bits::note(ui, &format!("Está {} do acerto {kind} mais perto, e nenhum bônus sozinho explica. Confira nível, cadeia, sorteios e o alvo (nível e resistência).", bits::gain(by)), SIGNAL);
        }
    }
}

#[derive(Debug, PartialEq)]
enum Verdict {
    /// Um acerto da conta dá este número.
    Same { hit: usize, crit: bool },
    /// Daria, com esta peça ligada (ou desligada).
    Piece { piece: u16, on: bool },
    /// Nada explica: quanto o número está longe do acerto mais próximo.
    Off { by: f64, crit: bool },
}

fn judge(run: &Run, s: &Shot, v: f64) -> Verdict {
    // O valor base da fonte tem erro de até um ponto, o que mexe na última casa.
    let slack = (v * 0.0006).max(1.0);
    let find = |t: &[(u32, u32, f64, f64)]| {
        t.iter().enumerate().flat_map(|(i, x)| [(i, false, x.2), (i, true, x.3)]).filter(|x| (x.2 - v).abs() <= slack).min_by(|a, b| (a.2 - v).abs().total_cmp(&(b.2 - v).abs())).map(|x| (x.0, x.1, (x.2 - v).abs()))
    };
    let now = run.terms(s);
    if let Some((hit, crit, _)) = find(&now) {
        return Verdict::Same { hit, crit };
    }
    let tries = run.idle(s).into_iter().map(|i| (i, true)).chain(s.pieces.iter().filter(|x| run.pieces[x.0 as usize].key.is_none()).map(|x| (x.0, false)));
    let best = tries.filter_map(|(i, on)| find(&run.terms_if(s, i, on)).map(|f| (f.2, i, on))).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, piece, on)) = best {
        return Verdict::Piece { piece, on };
    }
    let near = now.iter().flat_map(|x| [(false, x.2), (true, x.3)]).filter(|x| x.1 > 0.0).min_by(|a, b| (a.1 / v).ln().abs().total_cmp(&(b.1 / v).ln().abs()));
    near.map_or(Verdict::Off { by: 0.0, crit: false }, |(crit, x)| Verdict::Off { by: v / x - 1.0, crit })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tethys_calc::effect::{Effect, Trigger};
    use tethys_calc::formula::Stat;
    use tethys_calc::kit::{Buff, Curve, Dex, Hit, Kit, Move, Src};
    use tethys_calc::run::{Member, Team};

    fn run() -> Run {
        let hit = |rate, n, kinds| Hit { rates: vec![rate], n, flat: 0.0, element: 2, stat: Stat::Atk, kinds };
        let mv = |key: &str, hits| Move { key: key.into(), name: key.into(), group: Group::Skill, hits, kinds: Kinds::SKILL, sure: true, form: false };
        let mut e = Effect::new(Zone::Bonus, 40.0, "");
        e.on = Trigger::MANUAL;
        let kit = Kit {
            id: 1,
            element: 2,
            atk: Curve(vec![(90, 1000.0)]),
            base: vec![("8%".into(), 5.0), ("9%".into(), 150.0)],
            moves: vec![mv("e0", vec![hit(10_000, 1, Kinds::SKILL), hit(5000, 2, Kinds::BASIC)]), mv("e1", vec![hit(8000, 1, Kinds::SKILL)])],
            buffs: vec![Buff { id: "in1.0".into(), src: Src::Inherent(1), label: "Situação".into(), effect: e }],
            ..Default::default()
        };
        let mut dex = Dex::default();
        dex.kits.insert(1, Arc::new(kit));
        let m = Member { route: vec![("e0".into(), 2), ("e0".into(), 1)], ..Member::new(1) };
        Run::new(&dex, None, &Team { members: vec![m], ..Default::default() })
    }

    #[test]
    fn cada_vez_do_golpe_com_os_dois_pedacos() {
        let r = run();
        let u = uses(&r, 0, 0, "e0");
        assert_eq!(u.iter().map(|x| (x.shots.len(), x.times())).collect::<Vec<_>>(), [(2, 2), (2, 1)]);
        // Fora da rotação: uma vez, sem passo.
        let u = uses(&r, 0, 0, "e1");
        assert_eq!((u.len(), u[0].step), (1, None));
        assert!(uses(&r, 0, 0, "nada").is_empty());
    }

    #[test]
    fn numero_do_jogo() {
        let r = run();
        let s = &r.shots[0];
        let (_, _, a, b) = r.terms(s)[0];
        assert_eq!(judge(&r, s, a), Verdict::Same { hit: 0, crit: false });
        assert_eq!(judge(&r, s, b), Verdict::Same { hit: 0, crit: true });
        // 40% a mais: é o bônus de situação que ninguém ligou.
        let with = r.terms_if(s, r.idle(s)[0], true)[0].2;
        assert_eq!(judge(&r, s, with), Verdict::Piece { piece: r.idle(s)[0], on: true });
        assert!(matches!(judge(&r, s, a * 1.1), Verdict::Off { by, crit: false } if (by - 0.1).abs() < 0.01));
    }
}
