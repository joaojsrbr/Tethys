//! Rotação ao vivo (o overlay de botões no jogo): a prévia, o time em campo (quem entra em cada
//! tecla de troca), como o overlay aparece, as teclas de cada comando e os atalhos dele.
//!
//! - O overlay é outro executável (`tethys-input`), aberto como administrador: o jogo roda
//!   elevado, e o Windows só entrega as teclas de uma janela elevada a outro processo elevado. O
//!   TETHYS continua sem privilégio.
//! - A prévia usa o desenho do próprio overlay ([`tethys_input::scene`]) com uma rotação de
//!   demonstração: o que se vê aqui é o que aparece no jogo.
//! - Conversa só por arquivos em `<dados>/overlay/` ([`tethys_sync::overlay`]): esta tela grava o
//!   time (`time.json` + ícones) e o `config.json`; o overlay grava o batimento (`.ativo`), o lugar
//!   e o que muda no modo Ajustar. Os dois releem o que o outro escreveu.
//! - O trio fica no `conta.db` (`user_kv`, chave `overlay_team`).
//! - A seção "No OBS" é `overlay/obs.rs`.
//! - A aba Histórico, com as lutas gravadas, é [`super::runs`]; a da rotação alvo, [`super::target`].

use super::*;
use crate::app::{Ctx, Section};
use crate::roster::{self, Roster};
use egui::{pos2, vec2, Align, Align2, CornerRadius, FontId, Layout, Pos2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tethys_input::draw::Look;
use tethys_input::{geom, input, scene, team};
use tethys_sync::model::{Library, Resonator};
use super::target::Want;
use tethys_sync::overlay::{self, vk_name, Binds, Cmd, Config, Device, Hotkey, Hotkeys, Layout as Pieces, PadBinds, PadLabels, Place, Profile, Shortcut, Skill, Style, Tint, PAD_BUTTONS};

#[cfg(not(target_arch = "wasm32"))]
mod obs;

const KEY_TEAM: &str = "overlay_team";
/// De quanto em quanto tempo (s) a tela relê o batimento e o `config.json` do overlay.
const POLL: f64 = 1.0;
/// Os comandos que trocam de personagem, na ordem das vagas.
const SLOTS: [Cmd; 3] = [Cmd::Slot1, Cmd::Slot2, Cmd::Slot3];
/// Habilidades que o card mostra.
const CARD_SKILLS: [Skill; 4] = [Skill::Attack, Skill::Resonance, Skill::Liberation, Skill::Break];
/// Com espaço para a prévia e o time lado a lado.
const WIDE: f32 = 900.0;
/// Altura da prévia (e do time ao lado dela).
const HERO_H: f32 = 512.0;
/// Na memória do egui, o último quadro em que esta tela esperava uma tecla: o app não pode usar a
/// tecla apertada como atalho dele.
pub const CAPTURING: &str = "overlay_capturing";

/// O que a próxima tecla apertada vai trocar.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Key(Cmd),
    Combo(Shortcut),
}

struct Capture {
    target: Target,
    /// As teclas do clique que começou a troca já foram soltas.
    armed: bool,
    /// Já trocou (ou desistiu): quantos quadros esperar depois de soltar tudo.
    done: Option<u8>,
    /// Ctrl, Shift e Alt apertados até agora (o atalho aparece se formando).
    held: Hotkey,
}

#[derive(Default)]
struct Preview {
    sim: input::Sim,
    team: team::Team,
    /// O relógio da demonstração (ms): para com o mouse na linha do tempo.
    t: f64,
    /// O time no disco mudou: carregar de novo.
    stale: bool,
    /// Troca teclado ↔ controle, animada (0–1).
    dev_k: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Hash)]
enum Tab {
    #[default]
    Live,
    History,
    Target,
}

#[derive(Default)]
pub struct OverlayState {
    loaded: Option<PathBuf>,
    tab: Tab,
    runs: super::runs::RunsState,
    target: super::target::TargetState,
    /// Quando olhou pela última vez se pediram para abrir um arquivo.
    asked: f64,
    /// As aparências guardadas, o lugar do overlay agora e o nome da que está sendo guardada.
    profiles: Vec<Profile>,
    place: Option<Place>,
    naming: Option<String>,
    team: [Option<u32>; 3],
    saved: [Option<u32>; 3],
    config: Config,
    preview: Preview,
    capture: Option<Capture>,
    /// O que a última troca fez ("Eco ficou com Q"): nas teclas (`true`) ou nos atalhos.
    said: Option<(bool, String)>,
    /// Vaga que o seletor está preenchendo.
    pick: Option<usize>,
    query: String,
    alive: Option<overlay::Alive>,
    #[cfg(not(target_arch = "wasm32"))]
    obs: obs::ObsState,
    polled: f64,
    /// Resultado do último "Abrir no jogo" (chega de outra thread: o pedido de administrador
    /// segura a chamada até a pessoa responder).
    launch: Arc<Mutex<Option<Result<(), String>>>>,
    launching: bool,
    note: Option<String>,
    /// Gravando o time para o overlay (ícones saem do banco numa thread).
    writing: Arc<Mutex<Option<Result<(), String>>>>,
    /// As teclas e os botões das configurações do jogo, se deu para ler (`None` = ainda não ou não
    /// achou). Chega de outra thread: achar o jogo varre os discos.
    game: Arc<Mutex<Option<(Binds, PadBinds)>>>,
}

impl OverlayState {
    fn load(&mut self, ctx: &egui::Context, dir: &Path) {
        if self.loaded.as_deref() == Some(dir) {
            return;
        }
        crate::user::init(ctx, dir);
        let chosen: Option<[Option<u32>; 3]> = crate::user::get(ctx, KEY_TEAM);
        // Quem nunca escolheu começa com o primeiro time da Oficina; quem esvaziou as vagas fica com elas vazias.
        self.team = chosen.unwrap_or_else(|| crate::views::teams::saved(ctx).first().filter(|t| t.main.is_some()).map(|t| [t.main, t.mates[0], t.mates[1]]).unwrap_or_default());
        self.saved = self.team;
        self.config = overlay::load_config(dir);
        self.profiles = overlay::load_profiles(dir);
        #[cfg(not(target_arch = "wasm32"))]
        self.obs.load(dir);
        self.preview.stale = true;
        self.loaded = Some(dir.to_path_buf());
        // Os arquivos do time são de quando ele foi escolhido: uma versão nova pode ter mais ícones.
        if self.team != [None; 3] {
            self.save_team(ctx, dir);
        }
        self.read_game(ctx);
    }

    /// Lê as teclas das configurações do jogo.
    fn read_game(&self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (out, ctx) = (self.game.clone(), ctx.clone());
            std::thread::spawn(move || {
                use tethys_sync::game_input;
                if let Some(s) = game_input::find().and_then(|p| game_input::read(&p)) {
                    *out.lock().unwrap() = Some(s);
                    ctx.request_repaint();
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    /// Importa o arquivo que pediram para abrir (dois cliques nele). `true`: mostrar esta tela.
    pub fn take_open(&mut self, now: f64, dir: &Path) -> bool {
        if now - self.asked < 0.5 && self.asked > 0.0 {
            return false;
        }
        self.asked = now.max(0.001);
        let Some(f) = overlay::take_open(dir) else { return false };
        self.runs.import(dir, &[f]);
        self.tab = Tab::History;
        true
    }

    /// Guarda a rotação e passa a mostrar ela no jogo.
    fn aim(&mut self, dir: &Path, t: tethys_sync::target::Target) {
        if t.steps.is_empty() {
            return self.runs.fail("Esse trecho não tem nenhum comando de luta para virar alvo.");
        }
        let mut all = tethys_sync::target::Targets::load(dir);
        if !all.add(t) {
            return self.runs.fail("Já são 50 rotações alvo: apague uma antes.");
        }
        match all.save(dir) {
            Ok(()) => {
                self.target.forget();
                self.set_config(dir, |c| c.guide = true);
                self.tab = Tab::Target;
            }
            Err(e) => self.runs.fail(format!("Não deu para guardar o alvo: {e:#}.")),
        }
    }

    fn set_config(&mut self, dir: &Path, f: impl FnOnce(&mut Config)) {
        let mut c = overlay::load_config(dir);
        f(&mut c);
        self.config = c;
        if let Err(e) = overlay::save_config(dir, &c) {
            self.note = Some(format!("Não deu para guardar a mudança: {e:#}"));
        }
    }

    /// O time vindo da Oficina: já fica guardado e vale para o overlay aberto.
    pub fn set_team(&mut self, ctx: &egui::Context, dir: &Path, team: [Option<u32>; 3]) {
        self.load(ctx, dir);
        if self.team != team {
            self.team = team;
            self.preview.stale = true;
            self.save_team(ctx, dir);
        }
    }

    /// Guarda o trio e monta os arquivos que o overlay lê (nomes, cores e ícones das habilidades).
    fn save_team(&mut self, ctx: &egui::Context, dir: &Path) {
        crate::user::set(ctx, KEY_TEAM, &self.team);
        self.saved = self.team;
        let ids = self.team.map(|id| id.unwrap_or(0));
        let (dir, out, ctx) = (dir.to_path_buf(), self.writing.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = if ids == [0; 3] {
                overlay::clear_team(&dir);
                Ok(())
            } else {
                overlay::team_from_db(&dir, &dir, &ids).map_err(|e| format!("{e:#}"))
            };
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    fn start_capture(&mut self, ctx: &egui::Context, target: Target) {
        // Com o foco num botão, Espaço ou Enter apertaria ele de novo.
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        self.said = None;
        self.capture = Some(Capture { target, armed: false, done: None, held: Hotkey::default() });
    }
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

impl OverlayState {
    fn cap(&self, c: Cmd) -> &'static str {
        vk_name(self.config.binds.get(c))
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState) {
    let dir = cx.store.data_dir.clone();
    st.load(ui.ctx(), &dir);
    let now = ui.input(|i| i.time);
    if now - st.polled >= POLL || st.polled == 0.0 {
        st.polled = now;
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        st.alive = overlay::alive(&dir, ms);
        // O overlay também escreve no config (modo Ajustar, estilo pela barra dele).
        st.config = overlay::load_config(&dir);
        st.place = overlay::load_place(&dir);
    }
    st.target.load(&dir);
    let game = *st.game.lock().unwrap();
    if let Some((binds, pad)) = game.filter(|g| st.config.follow_game && *g != (st.config.binds, st.config.pad)) {
        st.set_config(&dir, |c| (c.binds, c.pad) = (binds, pad));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(POLL));
    if let Some(r) = st.launch.lock().unwrap().take() {
        st.launching = false;
        st.note = r.err();
        st.polled = now - POLL + 0.5;
    }
    let written = st.writing.lock().unwrap().take();
    if let Some(r) = written {
        st.preview.stale = true;
        if let Err(e) = r {
            st.note = Some(format!("Não deu para preparar o time para o overlay: {e}"));
        }
    }
    capture(ui, st, &dir);
    let Some(lib) = cx.store.library.clone() else {
        empty_page(ui, cx, Section::Overlay.title(), "Biblioteca vazia", "Os Resonators do time vêm da biblioteca, que ainda não foi baixada.");
        return;
    };
    let roster = roster::get(ui.ctx(), cx.store, cx.entered);
    // Um arquivo de luta solto em qualquer das abas abre o histórico.
    if super::runs::drops(ui, &mut st.runs, &dir) {
        st.tab = Tab::History;
    }
    egui::ScrollArea::vertical().id_salt(("overlay_scroll", st.tab)).auto_shrink([false, false]).show(ui, |ui| {
        // `--scroll <y>`: abre já rolado (para conferir a tela).
        if now < 5.0 {
            let args: Vec<String> = std::env::args().collect();
            if let Some(y) = args.iter().position(|a| a == "--scroll").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()) {
                ui.scroll_with_delta(vec2(0.0, -y));
            }
        }
        let m = super::side(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            header(ui, st, &dir);
            ui.add_space(S4);
            tabs(ui, st, &dir);
            ui.add_space(S4);
            let c = st.config;
            match st.tab {
                Tab::Live => {}
                Tab::History => {
                    let open = st.alive.is_some();
                    if let Some(t) = super::runs::show(ui, cx, &mut st.runs, &lib, &c, &dir, open, st.target.all.current()) {
                        st.aim(&dir, t);
                        ui.ctx().request_repaint();
                    }
                    return;
                }
                Tab::Target => {
                    let team = st.team.map(|id| id.unwrap_or(0));
                    match super::target::show(ui, cx, &mut st.target, &lib, &c, team, &dir) {
                        Some(Want::InGame(on)) => st.set_config(&dir, |c| c.guide = on),
                        Some(Want::Team(ids)) => st.team = ids.map(|id| Some(id).filter(|id| *id != 0)),
                        Some(Want::History) => st.tab = Tab::History,
                        None => {}
                    }
                    return;
                }
            }
            hero(ui, cx, st, &lib, &dir);
            saved_teams(ui, cx, st, &lib, &roster);
            if st.pick.is_some() {
                ui.add_space(S3);
                picker(ui, cx, st, &lib, &roster);
            }
            ui.add_space(S5 + S2);
            look(ui, st, &dir);
            ui.add_space(S5 + S2);
            // No navegador não há overlay nem OBS para ligar.
            #[cfg(not(target_arch = "wasm32"))]
            {
                obs::section(ui, st, &dir);
                ui.add_space(S5 + S2);
            }
            keys(ui, cx, st, &lib, &dir);
            ui.add_space(S5 + S2);
            shortcuts(ui, st, &dir);
        });
    });
    if st.team != st.saved {
        st.save_team(ui.ctx(), &dir);
    }
}

/// As abas e a escolha de gravar, que vale para a próxima luta (e guarda a de agora ao
/// desligar).
fn tabs(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    let pick = |ui: &mut egui::Ui, st: &mut OverlayState| {
        if let Some(i) = segmented(ui, "ov_aba", &["Ao vivo", "Histórico", "Rotação alvo"], st.tab as usize) {
            st.tab = [Tab::Live, Tab::History, Tab::Target][i];
            st.capture = None;
        }
    };
    let record = |ui: &mut egui::Ui, st: &mut OverlayState| {
        let mut on = st.config.record;
        if switch(ui, &mut on) {
            st.set_config(dir, |c| c.record = on);
        }
        ui.label(RichText::new("Gravar as lutas").color(STAR).size(FS_CONTROL));
    };
    let explain = |ui: &mut egui::Ui, st: &OverlayState| {
        let combo = st.config.hotkeys.get(Shortcut::Record).text();
        let sub = match (st.config.record, combo.is_empty()) {
            (true, true) => "Começa no primeiro golpe e fecha sozinha 20 s depois do último.".to_owned(),
            (true, false) => format!("Começa no primeiro golpe e fecha sozinha 20 s depois do último. {combo} desliga no jogo."),
            (false, true) => "Desligado: nada do que você aperta é guardado.".to_owned(),
            (false, false) => format!("Desligado: nada do que você aperta é guardado. {combo} liga no jogo."),
        };
        ui.label(RichText::new(sub).color(MUTED).size(FS_LABEL));
    };
    // Numa linha só cabe acima disto; abaixo, a explicação quebraria no meio da linha da chave.
    if ui.available_width() >= 900.0 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            pick(ui, st);
            ui.add_space(S2);
            record(ui, st);
            explain(ui, st);
        });
    } else {
        pick(ui, st);
        ui.add_space(S3);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            record(ui, st);
        });
        explain(ui, st);
    }
}

fn header(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    let open = st.alive.is_some();
    let title = |ui: &mut egui::Ui, st: &OverlayState| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = S3;
                ui.label(theme::title(Section::Overlay.title(), FS_PAGE));
                status(ui, st.alive, st.config.hidden);
            });
            ui.label(RichText::new("Sua rotação por cima do jogo: cada botão que você aperta, a habilidade dele e o tempo até o próximo.").color(MUTED));
        });
    };
    let actions = |ui: &mut egui::Ui, st: &mut OverlayState| {
        ui.spacing_mut().item_spacing.x = S2;
        let keys = st.config.hotkeys;
        let combo = |s: Shortcut| Some(keys.get(s).text()).filter(|t| !t.is_empty());
        if open {
            if pill(ui, &format!("{} Fechar", theme::icon::POWER), Btn::Ghost, true).clicked() {
                let _ = overlay::request_stop(dir);
                st.polled = 0.0;
            }
            let hidden = st.config.hidden;
            let label = if hidden { format!("{} Mostrar", theme::icon::EYE) } else { format!("{} Esconder", theme::icon::EYE_OFF) };
            if action_tip(pill(ui, &label, Btn::Ghost, true), "O overlay continua aberto, só não aparece", combo(Shortcut::Hide).as_deref()).clicked() {
                st.set_config(dir, |c| c.hidden = !hidden);
            }
            let adjusting = st.config.adjust;
            let label = if adjusting { format!("{} Ajustando no jogo", theme::icon::MOVE) } else { format!("{} Ajustar posição e tamanho", theme::icon::MOVE) };
            if action_tip(pill(ui, &label, Btn::Primary, !adjusting), "Arraste para mover e puxe os lados para redimensionar", combo(Shortcut::Adjust).as_deref()).clicked() {
                st.set_config(dir, |c| {
                    c.adjust = true;
                    c.hidden = false;
                });
            }
        } else {
            let label = if st.launching { format!("{} Esperando a permissão…", theme::icon::SHIELD_CHECK) } else { format!("{} Abrir no jogo", theme::icon::SHIELD_CHECK) };
            let tip = "Pede permissão de administrador: o jogo roda elevado, e o Windows só entrega as teclas a outro programa elevado. Só os comandos do jogo são lidos, e só com ele na frente.";
            if rich_tip(pill(ui, &label, Btn::Primary, !st.launching), None, "Abrir por cima do jogo", tip, None).clicked() {
                launch(st, ui.ctx(), dir);
            }
        }
    };
    if ui.available_width() < WIDE {
        title(ui, st);
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| actions(ui, st));
    } else {
        ui.horizontal(|ui| {
            title(ui, st);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| actions(ui, st));
        });
    }
    if let Some(n) = &st.note {
        ui.add_space(S1);
        ui.label(RichText::new(n).color(LAMENT).size(FS_LABEL));
    }
}

/// "Fechado", "Esperando o jogo", "Escondido" ou "No jogo", com o ponto de estado.
fn status(ui: &mut egui::Ui, a: Option<overlay::Alive>, hidden: bool) {
    let (text, color) = match a {
        None => ("Fechado", FAINT),
        Some(_) if hidden => ("Escondido", MUTED),
        Some(a) if a.game => ("No jogo", CALM),
        Some(_) => ("Aberto, esperando o jogo", MUTED),
    };
    dot(ui, text, color, 2.0);
}

/// Um estado: o ponto e o nome dele. `dy` desce o texto até a base do título ao lado.
fn dot(ui: &mut egui::Ui, text: &str, color: Color32, dy: f32) {
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(FS_LABEL), color);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 34.0), Sense::hover());
    let p = ui.painter();
    p.circle_filled(pos2(r.left() + 5.0, r.center().y + dy), 3.5, color);
    p.galley(pos2(r.left() + 15.0, r.center().y + dy - g.size().y / 2.0), g, color);
}

// ---------------------------------------------------------------------------
// Prévia e time
// ---------------------------------------------------------------------------

fn hero(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, dir: &Path) {
    let w = ui.available_width();
    if w >= WIDE {
        let side = (w * 0.3).clamp(280.0, 380.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            ui.vertical(|ui| stage(ui, cx, st, dir, vec2(w - side - S3, HERO_H)));
            ui.vertical(|ui| team_cards(ui, cx, st, lib, side, (HERO_H - 2.0 * S2) / 3.0));
        });
    } else {
        stage(ui, cx, st, dir, vec2(w, HERO_H));
        ui.add_space(S3);
        team_cards(ui, cx, st, lib, w, 128.0);
    }
}

/// A prévia: o overlay de verdade, tocando a rotação de demonstração, sobre a arte de quem está em
/// campo. Embaixo, as três escolhas que mudam o formato dele.
fn stage(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, dir: &Path, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let ctx = ui.ctx().clone();
    let c = st.config;
    let pv = &mut st.preview;
    if std::mem::take(&mut pv.stale) {
        pv.team = team::load(&ctx, dir);
    }
    // Com "Reduzir movimento", a prévia fica parada num instante cheio da rotação.
    let still = theme::reduced(&ctx);
    // Com o mouse na linha do tempo ela para, para dar para ler os tempos de cada nó.
    let pause = egui::Id::unique("ov_pausa");
    let paused = ctx.data(|d| d.get_temp::<bool>(pause)).unwrap_or(false);
    if !still && !paused {
        pv.t += (ui.input(|i| i.stable_dt).min(0.1) * crate::motion::tempo(&ctx)) as f64 * 1_000.0;
    }
    let t = input::DEMO_MS * 4 + if still { 7_600 } else { pv.t as i64 };
    pv.sim.advance(t, &c);
    let l = &pv.sim.live;

    let radius = R_PANEL as f32;
    let p = ui.painter().clone();
    p.rect_filled(rect, R_PANEL, PANEL);
    for i in 0..3u8 {
        let k = ctx.animate_bool_with_time(egui::Id::unique(("ov_cena", i)), l.active == Some(i), 0.6);
        let art = st.team[i as usize].and_then(|id| cx.store.detail(id)).and_then(|d| d.art.banner.clone().or(d.art.card.clone()));
        if let Some(a) = art.filter(|_| k > 0.01) {
            crate::assets::paint(&p, &cx.store.asset_uri(&a), rect, crate::assets::Fit::Cover, vec2(0.5, 0.25), radius, with_alpha(Color32::WHITE, 0.5 * k));
        }
    }

    // Controles embaixo, na altura que ocuparam no último quadro (em tela estreita, quebram linha).
    let hid = egui::Id::unique("ov_controles");
    let bar_h = ctx.data(|d| d.get_temp::<f32>(hid)).unwrap_or(36.0);
    let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - bar_h - 2.0 * S3), rect.max);
    p.rect_filled(bar, CornerRadius { nw: 0, ne: 0, sw: R_PANEL, se: R_PANEL }, with_alpha(SHELL, 0.82));
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink(S3)).layout(Layout::left_to_right(Align::Min).with_main_wrap(true)));
    inner.spacing_mut().item_spacing = vec2(S2, S2);
    let mut to_set = c;
    if let Some(i) = segmented(&mut inner, "ov_style", &["Trilho", "Lista"], if c.style == Style::Rail { 0 } else { 1 }) {
        to_set.style = [Style::Rail, Style::List][i];
    }
    if let Some(i) = segmented(&mut inner, "ov_layout", &["Com as teclas", "Só a linha"], if c.layout == Pieces::Full { 0 } else { 1 }) {
        to_set.layout = [Pieces::Full, Pieces::TimelineOnly][i];
    }
    let sel = [Device::Auto, Device::Keyboard, Device::Gamepad].iter().position(|d| *d == c.device).unwrap_or(0);
    if let Some(i) = segmented(&mut inner, "ov_device", &["Automático", "Teclado", "Controle"], sel) {
        to_set.device = [Device::Auto, Device::Keyboard, Device::Gamepad][i];
    }
    let (used, end) = (inner.min_rect().height(), inner.min_rect().right());
    // O balão dos tempos só existe com o mouse em cima: a dica conta, se couber ao lado.
    let hint = p.layout_no_wrap("Passe o mouse na linha para ver os tempos".to_owned(), FontId::proportional(FS_LABEL), MUTED);
    let hx = bar.right() - S4 - hint.size().x;
    if hx > end + S4 {
        p.galley(pos2(hx, bar.center().y - hint.size().y / 2.0), hint, MUTED);
    }
    if (used - bar_h).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(hid, used));
        ctx.request_repaint();
    }

    let area = Rect::from_min_max(rect.min, pos2(rect.right(), bar.top()));
    let over = paint_overlay(ui, area, &pv.sim.live, &pv.team, &c, &mut pv.dev_k, t, c.opacity);
    if over != paused {
        ctx.data_mut(|d| d.insert_temp(pause, over));
        ctx.request_repaint();
    }
    if !still && ui.is_rect_visible(rect) {
        crate::motion::breathe(&ctx);
    }
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    if to_set != c {
        st.set_config(dir, |d| (d.style, d.layout, d.device) = (to_set.style, to_set.layout, to_set.device));
    }
}

/// O overlay no meio de `stage`, do tamanho que couber (nunca muito maior que o natural), no
/// instante `t`. `true` com o mouse na linha do tempo.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_overlay(ui: &egui::Ui, stage: Rect, l: &input::Live, team: &team::Team, c: &Config, dev_k: &mut f32, t: i64, opacity: f32) -> bool {
    let ctx = ui.ctx().clone();
    let area = stage.shrink(S4);
    let lay = geom::layout(c);
    // A faixa da alça e da dica, em cima, não aparece aqui.
    let head = geom::Layout::TOP;
    let natural = lay.size - vec2(2.0 * geom::MARGIN, 2.0 * geom::MARGIN + head);
    let k = (area.width() / natural.x).min(area.height() / natural.y).min(1.3);
    let origin = area.center() - natural * k / 2.0 - vec2(0.0, head * k);
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let target = if scene::device(lay.shown, l) == input::Device::Pad { 1.0f32 } else { 0.0 };
    *dev_k += (target - *dev_k).signum() * (dt / 0.24).min((target - *dev_k).abs());
    // Desenha no tamanho natural e reduz as formas prontas: a proporção é a do jogo.
    let to = egui::emath::TSTransform::new(origin.to_vec2(), k);
    let clip = to.inverse() * stage;
    let mouse = ui.input(|i| i.pointer.hover_pos()).filter(|q| ui.rect_contains_pointer(stage) && stage.contains(*q)).map(|q| to.inverse() * q);
    let over = mouse.is_some_and(|q| lay.timeline.contains(q));
    let look = Look { mouse: mouse.filter(|_| over), ..Look::new(c, t, opacity) };
    let layer = ui.layer_id();
    let start = ctx.graphics_mut(|g| g.entry(layer).next_idx());
    scene::paint(&egui::Painter::new(ctx.clone(), layer, clip), Pos2::ZERO, &lay, l, team, c, *dev_k, &look);
    let visible = ui.clip_rect().intersect(stage);
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let end = list.next_idx();
        list.transform_range(start, end, to);
    });
    sharpen_since(&ctx, layer, start, k);
    clip_since(&ctx, layer, start, visible);
    over
}

/// Escreve de novo, no tamanho final, os textos desenhados desde `start`: a redução estica as letras
/// prontas, e elas saem borradas. Cada um fica no mesmo centro.
fn sharpen_since(ctx: &egui::Context, layer: egui::LayerId, start: egui::layers::ShapeIdx, k: f32) {
    let mut texts = Vec::new();
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for i in start.0..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                if let egui::Shape::Text(t) = &s.shape {
                    texts.push((i, (*t.galley.job).clone()));
                }
            });
        }
    });
    // As letras são montadas fora do `graphics_mut`: os dois usam a mesma trava do egui.
    let ppp = ctx.pixels_per_point();
    for (i, mut job) in texts {
        job.wrap.max_width *= k;
        for s in &mut job.sections {
            s.leading_space *= k;
            // De quarto em quarto de ponto: mudar o tamanho da janela não enche o atlas de letras.
            s.format.font_id.size = (s.format.font_id.size * k * 4.0).round() / 4.0;
            s.format.extra_letter_spacing *= k;
            s.format.line_height = s.format.line_height.map(|h| h * k);
        }
        let new = ctx.fonts_mut(|f| f.layout_job(job));
        ctx.graphics_mut(|g| {
            g.entry(layer).mutate_shape(egui::layers::ShapeIdx(i), |s| {
                if let egui::Shape::Text(t) = &mut s.shape {
                    let at = t.pos + (t.galley.rect.center() - new.rect.center());
                    t.pos = pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp);
                    t.galley = new;
                }
            });
        });
    }
}

/// Prende ao que se vê as formas desenhadas desde `start` (a redução mexe no recorte delas).
fn clip_since(ctx: &egui::Context, layer: egui::LayerId, start: egui::layers::ShapeIdx, visible: Rect) {
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for i in start.0..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |s| s.clip_rect = s.clip_rect.intersect(visible));
        }
    });
}

fn element_name<'a>(lib: &'a Library, r: &Resonator) -> &'a str {
    lib.element(r.element_id).map_or("", |e| loc(&e.name))
}

/// Ícone de uma habilidade, pela ficha (o mesmo que o overlay usa).
pub(super) fn skill_icon(cx: &Ctx, r: &Resonator, k: Skill) -> Option<String> {
    let d = cx.store.detail(r.id);
    let icon = d.and_then(|d| d.skills.iter().find(|s| Skill::from_kind(&s.kind) == Some(k))?.icon.clone());
    // A Ruptura de Sintonia nem sempre está na ficha: o ícone dela é o do tipo de arma.
    let icon = icon.or_else(|| overlay::break_icon(r.weapon_type_id).filter(|_| k == Skill::Break))?;
    Some(cx.store.asset_uri(&icon))
}

/// Nó de habilidade como no overlay: círculo no tom do elemento, aro fino e o ícone.
pub(super) fn node(p: &egui::Painter, c: Pos2, r: f32, color: Color32, icon: Option<&str>) {
    p.circle_filled(c, r, with_alpha(mix(BASE, color, 0.28), 0.95));
    p.circle_stroke(c, r, Stroke::new(1.0, with_alpha(mix(color, STAR, 0.35), 0.85)));
    if let Some(uri) = icon {
        crate::assets::paint(p, uri, Rect::from_center_size(c, Vec2::splat(r * 1.35)), crate::assets::Fit::Contain, Vec2::splat(0.5), 0.0, Color32::WHITE);
    }
}

/// Tecla desenhada como tecla (a da vaga, no canto do card).
pub(super) fn keycap(p: &egui::Painter, center: Pos2, text: &str, size: f32, fill: Color32, color: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_owned(), FontId::new(size, theme::strong()), color);
    let r = Rect::from_center_size(center, vec2((g.size().x + size).max(size * 1.9), size * 1.9));
    p.rect(r, 5.0, fill, Stroke::new(1.0, with_alpha(STAR, 0.22)), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, color);
    r
}

/// As três vagas, uma embaixo da outra: a arte à direita, quem é e as habilidades à esquerda.
fn team_cards(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, w: f32, h: f32) {
    let mut clicked = None;
    let mut removed = None;
    ui.spacing_mut().item_spacing.y = S2;
    for i in 0..3 {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let picking = ui.ctx().animate_bool_with_time(resp.id.with("pick"), st.pick == Some(i), crate::motion::SETTLE);
        let key = st.cap(SLOTS[i]);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter().clone();
        match st.team[i].and_then(|id| lib.resonator(id)) {
            None => {
                p.rect_filled(rect, R_PANEL, with_alpha(STAR, 0.02 + 0.03 * hov.max(picking)));
                dashed_rect(&p, rect.shrink(1.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.7), hov.max(picking))));
                p.text(rect.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, "Escolher personagem", FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov));
                let who = if key.is_empty() { format!("Vaga {}", i + 1) } else { format!("Quem entra na tecla {key}") };
                p.text(rect.center() + vec2(0.0, 11.0), Align2::CENTER_CENTER, who, FontId::proportional(FS_LABEL), FAINT);
            }
            Some(r) => {
                let ec = element_color(&element_key(lib, r));
                p.rect_filled(rect, R_PANEL, mix(PANEL, ec, 0.10));
                let art = cx.store.detail(r.id).and_then(|d| d.art.card.clone());
                let side = Rect::from_min_max(pos2(rect.right() - (w * 0.62).min(h * 2.2), rect.top()), rect.max);
                let drawn = art.is_some_and(|a| crate::assets::paint(&p, &cx.store.asset_uri(&a), side, crate::assets::Fit::Cover, vec2(0.5, 0.12), R_PANEL as f32, Color32::WHITE));
                if drawn {
                    // A arte se dissolve no fundo do card, do lado do texto.
                    let bg = mix(PANEL, ec, 0.10);
                    hgradient(&p, Rect::from_min_max(side.min - vec2(0.5, 0.0), pos2(side.left() + side.width() * 0.62, side.bottom())), bg, with_alpha(bg, 0.0));
                } else if let Some(ic) = &r.icon {
                    let d = h * 0.62;
                    paint_round_image(ui.ctx(), &p, &cx.store.asset_uri(ic), Rect::from_center_size(pos2(rect.right() - S4 - d / 2.0, rect.center().y), Vec2::splat(d)), Color32::WHITE);
                }
                let border = mix(mix(with_alpha(STAR, 0.10), with_alpha(STAR, 0.24), hov), with_alpha(ec, 0.9), picking);
                p.rect_stroke(rect, R_PANEL, Stroke::new(1.0 + 0.5 * picking, border), egui::StrokeKind::Inside);
                let x = rect.left() + S4;
                if !key.is_empty() {
                    let half = (p.layout_no_wrap(key.to_owned(), FontId::new(12.0, theme::strong()), STAR).size().x + 12.0).max(22.8) / 2.0;
                    keycap(&p, pos2(x + half, rect.top() + S3 + 11.0), key, 12.0, with_alpha(BASE, 0.78), STAR);
                }
                let nr = 14.0;
                let row_y = rect.bottom() - S3 - nr;
                text_elided(&p, pos2(x, row_y - nr - 46.0), loc(&r.name), FontId::new(18.0, theme::strong()), STAR, w * 0.62);
                p.text(pos2(x, row_y - nr - 13.0), Align2::LEFT_CENTER, element_name(lib, r), FontId::proportional(FS_LABEL), mix(ec, STAR, 0.3));
                for (k, skill) in CARD_SKILLS.into_iter().enumerate() {
                    node(&p, pos2(x + nr + k as f32 * (2.0 * nr + S2), row_y), nr, ec, skill_icon(cx, r, skill).as_deref());
                }
                let xr = Rect::from_center_size(rect.right_top() + vec2(-S3 - 10.0, S3 + 10.0), Vec2::splat(26.0));
                let xresp = ui.interact(xr, resp.id.with("tirar"), Sense::click());
                let show = hov.max(if xresp.has_focus() || xresp.hovered() { 1.0 } else { 0.0 });
                let xh = ui.ctx().animate_bool_with_time(xresp.id, xresp.hovered(), crate::motion::QUICK);
                if show > 0.01 {
                    p.circle_filled(xr.center(), 13.0, with_alpha(mix(BASE, ACTIVE, xh), 0.85 * show));
                    theme::paint_icon(&p, xr.center(), theme::icon::X, 13.0, with_alpha(mix(MUTED, STAR, xh), show));
                }
                if action_tip(xresp, "Tirar da vaga", None).clicked() {
                    removed = Some(i);
                }
            }
        }
        crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
        if resp.clicked() && removed != Some(i) {
            clicked = Some(i);
        }
    }
    if let Some(i) = removed {
        st.team[i] = None;
        st.pick = Some(i);
    } else if let Some(i) = clicked {
        st.pick = if st.pick == Some(i) { None } else { Some(i) };
        st.query.clear();
    }
}

/// Atalho: um time já montado na Oficina vira o time em campo.
fn saved_teams(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, roster: &Roster) {
    let teams: Vec<_> = crate::views::teams::saved(ui.ctx()).into_iter().filter(|t| t.main.is_some()).collect();
    if teams.is_empty() {
        return;
    }
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        let g = ui.painter().layout_no_wrap("Usar um time da Oficina".to_owned(), FontId::proportional(FS_LABEL), FAINT);
        let (r, _) = ui.allocate_exact_size(vec2(g.size().x, 34.0), Sense::hover());
        ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, FAINT);
        ui.add_space(S1);
        for t in teams {
            let ids = [t.main, t.mates[0], t.mates[1]];
            let same = ids == st.team;
            let main = t.main.and_then(|m| lib.resonator(m));
            let name = main.map_or("", |r| loc(&r.name));
            let g = ui.painter().layout_no_wrap(name.to_owned(), FontId::proportional(FS_LABEL), TEXT);
            let (rect, resp) = ui.allocate_exact_size(vec2(84.0 + g.size().x + S3, 34.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let p = ui.painter();
            p.rect(rect, 17.0, if same { ACTIVE } else { with_alpha(STAR, 0.03 + 0.05 * hov) }, Stroke::new(1.0, if same { LINE_STRONG } else { mix(LINE, LINE_STRONG, hov) }), egui::StrokeKind::Inside);
            for (k, id) in ids.iter().enumerate().rev() {
                let c = pos2(rect.left() + 17.0 + 20.0 * k as f32, rect.center().y);
                let ar = Rect::from_center_size(c, Vec2::splat(24.0));
                if let Some(r) = id.and_then(|id| lib.resonator(id)) {
                    avatar(ui, cx.store, ar, r.icon.as_deref(), if roster.has(r.id) { element_color(&element_key(lib, r)) } else { LINE_STRONG });
                } else {
                    ui.painter().circle_stroke(c, 11.0, Stroke::new(1.0, LINE_STRONG));
                }
            }
            ui.painter().galley(pos2(rect.left() + 80.0, rect.center().y - g.size().y / 2.0), g, if same { STAR } else { mix(TEXT, STAR, hov) });
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                st.team = ids;
                st.pick = None;
            }
        }
    });
}

/// Quem entra na vaga escolhida: quem você tem primeiro, depois o resto; busca pelo nome.
fn picker(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, roster: &Roster) {
    let Some(slot) = st.pick else { return };
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::title(format!("Tecla {}", st.cap(SLOTS[slot])), FS_PANEL_TITLE));
            ui.label(RichText::new("quem entra").color(FAINT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = S2;
                if pill(ui, "Fechar", Btn::Ghost, true).clicked() {
                    st.pick = None;
                }
                let te = ui.add(egui::TextEdit::singleline(&mut st.query).hint_text("Buscar pelo nome").desired_width(220.0));
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    st.pick = None;
                }
                if !te.has_focus() && st.query.is_empty() {
                    te.request_focus();
                }
            });
        });
        ui.add_space(S3);
        let q = fold(st.query.trim());
        let mut list: Vec<&Resonator> = lib.resonators.iter().filter(|r| q.is_empty() || fold(loc(&r.name)).contains(&q)).collect();
        list.sort_by_key(|r| (!roster.has(r.id), std::cmp::Reverse(r.rarity), r.source_order));
        if list.is_empty() {
            ui.label(RichText::new("Ninguém com esse nome.").color(MUTED));
            return;
        }
        let w = fill_width(ui.available_width(), 82.0, S2);
        let dimming = crate::roster::dimming(ui.ctx());
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            for r in list {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 84.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let has = roster.has(r.id);
                let here = st.team.iter().position(|m| *m == Some(r.id));
                let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
                let p = ui.painter();
                p.rect_filled(rect, R_CONTROL, with_alpha(STAR, 0.04 * hov + if here.is_some() { 0.04 } else { 0.0 }));
                let ec = element_color(&element_key(lib, r));
                let ar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 28.0), Vec2::splat(44.0 + 2.0 * hov));
                p.circle_filled(ar.center(), ar.width() / 2.0, CONTROL);
                if let Some(i) = &r.icon {
                    let tint = if has { Color32::WHITE } else { Color32::WHITE.lerp_to_gamma(with_alpha(Color32::from_gray(160), 0.6), dimming) };
                    paint_round_image(ui.ctx(), ui.painter(), &cx.store.asset_uri(i), ar, tint);
                }
                let p = ui.painter();
                p.circle_stroke(ar.center(), ar.width() / 2.0, Stroke::new(1.0, if has { mix(with_alpha(ec, 0.7), ec, hov) } else { LINE }));
                if let Some(k) = here {
                    keycap(p, ar.right_bottom() - vec2(4.0, 4.0), st.cap(SLOTS[k]), 9.0, BASE, STAR);
                }
                text_elided(p, pos2(rect.left() + 4.0, rect.top() + 58.0), loc(&r.name), FontId::proportional(FS_LABEL - 1.0), if has { TEXT } else { FAINT }, rect.width() - 8.0);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    chosen = Some(r.id);
                }
            }
        });
        if let Some(id) = chosen {
            // Já estava em outra tecla: as duas trocam de lugar.
            if let Some(k) = st.team.iter().position(|m| *m == Some(id)) {
                st.team[k] = st.team[slot];
            }
            st.team[slot] = Some(id);
            st.query.clear();
            st.pick = (0..3).find(|k| st.team[*k].is_none());
        }
    });
}

// ---------------------------------------------------------------------------
// Aparência
// ---------------------------------------------------------------------------

/// Altura das linhas de opção: a mesma em todas, para as duas colunas terminarem juntas.
const ROW: f32 = 60.0;

/// Linha de opção: nome e explicação à esquerda, controle à direita. Apagada quando não vale para
/// o formato escolhido.
fn opt(ui: &mut egui::Ui, on: bool, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_enabled_ui(on, |ui| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), ROW), Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_height(ROW);
            add(ui);
            ui.add_space(S3);
            let w = ui.available_width();
            // O texto é pintado (não empilhado): a linha tem sempre a mesma altura, com a explicação
            // em uma ou duas linhas.
            let (r, _) = ui.allocate_exact_size(vec2(w, ROW), Sense::hover());
            let p = ui.painter();
            let t = p.layout_no_wrap(title.to_owned(), FontId::proportional(FS_CONTROL), STAR);
            let s = p.layout(sub.to_owned(), FontId::proportional(FS_LABEL), MUTED, w);
            let y = r.center().y - (t.size().y + 2.0 + s.size().y) / 2.0;
            let below = y + t.size().y + 2.0;
            p.galley(pos2(r.left(), y), t, STAR);
            p.galley(pos2(r.left(), below), s, MUTED);
        });
    });
}

/// Dois painéis lado a lado, da mesma altura, ou um embaixo do outro em tela estreita.
fn two(ui: &mut egui::Ui, mut add: impl FnMut(&mut egui::Ui, usize)) {
    let w = ui.available_width();
    if w < WIDE {
        for k in 0..2 {
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui, k);
            });
            if k == 0 {
                ui.add_space(S3);
            }
        }
        return;
    }
    let each = (w - S3) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = S3;
        for k in 0..2 {
            ui.allocate_ui_with_layout(vec2(each, 0.0), Layout::top_down(Align::Min), |ui| {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    add(ui, k);
                });
            });
        }
    });
}

fn look(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    section_title(ui, "Aparência", "Muda na prévia e no jogo na mesma hora.");
    let was = st.config;
    let mut c = was;
    let keys = c.layout == Pieces::Full;
    // Cada painel junta o que mexe na mesma parte do overlay.
    two(ui, |ui, k| {
        ui.spacing_mut().slider_width = 150.0;
        ui.label(theme::title(["Linha do tempo", "Teclas e presença"][k], FS_CONTROL));
        ui.add_space(S1);
        if k == 0 {
            opt(ui, true, "Tempo na tela", "Quanto cada comando fica na linha", |ui| {
                ui.add(egui::Slider::new(&mut c.timeline_secs, Config::SECS).step_by(0.5).suffix(" s").custom_formatter(|v, _| format!("{v:.1}").replace('.', ",")).custom_parser(|t| t.replace(',', ".").trim_end_matches([' ', 's']).parse().ok()));
            });
            opt(ui, true, "Tempo entre os comandos", "Os segundos entre um toque e o próximo", |ui| {
                switch(ui, &mut c.gaps);
            });
            opt(ui, true, "Tempo desde o último uso", "De habilidade, Liberação e Eco de cada um. Não é a recarga", |ui| {
                switch(ui, &mut c.timers);
            });
            opt(ui, c.style == Style::Rail, "Legenda", if c.style == Style::Rail { "O nome da última ação, embaixo do trilho" } else { "Só no trilho: a lista já mostra os nomes" }, |ui| {
                switch(ui, &mut c.words);
            });
            let mut back = (c.back * 100.0).round();
            opt(ui, true, "Fundo escuro", "Sombra atrás da linha, para cenas claras", |ui| {
                ui.add(egui::Slider::new(&mut back, 0.0..=100.0).suffix("%").step_by(5.0).fixed_decimals(0));
            });
            c.back = back / 100.0;
            opt(ui, true, "Cor", "Do elemento de quem está em campo, ou neutra", |ui| {
                if let Some(i) = segmented(ui, "ov_tint", &["Elemento", "Branco"], (c.tint == Tint::White) as usize) {
                    c.tint = [Tint::Element, Tint::White][i];
                }
            });
        } else {
            // Apagada, a linha diz o que falta para ela valer.
            let off = "Só com as teclas à mostra";
            opt(ui, keys, "Ícones nas teclas", if keys { "Retrato e habilidade dentro de cada tecla" } else { off }, |ui| {
                switch(ui, &mut c.key_icons);
            });
            let kb = c.device != Device::Gamepad;
            opt(ui, keys && kb, "Mouse", if !keys { off } else if kb { "O desenho do mouse ao lado do teclado" } else { "Só com o teclado" }, |ui| {
                switch(ui, &mut c.mouse);
            });
            let pad = c.device != Device::Keyboard;
            opt(ui, pad, "Botões do controle", if pad { "Como os nomes aparecem" } else { "Só com o controle" }, |ui| {
                if let Some(i) = segmented(ui, "ov_pad", &["Xbox", "PlayStation"], (c.pad_labels == PadLabels::PlayStation) as usize) {
                    c.pad_labels = [PadLabels::Xbox, PadLabels::PlayStation][i];
                }
            });
            let mut pct = (c.opacity * 100.0).round();
            opt(ui, true, "Opacidade", "Do overlay inteiro", |ui| {
                ui.add(egui::Slider::new(&mut pct, 30.0..=100.0).suffix("%").step_by(5.0).fixed_decimals(0));
            });
            c.opacity = pct / 100.0;
            opt(ui, true, "Recuar quando parado", "Quase some sem comandos e volta no próximo", |ui| {
                switch(ui, &mut c.fade_idle);
            });
            let aim = st.target.all.current().filter(|t| !t.steps.is_empty());
            let sub = aim.map_or("Escolha uma na aba Rotação alvo".to_owned(), |t| if t.name.is_empty() { "Mostra o próximo comando".into() } else { format!("Mostra o próximo comando de \"{}\"", t.name) });
            opt(ui, aim.is_some(), "Rotação alvo", &sub, |ui| {
                switch(ui, &mut c.guide);
            });
        }
    });
    ui.add_space(S3);
    profiles(ui, st, dir);
    if c != was {
        st.set_config(dir, |d| {
            d.timeline_secs = c.timeline_secs;
            d.opacity = c.opacity;
            d.back = c.back;
            d.tint = c.tint;
            d.pad_labels = c.pad_labels;
            d.words = c.words;
            d.gaps = c.gaps;
            d.key_icons = c.key_icons;
            d.mouse = c.mouse;
            d.fade_idle = c.fade_idle;
            d.timers = c.timers;
            d.guide = c.guide;
        });
    }
}

/// Aparências guardadas com nome (uma para jogar, outra para gravar vídeo), com o lugar e o tamanho
/// na tela. A clara é a que está valendo.
fn profiles(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    let now = st.profiles.iter().position(|p| st.config.dressed(&p.look) == st.config && p.place == st.place);
    let mut list = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        if !st.profiles.is_empty() {
            ui.label(RichText::new("Aparências guardadas").color(MUTED).size(FS_LABEL));
        }
        for i in 0..st.profiles.len() {
            let on = now == Some(i);
            if action_tip(pill(ui, &st.profiles[i].name, if on { Btn::Primary } else { Btn::Ghost }, true), "Põe a aparência, o lugar e o tamanho no overlay", None).clicked() && !on {
                let p = st.profiles[i].clone();
                st.set_config(dir, |c| *c = c.dressed(&p.look));
                match &p.place {
                    Some(x) => {
                        if let Err(e) = overlay::save_place(dir, x) {
                            st.note = Some(format!("Não deu para guardar o lugar do overlay: {e:#}"));
                        }
                    }
                    None => overlay::reset_place(dir),
                }
                st.place = p.place;
            }
        }
        if let Some(name) = &mut st.naming {
            let te = ui.add(egui::TextEdit::singleline(name).hint_text("Nome, como \"Vídeo\"").char_limit(24).desired_width(180.0));
            let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            let ready = !name.trim().is_empty();
            // Com um nome que já existe, a nova toma o lugar dela.
            let old = st.profiles.iter().position(|p| p.name == name.trim());
            let ok = pill(ui, if old.is_some() { "Trocar a que existe" } else { "Guardar" }, Btn::Primary, ready).clicked();
            if (ok || (te.lost_focus() && enter)) && ready {
                let p = Profile { name: name.trim().to_owned(), look: st.config, place: overlay::load_place(dir) };
                let mut all = st.profiles.clone();
                match old {
                    Some(i) => all[i] = p,
                    None => all.push(p),
                }
                list = Some(all);
            }
            let first = te.id.with("nasceu");
            if !ui.data(|d| d.get_temp::<bool>(first)).unwrap_or(false) {
                ui.data_mut(|d| d.insert_temp(first, true));
                te.request_focus();
            }
            if pill(ui, "Cancelar", Btn::Ghost, true).clicked() || esc || list.is_some() {
                ui.data_mut(|d| d.remove::<bool>(first));
                st.naming = None;
            }
        } else {
            if now.is_none() && pill(ui, &format!("{} Guardar esta aparência", theme::icon::PLUS), Btn::Ghost, true).clicked() {
                st.naming = Some(String::new());
            }
            if let Some(i) = now {
                if pill(ui, &format!("Apagar \"{}\"", st.profiles[i].name), Btn::Ghost, true).clicked() {
                    let mut all = st.profiles.clone();
                    all.remove(i);
                    list = Some(all);
                }
            }
        }
    });
    if let Some(all) = list {
        match overlay::save_profiles(dir, &all) {
            Ok(()) => (st.profiles, st.place) = (all, overlay::load_place(dir)),
            Err(e) => st.note = Some(format!("Não deu para guardar a aparência: {e:#}.")),
        }
    }
}

// ---------------------------------------------------------------------------
// Teclas e atalhos
// ---------------------------------------------------------------------------

/// Título da seção com o botão de voltar (`reset`) à direita; `true` no clique.
fn section_reset(ui: &mut egui::Ui, title: &str, sub: &str, reset: &str, changed: bool) -> bool {
    let mut hit = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            hit = pill(ui, &format!("{} {reset}", theme::icon::ROTATE), Btn::Ghost, changed).clicked();
            ui.add_space(S3);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::title(title, FS_PANEL_TITLE));
                ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
            });
        });
    });
    ui.add_space(S3);
    hit
}

/// Uma ou mais teclas que se clicam para trocar, num espaço de largura fixa. `wait`: esperando a
/// tecla nova.
fn key_button(ui: &mut egui::Ui, id: egui::Id, parts: &[&str], wait: bool, w: f32) -> Response {
    let (_, rect) = ui.allocate_space(vec2(w, 34.0));
    let resp = ui.interact(rect, id, Sense::click());
    let hov = ui.ctx().animate_bool_with_time(id, resp.hovered() || wait, crate::motion::QUICK);
    let p = ui.painter();
    let font = FontId::new(FS_LABEL, theme::strong());
    if parts.is_empty() {
        let text = if wait { "Aperte…" } else { "Definir" };
        dashed_rect(p, rect.shrink(2.0), Stroke::new(1.0, mix(LINE_STRONG, STAR, 0.6 * hov)));
        p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(FS_LABEL), mix(FAINT, STAR, hov));
    } else {
        let gs: Vec<_> = parts.iter().map(|k| p.layout_no_wrap((*k).to_owned(), font.clone(), STAR)).collect();
        let ws: Vec<f32> = gs.iter().map(|g| (g.size().x + 16.0).max(30.0)).collect();
        // Tecla sozinha: no meio da coluna. Combinação: encostada na direita, como os outros controles.
        let total = ws.iter().sum::<f32>() + S1 * (ws.len() - 1) as f32;
        let mut x = if w > KEY_W { rect.right() - total } else { rect.center().x - total / 2.0 };
        for (g, kw) in gs.into_iter().zip(ws) {
            let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(kw, 28.0));
            p.rect(r, R_CONTROL, mix(CONTROL, ACTIVE, hov), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.55), hov)), egui::StrokeKind::Inside);
            p.hline(r.x_range().shrink(4.0), r.bottom() - 2.0, Stroke::new(1.0, with_alpha(Color32::BLACK, 0.4)));
            p.galley(r.center() - g.size() / 2.0, g, STAR);
            x += kw + S1;
        }
    }
    crate::motion::focus_ring(ui, &resp, rect, R_CONTROL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

const KEY_W: f32 = 104.0;
const PAD_W: f32 = 92.0;
const KEY_ROW: f32 = 46.0;

fn keys(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, dir: &Path) {
    let c = st.config;
    let game = *st.game.lock().unwrap();
    let home = game.unwrap_or_default();
    let (sub, reset) = match game {
        Some(_) if c.follow_game => ("Iguais às das configurações do jogo. Clique numa e aperte outra para mudar só aqui; o botão direito tira.", "Usar as do jogo"),
        Some(_) => ("Trocadas à mão. Clique na tecla e aperte a nova; o botão direito tira.", "Usar as do jogo"),
        None => ("Deixe igual ao que está nas configurações do jogo. Clique na tecla e aperte a nova; o botão direito tira.", "Restaurar padrão"),
    };
    if section_reset(ui, "Teclas do jogo", sub, reset, home != (c.binds, c.pad)) {
        st.set_config(dir, |c| {
            (c.binds, c.pad) = home;
            c.follow_game = true;
        });
        st.said = None;
        // O jogo pode ter mudado desde que a tela abriu.
        st.read_game(ui.ctx());
    }
    // Os ícones das habilidades são de quem abre o time.
    let lead = st.team.iter().flatten().next().copied().and_then(|id| lib.resonator(id));
    two(ui, |ui, k| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 22.0), Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = S2;
            for (t, w) in [("Teclado", KEY_W), ("Controle", PAD_W)] {
                let (r, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
                ui.painter().text(r.center(), Align2::CENTER_CENTER, t, FontId::proportional(FS_LABEL), FAINT);
            }
        });
        for cmd in &Cmd::ALL[k * Cmd::N / 2..(k + 1) * Cmd::N / 2] {
            key_row(ui, cx, st, lead, lib, *cmd, dir);
        }
    });
    said(ui, st, true);
}

fn key_row(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lead: Option<&Resonator>, lib: &Library, cmd: Cmd, dir: &Path) {
    let def = input::def(cmd);
    let wait = st.capture.as_ref().is_some_and(|c| c.done.is_none() && c.target == Target::Key(cmd));
    ui.allocate_ui_with_layout(vec2(ui.available_width(), KEY_ROW), Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_height(KEY_ROW);
        ui.spacing_mut().item_spacing.x = S2;
        let cap = st.cap(cmd);
        let parts: Vec<&str> = if wait || cap.is_empty() { vec![] } else { vec![cap] };
        let resp = key_button(ui, egui::Id::unique(("ov_tecla", cmd as usize)), &parts, wait, KEY_W);
        if resp.secondary_clicked() {
            st.set_config(dir, |c| {
                c.binds.set(cmd, 0);
                c.follow_game = false;
            });
            st.said = None;
        }
        if resp.clicked() {
            st.start_capture(ui.ctx(), Target::Key(cmd));
        }
        pad_button(ui, st, cmd, dir);
        // Ícone e nome no que sobrou.
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), KEY_ROW), Sense::hover());
        let p = ui.painter();
        let at = pos2(r.left() + 14.0, r.center().y);
        let ec = lead.map_or(MUTED, |r| element_color(&element_key(lib, r)));
        let member = def.switch.and_then(|s| st.team[s as usize]).and_then(|id| lib.resonator(id));
        if let Some(m) = member {
            avatar(ui, cx.store, Rect::from_center_size(at, Vec2::splat(28.0)), m.icon.as_deref(), element_color(&element_key(lib, m)));
        } else if let Some(uri) = def.skill.and_then(|s| skill_icon(cx, lead?, s)) {
            node(p, at, 14.0, ec, Some(&uri));
        } else {
            p.circle_filled(at, 14.0, CONTROL);
            let glyph = def.icon.unwrap_or(match cmd {
                Cmd::Up => theme::icon::ARROW_UP,
                Cmd::Down => theme::icon::ARROW_DOWN,
                Cmd::Left => theme::icon::ARROW_LEFT,
                Cmd::Right => theme::icon::ARROW_RIGHT,
                Cmd::Slot1 | Cmd::Slot2 | Cmd::Slot3 => theme::icon::USER_ROUND,
                Cmd::Attack | Cmd::Resonance | Cmd::Liberation => theme::icon::SWORDS,
                _ => theme::icon::PLUS,
            });
            theme::paint_icon(p, at, glyph, 14.0, MUTED);
        }
        let name = member.map_or(def.name.to_owned(), |m| format!("Trocar para {}", loc(&m.name)));
        let x = r.left() + 28.0 + S3;
        let g = p.layout_no_wrap(name.clone(), FontId::proportional(FS_CONTROL), TEXT);
        text_elided(p, pos2(x, r.center().y - g.size().y / 2.0), &name, FontId::proportional(FS_CONTROL), TEXT, r.right() - x);
    });
}

/// O botão do controle de um comando, com a grade de escolha embaixo.
fn pad_button(ui: &mut egui::Ui, st: &mut OverlayState, cmd: Cmd, dir: &Path) {
    let labels = st.config.pad_labels;
    let now = st.config.pad.get(cmd);
    let parts: Vec<&str> = now.map(|i| overlay::pad_name(i, labels)).into_iter().collect();
    let resp = key_button(ui, egui::Id::unique(("ov_botao", cmd as usize)), &parts, false, PAD_W);
    let mut pick: Option<Option<usize>> = None;
    if resp.secondary_clicked() {
        pick = Some(None);
    }
    egui::Popup::menu(&resp).width(4.0 * 84.0 + 3.0 * S1).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(S1, S1);
        for row in 0..PAD_BUTTONS.len() / 4 {
            ui.horizontal(|ui| {
                for i in row * 4..row * 4 + 4 {
                    let (r, b) = ui.allocate_exact_size(vec2(84.0, 32.0), Sense::click());
                    let hov = ui.ctx().animate_bool_with_time(b.id, b.hovered() || b.has_focus(), crate::motion::QUICK);
                    let on = now == Some(i);
                    ui.painter().rect_filled(r, R_CONTROL, if on { ACTIVE } else { with_alpha(STAR, 0.03 + 0.06 * hov) });
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, overlay::pad_name(i, labels), FontId::proportional(FS_LABEL), if on { STAR } else { mix(TEXT, STAR, hov) });
                    if b.clicked() {
                        pick = Some(Some(i));
                        ui.close();
                    }
                }
            });
        }
        ui.add_space(S1);
        if pill(ui, "Sem botão", Btn::Ghost, now.is_some()).clicked() {
            pick = Some(None);
            ui.close();
        }
    });
    if let Some(b) = pick {
        let mut other = None;
        st.set_config(dir, |c| {
            other = c.pad.set(cmd, b);
            c.follow_game = false;
        });
        st.said = other.map(|o| {
            let has = st.config.pad.get(o).map(|i| overlay::pad_name(i, labels));
            (true, format!("{} já usava esse botão e ficou {}.", input::def(o).name, has.map_or("sem botão".to_owned(), |h| format!("com {h}"))))
        });
    }
}

/// O que a última troca fez, embaixo da seção onde ela aconteceu.
fn said(ui: &mut egui::Ui, st: &OverlayState, keys: bool) {
    if let Some((k, t)) = &st.said {
        if *k == keys {
            ui.add_space(S2);
            ui.label(RichText::new(t).color(TEXT).size(FS_LABEL));
        }
    }
}

fn shortcut_text(s: Shortcut) -> (&'static str, &'static str) {
    match s {
        Shortcut::Adjust => ("Ajustar", "Mover, redimensionar e testar as teclas. Funciona até fora do jogo."),
        Shortcut::Hide => ("Esconder e mostrar", "O overlay some na hora e volta com o mesmo atalho."),
        Shortcut::Freeze => ("Congelar", "Para a linha do tempo onde ela está, para ler com calma."),
        Shortcut::Style => ("Trilho ou lista", "Troca o formato da linha do tempo."),
        Shortcut::Keys => ("Teclas à vista", "Mostra ou tira o teclado (ou o controle) de perto da linha."),
        Shortcut::Record => ("Gravar as lutas", "Liga e desliga a gravação. Desligar no meio guarda a luta até ali."),
        Shortcut::Restart => ("Recomeçar o alvo", "A rotação alvo volta ao primeiro passo."),
    }
}

/// Outros programas que usam a mesma combinação.
fn clash(k: Hotkey) -> Option<&'static str> {
    let ch = vk_name(k.vk);
    match (k.ctrl, k.shift, k.alt, ch) {
        (true, true, false, "O") => Some("Ctrl+Shift+O também abre o overlay da AMD."),
        (false, false, true, "R") => Some("Alt+R também abre o AMD Software."),
        (false, false, true, "Z") => Some("Alt+Z também abre o painel da AMD ou o da NVIDIA."),
        (false, false, true, "F4") => Some("Alt+F4 também fecha o jogo."),
        _ => None,
    }
}

fn shortcuts(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    if section_reset(ui, "Atalhos do overlay", "Valem com o jogo aberto. Clique e aperte a combinação: com Ctrl, Shift ou Alt, ou uma tecla F sozinha.", "Restaurar padrão", st.config.hotkeys != Hotkeys::default()) {
        st.set_config(dir, |c| c.hotkeys = Hotkeys::default());
        st.said = None;
    }
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        for s in Shortcut::ALL {
            let held = st.capture.as_ref().filter(|c| c.done.is_none() && c.target == Target::Combo(s)).map(|c| c.held);
            let (title, sub) = shortcut_text(s);
            opt(ui, true, title, sub, |ui| {
                let parts = match held {
                    Some(h) => [(h.ctrl, "Ctrl"), (h.shift, "Shift"), (h.alt, "Alt")].into_iter().filter(|x| x.0).map(|x| x.1).collect(),
                    None => st.config.hotkeys.get(s).parts(),
                };
                let resp = key_button(ui, egui::Id::unique(("ov_atalho", s as usize)), &parts, held.is_some(), 176.0);
                if resp.secondary_clicked() {
                    st.set_config(dir, |c| {
                        c.hotkeys.set(s, Hotkey::default());
                    });
                    st.said = None;
                }
                if resp.clicked() {
                    st.start_capture(ui.ctx(), Target::Combo(s));
                }
            });
        }
    });
    said(ui, st, false);
}

/// Esperando a tecla nova. Enquanto isso, os cliques e as teclas não chegam no resto do app.
fn capture(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    let Some(mut c) = st.capture.take() else { return };
    let ctx = ui.ctx().clone();
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(CAPTURING), pass));
    ctx.request_repaint();
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("ov_captura")).order(egui::Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
        ui.allocate_rect(screen, Sense::click_and_drag());
    });
    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
    if ctx.input(|i| i.viewport().focused) == Some(false) {
        return;
    }
    let down = pressed();
    // Já trocou: espera soltar tudo, para o clique ou a tecla não valer para mais nada.
    if let Some(n) = c.done {
        if !down.is_empty() {
            st.capture = Some(c);
        } else if n > 0 {
            c.done = Some(n - 1);
            st.capture = Some(c);
        }
        return;
    }
    if !c.armed {
        c.armed = down.is_empty();
        st.capture = Some(c);
        return;
    }
    let got = read_press(c.target, &down);
    if let Target::Combo(_) = c.target {
        c.held = mods(&down);
    }
    match got {
        Press::Nothing => {}
        Press::Cancel => c.done = Some(1),
        Press::Key(cmd, vk) => {
            let mut other = None;
            st.set_config(dir, |c| {
                other = c.binds.set(cmd, vk);
                c.follow_game = false;
            });
            st.said = other.map(|o| {
                let cap = st.cap(o);
                let now = if cap.is_empty() { "sem tecla".to_owned() } else { format!("com {cap}") };
                (true, format!("{} já usava {} e ficou {now}.", input::def(o).name, vk_name(vk)))
            });
            c.done = Some(1);
        }
        Press::Combo(s, k) => {
            let mut other = None;
            st.set_config(dir, |c| other = c.hotkeys.set(s, k));
            st.said = other
                .map(|o| {
                    let text = st.config.hotkeys.get(o).text();
                    format!("\"{}\" já usava {} e ficou {}.", shortcut_text(o).0, k.text(), if text.is_empty() { "sem atalho".to_owned() } else { format!("com {text}") })
                })
                .or(clash(k).map(str::to_owned))
                .map(|t| (false, t));
            c.done = Some(1);
        }
        Press::Alone(vk) => st.said = Some((false, format!("{} sozinha é do jogo. Junte Ctrl, Shift ou Alt.", vk_name(vk)))),
    }
    st.capture = Some(c);
}

/// O que as teclas apertadas agora querem dizer para a troca em curso.
#[derive(Debug, PartialEq)]
enum Press {
    Nothing,
    /// Esc, ou (num atalho) um clique.
    Cancel,
    Key(Cmd, u16),
    Combo(Shortcut, Hotkey),
    /// Tecla do jogo sem Ctrl, Shift nem Alt: não serve de atalho.
    Alone(u16),
}

/// Ctrl, Shift e Alt apertados.
fn mods(down: &[u16]) -> Hotkey {
    let any = |a: u16, b: u16| down.contains(&a) || down.contains(&b);
    Hotkey { ctrl: any(0xA2, 0xA3), shift: any(0xA0, 0xA1), alt: any(0xA4, 0xA5), vk: 0 }
}

fn read_press(target: Target, down: &[u16]) -> Press {
    if down.contains(&0x1B) {
        return Press::Cancel;
    }
    // As teclas do Windows nunca são do jogo.
    let mut keys = down.iter().copied().filter(|vk| !matches!(vk, 0x5B | 0x5C));
    match target {
        // O AltGr chega como Ctrl + Alt direito.
        Target::Key(cmd) if down.contains(&0xA5) => Press::Key(cmd, 0xA5),
        Target::Key(cmd) => keys.next().map_or(Press::Nothing, |vk| Press::Key(cmd, vk)),
        Target::Combo(s) => match keys.find(|vk| !matches!(vk, 0xA0..=0xA5)) {
            None => Press::Nothing,
            Some(1..=6) => Press::Cancel,
            Some(vk) => {
                let k = Hotkey { vk, ..mods(down) };
                if k.valid() {
                    Press::Combo(s, k)
                } else {
                    Press::Alone(vk)
                }
            }
        },
    }
}

#[cfg(windows)]
fn pressed() -> Vec<u16> {
    tethys_input::win::pressed()
}

#[cfg(not(windows))]
fn pressed() -> Vec<u16> {
    Vec::new()
}

// ---------------------------------------------------------------------------
// Abrir como administrador
// ---------------------------------------------------------------------------

/// O executável do overlay: ao lado do app (instalado ou portátil) ou, no desenvolvimento, no
/// `target/` do cargo.
fn overlay_exe() -> Option<PathBuf> {
    let here = std::env::current_exe().ok()?;
    let dir = here.parent()?;
    [dir.join("tethys-input.exe"), dir.join("..").join("debug").join("tethys-input.exe"), dir.join("..").join("release").join("tethys-input.exe")].into_iter().find(|p| p.exists())
}

#[cfg(windows)]
fn run_as_admin(exe: &Path, params: &str) -> Result<(), String> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(h: isize, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, file, params) = (wide("runas"), wide(&exe.to_string_lossy()), wide(params));
    // SAFETY: strings terminadas em zero que vivem até o fim da chamada; 4 = SW_SHOWNOACTIVATE.
    let code = unsafe { ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), 4) };
    match code {
        c if c > 32 => Ok(()),
        // SE_ERR_ACCESSDENIED: a pessoa disse não no pedido do Windows.
        5 => Err("Sem a permissão de administrador o overlay não consegue ler as teclas com o jogo aberto.".into()),
        c => Err(format!("Não deu para abrir o overlay (código {c}).")),
    }
}

#[cfg(not(windows))]
fn run_as_admin(_exe: &Path, _params: &str) -> Result<(), String> {
    Err("O overlay só existe no Windows.".into())
}

fn launch(st: &mut OverlayState, ctx: &egui::Context, dir: &Path) {
    let Some(exe) = overlay_exe() else {
        st.note = Some("Não achei o tethys-input.exe ao lado do app. Reinstale o TETHYS.".into());
        return;
    };
    st.note = None;
    st.launching = true;
    // As teclas do jogo podem ter mudado desde que a tela abriu.
    st.read_game(ctx);
    let params = format!("--data \"{}\" --parent {}", dir.display(), std::process::id());
    let (out, ctx) = (st.launch.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = run_as_admin(&exe, &params);
        *out.lock().unwrap() = Some(r);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: u16 = 0xA2;
    const F9: u16 = 0x78;

    #[test]
    fn a_tecla_apertada_troca_o_comando() {
        let t = Target::Key(Cmd::Echo);
        assert_eq!(read_press(t, &[]), Press::Nothing);
        assert_eq!(read_press(t, &[0x46]), Press::Key(Cmd::Echo, 0x46));
        // Ctrl, Shift e os botões do mouse também servem de tecla do jogo.
        assert_eq!(read_press(t, &[CTRL]), Press::Key(Cmd::Echo, CTRL));
        assert_eq!(read_press(t, &[0x05]), Press::Key(Cmd::Echo, 0x05));
        assert_eq!(read_press(t, &[CTRL, 0xA5]), Press::Key(Cmd::Echo, 0xA5));
        assert_eq!(read_press(t, &[0x5B]), Press::Nothing);
        assert_eq!(read_press(t, &[0x1B]), Press::Cancel);
    }

    #[test]
    fn atalho_precisa_de_apoio_ou_tecla_f() {
        let t = Target::Combo(Shortcut::Adjust);
        // Só o apoio: ainda esperando a tecla.
        assert_eq!(read_press(t, &[CTRL]), Press::Nothing);
        assert!(mods(&[CTRL]).ctrl);
        assert_eq!(read_press(t, &[F9, CTRL]), Press::Combo(Shortcut::Adjust, Hotkey { ctrl: true, vk: F9, ..Hotkey::default() }));
        assert_eq!(read_press(t, &[F9]), Press::Combo(Shortcut::Adjust, Hotkey { vk: F9, ..Hotkey::default() }));
        assert_eq!(read_press(t, &[0x45]), Press::Alone(0x45));
        assert_eq!(read_press(t, &[0x01]), Press::Cancel);
        assert_eq!(read_press(t, &[0x1B, CTRL]), Press::Cancel);
    }
}
