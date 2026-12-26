//! O painel da Vitrine. Cada opção diz na hora se vale para este formato e esta pessoa, e por quê.

use super::super::super::*;
use super::super::{bits, Work};
use super::card::{self, Format, Many, Show, FORMATS};
use super::pen::{self, Pen};
use super::save::{Done, Goal, Job, Place};
use super::{stage, Vitrine, LAP};
use crate::scene::{self, Screen};
use egui::{pos2, vec2, Align2, Id};
use std::cell::Cell;

const PACES: [(u16, &str); 5] = [(7, "14"), (5, "20"), (4, "25"), (3, "33"), (2, "50")];
const SIZES: [(u32, &str); 2] = [(10, "Até 10 MB"), (20, "Até 20 MB")];

/// O recado de quando algo termina: o que o botão diz, e a linha de baixo.
pub struct Word {
    /// Era a cópia, e não o arquivo?
    copy: bool,
    button: &'static str,
    note: String,
}

impl Word {
    pub fn of(d: Done, pace: u16) -> Word {
        let w = |copy, button, note| Word { copy, button, note };
        match d {
            Done::Copied => w(true, "Copiada", String::new()),
            Done::Saved => w(false, "Imagem salva", String::new()),
            Done::Gif([a, b], bytes) => w(false, "GIF salvo", format!("{a} × {b}, {} FPS, {} MB", (100.0 / pace as f32).round(), bits::dec(bytes as f64 / 1e6, 1))),
            Done::Failed(e) => w(false, "Tentar de novo", format!("Não saiu: {e}")),
        }
    }
}

/// O que muda entre o painel ao lado e o de tela estreita, onde se escolhe com o dedo.
#[derive(Clone, Copy)]
struct Fit {
    narrow: bool,
    w: f32,
    row: f32,
    seg: f32,
}

pub fn show(ui: &mut egui::Ui, v: &mut Vitrine, w: &Work, who: usize, f: Format, area: Rect, narrow: bool) {
    let m = if narrow { S4 } else { 20.0 };
    let fit = Fit { narrow, w: area.width() - 2.0 * m, row: if narrow { 44.0 } else { 28.0 }, seg: if narrow { 44.0 } else { 32.0 } };
    // As ações ficam sempre à vista; só as escolhas rolam.
    let foot_h = if narrow { 62.0 } else { 60.0 };
    let (body, foot) = area.split_top_bottom_at_y(area.bottom() - foot_h);
    ui.scope_builder(egui::UiBuilder::new().max_rect(body).scope_id(Id::unique("vitrine_panel")), |ui| {
        ui.shrink_clip_rect(body);
        super::super::scroll("vitrine_scroll").show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: m as i8, right: m as i8, top: S4 as i8, bottom: S3 as i8 }).show(ui, |ui| {
                ui.set_width(fit.w);
                ui.spacing_mut().item_spacing = vec2(S2, 0.0);
                ui.add_enabled_ui(!v.busy(), |ui| {
                    formats(ui, v, who, f, fit);
                    ui.add_space(S4);
                    pose(ui, v, w, who, f, fit);
                    ui.add_space(S4);
                    options(ui, v, who, f, fit);
                    ui.add_space(S4);
                    sign(ui, v, fit);
                });
                ui.add_space(S4);
                output(ui, v, w, who, fit);
            });
        });
    });
    let foot = Rect::from_min_max(pos2(foot.left() + m, foot.top() + S2), pos2(foot.right() - m, foot.bottom() - S3));
    ui.painter().hline(area.x_range().shrink(1.0), body.bottom(), Stroke::new(1.0, LINE));
    actions(ui, v, w, who, f, foot);
}

fn head(ui: &mut egui::Ui, text: &str) {
    ui.label(theme::title(text, FS_CONTROL));
    ui.add_space(S2);
}

// ---------------------------------------------------------------------------
// Formato
// ---------------------------------------------------------------------------

fn formats(ui: &mut egui::Ui, v: &mut Vitrine, who: usize, now: Format, fit: Fit) {
    head(ui, "Formato");
    const TH: f32 = 30.0;
    let n = v.card.faces.len();
    let names = ["Deitado", "Em pé", "Quadrado", if n == 2 { "Dupla" } else { "Trio" }];
    let ws: Vec<f32> = FORMATS.iter().zip(names).map(|(f, l)| (TH * f.size()[0] / f.size()[1]).max(ui.painter().layout_no_wrap(l.into(), bits::sans(FS_LABEL), TEXT).size().x) + 12.0).collect();
    let gap = ((fit.w - ws.iter().sum::<f32>()) / 3.0).max(2.0);
    let (r, _) = ui.allocate_exact_size(vec2(fit.w, 62.0), Sense::hover());
    let mut x = r.left();
    let mut go = None;
    let id = |i: usize| Id::unique(("vitrine_format", i));
    for (i, f) in FORMATS.iter().enumerate() {
        let b = Rect::from_min_size(pos2(x, r.top()), vec2(ws[i], r.height()));
        x = b.right() + gap;
        let on = *f == now;
        let off = *f == Format::Team && n < 2;
        let resp = ui.interact(b, id(i), if off { Sense::hover() } else { Sense::click() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, !off, on, names[i]));
        let hov = bits::wash(ui, &resp, b, on);
        let a = if off || !ui.is_enabled() { 0.4 } else { 1.0 };
        let k = TH / f.size()[1];
        let t = crate::assets::snap(ui.ctx(), Rect::from_min_size(pos2(b.center().x - f.size()[0] * k / 2.0, b.top() + 7.0), vec2(f.size()[0], f.size()[1]) * k));
        thumb(ui, v, who, *f, t, k, a);
        ui.painter().text(pos2(b.center().x, b.bottom() - 13.0), Align2::CENTER_CENTER, names[i], bits::sans(FS_LABEL), with_alpha(mix(MUTED, STAR, if on { 1.0 } else { hov }), a));
        if resp.clicked() && !on {
            go = Some(*f);
        }
        let step = bits::ruler_step(ui, &resp);
        if step != 0 {
            let all = if n < 2 { 3 } else { 4 };
            let to = (i as i32 + step).rem_euclid(all) as usize;
            ui.memory_mut(|m| m.request_focus(id(to)));
            go = Some(FORMATS[to]);
        }
        if off {
            action_tip(resp, "Só há uma pessoa no time", None);
        }
    }
    if let Some(f) = go {
        v.pick(f);
    }
}

/// O cartão de verdade, pequeno: a cena parada, o véu e o lugar de cada coisa.
fn thumb(ui: &egui::Ui, v: &Vitrine, who: usize, f: Format, r: Rect, k: f32, alpha: f32) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let wait = Cell::new(false);
    let pen = Pen { p: &p, o: r.min, k, alpha, mini: true, wait: &wait };
    let fr = v.goal(f, who);
    stage::back(&pen, &v.card, &fr);
    let first = FORMATS.iter().position(|x| *x == f).unwrap_or(0) as u8;
    for (_, t) in stage::takes(ui.ctx(), &v.card, &fr, r.min, k, 0.0, LAP, |i| Screen::Still(if f == Format::Team { 3 + i } else { first })) {
        scene::pose(&p, t, alpha);
    }
    let plan = v.plan(f);
    card::paint(&pen, &v.card, who, plan, &plan.at.map(|s| s.map(|s| (s, 1.0))), &Default::default());
    pen::round_off(ui.painter(), r, 3.0, BASE);
}

// ---------------------------------------------------------------------------
// Pose
// ---------------------------------------------------------------------------

fn pose(ui: &mut egui::Ui, v: &mut Vitrine, w: &Work, who: usize, f: Format, fit: Fit) {
    head(ui, "Pose");
    let id = v.card.faces[who].id;
    let alive = scene::living(id).is_some() || (f == Format::Team && v.card.faces.iter().any(|f| scene::living(f.id).is_some()));
    let ctx = ui.ctx().clone();
    let moved = v.view(f, who).1;
    ui.horizontal(|ui| {
        ui.set_height(fit.row.max(28.0));
        let playing = v.plays(&ctx) && alive;
        let (g, tip) = if playing { (theme::icon::PAUSE, "Pausar") } else { (theme::icon::PLAY, "Tocar") };
        let why = if alive { tip.to_owned() } else { format!("{} não tem cena animada publicada", w.name(id)) };
        if icon_btn(ui, g, &why, alive.then_some("Espaço"), alive).clicked() {
            v.toggle_play(&ctx);
        }
        let room = ui.available_width() - if moved { 36.0 } else { 0.0 };
        if scrub(ui, room, fit.row.max(28.0), &mut v.at, alive) {
            v.playing = Some(false);
        }
        if moved && icon_btn(ui, theme::icon::ROTATE, "Voltar ao enquadramento", None, true).clicked() {
            v.from = v.now.filter(|_| !w.reduced).map(|n| (n, w.now));
            v.look.views.remove(&super::Look::key(id, f));
        }
    });
    ui.add_space(S1);
    bits::note(ui, "Arraste a arte para enquadrar", MUTED);
}

/// O momento da volta, de 0 a 1.
fn scrub(ui: &mut egui::Ui, w: f32, h: f32, at: &mut f64, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), if on { Sense::click_and_drag() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::slider(on, *at, "Momento da animação"));
    let track = Rect::from_center_size(r.center(), vec2(r.width() - 16.0, 4.0));
    let mut hit = false;
    if let Some(p) = resp.interact_pointer_pos().filter(|_| on) {
        *at = ((p.x - track.left()) / track.width()).clamp(0.0, 0.999) as f64;
        hit = true;
    }
    let step = bits::ruler_step(ui, &resp);
    if step != 0 && on {
        *at = (*at + step as f64 * 0.02).rem_euclid(1.0);
        hit = true;
    }
    let a = if on && ui.is_enabled() { 1.0 } else { 0.4 };
    let hov = ui.ctx().animate_bool_with_time(resp.id, on && (resp.hovered() || resp.dragged()), crate::motion::QUICK);
    let x = track.left() + track.width() * *at as f32;
    let p = ui.painter();
    p.rect_filled(track, 2.0, with_alpha(LINE_STRONG, a));
    if on {
        p.rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), 2.0, with_alpha(STAR, a));
        p.circle_filled(pos2(x, track.center().y), 6.5 + hov, with_alpha(STAR, a));
    }
    hit
}

// ---------------------------------------------------------------------------
// O que mostrar
// ---------------------------------------------------------------------------

fn options(ui: &mut egui::Ui, v: &mut Vitrine, who: usize, f: Format, fit: Fit) {
    head(ui, "Mostrar");
    let face = &v.card.faces[who];
    let team = f == Format::Team;
    let show = &mut v.look.show;
    let ready = [Show::default(), Show::FEW, Show::ART];
    if let Some(i) = choice(ui, &Choice { id: "vitrine_set", labels: &["Tudo", "Resumo", "Só a arte"], sel: ready.iter().position(|r| r == show), width: Some(fit.w), height: fit.seg, ..Default::default() }) {
        *show = ready[i];
    }
    ui.add_space(S2);
    const NOT_TEAM: &str = "Não aparece no cartão do time";
    let many = |ui: &mut egui::Ui, title: &str, id: &str, labels: &[&str; 3], now: &mut Many, off: Option<&str>| {
        ui.horizontal(|ui| {
            ui.set_height(if fit.narrow { 44.0 } else { 30.0 });
            ui.label(RichText::new(title).size(FS_CONTROL).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let all = [Many::All, Many::Few, Many::None];
                let c = Choice { id, labels, sel: all.iter().position(|m| m == now), height: if fit.narrow { 44.0 } else { 28.0 }, size: FS_LABEL, off, ..Default::default() };
                if let Some(i) = choice(ui, &c) {
                    *now = all[i];
                }
            });
        });
        ui.add_space(S1);
    };
    many(ui, "Atributos", "vitrine_stats", &["Todos", "Dois", "Nenhum"], &mut show.stats, team.then_some(NOT_TEAM));
    many(ui, "Ecos", "vitrine_echoes", &["Sorteios", "Principal", "Nenhum"], &mut show.echoes, None);
    ui.add_space(S1);

    let none = v.card.total <= 0.0;
    let dmg = none.then(|| "A fonte ainda não publicou os golpes de ninguém deste time".to_owned());
    // O motivo depende das outras escolhas.
    let (stats, echoes, damage) = (v.look.show.stats, v.look.show.echoes, v.look.show.damage);
    let show = &mut v.look.show;
    let why = |k: usize| -> Option<String> {
        match k {
            0 => dmg.clone(),
            1 => dmg.clone().or((!damage).then(|| "Precisa do dano do time".into())),
            2 => (!team && face.weapon.is_none()).then(|| format!("{} está sem arma", face.name)),
            _ if team => Some(NOT_TEAM.into()),
            3 if stats == Many::None => Some("Precisa dos atributos".into()),
            3 if !face.stats.iter().any(|s| s.goal.is_some()) => Some("O guia desta build não traz metas".into()),
            5 if echoes == Many::None => Some("Precisa dos ecos".into()),
            5 if !face.gains() => Some(format!("Os ecos de {} ainda não rendem dano nesta conta", face.name)),
            _ => None,
        }
    };
    let gap = if fit.narrow { 28.0 } else { 18.0 };
    let cw = (fit.w - gap) / 2.0;
    let list: [(&str, &mut bool); 6] = [("Dano do time", &mut show.damage), ("Parte no dano", &mut show.share), ("Arma", &mut show.weapon), ("Metas", &mut show.goals), ("Sequência", &mut show.chain), ("Ganho do eco", &mut show.gain)];
    let (area, _) = ui.allocate_exact_size(vec2(fit.w, 3.0 * fit.row), Sense::hover());
    for (i, (name, on)) in list.into_iter().enumerate() {
        let r = Rect::from_min_size(area.min + vec2((i % 2) as f32 * (cw + gap), (i / 2) as f32 * fit.row), vec2(cw, fit.row));
        toggle(ui, r, name, on, why(i));
    }
}

/// Nome e interruptor numa linha só, toda ela clicável.
fn toggle(ui: &egui::Ui, r: Rect, name: &str, on: &mut bool, off: Option<String>) {
    let live = off.is_none() && ui.is_enabled();
    let resp = ui.interact(r, Id::unique(("vitrine_toggle", name)), if live { Sense::click() } else { Sense::hover() });
    let shown = *on && off.is_none();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, live, shown, name));
    let a = if live { 1.0 } else { 0.4 };
    let hov = ui.ctx().animate_bool_with_time(resp.id, live && resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), shown, 0.15);
    text_elided(ui.painter(), pos2(r.left(), r.center().y - 8.5), name, bits::sans(FS_CONTROL), with_alpha(mix(TEXT, STAR, hov), a), r.width() - 40.0);
    paint_switch(ui.painter(), Rect::from_min_size(pos2(r.right() - 32.0, r.center().y - 9.0), vec2(32.0, 18.0)), k, a);
    crate::motion::focus_ring(ui, &resp, r.expand2(vec2(4.0, -2.0)), R_CONTROL);
    if resp.clicked() {
        *on = !*on;
    }
    if let Some(why) = off {
        action_tip(resp, &why, None);
    }
}

fn sign(ui: &mut egui::Ui, v: &mut Vitrine, fit: Fit) {
    head(ui, "Assinatura");
    ui.horizontal(|ui| {
        let w = (fit.w - S2) / 2.0;
        let pad = egui::Margin::symmetric(S2 as i8, if fit.narrow { 13 } else { 7 });
        let edit = |ui: &mut egui::Ui, s: &mut String, hint: &str, max: usize, label: &str| {
            let r = ui.add(egui::TextEdit::singleline(s).id(Id::unique(("vitrine_sign", max))).hint_text(hint).char_limit(max).margin(pad).desired_width(w));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
            r
        };
        edit(ui, &mut v.look.sign, "Nome no jogo", 16, "Nome no jogo");
        if edit(ui, &mut v.look.id, "ID, 9 números", 9, "ID no jogo").changed() {
            v.look.id.retain(|c| c.is_ascii_digit());
        }
    });
}

// ---------------------------------------------------------------------------
// Saída
// ---------------------------------------------------------------------------

fn output(ui: &mut egui::Ui, v: &mut Vitrine, w: &Work, who: usize, fit: Fit) {
    let ctx = ui.ctx().clone();
    let busy = v.busy();
    let secs = stage::period(&ctx, &v.card.faces[who]);
    let frozen = secs.is_none().then(|| if scene::living(v.card.faces[who].id).is_some() { "A cena ainda está chegando".to_owned() } else { format!("{} não tem cena animada publicada, só imagem", w.name(v.card.faces[who].id)) });
    if frozen.is_some() && scene::living(v.card.faces[who].id).is_none() {
        v.look.gif = false;
    }
    ui.add_enabled_ui(!busy, |ui| {
        let off = if busy { Some("Gravando") } else { None };
        // Sem cena não há o que mexer: o GIF fica desligado, com o motivo.
        let off = off.or(frozen.as_deref().filter(|_| !v.look.gif));
        if let Some(i) = choice(ui, &Choice { id: "vitrine_kind", labels: &["Imagem", "GIF"], sel: Some(v.look.gif as usize), width: Some(fit.w), height: fit.seg, off, ..Default::default() }) {
            v.look.gif = i == 1;
            v.word = None;
        }
        if !v.look.gif {
            return;
        }
        ui.add_space(S2);
        let off = busy.then_some("Gravando");
        if let Some(i) = choice(ui, &Choice { id: "vitrine_mb", labels: &SIZES.map(|s| s.1), sel: SIZES.iter().position(|s| s.0 == v.look.mb), width: Some(fit.w), height: fit.seg, off, ..Default::default() }) {
            v.look.mb = SIZES[i].0;
        }
        ui.add_space(S2);
        ui.horizontal(|ui| {
            ui.label(RichText::new("FPS").size(FS_CONTROL).color(TEXT));
            ui.add_space(S1);
            let width = ui.available_width();
            if let Some(i) = choice(ui, &Choice { id: "vitrine_fps", labels: &PACES.map(|p| p.1), sel: PACES.iter().position(|p| p.0 == v.look.pace), width: Some(width), height: if fit.narrow { 44.0 } else { 28.0 }, size: FS_LABEL, off }) {
                v.look.pace = PACES[i].0;
            }
        });
    });
    let word = v.word.as_ref().filter(|x| x.1 > w.now || !x.0.note.is_empty()).map(|x| x.0.note.clone()).filter(|n| !n.is_empty());
    let text = match (&v.job, word) {
        (Some(j), _) if j.is_gif() => format!("Gravando, {}%. Esc cancela", (j.progress * 100.0).round()),
        (_, Some(n)) => n,
        _ if v.look.gif => format!("{} quadros. Mais FPS, imagem menor", (secs.unwrap_or(LAP) * 100.0 / v.look.pace as f32).round()),
        _ => return,
    };
    ui.add_space(S2);
    bits::note(ui, &text, MUTED);
}

fn actions(ui: &mut egui::Ui, v: &mut Vitrine, w: &Work, who: usize, f: Format, r: Rect) {
    let ctx = ui.ctx().clone();
    let word = v.word.as_ref().filter(|x| x.1 > w.now).map(|x| (x.0.copy, x.0.button));
    if let Some((_, until)) = &v.word {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((until - w.now).clamp(0.01, 5.0)));
    }
    let split = r.left() + (r.width() - S2) * 0.575;
    let (a, b) = (Rect::from_min_max(r.min, pos2(split, r.bottom())), Rect::from_min_max(pos2(split + S2, r.top()), r.max));
    let gif = v.look.gif;
    let busy = v.busy();
    let working = v.job.is_some();
    let text = match word {
        _ if busy => "Cancelar",
        Some((false, t)) => t,
        _ if gif => "Salvar GIF",
        _ => "Salvar imagem",
    };
    let ready = !gif || stage::period(&ctx, &v.card.faces[who]).is_some();
    let on = busy || (!working && ready);
    let progress = v.job.as_ref().filter(|j| j.is_gif()).map(|j| j.progress);
    if big(ui, a, "vitrine_save", "", text, !busy, on, progress).clicked() {
        if busy {
            v.cancel();
        } else {
            v.word = None;
            let s = v.subject(&ctx, f, who);
            let (title, kind, ext) = if gif { ("Salvar o GIF da Vitrine", "GIF", "gif") } else { ("Salvar a imagem da Vitrine", "Imagem PNG", "png") };
            if let Some(place) = Place::ask(s.file(ext), title, kind, ext) {
                v.job = Some(if gif { Job::gif(s, place, v.look.mb, v.look.pace) } else { Job::photo(s, Goal::File(place)) });
            }
        }
    }
    let text = match word {
        Some((true, t)) => t,
        _ => "Copiar",
    };
    let resp = big(ui, b, "vitrine_copy", theme::icon::COPY, text, false, !gif && !working, None);
    let chord = !gif && !working && !ctx.text_edit_focused() && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
    if resp.clicked() || chord {
        v.word = None;
        v.job = Some(Job::photo(v.subject(&ctx, f, who), Goal::Copy));
    }
    if gif {
        action_tip(resp, "Só dá para copiar imagem parada", None);
    } else {
        action_tip(resp, "Copia a imagem", Some("Ctrl+C"));
    }
}

/// Botão que enche `r`. Gravando, a barra do que já foi corre no pé dele.
#[allow(clippy::too_many_arguments)]
fn big(ui: &egui::Ui, r: Rect, id: &str, glyph: &str, text: &str, primary: bool, on: bool, progress: Option<f32>) -> Response {
    let resp = ui.interact(r, Id::unique(id), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, text));
    let hov = ui.ctx().animate_bool_with_time(resp.id, on && resp.hovered(), crate::motion::QUICK);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), on && resp.is_pointer_button_down_on(), crate::motion::PRESS);
    let at = Rect::from_center_size(r.center(), r.size() * (1.0 - 0.02 * press));
    let primary = primary && on;
    let (fill, line, ink) = if primary { (mix(with_alpha(STAR, 0.9), STAR, hov), Stroke::NONE, ON_SKY) } else { (with_alpha(STAR, 0.03 + 0.06 * hov), Stroke::new(1.0, mix(LINE_STRONG, MUTED, hov)), if on { mix(TEXT, STAR, hov) } else { with_alpha(TEXT, 0.4) }) };
    let p = ui.painter();
    p.rect(at, at.height() / 2.0, fill, line, egui::StrokeKind::Inside);
    let font = if primary { bits::bold(FS_CONTROL) } else { bits::sans(FS_CONTROL) };
    let g = p.layout_no_wrap(text.to_owned(), font, ink);
    let lead = if glyph.is_empty() { 0.0 } else { 23.0 };
    let x = at.center().x - (g.size().x + lead) / 2.0;
    if lead > 0.0 {
        theme::paint_icon(p, pos2(x + 7.5, at.center().y), glyph, 15.0, ink);
    }
    p.galley(pos2(x + lead, at.center().y - g.size().y / 2.0), g, ink);
    if let Some(k) = progress {
        let t = Rect::from_min_size(pos2(at.left() + at.height() / 2.0, at.bottom() - 5.0), vec2(at.width() - at.height(), 2.0));
        p.rect_filled(t, 1.0, LINE_STRONG);
        p.rect_filled(Rect::from_min_size(t.min, vec2(t.width() * k.clamp(0.0, 1.0), 2.0)), 1.0, STAR);
    }
    crate::motion::focus_ring(ui, &resp, r, (r.height() / 2.0) as u8);
    resp
}
