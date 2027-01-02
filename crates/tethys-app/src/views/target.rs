//! Rotação alvo ([`tethys_sync::target`]): a sequência que o overlay mostra passo a passo no jogo.
//! Vem de uma luta (ou de uma volta) do Histórico ou é montada aqui, comando por comando.

use super::overlay::{keycap, node, skill_icon};
use super::runs::{secs, who};
use super::*;
use crate::app::Ctx;
use egui::{pos2, vec2, Align2, FontId};
use std::path::{Path, PathBuf};
use tethys_input::input;
use tethys_sync::overlay::{pad_name, vk_name, Cmd, Config, Device};
use tethys_sync::run::slot_of;
use tethys_sync::series::HOLD_MS;
use tethys_sync::target::{Step, Target, Targets, MAX_MS, MAX_STEPS};
use tethys_sync::text::holds;

/// O que dá para pôr numa rotação.
const PALETTE: [Cmd; 8] = [Cmd::Slot1, Cmd::Slot2, Cmd::Slot3, Cmd::Attack, Cmd::Resonance, Cmd::Liberation, Cmd::Echo, Cmd::Break];
const CELL: Vec2 = vec2(74.0, 98.0);

#[derive(Default)]
pub struct TargetState {
    loaded: Option<PathBuf>,
    pub all: Targets,
    /// O passo aberto para mexer.
    sel: Option<usize>,
    /// O último alvo apagado, para desfazer.
    undo: Option<Target>,
    error: Option<String>,
}

/// O que a aba pede para a tela do overlay fazer.
pub enum Want {
    InGame(bool),
    Team([u32; 3]),
    History,
}

impl TargetState {
    pub fn load(&mut self, dir: &Path) {
        if self.loaded.as_deref() != Some(dir) {
            self.all = Targets::load(dir);
            self.loaded = Some(dir.to_path_buf());
        }
    }

    /// Relê do disco na próxima vez (o histórico acabou de pôr um alvo lá).
    pub fn forget(&mut self) {
        self.loaded = None;
        self.sel = None;
    }

    fn save(&mut self, dir: &Path) {
        self.error = self.all.save(dir).err().map(|e| format!("Não deu para guardar o alvo: {e:#}."));
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TargetState, lib: &Library, c: &Config, team: [u32; 3], dir: &Path) -> Option<Want> {
    st.load(dir);
    let was = st.all.clone();
    let mut want = None;
    if let Some(e) = &st.error {
        ui.label(RichText::new(e).color(LAMENT).size(FS_LABEL));
        ui.add_space(S2);
    }
    let fresh = |st: &mut TargetState| {
        let n = st.all.list.len() + 1;
        if st.all.add(Target { name: format!("Rotação {n}"), team, slot: Some(0), repeat: true, steps: Vec::new() }) {
            st.sel = None;
        } else {
            st.error = Some("Já são 50 rotações: apague uma antes de criar outra.".into());
        }
    };
    // As rotações guardadas, uma ao lado da outra; a clara é a que vai para o jogo.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for (i, t) in was.list.iter().enumerate() {
            let on = i == st.all.active;
            let name = if t.name.is_empty() { "Sem nome" } else { &t.name };
            if pill(ui, name, if on { Btn::Primary } else { Btn::Ghost }, true).clicked() && !on {
                (st.all.active, st.sel) = (i, None);
            }
        }
        if !was.list.is_empty() && pill(ui, &format!("{} Montar do zero", theme::icon::PLUS), Btn::Ghost, true).clicked() {
            fresh(st);
        }
        if st.undo.is_some() && pill(ui, "Desfazer a exclusão", Btn::Ghost, true).clicked() {
            if let Some(t) = st.undo.take() {
                st.all.add(t);
            }
        }
    });
    if was.list.is_empty() {
        ui.add_space(S2);
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_state(ui, "Nenhuma rotação alvo", "O overlay mostra o próximo comando antes de você apertar e marca o que atrasou ou foi pulado. Use uma luta boa do Histórico como alvo ou monte a sequência.");
            ui.add_space(S3);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(S2, S2);
                if pill(ui, "Escolher no Histórico", Btn::Primary, true).clicked() {
                    want = Some(Want::History);
                }
                if pill(ui, &format!("{} Montar do zero", theme::icon::PLUS), Btn::Ghost, true).clicked() {
                    fresh(st);
                }
            });
        });
    } else if st.all.active < st.all.list.len() {
        ui.add_space(S4);
        editor(ui, cx, st, lib, c, team, &mut want);
    }
    if st.all != was {
        st.save(dir);
        // Sem nenhum alvo, a faixa some do jogo.
        if st.all.list.is_empty() && c.guide {
            want = Some(Want::InGame(false));
        }
        // E o primeiro já liga ela.
        if was.list.is_empty() && !st.all.list.is_empty() && !c.guide {
            want = Some(Want::InGame(true));
        }
    }
    want
}

fn editor(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut TargetState, lib: &Library, c: &Config, team: [u32; 3], want: &mut Option<Want>) {
    let i = st.all.active;
    let mut delete = false;
    {
        let t = &mut st.all.list[i];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S3, S2);
            ui.add(egui::TextEdit::singleline(&mut t.name).hint_text("Nome da rotação").font(FontId::new(FS_PANEL_TITLE, theme::strong())).char_limit(60).desired_width(280.0));
            let mut on = c.guide;
            together(ui, 170.0);
            if switch(ui, &mut on) {
                *want = Some(Want::InGame(on));
            }
            ui.label(RichText::new("Mostrar no jogo").color(STAR).size(FS_CONTROL));
            together(ui, 220.0);
            switch(ui, &mut t.repeat);
            ui.label(RichText::new("Repetir do começo no fim").color(STAR).size(FS_CONTROL));
            delete = pill(ui, "Excluir", Btn::Ghost, true).clicked();
        });
        ui.add_space(S2);
        let names = (0..3u8).filter(|n| t.team[*n as usize] != 0).map(|n| who(lib, &t.team, &Default::default(), Some(n)).0).collect::<Vec<_>>().join(", ");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S3, S2);
            let about = "Esquivar, pular e andar não contam como erro.";
            if t.team == team || names.is_empty() {
                ui.label(RichText::new(about).color(MUTED).size(FS_LABEL));
            } else {
                // Os ícones do overlay são os do time em campo: com outro time eles enganam.
                ui.label(RichText::new(format!("Esta rotação é de {names}, e o time em campo é outro.")).color(LAMENT).size(FS_LABEL));
                if pill(ui, "Pôr este time em campo", Btn::Ghost, true).clicked() {
                    *want = Some(Want::Team(t.team));
                }
                if team != [0; 3] && pill(ui, "Usar com o time atual", Btn::Ghost, true).clicked() {
                    t.team = team;
                }
            }
        });
    }
    ui.add_space(S3);
    let mut sel = st.sel.filter(|k| *k < st.all.list[i].steps.len());
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let t = &mut st.all.list[i];
        if t.steps.is_empty() {
            ui.label(RichText::new("Clique nos comandos abaixo, na ordem em que quer apertar.").color(MUTED));
        } else {
            sequence(ui, cx, lib, c, t, &mut sel);
        }
        ui.add_space(S3);
        if let Some(k) = sel {
            step_bar(ui, t, k, &mut sel);
            if let (Some(s), Some(Some(n))) = (t.steps.get(k), t.slots().get(k)) {
                ui.add_space(S1);
                ui.scope(|ui| held_says(ui, cx, t.team[*n as usize], s.cmd));
            }
            ui.add_space(S3);
        }
        palette(ui, cx, lib, t, &mut sel);
    });
    st.sel = sel;
    if delete {
        st.undo = Some(st.all.list.remove(i));
        st.all.active = i.min(st.all.list.len().saturating_sub(1));
        st.sel = None;
    }
}

fn key_text(c: &Config, cmd: Cmd) -> &'static str {
    if c.device == Device::Gamepad {
        c.pad.get(cmd).map_or("", |b| pad_name(b, c.pad_labels))
    } else {
        vk_name(c.binds.get(cmd))
    }
}

/// O desenho de um comando: o retrato de quem entra, a habilidade de quem está em campo ou o ícone.
#[allow(clippy::too_many_arguments)]
fn face(ui: &egui::Ui, cx: &Ctx, lib: &Library, team: &[u32; 3], cmd: Cmd, slot: Option<u8>, at: egui::Pos2, r: f32) {
    let (_, color, icon) = who(lib, team, &Default::default(), slot_of(cmd).or(slot));
    let p = ui.painter();
    let def = input::def(cmd);
    if def.switch.is_some() {
        p.circle_filled(at, r, CONTROL);
        if icon.is_none() {
            theme::paint_icon(p, at, theme::icon::USER_ROUND, r, MUTED);
        }
        avatar(ui, cx.store, Rect::from_center_size(at, Vec2::splat(2.0 * r)), icon.as_deref(), color);
        return;
    }
    let uri = slot.and_then(|n| lib.resonator(team[n as usize])).and_then(|x| skill_icon(cx, x, def.skill?));
    match uri {
        Some(u) => node(p, at, r, color, Some(&u)),
        None => {
            p.circle_filled(at, r, mix(CONTROL, color, 0.2));
            theme::paint_icon(p, at, def.icon.unwrap_or(theme::icon::SWORDS), r, TEXT);
        }
    }
}

fn sequence(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, c: &Config, t: &Target, sel: &mut Option<usize>) {
    let slots = t.slots();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S1, S2);
        for (k, s) in t.steps.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(CELL, Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let on = *sel == Some(k);
            let p = ui.painter().clone();
            p.rect_filled(r, R_CONTROL, if on { ACTIVE } else { with_alpha(STAR, 0.05 * hov) });
            let at = pos2(r.center().x, r.top() + 30.0);
            face(ui, cx, lib, &t.team, s.cmd, slots[k], at, 19.0);
            let more = if s.hold > 0 { format!("segure {}", secs(s.hold)) } else if s.n > 1 { format!("×{}", s.n) } else { String::new() };
            if !more.is_empty() {
                keycap(&p, at + if s.hold > 0 { vec2(0.0, -20.0) } else { vec2(18.0, -18.0) }, &more, 9.0, BASE, STAR);
            }
            let key = key_text(c, s.cmd);
            if !key.is_empty() {
                keycap(&p, pos2(r.center().x, r.top() + 62.0), key, 10.0, with_alpha(BASE, 0.78), STAR);
            }
            if s.gap > 0 {
                p.text(pos2(r.center().x, r.bottom() - 11.0), Align2::CENTER_CENTER, secs(s.gap), FontId::proportional(FS_LABEL - 1.0), FAINT);
            }
            crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let clicked = resp.clicked();
            action_tip(resp, input::def(s.cmd).name, None);
            if clicked {
                *sel = if on { None } else { Some(k) };
            }
        }
    });
}

/// O que dá para mudar no passo escolhido.
fn step_bar(ui: &mut egui::Ui, t: &mut Target, k: usize, sel: &mut Option<usize>) {
    let n = t.steps.len();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        ui.label(RichText::new(format!("Passo {} · {}", k + 1, input::def(t.steps[k].cmd).name)).color(STAR).size(FS_CONTROL));
        if pill(ui, &format!("{} Antes", theme::icon::ARROW_LEFT), Btn::Ghost, k > 0).clicked() {
            t.steps.swap(k, k - 1);
            *sel = Some(k - 1);
        }
        if pill(ui, &format!("{} Depois", theme::icon::ARROW_RIGHT), Btn::Ghost, k + 1 < n).clicked() {
            t.steps.swap(k, k + 1);
            *sel = Some(k + 1);
        }
        // Trocou de lugar: os outros controles valem no próximo quadro, já no passo certo.
        if *sel != Some(k) {
            return;
        }
        let s = &mut t.steps[k];
        if slot_of(s.cmd).is_none() {
            if s.cmd == Cmd::Attack && s.hold == 0 {
                ui.label(RichText::new("Toques").color(MUTED).size(FS_LABEL));
                ui.add(egui::DragValue::new(&mut s.n).range(1..=20));
            }
            let mut on = s.hold > 0;
            together(ui, 180.0);
            if switch(ui, &mut on) {
                (s.n, s.hold) = (1, if on { HOLD_MS as u32 } else { 0 });
            }
            ui.label(RichText::new("Segurar").color(MUTED).size(FS_LABEL));
            if s.hold > 0 {
                let mut hold = s.hold as f32 / 1_000.0;
                let least = HOLD_MS as f32 / 1_000.0;
                let r = ui.add(seconds(&mut hold, least..=MAX_MS as f32 / 1_000.0, ""));
                if action_tip(r, "O passo só vale depois de segurar por esse tempo. Soltou antes, conta como solto cedo.", None).changed() {
                    s.hold = (hold * 1_000.0).round() as u32;
                }
            }
        }
        together(ui, 240.0);
        ui.label(RichText::new("Tempo depois do anterior").color(MUTED).size(FS_LABEL));
        let mut gap = s.gap as f32 / 1_000.0;
        let r = ui.add(seconds(&mut gap, 0.0..=MAX_MS as f32 / 1_000.0, "sem tempo"));
        if action_tip(r, "Passou bem disso, o passo conta como atrasado. Em zero, o tempo não é cobrado.", None).changed() {
            s.gap = (gap * 1_000.0).round() as u32;
        }
        if pill(ui, &format!("{} Tirar", theme::icon::X), Btn::Ghost, true).clicked() {
            t.steps.remove(k);
            *sel = k.checked_sub(1).filter(|_| !t.steps.is_empty());
        }
    });
}

/// Numa linha que quebra, passa já para a de baixo o que não cabe inteiro (a chave e o nome dela).
fn together(ui: &mut egui::Ui, w: f32) {
    if ui.available_size_before_wrap().x < w {
        ui.end_row();
    }
}

/// Campo de segundos ("0,45 s"). `zero`: o que dizer no zero.
fn seconds<'a>(v: &'a mut f32, range: std::ops::RangeInclusive<f32>, zero: &'static str) -> egui::DragValue<'a> {
    egui::DragValue::new(v)
        .range(range)
        .speed(0.05)
        .max_decimals(2)
        .custom_formatter(move |v, _| if v == 0.0 { zero.into() } else { format!("{v:.2} s").replace('.', ",") })
        .custom_parser(|t| t.replace(',', ".").trim_end_matches([' ', 's']).parse().ok())
}

/// O que o jogo diz de segurar este comando com quem está em campo: em vários Resonators é outra
/// ação. Sem frase nenhuma, não diz nada (o texto pode só não contar).
fn held_says(ui: &mut egui::Ui, cx: &Ctx, id: u32, cmd: Cmd) {
    let Some(d) = cx.store.detail(id) else { return };
    let mut says: Vec<String> = Vec::new();
    for s in d.skills.iter().flat_map(|s| holds(&s.description, cmd)) {
        if !says.contains(&s) {
            says.push(s);
        }
    }
    if says.is_empty() {
        return;
    }
    // Alguns têm uma frase por forma ou por fase: aberta só a primeira.
    let key = ui.scope_id().with(("segurar", id, cmd as usize));
    let open = ui.data(|m| m.get_temp::<bool>(key)).unwrap_or(false);
    ui.spacing_mut().item_spacing.y = S1;
    ui.label(RichText::new("Segurando, no texto do jogo:").color(TEXT).size(FS_LABEL));
    for s in says.iter().take(if open { says.len() } else { 1 }) {
        ui.add(egui::Label::new(RichText::new(s).color(MUTED).size(FS_LABEL)).wrap());
    }
    if says.len() > 1 && pill(ui, &if open { "Mostrar menos".to_owned() } else { format!("Ver mais {}", says.len() - 1) }, Btn::Ghost, true).clicked() {
        ui.data_mut(|m| m.insert_temp(key, !open));
    }
}

/// Os comandos para pôr depois do passo escolhido (ou no fim).
fn palette(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, t: &mut Target, sel: &mut Option<usize>) {
    let at = sel.map_or(t.steps.len(), |k| k + 1);
    let slot = at.checked_sub(1).and_then(|k| t.slots()[k]).or(t.slot);
    ui.label(RichText::new(if sel.is_some() { "Pôr depois do passo escolhido" } else { "Pôr no fim" }).color(MUTED).size(FS_LABEL));
    ui.add_space(S1);
    let mut add = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for cmd in PALETTE {
            let name = match slot_of(cmd) {
                Some(n) => who(lib, &t.team, &Default::default(), Some(n)).0,
                None => input::def(cmd).tap.unwrap_or_default().to_owned(),
            };
            let g = ui.painter().layout_no_wrap(name, FontId::proportional(FS_CONTROL), TEXT);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 36.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            ui.painter().rect(r, 18.0, with_alpha(STAR, 0.03 + 0.06 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
            face(ui, cx, lib, &t.team, cmd, slot, pos2(r.left() + 18.0, r.center().y), 13.0);
            ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, TEXT);
            crate::motion::focus_ring(ui, &resp, r, 18);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                add = Some(cmd);
            }
        }
    });
    let Some(cmd) = add else { return };
    // Ataque depois de ataque é mais um toque; trocar para quem já está em campo não é passo.
    let n = t.steps.len();
    match at.checked_sub(1).and_then(|k| t.steps.get_mut(k)) {
        Some(s) if cmd == Cmd::Attack && s.cmd == cmd && s.hold == 0 && s.n < 20 => s.n += 1,
        _ if slot_of(cmd).is_some() && slot_of(cmd) == slot && n > 0 => {}
        _ if n < MAX_STEPS => {
            // A primeira troca diz quem abre a rotação.
            if t.steps.is_empty() && slot_of(cmd).is_some() {
                t.slot = None;
            }
            t.steps.insert(at, Step::new(cmd));
            if sel.is_some() {
                *sel = Some(at);
            }
        }
        _ => {}
    }
}
