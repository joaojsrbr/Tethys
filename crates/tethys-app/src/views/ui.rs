//! Controles do app: um desenho só para botão, chip segmentado, busca, interruptor, cabeçalho de
//! página, estado vazio com ação e "Desfazer". Tela nova usa estes, nunca `ui.button` cru.
//!
//! Foco de teclado, rolagem até o item e cursor de mão vêm de `motion::end_frame`, para tudo.

use super::*;
use crate::app::{Action, Ctx};
use egui::{pos2, vec2, Align, Align2, FontId, Key, Layout, Pos2};

// ---------------------------------------------------------------------------
// Botões
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Primary,
    Ghost,
}

/// Botão em cápsula com hover e pressão. Desabilitado vira sempre o fantasma apagado (o primário
/// claro desabilitado ficava um bloco branco com texto ilegível).
pub fn pill(ui: &mut egui::Ui, text: &str, kind: Btn, enabled: bool) -> Response {
    capsule(ui, text, kind, enabled, FS_CONTROL, 14.0, 34.0)
}

/// A mesma cápsula, menor: barras de ferramenta, linhas de painel e cards.
pub fn pill_small(ui: &mut egui::Ui, text: &str, kind: Btn, enabled: bool) -> Response {
    capsule(ui, text, kind, enabled, FS_LABEL, 11.0, 28.0)
}

/// Rótulo com ícone para [`pill`] e [`link`]: "⟳ Sincronizar".
pub fn with_icon(glyph: &str, text: &str) -> String {
    format!("{glyph} {text}")
}

fn is_glyph(c: char) -> bool {
    ('\u{e000}'..='\u{f8ff}').contains(&c)
}

/// Texto em que um ícone Lucide (área de uso privado) no começo ou no fim sai na fonte dele,
/// alinhado ao meio da linha.
fn label_job(text: &str, font: FontId, color: Color32) -> egui::text::LayoutJob {
    let fmt = |font_id: FontId| egui::TextFormat { font_id, color, valign: Align::Center, ..Default::default() };
    let icon = FontId::new(font.size, theme::icons());
    let gap = (font.size * 0.45).round();
    let mut j = egui::text::LayoutJob::default();
    let mut rest = text;
    let mut lead = 0.0;
    if let Some(c) = rest.chars().next().filter(|c| is_glyph(*c)) {
        j.append(&c.to_string(), 0.0, fmt(icon.clone()));
        rest = rest[c.len_utf8()..].trim_start();
        lead = gap;
    }
    let tail = rest.chars().next_back().filter(|c| is_glyph(*c));
    if let Some(c) = tail {
        rest = rest[..rest.len() - c.len_utf8()].trim_end();
    }
    if !rest.is_empty() {
        j.append(rest, lead, fmt(font));
    }
    if let Some(c) = tail {
        j.append(&c.to_string(), gap, fmt(icon));
    }
    j
}

/// O texto sem os ícones, para o leitor de tela.
fn spoken(text: &str) -> String {
    text.chars().filter(|c| !is_glyph(*c)).collect::<String>().trim().to_owned()
}

pub fn named(resp: &Response, enabled: bool, text: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, spoken(text)));
}

fn capsule(ui: &mut egui::Ui, text: &str, kind: Btn, enabled: bool, size: f32, pad: f32, h: f32) -> Response {
    let kind = if enabled { kind } else { Btn::Ghost };
    let font = FontId::new(size, if kind == Btn::Primary { theme::strong() } else { egui::FontFamily::Proportional });
    // PLACEHOLDER: a cor vem na pintura (layout com cor fixa ignora a cor do `galley`).
    let g = ui.painter().layout_job(label_job(text, font, Color32::PLACEHOLDER));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * pad, h), if enabled { Sense::click() } else { Sense::hover() });
    named(&resp, enabled, text);
    let hov = ui.ctx().animate_bool_with_time(resp.id, enabled && resp.hovered(), crate::motion::QUICK);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), enabled && resp.is_pointer_button_down_on(), crate::motion::PRESS);
    let r = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.03 * press));
    let a = if enabled { 1.0 } else { 0.45 };
    let p = ui.painter();
    let (fill, stroke, color) = match kind {
        Btn::Primary => (mix(with_alpha(STAR, 0.9), STAR, hov), Stroke::NONE, ON_SKY),
        Btn::Ghost => (with_alpha(STAR, (0.03 + 0.06 * hov) * a), Stroke::new(1.0, with_alpha(mix(LINE_STRONG, with_alpha(STAR, 0.5), hov), a)), with_alpha(mix(TEXT, STAR, hov), a)),
    };
    if kind == Btn::Primary && hov > 0.0 {
        crate::backdrop::radial(p, r.center(), r.size() * 0.9, with_alpha(STAR, 0.12 * hov));
    }
    p.rect(r, h / 2.0, fill, stroke, egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, color);
    crate::motion::focus_ring(ui, &resp, rect, (h / 2.0) as u8);
    resp
}

/// Ação em texto, sem moldura ("Limpar filtros", "Ver todas →").
pub fn link(ui: &mut egui::Ui, text: &str) -> Response {
    let g = ui.painter().layout_job(label_job(text, FontId::proportional(FS_LABEL), Color32::PLACEHOLDER));
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, 24.0), Sense::click());
    named(&resp, true, text);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    ui.painter().galley(r.center() - g.size() / 2.0, g, mix(SKY, STAR, hov));
    resp
}

/// Botão só de ícone, com o nome dele no tooltip.
pub fn icon_btn(ui: &mut egui::Ui, glyph: &str, tip: &str, keys: Option<&str>, enabled: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    let hov = ui.ctx().animate_bool_with_time(resp.id, enabled && resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, R_CONTROL, with_alpha(STAR, 0.03 + 0.06 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    theme::paint_icon(p, r.center(), glyph, 14.0, if enabled { mix(MUTED, STAR, hov) } else { with_alpha(FAINT, 0.6) });
    action_tip(resp, tip, keys)
}

/// Plaquinha (texto pequeno sobre fundo escuro).
pub fn badge(p: &egui::Painter, at: Pos2, text: &str, color: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_owned(), FontId::proportional(FS_LABEL - 1.0), color);
    let r = Rect::from_min_size(at, g.size() + vec2(12.0, 6.0));
    p.rect(r, 10.0, with_alpha(BASE, 0.82), Stroke::new(1.0, with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
    p.galley(r.min + vec2(6.0, 3.0), g, color);
    r
}

/// Contorno tracejado de um retângulo (vaga vazia).
pub fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, stroke, 6.0, 5.0));
}

/// Contorno tracejado de um círculo (vaga vazia de retrato ou de peça).
pub fn dashed_circle(p: &egui::Painter, c: Pos2, r: f32, stroke: Stroke) {
    let pts: Vec<Pos2> = (0..=48).map(|i| c + Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU) * r).collect();
    p.extend(egui::Shape::dashed_line(&pts, stroke, 4.0, 3.5));
}

/// Segmentado com o marcador deslizando entre as opções; devolve o índice escolhido.
pub fn segmented(ui: &mut egui::Ui, id: &str, labels: &[&str], sel: usize) -> Option<usize> {
    choice(ui, &Choice { id, labels, sel: Some(sel), ..Default::default() })
}

/// Um segmentado sob medida.
pub struct Choice<'a> {
    pub id: &'a str,
    pub labels: &'a [&'a str],
    /// `None` = nenhuma das opções descreve o que está em uso.
    pub sel: Option<usize>,
    /// Largura a dividir entre as opções. `None` = cada uma do tamanho do texto.
    pub width: Option<f32>,
    pub height: f32,
    pub size: f32,
    /// Por que não dá para escolher agora.
    pub off: Option<&'a str>,
}

impl Default for Choice<'_> {
    fn default() -> Self {
        Choice { id: "", labels: &[], sel: None, width: None, height: 36.0, size: FS_CONTROL, off: None }
    }
}

/// [`segmented`] com medida própria, sem escolha ou desligado. Em foco, ← e → escolhem a opção vizinha.
pub fn choice(ui: &mut egui::Ui, c: &Choice) -> Option<usize> {
    let font = FontId::proportional(c.size);
    let n = c.labels.len();
    let pad = c.size * 1.08;
    let mut ws: Vec<f32> = c.labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), TEXT).size().x + 2.0 * pad).collect();
    if let Some(w) = c.width {
        let more = (w - 6.0 - ws.iter().sum::<f32>()) / n as f32;
        ws.iter_mut().for_each(|x| *x += more);
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ws.iter().sum::<f32>() + 6.0, c.height), Sense::hover());
    let a = if c.off.is_some() { 0.4 } else { 1.0 };
    let round = c.height / 2.0;
    ui.painter().rect(rect, round, with_alpha(BASE, 0.6), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let xs: Vec<f32> = ws
        .iter()
        .scan(rect.left() + 3.0, |x, w| {
            let at = *x;
            *x += w;
            Some(at)
        })
        .collect();
    let key = egui::Id::unique(("teams_seg", c.id));
    // Sem escolha o marcador some onde estava, e volta já no lugar novo.
    let shown = ui.ctx().animate_bool_with_time(key.with("on"), c.sel.is_some(), crate::motion::QUICK);
    let last = ui.ctx().data(|d| d.get_temp::<usize>(key.with("last"))).unwrap_or(0).min(n - 1);
    let sel = c.sel.unwrap_or(last);
    ui.ctx().data_mut(|d| d.insert_temp(key.with("last"), sel));
    let k = ui.ctx().animate_value_with_time(key, sel as f32, if shown < 0.5 { 0.0 } else { crate::motion::SETTLE });
    let i0 = (k.floor() as usize).min(n - 1);
    let i1 = (i0 + 1).min(n - 1);
    let f = k - i0 as f32;
    let mx = egui::lerp(xs[i0]..=xs[i1], f);
    let mw = egui::lerp(ws[i0]..=ws[i1], f);
    ui.painter().rect_filled(Rect::from_min_size(pos2(mx, rect.top() + 3.0), vec2(mw, rect.height() - 6.0)), round - 3.0, with_alpha(ACTIVE, shown * a));
    let mut out = None;
    for (i, l) in c.labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(xs[i], rect.top()), vec2(ws[i], rect.height()));
        let on = c.sel == Some(i);
        let id = |i: usize| egui::Id::unique(("teams_seg_btn", c.id, i));
        let resp = ui.interact(r, id(i), if c.off.is_some() { Sense::hover() } else { Sense::click() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, c.off.is_none(), on, *l));
        let hov = ui.ctx().animate_bool_with_time(resp.id, c.off.is_none() && resp.hovered(), crate::motion::QUICK);
        let lit = (1.0 - (k - i as f32).abs()).clamp(0.0, 1.0) * shown;
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *l, font.clone(), with_alpha(mix(mix(MUTED, TEXT, hov), STAR, lit), a));
        crate::motion::focus_ring(ui, &resp, r.shrink2(vec2(2.0, 4.0)), (round - 5.0) as u8);
        if resp.clicked() && !on {
            out = Some(i);
        }
        if resp.has_focus() {
            let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
            let step = ui.input(|i| i.key_pressed(egui::Key::ArrowRight) as usize + (n - 1) * i.key_pressed(egui::Key::ArrowLeft) as usize) % n;
            if step > 0 {
                let to = (i + step) % n;
                ui.memory_mut(|m| m.request_focus(id(to)));
                out = Some(to);
            }
        }
        if let Some(why) = c.off {
            super::action_tip(resp, why, None);
        }
    }
    out
}

/// O desenho do interruptor em `r`, com `k` de 0 (desligado) a 1.
pub fn paint_switch(p: &egui::Painter, r: Rect, k: f32, a: f32) {
    let round = r.height() / 2.0;
    p.rect(r, round, with_alpha(mix(CONTROL, STAR, k), a), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    p.circle_filled(pos2(egui::lerp((r.left() + round)..=(r.right() - round), k), r.center().y), round - 3.0, with_alpha(mix(MUTED, ON_SKY, k), a));
}

/// O interruptor; devolve true se mudou.
pub fn switch(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    paint_switch(ui.painter(), r, k, if ui.is_enabled() { 1.0 } else { 0.4 });
    crate::motion::focus_ring(ui, &resp, r, 11);
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

// ---------------------------------------------------------------------------
// Arquivo de fora
// ---------------------------------------------------------------------------

/// Área tracejada que recebe arquivos: soltar vale na tela toda, clicar abre o seletor.
pub fn drop_zone(ui: &mut egui::Ui, size: Vec2, title: &str, sub: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect_filled(r, R_PANEL, with_alpha(STAR, 0.02 + 0.03 * hov));
    dashed_rect(p, r.shrink(1.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.7), hov)));
    let t = p.layout_no_wrap(title.to_owned(), FontId::new(if size.y > 120.0 { FS_PANEL_TITLE } else { FS_CONTROL }, theme::strong()), STAR);
    let mut job = egui::text::LayoutJob::simple(sub.to_owned(), FontId::proportional(FS_LABEL), MUTED, (size.x - 2.0 * S4).min(460.0));
    job.halign = Align::Center;
    let s = p.layout_job(job);
    let y = r.center().y - (t.size().y + S1 + s.size().y) / 2.0;
    let below = y + t.size().y + S1;
    p.galley(pos2(r.center().x - t.size().x / 2.0, y), t, STAR);
    p.galley(pos2(r.center().x, below), s, MUTED);
    crate::motion::focus_ring(ui, &resp, r, R_PANEL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Por cima da tela enquanto um arquivo passa arrastado: onde soltar e o que ela aceita.
pub fn drop_veil(ui: &egui::Ui, title: &str, sub: &str) {
    let r = ui.max_rect().shrink(S3);
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("ui_soltar")));
    p.rect_filled(r, R_PANEL, with_alpha(BASE, 0.88));
    dashed_rect(&p, r.shrink(1.0), Stroke::new(1.5, with_alpha(STAR, 0.7)));
    p.text(r.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, title, FontId::new(FS_READOUT, theme::strong()), STAR);
    p.text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, sub, FontId::proportional(FS_CONTROL), MUTED);
}

// ---------------------------------------------------------------------------
// Busca
// ---------------------------------------------------------------------------

/// Campo de busca: "/" foca (sem nenhum campo em uso), Esc limpa e sai, e um x limpa pelo mouse.
pub fn search_field(ui: &mut egui::Ui, query: &mut String, hint: &str, width: f32) -> Response {
    let margin = egui::Margin { left: S2 as i8, right: if query.is_empty() { S2 as i8 } else { 26 }, top: 6, bottom: 6 };
    // No celular não há tecla "/" para ensinar.
    let hint = if theme::compact(ui.ctx()) { hint.to_owned() } else { format!("{hint}   /") };
    let te = egui::TextEdit::singleline(query).hint_text(theme::ic_ui(ui, theme::icon::SEARCH, &hint, None)).desired_width(width).margin(margin);
    let resp = ui.add(te);
    if !query.is_empty() {
        let c = pos2(resp.rect.right() - 13.0, resp.rect.center().y);
        // Fora da ordem do Tab: pelo teclado, Esc já limpa.
        let x = ui.interact(Rect::from_center_size(c, Vec2::splat(20.0)), resp.id.with("clear"), Sense::CLICK);
        theme::paint_icon(ui.painter(), c, theme::icon::X, 12.0, if x.hovered() { STAR } else { MUTED });
        if x.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if action_tip(x, "Limpar a busca", Some("Esc")).clicked() {
            query.clear();
        }
    }
    if !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(Key::Slash) && !i.modifiers.any()) {
        // Sem isto a própria "/" entraria no campo que acabou de ganhar o foco.
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "/")));
        resp.request_focus();
    }
    if (resp.has_focus() || resp.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape)) {
        query.clear();
        resp.surrender_focus();
    }
    resp
}

/// Menu de ordenação das listas.
pub fn sort_menu<T: PartialEq + Copy>(ui: &mut egui::Ui, salt: &str, sel: &mut T, options: &[(T, &str)]) {
    let now = options.iter().find(|o| o.0 == *sel).map_or("", |o| o.1);
    let r = egui::ComboBox::from_id_salt(salt).selected_text(now).show_ui(ui, |ui| {
        for (v, name) in options {
            ui.selectable_value(sel, *v, *name);
        }
    });
    action_tip(r.response, "Ordenar por", None);
}

/// Controles à direita do título de uma lista, iguais em todas: grade, ordenação (`sort`), busca e
/// "Limpar filtros" quando há algum. Devolve true quando pedem para limpar.
pub fn list_tools(ui: &mut egui::Ui, grid: &mut u8, sort: impl FnOnce(&mut egui::Ui), query: &mut String, hint: &str, filtered: bool) -> bool {
    grid_toggle(ui, grid);
    ui.add_space(S2);
    sort(ui);
    ui.add_space(S1);
    if theme::compact(ui.ctx()) {
        // A busca toma o que sobra; "Limpar filtros" vira só o ícone, para caber.
        let clear = filtered && icon_btn(ui, theme::icon::X, "Limpar filtros", None, true).clicked();
        let w = ui.available_width();
        search_field(ui, query, hint, w);
        return clear;
    }
    let w = search_w(ui, 260.0);
    search_field(ui, query, hint, w);
    filtered && link(ui, &with_icon(theme::icon::X, "Limpar filtros")).clicked()
}

// ---------------------------------------------------------------------------
// Listas de cards pelo teclado
// ---------------------------------------------------------------------------

/// Setas numa lista de cards. A primeira seta põe o foco no último item aberto (ou no primeiro à
/// vista); dali em diante o próprio egui anda pelos vizinhos e Enter abre. O anel e a rolagem até
/// o item vêm de `motion::end_frame`.
pub struct ListKeys {
    id: egui::Id,
    /// Uma seta foi apertada com nada em foco.
    arm: bool,
    last: Option<u64>,
    first: Option<egui::Id>,
    back: Option<egui::Id>,
}

impl ListKeys {
    pub fn begin(ui: &egui::Ui, key: &str) -> Self {
        let ctx = ui.ctx();
        let id = egui::Id::unique(("list_keys", key));
        // O foco pedido no quadro anterior entra agora: no mesmo quadro da seta, o egui já
        // andaria um item a mais.
        let go = ctx.data_mut(|d| {
            let go = d.get_temp::<egui::Id>(id.with("go"));
            d.remove::<egui::Id>(id.with("go"));
            go
        });
        if let Some(w) = go {
            ctx.memory_mut(|m| m.request_focus(w));
            crate::motion::keyboard_on(ctx);
        }
        let arrow = ui.input(|i| !i.modifiers.any() && [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight].iter().any(|k| i.key_pressed(*k)));
        let arm = arrow && go.is_none() && ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ctx);
        Self { id, arm, last: ctx.data(|d| d.get_temp(id)), first: None, back: None }
    }

    /// Chame para cada item, antes de pular os que estão fora da vista.
    pub fn item(&mut self, ui: &egui::Ui, item: u32, resp: &Response) {
        if resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(self.id, item as u64));
        }
        if self.arm {
            if self.first.is_none() && ui.is_rect_visible(resp.rect) {
                self.first = Some(resp.id);
            }
            if self.last == Some(item as u64) {
                self.back = Some(resp.id);
            }
        }
    }

    pub fn end(self, ctx: &egui::Context) {
        if let Some(w) = self.back.or(self.first) {
            ctx.data_mut(|d| d.insert_temp(self.id.with("go"), w));
            ctx.request_repaint();
        }
    }
}

/// Guarda a ordem mostrada numa lista (filtrada e ordenada), para a ficha andar por ela.
pub fn list_order(ctx: &egui::Context, key: &str, ids: impl Iterator<Item = u32>) {
    let ids: std::sync::Arc<Vec<u32>> = std::sync::Arc::new(ids.collect());
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("list_order", key)), ids));
}

/// Quem vem antes e depois de `id` na última ordem mostrada (ou em `all`, se a ficha foi aberta
/// sem passar pela lista ou por um item fora do filtro).
pub fn list_around(ctx: &egui::Context, key: &str, id: u32, all: impl Iterator<Item = u32>) -> (Option<u32>, Option<u32>) {
    let shown = ctx.data(|d| d.get_temp::<std::sync::Arc<Vec<u32>>>(egui::Id::unique(("list_order", key))));
    match shown.filter(|v| v.contains(&id)) {
        Some(v) => around(&v, id),
        None => around(&all.collect::<Vec<_>>(), id),
    }
}

fn around(v: &[u32], id: u32) -> (Option<u32>, Option<u32>) {
    let Some(i) = v.iter().position(|x| *x == id) else { return (None, None) };
    (i.checked_sub(1).and_then(|k| v.get(k)).copied(), v.get(i + 1).copied())
}

/// Os botões ‹ › de uma ficha, com o nome de quem vem no tooltip; ← e → fazem o mesmo quando
/// nada está em foco. Num layout da direita para a esquerda. Devolve para quem ir.
pub fn page_steps(ui: &mut egui::Ui, (prev, next): (Option<u32>, Option<u32>), name: impl Fn(u32) -> String) -> Option<u32> {
    let mut go = None;
    ui.spacing_mut().item_spacing.x = S1;
    for (to, glyph, key, k, none) in [
        (next, theme::icon::CHEVRON_RIGHT, "→", Key::ArrowRight, "Este é o último da lista"),
        (prev, theme::icon::CHEVRON_LEFT, "←", Key::ArrowLeft, "Este é o primeiro da lista"),
    ] {
        let tip = to.map_or(none.to_owned(), &name);
        let hit = icon_btn(ui, glyph, &tip, to.map(|_| key), to.is_some()).clicked();
        let pressed = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| !i.modifiers.any() && i.key_pressed(k));
        if hit || pressed {
            go = to.or(go);
        }
    }
    go
}

/// Duas colunas que terminam na mesma altura e empilham em janela estreita. Cada lado recebe o
/// quanto o último painel dele precisa crescer para empatar com o outro.
pub fn two_cols(ui: &mut egui::Ui, key: &str, ratio: f32, left: impl FnOnce(&mut egui::Ui, f32), right: impl FnOnce(&mut egui::Ui, f32)) {
    let w = ui.available_width();
    if w < 820.0 {
        left(ui, 0.0);
        ui.add_space(S4);
        right(ui, 0.0);
        return;
    }
    let id = egui::Id::unique(("two_cols", key));
    let extra: [f32; 2] = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let lw = ((w - S4) * ratio).floor();
    let mut own = [0.0; 2];
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S4;
        let mut col = |ui: &mut egui::Ui, i: usize, w: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            let r = ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                add(ui);
            });
            own[i] = r.response.rect.height() - extra[i];
        };
        let (mut left, mut right) = (Some(left), Some(right));
        col(ui, 0, lw, &mut |ui| if let Some(f) = left.take() { f(ui, extra[0]) });
        col(ui, 1, w - S4 - lw, &mut |ui| if let Some(f) = right.take() { f(ui, extra[1]) });
    });
    let tall = own[0].max(own[1]);
    let want = own.map(|h| (tall - h).round());
    if want.iter().zip(extra).any(|(a, b)| (a - b).abs() > 1.0) {
        ui.ctx().data_mut(|d| d.insert_temp(id, want));
        ui.ctx().request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Página
// ---------------------------------------------------------------------------

/// Cabeçalho de página: título, uma linha de apoio e as ações à direita (embaixo, no celular).
pub fn page_header(ui: &mut egui::Ui, title: &str, sub: &str, actions: impl FnOnce(&mut egui::Ui)) {
    let head = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.y = S1;
        ui.label(theme::title(title, FS_PAGE));
        if !sub.is_empty() {
            ui.add(egui::Label::new(RichText::new(sub).color(MUTED)).wrap());
        }
    };
    if theme::compact(ui.ctx()) {
        ui.vertical(head);
        ui.add_space(S2);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S2);
            actions(ui);
        });
    } else {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = S2;
                actions(ui);
                ui.add_space(S3);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(ui.available_width());
                    head(ui);
                });
            });
        });
    }
}

/// Título de seção: mais forte que a descrição (hierarquia), descrição logo abaixo.
pub fn section_title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(theme::title(title, FS_PANEL_TITLE));
    if !sub.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(sub).color(MUTED).size(FS_LABEL));
    }
    ui.add_space(S3);
}

/// Sem biblioteca: diz o que falta e resolve ali mesmo, sem mandar para outra tela.
pub fn empty_sync(ui: &mut egui::Ui, cx: &mut Ctx, title: &str, body: &str) {
    empty_state(ui, title, body);
    ui.add_space(S3);
    if cx.sync.running {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(16.0).color(SKY));
            ui.label(RichText::new("Sincronizando: a tela se preenche sozinha quando terminar.").color(MUTED));
        });
    } else if pill(ui, &with_icon(theme::icon::REFRESH, "Sincronizar agora"), Btn::Primary, true).clicked() {
        cx.actions.push(Action::Sync { force_assets: false });
    }
    ui.add_space(S2);
}

/// A página inteira sem biblioteca (título + painel com [`empty_sync`]).
pub fn empty_page(ui: &mut egui::Ui, cx: &mut Ctx, page: &str, title: &str, body: &str) {
    page_frame(ui).show(ui, |ui| {
        page_header(ui, page, "", |_| {});
        ui.add_space(S4);
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_sync(ui, cx, title, body);
        });
    });
}

/// Filtro que não deixou nada: true quando a pessoa pede para limpar.
pub fn empty_filtered(ui: &mut egui::Ui, title: &str, body: &str) -> bool {
    empty_state(ui, title, body);
    ui.add_space(S3);
    pill(ui, &with_icon(theme::icon::X, "Limpar filtros"), Btn::Ghost, true).clicked()
}

// ---------------------------------------------------------------------------
// Desfazer
// ---------------------------------------------------------------------------

/// Quanto o aviso fica na tela (s). Com o mouse em cima, não some.
const UNDO_FOR: f64 = 8.0;
/// Os últimos segundos dele, apagando.
const UNDO_FADE: f64 = 0.3;

#[derive(Clone)]
struct Undo {
    key: &'static str,
    text: String,
    left: f64,
    /// Quando `left` foi descontado pela última vez.
    seen: f64,
    asked: bool,
}

fn undo_id() -> egui::Id {
    egui::Id::unique("ui_undo")
}

/// Guarda o que havia antes de uma ação e mostra "… · Desfazer" (também Ctrl+Z). A tela pega de
/// volta com [`undo_take`]. Um aviso por vez: o novo toma o lugar do anterior.
pub fn undo_offer<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &'static str, text: impl Into<String>, before: T) {
    let u = Undo { key, text: text.into(), left: UNDO_FOR, seen: ctx.input(|i| i.time), asked: false };
    ctx.data_mut(|d| {
        d.insert_temp(undo_id(), Some(u));
        d.insert_temp(undo_id().with(key), before);
    });
    ctx.request_repaint();
}

/// O estado de antes, se a pessoa pediu para desfazer a ação `key`.
pub fn undo_take<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &'static str) -> Option<T> {
    let asked = ctx.data(|d| d.get_temp::<Option<Undo>>(undo_id())).flatten().is_some_and(|u| u.asked && u.key == key);
    if !asked {
        return None;
    }
    undo_clear(ctx);
    ctx.data_mut(|d| {
        let before = d.get_temp::<T>(undo_id().with(key));
        d.remove::<T>(undo_id().with(key));
        before
    })
}

pub fn undo_clear(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Undo>>(undo_id(), None));
}

/// Desenha o aviso; o app chama no fim do quadro, por cima de tudo.
pub fn undo_toast(ctx: &egui::Context) {
    let Some(mut u) = ctx.data(|d| d.get_temp::<Option<Undo>>(undo_id())).flatten() else { return };
    if u.asked {
        return;
    }
    let screen = ctx.content_rect();
    let k = (((UNDO_FOR - u.left) as f32) / crate::motion::SETTLE).clamp(0.0, 1.0);
    let fade = ((u.left / UNDO_FADE) as f32).clamp(0.0, 1.0);
    let rise = if theme::reduced(ctx) { 0.0 } else { 10.0 * (1.0 - crate::motion::ease_out(k)) };
    let out = egui::Area::new(undo_id().with("area"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(screen.center().x, screen.bottom() - S5 + rise))
        .show(ctx, |ui| {
            ui.multiply_opacity(fade);
            egui::Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, LINE_STRONG))
                .corner_radius(R_PANEL)
                .inner_margin(egui::Margin::symmetric(S3 as i8, S2 as i8))
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(&u.text).color(TEXT)).extend());
                        ui.add_space(S2);
                        action_tip(pill_small(ui, "Desfazer", Btn::Ghost, true), "Volta como estava", Some("Ctrl+Z")).clicked()
                    })
                    .inner
                })
                .inner
        });
    let z = !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Z)));
    u.asked = out.inner || z;
    let now = ctx.input(|i| i.time);
    if !out.response.contains_pointer() {
        u.left -= now - u.seen;
    }
    u.seen = now;
    let left = u.left;
    let gone = u.left <= 0.0;
    ctx.data_mut(|d| d.insert_temp(undo_id(), (!gone).then_some(u)));
    if k < 1.0 || left < UNDO_FADE {
        ctx.request_repaint();
    } else {
        // Parado, nada muda até a hora de apagar.
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left - UNDO_FADE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desfazer_so_devolve_a_quem_pediu() {
        let ctx = egui::Context::default();
        undo_offer(&ctx, "a", "Apagado", vec![1, 2]);
        assert_eq!(undo_take::<Vec<i32>>(&ctx, "a"), None);
        let mut u = ctx.data(|d| d.get_temp::<Option<Undo>>(undo_id())).flatten().unwrap();
        u.asked = true;
        ctx.data_mut(|d| d.insert_temp(undo_id(), Some(u)));
        assert_eq!(undo_take::<Vec<i32>>(&ctx, "b"), None);
        assert_eq!(undo_take::<Vec<i32>>(&ctx, "a"), Some(vec![1, 2]));
        assert_eq!(undo_take::<Vec<i32>>(&ctx, "a"), None);
    }

    #[test]
    fn vizinhos_seguem_a_lista_mostrada() {
        let ctx = egui::Context::default();
        list_order(&ctx, "x", [3, 1, 2].into_iter());
        assert_eq!(list_around(&ctx, "x", 1, [1, 2, 3].into_iter()), (Some(3), Some(2)));
        assert_eq!(list_around(&ctx, "x", 3, [1, 2, 3].into_iter()), (None, Some(1)));
        // Fora do filtro: vale a lista inteira.
        assert_eq!(list_around(&ctx, "x", 9, [8, 9].into_iter()), (Some(8), None));
    }

    #[test]
    fn texto_falado_sem_icone() {
        assert_eq!(spoken(&with_icon(theme::icon::REFRESH, "Sincronizar agora")), "Sincronizar agora");
    }
}
