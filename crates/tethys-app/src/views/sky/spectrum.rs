//! Espectroscopia: a luz da estrela em foco passa por um prisma e abre num espectro. Cada
//! região é uma parte da ficha:
//!
//! - **Elemento:** uma linha na cor do elemento.
//! - **Armas:** as recomendadas pela fonte (mais larga quanto maior a raridade).
//! - **Parceiros:** os titulares do time do guia e os que mais aparecem com ela. Quem você tem
//!   acende; quem falta vira uma **linha de absorção** (faixa escura).
//! - **Materiais:** os específicos dela (gastos por poucos Resonators). Acendem se ela está num
//!   plano de farm marcado; senão ficam fracos.
//!
//! Tudo vem da ficha, dos guias, do roster e dos planos. Nada é estimado.

use super::*;

/// Painel aberto: estrela e quando abriu.
pub(super) type Open = (u32, f64);

struct Line {
    section: usize,
    label: String,
    /// true = emissão (tem / no plano); false = absorção (falta).
    lit: bool,
    width: f32,
    color: Option<Color32>,
}

const SECTIONS: [&str; 4] = ["ELEMENTO", "ARMAS", "PARCEIROS", "MATERIAIS"];

fn lines(cx: &Ctx, lib: &Library, graph: &Synergy, roster: &crate::roster::Roster, id: u32) -> Vec<Line> {
    let mut out = vec![];
    let Some(res) = lib.resonator(id) else { return out };
    let ek = element_key(lib, res);
    let el_name = element(lib, res.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_else(|| "—".into());
    out.push(Line { section: 0, label: el_name, lit: true, width: 3.0, color: Some(element_color(&ek)) });
    let Some(d) = cx.store.detail(id) else { return out };
    for w in d.recommended_weapons.iter().filter_map(|w| lib.weapon(*w)) {
        out.push(Line { section: 1, label: format!("{} · {}", loc(&w.name), "★".repeat(w.rarity as usize)), lit: true, width: if w.rarity >= 5 { 2.6 } else { 1.6 }, color: Some(theme::rarity_gradient(w.rarity).0) });
    }
    let mut mates: Vec<u32> = d.team.as_ref().map(|t| t.slots.iter().map(|s| s.main).filter(|m| *m != id).collect()).unwrap_or_default();
    for (n, _) in graph.neighbors(id) {
        if mates.len() >= 8 {
            break;
        }
        if !mates.contains(&n) {
            mates.push(n);
        }
    }
    for m in mates.into_iter().filter_map(|m| lib.resonator(m)) {
        let have = roster.has(m.id);
        out.push(Line { section: 2, label: format!("{}{}", loc(&m.name), if have { " · você tem" } else { " · falta" }), lit: have, width: 2.0, color: Some(element_color(&element_key(lib, m))) });
    }
    let usage = cx.store.usage();
    let total = lib.resonators.len().max(1);
    let planned = cx.farm.get(&id).is_some_and(|p| p.tracked);
    let mut mats: Vec<u32> = d.ascension.iter().flat_map(|a| &a.items).chain(d.skill_costs.iter().flat_map(|c| &c.items)).map(|i| i.id).collect();
    mats.sort_unstable();
    mats.dedup();
    for it in mats.into_iter().filter(|m| usage.get(m).is_some_and(|u| u.resonators.len() * 3 <= total)).filter_map(|m| lib.item(m)).take(10) {
        out.push(Line { section: 3, label: format!("{}{}", loc(&it.name), if planned { " · no plano de farm" } else { "" }), lit: planned, width: 1.4, color: Some(theme::rarity_gradient(it.rarity).0) });
    }
    out
}

/// Cor do espectro em `u` (0 = vermelho, 1 = violeta).
fn hue(u: f32) -> Color32 {
    let h = 0.78 * u.clamp(0.0, 1.0);
    let rgb = egui::ecolor::Hsva::new(h, 0.75, 1.0, 1.0).to_srgb();
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Painel do espectro. Devolve o retângulo ocupado.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, roster: &crate::roster::Roster, area: Rect, lift: f32, now: f64) -> Option<Rect> {
    let (id, t0) = st.spectrum?;
    let graph = st.graph.clone()?;
    let res = lib.resonator(id)?;
    let reduced = theme::reduced(ui.ctx());
    let ls = lines(cx, lib, &graph, roster, id);
    let k = if reduced { 1.0 } else { ease_out(((now - t0) as f32 / 0.5).clamp(0.0, 1.0)) };
    let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - 34.0 - 19.0 - 12.0 - 80.0 - lift), vec2(720.0, 150.0));
    let p = ui.painter().clone();
    p.rect(r, 14.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94 * k), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8 * k)), egui::StrokeKind::Inside);
    let col = element_color(&element_key(lib, res));
    p.text(pos2(r.left() + 16.0, r.top() + 15.0), Align2::LEFT_CENTER, format!("ESPECTRO · {}", loc(&res.name).to_uppercase()), FontId::new(FS_LABEL - 2.0, theme::strong()), with_alpha(mix(col, STAR, 0.4), k));
    p.text(pos2(r.right() - 16.0, r.top() + 15.0), Align2::RIGHT_CENTER, "linha clara: tem ou está no plano · faixa escura: falta", FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, k));

    // Estrela → feixe → prisma.
    let cy = r.top() + 70.0;
    let star = pos2(r.left() + 26.0, cy);
    radial(&p, star, Vec2::splat(16.0), with_alpha(col, 0.5 * k));
    p.circle_filled(star, 4.0, mix(col, STAR, 0.6));
    let prism_c = pos2(r.left() + 92.0, cy);
    let tri = vec![prism_c + vec2(0.0, -26.0), prism_c + vec2(22.0, 16.0), prism_c + vec2(-22.0, 16.0)];
    p.line_segment([star, prism_c + vec2(-11.0, -2.0)], Stroke::new(1.6, with_alpha(STAR, 0.85 * k)));
    p.add(egui::Shape::convex_polygon(tri.clone(), with_alpha(STAR, 0.05 * k), Stroke::new(1.0, with_alpha(STAR, 0.55 * k))));
    // Leque de cores do prisma até o começo da faixa.
    let band = Rect::from_min_max(pos2(r.left() + 140.0, cy - 22.0), pos2(r.right() - 16.0, cy + 22.0));
    let exit = prism_c + vec2(10.0, 0.0);
    let mut fan = egui::Mesh::default();
    for j in 0..=12 {
        let u = j as f32 / 12.0;
        fan.colored_vertex(exit, with_alpha(hue(u), 0.0));
        fan.colored_vertex(pos2(band.left(), band.top() + band.height() * u), with_alpha(hue(u), 0.35 * k));
        if j > 0 {
            let b = j as u32 * 2;
            fan.add_triangle(b - 2, b - 1, b + 1);
            fan.add_triangle(b - 2, b + 1, b);
        }
    }
    p.add(fan);

    // Faixa contínua (fraca) que se revela da esquerda para a direita ao abrir.
    let reveal = band.left() + band.width() * k;
    let mut m = egui::Mesh::default();
    let cols = 96;
    for j in 0..=cols {
        let u = j as f32 / cols as f32;
        let x = (band.left() + band.width() * u).min(reveal);
        let c = with_alpha(hue(u), 0.22 * k);
        m.colored_vertex(pos2(x, band.top()), c);
        m.colored_vertex(pos2(x, band.bottom()), c);
        if j > 0 {
            let b = j as u32 * 2;
            m.add_triangle(b - 2, b - 1, b + 1);
            m.add_triangle(b - 2, b + 1, b);
        }
    }
    p.add(m);

    // Regiões: largura proporcional ao número de linhas (mínimo de uma).
    let counts: Vec<usize> = (0..4).map(|s| ls.iter().filter(|l| l.section == s).count().max(1)).collect();
    let total: usize = counts.iter().sum();
    let mut x0 = band.left();
    let ptr = ui.input(|i| i.pointer.hover_pos());
    let mut tip: Option<(Pos2, String)> = None;
    for (s, name) in SECTIONS.iter().enumerate() {
        let w = band.width() * counts[s] as f32 / total as f32;
        let sec = Rect::from_min_max(pos2(x0, band.top()), pos2(x0 + w, band.bottom()));
        if s > 0 {
            p.vline(sec.left(), (band.top() - 4.0)..=(band.bottom() + 4.0), Stroke::new(1.0, with_alpha(BASE, 0.9 * k)));
        }
        p.text(pos2(sec.center().x, band.bottom() + 12.0), Align2::CENTER_TOP, *name, FontId::new(FS_LABEL - 3.0, theme::strong()), with_alpha(FAINT, k));
        let mine: Vec<&Line> = ls.iter().filter(|l| l.section == s).collect();
        if mine.is_empty() {
            p.text(sec.center(), Align2::CENTER_CENTER, "—", FontId::proportional(FS_LABEL), with_alpha(FAINT, 0.6 * k));
        }
        for (j, l) in mine.iter().enumerate() {
            let lx = sec.left() + sec.width() * (j as f32 + 0.5) / mine.len() as f32;
            // Cada linha acende um pouco depois da anterior (varredura da esquerda).
            let at = (lx - band.left()) / band.width();
            let a = if reduced { 1.0 } else { ((k - at * 0.6) / 0.4).clamp(0.0, 1.0) };
            let u = (lx - band.left()) / band.width();
            let base = l.color.map_or(hue(u), |c| mix(c, hue(u), 0.25));
            let hov = ptr.is_some_and(|q| (q.x - lx).abs() < 5.0 && band.expand2(vec2(0.0, 6.0)).contains(q));
            if l.lit {
                radial(&p, pos2(lx, band.center().y), vec2(6.0 + l.width * 2.0, band.height() * 0.7), with_alpha(base, 0.35 * a));
                p.vline(lx, band.y_range(), Stroke::new(l.width + if hov { 1.0 } else { 0.0 }, with_alpha(mix(base, STAR, 0.45), a)));
            } else {
                p.rect_filled(Rect::from_center_size(pos2(lx, band.center().y), vec2(l.width + 3.0, band.height())), 0.0, with_alpha(Color32::BLACK, 0.85 * a));
                p.vline(lx, band.y_range(), Stroke::new(0.6, with_alpha(theme::LAMENT, 0.35 * a)));
            }
            if hov {
                tip = Some((pos2(lx, band.top() - 6.0), l.label.clone()));
            }
        }
        x0 += w;
    }
    p.rect_stroke(band, 2.0, Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7 * k)), egui::StrokeKind::Outside);
    if let Some((q, txt)) = tip {
        let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), STAR);
        let br = Rect::from_center_size(q - vec2(0.0, g.size().y / 2.0 + 6.0), g.size() + vec2(14.0, 8.0));
        p.rect(br, 7.0, with_alpha(BASE, 0.95), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.9)), egui::StrokeKind::Inside);
        p.galley(br.min + vec2(7.0, 4.0), g, STAR);
    }
    // Resumo embaixo: quanto falta, contado.
    let miss = ls.iter().filter(|l| l.section == 2 && !l.lit).count();
    let mates = ls.iter().filter(|l| l.section == 2).count();
    let summary = if mates == 0 { "Sem parceiros nos guias".to_string() } else if miss == 0 { format!("Você tem os {mates} parceiros") } else { format!("Faltam {miss} de {mates} parceiros") };
    p.text(pos2(r.left() + 16.0, r.bottom() - 14.0), Align2::LEFT_CENTER, summary, FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, k));
    if k < 1.0 {
        ui.ctx().request_repaint();
    }
    // Fecha se a estrela em foco mudou.
    if st.sel != Some(id) {
        st.spectrum = st.sel.map(|s| (s, now));
    }
    Some(r)
}
