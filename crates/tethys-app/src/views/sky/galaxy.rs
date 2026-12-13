//! Arranjo Convocações: a sua história de tiros como um sulco em espiral (como um disco de
//! vinil visto de cima). O centro é o primeiro tiro; o fim do sulco, o último. A distância ao
//! longo do sulco é a data de verdade, com uma marca por mês.
//!
//! - Cada tiro é um grão no sulco, na cor do banner: os multis viram nós e os meses sem tiro
//!   viram vãos. 4★ brilham em violeta e 5★ em ouro.
//! - As estrelas de verdade (com retrato, seleção, busca e zoom) voam para o sulco, no ponto em
//!   que você tirou cada uma pela primeira vez.
//! - 50/50 perdido: a estrela que veio no lugar ganha uma companheira (binária) girando em volta.
//! - Quem você nunca tirou fica espalhado e apagado ao fundo, longe do disco.
//!
//! Sem histórico importado, o sulco é o dos lançamentos (ordem da fonte), sem grãos: nenhum tiro
//! é inventado.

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

#[derive(Clone)]
struct Grain {
    t: f32,
    /// Deslocamento para fora/dentro do sulco (unidades de raio).
    dr: f32,
    banner: usize,
    rarity: u8,
    seed: u64,
}

#[derive(Clone)]
pub(super) struct Gx {
    pos: HashMap<u32, Polar>,
    /// Quem você já tirou (o resto fica ao fundo, apagado).
    pulled: std::collections::HashSet<u32>,
    grains: Vec<Grain>,
    banners: Vec<Banner>,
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

/// Inclinação do disco (o eixo vertical encolhe de leve).
const TILT: f32 = 0.86;
const R0: f32 = 0.05;
const R1: f32 = 0.45;
/// Voltas do sulco do centro à borda.
const TURNS: f32 = 2.6;

const BANNER_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xA7, 0x8B, 0xFA),
    Color32::from_rgb(0x7D, 0xD3, 0xFC),
    Color32::from_rgb(0x5E, 0xEA, 0xD4),
    Color32::from_rgb(0xF9, 0xA8, 0xD4),
    Color32::from_rgb(0xFD, 0xBA, 0x74),
    Color32::from_rgb(0xBE, 0xF2, 0x64),
];

const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

fn h01(x: u64) -> f32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Ponto do sulco na fração `t` (0 = primeiro tiro, 1 = último).
fn groove(t: f32) -> Polar {
    let t = t.clamp(0.0, 1.0);
    Polar { r: R0 + (R1 - R0) * t, th: -FRAC_PI_2 + t * TURNS * TAU }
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
            // O banner com mais tiros leva a primeira cor (a mais calma).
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
    let mut grains = vec![];
    let mut binaries = vec![];
    let mut ticks = vec![];
    let (first, last) = (all.first().map(|x| x.0.obtained_at.clone()).unwrap_or_default(), all.last().map(|x| x.0.obtained_at.clone()).unwrap_or_default());
    if history {
        let t0 = feats::parse_at(&first).unwrap_or(0);
        let t1 = feats::parse_at(&last).unwrap_or(t0 + 1).max(t0 + 1);
        let tf = |s: &str| ((feats::parse_at(s).unwrap_or(t0) - t0) as f64 / (t1 - t0) as f64) as f32;
        // Os tiros de um mesmo dia se espalham ao longo do sulco em volta do ponto do dia (um
        // dia de 100 tiros vira um trecho longo; um dia de 1, um ponto), em ordem.
        let mut per_day: HashMap<&str, usize> = HashMap::new();
        for (x, _, _) in &all {
            *per_day.entry(&x.obtained_at[..x.obtained_at.len().min(10)]).or_default() += 1;
        }
        let mut seen_day: HashMap<&str, usize> = HashMap::new();
        const STEP: f32 = 0.0007;
        for (k, (x, bi, ff)) in all.iter().enumerate() {
            let day = &x.obtained_at[..x.obtained_at.len().min(10)];
            let n_day = per_day[day];
            let i_day = seen_day.entry(day).or_default();
            let t = (tf(&format!("{day} 12:00:00")) + (*i_day as f32 - n_day as f32 / 2.0) * STEP).clamp(0.0, 1.0);
            *i_day += 1;
            let rid = (x.resource_type == "character").then(|| x.resource_id.parse::<u32>().ok()).flatten().and_then(|r| lib.resonator(r)).map(|r| r.id);
            if let Some(rid) = rid {
                if matches!(ff, Some(FiftyFifty::Lost)) && !binaries.contains(&rid) {
                    binaries.push(rid);
                }
                // A estrela fica onde você a tirou pela primeira vez; as cópias viram grão.
                if pulled.insert(rid) {
                    pos.insert(rid, groove(t));
                    continue;
                }
            }
            let seed = k as u64 * 0x9E37 + 11;
            let spread = match x.rarity {
                5 => 0.006,
                4 => 0.012,
                _ => 0.022,
            };
            grains.push(Grain { t, dr: (h01(seed) - 0.5) * 2.0 * spread, banner: *bi, rarity: x.rarity, seed });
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
        // Quem você nunca tirou: espalhado ao fundo, longe do disco (nada de anel).
        let rest: Vec<&Resonator> = lib.resonators.iter().filter(|r| !pos.contains_key(&r.id)).collect();
        for r in rest {
            let (a, u) = (h01(r.id as u64 * 7 + 1), h01(r.id as u64 * 13 + 5));
            pos.insert(r.id, Polar { r: R1 + 0.1 + 0.32 * u * u, th: a * TAU });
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
    let n5 = all.iter().filter(|x| x.0.rarity == 5).count();
    let gx = Arc::new(Gx { pos, pulled, grains, banners, ticks, binaries, total: all.len(), n5, first, last, history });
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
}

fn polar_unit(p: Polar, aspect: f32) -> Pos2 {
    pos2(0.5 + p.r * p.th.cos() / aspect, 0.5 + p.r * p.th.sin() * TILT)
}

/// Por baixo das estrelas: o sulco, os grãos dos tiros, as marcas de mês, o começo e o fim, e
/// a legenda dos banners. `w` é o peso do arranjo: ao entrar, o sulco se desenha do centro para
/// fora, como a história tocando. `clock` é o tempo (`None` com "Reduzir movimento").
pub(super) fn under(p: &egui::Painter, gx: &Gx, w: f32, aspect: f32, to_screen: &dyn Fn(Pos2) -> Pos2, zoom: f32, clock: Option<f32>) {
    if w <= 0.002 {
        return;
    }
    let (now, reduced) = (clock.unwrap_or(0.0), clock.is_none());
    let scr = |q: Polar| to_screen(polar_unit(q, aspect));
    let reach = (w * 1.08).min(1.0);
    let c = scr(groove(0.0));
    // Núcleo: um brilho pequeno onde a história começa.
    radial(p, c, Vec2::splat(26.0 * zoom.sqrt()), with_alpha(STAR, 0.08 * w));
    // O sulco: um fio fino que se desenha até onde a história já tocou.
    let steps = 360;
    let pts: Vec<Pos2> = (0..=steps).map(|k| k as f32 / steps as f32).take_while(|t| *t <= reach).map(|t| scr(groove(t))).collect();
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts.clone(), Stroke::new(5.0, with_alpha(STAR, 0.025 * w))));
        p.add(egui::Shape::line(pts, Stroke::new(1.0, with_alpha(STAR, 0.12 * w))));
    }
    // Ponta: onde a história está agora (pulsa de leve).
    if let Some(tip) = (reach >= 1.0).then(|| scr(groove(1.0))) {
        let ph = if reduced { 0.5 } else { 0.5 + 0.5 * (now * 1.4).sin() };
        p.circle_stroke(tip, 5.0 + 2.0 * ph, Stroke::new(1.0, with_alpha(STAR, (0.35 + 0.25 * ph) * w)));
    }
    // Grãos dos tiros.
    let sz_k = zoom.sqrt().clamp(0.8, 1.8);
    let mut mesh = egui::Mesh::default();
    for g in &gx.grains {
        if g.t > reach {
            continue;
        }
        let mut q = groove(g.t);
        q.r += g.dr;
        let pt = scr(q);
        let col = gx.banners.get(g.banner).map_or(STAR, |b| b.color);
        let tw = if reduced { 1.0 } else { 0.8 + 0.2 * (now * (0.7 + 1.3 * h01(g.seed ^ 3)) + h01(g.seed) * TAU).sin() };
        match g.rarity {
            5 => {
                radial(p, pt, Vec2::splat(9.0 * sz_k), with_alpha(SIGNAL, 0.35 * w * tw));
                p.circle_filled(pt, 1.8 * sz_k, with_alpha(mix(SIGNAL, STAR, 0.5), w));
            }
            4 => {
                radial(p, pt, Vec2::splat(5.0 * sz_k), with_alpha(mix(col, Color32::from_rgb(0xC4, 0xB5, 0xFD), 0.5), 0.3 * w * tw));
                mesh.add_colored_rect(Rect::from_center_size(pt, Vec2::splat(1.7 * sz_k)), with_alpha(mix(col, STAR, 0.35), 0.9 * w));
            }
            _ => {
                let s = (0.9 + 0.6 * h01(g.seed ^ 7)) * sz_k;
                mesh.add_colored_rect(Rect::from_center_size(pt, Vec2::splat(s)), with_alpha(col, (0.35 + 0.25 * h01(g.seed ^ 9)) * w * tw));
            }
        }
    }
    p.add(mesh);
    // Marcas de mês: um traço curto atravessando o sulco e o nome do mês do lado de fora.
    let small = FontId::proportional(FS_LABEL - 2.0);
    for (t, label) in &gx.ticks {
        if *t > reach {
            continue;
        }
        let q = groove(*t);
        let a = scr(Polar { r: q.r - 0.012, th: q.th });
        let b = scr(Polar { r: q.r + 0.012, th: q.th });
        p.line_segment([a, b], Stroke::new(1.0, with_alpha(MUTED, 0.6 * w)));
        let lp = scr(Polar { r: q.r + 0.034, th: q.th });
        p.text(lp, Align2::CENTER_CENTER, label, small.clone(), with_alpha(FAINT, 0.9 * w));
    }
    // Começo e fim, com as datas.
    if gx.history {
        p.text(c + vec2(0.0, 16.0), Align2::CENTER_TOP, format!("1º tiro · {}", ddmmyyyy(&gx.first)), small.clone(), with_alpha(MUTED, w));
        if reach >= 1.0 {
            let out = scr(Polar { r: R1 + 0.045, th: groove(1.0).th });
            p.text(out, Align2::CENTER_CENTER, format!("último · {}", ddmmyyyy(&gx.last)), small.clone(), with_alpha(MUTED, w));
        }
    } else {
        p.text(c + vec2(0.0, 16.0), Align2::CENTER_TOP, "primeiro lançamento", small.clone(), with_alpha(MUTED, w));
        if reach >= 1.0 {
            let out = scr(Polar { r: R1 + 0.045, th: groove(1.0).th });
            p.text(out, Align2::CENTER_CENTER, "mais recente", small.clone(), with_alpha(MUTED, w));
        }
    }
    // Legenda embaixo do disco (anda com o mapa): os números e os banners com a cor de cada um.
    let base = to_screen(polar_unit(Polar { r: R1 + 0.09, th: FRAC_PI_2 }, aspect));
    let head = if gx.history { format!("{} tiros · {} 5★ · de {} a {}", gx.total, gx.n5, ddmmyyyy(&gx.first), ddmmyyyy(&gx.last)) } else { "Sem histórico importado: o sulco mostra os lançamentos, na ordem da fonte".to_owned() };
    p.text(base, Align2::CENTER_CENTER, head, FontId::proportional(FS_LABEL), with_alpha(MUTED, w));
    if gx.history {
        let font = FontId::proportional(FS_LABEL - 1.0);
        let parts: Vec<(Color32, Arc<egui::Galley>)> = gx.banners.iter().map(|b| (b.color, p.layout_no_wrap(format!("{} {} · {} 5★", b.name, b.pulls, b.fives), font.clone(), Color32::PLACEHOLDER))).collect();
        let gap = 18.0;
        let total: f32 = parts.iter().map(|(_, g)| g.size().x + 12.0).sum::<f32>() + gap * (parts.len().saturating_sub(1)) as f32;
        let mut x = base.x - total / 2.0;
        let y = base.y + 20.0;
        for (col, g) in parts {
            p.circle_filled(pos2(x + 4.0, y), 3.5, with_alpha(col, w));
            let gw = g.size().x;
            p.galley(pos2(x + 12.0, y - g.size().y / 2.0), g, with_alpha(TEXT, w));
            x += gw + 12.0 + gap;
        }
        p.text(pos2(base.x, y + 18.0), Align2::CENTER_CENTER, "centro = 1º tiro · ao longo do sulco = data · ouro 5★ · violeta 4★ · binária = 50/50 perdido · apagados ao fundo = ainda não tirados", FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, w));
    } else {
        p.text(base + vec2(0.0, 18.0), Align2::CENTER_CENTER, "importe o histórico em Convocações para ver os seus tiros aqui", FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, w));
    }
}

/// Por cima das estrelas: a companheira das binárias (50/50 perdido) girando em volta.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sulco_vai_do_centro_a_borda() {
        assert_eq!(groove(0.0).r, R0);
        assert_eq!(groove(1.0).r, R1);
        // Voltas: do começo ao fim, TURNS voltas completas.
        assert!((groove(1.0).th - groove(0.0).th - TURNS * TAU).abs() < 1e-4);
    }
}
