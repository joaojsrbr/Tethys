//! Catálogo de Resonators: busca, filtros com contagem e grade de cards com a arte de corpo.

use super::crew::Place;
use super::*;
use crate::app::{Action, Ctx, View};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Release,
    Name,
    Rarity,
    Element,
    /// Em seções por região (as constelações do Céu), com o emblema de cada uma.
    Region,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CatalogState {
    pub query: String,
    pub elements: BTreeSet<u32>,
    pub weapons: BTreeSet<u32>,
    pub rarities: BTreeSet<u8>,
    pub only_favorites: bool,
    /// Só quem você tem (histórico de convocações, marcações e Rover).
    pub only_owned: bool,
    /// Só quem está no time principal.
    pub only_team: bool,
    /// Só quem os guias do principal do time levam com ele.
    pub only_match: bool,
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
            only_owned: false,
            only_team: false,
            only_match: false,
            sort: Sort::Release,
            descending: true,
            selected: None,
            grid: 1,
        }
    }
}

impl CatalogState {
    fn has_filters(&self) -> bool {
        !self.query.is_empty() || !self.elements.is_empty() || !self.weapons.is_empty() || !self.rarities.is_empty() || self.only_favorites || self.only_owned || self.only_team || self.only_match
    }
    fn clear(&mut self) {
        self.query.clear();
        self.elements.clear();
        self.weapons.clear();
        self.rarities.clear();
        self.only_favorites = false;
        self.only_owned = false;
        self.only_team = false;
        self.only_match = false;
    }
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, v: T) {
    if !set.remove(&v) {
        set.insert(v);
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CatalogState) {
    let Some(lib) = cx.store.library.clone() else {
        empty_page(ui, cx, "Resonators", "A biblioteca está vazia", "Sincronize para baixar os dados e as imagens das fontes para a pasta do app.");
        return;
    };

    // ----- filtragem -----
    let q = fold(st.query.trim());
    let matches_query = |r: &Resonator| q.is_empty() || r.name.values().any(|n| fold(n).contains(&q));
    // Quem você tem: só marca a grade quando há de onde saber (histórico ou marcação à mão).
    let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
    let knows = ro.has_history || !ro.manual.is_empty();
    if !knows {
        st.only_owned = false;
    }
    // O time principal e quem os guias do principal dele levam junto.
    let crew = super::crew::read(ui.ctx());
    let lead = crew.lead.and_then(|id| lib.resonator(id));
    let store = cx.store;
    let pair = |id: u32| lead.and_then(|m| super::teams::presence(store, m.id, id)).map(|(n, of)| super::teams::pct(n, of));
    let matches = lib.resonators.iter().filter(|r| pair(r.id).is_some()).count();
    st.only_team &= crew.count() > 0;
    st.only_match &= matches > 0;
    let base: Vec<&Resonator> = lib
        .resonators
        .iter()
        .filter(|r| matches_query(r) && (!st.only_favorites || cx.favorites.contains(&r.id)) && (!st.only_owned || ro.has(r.id)))
        .filter(|r| (!st.only_team || crew.has(r.id)) && (!st.only_match || pair(r.id).is_some()))
        .collect();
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
    // Por região: as seções seguem as constelações do Céu (maiores primeiro, soltas no fim); a
    // ordem dentro de cada uma é por lançamento e a seta inverte só ela.
    let cons = (st.sort == Sort::Region).then(|| super::sky::constellations(ui.ctx(), cx.store, &lib));
    let group_of = |id: u32| cons.as_ref().and_then(|c| c.iter().position(|g| g.members.contains(&id))).unwrap_or(usize::MAX);
    items.sort_by(|a, b| {
        let o = match st.sort {
            Sort::Release | Sort::Region => a.source_order.cmp(&b.source_order),
            Sort::Name => fold(loc(&a.name)).cmp(&fold(loc(&b.name))),
            Sort::Rarity => a.rarity.cmp(&b.rarity).then(b.source_order.cmp(&a.source_order)),
            Sort::Element => a.element_id.cmp(&b.element_id).then(fold(loc(&a.name)).cmp(&fold(loc(&b.name)))),
        };
        let o = if st.descending { o.reverse() } else { o };
        group_of(a.id).cmp(&group_of(b.id)).then(o)
    });
    if st.selected.is_some_and(|id| !lib.resonators.iter().any(|r| r.id == id)) {
        st.selected = None;
    }

    // ----- barra de ferramentas -----
    let mut hdr = ListHeader::begin(ui.ctx(), "resonators");
    let active = st.elements.len() + st.weapons.len() + st.rarities.len() + [st.only_favorites, st.only_owned, st.only_team, st.only_match].iter().filter(|x| **x).count();
    egui::Panel::top("catalog-toolbar")
        .frame(hdr.frame())
        .show(ui, |ui| {
            hdr.title_row(ui, "Resonators", count_label(items.len(), lib.resonators.len()), active, |ui| {
                let filtered = st.has_filters();
                let CatalogState { grid, sort, descending, query, .. } = st;
                let sorting = |ui: &mut egui::Ui| {
                    let arrow = if *descending { theme::icon::ARROW_DOWN } else { theme::icon::ARROW_UP };
                    if icon_btn(ui, arrow, "Inverter ordem", None, true).clicked() {
                        *descending = !*descending;
                    }
                    sort_menu(ui, "sort", sort, &[(Sort::Release, "Lançamento"), (Sort::Name, "Nome"), (Sort::Rarity, "Raridade"), (Sort::Element, "Elemento"), (Sort::Region, "Região")]);
                };
                if list_tools(ui, grid, sorting, query, "Buscar por nome", filtered) {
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
                if knows {
                    let n = lib.resonators.iter().filter(|r| ro.has(r.id)).count();
                    let resp = chip(ui, cx.store, st.only_owned, None, None, "O que eu tenho", Some(n));
                    let resp = super::rich_tip(resp, None, "O que eu tenho", "Do histórico de convocações, das suas marcações e do Rover. Quem veio de evento ou de antes do histórico só conta depois de marcado na Oficina, em Quem eu tenho.", None);
                    if resp.clicked() {
                        st.only_owned = !st.only_owned;
                    }
                    super::dim_chip(ui, cx.store);
                }
                if crew.count() > 0 && chip(ui, cx.store, st.only_team, None, None, "No time", Some(crew.count())).clicked() {
                    st.only_team = !st.only_team;
                }
                if let Some(m) = lead.filter(|_| matches > 0) {
                    let name = loc(&m.name);
                    let resp = chip(ui, cx.store, st.only_match, None, None, &format!("Combinam com {name}"), Some(matches));
                    let resp = super::rich_tip(resp, None, &format!("Combinam com {name}"), "Quem os guias da comunidade levam no time de quem carrega o seu time principal. O card diz em quantos guias.", None);
                    if resp.clicked() {
                        st.only_match = !st.only_match;
                    }
                }
            });
            });
        });

    // ----- resultados -----
    let card_w = CARD_W * grid_scale(st.grid);
    egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: 0, bottom: 0 })).show(ui, |ui| {
        if items.is_empty() {
            ui.add_space(S2);
            if empty_filtered(ui, "Nenhum Resonator com esses filtros", "Tente remover um filtro ou buscar por outro nome.") {
                st.clear();
            }
            hdr.end::<()>(ui, None);
            return;
        }
        let pairs = items.iter().filter(|_| st.only_match).filter_map(|r| Some((r.id, pair(r.id)?))).collect();
        let own = Own { roster: &ro, knows, crew: &crew, pairs };
        grid(ui, cx, &lib, &items, st, hdr, card_w, &own, cons.as_deref().map(|c| c.as_slice()));
    });
}

fn open_menu(resp: &Response, cx: &mut Ctx, id: u32, face: Rect) {
    resp.context_menu(|ui| {
        super::crew::context(ui, cx.store, cx.actions, id, face);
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

/// Quem você tem, para marcar a grade.
pub struct Own<'a> {
    pub roster: &'a crate::roster::Roster,
    /// Há de onde saber (histórico ou marcação): sem isso nada fica apagado.
    pub knows: bool,
    /// Quem está no time principal.
    crew: &'a super::crew::Glance,
    /// Em quantos por cento dos guias cada um combina, com o filtro ligado.
    pairs: std::collections::HashMap<u32, u32>,
}

impl Own<'_> {
    /// `Some(false)` = sabe que você não tem (o card apaga).
    fn has(&self, id: u32) -> Option<bool> {
        self.knows.then(|| self.roster.has(id))
    }
}

/// Altura do cabeçalho de seção (por região).
const SECTION_H: f32 = 64.0;

/// Cabeçalho de uma seção de grade (Resonators por região, Armas por tipo, Ecos por Sonata): a
/// marca da seção (emblema, ícone), o nome e as contagens. Sem filete nem caixa: o espaço separa
/// as seções. `mark` pinta a marca no quadrado dado e diz se pintou.
pub fn section_header(ui: &mut egui::Ui, mark: impl FnOnce(&egui::Ui, Rect) -> bool, name: &str, sub: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), SECTION_H), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut x = rect.left();
    let e = Rect::from_min_size(egui::pos2(x, rect.center().y - 22.0), Vec2::splat(44.0));
    if mark(ui, e) {
        x = e.right() + 14.0;
    }
    let p = ui.painter();
    p.text(egui::pos2(x, rect.center().y - 2.0), egui::Align2::LEFT_BOTTOM, name, egui::FontId::new(20.0, theme::strong()), STAR);
    p.text(egui::pos2(x, rect.center().y + 4.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(FS_LABEL), MUTED);
}

#[allow(clippy::too_many_arguments)]
fn grid(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, items: &[&Resonator], st: &mut CatalogState, mut hdr: ListHeader, card_w: f32, own: &Own, cons: Option<&[super::sky::Constellation]>) {
    // Seções: por região, cada constelação vira uma (já vem ordenada assim); senão, uma só.
    let group_of = |id: u32| cons.and_then(|c| c.iter().position(|g| g.members.contains(&id)));
    let sections: Vec<&[&Resonator]> = if cons.is_some() { items.chunk_by(|a, b| group_of(a.id) == group_of(b.id)).collect() } else { vec![items] };
    let out = hdr.scroll_area(ui.ctx(), "resonators-grid").show(ui, |ui| {
        // Medida dentro da rolagem: por fora a largura pode vir uma fração maior, e a linha perde o
        // último card.
        let w = fill_width(ui.available_width(), card_w, GAP);
        let h = (w * 1.36).round();
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let mut grid = crate::motion::Grid::begin(ui, "resonators", crate::motion::key_of(items.iter().map(|r| r.id as u64)));
        let mut keys = ListKeys::begin(ui, "resonators");
        let dimming = crate::roster::dimming(ui.ctx());
        for (k, section) in sections.iter().enumerate() {
            if let Some(c) = cons {
                if k > 0 {
                    ui.add_space(S3);
                }
                let g = group_of(section[0].id).and_then(|i| c.get(i));
                let name = g.map_or("Sem região em comum", |g| g.name.as_str());
                let mut sub = plural(section.len(), "Resonator", "Resonators");
                if own.knows {
                    let mine = section.iter().filter(|r| own.roster.has(r.id)).count();
                    sub += &format!(" · {}", plural(mine, "seu", "seus"));
                }
                let logo = g.and_then(|g| g.logo.as_deref());
                let store = &*cx.store;
                let emblem = |ui: &egui::Ui, e: Rect| match logo.and_then(|l| super::sky::emblem_texture(ui.ctx(), store, l)) {
                    Some(t) => {
                        ui.painter().image(t, e, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), theme::with_alpha(STAR, 0.72));
                        true
                    }
                    None => false,
                };
                section_header(ui, emblem, name, &sub);
            }
            ui.horizontal_wrapped(|ui| {
                for r in section.iter() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                    keys.item(ui, r.id, &resp);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let (rect, a) = grid.item(r.id as u64, rect);
                    // Vindo do Céu, o card acende quando a estrela dele pousa (e fica registrado para
                    // a volta).
                    let a = a * super::sky::handoff::card(ui.ctx(), r.id, rect, element_color(&super::element_key(lib, r)));
                    // O ponteiro no botão do time ainda está no card.
                    let mut over = resp.clone();
                    if resp.contains_pointer() || super::crew::open(ui.ctx(), r.id, Place::Card) {
                        over.flags.insert(egui::response::Flags::HOVERED);
                    }
                    let (hov, grow, rect) = crate::motion::card(ui, &over, rect);
                    let selected = st.selected == Some(r.id);
                    // Quem você não tem fica apagado e acende no hover (a grade continua inteira). O
                    // botão dos filtros desliga isso.
                    let has = own.has(r.id);
                    let a = if has == Some(false) { a * (1.0 - 0.62 * dimming * (1.0 - hov)) } else { a };
                    let seq = if has == Some(true) { own.roster.sequence(r.id) } else { None };
                    let mark = Mark { selected, fav: cx.favorites.contains(&r.id), seq, pair: own.pairs.get(&r.id).copied() };
                    crate::motion::with_opacity(ui, a, |ui| resonator_card(ui, cx.store, lib, r, rect, hov, grow, &mark));
                    // Quem está no time leva o número dele; nos outros, o botão aparece com o ponteiro (no
                    // toque, sempre, e só o ícone).
                    let face = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + rect.height() * 0.32), Vec2::splat(rect.width() * 0.4));
                    let (inside, touch) = (own.crew.has(r.id), theme::compact(ui.ctx()));
                    let show = if inside || touch { a } else { a * hov };
                    if show > 0.01 {
                        let place = if touch && !inside { Place::Icon } else { Place::Card };
                        let size = super::crew::size(ui.painter(), r.id, place);
                        let at = egui::pos2(rect.left() + 10.0, rect.bottom() - 60.0 - size.y);
                        super::crew::control(ui, cx.store, cx.actions, r.id, at, place, face, show);
                    }
                    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.is_pointer_button_down_on() {
                        // O clique ainda vai soltar: a cena já começa a carregar.
                        crate::scene::presence(ui.ctx(), r.id);
                    }
                    if resp.clicked() {
                        st.selected = Some(r.id);
                        cx.actions.push(Action::Go(View::Resonator(r.id)));
                    }
                    // O nome já está no card; o hover mostra o nome em inglês quando é diferente e de
                    // onde vem a sequência.
                    let seq_note = seq.map(|s| {
                        let n = own.roster.copies.get(&r.id).copied().unwrap_or(0);
                        format!("S{s} pelo histórico: {} nos tiros guardados. Cópias de fora do histórico não contam.", plural(n, "cópia", "cópias"))
                    });
                    let en = r.name.get("en").filter(|en| en.as_str() != loc(&r.name));
                    let resp = match (en, &seq_note) {
                        (Some(en), note) => super::rich_tip(resp, Some("Nome em inglês"), en, note.as_deref().unwrap_or(""), None),
                        (None, Some(note)) => super::rich_tip(resp, None, loc(&r.name), note, None),
                        (None, None) => resp,
                    };
                    open_menu(&resp, cx, r.id, face);
                }
            });
        }
        grid.end(ui.ctx());
        keys.end(ui.ctx());
        ui.add_space(S5);
    });
    hdr.end(ui, Some(&out));
}

/// Card de Resonator: a arte de corpo do jogo ocupa o card inteiro; nome e metadados ficam
/// sobre um véu escuro na base. Sem brilho: a cor vem da arte, do ícone do elemento e da raridade.
/// Marcas de um card: seleção, favorito e a sequência pelo histórico.
struct Mark {
    selected: bool,
    fav: bool,
    seq: Option<u32>,
    /// Em quantos por cento dos guias do principal do time esta pessoa aparece.
    pair: Option<u32>,
}

#[allow(clippy::too_many_arguments)]
fn resonator_card(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, rect: Rect, hov: f32, grow: f32, mark: &Mark) {
    let (selected, fav) = (mark.selected, mark.fav);
    let p = ui.painter();
    p.rect_filled(rect, R_PANEL, CONTROL);
    // Hover: o banner de convocação do Resonator (quando teve) acende atrás do corpo, deslizando
    // de leve no sentido contrário ao zoom. Só carrega no hover: a grade parada não paga por ele.
    let detail = store.detail(r.id);
    if hov > 0.02 {
        if let Some(b) = detail.as_ref().and_then(|d| d.art.banner.as_ref()) {
            let shift = Vec2::new(-rect.width() * 0.04 * (1.0 - hov), 0.0);
            paint_cover(ui, &store.asset_uri(b), rect.translate(shift).expand(rect.width() * 0.04), rect, Vec2::new(0.62, 0.3), theme::with_alpha(Color32::WHITE, 0.62 * hov));
        }
    }
    // Arte: corpo (detalhe) com foco no rosto; sem detalhe, o retrato quadrado.
    // Hover: a moldura fica parada e a arte cresce 3% dentro dela.
    let art = detail.and_then(|d| d.art.card.clone());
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
    // `left` = onde a plaquinha começa (da esquerda) ou `None` para encostar à direita; devolve a
    // borda direita.
    let badge = |text: &str, color: Color32, left: Option<f32>| {
        let g = cp.layout_no_wrap(text.to_owned(), egui::FontId::proportional(FS_LABEL), color);
        let size = g.size() + Vec2::new(12.0, 6.0);
        let min = match left {
            Some(x) => egui::pos2(x, rect.top() + 8.0),
            None => egui::pos2(rect.right() - 8.0 - size.x, rect.top() + 8.0),
        };
        let br = Rect::from_min_size(min, size);
        cp.rect(br, R_CONTROL, theme::with_alpha(BASE, 0.78), Stroke::new(1.0, theme::with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
        cp.galley(br.min + Vec2::new(6.0, 3.0), g, color);
        br.right()
    };
    let right = badge(&"★".repeat(r.rarity as usize), rc, Some(rect.left() + 8.0));
    // Sequência pelo histórico: S6 na cor da raridade (completo), as outras em texto.
    if let Some(s) = mark.seq {
        badge(&format!("S{s}"), if s >= 6 { rc } else { STAR }, Some(right + 4.0));
    }
    if let Some(n) = mark.pair {
        super::ui::badge(&cp, egui::pos2(rect.left() + 8.0, rect.top() + 34.0), &format!("em {n}% dos guias"), TEXT);
    }
    // Favorito: só a estrela do ícone (a palavra não cabia ao lado da raridade e da sequência).
    if fav {
        let br = Rect::from_min_size(egui::pos2(rect.right() - 8.0 - 24.0, rect.top() + 8.0), Vec2::splat(24.0));
        cp.rect(br, R_CONTROL, theme::with_alpha(BASE, 0.78), Stroke::new(1.0, theme::with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
        cp.text(br.center(), egui::Align2::CENTER_CENTER, theme::icon::STAR, egui::FontId::new(13.0, theme::icons()), SIGNAL);
    }

    // Cantos arredondados: cobre a sobra da arte fora do raio com a cor da página, depois a borda.
    let p = ui.painter();
    p.rect_stroke(rect, R_PANEL, Stroke::new(6.0, BASE), egui::StrokeKind::Outside);
    let border = if selected { STAR } else { theme::mix(LINE, theme::with_alpha(element_color(&element_key(lib, r)), 0.8), hov) };
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, border), egui::StrokeKind::Inside);
}
