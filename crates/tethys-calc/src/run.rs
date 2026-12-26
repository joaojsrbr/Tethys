//! A rotação do time, golpe por golpe.
//!
//! Cada pessoa entra na ordem dos turnos e solta a sequência dela; quem tem um corte nela
//! ([`SWAP`]) volta a campo depois que todas passaram. O que liga e desliga
//! bônus é o que acontece na rotação:
//!
//! - Habilidade, Liberação, Intro e Eco ligam o bônus **antes** do golpe; básico e pesado, **depois**.
//! - Bônus em si mesma acaba quando ela sai; o de "quem entra" acaba quando essa pessoa sai; o do
//!   time vale até o fim da rotação.
//! - Quem abre a primeira rotação não tem Intro. A Outro sai em cada troca.
//! - Com mais de uma rotação ([`Team::laps`]) elas são jogadas **em sequência**: a última pessoa passa
//!   a Outro para a primeira, que agora entra com Intro, e o bônus que dura uma rotação inteira
//!   ([`LAP_SECONDS`]) ou não tem prazo chega à seguinte.
//! - Bônus de time com o mesmo nome não soma duas vezes, como o jogo avisa em cada texto.
//!
//! O jogo não publica quanto dura cada animação. Por isso não há tempo aqui: o prazo de cada bônus
//! aparece na tela, e a conta é de **dano por rotação**, não por segundo.

use crate::effect::{Effect, Kinds, Status, Trigger, Who};
use crate::formula::{average, factors, hit, Base, Enemy, Factors, Stat, Zone, Zones};
use crate::rules;
use crate::kit::{tune_break, zone_of_key, Dex, EchoKit, Group, Kit, Move, Route, Src, WeaponKit, SWAP, TUNE_BREAK, TUNE_BOOST};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tethys_sync::model::EchoSystem;

/// Quanto a comunidade conta por rotação: quatro cabem em dois minutos. Só decide que bônus de time
/// passa de uma rotação para a outra.
pub const LAP_SECONDS: f64 = 30.0;

/// O eco de um encaixe.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct EchoPick {
    pub echo: Option<u32>,
    pub cost: u8,
    pub sonata: Option<u32>,
    pub main: Option<String>,
    pub level: u32,
    /// (atributo, valor), só os liberados no nível.
    pub subs: Vec<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: u32,
    pub level: u32,
    pub chain: u8,
    pub weapon: Option<u32>,
    pub weapon_level: u32,
    pub rank: u8,
    /// Nível de cada habilidade, na ordem de [`Group::LEVELED`].
    pub skills: [u8; 5],
    pub echoes: Vec<EchoPick>,
    /// O modo dela, para quem tem mais de um (posição em [`Kit::modes`]).
    pub mode: Option<u8>,
    /// A sequência dela. Com [`SWAP`] no meio, ela entra em campo mais de uma vez por rotação.
    pub route: Route,
}

impl Member {
    pub fn new(id: u32) -> Self {
        Member { id, level: 90, chain: 0, weapon: None, weapon_level: 90, rank: 1, skills: [10; 5], echoes: vec![], mode: None, route: vec![] }
    }
    fn skill(&self, g: Group) -> usize {
        Group::LEVELED.iter().position(|x| *x == g).map_or(10, |i| self.skills[i] as usize)
    }
}

/// O que a pessoa mudou numa peça da conta.
#[derive(Clone, Copy, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tweak {
    /// Outro valor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<f64>,
    /// Outro número de acúmulos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// Desligado (`Some(false)`) ou sempre ligado (`Some(true)`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
}

impl Tweak {
    pub fn is_empty(&self) -> bool {
        *self == Tweak::default()
    }
}

/// Ajustes por peça: `"1511:arma.1"`.
pub type Tweaks = BTreeMap<String, Tweak>;

/// Um bônus posto à mão.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Extra {
    pub id: u32,
    pub owner: u32,
    pub team: bool,
    pub zone: Zone,
    pub value: f64,
    #[serde(default)]
    pub element: Option<u32>,
    #[serde(default)]
    pub kinds: u16,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Team {
    /// Na ordem em que entram.
    pub members: Vec<Member>,
    pub enemy: Enemy,
    pub tweaks: Tweaks,
    pub extras: Vec<Extra>,
    /// Quantas rotações seguidas a conta soma (0 = uma).
    pub laps: u32,
}

/// Uma parcela da conta, ligada ou não.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: String,
    pub owner: usize,
    pub src: Src,
    pub label: String,
    pub effect: Effect,
    /// Valor em uso e o valor da fonte, por acúmulo.
    pub value: f64,
    pub source: f64,
    /// Acúmulos que a pessoa fixou.
    pub stacks: Option<u32>,
    pub forced: Option<bool>,
    pub edited: bool,
    /// Chave do atributo, quando é um (eco, nó, arma).
    pub key: Option<String>,
    /// Outra pessoa do time já dá este mesmo bônus.
    pub twin: bool,
    /// O estado de que ele depende ("ao aplicar Clarão Voltaico…") existe neste time.
    pub met: bool,
}

impl Piece {
    /// Vale desde o começo, sem depender da rotação.
    pub fn always(&self) -> bool {
        self.forced == Some(true) || (self.src != Src::Outro && (self.effect.on.always() || (self.met && self.effect.who != Who::Next)))
    }
    pub fn off(&self) -> bool {
        self.forced == Some(false) || self.twin
    }
    /// Depende de uma situação que a rotação não mostra, e ninguém ligou.
    pub fn waiting(&self) -> bool {
        self.forced.is_none() && self.effect.on == Trigger::MANUAL && !self.met
    }
    /// Sai junto com a troca, sem esperar outro gatilho.
    fn on_leave(&self) -> bool {
        (self.src == Src::Outro && (self.effect.on.always() || self.met)) || (self.met && self.effect.who == Who::Next)
    }
    pub(crate) fn full(&self) -> u32 {
        self.stacks.unwrap_or(self.effect.max.max(1))
    }
    fn fits(&self, key: &str, kinds: Kinds, element: u32, stat: Stat) -> bool {
        let e = &self.effect;
        let own = match stat {
            Stat::Negative(..) => e.kinds.has(Kinds::NEGATIVE) || !e.moves.is_empty(),
            _ => e.kinds.has(Kinds::TUNE.with(Kinds::HACK).with(Kinds::STEADY)) || !e.moves.is_empty(),
        };
        stat.takes(e.zone, own) && e.element.is_none_or(|x| x == element) && (e.kinds.any() || e.kinds.has(kinds)) && (e.moves.is_empty() || e.moves.iter().any(|m| m == key))
    }
}

/// Um pedaço de golpe pronto para a conta: quem bate, com que soma, quantas vezes.
#[derive(Clone, Debug)]
pub struct Shot {
    pub owner: usize,
    pub key: String,
    pub name: String,
    pub kinds: Kinds,
    pub element: u32,
    pub stat: Stat,
    /// (taxa, fixo, acertos).
    pub hits: Vec<(u32, f64, u32)>,
    /// Quantas vezes o golpe sai igual a este.
    pub times: u32,
    /// Em quantas rotações este pedaço se repete sem mudar nada.
    pub laps: u32,
    /// Soma fixa, separada por quem dá o bônus.
    zones: Vec<Zones>,
    /// As peças que entram: (peça, acúmulos).
    pub pieces: Vec<(u16, u32)>,
    /// Passo da rotação de onde saiu.
    pub step: usize,
}

/// Um aperto da rotação, para a tela.
#[derive(Clone, Debug)]
pub struct Step {
    pub owner: usize,
    /// Posição na sequência dela; `None` = saiu da troca (Intro ou Outro).
    pub at: Option<usize>,
    pub key: String,
    pub name: String,
    pub kinds: Kinds,
    pub times: u32,
    /// As partes deste aperto em [`Run::shots`].
    pub shots: std::ops::Range<usize>,
    /// Bônus que este aperto ligou.
    pub lit: Vec<u16>,
}

/// Uma rotação, ou várias seguidas que saem iguais.
#[derive(Clone, Debug, PartialEq)]
pub struct Lap {
    pub steps: std::ops::Range<usize>,
    pub times: u32,
}

struct Growing {
    piece: u16,
    owner: usize,
}

/// Uma mudança a experimentar em alguém: some isto à soma dela.
#[derive(Clone, Debug, PartialEq)]
pub struct Delta {
    pub zone: Zone,
    pub element: Option<u32>,
    pub kinds: Kinds,
    pub units: i64,
}

impl Delta {
    pub fn of_key(key: &str, value: f64) -> Option<Delta> {
        let (zone, element, kinds) = zone_of_key(key)?;
        Some(Delta { zone, element, kinds, units: zone.units(value) })
    }
    pub fn minus(mut self) -> Delta {
        self.units = -self.units;
        self
    }
}

/// As rotações jogadas.
pub struct Run {
    pub kits: Vec<Arc<Kit>>,
    pub weapons: Vec<Option<Arc<WeaponKit>>>,
    pub echoes: Vec<Option<Arc<EchoKit>>>,
    pub members: Vec<Member>,
    pub enemy: Enemy,
    pub bases: Vec<Base>,
    pub pieces: Vec<Piece>,
    pub shots: Vec<Shot>,
    pub steps: Vec<Step>,
    pub laps: Vec<Lap>,
    growing: Vec<Growing>,
    /// O que vale sempre para cada pessoa (a ficha dela), sem os bônus que crescem.
    sheet: Vec<Zones>,
    total: f64,
}

/// Valor de um atributo de eco no nível, como o jogo corta: sem arredondar para cima.
pub fn echo_value(es: &EchoSystem, st: &tethys_sync::model::EchoStat, level: u32) -> f64 {
    let v = es.value(st, level);
    if st.pct { ((v * 100.0 + 1e-6).floor()) / 100.0 } else { (v + 1e-6).floor() }
}

struct Builder<'a> {
    tweaks: &'a Tweaks,
    out: Vec<Piece>,
}

impl Builder<'_> {
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, owner: usize, who: u32, code: &str, src: Src, label: &str, effect: Effect, source: f64, key: Option<&str>) {
        let id = format!("{who}:{code}");
        let t = self.tweaks.get(&id).copied().unwrap_or_default();
        self.out.push(Piece {
            owner,
            src,
            label: label.into(),
            value: t.v.unwrap_or(source),
            source,
            stacks: t.n,
            forced: t.on,
            edited: t.v.is_some() || t.n.is_some(),
            key: key.map(Into::into),
            twin: false,
            met: false,
            effect,
            id,
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn stat(&mut self, owner: usize, who: u32, code: &str, src: Src, label: &str, key: &str, v: f64) {
        if let (Some((zone, el, kinds)), true) = (zone_of_key(key), v != 0.0) {
            let mut e = Effect::new(zone, v, "");
            e.element = el;
            e.kinds = kinds;
            self.put(owner, who, code, src, label, e, v, Some(key));
        }
    }
}

/// Quantas peças de cada sonata a pessoa tem. O mesmo eco duas vezes conta uma só.
pub fn sonata_pieces(echoes: &[EchoPick]) -> Vec<(u32, u32)> {
    let mut seen: Vec<u32> = vec![];
    let mut out: Vec<(u32, u32)> = vec![];
    for e in echoes {
        let Some(s) = e.sonata else { continue };
        if let Some(id) = e.echo {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
        }
        match out.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 += 1,
            None => out.push((s, 1)),
        }
    }
    out
}

fn pieces_of(dex: &Dex, es: Option<&EchoSystem>, team: &Team, kits: &[Arc<Kit>], members: &[Member]) -> Vec<Piece> {
    let mut b = Builder { tweaks: &team.tweaks, out: vec![] };
    for (o, (m, k)) in members.iter().zip(kits).enumerate() {
        for (key, v) in &k.base {
            b.stat(o, m.id, &format!("base.{key}"), Src::Base, if key == TUNE_BOOST { "Da ficha dela" } else { "De todo personagem" }, key, *v);
        }
        for (key, v) in &k.nodes {
            b.stat(o, m.id, &format!("nos.{key}"), Src::Nodes, "Árvore de habilidades", key, *v);
        }
        for x in &k.buffs {
            let other_mode = x.effect.mode.is_some_and(|w| Some(w) != m.mode);
            if !other_mode && !matches!(x.src, Src::Chain(c) if c > m.chain) {
                b.put(o, m.id, &x.id, x.src, &x.label, x.effect.clone(), x.effect.value(1), None);
            }
        }
        if let Some(w) = m.weapon.and_then(|w| dex.weapons.get(&w)) {
            if let Some((key, c)) = &w.sub {
                b.stat(o, m.id, "arma.sub", Src::Weapon, &w.name, key, c.at(m.weapon_level));
            }
            for (i, e) in w.effects.iter().enumerate() {
                let mut e = e.clone();
                if rules::wields(m.id, w.id, &mut e) {
                    let v = e.value(m.rank);
                    b.put(o, m.id, &format!("arma.{i}"), Src::Weapon, &w.name, e, v, None);
                }
            }
        }
        for (i, e) in m.echoes.iter().enumerate() {
            let kit = e.echo.and_then(|x| dex.echoes.get(&x));
            let label = kit.map_or_else(|| format!("Eco de custo {}", e.cost), |k| k.name.clone());
            let src = Src::Echo(i as u8);
            if let Some(es) = es {
                if let Some(c) = es.cost(e.cost) {
                    if let Some(st) = c.stats.iter().find(|s| Some(&s.key) == e.main.as_ref()) {
                        b.stat(o, m.id, &format!("eco{i}.m"), src, &label, &st.key, echo_value(es, st, e.level));
                    }
                    b.stat(o, m.id, &format!("eco{i}.f"), src, &label, &c.fixed.key, echo_value(es, &c.fixed, e.level));
                }
            }
            for (key, v) in &e.subs {
                b.stat(o, m.id, &format!("eco{i}.s{key}"), src, &label, key, *v);
            }
            if let (0, Some(k)) = (i, kit) {
                for (j, (x, _)) in k.effects.iter().enumerate().filter(|(_, (_, only))| only.is_empty() || only.contains(&m.id)) {
                    b.put(o, m.id, &format!("principal.{j}"), Src::EchoSkill, &k.name, x.clone(), x.value(1), None);
                }
            }
        }
        let coordinated = k.moves.iter().any(|x| x.kinds.has(Kinds::COORD));
        for (s, n) in sonata_pieces(&m.echoes) {
            let Some(k) = dex.sonatas.get(&s) else { continue };
            for (j, (need, x)) in k.effects.iter().enumerate() {
                if n >= *need {
                    let mut x = x.clone();
                    rules::wears(m.id, s, coordinated, &mut x);
                    let v = x.value(1);
                    b.put(o, m.id, &format!("son{s}.{j}"), Src::Sonata(s), &k.name, x, v, None);
                }
            }
        }
        for x in team.extras.iter().filter(|x| x.owner == m.id) {
            let mut e = Effect::new(x.zone, x.value, "");
            e.element = x.element;
            e.kinds = Kinds(x.kinds);
            e.who = if x.team { Who::Team } else { Who::Me };
            b.put(o, m.id, &format!("extra.{}", x.id), Src::Extra(x.id), "Bônus à mão", e, x.value, None);
        }
    }
    let mut out = b.out;
    // Cada uma que responde à Tensão aumenta em 1 o limite de acúmulos no alvo.
    let answers = kits.iter().filter(|k| k.buffs.iter().any(|b| b.id == rules::STRAIN)).count() as u32;
    for p in out.iter_mut().filter(|p| p.id.ends_with(rules::STRAIN)) {
        p.effect.max = 1 + answers;
    }
    // Quem aplica cada estado, neste time e nestes modos.
    let mut own: Vec<Status> = members.iter().zip(kits).map(|(m, k)| k.applied(m.mode)).collect();
    // O Uníssono nasce da troca: sem colega, ninguém o dá nem responde a ele.
    if let [alone] = own.as_mut_slice() {
        *alone = alone.without(Status::UNISON);
    }
    let mut team_has = own.iter().fold(Status::default(), |a, s| a.with(*s));
    if kits.len() > 2 && kits.iter().all(|k| k.element == kits[0].element) {
        team_has = team_has.with(Status::MONO);
    }
    for p in out.iter_mut() {
        rules::forge(&p.id, &mut p.effect, members[p.owner].chain, team_has);
    }
    for p in out.iter_mut().filter(|p| p.effect.on == Trigger::MANUAL) {
        let e = &p.effect;
        // "Se quem entra aplicar…": vale o que a próxima da ordem aplica.
        let who = if e.who == Who::Next { (p.owner + 1) % own.len() } else { p.owner };
        p.met = if e.needs.any() { e.mode.is_some() } else { (if e.own { own[who] } else { team_has }).has(e.needs) };
    }
    // Um acúmulo por pessoa que aplica o estado. Sem ninguém (ou com menos gente do que a frase pede), o
    // bônus não existe neste time, tenha o gatilho que tiver: é o que faz o modo errado perder dano.
    for p in out.iter_mut().filter(|p| !p.effect.needs.any()) {
        let e = &p.effect;
        let m = &members[p.owner];
        let heads = rules::crowd(m.id, m.chain, rules::heads(kits, &own, e.needs));
        let who = if e.who == Who::Next { (p.owner + 1) % own.len() } else { p.owner };
        let here = if e.own && !e.each { own[who].has(e.needs) } else { team_has.has(e.needs) };
        if !here || heads < e.least {
            p.effect.on = Trigger::MANUAL;
            p.met = false;
        } else if e.heads {
            p.effect.max = e.max.min(heads).max(1);
        }
    }
    // Um acúmulo por colega do mesmo elemento; sozinha no elemento, o bônus não existe.
    for p in out.iter_mut().filter(|p| p.effect.kin) {
        let kin = kits.iter().enumerate().filter(|(o, k)| *o != p.owner && k.element == kits[p.owner].element).count() as u32;
        if kin == 0 {
            (p.effect.on, p.met) = (Trigger::MANUAL, false);
        }
        p.effect.max = p.effect.max.min(kin).max(1);
    }
    // O que cresce com os acúmulos de Erosão no alvo.
    let depth = rules::erosion(members, &own);
    for p in out.iter_mut() {
        let Some(n) = rules::by_erosion(&p.id, depth) else { continue };
        if n == 0 {
            (p.effect.on, p.met) = (Trigger::MANUAL, false);
        }
        p.effect.max = n.max(1);
    }
    for p in out.iter_mut().filter(|p| p.effect.trail) {
        let n = rules::trail(members, kits, &own, p.owner, p.effect.needs);
        if n == 0 {
            (p.effect.on, p.met) = (Trigger::MANUAL, false);
        }
        p.effect.max = n.max(1);
    }
    // A mesma Ruína no mesmo alvo: quem mais a aplica não a soma de novo.
    let mut bane = out.iter_mut().filter(|p| p.effect.needs == Status::BANE && p.id.ends_with(rules::BANE));
    if let Some(p) = bane.next() {
        p.effect.max = rules::bane_cap(members);
    }
    bane.for_each(|p| p.twin = true);
    // Quantas Dádivas do Uníssono o time junta, e o que cresce com elas.
    let gifts: u32 = members.iter().zip(&own).filter(|(_, s)| s.has(Status::UNISON)).map(|(m, _)| rules::gifts(m.id, m.chain)).sum();
    for p in out.iter_mut().filter(|p| p.effect.needs == Status::UNISON && !p.effect.own && (p.effect.who == Who::Team || matches!(p.src, Src::Chain(_)))) {
        p.effect.max = gifts.clamp(1, 4);
        // Só responde quem entra com uma colega em Uníssono: sozinha ninguém ganha a Dádiva.
        if p.effect.who == Who::Team && own.iter().filter(|s| s.has(Status::UNISON)).count() < 2 {
            p.met = false;
        }
    }
    if let Some(p) = out.iter_mut().find(|p| gifts == 1 && !p.edited && p.id == "1312:in2.0") {
        p.value = 50.0;
    }
    // O colega que a frase cita não está no time: não acontece.
    for p in out.iter_mut().filter(|p| p.effect.beside.is_some_and(|id| members.iter().all(|m| m.id != id))) {
        p.effect.on = Trigger::MANUAL;
        p.met = false;
    }
    // Bônus de time de mesmo nome: vale o maior. A Dádiva do Uníssono é um efeito só, que a ficha de
    // cada uma que o dá descreve de novo.
    let mut best: HashMap<(String, usize), usize> = HashMap::new();
    for i in 0..out.len() {
        let p = &out[i];
        // O sexto elo da Suoming aumenta a Dádiva: soma com ela.
        let gift = p.effect.zone == Zone::Taken && p.effect.each && p.effect.needs == Status::UNISON && !matches!(p.src, Src::Chain(_));
        if p.effect.who == Who::Me || !(gift || matches!(p.src, Src::Weapon | Src::Sonata(_))) || p.forced == Some(false) {
            continue;
        }
        let nth = p.id.rsplit('.').next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let k = if gift { ("Dádiva do Uníssono".to_owned(), 0) } else { (p.label.clone(), nth) };
        match best.get(&k).copied() {
            Some(j) if out[j].value * out[j].full() as f64 >= p.value * p.full() as f64 => out[i].twin = true,
            Some(j) => {
                out[j].twin = true;
                best.insert(k, i);
            }
            None => {
                best.insert(k, i);
            }
        }
    }
    out
}

/// Um bônus ligado agora: a peça, para quem (`None` = time) e quantos acúmulos.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Live {
    piece: usize,
    to: Option<usize>,
    n: u32,
}

impl Run {
    /// Uma pessoa sem colega: ninguém troca com ela, então não há Intro, Outro nem Uníssono.
    pub fn alone(&self) -> bool {
        self.members.len() == 1
    }

    /// Joga a volta. Quem ainda não tem ficha carregada fica de fora.
    pub fn new(dex: &Dex, es: Option<&EchoSystem>, team: &Team) -> Run {
        let members: Vec<Member> = team.members.iter().filter(|m| dex.kits.contains_key(&m.id)).cloned().collect();
        let kits: Vec<Arc<Kit>> = members.iter().map(|m| dex.kits[&m.id].clone()).collect();
        let weapons: Vec<_> = members.iter().map(|m| m.weapon.and_then(|w| dex.weapons.get(&w)).cloned()).collect();
        let echoes: Vec<_> = members.iter().map(|m| m.echoes.first().and_then(|e| e.echo).and_then(|e| dex.echoes.get(&e)).cloned()).collect();
        let pieces = pieces_of(dex, es, team, &kits, &members);
        let fixed = |m: &Member, code: &str, v: f64| team.tweaks.get(&format!("{}:{code}", m.id)).and_then(|t| t.v).unwrap_or(v);
        let bases = members
            .iter()
            .zip(&kits)
            .zip(&weapons)
            .map(|((m, k), w)| Base {
                atk: fixed(m, "atk", k.atk.at(m.level)) + w.as_ref().map_or(0.0, |w| fixed(m, "arma.atk", w.atk.at(m.weapon_level))),
                hp: fixed(m, "hp", k.hp.at(m.level)),
                def: fixed(m, "def", k.def.at(m.level)),
            })
            .collect();
        let growing = pieces.iter().enumerate().filter(|(_, p)| p.effect.scale.is_some() && !p.edited).map(|(i, p)| {
            // O que cresce com o Bônus de Ruptura de quem entra olha a ficha dela, e não a de quem sai.
            let next = p.effect.who == Who::Next && p.effect.scale.is_some_and(|s| matches!(s.from, Zone::Boost | Zone::Pace));
            Growing { piece: i as u16, owner: if next { (p.owner + 1) % members.len() } else { p.owner } }
        }).collect();
        let mut run = Run { sheet: vec![Zones::default(); members.len()], kits, weapons, echoes, members, enemy: team.enemy, bases, pieces, shots: vec![], steps: vec![], laps: vec![], growing, total: 0.0 };
        run.sheet = (0..run.members.len()).map(|o| run.sheet_of(o, |_| true)).collect();
        run.settle_growing();
        run.play(team.laps.max(1));
        run.total = run.shots.iter().map(|s| run.whole(s)).sum();
        run
    }

    /// A soma fixa que aparece na ficha de alguém: só o que vale para todo golpe dela.
    fn sheet_of(&self, o: usize, keep: impl Fn(&Piece) -> bool) -> Zones {
        let mut z = Zones::default();
        for p in &self.pieces {
            let e = &p.effect;
            let mine = p.owner == o || (e.who == Who::Team && self.chosen(p, o));
            if mine && p.always() && !p.off() && e.element.is_none() && e.kinds.any() && e.moves.is_empty() && e.scale.is_none() && keep(p) {
                z.add(e.zone, e.zone.units(p.value) * p.full() as i64);
            }
        }
        z
    }

    /// Põe nas peças que crescem o valor de agora.
    ///
    /// Primeiro o que sai da Dissonância: ele dá Bônus de Ruptura, de que os outros crescem.
    fn settle_growing(&mut self) {
        let by_pace = |r: &Run, g: &Growing| r.pieces[g.piece as usize].effect.scale.is_some_and(|s| s.from == Zone::Pace);
        for first in [true, false] {
            for i in 0..self.growing.len() {
                let g = &self.growing[i];
                if by_pace(self, g) != first {
                    continue;
                }
                let v = self.grown(g, &self.sheet[g.owner]);
                let p = &mut self.pieces[g.piece as usize];
                p.value = v;
                p.source = v;
            }
            if first {
                let got: Vec<(usize, i64)> = self.pieces.iter().filter(|p| p.always() && !p.off() && p.effect.zone == Zone::Boost && p.effect.scale.is_some()).flat_map(|p| (0..self.members.len()).filter(|o| self.reach(p, *o)).map(|o| (o, Zone::Boost.units(p.value))).collect::<Vec<_>>()).collect();
                for (o, v) in got {
                    self.sheet[o].add(Zone::Boost, v);
                }
            }
        }
    }

    fn grown(&self, g: &Growing, sheet: &Zones) -> f64 {
        let Some(s) = self.pieces[g.piece as usize].effect.scale else { return 0.0 };
        // HP conta em milhares de pontos, que é como as fichas falam.
        s.value(if s.from == Zone::Pace { 100.0 + sheet.get(Zone::Pace) as f64 / 100.0 } else if s.from.flat() { sheet.get(s.from) as f64 } else if s.from == Zone::Hp { self.bases[g.owner].hp * (1.0 + sheet.get(Zone::Hp) as f64 / 1e4) / 1000.0 + sheet.get(Zone::HpFlat) as f64 / 1000.0 } else { sheet.get(s.from) as f64 / 100.0 })
    }

    /// Quem entra a cada vez, numa rotação: (pessoa, pedaço da sequência dela). Quem volta a campo
    /// entra de novo na mesma ordem, depois de todas terem entrado uma vez.
    fn turns(&self) -> Vec<(usize, std::ops::Range<usize>)> {
        let parts: Vec<Vec<std::ops::Range<usize>>> = self
            .members
            .iter()
            .map(|m| {
                let mut v = vec![];
                let mut from = 0;
                for (i, _) in m.route.iter().enumerate().filter(|(_, x)| x.0 == SWAP) {
                    v.push(from..i);
                    from = i + 1;
                }
                // Um corte no fim da sequência não é outra entrada.
                if from < m.route.len() || v.is_empty() {
                    v.push(from..m.route.len());
                }
                v
            })
            .collect();
        let most = parts.iter().map(Vec::len).max().unwrap_or(0);
        (0..most).flat_map(|r| parts.iter().enumerate().filter_map(move |(o, p)| p.get(r).map(|x| (o, x.clone())))).collect()
    }

    fn play(&mut self, rounds: u32) {
        let turns = self.turns();
        let mut live: Vec<Live> = vec![];
        let mut steps: Vec<Step> = vec![];
        let mut shots: Vec<Shot> = vec![];
        let mut laps: Vec<Lap> = vec![];
        let mut was: Vec<Live> = vec![];
        // Quem está em campo.
        let mut field: Option<usize> = None;
        for lap in 0..rounds {
            if lap > 0 {
                // Quem ainda está em campo guarda os seus até a troca.
                let last = field.filter(|_| self.members.len() > 1);
                live.retain(|l| (last.is_some() && l.to == last) || self.pieces[l.piece].effect.seconds.is_none_or(|s| s >= LAP_SECONDS));
                let mut now = live.clone();
                now.sort_unstable();
                // Começa igual à anterior: as que faltam saem todas iguais. A primeira não serve de
                // medida, porque quem abre entra sem Intro.
                if now == was && (lap > 1 || last.is_none()) {
                    if let Some(l) = laps.last_mut() {
                        l.times += rounds - lap;
                    }
                    break;
                }
                was = now;
            }
            let start = steps.len();
            for (o, part) in &turns {
                let route = &self.members[*o].route;
                // A Intro escrita na sequência é a que sai na troca.
                let intro = route[part.clone()].first().filter(|x| self.kits[*o].mv(&x.0).is_some_and(|m| m.group == Group::Intro)).map(|x| (part.start, x.0.as_str()));
                match field {
                    Some(f) if f != *o => {
                        self.leave(&mut steps, &mut shots, &mut live, f, *o);
                        self.enter(&mut steps, &mut shots, &mut live, *o, intro);
                    }
                    // Volta com Intro logo depois de sair: alguém do time passou por campo no meio.
                    Some(f) if intro.is_some() && part.start > 0 && self.members.len() > 1 => {
                        let by = (f + self.members.len() - 1) % self.members.len();
                        self.leave(&mut steps, &mut shots, &mut live, f, by);
                        live.retain(|l| l.to != Some(by));
                        self.enter(&mut steps, &mut shots, &mut live, *o, intro);
                    }
                    _ => {}
                }
                field = Some(*o);
                for (at, (key, times)) in route.iter().enumerate().take(part.end).skip(part.start + intro.is_some() as usize) {
                    self.act(&mut steps, &mut shots, &mut live, *o, at, key, (*times).clamp(1, 60));
                }
            }
            laps.push(Lap { steps: start..steps.len(), times: 1 });
        }
        for l in &laps {
            for s in &steps[l.steps.clone()] {
                shots[s.shots.clone()].iter_mut().for_each(|x| x.laps = l.times);
            }
        }
        self.steps = steps;
        self.shots = shots;
        self.laps = laps;
    }

    /// `was` sai com a Outro, e quem entra é `o`.
    fn leave(&self, steps: &mut Vec<Step>, shots: &mut Vec<Shot>, live: &mut Vec<Live>, was: usize, o: usize) {
        let lit = self.fire(live, was, Trigger::OUTRO, "outro0", Some(o), true);
        let kit = &self.kits[was];
        match kit.moves.iter().find(|m| m.group == Group::Outro) {
            Some(m) => self.press(steps, shots, live, was, None, &m.key, 1, lit),
            None => {
                let at = shots.len();
                let name = kit.buffs.iter().find(|b| b.src == Src::Outro).map_or_else(|| "Outro".into(), |b| b.label.clone());
                steps.push(Step { owner: was, at: None, key: "outro".into(), name, kinds: Kinds::OUTRO, times: 1, shots: at..at, lit });
            }
        }
        live.retain(|l| l.to != Some(was));
    }

    /// `o` entra com a Intro: a escrita na sequência, ou a primeira da ficha.
    fn enter(&self, steps: &mut Vec<Step>, shots: &mut Vec<Shot>, live: &mut Vec<Live>, o: usize, intro: Option<(usize, &str)>) {
        let mv = intro.map(|x| x.1).or_else(|| self.kits[o].moves.iter().find(|m| m.group == Group::Intro).map(|m| m.key.as_str()));
        let key = mv.unwrap_or("intro0");
        let mut lit = self.fire(live, o, Trigger::INTRO, key, None, false);
        if self.kits[o].heals.contains(&Group::Intro) {
            lit.extend(self.fire(live, o, Trigger::HEAL, key, None, false));
        }
        match mv {
            Some(k) => self.press(steps, shots, live, o, intro.map(|x| x.0), k, 1, lit),
            None => {
                let at = shots.len();
                steps.push(Step { owner: o, at: None, key: "intro".into(), name: "Intro".into(), kinds: Kinds::INTRO, times: 1, shots: at..at, lit });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn act(&self, steps: &mut Vec<Step>, shots: &mut Vec<Shot>, live: &mut Vec<Live>, o: usize, at: usize, key: &str, times: u32) {
        let Some(m) = self.move_of(o, key) else { return };
        // Básico e pesado ligam ao acertar; o resto, ao usar.
        let hits = Trigger::BASIC.with(Trigger::HEAVY);
        let all = m.triggers();
        let echo_hit = all.has(Trigger::ECHO) && m.group != Group::Echo;
        let after = Trigger(all.0 & (hits.0 | if echo_hit { Trigger::ECHO.0 } else { 0 }));
        let mut before = Trigger(all.0 & !after.0);
        if self.kits[o].heals.contains(&m.group) {
            before = before.with(Trigger::HEAL);
        }
        let start = shots.len();
        let mut all = vec![];
        // A Resposta a um estado que ninguém do time põe no alvo não sai.
        if !self.allowed(o, key) {
            steps.push(Step { owner: o, at: Some(at), key: key.into(), name: m.name.clone(), kinds: m.kinds, times, shots: start..start, lit: vec![] });
            return;
        }
        for _ in 0..times {
            let mut lit = if before.always() { vec![] } else { self.fire(live, o, before, key, None, false) };
            let from = shots.len();
            shots.extend(self.shots_of(live, o, &m, steps.len()));
            // Repetições iguais viram uma só, com a conta de vezes.
            let made = shots.len() - from;
            if made > 0 && from >= start + made {
                let same = (0..made).all(|i| shots[from + i].pieces == shots[from - made + i].pieces);
                if same {
                    for i in 0..made {
                        shots[from - made + i].times += 1;
                    }
                    shots.truncate(from);
                }
            }
            if !after.always() {
                lit.extend(self.fire(live, o, after, key, None, false));
            }
            for l in lit {
                if !all.contains(&l) {
                    all.push(l);
                }
            }
        }
        steps.push(Step { owner: o, at: Some(at), key: key.into(), name: m.name.clone(), kinds: m.kinds, times, shots: start..shots.len(), lit: all });
    }

    #[allow(clippy::too_many_arguments)]
    fn press(&self, steps: &mut Vec<Step>, shots: &mut Vec<Shot>, live: &[Live], o: usize, at: Option<usize>, key: &str, times: u32, lit: Vec<u16>) {
        let Some(m) = self.move_of(o, key) else { return };
        let start = shots.len();
        shots.extend(self.shots_of(live, o, &m, steps.len()));
        steps.push(Step { owner: o, at, key: key.into(), name: m.name.clone(), kinds: m.kinds, times, shots: start..shots.len(), lit });
    }

    /// O golpe pode sair neste time? Alguns só existem com gente que aplique um estado (ver
    /// [`Kit::gates`]).
    pub fn allowed(&self, o: usize, key: &str) -> bool {
        self.lacks(o, key).is_none()
    }

    /// O que falta para o golpe sair: (o estado, quantas pessoas têm de aplicá-lo).
    pub fn lacks(&self, o: usize, key: &str) -> Option<(Status, u32)> {
        let (_, needs, least) = self.kits.get(o)?.gates.iter().find(|g| g.0 == key)?;
        let heads = self.kits.iter().zip(&self.members).filter(|(k, m)| k.applied(m.mode).has(*needs)).count() as u32;
        let m = &self.members[o];
        (rules::crowd(m.id, m.chain, heads) < *least).then_some((*needs, *least))
    }

    /// Um golpe da ficha, o do eco do encaixe principal, a Ruptura de todos ou um efeito negativo.
    pub fn move_of(&self, o: usize, key: &str) -> Option<Move> {
        if let Some(m) = crate::negative::move_of(key) {
            let raised = rules::bite(self.members.get(o)?.id, key, &self.members).and_then(|k| crate::negative::move_of(&k));
            return Some(raised.map_or(m, |r| Move { key: key.into(), ..r }));
        }
        if key == TUNE_BREAK {
            return Some(tune_break(self.kits.get(o)?.element));
        }
        if key != "eco" {
            return self.kits.get(o)?.mv(key).cloned();
        }
        let e = self.echoes.get(o)?.as_ref()?;
        let mut hits = e.hits.clone();
        for h in &mut hits {
            if h.element == 0 {
                h.element = self.kits[o].element;
            }
        }
        Some(Move { key: "eco".into(), name: e.name.clone(), group: Group::Echo, hits, kinds: Kinds::ECHO, sure: true, form: false })
    }

    /// Liga os bônus de `o` que esperam por `t`. `next` = quem entra; `outro` = é a troca.
    #[allow(clippy::too_many_arguments)]
    fn fire(&self, live: &mut Vec<Live>, o: usize, t: Trigger, key: &str, next: Option<usize>, outro: bool) -> Vec<u16> {
        let mut lit = vec![];
        for (i, p) in self.pieces.iter().enumerate() {
            if p.owner != o || p.off() || p.always() {
                continue;
            }
            let from_outro = outro && p.on_leave();
            if !from_outro && (p.effect.on.always() || !p.effect.on.has(t) || !(p.effect.when.is_empty() || p.effect.when.iter().any(|k| k == key))) {
                continue;
            }
            let to = match p.effect.who {
                Who::Me => Some(o),
                Who::Team => None,
                Who::Next => match next {
                    Some(x) => Some(x),
                    None => continue,
                },
            };
            let cap = p.effect.max.max(1);
            match live.iter_mut().find(|l| l.piece == i && l.to == to) {
                Some(l) => l.n = (l.n + p.effect.gain).min(cap),
                None => live.push(Live { piece: i, to, n: p.effect.gain.min(cap) }),
            }
            lit.push(i as u16);
        }
        lit
    }

    fn shots_of(&self, live: &[Live], o: usize, m: &Move, step: usize) -> Vec<Shot> {
        let mut out: Vec<Shot> = vec![];
        let level = if m.group == Group::Echo { 1 } else { self.members[o].skill(m.group) };
        for h in &m.hits {
            if h.at(level) == 0 && h.flat == 0.0 {
                continue;
            }
            let term = (h.at(level), h.flat, h.n);
            if let Some(s) = out.iter_mut().find(|s| s.kinds == h.kinds && s.element == h.element && s.stat == h.stat) {
                s.hits.push(term);
                continue;
            }
            let mut pieces: Vec<(u16, u32)> = vec![];
            for (i, p) in self.pieces.iter().enumerate() {
                if p.off() || !p.fits(&m.key, h.kinds, h.element, h.stat) {
                    continue;
                }
                let n = if p.always() {
                    if self.reach(p, o) { p.full() } else { 0 }
                } else {
                    live.iter().find(|l| l.piece == i && l.to.is_none_or(|x| x == o) && self.chosen(p, o)).map_or(0, |l| p.stacks.unwrap_or(l.n))
                };
                if n > 0 {
                    pieces.push((i as u16, n));
                }
            }
            let mut zones = vec![Zones::default(); self.members.len()];
            for (i, n) in &pieces {
                let p = &self.pieces[*i as usize];
                zones[p.owner].add(p.effect.zone, p.effect.zone.units(p.value) * *n as i64);
            }
            out.push(Shot { owner: o, key: m.key.clone(), name: m.name.clone(), kinds: h.kinds, element: h.element, stat: h.stat, hits: vec![term], times: 1, laps: 1, zones, pieces, step });
        }
        out
    }

    // -----------------------------------------------------------------------
    // Leituras
    // -----------------------------------------------------------------------

    fn zones(&self, s: &Shot) -> Zones {
        s.zones.iter().fold(Zones::default(), |a, z| a.plus(z))
    }

    fn eval(&self, s: &Shot, z: &Zones) -> f64 {
        let f = factors(s.stat, &self.bases[s.owner], z, self.members[s.owner].level, &self.enemy);
        s.hits.iter().map(|(rate, flat, n)| average(&f, *rate, *flat) * *n as f64).sum::<f64>() * s.times as f64
    }

    /// O dano médio de um pedaço de golpe, em todas as vezes que ele sai na rotação.
    pub fn shot(&self, s: &Shot) -> f64 {
        self.eval(s, &self.zones(s))
    }

    /// O mesmo em todas as rotações em que ele se repete.
    fn whole(&self, s: &Shot) -> f64 {
        self.shot(s) * s.laps as f64
    }

    /// A conta aberta de um pedaço de golpe.
    pub fn factors(&self, s: &Shot) -> Factors {
        factors(s.stat, &self.bases[s.owner], &self.zones(s), self.members[s.owner].level, &self.enemy)
    }

    /// (sem crítico, com crítico) de um uso do golpe.
    pub fn span(&self, s: &Shot) -> (f64, f64) {
        let f = self.factors(s);
        let sum = |crit| s.hits.iter().map(|(r, x, n)| hit(&f, *r, *x, crit) * *n as f64).sum();
        (sum(false), sum(true))
    }

    /// Cada acerto como aparece na tela do jogo: (taxa, quantos iguais, sem crítico, com crítico).
    pub fn terms(&self, s: &Shot) -> Vec<(u32, u32, f64, f64)> {
        let f = self.factors(s);
        s.hits.iter().map(|(r, x, n)| (*r, *n, hit(&f, *r, *x, false), hit(&f, *r, *x, true))).collect()
    }

    /// Os mesmos acertos com uma peça a mais (ou a menos): serve para descobrir o que explica um
    /// número que a pessoa viu no jogo.
    pub fn terms_if(&self, s: &Shot, piece: u16, on: bool) -> Vec<(u32, u32, f64, f64)> {
        let p = &self.pieces[piece as usize];
        let now = s.pieces.iter().find(|x| x.0 == piece).map_or(0, |x| x.1) as i64;
        let want = if on { p.full() as i64 } else { 0 };
        let mut z = self.zones(s);
        z.add(p.effect.zone, p.effect.zone.units(p.value) * (want - now));
        let f = factors(s.stat, &self.bases[s.owner], &z, self.members[s.owner].level, &self.enemy);
        s.hits.iter().map(|(r, x, n)| (*r, *n, hit(&f, *r, *x, false), hit(&f, *r, *x, true))).collect()
    }

    /// Bônus que serviriam para este golpe e não estão valendo nele.
    pub fn idle(&self, s: &Shot) -> Vec<u16> {
        let fits = |p: &Piece| p.fits(&s.key, s.kinds, s.element, s.stat) && self.reach(p, s.owner);
        (0..self.pieces.len() as u16).filter(|i| fits(&self.pieces[*i as usize]) && !s.pieces.iter().any(|x| x.0 == *i)).collect()
    }

    /// O bônus chega a esta pessoa?
    pub fn reaches(&self, piece: usize, o: usize) -> bool {
        self.reach(&self.pieces[piece], o)
    }

    fn reach(&self, p: &Piece, o: usize) -> bool {
        match p.effect.who {
            Who::Me => p.owner == o,
            Who::Team => self.chosen(p, o),
            Who::Next => p.owner != o,
        }
    }

    /// O bônus de time é para `o`? O que não vale para quem o dá pula essa pessoa; o que cada uma ganha
    /// por si só chega a quem aplica o que ele pede.
    fn chosen(&self, p: &Piece, o: usize) -> bool {
        if p.effect.others && p.owner == o {
            return false;
        }
        !p.effect.each || self.kits[o].applied(self.members[o].mode).has(p.effect.needs)
    }

    /// O dano médio de todas as rotações somadas.
    pub fn total(&self) -> f64 {
        self.total
    }

    /// Quantas rotações a conta somou.
    pub fn rounds(&self) -> u32 {
        self.laps.iter().map(|l| l.times).sum::<u32>().max(1)
    }

    /// O dano de uma das rotações diferentes.
    pub fn lap_total(&self, lap: usize) -> f64 {
        self.laps.get(lap).map_or(0.0, |l| self.steps[l.steps.clone()].iter().map(|s| self.step_total(s)).sum())
    }

    /// Um golpe da ficha fora da rotação, só com o que vale sempre.
    pub fn still(&self, o: usize, key: &str) -> Vec<Shot> {
        self.move_of(o, key).map(|m| self.shots_of(&[], o, &m, usize::MAX)).unwrap_or_default()
    }

    pub fn step_total(&self, s: &Step) -> f64 {
        self.shots[s.shots.clone()].iter().map(|x| self.shot(x)).sum()
    }

    /// O dano que cada pessoa dá com os próprios golpes.
    pub fn dealt(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.members.len()];
        for s in &self.shots {
            out[s.owner] += self.whole(s);
        }
        out
    }

    /// De quem é o dano do time, contando o que os bônus de cada uma renderam nos golpes das
    /// outras. É a média de todas as ordens de chegada (valor de Shapley): as partes somam o total.
    pub fn credit(&self) -> Vec<f64> {
        let n = self.members.len();
        let mut out = vec![0.0; n];
        for s in &self.shots {
            let others: Vec<usize> = (0..n).filter(|o| *o != s.owner).collect();
            let with = |set: &[usize]| self.eval(s, &set.iter().fold(s.zones[s.owner], |z, o| z.plus(&s.zones[*o]))) * s.laps as f64;
            let full = self.whole(s);
            let mut mine = full;
            match others.as_slice() {
                [a] => {
                    let d = full - with(&[]);
                    out[*a] += d;
                    mine -= d;
                }
                [a, b] => {
                    let (zero, x, y) = (with(&[]), with(&[*a]), with(&[*b]));
                    let (da, db) = (((x - zero) + (full - y)) / 2.0, ((y - zero) + (full - x)) / 2.0);
                    out[*a] += da;
                    out[*b] += db;
                    mine -= da + db;
                }
                _ => {}
            }
            out[s.owner] += mine;
        }
        out
    }

    /// Total do time se a peça não existisse.
    pub fn without(&self, piece: usize) -> f64 {
        let p = &self.pieces[piece];
        // Tirar Regen. ou Taxa crít. também baixa o que cresce com elas.
        if self.feeds(p.effect.zone, p.owner) && p.always() && !p.off() && p.effect.element.is_none() && p.effect.kinds.any() {
            return self.total_with(p.owner, &[Delta { zone: p.effect.zone, element: None, kinds: Kinds::default(), units: -p.effect.zone.units(p.value) * p.full() as i64 }]);
        }
        let mut t = self.total;
        for s in &self.shots {
            if let Some((_, n)) = s.pieces.iter().find(|x| x.0 as usize == piece) {
                let mut z = self.zones(s);
                z.add(p.effect.zone, -p.effect.zone.units(p.value) * *n as i64);
                t += (self.eval(s, &z) - self.shot(s)) * s.laps as f64;
            }
        }
        t
    }

    /// Os efeitos negativos que alguém do time aplica, no modo em que está.
    pub fn applies(&self) -> Status {
        self.kits.iter().zip(&self.members).fold(Status::default(), |a, (k, m)| a.with(k.applied(m.mode)))
    }

    fn feeds(&self, zone: Zone, owner: usize) -> bool {
        self.growing.iter().any(|g| g.owner == owner && self.pieces[g.piece as usize].effect.scale.is_some_and(|s| s.from == zone))
    }

    /// Total do time com mudanças nos atributos de `who`, sem jogar as rotações de novo.
    pub fn total_with(&self, who: usize, deltas: &[Delta]) -> f64 {
        // O que cresce com o atributo que mudou.
        let mut sheet = self.sheet[who];
        for d in deltas.iter().filter(|d| d.element.is_none() && d.kinds.any()) {
            sheet.add(d.zone, d.units);
        }
        let moved: Vec<(u16, Zone, i64)> = self
            .growing
            .iter()
            .filter(|g| g.owner == who)
            .filter_map(|g| {
                let p = &self.pieces[g.piece as usize];
                let d = p.effect.zone.units(self.grown(g, &sheet)) - p.effect.zone.units(p.value);
                (d != 0).then_some((g.piece, p.effect.zone, d))
            })
            .collect();
        self.shots
            .iter()
            .map(|s| {
                if s.owner != who && moved.is_empty() {
                    return self.whole(s);
                }
                let mut z = self.zones(s);
                if s.owner == who {
                    for d in deltas {
                        if s.stat.takes(d.zone, false) && d.element.is_none_or(|e| e == s.element) && (d.kinds.any() || d.kinds.has(s.kinds)) {
                            z.add(d.zone, d.units);
                        }
                    }
                }
                for (i, zone, u) in &moved {
                    if let Some((_, n)) = s.pieces.iter().find(|x| x.0 == *i) {
                        z.add(*zone, u * *n as i64);
                    }
                }
                self.eval(s, &z) * s.laps as f64
            })
            .sum()
    }

    /// Os atributos que a ficha do jogo mostra: fora de combate, sem bônus de situação nem do time.
    pub fn sheet(&self, o: usize) -> Sheet {
        let z = self.sheet_of(o, |p| p.owner == o && !matches!(p.src, Src::Extra(_)) && p.key.is_some() || (p.owner == o && p.effect.who == Who::Me && matches!(p.src, Src::Weapon | Src::Sonata(_)) && p.effect.on.always()));
        self.attributes(o, z, |p| p.owner == o && (p.key.is_some() || (p.effect.who == Who::Me && matches!(p.src, Src::Weapon | Src::Sonata(_)) && p.effect.on.always())))
    }

    fn attributes(&self, o: usize, z: Zones, keep: impl Fn(&Piece) -> bool) -> Sheet {
        let b = &self.bases[o];
        let attr = |s: Stat| {
            let (p, f) = s.zones();
            crate::formula::attribute(b.of(s), z.get(p), z.get(f))
        };
        let mut bonus: Vec<(Option<u32>, Kinds, i64)> = vec![];
        for p in self.pieces.iter().filter(|p| keep(p) && p.always() && !p.off() && p.effect.zone == Zone::Bonus && p.effect.moves.is_empty()) {
            let v = Zone::Bonus.units(p.value) * p.full() as i64;
            match bonus.iter_mut().find(|x| x.0 == p.effect.element && x.1 == p.effect.kinds) {
                Some(x) => x.2 += v,
                None => bonus.push((p.effect.element, p.effect.kinds, v)),
            }
        }
        bonus.sort_by_key(|x| std::cmp::Reverse(x.2));
        Sheet { atk: attr(Stat::Atk), hp: attr(Stat::Hp), def: attr(Stat::Def), crit: z.get(Zone::Crit), crit_dmg: z.get(Zone::CritDmg), er: z.get(Zone::Er), heal: z.get(Zone::Heal), bonus }
    }
}

/// A ficha de alguém. Porcentagens em décimos de milésimo.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sheet {
    pub atk: f64,
    pub hp: f64,
    pub def: f64,
    pub crit: i64,
    pub crit_dmg: i64,
    pub er: i64,
    pub heal: i64,
    pub bonus: Vec<(Option<u32>, Kinds, i64)>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::kit::{Curve, Hit};

    fn mv(key: &str, group: Group, kinds: Kinds, rate: u32, n: u32) -> Move {
        Move { key: key.into(), name: key.into(), group, hits: vec![Hit { rates: vec![rate], n, flat: 0.0, element: 2, stat: Stat::Atk, kinds }], kinds, sure: true, form: false }
    }

    fn kit(id: u32, buffs: Vec<crate::kit::Buff>) -> Arc<Kit> {
        Arc::new(Kit {
            id,
            element: 2,
            atk: Curve(vec![(90, 1000.0)]),
            hp: Curve(vec![(90, 10_000.0)]),
            def: Curve(vec![(90, 1000.0)]),
            base: vec![("8%".into(), 5.0), ("9%".into(), 150.0), ("11%".into(), 100.0)],
            moves: vec![mv("a0", Group::Basic, Kinds::BASIC, 5000, 1), mv("e0", Group::Skill, Kinds::SKILL, 10_000, 1), mv("r0", Group::Liberation, Kinds::LIBERATION, 20_000, 2), mv("intro0", Group::Intro, Kinds::INTRO, 10_000, 1)],
            buffs,
            ..Default::default()
        })
    }

    fn buff(id: &str, src: Src, f: impl FnOnce(&mut Effect)) -> crate::kit::Buff {
        let mut e = Effect::new(Zone::Bonus, 50.0, "");
        f(&mut e);
        crate::kit::Buff { id: id.into(), src, label: id.into(), effect: e }
    }

    fn who(id: u32, route: &[(&str, u32)]) -> Member {
        Member { route: route.iter().map(|x| (x.0.to_string(), x.1)).collect(), ..Member::new(id) }
    }

    /// Sem crítico e em alvo sem resistência: sobra ATQ × taxa × defesa (0,5013).
    fn plain(rate: f64, bonus: f64) -> f64 {
        let f = Factors { attr: 1000.0, base: 1000.0, mult: 1.0, bonus: 1.0 + bonus, amp: 1.0, boost: 1.0, def: crate::formula::defense(90, 90, 0, 0), res: 1.0, taken: 1.0, crit: 0.05, crit_raw: 0.05, crit_dmg: 1.5 };
        average(&f, (rate * 100.0) as u32, 0.0)
    }

    fn team(members: Vec<Member>) -> Team {
        Team { members, enemy: Enemy { level: 90, res: 0.0 }, ..Default::default() }
    }

    #[test]
    fn bonus_que_cita_a_colega_e_dadiva_repetida() {
        let gift = |id| {
            let k = kit(id, vec![buff("hab-h.0", Src::Skill(Group::Forte), |e| (e.zone, e.who, e.on, e.needs, e.each) = (Zone::Taken, Who::Team, Trigger::MANUAL, Status::UNISON, true)), buff("in1.0", Src::Inherent(1), |e| e.beside = Some(2))]);
            Arc::new(Kit { applies: Status::UNISON, ..Kit::clone(&k) })
        };
        let mut dex = Dex::default();
        for id in [1, 2, 3] {
            dex.kits.insert(id, gift(id));
        }
        let run = |ids: [u32; 2]| Run::new(&dex, None, &team(ids.iter().map(|i| who(*i, &[("e0", 1)])).collect()));
        let with = |r: &Run, id: &str| r.pieces.iter().filter(|p| p.id.ends_with(id) && !p.off() && !p.waiting()).count();
        let (a, b) = (run([1, 2]), run([1, 3]));
        assert_eq!((with(&a, "hab-h.0"), with(&b, "hab-h.0")), (1, 1));
        assert_eq!((with(&a, "in1.0"), with(&b, "in1.0")), (2, 0));
    }

    #[test]
    fn sem_colega_nao_ha_unissono() {
        let waits = |ids: &[u32]| {
            let mut dex = Dex::default();
            for id in ids {
                let k = kit(*id, vec![buff("in1.0", Src::Inherent(1), |e| (e.on, e.needs, e.own) = (Trigger::MANUAL, Status::UNISON, true))]);
                dex.kits.insert(*id, Arc::new(Kit { applies: Status::UNISON, ..Kit::clone(&k) }));
            }
            Run::new(&dex, None, &team(ids.iter().map(|i| who(*i, &[("e0", 1)])).collect())).pieces.iter().find(|p| p.id.ends_with("in1.0")).expect("o bônus").waiting()
        };
        assert!(waits(&[1]));
        assert!(!waits(&[1, 2]));
    }

    /// A Ruptura de todos, com o Bônus de Ruptura que só ganha quem aplica o Hack e com um que olha a
    /// ficha de quem entra.
    #[test]
    fn ruptura_de_sintonia() {
        let own = |id, applies, buffs| {
            let mut k = (*kit(id, buffs)).clone();
            k.applies = applies;
            k.base.push((TUNE_BOOST.into(), 10.0));
            Arc::new(k)
        };
        let hacked = buff("in1.0", Src::Inherent(1), |e| {
            *e = Effect::new(Zone::Boost, 30.0, "");
            (e.who, e.on, e.needs, e.each) = (Who::Team, Trigger::MANUAL, Status::HACK, true);
        });
        let grows = buff("outro.0", Src::Outro, |e| {
            *e = Effect::new(Zone::Atk, 0.3, "");
            (e.who, e.on) = (Who::Next, Trigger::OUTRO);
            e.scale = Some(crate::effect::Scale { from: Zone::Boost, over: 0.0, per: 1.0, gain: 0.3, cap: 15.0 });
        });
        let mut dex = Dex::default();
        dex.kits.insert(1, own(1, Status::default(), vec![hacked, grows]));
        dex.kits.insert(2, own(2, Status::HACK, vec![]));
        let run = Run::new(&dex, None, &Team { members: vec![who(1, &[(TUNE_BREAK, 1)]), who(2, &[(TUNE_BREAK, 1), ("a0", 1)])], enemy: Enemy::default(), ..Default::default() });
        let shot = |o: usize, key: &str| run.shots.iter().find(|s| s.owner == o && s.key == key).unwrap();
        assert_eq!((run.factors(shot(0, TUNE_BREAK)).boost, run.factors(shot(1, TUNE_BREAK)).boost), (1.1, 1.4));
        // 62.698 é o do Modulation, sem Bônus de Ruptura.
        assert!((run.shot(shot(0, TUNE_BREAK)) / (62_698.0 * 1.1) - 1.0).abs() < 0.0005);
        // 40 pontos × 0,3% de ATQ na que entrou; o Bônus de Ruptura não mexe no básico.
        let f = run.factors(shot(1, "a0"));
        assert_eq!((f.attr, f.boost), (1120.0, 1.0));
        assert!(run.reaches(run.pieces.iter().position(|p| p.id == "1:in1.0").unwrap(), 1));
        assert!(!run.reaches(run.pieces.iter().position(|p| p.id == "1:in1.0").unwrap(), 0));
    }

    #[test]
    fn habilidade_liga_antes_e_basico_depois() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("in1.0", Src::Inherent(1), |e| e.on = Trigger::SKILL), buff("in2.0", Src::Inherent(2), |e| {
            e.on = Trigger::BASIC;
            e.max = 2;
        })]));
        let run = Run::new(&dex, None, &team(vec![who(1, &[("a0", 3), ("e0", 1)])]));
        // Básicos: sem bônus, com 1 acúmulo, com 2. Habilidade: 2 acúmulos + o dela.
        let want = plain(50.0, 0.0) + plain(50.0, 0.5) + plain(50.0, 1.0) + plain(100.0, 1.5);
        assert!((run.total() - want).abs() < 1e-6, "{} {want}", run.total());
        assert_eq!(run.steps.len(), 2);
        assert_eq!(run.shots.len(), 4);
        // Repetição igual vira uma linha só.
        let run = Run::new(&dex, None, &team(vec![who(1, &[("r0", 3)])]));
        assert_eq!((run.shots.len(), run.shots[0].times), (1, 3));
        assert!((run.total() - 6.0 * plain(200.0, 0.0)).abs() < 1e-6);
    }

    #[test]
    fn troca_passa_a_outro_e_encerra_o_que_e_so_dela() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("outro.0", Src::Outro, |e| e.who = Who::Next), buff("in1.0", Src::Inherent(1), |e| {
            e.on = Trigger::SKILL;
            e.who = Who::Team;
        })]));
        dex.kits.insert(2, kit(2, vec![]));
        let run = Run::new(&dex, None, &team(vec![who(1, &[("e0", 1)]), who(2, &[("r0", 1)])]));
        let first = plain(100.0, 0.5);
        let second = plain(100.0, 1.0) + 2.0 * plain(200.0, 1.0);
        assert!((run.total() - first - second).abs() < 1e-6);
        // O crédito soma o total e dá parte do dano da segunda a quem deu o bônus.
        let c = run.credit();
        assert!((c.iter().sum::<f64>() - run.total()).abs() < 1e-6);
        assert!(c[0] > run.dealt()[0] && c[1] < run.dealt()[1]);
        // Sem a Outro.
        let i = run.pieces.iter().position(|p| p.src == Src::Outro).unwrap();
        assert!((run.without(i) - first - plain(100.0, 0.5) - 2.0 * plain(200.0, 0.5)).abs() < 1e-6);
    }

    #[test]
    fn quatro_rotacoes_seguidas() {
        let mut dex = Dex::default();
        // A primeira liga um bônus curto e um que dura a rotação inteira; a segunda passa a Outro.
        let team_buff = |id: &str, n, on, secs| buff(id, Src::Inherent(n), |e| {
            e.on = on;
            e.who = Who::Team;
            e.seconds = secs;
        });
        dex.kits.insert(1, kit(1, vec![]));
        dex.kits.insert(2, kit(2, vec![buff("outro.0", Src::Outro, |e| e.who = Who::Next), team_buff("in1.0", 1, Trigger::SKILL, Some(14.0)), team_buff("in2.0", 2, Trigger::LIBERATION, Some(30.0))]));
        let mut t = team(vec![who(1, &[("e0", 1)]), who(2, &[("e0", 1), ("r0", 1)])]);
        let one = Run::new(&dex, None, &t);
        let second = plain(100.0, 0.0) + plain(100.0, 0.5) + 2.0 * plain(200.0, 1.0);
        assert!((one.total() - plain(100.0, 0.0) - second).abs() < 1e-6);
        assert_eq!((one.laps.len(), one.rounds()), (1, 1));
        t.laps = 4;
        let run = Run::new(&dex, None, &t);
        // Da segunda em diante: Intro, com a Outro e o bônus de 30 s da rotação de antes. O de 14 s acabou.
        let open = 2.0 * plain(100.0, 1.0);
        let rest = plain(100.0, 0.5) + plain(100.0, 1.0) + 2.0 * plain(200.0, 1.0);
        assert_eq!(run.laps.iter().map(|l| l.times).collect::<Vec<_>>(), [1, 3]);
        assert!((run.lap_total(0) - one.total()).abs() < 1e-6);
        assert!((run.lap_total(1) - open - rest).abs() < 1e-6, "{} {}", run.lap_total(1), open + rest);
        assert!((run.total() - run.lap_total(0) - 3.0 * run.lap_total(1)).abs() < 1e-6);
        // As leituras somam as quatro.
        assert!((run.dealt().iter().sum::<f64>() - run.total()).abs() < 1e-6);
        assert!((run.credit().iter().sum::<f64>() - run.total()).abs() < 1e-6);
        assert!((run.total_with(0, &[]) - run.total()).abs() < 1e-6);
        for i in 0..run.pieces.len() {
            let mut off = t.clone();
            off.tweaks.insert(run.pieces[i].id.clone(), Tweak { on: Some(false), ..Default::default() });
            assert!((run.without(i) - Run::new(&dex, None, &off).total()).abs() < 1e-6, "{}", run.pieces[i].id);
        }
    }

    #[test]
    fn sozinha_as_rotacoes_saem_iguais() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![]));
        let mut t = team(vec![who(1, &[("e0", 1)])]);
        t.laps = 4;
        let run = Run::new(&dex, None, &t);
        assert_eq!((run.laps.len(), run.rounds(), run.steps.len()), (1, 4, 1));
        assert!((run.total() - 4.0 * plain(100.0, 0.0)).abs() < 1e-6);
    }

    #[test]
    fn experimentar_um_atributo_da_o_mesmo_que_jogar_de_novo() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("in1.0", Src::Inherent(1), |e| {
            e.scale = Some(crate::effect::Scale { from: Zone::Er, over: 100.0, per: 1.0, gain: 2.0, cap: 50.0 });
        })]));
        let mut t = team(vec![who(1, &[("a0", 2), ("r0", 1)])]);
        let run = Run::new(&dex, None, &t);
        for (key, v) in [("10007%", 11.6), ("8%", 10.5), ("11%", 12.4), ("23%", 30.0), ("19%", 11.6), ("22%", 30.0)] {
            let quick = run.total_with(0, &[Delta::of_key(key, v).unwrap()]);
            t.members[0].echoes = vec![EchoPick { subs: vec![(key.into(), v)], ..Default::default() }];
            assert!((quick - Run::new(&dex, None, &t).total()).abs() < 1e-6, "{key}");
            // E tirar volta ao começo.
            let with = Run::new(&dex, None, &t);
            let i = with.pieces.iter().position(|p| p.key.as_deref() == Some(key) && matches!(p.src, Src::Echo(_))).unwrap();
            assert!((with.without(i) - run.total()).abs() < 1e-6, "sem {key}");
        }
    }

    #[test]
    fn ajuste_da_pessoa_manda() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("in1.0", Src::Inherent(1), |e| {
            e.on = Trigger::MANUAL;
            e.max = 3;
        })]));
        let mut t = team(vec![who(1, &[("e0", 1)])]);
        let total = |t: &Team| Run::new(&dex, None, t).total();
        assert!((total(&t) - plain(100.0, 0.0)).abs() < 1e-6);
        t.tweaks.insert("1:in1.0".into(), Tweak { on: Some(true), ..Default::default() });
        assert!((total(&t) - plain(100.0, 1.5)).abs() < 1e-6);
        t.tweaks.insert("1:in1.0".into(), Tweak { on: Some(true), n: Some(1), v: Some(20.0) });
        assert!((total(&t) - plain(100.0, 0.2)).abs() < 1e-6);
        t.tweaks.insert("1:base.9%".into(), Tweak { on: Some(false), ..Default::default() });
        assert!(total(&t) < plain(100.0, 0.2));
    }

    #[test]
    fn numero_visto_no_jogo_acha_o_bonus_que_falta() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("in1.0", Src::Inherent(1), |e| {
            e.on = Trigger::MANUAL;
            e.max = 2;
        })]));
        let mut t = team(vec![who(1, &[("e0", 1)])]);
        let run = Run::new(&dex, None, &t);
        let s = &run.shots[0];
        let i = run.pieces.iter().position(|p| p.id == "1:in1.0").unwrap() as u16;
        assert_eq!(run.idle(s), [i]);
        // Ligada na mão, a volta dá os mesmos acertos que a tentativa previu.
        let guess = run.terms_if(s, i, true);
        t.tweaks.insert("1:in1.0".into(), Tweak { on: Some(true), ..Default::default() });
        let on = Run::new(&dex, None, &t);
        assert_eq!(guess, on.terms(&on.shots[0]));
        assert!(on.idle(&on.shots[0]).is_empty());
        // E tirar a peça volta ao número de antes.
        assert_eq!(on.terms_if(&on.shots[0], i, false), run.terms(s));
        assert_eq!(on.still(0, "e0").len(), 1);
    }

    #[test]
    fn mesmo_eco_conta_uma_vez_na_sonata() {
        let e = |echo, sonata| EchoPick { echo, sonata: Some(sonata), ..Default::default() };
        assert_eq!(sonata_pieces(&[e(Some(1), 7), e(Some(1), 7), e(None, 7), e(None, 7), e(Some(2), 8)]), [(7, 3), (8, 1)]);
    }

    #[test]
    fn bonus_do_modo_e_do_estado_do_time() {
        let mut dex = Dex::default();
        let mode = |name: &str, status| crate::kit::Mode { name: name.into(), status };
        let mut k = (*kit(1, vec![
            buff("in1.0", Src::Inherent(1), |e| e.mode = Some(1)),
            // "Quando alguém do time aplica Erosão": vale se existe quem aplique.
            buff("in2.0", Src::Inherent(2), |e| {
                e.on = Trigger::MANUAL;
                e.needs = Status::EROSION;
            }),
        ])).clone();
        k.modes = vec![mode("Um", Status::UNISON), mode("Dois", Status::FLARE)];
        dex.kits.insert(1, Arc::new(k));
        let mut other = (*kit(2, vec![])).clone();
        other.applies = Status::EROSION;
        dex.kits.insert(2, Arc::new(other));
        let hit = |mode, mates: Vec<Member>| {
            let mut m = who(1, &[("e0", 1)]);
            m.mode = Some(mode);
            let run = Run::new(&dex, None, &team(std::iter::once(m).chain(mates).collect()));
            run.dealt()[0]
        };
        assert!((hit(0, vec![]) - plain(100.0, 0.0)).abs() < 1e-6);
        assert!((hit(1, vec![]) - plain(100.0, 0.5)).abs() < 1e-6);
        assert!((hit(0, vec![who(2, &[])]) - plain(100.0, 0.5)).abs() < 1e-6);
    }

    #[test]
    fn volta_a_campo_com_intro() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![]));
        dex.kits.insert(2, kit(2, vec![buff("outro.0", Src::Outro, |e| e.who = Who::Next)]));
        // A colega passa por campo no meio, sem gastar outra Outro: o que era só da primeira entrada acaba.
        let run = Run::new(&dex, None, &team(vec![who(2, &[("e0", 1)]), who(1, &[("intro0", 1), ("e0", 1), (SWAP, 1), ("intro0", 1), ("e0", 1)])]));
        let mine: Vec<&str> = run.steps.iter().filter(|s| s.owner == 1 && !s.shots.is_empty()).map(|s| s.key.as_str()).collect();
        assert_eq!(mine, ["intro0", "e0", "intro0", "e0"]);
        assert!((run.dealt()[1] - 2.0 * plain(100.0, 0.5) - 2.0 * plain(100.0, 0.0)).abs() < 1e-6, "{}", run.dealt()[1]);
    }

    /// O efeito negativo entra como passo e só cresce com o que fala dele.
    #[test]
    fn efeito_negativo_na_sequencia() {
        let mut dex = Dex::default();
        dex.kits.insert(1, kit(1, vec![buff("in1.0", Src::Inherent(1), |_| {}), buff("in2.0", Src::Inherent(2), |e| {
            e.zone = Zone::Amp;
            e.kinds = Kinds::NEGATIVE;
            e.element = Some(4);
        })]));
        let run = Run::new(&dex, None, &team(vec![who(1, &[("neg4.3", 2), ("neg5.1", 1)])]));
        let def = crate::formula::defense(90, 90, 0, 0);
        let want = 2.0 * (crate::negative::base(4, 3, 90) * 1.5 * def).ceil() + (crate::negative::base(5, 1, 90) * def).ceil();
        assert!((run.total() - want).abs() < 2.0, "{} {want}", run.total());
        assert!((run.total_with(0, &[Delta { zone: Zone::Crit, element: None, kinds: Kinds::default(), units: 5000 }]) - run.total()).abs() < 1e-6);
    }
}
