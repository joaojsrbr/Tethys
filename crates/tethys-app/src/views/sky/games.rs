//! Minijogos do Céu, abertos por clique no buraco negro do centro; o cabeçalho troca de um para o
//! outro. Tudo com dado real da biblioteca (retrato, nome, elemento e raridade de cada Resonator);
//! nada é inventado.
//!
//! - **Quem é essa estrela?**: a silhueta de um Resonator e quatro nomes; a resposta revela o
//!   retrato. Dez rodadas.
//! - **Pôr em órbita**: estilingue gravitacional. Puxe a estrela da vez e
//!   solte; ela cai sob a gravidade do buraco (simulação de verdade, órbitas de Kepler). Uma volta
//!   inteira sem cair no horizonte, escapar ou bater em quem já orbita = em órbita, e ela fica
//!   girando. Órbita quase circular vale ponto extra. Três vidas.
//!
//! O painel nasce do ponto clicado, por cima do céu (camada da frente: o céu embaixo não recebe
//! cliques nem zoom enquanto o jogo está aberto). Esc, ✕ ou clique fora fecham.

use super::*;

/// Qual minijogo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Quiz,
    Orbit,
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
    Orbit(Orbit),
}

const QUIZ_ROUNDS: usize = 10;
const LIVES: u8 = 3;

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

/// Força do buraco negro (raio da arena = 1, tempo em segundos): uma órbita circular em r = 0,5
/// leva uns 3 s.
const GM: f32 = 0.55;
/// Raio do horizonte (cair aqui = engolida).
const HORIZON: f32 = 0.085;
/// Longe demais: escapou.
const ESCAPE_R: f32 = 1.22;
/// Distância em que duas estrelas se chocam.
const HIT_R: f32 = 0.075;
/// Anel onde a próxima estrela espera.
const PAD_R: f32 = 0.86;
/// Quanto dá para puxar o estilingue e a velocidade máxima do lançamento.
const PULL_MAX: f32 = 0.38;
const MAX_V: f32 = 1.45;
/// Quanto da trajetória a mira mostra (s): o resto é com você.
const AIM_PREVIEW: f32 = 1.1;
/// Excentricidade abaixo da qual a órbita é "perfeita" (quase um círculo).
const PERFECT_E: f32 = 0.12;

/// Uma estrela sob a gravidade do buraco negro (em unidades da arena).
#[derive(Clone)]
struct Body {
    id: u32,
    el: u32,
    pos: Vec2,
    vel: Vec2,
    /// Ângulo varrido em volta do buraco: uma volta inteira (2π) = em órbita.
    sweep: f32,
    last_ang: f32,
    rmin: f32,
    rmax: f32,
    trail: Vec<Vec2>,
    /// Quando entrou em órbita.
    settled: f64,
}

impl Body {
    fn new(id: u32, el: u32, pos: Vec2, vel: Vec2) -> Self {
        let r = pos.length();
        Self { id, el, pos, vel, sweep: 0.0, last_ang: pos.y.atan2(pos.x), rmin: r, rmax: r, trail: vec![], settled: 0.0 }
    }

    /// Um passo de Euler semi-implícito (conserva bem a energia da órbita) e a conta da volta.
    fn step(&mut self, h: f32) {
        let r2 = self.pos.length_sq().max(1e-4);
        self.vel -= self.pos * (GM / (r2 * r2.sqrt())) * h;
        self.pos += self.vel * h;
        let a = self.pos.y.atan2(self.pos.x);
        let mut d = a - self.last_ang;
        if d > PI {
            d -= TAU;
        } else if d < -PI {
            d += TAU;
        }
        self.sweep += d;
        self.last_ang = a;
        let r = self.pos.length();
        self.rmin = self.rmin.min(r);
        self.rmax = self.rmax.max(r);
    }

    fn ecc(&self) -> f32 {
        (self.rmax - self.rmin) / (self.rmax + self.rmin).max(1e-4)
    }
}

/// Texto que sobe e some (resultado de um lançamento).
#[derive(Clone)]
struct Note {
    text: &'static str,
    col: Color32,
    at: Vec2,
    t0: f64,
}

/// "Pôr em órbita": estilingue gravitacional em volta do buraco negro.
#[derive(Clone)]
struct Orbit {
    /// Próximos Resonators (embaralhados; o último é o da vez).
    queue: Vec<u32>,
    /// Onde a estrela da vez espera (ângulo no anel de lançamento).
    pad_ang: f32,
    /// Puxando o estilingue: ponto puxado (unidades da arena).
    aim: Option<Vec2>,
    flying: Option<Body>,
    /// Estrelas em órbita (continuam girando até o fim).
    bodies: Vec<Body>,
    lives: u8,
    score: u32,
    perfect: u32,
    notes: Vec<Note>,
    /// Ondas: onde, cor e início (queda no horizonte, choque, entrada em órbita).
    rings: Vec<(Vec2, Color32, f64)>,
    hurt: f64,
    over: Option<f64>,
    record: bool,
    last: f64,
}

const BEST_KEY: &str = "sky_game_best";

/// Melhor resultado de cada jogo (no conta.db).
fn best(ctx: &egui::Context) -> (u32, u32) {
    crate::user::get_or_migrate(ctx, BEST_KEY, egui::Id::unique(BEST_KEY)).unwrap_or((0u32, 0u32))
}

fn set_best(ctx: &egui::Context, kind: Kind, v: u32) -> bool {
    let (q, h) = best(ctx);
    let (q2, h2) = match kind {
        Kind::Quiz => (q.max(v), h),
        Kind::Orbit => (q, h.max(v)),
    };
    crate::user::set(ctx, BEST_KEY, &(q2, h2));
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
            Kind::Orbit => Play::Orbit(Orbit::new(&mut rng, lib, now)),
        };
        Self { kind, origin, t0: now, closing: None, rng, play }
    }

    /// No meio de uma partida, trocar de jogo jogaria fora a pontuação.
    fn halfway(&self) -> bool {
        match &self.play {
            Play::Quiz(q) => q.done.is_none() && (q.picked.is_some() || !q.history.is_empty()),
            Play::Orbit(o) => o.over.is_none() && (o.flying.is_some() || o.aim.is_some() || !o.bodies.is_empty() || o.lives < LIVES),
        }
    }

    fn restart(&mut self, lib: &Library, now: f64) {
        self.play = match self.kind {
            Kind::Quiz => Play::Quiz(Quiz::new(&mut self.rng, lib)),
            Kind::Orbit => Play::Orbit(Orbit::new(&mut self.rng, lib, now)),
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

impl Orbit {
    fn new(rng: &mut Rng, lib: &Library, now: f64) -> Self {
        let mut o = Self { queue: vec![], pad_ang: 0.0, aim: None, flying: None, bodies: vec![], lives: LIVES, score: 0, perfect: 0, notes: vec![], rings: vec![], hurt: -10.0, over: None, record: false, last: now };
        o.refill(rng, lib);
        o.pad_ang = rng.next() * TAU;
        o
    }

    /// Fila nova, sem repetir quem já está em órbita enquanto houver gente de fora.
    fn refill(&mut self, rng: &mut Rng, lib: &Library) {
        if !self.queue.is_empty() {
            return;
        }
        let mut ids: Vec<u32> = pool(lib).iter().map(|r| r.id).filter(|id| !self.bodies.iter().any(|b| b.id == *id)).collect();
        if ids.is_empty() {
            ids = pool(lib).iter().map(|r| r.id).collect();
        }
        shuffle(rng, &mut ids);
        self.queue = ids;
    }

    fn pad(&self) -> Vec2 {
        vec2(self.pad_ang.cos(), self.pad_ang.sin()) * PAD_R
    }

    /// Velocidade do lançamento para o ponto puxado (o estilingue empurra para o lado oposto).
    fn launch_v(&self, aim: Vec2) -> Vec2 {
        let v = (self.pad() - aim) * (MAX_V / PULL_MAX);
        let l = v.length();
        if l > MAX_V { v * (MAX_V / l) } else { v }
    }

    /// Puxada limitada ao alcance do estilingue.
    fn clamp_aim(&self, aim: Vec2) -> Vec2 {
        let d = aim - self.pad();
        let l = d.length();
        if l > PULL_MAX { self.pad() + d * (PULL_MAX / l) } else { aim }
    }

    fn lose(&mut self, ctx: &egui::Context, now: f64) {
        self.lives = self.lives.saturating_sub(1);
        self.hurt = now;
        if self.lives == 0 {
            self.over = Some(now);
            self.record = set_best(ctx, Kind::Orbit, self.score);
        }
    }

    /// Depois de um lançamento (deu certo ou não): a próxima estrela, num ponto novo do anel.
    fn next(&mut self, rng: &mut Rng, lib: &Library) {
        self.queue.pop();
        self.refill(rng, lib);
        self.pad_ang += PI * (0.4 + 1.2 * rng.next());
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
            let name = |k: Kind| if k == Kind::Quiz { "Quem é essa estrela?" } else { "Pôr em órbita" };
            let (tint, other) = match g.kind {
                Kind::Quiz => (CONSTELLATION[1], Kind::Orbit),
                Kind::Orbit => (HOLE, Kind::Quiz),
            };
            let kr = p.text(inner.left_top(), Align2::LEFT_TOP, "MINIJOGO", FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(tint, 0.9));
            p.text(inner.left_top() + vec2(0.0, 16.0), Align2::LEFT_TOP, name(g.kind), FontId::new(FS_PANEL_TITLE + 4.0, theme::display()), STAR);
            // O outro jogo fica a um clique (some com a partida em andamento).
            if !g.halfway() {
                let gl = p.layout_no_wrap(format!("trocar para \"{}\"", name(other)), FontId::proportional(FS_LABEL - 1.0), Color32::PLACEHOLDER);
                let at = pos2(kr.right() + S3, kr.center().y - gl.size().y / 2.0);
                let r = Rect::from_min_size(at, gl.size());
                let sw = ui.interact(r.expand2(vec2(6.0, 8.0)), egui::Id::unique("sky_game_switch"), Sense::click());
                let h = ctx.animate_bool_with_time(sw.id, sw.hovered(), 0.12);
                p.galley(at, gl, mix(MUTED, STAR, h));
                p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, with_alpha(STAR, 0.15 + 0.45 * h)));
                if sw.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if sw.clicked() {
                    g.kind = other;
                    g.restart(lib, now);
                }
            }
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
                Play::Orbit(o) => orbit(ui, cx, lib, o, &mut g.rng, body, now, reduced),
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
                Play::Orbit(o) => o.over.is_some(),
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
        let g = p.layout_no_wrap(k.to_string(), FontId::proportional(FS_LABEL - 1.0), with_alpha(fg, 0.6));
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
    let gl = p.layout_no_wrap(label.to_string(), FontId::new(FS_LABEL - 1.0, theme::strong()), FAINT);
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
            let mk = if right { theme::icon::CHECK } else { theme::icon::X };
            theme::paint_icon(&p, pos2(r.right() - 16.0, r.center().y), mk, FS_BODY, with_alpha(if right { CALM } else { LAMENT }, reveal));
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
fn orbit(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, o: &mut Orbit, rng: &mut Rng, body: Rect, now: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let store = cx.store;
    let dt = (now - o.last).clamp(0.0, 0.05) as f32;
    o.last = now;
    // Placar: pontos e vidas.
    let top = pos2(body.right() - 28.0, body.top() - 54.0);
    let w = stat(&p, top, "PONTOS", &o.score.to_string(), STAR);
    let w2 = stat(&p, top - vec2(w + S5, 0.0), "EM ÓRBITA", &o.bodies.len().to_string(), with_alpha(STAR, 0.8));
    let lx = top.x - w - w2 - 2.0 * S5;
    let hurt = ((now - o.hurt) / 0.6) as f32;
    for i in 0..LIVES {
        let q = pos2(lx - (LIVES - 1 - i) as f32 * 16.0, top.y + 24.0);
        if i < o.lives {
            p.circle_filled(q, 5.0, HOLE);
            radial(&p, q, Vec2::splat(14.0), with_alpha(HOLE, 0.18));
        } else {
            p.circle_stroke(q, 4.5, Stroke::new(1.0, with_alpha(FAINT, 0.6)));
            if i == o.lives && hurt < 1.0 {
                p.circle_filled(q, 5.0 + 6.0 * hurt, with_alpha(LAMENT, 0.6 * (1.0 - hurt)));
            }
        }
    }
    p.text(pos2(lx - (LIVES - 1) as f32 * 16.0 - 5.0, top.y), Align2::LEFT_TOP, "VIDAS", FontId::new(FS_LABEL - 1.0, theme::strong()), FAINT);

    // Arena: raio 1 = metade do lado menor.
    let c = body.center();
    let rad = (body.width().min(body.height()) / 2.0 - 16.0).max(60.0);
    let to_s = |v: Vec2| c + v * rad;
    let sz = (rad * 0.12).clamp(22.0, 36.0);
    let t_anim = if reduced { 0.0 } else { now as f32 };
    // Anéis-guia: o de fora é o de lançamento.
    for (r, a) in [(0.32, 0.05), (0.58, 0.05), (PAD_R, 0.12)] {
        let pts: Vec<Pos2> = (0..=96).map(|i| {
            let t = i as f32 / 96.0 * TAU;
            to_s(vec2(t.cos(), t.sin()) * r)
        }).collect();
        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(0.8, with_alpha(STAR, a)), 2.0, 8.0));
    }
    paint_black_hole(&p, c, rad * HORIZON, 1.0, t_anim, o.aim.is_some());

    // Física: as que estão em órbita seguem girando sempre; a lançada decide o destino.
    enum Fate {
        Flying,
        Settled,
        Swallowed,
        Escaped,
        Hit(usize),
    }
    let mut fate = Fate::Flying;
    let n = ((dt * 240.0).ceil() as usize).max(1);
    let h = dt / n as f32;
    for _ in 0..n {
        for b in o.bodies.iter_mut() {
            b.step(h);
        }
        if o.over.is_some() {
            continue;
        }
        if let Some(f) = o.flying.as_mut() {
            f.step(h);
            let r = f.pos.length();
            fate = if r < HORIZON {
                Fate::Swallowed
            } else if r > ESCAPE_R {
                Fate::Escaped
            } else if let Some(j) = o.bodies.iter().position(|b| (b.pos - f.pos).length() < HIT_R) {
                Fate::Hit(j)
            } else if f.sweep.abs() >= TAU {
                Fate::Settled
            } else {
                Fate::Flying
            };
            if !matches!(fate, Fate::Flying) {
                break;
            }
        }
    }
    // Em órbita fica longe do horizonte e da borda; se sair (erro numérico), some sem custo.
    o.bodies.retain(|b| (HORIZON..ESCAPE_R).contains(&b.pos.length()));
    for b in o.bodies.iter_mut().chain(o.flying.iter_mut()) {
        b.trail.push(b.pos);
        let keep = if b.settled > 0.0 { 44 } else { 34 };
        if b.trail.len() > keep {
            b.trail.remove(0);
        }
    }
    if let Some(mut f) = o.flying.take() {
        match fate {
            Fate::Flying => o.flying = Some(f),
            Fate::Settled => {
                let perfect = f.ecc() < PERFECT_E;
                o.score += 1 + u32::from(perfect);
                o.perfect += u32::from(perfect);
                o.notes.push(Note { text: if perfect { "Órbita perfeita  +2" } else { "Em órbita  +1" }, col: if perfect { SIGNAL } else { CALM }, at: f.pos, t0: now });
                o.rings.push((f.pos, if perfect { SIGNAL } else { CALM }, now));
                f.settled = now;
                o.bodies.push(f);
                o.next(rng, lib);
            }
            Fate::Swallowed => {
                o.notes.push(Note { text: "Engolida pelo horizonte", col: LAMENT, at: vec2(0.0, -0.16), t0: now });
                o.rings.push((Vec2::ZERO, LAMENT, now));
                o.lose(&ctx, now);
                o.next(rng, lib);
            }
            Fate::Escaped => {
                let at = f.pos.normalized() * 0.92;
                o.notes.push(Note { text: "Escapou", col: LAMENT, at, t0: now });
                o.lose(&ctx, now);
                o.next(rng, lib);
            }
            Fate::Hit(j) => {
                let other = o.bodies.remove(j);
                o.notes.push(Note { text: "Colisão", col: LAMENT, at: f.pos, t0: now });
                o.rings.push((f.pos, LAMENT, now));
                o.rings.push((other.pos, LAMENT, now));
                o.lose(&ctx, now);
                o.next(rng, lib);
            }
        }
    }

    // Estrelas: rastro e retrato (as em órbita um pouco menores).
    let col_of = |el: u32| lib.element(el).map(|e| element_color(&e.key)).unwrap_or(STAR);
    for b in o.bodies.iter().chain(o.flying.iter()) {
        let col = col_of(b.el);
        let len = b.trail.len().max(2) as f32;
        for (k, w2) in b.trail.windows(2).enumerate() {
            let a = (k as f32 + 1.0) / len;
            p.line_segment([to_s(w2[0]), to_s(w2[1])], Stroke::new(1.0 + 1.6 * a, with_alpha(col, 0.32 * a)));
        }
        let Some(r) = lib.resonator(b.id) else { continue };
        let s = if b.settled > 0.0 { sz * 0.78 } else { sz };
        // Entrou em órbita: o retrato "assenta" com um leve pulso.
        let pop = if b.settled > 0.0 { 1.0 + 0.25 * (1.0 - ((now - b.settled) / 0.35) as f32).clamp(0.0, 1.0) } else { 1.0 };
        avatar(ui, store, Rect::from_center_size(to_s(b.pos), Vec2::splat(s * pop)), r.icon.as_deref(), col);
    }
    // Ondas e textos.
    o.rings.retain(|r| now - r.2 < 0.8);
    for (at, col, t0) in &o.rings {
        let kk = ((now - t0) / 0.8) as f32;
        p.circle_stroke(to_s(*at), sz * 0.5 + 34.0 * ease_out(kk), Stroke::new(2.0 * (1.0 - kk), with_alpha(*col, 0.9 * (1.0 - kk))));
    }
    o.notes.retain(|n| now - n.t0 < 1.3);
    for n in &o.notes {
        let kk = ((now - n.t0) / 1.3) as f32;
        let a = (1.0 - kk).min(kk * 6.0).min(1.0);
        p.text(to_s(n.at) - vec2(0.0, sz * 0.7 + 22.0 * ease_out(kk)), Align2::CENTER_CENTER, n.text, FontId::new(FS_CONTROL, theme::strong()), with_alpha(n.col, a));
    }

    if let Some(t_over) = o.over {
        return orbit_end(ui, cx, lib, o, body, now - t_over, reduced);
    }

    // Estilingue: a estrela da vez espera no anel; puxe e solte.
    if o.flying.is_none() {
        let &id = o.queue.last()?;
        let Some(r) = lib.resonator(id) else {
            o.next(rng, lib);
            return None;
        };
        let col = col_of(r.element_id);
        let pad = o.pad();
        let pad_s = to_s(pad);
        let (ptr, pressed, down) = ctx.input(|i| (i.pointer.interact_pos().or(i.pointer.hover_pos()), i.pointer.primary_pressed(), i.pointer.primary_down()));
        let near = ptr.is_some_and(|q| q.distance(pad_s) < sz * 0.5 + 12.0);
        if pressed && near {
            o.aim = Some(pad);
        }
        if let Some(aim) = o.aim {
            let aim = match ptr {
                Some(q) if down => o.clamp_aim((q - c) / rad),
                _ => aim,
            };
            o.aim = Some(aim);
            let v = o.launch_v(aim);
            if !down {
                o.aim = None;
                if v.length() > 0.06 {
                    let mut b = Body::new(id, r.element_id, pad, v);
                    b.trail.push(pad);
                    o.flying = Some(b);
                }
            } else {
                // Mira: um pedaço da trajetória (vermelha se cai ou escapa nesse trecho).
                let mut g = Body::new(0, 0, pad, v);
                let mut pts = vec![pad_s];
                let mut bad = false;
                let steps = (AIM_PREVIEW * 60.0) as usize;
                for _ in 0..steps {
                    for _ in 0..4 {
                        g.step(1.0 / 240.0);
                    }
                    let rr = g.pos.length();
                    if rr < HORIZON || rr > ESCAPE_R {
                        bad = true;
                        break;
                    }
                    pts.push(to_s(g.pos));
                }
                let pc = if bad { LAMENT } else { col };
                let m = pts.len().max(1) as f32;
                for (k, q) in pts.iter().enumerate().step_by(3) {
                    let a = 1.0 - k as f32 / m;
                    p.circle_filled(*q, 1.2 + 1.0 * a, with_alpha(pc, 0.85 * a));
                }
                // Elástico do estilingue e a força (cheia = velocidade máxima).
                let aim_s = to_s(aim);
                let band = with_alpha(mix(col, STAR, 0.4), 0.6);
                for side in [-1.0f32, 1.0] {
                    let nrm = (aim_s - pad_s).normalized().rot90() * side * sz * 0.45;
                    p.line_segment([pad_s + nrm, aim_s], Stroke::new(1.4, band));
                }
                let force = v.length() / MAX_V;
                p.text(aim_s + vec2(0.0, sz * 0.5 + 12.0), Align2::CENTER_TOP, format!("{:.0}%", force * 100.0), FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(STAR, 0.7));
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }
        // A estrela da vez (puxada, se mirando) e o nome dela.
        let at = o.aim.map(to_s).unwrap_or(pad_s);
        let breathe = if reduced { 0.0 } else { (now as f32 * 2.2).sin() * 0.5 + 0.5 };
        if o.aim.is_none() {
            p.circle_stroke(pad_s, sz * 0.5 + 5.0 + 3.0 * breathe, Stroke::new(1.0, with_alpha(col, 0.35 + 0.3 * breathe)));
            if near {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        avatar(ui, store, Rect::from_center_size(at, Vec2::splat(sz)), r.icon.as_deref(), col);
        let out = (pad_s - c).normalized();
        let lp = pad_s + out * (sz * 0.5 + 14.0);
        let al = if out.x.abs() > 0.5 { if out.x > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER } } else if out.y > 0.0 { Align2::CENTER_TOP } else { Align2::CENTER_BOTTOM };
        p.text(lp, al, loc(&r.name), FontId::new(FS_LABEL, theme::strong()), with_alpha(mix(col, STAR, 0.5), 0.9));
    }
    // Como jogar, até a primeira estrela entrar em órbita.
    if o.bodies.is_empty() && o.score == 0 && o.flying.is_none() && o.aim.is_none() {
        p.text(pos2(c.x, body.bottom() - 4.0), Align2::CENTER_BOTTOM, "Puxe a estrela para trás e solte, como um estilingue. Uma volta inteira em volta do\nburaco negro sem cair, escapar ou bater em quem já orbita = em órbita. Quase um círculo vale +2.", FontId::proportional(FS_LABEL), MUTED);
    }
    None
}

fn orbit_end(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, o: &Orbit, body: Rect, dt: f64, reduced: bool) -> Option<Out> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let a = if reduced { 1.0 } else { ease_out((dt / 0.4) as f32) };
    let (_, best_o) = best(&ctx);
    let c = body.center();
    let band = Rect::from_center_size(c, vec2(body.width(), 220.0));
    p.rect_filled(band, R_PANEL, with_alpha(theme::hex_color("#0B0D14").unwrap_or(PANEL), 0.88 * a));
    p.text(c - vec2(0.0, 74.0), Align2::CENTER_CENTER, format!("{} pontos", o.score), FontId::new(FS_PAGE + 8.0 * a, theme::display()), with_alpha(STAR, a));
    let mut sub = format!("{} em órbita", o.bodies.len());
    if o.perfect > 0 {
        sub.push_str(&format!("  ·  {} perfeita{}", o.perfect, if o.perfect == 1 { "" } else { "s" }));
    }
    sub.push_str(&if o.record { "  ·  novo recorde".to_string() } else { format!("  ·  melhor: {best_o}") });
    p.text(c - vec2(0.0, 40.0), Align2::CENTER_CENTER, sub, FontId::proportional(FS_BODY), with_alpha(if o.record { SIGNAL } else { MUTED }, a));
    // Quem ficou em órbita (clique abre a ficha).
    let n = o.bodies.len().min(12);
    let mut out = None;
    if n > 0 {
        let s = 30.0;
        let row = n as f32 * s + (n - 1) as f32 * 6.0;
        for (i, b) in o.bodies.iter().take(n).enumerate() {
            let Some(r) = lib.resonator(b.id) else { continue };
            let rr = Rect::from_min_size(pos2(c.x - row / 2.0 + i as f32 * (s + 6.0), c.y - 18.0), Vec2::splat(s));
            avatar(ui, cx.store, rr, r.icon.as_deref(), lib.element(r.element_id).map(|e| element_color(&e.key)).unwrap_or(STAR));
            let resp = ui.interact(rr, egui::Id::unique(("sky_orbit_end", i)), Sense::click());
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if action_tip(resp, &format!("Abrir {}", loc(&r.name)), None).clicked() {
                cx.actions.push(Action::Go(View::Resonator(r.id)));
                out = Some(Out::Close);
            }
        }
    }
    let bw = 160.0;
    let by = c.y + 34.0;
    if button(ui, Rect::from_min_size(pos2(c.x - bw - S2 / 2.0, by), vec2(bw, 34.0)), "orb_again", "Jogar de novo", true, Some("R")).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        out = Some(Out::Replay);
    }
    if button(ui, Rect::from_min_size(pos2(c.x + S2 / 2.0, by), vec2(bw, 34.0)), "orb_back", "Voltar ao céu", false, Some("Esc")).clicked() {
        out = Some(Out::Close);
    }
    out
}
