//! Arranjo Convocações: cada 5★ que você tirou sobe do chão, na ordem em que veio. Quanto menos tiros
//! custou, mais alto fica.
//!
//! - Quem é Resonator sobe com a própria estrela (a primeira cópia); cópias e armas sobem com o ícone.
//! - O número é quanto custou. A primeira de cada banner não tem começo conhecido no histórico: o que
//!   aparece é o mínimo ("12+"), numa coluna tracejada.
//! - Um 50/50 perdido se liga ao garantido que veio depois dele.
//! - No chão ficam os 4★ e quem ainda não veio (apagado).
//! - A régua do tempo embaixo é a da conta: o ▶ refaz a subida, tiro a tiro.
//!
//! Sem histórico importado ninguém sobe, e o quadro diz o que fazer: nenhum tiro é inventado.

use super::*;
use tethys_sync::convene::{self as cv, FiftyFifty};

/// Tiros que cabem na altura do quadro: o pity máximo dos banners do jogo.
const DEEP: f32 = 80.0;
/// Espaço por subida a partir do qual cabe dizer "garantido" embaixo do número.
const WORDS: f32 = 60.0;

/// Uma 5★ e o quanto custou.
#[derive(Clone, Debug)]
pub(super) struct Climb {
    /// O Resonator, se está na biblioteca, e se esta é a primeira cópia (a estrela dele).
    pub id: Option<u32>,
    pub first: bool,
    pub weapon: Option<u32>,
    pub name: String,
    pub icon: Option<String>,
    pub at: i64,
    /// Tiros, e se o começo da conta é conhecido (senão, custou pelo menos isso).
    pub cost: u32,
    pub known: bool,
    pub ff: Option<FiftyFifty>,
    pub pool: String,
    /// Depois de um 50/50 perdido: qual foi (índice).
    pub after: Option<usize>,
}

#[derive(Clone, Default, Debug)]
pub(super) struct Summit {
    pub all: Vec<Climb>,
    /// Quem você já tirou, 4★ incluídos, e o instante de cada tiro (em ordem).
    pub pulled: std::collections::HashSet<u32>,
    pub pulls: Vec<i64>,
    /// Média de tiros por 5★, só entre custos conhecidos.
    pub mean: Option<f32>,
}

/// Monta as subidas a partir dos tiros de cada banner.
pub(super) fn build(pools: &[cv::Pool], pulls: &[cv::Pull], lib: &Library) -> Summit {
    let day = |p: &cv::Pull| feats::parse_at(&p.obtained_at).unwrap_or(0);
    let who = |p: &cv::Pull| (p.resource_type == "character").then(|| p.resource_id.parse::<u32>().ok()).flatten().and_then(|id| lib.resonator(id));
    let mut all: Vec<(Climb, u32, u32)> = vec![];
    for pool in pools {
        let mine: Vec<cv::Pull> = pulls.iter().filter(|p| p.pool_type == pool.pool_type).cloned().collect();
        let mut stats = cv::pool_stats(pool, &mine);
        stats.fives.reverse();
        // A primeira do histórico: conta os tiros que vieram antes dela.
        let before = |f: &cv::Pull| mine.iter().filter(|p| (p.obtained_at.as_str(), std::cmp::Reverse(p.source_index)) <= (f.obtained_at.as_str(), std::cmp::Reverse(f.source_index))).count() as u32;
        for f in stats.fives {
            let r = who(&f.pull);
            let w = (f.pull.resource_type == "weapon").then(|| f.pull.resource_id.parse::<u32>().ok()).flatten().and_then(|id| lib.weapon(id));
            let c = Climb {
                id: r.map(|r| r.id),
                first: false,
                weapon: w.map(|w| w.id),
                name: r.map(|r| loc(&r.name)).or(w.map(|w| loc(&w.name))).unwrap_or(&f.pull.name).to_string(),
                icon: r.and_then(|r| r.icon.clone()).or(w.and_then(|w| w.icon.clone())),
                at: day(&f.pull),
                cost: f.cost.unwrap_or_else(|| before(&f.pull)),
                known: f.cost.is_some(),
                ff: f.fifty_fifty,
                pool: if pool.short_name.is_empty() { pool.name.clone() } else { pool.short_name.clone() },
                after: None,
            };
            all.push((c, pool.pool_type, f.pull.source_index));
        }
    }
    all.sort_by_key(|(c, _, ix)| (c.at, std::cmp::Reverse(*ix)));
    let mut seen = std::collections::HashSet::new();
    let mut lost: HashMap<u32, usize> = HashMap::new();
    for (k, (c, pool, _)) in all.iter_mut().enumerate() {
        c.first = c.id.is_some_and(|id| seen.insert(id));
        if c.ff == Some(FiftyFifty::Guaranteed) {
            c.after = lost.remove(pool);
        }
        // Um garantido que é padrão de novo (não acontece no jogo) não abre outra dívida.
        if c.ff == Some(FiftyFifty::Lost) {
            lost.insert(*pool, k);
        }
    }
    let all: Vec<Climb> = all.into_iter().map(|x| x.0).collect();
    let costs: Vec<u32> = all.iter().filter(|c| c.known).map(|c| c.cost).collect();
    let mut at: Vec<i64> = pulls.iter().map(day).collect();
    at.sort_unstable();
    Summit { pulled: pulls.iter().filter_map(who).map(|r| r.id).collect(), pulls: at, mean: (!costs.is_empty()).then(|| costs.iter().sum::<u32>() as f32 / costs.len() as f32), all }
}

/// A conta importada por último, lida uma vez por entrada na tela.
pub(super) fn cached(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> Arc<Summit> {
    let id = egui::Id::unique("sky_summit");
    if let Some((s, x)) = ctx.data(|d| d.get_temp::<(f64, Arc<Summit>)>(id)) {
        if s == cx.entered {
            return x;
        }
    }
    let read = || {
        let conn = cv::open(&cx.store.data_dir).ok()?;
        let p = cv::profiles(&conn).ok()?.into_iter().next()?;
        Some(build(&cv::load_pools(&conn, p.id).ok()?, &cv::load_pulls(&conn, p.id).ok()?, lib))
    };
    let s = Arc::new(read().unwrap_or_default());
    ctx.data_mut(|d| d.insert_temp(id, (cx.entered, s.clone())));
    s
}

/// O quadro da subida: onde é o chão, até onde se sobe e quem fica no chão.
pub(super) struct Slope {
    room: Rect,
    /// Altura do chão e raio de quem está nele.
    floor: f32,
    foot: f32,
    rows: usize,
    step: f32,
    pub face: f32,
}

impl Slope {
    pub fn new(plot: Rect, s: &Summit, ground: usize) -> Self {
        let bottom = plot.bottom() - if s.pulls.is_empty() { 0.0 } else { stage::ruler(plot) } - 18.0;
        // O chão: uma fila, ou mais quando não cabe.
        let foot = if plot.width() < 600.0 { 7.5 } else { 10.0 };
        let per = (plot.width() / (2.0 * foot + 4.0)).floor().max(1.0) as usize;
        let rows = ground.div_ceil(per).max(1);
        let floor = bottom - rows as f32 * (2.0 * foot + 5.0) - 8.0;
        let left = if plot.width() < 600.0 { 30.0 } else { 46.0 };
        let room = Rect::from_min_max(plot.min + vec2(left, 16.0), pos2(plot.right() - 6.0, floor.max(plot.top() + 80.0)));
        let step = room.width() / s.all.len().max(1) as f32;
        Self { room, floor: room.bottom(), foot, rows, step, face: (step * 0.42).clamp(8.0, 32.0) }
    }

    /// A altura de quem custou `cost` tiros.
    fn y(&self, cost: f32) -> f32 {
        let (top, low) = (self.room.top() + self.face + 4.0, self.floor - self.face - if self.step >= WORDS { 42.0 } else { 26.0 });
        egui::lerp(top..=low, ((cost - 1.0) / (DEEP - 1.0)).clamp(0.0, 1.0))
    }

    /// Onde fica a subida `k`.
    pub fn at(&self, k: usize, cost: u32) -> Pos2 {
        pos2(self.room.left() + self.step * (k as f32 + 0.5), self.y(cost as f32))
    }

    /// O lugar `j` de `n` no chão.
    fn ground(&self, plot: Rect, j: usize, n: usize) -> Pos2 {
        let per = n.div_ceil(self.rows).max(1);
        let (row, col) = (j / per, j % per);
        let here = if row + 1 == self.rows { n - per * row } else { per };
        let gap = (plot.width() / per as f32).min(self.foot * 3.4);
        pos2(plot.center().x + (col as f32 - (here as f32 - 1.0) / 2.0) * gap, self.floor + 8.0 + self.foot + row as f32 * (2.0 * self.foot + 5.0))
    }
}

/// Quanto cada subida já aconteceu na data `when` (`None` = hoje: todas). Tocando, elas sobem.
pub(super) fn risen(s: &Summit, when: Option<i64>, playing: bool) -> Vec<f32> {
    let span = s.pulls.last().zip(s.pulls.first()).map_or(1, |(b, a)| (b - a).max(1)) as f32;
    s.all
        .iter()
        .map(|c| match when {
            None => 1.0,
            Some(t) if t < c.at => 0.0,
            Some(t) if playing => ease_out((t - c.at) as f32 / (span * 0.04)),
            Some(_) => 1.0,
        })
        .collect()
}

/// Quem fica no chão, na ordem: os que você já tirou, depois os que faltam; em cada parte, a da fonte.
pub(super) fn ground(s: &Summit, order: &[u32]) -> Vec<u32> {
    let up: std::collections::HashSet<u32> = s.all.iter().filter_map(|c| c.id).collect();
    let (have, miss): (Vec<u32>, Vec<u32>) = order.iter().filter(|id| !up.contains(id)).partition(|id| s.pulled.contains(id));
    have.into_iter().chain(miss).collect()
}

/// O lugar de cada estrela.
pub(super) fn spots(s: &Summit, low: &[u32], g: &Slope, plot: Rect, up: &[f32]) -> HashMap<u32, stage::Spot> {
    let unit = |q: Pos2| ((q - plot.min) / plot.size()).to_pos2();
    let mut out = HashMap::new();
    for (j, id) in low.iter().enumerate() {
        let have = s.pulls.is_empty() || s.pulled.contains(id);
        out.insert(*id, stage::Spot { u: unit(g.ground(plot, j, low.len())), r: g.foot, face: 1.0, a: if have { 0.9 } else { 0.34 }, name: 0.0 });
    }
    for (k, c) in s.all.iter().enumerate().filter(|(_, c)| c.first) {
        let Some(id) = c.id else { continue };
        let top = g.at(k, c.cost);
        let q = pos2(top.x, egui::lerp(g.floor + 8.0 + g.foot..=top.y, up[k]));
        out.insert(id, stage::Spot { u: unit(q), r: egui::lerp(g.foot..=g.face, up[k]), face: 1.0, a: smooth(up[k] * 4.0), name: 0.0 });
    }
    out
}

/// O que se diz de uma subida.
pub(super) fn story(c: &Climb) -> String {
    let cost = if c.known { super::plural(c.cost, "tiro", "tiros") } else { format!("pelo menos {} (o histórico começa antes)", super::plural(c.cost, "tiro", "tiros")) };
    let luck = match c.ff {
        Some(FiftyFifty::Won) => " · ganhou o 50/50",
        Some(FiftyFifty::Lost) => " · perdeu o 50/50",
        Some(FiftyFifty::Guaranteed) => " · garantido",
        _ => "",
    };
    format!("{cost}{luck} · {} · {}", c.pool, chrono::date_txt(c.at))
}

/// Uma coluna de luz: apagada no chão, acesa em quem subiu.
fn beam(p: &egui::Painter, from: Pos2, to: Pos2, w: f32, c: Color32, a: f32) {
    let mut m = egui::Mesh::default();
    for (y, f) in [(from.y, 0.0), (to.y, 1.0)] {
        for (dx, g) in [(-w * 2.6, 0.0), (0.0, 1.0), (w * 2.6, 0.0)] {
            m.colored_vertex(pos2(from.x + dx, y), with_alpha(c, a * f * g));
        }
    }
    for (a, b, c) in [(0, 1, 3), (1, 4, 3), (1, 2, 4), (2, 5, 4)] {
        m.add_triangle(a, b, c);
    }
    p.add(egui::Shape::mesh(m));
}

/// O que a subida precisa saber do quadro.
pub(super) struct Cam<'a> {
    pub to: &'a dyn Fn(Pos2) -> Pos2,
    pub zoom: f32,
    pub k: f32,
    /// Quanto o resto recua com alguém em foco (1 = nada).
    pub dim: f32,
}

/// O chão, as marcas de tiros, as colunas e quem não tem estrela própria (cópias e armas). `color` dá a
/// cor e a força de cada subida (1 = no filtro). Devolve a subida clicada.
#[allow(clippy::too_many_arguments)]
pub(super) fn under(ui: &egui::Ui, p: &egui::Painter, store: &Store, s: &Summit, g: &Slope, up: &[f32], cam: &Cam, color: &dyn Fn(&Climb) -> (Color32, f32)) -> Option<usize> {
    if cam.k <= 0.01 || s.all.is_empty() {
        return None;
    }
    let (k, z) = (cam.k, cam.zoom);
    let to = cam.to;
    let small = FontId::proportional(FS_LABEL);
    let (l, r) = (to(g.room.left_top()).x, to(g.room.right_top()).x);
    // Na altura de quem custou 20, 40, 60 e 80 tiros.
    for n in [20, 40, 60, 80] {
        let y = to(pos2(0.0, g.y(n as f32))).y;
        p.hline(l..=r, y, Stroke::new(1.0, with_alpha(LINE, 0.7 * k)));
        p.text(pos2(l - 8.0, y), Align2::RIGHT_CENTER, n.to_string(), small.clone(), with_alpha(FAINT, k));
    }
    let first = to(pos2(0.0, g.y(20.0))).y;
    p.text(pos2(l - 8.0, first - 16.0), Align2::RIGHT_CENTER, "tiros", small.clone(), with_alpha(FAINT, k));
    if let Some(mean) = s.mean {
        let y = to(pos2(0.0, g.y(mean))).y;
        p.extend(egui::Shape::dashed_line(&[pos2(l, y), pos2(r, y)], Stroke::new(1.0, with_alpha(SYN, 0.55 * k)), 5.0, 5.0));
        soft_text(p, pos2(r - 58.0, y + 3.0), &format!("sua média: {mean:.0}"), small.clone(), SYN, k, 200.0);
    }
    let face = g.face * z.powf(0.6);
    let place = |i: usize| -> Pos2 {
        let q = g.at(i, s.all[i].cost);
        to(pos2(q.x, egui::lerp(g.floor + 8.0 + g.foot..=q.y, up[i])))
    };
    // Do 50/50 perdido ao garantido que ele trouxe.
    for (i, c) in s.all.iter().enumerate() {
        let Some(j) = c.after.filter(|_| up[i] > 0.0) else { continue };
        let (a, b) = (place(j), place(i));
        let mid = a.lerp(b, 0.5) + vec2(0.0, -0.18 * (b.x - a.x).abs() - 12.0);
        let pts: Vec<Pos2> = (0..=24).map(|t| t as f32 / 24.0).map(|t| a.lerp(mid, t).lerp(mid.lerp(b, t), t)).filter(|q| q.distance(a) > face + 4.0 && q.distance(b) > face + 4.0).collect();
        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.2, with_alpha(SIGNAL, 0.5 * k * up[i] * cam.dim)), 4.0, 4.0));
    }
    let mut hit = None;
    for (i, c) in s.all.iter().enumerate().filter(|(i, _)| up[*i] > 0.0) {
        let (q, (col, on)) = (place(i), color(c));
        let a = smooth(up[i] * 4.0) * k * on * if on < 1.0 { 1.0 } else { cam.dim };
        if !p.clip_rect().expand(60.0).contains(q) {
            continue;
        }
        // O custo, embaixo do rosto; a coluna começa abaixo do que está escrito.
        let mut head = q.y + face;
        if up[i] > 0.9 {
            let txt = if c.known { c.cost.to_string() } else { format!("{}+", c.cost) };
            let r = soft_text(p, pos2(q.x, q.y + face + 2.0), &txt, FontId::new(FS_CONTROL, theme::strong()), STAR, a, 80.0);
            head = r.bottom() + 3.0;
            if g.step * z >= WORDS {
                let word = match c.ff {
                    Some(FiftyFifty::Lost) => Some(("perdeu o 50/50", LAMENT)),
                    Some(FiftyFifty::Guaranteed) => Some(("garantido", SIGNAL)),
                    _ => None,
                };
                if let Some((w, wc)) = word {
                    head = soft_text(p, pos2(q.x, r.bottom() - 1.0), w, FontId::proportional(FS_LABEL - 1.0), mix(MUTED, wc, 0.6), a, g.step * z).bottom() + 3.0;
                }
            }
        }
        let foot = pos2(q.x, to(pos2(0.0, g.floor)).y);
        if head < foot.y - 2.0 {
            if c.known {
                beam(p, foot, pos2(q.x, head), (face * 0.09).clamp(1.0, 2.2), col, 0.6 * a);
            } else {
                p.extend(egui::Shape::dashed_line(&[pos2(q.x, head), foot], Stroke::new(1.0, with_alpha(col, 0.45 * a)), 3.0, 5.0));
            }
        }
        if c.first {
            continue;
        }
        // Cópias e armas: um pouco menores que a estrela de alguém.
        let fr = Rect::from_center_size(q, Vec2::splat(face * 1.7));
        p.circle_filled(q, face * 0.85, with_alpha(CONTROL, a));
        if let Some(icon) = &c.icon {
            let uri = store.asset_uri(icon);
            if c.weapon.is_some() {
                crate::assets::paint(p, &uri, fr.shrink(face * 0.26), crate::assets::Fit::Trim, Vec2::splat(0.5), 0.0, with_alpha(Color32::WHITE, a));
            } else {
                super::paint_round_image(ui.ctx(), p, &uri, fr, with_alpha(Color32::WHITE, a));
            }
        }
        let resp = ui.interact(fr, egui::Id::unique(("sky_climb", i)), Sense::click());
        p.circle_stroke(q, face * 0.85, Stroke::new(1.2, with_alpha(if resp.hovered() { STAR } else { col }, 0.8 * a)));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let what = if c.weapon.is_some() { "Arma" } else { "Cópia" };
        if super::rich_tip(resp, Some(what), &c.name, &story(c), Some(if c.weapon.is_some() { "Clique para ver a arma" } else { "Clique para escolher" })).clicked() {
            hit = Some(i);
        }
    }
    hit
}

/// A linha do chão e o que ela é.
/// `say` = quanto a legenda aparece (ela dá lugar à de quem está em foco).
pub(super) fn foot(p: &egui::Painter, s: &Summit, g: &Slope, plot: Rect, k: f32, say: f32, to: &dyn Fn(Pos2) -> Pos2) {
    if k <= 0.01 {
        return;
    }
    let y = to(pos2(0.0, g.floor)).y;
    p.hline(to(plot.left_top()).x..=to(plot.right_top()).x, y, Stroke::new(1.0, with_alpha(LINE_STRONG, k)));
    if !s.pulls.is_empty() {
        let below = to(pos2(plot.center().x, g.floor + 8.0 + g.rows as f32 * (2.0 * g.foot + 5.0)));
        p.text(below, Align2::CENTER_TOP, "No chão: os 4★ e, apagado, quem ainda não veio", FontId::proportional(FS_LABEL), with_alpha(FAINT, k * say));
    }
}

/// Sem histórico: o que este arranjo mostra e como chegar lá. Devolve se pediram para importar.
pub(super) fn empty(ui: &mut egui::Ui, plot: Rect, g: &Slope, k: f32) -> bool {
    if k <= 0.02 {
        return false;
    }
    let w = 400.0f32.min(plot.width() - 24.0);
    let r = Rect::from_center_size(pos2(plot.center().x, (plot.top() + g.floor) * 0.5), vec2(w, 132.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
        ui.multiply_opacity(k);
        ui.label(theme::title("Ninguém subiu ainda", FS_PANEL_TITLE));
        ui.add_space(6.0);
        ui.label(RichText::new("Com o seu histórico de convocações, cada 5★ sobe daqui na ordem em que veio. Quanto menos tiros custou, mais alto fica.").size(FS_CONTROL).color(MUTED));
        ui.add_space(12.0);
        super::pill(ui, "Importar histórico", super::Btn::Primary, true).clicked()
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(kind: u32) -> cv::Pool {
        cv::Pool { pool_type: kind, locale_key: String::new(), name: "Destaque".into(), short_name: String::new(), kind: String::new(), hard_pity: 80, sort_order: 0 }
    }

    fn pull(k: usize, id: &str, rarity: u8) -> cv::Pull {
        cv::Pull {
            pool_type: 1,
            resource_id: id.into(),
            resource_type: "character".into(),
            name: id.into(),
            rarity,
            quantity: 1,
            obtained_at: format!("2025-{:02}-{:02} 10:00:00", 1 + k / 28, 1 + k % 28),
            source_index: 0,
            fingerprint: k.to_string(),
        }
    }

    /// 5★ nos tiros 10 (destaque), 40 (padrão: perdeu o 50/50) e 100 (garantido).
    fn summit() -> Summit {
        let pulls: Vec<cv::Pull> = (0..120).map(|k| match k + 1 { 10 => pull(k, "1404", 5), 40 => pull(k, "1203", 5), 100 => pull(k, "1404", 5), _ => pull(k, "9", 3) }).collect();
        // Uma biblioteca vazia: o que importa aqui é a conta dos tiros.
        let lib: Library = serde_json::from_str(r#"{"schema":1,"meta":{"synced_at_unix":0,"langs":[],"sources":[]},"elements":[],"weapon_types":[],"resonators":[]}"#).expect("biblioteca vazia");
        build(&[pool(1)], &pulls, &lib)
    }

    #[test]
    fn cada_5_estrelas_diz_quanto_custou_e_de_onde_veio_a_garantia() {
        let s = summit();
        let got: Vec<(u32, bool, Option<usize>)> = s.all.iter().map(|c| (c.cost, c.known, c.after)).collect();
        assert_eq!(got, vec![(10, false, None), (30, true, None), (60, true, Some(1))], "a primeira é um mínimo; o garantido aponta o 50/50 perdido");
        assert_eq!(s.mean, Some(45.0), "a média só conta o que se sabe");
        assert!(story(&s.all[0]).starts_with("pelo menos 10 tiros"));
        assert!(story(&s.all[2]).contains("garantido"));
        assert_eq!(s.pulls.len(), 120);
    }

    #[test]
    fn menos_tiros_mais_alto_e_tudo_cabe_no_quadro() {
        let s = summit();
        for (w, h) in [(1328.0, 720.0), (350.0, 560.0)] {
            let plot = Rect::from_min_size(pos2(56.0, 116.0), vec2(w, h));
            let g = Slope::new(plot, &s, 60);
            assert!(g.at(0, 5).y < g.at(0, 40).y && g.at(0, 40).y < g.at(0, 80).y);
            assert!(g.at(0, 200).y + g.face < g.floor && g.at(0, 1).y - g.face >= plot.top());
            for j in 0..60 {
                let q = g.ground(plot, j, 60);
                assert!(plot.contains(q) && q.y > g.floor && q.y < plot.bottom() - stage::ruler(plot), "{w}: {j}");
                for i in 0..j {
                    assert!(q.distance(g.ground(plot, i, 60)) >= 2.0 * g.foot, "{w}: {i} e {j}");
                }
            }
        }
    }

    #[test]
    fn na_data_so_existe_o_que_ja_veio() {
        let s = summit();
        let t = s.all[1].at;
        assert_eq!(risen(&s, None, false), vec![1.0; 3]);
        assert_eq!(risen(&s, Some(t), false), vec![1.0, 1.0, 0.0]);
        let play = risen(&s, Some(t + 86_400), true);
        assert!(play[1] > 0.0 && play[1] < 1.0 && play[2] == 0.0, "{play:?}");
    }
}
