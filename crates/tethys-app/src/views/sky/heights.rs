//! As três alturas do Céu, num gesto só (a roda):
//!
//! - **Céu:** as constelações inteiras. Só a estrela-guia de cada uma tem rosto; as outras são luz.
//!   O mouse em cima de uma constelação acende o emblema e mostra o rosto de todos.
//! - **Constelação:** uma delas toma a tela, com os membros em retrato grande. O aro de quem está
//!   sob o mouse se abre na própria estrela (sem ninguém, o da estrela-guia).
//! - **Resonator:** a pessoa no meio e o sistema dela em volta (ver `system`).
//!
//! O que se vê sai do zoom, e não de um relógio: rolar devagar forma devagar, e voltar desfaz. A
//! câmera faz parte da composição: chegando perto, a constelação vai para o meio do quadro; na volta,
//! o céu inteiro se enquadra de novo.

use super::*;

/// Quanto o céu inteiro precisa crescer para a constelação começar a tomar a cena.
const START: f32 = 1.12;
/// Raio da constelação em cena, em fração do menor lado do quadro.
const FILL: f32 = 0.37;
/// O zoom que põe uma constelação em cena fica entre estes dois: bem mais perto que o céu inteiro
/// (vezes o zoom dele) e longe de onde o sistema começa.
const LEAST: f32 = 1.7;
const MOST: f32 = 5.2;
/// Quanto o mouse fica em alguém antes de a figura trocar (s): atravessar a constelação não troca.
const DWELL: f32 = 0.16;
/// Acender ou apagar a constelação sob o mouse (s).
const GLOW: f32 = 0.18;
/// Formar o emblema em poeira, da estrela-guia até o desenho (s).
const FORM: f32 = 0.5;
/// Quanto um toque numa constelação espera para ver se vira toque duplo (s).
const TAP: f64 = 0.28;
/// Passos da roda mais perto que isto um do outro são a mesma rolada (s).
const STROKE: f64 = 0.35;

/// Onde uma constelação está na tela: o meio e o raio que cabe todas as estrelas e o emblema.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Disc {
    pub at: Pos2,
    pub r: f32,
}

/// A câmera de um quadro: meio do quadro, zoom e deslocamento.
#[derive(Clone, Copy)]
pub(super) struct Cam {
    pub c0: Pos2,
    pub zoom: f32,
    pub pan: Vec2,
}

#[derive(Clone, Default)]
pub(super) struct Heights {
    /// A constelação da vez e o quanto a cena é de uma constelação (0–1).
    pub g: Option<usize>,
    pub w: f32,
    /// Quanto cada uma está em cena: ao passar de uma a outra, a de antes sai enquanto a nova entra.
    on: Vec<f32>,
    /// Meio dela no céu (pontos, sem a câmera) e o zoom que a enquadra.
    mid: Vec2,
    full: f32,
    /// A câmera do céu inteiro.
    home: Option<(f32, Vec2)>,
    /// De quem é o aro aberto, e quem está esperando a vez (há quanto tempo).
    pub who: Option<u32>,
    wait: Option<(u32, f32)>,
    /// Quanto cada constelação está acesa pelo mouse, e quanto a poeira já formou o emblema (0–1).
    lit: Vec<f32>,
    form: Vec<f32>,
    /// Ir para esta constelação no próximo quadro; e a câmera está a caminho dela.
    pub go: Option<usize>,
    going: bool,
    /// Meio dos membros da que está em cena no quadro anterior (pontos do céu): ela gira com o céu, e
    /// a câmera vai junto.
    rest: Option<(usize, Vec2)>,
    /// Toque no vazio de uma constelação, esperando para ver se é duplo.
    tap: Option<(usize, f64)>,
    /// Quem estava sob o mouse quando a roda começou no Céu, e o último passo dela: numa rolada só, é
    /// nessa pessoa que ela chega, mesmo que a constelação a tire de baixo do mouse no caminho.
    dive: Option<(u32, f64)>,
    /// O mouse está no aro de alguém, ou a rolada mira alguém: a constelação dessa pessoa (ou nenhuma, se
    /// ela não é de uma), e não a que estiver mais perto do mouse.
    pub held: Option<Option<usize>>,
    /// O Céu está com as constelações (nos outros arranjos a câmera é livre), e algo ainda muda.
    awake: bool,
    changing: bool,
}

/// Quanto a constelação tomou a cena neste zoom, em escala logarítmica (cada passo da roda conta
/// igual).
fn weight(zoom: f32, home: f32, full: f32) -> f32 {
    let from = (home * START).ln();
    smooth((zoom.ln() - from) / (full.ln() - from).max(0.05))
}

/// O deslocamento da câmera no caminho até (`z`, `end`), quando o zoom foi de `z0` a `z1`: chega lá
/// junto com o zoom, a passos proporcionais.
fn toward(free: Vec2, end: Vec2, z0: f32, z1: f32, z: f32) -> Vec2 {
    let t = ((z1 / z0).ln() / (z / z0).ln()).clamp(0.0, 1.0);
    free + (end - free) * t
}

/// Raio da constelação em cena num quadro de menor lado `side`: no celular ela usa quase tudo.
fn fill(side: f32) -> f32 {
    side * egui::lerp(0.45..=FILL, ((side - 400.0) / 260.0).clamp(0.0, 1.0))
}

/// Meia largura do nome de cada um, com `n` pessoas em cena num quadro deste tamanho: a célula que
/// cabe a cada um, até a largura de um nome comum.
pub(super) fn cell(n: usize, frame: Vec2) -> f32 {
    (0.42 * (frame.x.max(1.0) * frame.y.max(1.0) / n.max(1) as f32).sqrt()).clamp(26.0, 46.0)
}

/// Raio do retrato de um membro na constelação em cena: quantos são e o raio dela (px).
pub(super) fn portrait(n: usize, disc: f32) -> f32 {
    (disc * (0.30 / n.max(1) as f32).sqrt()).clamp(19.0, 46.0)
}

impl Heights {
    /// O céu inteiro foi enquadrado assim: é para cá que se volta ao afastar.
    pub fn frame(&mut self, zoom: f32, pan: Vec2) {
        self.home = Some((zoom, pan));
    }
    /// Outra biblioteca, outro arranjo: nada do que estava em cena vale (o pedido de ir a uma
    /// constelação espera elas aparecerem).
    pub fn clear(&mut self) {
        *self = Self { home: self.home, go: self.go, ..Default::default() };
    }

    /// Para onde a câmera vai quando o zoom passa de `z0` a `z1` com o mouse em `q` (a partir do meio
    /// do quadro): em volta do mouse, trazendo para o meio o que vai ficar em cena.
    pub fn aim(&self, z0: f32, z1: f32, pan: Vec2, q: Vec2) -> Vec2 {
        let free = q - (q - pan) * (z1 / z0);
        let scene = self.g.is_some();
        match self.home.filter(|_| self.awake) {
            None => free,
            _ if z1 > z0 && scene && z0 < self.full * 0.999 => toward(free, -self.mid * z1, z0, z1, self.full),
            _ if z1 < z0 && scene && z0 > self.full * 1.001 => toward(free, -self.mid * z1, z0, z1, self.full),
            Some((z, pan)) if z1 < z0 && z0 > z * 1.001 => toward(free, pan, z0, z1, z),
            _ => free,
        }
    }

    /// Um quadro: qual constelação está em cena, e quanto. `sel` = a de quem está selecionado;
    /// `still` = a câmera parou.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, discs: &[Option<Disc>], cam: Cam, side: f32, ptr: Option<Pos2>, sel: Option<usize>, still: bool, dt: f32, reduced: bool) {
        let Some((home, _)) = self.home.filter(|_| !discs.is_empty()) else {
            self.clear();
            return;
        };
        let before = self.sum();
        self.awake = true;
        self.lit.resize(discs.len(), 0.0);
        self.form.resize(discs.len(), 0.0);
        let disc = |g: usize| discs.get(g).copied().flatten();
        let gap = |g: usize, q: Pos2| disc(g).map_or(f32::INFINITY, |d| d.at.distance(q) - d.r);
        let near = |q: Pos2| (0..discs.len()).min_by(|a, b| gap(*a, q).total_cmp(&gap(*b, q))).filter(|g| gap(*g, q).is_finite());
        let full = |g: usize| disc(g).map_or(self.full, |d| (cam.zoom * fill(side) / d.r.max(1.0)).clamp(home * LEAST, (home * LEAST).max(MOST)));
        self.g = self.g.filter(|g| disc(*g).is_some());
        self.going &= !still && self.g.is_some();
        let pick = if self.going {
            self.g
        } else if let Some(own) = self.held.filter(|_| self.w <= 0.0) {
            own.filter(|g| disc(*g).is_some())
        } else if self.w <= 0.0 {
            // Longe: a que está debaixo do mouse, ou bem perto dele.
            match ptr {
                Some(q) => near(q).filter(|g| gap(*g, q) < 36.0f32.max(disc(*g).map_or(0.0, |d| d.r * 0.3))),
                // Sem mouse (toque, teclas): a de quem está em foco, ou a que está no meio do quadro.
                None => sel.filter(|g| disc(*g).is_some()).or(near(cam.c0).filter(|g| gap(*g, cam.c0) < 36.0)),
            }
        } else if still {
            // Em cena: só troca quando se vai até outra (arrastando, ou escolhendo alguém dela).
            let there = near(cam.c0).filter(|_| self.g.is_none_or(|g| gap(g, cam.c0) > 0.0));
            there.or(self.g)
        } else {
            self.g
        };
        if pick != self.g || (self.w <= 0.0 && !self.going) {
            if let Some(g) = pick {
                self.full = full(g);
            }
            if pick != self.g {
                (self.g, self.who, self.wait) = (pick, None, None);
            }
        }
        if let Some(d) = self.g.and_then(disc) {
            self.mid = (d.at - cam.c0 - cam.pan) / cam.zoom;
        }
        let to = if self.g.is_some() { weight(cam.zoom, home, self.full) } else { 0.0 };
        // Suave: a roda anda aos saltos, e chegar perto de outra constelação muda o alvo de uma vez.
        let ease = |v: &mut f32, to: f32, rate: f32| {
            *v += (to - *v) * if reduced { 1.0 } else { 1.0 - (-dt * rate).exp() };
            if (*v - to).abs() < 0.004 {
                *v = to;
            }
        };
        ease(&mut self.w, to, 16.0);
        self.on.resize(discs.len(), 0.0);
        for (g, v) in self.on.iter_mut().enumerate() {
            let to = if self.g == Some(g) { self.w } else { 0.0 };
            // Sozinha, ela é a própria cena; na troca, vem atrás.
            ease(v, to, if (to - *v).abs() < 0.2 { 60.0 } else { 9.0 });
        }
        let over = ptr.filter(|_| self.w < 0.5).and_then(|q| near(q).filter(|g| gap(*g, q) <= 6.0));
        for (g, k) in self.lit.iter_mut().enumerate() {
            let to = f32::from(over == Some(g));
            let step = if reduced { 1.0 } else { dt / GLOW };
            *k += (to - *k).clamp(-step, step);
        }
        for g in 0..self.form.len() {
            let to = self.lit[g].max(self.scene(g));
            let step = if reduced { 1.0 } else { dt / FORM };
            self.form[g] += (to - self.form[g]).clamp(-step * 1.6, step);
        }
        if self.w <= 0.0 {
            (self.who, self.wait) = (None, None);
        }
        self.changing = self.sum() != before;
    }

    /// Ainda há algo a caminho (acendendo, ou a espera de alguém): pede outro quadro.
    pub fn busy(&self) -> bool {
        self.wait.is_some() || self.tap.is_some() || self.changing
    }
    /// A soma do que se acende e se apaga: igual em dois quadros, nada está mudando.
    fn sum(&self) -> f32 {
        self.w + self.on.iter().chain(&self.lit).chain(&self.form).sum::<f32>()
    }

    /// O céu gira e o quadro muda de tamanho, e a constelação em cena vai com eles: quanto a câmera
    /// anda (em pontos do céu) para ela ficar onde está na tela. `at` = meio dos membros dela em
    /// repouso, sem o puxão da mão.
    pub fn drift(&mut self, at: Option<Vec2>) -> Vec2 {
        let now = self.g.filter(|_| self.w > 0.0).zip(at);
        let was = std::mem::replace(&mut self.rest, now);
        match (was, now) {
            // Menos que isso é arredondamento, e a câmera nunca pararia.
            (Some((g0, a)), Some((g1, b))) if g0 == g1 && (b - a).length() > 2e-3 => (b - a) * self.w,
            _ => Vec2::ZERO,
        }
    }

    /// A viagem até uma constelação acaba aqui: a câmera vai para outro lugar.
    pub fn halt(&mut self) {
        (self.go, self.going) = (None, false);
    }

    /// Quanto a cena será da constelação quando a câmera chegar ao zoom `z`: de volta ao céu inteiro, o
    /// alvo dela não segue mais ninguém.
    pub fn bound(&self, z: f32) -> f32 {
        self.home.filter(|_| self.g.is_some()).map_or(0.0, |(home, _)| weight(z, home, self.full))
    }

    /// A caminho de uma constelação, o alvo da câmera segue onde ela está agora.
    pub fn chase(&self) -> Option<Vec2> {
        self.going.then_some(-self.mid * self.full)
    }

    /// Quanto o limite do arrasto se abre, para uma constelação da borda chegar ao meio do quadro.
    pub fn slack(&self) -> f32 {
        if self.going { 1.0 } else { (self.w * 2.0).min(1.0) }
    }

    /// Põe a constelação `g` em cena: a câmera (zoom e deslocamento) que a enquadra.
    pub fn enter(&mut self, g: usize, disc: Disc, cam: Cam, side: f32) -> (f32, Vec2) {
        let home = self.home.map_or(1.0, |h| h.0);
        if self.g != Some(g) {
            (self.g, self.who, self.wait) = (Some(g), None, None);
        }
        self.going = true;
        self.full = (cam.zoom * fill(side) / disc.r.max(1.0)).clamp(home * LEAST, (home * LEAST).max(MOST));
        self.mid = (disc.at - cam.c0 - cam.pan) / cam.zoom;
        (self.full, -self.mid * self.full)
    }

    /// Quem está sob o mouse na constelação em cena. A figura troca depois de um instante em cima;
    /// sem ninguém, fica quem estava (no começo, a estrela-guia).
    pub fn point(&mut self, over: Option<u32>, guide: Option<u32>, dt: f32) {
        if self.w <= 0.0 {
            return;
        }
        if self.who.is_none() {
            self.who = guide;
        }
        self.wait = over.filter(|o| self.who != Some(*o)).map(|o| (o, self.wait.filter(|w| w.0 == o).map_or(0.0, |w| w.1 + dt)));
        if let Some((o, _)) = self.wait.filter(|w| w.1 >= DWELL) {
            (self.who, self.wait) = (Some(o), None);
        }
    }

    /// A constelação sob o mouse no Céu (acesa).
    pub fn lit(&self, g: usize) -> f32 {
        self.lit.get(g).copied().unwrap_or(0.0)
    }
    /// Quanto o emblema dela já é poeira (0–1).
    pub fn emblem(&self, g: usize) -> f32 {
        self.form.get(g).copied().unwrap_or(0.0)
    }
    /// Quanto uma estrela mostra o rosto: a guia, sempre; as outras, com a constelação acesa ou em cena.
    pub fn face(&self, g: Option<usize>, guide: bool) -> f32 {
        let Some(g) = g else { return 0.0 };
        self.lit(g).max(self.scene(g)).max(f32::from(guide))
    }
    /// Quanto a constelação `g` está em cena.
    pub fn scene(&self, g: usize) -> f32 {
        self.on.get(g).copied().unwrap_or(0.0)
    }
    /// Quanto o resto do céu recua por causa da que está em cena.
    pub fn hush(&self, g: Option<usize>) -> f32 {
        (self.w - g.map_or(0.0, |g| self.scene(g))).max(0.0)
    }
    /// Quanto a figura ao lado se forma: acompanha a roda, da metade do caminho em diante.
    pub fn dust(&self) -> f32 {
        ((self.w - 0.25) / 0.75).clamp(0.0, 1.0)
    }

    /// Um passo da roda para perto, com `over` sob o mouse. No Céu, a mira é quem está ali; depois, a
    /// mesma até a roda parar por um instante (aí quem está em cena é a constelação, e vale quem está
    /// debaixo do mouse agora). `ring` = de quem é o aro sob o mouse: esse vale sempre.
    pub fn plunge(&mut self, ring: Option<u32>, over: Option<u32>, now: f64) {
        self.dive = match self.dive.filter(|d| now - d.1 < STROKE) {
            Some((id, _)) => Some((id, now)),
            None => ring.or(over.filter(|_| self.w < 0.1)).map(|id| (id, now)),
        };
    }
    /// A mira da rolada em andamento (dura até a câmera alcançar a roda).
    pub fn mark(&self, now: f64) -> Option<u32> {
        self.dive.filter(|d| now - d.1 < STROKE * 2.0).map(|d| d.0)
    }

    /// Toque no vazio de uma constelação: vai até ela, se não for o primeiro de dois.
    pub fn touch(&mut self, g: Option<usize>, now: f64) {
        self.tap = g.map(|g| (g, now));
    }
    pub fn untouch(&mut self) {
        self.tap = None;
    }
    pub fn tick(&mut self, now: f64) {
        if let Some((g, _)) = self.tap.filter(|t| now - t.1 > TAP) {
            (self.go, self.tap) = (Some(g), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: f32 = 1.1;

    /// Três constelações num céu de 1000×700, sem câmera.
    fn sky(cam: Cam) -> Vec<Option<Disc>> {
        [(vec2(-300.0, -120.0), 90.0), (vec2(60.0, 80.0), 120.0), (vec2(340.0, -40.0), 40.0)].iter().map(|(u, r)| Some(Disc { at: cam.c0 + *u * cam.zoom + cam.pan, r: r * cam.zoom })).collect()
    }
    fn cam(zoom: f32, pan: Vec2) -> Cam {
        Cam { c0: pos2(500.0, 350.0), zoom, pan }
    }
    /// Rola a roda em cima de `at` (no céu, sem câmera), passo a passo, sem a suavização da câmera.
    fn roll(h: &mut Heights, c: &mut Cam, q: Pos2, steps: usize, f: f32) {
        for _ in 0..steps {
            h.step(&sky(*c), *c, 700.0, Some(q), None, false, 0.05, false);
            let z1 = c.zoom * f;
            c.pan = h.aim(c.zoom, z1, c.pan, q - c.c0);
            c.zoom = z1;
        }
        for _ in 0..40 {
            h.step(&sky(*c), *c, 700.0, Some(q), None, true, 0.05, false);
        }
    }
    fn ready() -> (Heights, Cam) {
        let mut h = Heights::default();
        h.frame(HOME, vec2(10.0, -6.0));
        (h, cam(HOME, vec2(10.0, -6.0)))
    }

    #[test]
    fn a_roda_traz_a_constelacao_do_mouse_para_o_meio_e_de_volta() {
        for (g, u) in [(0, vec2(-300.0, -120.0)), (1, vec2(60.0, 80.0)), (2, vec2(340.0, -40.0))] {
            let (mut h, mut c) = ready();
            // O mouse não está bem no centro dela.
            let q = c.c0 + u * c.zoom + c.pan + vec2(22.0, -14.0);
            roll(&mut h, &mut c, q, 1, 1.0);
            assert_eq!((h.g, h.w), (Some(g), 0.0));
            let steps = ((h.full / c.zoom).ln() / 1.1f32.ln()).ceil() as usize;
            roll(&mut h, &mut c, q, steps, 1.1);
            let d = sky(c)[g].unwrap();
            assert_eq!((h.g, h.w), (Some(g), 1.0));
            assert!(d.at.distance(c.c0) < 30.0, "{g}: a constelação para em {:?}", d.at - c.c0);
            assert!(d.r > 700.0 * 0.24, "{g}: ela enche a cena ({})", d.r);
            // E a volta devolve o céu como estava.
            let steps = ((c.zoom / HOME).ln() / 1.1f32.ln()).ceil() as usize;
            roll(&mut h, &mut c, q, steps, 1.0 / 1.1);
            assert!(h.w == 0.0 && (c.pan - vec2(10.0, -6.0)).length() < 8.0, "{g}: {:?}", c.pan);
        }
    }

    #[test]
    fn a_cena_segue_a_roda_e_nao_o_relogio() {
        let (mut h, c) = ready();
        let q = c.c0 + vec2(60.0, 80.0) * c.zoom + c.pan;
        h.step(&sky(c), c, 700.0, Some(q), None, true, 0.05, false);
        let half = cam((HOME * START * h.full).sqrt(), -h.mid * (HOME * START * h.full).sqrt());
        for _ in 0..200 {
            h.step(&sky(half), half, 700.0, Some(half.c0), None, true, 0.05, false);
        }
        assert!((h.w - 0.5).abs() < 0.02, "na metade do caminho ela para na metade: {}", h.w);
        assert!(h.dust() > 0.0 && h.dust() < 0.5);
        assert!(weight(HOME, HOME, 3.0) == 0.0 && weight(3.0, HOME, 3.0) == 1.0 && weight(9.0, HOME, 3.0) == 1.0);
    }

    #[test]
    fn a_camera_segue_so_a_constelacao_em_cena() {
        let mut h = Heights { g: Some(1), w: 1.0, ..Default::default() };
        assert_eq!(h.drift(Some(vec2(5.0, 5.0))), Vec2::ZERO, "a primeira vez só anota");
        assert_eq!(h.drift(Some(vec2(8.0, 4.0))), vec2(3.0, -1.0));
        h.g = Some(2);
        assert_eq!(h.drift(Some(vec2(90.0, 0.0))), Vec2::ZERO, "trocar de constelação não puxa a câmera");
        h.w = 0.0;
        assert_eq!(h.drift(Some(vec2(99.0, 0.0))), Vec2::ZERO, "no Céu ele gira sozinho");
    }

    #[test]
    fn a_figura_troca_so_depois_de_um_instante() {
        let (mut h, _) = ready();
        h.w = 1.0;
        h.point(None, Some(7), 0.016);
        assert_eq!(h.who, Some(7), "sem ninguém sob o mouse, a guia");
        h.point(Some(8), Some(7), 0.016);
        h.point(Some(9), Some(7), 0.016);
        assert_eq!(h.who, Some(7), "atravessar não troca");
        for _ in 0..12 {
            h.point(Some(9), Some(7), 0.016);
        }
        assert_eq!(h.who, Some(9));
        h.point(None, Some(7), 0.016);
        assert_eq!(h.who, Some(9), "e ela fica quando o mouse sai");
    }

    #[test]
    fn so_a_guia_tem_rosto_ate_o_mouse_chegar() {
        let (mut h, c) = ready();
        let q = c.c0 + vec2(-300.0, -120.0) * c.zoom + c.pan;
        for _ in 0..10 {
            h.step(&sky(c), c, 700.0, Some(q), None, true, 0.05, false);
        }
        assert_eq!((h.face(Some(0), false), h.face(Some(1), false), h.face(Some(1), true), h.face(None, false)), (1.0, 0.0, 1.0, 0.0));
        assert_eq!(h.hush(Some(1)), 0.0, "no Céu ninguém recua");
    }

    #[test]
    fn o_retrato_cabe_na_constelacao() {
        for n in 2..=20 {
            let r = portrait(n, 255.0);
            assert!((19.0..=46.0).contains(&r) && n as f32 * r * r < 255.0 * 255.0 * 0.45, "{n}: {r}");
        }
        assert!(portrait(18, 255.0) < portrait(5, 255.0));
    }

    #[test]
    fn a_rolada_chega_em_quem_estava_sob_o_mouse() {
        let mut h = Heights::default();
        h.plunge(None, Some(5), 1.0);
        h.w = 1.0;
        h.plunge(None, Some(8), 1.1);
        assert_eq!(h.mark(1.2), Some(5), "numa rolada só, a mira é a do começo");
        // Parou na constelação e rolou de novo: vale quem está ali agora.
        h.plunge(None, Some(8), 2.0);
        assert_eq!(h.mark(2.0), None);
        // No aro de alguém, é nessa pessoa, de qualquer altura.
        h.plunge(Some(3), Some(8), 3.0);
        assert_eq!(h.mark(3.1), Some(3));
    }

    #[test]
    fn com_o_mouse_no_aro_de_alguem_a_cena_e_a_dela() {
        let (mut h, c) = ready();
        let q = c.c0 + vec2(-300.0, -120.0) * c.zoom + c.pan;
        for (held, want) in [(None, Some(0)), (Some(Some(1)), Some(1)), (Some(None), None)] {
            h.held = held;
            h.step(&sky(c), c, 700.0, Some(q), None, true, 0.05, false);
            assert_eq!(h.g, want);
        }
    }

    #[test]
    fn um_toque_vai_ate_ela_e_dois_nao() {
        let mut h = Heights::default();
        h.touch(Some(2), 1.0);
        h.tick(1.1);
        assert_eq!(h.go, None);
        h.untouch();
        h.tick(2.0);
        assert_eq!(h.go, None);
        h.touch(Some(2), 3.0);
        h.tick(3.4);
        assert_eq!(h.go, Some(2));
    }
}
