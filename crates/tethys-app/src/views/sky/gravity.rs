//! A gravidade das constelações: cada conjunto se move como um corpo só.
//!
//! Pegar uma estrela é pegar a constelação dela. A que está na mão vai na frente e o puxão corre
//! pelas linhas, de vizinha em vizinha; a figura inteira vem atrás e nunca se deforma mais que
//! [`STRAIN`]. O tamanho é o peso: Huanglong cede pouco, uma dupla vem fácil. As vizinhas abrem
//! caminho inteiras, e quem joga junto nos guias se inclina na direção de quem você arrasta.
//! O buraco negro também engole e devolve o conjunto inteiro, em fila, na ordem das linhas.
//!
//! Só guarda o desvio em volta do lugar de cada conjunto, em pontos do céu (tela ÷ zoom). Parado,
//! nada fica guardado e nenhum quadro é pedido.

use egui::{vec2, Vec2};
use std::collections::{HashMap, VecDeque};

/// Quanto a distância entre duas estrelas da mesma figura pode mudar.
pub(super) const STRAIN: f32 = 0.08;
/// Atraso do puxão por linha percorrida, e o máximo (s).
const HOP: f32 = 0.035;
const LAG_MAX: f32 = 0.4;
/// Passo máximo da integração (s).
const H: f32 = 1.0 / 120.0;
/// Entrar no buraco negro e sair dele (s), sem contar a fila.
const SWALLOW: f32 = 0.75;
const RESCUE: f32 = 0.9;

/// Um conjunto neste quadro: quem são, onde ficam em repouso (pontos do céu) e as linhas entre
/// eles (índices em `ids`). Estrela sem constelação é um conjunto de uma.
pub(super) struct Set {
    pub ids: Vec<u32>,
    pub rest: Vec<Vec2>,
    pub lines: Vec<(usize, usize)>,
}

impl Set {
    fn center(&self) -> Vec2 {
        self.rest.iter().fold(Vec2::ZERO, |a, q| a + *q) / self.rest.len().max(1) as f32
    }

    fn radius(&self) -> f32 {
        let c = self.center();
        self.rest.iter().map(|q| (*q - c).length()).fold(0.0, f32::max) + 16.0
    }

    /// Quantas linhas separam cada estrela da que está na posição `from`.
    fn hops(&self, from: usize) -> Vec<u16> {
        let mut d = vec![u16::MAX; self.ids.len()];
        if from >= d.len() {
            return vec![0; d.len()];
        }
        d[from] = 0;
        let mut queue = VecDeque::from([from]);
        while let Some(i) = queue.pop_front() {
            for &(a, b) in &self.lines {
                let o = if a == i { b } else if b == i { a } else { continue };
                if o < d.len() && d[o] == u16::MAX {
                    d[o] = d[i] + 1;
                    queue.push_back(o);
                }
            }
        }
        // Sem linha até ela (não acontece com a árvore do grafo): anda junto com a mais distante.
        let far = d.iter().filter(|x| **x != u16::MAX).max().copied().unwrap_or(0);
        d.iter().map(|x| if *x == u16::MAX { far } else { *x }).collect()
    }
}

/// O desvio de um conjunto: deslocamento, inclinação e o caminho recente (o atraso das linhas).
#[derive(Clone, Default)]
struct Body {
    off: Vec2,
    vel: Vec2,
    ang: f32,
    spin: f32,
    trail: VecDeque<(f32, Vec2, f32)>,
}

impl Body {
    /// Onde o corpo estava em `t` (interpolado no caminho recente).
    fn at(&self, t: f32) -> (Vec2, f32) {
        let mut newer = match self.trail.front() {
            Some(x) => *x,
            None => return (self.off, self.ang),
        };
        for x in &self.trail {
            if x.0 <= t {
                let k = if newer.0 - x.0 > 1e-6 { (t - x.0) / (newer.0 - x.0) } else { 0.0 }.clamp(0.0, 1.0);
                return (x.1 + (newer.1 - x.1) * k, x.2 + (newer.2 - x.2) * k);
            }
            newer = *x;
        }
        (newer.1, newer.2)
    }
}

/// Estrela na mão: o conjunto dela, quem é, e a distância entre o mouse e ela ao pegar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hold {
    pub set: usize,
    pub star: u32,
    pub grip: Vec2,
}

/// Travessia do buraco negro: início, se está entrando e a espera de cada estrela na fila.
#[derive(Clone)]
struct Pass {
    t0: f64,
    entering: bool,
    /// É o buraco negro da camada (`false` = o do centro).
    layer: bool,
    wait: Vec<f32>,
}

#[derive(Clone, Default)]
pub(super) struct Gravity {
    bodies: Vec<Body>,
    clock: f32,
    pub hold: Option<Hold>,
    /// Distância em linhas até a estrela na mão, por conjunto (a última pega vale até assentar).
    hops: HashMap<usize, Vec<u16>>,
    /// Quem está caindo no seu lugar da figura: desvio, velocidade e se já balançou o conjunto.
    falls: HashMap<u32, (Vec2, f32, bool)>,
    passes: HashMap<usize, Pass>,
    /// Quem chegou desde a última visita já caiu (uma vez por sessão).
    pub seeded: bool,
}

fn rot(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Gravity {
    /// Algo fora do lugar, na mão, caindo ou atravessando o buraco negro.
    pub fn busy(&self) -> bool {
        self.hold.is_some() || !self.bodies.is_empty() || !self.falls.is_empty() || !self.passes.is_empty()
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.hops.clear();
        self.falls.clear();
        self.passes.clear();
        self.hold = None;
    }

    /// Pega a estrela `star` do conjunto `set`.
    pub fn grab(&mut self, set: usize, s: &Set, star: u32, grip: Vec2) {
        let from = s.ids.iter().position(|x| *x == star).unwrap_or(0);
        self.hops.insert(set, s.hops(from));
        self.hold = Some(Hold { set, star, grip });
    }

    /// Estrela nova: cai do alto até o lugar dela na figura.
    pub fn drop_in(&mut self, id: u32, from: Vec2) {
        self.falls.insert(id, (from, 0.0, false));
    }

    /// O conjunto entra no buraco negro (ou sai), em fila, na ordem das linhas a partir de `first`.
    /// `layer` diz qual buraco negro: o da camada ou o do centro.
    pub fn pass(&mut self, set: usize, s: &Set, first: Option<u32>, entering: bool, layer: bool, now: f64) {
        let from = first.and_then(|f| s.ids.iter().position(|x| *x == f)).unwrap_or(0);
        let hops = s.hops(from);
        let far = hops.iter().max().copied().unwrap_or(0).max(1) as f32;
        let queue = (s.ids.len() as f32 * 0.05).min(0.6);
        let wait = hops.iter().map(|h| *h as f32 / far * queue).map(|w| if entering { w } else { queue - w }).collect();
        self.passes.insert(set, Pass { t0: now, entering, layer, wait });
        if self.hold.is_some_and(|h| h.set == set) {
            self.hold = None;
        }
    }

    /// O conjunto está atravessando o buraco negro da camada (e não o do centro)?
    pub fn at_layer(&self, set: usize) -> bool {
        self.passes.get(&set).is_some_and(|p| p.layer)
    }

    /// Quanto a estrela `i` do conjunto está no céu: 1 no lugar dela, 0 dentro do buraco negro.
    pub fn presence(&self, set: usize, i: usize, eaten: bool, now: f64) -> f32 {
        match self.passes.get(&set) {
            Some(p) => {
                let u = (now - p.t0) as f32 - p.wait.get(i).copied().unwrap_or(0.0);
                if p.entering { 1.0 - ease(u / SWALLOW) } else { ease(u / RESCUE) }
            }
            None => f32::from(!eaten),
        }
    }

    /// Avança `dt` segundos. `links` = conjuntos que jogam juntos (força 0–1); `hand` = onde o
    /// mouse está (pontos do céu); `gone` = conjuntos dentro do buraco negro.
    pub fn step(&mut self, sets: &[Set], links: &[(usize, usize, f32)], hand: Option<Vec2>, gone: &[usize], dt: f32, now: f64) {
        self.passes.retain(|_, p| (now - p.t0) as f32 <= if p.entering { SWALLOW } else { RESCUE } + 0.62);
        let dt = dt.min(0.1);
        // Quedas: mola crítica até o lugar; ao chegar, a figura (e só ela) sente o baque.
        let mut kicks: Vec<(usize, f32)> = vec![];
        for (id, (o, v, hit)) in self.falls.iter_mut() {
            let w = 3.4;
            let d = o.length();
            let dir = if d > 1e-3 { *o / d } else { vec2(0.0, -1.0) };
            *v += (-w * w * d - 2.0 * w * *v) * dt;
            *o = dir * (d + *v * dt).max(0.0);
            if !*hit && o.length() < 14.0 {
                *hit = true;
                if let Some(g) = sets.iter().position(|s| s.ids.contains(id)) {
                    kicks.push((g, 210.0 / (1.0 + sets[g].ids.len() as f32 / 5.0)));
                }
            }
        }
        self.falls.retain(|_, (o, ..)| o.length() > 0.3);
        let held = self.hold.filter(|h| h.set < sets.len());
        if self.bodies.is_empty() && held.is_none() && kicks.is_empty() {
            return;
        }
        if self.bodies.len() != sets.len() {
            self.bodies = vec![Body::default(); sets.len()];
        }
        for (g, v) in kicks {
            self.bodies[g].vel.y += v;
        }
        let home: Vec<Vec2> = sets.iter().map(Set::center).collect();
        let radius: Vec<f32> = sets.iter().map(Set::radius).collect();
        let count: Vec<f32> = sets.iter().map(|s| s.ids.len() as f32).collect();
        let link = |a: usize, b: usize| links.iter().find(|l| (l.0, l.1) == (a, b) || (l.0, l.1) == (b, a)).map_or(0.0, |l| l.2);
        // A estrela na mão, em relação ao centro do conjunto dela.
        let arm = held.map(|h| {
            let s = &sets[h.set];
            s.ids.iter().position(|x| *x == h.star).map_or(Vec2::ZERO, |i| s.rest[i] - home[h.set])
        });
        let n = ((dt / H).ceil() as usize).max(1);
        let h = dt / n as f32;
        for _ in 0..n {
            self.clock += h;
            let at: Vec<Vec2> = home.iter().zip(&self.bodies).map(|(c, b)| *c + b.off).collect();
            let lead = held.map(|h| self.bodies[h.set].off);
            for g in 0..sets.len() {
                let mine = held.is_some_and(|h| h.set == g);
                let (mut to, mut w, mut z, mut lean) = (Vec2::ZERO, 4.4, 0.74, 0.0);
                if let (true, Some(hold), Some(arm), Some(hand)) = (mine, held, arm, hand) {
                    // Elástico: quanto maior o conjunto, menos ele cede.
                    let d = hand - hold.grip - (home[g] + arm);
                    let give = 620.0 / (1.0 + count[g] / 5.0);
                    to = d * (give / (give + d.length()));
                    w = 12.0 / (1.0 + count[g] / 14.0);
                    z = 0.95;
                    lean = 0.24 * ((arm.x * to.y - arm.y * to.x) / (radius[g] * 90.0)).tanh();
                } else if let (Some(hold), Some(lead)) = (held, lead) {
                    // Quem joga junto pende na direção de quem está sendo arrastado.
                    let q = at[hold.set] - at[g];
                    let pull = link(hold.set, g) * 30.0 * (lead.length() / 110.0).min(1.0);
                    to = q / q.length().max(1.0) * pull;
                }
                let b = &self.bodies[g];
                let mut f = (to - b.off) * (w * w) - b.vel * (2.0 * z * w);
                // As vizinhas abrem caminho inteiras. Quem já se tocava em repouso não se empurra.
                if !mine && !gone.contains(&g) {
                    for o in 0..sets.len() {
                        if o == g || gone.contains(&o) {
                            continue;
                        }
                        let q = at[g] - at[o];
                        let m = q.length().max(1.0);
                        let need = (radius[g] + radius[o] + 8.0).min((home[g] - home[o]).length());
                        if m < need {
                            f += q / m * ((need - m) * 70.0 * (count[o] / count[g]).sqrt().min(2.0));
                        }
                    }
                }
                let b = &mut self.bodies[g];
                b.vel += f * h;
                b.off += b.vel * h;
                b.spin += (26.0 * (lean - b.ang) - 7.14 * b.spin) * h;
                b.ang += b.spin * h;
                b.trail.push_front((self.clock, b.off, b.ang));
                while b.trail.back().is_some_and(|x| self.clock - x.0 > LAG_MAX + 0.1) {
                    b.trail.pop_back();
                }
            }
        }
        let still = |b: &Body| b.off.length() < 0.25 && b.vel.length() < 1.5 && b.ang.abs() < 0.002 && b.spin.abs() < 0.01;
        if held.is_none() && self.bodies.iter().all(still) {
            self.bodies.clear();
            self.hops.clear();
        }
    }

    /// Desvio de cada estrela do conjunto em relação ao lugar de repouso (pontos do céu). O atraso
    /// das linhas é reduzido até nenhuma distância dentro da figura mudar mais que [`STRAIN`].
    pub fn offsets(&self, set: usize, s: &Set) -> Vec<Vec2> {
        let fall = |i: usize| self.falls.get(&s.ids[i]).map_or(Vec2::ZERO, |f| f.0);
        let Some(b) = self.bodies.get(set) else { return (0..s.ids.len()).map(fall).collect() };
        let c = s.center();
        let hops = self.hops.get(&set).filter(|h| h.len() == s.ids.len());
        let l: Vec<Vec2> = s.rest.iter().map(|q| *q - c).collect();
        let rigid: Vec<Vec2> = l.iter().map(|q| b.off + rot(*q, b.ang)).collect();
        let late: Vec<Vec2> = l
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let lag = hops.map_or(0.0, |h| h[i] as f32 * HOP).min(LAG_MAX);
                let (off, ang) = b.at(self.clock - lag);
                off + rot(*q, ang) - rigid[i]
            })
            .collect();
        let worst = |k: f32| {
            let mut m = 0.0f32;
            for i in 0..l.len() {
                for j in 0..i {
                    let d0 = (l[i] - l[j]).length().max(1.0);
                    let d1 = (rigid[i] + late[i] * k - rigid[j] - late[j] * k).length().max(1.0);
                    m = m.max((d1 / d0 - 1.0).abs());
                }
            }
            m
        };
        let mut k = 1.0;
        for _ in 0..6 {
            let m = worst(k);
            if m <= STRAIN {
                break;
            }
            k *= STRAIN / m * 0.995;
        }
        if worst(k) > STRAIN {
            k = 0.0;
        }
        (0..l.len()).map(|i| rigid[i] + late[i] * k - l[i] + fall(i)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` estrelas em espiral em volta de `c`, ligadas em árvore (cada uma à mais perto antes dela).
    fn set(first: u32, n: usize, c: Vec2) -> Set {
        let rest: Vec<Vec2> = (0..n).map(|i| c + Vec2::angled(i as f32 * 2.4) * (18.0 * (i as f32 + 0.5).sqrt())).collect();
        let lines = (1..n).map(|i| ((0..i).min_by(|a, b| (rest[*a] - rest[i]).length().total_cmp(&(rest[*b] - rest[i]).length())).unwrap(), i)).collect();
        Set { ids: (0..n as u32).map(|i| first + i).collect(), rest, lines }
    }

    fn sky() -> Vec<Set> {
        vec![set(0, 21, vec2(0.0, 0.0)), set(100, 12, vec2(260.0, 0.0)), set(200, 2, vec2(0.0, 220.0)), set(300, 1, vec2(-240.0, 0.0))]
    }

    /// Maior mudança de distância entre duas estrelas do mesmo conjunto.
    fn strain(s: &Set, off: &[Vec2]) -> f32 {
        let mut m = 0.0f32;
        for i in 0..off.len() {
            for j in 0..i {
                let d0 = (s.rest[i] - s.rest[j]).length();
                m = m.max(((s.rest[i] + off[i] - s.rest[j] - off[j]).length() / d0 - 1.0).abs());
            }
        }
        m
    }

    fn mean(off: &[Vec2]) -> Vec2 {
        off.iter().fold(Vec2::ZERO, |a, q| a + *q) / off.len() as f32
    }

    #[test]
    fn a_figura_nunca_se_deforma_e_ninguem_anda_sozinho() {
        let sets = sky();
        let mut g = Gravity::default();
        // Puxões bruscos, trocando de direção, em cada conjunto e por cada ponta dele.
        for (k, s) in sets.iter().enumerate() {
            for star in [0, s.ids.len() - 1] {
                g.grab(k, s, s.ids[star], Vec2::ZERO);
                for f in 0..150 {
                    let hand = s.rest[star] + Vec2::angled((f / 25) as f32 * 2.1) * 420.0;
                    g.step(&sets, &[(0, 1, 1.0)], Some(hand), &[], 1.0 / 60.0, 0.0);
                    for (j, o) in sets.iter().enumerate() {
                        let off = g.offsets(j, o);
                        assert!(strain(o, &off) <= STRAIN + 1e-3, "conjunto {j} deformou {}", strain(o, &off));
                        // Todos do conjunto vão para o mesmo lado: nenhum fica para trás.
                        let m = mean(&off);
                        assert!(off.iter().all(|q| (*q - m).length() <= m.length() * 0.6 + 60.0));
                    }
                }
                g.hold = None;
                for _ in 0..400 {
                    g.step(&sets, &[], None, &[], 1.0 / 60.0, 0.0);
                }
                assert!(!g.busy(), "assentou");
            }
        }
    }

    #[test]
    fn o_tamanho_e_o_peso() {
        let sets = sky();
        let pull = |k: usize| {
            let mut g = Gravity::default();
            g.grab(k, &sets[k], sets[k].ids[0], Vec2::ZERO);
            for _ in 0..90 {
                g.step(&sets, &[], Some(sets[k].rest[0] + vec2(-300.0, 0.0)), &[], 1.0 / 60.0, 0.0);
            }
            mean(&g.offsets(k, &sets[k])).length()
        };
        let (big, small) = (pull(0), pull(2));
        assert!(small > big * 1.6 && big > 40.0, "a dupla vem fácil, Huanglong resiste: {small} × {big}");
    }

    #[test]
    fn solta_volta_com_um_balanco_so() {
        let sets = sky();
        let mut g = Gravity::default();
        g.grab(1, &sets[1], 100, Vec2::ZERO);
        for _ in 0..60 {
            g.step(&sets, &[], Some(sets[1].rest[0] + vec2(260.0, 60.0)), &[], 1.0 / 60.0, 0.0);
        }
        let start = mean(&g.offsets(1, &sets[1]));
        g.hold = None;
        let (mut back, mut over, mut prev) = (0.0, 0.0f32, start.length());
        for f in 0..300 {
            g.step(&sets, &[], None, &[], 1.0 / 60.0, 0.0);
            let o = mean(&g.offsets(1, &sets[1]));
            over = over.min(o.dot(start.normalized()));
            if o.length() > 3.0 {
                back = f as f32 / 60.0;
            }
            assert!(o.length() <= prev.max(start.length()) * 1.35, "o movimento não cresce sozinho");
            prev = o.length();
        }
        assert!(back < 2.0, "voltou em {back} s");
        assert!(over > -0.15 * start.length(), "passou só um pouco do ponto: {over}");
        assert!(!g.busy());
    }

    #[test]
    fn quem_joga_junto_se_inclina_e_quem_nao_joga_fica() {
        // Longe o bastante para ninguém encostar em ninguém.
        let sets = vec![set(0, 21, vec2(0.0, 0.0)), set(100, 12, vec2(900.0, 0.0)), set(200, 12, vec2(-900.0, 0.0))];
        let mut g = Gravity::default();
        g.grab(0, &sets[0], 0, Vec2::ZERO);
        for _ in 0..150 {
            g.step(&sets, &[(0, 1, 1.0)], Some(sets[0].rest[0] + vec2(0.0, 500.0)), &[], 1.0 / 60.0, 0.0);
        }
        let ally = mean(&g.offsets(1, &sets[1]));
        assert!(ally.x < -12.0 && ally.length() < 40.0, "a aliada pende na direção dela: {ally:?}");
        assert!(mean(&g.offsets(2, &sets[2])).length() < 0.5, "quem não joga junto nem sente");
    }

    #[test]
    fn o_buraco_negro_engole_e_devolve_o_conjunto_inteiro_em_fila() {
        let sets = sky();
        let mut g = Gravity::default();
        g.pass(1, &sets[1], Some(100), true, false, 10.0);
        let pres = |g: &Gravity, eaten: bool, t: f64| (0..12).map(|i| g.presence(1, i, eaten, t)).collect::<Vec<_>>();
        let mid = pres(&g, true, 10.5);
        assert!(mid[0] < mid[11], "a da mão entra primeiro");
        g.step(&sets, &[], None, &[1], 1.0 / 60.0, 12.0);
        assert!(!g.busy(), "a travessia acaba");
        assert!(pres(&g, true, 12.0).iter().all(|k| *k == 0.0), "ninguém fica de fora");
        g.pass(1, &sets[1], None, false, true, 20.0);
        assert!(g.at_layer(1) && !g.at_layer(0));
        g.step(&sets, &[], None, &[], 1.0 / 60.0, 22.0);
        assert!(pres(&g, false, 22.0).iter().all(|k| *k == 1.0), "volta inteira");
        assert_eq!(g.presence(0, 3, false, 20.4), 1.0, "e só ela se mexe");
    }

    #[test]
    fn quem_chega_cai_no_lugar_e_so_a_constelacao_dela_balanca() {
        let sets = sky();
        let mut g = Gravity::default();
        g.drop_in(105, vec2(0.0, -500.0));
        let (mut swing, mut others) = (0.0f32, 0.0f32);
        for _ in 0..600 {
            g.step(&sets, &[(0, 1, 1.0)], None, &[], 1.0 / 60.0, 0.0);
            swing = swing.max(g.offsets(1, &sets[1])[0].length());
            others = others.max(g.offsets(2, &sets[2])[0].length()).max(g.offsets(3, &sets[3])[0].length());
        }
        assert!(swing > 2.0, "a figura sente o baque: {swing}");
        assert!(others < 0.5, "as outras não: {others}");
        assert!(!g.busy(), "assentou");
    }
}
