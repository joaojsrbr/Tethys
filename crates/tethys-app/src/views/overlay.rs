//! Overlay no jogo: o time em campo (quem está nas teclas 1, 2 e 3), como o overlay aparece e o
//! botão que o abre por cima do jogo.
//!
//! - O overlay é outro executável (`tethys-input`), aberto como administrador: o jogo roda
//!   elevado, e o Windows só entrega as teclas de uma janela elevada a outro processo elevado. O
//!   TETHYS continua sem privilégio.
//! - Conversa só por arquivos em `<dados>/overlay/` ([`tethys_sync::overlay`]): esta tela grava o
//!   time (`time.json` + ícones) e o `config.json`; o overlay grava o batimento (`.ativo`), o lugar
//!   e o que muda no modo Ajustar. Os dois releem o que o outro escreveu.
//! - O trio fica no `conta.db` (`user_kv`, chave `overlay_team`).

use super::*;
use crate::app::Ctx;
use crate::roster::{self, Roster};
use crate::views::settings::{row_with, section, toggle_row};
use crate::views::teams::{dashed_rect, pill, segmented, Btn};
use egui::{pos2, vec2, Align, Align2, CornerRadius, FontId, Layout, Pos2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tethys_sync::model::{Library, Resonator};
use tethys_sync::overlay::{self, Config, Device, Layout as Pieces, Skill, Style};

const KEY_TEAM: &str = "overlay_team";
/// De quanto em quanto tempo (s) a tela relê o batimento e o `config.json` do overlay.
const POLL: f64 = 1.0;
/// Teclas de troca, na ordem das vagas.
const KEYS: [&str; 3] = ["1", "2", "3"];
/// Habilidades que o card mostra, com a tecla do esquema padrão.
const CARD_SKILLS: [(Skill, &str); 3] = [(Skill::Attack, "ESQ"), (Skill::Resonance, "E"), (Skill::Liberation, "R")];

#[derive(Default)]
pub struct OverlayState {
    loaded: Option<PathBuf>,
    team: [Option<u32>; 3],
    saved: [Option<u32>; 3],
    config: Config,
    /// Vaga que o seletor está preenchendo.
    pick: Option<usize>,
    query: String,
    alive: Option<overlay::Alive>,
    polled: f64,
    /// Resultado do último "Abrir no jogo" (chega de outra thread: o pedido de administrador
    /// segura a chamada até a pessoa responder).
    launch: Arc<Mutex<Option<Result<(), String>>>>,
    launching: bool,
    note: Option<String>,
    /// Gravando o time para o overlay (ícones saem do banco numa thread).
    writing: Arc<Mutex<Option<Result<(), String>>>>,
}

impl OverlayState {
    fn load(&mut self, ctx: &egui::Context, dir: &Path) {
        if self.loaded.as_deref() == Some(dir) {
            return;
        }
        crate::user::init(ctx, dir);
        self.team = crate::user::get(ctx, KEY_TEAM).unwrap_or_default();
        self.saved = self.team;
        self.config = overlay::load_config(dir);
        self.loaded = Some(dir.to_path_buf());
    }

    fn set_config(&mut self, dir: &Path, f: impl FnOnce(&mut Config)) {
        let mut c = overlay::load_config(dir);
        f(&mut c);
        self.config = c;
        let _ = overlay::save_config(dir, &c);
    }

    /// Guarda o trio e monta os arquivos que o overlay lê (nomes, cores e ícones das habilidades).
    fn save_team(&mut self, ctx: &egui::Context, dir: &Path) {
        crate::user::set(ctx, KEY_TEAM, &self.team);
        self.saved = self.team;
        let ids: Vec<u32> = self.team.iter().flatten().copied().collect();
        let (dir, out, ctx) = (dir.to_path_buf(), self.writing.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = if ids.is_empty() {
                overlay::clear_team(&dir);
                Ok(())
            } else {
                overlay::team_from_db(&dir, &dir, &ids).map_err(|e| format!("{e:#}"))
            };
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }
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
    let params = format!("--data \"{}\" --parent {}", dir.display(), std::process::id());
    let (out, ctx) = (st.launch.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = run_as_admin(&exe, &params);
        *out.lock().unwrap() = Some(r);
        ctx.request_repaint();
    });
}

// ---------------------------------------------------------------------------
// Tela
// ---------------------------------------------------------------------------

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
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(POLL));
    if let Some(r) = st.launch.lock().unwrap().take() {
        st.launching = false;
        st.note = r.err();
        st.polled = now - POLL + 0.5;
    }
    if let Some(Err(e)) = st.writing.lock().unwrap().take() {
        st.note = Some(format!("Não deu para preparar o time para o overlay: {e}"));
    }
    let Some(lib) = cx.store.library.clone() else {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            ui.label(theme::title("Overlay no jogo", FS_PAGE));
            ui.add_space(S3);
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                empty_state(ui, "Biblioteca vazia", "Sincronize em Fontes de dados para escolher o time.");
            });
        });
        return;
    };
    let roster = roster::get(ui.ctx(), cx.store, cx.entered);
    egui::ScrollArea::vertical().id_salt("overlay_scroll").auto_shrink([false, false]).show(ui, |ui| {
        let m = super::side(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            header(ui, cx, st, &dir);
            ui.add_space(S5);
            section(ui, "Time em campo", "Quem está em cada tecla de troca. O overlay mostra o ícone da habilidade de quem estiver em campo.");
            cards(ui, cx, st, &lib);
            saved_teams(ui, cx, st, &lib, &roster);
            if st.pick.is_some() {
                ui.add_space(S3);
                picker(ui, cx, st, &lib, &roster);
            }
            ui.add_space(S5 + S3);
            look(ui, cx, st, &lib, &dir);
        });
    });
    if st.team != st.saved {
        st.save_team(ui.ctx(), &dir);
    }
}

fn header(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, dir: &Path) {
    let _ = cx;
    let open = st.alive.is_some();
    let compact = theme::compact(ui.ctx());
    let title = |ui: &mut egui::Ui| {
        ui.vertical(|ui| {
            ui.label(theme::title("Overlay no jogo", FS_PAGE));
            ui.label(RichText::new("Os botões que você aperta, por cima do jogo, com o ícone da habilidade de quem está em campo. Nada é gravado.").color(MUTED));
        });
    };
    let actions =|ui: &mut egui::Ui, st: &mut OverlayState| {
        ui.spacing_mut().item_spacing.x = S2;
        if open {
            if pill(ui, &format!("{} Fechar", theme::icon::POWER), Btn::Ghost, true).clicked() {
                let _ = overlay::request_stop(dir);
                st.polled = 0.0;
            }
            let adjusting = st.config.adjust;
            let label = if adjusting { format!("{} Ajustando no jogo", theme::icon::MOVE) } else { format!("{} Ajustar posição e tamanho", theme::icon::MOVE) };
            if action_tip(pill(ui, &label, Btn::Ghost, !adjusting), "Mostra a barra e as alças no overlay. Também: Ctrl+Shift+O no jogo", None).clicked() {
                st.set_config(dir, |c| c.adjust = true);
            }
        } else {
            let label = if st.launching { format!("{} Esperando a permissão…", theme::icon::SHIELD_CHECK) } else { format!("{} Abrir no jogo", theme::icon::SHIELD_CHECK) };
            if pill(ui, &label, Btn::Primary, !st.launching).clicked() {
                launch(st, ui.ctx(), dir);
            }
        }
        status(ui, st.alive);
    };
    if compact {
        title(ui);
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| actions(ui, st));
    } else {
        ui.horizontal(|ui| {
            title(ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| actions(ui, st));
        });
    }
    ui.add_space(S2);
    ui.label(
        RichText::new("Pede permissão de administrador: o jogo roda elevado, e o Windows só entrega as teclas a outro programa elevado. Lê só os comandos do jogo, e só com o jogo (ou o modo Ajustar) na frente.")
            .color(FAINT)
            .size(FS_LABEL),
    );
    // O atalho fica escrito aqui o tempo todo (no overlay a dica some depois de 4 s).
    ui.add_space(S2);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = S1;
        for k in ["Ctrl", "Shift", "O"] {
            let g = ui.painter().layout_no_wrap(k.to_owned(), FontId::new(FS_LABEL - 1.0, theme::strong()), STAR);
            let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 22.0), Sense::hover());
            ui.painter().rect(r, 5.0, CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
            ui.painter().galley(r.center() - g.size() / 2.0, g, STAR);
        }
        ui.add_space(S1);
        ui.label(RichText::new("abre e fecha o modo Ajustar: mover, redimensionar, fechar e testar as teclas sem o jogo. Fora dele, o overlay só aparece com o jogo na frente.").color(MUTED).size(FS_LABEL));
    });
    if let Some(n) = &st.note {
        ui.add_space(S1);
        ui.label(RichText::new(n).color(LAMENT).size(FS_LABEL));
    }
}

/// "Fechado", "Aberto · esperando o jogo" ou "No jogo", com o ponto de estado.
fn status(ui: &mut egui::Ui, a: Option<overlay::Alive>) {
    let (text, color) = match a {
        None => ("Fechado", FAINT),
        Some(a) if a.game => ("No jogo", CALM),
        Some(_) => ("Aberto · esperando o jogo", MUTED),
    };
    let font = FontId::proportional(FS_LABEL);
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 34.0), Sense::hover());
    let p = ui.painter();
    let dot = pos2(r.left() + 8.0, r.center().y);
    if a.is_some_and(|a| a.game) {
        crate::backdrop::radial(p, dot, Vec2::splat(18.0), with_alpha(CALM, 0.25));
    }
    p.circle_filled(dot, 3.5, color);
    p.galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, color);
}

// ---------------------------------------------------------------------------
// Time em campo
// ---------------------------------------------------------------------------

fn element_name<'a>(lib: &'a Library, r: &Resonator) -> &'a str {
    lib.element(r.element_id).map_or("", |e| loc(&e.name))
}

/// Ícones das habilidades do card, pela ficha (os mesmos que o overlay usa).
fn skill_icons(cx: &Ctx, id: u32) -> Vec<(Skill, Option<String>)> {
    let d = cx.store.detail(id);
    CARD_SKILLS
        .iter()
        .map(|(k, _)| {
            let icon = d.as_ref().and_then(|d| d.skills.iter().find(|s| Skill::from_kind(&s.kind) == Some(*k)).and_then(|s| s.icon.clone()));
            (*k, icon.map(|i| cx.store.asset_uri(&i)))
        })
        .collect()
}

/// Nó de habilidade como no overlay: círculo com o fundo no tom do elemento, aro fino e o ícone.
fn node(ui: &egui::Ui, c: Pos2, r: f32, color: Color32, icon: Option<&str>, key: &str, a: f32) {
    let p = ui.painter();
    crate::backdrop::radial(p, c, Vec2::splat(r * 2.6), with_alpha(color, 0.18 * a));
    p.circle_filled(c, r, with_alpha(mix(BASE, color, 0.28), 0.95 * a));
    p.circle_stroke(c, r, Stroke::new(1.0, with_alpha(mix(color, STAR, 0.35), 0.85 * a)));
    match icon {
        Some(uri) => {
            crate::assets::paint(p, uri, Rect::from_center_size(c, Vec2::splat(r * 1.3)), crate::assets::Fit::Contain, Vec2::splat(0.5), 0.0, with_alpha(Color32::WHITE, a));
        }
        None => {
            p.text(c, Align2::CENTER_CENTER, key, FontId::new(11.0, theme::strong()), with_alpha(STAR, a));
        }
    }
}

/// Tecla desenhada como tecla (o número da vaga, a letra embaixo do nó).
fn keycap(p: &egui::Painter, center: Pos2, text: &str, size: f32, fill: Color32, color: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_owned(), FontId::new(size, theme::strong()), color);
    let r = Rect::from_center_size(center, vec2((g.size().x + size).max(size * 1.9), size * 1.9));
    p.rect(r, 5.0, fill, Stroke::new(1.0, with_alpha(STAR, 0.22)), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, color);
    r
}

fn cards(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library) {
    let gap = S3;
    let w = ((ui.available_width() - 2.0 * gap) / 3.0).floor();
    let h = (w * 0.7).clamp(260.0, 330.0);
    let mut clicked = None;
    let mut removed = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for i in 0..3 {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let picking = ui.ctx().animate_bool_with_time(resp.id.with("pick"), st.pick == Some(i), crate::motion::SETTLE);
            let member = st.team[i].and_then(|id| lib.resonator(id));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            match member {
                None => {
                    let p = ui.painter();
                    p.rect_filled(rect, R_PANEL, with_alpha(STAR, 0.02 + 0.03 * hov + 0.03 * picking));
                    dashed_rect(p, rect.shrink(1.0), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.7), hov.max(picking))));
                    keycap(p, rect.center() - vec2(0.0, 22.0), KEYS[i], 15.0, with_alpha(CONTROL, 0.9), STAR);
                    p.text(rect.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, "Escolher", FontId::new(FS_CONTROL, theme::strong()), mix(TEXT, STAR, hov));
                    p.text(rect.center() + vec2(0.0, 36.0), Align2::CENTER_CENTER, format!("Quem entra na tecla {}", KEYS[i]), FontId::proportional(FS_LABEL), FAINT);
                }
                Some(r) => {
                    let ec = element_color(&element_key(lib, r));
                    let lift = rect.translate(vec2(0.0, -2.0 * hov));
                    let p = ui.painter();
                    p.rect_filled(lift, R_PANEL, mix(PANEL, ec, 0.10));
                    // Arte do card ocupando tudo; sem arte, o ícone grande no tom do elemento.
                    let art = cx.store.detail(r.id).and_then(|d| d.art.card.clone());
                    let drawn = art.is_some_and(|a| crate::assets::paint(p, &cx.store.asset_uri(&a), lift, crate::assets::Fit::Cover, vec2(0.5, 0.14), R_PANEL as f32, Color32::WHITE));
                    if !drawn {
                        if let Some(ic) = &r.icon {
                            paint_round_image(ui.ctx(), p, &cx.store.asset_uri(ic), Rect::from_center_size(lift.center() - vec2(0.0, 40.0), Vec2::splat(w * 0.42)), Color32::WHITE);
                        }
                    }
                    // Véu escuro embaixo, onde mora o texto.
                    let fade_top = lift.top() + lift.height() * 0.38;
                    let solid = lift.bottom() - 112.0;
                    gradient(p, Rect::from_x_y_ranges(lift.x_range(), fade_top..=solid), with_alpha(SHELL, 0.0), with_alpha(SHELL, 0.94));
                    let cr = R_PANEL;
                    p.rect_filled(Rect::from_x_y_ranges(lift.x_range(), solid..=lift.bottom()), CornerRadius { nw: 0, ne: 0, sw: cr, se: cr }, with_alpha(SHELL, 0.94));
                    // Contorno: acende no tom do elemento quando é a vaga que o seletor preenche.
                    let border = mix(mix(with_alpha(STAR, 0.10), with_alpha(STAR, 0.22), hov), with_alpha(ec, 0.9), picking);
                    p.rect_stroke(lift, R_PANEL, Stroke::new(1.0 + 0.5 * picking, border), egui::StrokeKind::Inside);
                    keycap(p, lift.left_top() + vec2(S3 + 13.0, S3 + 14.0), KEYS[i], 14.0, with_alpha(BASE, 0.78), STAR);
                    // Nome, elemento e a fileira de habilidades (exatamente como no overlay).
                    let x = lift.left() + S4;
                    let base_y = lift.bottom() - S4;
                    let row_y = base_y - 22.0;
                    let name_y = row_y - 50.0;
                    text_elided(p, pos2(x, name_y - 12.0), loc(&r.name), FontId::new(FS_READOUT, theme::strong()), STAR, lift.width() - 2.0 * S4);
                    p.text(pos2(x, name_y + 16.0), Align2::LEFT_CENTER, element_name(lib, r), FontId::proportional(FS_LABEL), mix(ec, STAR, 0.25));
                    let skills = skill_icons(cx, r.id);
                    let nr = 17.0;
                    for (k, ((_, icon), (_, key))) in skills.iter().zip(CARD_SKILLS.iter()).enumerate() {
                        let c = pos2(x + nr + k as f32 * (2.0 * nr + 14.0), row_y);
                        node(ui, c, nr, ec, icon.as_deref(), key, 1.0);
                        let p = ui.painter();
                        p.text(c + vec2(0.0, nr + 10.0), Align2::CENTER_CENTER, *key, FontId::new(10.0, theme::strong()), MUTED);
                    }
                    // Tirar da vaga: aparece no hover, no canto.
                    let xr = Rect::from_center_size(lift.right_top() + vec2(-S3 - 12.0, S3 + 12.0), Vec2::splat(26.0));
                    let xresp = ui.interact(xr, resp.id.with("tirar"), Sense::click());
                    let xh = ui.ctx().animate_bool_with_time(xresp.id, xresp.hovered(), crate::motion::QUICK);
                    if hov > 0.01 {
                        let p = ui.painter();
                        p.circle_filled(xr.center(), 13.0, with_alpha(mix(BASE, ACTIVE, xh), 0.85 * hov));
                        theme::paint_icon(p, xr.center(), theme::icon::X, 13.0, with_alpha(mix(MUTED, STAR, xh), hov));
                    }
                    if action_tip(xresp, "Tirar da vaga", None).clicked() {
                        removed = Some(i);
                    }
                }
            }
            if resp.clicked() && removed != Some(i) {
                clicked = Some(i);
            }
        }
    });
    if let Some(i) = removed {
        st.team[i] = None;
        st.pick = Some(i);
    } else if let Some(i) = clicked {
        st.pick = if st.pick == Some(i) { None } else { Some(i) };
        st.query.clear();
    }
}

/// Degradê vertical (de `top` a `bottom`).
fn gradient(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Atalho: um time já montado em Equipes vira o time em campo.
fn saved_teams(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, roster: &Roster) {
    let teams: Vec<_> = crate::views::teams::saved(ui.ctx()).into_iter().filter(|t| t.main.is_some()).collect();
    if teams.is_empty() {
        return;
    }
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        ui.label(RichText::new("Usar um time de Equipes").color(FAINT).size(FS_LABEL));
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
            ui.label(theme::title(format!("Tecla {}", KEYS[slot]), FS_PANEL_TITLE));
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
                    let tint = if has { Color32::WHITE } else { with_alpha(Color32::from_gray(160), 0.6) };
                    paint_round_image(ui.ctx(), ui.painter(), &cx.store.asset_uri(i), ar, tint);
                }
                let p = ui.painter();
                p.circle_stroke(ar.center(), ar.width() / 2.0, Stroke::new(1.0, if has { mix(with_alpha(ec, 0.7), ec, hov) } else { LINE }));
                if let Some(k) = here {
                    keycap(p, ar.right_bottom() - vec2(4.0, 4.0), KEYS[k], 9.0, BASE, STAR);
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
// Como aparece
// ---------------------------------------------------------------------------

fn look(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut OverlayState, lib: &Library, dir: &Path) {
    section(ui, "Como aparece", "Tudo aqui vale na hora, com o overlay aberto. Posição e tamanho se ajustam no próprio overlay.");
    // Cores do time escolhido nas prévias (sem time, o tom neutro).
    let colors: Vec<Color32> = st.team.iter().flatten().filter_map(|id| lib.resonator(*id)).map(|r| element_color(&element_key(lib, r))).collect();
    let colors = if colors.is_empty() { vec![STAR] } else { colors };
    let gap = S3;
    let w = ((ui.available_width() - gap) / 2.0).floor();
    let mut pick = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (style, title, sub) in [
            (Style::Rail, "Trilho", "Uma linha com o \"agora\" na ponta. A distância entre os nós é o tempo, e a cor muda com quem entra."),
            (Style::List, "Lista", "Uma coluna, o mais novo em cima, com o nome de cada ação e quanto tempo você segurou."),
        ] {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 232.0), Sense::click());
            let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), st.config.style == style, crate::motion::SETTLE);
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
            let p = ui.painter();
            p.rect(rect, R_PANEL, mix(mix(PANEL, CONTROL, hov * 0.6), ACTIVE, on * 0.6), Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), with_alpha(STAR, 0.55), on)), egui::StrokeKind::Inside);
            let stage = Rect::from_min_size(rect.min + vec2(S3, S3), vec2(rect.width() - 2.0 * S3, 150.0));
            p.rect_filled(stage, R_CONTROL, with_alpha(SHELL, 0.85));
            let clip = ui.painter().with_clip_rect(stage);
            match style {
                Style::Rail => preview_rail(&clip, stage, &colors),
                Style::List => preview_list(&clip, stage, &colors),
            }
            let p = ui.painter();
            let ty = stage.bottom() + S3;
            p.text(pos2(rect.left() + S3, ty + 8.0), Align2::LEFT_CENTER, title, FontId::new(FS_CONTROL + 1.0, theme::strong()), STAR);
            // Escolhido: o círculo cheio com o visto, no canto (como um rádio).
            let rc = pos2(rect.right() - S3 - 8.0, ty + 8.0);
            p.circle_stroke(rc, 8.0, Stroke::new(1.0, mix(LINE_STRONG, STAR, on)));
            if on > 0.01 {
                p.circle_filled(rc, 8.0 * on, STAR);
                theme::paint_icon(p, rc, theme::icon::CHECK, (10.0 * on).max(1.0), ON_SKY);
            }
            let g = p.layout(sub.to_owned(), FontId::proportional(FS_LABEL), MUTED, rect.width() - 2.0 * S3);
            p.galley(pos2(rect.left() + S3, ty + 22.0), g, MUTED);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                pick = Some(style);
            }
        }
    });
    if let Some(s) = pick {
        st.set_config(dir, |c| c.style = s);
    }
    ui.add_space(S3);
    let c = st.config;
    row_with(ui, "O que mostra", "Só a linha do tempo ocupa menos tela; com as teclas, o teclado (ou o controle) acende junto.", false, |ui| {
        if let Some(i) = segmented(ui, "ov_layout", &["Só a linha do tempo", "Linha + teclas"], if c.layout == Pieces::TimelineOnly { 0 } else { 1 }) {
            st.set_config(dir, |c| c.layout = if i == 0 { Pieces::TimelineOnly } else { Pieces::Full });
        }
    });
    ui.add_space(S2);
    row_with(ui, "Teclado ou controle", "No automático, o overlay troca sozinho para o que você usou por último.", false, |ui| {
        let sel = match c.device {
            Device::Auto => 0,
            Device::Keyboard => 1,
            Device::Gamepad => 2,
        };
        if let Some(i) = segmented(ui, "ov_device", &["Automático", "Teclado", "Controle"], sel) {
            st.set_config(dir, |c| c.device = [Device::Auto, Device::Keyboard, Device::Gamepad][i]);
        }
    });
    ui.add_space(S2);
    row_with(ui, "Quanto tempo fica na tela", "Também dá para puxar a borda da linha do tempo no modo Ajustar.", true, |ui| {
        let mut s = c.timeline_secs;
        let r = ui.add(egui::Slider::new(&mut s, Config::SECS).step_by(0.5).suffix(" s").fixed_decimals(1));
        if r.changed() {
            st.set_config(dir, |c| c.timeline_secs = s);
        }
    });
    ui.add_space(S2);
    row_with(ui, "Opacidade", "Parado por alguns segundos, o overlay recua sozinho e volta no próximo comando.", true, |ui| {
        let mut pct = (c.opacity * 100.0).round();
        let r = ui.add(egui::Slider::new(&mut pct, 30.0..=100.0).suffix("%").step_by(5.0));
        if r.changed() {
            st.set_config(dir, |c| c.opacity = pct / 100.0);
        }
    });
    ui.add_space(S2);
    let mut words = c.words;
    if toggle_row(ui, &mut words, "Legenda", "No Trilho, o nome da última ação e de quem está em campo, embaixo do \"agora\".") {
        st.set_config(dir, |c| c.words = words);
    }
    ui.add_space(S2);
    let mut mouse = c.mouse;
    if toggle_row(ui, &mut mouse, "Mouse ao lado do teclado", "Com as teclas à vista: os cliques acendem no desenho do mouse.") {
        st.set_config(dir, |c| c.mouse = mouse);
    }
    let _ = cx;
}

fn preview_node(p: &egui::Painter, c: Pos2, r: f32, color: Color32, label: &str) {
    crate::backdrop::radial(p, c, Vec2::splat(r * 2.6), with_alpha(color, 0.16));
    p.circle_filled(c, r, mix(BASE, color, 0.3));
    p.circle_stroke(c, r, Stroke::new(1.0, mix(color, STAR, 0.35)));
    p.text(c, Align2::CENTER_CENTER, label, FontId::new(r * 0.62, theme::strong()), STAR);
}

/// Prévia do Trilho: o trilho na cor de quem estava em campo, nós no tempo e o "agora".
fn preview_rail(p: &egui::Painter, r: Rect, colors: &[Color32]) {
    let y = r.center().y + 14.0;
    let x0 = r.left() + 18.0;
    let x1 = r.right() - 54.0;
    let col = |k: usize| colors[k % colors.len()];
    // Trechos: primeiro quem começou, depois quem entrou.
    let cut = x0 + (x1 - x0) * 0.52;
    for (a, b, c) in [(x0, cut, col(0)), (cut, x1, col(1))] {
        let steps = ((b - a) / 6.0).ceil() as usize;
        for s in 0..steps {
            let xa = a + s as f32 * 6.0;
            let xb = (xa + 6.0).min(b);
            let edge = ((xa - x0) / 60.0).clamp(0.0, 1.0);
            p.line_segment([pos2(xa, y), pos2(xb, y)], Stroke::new(2.0, with_alpha(c, 0.9 * edge)));
        }
    }
    p.vline(x1, (y - 9.0)..=(y + 9.0), Stroke::new(2.0, STAR));
    p.text(pos2(x1 + 6.0, y), Align2::LEFT_CENTER, "agora", FontId::proportional(9.5), MUTED);
    let n = 13.0;
    for (fx, lvl, label, k) in [(0.12, 0, "Q", 0), (0.27, 0, "E", 0), (0.34, 1, "ESQ", 0), (0.72, 0, "E", 1), (0.86, 0, "R", 1)] {
        let x = x0 + (x1 - x0) * fx;
        let cy = y - 34.0 * lvl as f32;
        if lvl == 1 {
            p.line_segment([pos2(x, cy + n + 2.0), pos2(x, y - 2.0)], Stroke::new(1.0, with_alpha(col(k), 0.45)));
        }
        preview_node(p, pos2(x, cy), n, col(k), label);
    }
    // Quem entrou: o retrato maior, com o anel do elemento.
    let pc = pos2(cut, y);
    p.circle_filled(pc, 17.0, mix(BASE, col(1), 0.4));
    p.circle_stroke(pc, 17.0, Stroke::new(1.5, col(1)));
    p.text(pc, Align2::CENTER_CENTER, "2", FontId::new(12.0, theme::strong()), STAR);
}

/// Prévia da Lista: as últimas ações, a mais nova em cima e acesa.
fn preview_list(p: &egui::Painter, r: Rect, colors: &[Color32]) {
    let col = |k: usize| colors[k % colors.len()];
    let rows = [("Libertação", "R", 0, ""), ("Habilidade", "E", 0, "0,8 s"), ("Ataque", "ESQ", 0, "×4"), ("entrou", "2", 1, ""), ("Esquiva", "Shift", 1, "")];
    let row_h = 28.0;
    let top = r.top() + 10.0;
    for (i, (label, key, k, extra)) in rows.iter().enumerate() {
        let a = 1.0 - i as f32 * 0.17;
        let cy = top + row_h * (i as f32 + 0.5);
        let c = col(*k);
        let nc = pos2(r.left() + 26.0, cy);
        if *label == "entrou" {
            p.circle_filled(nc, 11.0, with_alpha(mix(BASE, c, 0.4), a));
            p.circle_stroke(nc, 11.0, Stroke::new(1.5, with_alpha(c, a)));
            p.text(pos2(nc.x + 20.0, cy), Align2::LEFT_CENTER, "Entrou em campo", FontId::new(12.0, theme::strong()), with_alpha(mix(c, STAR, 0.35), a));
            continue;
        }
        p.circle_filled(nc, 10.0, with_alpha(mix(BASE, c, 0.3), a));
        p.circle_stroke(nc, 10.0, Stroke::new(1.0, with_alpha(mix(c, STAR, 0.35), a)));
        p.text(pos2(nc.x + 20.0, cy), Align2::LEFT_CENTER, *label, FontId::new(12.0, if i == 0 { theme::strong() } else { egui::FontFamily::Proportional }), with_alpha(if i == 0 { STAR } else { TEXT }, a));
        if !extra.is_empty() {
            p.text(pos2(nc.x + 104.0, cy), Align2::LEFT_CENTER, *extra, FontId::proportional(11.0), with_alpha(MUTED, a));
        }
        keycap(p, pos2(r.right() - 34.0, cy), key, 9.0, with_alpha(CONTROL, a), with_alpha(STAR, a));
    }
}
