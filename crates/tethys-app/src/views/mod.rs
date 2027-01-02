//! Views e componentes compartilhados do Bloom 8.

pub mod archive;
pub mod calc;
pub mod catalog;
pub mod convene;
pub mod crew;
pub mod news;
#[cfg(not(target_arch = "wasm32"))]
pub mod overlay;
#[cfg(not(target_arch = "wasm32"))]
pub mod runs;
#[cfg(not(target_arch = "wasm32"))]
pub mod target;
pub mod echoes;
pub mod farm;
pub mod places;
pub mod plan;
pub mod guides;
pub mod weapons;
pub mod resonator;
pub mod settings;
pub mod sky;
pub mod sources;
pub mod teams;
pub mod ui;

pub use self::ui::{
    badge, choice, dashed_circle, dashed_rect, drop_veil, drop_zone, empty_filtered, empty_page, empty_sync, icon_btn, link, list_around, list_order, list_tools, named, page_header, page_steps, paint_switch, pill, pill_small, search_field, section_title, segmented, sort_menu, switch,
    two_cols, undo_offer, undo_take, with_icon, Btn, Choice, ListKeys,
};

use crate::app::Store;
use crate::assets::{self, Fit};
use crate::theme::{self, *};
use egui::{Color32, CornerRadius, Rect, Response, RichText, Sense, Stroke, Vec2};
use web_time::{SystemTime, UNIX_EPOCH};
use tethys_sync::model::{Element, Library, Localized, Resonator, WeaponType};

/// Idioma de exibição: PT-BR, com EN como segundo.
pub const LANGS: [&str; 2] = ["pt", "en"];

pub fn loc(l: &Localized) -> &str {
    LANGS.iter().find_map(|k| l.get(*k)).or_else(|| l.values().next()).map(String::as_str).unwrap_or("—")
}

/// Minúsculas e sem acento, para busca tolerante.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// "1 time", "1.204 tiros": a contagem com a palavra no número certo.
pub fn plural(n: impl Count, one: &str, many: &str) -> String {
    let n = n.count();
    format!("{} {}", fmt_thousands(n), if n == 1 { one } else { many })
}

/// Qualquer inteiro serve de contagem em [`plural`] (negativo conta como zero).
pub trait Count {
    fn count(self) -> u64;
}

macro_rules! count_for {
    ($($t:ty),*) => {$(impl Count for $t {
        fn count(self) -> u64 {
            u64::try_from(self).unwrap_or(0)
        }
    })*};
}
count_for!(usize, u8, u32, u64, i32, i64);

pub fn ago(unix: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(unix);
    ago_secs(now.saturating_sub(unix))
}

fn ago_secs(s: u64) -> String {
    match s {
        s if s < 60 => "agora".into(),
        s if s < 3600 => format!("há {} min", s / 60),
        s if s < 86_400 => format!("há {} h", s / 3600),
        s => format!("há {}", plural(s / 86_400, "dia", "dias")),
    }
}

pub fn human_bytes(b: u64) -> String {
    match b {
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64).replace('.', ","),
        b if b >= 1 << 10 => format!("{} KB", b >> 10),
        b => format!("{b} B"),
    }
}

pub fn resonator_name(store: &Store, id: u32) -> Option<String> {
    store.library.as_ref()?.resonator(id).map(|r| loc(&r.name).to_string())
}

pub fn element(lib: &Library, id: u32) -> Option<&Element> {
    lib.element(id)
}
pub fn weapon(lib: &Library, id: u32) -> Option<&WeaponType> {
    lib.weapon_type(id)
}
pub fn element_key(lib: &Library, r: &Resonator) -> String {
    element(lib, r.element_id).map(|e| e.key.clone()).unwrap_or_default()
}

pub fn small_icon(ui: &mut egui::Ui, store: &Store, icon: Option<&str>, size: f32) {
    match icon {
        Some(rel) => {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            paint_icon(ui, &store.asset_uri(rel), r, Color32::WHITE);
        }
        None => {
            ui.add_space(size);
        }
    }
}

/// Chip de filtro alternável (ícone opcional + texto + contagem).
/// Widget atômico (tamanho calculado antes de alocar), para quebrar linha corretamente em `horizontal_wrapped`.
pub fn chip(ui: &mut egui::Ui, store: &Store, selected: bool, icon: Option<&str>, dot: Option<Color32>, text: &str, count: Option<usize>) -> Response {
    const PAD_X: f32 = 10.0;
    const GAP: f32 = 6.0;
    const H: f32 = 30.0;
    let text_color = if selected { STAR } else { TEXT };
    let label = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(FS_CONTROL), text_color);
    let count_g = count.map(|n| ui.painter().layout_no_wrap(n.to_string(), egui::FontId::monospace(FS_LABEL), FAINT));
    let lead = if dot.is_some() { 8.0 + GAP } else if icon.is_some() { 16.0 + GAP } else { 0.0 };
    let width = PAD_X * 2.0 + lead + label.size().x + count_g.as_ref().map(|g| GAP + g.size().x).unwrap_or(0.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, H), Sense::click());
    if ui.is_rect_visible(rect) {
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.10);
        let p = ui.painter();
        // shadcn Toggle (variant outline): borda de 1px, rounded-md; ligado = fundo accent.
        let fill = if selected { ACTIVE } else { theme::mix(BASE, CONTROL, hov) };
        p.rect(rect, CornerRadius::same(R_CONTROL), fill, Stroke::new(1.0, if selected { LINE_STRONG } else { LINE }), egui::StrokeKind::Inside);
        let mut x = rect.left() + PAD_X;
        let cy = rect.center().y;
        if let Some(c) = dot {
            p.circle_filled(egui::pos2(x + 4.0, cy), 4.0, c);
            x += 8.0 + GAP;
        } else if let Some(rel) = icon {
            let r = Rect::from_center_size(egui::pos2(x + 8.0, cy), Vec2::splat(16.0));
            paint_icon(ui, &store.asset_uri(rel), r, Color32::WHITE);
            x += 16.0 + GAP;
        }
        let p = ui.painter();
        p.galley(egui::pos2(x, cy - label.size().y / 2.0), label.clone(), text_color);
        x += label.size().x;
        if let Some(g) = count_g {
            p.galley(egui::pos2(x + GAP, cy - g.size().y / 2.0), g, FAINT);
        }
    }
    resp
}

/// O botão que liga e desliga o escurecido de quem você não tem. Uma escolha só para o app inteiro.
pub fn dim_chip(ui: &mut egui::Ui, store: &Store) {
    let on = crate::roster::dims(ui.ctx());
    let resp = chip(ui, store, on, None, None, "Escurecer quem eu não tenho", None);
    let resp = rich_tip(resp, None, "Escurecer quem eu não tenho", "Desligue para ver todos acesos em Resonators, na Coleção do Convene, na Oficina e na Rotação ao vivo. O app lembra.", None);
    if resp.clicked() {
        crate::roster::set_dims(ui.ctx(), !on);
    }
}

/// Estado vazio padrão do produto.
pub fn empty_state(ui: &mut egui::Ui, title: &str, body: &str) {
    ui.vertical(|ui| {
        ui.add_space(S4);
        // A marca do app, apagada: o vazio ainda é o TETHYS.
        let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
        crate::icon::paint(ui, r, theme::with_alpha(Color32::WHITE, 0.45));
        ui.label(theme::title(title, FS_PANEL_TITLE));
        ui.label(RichText::new(body).color(MUTED));
    });
}

/// O texto da fonte como se lê em português, sem mexer no que ele diz: vírgula decimal ("54.08%" →
/// "54,08%"), "×" na conta ("46,8%*2" → "46,8% × 2"), o título em destaque junto do parágrafo dele
/// (a fonte põe uma linha em branco entre os dois) e a linha que começa em ":" de volta à de cima.
pub fn prose(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::with_capacity(text.len() + 16);
    // Começo da linha atual, para saber se ela inteira é um título em destaque.
    let mut line = 0;
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '.' if i > 0 && digit(i - 1) && digit(i + 1) => {
                let left = c[..i].iter().rev().take_while(|x| x.is_ascii_digit()).count();
                let right = c[i + 1..].iter().take_while(|x| x.is_ascii_digit()).count();
                // Três casas podem ser milhar ("1.000") e dois pontos são versão ("0.1.4"): ficam.
                let chained = (i > left && c[i - left - 1] == '.') || (c.get(i + 1 + right) == Some(&'.') && digit(i + 2 + right));
                out.push(if right < 3 && !chained { ',' } else { '.' });
            }
            '*' if i > 0 && matches!(c[i - 1], '%' | '0'..='9') && digit(i + 1) => out.push_str(" × "),
            '\n' => {
                let breaks = c[i..].iter().take_while(|x| **x == '\n').count();
                let next = c.get(i + breaks);
                let title = {
                    let l = out[line..].trim();
                    l.len() > 4 && l.starts_with("**") && l.ends_with("**") && l.matches("**").count() == 2
                };
                if next == Some(&':') {
                    // "Rover\n: Aniquilante": a quebra é do nome trocado, não do texto.
                } else {
                    out.push('\n');
                    if breaks > 1 && !title {
                        out.push('\n');
                    }
                    line = out.len();
                }
                i += breaks;
                continue;
            }
            x => out.push(x),
        }
        i += 1;
    }
    out
}

/// A conta de um multiplicador ("46.81%*2+9%") com vírgula, "×" e espaço em volta do "+".
pub fn multiplier(v: &str) -> String {
    prose(v).replace('+', " + ")
}

/// A família do destaque: na serifa ele continua na serifa (só a cor muda; a semibold sem serifa no
/// meio da frase parecia outro texto colado).
fn emph_family(base: &egui::FontFamily) -> egui::FontFamily {
    if *base == theme::serif() { theme::serif() } else { theme::strong() }
}

/// Renderiza texto rico normalizado pelo motor (`**destaque**`).
pub fn rich_text(ui: &mut egui::Ui, text: &str, size: f32, color: Color32, family: egui::FontFamily) {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    for (i, part) in prose(text).split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let emph = i % 2 == 1;
        let fmt = TextFormat {
            font_id: egui::FontId::new(size, if emph { emph_family(&family) } else { family.clone() }),
            color: if emph { STAR } else { color },
            line_height: Some(size * 1.6),
            ..Default::default()
        };
        job.append(part, 0.0, fmt);
    }
    job.wrap.max_width = ui.available_width();
    ui.label(job);
}

// --- Tooltips ricos (padrão do app) -----------------------------------------
// Anatomia: [rótulo pequeno] título → corpo → seção/links → dica de interação. Largura de
// leitura fixa (`TIP_W`), corpo com destaques `**…**`, nada de parágrafo cinza solto.

/// Largura de leitura dos tooltips.
pub const TIP_W: f32 = 340.0;

/// Título do tooltip, com um rótulo opcional acima (tipo, categoria).
pub fn tip_title(ui: &mut egui::Ui, title: &str, kicker: Option<&str>) {
    ui.set_max_width(TIP_W);
    ui.spacing_mut().item_spacing.y = 4.0;
    if let Some(k) = kicker.filter(|k| !k.is_empty()) {
        ui.label(theme::label(k).color(SKY));
    }
    ui.label(RichText::new(title).size(FS_CONTROL + 1.0).color(STAR).family(theme::strong()));
}

/// Corpo do tooltip: texto de leitura com os destaques da fonte (`**…**`).
pub fn tip_body(ui: &mut egui::Ui, text: &str) {
    ui.set_max_width(TIP_W);
    ui.add_space(2.0);
    rich_text(ui, text, FS_LABEL + 1.0, TEXT, egui::FontFamily::Proportional);
}

/// Subtítulo de seção dentro do tooltip.
pub fn tip_section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(S2);
    ui.label(theme::label(text));
}

/// Linha clicável no tooltip (destino de um link): rótulo do tipo, nome e seta. `primary` marca
/// o destino do clique direto. Devolve true no clique.
pub fn tip_link(ui: &mut egui::Ui, kind: &str, name: &str, primary: bool) -> bool {
    let w = ui.available_width().max(TIP_W - 24.0);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 40.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.03 + 0.06 * hov));
    p.text(egui::pos2(r.left() + 10.0, r.top() + 12.0), egui::Align2::LEFT_CENTER, kind, egui::FontId::proportional(FS_LABEL), SKY);
    text_elided(p, egui::pos2(r.left() + 10.0, r.top() + 19.0), name, egui::FontId::proportional(FS_CONTROL), mix(TEXT, STAR, hov), r.width() - 90.0);
    let tc = if primary { mix(MUTED, STAR, hov) } else { mix(FAINT, STAR, hov) };
    let tag = p.layout_job(theme::ic_after(if primary { "próxima" } else { "" }, theme::icon::ARROW_RIGHT, FS_LABEL, Some(tc)));
    p.galley(egui::pos2(r.right() - 10.0 - tag.size().x + 2.0 * hov, r.center().y - tag.size().y / 2.0), tag, tc);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Dica de interação no pé do tooltip (separada por uma linha).
pub fn tip_hint(ui: &mut egui::Ui, text: &str) {
    ui.add_space(S2);
    let l = ui.available_rect_before_wrap();
    ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
    ui.add_space(S2);
    ui.label(RichText::new(text).size(FS_LABEL - 1.0).color(FAINT));
}

/// Tooltip rico num widget: título (com rótulo), corpo com destaques e dica opcional.
pub fn rich_tip(resp: Response, kicker: Option<&str>, title: &str, body: &str, hint: Option<&str>) -> Response {
    resp.on_hover_ui(|ui| {
        tip_title(ui, title, kicker);
        if !body.is_empty() {
            tip_body(ui, body);
        }
        if let Some(h) = hint {
            tip_hint(ui, h);
        }
    })
}

/// Tooltip de ação (botões, alças): uma linha curta e, se houver, o atalho em teclas
/// ("Ctrl+B" vira [Ctrl] [B]).
pub fn action_tip(resp: Response, text: &str, keys: Option<&str>) -> Response {
    resp.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(text).size(FS_LABEL + 1.0).color(TEXT));
            if let Some(k) = keys {
                ui.add_space(6.0);
                for (i, part) in k.split('+').enumerate() {
                    if i > 0 {
                        ui.label(RichText::new("+").size(FS_LABEL - 1.0).color(FAINT));
                    }
                    keycap(ui, part);
                }
            }
        });
    })
}

/// Tecla desenhada (atalhos em tooltips e ajudas).
pub fn keycap(ui: &mut egui::Ui, key: &str) {
    let font = egui::FontId::monospace(FS_LABEL - 1.0);
    let g = ui.painter().layout_no_wrap(key.to_owned(), font, TEXT);
    let size = egui::vec2((g.size().x + 10.0).max(20.0), 20.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(r, 5.0, CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    // Base da tecla: 1 px mais escuro embaixo, dá volume sem sombra.
    p.hline(r.x_range().shrink(3.0), r.bottom() - 1.5, Stroke::new(1.0, with_alpha(Color32::BLACK, 0.35)));
    p.galley(r.center() - g.size() / 2.0 - egui::vec2(0.0, 1.0), g, TEXT);
}

/// Como `rich_text`, mas cada termo em `**negrito**` vira um alvo interativo: `on_term` recebe o
/// termo e a resposta de cada trecho (um por linha quando o termo quebra). O negrito usa `emph`.
pub fn rich_text_terms(
    ui: &mut egui::Ui,
    id_salt: egui::Id,
    text: &str,
    size: f32,
    color: Color32,
    emph: Color32,
    mut on_term: impl FnMut(&mut egui::Ui, &str, Response),
) {
    use egui::text::{CCursor, LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    let mut ranges: Vec<(String, usize, usize)> = vec![];
    let mut chars = 0usize;
    for (i, part) in prose(text).split("**").enumerate() {
        if part.is_empty() {
            continue;
        }
        let bold = i % 2 == 1;
        let fmt = TextFormat {
            font_id: egui::FontId::new(size, if bold { theme::strong() } else { egui::FontFamily::Proportional }),
            color: if bold { emph } else { color },
            line_height: Some(size * 1.6),
            ..Default::default()
        };
        job.append(part, 0.0, fmt);
        let n = part.chars().count();
        if bold && !part.trim().is_empty() {
            ranges.push((part.trim().to_string(), chars, chars + n));
        }
        chars += n;
    }
    job.wrap.max_width = ui.available_width();
    let (pos, galley, _) = egui::Label::new(job).selectable(false).layout_in_ui(ui);
    ui.painter().galley(pos, galley.clone(), color);
    for (k, (term, s, e)) in ranges.iter().enumerate() {
        // Retângulo de cada linha ocupada pelo termo.
        let mut rects: Vec<Rect> = vec![];
        for c in *s..*e {
            let a = galley.pos_from_cursor(CCursor::new(c));
            let b = galley.pos_from_cursor(CCursor::new(c + 1));
            if (a.top() - b.top()).abs() > 0.5 {
                continue;
            }
            let r = Rect::from_min_max(a.min, egui::pos2(b.left(), a.bottom())).translate(pos.to_vec2());
            match rects.last_mut() {
                Some(l) if (l.top() - r.top()).abs() < 0.5 => *l = l.union(r),
                _ => rects.push(r),
            }
        }
        for (j, r) in rects.into_iter().enumerate() {
            let resp = ui.interact(r, id_salt.with(("term", k, j)), Sense::click());
            on_term(ui, term, resp);
        }
    }
}

/// Chave do progresso de rolagem da página aberta: (hero recolhido 0..1, leitura 0..1).
pub const OPEN_SCROLL: &str = "open_scroll";
/// Pedido de "voltar ao topo" vindo do card "Aberto agora".
pub const OPEN_TOP: &str = "open_top";

/// Rolagem vertical de uma página com hero (arma, Echo): publica o progresso para o card
/// "Aberto agora" da barra lateral e atende o "voltar ao topo" com rolagem suave.
pub fn tracked_scroll<R>(ui: &mut egui::Ui, salt: impl egui::AsIdSalt,hero_h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let off_id = egui::Id::unique((OPEN_SCROLL, "off"));
    let top_id = egui::Id::unique(OPEN_TOP);
    let mut sa = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
    if ctx.data(|d| d.get_temp::<bool>(top_id)).unwrap_or(false) {
        let cur = ctx.data(|d| d.get_temp::<f32>(off_id)).unwrap_or(0.0);
        let x = if theme::reduced(&ctx) { 0.0 } else { cur * 0.78 };
        if x < 0.5 {
            ctx.data_mut(|d| d.remove::<bool>(top_id));
            sa = sa.vertical_scroll_offset(0.0);
        } else {
            sa = sa.vertical_scroll_offset(x);
            ctx.request_repaint();
        }
    }
    let out = sa.show(ui, add);
    let off = out.state.clamped_offset().y;
    let room = out.content_size.y - out.inner_rect.height();
    let max = room.max(1.0);
    // Página curta (rola menos que a altura do hero): o voo do ícone termina no fim da rolagem
    // possível, senão ele pararia no meio do caminho, solto ao lado do card. Sem rolagem, fica.
    let hero_p = if room < 8.0 { 0.0 } else { (off / hero_h.min(room).max(1.0)).clamp(0.0, 1.0) };
    ctx.data_mut(|d| {
        d.insert_temp(off_id, off);
        d.insert_temp(egui::Id::unique(OPEN_SCROLL), (hero_p, (off / max).clamp(0.0, 1.0)));
    });
    out.inner
}

// ---------------------------------------------------------------------------
// Cabeçalho de lista que recolhe ao rolar (a mesma ideia do hero do Resonator):
// o título encolhe, os filtros deslizam para baixo da barra e somem, e fica uma barra compacta
// com título, contagem, busca e o botão "Filtros" (que rola de volta ao topo).
// ---------------------------------------------------------------------------

/// Escalas da grade: compacta, padrão, ampla.
pub const GRID_SCALES: [f32; 3] = [0.78, 1.0, 1.3];
const GRID_NAMES: [&str; 3] = ["Grade compacta", "Grade padrão", "Grade ampla"];

pub fn grid_scale(g: u8) -> f32 {
    GRID_SCALES[(g as usize).min(2)]
}

/// Botão segmentado de densidade da grade (mesmo em todas as listas). No celular é um botão só, que
/// passa para a próxima.
pub fn grid_toggle(ui: &mut egui::Ui, g: &mut u8) {
    const SEG: Vec2 = Vec2::new(30.0, 28.0);
    if theme::compact(ui.ctx()) {
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
        let name = GRID_NAMES[(*g).min(2) as usize];
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tamanho dos cards: {name}")));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        ui.painter().rect(r, R_CONTROL, with_alpha(STAR, 0.03 + 0.06 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
        grid_glyph(ui.painter(), r.center(), *g, mix(MUTED, STAR, hov));
        crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
        if action_tip(resp, name, None).clicked() {
            *g = (*g + 1) % 3;
        }
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(SEG.x * 3.0, SEG.y), Sense::hover());
    let p = ui.painter();
    p.rect(rect, R_CONTROL, CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    for k in 0..3u8 {
        let r = Rect::from_min_size(rect.min + Vec2::new(SEG.x * k as f32, 0.0), SEG);
        let resp = action_tip(ui.interact(r, ui.scope_id().with(("grid_toggle", k)), Sense::click()), GRID_NAMES[k as usize], None);
        let sel = *g == k;
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let p = ui.painter();
        if sel {
            p.rect(r.shrink(2.0), R_CONTROL, ACTIVE, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        } else if hov > 0.0 {
            p.rect_filled(r.shrink(2.0), R_CONTROL, with_alpha(ACTIVE, hov));
        }
        grid_glyph(p, r.center(), k, if sel { STAR } else { mix(MUTED, TEXT, hov) });
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *g = k;
        }
    }
}

/// O desenho de cada densidade: 4×4, 3×3 ou 2×2 quadrados num quadro de 12 pontos.
fn grid_glyph(p: &egui::Painter, at: egui::Pos2, k: u8, color: Color32) {
    let n = 4 - k.min(2) as usize;
    let (side, gap) = (12.0, 1.5);
    let cell = (side - gap * (n as f32 - 1.0)) / n as f32;
    let o = at - Vec2::splat(side / 2.0);
    for i in 0..n {
        for j in 0..n {
            let m = o + Vec2::new(i as f32 * (cell + gap), j as f32 * (cell + gap));
            p.rect_filled(Rect::from_min_size(m, Vec2::splat(cell)), 1.0, color);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct HeaderMem {
    off: f32,
    room: f32,
    collapsed: bool,
    filters_h: f32,
    to_top: bool,
    /// Celular: os filtros ficam atrás do botão, e ele os abriu.
    open: bool,
    /// Onde a lista estava ao abrir (ou o ponto mais alto desde então).
    open_off: f32,
}

pub struct ListHeader {
    id: egui::Id,
    /// 0 = aberto, 1 = recolhido (já com easing).
    pub t: f32,
    /// O mesmo, para os filtros: no celular eles não seguem a rolagem, e sim o botão.
    shut: f32,
    mem: HeaderMem,
    /// Celular: margens menores e os controles numa linha própria embaixo do título.
    compact: bool,
}

impl ListHeader {
    pub fn begin(ctx: &egui::Context, key: &str) -> Self {
        let id = egui::Id::unique(("list_header", key));
        let mut mem = ctx.data(|d| d.get_temp::<HeaderMem>(id)).unwrap_or_default();
        // Recolhe depois de 56px de rolagem e volta perto do topo. Só recolhe se a lista continuar
        // rolável com o cabeçalho menor (senão a rolagem "pula" e o cabeçalho pisca).
        if !mem.collapsed && mem.off > 56.0 && mem.room > mem.filters_h + 90.0 {
            mem.collapsed = true;
            // Quem rola a lista já escolheu.
            mem.open = false;
        }
        if mem.collapsed && mem.off < 6.0 {
            mem.collapsed = false;
        }
        // Reaberto no meio da lista, descer também fecha. Subir não conta: escolher um filtro encurta
        // a lista e a puxa para cima, e quem está escolhendo perderia o painel.
        mem.open_off = mem.open_off.min(mem.off);
        if mem.collapsed && mem.off > mem.open_off + 80.0 {
            mem.open = false;
        }
        let dur = if theme::reduced(ctx) { 0.0 } else { 0.24 };
        let t = ease_in_out_cubic(ctx.animate_bool_with_time(id.with("t"), mem.collapsed, dur));
        let compact = theme::compact(ctx);
        let shut = if compact { 1.0 - ease_in_out_cubic(ctx.animate_bool_with_time(id.with("open"), mem.open, dur)) } else { t };
        Self { id, t, shut, mem, compact }
    }

    /// Moldura do painel do cabeçalho: as margens encolhem junto.
    pub fn frame(&self) -> egui::Frame {
        let t = self.t;
        let side = page_margin_x(self.compact);
        egui::Frame::new().inner_margin(egui::Margin {
            left: side as i8,
            right: side as i8,
            top: (S5 + (S3 - S5) * t) as i8,
            bottom: (S3 + (S2 - S3) * t) as i8,
        })
    }

    /// Linha do título: título (encolhe), contagem, botão "Filtros" quando recolhido e,
    /// à direita, os controles da página (busca, ordenação, grade).
    pub fn title_row(&mut self, ui: &mut egui::Ui, title: &str, count: String, active: usize, right: impl FnOnce(&mut egui::Ui)) {
        let t = self.t;
        let mut right = Some(right);
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            let size = FS_PAGE + (19.0 - FS_PAGE) * t;
            ui.label(theme::title(title, size));
            ui.label(RichText::new(count).color(FAINT).monospace());
            if self.compact {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Com título comprido fica só o ícone e o número.
                    let word = if ui.available_width() > 104.0 { "Filtros" } else { "" };
                    let label = match (active, word) {
                        (0, w) => w.to_owned(),
                        (n, "") => n.to_string(),
                        (n, w) => format!("{w} · {n}"),
                    };
                    let b = pill_small(ui, &with_icon(theme::icon::LIST_FILTER, &label), Btn::Ghost, true);
                    if action_tip(b, if self.mem.open { "Fechar os filtros" } else { "Abrir os filtros" }, None).clicked() {
                        self.mem.open = !self.mem.open;
                        self.mem.open_off = self.mem.off;
                    }
                });
            } else if t > 0.02 {
                ui.add_space(S2);
                let label = if active > 0 { format!("Filtros · {active}") } else { "Filtros".to_owned() };
                let r = ui.scope(|ui| {
                    ui.set_opacity(t);
                    pill_small(ui, &with_icon(theme::icon::LIST_FILTER, &label), Btn::Ghost, true)
                });
                if action_tip(r.inner, "Voltar ao topo e mostrar os filtros", None).clicked() {
                    self.mem.to_top = true;
                }
            }
            if let Some(f) = right.take_if(|_| !self.compact) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), f);
            }
        });
        if let Some(f) = right {
            // Celular: busca, ordenação e grade numa linha própria (a busca fica com o que sobra).
            ui.add_space(S2);
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), f);
        }
    }

    /// Filtros: somem deslizando para baixo da barra conforme o cabeçalho recolhe.
    pub fn filters(&mut self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        let t = self.shut;
        let w = ui.available_width();
        let top = ui.cursor().min;
        let gap = S3 * (1.0 - t);
        let slide = self.mem.filters_h * t * 0.35;
        let max = Rect::from_min_size(top + Vec2::new(0.0, gap - slide), Vec2::new(w, 4000.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(max));
        let clip_h = gap + self.mem.filters_h.max(1.0) * (1.0 - t);
        let cr = ui.clip_rect();
        child.set_clip_rect(Rect::from_min_max(egui::pos2(cr.left(), top.y), egui::pos2(cr.right(), (top.y + clip_h).min(cr.bottom()))));
        child.set_opacity(1.0 - t);
        if t >= 1.0 {
            // Fechados, não recebem clique nem foco do teclado.
            child.disable();
        }
        add(&mut child);
        let h = child.min_rect().height();
        self.mem.filters_h = h;
        ui.allocate_space(Vec2::new(w, gap + h * (1.0 - t)));
    }

    /// ScrollArea da grade (atende o "voltar ao topo" com rolagem suave).
    pub fn scroll_area(&mut self, ctx: &egui::Context, salt: impl egui::AsIdSalt) -> egui::ScrollArea {
        let mut sa = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
        // Dev: `--scroll <px>` abre a lista já rolada (capturas de tela).
        let once = self.id.with("dev_scroll");
        if !ctx.data(|d| d.get_temp::<bool>(once).unwrap_or(false)) {
            ctx.data_mut(|d| d.insert_temp(once, true));
            let args: Vec<String> = std::env::args().collect();
            if let Some(y) = args.iter().position(|a| a == "--scroll").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()) {
                sa = sa.vertical_scroll_offset(y);
            }
        }
        if self.mem.to_top {
            let x = if theme::reduced(ctx) { 0.0 } else { self.mem.off * 0.78 };
            if x < 0.5 {
                self.mem.to_top = false;
                sa = sa.vertical_scroll_offset(0.0);
            } else {
                sa = sa.vertical_scroll_offset(x);
                ctx.request_repaint();
            }
        }
        sa
    }

    /// Fecha o quadro: guarda a rolagem e desenha a sombra sob a barra recolhida.
    pub fn end<R>(mut self, ui: &egui::Ui, out: Option<&egui::scroll_area::ScrollAreaOutput<R>>) {
        match out {
            Some(o) => {
                self.mem.off = o.state.clamped_offset().y;
                self.mem.room = o.content_size.y - o.inner_rect.height();
                if self.t > 0.01 {
                    let v = o.inner_rect;
                    let p = ui.painter_at(v.expand2(Vec2::new(S5, 0.0)));
                    let top = Rect::from_min_size(egui::pos2(v.left() - S5, v.top()), Vec2::new(v.width() + 2.0 * S5, 22.0));
                    vgradient(&p, top, with_alpha(SHELL, 0.85 * self.t), with_alpha(SHELL, 0.0));
                    p.hline(top.x_range(), v.top(), Stroke::new(1.0, with_alpha(LINE_STRONG, self.t)));
                }
            }
            None => {
                self.mem.off = 0.0;
                self.mem.to_top = false;
            }
        }
        let (id, mem) = (self.id, self.mem);
        ui.ctx().data_mut(|d| d.insert_temp(id, mem));
    }
}

/// Margem lateral das páginas: 24 no desktop, 12 no celular (cada ponto de largura conta).
pub fn page_margin_x(compact: bool) -> f32 {
    if compact { S3 } else { S5 }
}

/// Hero de página de detalhe: arte ao lado da ficha no desktop; no celular, a arte em cima e a
/// ficha embaixo, com a largura toda (o nome quebra linha em vez de sair da tela).
pub fn hero_layout(ui: &egui::Ui) -> egui::Layout {
    if theme::compact(ui.ctx()) { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }
}

/// Lado da arte do hero de detalhe.
pub fn hero_art(ui: &egui::Ui) -> f32 {
    if theme::compact(ui.ctx()) { 132.0 } else { 184.0 }
}

/// Moldura do corpo de uma página: o título começa no mesmo ponto em todas.
pub fn page_frame(ui: &egui::Ui) -> egui::Frame {
    let m = side(ui);
    egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: S5 as i8 })
}

/// Margem lateral da página atual (para `egui::Margin`).
pub fn side(ui: &egui::Ui) -> i8 {
    page_margin_x(theme::compact(ui.ctx())) as i8
}

/// Largura do texto de um campo de busca: a desejada, ou o que sobra na linha (celular),
/// descontada a margem interna de 8 + 8 do campo.
pub fn search_w(ui: &egui::Ui, want: f32) -> f32 {
    want.min(ui.available_width() - 2.0 * S2).max(80.0)
}

/// easeInOutCubic.
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// Imagem redonda pintada direto num `Painter` (ex.: camada acima dos painéis). Cobre o círculo
/// (retrato não quadrado é recortado, nunca esticado).
pub fn paint_round_image(_ctx: &egui::Context, painter: &egui::Painter, uri: &str, rect: Rect, tint: Color32) {
    let rect = Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height())));
    assets::paint(painter, uri, rect, Fit::Cover, Vec2::new(0.5, 0.2), rect.width() / 2.0, tint);
}

/// Imagem com cantos arredondados (ajustada para caber, centralizada).
pub fn paint_rounded_image(ui: &egui::Ui, uri: &str, rect: Rect, radius: u8) {
    assets::paint(ui.painter(), uri, rect, Fit::Contain, Vec2::splat(0.5), radius as f32, Color32::WHITE);
}

/// Ícone ou arte inteira dentro de `rect` (proporção mantida, centralizada, alinhada ao pixel).
pub fn paint_icon(ui: &egui::Ui, uri: &str, rect: Rect, tint: Color32) {
    assets::paint(ui.painter(), uri, rect, Fit::Contain, Vec2::splat(0.5), 0.0, tint);
}

/// Objeto recortado (arma, Echo): centraliza e escala o **conteúdo visível**, ignorando a margem
/// transparente da arte. Use sempre que a imagem for um objeto solto num quadro.
pub fn paint_object(ui: &egui::Ui, uri: &str, rect: Rect, tint: Color32) {
    assets::paint(ui.painter(), uri, rect, Fit::Trim, Vec2::splat(0.5), 0.0, tint);
}

/// Imagem recortada para cobrir o retângulo (object-fit: cover), com foco ajustável.
pub fn paint_cover(ui: &egui::Ui, uri: &str, rect: Rect, clip: Rect, focus: egui::Vec2, tint: Color32) -> bool {
    paint_cover_faded(ui, uri, rect, clip, focus, tint, 0.0)
}

/// Como `paint_cover`, mas a imagem some em degradê na fração esquerda `fade_left` (sem emenda visível).
pub fn paint_cover_faded(ui: &egui::Ui, uri: &str, rect: Rect, clip: Rect, focus: egui::Vec2, tint: Color32, fade_left: f32) -> bool {
    // Sem alinhamento ao pixel: o hero anima o retângulo e o snap faria a arte tremer.
    match assets::texture(ui.ctx(), uri, rect.size(), Fit::Cover) {
        Some(texture) => {
            let (iw, ih) = (texture.size.x.max(1.0), texture.size.y.max(1.0));
            let scale = (rect.width() / iw).max(rect.height() / ih);
            let (vw, vh) = (rect.width() / (iw * scale), rect.height() / (ih * scale));
            let x0 = ((1.0 - vw) * focus.x).clamp(0.0, (1.0 - vw).max(0.0));
            let y0 = ((1.0 - vh) * focus.y).clamp(0.0, (1.0 - vh).max(0.0));
            let uv = Rect::from_min_size(egui::pos2(x0, y0), Vec2::new(vw, vh));
            let f = fade_left.clamp(0.0, 1.0);
            let mut mesh = egui::Mesh::with_texture(texture.id);
            let xm = rect.left() + rect.width() * f;
            let um = uv.left() + uv.width() * f;
            let clear = Color32::TRANSPARENT;
            for (x, u, c) in [(rect.left(), uv.left(), clear), (xm, um, tint), (rect.right(), uv.right(), tint)] {
                mesh.vertices.push(egui::epaint::Vertex { pos: egui::pos2(x, rect.top()), uv: egui::pos2(u, uv.top()), color: c });
                mesh.vertices.push(egui::epaint::Vertex { pos: egui::pos2(x, rect.bottom()), uv: egui::pos2(u, uv.bottom()), color: c });
            }
            for q in 0..2u32 {
                let i = q * 2;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 2, i + 3);
            }
            ui.painter().with_clip_rect(clip).add(mesh);
            true
        }
        None => false,
    }
}

/// Gradiente vertical (topo → base).
pub fn vgradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// Gradiente horizontal (esquerda → direita).
pub fn hgradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// Avatar circular a partir de um asset da pasta do app.
pub fn avatar(ui: &egui::Ui, store: &Store, rect: Rect, icon: Option<&str>, ring: Color32) {
    let p = ui.painter();
    p.circle_filled(rect.center(), rect.width() / 2.0, CONTROL);
    if let Some(rel) = icon {
        paint_round_image(ui.ctx(), ui.painter(), &store.asset_uri(rel), rect, Color32::WHITE);
    }
    ui.painter().circle_stroke(rect.center(), rect.width() / 2.0, Stroke::new(1.5, ring));
}

/// Seta animada (0 = fechada ▸, 1 = aberta ▾).
pub fn chevron(painter: &egui::Painter, center: egui::Pos2, openness: f32, color: Color32) {
    let angle = openness * std::f32::consts::FRAC_PI_2;
    let rot = egui::emath::Rot2::from_angle(angle);
    let pts = [egui::vec2(-2.5, -4.0), egui::vec2(2.5, 0.0), egui::vec2(-2.5, 4.0)].map(|v| center + rot * v);
    painter.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.5, color)));
}

/// Cartão recolhível com cabeçalho inteiro clicável e abertura animada.
pub fn collapsible(
    ui: &mut egui::Ui,
    id: egui::Id,
    default_open: bool,
    header: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui),
) {
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let openness = state.openness(ui.ctx());
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, theme::mix(LINE, LINE_STRONG, openness)))
        .corner_radius(CornerRadius::same(R_PANEL))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let head = egui::Frame::new().inner_margin(egui::Margin::symmetric(S4 as i8, S3 as i8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    chevron(ui.painter(), r.center(), openness, if openness > 0.5 { SKY } else { MUTED });
                    header(ui);
                });
            });
            let resp = ui.interact(head.response.rect, id.with("head"), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(head.response.rect, R_PANEL, with_alpha(STAR, 0.025));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.toggle(ui);
            }
            state.show_body_unindented(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: 0, bottom: S4 as i8 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    body(ui);
                });
            });
        });
    state.store(ui.ctx());
}

/// Milhares com ponto (1.234.567).
pub fn fmt_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Material: ícone sobre o degradê da raridade, quantidade no canto, nome no hover.
pub fn item_tile(ui: &mut egui::Ui, store: &Store, it: &tethys_sync::model::ItemCost, size: f32) -> Response {
    let (ir, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let (t, b) = theme::rarity_gradient(it.rarity);
    let p = ui.painter_at(ir);
    p.rect_filled(ir, R_CONTROL, SHELL);
    theme::gradient_rounded(&p, ir, R_CONTROL, with_alpha(t, 0.30 + 0.15 * hov), with_alpha(b, 0.55 + 0.15 * hov), false);
    if let Some(i) = &it.icon {
        // Os ícones de material têm margem própria: quase sem recuo. Cantos arredondados para a
        // arte acompanhar a borda do tile (antes o quadrado da imagem vazava nos cantos).
        paint_rounded_image(ui, &store.asset_uri(i), ir.shrink(1.0), R_CONTROL - 1);
    }
    p.rect_stroke(ir, R_CONTROL, egui::Stroke::new(1.0, with_alpha(t, 0.25 + 0.5 * hov)), egui::StrokeKind::Inside);
    let label = short_count(it.count as u64);
    let g = p.layout_no_wrap(label, egui::FontId::monospace(FS_LABEL - 1.0), STAR);
    let br = Rect::from_min_size(ir.right_bottom() - g.size() - egui::vec2(5.0, 3.0), g.size() + egui::vec2(4.0, 2.0));
    p.rect_filled(br, 3.0, with_alpha(SHELL, 0.75));
    p.galley(br.min + egui::vec2(2.0, 1.0), g, STAR);
    resp.on_hover_ui(|ui| {
        tip_title(ui, &format!("{} × {}", item_name(store, it.id), fmt_thousands(it.count as u64)), None);
        plan::where_tip(ui, store, it.id);
    })
}

/// Nome de um material. O crédito tem reserva: algumas bibliotecas não trazem o item 2, e o nome
/// é o mesmo que a Encore dá a ele.
pub fn item_name(store: &Store, id: u32) -> String {
    match store.item(id) {
        Some(i) => loc(&i.name).to_string(),
        None if id == farm::GOLD => "Crédito de Conchas".to_owned(),
        None => format!("Item {id}"),
    }
}

/// Quantidade no canto de um ícone: "46", "1,5k", "15k" (o número inteiro fica na dica).
fn short_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=9999 if n % 1000 >= 100 => format!("{},{}k", n / 1000, n % 1000 / 100),
        _ => format!("{}k", fmt_thousands(n / 1000)),
    }
}

/// Soma custos por item, mantendo a ordem da primeira aparição.
pub fn sum_costs<'a>(lists: impl IntoIterator<Item = &'a tethys_sync::model::ItemCost>) -> Vec<tethys_sync::model::ItemCost> {
    let mut out: Vec<tethys_sync::model::ItemCost> = vec![];
    for it in lists {
        match out.iter_mut().find(|x| x.id == it.id) {
            Some(x) => x.count += it.count,
            None => out.push(it.clone()),
        }
    }
    out
}

/// Largura de card que preenche a linha toda: quantas colunas de ~`base` cabem, e divide o espaço.
pub fn fill_width(avail: f32, base: f32, gap: f32) -> f32 {
    let cols = fill_cols(avail, base, gap);
    // Sem arredondar para o ponto inteiro: com onze colunas o resto virava uma margem a mais na
    // direita, e a grade não terminava na mesma linha do cabeçalho. O passo é o da própria egui
    // (1/32 de ponto), com um passo de folga: ela arredonda cada retângulo e, sem a folga, o
    // último card da linha às vezes não cabia e a grade perdia uma coluna.
    const STEP: f32 = 32.0;
    (((avail - gap * (cols - 1.0)) / cols * STEP).floor() - 1.0) / STEP
}

/// Colunas da grade: quantas cabem na largura base. Numa tela estreita (celular) em que só uma
/// caberia, vão duas se cada uma ficar com pelo menos 70% da base: um card esticado na largura
/// toda fica gigante e mostra um item por tela.
pub fn fill_cols(avail: f32, base: f32, gap: f32) -> f32 {
    let cols = ((avail + gap) / (base + gap)).floor().max(1.0);
    if cols == 1.0 && (avail - gap) / 2.0 >= base * 0.7 {
        2.0
    } else {
        cols
    }
}

/// Quantos blocos em cada linha para `n` blocos com até `max` por linha: linhas equilibradas e
/// todas cheias (5 em até 4 = 3 + 2, nunca 4 + um sozinho).
pub fn balanced(n: usize, max: usize) -> Vec<usize> {
    let rows = n.div_ceil(max.max(1));
    (0..rows).map(|i| n / rows + usize::from(i < n % rows)).collect()
}

/// Linha de filtros com rótulo fixo à esquerda ("Elemento", "Arma"…), chips à direita.
pub fn filter_row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    if theme::compact(ui.ctx()) {
        // O rótulo em cima: ao lado ele tirava um quarto da largura dos botões.
        ui.label(RichText::new(label).size(FS_LABEL).color(MUTED));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            add(ui);
        });
        ui.add_space(S1);
        return;
    }
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(76.0, 30.0), Sense::hover());
        ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(FS_CONTROL), MUTED);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            add(ui);
        });
    });
}

/// Texto de uma linha que termina em "…" quando passa de `max_w`.
pub fn text_elided(p: &egui::Painter, pos: egui::Pos2, text: &str, font: egui::FontId, color: Color32, max_w: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    if has_han(&job.text) {
        job.sections.iter_mut().for_each(|s| s.format.extra_letter_spacing = 1.0);
    }
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos, g.size());
    p.galley(pos, g, color);
    r
}

/// Tem ideograma? No tamanho pequeno a fonte do sistema desenha o traço até a borda da casa, e sem
/// folga um encosta no outro. Quem pinta dá 1 ponto entre as letras.
pub fn has_han(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'))
}

/// Altura do nome de um card: duas linhas, para a grade toda ficar na mesma medida.
pub const CARD_NAME_H: f32 = 32.0;

/// Quanto um card de catálogo passa da largura: a arte é quadrada, e embaixo dela vêm o nome (duas
/// linhas) e a linha de classe ou raridade.
pub const CARD_TEXT_H: f32 = 58.0;

/// Nome embaixo da arte `img` de um card de catálogo. Devolve o centro vertical da linha seguinte
/// (classe, estrelas), igual em todas as grades.
pub fn card_caption(p: &egui::Painter, img: Rect, text: &str, color: Color32) -> f32 {
    card_name(p, egui::pos2(img.left() + 3.0, img.bottom() + 6.0), text, color, img.width() - 6.0);
    img.bottom() + 6.0 + CARD_NAME_H + 11.0
}

/// Nome de um card em até duas linhas. "Prisma Criogênico" e "Prisma Fotônico" cortados em uma
/// linha viravam o mesmo "Prisma…": o que diferencia fica no fim. Quebra entre palavras; só corta
/// quando nem duas linhas bastam. Um nome de uma linha fica centrado nas duas.
fn card_name(p: &egui::Painter, at: egui::Pos2, text: &str, color: Color32, w: f32) {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), egui::FontId::new(FS_CONTROL, theme::strong()), color, w.max(10.0));
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(CARD_NAME_H / 2.0));
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    p.galley(at + egui::vec2(0.0, ((CARD_NAME_H - g.size().y) / 2.0).max(0.0).round()), g, color);
}

/// Marcadores `{0}`, `{1}`… que a fonte não preencheu viram "?" (o dado não veio; não inventamos).
/// Devolve o texto e se algum marcador ficou sem valor.
pub fn unfilled_params(text: &str) -> (String, bool) {
    let mut out = String::with_capacity(text.len());
    let mut missing = false;
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let n = tail.chars().take_while(char::is_ascii_digit).count();
        if n > 0 && tail[n..].starts_with('}') {
            out.push_str("**?**");
            missing = true;
            rest = &tail[n + 1..];
        } else {
            out.push('{');
            rest = tail;
        }
    }
    out.push_str(rest);
    (out, missing)
}

/// Selo de peças de uma Sonata: número grande + "peças", com 5 marcas indicando quantas.
pub fn pieces_badge(ui: &mut egui::Ui, pieces: Option<u32>, tint: Color32) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(68.0, 34.0), Sense::hover());
    let p = ui.painter_at(r);
    p.rect(r, CornerRadius::same(R_CONTROL), with_alpha(tint, 0.10), Stroke::new(1.0, with_alpha(tint, 0.35)), egui::StrokeKind::Inside);
    match pieces {
        Some(n) => {
            p.text(egui::pos2(r.left() + 10.0, r.center().y - 3.0), egui::Align2::LEFT_CENTER, n.to_string(), egui::FontId::new(18.0, theme::display()), STAR);
            p.text(egui::pos2(r.left() + 25.0, r.center().y - 2.5), egui::Align2::LEFT_CENTER, "peças", egui::FontId::proportional(FS_LABEL), theme::mix(TEXT, tint, 0.5));
            // 5 marcas: as primeiras `n` acesas.
            let y = r.bottom() - 7.0;
            for i in 0..5u32 {
                let x = r.left() + 10.0 + i as f32 * 9.0;
                let on = i < n;
                p.line_segment([egui::pos2(x, y), egui::pos2(x + 6.0, y)], Stroke::new(2.0, if on { tint } else { with_alpha(tint, 0.18) }));
            }
        }
        None => {
            p.text(r.center(), egui::Align2::CENTER_CENTER, "—", egui::FontId::proportional(FS_CONTROL), MUTED);
        }
    }
    match pieces {
        Some(n) => action_tip(resp, &format!("Efeito ativo com {} desta Sonata", plural(n as u64, "peça equipada", "peças equipadas")), None),
        None => action_tip(resp, "A fonte não informa quantas peças ativam este efeito", None),
    }
}

/// Lista de efeitos de uma Sonata (selo de peças + texto), usada na tela de Echoes e na página do Echo.
pub fn sonata_effects(ui: &mut egui::Ui, effects: &[tethys_sync::model::SonataEffect], tint: Color32) {
    let mut any_missing = false;
    for (i, e) in effects.iter().enumerate() {
        if i > 0 {
            ui.add_space(S2);
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            pieces_badge(ui, e.pieces, tint);
            let (text, missing) = unfilled_params(&e.text);
            any_missing |= missing;
            ui.vertical(|ui| {
                ui.add_space(5.0);
                rich_text(ui, &text, FS_BODY, TEXT, egui::FontFamily::Proportional);
            });
        });
    }
    if any_missing {
        ui.add_space(S1);
        ui.label(RichText::new("? = valor que a fonte (Encore) não informa para esta Sonata. Nada é inventado.").size(FS_LABEL).color(FAINT));
    }
}

/// "61" sem filtro; "12 de 61" com filtro.
pub fn count_label(shown: usize, total: usize) -> String {
    if shown == total {
        total.to_string()
    } else {
        format!("{shown} de {total}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_no_numero_certo() {
        assert_eq!(plural(0u32, "time", "times"), "0 times");
        assert_eq!(plural(1usize, "time", "times"), "1 time");
        assert_eq!(plural(1204u64, "tiro", "tiros"), "1.204 tiros");
        assert_eq!(plural(-3i64, "dia", "dias"), "0 dias");
    }

    #[test]
    fn linhas_sem_bloco_sozinho() {
        assert_eq!(balanced(5, 4), [3, 2]);
        assert_eq!(balanced(4, 3), [2, 2]);
        assert_eq!(balanced(3, 4), [3]);
        assert_eq!(balanced(9, 4), [3, 3, 3]);
        assert!(balanced(0, 4).is_empty());
    }

    /// A linha enche o espaço (sobra menos de 3 pontos) e nunca passa dele, mesmo com a egui
    /// arredondando cada card para cima em 1/32 de ponto.
    #[test]
    fn grade_enche_a_linha_e_sempre_cabe() {
        for k in 0..4000 {
            let avail = 300.0 + k as f32 * 0.37;
            for (base, gap) in [(132.0, 12.0), (104.0, 8.0), (320.0, 12.0)] {
                let (w, cols) = (fill_width(avail, base, gap), fill_cols(avail, base, gap));
                let drawn = (w * 32.0).ceil() / 32.0;
                let used = drawn * cols + gap * (cols - 1.0);
                assert!(used < avail && avail - used < 3.0, "{avail} com base {base}: usou {used}");
            }
        }
    }

    #[test]
    fn texto_da_fonte_em_portugues() {
        assert_eq!(prose("causa 54.08% de dano"), "causa 54,08% de dano");
        assert_eq!(multiplier("46.81%*2+9%"), "46,81% × 2 + 9%");
        // Milhar, versão e destaque não são decimais nem conta.
        assert_eq!(prose("1.000 na 0.1.4, 9%**x**"), "1.000 na 0.1.4, 9%**x**");
        assert_eq!(prose("dano de 9**a**"), "dano de 9**a**");
        assert_eq!(prose("Rover\n: Aniquilante"), "Rover: Aniquilante");
        // Título em destaque junto do parágrafo dele; entre parágrafos, uma linha em branco.
        assert_eq!(prose("**ATQ Básico**\n\nCausa dano.\n\n\n**Outro**\nfim"), "**ATQ Básico**\nCausa dano.\n\n**Outro**\nfim");
        assert_eq!(prose("**A** e **B**\n\nfim"), "**A** e **B**\n\nfim");
    }

    #[test]
    fn contagem_curta() {
        assert_eq!([46, 1000, 1500, 5000, 15_000, 330_000].map(short_count), ["46", "1k", "1,5k", "5k", "15k", "330k"]);
    }

    #[test]
    fn tempo_passado_em_portugues() {
        assert_eq!(ago_secs(30), "agora");
        assert_eq!(ago_secs(120), "há 2 min");
        assert_eq!(ago_secs(3 * 3600), "há 3 h");
        assert_eq!(ago_secs(86_400), "há 1 dia");
        assert_eq!(ago_secs(3 * 86_400), "há 3 dias");
    }
}
