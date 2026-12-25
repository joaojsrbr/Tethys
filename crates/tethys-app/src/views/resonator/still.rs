//! O cabeçalho de quem não tem cena viva (e o de todo mundo enquanto a cena carrega): a arte parada do
//! banner, com a pessoa à direita e a cor do banner no fundo.

use super::*;

/// Onde a arte de corpo é recortada: o rosto fica à vista.
const FOCUS: Vec2 = Vec2::new(0.5, 0.12);

pub struct Still<'a> {
    pub area: Rect,
    pub hero: Rect,
    /// Altura do cabeçalho aberto, e quanto dele está aberto (1 = todo).
    pub max: f32,
    pub t: f32,
    pub tint: Color32,
    /// Tom, luz e opacidade do véu de cor da página.
    pub wash: Option<(Color32, Color32, f32)>,
    pub pointer: Vec2,
    /// Entrada do banner e da pessoa (0–1).
    pub banner_in: f32,
    pub art_in: f32,
    pub detail: Option<&'a ResonatorDetail>,
}

pub fn paint(ui: &mut egui::Ui, store: &Store, lib: &Library, r: &Resonator, s: &Still) {
    let (p, hero, t) = (ui.painter_at(s.area), s.hero, s.t);
    p.rect_filled(hero, 0.0, SHELL);
    // O véu é repintado no cabeçalho, no mesmo enquadramento da página: a cor segue sem emenda.
    if let Some((tone, glow, a)) = s.wash {
        paint_wash(&ui.painter_at(hero), s.area, tone, glow, a);
    }
    let shift = (s.max - hero.height()) * 0.45;
    if let Some(b) = s.detail.and_then(|d| d.art.banner.as_deref()) {
        let br = Rect::from_min_size(pos2(hero.left(), hero.top() - shift), vec2(hero.width(), s.max));
        // Folga de 12 px para a profundidade pelo mouse nunca mostrar a borda.
        let br = Rect::from_center_size(br.center() - s.pointer * 5.0, br.size() * (1.0 + 0.06 * (1.0 - s.banner_in)) + Vec2::splat(24.0));
        paint_cover(ui, &store.asset_uri(b), br, hero, vec2(0.5, 0.35), with_alpha(Color32::WHITE, (0.30 + 0.40 * t) * s.banner_in));
    }
    vgradient(&p, hero, with_alpha(s.tint, 0.10), with_alpha(s.tint, 0.0));
    if let Some(c) = s.detail.and_then(|d| d.art.card.as_deref()) {
        let cw = (hero.width() * 0.42).min(560.0);
        // A pessoa fica "na frente": anda ao contrário do banner, um pouco mais.
        let home = Rect::from_min_size(pos2(hero.right() - cw, hero.top() - shift * 0.6), vec2(cw, s.max + 40.0)).translate(s.pointer * 6.0);
        let look = crate::figure::look(store, lib, r).filter(|l| l.body);
        let seat = look.as_ref().map(|l| crate::figure::Frame::cover(l, home, hero, FOCUS, 0.4));
        // Veio de dentro do sistema dela, no Céu: a arte já está a caminho, e pousa aqui (quando ela
        // chega, a entrada de sempre já acabou).
        let flown = look.as_ref().zip(seat).and_then(|(l, f)| crate::figure::land_art(ui.ctx(), l, f));
        let (cr, a) = flown.map_or((home.translate(vec2(80.0 * (1.0 - s.art_in), 0.0)), s.art_in), |a| (home, a));
        paint_cover_faded(ui, &store.asset_uri(c), cr, hero, FOCUS, with_alpha(Color32::WHITE, t * a), 0.4);
        // A volta ao Céu sai daqui, se ela ainda está à vista.
        if let Some(f) = seat.filter(|_| t > 0.6) {
            crate::figure::seat_art(ui.ctx(), r.id, f);
        }
    }
    let lw = (hero.width() * 0.62).max(420.0);
    hgradient(&p, Rect::from_min_size(hero.min, vec2(lw, hero.height())), with_alpha(SHELL, 0.92), with_alpha(SHELL, 0.0));
    // A base fecha na cor exata do véu naquela altura: cabeçalho e página viram uma peça só.
    let floor = match s.wash {
        Some((tone, _, a)) => mix(BASE, tone, wash_a(s.area, hero.bottom()) * a),
        None => BASE,
    };
    vgradient(&p, Rect::from_min_max(pos2(hero.left(), hero.center().y), hero.max), with_alpha(BASE, 0.0), floor);
    if t < 1.0 {
        ui.painter_at(hero).rect_filled(hero, 0.0, with_alpha(SHELL, (1.0 - t).powf(0.7)));
    }
}
