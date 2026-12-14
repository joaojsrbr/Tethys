//! História do meta: um retrato por sync (quantos guias com time cada Resonator tem e quantas
//! vezes cada par aparece junto). É uma das fontes da máquina do tempo (`chrono.rs`, a única
//! régua): na data escolhida, o tamanho de cada estrela segue os guias do retrato mais próximo
//! antes dela, a teia é a daquele retrato, e anéis marcam quem ganhou ou perdeu até hoje.
//!
//! Nada é inventado: a história começa no primeiro sync guardado (os dois retratos do "Em alta"
//! entram como os primeiros, só com os guias — eles não tinham os pares).

use super::*;
use std::collections::BTreeMap;

const KEY_META: &str = "sky_meta_hist";
/// O mesmo formato que o "Em alta" guarda (para aproveitar os retratos dele).
const KEY_TREND: &str = "sky_trend";
/// Retratos guardados no máximo (os mais antigos saem).
const MAX_SHOTS: usize = 48;
/// Pares guardados por retrato (os mais fortes).
const MAX_PAIRS: usize = 240;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Shot {
    /// Quando o sync terminou (unix).
    pub at: u64,
    pub guides: BTreeMap<u32, u32>,
    /// (a, b, vezes juntos), a < b.
    pub pairs: Vec<(u32, u32, u32)>,
}

#[derive(Default, serde::Deserialize)]
struct TrendCompat {
    last: (u64, BTreeMap<u32, u32>),
    prev: Option<(u64, BTreeMap<u32, u32>)>,
}

#[derive(Clone)]
struct Cached {
    stamp: (u64, f64),
    hist: Arc<Vec<Shot>>,
}

/// Posição na história (índice do retrato, com fração), vinda da data da máquina do tempo.
#[derive(Clone, Copy)]
pub(super) struct MetaView {
    pub pos: f32,
}

/// Lê (e, num sync novo, grava) a história.
pub(super) fn history(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> Arc<Vec<Shot>> {
    let sync = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()).map_or(0, |s| s.synced_at_unix);
    let id = egui::Id::unique("sky_meta_cache");
    let stamp = (sync, cx.entered);
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id)).filter(|c| c.stamp == stamp) {
        return c.hist;
    }
    crate::user::init(ctx, &cx.store.data_dir);
    let mut hist: Vec<Shot> = crate::user::get(ctx, KEY_META).unwrap_or_default();
    if hist.is_empty() {
        // Começo: os retratos que o "Em alta" já tinha (só guias).
        if let Some(t) = crate::user::get::<TrendCompat>(ctx, KEY_TREND) {
            if let Some((at, g)) = t.prev {
                hist.push(Shot { at, guides: g, pairs: vec![] });
            }
            if t.last.0 != 0 {
                hist.push(Shot { at: t.last.0, guides: t.last.1, pairs: vec![] });
            }
        }
    }
    if sync != 0 && hist.last().is_none_or(|s| s.at != sync) {
        let mut guides = BTreeMap::new();
        let mut w: HashMap<(u32, u32), u32> = HashMap::new();
        for r in &lib.resonators {
            let Some(d) = cx.store.detail(r.id) else { continue };
            let Some(t) = d.team.as_ref() else { continue };
            guides.insert(r.id, t.guides);
            for (o, n) in &t.presence {
                if *o != r.id && lib.resonator(*o).is_some() {
                    *w.entry((r.id.min(*o), r.id.max(*o))).or_default() += n;
                }
            }
        }
        if !guides.is_empty() {
            let mut pairs: Vec<(u32, u32, u32)> = w.into_iter().map(|((a, b), n)| (a, b, n)).collect();
            pairs.sort_by(|x, y| y.2.cmp(&x.2).then(x.0.cmp(&y.0)).then(x.1.cmp(&y.1)));
            pairs.truncate(MAX_PAIRS);
            hist.push(Shot { at: sync, guides, pairs });
            if hist.len() > MAX_SHOTS {
                hist.drain(..hist.len() - MAX_SHOTS);
            }
            crate::user::set(ctx, KEY_META, &hist);
        }
    }
    let hist = Arc::new(hist);
    ctx.data_mut(|d| d.insert_temp(id, Cached { stamp, hist: hist.clone() }));
    hist
}

/// Guias de `id` na posição `pos` da régua (interpolado entre dois retratos).
fn guides_at(h: &[Shot], pos: f32, id: u32) -> f32 {
    if h.is_empty() {
        return 0.0;
    }
    let pos = pos.clamp(0.0, (h.len() - 1) as f32);
    let (i0, f) = (pos.floor() as usize, pos.fract());
    let i1 = (i0 + 1).min(h.len() - 1);
    let g = |i: usize| h[i].guides.get(&id).copied().unwrap_or(0) as f32;
    g(i0) + (g(i1) - g(i0)) * f
}

/// Multiplicador do tamanho da estrela naquele momento, contra hoje (último retrato).
pub(super) fn star_scale(v: Option<&MetaView>, h: &[Shot], id: u32) -> f32 {
    let Some(v) = v else { return 1.0 };
    if h.len() < 2 {
        return 1.0;
    }
    let then = guides_at(h, v.pos, id);
    let now = guides_at(h, (h.len() - 1) as f32, id);
    ((then + 1.0) / (now + 1.0)).sqrt().clamp(0.45, 1.9)
}

/// Teia do retrato e anéis de ganho/perda até hoje.
pub(super) fn draw(p: &egui::Painter, v: Option<&MetaView>, h: &[Shot], sc: &feats::Scene) {
    let Some(v) = v else { return };
    if h.len() < 2 {
        return;
    }
    let at = |id: u32| sc.ids.iter().position(|x| *x == id);
    let pos = v.pos.clamp(0.0, (h.len() - 1) as f32);
    let (i0, f) = (pos.floor() as usize, pos.fract());
    let i1 = (i0 + 1).min(h.len() - 1);
    // Teia: os pares dos dois retratos vizinhos, cada um com o peso da mistura.
    for (shot, wk) in [(&h[i0], 1.0 - f), (&h[i1], f)] {
        let max = shot.pairs.iter().map(|x| x.2).max().unwrap_or(1).max(1) as f32;
        for (a, b, n) in shot.pairs.iter().take(140) {
            let (Some(ia), Some(ib)) = (at(*a), at(*b)) else { continue };
            let s = *n as f32 / max;
            p.line_segment([sc.pos[ia], sc.pos[ib]], Stroke::new(0.6 + 1.6 * s, with_alpha(mix(SYN, STAR, 0.3), (0.05 + 0.3 * s) * wk)));
        }
    }
    // Anéis: verde quem ganhou guias daquele momento até hoje; vermelho quem perdeu.
    let last = (h.len() - 1) as f32;
    for (i, id) in sc.ids.iter().enumerate() {
        let d = guides_at(h, last, *id) - guides_at(h, pos, *id);
        if d.abs() < 0.5 {
            continue;
        }
        let col = if d > 0.0 { CALM } else { theme::LAMENT };
        let k = (d.abs() / 6.0).min(1.0);
        p.circle_stroke(sc.pos[i], sc.radius[i] + 6.0 + 4.0 * k, Stroke::new(1.0 + k, with_alpha(col, 0.35 + 0.45 * k)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(at: u64, g: &[(u32, u32)]) -> Shot {
        Shot { at, guides: g.iter().copied().collect(), pairs: vec![] }
    }

    #[test]
    fn interpola_e_compara_com_hoje() {
        let h = vec![shot(1, &[(7, 0)]), shot(2, &[(7, 8)])];
        assert_eq!(guides_at(&h, 0.5, 7), 4.0);
        let v = MetaView { pos: 0.0 };
        // Antes tinha 0 guias, hoje 8: a estrela aparece menor (√(1/9) → limitado a 0,45).
        assert_eq!(star_scale(Some(&v), &h, 7), 0.45);
        assert_eq!(star_scale(None, &h, 7), 1.0);
    }
}
