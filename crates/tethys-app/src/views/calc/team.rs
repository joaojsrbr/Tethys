//! O time em três lâminas. A aberta mostra a pessoa na cena dela, com nível, cadeia, arma e guia
//! editáveis ali mesmo; as fechadas dizem quanto do dano é de cada uma. Clicar troca a aberta. Quem
//! fecha a rotação fica em cima, com o número 1: a rotação corre do maior número para o 1.

use super::super::teams::SLOTS;
use super::bits::{self, Field};
use super::{model, pick, CalcState, Work};
use super::super::*;
use crate::app::{Action, Ctx, View};
use crate::motion::{ease_in_out, QUICK, SETTLE};
use egui::{pos2, vec2, Align, Align2, Id, Layout, UiBuilder};
use tethys_calc::kit::Plan as Choice;
use tethys_sync::model::Resonator;

/// Altura de uma lâmina fechada.
pub const SHUT: f32 = 84.0;
/// Altura da arte na lâmina aberta, em larguras dela. O tamanho da pessoa sai daqui, e não da altura
/// da coluna: em coluna alta ela crescia até só caber uma tira. Abaixo da arte fica a noite dos dados.
const TALL: f32 = 2.25;
/// Altura que os dados da aberta ocupam, de baixo para cima.
const FOOT: f32 = 236.0;
/// Altura da escolha de modo, para quem tem mais de um.
const MODES: f32 = 28.0 + S2;

/// Os modos ou jeitos de jogar de quem está em `i`, quando há o que escolher.
fn ways(w: &Work, i: usize) -> Vec<Choice> {
    let Some(kit) = w.people[i].as_ref().and_then(|p| w.lab.dex.kits.get(&p.id)) else { return vec![] };
    if kit.modes.is_empty() && kit.plans.len() < 2 {
        return vec![];
    }
    model::choices(w.people[i].as_ref().and_then(|p| p.guide()), kit)
}

/// Quanto a lâmina aberta precisa a mais por causa da escolha de modo.
pub fn more(w: &Work) -> f32 {
    if ways(w, w.slot).is_empty() { 0.0 } else { MODES }
}

pub fn column(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work, area: Rect) {
    let extra = (area.height() - SLOTS as f32 * SHUT).max(0.0);
    let t = if w.reduced { 0.0 } else { SETTLE };
    let sel = st.crew.sel;
    let k: [f32; SLOTS] = std::array::from_fn(|i| ui.ctx().animate_bool_with_time(Id::unique(("calc_blade", sel, i)), i == w.slot, t));
    let sum = k.iter().sum::<f32>().max(0.001);
    // Quem entra por último fica em cima; as vagas vazias, no fim. Mudar a ordem faz a lâmina correr.
    let mut order = st.crew.teams[sel].order(w.ranks);
    order.reverse();
    order.extend((0..SLOTS).filter(|i| st.crew.teams[sel].slot(*i).is_none()));
    let at: [f32; SLOTS] = std::array::from_fn(|i| {
        let to = order.iter().position(|x| *x == i).unwrap_or(i) as f32;
        ui.ctx().animate_value_with_time(Id::unique(("calc_blade_at", sel, i)), to, t)
    });
    let high = |i: usize| SHUT + extra * k[i] / sum;
    let mut open = None;
    for i in order.iter().copied() {
        let above: f32 = (0..SLOTS).filter(|j| *j != i).map(|j| high(j) * ((at[i] - at[j] + 1.0) / 2.0).clamp(0.0, 1.0)).sum();
        let r = Rect::from_min_size(pos2(area.left(), area.top() + above), vec2(area.width(), high(i)));
        if blade(ui, cx, st, w, i, r, k[i]) {
            open = Some(i);
        }
        if above > 0.5 {
            ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        }
    }
    if let Some(i) = open {
        st.play = None;
        st.select(sel, i);
    }
}

/// Uma lâmina. Devolve `true` quando a pessoa pediu para abri-la.
fn blade(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work, i: usize, r: Rect, k: f32) -> bool {
    let on = i == w.slot;
    let id = Id::unique(("calc_blade_hit", st.crew.sel, i));
    let resp = ui.interact(r, id, if on { Sense::hover() } else { Sense::click() });
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, SHELL);
    let Some((pid, res)) = w.people[i].as_ref().and_then(|x| Some((x.id, w.lib.resonator(x.id)?))) else {
        return empty(ui, cx, st, w, i, r, &resp);
    };
    let tint = w.tint(pid);
    let has = w.roster.has(pid);
    let hov = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered() || resp.has_focus(), QUICK);
    // Onde a arte vai: a lâmina toda, ou só o alto dela quando a coluna é alta demais.
    let pic = Rect::from_min_size(r.min, vec2(r.width(), r.height().min(r.width() * TALL)));
    // A cena viva cobre a arte parada na lâmina aberta.
    let seen = if on { crate::scene::cover(ui.ctx(), pid) } else { 0.0 };
    let art = cx.store.detail(pid).and_then(|d| d.art.card.clone()).or_else(|| res.icon.clone());
    if let Some(a) = art.filter(|_| seen < 1.0) {
        let shade = if has { Color32::WHITE } else { Color32::from_gray(190) };
        let zoom = pic.expand2(pic.size() * 0.02 * hov * (1.0 - k));
        paint_cover(ui, &cx.store.asset_uri(&a), zoom, pic, vec2(0.5, 0.16), with_alpha(shade, (0.72 + 0.28 * k.max(hov)) * (1.0 - seen)));
    }
    let base = FOOT + more(w);
    if on {
        let face = pos2(pic.left() + pic.width() * 0.54, pic.top() + (pic.height() - base * 0.5).max(120.0) * 0.36);
        crate::scene::paint(&p, "calc", pid, pic, crate::scene::Shot::full(pic, face, (pic.height() * 0.86).max(pic.width())), k);
    }
    // Fechada, a noite vem da esquerda, atrás do nome; aberta, de baixo, atrás dos dados.
    let clear = with_alpha(SHELL, 0.0);
    let left = Rect::from_min_max(r.min, pos2(r.left() + r.width() * 0.72, r.bottom()));
    hgradient(&p, left, with_alpha(SHELL, 0.92 * (1.0 - k)), clear);
    if k > 0.0 {
        let foot = Rect::from_min_max(pos2(r.left(), (r.bottom() - base - 90.0).max(r.top())), r.max);
        let mid = pos2(r.right(), (foot.top() + 120.0).min(r.bottom()));
        let night = with_alpha(SHELL, 0.90 * k);
        vgradient(&p, Rect::from_min_max(foot.min, mid), clear, night);
        // Também em malha: um retângulo tem borda suavizada, e ela riscaria a arte na emenda.
        vgradient(&p, Rect::from_min_max(pos2(r.left(), mid.y), r.max), night, night);
    }
    if pic.bottom() < r.bottom() {
        // O fim da arte some por inteiro na noite: sem isto, a borda dela apareceria atrás dos dados.
        let end = Rect::from_min_max(pos2(pic.left(), pic.bottom() - pic.height() * 0.3), pic.max);
        vgradient(&p, end, clear, SHELL);
    }
    if k < 0.5 {
        crate::motion::with_opacity(ui, ease_in_out(1.0 - 2.0 * k), |ui| shut(ui, cx, w, i, r, res, tint, hov));
    }
    if k > 0.5 && on {
        let mut c = ui.new_child(UiBuilder::new().scope_id(Id::unique(("calc_open", st.crew.sel, i))).max_rect(r).layout(Layout::top_down(Align::Min)));
        c.shrink_clip_rect(r);
        c.set_opacity(ui.opacity() * ease_in_out(2.0 * k - 1.0));
        opened(&mut c, cx, st, w, i, r, res);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, loc(&res.name)));
    crate::motion::focus_ring(ui, &resp, r.shrink(4.0), R_CONTROL);
    if on {
        return false;
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A lâmina fechada: quem é, quanto do dano é dela, a arma e os ecos.
#[allow(clippy::too_many_arguments)]
fn shut(ui: &egui::Ui, cx: &Ctx, w: &Work, i: usize, r: Rect, res: &Resonator, tint: Color32, hov: f32) {
    let p = ui.painter();
    let x = r.left() + S4;
    // O número dela na rotação, que corre do maior para o 1.
    let order: Vec<u32> = w.report.team.members.iter().map(|m| m.id).collect();
    let nth = order.iter().rev().position(|x| *x == res.id).filter(|_| order.len() > 1);
    let nw = nth.map_or(0.0, |n| {
        let g = p.layout_no_wrap(format!("{}", n + 1), bits::sans(FS_BODY), MUTED);
        let nw = g.size().x + 6.0;
        p.galley(pos2(x, r.top() + 12.0), g, MUTED);
        nw
    });
    text_elided(p, pos2(x + nw, r.top() + 12.0), loc(&res.name), bits::bold(FS_BODY), mix(TEXT, STAR, hov), r.width() * 0.6 - nw);
    let share = w.report.who(res.id).map(|o| if w.report.total > 0.0 { w.report.run.dealt()[o] / w.report.total } else { 0.0 });
    if let Some(s) = share {
        let g = p.layout_no_wrap(format!("{}%", bits::short(s * 100.0)), bits::bold(FS_CONTROL), tint);
        let gw = g.size().x;
        p.galley(pos2(x, r.top() + 32.0), g, tint);
        p.text(pos2(x + gw + 5.0, r.top() + 33.0), Align2::LEFT_TOP, "do dano", bits::sans(FS_LABEL), MUTED);
    }
    let Some(d) = w.people[i].as_ref().map(|p| &p.d) else { return };
    let mut c = pos2(x + 9.0, r.bottom() - 18.0);
    let mut dot = |icon: Option<&str>, back: Color32| {
        let q = Rect::from_center_size(c, Vec2::splat(20.0));
        match icon {
            Some(i) => bits::medal(ui, cx.store, i, q, back, Color32::WHITE),
            None => {
                ui.painter().circle_filled(c, 10.0, back);
            }
        }
        c.x += 24.0;
    };
    if let Some(x) = d.weapon.and_then(|x| w.lib.weapon(x)) {
        dot(x.icon.as_deref(), mix(BASE, theme::rarity_color(x.rarity), 0.25));
    }
    for s in &d.slots {
        // Sem eco escolhido, a sonata que a peça precisa ter.
        let icon = s.echo.and_then(|e| w.lib.echo(e)).and_then(|e| e.icon.as_deref()).or_else(|| s.sonata.and_then(|x| w.lib.sonata(x)).and_then(|x| x.icon.as_deref()));
        dot(icon, with_alpha(BASE, 0.85));
    }
}

/// Vaga vazia: quem entra aqui.
fn empty(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &Work, i: usize, r: Rect, resp: &Response) -> bool {
    let on = i == w.slot;
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), QUICK);
    let p = ui.painter();
    dashed_rect(p, r.shrink(10.0), Stroke::new(1.0, mix(LINE, LINE_STRONG, if on { 1.0 } else { hov })));
    let c = pos2(r.left() + S4 + 16.0, r.center().y);
    p.circle(c, 14.0, with_alpha(STAR, 0.04 + 0.05 * hov), Stroke::new(1.0, mix(LINE_STRONG, STAR, hov)));
    theme::paint_icon(p, c, theme::icon::PLUS, 14.0, mix(MUTED, STAR, hov));
    let text = if i == 0 { "Escolher o principal" } else { "Escolher um colega" };
    text_elided(p, pos2(c.x + 24.0, c.y - 9.0), text, bits::sans(FS_BODY), mix(MUTED, STAR, hov.max(if on { 1.0 } else { 0.0 })), r.width() - 80.0);
    crate::motion::focus_ring(ui, resp, r.shrink(10.0), R_CONTROL);
    let t = st.crew.teams[st.crew.sel].clone();
    // Aberta e vazia: o time do guia mais curtido entra num clique.
    let rec = t.main.filter(|_| on && r.height() > 240.0).and_then(|m| cx.store.detail(m)).and_then(|d| d.team.clone());
    let pair: Vec<&Resonator> = rec.iter().flat_map(|x| x.slots.iter().take(2)).filter_map(|s| w.lib.resonator(s.main)).collect();
    if pair.len() == 2 && pair.iter().enumerate().any(|(k, x)| t.mates[k] != Some(x.id)) {
        let left = r.left() + S4;
        for (k, x) in pair.iter().enumerate() {
            let q = Rect::from_min_size(pos2(left + 2.0 + 34.0 * k as f32, c.y + 40.0), Vec2::splat(30.0));
            avatar(ui, cx.store, q, x.icon.as_deref(), with_alpha(w.tint(x.id), 0.6));
        }
        let names = pair.iter().map(|x| loc(&x.name)).collect::<Vec<_>>().join(" e ");
        text_elided(ui.painter(), pos2(left + 76.0, c.y + 47.0), &names, bits::sans(FS_LABEL), TEXT, r.right() - S4 - left - 76.0);
        let row = Rect::from_min_size(pos2(left, c.y + 80.0), vec2(r.right() - S4 - left, 32.0));
        let mut b = ui.new_child(UiBuilder::new().scope_id(resp.id.with("guide")).max_rect(row).layout(Layout::left_to_right(Align::Center)));
        if action_tip(pill_small(&mut b, "Usar o time do guia", Btn::Ghost, true), "Os dois colegas do guia mais curtido, cada um com a build do próprio guia", None).clicked() {
            for (k, x) in pair.iter().enumerate() {
                st.crew.teams[st.crew.sel].set(k + 1, Some(x.id));
            }
            st.sheet = None;
            st.play = None;
            st.select(st.crew.sel, 0);
        }
    }
    // Entre quem a pessoa tem, o mais citado nos guias do principal.
    if let (Some(k), Some(m), false) = (i.checked_sub(1), t.main, on) {
        if let Some(best) = teams::best_owned(cx.store, w.roster, m, &t)[k].and_then(|b| w.lib.resonator(b)) {
            let ar = Rect::from_center_size(pos2(r.right() - S4 - 18.0, c.y), Vec2::splat(36.0));
            let b = ui.interact(ar.expand(4.0), resp.id.with("best"), Sense::click());
            let bh = ui.ctx().animate_bool_with_time(b.id, b.hovered(), QUICK);
            avatar(ui, cx.store, ar, best.icon.as_deref(), mix(with_alpha(w.tint(best.id), 0.5), STAR, bh));
            if action_tip(b, &format!("Pôr {}: você tem e os guias citam", loc(&best.name)), None).clicked() {
                st.crew.teams[st.crew.sel].set(i, Some(best.id));
            }
        }
    }
    !on && resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Botão redondo sobre a arte.
fn art_btn(ui: &egui::Ui, id: Id, c: egui::Pos2, glyph: &str, tip: &str) -> bool {
    let r = Rect::from_center_size(c, Vec2::splat(30.0));
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
    let p = ui.painter();
    p.rect(r, R_CONTROL, with_alpha(BASE, 0.62 + 0.25 * hov), Stroke::new(1.0, with_alpha(STAR, 0.10 + 0.15 * hov)), egui::StrokeKind::Inside);
    theme::paint_icon(p, c, glyph, 14.0, mix(TEXT, STAR, hov));
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    action_tip(resp, tip, None).clicked()
}

fn opened(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work, i: usize, r: Rect, res: &Resonator) {
    let sel = st.crew.sel;
    let base = ui.scope_id();
    // Em cima, à direita: a ficha, trocar e tirar.
    let mut c = pos2(r.right() - S3 - 15.0, r.top() + S3 + 15.0);
    if art_btn(ui, base.with("out"), c, theme::icon::X, "Tirar do time") {
        st.crew.teams[sel].set(i, None);
    }
    c.x -= 36.0;
    if art_btn(ui, base.with("swap"), c, theme::icon::REFRESH, "Trocar por outra pessoa") {
        st.sheet = Some(pick::Sheet::new(pick::Kind::Person, w.now));
    }
    c.x -= 36.0;
    if art_btn(ui, base.with("page"), c, theme::icon::BOOK_OPEN, "Abrir a ficha") {
        cx.actions.push(Action::Go(View::Resonator(res.id)));
    }
    chain(ui, cx, w, r, res.id);

    let foot = Rect::from_min_max(pos2(r.left() + S4, r.bottom() - FOOT - more(w)), pos2(r.right() - S4, r.bottom() - S3));
    // Quem a pessoa não tem: quando volta, e quem dela entra no lugar.
    if !w.roster.has(res.id) {
        let t = st.crew.teams[sel].clone();
        let swap = t.main.filter(|_| i > 0).and_then(|m| teams::swap_for(cx.store, w.roster, m, &t, res.id));
        let mut c = ui.new_child(UiBuilder::new().scope_id(base.with("own")).max_rect(Rect::from_min_max(pos2(foot.left(), foot.top() - 34.0), pos2(foot.right(), foot.top() - 4.0))).layout(Layout::left_to_right(Align::Center)));
        if let Some((alt, seen, of)) = swap {
            let name = w.name(alt).to_owned();
            let b = pill_small(&mut c, &format!("Trocar por {name}"), Btn::Ghost, true);
            if action_tip(b, &format!("Você tem {name}, que aparece em {seen} de {of} guias"), None).clicked() {
                st.crew.teams[sel].set(i, Some(alt));
            }
        }
        let (sch, _) = crate::views::convene::schedule(c.ctx(), &cx.store.data_dir);
        let when = teams::when_text(sch.as_deref(), res, crate::views::convene::now_unix());
        let text = if swap.is_some() { "você não tem".to_owned() } else { format!("Você não tem: {when}") };
        let m = c.max_rect();
        text_elided(c.painter(), pos2(c.cursor().left() + if swap.is_some() { S1 } else { 0.0 }, m.center().y - 8.0), &text, bits::sans(FS_LABEL), MUTED, m.right() - c.cursor().left());
    }

    ui.scope_builder(UiBuilder::new().scope_id(base.with("foot")).max_rect(foot).layout(Layout::top_down(Align::Min)), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let order = st.crew.teams[sel].order(w.ranks);
        let mut name = egui::text::LayoutJob::default();
        let part = |size: f32, family, color| egui::TextFormat { font_id: egui::FontId::new(size, family), color, ..Default::default() };
        if let Some(n) = order.iter().rev().position(|x| *x == i).filter(|_| order.len() > 1) {
            name.append(&format!("{} ", n + 1), 0.0, part(FS_PAGE - 2.0, theme::display(), MUTED));
        }
        name.append(loc(&res.name), 0.0, part(FS_PAGE - 2.0, theme::display(), STAR));
        ui.add(egui::Label::new(name).truncate());
        ui.add_space(4.0);
        facts(ui, st, w, i, res);
        ui.add_space(S2);
        modes(ui, w, i);
        rule(ui);
        ui.add_space(S2);
        weapon(ui, cx, st, w, res);
        ui.add_space(S2);
        rule(ui);
        ui.add_space(S2);
        guide(ui, cx, w);
    });
}

fn rule(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, with_alpha(STAR, 0.12)));
}

/// Nível, elemento, cadeia e quando ela entra em campo.
fn facts(ui: &mut egui::Ui, st: &mut CalcState, w: &mut Work, i: usize, res: &Resonator) {
    let sel = st.crew.sel;
    let tint = w.tint(res.id);
    let el = w.lib.element(res.element_id).map(|e| loc(&e.name).to_owned()).unwrap_or_default();
    let order = st.crew.teams[sel].order(w.ranks);
    let at = order.iter().position(|x| *x == i).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.set_height(24.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new("Nv.").size(FS_CONTROL).color(MUTED));
        if let Some(p) = w.me_mut() {
            let mut v = model::level(&p.d) as f64;
            let own = p.d.level.is_some();
            if bits::field(ui, Id::unique(("calc_level", p.id)), &mut v, Field::int(1, model::TOP).edited(own)).changed() {
                p.d.level = Some(v as u32).filter(|l| *l != model::TOP);
            }
        }
        ui.add_space(S1);
        ui.label(RichText::new(el).size(FS_CONTROL).color(tint));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if order.len() < 2 {
                return;
            }
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_btn(ui, theme::icon::CHEVRON_DOWN, "Descer: entra em campo mais cedo", None, at > 0).clicked() {
                st.crew.teams[sel].shift(i, -1, w.ranks);
            }
            if icon_btn(ui, theme::icon::CHEVRON_UP, "Subir: entra em campo mais tarde", None, at + 1 < order.len()).clicked() {
                st.crew.teams[sel].shift(i, 1, w.ranks);
            }
            ui.add_space(S1);
            let (when, short) = if at == 0 { ("abre a rotação", "abre") } else if at + 1 == order.len() { ("fecha a rotação", "fecha") } else { ("entra no meio", "meio") };
            // Coluna estreita: a frase curta, com o resto na dica.
            let wide = ui.painter().layout_no_wrap(when.to_owned(), bits::sans(FS_LABEL), MUTED).size().x;
            let when = if wide + S2 <= ui.available_width() { when } else { short };
            let run = (1..=order.len()).rev().map(|n| n.to_string()).collect::<Vec<_>>().join(" → ");
            action_tip(ui.label(RichText::new(when).size(FS_LABEL).color(MUTED)), &format!("A rotação corre {run}: quem cura abre, quem carrega o dano fecha."), None);
        });
    });
}

/// Os modos lado a lado. Sem escolha vale o que combina com o time; clicar nele volta a isso.
fn modes(ui: &mut egui::Ui, w: &mut Work, i: usize) {
    let all = ways(w, i);
    let turn: Vec<(u32, Option<usize>)> = w.report.team.members.iter().map(|m| (m.id, w.people.iter().flatten().find(|p| p.id == m.id).and_then(|p| p.d.plan))).collect();
    let Some((id, now, auto)) = w.people[i].as_ref().filter(|_| !all.is_empty()).and_then(|p| {
        let kit = w.lab.dex.kits.get(&p.id)?;
        let m = model::mates(&w.lab.dex, &turn, p.id);
        Some((p.id, model::choice(kit, &p.d, &all, &m), model::suits(kit, &all, &m)))
    }) else {
        return;
    };
    let tint = w.tint(id);
    // O que vem depois de "de Sintonia" não distingue um modo do outro.
    let list: Vec<bits::Way> = all
        .iter()
        .enumerate()
        .map(|(n, c)| bits::Way { short: c.name.trim_end_matches(" de Sintonia"), name: &c.name, tip: if n == auto { "É o que combina com o time de agora." } else { "Muda a sequência de golpes e os bônus que valem." } })
        .collect();
    let width = ui.available_width();
    if let (Some(n), Some(p)) = (bits::choose(ui, Id::unique(("calc_mode", id)), "Modo", &list, now, tint, width), w.people[i].as_mut()) {
        p.d.plan = Some(n).filter(|n| *n != auto);
        // Uma sequência montada à mão era do outro modo.
        p.d.route = None;
    }
    ui.add_space(S2);
}

/// Os seis nós da cadeia sobre a arte. Clicar num nó liga até ele; clicar no último ligado o tira.
fn chain(ui: &mut egui::Ui, cx: &Ctx, w: &mut Work, r: Rect, id: u32) {
    let Some(d) = cx.store.detail(id) else { return };
    let tint = w.tint(id);
    let roster = w.roster;
    let more = more(w);
    let Some(p) = w.me_mut() else { return };
    let have = model::chain(&p.d, roster, id);
    let from_history = roster.sequence(id).unwrap_or(0).min(6) as u8;
    let room = (r.height() - FOOT - more - 2.0 * S3).max(0.0);
    // Lâmina baixa (celular): em pé os nós cobririam o nome, então vão deitados, no topo.
    let row = room < 6.0 * 24.0;
    let step = if row { 32.0 } else { (room / 6.0).clamp(24.0, 38.0) };
    let size = (step - 6.0).min(30.0);
    let zone = if row { vec2(S3 + 6.0 * step, S3 + size + S3) } else { vec2(S3 + size + S3, r.height()) };
    let hot = ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| Rect::from_min_size(r.min, zone).contains(q));
    let hov = ui.ctx().animate_bool_with_time(Id::unique("calc_chain_hot"), hot, QUICK);
    for c in d.chain.iter().filter(|c| (1..=6).contains(&c.index)) {
        let n = c.index as u8;
        let along = step * (n - 1) as f32;
        let at = r.min + Vec2::splat(S3 + size / 2.0) + if row { vec2(along, 2.0) } else { vec2(0.0, along) };
        let q = Rect::from_center_size(at, Vec2::splat(size));
        let resp = ui.interact(q, Id::unique(("calc_chain", id, n)), Sense::click());
        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), n <= have, SETTLE);
        let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
        let pt = ui.painter();
        pt.circle(at, size / 2.0, with_alpha(BASE, 0.55 + 0.25 * on), Stroke::new(1.0 + 0.5 * on, mix(with_alpha(STAR, 0.18 + 0.3 * h), tint, on)));
        if let Some(i) = &c.icon {
            paint_icon(ui, &cx.store.asset_uri(i), q.shrink(size * 0.16), with_alpha(Color32::WHITE, 0.35 + 0.25 * h.max(hov * 0.4) + 0.4 * on));
        }
        crate::motion::focus_ring(ui, &resp, q, (size / 2.0) as u8);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, n <= have, format!("Cadeia {n}: {}", c.name)));
        let hint = if n == have { "Clique para tirar este nó" } else { "Clique para ligar até aqui" };
        if rich_tip(resp, Some(&format!("Cadeia {n}")), &c.name, &unfilled_params(&c.description).0, Some(hint)).clicked() {
            let want = if n == have { n - 1 } else { n };
            // Igual ao histórico de convocações não precisa ficar guardado.
            p.d.chain = Some(want).filter(|c| *c != from_history);
        }
    }
}

/// A arma, com o ATQ e o atributo secundário no nível de agora.
fn weapon(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &mut Work, res: &Resonator) {
    let who = w.who();
    let (lib, roster, report) = (w.lib, w.roster, w.report.clone());
    let now = w.now;
    let Some(p) = w.me_mut() else { return };
    let kit = who.and_then(|o| report.run.weapons[o].clone());
    let wp = p.d.weapon.and_then(|x| lib.weapon(x));
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let art = Rect::from_min_size(area.min + vec2(0.0, 3.0), Vec2::splat(52.0));
    let resp = ui.interact(art, Id::unique(("calc_weapon", res.id)), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
    match wp {
        Some(x) => bits::weapon_art(ui, cx.store, x, art),
        None => {
            dashed_circle(ui.painter(), art.center(), art.width() / 2.0 - 0.5, Stroke::new(1.0, LINE_STRONG));
            theme::paint_icon(ui.painter(), art.center(), theme::icon::PLUS, 16.0, MUTED);
        }
    }
    ui.painter().circle_stroke(art.center(), art.width() / 2.0, Stroke::new(1.0, with_alpha(STAR, 0.6 * hov)));
    crate::motion::focus_ring(ui, &resp, art, (art.width() / 2.0) as u8);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Trocar a arma"));
    let mut open = resp.clicked();
    let passive = kit.as_ref().and_then(|_| cx.store.weapon_detail(wp?.id)).and_then(|d| d.passive.clone()).map(|t| unfilled_params(&t).0).unwrap_or_default();
    rich_tip(resp, Some("Arma"), wp.map_or("Nenhuma arma", |x| loc(&x.name)), &passive, Some("Clique para trocar e ver quanto cada uma rende"));

    let x = art.right() + S3;
    let width = area.right() - x;
    let nr = Rect::from_min_size(pos2(x, area.top()), vec2(width, 19.0));
    let name = ui.interact(nr, Id::unique(("calc_weapon_n", res.id)), Sense::click());
    let nh = ui.ctx().animate_bool_with_time(name.id, name.hovered(), QUICK);
    text_elided(ui.painter(), nr.min, wp.map_or("Escolher arma", |x| loc(&x.name)), bits::bold(FS_CONTROL), mix(TEXT, STAR, nh.max(hov)), width);
    open |= name.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    if open {
        st.sheet = Some(pick::Sheet::new(pick::Kind::Weapon, now));
    }
    if wp.is_none() {
        return;
    }
    let line = |ui: &mut egui::Ui, n: usize| {
        let r = Rect::from_min_size(pos2(x, area.top() + 19.0 + 19.5 * n as f32), vec2(width, 19.0));
        let mut c = ui.new_child(UiBuilder::new().scope_id(Id::unique(("calc_weapon_l", res.id, n))).max_rect(r).layout(Layout::left_to_right(Align::Center)));
        c.spacing_mut().item_spacing.x = 3.0;
        c
    };
    let small = |f: Field| f.size(FS_LABEL);
    let word = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).size(FS_LABEL).color(MUTED));
    let mut c = line(ui, 0);
    word(&mut c, "Nv.");
    let mut v = model::weapon_level(&p.d) as f64;
    if bits::field(&mut c, Id::unique(("calc_wlevel", res.id)), &mut v, small(Field::int(1, model::TOP)).edited(p.d.weapon_level.is_some())).changed() {
        p.d.weapon_level = Some(v as u32).filter(|l| *l != model::TOP);
    }
    c.add_space(S1);
    word(&mut c, "Refinamento");
    let mut v = model::rank(&p.d, roster) as f64;
    let auto = p.d.weapon.and_then(|x| roster.refinement(x)).unwrap_or(1).clamp(1, 5) as u8;
    if bits::field(&mut c, Id::unique(("calc_rank", res.id)), &mut v, Field { speed: 0.04, ..small(Field::int(1, 5)) }.edited(p.d.rank.is_some())).changed() {
        p.d.rank = Some(v as u8).filter(|r| *r != auto);
    }
    // Os dois valores da arma: mexer neles é um ajuste da conta.
    let Some(kit) = kit else { return };
    let mut c = line(ui, 1);
    word(&mut c, "ATQ");
    let level = model::weapon_level(&p.d);
    let source = kit.atk.at(level).floor();
    let mut v = p.d.tweaks.get("arma.atk").and_then(|t| t.v).unwrap_or(source);
    if bits::field(&mut c, Id::unique(("calc_watk", res.id)), &mut v, small(Field { speed: 1.0, ..Field::int(0, 2000) }).edited(p.d.tweaks.contains_key("arma.atk"))).changed() {
        p.d.tweaks.insert("arma.atk".into(), tethys_calc::run::Tweak { v: Some(v).filter(|v| *v != source), ..Default::default() });
    }
    if let Some((key, curve)) = &kit.sub {
        c.add_space(S1);
        word(&mut c, &bits::sub_name(lib, key));
        let source = curve.at(level);
        let mut v = p.d.tweaks.get("arma.sub").and_then(|t| t.v).unwrap_or(source);
        if bits::field(&mut c, Id::unique(("calc_wsub", res.id)), &mut v, small(Field::pct(300.0)).edited(p.d.tweaks.contains_key("arma.sub"))).changed() {
            p.d.tweaks.insert("arma.sub".into(), tethys_calc::run::Tweak { v: Some(v).filter(|v| (*v - source).abs() > 0.04), ..Default::default() });
        }
    }
}

/// De que guia a build saiu, e a volta a ele quando a pessoa mexeu.
fn guide(ui: &mut egui::Ui, cx: &Ctx, w: &mut Work) {
    let (lib, es) = (w.lib, w.es);
    let Some(p) = w.me_mut() else { return };
    ui.horizontal(|ui| {
        ui.set_height(28.0);
        ui.spacing_mut().item_spacing.x = S1;
        if p.guides.is_empty() {
            ui.label(RichText::new("Nenhum guia com build na plataforma").size(FS_LABEL).color(MUTED));
            return;
        }
        let label = match p.guide() {
            Some(g) => format!("Guia de {}", guides::author(g)),
            None => "Build do zero".to_owned(),
        };
        let max = ui.available_width() - if p.mine { 100.0 } else { 0.0 };
        let b = guide_btn(ui, &label, max);
        let list = p.guides.clone();
        if let Some(id) = guides::menu(&b, cx.store, lib, &list, p.guide().map_or(0, |g| g.guide_id)) {
            if let Some(g) = list.iter().find(|g| g.guide_id == id) {
                p.d = super::draft::carry(&p.d, super::draft::guide_draft(lib, es, g, 0));
            }
        }
        if p.mine {
            let r = link(ui, "Voltar ao guia");
            if action_tip(r, "Joga fora o que você mudou nesta build. Dá para desfazer.", None).clicked() {
                p.d = model::fresh(lib, es, p.guide().or(p.guides.first()));
                undo_offer(ui.ctx(), "calc", "Build de volta ao guia", ());
            }
        }
    });
}

fn guide_btn(ui: &mut egui::Ui, text: &str, max: f32) -> Response {
    let font = bits::sans(FS_LABEL);
    let tw = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT).size().x.min(max - 40.0);
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 38.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
    let p = ui.painter();
    p.rect(r, 14.0, with_alpha(STAR, 0.05 + 0.06 * hov), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.5), hov)), egui::StrokeKind::Inside);
    text_elided(p, pos2(r.left() + 11.0, r.center().y - 8.0), text, font, mix(TEXT, STAR, hov), tw + 1.0);
    theme::paint_icon(p, pos2(r.right() - 15.0, r.center().y), theme::icon::CHEVRON_DOWN, 13.0, mix(MUTED, STAR, hov));
    crate::motion::focus_ring(ui, &resp, r, 14);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
