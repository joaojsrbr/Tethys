//! O índice do Arquivo: quem fala de quê, nos textos que a fonte traz de cada Resonator (falas, histórias
//! e lembranças).
//!
//! Um assunto é uma pessoa, um lugar, um grupo ou um termo. Nada é escrito por nós: os termos são os que o
//! jogo põe em negrito, os lugares e grupos vêm do perfil oficial e cada voz é um trecho com o nome do texto
//! de onde saiu.
//!
//! São uns 4.000 textos: o índice é montado aos poucos ([`Builder::step`], um Resonator por vez) e fica só na
//! memória.

use crate::app::Store;
use crate::regions;
use crate::route::slug;
use crate::views::{fold, loc};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use tethys_sync::model::{ResonatorDetail, TextEntry};

/// Quem não tem origem no perfil.
pub const NOWHERE: &str = "Origem não dita";
/// Tamanho de um trecho que vira voz (caracteres). Frase curta leva a seguinte junto.
const LONG: usize = 330;
const SHORT: usize = 60;
const JOIN: usize = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Line,
    Story,
    Keepsake,
}

impl Source {
    pub fn title(self) -> &'static str {
        match self {
            Source::Line => "Fala",
            Source::Story => "História",
            Source::Keepsake => "Lembrança",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Person,
    Place,
    Group,
    Term,
}

impl Theme {
    pub fn title(self) -> &'static str {
        match self {
            Theme::Person => "Resonator",
            Theme::Place => "Lugar",
            Theme::Group => "Afiliação",
            Theme::Term => "Termo",
        }
    }
}

/// Um Resonator na régua.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: u32,
    /// O nome sem a variante ("Rover: Fotônico" → "Rover").
    pub name: String,
    pub region: String,
}

/// O que alguém diz de um assunto.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub who: u32,
    pub source: Source,
    /// O nome do texto na fonte.
    pub title: String,
    /// O trecho, com os `**destaques**` do jogo.
    pub text: String,
    /// De quem é a fala, quando ela é "Sobre Fulano".
    pub about: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Subject {
    /// O nome no endereço (`#arquivo/mare-sombria`).
    pub key: String,
    pub name: String,
    pub theme: Theme,
    pub voices: Vec<Voice>,
}

#[derive(Default)]
pub struct Archive {
    pub people: Vec<Person>,
    /// Do assunto com mais vozes para o com menos.
    pub subjects: Vec<Subject>,
    by_key: HashMap<String, usize>,
    forms: Forms,
}

impl Archive {
    pub fn find(&self, key: &str) -> Option<usize> {
        self.by_key.get(key).copied()
    }

    pub fn person(&self, id: u32) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    /// Os assuntos com `query` no nome: os que começam por ela primeiro, depois os com mais vozes.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = fold(query.trim());
        let mut hits: Vec<(bool, usize)> = self.subjects.iter().enumerate().filter_map(|(i, s)| fold(&s.name).find(&q).map(|at| (at > 0, i))).collect();
        hits.sort_unstable();
        hits.into_iter().map(|h| h.1).collect()
    }

    /// O trecho como se lê, sem as marcas de destaque, e onde cada assunto aparece nele (em bytes).
    pub fn marks(&self, text: &str) -> (String, Vec<(Range<usize>, usize)>) {
        let mut hits = vec![];
        self.forms.scan(text, |r, i| hits.push((r, i)));
        let mut out = String::with_capacity(text.len());
        let mut gone = 0;
        let mut marks = vec![];
        let mut hits = hits.into_iter().peekable();
        for part in text.split("**") {
            let from = out.len() + gone;
            out.push_str(part);
            while let Some((r, i)) = hits.next_if(|h| h.0.end <= from + part.len()) {
                if r.start >= from {
                    marks.push((r.start - gone..r.end - gone, i));
                }
            }
            gone += 2;
        }
        (out, marks)
    }
}

// ---------------------------------------------------------------------------
// Achar os nomes dentro dos textos
// ---------------------------------------------------------------------------

struct Form {
    text: String,
    subject: usize,
    /// Palavra comum que o jogo às vezes destaca ("banco"): só vale em negrito.
    bold: bool,
}

/// Os nomes procurados, pela primeira palavra de cada um: uma passada pelo texto acha todos.
#[derive(Default)]
struct Forms(HashMap<String, Vec<Form>>);

fn first_word(s: &str) -> &str {
    let end = s.char_indices().find(|(_, c)| !c.is_alphanumeric()).map_or(s.len(), |x| x.0);
    &s[..end]
}

impl Forms {
    fn add(&mut self, text: &str, subject: usize) {
        let word = first_word(text);
        if word.is_empty() {
            return;
        }
        let bold = text.chars().next().is_some_and(char::is_lowercase);
        let list = self.0.entry(word.to_owned()).or_default();
        if list.iter().all(|f| f.text != text) {
            list.push(Form { text: text.to_owned(), subject, bold });
            // O nome mais comprido ganha: "Academia Tochestrela" antes de "Academia".
            list.sort_by_key(|f| std::cmp::Reverse(f.text.len()));
        }
    }

    /// Chama `hit` para cada nome achado, da esquerda para a direita e sem sobrepor.
    fn scan(&self, text: &str, mut hit: impl FnMut(Range<usize>, usize)) {
        let (mut at, mut bold, mut inside) = (0, false, false);
        while let Some(c) = text[at..].chars().next() {
            if text[at..].starts_with("**") {
                (at, bold, inside) = (at + 2, !bold, false);
                continue;
            }
            if inside || !c.is_alphanumeric() {
                inside = c.is_alphanumeric();
                at += c.len_utf8();
                continue;
            }
            let word = first_word(&text[at..]);
            let found = self.0.get(word).and_then(|list| {
                list.iter().find(|f| {
                    let rest = text[at..].strip_prefix(f.text.as_str());
                    (bold || !f.bold) && rest.is_some_and(|r| !r.chars().next().is_some_and(char::is_alphanumeric))
                })
            });
            match found {
                Some(f) => {
                    hit(at..at + f.text.len(), f.subject);
                    at += f.text.len();
                }
                None => at += word.len(),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Recortes
// ---------------------------------------------------------------------------

/// Um termo sem artigo, sem ligação e sem plural, para juntar "Sentinela", "as Sentinelas" e
/// "sentinelas", ou "Trupe de Tolos" e "Trupe dos Tolos".
fn term_key(s: &str) -> String {
    let words: Vec<String> = fold(s).split_whitespace().filter(|w| !["de", "do", "da", "dos", "das"].contains(w)).map(|w| w.strip_suffix('s').filter(|r| r.chars().count() > 2).unwrap_or(w).to_owned()).collect();
    words.join(" ")
}

fn bare(s: &str) -> &str {
    let s = s.trim_matches(|c: char| c.is_whitespace() || ".,:;!?\"“”'‘’()…".contains(c));
    ["O ", "A ", "Os ", "As ", "Do ", "Da ", "Dos ", "Das ", "De ", "o ", "a ", "os ", "as ", "do ", "da ", "dos ", "das ", "de "].iter().find_map(|p| s.strip_prefix(p)).unwrap_or(s).trim()
}

/// Um destaque que serve de assunto: nome curto, sem número solto nem frase, e que não é conta de combate.
fn is_term(s: &str) -> bool {
    let n = s.chars().count();
    let glued = s.chars().zip(s.chars().skip(1)).any(|(a, b)| a.is_lowercase() && b.is_uppercase());
    (3..=40).contains(&n) && !glued && s.chars().next().is_some_and(char::is_alphabetic) && !s.contains(['.', '!', '?', '…', '%', '/', '\n']) && !fold(s).split_whitespace().any(|w| w == "dano" || w == "res")
}

/// As frases de um texto. Aspas e destaques abertos seguram a frase até fechar, e reticências no meio dela
/// ("É só que… você") não a partem.
fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let (mut open, mut from) = (0i32, 0);
        let (mut quote, mut bold) = (false, false);
        let mut it = line.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            match c {
                '“' => open += 1,
                '”' => open -= 1,
                '"' => quote = !quote,
                '*' if line[i..].starts_with("**") => {
                    bold = !bold;
                    it.next();
                }
                ' ' if open <= 0 && !quote && !bold => {
                    let before = line[from..i].trim_end_matches(['"', '”', '*', ')', '\'']);
                    let next = line[i + 1..].chars().find(|c| c.is_alphabetic());
                    if before.ends_with(['.', '!', '?', '…']) && !next.is_some_and(char::is_lowercase) {
                        out.push(line[from..i].to_owned());
                        from = i + 1;
                    }
                }
                _ => {}
            }
        }
        if !line[from..].trim().is_empty() {
            out.push(line[from..].to_owned());
        }
    }
    out
}

/// A frase `k`, com a seguinte se for curta. `None` se não dá um trecho bom de ler.
fn excerpt(all: &[String], k: usize) -> Option<String> {
    let len = |s: &str| s.replace("**", "").chars().count();
    let mut s = all[k].clone();
    if len(&s) < JOIN {
        if let Some(next) = all.get(k + 1) {
            s = format!("{s} {next}");
        }
    }
    (SHORT..=LONG).contains(&len(&s)).then_some(s)
}

/// O nome sem a variante.
pub fn base_name(full: &str) -> &str {
    full.split(':').next().unwrap_or(full).trim()
}

/// De quem fala um texto chamado `title` ("Sobre Cartethyia: I"), entre `names`.
fn about<'a>(title: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let rest = title.strip_prefix("Sobre ").or(title.strip_prefix("About "))?;
    let whole = |n: &str| {
        rest.match_indices(n).any(|(i, _)| {
            let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
            edge(rest[..i].chars().next_back()) && edge(rest[i + n.len()..].chars().next())
        })
    };
    names.filter(|n| whole(n)).max_by_key(|n| n.len())
}

// ---------------------------------------------------------------------------
// Montagem
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Bold {
    shapes: BTreeMap<String, usize>,
    texts: usize,
    last: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Gather(usize),
    Name,
    Read(usize),
}

/// A montagem do índice, um pedaço por chamada de [`Builder::step`].
pub struct Builder {
    stage: Stage,
    names: Vec<(u32, String)>,
    bolds: BTreeMap<String, Bold>,
    /// Nomes que algum texto chama de cidade.
    cities: BTreeSet<String>,
    seen: usize,
    out: Archive,
}

fn texts(d: &ResonatorDetail) -> impl Iterator<Item = (Source, &TextEntry)> {
    d.voice_lines.iter().map(|t| (Source::Line, t)).chain(d.stories.iter().map(|t| (Source::Story, t))).chain(d.keepsakes.iter().map(|t| (Source::Keepsake, t)))
}

impl Builder {
    pub fn new(store: &Store) -> Option<Self> {
        let lib = store.library.as_ref()?;
        let names = lib.resonators.iter().map(|r| (r.id, base_name(loc(&r.name)).to_owned())).collect();
        Some(Self { stage: Stage::Gather(0), names, bolds: BTreeMap::new(), cities: BTreeSet::new(), seen: 0, out: Archive::default() })
    }

    /// Mais um pedaço. Devolve o índice quando acaba.
    pub fn step(&mut self, store: &Store) -> Option<Archive> {
        match self.stage {
            Stage::Gather(i) => {
                match self.names.get(i) {
                    Some((id, _)) => {
                        if let Some(d) = store.detail(*id) {
                            self.gather(&d);
                        }
                        self.stage = Stage::Gather(i + 1);
                    }
                    None => self.stage = Stage::Name,
                }
                None
            }
            Stage::Name => {
                self.name(store);
                self.stage = Stage::Read(0);
                None
            }
            Stage::Read(i) => match self.names.get(i).cloned() {
                Some((id, name)) => {
                    if let Some(d) = store.detail(id) {
                        self.read(id, &name, &d);
                    }
                    self.stage = Stage::Read(i + 1);
                    None
                }
                None => Some(self.close()),
            },
        }
    }

    /// Os destaques de um Resonator e as cidades que ele cita.
    fn gather(&mut self, d: &ResonatorDetail) {
        for (_, t) in texts(d) {
            self.seen += 1;
            for (k, part) in t.content.split("**").enumerate() {
                let term = bare(part);
                if k % 2 == 0 || !is_term(term) {
                    continue;
                }
                let b = self.bolds.entry(term_key(term)).or_default();
                *b.shapes.entry(term.to_owned()).or_default() += 1;
                if b.last != self.seen {
                    (b.last, b.texts) = (self.seen, b.texts + 1);
                }
            }
            for (i, m) in t.content.match_indices("idade de ") {
                let rest = t.content[i + m.len()..].trim_start_matches('*');
                self.cities.insert(first_word(rest).to_owned());
            }
        }
    }

    fn subject(&mut self, name: &str, theme: Theme) -> usize {
        let key = slug(name);
        if let Some(i) = self.out.by_key.get(&key) {
            return *i;
        }
        let i = self.out.subjects.len();
        self.out.by_key.insert(key.clone(), i);
        let mut c = name.chars();
        let name = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        self.out.subjects.push(Subject { key, name, theme, voices: vec![] });
        i
    }

    /// Com todos os textos vistos: quais são os assuntos e com que nomes procurar cada um.
    fn name(&mut self, store: &Store) {
        let Some(lib) = store.library.as_ref() else { return };
        let ids: Vec<u32> = self.names.iter().map(|n| n.0).collect();
        let index: HashMap<u32, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let lore = regions::lore(store, lib, &ids, &index);
        let mut home: Vec<Option<String>> = lore.iter().map(|l| l.region.as_ref().map(|r| r.1.clone())).collect();
        let mut places: BTreeSet<String> = home.iter().flatten().cloned().collect();
        for (name, kind, members) in regions::sky_groups(&lore).0 {
            // "Rover" junta variantes da mesma pessoa: não é um lugar.
            if kind == "personagem" {
                continue;
            }
            for m in members {
                home[m] = Some(name.clone());
            }
        }
        self.out.people = self.names.iter().zip(home).map(|((id, name), h)| Person { id: *id, name: name.clone(), region: h.unwrap_or_else(|| NOWHERE.into()) }).collect();
        places.extend(self.out.people.iter().map(|p| p.region.clone()).filter(|r| r != NOWHERE));

        let mut forms = Forms::default();
        for name in self.names.iter().map(|n| n.1.clone()).collect::<Vec<_>>() {
            let i = self.subject(&name, Theme::Person);
            forms.add(&name, i);
        }
        for name in &places {
            let i = self.subject(name, Theme::Place);
            forms.add(name, i);
        }
        for name in lore.iter().filter_map(|l| l.house.as_ref().map(|h| h.1.clone())) {
            let i = self.subject(&name, if self.cities.contains(&name) { Theme::Place } else { Theme::Group });
            forms.add(&name, i);
        }
        let named: HashMap<String, usize> = self.out.subjects.iter().enumerate().map(|(i, s)| (term_key(&s.name), i)).collect();
        for (key, b) in std::mem::take(&mut self.bolds).into_iter().filter(|b| b.1.texts > 1) {
            // A grafia mais usada dá o nome; as outras também são procuradas.
            let known = named.get(&key).copied();
            let i = known.unwrap_or_else(|| {
                let name = b.shapes.iter().max_by_key(|(s, n)| (**n, std::cmp::Reverse(s.len()))).map(|x| x.0.clone()).unwrap_or_default();
                let city = self.cities.contains(&name);
                self.subject(&name, if city { Theme::Place } else { Theme::Term })
            });
            for s in b.shapes.keys() {
                forms.add(s, i);
            }
        }
        self.out.forms = forms;
    }

    /// As vozes de um Resonator: uma por assunto.
    fn read(&mut self, id: u32, name: &str, d: &ResonatorDetail) {
        let mut said: BTreeSet<usize> = BTreeSet::new();
        for (source, t) in texts(d) {
            if source == Source::Line {
                if let Some(who) = about(&t.title, self.names.iter().map(|n| n.1.as_str()).filter(|n| *n != name)) {
                    let i = self.out.by_key.get(&slug(who)).copied();
                    let text = t.content.split_whitespace().collect::<Vec<_>>().join(" ").replace(" .", ".");
                    if let Some(i) = i.filter(|i| !text.is_empty() && said.insert(*i)) {
                        let who = who.to_owned();
                        self.out.subjects[i].voices.push(Voice { who: id, source, title: t.title.clone(), text, about: Some(who) });
                    }
                }
            }
            let all = sentences(&t.content);
            for (k, s) in all.iter().enumerate() {
                let mut found = vec![];
                self.out.forms.scan(s, |_, i| found.push(i));
                for i in found {
                    // De uma pessoa só contam as falas feitas para ela.
                    if self.out.subjects[i].theme == Theme::Person || said.contains(&i) {
                        continue;
                    }
                    if let Some(text) = excerpt(&all, k) {
                        said.insert(i);
                        self.out.subjects[i].voices.push(Voice { who: id, source, title: t.title.clone(), text, about: None });
                    }
                }
            }
        }
    }

    fn close(&mut self) -> Archive {
        let mut out = std::mem::take(&mut self.out);
        // As variantes da mesma pessoa repetem os textos: fica a primeira.
        let name_of: HashMap<u32, &str> = self.names.iter().map(|(id, n)| (*id, n.as_str())).collect();
        for s in &mut out.subjects {
            let mut heard: BTreeSet<String> = BTreeSet::new();
            s.voices.retain(|v| heard.insert(name_of.get(&v.who).map_or_else(String::new, |n| (*n).to_owned()) + "\n" + &v.text));
        }
        // De quem ninguém fala, fica o que a própria pessoa diz dos outros.
        let own: Vec<Voice> = out.subjects.iter().filter(|s| s.theme == Theme::Person).flat_map(|s| s.voices.iter().cloned()).collect();
        for s in out.subjects.iter_mut().filter(|s| s.theme == Theme::Person && s.voices.is_empty()) {
            s.voices = own.iter().filter(|v| name_of.get(&v.who) == Some(&s.name.as_str())).cloned().collect();
        }
        // Assunto sem voz não existe. Os índices mudam: os nomes procurados mudam junto.
        let mut order: Vec<usize> = (0..out.subjects.len()).filter(|i| !out.subjects[*i].voices.is_empty()).collect();
        order.sort_by(|a, b| out.subjects[*b].voices.len().cmp(&out.subjects[*a].voices.len()).then_with(|| out.subjects[*a].name.cmp(&out.subjects[*b].name)));
        let moved: HashMap<usize, usize> = order.iter().enumerate().map(|(new, old)| (*old, new)).collect();
        let mut old: Vec<Option<Subject>> = std::mem::take(&mut out.subjects).into_iter().map(Some).collect();
        out.subjects = order.iter().filter_map(|i| old[*i].take()).collect();
        out.by_key = out.subjects.iter().enumerate().map(|(i, s)| (s.key.clone(), i)).collect();
        for list in out.forms.0.values_mut() {
            list.retain_mut(|f| moved.get(&f.subject).map(|n| f.subject = *n).is_some());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forms(list: &[&str]) -> Forms {
        let mut f = Forms::default();
        for (i, s) in list.iter().enumerate() {
            f.add(s, i);
        }
        f
    }

    fn found(f: &Forms, text: &str) -> Vec<(String, usize)> {
        let mut out = vec![];
        f.scan(text, |r, i| out.push((text[r].to_owned(), i)));
        out
    }

    #[test]
    fn acha_a_palavra_inteira_e_o_nome_mais_comprido() {
        let f = forms(&["Academia", "Academia Tochestrela", "Solaris", "banco"]);
        assert_eq!(found(&f, "A Academia Tochestrela e a Academia Huaxu."), [("Academia Tochestrela".into(), 1), ("Academia".into(), 0)]);
        assert_eq!(found(&f, "Solaris-3, mas não Solarista"), [("Solaris".into(), 2)]);
        // Palavra comum só conta quando o jogo a destaca.
        assert_eq!(found(&f, "no banco do **banco** de dados"), [("banco".into(), 3)]);
    }

    #[test]
    fn frases_inteiras() {
        assert_eq!(sentences("É só que… você não tem amigos aqui. Conte comigo!"), ["É só que… você não tem amigos aqui.", "Conte comigo!"]);
        assert_eq!(sentences("Ele disse: \"Vá. Agora.\" E fui.\nFim"), ["Ele disse: \"Vá. Agora.\"", "E fui.", "Fim"]);
        assert_eq!(sentences("O **Sr. Lu** chegou. Tarde."), ["O **Sr. Lu** chegou.", "Tarde."]);
        assert!(excerpt(&["Curta.".into()], 0).is_none());
        let long = "a".repeat(80);
        assert_eq!(excerpt(&[long.clone(), "Mais.".into()], 0), Some(format!("{long} Mais.")));
    }

    #[test]
    fn de_quem_e_a_fala() {
        let names = ["Yangyang", "Lu", "Lupa", "Jinhsi"];
        let of = |t: &str| about(t, names.into_iter());
        assert_eq!(of("Sobre Jinhsi: II"), Some("Jinhsi"));
        assert_eq!(of("Sobre a Lupa"), Some("Lupa"));
        assert_eq!(of("Sobre Scar"), None);
        assert_eq!(of("Pensamentos: I"), None);
    }

    #[test]
    fn termos_juntam_plural_e_artigo() {
        assert_eq!(term_key(bare("as Sentinelas")), term_key("Sentinela"));
        assert_eq!(term_key("Trupe de Tolos"), term_key("Trupe dos Tolos"));
        assert_eq!(bare("“O Lamento”."), "Lamento");
        assert!(is_term("Maré Sombria") && !is_term("Dano Pneumático") && !is_term("12") && !is_term("JinzhouPatrulheiros"));
    }

    #[test]
    fn trecho_sem_marcas_guarda_o_lugar_dos_nomes() {
        let a = Archive { forms: forms(&["Sentinela", "Jinzhou"]), ..Default::default() };
        let (text, marks) = a.marks("A **Sentinela** de Jinzhou e a Sentinela.");
        assert_eq!(text, "A Sentinela de Jinzhou e a Sentinela.");
        let got: Vec<(&str, usize)> = marks.iter().map(|(r, i)| (&text[r.clone()], *i)).collect();
        assert_eq!(got, [("Sentinela", 0), ("Jinzhou", 1), ("Sentinela", 0)]);
    }

    /// Diagnóstico com os dados reais (só leitura): `cargo test -p tethys-app arquivo_real -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn arquivo_real() {
        let dir = std::env::var_os("TETHYS_DATA_DIR").map(std::path::PathBuf::from).unwrap_or_else(tethys_sync::default_data_dir);
        let store = Store::load(dir);
        while store.warm_details(std::time::Duration::from_secs(1)) {}
        let mut b = Builder::new(&store).expect("sem biblioteca");
        let (t0, mut worst, mut n) = (std::time::Instant::now(), 0.0f32, 0);
        let a = loop {
            let t = std::time::Instant::now();
            let done = b.step(&store);
            worst = worst.max(t.elapsed().as_secs_f32() * 1000.0);
            n += 1;
            if let Some(a) = done {
                break a;
            }
        };
        println!("{} pessoas, {} assuntos, {} vozes em {:.0} ms ({n} passos, o maior {worst:.1} ms)", a.people.len(), a.subjects.len(), a.subjects.iter().map(|s| s.voices.len()).sum::<usize>(), t0.elapsed().as_secs_f32() * 1000.0);
        for theme in [Theme::Person, Theme::Place, Theme::Group, Theme::Term] {
            let l: Vec<String> = a.subjects.iter().filter(|s| s.theme == theme).map(|s| format!("{} {}", s.name, s.voices.len())).collect();
            println!("\n{} ({}): {}", theme.title(), l.len(), l.join(", "));
        }
        let mut by: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for p in &a.people {
            by.entry(&p.region).or_default().push(&p.name);
        }
        println!("\n{by:#?}");
        let mute: Vec<&str> = a.people.iter().filter(|p| a.find(&slug(&p.name)).is_none()).map(|p| p.name.as_str()).collect();
        println!("sem assunto: {mute:?}");
        let odd = a.subjects.iter().flat_map(|s| &s.voices).filter(|v| v.text.trim_start_matches('*').chars().next().is_some_and(char::is_lowercase));
        println!("começam em minúscula: {:?}", odd.map(|v| &v.text).take(9).collect::<Vec<_>>());
        for v in a.find("sentinela").map(|i| a.subjects[i].voices.as_slice()).unwrap_or_default().iter().take(4) {
            println!("{:?}", v);
        }
    }
}
