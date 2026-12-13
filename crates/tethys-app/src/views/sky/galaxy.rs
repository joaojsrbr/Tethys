//! Arranjo Convocações: o próprio céu vira a sua galáxia espiral.
//!
//! As estrelas de verdade (com retrato, seleção, busca e zoom) voam para os braços:
//! - Cada banner (tipo de pool) é um braço; o tempo corre do centro para fora.
//! - Cada Resonator fica no ponto do braço em que você o tirou pela primeira vez.
//! - Quem você nunca tirou fica num halo apagado em volta do disco.
//! - Os outros tiros (armas, 3★) são a poeira dos braços: 4★ violeta, 3★ grão fino.
//! - 50/50 perdido: a estrela que veio no lugar ganha uma companheira (binária) girando em volta.
//!
//! Sem histórico importado, a galáxia é a da fonte: um braço só, na ordem de lançamento.

use super::*;
use tethys_sync::convene::{self as cv, FiftyFifty};

/// Ponto em coordenadas polares do disco: raio em frações da altura do plot, ângulo em rad.
#[derive(Clone, Copy)]
struct Polar {
    r: f32,
    th: f32,
}

#[derive(Clone)]
struct ArmDeco {
    name: String,
    color: Color32,
    /// Poeira: (ponto, raridade, semente, posição no braço 0–1).
    dust: Vec<(Polar, u8, u64, f32)>,
    /// Ponta de fora do braço (onde vai o nome).
    tip: Polar,
    /// Ângulo de saída do braço.
    off: f32,
    pulls: usize,
    fives: usize,
}

#[derive(Clone)]
pub(super) struct Gx {
    pos: HashMap<u32, Polar>,
    /// Quem você já tirou (o resto fica no halo, apagado).
    pulled: std::collections::HashSet<u32>,
    arms: Vec<ArmDeco>,
    /// Resonators que vieram num 50/50 perdido.
    binaries: Vec<u32>,
    total: usize,
    n5: usize,
    since: String,
    pub(super) history: bool,
}

#[derive(Clone)]
struct Cached {
    stamp: f64,
    gx: Arc<Gx>,
}

/// Inclinação do disco (o eixo vertical encolhe: o disco é visto de leve inclinado).
const TILT: f32 = 0.8;
const R0: f32 = 0.06;
const R1: f32 = 0.47;
const WIND: f32 = 1.75;

pub(super) const ARM_COLORS: [Color32; 6] = [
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

/// Ponto do braço `off` na fração `t` (0 = centro, 1 = ponta).
fn on_arm(off: f32, t: f32) -> Polar {
    let r = R0 + (R1 - R0) * t.clamp(0.0, 1.0).powf(0.85);
    Polar { r, th: off + WIND * (r / R0).ln() }
}

/// Monta (e guarda até a próxima entrada no céu) a galáxia.
pub(super) fn layout(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> Arc<Gx> {
    let id = egui::Id::unique("sky_galaxy_gx");
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id)).filter(|c| c.stamp == cx.entered) {
        return c.gx;
    }
    // Banners: (nome, tiros em ordem cronológica, 5★ com 50/50).
    struct Pool {
        name: String,
        pulls: Vec<cv::Pull>,
        ff: HashMap<String, FiftyFifty>,
    }
    let mut pools: Vec<Pool> = vec![];
    if let Ok(conn) = cv::open(&cx.store.data_dir) {
        if let Some(p) = cv::profiles(&conn).ok().and_then(|v| v.into_iter().next()) {
            let all_pools = cv::load_pools(&conn, p.id).unwrap_or_default();
            let pulls = cv::load_pulls(&conn, p.id).unwrap_or_default();
            for pool in &all_pools {
                let mut mine: Vec<cv::Pull> = pulls.iter().filter(|x| x.pool_type == pool.pool_type).cloned().collect();
                if mine.is_empty() {
                    continue;
                }
                // Cronológico: data, e no mesmo segundo o índice maior é o mais antigo.
                mine.sort_by(|a, b| a.obtained_at.cmp(&b.obtained_at).then(b.source_index.cmp(&a.source_index)));
                let stats = cv::pool_stats(pool, &mine);
                let ff = stats.fives.iter().filter_map(|f| Some((f.pull.fingerprint.clone(), f.fifty_fifty?))).collect();
                pools.push(Pool { name: if pool.short_name.is_empty() { pool.name.clone() } else { pool.short_name.clone() }, pulls: mine, ff });
            }
        }
    }
    pools.sort_by_key(|a| std::cmp::Reverse(a.pulls.len()));

    let mut pos: HashMap<u32, Polar> = HashMap::new();
    let mut pulled = std::collections::HashSet::new();
    let mut arms = vec![];
    let mut binaries = vec![];
    let (mut total, mut n5) = (0, 0);
    let n_arms = pools.len().max(1);
    // Tempo único para todos os braços: o raio é a posição do tiro na sua história inteira (do
    // primeiro ao último, em qualquer banner). Um banner com poucos tiros tem um braço ralo, só
    // nos trechos em que você tirou nele, em vez de uma faixa cheia de ponta a ponta.
    let mut all: Vec<(usize, usize)> = pools.iter().enumerate().flat_map(|(ai, p)| (0..p.pulls.len()).map(move |i| (ai, i))).collect();
    all.sort_by(|a, b| {
        let (x, y) = (&pools[a.0].pulls[a.1], &pools[b.0].pulls[b.1]);
        x.obtained_at.cmp(&y.obtained_at).then(y.source_index.cmp(&x.source_index))
    });
    let first_at = all.first().map(|(a, i)| pools[*a].pulls[*i].obtained_at.clone()).unwrap_or_default();
    let n_all = all.len().max(2) as f32;
    let mut dust: Vec<Vec<(Polar, u8, u64, f32)>> = vec![vec![]; pools.len()];
    let mut span: Vec<f32> = vec![0.0; pools.len()];
    for (rank, (ai, i)) in all.iter().enumerate() {
        let (pool, x) = (&pools[*ai], &pools[*ai].pulls[*i]);
        let off = *ai as f32 / n_arms as f32 * TAU;
        let t = rank as f32 / (n_all - 1.0);
        span[*ai] = span[*ai].max(t);
        let seed = (*ai as u64) << 32 | *i as u64;
        let lost = matches!(pool.ff.get(&x.fingerprint), Some(FiftyFifty::Lost));
        let rid = (x.resource_type == "character").then(|| x.resource_id.parse::<u32>().ok()).flatten().and_then(|r| lib.resonator(r)).map(|r| r.id);
        if let Some(rid) = rid {
            if lost && !binaries.contains(&rid) {
                binaries.push(rid);
            }
            // A estrela fica onde você a tirou pela primeira vez; as cópias viram poeira.
            if pulled.insert(rid) {
                pos.insert(rid, on_arm(off, t));
                continue;
            }
        }
        // Poeira espalhada em volta da linha do braço (mais aberta na borda, como num disco).
        let mut q = on_arm(off, t);
        q.th += (h01(seed) - 0.5) * (0.18 + 0.22 * t);
        q.r += (h01(seed ^ 0xABCD) - 0.5) * (0.014 + 0.045 * t);
        dust[*ai].push((q, x.rarity, seed, t));
    }
    for (ai, pool) in pools.iter().enumerate() {
        let off = ai as f32 / n_arms as f32 * TAU;
        let fives = pool.pulls.iter().filter(|p| p.rarity == 5).count();
        total += pool.pulls.len();
        n5 += fives;
        arms.push(ArmDeco { name: pool.name.clone(), color: ARM_COLORS[ai % ARM_COLORS.len()], dust: std::mem::take(&mut dust[ai]), tip: on_arm(off, span[ai] + 0.09), off, pulls: pool.pulls.len(), fives });
    }
    let history = !pools.is_empty();
    // Sem histórico: um braço só, na ordem da fonte. Com histórico: quem falta vai para o halo.
    let mut rest: Vec<&Resonator> = lib.resonators.iter().filter(|r| !pos.contains_key(&r.id)).collect();
    rest.sort_by_key(|r| r.source_order);
    let m = rest.len().max(1) as f32;
    if history {
        for (k, r) in rest.iter().enumerate() {
            // Halo: soltas num anel largo em volta do disco, espalhadas (nada de relógio).
            let (j, u) = (h01(r.id as u64 * 7 + 1), h01(r.id as u64 * 13 + 5));
            pos.insert(r.id, Polar { r: R1 + 0.06 + 0.09 * u, th: -FRAC_PI_2 + (k as f32 + 0.5) / m * TAU + (j - 0.5) * 0.9 / m * TAU });
        }
    } else {
        // Sem histórico: a galáxia dos lançamentos. Um braço por elemento, do primeiro Resonator
        // (centro) ao mais recente (borda), na ordem da fonte.
        let els = &lib.elements;
        let ne = els.len().max(1);
        for (ei, e) in els.iter().enumerate() {
            let mine: Vec<&&Resonator> = rest.iter().filter(|r| r.element_id == e.id).collect();
            let n = mine.len().max(2) as f32;
            let off = ei as f32 / ne as f32 * TAU;
            for (k, r) in mine.iter().enumerate() {
                pos.insert(r.id, on_arm(off, 0.08 + 0.92 * k as f32 / (n - 1.0)));
                pulled.insert(r.id);
            }
            arms.push(ArmDeco { name: loc(&e.name).to_owned(), color: element_color(&e.key), dust: vec![], tip: on_arm(off, 1.09), off, pulls: mine.len(), fives: 0 });
        }
        for r in &rest {
            pulled.insert(r.id);
            pos.entry(r.id).or_insert(Polar { r: R0, th: 0.0 });
        }
    }
    let since = if first_at.len() >= 10 { format!("desde {}/{}/{}", &first_at[8..10], &first_at[5..7], &first_at[0..4]) } else { String::new() };
    let gx = Arc::new(Gx { pos, pulled, arms, binaries, total, n5, since, history });
    ctx.data_mut(|d| d.insert_temp(id, Cached { stamp: cx.entered, gx: gx.clone() }));
    gx
}

impl Gx {
    /// Posição 0–1 (no plot) do Resonator `id` no disco.
    pub(super) fn unit(&self, id: u32, aspect: f32) -> Pos2 {
        self.pos.get(&id).map(|p| polar_unit(*p, aspect)).unwrap_or(pos2(0.5, 0.5))
    }
    /// Já tirado (fora do halo)?
    pub(super) fn pulled(&self, id: u32) -> bool {
        self.pulled.contains(&id)
    }
}

fn polar_unit(p: Polar, aspect: f32) -> Pos2 {
    pos2(0.5 + p.r * p.th.cos() / aspect, 0.5 + p.r * p.th.sin() * TILT)
}

/// Decoração do arranjo (por baixo das estrelas): bojo, faixas dos braços, poeira dos tiros,
/// nomes dos banners e o halo de quem falta. `w` é o peso do arranjo (entra e sai esmaecendo; a
/// poeira acende do centro para fora). `to_screen` leva do 0–1 do plot para a tela.
/// `clock` é o tempo da animação (`None` com "Reduzir movimento": tudo parado).
pub(super) fn under(p: &egui::Painter, gx: &Gx, w: f32, aspect: f32, to_screen: &dyn Fn(Pos2) -> Pos2, zoom: f32, clock: Option<f32>) {
    let (now, reduced) = (clock.unwrap_or(0.0), clock.is_none());
    if w <= 0.002 {
        return;
    }
    let scr = |q: Polar| to_screen(polar_unit(q, aspect));
    let c = to_screen(pos2(0.5, 0.5));
    // Pixels por unidade de raio (o raio é medido na altura do plot, já com o zoom).
    let hpx = (scr(Polar { r: 0.1, th: FRAC_PI_2 }).y - c.y).abs() * 10.0 / TILT;
    let breathe = if reduced { 1.0 } else { 0.9 + 0.1 * (now * 0.5).sin() };
    // Bojo: halo frio largo, corpo morno e um núcleo pequeno e quente (achatado pela inclinação).
    let warm = Color32::from_rgb(0xF5, 0xD0, 0x8A);
    radial(p, c, vec2(hpx * 0.55, hpx * 0.55 * TILT), with_alpha(Color32::from_rgb(0x8B, 0x7C, 0xF6), 0.05 * w));
    radial(p, c, vec2(hpx * 0.24, hpx * 0.24 * TILT * 0.8), with_alpha(warm, 0.1 * w * breathe));
    radial(p, c, vec2(hpx * 0.09, hpx * 0.09 * TILT * 0.8), with_alpha(warm, 0.28 * w * breathe));
    radial(p, c, vec2(hpx * 0.03, hpx * 0.03 * TILT), with_alpha(STAR, 0.55 * w * breathe));
    // A poeira acende do centro para fora conforme o arranjo entra.
    let reach = w * 1.15;
    for (ai, arm) in gx.arms.iter().enumerate() {
        // Sem histórico, a bruma dos braços de elemento é procedural e é só bruma: não vira poeira
        // de tiro (seria dado inventado).
        let synth: Vec<(Polar, u8, u64, f32)> = if gx.history {
            vec![]
        } else {
            (0..90u64)
                .map(|k| {
                    let s = (ai as u64) << 20 | k;
                    let t = 0.08 + 0.92 * h01(s * 31 + 7);
                    let mut q = on_arm(arm.off, t);
                    q.th += (h01(s * 17 + 3) - 0.5) * (0.16 + 0.2 * t);
                    q.r += (h01(s * 11 + 1) - 0.5) * (0.014 + 0.04 * t);
                    (q, 0, s, t)
                })
                .collect()
        };
        let grains = if gx.history { &arm.dust } else { &synth };
        // Bruma do braço: nuvens macias só onde há tiros (um banner ralo fica ralo).
        let step = (grains.len() / 70).max(1);
        for (q, _, seed, t) in grains.iter().step_by(step) {
            if *t > reach {
                continue;
            }
            let s = hpx * (0.028 + 0.035 * t) * (0.7 + 0.6 * h01(seed ^ 0x55));
            radial(p, scr(*q), vec2(s, s * 0.75), with_alpha(mix(arm.color, STAR, 0.15), 0.05 * w));
        }
        let mut dust = egui::Mesh::default();
        for (q, rar, seed, t) in &arm.dust {
            if *t > reach {
                continue;
            }
            let pt = scr(*q);
            let tw = if reduced { 1.0 } else { 0.7 + 0.3 * (now * (0.8 + 1.6 * h01(seed ^ 3)) + h01(*seed) * TAU).sin() };
            let (sz, col, a) = match rar {
                5 => (2.4, SIGNAL, 0.85),
                4 => (1.7, mix(arm.color, Color32::from_rgb(0xC4, 0xB5, 0xFD), 0.5), 0.6),
                _ => (0.9 + 0.7 * h01(seed ^ 7), mix(arm.color, STAR, 0.3), 0.22 + 0.2 * h01(seed ^ 9)),
            };
            let sz = sz * zoom.sqrt().clamp(0.8, 1.8);
            dust.add_colored_rect(Rect::from_center_size(pt, Vec2::splat(sz)), with_alpha(col, a * w * tw));
            if *rar >= 4 {
                radial(p, pt, Vec2::splat(sz * if *rar == 5 { 5.0 } else { 3.0 }), with_alpha(col, 0.18 * w * tw));
            }
        }
        p.add(dust);
        // Nome do banner onde o braço termina (o último tiro nele), quando o arranjo já entrou.
        if !arm.name.is_empty() && reach > 0.95 {
            let a = ((reach - 0.95) / 0.2).clamp(0.0, 1.0) * w;
            let tp = scr(arm.tip);
            p.text(tp, Align2::CENTER_CENTER, arm.name.to_uppercase(), FontId::new(FS_LABEL - 2.0, theme::strong()), with_alpha(mix(arm.color, STAR, 0.2), 0.7 * a));
            let sub = if gx.history { format!("{} tiros · {} 5★", arm.pulls, arm.fives) } else { format!("{} Resonators", arm.pulls) };
            p.text(tp + vec2(0.0, 13.0), Align2::CENTER_CENTER, sub, FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, 0.8 * a));
        }
    }
    // Halo de quem você ainda não tirou: estrelas soltas e apagadas; só uma legenda discreta.
    if gx.history {
        let top = scr(Polar { r: R1 + 0.18, th: -FRAC_PI_2 });
        p.text(top, Align2::CENTER_CENTER, "halo · ainda não tirados", FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, 0.6 * w));
    }
    // Legenda do disco, embaixo dele (anda com o mapa).
    let base = scr(Polar { r: R1 + if gx.history { 0.15 } else { 0.12 }, th: FRAC_PI_2 });
    let (line, key) = if gx.history {
        let mut s = format!("{} tiros · {} 5★", gx.total, gx.n5);
        if !gx.since.is_empty() {
            s.push_str(" · ");
            s.push_str(&gx.since);
        }
        (s, "centro = primeiro tiro · borda = mais recente · ouro 5★ · violeta 4★ · binária = 50/50 perdido")
    } else {
        ("Galáxia dos lançamentos: um braço por elemento".to_owned(), "centro = primeiro a sair · borda = mais recente · importe o histórico em Convocações para ver a sua")
    };
    p.text(base, Align2::CENTER_CENTER, line, FontId::proportional(FS_LABEL), with_alpha(MUTED, w));
    p.text(base + vec2(0.0, 16.0), Align2::CENTER_CENTER, key, FontId::proportional(FS_LABEL - 2.0), with_alpha(FAINT, 0.85 * w));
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
