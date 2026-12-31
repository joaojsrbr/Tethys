//! Cabine da Náia: a conversa com a agente e o astrolábio dela.
//!
//! O astrolábio liga a conversa ao app: em volta dele estão as seis partes de onde ela tira as respostas,
//! cada uma com o que diz agora, e o ponteiro para na que respondeu por último. A tela só desenha
//! [`Chat::entries`] e faz pedidos; quem trabalha é [`Chat::step`], com qualquer tela aberta.

use super::ui::{icon_btn, link, page_header, pill, pill_small, with_icon, Btn};
use super::{plural, rich_text, side, text_elided};
use crate::agent::chat::{self, Chat, Doubt, Entry, Order, Out, QUICK};
use crate::agent::tools::{Change, Go, Piece, Place};
use crate::agent::Agent;
use crate::app::{Action, Ctx, View};
use crate::naia;
use crate::motion::{self, ease_in_out, QUICK as FAST, SETTLE, TRAVEL};
use crate::theme::{self, mix, with_alpha, *};
use crate::views::calc::bits;
use egui::{pos2, vec2, Align, Color32, FontId, Id, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, TextEdit, Vec2};
use std::collections::BTreeSet;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tethys_agent::usage::{unit, Unit};
use tethys_agent::Fault;

/// Quanto da largura é da Náia, os limites (pontos) e a largura a partir da qual ela aparece.
const HER: f32 = 0.35;
const HER_W: std::ops::RangeInclusive<f32> = 290.0..=560.0;
const HER_FROM: f32 = 960.0;
/// Por quanto tempo (s) ela olha para o que mudou, antes de voltar a olhar para a pessoa.
const GLANCE: f64 = 2.6;
/// Largura de leitura da conversa.
const READ_W: f32 = 720.0;
/// Linhas de uma peça antes de "Mais N": numa consulta dela e numa pergunta pronta.
const FEW: usize = 4;
const SOME: usize = 10;

/// O que a tela guarda enquanto o app está aberto.
#[derive(Default)]
pub struct State {
    input: String,
    /// De que tela a pessoa veio perguntar.
    about: Option<String>,
    /// Pôr o cursor no campo.
    focus: bool,
    /// Peças abertas por inteiro.
    open: BTreeSet<usize>,
    needle: Needle,
    /// O que se lê do banco para os lugares, uma vez por entrada na tela.
    facts: Option<(f64, Option<String>, String)>,
    /// Onde está o lugar que respondeu por último, e desde quando é ele: a Náia olha para lá.
    aim: Option<(Place, Pos2, f64)>,
    /// Onde a pessoa escreve, e quando foi a última tecla.
    typing: Option<(Pos2, f64)>,
}

impl State {
    /// Chamada de outra tela, com o assunto dela.
    pub fn ask_about(&mut self, about: Option<String>) {
        self.about = about;
        self.focus = true;
    }

    /// O cursor vai para o campo.
    pub fn focus(&mut self) {
        self.focus = true;
    }
}

/// O ponteiro: gira pelo lado mais curto até o alvo.
#[derive(Clone, Copy)]
struct Needle {
    from: f32,
    to: f32,
    t0: f64,
}

impl Default for Needle {
    fn default() -> Self {
        Needle { from: -FRAC_PI_2, to: -FRAC_PI_2, t0: -10.0 }
    }
}

impl Needle {
    fn aim(&mut self, ctx: &egui::Context, to: f32) -> f32 {
        let k = if theme::reduced(ctx) { 1.0 } else { ease_in_out(motion::progress(ctx, self.t0, TRAVEL)) };
        let at = egui::lerp(self.from..=self.to, k);
        let turn = (to - self.to + PI).rem_euclid(TAU) - PI;
        if turn.abs() > 0.02 {
            *self = Needle { from: at, to: at + (to - at + PI).rem_euclid(TAU) - PI, t0: ctx.input(|i| i.time) };
            ctx.request_repaint();
        }
        at
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, chat: &mut Chat, ag: &Agent) {
    let m = side(ui);
    let talking = !chat.entries.is_empty() || chat.busy();
    let mut orders = vec![];
    her(ui, st, chat);
    egui::Panel::top("cabin-head").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: if talking { S4 } else { S5 } as i8, bottom: S3 as i8 })).show(ui, |ui| {
        // O cabeçalho do app já diz o nome da tela, e a conversa precisa da altura.
        if !talking {
            page_header(ui, "Cabine da Náia", "Pergunte sobre o jogo ou a sua conta. Ela responde com o que está no app.", |_| {});
            ui.add_space(S4);
        }
        instrument(ui, cx, st, chat, !talking);
    });
    egui::Panel::bottom("cabin-ask").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S2 as i8, bottom: S3 as i8 })).show(ui, |ui| {
        column(ui, |ui| composer(ui, cx, st, chat, ag, &mut orders));
    });
    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("cabin").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S2 as i8, bottom: S4 as i8 }).show(ui, |ui| {
                column(ui, |ui| {
                    if talking {
                        talk(ui, cx, st, chat, ag, &mut orders);
                    } else {
                        welcome(ui, cx, ag, &mut orders);
                    }
                });
            });
        });
    });
    orders.into_iter().for_each(|o| chat.order(o));
}

/// A Náia, de pé à direita. Em janela estreita, a conversa e o astrolábio precisam do espaço.
fn her(ui: &mut egui::Ui, st: &State, chat: &Chat) {
    let w = ui.available_width();
    if w < HER_FROM || !naia::ready() {
        return;
    }
    let w = (w * HER).clamp(*HER_W.start(), *HER_W.end()).round();
    egui::Panel::right("cabin-her").exact_size(w).resizable(false).show_separator_line(false).frame(egui::Frame::new()).show(ui, |ui| {
        let all = ui.max_rect();
        let size = vec2(w, (w / naia::ASPECT).min(all.height())).round();
        let rect = Rect::from_min_max(all.right_bottom() - size, all.right_bottom());
        let now = ui.input(|i| i.time);
        let recent = |t: f64| now - t < GLANCE;
        let at = st.typing.filter(|t| recent(t.1)).map(|t| t.0).or(st.aim.filter(|a| recent(a.2)).map(|a| a.1));
        let talking = chat.busy() && !chat.arriving().trim().is_empty();
        let sorry = !chat.busy() && matches!(chat.entries.last(), Some(Entry::Cut { .. } | Entry::Result { out: Out::Error(_), .. }));
        naia::show(ui, rect, naia::Mood { busy: chat.busy(), talking, sorry, at });
    });
}

/// O meio da página, na largura de leitura.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width().min(READ_W);
    ui.horizontal_top(|ui| {
        ui.add_space(((ui.available_width() - w) / 2.0).round());
        ui.vertical(|ui| {
            ui.set_width(w);
            add(ui);
        });
    });
}

fn icon(p: Place) -> &'static str {
    match p {
        Place::Library => icon::LAYOUT_GRID,
        Place::Workshop => icon::SLIDERS,
        Place::Farm => icon::BACKPACK,
        Place::Convene => icon::GEM,
        Place::Archive => icon::BOOK_OPEN,
        Place::Collection => icon::USERS,
    }
}

// ---------------------------------------------------------------------------
// Astrolábio
// ---------------------------------------------------------------------------

/// O que cada parte do app diz agora.
fn fact(ui: &egui::Ui, cx: &Ctx, st: &mut State, p: Place) -> String {
    let lib = cx.store.library.as_ref();
    if st.facts.as_ref().is_none_or(|f| f.0 != cx.entered) {
        let pity = super::convene::brief(&cx.store.data_dir).ok().and_then(|b| b.0.into_iter().next()).map(|b| format!("{} de {}, {}", b.pity, b.hard, b.name));
        let roster = crate::roster::get(ui.ctx(), cx.store, cx.entered);
        let all = lib.map_or(0, |l| l.resonators.len());
        let known = roster.has_history || !roster.manual.is_empty();
        let have = if known && all > 0 { format!("{} de {all} Resonators", roster.owned.len()) } else { "sem histórico".into() };
        st.facts = Some((cx.entered, pity, have));
    }
    let (_, pity, have) = st.facts.as_ref().expect("acabou de ler");
    match p {
        Place::Library => lib.map_or("ainda vazia".into(), |l| format!("{}, {}", plural(l.resonators.len(), "Resonator", "Resonators"), plural(l.weapons.len(), "arma", "armas"))),
        Place::Workshop => {
            let g = super::crew::read(ui.ctx());
            if g.dealt > 0.0 { format!("{} por rotação", bits::dmg(g.dealt)) } else if g.count() == 0 { "sem time principal".into() } else { plural(g.count(), "pessoa no time", "pessoas no time") }
        }
        Place::Farm => match cx.farm.values().filter(|p| p.tracked).count() {
            0 => "plano vazio".into(),
            n => plural(n, "plano", "planos"),
        },
        Place::Convene => pity.clone().unwrap_or_else(|| "sem histórico".into()),
        Place::Archive => "o que dizem de cada um".into(),
        Place::Collection => have.clone(),
    }
}

/// O astrolábio e os seis lugares. `big` antes da conversa; durante, encolhe e dá a altura a ela.
fn instrument(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, chat: &Chat, big: bool) {
    let ctx = ui.ctx().clone();
    let w = ui.available_width();
    let wide = w >= 640.0;
    let k = if theme::reduced(&ctx) { f32::from(big) } else { ease_in_out(ctx.animate_bool_with_time(Id::unique("cabin-big"), big, SETTLE)) };
    let size = |small: f32, large: f32| egui::lerp(small..=large, k);
    // Os lugares: três de cada lado; no celular, duas colunas.
    let (h, c, r, cells): (f32, Pos2, f32, [Rect; 6]);
    if wide {
        // Vazia, a tela é dele: cresce com a janela.
        let row = size(40.0, ((ctx.content_rect().height() - 560.0) / 3.0).clamp(60.0, 100.0));
        h = row * 3.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        (c, r) = (rect.center(), h / 2.0 - 8.0);
        let gap = r + size(34.0, 64.0);
        let cw = (w / 2.0 - gap).min(230.0);
        cells = std::array::from_fn(|i| {
            let y = rect.top() + row * (i % 3) as f32;
            let x = if i < 3 { c.x - gap - cw } else { c.x + gap };
            Rect::from_min_size(pos2(x, y), vec2(cw, row)).shrink2(vec2(0.0, (row - 44.0).max(4.0) / 2.0))
        });
    } else {
        let row = size(30.0, 46.0);
        let ring = size(row * 3.0 - 14.0, 132.0);
        h = size(row * 3.0, ring + S4 + row * 3.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        r = ring / 2.0;
        c = pos2(rect.left() + size(r + 4.0, w / 2.0), rect.top() + size(h / 2.0, r));
        let left = size(ring + S5, 0.0);
        let cw = (w - left) / 2.0;
        cells = std::array::from_fn(|i| Rect::from_min_size(pos2(rect.left() + left + cw * (i / 3) as f32, rect.bottom() - row * (3 - i % 3) as f32), vec2(cw, row)).shrink(1.0));
    }
    let pointing = chat.pointing();
    let p = ui.painter().clone();
    let mut goal = -FRAC_PI_2;
    for (i, place) in Place::ALL.into_iter().enumerate() {
        let cell = cells[i];
        let mirror = wide && i < 3;
        let on = ctx.animate_bool_with_time(Id::unique(("cabin-on", i)), pointing == Some(place), SETTLE);
        let resp = ui.interact(cell, Id::unique(("cabin-place", i)), Sense::click());
        let text = fact(ui, cx, st, place);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {text}", place.name())));
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), FAST);
        p.rect_filled(cell, R_CONTROL, with_alpha(STAR, 0.05 * hov));
        // O braço que liga o lugar ao aro, e o entalhe onde o ponteiro para.
        let anchor = pos2(if mirror { cell.right() + 6.0 } else { cell.left() - 6.0 }, cell.center().y);
        // No celular os lugares ficam ao lado ou embaixo: cada coluna tem o seu lado do aro, na mesma ordem.
        let dir = if wide {
            (anchor - c).normalized()
        } else {
            let (x, y) = (if i < 3 { -1.0 } else { 1.0 }, (i % 3) as f32 - 1.0);
            vec2(x, y * 0.7).normalized()
        };
        if pointing == Some(place) {
            goal = dir.angle();
            if st.aim.is_none_or(|a| a.0 != place) {
                st.aim = Some((place, cell.center(), ctx.input(|i| i.time)));
            }
        }
        let tone = mix(LINE_STRONG, STAR, on);
        p.line_segment([c + dir * (r - 4.0), c + dir * (r + 4.0)], Stroke::new(1.5, tone));
        if wide {
            p.line_segment([c + dir * (r + 8.0), anchor], Stroke::new(1.0, mix(LINE, MUTED, on)));
        }
        let pad = if wide { S3 } else { S2 };
        let ix = if mirror { cell.right() - pad - 8.0 } else { cell.left() + pad + 8.0 };
        theme::paint_icon(&p, pos2(ix, cell.center().y), icon(place), 16.0, mix(mix(MUTED, STAR, hov), STAR, on));
        // No celular, durante a conversa, só o nome cabe.
        let lines = if wide { 1.0 } else { k };
        let tw = cell.width() - pad * 2.0 - 16.0 - S2;
        let line = |text: &str, dy: f32, font: FontId, color: Color32| {
            let g = p.layout_job(one_line(text, font, color, tw));
            let x = if mirror { ix - 8.0 - S2 - g.size().x } else { ix + 8.0 + S2 };
            p.galley(pos2(x, cell.center().y + dy - g.size().y / 2.0), g, color);
        };
        line(place.name(), -8.0 * lines, FontId::proportional(FS_CONTROL), mix(mix(TEXT, STAR, hov), STAR, on));
        if lines > 0.01 {
            line(&text, 9.0, FontId::proportional(FS_LABEL), with_alpha(FAINT, lines));
        }
        motion::focus_ring(ui, &resp, cell, R_CONTROL);
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            cx.actions.push(place.go().action());
        }
    }
    // A régua gira enquanto ela trabalha; parada, não gasta quadro.
    let busy = chat.busy();
    let spin_id = Id::unique("cabin-spin");
    let mut spin = ctx.data(|d| d.get_temp::<f32>(spin_id)).unwrap_or(-0.7);
    if busy && !theme::reduced(&ctx) {
        spin = (spin + ctx.input(|i| i.stable_dt).min(0.1) * 1.4).rem_euclid(TAU);
        ctx.data_mut(|d| d.insert_temp(spin_id, spin));
        motion::ambient(&ctx, 33);
    }
    let work = ctx.animate_bool_with_time(Id::unique("cabin-busy"), busy, SETTLE);
    p.circle_stroke(c, r, Stroke::new(1.0, LINE_STRONG));
    let rete = r * 0.6;
    p.circle_stroke(c + Vec2::angled(spin) * (r - rete), rete, Stroke::new(1.0, mix(LINE_STRONG, STAR, work)));
    let at = st.needle.aim(&ctx, goal);
    let known = ctx.animate_bool_with_time(Id::unique("cabin-known"), pointing.is_some(), SETTLE);
    let d = Vec2::angled(at);
    p.line_segment([c - d * r * 0.18, c + d * (r - 7.0)], Stroke::new(2.0, mix(FAINT, STAR, known)));
    p.circle(c, 3.5, BASE, Stroke::new(1.5, mix(FAINT, STAR, known)));
}

fn one_line(text: &str, font: FontId, color: Color32, w: f32) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    j.wrap = egui::text::TextWrapping::truncate_at_width(w);
    j
}

// ---------------------------------------------------------------------------
// Conversa
// ---------------------------------------------------------------------------

fn to_settings(ui: &egui::Ui, cx: &mut Ctx) {
    super::settings::jump(ui.ctx(), 0);
    cx.actions.push(Action::Go(View::Settings));
}

/// As perguntas que o app responde sozinho.
fn quick(ui: &mut egui::Ui, enabled: bool, orders: &mut Vec<Order>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        for (i, (text, _)) in QUICK.iter().enumerate() {
            if pill_small(ui, text, Btn::Ghost, enabled).clicked() {
                orders.push(Order::Quick(i));
            }
        }
    });
}

fn welcome(ui: &mut egui::Ui, cx: &mut Ctx, ag: &Agent, orders: &mut Vec<Order>) {
    ui.add_space(S4);
    ui.label(theme::title("Respostas prontas", FS_PANEL_TITLE));
    ui.add_space(S1);
    ui.add(egui::Label::new(RichText::new("O app responde na hora, sem usar IA.").color(MUTED)).wrap());
    ui.add_space(S3);
    quick(ui, true, orders);
    ui.add_space(S5);
    ui.label(theme::title("Peça do seu jeito", FS_PANEL_TITLE));
    ui.add_space(S1);
    let ready = chat::ready(ag).is_some();
    let text = if ready {
        "“Compensa trocar a arma de alguém?”, “põe essa pessoa no farm até o 90”, “tira do time e me diz quanto muda”. O que ela mudar dá para desfazer na conversa."
    } else {
        "Para conversar com as suas palavras, ligue um provedor de IA e faça o teste dele. A chave fica no cofre do Windows."
    };
    ui.add(egui::Label::new(RichText::new(text).color(MUTED)).wrap());
    if !ready {
        ui.add_space(S3);
        if pill(ui, "Ligar um provedor", Btn::Primary, true).clicked() {
            to_settings(ui, cx);
        }
    }
}

fn talk(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, chat: &Chat, ag: &Agent, orders: &mut Vec<Order>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let last = chat.entries.len().saturating_sub(1);
    for (i, e) in chat.entries.iter().enumerate() {
        match e {
            Entry::You { text, about } => {
                ui.add_space(if i == 0 { S1 } else { S5 });
                if let Some(a) = about {
                    ui.label(RichText::new(format!("Sobre {a}")).color(FAINT).size(FS_LABEL));
                    ui.add_space(2.0);
                }
                ui.add(egui::Label::new(RichText::new(text).size(FS_PANEL_TITLE).color(STAR).family(theme::strong())).wrap());
                ui.add_space(S2);
            }
            Entry::Reply(r) if r.text.trim().is_empty() => {}
            Entry::Reply(r) => said(ui, &r.text),
            Entry::Result { call, out } => match out {
                Out::Piece(p) => piece(ui, cx, st, i, p, if call.is_some() { FEW } else { SOME }),
                Out::Open(p) => {
                    let line = with_icon(icon::ARROW_UP_RIGHT, &format!("Abriu {}", p.title));
                    if link(ui, &line).clicked() {
                        cx.actions.extend(p.go.as_ref().map(Go::action));
                    }
                }
                Out::Change(c) => change(ui, cx, i, c, chat.doubt.as_ref().filter(|d| d.at == i), orders),
                Out::Erase => {}
                Out::Error(e) => aside(ui, icon::SEARCH, e, FAINT),
            },
            Entry::Cut { text, why } => {
                if !text.trim().is_empty() {
                    said(ui, text);
                }
                aside(ui, icon::INFO, why, MUTED);
                if let Some(f) = chat.fault.as_ref().filter(|_| i == last) {
                    ui.add_space(S2);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = S2;
                        if pill_small(ui, &with_icon(icon::REFRESH, "Tentar de novo"), Btn::Ghost, chat::ready(ag).is_some()).clicked() {
                            orders.push(Order::Retry);
                        }
                        if matches!(f, Fault::NoKey | Fault::KeyRefused | Fault::NoAccess(_) | Fault::NoModel | Fault::Limit | Fault::BadAddress(_) | Fault::Vault) && link(ui, "Abrir Configurações").clicked() {
                            to_settings(ui, cx);
                        }
                    });
                }
            }
            Entry::Event(t) => aside(ui, icon::REWIND, t, FAINT),
        }
        ui.add_space(S2);
    }
    if chat.busy() {
        let t = chat.arriving();
        if t.trim().is_empty() {
            let what = if matches!(chat.entries.last(), Some(Entry::Result { .. })) { "Lendo o que achou…" } else { "Pensando…" };
            ui.label(RichText::new(what).color(MUTED));
        } else {
            said(ui, &t);
        }
    }
}

fn said(ui: &mut egui::Ui, text: &str) {
    for par in text.split('\n').map(str::trim).filter(|p| !p.is_empty()) {
        rich_text(ui, par, FS_BODY + 1.0, TEXT, egui::FontFamily::Proportional);
        ui.add_space(S1);
    }
}

fn aside(ui: &mut egui::Ui, glyph: &str, text: &str, color: Color32) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S2;
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
        theme::paint_icon(ui.painter(), r.center(), glyph, 14.0, color);
        ui.add(egui::Label::new(RichText::new(text).color(color).size(FS_CONTROL)).wrap());
    });
}

/// O topo de uma peça: de onde veio, o título e o botão que abre a tela.
fn head(ui: &mut egui::Ui, cx: &mut Ctx, place: Place, title: &str, go: Option<&Go>, more: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            if let Some(g) = go {
                if icon_btn(ui, icon::ARROW_UP_RIGHT, &format!("Abrir em {}", place.name()), None, true).clicked() {
                    cx.actions.push(g.action());
                }
            }
            more(ui);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
            theme::paint_icon(ui.painter(), pos2(r.left() + 8.0, r.center().y), icon(place), 16.0, MUTED);
            text_elided(ui.painter(), pos2(r.left() + 16.0 + S2, r.center().y - 9.0), title, FontId::new(FS_BODY, theme::strong()), STAR, r.width() - 16.0 - S2);
        });
    });
}

/// Rótulo e valor, alinhados entre as linhas. Texto comprido (uma fala, uma habilidade) vai embaixo do
/// rótulo, na largura toda.
fn row(ui: &mut egui::Ui, label: &str, value: impl FnOnce(&mut egui::Ui), long: bool) {
    ui.add_space(6.0);
    let name = |ui: &mut egui::Ui| drop(ui.add(egui::Label::new(RichText::new(label).color(MUTED).size(FS_CONTROL)).wrap()));
    if long {
        name(ui);
        ui.add_space(2.0);
        value(ui);
        return;
    }
    let w = ui.available_width();
    let lw = (w * 0.4).min(240.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S3;
        ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(lw);
            name(ui);
        });
        ui.vertical(|ui| {
            ui.set_width(w - lw - S3);
            value(ui);
        });
    });
}

fn piece(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, at: usize, p: &Piece, few: usize) {
    theme::panel_frame().inner_margin(egui::Margin::symmetric(S4 as i8, S3 as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        head(ui, cx, p.place, &p.title, p.go.as_ref(), |_| {});
        let open = st.open.contains(&at);
        // Uma linha escondida ocupa o mesmo que o botão que a mostra.
        let n = if open || p.rows.len() <= few + 1 { p.rows.len() } else { few };
        for (l, v) in &p.rows[..n] {
            row(ui, l, |ui| drop(ui.add(egui::Label::new(RichText::new(v).color(TEXT).size(FS_CONTROL)).wrap())), v.chars().count() > 160);
        }
        if p.rows.len() > few + 1 {
            ui.add_space(S1);
            let text = if open { with_icon(icon::CHEVRON_UP, "Mostrar menos") } else { with_icon(icon::CHEVRON_DOWN, &format!("Mais {}", p.rows.len() - n)) };
            if link(ui, &text).clicked() && !st.open.remove(&at) {
                st.open.insert(at);
            }
        }
        if !p.note.is_empty() {
            ui.add_space(S2);
            ui.add(egui::Label::new(RichText::new(&p.note).color(FAINT).size(FS_LABEL)).wrap());
        }
    });
}

fn change(ui: &mut egui::Ui, cx: &mut Ctx, at: usize, c: &Change, doubt: Option<&Doubt>, orders: &mut Vec<Order>) {
    theme::panel_frame().inner_margin(egui::Margin::symmetric(S4 as i8, S3 as i8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        head(ui, cx, c.place, &c.title, c.go.as_ref(), |ui| {
            if c.undone {
                ui.label(RichText::new("Desfeito").color(FAINT).size(FS_LABEL));
            } else if doubt.is_none() && pill_small(ui, &with_icon(icon::REWIND, "Desfazer"), Btn::Ghost, true).clicked() {
                orders.push(Order::Undo { at, force: false });
            }
        });
        let live = if c.undone { FAINT } else { STAR };
        for (l, a, b) in &c.rows {
            let put = |ui: &mut egui::Ui| {
                let font = |color| egui::TextFormat { font_id: FontId::proportional(FS_CONTROL), color, valign: Align::Center, ..Default::default() };
                let mut j = egui::text::LayoutJob::default();
                j.append(a, 0.0, font(MUTED));
                j.append(icon::ARROW_RIGHT, S2, egui::TextFormat { font_id: FontId::new(FS_CONTROL, theme::icons()), ..font(FAINT) });
                j.append(b, S2, font(live));
                j.wrap.max_width = ui.available_width();
                ui.label(j);
            };
            row(ui, l, put, false);
        }
        if let Some(d) = doubt {
            ui.add_space(S3);
            ui.add(egui::Label::new(RichText::new(&d.text).color(TEXT).size(FS_CONTROL)).wrap());
            ui.add_space(S2);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = S2;
                if d.can && pill_small(ui, "Voltar mesmo assim", Btn::Primary, true).clicked() {
                    orders.push(Order::Undo { at, force: true });
                }
                if pill_small(ui, if d.can { "Deixar" } else { "Entendi" }, Btn::Ghost, true).clicked() {
                    orders.push(Order::Keep);
                }
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Campo
// ---------------------------------------------------------------------------

fn composer(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, chat: &Chat, ag: &Agent, orders: &mut Vec<Order>) {
    ui.spacing_mut().item_spacing.y = S2;
    let ready = chat::ready(ag);
    let busy = chat.busy();
    if chat.erasing {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S2);
            ui.label(RichText::new("Apagar toda a conversa? Não tem volta.").color(TEXT));
            if pill_small(ui, "Apagar", Btn::Primary, true).clicked() {
                st.open.clear();
                orders.push(Order::Erase { sure: true });
            }
            if pill_small(ui, "Deixar", Btn::Ghost, true).clicked() {
                orders.push(Order::Erase { sure: false });
            }
        });
    }
    // Sem provedor, a conversa anda só pelas perguntas prontas.
    if ready.is_none() && !chat.entries.is_empty() {
        quick(ui, !busy, orders);
    }
    let id = Id::unique("cabin-input");
    let focused = ui.memory(|m| m.has_focus(id));
    let mut send = false;
    egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, if focused { MUTED } else { LINE_STRONG })).corner_radius(R_PANEL).inner_margin(egui::Margin { left: S3 as i8, right: S2 as i8, top: S2 as i8, bottom: S2 as i8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(a) = st.about.clone() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = S1;
                ui.add(egui::Label::new(RichText::new(format!("Sobre {a}")).color(MUTED).size(FS_LABEL)).truncate());
                if link(ui, icon::X).on_hover_text("Tirar o assunto").clicked() {
                    st.about = None;
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
                let can = ready.is_some() && !st.input.trim().is_empty();
                if busy {
                    if icon_btn(ui, icon::SQUARE, "Parar", None, true).clicked() {
                        orders.push(Order::Stop);
                    }
                } else if icon_btn(ui, icon::ARROW_UP, "Enviar", Some("Enter"), can).clicked() {
                    send = true;
                }
                let hint = if ready.is_some() { "Pergunte ou peça uma mudança" } else { "Ligue um provedor para escrever" };
                let edit = TextEdit::multiline(&mut st.input).id(id).frame(egui::Frame::NONE).hint_text(hint).desired_rows(1).margin(egui::Margin::symmetric(0, 5)).desired_width(ui.available_width()).return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)));
                let r = ui.add_enabled(ready.is_some(), edit);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, ready.is_some(), "Mensagem para a Náia"));
                if r.changed() {
                    st.typing = Some((r.rect.left_center(), ui.input(|i| i.time)));
                }
                send |= r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.any());
                if std::mem::take(&mut st.focus) && ready.is_some() {
                    r.request_focus();
                }
            });
        });
    });
    if send && !busy && ready.is_some() && !st.input.trim().is_empty() {
        orders.push(Order::Say { text: std::mem::take(&mut st.input), about: st.about.take() });
    }
    foot(ui, cx, chat, ag, orders);
}

/// Quem responde, quanto já gastou e a saída da conversa.
fn foot(ui: &mut egui::Ui, cx: &mut Ctx, chat: &Chat, ag: &Agent, orders: &mut Vec<Order>) {
    if chat.unsaved {
        aside(ui, icon::ALERT, "O arquivo da conversa não abriu: ela vale só até fechar o app.", SIGNAL);
    }
    if chat.long() {
        aside(ui, icon::ALERT, "A conversa ficou longa, e cada pergunta manda tudo de novo. Apagar e começar outra custa menos.", SIGNAL);
    }
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            if !chat.entries.is_empty() && !chat.erasing && link(ui, "Apagar conversa").clicked() {
                orders.push(Order::Erase { sure: false });
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let Some((p, model)) = chat::ready(ag) else {
                    // Antes da conversa, o convite está no meio da tela.
                    if !chat.entries.is_empty() && link(ui, "Ligar um provedor em Configurações").clicked() {
                        to_settings(ui, cx);
                    }
                    return;
                };
                let spent = ag.ledger.spent(p);
                let cost = match unit(p) {
                    Unit::Free => "sem custo".to_owned(),
                    Unit::Dollars => format!("{} neste mês", super::settings::dollars(spent.usd)),
                    Unit::Tokens => format!("{} neste mês", plural(spent.tokens.total() as i64, "token", "tokens")),
                };
                let name = if model.name.is_empty() { &model.id } else { &model.name };
                let r = ui.add(egui::Label::new(RichText::new(format!("{name}, {cost}")).color(FAINT).size(FS_LABEL)).truncate().sense(Sense::click()));
                if super::action_tip(r, "Trocar em Configurações", None).clicked() {
                    to_settings(ui, cx);
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De −170° a 170° são 20°, não 340°.
    #[test]
    fn o_ponteiro_vai_pelo_lado_mais_curto() {
        let ctx = egui::Context::default();
        let mut n = Needle { from: -2.97, to: -2.97, t0: -10.0 };
        n.aim(&ctx, 2.97);
        assert!((n.to - n.from).abs() < 0.4, "{} → {}", n.from, n.to);
        assert!((n.to.rem_euclid(TAU) - 2.97).abs() < 0.01);
        // Já apontando para lá, não recomeça.
        let t0 = n.t0;
        n.aim(&ctx, 2.97);
        assert_eq!(n.t0, t0);
    }
}
