//! Arranjo Convocações: a sua história de tiros como um sulco em espiral (um disco de vinil visto
//! de cima). O centro é o primeiro tiro; o fim do sulco, o último. A distância ao longo do sulco é
//! a data de verdade, e cada volta tem o mesmo comprimento por dia (o centro não aperta).
//!
//! - O volume de tiros é a onda do sulco: larga onde você tirou muito, um fio onde parou. A cor é
//!   a mistura dos banners daquele trecho.
//! - Cada 5★ é um brilho dourado no ponto em que veio.
//! - As estrelas de verdade (com retrato, seleção, busca e zoom) voam para o sulco, no ponto em
//!   que você tirou cada uma pela primeira vez. 50/50 perdido: companheira binária girando.
//! - Quem você nunca tirou fica espalhado e apagado ao fundo, longe do disco e da legenda.
//! - Mouse no sulco: o dia (data, tiros, 5★). Mouse num banner da legenda: o sulco mostra só ele.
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
    fives: Vec<String>,
}

#[derive(Clone)]
pub(super) struct Gx {
    pos: HashMap<u32, Polar>,
    /// Quem você já tirou (o resto fica ao fundo, apagado).
    pulled: std::collections::HashSet<u32>,
    /// Onda: para cada trecho do sulco, os tiros de cada banner (suavizados), e o maior total.
    wave: Vec<Vec<f32>>,
    wave_max: f32,
    /// 5★ fora das estrelas (armas e cópias): (t, banner).
    sparks: Vec<(f32, usize)>,
    banners: Vec<Banner>,
    days: Vec<Day>,
    /// Marcas de mês no sulco: (t, rótulo).
    ticks: Vec<(f32, String)>,
    /// Resonators que vieram num 50/50 perdido.
    binaries: Vec<u32>,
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
/// Trechos da onda.
const BINS: usize = 720;
/// Meia largura máxima da onda (unidades de raio). Abaixo da metade da distância entre voltas.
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

fn ddmmyyyy(s: &str) -> String {
    if s.len() >= 10 {
        format!("{}/{}/{}", &s[8..10], &s[5..7], &s[0..4])
    } else {
        String::new()
    }
}

fn bin_of(t: f32) -> usize {
    ((t.clamp(0.0, 1.0) * BINS as f32) as usize).min(BINS - 1)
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
    let mut binaries = vec![];
    let mut ticks = vec![];
    let mut days: Vec<Day> = vec![];
    let mut raw = vec![vec![0.0f32; banners.len()]; BINS];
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
                _ => days.push(Day { t: tf(&format!("{d} 12:00:00")), half: 0.0, date: d, pulls: 1, fives: vec![] }),
            }
        }
        for d in &mut days {
            d.half = d.pulls as f32 * STEP / 2.0;
            d.t = d.t.clamp(d.half, 1.0 - d.half);
        }
        let (mut di, mut i_day) = (0usize, 0usize);
        for (x, bi, ff) in &all {
            if days[di].date != day_of(x) {
                di += 1;
                i_day = 0;
            }
            let d = &mut days[di];
            let t = (d.t - d.half + (i_day as f32 + 0.5) * STEP).clamp(0.0, 1.0);
            i_day += 1;
            raw[bin_of(t)][*bi] += 1.0;
            if x.rarity == 5 {
                d.fives.push(x.name.clone());
            }
            let rid = (x.resource_type == "character").then(|| x.resource_id.parse::<u32>().ok()).flatten().and_then(|r| lib.resonator(r)).map(|r| r.id);
            if let Some(rid) = rid {
                if matches!(ff, Some(FiftyFifty::Lost)) && !binaries.contains(&rid) {
                    binaries.push(rid);
                }
                // A estrela fica onde você a tirou pela primeira vez.
                if pulled.insert(rid) {
                    pos.insert(rid, groove(t));
                    continue;
                }
            }
            if x.rarity == 5 {
                sparks.push((t, *bi));
            }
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
    // Onda suavizada (gaussiana curta: um multi vira um bojo, não um degrau).
    let kern: Vec<f32> = (-6i32..=6).map(|k| (-(k * k) as f32 / 8.0).exp()).collect();
    let mut wave = vec![vec![0.0f32; banners.len()]; BINS];
    for (b, row) in wave.iter_mut().enumerate() {
        for (j, kw) in kern.iter().enumerate() {
            let s = b as i32 + j as i32 - 6;
            if (0..BINS as i32).contains(&s) {
                for (c, v) in row.iter_mut().enumerate() {
                    *v += raw[s as usize][c] * kw;
                }
            }
        }
    }
    let wave_max = wave.iter().map(|r| r.iter().sum::<f32>()).fold(0.0, f32::max).max(1e-3);
    let n5 = all.iter().filter(|x| x.0.rarity == 5).count();
    let gx = Arc::new(Gx { pos, pulled, wave, wave_max, sparks, banners, days, ticks, binaries, total: all.len(), n5, first, last, history });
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

/// Uma faixa macia ao longo do sulco: `half(t)` é a meia largura (unidades de raio) e `col(t)` a
/// cor do meio; as bordas somem no transparente.
fn ribbon(p: &egui::Painter, scr: &dyn Fn(Polar) -> Pos2, reach: f32, half: &dyn Fn(usize) -> f32, col: &dyn Fn(usize) -> Color32) {
    let mut mesh = egui::Mesh::default();
    let mut prev: Option<u32> = None;
    for b in 0..BINS {
        let t = (b as f32 + 0.5) / BINS as f32;
        if t > reach {
            break;
        }
        let (h, c) = (half(b), col(b));
        let q = groove(t);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(scr(Polar { r: q.r - h, th: q.th }), Color32::TRANSPARENT);
        mesh.colored_vertex(scr(q), c);
        mesh.colored_vertex(scr(Polar { r: q.r + h, th: q.th }), Color32::TRANSPARENT);
        if let Some(a) = prev {
            for k in 0..2 {
                mesh.add_triangle(a + k, a + k + 1, base + k);
                mesh.add_triangle(a + k + 1, base + k + 1, base + k);
            }
        }
        prev = Some(base);
    }
    p.add(mesh);
}

/// Faísca de quatro pontas (o 5★).
fn spark(p: &egui::Painter, c: Pos2, s: f32, col: Color32) {
    radial(p, c, Vec2::splat(s * 3.4), with_alpha(col, 0.32 * col.a() as f32 / 255.0));
    let k = s * 0.22;
    let pts = |d: Vec2, n: Vec2| vec![c + d * s, c + n * k, c - d * s, c - n * k];
    for (d, n) in [(vec2(0.0, 1.0), vec2(1.0, 0.0)), (vec2(1.0, 0.0), vec2(0.0, 1.0))] {
        p.add(egui::Shape::convex_polygon(pts(d, n), col, Stroke::NONE));
    }
}

/// Por baixo das estrelas: o sulco com a onda dos tiros, os 5★, as marcas de mês e a legenda.
/// `w` é o peso do arranjo: ao entrar, o sulco se desenha do centro para fora, como a história
/// tocando. `clock` é o tempo (`None` com "Reduzir movimento").
/// Devolve os brilhos da névoa e dos 5★ para a GPU (somam luz, como as estrelas).
pub(super) fn under(p: &egui::Painter, gx: &Gx, w: f32, aspect: f32, to_screen: &dyn Fn(Pos2) -> Pos2, zoom: f32, clock: Option<f32>) -> Vec<crate::gpu::Glow> {
    let hover_id = egui::Id::unique("sky_galaxy_hover");
    p.ctx().data_mut(|d| d.remove::<Hover>(hover_id));
    let mut glows = vec![];
    if w <= 0.002 {
        return glows;
    }
    let (now, reduced) = (clock.unwrap_or(0.0), clock.is_none());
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

    // Núcleo: um brilho pequeno onde a história começa.
    let c = scr(groove(0.0));
    radial(p, c, Vec2::splat(22.0 * zoom.sqrt()), with_alpha(STAR, 0.07 * w));
    // O fio do sulco, até onde a história já tocou.
    let steps = 480;
    let pts: Vec<Pos2> = (0..=steps).map(|k| k as f32 / steps as f32).take_while(|t| *t <= reach).map(|t| scr(groove(t))).collect();
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0, with_alpha(STAR, 0.10 * w))));
    }
    // A onda: largura = tiros daquele trecho (raiz, para um dia de 10 não sumir perto de um de 100);
    // cor = mistura dos banners. Com um banner em foco, o resto recua e ele ganha a onda dele.
    if gx.history {
        let total = |b: usize| gx.wave[b].iter().sum::<f32>();
        let amp = |v: f32| AMP * (v / gx.wave_max).sqrt();
        let blend = |b: usize| -> Color32 {
            let s = total(b);
            if s <= 1e-4 {
                return STAR;
            }
            let (mut r, mut g, mut bl) = (0.0, 0.0, 0.0);
            for (i, v) in gx.wave[b].iter().enumerate() {
                let c = gx.banners[i].color;
                r += c.r() as f32 * v;
                g += c.g() as f32 * v;
                bl += c.b() as f32 * v;
            }
            Color32::from_rgb((r / s) as u8, (g / s) as u8, (bl / s) as u8)
        };
        let dim = 1.0 - 0.75 * fk;
        // Névoa: luz somada ao longo da onda (GPU), mais forte onde você tirou mais. Um dia cheio
        // vira uma nuvem acesa; um mês parado, o fio escuro.
        let wobble = |b: usize| if reduced { 1.0 } else { 0.9 + 0.1 * (now * 0.6 + b as f32 * 0.37).sin() };
        for b in (0..BINS).step_by(3) {
            let t = (b as f32 + 0.5) / BINS as f32;
            if t > reach {
                break;
            }
            let v = total(b);
            if v < 0.05 {
                continue;
            }
            let a = (v / gx.wave_max).sqrt();
            let q = groove(t);
            let c = scr(q);
            let px = scr(Polar { r: q.r + AMP, th: q.th }).distance(c);
            glows.push(crate::gpu::Glow { center: c, radius: px * (0.9 + 1.6 * a), color: with_alpha(blend(b), (0.05 + 0.22 * a) * w * dim * wobble(b)), spikes: 0.0 });
        }
        ribbon(p, &scr, reach, &|b| amp(total(b)), &|b| with_alpha(blend(b), 0.42 * w * dim));
        ribbon(p, &scr, reach, &|b| amp(total(b)) * 0.35, &|b| with_alpha(mix(blend(b), STAR, 0.4), 0.5 * w * dim));
        if let Some(f) = shown_focus.filter(|_| fk > 0.01) {
            let col = gx.banners[f].color;
            ribbon(p, &scr, reach, &|b| amp(gx.wave[b][f]), &|b| with_alpha(col, 0.6 * w * fk * (gx.wave[b][f] > 1e-3) as u8 as f32));
            ribbon(p, &scr, reach, &|b| amp(gx.wave[b][f]) * 0.35, &|b| with_alpha(mix(col, STAR, 0.5), 0.7 * w * fk * (gx.wave[b][f] > 1e-3) as u8 as f32));
        }
    }
    // 5★ que não viraram estrela (armas e cópias): faísca dourada no ponto em que vieram.
    let sz = zoom.sqrt().clamp(0.85, 1.8);
    for (k, (t, bi)) in gx.sparks.iter().enumerate() {
        if *t > reach {
            continue;
        }
        let tw = if reduced { 1.0 } else { 0.85 + 0.15 * (now * 1.1 + h01(k as u64) * TAU).sin() };
        let on = shown_focus.map_or(1.0, |f| if f == *bi { 1.0 } else { 1.0 - 0.75 * fk });
        let at = scr(groove(*t));
        spark(p, at, 4.2 * sz, with_alpha(mix(SIGNAL, STAR, 0.35), w * tw * on));
        glows.push(crate::gpu::Glow { center: at, radius: 16.0 * sz, color: with_alpha(SIGNAL, 0.55 * w * tw * on), spikes: 1.0 });
    }
    // Ponta: onde a história está agora (pulsa de leve).
    if reach >= 1.0 {
        let ph = if reduced { 0.5 } else { 0.5 + 0.5 * (now * 1.4).sin() };
        p.circle_stroke(scr(groove(1.0)), 4.0 + 2.0 * ph, Stroke::new(1.0, with_alpha(STAR, (0.3 + 0.25 * ph) * w)));
    }
    // Marcas de mês: um traço curto atravessando o sulco e o nome do mês, no vão até a próxima
    // volta.
    let small = FontId::proportional(FS_LABEL - 2.0);
    for (t, label) in &gx.ticks {
        if *t > reach {
            continue;
        }
        let q = groove(*t);
        let a = scr(Polar { r: q.r - AMP * 0.7, th: q.th });
        let b = scr(Polar { r: q.r + AMP * 0.7, th: q.th });
        p.line_segment([a, b], Stroke::new(1.0, with_alpha(MUTED, 0.5 * w)));
        p.text(scr(Polar { r: q.r + AMP + 0.016, th: q.th }), Align2::CENTER_CENTER, label, small.clone(), with_alpha(FAINT, 0.85 * w));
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
        let big = p.layout_no_wrap(format!("{} tiros", gx.total), FontId::proportional(FS_LABEL + 1.0), Color32::PLACEHOLDER);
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
        p.text(base + vec2(0.0, 20.0), Align2::CENTER_CENTER, "Importe o histórico em Convocações para ver os seus tiros neste sulco", FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, w));
    }
    glows
}

/// Por cima das estrelas: a companheira das binárias (50/50 perdido) e o cartão do dia sob o mouse.
pub(super) fn over(p: &egui::Painter, gx: &Gx, w: f32, scene: &feats::Scene) {
    if w <= 0.002 {
        return;
    }
    for id in &gx.binaries {
        let Some(k) = scene.ids.iter().position(|x| x == id) else { continue };
        let (c, r) = (scene.pos[k], scene.radius[k]);
        let orbit = r + 9.0;
        let a = if scene.reduced { 0.8 } else { (scene.t * 1.3) as f32 + h01(*id as u64) * TAU };
        p.circle_stroke(c, orbit, Stroke::new(0.7, with_alpha(Color32::from_gray(170), 0.28 * w)));
        let b = c + vec2(a.cos(), a.sin() * 0.75) * orbit;
        radial(p, b, Vec2::splat(6.0), with_alpha(Color32::from_gray(220), 0.25 * w));
        p.circle_filled(b, 2.0, with_alpha(Color32::from_gray(225), w));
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
