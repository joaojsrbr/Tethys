//! Histórico da Rotação ao vivo: as lutas que o overlay gravou ou que vieram de um arquivo
//! `.tethysrun` ([`tethys_sync::run`]).
//!
//! - Cada luta toca de novo no mesmo desenho do overlay ([`tethys_input::rec::Player`]), com uma
//!   barra que mostra quem estava em campo e onde caiu cada golpe.
//! - Importar é soltar o arquivo em qualquer lugar da tela ou clicar; exportar uma e fazer backup
//!   de todas geram o mesmo tipo de arquivo.
//! - Uma luta pode ser cortada, anotada e comparada com outra; ela, uma volta ou um trecho dela vira
//!   rotação alvo ([`super::target`]).
//! - A pasta é relida de segundo em segundo: a luta que o overlay acabou de guardar aparece
//!   sozinha. Só o que mudou é aberto de novo.

use super::overlay::{node, paint_overlay, skill_icon};
use super::*;
use crate::app::Ctx;
use crate::views::teams::{dashed_rect, pill, segmented, Btn};
use egui::{pos2, vec2, Align, Align2, FontId, Layout, Pos2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tethys_input::input;
use tethys_input::rec::{clock, Player};
use tethys_input::team::{self, Team};
use tethys_sync::overlay::{self, Cmd, Config, Skill};
use tethys_sync::run::{self, Run, Stats, EXT};
use tethys_sync::target::{Guide, Tally, Target};

/// De quanto em quanto tempo (s) a pasta é relida.
const POLL: f64 = 1.0;
/// Quanto cada quadro gasta abrindo lutas: um histórico grande enche aos poucos, sem travar.
const LOAD_BUDGET: Duration = Duration::from_millis(8);
/// Com espaço para a lista e a luta lado a lado.
const WIDE: f32 = 900.0;
const LIST_W: f32 = 320.0;
const ROW_H: f32 = 62.0;
const STAGE_H: f32 = 380.0;
const SPEEDS: [f64; 3] = [0.5, 1.0, 2.0];
/// O menor trecho que sobra de um corte (ms).
const MIN_CUT: f64 = 1_000.0;
/// Cor de quem não se sabe quem é.
const NOBODY: Color32 = Color32::from_rgb(0x71, 0x71, 0x7A);

type Stamp = (PathBuf, std::time::SystemTime);

struct Item {
    stamp: Stamp,
    run: Run,
    stats: Stats,
    title: String,
}

struct Open {
    id: String,
    player: Player,
    /// Onde a luta está (ms).
    t: f64,
    playing: bool,
    dev_k: f32,
    /// O nome em edição.
    name: String,
    /// Cortando: de onde até onde fica (ms).
    cut: Option<(f64, f64)>,
    /// A anotação sendo escrita: (ms, texto).
    note: Option<(u32, String)>,
    /// Todas as voltas à vista, e não só as primeiras.
    all_laps: bool,
    /// Como a luta foi contra o alvo (refeito quando ele muda).
    judged: Option<(Target, Tally)>,
}

/// O que aconteceu com o último pedido.
struct Said {
    text: String,
    bad: bool,
}

pub struct RunsState {
    items: Vec<Item>,
    /// Arquivos que não abriram (não tenta de novo enquanto não mudarem).
    broken: HashSet<Stamp>,
    polled: f64,
    /// Ainda há lutas para abrir.
    loading: bool,
    sel: Option<String>,
    open: Option<Open>,
    speed: usize,
    /// Os ícones de cada time já visto (`None`: preparando noutra thread).
    teams: HashMap<[u32; 3], Option<Team>>,
    ready: Arc<Mutex<Vec<[u32; 3]>>>,
    said: Option<Said>,
    /// A última excluída ou cortada, para desfazer, e o corte que sai se ela voltar.
    undo: Option<(Run, Option<String>)>,
    /// Com qual luta a aberta está sendo comparada.
    versus: Option<String>,
    /// O Windows já abre os `.tethysrun` neste TETHYS (`None`: ainda não olhou).
    assoc: Option<bool>,
}

impl Default for RunsState {
    fn default() -> Self {
        RunsState { items: Vec::new(), broken: HashSet::new(), polled: -POLL, loading: false, sel: None, open: None, speed: 1, teams: HashMap::new(), ready: Arc::default(), said: None, undo: None, versus: None, assoc: None }
    }
}

enum Act {
    Import,
    Backup,
    Export(String),
    Delete(String),
    Rename(String, String),
    /// Fica só com um trecho (ms).
    Cut(String, u32, u32),
    Notes(String, Vec<(u32, String)>),
    Undo,
    /// Dois cliques num `.tethysrun` abrem o TETHYS.
    Associate,
}

// ---------------------------------------------------------------------------
// Dados
// ---------------------------------------------------------------------------

/// "21/12/2026" e "14:32", no fuso do PC.
fn when(at: i64) -> Option<(String, String)> {
    #[cfg(windows)]
    let t = (at > 0).then(|| tethys_input::win::local_time(at)).flatten();
    #[cfg(not(windows))]
    let t: Option<[u16; 5]> = Some(at).filter(|_| false).map(|_| [0; 5]);
    t.map(|[y, m, d, h, min]| (format!("{d:02}/{m:02}/{y}"), format!("{h:02}:{min:02}")))
}

/// O nome dado ou, sem ele, a data.
fn title_of(r: &Run) -> String {
    if !r.name.is_empty() {
        return r.name.clone();
    }
    when(r.at).map_or("Luta sem data".into(), |(d, h)| format!("Luta de {}, {h}", &d[..5]))
}

/// "0,42 s".
pub(super) fn secs(ms: u32) -> String {
    let s = ms as f32 / 1_000.0;
    if s < 10.0 { format!("{s:.2} s") } else { format!("{s:.0} s") }.replace('.', ",")
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", fmt_thousands(n as u64), if n == 1 { one } else { many })
}

/// Nome de arquivo que o Windows aceita.
fn file_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    format!("{}.{EXT}", t.trim().trim_end_matches('.'))
}

/// Quem está numa vaga: nome, cor do elemento e retrato.
pub(super) fn who(lib: &Library, team: &[u32; 3], names: &[String; 3], slot: Option<u8>) -> (String, Color32, Option<String>) {
    let Some(n) = slot.map(usize::from) else { return ("Antes da primeira troca".into(), NOBODY, None) };
    match lib.resonator(team[n]) {
        Some(x) => (loc(&x.name).to_owned(), element_color(&element_key(lib, x)), x.icon.clone()),
        None if !names[n].is_empty() => (names[n].clone(), NOBODY, None),
        None => (format!("Vaga {}", n + 1), NOBODY, None),
    }
}

/// [`who`] numa luta.
fn who_in(lib: &Library, r: &Run, slot: Option<u8>) -> (String, Color32, Option<String>) {
    who(lib, &r.team, &r.names, slot)
}

/// Diferença com sinal: "+1,20 s", "−0,42 s" ou "igual".
fn diff(a: u32, b: u32) -> String {
    match a.abs_diff(b) {
        d if d < 10 => "igual".into(),
        d => format!("{}{}", if a > b { "+" } else { "−" }, secs(d)),
    }
}

impl RunsState {
    fn poll(&mut self, ctx: &egui::Context, dir: &Path, live: bool) {
        let now = ctx.input(|i| i.time);
        if !self.loading && now - self.polled < POLL {
            return;
        }
        self.polled = now;
        self.loading = false;
        if !live {
            // Com folga: um batimento atrasado não faz o overlay parecer fechado no meio da luta.
            run::recover(dir, Duration::from_secs(30));
        }
        let files = run::files(dir);
        self.broken.retain(|s| files.contains(s));
        if files.len() == self.items.len() + self.broken.len() && self.items.iter().all(|i| files.contains(&i.stamp)) {
            return;
        }
        let mut old: HashMap<Stamp, Item> = self.items.drain(..).map(|i| (i.stamp.clone(), i)).collect();
        let t0 = Instant::now();
        for stamp in files {
            if self.broken.contains(&stamp) {
                continue;
            }
            if let Some(i) = old.remove(&stamp) {
                self.items.push(i);
            } else if t0.elapsed() > LOAD_BUDGET {
                self.loading = true;
            } else if let Some(run) = run::load(&stamp.0) {
                self.items.push(Item { stats: run.stats(), title: title_of(&run), run, stamp });
            } else {
                self.broken.insert(stamp);
            }
        }
        self.items.sort_by(|a, b| b.run.at.cmp(&a.run.at).then(a.run.id.cmp(&b.run.id)));
        if self.loading {
            ctx.request_repaint();
        }
    }

    /// Os ícones do time de uma luta: montados numa thread, na pasta temporária do sistema.
    fn team(&mut self, ctx: &egui::Context, dir: &Path, ids: [u32; 3]) {
        let out = |ids: [u32; 3]| std::env::temp_dir().join("tethys-times").join(format!("{}-{}-{}", ids[0], ids[1], ids[2]));
        for k in self.ready.lock().unwrap().drain(..) {
            self.teams.insert(k, Some(team::load(ctx, &out(k))));
        }
        if ids == [0; 3] || self.teams.contains_key(&ids) {
            return;
        }
        self.teams.insert(ids, None);
        let (db, to, ready, ctx) = (dir.to_path_buf(), out(ids), self.ready.clone(), ctx.clone());
        std::thread::spawn(move || {
            // Sem os ícones, a luta toca com as letras das teclas.
            let _ = overlay::team_from_db(&db, &to, &ids);
            ready.lock().unwrap().push(ids);
            ctx.request_repaint();
        });
    }

    fn say(&mut self, text: impl Into<String>) {
        self.said = Some(Said { text: text.into(), bad: false });
    }

    pub(super) fn fail(&mut self, text: impl Into<String>) {
        self.said = Some(Said { text: text.into(), bad: true });
    }

    /// Põe os arquivos no histórico e diz o que entrou, o que já estava e o que não abriu.
    pub fn import(&mut self, dir: &Path, paths: &[PathBuf]) {
        let (mut added, mut known, mut bad) = (Vec::new(), Vec::new(), 0);
        let mut errors = Vec::new();
        for p in paths {
            match run::import(dir, p) {
                Ok(i) => {
                    added.extend(i.added);
                    known.extend(i.known);
                    bad += i.bad;
                }
                Err(e) => errors.push(format!("{}: {e:#}.", p.file_name().unwrap_or_default().to_string_lossy())),
            }
        }
        self.undo = None;
        self.sel = added.first().or(known.first()).cloned().or(self.sel.take());
        self.polled = -POLL;
        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("{}.", plural(added.len(), "luta importada", "lutas importadas")));
        }
        if !known.is_empty() {
            parts.push(format!("{} no histórico.", plural(known.len(), "já estava", "já estavam")));
        }
        if bad > 0 {
            parts.push(format!("{} no arquivo.", plural(bad, "luta estragada", "lutas estragadas")));
        }
        let failed = !errors.is_empty();
        parts.extend(errors);
        if parts.is_empty() {
            parts.push("O arquivo não tem nenhuma luta.".into());
        }
        self.said = Some(Said { text: parts.join(" "), bad: failed });
    }

    fn act(&mut self, dir: &Path, a: Act) {
        let dialog = |title: &str| rfd::FileDialog::new().set_title(title).add_filter("Lutas do TETHYS", &[EXT]);
        let find = |items: &[Item], id: &str| items.iter().position(|i| i.run.id == id);
        match a {
            Act::Import => {
                if let Some(p) = dialog("Importar lutas").pick_files() {
                    self.import(dir, &p);
                }
            }
            Act::Backup => {
                let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
                let day = when(ms).map_or(String::new(), |(d, _)| format!(" {}", d.replace('/', "-")));
                let Some(to) = dialog("Backup de todas as lutas").set_file_name(file_name(&format!("Lutas do TETHYS{day}"))).save_file() else { return };
                let runs: Vec<&Run> = self.items.iter().map(|i| &i.run).collect();
                match run::export(&to, &runs) {
                    Ok(()) => self.say(format!("Backup com {} em {}.", plural(runs.len(), "luta", "lutas"), to.display())),
                    Err(e) => self.fail(format!("O backup não saiu: {e:#}.")),
                }
            }
            Act::Export(id) => {
                let Some(i) = find(&self.items, &id) else { return };
                let Some(to) = dialog("Exportar a luta").set_file_name(file_name(&self.items[i].title)).save_file() else { return };
                match run::export(&to, &[&self.items[i].run]) {
                    Ok(()) => self.say(format!("Exportada em {}.", to.display())),
                    Err(e) => self.fail(format!("A luta não foi exportada: {e:#}.")),
                }
            }
            Act::Delete(id) => {
                let Some(i) = find(&self.items, &id) else { return };
                match run::remove(dir, &id) {
                    Ok(()) => {
                        let it = self.items.remove(i);
                        // A de baixo (ou a última) toma o lugar.
                        self.sel = self.items.get(i).or(self.items.last()).map(|x| x.run.id.clone());
                        self.say(format!("\"{}\" foi excluída.", it.title));
                        self.undo = Some((it.run, None));
                    }
                    Err(e) => self.fail(format!("Não deu para excluir: {e:#}.")),
                }
            }
            Act::Undo => {
                let Some((r, cut)) = self.undo.take() else { return };
                match run::save(dir, &r) {
                    Ok(()) => {
                        if let Some(c) = cut {
                            let _ = run::remove(dir, &c);
                        }
                        self.sel = Some(r.id);
                        self.said = None;
                        self.polled = -POLL;
                    }
                    Err(e) => {
                        self.undo = Some((r, cut));
                        self.fail(format!("Não deu para trazer de volta: {e:#}."));
                    }
                }
            }
            Act::Cut(id, from, to) => {
                let Some(i) = find(&self.items, &id) else { return };
                let old = &self.items[i].run;
                let Some(new) = old.cut(from, to) else { return self.fail("Não há nenhum comando nesse trecho.") };
                if new.id == old.id {
                    return self.say("Todos os comandos estão dentro do trecho: não há o que cortar.");
                }
                // A nova entra antes de a antiga sair: uma falha no meio não perde a luta.
                let r = run::save(dir, &new).and_then(|()| run::remove(dir, &id));
                self.polled = -POLL;
                match r {
                    Ok(()) => {
                        self.said = Some(Said { text: format!("Cortada: ficaram {}.", secs(new.ms)), bad: false });
                        self.undo = Some((self.items.remove(i).run, Some(new.id.clone())));
                        self.sel = Some(new.id);
                    }
                    Err(e) => self.fail(format!("Não deu para cortar: {e:#}.")),
                }
            }
            Act::Notes(id, notes) => {
                let Some(i) = find(&self.items, &id) else { return };
                let it = &mut self.items[i];
                let old = std::mem::replace(&mut it.run.notes, notes);
                if let Err(e) = run::save(dir, &it.run) {
                    it.run.notes = old;
                    self.fail(format!("A anotação não foi guardada: {e:#}."));
                }
            }
            Act::Associate => match crate::assoc::register() {
                Ok(()) => {
                    self.assoc = Some(true);
                    self.say(format!("Pronto: dois cliques num arquivo .{EXT} abrem a luta aqui."));
                }
                Err(e) => self.fail(format!("O Windows não deixou: {e:#}.")),
            },
            Act::Rename(id, name) => {
                let Some(i) = find(&self.items, &id) else { return };
                let it = &mut self.items[i];
                let old = std::mem::replace(&mut it.run.name, name.trim().chars().take(60).collect());
                match run::save(dir, &it.run) {
                    Ok(()) => it.title = title_of(&it.run),
                    Err(e) => {
                        it.run.name = old;
                        self.fail(format!("O nome não foi guardado: {e:#}."));
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

/// Arquivos soltos na janela, e o aviso de onde soltar enquanto passam por cima. `true` se algum
/// foi solto (a tela muda para o histórico).
pub fn drops(ui: &egui::Ui, st: &mut RunsState, dir: &Path) -> bool {
    let ctx = ui.ctx();
    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        let r = ui.max_rect().shrink(S3);
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("lutas_soltar")));
        p.rect_filled(r, R_PANEL, with_alpha(BASE, 0.88));
        dashed_rect(&p, r.shrink(1.0), Stroke::new(1.5, with_alpha(STAR, 0.7)));
        p.text(r.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, "Solte para importar", FontId::new(FS_READOUT, theme::strong()), STAR);
        p.text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, format!("Arquivos .{EXT}, um ou vários"), FontId::proportional(FS_CONTROL), MUTED);
    }
    let paths: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    if paths.is_empty() {
        return false;
    }
    st.import(dir, &paths);
    true
}

/// `target`: a rotação alvo de agora. Devolve o trecho que a pessoa quis usar como alvo.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut RunsState, lib: &Library, c: &Config, dir: &Path, live: bool, target: Option<&Target>) -> Option<Target> {
    let ctx = ui.ctx().clone();
    let mut want = None;
    st.poll(&ctx, dir, live);
    let mut act = None;
    said(ui, st, &mut act);
    if st.items.is_empty() && !st.loading {
        let sub = if c.record { "A próxima luta com o overlay aberto aparece aqui sozinha." } else { "Ligue \"Gravar as lutas\" e jogue com o overlay aberto." };
        if drop_zone(ui, vec2(ui.available_width(), 260.0), "Nenhuma luta ainda", &format!("{sub} Ou arraste um arquivo .{EXT} para cá, ou clique para escolher.")).clicked() {
            act = Some(Act::Import);
        }
    } else {
        if !st.sel.as_ref().is_some_and(|s| st.items.iter().any(|i| i.run.id == *s)) && !st.loading {
            st.sel = st.items.first().map(|i| i.run.id.clone());
        }
        let w = ui.available_width();
        if w >= WIDE {
            // A lista vai até onde a luta termina (medida no quadro anterior).
            let hid = egui::Id::unique("lutas_altura");
            let h = ctx.data(|d| d.get_temp::<f32>(hid)).unwrap_or(640.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = S4;
                ui.allocate_ui_with_layout(vec2(LIST_W, 0.0), Layout::top_down(Align::Min), |ui| list(ui, cx, st, lib, h, &mut act));
                let r = ui.allocate_ui_with_layout(vec2(w - LIST_W - S4, 0.0), Layout::top_down(Align::Min), |ui| detail(ui, cx, st, lib, c, dir, target, &mut act, &mut want));
                let used = r.response.rect.height().max(480.0);
                if (used - h).abs() > 0.5 {
                    ctx.data_mut(|d| d.insert_temp(hid, used));
                    ctx.request_repaint();
                }
            });
        } else {
            list(ui, cx, st, lib, 380.0, &mut act);
            ui.add_space(S5);
            detail(ui, cx, st, lib, c, dir, target, &mut act, &mut want);
        }
    }
    if let Some(a) = act {
        st.act(dir, a);
    }
    want
}

/// O resultado do último pedido, com o desfazer quando ele cabe.
fn said(ui: &mut egui::Ui, st: &mut RunsState, act: &mut Option<Act>) {
    let Some(s) = &st.said else { return };
    let (mut close, color) = (false, if s.bad { LAMENT } else { TEXT });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = S3;
        ui.label(RichText::new(&s.text).color(color).size(FS_CONTROL));
        if st.undo.is_some() && pill(ui, "Desfazer", Btn::Ghost, true).clicked() {
            *act = Some(Act::Undo);
        }
        if pill(ui, "Ok", Btn::Ghost, true).clicked() {
            close = true;
        }
    });
    ui.add_space(S3);
    if close {
        st.said = None;
        st.undo = None;
    }
}

/// Área tracejada que recebe arquivos: soltar vale na tela toda, clicar abre o seletor.
fn drop_zone(ui: &mut egui::Ui, size: Vec2, title: &str, sub: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let p = ui.painter();
    p.rect_filled(r, R_PANEL, with_alpha(STAR, 0.02 + 0.03 * hov));
    dashed_rect(p, r.shrink(1.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.7), hov)));
    let t = p.layout_no_wrap(title.to_owned(), FontId::new(if size.y > 120.0 { FS_PANEL_TITLE } else { FS_CONTROL }, theme::strong()), STAR);
    let mut job = egui::text::LayoutJob::simple(sub.to_owned(), FontId::proportional(FS_LABEL), MUTED, (size.x - 2.0 * S4).min(460.0));
    job.halign = Align::Center;
    let s = p.layout_job(job);
    let y = r.center().y - (t.size().y + S1 + s.size().y) / 2.0;
    let below = y + t.size().y + S1;
    p.galley(pos2(r.center().x - t.size().x / 2.0, y), t, STAR);
    p.galley(pos2(r.center().x, below), s, MUTED);
    crate::motion::focus_ring(ui, &resp, r, R_PANEL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn list(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut RunsState, lib: &Library, h: f32, act: &mut Option<Act>) {
    let top = ui.cursor().top();
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = S2;
    if drop_zone(ui, vec2(w, 72.0), "Importar", &format!("Arraste um .{EXT} ou clique para escolher")).clicked() {
        *act = Some(Act::Import);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(plural(st.items.len(), "luta", "lutas")).color(MUTED).size(FS_LABEL));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let b = pill(ui, &format!("{} Backup de todas", theme::icon::DATABASE), Btn::Ghost, !st.items.is_empty() && !st.loading);
            if action_tip(b, "Gera um arquivo só com todo o histórico. Para trazer de volta, importe ele.", None).clicked() {
                *act = Some(Act::Backup);
            }
        });
    });
    if !st.broken.is_empty() {
        ui.label(RichText::new(format!("{} na pasta de lutas.", plural(st.broken.len(), "arquivo não abriu", "arquivos não abriram"))).color(LAMENT).size(FS_LABEL));
    }
    if !*st.assoc.get_or_insert_with(crate::assoc::registered) {
        let b = pill(ui, &format!("{} Abrir com dois cliques", theme::icon::LINK), Btn::Ghost, true);
        if action_tip(b, &format!("Dois cliques num .{EXT} no Windows abrem a luta aqui"), None).clicked() {
            *act = Some(Act::Associate);
        }
    }
    let left = (h - (ui.cursor().top() - top)).max(3.0 * ROW_H);
    let mut pick = None;
    egui::ScrollArea::vertical().id_salt("lutas_lista").max_height(left).auto_shrink([false, true]).show_rows(ui, ROW_H, st.items.len(), |ui, rows| {
        for it in &st.items[rows] {
            let on = st.sel.as_deref() == Some(&it.run.id);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let p = ui.painter().clone();
            let fill = if on { ACTIVE } else { with_alpha(STAR, 0.02 + 0.04 * hov) };
            p.rect(r, R_PANEL, fill, Stroke::new(1.0, if on { LINE_STRONG } else { mix(LINE, LINE_STRONG, hov) }), egui::StrokeKind::Inside);
            // O time, encavalado; sem time, só o texto.
            let team: Vec<u8> = (0..3).filter(|n| it.run.team[*n as usize] != 0).collect();
            for n in team.iter().rev() {
                let (_, color, icon) = who_in(lib, &it.run, Some(*n));
                let k = team.iter().position(|x| x == n).unwrap_or(0) as f32;
                avatar(ui, cx.store, Rect::from_center_size(pos2(r.left() + S3 + 14.0 + 20.0 * k, r.center().y), Vec2::splat(28.0)), icon.as_deref(), color);
            }
            let x = r.left() + S3 + if team.is_empty() { 0.0 } else { 28.0 + 20.0 * (team.len() - 1) as f32 + S3 };
            let tw = r.right() - S3 - x;
            text_elided(&p, pos2(x, r.center().y - 18.0), &it.title, FontId::proportional(FS_CONTROL), if on { STAR } else { mix(TEXT, STAR, hov) }, tw);
            // Com nome próprio, a data vai na segunda linha.
            let day = when(it.run.at).filter(|_| !it.run.name.is_empty()).map_or(String::new(), |(d, _)| format!("{} · ", &d[..5]));
            let sub = format!("{day}{} · {}", clock(it.run.ms as i64), plural(it.stats.commands as usize, "comando", "comandos"));
            text_elided(&p, pos2(x, r.center().y + 3.0), &sub, FontId::proportional(FS_LABEL), MUTED, tw);
            crate::motion::focus_ring(ui, &resp, r, R_PANEL);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                pick = Some(it.run.id.clone());
            }
        }
    });
    if pick.is_some() {
        st.sel = pick;
    }
}

#[allow(clippy::too_many_arguments)]
fn detail(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut RunsState, lib: &Library, c: &Config, dir: &Path, target: Option<&Target>, act: &mut Option<Act>, want: &mut Option<Target>) {
    let ctx = ui.ctx().clone();
    let Some(i) = st.items.iter().position(|i| Some(&i.run.id) == st.sel.as_ref()) else {
        ui.label(RichText::new("Abrindo as lutas…").color(MUTED));
        return;
    };
    let ids = st.items[i].run.team;
    st.team(&ctx, dir, ids);
    let it = &st.items[i];
    let still = theme::reduced(&ctx);
    if st.open.as_ref().is_none_or(|o| o.id != it.run.id) {
        // A que o clique escolheu já sai tocando; com "Reduzir movimento", espera o play.
        st.open = Some(Open { id: it.run.id.clone(), player: Player::new(it.run.clone()), t: 0.0, playing: !still, dev_k: 0.0, name: it.run.name.clone(), cut: None, note: None, all_laps: false, judged: None });
    }
    let Some(o) = &mut st.open else { return };
    let len = it.run.ms as f64;

    // Nome, data e o que dá para fazer com ela.
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = S2;
        if pill(ui, "Excluir", Btn::Ghost, true).clicked() {
            *act = Some(Act::Delete(it.run.id.clone()));
        }
        if action_tip(pill(ui, &format!("{} Exportar", theme::icon::ARROW_UP_RIGHT), Btn::Ghost, true), "Gera um arquivo só com esta luta, para guardar ou mandar para alguém", None).clicked() {
            *act = Some(Act::Export(it.run.id.clone()));
        }
        let hint = title_of(&Run { name: String::new(), at: it.run.at, ..Run::default() });
        let te = ui.add(egui::TextEdit::singleline(&mut o.name).hint_text(hint).font(FontId::new(FS_PANEL_TITLE, theme::strong())).char_limit(60).desired_width(ui.available_width() - S2));
        if te.lost_focus() && o.name.trim() != it.run.name {
            *act = Some(Act::Rename(it.run.id.clone(), o.name.clone()));
        }
    });
    let mut about: Vec<String> = when(it.run.at).map(|(d, h)| format!("{d} às {h}")).into_iter().collect();
    about.extend((0..3).filter(|n| it.run.team[*n as usize] != 0 || !it.run.names[*n as usize].is_empty()).map(|n| who_in(lib, &it.run, Some(n)).0));
    ui.add_space(S1);
    ui.add(egui::Label::new(RichText::new(about.join(" · ")).color(MUTED).size(FS_LABEL)).wrap());
    ui.add_space(S3);

    // Teclado: espaço toca e para, as setas andam 1 s (sem roubar de quem está digitando).
    if ctx.memory(|m| m.focused().is_none()) {
        let (space, l, r) = ctx.input_mut(|i| {
            let mut k = |key| i.consume_key(egui::Modifiers::NONE, key);
            (k(egui::Key::Space), k(egui::Key::ArrowLeft), k(egui::Key::ArrowRight))
        });
        if space {
            toggle(o, len);
        }
        if l || r {
            o.t = (o.t + if r { 1_000.0 } else { -1_000.0 }).clamp(0.0, len);
        }
    }
    // Com o mouse na linha do tempo ela para, para dar para ler os tempos.
    let over_id = egui::Id::unique("lutas_mouse");
    let over = ctx.data(|d| d.get_temp::<bool>(over_id)).unwrap_or(false);
    if o.playing && !over {
        o.t += ui.input(|i| i.stable_dt).min(0.1) as f64 * 1_000.0 * SPEEDS[st.speed];
        if o.t >= len {
            (o.t, o.playing) = (len, false);
        }
        crate::motion::ambient(&ctx, 16);
    }
    let clock_t = o.player.seek(o.t as i64, c);

    let (rect, stage) = ui.allocate_exact_size(vec2(ui.available_width(), STAGE_H), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, R_PANEL, PANEL);
    for n in 0..3u8 {
        let k = ctx.animate_bool_with_time(egui::Id::unique(("lutas_cena", n)), o.player.live.active == Some(n), 0.4);
        let art = cx.store.detail(it.run.team[n as usize]).and_then(|d| d.art.banner.clone().or(d.art.card.clone()));
        if let Some(a) = art.filter(|_| k > 0.01) {
            crate::assets::paint(&p, &cx.store.asset_uri(&a), rect, crate::assets::Fit::Cover, vec2(0.5, 0.25), R_PANEL as f32, with_alpha(Color32::WHITE, 0.45 * k));
        }
    }
    let cfg = o.player.config(c);
    let none = Team::default();
    let team = st.teams.get(&ids).and_then(Option::as_ref).unwrap_or(&none);
    let now_over = paint_overlay(ui, rect, &o.player.live, team, &cfg, &mut o.dev_k, clock_t, 1.0);
    if now_over != over {
        ctx.data_mut(|d| d.insert_temp(over_id, now_over));
        ctx.request_repaint();
    }
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    if stage.clicked() {
        toggle(o, len);
    }
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        if play_button(ui, o.playing).clicked() {
            toggle(o, len);
        }
        let (r, _) = ui.allocate_exact_size(vec2(96.0, 36.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, format!("{} / {}", clock(o.t as i64), clock(len as i64)), FontId::proportional(FS_CONTROL), TEXT);
        if let Some(k) = segmented(ui, "lutas_vel", &["0,5×", "1×", "2×"], st.speed) {
            st.speed = k;
        }
        if pill(ui, "Cortar", Btn::Ghost, o.cut.is_none()).clicked() {
            (o.cut, o.note, o.playing) = (Some((0.0, len)), None, false);
        }
        if action_tip(pill(ui, "Anotar", Btn::Ghost, o.note.is_none()), "Escreve uma nota neste instante da luta", None).clicked() {
            (o.note, o.cut, o.playing) = (Some((o.t as u32, String::new())), None, false);
        }
        let b = pill(ui, &format!("{} Comparar", theme::icon::COLUMNS), Btn::Ghost, st.items.len() > 1);
        egui::Popup::menu(&b).width(320.0).show(|ui| {
            egui::ScrollArea::vertical().id_salt("lutas_comparar").max_height(320.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for x in st.items.iter().filter(|x| x.run.id != it.run.id) {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                    let hov = resp.hovered() || resp.has_focus();
                    let p = ui.painter();
                    p.rect_filled(r, R_CONTROL, with_alpha(STAR, if hov { 0.08 } else { 0.0 }));
                    text_elided(p, pos2(r.left() + S2, r.top() + 5.0), &x.title, FontId::proportional(FS_CONTROL), if hov { STAR } else { TEXT }, r.width() - 2.0 * S2);
                    let names: Vec<String> = (0..3).filter(|n| x.run.team[*n as usize] != 0).map(|n| who_in(lib, &x.run, Some(n)).0).collect();
                    let sub = [vec![clock(x.run.ms as i64)], names].concat().join(" · ");
                    text_elided(p, pos2(r.left() + S2, r.top() + 24.0), &sub, FontId::proportional(FS_LABEL), MUTED, r.width() - 2.0 * S2);
                    if resp.clicked() {
                        st.versus = Some(x.run.id.clone());
                        ui.close();
                    }
                }
            });
        });
        if action_tip(pill(ui, "Usar como alvo", Btn::Ghost, true), "O overlay mostra esta sequência passo a passo no jogo", None).clicked() {
            *want = Some(Target { name: it.title.clone(), ..Target::from_run(&it.run, 0, u32::MAX) });
        }
        let g = ui.painter().layout_no_wrap("Espaço toca e para, as setas andam 1 s".to_owned(), FontId::proportional(FS_LABEL), FAINT);
        if ui.available_width() > g.size().x + S3 {
            ui.label(RichText::new("Espaço toca e para, as setas andam 1 s").color(FAINT).size(FS_LABEL));
        }
    });
    ui.add_space(S2);
    if let Some(t) = scrub(ui, cx, lib, it, o.t, &mut o.cut) {
        o.t = t;
        ctx.request_repaint();
    }
    if o.cut.is_some() {
        ui.add_space(S3);
        cutting(ui, it, o, act, want);
    }
    if o.note.is_some() || !it.run.notes.is_empty() {
        ui.add_space(S3);
        ui.scope(|ui| notes(ui, it, o, act));
    }
    ui.add_space(S4);
    // Contra o alvo: só faz sentido com o mesmo time.
    let rival = target.filter(|t| !t.steps.is_empty() && (t.team == it.run.team || t.team == [0; 3] || it.run.team == [0; 3]));
    if let Some(t) = rival.filter(|t| o.judged.as_ref().is_none_or(|j| j.0 != **t)) {
        o.judged = Some((t.clone(), Guide::judge(t, &it.run)));
    }
    let judged = o.judged.as_ref().filter(|_| rival.is_some());
    if let Some(t) = numbers(ui, cx, lib, it, judged) {
        (o.t, o.playing) = (t, true);
    }
    if !it.stats.laps.is_empty() {
        ui.add_space(S3);
        laps(ui, it, o, want);
    }
    let other = st.versus.as_ref().and_then(|v| st.items.iter().find(|x| x.run.id == *v && x.run.id != it.run.id));
    if let Some(b) = other {
        ui.add_space(S3);
        if versus(ui, cx, lib, it, b) {
            st.versus = None;
        }
    }
}

/// Embaixo da barra, enquanto a pessoa escolhe o trecho: onde ele começa e acaba e o que fazer.
fn cutting(ui: &mut egui::Ui, it: &Item, o: &mut Open, act: &mut Option<Act>, want: &mut Option<Target>) {
    let Some((mut a, mut b)) = o.cut else { return };
    let t = o.t;
    let mut stop = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        ui.label(RichText::new(format!("Fica de {} a {} ({})", clock(a as i64), clock(b as i64), secs((b - a) as u32))).color(STAR).size(FS_CONTROL));
        if action_tip(pill(ui, "Começar aqui", Btn::Ghost, t + MIN_CUT <= b), "O trecho começa onde a luta está agora", None).clicked() {
            a = t;
        }
        if action_tip(pill(ui, "Terminar aqui", Btn::Ghost, t >= a + MIN_CUT), "O trecho acaba onde a luta está agora", None).clicked() {
            b = t;
        }
        let whole = a <= 0.0 && b >= it.run.ms as f64;
        if action_tip(pill(ui, "Guardar o corte", Btn::Primary, !whole), "O que está fora sai da luta. Dá para desfazer.", None).clicked() {
            *act = Some(Act::Cut(it.run.id.clone(), a as u32, b.ceil() as u32));
            stop = true;
        }
        if pill(ui, "Usar o trecho como alvo", Btn::Ghost, !whole).clicked() {
            *want = Some(Target { name: it.title.clone(), ..Target::from_run(&it.run, a as u32, b.ceil() as u32) });
            stop = true;
        }
        stop |= pill(ui, "Cancelar", Btn::Ghost, true).clicked();
    });
    ui.label(RichText::new("Arraste as pontas do trecho na barra.").color(MUTED).size(FS_LABEL));
    o.cut = (!stop).then_some((a, b));
}

/// As anotações da luta, em ordem, e a que está sendo escrita.
fn notes(ui: &mut egui::Ui, it: &Item, o: &mut Open, act: &mut Option<Act>) {
    if let Some((t, text)) = &mut o.note {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            ui.label(RichText::new(clock(*t as i64)).color(STAR).size(FS_CONTROL));
            let te = ui.add(egui::TextEdit::singleline(text).hint_text("O que aconteceu aqui").char_limit(run::MAX_NAME).desired_width((ui.available_width() - 220.0).clamp(160.0, 420.0)));
            let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            let ready = !text.trim().is_empty();
            if (pill(ui, "Guardar", Btn::Primary, ready).clicked() || (te.lost_focus() && enter)) && ready {
                let mut all = it.run.notes.clone();
                all.push((*t, text.trim().to_owned()));
                all.sort_by_key(|n| n.0);
                *act = Some(Act::Notes(it.run.id.clone(), all));
                close = true;
            }
            close |= pill(ui, "Cancelar", Btn::Ghost, true).clicked() || esc;
            // O campo nasce pronto para escrever; depois o foco é de quem a pessoa escolher.
            let first = te.id.with("nasceu");
            if ui.data(|d| d.get_temp::<u32>(first)) != Some(*t) {
                ui.data_mut(|d| d.insert_temp(first, *t));
                te.request_focus();
            }
            if close {
                ui.data_mut(|d| d.remove::<u32>(first));
            }
        });
        if close {
            o.note = None;
        }
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, (t, text)) in it.run.notes.iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let p = ui.painter().clone();
        p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.05 * hov));
        p.text(r.left_center() + vec2(S2, 0.0), Align2::LEFT_CENTER, clock(*t as i64), FontId::proportional(FS_CONTROL), STAR);
        text_elided(&p, pos2(r.left() + 64.0, r.center().y - 8.0), text, FontId::proportional(FS_CONTROL), TEXT, r.width() - 110.0);
        let xr = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(26.0));
        let x = ui.interact(xr, resp.id.with("tirar"), Sense::click());
        theme::paint_icon(&p, xr.center(), theme::icon::X, 13.0, if x.hovered() || x.has_focus() { STAR } else { FAINT });
        crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
        if resp.hovered() || x.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if action_tip(x, "Apagar a anotação", None).clicked() {
            let mut all = it.run.notes.clone();
            all.remove(i);
            *act = Some(Act::Notes(it.run.id.clone(), all));
        } else if resp.clicked() {
            o.t = *t as f64;
        }
    }
}

/// Cada volta da rotação: quanto durou, contra a mais rápida. Clicar vai para o começo dela.
fn laps(ui: &mut egui::Ui, it: &Item, o: &mut Open, want: &mut Option<Target>) {
    const FEW: usize = 8;
    let all = &it.stats.laps;
    let len = |l: &run::Lap| l.to - l.from;
    let whole: Vec<u32> = all.iter().filter(|l| l.whole).map(len).collect();
    let (best, worst) = (whole.iter().min().copied().unwrap_or(0), whole.iter().max().copied().unwrap_or(0));
    let top = all.iter().map(len).max().unwrap_or(1).max(1);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = S1;
        ui.label(theme::title("Voltas", FS_CONTROL));
        ui.label(RichText::new("Uma volta fecha quando quem abriu a luta retorna depois de todos jogarem.").color(MUTED).size(FS_LABEL));
        ui.add_space(S2);
        let shown = if o.all_laps { all.len() } else { FEW.min(all.len()) };
        for (i, l) in all[..shown].iter().enumerate() {
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = S3;
                if action_tip(pill(ui, "Usar como alvo", Btn::Ghost, l.whole), if l.whole { "O overlay mostra esta volta, repetindo" } else { "A luta acabou antes de esta volta fechar" }, None).clicked() {
                    *want = Some(Target { name: format!("{}, volta {}", it.title, i + 1), repeat: true, ..Target::from_run(&it.run, l.from, l.to) });
                }
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let now = o.t >= l.from as f64 && o.t < l.to as f64;
                let p = ui.painter();
                p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.05 * hov + if now { 0.04 } else { 0.0 }));
                let y = r.center().y;
                p.text(pos2(r.left() + S2, y), Align2::LEFT_CENTER, format!("Volta {}", i + 1), FontId::proportional(FS_CONTROL), if now { STAR } else { TEXT });
                p.text(pos2(r.left() + 128.0, y), Align2::RIGHT_CENTER, secs(len(l)), FontId::new(FS_CONTROL, theme::strong()), STAR);
                let note = match len(l) {
                    _ if !l.whole => "incompleta".to_owned(),
                    d if whole.len() > 1 && d == best => "a mais rápida".into(),
                    d if whole.len() > 2 && d == worst => format!("{}, a mais lenta", diff(d, best)),
                    _ if whole.len() < 2 => String::new(),
                    d => diff(d, best),
                };
                let g = p.layout_no_wrap(note, FontId::proportional(FS_LABEL), MUTED);
                let bar = Rect::from_min_max(pos2(r.left() + 128.0 + S4, y - 3.0), pos2(r.right() - 150.0, y + 3.0));
                if bar.width() > 40.0 {
                    p.rect_filled(bar, 3.0, with_alpha(STAR, 0.06));
                    let k = len(l) as f32 / top as f32;
                    let color = with_alpha(STAR, if !l.whole { 0.2 } else if len(l) == best { 0.85 } else { 0.45 });
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, bar.height())), 3.0, color);
                }
                p.galley(pos2(r.right() - S2 - g.size().x, y - g.size().y / 2.0), g, MUTED);
                crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if action_tip(resp, "Ver esta volta", None).clicked() {
                    (o.t, o.playing) = (l.from as f64, true);
                }
            });
        }
        if all.len() > FEW && pill(ui, &if o.all_laps { "Mostrar menos".to_owned() } else { format!("Mostrar as {} voltas", all.len()) }, Btn::Ghost, true).clicked() {
            o.all_laps = !o.all_laps;
        }
    });
}

/// Duas lutas lado a lado, começando juntas e na mesma escala: `a` é a aberta (clara), `b` a outra
/// (apagada). `true`: fechar a comparação.
fn versus(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, a: &Item, b: &Item) -> bool {
    const NAME_W: f32 = 190.0;
    const FIELD_W: f32 = 110.0;
    const USE_W: f32 = 88.0;
    let mut close = false;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), Layout::right_to_left(Align::Center), |ui| {
            close = pill(ui, "Fechar", Btn::Ghost, true).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(theme::title("Comparação", FS_CONTROL));
            });
        });
        let len = a.run.ms.max(b.run.ms).max(1) as f32;
        for (it, color) in [(a, STAR), (b, MUTED)] {
            ui.add_space(S2);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            let p = ui.painter().clone();
            text_elided(&p, r.min, &it.title, FontId::proportional(FS_LABEL), color, r.width() - 70.0);
            p.text(r.right_top(), Align2::RIGHT_TOP, clock(it.run.ms as i64), FontId::proportional(FS_LABEL), color);
            let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 26.0), r.max);
            p.rect_filled(bar, 3.0, with_alpha(STAR, 0.03));
            field(ui, cx, lib, it, bar, len);
        }
        ui.add_space(S4);
        // O primeiro número é sempre o da luta aberta.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S5 + S2, S3);
            fact(ui, "Duração", &diff(a.run.ms, b.run.ms), false);
            if let (Some(x), Some(y)) = (a.stats.gap, b.stats.gap) {
                fact(ui, "De um comando ao próximo", &format!("{} contra {}", secs(x), secs(y)), false);
            }
            let best = |i: &Item| i.stats.laps.iter().filter(|l| l.whole).map(|l| l.to - l.from).min();
            if let (Some(x), Some(y)) = (best(a), best(b)) {
                fact(ui, "Volta mais rápida", &format!("{} contra {}", secs(x), secs(y)), false);
            }
            fact(ui, "Trocas", &format!("{} contra {}", a.stats.switches, b.stats.switches), false);
        });
        ui.add_space(S4);
        // Pela pessoa, e não pela vaga: o mesmo time pode ter entrado noutra ordem.
        let slot = |r: &Run, id: u32| r.team.iter().position(|x| *x == id);
        let mut ids: Vec<u32> = Vec::new();
        for id in a.run.team.iter().chain(&b.run.team) {
            if *id != 0 && !ids.contains(id) {
                ids.push(*id);
            }
        }
        if ids.is_empty() {
            ui.label(RichText::new("Sem o time das lutas, não dá para comparar por personagem.").color(MUTED).size(FS_LABEL));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = S1;
            ui.label(RichText::new("Tempo em campo e usos por personagem:").color(MUTED).size(FS_LABEL));
            ui.label(RichText::new("esta luta").color(STAR).size(FS_LABEL));
            ui.label(RichText::new("e a outra").color(MUTED).size(FS_LABEL));
        });
        ui.add_space(S1);
        ui.spacing_mut().item_spacing.y = S2;
        for id in ids {
            let (sa, sb) = (slot(&a.run, id), slot(&b.run, id));
            let (name, color, icon) = match (sa, sb) {
                (Some(n), _) => who_in(lib, &a.run, Some(n as u8)),
                (_, n) => who_in(lib, &b.run, n.map(|n| n as u8)),
            };
            let w = ui.available_width();
            let uses_w = USE_W * Stats::COUNTED.len() as f32;
            let narrow = w < NAME_W + FIELD_W + uses_w;
            let (r, _) = ui.allocate_exact_size(vec2(w, if narrow { 78.0 } else { 40.0 }), Sense::hover());
            let p = ui.painter().clone();
            let cy = r.top() + 20.0;
            avatar(ui, cx.store, Rect::from_center_size(pos2(r.left() + 16.0, cy), Vec2::splat(32.0)), icon.as_deref(), color);
            text_elided(&p, pos2(r.left() + 32.0 + S3, cy - 8.0), &name, FontId::proportional(FS_CONTROL), TEXT, NAME_W - 32.0 - 2.0 * S3);
            // Dois números juntos, o desta luta e o da outra; quem não jogou nela fica com um traço.
            let pair = |at: Pos2, x: Option<String>, y: Option<String>| {
                let r = p.text(at, Align2::LEFT_CENTER, x.unwrap_or("–".into()), FontId::proportional(FS_CONTROL), STAR);
                p.text(pos2(r.right() + S2, at.y), Align2::LEFT_CENTER, y.unwrap_or("–".into()), FontId::proportional(FS_CONTROL), MUTED);
            };
            pair(pos2(r.left() + NAME_W, cy), sa.map(|n| clock(a.stats.field[n] as i64)), sb.map(|n| clock(b.stats.field[n] as i64)));
            let (ux, uy) = if narrow { (r.left() + 32.0 + S3, r.top() + 58.0) } else { (r.right() - uses_w, cy) };
            for (k, cmd) in Stats::COUNTED.into_iter().enumerate() {
                let c = pos2(ux + k as f32 * USE_W + 13.0, uy);
                command(ui, cx, lib, id, cmd, c, color, 1.0);
                pair(c + vec2(18.0, 0.0), sa.map(|n| a.stats.uses[n][k].to_string()), sb.map(|n| b.stats.uses[n][k].to_string()));
                let hit = ui.interact(Rect::from_min_size(c - Vec2::splat(13.0), vec2(USE_W, 26.0)), ui.scope_id().with(("lutas_contra", id, k)), Sense::hover());
                action_tip(hit, input::def(cmd).name, None);
            }
        }
    });
    close
}

/// O ícone de um comando de `id`: o da habilidade ou o genérico.
#[allow(clippy::too_many_arguments)]
fn command(ui: &egui::Ui, cx: &Ctx, lib: &Library, id: u32, cmd: Cmd, c: Pos2, color: Color32, a: f32) {
    let def = input::def(cmd);
    let uri = def.skill.and_then(|s: Skill| skill_icon(cx, lib.resonator(id)?, s));
    if uri.is_some() {
        node(ui.painter(), c, 13.0, color, uri.as_deref());
    } else {
        ui.painter().circle_filled(c, 13.0, CONTROL);
        theme::paint_icon(ui.painter(), c, def.icon.unwrap_or(theme::icon::SWORDS), 13.0, with_alpha(MUTED, a));
    }
}

/// Quem estava em campo, em `bar`, com `len` ms na largura toda.
fn field(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, bar: Rect, len: f32) {
    let x_of = |ms: u32| bar.left() + bar.width() * (ms as f32 / len).clamp(0.0, 1.0);
    for (a, b, slot) in &it.stats.spans {
        let (_, color, icon) = who_in(lib, &it.run, *slot);
        let s = Rect::from_min_max(pos2(x_of(*a), bar.top()), pos2((x_of(*b) - 1.0).max(x_of(*a) + 1.0), bar.bottom()));
        ui.painter().rect_filled(s, 3.0, mix(BASE, color, 0.45));
        if s.width() >= 28.0 {
            avatar(ui, cx.store, Rect::from_center_size(pos2(s.left() + 13.0, s.center().y), Vec2::splat(20.0)), icon.as_deref(), color);
        }
    }
}

fn toggle(o: &mut Open, len: f64) {
    // No fim, tocar é ver de novo.
    if !o.playing && o.t >= len {
        o.t = 0.0;
    }
    o.playing = !o.playing;
}

fn play_button(ui: &mut egui::Ui, playing: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    ui.painter().circle_filled(r.center(), 18.0, mix(with_alpha(STAR, 0.9), STAR, hov));
    theme::paint_icon(ui.painter(), r.center(), if playing { theme::icon::PAUSE } else { theme::icon::PLAY }, 15.0, ON_SKY);
    crate::motion::focus_ring(ui, &resp, r, 18);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    action_tip(resp, if playing { "Parar" } else { "Tocar" }, Some("Espaço"))
}

/// A luta inteira numa barra: embaixo, quem estava em campo; em cima, cada golpe, mais alto quanto
/// mais raro (ataque, habilidade, liberação). Clicar ou arrastar vai para aquele instante; cortando
/// (`cut`), leva a ponta mais perto.
fn scrub(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, t: f64, cut: &mut Option<(f64, f64)>) -> Option<f64> {
    const TICKS: f32 = 30.0;
    const BAR: f32 = 26.0;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), TICKS + BAR), Sense::click_and_drag());
    let len = it.run.ms.max(1) as f32;
    let x_of = |ms: f32| r.left() + r.width() * (ms / len).clamp(0.0, 1.0);
    let p = ui.painter().clone();
    let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - BAR), r.max);
    // Um traço por coluna de 2 pt: o golpe mais alto dela.
    let mut cols = vec![(0.0f32, NOBODY); (r.width() / 2.0) as usize + 1];
    field(ui, cx, lib, it, bar, len);
    for (a, b, slot) in &it.stats.spans {
        let color = who_in(lib, &it.run, *slot).1;
        let from = it.run.presses.partition_point(|x| x.t < *a);
        for press in it.run.presses[from..].iter().take_while(|x| x.t < *b) {
            let h = match it.run.cmd(press.src) {
                Some(Cmd::Attack) => 8.0,
                Some(Cmd::Resonance | Cmd::Echo) => 16.0,
                Some(Cmd::Liberation | Cmd::Break) => 26.0,
                _ => continue,
            };
            let k = (((x_of(press.t as f32) - r.left()) / 2.0) as usize).min(cols.len() - 1);
            if h > cols[k].0 {
                cols[k] = (h, mix(color, STAR, 0.25));
            }
        }
    }
    for (k, (h, color)) in cols.iter().enumerate().filter(|(_, c)| c.0 > 0.0) {
        let x = r.left() + k as f32 * 2.0;
        p.rect_filled(Rect::from_min_max(pos2(x, bar.top() - 3.0 - h), pos2(x + 1.5, bar.top() - 3.0)), 0.0, *color);
    }
    // Onde há anotação: um ponto no topo, com o fio até a barra.
    for (n, _) in &it.run.notes {
        let x = x_of(*n as f32);
        p.vline(x, r.y_range(), Stroke::new(1.0, with_alpha(STAR, 0.35)));
        p.circle_filled(pos2(x, r.top() + 3.0), 3.0, STAR);
    }
    if let Some((a, b)) = *cut {
        let (xa, xb) = (x_of(a as f32), x_of(b as f32));
        for out in [Rect::from_min_max(r.min, pos2(xa, r.bottom())), Rect::from_min_max(pos2(xb, r.top()), r.max)] {
            p.rect_filled(out, 0.0, with_alpha(BASE, 0.78));
        }
        p.rect_stroke(Rect::from_min_max(pos2(xa, r.top()), pos2(xb, r.bottom())), 3.0, Stroke::new(1.0, STAR), egui::StrokeKind::Inside);
        // As pontas, para dentro do trecho: nas bordas da luta elas continuam inteiras.
        for x in [xa, xb - 8.0] {
            let h = Rect::from_min_size(pos2(x, bar.center().y - 13.0), vec2(8.0, 26.0));
            p.rect_filled(h, 3.0, STAR);
            p.vline(h.center().x, h.y_range().shrink(8.0), Stroke::new(1.0, BASE));
        }
    }
    let x = x_of(t as f32);
    p.vline(x, r.y_range(), Stroke::new(2.0, STAR));
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if let Some(m) = resp.hover_pos() {
            let at = ((m.x - r.left()) / r.width()).clamp(0.0, 1.0) * len;
            p.vline(m.x.clamp(r.left(), r.right()), r.y_range(), Stroke::new(1.0, with_alpha(STAR, 0.4)));
            let note = it.run.notes.iter().find(|n| (x_of(n.0 as f32) - m.x).abs() < 6.0);
            let text = note.map_or(clock(at as i64), |n| format!("{} · {}", clock(n.0 as i64), n.1));
            let g = p.layout_no_wrap(text, FontId::new(FS_LABEL, theme::strong()), STAR);
            let c = pos2(m.x.clamp(r.left() + g.size().x / 2.0 + S2, r.right() - g.size().x / 2.0 - S2), r.top() + 9.0);
            p.rect_filled(Rect::from_center_size(c, g.size() + vec2(12.0, 4.0)), R_CONTROL, with_alpha(BASE, 0.94));
            p.galley(c - g.size() / 2.0, g, STAR);
        }
    }
    if !resp.is_pointer_button_down_on() && !resp.dragged() {
        ui.data_mut(|d| d.remove::<bool>(resp.id.with("ponta")));
    }
    let to = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged() || resp.is_pointer_button_down_on())?;
    let to = (((to.x - r.left()) / r.width()).clamp(0.0, 1.0) * len) as f64;
    let Some((a, b)) = cut else { return Some(to) };
    // A ponta que o clique pegou segue com ele até soltar, mesmo cruzando a outra.
    let held = resp.id.with("ponta");
    if resp.is_pointer_button_down_on() || resp.dragged() {
        let first = ui.data(|d| d.get_temp::<bool>(held)).unwrap_or((to - *a).abs() <= (to - *b).abs());
        ui.data_mut(|d| d.insert_temp(held, first));
        if first {
            *a = to.min(*b - MIN_CUT).max(0.0);
            return Some(*a);
        }
        *b = to.max(*a + MIN_CUT).min(len as f64);
        return Some(*b);
    }
    None
}

/// Os números da luta (também contra o alvo) e o que cada um fez. Devolve para onde ir ao clicar na
/// maior pausa.
fn numbers(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, judged: Option<&(Target, Tally)>) -> Option<f64> {
    let s = &it.stats;
    let mut go = None;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S5 + S2, S3);
            let mut facts = vec![("Duração", clock(it.run.ms as i64)), ("Comandos", fmt_thousands(s.commands as u64)), ("Trocas", fmt_thousands(s.switches as u64))];
            if let Some(g) = s.gap {
                facts.push(("De um comando ao próximo, em média", secs(g)));
            }
            for (k, v) in facts {
                fact(ui, k, &v, false);
            }
            if let Some((at, ms)) = s.pause.filter(|x| x.1 >= 500) {
                let r = fact(ui, "Maior pausa", &format!("{} em {}", secs(ms), clock(at as i64)), true);
                if action_tip(r, "Ver este momento", None).clicked() {
                    go = Some((at as f64 - 1_000.0).max(0.0));
                }
            }
            if let Some((t, y)) = judged {
                let name = if t.name.is_empty() { "a rotação alvo".to_owned() } else { format!("\"{}\"", t.name) };
                let r = fact(ui, "Contra o alvo", &format!("{:.0}%", y.score() * 100.0), false);
                action_tip(r, &format!("Contra {name}: {} no tempo, {}, {} e {} fora da ordem", y.ok, plural(y.late as usize, "atrasado", "atrasados"), plural(y.missed as usize, "pulado", "pulados"), y.wrong), None);
            }
        });
        ui.add_space(S4);
        let rows: Vec<u8> = (0..3).filter(|n| s.field[*n as usize] > 0).collect();
        if rows.is_empty() {
            ui.label(RichText::new("Sem time escolhido nem troca de personagem, não dá para saber quem estava em campo.").color(MUTED).size(FS_LABEL));
            return;
        }
        ui.spacing_mut().item_spacing.y = S2;
        for n in rows {
            member(ui, cx, lib, it, n);
        }
    });
    go
}

/// Rótulo em cima, valor embaixo. `link`: dá para clicar.
fn fact(ui: &mut egui::Ui, label: &str, value: &str, link: bool) -> Response {
    let l = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(FS_LABEL), MUTED);
    let v = ui.painter().layout_no_wrap(value.to_owned(), FontId::new(FS_PANEL_TITLE, theme::strong()), Color32::PLACEHOLDER);
    let size = vec2(l.size().x.max(v.size().x), l.size().y + 2.0 + v.size().y + 2.0);
    let (r, resp) = ui.allocate_exact_size(size, if link { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let below = pos2(r.left(), r.top() + l.size().y + 2.0);
    if link {
        let y = below.y + v.size().y;
        p.hline(r.left()..=r.left() + v.size().x, y, Stroke::new(1.0, if resp.hovered() { STAR } else { LINE_STRONG }));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    }
    p.galley(r.min, l, MUTED);
    p.galley(below, v, STAR);
    resp
}

/// Quem jogou: o tempo em campo e quantas vezes usou cada comando.
fn member(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, n: u8) {
    const USE_W: f32 = 66.0;
    const NAME_W: f32 = 150.0;
    let (name, color, icon) = who_in(lib, &it.run, Some(n));
    let uses = it.stats.uses[n as usize];
    let w = ui.available_width();
    let uses_w = USE_W * Stats::COUNTED.len() as f32;
    // Sem espaço para tudo numa linha, os comandos descem.
    let narrow = w < 40.0 + NAME_W + uses_w + 120.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, if narrow { 84.0 } else { 44.0 }), Sense::hover());
    let p = ui.painter().clone();
    let cy = r.top() + 22.0;
    avatar(ui, cx.store, Rect::from_center_size(pos2(r.left() + 16.0, cy), Vec2::splat(32.0)), icon.as_deref(), color);
    let x = r.left() + 32.0 + S3;
    text_elided(&p, pos2(x, cy - 9.0), &name, FontId::proportional(FS_CONTROL), TEXT, NAME_W - S3);
    let field = it.stats.field[n as usize];
    let share = field as f32 / it.run.ms.max(1) as f32;
    let label = format!("{} em campo · {:.0}%", clock(field as i64), share * 100.0);
    let bar = Rect::from_min_max(pos2(x + NAME_W, cy + 5.0), pos2(if narrow { r.right() } else { r.right() - uses_w - S5 }, cy + 11.0));
    text_elided(&p, pos2(bar.left(), cy - 14.0), &label, FontId::proportional(FS_LABEL), MUTED, bar.width());
    p.rect_filled(bar, 3.0, with_alpha(STAR, 0.06));
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * share.clamp(0.0, 1.0), bar.height())), 3.0, mix(color, BASE, 0.15));
    let (ux, uy) = if narrow { (x, r.top() + 64.0) } else { (r.right() - uses_w, cy) };
    for (k, cmd) in Stats::COUNTED.into_iter().enumerate() {
        let c = pos2(ux + k as f32 * USE_W + 13.0, uy);
        let a = if uses[k] > 0 { 1.0 } else { 0.35 };
        command(ui, cx, lib, it.run.team[n as usize], cmd, c, color, a);
        p.text(c + vec2(18.0, 0.0), Align2::LEFT_CENTER, fmt_thousands(uses[k] as u64), FontId::proportional(FS_CONTROL), with_alpha(STAR, a));
        let hit = ui.interact(Rect::from_min_size(c - Vec2::splat(13.0), vec2(USE_W, 26.0)), ui.scope_id().with(("lutas_uso", n, k)), Sense::hover());
        action_tip(hit, input::def(cmd).name, None);
    }
}
