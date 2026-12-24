//! Configurações: um índice à esquerda e as seções à direita — aparência (fundo, com prévia ao
//! vivo), efeitos por tela, fontes de dados, movimento e atualizações.

use super::*;
use crate::app::{Action, Ctx, View};
use crate::backdrop::{self, BgSettings, Mode, Tone};
use crate::updater::Status;
use egui::{pos2, vec2, Align, Align2, FontId, Layout};

/// As seções, na ordem da página: nome no índice e o que tem nela.
const SECTIONS: [(&str, &str); 5] = [
    ("Aparência", "Fundo das telas"),
    ("Efeitos", "Por tela"),
    ("Fontes de dados", "O que o sync busca"),
    ("Movimento", "Animações"),
    ("Atualizações", "Versão do app"),
];
/// Largura do índice e da coluna das seções (linha longa demais separa o texto do controle).
const RAIL_W: f32 = 208.0;
const BODY_W: f32 = 920.0;

/// Navegação pelo índice (fica na memória do egui: vale enquanto o app está aberto).
#[derive(Clone, Copy, Default)]
struct Nav {
    /// Seção na leitura.
    at: usize,
    /// Clicada no índice: manda até a próxima rolagem (as últimas não chegam ao topo da tela).
    picked: Option<usize>,
    /// Pedido de rolagem para este quadro.
    go: Option<usize>,
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, bg: &mut BgSettings, reduce_motion: bool, sources: &mut tethys_sync::SourceSet, upd: &UpdateInfo) {
    // Fundos que saíram (Mar, Relógio) viram Cimática.
    if matches!(bg.mode, Mode::Sea | Mode::Clock) {
        bg.mode = Mode::Cymatics;
    }
    let nav_id = egui::Id::unique("settings_nav");
    let mut nav: Nav = ui.ctx().data(|d| d.get_temp(nav_id)).unwrap_or_default();
    let wide = ui.max_rect().width() >= 900.0;
    let m = side(ui);
    let mut pick = None;

    egui::Panel::top("settings-head").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: S5 as i8 })).show(ui, |ui| {
        page_header(ui, "Configurações", "Tudo vale na hora e fica guardado neste computador.", |_| {});
        if !wide {
            ui.add_space(S3);
            egui::ScrollArea::horizontal().id_salt("settings_tabs").show(ui, |ui| {
                pick = segmented(ui, "settings", &SECTIONS.map(|s| s.0), nav.at);
            });
        }
    });
    if wide {
        egui::Panel::left("settings-rail").resizable(false).show_separator_line(false).exact_size(RAIL_W + m as f32).frame(egui::Frame::new().inner_margin(egui::Margin { left: m, right: 0, top: 0, bottom: 0 })).show(ui, |ui| {
            pick = rail(ui, nav.at);
        });
    }
    if let Some(i) = pick {
        nav = Nav { at: i, picked: Some(i), go: Some(i) };
    }

    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
        let mut tops = [0.0f32; SECTIONS.len()];
        let go = nav.go.take();
        let view_top = ui.max_rect().top();
        let out = egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: if wide { S5 as i8 } else { m }, right: m, top: 0, bottom: 48 }).show(ui, |ui| {
                ui.set_width(ui.available_width().min(BODY_W));
                for (i, top) in tops.iter_mut().enumerate() {
                    if i > 0 {
                        ui.add_space(S5 + S2);
                    }
                    let at = ui.cursor().min;
                    *top = at.y;
                    if go == Some(i) {
                        ui.scroll_to_rect(Rect::from_min_size(at, vec2(1.0, 1.0)), Some(Align::TOP));
                    }
                    match i {
                        0 => appearance(ui, bg),
                        1 => effects(ui, bg),
                        2 => data_sources(ui, cx, sources),
                        3 => motion(ui, cx, reduce_motion),
                        _ => updates(ui, cx, upd),
                    }
                }
            });
        });
        // A seção na leitura: a última cujo título já passou do topo (ou a última, no fim da página).
        if pick.is_none() && ui.input(|i| i.smooth_scroll_delta().y != 0.0 || i.pointer.any_down()) {
            nav.picked = None;
        }
        let off = out.state.clamped_offset().y;
        let end = off > 0.0 && off + out.inner_rect.height() >= out.content_size.y - 1.0;
        let passed = tops.iter().rposition(|t| *t <= view_top + 80.0).unwrap_or(0);
        nav.at = nav.picked.unwrap_or(if end { SECTIONS.len() - 1 } else { passed });
    });
    ui.ctx().data_mut(|d| d.insert_temp(nav_id, nav));
}

/// Índice das seções; devolve a clicada.
fn rail(ui: &mut egui::Ui, at: usize) -> Option<usize> {
    let mut out = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    for (i, (name, sub)) in SECTIONS.into_iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == at, name));
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), i == at, crate::motion::SETTLE);
        let p = ui.painter();
        p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.03 * hov + 0.07 * on));
        p.text(pos2(r.left() + S3, r.center().y - 8.0), Align2::LEFT_CENTER, name, FontId::proportional(FS_CONTROL), mix(mix(MUTED, TEXT, hov), STAR, on));
        p.text(pos2(r.left() + S3, r.center().y + 9.0), Align2::LEFT_CENTER, sub, FontId::proportional(FS_LABEL), FAINT);
        if resp.clicked() {
            out = Some(i);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Seções
// ---------------------------------------------------------------------------

fn appearance(ui: &mut egui::Ui, bg: &mut BgSettings) {
    section_title(ui, "Aparência", "O fundo fica atrás do conteúdo em todas as telas. É ambiente: nada nele é dado do jogo.");
    let gap = S3;
    // Os cards dividem a largura toda (três por linha; dois na tela estreita).
    let per = if ui.available_width() >= 640.0 { 3.0 } else { 2.0 };
    let cw = ((ui.available_width() - gap * (per - 1.0)) / per - 0.5).floor();
    let ph = (cw * 0.5).round().min(150.0);
    // Altura pelo texto mais longo: nada fica cortado.
    let text_h = Mode::ALL.iter().map(|m| ui.painter().layout(m.about().to_owned(), FontId::proportional(FS_LABEL), MUTED, cw - 2.0 * S3).size().y).fold(0.0, f32::max);
    let ch = 6.0 + ph + S3 + 20.0 + text_h + S3;
    let reduced = theme::reduced(ui.ctx());
    // Com "Reduzir movimento" a prévia fica parada, como o fundo de verdade.
    let now = if reduced { 2.0 } else { ui.input(|i| i.time) };
    let mut seen = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for (k, mode) in Mode::ALL.into_iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(cw, ch), Sense::click());
            let sel = bg.mode == mode;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, sel, mode.name()));
            if !ui.is_rect_visible(rect) {
                continue;
            }
            seen = true;
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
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
                theme::paint_icon(ui.painter(), c, theme::icon::CHECK, 11.0, ON_SKY);
            }
            crate::motion::focus_ring(ui, &resp, rect, R_PANEL);
            if resp.clicked() {
                bg.mode = mode;
            }
        }
    });
    if seen && !reduced {
        crate::motion::ambient(ui.ctx(), 33);
    }
    // Intensidade vale para os fundos desenhados; com Liso o controle não teria efeito.
    if bg.mode == Mode::Plain {
        return;
    }
    ui.add_space(S4);
    group(ui, |ui, g| {
        if bg.mode == Mode::Meridian {
            g.row(ui, "Tom", "Modulação: aço frio que puxa a cor do elemento da página. Lamento: cinza rosado com acento carmim.", |ui| {
                tone_switch(ui, &mut bg.tone);
            });
        }
        g.row(ui, "Intensidade", "Quanto o fundo aparece atrás das telas.", |ui| {
            let mut pct = (bg.intensity * 100.0).round();
            if ui.add(egui::Slider::new(&mut pct, 30.0..=100.0).suffix("%").step_by(5.0).fixed_decimals(0)).changed() {
                bg.intensity = pct / 100.0;
            }
        });
    });
}

fn effects(ui: &mut egui::Ui, bg: &mut BgSettings) {
    section_title(ui, "Efeitos por tela", "Somam ao fundo escolhido acima.");
    group(ui, |ui, g| {
        g.toggle(ui, &mut bg.sky_home, "Céu do Tethys no Início", "Cada Resonator vira uma estrela: lançamento na horizontal, elemento na altura. Clique para abrir.");
    });
}

fn data_sources(ui: &mut egui::Ui, cx: &mut Ctx, sources: &mut tethys_sync::SourceSet) {
    section_title(ui, "Fontes de dados", "De onde vem o arquivo. A troca vale no próximo sync.");
    group(ui, |ui, g| {
        g.row(ui, "Encore API", "Base do arquivo: nomes e textos em português, imagens, kits, custos, armas, Echoes e inimigos.", |ui| {
            ui.label(RichText::new("sempre ligada").color(FAINT).size(FS_LABEL));
        });
        g.toggle(
            ui,
            &mut sources.nanoka,
            "Nanoka",
            "Complementa a Encore com dados extraídos do jogo: armas recomendadas de cada Resonator, EXP por nível e EXP das poções (para a Mesa de farm). Só números, sem português; usa a versão publicada do jogo.",
        );
        g.toggle(
            ui,
            &mut sources.kuro_guides,
            "Guias oficiais (Kuro)",
            "Equipes e builds recomendadas nos guias da plataforma oficial da Kuro: a equipe e a build do guia mais curtido e em quantos guias cada colega aparece. Só ids, números, nomes de atributo e o autor do guia.",
        );
        g.toggle(
            ui,
            &mut sources.echo_tables,
            "Tabelas do jogo (sistema de ecos)",
            "Atributo principal e fixo de cada custo, crescimento por nível, sub-atributos e custo máximo da formação, do dump público do cliente (Arikatsu/WutheringWaves_Data, no GitHub). Usado em Builds.",
        );
    });
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        // Fontes do último sync × escolha atual: avisa e oferece aplicar agora.
        let used: Vec<&str> = cx.store.library.as_ref().map(|l| l.meta.sources.iter().map(|s| s.id.as_str()).collect()).unwrap_or_default();
        let differs = used.contains(&"nanoka") != sources.nanoka || used.contains(&"kuro_guides") != sources.kuro_guides || used.contains(&"echo_tables") != sources.echo_tables;
        if cx.sync.running {
            ui.add(egui::Spinner::new().size(14.0).color(SKY));
            ui.label(RichText::new("Sincronizando…").color(MUTED).size(FS_LABEL));
        } else if !used.is_empty() && differs {
            if pill_small(ui, &with_icon(theme::icon::REFRESH, "Sincronizar agora"), Btn::Primary, true).clicked() {
                cx.actions.push(Action::Sync { force_assets: false });
            }
            ui.label(RichText::new("O arquivo atual foi feito com outra escolha de fontes.").color(MUTED).size(FS_LABEL));
        }
        if link(ui, &format!("Ver o arquivo em Fontes de dados {}", theme::icon::ARROW_RIGHT)).clicked() {
            cx.actions.push(Action::Go(View::Sources));
        }
    });
}

fn motion(ui: &mut egui::Ui, cx: &mut Ctx, reduce_motion: bool) {
    section_title(ui, "Movimento", "");
    group(ui, |ui, g| {
        let mut rm = reduce_motion;
        if g.toggle(ui, &mut rm, "Reduzir movimento", "Desliga animações do fundo, transições e rolagem suave. Os fundos ficam parados.") {
            cx.actions.push(Action::ToggleReduceMotion);
        }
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
    let off = matches!(u.status, Status::Off(_));
    let about = if off { "Novas versões saem no GitHub do TETHYS." } else { "Novas versões saem no GitHub do TETHYS. O app baixa em segundo plano e só troca quando você pedir." };
    section_title(ui, "Atualizações", about);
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
    group(ui, |ui, g| {
        g.row(ui, &format!("TETHYS {version} · {}", u.kind), &sub, |ui| {
            // Direita para a esquerda: a ação principal fica na ponta.
            match &u.status {
                Status::Ready(_) => {
                    if pill_small(ui, "Reiniciar e atualizar", Btn::Primary, true).clicked() {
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
                    if pill_small(ui, "Verificar agora", Btn::Ghost, true).clicked() {
                        cx.actions.push(Action::CheckUpdate);
                    }
                }
            }
            if pill_small(ui, "Ver novidades", Btn::Ghost, true).clicked() {
                cx.actions.push(Action::Go(View::News));
            }
        });
        if !off {
            let mut auto = u.auto;
            if g.toggle(ui, &mut auto, "Verificar automaticamente", "Ao abrir e a cada 6 horas com o app aberto. Ao fechar o app com uma versão pronta, ela é aplicada sem reabrir.") {
                cx.actions.push(Action::SetUpdateAuto(auto));
            }
        }
    });
    for (msg, color) in [(u.notice.as_deref(), SIGNAL), (u.error.as_deref(), LAMENT)] {
        if let Some(m) = msg {
            ui.add_space(S2);
            ui.label(RichText::new(m).color(color).size(FS_LABEL));
        }
    }
}

// ---------------------------------------------------------------------------
// Linhas
// ---------------------------------------------------------------------------

/// Um painel com as linhas de uma seção, separadas por um fio.
fn group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui, &mut Group)) {
    theme::panel_frame().inner_margin(egui::Margin::symmetric(S4 as i8, 0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui, &mut Group { n: 0 });
    });
}

struct Group {
    n: usize,
}

impl Group {
    fn row(&mut self, ui: &mut egui::Ui, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) {
        self.line(ui, title, sub, false, add);
    }

    /// Linha com interruptor; devolve true se mudou.
    fn toggle(&mut self, ui: &mut egui::Ui, on: &mut bool, title: &str, sub: &str) -> bool {
        let mut changed = false;
        self.line(ui, title, sub, true, |ui| changed = switch(ui, on));
        changed
    }

    /// Título e explicação à esquerda, controle à direita. O controle entra primeiro e o texto
    /// quebra no que sobra (nunca passa por baixo dele). Em tela estreita, um controle largo
    /// (`small` falso) desce para uma linha própria.
    fn line(&mut self, ui: &mut egui::Ui, title: &str, sub: &str, small: bool, add: impl FnOnce(&mut egui::Ui)) {
        if self.n > 0 {
            let r = ui.available_rect_before_wrap();
            ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
        }
        self.n += 1;
        ui.add_space(S3);
        let text = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).color(STAR).size(FS_CONTROL));
            ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
        };
        if theme::compact(ui.ctx()) && !small {
            text(ui);
            ui.add_space(S2);
            ui.horizontal_wrapped(add);
        } else {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = S2;
                    add(ui);
                    ui.add_space(S4);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.set_width(ui.available_width());
                        text(ui);
                    });
                });
            });
        }
        ui.add_space(S3);
    }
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
    let x_of = |i: usize| 3.0 + ws[..i].iter().sum::<f32>();
    // Relativo ao controle: mudar a largura da janela não faz o realce correr atrás.
    let sx = r.left() + ui.ctx().animate_value_with_time(egui::Id::unique("tone_switch").with("tone_x"), x_of(sel), crate::motion::SETTLE);
    let sw = ui.ctx().animate_value_with_time(egui::Id::unique("tone_switch").with("tone_w"), ws[sel], crate::motion::SETTLE);
    p.rect(Rect::from_min_size(pos2(sx, r.top() + 3.0), vec2(sw, r.height() - 6.0)), 14.0, CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
    for (i, t) in Tone::ALL.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(r.left() + x_of(i), r.top() + 3.0), vec2(ws[i], r.height() - 6.0));
        let resp = ui.interact(cell, egui::Id::unique("tone_switch").with(("tone", i)), Sense::click());
        let on = i == sel;
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let (line, accent) = t.colors(Color32::from_rgb(0x9C, 0xC8, 0xF0));
        // Amostra: anel na cor da estrutura com o miolo no acento.
        let c = pos2(cell.left() + 17.0, cell.center().y);
        p.circle_stroke(c, 6.0, Stroke::new(1.5, with_alpha(line, if on { 0.9 } else { 0.5 })));
        p.circle_filled(c, 2.5, with_alpha(accent, if on { 1.0 } else { 0.6 }));
        p.text(pos2(cell.left() + 30.0, cell.center().y), Align2::LEFT_CENTER, t.name(), font.clone(), if on { STAR } else { mix(MUTED, TEXT, hov) });
        crate::motion::focus_ring(ui, &resp, cell, 14);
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
