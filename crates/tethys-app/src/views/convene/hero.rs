//! O topo do Convene: o banner vivo de uma 5★ da conta (a cena do jogo ou, sem ela, o retrato que se mexe)
//! e, por cima, o resumo da aba aberta.
//!
//! No Pity, o resumo é o número e a régua: um traço por tiro até o pity máximo, com as 5★ passadas em cima
//! do tiro em que saíram. Assim dá para ver de uma vez onde se está e onde costuma vir.

use super::*;
use crate::scene::{self, Shot, Veil};

/// Abaixo desta largura (celular), a pessoa fica no meio e o texto embaixo dela.
pub(super) const NARROW: f32 = 560.0;
/// Do fundo do topo até a base da régua: cabem os números embaixo dela.
const FOOT: f32 = 46.0;

/// Altura do topo aberto.
pub(super) fn height(area: Rect) -> f32 {
    if area.width() < NARROW { (area.height() * 0.58).clamp(400.0, 480.0) } else { (area.height() * 0.42).clamp(340.0, 460.0) }
}

/// Onde a pessoa fica no banner: à direita do texto ou, no celular, no alto e no meio.
fn shot(area: Rect, narrow: bool) -> Shot {
    let (w, h) = (area.width(), area.height());
    let (at, tall) = if narrow { (vec2(w * 0.5, h * 0.27), h * 1.15) } else { (vec2(w * 0.72, h * 0.42), (w * 0.52).max(h * 1.8)) };
    let mut s = Shot::full(area, area.min + at, tall);
    s.veil = if narrow { Veil { foot: 0.97, from: 0.20, ..Veil::NONE } } else { Veil { left: 0.92, foot: 0.86, from: 0.42, ..Veil::NONE } };
    s
}

/// Quem está no banner.
struct Star {
    id: Option<u32>,
    art: ItemArt,
}

/// `side`: o histórico está ao lado e o card escolhido manda no topo.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus, acc: &Account, hero: Rect, side: bool, now: f64) {
    let p = ui.painter_at(hero);
    p.rect_filled(hero, 0.0, BASE);
    let t = ((hero.height() - HERO_MIN) / (s.hero - HERO_MIN).max(1.0)).clamp(0.0, 1.0);
    let narrow = hero.width() < NARROW;
    if let Some(fs) = s.f_pool.filter(|_| side).and_then(|t| acc.stats.iter().find(|p| p.pool.pool_type == t)).or(acc.featured()) {
        // As 5★ que podem ir ao banner: as Ressonantes da conta, da mais nova para a mais antiga. Sem escolha,
        // a última do banner à vista.
        let stars: Vec<&Five> = acc.fives.iter().filter(|f| f.star.pull.resource_type != "weapon").collect();
        let at = s.star.unwrap_or_else(|| stars.iter().position(|f| f.pool_type == fs.pool.pool_type).unwrap_or(0)).min(stars.len().saturating_sub(1));
        let star = match stars.get(at) {
            Some(f) => Some(Star { id: f.star.pull.resource_id.parse().ok(), art: item_art(cx.store, "character", &f.star.pull.resource_id, &f.star.pull.name, true) }),
            // Conta sem 5★ Ressonante: quem está em destaque hoje, se a agenda souber.
            None => {
                let sch = banners(ui.ctx()).get().0;
                let id = sch.and_then(|x| x.current(now_unix()).into_iter().find(|b| b.kind == BannerKind::Resonator).and_then(|b| featured_id(cx, &b.kind, &b.featured)));
                id.map(|id| Star { id: Some(id), art: item_art(cx.store, "character", &id.to_string(), "", true) })
            }
        };
        let full = Rect::from_min_size(pos2(hero.left(), hero.top() - (s.hero - hero.height()) * 0.45), vec2(hero.width(), s.hero));
        let stage = shot(full, narrow);
        if let Some(star) = &star {
            // Recolhido, o topo é uma linha de números: a cena some, e com ela os quadros por segundo.
            backdrop(&p, star, full, stage, smooth((t - 0.12) / 0.4), narrow);
        }
        // O texto troca de lugar com a linha recolhida quando deixa de caber: a rolagem pode parar em
        // qualquer altura, e em nenhuma o topo fica vazio.
        let (h, text_h) = (hero.height(), if narrow { 210.0 } else { 236.0 });
        let open = smooth((h - text_h + 30.0) / 50.0);
        if open > 0.02 {
            if let (Some(star), Some(f)) = (&star, stars.get(at)) {
                credit(ui, cx, s, &p, (star, f, at, stars.len()), hero, stage.face, open);
            }
            let enter = tab_enter(ui.ctx(), s, now);
            let a = open * enter;
            if a > 0.02 {
                let block = Block { p: &p, hero: hero.translate(vec2(0.0, (1.0 - enter) * 10.0)), narrow, a, shown: stars.get(at).map(|f| f.star.pull.fingerprint.clone()) };
                match s.tab {
                    Sec::Pity => pity(ui, cx, s, acc, fs, &block, now),
                    tab => summary(ui, cx, s, acc, tab, &block),
                }
            }
        }
        let shut = smooth((text_h - 10.0 - h) / 30.0);
        if shut > 0.02 {
            theme::gradient(&p, Rect::from_min_max(hero.min, pos2(hero.right(), hero.top() + HERO_MIN * 1.6)), BASE.gamma_multiply(0.9 * shut), BASE.gamma_multiply(0.0), false);
            strip(&p, acc, hero, shut);
        }
    }
    p.line_segment([hero.left_bottom(), hero.right_bottom()], Stroke::new(1.0, LINE));
    bar(ui, cx, s, st, acc, &p, hero, narrow);
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// O banner: a cena viva e, enquanto ela não chega (ou para quem não tem), a arte parada na mesma medida.
fn backdrop(p: &Painter, star: &Star, full: Rect, stage: Shot, a: f32, narrow: bool) {
    let ctx = p.ctx();
    let live = star.id.and_then(scene::living);
    // O retrato é só a figura: a arte de fundo da pessoa continua atrás dele.
    let backed = live.is_none_or(|l| !l.set);
    let cover = star.id.map_or(0.0, |id| scene::cover(ctx, live.map_or(id, |l| l.id))) * if a > 0.0 { 1.0 } else { 0.0 };
    let white = |k: f32| Color32::WHITE.gamma_multiply(k * a);
    let back = if backed { 1.0 } else { 1.0 - cover };
    if let Some(uri) = star.art.banner.as_deref().filter(|_| back * a > 0.0) {
        assets::paint(p, uri, full, Fit::Cover, vec2(0.7, 0.35), 0.0, white(0.8 * back));
    }
    let still = (1.0 - cover) * a;
    if still > 0.0 {
        if let Some(uri) = &star.art.card {
            let h = full.height() * 1.32;
            let r = Rect::from_center_size(pos2(stage.face.x, full.top() + h * 0.44), vec2(h * 524.0 / 720.0, h));
            assets::paint(p, uri, r, Fit::Contain, vec2(0.5, 0.0), 0.0, white(1.0 - cover));
        }
        let night = |k: f32| BASE.gamma_multiply(k * still);
        let (w, h) = (full.width(), full.height());
        if !narrow {
            p.rect_filled(Rect::from_min_max(full.min, pos2(full.left() + w * 0.12, full.bottom())), 0.0, night(0.92));
            theme::gradient(p, Rect::from_min_max(pos2(full.left() + w * 0.12, full.top()), pos2(full.left() + w * 0.60, full.bottom())), night(0.92), night(0.0), true);
        }
        theme::gradient(p, Rect::from_min_max(pos2(full.left(), full.top() + h * if narrow { 0.2 } else { 0.42 }), full.max), night(0.0), night(0.97), false);
    }
    // Mesmo sem cena: é este chamado que apaga a de quem estava antes.
    if let Some(id) = star.id {
        scene::paint(p, "convene", live.map_or(id, |l| l.id), full, stage, a);
    }
}

/// Onde o resumo da aba escreve.
struct Block<'a> {
    p: &'a Painter,
    hero: Rect,
    narrow: bool,
    a: f32,
    /// A 5★ que está no banner (pela impressão do tiro).
    shown: Option<String>,
}

impl Block<'_> {
    fn col(&self, c: Color32) -> Color32 {
        c.gamma_multiply(self.a)
    }

    /// A faixa do desenho de baixo (régua, retratos, barras): esquerda e direita.
    fn span(&self) -> (f32, f32) {
        let x0 = self.hero.left() + S5;
        (x0, if self.narrow { self.hero.right() - S5 } else { x0 + (self.hero.width() * 0.54).min(820.0) })
    }

    /// Título, número grande e a unidade, apoiados em `foot`. Devolve onde as linhas ao lado começam.
    fn headline(&self, title: &str, big: &str, unit: &str, foot: f32) -> Pos2 {
        let (x0, x1) = self.span();
        let g = self.p.layout_no_wrap(big.to_owned(), FontId::new(if self.narrow { 64.0 } else { 92.0 }, theme::display()), self.col(STAR));
        let r = Rect::from_min_size(pos2(x0 - 3.0, foot - g.size().y + if self.narrow { 6.0 } else { 10.0 }), g.size());
        self.p.galley(r.min, g, STAR);
        let t = self.p.layout(title.to_owned(), FontId::new(FS_PANEL_TITLE, theme::strong()), self.col(TEXT), x1 - x0);
        self.p.galley(pos2(x0, r.top() - t.size().y + 6.0), t, TEXT);
        let base = r.bottom() - r.height() * 0.19;
        let u = text(self.p, pos2(r.right() + 8.0, base), Align2::LEFT_BOTTOM, unit, FontId::new(if self.narrow { 17.0 } else { 20.0 }, theme::strong()), self.col(MUTED));
        pos2(u.right() + S4 + 4.0, r.top() + r.height() * 0.2)
    }

    /// Linhas ao lado do número, uma embaixo da outra.
    fn lines(&self, at: Pos2, lines: &[(String, Color32)]) {
        let room = self.hero.right() - S5 - at.x;
        let mut y = at.y;
        for (t, c) in lines {
            y = text_elided(self.p, pos2(at.x, y), t, FontId::proportional(FS_CONTROL), self.col(*c), room).bottom() + 4.0;
        }
    }
}

/// O Pity: quantos tiros desde a última 5★ do banner, o que falta e a régua.
fn pity(ui: &egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, fs: &PoolStats, b: &Block, now: f64) {
    let tail = acc.tails.get(&fs.pool.pool_type).map(Vec::as_slice).unwrap_or(&[]);
    // O que mudou desde o último quadro: tiros novos acendem só eles; uma 5★ nova (a trilha encurtou) ou
    // outra conta ou banner acende tudo de novo.
    let seen = (acc.profile.player_id.clone(), fs.pool.pool_type, tail.len());
    if let Some((pid, pt, old)) = s.hero_seen.as_ref().filter(|_| !theme::reduced(ui.ctx())) {
        if *pid != seen.0 || *pt != seen.1 || tail.len() < *old {
            s.wave = Some((0, now));
        } else if tail.len() > *old {
            s.wave = Some((*old, now));
        }
    }
    s.hero_seen = Some(seen);

    let have = budget(s, matches!(fs.pool.pool_type, 2 | 4 | 9 | 11 | 13));
    let r = Ruler { n: fs.pool.hard_pity.max(1) as usize, tail, now: Some(fs), past: fs.fives.iter().collect(), avg: fs.avg5, have };
    let top = r.paint(ui, cx, s, b, now);
    let at = b.headline(&fs.pool.name, &pity_label(fs), &format!("/ {}", fs.pool.hard_pity), top);
    let left = fs.pool.hard_pity.saturating_sub(fs.pity5);
    let mut lines = vec![];
    if let Some((label, c, _)) = pool_chip(fs) {
        lines.push((if fs.next == NextFive::Guaranteed { "Garantido: a próxima 5★ é a do destaque".into() } else if fs.next == NextFive::FiftyFifty { "50/50 na próxima 5★".into() } else { label }, c));
    }
    lines.push((format!("No máximo mais {} · {} Astrite", tiros(left), fmt_thousands((left * ASTRITE) as u64)), TEXT));
    lines.push((format!("4★ em {} de {}", fs.pity4, convene::PITY4), rarity_color(4)));
    if have > 0 {
        lines.push((if have >= left { format!("Seus {} chegam ao pity máximo", tiros(have)) } else { format!("Seus {} vão até o {}º", tiros(have), fs.pity5 + have) }, MUTED));
    }
    b.lines(at, &lines);
}

/// A régua de tiros: do primeiro depois de uma 5★ até o pity máximo.
struct Ruler<'a> {
    n: usize,
    /// Os tiros já dados, em ordem.
    tail: &'a [(u8, String, String)],
    /// O banner em andamento; sem ele a régua é só a escala.
    now: Option<&'a PoolStats>,
    /// As 5★ que já saíram, da mais nova para a mais antiga.
    past: Vec<&'a FiveStar>,
    avg: Option<f64>,
    /// Tiros que dá para fazer com o que está no planejador.
    have: u32,
}

/// Altura dos traços: 3★, 4★ e o próximo tiro.
const BAR: [f32; 3] = [11.0, 18.0, 22.0];

impl Ruler<'_> {
    /// Pinta com a base no lugar de sempre e devolve onde ela começa em cima.
    fn paint(&self, ui: &egui::Ui, cx: &mut Ctx, s: &mut ConveneState, b: &Block, now: f64) -> f32 {
        let (x0, x1) = b.span();
        let base = b.hero.bottom() - FOOT;
        let cw = (x1 - x0) / self.n as f32;
        let bar = |i: usize, h: f32| Rect::from_min_max(pos2(x0 + i as f32 * cw, base - h), pos2(x0 + i as f32 * cw + (cw - 2.0).max(cw * 0.6), base));
        let p = b.p;
        let live = b.a > 0.6;

        // Onda: cada traço cresce um pouco depois do anterior (todos em ~0,5 s).
        let (from, t0) = s.wave.filter(|_| self.now.is_some()).unwrap_or((usize::MAX, 0.0));
        let step = (0.5 / self.tail.len().saturating_sub(from).max(1) as f64).min(0.03);
        let grown = |i: usize| if i < from { 1.0 } else { crate::motion::ease_out(((now - t0 - (i - from) as f64 * step) / 0.2).clamp(0.0, 1.0) as f32) };
        if self.now.is_some() && s.wave.is_some() {
            if now - t0 > 0.75 {
                s.wave = None;
            } else {
                ui.ctx().request_repaint();
            }
        }

        let still = theme::reduced(ui.ctx());
        for i in 0..self.n {
            let k = grown(i);
            let mut tip = None;
            match self.tail.get(i) {
                Some((4, kind, rid)) => {
                    p.rect_filled(bar(i, BAR[1] * k), 1.0, b.col(rarity_color(4)));
                    tip = Some(format!("Tiro {} desde a última 5★\n{} · 4★", i + 1, item_art(cx.store, kind, rid, "", false).name));
                }
                Some(_) => {
                    p.rect_filled(bar(i, BAR[0] * k), 1.0, b.col(STAR.gamma_multiply(0.42)));
                    tip = Some(format!("Tiro {} desde a última 5★\n3★", i + 1));
                }
                None => {
                    if let Some(ps) = self.now.filter(|_| i == self.tail.len()) {
                        // O próximo tiro respira devagar.
                        let pulse = if still { 1.0 } else { 0.72 + 0.28 * (now * 2.4).sin() as f32 };
                        p.rect_filled(bar(i, BAR[2] * k), 1.0, b.col(STAR.gamma_multiply(pulse)));
                        tip = Some(if ps.next == NextFive::Guaranteed { format!("Tiro {}, o próximo\nSe vier 5★, é a do destaque (garantido)", i + 1) } else { format!("Tiro {}, o próximo", i + 1) });
                    } else {
                        // Até onde o planejador chega, um degrau acima do resto.
                        let reach = self.now.is_some() && i < self.tail.len() + self.have as usize;
                        p.rect_filled(bar(i, if reach { 7.0 } else { 3.0 }), 1.0, b.col(STAR.gamma_multiply(if reach { 0.5 } else { 0.22 })));
                        if self.now.is_some() {
                            tip = Some(match (i + 1 == self.n, reach) {
                                (true, _) => format!("Tiro {}\nPity máximo: 5★ certa", i + 1),
                                (_, true) => format!("Tiro {}\nO que você tem chega aqui", i + 1),
                                _ => format!("Tiro {}", i + 1),
                            });
                        }
                    }
                }
            }
            if let Some(tip) = tip.filter(|_| live) {
                let r = Rect::from_min_max(pos2(x0 + i as f32 * cw, base - BAR[2]), pos2(x0 + (i + 1) as f32 * cw, base + 3.0));
                line_tip(ui.interact(r, ui.scope_id().with(("convene_shot", i)), Sense::hover()), &tip);
            }
        }
        if self.now.is_some() && self.tail.len() < self.n && !still {
            crate::motion::ambient(ui.ctx(), 33);
        }

        // Números embaixo; o da média ganha dos que ficariam colados nele.
        let ty = base + 6.0;
        let font = FontId::proportional(11.0);
        let mut taken = Rect::NOTHING;
        if let Some(avg) = self.avg {
            let x = x0 + (avg as f32).clamp(0.0, self.n as f32) * cw;
            p.line_segment([pos2(x, base - BAR[2] - 4.0), pos2(x, base + 4.0)], Stroke::new(1.0, b.col(STAR.gamma_multiply(0.8))));
            let g = p.layout_no_wrap(format!("sua média {avg:.0}"), font.clone(), b.col(TEXT));
            let w = g.size().x;
            let r = Rect::from_min_size(pos2((x - w / 2.0).clamp(x0, x1 - w), ty), g.size());
            p.galley(r.min, g, TEXT);
            taken = r.expand2(vec2(8.0, 0.0));
        }
        for v in (0..=self.n).step_by(if b.narrow { 20 } else { 10 }).skip(1) {
            let g = p.layout_no_wrap(v.to_string(), font.clone(), b.col(MUTED));
            let r = Rect::from_min_size(pos2((bar(v - 1, 0.0).center().x - g.size().x / 2.0).min(x1 - g.size().x), ty), g.size());
            if !taken.intersects(r) {
                p.galley(r.min, g, MUTED);
            }
        }

        // As 5★ passadas, no tiro em que cada uma saiu. As que se encostam sobem um andar.
        let d = if b.narrow { 22.0 } else { 28.0 };
        let past: Vec<(&FiveStar, f32)> = self.past.iter().filter_map(|f| f.cost.map(|c| (*f, bar((c.max(1) as usize - 1).min(self.n - 1), 0.0).center().x))).collect();
        let floors = stack(&past.iter().map(|x| x.1).collect::<Vec<_>>(), d + 2.0, if b.narrow { 2 } else { 3 });
        let foot = base - BAR[2] - 8.0;
        let cy = |floor: usize| foot - d / 2.0 - floor as f32 * (d + 2.0);
        for ((_, x), floor) in past.iter().zip(&floors) {
            if let Some(floor) = floor {
                p.line_segment([pos2(*x, cy(*floor)), pos2(*x, base - BAR[0])], Stroke::new(1.0, b.col(STAR.gamma_multiply(0.22))));
            }
        }
        for (i, ((f, x), floor)) in past.iter().zip(&floors).enumerate() {
            let Some(floor) = floor else { continue };
            let r = Rect::from_center_size(pos2(*x, cy(*floor)), Vec2::splat(d));
            face(ui, cx, s, b, f, r, ("convene_past", i), self.now.is_none());
        }
        match floors.iter().flatten().max() {
            Some(top) => cy(*top) - d / 2.0 - 2.0,
            None => foot,
        }
    }
}

/// O andar de cada retrato na régua: o primeiro em que ele não encosta em ninguém. Vêm da mais nova para a
/// mais antiga; quem não cabe fica de fora (a aba 5★ obtidas tem todas).
pub(super) fn stack(xs: &[f32], d: f32, floors: usize) -> Vec<Option<usize>> {
    let mut rows = vec![Vec::<f32>::new(); floors];
    xs.iter()
        .map(|x| {
            let at = rows.iter().position(|r| r.iter().all(|o| (o - x).abs() >= d))?;
            rows[at].push(*x);
            Some(at)
        })
        .collect()
}

/// Retrato de uma 5★ no topo: Ressonante vai para o banner; a que já está nele, e as armas, abrem a ficha.
#[allow(clippy::too_many_arguments)]
fn face(ui: &egui::Ui, cx: &mut Ctx, s: &mut ConveneState, b: &Block, f: &FiveStar, r: Rect, salt: (&'static str, usize), pool: bool) {
    let art = item_art(cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, false);
    let shown = b.shown.as_deref() == Some(f.pull.fingerprint.as_str());
    let resp = ui.interact(r, ui.scope_id().with(salt), if b.a > 0.6 { Sense::click() } else { Sense::hover() });
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let ring = if f.fifty_fifty == Some(FiftyFifty::Lost) { LAMENT } else { mix(LINE_STRONG, STAR, hov) };
    paint_face(b.p, &art, r, if shown { STAR } else { ring }, b.a);
    if shown {
        b.p.circle_stroke(r.center(), r.width() / 2.0 + 2.0, Stroke::new(1.0, b.col(STAR)));
    }
    let mut body = f.cost.map_or("Custo desconhecido".to_string(), |c| format!("Saiu no tiro {c}"));
    if let Some((l, _)) = fifty_label(f.fifty_fifty) {
        body.push_str(&format!(" · {l}"));
    }
    if pool {
        if let Some(p) = s.accounts.get(s.sel).and_then(|a| a.pool(f.pull.pool_type)) {
            body.push_str(&format!("\n{}", p.short_name));
        }
    }
    body.push_str(&format!("{}{}", if pool { " · " } else { "\n" }, date_br(&f.pull.obtained_at).0));
    let to_banner = !art.weapon && !shown;
    let resp = rich_tip(resp, None, &art.name, &body, Some(if to_banner { "Clique para pôr no banner" } else { "Clique para abrir a ficha" }));
    if resp.clicked() {
        if to_banner {
            let acc = s.accounts[s.sel.min(s.accounts.len() - 1)].clone();
            s.star = acc.fives.iter().filter(|x| x.star.pull.resource_type != "weapon").position(|x| x.star.pull.fingerprint == f.pull.fingerprint);
        } else {
            open_item(cx, ui.ctx(), &f.pull.resource_type, &f.pull.resource_id, r, if art.weapon { 0.0 } else { r.width() / 2.0 });
        }
    }
}

/// Quem está no banner: o nome (abre a ficha), o que ela custou e as setas para as outras.
#[allow(clippy::too_many_arguments)]
fn credit(ui: &egui::Ui, cx: &mut Ctx, s: &mut ConveneState, p: &Painter, (star, f, at, n): (&Star, &Five, usize, usize), hero: Rect, eye: Pos2, a: f32) {
    let narrow = hero.width() < NARROW;
    let live = a > 0.6;
    let mut line = vec![];
    if let Some(e) = star.art.element.as_ref().filter(|_| !narrow) {
        line.push(e.clone());
    }
    if let Some(c) = f.star.cost {
        line.push(tiros(c));
    }
    if let Some((l, _)) = fifty_label(f.star.fifty_fifty) {
        line.push(l.into());
    }
    line.push(date_br(&f.star.pull.obtained_at).0);
    const B: f32 = 30.0;
    let arrows = if n > 1 { 2.0 * B + S1 + S3 } else { 0.0 };
    let nf = FontId::new(if narrow { 19.0 } else { 24.0 }, theme::strong());
    let name = p.layout_no_wrap(star.art.name.clone(), nf.clone(), STAR);
    let sub = p.layout_no_wrap(line.join(" · "), FontId::proportional(FS_CONTROL), TEXT);
    let (at_name, at_sub) = if narrow {
        let x = hero.left() + S5;
        (pos2(x, hero.top() + HERO_MIN / 2.0 - name.size().y / 2.0), pos2(x, hero.top() + HERO_MIN / 2.0 + 19.0))
    } else {
        let x = hero.right() - S5 - arrows;
        let y = hero.bottom() - 28.0 - sub.size().y;
        (pos2(x - name.size().x, y - name.size().y - 1.0), pos2(x - sub.size().x, y))
    };
    if narrow {
        // No alto da tela o véu da cena não chega.
        theme::gradient(p, Rect::from_min_max(hero.min, pos2(hero.right(), hero.top() + 92.0)), BASE.gamma_multiply(0.75 * a), BASE.gamma_multiply(0.0), false);
    }
    let hit = Rect::from_min_size(at_name, name.size());
    let resp = ui.interact(hit, ui.scope_id().with("convene_star"), if live { Sense::click() } else { Sense::hover() });
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    p.galley(at_name, name, STAR.gamma_multiply(a));
    p.line_segment([hit.left_bottom(), hit.right_bottom()], Stroke::new(1.0, STAR.gamma_multiply(a * hov * 0.7)));
    p.galley(at_sub, sub, TEXT.gamma_multiply(a));
    if action_tip(resp, "Abrir a ficha", None).clicked() {
        match star.id {
            // A própria cena viaja até a ficha.
            Some(id) if scene::has(id) => cx.actions.push(Action::Go(View::Resonator(id))),
            _ => open_item(cx, ui.ctx(), "character", &f.star.pull.resource_id, Rect::from_center_size(eye, Vec2::splat(120.0)), 60.0),
        }
    }
    if n < 2 {
        return;
    }
    let cy = if narrow { eye.y } else { (at_name.y + at_sub.y + FS_CONTROL + 4.0) / 2.0 };
    let xs = if narrow { [hero.left() + S5 + B / 2.0, hero.right() - S5 - B / 2.0] } else { [hero.right() - S5 - B * 1.5 - S1, hero.right() - S5 - B / 2.0] };
    for (i, (x, glyph, tip)) in [(xs[0], theme::icon::CHEVRON_LEFT, "A 5★ mais nova"), (xs[1], theme::icon::CHEVRON_RIGHT, "A 5★ mais antiga")].into_iter().enumerate() {
        let to = if i == 0 { at.checked_sub(1) } else { Some(at + 1).filter(|x| *x < n) };
        let r = Rect::from_center_size(pos2(x, cy), Vec2::splat(B));
        let resp = ui.interact(r, ui.scope_id().with(("convene_star_go", i)), if live && to.is_some() { Sense::click() } else { Sense::hover() });
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && to.is_some(), 0.12);
        p.rect_filled(r, R_CONTROL, mix(BASE.gamma_multiply(0.55), CONTROL, hov).gamma_multiply(a));
        p.rect_stroke(r, R_CONTROL, Stroke::new(1.0, LINE_STRONG.gamma_multiply(a)), egui::StrokeKind::Inside);
        theme::paint_icon(p, r.center(), glyph, 16.0, if to.is_some() { mix(TEXT, STAR, hov) } else { FAINT }.gamma_multiply(a));
        let Some(to) = to else { continue };
        if action_tip(resp, tip, None).clicked() {
            s.star = Some(to);
        }
    }
}

/// O resumo das outras abas: título, número, linhas ao lado e um desenho. Tudo sai dos tiros guardados.
fn summary(ui: &egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, tab: Sec, b: &Block) {
    let p = b.p;
    let (x0, x1) = b.span();
    let base = b.hero.bottom() - FOOT;
    let caption = |t: &str| {
        text_elided(p, pos2(x0, base + 6.0), t, FontId::proportional(11.0), b.col(MUTED), x1 - x0);
    };
    let fifty = |list: &mut dyn Iterator<Item = &Five>| {
        list.fold((0u32, 0u32), |(w, l), f| match f.star.fifty_fifty {
            Some(FiftyFifty::Won) => (w + 1, l),
            Some(FiftyFifty::Lost) => (w, l + 1),
            _ => (w, l),
        })
    };
    match tab {
        Sec::Fives => {
            let n = acc.fives.len();
            let (won, lost) = fifty(&mut acc.fives.iter());
            let chars = acc.fives.iter().filter(|f| f.star.pull.resource_type != "weapon").count();
            let distinct = acc.fives.iter().map(|f| f.star.pull.resource_id.as_str()).collect::<std::collections::HashSet<_>>().len();
            let mut l = vec![(format!("{} · {}", plural(chars, "Ressonante", "Ressonantes"), plural(n - chars, "arma", "armas")), TEXT)];
            if won + lost > 0 {
                l.push((format!("50/50: venceu {won} de {}", won + lost), TEXT));
            }
            if n > distinct {
                l.push((format!("{} · {}", plural(distinct, "diferente", "diferentes"), plural(n - distinct, "repetida", "repetidas")), MUTED));
            }
            // As mais novas em retrato, numa linha.
            let (d, gap) = (34.0, 6.0);
            let fit = ((x1 - x0 + gap) / (d + gap)).floor() as usize;
            for (i, f) in acc.fives.iter().take(fit).enumerate() {
                face(ui, cx, s, b, &f.star, Rect::from_min_size(pos2(x0 + i as f32 * (d + gap), base - d), Vec2::splat(d)), ("convene_top_five", i), true);
            }
            if lost > 0 {
                caption("Da mais nova para a mais antiga. Contorno vermelho: perdeu o 50/50.");
            } else if n > 0 {
                caption("Da mais nova para a mais antiga.");
            }
            let at = b.headline(if n == 0 { "Nenhuma 5★ nos tiros guardados ainda" } else { "Tudo o que já veio, em todos os banners" }, &n.to_string(), "5★", base - d - 4.0);
            b.lines(at, &l);
        }
        Sec::Luck => {
            let known: Vec<(u32, &Five)> = acc.fives.iter().filter(|f| CHART_POOLS.contains(&f.pool_type) && !f.beginner()).filter_map(|f| f.star.cost.map(|c| (c, f))).collect();
            if known.is_empty() {
                b.headline("Ainda sem 5★ com custo conhecido nos banners de destaque, arma e colaboração", "—", "tiros por 5★", base);
                return;
            }
            let avg = known.iter().map(|x| x.0 as f64).sum::<f64>() / known.len() as f64;
            let n = known.iter().map(|x| x.1.hard_pity).max().unwrap_or(80).max(1) as usize;
            let top = Ruler { n, tail: &[], now: None, past: known.iter().map(|x| &x.1.star).collect(), avg: Some(avg), have: 0 }.paint(ui, cx, s, b, 0.0);
            // O 50/50 fica no card de baixo: ele conta também as 5★ de custo desconhecido, e os dois não bateriam.
            let l = [(format!("Média de {} 5★", known.len()), TEXT), ("Fora os permanentes".to_string(), MUTED)];
            let at = b.headline("Quanto uma 5★ custa para você", &format!("{avg:.0}"), "tiros por 5★", top);
            b.lines(at, &l);
        }
        Sec::Collection => {
            let Some(lib) = cx.store.library.as_deref() else { return };
            let mut rows: [Vec<(u32, u32)>; 2] = [
                lib.resonators.iter().filter(|x| x.rarity == 5).map(|x| (x.id, x.source_order)).collect(),
                lib.weapons.iter().filter(|x| x.rarity == 5).map(|x| (x.id, x.source_order)).collect(),
            ];
            let got = [0, 1].map(|i| rows[i].iter().filter(|x| acc.copies(x.0) > 0).count());
            // Um traço por 5★ do jogo, a mais nova primeiro: aceso se já veio.
            let h = 14.0;
            for (ri, ids) in rows.iter_mut().enumerate() {
                ids.sort_by_key(|x| std::cmp::Reverse(x.1));
                let cw = (x1 - x0) / ids.len().max(1) as f32;
                for (i, (id, _)) in ids.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x0 + i as f32 * cw, base - 2.0 * h - 6.0 + ri as f32 * (h + 6.0)), vec2((cw - 2.0).max(cw * 0.6), h));
                    p.rect_filled(r, 1.0, b.col(if acc.copies(*id) > 0 { rarity_color(5) } else { STAR.gamma_multiply(0.16) }));
                }
            }
            caption("Em cima, Ressonantes; embaixo, armas. A mais nova primeiro.");
            let miss = rows[0].len() - got[0];
            let l = [
                (if miss > 0 { format!("{} {}", if miss == 1 { "Falta" } else { "Faltam" }, plural(miss, "Ressonante", "Ressonantes")) } else { "Todos os Ressonantes".into() }, TEXT),
                (format!("Armas: {} de {}", got[1], rows[1].len()), TEXT),
            ];
            let at = b.headline("Ressonantes 5★ que já vieram nos seus tiros", &got[0].to_string(), &format!("/ {}", rows[0].len()), base - 2.0 * h - 14.0);
            b.lines(at, &l);
        }
        Sec::Timeline => {
            let mut days: BTreeMap<i32, u32> = BTreeMap::new();
            for ((_, d), n) in &acc.days {
                *days.entry(*d).or_default() += n;
            }
            let (Some(first), Some(last)) = (days.keys().next().copied(), days.keys().next_back().copied()) else {
                b.headline("Sem tiros guardados", "—", "dias", base);
                return;
            };
            // Tiros por semana; a semana de uma 5★ fica dourada.
            let weeks = ((last - first) / 7 + 1) as usize;
            let mut per = vec![(0u32, false); weeks];
            for (d, n) in &days {
                per[((d - first) / 7) as usize].0 += n;
            }
            for d in acc.fives.iter().filter_map(|f| day_of(&f.star.pull.obtained_at)) {
                per[((d - first) / 7) as usize].1 = true;
            }
            let mx = per.iter().map(|x| x.0).max().unwrap_or(1).max(1) as f32;
            let (bw, h) = ((x1 - x0) / weeks as f32, 44.0);
            for (i, (n, five)) in per.iter().enumerate().filter(|(_, x)| x.0 > 0) {
                let x = x0 + i as f32 * bw;
                let r = Rect::from_min_max(pos2(x, base - (*n as f32 / mx).sqrt() * h), pos2(x + (bw - 1.5).clamp(1.0, 14.0), base));
                p.rect_filled(r, 1.0, b.col(if *five { rarity_color(5) } else { STAR.gamma_multiply(0.4) }));
            }
            p.line_segment([pos2(x0, base), pos2(x1, base)], Stroke::new(1.0, b.col(LINE_STRONG)));
            caption(&format!("Tiros por semana, de {} a {}. Dourado: veio 5★.", day_br(first), day_br(last)));
            let (bd, bn) = days.iter().max_by_key(|(d, n)| (**n, -**d)).map(|(d, n)| (*d, *n)).unwrap_or((first, 0));
            let span = last - first + 1;
            let l = [
                (format!("Dia mais cheio: {} em {}", tiros(bn), day_br(bd)), TEXT),
                (if span >= 60 { format!("{} meses de histórico", span / 30) } else { format!("{} de histórico", plural(span, "dia", "dias")) }, MUTED),
            ];
            let at = b.headline("Em quantos dias você convocou", &days.len().to_string(), if days.len() == 1 { "dia" } else { "dias" }, base - h - 4.0);
            b.lines(at, &l);
        }
        _ => {
            let total: u32 = acc.stats.iter().map(|s| s.total).sum();
            let count = acc.stats.iter().fold([0u32; 3], |t, s| [t[0] + s.count5, t[1] + s.count4, t[2] + s.count3]);
            // As raridades numa barra só, com o número de cada uma embaixo da própria cor.
            let r = Rect::from_min_max(pos2(x0, base - 12.0), pos2(x1, base));
            let mut x = r.left();
            let mut lx = r.left();
            for (n, c, label) in [(count[0], rarity_color(5), "5★"), (count[1], rarity_color(4), "4★"), (count[2], STAR.gamma_multiply(0.3), "3★")] {
                let w = r.width() * n as f32 / total.max(1) as f32;
                if n > 0 {
                    p.rect_filled(Rect::from_min_max(pos2(x, r.top()), pos2((x + w - 2.0).max(x + 2.0), r.bottom())), 1.0, b.col(c));
                }
                x += w;
                let dot = Rect::from_min_size(pos2(lx, base + 9.0), Vec2::splat(8.0));
                p.rect_filled(dot, 1.0, b.col(c));
                lx = text(p, pos2(dot.right() + 5.0, dot.center().y), Align2::LEFT_CENTER, &format!("{} {label} · {}", fmt_thousands(n as u64), pct(n, total)), FontId::proportional(11.0), b.col(MUTED)).right() + S4;
            }
            let l = [(format!("≈ {} Astrite", fmt_thousands(total as u64 * ASTRITE as u64)), TEXT), (format!("em {}", plural(acc.stats.len(), "banner", "banners")), MUTED)];
            let at = b.headline("Tudo o que está guardado", &fmt_thousands(total as u64), if total == 1 { "tiro" } else { "tiros" }, r.top() - 6.0);
            b.lines(at, &l);
        }
    }
}

/// Recolhido: uma linha com o pity de cada banner, até onde cabe.
fn strip(p: &Painter, acc: &Account, hero: Rect, a: f32) {
    let col = |c: Color32| c.gamma_multiply(a);
    let cy = hero.top() + HERO_MIN / 2.0;
    // Os botões do canto ficam livres.
    let end = hero.right() - S5 - 160.0;
    let mut x = hero.left() + S5;
    for ps in &acc.stats {
        let part = |s: &str, size: f32, fam: FontFamily, c: Color32| p.layout_no_wrap(s.to_owned(), FontId::new(size, fam), col(c));
        let tag = if ps.next == NextFive::Guaranteed { "garantido" } else { "" };
        let parts = [
            (part(&ps.pool.short_name, FS_LABEL, FontFamily::Proportional, MUTED), 7.0),
            (part(&pity_label(ps), 17.0, theme::strong(), STAR), 2.0),
            (part(&format!("/{}", ps.pool.hard_pity), FS_LABEL, FontFamily::Proportional, FAINT), if tag.is_empty() { 0.0 } else { 7.0 }),
            (part(tag, FS_LABEL, FontFamily::Proportional, rarity_color(5)), 0.0),
        ];
        let w: f32 = parts.iter().map(|(g, gap)| g.size().x + gap).sum();
        if x + w > end {
            break;
        }
        for (g, gap) in parts {
            let gw = g.size().x;
            p.galley(pos2(x, cy - g.size().y / 2.0), g, STAR);
            x += gw + gap;
        }
        x += S5;
    }
}

/// Atualizar e ⋯ (importação, contas e privacidade), sempre à mão no canto, e o andamento da importação.
#[allow(clippy::too_many_arguments)]
fn bar(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus, acc: &Account, p: &Painter, hero: Rect, narrow: bool) {
    let by = hero.top() + (HERO_MIN - 30.0) / 2.0;
    let bar = Rect::from_min_max(pos2(hero.left() + S5, by), pos2(hero.right() - S5, by + 30.0));
    // Fundo próprio: a cena pode ser clara bem neste canto.
    let plates = [p.add(egui::Shape::Noop), p.add(egui::Shape::Noop)];
    let (more, br) = ui
        .scope_builder(egui::UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            let more = icon_btn(ui, theme::icon::ELLIPSIS, "Importação, contas e privacidade", None, true);
            let label = if st.running { "Importando…".to_string() } else { with_icon(theme::icon::REFRESH, "Atualizar") };
            let resp = pill_small(ui, &label, Btn::Ghost, !st.running);
            let br = resp.rect;
            if action_tip(resp, "Importa os tiros novos do jogo (abra Convocar → Histórico no jogo antes)", None).clicked() {
                s.ctl.start(cx.store.data_dir.clone(), ImportFrom::Game, ui.ctx().clone());
            }
            (more, br)
        })
        .inner;
    for (slot, r, round) in [(plates[0], more.rect, R_CONTROL as f32), (plates[1], br, br.height() / 2.0)] {
        p.set(slot, egui::Shape::rect_filled(r, round, BASE.gamma_multiply(0.78)));
    }
    egui::Popup::menu(&more).width(340.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(340.0);
        rail_cards(ui, cx, s, st);
    });
    let status = if st.running {
        Some((st.step.clone(), MUTED))
    } else if st.error.is_some() {
        // Curto aqui; o texto inteiro fica no hover e no menu de reticências.
        Some(("A importação não deu certo · detalhes no menu ao lado".to_string(), LAMENT))
    } else if let Some(sum) = &s.last_summary {
        Some((if sum.new_pulls == 0 { "Nada novo: tudo já estava guardado".to_string() } else { plural(sum.new_pulls, "tiro novo guardado", "tiros novos guardados") }, TEXT))
    } else {
        // Mais de uma conta: de quem são estes números.
        (s.accounts.len() > 1 && !narrow).then(|| (format!("Conta {} · {}", convene::mask_id(&acc.profile.player_id), acc.profile.region), MUTED))
    };
    let Some((txt, col)) = status else { return };
    let g = if st.error.is_some() && !st.running { p.layout_job(theme::ic(theme::icon::ALERT, &txt, FS_LABEL, Some(col))) } else { p.layout_no_wrap(txt, FontId::proportional(FS_LABEL), col) };
    let w = g.size().x.min(420.0).min(br.left() - S3 - 16.0 - bar.left()).max(0.0);
    let tr = Rect::from_min_size(pos2(br.left() - S3 - w - 16.0, by), vec2(w + 16.0, 30.0));
    p.rect_filled(tr, R_CONTROL, BASE.gamma_multiply(0.7));
    p.with_clip_rect(tr).galley(pos2(tr.left() + 8.0, tr.center().y - g.size().y / 2.0), g, col);
    if let Some(e) = &st.error {
        rich_tip(ui.interact(tr, ui.scope_id().with("convene_import_err"), Sense::hover()), None, "A importação não deu certo", e, None);
    }
    if st.running {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retratos_na_regua_nao_se_encostam() {
        // O mesmo tiro sobe um andar; longe, fica embaixo; o quarto no mesmo lugar não cabe.
        assert_eq!(stack(&[100.0, 104.0, 300.0, 98.0, 102.0], 30.0, 3), vec![Some(0), Some(1), Some(0), Some(2), None]);
        let xs = [10.0, 35.0, 60.0, 41.0, 12.0];
        let at = stack(&xs, 30.0, 3);
        for i in 0..xs.len() {
            for j in 0..i {
                assert!(at[i].is_none() || at[i] != at[j] || (xs[i] - xs[j]).abs() >= 30.0);
            }
        }
    }

    #[test]
    fn o_banner_cobre_o_topo_e_a_pessoa_fica_fora_do_texto() {
        for size in [vec2(1500.0, 993.0), vec2(1040.0, 676.0), vec2(2300.0, 1390.0)] {
            let area = Rect::from_min_size(pos2(236.0, 44.0), size);
            let top = Rect::from_min_size(area.min, vec2(size.x, height(area)));
            let s = shot(top, false);
            assert!(s.face.x > top.left() + S5 + size.x * 0.54 + 60.0, "{size:?}");
            assert!((top.top() + 60.0..top.bottom() - 100.0).contains(&s.face.y));
        }
        let phone = Rect::from_min_size(Pos2::ZERO, vec2(390.0, 780.0));
        assert!((400.0..=480.0).contains(&height(phone)));
    }
}
