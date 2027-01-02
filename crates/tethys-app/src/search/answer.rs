//! A resposta ao lado da lista: arte, o que mais se quer saber e o que dá para fazer, sem sair da busca.

use super::{picture, Deck, Entry, Kind};
use crate::app::{Action, Store, View};
use crate::theme::{self, *};
use crate::views::{self, loc, text_elided, ui::{link, pill_small, with_icon, Btn}};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use tethys_sync::model::Library;

const PAD: f32 = 24.0;
/// Altura da faixa dos botões.
const DO_H: f32 = 56.0;

pub(super) fn show(ui: &mut egui::Ui, d: &mut Deck, e: &Entry, r: Rect, out: &mut Vec<Action>) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, SHELL);
    p.vline(r.left(), r.y_range(), Stroke::new(1.0, LINE));
    p.hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
    let lib = d.store.library.clone();
    let Some(lib) = lib.as_deref().filter(|_| !matches!(e.kind, Kind::Screen | Kind::Command)) else { return plain(ui, e, r, out) };
    // A pessoa toma o painel; o resto é um objeto no alto, com o texto embaixo.
    let top = if e.kind == Kind::Resonator { portrait(ui, d.store, e, r) } else { object(ui, d.store, e, r) };
    let body = Rect::from_min_max(pos2(r.left() + PAD, top), pos2(r.right() - PAD, r.bottom() - DO_H));
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        let area = egui::ScrollArea::vertical().id_salt(("search_answer", e.kind as u8, e.id, &e.label)).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            match e.kind {
                Kind::Resonator => person(ui, d, lib, e.id, out),
                Kind::Weapon => weapon(ui, d.store, lib, e.id, out),
                Kind::Echo => echo(ui, d.store, lib, e.id, out),
                Kind::Sonata => sonata(ui, d.store, lib, e.id, out),
                Kind::Monster => monster(ui, d.store, lib, e.id, out),
                Kind::Item => item(ui, d.store, lib, e.id, out),
                _ => subject(ui, d.store, lib, &e.action, out),
            }
        });
        // Texto que continua some aos poucos em vez de acabar no meio da letra.
        if area.content_size.y - area.state.clamped_offset().y > body.height() + 2.0 {
            let end = Rect::from_min_max(pos2(body.left(), body.bottom() - 28.0), body.max);
            theme::gradient(ui.painter(), end, with_alpha(SHELL, 0.0), SHELL, false);
        }
    });
    let foot = Rect::from_min_max(pos2(r.left() + PAD, r.bottom() - DO_H), pos2(r.right() - S4, r.bottom()));
    ui.scope_builder(UiBuilder::new().max_rect(foot).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = S2;
        buttons(ui, d, e, out);
    });
}

/// A arte no painel todo, sumindo antes do texto. Devolve onde o texto continua.
fn portrait(ui: &egui::Ui, store: &Store, e: &Entry, r: Rect) -> f32 {
    let p = ui.painter();
    let frame = r.shrink2(vec2(1.0, 1.0));
    if let Some(a) = store.detail(e.id).and_then(|d| d.art.card.clone()) {
        // À direita, para o nome nunca cair no rosto.
        let w = r.width() * 0.76;
        let at = Rect::from_min_size(pos2(frame.right() - w, frame.top() - w * 0.06), vec2(w, w * 1.374));
        views::paint_cover_faded(ui, &store.asset_uri(&a), at, frame, vec2(0.5, 0.0), Color32::WHITE, 0.3);
    } else if let Some(i) = &e.icon {
        let s = (r.height() * 0.5).min(220.0);
        views::paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(r.center().x, r.top() + s * 0.6), Vec2::splat(s)), Color32::WHITE);
    }
    let y = r.top() + (r.height() - DO_H) - 168.0;
    let mid = Rect::from_min_max(pos2(frame.left(), y - 60.0), pos2(frame.right(), y + 70.0));
    theme::gradient(p, mid, with_alpha(SHELL, 0.0), with_alpha(SHELL, 0.92), false);
    theme::gradient(p, Rect::from_min_max(pos2(frame.left(), mid.bottom()), frame.max), with_alpha(SHELL, 0.92), SHELL, false);
    let x = r.left() + PAD;
    text_elided(p, pos2(x, y), &e.label, FontId::new(24.0, theme::strong()), STAR, r.width() - 2.0 * PAD);
    y + 36.0
}

/// O objeto inteiro à direita, o nome à esquerda.
fn object(ui: &egui::Ui, store: &Store, e: &Entry, r: Rect) -> f32 {
    let s = 104.0;
    let pic = Rect::from_min_size(pos2(r.left() + PAD, r.top() + PAD), Vec2::splat(s));
    let p = ui.painter();
    let detail = match e.kind {
        Kind::Weapon => store.weapon_detail(e.id).and_then(|w| w.art.clone()),
        Kind::Echo => store.echo_detail(e.id).and_then(|w| w.art.clone()),
        _ => None,
    };
    match detail.or_else(|| e.icon.clone()).filter(|i| store.has_asset(i)) {
        Some(i) => {
            p.rect_filled(pic, R_PANEL, CONTROL);
            if e.kind == Kind::Weapon {
                theme::gradient_rounded(p, pic, R_PANEL, with_alpha(e.tint, 0.0), with_alpha(e.tint, 0.16), false);
                views::paint_object(ui, &store.asset_uri(&i), pic.shrink(8.0), Color32::WHITE);
            } else {
                let pad = if e.kind == Kind::Sonata { 20.0 } else { 0.0 };
                views::paint_rounded_image(ui, &store.asset_uri(&i), pic.shrink(pad), R_PANEL);
            }
            p.rect_stroke(pic, R_PANEL, Stroke::new(1.0, LINE), StrokeKind::Inside);
        }
        None => picture(ui, store, e, pic),
    }
    let x = pic.right() + 20.0;
    let w = r.right() - PAD - x;
    let mut job = egui::text::LayoutJob::simple(e.label.clone(), FontId::new(20.0, theme::strong()), STAR, w);
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    let name = p.layout_job(job);
    let en = e.en.as_ref().map(|n| p.layout_no_wrap(n.clone(), FontId::proportional(FS_LABEL), FAINT));
    let h = name.size().y + 24.0 + en.as_ref().map_or(0.0, |g| g.size().y + 4.0);
    let mut y = pic.center().y - h / 2.0;
    let step = name.size().y + 6.0;
    p.galley(pos2(x, y), name, STAR);
    y += step;
    text_elided(p, pos2(x, y), &e.sub, FontId::proportional(FS_CONTROL), TEXT, w);
    if let Some(g) = en {
        text_elided(p, pos2(x, y + 20.0), g.text(), FontId::proportional(FS_LABEL), FAINT, w);
    }
    pic.bottom() + 20.0
}

/// Telas e ações: o que fazem e como fazer sem a busca.
fn plain(ui: &mut egui::Ui, e: &Entry, r: Rect, out: &mut Vec<Action>) {
    let p = ui.painter();
    let c = pos2(r.center().x, r.top() + r.height() * 0.34);
    theme::paint_icon(p, c, e.glyph, 40.0, TEXT);
    p.text(c + vec2(0.0, 48.0), Align2::CENTER_CENTER, &e.label, FontId::new(20.0, theme::strong()), STAR);
    let g = p.layout(e.sub.clone(), FontId::proportional(FS_BODY), MUTED, r.width() - 4.0 * PAD);
    let y = c.y + 70.0;
    let h = g.size().y;
    p.galley(pos2(c.x - g.size().x / 2.0, y), g, MUTED);
    let line = Rect::from_center_size(pos2(c.x, y + h + 36.0), vec2(r.width(), 30.0));
    let text = if e.kind == Kind::Screen { "Abrir" } else { "Fazer" };
    let w = 92.0 + e.keys.map_or(0.0, |k| 30.0 * k.split('+').count() as f32);
    ui.scope_builder(UiBuilder::new().max_rect(Rect::from_center_size(line.center(), vec2(w, 30.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = S1;
        if pill_small(ui, &with_icon(theme::icon::ENTER, text), Btn::Primary, true).clicked() {
            out.push(e.action.clone());
        }
        if let Some(k) = e.keys {
            ui.add_space(S2);
            for part in k.split('+') {
                views::keycap(ui, if part.is_empty() { "+" } else { part });
                if part.is_empty() {
                    break;
                }
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Peças
// ---------------------------------------------------------------------------

/// "Combina com": um rótulo na coluna da esquerda e o valor ao lado.
fn fact(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(vec2(112.0, 30.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(FS_LABEL), MUTED);
        add(ui);
    });
}

fn say(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(FS_BODY).color(TEXT));
}

/// Retratos clicáveis, com o que sobra em número.
fn faces(ui: &mut egui::Ui, store: &Store, lib: &Library, ids: &[u32], max: usize, out: &mut Vec<Action>) {
    for r in ids.iter().filter_map(|id| lib.resonator(*id)).take(max) {
        let (c, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
        views::ui::named(&resp, true, loc(&r.name));
        let tint = element_color(&views::element_key(lib, r));
        views::avatar(ui, store, c.shrink(1.0), r.icon.as_deref(), with_alpha(tint, if resp.hovered() { 1.0 } else { 0.55 }));
        if views::action_tip(resp, loc(&r.name), None).clicked() {
            out.push(Action::Go(View::Resonator(r.id)));
        }
    }
    if ids.len() > max {
        ui.label(RichText::new(format!("+{}", ids.len() - max)).size(FS_LABEL).color(MUTED));
    }
}

/// Um item com nome, que leva a ele.
fn jump(ui: &mut egui::Ui, store: &Store, icon: Option<&str>, name: &str) -> bool {
    if let Some(i) = icon.filter(|i| store.has_asset(i)) {
        let (c, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        ui.painter().rect_filled(c, R_CONTROL, CONTROL);
        views::paint_rounded_image(ui, &store.asset_uri(i), c.shrink(2.0), R_CONTROL);
    } else {
        // O link tem 4 px de folga: o nome começa onde os outros valores começam.
        ui.add_space(-4.0);
    }
    link(ui, name).clicked()
}

fn rich(ui: &mut egui::Ui, text: &str) {
    views::rich_text(ui, text, FS_CONTROL, TEXT, egui::FontFamily::Proportional);
}

// ---------------------------------------------------------------------------
// Uma resposta por tipo
// ---------------------------------------------------------------------------

fn person(ui: &mut egui::Ui, d: &Deck, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let Some(r) = lib.resonator(id) else { return };
    let store = d.store;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if let Some(e) = views::element(lib, r.element_id) {
            views::small_icon(ui, store, e.icon.as_deref(), 16.0);
            say(ui, loc(&e.name));
            ui.add_space(S2);
        }
        if let Some(t) = views::weapon(lib, r.weapon_type_id) {
            views::small_icon(ui, store, t.icon.as_deref(), 16.0);
            say(ui, loc(&t.name));
            ui.add_space(S2);
        }
        ui.label(RichText::new("★".repeat(r.rarity as usize)).size(FS_LABEL).color(rarity_color(r.rarity)));
        let have = crate::roster::get(ui.ctx(), store, d.entered);
        if have.has(id) {
            ui.add_space(S2);
            ui.label(RichText::new(have.sequence(id).map_or("Você tem".to_owned(), |s| format!("Você tem · S{s}"))).size(FS_LABEL).color(TEXT));
        }
    });
    ui.add_space(S1);
    let Some(det) = store.detail(id) else { return };
    let mut mates: Vec<u32> = vec![];
    for m in det.team.iter().flat_map(|t| &t.slots).flat_map(|s| std::iter::once(&s.main).chain(&s.alternatives)) {
        if *m != id && !mates.contains(m) && lib.resonator(*m).is_some() {
            mates.push(*m);
        }
    }
    if !mates.is_empty() {
        fact(ui, "Combina com", |ui| faces(ui, store, lib, &mates, 6, out));
    }
    if let Some(w) = det.recommended_weapons.first().and_then(|w| lib.weapon(*w)) {
        let own = store.signature_weapon(r, &det).is_some();
        fact(ui, if own { "Arma de assinatura" } else { "Arma indicada" }, |ui| {
            if jump(ui, store, w.icon.as_deref(), loc(&w.name)) {
                out.push(Action::Go(View::Weapon(w.id)));
            }
        });
    }
}

fn weapon(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let Some(d) = store.weapon_detail(id) else { return };
    let stats: Vec<String> = d.stats.iter().filter_map(|s| s.levels.last().map(|l| format!("{} {}", s.name, views::resonator::stat_text(l)))).collect();
    if let Some(l) = d.stats.iter().filter_map(|s| s.levels.last()).map(|l| l.level).max() {
        fact(ui, &format!("No nível {l}"), |ui| say(ui, &stats.join("  ·  ")));
    }
    let usage = store.usage();
    if let Some(u) = usage.get(&id).filter(|u| !u.recommended_by.is_empty()) {
        fact(ui, "Indicada para", |ui| faces(ui, store, lib, &u.recommended_by, 7, out));
    }
    if let Some(t) = &d.passive {
        ui.add_space(S1);
        if let Some(n) = &d.passive_name {
            ui.label(RichText::new(n).family(theme::strong()).size(FS_BODY).color(STAR));
        }
        rich(ui, &views::weapons::at_rank(t, 0));
    }
}

fn echo(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let Some(e) = lib.echo(id) else { return };
    for (i, s) in e.sonatas.iter().filter_map(|s| lib.sonata(*s)).enumerate() {
        fact(ui, if i == 0 { "Sonata" } else { "" }, |ui| {
            if jump(ui, store, s.icon.as_deref(), loc(&s.name)) {
                out.push(Action::OpenSonata(s.id));
            }
        });
    }
    if let Some(m) = lib.monster_of(e) {
        fact(ui, "Quem deixa", |ui| {
            if jump(ui, store, m.icon.as_deref(), loc(&m.name)) {
                out.push(Action::OpenMonster(m.id));
            }
        });
    }
    if let Some(t) = store.echo_detail(id).and_then(|d| d.skill_short.clone().or_else(|| d.skill.clone())) {
        ui.add_space(S1);
        rich(ui, &t);
    }
}

fn sonata(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let Some(s) = lib.sonata(id) else { return };
    views::sonata_effects(ui, &s.effects, MUTED);
    ui.add_space(S2);
    let list: Vec<_> = lib.echoes.iter().filter(|e| e.sonatas.contains(&id) && e.icon.as_ref().is_some_and(|i| store.has_asset(i))).collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for e in list.iter().take(20) {
            let (c, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
            views::ui::named(&resp, true, loc(&e.name));
            ui.painter().rect_filled(c, R_CONTROL, CONTROL);
            if let Some(i) = &e.icon {
                views::paint_rounded_image(ui, &store.asset_uri(i), c, R_CONTROL);
            }
            ui.painter().rect_stroke(c, R_CONTROL, Stroke::new(1.0, if resp.hovered() { MUTED } else { LINE }), StrokeKind::Inside);
            if views::action_tip(resp, loc(&e.name), None).clicked() {
                out.push(Action::Go(View::Echo(e.id)));
            }
        }
    });
}

fn monster(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let Some(m) = lib.monster(id) else { return };
    let strong = lib.resists(m);
    if !strong.is_empty() {
        fact(ui, "Resiste mais a", |ui| {
            for e in strong {
                views::small_icon(ui, store, e.icon.as_deref(), 18.0);
                say(ui, loc(&e.name));
                ui.add_space(S1);
            }
        });
    }
    if let Some(e) = lib.echo_of(m) {
        fact(ui, "Deixa o Echo", |ui| {
            if jump(ui, store, e.icon.as_deref(), loc(&e.name)) {
                out.push(Action::Go(View::Echo(e.id)));
            }
        });
    }
    let drops: Vec<_> = lib.items.iter().filter(|i| views::places::monster_of_item(lib, i.id).and_then(|x| lib.monster(x)).is_some_and(|x| x.name == m.name)).collect();
    for (n, i) in drops.iter().enumerate() {
        fact(ui, if n == 0 { "Deixa o material" } else { "" }, |ui| {
            let cost = tethys_sync::model::ItemCost { id: i.id, count: 0, rarity: i.rarity, icon: i.icon.clone() };
            let (c, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            views::farm::paint_mat(ui, store, &cost, c, false, 0.0);
            say(ui, loc(&i.name));
        });
    }
    if let Some(t) = &m.description {
        ui.add_space(S1);
        rich(ui, t);
    }
}

fn item(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, out: &mut Vec<Action>) {
    let at = views::places::of_item(lib, id);
    if at.is_empty() {
        ui.label(RichText::new("A sua biblioteca ainda não diz onde conseguir. Sincronize para saber.").size(FS_BODY).color(MUTED));
    }
    for (i, p) in at.iter().enumerate() {
        fact(ui, if i == 0 { "Onde conseguir" } else { "" }, |ui| say(ui, p));
    }
    let usage = store.usage();
    let Some(u) = usage.get(&id) else { return };
    if !u.resonators.is_empty() {
        ui.add_space(S1);
        fact(ui, "Quem usa", |ui| faces(ui, store, lib, &u.resonators, 7, out));
    }
    if !u.weapons.is_empty() {
        fact(ui, "Armas", |ui| say(ui, &views::plural(u.weapons.len(), "arma pede", "armas pedem")));
    }
}

/// Um assunto do Arquivo: as primeiras vozes, para ouvir dali.
fn subject(ui: &mut egui::Ui, store: &Store, lib: &Library, action: &Action, out: &mut Vec<Action>) {
    let (Action::Go(View::Archive(key)), Some(a)) = (action, store.archive()) else { return };
    let Some(s) = a.find(key).map(|i| &a.subjects[i]) else { return };
    for (i, v) in s.voices.iter().enumerate().take(4) {
        let Some(r) = lib.resonator(v.who) else { continue };
        let w = ui.available_width();
        let text = v.text.replace("**", "").replace('\n', " ");
        let mut job = egui::text::LayoutJob::simple(text, FontId::proportional(FS_CONTROL), TEXT, w - 42.0);
        job.wrap.max_rows = 3;
        job.wrap.overflow_character = Some('…');
        let g = ui.painter().layout_job(job);
        let (c, resp) = ui.allocate_exact_size(vec2(w, g.size().y + 26.0), Sense::click());
        views::ui::named(&resp, true, loc(&r.name));
        if resp.hovered() {
            ui.painter().rect_filled(c.expand2(vec2(S2, 2.0)), R_CONTROL, with_alpha(STAR, 0.05));
        }
        views::avatar(ui, store, Rect::from_min_size(c.min + vec2(0.0, 2.0), Vec2::splat(30.0)), r.icon.as_deref(), with_alpha(element_color(&views::element_key(lib, r)), 0.6));
        ui.painter().text(c.min + vec2(42.0, 0.0), Align2::LEFT_TOP, loc(&r.name), FontId::new(FS_LABEL, theme::strong()), STAR);
        ui.painter().galley(c.min + vec2(42.0, 18.0), g, TEXT);
        if resp.clicked() {
            out.push(Action::Hear { key: key.clone(), voice: i });
        }
    }
}

// ---------------------------------------------------------------------------
// O que dá para fazer
// ---------------------------------------------------------------------------

fn buttons(ui: &mut egui::Ui, d: &mut Deck, e: &Entry, out: &mut Vec<Action>) {
    let main = match e.kind {
        Kind::Sonata => "Ver os Echoes",
        Kind::Item if matches!(e.action, Action::OpenMonster(_)) => "Abrir o chefe",
        Kind::Item => "Abrir o plano de farm",
        Kind::Archive => "Ouvir no Arquivo",
        _ => "Abrir",
    };
    if pill_small(ui, &with_icon(theme::icon::ENTER, main), Btn::Primary, true).clicked() {
        out.push(e.action.clone());
    }
    match e.kind {
        Kind::Resonator => {
            let place = views::crew::Place::Card;
            let size = views::crew::size(ui.painter(), e.id, place);
            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
            views::crew::control(ui, d.store, out, e.id, r.min, place, Rect::from_center_size(r.center(), Vec2::splat(30.0)), 1.0);
            let on = d.farm.get(&e.id).is_some_and(|p| p.tracked);
            if d.store.detail(e.id).is_some_and(|x| views::farm::has_costs(&x)) && views::farm::plan_btn(ui, on).clicked() {
                d.farm.entry(e.id).or_default().tracked = !on;
            }
            let fav = d.favorites.contains(&e.id);
            if views::ui::icon_btn(ui, theme::icon::HEART, if fav { "Tirar dos favoritos" } else { "Favoritar" }, None, true).clicked() {
                out.push(Action::ToggleFavorite(e.id));
            }
        }
        Kind::Weapon => {
            if pill_small(ui, &with_icon(theme::icon::SLIDERS, "Testar na Oficina"), Btn::Ghost, true).clicked() {
                out.push(Action::TryWeapon(e.id));
            }
            let on = d.farm.get(&e.id).is_some_and(|p| p.tracked);
            if d.store.weapon_detail(e.id).is_some_and(|w| !w.ascension.is_empty()) && views::farm::plan_btn(ui, on).clicked() {
                d.farm.entry(e.id).or_default().tracked = !on;
            }
        }
        Kind::Monster if pill_small(ui, &with_icon(theme::icon::SLIDERS, "Enfrentar na Oficina"), Btn::Ghost, true).clicked() => out.push(Action::Face(e.id)),
        _ => {}
    }
}
