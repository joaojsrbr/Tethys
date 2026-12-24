//! Fontes de dados, na ordem do que importa: o estado do arquivo (com o sync), o que mudou, a sua
//! conta, a pasta do app e, por último, de onde cada coisa vem (detalhe técnico recolhido).

use super::*;
use crate::app::{Action, Ctx, View};
use egui::{vec2, Align, Layout};
#[cfg_attr(target_arch = "wasm32", allow(unused_imports))]
use std::path::{Path, PathBuf};
use tethys_sync::model::SyncSummary;

pub struct SourcesState {
    /// Pasta digitada (só no desktop; na web não há pasta).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dir_edit: String,
    /// Exportar/importar a conta.
    pub account: crate::account_io::AccountIo,
}

impl SourcesState {
    pub fn new(dir: &Path) -> Self {
        Self { dir_edit: dir.display().to_string(), account: Default::default() }
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let m = side(ui);
        egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: S5 as i8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            page_header(ui, "Fontes de dados", "O que o TETHYS mostra vem daqui: ele busca nas fontes, guarda na pasta do app e reaproveita o que já baixou.", |ui| {
                if pill_small(ui, "Escolher as fontes", Btn::Ghost, true).clicked() {
                    cx.actions.push(Action::Go(View::Settings));
                }
            });
            ui.add_space(S4);
            archive_panel(ui, cx);
            ui.add_space(S3);
            // Conta e pasta lado a lado quando cabem, com a mesma altura.
            let w = ui.available_width();
            if w >= 900.0 {
                let half = ((w - S3) / 2.0).floor();
                let h_id = egui::Id::unique("sources_pair_h");
                let min_h: f32 = ui.ctx().data(|d| d.get_temp(h_id)).unwrap_or(0.0);
                let mut tallest: f32 = 0.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = S3;
                    for i in 0..2 {
                        ui.allocate_ui_with_layout(vec2(half, 0.0), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(half);
                            let h = if i == 0 { account_panel(ui, cx, st, min_h) } else { folder_panel(ui, cx, st, min_h) };
                            tallest = tallest.max(h);
                        });
                    }
                });
                if (tallest - min_h).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(h_id, tallest));
                    ui.ctx().request_repaint();
                }
            } else {
                account_panel(ui, cx, st, 0.0);
                ui.add_space(S3);
                folder_panel(ui, cx, st, 0.0);
            }
            ui.add_space(S3);
            origins_panel(ui, cx);
        });
    });
}

/// Um painel de título e conteúdo; devolve a altura que o conteúdo pediu.
fn panel(ui: &mut egui::Ui, title: &str, min_h: f32, add: impl FnOnce(&mut egui::Ui)) -> f32 {
    let mut used = 0.0;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        // Antes do conteúdo: `set_min_height` conta do cursor para baixo.
        ui.set_min_height(min_h);
        let top = ui.cursor().top();
        ui.label(theme::title(title, FS_PANEL_TITLE));
        ui.add_space(S2);
        add(ui);
        used = ui.cursor().top() - ui.spacing().item_spacing.y - top;
    });
    used
}

// ---------------------------------------------------------------------------
// Estado do arquivo e sync
// ---------------------------------------------------------------------------

fn archive_panel(ui: &mut egui::Ui, cx: &mut Ctx) {
    let last = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let s = cx.sync;
        let (title, sub) = match (s.running, last) {
            (true, _) => ("Sincronizando".to_owned(), "Dá para seguir usando o app: as telas se atualizam quando terminar.".to_owned()),
            (false, Some(sum)) => (format!("Atualizado {}", ago(sum.synced_at_unix)), format!("A última sincronização levou {}.", seconds(sum.duration_ms))),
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
        } else if let Some(err) = &s.last_error {
            ui.add_space(S2);
            ui.add(egui::Label::new(RichText::new(format!("A última tentativa falhou: {err}")).color(LAMENT)).wrap());
        }
        if let Some(err) = &cx.store.error {
            ui.add_space(S2);
            ui.add(egui::Label::new(RichText::new(format!("Não foi possível ler a biblioteca: {err}")).color(LAMENT)).wrap());
        }
        let Some(sum) = last else { return };
        ui.add_space(S4);
        let lib = cx.store.library.as_ref();
        let items = [
            ("Resonators", fmt_thousands(sum.resonators as u64)),
            ("Armas", fmt_thousands(lib.map_or(sum.weapons, |l| l.weapons.len()) as u64)),
            ("Echoes", fmt_thousands(lib.map_or(sum.echoes, |l| l.echoes.len()) as u64)),
            ("Inimigos", fmt_thousands(lib.map_or(sum.monsters, |l| l.monsters.len()) as u64)),
            ("Imagens", fmt_thousands(sum.assets_total as u64)),
            ("No disco", human_bytes(cx.store.assets_bytes())),
        ];
        let cols = if theme::compact(ui.ctx()) { 3 } else { items.len() };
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
        changes(ui, sum);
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

/// O que a última sincronização trouxe e tirou (nomes de Resonators).
fn changes(ui: &mut egui::Ui, sum: &SyncSummary) {
    ui.add_space(S3);
    if sum.added.is_empty() && sum.removed.is_empty() {
        ui.label(RichText::new("Nenhum Resonator novo desde a sincronização anterior.").color(MUTED).size(FS_LABEL));
        return;
    }
    for (names, one, many, color) in [(&sum.added, "Resonator novo", "Resonators novos", CALM), (&sum.removed, "Resonator saiu da fonte", "Resonators saíram da fonte", LAMENT)] {
        if names.is_empty() {
            continue;
        }
        ui.label(RichText::new(plural(names.len(), one, many)).color(color).size(FS_CONTROL));
        columns(ui, names, |ui, n| {
            ui.add(egui::Label::new(RichText::new(n).color(TEXT)).truncate());
        });
        ui.add_space(S2);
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
        ui.add(egui::Label::new(theme::label(label)).extend());
        ui.add(egui::Label::new(RichText::new(value).monospace().size(FS_READOUT).color(STAR)).extend());
    });
}

// ---------------------------------------------------------------------------
// Conta e pasta
// ---------------------------------------------------------------------------

/// Painel "Sua conta": exportar num arquivo e importar de volta (outro computador ou navegador).
fn account_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, min_h: f32) -> f32 {
    use crate::account_io::Outcome;
    panel(ui, "Sua conta", min_h, |ui| {
        ui.add(egui::Label::new(RichText::new("Favoritos, planos de farm, times, builds, o que você já tem e o histórico de convocações. Exporte para guardar uma cópia ou levar a outro computador ou navegador.").color(MUTED)).wrap());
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
    })
}

/// Na web não há pasta: os bancos ficam no armazenamento do navegador.
#[cfg(target_arch = "wasm32")]
fn folder_panel(ui: &mut egui::Ui, _cx: &mut Ctx, _st: &mut SourcesState, min_h: f32) -> f32 {
    panel(ui, "Dados neste navegador", min_h, |ui| {
        ui.add(egui::Label::new(RichText::new("A biblioteca e as suas preferências ficam guardadas só neste navegador e voltam quando você abre a página de novo. Limpar os dados do site apaga tudo: a biblioteca volta com um sync, mas a sua conta só volta de um arquivo exportado.").color(MUTED)).wrap());
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn folder_panel(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, min_h: f32) -> f32 {
    panel(ui, "Pasta do app", min_h, |ui| {
        ui.add(egui::Label::new(RichText::new("Aqui ficam a biblioteca com as imagens, a sua conta e as cópias dela. Outra pasta usa a biblioteca e a conta que estiverem nela.").color(MUTED)).wrap());
        ui.add_space(S3);
        ui.add(egui::TextEdit::singleline(&mut st.dir_edit).desired_width(ui.available_width() - 2.0 * S2).margin(egui::Margin::symmetric(S2 as i8, 6)).font(egui::TextStyle::Monospace));
        ui.add_space(S2);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(S2, S2);
            if pill(ui, "Abrir no Explorer", Btn::Ghost, true).clicked() {
                cx.actions.push(Action::OpenFolder(cx.store.data_dir.clone()));
            }
            let typed = st.dir_edit.trim();
            let changed = !typed.is_empty() && *typed != cx.store.data_dir;
            if changed {
                if pill(ui, "Usar esta pasta", Btn::Primary, !cx.sync.running).clicked() {
                    cx.actions.push(Action::SetDataDir(PathBuf::from(typed)));
                }
                if pill(ui, "Cancelar", Btn::Ghost, true).clicked() {
                    st.dir_edit = cx.store.data_dir.display().to_string();
                }
            }
        });
    })
}

// ---------------------------------------------------------------------------
// De onde vem
// ---------------------------------------------------------------------------

fn origins_panel(ui: &mut egui::Ui, cx: &mut Ctx) {
    panel(ui, "De onde vem cada coisa", 0.0, |ui| {
        let Some(lib) = &cx.store.library else {
            ui.label(RichText::new("Nenhuma fonte sincronizada ainda.").color(MUTED));
            return;
        };
        for s in &lib.meta.sources {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::title(&s.name, FS_BODY));
                ui.label(RichText::new(&s.base_url).monospace().size(FS_LABEL).color(FAINT));
            });
            // Endpoints são detalhe técnico: ficam recolhidos (divulgação progressiva).
            if !s.endpoints.is_empty() {
                fold_panel(ui, &format!("src_endpoints_{}", s.id), &format!("Detalhes técnicos · {}", plural(s.endpoints.len(), "endereço consultado", "endereços consultados")), MUTED, |ui| {
                    for e in &s.endpoints {
                        ui.add(egui::Label::new(RichText::new(format!("GET {e}")).monospace().color(MUTED).size(FS_LABEL)).wrap());
                    }
                });
            }
            ui.add_space(S2);
        }
        ui.label(RichText::new(format!("Idiomas guardados: {}", lib.meta.langs.join(", "))).color(FAINT).size(FS_LABEL));
    });
}
