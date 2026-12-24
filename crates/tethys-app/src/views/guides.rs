//! Os guias da comunidade de um Resonator (plataforma oficial da Kuro) e qual deles está em uso.
//!
//! O escolhido vale para a ficha (equipe e build) e para Builds (ponto de partida). Sem escolha,
//! é o mais curtido; a escolha fica no `conta.db` (`user_kv`, chave [`KEY_PICK`]). As telas que
//! olham todos os Resonators juntos (Equipes, Céu, Echoes) seguem o mais curtido de cada um.

use super::*;
use crate::app::Store;
use egui::{pos2, vec2, Align2, FontId};
use std::borrow::Cow;
use std::collections::BTreeMap;
use tethys_sync::model::{GuideBuild, ResonatorDetail};

/// Resonator → guia escolhido.
const KEY_PICK: &str = "guide_pick";
const CARD_W: f32 = 280.0;
const CARD_H: f32 = 104.0;

/// Todos os guias da ficha, do mais curtido ao menos curtido. Ficha sincronizada antes de os
/// guias virem todos: os dois que ela guardava.
pub fn all(d: &ResonatorDetail) -> Cow<'_, [GuideBuild]> {
    if !d.guides.is_empty() {
        return Cow::Borrowed(&d.guides);
    }
    let mut out: Vec<GuideBuild> = d.build.clone().into_iter().collect();
    if let Some(t) = &d.team {
        match out.first_mut().filter(|b| b.guide_id == t.guide_id) {
            Some(b) => b.team = t.slots.clone(),
            None => out.push(GuideBuild { guide_id: t.guide_id, author: t.author.clone(), likes: t.likes, guides: t.guides, team: t.slots.clone(), ..Default::default() }),
        }
        if !t.second.is_empty() {
            out.push(GuideBuild { likes: t.second_likes, guides: t.guides, team: t.second.clone(), ..Default::default() });
        }
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.likes));
    Cow::Owned(out)
}

fn chosen(want: Option<u32>, list: &[GuideBuild]) -> Option<&GuideBuild> {
    list.iter().find(|g| Some(g.guide_id) == want).or(list.first())
}

/// O guia em uso: o escolhido ou, sem escolha (ou se ele saiu da plataforma), o mais curtido.
pub fn picked<'a>(ctx: &egui::Context, id: u32, list: &'a [GuideBuild]) -> Option<&'a GuideBuild> {
    let picks: BTreeMap<u32, u32> = crate::user::get(ctx, KEY_PICK).unwrap_or_default();
    chosen(picks.get(&id).copied(), list)
}

/// Passa a usar `guide`. Voltar ao mais curtido apaga a escolha: se outro guia passar na frente
/// num próximo sync, é ele que aparece.
pub fn pick(ctx: &egui::Context, id: u32, list: &[GuideBuild], guide: u32) {
    let mut picks: BTreeMap<u32, u32> = crate::user::get(ctx, KEY_PICK).unwrap_or_default();
    if list.first().is_some_and(|g| g.guide_id == guide) {
        picks.remove(&id);
    } else {
        picks.insert(id, guide);
    }
    crate::user::set(ctx, KEY_PICK, &picks);
}

/// Data (UTC) no formato dd/mm/aaaa.
pub fn date(unix: i64) -> String {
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

pub fn author(g: &GuideBuild) -> &str {
    g.author.as_deref().unwrap_or("Autoria não informada")
}

/// Nome do idioma em português. `short` cabe no card.
fn language(code: &str, short: bool) -> &str {
    match code {
        "en" => "inglês",
        "ja" => "japonês",
        "ko" => "coreano",
        "zh-Hans" if short => "chinês simpl.",
        "zh-Hans" => "chinês simplificado",
        "zh-Hant" if short => "chinês trad.",
        "zh-Hant" => "chinês tradicional",
        other => other,
    }
}

/// O guia numa linha, com o autor em destaque: autor, idioma, curtidas e a última edição.
pub fn byline(g: &GuideBuild) -> String {
    let mut s = format!("**{}**", author(g));
    if let Some(l) = &g.lang {
        s += &format!(" · em {}", language(l, false));
    }
    s += &format!(" · {}", likes(g.likes));
    if let Some(m) = g.modified {
        s += &format!(" · {}", date(m));
    }
    s
}

pub fn likes(n: u32) -> String {
    format!("{} {}", fmt_thousands(n as u64), if n == 1 { "curtida" } else { "curtidas" })
}

/// As sonatas da formação principal que a biblioteca conhece, com as peças.
pub fn sonatas<'a>(lib: &'a Library, g: &GuideBuild) -> Vec<(&'a tethys_sync::model::Sonata, u32)> {
    g.echoes.first().into_iter().flat_map(|e| &e.sets).filter_map(|(id, n)| Some((lib.sonata(*id)?, *n))).collect()
}

/// Card de um guia: quem escreveu, curtidas e título; embaixo, os dois titulares, as sonatas e o
/// idioma. O texto inteiro e os nomes ficam no hover.
fn card(ui: &mut egui::Ui, store: &Store, lib: &Library, g: &GuideBuild, on: bool, w: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Guia de {}, {}", author(g), likes(g.likes))));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let k = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, crate::motion::SETTLE);
    let p = ui.painter();
    p.rect(rect, R_PANEL, mix(mix(PANEL, CONTROL, hov), ACTIVE, k), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.40), k)), egui::StrokeKind::Inside);
    let inner = rect.shrink(S3);
    // Curtidas à direita, na linha do autor.
    let c = mix(MUTED, STAR, k);
    let n = p.layout_no_wrap(fmt_thousands(g.likes as u64), FontId::proportional(FS_CONTROL), c);
    let y = inner.top() + 8.0;
    let nx = inner.right() - n.size().x;
    p.galley(pos2(nx, y - n.size().y / 2.0), n, c);
    theme::paint_icon(p, pos2(nx - 12.0, y), theme::icon::HEART, 14.0, c);
    let strong = FontId::new(FS_CONTROL, theme::strong());
    text_elided(p, pos2(inner.left(), inner.top() - 1.0), author(g), strong, mix(TEXT, STAR, k.max(hov)), nx - 28.0 - inner.left());
    let title = g.title.as_deref().unwrap_or("Sem título na biblioteca");
    // Ideograma no tamanho de rótulo vira borrão: sobe dois pontos.
    let (size, dy) = if has_han(title) { (FS_BODY, 18.0) } else { (FS_LABEL, 20.0) };
    text_elided(p, pos2(inner.left(), inner.top() + dy), title, FontId::proportional(size), MUTED, inner.width());
    // Titulares, sonatas e idioma.
    let y = inner.bottom() - 14.0;
    let mut x = inner.left();
    let mates: Vec<&Resonator> = g.team.iter().filter_map(|s| lib.resonator(s.main)).collect();
    for m in &mates {
        avatar(ui, store, Rect::from_center_size(pos2(x + 14.0, y), Vec2::splat(28.0)), m.icon.as_deref(), with_alpha(element_color(&element_key(lib, m)), 0.8));
        x += 28.0 + S1;
    }
    if !mates.is_empty() {
        x += S2;
    }
    let sets = sonatas(lib, g);
    for (s, _) in &sets {
        if let Some(i) = &s.icon {
            paint_icon(ui, &store.asset_uri(i), Rect::from_center_size(pos2(x + 12.0, y), Vec2::splat(24.0)), Color32::WHITE);
            x += 24.0 + S1;
        }
    }
    if let Some(l) = &g.lang {
        ui.painter().text(pos2(inner.right(), y), Align2::RIGHT_CENTER, language(l, true), FontId::proportional(FS_LABEL), mix(FAINT, MUTED, k.max(hov)));
    }
    crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut body = byline(g);
    if !mates.is_empty() {
        body += &format!("\nTime com {}", mates.iter().map(|m| format!("**{}**", loc(&m.name))).collect::<Vec<_>>().join(" e "));
    }
    if !sets.is_empty() {
        body += &format!("\nEcos: {}", sets.iter().map(|(s, n)| format!("**{}** ({})", loc(&s.name), plural(*n, "peça", "peças"))).collect::<Vec<_>>().join(" e "));
    }
    rich_tip(resp, None, title, &body, (!on).then_some("Clique para usar este guia."))
}

/// Grade com todos os guias. Passando de duas linhas (três no celular), as de baixo ficam atrás de
/// "Ver todos"; o escolhido aparece sempre. Devolve o guia clicado.
pub fn grid(ui: &mut egui::Ui, store: &Store, lib: &Library, id: u32, list: &[GuideBuild], sel: u32) -> Option<u32> {
    let w = ui.available_width();
    let cols = fill_cols(w, CARD_W, S2) as usize;
    let few = cols * if cols < 2 { 3 } else { 2 };
    let key = egui::Id::unique(("guides_open", id));
    let open = ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let shown = visible(list, if open { list.len() } else { few }, sel);
    let cw = fill_width(w, CARD_W, S2);
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        for g in shown {
            let on = g.guide_id == sel;
            if card(ui, store, lib, g, on, cw).clicked() && !on {
                go = Some(g.guide_id);
            }
        }
    });
    if list.len() > few {
        ui.add_space(S1);
        let text = if open { format!("Mostrar menos {}", theme::icon::CHEVRON_UP) } else { format!("Ver todos os {} guias {}", list.len(), theme::icon::CHEVRON_DOWN) };
        if link(ui, &text).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(key, !open));
        }
    }
    go
}

/// Os `n` primeiros; se o escolhido ficou de fora, ele toma o último lugar.
fn visible(list: &[GuideBuild], n: usize, sel: u32) -> Vec<&GuideBuild> {
    let mut out: Vec<&GuideBuild> = list.iter().take(n).collect();
    if !out.iter().any(|g| g.guide_id == sel) {
        if let (Some(last), Some(g)) = (out.last_mut(), list.iter().find(|g| g.guide_id == sel)) {
            *last = g;
        }
    }
    out
}

/// A mesma lista num menu preso a `button` (o cabeçalho de Builds). Devolve o guia clicado.
pub fn menu(button: &Response, store: &Store, lib: &Library, list: &[GuideBuild], sel: u32) -> Option<u32> {
    let mut go = None;
    egui::Popup::menu(button).width(CARD_W + 2.0 * S2).show(|ui| {
        ui.set_width(CARD_W + 2.0 * S2);
        egui::ScrollArea::vertical().max_height(4.5 * (CARD_H + S2)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = S2;
            for g in list {
                let on = g.guide_id == sel;
                let w = ui.available_width();
                if card(ui, store, lib, g, on, w).clicked() && !on {
                    go = Some(g.guide_id);
                }
            }
        });
    });
    go
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::{TeamRec, TeamSlot};

    fn g(id: u32, likes: u32) -> GuideBuild {
        GuideBuild { guide_id: id, likes, ..Default::default() }
    }

    #[test]
    fn sem_escolha_vale_o_mais_curtido() {
        let list = [g(3, 90), g(1, 40), g(2, 5)];
        assert_eq!(chosen(None, &list).unwrap().guide_id, 3);
        assert_eq!(chosen(Some(2), &list).unwrap().guide_id, 2);
        // O guia escolhido saiu da plataforma.
        assert_eq!(chosen(Some(77), &list).unwrap().guide_id, 3);
        assert!(chosen(None, &[]).is_none());
    }

    #[test]
    fn a_grade_recolhida_nunca_esconde_o_escolhido() {
        let list = [g(1, 9), g(2, 8), g(3, 7), g(4, 6)];
        let ids = |v: Vec<&GuideBuild>| v.iter().map(|g| g.guide_id).collect::<Vec<_>>();
        assert_eq!(ids(visible(&list, 2, 1)), [1, 2]);
        assert_eq!(ids(visible(&list, 2, 4)), [1, 4]);
        assert_eq!(ids(visible(&list, 4, 4)), [1, 2, 3, 4]);
    }

    /// Ficha de um sync antigo: o time e a build do mais curtido viram um guia, e o segundo time, outro.
    #[test]
    fn ficha_antiga_ainda_mostra_os_dois_guias_que_tem() {
        let slot = |m: u32| TeamSlot { main: m, alternatives: vec![] };
        let team = TeamRec { guide_id: 5, author: Some("A".into()), likes: 80, guides: 9, slots: vec![slot(1), slot(2)], presence: vec![], second: vec![slot(3)], second_likes: 20 };
        let build = GuideBuild { weapons: vec![7], author: Some("A".into()), ..g(5, 80) };
        let d = ResonatorDetail { team: Some(team), build: Some(build), ..Default::default() };
        let list = all(&d);
        assert_eq!(list.iter().map(|g| (g.guide_id, g.likes, g.team.len())).collect::<Vec<_>>(), [(5, 80, 2), (0, 20, 1)]);
        assert!(list[0].has_build());
    }

    #[test]
    fn linha_do_guia() {
        let x = GuideBuild { author: Some("まの".into()), lang: Some("ja".into()), modified: Some(1_700_000_000), ..g(1, 1234) };
        assert_eq!(byline(&x), "**まの** · em japonês · 1.234 curtidas · 14/11/2023");
        assert_eq!(byline(&g(1, 1)), "**Autoria não informada** · 1 curtida");
    }
}
