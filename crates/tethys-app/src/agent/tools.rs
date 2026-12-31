//! O que a Náia pode consultar, abrir e mudar no app.
//!
//! Cada consulta devolve uma [`Piece`]: a tela mostra as linhas dela, e o texto que vai ao modelo sai das
//! mesmas linhas. Por isso o número da conversa é o número da tela de onde ele veio. Mudança devolve uma
//! [`Change`], com o antes e o depois, que se desfaz a qualquer hora ([`undo`]).

use crate::app::{Action, Section, Store, View};
use crate::roster;
use crate::views::calc::{bits, desk, CalcState};
use crate::views::crew::percent;
use crate::views::farm::{self, FarmPlan, Plans};
use crate::views::teams::SavedTeam;
use crate::views::{self, fold, loc, plural};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use tethys_agent::Tool;
use tethys_sync::model::{ExpKind, Library, Localized};

/// Quantas linhas uma lista longa mostra.
const MANY: usize = 12;
/// Tamanho de um texto do jogo dentro de uma peça (caracteres).
const PROSE: usize = 900;

/// O que as ferramentas leem e mudam: o mesmo estado que as telas usam.
pub struct World<'a> {
    pub ctx: &'a egui::Context,
    pub store: &'a Store,
    /// Quando a tela atual entrou (o elenco é relido a cada entrada).
    pub stamp: f64,
    pub favorites: &'a mut BTreeSet<u32>,
    pub farm: &'a mut Plans,
    pub calc: &'a mut CalcState,
}

/// A parte do app de onde uma resposta veio. São as seis do astrolábio.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Place {
    Library,
    Workshop,
    Farm,
    Convene,
    Archive,
    Collection,
}

impl Place {
    pub const ALL: [Place; 6] = [Place::Library, Place::Workshop, Place::Farm, Place::Convene, Place::Archive, Place::Collection];

    pub fn name(self) -> &'static str {
        match self {
            Place::Library => "Biblioteca",
            Place::Workshop => "Oficina",
            Place::Farm => "Plano de farm",
            Place::Convene => "Convene",
            Place::Archive => "Arquivo",
            Place::Collection => "Coleção",
        }
    }

    pub fn go(self) -> Go {
        Go::View(match self {
            Place::Library => View::Catalog,
            Place::Workshop => return Go::Main,
            Place::Farm => View::Farm,
            Place::Convene => View::Section(Section::Convene),
            Place::Archive => View::Archive(String::new()),
            Place::Collection => View::Catalog,
        })
    }
}

/// A tela de onde o dado saiu, para abrir com um clique.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Go {
    View(View),
    /// A build desta pessoa, na Oficina.
    Build(u32),
    /// O time principal, na Oficina.
    Main,
}

impl Go {
    pub fn action(&self) -> Action {
        match self {
            Go::View(v) => Action::Go(v.clone()),
            Go::Build(id) => Action::OpenBuild(*id),
            Go::Main => Action::OpenMain(0),
        }
    }
}

/// Uma resposta do app: o que a tela mostra e o que o modelo lê.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Piece {
    pub place: Place,
    pub title: String,
    pub rows: Vec<(String, String)>,
    /// O que falta saber ou de onde o dado vem.
    pub note: String,
    pub go: Option<Go>,
}

impl Piece {
    fn new(place: Place, title: impl Into<String>, go: impl Into<Option<Go>>) -> Piece {
        Piece { place, title: title.into(), rows: vec![], note: String::new(), go: go.into() }
    }

    fn row(&mut self, label: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.rows.push((label.into(), value.into()));
        self
    }

    pub fn text(&self) -> String {
        let mut s = format!("{} (tela: {})", self.title, self.place.name());
        for (a, b) in &self.rows {
            s += &format!("\n{a}: {b}");
        }
        if !self.note.is_empty() {
            s += &format!("\nNota: {}", self.note);
        }
        s
    }
}

/// Uma mudança já feita.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Change {
    pub place: Place,
    pub title: String,
    /// (o que é, antes, depois).
    pub rows: Vec<(String, String, String)>,
    pub go: Option<Go>,
    pub undone: bool,
    what: What,
}

impl Change {
    pub fn text(&self) -> String {
        let mut s = format!("Feito: {} (tela: {})", self.title, self.place.name());
        for (l, a, b) in &self.rows {
            s += &format!("\n{l}: era {a}, agora {b}");
        }
        s + "\nA pessoa pode desfazer aqui na conversa."
    }
}

/// O que mudou, com o bastante para voltar.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum What {
    Favorite { id: u32, after: bool },
    Farm { id: u32, before: Option<FarmPlan>, after: FarmPlan },
    Build { id: u32, before: desk::Knobs, after: desk::Knobs },
    Team { before: Option<SavedTeam>, after: SavedTeam },
}

/// O resultado de uma ferramenta.
#[derive(Debug)]
pub enum Done {
    Piece(Piece),
    Change(Change),
    /// Abrir outra tela.
    Open(Piece),
    /// Apagar a conversa: não tem volta, só depois do sim da pessoa.
    Erase,
}

// ---------------------------------------------------------------------------
// A lista que o modelo vê
// ---------------------------------------------------------------------------

/// Os nomes das telas que `abrir` conhece.
fn screens() -> [(&'static str, View); 11] {
    [
    ("inicio", View::Home),
    ("resonators", View::Catalog),
    ("armas", View::Weapons),
    ("echoes", View::Echoes),
    ("inimigos", View::Monsters),
    ("farm", View::Farm),
    ("convene", View::Section(Section::Convene)),
    ("oficina", View::Section(Section::Calc)),
    ("arquivo", View::Archive(String::new())),
    ("configuracoes", View::Settings),
        ("novidades", View::News),
    ]
}

/// As ferramentas. A lista é a mesma em todo pedido: trocar uma no meio de uma conversa invalida o que o
/// provedor já leu dela.
pub fn all() -> Vec<Tool> {
    let tool = |name: &str, about: &str, props: Value, need: &[&str]| Tool {
        name: name.into(),
        about: about.into(),
        input: json!({"type": "object", "properties": props, "required": need, "additionalProperties": false}),
    };
    let text = |about: &str| json!({"type": "string", "description": about});
    let int = |about: &str, lo: u32, hi: u32| json!({"type": "integer", "description": about, "minimum": lo, "maximum": hi});
    let who = text("Nome do Resonator, em português ou inglês");
    let build = json!({
        "nome": who,
        "nivel": int("Nível do Resonator", 1, 90),
        "cadeia": int("Cadeia de Ressonância (S0 a S6)", 0, 6),
        "arma": text("Nome da arma"),
        "nivel_arma": int("Nível da arma", 1, 90),
        "refino": int("Refinamento da arma (R1 a R5)", 1, 5),
    });
    let mut screens: Vec<&str> = screens().iter().map(|s| s.0).collect();
    screens.extend(["ficha", "arma", "build"]);
    vec![
        tool("procurar", "Procura um nome na biblioteca do jogo: Resonators, armas, ecos, sonatas, inimigos e materiais. Use quando não souber o nome exato.", json!({"texto": text("O que procurar")}), &["texto"]),
        tool(
            "resonator",
            "Ficha de um Resonator: elemento, arma, função, se a pessoa tem, armas recomendadas e com quem os guias o usam. Com detalhe, os textos das habilidades ou da cadeia.",
            json!({"nome": who, "detalhe": {"type": "string", "enum": ["resumo", "habilidades", "cadeia"]}}),
            &["nome"],
        ),
        tool("arma", "Ficha de uma arma: atributos no nível máximo, efeito e para quem o jogo a recomenda.", json!({"nome": text("Nome da arma")}), &["nome"]),
        tool("time_principal", "O time principal da pessoa, o dano de uma rotação e a parte de cada um.", json!({}), &[]),
        tool("build", "A build de um Resonator como está na Oficina: nível, cadeia, arma, ecos, atributos e dano.", json!({"nome": who}), &["nome"]),
        tool("testar_build", "Quanto o dano do time mudaria com outra arma, nível, cadeia ou refinamento. Só calcula: não muda nada. Use para responder se compensa.", build.clone(), &["nome"]),
        tool("farm", "O que falta farmar: sem nome, a soma do plano inteiro; com nome, só o plano daquele Resonator ou arma.", json!({"nome": text("Resonator ou arma")}), &[]),
        tool("pity", "O pity de cada banner, pelo histórico de convocações que a pessoa importou.", json!({}), &[]),
        tool("historia", "O que os personagens dizem de uma pessoa, lugar, grupo ou termo da história do jogo, com quem disse.", json!({"assunto": text("Nome do assunto")}), &["assunto"]),
        tool("colecao", "Quais Resonators e armas a pessoa tem e quais faltam.", json!({}), &[]),
        tool("abrir", "Abre uma tela do app para a pessoa ver. Só quando ela pedir para ir a algum lugar.", json!({"tela": {"type": "string", "enum": screens}, "nome": text("Para ficha, arma e build: de quem")}), &["tela"]),
        tool("favoritar", "Marca ou desmarca um Resonator como favorito.", json!({"nome": who, "favorito": {"type": "boolean"}}), &["nome", "favorito"]),
        tool(
            "plano_farm",
            "Põe ou tira um Resonator ou arma do plano de farm, ou muda de que nível até que nível ele vai.",
            json!({"nome": text("Resonator ou arma"), "no_plano": {"type": "boolean"}, "de": int("Nível atual", 1, 90), "ate": int("Nível alvo", 1, 90), "habilidades_ate": int("Nível alvo de todas as habilidades", 1, 10)}),
            &["nome"],
        ),
        tool("time_por", "Põe um Resonator no time principal, numa vaga livre ou no lugar de alguém.", json!({"nome": who, "no_lugar_de": text("Quem sai, se o time está cheio")}), &["nome"]),
        tool("time_tirar", "Tira um Resonator do time principal.", json!({"nome": who}), &["nome"]),
        tool("mudar_build", "Muda a build de um Resonator na Oficina: nível, cadeia, arma, nível ou refinamento dela. Só quando a pessoa pedir a mudança.", build, &["nome"]),
        tool("apagar_conversa", "Pede para apagar toda a conversa. Não tem volta: a pessoa confirma na tela.", json!({}), &[]),
    ]
}

/// Esta ferramenta lê o índice da história, que leva um instante para montar?
pub fn needs_archive(name: &str) -> bool {
    name == "historia"
}

// ---------------------------------------------------------------------------
// Argumentos e nomes
// ---------------------------------------------------------------------------

fn text_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn need<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    text_of(v, key).ok_or_else(|| format!("Falta “{key}”."))
}

/// Um inteiro na faixa. Modelos pequenos mandam o número como texto.
fn int_of(v: &Value, key: &str, lo: u32, hi: u32) -> Result<Option<u32>, String> {
    let Some(x) = v.get(key).filter(|x| !x.is_null()) else { return Ok(None) };
    let n = x.as_u64().or_else(|| x.as_f64().filter(|f| f.fract() == 0.0 && *f >= 0.0).map(|f| f as u64)).or_else(|| x.as_str()?.trim().parse().ok());
    match n {
        Some(n) if (u64::from(lo)..=u64::from(hi)).contains(&n) => Ok(Some(n as u32)),
        _ => Err(format!("“{key}” vai de {lo} a {hi}.")),
    }
}

fn bool_of(v: &Value, key: &str) -> Result<Option<bool>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(Value::String(s)) if s == "true" || s == "false" => Ok(Some(s == "true")),
        Some(_) => Err(format!("“{key}” é verdadeiro ou falso.")),
    }
}

/// O que casa com `q` pelo nome, em qualquer idioma: o igual ganha, depois o que começa, depois o que contém.
/// Vários com a mesma força é dúvida, e quem pediu escolhe.
fn find<'a>(what: &str, q: &str, all: impl Iterator<Item = (u32, &'a Localized)>) -> Result<u32, String> {
    let f = fold(q);
    let mut hits: Vec<(u8, u32, &str)> = vec![];
    for (id, name) in all {
        let best = name.values().map(|n| fold(n)).filter_map(|n| if n == f { Some(0) } else if n.starts_with(&f) { Some(1) } else { n.contains(&f).then_some(2) }).min();
        if let Some(k) = best {
            hits.push((k, id, loc(name)));
        }
    }
    let Some(top) = hits.iter().map(|h| h.0).min() else { return Err(format!("Não há {what} com o nome “{q}” na biblioteca. Use “procurar” para achar o nome certo.")) };
    hits.retain(|h| h.0 == top);
    if hits.len() > 1 {
        let names: Vec<&str> = hits.iter().take(MANY).map(|h| h.2).collect();
        return Err(format!("“{q}” serve para mais de um: {}. Diga qual.", names.join(", ")));
    }
    Ok(hits[0].1)
}

fn library(w: &World) -> Result<std::sync::Arc<Library>, String> {
    w.store.library.clone().ok_or_else(|| "A biblioteca ainda não foi sincronizada, então o app não tem esse dado.".into())
}

fn person(lib: &Library, q: &str) -> Result<u32, String> {
    find("Resonator", q, lib.resonators.iter().map(|r| (r.id, &r.name)))
}

fn weapon(lib: &Library, q: &str) -> Result<u32, String> {
    find("arma", q, lib.weapons.iter().map(|w| (w.id, &w.name)))
}

fn name(lib: &Library, id: u32) -> String {
    lib.resonator(id).map(|r| &r.name).or_else(|| lib.weapon(id).map(|w| &w.name)).map_or_else(|| "alguém fora da biblioteca".into(), |n| loc(n).to_owned())
}

fn names(lib: &Library, ids: &[u32]) -> String {
    ids.iter().map(|id| name(lib, *id)).collect::<Vec<_>>().join(", ")
}

/// Um texto do jogo numa linha, sem as marcas de destaque.
fn prose(s: &str) -> String {
    let s = views::prose(s).replace("**", "").split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= PROSE {
        return s;
    }
    s.chars().take(PROSE).collect::<String>() + "…"
}

fn stars(n: u8) -> String {
    format!("{n}★")
}

// ---------------------------------------------------------------------------
// Execução
// ---------------------------------------------------------------------------

/// Roda uma ferramenta. `Err` é uma frase para o modelo se corrigir; nada mudou.
pub fn run(w: &mut World, tool: &str, input: &Value) -> Result<Done, String> {
    let piece = |p: Result<Piece, String>| p.map(Done::Piece);
    match tool {
        "procurar" => piece(search(w, need(input, "texto")?)),
        "resonator" => piece(resonator(w, need(input, "nome")?, text_of(input, "detalhe").unwrap_or("resumo"))),
        "arma" => piece(weapon_page(w, need(input, "nome")?)),
        "time_principal" => piece(team(w)),
        "build" => piece(build(w, need(input, "nome")?)),
        "testar_build" => piece(weigh(w, input)),
        "farm" => piece(farm_left(w, text_of(input, "nome"))),
        "pity" => piece(pity(w)),
        "historia" => piece(story(w, need(input, "assunto")?)),
        "colecao" => piece(collection(w)),
        "abrir" => open(w, need(input, "tela")?, text_of(input, "nome")).map(Done::Open),
        "favoritar" => favorite(w, input).map(Done::Change),
        "plano_farm" => plan(w, input).map(Done::Change),
        "time_por" => team_in(w, input).map(Done::Change),
        "time_tirar" => team_out(w, input).map(Done::Change),
        "mudar_build" => change_build(w, input).map(Done::Change),
        "apagar_conversa" => Ok(Done::Erase),
        _ => Err(format!("Não existe a ferramenta “{tool}”.")),
    }
}

fn search(w: &World, q: &str) -> Result<Piece, String> {
    let lib = library(w)?;
    let f = fold(q);
    let hit = |n: &Localized| n.values().any(|v| fold(v).contains(&f));
    let mut p = Piece::new(Place::Library, format!("Busca por “{q}”"), None);
    let mut n = 0;
    let mut add = |kind: &str, name: &Localized, more: String| {
        if hit(name) {
            n += 1;
            if n <= MANY {
                p.row(kind, if more.is_empty() { loc(name).to_owned() } else { format!("{} ({more})", loc(name)) });
            }
        }
    };
    for r in &lib.resonators {
        add("Resonator", &r.name, stars(r.rarity));
    }
    for x in &lib.weapons {
        add("Arma", &x.name, stars(x.rarity));
    }
    for x in &lib.sonatas {
        add("Sonata", &x.name, String::new());
    }
    let mut seen = BTreeSet::new();
    for x in lib.echoes.iter().filter(|x| seen.insert(loc(&x.name))) {
        add("Eco", &x.name, x.cost.map(|c| format!("custo {c}")).unwrap_or_default());
    }
    for x in &lib.monsters {
        add("Inimigo", &x.name, String::new());
    }
    for x in &lib.items {
        add("Material", &x.name, String::new());
    }
    if n == 0 {
        return Err(format!("Nada na biblioteca tem “{q}” no nome."));
    }
    if n > MANY {
        p.note = format!("Mais {} com esse nome.", n - MANY);
    }
    Ok(p)
}

fn owned_line(w: &World, id: u32) -> String {
    let r = roster::get(w.ctx, w.store, w.stamp);
    match (r.source(id), r.sequence(id)) {
        (Some(s), Some(n)) => format!("sim, S{n} ({})", s.label()),
        (Some(s), None) => format!("sim ({})", s.label()),
        (None, _) if r.has_history || r.manual.contains_key(&id) => "não consta".into(),
        (None, _) => "o app não sabe: não há histórico importado nem marcação".into(),
    }
}

fn resonator(w: &World, q: &str, detail: &str) -> Result<Piece, String> {
    let lib = library(w)?;
    let id = person(&lib, q)?;
    let r = lib.resonator(id).ok_or("Sem ficha.")?;
    let mut p = Piece::new(Place::Library, loc(&r.name), Go::View(View::Resonator(id)));
    let d = w.store.detail(id);
    if detail != "resumo" {
        let d = d.ok_or("A biblioteca não tem a ficha completa dessa pessoa.")?;
        if detail == "cadeia" {
            p.title += ", cadeia";
            for c in &d.chain {
                p.row(format!("S{} {}", c.index, c.name), prose(&c.description));
            }
        } else {
            p.title += ", habilidades";
            for s in &d.skills {
                p.row(format!("{}: {}", s.kind, s.name), prose(&s.description));
            }
        }
        if p.rows.is_empty() {
            return Err("A biblioteca não tem esses textos.".into());
        }
        return Ok(p);
    }
    p.row("Raridade", stars(r.rarity));
    if let Some(e) = lib.element(r.element_id) {
        p.row("Elemento", loc(&e.name));
    }
    if let Some(t) = lib.weapon_type(r.weapon_type_id) {
        p.row("Arma", loc(&t.name));
    }
    p.row("Você tem", owned_line(w, id));
    if let Some(d) = d {
        if !d.tags.is_empty() {
            p.row("Função", d.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "));
        }
        for s in &d.stats {
            if let Some(x) = s.levels.last() {
                p.row(format!("{} no nível {}", s.name, x.level), if x.display.is_empty() { bits::full(x.value) } else { x.display.clone() });
            }
        }
        if !d.recommended_weapons.is_empty() {
            p.row("Armas que o jogo recomenda", names(&lib, &d.recommended_weapons));
        }
        if let Some(t) = &d.team {
            p.row("Time do guia mais curtido", names(&lib, &t.slots.iter().map(|s| s.main).collect::<Vec<_>>()));
            let mates: Vec<String> = t.presence.iter().take(6).map(|(id, n)| format!("{} {}%", name(&lib, *id), views::teams::pct(*n, t.guides))).collect();
            if !mates.is_empty() {
                p.row("Nos guias, joga com", mates.join(", "));
                p.note = format!("Porcentagem dos {} guias da comunidade na plataforma da Kuro que levam cada colega.", t.guides);
            }
        }
    }
    Ok(p)
}

fn weapon_page(w: &World, q: &str) -> Result<Piece, String> {
    let lib = library(w)?;
    let id = weapon(&lib, q)?;
    let x = lib.weapon(id).ok_or("Sem ficha.")?;
    let mut p = Piece::new(Place::Library, loc(&x.name), Go::View(View::Weapon(id)));
    p.row("Raridade", stars(x.rarity));
    if let Some(t) = lib.weapon_type(x.weapon_type_id) {
        p.row("Tipo", loc(&t.name));
    }
    if let Some(d) = w.store.weapon_detail(id) {
        for s in &d.stats {
            if let Some(x) = s.levels.last() {
                p.row(format!("{} no nível {}", s.name, x.level), if x.display.is_empty() { bits::full(x.value) } else { x.display.clone() });
            }
        }
        if let Some(t) = &d.passive {
            p.row(d.passive_name.clone().unwrap_or_else(|| "Efeito".into()), prose(t));
            p.note = "Valores separados por barra são do refinamento 1 ao 5.".into();
        }
    }
    let used = w.store.usage();
    if let Some(u) = used.get(&id).filter(|u| !u.recommended_by.is_empty()) {
        p.row("O jogo recomenda para", names(&lib, &u.recommended_by));
    }
    let r = roster::get(w.ctx, w.store, w.stamp);
    if r.has_history {
        p.row("Você tem", r.refinement(id).map_or("sem cópia no histórico".into(), |n| format!("sim, R{n} pelo histórico")));
    }
    Ok(p)
}

fn team(w: &mut World) -> Result<Piece, String> {
    let lib = library(w)?;
    let mut p = Piece::new(Place::Workshop, "Time principal", Go::Main);
    let Some((dealt, seats)) = w.calc.main_count(w.ctx, w.store, w.stamp) else {
        p.note = "Ainda não há time principal. Dá para montar um na Oficina.".into();
        return Ok(p);
    };
    p.row("Dano de uma rotação", if dealt > 0.0 { bits::dmg(dealt) } else { "sem conta para este time".into() });
    for (id, share) in &seats {
        p.row(name(&lib, *id), share.map_or("sem conta".into(), |s| format!("{} do dano", percent(s))));
    }
    p.note = "Com as builds e o alvo que estão na Oficina.".into();
    Ok(p)
}

fn build(w: &mut World, q: &str) -> Result<Piece, String> {
    let lib = library(w)?;
    let id = person(&lib, q)?;
    let s = w.calc.sheet(w.ctx, w.store, w.stamp, id).ok_or("A Oficina não tem essa build.")?;
    let mut p = Piece::new(Place::Workshop, format!("Build de {}", name(&lib, id)), Go::Build(id));
    p.row("Nível", s.level.to_string()).row("Cadeia", format!("S{}", s.chain));
    p.row("Arma", s.weapon.map_or("nenhuma".into(), |x| format!("{}, nível {}, R{}", name(&lib, x), s.weapon_level, s.rank)));
    p.row("Habilidades", s.talents.iter().map(|(n, l)| format!("{n} {l}")).collect::<Vec<_>>().join(", "));
    p.rows.extend(s.echoes);
    p.rows.extend(s.stats);
    if s.dealt > 0.0 {
        let with = if s.team.len() > 1 { format!("Dano de uma rotação do time ({})", names(&lib, &s.team)) } else { "Dano de uma rotação, sem time".into() };
        p.row(with, bits::dmg(s.dealt));
        if let Some(x) = s.share.filter(|_| s.team.len() > 1) {
            p.row(format!("Parte de {}", name(&lib, id)), percent(x));
        }
    }
    p.note = if s.mine { "Build que você ajustou. Atributos fora de luta.".into() } else { "Ainda é a build do guia: você não mudou nada nela. Atributos fora de luta.".into() };
    Ok(p)
}

/// A pessoa e o que trocar nela.
fn wish(lib: &Library, input: &Value) -> Result<(u32, desk::Wish), String> {
    let id = person(lib, need(input, "nome")?)?;
    let arma = text_of(input, "arma").map(|q| weapon(lib, q)).transpose()?;
    if let Some(a) = arma {
        let (r, x) = (lib.resonator(id).map(|r| r.weapon_type_id), lib.weapon(a).map(|x| x.weapon_type_id));
        if r != x {
            let kind = r.and_then(|t| lib.weapon_type(t)).map_or("outro tipo", |t| loc(&t.name));
            return Err(format!("{} não usa {}: a arma dessa pessoa é {kind}.", name(lib, id), name(lib, a)));
        }
    }
    let small = |v: Option<u32>| v.map(|v| v as u8);
    let wish = desk::Wish {
        level: int_of(input, "nivel", 1, 90)?,
        chain: small(int_of(input, "cadeia", 0, 6)?),
        weapon: arma,
        weapon_level: int_of(input, "nivel_arma", 1, 90)?,
        rank: small(int_of(input, "refino", 1, 5)?),
    };
    if wish.is_empty() {
        return Err("Diga o que trocar: nível, cadeia, arma, nível da arma ou refinamento.".into());
    }
    Ok((id, wish))
}

fn wish_line(lib: &Library, k: &desk::Wish) -> String {
    let mut v = vec![];
    if let Some(l) = k.level {
        v.push(format!("nível {l}"));
    }
    if let Some(c) = k.chain {
        v.push(format!("S{c}"));
    }
    if let Some(x) = k.weapon {
        v.push(name(lib, x));
    }
    if let Some(l) = k.weapon_level {
        v.push(format!("arma no nível {l}"));
    }
    if let Some(r) = k.rank {
        v.push(format!("R{r}"));
    }
    v.join(", ")
}

fn weigh(w: &mut World, input: &Value) -> Result<Piece, String> {
    let lib = library(w)?;
    let (id, wish) = wish(&lib, input)?;
    let x = w.calc.weigh(w.ctx, w.store, w.stamp, id, &wish).ok_or("A Oficina não consegue fazer essa conta.")?;
    if x.before <= 0.0 {
        return Err("O app ainda não tem a conta de dano deste time.".into());
    }
    let mut p = Piece::new(Place::Workshop, format!("{} com {}", name(&lib, id), wish_line(&lib, &wish)), Go::Build(id));
    p.row("Dano de uma rotação hoje", bits::dmg(x.before)).row("Com a troca", bits::dmg(x.after)).row("Diferença", bits::gain(x.after / x.before - 1.0));
    p.note = format!("Só um teste: nada mudou. Conta feita com {}.", if x.team.len() > 1 { format!("o time {}", names(&lib, &x.team)) } else { "essa pessoa sem time".into() });
    Ok(p)
}

/// O plano pronto para somar, com o que a ficha permite, e a frase dele.
fn costs(w: &World, id: u32, plan: &FarmPlan) -> Option<(FarmPlan, String, Vec<tethys_sync::model::ItemCost>)> {
    let mut plan = plan.clone();
    if let Some(d) = w.store.detail(id) {
        plan.normalize(&d);
        let line = plan.summary(&d);
        return Some((plan.clone(), line, plan.total(&d, &w.store.exp_items(ExpKind::Resonator))));
    }
    let d = w.store.weapon_detail(id)?;
    plan.normalize_weapon(&d);
    let line = plan.weapon_summary(&d);
    let parts = plan.weapon_parts(&d);
    Some((plan, line, views::sum_costs(parts.iter().map(|x| &x.1))))
}

fn farm_left(w: &World, q: Option<&str>) -> Result<Piece, String> {
    let lib = library(w)?;
    let mut p = Piece::new(Place::Farm, "Plano de farm", Go::View(View::Farm));
    let mut all = vec![];
    match q {
        Some(q) => {
            let id = person(&lib, q).or_else(|e| weapon(&lib, q).map_err(|_| e))?;
            p.title = format!("Farm de {}", name(&lib, id));
            let plan = w.farm.get(&id).cloned();
            if !plan.as_ref().is_some_and(|p| p.tracked) {
                p.note = "Fora do plano de farm: a conta vai do nível atual até o alvo que está na ficha.".into();
            }
            let (_, line, items) = costs(w, id, &plan.unwrap_or_default()).ok_or("A biblioteca não tem os custos.")?;
            p.row("Alvo", line);
            all = items;
        }
        None => {
            let ids: Vec<u32> = w.farm.iter().filter(|(_, p)| p.tracked).map(|(id, _)| *id).collect();
            if ids.is_empty() {
                p.note = "O plano está vazio. Dá para pôr alguém pela ficha ou por aqui.".into();
                return Ok(p);
            }
            for id in ids {
                if let Some((_, line, items)) = costs(w, id, &w.farm[&id]) {
                    p.row(name(&lib, id), line);
                    all.extend(items);
                }
            }
        }
    }
    let mut all = views::sum_costs(all.iter());
    farm::sort_items(&mut all);
    let (done, have) = farm::stock(w.ctx);
    let mats: Vec<_> = all.iter().filter(|i| i.id != farm::GOLD).collect();
    let left: Vec<(String, u32, u32)> = mats.iter().map(|i| (views::item_name(w.store, i.id), i.count - farm::got_of(&done, &have, i), i.count)).filter(|x| x.1 > 0).collect();
    p.row("Materiais prontos", format!("{} de {}", mats.len() - left.len(), mats.len()));
    for (n, miss, of) in left {
        p.row(n, if miss == of { format!("faltam {}", bits::full(f64::from(miss))) } else { format!("faltam {} de {}", bits::full(f64::from(miss)), bits::full(f64::from(of))) });
    }
    if let Some(g) = all.iter().find(|i| i.id == farm::GOLD) {
        p.row(views::item_name(w.store, farm::GOLD), bits::full(f64::from(g.count)));
    }
    Ok(p)
}

fn pity(w: &World) -> Result<Piece, String> {
    let mut p = Piece::new(Place::Convene, "Pity de cada banner", Go::View(View::Section(Section::Convene)));
    let (all, accounts) = views::convene::brief(&w.store.data_dir).map_err(|_| "O histórico de convocações não abriu.")?;
    if all.is_empty() {
        p.note = "Nenhum histórico de convocações importado. Importe na tela Convene para o app saber o pity.".into();
        return Ok(p);
    }
    for b in all {
        let mut s = format!("{} de {}", b.pity, b.hard);
        if let Some(n) = b.next {
            s += &format!(", {}", n.to_lowercase());
        }
        s += &format!(". {}, {} 5★", plural(b.total, "tiro", "tiros"), b.fives);
        if let Some(a) = b.average {
            s += &format!(", média de {}", bits::dec(a, 1));
        }
        p.row(b.name, s);
    }
    p.note = "Só conta os tiros que o histórico importado trouxe.".into();
    if accounts > 1 {
        p.note += " Há mais de uma conta: esta é a importada por último.";
    }
    Ok(p)
}

fn story(w: &World, q: &str) -> Result<Piece, String> {
    let lib = library(w)?;
    let a = w.store.archive().ok_or("O Arquivo ainda está sendo montado.")?;
    let i = *a.search(q).first().ok_or_else(|| format!("Ninguém fala de “{q}” nos textos que o app tem."))?;
    let s = &a.subjects[i];
    let mut p = Piece::new(Place::Archive, format!("Quem fala de {}", s.name), Go::View(View::Archive(s.key.clone())));
    for v in s.voices.iter().take(6) {
        p.row(name(&lib, v.who), format!("{} ({}: {})", prose(&v.text), v.source.title().to_lowercase(), v.title));
    }
    if s.voices.len() > 6 {
        p.note = format!("6 de {} trechos. Os outros estão no Arquivo.", s.voices.len());
    }
    Ok(p)
}

fn collection(w: &World) -> Result<Piece, String> {
    let lib = library(w)?;
    let r = roster::get(w.ctx, w.store, w.stamp);
    let mut p = Piece::new(Place::Collection, "Quem você tem", Go::View(View::Catalog));
    p.row("Resonators", format!("{} de {}", r.owned.len(), lib.resonators.len()));
    let line = |id: u32| r.sequence(id).map_or_else(|| name(&lib, id), |s| format!("{} S{s}", name(&lib, id)));
    for rarity in [5u8, 4] {
        let (yes, no): (Vec<_>, Vec<_>) = lib.resonators.iter().filter(|x| x.rarity == rarity).partition(|x| r.has(x.id));
        if !yes.is_empty() {
            p.row(format!("Você tem, {}", stars(rarity)), yes.iter().map(|x| line(x.id)).collect::<Vec<_>>().join(", "));
        }
        if !no.is_empty() && (r.has_history || !r.manual.is_empty()) {
            p.row(format!("Não constam, {}", stars(rarity)), no.iter().map(|x| loc(&x.name)).collect::<Vec<_>>().join(", "));
        }
    }
    let arms: Vec<String> = lib.weapons.iter().filter(|x| x.rarity == 5).filter_map(|x| Some(format!("{} R{}", loc(&x.name), r.refinement(x.id)?))).collect();
    if !arms.is_empty() {
        p.row("Armas 5★ no histórico", arms.join(", "));
    }
    p.note = if r.has_history { "Vem do histórico de convocações e do que você marcou. Quem veio de evento só aparece se você marcar.".into() } else { "Sem histórico importado, o app só sabe do Rover e de quem você marcou.".into() };
    Ok(p)
}

fn open(w: &World, screen: &str, q: Option<&str>) -> Result<Piece, String> {
    let lib = library(w);
    let of = || q.ok_or_else(|| "Diga de quem é a tela, em “nome”.".to_owned());
    let (title, go, place) = match screen {
        "ficha" => {
            let id = person(lib.as_ref()?, of()?)?;
            (name(lib.as_ref()?, id), Go::View(View::Resonator(id)), Place::Library)
        }
        "arma" => {
            let id = weapon(lib.as_ref()?, of()?)?;
            (name(lib.as_ref()?, id), Go::View(View::Weapon(id)), Place::Library)
        }
        "build" => {
            let id = person(lib.as_ref()?, of()?)?;
            (format!("Build de {}", name(lib.as_ref()?, id)), Go::Build(id), Place::Workshop)
        }
        _ => {
            let (_, v) = screens().into_iter().find(|s| s.0 == screen).ok_or_else(|| format!("Não existe a tela “{screen}”."))?;
            let (title, place) = match &v {
                View::Home => ("Início", Place::Library),
                View::Catalog => ("Resonators", Place::Library),
                View::Weapons => ("Armas", Place::Library),
                View::Echoes => ("Echoes", Place::Library),
                View::Monsters => ("Inimigos", Place::Library),
                View::Farm => ("Plano de farm", Place::Farm),
                View::Section(Section::Convene) => ("Convene e pity", Place::Convene),
                View::Section(_) => ("Oficina", Place::Workshop),
                View::Archive(_) => ("Arquivo", Place::Archive),
                View::Settings => ("Configurações", Place::Library),
                _ => ("Novidades", Place::Library),
            };
            (title.to_owned(), Go::View(v), place)
        }
    };
    let mut p = Piece::new(place, title, go);
    p.note = "Tela aberta.".into();
    Ok(p)
}

// ---------------------------------------------------------------------------
// Mudanças
// ---------------------------------------------------------------------------

fn yes(b: bool) -> String {
    if b { "sim" } else { "não" }.into()
}

fn favorite(w: &mut World, input: &Value) -> Result<Change, String> {
    let lib = library(w)?;
    let id = person(&lib, need(input, "nome")?)?;
    let after = bool_of(input, "favorito")?.ok_or("Falta “favorito”.")?;
    if w.favorites.contains(&id) == after {
        return Err(format!("{} já está assim. Nada mudou.", name(&lib, id)));
    }
    set_favorite(w, id, after);
    let title = if after { format!("{} nos favoritos", name(&lib, id)) } else { format!("{} fora dos favoritos", name(&lib, id)) };
    Ok(Change { place: Place::Library, title, rows: vec![("Favorito".into(), yes(!after), yes(after))], go: Some(Go::View(View::Resonator(id))), undone: false, what: What::Favorite { id, after } })
}

fn set_favorite(w: &mut World, id: u32, on: bool) {
    if on {
        w.favorites.insert(id);
    } else {
        w.favorites.remove(&id);
    }
}

fn skills_line(p: &FarmPlan) -> String {
    p.skills.iter().map(|s| format!("{}→{}", s.0, s.1)).collect::<Vec<_>>().join(", ")
}

fn plan(w: &mut World, input: &Value) -> Result<Change, String> {
    let lib = library(w)?;
    let q = need(input, "nome")?;
    let id = person(&lib, q).or_else(|e| weapon(&lib, q).map_err(|_| e))?;
    let before = w.farm.get(&id).cloned();
    let (was, _, _) = costs(w, id, &before.clone().unwrap_or_default()).ok_or("A biblioteca não tem os custos.")?;
    let mut now = was.clone();
    let caps = match (w.store.detail(id), w.store.weapon_detail(id)) {
        (Some(d), _) => farm::caps(&d),
        (_, Some(d)) => farm::weapon_caps(&d),
        _ => vec![],
    };
    let level = |key: &str| -> Result<Option<u32>, String> {
        let v = int_of(input, key, 1, 90)?;
        match v.filter(|v| !caps.contains(v)) {
            Some(v) => Err(format!("O plano vai de ascensão em ascensão, e {v} não é um marco. Os marcos são {}.", caps.iter().map(u32::to_string).collect::<Vec<_>>().join(", "))),
            None => Ok(v),
        }
    };
    let (from, to, skills) = (level("de")?, level("ate")?, int_of(input, "habilidades_ate", 1, 10)?);
    now.from = from.unwrap_or(now.from);
    now.to = to.unwrap_or(now.to);
    if now.from > now.to {
        return Err(format!("O nível atual ({}) passa do alvo ({}).", now.from, now.to));
    }
    if let Some(s) = skills {
        if now.skills.is_empty() {
            return Err("Aqui não há habilidades para subir.".into());
        }
        now.skills.iter_mut().for_each(|x| x.1 = (s as u8).max(x.0));
    }
    // Mexer no plano de alguém que não está nele é querer que esteja.
    now.tracked = bool_of(input, "no_plano")?.unwrap_or(true);
    if now == was {
        return Err("O plano já está assim. Nada mudou.".into());
    }
    let mut rows = vec![];
    let mut row = |l: &str, a: String, b: String| {
        if a != b {
            rows.push((l.to_owned(), a, b));
        }
    };
    row("No plano", yes(was.tracked), yes(now.tracked));
    row("Níveis", format!("{} → {}", was.from, was.to), format!("{} → {}", now.from, now.to));
    row("Habilidades", skills_line(&was), skills_line(&now));
    let title = match (was.tracked, now.tracked) {
        (false, true) => format!("{} no plano de farm", name(&lib, id)),
        (true, false) => format!("{} fora do plano de farm", name(&lib, id)),
        _ => format!("Plano de {}", name(&lib, id)),
    };
    w.farm.insert(id, now.clone());
    Ok(Change { place: Place::Farm, title, rows, go: Some(Go::View(View::Farm)), undone: false, what: What::Farm { id, before, after: now } })
}

fn team_line(lib: &Library, t: Option<&SavedTeam>) -> String {
    t.map(|t| names(lib, &t.members().collect::<Vec<_>>())).filter(|s| !s.is_empty()).unwrap_or_else(|| "vazio".into())
}

fn team_change(w: &mut World, lib: &Library, title: String, f: impl FnOnce(&mut views::teams::TeamsState) -> bool) -> Option<Change> {
    let dealt = |w: &mut World| w.calc.main_count(w.ctx, w.store, w.stamp).map(|x| x.0).filter(|d| *d > 0.0).map_or("sem conta".into(), bits::dmg);
    let had = dealt(w);
    let (before, after) = w.calc.edit_main(w.ctx, w.store, f)?;
    let rows = vec![("Time".into(), team_line(lib, before.as_ref()), team_line(lib, Some(&after))), ("Dano de uma rotação".into(), had, dealt(w))];
    Some(Change { place: Place::Workshop, title, rows, go: Some(Go::Main), undone: false, what: What::Team { before, after } })
}

fn team_in(w: &mut World, input: &Value) -> Result<Change, String> {
    let lib = library(w)?;
    let id = person(&lib, need(input, "nome")?)?;
    let out = text_of(input, "no_lugar_de").map(|q| person(&lib, q)).transpose()?;
    let team = w.calc.main_team(w.ctx, w.store);
    if team.as_ref().is_some_and(|t| t.place(id).is_some()) {
        return Err(format!("{} já está no time principal.", name(&lib, id)));
    }
    let slot = match out {
        Some(o) => Some(team.as_ref().and_then(|t| t.place(o)).ok_or_else(|| format!("{} não está no time principal: {}.", name(&lib, o), team_line(&lib, team.as_ref())))?),
        None if team.as_ref().is_some_and(SavedTeam::full) => return Err(format!("O time está cheio: {}. Diga quem sai, em “no_lugar_de”.", team_line(&lib, team.as_ref()))),
        None => None,
    };
    let title = match out {
        Some(o) => format!("{} no lugar de {}", name(&lib, id), name(&lib, o)),
        None => format!("{} no time principal", name(&lib, id)),
    };
    team_change(w, &lib, title, |c| c.join(id, slot)).ok_or("Não deu para mudar o time.".into())
}

fn team_out(w: &mut World, input: &Value) -> Result<Change, String> {
    let lib = library(w)?;
    let id = person(&lib, need(input, "nome")?)?;
    team_change(w, &lib, format!("{} fora do time principal", name(&lib, id)), |c| c.leave(id)).ok_or_else(|| format!("{} não está no time principal.", name(&lib, id)))
}

/// Cada campo que muda numa build, com o valor que a tela mostra.
fn build_rows(lib: &Library, a: &desk::Sheet, b: &desk::Sheet) -> Vec<(String, String, String)> {
    let arma = |s: &desk::Sheet| s.weapon.map_or("nenhuma".into(), |w| name(lib, w));
    let all = [
        ("Nível", a.level.to_string(), b.level.to_string()),
        ("Cadeia", format!("S{}", a.chain), format!("S{}", b.chain)),
        ("Arma", arma(a), arma(b)),
        ("Nível da arma", a.weapon_level.to_string(), b.weapon_level.to_string()),
        ("Refinamento", format!("R{}", a.rank), format!("R{}", b.rank)),
    ];
    all.into_iter().filter(|r| r.1 != r.2).map(|(l, x, y)| (l.to_owned(), x, y)).collect()
}

fn change_build(w: &mut World, input: &Value) -> Result<Change, String> {
    let lib = library(w)?;
    let (id, wish) = wish(&lib, input)?;
    let no = || "A Oficina não tem essa build.".to_owned();
    let a = w.calc.sheet(w.ctx, w.store, w.stamp, id).ok_or_else(no)?;
    let (before, after) = w.calc.adjust(w.ctx, w.store, w.stamp, id, &wish).ok_or_else(no)?;
    let b = w.calc.sheet(w.ctx, w.store, w.stamp, id).ok_or_else(no)?;
    let mut rows = build_rows(&lib, &a, &b);
    if rows.is_empty() {
        w.calc.restore(w.ctx, w.store, id, &before);
        return Err("A build já está assim. Nada mudou.".into());
    }
    if a.dealt > 0.0 && b.dealt > 0.0 {
        rows.push((if a.team.len() > 1 { "Dano de uma rotação do time" } else { "Dano de uma rotação" }.into(), bits::dmg(a.dealt), bits::dmg(b.dealt)));
    }
    Ok(Change { place: Place::Workshop, title: format!("Build de {}", name(&lib, id)), rows, go: Some(Go::Build(id)), undone: false, what: What::Build { id, before, after } })
}

// ---------------------------------------------------------------------------
// Desfazer
// ---------------------------------------------------------------------------

/// Como terminou um pedido de desfazer.
#[derive(Debug, PartialEq)]
pub enum Undo {
    Done,
    /// A pessoa mexeu no mesmo lugar depois: como está agora. Só volta se ela confirmar.
    Differs(String),
    /// Não há mais o que voltar.
    Gone(String),
}

/// Volta uma mudança. Sem `force`, o que a pessoa mudou depois não é perdido.
pub fn undo(w: &mut World, c: &Change, force: bool) -> Undo {
    let Ok(lib) = library(w) else { return Undo::Gone("Sem a biblioteca não dá para desfazer.".into()) };
    match &c.what {
        What::Favorite { id, after } => {
            // Só há dois estados: se já não está como ela deixou, já voltou.
            set_favorite(w, *id, !after);
            Undo::Done
        }
        What::Farm { id, before, after } => {
            let now = w.farm.get(id).cloned();
            let set = |p: &FarmPlan| (p.from, p.to, p.tracked, p.skills.clone());
            if !force && now.as_ref().map(set) != Some(set(after)) {
                let line = now.as_ref().and_then(|p| costs(w, *id, p)).map_or("sem plano".into(), |x| format!("{}, {}", x.1, if x.0.tracked { "no plano" } else { "fora do plano" }));
                return Undo::Differs(line);
            }
            match (before, now) {
                (None, Some(n)) if n == *after => drop(w.farm.remove(id)),
                (b, n) => {
                    let b = b.clone().unwrap_or_default();
                    // Os nós e inerentes que a pessoa marcou ficam.
                    let mut p = n.unwrap_or_else(|| b.clone());
                    (p.from, p.to, p.tracked, p.skills) = (b.from, b.to, b.tracked, b.skills);
                    w.farm.insert(*id, p);
                }
            }
            Undo::Done
        }
        What::Build { id, before, after } => {
            let Some(now) = w.calc.knobs(w.ctx, w.store, *id) else { return Undo::Gone("Essa pessoa saiu da biblioteca.".into()) };
            if !force && now != *after {
                let line = w.calc.sheet(w.ctx, w.store, w.stamp, *id).map_or(String::new(), |s| {
                    let arma = s.weapon.map_or("sem arma".into(), |x| format!("{} nível {} R{}", name(&lib, x), s.weapon_level, s.rank));
                    format!("nível {}, S{}, {arma}", s.level, s.chain)
                });
                return Undo::Differs(line);
            }
            w.calc.restore(w.ctx, w.store, *id, before);
            Undo::Done
        }
        What::Team { before, after } => {
            if w.calc.restore_team(w.ctx, w.store, after, before.as_ref()) {
                return Undo::Done;
            }
            match before {
                Some(b) if force => {
                    w.calc.add_main(w.ctx, w.store, b);
                    Undo::Done
                }
                Some(_) => Undo::Differs(team_line(&lib, w.calc.main_team(w.ctx, w.store).as_ref())),
                None => Undo::Gone("O time que ela criou já não está assim. Mude na Oficina.".into()),
            }
        }
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
pub mod tests;
