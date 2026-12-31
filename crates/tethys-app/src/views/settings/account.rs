//! Conta e pasta: o que é seu e onde fica guardado. A conta sai e entra por um arquivo
//! ([`crate::account_io`]); a pasta mostra quanto ocupa ([`super::disk`]) e pode ser trocada.

use super::super::*;
#[cfg(not(target_arch = "wasm32"))]
use super::disk;
use super::sources::{pulls, Past};
#[cfg(not(target_arch = "wasm32"))]
use crate::app::Action;
use crate::app::Ctx;
use egui::{vec2, Align, Layout};
use std::path::Path;

pub struct State {
    /// Pasta digitada (só no desktop; na web não há pasta).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dir_edit: String,
    /// Exportar/importar a conta.
    pub io: crate::account_io::AccountIo,
    past: Past,
    /// Quanto a pasta ocupa, medido fora da tela.
    #[cfg(not(target_arch = "wasm32"))]
    disk: disk::Gauge,
}

impl State {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir_edit: dir.display().to_string(),
            io: Default::default(),
            past: None,
            #[cfg(not(target_arch = "wasm32"))]
            disk: Default::default(),
        }
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State) {
    section_title(ui, "Conta e pasta", "O que é seu e onde tudo fica guardado.");
    account_panel(ui, cx, st);
    ui.add_space(S4);
    folder_panel(ui, cx, st);
}

fn panel(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::title(title, FS_PANEL_TITLE));
        ui.add_space(S1);
        add(ui);
    });
}

/// Painel "Sua conta": o que há nela, exportar num arquivo e importar de volta (outro computador ou
/// navegador).
fn account_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State) {
    use crate::account_io::Outcome;
    panel(ui, "Sua conta", |ui| {
        ui.add(egui::Label::new(RichText::new("O que você marcou, montou e importou, com os seus times e builds. Exporte para guardar uma cópia ou levar a outro computador ou navegador.").color(MUTED)).wrap());
        ui.add_space(S3);
        let roster = crate::roster::get(ui.ctx(), cx.store, cx.entered);
        let pulls = pulls(cx, &mut st.past, st.io.busy).total;
        let many = |n: usize, one: &'static str, many: &'static str| (if n == 1 { one } else { many }, fmt_thousands(n as u64));
        let items = [
            many(pulls as usize, "convocação", "convocações"),
            many(roster.owned.len(), "Resonator seu", "Resonators seus"),
            many(cx.favorites.len(), "favorito", "favoritos"),
            many(cx.farm.values().filter(|p| p.tracked).count(), "plano de farm", "planos de farm"),
        ];
        let cols = if ui.available_width() >= 420.0 { 4 } else { 2 };
        let cw = (ui.available_width() / cols as f32).floor();
        for row in items.chunks(cols) {
            // Pelo topo: centralizado, cada leitura de duas linhas descia um pouco mais que a anterior.
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (label, value) in row {
                    readout(ui, label, value, cw);
                }
            });
        }
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            let io = &mut st.io;
            if pill(ui, "Exportar conta…", Btn::Ghost, !io.busy).clicked() {
                io.export(Path::new(&cx.store.data_dir));
            }
            if pill(ui, "Importar conta…", Btn::Ghost, !io.busy).clicked() {
                io.import(Path::new(&cx.store.data_dir), ui.ctx());
            }
            if io.busy {
                ui.add(egui::Spinner::new().size(14.0).color(STAR));
            }
        });
        ui.add_space(S2);
        let backup_where = if cfg!(target_arch = "wasm32") { "neste navegador" } else { "em backups/" };
        let (color, text) = match &st.io.last {
            Some(Outcome::Exported(dest)) => (CALM, format!("Conta exportada em {dest}.")),
            Some(Outcome::Imported(r)) => (CALM, format!("Conta importada: {} e {}. A anterior ficou guardada {backup_where}.", plural(r.prefs, "preferência", "preferências"), plural(r.pulls, "convocação", "convocações"))),
            Some(Outcome::Failed(e)) => (LAMENT, format!("Não deu certo: {e}")),
            _ => (FAINT, format!("Importar troca a conta atual pela do arquivo; a atual fica guardada {backup_where} antes.")),
        };
        ui.add(egui::Label::new(RichText::new(text).color(color).size(FS_LABEL)).wrap());
    });
}

/// Na web não há pasta: os bancos ficam no armazenamento do navegador.
#[cfg(target_arch = "wasm32")]
fn folder_panel(ui: &mut egui::Ui, _cx: &mut Ctx, _st: &mut State) {
    panel(ui, "Dados neste navegador", |ui| {
        ui.add(egui::Label::new(RichText::new("A biblioteca e as suas preferências ficam guardadas só neste navegador e voltam quando você abre a página de novo.").color(MUTED)).wrap());
        ui.add_space(S2);
        ui.add(egui::Label::new(RichText::new("Limpar os dados do site apaga tudo: a biblioteca volta com um sync, mas a sua conta só volta de um arquivo exportado.").color(TEXT)).wrap());
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn folder_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State) {
    let synced = cx.store.library.as_ref().map_or(0, |l| l.meta.synced_at_unix);
    st.disk.refresh(ui.ctx(), &cx.store.data_dir, (cx.entered, synced, st.io.busy));
    panel(ui, "Pasta do app", |ui| {
        ui.add(egui::Label::new(RichText::new("Outra pasta usa a biblioteca e a conta que estiverem nela.").color(MUTED)).wrap());
        ui.add_space(S3);
        disk::show(ui, &st.disk);
        ui.add_space(S3);
        // O botão entra primeiro, e o campo fica com o que sobra (nunca passa da borda).
        let open = |ui: &mut egui::Ui, cx: &mut Ctx| {
            if pill_small(ui, "Abrir no Explorer", Btn::Ghost, true).clicked() {
                cx.actions.push(Action::OpenFolder(cx.store.data_dir.clone()));
            }
        };
        let field = |ui: &mut egui::Ui, text: &mut String| {
            ui.add(egui::TextEdit::singleline(text).desired_width(ui.available_width()).margin(egui::Margin::symmetric(S2 as i8, 6)).font(egui::TextStyle::Monospace));
        };
        if ui.available_width() >= 420.0 {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = S2;
                    open(ui, cx);
                    field(ui, &mut st.dir_edit);
                });
            });
        } else {
            field(ui, &mut st.dir_edit);
            ui.add_space(S1);
            open(ui, cx);
        }
        let typed = st.dir_edit.trim().to_owned();
        if !typed.is_empty() && *typed != cx.store.data_dir {
            ui.add_space(S1);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(S2, S2);
                if pill_small(ui, "Usar esta pasta", Btn::Primary, !cx.sync.running).clicked() {
                    cx.actions.push(Action::SetDataDir(typed.into()));
                }
                if pill_small(ui, "Cancelar", Btn::Ghost, true).clicked() {
                    st.dir_edit = cx.store.data_dir.display().to_string();
                }
            });
        }
    });
}

fn readout(ui: &mut egui::Ui, label: &str, value: &str, w: f32) {
    ui.allocate_ui_with_layout(vec2(w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.y = 2.0;
        // Sem quebra dentro do número.
        ui.add(egui::Label::new(RichText::new(value).family(theme::display()).size(FS_READOUT).color(STAR)).extend());
        ui.add(egui::Label::new(theme::label(label)).extend());
    });
}
