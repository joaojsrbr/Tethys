//! Fontes de dados: pasta do app, motor de sincronização, cache de assets e novidades.

use super::*;
use crate::app::{Action, Ctx};
#[cfg_attr(target_arch = "wasm32", allow(unused_imports))]
use std::path::{Path, PathBuf};

pub struct SourcesState {
    /// Pasta digitada (só no desktop; na web não há pasta).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    dir_edit: String,
    force_assets: bool,
}

impl SourcesState {
    pub fn new(dir: &Path) -> Self {
        Self { dir_edit: dir.display().to_string(), force_assets: false }
    }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(S5 as i8).show(ui, |ui| {
            ui.label(theme::title("Fontes de dados", FS_PAGE));
            ui.label(RichText::new("Tudo o que o TETHYS mostra vem daqui: o motor busca nas fontes, guarda dados e assets na pasta do app e reaproveita o que já foi baixado.").color(MUTED));
            ui.add_space(S4);

            // Na web não há pasta: os bancos ficam no armazenamento do navegador.
            #[cfg(target_arch = "wasm32")]
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::title("Dados neste navegador", FS_PANEL_TITLE));
                ui.add_space(S2);
                ui.label(RichText::new("A biblioteca e as suas preferências ficam guardadas só neste navegador e voltam quando você abre a página de novo. Limpar os dados do site apaga tudo, e basta sincronizar outra vez.").color(MUTED));
                if let Some(err) = &cx.store.error {
                    ui.label(RichText::new(format!("Não foi possível ler a biblioteca guardada: {err}")).color(LAMENT));
                }
                ui.label(RichText::new("tethys.db (dados + imagens) · conta.db").color(FAINT).size(FS_LABEL).monospace());
            });
            // Pasta do app
            #[cfg(not(target_arch = "wasm32"))]
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::title("Pasta do app", FS_PANEL_TITLE));
                ui.add_space(S2);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.dir_edit).desired_width(ui.available_width() - 220.0).font(egui::TextStyle::Monospace));
                    let changed = *st.dir_edit.trim() != cx.store.data_dir;
                    if ui.add_enabled(changed && !cx.sync.running, egui::Button::new("Usar esta pasta")).clicked() {
                        cx.actions.push(Action::SetDataDir(PathBuf::from(st.dir_edit.trim())));
                    }
                    if ui.button("Abrir no Explorer").clicked() {
                        cx.actions.push(Action::OpenFolder(cx.store.data_dir.clone()));
                    }
                });
                if let Some(err) = &cx.store.error {
                    ui.label(RichText::new(format!("Não foi possível ler a biblioteca desta pasta: {err}")).color(LAMENT));
                }
                ui.label(RichText::new("tethys.db (dados + imagens) · raw/").color(FAINT).size(FS_LABEL).monospace());
            });
            ui.add_space(S3);

            // Sincronização
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::title("Sincronização", FS_PANEL_TITLE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(RichText::new("⟳ Sincronizar agora").color(ON_SKY)).fill(SKY);
                        if ui.add_enabled(!cx.sync.running, btn).clicked() {
                            cx.actions.push(Action::Sync { force_assets: st.force_assets });
                        }
                        ui.checkbox(&mut st.force_assets, "Baixar todos os assets de novo");
                    });
                });
                ui.add_space(S2);
                let s = cx.sync;
                if s.running {
                    ui.ctx().request_repaint();
                    match s.stage {
                        Some(tethys_sync::Stage::Assets) if s.total > 0 => {
                            let frac = s.done as f32 / s.total as f32;
                            ui.add(egui::ProgressBar::new(frac).desired_height(4.0).fill(SKY));
                            ui.label(RichText::new(format!("{} de {} assets · {} baixados · {} reaproveitados · {} falhas", s.done, s.total, s.downloaded, s.reused, s.failed)).monospace().color(MUTED));
                        }
                        Some(tethys_sync::Stage::Writing) => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0).color(STAR));
                                ui.label(RichText::new("Gravando biblioteca em tethys.db…").monospace().color(MUTED));
                            });
                        }
                        _ => {
                            let msg = if s.fetched_files > 0 {
                                format!("Consultando {} · {} documentos recebidos…", s.source.as_deref().unwrap_or("fontes"), s.fetched_files)
                            } else {
                                "Conectando às fontes de dados…".to_string()
                            };
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0).color(STAR));
                                ui.label(RichText::new(msg).monospace().color(MUTED));
                            });
                        }
                    }
                } else if let Some(err) = &s.last_error {
                    ui.label(RichText::new(format!("A última sincronização falhou: {err}")).color(LAMENT));
                }
                match cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()) {
                    Some(sum) => {
                        ui.add_space(S2);
                        ui.horizontal(|ui| {
                            readout(ui, "Resonators", sum.resonators.to_string());
                            readout(ui, "Assets", sum.assets_total.to_string());
                            readout(ui, "Baixados", sum.assets_downloaded.to_string());
                            readout(ui, "Reaproveitados", sum.assets_reused.to_string());
                            readout(ui, "No disco", human_bytes(cx.store.assets_bytes()));
                            readout(ui, "Duração", format!("{:.1} s", sum.duration_ms as f64 / 1000.0).replace('.', ","));
                        });
                        ui.label(RichText::new(format!("Última sincronização {}", ago(sum.synced_at_unix))).color(FAINT).size(FS_LABEL));
                        if !sum.assets_failed.is_empty() {
                            egui::CollapsingHeader::new(RichText::new(format!("{} assets falharam", sum.assets_failed.len())).color(LAMENT)).show(ui, |ui| {
                                for f in &sum.assets_failed {
                                    ui.label(RichText::new(f).monospace().size(FS_LABEL));
                                }
                            });
                        }
                    }
                    None if !s.running => {
                        ui.label(RichText::new("Nenhuma sincronização registrada nesta pasta.").color(MUTED));
                    }
                    None => {}
                }
            });
            ui.add_space(S3);

            // Novidades
            if let Some(sum) = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref()) {
                theme::panel_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::title("Novidades da última sincronização", FS_PANEL_TITLE));
                    if sum.added.is_empty() && sum.removed.is_empty() {
                        ui.label(RichText::new("Nada mudou desde a sincronização anterior.").color(MUTED));
                    }
                    for n in &sum.added {
                        ui.label(RichText::new(format!("+ {n}")).color(CALM));
                    }
                    for n in &sum.removed {
                        ui.label(RichText::new(format!("− {n}")).color(LAMENT));
                    }
                });
                ui.add_space(S3);
            }

            // Fontes
            theme::panel_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(theme::title("Fontes", FS_PANEL_TITLE));
                ui.add_space(S2);
                match &cx.store.library {
                    Some(lib) => {
                        for s in &lib.meta.sources {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(CALM));
                                ui.label(theme::title(&s.name, FS_BODY));
                                ui.label(RichText::new(&s.base_url).monospace().color(FAINT));
                            });
                            // Endpoints são detalhe técnico: ficam recolhidos (divulgação progressiva).
                            if !s.endpoints.is_empty() {
                                egui::CollapsingHeader::new(RichText::new(format!("Detalhes técnicos · {} endpoints", s.endpoints.len())).color(MUTED).size(FS_LABEL))
                                    .id_salt(("src_endpoints", &s.name))
                                    .default_open(false)
                                    .show(ui, |ui| {
                                        for e in &s.endpoints {
                                            ui.label(RichText::new(format!("GET {e}")).monospace().color(MUTED).size(FS_LABEL));
                                        }
                                    });
                            }
                        }
                        ui.label(RichText::new(format!("Idiomas: {}", lib.meta.langs.join(", "))).color(FAINT).size(FS_LABEL));
                    }
                    None => {
                        ui.label(RichText::new("Nenhuma fonte sincronizada ainda.").color(MUTED));
                    }
                }
            });
        });
    });
}

fn readout(ui: &mut egui::Ui, label: &str, value: String) {
    ui.vertical(|ui| {
        ui.label(theme::label(label));
        ui.label(RichText::new(value).monospace().size(FS_READOUT).color(STAR));
    });
    ui.add_space(S4);
}
