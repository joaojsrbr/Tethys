//! Bloom 8 — base shadcn/ui (zinc escuro) aplicada ao egui. Fonte de verdade: docs/DESIGN_DIRECTION.md.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2};
use std::sync::Arc;

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

// Superfícies (elevação por tom de rocha)
// shadcn/ui, tema "zinc" escuro. Superfícies neutras, borda de 1px, primário branco.
// Cor só no dado (elemento, raridade, arte); a interface é neutra.
pub const SHELL: Color32 = hex(0x09090B); // background
pub const BASE: Color32 = hex(0x09090B); // background
pub const PANEL: Color32 = hex(0x0F0F12); // card
pub const CONTROL: Color32 = hex(0x18181B); // secondary / muted
pub const ACTIVE: Color32 = hex(0x27272A); // accent (hover, selecionado)

// Linhas
pub const LINE: Color32 = hex(0x27272A); // border
pub const LINE_STRONG: Color32 = hex(0x3F3F46); // input / ring fraco

// Texto
pub const STAR: Color32 = hex(0xFAFAFA); // foreground / primary
pub const TEXT: Color32 = hex(0xE4E4E7);
pub const MUTED: Color32 = hex(0xA1A1AA); // muted-foreground
pub const FAINT: Color32 = hex(0x8A8A93);

// "Acento": no shadcn neutro o primário é o próprio branco.
pub const SKY: Color32 = STAR;
pub const ON_SKY: Color32 = hex(0x18181B);
pub const LAMENT: Color32 = hex(0xEF4444); // destructive
pub const SIGNAL: Color32 = hex(0xEAB308);
pub const CALM: Color32 = hex(0x22C55E);

// Mantidos por compatibilidade; neutros (não há mais aurora).
pub const VIOLET: Color32 = STAR;
pub const ROSE: Color32 = MUTED;
pub const INDIGO: Color32 = ACTIVE;

// Camada de dados (só sobre o dado)
pub fn element_color(key: &str) -> Color32 {
    match key {
        "glacio" => hex(0x86CDEF),
        "fusion" => hex(0xEE8A5E),
        "electro" => hex(0xB99AF0),
        "aero" => hex(0x6FDDB3),
        "spectro" => hex(0xE9D27A),
        "havoc" => hex(0xD86C96),
        "" => MUTED,
        // Elemento novo que a fonte trouxer: matiz estável derivado da chave (mesma luminosidade
        // e saturação dos tokens acima), em vez de cair no cinza.
        other => {
            let h = other.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
            egui::ecolor::Hsva::new((h % 360) as f32 / 360.0, 0.55, 0.92, 1.0).into()
        }
    }
}
/// Degradê de raridade (topo → base), usado atrás de retratos e ícones de arma.
pub fn rarity_gradient(r: u8) -> (Color32, Color32) {
    match r {
        5 => (hex(0xE8C26A), hex(0xB7862E)),
        4 => (hex(0xB59CEB), hex(0x7C63D6)),
        3 => (hex(0x7FB4E0), hex(0x4B7FBF)),
        2 => (hex(0x84C79C), hex(0x4E8F66)),
        _ => (hex(0xA1A1AA), hex(0x52525B)),
    }
}

pub fn rarity_color(r: u8) -> Color32 {
    match r {
        5 => hex(0xE8C26A),
        4 => hex(0xB59CEB),
        _ => MUTED,
    }
}

// Escala
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 24.0;
pub const R_CONTROL: u8 = 6;
pub const R_PANEL: u8 = 10;

pub const FS_LABEL: f32 = 12.0;
pub const FS_CONTROL: f32 = 13.0;
pub const FS_BODY: f32 = 14.0;
pub const FS_PANEL_TITLE: f32 = 16.0;
pub const FS_READOUT: f32 = 20.0;
pub const FS_PAGE: f32 = 28.0;

pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// Títulos de página e leituras grandes (Inter SemiBold, como o shadcn).
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// Ícones Lucide (o conjunto do shadcn), recorte em `assets/icons/lucide-subset.ttf`.
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Códigos dos ícones Lucide embutidos (ver `assets/icons/README.md`).
#[allow(dead_code)] // o recorte traz ícones extras para as próximas telas
pub mod icon {
    pub const HOUSE: &str = "\u{e0f8}";
    pub const USER_ROUND: &str = "\u{e46c}";
    pub const SWORDS: &str = "\u{e2b3}";
    pub const AUDIO_WAVEFORM: &str = "\u{e55f}";
    pub const SKULL: &str = "\u{e220}";
    pub const HAMMER: &str = "\u{e0ef}";
    pub const USERS: &str = "\u{e1a3}";
    pub const CALCULATOR: &str = "\u{e1bb}";
    pub const GEM: &str = "\u{e241}";
    pub const FLAG: &str = "\u{e0d6}";
    pub const MAP: &str = "\u{e113}";
    pub const HISTORY: &str = "\u{e1f4}";
    pub const BOOK_OPEN: &str = "\u{e063}";
    pub const DATABASE: &str = "\u{e0b1}";
    pub const STAR: &str = "\u{e179}";
    pub const PANEL_LEFT_CLOSE: &str = "\u{e21b}";
    pub const PANEL_LEFT_OPEN: &str = "\u{e21c}";
    pub const REFRESH: &str = "\u{e148}";
    pub const SPARKLES: &str = "\u{e416}";
    pub const SETTINGS: &str = "\u{e157}";
    pub const BACKPACK: &str = "\u{e2c7}";
    pub const ARROW_LEFT: &str = "\u{e04c}";
    pub const ARROW_RIGHT: &str = "\u{e04d}";
    pub const CHEVRON_DOWN: &str = "\u{e071}";
    pub const CHEVRON_RIGHT: &str = "\u{e073}";
    pub const CLOCK: &str = "\u{e08b}";
    pub const LAYOUT_GRID: &str = "\u{e104}";
    pub const LIST: &str = "\u{e10b}";
    pub const SEARCH: &str = "\u{e154}";
    pub const X: &str = "\u{e1b1}";
    pub const PLAY: &str = "\u{e13f}";
    pub const PAUSE: &str = "\u{e131}";
    pub const ALERT: &str = "\u{e192}";
    pub const LOCK: &str = "\u{e10e}";
    pub const HEART: &str = "\u{e0f5}";
    pub const SQUARE: &str = "\u{e16a}";
    pub const COPY: &str = "\u{e0a2}";
    pub const MINUS: &str = "\u{e11f}";
    pub const ELLIPSIS: &str = "\u{e0ba}";
    pub const CHECK: &str = "\u{e070}";
    pub const CHEVRON_UP: &str = "\u{e074}";
    pub const CHEVRON_LEFT: &str = "\u{e072}";
    pub const LIST_FILTER: &str = "\u{e464}";
    pub const SLIDERS: &str = "\u{e299}";
    pub const EXTERNAL_LINK: &str = "\u{e0bd}";
    pub const LINK: &str = "\u{e107}";
    pub const PLUS: &str = "\u{e140}";
    pub const ENTER: &str = "\u{e0a5}";
    pub const ARROW_UP: &str = "\u{e04e}";
    pub const ARROW_DOWN: &str = "\u{e046}";
    pub const ARROW_UP_RIGHT: &str = "\u{e051}";
    pub const INFO: &str = "\u{e0fe}";
    pub const CIRCLE_CHECK: &str = "\u{e225}";
    pub const CIRCLE_X: &str = "\u{e088}";
    pub const MAXIMIZE: &str = "\u{e116}";
    pub const MINIMIZE: &str = "\u{e11e}";
    pub const FILTER: &str = "\u{e0d5}";
    pub const PIN: &str = "\u{e258}";
    pub const STAR_OFF: &str = "\u{e2af}";
    pub const ROTATE: &str = "\u{e14b}";
    pub const COMMAND: &str = "\u{e09e}";
    pub const REWIND: &str = "\u{e14a}";
    pub const WAND: &str = "\u{e35a}";
    pub const IMAGE: &str = "\u{e0f9}";
    pub const COMPASS: &str = "\u{e09f}";
    pub const COLUMNS: &str = "\u{e09c}";
    pub const CLAPPERBOARD: &str = "\u{e29a}";
    pub const KEYBOARD: &str = "\u{e283}";
    pub const GAMEPAD: &str = "\u{e0e2}";
    pub const SHIELD_CHECK: &str = "\u{e1fe}";
    pub const MOVE: &str = "\u{e124}";
    pub const SCALING: &str = "\u{e2eb}";
    pub const POWER: &str = "\u{e143}";
    pub const EYE: &str = "\u{e0be}";
    pub const EYE_OFF: &str = "\u{e0bf}";
    pub const GRIP: &str = "\u{e0ee}";
}

/// Ícone Lucide e texto no mesmo rótulo, centrados na linha (botões, dicas de busca, avisos).
/// `color` `None` usa a cor do widget (muda no hover como um texto comum).
pub fn ic(glyph: &str, label: &str, size: f32, color: Option<Color32>) -> egui::text::LayoutJob {
    let color = color.unwrap_or(Color32::PLACEHOLDER);
    let fmt = |font_id: egui::FontId| egui::TextFormat { font_id, color, valign: egui::Align::Center, ..Default::default() };
    let mut j = egui::text::LayoutJob::default();
    j.append(glyph, 0.0, fmt(egui::FontId::new(size, icons())));
    if !label.is_empty() {
        j.append(label, (size * 0.45).round(), fmt(egui::FontId::proportional(size)));
    }
    j
}

/// [`ic`] no tamanho de texto dos botões do estilo atual (para `ui.button`, `hint_text`).
pub fn ic_ui(ui: &egui::Ui, glyph: &str, label: &str, color: Option<Color32>) -> egui::text::LayoutJob {
    ic(glyph, label, egui::TextStyle::Button.resolve(ui.style()).size, color)
}

/// Texto seguido de ícone ("Montar build →", "no GitHub ↗").
pub fn ic_after(label: &str, glyph: &str, size: f32, color: Option<Color32>) -> egui::text::LayoutJob {
    let color = color.unwrap_or(Color32::PLACEHOLDER);
    let fmt = |font_id: egui::FontId| egui::TextFormat { font_id, color, valign: egui::Align::Center, ..Default::default() };
    let mut j = egui::text::LayoutJob::default();
    j.append(label, 0.0, fmt(egui::FontId::proportional(size)));
    j.append(glyph, (size * 0.4).round(), fmt(egui::FontId::new(size, icons())));
    j
}

/// Só o ícone, pintado centrado em `center` (botões desenhados à mão).
pub fn paint_icon(p: &egui::Painter, center: egui::Pos2, glyph: &str, size: f32, color: Color32) -> egui::Rect {
    icon_rotated(p, center, glyph, size, color, 0.0);
    egui::Rect::from_center_size(center, egui::Vec2::splat(size))
}

/// O meio do quadrado de 1 em do ícone, em coordenadas da galley. É nele que o Lucide centra a
/// tinta; o meio da galley não serve (ela tem a altura da linha, 1 px a mais que o em).
fn em_center(g: &egui::Galley, size: f32) -> egui::Vec2 {
    match g.rows.first().and_then(|r| r.row.glyphs.first()) {
        Some(gl) => egui::vec2(gl.pos.x + gl.advance_width / 2.0, gl.pos.y - size / 2.0),
        None => g.size() / 2.0,
    }
}

/// Ícone Lucide girado em volta do próprio centro (`angle` em radianos): uma seta serve para os
/// quatro sentidos e a troca entre eles pode ser animada.
pub fn icon_rotated(p: &egui::Painter, center: egui::Pos2, glyph: &str, size: f32, color: Color32, angle: f32) {
    let g = p.layout_no_wrap(glyph.to_owned(), egui::FontId::new(size, icons()), color);
    let half = em_center(&g, size);
    // Gira o canto de cima à esquerda em volta do centro do em.
    let rot = egui::emath::Rot2::from_angle(angle);
    let mut pos = center - rot * half;
    // Parado (0° ou 180°): no grid de pixels, como o texto comum. Sem isso o ícone cai meio pixel
    // fora da linha dos vizinhos (e fica borrado) no desktop.
    if (angle / std::f32::consts::PI - (angle / std::f32::consts::PI).round()).abs() < 1e-3 {
        let ppp = p.pixels_per_point();
        pos = egui::pos2((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp);
    }
    p.add(egui::epaint::TextShape::new(pos, g, color).with_angle(angle));
}

pub fn serif() -> FontFamily {
    FontFamily::Name("serif".into())
}

/// Mistura linear de cores (para animações).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn hex_color(s: &str) -> Option<Color32> {
    let s = s.trim_start_matches('#');
    if s.len() < 6 {
        return None;
    }
    u32::from_str_radix(&s[..6], 16).ok().map(hex)
}

/// Gradiente linear num retângulo (sem arredondamento). `horizontal`: esquerda→direita; senão topo→base.
pub fn gradient(painter: &egui::Painter, rect: egui::Rect, a: Color32, b: Color32, horizontal: bool) {
    let mut mesh = egui::Mesh::default();
    let (tl, tr, bl, br) = if horizontal { (a, b, a, b) } else { (a, a, b, b) };
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// Degradê que segue os cantos arredondados (o `gradient` é reto e vaza nos cantos de cards e
/// tiles com `R_CONTROL`/`R_PANEL`). Leque de triângulos a partir do centro do contorno.
pub fn gradient_rounded(painter: &egui::Painter, rect: egui::Rect, radius: u8, a: Color32, b: Color32, horizontal: bool) {
    let r = (radius as f32).min(rect.width() / 2.0).min(rect.height() / 2.0);
    let color_at = |p: egui::Pos2| {
        let t = if horizontal { (p.x - rect.left()) / rect.width().max(1.0) } else { (p.y - rect.top()) / rect.height().max(1.0) };
        let t = t.clamp(0.0, 1.0);
        Color32::from(egui::Rgba::from(a) * (1.0 - t) + egui::Rgba::from(b) * t)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center()));
    // Cantos no sentido horário: superior direito, inferior direito, inferior esquerdo, superior esquerdo.
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -90.0_f32),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (egui::pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    const SEG: usize = 6;
    for (c, start) in corners {
        for k in 0..=SEG {
            let ang = (start + 90.0 * k as f32 / SEG as f32).to_radians();
            let p = c + egui::vec2(ang.cos(), ang.sin()) * r;
            mesh.colored_vertex(p, color_at(p));
        }
    }
    let n = mesh.vertices.len() as u32;
    for i in 1..n {
        let j = if i + 1 < n { i + 1 } else { 1 };
        mesh.add_triangle(0, i, j);
    }
    painter.add(mesh);
}

/// Brilho radial suave: cor no centro, transparente na borda.
pub fn glow(_painter: &egui::Painter, _center: egui::Pos2, _radius: egui::Vec2, _color: Color32) {
    // shadcn: sem brilhos. Mantido como no-op para os pontos de chamada antigos.
}

/// A letra do app, também para quem escreve fora da tela.
pub const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");

/// Fontes do Google Fonts embutidas (OFL, ver `assets/fonts/README.md`); símbolos vêm do Windows como reserva.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add("inter", INTER);
    add("inter-semibold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add("jetbrains", include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    add("newsreader", include_bytes!("../assets/fonts/Newsreader-Regular.ttf"));
    add("lucide", include_bytes!("../assets/icons/lucide-subset.ttf"));
    // Reserva para símbolos da interface (★ ⟳ ◈ ⌕ …) que as fontes de texto não têm.
    let symbols = std::env::var_os("WINDIR")
        .map(|w| std::path::PathBuf::from(w).join("Fonts").join("seguisym.ttf"))
        .and_then(|p| std::fs::read(p).ok());
    let has_symbols = symbols.is_some();
    if let Some(b) = symbols {
        fonts.font_data.insert("symbols".into(), Arc::new(FontData::from_owned(b)));
    }
    let defaults = |fonts: &FontDefinitions, f: FontFamily| fonts.families.get(&f).cloned().unwrap_or_default();
    let chain = |first: &[&str], rest: Vec<String>| -> Vec<String> {
        let mut v: Vec<String> = first.iter().map(|s| s.to_string()).collect();
        if has_symbols {
            v.push("symbols".into());
        }
        v.extend(rest);
        v
    };
    let prop = defaults(&fonts, FontFamily::Proportional);
    let mono = defaults(&fonts, FontFamily::Monospace);
    fonts.families.insert(FontFamily::Proportional, chain(&["inter"], prop.clone()));
    fonts.families.insert(FontFamily::Monospace, chain(&["jetbrains"], mono));
    fonts.families.insert(strong(), chain(&["inter-semibold", "inter"], prop.clone()));
    fonts.families.insert(display(), chain(&["inter-semibold"], prop.clone()));
    fonts.families.insert(serif(), chain(&["newsreader", "inter"], prop.clone()));
    fonts.families.insert(icons(), chain(&["lucide", "inter"], prop));
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(FS_LABEL)),
            (TextStyle::Body, FontId::proportional(FS_BODY)),
            (TextStyle::Button, FontId::proportional(FS_CONTROL)),
            (TextStyle::Monospace, FontId::monospace(FS_CONTROL)),
            (TextStyle::Heading, FontId::new(FS_PAGE, display())),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(S2, S2);
        s.button_padding = Vec2::new(S3, 6.0);
        s.interact_size = Vec2::new(32.0, 28.0);
        s.window_margin = Margin::same(S4 as i8);
        // Menus e tooltips usam a mesma moldura de popup: respiro de leitura.
        s.menu_margin = Margin::symmetric(12, 10);
        // Sem risco de rolagem na borda de cada tela: a barra só aparece com o ponteiro em cima
        // dela, para quem quiser arrastar.
        s.scroll.active_handle_opacity = 0.0;
        s.scroll.active_background_opacity = 0.0;
        s.tooltip_width = 340.0;
        style.interaction.tooltip_delay = 0.25;
        style.interaction.tooltip_grace_time = 0.3;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = BASE;
        v.window_fill = BASE;
        v.window_stroke = Stroke::new(1.0, LINE_STRONG);
        v.window_corner_radius = CornerRadius::same(R_PANEL);
        v.menu_corner_radius = CornerRadius::same(R_PANEL);
        v.window_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(120) };
        v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(90) };
        v.faint_bg_color = PANEL;
        v.extreme_bg_color = SHELL;
        v.text_edit_bg_color = Some(BASE);
        v.hyperlink_color = SKY;
        v.warn_fg_color = SIGNAL;
        v.error_fg_color = LAMENT;
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(250, 250, 250, 40);
        v.selection.stroke = Stroke::new(1.0, hex(0xD4D4D8));

        let r = CornerRadius::same(R_CONTROL);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.corner_radius = r;
        for (wv, bg, stroke, fg) in [
            (&mut w.inactive, BASE, LINE, TEXT),
            (&mut w.hovered, ACTIVE, LINE, STAR),
            (&mut w.active, ACTIVE, hex(0xD4D4D8), STAR),
            (&mut w.open, ACTIVE, LINE, STAR),
        ] {
            wv.bg_fill = bg;
            wv.weak_bg_fill = bg;
            // Trilho de slider/scroll usa bg_fill: precisa aparecer sobre o fundo.
            if bg == BASE {
                wv.bg_fill = ACTIVE;
            }
            wv.bg_stroke = Stroke::new(1.0, stroke);
            wv.fg_stroke = Stroke::new(1.0, fg);
            wv.corner_radius = r;
            wv.expansion = 0.0;
        }
    });
}

/// Rótulo pequeno em caixa alta (metadado).
pub fn label(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).size(FS_LABEL).color(MUTED)
}

pub fn title(text: impl Into<String>, size: f32) -> egui::RichText {
    let fam = if size >= FS_READOUT { display() } else { strong() };
    egui::RichText::new(text.into()).family(fam).size(size).color(STAR)
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        // shadow-sm
        .shadow(Shadow { offset: [0, 1], blur: 2, spread: 0, color: Color32::from_black_alpha(60) })
        .corner_radius(CornerRadius::same(R_PANEL))
        .inner_margin(Margin::same(S4 as i8))
}

/// Preferência "Reduzir movimento" (sem voos, sem deslizes; só troca de opacidade).
/// O app publica o valor a cada quadro na memória do egui.
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(REDUCE_MOTION))).unwrap_or(false)
}

pub const REDUCE_MOTION: &str = "reduce_motion";

/// Largura (em pontos) abaixo da qual a casca vira a de celular: barra lateral em gaveta por cima
/// da tela, cabeçalho enxuto e páginas numa coluna.
pub const COMPACT_W: f32 = 720.0;

/// Tela estreita (celular, janela fina): ver `COMPACT_W`. Mede a área da janela inteira, não a da
/// tela, para que todas as partes concordem no mesmo quadro.
pub fn compact(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < COMPACT_W
}
#[cfg(test)]
mod tests {
    /// Todo ícone tem a tinta no meio da própria caixa. O Lucide de origem traz
    /// `lsb = 0` no `hmtx` com a tinta começando em x=334, e o egui confia no
    /// `hmtx`: cada ícone saía grudado à esquerda (o chevron do HUD, 5 px fora).
    /// O subset em `assets/icons` foi corrigido (lsb = xMin); este teste segura.
    #[test]
    fn icones_centrados_na_caixa() {
        let ctx = egui::Context::default();
        super::install_fonts(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let size = 16.0;
            let id = egui::FontId::new(size, super::icons());
            let mut vistos = 0;
            for c in (0xE000u32..0xE700).filter_map(char::from_u32) {
                let gal = ui.painter().layout_no_wrap(c.to_string(), id.clone(), egui::Color32::WHITE);
                let g = &gal.rows[0].row.glyphs[0];
                // Só os ícones do Lucide: avanço de 1 em e tinta desenhada.
                if (g.advance_width - size).abs() > 0.01 || g.uv_rect.size.x == 0.0 {
                    continue;
                }
                vistos += 1;
                let meio = g.uv_rect.offset.x + g.uv_rect.size.x / 2.0;
                assert!((meio - size / 2.0).abs() <= 1.0, "U+{:04X}: tinta centrada em {meio}, caixa em {}", c as u32, size / 2.0);
            }
            assert!(vistos > 30, "só {vistos} ícones achados no subset");
        });
        // Sem GPU no teste: o atlas que a rodada gerou não vai a lugar nenhum.
        out.textures_delta.clear();
    }
}
