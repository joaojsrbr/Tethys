//! Recursos do Céu que cruzam outras partes do app (e alguns novos). Tudo de dado real:
//!
//! - **Chuva de meteoros**: as 5★ de personagem do histórico de convocações. Parado, cada estrela
//!   tirada ganha uma cratera por cópia e uma rachadura se veio de 50/50 perdido; "Reviver" toca
//!   o histórico em ordem, um meteoro por 5★.
//! - **Horizonte**: a agenda de banners (só 5★ em destaque têm data) sobre as estrelas: halo em
//!   quem está em banner agora, contagem para quem vem, cometa apagado para quem espera reprise.
//! - **Poço dos desejos**: estrelas que você quer; cruza a agenda com o seu pity (banner de
//!   personagem em destaque) e o que você digitou no planejador do Convene. Não projeta renda.
//! - **Névoa**: quem você não tem fica sob névoa; quem chegou desde a última visita estoura numa
//!   supernova.
//! - **Cinturão**: os materiais específicos dos planos de farm marcados, girando em volta do céu,
//!   ligados a quem os gasta.
//! - **Big Bang**: na Linha do tempo, as estrelas nascem na ordem da fonte (aproxima o lançamento).
//! - **Laço**: Shift+arrastar em volta de 2–3 estrelas cria o time em Equipes; o principal é quem
//!   tem os outros mais citados nos próprios guias.
//! - **Estrela binária**: compara duas estrelas lado a lado.
//! - **Em alta**: diferença de guias com time entre os dois últimos syncs.
//! - **Cartão do céu**: um pôster PNG do céu como está, sem os controles.
//! - **Pergunte ao céu**: perguntas na busca ("quem combina com Lucy e eu tenho").

use super::*;
use crate::roster::Roster;
use std::collections::{BTreeMap, BTreeSet};
use tethys_sync::convene::{self as cv, FiftyFifty, NextFive, Schedule, When};

pub(super) const KEY_WISHES: &str = "sky_wishes";
const KEY_SEEN: &str = "sky_seen_owned";
const KEY_TREND: &str = "sky_trend";
/// Duração do "Reviver" (s) e do Big Bang (s).
const REPLAY_S: f32 = 14.0;
const BANG_S: f32 = 16.0;

// ---------------------------------------------------------------------------
// Dados
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub(super) struct Meteor {
    pub id: u32,
    /// Instante (s desde 1970, hora do servidor tratada como UTC: só a ordem importa).
    pub at: i64,
    pub ff: Option<FiftyFifty>,
}

#[derive(Clone)]
pub(super) struct Pity {
    pub pity5: u32,
    pub hard: u32,
    pub next: NextFive,
}

/// Retrato de guias com time por Resonator, a cada sync.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct TrendStore {
    last: (u64, BTreeMap<u32, u32>),
    prev: Option<(u64, BTreeMap<u32, u32>)>,
}

/// O que os recursos precisam, lido uma vez por entrada na tela (ou depois de mudar algo).
#[derive(Clone)]
pub(super) struct Data {
    pub roster: Arc<Roster>,
    pub meteors: Vec<Meteor>,
    pub pity: Option<Pity>,
    pub budget: Option<u32>,
    pub schedule: Option<Arc<Schedule>>,
    pub now: i64,
    pub wishes: Vec<u32>,
    /// Quem chegou desde a última visita ao céu.
    pub newcomers: Vec<u32>,
    /// Guias com time: atual − sync anterior (só com dois syncs guardados).
    pub trend: HashMap<u32, i32>,
    pub trend_ready: bool,
    /// Material → (quem dos seus planos marcados gasta, todo mundo que gasta).
    pub belt: Vec<(u32, Vec<u32>, Vec<u32>)>,
    /// Máquina do tempo: o primeiro tiro de cada Resonator no histórico e o instante de cada
    /// tiro (em ordem), da conta importada mais recentemente.
    pub first_pull: HashMap<u32, i64>,
    pub pulls_at: Vec<i64>,
}

#[derive(Clone)]
struct Cached {
    stamp: (f64, u64, usize, usize),
    data: Arc<Data>,
}

pub(super) fn civil_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `AAAA-MM-DD hh:mm:ss` → segundos (UTC).
pub(super) fn parse_at(s: &str) -> Option<i64> {
    let (date, time) = s.split_once(' ').unwrap_or((s, "00:00:00"));
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|x| x.parse::<i64>().unwrap_or(0));
    let (h, mi, se) = (t.next().unwrap_or(0), t.next().unwrap_or(0), t.next().unwrap_or(0));
    Some(civil_days(y, m, dd) * 86_400 + h * 3600 + mi * 60 + se)
}

pub(super) fn ddmm(unix: i64) -> String {
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}/{m:02}")
}

fn days_left(secs: i64) -> String {
    let d = secs.div_euclid(86_400);
    match d {
        0 => format!("em {} h", (secs / 3600).max(1)),
        1 => "amanhã".into(),
        d => format!("em {d} dias"),
    }
}

fn banner_label(b: &cv::ScheduledBanner) -> String {
    if b.phase > 0 { format!("{} · fase {}", b.version, b.phase) } else { b.version.clone() }
}

fn en(r: &Resonator) -> &str {
    r.name.get("en").map(String::as_str).unwrap_or_default()
}

/// Lê tudo de novo quando a tela é reaberta (`entered`), quando há sync novo ou quando a lista
/// de desejos muda.
pub(super) fn data(ctx: &egui::Context, cx: &Ctx, lib: &Library) -> Arc<Data> {
    let sync = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()).map_or(0, |s| s.synced_at_unix);
    crate::user::init(ctx, &cx.store.data_dir);
    let wishes: Vec<u32> = crate::user::get(ctx, KEY_WISHES).unwrap_or_default();
    // A agenda chega depois (download em segundo plano): a chegada dela também refaz os dados.
    let (schedule, _) = crate::views::convene::schedule(ctx, &cx.store.data_dir);
    let sch_mark = schedule.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize);
    let stamp = (cx.entered, sync, wishes.len() * 1_000_003 + wishes.iter().map(|w| *w as usize).sum::<usize>(), sch_mark);
    let id = egui::Id::unique("sky_feats_data");
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id)) {
        if c.stamp == stamp {
            return c.data;
        }
    }
    let roster = crate::roster::get(ctx, cx.store, cx.entered);
    let now = crate::views::convene::now_unix();

    // Histórico: a conta importada mais recentemente.
    let mut meteors = vec![];
    let mut pity = None;
    let mut first_pull: HashMap<u32, i64> = HashMap::new();
    let mut pulls_at: Vec<i64> = vec![];
    let dir = &cx.store.data_dir;
    {
        if let Ok(conn) = cv::open(dir) {
            if let Some(p) = cv::profiles(&conn).ok().and_then(|v| v.into_iter().next()) {
                let pools = cv::load_pools(&conn, p.id).unwrap_or_default();
                let pulls = cv::load_pulls(&conn, p.id).unwrap_or_default();
                for x in &pulls {
                    let Some(at) = parse_at(&x.obtained_at) else { continue };
                    pulls_at.push(at);
                    if x.resource_type == "character" {
                        if let Ok(rid) = x.resource_id.parse::<u32>() {
                            let e = first_pull.entry(rid).or_insert(at);
                            *e = (*e).min(at);
                        }
                    }
                }
                pulls_at.sort_unstable();
                for pool in &pools {
                    let mine: Vec<cv::Pull> = pulls.iter().filter(|x| x.pool_type == pool.pool_type).cloned().collect();
                    if mine.is_empty() {
                        continue;
                    }
                    let stats = cv::pool_stats(pool, &mine);
                    for f in &stats.fives {
                        if f.pull.resource_type != "character" {
                            continue;
                        }
                        let (Ok(rid), Some(at)) = (f.pull.resource_id.parse::<u32>(), parse_at(&f.pull.obtained_at)) else { continue };
                        if lib.resonator(rid).is_some() {
                            meteors.push(Meteor { id: rid, at, ff: f.fifty_fifty });
                        }
                    }
                    // Banner de personagem em destaque (tipo 1): o pity que o Poço usa.
                    if pool.pool_type == 1 {
                        pity = Some(Pity { pity5: stats.pity5, hard: pool.hard_pity, next: stats.next });
                    }
                }
            }
        }
    }
    meteors.sort_by_key(|m| m.at);
    let budget = crate::user::get::<(u32, u32, u32)>(ctx, "convene_plan").map(|(a, c, _)| a / 160 + c);

    // Supernova: quem você tem e ainda não tinha sido visto no céu. Na primeira vez, todo mundo
    // conta como visto (sem chuva de supernovas).
    let seen: Option<BTreeSet<u32>> = crate::user::get(ctx, KEY_SEEN);
    let newcomers = match &seen {
        Some(s) => roster.owned.iter().filter(|id| !s.contains(id)).copied().collect(),
        None => {
            crate::user::set(ctx, KEY_SEEN, &roster.owned);
            vec![]
        }
    };

    // Em alta: um retrato por sync; a diferença é contra o sync anterior.
    let counts: BTreeMap<u32, u32> = lib.resonators.iter().filter_map(|r| cx.store.detail(r.id).and_then(|d| d.team.as_ref().map(|t| (r.id, t.guides)))).collect();
    let mut ts: TrendStore = crate::user::get(ctx, KEY_TREND).unwrap_or_default();
    if sync != 0 && ts.last.0 != sync && !counts.is_empty() {
        let old = std::mem::replace(&mut ts.last, (sync, counts.clone()));
        if old.0 != 0 {
            ts.prev = Some(old);
        }
        crate::user::set(ctx, KEY_TREND, &ts);
    }
    let trend_ready = ts.prev.is_some();
    let trend: HashMap<u32, i32> = match &ts.prev {
        Some((_, prev)) => ts.last.1.iter().map(|(id, n)| (*id, *n as i32 - prev.get(id).copied().unwrap_or(0) as i32)).filter(|(_, d)| *d != 0).collect(),
        None => HashMap::new(),
    };

    // Cinturão: materiais específicos (gastos por até 1/3 dos Resonators) dos planos marcados.
    let usage = cx.store.usage();
    let total = lib.resonators.len().max(1);
    let mut per_item: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (rid, plan) in cx.farm.iter().filter(|(_, p)| p.tracked) {
        let Some(d) = cx.store.detail(*rid) else { continue };
        let ids: BTreeSet<u32> = d.ascension.iter().flat_map(|a| &a.items).chain(d.skill_costs.iter().flat_map(|c| &c.items)).map(|i| i.id).collect();
        for it in ids {
            if usage.get(&it).is_some_and(|u| u.resonators.len() * 3 <= total) && lib.item(it).is_some() {
                per_item.entry(it).or_default().insert(*rid);
            }
        }
        let _ = plan;
    }
    let mut belt: Vec<(u32, Vec<u32>, Vec<u32>)> = per_item.into_iter().map(|(it, mine)| (it, mine.into_iter().collect(), usage.get(&it).map(|u| u.resonators.clone()).unwrap_or_default())).collect();
    belt.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(b.2.len().cmp(&a.2.len())).then(a.0.cmp(&b.0)));
    belt.truncate(10);

    let data = Arc::new(Data { roster, meteors, pity, budget, schedule, now, wishes, newcomers, trend, trend_ready, belt, first_pull, pulls_at });
    ctx.data_mut(|d| d.insert_temp(id, Cached { stamp, data: data.clone() }));
    data
}

pub(super) fn set_wishes(ctx: &egui::Context, w: &[u32]) {
    crate::user::set(ctx, KEY_WISHES, &w.to_vec());
}

/// Veredito do Poço para um desejo: frase e cor.
pub(super) fn verdict(d: &Data, r: &Resonator) -> (String, Color32) {
    if d.roster.has(r.id) {
        return ("você já tem · mais cópias viram sequência".into(), CALM);
    }
    let Some(sch) = &d.schedule else { return ("agenda de banners ainda não baixada".into(), FAINT) };
    let (when, b) = match sch.when(en(r), d.now) {
        When::Open(b) => (format!("banner aberto{}", b.end.map(|e| format!(" até {}", ddmm(e))).unwrap_or_default()), b),
        When::Next(b) => (format!("banner {} ({})", banner_label(b), days_left(b.start - d.now)), b),
        When::Rerun(b) => return (format!("esperando reprise · último em {}", banner_label(b)), MUTED),
        When::Unknown if r.rarity < 5 => return ("4★: aparece em vários banners, sem data própria".into(), FAINT),
        When::Unknown => return ("sem banner na agenda".into(), FAINT),
    };
    let _ = b;
    let (Some(p), Some(have)) = (&d.pity, d.budget) else {
        let why = if d.pity.is_none() { "importe o histórico no Convene para ver se dá" } else { "digite Astrite e bilhetes no planejador do Convene" };
        return (format!("{when} · {why}"), TEXT);
    };
    let left = p.hard.saturating_sub(p.pity5).max(1);
    let worst = match p.next {
        NextFive::FiftyFifty | NextFive::Unknown => left + p.hard,
        _ => left,
    };
    if have >= worst {
        (format!("{when} · cobre o pior caso ({have} de {worst} tiros)"), CALM)
    } else if have >= left {
        (format!("{when} · chega ao pity máximo; destaque garantido só se ganhar o 50/50 (faltam {} no pior caso)", worst - have), SIGNAL)
    } else {
        (format!("{when} · {} {} para o pity máximo", if left - have == 1 { "falta" } else { "faltam" }, plural(left - have, "tiro", "tiros")), LAMENT)
    }
}

// ---------------------------------------------------------------------------
// Estado da tela
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
pub(super) struct FeatState {
    /// Reviver as convocações: início.
    pub replay: Option<f64>,
    /// Big Bang: início.
    pub bang: Option<f64>,
    /// Supernovas na fila: (id, início).
    pub novas: Vec<(u32, f64)>,
    pub novas_checked: f64,
    /// Laço em andamento (pontos na tela).
    pub lasso: Vec<Pos2>,
    /// Aviso do laço (texto, quando).
    pub toast: Option<(String, f64)>,
    /// Comparação: escolhendo o par de `picking`; par aberto.
    pub picking: Option<u32>,
    pub compare: Option<(u32, u32)>,
    /// Painel do Poço aberto.
    pub well_open: bool,
    /// Cartão do céu: início do modo pôster e se a captura já foi pedida.
    pub poster: Option<(f64, bool)>,
    /// Onde a captura chega (o retorno vem fora do quadro).
    pub shot: Arc<std::sync::Mutex<Option<Arc<egui::ColorImage>>>>,
    /// Resposta da última pergunta na busca.
    pub answer: Option<String>,
    /// Material em foco no cinturão e onde ele está (o cartão vem por cima das estrelas).
    pub belt_hover: Option<(u32, Pos2)>,
}

/// O que o céu desenhou neste quadro, para os recursos se posicionarem.
pub(super) struct Scene<'a> {
    pub rect: Rect,
    pub plot: Rect,
    pub t: f64,
    pub reduced: bool,
    pub ids: &'a [u32],
    pub pos: &'a [Pos2],
    pub color: &'a [Color32],
    pub radius: &'a [f32],
    /// Ordem na fonte (0–1), a mesma da Linha do tempo.
    pub order: &'a [f32],
    pub ptr: Option<Pos2>,
    /// Peso animado de cada camada (0–1) e o da Linha do tempo.
    pub k: &'a [f32; N_LAYERS],
    pub timeline: f32,
    /// Câmera: centro do quadro, zoom e deslocamento (mundo → tela).
    pub cam: (Pos2, f32, Vec2),
    /// Cauda em quem espera reprise. Na Galáxia as estrelas já deixam rastro: uma segunda cauda, em
    /// outra direção, confundiria.
    pub tails: bool,
}

impl Scene<'_> {
    fn at(&self, id: u32) -> Option<usize> {
        self.ids.iter().position(|x| *x == id)
    }
}

// ---------------------------------------------------------------------------
// Antes das estrelas
// ---------------------------------------------------------------------------

/// Névoa, horizonte (halos), cinturão, binária e o rastro do laço. Devolve o material em foco.
pub(super) fn under(p: &egui::Painter, ui: &egui::Ui, cx: &Ctx, lib: &Library, fs: &mut FeatState, d: &Data, sc: &Scene) {
    let on = |l: Layer| sc.k[l as usize];
    let tf = sc.t as f32;
    // Névoa sobre quem você não tem.
    let fog = on(Layer::Fog);
    if fog > 0.0 {
        for (i, id) in sc.ids.iter().enumerate() {
            if d.roster.has(*id) {
                continue;
            }
            let drift = if sc.reduced { 0.0 } else { (tf * 0.2 + *id as f32).sin() * 6.0 };
            radial(p, sc.pos[i] + vec2(drift, 0.0), Vec2::splat(26.0 + 6.0 * ((*id % 5) as f32)), with_alpha(Color32::from_rgb(0x8A, 0x93, 0xA8), 0.07 * fog));
        }
    }
    // Horizonte: halo em quem está em banner agora; anel tracejado em quem vem.
    let hz = on(Layer::Horizon);
    if hz > 0.0 {
        if let Some(sch) = &d.schedule {
            for (i, id) in sc.ids.iter().enumerate() {
                let Some(r) = lib.resonator(*id) else { continue };
                match sch.when(en(r), d.now) {
                    When::Open(_) => {
                        let pulse = if sc.reduced { 0.5 } else { (tf * 2.0).sin() * 0.5 + 0.5 };
                        radial(p, sc.pos[i], Vec2::splat(40.0 + 14.0 * pulse), with_alpha(SIGNAL, (0.18 + 0.12 * pulse) * hz));
                        p.circle_stroke(sc.pos[i], sc.radius[i] + 9.0 + 3.0 * pulse, Stroke::new(1.4, with_alpha(SIGNAL, 0.8 * hz)));
                    }
                    When::Next(_) => {
                        let rot = if sc.reduced { 0.0 } else { tf * 0.5 };
                        for k in 0..16 {
                            let a0 = rot + k as f32 / 16.0 * TAU;
                            let rr = sc.radius[i] + 10.0;
                            p.line_segment([sc.pos[i] + vec2(a0.cos(), a0.sin()) * rr, sc.pos[i] + vec2((a0 + 0.2).cos(), (a0 + 0.2).sin()) * rr], Stroke::new(1.0, with_alpha(STAR, 0.6 * hz)));
                        }
                    }
                    When::Rerun(_) if sc.tails => {
                        // Cometa que já passou: cauda apagada para fora do centro.
                        let dir = (sc.pos[i] - sc.plot.center()).normalized();
                        let tail = sc.pos[i] + dir * 26.0;
                        p.line_segment([sc.pos[i] + dir * (sc.radius[i] + 3.0), tail], Stroke::new(1.0, with_alpha(MUTED, 0.35 * hz)));
                    }
                    When::Rerun(_) | When::Unknown => {}
                }
            }
        }
    }
    // Desejos: um fio dourado até o canto do Poço (o painel fica embaixo à esquerda).
    for id in &d.wishes {
        if let Some(i) = sc.at(*id) {
            p.circle_stroke(sc.pos[i], sc.radius[i] + 6.0, Stroke::new(1.0, with_alpha(rarity_color(5), 0.7)));
        }
    }
    // Cinturão de materiais.
    fs.belt_hover = None;
    let bk = on(Layer::Belt);
    if bk > 0.0 && !d.belt.is_empty() {
        // Um cinturão de asteroides de verdade, no espaço do céu (acompanha zoom e arrasto), em
        // volta de todas as estrelas. Sem fios em repouso: cada Resonator dos seus planos ganha
        // luas pequenas (uma por material); os fios só aparecem com o mouse num material.
        let (c0, zoom, pan) = sc.cam;
        let c = c0 + pan;
        let zs = zoom.sqrt().clamp(0.85, 1.5);
        let (ax, ay) = (sc.plot.width() * 0.52 * zoom, sc.plot.height() * 0.52 * zoom);
        let at = |a: f32, j: f32| c + vec2(a.cos() * ax * j, a.sin() * ay * j);
        let spin = if sc.reduced { 0.0 } else { tf * 0.012 };
        let belt_col = Layer::Belt.color();
        // Brilho difuso da faixa.
        let ring: Vec<Pos2> = (0..=160).map(|k| at(k as f32 / 160.0 * TAU, 1.0)).collect();
        for (w, al) in [(46.0, 0.018), (22.0, 0.03), (8.0, 0.04)] {
            p.add(egui::Shape::line(ring.clone(), Stroke::new(w * zs, with_alpha(belt_col, al * bk))));
        }
        // Rochas: cada uma no seu raio e na sua velocidade (as de dentro andam mais rápido).
        let mut rng = Rng::new(4242);
        for _ in 0..360 {
            let a0 = rng.next() * TAU;
            let off = (rng.next() + rng.next() + rng.next() - 1.5) * 0.06;
            let q = at(a0 + spin * (1.0 - off * 6.0), 1.0 + off);
            let s = (0.5 + 1.9 * rng.next().powi(3)) * zs;
            let col = mix(mix(FAINT, belt_col, rng.next()), STAR, 0.2 * rng.next());
            let al = (0.15 + 0.5 * rng.next()) * bk;
            if sc.rect.expand(4.0).contains(q) {
                p.circle_filled(q, s, with_alpha(col, al));
            }
        }
        // Materiais: asteroides grandes na faixa.
        let n = d.belt.len();
        let ir = 15.0 * zs;
        let mut hover: Option<(usize, Pos2)> = None;
        for (k, (it, mine, _)) in d.belt.iter().enumerate() {
            let a = -FRAC_PI_2 + (k as f32 + 0.5) / n as f32 * TAU + spin;
            let q = at(a, 1.0);
            if !sc.rect.expand(ir * 2.0).contains(q) {
                continue;
            }
            let hit = sc.ptr.is_some_and(|m| m.distance(q) < ir + 5.0);
            let hk = ui.ctx().animate_bool_with_time(egui::Id::unique(("sky_belt_hov", *it)), hit, crate::motion::QUICK);
            if hit {
                hover = Some((k, q));
            }
            let rr = ir * (1.0 + 0.15 * hk);
            radial(p, q, Vec2::splat(rr * 2.8), with_alpha(belt_col, (0.12 + 0.25 * hk) * bk));
            p.circle_filled(q, rr, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94 * bk));
            p.circle_stroke(q, rr, Stroke::new(1.0 + hk, with_alpha(mix(belt_col, STAR, hk), (0.45 + 0.5 * hk) * bk)));
            if let Some(icon) = lib.item(*it).and_then(|x| x.icon.as_ref()) {
                paint_icon(ui, &cx.store.asset_uri(icon), Rect::from_center_size(q, Vec2::splat(rr * 1.55)), with_alpha(Color32::WHITE, bk));
            }
            // Quantos dos seus planos gastam (selo, só se mais de um).
            if mine.len() > 1 {
                let b = q + vec2(rr * 0.78, -rr * 0.78);
                p.circle_filled(b, 7.5, with_alpha(belt_col, bk));
                p.text(b, Align2::CENTER_CENTER, mine.len().to_string(), FontId::new(FS_LABEL - 1.0, theme::strong()), with_alpha(BASE, bk));
            }
        }
        // Luas: uma por material dos seus planos, girando em volta de quem o gasta.
        let focus_mat = hover.map(|(k, _)| k);
        let mut moons: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (k, (_, mine, _)) in d.belt.iter().enumerate() {
            for id in mine {
                moons.entry(*id).or_default().push(k);
            }
        }
        for (id, ks) in &moons {
            let Some(i) = sc.at(*id) else { continue };
            for (m, k) in ks.iter().take(4).enumerate() {
                let ang = if sc.reduced { 0.0 } else { tf * (0.9 - 0.15 * m as f32) } + m as f32 * 2.1 + *id as f32;
                let rr = sc.radius[i] + 6.0 + 3.5 * m as f32;
                let lit = focus_mat.is_none_or(|f| f == *k);
                p.circle_filled(sc.pos[i] + vec2(ang.cos(), ang.sin()) * rr, if focus_mat == Some(*k) { 2.4 } else { 1.5 }, with_alpha(mix(belt_col, STAR, 0.3), if lit { 0.85 } else { 0.25 } * bk));
            }
        }
        // Em foco: fios curvos até todo mundo que gasta o material (cheio para os seus planos).
        if let Some((k, q)) = hover {
            let (it, mine, all) = &d.belt[k];
            fs.belt_hover = Some((*it, q));
            for id in all {
                let Some(i) = sc.at(*id) else { continue };
                let to = sc.pos[i];
                let mid = q + (to - q) * 0.5;
                let ctrl = mid + (c - mid) * 0.25;
                let own = mine.contains(id);
                let stroke = Stroke::new(if own { 1.4 } else { 1.0 }, with_alpha(belt_col, if own { 0.6 } else { 0.28 } * bk));
                p.add(egui::epaint::QuadraticBezierShape::from_points_stroke([q, ctrl, to], false, Color32::TRANSPARENT, stroke));
                p.circle_stroke(to, sc.radius[i] + 4.0, Stroke::new(1.0, with_alpha(belt_col, if own { 0.85 } else { 0.4 } * bk)));
            }
        }
    }
    // Binária: as duas estrelas presas numa órbita comum.
    if let Some((a, b)) = fs.compare {
        if let (Some(i), Some(j)) = (sc.at(a), sc.at(b)) {
            let (pa, pb) = (sc.pos[i], sc.pos[j]);
            let mid = pa + (pb - pa) * 0.5;
            let rr = pa.distance(pb) / 2.0;
            p.circle_stroke(mid, rr, Stroke::new(1.0, with_alpha(STAR, 0.25)));
            let ph = if sc.reduced { 0.0 } else { tf * 0.8 };
            for k in 0..2 {
                let ang = ph + k as f32 * PI;
                let q = mid + vec2(ang.cos(), ang.sin()) * rr;
                radial(p, q, Vec2::splat(12.0), with_alpha(if k == 0 { sc.color[i] } else { sc.color[j] }, 0.6));
            }
            p.line_segment([pa, pb], Stroke::new(1.0, with_alpha(STAR, 0.35)));
        }
    }
    // Laço em andamento.
    if fs.lasso.len() > 1 {
        let mut pts = fs.lasso.clone();
        pts.push(fs.lasso[0]);
        p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.4, with_alpha(STAR, 0.8)), 6.0, 4.0));
        let inside: Vec<usize> = (0..sc.ids.len()).filter(|i| point_in(&fs.lasso, sc.pos[*i])).collect();
        for i in inside {
            p.circle_stroke(sc.pos[i], sc.radius[i] + 7.0, Stroke::new(1.5, with_alpha(STAR, 0.8)));
        }
    }
}

/// Multiplicador de opacidade de cada estrela (névoa e Big Bang).
pub(super) fn star_alpha(fs: &FeatState, d: &Data, sc_t: f64, order: f32, id: u32, fog: f32, timeline: f32) -> f32 {
    let mut a = 1.0;
    if fog > 0.0 && !d.roster.has(id) {
        a *= 1.0 - 0.82 * fog;
    }
    if let Some(t0) = fs.bang {
        let c = bang_cut(sc_t, t0);
        a *= (((c - order) * 60.0).clamp(0.0, 1.0) * timeline) + (1.0 - timeline);
    }
    a
}

fn bang_cut(t: f64, t0: f64) -> f32 {
    let k = ((t - t0) as f32 / BANG_S).clamp(0.0, 1.0);
    // Começa devagar (o primeiro lançamento) e acelera até hoje.
    -0.02 + 1.04 * k
}

pub(super) fn point_in(poly: &[Pos2], q: Pos2) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y + 1e-6) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

// ---------------------------------------------------------------------------
// Depois das estrelas
// ---------------------------------------------------------------------------

/// Meteoros, supernovas, rótulos do horizonte, Em alta e o Big Bang.
pub(super) fn over(p: &egui::Painter, ui: &egui::Ui, lib: &Library, fs: &mut FeatState, d: &Data, sc: &Scene) {
    let on = |l: Layer| sc.k[l as usize];
    let timeline = sc.timeline;
    let tf = sc.t as f32;
    let mut busy = false;
    // --- Meteoros ---
    let mk = on(Layer::Meteors);
    if mk > 0.0 && !d.meteors.is_empty() {
        match fs.replay {
            Some(t0) => {
                let (first, last) = (d.meteors[0].at, d.meteors[d.meteors.len() - 1].at);
                let span = (last - first).max(1) as f32;
                let k = ((sc.t - t0) as f32 / REPLAY_S).clamp(0.0, 1.0);
                let cur = first as f32 + span * k;
                for (n, m) in d.meteors.iter().enumerate() {
                    let Some(i) = sc.at(m.id) else { continue };
                    let u = (m.at - first) as f32 / span;
                    // Cada meteoro cai em 0,7 s a partir do seu instante na trilha.
                    let f = (k - u) * REPLAY_S / 0.7;
                    if f < 0.0 {
                        continue;
                    }
                    let q = sc.pos[i];
                    let col = if matches!(m.ff, Some(FiftyFifty::Lost)) { LAMENT } else { rarity_color(5) };
                    if f < 1.0 {
                        let from = q + vec2(-220.0, -160.0) * (1.0 - ease_out(f)) * (1.0 + (n % 3) as f32 * 0.2);
                        let head = from;
                        let tail = head + vec2(-60.0, -44.0);
                        p.line_segment([tail, head], Stroke::new(2.0, with_alpha(col, 0.8)));
                        radial(p, head, Vec2::splat(14.0), with_alpha(col, 0.7));
                    } else if f < 2.2 {
                        let e = (f - 1.0) / 1.2;
                        p.circle_stroke(q, 6.0 + 30.0 * ease_out(e), Stroke::new(2.0 * (1.0 - e), with_alpha(col, 0.9 * (1.0 - e))));
                        radial(p, q, Vec2::splat(40.0 * (1.0 - e) + 6.0), with_alpha(col, 0.5 * (1.0 - e)));
                    }
                    if f >= 1.0 {
                        crater(p, q, sc.radius[i], d, m.id, sc.t, Some(m.at));
                    }
                }
                // Data corrente da trilha.
                let day = ddmm(cur as i64);
                let y = ((cur as i64).div_euclid(86_400 * 365) + 1970) as i32;
                let g = p.layout_no_wrap(format!("{day}/{y}"), FontId::new(FS_PAGE, theme::display()), with_alpha(STAR, 0.85));
                p.galley(pos2(sc.plot.center().x - g.size().x / 2.0, sc.rect.top() + 90.0), g, STAR);
                if k < 1.0 {
                    busy = true;
                } else if sc.t - t0 > REPLAY_S as f64 + 2.5 {
                    fs.replay = None;
                }
            }
            None => {
                let ids: BTreeSet<u32> = d.meteors.iter().map(|m| m.id).collect();
                for id in ids {
                    if let Some(i) = sc.at(id) {
                        crater(p, sc.pos[i], sc.radius[i], d, id, sc.t, None);
                    }
                }
            }
        }
    }
    // --- Supernovas (chegou desde a última visita) ---
    if fs.novas_checked == 0.0 {
        fs.novas_checked = sc.t;
        fs.novas = d.newcomers.iter().enumerate().map(|(k, id)| (*id, sc.t + 1.2 + k as f64 * 1.1)).collect();
        if !d.newcomers.is_empty() {
            crate::user::set(ui.ctx(), KEY_SEEN, &d.roster.owned);
        }
    }
    for (id, t0) in &fs.novas {
        let e = ((sc.t - t0) as f32 / 2.4).clamp(0.0, 1.0);
        if sc.t < *t0 || e >= 1.0 || sc.reduced {
            busy |= sc.t < *t0;
            continue;
        }
        busy = true;
        let Some(i) = sc.at(*id) else { continue };
        let q = sc.pos[i];
        let col = sc.color[i];
        radial(p, q, Vec2::splat(30.0 + 160.0 * ease_out(e)), with_alpha(mix(col, STAR, 0.5), 0.55 * (1.0 - e)));
        for k in 0..3 {
            let ek = (e - k as f32 * 0.12).clamp(0.0, 1.0);
            p.circle_stroke(q, 8.0 + 120.0 * ease_out(ek), Stroke::new(2.5 * (1.0 - ek), with_alpha(col, 0.8 * (1.0 - ek))));
        }
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU + *id as f32;
            let l0 = 10.0 + 60.0 * ease_out(e);
            p.line_segment([q + vec2(a.cos(), a.sin()) * l0, q + vec2(a.cos(), a.sin()) * (l0 + 14.0)], Stroke::new(1.2, with_alpha(STAR, 0.8 * (1.0 - e))));
        }
        if let Some(r) = lib.resonator(*id) {
            let a = (1.0 - ((e - 0.7) / 0.3).clamp(0.0, 1.0)) * (e * 6.0).min(1.0);
            let g = p.layout_no_wrap(format!("Chegou: {}", loc(&r.name)), FontId::new(FS_READOUT, theme::display()), STAR);
            p.galley(q + vec2(-g.size().x / 2.0, -sc.radius[i] - 46.0 - 10.0 * e), g, with_alpha(STAR, a));
        }
    }
    // --- Horizonte: rótulos de data ---
    let hz = on(Layer::Horizon);
    if hz > 0.0 {
        if let Some(sch) = &d.schedule {
            for (i, id) in sc.ids.iter().enumerate() {
                let Some(r) = lib.resonator(*id) else { continue };
                let (text, col) = match sch.when(en(r), d.now) {
                    When::Open(b) => (b.end.map_or("em banner".to_string(), |e| format!("em banner até {}", ddmm(e))), SIGNAL),
                    When::Next(b) => (format!("{} · {}", banner_label(b), days_left(b.start - d.now)), STAR),
                    _ => continue,
                };
                let g = p.layout_no_wrap(text, FontId::proportional(FS_LABEL - 1.0), col);
                let at = sc.pos[i] + vec2(sc.radius[i] + 14.0, -sc.radius[i] - 14.0);
                let br = Rect::from_min_size(at, g.size() + vec2(10.0, 4.0));
                p.rect(br, 8.0, with_alpha(BASE, 0.85 * hz), Stroke::new(1.0, with_alpha(col, 0.5 * hz)), egui::StrokeKind::Inside);
                p.galley(br.min + vec2(5.0, 2.0), g, with_alpha(col, hz));
            }
        }
    }
    // --- Em alta ---
    let tk = on(Layer::Trend);
    if tk > 0.0 {
        for (id, dlt) in &d.trend {
            let Some(i) = sc.at(*id) else { continue };
            let q = sc.pos[i];
            let up = *dlt > 0;
            let col = if up { CALM } else { LAMENT };
            let rise = if sc.reduced { 0.0 } else { (tf * 0.8 + *id as f32 * 0.37).rem_euclid(1.0) };
            // Rastro: três chevrons subindo (ou descendo) e sumindo.
            for k in 0..3 {
                let u = (rise + k as f32 / 3.0).rem_euclid(1.0);
                let y = if up { -sc.radius[i] - 6.0 - 26.0 * u } else { sc.radius[i] + 6.0 + 26.0 * u };
                let c = q + vec2(0.0, y);
                let s = if up { -1.0 } else { 1.0 };
                let a = with_alpha(col, 0.8 * (1.0 - u) * tk);
                p.line_segment([c + vec2(-4.0, -3.0 * s), c], Stroke::new(1.3, a));
                p.line_segment([c, c + vec2(4.0, -3.0 * s)], Stroke::new(1.3, a));
            }
            let g = p.layout_no_wrap(format!("{}{}", if up { "+" } else { "−" }, super::plural(dlt.abs(), "guia", "guias")), FontId::monospace(FS_LABEL - 1.0), col);
            p.galley(q + vec2(sc.radius[i] + 8.0, -g.size().y / 2.0), g, with_alpha(col, tk));
        }
        if !d.trend_ready {
            busy |= false;
        }
    }
    // --- Cinturão: cartão do material em foco ---
    if let Some((it, q)) = fs.belt_hover {
        if let (Some(item), Some((_, mine, all))) = (lib.item(it), d.belt.iter().find(|b| b.0 == it)) {
            let names: Vec<&str> = mine.iter().filter_map(|id| lib.resonator(*id)).map(|r| loc(&r.name)).collect();
            let col = Layer::Belt.color();
            let w = 260.0;
            let title = p.layout(loc(&item.name).to_string(), FontId::new(FS_BODY, theme::strong()), STAR, w - 24.0);
            let body = p.layout(format!("Nos seus planos: {}", names.join(", ")), FontId::proportional(FS_LABEL - 1.0), TEXT, w - 24.0);
            let foot = p.layout_no_wrap(super::plural(all.len(), "Resonator gasta este material", "Resonators gastam este material"), FontId::proportional(FS_LABEL - 1.0), MUTED);
            let h = title.size().y + body.size().y + foot.size().y + 12.0 + 2.0 * S2;
            let mut r = Rect::from_min_size(q + vec2(24.0, -h / 2.0), vec2(w, h));
            if r.right() > sc.rect.right() - 8.0 {
                r = r.translate(vec2(-(w + 48.0), 0.0));
            }
            let r = r.translate(vec2(0.0, (sc.rect.top() + 8.0 - r.top()).max(0.0) + (sc.rect.bottom() - 8.0 - r.bottom()).min(0.0)));
            p.add(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: with_alpha(Color32::BLACK, 0.45) }.as_shape(r, 12.0));
            p.rect(r, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.95), Stroke::new(1.0, with_alpha(col, 0.45)), egui::StrokeKind::Inside);
            let mut y = r.top() + S2;
            let (th, bh) = (title.size().y, body.size().y);
            p.galley(pos2(r.left() + 12.0, y), title, STAR);
            y += th + 6.0;
            p.galley(pos2(r.left() + 12.0, y), body, TEXT);
            y += bh + 6.0;
            p.galley(pos2(r.left() + 12.0, y), foot, MUTED);
        }
    }
    // --- Big Bang ---
    if let Some(t0) = fs.bang {
        let c = bang_cut(sc.t, t0);
        if timeline > 0.01 {
            // Linha de varredura na ordem da fonte (x da Linha do tempo).
            let x = sc.plot.left() + sc.plot.width() * c.clamp(0.0, 1.0);
            let xs = sc.pos.iter().zip(sc.order).filter(|(_, o)| (**o - c).abs() < 0.03).map(|(q, _)| q.x).next().unwrap_or(x);
            p.vline(xs, sc.rect.y_range(), Stroke::new(1.0, with_alpha(SYN, 0.5 * timeline)));
            radial(p, pos2(xs, sc.plot.center().y), vec2(60.0, sc.plot.height() * 0.6), with_alpha(SYN, 0.08 * timeline));
            let born: Vec<usize> = (0..sc.ids.len()).filter(|i| c - sc.order[*i] > 0.0 && c - sc.order[*i] < 0.03).collect();
            for i in &born {
                let e = (c - sc.order[*i]) / 0.03;
                p.circle_stroke(sc.pos[*i], 4.0 + 30.0 * e, Stroke::new(2.0 * (1.0 - e), with_alpha(sc.color[*i], 0.9 * (1.0 - e))));
            }
            let n_born = sc.order.iter().filter(|o| **o <= c).count();
            let newest = (0..sc.ids.len()).filter(|i| sc.order[*i] <= c).max_by(|a, b| sc.order[*a].total_cmp(&sc.order[*b]));
            let name = newest.and_then(|i| lib.resonator(sc.ids[i])).map(|r| loc(&r.name).to_string()).unwrap_or_default();
            let g = p.layout_no_wrap(super::plural(n_born, "estrela", "estrelas"), FontId::new(FS_PAGE, theme::display()), STAR);
            p.galley(pos2(sc.plot.center().x - g.size().x / 2.0, sc.rect.top() + 90.0), g, with_alpha(STAR, timeline));
            if !name.is_empty() {
                p.text(pos2(sc.plot.center().x, sc.rect.top() + 132.0), Align2::CENTER_TOP, format!("a mais nova: {name}"), FontId::proportional(FS_BODY), with_alpha(MUTED, timeline));
            }
        }
        if (sc.t - t0) as f32 > BANG_S + 2.0 {
            fs.bang = None;
        } else {
            busy = true;
        }
    }
    if busy {
        ui.ctx().request_repaint();
    }
}

/// Crateras: uma por cópia tirada; rachadura se alguma veio de 50/50 perdido. `upto` limita às
/// 5★ até aquele instante (no Reviver).
fn crater(p: &egui::Painter, q: Pos2, r: f32, d: &Data, id: u32, _t: f64, upto: Option<i64>) {
    let mine: Vec<&Meteor> = d.meteors.iter().filter(|m| m.id == id && upto.is_none_or(|u| m.at <= u)).collect();
    let gold = rarity_color(5);
    for k in 0..mine.len().min(4) {
        p.circle_stroke(q, r + 4.0 + 3.0 * k as f32, Stroke::new(1.0, with_alpha(gold, 0.55 - 0.1 * k as f32)));
    }
    if mine.len() > 1 {
        let g = p.layout_no_wrap(format!("×{}", mine.len()), FontId::monospace(FS_LABEL - 1.0), gold);
        p.galley(q + vec2(r + 8.0, r + 2.0), g, gold);
    }
    if mine.iter().any(|m| matches!(m.ff, Some(FiftyFifty::Lost))) {
        let a = q + vec2(-r - 3.0, -r - 1.0);
        p.line_segment([a, q + vec2(-1.0, 1.0)], Stroke::new(1.2, with_alpha(LAMENT, 0.8)));
        p.line_segment([q + vec2(-1.0, 1.0), q + vec2(r + 2.0, r + 4.0)], Stroke::new(1.2, with_alpha(LAMENT, 0.8)));
    }
}

// ---------------------------------------------------------------------------
// Laço
// ---------------------------------------------------------------------------

/// Shift+arrastar: desenha o laço. Ao soltar, 2–3 estrelas viram um time em Equipes.
/// Devolve `true` enquanto o laço está em uso (o céu não arrasta a câmera).
pub(super) fn lasso(ui: &egui::Ui, cx: &mut Ctx, resp: &egui::Response, fs: &mut FeatState, sc: &Scene) -> bool {
    let shift = ui.input(|i| i.modifiers.shift);
    if resp.drag_started() && shift {
        fs.lasso.clear();
    }
    if resp.dragged() && (shift || !fs.lasso.is_empty()) {
        if let Some(q) = resp.interact_pointer_pos() {
            if fs.lasso.last().is_none_or(|l| l.distance(q) > 4.0) {
                fs.lasso.push(q);
            }
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        return true;
    }
    if resp.drag_stopped() && !fs.lasso.is_empty() {
        let inside: Vec<u32> = (0..sc.ids.len()).filter(|i| point_in(&fs.lasso, sc.pos[*i])).map(|i| sc.ids[i]).collect();
        fs.lasso.clear();
        match inside.len() {
            2 | 3 => {
                // Principal: quem tem os outros mais citados nos próprios guias (empate: mais guias).
                let score = |m: u32| -> (u32, u32) {
                    let Some(t) = cx.store.detail(m).and_then(|d| d.team.clone()) else { return (0, 0) };
                    let s = inside.iter().filter(|x| **x != m).map(|x| t.presence.iter().find(|p| p.0 == *x).map_or(0, |p| p.1)).sum();
                    (s, t.guides)
                };
                let main = *inside.iter().max_by_key(|m| score(**m)).expect("2 ou 3");
                let mates: Vec<u32> = inside.iter().copied().filter(|x| *x != main).collect();
                cx.actions.push(crate::app::Action::NewTeam(main, mates));
            }
            0 => {}
            n => fs.toast = Some((format!("O laço pega 2 ou 3 estrelas (pegou {n})."), ui.input(|i| i.time))),
        }
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Pergunte ao céu
// ---------------------------------------------------------------------------

/// Respostas a perguntas na busca. `None` = não é pergunta (a busca normal segue).
pub(super) fn ask(store: &Store, lib: &Library, d: &Data, q: &str) -> Option<(Vec<u32>, String)> {
    let f = fold(q);
    let words = ["combina", "time", "material", "farm", "arma", "tenho", "falta", "banner", "alta", "meus", "minhas", "desejo", "build", "sonata"];
    if !words.iter().any(|w| f.contains(w)) {
        return None;
    }
    // O Resonator citado (o nome mais longo que aparece na pergunta).
    let who = lib.resonators.iter().filter(|r| {
        let n = fold(loc(&r.name));
        n.len() >= 3 && f.contains(&n)
    }).max_by_key(|r| loc(&r.name).len());
    let only_mine = f.contains("tenho") && !f.contains("nao tenho") && !f.contains("falta");
    let only_missing = f.contains("nao tenho") || f.contains("falta");
    let keep = |ids: Vec<u32>| -> Vec<u32> {
        ids.into_iter().filter(|id| (!only_mine || d.roster.has(*id)) && (!only_missing || !d.roster.has(*id))).collect()
    };
    let tail = if only_mine { " que você tem" } else if only_missing { " que você não tem" } else { "" };
    if let Some(r) = who {
        let rel = relations(store, lib, r.id);
        let name = loc(&r.name);
        if f.contains("material") || f.contains("farm") {
            let ids = keep(rel.farm.iter().map(|x| x.0).collect());
            return Some((with(r.id, &ids), format!("{} gastam materiais em comum com {name}{tail}", ids.len())));
        }
        if f.contains("build") || f.contains("sonata") {
            let ids = keep(rel.builds.iter().map(|t| t.id).collect());
            return Some((with(r.id, &ids), format!("{} dividem eco principal ou sonata com {name}{tail}", ids.len())));
        }
        if f.contains("arma") {
            let ids = keep(rel.weapons.iter().map(|x| x.0).collect());
            return Some((with(r.id, &ids), format!("{} têm armas recomendadas em comum com {name}{tail}", ids.len())));
        }
        // Combina / time: colegas dos guias dele e quem o leva.
        let mut ids: Vec<u32> = rel.team.iter().flat_map(|(m, _, alts)| std::iter::once(*m).chain(alts.iter().copied())).collect();
        ids.extend(rel.calls.iter().map(|c| c.by));
        ids.sort_unstable();
        ids.dedup();
        let ids = keep(ids);
        return Some((with(r.id, &ids), format!("{} combinam com {name} nos guias{tail}", ids.len())));
    }
    if f.contains("banner") {
        let Some(sch) = &d.schedule else { return Some((vec![], "Agenda de banners ainda não baixada".into())) };
        let ids: Vec<u32> = keep(lib.resonators.iter().filter(|r| matches!(sch.when(en(r), d.now), When::Open(_) | When::Next(_))).map(|r| r.id).collect());
        return Some((ids.clone(), format!("{} em banner agora ou confirmados{tail}", ids.len())));
    }
    if f.contains("alta") {
        let ids: Vec<u32> = d.trend.iter().filter(|(_, v)| **v > 0).map(|(k, _)| *k).collect();
        let msg = if d.trend_ready { format!("{} ganharam guias desde o sync anterior", ids.len()) } else { "Em alta precisa de dois syncs guardados".into() };
        return Some((keep(ids), msg));
    }
    if f.contains("desejo") {
        return Some((d.wishes.clone(), format!("{} no Poço dos desejos", d.wishes.len())));
    }
    if only_mine || f.contains("meus") || f.contains("minhas") {
        let ids: Vec<u32> = d.roster.owned.iter().copied().collect();
        return Some((ids.clone(), format!("Você tem {}", ids.len())));
    }
    if only_missing {
        let ids: Vec<u32> = lib.resonators.iter().map(|r| r.id).filter(|id| !d.roster.has(*id)).collect();
        return Some((ids.clone(), format!("Faltam {}", ids.len())));
    }
    None
}

fn with(id: u32, ids: &[u32]) -> Vec<u32> {
    std::iter::once(id).chain(ids.iter().copied()).collect()
}

// ---------------------------------------------------------------------------
// Painéis (por cima do céu)
// ---------------------------------------------------------------------------

/// Barra de recursos (Reviver, Big Bang, Poço, Cartão) e os painéis do Poço e da comparação.
/// Devolve os retângulos ocupados (o céu não reage embaixo deles).
pub(super) fn panels(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, st: &mut SkyState, d: &Data, area: Rect, right_pad: f32) -> Vec<Rect> {
    let mut blocked = vec![];
    if st.feats.poster.is_some() {
        return blocked;
    }
    let t = ui.input(|i| i.time);
    // --- Instrumentos ---
    let mut items: Vec<(&str, &str, bool)> = vec![];
    let timeline = st.mode == Mode::Timeline;
    if !d.meteors.is_empty() && st.on(Layer::Meteors) {
        // O começo de cada rótulo é o ícone Lucide (`theme::icon`), antes dos dois espaços.
        items.push(("\u{e14a}  Reviver convocações", "Toca o seu histórico: um meteoro por 5★, na ordem em que vieram", st.feats.replay.is_some()));
    }
    if timeline {
        items.push(("\u{e416}  Big Bang", "As estrelas nascem na ordem da fonte (aproxima o lançamento)", st.feats.bang.is_some()));
    }
    items.push(("\u{e35a}  Poço dos desejos", "Quem você quer, a agenda e se o seu pity e Astrite dão conta", st.feats.well_open));
    items.push(("\u{e0f9}  Cartão do céu", "Salva uma imagem do céu como está, sem os controles", false));
    // Os instrumentos das constelações (régua, lâmina, astrolábio, cinema) não aparecem na Galáxia.
    let plain = !st.in_galaxy();
    // Só com parceiros nos guias (sem eles, o instrumento não teria o que mostrar).
    if plain && st.sel.is_some_and(|id| st.graph.as_ref().is_some_and(|g| g.neighbors(id).len() >= 2)) {
        items.push(("\u{e09f}  Astrolábio", "Os parceiros da estrela em foco voam para um anel em volta dela; clique em dois para montar o trio (tecla A)", st.astro.as_ref().is_some_and(super::astrolabe::active)));
    }
    if plain {
        items.push(("\u{e09c}  Céu dividido", "Uma lâmina arrastável divide o céu: à direita, a lente do que você tem (ou dos favoritos)", st.split.is_some_and(|s| s.closing.is_none())));
        items.push(("\u{e1f4}  Máquina do tempo", "Leva o céu para uma data: quem já tinha chegado, os banners abertos, a sua conta e o meta naquele dia (tecla P)", st.chrono.is_some()));
        items.push(("\u{e29a}  Cinema", "O céu sem controles: a câmera passeia pelas constelações (tecla C; liga sozinho depois de 2 min parado)", false));
    }
    // Link só faz sentido na web (é um endereço do site); no app do Windows não aparece.
    if cfg!(target_arch = "wasm32") {
        items.push(("\u{e107}  Copiar link", "Copia o endereço deste céu: arranjo, estrela em foco e camadas", false));
    }
    // --- Trilho de instrumentos: coluna de ícones na borda direita do céu (à esquerda do painel
    // da estrela). Fora do rodapé, que é das dicas e da Legenda. Passar o mouse abre uma
    // etiqueta que desliza para a esquerda com o nome e o que o instrumento faz.
    let reduced = theme::reduced(ui.ctx());
    let (bw, gap, pad) = (38.0, 4.0, 5.0);
    // Grupos (separados por um fio): convocações · lugar · leitura · passeio.
    let group_of = |l: &str| match () {
        _ if l.contains("Reviver") || l.contains("Big Bang") => 0,
        _ if l.contains("Poço") || l.contains("Cartão") => 1,
        _ if l.contains("Astrolábio") || l.contains("dividido") || l.contains("tempo") => 2,
        _ => 3,
    };
    let seps = items.windows(2).filter(|w| group_of(w[0].0) != group_of(w[1].0)).count() as f32;
    let h = items.len() as f32 * bw + (items.len() as f32 - 1.0) * gap + seps * 9.0 + 2.0 * pad;
    let rail = Rect::from_min_size(pos2(area.right() - 16.0 - right_pad - bw - 2.0 * pad, area.center().y - h / 2.0 + 10.0), vec2(bw + 2.0 * pad, h));
    // Entrada: o trilho desliza da borda (e acompanha o painel quando ele abre ou fecha).
    let enter = if reduced { 1.0 } else { ui.ctx().animate_bool_with_time(egui::Id::unique("sky_rail_in"), true, crate::motion::SETTLE) };
    let rail = rail.translate(vec2(24.0 * (1.0 - ease_out(enter)), 0.0));
    blocked.push(rail);
    let night = theme::hex_color("#0B0D14").unwrap_or(BASE);
    {
        let p = ui.painter();
        p.rect_filled(rail.translate(vec2(0.0, 6.0)).expand(2.0), 21.0, with_alpha(Color32::BLACK, 0.25 * enter));
        p.rect(rail, 21.0, with_alpha(night, 0.9 * enter), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7 * enter)), egui::StrokeKind::Inside);
    }
    let mut y = rail.top() + pad;
    let mut flyout: Option<(Rect, f32, String, String)> = None;
    for (k, (label, tip, on)) in items.iter().enumerate() {
        if k > 0 && group_of(items[k - 1].0) != group_of(label) {
            ui.painter().line_segment([pos2(rail.left() + 12.0, y + 2.0), pos2(rail.right() - 12.0, y + 2.0)], Stroke::new(1.0, with_alpha(LINE_STRONG, 0.7 * enter)));
            y += 9.0;
        }
        let r = Rect::from_min_size(pos2(rail.left() + pad, y), Vec2::splat(bw));
        y += bw + gap;
        let resp = ui.interact(r, egui::Id::unique(("sky_feat_btn", *label)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let onk = ui.ctx().animate_bool_with_time(resp.id.with("on"), *on, crate::motion::SETTLE);
        let press = if resp.is_pointer_button_down_on() { 0.94 } else { 1.0 };
        let p = ui.painter();
        let rr = Rect::from_center_size(r.center(), r.size() * press);
        p.rect_filled(rr, 12.0, mix(with_alpha(STAR, 0.07 * hov), with_alpha(SYN, 0.24), onk));
        if onk > 0.01 {
            // Ligado: um ponto aceso na borda de fora do trilho (não é filete no topo).
            p.circle_filled(pos2(rail.left() + 1.5, r.center().y), 2.5 * onk, with_alpha(SYN, onk));
            radial(p, pos2(rail.left() + 1.5, r.center().y), Vec2::splat(9.0), with_alpha(SYN, 0.35 * onk));
        }
        let glyph = label.split("  ").next().unwrap_or(label);
        p.text(r.center(), Align2::CENTER_CENTER, glyph, FontId::new(FS_CONTROL + 3.0, theme::icons()), with_alpha(mix(mix(MUTED, STAR, hov), STAR, onk), enter));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let name = label.split("  ").nth(1).unwrap_or(label);
        if hov > 0.01 {
            flyout = Some((r, hov, name.to_owned(), (*tip).to_owned()));
        }
        if resp.clicked() {
            match k {
                _ if label.contains("Reviver") => st.feats.replay = if st.feats.replay.is_some() { None } else { Some(t) },
                _ if label.contains("Big Bang") => st.feats.bang = if st.feats.bang.is_some() { None } else { Some(t) },
                _ if label.contains("Poço") => st.feats.well_open = !st.feats.well_open,
                _ if label.contains("Astrolábio") => {
                    if st.astro.as_ref().is_some_and(super::astrolabe::active) {
                        super::astrolabe::close(st, t);
                    } else if let Some(id) = st.sel {
                        if !super::astrolabe::open(st, id, t) {
                            st.feats.toast = Some(("Sem parceiros nos guias para montar o astrolábio".into(), t));
                        }
                    }
                }
                _ if label.contains("dividido") => match st.split.as_mut() {
                    Some(s) if s.closing.is_none() => super::split::close(s, t),
                    _ => st.split = Some(super::split::open(t)),
                },
                _ if label.contains("tempo") => st.toggle_chrono(),
                _ if label.contains("Cinema") => super::cinema::start(st, t, false),
                _ if label.contains("link") => {
                    ui.ctx().copy_text(super::link::url(st));
                    st.feats.toast = Some(("Link do céu copiado".into(), t));
                }
                _ => {
                    st.feats.poster = Some((t, false));
                    st.select(None, t);
                }
            }
        }
    }
    // Etiqueta do instrumento sob o mouse: sai de trás do trilho e desliza para a esquerda.
    if let Some((r, k, name, tip)) = flyout {
        let e = ease_out(k);
        let p = ui.painter();
        let w = 250.0;
        let tg = p.layout(tip, FontId::proportional(FS_LABEL - 1.0), MUTED, w - 24.0);
        let ng = p.layout_no_wrap(name, FontId::new(FS_CONTROL, theme::strong()), STAR);
        let hh = ng.size().y + tg.size().y + 22.0;
        let right = rail.left() - 10.0 + 14.0 * (1.0 - e);
        let card = Rect::from_min_size(pos2(right - w, (r.center().y - hh / 2.0).clamp(area.top() + 8.0, area.bottom() - hh - 8.0)), vec2(w, hh));
        p.rect(card, 12.0, with_alpha(night, 0.96 * e), Stroke::new(1.0, with_alpha(LINE_STRONG, e)), egui::StrokeKind::Inside);
        // Seta para o botão.
        let tip_pt = pos2(card.right() + 5.0, r.center().y);
        p.add(egui::Shape::convex_polygon(vec![tip_pt, pos2(card.right(), r.center().y - 5.0), pos2(card.right(), r.center().y + 5.0)], with_alpha(night, 0.96 * e), Stroke::NONE));
        p.galley(card.min + vec2(12.0, 10.0), ng.clone(), with_alpha(STAR, e));
        p.galley(card.min + vec2(12.0, 14.0 + ng.size().y), tg, with_alpha(MUTED, e));
        if k < 1.0 {
            ui.ctx().request_repaint();
        }
    }
    // --- Aviso (laço) ---
    if let Some((msg, t0)) = &st.feats.toast {
        let a = (1.0 - ((t - t0) as f32 - 2.2) / 0.5).clamp(0.0, 1.0);
        if a <= 0.0 {
            st.feats.toast = None;
        } else {
            let g = ui.painter().layout_no_wrap(msg.clone(), FontId::proportional(FS_CONTROL), STAR);
            let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - 70.0), g.size() + vec2(24.0, 12.0));
            ui.painter().rect(r, 12.0, with_alpha(BASE, 0.92 * a), Stroke::new(1.0, with_alpha(LINE_STRONG, a)), egui::StrokeKind::Inside);
            ui.painter().galley(r.min + vec2(12.0, 6.0), g, with_alpha(STAR, a));
            ui.ctx().request_repaint();
        }
    }
    // --- Poço dos desejos ---
    let wk = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_well_k"), st.feats.well_open, crate::motion::SETTLE);
    if wk > 0.0 {
        let w = 360.0;
        let rows = d.wishes.len().max(1) as f32;
        let h = (86.0 + rows * 58.0).min(area.height() - 220.0);
        let r = Rect::from_min_size(pos2(area.left() + 16.0 + 300.0, area.bottom() - 80.0 - h + 12.0 * (1.0 - wk)), vec2(w, h));
        blocked.push(r);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        child.multiply_opacity(ease_out(wk));
        glass().inner_margin(S3 as i8).show(&mut child, |ui| {
            ui.set_width(w - 2.0 * S3);
            ui.set_min_height(h - 2.0 * S3);
            ui.horizontal(|ui| {
                ui.label(theme::title("Poço dos desejos", FS_PANEL_TITLE));
                ui.label(RichText::new(d.wishes.len().to_string()).monospace().color(FAINT));
            });
            let sub = match (&d.pity, d.budget) {
                (Some(p), Some(b)) => format!("Pity do banner de personagem: {} de {} · você tem {} (planejador do Convene)", p.pity5, p.hard, super::plural(b, "tiro", "tiros")),
                (Some(p), None) => format!("Pity do banner de personagem: {} de {} · digite Astrite e bilhetes no planejador do Convene", p.pity5, p.hard),
                _ => "Importe o histórico no Convene para o Poço saber o seu pity.".into(),
            };
            ui.label(RichText::new(sub).size(FS_LABEL - 1.0).color(FAINT));
            ui.add_space(S2);
            if d.wishes.is_empty() {
                ui.label(RichText::new("Vazio. Selecione uma estrela e use \"Pôr no poço\" no painel dela.").color(MUTED).size(FS_LABEL));
            }
            let mut remove = None;
            egui::ScrollArea::vertical().id_salt("sky_well").show(ui, |ui| {
                for id in &d.wishes {
                    let Some(r) = lib.resonator(*id) else { continue };
                    let (text, col) = verdict(d, r);
                    ui.horizontal(|ui| {
                        let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                        avatar(ui, cx.store, ar, r.icon.as_deref(), col);
                        if aresp.clicked() {
                            st.fly = Some(*id);
                            st.select(Some(*id), t);
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(loc(&r.name)).color(STAR).family(theme::strong()));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if icon_btn(ui, theme::icon::X, "Tirar do poço", None, true).clicked() {
                                        remove = Some(*id);
                                    }
                                });
                            });
                            ui.add(egui::Label::new(RichText::new(text).size(FS_LABEL - 1.0).color(col)).wrap());
                        });
                    });
                    ui.add_space(S1);
                }
            });
            if let Some(id) = remove {
                let w: Vec<u32> = d.wishes.iter().copied().filter(|x| *x != id).collect();
                set_wishes(ui.ctx(), &w);
            }
            ui.add_space(S1);
            ui.label(RichText::new("Pior caso: até o pity máximo e, se a próxima for 50/50, mais um ciclo. Não conta Astrite que ainda vai entrar.").size(FS_LABEL - 1.0).color(FAINT));
        });
    }
    // --- Estrela binária ---
    if let Some((a, b)) = st.feats.compare {
        if let (Some(ra), Some(rb)) = (lib.resonator(a), lib.resonator(b)) {
            let w = (area.width() * 0.5).clamp(520.0, 760.0);
            let r = Rect::from_min_size(pos2(area.center().x - w / 2.0, area.bottom() - 90.0 - 300.0), vec2(w, 300.0));
            blocked.push(r);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            let mut close = false;
            glass().inner_margin(S3 as i8).show(&mut child, |ui| {
                ui.set_width(w - 2.0 * S3);
                ui.horizontal(|ui| {
                    ui.label(theme::title("Estrela binária", FS_PANEL_TITLE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_btn(ui, theme::icon::X, "Fechar", Some("Esc"), true).clicked() {
                            close = true;
                        }
                    });
                });
                compare_rows(ui, cx, lib, d, ra, rb);
            });
            if close {
                st.feats.compare = None;
            }
        }
    }
    if let Some(from) = st.feats.picking.and_then(|id| lib.resonator(id)) {
        let g = ui.painter().layout_no_wrap(format!("Clique na estrela para comparar com {} · Esc cancela", loc(&from.name)), FontId::proportional(FS_CONTROL), STAR);
        let r = Rect::from_center_size(pos2(area.center().x, area.top() + 96.0), g.size() + vec2(24.0, 12.0));
        ui.painter().rect(r, 12.0, with_alpha(BASE, 0.92), Stroke::new(1.0, with_alpha(SYN, 0.6)), egui::StrokeKind::Inside);
        ui.painter().galley(r.min + vec2(12.0, 6.0), g, STAR);
    }
    blocked
}

fn compare_rows(ui: &mut egui::Ui, cx: &Ctx, lib: &Library, d: &Data, a: &Resonator, b: &Resonator) {
    let da = cx.store.detail(a.id);
    let db = cx.store.detail(b.id);
    let ga = da.as_ref().and_then(|x| x.team.as_ref()).map_or(0, |t| t.guides);
    let gb = db.as_ref().and_then(|x| x.team.as_ref()).map_or(0, |t| t.guides);
    let pres = |d: &Option<Arc<tethys_sync::model::ResonatorDetail>>, other: u32| d.as_ref().and_then(|x| x.team.as_ref()).and_then(|t| t.presence.iter().find(|p| p.0 == other).map(|p| (p.1, t.guides)));
    let mats = |d: &Option<Arc<tethys_sync::model::ResonatorDetail>>| -> BTreeSet<u32> {
        d.as_ref().map(|x| x.ascension.iter().flat_map(|a| &a.items).chain(x.skill_costs.iter().flat_map(|c| &c.items)).map(|i| i.id).collect()).unwrap_or_default()
    };
    let usage = cx.store.usage();
    let total = lib.resonators.len().max(1);
    let common: Vec<u32> = mats(&da).intersection(&mats(&db)).copied().filter(|m| usage.get(m).is_some_and(|u| u.resonators.len() * 3 <= total)).collect();
    let wa: BTreeSet<u32> = da.as_ref().map(|x| x.recommended_weapons.iter().copied().collect()).unwrap_or_default();
    let wb: BTreeSet<u32> = db.as_ref().map(|x| x.recommended_weapons.iter().copied().collect()).unwrap_or_default();
    let wcommon: Vec<u32> = wa.intersection(&wb).copied().collect();
    let el = |r: &Resonator| element(lib, r.element_id).map(|e| loc(&e.name).to_string()).unwrap_or_default();
    let wt = |r: &Resonator| weapon(lib, r.weapon_type_id).map(|w| loc(&w.name).to_string()).unwrap_or_default();
    let have = |r: &Resonator| if d.roster.has(r.id) { "você tem".to_string() } else { "não tem".to_string() };
    let rows: Vec<(&str, String, String)> = vec![
        ("", loc(&a.name).to_string(), loc(&b.name).to_string()),
        ("Elemento · arma", format!("{} · {}", el(a), wt(a)), format!("{} · {}", el(b), wt(b))),
        ("Raridade", "★".repeat(a.rarity as usize), "★".repeat(b.rarity as usize)),
        ("Guias com time", ga.to_string(), gb.to_string()),
        ("Leva o outro", pres(&da, b.id).map_or("em nenhum guia".into(), |(s, g)| format!("em {s} de {g} guias")), pres(&db, a.id).map_or("em nenhum guia".into(), |(s, g)| format!("em {s} de {g} guias"))),
        ("Você", have(a), have(b)),
    ];
    egui::Grid::new("sky_binary").num_columns(3).spacing(vec2(S4, S1)).show(ui, |ui| {
        for (k, (label, va, vb)) in rows.iter().enumerate() {
            ui.label(RichText::new(*label).color(FAINT).size(FS_LABEL));
            let (ca, cb) = if k == 0 { (STAR, STAR) } else { (TEXT, TEXT) };
            let fam = if k == 0 { theme::strong() } else { egui::FontFamily::Proportional };
            ui.label(RichText::new(va).color(ca).family(fam.clone()));
            ui.label(RichText::new(vb).color(cb).family(fam));
            ui.end_row();
        }
    });
    ui.add_space(S2);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("Materiais específicos em comum: {}", common.len())).color(MUTED).size(FS_LABEL));
        for m in common.iter().take(8) {
            if let Some(it) = lib.item(*m) {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                if let Some(ic) = &it.icon {
                    paint_icon(ui, &cx.store.asset_uri(ic), r, Color32::WHITE);
                }
                action_tip(resp, loc(&it.name), None);
            }
        }
    });
    let names: Vec<String> = wcommon.iter().filter_map(|w| lib.weapon(*w)).map(|w| loc(&w.name).to_string()).collect();
    ui.label(RichText::new(if names.is_empty() { "Nenhuma arma recomendada em comum".to_string() } else { format!("Armas recomendadas em comum: {}", names.join(", ")) }).color(MUTED).size(FS_LABEL));
}

// ---------------------------------------------------------------------------
// Cartão do céu
// ---------------------------------------------------------------------------

/// Modo pôster: título por cima, controles escondidos e a captura no quadro seguinte. Devolve
/// `true` enquanto o modo está ativo (o céu esconde o resto).
pub(super) fn poster(ui: &mut egui::Ui, st: &mut SkyState, d: &Data, area: Rect, teams: usize) -> bool {
    let Some((t0, asked)) = st.feats.poster else { return false };
    let t = ui.input(|i| i.time);
    let p = ui.painter();
    let total = d.roster.owned.len();
    p.text(pos2(area.left() + 40.0, area.top() + 36.0), Align2::LEFT_TOP, "Meu Céu do Tethys", FontId::new(40.0, theme::display()), STAR);
    p.text(pos2(area.left() + 42.0, area.top() + 86.0), Align2::LEFT_TOP, format!("{} · {} · {}", super::plural(total, "Resonator", "Resonators"), super::plural(teams, "time", "times"), super::plural(d.meteors.len(), "5★ convocada", "5★ convocadas")), FontId::proportional(FS_BODY), MUTED);
    p.text(pos2(area.right() - 40.0, area.bottom() - 30.0), Align2::RIGHT_BOTTOM, "TETHYS", FontId::new(FS_LABEL, theme::strong()), FAINT);
    // Espera o céu assentar (sem o painel) e pede a captura.
    if !asked && t - t0 > 0.6 {
        st.feats.poster = Some((t0, true));
        let slot = st.feats.shot.clone();
        let ctx = ui.ctx().clone();
        ui.ctx().request_screenshot(move |img| {
            if let Ok(mut s) = slot.lock() {
                *s = Some(img);
            }
            ctx.request_repaint();
        });
    }
    ui.ctx().request_repaint();
    let shot = st.feats.shot.lock().ok().and_then(|mut s| s.take());
    if let Some(img) = shot {
        st.feats.poster = None;
        // Só o quadro do céu (a barra lateral fica de fora).
        let img = img.region(&area, Some(ui.ctx().pixels_per_point()));
        let msg = match save_png(&img) {
            Ok(where_) => format!("Cartão salvo{where_}"),
            Err(e) => format!("Não deu para salvar o cartão: {e}"),
        };
        st.feats.toast = Some((msg, t));
    } else if t - t0 > 6.0 {
        st.feats.poster = None;
        st.feats.toast = Some(("A captura não veio; tente de novo.".into(), t));
    }
    true
}

fn save_png(img: &egui::ColorImage) -> anyhow::Result<String> {
    let [w, h] = img.resolution();
    let mut buf = Vec::with_capacity(w * h * 4);
    for c in img.pixels() {
        buf.extend_from_slice(&c.to_srgba_unmultiplied());
    }
    let rgba = image::RgbaImage::from_raw(w as u32, h as u32, buf).ok_or_else(|| anyhow::anyhow!("imagem vazia"))?;
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba).write_to(&mut png, image::ImageFormat::Png)?;
    let name = "ceu-do-tethys.png";
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::download(name, png.get_ref());
        Ok(" nos downloads".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(dest) = rfd::FileDialog::new().set_title("Salvar o cartão do céu").set_file_name(name).add_filter("Imagem PNG", &["png"]).save_file() else {
            return Ok(": cancelado".into());
        };
        std::fs::write(&dest, png.get_ref())?;
        Ok(format!(" em {}", dest.display()))
    }
}
