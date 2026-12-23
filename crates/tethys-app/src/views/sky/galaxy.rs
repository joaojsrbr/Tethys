//! Arranjo Convocações: a sua história de tiros como um sulco em espiral (um disco de vinil visto
//! de cima). O centro é o primeiro tiro; o fim do sulco, o último. A distância ao longo do sulco é
//! a data de verdade, e cada volta tem o mesmo comprimento por dia (o centro não aperta).
//!
//! - Cada dia de tiros é um traço atravessando o sulco: longo num dia de muitos tiros, curto num de
//!   poucos, na cor do banner em que você mais tirou. Onde você parou, só o fio.
//! - Cada 5★ que não virou estrela (arma, cópia) é um ponto dourado no dia em que veio.
//! - As estrelas de verdade (com retrato, seleção, busca e zoom) voam para o sulco, no ponto em
//!   que você tirou cada uma pela primeira vez; várias no mesmo dia se afastam pelo sulco.
//! - Nada de brilho, névoa ou animação decorativa: tudo o que aparece no disco é um dado.
//! - Quem você nunca tirou fica espalhado e apagado ao fundo, longe do disco e da legenda.
//! - Mouse no sulco: o dia (data, tiros por banner, 5★ e 50/50 perdido). Mouse num banner da
//!   legenda: cada traço passa a medir só os tiros dele.
//!
//! Sem histórico importado, o sulco é o dos lançamentos (ordem da fonte), sem onda: nenhum tiro é
//! inventado.

use super::*;
use tethys_sync::convene::{self as cv, FiftyFifty};

/// Ponto em coordenadas polares do disco: raio em frações da altura do plot, ângulo em rad.
#[derive(Clone, Copy)]
struct Polar {
    r: f32,
    th: f32,
}

#[derive(Clone)]
struct Banner {
    name: String,
    color: Color32,
    pulls: usize,
    fives: usize,
}

/// Um dia com tiros: onde ele fica no sulco e o que veio.
#[derive(Clone)]
struct Day {
    t: f32,
    /// Meia extensão do trecho do dia no sulco (os tiros se espalham em volta de `t`).
    half: f32,
    date: String,
    pulls: usize,
    /// Tiros do dia em cada banner (índice de `Gx::banners`).
    per: Vec<u32>,
    /// 5★ do dia (com "50/50 perdido" quando foi o caso).
    fives: Vec<String>,
}

#[derive(Clone)]
pub(super) struct Gx {
    pos: HashMap<u32, Polar>,
    /// Quem você já tirou (o resto fica ao fundo, apagado).
    pulled: std::collections::HashSet<u32>,
    /// O dia com mais tiros (o traço mais longo).
    day_max: usize,
    /// 5★ fora das estrelas (armas e cópias): (t, banner).
    sparks: Vec<(f32, usize)>,
    banners: Vec<Banner>,
    days: Vec<Day>,
    /// Marcas de mês no sulco: (t, rótulo).
    ticks: Vec<(f32, String)>,
    total: usize,
    n5: usize,
    first: String,
    last: String,
    pub(super) history: bool,
}

#[derive(Clone)]
struct Cached {
    stamp: f64,
    gx: Arc<Gx>,
}

/// O que o mouse aponta no sulco (de `under` para `over`, que desenha por cima das estrelas).
#[derive(Clone, Copy)]
struct Hover {
    day: usize,
    at: Pos2,
}

/// Um banner na legenda: (índice, nome e tiros, 5★).
type Chip = (usize, Arc<egui::Galley>, Option<Arc<egui::Galley>>);

/// Inclinação do disco (o eixo vertical encolhe de leve).
const TILT: f32 = 0.86;
const R0: f32 = 0.04;
const R1: f32 = 0.45;
/// Voltas do sulco do centro à borda.
const TURNS: f32 = 2.6;
/// Meio comprimento do traço do dia mais cheio (unidades de raio). Abaixo da metade da distância
/// entre voltas, para um traço nunca tocar a volta vizinha.
const AMP: f32 = 0.026;
/// Quanto um tiro ocupa no sulco, num dia cheio (os tiros do dia se espalham em volta dele).
const STEP: f32 = 0.00032;

/// Cores dos banners: suaves, uma por banner, a mais calma para o maior.
const BANNER_COLORS: [Color32; 7] = [
    Color32::from_rgb(0xB4, 0xA5, 0xF5),
    Color32::from_rgb(0x8E, 0xCF, 0xF0),
    Color32::from_rgb(0x7F, 0xE0, 0xC8),
    Color32::from_rgb(0xF2, 0xB2, 0xCF),
    Color32::from_rgb(0xF5, 0xC0, 0x8A),
    Color32::from_rgb(0xC6, 0xE6, 0x8C),
    Color32::from_rgb(0xE8, 0xA0, 0xA0),
];

const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

fn h01(x: u64) -> f32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Ponto do sulco na fração `t` (0 = primeiro tiro, 1 = último). Espiral de Arquimedes com o raio²
/// linear em `t`: o comprimento do sulco cresce por igual com o tempo (o centro não aperta).
fn groove(t: f32) -> Polar {
    let t = t.clamp(0.0, 1.0);
    let r = (R0 * R0 + (R1 * R1 - R0 * R0) * t).sqrt();
    Polar { r, th: -FRAC_PI_2 + (r - R0) / (R1 - R0) * TURNS * TAU }
}

/// Distância mínima entre duas estrelas no sulco, em alturas do plot. Abaixo disso as caixas delas
/// se tocam e a separação do céu (que empurra pelos eixos) as tiraria do sulco.
const STAR_GAP: f32 = 0.055;

/// Comprimento do sulco inteiro, em alturas do plot (o disco inclinado, como na tela).
fn groove_len() -> f32 {
    let n = 600;
    let at = |t: f32| {
        let q = groove(t);
        vec2(q.r * q.th.cos(), q.r * q.th.sin() * TILT)
    };
    (0..n).map(|k| (at((k + 1) as f32 / n as f32) - at(k as f32 / n as f32)).length()).sum()
}

/// Afasta, ao longo do próprio sulco, estrelas que vieram quase juntas (vários personagens novos
/// no mesmo dia): cada uma fica o mais perto possível do ponto em que veio, sem sair do sulco e
/// mantendo a ordem dos tiros. O sulco tem o mesmo comprimento por `t`, então o vão é um só.
fn spread(mut v: Vec<(u32, f32)>) -> Vec<(u32, f32)> {
    let n = v.len();
    if n < 2 {
        return v;
    }
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    let gap = (STAR_GAP / groove_len()).min(1.0 / (n - 1) as f32);
    let want: Vec<f32> = v.iter().map(|x| x.1).collect();
    // Grupos encostados viram um bloco centrado na média do que queriam (o menor desvio total);
    // blocos que passam a se tocar se juntam. Depois, o bloco cabe em 0–1.
    let mut blocks: Vec<(usize, usize, f32)> = vec![];
    for i in 0..n {
        blocks.push((i, i + 1, want[i]));
        while blocks.len() >= 2 {
            let (b, a) = (blocks[blocks.len() - 1], blocks[blocks.len() - 2]);
            let a_end = a.2 + (a.1 - a.0 - 1) as f32 * gap;
            if b.2 >= a_end + gap {
                break;
            }
            let (s, e) = (a.0, b.1);
            let mean = want[s..e].iter().sum::<f32>() / (e - s) as f32;
            let start = mean - (e - s - 1) as f32 * gap / 2.0;
            blocks.pop();
            blocks.pop();
            blocks.push((s, e, start));
        }
    }
    for (s, e, start) in blocks {
        for (k, x) in v[s..e].iter_mut().enumerate() {
            x.1 = start + k as f32 * gap;
        }
    }
    // As pontas: quem passou de 0 ou de 1 empurra os vizinhos para dentro.
    for i in 0..n {
        let lo = if i == 0 { 0.0 } else { v[i - 1].1 + gap };
        v[i].1 = v[i].1.max(lo);
    }
    for i in (0..n).rev() {
        let hi = if i == n - 1 { 1.0 } else { v[i + 1].1 - gap };
        // O clamp final só corta o resto do arredondamento (x + vão − vão pode dar −1e-9).
        v[i].1 = v[i].1.min(hi).clamp(0.0, 1.0);
    }
    v
}

fn ddmmyyyy(s: &str) -> String {
    if s.len() >= 10 {
        format!("{}/{}/{}", &s[8..10], &s[5..7], &s[0..4])
    } else {
        String::new()
    }
}

/// Monta (e guarda até a próxima entrada no céu) o disco.
pub(super) fn layout(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> Arc<Gx> {
    let id = egui::Id::unique("sky_galaxy_gx");
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id)).filter(|c| c.stamp == cx.entered) {
        return c.gx;
    }
    // Todos os tiros, de todos os banners, com o banner de cada um.
    let mut banners: Vec<Banner> = vec![];
    let mut all: Vec<(cv::Pull, usize, Option<FiftyFifty>)> = vec![];
    if let Ok(conn) = cv::open(&cx.store.data_dir) {
        if let Some(p) = cv::profiles(&conn).ok().and_then(|v| v.into_iter().next()) {
            let pools = cv::load_pools(&conn, p.id).unwrap_or_default();
            let pulls = cv::load_pulls(&conn, p.id).unwrap_or_default();
            let mut list: Vec<(String, Vec<cv::Pull>, HashMap<String, FiftyFifty>)> = vec![];
            for pool in &pools {
                let mine: Vec<cv::Pull> = pulls.iter().filter(|x| x.pool_type == pool.pool_type).cloned().collect();
                if mine.is_empty() {
                    continue;
                }
                let stats = cv::pool_stats(pool, &mine);
                let ff = stats.fives.iter().filter_map(|f| Some((f.pull.fingerprint.clone(), f.fifty_fifty?))).collect();
                list.push((if pool.short_name.is_empty() { pool.name.clone() } else { pool.short_name.clone() }, mine, ff));
            }
            list.sort_by_key(|l| std::cmp::Reverse(l.1.len()));
            for (bi, (name, mine, ff)) in list.into_iter().enumerate() {
                let fives = mine.iter().filter(|x| x.rarity == 5).count();
                banners.push(Banner { name, color: BANNER_COLORS[bi % BANNER_COLORS.len()], pulls: mine.len(), fives });
                for x in mine {
                    let f = ff.get(&x.fingerprint).copied();
                    all.push((x, bi, f));
                }
            }
        }
    }
    // Cronológico: data, e no mesmo segundo o índice maior é o mais antigo.
    all.sort_by(|a, b| a.0.obtained_at.cmp(&b.0.obtained_at).then(b.0.source_index.cmp(&a.0.source_index)));
    let history = !all.is_empty();
    let mut pos: HashMap<u32, Polar> = HashMap::new();
    let mut pulled = std::collections::HashSet::new();
    let mut sparks = vec![];
    let mut ticks = vec![];
    let mut days: Vec<Day> = vec![];
    let (first, last) = (all.first().map(|x| x.0.obtained_at.clone()).unwrap_or_default(), all.last().map(|x| x.0.obtained_at.clone()).unwrap_or_default());
    if history {
        let t0 = feats::parse_at(&first).unwrap_or(0);
        let t1 = feats::parse_at(&last).unwrap_or(t0 + 1).max(t0 + 1);
        let tf = |s: &str| ((feats::parse_at(s).unwrap_or(t0) - t0) as f64 / (t1 - t0) as f64) as f32;
        let day_of = |x: &cv::Pull| x.obtained_at[..x.obtained_at.len().min(10)].to_owned();
        // Os tiros de um dia se espalham em volta do ponto do dia, em ordem (um dia de 100 tiros
        // vira um trecho; um dia de 1, um ponto). As pontas ficam dentro de 0–1.
        for (x, _, _) in &all {
            let d = day_of(x);
            match days.last_mut() {
                Some(l) if l.date == d => l.pulls += 1,
                _ => days.push(Day { t: tf(&format!("{d} 12:00:00")), half: 0.0, date: d, pulls: 1, per: vec![], fives: vec![] }),
            }
        }
        for d in &mut days {
            d.half = d.pulls as f32 * STEP / 2.0;
            d.t = d.t.clamp(d.half, 1.0 - d.half);
        }
        let mut firsts: Vec<(u32, f32)> = vec![];
        let (mut di, mut i_day) = (0usize, 0usize);
        for (x, bi, ff) in &all {
            if days[di].date != day_of(x) {
                di += 1;
                i_day = 0;
            }
            let d = &mut days[di];
            let t = (d.t - d.half + (i_day as f32 + 0.5) * STEP).clamp(0.0, 1.0);
            i_day += 1;
            d.per.resize(banners.len(), 0);
            d.per[*bi] += 1;
            if x.rarity == 5 {
                let lost = if matches!(ff, Some(FiftyFifty::Lost)) { " · 50/50 perdido" } else { "" };
                d.fives.push(format!("{}{lost}", x.name));
            }
            let rid = (x.resource_type == "character").then(|| x.resource_id.parse::<u32>().ok()).flatten().and_then(|r| lib.resonator(r)).map(|r| r.id);
            if let Some(rid) = rid {
                // A estrela fica onde você a tirou pela primeira vez.
                if pulled.insert(rid) {
                    firsts.push((rid, t));
                    continue;
                }
            }
            if x.rarity == 5 {
                sparks.push((t, *bi));
            }
        }
        for (rid, t) in spread(firsts) {
            pos.insert(rid, groove(t));
        }
        // Uma marca no começo de cada mês entre o primeiro e o último tiro.
        if first.len() >= 7 {
            let (mut y, mut m) = (first[0..4].parse::<i64>().unwrap_or(2024), first[5..7].parse::<i64>().unwrap_or(1));
            loop {
                m += 1;
                if m > 12 {
                    m = 1;
                    y += 1;
                }
                let at = feats::civil_days(y, m, 1) * 86_400;
                if at >= t1 {
                    break;
                }
                let label = if m == 1 { format!("{} {y}", MONTHS[0]) } else { MONTHS[(m - 1) as usize].to_owned() };
                ticks.push((((at - t0) as f64 / (t1 - t0) as f64) as f32, label));
            }
        }
        // Quem você nunca tirou: espalhado ao fundo, fora do disco e longe da legenda (embaixo).
        let rest: Vec<u32> = lib.resonators.iter().map(|r| r.id).filter(|id| !pos.contains_key(id)).collect();
        for id in rest {
            let (a, u) = (h01(id as u64 * 7 + 1), h01(id as u64 * 13 + 5));
            pos.insert(id, Polar { r: R1 + 0.13 + 0.3 * u * u, th: FRAC_PI_2 + 0.8 + a * (TAU - 1.6) });
        }
    } else {
        // Sem histórico: o sulco dos lançamentos, na ordem da fonte.
        let mut rest: Vec<&Resonator> = lib.resonators.iter().collect();
        rest.sort_by_key(|r| r.source_order);
        let n = rest.len().max(2) as f32;
        for (k, r) in rest.iter().enumerate() {
            pos.insert(r.id, groove(k as f32 / (n - 1.0)));
            pulled.insert(r.id);
        }
    }
    let day_max = days.iter().map(|d| d.pulls).max().unwrap_or(1).max(1);
    let n5 = all.iter().filter(|x| x.0.rarity == 5).count();
    let gx = Arc::new(Gx { pos, pulled, day_max, sparks, banners, days, ticks, total: all.len(), n5, first, last, history });
    ctx.data_mut(|d| d.insert_temp(id, Cached { stamp: cx.entered, gx: gx.clone() }));
    gx
}

impl Gx {
    /// Posição 0–1 (no plot) do Resonator `id` no disco.
    pub(super) fn unit(&self, id: u32, aspect: f32) -> Pos2 {
        self.pos.get(&id).map(|p| polar_unit(*p, aspect)).unwrap_or(pos2(0.5, 0.5))
    }
    /// Já tirado (no sulco)?
    pub(super) fn pulled(&self, id: u32) -> bool {
        self.pulled.contains(&id)
    }
    /// Pontos (0–1 no plot) que o enquadramento deve caber: o disco e a legenda embaixo.
    pub(super) fn frame(&self, aspect: f32) -> Vec<Pos2> {
        let r = R1 + AMP + 0.02;
        vec![polar_unit(Polar { r, th: 0.0 }, aspect), polar_unit(Polar { r, th: PI }, aspect), polar_unit(Polar { r, th: -FRAC_PI_2 }, aspect), polar_unit(Polar { r: R1 + 0.17, th: FRAC_PI_2 }, aspect)]
    }
}

fn polar_unit(p: Polar, aspect: f32) -> Pos2 {
    pos2(0.5 + p.r * p.th.cos() / aspect, 0.5 + p.r * p.th.sin() * TILT)
}

/// Banner com mais tiros no dia (a cor do traço).
fn top_banner(d: &Day) -> usize {
    d.per.iter().enumerate().max_by_key(|(i, v)| (**v, std::cmp::Reverse(*i))).map_or(0, |(i, _)| i)
}

/// Por baixo das estrelas: o sulco, um traço por dia de tiros, os 5★, as marcas de mês e a
/// legenda. `w` é o peso do arranjo: ao entrar, o sulco se desenha do centro para fora.
///
/// Cada dia é um traço atravessando o sulco: o comprimento é o número de tiros daquele dia (raiz,
/// para um dia de 10 não sumir perto de um de 160) e a cor, o banner em que você mais tirou nele.
/// É um gráfico de barras enrolado no disco: sem brilho, sem névoa, nada que não seja um dado.
pub(super) fn under(p: &egui::Painter, gx: &Gx, w: f32, aspect: f32, to_screen: &dyn Fn(Pos2) -> Pos2, zoom: f32) {
    let hover_id = egui::Id::unique("sky_galaxy_hover");
    p.ctx().data_mut(|d| d.remove::<Hover>(hover_id));
    if w <= 0.002 {
        return;
    }
    let scr = |q: Polar| to_screen(polar_unit(q, aspect));
    let reach = (w * 1.08).min(1.0);
    let pointer = p.ctx().pointer_hover_pos().filter(|q| p.clip_rect().contains(*q));

    // Legenda primeiro (o mouse num banner muda o sulco): números, barra da parte de cada banner e
    // os nomes.
    let base = to_screen(polar_unit(Polar { r: R1 + 0.085, th: FRAC_PI_2 }, aspect));
    let mut focus: Option<usize> = None;
    let mut legend: Vec<(Rect, Chip)> = vec![];
    let bar_w = 380.0f32.min(p.clip_rect().width() - 80.0).max(120.0);
    let bar_y = base.y + 22.0;
    if gx.history {
        let font = FontId::proportional(FS_LABEL - 1.0);
        let max_row = p.clip_rect().width() - 80.0;
        let items: Vec<Chip> = gx
            .banners
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let name = p.layout_no_wrap(format!("{}  {}", b.name, b.pulls), font.clone(), Color32::PLACEHOLDER);
                let five = (b.fives > 0).then(|| p.layout_no_wrap(format!("{}★", b.fives), font.clone(), Color32::PLACEHOLDER));
                (i, name, five)
            })
            .collect();
        let width = |it: &Chip|14.0 + it.1.size().x + it.2.as_ref().map_or(0.0, |g| g.size().x + 6.0) + 16.0;
        // Linhas centradas, quebrando quando não cabe.
        let mut rows: Vec<Vec<usize>> = vec![vec![]];
        let mut acc = 0.0;
        for (k, it) in items.iter().enumerate() {
            let iw = width(it);
            if acc + iw > max_row && !rows.last().is_some_and(|r| r.is_empty()) {
                rows.push(vec![]);
                acc = 0.0;
            }
            if let Some(r) = rows.last_mut() {
                r.push(k);
            }
            acc += iw;
        }
        let mut y = bar_y + 18.0;
        for row in rows {
            let total: f32 = row.iter().map(|k| width(&items[*k])).sum();
            let mut x = base.x - total / 2.0;
            for k in row {
                let it = &items[k];
                let r = Rect::from_min_size(pos2(x, y - 10.0), vec2(width(it) - 4.0, 20.0));
                if pointer.is_some_and(|q| r.contains(q)) {
                    focus = Some(it.0);
                }
                legend.push((r, it.clone()));
                x += width(it);
            }
            y += 22.0;
        }
    }
    let fk = p.ctx().animate_value_with_time(egui::Id::unique("sky_galaxy_focus_k"), if focus.is_some() { 1.0 } else { 0.0 }, 0.2);
    let shown_focus = {
        let id = egui::Id::unique("sky_galaxy_focus");
        if let Some(f) = focus {
            p.ctx().data_mut(|d| d.insert_temp(id, f));
        }
        p.ctx().data(|d| d.get_temp::<usize>(id))
    };

    // O fio do sulco, até onde a história já tocou.
    let steps = 480;
    let pts: Vec<Pos2> = (0..=steps).map(|k| k as f32 / steps as f32).take_while(|t| *t <= reach).map(|t| scr(groove(t))).collect();
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0, with_alpha(STAR, 0.12 * w))));
    }
    let sz = zoom.sqrt().clamp(0.85, 1.8);
    // Um traço por dia. Com um banner em foco (mouse na legenda), cada traço passa a medir só os
    // tiros daquele banner no dia, e os dias sem ele recuam.
    if gx.history {
        let len = |n: u32| if n == 0 { 0.0 } else { (AMP * (n as f32 / gx.day_max as f32).sqrt()).max(0.004) };
        let stroke_w = 1.6 * sz;
        let mut bars: Vec<egui::Shape> = Vec::with_capacity(gx.days.len());
        for d in gx.days.iter().filter(|d| d.t <= reach) {
            let (n, col, a) = match shown_focus.filter(|_| fk > 0.01) {
                Some(f) => {
                    let mine = d.per.get(f).copied().unwrap_or(0);
                    let n = if mine > 0 { egui::lerp(d.pulls as f32..=mine as f32, fk).round() as u32 } else { d.pulls as u32 };
                    let a = if mine > 0 { 0.9 } else { 0.9 * (1.0 - 0.8 * fk) };
                    (n, if mine > 0 { mix(gx.banners[top_banner(d)].color, gx.banners[f].color, fk) } else { gx.banners[top_banner(d)].color }, a)
                }
                None => (d.pulls as u32, gx.banners[top_banner(d)].color, 0.9),
            };
            let h = len(n);
            let q = groove(d.t);
            bars.push(egui::Shape::line_segment([scr(Polar { r: q.r - h, th: q.th }), scr(Polar { r: q.r + h, th: q.th })], Stroke::new(stroke_w, with_alpha(col, a * w))));
        }
        p.extend(bars);
    }
    // 5★ que não viraram estrela (armas e cópias): um ponto dourado no sulco, no dia em que veio.
    for (t, bi) in &gx.sparks {
        if *t > reach {
            continue;
        }
        let on = shown_focus.map_or(1.0, |f| if f == *bi { 1.0 } else { 1.0 - 0.75 * fk });
        let at = scr(groove(*t));
        p.circle_filled(at, 3.4 * sz, with_alpha(BASE, 0.9 * w * on));
        p.circle_filled(at, 2.4 * sz, with_alpha(mix(SIGNAL, STAR, 0.2), w * on));
    }
    // Ponta: onde a história está agora.
    if reach >= 1.0 {
        p.circle_stroke(scr(groove(1.0)), 4.0, Stroke::new(1.0, with_alpha(STAR, 0.45 * w)));
    }
    // Marcas de mês: um traço curto do lado de fora, além do traço mais longo de um dia (para não
    // ser lido como um dia), e o nome do mês no vão até a próxima volta.
    let small = FontId::proportional(FS_LABEL - 1.0);
    for (t, label) in &gx.ticks {
        if *t > reach {
            continue;
        }
        let q = groove(*t);
        let a = scr(Polar { r: q.r + AMP + 0.003, th: q.th });
        let b = scr(Polar { r: q.r + AMP + 0.009, th: q.th });
        p.line_segment([a, b], Stroke::new(1.0, with_alpha(MUTED, 0.5 * w)));
        p.text(scr(Polar { r: q.r + AMP + 0.022, th: q.th }), Align2::CENTER_CENTER, label, small.clone(), with_alpha(FAINT, 0.85 * w));
    }

    // Mouse no sulco: o dia mais perto do ponto do sulco sob o mouse.
    if let Some(q) = pointer.filter(|_| gx.history && reach >= 1.0 && fk < 0.5) {
        let near = (0..=steps).map(|k| k as f32 / steps as f32).map(|t| (t, scr(groove(t)).distance(q))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((t, _)) = near.filter(|n| n.1 < 14.0) {
            if let Some(day) = gx.days.iter().enumerate().filter(|(_, x)| (x.t - t).abs() <= x.half + 0.006).min_by(|a, b| (a.1.t - t).abs().total_cmp(&(b.1.t - t).abs())).map(|x| x.0) {
                p.ctx().data_mut(|d| d.insert_temp(hover_id, Hover { day, at: scr(groove(gx.days[day].t)) }));
                // O trecho do dia acende.
                let x = &gx.days[day];
                let seg: Vec<Pos2> = (0..=24).map(|k| x.t - x.half + 2.0 * x.half * k as f32 / 24.0).map(|t| scr(groove(t))).collect();
                p.add(egui::Shape::line(seg, Stroke::new(2.0, with_alpha(STAR, 0.7 * w))));
            }
        }
    }

    // Legenda: números, a barra da parte de cada banner e os nomes.
    if gx.history {
        let big = p.layout_no_wrap(super::plural(gx.total, "tiro", "tiros"), FontId::proportional(FS_LABEL + 1.0), Color32::PLACEHOLDER);
        let five = p.layout_no_wrap(format!("  {} 5★", gx.n5), FontId::proportional(FS_LABEL + 1.0), Color32::PLACEHOLDER);
        let span = p.layout_no_wrap(format!("   {}  →  {}", ddmmyyyy(&gx.first), ddmmyyyy(&gx.last)), FontId::proportional(FS_LABEL - 1.0), Color32::PLACEHOLDER);
        let tw = big.size().x + five.size().x + span.size().x;
        let mut x = base.x - tw / 2.0;
        for (g, col) in [(big, TEXT), (five, mix(SIGNAL, STAR, 0.3)), (span, FAINT)] {
            let gy = base.y - g.size().y / 2.0;
            let gw = g.size().x;
            p.galley(pos2(x, gy), g, with_alpha(col, w));
            x += gw;
        }
        // Barra: cada banner na sua parte dos tiros.
        let total = gx.total.max(1) as f32;
        let mut bx = base.x - bar_w / 2.0;
        let gap = 2.0;
        let n = gx.banners.len() as f32;
        let usable = bar_w - gap * (n - 1.0).max(0.0);
        for (i, b) in gx.banners.iter().enumerate() {
            let bw = (usable * b.pulls as f32 / total).max(2.0);
            let on = shown_focus.map_or(1.0, |f| if f == i { 1.0 } else { 1.0 - 0.7 * fk });
            p.rect_filled(Rect::from_min_size(pos2(bx, bar_y - 1.5), vec2(bw, 3.0)), 1.5, with_alpha(b.color, 0.85 * w * on));
            bx += bw + gap;
        }
        for (r, (i, name, five)) in legend {
            let b = &gx.banners[i];
            let hot = focus == Some(i);
            let on = shown_focus.map_or(1.0, |f| if f == i { 1.0 } else { 1.0 - 0.55 * fk });
            if hot {
                p.rect_filled(r, 10.0, with_alpha(STAR, 0.06 * w));
            }
            let cy = r.center().y;
            p.circle_filled(pos2(r.left() + 8.0, cy), 3.5, with_alpha(b.color, w * on));
            let nx = r.left() + 16.0;
            let nw = name.size().x;
            p.galley(pos2(nx, cy - name.size().y / 2.0), name, with_alpha(if hot { STAR } else { MUTED }, w * on));
            if let Some(g) = five {
                p.galley(pos2(nx + nw + 6.0, cy - g.size().y / 2.0), g, with_alpha(mix(SIGNAL, STAR, 0.3), w * on));
            }
        }
    } else {
        p.text(base, Align2::CENTER_CENTER, "Do primeiro lançamento (centro) ao mais recente (borda)", FontId::proportional(FS_LABEL), with_alpha(MUTED, w));
        p.text(base + vec2(0.0, 20.0), Align2::CENTER_CENTER, "Importe o histórico em Convocações para ver os seus tiros neste sulco", FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, w));
    }
}

/// Por cima das estrelas: o cartão do dia sob o mouse.
pub(super) fn over(p: &egui::Painter, gx: &Gx, w: f32, scene: &feats::Scene) {
    if w <= 0.002 {
        return;
    }
    // Cartão do dia: só quando o mouse não está numa estrela (ela tem o cartão dela).
    let Some(h) = p.ctx().data(|d| d.get_temp::<Hover>(egui::Id::unique("sky_galaxy_hover"))) else { return };
    let Some(q) = p.ctx().pointer_hover_pos() else { return };
    if scene.pos.iter().zip(scene.radius.iter()).any(|(c, r)| c.distance(q) < r + 4.0) {
        return;
    }
    let day = &gx.days[h.day];
    p.circle_filled(h.at, 3.0, with_alpha(STAR, w));
    let f = FontId::proportional(FS_LABEL - 1.0);
    let mut lines: Vec<(String, Color32, FontId)> = vec![(ddmmyyyy(&day.date), TEXT, FontId::proportional(FS_LABEL)), (format!("{} {}", day.pulls, if day.pulls == 1 { "tiro" } else { "tiros" }), MUTED, f.clone())];
    // Em que banner foram os tiros do dia (do mais para o menos).
    let mut per: Vec<(usize, u32)> = day.per.iter().copied().enumerate().filter(|x| x.1 > 0).collect();
    per.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (i, n) in per.into_iter().take(3) {
        lines.push((format!("{}  {n}", gx.banners[i].name), mix(gx.banners[i].color, MUTED, 0.35), f.clone()));
    }
    for name in day.fives.iter().take(4) {
        lines.push((format!("★ {name}"), mix(SIGNAL, STAR, 0.3), f.clone()));
    }
    if day.fives.len() > 4 {
        lines.push((format!("+{} 5★", day.fives.len() - 4), mix(SIGNAL, STAR, 0.3), f.clone()));
    }
    let gs: Vec<(Arc<egui::Galley>, Color32)> = lines.into_iter().map(|(s, c, f)| (p.layout_no_wrap(s, f, Color32::PLACEHOLDER), c)).collect();
    let wd = gs.iter().map(|g| g.0.size().x).fold(0.0, f32::max) + 20.0;
    let ht: f32 = gs.iter().map(|g| g.0.size().y + 2.0).sum::<f32>() + 14.0;
    let clip = p.clip_rect();
    let mut at = h.at + vec2(14.0, -ht / 2.0);
    if at.x + wd > clip.right() - 8.0 {
        at.x = h.at.x - 14.0 - wd;
    }
    at.y = at.y.clamp(clip.top() + 8.0, clip.bottom() - ht - 8.0);
    let r = Rect::from_min_size(at, vec2(wd, ht));
    p.rect_filled(r.translate(vec2(0.0, 4.0)).expand(2.0), 10.0, with_alpha(Color32::BLACK, 0.3 * w));
    p.rect(r, 8.0, with_alpha(PANEL, 0.96 * w), Stroke::new(1.0, with_alpha(LINE, w)), egui::StrokeKind::Inside);
    let mut y = r.top() + 7.0;
    for (g, c) in gs {
        let gh = g.size().y;
        p.galley(pos2(r.left() + 10.0, y), g, with_alpha(c, w));
        y += gh + 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sulco_vai_do_centro_a_borda() {
        assert!((groove(0.0).r - R0).abs() < 1e-6);
        assert!((groove(1.0).r - R1).abs() < 1e-6);
        // Voltas: do começo ao fim, TURNS voltas completas.
        assert!((groove(1.0).th - groove(0.0).th - TURNS * TAU).abs() < 1e-4);
    }

    #[test]
    fn estrelas_do_mesmo_dia_se_afastam_pelo_sulco() {
        let gap = STAR_GAP / groove_len();
        // Cinco personagens no mesmo dia (no começo) e um sozinho, longe.
        let v = vec![(1, 0.001), (2, 0.0013), (3, 0.0016), (4, 0.0019), (5, 0.0022), (6, 0.6)];
        let out = spread(v);
        let ids: Vec<u32> = out.iter().map(|x| x.0).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6], "a ordem dos tiros se mantém");
        for w in out.windows(2) {
            assert!(w[1].1 - w[0].1 >= gap - 1e-5, "{} e {} encostadas", w[0].0, w[1].0);
        }
        assert!(out.iter().all(|x| (0.0..=1.0).contains(&x.1)));
        // Quem veio sozinho fica exatamente onde veio.
        assert!((out[5].1 - 0.6).abs() < 1e-6);
    }

    #[test]
    fn sulco_tem_o_mesmo_comprimento_por_tempo() {
        // Comprimento do sulco em 0–0,25 e 0,75–1: iguais (o centro não aperta), com folga pela
        // parte radial.
        let len = |a: f32, b: f32| {
            let n = 2000;
            (0..n)
                .map(|k| {
                    let (t0, t1) = (a + (b - a) * k as f32 / n as f32, a + (b - a) * (k + 1) as f32 / n as f32);
                    let (p, q) = (polar_unit(groove(t0), 1.0), polar_unit(groove(t1), 1.0));
                    let (p, q) = (pos2(p.x, (p.y - 0.5) / TILT), pos2(q.x, (q.y - 0.5) / TILT));
                    p.distance(q)
                })
                .sum::<f32>()
        };
        let (inner, outer) = (len(0.0, 0.25), len(0.75, 1.0));
        assert!((inner / outer - 1.0).abs() < 0.12, "{inner} vs {outer}");
    }
}
