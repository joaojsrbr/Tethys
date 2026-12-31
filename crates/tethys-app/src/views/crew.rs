//! O time principal fora da Oficina: no menu lateral ([`block`]), nos cards de Resonators e na ficha
//! ([`control`]). A Oficina publica quem está nele e o dano (`calc/glance.rs`); aqui só se lê e se
//! pede mudança por [`Action`].
//!
//! Quem entra vai do lugar em que foi escolhido até a vaga no menu ([`takeoff`]), e o dano só anda
//! quando a pessoa chega. Com "Reduzir movimento", troca direto.

use super::calc::{bits, menu_item};
use super::teams::SLOTS;
use super::*;
use crate::app::{Action, Store};
use crate::motion::{self, SETTLE, TRAVEL};
use egui::{pos2, vec2, Align2, Id, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

/// Quanto o dano leva para andar até o valor novo (s).
const COUNT: f32 = 0.5;

/// Uma vaga do time, na ordem em que se lê: a primeira é quem fecha a rotação.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Seat {
    /// A vaga na Oficina.
    pub slot: usize,
    pub id: Option<u32>,
    /// Parte do dano do time (`None` = sem conta para ela).
    pub share: Option<f64>,
}

/// O time principal neste momento.
#[derive(Clone, PartialEq, Debug)]
pub struct Glance {
    /// O principal do time: é dele que saem os guias de quem combina.
    pub lead: Option<u32>,
    pub seats: [Seat; SLOTS],
    /// Dano do time por rotação.
    pub dealt: f64,
}

impl Default for Glance {
    fn default() -> Self {
        Self { lead: None, seats: std::array::from_fn(|slot| Seat { slot, ..Default::default() }), dealt: 0.0 }
    }
}

impl Glance {
    /// O número de `id` no time e a vaga dela.
    pub fn seat(&self, id: u32) -> Option<(usize, Seat)> {
        self.seats.iter().position(|s| s.id == Some(id)).map(|i| (i + 1, self.seats[i]))
    }
    pub fn has(&self, id: u32) -> bool {
        self.seat(id).is_some()
    }
    pub fn count(&self) -> usize {
        self.seats.iter().filter(|s| s.id.is_some()).count()
    }
    pub fn full(&self) -> bool {
        self.count() == SLOTS
    }
}

fn key() -> Id {
    Id::unique("crew_glance")
}

pub fn publish(ctx: &egui::Context, g: Glance) {
    ctx.data_mut(|d| d.insert_temp(key(), Arc::new(g)));
}

pub fn read(ctx: &egui::Context) -> Arc<Glance> {
    ctx.data(|d| d.get_temp::<Arc<Glance>>(key())).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// O retrato que vai do card até a vaga
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Flight {
    id: u32,
    from: Rect,
    t0: f64,
}

fn flights() -> Id {
    Id::unique("crew_flights")
}

/// Onde cada pessoa do time está no menu neste quadro.
fn spots() -> Id {
    Id::unique("crew_spots")
}

/// Começo do quadro: o menu ainda não disse onde estão as vagas.
pub fn begin(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<HashMap<u32, Rect>>(spots()));
}

/// `id` saiu de `from` para o time.
pub fn takeoff(ctx: &egui::Context, id: u32, from: Rect) {
    if theme::reduced(ctx) {
        return;
    }
    let t0 = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let v = d.get_temp_mut_or_default::<Vec<Flight>>(flights());
        v.retain(|f| f.id != id);
        v.push(Flight { id, from, t0 });
    });
    ctx.request_repaint();
}

fn flying(ctx: &egui::Context, id: Option<u32>) -> bool {
    ctx.data(|d| d.get_temp::<Vec<Flight>>(flights())).is_some_and(|v| v.iter().any(|f| id.is_none_or(|id| f.id == id)))
}

/// Fim do quadro: pinta quem está a caminho, por cima de tudo. Sem o menu à vista não há para onde ir.
pub fn paint(ctx: &egui::Context, store: &Store) {
    let Some(mut v) = ctx.data(|d| d.get_temp::<Vec<Flight>>(flights())).filter(|v| !v.is_empty()) else { return };
    let to = ctx.data(|d| d.get_temp::<HashMap<u32, Rect>>(spots())).unwrap_or_default();
    let now = ctx.input(|i| i.time);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("crew_flight")));
    v.retain(|f| {
        let t = ((now - f.t0) as f32 / TRAVEL).max(0.0);
        // O quadro em que a pessoa entrou ainda não tem a vaga dela.
        let Some(to) = to.get(&f.id) else { return now - f.t0 < 0.1 };
        if t >= 1.0 {
            return false;
        }
        let e = motion::ease_out(t);
        let c = f.from.center().lerp(to.center(), e);
        let r = Rect::from_center_size(c, Vec2::splat(egui::lerp(f.from.width()..=to.width(), e)));
        if let Some((icon, tint)) = face(store, f.id) {
            p.circle_filled(c, r.width() / 2.0, CONTROL);
            if let Some(i) = icon {
                motion::paint_fit(ctx, &p, &store.asset_uri(&i), r, r.width() / 2.0, 1.0);
            }
            p.circle_stroke(c, r.width() / 2.0, Stroke::new(1.5, tint));
        }
        true
    });
    ctx.data_mut(|d| d.insert_temp(flights(), v));
    ctx.request_repaint();
}

/// O retrato e a cor do elemento.
fn face(store: &Store, id: u32) -> Option<(Option<String>, Color32)> {
    let lib = store.library.as_ref()?;
    let r = lib.resonator(id)?;
    Some((r.icon.clone(), element_color(&element_key(lib, r))))
}

fn name(store: &Store, id: u32) -> String {
    store.library.as_ref().and_then(|l| l.resonator(id)).map_or("—", |r| loc(&r.name)).to_owned()
}

pub fn percent(share: f64) -> String {
    format!("{}%", bits::short(share * 100.0))
}

/// O número da pessoa no time, numa bolinha.
fn number(p: &egui::Painter, c: Pos2, r: f32, n: usize, back: Color32) {
    p.circle(c, r, back, Stroke::new(1.0, LINE_STRONG));
    p.text(c, Align2::CENTER_CENTER, n.to_string(), bits::bold(r * 1.4), STAR);
}

// ---------------------------------------------------------------------------
// No menu lateral
// ---------------------------------------------------------------------------

/// O time embaixo do item Oficina (`row`): três retratos, a parte do dano de cada um e o dano por
/// rotação. `k` é a barra abrindo (0 = recolhida, os retratos em coluna) e `la` a opacidade dos textos.
pub fn block(ui: &mut egui::Ui, store: &Store, row: Rect, k: f32, la: f32, actions: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();
    let g = read(&ctx);
    let still = theme::reduced(&ctx);
    let back = theme::hex_color("#0C0C0E").unwrap_or(SHELL);
    if k > 0.05 {
        let w = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), bits::sans(FS_LABEL), FAINT).size().x;
        // Só com espaço: na barra estreita o nome da tela vem antes.
        if row.width() > w("Oficina") + w("Time principal") + 70.0 {
            ui.painter().text(pos2(row.right() - S2, row.center().y), Align2::RIGHT_CENTER, "Time principal", bits::sans(FS_LABEL), with_alpha(FAINT, la));
        }
    }
    const LINE_UP: f32 = 36.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), egui::lerp((LINE_UP * SLOTS as f32 + 4.0)..=100.0, k)), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let cell = rect.width() / SLOTS as f32;
    let d = egui::lerp(30.0..=44.0, k);
    let mut here: HashMap<u32, Rect> = HashMap::new();
    for (i, s) in g.seats.iter().enumerate() {
        // Quem muda de número anda até o lugar novo.
        let at = match s.id {
            Some(id) if !still => ctx.animate_value_with_time(Id::unique(("crew_at", id)), i as f32, SETTLE),
            _ => i as f32,
        };
        let c = pos2(rect.center().x, rect.top() + LINE_UP * (at + 0.5) + 2.0).lerp(pos2(rect.left() + cell * (at + 0.5), rect.top() + 28.0), k);
        let hit = Rect::from_center_size(c + vec2(0.0, 9.0 * k), vec2(egui::lerp(LINE_UP..=cell.min(76.0), k), egui::lerp(LINE_UP..=70.0, k)));
        let resp = ui.interact(hit, Id::unique(("crew_seat", s.id, s.slot)), Sense::click());
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
        let who = s.id.map(|id| name(store, id));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, who.as_deref().unwrap_or("Vaga livre")));
        ui.painter().rect_filled(hit, R_CONTROL, with_alpha(STAR, 0.05 * hov));
        motion::focus_ring(ui, &resp, hit, R_CONTROL);
        let r = Rect::from_center_size(c, Vec2::splat(d));
        let found = s.id.and_then(|id| face(store, id));
        match found.filter(|_| !flying(&ctx, s.id)) {
            Some((icon, tint)) => {
                avatar(ui, store, r, icon.as_deref(), with_alpha(tint, 0.7 + 0.3 * hov));
                let o = d * 0.36;
                number(ui.painter(), c + vec2(o, o), egui::lerp(6.5..=8.0, k), i + 1, back);
            }
            None => {
                dashed_circle(ui.painter(), c, d / 2.0 - 0.5, Stroke::new(1.0, mix(LINE_STRONG, MUTED, hov)));
                if s.id.is_none() {
                    theme::paint_icon(ui.painter(), c, theme::icon::PLUS, egui::lerp(12.0..=15.0, k), mix(FAINT, STAR, hov));
                }
            }
        }
        if let Some(id) = s.id {
            here.insert(id, r);
            if let Some(share) = s.share.filter(|_| k > 0.05) {
                ui.painter().text(pos2(c.x, r.bottom() + 5.0), Align2::CENTER_TOP, percent(share), bits::sans(FS_LABEL), with_alpha(mix(MUTED, STAR, hov), la));
            }
            resp.context_menu(|ui| {
                if ui.button("Abrir na Oficina").clicked() {
                    actions.push(Action::OpenMain(s.slot));
                    ui.close();
                }
                if ui.button("Tirar do time principal").clicked() {
                    actions.push(Action::LeaveTeam(id));
                    ui.close();
                }
            });
        }
        let resp = match (&who, s.share) {
            (Some(n), Some(share)) => rich_tip(resp, Some(&format!("{} do time principal", i + 1)), n, &format!("{} do dano. Abre a build na Oficina.", percent(share)), None),
            (Some(n), None) => action_tip(resp, n, None),
            (None, _) => action_tip(resp, "Vaga livre: escolher quem entra", None),
        };
        if resp.clicked() {
            actions.push(Action::OpenMain(s.slot));
        }
    }
    ctx.data_mut(|d| d.insert_temp(spots(), here));

    // O dano espera quem está a caminho e então anda até o valor novo.
    let kept = Id::unique("crew_goal");
    let goal = if flying(&ctx, None) { ctx.data(|d| d.get_temp(kept)).unwrap_or(g.dealt as f32) } else { g.dealt as f32 };
    ctx.data_mut(|d| d.insert_temp(kept, goal));
    let shown = ctx.animate_value_with_time(Id::unique("crew_dealt"), goal, if still { 0.0 } else { COUNT });
    if k <= 0.05 {
        return;
    }
    let y = rect.bottom() - 10.0;
    if g.count() == 0 {
        ui.painter().text(pos2(rect.center().x, y), Align2::CENTER_CENTER, "Escolha quem entra", bits::sans(FS_LABEL), with_alpha(MUTED, la));
    } else if goal > 0.0 {
        let n = ui.painter().layout_no_wrap(bits::dmg(shown as f64), bits::bold(FS_CONTROL), STAR);
        let t = ui.painter().layout_no_wrap("por rotação".into(), bits::sans(FS_LABEL), MUTED);
        let (nw, w) = (n.size().x, n.size().x + 6.0 + t.size().x);
        let x = rect.center().x - w / 2.0;
        let area = Rect::from_center_size(pos2(rect.center().x, y), vec2(w, 18.0));
        ui.painter().galley_with_override_text_color(pos2(x, y - n.size().y / 2.0), n, with_alpha(STAR, la));
        ui.painter().galley_with_override_text_color(pos2(x + nw + 6.0, y - t.size().y / 2.0 + 0.5), t, with_alpha(MUTED, la));
        let resp = ui.interact(area, Id::unique("crew_total"), Sense::hover());
        rich_tip(resp, None, "Dano do time por rotação", "Com as builds e o alvo que estão na Oficina.", None);
    }
}

// ---------------------------------------------------------------------------
// Nos cards e na ficha
// ---------------------------------------------------------------------------

/// Onde o controle mora: muda o tamanho do texto.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Card,
    /// Ao lado do nome, na ficha.
    Page,
    /// Só o ícone, onde não cabe texto.
    Icon,
}

const H: f32 = 26.0;

/// Está aberto o menu do controle de `id`?
pub fn open(ctx: &egui::Context, id: u32, place: Place) -> bool {
    egui::Popup::is_id_open(ctx, popup(id, place))
}

fn popup(id: u32, place: Place) -> Id {
    Id::unique(("crew_popup", id, place as u8))
}

fn label(g: &Glance, id: u32, place: Place) -> String {
    match (g.seat(id), place) {
        (_, Place::Icon) => String::new(),
        (Some(_), Place::Card) => "No time".into(),
        (Some((_, Seat { share: Some(s), .. })), Place::Page) => format!("No time principal · {} do dano", percent(s)),
        (Some(_), Place::Page) => "No time principal".into(),
        (None, Place::Card) => "Pôr no time".into(),
        (None, Place::Page) => "Pôr no time principal".into(),
    }
}

/// O tamanho que o controle vai ter.
pub fn size(p: &egui::Painter, id: u32, place: Place) -> Vec2 {
    let t = label(&read(p.ctx()), id, place);
    if t.is_empty() {
        return Vec2::splat(H);
    }
    vec2(p.layout_no_wrap(t, bits::sans(FS_LABEL), TEXT).size().x + H + 10.0, H)
}

/// Põe `id` no time principal, ou diz a posição dela e abre o que dá para fazer. `at` é o canto de cima
/// à esquerda e `from`, de onde o retrato parte.
#[allow(clippy::too_many_arguments)]
pub fn control(ui: &mut egui::Ui, store: &Store, actions: &mut Vec<Action>, id: u32, at: Pos2, place: Place, from: Rect, a: f32) -> Response {
    let g = read(ui.ctx());
    let r = Rect::from_min_size(at, size(ui.painter(), id, place));
    let resp = ui.interact(r, Id::unique(("crew_control", id, place as u8)), Sense::click());
    let text = label(&g, id, place);
    let member = g.seat(id);
    let tip = match (member, g.full()) {
        (Some(_), _) => "Abrir na Oficina ou tirar do time",
        (None, true) => "O time está cheio: escolher quem sai",
        (None, false) => "Pôr no time principal",
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if text.is_empty() { tip } else { &text }));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || open(ui.ctx(), id, place), motion::QUICK);
    let p = ui.painter();
    p.rect(r, H / 2.0, with_alpha(mix(SHELL, CONTROL, hov), 0.88 * a), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, MUTED, hov), a)), egui::StrokeKind::Inside);
    let c = pos2(r.left() + H / 2.0, r.center().y);
    match member {
        Some((n, _)) => {
            p.text(c, Align2::CENTER_CENTER, n.to_string(), bits::bold(FS_CONTROL), with_alpha(STAR, a));
        }
        None => {
            theme::paint_icon(p, c, theme::icon::PLUS, 14.0, with_alpha(mix(TEXT, STAR, hov), a));
        }
    }
    p.text(pos2(r.left() + H - 2.0, r.center().y), Align2::LEFT_CENTER, text, bits::sans(FS_LABEL), with_alpha(mix(TEXT, STAR, hov), a));
    motion::focus_ring(ui, &resp, r, (H / 2.0) as u8);

    if member.is_none() && !g.full() {
        if resp.clicked() {
            actions.push(Action::JoinTeam { id, slot: None, from });
        }
        return action_tip(resp, tip, None);
    }
    egui::Popup::menu(&resp).id(popup(id, place)).width(230.0).show(|ui| {
        ui.set_width(230.0);
        if let Some((_, s)) = member {
            if menu_item(ui, theme::icon::SLIDERS, "Abrir na Oficina", "", true).clicked() {
                actions.push(Action::OpenMain(s.slot));
            }
            if menu_item(ui, theme::icon::X, "Tirar do time principal", "", true).clicked() {
                actions.push(Action::LeaveTeam(id));
            }
            return;
        }
        ui.label(RichText::new("Entra no lugar de quem?").size(FS_LABEL).color(MUTED));
        for s in &g.seats {
            let Some(out) = s.id else { continue };
            if seat_row(ui, store, out, s.share).clicked() {
                actions.push(Action::JoinTeam { id, slot: Some(s.slot), from });
            }
        }
    });
    if open(ui.ctx(), id, place) { resp } else { action_tip(resp, tip, None) }
}

/// Alguém do time numa linha de menu.
fn seat_row(ui: &mut egui::Ui, store: &Store, id: u32, share: Option<f64>) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let who = name(store, id);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &who));
    let hov = bits::wash(ui, &resp, r, false);
    let (icon, tint) = face(store, id).unwrap_or((None, MUTED));
    avatar(ui, store, Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(26.0)), icon.as_deref(), with_alpha(tint, 0.7 + 0.3 * hov));
    let mut right = r.right() - S2;
    if let Some(s) = share {
        right = ui.painter().text(pos2(right, r.center().y), Align2::RIGHT_CENTER, percent(s), bits::sans(FS_LABEL), MUTED).left() - S2;
    }
    text_elided(ui.painter(), pos2(r.left() + 42.0, r.center().y - 8.0), &who, bits::sans(FS_CONTROL), mix(TEXT, STAR, hov), right - r.left() - 42.0);
    resp
}

/// O mesmo controle em linhas de menu de contexto.
pub fn context(ui: &mut egui::Ui, store: &Store, actions: &mut Vec<Action>, id: u32, from: Rect) {
    let g = read(ui.ctx());
    if let Some((_, s)) = g.seat(id) {
        if ui.button("Abrir na Oficina").clicked() {
            actions.push(Action::OpenMain(s.slot));
            ui.close();
        }
        if ui.button("Tirar do time principal").clicked() {
            actions.push(Action::LeaveTeam(id));
            ui.close();
        }
    } else if g.full() {
        for s in &g.seats {
            let Some(out) = s.id else { continue };
            if ui.button(format!("Pôr no time no lugar de {}", name(store, out))).clicked() {
                actions.push(Action::JoinTeam { id, slot: Some(s.slot), from });
                ui.close();
            }
        }
    } else if ui.button("Pôr no time principal").clicked() {
        actions.push(Action::JoinTeam { id, slot: None, from });
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_e_textos_de_quem_esta_no_time() {
        let seat = |slot, id, share| Seat { slot, id, share };
        let mut g = Glance { lead: Some(7), seats: [seat(0, Some(7), Some(0.732)), seat(2, Some(9), None), seat(1, None, None)], dealt: 1.0 };
        assert_eq!((g.seat(9).map(|s| (s.0, s.1.slot)), g.count(), g.full()), (Some((2, 2)), 2, false));
        assert_eq!(label(&g, 7, Place::Page), "No time principal · 73,2% do dano");
        assert_eq!(label(&g, 9, Place::Page), "No time principal");
        assert_eq!(label(&g, 5, Place::Card), "Pôr no time");
        g.seats[2].id = Some(5);
        assert!(g.full() && g.has(5));
        // Sem time nenhum, as três vagas continuam lá para escolher.
        assert_eq!(Glance::default().seats.map(|s| s.slot), [0, 1, 2]);
    }

    #[test]
    fn com_reduzir_movimento_ninguem_voa() {
        let ctx = egui::Context::default();
        takeoff(&ctx, 1, Rect::ZERO);
        assert!(flying(&ctx, Some(1)) && !flying(&ctx, Some(2)));
        ctx.data_mut(|d| d.insert_temp(Id::unique(theme::REDUCE_MOTION), true));
        takeoff(&ctx, 2, Rect::ZERO);
        assert!(!flying(&ctx, Some(2)));
    }
}
