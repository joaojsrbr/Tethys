//! A Galáxia: uma espiral áurea, com um braço por elemento e o buraco negro no centro.
//!
//! Aqui fica só a conta (o lugar de cada um, a gravidade, as ondas e a câmera); o gás está em `gas`, o
//! desenho em `fib_paint` e os gestos em `fib_view`.
//!
//! - **Braços:** cada elemento tem o seu, e todos têm a mesma curva: a espiral áurea, que a cada volta
//!   cresce φ⁴ (φ a cada quarto de volta). É a proporção para onde vai a sequência de Fibonacci.
//! - **Distância:** quanto mais alguém pesa entre todos, mais perto do centro fica no braço, e maior.
//! - **O trilho manda:** cada estrela tem um lugar no braço e a gravidade só mexe no desvio em volta
//!   dele. Escolher alguém não tira ninguém do lugar: a galáxia é um mapa, e continua igual.
//! - **Giro:** a galáxia gira inteira, uma volta a cada [`TOUR`] segundos.
//! - **Unidades:** as distâncias são do plano da galáxia, com a ponta dos braços sempre a [`R1`]. O
//!   tamanho da tela só entra na projeção ([`View`]), então a física é a mesma em qualquer janela.
//!
//! Nada daqui toca nas constelações: a Galáxia tem os corpos dela.

use egui::{pos2, vec2, Pos2, Rect, Vec2};
use std::f32::consts::{PI, TAU};

/// Uma volta da galáxia (s).
const TOUR: f64 = 900.0;
/// Ângulo áureo (rad): os lugares no disco do buraco negro.
const GOLD: f32 = 2.399_963_2;
/// Quanto a espiral áurea cresce por radiano: 2·ln φ / π.
const GROW: f32 = 0.306_349;
/// Passo ao longo do braço para cada passo para fora (√(1 + 1/GROW²)).
const ALONG: f32 = 3.414;
/// Raio de quem fica na ponta dos braços, de quem fica mais perto e do horizonte; distância focal da
/// perspectiva.
pub(super) const R1: f32 = 646.0;
pub(super) const R0: f32 = 0.3 * R1;
pub(super) const HOLE_R: f32 = 0.055 * R1;
const FOCAL: f32 = 3.4 * R1;
/// Raio do retrato de quem mais pesa e de quem menos pesa.
const FACE: (f32, f32) = (32.0, 13.0);
/// Raio de quem é só luz, e o mínimo de quem joga com a pessoa em foco.
const LIGHT: f32 = 4.5;
const PARTNER: f32 = 17.0;
/// Espaço entre dois retratos vizinhos no braço: a câmera inclinada encolhe um terço dele.
const GAP: f32 = 24.0;
/// Celular: quantos têm rosto de longe, e o raio mínimo deles na tela.
const SMALL_FACES: usize = 14;
const SMALL_FACE: f32 = 9.0;
/// Inclinação de repouso e a máxima.
const REST: f32 = 52.0 * PI / 180.0;
const MAX_TILT: f32 = 76.0 * PI / 180.0;
/// Entrada: queda, silêncio e o quanto os braços levam para se desenrolar do centro até a ponta.
const FALL: f32 = 1.2;
const HUSH: f32 = 0.2;
const UNFURL: f32 = 1.9;
const BIRTH: f32 = 4.0;
/// Saída: a queda e o véu que abre para as constelações.
const OUT_FALL: f32 = 0.6;
const OUT: f32 = 1.0;
/// Quanto a entrada curta (a partir da segunda do dia) e a cortada correm mais rápido.
const BRISK: f32 = 3.3;
const CUT: f32 = 9.0;
/// Quanto tempo uma estrela arremessada fica solta (s) e a velocidade que já é um arremesso.
const FREE: f32 = 1.6;
const THROW: f32 = 300.0;
/// Troca para outro arranjo: a galáxia some no lugar, sem cair no centro (s).
const FADE: f32 = 0.3;
/// Zoom máximo da câmera com alguém em foco (até a ficha dela) e sem ninguém; e o de quem acaba de
/// entrar em foco.
const MAX_ZOOM: f32 = super::system::MAX_ZOOM;
const MAX_ZOOM_VOID: f32 = 4.0;
pub(super) const FOCUS_ZOOM: f32 = 1.3;
/// Onde a estrela em foco para, em volta do buraco negro (rad na tela; 90° = bem na frente).
const FRONT: f32 = PI * 0.62;
/// Passo máximo da integração (s).
const H: f32 = 1.0 / 120.0;

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn polar(a: f32, r: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(c * r, s * r)
}

fn rot(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// A curva do braço `arm` de `arms`: o ângulo dela a `r` do centro. A ponta fica para trás no giro.
pub(super) fn spine(arm: usize, arms: usize, r: f32) -> f32 {
    TAU * arm as f32 / arms.max(1) as f32 - (r / R0).ln() / GROW
}

/// O lugar de uma estrela no braço dela.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Seat {
    /// Qual braço (na ordem de `Fib::arms`).
    pub arm: usize,
    /// Posição por peso entre todos: 0 (quem mais pesa) a 1.
    pub u: f32,
    r: f32,
    /// Ângulo com a galáxia parada.
    a: f32,
}

/// Raio do retrato de quem está em `u`.
fn face_of(u: f32) -> f32 {
    egui::lerp(FACE.0..=FACE.1, u.clamp(0.0, 1.0).powf(0.55))
}

/// Afasta do centro quem encostaria no vizinho do braço, sem trocar a ordem de ninguém. `rs` vem de
/// dentro para fora; `sizes` são os raios dos retratos.
fn spread(rs: &mut [f32], sizes: &[f32]) {
    let gap = |j: usize| (sizes[j - 1] + sizes[j] + GAP) / ALONG;
    for j in 1..rs.len() {
        rs[j] = rs[j].max(rs[j - 1] + gap(j));
    }
    // Passou da ponta: aperta de fora para dentro.
    let mut top = R1;
    for j in (0..rs.len()).rev() {
        rs[j] = rs[j].min(top);
        if j > 0 {
            top = rs[j] - gap(j);
        }
    }
    // Um braço cheio demais divide o espaço por igual.
    if rs.first().is_some_and(|r| *r < R0) {
        let n = rs.len();
        for (j, r) in rs.iter_mut().enumerate() {
            *r = R0 + (R1 - R0) * j as f32 / (n - 1).max(1) as f32;
        }
    }
}

/// O que pesa em cada Resonator. Empate no peso: guias; depois, raridade; por fim, o mais recente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mass {
    pub id: u32,
    /// O peso pela lente de agora (ver `lens::weigh`); sem lente, os guias.
    pub w: u32,
    /// Guias oficiais com time.
    pub guides: u32,
    pub rarity: u8,
    /// Ordem na fonte (aproxima o lançamento).
    pub order: u32,
    /// O elemento (posição na biblioteca): é o braço dela.
    pub arm: usize,
}

/// Uma estrela da galáxia.
#[derive(Clone, Debug)]
pub(super) struct Orb {
    pub m: Mass,
    /// 0–1: quanto ela resiste a um puxão.
    heavy: f32,
    pub p: Vec2,
    pub v: Vec2,
    /// Lugar no braço; `None` dentro do buraco negro ou fora do filtro.
    pub seat: Option<Seat>,
    pub eaten: bool,
    /// Lugar no disco do buraco negro.
    disc: usize,
    /// Fora do filtro.
    pub off: bool,
    /// Tempo que ainda fica solta depois de um arremesso (s).
    free: f32,
    /// Esperando nascer (na entrada).
    wait: bool,
    home: Vec2,
    /// Raio mostrado (unidades do plano) e opacidade.
    pub size: f32,
    pub alpha: f32,
    /// Quanto está acesa (1) ou recuada para dar lugar a quem está em foco. Quem decide é a tela.
    pub lit: f32,
}

impl Orb {
    pub fn live(&self) -> bool {
        !self.eaten && !self.off
    }
}

/// Mola crítica: chega ao alvo sem passar dele.
#[derive(Clone, Copy, Default, Debug)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn to(&mut self, target: f32, w: f32, dt: f32) {
        self.v += (w * w * (target - self.x) - 2.0 * w * self.v) * dt;
        self.x += self.v * dt;
    }
    fn set(&mut self, x: f32) {
        *self = Spring { x, v: 0.0 };
    }
}

/// A câmera: inclinação, giro, zoom (em logaritmo, para o passo parecer igual em qualquer altura)
/// e o deslocamento do quadro. Uma mola só, com a mesma pressa para tudo.
#[derive(Clone, Default)]
struct Cam {
    tilt: Spring,
    az: Spring,
    zoom: Spring,
    /// Deslocamento do quadro, em pontos com zoom 1: em qualquer zoom, a mesma viagem na tela.
    x: Spring,
    y: Spring,
    /// De carona numa estrela, a câmera anda presa a ela (`base`) e as molas de cima só gastam o
    /// que falta: de perto, qualquer atraso tiraria a estrela da tela.
    /// (a estrela, e se ela está na mão: aí a câmera fica com o lugar dela no braço.)
    rider: Option<(usize, bool)>,
    base: Vec2,
    tilt_t: f32,
    az_t: f32,
    zoom_t: f32,
    pan_t: Vec2,
    /// Com alguém em foco, quanto a mão girou a partir do lugar em que ela para (rad).
    swing: f32,
    /// Pressa da mola: alta com a mão no mouse, baixa nas viagens.
    w: f32,
    /// Quadro: centro e metade do espaço livre, em pontos.
    center: Pos2,
    half: Vec2,
}

/// Uma onda gravitacional: de onde saiu, há quanto tempo e a altura.
#[derive(Clone, Copy)]
pub(super) struct Wave {
    pub at: Vec2,
    pub age: f32,
    pub amp: f32,
}

impl Wave {
    /// Onde a frente está.
    pub fn front(&self) -> f32 {
        self.age * R1 / 1.3
    }
    /// Quanto ela levanta um ponto do plano.
    fn lift(&self, q: Vec2) -> f32 {
        let d = (q - self.at).length() - self.front();
        self.amp * (-(d * d) / (2.0 * 70.0 * 70.0)).exp() * (-self.age * 0.9).exp()
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Stage {
    #[default]
    Off,
    /// Entrando: segundos desde o começo, e se o buraco negro já devolveu a primeira.
    In(f32, bool),
    On,
    /// Saindo; `true` = atravessou o buraco negro (as estrelas ficaram para trás).
    Out(f32, bool),
    /// Sumindo no lugar: o céu foi para outro arranjo.
    Fade(f32),
}

/// O que a gravidade pediu que a tela faça.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Event {
    /// Engolida depois de um arremesso (ou solta em cima do buraco negro).
    Eaten(u32),
    /// As constelações começam a sair do buraco negro.
    Emerge,
}

/// O plano da galáxia visto pela câmera neste instante.
#[derive(Clone, Copy)]
pub(super) struct View {
    pub c: Pos2,
    /// Pontos de tela por unidade do plano, no centro.
    pub s: f32,
    sin: f32,
    cos: f32,
    /// Giro em volta do buraco negro. Fica só aqui: a câmera gira e ninguém sai do lugar por isso.
    az: f32,
}

impl View {
    /// Quanto o ponto está para a frente do buraco negro (> 0) ou para trás (< 0).
    pub fn front(&self, q: Vec2) -> f32 {
        rot(q, self.az).y
    }
    /// O ponto `q` do plano, à altura `z`: onde aparece e a escala ali (pontos por unidade).
    pub fn at(&self, q: Vec2, z: f32) -> (Pos2, f32) {
        let q = rot(q, self.az);
        let near = FOCAL - (q.y * self.sin + z * self.cos);
        let k = FOCAL / near.max(FOCAL * 0.1);
        (self.c + vec2(q.x, q.y * self.cos - z * self.sin) * (k * self.s), k * self.s)
    }
    /// O ponto do plano que aparece em `q`.
    pub fn plane(&self, q: Pos2) -> Vec2 {
        let d = (q - self.c) / self.s;
        let y = d.y * FOCAL / (FOCAL * self.cos + d.y * self.sin).max(FOCAL * 0.05);
        rot(vec2(d.x * (FOCAL - y * self.sin) / FOCAL, y), -self.az)
    }
    /// O ponto `q` visto de cima, no giro de agora (para o mini-mapa).
    pub fn above(&self, q: Vec2) -> Vec2 {
        rot(q, self.az)
    }
    /// Giro da câmera em volta do buraco negro (rad).
    pub fn az(&self) -> f32 {
        self.az
    }
    /// Quanto um círculo do plano aparece achatado (1 = visto de cima).
    pub fn flat(&self) -> f32 {
        self.cos
    }
    /// 0 (longe) a 1 (perto): para clarear quem está na frente.
    pub fn depth(&self, k: f32) -> f32 {
        ((k / self.s - 0.8) / 0.35).clamp(0.0, 1.0)
    }
}

/// A Galáxia inteira.
#[derive(Clone, Default)]
pub(super) struct Fib {
    pub orbs: Vec<Orb>,
    /// Os elementos que têm alguém, na ordem dos braços.
    pub arms: Vec<usize>,
    /// Quem divide guias com quem (índice em `orbs`, guias em comum), do mais forte ao mais fraco.
    ties: Vec<Vec<(usize, u32)>>,
    pub stage: Stage,
    /// Entrou sem nada antes na tela (o app abriu na Galáxia): não há céu de onde sair.
    cold: bool,
    pace: f32,
    /// Relógio do giro (s, dentro da volta) e o de tudo o mais.
    clock: f64,
    pub wall: f32,
    /// Queda da poeira do disco (0–1, em ciclo). Acumula: puxar só acelera, sem dar salto.
    pub fall: f32,
    /// Velocidade do giro agora (1 = normal; com o mouse em alguém, para).
    rate: f32,
    pub waves: Vec<Wave>,
    cam: Cam,
    pub focus: Option<usize>,
    pub hover: Option<usize>,
    pub hover_k: f32,
    /// O mouse está no nome de um braço: a galáxia também espera.
    pub wait: bool,
    /// Estrela na mão e onde o mouse está no plano.
    pub grab: Option<(usize, Vec2)>,
    /// Botão segurado no buraco negro, e o quanto ele já puxou (0–1).
    pub hold: bool,
    pub pull: f32,
    /// Mergulho no buraco negro (0–1; em 1, atravessa) e há quanto tempo a roda parou.
    pub dive: f32,
    dive_idle: f32,
    /// Tempo sem mexer no mouse: só parada a câmera respira.
    pub still: f32,
    /// Celular: câmera de cima, e só quem mais pesa tem rosto de longe.
    pub small: bool,
    /// Onde fica o buraco negro das constelações na tela (a entrada sai dele; a saída volta a ele).
    pub core: Pos2,
    pub events: Vec<Event>,
}

impl Fib {
    pub fn showing(&self) -> bool {
        self.stage != Stage::Off
    }

    /// Troca os corpos ou os pesos (biblioteca ou lente nova). Quem já estava continua onde está, com
    /// o foco e a carona, e viaja daí até o lugar novo.
    pub fn load(&mut self, masses: &[Mass], edges: &[(u32, u32, u32)]) {
        let id = |i: Option<usize>| i.and_then(|i| self.orbs.get(i)).map(|o| o.m.id);
        let (focus, hover, rider) = (id(self.focus), id(self.hover), id(self.cam.rider.map(|r| r.0)));
        let old: std::collections::HashMap<u32, Orb> = self.orbs.drain(..).map(|o| (o.m.id, o)).collect();
        let max = masses.iter().map(|m| m.w).max().unwrap_or(0).max(1) as f32;
        self.orbs = masses
            .iter()
            .map(|m| {
                let heavy = m.w as f32 / max;
                match old.get(&m.id) {
                    Some(o) => Orb { m: *m, heavy, ..o.clone() },
                    None => Orb { m: *m, heavy, p: Vec2::ZERO, v: Vec2::ZERO, seat: None, eaten: false, disc: 0, off: false, free: 0.0, wait: false, home: Vec2::ZERO, size: LIGHT, alpha: 1.0, lit: 1.0 },
                }
            })
            .collect();
        let rank = |m: &Mass| std::cmp::Reverse((m.w, m.guides, m.rarity, m.order, std::cmp::Reverse(m.id)));
        self.orbs.sort_by_key(|o| rank(&o.m));
        self.arms = masses.iter().map(|m| m.arm).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let ix: std::collections::HashMap<u32, usize> = self.orbs.iter().enumerate().map(|(i, o)| (o.m.id, i)).collect();
        self.ties = vec![vec![]; self.orbs.len()];
        for (a, b, w) in edges {
            if let (Some(&i), Some(&j)) = (ix.get(a), ix.get(b)) {
                self.ties[i].push((j, *w));
                self.ties[j].push((i, *w));
            }
        }
        for t in &mut self.ties {
            t.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        }
        self.focus = focus.and_then(|id| ix.get(&id).copied());
        self.hover = hover.and_then(|id| ix.get(&id).copied());
        self.grab = None;
        match rider.and_then(|id| ix.get(&id).copied()) {
            Some(i) => self.cam.rider = self.cam.rider.map(|r| (i, r.1)),
            None => self.ride_with(None, Vec2::ZERO),
        }
        self.reseat();
    }

    pub fn index(&self, id: u32) -> Option<usize> {
        self.orbs.iter().position(|o| o.m.id == id)
    }

    /// Guias em comum entre duas estrelas.
    pub fn tie(&self, a: usize, b: usize) -> u32 {
        self.ties.get(a).and_then(|t| t.iter().find(|x| x.0 == b)).map_or(0, |x| x.1)
    }

    /// Quem divide guias com a estrela, do mais forte ao mais fraco.
    pub fn partners(&self, i: usize) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.ties.get(i).into_iter().flatten().copied().filter(|x| self.orbs[x.0].live())
    }

    /// O braço da estrela.
    pub fn arm(&self, i: usize) -> Option<usize> {
        self.orbs[i].seat.map(|s| s.arm)
    }

    /// Quem está no braço, do centro para a ponta.
    pub fn crew(&self, arm: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.orbs.len()).filter(move |i| self.arm(*i) == Some(arm))
    }

    /// Posição dela por peso entre quem está nos braços (1 = a que mais pesa).
    pub fn place(&self, i: usize) -> usize {
        1 + self.orbs[..i].iter().filter(|o| o.live()).count()
    }

    // --- Lugares ---

    /// Refaz os lugares. `orbs` já está por peso: a posição entre todos dá a distância do centro, e o
    /// elemento, o braço. Quem sai (disco ou filtro) fecha a fila, e ninguém troca de ordem.
    fn reseat(&mut self) {
        let live: Vec<usize> = (0..self.orbs.len()).filter(|i| self.orbs[*i].live()).collect();
        let n = live.len().max(1) as f32;
        for (arm, el) in self.arms.iter().enumerate() {
            let crew: Vec<(usize, f32)> = live.iter().enumerate().filter(|(_, i)| self.orbs[**i].m.arm == *el).map(|(k, i)| (*i, k as f32 / n)).collect();
            let mut rs: Vec<f32> = crew.iter().map(|c| egui::lerp(R0..=R1, c.1)).collect();
            spread(&mut rs, &crew.iter().map(|c| face_of(c.1)).collect::<Vec<_>>());
            for ((i, u), r) in crew.into_iter().zip(rs) {
                self.orbs[i].seat = Some(Seat { arm, u, r, a: spine(arm, self.arms.len(), r) });
            }
        }
        let mut disc = 0;
        for o in &mut self.orbs {
            if !o.live() {
                o.seat = None;
            }
            if o.eaten {
                o.disc = disc;
                disc += 1;
            }
        }
    }

    /// Quem está em foco (`None` = a galáxia inteira).
    pub fn set_focus(&mut self, id: Option<u32>) {
        let f = id.and_then(|id| self.index(id)).filter(|i| self.orbs[*i].live());
        if f != self.focus {
            self.focus = f;
            self.cam.pan_t = Vec2::ZERO;
            self.cam.swing = 0.0;
            // Escolher aproxima um pouco; quem já estava mais perto (ou no sistema) fica como está.
            self.cam.zoom_t = if f.is_some() { self.cam.zoom_t.max(FOCUS_ZOOM.ln()) } else { self.cam.zoom_t.min(0.0) };
        }
    }

    /// Setas: quem vem antes ou depois por peso entre todos (`rank`) ou no mesmo braço (`along`).
    pub fn step(&self, id: u32, rank: i32, along: i32) -> Option<u32> {
        let i = self.index(id).filter(|i| self.orbs[*i].live())?;
        let line: Vec<usize> = if along != 0 { self.crew(self.arm(i)?).collect() } else { (0..self.orbs.len()).filter(|i| self.orbs[*i].live()).collect() };
        let k = line.iter().position(|x| *x == i)? as i32;
        Some(self.orbs[line[(k + rank + along).rem_euclid(line.len() as i32) as usize]].m.id)
    }

    /// Quem o filtro deixa de fora e quem está no buraco negro. Devolve se algo mudou.
    pub fn sift(&mut self, off: impl Fn(u32) -> bool, eaten: impl Fn(u32) -> bool) -> bool {
        let mut changed = false;
        for i in 0..self.orbs.len() {
            let id = self.orbs[i].m.id;
            let (off, eat) = (off(id), eaten(id));
            let o = &mut self.orbs[i];
            changed |= o.off != off || o.eaten != eat;
            if o.off && !off {
                // Volta ao filtro: nasce no lugar dela.
                o.alpha = 0.0;
                o.size = 0.0;
                o.v = Vec2::ZERO;
                o.free = 0.0;
            }
            let back = o.off && !off;
            o.off = off;
            o.eaten = eat;
            if back {
                o.seat = None;
                o.home = vec2(f32::NAN, 0.0);
            }
        }
        if changed {
            if self.focus.is_some_and(|f| !self.orbs[f].live()) {
                self.focus = None;
            }
            self.reseat();
            for i in 0..self.orbs.len() {
                if self.orbs[i].home.x.is_nan() {
                    self.orbs[i].home = Vec2::ZERO;
                    self.orbs[i].p = self.target(i).0;
                }
            }
        }
        changed
    }

    // --- Onde cada uma deve estar ---

    /// Quanto a galáxia já girou nesta volta (rad).
    pub fn turned(&self) -> f32 {
        (std::f64::consts::TAU * self.clock / TOUR) as f32
    }

    /// Velocidade do giro agora (rad/s), sem o da câmera.
    fn spin(&self) -> f32 {
        TAU / TOUR as f32 * self.rate * (1.0 + 7.0 * self.pull)
    }

    /// Quanto o puxão do buraco negro encolhe a galáxia (1 = inteira).
    pub fn squeeze(&self) -> f32 {
        1.0 - 0.42 * self.pull
    }

    /// O ponto do plano a `r` do centro no braço `arm`, afastado `off` da curva dele (para fora).
    pub fn on_arm(&self, arm: usize, r: f32, off: f32) -> Vec2 {
        polar(spine(arm, self.arms.len(), r) + self.turned(), (r + off) * self.squeeze())
    }

    /// Até onde os braços já se desenrolaram (em raios de fora) e quanto ainda falta girar neles
    /// (rad): na entrada eles saem do buraco negro enrolados e se abrem.
    pub fn unfurl(&self) -> (f32, f32) {
        match self.stage {
            Stage::Off => (0.0, 0.0),
            Stage::In(t, _) => {
                let e = ease((t - FALL - HUSH) / UNFURL);
                (1.4 * e, 2.2 * (1.0 - e))
            }
            _ => (1.4, 0.0),
        }
    }

    /// O lugar da estrela no plano e a velocidade dele.
    fn target(&self, i: usize) -> (Vec2, Vec2) {
        let o = &self.orbs[i];
        let (a, r, w) = match o.seat {
            Some(s) => (s.a + self.turned(), s.r * self.squeeze(), self.spin()),
            None => (o.disc as f32 * GOLD + self.wall * 1.1, HOLE_R * (2.0 + 0.35 * (o.disc % 3) as f32), 1.1),
        };
        let mut q = polar(a, r);
        // Mouse em alguém: quem joga junto se inclina na direção dela.
        if let (Some(h), None) = (self.hover, self.grab) {
            if h != i && self.hover_k > 0.01 && o.live() {
                let w = self.tie(h, i) as f32;
                if w > 0.0 {
                    let d = self.orbs[h].p - q;
                    q += d / d.length().max(1.0) * (14.0 * (w / 6.0).min(1.0) * self.hover_k);
                }
            }
        }
        (q, vec2(-q.y, q.x) * w)
    }

    fn held(&self, i: usize) -> bool {
        self.grab.is_some_and(|g| g.0 == i)
    }

    /// Raio do retrato no lugar dela.
    fn face(&self, i: usize) -> f32 {
        let Some(s) = self.orbs[i].seat else { return LIGHT * 0.9 };
        let mates = self.focus.is_some_and(|f| f == i || self.tie(f, i) > 0);
        let full = face_of(s.u).max(if mates { PARTNER } else { 0.0 });
        let shrink = 1.0 - 0.38 * self.pull;
        if !self.small {
            return full * shrink;
        }
        // Celular: de longe, só quem mais pesa tem rosto (com um tamanho mínimo na tela); os outros
        // ganham ao aproximar.
        let front = mates || (s.u * self.orbs.len() as f32) < SMALL_FACES as f32;
        if front { full.max(SMALL_FACE / (self.fit(self.cam.tilt.x).0 * self.zoom() * self.tame())) * shrink } else { egui::lerp(LIGHT..=full, ease((self.zoom() - 1.3) / 1.2)) }
    }

    /// Raio que ela deve ter agora: fora do lugar, encolhe até virar luz.
    fn aim(&self, i: usize) -> f32 {
        let o = &self.orbs[i];
        let full = self.face(i);
        if o.off {
            0.0
        } else if o.wait {
            LIGHT
        } else if self.held(i) || o.free > 0.0 || o.eaten {
            full
        } else {
            (full * (1.0 - ((o.p - self.target(i).0).length() - 14.0).max(0.0) / 110.0)).max(LIGHT.min(full))
        }
    }

    /// Quanto a estrela está no lugar dela (1 = no braço).
    pub fn settled(&self, i: usize) -> f32 {
        if self.orbs[i].wait || !self.orbs[i].live() {
            return 0.0;
        }
        (1.0 - (self.orbs[i].p - self.target(i).0).length() / 70.0).clamp(0.0, 1.0)
    }

    /// O ângulo dela no plano.
    fn angle(&self, i: usize) -> Option<f32> {
        self.orbs[i].seat.map(|s| s.a + self.turned())
    }

    /// Esticada pela beira do buraco negro (0–1).
    pub fn stretch(&self, i: usize) -> f32 {
        if self.orbs[i].eaten || self.orbs[i].wait {
            return 0.0;
        }
        (1.0 - (self.orbs[i].p.length() - HOLE_R) / (HOLE_R * 3.0)).clamp(0.0, 1.0)
    }

    /// Altura do plano ali, com as ondas que passam. De perto, uma onda vira um tremor: na escala
    /// de fora ela jogaria a estrela para longe da tela.
    pub fn lift(&self, q: Vec2) -> f32 {
        self.waves.iter().map(|w| w.lift(q)).sum::<f32>() * (1.6 / self.zoom()).min(1.0)
    }

    /// Clarão do anel de luz: sobe na queda, explode no nascimento e assenta.
    pub fn flare(&self) -> f32 {
        match self.stage {
            Stage::In(t, _) if t < FALL + HUSH => 1.0 + 2.2 * ease(t / FALL),
            Stage::In(t, _) => 1.0 + 2.2 * (-(t - FALL - HUSH) * 2.2).exp(),
            Stage::Out(t, _) => 1.0 + 1.4 * ease(t / OUT_FALL) * (1.0 - ease((t - OUT_FALL) / (OUT - OUT_FALL))),
            _ => 1.0 + 0.5 * self.pull,
        }
    }

    /// Quanto da noite da galáxia cobre as constelações (0 = só elas).
    pub fn veil(&self) -> f32 {
        match self.stage {
            Stage::Off => 0.0,
            Stage::In(..) if self.cold => 1.0,
            Stage::In(t, _) => ease(t / 0.4),
            Stage::On => 1.0,
            Stage::Out(t, _) => 1.0 - ease((t - OUT_FALL) / (OUT - OUT_FALL)),
            Stage::Fade(t) => 1.0 - ease(t / FADE),
        }
    }

    /// Quanto o buraco negro ainda é o das constelações (1 = no lugar e do tamanho de lá).
    pub fn seam(&self) -> f32 {
        match self.stage {
            Stage::In(t, _) => 1.0 - ease(t / 0.9),
            Stage::Out(t, _) => ease(t / OUT_FALL),
            _ => 0.0,
        }
    }

    /// Raio do horizonte na tela: emenda com o das constelações na entrada e na saída.
    pub fn hole_px(&self, v: &View, core_r: f32) -> f32 {
        egui::lerp(HOLE_R * v.at(Vec2::ZERO, 0.0).1..=core_r, self.seam())
    }

    // --- Câmera ---

    /// O espaço livre da tela, a cada quadro.
    pub fn frame(&mut self, r: Rect) {
        self.cam.center = r.center();
        self.cam.half = (r.size() / 2.0).max(vec2(80.0, 80.0));
    }

    fn rest(&self) -> f32 {
        if self.small { 0.0 } else { REST }
    }

    /// Pontos por unidade para a galáxia inteira caber, e quanto o centro desce: o lado de perto
    /// ocupa mais que o de longe.
    fn fit(&self, tilt: f32) -> (f32, f32) {
        let (s, c) = tilt.sin_cos();
        let near = c * R1 * FOCAL / (FOCAL - s * R1);
        let far = c * R1 * FOCAL / (FOCAL + s * R1);
        let k = (self.cam.half.x / (R1 * 1.03 + 26.0)).min(2.0 * self.cam.half.y / (near + far + 44.0));
        (k, (far - near) / 2.0 * k)
    }

    pub fn zoom(&self) -> f32 {
        self.cam.zoom.x.exp()
    }

    /// De perto, os retratos crescem menos que o espaço entre eles.
    pub fn tame(&self) -> f32 {
        self.zoom().max(1.0).powf(-0.45)
    }

    pub fn zoom_target(&self) -> f32 {
        self.cam.zoom_t.exp()
    }

    pub fn view(&self) -> View {
        let (k, drop) = self.fit(self.cam.tilt.x);
        let z = self.zoom();
        let (sin, cos) = self.cam.tilt.x.sin_cos();
        let pan = (self.cam.base + vec2(self.cam.x.x, self.cam.y.x)) * z;
        let c = self.cam.center + pan + vec2(0.0, drop * (1.0f32).min(1.0 / z));
        View { c: c.lerp(self.core, self.seam()), s: k * z, sin, cos, az: self.cam.az.x }
    }

    /// Gira e inclina com a mão (pontos arrastados).
    pub fn turn(&mut self, d: Vec2) {
        if self.focus.is_some() {
            self.cam.swing -= d.x * 0.005;
        } else {
            self.cam.az_t -= d.x * 0.005;
        }
        self.cam.tilt_t = (self.cam.tilt_t - d.y * 0.004).clamp(0.0, MAX_TILT);
        self.cam.w = 13.0;
        self.still = 0.0;
    }

    /// Aproxima (`f` > 1) de onde o mouse está (`None` = do meio do quadro).
    pub fn zoom_at(&mut self, f: f32, at: Option<Pos2>) {
        let z0 = self.cam.zoom_t;
        let (floor, top) = if self.focus.is_some() { (1.0, MAX_ZOOM) } else { (0.7f32, MAX_ZOOM_VOID) };
        self.cam.zoom_t = (z0 + f.ln()).clamp(floor.ln(), top.ln());
        if self.focus.is_none() {
            // O ponto sob o mouse fica parado; de volta ao quadro inteiro, o centro também volta.
            let k = (self.cam.zoom_t - z0).exp();
            let d = at.map_or(Vec2::ZERO, |q| q - self.cam.center);
            let pan = d - (d - self.cam.pan_t) * k;
            let far = ((self.cam.zoom_t.exp() - 1.0) / 0.6).clamp(0.0, 1.0);
            let lim = self.cam.half * self.cam.zoom_t.exp() * 1.1;
            self.cam.pan_t = (pan * far).clamp(-lim, lim);
        }
        self.cam.w = 9.0;
        self.still = 0.0;
    }

    /// Viaja até um zoom, no ritmo das viagens.
    pub fn zoom_to(&mut self, z: f32) {
        self.cam.zoom_t = z.ln();
        self.cam.w = 3.4;
    }

    /// De volta ao enquadramento de repouso.
    pub fn settle(&mut self) {
        self.cam.tilt_t = self.rest();
        self.cam.zoom_t = if self.focus.is_some() { FOCUS_ZOOM.ln() } else { 0.0 };
        self.cam.pan_t = Vec2::ZERO;
        self.cam.swing = 0.0;
        self.cam.w = 2.8;
    }

    /// O deslocamento (com zoom 1) que acompanha a estrela `i`, com a câmera como está. Longe, ela
    /// divide o quadro com o buraco negro; de perto, vai para o meio.
    fn ride(&self, i: usize) -> Vec2 {
        let z = self.zoom();
        let near = ease((z - 1.8) / 1.6);
        let (k, drop) = self.fit(self.cam.tilt.x);
        let (sin, cos) = self.cam.tilt.x.sin_cos();
        let bare = View { c: pos2(0.0, drop * (1.0f32).min(1.0 / z)), s: k * z, sin, cos, az: self.cam.az.x };
        // De longe vale o lugar no braço (ela pode estar chegando nele); de perto, ela mesma.
        let seat = self.target(i).0;
        let q = bare.at(if self.held(i) { seat } else { seat + (self.orbs[i].p - seat) * near }, 0.0).0;
        vec2(-q.x * egui::lerp(0.35..=1.0, near), -q.y * egui::lerp(0.55..=1.0, near)) / z
    }

    /// Troca de carona sem salto: a diferença entre as duas vira viagem.
    fn ride_with(&mut self, who: Option<usize>, base: Vec2) {
        let who = who.map(|i| (i, self.held(i)));
        if who != self.cam.rider {
            self.cam.rider = who;
            self.cam.x.x += self.cam.base.x - base.x;
            self.cam.y.x += self.cam.base.y - base.y;
        }
        self.cam.base = base;
    }

    fn camera(&mut self, dt: f32) {
        // A mão pede pressa; largou, a mola volta a ser a das viagens.
        self.cam.w += (2.6 - self.cam.w) * (1.0 - (-dt * 0.9).exp());
        let (mut tilt, mut zoom, mut w, mut pan) = (self.cam.tilt_t, self.cam.zoom_t, self.cam.w.max(2.2), self.cam.pan_t / self.cam.zoom_t.exp());
        match self.stage {
            Stage::In(t, _) if t < FALL + HUSH => {
                tilt = if self.small { 0.0 } else { 74.0 * PI / 180.0 };
                zoom = (1.9f32).ln();
                w = 2.9;
            }
            Stage::In(..) => w = 2.1,
            Stage::Out(..) => {
                tilt = 0.0;
                zoom = 0.0;
                pan = Vec2::ZERO;
                w = 6.0;
            }
            _ if self.focus.is_none() && self.still > 1.5 => {
                // Respira: devagar, e só com o mouse parado.
                let k = ease((self.still - 1.5) / 3.0);
                tilt += 1.4 * PI / 180.0 * (self.wall * 0.23).sin() * k;
                self.cam.az_t += 0.003 * k * self.rate * dt;
            }
            _ => {}
        }
        let riding = matches!(self.stage, Stage::On | Stage::In(..)) && !matches!(self.stage, Stage::In(t, _) if t < BIRTH);
        let ride = self.focus.filter(|i| riding && self.orbs[*i].seat.is_some());
        if let Some(i) = ride {
            // Contorna o buraco negro até a estrela ficar na frente, e depois pega carona nela.
            let to = FRONT + self.cam.swing - self.angle(i).unwrap_or(0.0);
            self.cam.az_t = to + TAU * ((self.cam.az.x - to) / TAU).round();
            pan = Vec2::ZERO;
        }
        if self.dive > 0.0 {
            // Mergulho: o buraco negro vem para o meio e cresce até tomar a tela.
            pan *= 1.0 - self.dive;
            zoom += (30.0f32).ln() * self.dive * self.dive;
            w = w.max(7.0);
        }
        self.cam.tilt.to(tilt, w, dt);
        self.cam.zoom.to(zoom, w, dt);
        self.cam.az.to(self.cam.az_t, w, dt);
        let base = ride.map_or(Vec2::ZERO, |i| self.ride(i)) * (1.0 - self.dive);
        self.ride_with(ride, base);
        self.cam.x.to(pan.x, w, dt);
        self.cam.y.to(pan.y, w, dt);
    }

    // --- Entrar e sair ---

    /// Entra na galáxia. `from` = onde cada estrela está na tela (as que estão à vista); `brisk` =
    /// a entrada curta; `calm` = "Reduzir movimento" (troca direta).
    pub fn enter(&mut self, from: impl Fn(u32) -> Option<Pos2>, brisk: bool, calm: bool) {
        let (az, w) = (self.cam.az.x.rem_euclid(TAU), self.cam.w);
        self.cam = Cam { center: self.cam.center, half: self.cam.half, w: w.max(2.6), tilt_t: self.rest(), ..Default::default() };
        self.cam.az.set(az);
        self.cam.az_t = az;
        self.waves.clear();
        self.pull = 0.0;
        self.hold = false;
        self.dive = 0.0;
        self.grab = None;
        self.still = 0.0;
        self.pace = if brisk { BRISK } else { 1.0 };
        self.rate = 1.0;
        self.reseat();
        if calm {
            self.stage = Stage::On;
            self.snap();
            return;
        }
        self.stage = Stage::In(0.0, false);
        let v = self.view();
        let from: Vec<Option<Pos2>> = self.orbs.iter().map(|o| from(o.m.id)).collect();
        self.cold = from.iter().all(Option::is_none);
        for (i, from) in from.into_iter().enumerate() {
            // Fora da tela, vem da borda, no ângulo do lugar dela.
            let home = match from {
                Some(q) => v.plane(q),
                None => polar(i as f32 * GOLD, R1 * 1.5),
            };
            let o = &mut self.orbs[i];
            o.home = home * (1.8 * R1 / home.length().max(1.8 * R1));
            o.wait = !o.eaten;
            o.free = 0.0;
            o.v = Vec2::ZERO;
            o.p = if o.eaten { Vec2::ZERO } else { o.home };
            o.size = if o.off { 0.0 } else { LIGHT };
            o.alpha = if o.off { 0.0 } else { 1.0 };
        }
    }

    /// Volta às constelações. `through` = atravessando o buraco negro.
    pub fn leave(&mut self, through: bool, calm: bool) {
        if calm || matches!(self.stage, Stage::Off) {
            self.stage = Stage::Off;
            return;
        }
        if matches!(self.stage, Stage::Out(..)) {
            return;
        }
        self.pace = 1.0;
        self.hold = false;
        self.grab = None;
        self.stage = Stage::Out(if through { OUT_FALL * 0.9 } else { 0.0 }, through);
        for o in &mut self.orbs {
            o.home = o.p;
            o.wait = false;
        }
        if through {
            self.cam.zoom.set(0.0);
            self.ride_with(None, Vec2::ZERO);
            self.cam.x.set(0.0);
            self.cam.y.set(0.0);
            self.cam.tilt.set(0.0);
            self.dive = 0.0;
        }
    }

    /// Dá lugar a outro arranjo: some onde está, enquanto as estrelas de lá já voam.
    pub fn fade(&mut self, calm: bool) {
        self.hold = false;
        self.grab = None;
        self.dive = 0.0;
        self.stage = if calm || !self.showing() { Stage::Off } else { Stage::Fade(0.0) };
    }

    /// Um clique ou a roda no meio da entrada: ela termina já.
    pub fn cut(&mut self) {
        if matches!(self.stage, Stage::In(..)) {
            self.pace = CUT;
        }
    }

    /// Cada uma no seu lugar, parada, sem viagem.
    pub fn snap(&mut self) {
        self.cam.tilt.set(self.cam.tilt_t);
        self.cam.zoom.set(self.cam.zoom_t);
        self.cam.az.set(self.cam.az_t);
        self.ride_with(None, Vec2::ZERO);
        self.cam.x.set(self.cam.pan_t.x / self.zoom());
        self.cam.y.set(self.cam.pan_t.y / self.zoom());
        for i in 0..self.orbs.len() {
            self.orbs[i].wait = false;
            self.orbs[i].free = 0.0;
            (self.orbs[i].p, self.orbs[i].v) = self.target(i);
            self.orbs[i].size = self.aim(i);
            self.orbs[i].alpha = if self.orbs[i].off { 0.0 } else { 1.0 };
        }
    }

    // --- Buraco negro e ondas ---

    pub fn wave(&mut self, at: Vec2, amp: f32) {
        self.waves.push(Wave { at, age: 0.0, amp });
    }

    /// Solta a estrela que está na mão. Devolve se foi um arremesso.
    pub fn release(&mut self) -> bool {
        let Some((i, _)) = self.grab.take() else { return false };
        let (p, v) = (self.orbs[i].p, self.orbs[i].v);
        if p.length() < HOLE_R * 1.4 {
            self.swallow(i);
            return false;
        }
        let thrown = v.length() > THROW;
        if thrown {
            self.orbs[i].free = FREE;
            self.wave(p, 16.0);
        }
        thrown
    }

    fn swallow(&mut self, i: usize) {
        self.orbs[i].free = 0.0;
        self.orbs[i].eaten = true;
        if self.focus == Some(i) {
            self.focus = None;
        }
        self.reseat();
        self.wave(Vec2::ZERO, 34.0);
        self.events.push(Event::Eaten(self.orbs[i].m.id));
    }

    /// Devolve quem está no buraco negro: sai em espiral e volta ao braço.
    pub fn free(&mut self, ids: &[u32]) {
        let who: Vec<usize> = ids.iter().filter_map(|id| self.index(*id)).filter(|i| self.orbs[*i].eaten).collect();
        if who.is_empty() {
            return;
        }
        for &i in &who {
            self.orbs[i].eaten = false;
        }
        self.reseat();
        for &i in &who {
            self.eject(i, 800.0);
        }
        self.wave(Vec2::ZERO, 46.0);
    }

    fn eject(&mut self, i: usize, speed: f32) {
        let Some(a) = self.angle(i).map(|a| a - 0.9) else { return };
        let o = &mut self.orbs[i];
        o.wait = false;
        o.p = polar(a, HOLE_R * 1.3);
        o.v = polar(a + 0.5, speed);
    }

    /// A roda em cima do buraco negro (`d` > 0 aproxima).
    pub fn plunge_in(&mut self, d: f32) {
        self.dive = (self.dive + d).clamp(0.0, 1.0);
        self.dive_idle = 0.0;
        self.still = 0.0;
    }

    // --- O tempo ---

    /// Algo além da órbita e da respiração está acontecendo?
    pub fn busy(&self) -> bool {
        !matches!(self.stage, Stage::On | Stage::Off)
            || !self.waves.is_empty()
            || self.grab.is_some()
            || self.hold
            || self.pull > 0.01
            || self.dive > 0.0
            || self.cam.tilt.v.abs() + self.cam.zoom.v.abs() > 0.02
            || self.cam.x.v.abs() + self.cam.y.v.abs() > 4.0
            || (0..self.orbs.len()).any(|i| self.orbs[i].live() && self.settled(i) < 0.9)
    }

    pub fn advance(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        // A entrada curta corre mais, e freia antes de terminar para não dar tranco.
        let pace = match self.stage {
            Stage::In(t, _) => 1.0 + (self.pace - 1.0) * (1.0 - ease((t - BIRTH + 1.4) / 1.4)),
            _ => 1.0,
        };
        let dt = dt * pace.max(1.0);
        let n = ((dt / H).ceil() as usize).max(1);
        let h = dt / n as f32;
        for _ in 0..n {
            self.tick(h);
        }
        let k = 1.0 - (-dt * 18.0).exp();
        for i in 0..self.orbs.len() {
            let to = self.aim(i);
            let o = &mut self.orbs[i];
            o.size += (to - o.size) * k;
            o.alpha += (if o.off { 0.0 } else { 1.0 } - o.alpha) * k * 0.5;
        }
    }

    fn tick(&mut self, dt: f32) {
        self.wall += dt;
        self.fall = (self.fall + dt * (0.035 + 0.05 * self.pull)).fract();
        self.still += dt;
        self.clock = (self.clock + dt as f64 * self.rate as f64 * (1.0 + 7.0 * self.pull as f64)).rem_euclid(TOUR);
        self.pull += (f32::from(self.hold) - self.pull) * (1.0 - (-dt * 3.0).exp());
        for w in &mut self.waves {
            w.age += dt;
        }
        self.waves.retain(|w| w.age < 4.0);
        // O mouse em alguém segura a galáxia: ela freia até parar, e quem você olha não foge.
        self.hover_k += (f32::from(self.hover.is_some()) - self.hover_k) * (1.0 - (-dt * 6.0).exp());
        let to = f32::from(self.hover.is_none() && !self.wait || self.grab.is_some());
        self.rate += (to - self.rate) * (1.0 - (-dt * 3.5).exp());
        // Mergulho: quem para de rolar é empurrado de volta.
        self.dive_idle += dt;
        if self.dive_idle > 0.35 && self.dive > 0.0 {
            self.dive = (self.dive - dt * 1.6).max(0.0);
        }
        self.script(dt);
        // A câmera por último: um passo de atraso, de perto, já seria um tremor.
        self.gravity(dt);
        self.camera(dt);
    }

    /// A entrada e a saída.
    fn script(&mut self, dt: f32) {
        match self.stage {
            Stage::In(t0, mut fired) => {
                let t = t0 + dt;
                for i in 0..self.orbs.len() {
                    if !self.orbs[i].wait {
                        continue;
                    }
                    let e = ease((t - 0.12 * (i % 7) as f32 / 7.0) / (FALL - 0.05)).powi(3);
                    self.orbs[i].p = rot(self.orbs[i].home, e * 2.6) * (1.0 - e);
                    // Cada uma sai junto com o pedaço do braço em que ela mora.
                    let u = self.orbs[i].seat.map_or(1.0, |s| s.u);
                    if t > FALL + HUSH + 0.08 + 1.3 * u {
                        self.eject(i, 950.0);
                        self.orbs[i].wait = false;
                    }
                }
                if !fired && t > FALL + HUSH + 0.08 {
                    self.wave(Vec2::ZERO, 40.0);
                    fired = true;
                }
                // A curta já freou até o ritmo normal: não espera o segundo de sobra da longa.
                let end = BIRTH + if self.pace > 1.0 { 0.2 } else { 1.0 };
                self.stage = if t > end { Stage::On } else { Stage::In(t, fired) };
            }
            Stage::Out(t0, through) => {
                let t = t0 + dt;
                if t0 < OUT_FALL * 0.92 && t >= OUT_FALL * 0.92 {
                    self.events.push(Event::Emerge);
                }
                self.stage = if t > OUT { Stage::Off } else { Stage::Out(t, through) };
            }
            Stage::Fade(t) => self.stage = if t + dt > FADE { Stage::Off } else { Stage::Fade(t + dt) },
            _ => {}
        }
    }

    /// Quanto da saída já passou, para as estrelas virarem luz e sumirem no centro.
    pub fn sinking(&self) -> f32 {
        match self.stage {
            Stage::Out(_, true) => 1.0,
            Stage::Out(t, _) => ease(t / OUT_FALL),
            _ => 0.0,
        }
    }

    fn gravity(&mut self, dt: f32) {
        if let Stage::Out(t, _) = self.stage {
            for (i, o) in self.orbs.iter_mut().enumerate() {
                let e = ease((t - 0.1 * (i % 7) as f32 / 7.0) / (OUT_FALL - 0.1)).powi(2);
                o.p = rot(o.home, e * 2.2) * (1.0 - e);
            }
            return;
        }
        let n = self.orbs.len();
        let aims: Vec<(Vec2, Vec2)> = (0..n).map(|i| self.target(i)).collect();
        let sizes: Vec<f32> = (0..n).map(|i| self.aim(i)).collect();
        let mut fallen: Option<usize> = None;
        for i in 0..n {
            if self.orbs[i].wait || self.orbs[i].off {
                continue;
            }
            self.orbs[i].free = (self.orbs[i].free - dt).max(0.0);
            let (to, tv) = aims[i];
            let (p, v, free, eaten, heavy) = {
                let o = &self.orbs[i];
                (o.p, o.v, o.free > 0.0, o.eaten, o.heavy)
            };
            // A estrela na mão segue o mouse; as pesadas demoram mais.
            if let Some((_, hand)) = self.grab.filter(|g| g.0 == i) {
                let q = p + (hand - p) * (1.0 - (-dt * 30.0 / (1.0 + 1.6 * heavy)).exp());
                let o = &mut self.orbs[i];
                o.v = o.v * 0.72 + (q - p) / dt * 0.28;
                o.p = q;
                continue;
            }
            // O trilho puxa para o lugar; solta de um arremesso, quase nada.
            // A curva do trilho entra na conta (o último termo): sem ela, a estrela anda por fora.
            let bend = to * (tv.length_sq() / to.length_sq().max(1.0));
            let mut f = (9.0 * (to - p) - 4.6 * (v - tv) - bend) * if free { 0.25 } else { 1.0 };
            let hd = p.length().max(1.0);
            if !eaten && free {
                f -= p / hd * (6.0e7 / (hd * hd)).min(9000.0);
                if hd < HOLE_R {
                    fallen = Some(i);
                    continue;
                }
            }
            if !eaten {
                let m = 1.0 + heavy;
                for j in 0..n {
                    let o = &self.orbs[j];
                    if j == i || o.eaten || o.wait || o.off {
                        continue;
                    }
                    let d = p - o.p;
                    let need = sizes[i] + sizes[j] + 3.0;
                    if d.x.abs() < need && d.y.abs() < need {
                        let l = d.length().max(1.0);
                        if l < need {
                            f += d / l * ((need - l) * 120.0 * (1.0 + o.heavy) / m);
                        }
                    }
                }
                // Quem joga junto vem atrás de quem você arrasta.
                if let Some((g, _)) = self.grab {
                    let w = (self.tie(g, i) as f32 / 6.0).min(1.0);
                    f += (self.orbs[g].p - p) * (6.0 * w / m);
                }
            }
            // Toda força tem um limite, e a velocidade também: nada dispara.
            let l = f.length();
            if l > 14_000.0 {
                f *= 14_000.0 / l;
            }
            let o = &mut self.orbs[i];
            o.v += f * dt;
            let l = o.v.length();
            if l > 2600.0 {
                o.v *= 2600.0 / l;
            }
            o.p += o.v * dt;
        }
        if let Some(i) = fallen {
            self.swallow(i);
        }
    }

    /// Passa um quadro com "Reduzir movimento": tudo no lugar, sem viagem.
    pub fn still_frame(&mut self) {
        self.wall = 0.0;
        self.waves.clear();
        self.pull = 0.0;
        self.dive = 0.0;
        if !matches!(self.stage, Stage::Off) {
            self.stage = Stage::On;
        }
        let ride = self.focus.filter(|i| self.orbs[*i].seat.is_some());
        if let Some(i) = ride {
            self.cam.az_t = FRONT + self.cam.swing - self.angle(i).unwrap_or(0.0);
        }
        let held = self.grab;
        self.snap();
        if let Some(i) = ride {
            self.ride_with(Some(i), self.ride(i));
            self.cam.x.set(0.0);
            self.cam.y.set(0.0);
        }
        if let Some((i, hand)) = held {
            self.orbs[i].p = hand;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masses(n: u32) -> Vec<Mass> {
        let guides = |k: u32| 18 - (k / 4).min(18);
        (0..n).map(|k| Mass { id: 1000 + k, w: guides(k), guides: guides(k), rarity: if k % 3 == 0 { 4 } else { 5 }, order: k, arm: (k as usize * 7 + k as usize / 5) % 6 }).collect()
    }

    fn edges(n: u32) -> Vec<(u32, u32, u32)> {
        (0..n).flat_map(|a| (1..4).map(move |d| (a, a + d * 7, 7 - d * 2))).filter(|e| e.1 < n).map(|(a, b, w)| (1000 + a, 1000 + b, w)).collect()
    }

    #[test]
    fn trocar_a_lente_refaz_os_lugares_de_onde_cada_uma_esta() {
        let mut g = galaxy(63);
        run(&mut g, 1.0);
        g.set_focus(Some(1005));
        run(&mut g, 3.0);
        let at: std::collections::HashMap<u32, Vec2> = g.orbs.iter().map(|o| (o.m.id, o.p)).collect();
        // Uma lente em que pesa mais quem antes pesava menos.
        let turned: Vec<Mass> = masses(63).into_iter().map(|m| Mass { w: m.id - 1000, ..m }).collect();
        g.load(&turned, &edges(63));
        assert!(g.orbs.iter().all(|o| o.p == at[&o.m.id]), "ninguém salta");
        assert_eq!(g.focus.map(|i| g.orbs[i].m.id), Some(1005), "o foco continua em quem estava");
        g.set_focus(None);
        assert_eq!([0, 1].map(|i| g.orbs[i].m.id), [1062, 1061]);
        run(&mut g, 5.0);
        assert!(stray(&g) < 6.0, "todas chegam ao lugar novo: {}", stray(&g));
    }

    /// Uma galáxia de `n` estrelas, com guias em comum entre vizinhas de peso.
    fn galaxy(n: u32) -> Fib {
        let mut g = Fib::default();
        g.frame(Rect::from_min_size(pos2(60.0, 70.0), vec2(1300.0, 760.0)));
        g.core = pos2(700.0, 450.0);
        g.load(&masses(n), &edges(n));
        g.enter(|_| None, false, true);
        g
    }

    fn run(g: &mut Fib, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            g.advance(1.0 / 60.0);
        }
    }

    /// A maior distância entre uma estrela e o lugar dela.
    fn stray(g: &Fib) -> f32 {
        (0..g.orbs.len()).filter(|i| g.orbs[*i].live()).map(|i| (g.orbs[i].p - g.target(i).0).length()).fold(0.0, f32::max)
    }

    fn seats(g: &Fib) -> Vec<Option<Seat>> {
        g.orbs.iter().map(|o| o.seat).collect()
    }

    #[test]
    fn um_braco_por_elemento_com_quem_pesa_perto_do_centro() {
        for n in [5, 63, 120, 200] {
            let g = galaxy(n);
            assert_eq!((0..g.arms.len()).map(|a| g.crew(a).count()).sum::<usize>(), n as usize, "todas têm lugar");
            for arm in 0..g.arms.len() {
                let crew: Vec<usize> = g.crew(arm).collect();
                assert!(crew.iter().all(|i| g.orbs[*i].m.arm == g.arms[arm]));
                let rs: Vec<f32> = crew.iter().filter_map(|i| g.orbs[*i].seat.map(|s| s.r)).collect();
                assert!(rs.windows(2).all(|w| w[0] < w[1]) && rs.iter().all(|r| (R0 - 0.1..=R1 + 0.1).contains(r)), "{n}: {rs:?}");
            }
        }
        let g = galaxy(63);
        // Entre todos, e não só no braço: a distância segue o peso, e o tamanho também.
        let r = |i: usize| g.orbs[i].seat.unwrap().r;
        assert!((0..10).map(r).fold(0.0, f32::max) < (40..63).map(r).fold(f32::MAX, f32::min));
        assert!((1..63).all(|i| g.face(i) <= g.face(i - 1)) && g.face(0) > 2.0 * g.face(62));
    }

    #[test]
    fn a_curva_e_a_espiral_aurea() {
        let phi = (1.0 + 5.0f32.sqrt()) / 2.0;
        // Um quarto de volta: φ vezes mais longe.
        assert!((spine(0, 6, 100.0) - spine(0, 6, 100.0 * phi) - PI / 2.0).abs() < 1e-3);
        assert!((ALONG - (1.0 + 1.0 / (GROW * GROW)).sqrt()).abs() < 1e-3);
    }

    #[test]
    fn a_volta_fecha_e_ninguem_se_toca() {
        let mut g = galaxy(63);
        let at = |g: &Fib| -> Vec<Vec2> { (0..63).map(|i| g.target(i).0).collect() };
        // Gira inteira: a distância entre duas é sempre a mesma, e basta olhar uma vez.
        let q = at(&g);
        for i in 0..63 {
            for j in 0..i {
                let gap = (q[i] - q[j]).length() - g.face(i) - g.face(j);
                assert!(gap > 3.0, "{i} e {j} se tocam ({gap})");
            }
        }
        g.clock = TOUR - 1e-9;
        assert!(q.iter().zip(at(&g)).all(|(a, b)| (*a - b).length() < 0.5));
    }

    #[test]
    fn escolher_alguem_nao_tira_ninguem_do_lugar() {
        let mut g = galaxy(63);
        let before = seats(&g);
        for f in 0..63 {
            g.set_focus(Some(g.orbs[f].m.id));
            assert_eq!(seats(&g), before);
            // Quem joga com ela cresce, se era pequena.
            assert!(g.partners(f).all(|(j, _)| g.face(j) >= PARTNER));
        }
    }

    #[test]
    fn engolir_fecha_a_fila_sem_trocar_a_ordem() {
        let mut g = galaxy(63);
        let before = seats(&g);
        g.swallow(0);
        for i in 1..63 {
            let (a, b) = (before[i].unwrap(), g.orbs[i].seat.unwrap());
            assert!(a.arm == b.arm && (a.r - b.r).abs() < 40.0, "{i} andou demais");
        }
        assert_eq!(g.events, [Event::Eaten(g.orbs[0].m.id)]);
        assert_eq!(g.orbs[0].seat, None);
        // Devolvida, volta ao lugar dela.
        g.free(&[g.orbs[0].m.id]);
        assert_eq!(seats(&g), before);
        run(&mut g, 4.0);
        assert!(stray(&g) < 6.0, "{}", stray(&g));
    }

    #[test]
    fn arremesso_volta_ao_lugar_e_nada_cresce_sozinho() {
        for (v, i) in [(vec2(900.0, 300.0), 30), (vec2(-1500.0, 900.0), 50), (vec2(0.0, -2400.0), 3)] {
            let mut g = galaxy(63);
            run(&mut g, 1.0);
            let calm = stray(&g);
            assert!(calm < 6.0, "em repouso, cada uma no seu lugar ({calm})");
            g.orbs[i].v = v;
            g.orbs[i].free = FREE;
            run(&mut g, 5.0);
            let who = g.orbs[i].eaten || (g.orbs[i].p - g.target(i).0).length() < 10.0;
            assert!(who, "não voltou: {:?}", (g.orbs[i].p - g.target(i).0).length());
            run(&mut g, 20.0);
            assert!(stray(&g) < 8.0, "o desvio cresceu: {}", stray(&g));
        }
    }

    #[test]
    fn direto_no_centro_e_engolida() {
        let mut g = galaxy(63);
        let p = g.orbs[20].p;
        g.orbs[20].v = -p / p.length() * 1200.0;
        g.orbs[20].free = FREE;
        run(&mut g, 1.5);
        assert!(g.orbs[20].eaten);
    }

    #[test]
    fn o_mouse_em_alguem_para_a_galaxia() {
        let mut g = galaxy(63);
        run(&mut g, 1.0);
        g.hover = Some(0);
        run(&mut g, 3.0);
        let still = g.turned();
        run(&mut g, 1.0);
        assert!(g.rate < 0.01 && (g.turned() - still).abs() < 1e-3);
        g.hover = None;
        run(&mut g, 3.0);
        assert!((g.rate - 1.0).abs() < 0.01 && g.turned() > still);
    }

    #[test]
    fn os_bracos_se_desenrolam_na_entrada() {
        let mut g = galaxy(63);
        g.enter(|_| None, false, false);
        assert_eq!(g.unfurl().0, 0.0, "antes do silêncio, só o buraco negro");
        run(&mut g, FALL + HUSH + UNFURL / 2.0);
        let (front, turn) = g.unfurl();
        assert!(front > 0.2 && front < 1.2 && turn > 0.2);
        run(&mut g, UNFURL);
        assert_eq!(g.unfurl(), (1.4, 0.0));
    }

    #[test]
    fn a_entrada_termina_com_todos_no_lugar() {
        for (brisk, limit) in [(false, 5.2), (true, 2.0)] {
            let mut g = galaxy(63);
            let seen: Vec<Pos2> = (0..63).map(|k| pos2(200.0 + k as f32 * 15.0, 300.0 + (k % 9) as f32 * 40.0)).collect();
            g.enter(|id| seen.get(id as usize - 1000).copied(), brisk, false);
            // O primeiro quadro é o das constelações: cada uma onde estava.
            let v = g.view();
            for o in &g.orbs {
                assert!(v.at(o.p, 0.0).0.distance(seen[o.m.id as usize - 1000]) < 1.0);
            }
            run(&mut g, limit);
            assert_eq!(g.stage, Stage::On, "curta: {brisk}");
            run(&mut g, 2.5);
            assert!(stray(&g) < 12.0, "{}", stray(&g));
        }
    }

    #[test]
    fn a_saida_chama_as_constelacoes_uma_vez() {
        for through in [false, true] {
            let mut g = galaxy(63);
            g.leave(through, false);
            run(&mut g, 1.6);
            assert_eq!(g.stage, Stage::Off);
            assert_eq!(g.events, [Event::Emerge]);
        }
    }

    #[test]
    fn trocar_de_arranjo_some_sem_chamar_as_constelacoes() {
        let mut g = galaxy(63);
        g.fade(false);
        assert_eq!(g.veil(), 1.0, "some a partir do que estava na tela");
        run(&mut g, 0.5);
        assert_eq!((g.stage, g.veil()), (Stage::Off, 0.0));
        assert!(g.events.is_empty());
        // Com "Reduzir movimento", troca direta.
        let mut g = galaxy(63);
        g.fade(true);
        assert_eq!(g.stage, Stage::Off);
    }

    #[test]
    fn setas_andam_por_peso_e_pelo_braco() {
        let mut g = galaxy(63);
        let id = |g: &Fib, k: usize| g.orbs[k].m.id;
        assert_eq!(g.step(id(&g, 0), 1, 0), Some(id(&g, 1)));
        assert_eq!(g.step(id(&g, 0), -1, 0), Some(id(&g, 62)), "dá a volta");
        let crew: Vec<usize> = g.crew(2).collect();
        assert_eq!(g.step(id(&g, crew[0]), 0, 1), Some(id(&g, crew[1])), "a próxima do mesmo braço");
        assert_eq!(g.step(id(&g, crew[0]), 0, -1), Some(id(&g, crew[crew.len() - 1])), "do centro à ponta");
        // Quem está no buraco negro não conta.
        g.swallow(1);
        assert_eq!(g.step(id(&g, 0), 1, 0), Some(id(&g, 2)));
        assert_eq!(g.step(id(&g, 1), 1, 0), None);
    }

    #[test]
    fn o_zoom_tem_chao_e_teto() {
        let mut g = galaxy(63);
        let c = g.cam.center;
        g.zoom_at(100.0, Some(c));
        assert!((g.zoom_target() - MAX_ZOOM_VOID).abs() < 0.01, "sem ninguém, para antes do sistema");
        g.settle();
        g.set_focus(Some(g.orbs[5].m.id));
        assert!((g.zoom_target() - FOCUS_ZOOM).abs() < 0.01, "escolher aproxima um pouco");
        g.zoom_at(100.0, None);
        assert!((g.zoom_target() - MAX_ZOOM).abs() < 0.1, "com alguém, vai até a ficha");
        // A estrela fica no meio do quadro no zoom do sistema, com ou sem movimento.
        let at = |g: &Fib| g.view().at(g.orbs[5].p, 0.0).0.distance(g.cam.center);
        // Mesmo num zoom de uma vez só, com a câmera ainda dando a volta, não sai da tela.
        run(&mut g, 0.5);
        let d = g.view().at(g.orbs[5].p, 0.0).0 - g.cam.center;
        assert!(d.x.abs() < g.cam.half.x && d.y.abs() < g.cam.half.y, "{d:?}");
        run(&mut g, 1.0);
        assert!(at(&g) < 6.0, "{}", at(&g));
        run(&mut g, 3.0);
        assert!(at(&g) < 1.0, "{}", at(&g));
        g.still_frame();
        assert!(at(&g) < 1.0, "{}", at(&g));
        // De volta ao quadro inteiro, a galáxia não foge da tela no caminho.
        g.set_focus(None);
        assert!((g.zoom_target() - 1.0).abs() < 0.01);
        for _ in 0..30 {
            run(&mut g, 0.1);
            let off = (g.view().c - g.cam.center).length() / g.zoom();
            assert!(off < 460.0, "{off} com zoom {}", g.zoom());
        }
        assert!(g.cam.base == Vec2::ZERO && vec2(g.cam.x.x, g.cam.y.x).length() < 5.0);
    }

    #[test]
    fn a_camera_mostra_tudo_e_ida_e_volta_batem() {
        let mut g = galaxy(63);
        let area = Rect::from_min_size(pos2(60.0, 70.0), vec2(1300.0, 760.0));
        for tilt in [0.0, 0.3, REST, 1.2] {
            g.cam.tilt.set(tilt);
            let v = g.view();
            for k in 0..64 {
                let q = polar(k as f32 / 64.0 * TAU, R1);
                assert!(area.contains(v.at(q, 0.0).0), "corta o anel de fora com {tilt} rad");
                assert!((v.plane(v.at(q, 0.0).0) - q).length() < 0.5);
            }
        }
        // De carona, a estrela fica parada na tela enquanto a galáxia gira.
        g.settle();
        g.set_focus(Some(g.orbs[12].m.id));
        run(&mut g, 6.0);
        let seen = |g: &Fib| g.view().at(g.orbs[12].p, 0.0).0;
        let a = seen(&g);
        run(&mut g, 5.0);
        assert!(a.distance(seen(&g)) < 6.0, "{a:?} → {:?}", seen(&g));
    }
}
