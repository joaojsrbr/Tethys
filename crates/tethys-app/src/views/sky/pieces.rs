//! Peças que as Constelações e a Galáxia dividem: o cartão junto da estrela, os times montados em
//! Equipes, a etiqueta "novo" e o clique no sistema da estrela.

use super::*;

/// Times montados em Equipes: linha cheia entre quem você tem, tracejada até quem falta. `at` dá
/// onde cada um está na tela (`None` = não está à vista); `a` é o peso do desenho.
pub(super) fn team_lines(p: &egui::Painter, teams: &[super::teams::SavedTeam], ro: &crate::roster::Roster, a: f32, at: impl Fn(u32) -> Option<Pos2>) {
    let col = Layer::Mine.color();
    for t in teams {
        let Some((main, from)) = t.main.and_then(|m| Some((m, at(m)?))) else { continue };
        for m in t.mates.iter().flatten() {
            let Some(to) = at(*m) else { continue };
            if ro.has(main) && ro.has(*m) {
                p.line_segment([from, to], Stroke::new(1.6, with_alpha(col, 0.55 * a)));
            } else {
                p.extend(egui::Shape::dashed_line(&[from, to], Stroke::new(1.1, with_alpha(col, 0.35 * a)), 5.0, 4.0));
            }
        }
    }
}

/// Cartão junto da estrela sob o mouse: nome e três linhas. Vira de lado para não sair da tela.
pub(super) fn star_card(p: &egui::Painter, rect: Rect, at: Pos2, name: &str, col: Color32, lines: &[String; 3], last: Color32) {
    let w = 236.0;
    let mut cr = Rect::from_min_size(at + vec2(22.0, 10.0), vec2(w, 82.0));
    if cr.right() > rect.right() - 8.0 {
        cr = cr.translate(vec2(-w - 44.0, 0.0));
    }
    if cr.bottom() > rect.bottom() - 8.0 {
        cr = cr.translate(vec2(0.0, -102.0));
    }
    p.rect(cr, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94), Stroke::new(1.0, with_alpha(col, 0.5)), egui::StrokeKind::Inside);
    p.text(cr.min + vec2(12.0, 10.0), Align2::LEFT_TOP, name, FontId::new(FS_CONTROL, theme::strong()), STAR);
    p.text(cr.min + vec2(12.0, 30.0), Align2::LEFT_TOP, &lines[0], FontId::proportional(FS_LABEL), col);
    p.text(cr.min + vec2(12.0, 46.0), Align2::LEFT_TOP, &lines[1], FontId::proportional(FS_LABEL - 1.0), MUTED);
    p.text(cr.min + vec2(12.0, 62.0), Align2::LEFT_TOP, &lines[2], FontId::proportional(FS_LABEL - 1.0), with_alpha(last, 0.9));
}

/// Quem é novo: estreou na versão atual do jogo (`debut`, 1º banner pela agenda) ou veio no último
/// sync. Só o sync não basta: sincronizar de novo apagaria a marca de quem acabou de chegar ao jogo.
pub(super) fn fresh(cx: &Ctx, lib: &Library, debut: &[u32]) -> Vec<u32> {
    let Some(last) = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()) else { return vec![] };
    let new = |r: &&Resonator| debut.contains(&r.id) || r.name.values().any(|n| last.added.contains(n));
    lib.resonators.iter().filter(new).map(|r| r.id).collect()
}

/// Quem ainda leva a etiqueta "novo": é novo ([`fresh`]) e ninguém focou ainda (abrir a ficha
/// também foca). A lista de vistas é por sync.
pub(super) fn unseen(cx: &Ctx, lib: &Library, st: &mut SkyState, debut: &[u32]) -> Vec<u32> {
    let Some(last) = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()) else { return vec![] };
    if st.new_sync != last.synced_at_unix {
        st.new_sync = last.synced_at_unix;
        st.new_seen.clear();
    }
    let ids = fresh(cx, lib, debut);
    if let Some(id) = st.sel.filter(|id| ids.contains(id) && !st.new_seen.contains(id)) {
        st.new_seen.push(id);
    }
    ids.into_iter().filter(|id| !st.new_seen.contains(id)).collect()
}

/// A marca de estrela nova: um anel pulsando com a etiqueta e, nos primeiros segundos no céu
/// (`since`), dois anéis de nascimento.
pub(super) fn new_tag(ui: &egui::Ui, p: &egui::Painter, q: Pos2, r: f32, col: Color32, since: f32, reduced: bool) {
    if (0.0..2.4).contains(&since) && !reduced {
        for k in 0..2 {
            let t = ((since - k as f32 * 0.5) / 1.6).clamp(0.0, 1.0);
            if t > 0.0 && t < 1.0 {
                p.circle_stroke(q, r + 6.0 + 60.0 * ease_out(t), Stroke::new(2.0 * (1.0 - t), with_alpha(col, 0.8 * (1.0 - t))));
            }
        }
        radial(p, q, Vec2::splat(r * 6.0 * (1.0 - since / 2.4)), with_alpha(mix(col, STAR, 0.5), 0.3 * (1.0 - since / 2.4)));
        ui.ctx().request_repaint();
    }
    let pulse = if reduced { 0.6 } else { 0.5 + 0.5 * ((ui.input(|i| i.time) * 2.4) as f32).sin() };
    p.circle_stroke(q, r + 5.0 + 2.0 * pulse, Stroke::new(1.2, with_alpha(SIGNAL, 0.35 + 0.4 * pulse)));
    let tag = p.layout_no_wrap("novo".into(), FontId::new(FS_LABEL - 1.0, theme::strong()), STAR);
    let tr = Rect::from_min_size(q + vec2(r * 0.7 + 2.0, -r - 12.0), tag.size() + vec2(10.0, 4.0));
    p.rect_filled(tr, 6.0, with_alpha(SIGNAL, 0.85));
    p.galley(tr.min + vec2(5.0, 2.0), tag, STAR);
    crate::motion::ambient(ui.ctx(), 50);
}

/// Clique no sistema da estrela (o zoom infinito).
pub(super) fn sys_click(st: &mut SkyState, cx: &mut Ctx, h: system::Hit, t: f64) {
    let toggle = |st: &mut SkyState, to: system::Pick| st.sys.pick = if st.sys.pick == Some(to) { None } else { Some(to) };
    match h {
        system::Hit::Center => {
            if let Some(id) = st.sys.id {
                open_sheet(st, cx, id, t);
            }
        }
        system::Hit::Skill(j) => toggle(st, system::Pick::Skill(j)),
        system::Hit::Chain(j) => toggle(st, system::Pick::Chain(j)),
        system::Hit::Weapon(w) => cx.actions.push(Action::Go(View::Weapon(w))),
        // Colega do time: a câmera viaja até ele, que vira o sistema.
        system::Hit::Mate(m) => {
            st.select(Some(m), t);
            st.fly = Some(m);
        }
        system::Hit::Item(_) => {}
    }
}
