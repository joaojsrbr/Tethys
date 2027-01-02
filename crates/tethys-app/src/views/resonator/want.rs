//! "Para ter": o que falta para ter quem você ainda não tem. Uma faixa com três respostas, e cada uma leva
//! à tela que já cuida daquilo: tiros (Convene), materiais (a seção da ficha) e build (Oficina).

use super::*;
use crate::views::{fmt_thousands, guides, plural, teams, undo_offer, undo_take};
use tethys_sync::convene::{NextFive, PoolStats, When, STANDARD_FIVE_STARS};
use tethys_sync::model::ExpKind;

/// Altura de cada resposta, e a largura a partir da qual as três ficam lado a lado.
const CELL_H: f32 = 118.0;
const SIDE_BY_SIDE: f32 = 690.0;
const UNDO: &str = "want_have";
/// Pity máximo do banner de destaque, para quem ainda não tem histórico dele.
const HARD: u32 = 80;

/// O pior caso para tirar a pessoa em destaque.
#[derive(Debug, PartialEq)]
struct Worst {
    need: u32,
    pity: u32,
    hard: u32,
    /// A próxima 5★ já é ela. Sem isso, a conta tem dois ciclos.
    sure: bool,
    line: String,
}

/// Por que não há número: um título curto e o motivo.
type NoNumber = (&'static str, &'static str);

/// `when`: onde a pessoa está na agenda de banners (`None` sem a agenda).
fn worst(r: &Resonator, when: Option<When>, history: bool, ps: Option<&PoolStats>) -> Result<Worst, NoNumber> {
    if r.rarity < 5 {
        return Err(("Sem máximo", "O jogo garante uma 4★ a cada 10 tiros, mas não diz qual."));
    }
    if STANDARD_FIVE_STARS.iter().any(|(id, _)| *id == r.id.to_string()) {
        return Err(("Sem máximo", "Vem do banner permanente: a 5★ é garantida, mas qual delas é sorte."));
    }
    match when {
        None => return Err(("Sem agenda", "A agenda de banners ainda não foi baixada.")),
        Some(When::Unknown) => return Err(("Fora da agenda", "Nenhum banner conhecido traz esta pessoa: não dá para contar os tiros.")),
        _ => {}
    }
    let Some(ps) = ps else {
        let line = if history { "Nenhum tiro no destaque: conta do zero" } else { "Sem o seu histórico: conta do zero" };
        return Ok(Worst { need: 2 * HARD, pity: 0, hard: HARD, sure: false, line: line.into() });
    };
    let sure = ps.next == NextFive::Guaranteed;
    let pity = if ps.partial { format!("Pity {} ou mais", ps.pity5) } else { format!("Pity {}", ps.pity5) };
    let line = format!("{pity} · {}", if sure { "a próxima 5★ é garantida" } else { "a próxima 5★ é 50/50" });
    Ok(Worst { need: super::super::convene::worst_case(ps), pity: ps.pity5, hard: ps.pool.hard_pity, sure, line })
}

/// O banner de destaque no histórico, lido uma vez por entrada na tela.
fn featured(ctx: &egui::Context, cx: &Ctx) -> Option<std::sync::Arc<PoolStats>> {
    type Cached = (f64, std::path::PathBuf, Option<std::sync::Arc<PoolStats>>);
    let key = egui::Id::unique("want_featured");
    if let Some((at, dir, ps)) = ctx.data(|d| d.get_temp::<Cached>(key)) {
        if at == cx.entered && dir == cx.store.data_dir {
            return ps;
        }
    }
    let ps = super::super::convene::featured(&cx.store.data_dir).map(std::sync::Arc::new);
    ctx.data_mut(|d| d.insert_temp::<Cached>(key, (cx.entered, cx.store.data_dir.clone(), ps.clone())));
    ps
}

pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, page: &mut PageState, r: &Resonator, d: &ResonatorDetail, now: f64) {
    let ctx = ui.ctx().clone();
    if let Some((id, before)) = undo_take::<(u32, Option<bool>)>(&ctx, UNDO) {
        crate::roster::set_manual(&ctx, cx.store, id, before);
    }
    let have = crate::roster::get(&ctx, cx.store, cx.entered);
    // Marcou "Já tenho": a faixa se recolhe e o resto da página sobe junto.
    let k = ctx.animate_bool_with_time(egui::Id::unique(("want", r.id)), !have.has(r.id), if theme::reduced(&ctx) { 0.0 } else { crate::motion::SETTLE });
    if k <= 0.0 {
        return;
    }
    if k >= 1.0 {
        return band(ui, cx, lib, page, r, d, &have, now);
    }
    let size = ctx.data(|m| m.get_temp::<f32>(egui::Id::unique("want_h"))).unwrap_or(0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size * crate::motion::ease_out(k)), Sense::hover());
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min, vec2(rect.width(), size))));
    inner.set_clip_rect(rect.intersect(ui.clip_rect()));
    inner.multiply_opacity(k * k);
    inner.disable();
    band(&mut inner, cx, lib, page, r, d, &have, now);
}

#[allow(clippy::too_many_arguments)]
fn band(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, page: &mut PageState, r: &Resonator, d: &ResonatorDetail, have: &crate::roster::Roster, now: f64) {
    let top = ui.cursor().top();
    let (sch, loading) = super::super::convene::schedule(ui.ctx(), &cx.store.data_dir);
    let unix = super::super::convene::now_unix();
    let when = if sch.is_none() && loading { "Baixando a agenda de banners".to_owned() } else { capital(&teams::when_text(sch.as_deref(), r, unix)) };
    title(ui, cx, r, &when, have);

    let w = ui.available_width();
    let wide = w >= SIDE_BY_SIDE;
    let (area, _) = ui.allocate_exact_size(vec2(w, if wide { CELL_H } else { 3.0 * CELL_H }), Sense::hover());
    ui.painter().rect(area, R_PANEL, PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let cell = |i: usize| {
        if wide {
            let cw = w / 3.0;
            Rect::from_min_size(area.min + vec2(cw * i as f32, 0.0), vec2(cw, CELL_H))
        } else {
            Rect::from_min_size(area.min + vec2(0.0, CELL_H * i as f32), vec2(w, CELL_H))
        }
    };
    for i in 1..3 {
        let c = cell(i);
        let line = Stroke::new(1.0, LINE);
        if wide {
            ui.painter().vline(c.left(), (c.top() + S4)..=(c.bottom() - S4), line);
        } else {
            ui.painter().hline((c.left() + S4)..=(c.right() - S4), c.top(), line);
        }
    }

    let ps = featured(ui.ctx(), cx);
    let en = r.name.get("en").map(String::as_str).unwrap_or_default();
    let worst = worst(r, sch.as_ref().map(|s| s.when(en, unix)), have.has_history, ps.as_deref());
    if pulls(ui, cell(0), &worst, have.has_history) {
        cx.actions.push(Action::Go(View::Section(crate::app::Section::Convene)));
    }
    if mats(ui, cx, cell(1), d) {
        page.jump(Sec::Materials, now);
        ui.ctx().request_repaint();
    }
    if build(ui, cx.store, lib, cell(2), r, d) {
        cx.actions.push(Action::OpenBuild(r.id));
    }
    let h = ui.cursor().top() - top;
    ui.ctx().data_mut(|m| m.insert_temp(egui::Id::unique("want_h"), h));
}

/// "Para ter Camellya", quando dá para tirar, e a saída para quem já tem.
fn title(ui: &mut egui::Ui, cx: &Ctx, r: &Resonator, when: &str, have: &crate::roster::Roster) {
    ui.add_space(S5 + S2);
    let compact = theme::compact(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = S3;
        ui.label(theme::title(format!("Para ter {}", loc(&r.name)), FS_READOUT));
        if !compact {
            ui.label(RichText::new(when).size(FS_LABEL).color(MUTED));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let b = link(ui, &with_icon(theme::icon::CHECK, "Já tenho"));
            if super::super::action_tip(b, "Veio de evento, missão ou de antes do histórico", None).clicked() {
                undo_offer(ui.ctx(), UNDO, format!("Você tem {}", loc(&r.name)), (r.id, have.manual.get(&r.id).copied()));
                crate::roster::set_manual(ui.ctx(), cx.store, r.id, Some(true));
            }
        });
    });
    if compact {
        ui.label(RichText::new(when).size(FS_LABEL).color(MUTED));
    }
    ui.add_space(S3);
}

/// Uma resposta clicável: rótulo, seta e o lugar do texto. Devolve a área de dentro e a resposta.
fn frame(ui: &egui::Ui, r: Rect, label: &str, spoken: &str) -> (Rect, egui::Response) {
    let resp = ui.interact(r, ui.scope_id().with(("want_cell", label)), Sense::click());
    super::super::ui::named(&resp, true, spoken);
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    if hov > 0.0 {
        p.rect_filled(r.shrink(5.0), R_CONTROL, with_alpha(STAR, 0.045 * hov));
    }
    crate::motion::focus_ring(ui, &resp, r.shrink(5.0), R_CONTROL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let c = r.shrink2(vec2(S4, 12.0));
    p.text(c.min, Align2::LEFT_TOP, label, FontId::proportional(FS_LABEL), MUTED);
    theme::paint_icon(p, pos2(c.right() - 7.0 + 2.0 * hov, c.top() + 8.0), theme::icon::ARROW_RIGHT, 14.0, mix(MUTED, STAR, hov));
    (c, resp)
}

/// O número grande e o que ele conta.
fn big(ui: &egui::Ui, c: Rect, n: &str, unit: &str) {
    let p = ui.painter();
    let g = p.layout_no_wrap(n.to_owned(), FontId::new(24.0, theme::strong()), STAR);
    let base = c.top() + 20.0;
    let x = c.left() + g.size().x + S2;
    let h = g.size().y;
    p.galley(pos2(c.left(), base), g, STAR);
    text_elided(p, pos2(x, base + h - 21.0), unit, FontId::proportional(FS_CONTROL), TEXT, c.right() - x);
}

/// Sem número: o motivo ocupa o lugar dele.
fn reason(ui: &egui::Ui, c: Rect, title: &str, why: &str) {
    let p = ui.painter();
    text_elided(p, c.min + vec2(0.0, 24.0), title, FontId::new(FS_BODY + 2.0, theme::strong()), STAR, c.width());
    let g = p.layout(why.to_owned(), FontId::proportional(FS_LABEL), MUTED, c.width());
    p.galley(c.min + vec2(0.0, 50.0), g, MUTED);
}

fn pulls(ui: &egui::Ui, r: Rect, w: &Result<Worst, NoNumber>, history: bool) -> bool {
    let spoken = match w {
        Ok(w) => format!("Tiros: {} no máximo. {}", w.need, w.line),
        Err((t, why)) => format!("Tiros: {t}. {why}"),
    };
    let (c, resp) = frame(ui, r, "Tiros", &spoken);
    let hint = if history { "Abrir o Convene" } else { "Importar o histórico no Convene" };
    match w {
        Err((t, why)) => {
            reason(ui, c, t, why);
            super::super::action_tip(resp, hint, None).clicked()
        }
        Ok(w) => {
            big(ui, c, &w.need.to_string(), "no máximo");
            text_elided(ui.painter(), c.min + vec2(0.0, 52.0), &w.line, FontId::proportional(FS_LABEL), if w.sure { rarity_color(5) } else { MUTED }, c.width());
            ruler(ui, Rect::from_min_size(c.min + vec2(0.0, 81.0), vec2(c.width(), 6.0)), w);
            let body = if w.sure {
                format!("São **{}** Astrite. A 5★ sai até o tiro {}, e a próxima já é a do destaque.", fmt_thousands(w.need as u64 * 160), w.hard)
            } else {
                format!("São **{}** Astrite. A 5★ sai até o tiro {}. Se não for a do destaque, a seguinte é.", fmt_thousands(w.need as u64 * 160), w.hard)
            };
            super::super::rich_tip(resp, Some("Tiros"), "No pior caso", &body, Some(hint)).clicked()
        }
    }
}

/// A régua do pity: um ciclo, ou dois quando a próxima 5★ pode não ser a do destaque.
fn ruler(ui: &egui::Ui, r: Rect, w: &Worst) {
    let p = ui.painter();
    let px = p.pixels_per_point();
    let snap = |x: f32| (x * px).round() / px;
    let lanes = if w.sure { 1 } else { 2 };
    let gap = S2;
    let lane = (r.width() - gap * (lanes - 1) as f32) / lanes as f32;
    // Cada traço vale um tiro; onde não cabe, dois ou mais.
    let per = [1, 2, 4, 5, 8].into_iter().find(|n| lane / (w.hard / n).max(1) as f32 >= 3.0).unwrap_or(10);
    let n = (w.hard / per).max(1);
    let step = lane / n as f32;
    for l in 0..lanes {
        let x0 = r.left() + l as f32 * (lane + gap);
        for i in 0..n {
            let on = l == 0 && i * per < w.pity;
            let t = Rect::from_min_max(pos2(snap(x0 + i as f32 * step), r.top()), pos2(snap(x0 + (i + 1) as f32 * step) - 1.0, r.bottom()));
            p.rect_filled(t, 0.0, if on { STAR } else { with_alpha(STAR, if l == 0 { 0.2 } else { 0.1 }) });
        }
    }
}

fn mats(ui: &egui::Ui, cx: &Ctx, r: Rect, d: &ResonatorDetail) -> bool {
    use super::super::farm;
    if !farm::has_costs(d) {
        let (c, resp) = frame(ui, r, "Materiais", "Materiais: a fonte não trouxe os custos");
        reason(ui, c, "Sem custos", "A fonte ainda não trouxe os materiais desta pessoa.");
        return resp.clicked();
    }
    let mut plan = cx.farm.get(&d.id).cloned().unwrap_or_default();
    plan.normalize(d);
    let total = plan.total(d, &cx.store.exp_items(ExpKind::Resonator));
    let (gold, items): (Vec<_>, Vec<_>) = total.iter().partition(|i| i.id == farm::GOLD);
    let goal = if plan.from > 1 { format!("tipos, do {} ao {}", plan.from, plan.to) } else { format!("tipos para chegar ao {}", plan.to) };
    let (c, resp) = frame(ui, r, "Materiais", &format!("Materiais: {} {goal}", items.len()));
    if items.is_empty() {
        reason(ui, c, "Nada a buscar", "A Mesa de farm diz que você já tem tudo.");
        return resp.clicked();
    }
    big(ui, c, &items.len().to_string(), &goal);
    if let Some(g) = gold.first() {
        text_elided(ui.painter(), c.min + vec2(0.0, 52.0), &format!("{} · {}", item_name(cx.store, farm::GOLD), fmt_thousands(g.count as u64)), FontId::proportional(FS_LABEL), MUTED, c.width());
    }
    let (size, gap) = (20.0, 6.0);
    // O "+N" toma o lugar de um ícone e meio.
    let fit = ((c.width() + gap) / (size + gap)).floor() as usize;
    let show = if items.len() > fit { fit.saturating_sub(2) } else { items.len() };
    let y = c.top() + 74.0;
    for (i, it) in items.iter().take(show).enumerate() {
        farm::paint_mat(ui, cx.store, it, Rect::from_min_size(pos2(c.left() + i as f32 * (size + gap), y), Vec2::splat(size)), false, 0.0);
    }
    if items.len() > show {
        ui.painter().text(pos2(c.left() + show as f32 * (size + gap) + 2.0, y + size / 2.0), Align2::LEFT_CENTER, format!("+{}", items.len() - show), FontId::monospace(FS_LABEL), MUTED);
    }
    super::super::rich_tip(resp, Some("Materiais"), &plan.summary(d), "O que a Mesa de farm desta ficha pede agora.", Some("Ver os materiais")).clicked()
}

fn build(ui: &egui::Ui, store: &Store, lib: &Library, r: Rect, who: &Resonator, d: &ResonatorDetail) -> bool {
    let list = guides::all(d);
    let guide = guides::picked(ui.ctx(), who.id, &list).filter(|g| g.has_build());
    let weapon = guide.and_then(|g| g.weapons.iter().find_map(|w| lib.weapon(*w))).or_else(|| d.recommended_weapons.iter().find_map(|w| lib.weapon(*w)));
    let sets = guide.map(|g| guides::sonatas(lib, g)).unwrap_or_default();
    let label = if guide.is_some() { "Build do guia" } else { "Build" };
    let pieces = match sets.as_slice() {
        [] => String::new(),
        [(s, n)] => format!("{} · {}", loc(&s.name), plural(*n, "peça", "peças")),
        many => many.iter().map(|(s, n)| format!("{} {n}", loc(&s.name))).collect::<Vec<_>>().join(" + "),
    };
    let (c, resp) = frame(ui, r, label, &format!("{label}: {} {pieces}", weapon.map_or("", |w| loc(&w.name))));
    let Some(w) = weapon else {
        reason(ui, c, "Sem guia", "Nenhuma fonte recomenda uma build para esta pessoa ainda.");
        return super::super::action_tip(resp, "Montar na Oficina", None).clicked();
    };
    let row = |y: f32| Rect::from_min_size(pos2(c.left(), c.top() + y), Vec2::splat(28.0));
    let tx = c.left() + 28.0 + 10.0;
    let line = |at: Rect, text: &str, font: FontId, color: Color32| {
        let h = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color).size().y;
        text_elided(ui.painter(), pos2(tx, at.center().y - h / 2.0), text, font, color, c.right() - tx);
    };
    let at = row(25.0);
    let (hi, lo) = theme::rarity_gradient(w.rarity);
    theme::gradient_rounded(ui.painter(), at, R_CONTROL, with_alpha(hi, 0.3), with_alpha(lo, 0.5), false);
    if let Some(i) = &w.icon {
        paint_object(ui, &store.asset_uri(i), at.shrink(2.0), Color32::WHITE);
    }
    line(at, loc(&w.name), FontId::new(FS_BODY, theme::strong()), STAR);
    let at = row(63.0);
    match sets.first() {
        Some((s, _)) => {
            if let Some(i) = &s.icon {
                paint_icon(ui, &store.asset_uri(i), at.shrink(2.0), Color32::WHITE);
            }
            line(at, &pieces, FontId::proportional(FS_CONTROL), TEXT);
        }
        None => {
            ui.painter().text(pos2(c.left(), at.center().y), Align2::LEFT_CENTER, "Arma indicada. Sem Sonata na fonte.", FontId::proportional(FS_LABEL), MUTED);
        }
    }
    super::super::rich_tip(resp, Some(label), loc(&w.name), &pieces, Some("Abrir na Oficina")).clicked()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::convene::{known_pools, pool_stats, BannerKind, Pull, ScheduledBanner};

    fn who(id: u32, rarity: u8) -> Resonator {
        let mut r: Resonator = serde_json::from_value(serde_json::json!({
            "id": id, "variants": [], "name": {"pt": "X"}, "rarity": rarity, "element_id": 1, "weapon_type_id": 1, "icon": null, "source_order": 0, "source": "encore"
        }))
        .unwrap();
        r.id = id;
        r
    }

    fn banner() -> ScheduledBanner {
        ScheduledBanner { kind: BannerKind::Resonator, title: String::new(), featured: "X".into(), rarity: 5, start: 0, end: Some(1), version: "1.0".into(), phase: 1, rerun: false }
    }

    /// Histórico do destaque: a 5★ `five` e mais `after` tiros.
    fn stats(five: Option<(&str, &str)>, after: u32) -> PoolStats {
        let pull = |i: u32, rarity: u8, id: &str, name: &str| Pull {
            pool_type: 1,
            resource_id: id.into(),
            resource_type: "character".into(),
            name: name.into(),
            rarity,
            quantity: 1,
            obtained_at: format!("2026-01-01 00:{:02}:{:02}", i / 60, i % 60),
            source_index: 0,
            fingerprint: i.to_string(),
        };
        let mut all: Vec<Pull> = five.iter().map(|(id, n)| pull(0, 5, id, n)).collect();
        all.extend((1..=after).map(|i| pull(i, 3, "1", "x")));
        pool_stats(&known_pools()[0], &all)
    }

    #[test]
    fn com_garantia_falta_um_ciclo_e_sem_ela_dois() {
        let b = banner();
        let open = || Some(When::Open(&b));
        let sure = worst(&who(1603, 5), open(), true, Some(&stats(Some(("1503", "Verina")), 13))).unwrap();
        assert_eq!((sure.need, sure.pity, sure.sure), (67, 13, true));
        let half = worst(&who(1603, 5), open(), true, Some(&stats(Some(("1603", "Camellya")), 13))).unwrap();
        assert_eq!((half.need, half.sure), (147, false));
        let partial = worst(&who(1603, 5), open(), true, Some(&stats(None, 13))).unwrap();
        assert!(partial.line.starts_with("Pity 13 ou mais"), "{}", partial.line);
    }

    #[test]
    fn sem_historico_conta_do_zero_e_diz() {
        let b = banner();
        let w = worst(&who(1603, 5), Some(When::Rerun(&b)), false, None).unwrap();
        assert_eq!((w.need, w.pity), (160, 0));
        assert!(w.line.contains("Sem o seu histórico"));
    }

    #[test]
    fn quem_nao_tem_maximo_nao_ganha_numero() {
        let b = banner();
        assert!(worst(&who(1402, 4), Some(When::Open(&b)), true, None).is_err(), "4★");
        assert!(worst(&who(1503, 5), Some(When::Unknown), true, None).is_err(), "permanente");
        assert_eq!(worst(&who(1999, 5), Some(When::Unknown), true, None).unwrap_err().0, "Fora da agenda");
        assert_eq!(worst(&who(1999, 5), None, true, None).unwrap_err().0, "Sem agenda");
    }
}
