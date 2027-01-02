//! Vitrine: a build aberta na Oficina como um cartão para guardar ou mandar, em imagem ou GIF.
//!
//! - [`data`]: o que o cartão diz, lido da conta.
//! - [`card`]: o arranjo (que se refaz a cada escolha) e a pintura.
//! - [`pen`]: medir e pintar em unidades do cartão, em qualquer tamanho.
//! - [`stage`]: a cena viva de cada pessoa atrás do texto.
//! - [`panel`]: formato, pose, o que mostrar, assinatura e saída.
//! - [`save`]: o arquivo.
//!
//! A tela, as miniaturas e o arquivo passam pelo mesmo código: o que se vê é o que sai.

mod card;
mod data;
mod panel;
mod pen;
mod save;
mod stage;

use super::super::*;
use super::{bits, CalcState, Work};
use crate::app::Ctx;
use crate::motion::{ease_out, TRAVEL};
use crate::scene::{self, Screen};
use card::{Format, Plan, Show, Sign, Spot, View, BLOCKS, FORMATS};
use data::Card;
use egui::{pos2, vec2, Id};
use pen::Pen;
use serde::{Deserialize, Serialize};
use stage::Frame;
use std::cell::Cell;
use std::collections::BTreeMap;

const KEY: &str = "vitrine";
/// Largura do painel, e a partir de que largura de tela ele fica ao lado do cartão.
const PANEL_W: f32 = 314.0;
const WIDE: f32 = 760.0;
/// Um bloco indo para o lugar novo, um que entrou, e a pessoa de antes sumindo (s).
const SLIDE: f32 = 0.26;
const ENTER: f32 = 0.2;
const LEAVE: f32 = 0.24;
/// A mudança de formato: o texto volta quando a câmera está quase no lugar.
const TEXT_IN: f64 = 0.24;
/// Sem cena, o que "uma volta" quer dizer para o relógio.
const LAP: f32 = 6.0;
const ZOOM: std::ops::RangeInclusive<f32> = 0.8..=4.0;

/// O que a pessoa escolheu, guardado na conta dela.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Look {
    /// `None` = ainda não escolheu: em pé no celular, deitado no resto.
    format: Option<Format>,
    show: Show,
    gif: bool,
    mb: u32,
    /// Centésimos de segundo por quadro do GIF.
    pace: u16,
    sign: String,
    id: String,
    /// Enquadramentos arrastados à mão: "1311.Tall", ou "Team".
    views: BTreeMap<String, View>,
}

impl Default for Look {
    fn default() -> Self {
        Look { format: None, show: Show::default(), gif: false, mb: 20, pace: 5, sign: String::new(), id: String::new(), views: BTreeMap::new() }
    }
}

impl Look {
    fn key(id: u32, f: Format) -> String {
        if f == Format::Team { "Team".into() } else { format!("{id}.{f:?}") }
    }
}

/// Um bloco e a viagem dele.
#[derive(Clone, Copy)]
struct Slide {
    from: Spot,
    to: Spot,
    t0: f64,
    born: f64,
}

#[derive(Default)]
pub struct Vitrine {
    look: Look,
    saved: Look,
    loaded: bool,
    card: Card,
    /// Um arranjo por formato, e do que eles foram feitos.
    plans: Vec<Plan>,
    made_of: Option<(usize, Show)>,
    slides: [Option<Slide>; BLOCKS],
    /// Formato e pessoa à vista no último quadro.
    seen: Option<(Format, u32)>,
    /// O formato de uma pessoa só que estava em uso antes do time.
    solo: Option<Format>,
    now: Option<Frame>,
    /// De onde a câmera vem, e desde quando.
    from: Option<(Frame, f64)>,
    text_t0: f64,
    /// Quem acabou de sair: índice no cartão, enquadramento e desde quando.
    leaving: Option<(usize, Frame, f64)>,
    /// Onde a volta está (0–1).
    at: f64,
    /// `None` = tocando, se a pessoa não pediu menos movimento.
    playing: Option<bool>,
    job: Option<save::Job>,
    /// Recado de quando algo termina: o texto e até quando.
    word: Option<(panel::Word, f64)>,
    nr: u64,
}

impl Vitrine {
    pub fn busy(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.is_gif())
    }
    /// Esc para a gravação. Devolve se havia uma.
    pub fn cancel(&mut self) -> bool {
        let on = self.busy();
        if on {
            self.job = None;
        }
        on
    }
    pub fn toggle_play(&mut self, ctx: &egui::Context) {
        self.playing = Some(!self.plays(ctx));
    }
    fn plays(&self, ctx: &egui::Context) -> bool {
        self.playing.unwrap_or(!theme::reduced(ctx))
    }

    fn format(&self, narrow: bool) -> Format {
        let one = if narrow { Format::Tall } else { Format::Wide };
        match self.look.format.unwrap_or(one) {
            Format::Team if self.card.faces.len() < 2 => self.solo.unwrap_or(one),
            f => f,
        }
    }
    fn pick(&mut self, f: Format) {
        if f != Format::Team {
            self.solo = Some(f);
        }
        self.look.format = Some(f);
    }
    /// Mostra outra pessoa. No cartão do time, vai para o dela.
    pub fn person(&mut self, narrow: bool) {
        if self.format(narrow) == Format::Team {
            self.pick(self.solo.unwrap_or(if narrow { Format::Tall } else { Format::Wide }));
        }
    }
    pub fn is_team(&self, narrow: bool) -> bool {
        self.format(narrow) == Format::Team
    }

    fn plan(&self, f: Format) -> &Plan {
        &self.plans[FORMATS.iter().position(|x| *x == f).unwrap_or(0)]
    }
    /// O enquadramento de `f` para a pessoa `who`: o arrastado à mão, ou o que o arranjo pede.
    fn view(&self, f: Format, who: usize) -> (View, bool) {
        let id = self.card.faces[who].id;
        match self.look.views.get(&Look::key(id, f)) {
            Some(v) => (*v, true),
            None => (card::camera(id, self.plan(f)), false),
        }
    }
    fn goal(&self, f: Format, who: usize) -> Frame {
        Frame::new(f, who, self.card.faces.len(), self.view(f, who).0, self.view(Format::Team, who).0)
    }

    /// Onde cada bloco está agora.
    fn slide(&mut self, plan: &Plan, now: f64, jump: bool) -> ([Option<(Spot, f32)>; BLOCKS], bool) {
        let mut moving = false;
        let at = std::array::from_fn(|i| {
            let Some(to) = plan.at[i] else {
                self.slides[i] = None;
                return None;
            };
            let old = if jump { f64::MIN } else { now };
            let s = self.slides[i].get_or_insert(Slide { from: to, to, t0: f64::MIN, born: old });
            if jump {
                *s = Slide { from: to, to, t0: f64::MIN, born: f64::MIN };
            } else if s.to != to {
                *s = Slide { from: s.at(now), to, t0: now, born: s.born };
            }
            let a = ((now - s.born) / ENTER as f64).clamp(0.0, 1.0) as f32;
            moving |= a < 1.0 || now - s.t0 < SLIDE as f64;
            Some((s.at(now), a))
        });
        (at, moving)
    }
}

impl Slide {
    fn at(&self, now: f64) -> Spot {
        let e = ease_out(((now - self.t0) / SLIDE as f64).clamp(0.0, 1.0) as f32);
        Spot { x: egui::lerp(self.from.x..=self.to.x, e), y: egui::lerp(self.from.y..=self.to.y, e), ..self.to }
    }
}

/// A tela inteira, embaixo da barra da Oficina.
pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let ctx = ui.ctx().clone();
    let full = ui.max_rect();
    let narrow = full.width() < WIDE;
    let v = &mut st.vitrine;
    if !v.loaded {
        v.look = crate::user::get(&ctx, KEY).unwrap_or_default();
        v.saved = v.look.clone();
        v.solo = v.look.format.filter(|f| *f != Format::Team);
        v.loaded = true;
    }
    // Quem saiu da tela no meio de uma gravação não volta a ela: as fotos já não estão na placa.
    let nr = ctx.cumulative_frame_nr();
    if v.nr + 3 < nr {
        v.job = None;
        v.now = None;
        v.leaving = None;
    }
    v.nr = nr;

    let card = data::read(cx.store, w);
    let Some(who) = card.faces.iter().position(|f| f.slot == w.slot).or((!card.faces.is_empty()).then_some(0)) else {
        ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| {
            page_frame(ui).show(ui, |ui| {
                bits::block_head(ui, "O time está vazio", "Escolha alguém em Montar e o cartão aparece aqui.", |_| {});
            });
        });
        return;
    };
    let measure = Cell::new(false);
    let ruler = Pen { p: ui.painter(), o: pos2(0.0, 0.0), k: 0.5, alpha: 1.0, mini: false, wait: &measure };
    if v.card != card || v.made_of != Some((who, v.look.show)) {
        // Outra pessoa: a de antes some por cima da nova.
        let was = v.seen.and_then(|(_, id)| card.faces.iter().position(|f| f.id == id)).filter(|i| *i != who);
        if let (Some(i), Some(fr)) = (was, v.now) {
            v.leaving = Some((i, fr, w.now));
        }
        v.plans = FORMATS.iter().map(|f| card::arrange(&ruler, &card, who, *f, &v.look.show)).collect();
        v.made_of = Some((who, v.look.show));
        v.card = card;
    }
    let f = v.format(narrow);

    let (stage, side) = if narrow {
        // O cartão fica à vista enquanto as escolhas rolam embaixo dele.
        let [cw, ch] = f.size();
        let h = ((full.width() - 2.0 * S4) * ch / cw + 2.0 * S4).min(full.height() * 0.56);
        full.split_top_bottom_at_y(full.top() + h.round())
    } else {
        full.split_left_right_at_x(full.right() - PANEL_W)
    };
    picture(ui, v, w, who, f, stage, if narrow { S4 } else { 22.0 });
    if narrow {
        ui.painter().hline(side.x_range(), side.top(), Stroke::new(1.0, LINE));
    } else {
        ui.painter().vline(side.left(), side.y_range(), Stroke::new(1.0, LINE));
    }
    panel::show(ui, v, w, who, f, side, narrow);

    // A gravação anda um passo por quadro, com a foto escondida atrás do cartão.
    if let Some(job) = &mut v.job {
        if let Some(done) = job.step(ui, stage) {
            v.job = None;
            v.word = Some((panel::Word::of(done, v.look.pace), w.now + 4.0));
        }
    }
    if v.look != v.saved && !ctx.input(|i| i.pointer.any_down()) {
        crate::user::set(&ctx, KEY, &v.look);
        v.saved = v.look.clone();
    }
}

fn picture(ui: &mut egui::Ui, v: &mut Vitrine, w: &Work, who: usize, f: Format, stage: Rect, margin: f32) {
    let ctx = ui.ctx().clone();
    let still = w.reduced;
    let id = v.card.faces[who].id;
    let goal = v.goal(f, who);
    let first = v.now.is_none();
    let was = v.seen.replace((f, id));
    let turned = was.is_some_and(|x| x.0 != f);
    let other = was.is_some_and(|x| x.1 != id);
    if turned && !still {
        v.from = v.now.map(|n| (n, w.now));
        v.leaving = None;
    }
    if turned || other || first {
        // No mesmo formato o texto troca logo; mudando de formato, espera a câmera.
        v.text_t0 = if first { f64::MIN } else { w.now + if turned && !still { TEXT_IN } else { 0.0 } };
    }
    let e = v.from.map_or(1.0, |(_, t0)| ((w.now - t0) as f32 / TRAVEL).clamp(0.0, 1.0));
    let fr = match v.from {
        Some((a, _)) if e < 1.0 => {
            ctx.request_repaint();
            a.towards(goal, ease_in_out_cubic(e))
        }
        _ => {
            v.from = None;
            goal
        }
    };
    v.now = Some(fr);

    let fit = |w: f32, h: f32| ((stage.width() - 2.0 * margin) / w).min((stage.height() - 2.0 * margin) / h).max(0.01);
    let k = fit(fr.w, fr.h);
    let snap = |r: Rect| crate::assets::snap(&ctx, r);
    let rect = snap(Rect::from_center_size(stage.center(), vec2(fr.w, fr.h) * k));

    // Arrastar enquadra, rolar aproxima.
    let resp = ui.interact(rect, Id::unique("vitrine_card"), if v.busy() { Sense::hover() } else { Sense::drag() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Cartão. Arraste para enquadrar, role para aproximar"));
    if !v.busy() && v.from.is_none() {
        let mut view = v.view(f, who).0;
        let lane = if f == Format::Team { fr.w / v.card.faces.len() as f32 } else { fr.w };
        let d = resp.drag_delta() / k;
        let (roll, pinch) = if resp.contains_pointer() { ctx.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta())) } else { (0.0, 1.0) };
        let zoom = (roll / 400.0).exp() * pinch;
        if d != Vec2::ZERO || (zoom - 1.0).abs() > 1e-4 {
            view = View { x: (view.x + d.x / lane).clamp(-0.4, 1.4), y: (view.y + d.y / fr.h).clamp(-0.4, 1.4), z: (view.z * zoom).clamp(*ZOOM.start(), *ZOOM.end()) };
            v.look.views.insert(Look::key(id, f), view);
        }
    }
    let grab = if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab };
    let resp = if v.busy() { resp } else { resp.on_hover_cursor(grab) };
    crate::motion::focus_ring(ui, &resp, rect, 8);

    // O relógio da volta.
    let secs = stage::period(&ctx, &v.card.faces[who]).unwrap_or(LAP);
    let alive = scene::living(id).is_some() || (f == Format::Team && v.card.faces.iter().any(|f| scene::living(f.id).is_some()));
    if v.plays(&ctx) && alive {
        let dt = ctx.input(|i| i.stable_dt).min(0.1) * crate::motion::tempo(&ctx);
        v.at = (v.at + dt as f64 / secs as f64).fract();
        // Quando grava GIF, a prévia só muda no passo dele.
        if v.look.gif {
            crate::motion::ambient(&ctx, (v.look.pace as u64 * 10).max(16));
        } else {
            crate::motion::breathe(&ctx);
        }
    }

    let wait = Cell::new(false);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let base = Pen { p: &p, o: rect.min, k, alpha: 1.0, mini: false, wait: &wait };
    // Tocando, a prévia anda no passo do GIF: dá para ver a fluidez antes de gravar.
    let beats = (secs * 100.0 / v.look.pace as f32).round().max(1.0) as f64;
    let at = if v.look.gif && v.plays(&ctx) { (v.at * beats).floor() / beats } else { v.at };
    stage::back(&base, &v.card, &fr);
    for (_, t) in stage::takes(&ctx, &v.card, &fr, rect.min, k, at, secs, Screen::Side) {
        scene::pose(&p, t, 1.0);
    }
    if let Some((i, was, t0)) = v.leaving {
        let a = 1.0 - ((w.now - t0) as f32 / if still { 0.1 } else { LEAVE }).clamp(0.0, 1.0);
        if a > 0.0 && i < v.card.faces.len() && f != Format::Team {
            stage::ground(&Pen { alpha: ease_out(a), ..base }, &v.card.faces[i], Rect::from_min_size(pos2(0.0, 0.0), vec2(was.w, was.h)), was.view, was.h);
            for (_, t) in stage::takes(&ctx, &v.card, &was, rect.min, k, at, secs, Screen::Side) {
                scene::pose(&p, t, ease_out(a));
            }
            ctx.request_repaint();
        } else {
            v.leaving = None;
        }
    }

    // O texto já no tamanho final: refazer a letra a cada quadro da passagem encheria a memória de vídeo.
    let plan = v.plan(f).clone();
    let (at, moving) = v.slide(&plan, w.now, turned || other || first || still);
    let a = ((w.now - v.text_t0) as f32 / ENTER).clamp(0.0, 1.0);
    if moving || a < 1.0 {
        ctx.request_repaint();
    }
    if a > 0.0 {
        let k = fit(goal.w, goal.h);
        let o = snap(Rect::from_center_size(stage.center(), vec2(goal.w, goal.h) * k)).min;
        let sign = v.signature();
        card::paint(&Pen { o, k, alpha: ease_out(a), ..base }, &v.card, who, &plan, &at, &sign);
    }
    pen::round_off(ui.painter(), rect, 14.0 * k, BASE);
}

impl Vitrine {
    fn signature(&self) -> Sign {
        Sign { name: self.look.sign.trim().to_owned(), id: if self.look.id.len() == 9 { self.look.id.clone() } else { String::new() } }
    }
    fn subject(&self, ctx: &egui::Context, f: Format, who: usize) -> save::Subject {
        let secs = stage::period(ctx, &self.card.faces[who]).unwrap_or(LAP);
        save::Subject { card: self.card.clone(), who, plan: self.plan(f).clone(), sign: self.signature(), frame: self.goal(f, who), at: self.at, secs }
    }
}
