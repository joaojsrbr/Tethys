//! Estado vazio e sincronização inicial do Céu do Tethys.
//!
//! Dois painéis centrados de mesma altura (empilham abaixo de 820 pt, até 390 px):
//! - à esquerda: leitura principal do andamento, barra Anchor, régua de 3 etapas
//!   (`Fontes` → `Imagens` → `Banco local`), a constelação `Céu em montagem` ligada
//!   estritamente às 5 fontes reais e ao progresso de imagens, destino e ações;
//! - à direita: fila das 5 fontes reais do `tethys-sync` com o estado ao vivo e o que cada
//!   uma abastece no app.
//!
//! Parado (sem sincronização rodando), não pede repintura: quadros/s caem perto de zero.

use crate::app::{Action, Ctx, View};
use crate::motion;
use crate::sync_ctl::SyncStatus;
use crate::theme::{self, *};
use crate::views::{action_tip, fmt_thousands, link, pill, rich_tip, text_elided, two_cols, with_icon, Btn};
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};
use tethys_sync::{SourceSet, Stage};

/// Uma das 5 fontes reais da biblioteca (`tethys-sync`).
struct SourceSpec {
    /// Nome que o motor publica nos eventos de progresso.
    engine: &'static str,
    /// Nome alternativo antigo usado na web (compatibilidade).
    web_alias: Option<&'static str>,
    /// Rótulo principal na lista.
    name: &'static str,
    /// Selo curto ao lado do nome (só na fonte base).
    tag: Option<&'static str>,
    /// O que a fonte abastece no app.
    desc: &'static str,
    /// Rótulo curto na constelação `Céu em montagem`.
    node_title: &'static str,
    node_sub: &'static str,
    /// Posição normalizada (0–1) dentro da faixa da constelação e se o rótulo vai acima.
    nx: f32,
    ny: f32,
    label_above: bool,
}

const SOURCES: [SourceSpec; 5] = [
    SourceSpec {
        engine: "Encore API",
        web_alias: None,
        name: "Encore API",
        tag: Some("Base"),
        desc: "Resonators, armas, Echoes, inimigos e textos em português e inglês.",
        node_title: "Biblioteca base",
        node_sub: "Encore API",
        nx: 0.50,
        ny: 0.455,
        label_above: false,
    },
    SourceSpec {
        engine: "Nanoka",
        web_alias: None,
        name: "Nanoka",
        tag: None,
        desc: "Armas recomendadas, tabelas de dano e EXP por nível.",
        node_title: "Dano e EXP",
        node_sub: "Nanoka",
        nx: 0.18,
        ny: 0.34,
        label_above: true,
    },
    SourceSpec {
        engine: "Guias oficiais (Kuro)",
        web_alias: Some("guias da Kuro"),
        name: "Guias oficiais (Kuro)",
        tag: None,
        desc: "Times, builds e sequências de golpes da comunidade.",
        node_title: "Equipes e guias",
        node_sub: "Kuro",
        nx: 0.82,
        ny: 0.34,
        label_above: true,
    },
    SourceSpec {
        engine: "Tabelas do jogo (sistema de ecos)",
        web_alias: None,
        name: "Tabelas do jogo (ecos)",
        tag: None,
        desc: "Atributos principais, sub-atributos e crescimento por nível.",
        node_title: "Sistema de ecos",
        node_sub: "Tabelas",
        nx: 0.22,
        ny: 0.67,
        label_above: false,
    },
    SourceSpec {
        engine: "DPR Calc Results (planilha da comunidade)",
        web_alias: None,
        name: "Planilha da comunidade (DPR)",
        tag: None,
        desc: "Dano por rotação medido de equipes para comparar na Oficina.",
        node_title: "Times medidos",
        node_sub: "Planilha DPR",
        nx: 0.78,
        ny: 0.67,
        label_above: false,
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SourceState {
    Off,
    Wait,
    Active,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum StepState {
    Wait,
    Active,
    Done,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScreenMode {
    Sources,
    Assets,
    Writing,
    Error,
    Idle,
}

fn source_enabled(set: SourceSet, idx: usize) -> bool {
    match idx {
        0 => true,
        1 => set.nanoka,
        2 => set.kuro_guides,
        3 => set.echo_tables,
        4 => set.dpr_sheet,
        _ => false,
    }
}

fn matches_source(spec: &SourceSpec, raw: &str) -> bool {
    raw == spec.engine || spec.web_alias.is_some_and(|a| raw == a)
}

fn source_index(raw: &str) -> Option<usize> {
    SOURCES.iter().position(|s| matches_source(s, raw))
}

fn screen_mode(sync: &SyncStatus, store_err: Option<&str>) -> ScreenMode {
    if sync.running {
        match sync.stage {
            Some(Stage::Assets) if sync.total > 0 => ScreenMode::Assets,
            Some(Stage::Writing) => ScreenMode::Writing,
            _ => ScreenMode::Sources,
        }
    } else if sync.last_error.is_some() || store_err.is_some() {
        ScreenMode::Error
    } else {
        ScreenMode::Idle
    }
}

fn source_states(sync: &SyncStatus, set: SourceSet, mode: ScreenMode) -> [SourceState; 5] {
    let active_set = if sync.running { sync.sources } else { set };
    let active_idx = sync.source.as_deref().and_then(source_index);
    let highest_seen = sync.seen_sources.iter().filter_map(|n| source_index(n)).max();
    let failed_idx = sync.failed_source.as_deref().and_then(source_index);

    std::array::from_fn(|i| {
        if !source_enabled(active_set, i) {
            return SourceState::Off;
        }
        match mode {
            ScreenMode::Idle => SourceState::Wait,
            ScreenMode::Error => {
                if failed_idx == Some(i) || (failed_idx.is_none() && i == 0) {
                    SourceState::Failed
                } else {
                    SourceState::Wait
                }
            }
            ScreenMode::Assets | ScreenMode::Writing => SourceState::Done,
            ScreenMode::Sources => {
                let current = active_idx.or(highest_seen);
                match current {
                    Some(cur) if i < cur => SourceState::Done,
                    Some(cur) if i == cur => SourceState::Active,
                    None if i == 0 => SourceState::Active,
                    _ => SourceState::Wait,
                }
            }
        }
    })
}

fn active_source_label(sync: &SyncStatus) -> &str {
    let Some(raw) = sync.source.as_deref() else { return "fontes de dados" };
    source_index(raw).map_or(raw, |i| SOURCES[i].name)
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, now: f64) {
    let ctx = ui.ctx().clone();
    let reduced = theme::reduced(&ctx);
    let compact = theme::compact(&ctx);
    let err_msg = cx.sync.last_error.as_deref().or(cx.store.error.as_deref());
    let mode = screen_mode(cx.sync, err_msg);
    let active_set = if cx.sync.running { cx.sync.sources } else { cx.sync_sources };
    let states = source_states(cx.sync, active_set, mode);

    if cx.sync.running && !reduced {
        motion::ambient(&ctx, 33);
    }

    let hover_id = Id::unique("empty_sky_hover");
    let hovered: Option<usize> = ctx.data(|d| d.get_temp(hover_id)).flatten();
    let mut left_hover: Option<usize> = None;
    let mut right_hover: Option<usize> = None;
    let mut left_actions: Vec<Action> = Vec::new();
    let mut right_actions: Vec<Action> = Vec::new();
    let sync = cx.sync;
    let data_dir = cx.store.data_dir.clone();

    let avail = ui.available_size();
    let h_key = Id::unique("empty_sky_h");
    let prev_h: f32 = ctx.data(|d| d.get_temp(h_key)).unwrap_or(0.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let inner_w = if compact {
            (avail.x - 2.0 * S3).max(260.0)
        } else {
            (avail.x - 2.0 * S5).clamp(260.0, 980.0)
        };
        let side_pad = ((avail.x - inner_w) * 0.5).max(0.0);
        let top_pad = if compact || prev_h <= 0.0 || avail.y <= prev_h + 72.0 {
            if compact { S3 } else { S5 }
        } else {
            // Centrado verticalmente deixando folga confortável para o aviso de atualização.
            ((avail.y - prev_h - 48.0) * 0.44).clamp(S4, 150.0)
        };
        let bottom_pad = if compact { S5 } else { 72.0 };

        ui.add_space(top_pad);
        let mut measured = 0.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(side_pad);
            let cols = ui.allocate_ui_with_layout(vec2(inner_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(inner_w);
                two_cols(
                    ui,
                    "empty_sky_panels",
                    0.565,
                    |ui, extra| {
                        left_panel(ui, sync, &data_dir, mode, &states, active_set, err_msg, now, reduced, compact, extra, hovered, &mut left_hover, &mut left_actions);
                    },
                    |ui, extra| {
                        right_panel(ui, sync, &states, active_set, now, reduced, compact, extra, hovered, &mut right_hover, &mut right_actions);
                    },
                );
            });
            measured = cols.response.rect.height();
        });
        ui.add_space(bottom_pad);

        if measured > 0.0 && (measured - prev_h).abs() > 2.0 {
            ctx.data_mut(|d| d.insert_temp(h_key, measured));
            ctx.request_repaint();
        }
    });

    cx.actions.extend(left_actions);
    cx.actions.extend(right_actions);
    let next_hover = left_hover.or(right_hover);
    if next_hover != hovered {
        ctx.data_mut(|d| d.insert_temp(hover_id, next_hover));
        ctx.request_repaint();
    }
}

#[allow(clippy::too_many_arguments)]
fn left_panel(
    ui: &mut egui::Ui,
    sync: &SyncStatus,
    data_dir: &std::path::Path,
    mode: ScreenMode,
    states: &[SourceState; 5],
    set: SourceSet,
    err_msg: Option<&str>,
    now: f64,
    reduced: bool,
    compact: bool,
    extra: f32,
    hovered: Option<usize>,
    next_hover: &mut Option<usize>,
    actions: &mut Vec<Action>,
) {
    let mut frame = theme::panel_frame().inner_margin(if compact { S4 as i8 } else { S5 as i8 });
    if mode == ScreenMode::Error {
        frame = frame.stroke(Stroke::new(1.0, with_alpha(LAMENT, 0.35)));
    }
    frame.show(ui, |ui| {
        let w = ui.available_width();
        ui.set_width(w);
        ui.spacing_mut().item_spacing.y = 0.0;

        panel_header(ui, mode, sync.running, now, reduced, compact);
        ui.add_space(if compact { S4 } else { 20.0 });

        readout_block(ui, sync, mode, err_msg, now, reduced, compact);
        ui.add_space(14.0);

        progress_bar(ui, sync, mode, now, reduced);
        ui.add_space(18.0);

        steps_rail(ui, sync, mode, states, w);
        ui.add_space(14.0);

        constellation_band(ui, sync, mode, states, set, now, reduced, compact, hovered, next_hover, actions);

        if extra > 0.0 {
            ui.add_space(extra);
        }

        panel_footer(ui, sync, data_dir, mode, w, actions);
    });
}

fn panel_header(ui: &mut egui::Ui, mode: ScreenMode, running: bool, now: f64, reduced: bool, compact: bool) {
    let (title, sub, chip_text, chip_col, chip_border, chip_dot) = match mode {
        ScreenMode::Sources => (
            "Sincronizando biblioteca",
            "Buscando textos, fichas, guias e tabelas das fontes configuradas.",
            "Etapa 1 de 3",
            TEXT,
            LINE,
            STAR,
        ),
        ScreenMode::Assets => (
            "Sincronizando biblioteca",
            "Baixando imagens e ícones para o arquivo local.",
            "Etapa 2 de 3",
            TEXT,
            LINE,
            STAR,
        ),
        ScreenMode::Writing => (
            "Sincronizando biblioteca",
            "Gravando índice e imagens em tethys.db numa transação única.",
            "Etapa 3 de 3",
            TEXT,
            LINE,
            STAR,
        ),
        ScreenMode::Error => (
            "Não foi possível sincronizar",
            "A sincronização parou antes de montar a biblioteca.",
            "Falha",
            mix(LAMENT, STAR, 0.45),
            with_alpha(LAMENT, 0.40),
            LAMENT,
        ),
        ScreenMode::Idle => (
            "Céu vazio",
            if cfg!(target_arch = "wasm32") {
                "Nenhuma biblioteca salva neste navegador."
            } else {
                "Nenhuma biblioteca encontrada na pasta local."
            },
            "Sem biblioteca",
            MUTED,
            LINE,
            MUTED,
        ),
    };

    let narrow = ui.available_width() < 420.0;
    let draw_identity = |ui: &mut egui::Ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let (box_rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            let p = ui.painter();
            p.rect(box_rect, 8.0, CONTROL, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let pulse = if running && !reduced {
                0.55 + 0.45 * ((now as f32 * 3.0).sin() * 0.5 + 0.5)
            } else if running {
                0.85
            } else {
                0.70
            };
            let mark = Rect::from_center_size(box_rect.center(), Vec2::splat(22.0));
            crate::icon::paint(ui, mark, with_alpha(Color32::WHITE, pulse));

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(theme::title(title, if compact { FS_PANEL_TITLE } else { 18.0 }));
                ui.add(egui::Label::new(RichText::new(sub).size(FS_CONTROL).color(MUTED)).wrap());
            });
        });
    };

    let draw_chip = |ui: &mut egui::Ui| {
        let dot_a = if running && !reduced {
            0.40 + 0.60 * ((now as f32 * 4.2).sin() * 0.5 + 0.5)
        } else {
            1.0
        };
        status_chip(ui, chip_text, chip_col, chip_border, with_alpha(chip_dot, dot_a));
    };

    if narrow {
        draw_identity(ui);
        ui.add_space(S2);
        draw_chip(ui);
    } else {
        ui.horizontal_top(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                draw_chip(ui);
                ui.add_space(S2);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(ui.available_width());
                    draw_identity(ui);
                });
            });
        });
    }
}

fn status_chip(ui: &mut egui::Ui, label: &str, text_col: Color32, border: Color32, dot_col: Color32) {
    let font = FontId::monospace(FS_LABEL - 0.5);
    let g = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
    let size = vec2(g.size().x + 26.0, 24.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(r, 12.0, CONTROL, Stroke::new(1.0, border), StrokeKind::Inside);
    p.circle_filled(pos2(r.left() + 11.0, r.center().y), 3.0, dot_col);
    p.galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, text_col);
}

fn readout_block(ui: &mut egui::Ui, sync: &SyncStatus, mode: ScreenMode, err_msg: Option<&str>, now: f64, reduced: bool, compact: bool) {
    let num_size = if compact { 26.0 } else { 32.0 };
    match mode {
        ScreenMode::Sources => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(fmt_thousands(sync.fetched_files as u64)).monospace().strong().size(num_size).color(STAR));
                ui.add_space(0.0);
                ui.label(RichText::new("documentos recebidos").size(FS_BODY).color(MUTED));
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = S2;
                paint_spinner(ui, 13.0, STAR, now, reduced);
                if sync.fetched_files > 0 {
                    ui.label(RichText::new("Consultando").size(FS_CONTROL).color(TEXT));
                    ui.label(RichText::new(format!("{}…", active_source_label(sync))).size(FS_CONTROL).family(theme::strong()).color(STAR));
                } else {
                    ui.label(RichText::new("Conectando às fontes de dados…").size(FS_CONTROL).color(TEXT));
                }
            });
        }
        ScreenMode::Assets => {
            let s = sync;
            let pct = if s.total == 0 { 0 } else { ((s.done as f32 / s.total as f32) * 100.0).round() as u32 };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(format!("{pct}%")).monospace().strong().size(num_size).color(STAR));
                ui.label(RichText::new(format!("{} de {} assets", fmt_thousands(s.done as u64), fmt_thousands(s.total as u64))).size(FS_BODY).color(MUTED));
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                metric_pair(ui, &fmt_thousands(s.downloaded as u64), "baixados", TEXT, MUTED);
                metric_pair(ui, &fmt_thousands(s.reused as u64), "reaproveitados", TEXT, MUTED);
                if s.failed > 0 {
                    metric_pair(ui, &fmt_thousands(s.failed as u64), "falhas", LAMENT, LAMENT);
                }
            });
        }
        ScreenMode::Writing => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new("tethys.db").monospace().strong().size(num_size).color(STAR));
                let unit = if sync.total > 0 {
                    format!("gravando índice e {} assets", fmt_thousands(sync.total as u64))
                } else {
                    "gravando índice e imagens".to_string()
                };
                ui.label(RichText::new(unit).size(FS_BODY).color(MUTED));
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = S2;
                paint_spinner(ui, 13.0, STAR, now, reduced);
                ui.label(RichText::new("Consolidando tabelas e deduplicando imagens…").size(FS_CONTROL).color(TEXT));
            });
        }
        ScreenMode::Error => {
            let err = err_msg.unwrap_or("Erro desconhecido ao sincronizar.");
            let hint = if cfg!(target_arch = "wasm32") {
                "Verifique a conexão de rede e tente novamente."
            } else {
                "Verifique a conexão de rede ou altere a pasta em Fontes de dados."
            };
            let w = ui.available_width();
            let resp = egui::Frame::new()
                .fill(with_alpha(LAMENT, 0.08))
                .corner_radius(CornerRadius::same(R_CONTROL))
                .inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 })
                .show(ui, |ui| {
                    ui.set_width((w - 26.0).max(120.0));
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.add(egui::Label::new(RichText::new(err).monospace().size(FS_LABEL).color(mix(LAMENT, STAR, 0.45))).wrap());
                    ui.add(egui::Label::new(RichText::new(hint).size(FS_LABEL + 0.5).color(MUTED)).wrap());
                });
            let r = resp.response.rect;
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(2.5, r.height())), CornerRadius { nw: R_CONTROL, sw: R_CONTROL, ne: 0, se: 0 }, LAMENT);
        }
        ScreenMode::Idle => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new("0").monospace().strong().size(num_size).color(STAR));
                ui.label(RichText::new("fontes sincronizadas").size(FS_BODY).color(MUTED));
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new("O TETHYS não embute dados do jogo. Baixe das fontes oficiais para rodar sem internet.").size(FS_CONTROL).color(MUTED)).wrap());
        }
    }
}

fn metric_pair(ui: &mut egui::Ui, value: &str, label: &str, val_col: Color32, lbl_col: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(value).monospace().strong().size(FS_LABEL).color(val_col));
        ui.label(RichText::new(label).monospace().size(FS_LABEL).color(lbl_col));
    });
}

fn progress_bar(ui: &mut egui::Ui, sync: &SyncStatus, mode: ScreenMode, now: f64, reduced: bool) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 4.0), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 2.0, ACTIVE);

    match mode {
        ScreenMode::Assets => {
            let target = if sync.total == 0 { 0.0 } else { (sync.done as f32 / sync.total as f32).clamp(0.0, 1.0) };
            let frac = smooth_target(ui.ctx(), Id::unique("empty_sky_bar"), target, if reduced { 0.0 } else { motion::SETTLE });
            let fill = Rect::from_min_size(r.min, vec2((r.width() * frac).max(2.0), r.height()));
            p.rect_filled(fill, 2.0, STAR);
        }
        ScreenMode::Sources | ScreenMode::Writing => {
            if reduced {
                p.rect_filled(r, 2.0, with_alpha(STAR, 0.42));
            } else {
                let cycle = ((now as f32) / 1.6).fract();
                let eased = motion::ease_in_out(cycle);
                let seg_w = r.width() * 0.34;
                let x = r.left() - seg_w + (r.width() + seg_w) * eased;
                let fill = Rect::from_min_size(pos2(x, r.top()), vec2(seg_w, r.height()));
                p.rect_filled(fill, 2.0, STAR);
            }
        }
        ScreenMode::Error => {
            let fill = Rect::from_min_size(r.min, vec2(r.width() * 0.18, r.height()));
            p.rect_filled(fill, 2.0, LAMENT);
        }
        ScreenMode::Idle => {}
    }
}

fn steps_rail(ui: &mut egui::Ui, sync: &SyncStatus, mode: ScreenMode, states: &[SourceState; 5], width: f32) {
    let done_sources = states.iter().filter(|s| **s == SourceState::Done).count();
    let step_states = match mode {
        ScreenMode::Sources => [StepState::Active, StepState::Wait, StepState::Wait],
        ScreenMode::Assets => [StepState::Done, StepState::Active, StepState::Wait],
        ScreenMode::Writing => [StepState::Done, StepState::Done, StepState::Active],
        ScreenMode::Error => [StepState::Error, StepState::Wait, StepState::Wait],
        ScreenMode::Idle => [StepState::Wait, StepState::Wait, StepState::Wait],
    };

    let sub0 = match mode {
        ScreenMode::Sources => active_source_label(sync).to_string(),
        ScreenMode::Assets | ScreenMode::Writing => format!("{done_sources} fontes lidas"),
        ScreenMode::Error => "Falha na base".to_string(),
        ScreenMode::Idle => "Dados e guias".to_string(),
    };
    let sub1 = match mode {
        ScreenMode::Assets => format!("{} / {}", fmt_thousands(sync.done as u64), fmt_thousands(sync.total as u64)),
        ScreenMode::Writing if sync.total > 0 => format!("{} assets", fmt_thousands(sync.total as u64)),
        _ => "Retratos e ícones".to_string(),
    };
    let sub2 = match mode {
        ScreenMode::Writing => "Gravando…".to_string(),
        _ => "tethys.db".to_string(),
    };
    let items = [("Fontes", sub0, step_states[0]), ("Imagens", sub1, step_states[1]), ("Banco local", sub2, step_states[2])];

    hairline(ui, width);
    ui.add_space(12.0);
    if width < 440.0 {
        for (i, (name, sub, st)) in items.iter().enumerate() {
            step_cell(ui, i + 1, name, sub, *st, width);
            if i + 1 < items.len() {
                ui.add_space(10.0);
            }
        }
    } else {
        let col_w = ((width - 2.0 * S3) / 3.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            for (i, (name, sub, st)) in items.iter().enumerate() {
                ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    step_cell(ui, i + 1, name, sub, *st, col_w);
                });
            }
        });
    }
    ui.add_space(12.0);
    hairline(ui, width);
}

fn step_cell(ui: &mut egui::Ui, num: usize, name: &str, sub: &str, st: StepState, max_w: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(max_w, 30.0), Sense::hover());
    let p = ui.painter();
    let c = pos2(r.left() + 10.0, r.center().y);
    let radius = 10.0;
    match st {
        StepState::Done => {
            p.circle_filled(c, radius, with_alpha(CALM, 0.14));
            p.circle_stroke(c, radius, Stroke::new(1.0, with_alpha(CALM, 0.45)));
            theme::paint_icon(p, c, theme::icon::CHECK, 11.0, CALM);
        }
        StepState::Error => {
            p.circle_filled(c, radius, with_alpha(LAMENT, 0.14));
            p.circle_stroke(c, radius, Stroke::new(1.0, with_alpha(LAMENT, 0.50)));
            theme::paint_icon(p, c, theme::icon::ALERT, 11.0, LAMENT);
        }
        StepState::Active => {
            p.circle_stroke(c, radius, Stroke::new(1.0, STAR));
            p.text(c, Align2::CENTER_CENTER, num.to_string(), FontId::monospace(10.5), STAR);
        }
        StepState::Wait => {
            p.circle_stroke(c, radius, Stroke::new(1.0, LINE_STRONG));
            p.text(c, Align2::CENTER_CENTER, num.to_string(), FontId::monospace(10.5), FAINT);
        }
    }
    let tx = r.left() + 28.0;
    let tw = (r.right() - tx).max(20.0);
    let name_col = match st {
        StepState::Active | StepState::Done => TEXT,
        StepState::Error => mix(LAMENT, STAR, 0.45),
        StepState::Wait => MUTED,
    };
    text_elided(p, pos2(tx, r.top() + 1.0), name, FontId::new(FS_LABEL + 0.5, theme::strong()), name_col, tw);
    text_elided(p, pos2(tx, r.top() + 16.0), sub, FontId::proportional(FS_LABEL - 1.0), FAINT, tw);
}

#[allow(clippy::too_many_arguments)]
fn constellation_band(
    ui: &mut egui::Ui,
    sync: &SyncStatus,
    mode: ScreenMode,
    states: &[SourceState; 5],
    set: SourceSet,
    now: f64,
    reduced: bool,
    compact: bool,
    hovered: Option<usize>,
    next_hover: &mut Option<usize>,
    actions: &mut Vec<Action>,
) {
    let enabled_n = (0..SOURCES.len()).filter(|&i| source_enabled(set, i)).count();
    let done_n = states.iter().filter(|s| **s == SourceState::Done).count();
    let asset_frac = match mode {
        ScreenMode::Assets if sync.total > 0 => (sync.done as f32 / sync.total as f32).clamp(0.0, 1.0),
        ScreenMode::Writing => 1.0,
        _ => 0.0,
    };
    let halo_frac = smooth_target(ui.ctx(), Id::unique("empty_sky_halo"), asset_frac, if reduced { 0.0 } else { motion::SETTLE });

    let legend = match mode {
        ScreenMode::Assets => format!("{enabled_n} de {enabled_n} fontes · {:.0}% das imagens", asset_frac * 100.0),
        ScreenMode::Writing => format!("{enabled_n} de {enabled_n} fontes · gravando banco"),
        ScreenMode::Error => {
            let who = sync.failed_source.as_deref().and_then(source_index).map_or("Encore API", |i| SOURCES[i].name);
            format!("Falha na fonte ({who})")
        }
        _ => format!("{done_n} de {enabled_n} fontes concluídas"),
    };

    ui.horizontal_wrapped(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(&legend).monospace().size(FS_LABEL - 1.0).color(FAINT));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new("Céu em montagem").size(FS_LABEL).family(theme::strong()).color(MUTED));
            });
        });
    });
    ui.add_space(4.0);

    let h = if compact { 124.0 } else { 136.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter_at(rect);

    let pts: [Pos2; 5] = std::array::from_fn(|i| pos2(rect.left() + rect.width() * SOURCES[i].nx, rect.top() + rect.height() * SOURCES[i].ny));

    // Ligações reais: a fonte base (Encore) é o núcleo; complementares ligam-se a ela,
    // e Guias (Kuro) liga-se à Planilha DPR (ambas alimentam times na Oficina e no Céu).
    let edges: [(usize, usize, bool); 5] = [
        (0, 1, false),
        (0, 2, false),
        (0, 3, false),
        (0, 4, false),
        (2, 4, true),
    ];
    for (a, b, pair_edge) in edges {
        let sa = states[a];
        let sb = states[b];
        if sa == SourceState::Off || sb == SourceState::Off {
            continue;
        }
        let lit = if pair_edge {
            sa == SourceState::Done && sb == SourceState::Done
        } else {
            sb == SourceState::Done
        };
        let focused = if pair_edge {
            lit && (hovered == Some(a) || hovered == Some(b))
        } else {
            hovered == Some(b) || sb == SourceState::Active
        };
        if focused {
            p.line_segment([pts[a], pts[b]], Stroke::new(1.4, STAR));
        } else if lit {
            p.line_segment([pts[a], pts[b]], Stroke::new(1.0, Color32::from_rgb(0x71, 0x71, 0x7A)));
        } else {
            p.add(Shape::dashed_line(&[pts[a], pts[b]], Stroke::new(1.0, LINE), 3.0, 3.0));
        }
    }

    // Anel de progresso das imagens em volta do núcleo central (mede exatamente a Fase 2).
    let halo_r = if compact { 18.0 } else { 20.0 };
    p.circle_stroke(pts[0], halo_r, Stroke::new(2.0, CONTROL));
    if halo_frac > 0.005 {
        p.add(arc_shape(pts[0], halo_r, -FRAC_PI_2, TAU * halo_frac, Stroke::new(2.0, STAR)));
    }

    // Os 5 nós reais + rótulos (sempre dentro da largura do quadro).
    for (i, spec) in SOURCES.iter().enumerate() {
        let c = pts[i];
        let st = states[i];
        let is_hov = hovered == Some(i);
        let ring_r = if i == 0 { 12.0 } else { 8.5 };
        let core_r = if i == 0 { 4.8 } else { 3.4 };

        let hit = Rect::from_center_size(c, Vec2::splat(ring_r * 2.0 + 14.0));
        let resp = ui.interact(hit, Id::unique(("empty_sky_node", i)), Sense::click());
        if resp.hovered() {
            *next_hover = Some(i);
        }
        let tip_status = source_state_text(st, sync.fetched_files);
        let resp = rich_tip(resp, Some(tip_status.as_str()), spec.name, spec.desc, Some("Clique para abrir Fontes de dados"));
        if resp.clicked() {
            actions.push(Action::Go(View::Sources));
        }

        let (ring_col, core_col, label_col) = match st {
            SourceState::Active => (STAR, STAR, TEXT),
            SourceState::Done => (with_alpha(STAR, 0.42), STAR, TEXT),
            SourceState::Failed => (LAMENT, LAMENT, mix(LAMENT, STAR, 0.45)),
            SourceState::Off => (with_alpha(LINE_STRONG, 0.45), with_alpha(ACTIVE, 0.6), with_alpha(FAINT, 0.5)),
            SourceState::Wait => (LINE_STRONG, ACTIVE, FAINT),
        };
        let ring_col = if is_hov { STAR } else { ring_col };
        let label_col = if is_hov { STAR } else { label_col };

        if st == SourceState::Active && !reduced {
            // Aro tracejado girando suavemente enquanto consulta esta fonte.
            let a0 = (now as f32) * 1.1;
            for seg in 0..6 {
                let start = a0 + seg as f32 * (TAU / 6.0);
                p.add(arc_shape(c, ring_r, start, TAU / 12.0, Stroke::new(1.2, STAR)));
            }
        } else {
            p.circle_stroke(c, ring_r, Stroke::new(if is_hov { 1.5 } else { 1.0 }, ring_col));
        }
        p.circle_filled(c, core_r, core_col);

        let (y_title, y_sub) = if i == 0 {
            (c.y + halo_r + 13.0, c.y + halo_r + 25.0)
        } else if spec.label_above {
            (c.y - ring_r - 19.0, c.y - ring_r - 8.0)
        } else {
            (c.y + ring_r + 12.0, c.y + ring_r + 23.0)
        };
        let title_font = if matches!(st, SourceState::Active | SourceState::Done) || is_hov {
            FontId::new(10.5, theme::strong())
        } else {
            FontId::proportional(10.5)
        };
        p.text(pos2(c.x, y_title), Align2::CENTER_CENTER, spec.node_title, title_font, label_col);
        p.text(pos2(c.x, y_sub), Align2::CENTER_CENTER, spec.node_sub, FontId::monospace(9.5), if st == SourceState::Off { with_alpha(FAINT, 0.45) } else { Color32::from_rgb(0x71, 0x71, 0x7A) });
    }
}

fn panel_footer(ui: &mut egui::Ui, sync: &SyncStatus, data_dir: &std::path::Path, mode: ScreenMode, width: f32, actions: &mut Vec<Action>) {
    ui.add_space(12.0);
    hairline(ui, width);
    ui.add_space(14.0);

    let (dest_label, dest_val) = if cfg!(target_arch = "wasm32") {
        ("Armazenamento", "Guardado neste navegador (OPFS)".to_string())
    } else {
        ("Pasta local", data_dir.display().to_string())
    };

    if width < 420.0 {
        ui.label(RichText::new(dest_label).size(FS_LABEL).color(MUTED));
        ui.add_space(2.0);
        paint_elided_path(ui, &dest_val, width);
    } else {
        let lbl_g = ui.painter().layout_no_wrap(dest_label.to_owned(), FontId::proportional(FS_LABEL), MUTED);
        let (r, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
        ui.painter().galley(pos2(r.left(), r.center().y - lbl_g.size().y / 2.0), lbl_g, MUTED);
        let val_w = (width - 110.0).max(80.0);
        let val_g = ui.painter().layout_no_wrap(dest_val.clone(), FontId::monospace(FS_LABEL), FAINT);
        let draw_w = val_g.size().x.min(val_w);
        let val_rect = Rect::from_min_size(pos2(r.right() - draw_w, r.top()), vec2(draw_w, r.height()));
        let resp = ui.interact(val_rect, Id::unique("empty_sky_path"), Sense::hover());
        text_elided(ui.painter(), pos2(val_rect.left(), r.center().y - 7.0), &dest_val, FontId::monospace(FS_LABEL), FAINT, val_w);
        if val_g.size().x > val_w {
            rich_tip(resp, Some(dest_label), &dest_val, "", None);
        }
    }

    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(S2);
        if !sync.running {
            let label = if mode == ScreenMode::Error { "Tentar novamente" } else { "Sincronizar agora" };
            let btn = pill(ui, &with_icon(theme::icon::REFRESH, label), Btn::Primary, true);
            if action_tip(btn, "Baixar dados e imagens das fontes ativas", Some("Ctrl+Shift+S")).clicked() {
                actions.push(Action::Sync { force_assets: false });
            }
        }
        let sources_btn = pill(ui, &with_icon(theme::icon::DATABASE, "Fontes de dados"), Btn::Ghost, true);
        if action_tip(sources_btn, "Escolher fontes complementares ou trocar a pasta", None).clicked() {
            actions.push(Action::Go(View::Sources));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let folder_btn = pill(ui, &with_icon(theme::icon::EXTERNAL_LINK, "Abrir pasta"), Btn::Ghost, true);
            if action_tip(folder_btn, "Abrir a pasta local no Explorador de Arquivos", None).clicked() {
                actions.push(Action::OpenFolder(data_dir.to_path_buf()));
            }
        }
    });
}

fn paint_elided_path(ui: &mut egui::Ui, text: &str, max_w: f32) {
    let (r, resp) = ui.allocate_exact_size(vec2(max_w, 18.0), Sense::hover());
    text_elided(ui.painter(), pos2(r.left(), r.top() + 1.0), text, FontId::monospace(FS_LABEL), FAINT, max_w);
    let full = ui.painter().layout_no_wrap(text.to_owned(), FontId::monospace(FS_LABEL), FAINT);
    if full.size().x > max_w {
        rich_tip(resp, Some("Pasta local"), text, "", None);
    }
}

#[allow(clippy::too_many_arguments)]
fn right_panel(
    ui: &mut egui::Ui,
    sync: &SyncStatus,
    states: &[SourceState; 5],
    set: SourceSet,
    now: f64,
    reduced: bool,
    compact: bool,
    extra: f32,
    hovered: Option<usize>,
    next_hover: &mut Option<usize>,
    actions: &mut Vec<Action>,
) {
    theme::panel_frame().inner_margin(if compact { S4 as i8 } else { S5 as i8 }).show(ui, |ui| {
        let w = ui.available_width();
        ui.set_width(w);
        ui.spacing_mut().item_spacing.y = 0.0;

        let enabled_n = (0..SOURCES.len()).filter(|&i| source_enabled(set, i)).count();
        let count_text = if enabled_n == SOURCES.len() {
            format!("{enabled_n} ativas")
        } else {
            format!("{enabled_n} de {} ativas", SOURCES.len())
        };

        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(count_text).monospace().size(FS_LABEL).color(FAINT));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(theme::title("Fontes da biblioteca", 15.0));
                });
            });
        });
        ui.add_space(12.0);
        hairline(ui, w);

        // Distribui a folga extra em passos inteiros (Margin usa i8) + resto exato para o two_cols
        // convergir sem oscilar entre quadros.
        let per_row_pad = (extra / (SOURCES.len() as f32 * 2.0)).floor().clamp(0.0, 14.0);
        let leftover = (extra - per_row_pad * (SOURCES.len() as f32 * 2.0)).max(0.0);

        for (i, spec) in SOURCES.iter().enumerate() {
            let st = states[i];
            let is_hov = hovered == Some(i);
            let status_txt = source_state_text(st, sync.fetched_files);

            let row = egui::Frame::new()
                .fill(if is_hov { with_alpha(ACTIVE, 0.45) } else { Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(R_CONTROL))
                .inner_margin(egui::Margin { left: 8, right: 8, top: (11.0 + per_row_pad) as i8, bottom: (11.0 + per_row_pad) as i8 })
                .show(ui, |ui| {
                    ui.set_width((w - 16.0).max(120.0));
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        let status_col = match st {
                            SourceState::Active => STAR,
                            SourceState::Done => CALM,
                            SourceState::Failed => LAMENT,
                            SourceState::Off => with_alpha(FAINT, 0.6),
                            SourceState::Wait => FAINT,
                        };
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(&status_txt).monospace().size(FS_LABEL - 0.5).color(status_col));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                paint_source_icon(ui, st, now, reduced);
                                let name_col = match st {
                                    SourceState::Active => STAR,
                                    SourceState::Off => MUTED,
                                    _ => TEXT,
                                };
                                ui.label(RichText::new(spec.name).size(FS_CONTROL).family(theme::strong()).color(name_col));
                                if let Some(tag) = spec.tag {
                                    tag_badge(ui, tag);
                                }
                            });
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.add(egui::Label::new(RichText::new(spec.desc).size(FS_LABEL).color(if st == SourceState::Off { FAINT } else { MUTED })).wrap());
                    });
                });

            let resp = ui.interact(row.response.rect, Id::unique(("empty_sky_row", i)), Sense::click());
            if resp.hovered() {
                *next_hover = Some(i);
            }
            if resp.clicked() {
                actions.push(Action::Go(View::Sources));
            }
            if i + 1 < SOURCES.len() {
                hairline(ui, w);
            }
        }

        if leftover > 0.0 {
            ui.add_space(leftover);
        }

        ui.add_space(8.0);
        hairline(ui, w);
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Gerenciar fontes").clicked() {
                    actions.push(Action::Go(View::Sources));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new("Abre sem internet depois do primeiro sync.").size(FS_LABEL).color(FAINT)).wrap());
                });
            });
        });
    });
}

fn source_state_text(st: SourceState, fetched_files: usize) -> String {
    match st {
        SourceState::Off => "Desligada".to_string(),
        SourceState::Wait => "Na fila".to_string(),
        SourceState::Active if fetched_files > 0 => format!("{} docs", fmt_thousands(fetched_files as u64)),
        SourceState::Active => "Consultando…".to_string(),
        SourceState::Done => "Concluída".to_string(),
        SourceState::Failed => "Falha".to_string(),
    }
}

fn paint_source_icon(ui: &mut egui::Ui, st: SourceState, now: f64, reduced: bool) {
    match st {
        SourceState::Active => paint_spinner(ui, 13.0, STAR, now, reduced),
        SourceState::Done => {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            theme::paint_icon(ui.painter(), r.center(), theme::icon::CHECK, 13.0, CALM);
        }
        SourceState::Failed => {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            theme::paint_icon(ui.painter(), r.center(), theme::icon::ALERT, 13.0, LAMENT);
        }
        SourceState::Off => {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            ui.painter().circle_stroke(r.center(), 3.2, Stroke::new(1.0, with_alpha(LINE_STRONG, 0.55)));
        }
        SourceState::Wait => {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            ui.painter().circle_stroke(r.center(), 3.2, Stroke::new(1.2, Color32::from_rgb(0x52, 0x52, 0x5B)));
        }
    }
}

fn paint_spinner(ui: &mut egui::Ui, size: f32, color: Color32, now: f64, reduced: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let radius = size * 0.42;
    p.circle_stroke(r.center(), radius, Stroke::new(1.5, LINE_STRONG));
    if reduced {
        p.circle_filled(r.center(), 2.2, color);
    } else {
        let a0 = (now as f32) * 5.2;
        p.add(arc_shape(r.center(), radius, a0, TAU * 0.30, Stroke::new(1.6, color)));
    }
}

fn tag_badge(ui: &mut egui::Ui, label: &str) {
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(10.5), FAINT);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 10.0, 17.0), Sense::hover());
    ui.painter().rect(r, 4.0, Color32::TRANSPARENT, Stroke::new(1.0, LINE), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, FAINT);
}

fn hairline(ui: &mut egui::Ui, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, LINE));
}

fn arc_shape(c: Pos2, r: f32, start: f32, sweep: f32, stroke: Stroke) -> Shape {
    let steps = ((sweep.abs() * r * 0.6).ceil() as usize).clamp(8, 48);
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start + sweep * (i as f32 / steps as f32);
            pos2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect();
    Shape::line(pts, stroke)
}

/// Interpola `target` a partir de onde está agora (sem saltar ao mudar de alvo no meio).
fn smooth_target(ctx: &egui::Context, id: Id, target: f32, dur: f32) -> f32 {
    #[derive(Clone, Copy)]
    struct Rumo {
        from: f32,
        to: f32,
        t0: f64,
    }
    let now = ctx.input(|i| i.time);
    let mut r = ctx.data(|d| d.get_temp::<Rumo>(id)).unwrap_or(Rumo { from: target, to: target, t0: now });
    let eval = |r: Rumo| {
        if dur <= 0.0 {
            return r.to;
        }
        let k = ((now - r.t0) as f32 / dur).clamp(0.0, 1.0);
        egui::lerp(r.from..=r.to, motion::ease_out(k))
    };
    if (r.to - target).abs() > 1e-4 {
        r = Rumo { from: eval(r), to: target, t0: now };
    }
    ctx.data_mut(|d| d.insert_temp(id, r));
    let v = eval(r);
    if (v - target).abs() > 1e-3 {
        ctx.request_repaint();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fontes_acompanham_o_avanco_do_sync() {
        let mut st = SyncStatus { running: true, stage: Some(Stage::FetchingSources), sources: SourceSet::default(), ..Default::default() };
        st.source = Some("Guias oficiais (Kuro)".into());
        st.seen_sources = vec!["Encore API".into(), "Nanoka".into(), "Guias oficiais (Kuro)".into()];
        let s = source_states(&st, SourceSet::default(), ScreenMode::Sources);
        assert_eq!(s, [SourceState::Done, SourceState::Done, SourceState::Active, SourceState::Wait, SourceState::Wait]);
    }

    #[test]
    fn fonte_desligada_aparece_como_off() {
        let set = SourceSet { nanoka: false, kuro_guides: true, echo_tables: false, dpr_sheet: true };
        let st = SyncStatus { running: true, stage: Some(Stage::Assets), total: 100, sources: set, ..Default::default() };
        let s = source_states(&st, set, ScreenMode::Assets);
        assert_eq!(s, [SourceState::Done, SourceState::Off, SourceState::Done, SourceState::Off, SourceState::Done]);
    }

    #[test]
    fn erro_marca_fonte_que_falhou() {
        let st = SyncStatus {
            running: false,
            last_error: Some("timeout".into()),
            failed_source: Some("Encore API".into()),
            ..Default::default()
        };
        let s = source_states(&st, SourceSet::default(), ScreenMode::Error);
        assert_eq!(s[0], SourceState::Failed);
        assert_eq!(s[1], SourceState::Wait);
    }

    #[test]
    fn renderiza_em_desktop_e_celular_sem_repintar_parado() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let store = crate::app::Store::load(std::path::PathBuf::from("nao-existe-teste-vazio"));
        let favs = std::collections::BTreeSet::new();
        let mut farm = crate::views::farm::Plans::default();
        let mut actions = Vec::new();

        for (size, sync) in [
            (vec2(1440.0, 900.0), SyncStatus::default()),
            (vec2(390.0, 844.0), SyncStatus::default()),
            (vec2(1440.0, 900.0), SyncStatus { running: true, stage: Some(Stage::FetchingSources), source: Some("Encore API".into()), fetched_files: 693, ..Default::default() }),
            (vec2(390.0, 844.0), SyncStatus { running: true, stage: Some(Stage::Assets), done: 1468, total: 2366, downloaded: 912, reused: 556, ..Default::default() }),
            (vec2(1440.0, 900.0), SyncStatus { running: false, last_error: Some("timeout".into()), failed_source: Some("Encore API".into()), ..Default::default() }),
        ] {
            let mut last_delay = std::time::Duration::ZERO;
            for step in 0..4 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    time: Some(step as f64 * 0.5),
                    focused: true,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut cx = Ctx {
                        store: &store,
                        favorites: &favs,
                        recent: &[],
                        sync: &sync,
                        sync_sources: SourceSet::default(),
                        actions: &mut actions,
                        farm: &mut farm,
                        entered: 0.0,
                        came_from: None,
                    };
                    show(ui, &mut cx, step as f64 * 0.5);
                });
                out.textures_delta.clear();
                last_delay = out.viewport_output.values().next().map_or(std::time::Duration::MAX, |v| v.repaint_delay);
            }
            if !sync.running {
                assert!(last_delay > std::time::Duration::from_secs(1), "tela parada ({size:?}) não deve pedir repintura contínua: {last_delay:?}");
            }
        }
    }
}
