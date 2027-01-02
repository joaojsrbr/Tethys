//! Busca do app (Ctrl+K): a barra do topo que vira o painel.
//!
//! Sem texto, mostra quem foi aberto há pouco e as telas. Com texto, a lista fica à esquerda e, à
//! direita, a resposta de quem está escolhido ([`answer`]): arte, fatos e o que dá para fazer.
//! O painel tem tamanho fixo: a lista muda, ele não sai do lugar.

mod answer;

use crate::app::{next_scale, scale_pct, Action, Section, Store, View, DEFAULT_SCALE};
use crate::motion;
use crate::theme::{self, *};
use crate::views::{self, fold, loc, text_elided};
use egui::{pos2, vec2, Align, Align2, Color32, FontId, Key, Layout, Modifiers, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use std::collections::BTreeSet;
use tethys_sync::model::{Library, Localized};

/// O que a busca precisa do app neste quadro.
pub struct Deck<'a> {
    pub store: &'a Store,
    pub favorites: &'a BTreeSet<u32>,
    pub recent: &'a [u32],
    pub farm: &'a mut views::farm::Plans,
    pub reduce_motion: bool,
    pub ui_scale: f32,
    /// Endereço da tela aberta na versão web.
    pub link: Option<String>,
    /// A ficha aberta: não é sugestão de aonde ir.
    pub here: Option<u32>,
    pub entered: f64,
}

/// Tipo de resultado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Resonator,
    Weapon,
    Echo,
    Sonata,
    Monster,
    Item,
    Archive,
    Screen,
    Command,
}

impl Kind {
    /// Filtros da busca (`None` = tudo), na ordem em que aparecem.
    const SCOPES: [Option<Kind>; 10] = [
        None,
        Some(Kind::Resonator),
        Some(Kind::Weapon),
        Some(Kind::Echo),
        Some(Kind::Sonata),
        Some(Kind::Monster),
        Some(Kind::Item),
        Some(Kind::Archive),
        Some(Kind::Screen),
        Some(Kind::Command),
    ];

    fn title(self) -> &'static str {
        match self {
            Kind::Resonator => "Resonators",
            Kind::Weapon => "Armas",
            Kind::Echo => "Echoes",
            Kind::Sonata => "Sonatas",
            Kind::Monster => "Inimigos",
            Kind::Item => "Materiais",
            Kind::Archive => "Arquivo",
            Kind::Screen => "Telas",
            Kind::Command => "Ações",
        }
    }

    /// Prefixo que escolhe o filtro direto no texto ("a:" armas…).
    fn prefix(self) -> &'static str {
        match self {
            Kind::Resonator => "r:",
            Kind::Weapon => "a:",
            Kind::Echo => "e:",
            Kind::Sonata => "s:",
            Kind::Monster => "i:",
            Kind::Item => "m:",
            Kind::Archive => "q:",
            Kind::Screen => "t:",
            Kind::Command => ">",
        }
    }

    fn slot(self) -> usize {
        Kind::SCOPES.iter().position(|k| *k == Some(self)).unwrap_or(0)
    }
}

/// Uma coisa que se pode achar.
#[derive(Clone)]
struct Entry {
    kind: Kind,
    id: u32,
    label: String,
    sub: String,
    icon: Option<String>,
    glyph: &'static str,
    tint: Color32,
    /// Atalho que faz o mesmo sem abrir a busca.
    keys: Option<&'static str>,
    action: Action,
    /// Nome em inglês, só quando é outro.
    en: Option<String>,
    /// Nomes e características sem acento, para achar por "espada criogenico".
    hay: String,
}

impl Entry {
    fn new(kind: Kind, label: &str, sub: impl Into<String>, glyph: &'static str, action: Action) -> Self {
        Self { kind, id: 0, label: label.to_owned(), sub: sub.into(), icon: None, glyph, tint: MUTED, keys: None, action, en: None, hay: String::new() }
    }

    fn named(mut self, id: u32, name: &Localized, icon: &Option<String>, tint: Color32) -> Self {
        self.id = id;
        self.icon = icon.clone();
        self.tint = tint;
        self.en = name.get("en").filter(|e| e.as_str() != self.label).cloned();
        self
    }

    fn keys(mut self, keys: &'static str) -> Self {
        self.keys = Some(keys);
        self
    }

    /// Fecha o texto de busca, com outras palavras que também servem.
    fn also(mut self, words: &str) -> Self {
        self.hay = fold(&format!("{} {} {} {words}", self.label, self.en.as_deref().unwrap_or(""), self.sub));
        self
    }
}

/// Um resultado: qual entrada e o trecho do nome que casou (em caracteres).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Hit {
    entry: usize,
    hl: Option<(usize, usize)>,
}

#[derive(Default)]
pub struct Search {
    pub open: bool,
    /// Onde a barra está no cabeçalho: o painel sai dela e volta para ela.
    pub bar: Option<Rect>,
    /// Abertura (0 fechada, 1 aberta). Anda para os dois lados, então pode ser interrompida.
    k: f32,
    query: String,
    /// Índice em [`Kind::SCOPES`].
    scope: usize,
    selected: usize,
    /// A escolha mudou pelo teclado: rolar a lista até ela.
    follow: bool,
    index: Vec<Entry>,
    /// Quantas pessoas cabem na abertura.
    faces: usize,
    /// O índice já tem os assuntos do Arquivo, que ficam prontos depois.
    archive: bool,
    /// Busca e filtro dos resultados guardados.
    asked: Option<(String, usize)>,
    hits: Vec<Hit>,
    counts: [usize; Kind::SCOPES.len()],
    /// Onde cada resultado foi desenhado no último quadro (as setas andam por eles na abertura).
    cells: Vec<Rect>,
    /// Linha sob o ponteiro e desde quando.
    hover: Option<(usize, f64)>,
    /// O que está na resposta e desde quando.
    shown: Option<(usize, f64)>,
}

/// Quantos de cada tipo em "Tudo".
const PER_KIND: usize = 4;
const FIELD_H: f32 = 52.0;
const CHIPS_H: f32 = 40.0;
const FOOT_H: f32 = 36.0;

/// Quanto o nome casa com `q` (já sem acento), e o trecho. Não vale letra solta: ou o nome tem a
/// palavra, ou as iniciais, ou as características. Erro de tecla é com o [`typo`].
fn match_score(q: &str, name: &str, en: Option<&str>, hay: &str) -> Option<(i32, Option<(usize, usize)>)> {
    let n = fold(name);
    let len = n.chars().count() as i32;
    if let Some(b) = n.find(q) {
        let start = n[..b].chars().count();
        let word = start == 0 || n[..b].ends_with([' ', '-', ':', '(', '\'']);
        let s = if start == 0 { 1000 } else if word { 760 } else { 520 } - len;
        // Uma ou duas letras no meio da palavra não dizem nada.
        return (word || q.chars().count() > 2).then_some((s, Some((start, start + q.chars().count()))));
    }
    if en.map(fold).is_some_and(|e| e.contains(q)) {
        return Some((400 - len, None));
    }
    if q.chars().count() > 1 && !q.contains(' ') {
        let initials: String = n.split([' ', '-', ':']).filter_map(|w| w.chars().next()).collect();
        if initials.starts_with(q) {
            return Some((300 - len, None));
        }
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.iter().all(|w| hay.split([' ', '·', '-', ':']).any(|h| h.starts_with(w))) {
        return Some((200 - len, None));
    }
    None
}

/// Alguma palavra do nome começa por `q` com uma tecla errada?
fn typo(q: &str, name: &str) -> bool {
    q.chars().count() > 3 && fold(name).split([' ', '-', ':']).any(|w| one_off(q, w))
}

/// `q` é o começo de `word` com uma letra trocada, a mais ou a menos?
fn one_off(q: &str, word: &str) -> bool {
    let (q, w): (Vec<char>, Vec<char>) = (q.chars().collect(), word.chars().collect());
    let same = q.iter().zip(&w).take_while(|(a, b)| a == b).count();
    let rest = |a: &[char], b: &[char]| b.starts_with(a);
    // A última letra errada casaria com tudo o que começa igual.
    if same == 0 || same + 1 >= q.len() {
        return false;
    }
    let (qa, wa) = (&q[same..], &w[same.min(w.len())..]);
    !wa.is_empty() && rest(&qa[1..], &wa[1..]) || rest(&qa[1..], wa) || !wa.is_empty() && rest(qa, &wa[1..])
}

/// Tudo o que se pode achar: telas, ações e a biblioteca.
fn index(d: &Deck) -> Vec<Entry> {
    use theme::icon as ic;
    let go = |label: &str, sub: &str, glyph, view, words: &str| Entry::new(Kind::Screen, label, sub, glyph, Action::Go(view)).also(words);
    let mut v = vec![
        go("Céu do Tethys", "Quem combina com quem, num mapa de estrelas", ic::SPARKLES, View::Home, "inicio galaxia mapa equipes"),
        go("Resonators", "Todo mundo, com filtro por elemento, arma e raridade", ic::USER_ROUND, View::Catalog, "personagens catalogo"),
        go("Armas", "Atributos, efeitos e quem usa", ic::SWORDS, View::Weapons, "catalogo"),
        go("Echoes", "Os ecos e as Sonatas, com o custo e a habilidade", ic::AUDIO_WAVEFORM, View::Echoes, "ecos sonatas catalogo"),
        go("Inimigos", "A que cada um resiste e o Echo que deixa", ic::SKULL, View::Monsters, "monstros chefes bestiario"),
        go("Oficina", "Monte o time, as builds e veja o dano golpe por golpe", ic::SLIDERS, View::Section(Section::Calc), "equipes builds calculadora dano times"),
        go("Plano de farm", "Aonde ir buscar o que falta", ic::BACKPACK, View::Farm, "materiais ascensao"),
        go("Convene e pity", "Seu histórico e quanto falta para o próximo 5★", ic::GEM, View::Section(Section::Convene), "convocacao gacha banner tiros"),
        go("Arquivo", "Quem fala de cada pessoa, lugar e termo", ic::BOOK_OPEN, View::Archive(String::new()), "historia glossario faccoes regioes"),
        #[cfg(not(target_arch = "wasm32"))]
        go("Rotação ao vivo", "Os botões que você aperta, por cima do jogo", ic::KEYBOARD, View::Section(Section::Overlay), "overlay"),
        go("Novidades", "O que mudou em cada versão do app", ic::HISTORY, View::News, "versao changelog"),
        go("Fontes de dados", "De onde vem cada informação, e a sincronização", ic::DATABASE, View::Sources, "sync"),
        go("Configurações", "Aparência, dados do jogo, conta e atualizações", ic::SETTINGS, View::Settings, "preferencias opcoes"),
    ];
    let act = |label: &str, sub: String, glyph, action, words: &str| Entry::new(Kind::Command, label, sub, glyph, action).also(words);
    let now = scale_pct(d.ui_scale);
    v.push(act("Sincronizar agora", "Busca dados e imagens novos nas fontes".into(), ic::REFRESH, Action::Sync { force_assets: false }, "atualizar baixar").keys("Ctrl+Shift+S"));
    let link = d.link.as_ref().map_or("O endereço dela na versão web".into(), |h| format!("O endereço dela na versão web: {h}"));
    v.push(act("Copiar link da tela", link, ic::LINK, Action::CopyLink, "compartilhar url"));
    v.push(act(if d.reduce_motion { "Voltar a animar" } else { "Reduzir movimento" }, "Troca deslizes e voos por aparecer e sumir".into(), ic::CLAPPERBOARD, Action::ToggleReduceMotion, "reduzir movimento animacao"));
    if cfg!(not(target_arch = "wasm32")) {
        v.push(act("Abrir pasta do app", "Onde ficam a biblioteca e a sua conta".into(), ic::EXTERNAL_LINK, Action::OpenFolder(d.store.data_dir.clone()), "explorer arquivos"));
    }
    v.push(act("Aumentar interface", format!("Agora em {now:.0}%"), ic::MAXIMIZE, Action::SetScale(next_scale(d.ui_scale, true).unwrap_or(d.ui_scale)), "zoom tamanho letra").keys("Ctrl++"));
    v.push(act("Diminuir interface", format!("Agora em {now:.0}%"), ic::MINIMIZE, Action::SetScale(next_scale(d.ui_scale, false).unwrap_or(d.ui_scale)), "zoom tamanho letra").keys("Ctrl+−"));
    v.push(act("Tamanho padrão da interface", format!("Agora em {now:.0}%"), ic::SCALING, Action::SetScale(DEFAULT_SCALE), "zoom tamanho letra").keys("Ctrl+0"));
    v.push(act("Recolher ou abrir o menu", "A barra da esquerda".into(), ic::PANEL_LEFT_CLOSE, Action::ToggleSidebar, "barra lateral").keys("Ctrl+B"));
    if let Some(lib) = &d.store.library {
        library(&mut v, lib);
    }
    // Os assuntos que não são pessoas: elas já estão nos Resonators.
    for s in d.store.archive().iter().flat_map(|a| &a.subjects).filter(|s| s.theme != crate::archive::Theme::Person) {
        let sub = format!("{} · {}", s.theme.title(), views::plural(s.voices.len(), "voz", "vozes"));
        v.push(Entry::new(Kind::Archive, &s.name, sub, ic::BOOK_OPEN, Action::Go(View::Archive(s.key.clone()))).also(""));
    }
    v
}

fn library(v: &mut Vec<Entry>, lib: &Library) {
    use theme::icon as ic;
    let el_name = |id: u32| views::element(lib, id).map_or("—", |e| loc(&e.name));
    let el_tint = |id: u32| views::element(lib, id).map_or(MUTED, |e| element_color(&e.key));
    let kind_of = |id: u32| views::weapon(lib, id).map_or("—", |t| loc(&t.name));
    let stars = |n: u8| format!("{n}★ {n} estrelas");
    for r in &lib.resonators {
        let sub = format!("{} · {}", el_name(r.element_id), kind_of(r.weapon_type_id));
        v.push(Entry::new(Kind::Resonator, loc(&r.name), sub, ic::USER_ROUND, Action::Go(View::Resonator(r.id))).named(r.id, &r.name, &r.icon, el_tint(r.element_id)).also(&stars(r.rarity)));
    }
    for w in &lib.weapons {
        let sub = format!("{} · {}★", kind_of(w.weapon_type_id), w.rarity);
        v.push(Entry::new(Kind::Weapon, loc(&w.name), sub, ic::SWORDS, Action::Go(View::Weapon(w.id))).named(w.id, &w.name, &w.icon, rarity_color(w.rarity)).also(&stars(w.rarity)));
    }
    for e in &lib.echoes {
        let cost = e.cost.map_or(String::new(), |c| format!("Custo {c} · "));
        let sub = format!("{cost}{}", e.element_id.map_or("Sem elemento", el_name));
        let sets: Vec<&str> = e.sonatas.iter().filter_map(|s| lib.sonata(*s)).map(|s| loc(&s.name)).collect();
        v.push(Entry::new(Kind::Echo, loc(&e.name), sub, ic::AUDIO_WAVEFORM, Action::Go(View::Echo(e.id))).named(e.id, &e.name, &e.icon, e.element_id.map_or(MUTED, el_tint)).also(&sets.join(" ")));
    }
    for s in &lib.sonatas {
        let n = lib.echoes.iter().filter(|e| e.sonatas.contains(&s.id)).count();
        v.push(Entry::new(Kind::Sonata, loc(&s.name), views::plural(n, "Echo", "Echoes"), ic::AUDIO_WAVEFORM, Action::OpenSonata(s.id)).named(s.id, &s.name, &s.icon, MUTED).also("conjunto"));
    }
    // A fonte repete variantes com o mesmo nome e imagem: um resultado por grupo.
    let mut seen = std::collections::HashSet::new();
    for m in &lib.monsters {
        if seen.insert((&m.name, &m.icon)) {
            let sub = format!("{} · Classe {}", loc(&m.element_name), m.class);
            v.push(Entry::new(Kind::Monster, loc(&m.name), sub, ic::SKULL, Action::OpenMonster(m.id)).named(m.id, &m.name, &m.icon, MUTED).also("chefe"));
        }
    }
    for i in &lib.items {
        let at = views::places::of_item(lib, i.id);
        let action = views::places::monster_of_item(lib, i.id).map_or(Action::Go(View::Farm), Action::OpenMonster);
        let sub = at.first().map_or("Material".to_owned(), |p| p.clone());
        v.push(Entry::new(Kind::Item, loc(&i.name), sub, ic::IMAGE, action).named(i.id, &i.name, &i.icon, rarity_color(i.rarity)).also("material"));
    }
}

impl Search {
    /// Abre vazia, no começo.
    pub fn start(&mut self) {
        let (bar, k) = (self.bar, self.k);
        *self = Self { open: true, bar, k, ..Default::default() };
    }

    fn scope(&self) -> Option<Kind> {
        Kind::SCOPES[self.scope]
    }

    fn set_scope(&mut self, i: usize) {
        self.scope = i;
        self.selected = 0;
        self.follow = true;
    }

    /// Refaz os resultados só quando a pergunta muda.
    fn ask(&mut self, d: &Deck) {
        if self.index.is_empty() || (!self.archive && d.store.archive().is_some()) {
            self.index = index(d);
            self.archive = d.store.archive().is_some();
            self.asked = None;
        }
        // "a: lux" escolhe o filtro e some do texto.
        let typed = fold(self.query.trim_start());
        if let Some((i, p)) = Kind::SCOPES.iter().enumerate().find_map(|(i, k)| k.map(|k| (i, k.prefix())).filter(|(_, p)| typed.starts_with(p))) {
            self.query = self.query.trim_start().chars().skip(p.chars().count()).collect::<String>().trim_start().to_owned();
            self.scope = i;
        }
        let key = (fold(self.query.trim()), self.scope);
        if self.asked.as_ref() == Some(&key) {
            return;
        }
        let q = key.0.as_str();
        self.counts = Default::default();
        self.hits = if q.is_empty() && self.scope == 0 {
            self.opening(d)
        } else {
            let mut found: Vec<(i32, Hit)> = vec![];
            let mut all: Vec<_> = self.index.iter().map(|e| if q.is_empty() { Some((0, None)) } else { match_score(q, &e.label, e.en.as_deref(), &e.hay) }).collect();
            // Nada com esse nome: pode ser uma tecla errada.
            if all.iter().all(Option::is_none) {
                all = self.index.iter().map(|e| typo(q, &e.label).then_some((0, None))).collect();
            }
            for (entry, (e, m)) in self.index.iter().zip(all).enumerate() {
                let Some((mut score, hl)) = m else { continue };
                self.counts[e.kind.slot()] += 1;
                self.counts[0] += 1;
                if d.recent.contains(&e.id) || d.favorites.contains(&e.id) {
                    score += 40;
                }
                // "sincr" é mais vezes a ação do que um termo da história.
                if matches!(e.kind, Kind::Screen | Kind::Command) {
                    score += 20;
                }
                if self.scope().is_none_or(|k| k == e.kind) {
                    found.push((score, Hit { entry, hl }));
                }
            }
            if !q.is_empty() {
                found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| self.index[a.1.entry].label.cmp(&self.index[b.1.entry].label)));
            }
            if self.scope().is_none() { grouped(&found, |h| self.index[h.entry].kind) } else { found.into_iter().map(|f| f.1).collect() }
        };
        self.cells.clear();
        self.hover = None;
        self.asked = Some(key);
    }

    /// Sem texto: quem foi aberto há pouco (e favoritos, e o time, até encher), as telas e as ações.
    fn opening(&self, d: &Deck) -> Vec<Hit> {
        let find = |id: u32| self.index.iter().position(|e| e.kind == Kind::Resonator && e.id == id);
        let mut who: Vec<usize> = vec![];
        let mut newest: Vec<_> = d.store.library.iter().flat_map(|l| &l.resonators).filter(|r| r.icon.is_some()).collect();
        newest.sort_by_key(|r| std::cmp::Reverse(r.source_order));
        for i in d.recent.iter().copied().chain(d.favorites.iter().copied()).chain(newest.iter().map(|r| r.id)).filter_map(find) {
            if who.len() < self.faces && !who.contains(&i) && d.here != Some(self.index[i].id) {
                who.push(i);
            }
        }
        let of = |app: bool| self.index.iter().enumerate().filter(move |(_, e)| matches!(e.kind, Kind::Screen | Kind::Command) && about_app(e) == app).map(|(i, _)| i).take(10);
        who.into_iter().chain(of(false)).chain(of(true).take(if self.faces > COLS { 6 } else { COLS })).map(|entry| Hit { entry, hl: None }).collect()
    }

    fn entry(&self, i: usize) -> Option<&Entry> {
        self.hits.get(i).map(|h| &self.index[h.entry])
    }

    fn keyboard(&mut self, ctx: &egui::Context, listing: bool) {
        let n = self.hits.len();
        let ns = Kind::SCOPES.len();
        let (tab, back, step, page) = ctx.input_mut(|i| {
            let back = i.consume_key(Modifiers::SHIFT, Key::Tab);
            let tab = i.consume_key(Modifiers::NONE, Key::Tab);
            let mut step = Vec2::ZERO;
            for (k, v) in [(Key::ArrowDown, vec2(0.0, 1.0)), (Key::ArrowUp, vec2(0.0, -1.0)), (Key::ArrowLeft, vec2(-1.0, 0.0)), (Key::ArrowRight, vec2(1.0, 0.0))] {
                // Com texto, ← → são do cursor.
                if (v.x == 0.0 || !listing) && i.consume_key(Modifiers::NONE, k) {
                    step = v;
                }
            }
            let page = i.consume_key(Modifiers::NONE, Key::PageDown) as i32 - i.consume_key(Modifiers::NONE, Key::PageUp) as i32;
            (tab, back, step, page)
        });
        if tab || back {
            // Pula os filtros sem nada.
            let empty = self.query.trim().is_empty();
            let mut i = self.scope;
            for _ in 0..ns {
                i = if back { (i + ns - 1) % ns } else { (i + 1) % ns };
                if empty || i == 0 || self.counts[i] > 0 {
                    break;
                }
            }
            self.set_scope(i);
            return;
        }
        if n == 0 || (step == Vec2::ZERO && page == 0) {
            return;
        }
        self.follow = true;
        if page != 0 {
            self.selected = (self.selected as i32 + page * 6).clamp(0, n as i32 - 1) as usize;
        } else if listing {
            self.selected = (self.selected + if step.y > 0.0 { 1 } else { n - 1 }) % n;
        } else if let Some(i) = toward(&self.cells, self.selected, step) {
            self.selected = i;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, d: &mut Deck, out: &mut Vec<Action>) {
        if !self.open && self.k <= 0.0 {
            // Fechada não guarda o índice: a biblioteca pode mudar até a próxima.
            self.index = vec![];
            return;
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        self.k = if self.open { (self.k + dt / 0.20).min(1.0) } else { (self.k - dt / 0.12).max(0.0) };
        if self.k < 1.0 {
            ctx.request_repaint();
        }
        let screen = ctx.content_rect();
        let compact = theme::compact(ctx);
        let bar = self.bar.unwrap_or(Rect::from_center_size(pos2(screen.center().x, screen.top() + 22.0), vec2(BAR_W, BAR_H)));
        let full = if compact {
            screen
        } else {
            let size = vec2((screen.width() - 48.0).min(940.0), (screen.height() - 60.0).min(640.0));
            let x = (bar.center().x - size.x / 2.0).clamp(screen.left() + 24.0, screen.right() - 24.0 - size.x);
            Rect::from_min_size(pos2(x, bar.top()), size)
        };
        let from = if compact { Rect::from_min_size(screen.min, vec2(screen.width(), 44.0)) } else { bar };
        let e = motion::ease_out(self.k);
        let rect = if theme::reduced(ctx) { full } else { from.lerp_towards(&full, e) };
        if self.open {
            self.faces = if compact { 6 } else { COLS };
            self.ask(d);
            let listing = !self.query.trim().is_empty() || self.scope != 0;
            self.keyboard(ctx, listing);
            self.ask(d);
            self.selected = self.selected.min(self.hits.len().saturating_sub(1));
        }
        let id = egui::Id::unique("search");
        let area = egui::Area::new(id).kind(egui::UiKind::Modal).sense(Sense::hover()).fixed_pos(full.min).constrain(false).order(egui::Order::Foreground);
        let mut done = false;
        let modal = egui::Modal::new(id).area(area).backdrop_color(Color32::from_black_alpha((150.0 * e) as u8)).frame(egui::Frame::NONE).show(ctx, |ui| {
            ui.allocate_rect(full, Sense::click());
            let radius = if compact { 0 } else { R_PANEL };
            if theme::reduced(ctx) {
                ui.multiply_opacity(e);
            }
            ui.painter().rect(rect, radius, PANEL, Stroke::new(1.0, LINE_STRONG), StrokeKind::Inside);
            ui.set_clip_rect(rect.shrink(1.0));
            // O campo é a própria barra: está lá desde o primeiro quadro. O resto chega com o painel.
            let top = Rect::from_min_size(rect.min, vec2(rect.width(), egui::lerp(from.height()..=FIELD_H, e)));
            self.field(ui, top, compact);
            let body = Rect::from_min_max(pos2(full.left(), full.top() + FIELD_H), full.max);
            ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                ui.multiply_opacity(((self.k - 0.35) / 0.65).clamp(0.0, 1.0));
                ui.painter().hline(body.x_range(), body.top(), Stroke::new(1.0, LINE));
                done = self.body(ui, d, body, compact, out);
            });
        });
        if self.open && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(e) = self.entry(self.selected) {
                out.push(e.action.clone());
                done = true;
            }
        }
        let again = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) && self.k > 0.5;
        if done || again || modal.should_close() {
            self.open = false;
        }
        self.follow = false;
    }

    fn field(&mut self, ui: &mut egui::Ui, r: Rect, compact: bool) {
        theme::paint_icon(ui.painter(), pos2(r.left() + 24.0, r.center().y), theme::icon::SEARCH, 17.0, mix(MUTED, STAR, self.k));
        let typed = !self.query.is_empty();
        let right = r.right() - if compact || typed { 52.0 } else { 16.0 };
        let font = FontId::proportional(FS_PANEL_TITLE);
        let h = ui.fonts_mut(|f| f.row_height(&font));
        let inner = Rect::from_min_max(pos2(r.left() + 44.0, r.center().y - h / 2.0), pos2(right, r.center().y + h / 2.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)), |ui| {
            let te = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(RichText::new(HINT).font(font.clone()).color(FAINT))
                    .margin(egui::Margin::ZERO)
                    .desired_width(f32::INFINITY)
                    .font(font)
                    .frame(egui::Frame::NONE),
            );
            if self.open {
                te.request_focus();
            }
            if te.changed() {
                self.selected = 0;
                self.follow = true;
            }
        });
        if compact || typed {
            let c = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), Vec2::splat(36.0));
            let resp = ui.interact(c, egui::Id::unique("search_x"), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
            ui.painter().rect_filled(c.shrink(4.0), R_CONTROL, with_alpha(STAR, 0.07 * hov));
            theme::paint_icon(ui.painter(), c.center(), theme::icon::X, 16.0, mix(MUTED, STAR, hov));
            let tip = if typed { "Limpar" } else { "Fechar" };
            views::ui::named(&resp, true, tip);
            if resp.clicked() {
                if typed {
                    self.query.clear();
                    self.selected = 0;
                } else {
                    self.open = false;
                }
            }
        }
    }

    /// Tudo debaixo do campo. Devolve se a busca já cumpriu o papel dela.
    fn body(&mut self, ui: &mut egui::Ui, d: &mut Deck, r: Rect, compact: bool, out: &mut Vec<Action>) -> bool {
        let q = !self.query.trim().is_empty();
        let listing = q || self.scope != 0;
        let mut r = r;
        if !compact {
            let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - FOOT_H), r.max);
            r.max.y = foot.top();
            footer(ui, foot, listing);
        }
        if !listing {
            return self.opening_page(ui, d, r, compact, out);
        }
        let chips = Rect::from_min_size(r.min, vec2(r.width(), CHIPS_H));
        r.min.y = chips.bottom();
        self.chips(ui, chips, q);
        if self.hits.is_empty() {
            let c = r.center() - vec2(0.0, 24.0);
            let p = ui.painter();
            p.text(c, Align2::CENTER_CENTER, format!("Nada com “{}”", self.query.trim()), FontId::new(FS_PANEL_TITLE, theme::strong()), STAR);
            let tip = match self.scope() {
                Some(k) => format!("Só em {}. Com Tab, procure nos outros.", k.title()),
                None => "Vale o nome em português ou inglês, um elemento, um tipo de arma.".into(),
            };
            p.text(c + vec2(0.0, 24.0), Align2::CENTER_CENTER, tip, FontId::proportional(FS_CONTROL), MUTED);
            return false;
        }
        let list = Rect::from_min_max(r.min, pos2(if compact { r.right() } else { r.left() + (r.width() * 0.44).min(390.0) }, r.bottom()));
        let clicked = self.list(ui, d.store, list, compact, q);
        if let Some(i) = clicked {
            out.extend(self.entry(i).map(|e| e.action.clone()));
            return true;
        }
        if compact {
            return false;
        }
        let pane = Rect::from_min_max(pos2(list.right(), r.top()), r.max);
        let Some(hit) = self.hits.get(self.selected).copied() else { return false };
        let now = ui.input(|i| i.time);
        if self.shown.is_none_or(|s| s.0 != hit.entry) {
            self.shown = Some((hit.entry, now));
        }
        let k = motion::ease_out(motion::progress(ui.ctx(), self.shown.map_or(now, |s| s.1), 0.16));
        let before = out.len();
        ui.scope_builder(UiBuilder::new().max_rect(pane), |ui| {
            ui.multiply_opacity(k);
            ui.shrink_clip_rect(pane);
            answer::show(ui, d, &self.index[hit.entry], pane, out);
        });
        // Mexer no time ou nos favoritos deixa a busca aberta; ir para outra tela, não.
        out[before..].iter().any(|a| !matches!(a, Action::JoinTeam { .. } | Action::LeaveTeam(_) | Action::ToggleFavorite(_)))
    }

    fn chips(&mut self, ui: &mut egui::Ui, r: Rect, q: bool) {
        let mut pick = None;
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::horizontal().id_salt("search_chips").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(r.height());
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.add_space(S3);
                    for (i, k) in Kind::SCOPES.iter().enumerate() {
                        let (on, n) = (self.scope == i, self.counts[i]);
                        if q && n == 0 && !on && i > 0 {
                            continue;
                        }
                        let name = k.map_or("Tudo", Kind::title);
                        let font = FontId::proportional(FS_CONTROL);
                        let w = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), TEXT).size().x;
                        let num = q.then(|| ui.painter().layout_no_wrap(n.to_string(), FontId::monospace(FS_LABEL - 1.0), MUTED));
                        let (c, resp) = ui.allocate_exact_size(vec2(w + 20.0 + num.as_ref().map_or(0.0, |g| g.size().x + 6.0), 28.0), Sense::click());
                        views::ui::named(&resp, true, name);
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
                        ui.painter().rect_filled(c, R_CONTROL, with_alpha(STAR, if on { 0.10 } else { 0.05 * hov }));
                        ui.painter().text(pos2(c.left() + 10.0, c.center().y), Align2::LEFT_CENTER, name, font, if on { STAR } else { mix(MUTED, TEXT, hov) });
                        if let Some(g) = num {
                            ui.painter().galley(pos2(c.right() - 10.0 - g.size().x, c.center().y - g.size().y / 2.0), g, MUTED);
                        }
                        if on && self.follow {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                    ui.add_space(S3);
                });
            });
        });
        if let Some(i) = pick {
            self.set_scope(i);
        }
    }

    /// A lista. Devolve a linha clicada.
    fn list(&mut self, ui: &mut egui::Ui, store: &Store, r: Rect, compact: bool, q: bool) -> Option<usize> {
        let mut clicked = None;
        let mut more = None;
        let row_h = if compact { 56.0 } else { 46.0 };
        let now = ui.input(|i| i.time);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().id_salt(("search_list", self.scope)).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut last = None;
                for i in 0..self.hits.len() {
                    let hit = self.hits[i];
                    let e = &self.index[hit.entry];
                    if self.scope().is_none() && last != Some(e.kind) {
                        last = Some(e.kind);
                        if group(ui, e.kind, self.counts[e.kind.slot()], i == 0) {
                            more = Some(e.kind.slot());
                        }
                    }
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                    views::ui::named(&resp, true, &e.label);
                    if i == self.selected && self.follow {
                        // O nome do grupo entra junto com o primeiro dele.
                        ui.scroll_to_rect(rect.expand2(vec2(0.0, 34.0)), None);
                    }
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    // Descansar na linha escolhe; passar por cima dela a caminho da resposta, não.
                    if resp.hovered() && i != self.selected && !compact {
                        match self.hover {
                            Some((j, t0)) if j == i => {
                                if now - t0 > 0.07 {
                                    self.selected = i;
                                } else {
                                    ui.ctx().request_repaint();
                                }
                            }
                            _ => {
                                self.hover = Some((i, now));
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                    let on = if compact { resp.is_pointer_button_down_on() } else { i == self.selected };
                    row(ui, store, e, hit.hl.filter(|_| q), rect, on, resp.hovered(), compact);
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
                ui.add_space(S2);
            });
        });
        if let Some(i) = more {
            self.set_scope(i);
        }
        clicked
    }

    /// Sem texto: as pessoas de há pouco, as telas e as ações.
    fn opening_page(&mut self, ui: &mut egui::Ui, d: &mut Deck, r: Rect, compact: bool, out: &mut Vec<Action>) -> bool {
        let pad = if compact { S4 } else { 20.0 };
        let mut done = false;
        let mut cells = vec![];
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().id_salt("search_opening").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let (x0, w) = (r.left() + pad, r.width() - 2.0 * pad);
                let of = |f: fn(&Entry) -> bool| self.hits.iter().enumerate().filter(|(_, h)| f(&self.index[h.entry])).map(|(i, _)| i).collect::<Vec<_>>();
                let who = of(|e| e.kind == Kind::Resonator);
                let all_recent = who.iter().all(|i| d.recent.contains(&self.index[self.hits[*i].entry].id));
                let mut place = |ui: &mut egui::Ui, title: &str, list: Vec<usize>, cols: usize, h: f32, gap: f32, face: bool| {
                    if list.is_empty() {
                        return;
                    }
                    let (head, _) = ui.allocate_exact_size(vec2(r.width(), 36.0), Sense::hover());
                    ui.painter().text(pos2(x0, head.bottom() - 9.0), Align2::LEFT_BOTTOM, title, FontId::proportional(FS_LABEL), MUTED);
                    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
                    let rows = list.len().div_ceil(cols);
                    let (area, _) = ui.allocate_exact_size(vec2(r.width(), rows as f32 * (h + gap) - gap), Sense::hover());
                    for (n, i) in list.into_iter().enumerate() {
                        let c = Rect::from_min_size(pos2(x0 + (n % cols) as f32 * (cw + gap), area.top() + (n / cols) as f32 * (h + gap)), vec2(cw, h));
                        let e = &self.index[self.hits[i].entry];
                        let resp = ui.interact(c, egui::Id::unique(("search_cell", i)), Sense::click());
                        views::ui::named(&resp, true, &e.label);
                        if resp.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                            self.selected = i;
                        }
                        let on = i == self.selected && !compact;
                        if on && self.follow {
                            ui.scroll_to_rect(c.expand(36.0), None);
                        }
                        if face {
                            face_card(ui, d.store, e, c, on);
                        } else {
                            tile(ui, e, c, on, compact);
                        }
                        if resp.clicked() {
                            out.push(e.action.clone());
                            done = true;
                        }
                        cells.push(c);
                    }
                };
                let cols = if compact { 2 } else { COLS };
                // As pessoas ficam com o que sobra da altura.
                let tall = if compact { 138.0 } else { (r.height() - 3.0 * 36.0 - 3.0 * 40.0 - 4.0 - S4).clamp(120.0, 310.0) };
                place(ui, if all_recent { "Abertos há pouco" } else { "Resonators" }, who, if compact { 3 } else { COLS }, tall, S2, true);
                place(ui, "Telas", of(|e| e.kind == Kind::Screen && !about_app(e)), cols, 40.0, 4.0, false);
                place(ui, "App", of(about_app), cols, 40.0, 4.0, false);
                ui.add_space(S4);
            });
        });
        self.cells = cells;
        done
    }
}

const HINT: &str = "Pessoa, arma, Echo, material, tela…";
/// Colunas da abertura: pessoas, telas e ações na mesma grade.
const COLS: usize = 5;
const BAR_W: f32 = 380.0;
const BAR_H: f32 = 30.0;

/// Junta por tipo, na ordem do melhor de cada um, com até [`PER_KIND`] de cada.
fn grouped(found: &[(i32, Hit)], kind: impl Fn(&Hit) -> Kind) -> Vec<Hit> {
    let mut order: Vec<Kind> = vec![];
    for (_, h) in found {
        if !order.contains(&kind(h)) {
            order.push(kind(h));
        }
    }
    // Com um tipo só, a lista é dele.
    let max = if order.len() == 1 { usize::MAX } else { PER_KIND };
    order.iter().flat_map(|k| found.iter().filter(|(_, h)| kind(h) == *k).take(max).map(|f| f.1)).collect()
}

/// É sobre o app, não sobre o jogo?
fn about_app(e: &Entry) -> bool {
    e.kind == Kind::Command || matches!(e.action, Action::Go(View::News | View::Sources | View::Settings))
}

/// A célula mais próxima de `from` na direção `dir`.
fn toward(cells: &[Rect], from: usize, dir: Vec2) -> Option<usize> {
    let a = cells.get(from)?;
    let side = vec2(dir.y.abs(), dir.x.abs());
    let cost = |b: &Rect| {
        let v = b.center() - a.center();
        let ahead = v.dot(dir);
        // Na mesma coluna (ou linha) o desvio não conta: vale quem está logo à frente.
        let off = (v * side).length();
        (ahead > 1.0 && (dir.x == 0.0 || off < 1.0)).then_some(ahead + off * 0.5)
    };
    cells.iter().enumerate().filter_map(|(i, b)| cost(b).map(|c| (i, c))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0)
}

/// O nome do grupo e, se há mais do que cabe, o caminho para todos.
fn group(ui: &mut egui::Ui, kind: Kind, total: usize, first: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if first { 26.0 } else { 34.0 }), Sense::hover());
    let y = r.bottom() - 12.0;
    ui.painter().text(pos2(r.left() + 20.0, y), Align2::LEFT_CENTER, kind.title(), FontId::proportional(FS_LABEL), MUTED);
    if total <= PER_KIND {
        return false;
    }
    let g = ui.painter().layout_no_wrap(format!("Ver {total}"), FontId::proportional(FS_LABEL), Color32::PLACEHOLDER);
    let b = Rect::from_min_size(pos2(r.right() - 20.0 - g.size().x, y - g.size().y / 2.0), g.size());
    let resp = ui.interact(b.expand2(vec2(8.0, 6.0)), egui::Id::unique(("search_more", kind.slot())), Sense::click());
    views::ui::named(&resp, true, &format!("Ver {total} em {}", kind.title()));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
    ui.painter().galley(b.min, g, mix(MUTED, STAR, hov));
    resp.clicked()
}

/// A imagem de um resultado: retrato redondo, objeto no quadro ou ícone.
fn picture(ui: &egui::Ui, store: &Store, e: &Entry, r: Rect) {
    let p = ui.painter();
    match e.icon.as_ref().filter(|i| store.has_asset(i)) {
        Some(i) if e.kind == Kind::Resonator => views::avatar(ui, store, r.shrink(1.0), Some(i), with_alpha(e.tint, 0.6)),
        Some(i) => {
            p.rect_filled(r, R_CONTROL, CONTROL);
            let pad = if matches!(e.kind, Kind::Weapon | Kind::Sonata) { 3.0 } else { 0.0 };
            views::paint_rounded_image(ui, &store.asset_uri(i), r.shrink(pad), R_CONTROL);
        }
        None => {
            p.rect_filled(r, R_CONTROL, CONTROL);
            theme::paint_icon(p, r.center(), e.glyph, (r.width() * 0.45).round(), TEXT);
        }
    }
}

/// Uma linha da lista, com o trecho que casou mais claro.
#[allow(clippy::too_many_arguments)]
fn row(ui: &egui::Ui, store: &Store, e: &Entry, hl: Option<(usize, usize)>, rect: Rect, on: bool, hover: bool, compact: bool) {
    let p = ui.painter();
    let back = rect.shrink2(vec2(S2, 1.0));
    if on || hover {
        p.rect_filled(back, R_CONTROL, with_alpha(STAR, if on { 0.09 } else { 0.04 }));
    }
    let d = if compact { 40.0 } else { 32.0 };
    let pic = Rect::from_center_size(pos2(back.left() + 12.0 + d / 2.0, rect.center().y), Vec2::splat(d));
    picture(ui, store, e, pic);
    let x = pic.right() + S3;
    let w = back.right() - x - if on && !compact { 30.0 } else { 8.0 };
    let chars: Vec<char> = e.label.chars().collect();
    let (a, b) = hl.map_or((0, chars.len()), |(a, b)| (a.min(chars.len()), b.min(chars.len())));
    let mut job = egui::text::LayoutJob::default();
    for (part, lit) in [(&chars[..a], false), (&chars[a..b], true), (&chars[b..], false)] {
        if !part.is_empty() {
            job.append(&part.iter().collect::<String>(), 0.0, egui::TextFormat { font_id: FontId::new(FS_BODY, theme::strong()), color: if lit { STAR } else { MUTED }, ..Default::default() });
        }
    }
    job.wrap = egui::text::TextWrapping { max_width: w.max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = p.layout_job(job);
    let top = rect.center().y - 18.0;
    p.galley(pos2(x, top), g, STAR);
    let sub = e.en.as_ref().filter(|_| hl.is_none()).map_or(e.sub.clone(), |en| format!("{} · {en}", e.sub));
    text_elided(p, pos2(x, top + 20.0), &sub, FontId::proportional(FS_LABEL), MUTED, w);
    if on && !compact {
        theme::paint_icon(p, pos2(back.right() - 16.0, rect.center().y), theme::icon::ENTER, 14.0, TEXT);
    }
}

/// Uma pessoa na abertura, com a arte.
fn face_card(ui: &egui::Ui, store: &Store, e: &Entry, r: Rect, on: bool) {
    let k = ui.ctx().animate_bool_with_time(egui::Id::unique(("search_face", e.id)), on, motion::QUICK);
    let p = ui.painter_at(r.intersect(ui.clip_rect()));
    p.rect_filled(r, R_PANEL, CONTROL);
    let art = store.detail(e.id).and_then(|d| d.art.card.clone());
    let zoom = if theme::reduced(ui.ctx()) { r } else { r.expand2(r.size() * 0.02 * k) };
    let uri = |a: &str| store.asset_uri(a);
    // Arte a caminho: o card espera liso. O retrato pequeno, esticado, só piscaria borrado.
    match (&art, &e.icon) {
        (Some(a), _) => {
            crate::assets::paint(&p, &uri(a), zoom, crate::assets::Fit::Cover, vec2(0.5, 0.06), R_PANEL as f32, Color32::WHITE);
        }
        (None, Some(i)) => views::paint_rounded_image(ui, &uri(i), Rect::from_min_size(r.min, Vec2::splat(r.width())), R_PANEL),
        _ => {}
    }
    let veil = Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * 0.45), r.max);
    theme::gradient(&p, veil, with_alpha(SHELL, 0.0), with_alpha(SHELL, 0.92), false);
    // O degradê é reto: os cantos do card voltam a ser da cor do painel.
    p.rect_stroke(r.expand(1.5), R_PANEL + 2, Stroke::new(3.0, PANEL), StrokeKind::Inside);
    p.rect_stroke(r, R_PANEL, Stroke::new(1.0, mix(LINE, STAR, k)), StrokeKind::Inside);
    let name = e.label.split(':').next().unwrap_or(&e.label);
    text_elided(&p, pos2(r.left() + 10.0, r.bottom() - 26.0), if e.label.starts_with("Rover") { &e.label } else { name }, FontId::new(FS_CONTROL, theme::strong()), STAR, r.width() - 20.0);
}

/// Uma tela ou ação na abertura.
fn tile(ui: &egui::Ui, e: &Entry, r: Rect, on: bool, compact: bool) {
    let k = ui.ctx().animate_bool_with_time(egui::Id::unique(("search_tile", &e.label)), on, 0.06);
    let p = ui.painter();
    p.rect_filled(r, R_CONTROL, with_alpha(STAR, if compact { 0.04 } else { 0.09 * k }));
    theme::paint_icon(p, pos2(r.left() + 20.0, r.center().y), e.glyph, 16.0, mix(MUTED, STAR, k));
    text_elided(p, pos2(r.left() + 38.0, r.center().y - 9.0), &e.label, FontId::proportional(FS_BODY), mix(TEXT, STAR, k), r.width() - 44.0);
}

fn footer(ui: &mut egui::Ui, r: Rect, listing: bool) {
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, LINE));
    ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(vec2(20.0, 0.0))).layout(Layout::left_to_right(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let keys: &[(&[&str], &str)] = if listing {
            &[(&["↑", "↓"], "escolher"), (&["Enter"], "abrir"), (&["Tab"], "filtrar por tipo"), (&["Esc"], "fechar")]
        } else {
            &[(&["↑", "↓", "←", "→"], "escolher"), (&["Enter"], "abrir"), (&["Esc"], "fechar")]
        };
        for (ks, what) in keys {
            for k in *ks {
                views::keycap(ui, k);
            }
            ui.label(RichText::new(*what).size(FS_LABEL).color(MUTED));
            ui.add_space(S3);
        }
    });
}

/// A barra no meio do cabeçalho. Devolve onde ficou e se foi clicada.
pub fn bar(ui: &egui::Ui, room: Rect) -> Option<(Rect, bool)> {
    let w = BAR_W.min(room.width());
    if w < 160.0 {
        return None;
    }
    let mid = ui.ctx().content_rect().center().x.max(room.left() + w / 2.0).min(room.right() - w / 2.0);
    let r = Rect::from_center_size(pos2(mid, room.center().y), vec2(w, BAR_H));
    let resp = ui.interact(r, egui::Id::unique("search_bar"), Sense::click());
    views::ui::named(&resp, true, "Buscar");
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
    let p = ui.painter();
    p.rect(r, R_PANEL, mix(BASE, CONTROL, 0.35 + 0.65 * hov), Stroke::new(1.0, mix(LINE, LINE_STRONG, hov)), StrokeKind::Inside);
    theme::paint_icon(p, pos2(r.left() + 18.0, r.center().y), theme::icon::SEARCH, 15.0, mix(MUTED, STAR, hov));
    let keys = p.layout_no_wrap("Ctrl K".to_owned(), FontId::monospace(FS_LABEL - 1.0), MUTED);
    let kx = r.right() - 12.0 - keys.size().x;
    p.galley(pos2(kx, r.center().y - keys.size().y / 2.0), keys, MUTED);
    text_elided(p, pos2(r.left() + 34.0, r.center().y - 8.0), HINT, FontId::proportional(FS_CONTROL), mix(MUTED, TEXT, hov), kx - r.left() - 46.0);
    motion::focus_ring(ui, &resp, r, R_PANEL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    Some((r, resp.clicked()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(q: &str, name: &str, en: Option<&str>, more: &str) -> Option<i32> {
        let hay = fold(&format!("{name} {} {more}", en.unwrap_or("")));
        match_score(&fold(q), name, en, &hay).map(|m| m.0)
    }

    #[test]
    fn comeco_do_nome_ganha_de_meio_e_ingles() {
        let start = score("cam", "Camellya", None, "").unwrap();
        let word = score("cam", "Garça-cambiante", None, "").unwrap();
        let en = score("crown", "Coroa", Some("Crownless"), "").unwrap();
        assert!(start > word && word > en);
    }

    #[test]
    fn letras_soltas_nao_contam() {
        assert_eq!(score("cam", "Cristal de Âmbar", None, ""), None);
        assert!(score("ea", "Pequeno Eabc", None, "").is_some());
        assert_eq!(score("an", "Camellya Panda", None, ""), None);
    }

    #[test]
    fn iniciais_caracteristicas_e_uma_tecla_errada() {
        assert!(score("cdf", "Coroa do Frio", None, "").is_some());
        assert!(score("espada criogenico", "Sanhua", None, "Criogênico · Espada").is_some());
        assert_eq!(score("espada termico", "Sanhua", None, "Criogênico · Espada"), None);
        for (q, ok) in [("cmellya", true), ("cammellya", true), ("camwllya", true), ("xamellya", false), ("camo", false)] {
            assert_eq!(typo(q, "Camellya"), ok, "{q}");
        }
    }

    #[test]
    fn tudo_mostra_poucos_de_cada_tipo() {
        let found: Vec<(i32, Hit)> = (0..12).map(|i| (100 - i, Hit { entry: i as usize, hl: None })).collect();
        let kinds = |h: &Hit| if h.entry.is_multiple_of(2) { Kind::Echo } else { Kind::Weapon };
        let g = grouped(&found, kinds);
        assert_eq!(g.len(), 2 * PER_KIND);
        assert!(g[..PER_KIND].iter().all(|h| kinds(h) == Kind::Echo));
        assert_eq!(grouped(&found, |_| Kind::Echo).len(), 12);
    }

    #[test]
    fn setas_andam_para_a_celula_do_lado() {
        let c = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(10.0, 10.0));
        // Duas linhas de três e uma embaixo.
        let cells = [c(0.0, 0.0), c(20.0, 0.0), c(40.0, 0.0), c(0.0, 20.0), c(20.0, 20.0), c(40.0, 20.0), c(0.0, 40.0)];
        assert_eq!(toward(&cells, 0, vec2(1.0, 0.0)), Some(1));
        assert_eq!(toward(&cells, 1, vec2(0.0, 1.0)), Some(4));
        assert_eq!(toward(&cells, 2, vec2(1.0, 0.0)), None);
        assert_eq!(toward(&cells, 5, vec2(0.0, 1.0)), Some(6));
    }
}
