//! Peças de ambiente que várias telas usam: um brilho radial e um sorteio que se repete. O fundo do app é
//! liso (`theme::BASE`).

use egui::{vec2, Color32, Mesh, Painter, Pos2, Vec2};

#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
        Self(if s == 0 { 1 } else { s })
    }
    /// 0..1
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Brilho radial suave (centro colorido, borda transparente).
pub fn radial(p: &Painter, c: Pos2, r: Vec2, color: Color32) {
    if color.a() == 0 || r.x <= 0.0 || r.y <= 0.0 {
        return;
    }
    let mut m = Mesh::default();
    m.colored_vertex(c, color);
    let n = 40;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos() * r.x, a.sin() * r.y), Color32::TRANSPARENT);
    }
    for i in 1..=n as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(m);
}
