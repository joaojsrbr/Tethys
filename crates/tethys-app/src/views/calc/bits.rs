//! Peças pequenas da Oficina: os números, o número que se edita no lugar, barras, arte de eco e
//! de arma, e os nomes das parcelas da conta.

use super::super::*;
use super::draft;
use crate::app::Store;
use crate::motion::QUICK;
use egui::{pos2, vec2, FontId, Id, Key};
use tethys_calc::effect::{Effect, Kinds, Status, Trigger, Who};
use tethys_calc::formula::Zone;
use tethys_calc::kit::Src;
use tethys_calc::run::{Piece, Run};
use tethys_sync::model::{Echo, Library, Weapon};

// ---------------------------------------------------------------------------
// Números
// ---------------------------------------------------------------------------

/// Um número com `n` casas, com vírgula.
pub fn dec(v: f64, n: usize) -> String {
    format!("{v:.n$}").replace('.', ",")
}

/// Sem casa à toa: "62", "6,3".
pub fn short(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    dec(r, usize::from((r - r.round()).abs() > 0.04))
}

/// Inteiro com ponto de milhar.
pub fn full(v: f64) -> String {
    fmt_thousands(v.round().max(0.0) as u64)
}

/// Dano em tamanho de leitura: "1.234", "245 mil", "12,34 mi".
pub fn dmg(v: f64) -> String {
    match v {
        v if v >= 1e6 => format!("{} mi", dec(v / 1e6, 2)),
        v if v >= 1e5 => format!("{} mil", full(v / 1e3)),
        v => full(v),
    }
}

/// Uma mudança, como fração: "+4,2%", "−1,0%", "0%".
pub fn gain(x: f64) -> String {
    let p = x * 100.0;
    if p.abs() < 0.05 {
        return "0%".into();
    }
    let n = if p.abs() >= 100.0 { 0 } else { 1 };
    format!("{}{}%", if p > 0.0 { "+" } else { "−" }, dec(p.abs(), n))
}

/// "1ª rotação", "2ª à 4ª rotação".
pub fn lap_name(run: &tethys_calc::run::Run, lap: usize) -> String {
    let from = run.laps.iter().take(lap).map(|l| l.times).sum::<u32>() + 1;
    match run.laps.get(lap).map_or(1, |l| l.times) {
        1 => format!("{from}ª rotação"),
        n => format!("{from}ª à {}ª rotação", from + n - 1),
    }
}

/// Só o ganho tem cor. Numa lista quase tudo rende menos do que já está em uso, e isso não é erro:
/// o sinal de menos e a ordem já dizem.
pub fn gain_color(x: f64) -> Color32 {
    match x {
        x if x > 0.0005 => CALM,
        x if x < -0.0005 => MUTED,
        _ => FAINT,
    }
}

/// O valor de um bônus na unidade dele: "12%", "150".
pub fn worth(zone: Zone, v: f64) -> String {
    let sign = if v < 0.0 { "−" } else { "" };
    if zone.flat() { format!("{sign}{}", full(v.abs())) } else { format!("{sign}{}%", short(v.abs())) }
}

/// O número que anda até o valor novo. Com o ponteiro apertado (arrastando um número) ele não
/// atrasa: quem edita vê o valor de agora.
pub fn rolling(ctx: &egui::Context, id: Id, v: f64) -> f64 {
    let hold = ctx.input(|i| i.pointer.any_down()) || theme::reduced(ctx) || crate::motion::keyboard_nav(ctx);
    let t = if hold { 0.0 } else { crate::motion::SETTLE };
    ctx.animate_value_with_time(id, v as f32, t) as f64
}

// ---------------------------------------------------------------------------
// O número que se edita no lugar
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Unit {
    Int,
    Pct,
}

/// Como o número aparece. Mexido, ele vira uma plaquinha clara: dá para ver o que é da pessoa.
#[derive(Clone, Copy)]
pub struct Field {
    pub unit: Unit,
    pub range: (f64, f64),
    /// Quanto muda por ponto arrastado (e por seta, quando está em edição).
    pub speed: f64,
    pub edited: bool,
    pub size: f32,
    pub color: Color32,
}

impl Field {
    pub fn int(lo: u32, hi: u32) -> Field {
        Field { unit: Unit::Int, range: (lo as f64, hi as f64), speed: 0.25, edited: false, size: FS_CONTROL, color: STAR }
    }
    pub fn pct(hi: f64) -> Field {
        Field { unit: Unit::Pct, range: (0.0, hi), speed: 0.1, edited: false, size: FS_CONTROL, color: STAR }
    }
    pub fn of(zone: Zone) -> Field {
        if zone.flat() { Field { speed: 5.0, ..Field::int(0, 99_999) } } else { Field::pct(999.0) }
    }
    pub fn edited(self, edited: bool) -> Field {
        Field { edited, ..self }
    }
    pub fn size(self, size: f32) -> Field {
        Field { size, ..self }
    }
    fn write(self, v: f64) -> String {
        let sign = if v < 0.0 { "−" } else { "" };
        match self.unit {
            Unit::Int => format!("{sign}{}", full(v.abs())),
            Unit::Pct => format!("{sign}{}%", short(v.abs())),
        }
    }
}

/// O que a pessoa digitou: "1.990", "24,3%", "+12". O ponto separa milhar nos inteiros.
pub fn parse(unit: Unit, s: &str) -> Option<f64> {
    let s: String = s.replace('−', "-").chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    let s = match unit {
        Unit::Int => s.replace('.', "").replace(',', "."),
        Unit::Pct => s.replace(',', "."),
    };
    s.parse().ok()
}

/// Puxe para os lados ou clique e digite. O valor só muda ao terminar de digitar.
pub fn field(ui: &mut egui::Ui, id: Id, v: &mut f64, f: Field) -> Response {
    let out = ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
        let ink = if f.edited { ON_SKY } else { f.color };
        let s = ui.style_mut();
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(f.size, theme::strong()));
        s.drag_value_text_style = egui::TextStyle::Button;
        s.spacing.button_padding = vec2(if f.edited { 5.0 } else { 2.0 }, 1.0);
        s.spacing.interact_size = vec2(12.0, f.size + 8.0);
        s.visuals.text_edit_bg_color = Some(CONTROL);
        let w = &mut s.visuals.widgets;
        for (x, hov) in [(&mut w.inactive, false), (&mut w.hovered, true), (&mut w.active, true)] {
            x.weak_bg_fill = match (f.edited, hov) {
                (true, _) => STAR,
                (false, true) => with_alpha(STAR, 0.08),
                _ => Color32::TRANSPARENT,
            };
            x.bg_stroke = Stroke::NONE;
            x.fg_stroke = Stroke::new(1.0, ink);
            x.corner_radius = CornerRadius::same(4);
        }
        ui.add(
            egui::DragValue::new(v)
                .range(f.range.0..=f.range.1)
                .speed(f.speed)
                .update_while_editing(false)
                .custom_formatter(move |v, _| f.write(v))
                .custom_parser(move |s| parse(f.unit, s)),
        )
    });
    let r = out.inner;
    if !f.edited && !r.has_focus() {
        let k = ui.ctx().animate_bool_with_time(id.with("line"), r.hovered() || r.dragged(), QUICK);
        ui.painter().hline(r.rect.x_range().shrink(2.0), r.rect.bottom() - 1.0, Stroke::new(1.0, mix(LINE_STRONG, STAR, k)));
    }
    crate::motion::focus_ring(ui, &r, r.rect, 4);
    r
}

/// O mesmo número num lugar marcado, encostado à esquerda (`right` = à direita).
pub fn field_at(ui: &mut egui::Ui, rect: Rect, right: bool, id: Id, v: &mut f64, f: Field) -> Response {
    let layout = if right { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    let mut c = ui.new_child(egui::UiBuilder::new().scope_id(id.with("at")).max_rect(rect).layout(layout));
    field(&mut c, id, v, f)
}

// ---------------------------------------------------------------------------
// Desenho
// ---------------------------------------------------------------------------

pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, theme::strong())
}

/// Barra fina: o trilho e o quanto foi.
pub fn bar(p: &egui::Painter, r: Rect, frac: f32, color: Color32) {
    let rad = r.height() / 2.0;
    p.rect_filled(r, rad, CONTROL);
    let w = r.width() * frac.clamp(0.0, 1.0);
    if w > 0.5 {
        p.rect_filled(Rect::from_min_size(r.min, vec2(w.max(r.height()), r.height())), rad, color);
    }
}

/// Fundo de coisa clicável dentro da tela: some parado, acende no hover, fica no escolhido.
pub fn wash(ui: &egui::Ui, resp: &Response, r: Rect, on: bool) -> f32 {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, QUICK);
    ui.painter().rect_filled(r, R_CONTROL, mix(with_alpha(STAR, 0.05 * hov), ACTIVE, k));
    crate::motion::focus_ring(ui, resp, r, R_CONTROL);
    hov
}

/// Cabeçalho de bloco: título à esquerda, `right` à direita (embaixo, na tela estreita).
pub fn block_head(ui: &mut egui::Ui, title: &str, note: &str, right: impl FnOnce(&mut egui::Ui)) {
    let head = |ui: &mut egui::Ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(theme::title(title, FS_PANEL_TITLE));
            if !note.is_empty() {
                ui.add(egui::Label::new(RichText::new(note).size(FS_LABEL).color(MUTED)).wrap());
            }
        });
    };
    if ui.available_width() < 520.0 {
        head(ui);
        ui.add_space(S1);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S2);
            right(ui);
        });
        return;
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            right(ui);
            ui.add_space(S2);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| head(ui));
        });
    });
}

pub fn note(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(FS_LABEL).color(color)).wrap());
}

pub fn stars(n: u8) -> String {
    "★".repeat(n as usize)
}

/// Arte de peça numa medalha redonda, do tamanho do menor lado de `r`. Metade dos ecos vem com fundo,
/// em quadrado, ou cortada reta no pé: esses enchem o círculo. Os recortados ficam inteiros dentro dele.
pub fn medal(ui: &egui::Ui, store: &Store, icon: &str, r: Rect, back: Color32, tint: Color32) {
    let d = r.width().min(r.height());
    let r = Rect::from_center_size(r.center(), Vec2::splat(d));
    let uri = store.asset_uri(icon);
    ui.painter().circle_filled(r.center(), d / 2.0, back);
    match crate::assets::content(ui.ctx(), &uri).filter(|c| !c.square) {
        None => paint_round_image(ui.ctx(), ui.painter(), &uri, r, tint),
        // O canto de uma arma na diagonal passaria do aro: ela encolhe até caber.
        Some(c) => paint_object(ui, &uri, Rect::from_center_size(r.center(), Vec2::splat((d * 0.8).min(d * 0.47 / c.reach))), tint),
    }
    if d > 30.0 {
        ui.painter().circle_stroke(r.center(), d / 2.0, Stroke::new(1.0, LINE_STRONG));
    }
}

/// Ícone de eco.
pub fn echo_art(ui: &egui::Ui, store: &Store, e: &Echo, r: Rect, tint: Color32) {
    if let Some(i) = &e.icon {
        medal(ui, store, i, r, CONTROL, tint);
    }
}

/// Ícone de arma, com o fundo na cor da raridade.
pub fn weapon_art(ui: &egui::Ui, store: &Store, w: &Weapon, r: Rect) {
    if let Some(i) = &w.icon {
        medal(ui, store, i, r, mix(BASE, theme::rarity_color(w.rarity), 0.22), Color32::WHITE);
    }
}

/// Etiqueta curta no canto de um card.
pub fn tag(p: &egui::Painter, at: egui::Pos2, text: &str) {
    let g = p.layout_no_wrap(text.to_owned(), sans(FS_LABEL - 1.0), STAR);
    let r = Rect::from_min_size(at, g.size() + vec2(10.0, 4.0));
    p.rect(r, 8.0, with_alpha(BASE, 0.85), Stroke::new(1.0, with_alpha(STAR, 0.2)), egui::StrokeKind::Inside);
    p.galley(r.min + vec2(5.0, 2.0), g, STAR);
}

/// ← → numa régua em foco: −1, 0 ou +1. As setas ficam com ela em vez de trocar o foco.
pub fn ruler_step(ui: &egui::Ui, resp: &Response) -> i32 {
    if !resp.has_focus() {
        return 0;
    }
    let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
    crate::motion::focus_ring(ui, resp, resp.rect, R_CONTROL);
    ui.input(|i| i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32)
}

// ---------------------------------------------------------------------------
// Nomes
// ---------------------------------------------------------------------------

pub fn zone_name(z: Zone) -> &'static str {
    match z {
        Zone::Atk | Zone::AtkFlat => "ATQ",
        Zone::Hp | Zone::HpFlat => "HP",
        Zone::Def | Zone::DefFlat => "DEF",
        Zone::Bonus => "Bônus de dano",
        Zone::Amp => "Amplificação",
        Zone::Crit => "Taxa crít.",
        Zone::CritDmg => "Dano crít.",
        Zone::Ignore => "Ignora DEF",
        Zone::DefDown => "Menos DEF no alvo",
        Zone::ResDown => "Menos RES no alvo",
        Zone::Taken => "Alvo recebe mais",
        Zone::Mult => "Multiplicador",
        Zone::Er => "Regen. de Energia",
        Zone::Heal => "Bônus de cura",
        Zone::Boost => "Bônus de Ruptura",
        Zone::Pace => "Acúmulo de Dissonância",
    }
}

fn kind_name(k: Kinds) -> &'static str {
    match k {
        Kinds::BASIC => "ATQ Básico",
        Kinds::HEAVY => "ATQ Pesado",
        Kinds::LIBERATION => "Liberação",
        Kinds::INTRO => "Intro",
        Kinds::SKILL => "Habilidade",
        Kinds::ECHO => "Eco",
        Kinds::OUTRO => "Outro",
        Kinds::TUNE => "Ruptura de Sintonia",
        Kinds::COORD => "Ataque coordenado",
        Kinds::HACK => "Hack",
        Kinds::NEGATIVE => "Efeito negativo",
        Kinds::STEADY => "Constância de Sintonia",
        _ => "Outro tipo",
    }
}

/// "ATQ Básico", "Habilidade e Eco"; vazio quando vale para tudo.
pub fn kinds_name(k: Kinds) -> String {
    let v: Vec<&str> = k.each().map(kind_name).collect();
    match v.as_slice() {
        [] => String::new(),
        [a] => (*a).into(),
        [a @ .., b] => format!("{} e {b}", a.join(", ")),
    }
}

/// O que o bônus é: "Bônus de dano Eletro para Eco".
pub fn effect_name(lib: &Library, e: &Effect) -> String {
    let mut s = zone_name(e.zone).to_owned();
    if let Some(el) = e.element.and_then(|x| lib.element(x)) {
        s = if e.zone == Zone::Bonus { format!("Dano {}", loc(&el.name)) } else { format!("{s} {}", loc(&el.name)) };
    }
    let k = kinds_name(e.kinds);
    if !k.is_empty() {
        s += &format!(" · {k}");
    }
    if !e.moves.is_empty() {
        s += if e.moves.len() == 1 { " · um golpe" } else { " · alguns golpes" };
    }
    s
}

/// Por que o golpe não sai neste time, se não sai.
pub fn missing(run: &Run, o: usize, key: &str) -> Option<String> {
    let (s, n) = run.lacks(o, key)?;
    let names: Vec<&str> = [(Status::RUPTURE, "Rompimento de Sintonia"), (Status::STEADY, "Constância de Sintonia"), (Status::CHAFE, "Esfoladura Criogênica"), (Status::BANE, "Ruína Aniquilante")].into_iter().filter(|x| s.has(x.0)).map(|x| x.1).collect();
    let who = if n > 1 { format!("{n} pessoas do time aplicarem") } else { "alguém do time aplicar".into() };
    Some(format!("Não sai neste time: só se {who} {}.", names.join(" ou ")))
}

/// Quando o bônus vale.
pub fn when_name(p: &Piece) -> String {
    if p.twin {
        return "outra pessoa do time já dá o mesmo".into();
    }
    if p.forced == Some(true) {
        return "sempre ligado por você".into();
    }
    let e = &p.effect;
    if p.src == Src::Outro {
        return "para quem entra em seguida".into();
    }
    if e.on.always() {
        return "sempre".into();
    }
    if e.on == Trigger::MANUAL {
        return "só numa situação: ligue se ela acontece".into();
    }
    let names = [
        (Trigger::BASIC, "ATQ Básico"),
        (Trigger::HEAVY, "ATQ Pesado"),
        (Trigger::SKILL, "Habilidade"),
        (Trigger::LIBERATION, "Liberação"),
        (Trigger::ECHO, "Eco"),
        (Trigger::INTRO, "Intro"),
        (Trigger::OUTRO, "Outro"),
        (Trigger::HEAL, "cura"),
        (Trigger::HACK, "Hack"),
        (Trigger::MANUAL, "situação"),
    ];
    let v: Vec<&str> = names.iter().filter(|(t, _)| e.on.has(*t)).map(|x| x.1).collect();
    let time = e.seconds.map_or(String::new(), |s| format!(", por {} s", short(s)));
    format!("depois de {}{time}", v.join(" ou "))
}

pub fn who_name(w: Who) -> &'static str {
    match w {
        Who::Me => "só para si",
        Who::Next => "quem entra",
        Who::Team => "o time",
    }
}

/// De onde a peça vem, sem repetir o nome que ela já mostra.
pub fn src_name(src: Src) -> String {
    match src {
        Src::Base => "De todo personagem".into(),
        Src::Nodes => "Árvore de habilidades".into(),
        Src::Inherent(_) => "Habilidade inerente".into(),
        Src::Skill(_) => "Habilidade".into(),
        Src::Outro => "Outro".into(),
        Src::Chain(n) => format!("Cadeia {n}"),
        Src::Weapon => "Arma".into(),
        Src::Echo(i) => format!("Eco {}", i + 1),
        Src::EchoSkill => "Eco principal".into(),
        Src::Sonata(_) => "Sonata".into(),
        Src::Extra(_) => "Posto à mão".into(),
    }
}

/// O texto do jogo de onde o bônus saiu, sem parâmetro por preencher.
pub fn source_text(p: &Piece) -> String {
    unfilled_params(&p.effect.text).0
}

/// O nome de um atributo de eco curto o bastante para um card.
pub fn sub_name(lib: &Library, key: &str) -> String {
    match key {
        "14%" => "Dano de Habilidade".into(),
        "17%" => "Dano de Básico".into(),
        "18%" => "Dano de Pesado".into(),
        "19%" => "Dano de Liberação".into(),
        "11%" => "Regen. Energia".into(),
        _ => draft::stat_short(lib, key),
    }
}

/// O nome mais curto que ainda se entende, para a coluna de um eco. "ATQ" serve para os dois: a
/// unidade do valor já diz se é porcentagem.
pub fn tiny_name(lib: &Library, key: &str) -> String {
    match key {
        "14%" => "Habilidade".into(),
        "17%" => "Básico".into(),
        "18%" => "Pesado".into(),
        "19%" => "Liberação".into(),
        "11%" => "Regen.".into(),
        "35%" => "Cura".into(),
        "10002" | "10002%" => "HP".into(),
        "10007" | "10007%" => "ATQ".into(),
        "10010" | "10010%" => "DEF".into(),
        _ => match draft::element_of_key(key).and_then(|e| lib.element(e)) {
            Some(e) => loc(&e.name).to_owned(),
            None => draft::stat_label(lib, key),
        },
    }
}

/// 1 logo depois que `key` muda, 0 dali a pouco: o que mudou sozinho pisca uma vez. Quem está
/// arrastando o número já olha para ele.
pub fn flash(ctx: &egui::Context, id: Id, key: u64) -> f32 {
    let (now, held) = ctx.input(|i| (i.time, i.pointer.any_down()));
    let old: Option<(u64, f64)> = ctx.data(|d| d.get_temp(id));
    let t0 = match old {
        Some((k, t0)) if k == key => t0,
        Some(_) if !held => now,
        _ => f64::MIN,
    };
    ctx.data_mut(|d| d.insert_temp(id, (key, t0)));
    let k = 1.0 - ((now - t0) / 0.7).clamp(0.0, 1.0) as f32;
    if k > 0.0 {
        ctx.request_repaint();
    }
    k * k
}

/// O valor de um atributo de eco com a unidade dele.
pub fn stat_value(key: &str, v: f64) -> String {
    if key.ends_with('%') { format!("{}%", dec(v, 1)) } else { full(v) }
}

/// Uma opção de [`choose`]: o que aparece, o nome inteiro e a frase da dica.
pub struct Way<'a> {
    pub short: &'a str,
    pub name: &'a str,
    pub tip: &'a str,
}

/// Opções lado a lado, em partes iguais, com o marcador correndo de uma para a outra. Devolve a
/// escolhida quando muda.
pub fn choose(ui: &mut egui::Ui, id: Id, title: &str, all: &[Way], now: usize, tint: Color32, width: f32) -> Option<usize> {
    let (area, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    ui.painter().rect(area, R_CONTROL, with_alpha(BASE, 0.62), Stroke::new(1.0, with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
    let cell = area.width() / all.len().max(1) as f32;
    let t = if theme::reduced(ui.ctx()) { 0.0 } else { crate::motion::SETTLE };
    let x = ui.ctx().animate_value_with_time(id.with("x"), now as f32, t);
    let mark = Rect::from_min_size(pos2(area.left() + cell * x, area.top()), vec2(cell, area.height())).shrink(3.0);
    ui.painter().rect_filled(mark, R_CONTROL - 2, with_alpha(tint, 0.24));
    let mut out = None;
    for (n, w) in all.iter().enumerate() {
        let r = Rect::from_min_size(pos2(area.left() + cell * n as f32, area.top()), vec2(cell, area.height()));
        let resp = ui.interact(r, id.with(n), Sense::click());
        let on = n == now;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{title}: {}", w.name)));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), QUICK);
        let color = if on { STAR } else { mix(MUTED, TEXT, hov) };
        let g = ui.painter().layout_no_wrap(w.short.to_owned(), sans(FS_LABEL), color);
        let gw = g.size().x.min(cell - 12.0);
        text_elided(ui.painter(), pos2(r.center().x - gw / 2.0, r.center().y - g.size().y / 2.0), w.short, sans(FS_LABEL), color, gw + 1.0);
        crate::motion::focus_ring(ui, &resp, r.shrink(2.0), R_CONTROL);
        if rich_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), Some(title), w.name, w.tip, None).clicked() && !on {
            out = Some(n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_para_ler() {
        assert_eq!((dmg(987.4), dmg(65_432.0), dmg(245_400.0), dmg(12_345_678.0)), ("987".into(), "65.432".into(), "245 mil".into(), "12,35 mi".into()));
        assert_eq!((gain(0.042), gain(-0.01), gain(0.0001), gain(1.5)), ("+4,2%".into(), "−1,0%".into(), "0%".into(), "+150%".into()));
        assert_eq!((short(62.0), short(6.3), short(6.04)), ("62".into(), "6,3".into(), "6".into()));
    }

    #[test]
    fn numeros_digitados() {
        assert_eq!(parse(Unit::Int, "1.990"), Some(1990.0));
        assert_eq!(parse(Unit::Pct, "24,3%"), Some(24.3));
        assert_eq!(parse(Unit::Pct, "+12.5 %"), Some(12.5));
        assert_eq!(parse(Unit::Int, "abc"), None);
    }

    #[test]
    fn tipos_em_frase() {
        assert_eq!(kinds_name(Kinds::default()), "");
        assert_eq!(kinds_name(Kinds::BASIC.with(Kinds::SKILL).with(Kinds::ECHO)), "ATQ Básico, Habilidade e Eco");
    }
}
