//! Armas: catálogo (busca, tipo, raridade) e página da arma (refinamento R1–R5, atributos por nível,
//! ascensão, história). Tudo vem do `tethys.db` (lista + ficha da arma por id).

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{pos2, vec2, Align, Align2, FontId, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tethys_sync::model::{Weapon, WeaponDetail};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Rarity,
    Name,
    Release,
    /// Em seções por tipo de arma (o ícone do tipo no cabeçalho).
    Kind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WeaponsState {
    pub query: String,
    pub types: BTreeSet<u32>,
    pub rarities: BTreeSet<u8>,
    pub sort: Sort,
    /// Densidade da grade (0 compacta, 1 padrão, 2 ampla).
    pub grid: u8,
    /// Só as que saíram no histórico de convocações.
    pub only_pulled: bool,
}

impl Default for WeaponsState {
    fn default() -> Self {
        Self { query: String::new(), types: BTreeSet::new(), rarities: BTreeSet::new(), sort: Sort::Rarity, grid: 1, only_pulled: false }
    }
}

/// Dono da arma de assinatura: o Resonator 5★ que é o único a tê-la como 1ª recomendada (a
/// mesma regra de `Store::signature_weapon`).
fn signature_owner<'a>(store: &Store, lib: &'a Library, wp: &Weapon) -> Option<&'a tethys_sync::model::Resonator> {
    if wp.rarity != 5 {
        return None;
    }
    let usage = store.usage();
    let u = usage.get(&wp.id)?;
    let [id] = u.first_for.as_slice() else { return None };
    lib.resonator(*id).filter(|r| r.rarity == 5)
}

/// Estado da página de uma arma (zera ao trocar de arma).
#[derive(Default)]
pub struct WeaponPage {
    id: u32,
    level: Option<u32>,
    stat_sel: usize,
    rank: usize,
}

fn toggle<T: Ord>(set: &mut BTreeSet<T>, v: T) {
    if !set.remove(&v) {
        set.insert(v);
    }
}

// ---------------------------------------------------------------------------
// Catálogo
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut WeaponsState) {
    let Some(lib) = cx.store.library.clone() else { return };
    if lib.weapons.is_empty() {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            empty_state(ui, "Nenhuma arma na pasta do app", "Esta biblioteca foi sincronizada antes das armas entrarem no motor. Sincronize de novo para baixá-las.");
            if ui.button(crate::theme::ic_ui(ui, crate::theme::icon::REFRESH, "Sincronizar agora", None)).clicked() {
                cx.actions.push(Action::Sync { force_assets: false });
            }
        });
        return;
    }
    // Refinamento pelo histórico: só as armas que saíram em tiros guardados (as forjadas e as de
    // evento não aparecem nele, então nada fica apagado por faltar).
    let ro = crate::roster::get(ui.ctx(), cx.store, cx.entered);
    if !ro.has_history {
        st.only_pulled = false;
    }
    let q = fold(&st.query);
    let mut items: Vec<&Weapon> = lib
        .weapons
        .iter()
        .filter(|w| q.is_empty() || w.name.values().any(|n| fold(n).contains(&q)))
        .filter(|w| st.types.is_empty() || st.types.contains(&w.weapon_type_id))
        .filter(|w| st.rarities.is_empty() || st.rarities.contains(&w.rarity))
        .filter(|w| !st.only_pulled || ro.weapon_copies.contains_key(&w.id))
        .collect();
    match st.sort {
        Sort::Rarity => items.sort_by(|a, b| b.rarity.cmp(&a.rarity).then(b.source_order.cmp(&a.source_order))),
        Sort::Name => items.sort_by_key(|w| fold(loc(&w.name))),
        Sort::Release => items.sort_by_key(|w| std::cmp::Reverse(w.source_order)),
        Sort::Kind => {
            let kind = |w: &Weapon| lib.weapon_types.iter().position(|t| t.id == w.weapon_type_id).unwrap_or(usize::MAX);
            items.sort_by(|a, b| kind(a).cmp(&kind(b)).then(b.rarity.cmp(&a.rarity)).then(b.source_order.cmp(&a.source_order)))
        }
    }

    let mut hdr = ListHeader::begin(ui.ctx(), "weapons");
    let active = st.types.len() + st.rarities.len() + st.only_pulled as usize;
    egui::Panel::top("weapons-toolbar").frame(hdr.frame()).show(ui, |ui| {
        hdr.title_row(ui, "Armas", count_label(items.len(), lib.weapons.len()), active, |ui| {
            grid_toggle(ui, &mut st.grid);
            ui.add_space(S2);
            egui::ComboBox::from_id_salt("weapons-sort")
                .selected_text(match st.sort {
                    Sort::Rarity => "Raridade",
                    Sort::Name => "Nome",
                    Sort::Release => "Mais recentes",
                    Sort::Kind => "Tipo",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.sort, Sort::Rarity, "Raridade");
                    ui.selectable_value(&mut st.sort, Sort::Name, "Nome");
                    ui.selectable_value(&mut st.sort, Sort::Release, "Mais recentes");
                    ui.selectable_value(&mut st.sort, Sort::Kind, "Tipo");
                });
            ui.add_space(S1);
            let sw = super::search_w(ui, 260.0);
            ui.add(egui::TextEdit::singleline(&mut st.query).hint_text(crate::theme::ic_ui(ui, crate::theme::icon::SEARCH, "Buscar arma (PT ou EN)", None)).desired_width(sw).margin(egui::Margin::symmetric(S2 as i8, 6)));
            if (active > 0 || !st.query.is_empty()) && ui.add(egui::Button::new(crate::theme::ic_ui(ui, crate::theme::icon::X, "Limpar filtros", Some(SKY))).frame(false)).clicked() {
                *st = WeaponsState { grid: st.grid, sort: st.sort, ..Default::default() };
            }
        });
        hdr.filters(ui, |ui| {
        filter_row(ui, "Tipo", |ui| {
            for t in &lib.weapon_types {
                let n = lib.weapons.iter().filter(|w| w.weapon_type_id == t.id).count();
                if chip(ui, cx.store, st.types.contains(&t.id), t.icon.as_deref(), None, loc(&t.name), Some(n)).clicked() {
                    toggle(&mut st.types, t.id);
                }
            }
        });
        filter_row(ui, "Raridade", |ui| {
            for r in (1..=5u8).rev() {
                let n = lib.weapons.iter().filter(|w| w.rarity == r).count();
                if n > 0 && chip(ui, cx.store, st.rarities.contains(&r), None, Some(theme::rarity_gradient(r).0), &format!("{r}★"), Some(n)).clicked() {
                    toggle(&mut st.rarities, r);
                }
            }
            if ro.has_history {
                ui.add_space(S3);
                let resp = chip(ui, cx.store, st.only_pulled, None, None, "Do meu histórico", Some(ro.weapon_copies.len()));
                let resp = super::rich_tip(resp, None, "Do meu histórico", "Armas que saíram nos tiros guardados, com o refinamento pelas cópias. Forjadas e de evento não entram no histórico.", None);
                if resp.clicked() {
                    st.only_pulled = !st.only_pulled;
                }
            }
        });
        });
    });

    egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: 0, bottom: 0 })).show(ui, |ui| {
        if items.is_empty() {
            ui.add_space(S2);
            empty_state(ui, "Nenhuma arma com esses filtros", "Tente remover um filtro ou buscar por outro nome.");
            hdr.end::<()>(ui, None);
            return;
        }
        let w = fill_width(ui.available_width() - 14.0, 132.0 * grid_scale(st.grid), S3);
        let h = w + 52.0;
        let out = crate::perf::span("armas · grade", || hdr.scroll_area(ui.ctx(), "weapons-grid").show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(S3);
            // Folga no topo: o anel de foco de teclado não pode ser cortado pela borda da rolagem.
            ui.add_space(6.0);
            let mut grid = crate::motion::Grid::begin(ui, "weapons", crate::motion::key_of(items.iter().map(|wp| wp.id as u64)));
            // Por tipo: uma seção por tipo de arma, com o ícone dele; senão, uma só.
            let sections: Vec<&[&Weapon]> = if st.sort == Sort::Kind { items.chunk_by(|a, b| a.weapon_type_id == b.weapon_type_id).collect() } else { vec![&items[..]] };
            for (k, section) in sections.iter().enumerate() {
                if st.sort == Sort::Kind {
                    if k > 0 {
                        ui.add_space(S2);
                    }
                    let t = weapon(&lib, section[0].weapon_type_id);
                    let mut sub = format!("{} arma{}", section.len(), if section.len() == 1 { "" } else { "s" });
                    if ro.has_history {
                        let mine = section.iter().filter(|w| ro.weapon_copies.contains_key(&w.id)).count();
                        sub += &format!(" · {mine} no seu histórico");
                    }
                    let store = &*cx.store;
                    let icon = |ui: &egui::Ui, r: Rect| match t.and_then(|t| t.icon.as_deref()) {
                        Some(i) => {
                            super::paint_icon(ui, &store.asset_uri(i), r.shrink(6.0), with_alpha(STAR, 0.8));
                            true
                        }
                        None => false,
                    };
                    super::catalog::section_header(ui, icon, t.map_or("—", |t| loc(&t.name)), &sub);
                }
                ui.horizontal_wrapped(|ui| {
                    for wp in section.iter() {
                        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let (rect, a) = grid.item(wp.id as u64, rect);
                        let (hov, grow, rect) = crate::motion::card(ui, &resp, rect);
                        let owner = signature_owner(cx.store, &lib, wp);
                        let refine = ro.refinement(wp.id);
                        crate::motion::with_opacity(ui, a, |ui| {
                            weapon_card(ui, cx.store, &lib, wp, rect, hov, grow);
                            weapon_marks(ui, cx.store, &lib, wp, rect, hov, owner, refine);
                        });
                        crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            // O ícone sai do card e pousa na arte do topo da página.
                            crate::motion::launch(ui.ctx(), Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(rect.width() - 10.0)), R_CONTROL as f32);
                            cx.actions.push(Action::Go(View::Weapon(wp.id)));
                        }
                        // Hover: de quem é a assinatura e de onde vem o refinamento.
                        let mut notes: Vec<String> = vec![];
                        if let Some(o) = owner {
                            notes.push(format!("Arma de assinatura de **{}**.", loc(&o.name)));
                        }
                        if let Some(rf) = refine {
                            let n = ro.weapon_copies.get(&wp.id).copied().unwrap_or(0);
                            notes.push(format!("R{rf} pelo histórico: {n} cópia{} nos tiros guardados.", if n == 1 { "" } else { "s" }));
                        }
                        if !notes.is_empty() {
                            super::rich_tip(resp, None, loc(&wp.name), &notes.join("\n\n"), None);
                        }
                    }
                });
            }
            grid.end(ui.ctx());
            ui.add_space(S5);
        }));
        hdr.end(ui, Some(&out));
    });
}

/// Card de arma: ícone sobre o degradê da raridade.
/// `grow`: o quanto o ícone cresce dentro da moldura no hover (a moldura fica parada).
pub fn weapon_card(ui: &mut egui::Ui, store: &Store, lib: &Library, wp: &Weapon, rect: Rect, hov: f32, grow: f32) {
    let (top, bottom) = theme::rarity_gradient(wp.rarity);
    let p = ui.painter();
    if hov > 0.0 {
        theme::glow(p, rect.center_bottom(), vec2(rect.width() * 0.9, 40.0), with_alpha(top, 0.25 * hov));
    }
    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE_STRONG, with_alpha(top, 0.8), hov)), egui::StrokeKind::Inside);
    let img = Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(rect.width() - 10.0));
    let ip = ui.painter_at(img);
    ip.rect_filled(img, R_CONTROL, SHELL);
    ip.rect_filled(img, R_CONTROL, mix(CONTROL, ACTIVE, hov));
    theme::gradient_rounded(&ip, img, R_CONTROL, with_alpha(top, 0.0), with_alpha(bottom, 0.14), false);
    theme::glow(&ip, img.center(), img.size() * 0.55, with_alpha(top, 0.30));
    match &wp.icon {
        Some(i) => {
            super::paint_object(ui, &store.asset_uri(i), img.shrink(img.width() * (0.10 - 0.02 * grow)), Color32::WHITE);
        }
        None => {
            ip.text(img.center(), Align2::CENTER_CENTER, "sem imagem", FontId::proportional(FS_LABEL), FAINT);
        }
    }
    // Raridade: o degradê do fundo e as estrelas já dizem; sem filete na base da arte.
    let tp = ui.painter_at(rect.shrink(4.0));
    let ty = img.bottom() + 7.0;
    text_elided(&tp, pos2(rect.left() + 8.0, ty), loc(&wp.name), FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov), rect.width() - 16.0);
    tp.text(pos2(rect.left() + 8.0, ty + 19.0), Align2::LEFT_TOP, "★".repeat(wp.rarity as usize), FontId::proportional(10.0), top);
    if let Some(icon) = weapon(lib, wp.weapon_type_id).and_then(|t| t.icon.as_deref()) {
        super::paint_icon(ui, &store.asset_uri(icon), Rect::from_min_size(pos2(rect.right() - 24.0, ty + 16.0), Vec2::splat(16.0)), MUTED);
    }
}

/// Marcas do catálogo sobre o card: o retrato de quem tem a arma como assinatura (no canto da
/// arte, cresce no hover) e o refinamento pelo histórico.
#[allow(clippy::too_many_arguments)]
fn weapon_marks(ui: &egui::Ui, store: &Store, lib: &Library, wp: &Weapon, rect: Rect, hov: f32, owner: Option<&tethys_sync::model::Resonator>, refine: Option<u32>) {
    let img = Rect::from_min_size(rect.min + Vec2::splat(5.0), Vec2::splat(rect.width() - 10.0));
    if let Some(o) = owner {
        let d = 28.0 + 10.0 * hov;
        let c = img.right_bottom() - Vec2::splat(6.0 + d / 2.0);
        let ring = element_color(&element_key(lib, o));
        ui.painter().circle_filled(c, d / 2.0 + 2.0, SHELL);
        avatar(ui, store, Rect::from_center_size(c, Vec2::splat(d)), o.icon.as_deref(), with_alpha(ring, 0.55 + 0.45 * hov));
    }
    if let Some(r) = refine {
        let (top, _) = theme::rarity_gradient(wp.rarity);
        let p = ui.painter();
        let g = p.layout_no_wrap(format!("R{r}"), FontId::proportional(FS_LABEL), if r >= 5 { top } else { STAR });
        let br = Rect::from_min_size(img.min + Vec2::splat(6.0), g.size() + vec2(12.0, 6.0));
        p.rect(br, R_CONTROL, with_alpha(BASE, 0.78), Stroke::new(1.0, with_alpha(STAR, 0.10)), egui::StrokeKind::Inside);
        p.galley(br.min + vec2(6.0, 3.0), g, STAR);
    }
}

// ---------------------------------------------------------------------------
// Página da arma
// ---------------------------------------------------------------------------

/// Escolhe o valor do refinamento `rank` (0..5) nos destaques `a/b/c/d/e` do texto.
pub fn at_rank(text: &str, rank: usize) -> String {
    text.split("**")
        .enumerate()
        .map(|(i, part)| {
            if i % 2 == 1 && part.contains('/') {
                let vals: Vec<&str> = part.split('/').collect();
                vals.get(rank).or(vals.last()).copied().unwrap_or(part).to_string()
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("**")
}

pub fn page(ui: &mut egui::Ui, cx: &mut Ctx, page: &mut WeaponPage, id: u32) {
    if page.id != id {
        *page = WeaponPage { id, ..Default::default() };
    }
    let Some(lib) = cx.store.library.clone() else { return };
    let Some(wp) = lib.weapon(id) else {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            empty_state(ui, "Arma não encontrada", "Esta arma não está na biblioteca sincronizada atual.");
            if ui.button("Voltar às armas").clicked() {
                cx.actions.push(Action::Go(View::Weapons));
            }
        });
        return;
    };
    let detail = cx.store.weapon_detail(id);
    let d = detail.as_deref();
    let (top, bottom) = theme::rarity_gradient(wp.rarity);
    let max_level = d.and_then(|d| d.stats.iter().filter_map(|s| s.levels.last()).map(|p| p.level).max()).unwrap_or(1).max(1);
    let level = *page.level.get_or_insert(max_level);

    tracked_scroll(ui, ("weapon", id), 200.0, |ui| {
        // --- hero: igual ao do Echo (arte num quadro com a cor da raridade, ficha ao lado) ---
        let wt = weapon(&lib, wp.weapon_type_id);
        egui::Frame::new().inner_margin(egui::Margin { left: side_wide(ui), right: side_wide(ui), top: S5 as i8 + 8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.with_layout(hero_layout(ui), |ui| {
                let (art, _) = ui.allocate_exact_size(Vec2::splat(hero_art(ui)), Sense::hover());
                let p = ui.painter();
                p.rect_filled(art, R_PANEL, PANEL);
                theme::gradient_rounded(p, art, R_PANEL, with_alpha(top, 0.0), with_alpha(top, 0.22), false);
                // A arte da arma é recortada (fundo transparente): fica inteira, com respiro.
                if let Some(a) = d.and_then(|d| d.art.as_deref()).or(wp.icon.as_deref()) {
                    // A arte chega voando do card clicado e, ao rolar, pousa no "Aberto agora".
                    let uri = cx.store.asset_uri(a);
                    let ar = art.shrink(14.0);
                    let alpha = crate::motion::land(ui.ctx(), &uri, ar, 0.0) * crate::motion::dock_icon(ui.ctx(), &uri, ar, 0.0);
                    // Recortada: a arte grande tem a arma num canto de uma tela transparente.
                    crate::views::paint_object(ui, &uri, ar, with_alpha(Color32::WHITE, alpha));
                }
                // Só o contorno arredondado: sem filete na base (não acompanhava a curva da borda).
                ui.painter().rect_stroke(art, R_PANEL, Stroke::new(1.0, with_alpha(top, 0.55)), egui::StrokeKind::Inside);
                ui.add_space(S5);
                ui.vertical(|ui| {
                    ui.add_space(S3);
                    ui.horizontal(|ui| {
                        if let Some(i) = wt.and_then(|t| t.icon.as_deref()) {
                            small_icon(ui, cx.store, Some(i), 16.0);
                        }
                        let kicker = format!("ARMA · {}", wt.map(|t| loc(&t.name).to_uppercase()).unwrap_or_else(|| "—".into()));
                        ui.label(RichText::new(kicker).size(FS_LABEL).color(top).extra_letter_spacing(1.5));
                        ui.label(RichText::new("★".repeat(wp.rarity as usize)).size(FS_LABEL).color(rarity_color(wp.rarity)));
                    });
                    ui.add_space(S1);
                    ui.label(RichText::new(loc(&wp.name)).font(FontId::new(34.0, theme::display())).color(STAR));
                    if let Some(en) = wp.name.get("en").filter(|en| en.as_str() != loc(&wp.name)) {
                        ui.label(RichText::new(en).color(MUTED).size(FS_BODY));
                    }
                    ui.add_space(S3);
                    // Atributos no nível escolhido, como fatos ao lado do nome.
                    if let Some(d) = d {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(S2, S2);
                            for s in &d.stats {
                                let v = super::resonator::point_at(s, level).map(super::resonator::stat_text).unwrap_or_else(|| "—".into());
                                hero_fact(ui, cx.store, s.icon.as_deref(), &s.name, &v, top);
                            }
                            // Sem quebra no meio ("Nv. 90" numa linha, "· R1" na outra): desce inteiro.
                            ui.add(egui::Label::new(RichText::new(format!("Nv. {level} · R{}", page.rank + 1)).monospace().size(FS_LABEL).color(FAINT)).extend());
                        });
                    }
                });
            });
        });

        egui::Frame::new().inner_margin(egui::Margin { left: side_wide(ui), right: side_wide(ui), top: 0, bottom: 64 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(d) = d else {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::title("Dado indisponível nesta versão", FS_PANEL_TITLE));
                    ui.label(RichText::new("O detalhe desta arma ainda não está na pasta do app.").color(MUTED));
                });
                return;
            };
            // --- barra de ajuste: nível e refinamento num lugar só (antes estavam em dois cards) ---
            egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE)).corner_radius(R_PANEL).inner_margin(egui::Margin::symmetric(S4 as i8, S3 as i8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Celular: nível numa linha, refinamento na de baixo.
                let compact = theme::compact(ui.ctx());
                // R1–R5 alinhados à direita, com o rótulo antes.
                let ranks = |ui: &mut egui::Ui, sel: &mut usize| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for rank in (0..5).rev() {
                            let on = *sel == rank;
                            let (rr, resp) = ui.allocate_exact_size(vec2(30.0, 26.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                            if on {
                                theme::gradient_rounded(ui.painter(), rr, R_CONTROL, top, bottom, true);
                            } else {
                                ui.painter().rect_filled(rr, R_CONTROL, mix(CONTROL, ACTIVE, hov));
                            }
                            ui.painter().text(rr.center(), Align2::CENTER_CENTER, format!("R{}", rank + 1), FontId::monospace(FS_LABEL), if on { SHELL } else { mix(MUTED, STAR, hov) });
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                *sel = rank;
                            }
                            super::rich_tip(resp, Some("Refinamento"), &format!("R{}", rank + 1), "Mostra a passiva com os valores deste refinamento.", None);
                        }
                        ui.add_space(S2);
                        ui.label(theme::label("Refinamento"));
                    });
                };
                ui.horizontal(|ui| {
                    ui.label(theme::label("Nível"));
                    ui.label(theme::title(format!("{}", page.level.unwrap_or(max_level)), FS_PANEL_TITLE));
                    let rank_w = if compact { 0.0 } else { 5.0 * 34.0 + 130.0 };
                    ui.spacing_mut().slider_width = (ui.available_width() - rank_w - if compact { 8.0 } else { 60.0 }).max(120.0);
                    if let Some(lv) = page.level.as_mut() {
                        ui.add(egui::Slider::new(lv, 1..=max_level).show_value(false));
                    }
                    if !compact {
                        ranks(ui, &mut page.rank);
                    }
                });
                if compact {
                    ui.add_space(S2);
                    ui.horizontal(|ui| ranks(ui, &mut page.rank));
                }
            });
            ui.add_space(S4);
            two_cols(
                ui,
                0.56,
                |ui| {
                    // Efeito passivo no refinamento escolhido
                    egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, with_alpha(top, 0.35))).corner_radius(R_PANEL).inner_margin(S5 as i8).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let r = ui.max_rect();
                        theme::glow(ui.painter(), r.left_top() + vec2(40.0, 10.0), vec2(220.0, 120.0), with_alpha(top, 0.10));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("EFEITO PASSIVO").size(FS_LABEL).color(top).extra_letter_spacing(1.5));
                            ui.label(RichText::new(format!("R{}", page.rank + 1)).monospace().size(FS_LABEL).color(MUTED));
                        });
                        if let Some(n) = &d.passive_name {
                            ui.label(theme::title(n, FS_READOUT));
                        }
                        ui.add_space(S2);
                        match &d.passive {
                            Some(t) => rich_text(ui, &at_rank(t, page.rank), 15.0, TEXT, egui::FontFamily::Proportional),
                            None => {
                                ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
                            }
                        }
                    });
                    ui.add_space(S3);
                    if let Some(story) = &d.story {
                        theme::panel_frame().inner_margin(S5 as i8).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(theme::label("História"));
                            ui.add_space(S1);
                            rich_text(ui, story, 15.0, TEXT, theme::serif());
                        });
                    }
                },
                |ui| {
                    // Atributos por nível
                    theme::panel_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if d.stats.is_empty() {
                            ui.label(RichText::new("Atributos: dado indisponível nesta versão.").color(MUTED));
                            return;
                        }
                        // O nível vem da barra de ajuste; clicar no gráfico também muda.
                        let level = page.level.get_or_insert(max_level);
                        page.stat_sel = page.stat_sel.min(d.stats.len() - 1);
                        ui.label(theme::label("Crescimento por nível"));
                        ui.add_space(S2);
                        for (i, s) in d.stats.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                            let sel = page.stat_sel == i;
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                            ui.painter().rect_filled(r, R_PANEL, if sel { CONTROL } else { mix(BASE, CONTROL, hov * 0.6) });
                            if sel {
                                // Marcador da linha escolhida, recuado das curvas do canto.
                                let rp = R_PANEL as f32;
                                ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 4.0, r.top() + rp), pos2(r.left() + 7.0, r.bottom() - rp)), 1.5, top);
                            }
                            if let Some(icon) = &s.icon {
                                super::paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), Vec2::splat(18.0)), Color32::WHITE);
                            }
                            ui.painter().text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, &s.name, FontId::proportional(FS_CONTROL), MUTED);
                            let v = super::resonator::point_at(s, *level).map(super::resonator::stat_text).unwrap_or_else(|| "—".into());
                            ui.painter().text(pos2(r.right() - S3, r.center().y), Align2::RIGHT_CENTER, v, FontId::new(FS_READOUT, theme::display()), STAR);
                            if resp.clicked() {
                                page.stat_sel = i;
                            }
                        }
                        ui.add_space(S2);
                        super::resonator::growth_chart(ui, &d.stats[page.stat_sel], level, max_level, top);
                    });
                    ui.add_space(S3);
                    // Quem pode usar: Resonators do mesmo tipo de arma (dado real da biblioteca)
                    // Recomendada pelo jogo para… (Nanoka, índice reverso de `recommended_weapons`).
                    let usage = cx.store.usage();
                    let rec_ids: Vec<u32> = usage.get(&wp.id).map(|u| u.recommended_by.clone()).unwrap_or_default();
                    let rec: Vec<_> = lib.resonators.iter().filter(|r| rec_ids.contains(&r.id)).collect();
                    // Nas builds dos guias (Kuro): quem leva esta arma na build do guia mais
                    // curtido, e em que posição da lista de armas do guia (1ª = a preferida).
                    let mut in_guides: Vec<(&tethys_sync::model::Resonator, usize, u32)> = lib
                        .resonators
                        .iter()
                        .filter(|r| r.weapon_type_id == wp.weapon_type_id)
                        .filter_map(|r| {
                            let d = cx.store.detail(r.id)?;
                            let b = d.build.as_ref()?;
                            Some((r, b.weapons.iter().position(|w| *w == wp.id)? + 1, b.likes))
                        })
                        .collect();
                    in_guides.sort_by_key(|(r, k, likes)| (*k, std::cmp::Reverse(*likes), r.id));
                    // Quem já está nos guias não se repete em "Recomendada pelo jogo" (a dica diz).
                    let rec: Vec<_> = rec.into_iter().filter(|r| !in_guides.iter().any(|g| g.0.id == r.id)).collect();
                    let users: Vec<_> = lib.resonators.iter().filter(|r| r.weapon_type_id == wp.weapon_type_id && !rec_ids.contains(&r.id) && !in_guides.iter().any(|g| g.0.id == r.id)).collect();
                    let row = |ui: &mut egui::Ui, list: &[&tethys_sync::model::Resonator], actions: &mut Vec<Action>| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            for r in list {
                                let (ar, resp) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                                let tint = element_color(&element_key(&lib, r));
                                avatar(ui, cx.store, ar.shrink(2.0 - 2.0 * hov), r.icon.as_deref(), with_alpha(tint, 0.5 + 0.5 * hov));
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    actions.push(Action::Go(View::Resonator(r.id)));
                                }
                                super::rich_tip(resp, Some("Resonator"), loc(&r.name), "", Some("Clique para abrir."));
                            }
                        });
                    };
                    let mut acts = vec![];
                    theme::panel_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if !in_guides.is_empty() {
                            let l = ui.label(theme::label(format!("Nas builds dos guias · {}", in_guides.len())));
                            super::rich_tip(l, Some("Fonte: guias da Kuro"), "Nas builds dos guias", "Resonators que levam esta arma na build do **guia mais curtido**. O número é a posição dela na lista de armas do guia (1 = a preferida).", None);
                            ui.add_space(S2);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                for (r, k, likes) in &in_guides {
                                    let (ar, resp) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                                    let tint = element_color(&element_key(&lib, r));
                                    avatar(ui, cx.store, ar.shrink(2.0 - 2.0 * hov), r.icon.as_deref(), with_alpha(tint, 0.5 + 0.5 * hov));
                                    // Posição no guia: selo no canto (1ª em dourado).
                                    let c = ar.right_bottom() - vec2(7.0, 7.0);
                                    ui.painter().circle(c, 8.0, PANEL, Stroke::new(1.0, if *k == 1 { SIGNAL } else { LINE_STRONG }));
                                    ui.painter().text(c, Align2::CENTER_CENTER, k.to_string(), FontId::monospace(9.5), if *k == 1 { SIGNAL } else { MUTED });
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let also = if rec_ids.contains(&r.id) { "\nO jogo também recomenda esta arma para este Resonator." } else { "" };
                                    let body = format!("{k}ª arma no guia mais curtido ({} curtidas).{also}", crate::views::fmt_thousands(*likes as u64));
                                    if super::rich_tip(resp, Some("Build do guia"), loc(&r.name), &body, Some("Clique para abrir a build.")).clicked() {
                                        acts.push(Action::OpenBuild(r.id));
                                    }
                                }
                            });
                            ui.add_space(S3);
                        }
                        if !rec.is_empty() {
                            let l = ui.label(theme::label(format!("Recomendada pelo jogo para · {}", rec.len())));
                            super::rich_tip(l, Some("Fonte: Nanoka"), "Recomendada pelo jogo", "Resonators para quem o **próprio jogo** sugere esta arma.", None);
                            ui.add_space(S2);
                            row(ui, &rec, &mut acts);
                            ui.add_space(S3);
                        }
                        let tn = weapon(&lib, wp.weapon_type_id).map(|t| loc(&t.name)).unwrap_or("—");
                        let title = if rec.is_empty() { format!("Resonators que usam {tn} · {}", users.len()) } else { format!("Também usam {tn} · {}", users.len()) };
                        ui.label(theme::label(title));
                        ui.add_space(S2);
                        row(ui, &users, &mut acts);
                    });
                    cx.actions.extend(acts);
                    ui.add_space(S3);
                    // Mesa de farm: o mesmo desenho da página do Resonator (nível → o que falta),
                    // com o botão que soma a arma ao Plano de farm.
                    theme::panel_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        super::farm::weapon_mesa(ui, cx, wp.id, d, false, top);
                    });
                },
            );
            ui.add_space(S4);
            ascension(ui, cx.store, d, max_level);
        });
    });
}

/// Fato do hero: ícone, nome do atributo e valor, numa pílula (mesmo desenho dos fatos do Echo).
fn hero_fact(ui: &mut egui::Ui, store: &Store, icon: Option<&str>, name: &str, value: &str, tint: Color32) {
    egui::Frame::new().fill(with_alpha(tint, 0.08)).stroke(Stroke::new(1.0, with_alpha(tint, 0.35))).corner_radius(R_CONTROL).inner_margin(egui::Margin::symmetric(S3 as i8, 5)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if let Some(i) = icon {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                super::paint_icon(ui, &store.asset_uri(i), r, MUTED);
            }
            ui.label(RichText::new(name).color(MUTED).size(FS_LABEL));
            ui.label(RichText::new(value).color(STAR).size(FS_CONTROL).strong());
        });
    });
}

/// Ascensão: um passo por coluna, em ordem de nível, com materiais e créditos.
fn ascension(ui: &mut egui::Ui, store: &Store, d: &WeaponDetail, max_level: u32) {
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // O total de créditos fica na última linha da tabela (não repete no cabeçalho).
        ui.label(theme::label("Ascensão"));
        ui.add_space(S3);
        if d.ascension.is_empty() {
            ui.label(RichText::new("Dado indisponível nesta versão.").color(MUTED));
            return;
        }
        // A fonte às vezes lista fora de ordem (ex.: 50 no fim); mostra por nível.
        let mut steps: Vec<_> = d.ascension.iter().collect();
        steps.sort_by_key(|a| a.level_limit);
        // Tabela material × passo: cada material numa linha, cada ascensão numa coluna e o total
        // no fim. Lê-se "quanto de cada coisa, e quando" sem caçar ícones soltos.
        const CREDIT: u32 = 2;
        let mut mats: Vec<&tethys_sync::model::ItemCost> = vec![];
        for a in &steps {
            for it in a.items.iter().filter(|i| i.id != CREDIT) {
                if !mats.iter().any(|m| m.id == it.id) {
                    mats.push(it);
                }
            }
        }
        let credits: Vec<u64> = steps.iter().map(|a| a.gold + a.items.iter().filter(|i| i.id == CREDIT).map(|i| i.count as u64).sum::<u64>()).collect();
        let w = ui.available_width();
        let name_w = (w * 0.30).clamp(200.0, 340.0);
        let total_w = 120.0;
        let step_w = ((w - name_w - total_w) / steps.len() as f32).max(56.0);
        let head_h = 26.0;
        let row_h = 48.0;
        let n_rows = mats.len() + usize::from(credits.iter().any(|g| *g > 0));
        let (area, _) = ui.allocate_exact_size(vec2(w, head_h + n_rows as f32 * row_h), Sense::hover());
        let col_x = |i: usize| area.left() + name_w + i as f32 * step_w;
        let p = ui.painter();
        // Cabeçalho: o passo de nível de cada coluna.
        p.text(pos2(area.left(), area.top() + head_h / 2.0), Align2::LEFT_CENTER, "Material", FontId::proportional(FS_LABEL), FAINT);
        for (i, a) in steps.iter().enumerate() {
            // Nas armas `level_limit` é o nível em que se ascende (20, 40 … 80); a coluna vale até o próximo marco.
            let to = steps.get(i + 1).map(|s| s.level_limit).unwrap_or(max_level.max(a.level_limit));
            p.text(pos2(col_x(i) + step_w / 2.0, area.top() + head_h / 2.0), Align2::CENTER_CENTER, format!("{} → {to}", a.level_limit), FontId::monospace(FS_LABEL), MUTED);
        }
        p.text(pos2(area.right() - S2, area.top() + head_h / 2.0), Align2::RIGHT_CENTER, "Total", FontId::proportional(FS_LABEL), FAINT);
        p.hline(area.x_range(), area.top() + head_h, Stroke::new(1.0, LINE));
        let mut y = area.top() + head_h;
        let row = |ui: &mut egui::Ui, y: f32, k: usize| -> Rect {
            let r = Rect::from_min_size(pos2(area.left(), y), vec2(w, row_h));
            if ui.rect_contains_pointer(r) {
                ui.painter().rect_filled(r, R_CONTROL, with_alpha(STAR, 0.035));
            } else if k % 2 == 1 {
                ui.painter().rect_filled(r, R_CONTROL, with_alpha(STAR, 0.015));
            }
            r
        };
        for (k, m) in mats.iter().enumerate() {
            let r = row(ui, y, k);
            let ir = Rect::from_min_size(pos2(r.left() + S2, r.center().y - 17.0), Vec2::splat(34.0));
            item_icon(ui, store, m, ir);
            let name = store.item(m.id).map(|x| loc(&x.name).to_string()).unwrap_or_else(|| format!("Item {}", m.id));
            text_elided(ui.painter(), pos2(ir.right() + S3, r.center().y - 9.0), &name, FontId::proportional(FS_CONTROL), TEXT, name_w - 34.0 - S3 * 2.0 - S2);
            let mut total = 0u64;
            for (i, a) in steps.iter().enumerate() {
                let c = a.items.iter().filter(|x| x.id == m.id).map(|x| x.count as u64).sum::<u64>();
                total += c;
                let pos = pos2(col_x(i) + step_w / 2.0, r.center().y);
                if c > 0 {
                    ui.painter().text(pos, Align2::CENTER_CENTER, c.to_string(), FontId::monospace(FS_CONTROL), TEXT);
                } else {
                    ui.painter().text(pos, Align2::CENTER_CENTER, "·", FontId::monospace(FS_CONTROL), FAINT);
                }
            }
            ui.painter().text(pos2(area.right() - S2, r.center().y), Align2::RIGHT_CENTER, format!("× {}", fmt_thousands(total)), FontId::monospace(FS_CONTROL), rarity_color(m.rarity.max(1)));
            y += row_h;
        }
        if credits.iter().any(|g| *g > 0) {
            let r = row(ui, y, mats.len());
            if let Some(i) = store.item(CREDIT).and_then(|i| i.icon.as_deref()) {
                paint_rounded_image(ui, &store.asset_uri(i), Rect::from_min_size(pos2(r.left() + S2 + 5.0, r.center().y - 12.0), Vec2::splat(24.0)), 4);
            }
            ui.painter().text(pos2(r.left() + S2 + 34.0 + S3, r.center().y), Align2::LEFT_CENTER, "Créditos", FontId::proportional(FS_CONTROL), MUTED);
            for (i, g) in credits.iter().enumerate() {
                let pos = pos2(col_x(i) + step_w / 2.0, r.center().y);
                ui.painter().text(pos, Align2::CENTER_CENTER, if *g > 0 { fmt_thousands(*g) } else { "·".into() }, FontId::monospace(FS_LABEL), if *g > 0 { with_alpha(SIGNAL, 0.85) } else { FAINT });
            }
            ui.painter().text(pos2(area.right() - S2, r.center().y), Align2::RIGHT_CENTER, fmt_thousands(credits.iter().sum()), FontId::monospace(FS_CONTROL), SIGNAL);
        }
    });
}

/// Ícone de material sem a quantidade (a tabela já mostra os números): degradê da raridade e
/// arte com os cantos acompanhando a borda.
fn item_icon(ui: &egui::Ui, store: &Store, it: &tethys_sync::model::ItemCost, r: Rect) {
    let (t, b) = theme::rarity_gradient(it.rarity);
    let p = ui.painter();
    p.rect_filled(r, R_CONTROL, SHELL);
    theme::gradient_rounded(p, r, R_CONTROL, with_alpha(t, 0.30), with_alpha(b, 0.55), false);
    if let Some(i) = &it.icon {
        paint_rounded_image(ui, &store.asset_uri(i), r.shrink(1.0), R_CONTROL - 1);
    }
    p.rect_stroke(r, R_CONTROL, Stroke::new(1.0, with_alpha(t, 0.3)), egui::StrokeKind::Inside);
}

/// Duas colunas que empilham em janelas estreitas.
fn two_cols(ui: &mut egui::Ui, ratio: f32, left: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    if w < 820.0 {
        left(ui);
        ui.add_space(S4);
        right(ui);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S4;
        let lw = ((w - S4) * ratio).floor();
        let rw = w - S4 - lw;
        ui.allocate_ui_with_layout(vec2(lw, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(lw);
            left(ui);
        });
        ui.allocate_ui_with_layout(vec2(rw, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rw);
            right(ui);
        });
    });
}
