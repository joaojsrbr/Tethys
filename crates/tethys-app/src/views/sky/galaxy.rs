//! Sua galáxia de convocações: o histórico de tiros vira uma galáxia espiral só sua.
//!
//! - Cada banner (tipo de pool) é um braço; os tiros seguem em ordem do centro para fora.
//! - 3★ são poeira; 4★, estrelas violeta; 5★, supernovas douradas com raios.
//! - 50/50 perdido: estrela binária (a padrão girando em volta da dourada).
//! - O disco é inclinado e gira devagar (parado com "Reduzir movimento").
//!
//! Só usa o histórico importado em Convocações (o mesmo do Poço e dos Meteoros).

use super::*;
use tethys_sync::convene::{self as cv, FiftyFifty};

#[derive(Clone)]
struct Arm {
    name: String,
    /// Em ordem cronológica: (raridade, nome, data, 50/50).
    pulls: Vec<(u8, String, String, Option<FiftyFifty>)>,
}

#[derive(Clone)]
struct Cached {
    stamp: f64,
    arms: Arc<Vec<Arm>>,
}

fn arms(ctx: &egui::Context, cx: &Ctx) -> Arc<Vec<Arm>> {
    let id = egui::Id::unique("sky_galaxy_arms");
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id)).filter(|c| c.stamp == cx.entered) {
        return c.arms;
    }
    let mut out = vec![];
    if let Ok(conn) = cv::open(&cx.store.data_dir) {
        if let Some(p) = cv::profiles(&conn).ok().and_then(|v| v.into_iter().next()) {
            let pools = cv::load_pools(&conn, p.id).unwrap_or_default();
            let pulls = cv::load_pulls(&conn, p.id).unwrap_or_default();
            for pool in &pools {
                let mut mine: Vec<&cv::Pull> = pulls.iter().filter(|x| x.pool_type == pool.pool_type).collect();
                if mine.is_empty() {
                    continue;
                }
                // Cronológico: data, e no mesmo segundo o índice maior é o mais antigo.
                mine.sort_by(|a, b| a.obtained_at.cmp(&b.obtained_at).then(b.source_index.cmp(&a.source_index)));
                let owned: Vec<cv::Pull> = mine.iter().map(|x| (*x).clone()).collect();
                let stats = cv::pool_stats(pool, &owned);
                let ff: HashMap<&str, FiftyFifty> = stats.fives.iter().filter_map(|f| Some((f.pull.fingerprint.as_str(), f.fifty_fifty?))).collect();
                let list = mine.iter().map(|x| (x.rarity, x.name.clone(), x.obtained_at.clone(), ff.get(x.fingerprint.as_str()).copied())).collect();
                out.push(Arm { name: if pool.short_name.is_empty() { pool.name.clone() } else { pool.short_name.clone() }, pulls: list });
            }
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.pulls.len()));
    let arms = Arc::new(out);
    ctx.data_mut(|d| d.insert_temp(id, Cached { stamp: cx.entered, arms: arms.clone() }));
    arms
}

/// Tem histórico para desenhar?
pub(super) fn available(ctx: &egui::Context, cx: &Ctx) -> bool {
    !arms(ctx, cx).is_empty()
}

const ARM_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xA7, 0x8B, 0xFA),
    Color32::from_rgb(0x7D, 0xD3, 0xFC),
    Color32::from_rgb(0x5E, 0xEA, 0xD4),
    Color32::from_rgb(0xF9, 0xA8, 0xD4),
    Color32::from_rgb(0xFD, 0xBA, 0x74),
    Color32::from_rgb(0xBE, 0xF2, 0x64),
];

fn h01(x: u64) -> f32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Desenha a galáxia por cima do céu. Devolve se continua aberta.
pub(super) fn show(ui: &mut egui::Ui, cx: &Ctx, area: Rect, opened: f64, now: f64) -> bool {
    let arms = arms(ui.ctx(), cx);
    let reduced = theme::reduced(ui.ctx());
    let k = if reduced { 1.0 } else { ease_out(((now - opened) as f32 / 0.7).clamp(0.0, 1.0)) };
    let p = ui.painter().clone();
    // Bloqueia o céu embaixo (cliques e arrasto não passam).
    let _block = ui.interact(area, egui::Id::unique("sky_galaxy_block"), Sense::click_and_drag());
    p.rect_filled(area, 0.0, with_alpha(theme::hex_color("#03040A").unwrap_or(BASE), 0.93 * k));

    let center = area.center() + vec2(0.0, -10.0);
    let rmax = (area.width() * 0.42).min(area.height() * 0.62);
    let tilt = 0.58;
    let spin = if reduced { 0.0 } else { (now * 0.035) as f32 };
    let ptr = ui.input(|i| i.pointer.hover_pos());
    let mut hover: Option<(Pos2, String)> = None;

    // Bojo central.
    radial(&p, center, vec2(rmax * 0.32, rmax * 0.32 * tilt), with_alpha(SIGNAL, 0.16 * k));
    radial(&p, center, vec2(rmax * 0.12, rmax * 0.12 * tilt), with_alpha(STAR, 0.35 * k));

    let n_arms = arms.len().max(1);
    let mut dust = egui::Mesh::default();
    let mut glows: Vec<crate::gpu::Glow> = vec![];
    let gpu = crate::gpu::ready();
    let mut stars4: Vec<(Pos2, Color32)> = vec![];
    let mut fives: Vec<(Pos2, String, Option<FiftyFifty>, u64)> = vec![];
    let (mut total, mut n5) = (0usize, 0usize);
    for (ai, arm) in arms.iter().enumerate() {
        let col = ARM_COLORS[ai % ARM_COLORS.len()];
        let off = ai as f32 / n_arms as f32 * TAU;
        let n = arm.pulls.len().max(2);
        total += arm.pulls.len();
        for (i, (rar, name, at, ff)) in arm.pulls.iter().enumerate() {
            let t = i as f32 / (n - 1) as f32;
            // Revela do centro para fora ao abrir.
            if t > k * 1.05 {
                continue;
            }
            let seed = (ai as u64) << 32 | i as u64;
            let r = rmax * (0.08 + 0.92 * t.powf(0.85));
            let theta = off + 1.9 * (r / (rmax * 0.08)).ln() + spin + (h01(seed) - 0.5) * 0.35;
            let spread = (h01(seed ^ 0xABCD) - 0.5) * (6.0 + 26.0 * t);
            let q = center + vec2(theta.cos() * (r + spread), theta.sin() * (r + spread) * tilt);
            match rar {
                5 => {
                    n5 += 1;
                    fives.push((q, format!("{name} · {}", &at[..at.len().min(10)]), *ff, seed));
                }
                4 => stars4.push((q, mix(col, Color32::from_rgb(0xC4, 0xB5, 0xFD), 0.5))),
                _ => {
                    let s = 0.8 + 0.8 * h01(seed ^ 7);
                    dust.add_colored_rect(Rect::from_center_size(q, Vec2::splat(s)), with_alpha(mix(col, STAR, 0.3), (0.18 + 0.25 * h01(seed ^ 9)) * k));
                }
            }
            if ptr.is_some_and(|m| m.distance(q) < 6.0) && *rar >= 4 {
                hover = Some((q, format!("{name} · {}★ · {} · {}", rar, arm.name, &at[..at.len().min(10)])));
            }
        }
    }
    p.add(dust);
    for (q, c) in &stars4 {
        if gpu {
            glows.push(crate::gpu::Glow { center: *q, radius: 9.0, color: with_alpha(*c, 0.55 * k), spikes: 0.0 });
        } else {
            radial(&p, *q, Vec2::splat(6.0), with_alpha(*c, 0.3 * k));
        }
        p.circle_filled(*q, 1.6, with_alpha(mix(*c, STAR, 0.5), k));
    }
    let gold = SIGNAL;
    for (q, _, ff, seed) in &fives {
        if gpu {
            glows.push(crate::gpu::Glow { center: *q, radius: 34.0, color: with_alpha(gold, 0.9 * k), spikes: 1.0 });
        } else {
            radial(&p, *q, Vec2::splat(22.0), with_alpha(gold, 0.45 * k));
        }
        p.circle_filled(*q, 3.2, with_alpha(mix(gold, STAR, 0.6), k));
        if matches!(ff, Some(FiftyFifty::Lost)) {
            // Binária: a padrão gira em volta da dourada.
            let a = if reduced { 0.8 } else { (now * 1.4) as f32 + h01(*seed) * TAU };
            let b = *q + vec2(a.cos(), a.sin() * 0.7) * 9.0;
            p.circle_filled(b, 2.2, with_alpha(Color32::from_gray(200), k));
            p.circle_stroke(*q, 9.0, Stroke::new(0.6, with_alpha(Color32::from_gray(160), 0.3 * k)));
        }
        if ptr.is_some_and(|m| m.distance(*q) < 9.0) {
            let what = match ff {
                Some(FiftyFifty::Won) => " · ganhou o 50/50",
                Some(FiftyFifty::Lost) => " · perdeu o 50/50",
                Some(FiftyFifty::Guaranteed) => " · garantida",
                _ => "",
            };
            let base = fives.iter().find(|f| f.3 == *seed).map(|f| f.1.clone()).unwrap_or_default();
            hover = Some((*q, format!("{base}{what}")));
        }
    }
    if gpu && !glows.is_empty() {
        p.add(crate::gpu::glows(area, glows));
    }

    // Título e legenda.
    let x = area.left() + 40.0;
    p.text(pos2(x, area.top() + 40.0), Align2::LEFT_CENTER, "SUA GALÁXIA DE CONVOCAÇÕES", FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(FAINT, k));
    let first = arms.iter().filter_map(|a| a.pulls.first()).map(|p| p.2.clone()).min().unwrap_or_default();
    let since = if first.len() >= 10 { format!(" · desde {}/{}/{}", &first[8..10], &first[5..7], &first[0..4]) } else { String::new() };
    p.text(pos2(x, area.top() + 70.0), Align2::LEFT_CENTER, format!("{total} tiros · {n5} 5★{since}"), FontId::new(30.0, theme::display()), with_alpha(STAR, k));
    if arms.is_empty() {
        p.text(center, Align2::CENTER_CENTER, "Importe o histórico em Convocações para ver a sua galáxia", FontId::proportional(FS_BODY), with_alpha(MUTED, k));
    }
    let mut ly = area.bottom() - 40.0 - arms.len() as f32 * 20.0;
    for (ai, arm) in arms.iter().enumerate() {
        let col = ARM_COLORS[ai % ARM_COLORS.len()];
        let c5 = arm.pulls.iter().filter(|p| p.0 == 5).count();
        p.circle_filled(pos2(x + 5.0, ly), 4.0, with_alpha(col, k));
        p.text(pos2(x + 16.0, ly), Align2::LEFT_CENTER, format!("{} · {} tiros · {} 5★", arm.name, arm.pulls.len(), c5), FontId::proportional(FS_LABEL), with_alpha(TEXT, k));
        ly += 20.0;
    }
    let key = pos2(area.right() - 40.0, area.bottom() - 40.0);
    p.text(key, Align2::RIGHT_CENTER, "poeira 3★ · violeta 4★ · ouro 5★ · binária = 50/50 perdido", FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, k));

    if let Some((q, txt)) = hover {
        let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL), STAR);
        let br = Rect::from_min_size(q + vec2(12.0, -g.size().y - 14.0), g.size() + vec2(14.0, 8.0));
        p.rect(br, 7.0, with_alpha(BASE, 0.95), Stroke::new(1.0, with_alpha(SIGNAL, 0.5)), egui::StrokeKind::Inside);
        p.galley(br.min + vec2(7.0, 4.0), g, STAR);
    }

    // Fechar.
    let b = Rect::from_center_size(pos2(area.right() - 40.0, area.top() + 40.0), Vec2::splat(30.0));
    let resp = ui.interact(b, egui::Id::unique("sky_galaxy_close"), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    p.circle_filled(b.center(), 15.0, with_alpha(STAR, 0.06 + 0.1 * hov));
    p.text(b.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(14.0), mix(MUTED, STAR, hov));
    let close = resp.on_hover_text("Fechar (Esc)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
    if !reduced {
        if k < 1.0 {
            ui.ctx().request_repaint();
        } else {
            crate::motion::ambient(ui.ctx(), 33);
        }
    }
    !close
}
