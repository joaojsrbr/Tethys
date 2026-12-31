//! Endereços das telas (`#resonator/yangyang`, `#armas`, `#inimigo/exilado-310000120`).
//!
//! - **Web:** a barra de endereço acompanha a tela aberta (`history.pushState`, então o "voltar"
//!   do navegador funciona) e abrir ou colar um endereço desses leva direto à tela.
//! - **Desktop e web:** "Copiar link desta tela" (paleta) copia o endereço da versão web.
//!
//! Os nomes vão sem acento e em minúsculas (o mesmo `fold` da busca). Nome repetido (Echoes e
//! inimigos com variantes) leva o id no fim; o id puro também vale (`#resonator/1404`). O nome em
//! inglês também é aceito. O Céu tem o link próprio (`#ceu?...`, `views::sky::link`).

use crate::app::{Section, View};
use crate::views;
use tethys_sync::model::{Library, Localized};

/// Para onde um endereço leva.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    View(View),
    /// Inimigos com o painel deste inimigo aberto.
    Monster(u32),
    /// Echoes filtrados por esta Sonata.
    Sonata(u32),
    /// Oficina com a build deste Resonator aberta.
    Build(u32),
}

/// Telas sem id: (chave no endereço, tela). Na escrita vale a primeira chave da tela; as outras são
/// endereços antigos que continuam abrindo.
fn pages() -> [(&'static str, View); 17] {
    [
        ("resonators", View::Catalog),
        ("armas", View::Weapons),
        ("echoes", View::Echoes),
        ("inimigos", View::Monsters),
        ("farm", View::Farm),
        ("fontes", View::Sources),
        ("configuracoes", View::Settings),
        ("novidades", View::News),
        ("naia", View::Cabin),
        ("oficina", View::Section(Section::Calc)),
        ("calculadora", View::Section(Section::Calc)),
        ("equipes", View::Section(Section::Calc)),
        ("builds", View::Section(Section::Calc)),
        ("convocacoes", View::Section(Section::Convene)),
        ("arquivo", View::Archive(String::new())),
        ("faccoes", View::Archive(String::new())),
        ("regioes", View::Archive(String::new())),
    ]
}

/// `Yangyang` → `yangyang`; `Espadão da Noite` → `espadao-da-noite`.
pub fn slug(s: &str) -> String {
    let f = views::fold(s);
    let mut out = String::with_capacity(f.len());
    for c in f.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Nome do item no endereço: único → só o nome; repetido → nome-id.
fn name_key<'a>(id: u32, name: &Localized, all: impl Iterator<Item = &'a Localized>) -> String {
    let s = slug(views::loc(name));
    if all.filter(|n| slug(views::loc(n)) == s).count() > 1 {
        format!("{s}-{id}")
    } else {
        s
    }
}

/// Acha o id pelo nome do endereço: id puro, nome (português ou inglês) ou nome-id.
fn find<'a>(key: &str, items: impl Iterator<Item = (u32, &'a Localized)> + Clone) -> Option<u32> {
    if let Ok(id) = key.parse::<u32>() {
        return items.clone().any(|(i, _)| i == id).then_some(id);
    }
    if let Some(id) = items.clone().find(|(_, n)| n.values().any(|v| slug(v) == key)).map(|(i, _)| i) {
        return Some(id);
    }
    let (_, tail) = key.rsplit_once('-')?;
    let id = tail.parse::<u32>().ok()?;
    items.clone().any(|(i, _)| i == id).then_some(id)
}

/// O endereço (com `#`) da tela aberta. `None` = a tela não tem endereço próprio (Início e Céu,
/// que cuidam do `#ceu`).
pub fn encode(view: &View, lib: Option<&Library>, sonata: Option<u32>, monster: Option<u32>, build: Option<u32>) -> Option<String> {
    let kind = |k: &str, key: String| Some(format!("#{k}/{key}"));
    match view {
        View::Home | View::Sky => None,
        View::Resonator(id) => {
            let lib = lib?;
            let r = lib.resonator(*id)?;
            kind("resonator", name_key(r.id, &r.name, lib.resonators.iter().map(|x| &x.name)))
        }
        View::Weapon(id) => {
            let lib = lib?;
            let w = lib.weapon(*id)?;
            kind("arma", name_key(w.id, &w.name, lib.weapons.iter().map(|x| &x.name)))
        }
        View::Echo(id) => {
            let lib = lib?;
            let e = lib.echo(*id)?;
            kind("echo", name_key(e.id, &e.name, lib.echoes.iter().map(|x| &x.name)))
        }
        View::Echoes if sonata.is_some() => {
            let lib = lib?;
            let s = lib.sonata(sonata?)?;
            kind("sonata", name_key(s.id, &s.name, lib.sonatas.iter().map(|x| &x.name)))
        }
        View::Monsters if monster.is_some() => {
            let lib = lib?;
            let m = lib.monster(monster?)?;
            kind("inimigo", name_key(m.id, &m.name, lib.monsters.iter().map(|x| &x.name)))
        }
        View::Section(Section::Calc) if build.is_some() => {
            let lib = lib?;
            let r = lib.resonator(build?)?;
            kind("build", name_key(r.id, &r.name, lib.resonators.iter().map(|x| &x.name)))
        }
        View::Archive(key) if !key.is_empty() => kind("arquivo", key.clone()),
        v => pages().into_iter().find(|(_, p)| p == v).map(|(k, _)| format!("#{k}")),
    }
}

/// O que um endereço pede.
#[derive(Debug, PartialEq)]
pub enum Parsed {
    /// Não é endereço de tela (vazio, `#ceu`, outra coisa).
    None,
    /// Pede um item, mas a biblioteca ainda não carregou: tentar de novo depois.
    Later,
    /// Item que não existe nesta biblioteca.
    Unknown,
    Route(Route),
}

pub fn parse(hash: &str, lib: Option<&Library>) -> Parsed {
    let h = hash.trim_start_matches('#').trim_end_matches('/');
    let h = h.split(['?', '&']).next().unwrap_or("");
    if h.is_empty() || h.starts_with("ceu") {
        return Parsed::None;
    }
    let (kind, key) = match h.split_once('/') {
        Some((k, v)) => (k, slug(&percent_decode(v))),
        None => {
            return match pages().into_iter().find(|(k, _)| *k == h) {
                Some((_, v)) => Parsed::Route(Route::View(v)),
                None => Parsed::None,
            };
        }
    };
    // O assunto só é procurado quando o índice do Arquivo fica pronto: a tela abre antes.
    if kind == "arquivo" {
        return Parsed::Route(Route::View(View::Archive(key)));
    }
    let Some(lib) = lib else { return Parsed::Later };
    let r = match kind {
        "resonator" => find(&key, lib.resonators.iter().map(|x| (x.id, &x.name))).map(|i| Route::View(View::Resonator(i))),
        "arma" => find(&key, lib.weapons.iter().map(|x| (x.id, &x.name))).map(|i| Route::View(View::Weapon(i))),
        "echo" => find(&key, lib.echoes.iter().map(|x| (x.id, &x.name))).map(|i| Route::View(View::Echo(i))),
        "sonata" => find(&key, lib.sonatas.iter().map(|x| (x.id, &x.name))).map(Route::Sonata),
        "inimigo" => find(&key, lib.monsters.iter().map(|x| (x.id, &x.name))).map(Route::Monster),
        "build" => find(&key, lib.resonators.iter().map(|x| (x.id, &x.name))).map(Route::Build),
        _ => return Parsed::None,
    };
    r.map_or(Parsed::Unknown, Parsed::Route)
}

/// `%C3%A3` → `ã` (endereço colado de outro lugar costuma vir codificado).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Endereço completo da versão web para esta tela.
pub fn url(hash: &str) -> String {
    format!("{}{hash}", views::sky::link::WEB_URL)
}

/// Barra de endereço da web, mantida em dia a cada quadro.
#[derive(Default)]
pub struct Sync {
    /// Último endereço visto ou escrito.
    last: Option<String>,
    /// Já escreveu na barra nesta sessão (web).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    wrote: bool,
    /// Já pediu ao navegador para acordar o app quando o endereço mudar (web).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    listening: bool,
}

impl Sync {
    /// Web: endereço colado ou "voltar" do navegador não geram evento no canvas, então o app só
    /// via a mudança quando o mouse mexia. Pede um quadro novo a cada `hashchange`/`popstate`.
    pub fn listen(&mut self, _ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            if self.listening {
                return;
            }
            self.listening = true;
            let Some(w) = web_sys::window() else { return };
            let ctx = _ctx.clone();
            let f = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || ctx.request_repaint());
            w.set_onhashchange(Some(f.as_ref().unchecked_ref()));
            w.set_onpopstate(Some(f.as_ref().unchecked_ref()));
            f.forget();
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Sync {
    /// Lê o endereço: mudou por fora (aberto, colado, "voltar" do navegador)? devolve a rota
    /// pedida. Senão, escreve o endereço da tela aberta.
    pub fn frame(&mut self, want: Option<String>, lib: Option<&Library>) -> Option<Route> {
        let w = web_sys::window()?;
        let hash = w.location().hash().unwrap_or_default();
        if self.last.as_deref() != Some(hash.as_str()) {
            // "Voltar" até a entrada sem endereço (a abertura da página): volta ao Início.
            if hash.is_empty() && self.last.as_deref().is_some_and(|l| !l.is_empty() && !l.starts_with("#ceu")) {
                self.last = Some(hash);
                return Some(Route::View(View::Home));
            }
            match parse(&hash, lib) {
                Parsed::Later => return None,
                Parsed::Route(r) => {
                    self.last = Some(hash);
                    return Some(r);
                }
                Parsed::None | Parsed::Unknown => {
                    // Primeiro quadro sem endereço de tela, ou `#ceu` do céu: só registra.
                    self.last = Some(hash.clone());
                }
            }
        }
        let Some(want) = want else {
            // Tela sem endereço: tira o de outra tela que tenha ficado (o `#ceu` é do céu).
            if !hash.is_empty() && !hash.starts_with("#ceu") {
                let path = w.location().pathname().unwrap_or_default() + &w.location().search().unwrap_or_default();
                self.write(&w, &path);
                self.last = Some(String::new());
            }
            return None;
        };
        if want != hash {
            self.write(&w, &want);
            self.last = Some(want);
        }
        None
    }

    /// A 1ª escrita troca a entrada da abertura (o "voltar" da 1ª tela sai do site, como num site
    /// comum); as seguintes empilham, para o "voltar" do navegador refazer o caminho.
    fn write(&mut self, w: &web_sys::Window, url: &str) {
        if let Ok(h) = w.history() {
            let _ = if self.wrote { h.push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(url)) } else { h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(url)) };
        }
        self.wrote = true;
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Sync {
    /// Desktop: `tethys --link "<endereço>"` abre a tela pedida (uma vez, quando a biblioteca
    /// estiver carregada).
    pub fn frame(&mut self, _want: Option<String>, lib: Option<&Library>) -> Option<Route> {
        if self.last.is_some() {
            return None;
        }
        let args: Vec<String> = std::env::args().collect();
        let Some(arg) = args.iter().position(|a| a == "--link").and_then(|i| args.get(i + 1)) else {
            self.last = Some(String::new());
            return None;
        };
        let frag = arg.find('#').map_or("", |i| &arg[i..]);
        match parse(frag, lib) {
            Parsed::Later => None,
            Parsed::Route(r) => {
                self.last = Some(frag.into());
                Some(r)
            }
            _ => {
                self.last = Some(frag.into());
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_viram_enderecos() {
        assert_eq!(slug("Yangyang"), "yangyang");
        assert_eq!(slug("Espadão da Noite"), "espadao-da-noite");
        assert_eq!(slug("  Andarilho (Espectro) "), "andarilho-espectro");
        assert_eq!(percent_decode("espad%C3%A3o"), "espadão");
    }

    #[test]
    fn telas_sem_id_vao_e_voltam() {
        for (k, v) in pages() {
            assert_eq!(parse(&format!("#{k}"), None), Parsed::Route(Route::View(v.clone())));
            // Os endereços antigos abrem, mas a barra mostra o novo.
            let shown = match k {
                "calculadora" | "equipes" | "builds" => "oficina",
                "faccoes" | "regioes" => "arquivo",
                k => k,
            };
            assert_eq!(encode(&v, None, None, None, None), Some(format!("#{shown}")));
        }
        let tide = View::Archive("mare-sombria".into());
        assert_eq!(encode(&tide, None, None, None, None).as_deref(), Some("#arquivo/mare-sombria"));
        assert_eq!(parse("#arquivo/Mar%C3%A9 Sombria", None), Parsed::Route(Route::View(tide)));
        assert_eq!(encode(&View::Home, None, None, None, None), None);
        assert_eq!(parse("#ceu?modo=linha", None), Parsed::None);
        assert_eq!(parse("", None), Parsed::None);
        assert_eq!(parse("#resonator/yangyang", None), Parsed::Later);
        assert_eq!(parse("#qualquer", None), Parsed::None);
    }

    fn named(pairs: &[(&str, &str)]) -> Localized {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn acha_por_nome_ingles_id_e_nome_com_id() {
        let a = named(&[("pt", "Exilado"), ("en", "Exile")]);
        let b = named(&[("pt", "Exilado"), ("en", "Exile")]);
        let c = named(&[("pt", "Andarilho (Espectro)"), ("en", "Rover (Spectro)")]);
        let items = [(1u32, &a), (2, &b), (3, &c)];
        let it = || items.iter().map(|(i, n)| (*i, *n));
        assert_eq!(find("rover-spectro", it()), Some(3));
        assert_eq!(find("andarilho-espectro", it()), Some(3));
        assert_eq!(find("exilado-2", it()), Some(2));
        assert_eq!(find("2", it()), Some(2));
        assert_eq!(find("9", it()), None);
        assert_eq!(find("nada", it()), None);
        assert_eq!(name_key(2, &b, [&a, &b, &c].into_iter()), "exilado-2");
        assert_eq!(name_key(3, &c, [&a, &b, &c].into_iter()), "andarilho-espectro");
    }
}
