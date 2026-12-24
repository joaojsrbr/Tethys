//! O Céu vivo: o que se mexe sem você pedir, e sempre por um motivo.
//!
//! - A **aurora** tem a cor de quem está em banner agora.
//! - Quem tem uma **novidade** para você (chegou na conta, está nos desejos e em banner, estreia, entra em
//!   banner, ganhou guias) cintila, até você ver.
//! - Com o céu parado, uma **estrela cadente** cai em alguém e diz por quê: primeiro as novidades, depois a
//!   chegada mais recente e quem guia cada constelação. Clicar abre o aro da pessoa. Cada notícia é contada
//!   uma vez só; acabaram, o céu sossega.
//!
//! A poeira e a Via Láctea são só o fundo.

use super::cast::Why;
use super::*;

/// Quanto o céu precisa estar parado para uma cair, e quanto se espera entre uma e outra (s).
const STILL: f64 = 4.0;
const EVERY: f64 = 12.0;
/// A queda, e quanto a notícia fica escrita (s).
const DROP: f32 = 0.9;
const STAY: f32 = 5.5;
const OUT: f32 = 0.5;
/// De quantos em quantos segundos as notícias se atualizam.
const READ: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
struct Fall {
    t0: f64,
    /// De onde ela vem, a partir da estrela.
    dir: Vec2,
    id: u32,
    why: Why,
}

/// As notícias do céu e a estrela cadente que está contando uma delas.
#[derive(Clone, Default, Debug)]
pub(super) struct News {
    list: Vec<(u32, Why)>,
    /// As cores dos elementos em banner.
    glow: Vec<Color32>,
    read: Option<f64>,
    /// O que já foi contado, ou visto.
    told: Vec<(u32, Why)>,
    fall: Option<Fall>,
    next: f64,
    /// Onde a notícia está escrita, e se o mouse está nela.
    tag: Option<Rect>,
    held: bool,
}

impl News {
    /// Nada cai agora (nem por alguns segundos).
    pub fn hush(&mut self, now: f64) {
        self.fall = None;
        self.tag = None;
        self.next = self.next.max(now + 6.0);
    }
    /// A notícia escrita agora: de quem, e onde.
    #[cfg(test)]
    pub fn told_now(&self) -> Option<(u32, Rect)> {
        Some((self.fall?.id, self.tag?))
    }
    /// Já foi: cada pessoa é contada uma vez, a não ser que chegue à sua conta depois disso.
    fn known(&self, x: &(u32, Why)) -> bool {
        self.told.iter().any(|t| t.0 == x.0 && (t.1 == x.1 || x.1 != Why::Arrived))
    }
    /// A notícia de quem ainda não foi contada: é essa pessoa que cintila.
    fn fresh(&self) -> impl Iterator<Item = (u32, Why)> + '_ {
        self.list.iter().filter(|x| x.1.urgent() && !self.known(x)).copied()
    }
    /// A próxima a contar, entre quem está à vista: as novidades antes das apresentações.
    fn turn(&self, seen: impl Fn(u32) -> bool) -> Option<(u32, Why)> {
        let rest = self.list.iter().filter(|x| !x.1.urgent() && !self.known(x)).copied();
        self.fresh().chain(rest).find(|x| seen(x.0))
    }
    /// Você viu essa pessoa: o que havia para contar dela está contado.
    fn see(&mut self, id: u32) {
        let new: Vec<_> = self.list.iter().filter(|x| x.0 == id && !self.told.contains(x)).copied().collect();
        self.told.extend(new);
    }
    /// As três cores da aurora: as de quem está em banner ou, sem agenda, as do próprio céu.
    fn tints(&self) -> [Color32; 3] {
        match self.glow[..] {
            [] => [ROUTE, SYN, WEP],
            [a] => [a, mix(a, SYN, 0.55), a],
            [a, b] => [a, b, a],
            [a, b, c, ..] => [a, b, c],
        }
    }
}

/// Antes do mapa: o que há de novo.
pub(super) fn update(ui: &egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, now: f64) {
    st.news.tag = None;
    // Noutra data, ou em Convocações (ela cairia em cima dos números), não há notícia de hoje.
    if !st.on(Layer::Ambience) || st.past().is_some() || st.mode.dated() {
        st.news.fall = None;
        st.news.list.clear();
        st.news.glow.clear();
        st.news.read = None;
        return;
    }
    if st.news.read.is_none_or(|t| now - t > READ) {
        use tethys_sync::convene::When;
        let d = feats::data(ui.ctx(), cx, lib);
        let mut glow: Vec<Color32> = vec![];
        for c in lib.resonators.iter().filter(|r| matches!(d.when(r), Some(When::Open(_)))).map(|r| element_color(&element_key(lib, r))) {
            if !glow.contains(&c) {
                glow.push(c);
            }
        }
        (st.news.list, st.news.glow, st.news.read) = (cast::news(ui.ctx(), cx, lib, st), glow, Some(now));
    }
    if let Some(id) = st.sel.or(st.cast.id()) {
        st.news.see(id);
        if st.news.fall.is_some() {
            st.news.hush(now);
        }
    }
    // Um braço da Galáxia aceso é alguém lendo: nenhuma notícia cai por cima dele.
    if st.in_galaxy() && (st.fib.wait || st.fib_hand.pin.is_some()) {
        st.news.hush(now);
    }
}

/// Poeira com paralaxe; com o Céu vivo, um terço dela cintila, cada grão no seu ritmo.
#[allow(clippy::too_many_arguments)]
pub(super) fn dust(ui: &egui::Ui, p: &egui::Painter, st: &SkyState, rect: Rect, c0: Pos2, zoom: f32, pan: Vec2, now: f32, reduced: bool) {
    let alive = if reduced { 0.0 } else { ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_layer_k", Layer::Ambience as usize)), st.on(Layer::Ambience), 0.35) };
    let wrap = |q: Pos2| pos2(rect.left() + (q.x - rect.left()).rem_euclid(rect.width()), rect.top() + (q.y - rect.top()).rem_euclid(rect.height()));
    let mut rng = Rng::new(77);
    let mut dust = egui::Mesh::default();
    for k in 0..420 {
        let w = pos2(rect.left() + rng.next() * rect.width(), rect.top() + rng.next() * rect.height());
        let depth = 0.1 + 0.35 * rng.next();
        let q = wrap(c0 + (w - c0) * (1.0 + (zoom - 1.0) * depth) + pan * depth);
        let (size, base) = (0.5 + rng.next() * 1.1, 0.03 + 0.13 * rng.next());
        let tw = if k % 3 == 0 && alive > 0.0 { 1.0 - alive * 0.6 * (0.5 + 0.5 * (now * (0.5 + 1.8 * rng.next()) + k as f32 * 2.17).sin()) } else { 1.0 };
        dust.add_colored_rect(Rect::from_center_size(q, Vec2::splat(size)), with_alpha(STAR, base * tw));
    }
    p.add(dust);
}

/// Via Láctea (faixa diagonal de névoa, paralaxe leve) e a aurora, no peso `w_amb` do Céu vivo.
#[allow(clippy::too_many_arguments)]
pub(super) fn milky_way(ui: &egui::Ui, p: &egui::Painter, news: &News, rect: Rect, pan: Vec2, now: f32, reduced: bool, w_amb: f32) {
    if w_amb > 0.01 {
        let a0 = pos2(rect.left() - 80.0, rect.bottom() - rect.height() * 0.1);
        let a1 = pos2(rect.right() + 80.0, rect.top() + rect.height() * 0.15);
        let mut rg = Rng::new(404);
        for j in 0..30 {
            let t = j as f32 / 29.0;
            let q = a0.lerp(a1, t) + vec2(0.0, (rg.next() - 0.5) * 110.0) + pan * 0.2;
            radial(p, q, Vec2::splat(150.0 + 140.0 * rg.next()), with_alpha(mix(SYN, STAR, 0.4), 0.022 * w_amb));
        }
        aurora(p, rect, pan, if reduced { 0.0 } else { now }, w_amb, news.tints());
        if !reduced {
            crate::motion::ambient(ui.ctx(), 40);
        }
    }
}

/// Quem tem novidade cintila, e a estrela cadente cai. Devolve o lugar da notícia, para os outros rótulos
/// darem espaço.
#[allow(clippy::too_many_arguments)]
pub(super) fn meteor(ui: &egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, t_now: f64, reduced: bool, w_amb: f32, stars: &[Star], screen: &[Pos2], size: impl Fn(usize) -> f32, idx_of: impl Fn(u32) -> Option<usize>) -> Option<Rect> {
    if w_amb <= 0.01 || st.news.list.is_empty() {
        return None;
    }
    // De perto, quem conta a pessoa é a constelação, ou o sistema dela.
    let far = (1.0 - smooth(st.alt.w / 0.5)) * (1.0 - st.sys.w.clamp(0.0, 1.0));
    if far > 0.0 {
        for (id, _) in st.news.fresh() {
            let Some(i) = idx_of(id).filter(|i| rect.contains(screen[*i])) else { continue };
            let beat = if reduced { 0.7 } else { 0.55 + 0.45 * (t_now as f32 * 1.9 + id as f32 * 1.31).sin() };
            glint(p, screen[i], size(i), stars[i].color, beat * w_amb * far);
        }
    }

    // Só com o céu parado, nada aberto e ninguém em cena. No descanso é o aro que apresenta as pessoas.
    let calm = st.sel.is_none() && st.cast.id().is_none() && st.rest.is_none() && far >= 1.0 && t_now - st.idle_t > STILL && t_now - st.enter_t > STILL && rest::calm(ui.ctx(), st);
    if reduced && !calm && st.news.turn(|_| true).is_some() {
        // Sem a aurora correndo, nada mais pede quadros.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
    }
    if st.news.fall.is_none() && calm && w_amb > 0.9 {
        if t_now > st.news.next {
            let frame = rect.shrink2(vec2((rect.width() * 0.08).min(110.0), (rect.height() * 0.1).min(90.0)));
            let seen = |id: u32| idx_of(id).is_some_and(|i| frame.contains(screen[i]));
            if let Some((id, why)) = st.news.turn(seen) {
                let a = -2.4 + Rng::new((t_now * 1000.0) as u64).next() * 0.8;
                // Sem movimento, ela já aparece no lugar.
                let t0 = if reduced { t_now - DROP as f64 } else { t_now };
                st.news.fall = Some(Fall { t0, dir: Vec2::angled(a), id, why });
                st.news.told.push((id, why));
            }
        } else {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(st.news.next - t_now));
        }
    }
    let f = st.news.fall?;
    let k = (t_now - f.t0) as f32;
    let Some(i) = idx_of(f.id).filter(|_| k < DROP + STAY) else {
        st.news.fall = None;
        st.news.next = t_now + EVERY;
        return None;
    };
    ui.ctx().request_repaint();
    let (to, col) = (screen[i], stars[i].color);
    if k < DROP {
        // Acelera até chegar, com a cauda atrás.
        let head = (k / DROP).powi(2);
        let path: Vec<Pos2> = (0..=12).map(|j| to + f.dir * 460.0 * (1.0 - (head - j as f32 * 0.03).max(0.0))).collect();
        rings::tail(p, &path, 3.2, mix(col, STAR, 0.5), 0.9);
        radial(p, path[0], Vec2::splat(20.0), with_alpha(mix(col, STAR, 0.5), 0.7));
        p.circle_filled(path[0], 2.2, STAR);
        return None;
    }
    let hit = ((k - DROP) / 0.8).min(1.0);
    if hit < 1.0 && !reduced {
        p.circle_stroke(to, 6.0 + 54.0 * ease_out(hit), Stroke::new(1.5 * (1.0 - hit), with_alpha(mix(col, STAR, 0.5), 0.9 * (1.0 - hit))));
    }
    // Com o mouse em cima, ela espera você ler.
    if st.news.held {
        st.news.fall = Some(Fall { t0: f.t0.max(t_now - (DROP + STAY - OUT) as f64), ..f });
    }
    let a = smooth((k - DROP) / 0.25) * (1.0 - smooth((k - (DROP + STAY - OUT)) / OUT));
    let tag = write(p, rect, to, size(i) + 12.0, loc(&stars[i].r.name), &f.why.text(st.graph.as_deref()), col, a, st.news.held);
    st.news.tag = (a > 0.4).then_some(tag);
    st.news.tag
}

/// A notícia, embaixo da estrela (ou em cima, se não cabe): quem é e o que há de novo.
#[allow(clippy::too_many_arguments)]
fn write(p: &egui::Painter, rect: Rect, at: Pos2, gap: f32, who: &str, what: &str, col: Color32, a: f32, hot: bool) -> Rect {
    let who = p.layout_no_wrap(who.to_owned(), FontId::new(FS_CONTROL, theme::strong()), with_alpha(STAR, a));
    let what = p.layout(what.to_owned(), FontId::proportional(FS_LABEL), with_alpha(mix(TEXT, col, 0.25), a), 230.0);
    let size = vec2(who.size().x.max(what.size().x) + 24.0, who.size().y + what.size().y + 15.0);
    let x = at.x.clamp(rect.left() + size.x / 2.0 + 12.0, (rect.right() - size.x / 2.0 - 12.0).max(rect.left() + size.x / 2.0 + 12.0));
    let off = gap + size.y / 2.0;
    let below = at.y + off + size.y / 2.0 < rect.bottom() - 12.0;
    let r = Rect::from_center_size(pos2(x, if below { at.y + off } else { at.y - off }), size);
    p.rect(r, 10.0, with_alpha(if hot { mix(lens::night(), CONTROL, 0.8) } else { lens::night() }, 0.92 * a), Stroke::new(1.0, with_alpha(if hot { LINE_STRONG } else { LINE }, a)), egui::StrokeKind::Inside);
    let y = r.top() + 7.0;
    let next = y + who.size().y + 1.0;
    p.galley(pos2(r.center().x - who.size().x / 2.0, y), who, STAR);
    p.galley(pos2(r.center().x - what.size().x / 2.0, next), what, TEXT);
    r
}

/// Os raios de quem tem novidade: saem da borda da estrela (ou do retrato) dela, por trás.
fn glint(p: &egui::Painter, at: Pos2, r: f32, col: Color32, a: f32) {
    let tint = mix(col, STAR, 0.6);
    let mut m = egui::Mesh::default();
    for (d, long) in [(vec2(1.0, 0.0), 1.0), (vec2(-1.0, 0.0), 1.0), (vec2(0.0, 1.0), 1.4), (vec2(0.0, -1.0), 1.4)] {
        let root = at + d * r * 0.8;
        let reach = (12.0 + r * 0.5) * long * (0.6 + 0.4 * a);
        let side = d.rot90() * 1.7;
        let v = m.vertices.len() as u32;
        m.colored_vertex(root + side, with_alpha(tint, 0.2 * a));
        m.colored_vertex(root, with_alpha(tint, a));
        m.colored_vertex(root - side, with_alpha(tint, 0.2 * a));
        m.colored_vertex(root + d * (r * 0.2 + reach), Color32::TRANSPARENT);
        m.add_triangle(v, v + 1, v + 3);
        m.add_triangle(v + 1, v + 2, v + 3);
    }
    p.add(m);
}

/// Depois do mapa: clicar na notícia abre o aro da pessoa.
pub(super) fn answer(ui: &egui::Ui, lib: &Library, st: &mut SkyState, now: f64) {
    st.news.held = false;
    let Some((r, f)) = st.news.tag.zip(st.news.fall) else { return };
    let resp = ui.interact(r, egui::Id::unique("sky_news"), Sense::click());
    let name = lib.resonator(f.id).map_or("", |x| loc(&x.name)).to_owned();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}: {}", f.why.text(st.graph.as_deref()))));
    st.news.held = resp.hovered();
    st.blocked.push(r);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        st.news.hush(now);
        st.select(Some(f.id), now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news() -> News {
        News { list: vec![(1, Why::Guide(0)), (2, Why::Banner(Some(0))), (3, Why::Arrived)], ..Default::default() }
    }

    #[test]
    fn cada_noticia_e_contada_uma_vez_e_as_novidades_primeiro() {
        let mut n = news();
        let mut order = vec![];
        while let Some(x) = n.turn(|_| true) {
            order.push(x.0);
            n.told.push(x);
        }
        assert_eq!(order, [2, 3, 1]);
        assert_eq!(n.fresh().count(), 0, "contadas, ninguém mais cintila");
        // Outro motivo não traz a pessoa de volta; chegar à sua conta, sim.
        n.list = vec![(1, Why::Newest), (2, Why::Soon(0))];
        assert_eq!(n.turn(|_| true), None);
        n.list.push((1, Why::Arrived));
        assert_eq!(n.turn(|_| true), Some((1, Why::Arrived)));
    }

    #[test]
    fn so_conta_quem_esta_a_vista_e_esquece_quem_voce_viu() {
        let mut n = news();
        assert_eq!(n.turn(|id| id != 2), Some((3, Why::Arrived)));
        n.see(3);
        assert_eq!(n.fresh().map(|x| x.0).collect::<Vec<_>>(), [2], "quem você abriu para de cintilar");
        assert_eq!(n.turn(|id| id == 3), None);
    }

    #[test]
    fn a_aurora_tem_a_cor_de_quem_esta_em_banner() {
        let mut n = News::default();
        assert_eq!(n.tints(), [ROUTE, SYN, WEP], "sem agenda, a do próprio céu");
        n.glow = vec![Color32::RED];
        assert_eq!((n.tints()[0], n.tints()[2]), (Color32::RED, Color32::RED));
        n.glow = vec![Color32::RED, Color32::BLUE];
        assert_eq!(n.tints(), [Color32::RED, Color32::BLUE, Color32::RED]);
    }
}
