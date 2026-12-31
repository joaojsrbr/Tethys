//! Configurações: um índice à esquerda e as seções à direita: a agente (`agent`), a aparência, os
//! dados do jogo, a conta e a pasta (`account`) e as atualizações.

pub mod account;
#[cfg(not(target_arch = "wasm32"))]
mod agent;
#[cfg(not(target_arch = "wasm32"))]
pub use agent::dollars;
#[cfg(not(target_arch = "wasm32"))]
mod disk;

use super::*;
use crate::app::{Action, Ctx, View};
use crate::updater::Status;
use egui::{pos2, vec2, Align, Align2, FontId, Layout};

/// As seções, na ordem da página: nome no índice, o que tem nela e o nome na tela estreita (as cinco
/// têm de caber em 390 px).
const SECTIONS: [(&str, &str, &str); 5] = [
    ("Agente", "Quem pensa por ela", "Agente"),
    ("Aparência", "Tamanho e movimento", "Aparência"),
    ("Dados do jogo", "O que o sync busca", "Dados"),
    ("Conta e pasta", "O que é seu", "Conta"),
    ("Atualizações", "Versão do app", "Versão"),
];
/// Posição de "Conta e pasta", para quem chega de outra tela ([`jump`]).
pub const ACCOUNT: usize = 3;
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

fn nav_id() -> egui::Id {
    egui::Id::unique("settings_nav")
}

/// Abre a tela já na seção `i` (quem chama manda a navegação).
pub fn jump(ctx: &egui::Context, i: usize) {
    ctx.data_mut(|d| d.insert_temp(nav_id(), Nav { at: i, picked: Some(i), go: Some(i) }));
}

/// O que a tela guarda enquanto o app está aberto.
pub struct State {
    pub account: account::State,
    #[cfg(not(target_arch = "wasm32"))]
    pub agent: crate::agent::Agent,
    #[cfg(not(target_arch = "wasm32"))]
    asking: agent::Asking,
}

impl State {
    pub fn new(dir: &std::path::Path, #[cfg(not(target_arch = "wasm32"))] agent: crate::agent::Prefs) -> Self {
        Self {
            account: account::State::new(dir),
            #[cfg(not(target_arch = "wasm32"))]
            agent: crate::agent::Agent::new(dir, agent),
            #[cfg(not(target_arch = "wasm32"))]
            asking: Default::default(),
        }
    }
}

/// O que a seção Aparência mostra e que mora no app.
pub struct Look {
    pub reduce_motion: bool,
    pub scale: f32,
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State, look: &Look, sources: &mut tethys_sync::SourceSet, upd: &UpdateInfo) {
    let mut nav: Nav = ui.ctx().data(|d| d.get_temp(nav_id())).unwrap_or_default();
    let wide = ui.max_rect().width() >= 900.0;
    let m = side(ui);
    let mut pick = None;

    egui::Panel::top("settings-head").show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S5 as i8, bottom: S5 as i8 })).show(ui, |ui| {
        page_header(ui, "Configurações", "Tudo vale na hora e fica guardado neste computador.", |_| {});
        if !wide {
            ui.add_space(S3);
            egui::ScrollArea::horizontal().id_salt("settings_tabs").show(ui, |ui| {
                pick = segmented(ui, "settings", &SECTIONS.map(|s| s.2), nav.at);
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
                        0 => agent_section(ui, cx, st),
                        1 => appearance(ui, cx, look),
                        2 => data_sources(ui, cx, sources),
                        ACCOUNT => account::show(ui, cx, &mut st.account),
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
    ui.ctx().data_mut(|d| d.insert_temp(nav_id(), nav));
}

/// Índice das seções; devolve a clicada.
fn rail(ui: &mut egui::Ui, at: usize) -> Option<usize> {
    let mut out = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    for (i, (name, sub, _)) in SECTIONS.into_iter().enumerate() {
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

#[cfg(not(target_arch = "wasm32"))]
fn agent_section(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut State) {
    agent::show(ui, cx, &mut st.agent, &mut st.asking);
}

/// Na web não há cofre: a chave ficaria guardada na página.
#[cfg(target_arch = "wasm32")]
fn agent_section(ui: &mut egui::Ui, _cx: &mut Ctx, _st: &mut State) {
    section_title(ui, "Agente", "");
    group(ui, |ui, g| {
        g.row(ui, "Só no app do Windows", "Ela precisa da sua chave de um provedor de IA, e o navegador não tem um cofre para guardar a chave.", |ui| {
            if link(ui, &format!("Baixar o app {}", theme::icon::EXTERNAL_LINK)).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}/releases/latest", tethys_sync::update::REPO)));
            }
        });
    });
}

fn data_sources(ui: &mut egui::Ui, cx: &mut Ctx, sources: &mut tethys_sync::SourceSet) {
    section_title(ui, "Dados do jogo", "De onde vem o que o app mostra. A troca vale no próximo sync.");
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
            "Atributo principal e fixo de cada custo, crescimento por nível, sub-atributos e custo máximo da formação, do dump público do cliente (Arikatsu/WutheringWaves_Data, no GitHub). Usado na Oficina.",
        );
        g.toggle(
            ui,
            &mut sources.dpr_sheet,
            "Planilha da comunidade (DPR)",
            "Dano por rotação de centenas de times, medido pela comunidade na planilha DPR Calc Results: quem está no time e o total. Serve para comparar com a conta da Oficina e para sugerir times.",
        );
    });
    ui.add_space(S3);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S3, S2);
        // Fontes do último sync × escolha atual: avisa e oferece aplicar agora.
        if cx.sync.running {
            ui.add(egui::Spinner::new().size(14.0).color(SKY));
            ui.label(RichText::new("Sincronizando…").color(MUTED).size(FS_LABEL));
        } else if super::sources::changed(cx, sources) {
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

fn appearance(ui: &mut egui::Ui, cx: &mut Ctx, look: &Look) {
    use crate::app::{next_scale, scale_pct, DEFAULT_SCALE};
    section_title(ui, "Aparência", "");
    group(ui, |ui, g| {
        let keys = if cfg!(target_arch = "wasm32") { "Textos, ícones e cartões juntos." } else { "Textos, ícones e cartões juntos. No teclado: Ctrl + e Ctrl −." };
        // Os botões são pequenos: ficam ao lado também na tela estreita.
        g.line(ui, "Tamanho da interface", keys, true, |ui| {
            let (up, down) = (next_scale(look.scale, true), next_scale(look.scale, false));
            if icon_btn(ui, theme::icon::PLUS, "Aumentar", None, up.is_some()).clicked() {
                cx.actions.extend(up.map(Action::SetScale));
            }
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 28.0), Sense::hover());
            ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{:.0}%", scale_pct(look.scale)), FontId::proportional(FS_CONTROL), STAR);
            if icon_btn(ui, theme::icon::MINUS, "Diminuir", None, down.is_some()).clicked() {
                cx.actions.extend(down.map(Action::SetScale));
            }
            if (look.scale - DEFAULT_SCALE).abs() > 0.001 && pill_small(ui, "Padrão", Btn::Ghost, true).clicked() {
                cx.actions.push(Action::SetScale(DEFAULT_SCALE));
            }
        });
        let mut rm = look.reduce_motion;
        if g.toggle(ui, &mut rm, "Reduzir movimento", "Desliga transições e rolagem suave. As cenas das fichas ficam paradas.") {
            cx.actions.push(Action::ToggleReduceMotion);
        }
        if cfg!(not(target_arch = "wasm32")) {
            let mut on = crate::scene::sharp();
            if g.toggle(ui, &mut on, "Cenas em alta definição", "Baixa a imagem original da cena de cada pessoa que você abre, uma vez: de 18 a 43 MB. Desligado, a cena usa a imagem reduzida.") {
                cx.actions.push(Action::ToggleSharpScenes);
            }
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
