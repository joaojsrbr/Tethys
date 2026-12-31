//! A agente nas Configurações: quem pensa por ela (os provedores, com a ligação, o modelo, o custo e
//! o teste do escolhido) e o que pode sair deste computador.
//!
//! A tela nunca segura a chave: o texto colado vai para o cofre e é apagado do campo. Os pedidos
//! rodam em [`Job`], e a tela só olha se terminaram.

use super::super::calc::bits;
use super::super::*;
use super::{group, Group};
use crate::agent::{self, Agent, Limit, Picked};
use crate::app::Ctx;
use egui::{pos2, vec2, TextEdit};
use std::collections::BTreeMap;
use tethys_agent::probe::{self, Proof};
use tethys_agent::usage::{unit, Unit};
use tethys_agent::{check_address, suggested, vault, Fault, Job, Model, Poll, Provider, Secret};

type Listing = Job<Result<Vec<Model>, Fault>>;
type Testing = Job<Result<Proof, Fault>>;

/// O que está em andamento ou digitado. Some com o app; as escolhas ficam em [`Agent::prefs`].
#[derive(Default)]
pub struct Asking {
    /// Há chave no cofre? Lido uma vez, na primeira vez que a seção aparece.
    keys: Option<BTreeMap<Provider, bool>>,
    /// O cofre não respondeu.
    vault: Option<Fault>,
    key: String,
    address: String,
    address_error: Option<Fault>,
    /// Trocando a ligação do "Outro".
    editing: bool,
    /// Pediu para apagar a chave: falta confirmar.
    forgetting: bool,
    lists: BTreeMap<Provider, Vec<Model>>,
    list_error: BTreeMap<Provider, Fault>,
    listing: Option<(Provider, Listing)>,
    query: String,
    /// A lista acabou de abrir: a busca pega o foco.
    opened: bool,
    /// O teste em andamento, com o modelo dele.
    testing: Option<(Provider, String, Testing)>,
    results: BTreeMap<Provider, Result<Proof, Fault>>,
}

impl Asking {
    fn has_key(&self, p: Provider) -> bool {
        self.keys.as_ref().is_some_and(|k| k.get(&p).copied().unwrap_or(false))
    }

    /// Dá para falar com ele: tem endereço e, se precisa, chave.
    fn linked(&self, ag: &Agent, p: Provider) -> bool {
        (p.address().is_some() || !ag.prefs.get(p).address.is_empty()) && (!p.needs_key() || self.has_key(p))
    }

    fn read_keys(&mut self) {
        if self.keys.is_some() {
            return;
        }
        let mut keys = BTreeMap::new();
        for p in Provider::ALL.into_iter().filter(|p| p.takes_key()) {
            match vault::get(p) {
                Ok(k) => {
                    keys.insert(p, k.is_some());
                }
                Err(e) => self.vault = Some(e),
            }
        }
        self.keys = Some(keys);
    }

    /// Recebe o que terminou.
    fn poll(&mut self, ag: &mut Agent) {
        if let Some((p, job)) = &self.listing {
            let p = *p;
            let out = match job.poll() {
                Poll::Pending => None,
                Poll::Ready(r) => Some(r),
                Poll::Gone => Some(Err(Fault::BadReply)),
            };
            if let Some(r) = out {
                self.listing = None;
                match r {
                    Ok(list) => {
                        if let Some(m) = suggested(p, &list).filter(|_| ag.prefs.get(p).model.is_none()) {
                            ag.prefs.pick(p, picked(m));
                        }
                        self.lists.insert(p, list);
                    }
                    Err(e) => {
                        self.list_error.insert(p, e);
                    }
                }
            }
        }
        if let Some((p, model, job)) = &self.testing {
            let p = *p;
            let out = match job.poll() {
                Poll::Pending => None,
                Poll::Ready(r) => Some(r),
                Poll::Gone => Some(Err(Fault::BadReply)),
            };
            if let Some(r) = out {
                if ag.prefs.get(p).model.is_some_and(|m| m.id == *model) {
                    ag.prefs.of(p).proven = r.as_ref().is_ok_and(|r| r.consults);
                    self.results.insert(p, r);
                }
                self.testing = None;
            }
        }
    }

    fn list(&mut self, ctx: &egui::Context, ag: &Agent, p: Provider) {
        self.list_error.remove(&p);
        let (ctx, address) = (ctx.clone(), ag.prefs.get(p).address);
        let job = Job::start(move || ctx.request_repaint(), move |_| async move { tethys_agent::models(&agent::link(p, &address)?).await });
        self.listing = Some((p, job));
    }

    fn test(&mut self, ctx: &egui::Context, ag: &Agent, p: Provider, model: String, count: usize) {
        self.results.remove(&p);
        let (ctx, s, ledger, m) = (ctx.clone(), ag.prefs.get(p), ag.ledger.clone(), model.clone());
        let job = Job::start(move || ctx.request_repaint(), move |stop| async move { probe::run(&agent::link(p, &s.address)?, &m, count, &ledger, s.limit.value(p), &stop).await });
        self.testing = Some((p, model, job));
    }

    /// A ligação mudou: o que se sabia dela não vale mais.
    fn relink(&mut self, ag: &mut Agent, p: Provider) {
        ag.prefs.of(p).proven = false;
        self.lists.remove(&p);
        self.list_error.remove(&p);
        self.results.remove(&p);
        self.listing.take_if(|l| l.0 == p);
        self.testing.take_if(|t| t.0 == p);
    }

    /// Guarda a chave colada e já busca a lista, que confere se ela vale.
    fn save_key(&mut self, ctx: &egui::Context, ag: &mut Agent, p: Provider) {
        let Some(key) = Secret::new(&std::mem::take(&mut self.key)) else { return };
        self.vault = vault::set(p, &key).err();
        if self.vault.is_none() {
            self.keys.get_or_insert_default().insert(p, true);
            self.relink(ag, p);
            self.list(ctx, ag, p);
        }
    }

    fn forget_key(&mut self, ag: &mut Agent, p: Provider) {
        self.forgetting = false;
        self.vault = vault::forget(p).err();
        if self.vault.is_none() {
            self.keys.get_or_insert_default().insert(p, false);
            self.relink(ag, p);
        }
    }

    /// Guarda o endereço do "Outro". A chave guardada era do endereço antigo: não vai para o novo.
    fn save_address(&mut self, ctx: &egui::Context, ag: &mut Agent) {
        let p = Provider::Other;
        match check_address(&self.address) {
            Ok(a) => {
                self.address_error = None;
                let old = std::mem::replace(&mut ag.prefs.of(p).address, a.clone());
                if old != a && self.has_key(p) {
                    self.forget_key(ag, p);
                }
                if self.vault.is_some() {
                    return;
                }
                self.editing = false;
                self.relink(ag, p);
                self.save_key(ctx, ag, p);
                if self.listing.is_none() && self.vault.is_none() {
                    self.list(ctx, ag, p);
                }
            }
            Err(e) => self.address_error = Some(e),
        }
    }
}

fn picked(m: &Model) -> Picked {
    Picked { id: m.id.clone(), name: m.name.clone().unwrap_or_else(|| m.id.clone()) }
}

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, ag: &mut Agent, st: &mut Asking) {
    st.read_keys();
    st.poll(ag);
    section_title(ui, "Quem pensa por ela", "O provedor de IA que vai responder pela agente. Ligue, teste e converse na Cabine da Náia.");
    cards(ui, ag, st);
    ui.add_space(S3);
    let p = ag.prefs.provider;
    group(ui, |ui, g| {
        connection(ui, g, ag, st, p);
        model(ui, g, ag, st, p);
        cost(ui, g, ag, p);
        test(ui, g, cx, ag, st, p);
    });
    ui.add_space(S5);
    section_title(ui, "O que pode sair daqui", "Ela só manda ao provedor o que a pergunta precisa.");
    group(ui, |ui, g| {
        let quiet = |t: &'static str| move |ui: &mut egui::Ui| drop(ui.label(RichText::new(t).color(MUTED).size(FS_LABEL)));
        g.line(ui, "Build, time, farm e quem você tem", "O que você montou ou marcou no app.", true, quiet("Quando a pergunta precisa"));
        g.line(ui, "Pity e histórico de convocações", "As contagens que o app já mostra no Convene.", true, quiet("Só o resumo"));
        g.line(ui, "UID e link de convocações", "O link dá acesso ao seu histórico: não entra na conversa.", true, |ui| drop(ui.label(theme::ic(theme::icon::LOCK, "Nunca", FS_LABEL, Some(STAR)))));
    });
}

// ---------------------------------------------------------------------------
// Provedores
// ---------------------------------------------------------------------------

/// A situação de um provedor, em duas palavras.
fn state_of(ag: &Agent, st: &Asking, p: Provider) -> &'static str {
    let s = ag.prefs.get(p);
    if p.address().is_none() && s.address.is_empty() {
        "Falta o endereço"
    } else if !st.linked(ag, p) {
        "Falta a chave"
    } else if s.model.is_none() {
        "Falta o modelo"
    } else if !s.proven {
        "Falta testar"
    } else {
        "Pronto"
    }
}

fn cards(ui: &mut egui::Ui, ag: &mut Agent, st: &mut Asking) {
    let w = ui.available_width();
    let cols = if w >= 520.0 { 3 } else { 2 };
    let cw = ((w - S2 * (cols as f32 - 1.0)) / cols as f32).floor();
    let mut pick = None;
    ui.spacing_mut().item_spacing = vec2(S2, S2);
    for row in Provider::ALL.chunks(cols) {
        ui.horizontal(|ui| {
            for p in row.iter().copied() {
                let on = ag.prefs.provider == p;
                let state = state_of(ag, st, p);
                let (r, resp) = ui.allocate_exact_size(vec2(cw, 54.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, format!("{}: {state}", p.name())));
                ui.painter().rect_filled(r, R_PANEL, PANEL);
                let hov = bits::wash(ui, &resp, r, on);
                let line = ui.ctx().animate_bool_with_time(resp.id.with("line"), on, crate::motion::QUICK);
                let pt = ui.painter();
                pt.rect_stroke(r, R_CONTROL, Stroke::new(1.0, mix(mix(LINE, LINE_STRONG, hov), MUTED, line)), egui::StrokeKind::Inside);
                let ready = state == "Pronto";
                let room = r.width() - 2.0 * S3 - if ready { 20.0 } else { 0.0 };
                text_elided(pt, pos2(r.left() + S3, r.top() + 9.0), p.name(), bits::sans(FS_CONTROL), if on { STAR } else { TEXT }, room);
                text_elided(pt, pos2(r.left() + S3, r.top() + 28.0), state, bits::sans(FS_LABEL), if ready { TEXT } else { FAINT }, room);
                if ready {
                    theme::paint_icon(pt, pos2(r.right() - S3 - 7.0, r.center().y), theme::icon::CIRCLE_CHECK, 15.0, CALM);
                }
                if resp.clicked() && !on {
                    pick = Some(p);
                }
            }
        });
    }
    if let Some(p) = pick {
        ag.prefs.provider = p;
        // O que estava digitado era para o outro.
        (st.key, st.address, st.query) = Default::default();
        (st.editing, st.forgetting, st.address_error) = Default::default();
    }
}

/// Um recado embaixo da linha, com o ícone do tom dele.
fn note(ui: &mut egui::Ui, glyph: &str, text: &str, color: Color32) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
        theme::paint_icon(ui.painter(), r.center(), glyph, 14.0, color);
        ui.add(egui::Label::new(RichText::new(text).color(color).size(FS_LABEL)).wrap());
    });
    ui.add_space(S3);
}

// ---------------------------------------------------------------------------
// Conexão
// ---------------------------------------------------------------------------

fn open(ui: &mut egui::Ui, text: &str, url: &str) {
    if link(ui, &format!("{text} {}", theme::icon::EXTERNAL_LINK)).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// "api.openai.com", de um endereço inteiro.
fn host(address: &str) -> &str {
    address.split("://").nth(1).unwrap_or(address).split('/').next().unwrap_or(address)
}

fn connection(ui: &mut egui::Ui, g: &mut Group, ag: &mut Agent, st: &mut Asking, p: Provider) {
    let address = p.address().map(str::to_owned).unwrap_or_else(|| ag.prefs.get(p).address);
    if p == Provider::Ollama {
        g.row(ui, "Conexão", &format!("Fala com o Ollama aberto neste computador, em {}. Não precisa de chave.", host(&address)), |ui| open(ui, "Baixar o Ollama", "https://ollama.com/download"));
        return;
    }
    let editing = if p == Provider::Other { st.editing || address.is_empty() } else { !st.has_key(p) };
    if editing {
        edit(ui, g, ag, st, p, &address);
    } else {
        let kept = st.has_key(p);
        let sub = if kept { format!("A sua chave só vai para {}.", host(&address)) } else { format!("Fala com {}, sem chave.", host(&address)) };
        g.row(ui, "Conexão", &sub, |ui| {
            if st.forgetting {
                // "Cancelar" fica onde estava "Apagar chave": clique duplo não apaga.
                if pill_small(ui, "Cancelar", Btn::Ghost, true).clicked() {
                    st.forgetting = false;
                }
                if pill_small(ui, "Apagar", Btn::Primary, true).clicked() {
                    st.forget_key(ag, p);
                }
                ui.label(RichText::new("Apagar a chave deste computador?").color(TEXT).size(FS_LABEL));
                return;
            }
            if kept && pill_small(ui, "Apagar chave", Btn::Ghost, true).clicked() {
                st.forgetting = true;
            }
            if p == Provider::Other && pill_small(ui, "Trocar", Btn::Ghost, true).clicked() {
                st.editing = true;
                st.address = address.clone();
            }
            if kept {
                ui.label(theme::ic(theme::icon::LOCK, "Chave guardada no Windows", FS_LABEL, Some(MUTED)));
            }
        });
    }
    if let Some(e) = &st.vault {
        note(ui, theme::icon::CIRCLE_X, &e.to_string(), LAMENT);
    }
}

fn edit(ui: &mut egui::Ui, g: &mut Group, ag: &mut Agent, st: &mut Asking, p: Provider, address: &str) {
    let other = p == Provider::Other;
    let sub = if other {
        "Qualquer serviço que fale o formato da OpenAI. A chave, se houver, fica no cofre do Windows e só vai para este endereço.".to_owned()
    } else {
        format!("Cole a chave da sua conta. Ela fica no cofre do Windows, nunca em arquivo, e só vai para {}.", host(address))
    };
    g.row(ui, "Conexão", &sub, |ui| {
        if let Some(url) = p.key_page() {
            open(ui, "Criar uma chave", url);
        }
    });
    let mut save = false;
    let field = |ui: &mut egui::Ui, text: &mut String, hint: &str, hide: bool, w: f32| {
        let r = ui.add(TextEdit::singleline(text).id(egui::Id::unique(("agent_field", p, hide))).password(hide).hint_text(hint).margin(egui::Margin::symmetric(S2 as i8, 6)).desired_width(w));
        r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
    };
    // Lado a lado quando cabem; na tela estreita, um embaixo do outro.
    let w = ui.available_width();
    let wide = w >= 640.0;
    let add = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        let each = if !wide { w } else if other { (w - 200.0) / 2.0 } else { 420.0 };
        if other {
            save |= field(ui, &mut st.address, "https://servico.com/v1", false, each);
        }
        save |= field(ui, &mut st.key, if other { "Chave, se o serviço pedir" } else { "Cole a chave aqui" }, true, each);
        let ready = if other { !st.address.trim().is_empty() } else { !st.key.trim().is_empty() };
        let mut btns = |ui: &mut egui::Ui| {
            save |= pill_small(ui, "Guardar", Btn::Primary, ready).clicked();
            if st.editing && pill_small(ui, "Cancelar", Btn::Ghost, true).clicked() {
                st.editing = false;
                st.address_error = None;
                (st.key, st.address) = Default::default();
            }
        };
        if wide {
            btns(ui);
        } else {
            ui.horizontal(btns);
        }
        save &= ready;
    };
    if wide {
        ui.horizontal(add);
    } else {
        ui.vertical(add);
    }
    ui.add_space(S3);
    if save {
        if other {
            st.save_address(ui.ctx(), ag);
        } else {
            st.save_key(ui.ctx(), ag, p);
        }
    }
    if let Some(e) = &st.address_error {
        note(ui, theme::icon::CIRCLE_X, &e.to_string(), LAMENT);
    }
}

// ---------------------------------------------------------------------------
// Modelo
// ---------------------------------------------------------------------------

/// Modelos com que a Anthropic exige guardar a conversa por 30 dias.
fn keeps_30_days(p: Provider, model: &str) -> bool {
    p == Provider::Anthropic && (model.starts_with("claude-opus-5-6") || model.starts_with("claude-fable-5"))
}

fn model(ui: &mut egui::Ui, g: &mut Group, ag: &mut Agent, st: &mut Asking, p: Provider) {
    let linked = st.linked(ag, p);
    let now = ag.prefs.get(p).model;
    let sub = match &now {
        Some(m) if keeps_30_days(p, &m.id) => "A lista vem do próprio provedor. Com este modelo, a Anthropic guarda a conversa por 30 dias.",
        _ => "A lista vem do próprio provedor.",
    };
    g.row(ui, "Modelo", sub, |ui| {
        let name: String = now.as_ref().map_or("Escolher modelo".into(), |m| if m.name.chars().count() > 34 { m.name.chars().take(33).chain(['…']).collect() } else { m.name.clone() });
        let b = pill_small(ui, &format!("{name} {}", theme::icon::CHEVRON_DOWN), Btn::Ghost, linked);
        if b.clicked() {
            st.opened = true;
            if !st.lists.contains_key(&p) && st.listing.is_none() {
                st.list(ui.ctx(), ag, p);
            }
        }
        if st.listing.as_ref().is_some_and(|l| l.0 == p) {
            ui.add(egui::Spinner::new().size(14.0).color(STAR));
        }
        egui::Popup::menu(&b).align(egui::RectAlign::BOTTOM_END).width(320.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(320.0);
            if let Some(m) = menu(ui, st, p, now.as_ref()) {
                ag.prefs.pick(p, m);
                st.results.remove(&p);
                st.query.clear();
                ui.close();
            } else if st.list_error.contains_key(&p) && pill_small(ui, &with_icon(theme::icon::REFRESH, "Tentar de novo"), Btn::Ghost, true).clicked() {
                st.list(ui.ctx(), ag, p);
            }
        });
    });
    if let Some(e) = st.list_error.get(&p) {
        note(ui, theme::icon::CIRCLE_X, &e.to_string(), LAMENT);
    }
}

/// Todas as palavras de `q` (já sem acento) aparecem no nome ou no código, em qualquer ordem.
fn matches(m: &Model, q: &str) -> bool {
    let all = fold(&format!("{} {}", m.id, m.name.as_deref().unwrap_or_default()));
    q.split_whitespace().all(|w| all.contains(w))
}

/// A lista com busca; devolve o escolhido. O nome digitado também vale: há serviço que não lista.
fn menu(ui: &mut egui::Ui, st: &mut Asking, p: Provider, now: Option<&Picked>) -> Option<Picked> {
    let mut out = None;
    let field = search_field(ui, &mut st.query, "Nome do modelo", 320.0);
    if std::mem::take(&mut st.opened) {
        field.request_focus();
    }
    ui.add_space(S1);
    let typed = st.query.trim();
    let q = fold(typed);
    let list = st.lists.get(&p).map(Vec::as_slice).unwrap_or_default();
    let shown: Vec<&Model> = list.iter().filter(|m| matches(m, &q)).collect();
    ui.spacing_mut().item_spacing.y = 0.0;
    const ROW: f32 = 32.0;
    let row = |ui: &mut egui::Ui, text: &str, on: bool| {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
        let hov = bits::wash(ui, &resp, r, on);
        text_elided(ui.painter(), pos2(r.left() + S2, r.center().y - 8.0), text, bits::sans(FS_CONTROL), mix(TEXT, STAR, hov), r.width() - S2 - 28.0);
        if on {
            theme::paint_icon(ui.painter(), pos2(r.right() - 14.0, r.center().y), theme::icon::CHECK, 14.0, STAR);
        }
        resp.clicked()
    };
    if !shown.is_empty() {
        egui::ScrollArea::vertical().id_salt("agent_models").max_height(ROW * 8.0).min_scrolled_height(ROW * shown.len().min(8) as f32).show_rows(ui, ROW, shown.len(), |ui, range| {
            for m in &shown[range] {
                let one = picked(m);
                if row(ui, &one.name, now.is_some_and(|n| n.id == m.id)) {
                    out = Some(one);
                }
            }
        });
    } else if typed.is_empty() {
        let text = if st.listing.is_some() { "Buscando a lista…" } else if st.list_error.contains_key(&p) { "A lista não veio. Dá para digitar o nome do modelo." } else { "O provedor não listou nenhum modelo. Digite o nome dele." };
        ui.add(egui::Label::new(RichText::new(text).color(MUTED).size(FS_LABEL)).wrap());
        ui.add_space(S2);
    }
    if !typed.is_empty() && !list.iter().any(|m| m.id == typed) && row(ui, &format!("Usar “{typed}”"), false) {
        out = Some(Picked { id: typed.to_owned(), name: typed.to_owned() });
    }
    out
}

// ---------------------------------------------------------------------------
// Custo
// ---------------------------------------------------------------------------

pub fn dollars(v: f64) -> String {
    if v > 0.0 && v < 0.01 { "menos de US$ 0,01".into() } else { format!("US$ {v:.2}").replace('.', ",") }
}

fn cost(ui: &mut egui::Ui, g: &mut Group, ag: &mut Agent, p: Provider) {
    let who = match p {
        Provider::Anthropic => "Cobrado pelo uso, na sua conta da Anthropic.",
        Provider::OpenAi => "Cobrado pelo uso, na sua conta da OpenAI.",
        Provider::Gemini => "Depende do plano da sua conta do Google.",
        Provider::OpenRouter => "Depende do modelo, na sua conta do OpenRouter.",
        Provider::Ollama => "Sem cobrança: o modelo roda na sua placa de vídeo ou no processador.",
        Provider::Other => "Depende do serviço.",
    };
    let spent = ag.ledger.spent(p);
    let about = if spent.about { "cerca de " } else { "" };
    let sub = match unit(p) {
        Unit::Free => who.to_owned(),
        Unit::Dollars => format!("{who} Neste mês: {about}{}.", dollars(spent.usd)),
        Unit::Tokens => format!("{who} O app não sabe o preço: o limite é em tokens. Neste mês: {about}{}.", plural(spent.tokens.total() as i64, "token", "tokens")),
    };
    let steps = agent::steps(p);
    if steps.is_empty() {
        g.row(ui, "Custo", &sub, |_| {});
        return;
    }
    let limit = ag.prefs.get(p).limit.value(p);
    g.row(ui, "Limite por mês", &sub, |ui| {
        let names: Vec<&str> = steps.iter().map(|s| s.1).chain(["Sem limite"]).collect();
        let sel = match limit {
            None => Some(steps.len()),
            Some(v) => steps.iter().position(|s| s.0 == v),
        };
        let c = Choice { id: p.slug(), labels: &names, sel, height: 28.0, size: FS_LABEL, ..Default::default() };
        if let Some(i) = choice(ui, &c) {
            ag.prefs.of(p).limit = steps.get(i).map_or(Limit::Off, |s| Limit::Until(s.0));
        }
    });
    if spent.over(p, limit) {
        note(ui, theme::icon::ALERT, "O limite deste mês acabou. Ela volta a responder no mês que vem, ou com um limite maior.", SIGNAL);
    }
}

// ---------------------------------------------------------------------------
// Teste
// ---------------------------------------------------------------------------

fn test(ui: &mut egui::Ui, g: &mut Group, cx: &Ctx, ag: &mut Agent, st: &mut Asking, p: Provider) {
    let s = ag.prefs.get(p);
    let count = cx.store.library.as_ref().map_or(0, |l| l.resonators.len());
    let running = st.testing.as_ref().is_some_and(|t| t.0 == p);
    let missing = if !st.linked(ag, p) {
        Some("Falta ligar o provedor.")
    } else if s.model.is_none() {
        Some("Falta escolher o modelo.")
    } else if count == 0 {
        Some("Falta sincronizar a biblioteca: o teste lê um dado dela.")
    } else {
        None
    };
    let sub = missing.unwrap_or(if s.proven && !st.results.contains_key(&p) { "Já passou com este modelo. Dá para testar de novo." } else { "Ela lê um dado do app e responde aqui. Gasta um pouco, como uma pergunta curta." });
    g.row(ui, "Testar de verdade", sub, |ui| {
        if running {
            if pill_small(ui, "Parar", Btn::Ghost, true).clicked() {
                if let Some(t) = &st.testing {
                    t.2.stop();
                }
            }
            ui.add(egui::Spinner::new().size(14.0).color(STAR));
        } else if pill_small(ui, "Testar", Btn::Primary, missing.is_none()).clicked() {
            if let Some(m) = s.model {
                st.test(ui.ctx(), ag, p, m.id, count);
            }
        }
    });
    match st.results.get(&p) {
        None | Some(Err(Fault::Stopped)) => {}
        Some(Err(e)) => note(ui, theme::icon::CIRCLE_X, &e.to_string(), LAMENT),
        Some(Ok(r)) => {
            if !r.reply.is_empty() {
                ui.add(egui::Label::new(RichText::new(format!("“{}”", r.reply)).color(STAR)).wrap());
                ui.add_space(S1);
            }
            if r.consults {
                let mut line = format!("Consultou a biblioteca. {} s, {}", format!("{:.1}", r.time.as_secs_f64()).replace('.', ","), plural(r.tokens.total() as i64, "token", "tokens"));
                if let Some(v) = r.usd {
                    line += &format!(", {}", dollars(v));
                }
                note(ui, theme::icon::CIRCLE_CHECK, &format!("{line}."), CALM);
            } else {
                note(ui, theme::icon::ALERT, "Este modelo respondeu sem usar o dado do app. A agente tira todo número da biblioteca: escolha outro modelo.", SIGNAL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_situacao_de_cada_provedor() {
        let dir = std::env::temp_dir().join(format!("tethys-agente-tela-{}", std::process::id()));
        let mut ag = Agent::new(&dir, Default::default());
        let mut st = Asking { keys: Some(Default::default()), ..Default::default() };
        assert_eq!(state_of(&ag, &st, Provider::Other), "Falta o endereço");
        assert_eq!(state_of(&ag, &st, Provider::OpenAi), "Falta a chave");
        assert_eq!(state_of(&ag, &st, Provider::Ollama), "Falta o modelo");
        st.keys.get_or_insert_default().insert(Provider::OpenAi, true);
        ag.prefs.pick(Provider::OpenAi, Picked { id: "a".into(), name: "A".into() });
        assert_eq!(state_of(&ag, &st, Provider::OpenAi), "Falta testar");
        ag.prefs.of(Provider::OpenAi).proven = true;
        assert_eq!(state_of(&ag, &st, Provider::OpenAi), "Pronto");
        // Ligação trocada: o teste antigo não vale.
        st.relink(&mut ag, Provider::OpenAi);
        assert_eq!(state_of(&ag, &st, Provider::OpenAi), "Falta testar");
    }

    #[test]
    fn a_busca_casa_palavras_soltas() {
        let m = Model { id: "meta/llama-5-instruct".into(), name: Some("Llama 5".into()) };
        assert!(matches(&m, "instruct llama") && matches(&m, "") && !matches(&m, "llama 6"));
    }

    #[test]
    fn valores_na_tela() {
        assert_eq!((dollars(0.0), dollars(0.004), dollars(1.5)), ("US$ 0,00".into(), "menos de US$ 0,01".into(), "US$ 1,50".to_owned()));
        assert_eq!((host("https://api.openai.com/v1"), host("http://localhost:11434/v1")), ("api.openai.com", "localhost:11434"));
    }
}
