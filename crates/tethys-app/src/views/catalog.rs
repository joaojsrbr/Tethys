//! Catálogo de Resonators: busca, filtros com contagem e grade de cards com a arte de corpo.

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Release,
    Name,
    Rarity,
    Element,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CatalogState {
    pub query: String,
    pub elements: BTreeSet<u32>,
    pub weapons: BTreeSet<u32>,
    pub rarities: BTreeSet<u8>,
    pub only_favorites: bool,
    pub sort: Sort,
    pub descending: bool,
    pub selected: Option<u32>,
    /// Densidade da grade (0 compacta, 1 padrão, 2 ampla).
    pub grid: u8,
}

impl Default for CatalogState {
    fn default() -> Self {
        Self {
            query: String::new(),
            elements: BTreeSet::new(),
            weapons: BTreeSet::new(),
            rarities: BTreeSet::new(),
            only_favorites: false,
            sort: Sort::Release,
            descending: true,
            selected: None,
            grid: 1,
        }
    }
}

impl CatalogState {
    fn has_filters(&self) -> bool {
        !self.query.is_empty() || !self.elements.is_empty() || !self.weapons.is_empty() || !self.rarities.is_empty() || self.only_favorites
    }
    fn clear(&mut self) {
        self.query.clear();
        self.elements.clear();
        self.weapons.clear();
        self.rarities.clear();
        self.only_favorites = false;
    }
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, v: T) {
    if !set.remove(&v) {
        set.insert(v);
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CatalogState) {
    let Some(lib) = cx.store.library.clone() else {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            ui.label(theme::title("Resonators", FS_PAGE));
            ui.add_space(S3);
            theme::panel_frame().show(ui, |ui| {
                if cx.sync.running {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().color(SKY));
                        ui.label("Primeira sincronização em andamento: buscando dados e assets para a pasta do app…");
                    });
                } else {
                    empty_state(ui, "A biblioteca está vazia", "Sincronize para baixar os dados e os assets das fontes para a pasta do app.");
                    if ui.button("⟳ Sincronizar agora").clicked() {
                        cx.actions.push(Action::Sync { force_assets: false });
                    }
                }
            });
        });
        return;
    };

    // ----- filtragem -----
    let q = fold(st.query.trim());
    let matches_query = |r: &Resonator| q.is_empty() || r.name.values().any(|n| fold(n).contains(&q));
    let base: Vec<&Resonator> = lib.resonators.iter().filter(|r| matches_query(r) && (!st.only_favorites || cx.favorites.contains(&r.id))).collect();
    let pass = |r: &Resonator, skip: u8| {
        (skip == 0 || st.elements.is_empty() || st.elements.contains(&r.element_id))
            && (skip == 1 || st.weapons.is_empty() || st.weapons.contains(&r.weapon_type_id))
            && (skip == 2 || st.rarities.is_empty() || st.rarities.contains(&r.rarity))
    };
    // Contagem de cada faceta considera os outros filtros (facetas honestas).
    let el_counts: std::collections::BTreeMap<u32, usize> =
        lib.elements.iter().map(|e| (e.id, base.iter().filter(|r| pass(r, 0) && r.element_id == e.id).count())).collect();
    let wp_counts: std::collections::BTreeMap<u32, usize> =
        lib.weapon_types.iter().map(|w| (w.id, base.iter().filter(|r| pass(r, 1) && r.weapon_type_id == w.id).count())).collect();
    let ra_counts: [usize; 2] = [5u8, 4].map(|n| base.iter().filter(|r| pass(r, 2) && r.rarity == n).count());
    let count_el = |id: u32| el_counts.get(&id).copied().unwrap_or(0);
    let count_wp = |id: u32| wp_counts.get(&id).copied().unwrap_or(0);
    let count_ra = |n: u8| if n == 5 { ra_counts[0] } else { ra_counts[1] };
    let mut items: Vec<&Resonator> = base.iter().copied().filter(|r| pass(r, 255)).collect();
    items.sort_by(|a, b| {
        let o = match st.sort {
            Sort::Release => a.source_order.cmp(&b.source_order),
            Sort::Name => fold(loc(&a.name)).cmp(&fold(loc(&b.name))),
            Sort::Rarity => a.rarity.cmp(&b.rarity).then(b.source_order.cmp(&a.source_order)),
            Sort::Element => a.element_id.cmp(&b.element_id).then(fold(loc(&a.name)).cmp(&fold(loc(&b.name)))),
        };
        if st.descending { o.reverse() } else { o }
    });
    if st.selected.is_some_and(|id| !lib.resonators.iter().any(|r| r.id == id)) {
        st.selected = None;
    }

    // ----- barra de ferramentas -----
    let mut hdr = ListHeader::begin(ui.ctx(), "resonators");
    let active = st.elements.len() + st.weapons.len() + st.rarities.len() + st.only_favorites as usize;
    egui::Panel::top("catalog-toolbar")
        .frame(hdr.frame())
        .show(ui, |ui| {
            hdr.title_row(ui, "Resonators", count_label(items.len(), lib.resonators.len()), active, |ui| {
                    grid_toggle(ui, &mut st.grid);
                    ui.add_space(S2);
                    let arrow = if st.descending { "↓" } else { "↑" };
                    if super::action_tip(ui.button(arrow), "Inverter ordem", None).clicked() {
                        st.descending = !st.descending;
                    }
                    egui::ComboBox::from_id_salt("sort")
                        .selected_text(match st.sort {
                            Sort::Release => "Lançamento",
                            Sort::Name => "Nome",
                            Sort::Rarity => "Raridade",
                            Sort::Element => "Elemento",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut st.sort, Sort::Release, "Lançamento");
                            ui.selectable_value(&mut st.sort, Sort::Name, "Nome");
                            ui.selectable_value(&mut st.sort, Sort::Rarity, "Raridade");
                            ui.selectable_value(&mut st.sort, Sort::Element, "Elemento");
                        });
                    ui.add_space(S1);
                    let search = ui.add(
                        egui::TextEdit::singleline(&mut st.query)
                            .hint_text("⌕  Buscar por nome   /")
                            .desired_width(260.0)
                            .margin(egui::Margin::symmetric(S2 as i8, 6)),
                    );
                    if ui.input(|i| i.key_pressed(Key::Slash)) && !ui.ctx().egui_wants_keyboard_input() {
                        search.request_focus();
                    }
                    if search.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                        st.query.clear();
                        search.surrender_focus();
                    }
                    if st.has_filters() && ui.add(egui::Button::new(RichText::new("✕ Limpar filtros").color(SKY)).frame(false)).clicked() {
                        st.clear();
                    }
            });
            hdr.filters(ui, |ui| {
            filter_row(ui, "Elemento", |ui| {
                for e in &lib.elements {
                    let sel = st.elements.contains(&e.id);
                    if chip(ui, cx.store, sel, e.icon.as_deref(), None, loc(&e.name), Some(count_el(e.id))).clicked() {
                        toggle(&mut st.elements, e.id);
                    }
                }
            });
            filter_row(ui, "Arma", |ui| {
                for w in &lib.weapon_types {
                    let sel = st.weapons.contains(&w.id);
                    if chip(ui, cx.store, sel, w.icon.as_deref(), None, loc(&w.name), Some(count_wp(w.id))).clicked() {
                        toggle(&mut st.weapons, w.id);
                    }
                }
            });
            filter_row(ui, "Raridade", |ui| {
                for n in [5u8, 4] {
                    let sel = st.rarities.contains(&n);
                    if chip(ui, cx.store, sel, None, Some(rarity_color(n)), &format!("{n}★"), Some(count_ra(n))).clicked() {
                        toggle(&mut st.rarities, n);
                    }
                }
                ui.add_space(S3);
                if chip(ui, cx.store, st.only_favorites, None, None, "★ Favoritos", Some(cx.favorites.len())).clicked() {
                    st.only_favorites = !st.only_favorites;
                }
            });
            });
        });

    // ----- teclado: setas navegam, Enter abre -----
    let card_w = CARD_W * grid_scale(st.grid);
    let columns = {
        let avail = ui.available_width() - 2.0 * S5 - 14.0;
        ((avail + GAP) / (card_w + GAP)).floor().max(1.0) as isize
    };
    if !ui.ctx().egui_wants_keyboard_input() && !items.is_empty() {
        let pos = st.selected.and_then(|id| items.iter().position(|r| r.id == id));
        let step = ui.input_mut(|i| {
            let mut s = 0isize;
            if i.consume_key(Modifiers::NONE, Key::ArrowRight) { s = 1 }
            if i.consume_key(Modifiers::NONE, Key::ArrowLeft) { s = -1 }
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) { s = columns }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) { s = -columns }
            s
        });
        if step != 0 {
            let next = match pos {
                Some(p) => (p as isize + step).clamp(0, items.len() as isize - 1) as usize,
                None => 0,
            };
            st.selected = Some(items[next].id);
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(id) = st.selected {
                cx.actions.push(Action::Go(View::Resonator(id)));
            }
        }
    }

    // ----- resultados -----
    egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8, right: S5 as i8, top: 0, bottom: 0 })).show(ui, |ui| {
        if items.is_empty() {
            ui.add_space(S2);
            empty_state(ui, "Nenhum Resonator com esses filtros", "Tente remover um filtro ou buscar por outro nome.");
            if st.has_filters() && ui.button("Limpar filtros").clicked() {
                st.clear();
            }
            hdr.end::<()>(ui, None);
            return;
        }
        grid(ui, cx, &lib, &items, st, hdr, card_w);
    });
}

fn open_menu(resp: &Response, cx: &mut Ctx, id: u32) {
    resp.context_menu(|ui| {
        if ui.button("Abrir página").clicked() {
            cx.actions.push(Action::Go(View::Resonator(id)));
            ui.close();
        }
        let fav = if cx.favorites.contains(&id) { "Remover dos favoritos" } else { "Adicionar aos favoritos" };
        if ui.button(fav).clicked() {
            cx.actions.push(Action::ToggleFavorite(id));
            ui.close();
        }
    });
}

const CARD_W: f32 = 184.0;
const GAP: f32 = 16.0;

fn grid(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, items: &[&Resonator], st: &mut CatalogState, mut hdr: ListHeader, card_w: f32) {
    let w = fill_width(ui.available_width() - 14.0, card_w, GAP);
    let h = (w * 1.36).round();
    let out = hdr.scroll_area(ui.ctx(), "resonators-grid").show(ui, |ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let mut grid = crate::motion::Grid::begin(ui, "resonators", crate::motion::key_of(items.iter().map(|r| r.id as u64)));
        ui.horizontal_wrapped(|ui| {
            for r in items {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let (rect, a) = grid.item(r.id as u64, rect);
                // Vindo do Céu, o card acende quando a estrela dele pousa (e fica registrado para
                // a volta).
                let a = a * super::sky::handoff::card(ui.ctx(), r.id, rect, element_color(&super::element_key(lib, r)));
                let (hov, grow, rect) = crate::motion::card(ui, &resp, rect);
                let selected = st.selected == Some(r.id);
                crate::motion::with_opacity(ui, a, |ui| resonator_card(ui, cx.store, lib, r, rect, hov, grow, selected, cx.favorites.contains(&r.id)));
                crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    st.selected = Some(r.id);
                    // O retrato sai do topo do card e pousa no avatar da página.
                    crate::motion::launch(ui.ctx(), Rect::from_min_size(rect.min, Vec2::splat(rect.width())), R_PANEL as f32);
                    cx.actions.push(Action::Go(View::Resonator(r.id)));
                }
                // O nome já está no card; o hover só mostra o nome em inglês quando é diferente.
                let resp = match r.name.get("en").filter(|en| en.as_str() != loc(&r.name)) {
                    Some(en) => super::rich_tip(resp, Some("Nome em inglês"), en, "", None),
                    None => resp,
                };
                open_menu(&resp, cx, r.id);
            }
        });
        grid.end(ui.ctx());
        ui.add_space(S5);
    });
    hdr.end(ui, Some(&out));
}

/// Card de Resonator: a arte de corpo do jogo ocupa o card inteiro; nome e metadados ficam
/// sobre um véu escuro na base. Sem brilho: a cor vem da arte, do ícone do elemento e da raridade.
#[allow(clippy::too_many_arguments)]
fn resonator_card(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, rect: Rect, hov: f32, grow: f32, selected: bool, fav: bool) {
    let p = ui.painter();
    p.rect_filled(rect, R_PANEL, CONTROL);
    // Arte: corpo (detalhe) com foco no rosto; sem detalhe, o retrato quadrado.
    // Hover: a moldura fica parada e a arte cresce 3% dentro dela.
    let art = store.detail(r.id).and_then(|d| d.art.card.clone());
    let zoom = rect.expand2(Vec2::new(rect.width(), rect.height()) * 0.015 * grow);
    let drawn = match &art {
        Some(a) => paint_cover(ui, &store.asset_uri(a), zoom, rect, Vec2::new(0.5, 0.10), Color32::WHITE),
        None => false,
    };
    if !drawn {
        if let Some(i) = &r.icon {
            super::paint_icon(ui, &store.asset_uri(i), Rect::from_min_size(rect.min, Vec2::splat(rect.width())), Color32::WHITE);
        }
    }
    // Véu na base para o texto (único degradê: legibilidade).
    let cp = ui.painter_at(rect);
    let veil = Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - rect.height() * 0.42), rect.max);
    theme::gradient(&cp, veil, theme::with_alpha(SHELL, 0.0), theme::with_alpha(SHELL, 0.94), false);
    // Raridade: só as estrelas coloridas (sem filete na base, que cortava os cantos arredondados).
    let rc = rarity_color(r.rarity);

    // Texto
    let x = rect.left() + 12.0;
    let name_y = rect.bottom() - 52.0;
    text_elided(&cp, egui::pos2(x, name_y), loc(&r.name), egui::FontId::new(16.0, theme::strong()), STAR, rect.width() - 24.0);
    let my = rect.bottom() - 18.0;
    let mut mx = x;
    if let Some(e) = element(lib, r.element_id) {
        if let Some(i) = &e.icon {
            super::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(egui::pos2(mx + 7.0, my), Vec2::splat(14.0)), Color32::WHITE);
            mx += 18.0;
        }
        let g = cp.text(egui::pos2(mx, my), egui::Align2::LEFT_CENTER, loc(&e.name), egui::FontId::proportional(FS_LABEL), TEXT);
        mx = g.right() + 10.0;
    }
    if let Some(wt) = weapon(lib, r.weapon_type_id) {
        if let Some(i) = &wt.icon {
            super::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(egui::pos2(mx + 7.0, my), Vec2::splat(13.0)), MUTED);
            mx += 18.0;
        }
        cp.text(egui::pos2(mx, my), egui::Align2::LEFT_CENTER, loc(&wt.name), egui::FontId::proportional(FS_LABEL), MUTED);
    }
    // Raridade e favorito no topo, em plaquinhas neutras.
    let badge = |text: &str, color: Color32, right: bool| {
        let g = cp.layout_no_wrap(text.to_owned(), egui::FontId::proportional(FS_LABEL), color);
        let size = g.size() + Vec2::new(12.0, 6.0);
        let min = if right { egui::pos2(rect.right() - 8.0 - size.x, rect.top() + 8.0) } else { rect.min + Vec2::splat(8.0) };
        let br = Rect::from_min_size(min, size);
        cp.rect(br, R_CONTROL, theme::with_alpha(BASE, 0.78), Stroke::new(1.0, theme::with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
        cp.galley(br.min + Vec2::new(6.0, 3.0), g, color);
    };
    badge(&"★".repeat(r.rarity as usize), rc, false);
    if fav {
        badge("Favorito", SIGNAL, true);
    }

    // Cantos arredondados: cobre a sobra da arte fora do raio com a cor da página, depois a borda.
    let p = ui.painter();
    p.rect_stroke(rect, R_PANEL, Stroke::new(6.0, BASE), egui::StrokeKind::Outside);
    let border = if selected { STAR } else { theme::mix(LINE, theme::with_alpha(element_color(&element_key(lib, r)), 0.8), hov) };
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, border), egui::StrokeKind::Inside);
}
