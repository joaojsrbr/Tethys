//! Quem está em cena no Céu. Uma figura por vez, feita de poeira (`crate::figure`), mais a que está
//! se desfazendo:
//!
//! - **em foco:** quem você selecionou;
//! - **na constelação em cena:** quem está sob o mouse, ou a estrela-guia. A poeira acompanha a roda;
//! - **protagonista:** sem ninguém em foco, quem o Céu escolheu nesta visita, e por quê ([`choose`]).
//!   Qualquer gesto fora da figura o devolve ao céu.
//!
//! A figura fica à direita (no celular, embaixo) e o mapa abre espaço para ela. Chegando ao sistema de
//! alguém (`system`), ela vem para o meio, com os anéis em volta. Clicar nela, ou Enter, abre a ficha:
//! a mesma figura voa até a arte da página, e volta de lá.
//!
//! Cada figura guarda o quanto já se formou, e não a hora em que começou: um quadro lento atrasa a
//! poeira em vez de fazê-la pular, e trocar de ideia no meio continua de onde ela está.

use super::*;
use crate::figure::{self, Look, Pose};

/// Formar a figura (s): em foco; na primeira abertura do dia (e para quem acabou de chegar na conta).
const FORM: f32 = 0.9;
const FORM_LONG: f32 = 2.4;
/// Desfazer (s).
const UNDO: f32 = 0.45;
/// Quanto o mapa espera antes de ceder ou tomar de volta o espaço da figura (s): o segundo clique de
/// um duplo clique ainda acha a estrela debaixo do mouse, e trocar de pessoa não o faz ir e vir.
const LINGER: f32 = 0.35;
/// Tamanho da arte de corpo inteiro (px), de onde sai a proporção do lugar dela.
const ART: Vec2 = vec2(524.0, 720.0);
/// No meio do sistema: altura da figura (unidades do sistema) e em que altura dela passa o plano dos
/// anéis (fração, de cima para baixo).
const TALL: f32 = 13.0;
const WAIST: f32 = 0.56;

// ---------------------------------------------------------------------------
// O protagonista
// ---------------------------------------------------------------------------

/// Por que o Céu escolheu alguém. O número é o fim do banner (unix, s), se a agenda diz.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Why {
    Arrived,
    Wished(Option<i64>),
    Debut,
    Banner(Option<i64>),
    Recent,
    Newest,
}

impl Why {
    fn text(self) -> String {
        let until = |e: Option<i64>| e.map(|e| format!(" até {}", feats::ddmm(e))).unwrap_or_default();
        match self {
            Why::Arrived => "Chegou na sua conta desde a última visita".into(),
            Why::Wished(e) => format!("Está nos seus desejos e em banner{}", until(e)),
            Why::Debut => "Estreia no jogo".into(),
            Why::Banner(e) => format!("Em banner agora{}", until(e)),
            Why::Recent => "A última ficha que você abriu".into(),
            Why::Newest => "A chegada mais recente da biblioteca".into(),
        }
    }
}

/// O que há nos seus dados para cada motivo, na ordem em que valem.
#[derive(Clone, Default, Debug)]
pub(super) struct Motives {
    pub arrived: Vec<u32>,
    pub wished: Vec<(u32, Option<i64>)>,
    pub debut: Vec<u32>,
    pub banner: Vec<(u32, Option<i64>)>,
    pub recent: Option<u32>,
    pub newest: Option<u32>,
}

/// O protagonista: o primeiro motivo com alguém. Empate muda a cada visita.
pub(super) fn choose(m: &Motives, visit: u32) -> Option<(u32, Why)> {
    fn turn<T: Copy>(v: &[T], visit: u32) -> Option<T> {
        (!v.is_empty()).then(|| v[visit as usize % v.len()])
    }
    turn(&m.arrived, visit)
        .map(|id| (id, Why::Arrived))
        .or_else(|| turn(&m.wished, visit).map(|(id, e)| (id, Why::Wished(e))))
        .or_else(|| turn(&m.debut, visit).map(|id| (id, Why::Debut)))
        .or_else(|| turn(&m.banner, visit).map(|(id, e)| (id, Why::Banner(e))))
        .or(m.recent.map(|id| (id, Why::Recent)))
        .or(m.newest.map(|id| (id, Why::Newest)))
}

fn motives(cx: &Ctx, lib: &Library, st: &SkyState, d: &feats::Data, debut: &[u32]) -> Motives {
    use tethys_sync::convene::When;
    let known = |id: &u32| lib.resonator(*id).is_some();
    let open = |r: &Resonator| match d.schedule.as_ref()?.when(r.name.get("en").map(String::as_str).unwrap_or_default(), d.now) {
        When::Open(b) => Some(b.end),
        _ => None,
    };
    let banner: Vec<(u32, Option<i64>)> = lib.resonators.iter().filter_map(|r| Some((r.id, open(r)?))).collect();
    Motives {
        arrived: d.newcomers.iter().copied().filter(known).collect(),
        wished: banner.iter().copied().filter(|b| d.wishes.contains(&b.0) && !d.roster.has(b.0)).collect(),
        debut: fresh(cx, lib, debut).into_iter().filter(|id| !st.new_seen.contains(id)).collect(),
        banner,
        recent: cx.recent.iter().copied().find(known),
        newest: lib.resonators.iter().max_by_key(|r| r.source_order).map(|r| r.id),
    }
}

// ---------------------------------------------------------------------------
// Em cena
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Fig {
    look: Look,
    /// 0 = poeira na estrela; 1 = formada.
    k: f32,
    dur: f32,
    /// Onde a figura e a estrela dela estavam no último quadro (de onde ela se desfaz).
    last: Option<Pose>,
    /// Voltando da ficha: onde a arte estava lá e há quanto tempo voa.
    back: Option<(Pose, f32)>,
}

/// A pessoa no meio do sistema dela: o centro dos anéis, a unidade deles, quanto o sistema já se
/// montou e quanto da figura se vê (de muito perto ela dá lugar aos planetas).
#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub at: Pos2,
    pub u: f32,
    pub w: f32,
    pub alpha: f32,
}

impl Stand {
    /// A silhueta: onde o clique é na pessoa, e o que passa atrás dela não se vê.
    pub fn covers(&self, q: Pos2) -> bool {
        let c = self.at - vec2(0.0, (WAIST - 0.5) * TALL * self.u);
        let d = (q - c) / vec2(TALL * 0.17 * self.u, TALL * 0.46 * self.u);
        self.alpha > 0.5 && d.x.abs().powi(3) + d.y.abs().powi(3) < 1.0
    }
}

#[derive(Clone, Default)]
pub(super) struct Cast {
    now: Option<Fig>,
    old: Option<Fig>,
    /// O protagonista desta visita, enquanto ninguém o dispensa.
    lead: Option<(u32, Why)>,
    /// Entrou agora: falta escolher o protagonista (a biblioteca pode demorar a chegar).
    choosing: bool,
    /// Voltou da ficha de alguém, e onde a arte dela estava.
    home: Option<(u32, Option<Pose>)>,
    /// Quanto do lado do mapa está aberto para a figura (0–1), e há quanto tempo a cena está como
    /// está (com alguém, ou vazia).
    room: f32,
    since: f32,
    filled: bool,
    /// Quanto a cena era de uma constelação no último quadro (`heights`).
    scene: f32,
    /// O espaço que o mapa cede de fato (0–1), e se ele está parado por causa do sistema.
    space: f32,
    held: bool,
    /// A figura já foi desenhada neste quadro (no meio do sistema, entre os anéis).
    painted: bool,
    /// Onde a figura e a legenda responderam ao mouse no último quadro.
    body: Option<Rect>,
    plate: Option<Rect>,
    /// Visitas ao Céu e o dia (desde 1970) da última abertura por extenso.
    pub visit: u32,
    pub day: u32,
}

impl Cast {
    /// O Céu abriu. `from` = a ficha de onde se volta, com o lugar da arte nela.
    pub fn enter(&mut self, from: Option<(u32, Option<Pose>)>) {
        self.old = None;
        self.now = None;
        self.home = from;
        self.choosing = self.home.is_none();
        self.lead = None;
        if self.choosing {
            self.visit = self.visit.wrapping_add(1);
        }
    }
    /// A figura está vindo da ficha.
    pub fn landing(&self) -> bool {
        self.home.is_some() || self.now.as_ref().is_some_and(|f| f.back.is_some())
    }
    /// Quem está em cena.
    pub fn id(&self) -> Option<u32> {
        self.now.as_ref().map(|f| f.look.id)
    }
    pub fn lead(&self) -> Option<u32> {
        self.lead.map(|l| l.0)
    }
    /// A figura cobre este ponto: o que está atrás dela não responde ao mouse.
    pub fn covers(&self, q: Pos2) -> bool {
        self.now.as_ref().is_some_and(|f| f.k > 0.6) && self.body.is_some_and(|r| r.contains(q))
    }
}

/// O lugar da figura e quanto o mapa cede por ela (largura; no celular, altura).
fn stage(ctx: &egui::Context, area: Rect) -> (Rect, f32) {
    if theme::compact(ctx) {
        let h = area.height() * 0.46;
        return (Rect::from_min_max(pos2(area.left(), area.bottom() - h), area.max), h * 0.86);
    }
    // Teto de altura: a arte tem 720 px. Passar muito disso a deixa mole.
    let h = (area.height() * 0.88).min(900.0 / ctx.pixels_per_point()).min(area.width() * 0.40 * ART.y / ART.x);
    let w = h * ART.x / ART.y;
    (Rect::from_min_size(pos2(area.right() - 8.0 - w, area.bottom() + h * 0.02 - h), vec2(w, h)), w * 0.86)
}

/// Antes do mapa: decide quem está em cena, anda a poeira e devolve quanto espaço o mapa cede.
pub(super) fn update(ui: &egui::Ui, cx: &Ctx, lib: &Library, st: &mut SkyState, area: Rect, hidden: bool) -> f32 {
    let ctx = ui.ctx();
    let reduced = theme::reduced(ctx);
    let (dt, down) = ui.input(|i| (i.unstable_dt.min(0.05), i.pointer.any_down()));
    let look = |id: u32| lib.resonator(id).and_then(|r| figure::look(cx.store, lib, r));

    // --- O protagonista desta visita ---
    let mut first = None;
    if st.cast.choosing {
        st.cast.choosing = false;
        let d = feats::data(ctx, cx, lib);
        let tl = chrono::line(ctx, cx, lib, &d, &meta::history(ctx, cx, lib));
        let debut = tl.debut(&lib.resonators.iter().map(|r| (r.id, r.source_order, r.rarity)).collect::<Vec<_>>());
        st.cast.lead = choose(&motives(cx, lib, st, &d, &debut), st.cast.visit);
        let today = (crate::views::convene::now_unix() / 86_400) as u32;
        let long = st.cast.day != today || st.cast.lead.is_some_and(|l| l.1 == Why::Arrived);
        st.cast.day = today;
        // As outras aberturas do dia já começam na metade.
        first = Some(if long { (0.0, FORM_LONG) } else { (0.45, FORM) });
    }
    if st.cast.lead.is_some() && (st.sel.is_some() || poked(ui, &st.cast)) {
        st.cast.lead = None;
    }

    // --- Quem deveria estar em cena ---
    // No sistema, a pessoa do meio; na constelação, quem você escolheu nela ou quem está sob o mouse.
    let scene = st.alt.w;
    let kin = |id: u32| st.alt.g.zip(st.graph.as_ref()).is_some_and(|(g, gr)| gr.groups.get(g).is_some_and(|x| x.1.contains(&id)));
    let sure = st.sys.id.filter(|_| st.sys.w > 0.0).or(st.sel.filter(|id| scene < 0.5 || kin(*id)));
    let passing = st.alt.who.filter(|_| scene > 0.0 && sure.is_none());
    let want = sure.or(passing).or(st.cast.lead()).filter(|_| !hidden);
    // Quem só está de passagem se forma com a roda; os outros, com o tempo.
    let top = if passing.is_some() { st.alt.dust() } else { 1.0 };
    if let Some((id, pose)) = st.cast.home.take() {
        if want == Some(id) {
            let k = if pose.is_some() { 1.0 } else { 0.0 };
            st.cast.now = look(id).map(|look| Fig { look, k, dur: FORM, last: None, back: pose.map(|p| (p, 0.0)) });
            st.cast.room = 1.0;
        }
    }
    if st.cast.id() != want {
        let leaving = st.cast.now.take();
        let again = st.cast.old.take_if(|o| Some(o.look.id) == want);
        st.cast.now = again.or_else(|| {
            let (k, dur) = first.unwrap_or((0.0, FORM));
            want.and_then(look).map(|look| Fig { look, k, dur, last: None, back: None })
        });
        if leaving.as_ref().is_some_and(|f| f.k > 0.0) {
            st.cast.old = leaving;
        }
        if first.is_some() {
            // Abertura: o mapa já nasce no lugar.
            st.cast.room = if st.cast.now.is_some() { 1.0 } else { 0.0 };
        }
    }

    // --- O tempo da poeira ---
    let fast = if reduced { 0.15 } else { f32::INFINITY };
    if let Some(f) = st.cast.now.as_mut() {
        if f.k < top {
            // Sem a imagem não há o que formar: a poeira espera por ela.
            if figure::ready(ctx, &f.look) {
                f.k = (f.k + dt / f.dur.min(fast)).min(top);
            }
            ctx.request_repaint();
        } else if f.k > top {
            f.k = (f.k - dt / UNDO.min(fast)).max(top);
            ctx.request_repaint();
        }
        if let Some((_, run)) = &mut f.back {
            *run += dt;
            ctx.request_repaint();
        }
    }
    if let Some(o) = st.cast.old.as_mut() {
        o.k -= dt / UNDO.min(fast);
        ctx.request_repaint();
        if o.k <= 0.0 {
            st.cast.old = None;
        }
    }

    // --- O espaço dela no mapa ---
    // Com uma constelação em cena, o espaço abre e fecha com a roda. Se a cena acaba de repente (outro
    // arranjo), ele fecha aos poucos.
    if st.cast.scene - scene > 0.3 {
        st.cast.room = st.cast.room.max(st.cast.scene);
        st.cast.since = 0.0;
    }
    st.cast.scene = scene;
    let filled = st.cast.now.is_some() && (st.sel.is_some() || st.cast.lead.is_some());
    st.cast.since = if filled == st.cast.filled { st.cast.since + dt } else { 0.0 };
    st.cast.filled = filled;
    let open = f32::from(filled);
    if st.cast.room != open {
        // Com o botão apertado o mapa não anda sozinho debaixo da mão.
        if !down && st.cast.since > LINGER {
            let a = if reduced { 1.0 } else { 1.0 - (-dt * 6.0).exp() };
            st.cast.room += (open - st.cast.room) * a;
            if (open - st.cast.room).abs() < 0.002 {
                st.cast.room = open;
            }
        }
        ctx.request_repaint();
    }
    // Os detalhes tomam o lugar da figura (o mapa abre espaço para eles por conta própria).
    let away = if reduced { f32::from(hidden) } else { ctx.animate_bool_with_time(egui::Id::unique("sky_cast_hidden"), hidden, 0.32) };
    let goal = st.cast.room.max(scene * (1.0 - away));
    // No sistema a figura está no meio, e o quadro do mapa não muda: de tão perto, qualquer ajuste dele
    // jogaria a câmera longe. Na saída, ele se acerta aos poucos.
    if st.sys.w > 0.0 {
        st.cast.held = true;
    } else if st.cast.held && !reduced && (goal - st.cast.space).abs() > 0.005 {
        st.cast.space += (goal - st.cast.space) * (1.0 - (-dt * 6.0).exp());
        ctx.request_repaint();
    } else {
        (st.cast.held, st.cast.space) = (false, goal);
    }
    stage(ctx, area).1 * st.cast.space
}

/// Um gesto fora da figura: o protagonista volta para o céu.
fn poked(ui: &egui::Ui, cast: &Cast) -> bool {
    ui.input(|i| {
        let away = |q: Pos2| ![cast.body, cast.plate].iter().flatten().any(|r| r.contains(q));
        let press = i.pointer.any_pressed() && i.pointer.interact_pos().is_none_or(away);
        let key = i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, key, .. } if !matches!(key, egui::Key::Enter | egui::Key::Tab)));
        press || key || i.smooth_scroll_delta != Vec2::ZERO || (i.zoom_delta() - 1.0).abs() > 1e-3
    })
}

/// Depois do mapa: a figura que sai, a que está em cena e a legenda dela. `bare` = sem legenda (a
/// captura do céu). Devolve o lugar da legenda.
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, now: f64, bare: bool) -> Option<Rect> {
    let ctx = ui.ctx().clone();
    let t = now as f32;
    let (slot, _) = stage(&ctx, area);
    let p = ui.painter_at(area);
    if let Some((o, last)) = st.cast.old.as_ref().and_then(|o| Some((o, o.last?))) {
        let star = handoff::star_at(&ctx, o.look.id).unwrap_or(last.star);
        figure::paint(&p, area, &o.look, &Pose { star, k: o.k.min(last.k), ..last }, t);
    }
    if !std::mem::take(&mut st.cast.painted) {
        figure_now(&p, st, area, None, t);
    }
    st.cast.body = None;
    st.cast.plate = None;
    let f = st.cast.now.as_ref()?;
    let (look, k, flying) = (f.look.clone(), f.k, f.back.is_some());
    // Formada, ela continua se desfazendo devagar pela borda.
    if !theme::reduced(&ctx) {
        crate::motion::ambient(&ctx, 33);
    }
    // No sistema, o nome e o que fazer estão junto dos anéis.
    if bare || st.sys.w > 0.3 {
        return None;
    }
    let r = lib.resonator(look.id)?;
    let shown = if flying { 0.0 } else { figure::smooth((k - 0.35) / 0.4) } * (1.0 - figure::smooth(st.sys.w / 0.3));
    let plate = legend(ui, cx, lib, st, r, &look, slot, area, shown, now);
    let body = Rect::from_min_max(pos2(slot.left() + slot.width() * 0.2, slot.top() + slot.height() * 0.1), pos2(slot.right() - slot.width() * 0.2, plate.top() - 6.0));
    if k > 0.6 && st.game.is_none() && st.sys.w < 0.1 {
        let resp = ui.interact(body, egui::Id::unique("sky_figure"), Sense::click());
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            open_sheet(st, cx, look.id, now);
        }
        st.cast.body = Some(body);
    }
    st.cast.plate = Some(plate);
    Some(plate)
}

/// Desenha a figura em cena no lugar dela neste quadro. O sistema chama isto entre a metade de trás e a
/// da frente dos anéis (`stand`), e aí ela não é desenhada de novo por cima.
pub(super) fn figure_now(p: &egui::Painter, st: &mut SkyState, area: Rect, stand: Option<Stand>, t: f32) -> bool {
    let ctx = p.ctx().clone();
    let (slot, _) = stage(&ctx, area);
    st.cast.painted |= stand.is_some();
    let Some(f) = st.cast.now.as_mut() else { return false };
    let star = handoff::star_at(&ctx, f.look.id).or(f.last.map(|l| l.star)).unwrap_or(slot.center());
    let mut pose = Pose { rect: f.look.fit(slot), star, k: f.k, alpha: 1.0, floor: None, left: figure::LEFT_SKY };
    if let Some(s) = stand {
        // Do lado do mapa para o meio dos anéis.
        let size = ART * (TALL * s.u / ART.y);
        let mid = f.look.fit(Rect::from_min_size(s.at - vec2(size.x * 0.5, size.y * WAIST), size));
        let e = figure::smooth(s.w * 1.4);
        pose.rect = Rect::from_min_max(pose.rect.min.lerp(mid.min, e), pose.rect.max.lerp(mid.max, e));
        (pose.star, pose.alpha) = (s.at, s.alpha);
    }
    if let Some((from, run)) = f.back {
        match figure::back(&ctx, &from, &pose, run) {
            Some(q) => pose = q,
            None => f.back = None,
        }
    }
    f.last = Some(pose);
    let ready = figure::ready(&ctx, &f.look);
    figure::paint(p, area, &f.look, &pose, t);
    figure::seat(&ctx, f.look.id, pose);
    ready
}

/// Aos pés da figura: o nome, por que ela está ali (ou de onde é) e o que dá para fazer.
#[allow(clippy::too_many_arguments)]
fn legend(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, r: &Resonator, look: &Look, slot: Rect, area: Rect, a: f32, now: f64) -> Rect {
    let compact = theme::compact(ui.ctx());
    let p = ui.painter_at(area);
    let cx_x = slot.center().x;
    let wide = slot.width() * 0.86;
    let fit = |text: &str, sizes: &[f32]| {
        let one = |s: f32| p.layout_no_wrap(text.to_owned(), FontId::new(s, theme::display()), STAR);
        sizes.iter().map(|s| one(*s)).find(|g| g.size().x <= wide).unwrap_or_else(|| one(sizes[sizes.len() - 1]))
    };
    let name = fit(loc(&r.name), if compact { &[30.0, 24.0, 20.0] } else { &[42.0, 34.0, 28.0, 22.0] });
    let what = match st.cast.lead.filter(|l| l.0 == r.id) {
        Some((_, why)) => why.text(),
        None => {
            let el = element(lib, r.element_id).map(|e| loc(&e.name)).unwrap_or("—");
            let home = st.graph.as_ref().and_then(|g| g.groups.iter().find(|x| x.1.contains(&r.id)));
            let home = home.map(|x| format!(" · {}{}", if x.0 == r.id { "estrela-guia de " } else { "" }, x.2)).unwrap_or_default();
            format!("{el} · {}★{home}", r.rarity)
        }
    };
    let sub = p.layout(what, FontId::proportional(FS_BODY), mix(TEXT, look.color, 0.35), wide);
    let (bh, gap) = (if compact { 40.0 } else { 32.0 }, 8.0);
    let bottom = area.bottom() - if compact { 62.0 } else { 74.0 };
    let top = bottom - bh - 14.0 - sub.size().y - 2.0 - name.size().y;
    let labels = [("Abrir ficha", 116.0), ("Detalhes", 92.0)];
    let bw: f32 = labels.iter().map(|l| l.1).sum::<f32>() + gap;
    let w = name.size().x.max(sub.size().x).max(bw) + 24.0;
    let plate = Rect::from_min_max(pos2(cx_x - w / 2.0, top - 4.0), pos2(cx_x + w / 2.0, bottom + 6.0));
    if a <= 0.0 {
        return plate;
    }
    // Um clique entre os botões não é um clique no céu.
    ui.interact(plate, egui::Id::unique("sky_plate_body"), Sense::click());
    // A noite sobe atrás das palavras: elas ficam por cima da arte.
    radial(&p, plate.center() + vec2(0.0, 10.0), vec2(w * 0.78, plate.height() * 0.95), with_alpha(theme::hex_color("#05070E").unwrap_or(BASE), 0.82 * a));
    let y = top + 8.0 * (1.0 - a);
    p.galley(pos2(cx_x - name.size().x / 2.0, y), name.clone(), with_alpha(STAR, a));
    p.galley(pos2(cx_x - sub.size().x / 2.0, y + name.size().y + 2.0), sub, with_alpha(TEXT, a));
    let mut x = cx_x - bw / 2.0;
    for (j, (label, bw)) in labels.into_iter().enumerate() {
        let b = Rect::from_min_size(pos2(x, bottom - bh), vec2(bw, bh));
        x += bw + gap;
        let resp = ui.interact(b, egui::Id::unique(("sky_plate", j)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        if j == 0 {
            p.rect_filled(b, 9.0, with_alpha(STAR, (0.90 + 0.10 * hov) * a));
            p.text(b.center(), Align2::CENTER_CENTER, label, FontId::new(FS_CONTROL, theme::strong()), with_alpha(ON_SKY, a));
        } else {
            p.rect(b, 9.0, with_alpha(mix(CONTROL, STAR, 0.08 * hov), 0.82 * a), Stroke::new(1.0, with_alpha(LINE_STRONG, a)), egui::StrokeKind::Inside);
            p.text(b.center(), Align2::CENTER_CENTER, label, FontId::proportional(FS_CONTROL), with_alpha(mix(TEXT, STAR, hov), a));
        }
        crate::motion::focus_ring(ui, &resp, b, 9);
        let (tip, key) = if j == 0 { (format!("Abrir a ficha de {}", loc(&r.name)), "Enter") } else { ("Relações, times e materiais".to_string(), "M") };
        if super::action_tip(resp, &tip, Some(key)).clicked() {
            if j == 0 {
                open_sheet(st, cx, r.id, now);
            } else {
                st.select(Some(r.id), now);
                st.details = true;
            }
        }
    }
    plate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Motives {
        Motives { arrived: vec![1, 2], wished: vec![(3, Some(0))], debut: vec![4], banner: vec![(3, Some(0)), (5, None)], recent: Some(6), newest: Some(7) }
    }

    #[test]
    fn vale_o_primeiro_motivo_que_existir() {
        let mut m = all();
        assert_eq!(choose(&m, 0), Some((1, Why::Arrived)));
        m.arrived.clear();
        assert_eq!(choose(&m, 0), Some((3, Why::Wished(Some(0)))));
        m.wished.clear();
        assert_eq!(choose(&m, 0), Some((4, Why::Debut)));
        m.debut.clear();
        assert_eq!(choose(&m, 0), Some((3, Why::Banner(Some(0)))));
        m.banner.clear();
        assert_eq!(choose(&m, 0), Some((6, Why::Recent)));
        m.recent = None;
        assert_eq!(choose(&m, 9), Some((7, Why::Newest)));
        assert_eq!(choose(&Motives::default(), 3), None, "biblioteca vazia não tem protagonista");
    }

    #[test]
    fn empate_muda_a_cada_visita() {
        let m = all();
        assert_ne!(choose(&m, 0), choose(&m, 1));
        assert_eq!(choose(&m, 0), choose(&m, 2));
    }

    #[test]
    fn o_motivo_diz_ate_quando() {
        assert_eq!(Why::Banner(Some(0)).text(), "Em banner agora até 01/01");
        assert_eq!(Why::Banner(None).text(), "Em banner agora");
    }
}
