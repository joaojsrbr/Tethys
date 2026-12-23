//! Céu em profundidade: a altura de cada estrela é um dado, e o céu pode ser inclinado para ver.
//!
//! - **Altura (z, 0–1):** quantos guias com time citam o Resonator (`TeamRec.guides`, raiz da
//!   fração do maior, para os do meio não sumirem). Sem guias na biblioteca (web sem Kuro, sync
//!   antigo), a raridade: 5★ no alto, 4★ embaixo. A legenda diz qual das duas vale.
//! - **Constelação inteira na mesma altura** (média dos membros): a forma nunca rasga.
//! - **Inclinar:** arrastar com o botão direito, para cima ou para baixo, gira o plano do céu
//!   (até 55°). Inclinado, quem pesa mais sobe do chão, com uma haste fina até o plano, e a
//!   perspectiva diminui o que está longe. Clique direito sem arrastar nivela.
//! - **Paralaxe:** durante o arrasto e a inércia, o que está no alto anda um pouco mais que o
//!   que está embaixo; parado, tudo assenta no lugar (hit-test e foco exatos).
//! - **Convocações e Linha do tempo:** sem inclinação nem paralaxe. Lá a posição é a data, e o
//!   eixo desenhado precisa bater com as estrelas.
//! - **Reduzir movimento:** sem paralaxe; a inclinação troca sem animar.

use egui::{vec2, Pos2, Vec2};

/// Inclinação máxima do plano (rad).
pub const MAX_TILT: f32 = 0.96;

/// Estado da câmera em profundidade (dentro do `SkyState`).
#[derive(Clone, Copy, Default, Debug)]
pub struct Depth {
    /// Inclinação atual e alvo (rad, 0 = de cima).
    pub tilt: f32,
    pub tilt_t: f32,
    /// Deslocamento de paralaxe (px), segue a velocidade da câmera e volta a zero.
    pub par: Vec2,
    /// Pan do quadro anterior (para a velocidade).
    pub last_pan: Vec2,
}

impl Depth {
    /// Avança um quadro: inclinação suave até o alvo e paralaxe pela velocidade do pan.
    pub fn step(&mut self, pan: Vec2, dt: f32, reduced: bool) -> bool {
        let v = pan - self.last_pan;
        self.last_pan = pan;
        if reduced {
            self.tilt = self.tilt_t;
            self.par = Vec2::ZERO;
            return false;
        }
        let a = 1.0 - (-dt * 9.0).exp();
        self.tilt += (self.tilt_t - self.tilt) * a;
        if (self.tilt - self.tilt_t).abs() < 0.001 {
            self.tilt = self.tilt_t;
        }
        // Mola: a velocidade empurra, o atrito traz de volta. Limitado para não descolar.
        let target = (v * 5.0).clamp(Vec2::splat(-40.0), Vec2::splat(40.0));
        self.par += (target - self.par) * (1.0 - (-dt * 7.0).exp());
        if self.par.length() < 0.05 && v.length() < 0.01 {
            self.par = Vec2::ZERO;
        }
        self.tilt != self.tilt_t || self.par != Vec2::ZERO
    }
}

/// z (0–1) de cada estrela: guias com time (raiz da fração do maior) ou, sem guias, a raridade.
/// Devolve também se veio dos guias.
pub fn heights(guides: &[(u32, u32, u8)]) -> (Vec<f32>, bool) {
    let max = guides.iter().map(|g| g.1).max().unwrap_or(0);
    if max == 0 {
        return (guides.iter().map(|g| if g.2 >= 5 { 1.0 } else { 0.35 }).collect(), false);
    }
    (guides.iter().map(|g| (g.1 as f32 / max as f32).sqrt()).collect(), true)
}

/// Projeta um ponto da tela no plano inclinado em volta de `c`, com a altura `h` (px) acima do
/// plano. Devolve o ponto e a escala da perspectiva (1 = sem mudança). Sem inclinação, é a
/// identidade: a altura só aparece quando o plano gira.
pub fn project(p: Pos2, h: f32, c: Pos2, tilt: f32, focal: f32) -> (Pos2, f32) {
    if tilt.abs() < 1e-4 {
        return (p, 1.0);
    }
    let d = p - c;
    let (s, co) = tilt.sin_cos();
    // O alto da tela recua (y < 0 fica mais longe), como uma mesa vista de pé.
    let depth = -d.y * s;
    let k = focal / (focal + depth).max(focal * 0.25);
    let y = d.y * co - h * s;
    (c + vec2(d.x * k, y * k), k)
}

/// O ponto do plano (altura 0) embaixo da estrela: o pé da haste.
pub fn foot(p: Pos2, c: Pos2, tilt: f32, focal: f32) -> Pos2 {
    project(p, 0.0, c, tilt, focal).0
}

/// O inverso de [`project`]: que ponto do plano, à altura `h`, aparece em `q` na tela.
pub fn unproject(q: Pos2, h: f32, c: Pos2, tilt: f32, focal: f32) -> Pos2 {
    if tilt.abs() < 1e-4 {
        return q;
    }
    let d = q - c;
    let (s, co) = tilt.sin_cos();
    let y = focal * (d.y + h * s) / (focal * co + d.y * s).max(focal * 0.05);
    c + vec2(d.x * (focal - y * s) / focal, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn altura_vem_dos_guias_ou_da_raridade() {
        let (z, by_guides) = heights(&[(1, 100, 5), (2, 25, 4), (3, 0, 5)]);
        assert!(by_guides);
        assert_eq!(z, vec![1.0, 0.5, 0.0]);
        let (z, by_guides) = heights(&[(1, 0, 5), (2, 0, 4)]);
        assert!(!by_guides);
        assert_eq!(z, vec![1.0, 0.35]);
    }

    #[test]
    fn sem_inclinacao_nada_muda() {
        let c = pos2(500.0, 400.0);
        let p = pos2(320.0, 150.0);
        assert_eq!(project(p, 80.0, c, 0.0, 900.0), (p, 1.0));
    }

    #[test]
    fn inclinado_o_alto_recua_e_a_altura_sobe() {
        let c = pos2(500.0, 400.0);
        let (top, k_top) = project(pos2(500.0, 100.0), 0.0, c, 0.6, 900.0);
        let (bottom, k_bottom) = project(pos2(500.0, 700.0), 0.0, c, 0.6, 900.0);
        assert!(k_top < 1.0 && k_bottom > 1.0, "longe menor, perto maior");
        assert!(top.y > 100.0 && bottom.y - top.y < 600.0, "o plano achata");
        let (lifted, _) = project(pos2(500.0, 400.0), 60.0, c, 0.6, 900.0);
        assert!(lifted.y < 400.0, "quem tem altura sobe");
        assert_eq!(foot(pos2(500.0, 400.0), c, 0.6, 900.0), c);
    }

    #[test]
    fn da_tela_de_volta_ao_plano() {
        let c = pos2(500.0, 400.0);
        for q in [pos2(500.0, 400.0), pos2(120.0, 90.0), pos2(880.0, 700.0)] {
            for (h, tilt) in [(0.0, 0.0), (0.0, 0.7), (60.0, MAX_TILT)] {
                let back = unproject(project(q, h, c, tilt, 900.0).0, h, c, tilt, 900.0);
                assert!(back.distance(q) < 0.05, "{q:?} virou {back:?}");
            }
        }
    }

    #[test]
    fn paralaxe_assenta_parado() {
        let mut d = Depth::default();
        d.step(vec2(0.0, 0.0), 1.0 / 60.0, false);
        d.step(vec2(30.0, 0.0), 1.0 / 60.0, false);
        assert!(d.par.x > 0.0, "o arrasto empurra");
        for _ in 0..240 {
            d.step(vec2(30.0, 0.0), 1.0 / 60.0, false);
        }
        assert_eq!(d.par, Vec2::ZERO, "parado, tudo no lugar");
        d.tilt_t = 0.5;
        d.step(vec2(30.0, 0.0), 1.0 / 60.0, true);
        assert_eq!(d.tilt, 0.5, "reduzir movimento: sem animar");
    }
}
