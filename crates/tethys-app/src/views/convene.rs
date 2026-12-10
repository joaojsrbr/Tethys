//! Convene e pity (docs/CONVENE.md §4): o pity agora em cada banner e o histórico guardado da
//! conta. Os tiros vêm das tabelas `convene_*` do `tethys.db` (`tethys_sync::convene`); nomes e
//! artes vêm da biblioteca, pelo id do item (a API escreve alguns nomes de outro jeito).
//!
//! No molde da ficha do Resonator: hero recolhível (pity do destaque e a trilha de tiros desde a
//! última 5★), navegação de seções presa com scrollspy, seções e, em tela larga, o trilho de
//! importação. A importação roda numa thread ([`Controller`]) e soma ao que já está guardado.

use super::*;
use crate::app::Ctx;
use egui::{pos2, vec2, Align2, FontFamily, FontId, Painter, Pos2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tethys_sync::convene::{self, ConveneEvent, FiftyFifty, ImportRecord, ImportSummary, NextFive, Pool, PoolStats, Profile, Pull};

const HERO_MAX: f32 = 400.0;
const HERO_MIN: f32 = 64.0;
const NAV_H: f32 = 44.0;
/// Largura de conteúdo a partir da qual a importação vira coluna fixa à direita (como a ficha).
const RAIL_FROM: f32 = 1400.0;
/// Astrite por tiro (Lustrous/Radiant Tide).
const ASTRITE: u32 = 160;
const TRACK_COLS: usize = 40;
const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Cinza dos tiros 3★ na trilha.
const CELL3: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);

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
        std::thread::Builder::new()
            .name("tethys-convene".into())
            .spawn(move || {
                let on_event = |e: ConveneEvent| {
                    let mut s = st.lock().unwrap();
                    s.step = match e {
                        ConveneEvent::SearchingLogs => "Procurando o log do jogo…".into(),
                        ConveneEvent::FoundLog(p) => format!("Lendo {}…", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                        ConveneEvent::Catalog => "Lista oficial de banners…".into(),
                        ConveneEvent::Pool { done, total, name, .. } => {
                            (s.done, s.total) = (done, total);
                            format!("Banner {done} de {total} · {name}")
                        }
                        ConveneEvent::Saving => "Gravando no tethys.db…".into(),
                    };
                    drop(s);
                    ctx.request_repaint();
                };
                let r = match from {
                    ImportFrom::Game => convene::import_from_game(&data_dir, &on_event),
                    ImportFrom::Url(u) => convene::import_url(&data_dir, &u, "url", &on_event),
                    ImportFrom::Log(p) => convene::import_log(&data_dir, &p, &on_event),
                };
                let mut s = st.lock().unwrap();
                s.running = false;
                match r {
                    Ok(sum) => s.finished = Some(sum),
                    Err(e) => s.error = Some(format!("{e:#}")),
                }
                drop(s);
                ctx.request_repaint();
            })
            .expect("thread de importação do Convene");
    }
}

// ---------------------------------------------------------------------------
// Dados da conta
// ---------------------------------------------------------------------------

/// Um tiro como aparece no histórico.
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

struct Account {
    profile: Profile,
    pools: Vec<Pool>,
    /// Só banners com registros, na ordem oficial.
    stats: Vec<PoolStats>,
    /// Raridades dos tiros desde a última 5★ de cada banner (a trilha), em ordem.
    tails: HashMap<u32, Vec<(u8, String, String)>>,
    /// Do mais novo para o mais antigo.
    multis: Vec<Multi>,
    last_import: Option<ImportRecord>,
}

impl Account {
    fn build(profile: Profile, pools: Vec<Pool>, pulls: Vec<Pull>, last_import: Option<ImportRecord>) -> Self {
        let stats: Vec<PoolStats> = pools.iter().map(|p| convene::pool_stats(p, &pulls)).filter(|s| s.total > 0).collect();
        let mut tails = HashMap::new();
        let mut multis = vec![];
        for pool in &pools {
            let mut chrono: Vec<&Pull> = pulls.iter().filter(|p| p.pool_type == pool.pool_type).collect();
            if chrono.is_empty() {
                continue;
            }
            chrono.sort_by(|a, b| a.obtained_at.cmp(&b.obtained_at).then(b.source_index.cmp(&a.source_index)));
            let mut pity = 0;
            let mut tail = vec![];
            for p in chrono {
                pity += 1;
                tail.push((p.rarity, p.resource_type.clone(), p.resource_id.clone()));
                let slot = Slot { rarity: p.rarity, kind: p.resource_type.clone(), resource_id: p.resource_id.clone(), name: p.name.clone(), pity, time: p.obtained_at.clone() };
                match multis.last_mut() {
                    Some(Multi { pool_type, time, slots, .. }) if *pool_type == pool.pool_type && *time == p.obtained_at => slots.push(slot),
                    _ => multis.push(Multi { pool_type: pool.pool_type, time: p.obtained_at.clone(), single: false, slots: vec![slot] }),
                }
                if p.rarity == 5 {
                    pity = 0;
                    tail.clear();
                }
            }
            tails.insert(pool.pool_type, tail);
        }
        multis.sort_by(|a, b| b.time.cmp(&a.time).then(a.pool_type.cmp(&b.pool_type)));
        let multis = pack_singles(multis);
        Self { profile, pools, stats, tails, multis, last_import }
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
    if !tethys_sync::db::db_path(dir).is_file() {
        return Ok(vec![]);
    }
    let conn = convene::open(dir)?;
    let mut out = vec![];
    for p in convene::profiles(&conn)? {
        let pools = convene::load_pools(&conn, p.id)?;
        let pulls = convene::load_pulls(&conn, p.id)?;
        let last = convene::last_import(&conn, p.id)?;
        out.push(Arc::new(Account::build(p, pools, pulls, last)));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Estado da tela
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sec {
    Pity,
    History,
}

impl Sec {
    const ALL: [Sec; 2] = [Sec::Pity, Sec::History];
    fn title(self) -> &'static str {
        match self {
            Sec::Pity => "Pity agora",
            Sec::History => "Histórico",
        }
    }
}

#[derive(Default)]
pub struct ConveneState {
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
    tops: Vec<(Sec, f32)>,
    anim: Option<(f32, f32, f64)>,
    // Histórico
    f_rarity: u8,
    f_pool: Option<u32>,
    query: String,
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

    fn jump(&mut self, s: Sec, now: f64) {
        let top = self.tops.iter().find(|(t, _)| *t == s).map_or(0.0, |(_, y)| *y);
        let y = if s == Sec::Pity { 0.0 } else { top - HERO_MIN - NAV_H };
        self.scroll_to(y, now);
    }

    fn active(&self) -> Sec {
        if self.max_scroll > 0.0 && self.scroll_y >= self.max_scroll - 2.0 {
            if let Some((s, _)) = self.tops.last() {
                return *s;
            }
        }
        let probe = self.scroll_y + HERO_MIN + NAV_H + 80.0;
        self.tops.iter().rev().find(|(_, top)| *top <= probe).map_or(Sec::Pity, |(s, _)| *s)
    }

    /// Abre o campo de colar e importa o que veio: URL do histórico ou caminho de um log.
    fn import_pasted(&mut self, dir: &Path, ctx: &egui::Context) {
        let text = self.paste.trim().trim_matches('"').to_string();
        let from = if text.to_ascii_lowercase().starts_with("http") {
            ImportFrom::Url(text)
        } else if !text.is_empty() && Path::new(&text).is_file() {
            ImportFrom::Log(PathBuf::from(text))
        } else {
            self.paste_error = Some("Cole a URL do histórico (https://…) ou o caminho do Client.log.".into());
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
}

fn item_art(store: &Store, kind: &str, rid: &str, fallback: &str, with_detail: bool) -> ItemArt {
    let lib = store.library.as_deref();
    let id: Option<u32> = rid.parse().ok();
    let mut out = ItemArt { name: fallback.to_string(), face: None, card: None, banner: None, tint: MUTED, element: None, weapon: kind == "weapon" };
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
        out.tint = rarity_color(w.rarity);
    }
    out
}

/// `AAAA-MM-DD hh:mm:ss` → (`DD/MM/AAAA`, `hh:mm`).
fn date_br(s: &str) -> (String, String) {
    let (d, t) = s.split_once(' ').unwrap_or((s, ""));
    let parts: Vec<&str> = d.split('-').collect();
    let date = if parts.len() == 3 { format!("{}/{}/{}", parts[2], parts[1], parts[0]) } else { d.to_string() };
    (date, t.get(..5).unwrap_or(t).to_string())
}

// ---------------------------------------------------------------------------
// Pintura
// ---------------------------------------------------------------------------

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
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

/// Brilho radial suave (círculos empilhados, alfa somando até `a` no centro).
fn radial(p: &Painter, c: Pos2, r: f32, color: Color32, a: f32) {
    const N: usize = 18;
    for i in 0..N {
        let k = 1.0 - i as f32 / N as f32;
        p.circle_filled(c, r * k, with_alpha(color, a / N as f32 * 1.6));
    }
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
        s.last_summary = Some(sum);
        s.loaded_dir = None;
    }
    if s.loaded_dir.as_deref() != Some(cx.store.data_dir.as_path()) {
        s.reload(&cx.store.data_dir.clone());
    }
    let st = s.ctl.status();
    let area = ui.available_rect_before_wrap();
    if s.accounts.is_empty() {
        empty(ui, cx, s, &st, area);
        return;
    }
    let acc = s.accounts[s.sel.min(s.accounts.len() - 1)].clone();

    // --- Rolagem ----------------------------------------------------------
    if ui.input(|i| i.smooth_scroll_delta().y != 0.0) {
        s.anim = None;
    }
    let mut scroll = egui::ScrollArea::vertical().id_salt(("convene", acc.profile.id)).auto_shrink([false, false]);
    if let Some((from, to, t0)) = s.anim {
        let k = if reduced { 1.0 } else { ((now - t0) / 0.45).clamp(0.0, 1.0) as f32 };
        scroll = scroll.vertical_scroll_offset(from + (to - from) * crate::motion::ease_out(k));
        if k >= 1.0 {
            s.anim = None;
        } else {
            ui.ctx().request_repaint();
        }
    }
    let rail_w = if area.width() >= RAIL_FROM { (area.width() * 0.24).clamp(320.0, 400.0) } else { 0.0 };
    let mut tops = vec![];
    let out = scroll.show(ui, |ui| {
        let origin = ui.min_rect().top();
        ui.add_space(HERO_MAX + NAV_H);
        egui::Frame::new().inner_margin(egui::Margin { left: S5 as i8, right: S5 as i8, top: S4 as i8, bottom: 64 }).show(ui, |ui| {
            ui.set_width(ui.available_width() - if rail_w > 0.0 { rail_w + S5 } else { 0.0 });
            tops.push((Sec::Pity, ui.cursor().top() - origin));
            pity_section(ui, cx, s, &acc, now);
            ui.add_space(40.0);
            tops.push((Sec::History, ui.cursor().top() - origin));
            history_section(ui, cx, s, &acc);
            if rail_w == 0.0 {
                ui.add_space(40.0);
                rail_cards(ui, cx, s, &st);
            }
        });
    });
    s.scroll_y = out.state.clamped_offset().y;
    s.max_scroll = (out.content_size.y - out.inner_rect.height()).max(0.0);
    s.tops = tops;

    // --- Hero e navegação (por cima do conteúdo) --------------------------
    let h = (HERO_MAX - s.scroll_y).clamp(HERO_MIN, HERO_MAX);
    let t = (h - HERO_MIN) / (HERO_MAX - HERO_MIN);
    let hero = Rect::from_min_size(area.min, vec2(area.width(), h));
    let nav = Rect::from_min_size(pos2(area.left(), hero.bottom()), vec2(area.width(), NAV_H));
    ui.interact(hero.union(nav), ui.scope_id().with("convene_hero_block"), Sense::click());
    paint_hero(ui, cx, s, &st, &acc, hero, t, now);
    paint_nav(ui, s, nav, now);

    if rail_w > 0.0 {
        let rail = Rect::from_min_max(pos2(area.right() - rail_w - S5, nav.bottom() + S4), pos2(area.right() - S5, area.bottom() - S4));
        ui.scope_builder(egui::UiBuilder::new().max_rect(rail), |ui| {
            egui::ScrollArea::vertical().id_salt("convene_rail").auto_shrink([false, false]).show(ui, |ui| rail_cards(ui, cx, s, &st));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_hero(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus, acc: &Account, hero: Rect, t: f32, now: f64) {
    let p = ui.painter_at(hero);
    p.rect_filled(hero, 0.0, SHELL);
    let Some(fs) = acc.featured() else { return };
    let shift = (HERO_MAX - hero.height()) * 0.45;

    // A última 5★ de Ressonante do banner (ou de qualquer banner de Ressonantes) dá a arte.
    let star = fs.fives.iter().find(|f| f.pull.resource_type != "weapon").or_else(|| {
        acc.stats.iter().flat_map(|s| s.fives.iter()).filter(|f| f.pull.resource_type != "weapon").max_by(|a, b| a.pull.obtained_at.cmp(&b.pull.obtained_at))
    });
    let art = star.map(|f| item_art(cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, true));
    let tint = art.as_ref().map_or(MUTED, |a| a.tint);
    let full = Rect::from_min_size(pos2(hero.left(), hero.top() - shift), vec2(hero.width(), HERO_MAX));
    if let Some(uri) = art.as_ref().and_then(|a| a.banner.as_deref()) {
        assets::paint(&p, uri, full, Fit::Cover, vec2(0.7, 0.35), 0.0, with_alpha(Color32::WHITE, 0.85));
    }
    radial(&p, pos2(hero.right() - hero.width() * 0.2, hero.top() + HERO_MAX * 0.4 - shift), 360.0, tint, 0.34 * t);
    if let Some(uri) = art.as_ref().and_then(|a| a.card.as_deref()) {
        let ah = HERO_MAX * 1.32;
        let aw = ah * 524.0 / 720.0;
        let ar = Rect::from_min_size(pos2(hero.right() - aw - hero.width() * 0.06, full.top() - HERO_MAX * 0.08), vec2(aw, ah));
        assets::paint(&p, uri, ar, Fit::Contain, vec2(0.5, 0.0), 0.0, with_alpha(Color32::WHITE, t));
    }
    // Véus: o texto à esquerda sempre legível, e a base se funde na página.
    let w = hero.width();
    p.rect_filled(Rect::from_min_max(hero.min, pos2(hero.left() + w * 0.30, hero.bottom())), 0.0, with_alpha(BASE, 0.94));
    theme::gradient(&p, Rect::from_min_max(pos2(hero.left() + w * 0.30, hero.top()), pos2(hero.left() + w * 0.76, hero.bottom())), with_alpha(BASE, 0.94), with_alpha(BASE, 0.0), true);
    theme::gradient(&p, Rect::from_min_max(pos2(hero.left(), hero.bottom() - h_frac(hero, 0.35)), hero.max), with_alpha(BASE, 0.0), BASE, false);
    p.line_segment([hero.left_bottom(), hero.right_bottom()], Stroke::new(1.0, LINE));

    let a = t * t * (3.0 - 2.0 * t);
    let x0 = hero.left() + 32.0;
    let y0 = hero.top() + 24.0 - (1.0 - t) * 24.0 - shift * 0.2;
    if a > 0.02 {
        let col = |c: Color32| with_alpha(c, a * c.a() as f32 / 255.0);
        let eyebrow = format!("PITY AGORA  ·  CONTA {}  ·  {}", convene::mask_id(&acc.profile.player_id), acc.profile.region.to_uppercase());
        text(&p, pos2(x0, y0), Align2::LEFT_TOP, &eyebrow, FontId::proportional(11.0), col(FAINT));
        let sub = format!("{} · {} tiros desde a última 5★", fs.pool.name, fs.pity5);
        text(&p, pos2(x0, y0 + 22.0), Align2::LEFT_TOP, &sub, FontId::proportional(FS_CONTROL), col(MUTED));
        let big = p.layout_no_wrap(pity_label(fs), mono(104.0), col(STAR));
        let big_r = Rect::from_min_size(pos2(x0 - 4.0, y0 + 44.0), big.size());
        p.galley(big_r.min, big, col(STAR));
        let of = text(&p, pos2(big_r.right() + 8.0, big_r.bottom() - 14.0), Align2::LEFT_BOTTOM, &format!("/ {}", fs.pool.hard_pity), mono(26.0), col(FAINT));
        let sx = of.right() + 18.0;
        let mut sy = big_r.top() + 18.0;
        if let Some((label, c, tinted)) = pool_chip(fs) {
            let label = if fs.next == NextFive::Guaranteed { "Garantido: a próxima 5★ é a do destaque".to_string() } else { label };
            let r = chip_at(&p, pos2(sx, sy), &label, col(c), tinted);
            sy = r.bottom() + 8.0;
        }
        let left = fs.pool.hard_pity.saturating_sub(fs.pity5);
        let hint = format!("No máximo mais {left} tiros · {} Astrite", fmt_thousands((left * ASTRITE) as u64));
        let r = text(&p, pos2(sx, sy), Align2::LEFT_TOP, &hint, FontId::proportional(FS_LABEL), col(MUTED));
        text(&p, pos2(sx, r.bottom() + 6.0), Align2::LEFT_TOP, &format!("4★ em {} / {}", fs.pity4, convene::PITY4), mono(FS_LABEL), col(rarity_color(4)));

        // Trilha: um quadrado por tiro desde a última 5★, até o pity máximo.
        let tw = (w * 0.52).min(760.0);
        let gap = 3.0;
        let cell = (tw - gap * (TRACK_COLS as f32 - 1.0)) / TRACK_COLS as f32;
        let ty = big_r.bottom() + 20.0;
        let tail = acc.tails.get(&fs.pool.pool_type).map(Vec::as_slice).unwrap_or(&[]);
        let n = fs.pool.hard_pity as usize;
        let pulse = if theme::reduced(ui.ctx()) { 0.5 } else { (now * 3.9).sin() as f32 * 0.5 + 0.5 };
        for i in 0..n {
            let (cx_, cy_) = (i % TRACK_COLS, i / TRACK_COLS);
            let r = Rect::from_min_size(pos2(x0 + cx_ as f32 * (cell + gap), ty + cy_ as f32 * (cell + gap)), Vec2::splat(cell));
            let tip = match tail.get(i) {
                Some((4, kind, rid)) => {
                    p.rect_filled(r.expand(1.5), 4.0, col(with_alpha(rarity_color(4), 0.25)));
                    p.rect_filled(r, 3.0, col(rarity_color(4)));
                    format!("Tiro {} desde a última 5★\n{} · 4★", i + 1, item_art(cx.store, kind, rid, "", false).name)
                }
                Some(_) => {
                    p.rect_filled(r, 3.0, col(CELL3));
                    format!("Tiro {} desde a última 5★\n3★", i + 1)
                }
                None if i == tail.len() => {
                    p.rect_stroke(r, 3.0, Stroke::new(1.5, col(STAR)), egui::StrokeKind::Inside);
                    p.rect_filled(r.expand(2.0), 4.0, col(with_alpha(STAR, 0.10 * pulse)));
                    if fs.next == NextFive::Guaranteed { "O próximo tiro\nSe vier 5★, é a do destaque (garantido)".into() } else { "O próximo tiro".into() }
                }
                None => {
                    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                    p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.0, col(LINE_STRONG)), 2.0, 2.0));
                    if i + 1 == n { format!("Tiro {}: pity máximo, 5★ certa", i + 1) } else { format!("Tiro {}", i + 1) }
                }
            };
            if (i + 1) % 10 == 0 && (i + 1) % TRACK_COLS != 0 {
                let x = r.right() + gap / 2.0;
                p.line_segment([pos2(x, r.top() - 3.0), pos2(x, r.bottom() + 3.0)], Stroke::new(1.0, col(with_alpha(MUTED, 0.35))));
            }
            if a > 0.6 {
                ui.interact(r, ui.scope_id().with(("convene_cell", i)), Sense::hover()).on_hover_text(tip);
            }
        }
        if !theme::reduced(ui.ctx()) && tail.len() < n {
            ui.ctx().request_repaint();
        }
        let rows = n.div_ceil(TRACK_COLS);
        let ly = ty + rows as f32 * (cell + gap) + 6.0;
        let mut lx = x0;
        for (sw, label) in [(0u8, "3★"), (1, "4★"), (2, "próximo tiro"), (3, "até o pity máximo")] {
            let r = Rect::from_min_size(pos2(lx, ly + 3.0), Vec2::splat(9.0));
            match sw {
                0 => {
                    p.rect_filled(r, 2.0, col(CELL3));
                }
                1 => {
                    p.rect_filled(r, 2.0, col(rarity_color(4)));
                }
                2 => {
                    p.rect_stroke(r, 2.0, Stroke::new(1.5, col(STAR)), egui::StrokeKind::Inside);
                }
                _ => {
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, col(LINE_STRONG)), egui::StrokeKind::Inside);
                }
            }
            let tr = text(&p, pos2(r.right() + 5.0, ly), Align2::LEFT_TOP, label, FontId::proportional(11.0), col(FAINT));
            lx = tr.right() + 16.0;
        }

        // Etiqueta da 5★ do hero.
        if let (Some(f), Some(art)) = (star, art.as_ref()) {
            let bx = hero.right() - 32.0;
            let by = hero.bottom() - 24.0;
            let mut line = vec![];
            if let Some(e) = &art.element {
                line.push(e.clone());
            }
            if let Some(c) = f.cost {
                line.push(format!("{c} tiros"));
            }
            match f.fifty_fifty {
                Some(FiftyFifty::Won) => line.push("venceu o 50/50".into()),
                Some(FiftyFifty::Lost) => line.push("perdeu o 50/50".into()),
                Some(FiftyFifty::Guaranteed) => line.push("garantida".into()),
                _ => {}
            }
            let r1 = text(&p, pos2(bx, by), Align2::RIGHT_BOTTOM, &line.join(" · "), FontId::proportional(FS_LABEL), col(art.tint));
            let r2 = text(&p, pos2(bx, r1.top() - 2.0), Align2::RIGHT_BOTTOM, &art.name, FontId::new(22.0, theme::strong()), col(STAR));
            let lbl = if f.pull.pool_type == fs.pool.pool_type { "Última 5★ do banner" } else { "Última 5★ de Ressonante" };
            text(&p, pos2(bx, r2.top() - 2.0), Align2::RIGHT_BOTTOM, lbl, FontId::proportional(11.0), col(FAINT));
        }
    }

    // Recolhido: uma linha com o pity de cada banner.
    let ca = (1.0 - t * 1.6).clamp(0.0, 1.0);
    let cy = hero.top() + HERO_MIN / 2.0;
    if ca > 0.02 {
        let col = |c: Color32| with_alpha(c, ca * c.a() as f32 / 255.0);
        let mut x = text(&p, pos2(hero.left() + 32.0, cy), Align2::LEFT_CENTER, "Convene", FontId::new(FS_CONTROL, theme::strong()), col(STAR)).right() + 24.0;
        for ps in acc.stats.iter().take(4) {
            let l = text(&p, pos2(x, cy), Align2::LEFT_CENTER, &ps.pool.short_name, FontId::proportional(FS_LABEL), col(MUTED));
            let v = text(&p, pos2(l.right() + 6.0, cy), Align2::LEFT_CENTER, &pity_label(ps), mono(17.0), col(STAR));
            let m = text(&p, pos2(v.right() + 1.0, cy + 1.0), Align2::LEFT_CENTER, &format!("/{}", ps.pool.hard_pity), mono(FS_LABEL), col(FAINT));
            x = m.right() + 10.0;
            if ps.next == NextFive::Guaranteed {
                x = chip_at(&p, pos2(x, cy - 10.0), "Garantido", col(rarity_color(5)), true).right() + 10.0;
            }
            x += 14.0;
        }
    }

    // Atualizar: sempre à mão, no canto do hero.
    let br = Rect::from_min_size(pos2(hero.right() - 32.0 - 128.0, hero.top() + (HERO_MIN - 30.0) / 2.0), vec2(128.0, 30.0));
    let label = if st.running { "Importando…" } else { "⟳  Atualizar" };
    let resp = ui.put(br, egui::Button::new(RichText::new(label).size(FS_LABEL).color(STAR)).fill(with_alpha(BASE, 0.6)).corner_radius(R_CONTROL));
    if resp.clicked() && !st.running {
        s.ctl.start(cx.store.data_dir.clone(), ImportFrom::Game, ui.ctx().clone());
    }
    action_tip(resp, "Importa os tiros novos do jogo (abra Convocar → Histórico no jogo antes)", None);
}

fn h_frac(r: Rect, f: f32) -> f32 {
    r.height() * f
}

fn paint_nav(ui: &mut egui::Ui, s: &mut ConveneState, nav: Rect, now: f64) {
    let p = ui.painter_at(nav);
    p.rect_filled(nav, 0.0, with_alpha(BASE, 0.94));
    p.line_segment([nav.left_bottom(), nav.right_bottom()], Stroke::new(1.0, LINE));
    let active = s.active();
    let mut x = nav.left() + S5 + 4.0;
    for sec in Sec::ALL {
        let on = sec == active;
        let g = p.layout_no_wrap(sec.title().into(), FontId::proportional(FS_CONTROL), if on { STAR } else { MUTED });
        let r = Rect::from_min_size(pos2(x, nav.top()), vec2(g.size().x, NAV_H));
        let resp = ui.interact(r, ui.scope_id().with(("convene_nav", sec.title())), Sense::click());
        let color = if on || resp.hovered() { STAR } else { MUTED };
        p.galley(pos2(x, nav.center().y - g.size().y / 2.0), g, color);
        if on {
            p.line_segment([pos2(r.left(), nav.bottom() - 1.0), pos2(r.right(), nav.bottom() - 1.0)], Stroke::new(2.0, STAR));
        }
        if resp.clicked() {
            s.jump(sec, now);
        }
        x = r.right() + S5;
    }
}

fn section_header(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(theme::title(title, 18.0));
    ui.label(RichText::new(sub).size(FS_LABEL).color(FAINT));
    ui.add_space(S4);
}

// --- Pity por banner ------------------------------------------------------

fn pity_section(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account, now: f64) {
    section_header(ui, "Pity por banner", "Cada tracinho é um tiro desde a última 5★ daquele banner. Clique num card para ver o histórico dele.");
    let w = ui.available_width();
    let gap = S3;
    let cols = (((w + gap) / (330.0 + gap)).floor() as usize).max(1);
    let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    for row in acc.stats.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ps in row {
                let (r, resp) = ui.allocate_exact_size(vec2(cw, 192.0), Sense::click());
                if ui.is_rect_visible(r) {
                    pool_card(ui, cx, acc, ps, r, &resp);
                }
                if resp.clicked() {
                    s.f_pool = Some(ps.pool.pool_type);
                    s.f_rarity = 0;
                    s.jump(Sec::History, now);
                }
            }
        });
        ui.add_space(gap);
    }
}

fn pool_card(ui: &egui::Ui, cx: &Ctx, acc: &Account, ps: &PoolStats, r: Rect, resp: &Response) {
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let r = r.translate(vec2(0.0, -2.0 * hov));
    let p = ui.painter_at(r.expand(1.0));
    let done = ps.pool.locale_key == "beginner" && ps.count5 > 0;
    let fade = if done { 0.6 } else { 1.0 };
    p.rect_filled(r, R_PANEL, PANEL);
    let last = ps.fives.first().map(|f| item_art(cx.store, &f.pull.resource_type, &f.pull.resource_id, &f.pull.name, true));
    if let Some(a) = &last {
        radial(&p, pos2(r.right() - 10.0, r.top() + 60.0), 150.0, a.tint, 0.28 * fade);
        let ar = Rect::from_min_max(pos2(r.left() + r.width() * 0.42, r.top()), r.max);
        let shift = vec2(-6.0 * hov, 0.0);
        if a.weapon {
            if let Some(uri) = &a.face {
                let wr = Rect::from_center_size(pos2(r.right() - 70.0, r.center().y - 6.0), Vec2::splat(140.0)).translate(shift);
                assets::paint(&p, uri, wr, Fit::Contain, vec2(0.5, 0.5), 0.0, with_alpha(Color32::WHITE, 0.55 * fade));
            }
        } else if let Some(uri) = &a.card {
            paint_cover_faded(ui, uri, ar.translate(shift), r, vec2(0.5, 0.08), with_alpha(Color32::WHITE, 0.95 * fade), 0.45);
        }
    }
    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);

    let x = r.left() + S4;
    let inner = r.width() * 0.64;
    let c = |col: Color32| with_alpha(col, fade * col.a() as f32 / 255.0);
    text(&p, pos2(x, r.top() + S4), Align2::LEFT_TOP, &ps.pool.name, FontId::new(FS_BODY, theme::strong()), c(STAR));
    let big = text(&p, pos2(x - 2.0, r.top() + 44.0), Align2::LEFT_TOP, &pity_label(ps), mono(46.0), c(STAR));
    text(&p, pos2(big.right() + 6.0, big.bottom() - 8.0), Align2::LEFT_BOTTOM, &format!("/ {}", ps.pool.hard_pity), mono(15.0), c(FAINT));
    if let Some((label, col, tinted)) = pool_chip(ps) {
        chip_at(&p, pos2(x, big.bottom() + 6.0), &label, c(col), tinted);
    }
    // Trilha em miniatura: um traço por tiro até o pity máximo.
    let my = r.top() + 136.0;
    let n = ps.pool.hard_pity.max(1) as usize;
    let seg = (inner - (n as f32 - 1.0)) / n as f32;
    let tail = acc.tails.get(&ps.pool.pool_type).map(Vec::as_slice).unwrap_or(&[]);
    for i in 0..n {
        let sr = Rect::from_min_size(pos2(x + i as f32 * (seg + 1.0), my), vec2(seg, 8.0));
        match tail.get(i).filter(|_| !done) {
            Some((4, ..)) => p.rect_filled(sr, 1.0, c(rarity_color(4))),
            Some(_) => p.rect_filled(sr, 1.0, c(CELL3)),
            None => p.rect_stroke(sr, 1.0, Stroke::new(1.0, c(hex(0x2A2A30))), egui::StrokeKind::Inside),
        };
    }
    let ry = my + 24.0;
    if done {
        text(&p, pos2(x, ry), Align2::LEFT_CENTER, "Banner concluído", FontId::proportional(FS_LABEL), c(MUTED));
    } else {
        let left = ps.pool.hard_pity.saturating_sub(ps.pity5);
        let l = text(&p, pos2(x, ry), Align2::LEFT_CENTER, "máx.", FontId::proportional(FS_LABEL), c(MUTED));
        let v = text(&p, pos2(l.right() + 4.0, ry), Align2::LEFT_CENTER, &left.to_string(), mono(FS_LABEL), c(STAR));
        let d = text(&p, pos2(v.right() + 4.0, ry), Align2::LEFT_CENTER, "·", FontId::proportional(FS_LABEL), c(MUTED));
        let a = text(&p, pos2(d.right() + 4.0, ry), Align2::LEFT_CENTER, &fmt_thousands((left * ASTRITE) as u64), mono(FS_LABEL), c(STAR));
        text(&p, pos2(a.right() + 4.0, ry), Align2::LEFT_CENTER, "Astrite", FontId::proportional(FS_LABEL), c(MUTED));
    }
    text(&p, pos2(x + inner, ry), Align2::RIGHT_CENTER, &format!("4★ {}/{}", ps.pity4, convene::PITY4), mono(FS_LABEL), c(rarity_color(4)));
    // Quem foi a última 5★, no canto.
    let (k, name) = match &last {
        Some(a) => ("última 5★", a.name.clone()),
        None => ("", "nenhuma 5★ ainda".to_string()),
    };
    let nr = text(&p, pos2(r.right() - S4, r.top() + S3 + 14.0), Align2::RIGHT_TOP, &name, FontId::new(FS_LABEL, theme::strong()), c(STAR));
    if !k.is_empty() {
        text(&p, pos2(r.right() - S4, nr.top() - 1.0), Align2::RIGHT_BOTTOM, k, FontId::proportional(11.0), c(MUTED));
    }
    if let Some(avg) = ps.avg5 {
        text(&p, pos2(r.right() - S4, nr.bottom() + 2.0), Align2::RIGHT_TOP, &format!("média {avg:.0} por 5★"), FontId::proportional(11.0), c(MUTED));
    }
}

// --- Histórico ------------------------------------------------------------

fn history_section(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, acc: &Account) {
    section_header(ui, "Histórico", "Todos os tiros guardados neste computador, mesmo os que o jogo já não mostra. O número no canto é o pity naquele tiro.");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (v, label) in [(0u8, "Todos"), (5, "Com 5★"), (4, "Com 4★")] {
            if chip(ui, cx.store, s.f_rarity == v, None, None, label, None).clicked() {
                s.f_rarity = v;
            }
        }
        ui.add_space(S3);
        if chip(ui, cx.store, s.f_pool.is_none(), None, None, "Todos os banners", None).clicked() {
            s.f_pool = None;
        }
        for ps in &acc.stats {
            let on = s.f_pool == Some(ps.pool.pool_type);
            if chip(ui, cx.store, on, None, None, &ps.pool.short_name, Some(ps.total as usize)).clicked() {
                s.f_pool = if on { None } else { Some(ps.pool.pool_type) };
            }
        }
        ui.add_space(S3);
        ui.add(egui::TextEdit::singleline(&mut s.query).hint_text("⌕  Buscar item").desired_width(200.0).margin(egui::Margin::symmetric(S2 as i8, 6)));
    });
    ui.add_space(S3);
    let q = fold(s.query.trim());
    let lib_name = |sl: &Slot| item_art(cx.store, &sl.kind, &sl.resource_id, &sl.name, false).name;
    let shown: Vec<&Multi> = acc
        .multis
        .iter()
        .filter(|m| s.f_pool.is_none_or(|t| m.pool_type == t))
        .filter(|m| s.f_rarity == 0 || m.slots.iter().any(|sl| sl.rarity >= s.f_rarity))
        .filter(|m| q.is_empty() || m.slots.iter().any(|sl| fold(&lib_name(sl)).contains(&q) || fold(&sl.name).contains(&q)))
        .collect();
    let pulls: usize = shown.iter().map(|m| m.slots.len()).sum();
    ui.label(RichText::new(format!("{} tiros em {} grupos", fmt_thousands(pulls as u64), shown.len())).size(FS_LABEL).color(FAINT));
    ui.add_space(S2);
    if shown.is_empty() {
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            empty_state(ui, "Nada com esses filtros", "Troque o banner, a raridade ou a busca.");
        });
        return;
    }
    let w = ui.available_width();
    let left_w = 150.0;
    let slot_w = ((w - left_w - S4 * 3.0 - 9.0 * 6.0) / 10.0).clamp(36.0, 84.0);
    let slot_h = slot_w * 4.0 / 3.0;
    let row_h = slot_h + S3 * 2.0;
    let total_h = row_h * shown.len() as f32;
    let (frame, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
    ui.painter().rect(frame, CornerRadius::same(R_PANEL), PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    for (i, m) in shown.iter().enumerate() {
        let row = Rect::from_min_size(pos2(frame.left(), frame.top() + i as f32 * row_h), vec2(w, row_h));
        if !ui.is_rect_visible(row) {
            continue;
        }
        let p = ui.painter_at(row);
        if i > 0 {
            p.line_segment([row.left_top() + vec2(1.0, 0.0), row.right_top() - vec2(1.0, 0.0)], Stroke::new(1.0, with_alpha(LINE, 0.6)));
        }
        let (d, mut hm) = date_br(&m.time);
        if m.single && m.slots.len() > 1 {
            // Avulsos juntos: do primeiro ao último horário da linha.
            let first = date_br(&m.slots[0].time).1;
            if first != hm {
                hm = format!("{first} – {hm}");
            }
        }
        let x = row.left() + S4;
        let dr = text(&p, pos2(x, row.center().y - 18.0), Align2::LEFT_TOP, &d, FontId::new(FS_LABEL, theme::strong()), TEXT);
        let tr = text(&p, pos2(x, dr.bottom() + 1.0), Align2::LEFT_TOP, &hm, mono(11.0), FAINT);
        let pool = acc.pool(m.pool_type).map_or(String::new(), |p| p.short_name.clone());
        let kind = match (m.single, m.slots.len()) {
            (true, 1) => format!("{pool} · tiro único"),
            (true, n) => format!("{pool} · {n} avulsos"),
            _ => pool.clone(),
        };
        text(&p, pos2(x, tr.bottom() + 1.0), Align2::LEFT_TOP, &kind, FontId::proportional(11.0), FAINT);
        for (k, sl) in m.slots.iter().enumerate() {
            let sr = Rect::from_min_size(pos2(row.left() + left_w + S4 + k as f32 * (slot_w + 6.0), row.top() + S3), vec2(slot_w, slot_h));
            let resp = ui.interact(sr, ui.scope_id().with(("convene_slot", i, k)), Sense::hover());
            paint_slot(ui, cx.store, sl, sr, resp.hovered());
            let art = item_art(cx.store, &sl.kind, &sl.resource_id, &sl.name, false);
            let (sd, st) = date_br(&sl.time);
            resp.on_hover_text(format!("{} · {}★\nPity naquele tiro: {}\n{} · {} {}", art.name, sl.rarity, sl.pity, pool, sd, st));
        }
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
    let painted = art.face.as_deref().is_some_and(|uri| {
        if art.weapon {
            assets::paint(&p, uri, r.shrink(r.width() * 0.12), Fit::Contain, vec2(0.5, 0.5), 0.0, tint)
        } else {
            assets::paint(&p, uri, r, Fit::Cover, vec2(0.5, 0.0), 6.0, tint)
        }
    });
    if !painted {
        text(&p, r.center(), Align2::CENTER_CENTER, &format!("{}★", sl.rarity), FontId::proportional(11.0), hex(0x52525B));
    }
    p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0), r.max), CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, bar);
    let stroke = if hovered { STAR } else { edge };
    p.rect_stroke(r, 6, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    text(&p, r.right_top() + vec2(-4.0, 3.0), Align2::RIGHT_TOP, &sl.pity.to_string(), mono(10.0), STAR);
}

// --- Importação, contas e privacidade --------------------------------------

fn rail_cards(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus) {
    let dir = cx.store.data_dir.clone();
    let acc = s.accounts.get(s.sel).cloned();
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Importação").strong().color(STAR));
            if let Some(li) = acc.as_ref().and_then(|a| a.last_import.as_ref()) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(ago(li.imported_at.max(0) as u64)).size(11.0).color(FAINT));
                });
            }
        });
        ui.add_space(S2);
        import_controls(ui, s, st, &dir);
        if let Some(li) = acc.as_ref().and_then(|a| a.last_import.as_ref()) {
            ui.add_space(S2);
            ui.label(
                RichText::new(format!(
                    "Última importação: {} tiros novos em {} banners; {} já estavam guardados.",
                    li.new_pulls, li.pools_with_records, li.duplicates
                ))
                .size(11.0)
                .color(FAINT),
            );
        }
    });
    if s.accounts.len() > 1 {
        ui.add_space(S3);
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Contas").strong().color(STAR));
            ui.add_space(S2);
            for (i, a) in s.accounts.clone().iter().enumerate() {
                let label = format!("{}  ·  {}  ·  {} tiros", convene::mask_id(&a.profile.player_id), a.profile.region, fmt_thousands(a.profile.pulls.max(0) as u64));
                if ui.selectable_label(s.sel == i, label).clicked() {
                    s.sel = i;
                    s.f_pool = None;
                }
            }
        });
    }
    ui.add_space(S3);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Privacidade").strong().color(STAR));
        ui.add_space(S1);
        ui.label(
            RichText::new(
                "Fica só neste computador, no tethys.db. Cada importação soma ao que já está guardado; nada é apagado. \
                 O token da URL é usado na importação e descartado.",
            )
            .size(11.0)
            .color(FAINT),
        );
    });
}

/// Botões de importar, campo de colar, progresso e erro.
fn import_controls(ui: &mut egui::Ui, s: &mut ConveneState, st: &ImportStatus, dir: &Path) {
    let w = ui.available_width();
    let main = ui.add_enabled(
        !st.running,
        egui::Button::new(RichText::new("⟳  Atualizar do jogo").strong().color(ON_SKY)).fill(STAR).min_size(vec2(w, 34.0)).corner_radius(R_CONTROL),
    );
    if main.clicked() {
        s.ctl.start(dir.to_path_buf(), ImportFrom::Game, ui.ctx().clone());
    }
    action_tip(main, "Lê a URL do histórico no log do jogo. Abra Convocar → Histórico no jogo antes.", None);
    ui.add_space(S1);
    if ui.add_enabled(!st.running, egui::Button::new("Colar URL ou caminho do log…").min_size(vec2(w, 30.0)).corner_radius(R_CONTROL)).clicked() {
        s.paste_open = !s.paste_open;
    }
    if s.paste_open {
        ui.add_space(S1);
        let r = ui.add(egui::TextEdit::singleline(&mut s.paste).password(true).hint_text("https://aki-gm-resources… ou C:\\…\\Client.log").desired_width(w));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter || ui.add_enabled(!st.running, egui::Button::new("Importar")).clicked() {
            s.import_pasted(dir, ui.ctx());
        }
        if let Some(e) = &s.paste_error {
            ui.label(RichText::new(e).size(11.0).color(LAMENT));
        }
    }
    if st.running {
        ui.add_space(S2);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(12.0).color(MUTED));
            ui.label(RichText::new(&st.step).size(11.0).color(MUTED));
        });
        if st.total > 0 {
            ui.add(egui::ProgressBar::new(st.done as f32 / st.total as f32).desired_height(4.0).fill(STAR));
        }
    } else if let Some(e) = &st.error {
        ui.add_space(S2);
        ui.label(RichText::new(e).size(FS_LABEL).color(LAMENT));
    } else if let Some(sum) = &s.last_summary {
        ui.add_space(S2);
        let msg = if sum.new_pulls == 0 {
            "Nada novo: todos os tiros já estavam guardados.".to_string()
        } else {
            format!("{} tiros novos guardados.", fmt_thousands(sum.new_pulls as u64))
        };
        ui.label(RichText::new(msg).size(FS_LABEL).color(TEXT));
    }
}

// --- Sem histórico ----------------------------------------------------------

fn empty(ui: &mut egui::Ui, cx: &mut Ctx, s: &mut ConveneState, st: &ImportStatus, area: Rect) {
    let dir = cx.store.data_dir.clone();
    let w = 560.0_f32.min(area.width() - S5 * 2.0);
    let card = Rect::from_min_size(pos2(area.center().x - w / 2.0, area.top() + (area.height() * 0.16).max(S5)), vec2(w, area.height()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
        ui.label(theme::title("Convene e pity", FS_PAGE));
        ui.add_space(S1);
        ui.label(RichText::new("Seu pity em cada banner e o histórico de convocações, guardado neste computador.").color(MUTED));
        ui.add_space(S4);
        theme::panel_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::title("Preserve seu histórico de Convene", FS_PANEL_TITLE));
            ui.add_space(S1);
            ui.label(
                RichText::new("O jogo mostra só os últimos meses. O TETHYS guarda cada importação e soma as próximas, então nada se perde.")
                    .size(FS_LABEL)
                    .color(MUTED),
            );
            ui.add_space(S3);
            for (n, step) in ["Abra o jogo.", "Vá em Convocar → Histórico e espere a lista carregar.", "Volte aqui e clique em Atualizar do jogo."].iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.0, LINE_STRONG));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, (n + 1).to_string(), mono(11.0), TEXT);
                    ui.label(RichText::new(*step).color(TEXT));
                });
                ui.add_space(S1);
            }
            ui.add_space(S3);
            import_controls(ui, s, st, &dir);
            if let Some(e) = &s.load_error {
                ui.add_space(S2);
                ui.label(RichText::new(e).size(FS_LABEL).color(LAMENT));
            }
            ui.add_space(S3);
            ui.label(RichText::new("Fica só neste computador, no tethys.db. O token da URL é usado na importação e descartado.").size(11.0).color(FAINT));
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
    fn data_em_pt() {
        assert_eq!(date_br("2025-03-12 21:04:33"), ("12/03/2025".to_string(), "21:04".to_string()));
    }
}
