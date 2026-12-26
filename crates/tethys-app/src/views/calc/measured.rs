//! Os times que a comunidade mediu (planilha DPR Calc Results): quanto o time de agora dá na conta
//! dela, e que colegas renderam mais com o principal.

use super::super::*;
use super::bits;
use super::{CalcState, Work};
use crate::app::Ctx;
use crate::motion::QUICK;
use egui::{pos2, vec2, Align2, Id};
use tethys_sync::dpr_sheet::SHEET;
use tethys_sync::model::MeasuredTeam;

/// Quantos times aparecem antes de "ver mais".
const FEW: usize = 4;
const ROW: f32 = 46.0;

/// O quanto a cadeia da linha se afasta da de quem está no time.
fn off(t: &MeasuredTeam, chain: impl Fn(u32) -> u8) -> u32 {
    t.members.iter().map(|m| m.chain.unwrap_or(0).abs_diff(chain(m.id)) as u32).sum()
}

/// A linha deste time com as cadeias mais próximas. No empate, a de maior dano (a lista vem assim).
fn closest<'a>(all: &'a [MeasuredTeam], ids: &[u32], chain: impl Fn(u32) -> u8) -> Option<&'a MeasuredTeam> {
    all.iter().filter(|t| ids.len() == t.members.len() && t.members.iter().all(|m| ids.contains(&m.id))).min_by_key(|t| off(t, &chain))
}

/// Uma linha por time com `main`: a de menor cadeia, do maior dano ao menor.
fn with(all: &[MeasuredTeam], main: u32) -> Vec<&MeasuredTeam> {
    let mut out: Vec<(Vec<u32>, &MeasuredTeam)> = vec![];
    for t in all.iter().filter(|t| t.members.iter().any(|m| m.id == main)) {
        let mut key: Vec<u32> = t.members.iter().map(|m| m.id).collect();
        key.sort_unstable();
        match out.iter_mut().find(|x| x.0 == key) {
            Some(x) if off(t, |_| 0) < off(x.1, |_| 0) => x.1 = t,
            Some(_) => {}
            None => out.push((key, t)),
        }
    }
    let mut out: Vec<&MeasuredTeam> = out.into_iter().map(|x| x.1).collect();
    out.sort_by(|a, b| b.total.total_cmp(&a.total));
    out
}

/// Este time na planilha, no canto do medidor. Clicar abre a aba de onde veio.
pub fn note(ui: &mut egui::Ui, w: &Work) {
    let run = &w.report.run;
    let ids: Vec<u32> = run.members.iter().map(|m| m.id).collect();
    let chain = |id: u32| run.members.iter().find(|m| m.id == id).map_or(0, |m| m.chain);
    let Some(t) = closest(&w.lib.measured, &ids, chain) else { return };
    let text = format!("Planilha, 1 rotação: {}", bits::dmg(t.total));
    let g = ui.painter().layout_no_wrap(text.clone(), bits::sans(FS_LABEL), Color32::PLACEHOLDER);
    if ui.available_width() < g.size().x + S3 {
        return;
    }
    let tip = format!(
        "A comunidade mediu **{}** por rotação neste time, na média de 4.\nLinha da planilha: {}\n\nEla joga a rotação completa de quem treina, com 17 sorteios bons em cada pessoa, e às vezes soma efeitos negativos e Ruptura de Sintonia. Aqui conta a sequência da aba Rotação, com os ecos que você pôs.",
        bits::full(t.total),
        t.setup
    );
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if rich_tip(link(ui, &text), Some("DPR Calc Results"), "O mesmo time na planilha", &tip, Some("Clique para abrir a planilha")).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{SHEET}/edit?gid={0}#gid={0}", t.page)));
        }
    });
}

/// Os colegas dos times medidos com o principal. Devolve `true` quando um time foi escolhido.
pub fn suggest(ui: &mut egui::Ui, cx: &Ctx, st: &mut CalcState, w: &Work) -> bool {
    let t = st.crew.teams[st.crew.sel].clone();
    let Some(main) = t.main.filter(|_| st.crew.slot > 0 && st.crew.query.trim().is_empty()) else { return false };
    let mut list = with(&w.lib.measured, main);
    if list.is_empty() {
        return false;
    }
    // Quem a pessoa tem vem antes; entre iguais, o maior dano.
    let missing = |t: &MeasuredTeam| t.members.iter().filter(|m| m.id != main && !w.roster.has(m.id)).count();
    list.sort_by_key(|t| missing(t));
    bits::block_head(ui, &format!("Times medidos com {}", w.name(main)), "Dano por rotação na planilha da comunidade, com as cadeias mais baixas de cada time.", |_| {});
    ui.add_space(S1);
    let open = Id::unique(("calc_measured", main));
    let all = ui.ctx().data(|d| d.get_temp::<bool>(open)).unwrap_or(false);
    let shown = if all || list.len() <= FEW + 1 { list.len() } else { FEW };
    let peak = list.iter().map(|t| t.total).fold(1.0, f64::max);
    let mut pick = None;
    for x in list.iter().take(shown) {
        if row(ui, cx, w, main, x, peak, missing(x), &t) {
            pick = Some(x.members.iter().map(|m| m.id).filter(|id| *id != main).collect::<Vec<_>>());
        }
    }
    if shown < list.len() {
        ui.add_space(S1);
        if link(ui, &format!("Ver mais {}", list.len() - shown)).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(open, true));
        }
    }
    ui.add_space(S5);
    let Some(mates) = pick else { return false };
    let sel = st.crew.sel;
    for (k, id) in mates.into_iter().enumerate() {
        st.crew.teams[sel].set(k + 1, Some(id));
    }
    st.select(sel, 0);
    true
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut egui::Ui, cx: &Ctx, w: &Work, main: u32, x: &MeasuredTeam, peak: f64, missing: usize, now: &teams::SavedTeam) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(r) {
        return false;
    }
    let mates: Vec<_> = x.members.iter().filter(|m| m.id != main).collect();
    let on = mates.iter().all(|m| now.mates.contains(&Some(m.id)));
    bits::wash(ui, &resp, r.expand2(vec2(S2, 0.0)), on);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("t"), resp.hovered() || resp.has_focus(), QUICK);
    for (k, m) in mates.iter().enumerate() {
        let q = Rect::from_center_size(pos2(r.left() + 16.0 + 26.0 * k as f32, r.center().y), Vec2::splat(32.0));
        let icon = w.lib.resonator(m.id).and_then(|r| r.icon.as_deref());
        avatar(ui, cx.store, q, icon, with_alpha(w.tint(m.id), 0.6));
    }
    let p = ui.painter();
    let v = p.text(pos2(r.right(), r.center().y - 7.0), Align2::RIGHT_CENTER, bits::dmg(x.total), bits::bold(FS_CONTROL), STAR);
    // A barra compara os times entre si.
    let track = Rect::from_min_max(pos2(r.right() - 72.0, r.center().y + 9.0), pos2(r.right(), r.center().y + 12.0));
    bits::bar(p, track, (x.total / peak) as f32, w.tint(main));
    let left = r.left() + 68.0;
    let room = v.left().min(track.left()) - S3 - left;
    let names = mates.iter().map(|m| w.name(m.id).to_owned()).collect::<Vec<_>>().join(" e ");
    let sub = match missing {
        _ if on => "é o time de agora".to_owned(),
        0 => "você tem as duas pessoas".to_owned(),
        1 => mates.iter().find(|m| !w.roster.has(m.id)).map_or(String::new(), |m| format!("falta {}", w.name(m.id))),
        _ => "você não tem nenhuma das duas".to_owned(),
    };
    text_elided(p, pos2(left, r.center().y - 17.0), &names, bits::sans(FS_CONTROL), mix(TEXT, STAR, hov), room);
    text_elided(p, pos2(left, r.center().y + 1.0), &sub, bits::sans(FS_LABEL), MUTED, room);
    crate::motion::focus_ring(ui, &resp, r.expand2(vec2(S2, 0.0)), R_CONTROL);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{names}: {} por rotação", bits::full(x.total))));
    let tip = format!("**{}** por rotação, na média de 4.\nLinha da planilha: {}", bits::full(x.total), x.setup);
    rich_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), Some("DPR Calc Results"), &names, &tip, Some("Clique para usar este time")).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::MeasuredMember;

    fn team(total: f64, m: [(u32, Option<u8>); 3]) -> MeasuredTeam {
        MeasuredTeam { members: m.map(|(id, chain)| MeasuredMember { id, chain, rank: None }).to_vec(), setup: String::new(), total, page: 0 }
    }

    #[test]
    fn a_linha_mais_parecida() {
        let all = [team(3.0, [(1, Some(6)), (2, None), (3, Some(0))]), team(2.0, [(1, Some(0)), (2, None), (3, Some(0))]), team(1.5, [(3, None), (2, None), (1, None)]), team(1.0, [(1, None), (2, None), (4, None)])];
        let at = |ids: &[u32], c: u8| closest(&all, ids, |id| if id == 1 { c } else { 0 }).map(|t| t.total);
        assert_eq!(at(&[2, 3, 1], 0), Some(2.0));
        assert_eq!(at(&[2, 3, 1], 5), Some(3.0));
        assert_eq!((at(&[1, 2], 0), at(&[1, 2, 9], 0)), (None, None));
        // Um por time, sem o de cadeia alta na frente.
        assert_eq!(with(&all, 1).iter().map(|t| t.total).collect::<Vec<_>>(), [2.0, 1.0]);
        assert!(with(&all, 9).is_empty());
    }
}
