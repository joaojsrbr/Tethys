//! Ícone do app, desenhado em código (sem arquivo de imagem, nada de terceiros): **o Pilar do
//! Tethys**. Num quadrado de céu noturno, um feixe de luz vertical desce até o mar e explode no
//! horizonte; três colares escuros, cada um com um "olho" aceso, prendem o feixe; uma órbita fina
//! cruza por trás e pela frente do pilar; a aurora azul corre rente ao horizonte e o feixe se
//! reflete na água. Nos tamanhos grandes aparecem ainda os alvos concêntricos com seus fios de
//! luz, o anel pontilhado e as estrelas.
//!
//! Em tamanhos pequenos (≤ 32 px) o desenho vira um glifo: feixe e órbita mais grossos, dois
//! colares, sem estrelas, alvos nem texturas — legível na barra de tarefas.
//!
//! `tethys.exe --export-icon <pasta>` grava `tethys.ico` (16–256 px) e os PNGs.

type Rgb = [f32; 3];

const fn rgb(v: u32) -> Rgb {
    [((v >> 16) & 0xFF) as f32, ((v >> 8) & 0xFF) as f32, (v & 0xFF) as f32]
}

const SKY_TOP: Rgb = rgb(0x03060F);
const SKY_LOW: Rgb = rgb(0x0A1C46);
const AURORA: Rgb = rgb(0x1F6BFF);
const CYAN: Rgb = rgb(0x6FE0FF);
const ICE: Rgb = rgb(0xD9F3FF);
const HOT: Rgb = rgb(0xFFFFFF);
const STEEL: Rgb = rgb(0xB9CBE6);
const IRON: Rgb = rgb(0x070C1A);
const SEA: Rgb = rgb(0x02060F);

/// Centro do pilar e linha do horizonte (coordenadas normalizadas, y para baixo).
const BEAM_X: f32 = 0.5;
const HORIZON: f32 = 0.79;

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn gauss(d: f32, s: f32) -> f32 {
    (-(d / s) * (d / s)).exp()
}

/// Distância com sinal até um retângulo arredondado centrado em 0 (meias-medidas `hx`, `hy`).
fn sd_box(x: f32, y: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = x.abs() - (hx - r);
    let qy = y.abs() - (hy - r);
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Distância (aproximada, com sinal) até uma elipse de semieixos `rx`, `ry`.
fn sd_ellipse(dx: f32, dy: f32, rx: f32, ry: f32) -> f32 {
    let k = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
    let gx = dx / (rx * rx);
    let gy = dy / (ry * ry);
    let g = (gx * gx + gy * gy).sqrt() / k.max(1e-4);
    (k - 1.0) / g.max(1e-4)
}

fn over(c: &mut Rgb, col: Rgb, a: f32) {
    let a = a.clamp(0.0, 1.0);
    for i in 0..3 {
        c[i] = c[i] * (1.0 - a) + col[i] * a;
    }
}

fn mix3(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Traço: opacidade de uma linha de meia-espessura `w` a uma distância `d`.
fn stroke(d: f32, w: f32, aa: f32) -> f32 {
    1.0 - smooth(-aa, aa, d.abs() - w)
}

/// Cor (RGB 0–255, alfa 0–1) num ponto de coordenadas normalizadas (0–1), para um ícone de
/// `size` px. `aa` é a largura da borda suave em unidades normalizadas (~1 px).
fn shade(x: f32, y: f32, size: f32, aa: f32) -> (Rgb, f32) {
    let small = size <= 32.0;
    // Fundo: quadrado arredondado.
    let d_bg = sd_box(x - 0.5, y - 0.5, 0.47, 0.47, 0.11);
    let a_bg = 1.0 - smooth(-aa, aa, d_bg);
    if a_bg <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    let dx = x - BEAM_X;

    // Céu: noite funda no alto, azul-marinho perto do horizonte.
    let mut c = mix3(SKY_TOP, SKY_LOW, smooth(0.05, HORIZON, y));

    // Aurora: faixa ondulada rente ao horizonte, mais forte perto do pilar.
    let wave = if small { 0.0 } else { 0.025 * (x * 8.0 + 1.1).sin() + 0.012 * (x * 19.0).sin() };
    let ay = HORIZON - 0.12 + wave;
    let a_aur = gauss(y - ay, if small { 0.1 } else { 0.07 }) * (0.45 + 0.4 * gauss(dx, 0.35));
    over(&mut c, mix3(AURORA, CYAN, gauss(y - ay, 0.03)), 0.75 * a_aur);

    if !small {
        // Estrelas fixas.
        for (sx, sy, r) in [(0.12, 0.1, 0.005), (0.36, 0.07, 0.004), (0.66, 0.11, 0.004), (0.9, 0.34, 0.005), (0.14, 0.46, 0.003), (0.31, 0.33, 0.003), (0.72, 0.3, 0.003), (0.88, 0.07, 0.003)] {
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt() - r;
            over(&mut c, ICE, 0.8 * (1.0 - smooth(-aa, aa, d)));
        }
        // Alvos concêntricos com o fio de luz que desce até o horizonte.
        for (tx, ty, s) in [(0.22, 0.2, 1.0), (0.83, 0.17, 0.7)] {
            let d = ((x - tx).powi(2) + (y - ty).powi(2)).sqrt();
            let a = stroke(d - 0.075 * s, 0.0035, aa) * 0.55 + stroke(d - 0.034 * s, 0.004, aa) * 0.8;
            over(&mut c, STEEL, a);
            over(&mut c, ICE, 1.0 - smooth(-aa, aa, d - 0.011 * s));
            let line = stroke(x - tx, 0.0025, aa) * smooth(ty + 0.07 * s, ty + 0.12 * s, y) * (1.0 - smooth(HORIZON - 0.05, HORIZON, y));
            over(&mut c, ICE, 0.45 * line);
        }
    }

    // Órbita (elipse vista de baixo): a metade de trás passa atrás do pilar.
    let (ocx, ocy, orx, ory) = (0.5, 0.47, 0.43, 0.125);
    let (odx, ody) = (x - ocx, y - ocy);
    let ow = if small { 0.018 } else { 0.006 };
    let orbit = stroke(sd_ellipse(odx, ody, orx, ory), ow, aa);
    let dotted = if small {
        0.0
    } else {
        let th = (ody / ory).atan2(odx / orx);
        stroke(sd_ellipse(odx, ody, orx * 0.84, ory * 0.84), 0.004, aa) * smooth(0.2, 0.7, (th * 64.0).sin())
    };
    if ody < 0.0 {
        over(&mut c, STEEL, 0.75 * orbit + 0.4 * dotted);
    }

    // Mar abaixo do horizonte, com o reflexo do pilar.
    if y > HORIZON {
        let t = smooth(HORIZON, 1.0, y);
        over(&mut c, SEA, 0.75 + 0.25 * t);
        over(&mut c, CYAN, 0.55 * gauss(dx, if small { 0.07 } else { 0.035 + 0.04 * t }) * (1.0 - t));
    }
    over(&mut c, ICE, 0.35 * stroke(y - HORIZON, 0.002, aa) * (1.0 - smooth(0.0, 0.45, dx.abs())));

    // O pilar: brilho largo azul e núcleo branco, do alto até o horizonte.
    let above = 1.0 - smooth(HORIZON - 0.01, HORIZON + 0.01, y);
    over(&mut c, CYAN, 0.6 * gauss(dx, if small { 0.12 } else { 0.09 }) * above);
    let core_w = if small { 0.05 } else { 0.03 };
    let core = 1.0 - smooth(-aa, aa, dx.abs() - core_w);
    over(&mut c, mix3(ICE, HOT, gauss(dx, core_w * 0.6)), core * above);

    // Impacto no horizonte: explosão de luz e um rasgo horizontal.
    let dp = (dx * dx + (y - HORIZON).powi(2)).sqrt();
    over(&mut c, CYAN, 0.7 * (1.0 - smooth(0.0, 0.26, dp)).powi(2));
    over(&mut c, HOT, (1.0 - smooth(0.0, 0.1, dp)).powi(2));
    over(&mut c, ICE, 0.8 * gauss(y - HORIZON, 0.008) * gauss(dx, 0.22));

    // Colares: anéis escuros em volta do feixe, levemente curvos (um cilindro visto de baixo),
    // com uma grade de furos e um olho aceso no meio.
    let collars: &[f32] = if small { &[0.28, 0.54] } else { &[0.21, 0.385, 0.56] };
    let (bw, bh) = if small { (0.15, 0.05) } else { (0.11, 0.03) };
    for &cy in collars {
        let yy = y - cy - 1.1 * dx * dx;
        let d = sd_box(dx, yy, bw, bh, 0.008);
        let fill = 1.0 - smooth(-aa, aa, d);
        if fill > 0.0 {
            let mut col = IRON;
            if !small {
                // Furos hexagonais: pontos claros em linhas alternadas.
                let row = (yy / 0.012).floor();
                let off = if row as i32 % 2 == 0 { 0.0 } else { 0.006 };
                let hx = ((dx + off) / 0.012).fract().abs() - 0.5;
                let hy = (yy / 0.012).fract().abs() - 0.5;
                let hole = 1.0 - smooth(0.18, 0.32, (hx * hx + hy * hy).sqrt());
                col = mix3(IRON, STEEL, 0.22 * hole);
            }
            over(&mut c, col, 0.96 * fill);
        }
        // Aro de cima e de baixo, refletindo o feixe.
        over(&mut c, STEEL, 0.65 * stroke(d, if small { 0.006 } else { 0.0025 }, aa) * (0.4 + 0.6 * gauss(dx, 0.08)));
        // Olho: anel aceso com núcleo.
        let de = (dx * dx + (y - cy).powi(2)).sqrt();
        let er = if small { 0.03 } else { 0.019 };
        over(&mut c, CYAN, 0.5 * (1.0 - smooth(0.0, er * 2.4, de)));
        over(&mut c, HOT, stroke(de - er, if small { 0.009 } else { 0.0045 }, aa));
        if small {
            over(&mut c, HOT, 1.0 - smooth(-aa, aa, de - er * 0.35));
        }
    }

    // Metade da frente da órbita, passando por cima do pilar.
    if ody >= 0.0 {
        over(&mut c, STEEL, 0.85 * orbit + 0.45 * dotted);
    }

    // Borda interna de 1 px (vidro) no topo do quadrado.
    let rim = (d_bg + aa * 1.5).abs() - aa * 0.6;
    over(&mut c, STEEL, 0.22 * (1.0 - y) * (1.0 - smooth(-aa, aa, rim)));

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

/// O ícone como textura, renderizado no tamanho exato em pixels físicos (o desenho pequeno e o
/// grande são diferentes; nada de reduzir uma imagem grande). Fica em cache por tamanho.
pub fn texture(ctx: &egui::Context, size_pt: f32) -> egui::TextureHandle {
    let px = (size_pt * ctx.pixels_per_point()).round().clamp(16.0, 512.0) as u32;
    let id = egui::Id::unique(("tethys_app_icon_tex", px));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba(px));
    let t = ctx.load_texture(format!("tethys_app_icon_{px}"), img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Pinta o ícone em `rect` (quadrado), com `tint` multiplicando as cores.
pub fn paint(ui: &egui::Ui, rect: egui::Rect, tint: egui::Color32) {
    let tex = texture(ui.ctx(), rect.width());
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), rect, uv, tint);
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
