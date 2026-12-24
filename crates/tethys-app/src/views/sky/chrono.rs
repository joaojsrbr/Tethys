//! Máquina do tempo: uma régua só, embaixo do céu, que leva o céu inteiro para uma data.
//!
//! Junta as quatro fontes com data que o app tem, sem inventar nenhuma:
//! - **Banners:** a agenda (`Schedule`), uma faixa por banner de Resonator. O 1º banner de um
//!   5★ é a data em que ele chegou ao jogo.
//! - **Seus tiros:** o histórico de convocações, como a densidade de tiros por semana.
//! - **Retratos do meta:** um por sync (`meta::history`). O tamanho das estrelas e a teia seguem
//!   o retrato mais próximo antes da data, quando há um.
//! - **Hoje:** a ponta direita.
//!
//! O céu naquela data:
//! - um 5★ com banner só existe a partir do 1º banner dele, e nasce com um clarão;
//! - os halos de banner (camada Banners) são os banners abertos na data;
//! - a sua conta acende só quem você já tinha tirado até ali;
//! - os meteoros (seus 5★) são só os tirados até a data.
//!
//! 4★ e Rover não têm banner com data: ficam desde o começo, e o cartão diz "sem data de
//! chegada". A ordem da fonte NÃO é usada para adivinhar datas.
//!
//! Tecla P abre e fecha. Arrastar a régua, ▶ (do começo até hoje em ~20 s), clique numa faixa
//! pula para o começo dela, ← → pulam de evento em evento, Esc volta para hoje. O link do céu
//! leva `&data=AAAA-MM-DD`.

use super::*;
use std::collections::HashSet;
use tethys_sync::convene::{BannerKind, Schedule};

const DAY: i64 = 86_400;
/// Do começo até hoje, tocando.
const PLAY_S: f64 = 20.0;
/// Quanto tempo (na régua) dura o clarão de quem chega.
const BIRTH: i64 = 12 * DAY;

/// Régua aberta: a data (unix, s) e se está tocando.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chrono {
    pub t: f64,
    pub playing: bool,
}

impl Chrono {
    pub fn today() -> Self {
        Self { t: crate::views::convene::now_unix() as f64, playing: false }
    }

    /// Parada em hoje? (com um dia de folga: a linha do tempo é montada ao entrar na tela)
    pub fn is_today(&self) -> bool {
        !self.playing && self.t >= (crate::views::convene::now_unix() - DAY) as f64
    }
}

/// Uma faixa de banner na régua.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Band {
    pub start: i64,
    pub end: i64,
    /// O Resonator em destaque, quando está na biblioteca.
    pub id: Option<u32>,
    pub featured: String,
    pub label: String,
    /// Versão do jogo do banner ("3.0").
    pub version: String,
}

/// A linha do tempo montada (lida uma vez por entrada na tela).
#[derive(Clone, Default, Debug)]
pub(super) struct Line {
    pub t0: i64,
    pub t1: i64,
    pub bands: Vec<Band>,
    pub pulls: Vec<i64>,
    pub shots: Vec<i64>,
    /// 1º banner de cada Resonator (o dia em que chegou).
    pub arrival: HashMap<u32, i64>,
    pub first_pull: HashMap<u32, i64>,
    /// Começos de banner, primeiros tiros e retratos, em ordem e sem repetir (← →).
    pub events: Vec<i64>,
}

impl Line {
    /// Há para onde voltar? (um retrato do meta de agora há pouco não é história)
    pub fn has_data(&self) -> bool {
        self.t1 - self.t0 >= 2 * DAY
    }

    /// Quem está chegando ao jogo agora. `lib`: (id, ordem na fonte, raridade) de cada Resonator.
    /// 1. A agenda costuma atrasar: um 5★ que já está na biblioteca, ainda sem banner na agenda e
    ///    mais novo (na ordem da fonte) que todos os que têm banner, está chegando agora.
    /// 2. Sem nenhum assim, quem estreou na versão do banner mais recente que já começou.
    ///
    /// Reprise não é estreia.
    pub fn debut(&self, lib: &[(u32, u32, u8)]) -> Vec<u32> {
        if let Some(dated) = lib.iter().filter(|r| self.arrival.contains_key(&r.0)).map(|r| r.1).max() {
            let pending: Vec<u32> = lib.iter().filter(|r| r.2 >= 5 && r.1 > dated && !self.arrival.contains_key(&r.0)).map(|r| r.0).collect();
            if !pending.is_empty() {
                return pending;
            }
        }
        let Some(cur) = self.bands.iter().filter(|b| b.start <= self.t1).max_by_key(|b| b.start).map(|b| b.version.as_str()) else { return vec![] };
        self.bands.iter().filter(|b| b.version == cur).filter_map(|b| b.id.filter(|id| self.arrival.get(id) == Some(&b.start))).collect()
    }
}

/// Monta a linha do tempo com o que existir. `names`: (id, nome em inglês) de cada Resonator da
/// biblioteca, para achar quem está em destaque. Sem nenhuma fonte, `has_data` é falso.
pub(super) fn build(names: &[(u32, String)], schedule: Option<&Schedule>, first_pull: &HashMap<u32, i64>, pulls: &[i64], shots: &[i64], now: i64) -> Line {
    let mut bands: Vec<Band> = vec![];
    let mut arrival: HashMap<u32, i64> = HashMap::new();
    for b in schedule.map(|s| s.banners.as_slice()).unwrap_or_default() {
        if b.kind != BannerKind::Resonator {
            continue;
        }
        let id = names.iter().find(|(_, n)| n.trim().eq_ignore_ascii_case(b.featured.trim())).map(|x| x.0);
        if let Some(id) = id {
            let e = arrival.entry(id).or_insert(b.start);
            *e = (*e).min(b.start);
        }
        let label = if b.phase > 0 { format!("{} · fase {}", b.version, b.phase) } else { b.version.clone() };
        bands.push(Band { start: b.start, end: b.end.unwrap_or(b.start + 21 * DAY), id, featured: b.featured.clone(), label, version: b.version.clone() });
    }
    bands.sort_by_key(|b| (b.start, b.featured.clone()));
    let starts = bands.iter().map(|b| b.start).chain(pulls.first().copied()).chain(shots.first().copied());
    let t0 = starts.min().unwrap_or(now).min(now);
    let mut events: Vec<i64> = bands.iter().map(|b| b.start).chain(first_pull.values().copied()).chain(shots.iter().copied()).filter(|t| *t <= now).collect();
    events.sort_unstable();
    events.dedup_by(|a, b| (*a - *b).abs() < DAY);
    Line { t0, t1: now, bands, pulls: pulls.to_vec(), shots: shots.to_vec(), arrival, first_pull: first_pull.clone(), events }
}

/// A linha do tempo, guardada até a próxima entrada na tela ou um sync.
pub(super) fn line(ctx: &egui::Context, cx: &Ctx, lib: &Library, fd: &feats::Data, hist: &[meta::Shot]) -> Arc<Line> {
    let id = egui::Id::unique("sky_chrono_line");
    let stamp = (cx.entered, fd.pulls_at.len(), hist.len(), fd.schedule.as_ref().map_or(0, |s| s.banners.len()));
    if let Some((s, l)) = ctx.data(|d| d.get_temp::<((f64, usize, usize, usize), Arc<Line>)>(id)) {
        if s == stamp {
            return l;
        }
    }
    let shots: Vec<i64> = hist.iter().map(|s| s.at as i64).collect();
    let names: Vec<(u32, String)> = lib.resonators.iter().filter_map(|r| Some((r.id, r.name.get("en")?.clone()))).collect();
    let l = Arc::new(build(&names, fd.schedule.as_deref(), &fd.first_pull, &fd.pulls_at, &shots, fd.now));
    ctx.data_mut(|d| d.insert_temp(id, (stamp, l.clone())));
    l
}

/// Quem ainda não existia na data (5★ antes do 1º banner).
pub(super) fn absent(l: &Line, t: i64) -> HashSet<u32> {
    l.arrival.iter().filter(|(_, a)| **a > t).map(|(id, _)| *id).collect()
}

/// Clarão de chegada: 0 no dia do 1º banner, 1 quando acabou (`None` fora da janela).
pub(super) fn birth(l: &Line, id: u32, t: i64) -> Option<f32> {
    let a = *l.arrival.get(&id)?;
    (a <= t && t - a < BIRTH).then(|| (t - a) as f32 / BIRTH as f32)
}

/// Posição na régua do meta (índice com fração) para a data: o retrato mais próximo antes dela.
/// Antes do primeiro retrato, `None` (não há meta guardado daquela época).
pub(super) fn meta_pos(shots: &[i64], t: i64) -> Option<f32> {
    if shots.len() < 2 || t < shots[0] {
        return None;
    }
    let i = shots.iter().rposition(|s| *s <= t)?;
    if i + 1 >= shots.len() {
        return Some((shots.len() - 1) as f32);
    }
    let f = (t - shots[i]) as f32 / (shots[i + 1] - shots[i]).max(1) as f32;
    Some(i as f32 + f.clamp(0.0, 1.0))
}

/// Os dados do céu como eram na data: banners abertos, a sua conta e os seus meteoros.
pub(super) fn apply(fd: &feats::Data, l: &Line, t: i64) -> Arc<feats::Data> {
    let mut d = fd.clone();
    d.now = t;
    d.meteors.retain(|m| m.at <= t);
    d.newcomers.clear();
    let mut ro = (*fd.roster).clone();
    ro.owned.retain(|id| l.first_pull.get(id).is_none_or(|a| *a <= t));
    d.roster = Arc::new(ro);
    Arc::new(d)
}

/// Data civil de um instante (unix, s).
pub(super) fn ymd(unix: i64) -> (i64, i64, i64) {
    let z = unix.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub(super) fn date_txt(unix: i64) -> String {
    let (y, m, d) = ymd(unix);
    format!("{d:02}/{m:02}/{y}")
}

const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

/// Teclas com a régua aberta: ← → pulam de evento em evento. Devolve se usou alguma.
pub(super) fn keys(ui: &egui::Ui, st: &mut SkyState, l: &Line) -> bool {
    // Onde a régua é do arranjo, com alguém escolhido as setas passam de pessoa em pessoa.
    let taken = st.mode.dated() && st.sel.is_some();
    let Some(c) = st.chrono.as_mut().filter(|_| !taken) else { return false };
    if !l.has_data() || ui.ctx().text_edit_focused() || st.sys.w > 0.5 {
        return false;
    }
    let (left, right) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)));
    let t = c.t as i64;
    let to = if right {
        l.events.iter().find(|e| **e > t + DAY / 2).copied().or(Some(l.t1))
    } else if left {
        l.events.iter().rev().find(|e| **e < t - DAY / 2).copied().or(Some(l.t0))
    } else {
        None
    };
    if let Some(to) = to {
        c.t = to as f64;
        c.playing = false;
    }
    left || right
}

/// Clarão de quem chega na data (por cima da estrela).
pub(super) fn births(p: &egui::Painter, l: &Line, t: i64, sc: &feats::Scene) {
    for (i, id) in sc.ids.iter().enumerate() {
        let Some(k) = birth(l, *id, t) else { continue };
        let q = sc.pos[i];
        let r = sc.radius[i];
        let fade = 1.0 - k;
        p.circle_stroke(q, r + 4.0 + 46.0 * ease_out(k), Stroke::new(2.0 * fade, with_alpha(sc.color[i], 0.85 * fade)));
        p.circle_stroke(q, r + 2.0 + 22.0 * ease_out(k), Stroke::new(1.0, with_alpha(STAR, 0.6 * fade)));
        radial(p, q, Vec2::splat(r * 6.0 + 30.0 * fade), with_alpha(sc.color[i], 0.4 * fade));
    }
}

/// A régua, embaixo e no centro. Devolve o retângulo ocupado.
pub(super) fn panel(ui: &mut egui::Ui, st: &mut SkyState, lib: &Library, l: &Line, area: Rect) -> Option<Rect> {
    let reduced = theme::reduced(ui.ctx());
    let mode = st.mode;
    // Em Convocações a régua é a da conta: sem histórico não há o que tocar.
    let on = st.chrono.is_some() && st.sys.w < 0.5 && (mode != Mode::Summit || !l.pulls.is_empty());
    let k = if reduced { if on { 1.0 } else { 0.0 } } else { ui.ctx().animate_bool_with_time(egui::Id::unique("sky_chrono_k"), on, crate::motion::SETTLE) };
    let last_id = egui::Id::unique("sky_chrono_last");
    if let Some(c) = st.chrono {
        ui.ctx().data_mut(|d| d.insert_temp(last_id, c));
    }
    if k <= 0.001 {
        return None;
    }
    let live = on;
    let mut ghost = ui.ctx().data(|d| d.get_temp::<Chrono>(last_id)).unwrap_or(Chrono { t: l.t1 as f64, playing: false });
    let c = st.chrono.as_mut().unwrap_or(&mut ghost);
    let e = ease_out(k);
    let dt = ui.input(|i| i.stable_dt).min(0.1) as f64;
    // Centro embaixo, sem invadir o Observatório à esquerda.
    let w = 760.0f32.min(area.width() - 120.0);
    let left_min = st.blocked.iter().filter(|b| b.bottom() > area.bottom() - 140.0 && b.left() < area.center().x).map(|b| b.right() + 16.0).fold(area.left() + 16.0, f32::max);
    let cxp = area.center().x.max(left_min + w / 2.0);
    let r = Rect::from_center_size(pos2(cxp, area.bottom() - 108.0 + 14.0 * (1.0 - e)), vec2(w, 86.0));
    let mut p = ui.painter().clone();
    p.multiply_opacity(e);
    p.rect(r, 14.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.93), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8)), egui::StrokeKind::Inside);
    let x = r.left() + 16.0;
    let small = r.width() < 440.0;
    if !small {
        let title = match mode {
            Mode::Timeline => "Versões do jogo",
            Mode::Summit => "Suas convocações",
            _ => "Máquina do tempo",
        };
        p.text(pos2(x, r.top() + 14.0), Align2::LEFT_CENTER, title, FontId::new(FS_LABEL, theme::strong()), MUTED);
    }
    // Fechar (volta para hoje). Onde a régua é do arranjo ela não fecha: só há o que desfazer longe de hoje.
    let closes = !mode.dated() || !c.is_today();
    if closes {
        let cb = Rect::from_center_size(pos2(r.right() - 18.0, r.top() + 14.0), Vec2::splat(20.0));
        let cresp = ui.interact(cb, egui::Id::unique("sky_chrono_close"), Sense::click());
        let ch = ui.ctx().animate_bool_with_time(cresp.id, cresp.hovered(), crate::motion::QUICK);
        p.circle_filled(cb.center(), 10.0, with_alpha(STAR, 0.04 + 0.1 * ch));
        theme::paint_icon(&p, cb.center(), theme::icon::X, FS_LABEL - 1.0, mix(MUTED, STAR, ch));
        if action_tip(cresp, "Voltar para hoje", Some("Esc")).clicked() && live {
            st.go_today();
            return Some(r);
        }
    }
    if k < 1.0 {
        ui.ctx().request_repaint();
    }
    if !l.has_data() {
        p.text(pos2(x, r.top() + 48.0), Align2::LEFT_CENTER, "Sem datas para voltar: baixe a agenda de banners (Convocações) ou importe o histórico.", FontId::proportional(FS_LABEL), MUTED);
        return Some(r);
    }
    // A régua da conta começa no primeiro tiro dela.
    let start = if mode == Mode::Summit { l.pulls.first().copied().unwrap_or(l.t0).clamp(l.t0, l.t1 - DAY) } else { l.t0 };
    let (t0, t1) = (start as f64, l.t1 as f64);
    c.t = c.t.clamp(t0, t1);
    if c.playing {
        c.t += dt * (t1 - t0) / PLAY_S;
        if c.t >= t1 {
            c.t = t1;
            c.playing = false;
        }
        ui.ctx().request_repaint();
    }
    let t = c.t as i64;
    // Data e o resumo do céu naquele dia.
    let day = if t >= l.t1 - DAY { "hoje".to_string() } else { date_txt(t) };
    let had = l.first_pull.values().filter(|a| **a <= t).count();
    let mut head = if mode == Mode::Summit {
        format!("{day}  ·  {}", super::plural(l.pulls.iter().filter(|a| **a <= t).count(), "tiro", "tiros"))
    } else {
        format!("{day}  ·  {} no céu", super::plural(lib.resonators.len() - absent(l, t).len(), "estrela", "estrelas"))
    };
    if had > 0 && !small {
        head.push_str(&format!("  ·  você tinha {had}"));
    }
    let hx = if small { x } else { r.right() - if closes { 36.0 } else { 20.0 } };
    p.text(pos2(hx, r.top() + 14.0), if small { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, head, FontId::proportional(FS_LABEL), TEXT);
    // ▶ / ❚❚
    let b = Rect::from_center_size(pos2(x + 14.0, r.top() + 50.0), Vec2::splat(28.0));
    let bresp = ui.interact(b, egui::Id::unique("sky_chrono_play"), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(bresp.id, bresp.hovered(), crate::motion::QUICK);
    p.circle_filled(b.center(), 14.0, with_alpha(STAR, 0.06 + 0.1 * hov));
    theme::paint_icon(&p, b.center(), if c.playing { theme::icon::PAUSE } else { theme::icon::PLAY }, 13.0, mix(MUTED, STAR, hov));
    if action_tip(bresp, if c.playing { "Pausar" } else { "Tocar do começo até hoje" }, None).clicked() {
        if !c.playing && c.t >= t1 - 1.0 {
            c.t = t0;
        }
        c.playing = !c.playing;
    }
    // Trilho: faixas dos banners em cima, tiros embaixo, retratos do meta como losangos.
    let track = Rect::from_min_max(pos2(b.right() + 16.0, r.top() + 32.0), pos2(r.right() - 20.0, r.top() + 66.0));
    let xs = |v: i64| track.left() + track.width() * ((v as f64 - t0) / (t1 - t0).max(1.0)) as f32;
    let tresp = ui.interact(track.expand2(vec2(6.0, 6.0)), egui::Id::unique("sky_chrono_track"), Sense::click_and_drag());
    let ptr = tresp.hover_pos();
    // Meses: um traço por mês, o nome nos que cabem.
    let (mut y, mut m, _) = ymd(start);
    let mut last_lbl = f32::MIN;
    loop {
        let ts = feats::civil_days(y, m, 1) * DAY;
        if ts > l.t1 {
            break;
        }
        if ts >= start {
            let qx = xs(ts);
            p.vline(qx, track.top() + 20.0..=track.bottom(), Stroke::new(1.0, with_alpha(LINE, 0.8)));
            if qx - last_lbl > 34.0 {
                let txt = if m == 1 { format!("{y}") } else { MONTHS[(m - 1) as usize].to_string() };
                p.text(pos2(qx + 2.0, track.bottom() + 2.0), Align2::LEFT_TOP, txt, FontId::proportional(FS_LABEL - 1.0), FAINT);
                last_lbl = qx;
            }
        }
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
    }
    // Faixas dos banners (na cor do elemento do Resonator em destaque).
    let lane = track.top()..=track.top() + 12.0;
    let mut band_hit: Option<&Band> = None;
    for bd in &l.bands {
        let (a, z) = (xs(bd.start.max(start)), xs(bd.end.min(l.t1)));
        if z <= a {
            continue;
        }
        let col = bd.id.and_then(|id| lib.resonator(id)).and_then(|rr| lib.element(rr.element_id)).map_or(SYN, |el| element_color(&el.key));
        let open = bd.start <= t && t < bd.end;
        let br = Rect::from_x_y_ranges(a..=z.max(a + 2.0), lane.clone());
        p.rect_filled(br.shrink2(vec2(0.5, 2.0)), 2.0, with_alpha(col, if open { 0.9 } else { 0.32 }));
        if ptr.is_some_and(|q| br.expand2(vec2(0.0, 3.0)).contains(q)) {
            band_hit = Some(bd);
        }
    }
    // Densidade dos seus tiros por semana.
    if !l.pulls.is_empty() {
        let weeks = (((t1 - t0) / (7.0 * DAY as f64)).ceil() as usize).max(1);
        let mut hist = vec![0u32; weeks];
        for pt in &l.pulls {
            let wk = (((*pt as f64 - t0) / (7.0 * DAY as f64)) as usize).min(weeks - 1);
            hist[wk] += 1;
        }
        let max = hist.iter().copied().max().unwrap_or(1).max(1) as f32;
        let base = track.bottom() - 2.0;
        let bw = track.width() / weeks as f32;
        for (i, n) in hist.iter().enumerate().filter(|(_, n)| **n > 0) {
            let h = 3.0 + 12.0 * (*n as f32 / max).sqrt();
            let qx = track.left() + bw * i as f32;
            let past = (t0 + (i as f64 + 0.5) * 7.0 * DAY as f64) <= c.t;
            p.rect_filled(Rect::from_min_max(pos2(qx, base - h), pos2(qx + bw.max(1.5) - 0.5, base)), 1.0, with_alpha(if past { STAR } else { MUTED }, if past { 0.55 } else { 0.25 }));
        }
    }
    // Retratos do meta.
    for s in l.shots.iter().filter(|s| **s >= start) {
        let q = pos2(xs(*s), track.top() + 17.0);
        p.add(egui::Shape::convex_polygon(vec![q + vec2(0.0, -3.0), q + vec2(3.0, 0.0), q + vec2(0.0, 3.0), q + vec2(-3.0, 0.0)], with_alpha(SYN, if *s <= t { 0.9 } else { 0.35 }), Stroke::NONE));
    }
    // A data.
    let hx = xs(t);
    p.vline(hx, track.top() - 2.0..=track.bottom(), Stroke::new(1.5, STAR));
    p.circle_filled(pos2(hx, track.top() + 17.0), 5.0, STAR);
    p.circle_stroke(pos2(hx, track.top() + 17.0), 8.0, Stroke::new(1.0, with_alpha(SYN, 0.6)));
    // Clique numa faixa pula para o começo dela; no resto do trilho, arrastar move a data.
    if tresp.clicked() {
        if let Some(bd) = band_hit {
            c.t = bd.start.max(start) as f64;
            c.playing = false;
        }
    }
    if let Some(q) = tresp.interact_pointer_pos().filter(|_| tresp.dragged() || (tresp.clicked() && band_hit.is_none())) {
        c.t = t0 + ((q.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * (t1 - t0);
        c.playing = false;
    }
    if let Some(bd) = band_hit {
        let who = bd.id.and_then(|id| lib.resonator(id)).map_or(bd.featured.clone(), |rr| loc(&rr.name).to_string());
        let first = bd.id.and_then(|id| l.arrival.get(&id)).is_some_and(|a| *a == bd.start);
        let txt = format!("{who} · {} · {} a {}{}", bd.label, date_txt(bd.start), date_txt(bd.end), if first { " · chegada" } else { "" });
        let g = p.layout_no_wrap(txt, FontId::proportional(FS_LABEL - 1.0), STAR);
        let at = ptr.unwrap_or(track.center());
        let br = Rect::from_min_size(pos2((at.x - g.size().x / 2.0 - 7.0).clamp(r.left() + 4.0, r.right() - g.size().x - 18.0), r.top() - g.size().y - 14.0), g.size() + vec2(14.0, 8.0));
        p.rect(br, 8.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.95), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        p.galley(br.min + vec2(7.0, 4.0), g, STAR);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    } else if tresp.hovered() || tresp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::convene::ScheduledBanner;

    fn lib() -> Vec<(u32, String)> {
        vec![(1, "Jiyan".into()), (2, "Chixia".into()), (3, "Camellya".into())]
    }

    fn banner(featured: &str, start: i64) -> ScheduledBanner {
        ScheduledBanner { kind: BannerKind::Resonator, title: String::new(), featured: featured.into(), rarity: 5, start, end: Some(start + 20 * DAY), version: "1.0".into(), phase: 1, rerun: false }
    }

    #[test]
    fn chegada_pelo_primeiro_banner_e_quem_nao_tem_data_fica() {
        let sch = Schedule { banners: vec![banner("Jiyan", 100 * DAY), banner("Camellya", 300 * DAY), banner("Jiyan", 400 * DAY)], ..Default::default() };
        let l = build(&lib(), Some(&sch), &HashMap::new(), &[], &[], 500 * DAY);
        assert_eq!(l.arrival.get(&1), Some(&(100 * DAY)), "o 1º banner, não a reprise");
        assert_eq!(l.arrival.get(&2), None, "4★ sem banner: sem data");
        assert_eq!(absent(&l, 200 * DAY), HashSet::from([3]));
        assert!(absent(&l, 50 * DAY).contains(&1));
        assert!(absent(&l, 500 * DAY).is_empty());
        assert_eq!((l.t0, l.t1), (100 * DAY, 500 * DAY));
        assert!(birth(&l, 3, 301 * DAY).is_some_and(|k| k < 0.2));
        assert_eq!(birth(&l, 3, 299 * DAY), None);
    }

    #[test]
    fn estreia_e_quem_chegou_na_versao_atual() {
        let v = |name: &str, start: i64, ver: &str| ScheduledBanner { version: ver.into(), ..banner(name, start) };
        // Jiyan estreou na 1.0 e volta em reprise na 2.0; Camellya estreia na 2.0; a 3.0 ainda não começou.
        let sch = Schedule { banners: vec![v("Jiyan", 100 * DAY, "1.0"), v("Camellya", 300 * DAY, "2.0"), v("Jiyan", 310 * DAY, "2.0"), v("Chixia", 900 * DAY, "3.0")], ..Default::default() };
        let l = build(&lib(), Some(&sch), &HashMap::new(), &[], &[], 500 * DAY);
        // (id, ordem na fonte, raridade): Jiyan 1, Chixia 2 (4★), Camellya 3.
        let order = [(1, 1, 5), (2, 2, 4), (3, 3, 5)];
        assert_eq!(l.debut(&order), vec![3], "reprise não é estreia; versão futura não conta");
        assert!(build(&lib(), None, &HashMap::new(), &[], &[], 500 * DAY).debut(&order).is_empty());
        // A agenda ainda não tem a versão nova: o 5★ mais novo que todos os datados é quem chega.
        let order = [(1, 1, 5), (2, 2, 4), (3, 3, 5), (4, 4, 5), (5, 5, 4)];
        assert_eq!(l.debut(&order), vec![4], "Camellya (versão anterior) e o 4★ sem banner não");
    }

    #[test]
    fn sem_fonte_nao_ha_regua() {
        let l = build(&lib(), None, &HashMap::new(), &[], &[], 500 * DAY);
        assert!(!l.has_data());
    }

    #[test]
    fn retrato_do_meta_mais_proximo_antes_da_data() {
        let shots = [10 * DAY, 20 * DAY, 40 * DAY];
        assert_eq!(meta_pos(&shots, 5 * DAY), None, "antes do 1º retrato não há meta");
        assert_eq!(meta_pos(&shots, 10 * DAY), Some(0.0));
        assert_eq!(meta_pos(&shots, 30 * DAY), Some(1.5));
        assert_eq!(meta_pos(&shots, 90 * DAY), Some(2.0));
    }

    #[test]
    fn datas() {
        assert_eq!(ymd(0), (1970, 1, 1));
        assert_eq!(ymd(feats::civil_days(2025, 2, 28) * DAY), (2025, 2, 28));
        assert_eq!(date_txt(feats::civil_days(2024, 12, 31) * DAY), "31/12/2024");
    }
}
