//! Ícone do app, desenhado em código (sem arquivo de imagem, nada de terceiros): o horizonte
//! da Costa Negra. Num quadrado de obsidiana, um buraco negro visto quase de lado — disco de
//! acreção inclinado (mais claro do lado que vem na nossa direção), a luz de trás dobrada num
//! arco por cima do horizonte, anel de fótons fino — e uma estrela de quatro pontas no alto,
//! caindo numa trilha em espiral: o Céu do Tethys em uma imagem. Em tamanhos pequenos (≤ 32 px)
//! somem as estrelas de fundo, os sulcos do disco e a trilha, e os traços engrossam, para o
//! desenho continuar legível na barra de tarefas.
//!
//! `tethys.exe --export-icon <pasta>` grava `tethys.ico` (16–256 px) e os PNGs.

/// Cores (RGB lineares o bastante para um ícone; sem gestão de cor).
const BG_TOP: [f32; 3] = [0x0E as f32, 0x14 as f32, 0x26 as f32];
const BG_BOTTOM: [f32; 3] = [0x03 as f32, 0x05 as f32, 0x0B as f32];
const STEEL: [f32; 3] = [0xC4 as f32, 0xD2 as f32, 0xE4 as f32];
const TEAL: [f32; 3] = [0x4F as f32, 0xD8 as f32, 0xCB as f32];
const HOT: [f32; 3] = [0xF4 as f32, 0xFB as f32, 0xFF as f32];
const VIOLET: [f32; 3] = [0x7A as f32, 0x62 as f32, 0xE8 as f32];

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distância com sinal até um retângulo arredondado centrado em 0 (meia-largura `h`, raio `r`).
fn sd_round_rect(x: f32, y: f32, h: f32, r: f32) -> f32 {
    let qx = x.abs() - (h - r);
    let qy = y.abs() - (h - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Distância até um segmento.
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay, bax, bay) = (px - ax, py - ay, bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    let (dx, dy) = (pax - bax * h, pay - bay * h);
    (dx * dx + dy * dy).sqrt()
}

/// Brilho de quatro pontas: distância até a estrela (raio `l`, espessura das pontas `w`).
fn sd_sparkle(x: f32, y: f32, l: f32, w: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    // Duas "agulhas" em losango (horizontal e vertical) unidas.
    let h = ax / l + ay / w - 1.0;
    let v = ay / l + ax / w - 1.0;
    h.min(v) * w
}

/// Cor (RGB 0–255, alfa 0–1) num ponto de coordenadas normalizadas (0–1), para um ícone de
/// `size` px. `aa` é a largura da borda suave em unidades normalizadas (~1 px).
fn shade(x: f32, y: f32, size: f32, aa: f32) -> ([f32; 3], f32) {
    let small = size <= 32.0;
    // Fundo: quadrado arredondado de obsidiana.
    let d_bg = sd_round_rect(x - 0.5, y - 0.5, 0.47, 0.11);
    let a_bg = 1.0 - smooth(-aa, aa, d_bg);
    if a_bg <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    let mut c = [0.0f32; 3];
    for i in 0..3 {
        c[i] = BG_TOP[i] + (BG_BOTTOM[i] - BG_TOP[i]) * y;
    }
    let over = |c: &mut [f32; 3], col: [f32; 3], a: f32| {
        let a = a.clamp(0.0, 1.0);
        for i in 0..3 {
            c[i] = c[i] * (1.0 - a) + col[i] * a;
        }
    };
    let mix3 = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

    // Névoa violeta embaixo à esquerda e um campo de estrelas fixo (só nos tamanhos grandes).
    let dv = ((x - 0.18).powi(2) + (y - 0.86).powi(2)).sqrt();
    over(&mut c, VIOLET, 0.22 * (1.0 - smooth(0.0, 0.5, dv)));
    if !small {
        for (sx, sy, r) in [(0.17, 0.2, 0.006), (0.31, 0.12, 0.004), (0.88, 0.62, 0.005), (0.2, 0.66, 0.004), (0.66, 0.86, 0.005), (0.85, 0.85, 0.003), (0.1, 0.42, 0.003)] {
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt() - r;
            over(&mut c, STEEL, 0.75 * (1.0 - smooth(-aa, aa, d)));
        }
    }

    // Buraco negro visto quase de lado (o horizonte de eventos da Costa Negra).
    let (cx, cy) = (0.47, 0.55);
    let (dx, dy) = (x - cx, y - cy);
    let dist = (dx * dx + dy * dy).sqrt();
    let hr = if small { 0.15 } else { 0.135 };
    // Halo frio em volta.
    over(&mut c, TEAL, 0.28 * (1.0 - smooth(0.0, 0.42, dist)));

    // Disco de acreção: anel numa elipse inclinada (y achatado). O lado esquerdo vem na nossa
    // direção e brilha mais (Doppler); o miolo é quase branco e esfria para o azul-petróleo.
    let tilt = 0.28;
    let (u, v) = (dx, dy / tilt);
    let rd = (u * u + v * v).sqrt();
    let (r_in, r_out) = (hr * 1.2, if small { 0.42 } else { 0.4 });
    let band = smooth(r_in - 0.02, r_in + 0.01, rd) * (1.0 - smooth(r_in + 0.02, r_out, rd));
    let heat = (1.0 - (rd - r_in) / (r_out - r_in)).clamp(0.0, 1.0).powi(2);
    let dop = 0.55 + 0.45 * (-u / rd.max(1e-4));
    let grooves = if small { 1.0 } else { 0.86 + 0.14 * (rd * 120.0).sin() };
    let disk_col = mix3(TEAL, HOT, heat);
    let disk_a = band * dop * grooves;
    // (1) metade de trás do disco (acima do centro).
    if dy < 0.0 {
        over(&mut c, disk_col, disk_a);
    }
    // (2) a luz do disco de trás, dobrada por cima do horizonte: um arco em volta do buraco,
    // mais forte em cima e sumindo nas laterais.
    let lens_r = hr * 1.42;
    let lens_w = if small { 0.05 } else { 0.03 };
    let top = smooth(0.02, -0.12, dy);
    let d_lens = (dist - lens_r).abs() - lens_w / 2.0;
    over(&mut c, mix3(TEAL, HOT, 0.55), 0.9 * top * (1.0 - smooth(-aa, aa * 2.0, d_lens)));
    // (3) horizonte: disco preto absoluto, com o anel de fótons fino na borda.
    let d_h = dist - hr;
    over(&mut c, [1.0, 2.0, 5.0], 1.0 - smooth(-aa, aa, d_h));
    let ring = d_h.abs() - if small { 0.012 } else { 0.006 };
    over(&mut c, HOT, 0.85 * (1.0 - smooth(-aa, aa, ring)));
    // (4) metade da frente do disco, passando por cima do horizonte.
    if dy >= 0.0 {
        over(&mut c, disk_col, disk_a);
    }

    // A estrela capturada: brilho de quatro pontas no alto à direita, com halo — o Resonator
    // que o Céu guarda. Em tamanho pequeno ela cresce para continuar visível.
    let (px, py) = (0.77, 0.24);
    let (l, w) = if small { (0.16, 0.05) } else { (0.13, 0.024) };
    let dp = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
    over(&mut c, TEAL, 0.35 * (1.0 - smooth(0.0, l * 1.1, dp)));
    let d_sp = sd_sparkle(x - px, y - py, l, w);
    over(&mut c, HOT, 1.0 - smooth(-aa, aa, d_sp));
    // Trilha fina da estrela caindo em espiral rumo ao disco (só em tamanhos grandes).
    if !small {
        let mut best = f32::MAX;
        let n = 24;
        let pt = |k: f32| {
            let th = -0.9 + k * 1.5;
            let r = 0.36 - k * 0.12;
            (cx + th.cos() * r * 1.0, cy + th.sin() * r * 0.75)
        };
        for j in 0..n {
            let (a0, a1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
            let (ax, ay) = pt(a0);
            let (bx, by) = pt(a1);
            best = best.min(sd_segment(x, y, ax, ay, bx, by));
        }
        let fade = smooth(0.95, 0.35, ((x - px).powi(2) + (y - py).powi(2)).sqrt() / 0.4);
        over(&mut c, TEAL, 0.5 * fade * (1.0 - smooth(0.0, 0.006, best - 0.002)));
    }

    // Borda interna de 1 px (vidro) no topo do quadrado.
    let rim = (d_bg + aa * 1.5).abs() - aa * 0.6;
    over(&mut c, STEEL, 0.20 * (1.0 - y) * (1.0 - smooth(-aa, aa, rim)));

    (c, a_bg)
}

/// Ícone RGBA (não pré-multiplicado) de `size`×`size`, com 4×4 amostras por pixel.
pub fn rgba(size: u32) -> Vec<u8> {
    let n = 4;
    let fs = size as f32;
    let aa = 0.9 / fs;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
            for sy in 0..n {
                for sx in 0..n {
                    let x = (px as f32 + (sx as f32 + 0.5) / n as f32) / fs;
                    let y = (py as f32 + (sy as f32 + 0.5) / n as f32) / fs;
                    let (c, al) = shade(x, y, fs, aa);
                    r += c[0] * al;
                    g += c[1] * al;
                    b += c[2] * al;
                    a += al;
                }
            }
            let k = (n * n) as f32;
            let (r, g, b, a) = (r / k, g / k, b / k, a / k);
            // Volta para não pré-multiplicado.
            let un = |v: f32| if a > 0.0 { (v / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend_from_slice(&[un(r), un(g), un(b), (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Ícone da janela e da barra de tarefas.
pub fn window_icon() -> egui::IconData {
    let size = 256;
    egui::IconData { rgba: rgba(size), width: size, height: size }
}

/// O mesmo ícone como textura, para a marca da barra lateral (gerado uma vez por sessão).
pub fn texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("tethys_app_icon_tex");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let size = 96;
    let img = egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba(size));
    let t = ctx.load_texture("tethys_app_icon", img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Grava `tethys.ico` (entradas PNG de 16 a 256 px) e `tethys-<n>.png` em `dir`.
pub fn export(dir: &std::path::Path) -> anyhow::Result<()> {
    use image::ImageEncoder;
    std::fs::create_dir_all(dir)?;
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut pngs: Vec<(u32, Vec<u8>)> = vec![];
    for s in sizes {
        let mut buf = vec![];
        image::codecs::png::PngEncoder::new(&mut buf).write_image(&rgba(s), s, s, image::ExtendedColorType::Rgba8)?;
        std::fs::write(dir.join(format!("tethys-{s}.png")), &buf)?;
        pngs.push((s, buf));
    }
    // ICO com entradas PNG (aceito pelo Windows Vista em diante).
    let mut ico: Vec<u8> = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (s, data) in &pngs {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        ico.extend_from_slice(&[b, b, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &pngs {
        ico.extend_from_slice(data);
    }
    std::fs::write(dir.join("tethys.ico"), ico)?;
    Ok(())
}
