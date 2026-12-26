//! Fontes de dados, na ordem das perguntas: está em dia? (`archive_panel`, com o sync), de onde vem
//! cada coisa?, e onde fica o que é seu? (a conta e a pasta do app). As fontes vêm agrupadas por
//! quando chegam: na sincronização (`origins`, com o interruptor), em outra hora ou já dentro do
//! app (`others`). Toda fonte de `docs/DATA_SOURCES.md` tem uma linha aqui.

#[cfg(not(target_arch = "wasm32"))]
mod disk;
mod origins;
mod others;
mod row;

use super::*;
use crate::app::{Action, Ctx};
use egui::{vec2, Align, Layout};
#[cfg_attr(target_arch = "wasm32", allow(unused_imports))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tethys_sync::model::SyncSummary;
use tethys_sync::SourceSet;

pub use origins::changed;

pub struct SourcesState {
    /// Pasta digitada (só no desktop; na web não há pasta).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dir_edit: String,
    /// Exportar/importar a conta.
    pub account: crate::account_io::AccountIo,
    /// O que cada fonte trouxe, contado uma vez por biblioteca.
    brought: Option<((usize, u64), Arc<origins::Brought>)>,
    /// A agenda de banners pronta para a amostra, e o histórico de convocações resumido.
    days: others::Days,
    pulls: others::Past,
    /// Quanto a pasta ocupa, medido fora da tela.
    #[cfg(not(target_arch = "wasm32"))]
    disk: disk::Gauge,
}

impl SourcesState {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir_edit: dir.display().to_string(),
            account: Default::default(),
            brought: None,
            days: None,
            pulls: None,
            #[cfg(not(target_arch = "wasm32"))]
            disk: Default::default(),
        }
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, set: &mut SourceSet) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        page_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            page_header(ui, "Fontes de dados", "O que o TETHYS mostra vem daqui. Ele busca, guarda e reaproveita o que já baixou.", |_| {});
            ui.add_space(S4);
            archive_panel(ui, cx, set);
            ui.add_space(S5);
            section_title(ui, "Na sincronização", "Ligar ou desligar uma fonte vale na próxima sincronização.");
            origins::show(ui, cx, st, set);
            ui.add_space(S5);
            section_title(ui, "Fora da sincronização", "O app busca em outra hora: sozinho, ou quando você pede.");
            others::live(ui, cx, st);
            ui.add_space(S5);
            section_title(ui, "Já vem no app", "Só muda com uma versão nova do TETHYS.");
            others::built_in(ui, cx);
            ui.add_space(S5);
            section_title(ui, "O que é seu", "A sua conta e o lugar onde tudo fica guardado.");
            // Os dois painéis leem o mesmo estado: um de cada vez.
            let both = std::cell::RefCell::new((&mut *cx, &mut *st));
            two_cols(
                ui,
                "sources_yours",
                // Na web não há pasta nem medida do disco: o segundo painel é só um aviso.
                if cfg!(target_arch = "wasm32") { 0.66 } else { 0.5 },
                |ui, extra| {
                    let (cx, st) = &mut *both.borrow_mut();
                    account_panel(ui, cx, st, extra);
                },
                |ui, extra| {
                    let (cx, st) = &mut *both.borrow_mut();
                    folder_panel(ui, cx, st, extra);
                },
            );
        });
    });
}

/// Um painel de título e conteúdo; `extra` é o que falta para empatar com o do lado (`two_cols`).
fn panel(ui: &mut egui::Ui, title: &str, extra: f32, add: impl FnOnce(&mut egui::Ui)) {
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::title(title, FS_PANEL_TITLE));
        ui.add_space(S1);
        add(ui);
        if extra > 0.0 {
            ui.add_space(extra);
        }
    });
}

// ---------------------------------------------------------------------------
// Estado do arquivo e sync
// ---------------------------------------------------------------------------

fn archive_panel(ui: &mut egui::Ui, cx: &mut Ctx, set: &mut SourceSet) {
    let last = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let s = cx.sync;
        let (title, sub) = match (s.running, last) {
            (true, _) => ("Sincronizando".to_owned(), "Dá para seguir usando o app: as telas se atualizam quando terminar.".to_owned()),
            (false, Some(sum)) => {
                let news = if sum.added.is_empty() { " e não trouxe Resonator novo" } else { "" };
                (format!("Atualizado {}", ago(sum.synced_at_unix)), format!("A última sincronização levou {}{news}.", seconds(sum.duration_ms)))
            }
            (false, None) => ("Nunca sincronizado".to_owned(), "Sincronize para baixar os dados e as imagens das fontes para esta pasta.".to_owned()),
        };
        let mut sync = false;
        page_line(ui, &title, &sub, |ui| {
            if pill(ui, &with_icon(theme::icon::REFRESH, if s.running { "Sincronizando…" } else { "Sincronizar agora" }), Btn::Primary, !s.running).clicked() {
                sync = true;
            }
        });
        if sync {
            cx.actions.push(Action::Sync { force_assets: false });
        }
        if s.running {
            ui.add_space(S2);
            progress(ui, cx);
        } else {
            if changed(cx, set) {
                ui.add_space(S2);
                ui.add(egui::Label::new(RichText::new("Há fonte para entrar ou sair. Sincronize para valer.").color(SIGNAL)).wrap());
            }
            if let Some(err) = &s.last_error {
                ui.add_space(S2);
                ui.add(egui::Label::new(RichText::new(format!("A última tentativa falhou: {err}")).color(LAMENT)).wrap());
            }
        }
        if let Some(err) = &cx.store.error {
            ui.add_space(S2);
            ui.add(egui::Label::new(RichText::new(format!("Não foi possível ler a biblioteca: {err}")).color(LAMENT)).wrap());
        }
        let Some(sum) = last else { return };
        changes(ui, cx, sum);
        details(ui, cx, sum);
    });
}

/// Título e apoio à esquerda, ação à direita (embaixo, no celular).
fn page_line(ui: &mut egui::Ui, title: &str, sub: &str, action: impl FnOnce(&mut egui::Ui)) {
    let head = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(theme::title(title, FS_READOUT));
        ui.add(egui::Label::new(RichText::new(sub).color(MUTED)).wrap());
    };
    if theme::compact(ui.ctx()) {
        ui.vertical(head);
        ui.add_space(S2);
        action(ui);
        return;
    }
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action(ui);
            ui.add_space(S3);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.set_width(ui.available_width());
                head(ui);
            });
        });
    });
}

fn progress(ui: &mut egui::Ui, cx: &Ctx) {
    let s = cx.sync;
    ui.ctx().request_repaint();
    match s.stage {
        Some(tethys_sync::Stage::Assets) if s.total > 0 => {
            ui.add(egui::ProgressBar::new(s.done as f32 / s.total as f32).desired_height(4.0).fill(SKY));
            let mut line = format!("{} de {} imagens · {} baixadas · {} reaproveitadas", fmt_thousands(s.done as u64), fmt_thousands(s.total as u64), fmt_thousands(s.downloaded as u64), fmt_thousands(s.reused as u64));
            if s.failed > 0 {
                line += &format!(" · {}", plural(s.failed, "falha", "falhas"));
            }
            ui.add(egui::Label::new(RichText::new(line).color(MUTED)).wrap());
        }
        stage => {
            let msg = if matches!(stage, Some(tethys_sync::Stage::Writing)) {
                "Gravando a biblioteca…".to_owned()
            } else if s.fetched_files > 0 {
                format!("Consultando {} · {}", s.source.as_deref().unwrap_or("as fontes"), plural(s.fetched_files, "documento recebido", "documentos recebidos"))
            } else {
                "Conectando às fontes…".to_owned()
            };
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0).color(STAR));
                ui.label(RichText::new(msg).color(MUTED));
            });
        }
    }
}

/// Quem a última sincronização trouxe (com o rosto, para abrir a ficha) e quem saiu da fonte.
fn changes(ui: &mut egui::Ui, cx: &mut Ctx, sum: &SyncSummary) {
    if !sum.added.is_empty() {
        ui.add_space(S3);
        ui.label(RichText::new(plural(sum.added.len(), "Resonator novo", "Resonators novos")).color(CALM).size(FS_CONTROL));
        ui.add_space(S1);
        origins::arrivals(ui, cx, &sum.added);
    }
    if !sum.removed.is_empty() {
        ui.add_space(S3);
        ui.label(RichText::new(plural(sum.removed.len(), "Resonator saiu da fonte", "Resonators saíram da fonte")).color(LAMENT).size(FS_CONTROL));
        columns(ui, &sum.removed, |ui, n| {
            ui.add(egui::Label::new(RichText::new(n).color(TEXT)).truncate());
        });
    }
}

/// Lista em colunas da mesma largura, na ordem de leitura.
fn columns(ui: &mut egui::Ui, items: &[String], mut add: impl FnMut(&mut egui::Ui, &str)) {
    let w = ui.available_width();
    let cols = ((w / 220.0) as usize).max(1);
    let cw = ((w - S3 * (cols as f32 - 1.0)) / cols as f32).floor();
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            for it in row {
                ui.allocate_ui_with_layout(vec2(cw, 20.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_width(cw);
                    add(ui, it);
                });
            }
        });
    }
}

/// O que quase ninguém precisa ver: reaproveitamento, falhas e baixar tudo de novo.
fn details(ui: &mut egui::Ui, cx: &mut Ctx, sum: &SyncSummary) {
    ui.add_space(S2);
    if !sum.assets_failed.is_empty() {
        let head = format!("{}: tenta de novo no próximo sync", plural(sum.assets_failed.len(), "imagem não baixou", "imagens não baixaram"));
        fold_panel(ui, "src_failed", &head, LAMENT, |ui| {
            columns(ui, &sum.assets_failed, asset_name);
        });
    }
    if !sum.details_failed.is_empty() {
        let head = format!("{}: tenta de novo no próximo sync", plural(sum.details_failed.len(), "consulta não respondeu", "consultas não responderam"));
        fold_panel(ui, "src_details_failed", &head, LAMENT, |ui| {
            for l in &sum.details_failed {
                ui.add(egui::Label::new(RichText::new(l).color(MUTED).size(FS_LABEL)).wrap());
            }
        });
    }
    fold_panel(ui, "src_details", "Detalhes da sincronização", MUTED, |ui| {
        ui.label(RichText::new(format!("{} e {} do que já estava na pasta.", plural(sum.assets_downloaded, "imagem baixada", "imagens baixadas"), plural(sum.assets_reused, "reaproveitada", "reaproveitadas"))).color(MUTED));
        // A fonte não tem essas imagens (404): não é erro do app nem da rede.
        if !sum.assets_missing.is_empty() {
            ui.add_space(S2);
            ui.label(RichText::new(plural(sum.assets_missing.len(), "imagem não existe na fonte", "imagens não existem na fonte")).color(TEXT));
            ui.label(RichText::new("O servidor da fonte responde que elas não existem. Ficam sem imagem e são pedidas de novo a cada sincronização.").color(FAINT).size(FS_LABEL));
            columns(ui, &sum.assets_missing, asset_name);
        }
        ui.add_space(S3);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S3, S2);
            if pill_small(ui, "Baixar todas as imagens de novo", Btn::Ghost, !cx.sync.running).clicked() {
                cx.actions.push(Action::Sync { force_assets: true });
            }
            ui.label(RichText::new(format!("Só para imagem estragada: baixa outra vez {}.", human_bytes(cx.store.assets_bytes()))).color(FAINT).size(FS_LABEL));
        });
    });
}

fn asset_name(ui: &mut egui::Ui, path: &str) {
    let r = ui.add(egui::Label::new(RichText::new(path.rsplit('/').next().unwrap_or(path)).monospace().color(MUTED).size(FS_LABEL)).truncate());
    action_tip(r, path, None);
}

fn fold_panel(ui: &mut egui::Ui, id: &str, head: &str, color: Color32, add: impl FnOnce(&mut egui::Ui)) {
    // A seta é a mesma dos cartões recolhíveis (o triângulo cheio do egui destoava).
    egui::CollapsingHeader::new(RichText::new(head).color(color).size(FS_LABEL))
        .id_salt(id)
        .icon(move |ui, openness, resp| chevron(ui.painter(), resp.rect.center(), openness, if resp.hovered() { STAR } else { color }))
        .show(ui, add);
}

fn seconds(ms: u64) -> String {
    let s = ms as f64 / 1000.0;
    if s < 60.0 {
        format!("{s:.1} s").replace('.', ",")
    } else {
        format!("{} min {} s", s as u64 / 60, s as u64 % 60)
    }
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

// ---------------------------------------------------------------------------
// Conta e pasta
// ---------------------------------------------------------------------------

/// Painel "Sua conta": o que há nela, exportar num arquivo e importar de volta (outro computador ou
/// navegador).
fn account_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, extra: f32) {
    use crate::account_io::Outcome;
    panel(ui, "Sua conta", extra, |ui| {
        ui.add(egui::Label::new(RichText::new("O que você marcou, montou e importou, com os seus times e builds. Exporte para guardar uma cópia ou levar a outro computador ou navegador.").color(MUTED)).wrap());
        ui.add_space(S3);
        let roster = crate::roster::get(ui.ctx(), cx.store, cx.entered);
        let pulls = others::pulls(cx, st).total;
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
            let io = &mut st.account;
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
        let (color, text) = match &st.account.last {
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
fn folder_panel(ui: &mut egui::Ui, _cx: &mut Ctx, _st: &mut SourcesState, extra: f32) {
    panel(ui, "Dados neste navegador", extra, |ui| {
        ui.add(egui::Label::new(RichText::new("A biblioteca e as suas preferências ficam guardadas só neste navegador e voltam quando você abre a página de novo.").color(MUTED)).wrap());
        ui.add_space(S2);
        ui.add(egui::Label::new(RichText::new("Limpar os dados do site apaga tudo: a biblioteca volta com um sync, mas a sua conta só volta de um arquivo exportado.").color(TEXT)).wrap());
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn folder_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, extra: f32) {
    let synced = cx.store.library.as_ref().map_or(0, |l| l.meta.synced_at_unix);
    st.disk.refresh(ui.ctx(), &cx.store.data_dir, (cx.entered, synced, st.account.busy));
    panel(ui, "Pasta do app", extra, |ui| {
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
                    cx.actions.push(Action::SetDataDir(PathBuf::from(typed)));
                }
                if pill_small(ui, "Cancelar", Btn::Ghost, true).clicked() {
                    st.dir_edit = cx.store.data_dir.display().to_string();
                }
            });
        }
    });
}
