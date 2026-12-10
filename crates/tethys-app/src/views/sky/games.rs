//! Minijogos do Céu, abertos por clique nos dois buracos negros. Tudo com dado real da
//! biblioteca (retrato, nome, elemento e raridade de cada Resonator); nada é inventado.
//!
//! - **Quem é essa estrela?** (clique na singularidade central): a silhueta de um Resonator e
//!   quatro nomes; a resposta revela o retrato. Dez rodadas.
//! - **Horizonte de eventos** (clique no buraco negro): estrelas caem em espiral no horizonte;
//!   resgate (clique) as do elemento pedido antes que sumam. Três vidas; o elemento pedido muda de
//!   tempos em tempos e o ritmo acelera.
//!
//! O painel nasce do ponto clicado, por cima do céu (camada da frente: o céu embaixo não recebe
//! cliques nem zoom enquanto o jogo está aberto). Esc, ✕ ou clique fora fecham.

use super::*;

/// Qual minijogo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Quiz,
    Horizon,
}

#[derive(Clone)]
pub(super) struct Game {
    kind: Kind,
    /// Ponto do clique (o painel nasce dali) e quando abriu.
    origin: Pos2,
    t0: f64,
    closing: Option<f64>,
    rng: Rng,
    play: Play,
}

#[derive(Clone)]
enum Play {
    Quiz(Quiz),
    Horizon(Horizon),
}

const QUIZ_ROUNDS: usize = 10;
const LIVES: u8 = 3;
/// Quanto tempo o elemento pedido fica antes de trocar (s).
const TARGET_EVERY: f64 = 14.0;
const COUNTDOWN: f64 = 2.4;

#[derive(Clone)]
struct Quiz {
    answer: u32,
    options: Vec<u32>,
    /// Opção escolhida e quando.
    picked: Option<(usize, f64)>,
    score: u32,
    streak: u32,
    best_streak: u32,
    /// Rodadas jogadas: quem era e se acertou.
    history: Vec<(u32, bool)>,
    done: Option<f64>,
    record: bool,
}

#[derive(Clone)]
struct Faller {
    id: u32,
    el: u32,
    ang: f32,
    t0: f64,
    dur: f32,
    spin: f32,
}

#[derive(Clone)]
struct Fx {
    at: Pos2,
    col: Color32,
    t0: f64,
    good: bool,
    id: Option<u32>,
}

#[derive(Clone)]
struct Horizon {
    start: f64,
    stars: Vec<Faller>,
    next_spawn: f64,
    target: u32,
    target_t: f64,
    lives: u8,
    score: u32,
    fx: Vec<Fx>,
    over: Option<f64>,
    /// Quando a última vida foi perdida (o contador de vidas pisca).
    hurt: f64,
    /// A partida bateu o recorde.
    record: bool,
}

fn best_id() -> egui::Id {
    egui::Id::unique("sky_game_best")
}

/// Melhor resultado de cada jogo (persistido).
fn best(ctx: &egui::Context) -> (u32, u32) {
    ctx.data_mut(|d| *d.get_persisted_mut_or(best_id(), (0u32, 0u32)))
}

fn set_best(ctx: &egui::Context, kind: Kind, v: u32) -> bool {
    let (q, h) = best(ctx);
    let (q2, h2) = match kind {
        Kind::Quiz => (q.max(v), h),
        Kind::Horizon => (q, h.max(v)),
    };
    ctx.data_mut(|d| d.insert_persisted(best_id(), (q2, h2)));
    (q2, h2) != (q, h)
}

/// Resonators que têm retrato (o jogo é visual).
fn pool(lib: &Library) -> Vec<&Resonator> {
    lib.resonators.iter().filter(|r| r.icon.is_some()).collect()
}

fn pick<T: Copy>(rng: &mut Rng, v: &[T]) -> Option<T> {
    (!v.is_empty()).then(|| v[((rng.next() * v.len() as f32) as usize).min(v.len() - 1)])
}

fn shuffle<T>(rng: &mut Rng, v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let j = ((rng.next() * (i + 1) as f32) as usize).min(i);
        v.swap(i, j);
    }
}

impl Game {
    pub(super) fn new(kind: Kind, origin: Pos2, now: f64, lib: &Library) -> Self {
        let mut rng = Rng::new((now * 1000.0) as u64 ^ 0x5EED);
        let play = match kind {
            Kind::Quiz => Play::Quiz(Quiz::new(&mut rng, lib)),
            Kind::Horizon => Play::Horizon(Horizon::new(&mut rng, lib, now)),
        };
        Self { kind, origin, t0: now, closing: None, rng, play }
    }

    fn restart(&mut self, lib: &Library, now: f64) {
        self.play = match self.kind {
            Kind::Quiz => Play::Quiz(Quiz::new(&mut self.rng, lib)),
            Kind::Horizon => Play::Horizon(Horizon::new(&mut self.rng, lib, now)),
        };
    }
}

impl Quiz {
    fn new(rng: &mut Rng, lib: &Library) -> Self {
        let mut q = Self { answer: 0, options: vec![], picked: None, score: 0, streak: 0, best_streak: 0, history: vec![], done: None, record: false };
        q.next_round(rng, lib);
        q
    }

    /// Sorteia quem é (sem repetir no jogo) e três nomes errados: até dois do mesmo elemento,
    /// para a cor do anel não entregar a resposta.
    fn next_round(&mut self, rng: &mut Rng, lib: &Library) {
        let all = pool(lib);
        let fresh: Vec<&Resonator> = all.iter().copied().filter(|r| !self.history.iter().any(|h| h.0 == r.id)).collect();
        let Some(ans) = pick(rng, if fresh.is_empty() { &all } else { &fresh }) else { return };
        let mut same: Vec<u32> = all.iter().filter(|r| r.id != ans.id && r.element_id == ans.element_id).map(|r| r.id).collect();
        let mut other: Vec<u32> = all.iter().filter(|r| r.element_id != ans.element_id).map(|r| r.id).collect();
        shuffle(rng, &mut same);
        shuffle(rng, &mut other);
        let mut opts = vec![ans.id];
        opts.extend(same.iter().take(2));
        opts.extend(other.iter().take(4 - opts.len()));
        opts.extend(same.iter().skip(2).take(4usize.saturating_sub(opts.len())));
        shuffle(rng, &mut opts);
        self.answer = ans.id;
        self.options = opts;
        self.picked = None;
    }

    fn choose(&mut self, i: usize, now: f64) {
        if self.picked.is_some() || i >= self.options.len() {
            return;
        }
        let ok = self.options[i] == self.answer;
        self.picked = Some((i, now));
        self.history.push((self.answer, ok));
        if ok {
            self.score += 1;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
        } else {
            self.streak = 0;
        }
    }

    fn advance(&mut self, ctx: &egui::Context, rng: &mut Rng, lib: &Library, now: f64) {
        if self.picked.is_none() {
            return;
        }
        if self.history.len() >= QUIZ_ROUNDS {
            self.done = Some(now);
            self.record = set_best(ctx, Kind::Quiz, self.score);
        } else {
            self.next_round(rng, lib);
        }
    }
}

impl Horizon {
    fn new(rng: &mut Rng, lib: &Library, now: f64) -> Self {
        let target = Self::elements(lib).first().copied().unwrap_or(0);
        let mut h = Self { start: now + COUNTDOWN, stars: vec![], next_spawn: now + COUNTDOWN, target, target_t: now, lives: LIVES, score: 0, fx: vec![], over: None, hurt: -10.0, record: false };
        h.retarget(rng, lib, now);
        h
    }

    /// Elementos que têm alguém com retrato.
    fn elements(lib: &Library) -> Vec<u32> {
        lib.elements.iter().filter(|e| lib.resonators.iter().any(|r| r.icon.is_some() && r.element_id == e.id)).map(|e| e.id).collect()
    }

    fn retarget(&mut self, rng: &mut Rng, lib: &Library, now: f64) {
        let all = Self::elements(lib);
        let one = all.len() == 1;
        let els: Vec<u32> = all.into_iter().filter(|e| *e != self.target || one).collect();
        if let Some(e) = pick(rng, &els) {
            self.target = e;
        }
        self.target_t = now;
    }

    /// Segundos de jogo (sem a contagem).
    fn played(&self, now: f64) -> f32 {
        (now - self.start).max(0.0) as f32
    }

    fn spawn(&mut self, rng: &mut Rng, lib: &Library, now: f64) {
        let all = pool(lib);
        let tgt: Vec<&Resonator> = all.iter().copied().filter(|r| r.element_id == self.target).collect();
        let rest: Vec<&Resonator> = all.iter().copied().filter(|r| r.element_id != self.target).collect();
        let from = if (rng.next() < 0.45 && !tgt.is_empty()) || rest.is_empty() { &tgt } else { &rest };
        let Some(r) = pick(rng, from) else { return };
        let e = self.played(now);
        self.stars.push(Faller {
            id: r.id,
            el: r.element_id,
            ang: rng.next() * TAU,
            t0: now,
            dur: (6.2 - e * 0.05).max(2.8) + rng.next() * 1.2,
            spin: if rng.next() < 0.5 { 1.0 } else { -1.0 } * (0.5 + rng.next() * 0.5),
        });
        self.next_spawn = now + ((1.35 - e as f64 * 0.012).max(0.5) * (0.75 + 0.5 * rng.next() as f64));
    }

    /// Posição de uma estrela: espiral de fora (borda da arena) até o horizonte, acelerando.
    fn pos(f: &Faller, c: Pos2, rad: f32, hr: f32, now: f64) -> (Pos2, f32) {
        let u = (((now - f.t0) as f32) / f.dur).clamp(0.0, 1.0);
        let fall = u.powf(1.7);
        let r = egui::lerp(rad..=hr * 0.9, fall);
        let a = f.ang + f.spin * fall * TAU * 0.8;
        (c + vec2(a.cos() * r, a.sin() * r * 0.78), u)
    }
}

/// Fecha (com a animação de saída).
fn close(g: &mut Game, now: f64, reduced: bool) {
    if g.closing.is_none() {
        g.closing = Some(if reduced { now - 1.0 } else { now });
    }
}

/// Desenha o jogo aberto (se houver) por cima do céu.
pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, area: Rect, now: f64) {
    let Some(g) = st.game.as_mut() else { return };
    let ctx = ui.ctx().clone();
    let reduced = theme::reduced(&ctx);
    let k_open = if reduced { 1.0 } else { ease_out(((now - g.t0) / 0.34) as f32) };
    let k = match g.closing {
        Some(c) => {
            let kc = 1.0 - ((now - c) / 0.22) as f32;
            if kc <= 0.0 {
                st.game = None;
                return;
            }
            k_open.min(kc)
        }
        None => k_open,
    };
    ctx.request_repaint();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close(g, now, reduced);
    }
    let pw = (area.width() - 64.0).min(620.0);
    let ph = (area.height() - 64.0).min(600.0);
    let pr = Rect::from_center_size(area.center(), vec2(pw, ph));
    egui::Area::new(egui::Id::unique("sky_game")).order(egui::Order::Foreground).fixed_pos(area.min).constrain(false).show(&ctx, |ui| {
        ui.set_min_size(area.size());
        let bg = ui.interact(area, egui::Id::unique("sky_game_bg"), Sense::click());
        ui.painter().rect_filled(area, 0.0, with_alpha(theme::hex_color("#03050B").unwrap_or(Color32::BLACK), 0.62 * k));
        // O painel nasce do ponto clicado.
        let s = egui::lerp(0.55..=1.0, k);
        let o = g.origin.lerp(pr.center(), k);
        let tf = egui::emath::TSTransform::from_translation(o.to_vec2() - pr.center().to_vec2() * s) * egui::emath::TSTransform::from_scaling(s);
        ui.with_visual_transform(tf, |ui| {
            ui.multiply_opacity(k);
            let p = ui.painter().clone();
            p.add(egui::epaint::Shadow { offset: [0, 18], blur: 48, spread: 0, color: with_alpha(Color32::BLACK, 0.6) }.as_shape(pr, R_PANEL + 4));
            p.rect(pr, R_PANEL + 4, with_alpha(theme::hex_color("#0B0D14").unwrap_or(PANEL), 0.97), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
            // Fundo do painel: um pouco do céu, para o jogo não parecer um formulário.
            let mut rg = Rng::new(77);
            for _ in 0..60 {
                let q = pos2(egui::lerp(pr.left()..=pr.right(), rg.next()), egui::lerp(pr.top()..=pr.bottom(), rg.next()));
                p.circle_filled(q, 0.6 + rg.next(), with_alpha(STAR, 0.05 + 0.12 * rg.next()));
            }
            let inner = pr.shrink(S5);
            // Cabeçalho comum.
            let (kicker, title, tint) = match g.kind {
                Kind::Quiz => ("MINIJOGO · SINGULARIDADE", "Quem é essa estrela?", CONSTELLATION[1]),
                Kind::Horizon => ("MINIJOGO · BURACO NEGRO", "Horizonte de eventos", HOLE),
            };
            p.text(inner.left_top(), Align2::LEFT_TOP, kicker, FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(tint, 0.9));
            p.text(inner.left_top() + vec2(0.0, 16.0), Align2::LEFT_TOP, title, FontId::new(FS_PANEL_TITLE + 4.0, theme::display()), STAR);
            let xr = Rect::from_center_size(pos2(pr.right() - 22.0, pr.top() + 22.0), Vec2::splat(28.0));
            let xresp = ui.interact(xr, egui::Id::unique("sky_game_x"), Sense::click());
            let xh = ctx.animate_bool_with_time(xresp.id, xresp.hovered(), 0.12);
            p.circle_filled(xr.center(), 14.0, with_alpha(STAR, 0.04 + 0.08 * xh));
            for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
                p.line_segment([xr.center() - d, xr.center() + d], Stroke::new(1.5, mix(MUTED, STAR, xh)));
            }
            if xresp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if action_tip(xresp, "Voltar ao céu", Some("Esc")).clicked() {
                close(g, now, reduced);
            }
            let body = Rect::from_min_max(inner.min + vec2(0.0, 56.0), inner.max);
            let out = match &mut g.play {
                Play::Quiz(q) => quiz(ui, cx, lib, q, &mut g.rng, body, now, reduced),
                Play::Horizon(h) => horizon(ui, cx, lib, h, &mut g.rng, body, now, reduced),
            };
            if let Some(a) = out {
                match a {
                    Out::Replay => g.restart(lib, now),
                    Out::Close => close(g, now, reduced),
                }
            }
            // Fim de jogo: replay.
            let over = match &g.play {
                Play::Quiz(q) => q.done.is_some(),
                Play::Horizon(h) => h.over.is_some(),
            };
            if over && ctx.input(|i| i.key_pressed(egui::Key::R)) {
                g.restart(lib, now);
            }
        });
        let outside = ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| !pr.contains(q));
        if bg.clicked() && outside {
            close(g, now, reduced);
        }
    });
}

enum Out {
    Replay,
    Close,
}

/// Botão do jogo (o principal é cheio). `key`: tecla mostrada à direita.
fn button(ui: &mut egui::Ui, r: Rect, id: &str, label: &str, primary: bool, key: Option<&str>) -> Response {
    let resp = ui.interact(r, egui::Id::unique(("sky_game_btn", id)), Sense::click());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let p = ui.painter();
    let (fill, fg) = if primary { (mix(STAR, TEXT, h), ON_SKY) } else { (with_alpha(STAR, 0.05 + 0.06 * h), STAR) };
    p.rect(r, R_CONTROL, fill, Stroke::new(1.0, if primary { Color32::TRANSPARENT } else { mix(LINE, LINE_STRONG, h) }), egui::StrokeKind::Inside);
    let tx = if key.is_some() { r.center().x - 10.0 } else { r.center().x };
    p.text(pos2(tx, r.center().y), Align2::CENTER_CENTER, label, FontId::new(FS_CONTROL, theme::strong()), fg);
    if let Some(k) = key {
        let g = p.layout_no_wrap(k.to_string(), FontId::proportional(FS_LABEL - 2.0), with_alpha(fg, 0.6));
        let kr = Rect::from_center_size(pos2(r.right() - 10.0 - g.size().x / 2.0 - 4.0, r.center().y), g.size() + vec2(8.0, 4.0));
        p.rect_stroke(kr, 4, Stroke::new(1.0, with_alpha(fg, 0.25)), egui::StrokeKind::Inside);
        p.galley(kr.center() - g.size() / 2.0, g, fg);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Placar no topo direito: "rótulo valor".
fn stat(p: &egui::Painter, right_top: Pos2, label: &str, value: &str, col: Color32) -> f32 {
    let gv = p.layout_no_wrap(value.to_string(), FontId::new(FS_READOUT, theme::display()), col);
    let gl = p.layout_no_wrap(label.to_string(), FontId::new(FS_LABEL - 2.0, theme::strong()), FAINT);
    let w = gv.size().x.max(gl.size().x);
    p.galley(pos2(right_top.x - gl.size().x, right_top.y), gl, FAINT);
    p.galley(pos2(right_top.x - gv.size().x, right_top.y + 12.0), gv, col);
    w
}

fn stars_text(n: u8) -> String {
    "★".repeat(n as usize)
}

#[allow(clippy::too_many_arguments)]
fn quiz(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, q: &mut Quiz, rng: &mut Rng, body: Rect, now: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let store = cx.store;
    // Placar.
    let top = pos2(body.right() - 28.0, body.top() - 54.0);
    let w = stat(&p, top, "ACERTOS", &q.score.to_string(), STAR);
    if q.streak >= 2 {
        stat(&p, top - vec2(w + S5, 0.0), "SEQUÊNCIA", &format!("{}×", q.streak), SIGNAL);
    }
    if let Some(t_done) = q.done {
        return quiz_end(ui, cx, lib, q, body, now - t_done, reduced);
    }
    let Some(ans) = lib.resonator(q.answer) else {
        p.text(body.center(), Align2::CENTER_CENTER, "Sem Resonators com retrato na biblioteca.", FontId::proportional(FS_BODY), MUTED);
        return None;
    };
    let el_col = element_color(&element_key(lib, ans));
    let el_name = lib.element(ans.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default();
    // Progresso das rodadas.
    let n = QUIZ_ROUNDS;
    let gap = 6.0;
    let dw = ((body.width() - gap * (n - 1) as f32) / n as f32).min(36.0);
    let row_w = dw * n as f32 + gap * (n - 1) as f32;
    let x0 = body.center().x - row_w / 2.0;
    for i in 0..n {
        let r = Rect::from_min_size(pos2(x0 + i as f32 * (dw + gap), body.top()), vec2(dw, 3.0));
        let col = match q.history.get(i) {
            Some((_, true)) => CALM,
            Some((_, false)) => LAMENT,
            None if i == q.history.len() => with_alpha(STAR, 0.5),
            None => with_alpha(STAR, 0.12),
        };
        p.rect_filled(r, 2.0, col);
    }
    // Retrato: silhueta que se revela na resposta.
    let reveal = q.picked.map(|(_, t)| if reduced { 1.0 } else { ease_out(((now - t) / 0.5) as f32) }).unwrap_or(0.0);
    let opts_h = 2.0 * 44.0 + S2;
    let foot_h = 40.0;
    let free = Rect::from_min_max(pos2(body.left(), body.top() + 20.0), pos2(body.right(), body.bottom() - opts_h - foot_h - S4));
    let d = (free.height() - 44.0).clamp(80.0, 170.0);
    let ac = pos2(free.center().x, free.top() + d / 2.0 + 4.0);
    let breathe = if reduced { 0.0 } else { (now as f32 * 1.6).sin() * 0.5 + 0.5 };
    radial(&p, ac, Vec2::splat(d * 1.4), with_alpha(el_col, 0.10 + 0.05 * breathe));
    p.circle_filled(ac, d / 2.0, mix(CONTROL, el_col, 0.42 * (1.0 - reveal)));
    if let Some(icon) = ans.icon.as_deref() {
        let sil = theme::hex_color("#06080D").unwrap_or(Color32::BLACK);
        paint_round_image(&ctx, &p, &store.asset_uri(icon), Rect::from_center_size(ac, Vec2::splat(d)), mix(sil, Color32::WHITE, reveal));
    }
    p.circle_stroke(ac, d / 2.0, Stroke::new(2.0, el_col));
    // Acertou: um anel sai do retrato.
    if let Some((i, t)) = q.picked {
        let kk = ((now - t) / 0.7) as f32;
        if kk < 1.0 && !reduced {
            let col = if q.options.get(i) == Some(&q.answer) { CALM } else { LAMENT };
            p.circle_stroke(ac, d / 2.0 + 30.0 * ease_out(kk), Stroke::new(2.0 * (1.0 - kk), with_alpha(col, 1.0 - kk)));
        }
    }
    // Pistas reais: elemento e raridade; o nome aparece na resposta.
    let ly = ac.y + d / 2.0 + 16.0;
    let hint = format!("{el_name}  ·  {}", stars_text(ans.rarity));
    p.text(pos2(ac.x, ly), Align2::CENTER_CENTER, &hint, FontId::new(FS_LABEL, theme::strong()), with_alpha(mix(el_col, STAR, 0.35), 1.0 - reveal));
    if reveal > 0.0 {
        p.text(pos2(ac.x, ly), Align2::CENTER_CENTER, loc(&ans.name), FontId::new(FS_PANEL_TITLE, theme::strong()), with_alpha(STAR, reveal));
    }
    // Opções 2×2.
    let oy = body.bottom() - foot_h - S2 - opts_h;
    let ow = (body.width() - S2) / 2.0;
    let mut chosen = None;
    for (i, id) in q.options.iter().enumerate() {
        let r = Rect::from_min_size(pos2(body.left() + (i % 2) as f32 * (ow + S2), oy + (i / 2) as f32 * (44.0 + S2)), vec2(ow, 44.0));
        let resp = ui.interact(r, egui::Id::unique(("sky_quiz_opt", i)), if q.picked.is_none() { Sense::click() } else { Sense::hover() });
        let h = ctx.animate_bool_with_time(resp.id, resp.hovered() && q.picked.is_none(), 0.12);
        let right = *id == q.answer;
        let mine = q.picked.is_some_and(|(j, _)| j == i);
        let (fill, line) = match q.picked {
            Some(_) if right => (with_alpha(CALM, 0.16 * reveal), mix(LINE, CALM, reveal)),
            Some(_) if mine => (with_alpha(LAMENT, 0.16 * reveal), mix(LINE, LAMENT, reveal)),
            _ => (with_alpha(STAR, 0.03 + 0.06 * h), mix(LINE, LINE_STRONG, h)),
        };
        let dim = if q.picked.is_some() && !right && !mine { 1.0 - 0.55 * reveal } else { 1.0 };
        p.rect(r, R_CONTROL, fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let kc = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(20.0));
        p.rect_stroke(kc, 5, Stroke::new(1.0, with_alpha(STAR, 0.18 * dim)), egui::StrokeKind::Inside);
        p.text(kc.center(), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(MUTED, dim));
        let name = lib.resonator(*id).map(|r| loc(&r.name).to_string()).unwrap_or_default();
        text_elided(&p, pos2(r.left() + 40.0, r.center().y - 9.0), &name, FontId::new(FS_BODY, theme::strong()), with_alpha(STAR, dim), r.width() - 70.0);
        if q.picked.is_some() && (right || mine) {
            let mk = if right { "✓" } else { "✕" };
            p.text(pos2(r.right() - 16.0, r.center().y), Align2::CENTER_CENTER, mk, FontId::new(FS_BODY, theme::strong()), with_alpha(if right { CALM } else { LAMENT }, reveal));
        }
        if resp.hovered() && q.picked.is_none() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            chosen = Some(i);
        }
    }
    let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4];
    for (i, key) in keys.iter().enumerate() {
        if ctx.input(|inp| inp.key_pressed(*key)) {
            chosen = Some(i);
        }
    }
    if let Some(i) = chosen {
        q.choose(i, now);
    }
    // Rodapé: rodada e "Próxima".
    let fy = body.bottom() - foot_h / 2.0;
    p.text(pos2(body.left(), fy), Align2::LEFT_CENTER, format!("Rodada {} de {}", (q.history.len() + usize::from(q.picked.is_none())).min(n), n), FontId::proportional(FS_LABEL), FAINT);
    if q.picked.is_some() {
        let last = q.history.len() >= n;
        let br = Rect::from_min_size(pos2(body.right() - 150.0, fy - 16.0), vec2(150.0, 32.0));
        ui.scope(|ui| {
            ui.multiply_opacity(reveal);
            let next = button(ui, br, "quiz_next", if last { "Ver resultado" } else { "Próxima" }, true, Some("Enter"));
            if next.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)) {
                q.advance(&ctx, rng, lib, now);
            }
        });
    } else {
        p.text(pos2(body.right(), fy), Align2::RIGHT_CENTER, "1–4 escolhem", FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, 0.8));
    }
    None
}

fn quiz_end(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, q: &Quiz, body: Rect, dt: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let a = if reduced { 1.0 } else { ease_out((dt / 0.4) as f32) };
    let (best_q, _) = best(&ctx);
    let c = pos2(body.center().x, body.top() + 70.0);
    p.text(c, Align2::CENTER_CENTER, format!("{} de {}", q.score, QUIZ_ROUNDS), FontId::new(FS_PAGE + 14.0 * a, theme::display()), with_alpha(STAR, a));
    let verdict = match q.score {
        10 => "Conhece o céu inteiro.",
        8..=9 => "Quase todas as estrelas.",
        5..=7 => "Bom olho.",
        _ => "O céu ainda guarda surpresas.",
    };
    p.text(c + vec2(0.0, 40.0), Align2::CENTER_CENTER, verdict, FontId::proportional(FS_BODY), with_alpha(MUTED, a));
    let mut sub = if q.record { "Novo recorde".to_string() } else { format!("Melhor: {best_q} de {QUIZ_ROUNDS}") };
    if q.best_streak >= 3 {
        sub.push_str(&format!("  ·  maior sequência {}×", q.best_streak));
    }
    p.text(c + vec2(0.0, 62.0), Align2::CENTER_CENTER, sub, FontId::proportional(FS_LABEL), with_alpha(FAINT, a));
    // As dez estrelas da partida (clique abre a ficha).
    let n = q.history.len().max(1);
    let sz = ((body.width() - 8.0 * (n - 1) as f32) / n as f32).min(44.0);
    let row = sz * n as f32 + 8.0 * (n - 1) as f32;
    let y = c.y + 104.0;
    let mut out = None;
    for (i, (id, ok)) in q.history.iter().enumerate() {
        let Some(r) = lib.resonator(*id) else { continue };
        let rr = Rect::from_min_size(pos2(body.center().x - row / 2.0 + i as f32 * (sz + 8.0), y), Vec2::splat(sz));
        let delay = (a - i as f32 * 0.04).clamp(0.0, 1.0);
        ui.scope(|ui| {
            ui.multiply_opacity(delay);
            avatar(ui, cx.store, rr, r.icon.as_deref(), if *ok { CALM } else { LAMENT });
        });
        let resp = ui.interact(rr, egui::Id::unique(("sky_quiz_end", i)), Sense::click());
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if action_tip(resp, &format!("Abrir {}", loc(&r.name)), None).clicked() {
            cx.actions.push(Action::Go(View::Resonator(r.id)));
            out = Some(Out::Close);
        }
    }
    let by = body.bottom() - 40.0;
    let bw = 160.0;
    if button(ui, Rect::from_min_size(pos2(body.center().x - bw - S2 / 2.0, by), vec2(bw, 34.0)), "quiz_again", "Jogar de novo", true, Some("R")).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        out = Some(Out::Replay);
    }
    if button(ui, Rect::from_min_size(pos2(body.center().x + S2 / 2.0, by), vec2(bw, 34.0)), "quiz_back", "Voltar ao céu", false, Some("Esc")).clicked() {
        out = Some(Out::Close);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn horizon(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, h: &mut Horizon, rng: &mut Rng, body: Rect, now: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let store = cx.store;
    // Placar.
    let top = pos2(body.right() - 28.0, body.top() - 54.0);
    let w = stat(&p, top, "RESGATES", &h.score.to_string(), STAR);
    // Vidas: três luzes; a perdida apaga piscando.
    let hurt = ((now - h.hurt) / 0.6) as f32;
    for i in 0..LIVES {
        let q = pos2(top.x - w - S5 - (LIVES - 1 - i) as f32 * 16.0, top.y + 24.0);
        let alive = i < h.lives;
        let flash = i == h.lives && hurt < 1.0;
        if alive {
            p.circle_filled(q, 5.0, HOLE);
            radial(&p, q, Vec2::splat(14.0), with_alpha(HOLE, 0.18));
        } else {
            p.circle_stroke(q, 4.5, Stroke::new(1.0, with_alpha(FAINT, 0.6)));
            if flash {
                p.circle_filled(q, 5.0 + 6.0 * hurt, with_alpha(LAMENT, 0.6 * (1.0 - hurt)));
            }
        }
    }
    p.text(pos2(top.x - w - S5 - (LIVES - 1) as f32 * 16.0 - 8.0, top.y), Align2::LEFT_TOP, "VIDAS", FontId::new(FS_LABEL - 2.0, theme::strong()), FAINT);
    // Arena.
    let arena = Rect::from_min_max(pos2(body.left(), body.top() + 44.0), body.max);
    let c = arena.center();
    let rad = (arena.width() / 2.0).min(arena.height() / 2.0 / 0.78) - 18.0;
    let hr = (rad * 0.09).clamp(14.0, 26.0);
    // Órbitas-guia tênues.
    for j in 1..=3 {
        let r = rad * j as f32 / 3.0;
        let pts: Vec<Pos2> = (0..=72).map(|i| {
            let t = i as f32 / 72.0 * TAU;
            c + vec2(t.cos() * r, t.sin() * r * 0.78)
        }).collect();
        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(0.8, with_alpha(STAR, 0.05)), 2.0, 8.0));
    }
    paint_black_hole(&p, c, hr, 1.0, if reduced { 0.0 } else { now as f32 }, false);
    // Elemento pedido.
    let el = lib.element(h.target);
    let el_col = el.map(|e| element_color(&e.key)).unwrap_or(STAR);
    let el_name = el.map(|e| loc(&e.name).to_string()).unwrap_or_default();
    let tk = ((now - h.target_t) / 0.6) as f32;
    let pulse = if tk < 1.0 { 1.0 - tk } else { 0.0 };
    let banner = format!("Resgate só {el_name}");
    let g = p.layout_no_wrap(banner, FontId::new(FS_BODY + 2.0 * pulse, theme::strong()), mix(el_col, STAR, 0.25 + 0.5 * pulse));
    let br = Rect::from_center_size(pos2(c.x, body.top() + 14.0), g.size() + vec2(28.0, 12.0));
    p.rect(br, 99, with_alpha(el_col, 0.10 + 0.15 * pulse), Stroke::new(1.0, with_alpha(el_col, 0.5 + 0.4 * pulse)), egui::StrokeKind::Inside);
    p.circle_filled(pos2(br.left() + 12.0, br.center().y), 3.5, el_col);
    p.galley(pos2(br.left() + 20.0, br.center().y - g.size().y / 2.0), g, STAR);
    if h.over.is_none() && now >= h.start {
        let left = TARGET_EVERY - (now - h.target_t);
        let tw = br.width() - 24.0;
        let bar = Rect::from_min_size(pos2(br.left() + 12.0, br.bottom() + 5.0), vec2(tw * (left / TARGET_EVERY).clamp(0.0, 1.0) as f32, 2.0));
        p.rect_filled(bar, 1.0, with_alpha(el_col, 0.5));
    }
    // Contagem regressiva.
    if now < h.start {
        let left = h.start - now;
        let n = left.ceil() as i32;
        let fr = (left.fract()) as f32;
        let txt = if n >= 1 { n.to_string() } else { "Já!".to_string() };
        p.text(c - vec2(0.0, rad * 0.45), Align2::CENTER_CENTER, txt, FontId::new(FS_PAGE + 16.0 * fr, theme::display()), with_alpha(STAR, fr.max(0.2)));
        p.text(c + vec2(0.0, rad * 0.5), Align2::CENTER_CENTER, "Clique nas estrelas do elemento pedido antes que cruzem o horizonte.\nErrar o elemento ou deixar uma dele cair custa uma vida.", FontId::proportional(FS_LABEL), MUTED);
        h.target_t = now;
        return None;
    }
    if let Some(t_over) = h.over {
        return horizon_end(ui, h, arena, now - t_over, reduced);
    }
    // Ritmo: novas estrelas e troca do elemento.
    if now >= h.next_spawn {
        h.spawn(rng, lib, now);
    }
    if now - h.target_t > TARGET_EVERY {
        h.retarget(rng, lib, now);
    }
    // Estrelas caindo.
    let ptr = ctx.input(|i| i.pointer.hover_pos());
    let clicked = ctx.input(|i| i.pointer.primary_clicked());
    let mut hit: Option<usize> = None;
    let mut swallowed: Vec<usize> = vec![];
    let sz = (rad * 0.11).clamp(24.0, 38.0);
    for (i, f) in h.stars.iter().enumerate() {
        let (q, u) = Horizon::pos(f, c, rad, hr, now);
        if u >= 1.0 {
            swallowed.push(i);
            continue;
        }
        let Some(r) = lib.resonator(f.id) else { continue };
        let col = lib.element(f.el).map(|e| element_color(&e.key)).unwrap_or(STAR);
        // Espaguetificação: perto do fim a estrela estica na direção do buraco.
        let s = sz * (1.0 - 0.45 * u.powf(3.0));
        let fade_in = ((now - f.t0) / 0.25).min(1.0) as f32;
        let over = ptr.is_some_and(|m| m.distance(q) < s * 0.6);
        let tail = (q - c).normalized();
        p.line_segment([q, q + tail * s * (0.6 + 1.2 * u)], Stroke::new(s * 0.18, with_alpha(col, 0.18 * fade_in)));
        if over {
            radial(&p, q, Vec2::splat(s * 1.4), with_alpha(col, 0.25));
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.scope(|ui| {
            ui.multiply_opacity(fade_in);
            avatar(ui, store, Rect::from_center_size(q, Vec2::splat(s)), r.icon.as_deref(), col);
        });
        if over && clicked && hit.is_none() {
            hit = Some(i);
        }
    }
    if let Some(i) = hit {
        let f = h.stars.remove(i);
        let (q, _) = Horizon::pos(&f, c, rad, hr, now);
        let ok = f.el == h.target;
        let col = lib.element(f.el).map(|e| element_color(&e.key)).unwrap_or(STAR);
        if ok {
            h.score += 1;
        } else {
            h.lives = h.lives.saturating_sub(1);
            h.hurt = now;
        }
        h.fx.push(Fx { at: q, col, t0: now, good: ok, id: Some(f.id) });
        swallowed.retain(|j| *j != i);
        for j in swallowed.iter_mut() {
            if *j > i {
                *j -= 1;
            }
        }
    }
    for &i in swallowed.iter().rev() {
        let f = h.stars.remove(i);
        if f.el == h.target {
            h.lives = h.lives.saturating_sub(1);
            h.hurt = now;
            h.fx.push(Fx { at: c, col: LAMENT, t0: now, good: false, id: None });
        } else {
            h.fx.push(Fx { at: c, col: HOLE, t0: now, good: true, id: None });
        }
    }
    // Efeitos: resgate (a estrela sobe e some, com anel), erro (anel vermelho), engolida (pulso).
    h.fx.retain(|fx| now - fx.t0 < 0.8);
    for fx in &h.fx {
        let kk = ((now - fx.t0) / 0.8) as f32;
        match (fx.good, fx.id) {
            (true, Some(id)) => {
                let out = (fx.at - c).normalized();
                let q = fx.at + out * 60.0 * ease_out(kk);
                if let Some(r) = lib.resonator(id) {
                    ui.scope(|ui| {
                        ui.multiply_opacity(1.0 - kk);
                        avatar(ui, store, Rect::from_center_size(q, Vec2::splat(sz * (1.0 + 0.3 * kk))), r.icon.as_deref(), fx.col);
                    });
                }
                p.circle_stroke(fx.at, 10.0 + 30.0 * ease_out(kk), Stroke::new(2.0 * (1.0 - kk), with_alpha(CALM, 1.0 - kk)));
                p.text(fx.at - vec2(0.0, 24.0 + 20.0 * kk), Align2::CENTER_CENTER, "+1", FontId::new(FS_BODY, theme::strong()), with_alpha(CALM, 1.0 - kk));
            }
            (false, _) => {
                p.circle_stroke(fx.at, hr + 40.0 * ease_out(kk), Stroke::new(2.0 * (1.0 - kk), with_alpha(LAMENT, 0.9 * (1.0 - kk))));
            }
            (true, None) => {
                p.circle_stroke(fx.at, hr * (1.2 + 1.5 * kk), Stroke::new(1.5 * (1.0 - kk), with_alpha(fx.col, 0.6 * (1.0 - kk))));
            }
        }
    }
    if h.lives == 0 {
        h.over = Some(now);
        h.record = h.score > best(&ctx).1;
        set_best(&ctx, Kind::Horizon, h.score);
    }
    None
}

fn horizon_end(ui: &mut egui::Ui, h: &Horizon, arena: Rect, dt: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let a = if reduced { 1.0 } else { ease_out((dt / 0.4) as f32) };
    let (_, best_h) = best(&ctx);
    let c = arena.center();
    p.rect_filled(Rect::from_center_size(c, vec2(arena.width(), 190.0)), R_PANEL, with_alpha(theme::hex_color("#0B0D14").unwrap_or(PANEL), 0.85 * a));
    p.text(c - vec2(0.0, 52.0), Align2::CENTER_CENTER, format!("{} resgates", h.score), FontId::new(FS_PAGE + 8.0 * a, theme::display()), with_alpha(STAR, a));
    let sub = if h.record { "Novo recorde.".to_string() } else { format!("Melhor: {best_h}") };
    p.text(c - vec2(0.0, 18.0), Align2::CENTER_CENTER, sub, FontId::proportional(FS_BODY), with_alpha(if h.record { SIGNAL } else { MUTED }, a));
    let bw = 160.0;
    let by = c.y + 20.0;
    let mut out = None;
    if button(ui, Rect::from_min_size(pos2(c.x - bw - S2 / 2.0, by), vec2(bw, 34.0)), "hz_again", "Jogar de novo", true, Some("R")).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        out = Some(Out::Replay);
    }
    if button(ui, Rect::from_min_size(pos2(c.x + S2 / 2.0, by), vec2(bw, 34.0)), "hz_back", "Voltar ao céu", false, Some("Esc")).clicked() {
        out = Some(Out::Close);
    }
    out
}
