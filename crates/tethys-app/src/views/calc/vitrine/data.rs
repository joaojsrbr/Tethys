//! O que o cartão mostra, já em texto e na ordem de leitura: sai da conta da Oficina, sem interface.

use super::super::super::*;
use super::super::draft;
use super::super::stats::{self, Line};
use super::super::{bits, model, Work};
use crate::app::Store;
use tethys_calc::formula::Stat;
use tethys_calc::kit::Src;

const ICONS: &str = "assets/encore/Game/Aki/UI/UIResources/Common/Image/IconAttribute/T_Iconproperty";
/// Um ganho menor que isto aparece como 0%: não vale uma linha.
const SMALL: f64 = 0.0005;

/// O time inteiro. Muda quando a conta muda, e só então o cartão se rearruma.
#[derive(Clone, PartialEq, Default)]
pub struct Card {
    pub faces: Vec<Face>,
    /// Dano do time nas rotações da conta. 0 = ninguém tem golpe para calcular.
    pub total: f64,
    pub rounds: u32,
}

impl Card {
    /// A parte de uma rotação em `x`, que soma todas: o número em destaque, como na Oficina.
    pub fn per_round(&self, x: f64) -> f64 {
        x / self.rounds.max(1) as f64
    }
}

/// Uma pessoa do time.
#[derive(Clone, PartialEq, Default)]
pub struct Face {
    pub id: u32,
    /// Vaga no time.
    pub slot: usize,
    pub name: String,
    pub icon: String,
    pub rarity: u8,
    pub level: u32,
    pub element: String,
    pub element_icon: String,
    pub tint: Color32,
    /// Quantos nós da cadeia ela tem, e o desenho de cada um.
    pub chain: u8,
    pub nodes: Vec<String>,
    /// Que parte do dano do time é dela (0–1), e quanto.
    pub share: f64,
    pub dealt: f64,
    pub weapon: Option<Arm>,
    /// Os dois primeiros são os que decidem.
    pub stats: Vec<Stat1>,
    pub echoes: Vec<Shell>,
    /// Quanto dos ecos dela já rende, do máximo que eles podem dar (0–1).
    pub best: Option<f64>,
    /// Essa medida existe para ela, mesmo que o número ainda esteja a caminho: o lugar fica guardado.
    pub rated: bool,
    /// Arte inteira e fundo, para quem não tem cena.
    pub art: Option<String>,
    pub back: Option<String>,
}

#[derive(Clone, PartialEq, Default)]
pub struct Arm {
    pub name: String,
    pub icon: String,
    pub rarity: u8,
    pub level: u32,
    pub rank: u8,
    pub atk: String,
    pub sub: Option<(String, String)>,
}

#[derive(Clone, PartialEq)]
pub enum Glyph {
    /// Imagem do jogo.
    Art(String),
    Lucide(&'static str),
}

/// Um atributo da ficha.
#[derive(Clone, PartialEq)]
pub struct Stat1 {
    pub glyph: Glyph,
    pub name: String,
    pub value: String,
    /// A meta do guia: o texto e se já foi batida.
    pub goal: Option<(String, bool)>,
}

/// Um eco.
#[derive(Clone, PartialEq, Default)]
pub struct Shell {
    /// `None` = encaixe sem eco escolhido.
    pub name: Option<String>,
    pub icon: Option<String>,
    pub sonata: Option<String>,
    pub cost: u8,
    pub level: u32,
    pub main: Option<(String, String)>,
    pub fixed: Option<(String, String)>,
    pub subs: Vec<Roll>,
    pub gain: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct Roll {
    pub name: String,
    pub value: String,
    /// Degrau alcançado e quantos existem.
    pub tier: Option<(usize, usize)>,
}

impl Face {
    /// Os principais juntos: "2× Voltaico", "30,0%".
    pub fn mains(&self) -> Vec<(String, String)> {
        let mut out: Vec<(usize, &(String, String))> = vec![];
        for m in self.echoes.iter().filter_map(|e| e.main.as_ref()) {
            match out.iter_mut().find(|x| x.1 == m) {
                Some(x) => x.0 += 1,
                None => out.push((1, m)),
            }
        }
        out.into_iter().take(3).map(|(n, (k, v))| (if n > 1 { format!("{n}× {k}") } else { k.clone() }, v.clone())).collect()
    }
    pub fn gains(&self) -> bool {
        self.echoes.iter().any(|e| e.gain.is_some())
    }
}

pub fn read(store: &Store, w: &Work) -> Card {
    let faces = (0..w.people.len()).filter_map(|i| face(store, w, i)).collect();
    Card { faces, total: w.report.total, rounds: w.report.run.rounds() }
}

fn face(store: &Store, w: &Work, slot: usize) -> Option<Face> {
    let lib = w.lib;
    let p = w.people[slot].as_ref()?;
    let r = lib.resonator(p.id)?;
    let detail = store.detail(p.id);
    let who = w.report.who(p.id);
    let uri = |a: &Option<String>| a.as_deref().map(|a| store.asset_uri(a)).filter(|u| u != crate::assets::MISSING);
    let el = lib.element(r.element_id);
    // Os golpes dela, como na Oficina e na barra lateral: a mesma parte nas três telas.
    let dealt = who.map_or(0.0, |o| w.report.run.dealt()[o]);
    let focus = w.focus.as_ref().filter(|f| f.id == p.id && f.seq == w.report.seq);
    let best = focus.zip(w.best.as_ref()).filter(|_| w.report.total > 0.0).map(|(f, b)| {
        let top = b.perfect.max(w.report.total).max(f.guide.unwrap_or(0.0));
        ((w.report.total - f.bare) / (top - f.bare).max(1.0)).clamp(0.0, 1.0)
    });
    Some(Face {
        id: p.id,
        slot,
        name: loc(&r.name).to_owned(),
        icon: uri(&r.icon).unwrap_or_default(),
        rarity: r.rarity,
        level: model::level(&p.d),
        element: el.map_or("", |e| loc(&e.name)).to_owned(),
        element_icon: el.and_then(|e| uri(&e.icon)).unwrap_or_default(),
        tint: w.tint(p.id),
        chain: model::chain(&p.d, w.roster, p.id),
        nodes: detail.as_ref().map(|d| d.chain.iter().map(|n| uri(&n.icon).unwrap_or_default()).collect()).unwrap_or_default(),
        share: if w.report.total > 0.0 { dealt / w.report.total } else { 0.0 },
        dealt,
        weapon: arm(store, w, p),
        stats: who.map(|o| sheet(store, w, p, o)).unwrap_or_default(),
        echoes: shells(store, w, p, who, focus.map(|f| f.echoes.as_slice())),
        best,
        rated: focus.is_some() && w.report.total > 0.0,
        art: detail.as_ref().and_then(|d| uri(&d.art.card)),
        back: detail.as_ref().and_then(|d| uri(&d.art.banner)),
    })
}

fn arm(store: &Store, w: &Work, p: &model::Person) -> Option<Arm> {
    let id = p.d.weapon?;
    let x = w.lib.weapon(id)?;
    let level = model::weapon_level(&p.d);
    let kit = w.lab.dex.weapons.get(&id);
    let put = |k: &str| p.d.tweaks.get(k).and_then(|t| t.v);
    Some(Arm {
        name: loc(&x.name).to_owned(),
        icon: x.icon.as_deref().map(|i| store.asset_uri(i)).unwrap_or_default(),
        rarity: x.rarity,
        level,
        rank: model::rank(&p.d, w.roster),
        atk: kit.map_or("—".into(), |k| bits::full(put("arma.atk").unwrap_or(k.atk.at(level).floor()))),
        sub: kit.and_then(|k| k.sub.as_ref()).map(|(key, c)| (bits::tiny_name(w.lib, key), bits::stat_value(key, put("arma.sub").unwrap_or(c.at(level))))),
    })
}

/// Quem decide vem primeiro; o resto na ordem em que se lê uma ficha, até sete linhas.
fn sheet(store: &Store, w: &Work, p: &model::Person, who: usize) -> Vec<Stat1> {
    let run = &w.report.run;
    let goals: Vec<(String, f64)> = p.guide().map(|g| g.targets.iter().filter_map(|t| Some((t.stat.key.clone()?, draft::target_value(&t.amount)?))).collect()).unwrap_or_default();
    let goal = |k: &str| goals.iter().find(|g| g.0 == k || g.0 == k.trim_end_matches('%')).map(|g| g.1);
    let lines: Vec<(Line, f64)> = stats::lines(run, who)
        .into_iter()
        .map(|l| {
            let put = p.d.extras.iter().find(|x| x.id == stats::slot_of(&l.key)).map_or(0.0, |x| x.value);
            let v = l.sheet + put;
            (l, v)
        })
        .collect();
    let value = |k: &str| lines.iter().find(|l| l.0.key == k).map_or(0.0, |l| l.1);
    let heals = value("35%") > 0.0 && goal("8%").is_none();
    let main = match run.kits[who].main_stat() {
        Stat::Hp => "10002%",
        Stat::Def => "10010%",
        _ => "10007%",
    };
    let mut order: Vec<String> = if heals { vec!["11%", "35%"] } else { vec!["8%", "9%", "11%"] }.into_iter().map(String::from).collect();
    let mut body = vec!["10007%", "10002%", "10010%"];
    body.sort_by_key(|k| *k != main);
    order.extend(body.into_iter().filter(|k| *k != "10010%" || main == *k || goal(k).is_some()).map(String::from));
    if heals {
        order.extend(["8%".into(), "9%".into()]);
    }
    // Elemento e tipos de golpe: só o que ela tem.
    let mut bonus: Vec<&(Line, f64)> = lines.iter().filter(|l| l.0.key != "35%" && l.0.zone == tethys_calc::formula::Zone::Bonus && l.1 > 0.0).collect();
    bonus.sort_by(|a, b| b.0.element.is_some().cmp(&a.0.element.is_some()).then(b.1.total_cmp(&a.1)));
    order.extend(bonus.iter().map(|l| l.0.key.clone()));
    order.truncate(7);
    order.iter().filter_map(|k| lines.iter().find(|l| &l.0.key == k)).map(|(l, v)| stat(store, w.lib, l, *v, goal(&l.key))).collect()
}

fn stat(store: &Store, lib: &Library, l: &Line, v: f64, goal: Option<f64>) -> Stat1 {
    let art = |k: &str| Glyph::Art(store.asset_uri(&format!("{ICONS}{k}_UI.webp")));
    let glyph = match l.key.as_str() {
        "8%" => art("redbaoji"),
        "9%" => art("redcrit"),
        "10007%" => art("redattack"),
        "10002%" => art("greenlife"),
        "10010%" => art("greendefense"),
        "11%" => art("greenenergy"),
        "35%" => art("greencure"),
        "19%" => Glyph::Lucide(theme::icon::SPARKLES),
        _ => match l.element.and_then(|e| lib.element(e)).and_then(|e| e.icon.as_deref()) {
            Some(i) => Glyph::Art(store.asset_uri(i)),
            None => Glyph::Lucide(theme::icon::SWORDS),
        },
    };
    let name = if l.key == "35%" { "Bônus de cura".into() } else { bits::tiny_name(lib, &l.key) };
    let goal = goal.map(|g| if v + 0.05 >= g { (format!("meta {}", bits::worth(l.zone, g)), true) } else { (format!("faltam {}", bits::worth(l.zone, g - v)), false) });
    Stat1 { glyph, name, value: if l.zone.flat() { bits::full(v) } else { format!("{}%", bits::dec(v, 1)) }, goal }
}

fn shells(store: &Store, w: &Work, p: &model::Person, who: Option<usize>, worth: Option<&[model::EchoWorth]>) -> Vec<Shell> {
    let Some(es) = w.es else { return vec![] };
    let lib = w.lib;
    // O valor de cada linha é o da conta: quem digitou outro no editor vê o que digitou.
    let put = |i: usize, tail: &str| {
        let who = who?;
        w.report.run.pieces.iter().find(|x| x.owner == who && x.src == Src::Echo(i as u8) && x.id.ends_with(&format!(":eco{i}.{tail}"))).map(|x| x.value)
    };
    let name = |k: &str| match k {
        "10002" => "HP fixo".into(),
        "10007" => "ATQ fixo".into(),
        "10010" => "DEF fixa".into(),
        _ => bits::tiny_name(lib, k),
    };
    p.d.slots
        .iter()
        .take(5)
        .enumerate()
        .map(|(i, s)| {
            let cost = draft::slot_cost(lib, s);
            let echo = s.echo.and_then(|id| lib.echo(id));
            let gain = worth.and_then(|x| x.get(i)).filter(|_| w.report.total > 0.0);
            let mut subs: Vec<(f64, usize, Roll)> = draft::open_subs(es, s)
                .iter()
                .filter(|x| !x.key.is_empty())
                .filter_map(|x| Some((x, x.value?)))
                .enumerate()
                .map(|(j, (x, v))| {
                    let g = gain.and_then(|g| g.subs.get(j)).copied().unwrap_or(0.0);
                    let v = put(i, &format!("s{}", x.key)).unwrap_or(v);
                    (g, j, Roll { name: name(&x.key), value: bits::stat_value(&x.key, v), tier: draft::tier(es, x) })
                })
                .collect();
            subs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let main = draft::main_stat(es, cost, s.main.as_deref());
            Shell {
                // O custo 4 já diz que é um chefe; a palavra só tomaria a linha do nome.
                name: echo.map(|e| loc(&e.name)).map(|n| n.strip_prefix("Reminiscência: ").unwrap_or(n).to_owned()),
                icon: echo.and_then(|e| e.icon.as_deref()).map(|i| store.asset_uri(i)),
                sonata: s.sonata.and_then(|x| lib.sonata(x)).and_then(|x| x.icon.as_deref()).map(|i| store.asset_uri(i)),
                cost,
                level: s.level,
                main: main.map(|m| (bits::tiny_name(lib, &m.key), bits::stat_value(&m.key, put(i, "m").unwrap_or_else(|| tethys_calc::run::echo_value(es, m, s.level))))),
                fixed: es.cost(cost).map(|c| (bits::tiny_name(lib, &c.fixed.key), bits::stat_value(&c.fixed.key, put(i, "f").unwrap_or_else(|| tethys_calc::run::echo_value(es, &c.fixed, s.level))))),
                subs: subs.into_iter().map(|x| x.2).collect(),
                gain: gain.filter(|g| g.all >= SMALL).map(|g| bits::gain(g.all)),
            }
        })
        .collect()
}
