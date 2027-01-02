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

/// Onde o cartão de uma estrela de raio `r` cabe: ao lado dela e nunca abaixo do pé dela, que é onde
/// começa o nome.
fn card_at(rect: Rect, at: Pos2, r: f32, size: Vec2) -> Rect {
    let gap = r + 14.0;
    let x = if at.x + gap + size.x <= rect.right() - 8.0 { at.x + gap } else { at.x - gap - size.x };
    let y = at.y + r * 0.8 - size.y;
    let cr = Rect::from_min_size(pos2(x, y), size);
    if y >= rect.top() + 8.0 {
        return cr;
    }
    // Colada no alto da tela: o cartão vai mais para o lado, para fora da largura do nome.
    let out = (90.0 - gap).max(0.0) * if x > at.x { 1.0 } else { -1.0 };
    cr.translate(vec2(out, rect.top() + 8.0 - y))
}

/// Cartão junto da estrela sob o mouse: nome e três linhas. `r` = raio dela na tela.
#[allow(clippy::too_many_arguments)]
pub(super) fn star_card(p: &egui::Painter, rect: Rect, at: Pos2, r: f32, name: &str, col: Color32, lines: &[String; 3], last: Color32) {
    let font = |k: usize| FontId::proportional(if k == 0 { FS_LABEL } else { FS_LABEL - 1.0 });
    let wide = lines.iter().enumerate().map(|(k, l)| p.layout_no_wrap(l.clone(), font(k), col).size().x).fold(0.0, f32::max);
    let cr = card_at(rect, at, r, vec2((wide + 24.0).clamp(190.0, 340.0), 82.0));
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

/// Onde fica a etiqueta "novo" de uma estrela de raio `r`: os nomes desviam dela.
pub(super) fn new_rect(q: Pos2, r: f32) -> Rect {
    Rect::from_min_size(q + vec2(r * 0.7 + 2.0, -r - 12.0), vec2(38.0, 18.0))
}

/// A marca da estrela nova `id`: a etiqueta, um anel que pulsa ao aparecer e, nos primeiros segundos no
/// céu (`since`), dois anéis de nascimento. `tags`: onde já há etiqueta; em cima de outra, fica só o anel.
#[allow(clippy::too_many_arguments)]
pub(super) fn new_tag(ui: &egui::Ui, p: &egui::Painter, tags: &mut Vec<Rect>, id: u32, q: Pos2, r: f32, col: Color32, since: f32) {
    if (0.0..2.4).contains(&since) && !theme::reduced(ui.ctx()) {
        for k in 0..2 {
            let t = ((since - k as f32 * 0.5) / 1.6).clamp(0.0, 1.0);
            if t > 0.0 && t < 1.0 {
                p.circle_stroke(q, r + 6.0 + 60.0 * ease_out(t), Stroke::new(2.0 * (1.0 - t), with_alpha(col, 0.8 * (1.0 - t))));
            }
        }
        radial(p, q, Vec2::splat(r * 6.0 * (1.0 - since / 2.4)), with_alpha(mix(col, STAR, 0.5), 0.3 * (1.0 - since / 2.4)));
        ui.ctx().request_repaint();
    }
    let pulse = crate::motion::beacon(ui.ctx(), ui.scope_id().with(("sky_new", id)));
    p.circle_stroke(q, r + 5.0 + 2.0 * pulse, Stroke::new(1.2, with_alpha(SIGNAL, 0.35 + 0.4 * pulse)));
    let tag = p.layout_no_wrap("novo".into(), FontId::new(FS_LABEL - 1.0, theme::strong()), STAR);
    let tr = Rect::from_min_size(new_rect(q, r).min, tag.size() + vec2(10.0, 4.0));
    if tags.iter().any(|t| t.intersects(tr)) {
        return;
    }
    tags.push(tr);
    p.rect_filled(tr, 6.0, with_alpha(SIGNAL, 0.85));
    p.galley(tr.min + vec2(5.0, 2.0), tag, STAR);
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
        system::Hit::Level(l) => st.sys.goal = Some(l),
        system::Hit::Item(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_cartao_nunca_cobre_o_nome_da_estrela() {
        let screen = Rect::from_min_max(Pos2::ZERO, pos2(1440.0, 900.0));
        for r in [6.0, 24.0, 44.0] {
            for at in [pos2(700.0, 450.0), pos2(1400.0, 450.0), pos2(40.0, 860.0), pos2(700.0, 50.0), pos2(1390.0, 60.0)] {
                let c = card_at(screen, at, r, vec2(236.0, 82.0));
                let name = Rect::from_center_size(at + vec2(0.0, r + 16.0), vec2(150.0, 24.0));
                assert!(screen.contains_rect(c), "{at:?} {r}: {c:?}");
                assert!(!c.intersects(name) && c.distance_to_pos(at) >= r, "{at:?} {r}: {c:?} sobre {name:?}");
            }
        }
    }
}
