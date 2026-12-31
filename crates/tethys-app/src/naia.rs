//! A Náia de corpo presente: o modelo, o que ela faz a cada instante e o quadro que a placa desenha.
//!
//! Ela só se mexe para dizer alguma coisa: olha para o lugar de onde veio a resposta, para o campo quando a
//! pessoa escreve, para cima enquanto procura, e o astrolábio da mão gira junto com a busca. Respirar e piscar
//! é o que sobra. Com "Reduzir movimento", fica parada e só troca de expressão.
//!
//! Não há animação gravada: cada osso gira em volta do próprio lugar, em eixos do corpo (x para a esquerda
//! dela, y para cima, z para a frente).

mod glb;
mod paint;

use crate::motion::{self, SETTLE};
use crate::theme;
use egui::{Id, Pos2, Rect};
use glb::{apply, mul, Mat, Model, ONE};
use paint::{Look, Shot};
use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

static FILE: &[u8] = include_bytes!("../assets/naia/naia.glb");

/// Largura do quadro dela para cada ponto de altura.
pub const ASPECT: f32 = 0.76;

/// Só na primeira visita à Cabine.
fn model() -> Option<Arc<Model>> {
    static MODEL: OnceLock<Option<Arc<Model>>> = OnceLock::new();
    let read = || glb::read(FILE).map_err(|e| crate::gpu::log_err(&format!("Náia: {e}"))).ok().map(Arc::new);
    MODEL.get_or_init(read).clone()
}

/// Dá para desenhá-la nesta placa.
pub fn ready() -> bool {
    paint::ready() && model().is_some()
}

/// O que está acontecendo na conversa.
#[derive(Clone, Copy, Default)]
pub struct Mood {
    /// Procurando a resposta.
    pub busy: bool,
    /// A resposta está chegando.
    pub talking: bool,
    /// Deu errado por último.
    pub sorry: bool,
    /// Para onde olhar, na tela.
    pub at: Option<Pos2>,
}

/// O que ela guarda entre um quadro e outro.
#[derive(Clone, Copy)]
struct Now {
    last: f64,
    /// Relógio próprio: para quando ninguém olha.
    t: f32,
    /// Olhar, de -1 a 1, já suavizado: a cabeça vem atrás dos olhos.
    eyes: [f32; 2],
    head: [f32; 2],
    busy: f32,
    talk: f32,
    sorry: f32,
    glad: f32,
    /// Volta do astrolábio.
    turn: f32,
    was_busy: bool,
    /// Quando a última resposta terminou bem.
    pleased: f32,
}

impl Default for Now {
    fn default() -> Self {
        Now { last: 0.0, t: 0.0, eyes: [0.0; 2], head: [0.0; 2], busy: 0.0, talk: 0.0, sorry: 0.0, glad: 0.0, turn: -0.5, was_busy: false, pleased: -100.0 }
    }
}

/// Aproxima `x` de `to`, chegando a 63% em `time` segundos, igual em qualquer taxa de quadros.
fn ease(x: &mut f32, to: f32, time: f32, dt: f32) {
    *x += (to - *x) * (1.0 - (-dt / time).exp());
}

impl Now {
    fn step(&mut self, mood: Mood, look: [f32; 2], dt: f32) {
        self.t += dt;
        if self.was_busy && !mood.busy && !mood.sorry {
            self.pleased = self.t;
        }
        self.was_busy = mood.busy;
        let glad = if self.t - self.pleased < 1.6 { 1.0 } else { 0.0 };
        // Procurando, ela olha para o próprio astrolábio.
        let look = if mood.busy && !mood.talking { [-0.75, -0.55] } else { look };
        for i in 0..2 {
            ease(&mut self.eyes[i], look[i], 0.07, dt);
            ease(&mut self.head[i], look[i], 0.28, dt);
        }
        for (x, to) in [(&mut self.busy, mood.busy), (&mut self.talk, mood.talking), (&mut self.sorry, mood.sorry)] {
            ease(x, f32::from(to), 0.14, dt);
        }
        ease(&mut self.glad, glad, 0.10, dt);
        self.turn = (self.turn + dt * 2.6 * self.busy).rem_euclid(TAU);
    }

    fn face(&self, still: bool) -> Look {
        // Pisca a cada poucos segundos, às vezes duas vezes; nunca no mesmo compasso.
        let beat = |every: f32, late: f32| {
            let k = ((self.t + late).rem_euclid(every) / 0.16).min(1.0);
            (k * std::f32::consts::PI).sin().max(0.0)
        };
        let blink = if still { 0.0 } else { beat(4.3, 1.0).max(beat(11.7, 7.3)) };
        let speech = if still { 0.35 } else { 0.45 + 0.30 * (self.t * 13.0).sin() + 0.25 * (self.t * 8.3).sin() };
        Look {
            open: ((1.0 - blink) * (1.0 - self.glad) * (1.0 - 0.12 * self.sorry)).clamp(0.0, 1.0),
            glad: if blink > self.glad { 0.0 } else { self.glad },
            gaze: [(self.eyes[0] - self.head[0] * 0.45).clamp(-1.0, 1.0), (self.eyes[1] - self.head[1] * 0.45).clamp(-1.0, 1.0)],
            brow: 0.5 * self.busy + 0.4 * self.glad - 0.1 * self.sorry,
            worry: self.sorry,
            smile: 1.0 - 1.7 * self.sorry - 0.5 * self.busy * (1.0 - self.talk),
            mouth: (self.talk * speech).max(0.55 * self.glad * (1.0 - self.talk)).clamp(0.0, 1.0),
        }
    }

    /// Quanto cada osso gira agora, e quanto sai do lugar.
    fn bone(&self, name: &str, still: bool) -> ([f32; 3], [f32; 3]) {
        let t = if still { 0.6 } else { self.t };
        let wave = |every: f32, late: f32| (TAU * (t - late) / every).sin();
        let breath = wave(4.2, 0.0);
        let [x, y] = self.head;
        let none = [0.0; 3];
        match name {
            "tronco" => ([0.010 * breath - 0.02 * self.busy, x * 0.07, 0.010 * wave(8.4, 0.0)], [0.0, 0.0016 * breath, 0.0]),
            "pescoco" => ([-y * 0.10 - 0.006 * breath, x * 0.18, 0.0], none),
            "cabeca" => ([-y * 0.17 + 0.05 * self.sorry - 0.03 * self.glad, x * 0.30, -0.045 - x * 0.05 + 0.075 * self.glad - 0.05 * self.busy], none),
            // O cabelo chega depois da cabeça.
            "mechaD" | "mechaE" => ([0.012 * wave(4.2, 0.9) + (self.eyes[1] - y) * 0.05, 0.0, (self.eyes[0] - x) * 0.09 + 0.010 * wave(6.1, 0.4)], none),
            "nuca" => ([0.010 * wave(4.2, 1.1), 0.0, (self.eyes[0] - x) * 0.06], none),
            "saia" => ([0.006 * wave(5.6, 0.3), 0.0, 0.010 * wave(7.0, 0.8)], none),
            "bracoD" => ([0.0, 0.0, -0.012 * breath], none),
            "antebracoD" => ([-0.02 * breath - 0.05 * self.busy, 0.0, -0.018 * wave(4.2, 0.35)], none),
            "maoD" => ([0.0, 0.0, 0.03 * wave(4.2, 0.6)], none),
            "bracoE" => ([0.0, 0.0, 0.010 * breath], none),
            // Solto sobre a mão, no tempo dele.
            "astro" => ([0.05 * wave(6.4, 0.0), 0.12 * wave(9.0, 1.0), 0.0], [0.0, 0.007 * wave(4.8, 0.2) + 0.012 * self.busy, 0.0]),
            "regua" => ([0.0, 0.0, self.turn], none),
            _ => (none, none),
        }
    }

    fn shot(&self, m: &Model, still: bool) -> Shot {
        let mut bones: Vec<Mat> = Vec::with_capacity(m.bones.len());
        let mut front = [0.0, 0.0, 1.0];
        for b in &m.bones {
            let (turn, shift) = self.bone(&b.name, still);
            let own = around(b.at, turn, shift);
            let w = b.parent.map_or(own, |p| mul(&bones[p], &own));
            if b.name == "cabeca" {
                front = std::array::from_fn(|i| w[i][2]);
            }
            bones.push(w);
        }
        Shot { bones, look: self.face(still), front, center: [-0.105, 1.165, 0.0], far: 3.4, tall: 0.98 }
    }
}

/// Gira em volta de `at` (x, depois y, depois z) e desloca.
fn around(at: [f32; 3], [x, y, z]: [f32; 3], shift: [f32; 3]) -> Mat {
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
    let rx = [[1.0, 0.0, 0.0, 0.0], [0.0, cx, -sx, 0.0], [0.0, sx, cx, 0.0]];
    let ry = [[cy, 0.0, sy, 0.0], [0.0, 1.0, 0.0, 0.0], [-sy, 0.0, cy, 0.0]];
    let rz = [[cz, -sz, 0.0, 0.0], [sz, cz, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    let mut m = mul(&ry, &mul(&rx, &mul(&rz, &ONE)));
    let back = apply(&m, at);
    for i in 0..3 {
        m[i][3] = at[i] + shift[i] - back[i];
    }
    m
}

/// Uma vez por quadro: solta o que ela ocupa na placa quando ninguém a vê há um tempo.
pub fn gc(frame: &eframe::Frame) {
    if let Some(gl) = frame.gl() {
        paint::gc(gl);
    }
}

/// Desenha a Náia em `rect`, com os pés para fora da borda de baixo.
pub fn show(ui: &egui::Ui, rect: Rect, mood: Mood) {
    let Some(m) = model().filter(|_| paint::ready() && rect.is_positive()) else { return };
    let ctx = ui.ctx();
    let still = theme::reduced(ctx);
    let id = Id::unique("naia");
    let first = ctx.data(|d| d.get_temp::<Now>(id));
    let mut now = first.unwrap_or_default();
    let time = ctx.input(|i| i.time);
    let dt = (time - now.last) as f32;
    now.last = time;
    // O rosto fica a um quinto da altura; longe dele, ela vira por inteiro.
    let eyes = Pos2::new(rect.left() + rect.width() * 0.62, rect.top() + rect.height() * 0.22);
    let look = mood.at.map_or([0.0; 2], |p| {
        let d = (p - eyes) / rect.height();
        [(d.x * 1.3).clamp(-1.0, 1.0), (-d.y * 1.3).clamp(-1.0, 1.0)]
    });
    // De volta à tela, ela já está no lugar.
    let fresh = first.is_none() || dt > 1.0;
    now.step(mood, look, if still || fresh { 10.0 } else { dt });
    if still {
        now.turn = -0.5;
    }
    ctx.data_mut(|d| d.insert_temp(id, now));
    let alpha = ctx.animate_bool_with_time(id.with("in"), !fresh, SETTLE);
    ui.painter().add(paint::shape(rect, m.clone(), now.shot(&m, still), if still { 1.0 } else { alpha }));
    if !still {
        motion::ambient(ctx, 33);
    } else if fresh {
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O modelo que vai no app abre, cabe na placa e tem todos os ossos que se mexem.
    #[test]
    fn o_modelo_abre_com_os_ossos() {
        let m = glb::read(FILE).unwrap();
        assert!(m.bones.len() <= paint::MAX_BONES);
        for name in ["tronco", "pescoco", "cabeca", "mechaD", "mechaE", "nuca", "saia", "bracoD", "antebracoD", "maoD", "bracoE", "astro", "regua"] {
            assert!(m.bones.iter().any(|b| b.name == name), "{name}");
        }
        let n = m.vertices.len() / glb::STRIDE;
        assert!(m.indices.iter().all(|i| (*i as usize) < n));
        assert_eq!(m.parts.last().unwrap().1.end as usize, m.indices.len());
    }

    #[test]
    fn arquivo_estragado_nao_derruba() {
        assert!(glb::read(b"glTF").is_err());
        assert!(glb::read(&FILE[..FILE.len() / 2]).is_err());
    }

    /// Girar um osso não tira do lugar o ponto em que ele gira.
    #[test]
    fn o_osso_gira_no_proprio_lugar() {
        let p = apply(&around([0.1, 1.2, -0.3], [0.4, -0.7, 0.2], [0.0; 3]), [0.1, 1.2, -0.3]);
        assert!((p[0] - 0.1).abs() + (p[1] - 1.2).abs() + (p[2] + 0.3).abs() < 1e-5);
    }

    /// Com "Reduzir movimento", nada muda sozinho: a imagem é reaproveitada e a tela não gasta.
    #[test]
    fn parada_ela_nao_gasta_quadro() {
        let m = glb::read(FILE).unwrap();
        let mut now = Now::default();
        now.step(Mood::default(), [0.0; 2], 10.0);
        let a = now.shot(&m, true);
        now.step(Mood::default(), [0.0; 2], 10.0);
        assert!(a == now.shot(&m, true));
        assert!(a != now.shot(&m, false));
    }
}
