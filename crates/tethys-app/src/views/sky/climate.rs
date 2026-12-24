//! Arranjo Elementos: seis climas em volta do centro, cada um com o tempo que faz nele (a poeira se
//! move como o elemento: cristais caindo, brasas subindo, arcos, redemoinho, raios, puxão).
//!
//! No meio de cada clima fica quem aparece em mais guias; os outros vão para fora, nessa ordem. O
//! clima é um corpo só: arrastar alguém leva todos, e os outros climas dão passagem. O nome fica
//! embaixo do grupo e leva a câmera até ele.

use super::*;
use crate::gpu::dust;

/// Espaço para o nome embaixo de cada clima.
const NAME: f32 = 30.0;

/// Um clima: o elemento, quem é dele (do centro para fora) e o centro no quadro (0–1).
pub(super) struct Climate {
    pub element: u32,
    pub ids: Vec<u32>,
    pub center: Pos2,
}

pub(super) struct Map {
    pub all: Vec<Climate>,
    /// Distância entre vizinhos e raio de um clima cheio (pontos, câmera em 100%).
    gap: f32,
    pub reach: f32,
}

/// Onde os climas ficam num quadro de `size`: em volta do centro, do maior tamanho em que nenhum
/// encosta no outro, no buraco negro nem na borda.
fn ring(n: usize, size: Vec2) -> (f32, Vec<Vec2>) {
    let at = |turn: f32, r: f32| -> Vec<Vec2> {
        let (rx, ry) = ((size.x / 2.0 - r - 4.0).max(1.0), ((size.y - NAME) / 2.0 - r - 4.0).max(1.0));
        (0..n).map(|k| Vec2::angled(-FRAC_PI_2 + (k as f32 + turn) / n.max(1) as f32 * TAU) * vec2(rx, ry) - vec2(0.0, NAME / 2.0)).collect()
    };
    let fits = |v: &[Vec2], r: f32| {
        let apart = (0..v.len()).all(|a| (0..a).all(|b| {
            let d = v[a] - v[b];
            // Um em cima do outro: o nome do de cima também precisa de lugar.
            d.length() >= 2.0 * r + 10.0 + NAME * (d.y / d.length().max(1.0)).abs()
        }));
        apart && v.iter().all(|c| c.length() >= r + 34.0)
    };
    let mut r = size.min_elem() * 0.5;
    while r > 24.0 {
        for turn in [0.5, 0.0] {
            let v = at(turn, r);
            if fits(&v, r) {
                return (r, v);
            }
        }
        r -= 3.0;
    }
    (24.0, at(0.5, 24.0))
}

/// Monta os climas. `who` = (id, elemento, peso nos guias, ordem na fonte), `els` = os elementos na
/// ordem do jogo.
pub(super) fn map(els: &[u32], who: &[(u32, u32, f32, u32)], plot: Rect) -> Map {
    let (r, at) = ring(els.len(), plot.size());
    let all: Vec<Climate> = els
        .iter()
        .zip(at)
        .map(|(e, c)| {
            let mut v: Vec<&(u32, u32, f32, u32)> = who.iter().filter(|x| x.1 == *e).collect();
            v.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.3.cmp(&b.3)));
            Climate { element: *e, ids: v.into_iter().map(|x| x.0).collect(), center: (vec2(0.5, 0.5) + c / plot.size()).to_pos2() }
        })
        .collect();
    let most = all.iter().map(|c| c.ids.len()).max().unwrap_or(1).max(1) as f32;
    Map { gap: (r / (most.sqrt() + 0.75)).min(46.0), reach: r, all }
}

impl Map {
    /// O lugar de cada estrela. `turn` = quanto cada clima já girou (rad).
    pub fn spots(&self, plot: Rect, turn: f32, zoom: f32, five: &dyn Fn(u32) -> bool) -> HashMap<u32, stage::Spot> {
        let mut out = HashMap::new();
        for (k, c) in self.all.iter().enumerate() {
            let spin = turn * if k % 2 == 0 { 1.0 } else { -1.0 };
            for (j, id) in c.ids.iter().enumerate() {
                // Girassol: a distância entre vizinhos é a mesma do centro à borda.
                let q = Vec2::angled(j as f32 * 2.399_963 + spin) * (self.gap * (j as f32 + 0.35).sqrt());
                let r = (self.gap * 0.76).clamp(8.0, 30.0) * if five(*id) { 1.0 } else { 0.84 };
                out.insert(*id, stage::Spot { u: c.center + q / plot.size(), r, face: 1.0, a: 1.0, name: smooth((zoom - 1.6) / 0.5) });
            }
        }
        out
    }

    /// A câmera que enquadra o clima `k`: zoom e deslocamento.
    pub fn frame(&self, k: usize, plot: Rect) -> (f32, Vec2) {
        let z = (plot.size().min_elem() * 0.42 / self.reach).clamp(1.7, 4.0);
        (z, -((self.all[k].center - pos2(0.5, 0.5)) * plot.size()) * z)
    }
}

/// Um clima neste quadro: onde está de fato (a mão pode tê-lo levado) e o que se escreve dele.
pub(super) struct Now<'a> {
    pub at: Pos2,
    pub r: f32,
    pub color: Color32,
    pub key: &'a str,
    pub icon: Option<String>,
    pub name: &'a str,
    pub count: usize,
    /// Quanto dele está no céu (0 = dentro do buraco negro).
    pub here: f32,
    /// 0–1: quanto o mouse o acende, e quanto os outros o apagam.
    pub lit: f32,
    pub hush: f32,
}

/// O tempo de cada clima, atrás das estrelas.
pub(super) fn weather(p: &egui::Painter, rect: Rect, all: &[Now], k: f32, t: f32, reduced: bool) {
    let ink = |c: &Now| k * c.here * (1.0 - 0.6 * c.hush);
    if crate::gpu::ready() {
        let neb = all.iter().enumerate().map(|(i, c)| crate::gpu::Nebula { center: c.at, radius: c.r * 1.5 + 20.0, color: c.color, intensity: (0.26 + 0.16 * c.lit) * ink(c), seed: i as f32 * 1.37 + 0.5 }).collect::<Vec<_>>();
        p.add(crate::gpu::nebulae(rect, &neb, if reduced { 0.0 } else { t }, Vec2::ZERO));
    } else {
        for c in all {
            radial(p, c.at, Vec2::splat(c.r * 1.7), with_alpha(c.color, (0.09 + 0.05 * c.lit) * ink(c)));
        }
    }
    if dust::ready() && !reduced {
        let hosts = all.iter().map(|c| dust::Host { at: c.at, radius: c.r * 1.12 + 8.0, tail: Vec2::ZERO, color: with_alpha(mix(c.color, STAR, 0.12), (0.42 + 0.4 * c.lit) * ink(c)), kind: dust::Kind::of(c.key) }).collect();
        p.add(dust::swarm(rect, hosts, 620, t));
    }
}

/// O nome de cada clima, embaixo dele. Some enquanto um dos `discs` (o aro de quem está em cena e as
/// vizinhas que ele empurrou) passa por cima. Devolve o clicado e o espaço que os nomes tomam.
pub(super) fn names(ui: &egui::Ui, p: &egui::Painter, store: &Store, all: &[Now], discs: &[(Pos2, f32)], k: f32, live: bool) -> (Option<usize>, Vec<Rect>) {
    let (mut hit, mut taken) = (None, vec![]);
    if k <= 0.02 {
        return (hit, taken);
    }
    for (i, c) in all.iter().enumerate() {
        let a = k * c.here * (1.0 - 0.6 * c.hush);
        if a <= 0.02 {
            continue;
        }
        let name = p.layout_no_wrap(c.name.to_owned(), FontId::new(FS_BODY, theme::strong()), Color32::PLACEHOLDER);
        let count = p.layout_no_wrap(c.count.to_string(), FontId::proportional(FS_LABEL), Color32::PLACEHOLDER);
        let (nw, cw, iw) = (name.size().x, count.size().x, if c.icon.is_some() { 22.0 } else { 0.0 });
        let r = Rect::from_center_size(pos2(c.at.x, c.at.y + c.r + 6.0 + 12.0), vec2(iw + nw + 7.0 + cw, 24.0));
        let gap = discs.iter().map(|(at, disc)| r.distance_to_pos(*at) - disc).fold(f32::INFINITY, f32::min);
        let a = a * smooth((gap + 2.0) / 8.0);
        if a <= 0.02 || !p.clip_rect().intersects(r) {
            continue;
        }
        let (y, x) = (r.center().y, r.left());
        if let Some(icon) = &c.icon {
            super::paint_icon(ui, &store.asset_uri(icon), Rect::from_center_size(pos2(x + 8.0, y).round(), Vec2::splat(16.0)), with_alpha(Color32::WHITE, a));
        }
        let base = |g: &Arc<egui::Galley>| y - g.size().y / 2.0;
        p.galley(pos2(x + iw, base(&name)), name, with_alpha(mix(c.color, STAR, 0.35 + 0.5 * c.lit), a));
        p.galley(pos2(x + iw + nw + 7.0, base(&count) + 0.5), count, with_alpha(MUTED, a));
        taken.push(r);
        if live {
            let resp = ui.interact(r.expand(4.0), egui::Id::unique(("sky_climate", i)), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if super::action_tip(resp, "Ver este clima de perto", None).clicked() {
                hit = Some(i);
            }
        }
    }
    (hit, taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who() -> Vec<(u32, u32, f32, u32)> {
        // Contagens parecidas com as do jogo.
        let mut v = vec![];
        for (e, n) in [12u32, 13, 9, 10, 8, 11].into_iter().enumerate() {
            for k in 0..n {
                v.push((e as u32 * 100 + k, e as u32, (k * 7 % 5) as f32, k));
            }
        }
        v
    }

    #[test]
    fn nenhum_clima_encosta_no_outro_nem_sai_do_quadro() {
        for (w, h) in [(1328.0, 720.0), (1808.0, 900.0), (350.0, 560.0), (700.0, 330.0), (320.0, 420.0)] {
            let plot = Rect::from_min_size(pos2(50.0, 110.0), vec2(w, h));
            let m = map(&[0, 1, 2, 3, 4, 5], &who(), plot);
            let s = m.spots(plot, 0.7, 1.0, &|_| true);
            assert_eq!(s.len(), 63);
            let at = |id: u32| plot.min + s[&id].u.to_vec2() * plot.size();
            for (a, x) in &s {
                let q = at(*a);
                assert!(plot.expand(2.0).contains_rect(Rect::from_center_size(q, Vec2::splat(x.r * 2.0))), "{w}×{h}: {a} fora do quadro");
                for (b, y) in s.iter().filter(|(b, _)| *b > a) {
                    let gap = q.distance(at(*b)) - x.r - y.r;
                    assert!(gap > -0.5, "{w}×{h}: {a} e {b} se cobrem ({gap})");
                }
            }
            for c in &m.all {
                let q = plot.min + c.center.to_vec2() * plot.size();
                assert!(q.distance(plot.center()) > m.reach + 10.0, "{w}×{h}: o centro é do buraco negro");
            }
        }
    }

    #[test]
    fn quem_tem_mais_guias_fica_no_meio() {
        let plot = Rect::from_min_size(Pos2::ZERO, vec2(1300.0, 700.0));
        let m = map(&[0, 1], &[(1, 0, 0.2, 0), (2, 0, 0.9, 5), (3, 0, 0.2, 9), (4, 1, 0.1, 1)], plot);
        assert_eq!(m.all[0].ids, vec![2, 1, 3], "empate: quem chegou antes");
        assert_eq!(m.all[1].ids, vec![4]);
    }
}
