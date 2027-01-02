//! Novidades: o `docs/CHANGELOG.md` lido dentro do app.
//!
//! O changelog vai embutido no executável (`include_str!`): funciona sem rede, na web e logo
//! depois de uma atualização. À esquerda, a linha do tempo das versões (o tamanho do ponto é o
//! número de mudanças da versão); à direita, a versão escolhida numa coluna de leitura.
//!
//! Abre sozinha uma vez quando o app muda de versão (as versões novas desde a última visita
//! ficam marcadas), pela paleta (Ctrl+K → Novidades) e por Configurações → Atualizações.

use super::*;
use crate::app::Ctx;
use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Align2, FontId, Key};
use std::sync::OnceLock;
use tethys_sync::update::Version;

const CHANGELOG: &str = include_str!("../../../../docs/CHANGELOG.md");

/// Largura da coluna de leitura (linha confortável para texto corrido).
const READ_W: f32 = 720.0;
/// Largura da linha do tempo das versões.
const RAIL_W: f32 = 236.0;
const ROW_H: f32 = 58.0;

/// Mudança "Mudado/Alterado": um azul só desta tela (o tema não tem azul de acento).
const CHANGED: Color32 = Color32::from_rgb(0x60, 0xA5, 0xFA);

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// `None` = "Não lançado" (só aparece em build de dev).
    pub version: Option<String>,
    /// `AAAA-MM-DD`.
    pub date: Option<String>,
    pub title: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    pub text: String,
    /// Subitens (já com a profundidade: 1 = primeiro recuo).
    pub children: Vec<(u8, String)>,
}

impl Release {
    pub fn count(&self) -> usize {
        self.sections.iter().map(|s| s.items.len()).sum()
    }
    fn label(&self) -> &str {
        self.version.as_deref().unwrap_or("Em desenvolvimento")
    }
}

/// Lê o changelog: só as versões numeradas (`## [x.y.z · data] — título`) e o "Não lançado". As
/// entradas antigas só com data são do protótipo em HTML, de antes do app.
pub fn parse(md: &str) -> Vec<Release> {
    let mut out: Vec<Release> = vec![];
    let mut keep = false;
    for line in md.lines() {
        if let Some(h) = line.strip_prefix("## [") {
            keep = false;
            let Some((tag, rest)) = h.split_once(']') else { continue };
            let title = rest.trim().trim_start_matches('—').trim().to_string();
            if tag.trim().eq_ignore_ascii_case("não lançado") {
                out.push(Release { version: None, date: None, title, sections: vec![] });
                keep = true;
                continue;
            }
            let mut parts = tag.split('·').map(str::trim);
            let ver = parts.next().unwrap_or("");
            if Version::parse(ver).is_some() {
                out.push(Release { version: Some(ver.to_string()), date: parts.next().map(str::to_string), title, sections: vec![] });
                keep = true;
            }
            continue;
        }
        if !keep {
            continue;
        }
        let Some(rel) = out.last_mut() else { continue };
        if let Some(name) = line.strip_prefix("### ") {
            rel.sections.push(Section { name: name.trim().to_string(), items: vec![] });
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        // Separador entre versões (`---`) não é texto de item.
        if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_')) {
            continue;
        }
        let Some(text) = t.strip_prefix("- ") else {
            // Linha de continuação de um item (texto quebrado à mão): junta ao último.
            if !t.is_empty() {
                if let Some(it) = rel.sections.last_mut().and_then(|s| s.items.last_mut()) {
                    match it.children.last_mut() {
                        Some((_, c)) => {
                            c.push(' ');
                            c.push_str(t);
                        }
                        None => {
                            it.text.push(' ');
                            it.text.push_str(t);
                        }
                    }
                }
            }
            continue;
        };
        if rel.sections.is_empty() {
            rel.sections.push(Section { name: "Mudanças".into(), items: vec![] });
        }
        let sec = rel.sections.last_mut().expect("seção");
        if indent == 0 {
            sec.items.push(Item { text: text.to_string(), children: vec![] });
        } else if let Some(it) = sec.items.last_mut() {
            it.children.push(((indent / 2).clamp(1, 3) as u8, text.to_string()));
        }
    }
    // "Não lançado" vazio não aparece; e só em build de dev (no release ele não existe).
    out.retain(|r| r.version.is_some() || (cfg!(debug_assertions) && r.count() > 0));
    out
}

fn releases() -> &'static [Release] {
    static R: OnceLock<Vec<Release>> = OnceLock::new();
    R.get_or_init(|| parse(CHANGELOG))
}

/// A tela abre sozinha nesta abertura? `Some(desde)` quando o app mudou de versão desde a última
/// vez (`desde` = a versão anterior, cujas sucessoras ficam marcadas como novas). Quem já usava o
/// app antes desta tela existir (`seen` vazio, mas com biblioteca) vê as notas desta versão, com a
/// anterior do changelog como base. Primeira abertura de todas não abre nada.
pub fn opened_after_update(seen: Option<&str>, had_library: bool) -> Option<Option<String>> {
    let current = env!("CARGO_PKG_VERSION");
    let cur = Version::parse(current)?;
    if !releases().iter().any(|r| r.version.as_deref() == Some(current)) {
        return None;
    }
    match seen {
        Some(s) => Version::parse(s).filter(|v| *v < cur).map(|_| Some(s.to_string())),
        None if had_library => {
            let prev = releases().iter().filter_map(|r| r.version.as_deref()).filter(|v| Version::parse(v).is_some_and(|v| v < cur)).max_by_key(|v| Version::parse(v));
            Some(prev.map(str::to_string))
        }
        None => None,
    }
}

#[derive(Default)]
pub struct NewsState {
    /// Versão aberta (`None` = a mais recente).
    selected: Option<String>,
    /// Versões novas desde a última visita: as maiores que esta.
    pub since: Option<String>,
    /// Troca de versão: quando a nova entrou (para o conteúdo subir de leve).
    t0: f64,
    /// Seção para onde rolar no próximo quadro (clique na contagem).
    jump: Option<usize>,
}

impl NewsState {
    /// Abre já mostrando o que mudou desde `since`.
    pub fn opened_since(since: Option<String>) -> Self {
        Self { since, ..Default::default() }
    }
}

fn section_color(name: &str) -> Color32 {
    match name.to_lowercase().as_str() {
        "adicionado" => CALM,
        "mudado" | "alterado" => CHANGED,
        "corrigido" => SIGNAL,
        "removido" => LAMENT,
        _ => MUTED,
    }
}

const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

/// `2026-12-13` → (`13 de dezembro de 2026`, `13 dez 2026`).
fn dates(iso: &str) -> Option<(String, String)> {
    let mut it = iso.split('-');
    let (y, m, d) = (it.next()?, it.next()?.parse::<usize>().ok()?, it.next()?.parse::<u32>().ok()?);
    let month = MONTHS.get(m.checked_sub(1)?)?;
    Some((format!("{d} de {month} de {y}"), format!("{d} {} {y}", &month[..3])))
}

fn is_new(r: &Release, since: Option<&str>) -> bool {
    match (r.version.as_deref().and_then(Version::parse), since.and_then(Version::parse)) {
        (Some(v), Some(s)) => v > s,
        _ => false,
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut NewsState) {
    let all = releases();
    let current = env!("CARGO_PKG_VERSION");
    if all.is_empty() {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| empty_state(ui, "Sem novidades", "O changelog deste build está vazio."));
        return;
    }
    let sel = st.selected.as_deref().and_then(|v| all.iter().position(|r| r.label() == v)).unwrap_or(0);
    let now = ui.input(|i| i.time);

    // ↑/↓ (ou K/J) trocam de versão.
    if !ui.ctx().egui_wants_keyboard_input() {
        let step = ui.input(|i| (i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::J)) as isize - (i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::K)) as isize);
        if step != 0 {
            let next = (sel as isize + step).clamp(0, all.len() as isize - 1) as usize;
            if next != sel {
                st.selected = Some(all[next].label().to_string());
                st.t0 = now;
            }
        }
    }

    let avail = ui.available_rect_before_wrap();
    let narrow = avail.width() < 760.0;
    egui::Panel::top("news-head").frame(egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S5 as i8, bottom: S4 as i8 })).show(ui, |ui| {
        let newer = all.iter().filter(|r| is_new(r, st.since.as_deref())).count();
        let sub = match (&st.since, newer) {
            (Some(s), n) if n > 0 => format!("Você está na {current}. {n} {} desde a {s}, a última que você abriu.", if n == 1 { "versão nova" } else { "versões novas" }),
            _ => format!("Você está na {current}. O que mudou em cada versão do TETHYS."),
        };
        page_header(ui, "Novidades", &sub, |_| {});
    });

    if !narrow {
        egui::Panel::left("news-rail").resizable(false).exact_size(RAIL_W + S5).frame(egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8, right: 0, top: 0, bottom: 0 })).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("news-rail").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(S4);
                if let Some(pick) = rail(ui, all, sel, current, st.since.as_deref()) {
                    st.selected = Some(all[pick].label().to_string());
                    st.t0 = now;
                }
                ui.add_space(S5);
            });
        });
    }

    egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: 0, bottom: 0 })).show(ui, |ui| {
        let r = &all[sel];
        let jump = st.jump.take();
        egui::ScrollArea::vertical().id_salt(("news-read", sel)).auto_shrink([false, false]).show(ui, |ui| {
            // Na janela estreita a linha do tempo vira uma fileira de versões no topo.
            if narrow {
                ui.add_space(S4);
                ui.horizontal_wrapped(|ui| {
                    for (i, x) in all.iter().enumerate() {
                        let resp = chip(ui, cx.store, i == sel, None, is_new(x, st.since.as_deref()).then_some(CALM), x.label(), Some(x.count()));
                        if resp.clicked() {
                            st.selected = Some(x.label().to_string());
                            st.t0 = now;
                        }
                    }
                });
                ui.add_space(S4);
            }
            let w = ui.available_width().min(READ_W);
            ui.set_max_width(w);
            // Troca de versão: o texto entra subindo 10 px e acendendo (220 ms).
            let k = if theme::reduced(ui.ctx()) { 1.0 } else { crate::motion::ease_out(crate::motion::progress(ui.ctx(), st.t0, 0.22)) };
            ui.add_space(if narrow { S2 } else { S5 } + 10.0 * (1.0 - k));
            crate::motion::with_opacity(ui, k, |ui| reading(ui, r, current, st.since.as_deref(), &mut st.jump, jump));
        });
    });
}

/// Linha do tempo das versões. Devolve a versão clicada.
fn rail(ui: &mut egui::Ui, all: &[Release], sel: usize, current: &str, since: Option<&str>) -> Option<usize> {
    let max = all.iter().map(Release::count).max().unwrap_or(1).max(1) as f32;
    let w = ui.available_width() - S2;
    let (area, _) = ui.allocate_exact_size(vec2(w, ROW_H * all.len() as f32), egui::Sense::hover());
    let p = ui.painter();
    let line_x = area.left() + 14.0;
    // O fio liga as versões em ordem (o tempo corre de cima para baixo, da mais nova para a mais
    // antiga); é a linha do tempo, não enfeite.
    if all.len() > 1 {
        p.vline(line_x, (area.top() + ROW_H / 2.0)..=(area.bottom() - ROW_H / 2.0), Stroke::new(1.0, LINE));
    }
    let mut picked = None;
    for (i, r) in all.iter().enumerate() {
        let row = Rect::from_min_size(pos2(area.left(), area.top() + i as f32 * ROW_H), vec2(w, ROW_H));
        let resp = ui.interact(row, ui.scope_id().with(("news-row", i)), egui::Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let on = i == sel;
        let p = ui.painter();
        if on || hov > 0.0 {
            p.rect_filled(row.shrink2(vec2(0.0, 3.0)), R_CONTROL, if on { CONTROL } else { with_alpha(CONTROL, hov) });
        }
        let fresh = is_new(r, since);
        let here = r.version.as_deref() == Some(current);
        // Ponto: o tamanho é o número de mudanças da versão.
        let rad = 3.0 + 4.5 * (r.count() as f32 / max).sqrt();
        let c = pos2(line_x, row.center().y);
        let dot = if on { STAR } else if fresh { CALM } else { mix(LINE_STRONG, MUTED, hov) };
        p.circle_filled(c, rad + 3.0, if on { CONTROL } else { BASE });
        p.circle_filled(c, rad, dot);
        let x = line_x + 18.0;
        let g = p.text(pos2(x, row.center().y - 9.0), Align2::LEFT_CENTER, r.label(), FontId::new(FS_BODY + 1.0, if r.version.is_some() { egui::FontFamily::Monospace } else { theme::strong() }), if on { STAR } else { mix(TEXT, STAR, hov) });
        let n = r.count();
        let date = r.date.as_deref().and_then(dates).map(|d| d.1);
        let meta = match date {
            Some(d) => format!("{d} · {n} {}", if n == 1 { "mudança" } else { "mudanças" }),
            None => format!("{n} {}", if n == 1 { "mudança" } else { "mudanças" }),
        };
        p.text(pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, meta, FontId::proportional(FS_LABEL), MUTED);
        // Marca ao lado do número: esta é a versão aberta agora, ou é nova para você.
        let tag = if here { Some(("esta", STAR)) } else if fresh { Some(("nova", CALM)) } else { None };
        if let Some((t, col)) = tag {
            let tg = p.layout_no_wrap(t.to_string(), FontId::proportional(FS_LABEL - 1.0), col);
            let tr = Rect::from_min_size(pos2(g.right() + S2, g.center().y - tg.size().y / 2.0 - 2.0), tg.size() + vec2(10.0, 4.0));
            p.rect(tr, R_CONTROL, with_alpha(col, 0.10), Stroke::new(1.0, with_alpha(col, 0.35)), egui::StrokeKind::Inside);
            p.galley(tr.min + vec2(5.0, 2.0), tg, col);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

/// Coluna de leitura de uma versão.
fn reading(ui: &mut egui::Ui, r: &Release, current: &str, since: Option<&str>, jump_req: &mut Option<usize>, jump: Option<usize>) {
    // Rótulo: número e data por extenso.
    let mut kicker = match &r.version {
        Some(v) => format!("Versão {v}"),
        // O título já diz "Em desenvolvimento".
        None => "Entra na próxima versão".into(),
    };
    if let Some((long, _)) = r.date.as_deref().and_then(dates) {
        kicker += &format!(" · {long}");
    }
    ui.label(theme::label(kicker));
    ui.add_space(S1);
    let title = match (r.title.is_empty(), &r.version) {
        (false, _) => r.title.clone(),
        (true, Some(v)) => format!("TETHYS {v}"),
        (true, None) => r.label().to_owned(),
    };
    ui.label(RichText::new(title).font(FontId::new(30.0, theme::display())).color(STAR));
    if r.version.as_deref() == Some(current) {
        ui.label(RichText::new("É a versão que você está usando.").color(MUTED).size(FS_CONTROL));
    } else if is_new(r, since) {
        ui.label(RichText::new("Nova desde a sua última visita.").color(CALM).size(FS_CONTROL));
    }
    ui.add_space(S3);

    // Contagem por seção: cada uma leva à seção.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = S2;
        for (i, s) in r.sections.iter().enumerate() {
            let col = section_color(&s.name);
            let resp = count_pill(ui, col, &s.name, s.items.len());
            if resp.clicked() {
                *jump_req = Some(i);
            }
        }
    });
    ui.add_space(S5);

    for (i, s) in r.sections.iter().enumerate() {
        let col = section_color(&s.name);
        let head = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            let (d, _) = ui.allocate_exact_size(vec2(8.0, 20.0), egui::Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, col);
            ui.label(RichText::new(&s.name).font(FontId::new(FS_READOUT, theme::strong())).color(STAR));
            ui.label(RichText::new(s.items.len().to_string()).monospace().color(MUTED));
        });
        if jump == Some(i) {
            head.response.scroll_to_me(Some(egui::Align::TOP));
        }
        ui.add_space(S3);
        for it in &s.items {
            item(ui, it, col);
            ui.add_space(S3);
        }
        ui.add_space(S4);
    }
    if let Some(v) = &r.version {
        let url = format!("https://github.com/{}/releases/tag/v{v}", tethys_sync::update::REPO);
        let resp = ui.add(egui::Label::new(crate::theme::ic_after("Release desta versão no GitHub", crate::theme::icon::EXTERNAL_LINK, FS_CONTROL, Some(MUTED))).sense(egui::Sense::click()));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }
    ui.add_space(64.0);
}

/// Pílula "● Adicionado 41".
fn count_pill(ui: &mut egui::Ui, col: Color32, name: &str, n: usize) -> egui::Response {
    let font = FontId::proportional(FS_CONTROL);
    let g = ui.painter().layout_no_wrap(name.to_string(), font.clone(), TEXT);
    let ng = ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_CONTROL), MUTED);
    let size = vec2(12.0 + 8.0 + 6.0 + g.size().x + 6.0 + ng.size().x + 12.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect(rect, R_CONTROL, mix(PANEL, CONTROL, hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    p.circle_filled(pos2(rect.left() + 16.0, rect.center().y), 3.5, col);
    p.galley(pos2(rect.left() + 26.0, rect.center().y - g.size().y / 2.0), g.clone(), TEXT);
    p.galley(pos2(rect.left() + 26.0 + g.size().x + 6.0, rect.center().y - ng.size().y / 2.0), ng, MUTED);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Texto do changelog: `**destaque**` em negrito claro e `código` em monoespaçada com fundo.
fn job(text: &str, size: f32, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let lh = Some(size * 1.6);
    for (bi, chunk) in text.split("**").enumerate() {
        let bold = bi % 2 == 1;
        for (ci, part) in chunk.split('`').enumerate() {
            if part.is_empty() {
                continue;
            }
            let code = ci % 2 == 1;
            let fmt = if code {
                TextFormat { font_id: FontId::monospace(size - 1.5), color: TEXT, background: with_alpha(STAR, 0.07), line_height: lh, ..Default::default() }
            } else {
                TextFormat { font_id: FontId::new(size, if bold { theme::strong() } else { egui::FontFamily::Proportional }), color: if bold { STAR } else { color }, line_height: lh, ..Default::default() }
            };
            job.append(part, 0.0, fmt);
        }
    }
    job.wrap.max_width = width;
    job
}

/// Um item: marcador na cor da seção, o texto e os subitens recuados.
fn item(ui: &mut egui::Ui, it: &Item, col: Color32) {
    const IND: f32 = 18.0;
    let w = ui.available_width();
    let g = ui.painter().layout_job(job(&it.text, 15.0, TEXT, w - IND));
    let (rect, _) = ui.allocate_exact_size(vec2(w, g.size().y), egui::Sense::hover());
    let first = g.rows.first().map_or(12.0, |r| r.rect().height());
    ui.painter().circle_filled(pos2(rect.left() + 4.0, rect.top() + first / 2.0), 2.5, with_alpha(col, 0.9));
    ui.painter().galley(pos2(rect.left() + IND, rect.top()), g, TEXT);
    for (depth, c) in &it.children {
        let x0 = IND * (*depth as f32 + 1.0);
        let g = ui.painter().layout_job(job(c, 14.0, mix(TEXT, MUTED, 0.35), w - x0));
        ui.add_space(S1);
        let (rect, _) = ui.allocate_exact_size(vec2(w, g.size().y), egui::Sense::hover());
        let first = g.rows.first().map_or(12.0, |r| r.rect().height());
        ui.painter().hline((rect.left() + x0 - 12.0)..=(rect.left() + x0 - 6.0), rect.top() + first / 2.0, Stroke::new(1.0, LINE_STRONG));
        ui.painter().galley(pos2(rect.left() + x0, rect.top()), g, TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "# Diário\n\n## [Não lançado]\n\n### Corrigido\n- **A:** b.\n\n## [0.1.4 · 2026-12-13] — Título da 0.1.4\n\n### Adicionado\n- **Um:** texto `código`.\n  - sub um\n    - sub dois\n- Dois\n  continua aqui.\n\n### Corrigido\n- Três\n\n## [2026-12-08] — Protótipo\n\n### Adicionado\n- não entra\n";

    #[test]
    fn le_versoes_secoes_e_subitens() {
        let r = parse(MD);
        let v: Vec<_> = r.iter().filter(|x| x.version.is_some()).collect();
        assert_eq!(v.len(), 1, "a entrada só com data (protótipo) fica de fora");
        let x = v[0];
        assert_eq!(x.version.as_deref(), Some("0.1.4"));
        assert_eq!(x.date.as_deref(), Some("2026-12-13"));
        assert_eq!(x.title, "Título da 0.1.4");
        assert_eq!(x.sections.len(), 2);
        assert_eq!(x.sections[0].items.len(), 2);
        assert_eq!(x.sections[0].items[0].children, vec![(1, "sub um".to_string()), (2, "sub dois".to_string())]);
        assert_eq!(x.sections[0].items[1].text, "Dois continua aqui.");
        assert_eq!(x.count(), 3);
    }

    #[test]
    fn separador_entre_versoes_nao_vira_texto() {
        let r = parse("## [0.1.7 · 2026-12-20] — X\n\n### Adicionado\n- Um\n  - sub\n\n---\n\n## [0.1.6 · 2026-12-14] — Y\n\n### Adicionado\n- Dois\n\n***\n");
        assert_eq!(r[0].sections[0].items[0].children, vec![(1, "sub".to_string())]);
        assert_eq!(r[1].sections[0].items[0].text, "Dois");
        // No changelog de verdade, nenhum texto termina com o separador.
        for rel in releases() {
            for it in rel.sections.iter().flat_map(|s| &s.items) {
                assert!(!it.text.ends_with("---") && it.children.iter().all(|(_, c)| !c.ends_with("---")), "{:?}", rel.version);
            }
        }
    }

    #[test]
    fn datas_por_extenso() {
        assert_eq!(dates("2026-12-13"), Some(("13 de dezembro de 2026".into(), "13 dez 2026".into())));
        assert_eq!(dates("2026-3-1"), Some(("1 de março de 2026".into(), "1 mar 2026".into())));
        assert_eq!(dates("x"), None);
    }

    #[test]
    fn changelog_real_tem_a_versao_atual() {
        assert!(!releases().is_empty());
        assert!(releases().iter().any(|r| r.version.as_deref() == Some("0.1.4")));
    }
}
