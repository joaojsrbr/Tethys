//! Trazer os ecos da imagem que o bot da Kuro faz no Discord (`/create`).
//!
//! A imagem chega por três caminhos: o seletor de arquivo, soltar na janela ou colar. Quem lê é o
//! [`super::scan`], um eco por quadro, no próprio aparelho: a imagem não vai para lugar nenhum nem fica
//! guardada. A build só muda quando a pessoa confirma a prévia, e o Ctrl+Z desfaz.

use super::super::*;
use super::draft::{self, Draft, Slot, Sub};
use super::scan::{Book, Card, Doubt, EchoRef, Piece, Reader, Refusal};
use super::{bits, model, scroll, CalcState, Work};
use crate::app::{Ctx, Shelf, Store};
use crate::motion::{ease_out, progress};
use egui::{pos2, vec2, Align2, Id};
use image::RgbaImage;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tethys_sync::model::{EchoSystem, Library};

const ENTER: f32 = 0.22;
/// Maior arquivo aceito. O cartão tem perto de 2 MB.
const MAX_BYTES: usize = 25_000_000;

/// O que chegou de fora: os bytes do arquivo, `None` se a pessoa desistiu, ou o motivo de não ter aberto.
type Inbox = Arc<Mutex<Option<Result<Option<Vec<u8>>, String>>>>;

/// Abre a imagem com o que vai ser comparado com ela.
type Open = Box<dyn FnOnce(&Book) -> Result<Reader, Refusal>>;

#[derive(Default)]
enum Stage {
    #[default]
    Ask,
    /// Esperando os ícones da biblioteca (na web, eles vêm do armazenamento do navegador).
    Opening(Open, Shelf),
    Reading(Box<(Reader, Book)>, usize),
    Ready(Card),
    Refused(String),
}

#[derive(Default)]
pub struct Import {
    /// Quando a folha abriu. `None` = fechada.
    since: Option<f64>,
    stage: Stage,
    inbox: Inbox,
    /// Pôr na build aberta em vez da de quem o cartão diz.
    here: bool,
    /// Deixar a arma e os níveis como estão.
    bare: bool,
    /// Confirmado: espera a build de quem recebe estar aberta.
    pub pending: Option<(u32, Box<Card>, bool)>,
}

impl Import {
    pub fn is_open(&self) -> bool {
        self.since.is_some()
    }

    pub fn open(&mut self, now: f64) {
        *self = Import { since: Some(now), ..Default::default() };
    }

    /// Fecha a folha. `false` se já estava fechada.
    pub fn close(&mut self) -> bool {
        let was = self.is_open();
        // Caixa nova: um seletor que ainda responda fala sozinho.
        *self = Import { pending: self.pending.take(), ..Default::default() };
        was
    }

    /// O que chegou desde o último quadro, e mais um pedaço da leitura.
    pub fn poll(&mut self, ctx: &egui::Context, store: &Store, lib: &Library) {
        let now = ctx.input(|i| i.time);
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            self.open(now);
            receive(self.inbox.clone(), ctx, f);
        }
        let pasted = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::PasteImage(p) = e { Some(p.clone()) } else { None }));
        if let Some(p) = pasted {
            self.open(now);
            let rgba: Vec<u8> = p.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Some(img) = RgbaImage::from_raw(p.resolution()[0] as u32, p.resolution()[1] as u32, rgba) {
                self.begin(ctx, store, lib, Box::new(move |b| Reader::of(img, b)));
            }
        }
        match self.inbox.lock().ok().and_then(|mut b| b.take()) {
            Some(Ok(Some(b))) if b.len() > MAX_BYTES => self.stage = Stage::Refused(format!("O arquivo tem {}. O cartão do bot tem perto de 2 MB.", human_bytes(b.len() as u64))),
            Some(Ok(Some(b))) => self.begin(ctx, store, lib, Box::new(move |book| Reader::open(&b, book))),
            Some(Ok(None)) | None => {}
            Some(Err(e)) => self.stage = Stage::Refused(e),
        }
        let icons = if let Stage::Opening(_, shelf) = &self.stage { shelf.lock().ok().and_then(|mut s| s.take()) } else { None };
        if let Some(icons) = icons {
            if let Stage::Opening(open, _) = std::mem::take(&mut self.stage) {
                self.stage = match book(lib, icons) {
                    None => Stage::Refused("A biblioteca não tem os atributos dos ecos. Sincronize e tente de novo.".into()),
                    Some(b) => match open(&b) {
                        Ok(r) => Stage::Reading(Box::new((r, b)), 0),
                        Err(why) => Stage::Refused(refusal(why)),
                    },
                };
            }
        }
        if let Stage::Reading(r, n) = &mut self.stage {
            let (reader, book) = &mut **r;
            *n += 1;
            match reader.step(book) {
                None => {}
                Some(Ok(card)) => self.stage = Stage::Ready(card),
                Some(Err(why)) => self.stage = Stage::Refused(refusal(why)),
            }
            ctx.request_repaint();
        }
    }

    fn begin(&mut self, ctx: &egui::Context, store: &Store, lib: &Library, open: Open) {
        let icons = draft::pool(lib).into_iter().filter_map(|e| e.icon.clone()).chain(lib.sonatas.iter().filter_map(|s| s.icon.clone()));
        self.stage = Stage::Opening(open, store.gather(ctx, icons.collect()));
    }
}

fn refusal(r: Refusal) -> String {
    match r {
        Refusal::Broken => "O arquivo não abriu como imagem. Use PNG, JPG ou WebP.".into(),
        Refusal::Size(w, h) => format!("Esta imagem tem {w} × {h}. O cartão do bot tem 1920 × 1080: abra a imagem no Discord e salve a original, sem recorte."),
        Refusal::NotCard => "Não achei os cinco ecos no lugar deles. Precisa ser a imagem do /create, em inglês e sem recorte.".into(),
    }
}

/// Tudo com que o cartão é comparado. `icons` = os ícones dos ecos e das sonatas, por caminho.
fn book(lib: &Library, icons: HashMap<String, Vec<u8>>) -> Option<Book> {
    let en = |n: &tethys_sync::model::Localized| n.get("en").cloned().unwrap_or_default();
    let icon = |i: &Option<String>| icons.get(i.as_ref()?).cloned();
    Some(Book {
        es: lib.echo_system.clone()?,
        echoes: draft::pool(lib).into_iter().filter_map(|e| Some(EchoRef { id: e.id, cost: draft::echo_cost(e), sonatas: e.sonatas.clone(), icon: icon(&e.icon)? })).collect(),
        sonatas: lib.sonatas.iter().filter_map(|s| Some((s.id, icon(&s.icon)?))).collect(),
        people: lib.resonators.iter().map(|r| (r.id, en(&r.name), r.weapon_type_id)).collect(),
        weapons: lib.weapons.iter().map(|w| (w.id, en(&w.name), w.weapon_type_id)).collect(),
        font: theme::INTER,
    })
}

// ---------------------------------------------------------------------------
// De onde a imagem vem
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
fn choose(inbox: Inbox, ctx: &egui::Context) {
    let picked = rfd::FileDialog::new().set_title("Imagem do /create").add_filter("Imagem", &["png", "jpg", "jpeg", "webp"]).pick_file();
    let got = picked.map(std::fs::read).transpose().map_err(|e| format!("Não deu para ler o arquivo: {e}"));
    put(&inbox, got);
    ctx.request_repaint();
}

#[cfg(target_arch = "wasm32")]
fn choose(inbox: Inbox, ctx: &egui::Context) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let got = crate::web::pick_file(u64::MAX, "image/png,image/jpeg,image/webp").await;
        put(&inbox, got.map(|f| f.map(|f| f.1)).map_err(|e| format!("Não deu para ler o arquivo: {e:#}")));
        ctx.request_repaint();
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn receive(inbox: Inbox, _: &egui::Context, f: egui::DroppedFileHandle) {
    put(&inbox, f.bytes().map(Some).map_err(|e| format!("Não deu para ler o arquivo: {e}")));
}

#[cfg(target_arch = "wasm32")]
fn receive(inbox: Inbox, ctx: &egui::Context, f: egui::DroppedFileHandle) {
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        put(&inbox, f.bytes_async().await.map(Some).map_err(|e| format!("Não deu para ler o arquivo: {e}")));
        ctx.request_repaint();
    });
}

fn put(inbox: &Inbox, got: Result<Option<Vec<u8>>, String>) {
    if let Ok(mut b) = inbox.lock() {
        *b = Some(got);
    }
}

// ---------------------------------------------------------------------------
// Do cartão para a build
// ---------------------------------------------------------------------------

/// Põe o cartão na build. Encaixe vazio no cartão fica como estava; o que não foi lido fica por escolher.
/// `all` traz também a arma e os níveis.
pub fn apply(d: &mut Draft, card: &Card, es: Option<&EchoSystem>, all: bool) {
    if d.slots.len() < card.pieces.len() {
        d.slots = draft::blank(es).slots;
    }
    for (i, p) in card.pieces.iter().enumerate() {
        let (Some(p), true) = (p, i < d.slots.len()) else { continue };
        draft::forget_echo(d, i);
        d.slots[i] = Slot {
            cost: p.cost.unwrap_or(d.slots[i].cost),
            echo: p.echo,
            sonata: p.sonata,
            main: p.main.clone(),
            level: p.level,
            subs: p.subs.iter().map(|(key, value)| Sub { key: key.clone(), value: *value }).collect(),
        };
    }
    if all {
        let top = |l: Option<u32>, was: Option<u32>| if l.is_some() { l.filter(|l| *l != model::TOP) } else { was };
        d.level = top(card.level, d.level);
        if card.weapon.is_some() {
            draft::equip(d, card.weapon);
            d.weapon_level = top(card.weapon_level, d.weapon_level);
        }
    }
}

/// As linhas de sorteio na ordem do cartão. `None` = tinha letra ali, mas não deu para ler.
fn rows(p: &Piece) -> Vec<Option<&(String, Option<f64>)>> {
    let lost = |n: usize| p.doubts.contains(&Doubt::Sub(n));
    let total = p.subs.len() + p.doubts.iter().filter(|d| matches!(d, Doubt::Sub(_))).count();
    let mut read = p.subs.iter();
    (0..total).map(|n| if lost(n) { None } else { read.next() }).collect()
}

// ---------------------------------------------------------------------------
// A folha
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let Some(me) = w.me().map(|p| p.id) else {
        st.import.close();
        return;
    };
    let k = if w.reduced { 1.0 } else { ease_out(progress(ui.ctx(), st.import.since.unwrap_or(0.0), ENTER)) };
    let m = if ui.available_width() < 520.0 { side(ui) } else { S5 as i8 };
    let area = ui.max_rect();
    let ready = matches!(st.import.stage, Stage::Ready(_));
    // A ação fica sempre à vista; só a prévia rola.
    let foot_h = if ready { 62.0 } else { 0.0 };
    // Quando a prévia cabe, a ação encosta nela em vez de ficar no pé da janela.
    let long_id = Id::unique("calc_import_h");
    let long = ui.data(|d| d.get_temp::<f32>(long_id)).filter(|_| ready).unwrap_or(f32::INFINITY);
    let (body, foot) = area.split_top_bottom_at_y((area.top() + long).min(area.bottom() - foot_h));
    let foot = Rect::from_min_size(foot.min, vec2(foot.width(), foot_h));
    let mut close = false;
    crate::motion::with_opacity(ui, k, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(body).scope_id(Id::unique("calc_import")), |ui| {
            ui.shrink_clip_rect(body);
            let out = scroll("calc_import_scroll").show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: m, right: m, top: S4 as i8, bottom: S3 as i8 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = S2;
                    ui.horizontal(|ui| {
                        close = icon_btn(ui, theme::icon::ARROW_LEFT, "Voltar à conta", Some("Esc"), true).clicked();
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(egui::Label::new(theme::title("Importar ecos", FS_READOUT)).truncate());
                            bits::note(ui, "Da imagem que o bot da Kuro faz no Discord com o comando /create.", MUTED);
                        });
                    });
                    ui.add_space(S2);
                    content(ui, cx, &mut st.import, w, me);
                });
            });
            let h = out.content_size.y;
            if ready && ui.data(|d| d.get_temp::<f32>(long_id)) != Some(h) {
                ui.data_mut(|d| d.insert_temp(long_id, h));
                ui.ctx().request_discard("altura da prévia");
            }
        });
        if ready {
            if out_of_room(area, foot) {
                ui.painter().hline(area.x_range(), foot.top(), Stroke::new(1.0, LINE));
            }
            let foot = foot.shrink2(vec2(m as f32, 0.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| actions(ui, st, w, me));
        }
    });
    if close {
        st.import.close();
    }
}

/// A ação está no pé da janela, por cima de uma prévia que rola?
fn out_of_room(area: Rect, foot: Rect) -> bool {
    foot.bottom() >= area.bottom() - 1.0
}

fn content(ui: &mut egui::Ui, cx: &mut Ctx, im: &mut Import, w: &Work, me: u32) {
    let mut pick = false;
    match &im.stage {
        Stage::Ask => pick = zone(ui, "Escolher a imagem", "Clique para escolher o arquivo, solte aqui ou cole com Ctrl+V. O cartão precisa estar em inglês e no tamanho original."),
        Stage::Refused(why) => {
            let (glyph, why) = (theme::icon::ALERT, why.clone());
            ui.horizontal_top(|ui| {
                ui.label(theme::ic_ui(ui, glyph, "", Some(SIGNAL)));
                ui.add(egui::Label::new(RichText::new(why).size(FS_BODY).color(TEXT)).wrap());
            });
            ui.add_space(S2);
            pick = zone(ui, "Tentar outra imagem", "Clique para escolher, solte aqui ou cole com Ctrl+V.");
        }
        Stage::Opening(..) => {
            ui.add_space(S5);
            ui.label(RichText::new("Abrindo a imagem").size(FS_BODY).color(TEXT));
        }
        Stage::Reading(_, n) => {
            let n = (*n).min(5);
            ui.add_space(S5);
            ui.label(RichText::new(if n < 5 { format!("Lendo o eco {} de 5", n + 1) } else { "Conferindo de quem é".into() }).size(FS_BODY).color(TEXT));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(320.0), 4.0), Sense::hover());
            bits::bar(ui.painter(), r, n as f32 / 6.0, STAR);
        }
        Stage::Ready(_) => {}
    }
    if pick {
        choose(im.inbox.clone(), ui.ctx());
    }
    if !matches!(im.stage, Stage::Ready(_)) {
        bits::note(ui, "A leitura é feita neste aparelho. A imagem não é enviada nem guardada.", FAINT);
        return;
    }
    let Stage::Ready(card) = &im.stage else { return };
    let owner = card.who.filter(|x| *x != me);
    let mut here = im.here;
    match (card.who, owner) {
        (_, Some(o)) => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = S3;
                // A linha já nasce na altura do seletor, para o texto ficar no meio dela.
                ui.set_min_height(36.0);
                ui.label(RichText::new(format!("O cartão é de {}. Pôr na build de", w.name(o))).size(FS_BODY).color(TEXT));
                if let Some(i) = segmented(ui, "calc_import_to", &[w.name(o), w.name(me)], here as usize) {
                    here = i == 1;
                }
            });
        }
        (Some(_), None) => {
            ui.label(RichText::new(format!("O cartão é de {}.", w.name(me))).size(FS_BODY).color(TEXT));
        }
        (None, _) => {
            ui.label(RichText::new(format!("Não deu para ler de quem é o cartão. Os ecos vão para {}.", w.name(me))).size(FS_BODY).color(TEXT));
        }
    }
    im.here = here;
    let blank: usize = card.pieces.iter().flatten().map(|p| p.doubts.len()).sum();
    if blank > 0 {
        ui.horizontal_top(|ui| {
            ui.label(theme::ic_ui(ui, theme::icon::ALERT, "", Some(SIGNAL)));
            let one = "1 campo não ficou claro na imagem e está marcado. Escolha ele nos ecos depois de importar.".to_owned();
            let many = format!("{blank} campos não ficaram claros na imagem e estão marcados. Escolha eles nos ecos depois de importar.");
            ui.add(egui::Label::new(RichText::new(if blank == 1 { one } else { many }).size(FS_CONTROL).color(TEXT)).wrap());
        });
    }
    if let Some(text) = extras(card, w, target(card, me, here)) {
        let mut on = !im.bare;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S3;
            switch(ui, &mut on);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Trazer também a arma e os níveis").size(FS_CONTROL).color(TEXT));
                bits::note(ui, &text, MUTED);
            });
        });
        im.bare = !on;
    }
    ui.add_space(S2);
    let Stage::Ready(card) = &im.stage else { return };
    preview(ui, cx.store, w.lib, w.es, card);
}

fn zone(ui: &mut egui::Ui, title: &str, sub: &str) -> bool {
    let size = vec2(ui.available_width(), 200.0);
    let resp = drop_zone(ui, size, title, sub);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    resp.clicked()
}

/// Quem recebe os ecos.
fn target(card: &Card, me: u32, here: bool) -> u32 {
    card.who.filter(|_| !here).unwrap_or(me)
}

/// A arma e os níveis do cartão, se servem para quem recebe. Vão só para a dona do cartão.
fn extras(card: &Card, w: &Work, to: u32) -> Option<String> {
    if card.who != Some(to) {
        return None;
    }
    let arm = card.weapon.and_then(|x| w.lib.weapon(x)).map(|x| match card.weapon_level {
        Some(l) => format!("{} no nível {l}", loc(&x.name)),
        None => loc(&x.name).to_owned(),
    });
    let who = card.level.map(|l| format!("{} no nível {l}", w.name(to)));
    match (arm, who) {
        (Some(a), Some(b)) => Some(format!("{a} · {b}")),
        (a, b) => a.or(b),
    }
}

fn actions(ui: &mut egui::Ui, st: &mut CalcState, w: &Work, me: u32) {
    let Stage::Ready(card) = &st.import.stage else { return };
    let to = target(card, me, st.import.here);
    ui.spacing_mut().item_spacing.x = S2;
    if pill(ui, &format!("Trocar os ecos de {}", w.name(to)), Btn::Primary, true).clicked() {
        let all = !st.import.bare && extras(card, w, to).is_some();
        let card = Box::new(card.clone());
        st.import.close();
        st.edit = None;
        st.import.pending = Some((to, card, all));
        if to != me {
            // A build de outra pessoa abre antes, para a troca ser um passo do desfazer dela.
            st.crew.start_build(to);
            st.rebase = true;
        }
        ui.ctx().request_repaint();
        return;
    }
    if pill(ui, "Outra imagem", Btn::Ghost, true).clicked() {
        choose(st.import.inbox.clone(), ui.ctx());
    }
}

// ---------------------------------------------------------------------------
// A prévia
// ---------------------------------------------------------------------------

const LINE_H: f32 = 23.0;
const ART: f32 = 92.0;

/// Os cinco ecos numa moldura só, como na Oficina: cinco, três ou um por linha.
fn preview(ui: &mut egui::Ui, store: &Store, lib: &Library, es: Option<&EchoSystem>, card: &Card) {
    let full = ui.available_width();
    let cols = if full >= 780.0 { 5 } else if full >= 560.0 { 3 } else { 1 };
    let n = card.pieces.len();
    let most = card.pieces.iter().flatten().map(|p| rows(p).len()).max().unwrap_or(0);
    let h = 2.0 * S3 + ART + S2 + 20.0 + 22.0 + (1 + most) as f32 * LINE_H;
    let (area, _) = ui.allocate_exact_size(vec2(full, h * n.div_ceil(cols) as f32), Sense::hover());
    ui.painter().rect(area, R_PANEL, PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let cw = full / cols as f32;
    for (i, p) in card.pieces.iter().enumerate() {
        let r = Rect::from_min_size(area.min + vec2(cw * (i % cols) as f32, h * (i / cols) as f32), vec2(cw, h));
        if i % cols > 0 {
            ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, LINE));
        } else if i > 0 {
            ui.painter().hline(area.x_range(), r.top(), Stroke::new(1.0, LINE));
        }
        match p {
            Some(p) => piece(ui, store, lib, es, p, r.shrink(S3)),
            None => {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "Vazio no cartão", bits::sans(FS_LABEL), MUTED);
            }
        }
    }
}

fn piece(ui: &egui::Ui, store: &Store, lib: &Library, es: Option<&EchoSystem>, p: &Piece, r: Rect) {
    const LOST: &str = "Não li";
    let e = p.echo.and_then(|x| lib.echo(x));
    let so = p.sonata.and_then(|x| lib.sonata(x));
    let art = Rect::from_center_size(pos2(r.center().x, r.top() + ART / 2.0), Vec2::splat(ART));
    match e {
        Some(e) => bits::echo_art(ui, store, e, art, Color32::WHITE),
        None => {
            dashed_circle(ui.painter(), art.center(), ART / 2.0 - 1.0, Stroke::new(1.0, SIGNAL));
        }
    }
    if let Some(i) = so.and_then(|s| s.icon.as_deref()) {
        paint_icon(ui, &store.asset_uri(i), Rect::from_min_size(pos2(r.right() - 22.0, r.top()), Vec2::splat(22.0)), Color32::WHITE);
    } else {
        theme::paint_icon(ui.painter(), pos2(r.right() - 11.0, r.top() + 11.0), theme::icon::ALERT, 14.0, SIGNAL);
    }
    let mut y = r.top() + ART + S2;
    text_elided(ui.painter(), pos2(r.left(), y), e.map_or("Eco não reconhecido", |e| loc(&e.name)), bits::bold(FS_CONTROL), if e.is_some() { STAR } else { SIGNAL }, r.width());
    y += 20.0;
    let cost = p.cost.map_or(String::new(), |c| format!("C{c} · "));
    let unsure = p.doubts.contains(&Doubt::Level);
    let set = so.map_or("sonata não reconhecida", |s| loc(&s.name));
    let lv = if unsure { format!("+{}?", p.level) } else { format!("+{}", p.level) };
    text_elided(ui.painter(), pos2(r.left(), y), &format!("{cost}{lv} · {set}"), bits::sans(FS_LABEL), if unsure || so.is_none() { SIGNAL } else { MUTED }, r.width());
    y += 22.0;
    let line = |y: f32, name: &str, value: &str, strong: bool, lost: bool| {
        let c = if lost { SIGNAL } else if strong { STAR } else { TEXT };
        let f = if strong { bits::bold(FS_LABEL) } else { bits::sans(FS_LABEL) };
        let v = ui.painter().layout_no_wrap(value.to_owned(), f.clone(), c);
        let mid = y + LINE_H / 2.0;
        text_elided(ui.painter(), pos2(r.left(), mid - 8.0), name, f, if lost || strong { c } else { MUTED }, r.width() - v.size().x - S2);
        ui.painter().galley(pos2(r.right() - v.size().x, mid - v.size().y / 2.0), v, c);
    };
    match &p.main {
        Some(k) => {
            let v = es.zip(p.cost).and_then(|(es, c)| Some(es.value(draft::main_stat(es, c, Some(k))?, p.level)));
            line(y, &bits::tiny_name(lib, k), &v.map_or(String::new(), |v| bits::stat_value(k, v)), true, false);
        }
        None => line(y, "Principal", LOST, true, true),
    }
    for (n, s) in rows(p).into_iter().enumerate() {
        y += LINE_H;
        match s {
            Some((k, v)) => line(y, &bits::tiny_name(lib, k), &v.map_or(LOST.to_owned(), |v| bits::stat_value(k, v)), false, v.is_none()),
            None => line(y, &format!("Sorteio {}", n + 1), LOST, false, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(echo: u32) -> Piece {
        Piece { cost: Some(3), echo: Some(echo), sonata: Some(1), main: Some("10007%".into()), level: 25, subs: vec![("8%".into(), Some(8.7))], ..Default::default() }
    }

    #[test]
    fn encaixe_vazio_no_cartao_fica_como_estava() {
        let old = Slot { cost: 1, echo: Some(9), ..Default::default() };
        let mut d = Draft { slots: vec![old.clone(); 5], weapon: Some(4), rank: Some(5), ..Default::default() };
        d.tweaks.insert("eco0.1".into(), Default::default());
        let card = Card { weapon: Some(7), level: Some(80), pieces: vec![Some(piece(1)), None, None, None, None], ..Default::default() };
        apply(&mut d, &card, None, false);
        assert_eq!((d.slots[0].echo, d.slots[0].level, d.slots[0].subs.len()), (Some(1), 25, 1));
        assert_eq!(d.slots[1], old);
        // O que foi digitado valia para o eco que saiu. A arma só vem se a pessoa quis.
        assert_eq!((d.tweaks.len(), d.weapon, d.rank, d.level), (0, Some(4), Some(5), None));
        apply(&mut d, &card, None, true);
        assert_eq!((d.weapon, d.rank, d.level), (Some(7), None, Some(80)));
    }

    #[test]
    fn linha_que_nao_foi_lida_guarda_o_lugar() {
        let mut p = piece(1);
        p.subs.push(("9%".into(), Some(15.0)));
        p.doubts = vec![Doubt::Sub(1)];
        let r = rows(&p);
        assert_eq!(r.iter().map(|x| x.map(|x| x.0.as_str())).collect::<Vec<_>>(), [Some("8%"), None, Some("9%")]);
    }
}
