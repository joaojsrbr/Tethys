//! Planetário: o céu de sinergia projetado no interior de uma esfera, com câmera em perspectiva.
//!
//! - O arranjo de sinergia (0–1 × 0–1) vira azimute (a volta inteira) e altura (8°–80° acima do
//!   horizonte). As constelações são arcos na abóbada.
//! - Arrastar gira a câmera (com inércia); a roda muda o campo de visão.
//! - Horizonte com montanhas (silhueta procedural, sempre a mesma) e os pontos cardeais.
//! - A cor do céu segue a hora local: noite, aurora, dia de cúpula e crepúsculo.
//! - Clicar numa estrela seleciona e volta ao céu plano voando até ela.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Planetarium {
    yaw: f32,
    pitch: f32,
    fov: f32,
    vel: Vec2,
    opened: f64,
}

pub(super) fn open(now: f64) -> Planetarium {
    Planetarium { yaw: 0.0, pitch: 0.42, fov: 1.35, vel: Vec2::ZERO, opened: now }
}

/// Hora local (0–24) do relógio da máquina.
fn local_hour() -> f32 {
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new_0();
        d.get_hours() as f32 + d.get_minutes() as f32 / 60.0
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(t: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        // SAFETY: `t` é um SYSTEMTIME válido que a função só preenche.
        unsafe { GetLocalTime(&mut t) };
        t.hour as f32 + t.minute as f32 / 60.0
    }
    #[cfg(not(any(windows, target_arch = "wasm32")))]
    {
        22.0
    }
}

/// (horizonte, zênite, nome) da hora.
fn sky_colors(h: f32) -> (Color32, Color32, &'static str) {
    let c = |s: &str| theme::hex_color(s).unwrap_or(BASE);
    let keys: [(f32, Color32, Color32, &str); 6] = [
        (0.0, c("#151a33"), c("#020309"), "noite"),
        (5.5, c("#3b2a5a"), c("#070a1c"), "madrugada"),
        (6.8, c("#c9774f"), c("#0e1430"), "aurora"),
        (12.0, c("#3e5f8f"), c("#0b1735"), "dia"),
        (18.2, c("#c45a5f"), c("#110d2a"), "crepúsculo"),
        (20.0, c("#151a33"), c("#020309"), "noite"),
    ];
    let mut i = 0;
    while i + 1 < keys.len() && h >= keys[i + 1].0 {
        i += 1;
    }
    let j = (i + 1).min(keys.len() - 1);
    let span = (keys[j].0 - keys[i].0).max(0.01);
    let t = ((h - keys[i].0) / span).clamp(0.0, 1.0);
    (mix(keys[i].1, keys[j].1, t), mix(keys[i].2, keys[j].2, t), if t < 0.5 { keys[i].3 } else { keys[j].3 })
}

/// Direção na esfera (x direita, y cima, z frente) de azimute `a` e altura `alt` (rad).
fn dir(a: f32, alt: f32) -> [f32; 3] {
    [alt.cos() * a.sin(), alt.sin(), alt.cos() * a.cos()]
}

struct Cam {
    yaw: f32,
    pitch: f32,
    f: f32,
    c: Pos2,
}

impl Cam {
    /// Tela de uma direção; `None` atrás da câmera.
    fn project(&self, d: [f32; 3]) -> Option<Pos2> {
        let (sy, cy) = self.yaw.sin_cos();
        let x1 = d[0] * cy - d[2] * sy;
        let z1 = d[0] * sy + d[2] * cy;
        let (sp, cp) = self.pitch.sin_cos();
        let y2 = d[1] * cp - z1 * sp;
        let z2 = d[1] * sp + z1 * cp;
        if z2 < 0.06 {
            return None;
        }
        Some(pos2(self.c.x + x1 / z2 * self.f, self.c.y - y2 / z2 * self.f))
    }
}

fn h01(x: u32) -> f32 {
    let mut z = x.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    z ^= z >> 15;
    z = z.wrapping_mul(0x2C1B_3C6D);
    z ^= z >> 12;
    (z & 0xFFFF) as f32 / 65535.0
}

/// Altura das montanhas (rad) no azimute `a`: soma de ondas fixas.
fn ridge(a: f32) -> f32 {
    let d = PI / 180.0;
    d * (1.6 + 1.3 * (a * 3.0 + 0.4).sin().abs() + 1.1 * (a * 7.0 + 1.3).sin() * 0.5 + 0.8 * (a * 13.0 + 2.1).sin().abs() * (a * 2.0).cos().max(0.0) + 0.4 * (a * 29.0).sin())
}

/// Planetário por cima do céu. Devolve se continua aberto.
pub(super) fn show(ui: &mut egui::Ui, lib: &Library, st: &mut SkyState, pl: &mut Planetarium, area: Rect, now: f64) -> bool {
    let Some(graph) = st.graph.clone() else { return false };
    let reduced = theme::reduced(ui.ctx());
    let k = if reduced { 1.0 } else { ease_out(((now - pl.opened) as f32 / 0.8).clamp(0.0, 1.0)) };
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let resp = ui.interact(area, egui::Id::unique("sky_planetarium"), Sense::click_and_drag());

    // Câmera: arrasto gira; soltar mantém o giro e freia; a roda muda o campo de visão.
    let f_now = (area.height() * 0.5) / (pl.fov * 0.5).tan();
    if resp.dragged() {
        let d = resp.drag_delta();
        let rot = vec2(-d.x / f_now, d.y / f_now);
        pl.yaw += rot.x;
        pl.pitch = (pl.pitch + rot.y).clamp(-0.15, 1.45);
        pl.vel += (rot / dt.max(1.0 / 240.0) - pl.vel) * 0.4;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if !reduced && pl.vel.length() > 0.01 {
        pl.yaw += pl.vel.x * dt;
        pl.pitch = (pl.pitch + pl.vel.y * dt).clamp(-0.15, 1.45);
        pl.vel *= (-dt * 3.0).exp();
        ui.ctx().request_repaint();
    } else if !reduced {
        // Parado: a abóbada gira devagar, como o céu de verdade.
        pl.yaw += dt * 0.012;
        crate::motion::ambient(ui.ctx(), 33);
    }
    if resp.hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            pl.fov = (pl.fov * (1.0 - dy * 0.0016)).clamp(0.45, 2.1);
        }
    }
    let cam = Cam { yaw: pl.yaw, pitch: pl.pitch, f: (area.height() * 0.5) / (pl.fov * 0.5).tan(), c: area.center() };
    let p = ui.painter().clone();
    p.rect_filled(area, 0.0, with_alpha(Color32::BLACK, k));

    // Céu: faixas da esfera do horizonte ao zênite, na cor da hora.
    let hour = local_hour();
    let (c_hor, c_zen, phase) = sky_colors(hour);
    let az_n = 72;
    let alt_steps = [0.0f32, 0.08, 0.2, 0.4, 0.7, 1.0, 1.25, FRAC_PI_2];
    let mut dome = egui::Mesh::default();
    for ai in 0..az_n {
        let a0 = ai as f32 / az_n as f32 * TAU;
        let a1 = (ai + 1) as f32 / az_n as f32 * TAU;
        for w in alt_steps.windows(2) {
            let quad = [dir(a0, w[0]), dir(a1, w[0]), dir(a1, w[1]), dir(a0, w[1])];
            let pts: Vec<Option<Pos2>> = quad.iter().map(|d| cam.project(*d)).collect();
            if pts.iter().any(|q| q.is_none()) {
                continue;
            }
            let col = |alt: f32| with_alpha(mix(c_hor, c_zen, (alt / 1.0).clamp(0.0, 1.0).sqrt()), k);
            let b = dome.vertices.len() as u32;
            for (j, q) in pts.iter().enumerate() {
                dome.colored_vertex(q.unwrap_or_default(), col(if j < 2 { w[0] } else { w[1] }));
            }
            dome.add_triangle(b, b + 1, b + 2);
            dome.add_triangle(b, b + 2, b + 3);
        }
    }
    p.add(dome);

    // Estrelas de fundo (fixas na esfera), mais fracas de dia.
    let day = matches!(phase, "dia");
    let mut bg = egui::Mesh::default();
    for s in 0..900u32 {
        let a = h01(s) * TAU;
        let alt = (h01(s ^ 0xABCD) * 2.0 - 1.0).asin().abs();
        if let Some(q) = cam.project(dir(a, alt)) {
            if area.contains(q) {
                let tw = if reduced { 1.0 } else { 0.7 + 0.3 * ((now as f32) * (0.6 + h01(s ^ 77) * 2.0) + s as f32).sin() };
                bg.add_colored_rect(Rect::from_center_size(q, Vec2::splat(0.6 + 1.2 * h01(s ^ 5))), with_alpha(STAR, (0.15 + 0.5 * h01(s ^ 9)) * tw * k * if day { 0.4 } else { 1.0 }));
            }
        }
    }
    p.add(bg);

    // Posição de cada Resonator na abóbada.
    let place = |u: Pos2| dir(u.x * TAU, (8.0 + (1.0 - u.y) * 72.0) * PI / 180.0);
    // Constelações: arcos (cada traço subdividido para seguir a curva da esfera).
    let gpu = crate::gpu::ready();
    let mut glows: Vec<crate::gpu::Glow> = vec![];
    for (g, bones) in graph.bones.iter().enumerate() {
        let col = CONSTELLATION[g % CONSTELLATION.len()];
        for (a, b, s) in bones {
            let (Some(ua), Some(ub)) = (graph.pos.get(a), graph.pos.get(b)) else { continue };
            // Interpola no plano do arranjo (pelo caminho curto no azimute) e projeta.
            let mut du = ub.x - ua.x;
            if du > 0.5 {
                du -= 1.0;
            } else if du < -0.5 {
                du += 1.0;
            }
            let pts: Vec<Pos2> = (0..=10).filter_map(|j| {
                let t = j as f32 / 10.0;
                let u = pos2((ua.x + du * t).rem_euclid(1.0), ua.y + (ub.y - ua.y) * t);
                cam.project(place(u))
            }).collect();
            if pts.len() >= 2 {
                p.add(egui::Shape::line(pts, Stroke::new(0.8 + 0.8 * s, with_alpha(col, (0.25 + 0.35 * s) * k))));
            }
        }
        // Nome da constelação na estrela-guia.
        if let Some((hub, _, name)) = graph.groups.get(g) {
            if let Some(q) = graph.pos.get(hub).and_then(|u| cam.project(place(*u))) {
                if area.contains(q) {
                    p.text(q + vec2(0.0, -22.0), Align2::CENTER_BOTTOM, name.to_uppercase(), FontId::new(FS_LABEL - 2.0, theme::strong()), with_alpha(mix(col, STAR, 0.4), 0.8 * k));
                }
            }
        }
    }
    let ptr = ui.input(|i| i.pointer.hover_pos());
    let mut hover: Option<(Pos2, u32)> = None;
    for r in &lib.resonators {
        let Some(u) = graph.pos.get(&r.id) else { continue };
        let Some(q) = cam.project(place(*u)) else { continue };
        if !area.expand(20.0).contains(q) {
            continue;
        }
        let col = element_color(&element_key(lib, r));
        let central = graph.rank.get(&r.id).copied().unwrap_or(0.0);
        let rad = (if r.rarity >= 5 { 2.6 } else { 1.8 } + 2.2 * central) * (1.35 / pl.fov).sqrt();
        if gpu {
            glows.push(crate::gpu::Glow { center: q, radius: rad * 9.0, color: with_alpha(col, 0.7 * k), spikes: if r.rarity >= 5 { 0.8 } else { 0.2 } });
        } else {
            radial(&p, q, Vec2::splat(rad * 5.0), with_alpha(col, 0.3 * k));
        }
        p.circle_filled(q, rad, with_alpha(mix(col, STAR, 0.6), k));
        if ptr.is_some_and(|m| m.distance(q) < rad + 8.0) {
            hover = Some((q, r.id));
        }
        if st.sel == Some(r.id) {
            p.circle_stroke(q, rad + 7.0, Stroke::new(1.2, with_alpha(STAR, 0.8 * k)));
        }
    }
    if gpu && !glows.is_empty() {
        p.add(crate::gpu::glows(area, glows));
    }

    // Chão: montanhas do horizonte para baixo.
    let mut ground = egui::Mesh::default();
    let land = theme::hex_color("#03050b").unwrap_or(Color32::BLACK);
    let rim = mix(c_hor, land, 0.55);
    let n = 180;
    for ai in 0..n {
        let a0 = ai as f32 / n as f32 * TAU;
        let a1 = (ai + 1) as f32 / n as f32 * TAU;
        let quad = [dir(a0, ridge(a0)), dir(a1, ridge(a1)), dir(a1, -0.9), dir(a0, -0.9)];
        let pts: Vec<Option<Pos2>> = quad.iter().map(|d| cam.project(*d)).collect();
        if pts.iter().any(|q| q.is_none()) {
            continue;
        }
        let b = ground.vertices.len() as u32;
        for (j, q) in pts.iter().enumerate() {
            ground.colored_vertex(q.unwrap_or_default(), with_alpha(if j < 2 { rim } else { land }, k));
        }
        ground.add_triangle(b, b + 1, b + 2);
        ground.add_triangle(b, b + 2, b + 3);
    }
    p.add(ground);
    // Pontos cardeais no horizonte.
    for (j, name) in ["N", "L", "S", "O"].iter().enumerate() {
        let a = j as f32 * FRAC_PI_2;
        if let Some(q) = cam.project(dir(a, ridge(a) + 0.01)) {
            if area.contains(q) {
                p.text(q + vec2(0.0, 16.0), Align2::CENTER_TOP, *name, FontId::new(FS_LABEL, theme::strong()), with_alpha(FAINT, k));
            }
        }
    }

    // Rótulo da estrela sob o mouse; clique seleciona e volta ao céu plano voando até ela.
    let mut close = false;
    if let Some((q, id)) = hover {
        if let Some(r) = lib.resonator(id) {
            let g = p.layout_no_wrap(format!("{} · {}★", loc(&r.name), r.rarity), FontId::new(FS_LABEL, theme::strong()), STAR);
            let br = Rect::from_min_size(q + vec2(12.0, -g.size().y - 12.0), g.size() + vec2(14.0, 8.0));
            p.rect(br, 7.0, with_alpha(BASE, 0.92), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.9)), egui::StrokeKind::Inside);
            p.galley(br.min + vec2(7.0, 4.0), g, STAR);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                st.select(Some(id), now);
                st.fly = Some(id);
                close = true;
            }
        }
    }

    // Rótulo e saída.
    let hh = hour.floor() as u32;
    let mm = ((hour - hh as f32) * 60.0).floor() as u32;
    p.text(pos2(area.left() + 32.0, area.top() + 32.0), Align2::LEFT_CENTER, format!("PLANETÁRIO · {hh:02}:{mm:02} · {phase}"), FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(mix(FAINT, STAR, 0.3), k));
    p.text(pos2(area.left() + 32.0, area.top() + 52.0), Align2::LEFT_CENTER, "arraste para olhar em volta · roda aproxima · clique numa estrela para ir até ela", FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, k));
    let b = Rect::from_center_size(pos2(area.right() - 40.0, area.top() + 40.0), Vec2::splat(30.0));
    let bresp = ui.interact(b, egui::Id::unique("sky_planetarium_close"), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(bresp.id, bresp.hovered(), crate::motion::QUICK);
    p.circle_filled(b.center(), 15.0, with_alpha(STAR, 0.06 + 0.1 * hov));
    p.text(b.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(14.0), mix(MUTED, STAR, hov));
    if bresp.on_hover_text("Voltar ao céu plano (Esc)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if k < 1.0 {
        ui.ctx().request_repaint();
    }
    !close
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frente_no_centro_e_atras_some() {
        let cam = Cam { yaw: 0.0, pitch: 0.0, f: 100.0, c: pos2(0.0, 0.0) };
        let q = cam.project(dir(0.0, 0.0)).unwrap();
        assert!(q.x.abs() < 1e-3 && q.y.abs() < 1e-3);
        assert!(cam.project(dir(PI, 0.0)).is_none());
        // Mais alto = mais para cima na tela.
        assert!(cam.project(dir(0.0, 0.3)).unwrap().y < 0.0);
    }

    #[test]
    fn cores_da_hora() {
        assert_eq!(sky_colors(2.0).2, "noite");
        assert_eq!(sky_colors(12.5).2, "dia");
    }
}
