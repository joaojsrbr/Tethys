//! Bancada: cabeçalho da build, personagem e arma, os encaixes, as sonatas, a soma dos atributos
//! dos ecos e a ordem das habilidades.

use super::draft::{self, Draft};
use super::*;
use crate::views::teams::{pill, segmented, Btn};

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, narrow: bool) {
    header(ui, cx, st, env, d, narrow);
    ui.add_space(S4);
    core_cards(ui, cx, st, env, d);
    ui.add_space(S5);
    slots_block(ui, cx, st, env, d);
    ui.add_space(S5);
    sums_block(ui, env, d);
    if env.guide.as_ref().is_some_and(|g| !g.skills.is_empty()) {
        ui.add_space(S5);
        skills_block(ui, cx, env, d);
    }
}

/// "17.001 curtidas" / "1 guia".
fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", fmt_thousands(n), if n == 1 { one } else { many })
}

/// Data (UTC) no formato dd/mm/aaaa.
fn date(unix: i64) -> String {
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{day:02}/{m:02}/{y}")
}

fn header(ui: &mut egui::Ui, _cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft, narrow: bool) {
    let changes = draft::diff_count(d, &env.base);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            kicker(ui, "Minha build");
            ui.label(RichText::new(loc(&env.r.name)).size(FS_PAGE).family(theme::display()).color(STAR));
        });
        if narrow {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_tip(pill(ui, "Trocar Resonator", Btn::Ghost, true), "Abrir a lista de Resonators", None).clicked() {
                    st.open_sheet(SheetKind::Resonator, env.now, None);
                }
            });
        }
    });
    let src = match &env.guide {
        Some(g) if env.has_guide() => {
            let mut s = format!("Ponto de partida: guia mais curtido entre {} na plataforma oficial da Kuro", plural(g.guides as u64, "guia", "guias"));
            if let Some(a) = &g.author {
                s += &format!(" · por **{a}**");
            }
            s += &format!(" · {}", plural(g.likes as u64, "curtida", "curtidas"));
            if let Some(m) = g.modified {
                s += &format!(" · {}", date(m));
            }
            s
        }
        _ => "Nenhum guia deste Resonator veio da plataforma oficial da Kuro: build montada do zero.".into(),
    };
    rich_text(ui, &src, FS_LABEL, MUTED, egui::FontFamily::Proportional);
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        if let Some(b) = st.confirm_base {
            ui.label(RichText::new(format!("Trocar a base descarta {}.", plural(changes as u64, "mudança", "mudanças"))).color(TEXT).size(FS_CONTROL));
            if pill(ui, "Trocar", Btn::Primary, true).clicked() {
                if let Some(g) = &env.guide {
                    *d = draft::carry(d, draft::guide_draft(env.lib, env.es, g, b));
                }
                st.confirm_base = None;
            }
            if pill(ui, "Cancelar", Btn::Ghost, true).clicked() {
                st.confirm_base = None;
            }
            return;
        }
        if let Some(g) = env.guide.as_ref().filter(|g| g.echoes.len() > 1) {
            let cur = d.base.unwrap_or(0).min(g.echoes.len() - 1);
            if let Some(i) = segmented(ui, "builds_base", &["Principal", "Alternativa"], cur) {
                if changes > 0 {
                    st.confirm_base = Some(i);
                } else {
                    *d = draft::carry(d, draft::guide_draft(env.lib, env.es, g, i));
                }
            }
        }
        // Situação: igual ao guia, editada (com quantas mudanças) ou em branco.
        let (text, c) = if changes > 0 {
            (format!("Editada · {}", plural(changes as u64, "mudança", "mudanças")), STAR)
        } else if env.has_guide() {
            ("Igual à do guia".to_string(), MUTED)
        } else {
            ("Em branco".to_string(), MUTED)
        };
        let g = ui.painter().layout_no_wrap(text, FontId::proportional(FS_CONTROL), c);
        let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 34.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 17.0, with_alpha(BASE, 0.6), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
        p.circle_filled(pos2(r.left() + 14.0, r.center().y), 3.0, if changes > 0 { STAR } else { FAINT });
        p.galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, c);
        if changes > 0 {
            let label = if env.has_guide() { "Restaurar a do guia" } else { "Limpar" };
            if action_tip(pill(ui, label, Btn::Ghost, true), "Volta às escolhas da base; o nível e os sub-atributos de cada eco ficam", None).clicked() {
                *d = draft::carry(d, env.base.clone());
            }
        }
    });
}

/// Cartão de seleção (personagem ou arma) com hover e estado ligado.
fn core_card(ui: &mut egui::Ui, id: egui::Id, w: f32, on: bool, paint: impl FnOnce(&egui::Ui, Rect, f32)) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(w, 78.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let p = ui.painter();
    p.rect(rect, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.4), k)), egui::StrokeKind::Inside);
    paint(ui, rect, k);
    let p = ui.painter();
    crate::views::chevron(p, pos2(rect.right() - 16.0, rect.center().y), 0.0, mix(FAINT, STAR, k.max(hov)));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn core_cards(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &Draft) {
    // Tela estreita: um cartão por linha, para o nome e os atributos da arma não sumirem no "…".
    let compact = theme::compact(ui.ctx());
    let w = if compact { ui.available_width() } else { ((ui.available_width() - S3) / 2.0).floor() };
    let body = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        let r = env.r;
        let tint = env.tint();
        let el = env.lib.element(r.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default();
        let resp = core_card(ui, egui::Id::unique(("builds_core", "char")), w, st.target == Target::Char, |ui, rect, _| {
            let ar = Rect::from_center_size(pos2(rect.left() + 39.0, rect.center().y), Vec2::splat(52.0));
            avatar(ui, cx.store, ar, r.icon.as_deref(), tint);
            let tx = ar.right() + S3;
            let p = ui.painter();
            p.text(pos2(tx, rect.top() + 16.0), Align2::LEFT_TOP, "PERSONAGEM", FontId::proportional(FS_LABEL - 2.0), FAINT);
            text_elided(p, pos2(tx, rect.top() + 30.0), loc(&r.name), FontId::new(FS_BODY, theme::strong()), STAR, rect.right() - tx - 30.0);
            let g = p.layout_no_wrap(format!("{el}  "), FontId::proportional(FS_LABEL), tint);
            let gw = g.size().x;
            p.galley(pos2(tx, rect.top() + 50.0), g, tint);
            p.text(pos2(tx + gw, rect.top() + 50.0), Align2::LEFT_TOP, stars(r.rarity), FontId::proportional(FS_LABEL), theme::rarity_color(r.rarity));
        });
        if resp.clicked() {
            st.set_target(Target::Char, env.now);
        }
        let w_lib = d.weapon.and_then(|id| env.lib.weapon(id));
        let rank = d.weapon.and_then(|id| env.guide.as_ref()?.weapons.iter().position(|x| *x == id));
        let resp = core_card(ui, egui::Id::unique(("builds_core", "weapon")), w, st.target == Target::Weapon, |ui, rect, _| {
            let ar = Rect::from_center_size(pos2(rect.left() + 39.0, rect.center().y), Vec2::splat(52.0));
            let tx = ar.right() + S3;
            match w_lib {
                Some(wp) => {
                    weapon_art(ui, cx.store, wp, ar);
                    let stats = weapon_stats(cx.store, wp.id);
                    let p = ui.painter();
                    let kick = match rank {
                        Some(i) => format!("ARMA · {}ª DO GUIA", i + 1),
                        None => "ARMA".into(),
                    };
                    p.text(pos2(tx, rect.top() + 16.0), Align2::LEFT_TOP, kick, FontId::proportional(FS_LABEL - 2.0), FAINT);
                    text_elided(p, pos2(tx, rect.top() + 30.0), loc(&wp.name), FontId::new(FS_BODY, theme::strong()), STAR, rect.right() - tx - 30.0);
                    let line = stats.iter().take(2).map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(" · ");
                    let g = p.layout_no_wrap(format!("{}  ", stars(wp.rarity)), FontId::proportional(FS_LABEL), theme::rarity_color(wp.rarity));
                    let gw = g.size().x;
                    p.galley(pos2(tx, rect.top() + 50.0), g, theme::rarity_color(wp.rarity));
                    text_elided(p, pos2(tx + gw, rect.top() + 50.0), &line, FontId::proportional(FS_LABEL), MUTED, rect.right() - tx - gw - 30.0);
                }
                None => {
                    crate::views::teams::dashed_rect(ui.painter(), ar.shrink(2.0), Stroke::new(1.0, LINE_STRONG));
                    let p = ui.painter();
                    p.text(pos2(tx, rect.top() + 16.0), Align2::LEFT_TOP, "ARMA", FontId::proportional(FS_LABEL - 2.0), FAINT);
                    p.text(pos2(tx, rect.top() + 30.0), Align2::LEFT_TOP, "Escolher arma", FontId::new(FS_BODY, theme::strong()), TEXT);
                    p.text(pos2(tx, rect.top() + 50.0), Align2::LEFT_TOP, "nenhuma escolhida", FontId::proportional(FS_LABEL), MUTED);
                }
            }
        });
        if resp.clicked() {
            st.set_target(Target::Weapon, env.now);
        }
    };
    if compact {
        ui.vertical(body);
    } else {
        ui.horizontal(body);
    }
}

/// Texto em até `rows` linhas; o resto vira "…".
pub fn text_rows(p: &egui::Painter, pos: Pos2, text: &str, font: FontId, color: Color32, max_w: f32, rows: usize) -> Rect {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, max_w.max(10.0));
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    let g = p.layout_job(job);
    let r = Rect::from_min_size(pos, g.size());
    p.galley(pos, g, color);
    r
}

fn slot_key(s: &draft::Slot) -> String {
    format!("{:?}|{:?}|{:?}", s.echo, s.sonata, s.main)
}

fn slots_block(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut BuildsState, env: &Env, d: &mut Draft) {
    let total = draft::total_cost(env.lib, d);
    let limit = env.es.map(|e| e.total_cost);
    let over = limit.is_some_and(|l| total > l);
    block_head(ui, "Formação de ecos", "Encaixes", Some("Clique num encaixe para escolher o eco, o nível, os atributos e a sonata"), |ui| {
        // Custo: total grande, o limite do jogo e o custo de cada encaixe.
        let costs = d.slots.iter().map(|s| draft::slot_cost(env.lib, s).to_string()).collect::<Vec<_>>().join(" · ");
        let sub = match limit {
            Some(l) => format!("de {l} · {costs}"),
            None => costs,
        };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                kicker(ui, "Custo dos ecos");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(sub).size(FS_LABEL).color(MUTED).monospace());
                    ui.label(RichText::new(total.to_string()).size(FS_PAGE - 2.0).family(theme::display()).color(if over { LAMENT } else { STAR }));
                });
            });
        });
    });
    ui.add_space(S3);
    // Encaixes em uma linha quando cabem (cards de ≥ 128 px); senão quebram em linhas
    // equilibradas (5 = 3 + 2, nunca um encaixe sozinho embaixo).
    let avail = ui.available_width();
    let n = d.slots.len().max(1) as f32;
    let w = if (avail - S2 * (n - 1.0)) / n >= 128.0 {
        ((avail - S2 * (n - 1.0)) / n).floor()
    } else {
        let fit = ((avail + S2) / (150.0 + S2)).floor().max(1.0);
        let cols = (n / (n / fit).ceil()).ceil();
        ((avail - S2 * (cols - 1.0)) / cols).floor()
    };
    // Encaixe que mudou desde o quadro anterior acende por um instante.
    st.slot_keys.resize(d.slots.len(), (String::new(), -10.0));
    for (i, s) in d.slots.iter().enumerate() {
        let k = slot_key(s);
        if st.slot_keys[i].0 != k {
            let first = st.slot_keys[i].0.is_empty();
            st.slot_keys[i] = (k, if first { -10.0 } else { env.now });
        }
    }
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for i in 0..d.slots.len() {
            if slot_card(ui, cx, st, env, d, i, w) {
                clicked = Some(i);
            }
        }
    });
    if let Some(i) = clicked {
        st.set_target(Target::Slot(i), env.now);
        if d.slots[i].echo.is_none() {
            let son = d.slots[i].sonata;
            st.open_sheet(SheetKind::Echo(i), env.now, son);
        }
    }
    ui.add_space(S3);
    sonata_cards(ui, cx, env, d);
    // Notas: o que impede equipar e o que o guia não diz.
    ui.add_space(S2);
    if let Some(l) = limit.filter(|_| over) {
        note(ui, &format!("Custo {total} passa do limite de {l}: o jogo não deixa equipar essa formação."), LAMENT);
    }
    if let Some(es) = env.es {
        // Custo do guia que o jogo não tem e que a montagem ajustou (ver `draft::fit_costs`).
        let block = env.guide.as_ref().and_then(|g| g.echoes.get(d.base.unwrap_or(0)));
        if let Some(b) = block.filter(|b| b.slots.len() == d.slots.len()) {
            let given: Vec<u8> = b.slots.iter().map(|s| s.cost).collect();
            let fit = draft::fit_costs(Some(es), &given);
            if let Some(i) = (0..given.len()).find(|i| given[*i] != fit[*i] && d.slots[*i].cost == fit[*i]) {
                note(ui, &format!("O guia marca o encaixe {} com custo {}, que o jogo não tem. Ficou com custo {} para caber no limite de {}.", i + 1, given[i], fit[i], es.total_cost), FAINT);
            }
        }
        if let Some(c) = d.slots.iter().map(|s| draft::slot_cost(env.lib, s)).find(|c| es.cost(*c).is_none()) {
            note(ui, &format!("O guia marca um encaixe de custo {c}, que o jogo não tem: escolha um eco para esse encaixe."), SIGNAL);
        }
    } else {
        note(ui, "Sem o sistema de ecos do jogo nesta biblioteca: ligue \"Tabelas do jogo\" em Configurações → Fontes de dados e sincronize para ver atributos, níveis e sub-atributos.", SIGNAL);
    }
    if env.has_guide() && d.slots.iter().any(|s| s.echo.is_none() && s.sonata.is_some()) {
        note(ui, "O guia diz a sonata de cada peça, mas não qual eco: os encaixes vazios esperam a sua escolha.", FAINT);
    }
    note(ui, "O ponto no canto marca o que difere do guia. Tudo fica salvo na sua conta (conta.db).", FAINT);
}

fn slot_card(ui: &mut egui::Ui, cx: &Ctx, st: &BuildsState, env: &Env, d: &Draft, i: usize, w: f32) -> bool {
    let s = &d.slots[i];
    let (rect, _) = ui.allocate_exact_size(vec2(w, 252.0), Sense::hover());
    let resp = ui.interact(rect, egui::Id::unique(("builds_slot", i)), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }
    let on = st.target == Target::Slot(i);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let flash = if env.reduced { 0.0 } else { 1.0 - progress(ui.ctx(), st.slot_keys.get(i).map_or(-10.0, |x| x.1), 0.6) };
    let r = rect.translate(vec2(0.0, -2.0 * hov * (1.0 - k)));
    let e = s.echo.and_then(|id| env.lib.echo(id));
    let so = s.sonata.and_then(|id| env.lib.sonata(id));
    let cost = draft::slot_cost(env.lib, s);
    let p = ui.painter();
    p.rect(
        r,
        R_PANEL,
        mix(mix(mix(PANEL, CONTROL, hov), ACTIVE, k), with_alpha(STAR, 0.10), flash * 0.6),
        Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.55), k.max(flash * 0.5))),
        egui::StrokeKind::Inside,
    );
    p.text(pos2(r.left() + 10.0, r.top() + 10.0), Align2::LEFT_TOP, format!("{:02}", i + 1), FontId::monospace(FS_LABEL - 1.0), mix(FAINT, STAR, k));
    p.text(pos2(r.right() - 10.0, r.top() + 10.0), Align2::RIGHT_TOP, format!("C{cost}"), FontId::monospace(FS_LABEL - 1.0), FAINT);
    if draft::slot_changed(s, env.base.slots.get(i)) {
        p.circle_filled(pos2(r.right() - 34.0, r.top() + 16.0), 2.5, with_alpha(STAR, 0.85));
    }
    // Arte: o eco, ou a sonata pedida (apagada), ou "+".
    let a = (w - 28.0).min(96.0);
    let ar = Rect::from_center_size(pos2(r.center().x, r.top() + 32.0 + a / 2.0), Vec2::splat(a));
    match (e, so) {
        (Some(e), _) => echo_art(ui, cx.store, e, ar, Color32::WHITE),
        (None, Some(so)) => {
            crate::views::teams::dashed_rect(ui.painter(), ar.shrink(4.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.5), hov)));
            if let Some(icon) = &so.icon {
                paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(ar.center(), Vec2::splat(a * 0.36)), with_alpha(Color32::WHITE, 0.55 + 0.35 * hov));
            }
        }
        (None, None) => {
            crate::views::teams::dashed_rect(ui.painter(), ar.shrink(4.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.5), hov)));
            ui.painter().text(ar.center(), Align2::CENTER_CENTER, "+", FontId::proportional(24.0), mix(FAINT, STAR, hov));
        }
    }
    let p = ui.painter();
    let x = r.left() + 10.0;
    let tw = r.width() - 20.0;
    let mut y = ar.bottom() + 10.0;
    let (name, nc) = match e {
        Some(e) => (loc(&e.name).to_string(), STAR),
        None if so.is_some() => ("Escolher eco".to_string(), TEXT),
        None => ("Encaixe livre".to_string(), MUTED),
    };
    text_elided(p, pos2(x, y), &name, FontId::new(FS_CONTROL, theme::strong()), nc, tw);
    y += 20.0;
    // Atributo principal (na cor do elemento, quando é bônus de elemento) em até duas linhas.
    let st_main = env.es.and_then(|es| draft::main_stat(es, cost, s.main.as_deref()));
    let label = s.main.as_deref().map_or("Sem atributo".to_string(), |k| draft::stat_label(env.lib, k));
    let lc = draft::element_of_key(s.main.as_deref().unwrap_or("")).and_then(|id| env.lib.element(id)).map_or(if s.main.is_some() { TEXT } else { FAINT }, |el| element_color(&el.key));
    text_rows(p, pos2(x, y), &label, FontId::proportional(FS_LABEL), lc, tw, 2);
    y += 32.0;
    if let Some(es) = env.es {
        let mut parts = vec![];
        if let Some(m) = st_main {
            parts.push(draft::fmt(es.value(m, s.level), m.pct));
        }
        if let Some(c) = es.cost(cost) {
            parts.push(format!("{} {}", draft::stat_label(env.lib, &c.fixed.key), draft::fmt(es.value(&c.fixed, s.level), c.fixed.pct)));
        }
        text_elided(p, pos2(x, y), &parts.join(" · "), FontId::monospace(FS_LABEL - 1.0), MUTED, tw);
        y += 18.0;
        let open = es.open_subs(s.level);
        let filled = draft::open_subs(es, s).iter().filter(|x| x.value.is_some()).count();
        p.text(pos2(x, y), Align2::LEFT_TOP, format!("+{}", s.level), FontId::monospace(FS_LABEL - 1.0), TEXT);
        p.text(pos2(r.right() - 10.0, y), Align2::RIGHT_TOP, format!("{filled}/{open} sub"), FontId::monospace(FS_LABEL - 1.0), if filled > 0 { TEXT } else { FAINT });
    }
    // Sonata no pé do card.
    let sy = r.bottom() - 22.0;
    p.hline(r.left() + 10.0..=r.right() - 10.0, sy - 8.0, Stroke::new(1.0, LINE));
    match so {
        Some(so) => {
            if let Some(icon) = &so.icon {
                paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(pos2(x + 8.0, sy + 6.0), Vec2::splat(16.0)), Color32::WHITE);
            }
            text_elided(ui.painter(), pos2(x + 22.0, sy - 1.0), loc(&so.name), FontId::proportional(FS_LABEL - 1.0), TEXT, tw - 22.0);
        }
        None => {
            p.text(pos2(x, sy - 1.0), Align2::LEFT_TOP, "sem sonata", FontId::proportional(FS_LABEL - 1.0), FAINT);
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let title = format!("Encaixe {:02} · custo {cost}", i + 1);
    let body = format!("{name} · {label}");
    let hint = if e.is_none() { "Clique para escolher o eco" } else { "Clique para editar no inspetor" };
    rich_tip(resp, Some(&title), &name, &body, Some(hint)).clicked()
}

/// Andamento de cada sonata da formação: peças planejadas × com eco, e os efeitos que acendem.
fn sonata_cards(ui: &mut egui::Ui, cx: &Ctx, env: &Env, d: &Draft) {
    let mut by: Vec<(u32, u32, u32)> = vec![]; // (sonata, planejadas, com eco)
    for s in &d.slots {
        let Some(sid) = s.sonata else { continue };
        match by.iter_mut().find(|x| x.0 == sid) {
            Some(x) => {
                x.1 += 1;
                x.2 += u32::from(s.echo.is_some());
            }
            None => by.push((sid, 1, u32::from(s.echo.is_some()))),
        }
    }
    by.sort_by_key(|x| std::cmp::Reverse(x.1));
    if by.is_empty() {
        note(ui, "Nenhuma sonata na formação ainda: escolha os ecos e a sonata de cada peça.", MUTED);
        return;
    }
    for (sid, planned, real) in by {
        let Some(so) = env.lib.sonata(sid) else { continue };
        egui::Frame::new().fill(with_alpha(PANEL, 0.7)).stroke(Stroke::new(1.0, LINE)).corner_radius(R_PANEL).inner_margin(S3 as i8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = S3;
                small_icon(ui, cx.store, so.icon.as_deref(), 40.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = S1;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(loc(&so.name)).family(theme::strong()).color(STAR).size(FS_CONTROL + 1.0));
                        ui.label(RichText::new(format!("{real}/{planned}")).monospace().size(FS_LABEL).color(MUTED)).on_hover_text(format!("{real} com eco escolhido, {planned} na formação"));
                    });
                    // Trilho de peças: cheia = com eco, contorno forte = planejada; os limiares
                    // de efeito levam o número.
                    let th: Vec<u32> = so.effects.iter().filter_map(|e| e.pieces).collect();
                    let max = th.iter().copied().chain([planned, 1]).max().unwrap_or(1);
                    let (tr, _) = ui.allocate_exact_size(vec2((max as f32) * 30.0, 22.0), Sense::hover());
                    let p = ui.painter();
                    for n in 1..=max {
                        let cr = Rect::from_min_size(pos2(tr.left() + (n - 1) as f32 * 30.0, tr.top() + 2.0), vec2(24.0, 6.0));
                        let (fill, stroke) = if n <= real {
                            (STAR, Stroke::NONE)
                        } else if n <= planned {
                            (with_alpha(STAR, 0.08), Stroke::new(1.0, with_alpha(STAR, 0.6)))
                        } else {
                            (with_alpha(STAR, 0.04), Stroke::new(1.0, LINE_STRONG))
                        };
                        p.rect(cr, 3.0, fill, stroke, egui::StrokeKind::Inside);
                        if th.contains(&n) {
                            p.text(pos2(cr.left(), cr.bottom() + 2.0), Align2::LEFT_TOP, n.to_string(), FontId::monospace(FS_LABEL - 2.0), if planned >= n { STAR } else { FAINT });
                        }
                    }
                    for e in &so.effects {
                        let reached = e.pieces.is_some_and(|n| planned >= n);
                        let head = e.pieces.map_or("—".to_string(), |n| format!("**{n} peças** "));
                        let (text, _) = unfilled_params(&e.text);
                        let c = if reached { TEXT } else { FAINT };
                        rich_text(ui, &format!("{head}{text}"), FS_LABEL, c, egui::FontFamily::Proportional);
                    }
                });
            });
        });
        ui.add_space(S2);
    }
}

fn sums_block(ui: &mut egui::Ui, env: &Env, d: &Draft) {
    let Some(es) = env.es else { return };
    let rows = draft::sums(env.lib, es, d);
    let n = draft::subs_filled(es, d);
    let note_s = format!("Principal e fixo no nível de cada eco, mais {n} {}", if n == 1 { "sub-atributo preenchido" } else { "sub-atributos preenchidos" });
    block_head(ui, "Atributos dos ecos", "Soma da formação", Some(&note_s), |_| {});
    ui.add_space(S3);
    if rows.is_empty() {
        note(ui, "Escolha os atributos dos ecos para ver a soma.", MUTED);
        return;
    }
    let w = fill_width(ui.available_width(), 188.0, S2);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        for row in &rows {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 78.0), Sense::hover());
            let p = ui.painter();
            p.rect(rect, R_CONTROL, with_alpha(PANEL, 0.7), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
            let label = draft::stat_label(env.lib, &row.key);
            let lc = row.element_id.and_then(|id| env.lib.element(id)).map_or(MUTED, |el| element_color(&el.key));
            text_elided(p, pos2(rect.left() + 10.0, rect.top() + 9.0), &label, FontId::proportional(FS_LABEL), lc, rect.width() - 20.0);
            p.text(pos2(rect.left() + 10.0, rect.top() + 26.0), Align2::LEFT_TOP, draft::fmt(row.total, row.pct), FontId::new(FS_READOUT, theme::display()), STAR);
            let parts: Vec<String> = [("principal", row.main), ("fixo", row.fixed), ("sub", row.sub)].iter().filter(|(_, v)| *v > 0.0).map(|(k, v)| format!("{k} {}", draft::fmt(*v, row.pct))).collect();
            text_elided(p, pos2(rect.left() + 10.0, rect.top() + 56.0), &parts.join(" · "), FontId::monospace(FS_LABEL - 2.0), FAINT, rect.width() - 20.0);
            rich_tip(resp, Some("Soma dos ecos"), &label, &parts.join(" · "), None);
        }
    });
    ui.add_space(S2);
    note(ui, "Só os ecos: sem o atributo base do personagem, da arma nem os efeitos de sonata.", FAINT);
}

fn skills_block(ui: &mut egui::Ui, cx: &Ctx, env: &Env, d: &mut Draft) {
    let Some(g) = &env.guide else { return };
    let max = env.max_skill();
    block_head(ui, "Níveis de habilidade", "Ordem de subida", Some("Clique ou arraste nos segmentos · o ponto embaixo marca o nível do guia"), |_| {});
    ui.add_space(S3);
    d.skills.resize(g.skills.len(), 0);
    for (i, s) in g.skills.iter().enumerate() {
        let kind_pt = draft::skill_kind_pt(&s.kind);
        let sk = kind_pt.and_then(|k| env.detail.as_ref()?.skills.iter().find(|x| x.kind == k).cloned());
        let lv = d.skills[i];
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().circle(ir.center(), 18.0, CONTROL, Stroke::new(1.0, LINE));
            if let Some(icon) = sk.as_ref().and_then(|x| x.icon.as_deref()) {
                paint_icon(ui, &cx.store.asset_uri(icon), ir.shrink(6.0), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let w = ui.available_width();
                let (hr, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
                let p = ui.painter();
                let ty = format!("{:02}  {}", i + 1, kind_pt.unwrap_or(&s.kind));
                p.text(hr.left_center(), Align2::LEFT_CENTER, ty, FontId::proportional(FS_CONTROL), TEXT);
                let lvl = match s.level {
                    Some(gl) if gl != lv => format!("Nv. {lv} · guia {gl}"),
                    _ => format!("Nv. {lv}"),
                };
                p.text(hr.right_center(), Align2::RIGHT_CENTER, lvl, FontId::monospace(FS_LABEL), STAR);
                // Segmentos: um por nível; clique ou arraste define o nível.
                let (tr, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag());
                let seg = tr.width() / max as f32;
                let hover_lv = resp.hover_pos().map(|p| (((p.x - tr.left()) / seg).floor() as u32 + 1).min(max));
                if resp.clicked() || resp.dragged() {
                    if let Some(pp) = resp.interact_pointer_pos() {
                        d.skills[i] = (((pp.x - tr.left()) / seg).floor() as u32 + 1).clamp(0, max);
                    }
                }
                let p = ui.painter();
                for k in 0..max {
                    let sr = Rect::from_min_size(pos2(tr.left() + k as f32 * seg + 1.0, tr.top() + 2.0), vec2(seg - 3.0, 8.0));
                    let filled = k < d.skills[i];
                    let hl = hover_lv.is_some_and(|h| k < h);
                    let c = if filled { STAR } else if hl { with_alpha(STAR, 0.25) } else { with_alpha(STAR, 0.07) };
                    p.rect_filled(sr, 2.0, c);
                    if s.level == Some(k + 1) {
                        p.circle_filled(pos2(sr.center().x, sr.bottom() + 5.0), 2.0, MUTED);
                    }
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(sk) = &sk {
                    ui.label(RichText::new(&sk.name).size(FS_LABEL).color(MUTED));
                }
            });
        });
        ui.add_space(S2);
    }
}
