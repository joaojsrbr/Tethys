//! Echoes e Sonatas, e Inimigos.
//!
//! Echoes: filtro principal por Sonata (grade de conjuntos com ícone; o conjunto escolhido mostra os
//! efeitos de 2/5 peças), mais elemento, classe e busca. Inimigos: elemento, classe e busca.
//! A fonte informa a classe só como número; a UI mostra pontos, sem inventar nome ou custo.

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tethys_sync::model::{Echo, Monster};

impl Default for EchoesState {
    fn default() -> Self {
        Self { query: String::new(), sonata: None, elements: BTreeSet::new(), classes: BTreeSet::new(), sonatas_open: false, grid: 1, sort: Sort::Source }
    }
}

/// Ordem das listas de Echoes e de inimigos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// Como a fonte lista.
    Source,
    /// Classe maior primeiro.
    Class,
    Name,
}

const SORTS: [(Sort, &str); 3] = [(Sort::Source, "Ordem da fonte"), (Sort::Class, "Classe"), (Sort::Name, "Nome")];

impl EchoesState {
    /// Tira busca e filtros; a grade e a ordem ficam.
    fn clear(&mut self) {
        *self = Self { sonatas_open: self.sonatas_open, grid: self.grid, sort: self.sort, ..Default::default() };
    }
}

impl MonstersState {
    /// Tira busca e filtros; a grade, a ordem e o inimigo aberto ficam.
    fn clear(&mut self) {
        *self = Self { grid: self.grid, sort: self.sort, selected: self.selected, ..Default::default() };
    }
}

impl Default for MonstersState {
    fn default() -> Self {
        Self { query: String::new(), elements: BTreeSet::new(), classes: BTreeSet::new(), selected: None, grid: 1, sort: Sort::Source }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EchoesState {
    pub query: String,
    pub sonata: Option<u32>,
    pub elements: BTreeSet<u32>,
    pub classes: BTreeSet<u8>,
    pub sonatas_open: bool,
    /// Densidade da grade (0 compacta, 1 padrão, 2 ampla).
    pub grid: u8,
    pub sort: Sort,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MonstersState {
    pub query: String,
    pub elements: BTreeSet<String>,
    pub classes: BTreeSet<u8>,
    pub selected: Option<u32>,
    /// Densidade da grade (0 compacta, 1 padrão, 2 ampla).
    pub grid: u8,
    pub sort: Sort,
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, v: T) {
    if !set.remove(&v) {
        set.insert(v);
    }
}

/// Cor por classe (0..3 nos Echoes, 1..4 nos inimigos): só para leitura visual, não é dado.
fn class_color(rank: u8) -> Color32 {
    match rank {
        0 => theme::rarity_gradient(2).0,
        1 => theme::rarity_gradient(3).0,
        2 => theme::rarity_gradient(4).0,
        _ => theme::rarity_gradient(5).0,
    }
}

/// Rótulo da classe: a fonte só dá um número, então mostramos "Classe N" (1 = mais comum).
fn class_name(rank: u8) -> String {
    format!("Classe {}", rank + 1)
}

const CLASS_HINT: &str = "Classe como a fonte informa (1 a 4). A fonte não traz nome nem custo da classe.";

/// Tooltip de classe (rico, padrão do app).
fn class_tip(resp: egui::Response, class: u8) -> egui::Response {
    super::rich_tip(resp, Some("Classe"), &class_name(class), CLASS_HINT, None)
}

// ---------------------------------------------------------------------------
// Echoes
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut EchoesState) {
    let Some(lib) = cx.store.library.clone().filter(|l| !l.echoes.is_empty()) else {
        empty_page(ui, cx, "Echoes e Sonatas", "Nenhum Echo na pasta do app", "Sincronize para baixar os Echoes e as Sonatas.");
        return;
    };
    let q = fold(st.query.trim());
    let mut items: Vec<&Echo> = lib
        .echoes
        .iter()
        .filter(|e| q.is_empty() || e.name.values().any(|n| fold(n).contains(&q)))
        .filter(|e| st.sonata.is_none_or(|s| e.sonatas.contains(&s)))
        .filter(|e| st.elements.is_empty() || e.element_id.is_some_and(|x| st.elements.contains(&x)))
        .filter(|e| st.classes.is_empty() || st.classes.contains(&e.class))
        .collect();
    match st.sort {
        Sort::Source => {}
        Sort::Class => items.sort_by_key(|e| (std::cmp::Reverse(e.class), fold(loc(&e.name)))),
        Sort::Name => items.sort_by_key(|e| fold(loc(&e.name))),
    }

    let mut hdr = ListHeader::begin(ui.ctx(), "echoes");
    let active = st.elements.len() + st.classes.len() + st.sonata.is_some() as usize;
    egui::Panel::top("echoes-toolbar").frame(hdr.frame()).show(ui, |ui| {
        hdr.title_row(ui, "Echoes e Sonatas", count_label(items.len(), lib.echoes.len()), active, |ui| {
            let filtered = active > 0 || !st.query.is_empty();
            let EchoesState { grid, sort, query, .. } = st;
            if list_tools(ui, grid, |ui| sort_menu(ui, "echoes-sort", sort, &SORTS), query, "Buscar Echo (PT ou EN)", filtered) {
                st.clear();
            }
        });
        hdr.filters(ui, |ui| {
            filter_row(ui, "Elemento", |ui| {
                for e in &lib.elements {
                    let n = lib.echoes.iter().filter(|x| x.element_id == Some(e.id)).count();
                    if chip(ui, cx.store, st.elements.contains(&e.id), e.icon.as_deref(), None, loc(&e.name), Some(n)).clicked() {
                        toggle(&mut st.elements, e.id);
                    }
                }
            });
            filter_row(ui, "Classe", |ui| {
                let classes: BTreeSet<u8> = lib.echoes.iter().map(|e| e.class).collect();
                for c in classes {
                    let n = lib.echoes.iter().filter(|x| x.class == c).count();
                    let r = chip(ui, cx.store, st.classes.contains(&c), None, Some(class_color(c)), &class_name(c), Some(n));
                    if class_tip(r, c).clicked() {
                        toggle(&mut st.classes, c);
                    }
                }
            });
        });
    });

    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
    let out = hdr.scroll_area(ui.ctx(), "echoes-grid").show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S1 as i8, bottom: 48 }).show(ui, |ui| {
            // --- seletor de Sonata ---
            let mut go = None;
            sonata_picker(ui, cx.store, &lib, st, &mut go);
            if let Some(id) = go {
                cx.actions.push(Action::OpenBuild(id));
            }

            // --- grade ---
            ui.add_space(S4);
            if items.is_empty() {
                if empty_filtered(ui, "Nenhum Echo com esses filtros", "Tente outra Sonata ou remova um filtro.") {
                    st.clear();
                }
                return;
            }
            let w = fill_width(ui.available_width(), 120.0 * grid_scale(st.grid), S3);
            ui.spacing_mut().item_spacing = Vec2::splat(S3);
            let mut grid = crate::motion::Grid::begin(ui, "echoes", crate::motion::key_of(items.iter().map(|e| e.id as u64)));
            let mut keys = ListKeys::begin(ui, "echoes");
            list_order(ui.ctx(), "echoes", items.iter().map(|e| e.id));
            ui.horizontal_wrapped(|ui| {
                for e in &items {
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, w + super::CARD_TEXT_H), Sense::click());
                    keys.item(ui, e.id, &resp);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let (rect, a) = grid.item(e.id as u64, rect);
                    let (hov, grow, rect) = crate::motion::card(ui, &resp, rect);
                    let w = rect.width();
                    let old_opacity = ui.opacity();
                    ui.set_opacity(old_opacity * a);
                    let tint = e.element_id.and_then(|id| element(&lib, id)).map(|x| element_color(&x.key)).unwrap_or(MUTED);
                    let cc = class_color(e.class);
                    let p = ui.painter();
                    if hov > 0.0 {
                        theme::glow(p, rect.center_bottom(), vec2(w, 36.0), with_alpha(tint, 0.25 * hov));
                    }
                    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
                    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(tint, 0.8), hov)), egui::StrokeKind::Inside);
                    let img = Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(w - 10.0));
                    let ip = ui.painter_at(img);
                    ip.rect_filled(img, R_CONTROL, SHELL);
                    ip.rect_filled(img, R_CONTROL, mix(CONTROL, ACTIVE, hov));
                    theme::glow(&ip, img.center(), img.size() * 0.5, with_alpha(tint, 0.25));
                    match &e.icon {
                        Some(i) => super::paint_icon(ui, &cx.store.asset_uri(i), img.shrink(4.0).expand(img.width() * 0.015 * grow), Color32::WHITE),
                        None => {
                            ip.text(img.center(), Align2::CENTER_CENTER, "sem imagem", FontId::proportional(FS_LABEL), FAINT);
                        }
                    }
                    if let Some(icon) = e.element_id.and_then(|id| element(&lib, id)).and_then(|x| x.icon.as_deref()) {
                        let er = Rect::from_min_size(img.min + vec2(5.0, 5.0), Vec2::splat(22.0));
                        ip.circle_filled(er.center(), 12.0, with_alpha(BASE, 0.7));
                        super::paint_icon(ui, &cx.store.asset_uri(icon), er.shrink(2.0), Color32::WHITE);
                    }
                    // Sonatas possíveis: ícones na faixa de baixo da arte (nomes no hover).
                    let sicons: Vec<&str> = e.sonatas.iter().filter_map(|sid| lib.sonata(*sid)).filter_map(|s| s.icon.as_deref()).collect();
                    if !sicons.is_empty() {
                        const SZ: f32 = 26.0;
                        let shown = sicons.len().min(4);
                        let extra = sicons.len() - shown;
                        let strip_w = shown as f32 * (SZ - 6.0) + 6.0 + if extra > 0 { 24.0 } else { 0.0 };
                        let sr = Rect::from_min_size(pos2(img.right() - strip_w - 6.0, img.bottom() - SZ - 6.0), vec2(strip_w + 2.0, SZ + 2.0));
                        ip.rect_filled(sr.expand(2.0), 255, with_alpha(BASE, 0.75));
                        for (k, i) in sicons.iter().take(shown).enumerate() {
                            let c = pos2(sr.left() + 1.0 + SZ / 2.0 + k as f32 * (SZ - 6.0), sr.center().y);
                            ip.circle_filled(c, SZ / 2.0, SHELL);
                            ip.circle_stroke(c, SZ / 2.0, Stroke::new(1.0, LINE_STRONG));
                            super::paint_icon(ui, &cx.store.asset_uri(i), Rect::from_center_size(c, Vec2::splat(SZ - 4.0)), Color32::WHITE);
                        }
                        if extra > 0 {
                            ip.text(pos2(sr.right() - 4.0, sr.center().y), Align2::RIGHT_CENTER, format!("+{extra}"), FontId::monospace(FS_LABEL), TEXT);
                        }
                    }
                    let tp = ui.painter_at(rect.shrink(4.0));
                    let my = super::card_caption(&tp, img, loc(&e.name), mix(TEXT, STAR, hov));
                    tp.circle_filled(pos2(rect.left() + 11.0, my), 3.0, cc);
                    tp.text(pos2(rect.left() + 18.0, my), Align2::LEFT_CENTER, class_name(e.class), FontId::proportional(FS_LABEL), MUTED);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let names: Vec<&str> = e.sonatas.iter().filter_map(|sid| lib.sonata(*sid)).map(|s| loc(&s.name)).collect();
                    ui.set_opacity(old_opacity);
                    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                    let resp = if names.is_empty() {
                        resp
                    } else {
                        resp.on_hover_ui(|ui| {
                            super::tip_title(ui, loc(&e.name), Some(&class_name(e.class)));
                            super::tip_section(ui, &plural(names.len(), "Sonata", "Sonatas"));
                            for n in &names {
                                ui.label(RichText::new(*n).size(FS_LABEL + 1.0).color(TEXT));
                            }
                            super::tip_hint(ui, "Clique para abrir o Echo.");
                        })
                    };
                    if resp.clicked() {
                        // O ícone sai do card e pousa na arte do topo da página.
                        crate::motion::launch(ui.ctx(), img, R_CONTROL as f32);
                        cx.actions.push(Action::Go(View::Echo(e.id)));
                    }
                }
            });
            grid.end(ui.ctx());
            keys.end(ui.ctx());
        });
    });
    hdr.end(ui, Some(&out));
    });
}

/// Grade de Sonatas: clique filtra; a escolhida mostra os efeitos.
fn sonata_picker(ui: &mut egui::Ui, store: &Store, lib: &tethys_sync::model::Library, st: &mut EchoesState, go: &mut Option<u32>) {
    let (sonatas, echoes) = (&lib.sonatas, &lib.echoes);
    egui::Frame::new().fill(with_alpha(PANEL, 0.85)).stroke(Stroke::new(1.0, LINE_STRONG)).corner_radius(R_PANEL).inner_margin(S4 as i8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (hr, hresp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
        let open = ui.ctx().animate_bool_with_time(hresp.id, st.sonatas_open, 0.2);
        ui.painter().text(hr.left_center(), Align2::LEFT_CENTER, format!("Sonatas · {}", sonatas.len()), FontId::proportional(FS_LABEL), MUTED);
        let current = st.sonata.and_then(|id| sonatas.iter().find(|s| s.id == id));
        if current.is_none() && !st.sonatas_open {
            ui.painter().text(hr.left_center() + vec2(110.0, 0.0), Align2::LEFT_CENTER, "Todas · clique para filtrar por Sonata", FontId::proportional(FS_CONTROL), MUTED);
        }
        if let Some(s) = current {
            let x = hr.left() + 110.0;
            if let Some(i) = &s.icon {
                super::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(x + 12.0, hr.center().y), Vec2::splat(26.0)), Color32::WHITE);
            }
            ui.painter().text(pos2(x + 32.0, hr.center().y), Align2::LEFT_CENTER, loc(&s.name), FontId::new(FS_BODY, theme::strong()), STAR);
        }
        chevron(ui.painter(), pos2(hr.right() - 8.0, hr.center().y), open, MUTED);
        if hresp.clicked() {
            st.sonatas_open = !st.sonatas_open;
        }
        if open > 0.01 {
            ui.add_space(S2);
            let tile = 168.0;
            let cols = ((ui.available_width() + S2) / (tile + S2)).floor().max(1.0);
            let tile = (ui.available_width() - S2 * (cols - 1.0)) / cols - 0.5;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(S2, S2);
                for s in sonatas {
                    let n = echoes.iter().filter(|e| e.sonatas.contains(&s.id)).count();
                    let (r, resp) = ui.allocate_exact_size(vec2(tile, 40.0), Sense::click());
                    let sel = st.sonata == Some(s.id);
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                    let p = ui.painter();
                    if sel {
                        theme::gradient_rounded(p, r, R_CONTROL, with_alpha(SKY, 0.22), with_alpha(VIOLET, 0.10), true);
                        p.rect_stroke(r, R_CONTROL, Stroke::new(1.0, SKY), egui::StrokeKind::Inside);
                    } else {
                        p.rect_filled(r, R_CONTROL, mix(CONTROL, ACTIVE, hov));
                    }
                    if let Some(i) = &s.icon {
                        super::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(28.0)), Color32::WHITE);
                    }
                    ui.painter().text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, n.to_string(), FontId::monospace(FS_LABEL - 1.0), FAINT);
                    let tp = ui.painter_at(Rect::from_min_max(r.min, pos2(r.right() - 28.0, r.bottom())));
                    tp.text(pos2(r.left() + 40.0, r.center().y),Align2::LEFT_CENTER, loc(&s.name), FontId::proportional(FS_LABEL + 0.5), if sel { STAR } else { mix(TEXT, STAR, hov) });
                    let hint = if sel { "clique para tirar o filtro" } else { "clique para filtrar" };
                    let resp = super::rich_tip(resp, Some("Sonata"), loc(&s.name), "", Some(&format!("{} · {hint}", plural(n, "Echo", "Echoes"))));
                    if resp.clicked() {
                        st.sonata = if sel { None } else { Some(s.id) };
                        st.sonatas_open = false;
                    }
                }
            });
        }
        if let Some(s) = current {
            ui.add_space(S3);
            ui.separator();
            ui.add_space(S3);
            sonata_effects(ui, &s.effects, SKY);
            // Nas builds dos guias (Kuro): quem usa esta sonata na formação principal do guia
            // mais curtido, com quantas peças. 5 peças primeiro.
            let mut users: Vec<(&tethys_sync::model::Resonator, u32)> = lib
                .resonators
                .iter()
                .filter_map(|r| {
                    let d = store.detail(r.id)?;
                    let n = d.build.as_ref()?.echoes.first()?.sets.iter().find(|x| x.0 == s.id)?.1;
                    Some((r, n))
                })
                .collect();
            users.sort_by_key(|(r, n)| (std::cmp::Reverse(*n), r.source_order));
            if !users.is_empty() {
                ui.add_space(S3);
                let l = ui.label(theme::label(format!("Nas builds dos guias · {}", users.len())));
                super::rich_tip(l, Some("Fonte: guias da Kuro"), "Nas builds dos guias", "Resonators que usam esta Sonata na formação principal do **guia mais curtido**. O número é de peças.", None);
                ui.add_space(S2);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for (r, n) in &users {
                        let (ar, resp) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                        let rt = lib.elements.iter().find(|x| x.id == r.element_id).map(|x| element_color(&x.key)).unwrap_or(MUTED);
                        super::avatar(ui, store, ar.shrink(2.0 - 2.0 * hov), r.icon.as_deref(), with_alpha(rt, 0.5 + 0.5 * hov));
                        let c = ar.right_bottom() - vec2(6.0, 6.0);
                        ui.painter().circle(c, 9.0, PANEL, Stroke::new(1.0, if *n >= 5 { SKY } else { LINE_STRONG }));
                        ui.painter().text(c, Align2::CENTER_CENTER, n.to_string(), FontId::monospace(FS_LABEL - 1.0), if *n >= 5 { SKY } else { MUTED });
                        if super::rich_tip(resp, Some("Build do guia"), loc(&r.name), &format!("{} desta Sonata no guia mais curtido.", plural(*n, "peça", "peças")), Some("Clique para abrir a build.")).clicked() {
                            *go = Some(r.id);
                        }
                    }
                });
            }
        }
    });
}

/// Página de um Echo: arte, habilidade, sonatas possíveis com efeitos.
pub fn echo_page(ui: &mut egui::Ui, cx: &mut Ctx, id: u32) {
    let Some(lib) = cx.store.library.clone() else { return };
    let Some(e) = lib.echo(id) else {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            empty_state(ui, "Echo não encontrado", "Este Echo não está na biblioteca sincronizada atual.");
            ui.add_space(S3);
            if pill(ui, "Voltar aos Echoes", Btn::Ghost, true).clicked() {
                cx.actions.push(Action::Go(View::Echoes));
            }
        });
        return;
    };
    let d = cx.store.echo_detail(id);
    let tint = e.element_id.and_then(|x| element(&lib, x)).map(|x| element_color(&x.key)).unwrap_or(VIOLET);
    let cc = class_color(e.class);
    tracked_scroll(ui, ("echo", id), 200.0, |ui| {
        // Hero: arte num quadro com a cor do elemento à esquerda, ficha ao lado.
        let el = e.element_id.and_then(|x| element(&lib, x));
        let cooldown = d.as_ref().and_then(|d| d.cooldown);
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S5 as i8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.with_layout(hero_layout(ui), |ui| {
                let (art, _) = ui.allocate_exact_size(Vec2::splat(hero_art(ui)), Sense::hover());
                let p = ui.painter();
                p.rect_filled(art, R_PANEL, PANEL);
                theme::gradient_rounded(p, art, R_PANEL, with_alpha(tint, 0.0), with_alpha(tint, 0.22), false);
                // O retrato quadrado do catálogo enche o quadro; a arte larga da fonte (732 × 392) já
                // vem cortada nas bordas e ficava pequena, com o corte à mostra no meio.
                if let Some(a) = e.icon.as_deref().or(d.as_ref().and_then(|d| d.art.as_deref())) {
                    // A arte chega voando do card clicado e, ao rolar, pousa no "Aberto agora".
                    let uri = cx.store.asset_uri(a);
                    let radius = R_PANEL as f32;
                    let alpha = crate::motion::land(ui.ctx(), &uri, art, radius) * crate::motion::dock_icon(ui.ctx(), &uri, art, radius);
                    crate::assets::paint(ui.painter(), &uri, art, crate::assets::Fit::Cover, Vec2::splat(0.5), radius, with_alpha(Color32::WHITE, alpha));
                }
                // Só o contorno arredondado: sem filete na base (não acompanhava a curva da borda).
                ui.painter().rect_stroke(art, R_PANEL, Stroke::new(1.0, with_alpha(tint, 0.55)), egui::StrokeKind::Inside);
                ui.add_space(S5);
                ui.vertical(|ui| {
                    ui.add_space(S3);
                    ui.horizontal(|ui| {
                        if let Some(i) = el.and_then(|x| x.icon.as_deref()) {
                            small_icon(ui, cx.store, Some(i), 16.0);
                        }
                        ui.label(RichText::new(el.map_or("—", |x| loc(&x.name))).size(FS_CONTROL).color(tint));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // ← → andam pela lista como ela estava (filtros e ordem).
                            let around = list_around(ui.ctx(), "echoes", id, lib.echoes.iter().map(|e| e.id));
                            if let Some(to) = page_steps(ui, around, |i| lib.echo(i).map_or(String::new(), |e| loc(&e.name).to_owned())) {
                                cx.actions.push(Action::Turn(View::Echo(to)));
                            }
                        });
                    });
                    ui.add_space(S1);
                    ui.label(RichText::new(loc(&e.name)).font(FontId::new(34.0, theme::display())).color(STAR));
                    if let Some(en) = e.name.get("en").filter(|en| en.as_str() != loc(&e.name)) {
                        ui.label(RichText::new(en).color(MUTED).size(FS_BODY));
                    }
                    ui.add_space(S3);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(S2, S2);
                        class_tip(fact(ui, &class_name(e.class), Some(cc)), e.class);
                        if let Some(c) = e.cost {
                            fact(ui, &format!("Custo {c}"), None);
                        }
                        if let Some(cd) = cooldown {
                            fact(ui, &format!("Recarga {cd} s"), None);
                        }
                    });
                    if let Some(m) = lib.monster_of(e) {
                        ui.add_space(S3);
                        let b = pill_small(ui, &with_icon(theme::icon::SKULL, "Ver o inimigo que o deixa"), Btn::Ghost, true);
                        if action_tip(b, "Abre a ficha dele em Inimigos", None).clicked() {
                            cx.actions.push(Action::OpenMonster(m.id));
                        }
                    }
                });
            });
        });
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: 0, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let store = cx.store;
            let skill = |ui: &mut egui::Ui, extra: f32| {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(i) = d.as_ref().and_then(|d| d.skill_icon.as_deref()) {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 20.0, CONTROL);
                            super::paint_icon(ui, &store.asset_uri(i), r.shrink(4.0), Color32::WHITE);
                        }
                        ui.label(theme::title("Habilidade", FS_PANEL_TITLE));
                    });
                    ui.add_space(S2);
                    match d.as_ref().and_then(|d| d.skill.clone()) {
                        Some(t) => rich_text(ui, without_cooldown(&t, cooldown), 15.0, TEXT, egui::FontFamily::Proportional),
                        None => {
                            ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
                        }
                    }
                    ui.add_space(extra);
                });
            };
            // Eco principal nas builds dos guias (Kuro): quem põe este eco no encaixe principal da
            // build do guia mais curtido (formação principal ou alternativa).
            let users: Vec<(&tethys_sync::model::Resonator, bool, u32)> = lib
                .resonators
                .iter()
                .filter_map(|r| {
                    let d = cx.store.detail(r.id)?;
                    let b = d.build.as_ref()?;
                    let k = b.echoes.iter().position(|x| x.main_echo == Some(e.id))?;
                    Some((r, k == 0, b.likes))
                })
                .collect();
            // O que este Echo pode dar na build: o principal sorteável do custo dele, no nível máximo.
            let rolls = lib.echo_system.as_ref().and_then(|es| Some((es, es.cost(e.cost?)?)));
            if users.is_empty() && rolls.is_none() {
                skill(ui, 0.0);
            } else {
                // Habilidade à esquerda; o que ele dá e quem usa à direita, com a mesma altura.
                let mut go = None;
                two_cols(ui, "echo", 0.56, skill, |ui, extra| {
                if let Some((es, cs)) = rolls {
                    theme::panel_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let l = ui.label(theme::label(format!("Atributo principal no custo {} · nível {}", cs.cost, es.max_level)));
                        rich_tip(l, Some("Fonte: tabelas do jogo"), "Atributo principal", "Cada Echo dourado sai com **um** destes. O fixo vem sempre junto.", None);
                        ui.add_space(S3);
                        main_stats(ui, &lib, es, cs);
                        if users.is_empty() {
                            ui.add_space(extra);
                        }
                    });
                }
                if users.is_empty() {
                    return;
                }
                if rolls.is_some() {
                    ui.add_space(S3);
                }
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let l = ui.label(theme::label(format!("Eco principal nas builds dos guias · {}", users.len())));
                    rich_tip(l, Some("Fonte: guias da Kuro"), "Eco principal nas builds dos guias", "Resonators que levam este Echo no encaixe principal da build do **guia mais curtido**.", None);
                    ui.add_space(S3);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for (r, main, likes) in &users {
                            let (ar, resp) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                            let rt = lib.elements.iter().find(|x| x.id == r.element_id).map(|x| element_color(&x.key)).unwrap_or(MUTED);
                            super::avatar(ui, store, ar.shrink(2.0 - 2.0 * hov), r.icon.as_deref(), with_alpha(rt, 0.5 + 0.5 * hov));
                            let which = if *main { "formação principal" } else { "formação alternativa" };
                            let body = format!("No guia mais curtido ({}), {which}.", plural(*likes, "curtida", "curtidas"));
                            if rich_tip(resp, Some("Build do guia"), loc(&r.name), &body, Some("Clique para abrir a build.")).clicked() {
                                go = Some(r.id);
                            }
                        }
                    });
                    ui.add_space(extra);
                });
                });
                if let Some(id) = go {
                    cx.actions.push(Action::OpenBuild(id));
                }
            }
            ui.add_space(S4);
            ui.label(theme::label(format!("Sonatas possíveis · {}", e.sonatas.len())));
            ui.add_space(S2);
            for sid in &e.sonatas {
                let Some(s) = lib.sonata(*sid) else { continue };
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        small_icon(ui, cx.store, s.icon.as_deref(), 32.0);
                        ui.label(theme::title(loc(&s.name), FS_PANEL_TITLE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let n = lib.echoes.iter().filter(|x| x.sonatas.contains(sid)).count();
                            let l = link(ui, &format!("{} e quem usa {}", plural(n, "Echo", "Echoes"), theme::icon::ARROW_RIGHT));
                            if action_tip(l, "Abrir os Echoes desta Sonata e as builds dos guias que a usam", None).clicked() {
                                cx.actions.push(Action::OpenSonata(*sid));
                            }
                        });
                    });
                    ui.add_space(S3);
                    sonata_effects(ui, &s.effects, tint);
                });
                ui.add_space(S2);
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Inimigos
// ---------------------------------------------------------------------------

pub fn monsters(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut MonstersState) {
    let Some(lib) = cx.store.library.clone().filter(|l| !l.monsters.is_empty()) else {
        empty_page(ui, cx, "Inimigos", "Nenhum inimigo na pasta do app", "Sincronize para baixar os inimigos.");
        return;
    };
    let q = fold(st.query.trim());
    let mut items: Vec<&Monster> = lib
        .monsters
        .iter()
        .filter(|m| q.is_empty() || m.name.values().any(|n| fold(n).contains(&q)))
        .filter(|m| st.elements.is_empty() || st.elements.contains(loc(&m.element_name)))
        .filter(|m| st.classes.is_empty() || st.classes.contains(&m.class))
        .collect();
    match st.sort {
        Sort::Source => {}
        Sort::Class => items.sort_by_key(|m| (std::cmp::Reverse(m.class), fold(loc(&m.name)))),
        Sort::Name => items.sort_by_key(|m| fold(loc(&m.name))),
    }
    let mut elements: Vec<(String, Option<String>)> = vec![];
    for m in &lib.monsters {
        let n = loc(&m.element_name).to_string();
        if !elements.iter().any(|(x, _)| *x == n) {
            elements.push((n, monster_element_icon(&lib, m).map(str::to_owned)));
        }
    }
    let whole = ui.max_rect();
    let mut hdr = ListHeader::begin(ui.ctx(), "monsters");
    let active = st.elements.len() + st.classes.len();
    egui::Panel::top("monsters-toolbar").frame(hdr.frame()).show(ui, |ui| {
        hdr.title_row(ui, "Inimigos", count_label(items.len(), lib.monsters.len()), active, |ui| {
            let filtered = active > 0 || !st.query.is_empty();
            let MonstersState { grid, sort, query, .. } = st;
            if list_tools(ui, grid, |ui| sort_menu(ui, "monsters-sort", sort, &SORTS), query, "Buscar inimigo", filtered) {
                st.clear();
            }
        });
        hdr.filters(ui, |ui| {
            filter_row(ui, "Elemento", |ui| {
                for (name, icon) in &elements {
                    let n = lib.monsters.iter().filter(|m| loc(&m.element_name) == name).count();
                    if chip(ui, cx.store, st.elements.contains(name), icon.as_deref(), None, name, Some(n)).clicked() {
                        toggle(&mut st.elements, name.clone());
                    }
                }
            });
            filter_row(ui, "Classe", |ui| {
                let classes: BTreeSet<u8> = lib.monsters.iter().map(|m| m.class).collect();
                for c in classes {
                    let n = lib.monsters.iter().filter(|m| m.class == c).count();
                    let rank = c.saturating_sub(1);
                    if class_tip(chip(ui, cx.store, st.classes.contains(&c), None, Some(class_color(rank)), &class_name(rank), Some(n)), rank).clicked() {
                        toggle(&mut st.classes, c);
                    }
                }
            });
        });
    });

    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
    let out = hdr.scroll_area(ui.ctx(), "monsters-grid").show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: 6, bottom: 48 }).show(ui, |ui| {
            if items.is_empty() {
                if empty_filtered(ui, "Nenhum inimigo com esses filtros", "Tente remover um filtro ou buscar por outro nome.") {
                    st.clear();
                }
                return;
            }
            let w = fill_width(ui.available_width(), 112.0 * grid_scale(st.grid), S3);
            // A fonte lista variantes com o mesmo nome e imagem (ex.: "Exilado" ×9): um card com contador.
            let mut groups: Vec<(&Monster, usize)> = vec![];
            for m in &items {
                match groups.iter_mut().find(|(g, _)| g.name == m.name && g.icon == m.icon) {
                    Some((_, n)) => *n += 1,
                    None => groups.push((m, 1)),
                }
            }
            ui.spacing_mut().item_spacing = Vec2::splat(S3);
            let mut grid = crate::motion::Grid::begin(ui, "monsters", crate::motion::key_of(groups.iter().map(|(m, _)| m.id as u64)));
            let mut keys = ListKeys::begin(ui, "monsters");
            let chosen = st.selected.and_then(|id| lib.monster(id));
            ui.horizontal_wrapped(|ui| {
                for (m, count) in &groups {
                    let count = *count;
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, w + super::CARD_TEXT_H), Sense::click());
                    keys.item(ui, m.id, &resp);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let (rect, a) = grid.item(m.id as u64, rect);
                    let (hov, grow, rect) = crate::motion::card(ui, &resp, rect);
                    let w = rect.width();
                    let old_opacity = ui.opacity();
                    ui.set_opacity(old_opacity * a);
                    // Quem chega de outra tela pode trazer outra variante do mesmo card.
                    let sel = chosen.is_some_and(|c| c.name == m.name && c.icon == m.icon);
                    let rank = m.class.saturating_sub(1);
                    let cc = class_color(rank);
                    let p = ui.painter();
                    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
                    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, if sel { MUTED } else { mix(LINE, LINE_STRONG, hov) }), egui::StrokeKind::Inside);
                    let img = Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(w - 10.0));
                    let ip = ui.painter_at(img);
                    ip.rect_filled(img, R_CONTROL, SHELL);
                    ip.rect_filled(img, R_CONTROL, mix(CONTROL, ACTIVE, hov));
                    match &m.icon {
                        Some(i) => {
                            super::paint_icon(ui, &cx.store.asset_uri(i), img.shrink(2.0).expand(img.width() * 0.015 * grow), Color32::WHITE);
                        }
                        None => {
                            ip.text(img.center(), Align2::CENTER_CENTER, "sem imagem", FontId::proportional(FS_LABEL), FAINT);
                        }
                    }
                    if let Some(i) = monster_element_icon(&lib, m) {
                        let er = Rect::from_min_size(img.min + vec2(5.0, 5.0), Vec2::splat(22.0));
                        ip.circle_filled(er.center(), 12.0, with_alpha(BASE, 0.7));
                        super::paint_icon(ui, &cx.store.asset_uri(i), er.shrink(2.0), Color32::WHITE);
                    }
                    let tp = ui.painter_at(rect.shrink(4.0));
                    let my = super::card_caption(&tp, img, loc(&m.name), mix(TEXT, STAR, hov));
                    tp.circle_filled(pos2(rect.left() + 11.0, my), 3.0, cc);
                    tp.text(pos2(rect.left() + 18.0, my), Align2::LEFT_CENTER, class_name(rank), FontId::proportional(FS_LABEL), MUTED);
                    if count > 1 {
                        let g = tp.layout_no_wrap(format!("×{count}"), FontId::monospace(FS_LABEL), TEXT);
                        let br = Rect::from_min_size(pos2(img.right() - g.size().x - 12.0, img.top() + 4.0), g.size() + vec2(8.0, 4.0));
                        tp.rect(br, R_CONTROL, with_alpha(BASE, 0.85), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                        tp.galley(br.min + vec2(4.0, 2.0), g, TEXT);
                    }
                    ui.set_opacity(old_opacity);
                    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        st.selected = if sel { None } else { Some(m.id) };
                    }
                    let more = (count > 1).then(|| format!("{count} variantes na fonte."));
                    super::rich_tip(resp, Some(&class_name(rank)), loc(&m.name), "", more.as_deref());
                }
            });
            grid.end(ui.ctx());
            keys.end(ui.ctx());
        });
    });
    hdr.end(ui, Some(&out));
    // No celular a ficha toma a tela toda: com os filtros em cima, sobraria meia dela.
    let area = if whole.width() < 560.0 { whole } else { ui.max_rect() };
    monster_sheet(ui, cx, &lib, st, area);
    });
}

/// O elemento do app com o mesmo nome do que a fonte dá ao inimigo. "Físico" não é elemento de ninguém.
fn monster_element<'a>(lib: &'a tethys_sync::model::Library, m: &Monster) -> Option<&'a tethys_sync::model::Element> {
    lib.elements.iter().find(|e| loc(&e.name) == loc(&m.element_name))
}

/// O ícone do elemento do inimigo: o colorido, igual ao dos Echoes; no Físico, o da fonte.
fn monster_element_icon<'a>(lib: &'a tethys_sync::model::Library, m: &'a Monster) -> Option<&'a str> {
    monster_element(lib, m).and_then(|e| e.icon.as_deref()).or(m.element_icon.as_deref())
}

/// A ficha do inimigo escolhido, por cima da direita da tela: a grade não muda de lugar debaixo do clique.
fn monster_sheet(ui: &mut egui::Ui, cx: &mut Ctx, lib: &tethys_sync::model::Library, st: &mut MonstersState, area: Rect) {
    let id = egui::Id::unique("monster_sheet");
    let ctx = ui.ctx().clone();
    let reduced = theme::reduced(&ctx);
    let open = st.selected.is_some_and(|m| lib.monster(m).is_some());
    let k = ctx.animate_bool_with_time(id.with("open"), open, if reduced { crate::motion::FADE } else { crate::motion::SETTLE });
    // Ao fechar, quem sai de cena é o último inimigo mostrado.
    let now = ctx.input(|i| i.time);
    let (who, since) = ctx.data_mut(|d| {
        let last = d.get_temp_mut_or_default::<(Option<u32>, f64)>(id);
        if open && last.0 != st.selected {
            *last = (st.selected, if k > 0.5 { now } else { 0.0 });
        }
        *last
    });
    let Some(m) = who.and_then(|w| lib.monster(w)).filter(|_| k > 0.0) else { return };
    let w = if area.width() < 560.0 { area.width() } else { 360.0 };
    let e = crate::motion::ease_out(k);
    let slide = if reduced { 0.0 } else { (w + 24.0) * (1.0 - e) };
    let rank = m.class.saturating_sub(1);
    let rect = Rect::from_min_max(pos2(area.right() - w, area.top()), area.max).translate(vec2(slide, 0.0));
    let mut close = false;
    egui::Area::new(id.with("area")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).interactable(open).show(&ctx, |ui| {
        ui.set_clip_rect(area);
        if reduced {
            ui.set_opacity(k);
        }
        ui.painter().rect_filled(rect, 0.0, PANEL);
        ui.painter().vline(rect.left(), rect.y_range(), Stroke::new(1.0, LINE_STRONG));
        let _ = ui.allocate_rect(rect, Sense::click());
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(S5)).layout(Layout::top_down(Align::Min)));
        let ui = &mut body;
        ui.set_clip_rect(area.intersect(rect));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Inimigo").color(MUTED).size(FS_LABEL));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let esc = open && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape));
                if icon_btn(ui, theme::icon::X, "Fechar", Some("Esc"), true).clicked() || esc {
                    close = true;
                }
            });
        });
        ui.add_space(S2);
        // Trocar de inimigo com a ficha aberta: só o conteúdo acende de novo.
        let born = crate::motion::ease_out(crate::motion::progress(ui.ctx(), since, 0.18));
        crate::motion::with_opacity(ui, 0.25 + 0.75 * born, |ui| {
            egui::ScrollArea::vertical().id_salt(("monster_sheet_scroll", m.id)).auto_shrink([false, false]).show(ui, |ui| monster_facts(ui, cx, lib, m, rank));
        });
    });
    if close {
        st.selected = None;
    }
}

/// O que se sabe do inimigo.
fn monster_facts(ui: &mut egui::Ui, cx: &mut Ctx, lib: &tethys_sync::model::Library, m: &Monster, rank: u8) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    ui.painter().rect(r, R_PANEL, CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    match &m.icon {
        // Encostada embaixo: o busto termina na borda do quadro, e não no ar.
        Some(i) => super::paint_icon(ui, &cx.store.asset_uri(i), Rect::from_min_size(pos2(r.center().x - 104.0, r.bottom() - 209.0), Vec2::splat(208.0)), Color32::WHITE),
        None => {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "sem imagem", FontId::proportional(FS_LABEL), FAINT);
        }
    }
    ui.add_space(S3);
    ui.label(theme::title(loc(&m.name), FS_READOUT));
    if let Some(en) = m.name.get("en").filter(|en| en.as_str() != loc(&m.name)) {
        ui.label(RichText::new(en).color(MUTED));
    }
    ui.add_space(S2);
    // As variantes de mesmo nome podem ter elementos diferentes: aparecem todos.
    let mut kinds: Vec<&Monster> = vec![];
    for x in lib.variants(m) {
        if !kinds.iter().any(|k| k.element_name == x.element_name) {
            kinds.push(x);
        }
    }
    ui.horizontal_wrapped(|ui| {
        for x in kinds {
            small_icon(ui, cx.store, monster_element_icon(lib, x), 16.0);
            ui.label(RichText::new(loc(&x.element_name)).color(monster_element(lib, x).map_or(TEXT, |e| element_color(&e.key))));
        }
        ui.label(RichText::new("·").color(FAINT));
        class_tip(ui.label(RichText::new(class_name(rank)).color(TEXT)), rank);
    });
    ui.add_space(S4);
    if let Some(e) = lib.echo_of(m) {
        if drop_row(ui, cx.store, lib, e).clicked() {
            cx.actions.push(Action::Go(View::Echo(e.id)));
        }
        ui.add_space(S2);
    }
    let face = pill(ui, &with_icon(theme::icon::SWORDS, "Enfrentar na Oficina"), Btn::Ghost, true);
    if action_tip(face, "Põe este inimigo de alvo e avisa se ele resiste ao dano do seu time", None).clicked() {
        cx.actions.push(Action::Face(m.id));
    }
    ui.add_space(S3);
    ui.separator();
    ui.add_space(S2);
    match &m.description {
        Some(t) => rich_text(ui, t, FS_BODY, TEXT, theme::serif()),
        None => {
            ui.label(RichText::new("Descrição: dado indisponível nesta versão.").color(MUTED));
        }
    }
}

/// O eco que o inimigo deixa: o custo, as Sonatas e a porta para a ficha.
fn drop_row(ui: &mut egui::Ui, store: &Store, lib: &tethys_sync::model::Library, e: &Echo) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let sonatas: Vec<_> = e.sonatas.iter().filter_map(|s| lib.sonata(*s)).collect();
    let names = sonatas.iter().map(|s| loc(&s.name)).collect::<Vec<_>>().join(", ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Echo que ele deixa: {names}")));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect(r, R_CONTROL, mix(CONTROL, ACTIVE, hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    let arrow = p.text(pos2(r.right() - S3 + 2.0 * hov, r.center().y), Align2::RIGHT_CENTER, theme::icon::ARROW_RIGHT, FontId::new(16.0, theme::icons()), mix(MUTED, STAR, hov));
    let mut x = arrow.left() - S2;
    for s in sonatas.iter().rev().take(4) {
        let ir = Rect::from_min_size(pos2(x - 24.0, r.center().y - 12.0), Vec2::splat(24.0));
        if let Some(i) = s.icon.as_deref() {
            super::paint_icon(ui, &store.asset_uri(i), ir, Color32::WHITE);
            x = ir.left() - 2.0;
        }
    }
    let w = x - r.left() - 2.0 * S3;
    let title = e.cost.map_or("Deixa um Echo".to_owned(), |c| format!("Deixa um Echo de custo {c}"));
    text_elided(ui.painter(), pos2(r.left() + S3, r.top() + 10.0), &title, FontId::proportional(FS_CONTROL), mix(TEXT, STAR, hov), w);
    text_elided(ui.painter(), pos2(r.left() + S3, r.top() + 30.0), &names, FontId::proportional(FS_LABEL), MUTED, w);
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    let lines = sonatas.iter().map(|s| format!("• {}", loc(&s.name))).collect::<Vec<_>>().join("\n");
    rich_tip(resp, Some("Sonatas possíveis"), loc(&e.name), &lines, Some("Clique para abrir o Echo."))
}

/// Atributos principais que o custo pode sortear, em linhas cheias, com o fixo no fim.
fn main_stats(ui: &mut egui::Ui, lib: &tethys_sync::model::Library, es: &tethys_sync::model::EchoSystem, cs: &tethys_sync::model::CostStats) {
    use super::calc::draft::{fmt, stat_label};
    let w = ui.available_width();
    let cols = if w >= 360.0 { 2 } else { 1 };
    let cw = ((w - S4 * (cols - 1) as f32) / cols as f32).floor();
    let line = |ui: &mut egui::Ui, s: &tethys_sync::model::EchoStat, w: f32, name: String| {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        let p = ui.painter();
        let c = s.element_id.and_then(|id| lib.element(id)).map_or(MUTED, |x| element_color(&x.key));
        let v = p.text(r.right_center(), Align2::RIGHT_CENTER, fmt(es.value(s, es.max_level), s.pct), FontId::monospace(FS_CONTROL), STAR);
        let nr = text_elided(p, pos2(r.left(), r.center().y - 8.0), &name, FontId::proportional(FS_CONTROL), c, v.left() - r.left() - S2);
        // O nome cortado aparece inteiro na dica.
        if nr.right() + S2 >= v.left() - 1.0 {
            resp.on_hover_text(name);
        }
    };
    egui::Grid::new("echo_main_stats").num_columns(cols).spacing(vec2(S4, 2.0)).show(ui, |ui| {
        for (i, s) in cs.stats.iter().enumerate() {
            line(ui, s, cw, stat_label(lib, &s.key));
            if (i + 1) % cols == 0 {
                ui.end_row();
            }
        }
    });
    ui.add_space(S2);
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, LINE));
    ui.add_space(S2);
    line(ui, &cs.fixed, w, format!("Sempre junto: {}", stat_label(lib, &cs.fixed.key)));
}

/// Texto da habilidade sem a última linha "Recarga: 20s" quando a ficha já mostra a recarga.
fn without_cooldown(text: &str, cooldown: Option<f64>) -> &str {
    let Some(cd) = cooldown else { return text };
    let Some((head, last)) = text.trim_end().rsplit_once('\n') else { return text };
    let l = last.replace("**", "").to_lowercase();
    let same = l.trim().strip_prefix("recarga").is_some_and(|r| {
        let n: String = r.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        n.trim_end_matches('.').parse::<f64>().is_ok_and(|v| (v - cd).abs() < 1e-6)
    });
    if same { head.trim_end() } else { text }
}

/// Plaquinha de dado na ficha do hero (classe, recarga…).
fn fact(ui: &mut egui::Ui, text: &str, dot: Option<Color32>) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(FS_LABEL), TEXT);
    let pad = if dot.is_some() { 22.0 } else { 12.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + pad + 12.0, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect(r, R_CONTROL, CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    if let Some(c) = dot {
        p.circle_filled(pos2(r.left() + 12.0, r.center().y), 3.5, c);
    }
    p.galley(pos2(r.left() + pad, r.center().y - g.size().y / 2.0), g, TEXT);
    resp
}

#[cfg(test)]
mod tests {
    use super::without_cooldown;

    #[test]
    fn recarga_repetida_sai_do_texto() {
        assert_eq!(without_cooldown("Causa dano.\n\nRecarga: 20s", Some(20.0)), "Causa dano.");
        assert_eq!(without_cooldown("Causa dano.\nRecarga da habilidade: 20 s.", Some(20.0)), "Causa dano.");
        // Outra recarga, ou sem a plaquinha no topo: o texto fica como veio.
        assert_eq!(without_cooldown("Causa dano.\nRecarga: 8s", Some(20.0)), "Causa dano.\nRecarga: 8s");
        assert_eq!(without_cooldown("Causa dano.\nRecarga: 20s", None), "Causa dano.\nRecarga: 20s");
    }
}
