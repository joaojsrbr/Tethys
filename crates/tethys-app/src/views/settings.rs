//! Configurações: fundo do app (com prévia ao vivo), efeitos por tela e movimento.

use super::*;
use crate::app::{Action, Ctx, View};
use crate::backdrop::{self, BgSettings, Mode, Tone};
use crate::updater::Status;
use egui::{pos2, vec2, Align2, FontId};

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, bg: &mut BgSettings, reduce_motion: bool, sources: &mut tethys_sync::SourceSet, upd: &UpdateInfo) {
    // Fundos que saíram (Mar, Relógio) viram Cimática.
    if matches!(bg.mode, Mode::Sea | Mode::Clock) {
        bg.mode = Mode::Cymatics;
    }
    egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: side_wide(ui), right: side_wide(ui), top: S5 as i8 + 4, bottom: 48 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let t = ui.label(theme::title("Configurações", FS_PAGE));
            theme::accent_bar(ui.painter(), Rect::from_min_size(t.rect.left_bottom() + vec2(0.0, 4.0), vec2(36.0, 3.0)), true);
            ui.add_space(S5);

            // --- fundo ---
            section(ui, "Fundo", "Fica atrás do conteúdo em todas as telas. É ambiente: nada aqui é dado do jogo.");
            let gap = S3;
            // Os cards dividem a largura toda (três por linha; dois abaixo de 900 px); a prévia tem
            // altura limitada para não virar um painel gigante.
            let per = if ui.available_width() >= 900.0 { 3.0 } else { 2.0 };
            let cw = ((ui.available_width() - gap * (per - 1.0)) / per - 0.5).floor();
            let ph = (cw * 0.56).round().min(240.0);
            // Altura pelo texto mais longo: nada fica cortado.
            let text_h = Mode::ALL.iter().map(|m| ui.painter().layout(m.about().to_owned(), FontId::proportional(FS_LABEL), MUTED, cw - 2.0 * S3).size().y).fold(0.0, f32::max);
            let ch = 6.0 + ph + S3 + 20.0 + text_h + S3;
            let now = ui.input(|i| i.time);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                for (k, mode) in Mode::ALL.into_iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(vec2(cw, ch), Sense::click());
                    let sel = bg.mode == mode;
                    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
                    let p = ui.painter();
                    p.rect_filled(rect, R_PANEL, mix(PANEL, CONTROL, hov * 0.6));
                    let prev = Rect::from_min_size(rect.min + Vec2::splat(6.0), vec2(rect.width() - 12.0, ph - 6.0));
                    let pp = ui.painter_at(prev);
                    pp.rect_filled(prev, R_CONTROL, BASE);
                    preview(&pp, prev, mode, k as u64, bg.intensity, bg.tone, now);
                    let tp = ui.painter_at(rect.shrink(2.0));
                    tp.text(pos2(rect.left() + S3, prev.bottom() + S3), Align2::LEFT_TOP, mode.name(), FontId::new(FS_CONTROL, theme::strong()), if sel { STAR } else { TEXT });
                    let g = ui.painter().layout(mode.about().to_owned(), FontId::proportional(FS_LABEL), MUTED, rect.width() - 2.0 * S3);
                    tp.galley(pos2(rect.left() + S3, prev.bottom() + S3 + 20.0), g, MUTED);
                    let border = if sel { STAR } else { mix(LINE, LINE_STRONG, hov) };
                    ui.painter().rect_stroke(rect, R_PANEL, Stroke::new(if sel { 1.5 } else { 1.0 }, border), egui::StrokeKind::Inside);
                    if sel {
                        let c = pos2(prev.right() - 14.0, prev.top() + 14.0);
                        ui.painter().circle_filled(c, 9.0, STAR);
                        crate::theme::paint_icon(ui.painter(), c, crate::theme::icon::CHECK, 11.0, ON_SKY);
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        bg.mode = mode;
                    }
                }
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            ui.add_space(S4);
            if bg.mode == Mode::Meridian {
                row(ui, "Tom", "Modulação: aço frio que puxa a cor do elemento da página. Lamento: cinza rosado com acento carmim.", |ui| {
                    tone_switch(ui, &mut bg.tone);
                });
            }
            // Intensidade vale para os fundos desenhados; com Liso o controle não teria efeito.
            if bg.mode != Mode::Plain {
                row(ui, "Intensidade", "Quanto o fundo aparece atrás das telas.", |ui| {
                    let mut pct = (bg.intensity * 100.0).round();
                    if ui.add(egui::Slider::new(&mut pct, 30.0..=100.0).suffix("%").step_by(5.0)).changed() {
                        bg.intensity = pct / 100.0;
                    }
                });
            }

            // --- por tela ---
            ui.add_space(S5);
            section(ui, "Efeitos por tela", "Somam ao fundo escolhido acima.");
            toggle_row(ui, &mut bg.sky_home, "Céu do Tethys no Início", "Cada Resonator vira uma estrela: lançamento na horizontal, elemento na altura. Clique para abrir.");

            // --- fontes ---
            ui.add_space(S5);
            section(ui, "Fontes de dados", "De onde vem o arquivo. A troca vale no próximo sync.");
            row(ui, "Encore API", "Base do arquivo: nomes e textos em português, imagens, kits, custos, armas, Echoes e inimigos.", |ui| {
                ui.label(RichText::new("base · sempre ligada").color(FAINT).size(FS_LABEL));
            });
            toggle_row(
                ui,
                &mut sources.nanoka,
                "Nanoka",
                "Complementa a Encore com dados extraídos do jogo: armas recomendadas de cada Resonator, EXP por nível e EXP das poções (para a Mesa de farm). Só números, sem português; usa a versão publicada do jogo.",
            );
            toggle_row(
                ui,
                &mut sources.kuro_guides,
                "Guias oficiais (Kuro)",
                "Equipes e builds recomendadas nos guias da plataforma oficial da Kuro: a equipe e a build do guia mais curtido e em quantos guias cada colega aparece. Só ids, números, nomes de atributo e o autor do guia.",
            );
            toggle_row(
                ui,
                &mut sources.echo_tables,
                "Tabelas do jogo (sistema de ecos)",
                "Atributo principal e fixo de cada custo, crescimento por nível, sub-atributos e custo máximo da formação, do dump público do cliente (Arikatsu/WutheringWaves_Data, no GitHub). Usado em Builds.",
            );
            // Fontes do último sync × escolha atual: avisa e oferece aplicar agora.
            let used: Vec<String> = cx.store.library.as_ref().map(|l| l.meta.sources.iter().map(|s| s.id.clone()).collect()).unwrap_or_default();
            let differs = used.iter().any(|s| s == "nanoka") != sources.nanoka || used.iter().any(|s| s == "kuro_guides") != sources.kuro_guides || used.iter().any(|s| s == "echo_tables") != sources.echo_tables;
            if !used.is_empty() && differs {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("O arquivo atual foi sincronizado com outra escolha de fontes.").color(MUTED).size(FS_LABEL));
                    if ui.add(egui::Button::new(RichText::new("Sincronizar agora").size(FS_LABEL).color(STAR)).fill(CONTROL).corner_radius(R_CONTROL)).clicked() {
                        cx.actions.push(Action::Sync { force_assets: false });
                    }
                });
            }

            // --- movimento ---
            ui.add_space(S5);
            section(ui, "Movimento", "");
            let mut rm = reduce_motion;
            if toggle_row(ui, &mut rm, "Reduzir movimento", "Desliga animações do fundo, transições e rolagem suave. Os fundos ficam parados.") {
                cx.actions.push(Action::ToggleReduceMotion);
            }

            // --- atualizações ---
            ui.add_space(S5);
            let sub = if matches!(upd.status, Status::Off(_)) { "Novas versões saem no GitHub do TETHYS." } else { "Novas versões saem no GitHub do TETHYS. O app baixa em segundo plano e só troca quando você pedir." };
            section(ui, "Atualizações", sub);
            updates(ui, cx, upd);
        });
    });
}

/// O que Configurações precisa do updater (montado pelo app a cada quadro).
pub struct UpdateInfo {
    pub status: Status,
    pub kind: &'static str,
    pub auto: bool,
    pub notice: Option<String>,
    pub error: Option<String>,
}

fn updates(ui: &mut egui::Ui, cx: &mut Ctx, u: &UpdateInfo) {
    let version = env!("CARGO_PKG_VERSION");
    let sub = match &u.status {
        Status::Off(why) => why.to_string(),
        Status::Idle => "A primeira verificação roda alguns segundos depois de abrir.".into(),
        Status::Checking => "Verificando…".into(),
        Status::UpToDate(t) => format!("Esta é a versão mais recente · verificado {}", ago(*t)),
        Status::Downloading(v, f) => format!("Baixando a {v} · {:.0}%. Dá para seguir usando o app.", f * 100.0),
        Status::Ready(v) => format!("A {v} está baixada e conferida. Reinicie para usar: o app volta na mesma tela."),
        Status::Failed(e) => format!("Não deu para verificar ({e}). Tenta de novo sozinho mais tarde."),
    };
    let title = format!("TETHYS {version} · {}", u.kind);
    let off = matches!(u.status, Status::Off(_));
    row(ui, &title, &sub, |ui| {
        let btn = |text: &str, primary: bool| {
            egui::Button::new(RichText::new(text).size(FS_LABEL).color(if primary { ON_SKY } else { STAR })).fill(if primary { STAR } else { CONTROL }).corner_radius(R_CONTROL).min_size(vec2(0.0, 28.0))
        };
        // Direita para a esquerda: a ação principal fica na ponta.
        match &u.status {
            Status::Ready(_) => {
                if ui.add(btn("Reiniciar e atualizar", true)).clicked() {
                    cx.actions.push(Action::ApplyUpdate);
                }
            }
            Status::Checking => {
                ui.add(egui::Spinner::new().size(16.0).color(SKY));
            }
            Status::Downloading(_, f) => {
                ui.add(egui::ProgressBar::new(*f).desired_width(120.0).desired_height(6.0).fill(SKY));
            }
            Status::Off(_) => {}
            _ => {
                if ui.add(btn("Verificar agora", false)).clicked() {
                    cx.actions.push(Action::CheckUpdate);
                }
            }
        }
        if ui.add(btn("Ver novidades", false)).clicked() {
            cx.actions.push(Action::Go(View::News));
        }
    });
    for (msg, color) in [(u.notice.as_deref(), SIGNAL), (u.error.as_deref(), LAMENT)] {
        if let Some(m) = msg {
            ui.label(RichText::new(m).color(color).size(FS_LABEL));
            ui.add_space(S2);
        }
    }
    if !off {
        let mut auto = u.auto;
        if toggle_row(ui, &mut auto, "Verificar automaticamente", "Ao abrir e a cada 6 horas com o app aberto. Ao fechar o app com uma versão pronta, ela é aplicada sem reabrir.") {
            cx.actions.push(Action::SetUpdateAuto(auto));
        }
    }
}

/// Título de seção: mais forte que a descrição (hierarquia), descrição logo abaixo.
pub(crate) fn section(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(theme::title(title, FS_PANEL_TITLE));
    if !sub.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(sub).color(MUTED).size(FS_LABEL));
    }
    ui.add_space(S3);
}

fn row(ui: &mut egui::Ui, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) {
    row_with(ui, title, sub, false, add);
}

/// Linha de ajuste: título e explicação à esquerda, controle à direita. O controle entra
/// primeiro e o texto quebra no que sobra (nunca passa por baixo dele). Em tela estreita, um
/// controle largo (`small` falso) desce para uma linha própria.
pub(crate) fn row_with(ui: &mut egui::Ui, title: &str, sub: &str, small: bool, add: impl FnOnce(&mut egui::Ui)) {
    let text = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(title).color(STAR).size(FS_CONTROL));
        ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
    };
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if theme::compact(ui.ctx()) && !small {
            text(ui);
            ui.add_space(S2);
            ui.horizontal_wrapped(add);
            return;
        }
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                add(ui);
                ui.add_space(S3);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(ui.available_width());
                    text(ui);
                });
            });
        });
    });
    ui.add_space(S2);
}

/// Linha com interruptor; devolve true se mudou.
pub(crate) fn toggle_row(ui: &mut egui::Ui, on: &mut bool, title: &str, sub: &str) -> bool {
    let mut changed = false;
    row_with(ui, title, sub, true, |ui| changed = switch(ui, on));
    changed
}

/// O interruptor; devolve true se mudou.
pub(crate) fn switch(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let a = if ui.is_enabled() { 1.0 } else { 0.4 };
    let p = ui.painter();
    p.rect(r, 11.0, with_alpha(mix(CONTROL, STAR, k), a), Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    p.circle_filled(pos2(egui::lerp((r.left() + 11.0)..=(r.right() - 11.0), k), r.center().y), 8.0, with_alpha(mix(MUTED, ON_SKY, k), a));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

/// Seletor segmentado Modulação | Lamento. Cada opção leva uma amostra das duas cores do tom
/// (estrutura e acento); o realce desliza entre as opções.
fn tone_switch(ui: &mut egui::Ui, tone: &mut Tone) {
    let font = FontId::new(FS_LABEL + 1.0, theme::strong());
    let ws: Vec<f32> = Tone::ALL.iter().map(|t| ui.painter().layout_no_wrap(t.name().to_owned(), font.clone(), TEXT).size().x + 44.0).collect();
    let total = ws.iter().sum::<f32>() + 6.0;
    let (r, _) = ui.allocate_exact_size(vec2(total, 34.0), Sense::hover());
    let p = ui.painter();
    p.rect(r, 17.0, SHELL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let sel = Tone::ALL.iter().position(|t| t == tone).unwrap_or(0);
    let x_of = |i: usize| r.left() + 3.0 + ws[..i].iter().sum::<f32>();
    let sx = ui.ctx().animate_value_with_time(egui::Id::unique("tone_switch").with("tone_x"), x_of(sel), crate::motion::SETTLE);
    let sw = ui.ctx().animate_value_with_time(egui::Id::unique("tone_switch").with("tone_w"), ws[sel], crate::motion::SETTLE);
    p.rect(Rect::from_min_size(pos2(sx, r.top() + 3.0), vec2(sw, r.height() - 6.0)), 14.0, CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    for (i, t) in Tone::ALL.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(x_of(i), r.top() + 3.0), vec2(ws[i], r.height() - 6.0));
        let resp = ui.interact(cell, egui::Id::unique("tone_switch").with(("tone", i)), Sense::click());
        let on = i == sel;
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let (line, accent) = t.colors(Color32::from_rgb(0x9C, 0xC8, 0xF0));
        // Amostra: anel na cor da estrutura com o miolo no acento.
        let c = pos2(cell.left() + 17.0, cell.center().y);
        p.circle_stroke(c, 6.0, Stroke::new(1.5, with_alpha(line, if on { 0.9 } else { 0.5 })));
        p.circle_filled(c, 2.5, with_alpha(accent, if on { 1.0 } else { 0.6 }));
        p.text(pos2(cell.left() + 30.0, cell.center().y), Align2::LEFT_CENTER, t.name(), font.clone(), if on { STAR } else { mix(MUTED, TEXT, hov) });
        if resp.hovered() && !on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *tone = t;
        }
    }
}

/// Prévia ao vivo de cada fundo (versão pequena do mesmo desenho).
fn preview(p: &egui::Painter, r: Rect, mode: Mode, k: u64, intensity: f32, tone: Tone, now: f64) {
    let it = intensity.clamp(0.3, 1.0);
    match mode {
        Mode::Plain => {
            p.text(r.center(), Align2::CENTER_CENTER, "Sem fundo", FontId::proportional(FS_LABEL), FAINT);
        }
        Mode::Meridian => {
            // Holofote passeando numa curva de Lissajous, como se alguém movesse o cursor; a
            // varredura roda no mesmo ciclo de 10 s do fundo de verdade.
            let tt = now as f32;
            let spot = r.center() + vec2((tt * 0.55).sin() * r.width() * 0.30, (tt * 0.83).sin() * r.height() * 0.26);
            let tint = Color32::from_rgb(0x9C, 0xC8, 0xF0);
            backdrop::paint_meridian(p, r, k + 3, tone, tint, (it * 1.6).min(1.0), tt % 10.0 + 0.35, Some((spot, 1.0)), true);
        }
        Mode::Cymatics | Mode::Sea | Mode::Clock => {
            // Troca de figura a cada 4 s para mostrar que cada página tem a sua.
            let cycle = (now / 4.0).floor() as u64;
            let g = backdrop::grains(cycle * 31 + k, 1100);
            let t = (now % 4.0) as f32 * 1.4;
            backdrop::paint_cymatics(p, r, &g, t, STAR, 0.55 * it, 1.2);
        }
    }
}
