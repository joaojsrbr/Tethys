//! Barra lateral animada.
//!
//! - Largura anima ao recolher/expandir (Ctrl+B); alça própria de redimensionar (duplo clique recolhe).
//! - Indicador de seleção desliza entre os itens; hover com fundo e leve deslocamento do ícone.
//! - Grupos recolhíveis com seta animada (estado salvo entre sessões).
//! - Favoritos e Recentes com avatar; anel de sincronização no rodapé.

use crate::app::{Action, Section, Store, View};
use crate::motion::{self, ease_in_out, ease_out};
use crate::sync_ctl::SyncStatus;
use crate::theme::{self, *};
use crate::views;
use crate::views::resonator::{flight_q, Dock, DOCK_SLOT, RECENT_RECTS};
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Rect, Response, RichText, Sense, Shape, Stroke, Vec2};
use std::collections::BTreeSet;

pub const COLLAPSED_W: f32 = 56.0;
pub const MIN_W: f32 = 184.0;
pub const MAX_W: f32 = 360.0;

const LABEL_A: &str = "sidebar_label_alpha";

/// Opacidade dos rótulos neste quadro (ver `show`).
fn la(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(Id::unique(LABEL_A))).unwrap_or(1.0)
}

/// Estado da barra que o shell persiste.
pub struct SidebarState<'a> {
    pub collapsed: &'a mut bool,
    pub width: &'a mut f32,
    pub closed_groups: &'a mut BTreeSet<String>,
    pub dragging: &'a mut bool,
}

/// "Aberto agora" de páginas sem índice de seções (arma, Echo): ícone, nome, linha de apoio e
/// progresso de rolagem publicado pela página (`views::OPEN_SCROLL`).
pub struct OpenNow {
    pub title: String,
    pub sub: String,
    pub icon: Option<String>,
    pub tint: Color32,
    /// 0 = hero aberto, 1 = hero rolado para fora.
    pub p: f32,
    /// Quanto da página já foi lida.
    pub read: f32,
}

enum Icon<'a> {
    Glyph(&'a str),
    Avatar(Option<&'a str>, Color32),
}

struct Item<'a> {
    icon: Icon<'a>,
    text: &'a str,
    badge: Option<String>,
    target: View,
    selected: bool,
    current: bool,
    available: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    s: SidebarState,
    store: &Store,
    favorites: &BTreeSet<u32>,
    recent: &[u32],
    farm_n: usize,
    view: &View,
    dock: Option<Dock>,
    open: Option<OpenNow>,
    sync: &SyncStatus,
    update: Option<crate::updater::Footer>,
    sky: Option<f32>,
    actions: &mut Vec<Action>,
) {
    let ctx = ui.ctx().clone();
    let overlay = sky.is_some();
    // Céu: a coluna abre em largura (o céu e os filtros se reposicionam) e depois o menu sobe de
    // baixo para cima.
    let (grow_w, rise) = match sky {
        Some(k) => (ease_out((k / 0.35).min(1.0)), ease_out(((k - 0.3) / 0.7).clamp(0.0, 1.0))),
        None => (1.0, 1.0),
    };
    // O slot do card é republicado a cada quadro; sem card visível, o avatar fica no hero.
    ctx.data_mut(|d| {
        d.remove::<Rect>(Id::unique(DOCK_SLOT));
        d.remove::<Rect>(Id::unique(motion::OPEN_SLOT));
    });
    let reduced = theme::reduced(&ctx);
    // Arrastando: aplica a largura do ponteiro deste quadro antes de desenhar (sem 1 quadro de atraso).
    if *s.dragging && !*s.collapsed {
        let (pos, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        if let Some(p) = pos.filter(|_| down) {
            let px = p.x - ui.max_rect().left();
            if px >= MIN_W - 56.0 {
                *s.width = px.clamp(MIN_W, MAX_W);
            }
        }
    }
    let open_w = s.width.max(MIN_W);
    // No Céu não mexe na animação da barra fixa (ao sair do Céu ela não "reabre" do nada).
    let raw_k = if overlay { 1.0 } else { ctx.animate_bool_with_time(Id::unique("sidebar_open_k"), !*s.collapsed, if *s.dragging || reduced { 0.0 } else { 0.30 }) };
    // Desacelera suavemente na chegada nos dois sentidos (recolher para 56 px ou expandir).
    // No Céu a barra é sempre a expandida (a animação dela é a do menu, não a de recolher).
    let k = if overlay {
        1.0
    } else if *s.collapsed {
        1.0 - ease_out(1.0 - raw_k)
    } else {
        ease_out(raw_k)
    };
    let w = if (*s.dragging && !*s.collapsed) || overlay { open_w } else { egui::lerp(COLLAPSED_W..=open_w, k) };
    // Rótulos: ao expandir só aparecem nos últimos 40% (nunca espremidos); ao recolher somem nos
    // primeiros 30%. Com "Reduzir movimento" a largura muda na hora e os rótulos só trocam de opacidade.
    let la = if reduced {
        ctx.animate_bool_with_time(Id::unique("sidebar_labels"), !*s.collapsed, motion::FADE)
    } else if *s.collapsed {
        ((k - 0.7) / 0.3).clamp(0.0, 1.0)
    } else {
        ((k - 0.6) / 0.4).clamp(0.0, 1.0)
    };
    ctx.data_mut(|d| d.insert_temp(Id::unique(LABEL_A), la));
    let target_k = if *s.collapsed && !overlay { 0.0 } else { 1.0 };
    if (raw_k - target_k).abs() > 0.001 {
        ctx.request_repaint();
    }
    let root = match view {
        View::Resonator(_) => View::Catalog,
        View::Weapon(_) => View::Weapons,
        View::Echo(_) => View::Echoes,
        v => v.clone(),
    };
    let lib = store.library.clone();
    let res_item = |id: u32| -> Option<(u32, String, Option<String>, Color32)> {
        let lib = lib.as_ref()?;
        let r = lib.resonator(id)?;
        Some((id, views::loc(&r.name).to_string(), r.icon.clone(), element_color(&views::element_key(lib, r))))
    };
    let favs: Vec<_> = favorites.iter().filter_map(|id| res_item(*id)).collect();
    // O Resonator aberto sai de Recentes: ele fica no card fixo "Aberto agora".
    let recents: Vec<_> = recent.iter().filter(|id| dock.map(|d| d.id) != Some(**id)).filter_map(|id| res_item(*id)).collect();
    let mut recent_rects: std::collections::HashMap<u32, Rect> = ctx.data(|d| d.get_temp(Id::unique(RECENT_RECTS))).unwrap_or_default();
    let count = lib.as_ref().map(|l| l.resonators.len());
    // Resonator sob o ponteiro em Favoritos/Recentes (para o popover de prévia).
    let mut hover_res: Option<(u32, Rect)> = None;
    let mut dock_acts: Vec<Action> = vec![];

    let bar_bg = theme::hex_color("#0C0C0E").unwrap_or(SHELL);
    // Saindo do Céu: a barra fixa já ocupa a largura dela, mas aparece deslizando da borda
    // esquerda (fundo e conteúdo juntos, com uma crista de luz na frente).
    let enter = if overlay { 1.0 } else { ctx.data(|d| d.get_temp::<f32>(Id::unique(ENTER_K))).unwrap_or(1.0) };
    let entering = enter < 0.999;
    let panel = egui::Panel::left("sidebar")
        .resizable(false)
        .exact_size(w * grow_w)
        .frame(egui::Frame::new().fill(if overlay || entering { Color32::TRANSPARENT } else { bar_bg }).stroke(Stroke::new(1.0, if overlay || entering { Color32::TRANSPARENT } else { LINE })).inner_margin(egui::Margin { left: S2 as i8, right: S2 as i8, top: 6, bottom: S3 as i8 }));
    let out = panel.show(ui, |ui| {
        if overlay {
            // Fundo e conteúdo sobem juntos da borda de baixo.
            let full = ui.max_rect().expand2(vec2(S2, S3)).expand2(vec2(0.0, 6.0));
            let shown = Rect::from_min_max(pos2(full.left(), full.bottom() - full.height() * rise), full.max);
            ui.painter().rect_filled(shown, 0.0, bar_bg);
            ui.painter().vline(full.right() - 0.5, shown.y_range(), Stroke::new(1.0, LINE));
            // Crista: uma linha clara na frente do que sobe.
            if rise < 1.0 {
                ui.painter().hline(shown.x_range(), shown.top(), Stroke::new(1.0, with_alpha(views::sky::SYN, 0.6 * (1.0 - rise))));
            }
            ui.set_clip_rect(ui.clip_rect().intersect(shown));
            ui.multiply_opacity(rise);
            if rise <= 0.0 || grow_w < 0.999 {
                return;
            }
        } else if entering {
            let full = ui.max_rect().expand2(vec2(S2, S3)).expand2(vec2(0.0, 6.0));
            let dx = full.width() * (1.0 - enter);
            ui.painter().rect_filled(full.translate(vec2(-dx, 0.0)).intersect(full), 0.0, bar_bg);
            let edge = full.right() - dx;
            ui.painter().vline(edge - 0.5, full.y_range(), Stroke::new(1.0, mix(LINE, with_alpha(views::sky::SYN, 0.7), 1.0 - enter)));
            // O conteúdo aparece junto com o fundo, atrás da crista.
            ui.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(full.min, pos2(edge, full.bottom()))));
            ui.multiply_opacity(enter);
        }
        {
            let r = ui.max_rect().expand2(vec2(S2, S3));
            let p = ui.painter();
            theme::gradient(p, r, with_alpha(INDIGO, 0.0), with_alpha(INDIGO, 0.10), false);
            theme::glow(p, r.left_top() + vec2(r.width() * 0.3, 0.0), vec2(r.width(), 160.0), with_alpha(VIOLET, 0.07));
            // Ambiente: a arte do Resonator aberto entra no fundo da barra conforme o hero colapsa.
            if let Some(dk) = dock.filter(|d| d.p > 0.01) {
                if let Some(b) = store.detail(dk.id).and_then(|d| d.art.banner.clone()) {
                    views::paint_cover(ui, &store.asset_uri(&b), r, r, vec2(0.5, 0.2), with_alpha(Color32::WHITE, 0.10 * dk.p));
                    let bg = theme::hex_color("#0C0C0E").unwrap_or(SHELL);
                    views::vgradient(ui.painter(), r, with_alpha(bg, 0.25), bg);
                }
            }
        }
        // --- marca + recolher ---
        let (hr, hresp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click_and_drag());
        if hresp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let p = ui.painter_at(hr);
        let t = ctx.input(|i| i.time) as f32;
        let mark = if sync.running { with_alpha(Color32::WHITE, 0.55 + 0.45 * ((t * 3.0).sin() * 0.5 + 0.5)) } else { Color32::WHITE };
        if sync.running {
            ctx.request_repaint();
        }
        let mx = egui::lerp(hr.center().x..=(hr.left() + S3 + 8.0), k);
        theme::glow(&p, pos2(mx, hr.center().y), Vec2::splat(22.0), with_alpha(VIOLET, 0.35));
        // Marca: o ícone do app (o Pilar do Tethys); pulsa enquanto sincroniza.
        let ir = Rect::from_center_size(pos2(mx, hr.center().y), Vec2::splat(22.0));
        let tex = crate::icon::texture(&ctx, ir.width());
        p.image(tex.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), mark);
        if k > 0.05 {
            p.text(pos2(mx + 18.0, hr.center().y), Align2::LEFT_CENTER, "TETHYS", FontId::new(FS_CONTROL, theme::strong()), with_alpha(STAR, la));
            let cr = Rect::from_center_size(pos2(hr.right() - 14.0, hr.center().y), Vec2::splat(24.0));
            let hov = hresp.hover_pos().is_some_and(|p| cr.contains(p));
            if hov {
                p.rect_filled(cr, R_CONTROL, CONTROL);
            }
            p.text(cr.center(), Align2::CENTER_CENTER, theme::icon::PANEL_LEFT_CLOSE, FontId::new(16.0, theme::icons()), with_alpha(if hov { STAR } else { MUTED }, la));
        }
        let tip = if overlay {
            "Fechar o menu (volta ao céu)"
        } else if *s.collapsed {
            "Expandir barra"
        } else {
            "Recolher barra"
        };
        let hresp = views::action_tip(hresp, tip, Some("Ctrl+B"));
        if hresp.clicked() {
            actions.push(Action::ToggleSidebar);
        }
        // Linha contínua com a barra de título
        let y = hr.bottom() + 6.0;
        ui.painter().line_segment([pos2(ui.max_rect().left() - S2, y), pos2(ui.max_rect().right() + S2, y)], Stroke::new(1.0, LINE));
        ui.add_space(S3);

        // --- itens ---
        // Base da barra em posições fixas, medidas da borda de baixo: rodapé colado embaixo,
        // "Aberto agora" logo acima e o menu rolável ocupando só o que sobra (nada é cortado).
        const FOOTER_H: f32 = 44.0;
        // Entrada do "Aberto agora": sobe de trás do rodapé (240 ms, ease-out); ao sair da página,
        // encolhe de volta (200 ms). Reduzido: só troca de opacidade.
        // No Céu do Tethys a barra não existe: o céu ocupa a janela e o Observatório flutua sobre
        // ele (`observatory`); esta barra só abre por cima do mapa (`overlay`).
        let footer_h = FOOTER_H;
        let gap = S4;
        // Aberta por cima do Céu, a barra recebe o Observatório no lugar do "Aberto agora" (ele
        // voa do canto do céu até aqui; ver `observatory`).
        let obs = if overlay { views::sky::card(&ctx) } else { None };
        let has_open = dock.is_some() || open.is_some() || obs.is_some();
        let full_key = Id::unique("open_card_full_h");
        let full_h = match dock.map(|d| dock_height(k, d.p)).or(open.as_ref().map(|_| open_height(k))).or(obs.as_ref().map(|_| OBS_DOCK_H)) {
            Some(h) => {
                ctx.data_mut(|d| d.insert_temp(full_key, h));
                h
            }
            None => ctx.data(|d| d.get_temp::<f32>(full_key)).unwrap_or(0.0),
        };
        let appear = ctx.animate_bool_with_time(Id::unique("open_card_appear"), has_open, if reduced { motion::FADE } else if has_open { motion::SETTLE } else { 0.2 });
        let (dock_h, dock_a) = if reduced { (if has_open { full_h } else { 0.0 }, appear) } else { (full_h * ease_out(appear), ease_out(appear)) };
        let bottom = ui.max_rect().bottom();
        let footer_rect = Rect::from_min_max(pos2(ui.max_rect().left(), bottom - footer_h), pos2(ui.max_rect().right(), bottom));
        // Respiro entre o card "Aberto agora" e o rodapé de sincronização (`gap`, acima).
        let dock_rect = Rect::from_min_max(pos2(ui.max_rect().left(), footer_rect.top() - gap - dock_h), pos2(ui.max_rect().right(), footer_rect.top() - gap));
        let scroll_h = (dock_rect.top() - ui.cursor().top() - S2).max(60.0);
        // Foco no "Aberto agora": com o hero recolhido, o resto da barra esmaece; volta ao normal
        // quando o ponteiro está sobre a barra (nada fica difícil de alcançar).
        let over = ui.rect_contains_pointer(ui.max_rect().expand2(vec2(S2, S3)));
        let calm = ctx.animate_bool_with_time(Id::unique("sidebar_focus_hover"), over, 0.2);
        let focus = dock.map(|d| d.p).or(open.as_ref().map(|o| o.p)).unwrap_or(0.0) * (1.0 - calm);
        // Só um passo atrás (25%): com 60% a barra parecia desativada, como atrás de um modal,
        // mesmo continuando clicável.
        let dim = 1.0 - 0.25 * focus;
        let more_id = Id::unique("sidebar_more");
        // A pílula "Mais" ganha uma faixa própria sob o menu (antes ficava por cima do último
        // item, tapando o nome). A faixa só existe quando sobra menu para rolar.
        let room_id = Id::unique("sidebar_more_room");
        let more_room = ctx.data(|d| d.get_temp::<f32>(room_id)).unwrap_or(0.0);
        let menu = egui::ScrollArea::vertical().max_height((scroll_h - more_room).max(60.0)).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            // Pedido do botão "Mais": rola uma página com a animação padrão.
            if let Some(dy) = ctx.data_mut(|d| d.remove_temp::<f32>(more_id)) {
                ui.scroll_with_delta(vec2(0.0, -dy));
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.multiply_opacity(dim);
            let origin = ui.min_rect().top();
            let indicator = ui.painter().add(Shape::Noop);
            let mut sel_rect: Option<Rect> = None;
            let mut draw = |ui: &mut egui::Ui, it: Item| {
                let resp = nav_item(ui, store, k, &it);
                if let View::Resonator(id) = it.target {
                    if resp.hovered() && !it.current {
                        hover_res = Some((id, resp.rect));
                    }
                    if ui.is_rect_visible(resp.rect) {
                        let c = pos2(egui::lerp(resp.rect.center().x..=(resp.rect.left() + S3 + 8.0), k), resp.rect.center().y);
                        recent_rects.insert(id, Rect::from_center_size(c, Vec2::splat(20.0)));
                    }
                }
                if it.selected {
                    sel_rect = Some(resp.rect);
                }
                if resp.clicked() {
                    actions.push(Action::Go(it.target.clone()));
                }
            };
            let lib_items = |draw: &mut dyn FnMut(&mut egui::Ui, Item), ui: &mut egui::Ui| {
                draw(ui, Item { icon: Icon::Glyph(theme::icon::SPARKLES), text: "Céu do Tethys", badge: None, target: View::Home, selected: root == View::Home, current: false, available: true });
                draw(ui, Item { icon: Icon::Glyph(theme::icon::USER_ROUND), text: "Resonators", badge: count.map(|c| c.to_string()), target: View::Catalog, selected: root == View::Catalog, current: false, available: true });
                let wn = lib.as_ref().map(|l| l.weapons.len()).filter(|n| *n > 0);
                draw(ui, Item { icon: Icon::Glyph(Section::Weapons.icon()), text: "Armas", badge: wn.map(|n| n.to_string()), target: View::Weapons, selected: root == View::Weapons, current: false, available: true });
                let en = lib.as_ref().map(|l| l.echoes.len()).filter(|n| *n > 0);
                draw(ui, Item { icon: Icon::Glyph(Section::Echoes.icon()), text: "Echoes", badge: en.map(|n| n.to_string()), target: View::Echoes, selected: root == View::Echoes, current: false, available: true });
                let mn = lib.as_ref().map(|l| l.monsters.len()).filter(|n| *n > 0);
                draw(ui, Item { icon: Icon::Glyph(Section::Enemies.icon()), text: "Inimigos", badge: mn.map(|n| n.to_string()), target: View::Monsters, selected: root == View::Monsters, current: false, available: true });
                // Plano de farm: soma das Mesas de farm marcadas; o número é quantos Resonators estão nele.
                let fbadge = (farm_n > 0).then(|| farm_n.to_string());
                draw(ui, Item { icon: Icon::Glyph(theme::icon::BACKPACK), text: "Plano de farm", badge: fbadge, target: View::Farm, selected: root == View::Farm, current: false, available: true });
            };
            group(ui, k, "Biblioteca", None, s.closed_groups, |ui| lib_items(&mut draw, ui));
            if !favs.is_empty() {
                group(ui, k, "Favoritos", Some(favs.len()), s.closed_groups, |ui| {
                    for (id, name, icon, tint) in &favs {
                        draw(ui, Item { icon: Icon::Avatar(icon.as_deref(), *tint), text: name, badge: None, target: View::Resonator(*id), selected: false, current: *view == View::Resonator(*id), available: true });
                    }
                });
            }
            if !recents.is_empty() {
                group(ui, k, "Recentes", None, s.closed_groups, |ui| {
                    for (id, name, icon, tint) in &recents {
                        draw(ui, Item { icon: Icon::Avatar(icon.as_deref(), *tint), text: name, badge: None, target: View::Resonator(*id), selected: false, current: *view == View::Resonator(*id), available: true });
                    }
                });
            }
            // O que funciona vem antes do que ainda não existe: Sistema sobe e os grupos "em breve"
            // ficam no fim (não empurram Fontes/Configurações para fora da vista).
            group(ui, k, "Sistema", None, s.closed_groups, |ui| {
                draw(ui, Item { icon: Icon::Glyph(theme::icon::DATABASE), text: "Fontes de dados", badge: None, target: View::Sources, selected: root == View::Sources, current: false, available: true });
                draw(ui, Item { icon: Icon::Glyph(theme::icon::SETTINGS), text: "Configurações", badge: None, target: View::Settings, selected: root == View::Settings, current: false, available: true });
            });
            group(ui, k, "Ferramentas", None, s.closed_groups, |ui| {
                for sec in [Section::Convene, Section::Builds, Section::Teams, Section::Damage] {
                    draw(ui, section_item(sec, &root));
                }
                // O overlay roda à parte, no Windows: a versão web não tem.
                #[cfg(not(target_arch = "wasm32"))]
                draw(ui, section_item(Section::Overlay, &root));
            });
            group(ui, k, "Mundo", None, s.closed_groups, |ui| {
                for sec in [Section::Factions, Section::Regions, Section::Timeline, Section::Glossary] {
                    draw(ui, section_item(sec, &root));
                }
            });
            // Indicador que desliza até o item ativo.
            if let Some(r) = sel_rect {
                let rr = stretch_indicator(&ctx, r, origin, reduced);
                ui.painter().set(
                    indicator,
                    // shadcn SidebarMenuButton ativo: fundo accent, rounded-md, sem barra.
                    Shape::rect_filled(rr, R_CONTROL, ACTIVE),
                );
            }
        });

        // Bordas do menu: no lugar do corte seco, o que passa da área se dissolve no fundo da
        // barra. Embaixo, uma pílula "Mais" avisa que há itens escondidos e rola uma página.
        {
            let bg = theme::hex_color("#0C0C0E").unwrap_or(SHELL);
            let r = menu.inner_rect.expand2(vec2(S2, 0.0));
            let off = menu.state.clamped_offset().y;
            let max = (menu.content_size.y - menu.inner_rect.height()).max(0.0);
            let above = (off / 24.0).clamp(0.0, 1.0);
            let below = ((max - off) / 24.0).clamp(0.0, 1.0);
            let fade = 36.0_f32.min(r.height() * 0.3);
            let p = ui.painter_at(r);
            if above > 0.0 {
                views::vgradient(&p, Rect::from_min_size(r.min, vec2(r.width(), fade)), with_alpha(bg, above), with_alpha(bg, 0.0));
            }
            let want = if max > 1.0 && k > 0.5 { 26.0 } else { 0.0 };
            if (want - more_room).abs() > 0.5 {
                ctx.data_mut(|d| d.insert_temp(room_id, want));
                ctx.request_repaint();
            }
            if below > 0.0 {
                views::vgradient(&p, Rect::from_min_max(pos2(r.left(), r.bottom() - fade), r.max), with_alpha(bg, 0.0), with_alpha(bg, below));
            }
            if below > 0.0 && k > 0.5 && more_room > 0.0 {
                let pr = Rect::from_center_size(pos2(r.center().x, r.bottom() + more_room / 2.0), vec2(64.0, 20.0));
                let p = ui.painter_at(pr.expand(1.0));
                let resp = ui.interact(pr, Id::unique("sidebar_more_btn"), Sense::click());
                let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                let a = below * dim;
                p.rect(pr, 10.0, with_alpha(mix(CONTROL, LINE_STRONG, hov * 0.5), a), Stroke::new(1.0, with_alpha(mix(LINE, LINE_STRONG, hov), a)), egui::StrokeKind::Inside);
                let g = p.layout_job(theme::ic_after("Mais", theme::icon::CHEVRON_DOWN, FS_LABEL, Some(with_alpha(mix(MUTED, STAR, hov), a))));
                p.galley(pr.center() - g.size() / 2.0, g, STAR);
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if views::action_tip(resp, "Rolar o menu", None).clicked() {
                    ctx.data_mut(|d| d.insert_temp(more_id, (menu.inner_rect.height() * 0.8).min(max - off)));
                    ctx.request_repaint();
                }
            }
        }

        // --- "Aberto agora": card fixo acima do rodapé; cresce para cima sem empurrar o menu ---
        if has_open {
            let content = Rect::from_min_size(dock_rect.min, vec2(dock_rect.width(), full_h));
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                // Só durante a entrada/saída: corta na borda do rodapé (o card sai de trás dele).
                // Parado, nada é cortado.
                if appear < 1.0 {
                    let clip = Rect::from_min_max(pos2(dock_rect.left() - S2, dock_rect.top() - 2.0), pos2(dock_rect.right() + S2, footer_rect.top() - 1.0));
                    ui.set_clip_rect(ui.clip_rect().intersect(clip));
                }
                ui.multiply_opacity(dock_a);
                if let Some(dk) = dock {
                    let name = res_item(dk.id).map(|(_, n, _, _)| n).unwrap_or_default();
                    let tint = res_item(dk.id).map(|(_, _, _, c)| c).unwrap_or(MUTED);
                    dock_card(ui, store, k, dk, &name, tint, &mut dock_acts);
                } else if let Some(o) = &open {
                    open_card(ui, store, k, o);
                } else if let Some(c) = &obs {
                    obs_dock(ui, store, c, &mut dock_acts);
                }
            });
        }
        ctx.data_mut(|d| d.insert_temp(Id::unique(RECENT_RECTS), recent_rects.clone()));

        // --- rodapé: anel de sincronização ---
        ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
            ui.multiply_opacity(dim);
            // Atualização baixando ou pronta vem antes do status do sync (é o que pede ação).
            match &update {
                Some(u) => update_footer(ui, k, u, actions),
                None => sync_footer(ui, k, store, sync, actions),
            }
        });
    });

    actions.append(&mut dock_acts);
    let now = ctx.input(|i| i.time);
    peek(&ctx, store, hover_res, out.response.rect.right(), now);

    // --- alça de redimensionar ---
    // Abaixo do mínimo a barra encaixa recolhida; arrastar a barra recolhida para a direita expande.
    let rect = out.response.rect;
    let handle = Rect::from_x_y_ranges((rect.right() - 3.0)..=(rect.right() + 3.0), rect.y_range());
    let resp = ui.interact(handle, Id::unique("sidebar_resize"), Sense::click_and_drag());
    let px = resp.interact_pointer_pos().map(|p| p.x - rect.left());
    let snap = MIN_W - 56.0;
    if resp.dragged() {
        if let Some(px) = px {
            if *s.collapsed {
                if px > MIN_W - 16.0 {
                    *s.width = px.clamp(MIN_W, MAX_W);
                    actions.push(Action::ToggleSidebar);
                }
            } else if px < snap {
                actions.push(Action::ToggleSidebar);
            } else {
                *s.width = px.clamp(MIN_W, MAX_W);
            }
        }
    }
    *s.dragging = resp.dragged() && !*s.collapsed && px.is_some_and(|x| x >= snap);
    if resp.double_clicked() {
        actions.push(Action::ToggleSidebar);
    }
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered() || resp.dragged(), 0.12);
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if hov > 0.0 {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("sidebar_handle")));
        // Prévia do encaixe: a linha fica âmbar quando soltar vai recolher.
        let c = if !*s.collapsed && px.is_some_and(|x| x < MIN_W) { SIGNAL } else { SKY };
        p.line_segment([pos2(rect.right(), rect.top()), pos2(rect.right(), rect.bottom())], Stroke::new(2.0, with_alpha(c, 0.8 * hov)));
    }
    if *s.collapsed {
        views::rich_tip(resp, Some("Barra lateral"), "Expandir", "Arraste para a direita para abrir a barra.", Some("Duplo clique também expande."));
    } else {
        views::rich_tip(resp, Some("Barra lateral"), "Largura", "Arraste para redimensionar. Abaixo do mínimo, a barra recolhe.", Some("Duplo clique recolhe."));
    }
}

/// Trajeto do indicador do item ativo (posições relativas ao topo do menu).
#[derive(Clone, Copy)]
struct Stretch {
    from: (f32, f32),
    to: (f32, f32),
    t0: f64,
}

impl Stretch {
    const LEAD: f32 = 0.18;
    const TRAIL: f32 = 0.26;

    /// Borda da frente: ease-out em 180 ms; borda de trás: ease-in-out em 260 ms.
    fn at(&self, now: f64) -> (f32, f32) {
        let t = (now - self.t0) as f32;
        let (lead, trail) = (ease_out(t / Self::LEAD), ease_in_out(t / Self::TRAIL));
        let (kt, kb) = if self.to.0 > self.from.0 { (trail, lead) } else { (lead, trail) };
        (egui::lerp(self.from.0..=self.to.0, kt), egui::lerp(self.from.1..=self.to.1, kb))
    }
}

/// Indicador do item ativo que estica: ao trocar de item, a borda da frente sai primeiro e a de
/// trás segue; no caminho o fundo fica alongado e se recompõe ao chegar. Reduzido: salta direto.
fn stretch_indicator(ctx: &egui::Context, r: Rect, origin: f32, reduced: bool) -> Rect {
    let key = Id::unique("sidebar_sel_stretch");
    let now = ctx.input(|i| i.time);
    let to = (r.top() - origin, r.bottom() - origin);
    let mut s = ctx.data(|d| d.get_temp::<Stretch>(key)).unwrap_or(Stretch { from: to, to, t0: now });
    if (s.to.0 - to.0).abs() > 0.5 {
        s = Stretch { from: s.at(now), to, t0: now };
    }
    s.to = to;
    ctx.data_mut(|d| d.insert_temp(key, s));
    let (top, bottom) = if reduced {
        to
    } else {
        if ((now - s.t0) as f32) < Stretch::TRAIL {
            ctx.request_repaint();
        }
        s.at(now)
    };
    Rect::from_x_y_ranges(r.x_range(), (origin + top)..=(origin + bottom))
}

fn section_item(s: Section, root: &View) -> Item<'static> {
    // Convene, Builds, Equipes e o overlay já existem; as outras seções ainda não.
    let available = matches!(s, Section::Convene | Section::Builds | Section::Teams | Section::Overlay);
    Item { icon: Icon::Glyph(s.icon()), text: s.title(), badge: (!available).then(|| "em breve".into()), target: View::Section(s), selected: *root == View::Section(s), current: false, available }
}

fn nav_item(ui: &mut egui::Ui, store: &Store, k: f32, it: &Item) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
    let p = ui.painter_at(rect);
    if hov > 0.0 && !it.selected {
        p.rect_filled(rect, R_CONTROL, with_alpha(ACTIVE, 0.7 * hov));
    }
    let color = if it.selected || it.current {
        STAR
    } else if it.available {
        mix(TEXT, STAR, hov)
    } else {
        mix(FAINT, MUTED, hov)
    };
    let ic = pos2(egui::lerp(rect.center().x..=(rect.left() + S3 + 8.0), k) + 2.0 * hov * k, rect.center().y);
    match &it.icon {
        Icon::Glyph(g) => {
            p.text(ic, Align2::CENTER_CENTER, *g, FontId::new(16.0, theme::icons()), if it.selected { STAR } else if it.available { mix(MUTED, STAR, hov) } else { mix(FAINT, MUTED, hov) });
        }
        Icon::Avatar(icon, tint) => {
            let ar = Rect::from_center_size(ic, Vec2::splat(20.0));
            views::avatar(ui, store, ar, *icon, if it.current { SKY } else { with_alpha(*tint, 0.6 + 0.4 * hov) });
        }
    }
    if k > 0.05 {
        let la = la(ui.ctx());
        let p = ui.painter_at(rect.shrink2(vec2(2.0, 0.0)));
        let mut text_right = rect.right() - S2;
        if let Some(b) = &it.badge {
            let r = p.text(pos2(rect.right() - S2, rect.center().y), Align2::RIGHT_CENTER, b, FontId::monospace(FS_LABEL), with_alpha(FAINT, la));
            text_right = r.left() - S2;
        }
        // O rótulo não passa por baixo do badge.
        let lx = ic.x + 18.0;
        // Rótulo de uma linha, com "…" se não couber antes do badge.
        views::text_elided(&ui.painter_at(rect), pos2(lx, rect.center().y - 8.0), it.text, FontId::proportional(FS_CONTROL), with_alpha(color, la), text_right - lx);
        if it.current {
            p.circle_filled(pos2(rect.right() - S2 - 2.0, rect.center().y), 2.5, with_alpha(SKY, la));
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !it.available {
        views::rich_tip(resp, Some("Sem fonte"), it.text, "Nenhuma fonte sincronizada traz esta seção nesta versão.", None)
    } else if k < 0.5 {
        // Barra recolhida: o tooltip faz o papel do rótulo.
        views::action_tip(resp, it.text, None)
    } else {
        resp
    }
}

/// Grupo recolhível. Com a barra recolhida, vira só um divisor e mostra sempre os itens.
fn group(ui: &mut egui::Ui, k: f32, title: &str, count: Option<usize>, closed: &mut BTreeSet<String>, body: impl FnOnce(&mut egui::Ui)) {
    let id = Id::unique(("sidebar_group", title));
    if k < 0.5 {
        ui.add_space(S1);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
        ui.painter().line_segment([pos2(r.left() + 10.0, r.center().y), pos2(r.right() - 10.0, r.center().y)], Stroke::new(1.0, LINE_STRONG));
        body(ui);
        return;
    }
    let open = !closed.contains(title);
    ui.add_space(S2);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    state.set_open(open);
    let openness = state.openness(ui.ctx());
    let p = ui.painter_at(r);
    let label = title.to_uppercase();
    let la = la(ui.ctx());
    let g = p.text(pos2(r.left() + S2, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), with_alpha(mix(FAINT, TEXT, hov), la));
    if let Some(c) = count {
        p.text(pos2(g.right() + S2, r.center().y), Align2::LEFT_CENTER, c.to_string(), FontId::monospace(FS_LABEL - 1.0), with_alpha(FAINT, la));
    }
    views::chevron(&p, pos2(r.right() - S3, r.center().y), openness, with_alpha(mix(FAINT, STAR, hov), la * (0.4 + 0.6 * hov.max(1.0 - openness))));
    if resp.clicked() {
        if open {
            closed.insert(title.to_string());
        } else {
            closed.remove(title);
        }
        state.set_open(!open);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    state.show_body_unindented(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        body(ui);
    });
    state.store(ui.ctx());
}

fn arc(center: egui::Pos2, r: f32, from: f32, sweep: f32, stroke: Stroke) -> Shape {
    let n = ((sweep.abs() / std::f32::consts::TAU) * 48.0).ceil().max(2.0) as usize;
    let pts = (0..=n).map(|i| {
        let a = from + sweep * i as f32 / n as f32;
        center + vec2(a.cos(), a.sin()) * r
    });
    Shape::line(pts.collect(), stroke)
}

fn sync_footer(ui: &mut egui::Ui, k: f32, store: &Store, st: &SyncStatus, actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
    let p = ui.painter_at(rect.expand(2.0));
    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let c = pos2(egui::lerp(rect.center().x..=(rect.left() + S3 + 10.0), k), rect.center().y);
    let r = 10.0;
    let quarter = -std::f32::consts::FRAC_PI_2;
    let last = store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
    let (title, detail, color) = if st.running {
        ui.ctx().request_repaint();
        p.circle_stroke(c, r, Stroke::new(2.0, LINE_STRONG));
        if st.total > 0 {
            let frac = st.done as f32 / st.total as f32;
            p.add(arc(c, r, quarter, std::f32::consts::TAU * frac, Stroke::new(2.0, SKY)));
        } else {
            let t = ui.input(|i| i.time) as f32;
            p.add(arc(c, r, t * 5.0, 1.6, Stroke::new(2.0, SKY)));
        }
        let detail = match st.stage {
            Some(tethys_sync::Stage::Assets) if st.total > 0 => format!("Assets {}/{}", st.done, st.total),
            Some(tethys_sync::Stage::Writing) => "Gravando…".into(),
            _ if st.fetched_files > 0 => format!("{} ({})", st.source.as_deref().unwrap_or("Fontes"), st.fetched_files),
            _ => "Consultando fontes…".into(),
        };
        ("Sincronizando", detail, SKY)
    } else if st.last_error.is_some() {
        p.circle_stroke(c, r, Stroke::new(2.0, LAMENT));
        p.text(c, Align2::CENTER_CENTER, "!", FontId::new(FS_LABEL, theme::strong()), LAMENT);
        ("Falha no sync", "Clique para tentar de novo".to_string(), LAMENT)
    } else if let Some(sum) = last {
        p.circle_stroke(c, r, Stroke::new(2.0, with_alpha(CALM, 0.7)));
        theme::paint_icon(&p, c, theme::icon::CHECK, 12.0, CALM);
        ("Sincronizado", views::ago(sum.synced_at_unix), CALM)
    } else {
        p.circle_stroke(c, r, Stroke::new(2.0, SIGNAL));
        ("Biblioteca vazia", "Clique para sincronizar".to_string(), SIGNAL)
    };
    if k > 0.05 {
        let p = ui.painter_at(rect.shrink(2.0));
        let la = la(ui.ctx());
        p.text(pos2(c.x + r + S3, rect.center().y - 7.0), Align2::LEFT_CENTER, title, FontId::proportional(FS_CONTROL), with_alpha(mix(TEXT, color, 0.3), la));
        p.text(pos2(c.x + r + S3, rect.center().y + 9.0), Align2::LEFT_CENTER, detail.clone(), FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, la));
    }
    if !st.running && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = if st.running {
        views::rich_tip(resp, Some("Sincronização"), title, &detail, None)
    } else {
        views::action_tip(resp, "Sincronizar agora", Some("Ctrl+Shift+S"))
    };
    if resp.clicked() && !st.running {
        actions.push(Action::Sync { force_assets: false });
    }
}

/// Rodapé com a atualização: o mesmo anel do sync, agora com o download (e a seta quando pronta).
/// Pronta, o card inteiro é o botão de reiniciar; baixando, leva a Configurações → Atualizações.
fn update_footer(ui: &mut egui::Ui, k: f32, u: &crate::updater::Footer, actions: &mut Vec<Action>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
    let ready = u.progress.is_none();
    let p = ui.painter_at(rect.expand(2.0));
    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov));
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, if ready { with_alpha(STAR, 0.35 + 0.3 * hov) } else { LINE }), egui::StrokeKind::Inside);
    let c = pos2(egui::lerp(rect.center().x..=(rect.left() + S3 + 10.0), k), rect.center().y);
    let r = 10.0;
    let quarter = -std::f32::consts::FRAC_PI_2;
    let (title, detail) = match u.progress {
        Some(f) => {
            p.circle_stroke(c, r, Stroke::new(2.0, LINE_STRONG));
            p.add(arc(c, r, quarter, std::f32::consts::TAU * f.max(0.02), Stroke::new(2.0, SKY)));
            (format!("Baixando a {}", u.version), format!("{:.0}% · siga usando o app", f * 100.0))
        }
        None => {
            p.circle_filled(c, r + 1.0, with_alpha(STAR, 0.16 + 0.1 * hov));
            p.circle_stroke(c, r, Stroke::new(2.0, STAR));
            // Seta para cima desenhada (a fonte não garante o glifo).
            let s = Stroke::new(1.6, STAR);
            p.line_segment([c + vec2(0.0, 4.5), c + vec2(0.0, -4.5)], s);
            p.line_segment([c + vec2(-3.5, -1.0), c + vec2(0.0, -4.5)], s);
            p.line_segment([c + vec2(3.5, -1.0), c + vec2(0.0, -4.5)], s);
            (format!("Versão {} pronta", u.version), "Clique para reiniciar".to_string())
        }
    };
    if k > 0.05 {
        let p = ui.painter_at(rect.shrink(2.0));
        let la = la(ui.ctx());
        p.text(pos2(c.x + r + S3, rect.center().y - 7.0), Align2::LEFT_CENTER, &title, FontId::proportional(FS_CONTROL), with_alpha(if ready { STAR } else { mix(TEXT, SKY, 0.3) }, la));
        p.text(pos2(c.x + r + S3, rect.center().y + 9.0), Align2::LEFT_CENTER, &detail, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, la));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = if ready {
        views::rich_tip(resp, Some("Atualização"), &title, "Fecha e abre de novo na mesma tela, em cerca de um segundo. Sua conta é copiada antes.", None)
    } else {
        views::rich_tip(resp, Some("Atualização"), &title, "O download segue em segundo plano. Clique para ver em Configurações.", None)
    };
    if resp.clicked() {
        actions.push(if ready { Action::ApplyUpdate } else { Action::Go(View::Settings) });
    }
}

/// Prévia de um Resonator de Favoritos/Recentes: abre à direita da barra depois de 300 ms de hover,
/// com retrato, ★, elemento, arma e as três primeiras funções — tudo da biblioteca sincronizada.
fn peek(ctx: &egui::Context, store: &Store, hover: Option<(u32, Rect)>, x: f32, now: f64) {
    let key = Id::unique("sidebar_peek");
    let Some((id, item)) = hover else {
        ctx.data_mut(|d| d.remove::<(u32, f64)>(key));
        return;
    };
    let (seen, t0) = ctx.data(|d| d.get_temp::<(u32, f64)>(key)).unwrap_or((0, now));
    let t0 = if seen == id { t0 } else { now };
    ctx.data_mut(|d| d.insert_temp(key, (id, t0)));
    let wait = 0.3 - (now - t0);
    if wait > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        return;
    }
    let Some(lib) = store.library.as_ref() else {
        return;
    };
    let Some(r) = lib.resonator(id) else {
        return;
    };
    let d = store.detail(id);
    let tint = element_color(&views::element_key(lib, r));
    const PEEK_W: f32 = 236.0;
    // Abre a partir do item: cresce de 96% para 100% ancorada na borda esquerda, com fade
    // (160 ms, ease-out). Reduzido: só o fade.
    let k = ease_out(((now - t0 - 0.3) / 0.16).clamp(0.0, 1.0) as f32);
    if k < 1.0 {
        ctx.request_repaint();
    }
    let area_id = Id::unique(("sidebar_peek_area", id));
    let scale = if theme::reduced(ctx) { 1.0 } else { 0.96 + 0.04 * k };
    let anchor = egui::Vec2::new(x + S2, item.center().y);
    let tf = egui::emath::TSTransform::from_translation(anchor) * egui::emath::TSTransform::from_scaling(scale) * egui::emath::TSTransform::from_translation(-anchor);
    ctx.set_transform_layer(egui::LayerId::new(egui::Order::Foreground, area_id), tf);
    egui::Area::new(area_id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(x + S2, item.top() - S2))
        .constrain(true)
        .interactable(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(k);
            ui.set_max_width(PEEK_W + 2.0 * S3);
            egui::Frame::popup(ui.style()).fill(PANEL).stroke(Stroke::new(1.0, with_alpha(tint, 0.45))).inner_margin(S3 as i8).show(ui, |ui| {
                ui.set_width(PEEK_W);
                ui.horizontal(|ui| {
                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    let face = d.as_ref().and_then(|d| d.art.portrait.clone()).or(r.icon.clone());
                    views::avatar(ui, store, ar, face.as_deref(), tint);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new(views::loc(&r.name)).strong().color(STAR).size(FS_BODY));
                        ui.label(RichText::new("★".repeat(r.rarity as usize)).color(theme::rarity_color(r.rarity)).size(FS_LABEL));
                    });
                });
                ui.add_space(S2);
                ui.horizontal(|ui| {
                    if let Some(e) = views::element(lib, r.element_id) {
                        views::small_icon(ui, store, e.icon.as_deref(), 14.0);
                        ui.label(RichText::new(views::loc(&e.name)).color(tint).size(FS_LABEL));
                    }
                    if let Some(w) = views::weapon(lib, r.weapon_type_id) {
                        ui.label(RichText::new("·").color(FAINT));
                        views::small_icon(ui, store, w.icon.as_deref(), 14.0);
                        ui.label(RichText::new(views::loc(&w.name)).color(TEXT).size(FS_LABEL));
                    }
                });
                if let Some(d) = &d {
                    if !d.tags.is_empty() {
                        ui.add_space(S2);
                        // Pílulas de uma linha cada, distribuídas em linhas pela largura fixa do cartão
                        // (o rótulo nunca quebra letra a letra).
                        let font = egui::FontId::proportional(FS_LABEL);
                        let pills: Vec<(std::sync::Arc<egui::Galley>, Color32)> = d
                            .tags
                            .iter()
                            .take(3)
                            .map(|t| {
                                let c = t.color.as_deref().and_then(theme::hex_color).unwrap_or(MUTED);
                                let mut job = egui::text::LayoutJob::simple_singleline(t.name.clone(), font.clone(), mix(c, STAR, 0.25));
                                job.wrap = egui::text::TextWrapping { max_width: PEEK_W - 16.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                                (ui.painter().layout_job(job), c)
                            })
                            .collect();
                        let ph = 20.0;
                        let mut rows: Vec<Vec<usize>> = vec![vec![]];
                        let mut lw = 0.0;
                        for (i, (g, _)) in pills.iter().enumerate() {
                            let w = g.size().x + 16.0;
                            if lw > 0.0 && lw + S1 + w > PEEK_W {
                                rows.push(vec![]);
                                lw = 0.0;
                            }
                            lw += if lw > 0.0 { S1 } else { 0.0 } + w;
                            rows.last_mut().unwrap().push(i);
                        }
                        let (area, _) = ui.allocate_exact_size(vec2(PEEK_W, rows.len() as f32 * (ph + S1) - S1), Sense::hover());
                        let p = ui.painter();
                        for (ri, row) in rows.iter().enumerate() {
                            let mut px = area.left();
                            let py = area.top() + ri as f32 * (ph + S1);
                            for &i in row {
                                let (g, c) = &pills[i];
                                let pr = Rect::from_min_size(pos2(px, py), vec2(g.size().x + 16.0, ph));
                                p.rect(pr, 10, with_alpha(*c, 0.10), Stroke::new(1.0, with_alpha(*c, 0.4)), egui::StrokeKind::Inside);
                                p.galley(pos2(pr.left() + 8.0, pr.center().y - g.size().y / 2.0), g.clone(), STAR);
                                px = pr.right() + S1;
                            }
                        }
                    }
                }
            });
        });
}

const ROW_H: f32 = 24.0;
const TOC_ROWS: usize = 3;

fn head_h(p: f32) -> f32 {
    (20.0 + 24.0 * p).max(20.0) + 10.0
}

fn toc_h(p: f32) -> f32 {
    let q = ((p - 0.35) / 0.65).clamp(0.0, 1.0);
    (TOC_ROWS as f32 * ROW_H + 8.0) * (q * q * (3.0 - 2.0 * q))
}

/// Altura total do bloco "Aberto agora" (rótulo + card), para reservar o espaço.
fn dock_height(k: f32, p: f32) -> f32 {
    if k < 0.5 {
        20.0 + 12.0 * p + 14.0 + S2
    } else {
        22.0 + head_h(p) + toc_h(p) + S2
    }
}

const SKY_MAP_H: f32 = 136.0;
/// Rótulo "Observatório" no alto do card.
const SKY_HEAD_H: f32 = 24.0;
/// Foco, camadas e margens do card (tudo menos o mapa).
/// Derivada das camadas (nunca um número solto): uma camada nova cresce o card em vez de cortar.
const SKY_BASE_H: f32 = 8.0 + 6.0 + 36.0 + 30.0 + (CHIP_ROWS as f32 - 1.0) * 28.0 + (views::sky::N_LAYERS - views::sky::SKY_LAYERS) as f32 * 24.0 + 8.0;
/// Linhas de chips de camada no Observatório (nomes inteiros, sem reticências).
const CHIP_ROWS: usize = 4;
/// Largura do Observatório flutuante.
const OBS_W: f32 = 264.0;
/// Botão "Menu" acima do Observatório.
const OBS_BTN_H: f32 = 34.0;
/// Retângulo (temp) ocupado pelo Observatório e pelo botão: o céu não aceita gestos por baixo
/// dele e abre espaço à esquerda.
pub const OBS_RECT: &str = "sky_observatory_rect";

/// No Céu do Tethys a barra lateral não existe: o céu ocupa a janela e o Observatório flutua no
/// canto de baixo à esquerda. Logo acima dele, o botão "Menu" abre a barra por cima do mapa (para
/// ir a outro lugar) e, ao lado, o estado da sincronização. Devolve `true` quando o botão foi
/// clicado.
/// Lugar de repouso do Observatório e do botão Menu (menu fechado). Publica o retângulo para o
/// céu abrir espaço; `None` sem céu publicado.
pub fn observatory_rects(ctx: &egui::Context, area: Rect) -> Option<(Rect, Rect)> {
    if views::sky::card(ctx).is_none() {
        ctx.data_mut(|d| d.remove::<Rect>(Id::unique(OBS_RECT)));
        return None;
    }
    let card_h = SKY_HEAD_H + SKY_MAP_H + SKY_BASE_H;
    let x = area.left() + S4;
    let card = Rect::from_min_size(pos2(x, area.bottom() - S4 - card_h), vec2(OBS_W, card_h));
    let btn = Rect::from_min_size(pos2(x, card.top() - S2 - OBS_BTN_H), vec2(96.0, OBS_BTN_H));
    ctx.data_mut(|d| d.insert_temp(Id::unique(OBS_RECT), card.union(btn)));
    Some((card, btn))
}

/// No Céu do Tethys a barra lateral não existe: o céu ocupa a janela e o Observatório flutua no
/// canto de baixo à esquerda. Logo acima dele, o botão "Menu" abre a barra por cima do mapa (para
/// ir a outro lugar) e, ao lado, o estado da sincronização.
///
/// Os dois andam juntos com o menu (`k` = abertura, 0–1): a coluna abre e o menu sobe de baixo; o
/// Observatório voa num arco até o lugar do "Aberto agora" da barra; o botão desce `push` px
/// para o canto e vira "Fechar" (as três linhas giram e viram um ×) e a sincronização se recolhe
/// (o rodapé da barra mostra o estado). Devolve `true` quando o botão foi clicado.
#[allow(clippy::too_many_arguments)]
pub fn observatory(ui: &mut egui::Ui, store: &Store, sync: &SyncStatus, card: Rect, btn: Rect, k: f32, push: f32, acts: &mut Vec<Action>) -> bool {
    let ctx = ui.ctx().clone();
    let Some(c) = views::sky::card(&ctx) else { return false };
    // O botão vira "Fechar" e pousa na barra, ao lado do título do Observatório; o card voa
    // para dentro dela (abaixo).
    let kb = ease_out(k);
    let btn = menu_btn_rect(&ctx, btn, k, push);
    let glass = with_alpha(theme::hex_color("#0C0C0E").unwrap_or(SHELL), 0.92);
    let p = ui.painter().clone();
    p.add(egui::epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: with_alpha(Color32::BLACK, 0.45) }.as_shape(btn, R_PANEL));
    // --- botão Menu ⇄ Fechar ---
    let resp = ui.interact(btn, Id::unique("sky_menu_btn"), Sense::click());
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
    p.rect(btn, R_PANEL, mix(glass, CONTROL, hov.max(k * 0.6)), Stroke::new(1.0, mix(LINE, with_alpha(views::sky::SYN, 0.6), k.max(hov * 0.4))), egui::StrokeKind::Inside);
    let ic = mix(MUTED, STAR, hov.max(k));
    // Estreito (só o ×): o ícone vai para o meio e o texto some.
    let narrow = ((84.0 - btn.width()) / 24.0).clamp(0.0, 1.0);
    let ix = egui::lerp((btn.left() + 20.0)..=btn.center().x, narrow);
    let cy = btn.center().y;
    // Três linhas → ×: a do meio some, as de fora giram 45° em sentidos opostos.
    let ang = kb * std::f32::consts::FRAC_PI_4;
    for (dy, s) in [(-4.5, 1.0), (4.5, -1.0)] {
        let cpt = pos2(ix, cy + dy * (1.0 - kb));
        let d = vec2(ang.cos(), s * ang.sin()) * 6.0;
        p.line_segment([cpt - d, cpt + d], Stroke::new(1.5, ic));
    }
    p.line_segment([pos2(ix - 6.0 * (1.0 - kb), cy), pos2(ix + 6.0 * (1.0 - kb), cy)], Stroke::new(1.5, with_alpha(ic, 1.0 - kb)));
    let (label, la_) = if k < 0.5 { ("Menu", 1.0 - k * 2.0) } else { ("Fechar", k * 2.0 - 1.0) };
    if narrow < 1.0 {
        p.with_clip_rect(btn.shrink(2.0)).text(pos2(ix + 14.0, cy), Align2::LEFT_CENTER, label, FontId::new(FS_CONTROL, theme::strong()), with_alpha(ic, la_.max(0.15) * (1.0 - narrow)));
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let open = k > 0.5;
    if views::action_tip(resp, if open { "Fechar o menu" } else { "Abrir o menu por cima do mapa" }, Some("Ctrl+B")).clicked() {
        return_click(&ctx);
    }
    // --- sincronização: ao lado do botão; recolhe para dentro dele com o menu aberto (o rodapé
    // da barra já mostra o estado) ---
    if k < 0.98 {
        let w = 86.0 * (1.0 - kb);
        let chip = Rect::from_min_size(pos2(btn.right() + S2 * (1.0 - kb), cy - 11.0), vec2(w.max(22.0), 22.0));
        ui.scope(|ui| {
            ui.multiply_opacity(1.0 - kb);
            ui.painter().rect_filled(chip, 11.0, glass);
            if w > 40.0 {
                sync_chip(ui, chip, store, sync, acts);
            }
        });
    }
    // --- card: no canto do céu; com o menu, voa até o lugar do "Aberto agora" da barra ---
    // 0–0,15: o conteúdo do card apaga; 0,08–0,82: um card de vidro com o mini-mapa vivo sobe
    // num arco até a barra, encolhendo, com um rastro de faíscas; 0,8–1: pousa (onda no contorno)
    // e o conteúdo do card da barra acende. Fechando, o mesmo caminho de volta.
    let full_a = 1.0 - (k / 0.15).clamp(0.0, 1.0);
    if full_a > 0.0 {
        ui.scope(|ui| {
            ui.multiply_opacity(full_a);
            ui.painter().add(egui::epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: with_alpha(Color32::BLACK, 0.45) }.as_shape(card, R_PANEL));
            ui.painter().rect(card, R_PANEL, glass, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
            sky_card(ui, store, &c, card, acts);
        });
    }
    let dock = (k > 0.0).then(|| ctx.data(|d| d.get_temp::<Rect>(Id::unique(OBS_DOCK)))).flatten();
    let ghost_a = (k / 0.08).min(1.0) * (1.0 - ((k - 0.86) / 0.14).clamp(0.0, 1.0));
    if let Some(dc) = dock.filter(|_| ghost_a > 0.0 && k < 1.0) {
        let (dcard, dmr) = dock_rects(dc);
        let rest_mr = Rect::from_min_size(card.min + vec2(8.0, SKY_HEAD_H + 8.0), vec2(card.width() - 16.0, SKY_MAP_H));
        let lerp_r = |a: Rect, b: Rect, t: f32| Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t));
        let path_t = |k: f32| ease_in_out(((k - 0.08) / 0.74).clamp(0.0, 1.0));
        let lift = |t: f32| (std::f32::consts::PI * t).sin() * 56.0;
        let t = path_t(k);
        // Rastro: faíscas que ficam para trás no arco.
        for j in 1..=7 {
            let tj = path_t(k - j as f32 * 0.035);
            if tj <= 0.0 || tj >= t {
                continue;
            }
            let q = card.center().lerp(dcard.center(), tj) - vec2(0.0, lift(tj));
            let f = 1.0 - j as f32 / 8.0;
            p.circle_filled(q, 2.2 * f + 0.6, with_alpha(if j % 2 == 0 { STAR } else { views::sky::SYN }, ghost_a * f * (std::f32::consts::PI * t).sin()));
        }
        let g = lerp_r(card, dcard, t).translate(vec2(0.0, -lift(t)));
        let gm = lerp_r(rest_mr, dmr, t).translate(vec2(0.0, -lift(t)));
        ui.scope(|ui| {
            ui.multiply_opacity(ghost_a);
            let p = ui.painter();
            p.add(egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: with_alpha(Color32::BLACK, 0.5) }.as_shape(g, R_PANEL));
            p.rect(g, R_PANEL, glass, Stroke::new(1.0, mix(LINE, with_alpha(views::sky::SYN, 0.8), (t * (1.0 - t) * 4.0).min(1.0))), egui::StrokeKind::Inside);
            minimap(ui, &c, gm, false);
        });
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.remove_temp::<bool>(Id::unique("sky_menu_click"))).unwrap_or(false)
}

/// Onde está o botão Menu/Fechar com o menu em `k`: do lugar de repouso (acima do Observatório)
/// até a linha do título "Observatório" na barra, à direita (sem a barra publicada ainda, desce
/// `drop` px para o canto).
pub fn menu_btn_rect(ctx: &egui::Context, btn: Rect, k: f32, drop: f32) -> Rect {
    let kb = ease_in_out(k);
    match ctx.data(|d| d.get_temp::<Rect>(Id::unique(OBS_DOCK))).filter(|_| k > 0.0) {
        Some(dc) => {
            // Cabe à direita do título "Observatório" (~84 px). Se "✕ Fechar" inteiro não cabe, o
            // botão vira um quadrado só com o × (nunca corta o texto nem cobre o título).
            let bw = if dc.width() - 92.0 >= 88.0 { 88.0 } else { 26.0 };
            let to = Rect::from_min_size(pos2(dc.right() - bw, dc.top() - 26.0), vec2(bw, 24.0));
            Rect::from_min_max(btn.min.lerp(to.min, kb), btn.max.lerp(to.max, kb))
        }
        None => btn.translate(vec2(0.0, drop * kb)),
    }
}

fn return_click(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("sky_menu_click"), true));
}

/// "Observatório": mini-mapa vivo (estrelas, as acesas pela estrela em foco e o retângulo do que
/// a tela mostra; clique ou arraste move a câmera, duplo clique enquadra), a estrela em foco e as
/// camadas como um índice que liga e desliga cada uma.
/// Abertura do menu do Céu neste quadro (0–1), publicada pelo shell.
pub const MENU_K: &str = "sky_menu_kv";
/// Entrada da barra fixa ao sair do Céu (0–1), publicada pelo shell.
pub const ENTER_K: &str = "sidebar_enter_k";
/// Onde o Observatório pousa na barra (card e mini-mapa), publicado por `obs_dock`.
const OBS_DOCK: &str = "sky_obs_dock";
const OBS_DOCK_CARD: f32 = 92.0;
const OBS_DOCK_H: f32 = S2 + 22.0 + OBS_DOCK_CARD;

/// Largura mínima por ponto de camada (abaixo disso os pontos se encostam).
const DOCK_DOT: f32 = 14.0;

/// Se os pontos das camadas não cabem ao lado do mini-mapa, vão para uma linha própria embaixo,
/// na largura do card.
fn dock_compact(card: Rect) -> bool {
    let mw = (card.width() * 0.5).min(112.0);
    card.width() - 26.0 - mw < DOCK_DOT * views::sky::N_LAYERS as f32
}

fn dock_rects(card: Rect) -> (Rect, Rect) {
    // Em barra estreita o mini-mapa encolhe e sobra lugar para o texto ao lado.
    let mw = (card.width() * 0.5).min(112.0);
    let mh = card.height() - 16.0 - if dock_compact(card) { 20.0 } else { 0.0 };
    (card, Rect::from_min_size(card.min + vec2(8.0, 8.0), vec2(mw, mh)))
}

/// Observatório pousado na barra aberta por cima do Céu, no formato do "Aberto agora": mini-mapa
/// à esquerda, estrela em foco e as camadas como pontos que ligam/desligam. O conteúdo acende só
/// depois que o card voador chega (e apaga antes de ele sair de volta).
fn obs_dock(ui: &mut egui::Ui, store: &Store, c: &views::sky::SkyCard, acts: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();
    let w = ui.available_width();
    let mk = ctx.data(|d| d.get_temp::<f32>(Id::unique(MENU_K))).unwrap_or(1.0);
    let a = ((mk - 0.82) / 0.18).clamp(0.0, 1.0);
    ui.add_space(S2);
    let (lr, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    ui.painter().text(pos2(lr.left() + S2, lr.center().y), Align2::LEFT_CENTER, "Observatório", FontId::proportional(FS_LABEL), with_alpha(FAINT, la(&ctx)));
    let (card, _) = ui.allocate_exact_size(vec2(w, OBS_DOCK_CARD), Sense::hover());
    let (_, mr) = dock_rects(card);
    ctx.data_mut(|d| d.insert_temp(Id::unique(OBS_DOCK), card));
    let lib = store.library.clone();
    let tint = c.focus.and_then(|id| lib.as_ref().and_then(|l| l.resonator(id).map(|r| element_color(&views::element_key(l, r))))).unwrap_or(views::sky::SYN);
    // Pouso: o contorno acende na cor do céu e uma onda sai do card.
    let land = ((mk - 0.80) / 0.20).clamp(0.0, 1.0);
    let p = ui.painter().clone();
    if a > 0.0 {
        p.rect(card, R_PANEL, with_alpha(mix(with_alpha(ACTIVE, 0.35), CONTROL, 0.6), a), Stroke::new(1.0, with_alpha(mix(LINE, with_alpha(tint, 0.7), 0.6), a)), egui::StrokeKind::Inside);
    }
    if land > 0.0 && land < 1.0 {
        p.rect_stroke(card.expand(10.0 * land), R_PANEL + 2, Stroke::new(1.5 * (1.0 - land), with_alpha(views::sky::SYN, 0.8 * (1.0 - land))), egui::StrokeKind::Outside);
    }
    if a <= 0.0 {
        return;
    }
    ui.scope(|ui| {
        ui.multiply_opacity(a);
        minimap(ui, c, mr, a > 0.9);
        let x = mr.right() + 10.0;
        let maxw = card.right() - 8.0 - x;
        let fr = Rect::from_min_max(pos2(x - 4.0, card.top() + 6.0), pos2(card.right() - 6.0, card.top() + 50.0));
        let fresp = ui.interact(fr, Id::unique("sky_dock_focus"), Sense::click());
        let p = ui.painter();
        match c.focus.and_then(|id| lib.as_ref().and_then(|l| l.resonator(id))) {
            Some(r) => {
                views::avatar(ui, store, Rect::from_min_size(pos2(x, card.top() + 10.0), Vec2::splat(22.0)), r.icon.as_deref(), tint);
                views::text_elided(p, pos2(x + 28.0, card.top() + 8.0), views::loc(&r.name), FontId::new(FS_LABEL + 1.0, theme::strong()), STAR, maxw - 28.0);
                views::text_elided(p, pos2(x + 28.0, card.top() + 24.0), c.why, FontId::proportional(FS_LABEL - 1.0), MUTED, maxw - 28.0);
                if fresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if views::action_tip(fresp, &format!("Abrir {}", views::loc(&r.name)), None).clicked() {
                    acts.push(Action::Go(View::Resonator(r.id)));
                }
            }
            None => {
                views::text_elided(p, pos2(x, card.top() + 12.0), "sem foco", FontId::proportional(FS_LABEL), FAINT, maxw);
            }
        }
        // Camadas: pontos que ligam/desligam (a cor cheia = ligada).
        let (dx, y, dw) = if dock_compact(card) { (card.left() + 8.0, card.bottom() - 13.0, card.width() - 16.0) } else { (x, card.bottom() - 18.0, maxw) };
        let step = (dw / views::sky::N_LAYERS as f32).min(20.0);
        for (i, l) in views::sky::Layer::ALL.iter().enumerate() {
            let q = pos2(dx + step * 0.5 + i as f32 * step, y);
            let hit = Rect::from_center_size(q, Vec2::splat(step.min(18.0)));
            let resp = ui.interact(hit, Id::unique(("sky_dock_layer", i)), Sense::click());
            let on = c.layers[i];
            let col = l.color();
            let p = ui.painter();
            if resp.hovered() {
                p.circle_filled(q, 8.0, with_alpha(STAR, 0.06));
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if on {
                p.circle_filled(q, 4.0, col);
            } else {
                p.circle_stroke(q, 3.5, Stroke::new(1.0, with_alpha(col, 0.6)));
            }
            if views::action_tip(resp, &format!("{} · {} ({})", l.label(), if on { "ligada" } else { "desligada" }, c.counts[i]), Some("clique alterna")).clicked() {
                views::sky::send(&ctx, views::sky::SkyCmd::Toggle(i));
            }
        }
    });
}

/// Mini-mapa do céu. Escala uniforme: o céu nunca deforma, fica centrado na altura que sobrar.
/// Interativo: clique ou arraste move a câmera, duplo clique enquadra.
fn minimap(ui: &mut egui::Ui, c: &views::sky::SkyCard, r: Rect, interactive: bool) {
    let ctx = ui.ctx().clone();
    let t = ctx.input(|i| i.time) as f32;
    let reduced = theme::reduced(&ctx);
    {
        let p = ui.painter_at(r);
        p.rect_filled(r, R_CONTROL, theme::hex_color("#05070E").unwrap_or(SHELL));
        let room = r.shrink(6.0);
        let a = c.aspect.max(0.2);
        let sz = if room.width() / room.height().max(1.0) > a { vec2(room.height() * a, room.height()) } else { vec2(room.width(), room.width() / a) };
        let inner = Rect::from_center_size(room.center(), sz);
        let map = |u: egui::Pos2| pos2(inner.left() + u.x.clamp(-0.05, 1.05) * inner.width(), inner.top() + u.y.clamp(-0.05, 1.05) * inner.height());
        // Ligações da estrela em foco (as mesmas do céu, finas).
        for (a, b, col) in &c.links {
            p.line_segment([map(*a), map(*b)], Stroke::new(1.0, with_alpha(*col, 0.45)));
        }
        for (u, col, lit) in &c.dots {
            let q = map(*u);
            if *lit {
                p.circle_filled(q, 4.0, with_alpha(*col, 0.25));
            }
            p.circle_filled(q, if *lit { 1.8 } else { 1.2 }, with_alpha(*col, if *lit { 1.0 } else { 0.5 }));
        }
        // O que a tela mostra agora.
        let v = Rect::from_min_max(map(c.view.min), map(c.view.max)).intersect(r.shrink(1.0));
        if v.width() < inner.width() - 2.0 || v.height() < inner.height() - 2.0 {
            p.rect_stroke(v, 3.0, Stroke::new(1.0, with_alpha(views::sky::SYN, 0.8)), egui::StrokeKind::Inside);
        }
        // Pulso de entrada do céu, espelhado: sai do mesmo lugar e na mesma cor.
        let (so, sc, sk) = c.sweep;
        if sk < 1.0 {
            let q = map(so);
            let rr = r.size().length() * (1.0 - (1.0 - sk).powi(3));
            p.circle_stroke(q, rr, Stroke::new(1.0, with_alpha(sc, 0.7 * (1.0 - sk))));
            p.circle_filled(q, 3.0 + 6.0 * sk, with_alpha(sc, 0.35 * (1.0 - sk)));
        }
        // Estrela em foco: anel que pulsa devagar.
        if let Some((u, col)) = c.focus_at {
            let q = map(u);
            let ph = if reduced { 0.5 } else { (t * 1.6).sin() * 0.5 + 0.5 };
            p.circle_stroke(q, 4.0 + 3.0 * ph, Stroke::new(1.0, with_alpha(col, 0.9 - 0.5 * ph)));
        }
        p.rect_stroke(r, R_CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
        if interactive {
            let resp = ui.interact(r, Id::unique("sky_minimap"), Sense::click_and_drag());
            if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
                let u = pos2((q.x - inner.left()) / inner.width(), (q.y - inner.top()) / inner.height());
                views::sky::send(&ctx, views::sky::SkyCmd::PanTo(u));
            }
            if resp.double_clicked() {
                views::sky::send(&ctx, views::sky::SkyCmd::Fit);
            }
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            views::action_tip(resp, "Clique ou arraste para mover a câmera", Some("duplo clique enquadra"));
        }
    }
}

fn sky_card(ui: &mut egui::Ui, store: &Store, c: &views::sky::SkyCard, outer: Rect, acts: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();
    let lib = store.library.clone();
    let la = 1.0;
    let map_h = SKY_MAP_H;
    let tint = c.focus.and_then(|id| lib.as_ref().and_then(|l| l.resonator(id).map(|r| element_color(&views::element_key(l, r))))).unwrap_or(views::sky::SYN);
    // A borda puxa de leve a cor da estrela em foco.
    ui.painter().rect_stroke(outer, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(tint, 0.6), 0.5)), egui::StrokeKind::Inside);
    ui.painter().text(pos2(outer.left() + 14.0, outer.top() + 17.0), Align2::LEFT_CENTER, "Observatório", FontId::proportional(FS_LABEL), FAINT);
    let card = Rect::from_min_max(pos2(outer.left(), outer.top() + SKY_HEAD_H), outer.max);
    let mr = Rect::from_min_size(card.min + vec2(8.0, 8.0), vec2(card.width() - 16.0, map_h));
    minimap(ui, c, mr, true);
    // Arranjo por cima do mapa.
    ui.painter_at(mr).text(pos2(mr.right() - 9.0, mr.top() + 8.0), Align2::RIGHT_TOP, c.mode, FontId::proportional(FS_LABEL - 1.0), with_alpha(views::sky::SYN, 0.9 * la));
    // Foco.
    let fr = Rect::from_min_size(pos2(card.left() + 8.0, mr.bottom() + 6.0), vec2(card.width() - 16.0, 36.0));
    let fresp = ui.interact(fr, Id::unique("sky_card_focus"), Sense::click());
    let fh = ctx.animate_bool_with_time(fresp.id, fresp.hovered(), motion::QUICK);
    let p = ui.painter();
    p.rect_filled(fr, R_CONTROL, with_alpha(STAR, 0.05 * fh));
    match c.focus.and_then(|id| lib.as_ref().and_then(|l| l.resonator(id))) {
        Some(r) => {
            views::avatar(ui, store, Rect::from_center_size(pos2(fr.left() + 16.0, fr.center().y), Vec2::splat(26.0)), r.icon.as_deref(), tint);
            views::text_elided(p, pos2(fr.left() + 36.0, fr.center().y - 15.0), views::loc(&r.name), FontId::new(FS_CONTROL, theme::strong()), STAR, fr.width() - 40.0);
            views::text_elided(p, pos2(fr.left() + 36.0, fr.center().y + 1.0), c.why, FontId::proportional(FS_LABEL - 1.0), MUTED, fr.width() - 40.0);
            if fresp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if views::action_tip(fresp, &format!("Abrir {}", views::loc(&r.name)), None).clicked() {
                acts.push(Action::Go(View::Resonator(r.id)));
            }
        }
        None => {
            p.text(pos2(fr.left() + 8.0, fr.center().y), Align2::LEFT_CENTER, "nenhuma estrela em foco", FontId::proportional(FS_LABEL), FAINT);
        }
    }
    // O que o céu desenha (Sinergia, Constelações, Céu vivo…): chips com o nome inteiro, em até
    // duas linhas (numa só eles viravam "Si…", "C…"). Cada linha estica até a borda.
    let row = Rect::from_min_size(pos2(card.left() + 8.0, fr.bottom() + 4.0), vec2(card.width() - 16.0, 24.0));
    let layers = &views::sky::Layer::ALL[..views::sky::SKY_LAYERS];
    let chip_font = FontId::proportional(FS_LABEL - 1.0);
    let need: Vec<f32> = layers.iter().map(|l| ui.painter().layout_no_wrap(l.label().to_owned(), chip_font.clone(), FAINT).size().x + 28.0).collect();
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut used = 0.0;
    for (i, n) in need.iter().enumerate() {
        let n_lines = lines.len();
        let cur = lines.last_mut().expect("uma linha");
        if !cur.is_empty() && used + 4.0 + n > row.width() && n_lines < CHIP_ROWS {
            lines.push(vec![i]);
            used = *n;
        } else {
            used += if cur.is_empty() { *n } else { 4.0 + n };
            cur.push(i);
        }
    }
    let mut chip_rects = vec![Rect::NOTHING; layers.len()];
    for (li, line) in lines.iter().enumerate() {
        let sum: f32 = line.iter().map(|&i| need[i]).sum();
        let k = (row.width() - 4.0 * (line.len() as f32 - 1.0)) / sum.max(1.0);
        let mut x = row.left();
        for &i in line {
            chip_rects[i] = Rect::from_min_size(pos2(x, row.top() + li as f32 * 28.0), vec2(need[i] * k, 24.0));
            x += need[i] * k + 4.0;
        }
    }
    let row = Rect::from_min_max(row.min, pos2(row.right(), row.top() + 24.0 + (CHIP_ROWS as f32 - 1.0) * 28.0));
    for (i, l) in layers.iter().enumerate() {
        let rr = chip_rects[i];
        let resp = ui.interact(rr, Id::unique(("sky_card_layer", i)), Sense::click());
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
        let on = ctx.animate_bool_with_time(resp.id.with("on"), c.layers[i], motion::QUICK);
        let col = l.color();
        let p = ui.painter();
        p.rect(rr, 12.0, mix(with_alpha(STAR, 0.04 * hov), with_alpha(col, 0.12), on), Stroke::new(1.0, mix(LINE, with_alpha(col, 0.35), on)), egui::StrokeKind::Inside);
        p.circle_filled(pos2(rr.left() + 11.0, rr.center().y), 3.0, mix(with_alpha(FAINT, 0.4), col, on));
        views::text_elided(p, pos2(rr.left() + 19.0, rr.center().y - 7.5), l.label(), FontId::proportional(FS_LABEL - 1.0), mix(FAINT, STAR, on.max(hov * 0.5)), rr.width() - 24.0);
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if views::action_tip(resp, &format!("{} {}", if c.layers[i] { "Desligar" } else { "Ligar" }, l.label()), None).clicked() {
            views::sky::send(&ctx, views::sky::SkyCmd::Toggle(i));
        }
    }
    // Relações da estrela em foco, como índice.
    let mut y = row.bottom() + 6.0;
    for (i, l) in views::sky::Layer::ALL.iter().enumerate().skip(views::sky::SKY_LAYERS) {
        let rr = Rect::from_min_size(pos2(card.left() + 8.0, y), vec2(card.width() - 16.0, 24.0));
        y += 24.0;
        let resp = ui.interact(rr, Id::unique(("sky_card_layer", i)), Sense::click());
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
        let on = ctx.animate_bool_with_time(resp.id.with("on"), c.layers[i], motion::QUICK);
        let col = l.color();
        let p = ui.painter();
        p.rect_filled(rr, R_CONTROL, with_alpha(STAR, 0.05 * hov));
        // Marcador vertical à esquerda (camada ligada), como o índice de seções do Resonator.
        p.line_segment([pos2(rr.left() + 2.0, rr.top() + 5.0), pos2(rr.left() + 2.0, rr.bottom() - 5.0)], Stroke::new(2.0, with_alpha(col, 0.9 * on)));
        p.circle_filled(pos2(rr.left() + 14.0, rr.center().y), 3.5, mix(with_alpha(FAINT, 0.4), col, on));
        p.text(pos2(rr.left() + 24.0, rr.center().y), Align2::LEFT_CENTER, l.label(), FontId::proportional(FS_LABEL + 1.0), mix(FAINT, STAR, on.max(hov * 0.5)));
        let n = c.counts[i];
        if n > 0 {
            p.text(pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, n.to_string(), FontId::monospace(FS_LABEL), mix(FAINT, col, on));
        }
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if views::action_tip(resp, &format!("{} a camada {}", if c.layers[i] { "Desligar" } else { "Ligar" }, l.label()), None).clicked() {
            views::sky::send(&ctx, views::sky::SkyCmd::Toggle(i));
        }
    }
}

/// Sincronização compacta (modo mapa, sem o rodapé): anel de estado + "há 4 h"; clique sincroniza.
fn sync_chip(ui: &mut egui::Ui, rect: Rect, store: &Store, st: &SyncStatus, acts: &mut Vec<Action>) {
    let resp = ui.interact(rect, Id::unique("sky_sync_chip"), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
    let p = ui.painter_at(rect.expand(1.0));
    p.rect(rect, 11.0, with_alpha(CONTROL, 0.4 + 0.5 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    let c = pos2(rect.left() + 12.0, rect.center().y);
    let last = store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
    let (title, detail, color) = if st.running {
        ui.ctx().request_repaint();
        let t = ui.input(|i| i.time) as f32;
        p.circle_stroke(c, 6.0, Stroke::new(1.5, LINE_STRONG));
        let sweep = if st.total > 0 { std::f32::consts::TAU * st.done as f32 / st.total as f32 } else { 1.6 };
        let start = if st.total > 0 { -std::f32::consts::FRAC_PI_2 } else { t * 5.0 };
        p.add(arc(c, 6.0, start, sweep, Stroke::new(1.5, SKY)));
        let label = match st.stage {
            Some(tethys_sync::Stage::Assets) if st.total > 0 => format!("{}/{}", st.done, st.total),
            Some(tethys_sync::Stage::Writing) => "grav.".to_string(),
            _ if st.fetched_files > 0 => format!("{} arq.", st.fetched_files),
            _ => "…".to_string(),
        };
        ("Sincronizando", label, SKY)
    } else if st.last_error.is_some() {
        p.circle_stroke(c, 6.0, Stroke::new(1.5, LAMENT));
        p.text(c, Align2::CENTER_CENTER, "!", FontId::new(FS_LABEL - 1.0, theme::strong()), LAMENT);
        ("Falha no sync", "erro".to_string(), LAMENT)
    } else if let Some(sum) = last {
        p.circle_stroke(c, 6.0, Stroke::new(1.5, with_alpha(CALM, 0.7)));
        theme::paint_icon(&p, c, theme::icon::CHECK, 8.0, CALM);
        ("Sincronizado", views::ago(sum.synced_at_unix), CALM)
    } else {
        p.circle_stroke(c, 6.0, Stroke::new(1.5, SIGNAL));
        ("Biblioteca vazia", "vazia".to_string(), SIGNAL)
    };
    views::text_elided(&p, pos2(c.x + 10.0, rect.center().y - 7.0), &detail, FontId::proportional(FS_LABEL - 1.0), mix(MUTED, color, 0.4), rect.right() - c.x - 14.0);
    if !st.running && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = views::rich_tip(resp, Some("Sincronização"), title, &detail, (!st.running).then_some("Clique para sincronizar agora (Ctrl+Shift+S)"));
    if resp.clicked() && !st.running {
        acts.push(Action::Sync { force_assets: false });
    }
}

const OPEN_H: f32 = 58.0;

fn open_height(k: f32) -> f32 {
    if k < 0.5 {
        36.0 + 14.0 + S2
    } else {
        22.0 + OPEN_H + S2
    }
}

/// "Aberto agora" de arma/Echo: miniatura, nome, apoio e barra de leitura. A borda ganha a cor da
/// página conforme o hero sai da tela; clicar volta ao topo com rolagem suave.
fn open_card(ui: &mut egui::Ui, store: &Store, k: f32, o: &OpenNow) {
    let p = o.p;
    let w = ui.available_width();
    let top_id = Id::unique(views::OPEN_TOP);
    ui.add_space(S2);
    // O ícone do topo da página pousa aqui (`motion::dock_icon`); enquanto ele chega, a
    // miniatura própria some (nunca há dois ícones).
    let arrive = flight_q(p);
    let own_a = 1.0 - arrive * arrive * (3.0 - 2.0 * arrive);
    let paint_icon = |ui: &egui::Ui, r: Rect| {
        let pr = ui.painter();
        pr.rect_filled(r, R_CONTROL, SHELL);
        // Mesmo fundo dos cards da página (degradê da cor da raridade/elemento), cantos do quadro.
        theme::gradient_rounded(pr, r, R_CONTROL, with_alpha(o.tint, 0.04), with_alpha(o.tint, 0.30), false);
        theme::glow(pr, r.center(), r.size() * 0.6, with_alpha(o.tint, 0.22));
        let slot = r.shrink(r.width() * 0.10);
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique(motion::OPEN_SLOT), slot));
        if let Some(i) = o.icon.as_ref().filter(|_| own_a > 0.01) {
            views::paint_object(ui, &store.asset_uri(i), slot, with_alpha(Color32::WHITE, own_a));
        }
        pr.rect_stroke(r, R_CONTROL, Stroke::new(1.0, with_alpha(o.tint, 0.3 + 0.5 * p)), egui::StrokeKind::Inside);
    };
    if k < 0.5 {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 36.0 + 14.0), Sense::click());
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(30.0));
        paint_icon(ui, ir);
        let pr = ui.painter();
        let y = ir.bottom() + 5.0;
        pr.line_segment([pos2(ir.left(), y), pos2(ir.right(), y)], Stroke::new(2.0, LINE_STRONG));
        pr.line_segment([pos2(ir.left(), y), pos2(ir.left() + ir.width() * o.read, y)], Stroke::new(2.0, o.tint));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if views::action_tip(resp, &format!("Voltar ao topo de {}", o.title), None).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(top_id, true));
        }
        return;
    }
    let (lr, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    ui.painter().text(pos2(lr.left() + S2, lr.center().y), Align2::LEFT_CENTER, "Aberto agora", FontId::proportional(FS_LABEL), with_alpha(FAINT, la(ui.ctx())));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, OPEN_H), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && p > 0.01, motion::QUICK);
    ui.ctx().data_mut(|d| d.insert_temp(Id::unique(motion::OPEN_HOVER), hov));
    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(rect, R_PANEL, mix(with_alpha(ACTIVE, 0.35), CONTROL, p));
    painter.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(o.tint, 0.7), p)), egui::StrokeKind::Inside);
    if hov > 0.0 {
        painter.rect_filled(rect, R_PANEL, with_alpha(STAR, 0.04 * hov));
    }
    // Miniatura na altura toda do card (menos o respiro), alinhada ao centro vertical.
    let side = OPEN_H - 2.0 * S2;
    let ir = Rect::from_min_size(pos2(rect.left() + S2, rect.center().y - side / 2.0), Vec2::splat(side));
    paint_icon(ui, ir);
    // Leitura da página: anel em volta do "↑" à direita (o mesmo botão que volta ao topo).
    // Nada de barra na base do card (era um filete que cortava os cantos).
    let rc = pos2(rect.right() - S3 - 9.0, rect.center().y);
    let rr = 10.0;
    painter.circle_stroke(rc, rr, Stroke::new(2.0, with_alpha(LINE_STRONG, 0.9)));
    if o.read > 0.005 {
        let n = (48.0 * o.read).ceil().max(2.0) as usize;
        let pts: Vec<egui::Pos2> = (0..=n)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * o.read * i as f32 / n as f32;
                rc + vec2(a.cos(), a.sin()) * rr
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.0, o.tint)));
    }
    theme::paint_icon(&painter, rc, theme::icon::ARROW_UP, FS_LABEL, mix(FAINT, STAR, hov));
    let tx = ir.right() + S2 + 2.0;
    let maxw = rc.x - rr - S2 - tx;
    views::text_elided(&painter, pos2(tx, rect.center().y - 17.0), &o.title, FontId::new(FS_CONTROL, theme::strong()), STAR, maxw);
    views::text_elided(&painter, pos2(tx, rect.center().y + 2.0), &o.sub, FontId::proportional(FS_LABEL), mix(MUTED, o.tint, 0.5), maxw);
    if resp.hovered() && p > 0.01 {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if views::action_tip(resp, &format!("Voltar ao topo de {}", o.title), None).clicked() && p > 0.01 {
        ui.ctx().data_mut(|d| d.insert_temp(top_id, true));
    }
}

/// Card fixo "Aberto agora" (acima do rodapé). Cresce com o colapso do hero: o slot vai de 20
/// para 44 px (o avatar do hero pousa nele), aparecem ★ e elemento e um índice com a seção atual
/// e as vizinhas, cada uma com sua barra de leitura. Com a barra recolhida, vira avatar + anel.
fn dock_card(ui: &mut egui::Ui, store: &Store, k: f32, dk: Dock, name: &str, tint: Color32, acts: &mut Vec<Action>) {
    let p = dk.p;
    let w = ui.available_width();
    let slot_key = Id::unique(DOCK_SLOT);
    // Enquanto o avatar do hero não chega, o slot mostra o retrato pequeno (nunca fica vazio).
    let arrive = flight_q(p);
    let face = store.detail(dk.id).and_then(|d| d.art.portrait.clone()).or_else(|| store.library.as_ref().and_then(|l| l.resonator(dk.id)).and_then(|r| r.icon.clone()));
    let mini = |ui: &egui::Ui, sr: Rect| {
        let a = 1.0 - arrive * arrive * (3.0 - 2.0 * arrive);
        if a > 0.01 {
            let pr = ui.painter();
            pr.circle_filled(sr.center(), sr.width() / 2.0, with_alpha(CONTROL, a));
            if let Some(f) = &face {
                views::paint_round_image(ui.ctx(), pr, &store.asset_uri(f), sr, with_alpha(Color32::WHITE, 0.55 * a));
            }
            pr.circle_stroke(sr.center(), sr.width() / 2.0, Stroke::new(1.0, with_alpha(tint, 0.5 * a)));
        }
    };
    ui.add_space(S2);
    if k < 0.5 {
        // Trilho de ícones: só o avatar e um anel com o progresso de leitura.
        let s = 20.0 + 12.0 * p;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, s + 14.0), Sense::click());
        let sr = Rect::from_center_size(rect.center(), Vec2::splat(s));
        ui.ctx().data_mut(|d| d.insert_temp(slot_key, sr));
        mini(ui, sr);
        let pr = ui.painter();
        let rr = s / 2.0 + 4.0;
        pr.circle_stroke(sr.center(), rr, Stroke::new(2.0, with_alpha(LINE_STRONG, p)));
        if dk.read > 0.0 {
            pr.add(arc(sr.center(), rr, -std::f32::consts::FRAC_PI_2, std::f32::consts::TAU * dk.read, Stroke::new(2.0, with_alpha(tint, p))));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if views::action_tip(resp, &format!("Voltar ao topo de {name}"), None).clicked() {
            acts.push(Action::Go(View::Resonator(dk.id)));
        }
        return;
    }
    // Rótulo do bloco
    let (lr, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    ui.painter().text(pos2(lr.left() + S2, lr.center().y), Align2::LEFT_CENTER, "Aberto agora", FontId::proportional(FS_LABEL), with_alpha(FAINT, la(ui.ctx())));

    let sections = views::resonator::sections();
    let s = 20.0 + 24.0 * p;
    let hh = head_h(p);
    let th = toc_h(p);
    let toc_a = ((p - 0.55) * 2.2).clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, hh + th), Sense::hover());
    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(rect, R_PANEL, mix(with_alpha(ACTIVE, 0.35), CONTROL, p));
    painter.rect_stroke(rect, R_PANEL, Stroke::new(1.0, mix(LINE, with_alpha(tint, 0.7), p)), egui::StrokeKind::Inside);
    // Ponteiro sobre o card: a página marca o topo da seção atual ("você está aqui").
    let over = ui.ctx().animate_bool_with_time(Id::unique(("dock_over", dk.id)), ui.rect_contains_pointer(rect), motion::QUICK);
    ui.ctx().data_mut(|d| d.insert_temp(Id::unique(motion::OPEN_HOVER), over));

    // Cabeçalho: botão "voltar ao topo" (inerte com o hero aberto); a seta aparece no hover.
    let head = Rect::from_min_size(rect.min, vec2(w, hh));
    let live = p > 0.01;
    let hresp = ui.interact(head, Id::unique(("dock_head", dk.id)), if live { Sense::click() } else { Sense::hover() });
    let hov = ui.ctx().animate_bool_with_time(hresp.id, hresp.hovered() && live, 0.12);
    if hov > 0.0 {
        painter.rect_filled(head, R_PANEL, with_alpha(STAR, 0.04 * hov));
        painter.text(pos2(head.right() - S3, head.center().y), Align2::RIGHT_CENTER, theme::icon::ARROW_UP, FontId::new(FS_CONTROL, theme::icons()), with_alpha(STAR, hov));
    }
    let sr = Rect::from_center_size(pos2(head.left() + S3 + s / 2.0 - 2.0, head.center().y), Vec2::splat(s));
    ui.ctx().data_mut(|d| d.insert_temp(slot_key, sr));
    mini(ui, sr);
    let sub_a = ((p - 0.6) * 2.5).clamp(0.0, 1.0);
    let tx = sr.right() + S2 + 2.0;
    let ny = head.center().y - 8.0 * sub_a;
    let maxw = head.right() - S3 - 14.0 * hov - tx;
    views::text_elided(&painter, pos2(tx, ny - 8.0), name, FontId::new(FS_CONTROL + p, theme::strong()), STAR, maxw);
    if sub_a > 0.0 {
        if let Some(lib) = store.library.as_ref() {
            if let Some(r) = lib.resonator(dk.id) {
                let y = head.center().y + 10.0;
                let g = painter.text(pos2(tx, y), Align2::LEFT_CENTER, format!("{}★", r.rarity), FontId::proportional(FS_LABEL), with_alpha(theme::rarity_color(r.rarity), sub_a));
                let mut x = g.right() + S1;
                if let Some(e) = views::element(lib, r.element_id) {
                    if let Some(i) = &e.icon {
                        views::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(x + 6.0, y), Vec2::splat(12.0)), with_alpha(Color32::WHITE, sub_a));
                        x += 15.0;
                    }
                    // Elemento com reticências: nomes longos (Voltaico, Aerodinâmico) não vazam do card.
                    let ew = head.right() - S3 - 14.0 * hov - x;
                    if ew > 18.0 {
                        let font = FontId::proportional(FS_LABEL);
                        let top = y - painter.layout_no_wrap("Ag".into(), font.clone(), TEXT).size().y / 2.0;
                        views::text_elided(&painter, pos2(x, top), views::loc(&e.name), font, with_alpha(tint, sub_a), ew);
                    }
                }
            }
        }
    }
    if hresp.hovered() && live {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if views::action_tip(hresp, &format!("Voltar ao topo de {name}"), None).clicked() && live {
        acts.push(Action::Go(View::Resonator(dk.id)));
    }

    // Índice: seção atual e vizinhas, cada uma com a própria barra de leitura.
    if toc_a <= 0.0 {
        return;
    }
    let toc = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max);
    let tp = ui.painter_at(toc);
    let first = dk.active.saturating_sub(1).min(sections.len() - TOC_ROWS);
    for (row, i) in (first..first + TOC_ROWS).enumerate() {
        let rr = Rect::from_min_size(pos2(toc.left() + S2, toc.top() + row as f32 * ROW_H), vec2(toc.width() - 2.0 * S2, ROW_H - 2.0));
        if !toc.intersects(rr) {
            continue;
        }
        let resp = ui.interact(rr.intersect(toc), Id::unique(("dock_toc", i)), Sense::click());
        let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let on = i == dk.active;
        if on {
            tp.rect_filled(rr, R_CONTROL, with_alpha(tint, 0.12 * toc_a));
        } else if h > 0.0 {
            tp.rect_filled(rr, R_CONTROL, with_alpha(STAR, 0.04 * h * toc_a));
        }
        // Barra de leitura da seção (vertical, à esquerda do título).
        let bx = rr.left() + S2;
        let (b0, b1) = (rr.top() + 5.0, rr.bottom() - 5.0);
        tp.line_segment([pos2(bx, b0), pos2(bx, b1)], Stroke::new(2.0, with_alpha(LINE_STRONG, toc_a)));
        let f = dk.fills[i];
        if f > 0.0 {
            tp.line_segment([pos2(bx, b0), pos2(bx, b0 + (b1 - b0) * f)], Stroke::new(2.0, with_alpha(tint, toc_a)));
        }
        let c = if on { STAR } else { mix(MUTED, TEXT, h) };
        tp.text(pos2(bx + S2 + 2.0, rr.center().y), Align2::LEFT_CENTER, sections[i], FontId::proportional(FS_LABEL + 0.5), with_alpha(c, toc_a));
        if f >= 1.0 && !on {
            tp.text(pos2(rr.right() - S2, rr.center().y), Align2::RIGHT_CENTER, theme::icon::CHECK, FontId::new(FS_LABEL, theme::icons()), with_alpha(FAINT, toc_a));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && toc_a > 0.5 {
            acts.push(Action::JumpSection(i));
        }
    }
}
