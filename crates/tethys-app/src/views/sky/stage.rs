//! O que os arranjos Tempo, Elementos e Convocações têm em comum: cada um dá a cada estrela um lugar
//! ([`Spot`]), e a troca de arranjo é uma viagem ([`Look::between`]): o rosto se apaga, a estrela
//! atravessa o céu como luz, com um rastro curto, e vira rosto de novo ao chegar.

use super::*;

/// O lugar de uma estrela num arranjo.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    /// 0–1 no quadro das estrelas.
    pub u: Pos2,
    /// Raio do rosto, com a câmera em 100%.
    pub r: f32,
    /// Quanto do rosto aparece (0 = só a luz) e a força da estrela inteira.
    pub face: f32,
    pub a: f32,
    /// Quanto do nome aparece, embaixo do rosto.
    pub name: f32,
}

impl Default for Spot {
    fn default() -> Self {
        Self { u: pos2(0.5, 0.5), r: 12.0, face: 0.0, a: 0.0, name: 0.0 }
    }
}

/// Como uma estrela estava à vista num quadro: rosto, raio dele e força.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub face: f32,
    pub r: f32,
    pub a: f32,
}

impl Look {
    /// No meio da viagem (`k` = 0–1) é luz: o rosto de antes some no começo, o novo só abre no fim.
    pub fn between(from: Look, to: Look, k: f32) -> Look {
        let (gone, here) = (1.0 - smooth(k / 0.22), smooth((k - 0.72) / 0.28));
        Look { face: (from.face * gone).max(to.face * here), r: if k < 0.5 { from.r } else { to.r }, a: egui::lerp(from.a..=to.a, smooth(k)) }
    }
}

/// O rastro de quem está viajando: `at(k)` é o caminho, `k` onde ela está nele.
pub(super) fn trail(p: &egui::Painter, at: impl Fn(f32) -> Pos2, k: f32, color: Color32, a: f32) {
    // Comprido no meio do caminho, nada nas pontas.
    let long = 0.16 * (k * PI).sin().max(0.0);
    if long < 0.01 || a <= 0.01 {
        return;
    }
    const N: usize = 8;
    let pts: Vec<Pos2> = (0..=N).map(|j| at((k - long * j as f32 / N as f32).max(0.0))).collect();
    for (j, w) in pts.windows(2).enumerate() {
        let f = 1.0 - j as f32 / N as f32;
        p.line_segment([w[0], w[1]], Stroke::new(0.6 + 1.6 * f, with_alpha(color, 0.55 * f * f * a)));
    }
}

/// Quanto espaço, dentro do quadro das estrelas, a régua do tempo pede embaixo. No celular o quadro já
/// acaba mais alto.
pub(super) fn ruler(plot: Rect) -> f32 {
    if plot.width() < 600.0 { 44.0 } else { 96.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_viagem_e_de_luz_e_comeca_e_acaba_no_rosto() {
        let (a, b) = (Look { face: 1.0, r: 20.0, a: 1.0 }, Look { face: 1.0, r: 40.0, a: 0.5 });
        assert_eq!(Look::between(a, b, 0.0), a);
        assert_eq!(Look::between(a, b, 1.0), b);
        assert_eq!(Look::between(a, b, 0.5).face, 0.0, "no meio do caminho, só luz");
        // Sem salto: um passo pequeno muda pouco (o raio só troca com o rosto apagado).
        let mut last = a;
        for i in 1..=200 {
            let l = Look::between(a, b, i as f32 / 200.0);
            assert!((l.face - last.face).abs() < 0.05 && (l.a - last.a).abs() < 0.02);
            assert!(l.r == last.r || l.face == 0.0);
            last = l;
        }
    }
}
