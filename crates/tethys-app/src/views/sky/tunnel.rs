//! Arranjo Tempo: um túnel de anéis de luz, um por versão do jogo, com quem estreou nela na borda.
//!
//! Hoje está na frente; o passado, ao fundo. A roda (ou o arrasto) anda pelo túnel: o anel da frente
//! passa pela câmera e o próximo se abre. A régua embaixo é a mesma viagem em datas: mexer num move o
//! outro, e o ▶ dela toca o jogo do primeiro banner até hoje.
//!
//! As datas são só as da agenda de banners. Quem não tem banner com data (4★, Rover, o banner padrão e
//! os de colaboração) fica no último anel, que diz isso; quem acabou de chegar e a agenda ainda não
//! trouxe fica no primeiro. Nada é deduzido da ordem da fonte.

use super::*;

/// Quanto um anel encolhe por versão de distância.
const SHRINK: f32 = 0.6;
/// Quanto cada anel está girado em relação ao da frente (rad): as pessoas descem em espiral.
const TWIST: f32 = 0.5;
/// Versões por ponto de roda e de arrasto.
const WHEEL: f32 = 0.011;
const DRAG: f32 = 0.0065;
/// Parado por tanto tempo (s), o passeio encosta na versão mais perto.
const REST: f32 = 0.22;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// Ainda vai abrir, ou já está na biblioteca e a agenda não tem a data.
    Soon,
    Dated,
    Undated,
}

/// Um anel: uma versão e quem estreou nela.
#[derive(Clone, Debug)]
pub(super) struct Ring {
    pub kind: Kind,
    pub title: String,
    pub sub: String,
    /// Os banners da versão, para a dica.
    pub story: String,
    pub ids: Vec<u32>,
    /// A data da régua com este anel na frente (unix, s): todos dele já chegaram.
    pub at: i64,
}

/// Os anéis, do mais novo ao mais antigo, e qual deles é o de hoje.
#[derive(Clone, Debug, Default)]
pub(super) struct Rings {
    pub list: Vec<Ring>,
    pub home: usize,
}

impl Rings {
    /// Em que anel está `id`.
    pub fn of(&self, id: u32) -> Option<usize> {
        self.list.iter().position(|r| r.ids.contains(&id))
    }

    fn last(&self) -> f32 {
        self.list.len().saturating_sub(1) as f32
    }

    /// A data de quem está em `w` (em anéis, com fração).
    pub fn date(&self, w: f32) -> f64 {
        let Some(last) = self.list.len().checked_sub(1) else { return 0.0 };
        let w = w.clamp(self.home as f32, last as f32);
        let i = (w.floor() as usize).min(last);
        let j = (i + 1).min(last);
        let (a, b) = (self.list[i].at as f64, self.list[j].at as f64);
        a + (b - a) * (w - i as f32) as f64
    }

    /// O caminho de volta: onde se está no túnel numa data.
    pub fn walk(&self, t: f64) -> f32 {
        for i in self.home..self.list.len().saturating_sub(1) {
            let (a, b) = (self.list[i].at as f64, self.list[i + 1].at as f64);
            if t >= b && a > b {
                return i as f32 + ((a - t) / (a - b)).clamp(0.0, 1.0) as f32;
            }
        }
        self.last().max(self.home as f32)
    }
}

/// Uma versão da agenda: do primeiro banner ao fim do último, o nome, quem estreou (e quando) e a lista
/// de banners para a dica.
type Version = (i64, i64, String, Vec<(i64, u32)>, Vec<String>);

/// Monta os anéis. `lib` = (id, nome, ordem na fonte, raridade).
pub(super) fn rings(l: &chrono::Line, lib: &[(u32, String, u32, u8)]) -> Rings {
    let name = |id: u32| lib.iter().find(|x| x.0 == id).map(|x| x.1.clone());
    let mut dated: Vec<Version> = vec![];
    for b in &l.bands {
        let k = match dated.iter().position(|d| d.2 == b.version) {
            Some(k) => k,
            None => {
                dated.push((b.start, b.end, b.version.clone(), vec![], vec![]));
                dated.len() - 1
            }
        };
        let d = &mut dated[k];
        d.0 = d.0.min(b.start);
        d.1 = d.1.max(b.end);
        let debut = b.id.is_some_and(|id| l.arrival.get(&id) == Some(&b.start));
        let who = b.id.and_then(name).unwrap_or_else(|| b.featured.clone());
        d.4.push(format!("{} · {who}{}", chrono::date_txt(b.start), if debut { ", estreia" } else { "" }));
        if let Some(id) = b.id.filter(|id| debut && !d.3.iter().any(|x| x.1 == *id)) {
            d.3.push((b.start, id));
        }
    }
    // Só versões com estreia: uma sem ninguém seria um anel vazio.
    dated.retain(|d| !d.3.is_empty());
    dated.sort_by_key(|d| std::cmp::Reverse(d.0));
    let dates = |a: i64, b: i64| format!("{} a {}", chrono::date_txt(a), chrono::date_txt(b));
    let mut list: Vec<Ring> = vec![];
    let ring = |d: &Version, kind: Kind, at: i64| Ring { kind, title: d.2.clone(), sub: dates(d.0, d.1), story: d.4.join("\n"), ids: d.3.iter().map(|x| x.1).collect(), at };
    for d in dated.iter().filter(|d| d.0 > l.t1) {
        list.push(ring(d, Kind::Soon, l.t1));
    }
    let coming: Vec<u32> = l.debut(&lib.iter().map(|x| (x.0, x.2, x.3)).collect::<Vec<_>>()).into_iter().filter(|id| !l.arrival.contains_key(id)).collect();
    let mut home = list.len();
    if !coming.is_empty() && !dated.is_empty() {
        list.push(Ring { kind: Kind::Soon, title: "Chegando".into(), sub: "a agenda de banners ainda não tem a data".into(), story: String::new(), ids: coming.clone(), at: l.t1 });
    }
    for (k, d) in dated.iter().filter(|d| d.0 <= l.t1).enumerate() {
        // Hoje é o anel da frente; nos outros, o dia em que o último dele chegou.
        let at = if k == 0 && list.len() == home { l.t1 } else { d.3.iter().map(|x| x.0).max().unwrap_or(d.0).min(l.t1) };
        list.push(ring(d, Kind::Dated, at));
    }
    let rest: Vec<u32> = lib.iter().map(|x| x.0).filter(|id| !l.arrival.contains_key(id) && !list.iter().any(|r| r.ids.contains(id))).collect();
    if !rest.is_empty() {
        let (title, sub) = if dated.is_empty() { ("Sem agenda", "Baixe a agenda em Convocações para separar por versão") } else { ("Sem data", "A agenda só data os 5★ em destaque") };
        list.push(Ring { kind: Kind::Undated, title: title.into(), sub: sub.into(), story: "4★, Rover e quem vem do banner padrão ou de colaboração não têm banner com data na agenda.".into(), ids: rest, at: l.t0 });
    }
    home = home.min(list.len().saturating_sub(1));
    Rings { list, home }
}

/// Os anéis, refeitos só quando a linha do tempo muda.
pub(super) fn cached(ctx: &egui::Context, l: &Arc<chrono::Line>, lib: &Library) -> Arc<Rings> {
    let id = egui::Id::unique("sky_tunnel_rings");
    let key = (Arc::as_ptr(l) as usize, lib.resonators.len());
    if let Some((k, r)) = ctx.data(|d| d.get_temp::<((usize, usize), Arc<Rings>)>(id)) {
        if k == key {
            return r;
        }
    }
    let mut order: Vec<&Resonator> = lib.resonators.iter().collect();
    order.sort_by_key(|r| r.source_order);
    let r = Arc::new(rings(l, &order.iter().map(|r| (r.id, loc(&r.name).to_string(), r.source_order, r.rarity)).collect::<Vec<_>>()));
    ctx.data_mut(|d| d.insert_temp(id, (key, r.clone())));
    r
}

/// Onde a pessoa está no túnel.
#[derive(Clone, Debug, Default)]
pub(super) struct Walk {
    /// Para onde vai e onde está, em anéis.
    pub to: f32,
    pub at: f32,
    /// Velocidade mostrada (anéis por segundo) e o giro que o arrasto deu.
    v: f32,
    spin: f32,
    /// A última data que saiu daqui: outra na régua é a régua mandando.
    fed: f64,
    /// Segundos desde o último gesto, e se ele foi daqui (só então encosta num anel).
    idle: f32,
    mine: bool,
    lean: Vec2,
}

impl Walk {
    /// A mão anda `d` anéis (positivo = para o passado).
    pub fn push(&mut self, d: f32) {
        self.to += d;
        self.idle = 0.0;
        self.mine = true;
    }

    pub fn wheel(&mut self, dy: f32) {
        self.push(dy * WHEEL);
    }

    pub fn drag(&mut self, d: Vec2) {
        self.push(d.y * DRAG);
        self.spin += d.x * 0.0035;
    }

    /// A régua está em `t` e daqui em diante quem manda é o passeio.
    pub fn sync(&mut self, t: f64) {
        self.fed = t;
    }

    /// Vai até um anel inteiro.
    pub fn go(&mut self, ring: usize) {
        self.to = ring as f32;
        self.idle = REST;
        self.mine = true;
    }

    /// Avança um quadro. `date` é a data da régua, e volta a data que ela deve mostrar. Devolve se
    /// ainda há movimento.
    pub fn step(&mut self, r: &Rings, date: &mut f64, held: bool, dt: f32, reduced: bool) -> bool {
        if (*date - self.fed).abs() > 1.0 {
            self.to = r.walk(*date);
            self.mine = false;
        }
        self.to = self.to.clamp(0.0, r.last());
        self.idle = if held { 0.0 } else { self.idle + dt };
        if self.mine {
            if self.idle >= REST {
                self.to = self.to.round();
            }
            *date = r.date(self.to);
        }
        self.fed = *date;
        let was = self.at;
        self.at += (self.to - self.at) * if reduced { 1.0 } else { 1.0 - (-dt * 7.5).exp() };
        if (self.to - self.at).abs() < 0.0008 {
            self.at = self.to;
        }
        let v = if reduced { 0.0 } else { (self.at - was) / dt.max(1.0 / 240.0) };
        self.v += (v - self.v) * 0.3;
        if self.v.abs() < 0.01 {
            self.v = 0.0;
        }
        self.at != self.to || self.v != 0.0 || (self.mine && self.idle < REST)
    }

    /// O fundo do túnel pende de leve para o lado do mouse. Devolve se ainda se move.
    pub fn look(&mut self, to: Vec2, dt: f32) -> bool {
        self.lean += (to - self.lean) * (1.0 - (-dt * 5.0).exp());
        (to - self.lean).length() > 0.3
    }
}

/// A boca do túnel no quadro: o centro e os raios do anel da frente, e o tamanho de um rosto nele.
#[derive(Clone, Copy)]
pub(super) struct Mouth {
    c: Pos2,
    rim: Vec2,
    face: f32,
    lean: Vec2,
}

impl Mouth {
    pub fn new(plot: Rect, w: &Walk) -> Self {
        let room = Rect::from_min_max(plot.min, pos2(plot.right(), (plot.bottom() - stage::ruler(plot)).max(plot.top() + 60.0)));
        // Rosto e nome cabem fora da borda, também embaixo, onde está a régua.
        let ry = ((room.height() - 124.0) * 0.5).min(room.width() * 0.52).max(40.0);
        let rx = ((room.width() - 96.0) * 0.5).min(ry * 1.8).max(40.0);
        let face = (ry * 0.17).min(rx * 0.24).clamp(18.0, 52.0);
        Self { c: room.center(), rim: vec2(rx, ry), face, lean: w.lean }
    }

    fn scale(d: f32) -> f32 {
        SHRINK.powf(d)
    }

    /// Um ponto na borda do anel a `d` versões da câmera.
    fn at(&self, d: f32, ang: f32) -> Pos2 {
        self.mid(d) + vec2(ang.cos() * self.rim.x, ang.sin() * self.rim.y) * Self::scale(d)
    }

    /// O meio do anel.
    fn mid(&self, d: f32) -> Pos2 {
        self.c + self.lean * (1.0 - Self::scale(d)).max(-0.6)
    }

    /// O ângulo em que a pessoa `j` de `n` está, com o anel girado em `spin`. A distância entre vizinhas é
    /// a mesma pela borda toda: por ângulo, elas se apertariam nas pontas da elipse.
    fn turn(&self, j: usize, n: usize, spin: f32) -> f32 {
        const STEPS: usize = 24;
        let a = seat(j, n) + spin;
        let quarter = (a / FRAC_PI_2).floor();
        // Do lado (ângulo 0 ou π) até o alto ou o pé: cada quarto é o espelho do anterior.
        let (part, back) = (a / FRAC_PI_2 - quarter, quarter.rem_euclid(2.0) > 0.5);
        let want = if back { 1.0 - part } else { part };
        let h = FRAC_PI_2 / STEPS as f32;
        let len = |i: usize| {
            let t = (i as f32 + 0.5) * h;
            (t.sin() * self.rim.x).hypot(t.cos() * self.rim.y)
        };
        let mut left = want * (0..STEPS).map(len).sum::<f32>();
        let mut t = 0.0;
        for i in 0..STEPS {
            let l = len(i);
            t += h * (left / l).clamp(0.0, 1.0);
            left -= l;
        }
        quarter * FRAC_PI_2 + if back { FRAC_PI_2 - t } else { t }
    }

    /// Raio do rosto num anel de `n` pessoas: elas não se tocam na borda.
    fn face(&self, n: usize) -> f32 {
        self.face.min(PI * (self.rim.x + self.rim.y) / n.max(1) as f32 * 0.36)
    }
}

/// Quanto se vê de um anel a `d` versões: o que passa pela câmera some, o muito longe também.
fn seen(d: f32) -> f32 {
    (1.0 - smooth((-d - 0.12) / 0.6)) * (1.0 - smooth((d - 2.6) / 4.8))
}

/// Ângulo da pessoa `j` de `n` na borda. O alto fica livre para o número da versão.
fn seat(j: usize, n: usize) -> f32 {
    if n == 1 {
        return PI;
    }
    let step = TAU / n as f32;
    FRAC_PI_2 + step * (j as f32 + if n.is_multiple_of(2) { 0.5 } else { 0.0 })
}

/// O lugar de cada estrela. `when` = a data da régua no passado: quem ainda não tinha chegado se apaga.
pub(super) fn spots(r: &Rings, w: &Walk, m: &Mouth, plot: Rect, l: &chrono::Line, when: Option<i64>) -> HashMap<u32, stage::Spot> {
    let mut out = HashMap::new();
    for (i, ring) in r.list.iter().enumerate() {
        let d = i as f32 - w.at;
        let (n, k) = (ring.ids.len(), Mouth::scale(d));
        // Num anel cheio os nomes se cobririam: fica quem está sob o mouse.
        let gap = PI * (m.rim.x + m.rim.y) * k / n.max(1) as f32;
        let named = smooth(1.4 - d.abs() * 2.6) * smooth((gap - 62.0) / 16.0);
        for (j, id) in ring.ids.iter().enumerate() {
            let q = m.at(d, m.turn(j, n, TWIST * d + w.spin));
            let early = when.is_some_and(|t| l.arrival.get(id).is_some_and(|a| *a > t));
            let a = seen(d) * if early { 0.35 } else { 1.0 };
            out.insert(*id, stage::Spot { u: ((q - plot.min) / plot.size()).to_pos2(), r: m.face(n) * k, face: smooth((m.face(n) * k - 3.0) / 3.0), a, name: named });
        }
    }
    out
}

/// Um anel de luz: faixa fina com a cor de cada ponto, macia dos dois lados.
fn band(p: &egui::Painter, pts: &[(Pos2, Color32)], w: f32) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let mut m = egui::Mesh::default();
    for i in 0..n {
        let (q, c) = pts[i];
        let along = pts[(i + 1) % n].0 - pts[(i + n - 1) % n].0;
        let nrm = vec2(-along.y, along.x).normalized();
        for (o, col) in [(-w - 1.0, Color32::TRANSPARENT), (-w, c), (w, c), (w + 1.0, Color32::TRANSPARENT)] {
            m.colored_vertex(q + nrm * o, col);
        }
        let (a, b) = ((i * 4) as u32, (((i + 1) % n) * 4) as u32);
        for s in 0..3 {
            m.add_triangle(a + s, a + s + 1, b + s);
            m.add_triangle(a + s + 1, b + s + 1, b + s);
        }
    }
    p.add(egui::Shape::mesh(m));
}

/// O que o túnel desenha com ele: a câmera do céu e o que está em volta.
pub(super) struct Cam<'a> {
    pub to: &'a dyn Fn(Pos2) -> Pos2,
    pub zoom: f32,
    pub reduced: bool,
}

/// Os anéis, atrás das estrelas, e o título de cada um. Devolve o anel clicado.
#[allow(clippy::too_many_arguments)]
pub(super) fn under(ui: &egui::Ui, p: &egui::Painter, r: &Rings, w: &Walk, m: &Mouth, k: f32, cam: &Cam, color: &dyn Fn(u32) -> Color32) -> Option<usize> {
    if k <= 0.01 {
        return None;
    }
    let mut picked = None;
    if !cam.reduced {
        specks(p, w, m, k, cam);
    }
    for (i, ring) in r.list.iter().enumerate().rev() {
        // Ao entrar no arranjo os anéis se abrem de trás para a frente.
        let d = i as f32 - w.at;
        let a = seen(d) * smooth(k * 1.8 - 0.8 / (1.0 + d.max(0.0)));
        if a <= 0.01 {
            continue;
        }
        let s = Mouth::scale(d);
        let n = ring.ids.len();
        let people: Vec<(f32, Color32)> = ring.ids.iter().enumerate().map(|(j, id)| (m.turn(j, n, TWIST * d + w.spin), color(*id))).collect();
        // Título: o número da versão no alto, dentro de um vão da borda.
        let word = ring.kind != Kind::Dated && !ring.title.starts_with(|c: char| c.is_ascii_digit());
        let size = (m.rim.y * if word { 0.085 } else { 0.15 } * s * cam.zoom).min(64.0).round();
        let near = smooth(1.5 - d.abs() * 2.4);
        // O último anel é cheio e não tem nada atrás: o título dele fica no meio.
        let inside = ring.kind == Kind::Undated;
        let top = (cam.to)(if inside { m.mid(d) } else { m.at(d, -FRAC_PI_2) });
        let title = (size >= 9.0).then(|| p.layout_no_wrap(ring.title.clone(), FontId::new(size, theme::display()), Color32::PLACEHOLDER));
        // Os anéis do fundo estão girados: com alguém passando pelo alto, o número dá a vez.
        let wide = (m.rim.x * s * cam.zoom).max(1.0);
        let turned = |a: f32, b: f32| ((a - b + PI).rem_euclid(TAU) - PI).abs();
        let side = people.iter().map(|x| turned(x.0, -FRAC_PI_2)).fold(PI, f32::min) * wide;
        let clear = title.as_ref().map_or(0.0, |g| if inside { near } else { smooth((side - g.size().x * 0.5 - m.face(n) * s * cam.zoom) / 14.0) });
        let gap = title.as_ref().filter(|_| !inside).map_or(0.0, |g| (g.size().x * 0.5 + size * 0.35) / wide) * clear;
        let steps = (72.0 * s.sqrt()).clamp(28.0, 110.0) as usize * 2;
        let pts: Vec<(Pos2, Color32)> = (0..steps)
            .map(|j| {
                let ang = j as f32 / steps as f32 * TAU;
                let turn = |o: f32| turned(ang, o);
                let (mut c, mut warm) = (mix(FAINT, STAR, 0.45), 0.0f32);
                for (o, col) in &people {
                    let f = (-(turn(*o) / 0.55).powi(2)).exp();
                    if f > warm {
                        (c, warm) = (mix(mix(FAINT, STAR, 0.45), *col, f), f);
                    }
                }
                let open = if gap > 0.0 { smooth((turn(-FRAC_PI_2) - gap) / 0.10) } else { 1.0 };
                ((cam.to)(m.at(d, ang)), with_alpha(c, (0.20 + 0.55 * warm) * a * open * k))
            })
            .collect();
        band(p, &pts, (0.35 + 0.75 * s) * cam.zoom.sqrt());
        let Some(g) = title.filter(|_| clear > 0.01) else { continue };
        let a = a * clear;
        let (half, tone) = (g.size() * 0.5, mix(MUTED, STAR, 0.25 + 0.75 * near));
        let tr = Rect::from_center_size(top, g.size());
        p.galley(top - half, g, with_alpha(tone, a * k));
        if near > 0.02 {
            soft_text(p, pos2(top.x, tr.bottom() + 1.0), &ring.sub, FontId::proportional(FS_LABEL), MUTED, near * a * k, m.rim.x * 1.6);
        }
        if a > 0.3 && k > 0.6 {
            let resp = ui.interact(tr.expand(6.0), egui::Id::unique(("sky_tunnel", i)), Sense::click());
            if resp.hovered() && d.abs() > 0.5 {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let kicker = super::plural(n, if ring.kind == Kind::Undated { "Resonator" } else { "estreia" }, if ring.kind == Kind::Undated { "Resonators" } else { "estreias" });
            let head = if word { ring.title.clone() } else { format!("Versão {}", ring.title) };
            let body = if ring.story.is_empty() { ring.sub.clone() } else { ring.story.clone() };
            if super::rich_tip(resp, Some(&kicker), &head, &body, (d.abs() > 0.5).then_some("Clique para ir até lá")).clicked() {
                picked = Some(i);
            }
        }
    }
    picked
}

/// Riscos de luz que só existem em movimento: dizem para que lado do tempo se está indo.
fn specks(p: &egui::Painter, w: &Walk, m: &Mouth, k: f32, cam: &Cam) {
    let go = ((w.v.abs() - 0.15) / 2.2).clamp(0.0, 1.0) * k;
    if go <= 0.01 {
        return;
    }
    const DEEP: f32 = 6.0;
    let long = (w.v * 0.085).clamp(-0.6, 0.6);
    let mut rng = Rng::new(41);
    let mut out = Vec::with_capacity(96);
    for _ in 0..96 {
        let (ang, off, z) = (rng.next() * TAU, 0.78 + 0.7 * rng.next(), rng.next() * DEEP);
        let d = (z - w.at).rem_euclid(DEEP) - 0.8;
        let at = |d: f32| (cam.to)(m.at(d, ang + TWIST * d * 0.4) + vec2(ang.cos() * m.rim.x, ang.sin() * m.rim.y) * (Mouth::scale(d) * (off - 1.0)));
        let a = go * 0.5 * smooth((d + 0.8) / 0.5) * smooth((DEEP - 0.8 - d) / 2.5);
        out.push(egui::Shape::line_segment([at(d), at(d + long)], Stroke::new(0.5 + 0.8 * Mouth::scale(d), with_alpha(STAR, a))));
    }
    p.extend(out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::convene::{BannerKind, Schedule, ScheduledBanner};

    const DAY: i64 = 86_400;

    fn lib() -> Vec<(u32, String, u32, u8)> {
        [(1, "Jiyan", 5), (2, "Chixia", 4), (3, "Camellya", 5), (4, "Lynae", 5), (5, "Anna", 5), (6, "Verina", 5)].into_iter().enumerate().map(|(k, (id, n, r))| (id, n.to_string(), if id == 6 { 0 } else { k as u32 + 1 }, r)).collect()
    }

    fn line(now: i64) -> chrono::Line {
        let b = |f: &str, start: i64, v: &str| ScheduledBanner { kind: BannerKind::Resonator, title: String::new(), featured: f.into(), rarity: 5, start, end: Some(start + 20 * DAY), version: v.into(), phase: 1, rerun: false };
        let s = Schedule { banners: vec![b("Jiyan", 100 * DAY, "1.0"), b("Camellya", 300 * DAY, "2.0"), b("Jiyan", 320 * DAY, "2.0"), b("Lynae", 500 * DAY, "3.0")], ..Default::default() };
        let names: Vec<(u32, String)> = lib().into_iter().map(|x| (x.0, x.1)).collect();
        chrono::build(&names, Some(&s), &HashMap::new(), &[], &[], now)
    }

    #[test]
    fn cada_versao_e_um_anel_e_quem_nao_tem_data_diz_isso() {
        let r = rings(&line(520 * DAY), &lib());
        let kinds: Vec<(Kind, &str, Vec<u32>)> = r.list.iter().map(|x| (x.kind, x.title.as_str(), x.ids.clone())).collect();
        assert_eq!(kinds, vec![(Kind::Soon, "Chegando", vec![5]), (Kind::Dated, "3.0", vec![4]), (Kind::Dated, "2.0", vec![3]), (Kind::Dated, "1.0", vec![1]), (Kind::Undated, "Sem data", vec![2, 6])]);
        assert_eq!(r.home, 0, "hoje é quem está chegando");
        // Antes da 3.0 abrir, ela já aparece na frente, mas hoje é a 2.0 (ou quem está chegando).
        let r = rings(&line(400 * DAY), &lib());
        assert_eq!((r.list[0].title.as_str(), r.list[0].kind), ("3.0", Kind::Soon));
        assert_eq!(r.home, 1);
        // Todos estão em algum anel, e em um só.
        let mut all: Vec<u32> = r.list.iter().flat_map(|x| x.ids.clone()).collect();
        all.sort_unstable();
        assert_eq!(all, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn a_data_e_o_passeio_sao_a_mesma_viagem() {
        let r = rings(&line(520 * DAY), &lib());
        assert_eq!(r.date(0.0), (520 * DAY) as f64);
        assert_eq!(r.date(2.0), (300 * DAY) as f64);
        for w in [0.0, 0.4, 1.0, 1.7, 2.5, 3.0] {
            assert!((r.walk(r.date(w)) - w).abs() < 1e-3, "{w}");
        }
        // Sem agenda: um anel só, sem conta de datas.
        let empty = rings(&chrono::Line::default(), &lib());
        assert_eq!((empty.list.len(), empty.home, empty.list[0].kind), (1, 0, Kind::Undated));
        assert_eq!(empty.walk(0.0), 0.0);
    }

    #[test]
    fn a_roda_encosta_numa_versao_e_a_regua_manda_quando_mexe() {
        let r = rings(&line(520 * DAY), &lib());
        let (mut w, mut t) = (Walk::default(), (520 * DAY) as f64);
        let run = |w: &mut Walk, t: &mut f64| (0..180).for_each(|_| { w.step(&r, t, false, 1.0 / 60.0, false); });
        run(&mut w, &mut t);
        w.wheel(120.0);
        run(&mut w, &mut t);
        assert_eq!((w.at, t), (1.0, r.date(1.0)), "encosta no anel, e a data vai junto");
        // Quem escolhe na régua fica exatamente no dia escolhido.
        t = (350 * DAY) as f64;
        run(&mut w, &mut t);
        assert_eq!(t, (350 * DAY) as f64);
        assert!((w.at - r.walk(t)).abs() < 1e-3 && w.at.fract() > 0.05);
        // E não passa das pontas.
        w.push(99.0);
        run(&mut w, &mut t);
        assert_eq!(w.at, 4.0);
    }

    #[test]
    fn num_anel_cheio_as_vizinhas_ficam_a_mesma_distancia() {
        for (w, h) in [(1328.0, 720.0), (350.0, 560.0)] {
            let m = Mouth::new(Rect::from_min_size(pos2(50.0, 110.0), vec2(w, h)), &Walk::default());
            for n in [3, 8, 28] {
                for spin in [0.0, 0.7, -2.3] {
                    let at: Vec<Pos2> = (0..n).map(|j| m.at(0.0, m.turn(j, n, spin))).collect();
                    let gaps: Vec<f32> = (0..n).map(|j| at[j].distance(at[(j + 1) % n])).collect();
                    let (lo, hi) = gaps.iter().fold((f32::MAX, 0.0f32), |a, g| (a.0.min(*g), a.1.max(*g)));
                    assert!(lo > m.face(n) * 2.0, "{w} {n} {spin}: se tocam ({lo})");
                    assert!(n < 28 || hi / lo < 1.08, "{w} {n} {spin}: {lo} a {hi}");
                }
            }
        }
    }

    #[test]
    fn ninguem_fica_embaixo_do_numero_da_versao() {
        for n in 1..=30 {
            for j in 0..n {
                let off = ((seat(j, n) + FRAC_PI_2 + PI).rem_euclid(TAU) - PI).abs();
                assert!(off > PI / n.max(3) as f32 * 0.9, "{j} de {n}: {off}");
            }
        }
    }
}
