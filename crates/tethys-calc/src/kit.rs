//! O que cada personagem, arma, eco e sonata traz para a conta, tirado das fichas uma vez só.

use crate::effect::{self, read, Effect, Kinds, Status, Trigger, Who};
use crate::formula::{Stat, Zone};
use crate::{routes, rules};
use crate::text::{clean, fold, num, re, sentences};
use std::collections::HashMap;
use tethys_sync::model::{ComboAct, ComboStep, EchoDetail, Library, ResonatorDetail, Skill, Sonata, WeaponDetail};

/// Habilidade a que um golpe pertence. É ela que tem nível.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Basic,
    Skill,
    Forte,
    Liberation,
    Intro,
    Outro,
    Tune,
    Inherent,
    Echo,
    /// Dano próprio de um efeito negativo: não é golpe de ninguém (ver [`crate::negative`]).
    Negative,
}

impl Group {
    /// As cinco que sobem de nível, na ordem da ficha do jogo.
    pub const LEVELED: [Group; 5] = [Group::Basic, Group::Skill, Group::Forte, Group::Liberation, Group::Intro];

    pub(crate) fn of(kind: &str) -> Option<Group> {
        Some(match kind {
            "ATQ Normal" => Group::Basic,
            "Habilidade de Ressonância" => Group::Skill,
            "Circuito Ressonante" => Group::Forte,
            "Liberação de Ressonância" => Group::Liberation,
            "Habilidade Intro" => Group::Intro,
            "Habilidade Outro" => Group::Outro,
            "Ruptura de Sintonia" => Group::Tune,
            "Habilidade Inerente" => Group::Inherent,
            _ => return None,
        })
    }
    /// O nome da habilidade na tabela de danos e nos guias.
    pub fn en(self) -> &'static str {
        match self {
            Group::Basic => "Normal Attack",
            Group::Skill => "Resonance Skill",
            Group::Forte => "Forte Circuit",
            Group::Liberation => "Resonance Liberation",
            Group::Intro => "Intro Skill",
            Group::Outro => "Outro Skill",
            Group::Tune => "Tune Break",
            Group::Inherent => "Inherent Skill",
            Group::Echo => "Echo Skill",
            Group::Negative => "Negative Effect",
        }
    }
    pub(crate) fn code(self) -> &'static str {
        match self {
            Group::Basic => "a",
            Group::Skill => "e",
            Group::Forte => "h",
            Group::Liberation => "r",
            Group::Intro => "intro",
            Group::Outro => "outro",
            Group::Tune => "sint",
            Group::Inherent => "iner",
            Group::Echo => "eco",
            Group::Negative => "neg",
        }
    }
    /// Que tipo de dano a habilidade costuma dar, quando a tabela não diz.
    fn kind(self) -> Kinds {
        match self {
            Group::Basic => Kinds::BASIC,
            Group::Skill | Group::Forte | Group::Inherent => Kinds::SKILL,
            Group::Liberation => Kinds::LIBERATION,
            Group::Intro => Kinds::INTRO,
            Group::Outro => Kinds::OUTRO,
            Group::Tune => Kinds::TUNE,
            Group::Echo => Kinds::ECHO,
            Group::Negative => Kinds::NEGATIVE,
        }
    }
    pub fn trigger(self) -> Trigger {
        match self {
            Group::Skill => Trigger::SKILL,
            Group::Liberation => Trigger::LIBERATION,
            Group::Intro => Trigger::INTRO,
            Group::Echo => Trigger::ECHO,
            _ => Trigger::ALWAYS,
        }
    }
}

/// Um pedaço de golpe: `n` acertos iguais.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Taxa por nível em décimos de milésimo.
    pub rates: Vec<u32>,
    pub n: u32,
    pub flat: f64,
    pub element: u32,
    pub stat: Stat,
    pub kinds: Kinds,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    /// Nome estável: habilidade e posição na ficha ("a0", "r1", "eco").
    pub key: String,
    pub name: String,
    pub group: Group,
    pub hits: Vec<Hit>,
    /// O tipo do pedaço que mais pesa.
    pub kinds: Kinds,
    /// A tabela do jogo confirma o tipo de todos os pedaços.
    pub sure: bool,
    /// Golpe da forma que a Liberação abre ("Lança Qingloong: Fase 2"): sai dos botões de sempre,
    /// então não é usar a Liberação de novo.
    pub form: bool,
}

impl Move {
    /// O que usar este golpe liga.
    pub fn triggers(&self) -> Trigger {
        let mut t = if self.form { Trigger::ALWAYS } else { self.group.trigger() };
        if self.form && self.kinds.has(Kinds::SKILL) {
            t = Trigger::SKILL;
        }
        for h in &self.hits {
            for (k, x) in [(Kinds::BASIC, Trigger::BASIC), (Kinds::HEAVY, Trigger::HEAVY), (Kinds::ECHO, Trigger::ECHO)] {
                if h.kinds.has(k) {
                    t = t.with(x);
                }
            }
            // O golpe do Circuito vale pela ação que o jogo diz que ele é.
            if self.group == Group::Forte {
                for (k, x) in [(Kinds::SKILL, Trigger::SKILL), (Kinds::LIBERATION, Trigger::LIBERATION)] {
                    if h.kinds.has(k) {
                        t = t.with(x);
                    }
                }
            }
        }
        t
    }

    pub fn rate(&self, level: usize) -> u32 {
        self.hits.iter().map(|h| h.at(level) * h.n).sum()
    }
}

impl Hit {
    pub fn at(&self, level: usize) -> u32 {
        self.rates.get(level.max(1) - 1).or(self.rates.last()).copied().unwrap_or(0)
    }
}

/// Um atributo que sobe com o nível (personagem ou arma).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Curve(pub Vec<(u32, f64)>);

impl Curve {
    pub fn at(&self, level: u32) -> f64 {
        self.0.iter().rev().find(|(l, _)| *l <= level).or(self.0.first()).map_or(0.0, |x| x.1)
    }
    pub fn max_level(&self) -> u32 {
        self.0.last().map_or(90, |x| x.0)
    }
}

/// De onde um bônus vem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Src {
    /// O que todo personagem tem (5% de crítico, 100% de Regen.).
    Base,
    /// Nós de atributo da árvore de habilidades.
    Nodes,
    Inherent(u8),
    Skill(Group),
    Outro,
    Chain(u8),
    Weapon,
    /// Atributos do eco do encaixe.
    Echo(u8),
    /// O bônus de quem usa o eco no encaixe principal.
    EchoSkill,
    Sonata(u32),
    /// Posto à mão.
    Extra(u32),
}

/// Um bônus de personagem, com o endereço dele.
#[derive(Clone, Debug, PartialEq)]
pub struct Buff {
    pub id: String,
    pub src: Src,
    pub label: String,
    pub effect: Effect,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Kit {
    pub id: u32,
    pub name: String,
    pub element: u32,
    pub weapon_type: u32,
    pub hp: Curve,
    pub atk: Curve,
    pub def: Curve,
    /// Porcentagens de partida e dos nós: (chave do jogo, valor).
    pub base: Vec<(String, f64)>,
    pub nodes: Vec<(String, f64)>,
    pub moves: Vec<Move>,
    pub buffs: Vec<Buff>,
    /// Habilidades que curam (ligam os bônus de "ao curar").
    pub heals: Vec<Group>,
    /// Os modos de quem tem mais de um ("Modo Ressonante: …"), na ordem em que a ficha os cita.
    pub modes: Vec<Mode>,
    /// Estados que os golpes dela aplicam, fora os que são de um modo só.
    pub applies: Status,
    /// Golpes que só saem se gente do time aplica um estado: (golpe, estado, quantas pessoas).
    pub gates: Vec<(String, Status, u32)>,
    /// Golpes que infligem Estouro Térmico e quantos acúmulos põem, para a Aemeath.
    pub inflicts: Vec<(String, u32)>,
    /// As rotações dela, já em golpes desta ficha. Vazio: vale a do guia.
    pub plans: Vec<Plan>,
}

/// Um modo de combate que a pessoa escolhe antes da luta.
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub name: String,
    pub status: Status,
}

/// Uma rotação com nome.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub name: String,
    pub mode: Option<u8>,
    /// Feita para quem carrega o dano (`Some(true)`) ou para quem prepara (`Some(false)`).
    pub lead: Option<bool>,
    /// Feita para jogar com esta colega, enquanto ela aplica este estado.
    pub with: Option<(u32, Status)>,
    pub route: Route,
}

/// A sequência de alguém: (golpe da ficha, "eco" ou [`SWAP`], vezes).
pub type Route = Vec<(String, u32)>;

/// Sai de campo aqui e volta mais tarde na mesma rotação.
pub const SWAP: &str = "troca";

/// Chave do Bônus de Ruptura de Sintonia de partida, que a ficha do jogo não mostra na tela.
pub const TUNE_BOOST: &str = "ruptura";

/// A Ruptura de Sintonia que qualquer pessoa solta quando a Dissonância do alvo enche.
pub const TUNE_BREAK: &str = "ruptura";

/// O golpe de [`TUNE_BREAK`]: quatro acertos de 100% e um de 1200%, iguais para todo mundo. Fonte: The
/// Wuwa Calculator (Modulation), que bate com os 62.688 que a planilha da comunidade soma por time.
pub fn tune_break(element: u32) -> Move {
    let hit = |rate, n| Hit { rates: vec![rate], n, flat: 0.0, element, stat: Stat::Tune, kinds: Kinds::TUNE };
    Move { key: TUNE_BREAK.into(), name: "Ruptura de Sintonia".into(), group: Group::Tune, hits: vec![hit(10_000, 4), hit(120_000, 1)], kinds: Kinds::TUNE, sure: true, form: false }
}

/// Chave do atributo (`"10007%"`, `"8%"`) pelo nome que a ficha mostra.
pub fn stat_key(name: &str, pct: bool) -> Option<String> {
    let n = fold(name.trim().trim_end_matches('+').trim());
    let k = match n.as_str() {
        "taxa crit" => "8%",
        "dano crit" => "9%",
        "regen. de energia" | "regeneracao de energia" => "11%",
        "bonus de cura" => "35%",
        "atq" => return Some(if pct { "10007%" } else { "10007" }.into()),
        "hp" => return Some(if pct { "10002%" } else { "10002" }.into()),
        "def" => return Some(if pct { "10010%" } else { "10010" }.into()),
        _ => return n.strip_prefix("bonus de ").and_then(effect::element_in).map(|e| format!("{}%", e + 21)),
    };
    Some(k.into())
}

/// Em que parcela entra um atributo de eco, arma ou nó.
pub fn zone_of_key(key: &str) -> Option<(Zone, Option<u32>, Kinds)> {
    let any = Kinds::default();
    Some(match key {
        "10007%" => (Zone::Atk, None, any),
        "10007" => (Zone::AtkFlat, None, any),
        "10002%" => (Zone::Hp, None, any),
        "10002" => (Zone::HpFlat, None, any),
        "10010%" => (Zone::Def, None, any),
        "10010" => (Zone::DefFlat, None, any),
        "8%" => (Zone::Crit, None, any),
        "9%" => (Zone::CritDmg, None, any),
        "11%" => (Zone::Er, None, any),
        "35%" => (Zone::Heal, None, any),
        TUNE_BOOST => (Zone::Boost, None, any),
        "14%" => (Zone::Bonus, None, Kinds::SKILL),
        "17%" => (Zone::Bonus, None, Kinds::BASIC),
        "18%" => (Zone::Bonus, None, Kinds::HEAVY),
        "19%" => (Zone::Bonus, None, Kinds::LIBERATION),
        _ => {
            let p: u32 = key.strip_suffix('%')?.parse().ok()?;
            (22..=27).contains(&p).then(|| (Zone::Bonus, Some(p - 21), any))?
        }
    })
}

fn first_number(s: &str) -> Option<f64> {
    re!(r"\d+(?:[.,]\d+)?").find(s).map(|m| num(m.as_str()))
}

fn curve(s: &tethys_sync::model::Stat) -> Curve {
    Curve(s.levels.iter().map(|p| (p.level, p.value)).collect())
}

/// `"24.44%*2+10%"` → [(2444, 2, 0), (1000, 1, 0)]; `"48%+96"` → [(4800, 1, 96)].
pub(crate) fn terms(s: &str) -> Vec<(u32, u32, f64)> {
    re!(r"(\d+(?:\.\d+)?)%(?:\s*\*\s*(\d+))?(?:\s*\+\s*(\d+)(?:$|[^\d.%]))?")
        .captures_iter(s)
        .map(|c| {
            let g = |i: usize| c.get(i).map(|m| m.as_str());
            ((num(g(1).unwrap_or("0")) * 100.0).round() as u32, g(2).and_then(|x| x.parse().ok()).unwrap_or(1), g(3).map_or(0.0, num))
        })
        .collect()
}

/// O tipo que o próprio nome da linha diz, para o golpe que não está na tabela.
fn kind_by_name(n: &str) -> Option<Kinds> {
    [("pesado", Kinds::HEAVY), ("basico", Kinds::BASIC), ("ruptura de sintonia", Kinds::TUNE)].into_iter().find(|(w, _)| n.contains(w)).map(|x| x.1)
}

/// Uma linha da ficha que é dano, e não duração, custo ou cura.
fn is_damage(name: &str) -> bool {
    !re!(r"\b(cura|escudo|recupera\w*|restaura\w*|regen|reducao|taxa|bonus|aumento|amplifica\w*|velocidade|ignora|def|res|custo|duracao|recarga|multiplicador adicional|hp)\b").is_match(name)
        && re!(r"dano|fase|estagio|atq|ataque|golpe").is_match(name)
}

/// O número da fase no nome de um golpe ("Fase 2").
fn stage_of(name: &str) -> Option<usize> {
    re!(r"(?:fase|estagio) (\d)").captures(&fold(name)).and_then(|c| c.get(1).and_then(|x| x.as_str().parse().ok()))
}

fn moves_of(d: &ResonatorDetail, element: u32) -> Vec<Move> {
    let mut out: Vec<Move> = vec![];
    for s in &d.skills {
        let Some(g) = Group::of(&s.kind) else { continue };
        for a in &s.attributes {
            let n = fold(&a.name);
            let levels: Vec<Vec<_>> = a.values.iter().map(|v| terms(v)).collect();
            let Some(first) = levels.first().filter(|l| !l.is_empty()) else { continue };
            if !is_damage(&n) || levels.iter().any(|l| l.len() != first.len()) {
                continue;
            }
            let at = 9.min(levels.len() - 1);
            let mut sure = true;
            let hits: Vec<Hit> = (0..first.len())
                .map(|k| {
                    let rates: Vec<u32> = levels.iter().map(|l| l[k].0).collect();
                    // A mesma habilidade e a mesma taxa em todos os níveis; sem isso, no nível 10.
                    let mine = || d.damage.iter().filter(|r| r.skill == g.en() && !r.rate.is_empty());
                    let row = mine().find(|r| r.rate.len() >= rates.len() && r.rate[..rates.len()] == rates[..]).or_else(|| mine().find(|r| r.rate.get(at) == Some(&rates[at])));
                    sure &= row.is_some();
                    let mut kinds = row.map_or_else(|| kind_by_name(&n).unwrap_or(g.kind()), |r| Kinds::from_game(r.kind));
                    if kinds == Kinds::OTHER {
                        kinds = g.kind();
                    }
                    if n.contains("coordenad") {
                        kinds = kinds.with(Kinds::COORD);
                    }
                    Hit {
                        rates,
                        n: levels[at][k].1,
                        flat: levels[at][k].2,
                        element: row.map(|r| r.element).filter(|e| *e != 0).unwrap_or(element),
                        stat: row.map_or(Stat::Atk, |r| match r.stat.as_str() {
                            "HP" => Stat::Hp,
                            "DEF" => Stat::Def,
                            _ if kinds.has(Kinds::STEADY) => Stat::Steady,
                            _ if kinds.has(Kinds::TUNE.with(Kinds::HACK)) => Stat::Tune,
                            _ => Stat::Atk,
                        }),
                        kinds,
                    }
                })
                .collect();
            let main = hits.iter().max_by_key(|h| h.at(at + 1) * h.n).map(|h| h.kinds).unwrap_or(g.kind());
            let short = re!(r"^[Dd]ano (de |do |da |dos |das )?").replace(a.name.trim(), "").trim().to_string();
            let mut name = if matches!(fold(&short).as_str(), "" | "dano" | "habilidade") { s.name.clone() } else { short };
            if let Some(c) = name.chars().next() {
                name = c.to_uppercase().chain(name.chars().skip(1)).collect();
            }
            let i = out.iter().filter(|m| m.group == g).count();
            out.push(Move { key: format!("{}{i}", g.code()), name, group: g, hits, kinds: main, sure, form: false });
        }
    }
    // A Liberação que troca os básicos por outros golpes numera as fases deles: da primeira em
    // diante, tudo naquela habilidade é da forma.
    if out.iter().any(|m| m.group == Group::Liberation && stage_of(&m.name) == Some(2)) {
        let from = out.iter().position(|m| m.group == Group::Liberation && stage_of(&m.name).is_some());
        for m in out.iter_mut().skip(from.unwrap_or(usize::MAX)).filter(|m| m.group == Group::Liberation) {
            m.form = true;
        }
    }
    // Habilidade que não causa dano ao ser usada (cura, campo, troca de forma) ainda liga bônus.
    for (g, kinds) in [(Group::Skill, Kinds::SKILL), (Group::Liberation, Kinds::LIBERATION)] {
        if !out.iter().any(|m| m.group == g && !m.form) {
            if let Some(s) = d.skills.iter().find(|s| Group::of(&s.kind) == Some(g)) {
                out.push(Move { key: format!("{}u", g.code()), name: s.name.clone(), group: g, hits: vec![], kinds, sure: true, form: false });
            }
        }
    }
    // O golpe de quem sai está no texto, e não numa tabela de níveis.
    if let Some((s, h)) = d.skills.iter().filter(|s| Group::of(&s.kind) == Some(Group::Outro)).find_map(|s| Some((s, outro_hit(s, element)?))) {
        if !out.iter().any(|m| m.group == Group::Outro) {
            out.push(Move { key: "outro0".into(), name: s.name.clone(), group: Group::Outro, hits: vec![h], kinds: Kinds::OUTRO, sure: true, form: false });
        }
    }
    out
}

fn outro_hit(s: &Skill, element: u32) -> Option<Hit> {
    let t = fold(&clean(&s.description));
    // Quem ainda não tem tradução traz "equal to 300% of X's ATK".
    let c = re!(r"(\d+(?:[.,]\d+)?)% do (?:seu )?(atq|hp|def)\b").captures(&t).or_else(|| re!(r"(\d+(?:\.\d+)?)% of [^.]*'s (atk|hp|def)\b").captures(&t))?;
    let (all, v, st) = (c.get(0)?, c.get(1)?, c.get(2)?);
    let before = &t[..all.start()];
    let near = &before[before.char_indices().rev().nth(59).map_or(0, |x| x.0)..];
    if !(before.contains("dano") || before.contains("dealing")) || near.contains("cura") {
        return None;
    }
    let stat = match st.as_str() {
        "hp" => Stat::Hp,
        "def" => Stat::Def,
        _ => Stat::Atk,
    };
    Some(Hit { rates: vec![(num(v.as_str()) * 100.0).round() as u32], n: 1, flat: 0.0, element: effect::element_in(before).unwrap_or(element), stat, kinds: Kinds::OUTRO })
}

/// O nome próprio de um golpe, sem as palavras que todos têm.
fn core_name(n: &str) -> String {
    let n = re!(r"\b(atq|ataque|basico|pesado|aereo|contra|evasivo|habilidade|liberacao|circuito|ressonancia|ressonante|intro|outro|fase|estagio|dano|de|do|da|normal|aprimorado|\d+)\b|[-–:,()]").replace_all(&fold(n), " ").to_string();
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A frase fala de uma situação que a rotação não mostra.
fn situational(t: &str) -> bool {
    re!(r"por \d+ ?s|segundos|alvo|estado|Modo|cumula|[Cc]ada |pr[oó]ximo|atingid|Resposta|herdado|reduzid|Concede|O efeito de|Predição|disparos|Dimens|causado por|Com \d").is_match(t)
        || re!(r"(Resson[âa]ncia|B[áa]sico|Pesado|Intro|Ressonante|Outro|A[ée]reo):? [A-ZÉÓÚ]").is_match(t)
}

/// Como os textos chamam cada modo, e o nome na tela.
const MODES: [(&str, &str, Status); 9] = [
    ("unissono", "Uníssono", Status::UNISON),
    ("clarao voltaico", "Clarão Voltaico", Status::FLARE),
    ("estouro termico", "Estouro Térmico", Status::BURST),
    ("rompimento de sintonia", "Rompimento de Sintonia", Status::RUPTURE),
    ("tensao de sintonia", "Tensão de Sintonia", Status::STRAIN),
    ("constancia de sintonia", "Constância de Sintonia", Status::STEADY),
    ("esfoladura criogenica", "Esfoladura Criogênica", Status::CHAFE),
    ("estridencia fotonica", "Estridência Fotônica", Status::FRAZZLE),
    ("eco", "Eco", Status(0)),
];

/// O modo que a frase cita ("No Modo Ressonante: Uníssono, …").
fn mode_in(t: &str) -> Option<String> {
    let c = re!(r"modo (?:ressonante|de ressonancia)\s*[:–-]?\s*(?:[:–-]\s*)?([a-z]+(?: de [a-z]+| [a-z]+)?)").captures(t)?;
    let w = c.get(1)?.as_str();
    MODES.iter().find(|m| w.starts_with(m.0)).map(|m| fold(m.1))
}

fn modes_of(d: &ResonatorDetail) -> Vec<Mode> {
    let mut out: Vec<(usize, Mode)> = vec![];
    for s in &d.skills {
        for l in clean(&s.description).lines() {
            if let Some(i) = mode_in(&fold(l)).and_then(|w| MODES.iter().position(|m| fold(m.1) == w)) {
                if !out.iter().any(|x| x.0 == i) {
                    out.push((i, Mode { name: MODES[i].1.into(), status: MODES[i].2 }));
                }
            }
        }
    }
    let mut out: Vec<Mode> = out.into_iter().map(|x| x.1).collect();
    out.extend(rules::modes(d.id));
    if out.len() > 1 { out } else { vec![] }
}

/// Os estados que as habilidades dela aplicam no alvo (ou, no Uníssono e no escudo, em quem usa).
fn applies_of(d: &ResonatorDetail) -> Status {
    let mut out = Status::default();
    for s in &d.skills {
        for l in effect::sentences_of(&s.description) {
            let f = fold(&l);
            if re!(r"^(quando|se|apos|contra)[^,]*(da equipe|proximos)[^,]*(aplic|inflig)").is_match(&f) {
                continue;
            }
            for (w, st) in effect::STATUS.iter().filter(|x| !matches!(x.1, Status::NEGATIVE | Status::TUNE)) {
                if regex_lite::Regex::new(&format!(r"(aplic\w*|inflig\w*|infli\w*|concede\w*|ganha\w*|obtem)\b[^.%]{{0,70}}{w}")).is_ok_and(|r| r.is_match(&f)) {
                    out = out.with(*st);
                }
            }
            if re!(r"(ganha|obtem|concede|gera|recebe\w*|fornece\w*) [^.]{0,30}escudo").is_match(&f) {
                out = out.with(Status::SHIELD);
            }
            if f.contains("hack: oscilacao") && re!(r"aplic|inflig").is_match(&f) {
                out = out.with(Status::HACK);
            }
        }
    }
    out
}

/// Os bônus de uma habilidade ou elo, com o endereço e os golpes a que se referem.
fn buffs_of(out: &mut Vec<Buff>, src: Src, code: &str, label: &str, text: &str, moves: &[Move], modes: &[Mode]) {
    let group = if let Src::Skill(g) = src { Some(g) } else { None };
    for (k, mut e) in read(text, src == Src::Outro).into_iter().enumerate() {
        // Sem a pontuação e com um espaço só, para o nome do golpe casar.
        let f = re!(r"[-–:,()\s]+").replace_all(&e.target, " ").to_string();
        let txt = fold(&e.text);
        e.mode = mode_in(&txt).and_then(|w| modes.iter().position(|m| fold(&m.name) == w)).map(|i| i as u8);
        let mut named: Vec<String> = moves
            .iter()
            .filter(|m| {
                let c = core_name(&m.name);
                // "Habilidade Intro: Forma Responsiva" não fala do ATQ Básico da mesma forma.
                let intro = |at: usize| f[..at].ends_with("habilidade intro ");
                c.len() > 3 && f.match_indices(&c).any(|(at, _)| m.group == Group::Intro || !intro(at))
            })
            .map(|m| m.key.clone())
            .collect();
        let own = re!(r"\b(desta|por esta|pela|dessa) habilidade").is_match(&txt);
        if let (true, Some(g)) = (own, group) {
            named = moves.iter().filter(|m| m.group == g).map(|m| m.key.clone()).collect();
        }
        if e.zone == Zone::Mult && named.is_empty() {
            const WORDS: [(&str, Group); 5] =
                [("liberacao de ressonancia", Group::Liberation), ("habilidade de ressonancia", Group::Skill), ("habilidade intro", Group::Intro), ("habilidade outro", Group::Outro), ("atq basico", Group::Basic)];
            let gs: Vec<Group> = WORDS.iter().filter(|(w, _)| f.contains(w)).map(|x| x.1).collect();
            named = moves.iter().filter(|m| gs.contains(&m.group)).map(|m| m.key.clone()).collect();
            if named.is_empty() {
                continue;
            }
        }
        // Quantos acúmulos ela tem, só a pessoa sabe.
        if e.max == 1 && txt.contains("cada acumulo") {
            e.on = Trigger::MANUAL;
        }
        // Quem aplica o Hack é o time, não um golpe: decide-se por `needs`.
        if e.on == Trigger::HACK {
            e.on = Trigger::MANUAL;
        }
        if named.is_empty() && e.zone == Zone::Bonus && txt.contains("causado pelo circuito ressonante") {
            e.moves = moves.iter().filter(|m| m.group == Group::Forte).map(|m| m.key.clone()).collect();
        }
        // "após lançar o ATQ Básico 5": só aquela fase.
        if let Some(n) = re!(r"lancar o atq basico (\d)\b").captures(&txt).and_then(|c| c.get(1)) {
            e.when = moves.iter().filter(|m| m.group == Group::Basic && fold(&m.name).contains(&format!("fase {}", n.as_str()))).map(|m| m.key.clone()).collect();
        }
        // O golpe citado na condição ("Após lançar X, o dano de Y aumenta") é gatilho, não alvo.
        let clause = if re!(r"^\W*(ao|apos|quando)\b").is_match(&txt) { re!(r"[-–:,()\s]+").replace_all(txt.split(',').next().unwrap_or_default(), " ").to_string() } else { String::new() };
        let is_trigger = !clause.is_empty() && moves.iter().filter(|m| named.contains(&m.key)).all(|m| clause.contains(&core_name(&m.name)));
        // "A Taxa CRIT da Liberação X aumenta", "X e Y ignoram 40% da DEF": o golpe é o alvo da frase.
        let subject = re!(r"\b(taxa|dano) crit d[ao] (liberacao|habilidade|atq|ataque)").is_match(&txt) || (e.zone == Zone::Ignore && !re!(r"^\W*(ao|apos|quando|usar|lancar|realizar)\b").is_match(&txt));
        if subject && !named.is_empty() && !own && matches!(e.zone, Zone::Crit | Zone::CritDmg | Zone::Ignore) && e.seconds.is_none() {
            e.moves = std::mem::take(&mut named);
            if !re!(r"\bse\b|enquanto|estado|contra|possui|acumulo").is_match(&txt) {
                e.on = Trigger::ALWAYS;
            }
        }
        // Nome de golpe na frase: o bônus é só dele, menos quando o golpe é o gatilho.
        if !named.is_empty() && (e.zone == Zone::Mult || own || (!is_trigger && re!(r"\bdano d[aeo]s? [^%]*aument|causado p(or|ela|elo)\b|\bo dano d").is_match(&txt))) {
            e.moves = std::mem::take(&mut named);
        }
        // "Quando Verina lança o ATQ Pesado Botões de Florestrela": o gatilho é aquele golpe.
        let cast = !named.is_empty() && e.scale.is_none() && re!(r"\b(lanc\w*|usar?|libera[rd]?a?|realiz\w*|ativ\w*|execut\w*|utiliz\w*)\b").is_match(&txt);
        if cast && !e.on.always() {
            let simple = !re!(r"\bse\b|enquanto|estado|contra|possui|acumulo|durante|consum|a cada|proxim").is_match(&txt);
            if e.on == Trigger::MANUAL && simple && matches!(src, Src::Inherent(_) | Src::Chain(_)) {
                e.on = Trigger::ALWAYS;
            }
            if !e.on.has(Trigger::MANUAL) {
                for m in moves.iter().filter(|m| named.contains(&m.key)) {
                    e.on = e.on.with(m.triggers());
                }
                // Outro gatilho dito junto, sem nome próprio ("… ou a Habilidade Intro"), vale por si.
                const LOOSE: [(&str, Group); 3] = [("habilidade intro", Group::Intro), ("habilidade de ressonancia", Group::Skill), ("liberacao de ressonancia", Group::Liberation)];
                for (w, g) in LOOSE {
                    if txt.contains(w) && !moves.iter().any(|m| m.group == g && named.contains(&m.key)) {
                        named.extend(moves.iter().filter(|m| m.group == g).map(|m| m.key.clone()));
                    }
                }
                // Sem prazo nem acúmulo, vale só para o golpe que o liga.
                if e.seconds.is_none() && e.max == 1 && e.who == Who::Me && !re!(r"\d+ ?s\b|segundos").is_match(&txt) {
                    e.moves = named;
                    e.on = Trigger::ALWAYS;
                } else {
                    e.when = named;
                }
            }
        }
        match (src, e.scale.is_some()) {
            // Bônus que cresce com atributo: vale sozinho se a frase não pede mais nada.
            (_, true) if own => e.on = Trigger::ALWAYS,
            (Src::Inherent(_) | Src::Chain(_), true) if e.who == Who::Me && !re!(r"quando o|enquanto|possui|durante|apos|contra|acumul").is_match(&txt) => e.on = Trigger::ALWAYS,
            (_, true) => {}
            // Em habilidade que se usa, o texto conta o que ela faz naquele estado: quem liga é a pessoa.
            (Src::Skill(_), _) => e.on = if own && e.on.always() { Trigger::ALWAYS } else { Trigger::MANUAL },
            (Src::Outro, _) if e.on.always() && !re!(r"Modo|Enquanto|Com \d").is_match(&e.text) => {}
            _ => {
                if e.on.always() && e.zone != Zone::Mult && e.moves.is_empty() && situational(&e.text) {
                    e.on = Trigger::MANUAL;
                }
            }
        }
        // Na Outro, "lançar a Outro" é o próprio uso; o resto da frase não muda isso.
        if src == Src::Outro && !e.on.has(Trigger::MANUAL) {
            e.on = Trigger::ALWAYS;
        }
        out.push(Buff { id: format!("{code}.{k}"), src, label: label.into(), effect: e });
    }
}

impl Kit {
    pub fn new(d: &ResonatorDetail, name: &str, element: u32, weapon_type: u32) -> Kit {
        let mut k = Kit { id: d.id, name: name.into(), element, weapon_type, ..Default::default() };
        for s in &d.stats {
            let pct = s.levels.last().is_some_and(|p| p.display.contains('%'));
            match stat_key(&s.name, pct).as_deref() {
                Some("10002") => k.hp = curve(s),
                Some("10007") => k.atk = curve(s),
                Some("10010") => k.def = curve(s),
                Some(key) => k.base.push((key.into(), curve(s).at(u32::MAX))),
                None => {}
            }
        }
        k.base.push(("11%".into(), 100.0));
        if d.tune_boost > 0 {
            k.base.push((TUNE_BOOST.into(), d.tune_boost as f64));
        }
        for n in &d.stat_nodes {
            if let (Some(key), Some(v)) = (stat_key(&n.title, true), first_number(&n.description)) {
                match k.nodes.iter_mut().find(|x| x.0 == key) {
                    Some(x) => x.1 += v,
                    None => k.nodes.push((key, v)),
                }
            }
        }
        k.moves = moves_of(d, element);
        rules::hits(d, &mut k.moves);
        k.gates = rules::gates(d.id, &k.moves);
        k.inflicts = rules::inflicts(d.id, &k.moves);
        k.modes = modes_of(d);
        k.applies = rules::applies(d.id).unwrap_or_else(|| applies_of(d));
        k.buffs.extend(rules::bane(k.applies));
        for m in &k.modes {
            k.applies = k.applies.without(m.status);
        }
        let mut inherent = 0;
        for s in &d.skills {
            let Some(g) = Group::of(&s.kind) else { continue };
            if s.attributes.iter().any(|a| re!(r"\bcura").is_match(&fold(&a.name))) {
                k.heals.push(g);
            }
            if !s.description.contains('%') {
                continue;
            }
            match g {
                Group::Inherent => {
                    inherent += 1;
                    buffs_of(&mut k.buffs, Src::Inherent(inherent), &format!("in{inherent}"), &s.name, &s.description, &k.moves, &k.modes);
                }
                Group::Outro => buffs_of(&mut k.buffs, Src::Outro, "outro", &s.name, &s.description, &k.moves, &k.modes),
                _ => buffs_of(&mut k.buffs, Src::Skill(g), &format!("hab-{}", g.code()), &s.name, &s.description, &k.moves, &k.modes),
            }
        }
        for c in d.chain.iter().filter(|c| c.description.contains('%')) {
            buffs_of(&mut k.buffs, Src::Chain(c.index as u8), &format!("c{}", c.index), &c.name, &c.description, &k.moves, &k.modes);
        }
        rules::resonator(d, &mut k.buffs, &k.moves);
        k.plans = routes::plans(d.id, &k);
        k
    }

    /// Os estados que ela aplica neste modo.
    pub fn applied(&self, mode: Option<u8>) -> Status {
        rules::spending(self.id, mode.and_then(|m| self.modes.get(m as usize)).map_or(self.applies, |m| self.applies.with(m.status)))
    }

    pub fn mv(&self, key: &str) -> Option<&Move> {
        self.moves.iter().find(|m| m.key == key)
    }

    fn group(&self, g: Group) -> impl Iterator<Item = &Move> {
        self.moves.iter().filter(move |m| m.group == g)
    }

    /// As fases do básico, na ordem. A ficha às vezes as lista fora dela.
    fn chain_of(&self, forte: bool) -> Vec<&Move> {
        let g = if forte { Group::Forte } else { Group::Basic };
        let base = |m: &Move| re!(r"(fase|estagio) \d").replace(&fold(&m.name), "").trim().to_string();
        let mine = || self.group(g).filter(|m| (m.kinds.has(Kinds::BASIC) || !forte) && !re!(r"aereo|pesado|evasivo").is_match(&fold(&m.name)));
        let mut out: Vec<&Move> = vec![];
        if let Some(first) = mine().find(|m| stage_of(&m.name) == Some(1)) {
            let family = base(first);
            out.push(first);
            while let Some(m) = mine().find(|m| stage_of(&m.name) == Some(out.len() + 1) && base(m) == family) {
                out.push(m);
            }
        }
        if out.is_empty() {
            out.extend(mine().find(|m| m.kinds.has(Kinds::BASIC)));
        }
        out
    }

    /// As fases da forma que a Liberação abre, na ordem. Vazio para quem não tem uma.
    fn form(&self) -> Vec<&Move> {
        let mut out: Vec<&Move> = vec![];
        while let Some(m) = self.moves.iter().find(|m| m.form && stage_of(&m.name) == Some(out.len() + 1)) {
            out.push(m);
        }
        out
    }

    fn heavy(&self, enhanced: bool) -> Option<&Move> {
        let is = |m: &&Move| m.kinds.has(Kinds::HEAVY);
        let forte = self.group(Group::Forte).find(is).or_else(|| self.group(Group::Forte).filter(|m| fold(&m.name).contains("pesado")).max_by_key(|m| m.rate(10)));
        let named = self.group(Group::Basic).find(|m| fold(&m.name).contains("pesado"));
        let plain = named.or_else(|| self.group(Group::Basic).find(is));
        if enhanced { forte.or(plain) } else { plain.or(forte) }
    }

    /// A sequência que um guia ensina, com os golpes desta ficha: (golpe, vezes).
    ///
    /// O guia fala em botões ("E", "básico aprimorado ×3") e a ficha em golpes. Básicos andam pelas
    /// fases; as prensas seguidas de Habilidade e Liberação andam pelas linhas delas, e a última cai
    /// na última linha; o que é aprimorado procura no Circuito Ressonante o mesmo tipo. Depois de uma
    /// Liberação que muda a forma, os básicos andam pelas fases dela. É uma aproximação, e a tela
    /// deixa trocar cada passo.
    pub fn route(&self, steps: &[ComboStep]) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = vec![];
        let push = |out: &mut Vec<(String, u32)>, key: &str, n: u32| match out.last_mut() {
            Some(l) if l.0 == key => l.1 += n,
            _ => out.push((key.into(), n)),
        };
        let presses = |a: ComboAct| steps.iter().filter(|s| s.act == a && !s.enhanced).map(|s| s.n.max(1)).sum::<u32>() as usize;
        let (mut stage, mut forte_stage) = (0usize, 0usize);
        let mut seen = HashMap::<ComboAct, usize>::new();
        // Depois da Liberação que muda a forma, os mesmos botões soltam os golpes dela.
        let form = self.form();
        let mut inside = false;
        let strongest = |g: Group, k: Kinds| {
            let l = || self.group(g).filter(move |m| m.kinds.has(k));
            let named = l().filter(|m| !re!(r"fase \d|estagio \d|basico").is_match(&fold(&m.name)));
            named.max_by_key(|m| m.rate(10)).or_else(|| l().max_by_key(|m| m.rate(10)))
        };
        for s in steps {
            let n = s.n.max(1);
            // Outro botão no meio recomeça as fases do básico.
            if s.act != ComboAct::Basic {
                (stage, forte_stage) = (0, 0);
            }
            if inside && !s.enhanced {
                let other = |k: Kinds, word: &str| self.moves.iter().find(|m| m.form && stage_of(&m.name).is_none() && (k.any() || m.kinds.has(k)) && fold(&m.name).contains(word));
                let phases = match s.act {
                    ComboAct::Basic => true,
                    ComboAct::Heavy => other(Kinds::default(), "pesado").is_none() && form[0].kinds.has(Kinds::HEAVY),
                    _ => false,
                };
                if phases {
                    // Segurar o botão passa por todas as fases.
                    for _ in 0..if s.hold { n * form.len() as u32 } else { n } {
                        push(&mut out, &form[stage % form.len()].key, 1);
                        stage += 1;
                    }
                    continue;
                }
                let own = match s.act {
                    ComboAct::Heavy => other(Kinds::default(), "pesado"),
                    ComboAct::Skill => other(Kinds::SKILL, ""),
                    _ => None,
                };
                if let Some(m) = own {
                    push(&mut out, &m.key, n);
                    continue;
                }
            }
            match s.act {
                // Segurar o básico é o pesado.
                ComboAct::Basic if s.hold => {
                    if let Some(m) = self.heavy(s.enhanced) {
                        push(&mut out, &m.key, n);
                    }
                }
                ComboAct::Basic => {
                    let forte = s.enhanced.then(|| self.chain_of(true)).filter(|c| !c.is_empty());
                    let (c, at) = match forte {
                        Some(c) => (c, &mut forte_stage),
                        None => (self.chain_of(false), &mut stage),
                    };
                    if c.is_empty() {
                        continue;
                    }
                    for _ in 0..n {
                        push(&mut out, &c[*at % c.len()].key, 1);
                        *at += 1;
                    }
                }
                ComboAct::Heavy => {
                    if let Some(m) = self.heavy(s.enhanced) {
                        push(&mut out, &m.key, n);
                    }
                }
                ComboAct::Plunge => {
                    if let Some(m) = self.moves.iter().find(|m| re!(r"aereo|mergulho").is_match(&fold(&m.name))) {
                        push(&mut out, &m.key, n);
                    }
                }
                ComboAct::Skill | ComboAct::Liberation => {
                    let (g, k) = if s.act == ComboAct::Skill { (Group::Skill, Kinds::SKILL) } else { (Group::Liberation, Kinds::LIBERATION) };
                    if s.enhanced {
                        if let Some(m) = strongest(Group::Forte, k).or_else(|| self.group(g).last()) {
                            push(&mut out, &m.key, n);
                            continue;
                        }
                    }
                    inside |= s.act == ComboAct::Liberation && !form.is_empty();
                    let l: Vec<&Move> = self.group(g).filter(|m| !m.form).collect();
                    // A Habilidade sem dano só conta quando o Circuito não tem uma que cause.
                    let l = if l.iter().all(|m| m.hits.is_empty()) && self.group(Group::Forte).any(|m| m.kinds.has(k)) && form.is_empty() { vec![] } else { l };
                    let l = if l.is_empty() { self.group(Group::Forte).filter(|m| m.kinds.has(k)).collect() } else { l };
                    if l.is_empty() {
                        continue;
                    }
                    let total = presses(s.act);
                    for _ in 0..n {
                        let i = seen.entry(s.act).or_insert(0);
                        *i += 1;
                        let at = if *i == total && total > 1 { l.len() - 1 } else { (*i - 1).min(l.len() - 1) };
                        push(&mut out, &l[at].key, 1);
                    }
                }
                ComboAct::Echo => push(&mut out, "eco", 1),
                // Intro e Outro saem da troca; pulo, esquiva e Uníssono não têm golpe próprio.
                ComboAct::Intro | ComboAct::Outro | ComboAct::Union | ComboAct::Jump | ComboAct::Dodge => {}
            }
        }
        out
    }

    /// Sem guia: habilidade, eco, liberação, uma volta de básicos e o pesado.
    pub fn plain_route(&self) -> Vec<(String, u32)> {
        let mut out = vec![];
        out.extend(self.group(Group::Skill).next().map(|m| (m.key.clone(), 1)));
        out.push(("eco".into(), 1));
        out.extend(self.group(Group::Liberation).find(|m| !m.form).map(|m| (m.key.clone(), 1)));
        let form = self.form();
        out.extend(if form.is_empty() { self.chain_of(false) } else { form }.iter().map(|m| (m.key.clone(), 1)));
        out.extend(self.heavy(true).map(|m| (m.key.clone(), 1)));
        out
    }

    /// O atributo de que ela mais escala.
    pub fn main_stat(&self) -> Stat {
        let sum = |s: Stat| self.moves.iter().flat_map(|m| &m.hits).filter(|h| h.stat == s).map(|h| (h.at(10) * h.n) as u64).sum::<u64>();
        // Empate fica com o ATQ.
        [Stat::Def, Stat::Hp, Stat::Atk].into_iter().max_by_key(|s| sum(*s)).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WeaponKit {
    pub id: u32,
    pub name: String,
    pub weapon_type: u32,
    pub atk: Curve,
    /// Atributo secundário: (chave, curva).
    pub sub: Option<(String, Curve)>,
    pub effects: Vec<Effect>,
}

impl WeaponKit {
    pub fn new(d: &WeaponDetail, name: &str, weapon_type: u32) -> WeaponKit {
        let sub = d.stats.get(1).and_then(|s| Some((stat_key(&s.name, s.levels.last()?.display.contains('%'))?, curve(s))));
        WeaponKit { id: d.id, name: name.into(), weapon_type, atk: d.stats.first().map(curve).unwrap_or_default(), sub, effects: d.passive.as_deref().map(|t| rules::weapon(d.id, t)).unwrap_or_default() }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct EchoKit {
    pub id: u32,
    pub name: String,
    pub cost: u8,
    pub hits: Vec<Hit>,
    /// Bônus de quem o usa no encaixe principal; com nomes, só para esses personagens.
    pub effects: Vec<(Effect, Vec<u32>)>,
}

impl EchoKit {
    pub fn new(lib: &Library, d: &EchoDetail, name: &str, cost: u8) -> EchoKit {
        let t = clean(d.skill.as_deref().unwrap_or_default());
        let f = fold(&t);
        EchoKit { id: d.id, name: name.into(), cost, hits: echo_hits(&f), effects: echo_effects(&named(lib), &t) }
    }
}

fn echo_hits(f: &str) -> Vec<Hit> {
    // Só o uso normal: o que vem depois de "segure" ou "se atacado" é outro golpe.
    let skip = f.char_indices().nth(120).map_or(f.len(), |x| x.0);
    let end = re!(r"\n|mantenha|pressione|segure|se atacado|quando atingid|quando atacad|apos a transformacao").find(&f[skip..]).map_or(f.len(), |m| skip + m.start());
    let cut = if f[..end].contains('%') { &f[..end] } else { f };
    let mut out: Vec<Hit> = vec![];
    let mut element = 0;
    for c in re!(r"(\d+(?:[.,]\d+)?)%(?:\s?\+\s?(\d+))?\s*(?:de |do )(?:seu )?(dano|atq|def|hp)").captures_iter(cut) {
        let (Some(all), Some(v), Some(w)) = (c.get(0), c.get(1), c.get(3)) else { continue };
        let from = f[..all.start()].char_indices().rev().nth(69).map_or(0, |x| x.0);
        let before = &f[from..all.start()];
        let after = &f[all.end()..];
        let after = &after[..after.char_indices().nth(45).map_or(after.len(), |x| x.0)];
        if re!(r"(escudo|cura|bonus|aument\w+|concede|ganha|recupera)[^.]*$").is_match(before) {
            continue;
        }
        let n = [re!(r"(\d+) (?:instancias|golpes|vezes|ataques)[^.]{0,40}$").captures(before), re!(r"^[^.,]*?(\d+) vezes").captures(after), re!(r"(\d+) vezes[^.]*$").captures(before)]
            .into_iter()
            .flatten()
            .next()
            .and_then(|c| c.get(1).and_then(|m| m.as_str().parse::<u32>().ok()))
            .unwrap_or(1)
            .clamp(1, 40);
        if element == 0 {
            element = effect::element_in(&format!("{before}{}{after}", all.as_str())).unwrap_or(0);
        }
        out.push(Hit {
            rates: vec![(num(v.as_str()) * 100.0).round() as u32],
            n,
            flat: c.get(2).map_or(0.0, |m| num(m.as_str())),
            element,
            stat: match w.as_str() {
                "def" => Stat::Def,
                "hp" => Stat::Hp,
                _ => Stat::Atk,
            },
            kinds: Kinds::ECHO,
        });
        if out.len() == 4 {
            break;
        }
    }
    for h in &mut out {
        h.element = element;
    }
    out
}

/// O nome de cada pessoa como aparece nas frases, sem o elemento do Rover.
fn named(lib: &Library) -> Vec<(u32, String)> {
    lib.resonators.iter().map(|r| (r.id, r.name.get("pt").or_else(|| r.name.values().next()).map(|n| fold(n.split(':').next().unwrap_or(n))).unwrap_or_default())).collect()
}

fn echo_effects(names: &[(u32, String)], t: &str) -> Vec<(Effect, Vec<u32>)> {
    let mut out = vec![];
    let mut main = false;
    for s in sentences(t) {
        let f = fold(&s);
        // A frase seguinte pode ser a segunda metade do bônus: "Quando Cartethyia equipa este eco, ganha
        // mais 10%", "Após aplicar Clarão Voltaico, aumenta em mais 10%".
        let more = main && re!(r"^(quando o ressonante.* equipam? est|apos aplicar )").is_match(&f);
        main = re!(r"espaco principal|slot principal|primeiro espaco").is_match(&f);
        if !main && !more {
            continue;
        }
        let words = f.split(|c: char| !c.is_alphanumeric()).collect::<Vec<_>>().join(" ");
        let mut only: Vec<u32> = names.iter().filter(|(_, n)| n.len() > 2 && words.contains(n)).map(|x| x.0).collect();
        // "Ressonante: aéreo" é o Rover Pneumático, nas duas formas.
        if f.contains("ressonante: aereo") {
            only.extend([1406, 1408]);
        }
        for (i, mut e) in read(&s.replace("% a mais de ", "% de "), false).into_iter().enumerate() {
            e.who = Who::Me;
            // A metade que pede um estado: só para quem o aplica.
            let asks = effect::status_in(&f);
            if !asks.any() && (more || (i > 0 && f.contains("adicionalmente"))) {
                (e.on, e.needs, e.own) = (Trigger::MANUAL, asks, true);
                out.push((e, only.clone()));
                continue;
            }
            // "Quando esta Habilidade de Eco está equipada no espaço principal" é a própria condição.
            let worn = re!(r"quando est[ae] [^,]*(equipad|espaco principal|slot principal)").is_match(&f);
            if worn {
                e.needs = Status::default();
            }
            if worn || more || !only.is_empty() || (e.on == Trigger::MANUAL && !re!(r"quando|ao |apos").is_match(&f)) {
                e.on = Trigger::ALWAYS;
            }
            if e.on == Trigger::HACK {
                e.on = Trigger::MANUAL;
            }
            out.push((e, only.clone()));
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SonataKit {
    pub id: u32,
    pub name: String,
    /// (peças que pede, bônus).
    pub effects: Vec<(u32, Effect)>,
}

impl SonataKit {
    pub fn new(s: &Sonata, name: &str) -> SonataKit {
        let effects = s
            .effects
            .iter()
            .flat_map(|x| {
                let p = x.pieces.unwrap_or(1);
                rules::sonata(s.id, p, &x.text).into_iter().map(move |mut e| {
                    if e.on == Trigger::HACK || (e.on.always() && e.seconds.is_some()) {
                        e.on = Trigger::MANUAL;
                    }
                    (p, e)
                })
            })
            .collect();
        SonataKit { id: s.id, name: name.into(), effects }
    }
}

/// Tudo o que já foi lido das fichas. Cada ficha entra uma vez.
#[derive(Clone, Debug, Default)]
pub struct Dex {
    pub kits: HashMap<u32, std::sync::Arc<Kit>>,
    pub weapons: HashMap<u32, std::sync::Arc<WeaponKit>>,
    pub echoes: HashMap<u32, std::sync::Arc<EchoKit>>,
    pub sonatas: HashMap<u32, std::sync::Arc<SonataKit>>,
}

fn pt(n: &tethys_sync::model::Localized) -> &str {
    n.get("pt").or_else(|| n.get("en")).or_else(|| n.values().next()).map_or("", |s| s.as_str())
}

impl Dex {
    /// As sonatas já estão na lista; o resto entra conforme as fichas chegam.
    pub fn new(lib: &Library) -> Dex {
        Dex { sonatas: lib.sonatas.iter().map(|s| (s.id, SonataKit::new(s, pt(&s.name)).into())).collect(), ..Default::default() }
    }
    pub fn add_resonator(&mut self, lib: &Library, d: &ResonatorDetail) {
        if let (false, Some(r)) = (self.kits.contains_key(&d.id), lib.resonator(d.id)) {
            self.kits.insert(d.id, Kit::new(d, pt(&r.name), r.element_id, r.weapon_type_id).into());
        }
    }
    pub fn add_weapon(&mut self, lib: &Library, d: &WeaponDetail) {
        if let (false, Some(w)) = (self.weapons.contains_key(&d.id), lib.weapon(d.id)) {
            self.weapons.insert(d.id, WeaponKit::new(d, pt(&w.name), w.weapon_type_id).into());
        }
    }
    pub fn add_echo(&mut self, lib: &Library, d: &EchoDetail) {
        if let (false, Some(e)) = (self.echoes.contains_key(&d.id), lib.echo(d.id)) {
            let cost = e.cost.or_else(|| tethys_sync::model::cost_of_class(e.class)).unwrap_or(0);
            self.echoes.insert(d.id, EchoKit::new(lib, d, pt(&e.name), cost).into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_segunda_metade_do_eco_principal() {
        let ask = |t: &str| echo_effects(&[(1409, "cartethyia".into())], t);
        let fleur = ask("O Ressonante com este eco equipado no espaço principal ganha 10.00% de Bônus de Dano Pneumático. Quando o Ressonante: aéreo ou Cartethyia equipam este eco, ganham 10.00% a mais de Bônus de Dano Pneumático.");
        assert_eq!(fleur.len(), 2, "{fleur:?}");
        assert!(fleur[1].0.on.always() && fleur[1].1.contains(&1408));
        let suhsin = ask("Quando esta Habilidade de Eco está equipada no espaço principal, seu Bônus de Dano Voltaico aumenta em 10.00%. Após aplicar [Clarão Voltaico] a um alvo, obter Uníssono ou acionar Resposta de Uníssono, seu Bônus de Dano Voltaico aumenta em mais 10.00% por 30s.");
        assert!(suhsin[0].0.on.always() && suhsin[1].0.own && suhsin[1].0.needs == Status::FLARE.with(Status::UNISON));
    }

    #[test]
    fn taxas_do_texto() {
        assert_eq!(terms("24.44%*2+10%"), [(2444, 2, 0.0), (1000, 1, 0.0)]);
        assert_eq!(terms("48%+96"), [(4800, 1, 96.0)]);
        assert_eq!(terms("12"), []);
    }

    #[test]
    fn linhas_que_nao_sao_dano() {
        for n in ["custo de vigor", "regen. de concerto", "cura", "duracao de dano", "tempo de recarga"] {
            assert!(!is_damage(n), "{n}");
        }
        assert!(is_damage("dano de fase 1") && is_damage("atq basico: fase 2"));
    }

    /// Depois da Liberação que muda a forma, os botões do guia soltam os golpes dela.
    #[test]
    fn a_forma_da_liberacao_troca_os_basicos() {
        use tethys_sync::model::SkillAttribute;
        let row = |name: &str, v: &str| SkillAttribute { name: name.into(), values: vec![v.into(); 10] };
        let skill = |kind: &str, name: &str, attributes: Vec<SkillAttribute>| Skill { kind: kind.into(), name: name.into(), description: String::new(), icon: None, attributes, cost: vec![] };
        let d = ResonatorDetail {
            skills: vec![
                skill("ATQ Normal", "Lança", vec![row("Dano de Fase 1", "10%"), row("Dano de Fase 2", "20%")]),
                skill("Habilidade de Ressonância", "Cura", vec![row("Cura", "50%")]),
                skill("Liberação de Ressonância", "Prelúdio", vec![row("Dano de Dragão: Fase 1", "30%"), row("Dano de Dragão: Fase 2", "40%"), row("Tempo de recarga", "20")]),
            ],
            ..Default::default()
        };
        let k = Kit::new(&d, "Teste", 4, 1);
        let step = |act, hold, n| ComboStep { act, enhanced: false, hold, n };
        let keys = |s: &[ComboStep]| k.route(s).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(keys(&[step(ComboAct::Basic, false, 1), step(ComboAct::Liberation, false, 1), step(ComboAct::Basic, true, 1), step(ComboAct::Skill, false, 1), step(ComboAct::Basic, false, 1)]), ["a0", "ru", "r0", "r1", "eu", "r0"]);
        // Usar a Liberação liga o que espera por ela; bater na forma, não.
        assert!(k.mv("ru").unwrap().triggers().has(Trigger::LIBERATION) && k.mv("ru").unwrap().hits.is_empty());
        assert!(!k.mv("r0").unwrap().triggers().has(Trigger::LIBERATION));
    }

    #[test]
    fn eco_com_varios_golpes() {
        let h = echo_hits(&fold("Invoca um lobo que ataca 3 vezes, cada ataque causando 48%+96 de Dano Térmico ao alvo e aos inimigos que estiverem em volta dele no momento do ataque. Segure para causar 200% de Dano Térmico."));
        assert_eq!((h.len(), h[0].rates[0], h[0].flat, h[0].element), (1, 4800, 96.0, 2));
    }

    #[test]
    fn chaves() {
        assert_eq!(stat_key("Taxa CRIT+", true).as_deref(), Some("8%"));
        assert_eq!(stat_key("Bônus de Dano Voltaico", true).as_deref(), Some("24%"));
        assert_eq!(zone_of_key("24%"), Some((Zone::Bonus, Some(3), Kinds::default())));
        assert_eq!(zone_of_key("99%"), None);
    }
}
