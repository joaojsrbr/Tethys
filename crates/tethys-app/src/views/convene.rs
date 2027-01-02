//! Convene e pity (docs/CONVENE.md §4): o pity agora em cada banner e o histórico guardado da
//! conta. Os tiros vêm das tabelas `convene_*` do `tethys.db` (`tethys_sync::convene`); nomes e
//! artes vêm da biblioteca, pelo id do item (a API escreve alguns nomes de outro jeito).
//!
//! No molde da ficha do Resonator: o topo com o banner vivo e o resumo da aba ([`hero`]), que recolhe
//! com a rolagem, as abas presas embaixo dele e o conteúdo. A importação roda numa thread
//! ([`Controller`]) e soma ao que já está guardado.

mod hero;

use super::*;
use crate::app::Ctx;
use egui::{pos2, vec2, Align, Align2, Layout, FontFamily, FontId, Painter, Pos2};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use crate::app::{Action, View};
use tethys_sync::convene::{self, BannerKind, ConveneEvent, FiftyFifty, FiveStar, ImportRecord, ImportSummary, NextFive, Pool, PoolStats, Profile, Pull, Schedule};

/// Altura do topo recolhido (aberto: [`hero::height`]).
const HERO_MIN: f32 = 64.0;
const NAV_H: f32 = 44.0;
/// Largura de conteúdo a partir da qual a importação vira coluna fixa à direita (como a ficha).
const RAIL_FROM: f32 = 1400.0;
/// Barra de filtros presa no topo do histórico.
const TOOL_H: f32 = 104.0;
/// Régua de meses à direita do histórico.
const MINI_W: f32 = 104.0;
/// Astrite por tiro (Lustrous/Radiant Tide).
const ASTRITE: u32 = 160;
const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Cinza dos tiros 3★ na trilha.
const CELL3: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);

/// Versão web: o log é escolhido no seletor do navegador e os dados ficam no navegador.
const WEB: bool = cfg!(target_arch = "wasm32");
/// Onde o histórico fica guardado, para os textos da tela.
const WHERE: &str = if WEB { "neste navegador" } else { "neste computador" };

// ---------------------------------------------------------------------------
// Importação em segundo plano
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct ImportStatus {
    running: bool,
    step: String,
    done: usize,
    total: usize,
    error: Option<String>,
    finished: Option<ImportSummary>,
}

enum ImportFrom {
    Game,
    Url(String),
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Log(PathBuf),
}

/// Roda a importação numa thread e expõe o progresso (como o `sync_ctl`).
#[derive(Clone, Default)]
struct Controller(Arc<Mutex<ImportStatus>>);

impl Controller {
    fn status(&self) -> ImportStatus {
        self.0.lock().unwrap().clone()
    }

    fn take_finished(&self) -> Option<ImportSummary> {
        self.0.lock().unwrap().finished.take()
    }

    fn start(&self, data_dir: PathBuf, from: ImportFrom, ctx: egui::Context) {
        {
            let mut s = self.0.lock().unwrap();
            if s.running {
                return;
            }
            *s = ImportStatus { running: true, step: "Começando…".into(), ..Default::default() };
        }
        let st = self.0.clone();
        let on_event = {
            let (st, ctx) = (st.clone(), ctx.clone());
            move |e: ConveneEvent| {
                let mut s = st.lock().unwrap();
                s.step = match e {
                    ConveneEvent::SearchingLogs => "Procurando o log do jogo…".into(),
                    ConveneEvent::FoundLog(p) => format!("Lendo {}…", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                    ConveneEvent::Catalog => "Lista oficial de banners…".into(),
                    ConveneEvent::Pool { done, total, name, .. } => {
                        (s.done, s.total) = (done, total);
                        format!("Banner {done} de {total} · {name}")
                    }
                    ConveneEvent::Saving => "Gravando no conta.db…".into(),
                };
                drop(s);
                ctx.request_repaint();
            }
        };
        let finish = move |r: anyhow::Result<ImportSummary>| {
            let mut s = st.lock().unwrap();
            s.running = false;
            match r {
                Ok(sum) => s.finished = Some(sum),
                Err(e) => s.error = Some(format!("{e:#}")),
            }
            drop(s);
            ctx.request_repaint();
        };
        // Navegador: não procura os logs sozinho; a pessoa escolhe o arquivo ou cola a URL.
        #[cfg(target_arch = "wasm32")]
        match from {
            ImportFrom::Url(u) => crate::web::worker::import_convene(data_dir, u, on_event, finish),
            ImportFrom::Game | ImportFrom::Log(_) => crate::web::worker::import_convene_from_log(data_dir, on_event, finish),
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::Builder::new()
            .name("tethys-convene".into())
            .spawn(move || {
                let r = match from {
                    ImportFrom::Game => convene::import_from_game(&data_dir, &on_event),
                    ImportFrom::Url(u) => convene::import_url(&data_dir, &u, "url", &on_event),
                    ImportFrom::Log(p) => convene::import_log(&data_dir, &p, &on_event),
                };
                finish(r);
            })
            .expect("thread de importação do Convene");
    }
}

/// Agenda de banners (`convene::refresh_schedule`): abre com a cópia local e atualiza numa
/// thread, no máximo a cada 6 h (a função decide).
#[derive(Clone, Default)]
struct Banners(Arc<Mutex<BannersState>>);

#[derive(Default)]
struct BannersState {
    started: bool,
    running: bool,
    schedule: Option<Arc<Schedule>>,
    error: Option<String>,
}

impl Banners {
    fn get(&self) -> (Option<Arc<Schedule>>, bool, Option<String>) {
        let s = self.0.lock().unwrap();
        (s.schedule.clone(), s.running, s.error.clone())
    }

    /// Na primeira chamada lê a cópia local e dispara a atualização; `force` baixa de novo.
    fn ensure(&self, dir: &Path, force: bool, ctx: &egui::Context) {
        {
            let mut s = self.0.lock().unwrap();
            if s.running || (s.started && !force) {
                return;
            }
            if !s.started {
                s.schedule = convene::cached_schedule(dir).map(Arc::new);
            }
            s.started = true;
            s.running = true;
            s.error = None;
        }
        let (st, dir, ctx) = (self.0.clone(), dir.to_path_buf(), ctx.clone());
        let done = move |r: anyhow::Result<Schedule>| {
            let mut s = st.lock().unwrap();
            s.running = false;
            match r {
                Ok(sch) => s.schedule = Some(Arc::new(sch)),
                Err(e) => s.error = Some(format!("{e:#}")),
            }
            drop(s);
            ctx.request_repaint();
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = dir;
            crate::web::worker::refresh_banners(done);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = std::thread::Builder::new().name("tethys-banners".into()).spawn(move || done(convene::refresh_schedule(&dir, force)));
    }
}

/// A agenda é uma só no app (Convene e Equipes leem a mesma, baixada uma vez).
fn banners(ctx: &egui::Context) -> Banners {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Banners>(egui::Id::unique("tethys_banners")).clone())
}

/// Agenda de banners para outras telas: a cópia local na hora e a atualização em segundo plano.
pub(crate) fn schedule(ctx: &egui::Context, dir: &Path) -> (Option<Arc<Schedule>>, bool) {
    let b = banners(ctx);
    b.ensure(dir, false, ctx);
    let (s, running, _) = b.get();
    (s, running)
}

pub(crate) fn now_unix() -> i64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

// ---------------------------------------------------------------------------
// Dados da conta
// ---------------------------------------------------------------------------

/// Um tiro como aparece no histórico.
#[derive(Clone)]
struct Slot {
    rarity: u8,
    kind: String,
    resource_id: String,
    name: String,
    /// Pity naquele tiro (tiros desde a 5★ anterior, contando este).
    pity: u32,
    time: String,
}

/// Uma linha do histórico: um multi (os tiros do mesmo banner no mesmo segundo, na ordem do
/// jogo) ou, com `single`, até 10 tiros avulsos seguidos do mesmo banner no mesmo dia.
struct Multi {
    pool_type: u32,
    /// Do tiro mais novo da linha.
    time: String,
    single: bool,
    slots: Vec<Slot>,
}

/// Junta tiros avulsos seguidos (mesmo banner, mesmo dia) numa linha só, sem passar de 10.
/// `multis` vem do mais novo para o mais antigo; dentro da linha os tiros ficam em ordem.
fn pack_singles(multis: Vec<Multi>) -> Vec<Multi> {
    let mut out: Vec<Multi> = Vec::with_capacity(multis.len());
    for mut m in multis {
        m.single = m.slots.len() == 1;
        if m.single {
            if let Some(last) = out.last_mut() {
                if last.single && last.pool_type == m.pool_type && last.time.get(..10) == m.time.get(..10) && last.slots.len() < 10 {
                    last.slots.insert(0, m.slots.remove(0));
                    continue;
                }
            }
        }
        out.push(m);
    }
    out
}

/// Um trecho de pity: os tiros de um banner desde a 5★ anterior até a próxima (ou até agora).
struct Seg {
    pool_type: u32,
    /// Em ordem (o primeiro é o mais antigo).
    slots: Vec<Slot>,
    /// A 5★ que fechou o trecho; `None` = trecho em andamento (o pity de agora).
    five: Option<FiveStar>,
    /// (banner, posição do trecho no banner): chave para abrir e fechar.
    key: (u32, usize),
}

impl Seg {
    fn first_time(&self) -> &str {
        self.slots.first().map_or("", |s| s.time.as_str())
    }
    fn last_time(&self) -> &str {
        self.slots.last().map_or("", |s| s.time.as_str())
    }
}

struct Account {
    profile: Profile,
    /// Trechos de pity de todos os banners, do mais recente para o mais antigo.
    segs: Vec<Seg>,
    pools: Vec<Pool>,
    /// Só banners com registros, na ordem oficial.
    stats: Vec<PoolStats>,
    /// Raridades dos tiros desde a última 5★ de cada banner (a trilha), em ordem.
    tails: HashMap<u32, Vec<(u8, String, String)>>,
    /// Do mais novo para o mais antigo.
    multis: Vec<Multi>,
    /// Todas as 5★ da conta, da mais nova para a mais antiga.
    fives: Vec<Five>,
    /// Tiros por (banner, dia), para a linha do tempo. Dia = dias desde 1970-01-01.
    days: HashMap<(u32, i32), u32>,
    last_import: Option<ImportRecord>,
    /// Tiros novos de cada banner na última importação ("+N" no card).
    fresh: BTreeMap<u32, u32>,
}

/// Uma 5★ com o banner de onde veio.
struct Five {
    star: FiveStar,
    pool_type: u32,
    pool_short: String,
    hard_pity: u32,
    /// Qual cópia do item ela é (1 = a primeira).
    copy: u32,
}

impl Five {
    /// Novato e Seleção de Novato têm regras próprias: ficam fora de "mais rápida/cara".
    fn beginner(&self) -> bool {
        matches!(self.pool_type, 5 | 6)
    }
}

/// Banners que entram no gráfico "Tiros por 5★": destaque e colaboração, Ressonante e arma.
const CHART_POOLS: [u32; 4] = [1, 2, 10, 11];

impl Account {
    fn build(profile: Profile, pools: Vec<Pool>, pulls: Vec<Pull>, last_import: Option<ImportRecord>) -> Self {
        let stats: Vec<PoolStats> = pools.iter().map(|p| convene::pool_stats(p, &pulls)).filter(|s| s.total > 0).collect();
        let mut tails = HashMap::new();
        let mut multis = vec![];
        let mut segs = vec![];
        for pool in &pools {
            let mut chrono: Vec<&Pull> = pulls.iter().filter(|p| p.pool_type == pool.pool_type).collect();
            if chrono.is_empty() {
                continue;
            }
            chrono.sort_by(|a, b| a.obtained_at.cmp(&b.obtained_at).then(b.source_index.cmp(&a.source_index)));
            let pool_fives = stats.iter().find(|s| s.pool.pool_type == pool.pool_type).map(|s| s.fives.as_slice()).unwrap_or(&[]);
            let mut pity = 0;
            let mut tail = vec![];
            let mut cur: Vec<Slot> = vec![];
            for p in chrono {
                pity += 1;
                tail.push((p.rarity, p.resource_type.clone(), p.resource_id.clone()));
                let slot = Slot { rarity: p.rarity, kind: p.resource_type.clone(), resource_id: p.resource_id.clone(), name: p.name.clone(), pity, time: p.obtained_at.clone() };
                cur.push(slot.clone());
                match multis.last_mut() {
                    Some(Multi { pool_type, time, slots, .. }) if *pool_type == pool.pool_type && *time == p.obtained_at => slots.push(slot),
                    _ => multis.push(Multi { pool_type: pool.pool_type, time: p.obtained_at.clone(), single: false, slots: vec![slot] }),
                }
                if p.rarity == 5 {
                    let five = pool_fives.iter().find(|f| f.pull.fingerprint == p.fingerprint).cloned();
                    let key = (pool.pool_type, segs.iter().filter(|s: &&Seg| s.pool_type == pool.pool_type).count());
                    segs.push(Seg { pool_type: pool.pool_type, slots: std::mem::take(&mut cur), five, key });
                    pity = 0;
                    tail.clear();
                }
            }
            if !cur.is_empty() {
                let key = (pool.pool_type, segs.iter().filter(|s: &&Seg| s.pool_type == pool.pool_type).count());
                segs.push(Seg { pool_type: pool.pool_type, slots: cur, five: None, key });
            }
            tails.insert(pool.pool_type, tail);
        }
        // Um multi pode fechar mais de um trecho no mesmo segundo: aí vale a posição no banner,
        // para a 5★ que saiu depois ficar em cima.
        segs.sort_by(|a, b| b.last_time().cmp(a.last_time()).then(a.pool_type.cmp(&b.pool_type)).then(b.key.1.cmp(&a.key.1)));
        multis.sort_by(|a, b| b.time.cmp(&a.time).then(a.pool_type.cmp(&b.pool_type)));
        let multis = pack_singles(multis);
        // 5★ em ordem (para contar as cópias), depois da mais nova para a mais antiga.
        let mut fives: Vec<Five> = stats
            .iter()
            .flat_map(|s| s.fives.iter().map(move |f| Five { star: f.clone(), pool_type: s.pool.pool_type, pool_short: s.pool.short_name.clone(), hard_pity: s.pool.hard_pity, copy: 0 }))
            .collect();
        fives.sort_by(|a, b| a.star.pull.obtained_at.cmp(&b.star.pull.obtained_at).then(b.star.pull.source_index.cmp(&a.star.pull.source_index)));
        let mut copies: HashMap<String, u32> = HashMap::new();
        for f in &mut fives {
            let n = copies.entry(f.star.pull.resource_id.clone()).or_default();
            *n += 1;
            f.copy = *n;
        }
        fives.reverse();
        let mut days = HashMap::new();
        for p in &pulls {
            if let Some(d) = day_of(&p.obtained_at) {
                *days.entry((p.pool_type, d)).or_insert(0) += 1;
            }
        }
        Self { profile, segs, pools, stats, tails, multis, fives, days, last_import, fresh: BTreeMap::new() }
    }

    /// Cópias de um item nas 5★ da conta (pelo id do jogo).
    fn copies(&self, rid: u32) -> u32 {
        let id = rid.to_string();
        self.fives.iter().filter(|f| f.star.pull.resource_id == id).count() as u32
    }

    fn pool(&self, t: u32) -> Option<&Pool> {
        self.pools.iter().find(|p| p.pool_type == t)
    }

    /// O banner do hero: o destaque de Ressonantes, se tem registros; senão o primeiro.
    fn featured(&self) -> Option<&PoolStats> {
        self.stats.iter().find(|s| s.pool.pool_type == 1).or(self.stats.first())
    }
}

fn load(dir: &Path) -> anyhow::Result<Vec<Arc<Account>>> {
    // Sem banco ainda: nada guardado (não cria o arquivo só por abrir a tela).
    if !tethys_sync::http::db_exists(&tethys_sync::db::db_path(dir)) {
        return Ok(vec![]);
    }
    let conn = convene::open(dir)?;
    let mut out = vec![];
    for p in convene::profiles(&conn)? {
        let pools = convene::load_pools(&conn, p.id)?;
        let pulls = convene::load_pulls(&conn, p.id)?;
        let last = convene::last_import(&conn, p.id)?;
        let fresh = convene::new_in_last_import(&conn, p.id).unwrap_or_default();
        let mut acc = Account::build(p, pools, pulls, last);
        acc.fresh = fresh;
        out.push(Arc::new(acc));
    }
    Ok(out)
}

/// O banner de destaque de Ressonantes no histórico da conta importada por último. `None` sem tiros nele.
pub(super) fn featured(dir: &Path) -> Option<PoolStats> {
    if !tethys_sync::http::db_exists(&tethys_sync::db::db_path(dir)) {
        return None;
    }
    let conn = convene::open(dir).ok()?;
    let who = convene::profiles(&conn).ok()?.into_iter().next()?;
    let pool = convene::load_pools(&conn, who.id).ok()?.into_iter().find(|p| p.pool_type == 1)?;
    Some(convene::pool_stats(&pool, &convene::load_pulls(&conn, who.id).ok()?)).filter(|s| s.total > 0)
}

// ---------------------------------------------------------------------------
// Estado da tela
// ---------------------------------------------------------------------------

/// As abas da tela (antes eram seções de uma página só; o histórico ficava no fim de tudo).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
enum Sec {
    #[default]
    Pity,
    Fives,
    Luck,
    Timeline,
    History,
    Collection,
}

impl Sec {
    const ALL: [Sec; 6] = [Sec::Pity, Sec::Fives, Sec::Luck, Sec::Collection, Sec::Timeline, Sec::History];
    fn title(self) -> &'static str {
        match self {
            Sec::Pity => "Pity agora",
            Sec::Fives => "5★ obtidas",
            Sec::Luck => "Sorte",
            Sec::Timeline => "Linha do tempo",
            Sec::History => "Histórico",
            Sec::Collection => "Coleção",
        }
    }
}

/// Como o histórico aparece.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum HView {
    /// Um bloco por trecho de pity (de uma 5★ até a próxima), fechado até um clique.
    #[default]
    Segs,
    /// Os multis de cada dia, lado a lado.
    Multis,
    /// Uma linha por tiro.
    Table,
}

/// Filtro de raridade do histórico (multis e tabela). Começa em "Com 4★".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Rar {
    #[default]
    Four,
    Five,
    All,
}

impl Rar {
    fn min(self) -> u8 {
        match self {
            Rar::Four => 4,
            Rar::Five => 5,
            Rar::All => 0,
        }
    }
}

/// Marca na régua de meses do histórico: posição no conteúdo da rolagem.
struct Mark {
    y: f32,
    /// 0 = janeiro.
    month: usize,
    year: i32,
}

/// 5★ na régua de meses.
struct FiveMark {
    y: f32,
    art: ItemArt,
    lost: bool,
}

#[derive(Default)]
pub struct ConveneState {
    tab: Sec,
    /// Troca de aba: início da entrada do conteúdo novo (`tab_new` marca que o relógio ainda
    /// não foi lido neste quadro).
    tab_t0: f64,
    tab_new: bool,
    /// De que lado a aba nova entra: 1 = veio de uma aba à esquerda, -1 = à direita.
    tab_dir: f32,
    /// Abas com coisa nova da importação desta sessão (pontinho), até serem abertas.
    unseen: Vec<Sec>,
    /// 5★ da conta antes da importação que acabou (para saber se veio 5★ nova).
    fives_before: Option<usize>,
    /// Altura do topo aberto neste quadro.
    hero: f32,
    /// A 5★ escolhida para o banner (posição entre as Ressonantes da conta, da mais nova); sem escolha,
    /// a última do banner à vista.
    star: Option<usize>,
    /// Onda na régua do topo: a partir de qual tiro os traços crescem, e quando começou.
    /// Ao entrar na tela é do zero; depois de importar, só os tiros novos.
    wave: Option<(usize, f64)>,
    /// Último estado visto da trilha (conta, banner, tiros), para saber o que a importação trouxe.
    hero_seen: Option<(String, u32, usize)>,
    hview: HView,
    rar: Rar,
    /// Trechos abertos no histórico.
    open_segs: std::collections::HashSet<(u32, usize)>,
    marks: Vec<Mark>,
    five_marks: Vec<FiveMark>,
    content_h: f32,
    view_h: f32,
    /// "N tiros em M grupos" do último quadro (mostrado na barra presa).
    count_label: String,
    ctl: Controller,
    loaded_dir: Option<PathBuf>,
    accounts: Vec<Arc<Account>>,
    load_error: Option<String>,
    /// Conta escolhida (índice em `accounts`, a importada mais recentemente primeiro).
    sel: usize,
    last_summary: Option<ImportSummary>,
    paste_open: bool,
    paste: String,
    paste_error: Option<String>,
    // Página
    scroll_y: f32,
    max_scroll: f32,
    anim: Option<(f32, f32, f64)>,
    /// Último quadro em que a tela foi desenhada (para saber que se voltou de outra página).
    last_pass: u64,
    /// Voo de volta da ficha para o card: imagem da ficha, card, cantos e início.
    flight_back: Option<(crate::motion::Landed, Rect, f32, f64)>,
    // Histórico
    f_pool: Option<u32>,
    query: String,
    /// Item do conteúdo com o foco do teclado e quando ele chegou lá.
    kb_focus: Option<(egui::Id, f64)>,
    // Planejador (a agenda de banners é do app inteiro: `banners`)
    /// Astrite e Marés (bilhetes) que a pessoa tem, digitados no planejador.
    plan_astrite: u32,
    plan_tide_char: u32,
    plan_tide_weapon: u32,
    /// Altura da coluna do histórico no Pity (do quadro anterior), para reservar o lugar.
    side_h: f32,
    // Coleção
    coll_weapons: bool,
    coll_missing: bool,
}

impl ConveneState {
    fn reload(&mut self, dir: &Path) {
        self.loaded_dir = Some(dir.to_path_buf());
        match load(dir) {
            Ok(a) => {
                self.accounts = a;
                self.load_error = None;
            }
            Err(e) => self.load_error = Some(format!("{e:#}")),
        }
        if self.sel >= self.accounts.len() {
            self.sel = 0;
        }
    }

    fn scroll_to(&mut self, y: f32, now: f64) {
        self.anim = Some((self.scroll_y, y.clamp(0.0, self.max_scroll.max(0.0)), now));
    }

    /// Algum filtro do histórico escondendo tiros que a vista mostraria.
    fn filtered(&self) -> bool {
        self.f_pool.is_some() || !self.query.trim().is_empty() || (self.hview != HView::Segs && self.rar == Rar::Five)
    }

    fn clear_filters(&mut self) {
        self.f_pool = None;
        self.query.clear();
        if self.rar == Rar::Five {
            self.rar = Rar::Four;
        }
    }

    /// Foco de teclado num item do conteúdo escondido sob o hero e as abas: rola até ele aparecer.
    /// `head` é a altura desse topo com o hero recolhido; `edge`, onde ele acaba agora.
    fn reveal_focus(&mut self, ctx: &egui::Context, area: Rect, edge: f32, head: f32, now: f64) {
        let focus = ctx.memory(|m| m.focused()).filter(|_| crate::motion::keyboard_nav(ctx));
        // Só o que a rolagem acabou de desenhar conta: o topo é registrado depois.
        let rect = focus.and_then(|id| ctx.viewport(|v| v.this_pass.widgets.get(id).map(|w| (id, w.rect))));
        let Some((id, r)) = rect.filter(|(_, r)| area.x_range().contains(r.center().x)) else {
            self.kb_focus = None;
            return;
        };
        if self.kb_focus.is_none_or(|(i, _)| i != id) {
            self.kb_focus = Some((id, now));
        }
        let fresh = self.kb_focus.is_some_and(|(_, t)| now - t < 1.0);
        if fresh && self.anim.is_none() && r.top() < edge {
            let y = r.top() - area.top() + self.scroll_y;
            self.scroll_to(y - head - S3, now);
            ctx.request_repaint();
        }
    }

    /// Troca de aba. A rolagem de cada aba é guardada à parte (o id da rolagem leva a aba).
    fn go(&mut self, tab: Sec) {
        if tab != self.tab {
            self.tab_new = true;
            let at = |t: Sec| Sec::ALL.iter().position(|x| *x == t).unwrap_or(0);
            self.tab_dir = if at(tab) > at(self.tab) { 1.0 } else { -1.0 };
        }
        self.unseen.retain(|t| *t != tab);
        self.tab = tab;
        self.anim = None;
    }

    /// Abre o campo de colar e importa o que veio: URL do histórico ou caminho de um log.
    fn import_pasted(&mut self, dir: &Path, ctx: &egui::Context) {
        let text = self.paste.trim().trim_matches('"').to_string();
        let from = if text.to_ascii_lowercase().starts_with("http") {
            ImportFrom::Url(text)
        } else if !text.is_empty() && Path::new(&text).is_file() {
            ImportFrom::Log(PathBuf::from(text))
        } else {
            self.paste_error = Some(if WEB { "Cole a URL do histórico (https://…)." } else { "Cole a URL do histórico (https://…) ou o caminho do Client.log." }.into());
            return;
        };
        // O token não fica na memória da tela depois de usado.
        self.paste.clear();
        self.paste_error = None;
        self.paste_open = false;
        self.ctl.start(dir.to_path_buf(), from, ctx.clone());
    }
}

// ---------------------------------------------------------------------------
// Itens pela biblioteca
// ---------------------------------------------------------------------------

/// Nome e artes de um item do histórico, pela biblioteca (pelo id).
struct ItemArt {
    name: String,
    /// Retrato (Ressonante) ou ícone (arma).
    face: Option<String>,
    /// Arte de corpo (Ressonante).
    card: Option<String>,
    /// Fundo de convocação (Ressonante).
    banner: Option<String>,
    tint: Color32,
    element: Option<String>,
    weapon: bool,
    /// Símbolo do tipo da arma, para as que a fonte ainda não publicou o ícone.
    kind: Option<String>,
}

fn item_art(store: &Store, kind: &str, rid: &str, fallback: &str, with_detail: bool) -> ItemArt {
    let lib = store.library.as_deref();
    let id: Option<u32> = rid.parse().ok();
    let mut out = ItemArt { name: fallback.to_string(), face: None, card: None, banner: None, tint: MUTED, element: None, weapon: kind == "weapon", kind: None };
    let (Some(lib), Some(id)) = (lib, id) else { return out };
    if let Some(r) = lib.resonator(id).filter(|_| kind != "weapon") {
        out.weapon = false;
        out.name = loc(&r.name).to_string();
        out.face = r.icon.as_deref().map(|a| store.asset_uri(a));
        out.tint = element_color(&element_key(lib, r));
        out.element = element(lib, r.element_id).map(|e| loc(&e.name).to_string());
        if with_detail {
            if let Some(d) = store.detail(id) {
                out.card = d.art.card.as_deref().map(|a| store.asset_uri(a));
                out.banner = d.art.banner.as_deref().map(|a| store.asset_uri(a));
            }
        }
    } else if let Some(w) = lib.weapon(id) {
        out.weapon = true;
        out.name = loc(&w.name).to_string();
        out.face = w.icon.as_deref().map(|a| store.asset_uri(a));
        out.kind = weapon(lib, w.weapon_type_id).and_then(|t| t.icon.as_deref()).map(|a| store.asset_uri(a));
        out.tint = rarity_color(w.rarity);
    }
    out
}

/// O ícone de uma arma em `r`. A fonte demora a publicar alguns: aí fica o símbolo do tipo dela, apagado,
/// em vez de um buraco.
fn paint_weapon(p: &Painter, art: &ItemArt, r: Rect, a: f32) {
    if let Some(uri) = &art.face {
        assets::paint(p, uri, r, Fit::Trim, vec2(0.5, 0.5), 0.0, Color32::WHITE.gamma_multiply(a));
    } else if let Some(uri) = &art.kind {
        assets::paint(p, uri, r.scale_from_center(0.72), Fit::Contain, vec2(0.5, 0.5), 0.0, MUTED.gamma_multiply(0.8 * a));
    }
}

/// Um item num círculo: o rosto da Ressonante ou o ícone da arma.
fn paint_face(p: &Painter, art: &ItemArt, r: Rect, ring: Color32, a: f32) {
    let rad = r.width() / 2.0;
    p.circle_filled(r.center(), rad, CONTROL.gamma_multiply(a));
    if art.weapon {
        paint_weapon(p, art, r.scale_from_center(0.72), a);
    } else if let Some(uri) = &art.face {
        assets::paint(p, uri, r.shrink(1.0), Fit::Cover, vec2(0.5, 0.0), rad - 1.0, Color32::WHITE.gamma_multiply(a));
    }
    p.circle_stroke(r.center(), rad, Stroke::new(1.5, ring.gamma_multiply(a)));
}

/// Dias desde 1970-01-01 de uma data civil (algoritmo de Howard Hinnant).
fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i32 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// O dia de `AAAA-MM-DD…`, em dias desde 1970-01-01.
fn day_of(s: &str) -> Option<i32> {
    let y = s.get(0..4)?.parse().ok()?;
    let m = s.get(5..7)?.parse().ok()?;
    let d = s.get(8..10)?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days_from_civil(y, m, d))
}

/// `AAAA-MM-DD hh:mm:ss` → (`DD/MM/AAAA`, `hh:mm`).
pub(super) fn date_br(s: &str) -> (String, String) {
    let (d, t) = s.split_once(' ').unwrap_or((s, ""));
    let parts: Vec<&str> = d.split('-').collect();
    let date = if parts.len() == 3 { format!("{}/{}/{}", parts[2], parts[1], parts[0]) } else { d.to_string() };
    (date, t.get(..5).unwrap_or(t).to_string())
}

// ---------------------------------------------------------------------------
// Pintura
// ---------------------------------------------------------------------------

/// "1 tiro", "80 tiros".
fn tiros(n: u32) -> String {
    plural(n, "tiro", "tiros")
}

fn faltam(n: u32) -> String {
    format!("{} {n}", if n == 1 { "falta" } else { "faltam" })
}

/// Tooltip de uma marca do histórico: a primeira linha é o título, o resto é o corpo.
fn line_tip(resp: Response, tip: &str) -> Response {
    let (title, body) = tip.split_once('\n').unwrap_or((tip, ""));
    rich_tip(resp, None, title, body, None)
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Números grandes, na letra dos títulos.
fn num(size: f32) -> FontId {
    FontId::new(size, theme::display())
}

fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, font: FontId, color: Color32) -> Rect {
    p.text(pos, align, s, font, color)
}

/// Chip pintado (sem interação). `pos` = canto superior esquerdo. Devolve o retângulo.
fn chip_at(p: &Painter, pos: Pos2, label: &str, color: Color32, tinted: bool) -> Rect {
    let g = p.layout_no_wrap(label.to_owned(), FontId::proportional(FS_LABEL), color);
    let r = Rect::from_min_size(pos, g.size() + vec2(16.0, 6.0));
    let fill = if tinted { with_alpha(color, 0.08) } else { with_alpha(BASE, 0.55) };
    let border = if tinted { with_alpha(color, 0.7) } else { LINE_STRONG };
    p.rect(r, CornerRadius::same(R_CONTROL), fill, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    p.galley(pos + vec2(8.0, 3.0), g, color);
    r
}

/// Arte em `Cover` dentro de um retângulo de cantos `radius`, sumindo pela própria opacidade:
/// `fade_left` (fração da largura que entra do transparente à esquerda) e `fade_bottom` (idem,
/// de baixo para cima). Não usa véu por cima, então não cria faixa sobre o brilho do fundo, e
/// os cantos batem com os do card.
#[allow(clippy::too_many_arguments)]
fn art_mesh(p: &Painter, uri: &str, rect: Rect, focus: Vec2, tint: Color32, radius: f32, fade_left: f32, fade_bottom: f32) -> bool {
    let Some(tex) = assets::texture(p.ctx(), uri, rect.size(), Fit::Cover) else { return false };
    let (iw, ih) = (tex.size.x.max(1.0), tex.size.y.max(1.0));
    let scale = (rect.width() / iw).max(rect.height() / ih);
    let (vw, vh) = (rect.width() / (iw * scale), rect.height() / (ih * scale));
    let u0 = ((1.0 - vw) * focus.x).clamp(0.0, (1.0 - vw).max(0.0));
    let v0 = ((1.0 - vh) * focus.y).clamp(0.0, (1.0 - vh).max(0.0));
    let rr = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    // Colunas densas nos cantos (a curva) e espaçadas no meio.
    let mut xs: Vec<f32> = vec![];
    for i in 0..=8 {
        xs.push(rect.left() + rr * i as f32 / 8.0);
    }
    for i in 1..24 {
        xs.push(rect.left() + rr + (rect.width() - 2.0 * rr) * i as f32 / 24.0);
    }
    for i in (0..=8).rev() {
        xs.push(rect.right() - rr * i as f32 / 8.0);
    }
    let inset = |x: f32| {
        let d = if x < rect.left() + rr {
            rect.left() + rr - x
        } else if x > rect.right() - rr {
            x - (rect.right() - rr)
        } else {
            return 0.0;
        };
        rr - (rr * rr - d.min(rr) * d.min(rr)).max(0.0).sqrt()
    };
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    const ROWS: usize = 16;
    let mut mesh = egui::Mesh::with_texture(tex.id);
    for &x in &xs {
        let (top, bot) = (rect.top() + inset(x), rect.bottom() - inset(x));
        for j in 0..=ROWS {
            let y = top + (bot - top) * j as f32 / ROWS as f32;
            // Além dos degradês pedidos, um fio de ~10 px em todas as bordas: artes com fundo
            // próprio (retângulo colorido) não cobrem a borda do card nem parecem cortadas.
            let edge = smooth((y - rect.top()) / 10.0) * smooth((rect.right() - x) / 10.0) * smooth((rect.bottom() - y) / 10.0) * smooth((x - rect.left()) / 10.0);
            let al = edge
                * if fade_left > 0.0 { smooth((x - rect.left()) / (rect.width() * fade_left)) } else { 1.0 }
                * if fade_bottom > 0.0 { smooth((rect.bottom() - y) / (rect.height() * fade_bottom)) } else { 1.0 };
            let uv = pos2(u0 + vw * (x - rect.left()) / rect.width(), v0 + vh * (y - rect.top()) / rect.height());
            mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv, color: tint.gamma_multiply(al) });
        }
    }
    let n = ROWS as u32 + 1;
    for c in 0..(xs.len() as u32 - 1) {
        for j in 0..ROWS as u32 {
            let (a, b) = (c * n + j, (c + 1) * n + j);
            mesh.add_triangle(a, b, a + 1);
            mesh.add_triangle(b, b + 1, a + 1);
        }
    }
    p.add(mesh);
    true
}

/// O que o chip do banner diz.
fn pool_chip(s: &PoolStats) -> Option<(String, Color32, bool)> {
    let done = s.pool.locale_key == "beginner" && s.count5 > 0;
    Some(match s.next {
        _ if done => ("Concluído".into(), MUTED, false),
        NextFive::Guaranteed => ("Garantido".into(), rarity_color(5), true),
        NextFive::FiftyFifty => ("50/50".into(), TEXT, false),
        NextFive::Unknown => ("Sem 5★ no histórico".into(), MUTED, false),
        NextFive::NotApplicable if s.pool.pool_type == 2 => ("Sempre a do destaque".into(), hex(0x8FCBEE), true),
        NextFive::NotApplicable if s.pool.kind.starts_with("standard") => ("Sem 50/50".into(), MUTED, false),
        NextFive::NotApplicable => return None,
    })
}

fn pity_label(s: &PoolStats) -> String {
    if s.pool.locale_key == "beginner" && s.count5 > 0 {
        "—".into()
    } else if s.partial {
        format!("≥{}", s.pity5)
    } else {
        s.pity5.to_string()
    }
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState) {
    let now = ui.input(|i| i.time);
    let reduced = theme::reduced(ui.ctx());
    if let Some(sum) = s.ctl.take_finished() {
        if sum.new_pulls > 0 {
            s.fives_before = Some(s.accounts.get(s.sel).map_or(0, |a| a.fives.len()));
        }
        s.last_summary = Some(sum);
        s.loaded_dir = None;
    }
    if s.loaded_dir.as_deref() != Some(cx.store.data_dir.as_path()) {
        s.reload(&cx.store.data_dir.clone());
        // Tiros novos: pontinho no Histórico (e nas 5★ se veio alguma), até abrir a aba.
        if let Some(before) = s.fives_before.take() {
            let mut new = vec![Sec::History, Sec::Timeline];
            if s.accounts.get(s.sel).is_some_and(|a| a.fives.len() > before) {
                new.extend([Sec::Fives, Sec::Luck, Sec::Collection]);
            }
            new.retain(|t| *t != s.tab);
            s.unseen = new;
        }
    }
    // Atalhos: 1–6 vão direto para a aba; Ctrl+Tab e Ctrl+Shift+Tab andam entre elas.
    if !ui.ctx().egui_wants_keyboard_input() {
        let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6];
        let at = Sec::ALL.iter().position(|x| *x == s.tab).unwrap_or(0);
        let pick = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab) {
                return Some((at + Sec::ALL.len() - 1) % Sec::ALL.len());
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab) {
                return Some((at + 1) % Sec::ALL.len());
            }
            keys.iter().position(|k| i.consume_key(egui::Modifiers::NONE, *k))
        });
        if let Some(n) = pick {
            s.go(Sec::ALL[n]);
        }
    }
    let st = s.ctl.status();
    let area = ui.available_rect_before_wrap();
    s.hero = hero::height(area);
    // Voltou de uma ficha aberta daqui: a imagem dela volta voando para o card.
    let pass = ui.ctx().cumulative_pass_nr();
    if s.last_pass + 1 < pass {
        // Entrou na tela (ou voltou de outra página): a trilha do hero acende do começo.
        s.wave = (!reduced).then_some((0, now));
        let key = egui::Id::unique(BACK);
        let back = ui.ctx().data_mut(|d| {
            let v = d.get_temp::<(Rect, f32)>(key);
            d.remove::<(Rect, f32)>(key);
            v
        });
        if let (Some((to, radius)), Some(l)) = (back, crate::motion::landed(ui.ctx())) {
            s.flight_back = Some((l, to, radius, now));
        }
    }
    s.last_pass = pass;
    if let Some((l, to, radius, t0)) = &s.flight_back {
        if !crate::motion::fly_back(ui.ctx(), l, *to, *radius, *t0) {
            s.flight_back = None;
        }
    }
    if s.accounts.is_empty() {
        empty(ui, cx, s, &st, area);
        return;
    }
    let acc = s.accounts[s.sel.min(s.accounts.len() - 1)].clone();
    banners(ui.ctx()).ensure(&cx.store.data_dir.clone(), false, ui.ctx());

    // --- Rolagem ----------------------------------------------------------
    if ui.input(|i| i.smooth_scroll_delta().y != 0.0) {
        s.anim = None;
    }
    // Cada aba tem a sua rolagem (o id leva a aba): trocar de aba não perde onde se estava.
    let mut scroll = egui::ScrollArea::vertical().id_salt(("convene", acc.profile.id, s.tab)).auto_shrink([false, false]);
    if let Some((from, to, t0)) = s.anim {
        let k = if reduced { 1.0 } else { ((now - t0) / 0.45).clamp(0.0, 1.0) as f32 };
        scroll = scroll.vertical_scroll_offset(from + (to - from) * crate::motion::ease_out(k));
        if k >= 1.0 {
            s.anim = None;
        } else {
            ui.ctx().request_repaint();
        }
    }
    // Entrada da aba nova: o conteúdo aparece subindo um pouco (o sublinhado desliza nas abas).
    if s.tab_new {
        s.tab_new = false;
        s.tab_t0 = now;
    }
    let enter = tab_enter(ui.ctx(), s, now);
    if enter < 1.0 {
        ui.ctx().request_repaint();
    }
    let history = s.tab == Sec::History;
    // Em tela larga, o Pity ganha o histórico ao lado (os cards filtram na hora).
    let side_w = if s.tab == Sec::Pity && area.width() >= RAIL_FROM { (area.width() * 0.26).clamp(340.0, 440.0) } else { 0.0 };
    let tool_h = if history { TOOL_H } else { 0.0 };
    // No celular a régua de meses tomaria o lugar dos nomes: a lista fica sozinha.
    let mini_w = if history && area.width() >= hero::NARROW { MINI_W } else { 0.0 };
    // Lugar da coluna do histórico no Pity (desenhada depois, fora da rolagem, para ficar presa).
    let mut side_slot: Option<Rect> = None;
    // A aba nova entra pelo lado de onde veio (indo para a direita, vem da direita). Só o
    // desenho anda: o layout fica parado, então nada muda de coluna no caminho.
    let slide = egui::emath::TSTransform::from_translation(vec2(s.tab_dir * (1.0 - enter) * 32.0, 0.0));
    let out = scroll.show(ui, |ui| {
        let origin = ui.min_rect().top();
        ui.add_space(s.hero + NAV_H + tool_h);
        let mut content = |ui: &mut egui::Ui| {
            // A régua de meses fica à esquerda da lista, fora da margem. São dois quadros porque
            // a margem do egui é `i8` (até 127): régua (104) + margem da página (24) não cabe num.
            egui::Frame::new().inner_margin(egui::Margin { left: mini_w as i8, ..Default::default() }).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: side(ui), right: side(ui), top: S4 as i8, bottom: 64 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if enter < 1.0 {
                        ui.multiply_opacity(0.15 + 0.85 * enter);
                    }
                    tab_content(ui, cx, s, &acc, side_w, origin, &mut side_slot);
                });
            });
        };
        if enter < 1.0 {
            ui.with_visual_transform(slide, content);
        } else {
            content(ui);
        }
    });
    s.scroll_y = out.state.clamped_offset().y;
    s.max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
    s.content_h = out.content_size.y;
    s.view_h = out.inner_rect.height();

    // --- Hero, abas e barra do histórico (por cima do conteúdo) -------------
    let h = (s.hero - s.scroll_y).clamp(HERO_MIN, s.hero);
    let top = Rect::from_min_size(area.min, vec2(area.width(), h));
    let nav = Rect::from_min_size(pos2(area.left(), top.bottom()), vec2(area.width(), NAV_H));
    let tool = Rect::from_min_size(pos2(area.left(), nav.bottom()), vec2(area.width(), tool_h));
    s.reveal_focus(ui.ctx(), area, tool.bottom(), HERO_MIN + NAV_H + tool_h, now);
    crate::motion::shield(ui, top.union(nav).union(tool), ui.scope_id().with("convene_hero_block"));
    hero::paint(ui, cx, s, &st, &acc, top, side_w > 0.0, now);
    paint_nav(ui, cx.store, s, &acc, nav);
    if history {
        ui.painter().rect_filled(tool, 0.0, BASE);
        ui.painter().line_segment([tool.left_bottom(), tool.right_bottom()], Stroke::new(1.0, LINE));
        ui.scope_builder(egui::UiBuilder::new().max_rect(tool.shrink2(vec2(S5, S3))), |ui| history_toolbar(ui, cx, s, &acc));
        // Sem corte seco: a lista some num degradê sob a barra.
        edge_fade(ui.painter(), Rect::from_min_max(tool.left_bottom(), area.right_bottom()), true, 18.0);
        let rail = Rect::from_min_max(pos2(area.left() + S3, tool.bottom() + S3), pos2(area.left() + S3 + mini_w, area.bottom() - S3));
        if mini_w > 0.0 {
            month_rail(ui, s, rail, now);
        }
    }
    if let Some(slot) = side_slot {
        // Acompanha a página até encostar sob as abas e fica ali. Se for mais alta que a tela,
        // rola até o fim dela aparecer e prende pelo pé.
        let pin = (nav.bottom() + S4).min(area.bottom() - s.side_h - S4);
        let top = slot.top().max(pin);
        let r = Rect::from_min_size(pos2(slot.left(), top), vec2(slot.width(), area.bottom() - top));
        let clip = Rect::from_min_max(pos2(area.left(), nav.bottom()), area.max);
        let h = ui
            .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                ui.set_clip_rect(clip);
                if enter < 1.0 {
                    ui.multiply_opacity(0.15 + 0.85 * enter);
                    ui.with_visual_transform(slide, |ui| side_history(ui, cx, s, &acc));
                } else {
                    side_history(ui, cx, s, &acc);
                }
                ui.min_rect().height()
            })
            .inner;
        if (h - s.side_h).abs() > 0.5 {
            s.side_h = h;
            ui.ctx().request_repaint();
        }
    } else if !history {
        // Sem a barra do histórico: o conteúdo some num degradê sob as abas.
        edge_fade(ui.painter(), Rect::from_min_max(nav.left_bottom(), area.right_bottom()), true, 16.0);
    }
    // E no pé da tela, enquanto houver mais para rolar.
    if s.scroll_y < s.max_scroll - 1.0 {
        edge_fade(ui.painter(), area, false, 32.0);
    }
}

/// O conteúdo da aba ativa, dentro da rolagem.
fn tab_content(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, side_w: f32, origin: f32, side_slot: &mut Option<Rect>) {
    match s.tab {
        // Tela larga: cards e histórico em duas colunas da mesma rolagem.
        Sec::Pity if side_w > 0.0 => {
            // Desconta o espaçamento entre itens do layout: a coluna da direita para na
            // mesma margem (S5) da esquerda.
            let main_w = ui.available_width() - side_w - S5 - 2.0 * ui.spacing().item_spacing.x;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(main_w);
                    pity_tab(ui, cx, s, acc, true);
                });
                ui.add_space(S5);
                // Só reserva o lugar (com a altura do quadro anterior): a coluna é
                // desenhada por cima, presa sob as abas enquanto a página rola.
                let (slot, _) = ui.allocate_exact_size(vec2(side_w, s.side_h.max(1.0)), Sense::hover());
                *side_slot = Some(slot);
            });
        }
        Sec::Pity => pity_tab(ui, cx, s, acc, false),
        Sec::Collection => collection_section(ui, cx, s, acc),
        Sec::Fives => fives_section(ui, cx, acc),
        Sec::Luck => luck_section(ui, cx, acc),
        Sec::Timeline => timeline_section(ui, cx, acc),
        Sec::History => history_list(ui, cx, s, acc, origin),
    }
}

/// Entrada da aba (0 → 1) depois de uma troca; 1 com "reduzir movimento".
fn tab_enter(ctx: &egui::Context, s: &ConveneState, now: f64) -> f32 {
    if theme::reduced(ctx) {
        1.0
    } else {
        crate::motion::ease_out(((now - s.tab_t0) / 0.28).clamp(0.0, 1.0) as f32)
    }
}

fn pct(n: u32, of: u32) -> String {
    format!("{:.1}%", n as f64 * 100.0 / of.max(1) as f64).replace('.', ",")
}

/// `DD/MM/AAAA` de um dia contado desde 1970-01-01.
fn day_br(day: i32) -> String {
    let (y, m) = civil_from_days(day);
    let d = day - days_from_civil(y, m, 1) + 1;
    format!("{d:02}/{m:02}/{y}")
}

/// Contagem discreta ao lado do nome da aba (só onde ela diz algo).
fn tab_count(store: &Store, acc: &Account, sec: Sec) -> Option<String> {
    match sec {
        Sec::Fives => Some(acc.fives.len().to_string()),
        Sec::History => Some(fmt_thousands(acc.stats.iter().map(|s| s.total as u64).sum())),
        Sec::Collection => {
            let lib = store.library.as_deref()?;
            let ids: Vec<u32> = lib.resonators.iter().filter(|r| r.rarity == 5).map(|r| r.id).collect();
            Some(format!("{}/{}", ids.iter().filter(|id| acc.copies(**id) > 0).count(), ids.len()))
        }
        _ => None,
    }
}

fn paint_nav(ui: &mut egui::Ui, store: &Store, s: &mut ConveneState, acc: &Account, nav: Rect) {
    let p = ui.painter_at(nav);
    // Opaco: com o hero recolhido, nada do conteúdo rolado aparece por baixo das abas.
    p.rect_filled(nav, 0.0, BASE);
    p.line_segment([nav.left_bottom(), nav.right_bottom()], Stroke::new(1.0, LINE));
    let active = s.tab;
    let ctx = ui.ctx().clone();
    let dur = if theme::reduced(&ctx) { 0.0 } else { 0.26 };
    let mut x = nav.left() + S5 + 4.0;
    let mut target: Option<Rect> = None;
    let mut go: Option<Sec> = None;
    for (k, sec) in Sec::ALL.into_iter().enumerate() {
        let on = sec == active;
        let g = p.layout_no_wrap(sec.title().into(), FontId::proportional(FS_CONTROL), Color32::WHITE);
        let count = tab_count(store, acc, sec).map(|c| p.layout_no_wrap(c, mono(FS_LABEL - 1.0), Color32::WHITE));
        let cw = count.as_ref().map_or(0.0, |c| c.size().x + 6.0);
        // O sublinhado cobre só o nome; a área de clique pega a contagem junto.
        let r = Rect::from_min_size(pos2(x, nav.top()), vec2(g.size().x, NAV_H));
        let hit = Rect::from_min_size(r.min, vec2(g.size().x + cw, NAV_H));
        let id = ui.scope_id().with(("convene_nav", sec.title()));
        let resp = ui.interact(hit, id, Sense::click());
        // A cor acompanha (ativa/hover entram e saem suaves, não piscam).
        let lit = ctx.animate_value_with_time(id.with("lit"), if on { 1.0 } else if resp.hovered() { 0.7 } else { 0.0 }, dur * 0.6);
        let gy = nav.center().y - g.size().y / 2.0;
        p.galley(pos2(x, gy), g, mix(MUTED, STAR, lit));
        if let Some(c) = count {
            let cy = nav.center().y - c.size().y / 2.0 + 1.0;
            p.galley(pos2(r.right() + 6.0, cy), c, mix(FAINT, MUTED, lit));
        }
        // Pontinho: coisa nova da última importação, até abrir a aba. Pulsa ao chegar e fica aceso.
        if s.unseen.contains(&sec) {
            let lit = 0.5 + 0.5 * crate::motion::beacon(&ctx, id);
            let c = if matches!(sec, Sec::Fives | Sec::Luck | Sec::Collection) { rarity_color(5) } else { STAR };
            p.circle_filled(pos2(r.right() + 3.0, nav.center().y - 8.0), 3.0, with_alpha(c, lit));
        }
        if on {
            target = Some(r);
        }
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let new = if s.unseen.contains(&sec) { "Tem coisa nova da última importação" } else { sec.title() };
        if action_tip(resp, new, Some(&(k + 1).to_string())).clicked() {
            go = Some(sec);
        }
        x = hit.right() + S5;
    }
    // Sublinhado que desliza até a aba ativa. As pontas andam em tempos diferentes (a da frente
    // primeiro), então ele estica no caminho e encolhe ao chegar.
    if let Some(r) = target {
        let base = ui.scope_id().with("convene_nav_ul");
        // Direção guardada só quando a aba muda (senão a duração trocaria no meio do caminho).
        let (prev, mut right_first) = ctx.data(|d| d.get_temp::<(f32, bool)>(base.with("x"))).unwrap_or((r.left(), true));
        if (prev - r.left()).abs() > 0.5 {
            right_first = r.left() > prev;
            ctx.data_mut(|d| d.insert_temp(base.with("x"), (r.left(), right_first)));
        } else if ctx.data(|d| d.get_temp::<(f32, bool)>(base.with("x"))).is_none() {
            ctx.data_mut(|d| d.insert_temp(base.with("x"), (r.left(), true)));
        }
        let (dl, dr) = if right_first { (dur * 1.25, dur) } else { (dur, dur * 1.25) };
        let l = ctx.animate_value_with_time(base.with("l"), r.left(), dl);
        let rr = ctx.animate_value_with_time(base.with("r"), r.right(), dr);
        let y = nav.bottom() - 1.0;
        let ul = Rect::from_min_max(pos2(l.min(rr), y - 1.0), pos2(l.max(rr), y + 1.0));
        // Brilho fraco sob o traço, só enquanto se move.
        let moving = (l - r.left()).abs() + (rr - r.right()).abs();
        if moving > 0.5 {
            p.rect_filled(ul.expand2(vec2(2.0, 2.0)), 3.0, with_alpha(STAR, (moving / 120.0).clamp(0.0, 0.18)));
        }
        p.rect_filled(ul, 1.0, STAR);
    }
    if let Some(sec) = go {
        s.go(sec);
    }
}

// --- Pity por banner ------------------------------------------------------

/// `side`: o histórico está ao lado (tela larga); o clique só filtra, sem trocar de aba.
fn pity_section(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, side: bool) {
    let sub = if side {
        "Cada traço é um tiro desde a última 5★. Clique num card para vê-lo no topo e no histórico ao lado."
    } else {
        "Cada traço é um tiro desde a última 5★. Clique num card para abrir o histórico dele."
    };
    section_title(ui, "Pity por banner", sub);
    let w = ui.available_width();
    let gap = S3;
    let cols = (((w + gap) / (330.0 + gap)).floor() as usize).max(1);
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut keys = ListKeys::begin(ui, "convene_pools");
    for row in acc.stats.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ps in row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, 192.0), Sense::click());
                keys.item(ui, ps.pool.pool_type, &resp);
                let selected = s.f_pool == Some(ps.pool.pool_type);
                if ui.is_rect_visible(r) {
                    pool_card(ui, cx, acc, ps, r, &resp, selected);
                }
                let what = match (selected, side) {
                    (true, true) => "No topo e no histórico ao lado · clique para voltar a todos os banners",
                    (true, false) => "É o filtro do histórico · clique para abrir",
                    (false, true) => "Clique para ver este banner no topo e no histórico ao lado",
                    (false, false) => "Clique para abrir o histórico deste banner",
                };
                let resp = resp.on_hover_ui(|ui| pool_hover(ui, cx, acc, ps, what));
                if resp.clicked() {
                    // O banner novo traz a última 5★ dele para o topo.
                    s.star = None;
                    if selected && side {
                        s.f_pool = None;
                    } else {
                        s.f_pool = Some(ps.pool.pool_type);
                        if !side {
                            s.go(Sec::History);
                        }
                    }
                }
            }
        });
        ui.add_space(gap);
    }
    keys.end(ui.ctx());
}

/// Aba Pity: os banners de hoje, o pity de cada banner e o planejador. Sem banner confirmado hoje, a
/// agenda é só uma linha no pé.
fn pity_tab(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, side: bool) {
    let open = banners(ui.ctx()).get().0.is_some_and(|x| !x.current(now_unix()).is_empty());
    if open {
        banners_now(ui, cx, s, acc);
        ui.add_space(S5);
    }
    pity_section(ui, cx, s, acc, side);
    ui.add_space(S4);
    planner(ui, cx, s, acc);
    if !open {
        ui.add_space(S5);
        banners_now(ui, cx, s, acc);
    }
}

/// Pior caso para tirar o item em destaque: até o pity máximo e, num 50/50, mais um ciclo
/// inteiro (perder o 50/50 garante a próxima). `None` sem registros do banner.
pub(super) fn worst_case(ps: &PoolStats) -> u32 {
    let left = ps.pool.hard_pity.saturating_sub(ps.pity5).max(1);
    match ps.next {
        NextFive::FiftyFifty | NextFive::Unknown => left + ps.pool.hard_pity,
        _ => left,
    }
}

/// Tiros que dá para fazer com o que foi digitado no planejador (Astrite / 160 + bilhetes).
fn budget(s: &ConveneState, weapon: bool) -> u32 {
    s.plan_astrite / ASTRITE + if weapon { s.plan_tide_weapon } else { s.plan_tide_char }
}

pub(super) fn days_hours(secs: i64) -> String {
    let (d, h) = (secs / 86_400, (secs % 86_400) / 3600);
    match (d, h) {
        (0, 0) => "menos de 1 h".into(),
        (0, h) => format!("{h} h"),
        (d, 0) => format!("{d} d"),
        (d, h) => format!("{d} d {h} h"),
    }
}

/// O item do jogo pelo nome em inglês da agenda (a biblioteca guarda o nome em inglês).
pub(super) fn featured_id(cx: &Ctx, kind: &BannerKind, en: &str) -> Option<u32> {
    let lib = cx.store.library.as_deref()?;
    let en = fold(en);
    match kind {
        BannerKind::Resonator => lib.resonators.iter().find(|r| r.name.get("en").is_some_and(|n| fold(n) == en)).map(|r| r.id),
        BannerKind::Weapon => lib.weapons.iter().find(|w| w.name.get("en").is_some_and(|n| fold(n) == en)).map(|w| w.id),
    }
}

/// Banners abertos agora (agenda da wiki): cada 5★ em destaque com a arte, quantas cópias o
/// histórico tem, o pior caso com o seu pity e se o que você tem cobre. Depois, o que vem.
fn banners_now(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    let (sch, running, err) = banners(ui.ctx()).get();
    let now = now_unix();
    let current: Vec<convene::ScheduledBanner> = sch.as_ref().map(|x| x.current(now).into_iter().cloned().collect()).unwrap_or_default();
    let ends = current.iter().filter_map(|b| b.end).min();
    let sub = match ends {
        _ if current.is_empty() => String::new(),
        // Sem histórico não há pity: só quem está em destaque e até quando.
        Some(e) if acc.stats.is_empty() => format!("Em destaque agora · terminam em {}. Com o histórico, cada um mostra o pior caso do seu pity.", days_hours(e - now)),
        Some(e) => format!("Em destaque agora · terminam em {} · com o seu pity, o pior caso para tirar cada um.", days_hours(e - now)),
        None if acc.stats.is_empty() => "Quem está em destaque hoje e até quando.".into(),
        None => "Quem está em destaque hoje e o pior caso para tirar cada um com o seu pity.".into(),
    };
    section_title(ui, "Banners de agora", &sub);
    if current.is_empty() {
        let msg = match (&sch, running, &err) {
            (None, true, _) => "Buscando a agenda de banners…".to_owned(),
            (None, false, Some(e)) => format!("Não foi possível baixar a agenda de banners: {e}"),
            _ => {
                // O último grupo que fechou diz de quando é a agenda.
                let last = sch.as_ref().and_then(|x| x.banners.iter().filter_map(|b| b.end).filter(|e| *e <= now).max());
                let ago = last.map_or(String::new(), |e| format!(" Os últimos terminaram há {}.", days_hours(now - e)));
                format!("A wiki ainda não confirmou nenhum banner aberto agora.{ago}")
            }
        };
        ui.label(RichText::new(msg).size(FS_CONTROL).color(TEXT));
        // Com agenda, o botão de atualizar está na linha da fonte, logo abaixo.
        if sch.is_none() && !running && link(ui, "Tentar de novo").clicked() {
            banners(ui.ctx()).ensure(&cx.store.data_dir.clone(), true, ui.ctx());
        }
        ui.add_space(S2);
    }
    // Entre um grupo e outro, quem acabou de sair: a tela não fica vazia e dá para ver quem esteve aí.
    let shown = if current.is_empty() { sch.as_ref().map(|x| last_closed(&x.banners, now)).unwrap_or_default() } else { current };
    if !shown.is_empty() {
        // Ressonantes em cards altos com a arte inteira; as armas numa fileira mais baixa.
        let w = ui.available_width();
        let gap = S3;
        for (weapon, h, min_w) in [(false, 230.0, 220.0), (true, 112.0, 220.0)] {
            let mut list: Vec<&convene::ScheduledBanner> = shown.iter().filter(|b| (b.kind == BannerKind::Weapon) == weapon).collect();
            list.sort_by_key(|b| b.featured.clone());
            if list.is_empty() {
                continue;
            }
            let cols = (((w + gap) / (min_w + gap)).floor() as usize).clamp(1, list.len());
            let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            for row in list.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for b in row {
                        banner_tile(ui, cx, s, acc, b, vec2(cw, h));
                    }
                });
                ui.add_space(gap);
            }
        }
    }
    // O que vem (só confirmado) e o crédito da fonte.
    if let Some(sch) = &sch {
        let next = sch.upcoming(now);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some(first) = next.first() {
                let names: Vec<String> = next
                    .iter()
                    .map(|b| featured_id(cx, &b.kind, &b.featured).map_or(b.featured.clone(), |id| item_art(cx.store, if b.kind == BannerKind::Weapon { "weapon" } else { "character" }, &id.to_string(), &b.featured, false).name))
                    .collect();
                ui.label(RichText::new(format!("Depois, em {}: {}", days_hours(first.start - now), names.join(", "))).size(FS_LABEL).color(MUTED));
                ui.label(RichText::new("·").size(FS_LABEL).color(FAINT));
            }
            let age = (now as u64).saturating_sub(sch.fetched_at) as i64;
            let src = ui.label(RichText::new(format!("Agenda da Wuthering Waves Wiki (CC BY-SA), via tide-tracker-data · baixada há {}", days_hours(age))).size(FS_LABEL - 1.0).color(FAINT));
            rich_tip(src, None, "De onde vem a agenda", convene::SCHEDULE_SOURCE, None);
            // Na tela estreita a fonte já quebra em duas linhas: o link fica na linha dele.
            if theme::compact(ui.ctx()) {
                ui.end_row();
            }
            if running {
                ui.label(RichText::new("Atualizando…").size(FS_LABEL).color(FAINT));
            } else if link(ui, "Atualizar agenda").clicked() {
                banners(ui.ctx()).ensure(&cx.store.data_dir.clone(), true, ui.ctx());
            }
        });
    }
}

/// O último grupo de banners que fechou: todos os que terminaram no mesmo dia do mais recente.
fn last_closed(all: &[convene::ScheduledBanner], now: i64) -> Vec<convene::ScheduledBanner> {
    let Some(last) = all.iter().filter_map(|b| b.end).filter(|e| *e <= now).max() else { return vec![] };
    all.iter().filter(|b| b.end.is_some_and(|e| e <= now && last - e < 86_400)).cloned().collect()
}

/// Um banner de agora: arte do item, nome, cópias no histórico, pior caso e o orçamento. Num que já
/// fechou, só quando ele terminou.
fn banner_tile(ui: &mut egui::Ui, cx: &mut Ctx, s: &ConveneState, acc: &Account, b: &convene::ScheduledBanner, size: Vec2) {
    let weapon = b.kind == BannerKind::Weapon;
    let id = featured_id(cx, &b.kind, &b.featured);
    let kind = if weapon { "weapon" } else { "character" };
    let art = id.map(|id| item_art(cx.store, kind, &id.to_string(), &b.featured, true));
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(r) {
        return;
    }
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let r = r.translate(vec2(0.0, -2.0 * hov));
    let p = ui.painter_at(r.expand(1.0));
    p.rect_filled(r, R_PANEL, PANEL);
    // Arte: o Ressonante ocupa o card inteiro (rosto no alto); a arma fica à direita.
    if let Some(a) = &art {
        if weapon {
            // Folga em cima e embaixo: o ícone não encosta na borda do card.
            let sz = r.height() - 24.0;
            let wr = Rect::from_center_size(pos2(r.right() - S3 - sz / 2.0, r.center().y), Vec2::splat(sz));
            paint_weapon(&p, a, wr.translate(vec2(-3.0 * hov, 0.0)), 0.85 + 0.15 * hov);
        } else {
            if let Some(uri) = &a.card {
                art_mesh(&p, uri, r.shrink(1.0), vec2(0.5, 0.2 - 0.02 * hov), with_alpha(Color32::WHITE, 0.95), R_PANEL as f32 - 1.0, 0.0, 0.0);
            }
        }
    }
    // Véu por onde o texto passa: de baixo (Ressonante) ou da esquerda (arma).
    if weapon {
        let veil = Rect::from_min_max(r.min + vec2(1.0, 1.0), pos2(r.right() - r.height() * 0.5, r.bottom() - 1.0));
        theme::gradient_rounded(&p, veil, R_PANEL - 1, with_alpha(PANEL, 0.95), with_alpha(PANEL, 0.0), true);
    } else {
        let veil = Rect::from_min_max(pos2(r.left() + 1.0, r.top() + r.height() * 0.38), r.max - vec2(1.0, 1.0));
        theme::gradient_rounded(&p, veil, R_PANEL - 1, with_alpha(PANEL, 0.0), with_alpha(PANEL, 0.97), false);
    }
    p.rect_stroke(r.shrink(1.0), R_PANEL - 1, Stroke::new(1.0, with_alpha(BASE, 0.55)), egui::StrokeKind::Inside);
    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE_STRONG, with_alpha(TEXT, 0.35), hov)), egui::StrokeKind::Inside);

    // Selos no alto: reprise à esquerda, cópias no histórico à direita (S/R como no jogo).
    let pill = |p: &Painter, at: Pos2, right: bool, label: &str, fill: Color32, col: Color32| {
        let g = p.layout_no_wrap(label.to_string(), FontId::proportional(FS_LABEL - 1.0), col);
        let sz = g.size() + vec2(12.0, 5.0);
        let min = if right { pos2(at.x - sz.x, at.y) } else { at };
        let br = Rect::from_min_size(min, sz);
        p.rect_filled(br, R_CONTROL, fill);
        p.galley(br.min + vec2(6.0, 2.5), g, col);
    };
    let pad = S3;
    let kind_label = if b.rerun { "reprise" } else { "novo" };
    pill(&p, r.min + vec2(pad, pad), false, kind_label, with_alpha(BASE, 0.7), if b.rerun { MUTED } else { STAR });
    let copies = id.map_or(0, |id| acc.copies(id));
    if copies > 0 {
        let label = if weapon { format!("R{} · ×{copies}", copies.min(5)) } else { format!("S{} · ×{copies}", (copies - 1).min(6)) };
        pill(&p, pos2(r.right() - pad, r.top() + pad), true, &label, rarity_color(5), ON_SKY);
    }

    // Nome, pior caso e a barra do que você tem.
    let x = r.left() + S4;
    // Na arma, o texto para antes do ícone (que ocupa a altura do card, à direita).
    let tw = if weapon { r.width() - (r.height() - 12.0) - S3 - S4 - S3 } else { r.width() - 2.0 * S4 };
    let name = art.as_ref().map_or(b.featured.clone(), |a| a.name.clone());
    let nf = FontId::new(if weapon { FS_BODY + 1.0 } else { 20.0 }, theme::strong());
    let ps = acc.stats.iter().find(|p| p.pool.pool_type == if weapon { 2 } else { 1 });
    let bottom = r.bottom() - S4;
    let bar_y = bottom - 4.0;
    // De baixo para cima: barra, linha do pior caso (base em `info_y`) e o nome acima dela.
    let info_y = bar_y - 8.0;
    let name_h = if weapon { 19.0 } else { 25.0 };
    let name_y = info_y - 16.0 - 6.0 - name_h;
    text_elided(&p, pos2(x, name_y + 1.0), &name, nf.clone(), with_alpha(Color32::BLACK, 0.8), tw);
    text_elided(&p, pos2(x, name_y), &name, nf, STAR, tw);
    let closed = b.end.map(|e| now_unix() - e).filter(|ago| *ago >= 0);
    match ps {
        _ if closed.is_some() => {
            text(&p, pos2(x, info_y), Align2::LEFT_BOTTOM, &format!("terminou há {}", days_hours(closed.unwrap_or_default())), FontId::proportional(FS_LABEL), MUTED);
        }
        Some(ps) => {
            let need = worst_case(ps);
            let have = budget(s, weapon);
            let planned = s.plan_astrite > 0 || have > 0;
            // Linha: "até 135 tiros · 21.600 Astrite" e, à direita, o estado do 50/50.
            let v = text(&p, pos2(x, info_y), Align2::LEFT_BOTTOM, &format!("até {}", tiros(need)), FontId::new(FS_LABEL, theme::strong()), TEXT);
            text(&p, pos2(v.right() + 6.0, info_y), Align2::LEFT_BOTTOM, &format!("· {} Astrite", fmt_thousands((need * ASTRITE) as u64)), FontId::proportional(11.0), MUTED);
            // À direita: com planejamento, se cobre; sem, o estado do 50/50.
            let (state, scol) = match ps.next {
                _ if planned && have >= need => ("cobre".to_string(), rarity_color(5)),
                _ if planned => (faltam(need - have), MUTED),
                NextFive::Guaranteed => ("garantido".to_string(), rarity_color(5)),
                NextFive::FiftyFifty => ("50/50".to_string(), TEXT),
                _ if weapon => ("sempre o destaque".to_string(), hex(0x8FCBEE)),
                _ => (String::new(), MUTED),
            };
            if !state.is_empty() {
                text(&p, pos2(x + tw, info_y), Align2::RIGHT_BOTTOM, &state, FontId::proportional(11.0), scol);
            }
            // Barra: quanto do pior caso o que você tem cobre (sem planejamento: o pity atual
            // dentro do pior caso).
            let bar = Rect::from_min_size(pos2(x, bar_y), vec2(tw, 4.0));
            p.rect_filled(bar, 2.0, with_alpha(LINE_STRONG, 0.7));
            let (k, col) = if planned { ((have as f32 / need.max(1) as f32).min(1.0), if have >= need { rarity_color(5) } else { STAR }) } else { (0.0, STAR) };
            if k > 0.0 {
                p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, 4.0)), 2.0, col);
            }
            // Marca do pity máximo dentro do pior caso (onde a 5★ fica garantida).
            let left = ps.pool.hard_pity.saturating_sub(ps.pity5).max(1);
            if left < need {
                let mx = bar.left() + bar.width() * left as f32 / need as f32;
                p.line_segment([pos2(mx, bar.top() - 3.0), pos2(mx, bar.bottom() + 3.0)], Stroke::new(1.0, MUTED));
            }
        }
        None if acc.stats.is_empty() => {
            let end = b.end.map_or("em destaque agora".to_owned(), |e| format!("termina em {}", days_hours(e - now_unix())));
            text(&p, pos2(x, info_y), Align2::LEFT_BOTTOM, &end, FontId::proportional(FS_LABEL), MUTED);
        }
        None => {
            text(&p, pos2(x, info_y), Align2::LEFT_BOTTOM, "Sem tiros neste banner no histórico.", FontId::proportional(11.0), FAINT);
        }
    }
    let ends = b.end.map(|e| format!("Termina em {}\n", days_hours(e - now_unix()))).unwrap_or_default();
    let resp = rich_tip(
        resp,
        None,
        if b.title.is_empty() { &b.featured } else { &b.title },
        &match closed {
            Some(ago) => format!("Terminou há {}. Quando a agenda confirmar o próximo grupo, ele aparece aqui.", days_hours(ago)),
            None => format!("{ends}Pior caso: até o pity máximo e, num 50/50, mais um ciclo (perder o 50/50 garante a próxima)."),
        },
        id.map(|_| "Clique para abrir a ficha"),
    );
    if let (true, Some(id), Some(a)) = (resp.clicked(), id, &art) {
        let from = if a.weapon { Rect::from_center_size(pos2(r.right() - S4 - 50.0, r.center().y), Vec2::splat(90.0)) } else { launch_square(Rect::from_min_max(pos2(r.left() + r.width() * 0.42, r.top()), r.max), 0.3, 0.6) };
        open_item(cx, ui.ctx(), kind, &id.to_string(), from, 8.0);
    }
}

/// Planejador: Astrite e bilhetes que você tem, e o que isso cobre em cada banner com 5★ em
/// destaque (os números ficam guardados entre as sessões).
fn planner(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    // No conta.db (veja `user.rs`), junto com o histórico.
    crate::user::init(ui.ctx(), &cx.store.data_dir);
    if s.plan_astrite == 0 && s.plan_tide_char == 0 && s.plan_tide_weapon == 0 {
        if let Some((a, c, w)) = crate::user::get_or_migrate::<(u32, u32, u32)>(ui.ctx(), "convene_plan", egui::Id::unique("convene_plan")) {
            (s.plan_astrite, s.plan_tide_char, s.plan_tide_weapon) = (a, c, w);
        }
    }
    section_title(ui, "Planejar", "Digite o que você tem. A régua do topo mostra até qual tiro chega.");
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let before = (s.plan_astrite, s.plan_tide_char, s.plan_tide_weapon);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S3, S2);
            ui.label(RichText::new("Astrite").color(MUTED));
            ui.add(egui::DragValue::new(&mut s.plan_astrite).range(0..=999_999).speed(160.0));
            ui.add_space(S3);
            ui.label(RichText::new("Bilhetes de Ressonante").color(MUTED));
            ui.add(egui::DragValue::new(&mut s.plan_tide_char).range(0..=9_999));
            ui.add_space(S3);
            ui.label(RichText::new("Bilhetes de arma").color(MUTED));
            ui.add(egui::DragValue::new(&mut s.plan_tide_weapon).range(0..=9_999));
            if before != (0, 0, 0) && link(ui, "Limpar").clicked() {
                (s.plan_astrite, s.plan_tide_char, s.plan_tide_weapon) = (0, 0, 0);
            }
        });
        if before != (s.plan_astrite, s.plan_tide_char, s.plan_tide_weapon) {
            let v = (s.plan_astrite, s.plan_tide_char, s.plan_tide_weapon);
            crate::user::set(ui.ctx(), "convene_plan", &v);
        }
        ui.add_space(S3);
        // Um resumo por banner de destaque: o que cobre, contando o pity guardado.
        for (t, weapon) in [(1u32, false), (2u32, true)] {
            let Some(ps) = acc.stats.iter().find(|p| p.pool.pool_type == t) else { continue };
            let have = budget(s, weapon);
            let need = worst_case(ps);
            let left = ps.pool.hard_pity.saturating_sub(ps.pity5).max(1);
            // A barra é o caminho até o item do destaque no pior caso; a marca, a 5★ certa.
            let w = ui.available_width();
            let lines = if w < 520.0 { 2.0 } else { 1.0 };
            let (r, _) = ui.allocate_exact_size(vec2(w, 26.0 + 18.0 * lines), Sense::hover());
            let p = ui.painter_at(r.expand(2.0));
            let n = text(&p, r.min, Align2::LEFT_TOP, &ps.pool.short_name, FontId::new(FS_CONTROL, theme::strong()), STAR);
            text(&p, pos2(n.right() + 8.0, n.top()), Align2::LEFT_TOP, &if have == 0 { "nada digitado ainda".to_string() } else { format!("você tem {}", tiros(have)) }, FontId::proportional(FS_CONTROL), MUTED);
            let (msg, col) = if have >= need {
                ("O destaque é seu, mesmo no pior caso".to_string(), TEXT)
            } else if have >= left {
                (format!("5★ certa · {} para o destaque no pior caso", faltam(need - have)), TEXT)
            } else if left == need {
                (format!("{} para o destaque certo", faltam(need - have)), MUTED)
            } else {
                (format!("{} para a 5★ certa · {} para o destaque no pior caso", faltam(left - have), need - have), MUTED)
            };
            let (at, align) = if lines > 1.0 { (pos2(r.left(), n.bottom() + 2.0), Align2::LEFT_TOP) } else { (r.right_top(), Align2::RIGHT_TOP) };
            text(&p, at, align, &msg, FontId::proportional(FS_CONTROL), col);
            let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 14.0), pos2(r.right(), r.bottom() - 8.0));
            p.rect_filled(bar, 1.0, STAR.gamma_multiply(0.14));
            let k = (have as f32 / need as f32).min(1.0);
            if k > 0.0 {
                p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, bar.height())), 1.0, STAR);
            }
            if left < need {
                let x = bar.left() + bar.width() * left as f32 / need as f32;
                p.line_segment([pos2(x, bar.top() - 3.0), pos2(x, bar.bottom() + 3.0)], Stroke::new(1.0, TEXT));
            }
        }
        ui.label(RichText::new("A barra vai até o item do destaque no pior caso: o pity máximo e, num 50/50, mais um ciclo inteiro. A marca é a 5★ certa. 1 tiro = 160 Astrite.").size(11.0).color(MUTED));
    });
}

/// Coleção: todas as 5★ da biblioteca, acesas as que vieram no seu histórico (com as cópias).
fn collection_section(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    let Some(lib) = cx.store.library.clone() else {
        empty_sync(ui, cx, "Biblioteca vazia", "A coleção compara os seus tiros com as 5★ da biblioteca, que ainda não foi baixada.");
        return;
    };
    ui.horizontal(|ui| {
        if let Some(i) = segmented(ui, "convene_coll", &["Ressonantes", "Armas"], usize::from(s.coll_weapons)) {
            s.coll_weapons = i == 1;
        }
        ui.add_space(S2);
        if chip(ui, cx.store, s.coll_missing, None, None, "Só as que faltam", None).clicked() {
            s.coll_missing = !s.coll_missing;
        }
        if !s.coll_missing {
            dim_chip(ui, cx.store);
        }
    });
    // Só quem falta: não há com quem comparar, e todos aparecem acesos.
    let dimming = if s.coll_missing { 0.0 } else { crate::roster::dimming(ui.ctx()) };
    ui.add_space(S2);
    let how = if dimming > 0.0 { "Acesas" } else { "Com S ou R no canto" };
    ui.label(RichText::new(format!("{how}, as que já vieram nos seus tiros. Prêmios fora do Convene (eventos, seletores) não contam.")).size(FS_LABEL).color(MUTED));
    ui.add_space(S3);
    // (id, ordem da fonte); a mais nova primeiro.
    let mut items: Vec<(u32, u32)> = if s.coll_weapons {
        lib.weapons.iter().filter(|w| w.rarity == 5).map(|w| (w.id, w.source_order)).collect()
    } else {
        lib.resonators.iter().filter(|r| r.rarity == 5).map(|r| (r.id, r.source_order)).collect()
    };
    items.sort_by_key(|x| std::cmp::Reverse(x.1));
    let shown: Vec<u32> = items.iter().map(|x| x.0).filter(|id| !s.coll_missing || acc.copies(*id) == 0).collect();
    if shown.is_empty() {
        if empty_filtered(ui, "Nada faltando", "Todas desta lista já vieram nos seus tiros.") {
            s.coll_missing = false;
        }
        return;
    }
    let w = ui.available_width();
    let (tw, gap) = (104.0, S3);
    let cols = (((w + gap) / (tw + gap)).floor() as usize).max(1);
    let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    // O retrato é quadrado; embaixo dele, a linha do nome.
    let th = tw + 24.0;
    let kind = if s.coll_weapons { "weapon" } else { "character" };
    let mut keys = ListKeys::begin(ui, "convene_coll");
    for row in shown.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for id in row {
                let (r, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
                keys.item(ui, *id, &resp);
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let n = acc.copies(*id);
                let art = item_art(cx.store, kind, &id.to_string(), "", false);
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                let p = ui.painter_at(r.expand(1.0));
                p.rect_filled(r, R_PANEL, PANEL);
                let pic = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(r.width() - 16.0, r.width() - 16.0));
                let lit = if n > 0 { 1.0 } else { egui::lerp(1.0..=0.22 + 0.2 * hov, dimming) };
                if art.weapon {
                    paint_weapon(&p, &art, pic.shrink(6.0), lit);
                } else if let Some(uri) = &art.face {
                    assets::paint(&p, uri, pic, Fit::Cover, vec2(0.5, 0.0), 8.0, Color32::WHITE.gamma_multiply(lit));
                }
                if n > 0 {
                    let label = if s.coll_weapons { format!("R{}", n.min(5)) } else { format!("S{}", (n - 1).min(6)) };
                    let g = p.layout_no_wrap(label, FontId::new(FS_LABEL, theme::strong()), STAR);
                    let br = Rect::from_min_size(pos2(pic.right() - g.size().x - 14.0, pic.top() + 4.0), g.size() + vec2(10.0, 4.0));
                    p.rect_filled(br, R_CONTROL, BASE.gamma_multiply(0.82));
                    p.galley(br.min + vec2(5.0, 2.0), g, STAR);
                }
                text_elided(&p, pos2(r.left() + 8.0, pic.bottom() + 8.0), &art.name, FontId::new(FS_LABEL, theme::strong()), if n > 0 { STAR } else { MUTED }, r.width() - 16.0);
                p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
                let tip = match n {
                    0 => "Ainda não veio nos seus tiros guardados.".to_string(),
                    n => format!("×{n} no seu histórico."),
                };
                if rich_tip(resp, None, &art.name, &tip, Some("Clique para abrir a ficha")).clicked() {
                    open_item(cx, ui.ctx(), kind, &id.to_string(), pic, if art.weapon { 0.0 } else { 8.0 });
                }
            }
        });
        ui.add_space(gap);
    }
    keys.end(ui.ctx());
}

/// Hover do card: o nome oficial, a média, as 5★ do banner com o custo e as 4★ desde a última 5★.
fn pool_hover(ui: &mut egui::Ui, cx: &Ctx, acc: &Account, ps: &PoolStats, what: &str) {
    ui.set_max_width(340.0);
    ui.label(RichText::new(&ps.pool.name).strong().color(STAR));
    if let Some(a) = ps.avg5 {
        ui.label(RichText::new(format!("Sua média: {a:.0} tiros por 5★ neste banner")).size(FS_LABEL).color(MUTED));
    }
    let face = |ui: &mut egui::Ui, kind: &str, rid: &str, name: &str, ring: Color32, label: &str| {
        let art = item_art(cx.store, kind, rid, name, false);
        ui.vertical(|ui| {
            ui.set_width(40.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            paint_face(ui.painter(), &art, r, ring, 1.0);
            ui.label(RichText::new(label).size(FS_LABEL - 1.0).color(MUTED));
        });
    };
    if !ps.fives.is_empty() {
        ui.add_space(S2);
        ui.label(RichText::new("5★ deste banner (tiros)").size(11.0).color(FAINT));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for f in ps.fives.iter().take(14) {
                let ring = if f.fifty_fifty == Some(FiftyFifty::Lost) { LAMENT } else { rarity_color(5) };
                let label = f.cost.map_or("?".to_string(), |c| c.to_string());
                face(ui, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, ring, &label);
            }
        });
    }
    // 4★ desde a última 5★ (a trilha guarda raridade, tipo e id).
    let tail = acc.tails.get(&ps.pool.pool_type).map(Vec::as_slice).unwrap_or(&[]);
    let fours: Vec<(usize, &(u8, String, String))> = tail.iter().enumerate().filter(|(_, t)| t.0 == 4).collect();
    if !fours.is_empty() {
        ui.add_space(S2);
        ui.label(RichText::new("4★ desde a última 5★ (no tiro)").size(11.0).color(FAINT));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, (_, kind, rid)) in fours.iter().rev().take(10) {
                face(ui, kind, rid, "", rarity_color(4), &(i + 1).to_string());
            }
        });
    }
    ui.add_space(S2);
    ui.label(RichText::new(what).size(11.0).color(FAINT));
}

fn pool_card(ui: &egui::Ui, cx: &Ctx, acc: &Account, ps: &PoolStats, r: Rect, resp: &Response, selected: bool) {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let r = r.translate(vec2(0.0, -2.0 * hov));
    let p = ui.painter_at(r.expand(1.0));
    let done = ps.pool.locale_key == "beginner" && ps.count5 > 0;
    let fade = if done { 0.6 } else { 1.0 };
    p.rect_filled(r, R_PANEL, PANEL);
    let last = ps.fives.first().map(|f| item_art(cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, true));
    if let Some(a) = &last {
        if a.weapon {
            let s = (r.height() - 2.0 * S4).min(120.0);
            paint_weapon(&p, a, Rect::from_center_size(pos2(r.right() - S4 - s / 2.0, r.center().y + 10.0), Vec2::splat(s)), (0.8 + 0.2 * hov) * fade);
        } else if let Some(uri) = &a.card {
            art_right(&p, uri, r, 0.5, vec2(0.5, 0.08), with_alpha(Color32::WHITE, (0.9 + 0.1 * hov) * fade));
        }
    }
    // Linha escura por dentro da borda: separa a arte clara da borda (sem parecer cortada).
    p.rect_stroke(r.shrink(1.0), R_PANEL - 1, Stroke::new(1.0, with_alpha(BASE, 0.55)), egui::StrokeKind::Inside);
    let border = if selected { Stroke::new(1.5, STAR) } else { Stroke::new(1.0, mix(LINE_STRONG, with_alpha(TEXT, 0.35), hov)) };
    p.rect_stroke(r, R_PANEL, border, egui::StrokeKind::Inside);

    let x = r.left() + S4;
    // A coluna de texto acaba onde a arte começa a aparecer; sem arte, usa o card todo.
    let inner = if last.is_some() { r.width() * 0.56 - S4 } else { r.width() - 2.0 * S4 };
    let c = |col: Color32| with_alpha(col, fade * col.a() as f32 / 255.0);
    // Rótulo curto (o nome oficial é longo e brigava com a última 5★ no canto).
    let title = text_elided(&p, pos2(x, r.top() + S4), &ps.pool.short_name, FontId::new(FS_BODY, theme::strong()), c(STAR), inner);
    // Tiros novos da última importação (até um dia depois dela).
    let recent = acc.last_import.as_ref().is_some_and(|l| now_unix() - l.imported_at < 86_400);
    if let (true, Some(&n)) = (recent, acc.fresh.get(&ps.pool.pool_type)) {
        if n > 0 && !done {
            let g = p.layout_no_wrap(format!("+{n}"), mono(11.0), ON_SKY);
            let br = Rect::from_min_size(pos2(title.right() + 8.0, title.center().y - g.size().y / 2.0 - 2.0), g.size() + vec2(10.0, 4.0));
            p.rect_filled(br, R_CONTROL, with_alpha(SKY, 0.9));
            p.galley(br.min + vec2(5.0, 2.0), g, ON_SKY);
        }
    }
    let big = text(&p, pos2(x - 2.0, r.top() + 38.0), Align2::LEFT_TOP, &pity_label(ps), num(44.0), c(STAR));
    let of = text(&p, pos2(big.right() + 6.0, big.bottom() - 8.0), Align2::LEFT_BOTTOM, &format!("/ {}", ps.pool.hard_pity), FontId::proportional(FS_BODY), c(MUTED));
    // A sua média neste banner, ao lado: dá para ver se o pity de agora já passou dela.
    if let (Some(avg), false) = (ps.avg5, done) {
        let past = ps.pity5 as f64 > avg;
        let label = if past { format!("passou da média {avg:.0}") } else { format!("média {avg:.0}") };
        text(&p, pos2(of.right() + 10.0, of.bottom() - 1.0), Align2::LEFT_BOTTOM, &label, FontId::proportional(11.0), c(if past { TEXT } else { MUTED }));
    }
    if let Some((label, col, tinted)) = pool_chip(ps) {
        chip_at(&p, pos2(x, big.bottom() + 6.0), &label, c(col), tinted);
    }
    // A régua do topo em miniatura: um traço por tiro até o pity máximo.
    let base = r.top() + 142.0;
    let n = ps.pool.hard_pity.max(1) as usize;
    let cw = inner / n as f32;
    let tail = acc.tails.get(&ps.pool.pool_type).map(Vec::as_slice).unwrap_or(&[]);
    for i in 0..n {
        let (h, col) = match tail.get(i).filter(|_| !done) {
            Some((4, ..)) => (12.0, rarity_color(4)),
            Some(_) => (8.0, STAR.gamma_multiply(0.42)),
            None => (2.0, STAR.gamma_multiply(0.22)),
        };
        p.rect_filled(Rect::from_min_max(pos2(x + i as f32 * cw, base - h), pos2(x + i as f32 * cw + (cw - 1.0).max(cw * 0.6), base)), 0.0, c(col));
    }
    let ry = base + 15.0;
    if done {
        text(&p, pos2(x, ry), Align2::LEFT_CENTER, "Banner concluído", FontId::proportional(FS_LABEL), c(MUTED));
    } else {
        let left = ps.pool.hard_pity.saturating_sub(ps.pity5);
        text(&p, pos2(x, ry), Align2::LEFT_CENTER, &format!("{} · {} Astrite", faltam(left), fmt_thousands((left * ASTRITE) as u64)), FontId::proportional(FS_LABEL), c(MUTED));
        // O 4★ tem linha própria: ao lado, batia na conta dos Astrites ou na etiqueta do estado.
        text(&p, pos2(x, ry + 17.0), Align2::LEFT_CENTER, &format!("4★ em {} de {}", ps.pity4, convene::PITY4), FontId::proportional(FS_LABEL), c(rarity_color(4)));
    }
    // Quem foi a última 5★, no pé, onde a arte já sumiu: em cima, o nome caía sobre o rosto. Sem
    // nenhuma, a etiqueta do estado já diz.
    let Some(last) = &last else { return };
    let (k, name) = ("última 5★", last.name.clone());
    let nf = FontId::new(FS_LABEL, theme::strong());
    let nw = p.layout_no_wrap(name.clone(), nf.clone(), STAR).size().x.min(r.width() * 0.36);
    // Sombra atrás do nome: fica sobre a arte.
    let np = pos2(r.right() - S4 - nw, ry + 17.0 - 8.0);
    text_elided(&p, np + vec2(0.0, 1.0), &name, nf.clone(), c(with_alpha(Color32::BLACK, 0.8)), nw);
    let nr = text_elided(&p, np, &name, nf, c(STAR), nw);
    text(&p, pos2(r.right() - S4, nr.top() + 1.0), Align2::RIGHT_BOTTOM, k, FontId::proportional(11.0), c(with_alpha(Color32::BLACK, 0.8)));
    text(&p, pos2(r.right() - S4, nr.top()), Align2::RIGHT_BOTTOM, k, FontId::proportional(11.0), c(TEXT));
}

/// Arte à direita de um card arredondado: ocupa de `from` (fração da largura) até a borda, com
/// os cantos do card, e some para a esquerda com um véu da cor do card. Fica parada no hover
/// (só o card sobe), então nunca passa da borda.
fn art_right(p: &Painter, uri: &str, card: Rect, from: f32, focus: Vec2, tint: Color32) {
    let ar = Rect::from_min_max(pos2(card.left() + card.width() * from, card.top()), card.max).shrink(1.0);
    // Some pela esquerda e pelo pé: a arte nunca termina num corte seco na borda do card.
    art_mesh(p, uri, ar, focus, tint, R_PANEL as f32 - 1.0, 0.55, 0.3);
}

// --- 5★ obtidas -------------------------------------------------------------

/// Abre a ficha do item (Ressonante ou arma), se a biblioteca o conhece. `from` é onde a
/// imagem está no card: ela voa até o topo da ficha (`motion::launch` → `motion::land`).
fn open_item(cx: &mut Ctx, ctx: &egui::Context, kind: &str, rid: &str, from: Rect, radius: f32) {
    let (Some(lib), Ok(id)) = (cx.store.library.as_deref(), rid.parse::<u32>()) else { return };
    let view = if kind != "weapon" && lib.resonator(id).is_some() {
        View::Resonator(id)
    } else if lib.weapon(id).is_some() {
        View::Weapon(id)
    } else {
        return;
    };
    crate::motion::launch(ctx, from, radius);
    // Para o voo de volta quando a tela for reaberta.
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(BACK), (from, radius)));
    cx.actions.push(Action::Go(view));
}

/// Card de onde saiu o último voo para uma ficha (retângulo e cantos).
const BACK: &str = "convene_back_to";

/// Quadrado de onde a imagem de um card sai voando (a arma, ou o rosto na arte de corpo).
fn launch_square(r: Rect, cy: f32, frac: f32) -> Rect {
    let s = (r.width() * frac).min(r.height() * 0.5);
    Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * cy), Vec2::splat(s))
}

fn fifty_label(f: Option<FiftyFifty>) -> Option<(&'static str, Color32)> {
    match f {
        Some(FiftyFifty::Won) => Some(("venceu o 50/50", rarity_color(5))),
        Some(FiftyFifty::Lost) => Some(("perdeu o 50/50", LAMENT)),
        Some(FiftyFifty::Guaranteed) => Some(("garantida", MUTED)),
        _ => None,
    }
}

fn fives_section(ui: &mut egui::Ui, cx: &mut Ctx, acc: &Account) {
    if acc.fives.is_empty() {
        ui.label(RichText::new("Quando a primeira 5★ vier, ela aparece aqui com quantos tiros custou.").color(MUTED));
        return;
    }
    let w = ui.available_width();
    let gap = S3;
    let cols = (((w + gap) / (190.0 + gap)).floor() as usize).max(1);
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = 300.0;
    // A mais recente ocupa duas colunas (quando cabe, e se tem arte para isso: a arma é só um ícone).
    let wide = cols >= 3 && acc.fives.first().is_some_and(|f| f.star.pull.resource_type != "weapon");
    let cells = acc.fives.len() + usize::from(wide);
    let rows = cells.div_ceil(cols);
    let (grid, _) = ui.allocate_exact_size(vec2(w, rows as f32 * (ch + gap) - gap), Sense::hover());
    let mut cell = 0;
    let mut keys = ListKeys::begin(ui, "convene_fives");
    for (i, f) in acc.fives.iter().enumerate() {
        let span = if i == 0 && wide { 2 } else { 1 };
        if cell % cols + span > cols {
            cell += cols - cell % cols;
        }
        let (c, r) = (cell % cols, cell / cols);
        let rect = Rect::from_min_size(pos2(grid.left() + c as f32 * (cw + gap), grid.top() + r as f32 * (ch + gap)), vec2(cw * span as f32 + gap * (span as f32 - 1.0), ch));
        cell += span;
        // Fora da vista também existe: é para onde as setas andam.
        let resp = ui.interact(rect, ui.scope_id().with(("convene_five", i)), Sense::click());
        keys.item(ui, i as u32, &resp);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        five_card(ui, cx, f, rect, &resp, i == 0, span == 2);
        if resp.clicked() {
            let weapon = f.star.pull.resource_type == "weapon";
            let from = if weapon { launch_square(rect, 0.38, 0.72) } else { launch_square(rect, 0.22, 0.5) };
            open_item(cx, ui.ctx(), &f.star.pull.resource_type, &f.star.pull.resource_id, from, if weapon { 0.0 } else { from.width() / 2.0 });
        }
    }
    keys.end(ui.ctx());
}

fn five_card(ui: &egui::Ui, cx: &Ctx, f: &Five, r: Rect, resp: &Response, latest: bool, wide: bool) {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15);
    let r = r.translate(vec2(0.0, -3.0 * hov));
    let p = ui.painter_at(r.expand(1.0));
    let pull = &f.star.pull;
    let art = item_art(cx.store, &pull.resource_type, &pull.resource_id, &pull.name, true);
    p.rect_filled(r, R_PANEL, PANEL);
    if art.weapon {
        let s = (r.width() * 0.72).min(r.height() * 0.5);
        paint_weapon(&p, &art, Rect::from_center_size(pos2(r.center().x, r.top() + r.height() * 0.38), Vec2::splat(s)), 1.0);
    } else if let Some(uri) = art.card.as_deref().or(art.face.as_deref()) {
        // A arte ocupa o card inteiro com os mesmos cantos e some para baixo, onde fica o texto.
        let focus = if wide { vec2(0.5, 0.15) } else { vec2(0.5, 0.08) };
        art_mesh(&p, uri, r.shrink(1.0), focus, with_alpha(Color32::WHITE, 0.9 + 0.1 * hov), R_PANEL as f32 - 1.0, 0.0, 0.5);
    }
    // Véu leve de baixo, só para o texto (a arte já sumiu sozinha).
    let veil = Rect::from_min_max(pos2(r.left() + 1.0, r.bottom() - r.height() * 0.4), r.max - vec2(1.0, 1.0));
    theme::gradient_rounded(&p, veil, R_PANEL - 1, with_alpha(PANEL, 0.0), with_alpha(PANEL, 0.85), false);
    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE_STRONG, with_alpha(TEXT, 0.35), hov)), egui::StrokeKind::Inside);

    // Topo: banner e cópia.
    let weapon_pool = matches!(f.pool_type, 2 | 4 | 9 | 11 | 13);
    let tag_col = if weapon_pool { hex(0x8FCBEE) } else { TEXT };
    chip_at(&p, r.min + vec2(S3, S3), &f.pool_short, tag_col, weapon_pool);
    if f.copy > 1 {
        let g = p.layout_no_wrap(format!("{}ª cópia", f.copy), FontId::proportional(FS_LABEL), STAR);
        let br = Rect::from_min_size(pos2(r.right() - S3 - g.size().x - 12.0, r.top() + S3), g.size() + vec2(12.0, 6.0));
        p.rect_filled(br, R_CONTROL, BASE.gamma_multiply(0.82));
        p.galley(br.min + vec2(6.0, 3.0), g, STAR);
    }

    // Base: rótulo, nome, barra de custo, tiros e data.
    let x = r.left() + S4;
    let mut y = r.bottom() - S4;
    let (d, _) = date_br(&pull.obtained_at);
    let cost_txt = f.star.cost.map_or("?".to_string(), |c| c.to_string());
    let cr = text(&p, pos2(x, y), Align2::LEFT_BOTTOM, &cost_txt, num(if wide { 30.0 } else { 24.0 }), if f.star.cost.is_some() { STAR } else { FAINT });
    text(&p, pos2(cr.right() + 5.0, y - 4.0), Align2::LEFT_BOTTOM, "tiros", FontId::proportional(11.0), MUTED);
    if f.star.cost.is_none() {
        rich_tip(resp.clone(), None, "Custo desconhecido", "É a primeira 5★ do banner no histórico guardado: o começo da contagem ficou de fora.", None);
    }
    text(&p, pos2(r.right() - S4, y - 4.0), Align2::RIGHT_BOTTOM, &d, FontId::proportional(11.0), MUTED);
    y = cr.top() - 8.0;
    let bar = Rect::from_min_max(pos2(x, y - 4.0), pos2(r.right() - S4, y));
    p.rect_filled(bar, 2.0, with_alpha(LINE_STRONG, 0.6));
    if let Some(c) = f.star.cost {
        let k = (c as f32 / f.hard_pity.max(1) as f32).clamp(0.0, 1.0);
        let fill = if f.star.fifty_fifty == Some(FiftyFifty::Lost) { LAMENT } else { STAR };
        p.rect_filled(Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * k, bar.bottom())), 2.0, fill);
    }
    y = bar.top() - 8.0;
    let nf = FontId::new(if wide { 22.0 } else { 16.0 }, theme::strong());
    let nh = p.layout_no_wrap(art.name.clone(), nf.clone(), STAR).size().y;
    let nr = text_elided(&p, pos2(x, y - nh), &art.name, nf, STAR, r.width() - 2.0 * S4);
    y = nr.top() - 6.0;
    if let Some((label, col)) = fifty_label(f.star.fifty_fifty).filter(|(_, c)| *c == LAMENT) {
        let g = p.layout_no_wrap(label.into(), FontId::proportional(FS_LABEL), col);
        let h = g.size().y + 6.0;
        // Fundo sólido: o chip fica sobre a arte e precisa ser legível.
        let back = Rect::from_min_size(pos2(x, y - h), g.size() + vec2(16.0, 6.0));
        p.rect_filled(back, R_CONTROL, with_alpha(SHELL, 0.92));
        chip_at(&p, back.min, label, col, true);
        y -= h + 6.0;
    }
    if latest {
        text(&p, pos2(x, y), Align2::LEFT_BOTTOM, "A mais recente", FontId::proportional(11.0), FAINT);
    }
}

// --- Sorte --------------------------------------------------------------------

fn luck_section(ui: &mut egui::Ui, cx: &mut Ctx, acc: &Account) {
    let known: Vec<&Five> = acc.fives.iter().filter(|f| f.star.cost.is_some() && !f.beginner()).collect();
    let fastest = known.iter().min_by_key(|f| f.star.cost).copied();
    let priciest = known.iter().max_by_key(|f| f.star.cost).copied();
    // 50/50, em ordem: só os que foram de fato 50/50 (vencido ou perdido).
    let mut coin: Vec<&Five> = acc.fives.iter().filter(|f| matches!(f.star.fifty_fifty, Some(FiftyFifty::Won | FiftyFifty::Lost))).collect();
    coin.reverse();

    let w = ui.available_width();
    let gap = S3;
    let cols = if w >= 3.0 * 260.0 + 2.0 * gap { 3 } else { 1 };
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = 196.0;
    let rows = 3usize.div_ceil(cols);
    let (grid, _) = ui.allocate_exact_size(vec2(w, rows as f32 * (ch + gap) - gap), Sense::hover());
    let cell = |i: usize| Rect::from_min_size(pos2(grid.left() + (i % cols) as f32 * (cw + gap), grid.top() + (i / cols) as f32 * (ch + gap)), vec2(cw, ch));
    for (i, (label, f)) in [("Mais rápida", fastest), ("Mais cara", priciest)].into_iter().enumerate() {
        let r = cell(i);
        let resp = ui.interact(r, ui.scope_id().with(("convene_luck", i)), Sense::click());
        luck_card(ui, cx, label, f, r, &resp);
        if let (true, Some(f)) = (resp.clicked(), f) {
            let s = (r.height() - 2.0 * S4).min(150.0);
            let from = Rect::from_center_size(pos2(r.right() - S4 - s / 2.0, r.center().y), Vec2::splat(s * 0.7));
            open_item(cx, ui.ctx(), &f.star.pull.resource_type, &f.star.pull.resource_id, from, 0.0);
        }
    }
    coin_card(ui, cx, acc, &coin, cell(2));

    ui.add_space(gap);
    let mut bars: Vec<&Five> = acc.fives.iter().filter(|f| CHART_POOLS.contains(&f.pool_type) && f.star.cost.is_some()).collect();
    bars.reverse();
    cost_chart(ui, cx, &bars);
    // A conta inteira numa linha: é o tamanho da amostra por trás dos números de cima.
    ui.add_space(S3);
    let total: u32 = acc.stats.iter().map(|s| s.total).sum();
    let c4: u32 = acc.stats.iter().map(|s| s.count4).sum();
    let line = format!("Tudo isso saiu de {}, com {} 5★ e {} 4★: cerca de {} Astrite.", tiros(total), acc.fives.len(), fmt_thousands(c4 as u64), fmt_thousands(total as u64 * ASTRITE as u64));
    ui.label(RichText::new(line).size(FS_CONTROL).color(MUTED));
}

fn luck_card(ui: &egui::Ui, cx: &Ctx, label: &str, f: Option<&Five>, r: Rect, resp: &Response) {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && f.is_some(), 0.12);
    let r = r.translate(vec2(0.0, -2.0 * hov));
    let p = ui.painter_at(r.expand(1.0));
    p.rect_filled(r, R_PANEL, PANEL);
    let x = r.left() + S4;
    text(&p, pos2(x, r.top() + S4), Align2::LEFT_TOP, label, FontId::new(FS_LABEL, theme::strong()), MUTED);
    let Some(f) = f else {
        text(&p, pos2(x, r.top() + 48.0), Align2::LEFT_TOP, "Precisa de duas 5★ no mesmo banner.", FontId::proportional(FS_LABEL), FAINT);
        p.rect_stroke(r, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
        return;
    };
    let pull = &f.star.pull;
    let art = item_art(cx.store, &pull.resource_type, &pull.resource_id, &pull.name, true);
    if art.weapon {
        let s = (r.height() - 2.0 * S4).min(150.0);
        paint_weapon(&p, &art, Rect::from_center_size(pos2(r.right() - S4 - s / 2.0, r.center().y), Vec2::splat(s)), 0.9);
    } else if let Some(uri) = &art.card {
        art_right(&p, uri, r, 0.45, vec2(0.5, 0.08), Color32::WHITE);
    }
    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    let big = text(&p, pos2(x - 2.0, r.top() + 44.0), Align2::LEFT_TOP, &f.star.cost.unwrap_or(0).to_string(), num(48.0), STAR);
    text(&p, pos2(big.right() + 6.0, big.bottom() - 10.0), Align2::LEFT_BOTTOM, "tiros", FontId::proportional(FS_LABEL), MUTED);
    let nr = text(&p, pos2(x, big.bottom() + 8.0), Align2::LEFT_TOP, &art.name, FontId::new(FS_BODY, theme::strong()), STAR);
    let (d, _) = date_br(&pull.obtained_at);
    text(&p, pos2(x, nr.bottom() + 4.0), Align2::LEFT_TOP, &format!("{} · {d}", f.pool_short), FontId::proportional(11.0), FAINT);
}

fn coin_card(ui: &egui::Ui, cx: &mut Ctx, acc: &Account, coin: &[&Five], r: Rect) {
    let p = ui.painter_at(r);
    p.rect(r, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let x = r.left() + S4;
    text(&p, pos2(x, r.top() + S4), Align2::LEFT_TOP, "50/50 no destaque", FontId::new(FS_LABEL, theme::strong()), MUTED);
    if coin.is_empty() {
        text(&p, pos2(x, r.top() + 48.0), Align2::LEFT_TOP, "Nenhum 50/50 no histórico ainda.", FontId::proportional(FS_LABEL), FAINT);
        return;
    }
    let won = coin.iter().filter(|f| f.star.fifty_fifty == Some(FiftyFifty::Won)).count();
    let big = text(&p, pos2(x - 2.0, r.top() + 44.0), Align2::LEFT_TOP, &won.to_string(), num(48.0), STAR);
    let of = text(&p, pos2(big.right() + 6.0, big.bottom() - 10.0), Align2::LEFT_BOTTOM, &format!("de {} vencidos", coin.len()), FontId::proportional(FS_LABEL), MUTED);
    text(&p, pos2(of.right() + 8.0, big.bottom() - 10.0), Align2::LEFT_BOTTOM, &format!("{:.0}%", won as f32 * 100.0 / coin.len() as f32), mono(FS_LABEL), FAINT);
    // Média de tiros por 5★ nos banners com 50/50.
    let costs: Vec<u32> = acc.fives.iter().filter(|f| convene::FIFTY_FIFTY_POOLS.contains(&f.pool_type)).filter_map(|f| f.star.cost).collect();
    if !costs.is_empty() {
        let avg = costs.iter().sum::<u32>() as f32 / costs.len() as f32;
        text(&p, pos2(x, big.bottom() + 6.0), Align2::LEFT_TOP, &format!("média de {avg:.0} tiros por 5★ nesses banners"), FontId::proportional(11.0), FAINT);
    }
    // Retratos em ordem, com ✓ ou ✕.
    let d = 30.0;
    let step = d + 6.0;
    let room = ((r.width() - S4 * 2.0 + 6.0) / step).floor().max(1.0) as usize;
    let shown = &coin[coin.len().saturating_sub(room)..];
    let y = r.bottom() - S4 - d;
    for (i, f) in shown.iter().enumerate() {
        let c = Rect::from_min_size(pos2(x + i as f32 * step, y), Vec2::splat(d));
        let art = item_art(cx.store, &f.star.pull.resource_type, &f.star.pull.resource_id, &f.star.pull.name, false);
        let lost = f.star.fifty_fifty == Some(FiftyFifty::Lost);
        let ring = if lost { LAMENT } else { rarity_color(5) };
        paint_face(&p, &art, c, ring, 1.0);
        let b = pos2(c.right() - 3.0, c.bottom() - 3.0);
        p.circle_filled(b, 7.0, ring);
        theme::paint_icon(&p, b, if lost { theme::icon::X } else { theme::icon::CHECK }, 9.0, ON_SKY);
        let (dd, _) = date_br(&f.star.pull.obtained_at);
        let tip = format!("{} · {}\n{} · {dd}", art.name, if lost { "perdeu o 50/50" } else { "venceu o 50/50" }, f.pool_short);
        if line_tip(ui.interact(c, ui.scope_id().with(("convene_coin", i)), Sense::click()), &tip).clicked() {
            open_item(cx, ui.ctx(), &f.star.pull.resource_type, &f.star.pull.resource_id, c, d / 2.0);
        }
    }
}

/// "Tiros por 5★": uma barra por 5★ dos banners de destaque, em ordem, com a média tracejada.
fn cost_chart(ui: &mut egui::Ui, cx: &mut Ctx, bars: &[&Five]) {
    let w = ui.available_width();
    let h = 280.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(r);
    p.rect(r, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    text(&p, r.min + vec2(S4, S4), Align2::LEFT_TOP, "Tiros por 5★", FontId::new(FS_BODY, theme::strong()), STAR);
    text(&p, r.min + vec2(S4, S4 + 22.0), Align2::LEFT_TOP, if w < 560.0 { "Da mais antiga para a mais nova. Vermelho: perdeu o 50/50." } else { "Destaque e colaboração, Ressonante e arma, da mais antiga para a mais nova. Vermelho: perdeu o 50/50." }, FontId::proportional(FS_LABEL), MUTED);
    if bars.is_empty() {
        text(&p, r.center(), Align2::CENTER_CENTER, "Sem 5★ com custo conhecido nesses banners.", FontId::proportional(FS_LABEL), FAINT);
        return;
    }
    let top = 80.0_f32.max(bars.iter().map(|f| f.hard_pity).max().unwrap_or(80) as f32);
    // À direita, o lugar do rótulo da média: em cima das barras ele tapava uma.
    let avg = bars.iter().filter_map(|f| f.star.cost).sum::<u32>() as f32 / bars.len() as f32;
    let mean = p.layout_no_wrap(format!("média {avg:.0}"), FontId::proportional(FS_LABEL), STAR);
    let plot = Rect::from_min_max(pos2(r.left() + S4 + 28.0, r.top() + 96.0), pos2(r.right() - S4 - mean.size().x - 8.0, r.bottom() - S4 - 6.0));
    let yof = |v: f32| plot.bottom() - plot.height() * (v / top).clamp(0.0, 1.0);
    for g in [20.0, 40.0, 60.0, 80.0] {
        if g > top {
            continue;
        }
        let y = yof(g);
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, with_alpha(LINE, 0.7)));
        text(&p, pos2(plot.left() - 6.0, y), Align2::RIGHT_CENTER, &format!("{g:.0}"), mono(FS_LABEL - 1.0), FAINT);
    }
    p.line_segment([plot.left_bottom(), plot.right_bottom()], Stroke::new(1.0, LINE_STRONG));
    let n = bars.len() as f32;
    let slot = plot.width() / n;
    let bw = (slot * 0.62).clamp(4.0, 34.0);
    let avatar = bw >= 16.0;
    for (i, f) in bars.iter().enumerate() {
        let cost = f.star.cost.unwrap_or(0) as f32;
        let cxp = plot.left() + slot * (i as f32 + 0.5);
        let br = Rect::from_min_max(pos2(cxp - bw / 2.0, yof(cost)), pos2(cxp + bw / 2.0, plot.bottom()));
        let pull = &f.star.pull;
        let art = item_art(cx.store, &pull.resource_type, &pull.resource_id, &pull.name, false);
        let lost = f.star.fifty_fifty == Some(FiftyFifty::Lost);
        let resp = ui.interact(br.expand2(vec2((slot - bw) / 2.0, 0.0)).union(Rect::from_min_size(pos2(br.left(), br.top() - bw - 4.0), vec2(bw, bw))), ui.scope_id().with(("convene_bar", i)), Sense::click());
        let col = if lost { LAMENT } else { STAR };
        p.rect_filled(br, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, col.gamma_multiply(if resp.hovered() { 0.85 } else { 0.5 }));
        let face = Rect::from_center_size(pos2(cxp, br.top() - bw / 2.0 - 4.0), Vec2::splat(bw));
        if avatar {
            paint_face(&p, &art, face, if lost { LAMENT } else { LINE_STRONG }, 1.0);
            // O número no pé da barra: sem ele, só a dica dizia quanto custou.
            let (at, align) = if br.height() > 18.0 { (pos2(cxp, br.bottom() - 4.0), Align2::CENTER_BOTTOM) } else { (pos2(br.right() + 5.0, br.bottom() - 2.0), Align2::LEFT_BOTTOM) };
            text(&p, at, align, &format!("{cost:.0}"), FontId::new(11.0, theme::strong()), STAR);
        }
        let (d, _) = date_br(&pull.obtained_at);
        let mut tip = format!("{}\n{} · {}\n{d}", art.name, tiros(cost as u32), f.pool_short);
        if let Some((l, _)) = fifty_label(f.star.fifty_fifty) {
            tip.push_str(&format!(" · {l}"));
        }
        if line_tip(resp, &tip).clicked() {
            open_item(cx, ui.ctx(), &pull.resource_type, &pull.resource_id, face, bw / 2.0);
        }
    }
    let y = yof(avg);
    p.extend(egui::Shape::dashed_line(&[pos2(plot.left(), y), pos2(plot.right() + 4.0, y)], Stroke::new(1.0, with_alpha(STAR, 0.7)), 5.0, 4.0));
    p.galley(pos2(plot.right() + 8.0, y - mean.size().y / 2.0), mean, STAR);
}

// --- Linha do tempo -------------------------------------------------------------

/// (ano, mês) de um dia desde 1970-01-01 (inverso de [`days_from_civil`]).
fn civil_from_days(z: i32) -> (i32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i32::from(m <= 2);
    (y, m)
}

const MESES: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

/// Uma faixa por banner: a densidade de tiros por período e cada 5★ como retrato na data dela.
fn timeline_section(ui: &mut egui::Ui, cx: &mut Ctx, acc: &Account) {
    ui.label(RichText::new("Cada barra é quantos tiros você deu naquele período; os retratos são as 5★, no dia em que vieram.").size(FS_LABEL).color(MUTED));
    ui.add_space(S2);
    let Some((&d0, &d1)) = acc.days.keys().map(|(_, d)| d).min().zip(acc.days.keys().map(|(_, d)| d).max()) else { return };
    let (d0, d1) = (d0 - 3, d1 + 3);
    let span = (d1 - d0).max(1) as f32;
    let lanes: Vec<&PoolStats> = acc.stats.iter().collect();
    let w = ui.available_width();
    let label_w = if w < 560.0 { 92.0 } else { 132.0 };
    let axis_h = 28.0;
    let d = 28.0;
    let (px0, px1) = (S4 + label_w, w - S4 - 14.0);
    let xat = |day: i32| px0 + (px1 - px0) * ((day - d0) as f32 / span);
    // Os retratos que se encostam sobem um andar, e a faixa cresce para caber todos: nenhum fica por cima
    // do outro.
    let faces: Vec<Vec<(&Five, i32, usize)>> = lanes
        .iter()
        .map(|ps| {
            let list: Vec<(&Five, i32)> = acc.fives.iter().filter(|f| f.pool_type == ps.pool.pool_type).filter_map(|f| day_of(&f.star.pull.obtained_at).map(|day| (f, day))).collect();
            let floors = hero::stack(&list.iter().map(|x| xat(x.1)).collect::<Vec<_>>(), d + 2.0, list.len());
            list.into_iter().zip(floors).map(|((f, day), at)| (f, day, at.unwrap_or(0))).collect()
        })
        .collect();
    let heights: Vec<f32> = faces.iter().map(|l| l.iter().map(|x| x.2 + 1).max().map_or(48.0, |n| 30.0 + n as f32 * (d + 2.0))).collect();
    let h = S4 * 2.0 + heights.iter().sum::<f32>() + axis_h;
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter_at(r);
    p.rect(r, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let plot = Rect::from_min_max(pos2(r.left() + px0, r.top() + S4), pos2(r.left() + px1, r.bottom() - S4 - axis_h));
    let xof = |day: i32| r.left() + xat(day);

    // Meses: linha fina no dia 1 e o rótulo (pulando quando ficam apertados).
    let (mut y, mut m) = civil_from_days(d0);
    let mut last_label = f32::MIN;
    loop {
        (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        let d = days_from_civil(y, m, 1);
        if d > d1 {
            break;
        }
        let x = xof(d);
        p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, with_alpha(LINE, if m == 1 { 1.0 } else { 0.5 })));
        if x - last_label >= 44.0 {
            let label = if m == 1 { format!("{}", y) } else { format!("{}/{:02}", MESES[m as usize - 1], y % 100) };
            text(&p, pos2(x, plot.bottom() + 8.0), Align2::CENTER_TOP, &label, mono(FS_LABEL - 1.0), if m == 1 { MUTED } else { FAINT });
            last_label = x;
        }
    }

    // Densidade: tiros somados em faixas de ~4 px.
    let bins = ((plot.width() / 4.0).floor() as i32).max(1);
    let per = (span / bins as f32).max(1.0);
    let mut sums: HashMap<(u32, i32), u32> = HashMap::new();
    for (&(t, d), &n) in &acc.days {
        *sums.entry((t, ((d - d0) as f32 / per) as i32)).or_insert(0) += n;
    }
    let peak = sums.values().copied().max().unwrap_or(1).max(1) as f32;
    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    let mut tip: Option<(String, String)> = None;
    let mut lane_y = plot.top();
    for (li, ps) in lanes.iter().enumerate() {
        let lane_h = heights[li];
        let lane = Rect::from_min_size(pos2(r.left(), lane_y), vec2(r.width(), lane_h));
        lane_y += lane_h;
        if li > 0 {
            p.line_segment([pos2(r.left() + S4, lane.top()), pos2(r.right() - S4, lane.top())], Stroke::new(1.0, with_alpha(LINE, 0.5)));
        }
        let base = lane.bottom() - 8.0;
        // O nome fica junto da linha das barras, também na faixa que cresceu.
        text_elided(&p, pos2(r.left() + S4, base - 31.0), &ps.pool.short_name, FontId::new(FS_LABEL, theme::strong()), TEXT, label_w - S3);
        text(&p, pos2(r.left() + S4, base - 13.0), Align2::LEFT_TOP, &tiros(ps.total), FontId::proportional(FS_LABEL - 1.0), MUTED);
        let bw = (plot.width() / bins as f32 - 1.0).max(1.0);
        for ((t, b), n) in &sums {
            if *t != ps.pool.pool_type {
                continue;
            }
            let x = plot.left() + plot.width() * ((*b as f32 * per) / span);
            let bh = ((*n as f32 / peak).sqrt() * 32.0).max(2.0);
            let br = Rect::from_min_max(pos2(x, base - bh), pos2(x + bw, base));
            p.rect_filled(br, 1.0, with_alpha(TEXT, 0.22));
            if hover_pos.is_some_and(|hp| br.expand2(vec2(1.0, lane_h)).intersect(lane).contains(hp)) {
                let (yy, mm) = civil_from_days(d0 + (*b as f32 * per) as i32);
                tip = Some((format!("{} · {}", ps.pool.short_name, tiros(*n)), format!("Por volta de {}/{}", MESES[mm as usize - 1], yy)));
            }
        }
        p.line_segment([pos2(plot.left(), base), pos2(plot.right(), base)], Stroke::new(1.0, LINE_STRONG));

        // As hastes primeiro: nenhuma passa por cima de um retrato.
        let place = |day: i32, at: usize| Rect::from_center_size(pos2(xof(day), base - d / 2.0 - 8.0 - at as f32 * (d + 2.0)), Vec2::splat(d));
        for (_, day, at) in &faces[li] {
            let c = place(*day, *at);
            p.line_segment([pos2(c.center().x, c.bottom()), pos2(c.center().x, base)], Stroke::new(1.0, LINE_STRONG));
        }
        for (k, (f, day, at)) in faces[li].iter().enumerate() {
            let c = place(*day, *at);
            let art = item_art(cx.store, &f.star.pull.resource_type, &f.star.pull.resource_id, &f.star.pull.name, false);
            let lost = f.star.fifty_fifty == Some(FiftyFifty::Lost);
            let resp = ui.interact(c, ui.scope_id().with(("convene_tl", ps.pool.pool_type, k)), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            let c = c.expand(3.0 * hov);
            paint_face(&p, &art, c, if lost { LAMENT } else { mix(LINE_STRONG, STAR, hov) }, 1.0);
            let (dd, _) = date_br(&f.star.pull.obtained_at);
            let mut t = format!("{} · {}\n{dd}", art.name, f.star.cost.map_or("custo desconhecido".to_string(), tiros));
            if let Some((l, _)) = fifty_label(f.star.fifty_fifty) {
                t.push_str(&format!(" · {l}"));
            }
            if resp.hovered() {
                tip = None;
            }
            if line_tip(resp, &t).clicked() {
                open_item(cx, ui.ctx(), &f.star.pull.resource_type, &f.star.pull.resource_id, c, if art.weapon { 0.0 } else { c.width() / 2.0 });
            }
        }
    }
    if let Some((title, body)) = tip {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), ui.scope_id().with("convene_tl_tip"), egui::PopupAnchor::Pointer).show(|ui| {
            tip_title(ui, &title, None);
            tip_body(ui, &body);
        });
    }
}

// --- Histórico ------------------------------------------------------------

/// Cartas de 4★/5★ no histórico; as 3★ viram um quadradinho (`DOT`) na mesma fileira.
const CARD: Vec2 = Vec2::new(40.0, 54.0);
const DOT: f32 = 10.0;
const FLOW_GAP: f32 = 4.0;

/// Posição de cada tiro numa fileira que quebra linha (relativa ao canto da fileira) e a altura.
fn flow_layout(slots: &[Slot], max_w: f32) -> (Vec<Rect>, f32) {
    let mut out = Vec::with_capacity(slots.len());
    let (mut x, mut y) = (0.0f32, 0.0f32);
    // Só com 3★ não há carta: a fileira tem a altura dos quadradinhos.
    let row = if slots.iter().any(|sl| sl.rarity >= 4) { CARD.y } else { DOT };
    for sl in slots {
        let w = if sl.rarity >= 4 { CARD.x } else { DOT };
        if x > 0.0 && x + w > max_w {
            x = 0.0;
            y += row + 6.0;
        }
        out.push(if sl.rarity >= 4 { Rect::from_min_size(pos2(x, y), CARD) } else { Rect::from_min_size(pos2(x, y + (row - DOT) / 2.0), Vec2::splat(DOT)) });
        x += w + FLOW_GAP;
    }
    (out, if slots.is_empty() { 0.0 } else { y + row })
}

/// Largura da fileira sem quebra.
fn flow_width(slots: &[Slot]) -> f32 {
    (slots.iter().map(|sl| if sl.rarity >= 4 { CARD.x } else { DOT } + FLOW_GAP).sum::<f32>() - FLOW_GAP).max(0.0)
}

/// Pinta a fileira com o canto em `origin`: cada tiro tem tooltip e abre a ficha no clique.
#[allow(clippy::too_many_arguments)]
fn flow_paint(ui: &egui::Ui, cx: &mut Ctx, acc: &Account, pool_type: u32, slots: &[Slot], rects: &[Rect], origin: Pos2, salt: (&'static str, u64)) {
    let pool = acc.pool(pool_type).map_or(String::new(), |p| p.short_name.clone());
    for (k, (sl, r)) in slots.iter().zip(rects).enumerate() {
        let r = r.translate(origin.to_vec2());
        if !ui.is_rect_visible(r) {
            continue;
        }
        let resp = ui.interact(r.expand(if sl.rarity >= 4 { 0.0 } else { 2.0 }), ui.scope_id().with((salt, k)), Sense::click());
        if sl.rarity >= 4 {
            paint_slot(ui, cx.store, sl, r, resp.hovered());
        } else {
            ui.painter().rect_filled(r, 2.0, if resp.hovered() { MUTED } else { CELL3 });
        }
        let art = item_art(cx.store, &sl.kind, &sl.resource_id, &sl.name, false);
        let (d, t) = date_br(&sl.time);
        let resp = line_tip(resp, &format!("{} · {}★\nPity naquele tiro: {}\n{pool} · {d} {t}, hora do servidor", art.name, sl.rarity, sl.pity));
        if resp.clicked() {
            let from = if art.weapon { r.shrink(r.width() * 0.12) } else { Rect::from_min_size(r.min, Vec2::splat(r.width())) };
            open_item(cx, ui.ctx(), &sl.kind, &sl.resource_id, from, 6.0);
        }
    }
}

fn slot_matches(store: &Store, sl: &Slot, q: &str) -> bool {
    q.is_empty() || fold(&sl.name).contains(q) || fold(&item_art(store, &sl.kind, &sl.resource_id, &sl.name, false).name).contains(q)
}

/// Marca o começo de cada mês na régua (a lista vem do mais novo para o mais antigo).
fn mark_month(s: &mut ConveneState, last: &mut String, time: &str, y: f32) {
    let ym = time.get(..7).unwrap_or("");
    if ym.is_empty() || ym == last.as_str() {
        return;
    }
    let (yy, mm) = (ym.get(..4).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0), ym.get(5..7).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1));
    s.marks.push(Mark { y, month: mm.clamp(1, 12) - 1, year: yy });
    *last = ym.to_string();
}

/// Degradê para a cor do fundo na borda de uma rolagem: o conteúdo some, sem corte seco.
fn edge_fade(p: &egui::Painter, rect: Rect, top: bool, h: f32) {
    let r = if top { Rect::from_min_size(rect.min, vec2(rect.width(), h)) } else { Rect::from_min_max(pos2(rect.left(), rect.bottom() - h), rect.max) };
    let (solid, clear) = (BASE, with_alpha(BASE, 0.0));
    let (ct, cb) = if top { (solid, clear) } else { (clear, solid) };
    let mut m = egui::Mesh::default();
    for (pos, c) in [(r.left_top(), ct), (r.right_top(), ct), (r.right_bottom(), cb), (r.left_bottom(), cb)] {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

fn mark_five(s: &mut ConveneState, store: &Store, kind: &str, rid: &str, name: &str, lost: bool, y: f32) {
    let art = item_art(store, kind, rid, name, false);
    s.five_marks.push(FiveMark { y, art, lost });
}

/// Barra presa no topo do histórico: vista, raridade, busca, banners e a contagem.
fn history_toolbar(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
    // Em cima, como ver; embaixo, o que filtrar.
    let narrow = ui.available_width() < 500.0;
    let views = |ui: &mut egui::Ui, s: &mut ConveneState| {
        const VIEWS: [HView; 3] = [HView::Segs, HView::Multis, HView::Table];
        let at = VIEWS.iter().position(|v| *v == s.hview).unwrap_or(0);
        if let Some(i) = segmented(ui, "convene_view", &["Trechos de pity", "Multis por dia", "Tabela"], at) {
            s.hview = VIEWS[i];
            s.anim = None;
        }
        // Os trechos mostram todos os tiros: raridade só filtra as outras duas vistas.
        if s.hview != HView::Segs {
            const RARS: [Rar; 3] = [Rar::Four, Rar::Five, Rar::All];
            ui.add_space(S2);
            let at = RARS.iter().position(|v| *v == s.rar).unwrap_or(0);
            if let Some(i) = segmented(ui, "convene_rar", &["4★ e 5★", "Só 5★", "Todos"], at) {
                s.rar = RARS[i];
            }
        }
    };
    let clear = |ui: &mut egui::Ui, s: &mut ConveneState| {
        if s.filtered() {
            ui.add_space(S2);
            if link(ui, &with_icon(theme::icon::X, "Limpar filtros")).clicked() {
                s.clear_filters();
            }
        }
    };
    if narrow {
        // No celular a linha corre para o lado, sem a contagem: o topo já conta os tiros.
        egui::ScrollArea::horizontal().id_salt("convene_views").show(ui, |ui| {
            ui.horizontal(|ui| {
                views(ui, s);
                clear(ui, s);
            });
        });
    } else {
        ui.horizontal(|ui| {
            views(ui, s);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(&s.count_label).size(FS_LABEL).color(MUTED));
                clear(ui, s);
            });
        });
    }
    ui.horizontal(|ui| {
        search_field(ui, &mut s.query, "Buscar item", 200.0);
        ui.add_space(S2);
        egui::ScrollArea::horizontal().id_salt("convene_pool_chips").show(ui, |ui| {
            ui.horizontal(|ui| {
                if chip(ui, cx.store, s.f_pool.is_none(), None, None, "Todos os banners", None).clicked() {
                    s.f_pool = None;
                }
                for ps in &acc.stats {
                    let on = s.f_pool == Some(ps.pool.pool_type);
                    if chip(ui, cx.store, on, None, None, &ps.pool.short_name, Some(ps.total as usize)).clicked() {
                        s.f_pool = if on { None } else { Some(ps.pool.pool_type) };
                    }
                }
            });
        });
    });
}

/// A aba Histórico: a vista escolhida, com as marcas da régua de meses.
fn history_list(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, origin: f32) {
    s.marks.clear();
    s.five_marks.clear();
    pool_strip(ui, s, acc);
    let q = fold(s.query.trim());
    match s.hview {
        HView::Segs => segs_view(ui, cx, s, acc, &q, origin, false),
        HView::Multis => multis_view(ui, cx, s, acc, &q, origin),
        HView::Table => table_view(ui, cx, s, acc, &q, origin),
    }
}

fn nothing_found(ui: &mut egui::Ui, s: &mut ConveneState) {
    let clear = theme::panel_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_filtered(ui, "Nada com esses filtros", "Nenhum tiro guardado combina com o banner, a raridade e a busca.")
        })
        .inner;
    if clear {
        s.clear_filters();
        // Uma conta só com 3★ ficaria vazia de novo em "4★ e 5★".
        s.rar = Rar::All;
    }
}

/// Trechos de pity, do mais recente. `compact`: a versão do painel ao lado do Pity (sem régua).
#[allow(clippy::too_many_arguments)]
fn segs_view(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, q: &str, origin: f32, compact: bool) {
    let segs: Vec<&Seg> = acc
        .segs
        .iter()
        .filter(|g| s.f_pool.is_none_or(|t| g.pool_type == t))
        .filter(|g| q.is_empty() || g.slots.iter().any(|sl| slot_matches(cx.store, sl, q)))
        // No painel ao lado, o trecho em andamento já está no card do banner.
        .filter(|g| !compact || g.five.is_some())
        .collect();
    if !compact {
        let pulls: usize = segs.iter().map(|g| g.slots.len()).sum();
        s.count_label = format!("{} · {}", plural(segs.len(), "trecho", "trechos"), tiros(pulls as u32));
    }
    if segs.is_empty() {
        if compact {
            // Aqui não há filtro para limpar: o banner só não teve 5★ ainda.
            ui.label(RichText::new("Nenhuma 5★ nos tiros guardados deste banner.").size(FS_CONTROL).color(MUTED));
        } else {
            nothing_found(ui, s);
        }
        return;
    }
    // O painel mostra só as 5★ mais recentes; o resto fica a um clique, na aba.
    const SIDE_MAX: usize = 8;
    let more = if compact { segs.len().saturating_sub(SIDE_MAX) } else { 0 };
    let mut last = String::new();
    let mut keys = (!compact).then(|| ListKeys::begin(ui, "convene_segs"));
    for (i, g) in segs.iter().enumerate().take(if compact { SIDE_MAX } else { usize::MAX }) {
        let (r, resp) = seg_row(ui, cx, s, acc, g, compact);
        if let Some(k) = &mut keys {
            k.item(ui, i as u32, &resp);
        }
        if !compact {
            mark_month(s, &mut last, g.last_time(), r.top() - origin);
            if let Some(f) = &g.five {
                mark_five(s, cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, f.fifty_fifty == Some(FiftyFifty::Lost), r.top() - origin);
            }
        }
        ui.add_space(6.0);
    }
    if let Some(k) = keys {
        k.end(ui.ctx());
    }
    if more > 0 {
        let label = if more == 1 { "Ver a outra 5★ no Histórico".to_string() } else { format!("Ver as outras {more} 5★ no Histórico") };
        if link(ui, &format!("{label} {}", theme::icon::ARROW_RIGHT)).clicked() {
            s.go(Sec::History);
        }
    }
}

/// Um trecho: retrato da 5★ (ou o pity de agora), nome, banner e datas, a faixa de tiros e o
/// custo. Abre com um clique e mostra os tiros (3★ em ponto, 4★/5★ em carta).
fn seg_row(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, g: &Seg, compact: bool) -> (Rect, Response) {
    let w = ui.available_width();
    // No celular, a mesma linha apertada do painel ao lado do Pity: sobra lugar para o nome.
    let compact = compact || w < 480.0;
    let open = s.open_segs.contains(&g.key);
    let head = if compact { 60.0 } else { 72.0 };
    let pad = if compact { S3 } else { S4 };
    let (rects, fh) = if open { flow_layout(&g.slots, w - 2.0 * pad) } else { (vec![], 0.0) };
    let h = head + if open { fh + pad } else { 0.0 };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let hr = Rect::from_min_size(r.min, vec2(w, head));
    // Antes de pular o que está fora da vista: é para onde as setas andam.
    let resp = ui.interact(hr, ui.scope_id().with(("convene_seg", g.key)), Sense::click());
    if !ui.is_rect_visible(r) {
        return (r, resp);
    }
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let p = ui.painter_at(r);
    let five = g.five.as_ref();
    let lost = five.is_some_and(|f| f.fifty_fifty == Some(FiftyFifty::Lost));
    let accent = match five {
        Some(_) if lost => LAMENT,
        Some(_) => rarity_color(5),
        None => STAR,
    };
    p.rect(r, CornerRadius::same(R_PANEL), mix(PANEL, CONTROL, 0.5 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
    let art = five.map(|f| item_art(cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, false));

    // Fundo: a arte da 5★ surge pela direita do cabeçalho.
    if let Some(a) = &art {
        let zone = Rect::from_min_max(pos2(hr.right() - hr.width().min(520.0) * 0.55, hr.top() + 1.0), hr.max - vec2(1.0, 1.0));
        let (uri, focus) = match (&a.card, &a.face) {
            (Some(c), _) if !a.weapon => (Some(c), vec2(0.5, 0.18)),
            (_, f) => (f.as_ref(), vec2(0.5, 0.5)),
        };
        if let Some(uri) = uri {
            let tint = with_alpha(Color32::WHITE, if a.weapon { 0.22 } else { 0.30 } + 0.12 * hov);
            art_mesh(&p, uri, zone, focus, tint, R_PANEL as f32 - 1.0, 0.75, 0.0);
        }
        // Véu atrás do custo, para o número ler bem sobre a arte.
        let veil = Rect::from_min_max(pos2(hr.right() - 150.0, hr.top() + 1.0), hr.max - vec2(1.0, 1.0));
        theme::gradient_rounded(&p, veil, R_PANEL - 1, with_alpha(PANEL, 0.0), with_alpha(PANEL, 0.8), true);
    }

    // Retrato da 5★ ou, no trecho em andamento, o pity de agora.
    let d = if compact { 36.0 } else { 44.0 };
    let pc = Rect::from_min_size(pos2(r.left() + pad, hr.center().y - d / 2.0), Vec2::splat(d));
    match &art {
        Some(a) => paint_face(&p, a, pc, if lost { LAMENT } else { LINE_STRONG }, 1.0),
        None => {
            p.circle(pc.center(), d / 2.0, CONTROL, Stroke::new(1.5, LINE_STRONG));
            theme::paint_icon(&p, pc.center(), theme::icon::ELLIPSIS, 16.0, STAR);
        }
    }

    // Custo à direita (o primeiro trecho de cada banner pode ter começado antes do histórico).
    let n = g.slots.len();
    let partial = g.key.1 == 0;
    let chev = text(&p, pos2(r.right() - pad, hr.center().y), Align2::RIGHT_CENTER, if open { theme::icon::CHEVRON_DOWN } else { theme::icon::CHEVRON_RIGHT }, FontId::new(14.0, theme::icons()), if resp.hovered() { STAR } else { MUTED });
    let rx = chev.left() - S3;
    let hard = acc.pool(g.pool_type).map_or(80, |p| p.hard_pity).max(1) as usize;
    // Saiu antes da metade do pity máximo: o número fica dourado.
    let lucky = five.is_some() && !partial && n * 2 <= hard;
    let cost = text(&p, pos2(rx, hr.top() + if compact { 10.0 } else { 14.0 }), Align2::RIGHT_TOP, &format!("{}{n}", if partial { "≥" } else { "" }), num(if compact { 18.0 } else { 22.0 }), if lucky { rarity_color(5) } else { STAR });
    // O app só sabe até a última importação: passado um dia, diz de quando é o número.
    let read = acc.last_import.as_ref().map(|l| l.imported_at).filter(|t| now_unix() - t >= 86_400);
    let unit = match (five.is_some(), lucky) {
        (false, _) if compact => "tiros".to_string(),
        (false, _) => read.map_or("tiros até agora".to_string(), |t| format!("tiros, lidos {}", ago(t.max(0) as u64))),
        (true, true) => "tiros · cedo".to_string(),
        (true, false) => "tiros".to_string(),
    };
    text(&p, pos2(rx, cost.bottom() + 1.0), Align2::RIGHT_TOP, &unit, FontId::proportional(11.0), if lucky { with_alpha(rarity_color(5), 0.8) } else { FAINT });
    let info_w = if compact { 70.0 } else { 130.0 };

    // Nome, banner e datas, e a faixa de tiros (um traço por tiro).
    let x0 = pc.right() + S3;
    let tw = (rx - info_w - x0).max(40.0);
    let title = art.as_ref().map_or("Em andamento".to_string(), |a| a.name.clone());
    let tr = text_elided(&p, pos2(x0, hr.top() + if compact { 9.0 } else { 12.0 }), &title, FontId::new(if compact { FS_LABEL } else { FS_BODY }, theme::strong()), if five.is_some() { STAR } else { MUTED }, tw);
    if let (false, Some((label, col))) = (compact, five.and_then(|f| fifty_label(f.fifty_fifty))) {
        text(&p, pos2(tr.right() + S3, tr.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), col);
    }
    let pool = acc.pool(g.pool_type).map_or(String::new(), |p| p.short_name.clone());
    let (d1, d2) = (date_br(g.first_time()).0, date_br(g.last_time()).0);
    let dates = if d1 == d2 { d1 } else { format!("{d1} – {d2}") };
    let sub = if compact && s.f_pool.is_some() { dates } else { format!("{pool} · {dates}") };
    text_elided(&p, pos2(x0, tr.bottom() + 2.0), &sub, FontId::proportional(11.0), FAINT, tw);
    // Pista de sorte: a escala inteira até o pity máximo. Pista curta = 5★ cedo. O resto fica
    // apagado, com a marca do máximo no fim; no trecho em andamento, o próximo tiro pulsa.
    let sy = hr.bottom() - if compact { 13.0 } else { 16.0 };
    let (before, total) = seg_span(n, hard, partial, five.is_some());
    let cw = tw / total as f32;
    let ch = 6.0;
    // `k` conta a partir do primeiro tiro guardado.
    let cell = |k: usize| Rect::from_min_size(pos2(x0 + (before + k) as f32 * cw, sy), vec2((cw - 1.0).max(1.0), ch));
    for k in n..total - before {
        p.rect_filled(cell(k), 1.0, with_alpha(CELL3, 0.28));
    }
    // Tiros de antes do histórico: uma faixa contínua e tracejada, sem contar um por um.
    if before > 0 {
        let gone = Rect::from_min_size(pos2(x0, sy), vec2((before as f32 * cw - 2.0).max(2.0), ch));
        p.rect_filled(gone, 1.0, with_alpha(CELL3, 0.16));
        p.extend(egui::Shape::dashed_line(&[gone.left_center(), gone.right_center()], Stroke::new(1.0, with_alpha(MUTED, 0.45)), 3.0, 3.0));
        let body = if five.is_some() {
            format!("Há {} guardados até esta 5★. Os de antes já tinham saído do histórico do jogo na primeira importação: podem ser até {}.", tiros(n as u32), before)
        } else {
            "Este trecho já estava em andamento no primeiro tiro guardado: o pity de verdade pode ser maior.".to_string()
        };
        rich_tip(ui.interact(gone.expand2(vec2(0.0, 5.0)), ui.scope_id().with(("convene_seg_gone", g.key)), Sense::hover()), None, "Começou antes do histórico", &body, None);
    }
    for (k, sl) in g.slots.iter().enumerate() {
        let col = match sl.rarity {
            5 => accent,
            4 => rarity_color(4),
            _ => CELL3,
        };
        // A 4★ é um traço mais alto, como na régua do topo.
        p.rect_filled(cell(k).expand2(vec2(0.0, if sl.rarity == 4 { 2.0 } else { 0.0 })), 1.0, col);
    }
    let end = pos2(x0 + total as f32 * cw, sy + ch / 2.0);
    if let Some(last) = (n > 0).then(|| cell(n - 1)) {
        if five.is_some() {
            // A 5★ no fim da pista: um losango.
            let c = pos2(last.center().x, last.center().y);
            let dm = 5.0;
            p.add(egui::Shape::convex_polygon(vec![c + vec2(0.0, -dm), c + vec2(dm, 0.0), c + vec2(0.0, dm), c + vec2(-dm, 0.0)], accent, Stroke::NONE));
        } else if before + n < total {
            let t = crate::motion::beacon(ui.ctx(), ui.scope_id().with(("convene_seg_next", g.key)));
            p.rect_stroke(cell(n).expand(1.0), 1.5, Stroke::new(1.0, with_alpha(TEXT, 0.35 + 0.5 * t)), egui::StrokeKind::Outside);
        }
    }
    p.line_segment([end + vec2(2.0, -6.0), end + vec2(2.0, 6.0)], Stroke::new(1.0, LINE_STRONG));
    if !compact {
        text(&p, end + vec2(6.0, 0.0), Align2::LEFT_CENTER, &hard.to_string(), mono(FS_LABEL - 1.0), FAINT);
    }

    if resp.clicked() && !s.open_segs.remove(&g.key) {
        s.open_segs.insert(g.key);
    }
    // O retrato abre a ficha (registrado depois do cabeçalho: fica por cima no clique).
    if let (Some(f), Some(a)) = (five, &art) {
        let pr = action_tip(ui.interact(pc, ui.scope_id().with(("convene_seg_face", g.key)), Sense::click()), &format!("Abrir a ficha de {}", a.name), None);
        if pr.clicked() {
            open_item(cx, ui.ctx(), &f.pull.resource_type, &f.pull.resource_id, pc, if a.weapon { 0.0 } else { d / 2.0 });
        }
    }
    if open {
        let key = ((g.key.0 as u64) << 32) | g.key.1 as u64;
        flow_paint(ui, cx, acc, g.pool_type, &g.slots, &rects, pos2(r.left() + pad, r.top() + head), ("convene_seg_slot", key));
    }
    (r, resp)
}

/// A pista de um trecho em traços: quantos vêm antes dos tiros guardados e o tamanho dela inteira.
///
/// Um trecho que começou antes do histórico (`partial`) tem tiros que ninguém guardou. Fechado
/// numa 5★, eles são no máximo o que falta para o pity máximo, e a 5★ encosta no fim da pista;
/// em andamento, só uma ponta mostra que houve algo antes (o resto ainda está por vir).
fn seg_span(n: usize, hard: usize, partial: bool, closed: bool) -> (usize, usize) {
    const TIP: usize = 6;
    let total = hard.max(n);
    let room = total - n;
    let before = match (partial, closed) {
        (false, _) => 0,
        (true, true) => room,
        (true, false) => room.min(TIP),
    };
    (before, total)
}

/// Multis de cada dia, lado a lado (quebrando linha), com o dia como cabeçalho.
fn multis_view(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, q: &str, origin: f32) {
    let min = s.rar.min();
    let shown: Vec<&Multi> = acc
        .multis
        .iter()
        .filter(|m| s.f_pool.is_none_or(|t| m.pool_type == t))
        .filter(|m| min == 0 || m.slots.iter().any(|sl| sl.rarity >= min))
        .filter(|m| q.is_empty() || m.slots.iter().any(|sl| slot_matches(cx.store, sl, q)))
        .collect();
    let pulls: usize = shown.iter().map(|m| m.slots.len()).sum();
    s.count_label = format!("{} em {}", tiros(pulls as u32), plural(shown.len(), "grupo", "grupos"));
    if shown.is_empty() {
        nothing_found(ui, s);
        return;
    }
    let w = ui.available_width();
    let (pad, gap) = (10.0, 8.0);
    let mut last = String::new();
    let mut i = 0;
    while i < shown.len() {
        let day = shown[i].time.get(..10).unwrap_or("");
        let mut j = i;
        while j < shown.len() && shown[j].time.get(..10).unwrap_or("") == day {
            j += 1;
        }
        let group = &shown[i..j];
        let (hr, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        mark_month(s, &mut last, day, hr.top() - origin);
        if ui.is_rect_visible(hr) {
            let p = ui.painter_at(hr);
            let n: usize = group.iter().map(|m| m.slots.len()).sum();
            let dr = text(&p, pos2(hr.left(), hr.center().y), Align2::LEFT_CENTER, &date_br(&group[0].time).0, FontId::new(FS_LABEL, theme::strong()), TEXT);
            let nr = text(&p, pos2(dr.right() + 8.0, hr.center().y), Align2::LEFT_CENTER, &if i == 0 { format!("{} · hora do servidor", tiros(n as u32)) } else { tiros(n as u32) }, FontId::proportional(11.0), FAINT);
            p.line_segment([pos2(nr.right() + S3, hr.center().y), pos2(hr.right(), hr.center().y)], Stroke::new(1.0, with_alpha(LINE, 0.6)));
        }
        // Cada multi é um bloco do tamanho dos seus tiros; os blocos se encaixam na largura.
        let mut blocks: Vec<(Rect, Vec<Rect>)> = vec![];
        let (mut x, mut y, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
        for m in group {
            let inner = flow_width(&m.slots).min(w - 2.0 * pad);
            let (rects, fh) = flow_layout(&m.slots, inner + 0.5);
            let bw = inner.max(132.0) + 2.0 * pad;
            let bh = 20.0 + fh + 2.0 * pad;
            if x > 0.0 && x + bw > w {
                x = 0.0;
                y += row_h + gap;
                row_h = 0.0;
            }
            blocks.push((Rect::from_min_size(pos2(x, y), vec2(bw, bh)), rects));
            x += bw + gap;
            row_h = row_h.max(bh);
        }
        let (area, _) = ui.allocate_exact_size(vec2(w, y + row_h), Sense::hover());
        for (k, (m, (br, rects))) in group.iter().zip(&blocks).enumerate() {
            let br = br.translate(area.min.to_vec2());
            let five = m.slots.iter().find(|sl| sl.rarity == 5);
            if let Some(f) = five {
                mark_five(s, cx.store, &f.kind, &f.resource_id, &f.name, false, br.top() - origin);
            }
            if !ui.is_rect_visible(br) {
                continue;
            }
            let p = ui.painter_at(br);
            // A carta da 5★ já é dourada; o bloco dela só fica um tom mais claro.
            let (fill, edge) = if five.is_some() { (CONTROL, LINE_STRONG) } else { (PANEL, LINE) };
            p.rect(br, CornerRadius::same(R_PANEL), fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
            let pool = acc.pool(m.pool_type).map_or(String::new(), |p| p.short_name.clone());
            let (_, t) = date_br(&m.time);
            let label = match (m.single, m.slots.len()) {
                (true, 1) => format!("{t} · {pool} · tiro único"),
                (true, n) => {
                    let first = date_br(&m.slots[0].time).1;
                    let span = if first == t { t.clone() } else { format!("{first}–{t}") };
                    format!("{span} · {pool} · {n} avulsos")
                }
                _ => format!("{t} · {pool}"),
            };
            text_elided(&p, pos2(br.left() + pad, br.top() + pad - 2.0), &label, FontId::proportional(11.0), MUTED, br.width() - 2.0 * pad);
            flow_paint(ui, cx, acc, m.pool_type, &m.slots, rects, pos2(br.left() + pad, br.top() + pad + 18.0), ("convene_ms", (i + k) as u64));
        }
        ui.add_space(S4);
        i = j;
    }
}

/// Uma linha por tiro, do mais novo; só as linhas visíveis são desenhadas.
fn table_view(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, q: &str, origin: f32) {
    let min = s.rar.min();
    let rows: Vec<(&Multi, &Slot)> = acc
        .multis
        .iter()
        .filter(|m| s.f_pool.is_none_or(|t| m.pool_type == t))
        .flat_map(|m| m.slots.iter().rev().map(move |sl| (m, sl)))
        .filter(|(_, sl)| sl.rarity >= min)
        .filter(|(_, sl)| slot_matches(cx.store, sl, q))
        .collect();
    s.count_label = tiros(rows.len() as u32);
    if rows.is_empty() {
        nothing_found(ui, s);
        return;
    }
    let w = ui.available_width();
    let (rh, head) = (30.0, 30.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, head + rh * rows.len() as f32), Sense::hover());
    let mut last = String::new();
    for (k, (_, sl)) in rows.iter().enumerate() {
        let y = r.top() + head + k as f32 * rh;
        mark_month(s, &mut last, &sl.time, y - origin);
        if sl.rarity == 5 {
            mark_five(s, cx.store, &sl.kind, &sl.resource_id, &sl.name, false, y - origin);
        }
    }
    let p = ui.painter_at(r);
    p.rect(r, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let cols = [r.left() + S4, r.left() + S4 + 140.0, r.left() + w * 0.58, r.left() + w * 0.78];
    let hy = r.top() + head / 2.0;
    for (x, label) in cols.iter().zip(["Hora do servidor", "Item", "Banner", "Raridade"]) {
        text(&p, pos2(*x, hy), Align2::LEFT_CENTER, label, FontId::proportional(11.0), FAINT);
    }
    text(&p, pos2(r.right() - S4, hy), Align2::RIGHT_CENTER, "Pity", FontId::proportional(11.0), FAINT);
    p.line_segment([pos2(r.left(), r.top() + head), pos2(r.right(), r.top() + head)], Stroke::new(1.0, LINE));
    let clip = ui.clip_rect();
    // Algumas linhas além da vista, para a seta ter para onde andar nas bordas.
    const PAST: usize = 3;
    let k0 = (((clip.top() - r.top() - head) / rh).floor().max(0.0) as usize).saturating_sub(PAST);
    let k1 = (((clip.bottom() - r.top() - head) / rh).ceil().max(0.0) as usize + PAST).min(rows.len());
    let mut keys = ListKeys::begin(ui, "convene_rows");
    for (k, (m, sl)) in rows.iter().enumerate().take(k1).skip(k0) {
        let row = Rect::from_min_size(pos2(r.left() + 1.0, r.top() + head + k as f32 * rh), vec2(w - 2.0, rh));
        let resp = ui.interact(row, ui.scope_id().with(("convene_row", k)), Sense::click());
        keys.item(ui, k as u32, &resp);
        if sl.rarity == 5 {
            p.rect_filled(row, 0.0, with_alpha(rarity_color(5), 0.07));
        } else if resp.hovered() {
            p.rect_filled(row, 0.0, with_alpha(ACTIVE, 0.6));
        }
        let cy = row.center().y;
        let (d, t) = date_br(&sl.time);
        text(&p, pos2(cols[0], cy), Align2::LEFT_CENTER, &format!("{d} {t}"), mono(11.0), FAINT);
        let art = item_art(cx.store, &sl.kind, &sl.resource_id, &sl.name, false);
        let ir = Rect::from_center_size(pos2(cols[1] + 11.0, cy), Vec2::splat(22.0));
        if art.weapon {
            paint_weapon(&p, &art, ir, 1.0);
        } else if let Some(uri) = &art.face {
            assets::paint(&p, uri, ir, Fit::Cover, vec2(0.5, 0.0), 11.0, Color32::WHITE);
        }
        let col = match sl.rarity {
            5 => rarity_color(5),
            4 => rarity_color(4),
            _ => TEXT,
        };
        text_elided(&p, pos2(cols[1] + 30.0, cy - 8.0), &art.name, FontId::proportional(FS_LABEL), col, cols[2] - cols[1] - 40.0);
        let pool = acc.pool(m.pool_type).map_or(String::new(), |p| p.short_name.clone());
        text(&p, pos2(cols[2], cy), Align2::LEFT_CENTER, &pool, FontId::proportional(FS_LABEL), MUTED);
        text(&p, pos2(cols[3], cy), Align2::LEFT_CENTER, &format!("{}★", sl.rarity), mono(FS_LABEL), col);
        text(&p, pos2(r.right() - S4, cy), Align2::RIGHT_CENTER, &sl.pity.to_string(), mono(FS_LABEL), if sl.rarity >= 4 { col } else { MUTED });
        if action_tip(resp, "Abrir a ficha", None).clicked() {
            open_item(cx, ui.ctx(), &sl.kind, &sl.resource_id, ir, if art.weapon { 0.0 } else { 11.0 });
        }
    }
    keys.end(ui.ctx());
}

/// Régua de meses ao lado do histórico: meses, 5★ e a parte visível. Clique ou arraste para ir.
fn month_rail(ui: &mut egui::Ui, s: &mut ConveneState, rail: Rect, now: f64) {
    if s.content_h <= 0.0 || s.marks.is_empty() || rail.height() < 80.0 {
        return;
    }
    // Só a lista entra na régua (o hero e as barras ficam de fora).
    let lo = s.marks.first().map_or(0.0, |m| m.y).min(s.five_marks.first().map_or(f32::MAX, |f| f.y));
    let hi = (s.content_h - 64.0).max(lo + 1.0);
    // Folga no topo para o ano do primeiro mês.
    let (top, bot) = (rail.top() + 26.0, rail.bottom() - 12.0);
    let yof = |cy: f32| top + (bot - top) * ((cy - lo) / (hi - lo)).clamp(0.0, 1.0);
    let cyof = |y: f32| lo + (y - top) / (bot - top) * (hi - lo);
    let header = HERO_MIN + NAV_H + TOOL_H;
    let overlay = (s.hero - s.scroll_y).clamp(HERO_MIN, s.hero.max(HERO_MIN)) + NAV_H + TOOL_H;
    let (vis0, vis1) = (s.scroll_y + overlay, s.scroll_y + s.view_h);
    let p = ui.painter_at(rail);
    let lx = rail.left() + 36.0;
    let hover = ui.ctx().pointer_hover_pos().filter(|hp| rail.contains(*hp));

    // Parte visível: um véu leve e o trecho da linha aceso (sem caixa).
    let (v0, v1) = (yof(vis0), yof(vis1).max(yof(vis0) + 10.0));
    p.rect_filled(Rect::from_min_max(pos2(rail.left(), v0 - 3.0), pos2(rail.right(), v1 + 3.0)), R_CONTROL, with_alpha(STAR, 0.035));
    p.line_segment([pos2(lx, top), pos2(lx, bot)], Stroke::new(1.0, LINE));
    p.line_segment([pos2(lx, v0), pos2(lx, v1)], Stroke::new(2.0, with_alpha(STAR, 0.7)));

    // Meses: o que está no topo da tela fica claro; o ano aparece quando muda.
    let cur = s.marks.iter().rposition(|m| m.y <= vis0 + 1.0).unwrap_or(0);
    let mut last = f32::MIN;
    let mut year = i32::MIN;
    for (k, m) in s.marks.iter().enumerate() {
        let y = yof(m.y);
        let on = k == cur;
        p.circle_filled(pos2(lx, y), if on { 3.0 } else { 2.0 }, if on { STAR } else { LINE_STRONG });
        let new_year = m.year != year;
        let need = if new_year { 26.0 } else { 15.0 };
        if y - last >= need || on {
            if new_year {
                text(&p, pos2(lx - 9.0, y - 13.0), Align2::RIGHT_CENTER, &m.year.to_string(), mono(FS_LABEL - 1.0), FAINT);
                year = m.year;
            }
            text(&p, pos2(lx - 9.0, y), Align2::RIGHT_CENTER, MESES[m.month], FontId::new(11.0, if on { theme::strong() } else { FontFamily::Proportional }), if on { STAR } else { MUTED });
            last = y;
        }
    }

    // 5★: retratos à direita da linha. Quando ficam juntos, vão para o lado (até três pistas)
    // em vez de descer, para o retrato ficar na altura do mês dele.
    let d = 16.0;
    let gap = d + 2.0;
    let mut lanes = [f32::MIN; 3];
    let mut hit: Option<(usize, Pos2)> = None;
    let mut placed = Vec::with_capacity(s.five_marks.len());
    for f in &s.five_marks {
        let y0 = yof(f.y);
        let lane = lanes.iter().position(|l| y0 - l >= gap).unwrap_or_else(|| (0..3).min_by(|a, b| lanes[*a].total_cmp(&lanes[*b])).unwrap_or(0));
        let y = y0.max(lanes[lane] + gap);
        lanes[lane] = y;
        placed.push((y0, pos2(lx + 15.0 + lane as f32 * (d + 3.0), y)));
    }
    for (k, (f, (y0, c))) in s.five_marks.iter().zip(&placed).enumerate() {
        let hov = hover.is_some_and(|hp| hp.distance(*c) <= d / 2.0 + 2.0);
        if hov {
            hit = Some((k, *c));
        }
        let r = if hov { d / 2.0 + 2.0 } else { d / 2.0 };
        let ring = if f.lost { LAMENT } else { rarity_color(5) };
        p.line_segment([pos2(lx, *y0), pos2(c.x - r, c.y)], Stroke::new(1.0, with_alpha(ring, 0.35)));
        paint_face(&p, &f.art, Rect::from_center_size(*c, Vec2::splat(2.0 * r)), ring, 1.0);
    }

    // Guia sob o ponteiro.
    if let (Some(hp), None) = (hover, hit) {
        if (top..=bot).contains(&hp.y) {
            p.line_segment([pos2(rail.left() + 6.0, hp.y), pos2(rail.right() - 6.0, hp.y)], Stroke::new(1.0, with_alpha(TEXT, 0.25)));
        }
    }

    // Fora da ordem do Tab: pelo teclado, as setas já andam pela lista.
    let resp = ui.interact(rail, ui.scope_id().with("convene_month_rail"), Sense::CLICK | Sense::DRAG);
    let resp = match hit {
        Some((k, _)) => action_tip(resp, &format!("Ir até {}", s.five_marks[k].art.name), None),
        None => action_tip(resp, "Clique ou arraste para ir a um mês", None),
    };
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.clicked() || resp.dragged() {
            let cy = match (resp.clicked(), hit) {
                (true, Some((k, _))) => s.five_marks[k].y,
                _ => cyof(pos.y),
            };
            let target = (cy - header - S3).clamp(0.0, s.max_scroll.max(0.0));
            if resp.dragged() {
                s.anim = Some((target, target, 0.0));
            } else {
                s.scroll_to(target, now);
            }
        }
    }
}

/// Painel ao lado do Pity (tela larga): os trechos do banner escolhido nos cards, na hora.
fn side_history(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    let title = s.f_pool.and_then(|t| acc.pool(t)).map_or("Histórico · todos os banners".to_string(), |p| format!("Histórico · {}", p.short_name));
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().color(STAR));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_small(ui, &format!("Abrir a aba {}", theme::icon::ARROW_RIGHT), Btn::Ghost, true).clicked() {
                s.go(Sec::History);
            }
            if s.f_pool.is_some() && icon_btn(ui, theme::icon::X, "Todos os banners", None, true).clicked() {
                s.f_pool = None;
            }
        });
    });
    ui.label(RichText::new("As últimas 5★ e quantos tiros cada uma custou. Clique para ver os tiros.").size(11.0).color(FAINT));
    ui.add_space(S2);
    // Na mesma rolagem da página (sem uma segunda barra de rolagem ao lado).
    segs_view(ui, cx, s, acc, "", 0.0, true);
}

/// Banner escolhido: a faixa diz qual é e o estado dele, e desfaz o filtro.
fn pool_strip(ui: &mut egui::Ui, s: &mut ConveneState, acc: &Account) {
    if let Some(ps) = s.f_pool.and_then(|t| acc.stats.iter().find(|p| p.pool.pool_type == t)) {
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let p = ui.painter_at(strip);
        p.rect(strip, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
        let cy = strip.center().y;
        let n = text(&p, pos2(strip.left() + S4, cy), Align2::LEFT_CENTER, &ps.pool.name, FontId::new(FS_BODY, theme::strong()), STAR);
        let v = text(&p, pos2(n.right() + S4, cy), Align2::LEFT_CENTER, &pity_label(ps), num(20.0), STAR);
        let m = text(&p, pos2(v.right() + 3.0, cy + 2.0), Align2::LEFT_CENTER, &format!("/{}", ps.pool.hard_pity), mono(FS_LABEL), FAINT);
        let mut x = m.right() + S3;
        if let Some((label, col, tinted)) = pool_chip(ps) {
            x = chip_at(&p, pos2(x, cy - 11.0), &label, col, tinted).right() + S3;
        }
        let avg = ps.avg5.map_or(String::new(), |a| format!(" · média {a:.0} por 5★"));
        text(&p, pos2(x, cy), Align2::LEFT_CENTER, &format!("{} · {} 5★{avg}", tiros(ps.total), ps.count5), FontId::proportional(FS_LABEL), MUTED);
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip.shrink2(vec2(S4, 0.0))).layout(Layout::right_to_left(Align::Center)), |ui| {
            if pill_small(ui, &format!("Todos os banners {}", theme::icon::X), Btn::Ghost, true).clicked() {
                s.f_pool = None;
            }
        });
        ui.add_space(S3);
    }
}

fn paint_slot(ui: &egui::Ui, store: &Store, sl: &Slot, r: Rect, hovered: bool) {
    let p = ui.painter_at(r);
    let (top, edge, bar) = match sl.rarity {
        5 => (with_alpha(rarity_color(5), 0.35), rarity_color(5), rarity_color(5)),
        4 => (with_alpha(rarity_color(4), 0.22), with_alpha(rarity_color(4), 0.45), rarity_color(4)),
        _ => (hex(0x1C1C21), LINE, hex(0x52525B)),
    };
    theme::gradient_rounded(&p, r, 6, top, hex(0x131316), false);
    // 3★ também tem ícone (armas), só mais apagado para as 4★/5★ saltarem.
    let art = item_art(store, &sl.kind, &sl.resource_id, &sl.name, false);
    let tint = if sl.rarity >= 4 { Color32::WHITE } else { with_alpha(Color32::WHITE, 0.62) };
    if art.weapon && (art.face.is_some() || art.kind.is_some()) {
        paint_weapon(&p, &art, r.shrink(r.width() * 0.12), if sl.rarity >= 4 { 1.0 } else { 0.62 });
    } else if !art.face.as_deref().is_some_and(|uri| assets::paint(&p, uri, r, Fit::Cover, vec2(0.5, 0.0), 6.0, tint)) {
        text(&p, r.center(), Align2::CENTER_CENTER, &format!("{}★", sl.rarity), FontId::proportional(11.0), hex(0x52525B));
    }
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), r.max), CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, bar);
    let stroke = if hovered { STAR } else { edge };
    p.rect_stroke(r, 6, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    text(&p, r.right_top() + vec2(-4.0, 3.0), Align2::RIGHT_TOP, &sl.pity.to_string(), mono(FS_LABEL - 1.0), STAR);
}

// --- Importação, contas e privacidade --------------------------------------

fn rail_cards(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus) {
    let dir = cx.store.data_dir.clone();
    let acc = s.accounts.get(s.sel).cloned();
    // Um painel só (o menu já é a moldura): título, ação principal, colar, estado, números da
    // última importação, contas e a nota de privacidade no pé.
    ui.set_width(ui.available_width());
    ui.spacing_mut().item_spacing.y = S2;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Importar histórico").size(FS_BODY).strong().color(STAR));
        if let Some(li) = acc.as_ref().and_then(|a| a.last_import.as_ref()) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("última {}", ago(li.imported_at.max(0) as u64))).size(11.0).color(FAINT));
            });
        }
    });
    import_controls(ui, s, st, &dir);
    if let Some(li) = acc.as_ref().and_then(|a| a.last_import.as_ref()) {
        menu_rule(ui, None);
        ui.label(RichText::new("Última importação").size(11.0).color(FAINT));
        ui.columns(3, |c| {
            for (ui, (v, one, many)) in c.iter_mut().zip([(li.new_pulls, "tiro novo", "tiros novos"), (li.pools_with_records, "banner", "banners"), (li.duplicates, "já guardado", "já guardados")]) {
                ui.label(RichText::new(fmt_thousands(v.max(0) as u64)).font(num(18.0)).color(STAR));
                ui.label(RichText::new(if v == 1 { one } else { many }).size(11.0).color(MUTED));
            }
        });
    }
    if s.accounts.len() > 1 {
        menu_rule(ui, None);
        ui.label(RichText::new("Contas").size(11.0).color(FAINT));
        for (i, a) in s.accounts.clone().iter().enumerate() {
            let label = format!("{}  ·  {}  ·  {}", convene::mask_id(&a.profile.player_id), a.profile.region, tiros(a.profile.pulls.max(0) as u32));
            if ui.selectable_label(s.sel == i, label).clicked() {
                s.sel = i;
                s.f_pool = None;
                s.star = None;
            }
        }
    }
    menu_rule(ui, None);
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(theme::icon::LOCK).family(theme::icons()).size(11.0).color(FAINT));
        ui.add(egui::Label::new(RichText::new(format!("Fica só {WHERE}, no conta.db. Cada importação soma ao que já está guardado; o token da URL é usado e descartado.")).size(11.0).color(FAINT)).wrap());
    });
}

/// Linha fina entre as partes do menu, com um rótulo opcional no meio ("ou").
fn menu_rule(ui: &mut egui::Ui, label: Option<&str>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if label.is_some() { 18.0 } else { 9.0 }), Sense::hover());
    let y = r.center().y;
    match label {
        Some(l) => {
            let g = ui.painter().layout_no_wrap(l.to_string(), FontId::proportional(11.0), FAINT);
            let gw = g.size().x + 16.0;
            let x0 = r.center().x - gw / 2.0;
            ui.painter().line_segment([pos2(r.left(), y), pos2(x0, y)], Stroke::new(1.0, LINE));
            ui.painter().line_segment([pos2(x0 + gw, y), pos2(r.right(), y)], Stroke::new(1.0, LINE));
            ui.painter().galley(pos2(x0 + 8.0, y - g.size().y / 2.0), g, FAINT);
        }
        None => {
            ui.painter().line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, LINE));
        }
    }
}

/// Aviso com ícone e cor (erro em Lament, sucesso neutro), uma vez só.
fn callout(ui: &mut egui::Ui, icon: &str, msg: &str, col: Color32) {
    egui::Frame::new()
        .fill(with_alpha(col, 0.08))
        .stroke(Stroke::new(1.0, with_alpha(col, 0.35)))
        .corner_radius(R_CONTROL)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).family(theme::icons()).color(col));
                ui.add(egui::Label::new(RichText::new(msg).size(FS_LABEL).color(mix(TEXT, col, 0.35))).wrap());
            });
        });
}

/// Botões de importar, campo de colar, progresso e erro.
fn import_controls(ui: &mut egui::Ui, s: &mut ConveneState, st: &ImportStatus, dir: &Path) {
    // Na web o navegador não procura o log sozinho: a pessoa escolhe o arquivo.
    let label = if WEB { "Escolher o log do jogo" } else { "Atualizar do jogo" };
    let main = pill(ui, &with_icon(theme::icon::REFRESH, label), Btn::Primary, !st.running);
    if main.clicked() {
        s.ctl.start(dir.to_path_buf(), ImportFrom::Game, ui.ctx().clone());
    }
    if WEB {
        action_tip(main, "Lê a URL do histórico no Client.log escolhido (só o fim do arquivo é lido, aqui no navegador). Abra Convocar → Histórico no jogo antes.", None);
        ui.label(RichText::new(r"O log fica em <pasta do jogo>\Client\Saved\Logs\Client.log").size(11.0).color(FAINT));
    } else {
        action_tip(main, "Lê a URL do histórico no log do jogo. Abra Convocar → Histórico no jogo antes.", None);
        ui.label(RichText::new("No jogo, abra Convocar → Histórico e espere a lista carregar.").size(11.0).color(FAINT));
    }
    ui.add_space(S2);
    menu_rule(ui, Some(if WEB { "ou cole a URL do histórico" } else { "ou cole a URL ou o caminho do log" }));
    ui.add_space(S1);
    // Campo e botão na mesma linha, sempre à mão (sem um clique a mais para abrir).
    ui.horizontal(|ui| {
        // O campo ocupa o que sobra do botão (medido no quadro anterior).
        let key = ui.scope_id().with("convene_paste_btn");
        let bw = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(84.0);
        let field = egui::TextEdit::singleline(&mut s.paste)
            .password(true)
            .hint_text(if WEB { "https://…" } else { "https://… ou …\\Client.log" })
            .desired_width(ui.available_width() - bw - ui.spacing().item_spacing.x - 2.0 * S2)
            .margin(egui::Margin::symmetric(S2 as i8, 7));
        let r = ui.add(field);
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let go = pill_small(ui, "Importar", Btn::Ghost, !st.running && !s.paste.trim().is_empty());
        ui.data_mut(|d| d.insert_temp(key, go.rect.width()));
        if (enter && !st.running && !s.paste.trim().is_empty()) || go.clicked() {
            s.import_pasted(dir, ui.ctx());
        }
    });
    // Estado: um aviso só, o mais recente (erro do campo, erro da importação ou o resultado).
    if st.running {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(12.0).color(MUTED));
            ui.label(RichText::new(&st.step).size(11.0).color(MUTED));
        });
        if st.total > 0 {
            ui.add(egui::ProgressBar::new(st.done as f32 / st.total as f32).desired_height(4.0).fill(STAR));
        }
    } else if let Some(e) = s.paste_error.clone().or_else(|| st.error.clone()) {
        callout(ui, theme::icon::ALERT, &e, LAMENT);
    } else if let Some(sum) = &s.last_summary {
        let msg = if sum.new_pulls == 0 {
            "Nada novo: todos os tiros já estavam guardados.".to_string()
        } else {
            format!("{}.", plural(sum.new_pulls, "tiro novo guardado", "tiros novos guardados"))
        };
        callout(ui, theme::icon::CIRCLE_CHECK, &msg, rarity_color(5));
    }
}

// --- Sem histórico ----------------------------------------------------------

fn empty(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus, area: Rect) {
    let dir = cx.store.data_dir.clone();
    banners(ui.ctx()).ensure(&dir, false, ui.ctx());
    let steps = |ui: &mut egui::Ui| {
        ui.label(theme::title("Preserve seu histórico de Convene", FS_PANEL_TITLE));
        ui.add_space(S1);
        ui.label(RichText::new("O jogo mostra só os últimos meses. O TETHYS guarda cada importação e soma as próximas, então nada se perde.").color(MUTED));
        ui.add_space(S3);
        let last = if WEB { "Volte aqui, clique em Escolher o log do jogo e escolha o Client.log." } else { "Volte aqui e clique em Atualizar do jogo." };
        for (n, step) in ["Abra o jogo.", "Vá em Convocar → Histórico e espere a lista carregar.", last].iter().enumerate() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.0, LINE_STRONG));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, (n + 1).to_string(), mono(11.0), TEXT);
                ui.add(egui::Label::new(RichText::new(*step).color(TEXT)).wrap());
            });
            ui.add_space(S1);
        }
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        egui::ScrollArea::vertical().id_salt("convene_empty").auto_shrink([false, false]).show(ui, |ui| {
            super::page_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                page_header(ui, "Convene e pity", &format!("Seu pity em cada banner e o histórico de convocações, guardado {WHERE}."), |_| {});
                ui.add_space(S4);
                theme::panel_frame().inner_margin(S5 as i8).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut import = |ui: &mut egui::Ui| {
                        import_controls(ui, s, st, &dir);
                        if let Some(e) = &s.load_error {
                            ui.add_space(S2);
                            ui.label(RichText::new(e).size(FS_LABEL).color(LAMENT));
                        }
                        ui.add_space(S2);
                        ui.label(RichText::new(format!("Fica só {WHERE}, no conta.db. O token da URL é usado na importação e descartado.")).size(11.0).color(FAINT));
                    };
                    // O que fazer no jogo à esquerda, o que fazer aqui à direita.
                    let w = ui.available_width();
                    if w >= 760.0 {
                        let cw = ((w - 2.0 * S5) / 2.0).floor();
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0 * S5;
                            for left in [true, false] {
                                ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                                    ui.set_width(cw);
                                    ui.spacing_mut().item_spacing.x = S2;
                                    if left { steps(ui) } else { import(ui) }
                                });
                            }
                        });
                    } else {
                        steps(ui);
                        ui.add_space(S3);
                        import(ui);
                    }
                });
                ui.add_space(S5);
                // A agenda é pública: serve a quem ainda não importou nada.
                let nobody = Account::build(
                    Profile { id: 0, player_id: String::new(), server_id: String::new(), region: String::new(), language_code: String::new(), first_imported_at: 0, last_imported_at: 0, pulls: 0 },
                    vec![],
                    vec![],
                    None,
                );
                banners_now(ui, cx, s, &nobody);
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pull(t: u32, time: &str, idx: u32, rarity: u8, name: &str) -> Pull {
        Pull {
            pool_type: t,
            resource_id: "1".into(),
            resource_type: "character".into(),
            name: name.into(),
            rarity,
            quantity: 1,
            obtained_at: time.into(),
            source_index: idx,
            fingerprint: format!("{t}{time}{idx}"),
        }
    }

    #[test]
    fn multis_trilha_e_pity_por_tiro() {
        let profile = Profile { id: 1, player_id: "1".into(), server_id: "s".into(), region: "global".into(), language_code: "pt".into(), first_imported_at: 0, last_imported_at: 0, pulls: 0 };
        // Um multi (índices 2..0, mesmo segundo; o índice maior é o mais antigo) e um tiro avulso depois.
        let pulls = vec![
            pull(1, "2025-01-01 10:00:00", 2, 3, "a"),
            pull(1, "2025-01-01 10:00:00", 1, 5, "cinco"),
            pull(1, "2025-01-01 10:00:00", 0, 4, "quatro"),
            pull(1, "2025-01-02 09:00:00", 0, 3, "b"),
        ];
        let acc = Account::build(profile, convene::known_pools(), pulls, None);
        assert_eq!(acc.multis.len(), 2);
        assert_eq!(acc.multis[0].time, "2025-01-02 09:00:00");
        let first: Vec<(&str, u32)> = acc.multis[1].slots.iter().map(|s| (s.name.as_str(), s.pity)).collect();
        assert_eq!(first, vec![("a", 1), ("cinco", 2), ("quatro", 1)]);
        // Trilha: só o que veio depois da 5★.
        assert_eq!(acc.tails[&1].iter().map(|t| t.0).collect::<Vec<_>>(), vec![4, 3]);
        assert_eq!(acc.featured().map(|s| s.pity5), Some(2));
    }

    #[test]
    fn trechos_de_pity_fecham_na_cinco_estrelas() {
        let profile = Profile { id: 1, player_id: "1".into(), server_id: "s".into(), region: "global".into(), language_code: "pt".into(), first_imported_at: 0, last_imported_at: 0, pulls: 0 };
        let pulls = vec![
            pull(1, "2025-01-01 10:00:00", 0, 3, "a"),
            pull(1, "2025-01-01 11:00:00", 0, 5, "cinco"),
            pull(1, "2025-01-02 10:00:00", 0, 4, "b"),
            pull(1, "2025-01-03 10:00:00", 0, 3, "c"),
        ];
        let acc = Account::build(profile, convene::known_pools(), pulls, None);
        assert_eq!(acc.segs.len(), 2);
        // O mais recente primeiro: o trecho em andamento, sem 5★.
        assert!(acc.segs[0].five.is_none());
        assert_eq!(acc.segs[0].slots.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["b", "c"]);
        assert_eq!(acc.segs[1].five.as_ref().map(|f| f.pull.name.as_str()), Some("cinco"));
        assert_eq!(acc.segs[1].slots.len(), 2);
        assert_eq!(acc.segs[1].first_time(), "2025-01-01 10:00:00");
        assert_ne!(acc.segs[0].key, acc.segs[1].key);
    }

    #[test]
    fn duas_cinco_estrelas_no_mesmo_multi_ficam_em_ordem() {
        let profile = Profile { id: 1, player_id: "1".into(), server_id: "s".into(), region: "global".into(), language_code: "pt".into(), first_imported_at: 0, last_imported_at: 0, pulls: 0 };
        // Perdeu o 50/50 no multi e a garantida veio 2 tiros depois, no mesmo segundo.
        let t = "2026-12-21 20:10:37";
        let pulls = vec![pull(1, t, 0, 3, "depois"), pull(1, t, 1, 5, "garantida"), pull(1, t, 2, 3, "meio"), pull(1, t, 3, 5, "perdida"), pull(1, t, 4, 3, "antes")];
        let acc = Account::build(profile, convene::known_pools(), pulls, None);
        let segs: Vec<(Option<&str>, usize)> = acc.segs.iter().map(|g| (g.five.as_ref().map(|f| f.pull.name.as_str()), g.slots.len())).collect();
        assert_eq!(segs, vec![(None, 1), (Some("garantida"), 2), (Some("perdida"), 2)]);
        let fives: Vec<&str> = acc.fives.iter().map(|f| f.star.pull.name.as_str()).collect();
        assert_eq!(fives, vec!["garantida", "perdida"]);
        let stats: Vec<&str> = acc.stats[0].fives.iter().map(|f| f.pull.name.as_str()).collect();
        assert_eq!(stats, vec!["garantida", "perdida"]);
    }

    #[test]
    fn pista_do_trecho_mostra_o_que_ficou_de_fora() {
        // Trecho inteiro: nada antes, mesmo longe do máximo.
        assert_eq!(seg_span(34, 80, false, true), (0, 80));
        assert_eq!(seg_span(34, 80, false, false), (0, 80));
        // Começou antes e fechou numa 5★: antes cabe só até o pity máximo.
        assert_eq!(seg_span(34, 80, true, true), (46, 80));
        assert_eq!(seg_span(80, 80, true, true), (0, 80));
        // Começou antes e segue em andamento: só uma ponta, sem passar do que cabe.
        assert_eq!(seg_span(34, 80, true, false), (6, 80));
        assert_eq!(seg_span(78, 80, true, false), (2, 80));
        // Mais tiros do que o máximo conhecido: a pista cresce, sem estourar a conta.
        assert_eq!(seg_span(85, 80, true, true), (0, 85));
    }

    #[test]
    fn avulsos_do_mesmo_dia_viram_uma_linha() {
        let profile = Profile { id: 1, player_id: "1".into(), server_id: "s".into(), region: "global".into(), language_code: "pt".into(), first_imported_at: 0, last_imported_at: 0, pulls: 0 };
        let pulls = vec![
            pull(1, "2025-01-01 08:16:00", 0, 3, "a"),
            pull(1, "2025-01-01 08:16:05", 0, 3, "b"),
            pull(1, "2025-01-01 12:18:00", 0, 4, "c"),
            pull(1, "2025-01-02 09:00:00", 0, 3, "d"),
        ];
        let acc = Account::build(profile, convene::known_pools(), pulls, None);
        assert_eq!(acc.multis.len(), 2);
        let day1: Vec<&str> = acc.multis[1].slots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(day1, vec!["a", "b", "c"]);
        assert!(acc.multis[1].single);
        assert_eq!(acc.multis[1].time, "2025-01-01 12:18:00");
    }

    #[test]
    fn cinco_estrelas_em_ordem_com_copias() {
        let profile = Profile { id: 1, player_id: "1".into(), server_id: "s".into(), region: "global".into(), language_code: "pt".into(), first_imported_at: 0, last_imported_at: 0, pulls: 0 };
        let mut a1 = pull(1, "2025-01-01 10:00:00", 0, 5, "x");
        a1.resource_id = "1506".into();
        let mut b = pull(3, "2025-01-03 10:00:00", 0, 5, "y");
        b.resource_id = "1104".into();
        let mut a2 = pull(1, "2025-01-05 10:00:00", 0, 5, "x");
        a2.resource_id = "1506".into();
        let acc = Account::build(profile, convene::known_pools(), vec![a1, b, a2], None);
        let got: Vec<(&str, u32, &str)> = acc.fives.iter().map(|f| (f.star.pull.resource_id.as_str(), f.copy, f.pool_short.as_str())).collect();
        assert_eq!(got, vec![("1506", 2, "Destaque"), ("1104", 1, "Permanente"), ("1506", 1, "Destaque")]);
    }

    #[test]
    fn dias_da_linha_do_tempo() {
        assert_eq!(day_of("1970-01-01 00:00:00"), Some(0));
        assert_eq!(day_of("2026-12-09 10:00:00"), Some(days_from_civil(2026, 12, 9)));
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2); // bissexto
        for d in [0, 19_000, days_from_civil(2026, 1, 31), days_from_civil(2026, 12, 1)] {
            let (y, m) = civil_from_days(d);
            assert!(days_from_civil(y, m, 1) <= d && d < days_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1));
        }
        assert_eq!(day_of("lixo"), None);
    }

    #[test]
    fn data_em_pt() {
        assert_eq!(date_br("2025-03-12 21:04:33"), ("12/03/2025".to_string(), "21:04".to_string()));
    }
}
