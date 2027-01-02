//! Arquivo: quem fala de quê no mundo do jogo.
//!
//! Uma tela no lugar de Facções, Regiões, Linha do tempo e Glossário. Escolhe-se um assunto (uma pessoa, um
//! lugar, um grupo ou um termo) e ouve-se cada voz dele por vez: a cena de quem fala toma a tela
//! ([`stage`]), a fala fica nela e a régua embaixo mostra quem mais fala, por versão ou por lugar
//! ([`ruler`]). Os nomes dentro da fala levam a outros assuntos. O índice é montado em [`crate::archive`].

mod ruler;
mod stage;

use super::{named, plural, text_elided};
use crate::app::{Action, Ctx, View};
use crate::archive::{Archive, Subject, Theme, Voice};
use crate::route::slug;
use crate::theme::{self, *};
use crate::{motion, views};
use egui::text::{CCursor, LayoutJob, TextFormat};
use egui::{pos2, vec2, Align2, FontId, Id, Key, Pos2, Rect, Sense, Stroke, Vec2};
use ruler::Ruler;
use stage::Stage;
use std::collections::HashMap;
use std::sync::Arc;
use tethys_sync::convene::{BannerKind, Schedule};

/// O assunto que abre a tela.
const FIRST: &str = "sentinela";

/// Quando cada um chegou: a versão e o dia (unix) do primeiro banner dele.
pub type Dates = HashMap<u32, (String, i64)>;

#[derive(Default)]
pub struct ArchiveState {
    /// O assunto do último quadro: voltar à tela pela barra lateral retoma dele.
    pub last: String,
    /// A voz em que cada assunto ficou.
    voices: HashMap<String, usize>,
    by_place: bool,
    /// De onde se clicou: a próxima cena abre dali.
    from: Option<Pos2>,
    /// A fala na tela e quando ela entrou.
    said: (String, usize, f64),
    /// Onde a fala começa (y), do quadro anterior.
    top: f32,
    find: Find,
    stage: Stage,
    ruler: Ruler,
    dates: Option<(usize, Arc<Dates>)>,
}

#[derive(Default)]
struct Find {
    open: bool,
    query: String,
    sel: usize,
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut ArchiveState, key: &str) {
    if cx.store.library.is_none() {
        return super::empty_page(ui, cx, "Arquivo", "Biblioteca vazia", "As falas e histórias dos Resonators aparecem depois da primeira sincronização.");
    }
    let area = ui.max_rect();
    let Some(all) = cx.store.archive() else {
        // Costuma levar menos de meio segundo: o aviso só aparece se demorar.
        let now = ui.input(|i| i.time);
        if now - cx.entered > 0.3 {
            ui.put(Rect::from_center_size(area.center() - vec2(0.0, 24.0), Vec2::splat(20.0)), egui::Spinner::new().size(20.0).color(STAR));
            ui.painter().text(area.center() + vec2(0.0, 8.0), Align2::CENTER_CENTER, "Lendo fichas", FontId::proportional(FS_BODY), MUTED);
        }
        ui.ctx().request_repaint();
        return;
    };
    if all.subjects.is_empty() {
        return super::empty_page(ui, cx, "Arquivo", "Nenhum texto na biblioteca", "As fichas desta biblioteca vieram sem falas nem histórias. Sincronize de novo para trazê-las.");
    }
    st.last = key.to_owned();
    let found = all.find(key);
    let subject = &all.subjects[found.or_else(|| all.find(FIRST)).unwrap_or(0)];
    let dates = st.dates(ui.ctx(), cx);
    let scr = Screen { all: &all, subject, order: order(subject, &dates), dates: &dates, area, phone: theme::compact(ui.ctx()) };
    let at = st.voices.get(&subject.key).and_then(|v| scr.order.iter().position(|x| x == v)).unwrap_or(0);

    // ← e → passam as vozes quando nada está em foco.
    let step = ui.input(|i| if i.modifiers.any() { 0 } else { i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32 });
    let at = if step != 0 && ui.memory(|m| m.focused().is_none()) { st.turn(&scr, at, step) } else { at };
    let voice = &subject.voices[scr.order[at]];

    let from = st.from.take().or_else(|| st.ruler.at(voice.who));
    st.stage.paint(&ui.painter_at(area), cx.store, area, voice.who, from, st.top);
    let foot = if scr.phone { 176.0 } else { 196.0 };
    speech(ui, cx, st, &scr, at, area.bottom() - foot - if scr.phone { 26.0 } else { 34.0 });
    timeline(ui, cx, st, &scr, voice.who, foot);
    search(ui, cx, st, &scr, (found.is_none() && !key.is_empty()).then_some(key));
}

/// O que as partes da tela leem.
struct Screen<'a> {
    all: &'a Archive,
    subject: &'a Subject,
    /// As vozes na ordem em que se ouvem.
    order: Vec<usize>,
    dates: &'a Dates,
    area: Rect,
    phone: bool,
}

impl Screen<'_> {
    fn margin(&self) -> f32 {
        if self.phone { 16.0 } else { 40.0 }
    }

    fn name(&self, id: u32) -> &str {
        self.all.person(id).map_or("", |p| &p.name)
    }
}

/// Pela chegada de quem fala; quem não tem data fica no fim, na ordem da biblioteca.
fn order(s: &Subject, dates: &Dates) -> Vec<usize> {
    let mut v: Vec<usize> = (0..s.voices.len()).collect();
    v.sort_by_key(|i| dates.get(&s.voices[*i].who).map_or(i64::MAX, |d| d.1));
    v
}

fn first_banners(s: &Schedule, id_of: impl Fn(&str) -> Option<u32>) -> Dates {
    let mut out = Dates::new();
    for b in s.banners.iter().filter(|b| b.kind == BannerKind::Resonator && !b.version.is_empty()) {
        let Some(id) = id_of(&b.featured) else { continue };
        let first = out.entry(id).or_insert_with(|| (b.version.clone(), b.start));
        if b.start < first.1 {
            *first = (b.version.clone(), b.start);
        }
    }
    out
}

impl ArchiveState {
    fn dates(&mut self, ctx: &egui::Context, cx: &Ctx) -> Arc<Dates> {
        let (sch, _) = super::convene::schedule(ctx, &cx.store.data_dir);
        // A agenda chega depois, e a biblioteca pode trocar num sync.
        let mark = sch.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize) ^ cx.store.library.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize).rotate_left(1);
        if let Some((_, d)) = self.dates.as_ref().filter(|d| d.0 == mark) {
            return d.clone();
        }
        let d = Arc::new(sch.map_or_else(Dates::new, |s| first_banners(&s, |n| super::convene::featured_id(cx, &BannerKind::Resonator, n))));
        self.dates = Some((mark, d.clone()));
        d
    }

    /// Anda `step` vozes, em volta.
    fn turn(&mut self, scr: &Screen, at: usize, step: i32) -> usize {
        let to = (at as i32 + step).rem_euclid(scr.order.len() as i32) as usize;
        self.voices.insert(scr.subject.key.clone(), scr.order[to]);
        to
    }

    /// Abre o assunto já nesta voz (quem chama muda de tela).
    pub fn hear(&mut self, key: &str, voice: usize) {
        self.voices.insert(key.to_owned(), voice);
    }

    fn open(&mut self, cx: &mut Ctx, key: &str, from: Option<Pos2>) {
        self.from = from;
        cx.actions.push(Action::Go(View::Archive(key.to_owned())));
    }
}

// ---------------------------------------------------------------------------
// A fala
// ---------------------------------------------------------------------------

fn speech(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut ArchiveState, scr: &Screen, at: usize, bottom: f32) {
    let (s, area) = (scr.subject, scr.area);
    let raw = scr.order[at];
    let v = &s.voices[raw];
    let now = ui.input(|i| i.time);
    if (st.said.0.as_str(), st.said.1) != (s.key.as_str(), raw) {
        st.said = (s.key.clone(), raw, now);
    }
    let fade = motion::ease_out(motion::progress(ui.ctx(), st.said.2, if theme::reduced(ui.ctx()) { motion::FADE } else { motion::SETTLE }));

    let left = area.left() + scr.margin();
    let w = if scr.phone { area.width() - 2.0 * scr.margin() } else { (area.width() * 0.46).min(700.0) };
    let name = scr.name(v.who).to_owned();
    let p = ui.painter().clone();

    // De baixo para cima: as medidas primeiro.
    let mut head = LayoutJob::default();
    let big = if scr.phone { 26.0 } else { 34.0 };
    head.append(&name, 0.0, TextFormat::simple(FontId::new(big, theme::strong()), STAR));
    if let Some(who) = &v.about {
        head.append(&format!(" sobre {who}"), 0.0, TextFormat::simple(FontId::proportional(big), TEXT));
    }
    head.wrap.max_width = w;
    let head = p.layout_job(head);
    let region = scr.all.person(v.who).map(|x| x.region.clone()).filter(|r| r != crate::archive::NOWHERE);
    let version = scr.dates.get(&v.who).map(|d| format!("versão {}", d.0));
    let home = [region, version].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let home = p.layout(home, FontId::proportional(if scr.phone { 15.0 } else { 17.0 }), TEXT, w);

    let text = Quote::lay(&p, scr, v, &name, w - 14.0);
    let (nav_h, gap) = if scr.phone { (48.0, 12.0) } else { (44.0, 20.0) };
    let source_h = 28.0;
    let fixed = head.size().y + 4.0 + home.size().y + gap + 10.0 + source_h + gap + nav_h;
    let top_edge = area.top() + if scr.phone { 72.0 } else { 104.0 };
    let quote_h = text.galley.size().y.min((area.height() * if scr.phone { 0.29 } else { 0.46 }).min(bottom - top_edge - fixed)).max(64.0);

    let mut y = bottom - fixed - quote_h;
    st.top = y;
    let mut go: Option<(usize, Pos2)> = None;
    ui.scope(|ui| {
        ui.multiply_opacity(fade);
        let p = ui.painter().clone();
        p.galley(pos2(left, y), head.clone(), STAR);
        y += head.size().y + 4.0;
        p.galley(pos2(left, y), home.clone(), TEXT);
        y += home.size().y + gap;
        let r = Rect::from_min_size(pos2(left, y), vec2(w, quote_h));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().id_salt(("archive_quote", &s.key, raw)).max_height(quote_h).auto_shrink([false, false]).show(ui, |ui| go = text.show(ui, scr));
        });
        y += quote_h + 10.0;
        let label = format!("{} de {name}: {}", v.source.title(), v.title);
        if source(ui, pos2(left, y), &label, w) {
            cx.actions.push(Action::OpenText { id: v.who, source: v.source, title: v.title.clone() });
        }
        y += source_h + gap;
    });
    if let Some((i, from)) = go {
        st.open(cx, &scr.all.subjects[i].key, Some(from));
    }

    let mut x = left;
    if scr.order.len() > 1 {
        for (glyph, step, tip, keys) in [(theme::icon::CHEVRON_LEFT, -1, "Voz anterior", "←"), (theme::icon::CHEVRON_RIGHT, 1, "Próxima voz", "→")] {
            let r = Rect::from_min_size(pos2(x, y), Vec2::splat(nav_h));
            let resp = ui.interact(r, Id::unique(("archive_step", step)), Sense::click());
            named(&resp, true, tip);
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
            ui.painter().rect(r, R_PANEL, mix(with_alpha(PANEL, 0.8), ACTIVE, hov), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
            theme::paint_icon(ui.painter(), r.center(), glyph, 20.0, STAR);
            motion::focus_ring(ui, &resp, r, R_PANEL);
            if views::action_tip(resp, tip, Some(keys)).clicked() {
                st.turn(scr, at, step);
            }
            x += nav_h + 8.0;
        }
        x += 6.0;
    }
    let count = match scr.order.len() {
        1 => "Só uma voz".to_owned(),
        n if scr.phone => format!("{} de {n}", at + 1),
        n => format!("{} de {n} vozes", at + 1),
    };
    let r = ui.painter().text(pos2(x, y + nav_h / 2.0), Align2::LEFT_CENTER, count, FontId::proportional(15.0), TEXT);

    // Os dois falam um do outro: um clique troca de lado.
    let Some((who, back)) = v.about.as_ref().and_then(|a| Some((a, scr.all.find(&slug(&name))?))) else { return };
    let back = &scr.all.subjects[back];
    let Some(reply) = back.voices.iter().position(|x| scr.name(x.who) == who.as_str() && x.about.as_deref() == Some(name.as_str())) else { return };
    let r = Rect::from_min_max(pos2(r.right() + 16.0, y), pos2(left + w, y + nav_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        let resp = super::pill(ui, &format!("O que {who} diz"), super::Btn::Primary, true);
        if resp.clicked() {
            st.voices.insert(back.key.clone(), reply);
            st.open(cx, &back.key, Some(resp.rect.center()));
        }
    });
}

/// De onde a fala saiu: abre o texto inteiro na ficha.
fn source(ui: &mut egui::Ui, at: Pos2, label: &str, w: f32) -> bool {
    let font = FontId::proportional(15.0);
    let natural = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), MUTED).size();
    let tw = natural.x.min(w - 20.0);
    let r = Rect::from_min_size(at, vec2(tw + 20.0, 28.0));
    let resp = ui.interact(r, Id::unique("archive_source"), Sense::click());
    named(&resp, true, label);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
    let color = mix(MUTED, STAR, hov);
    let t = text_elided(ui.painter(), pos2(at.x, r.center().y - natural.y / 2.0), label, font, color, tw + 1.0);
    theme::paint_icon(ui.painter(), pos2(t.right() + 11.0, r.center().y), theme::icon::CHEVRON_RIGHT, 16.0, color);
    motion::focus_ring(ui, &resp, r.expand2(vec2(4.0, 0.0)), R_CONTROL);
    views::action_tip(resp, "Abrir o texto na ficha", None).clicked()
}

/// A fala já medida, com os nomes que ela cita.
struct Quote {
    galley: Arc<egui::Galley>,
    /// Onde cada nome está (em caracteres), de que assunto é, e se é o assunto aberto.
    marks: Vec<(usize, usize, usize, bool)>,
}

impl Quote {
    fn lay(p: &egui::Painter, scr: &Screen, v: &Voice, name: &str, w: f32) -> Self {
        let (text, found) = scr.all.marks(&v.text);
        let n = text.chars().count();
        let size = match (n, scr.phone) {
            (0..=210, false) => 32.0,
            (211..=420, false) => 25.0,
            (_, false) => 21.0,
            (0..=210, true) => 22.0,
            (211..=420, true) => 18.5,
            (_, true) => 17.5,
        };
        let fmt = |color| TextFormat { font_id: FontId::new(size, theme::serif()), color, line_height: Some((size * if n > 210 { 1.5 } else { 1.4 }).round()), ..Default::default() };
        let mut job = LayoutJob::default();
        // O fundo do nome em destaque ganha folga dos dois lados.
        let (mut at, mut marks, mut seen, mut lead) = (0, vec![], vec![], 0.0);
        for (r, i) in found {
            let s = &scr.all.subjects[i];
            let own = s.key == scr.subject.key;
            // Cada nome é link uma vez; o de quem fala e o da pessoa de quem se fala já estão no título.
            let dull = s.name == name || own && s.theme == Theme::Person || !own && seen.contains(&i);
            if dull || r.start < at {
                continue;
            }
            seen.push(i);
            job.append(&text[at..r.start], lead, fmt(STAR));
            lead = if own { 4.0 } else { 0.0 };
            let from = text[..r.start].chars().count();
            job.append(&text[r.clone()], lead, fmt(if own { ON_SKY } else { STAR }));
            marks.push((from, from + text[r.clone()].chars().count(), i, own));
            at = r.end;
        }
        job.append(&text[at..], lead, fmt(STAR));
        job.wrap.max_width = w;
        Self { galley: p.layout_job(job), marks }
    }

    /// Onde o trecho fica na tela: um retângulo por linha.
    fn rects(&self, from: usize, to: usize, o: Pos2) -> Vec<Rect> {
        let mut out: Vec<Rect> = vec![];
        for c in from..to {
            // A letra que abre uma linha conta nela, não no fim da de cima.
            let (a, b) = (self.galley.pos_from_cursor(CCursor { index: c.into(), prefer_next_row: true }), self.galley.pos_from_cursor(CCursor::new(c + 1)));
            if (a.top() - b.top()).abs() > 0.5 {
                continue;
            }
            let r = Rect::from_min_max(a.min, pos2(b.left(), a.bottom())).translate(o.to_vec2());
            match out.last_mut() {
                Some(l) if (l.top() - r.top()).abs() < 0.5 => *l = l.union(r),
                _ => out.push(r),
            }
        }
        out
    }

    /// Devolve o assunto clicado e onde.
    fn show(&self, ui: &mut egui::Ui, scr: &Screen) -> Option<(usize, Pos2)> {
        let (r, resp) = ui.allocate_exact_size(self.galley.size(), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, self.galley.text()));
        let p = ui.painter().clone();
        let mut out = None;
        for (k, (from, to, i, own)) in self.marks.iter().enumerate() {
            let rects = self.rects(*from, *to, r.min);
            if *own {
                // A folga da direita já está no começo do trecho seguinte, se há um.
                let end = if *to == self.galley.text().chars().count() { 4.0 } else { 0.0 };
                for q in &rects {
                    let q = q.shrink2(vec2(0.0, q.height() * 0.13));
                    p.rect_filled(Rect::from_min_max(q.min - vec2(4.0, 0.0), q.max + vec2(end, 0.0)), 4.0, STAR);
                }
                continue;
            }
            let s = &scr.all.subjects[*i];
            for (j, q) in rects.iter().enumerate() {
                // Só a primeira linha do nome entra no Tab.
                let resp = ui.interact(*q, Id::unique(("archive_name", k, j)), if j == 0 { Sense::click() } else { Sense::CLICK });
                named(&resp, true, &s.name);
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
                let y = q.bottom() - q.height() * 0.13;
                p.line_segment([pos2(q.left(), y), pos2(q.right(), y)], Stroke::new(1.0 + hov, mix(MUTED, STAR, hov)));
                motion::focus_ring(ui, &resp, *q, 4);
                let tip = format!("{}, {}", s.theme.title(), plural(s.voices.len(), "voz", "vozes"));
                if views::action_tip(resp, &tip, None).clicked() {
                    out = Some((*i, q.center()));
                }
            }
        }
        p.galley(r.min, self.galley.clone(), STAR);
        out
    }
}

// ---------------------------------------------------------------------------
// A régua
// ---------------------------------------------------------------------------

fn timeline(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut ArchiveState, scr: &Screen, who: u32, foot: f32) {
    let (area, m) = (scr.area, scr.margin());
    // Sem a agenda não há versões: a régua fica por lugar.
    let by_place = st.by_place || scr.dates.is_empty();
    let top = area.bottom() - foot;
    let r = Rect::from_min_max(pos2(area.left() + m, top - 18.0), pos2(area.right() - m, top + 18.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.right() - st.ruler.mode_w, r.top()), vec2(st.ruler.mode_w, 36.0)), 18.0, with_alpha(PANEL, 0.9));
        let off = scr.dates.is_empty().then_some("A agenda de banners, que diz a versão de cada um, ainda não chegou");
        let before = ui.min_rect().right();
        if let Some(i) = super::choice(ui, &super::Choice { id: "archive_mode", labels: &["Versão", "Lugar"], sel: Some(by_place as usize), off, ..Default::default() }) {
            st.by_place = i == 1;
        }
        st.ruler.mode_w = before - ui.min_rect().left();
    });
    let groups = ruler::groups(&scr.all.people, scr.dates, by_place);
    let voices: Vec<u32> = scr.order.iter().map(|i| scr.subject.voices[*i].who).collect();
    let subject: Vec<u32> = scr.all.people.iter().filter(|p| scr.subject.theme == Theme::Person && p.name == scr.subject.name).map(|p| p.id).collect();
    let track = Rect::from_min_max(pos2(r.left() - ruler::EDGE, top + 26.0 - ruler::EDGE), pos2(r.right() + ruler::EDGE, area.bottom()));
    let Some(pick) = st.ruler.show(ui, cx, track, &groups, by_place, &voices, who, &subject) else { return };
    if let Some(i) = scr.order.iter().find(|i| scr.subject.voices[**i].who == pick.who) {
        st.from = Some(pick.at);
        st.voices.insert(scr.subject.key.clone(), *i);
    } else if let Some(i) = scr.all.find(&slug(scr.name(pick.who))) {
        st.open(cx, &scr.all.subjects[i].key, Some(pick.at));
    }
}

// ---------------------------------------------------------------------------
// A busca de assunto
// ---------------------------------------------------------------------------

/// O campo mostra o assunto aberto; em foco, vira a busca e abre a lista. `missing`: o nome pedido no
/// endereço que o Arquivo não tem.
fn search(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut ArchiveState, scr: &Screen, missing: Option<&str>) {
    let (area, m, ctx) = (scr.area, scr.margin(), ui.ctx().clone());
    let w = if scr.phone { area.width() - 2.0 * m } else { 375.0 };
    let r = Rect::from_min_size(area.min + vec2(m, if scr.phone { 14.0 } else { 28.0 }), vec2(w, 46.0));
    let id = Id::unique("archive_find");
    let f = &mut st.find;
    let hits = if f.open { scr.all.search(&f.query) } else { vec![] };
    if f.open {
        let (up, down) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)));
        f.sel = (f.sel + down as usize).saturating_sub(up as usize).min(hits.len().saturating_sub(1));
    }
    let hov = ctx.animate_bool_with_time(id.with("hov"), f.open || ui.rect_contains_pointer(r), motion::QUICK);
    ui.painter().rect(r, R_PANEL, with_alpha(PANEL, 0.92), Stroke::new(1.0, mix(LINE_STRONG, MUTED, hov)), egui::StrokeKind::Inside);
    theme::paint_icon(ui.painter(), pos2(r.left() + 22.0, r.center().y), theme::icon::SEARCH, 17.0, MUTED);
    let mut text = if f.open { f.query.clone() } else { scr.subject.name.clone() };
    let font = FontId::proportional(16.0);
    let line = ui.painter().layout_no_wrap("Ag".into(), font.clone(), STAR).size().y;
    let inner = Rect::from_min_max(pos2(r.left() + 42.0, r.center().y - line / 2.0), pos2(r.right() - 14.0, r.center().y + line / 2.0));
    let edit = egui::TextEdit::singleline(&mut text).id(id).frame(egui::Frame::NONE).margin(0).font(font).text_color(STAR).hint_text("Pessoa, lugar ou termo").desired_width(inner.width());
    let resp = ui.put(inner, edit);
    if !ctx.text_edit_focused() && ui.input(|i| i.key_pressed(Key::Slash) && !i.modifiers.any()) {
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "/")));
        resp.request_focus();
    }
    // O campo inteiro foca, não só a linha de texto.
    if ui.interact(r, id.with("box"), Sense::CLICK).clicked() {
        resp.request_focus();
    }
    if f.open && text != f.query {
        (f.query, f.sel) = (text, 0);
        ctx.request_repaint();
    }
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let mut pick = (f.open && enter).then(|| hits.get(f.sel).copied()).flatten();
    if resp.gained_focus() {
        *f = Find { open: true, ..Default::default() };
        ctx.request_repaint();
    }
    if let Some(name) = missing.filter(|_| !f.open) {
        let note = ui.painter().layout(format!("O Arquivo não tem “{name}”."), FontId::proportional(FS_BODY), TEXT, w - 24.0);
        let b = Rect::from_min_size(pos2(r.left(), r.bottom() + 6.0), note.size() + vec2(24.0, 14.0));
        ui.painter().rect_filled(b, R_PANEL, with_alpha(PANEL, 0.92));
        ui.painter().galley(b.min + vec2(12.0, 7.0), note, TEXT);
    }
    if !f.open {
        return;
    }
    let row = if scr.phone { 46.0 } else { 40.0 };
    let room = (area.bottom() - r.bottom() - 40.0).min(row * 10.5);
    let list = egui::Area::new(id.with("list")).order(egui::Order::Foreground).fixed_pos(r.left_bottom() + vec2(0.0, 6.0)).show(&ctx, |ui| {
        egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(R_PANEL).inner_margin(5).show(ui, |ui| {
            ui.set_width(w - 12.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if hits.is_empty() {
                let (q, _) = ui.allocate_exact_size(vec2(w - 12.0, row), Sense::hover());
                text_elided(ui.painter(), pos2(q.left() + 12.0, q.center().y - 9.0), &format!("Nada com “{}”", f.query.trim()), FontId::proportional(FS_BODY), MUTED, q.width() - 24.0);
                return;
            }
            let moved = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<usize>(id.with("sel")), f.sel)) != f.sel;
            let mut area = egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).auto_shrink([false, true]);
            if moved {
                area = area.vertical_scroll_offset((f.sel as f32 * row - room * 0.5).max(0.0));
            }
            area.show_rows(ui, row, hits.len(), |ui, range| {
                for k in range {
                    let s = &scr.all.subjects[hits[k]];
                    let (q, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::CLICK);
                    named(&resp, true, &s.name);
                    if resp.hovered() && ctx.input(|i| i.pointer.is_moving()) {
                        f.sel = k;
                        ctx.data_mut(|d| d.insert_temp(id.with("sel"), k));
                    }
                    if k == f.sel {
                        ui.painter().rect_filled(q, R_CONTROL, ACTIVE);
                    }
                    let note = format!("{}, {}", s.theme.title(), plural(s.voices.len(), "voz", "vozes"));
                    let n = ui.painter().text(pos2(q.right() - 12.0, q.center().y), Align2::RIGHT_CENTER, note, FontId::proportional(FS_CONTROL), MUTED);
                    text_elided(ui.painter(), pos2(q.left() + 12.0, q.center().y - 10.0), &s.name, FontId::proportional(15.0), STAR, n.left() - q.left() - 24.0);
                    if resp.clicked() {
                        pick = Some(hits[k]);
                    }
                }
            });
        });
    });
    let away = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !list.response.rect.contains(q)));
    if pick.is_some() || away || enter || ui.input(|i| i.key_pressed(Key::Escape)) {
        *f = Find::default();
        resp.surrender_focus();
    }
    if let Some(i) = pick {
        st.open(cx, &scr.all.subjects[i].key, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Source;

    #[test]
    fn as_vozes_seguem_a_chegada_e_as_sem_data_ficam_no_fim() {
        let voice = |who| Voice { who, source: Source::Line, title: String::new(), text: String::new(), about: None };
        let s = Subject { key: "x".into(), name: "X".into(), theme: Theme::Term, voices: vec![voice(1), voice(2), voice(3), voice(4)] };
        let dates: Dates = [(2, ("2.0".to_owned(), 50)), (4, ("1.0".to_owned(), 10))].into();
        assert_eq!(order(&s, &dates), [3, 1, 0, 2]);
    }

    #[test]
    fn a_data_de_cada_um_e_a_do_primeiro_banner() {
        let b = |featured: &str, version: &str, start, kind| tethys_sync::convene::ScheduledBanner { kind, title: String::new(), featured: featured.into(), rarity: 5, start, end: None, version: version.into(), phase: 1, rerun: false };
        let s = Schedule { banners: vec![b("Jinhsi", "2.0", 90, BannerKind::Resonator), b("Jinhsi", "1.1", 20, BannerKind::Resonator), b("Jinhsi", "1.0", 1, BannerKind::Weapon), b("Ninguém", "1.0", 1, BannerKind::Resonator)], ..Default::default() };
        let d = first_banners(&s, |n| (n == "Jinhsi").then_some(1304));
        assert_eq!(d, [(1304, ("1.1".to_owned(), 20))].into());
    }
}
