//! Bônus que uma frase não deixa ler sozinha: sonatas com duas condições na mesma frase, efeitos
//! que olham um atributo de quem usa, e armas em que o texto muda de alvo no meio.
//!
//! Aqui fica só a **estrutura** (parcela, elemento, gatilho, quem recebe) e **qual número** do texto
//! é o valor. O valor continua vindo da fonte. Se o texto mudar de forma (outra quantidade de
//! números), a regra é ignorada e vale a leitura comum.

use crate::effect::{own_status, read, status_in, Effect, Kinds, Scale, Status, Trigger, Who};
use crate::formula::{Stat, Zone};
use crate::kit::{Buff, Group, Hit, Kit, Mode, Move, Src};
use crate::run::Member;
use crate::text::{clean, fold, num, re};
use tethys_sync::model::ResonatorDetail;

struct Rule {
    zone: Zone,
    /// Posição do valor entre os números do texto.
    at: usize,
    element: Option<u32>,
    kinds: Kinds,
    on: Trigger,
    /// Posição do prazo em segundos.
    secs: Option<usize>,
    /// Posição do máximo de acúmulos.
    max: Option<usize>,
    who: Who,
    /// (atributo, posição do limiar, posição do "a cada", posição do limite).
    scale: Option<(Zone, Option<usize>, Option<usize>, usize)>,
}

const fn r(zone: Zone, at: usize) -> Rule {
    Rule { zone, at, element: None, kinds: Kinds(0), on: Trigger::ALWAYS, secs: None, max: None, who: Who::Me, scale: None }
}

impl Rule {
    const fn el(mut self, e: u32) -> Self {
        self.element = Some(e);
        self
    }
    const fn kind(mut self, k: Kinds) -> Self {
        self.kinds = k;
        self
    }
    const fn on(mut self, t: Trigger) -> Self {
        self.on = t;
        self
    }
    const fn secs(mut self, i: usize) -> Self {
        self.secs = Some(i);
        self
    }
    const fn max(mut self, i: usize) -> Self {
        self.max = Some(i);
        self
    }
    const fn to(mut self, w: Who) -> Self {
        self.who = w;
        self
    }
    const fn grows(mut self, from: Zone, over: Option<usize>, per: Option<usize>, cap: usize) -> Self {
        self.scale = Some((from, over, per, cap));
        self
    }
}

const ANY_ACTION: Trigger = Trigger(Trigger::BASIC.0 | Trigger::HEAVY.0 | Trigger::SKILL.0);

/// (sonata, peças, quantos números o texto tem, regras).
fn sonata_rules(id: u32, pieces: u32) -> Option<(usize, Vec<Rule>)> {
    use Zone::*;
    let (man, team, next) = (Trigger::MANUAL, Who::Team, Who::Next);
    Some(match (id, pieces) {
        (9, 5) => (4, vec![r(Atk, 0).on(ANY_ACTION).max(2), r(Bonus, 3).kind(Kinds::OUTRO)]),
        (10, 5) => (5, vec![r(Bonus, 0).el(1).on(Trigger::SKILL).secs(1), r(Bonus, 2).kind(Kinds::SKILL).on(Trigger::LIBERATION).secs(3).max(4)]),
        // "Alcançar 250% de Regen.": liga sozinho quando a soma chega lá.
        (14, 5) => (3, vec![r(Atk, 0), r(Bonus, 2).grows(Er, Some(1), None, 2)]),
        (16, 5) => (3, vec![r(Bonus, 0).el(4).on(man).secs(2).to(team), r(Bonus, 1).el(4).on(man).secs(2)]),
        (18, 5) => (3, vec![r(Bonus, 0).el(2).on(Trigger::LIBERATION).secs(2).to(team), r(Bonus, 1).kind(Kinds::LIBERATION).on(Trigger::LIBERATION).secs(2)]),
        (21, 3) => (6, vec![r(Bonus, 0).kind(Kinds::HEAVY).on(Trigger::ECHO).secs(1), r(Bonus, 2).kind(Kinds::ECHO).on(Trigger::ECHO).secs(3).max(4).to(team)]),
        (22, 3) => (5, vec![r(Crit, 0).kind(Kinds::HEAVY).on(Trigger::ECHO).secs(1), r(Crit, 2).kind(Kinds::ECHO).on(Trigger::HEAVY).secs(3), r(Bonus, 4).el(2).on(Trigger(Trigger::HEAVY.0 | Trigger::ECHO.0))]),
        (23, 3) => (3, vec![r(Atk, 0).on(man).secs(2), r(Bonus, 1).kind(Kinds::LIBERATION).on(man).secs(2)]),
        (24, 5) => (4, vec![r(Atk, 0).on(Trigger::OUTRO).secs(3).to(next), r(Atk, 1).on(Trigger::OUTRO).secs(3).to(next).grows(Boost, None, None, 2)]),
        (25, 5) => (4, vec![r(Atk, 1).on(Trigger::HEAL).secs(2).to(team).grows(Pace, None, Some(0), 3)]),
        (26, 5) => (5, vec![r(Bonus, 0).el(5).on(Trigger::BASIC).secs(1).max(2), r(Bonus, 4).kind(Kinds::BASIC).on(Trigger::LIBERATION)]),
        (29, 5) => (3, vec![r(Crit, 0).kind(Kinds::ECHO).on(Trigger::ECHO).secs(2), r(Bonus, 1).el(4).on(Trigger::ECHO).secs(2)]),
        (31, 5) => (2, vec![r(Boost, 0).on(man).secs(1).to(team)]),
        (33, 5) => (7, vec![r(Crit, 0).on(man).secs(2), r(Bonus, 1).kind(Kinds::HEAVY).on(man).secs(2), r(Atk, 3).on(man).secs(6).to(team).grows(Er, None, Some(4), 5)]),
        (36, 5) => (3, vec![r(Crit, 0).on(man).secs(2), r(Bonus, 1).el(3).on(man).secs(2)]),
        (37, 5) => (4, vec![r(Bonus, 0).el(3).on(man).secs(1), r(Bonus, 2).el(3).on(Trigger::OUTRO).secs(3).to(next)]),
        (39, 5) => (4, vec![r(Atk, 2).on(man).secs(3).to(next)]),
        (40, 5) => (6, vec![r(Bonus, 3).on(man).secs(5).to(team).grows(Er, None, Some(2), 4)]),
        _ => return None,
    })
}

/// Os bônus de uma sonata com `pieces` peças.
pub fn sonata(id: u32, pieces: u32, text: &str) -> Vec<Effect> {
    let t = clean(text);
    let n = figures(&t);
    let Some((_, rules)) = sonata_rules(id, pieces).filter(|(count, _)| *count == n.len()) else {
        let mut v = read(text, false);
        follow(&mut v);
        needed(id, pieces, &mut v);
        return v;
    };
    let mut v: Vec<Effect> = rules
        .into_iter()
        .map(|x| {
            let mut e = Effect::new(x.zone, n[x.at], &sentence_of(&t, x.at));
            let f = fold(&e.text);
            if x.on == Trigger::MANUAL {
                e.needs = status_in(&f);
                e.own = own_status(&f);
            }
            e.element = x.element;
            e.kinds = x.kinds;
            e.on = x.on;
            e.who = x.who;
            e.seconds = x.secs.map(|i| n[i]);
            e.max = x.max.map_or(1, |i| n[i] as u32).max(1);
            if let Some((from, over, per, cap)) = x.scale {
                e.scale = Some(match per {
                    Some(p) => Scale { from, over: over.map_or(0.0, |i| n[i]), per: n[p], gain: n[x.at], cap: n[cap] },
                    // "Cada ponto de Bônus de Ruptura".
                    None if from == Zone::Boost => Scale { from, over: 0.0, per: 1.0, gain: n[x.at], cap: n[cap] },
                    // Sem "a cada": é tudo ou nada ao chegar no limiar.
                    None => Scale { from, over: over.map_or(0.0, |i| n[i]) - 0.01, per: 0.009, gain: n[x.at], cap: n[cap] },
                });
            }
            e
        })
        .collect();
    needed(id, pieces, &mut v);
    v
}

/// "Enquanto este efeito estiver ativo, usar a Habilidade Outro concede ao que entra…": o efeito nasce de
/// quem usa o conjunto infligir o estado. Sem isso, a Outro não dá nada.
fn needed(id: u32, pieces: u32, v: &mut [Effect]) {
    let s = match (id, pieces) {
        (28, 5) => Status::BURST,
        (30, 5) => Status::CHAFE,
        (37, 5) => Status::FLARE,
        _ => return,
    };
    for e in v.iter_mut().filter(|e| e.who == Who::Next) {
        (e.on, e.needs, e.own) = (Trigger::OUTRO, s, true);
    }
}

/// A frase em que está o número de posição `at`.
fn sentence_of(t: &str, at: usize) -> String {
    let mut seen = 0;
    let all = crate::text::sentences(t);
    for s in &all {
        seen += re!(r"\d+(?:[.,]\d+)?").find_iter(s).count();
        if seen > at {
            return s.clone();
        }
    }
    all.last().cloned().unwrap_or_default()
}

/// Bônus de conjunto que quem o usa liga sempre: a Phrolova nunca tem Energia de Ressonância, que é o
/// que a Melodia Perdida pede.
pub fn wears(resonator: u32, sonata: u32, coordinated: bool, e: &mut Effect) {
    if (resonator, sonata) == (1608, 19) && fold(&e.text).contains("ter 0 de energia") {
        held(e);
    }
    // Hino Empíreo: o crítico do ATQ Coordenado dá ATQ a quem está em campo, e ele sai depois da troca.
    // Juramento pelo Amanhã: pede curar o time e gastar a própria vida, o que a Lucielle faz a cada entrada.
    if (resonator, sonata) == (1513, 40) {
        held(e);
    }
    if sonata == 13 && coordinated && e.zone == Zone::Atk {
        (e.on, e.seconds) = (Trigger::OUTRO, None);
    }
    // Caminho da Ambição Carmesim: pede curar a si e infligir Constância, o que só a Anna faz.
    if (resonator, sonata) == (1213, 39) && e.who == Who::Next {
        (e.on, e.needs, e.own) = (Trigger::OUTRO, Status::STEADY, true);
    }
}

/// O bônus de arma que só vale na mão de uma pessoa. `false` = para esta, ele não existe.
pub fn wields(resonator: u32, weapon: u32, e: &mut Effect) -> bool {
    match (weapon, e.zone) {
        // Três gastos de 10% da própria vida em 10 s: as fases de Juntos nas Ondas gastam 15% cada.
        (21030086, Zone::Atk) => {
            if resonator == 1513 {
                held(e);
            }
            true
        }
        // "Quando Calcharo equipa esta arma": o crítico é da Liberação, e os 100% são da Zona Sem Lei.
        (21010114, Zone::Crit | Zone::CritDmg) => {
            if e.zone == Zone::Crit {
                e.moves = ["r1", "r2", "r3", "r4", "r5", "r6", "r7", "h1"].map(String::from).to_vec();
            }
            resonator == 1301
        }
        // "Quando Rover: Pneumático usar a Habilidade Fluxo Irrestrito".
        (21020046, Zone::Amp) => matches!(resonator, 1406 | 1408),
        _ => true,
    }
}

/// O que a leitura da frase não acerta sozinha: (arma, posição do bônus, parcela esperada, ajuste).
type Held = (u32, usize, Zone, fn(&mut Effect));
const WEAPON_FIX: &[Held] = &[
    // O bônus é do dano do efeito negativo, e não de todo golpe.
    (21040036, 2, Zone::Amp, |e| harm(e, 5)),
    (21050046, 3, Zone::Amp, |e| {
        harm(e, 5);
        e.who = Who::Team;
    }),
    (21020046, 0, Zone::Bonus, |e| e.on = Trigger::HEAL),
    (21020046, 1, Zone::Amp, |e| e.who = Who::Team),
    (21030044, 0, Zone::Bonus, |e| e.kinds = Kinds::SKILL),
    (21040015, 1, Zone::Bonus, |e| e.on = Trigger::SKILL),
    (21040015, 2, Zone::Bonus, |e| e.on = Trigger::BASIC),
    // Ordem da Natureza e Berço da Vida: um acúmulo por escudo, até 6, e o pesado gasta 2.
    (21010076, 1, Zone::CritDmg, |e| {
        shielded(e);
        e.max = 6;
    }),
    (21010076, 2, Zone::Crit, shielded),
    (21010076, 3, Zone::Def, |e| {
        // Só o pesado consome o Berço da Vida, e a DEF ignorada dura 2 s.
        (e.zone, e.kinds, e.on, e.needs, e.own) = (Zone::Ignore, Kinds::HEAVY, Trigger::HEAVY, Status::SHIELD, true);
    }),
    (21010114, 1, Zone::CritDmg, |e| {
        (e.on, e.kinds, e.max) = (Trigger::LIBERATION, Kinds::LIBERATION, 3);
    }),
    // Pena Escorchante: 5 acúmulos por Habilidade e 1 pelo dano dela.
    (21020016, 1, Zone::Bonus, |e| (e.on, e.gain) = (Trigger::SKILL, 6)),
    // Âncora de Sonúmia: 1 acúmulo a cada 0,5 s de dano; um golpe dura perto de 1 s.
    (21020017, 0, Zone::Atk, |e| (e.on, e.gain) = (Trigger::BASIC.with(Trigger::HEAVY).with(Trigger::SKILL).with(Trigger::LIBERATION), 2)),
    // "Se esse Ressonante obtiver Uníssono": cada colega que responde a ele.
    (21030076, 1, Zone::Atk, |e| {
        (e.who, e.each, e.own) = (Who::Team, true, false);
    }),
    (21030076, 2, Zone::Bonus, |e| e.who = Who::Team),
];

/// Só o dano próprio do efeito negativo de `element`.
fn harm(e: &mut Effect, element: u32) {
    e.kinds = Kinds::NEGATIVE;
    e.element = Some(element);
}
/// Vale para quem ganha escudo na rotação.
fn shielded(e: &mut Effect) {
    (e.on, e.needs, e.own) = (Trigger::MANUAL, Status::SHIELD, true);
}

/// Bônus que não são bônus: cura, esquiva e vida gasta.
const WEAPON_DROP: &[(u32, usize)] = &[(21030034, 0), (21040034, 2), (21040034, 1), (21050064, 0), (21030086, 0)];

/// O que a leitura não vê: (arma, trecho da frase, qual número dela, parcela, ajuste).
type Missing = (u32, &'static str, usize, Zone, fn(&mut Effect));
const WEAPON_MORE: &[Missing] = &[
    (21020056, "o dano recebido pelo alvo e amplificado", 1, Zone::Amp, |e| asks(e, Status::EROSION, false)),
    (21020076, "de res termica nos alvos", 1, Zone::ResDown, |e| {
        asks(e, Status::RUPTURE.with(Status::BURST), true);
        (e.kinds, e.element) = (Kinds::LIBERATION, Some(2));
    }),
    (21020086, "dano de esfoladura criogenica causado a todos", 0, Zone::Amp, |e| {
        asks(e, Status::CHAFE, true);
        harm(e, 1);
    }),
    (21050116, "clarao voltaico sofrido pelos alvos", 2, Zone::Amp, |e| {
        asks(e, Status::FLARE, true);
        harm(e, 3);
    }),
    (21010064, "a cada 2s, acumulando ate 4 vezes", 1, Zone::Atk, |e| (e.on, e.max) = (Trigger::SKILL, 4)),
    (21030034, "nao recebe dano, aumenta o atq", 0, Zone::Atk, |e| (e.on, e.max) = (Trigger::MANUAL, 2)),
    (21030086, "aumenta o hp max", 0, Zone::Hp, |_| ()),
    (21050016, "nao esta em campo", 0, Zone::Atk, |e| e.on = Trigger::MANUAL),
];

fn asks(e: &mut Effect, s: Status, own: bool) {
    (e.on, e.needs, e.own) = (Trigger::MANUAL, s, own);
}

/// O `at`-ésimo número da frase que tem `part`, com os cinco valores se ela os traz.
fn ranked(text: &str, part: &str, at: usize, zone: Zone) -> Option<Effect> {
    let s = crate::text::sentences(&clean(text)).into_iter().find(|s| fold(s).contains(part))?;
    let n = re!(r"\d+(?:[.,]\d+)?%?(?:/\d+(?:[.,]\d+)?%?)*").find_iter(&s).nth(at)?;
    let mut e = Effect::new(zone, 0.0, &s);
    e.values = crate::text::nums(n.as_str());
    Some(e)
}

/// (arma, posição do bônus, parcela esperada, quem recebe, a mão).
const WEAPONS: [(u32, usize, Zone, Who, bool); 9] = [
    (21010066, 1, Zone::CritDmg, Who::Team, false),
    (21030046, 2, Zone::Bonus, Who::Team, true),
    (21030066, 3, Zone::Atk, Who::Team, true),
    (21050076, 1, Zone::Bonus, Who::Me, true),
    (21050076, 2, Zone::Atk, Who::Team, true),
    (21050116, 2, Zone::ResDown, Who::Me, true),
    (21050045, 1, Zone::Atk, Who::Me, true),
    (21010036, 2, Zone::Bonus, Who::Team, true),
    (21020107, 2, Zone::Bonus, Who::Team, true),
];

/// "O Bônus das Personagens da equipe aumenta em 24%", "aumenta adicionalmente em 40%", "durante o
/// efeito": a frase continua a anterior, e o que liga uma liga a outra.
pub fn follow(v: &mut [Effect]) {
    for i in 1..v.len() {
        let (a, b) = v.split_at_mut(i);
        let (prev, e) = (&a[i - 1], &mut b[0]);
        let f = fold(&e.text);
        let own = re!(r"^\W*(ao |apos|quando|se |a cada|toda vez|depois)").is_match(&f);
        if own || e.text == prev.text || !e.needs.any() || !(e.on == Trigger::MANUAL || (e.on.always() && e.seconds.is_some())) {
            continue;
        }
        if prev.on != Trigger::ALWAYS || !prev.needs.any() {
            e.on = prev.on;
            e.when = prev.when.clone();
            e.needs = prev.needs;
            e.own = prev.own;
        }
    }
}

/// Os bônus do efeito de uma arma, com os cinco valores de sintonização.
pub fn weapon(id: u32, text: &str) -> Vec<Effect> {
    let mut v = read(text, false);
    for (w, i, zone, who, manual) in WEAPONS {
        if let Some(e) = v.get_mut(i).filter(|e| w == id && e.zone == zone) {
            e.who = who;
            if manual {
                e.on = Trigger::MANUAL;
                e.needs = status_in(&fold(&e.text));
            }
        }
    }
    // Arauto da Alvorada: "se o próprio Ressonante tiver aplicado a Esfoladura e causado Cura".
    if let Some(e) = v.iter_mut().find(|e| id == 21050096 && e.zone == Zone::Atk) {
        (e.needs, e.own) = (Status::CHAFE, true);
    }
    // "ignora a RES Voltaica" da Jade Sublime é só do dano de Habilidade.
    if let (21050116, Some(e)) = (id, v.get_mut(2)) {
        e.kinds = Kinds::SKILL;
    }
    for (w, i, zone, fix) in WEAPON_FIX {
        if let Some(e) = v.get_mut(*i).filter(|e| *w == id && e.zone == *zone) {
            fix(e);
        }
    }
    follow(&mut v);
    // Um bônus que só dura um tempo e não diz o que o liga não vale o tempo todo.
    for e in &mut v {
        if e.on == Trigger::HACK || (e.on.always() && e.seconds.is_some()) {
            e.on = Trigger::MANUAL;
        }
    }
    for (_, i) in WEAPON_DROP.iter().filter(|x| x.0 == id) {
        if *i < v.len() {
            v.remove(*i);
        }
    }
    for (_, part, at, zone, fix) in WEAPON_MORE.iter().filter(|x| x.0 == id) {
        if let Some(mut e) = ranked(text, part, *at, *zone) {
            fix(&mut e);
            v.push(e);
        }
    }
    v
}

// ---------------------------------------------------------------------------
// Personagens
// ---------------------------------------------------------------------------

/// O que a leitura do texto não decide sozinha num bônus de personagem: (personagem, endereço do
/// bônus, trecho que a frase tem de conter, golpes a que se limita, ajuste). Mudou a frase, o ajuste
/// não vale, e o bônus volta a esperar a pessoa ligar. Os golpes são `habilidade:palavras do nome`.
type Fix = (u32, &'static str, &'static str, &'static str, fn(&mut Effect));

/// Os números de uma frase, na ordem. "12.5%", "1,5%" e "25000" contam; o "2" de "Fase 2" também.
pub(crate) fn figures(t: &str) -> Vec<f64> {
    re!(r"\d+(?:[.,]\d+)?").find_iter(t).map(|m| num(m.as_str())).collect()
}

/// Vale o tempo todo: a rotação mantém ligado, ou a condição é a própria luta.
pub(crate) fn held(e: &mut Effect) {
    e.on = Trigger::ALWAYS;
}
/// Sai com a Outro, para quem a frase diz.
fn leaving(e: &mut Effect) {
    e.on = Trigger::OUTRO;
}
pub(crate) fn stacks(e: &mut Effect, n: u32) {
    e.on = Trigger::ALWAYS;
    e.max = n;
}
/// O bônus vale para o time inteiro.
pub(crate) fn shared(e: &mut Effect) {
    held(e);
    e.who = Who::Team;
}
/// "Se a Taxa de Acúmulo de Dissonância passar de 100%, cada 10% a mais aumenta o Bônus de Ruptura em 8
/// pontos, até 40."
fn by_pace(e: &mut Effect) {
    if let [over, per, gain, cap, ..] = figures(&e.text)[..] {
        // A frase da Anna repete os 100% no meio.
        let (gain, cap) = if gain == over { (cap, figures(&e.text)[4]) } else { (gain, cap) };
        e.scale = Some(Scale { from: Zone::Pace, over, per, gain, cap });
    }
}
/// Banhado em Sangue, da Anna, no modo `m`: quem entra e aplica o estado do modo ganha se a Dissonância
/// dele passar de 100%.
pub(crate) fn bloodied(e: &mut Effect, m: u8) {
    e.on = Trigger::MANUAL;
    e.who = Who::Next;
    e.mode = Some(m);
    e.needs = if m == 0 { Status::STEADY } else { Status::RUPTURE };
    e.own = true;
    by_pace(e);
}
/// Aumenta o multiplicador do golpe, e não o ATQ ou o bônus de quem bate.
pub(crate) fn rate(e: &mut Effect) {
    held(e);
    e.zone = Zone::Mult;
}
fn in_mode(e: &mut Effect, m: u8) {
    held(e);
    e.mode = Some(m);
}
/// No modo `m`, e só com `least` pessoas do time aplicando `s`.
fn with_team(e: &mut Effect, m: u8, s: Status, least: u32) {
    in_mode(e, m);
    e.who = Who::Me;
    e.needs = s;
    e.own = false;
    e.least = least;
    // "O Dano CRIT de Aemeath" é de tudo o que ela faz, e não dos golpes que levam o nome dela.
    e.moves.clear();
}
/// "Aumentado para 20%", quando a frase anterior já deu a metade: só para quem aplica `s`, menos ela.
fn doubled(e: &mut Effect, m: u8, s: Status) {
    e.on = Trigger::OUTRO;
    e.who = Who::Team;
    e.mode = Some(m);
    e.needs = s;
    e.own = false;
    e.each = true;
    e.others = true;
    e.seconds = Some(20.0);
    e.values.iter_mut().for_each(|v| *v /= 2.0);
}
/// "Cada 1000 pontos de HP Máx. dá X%, até Y%".
fn per_hp(e: &mut Effect) {
    let gain = e.value(1);
    let cap = figures(&e.text).last().copied().unwrap_or(gain);
    e.scale = Some(Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain, cap });
    held(e);
}
/// Desgraça e Fortuna, do Jingran, com `n` acúmulos.
fn fortune(e: &mut Effect, n: f64) {
    let gain = e.value(1) * n;
    e.element = Some(2);
    e.scale = Some(Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain, cap: 50.0 * gain });
}
/// Excesso, da Rebecca: do ATQ Pesado de quem entra, enquanto ela estiver em campo.
fn excess(e: &mut Effect) {
    leaving(e);
    e.who = Who::Next;
    e.kinds = Kinds::HEAVY;
    e.seconds = Some(14.0);
}
/// "Dano Final": multiplica sozinho, fora da soma dos bônus.
fn last_step(e: &mut Effect) {
    e.zone = Zone::Taken;
}

/// Forja do Coração, da Lucielle. A Constância dá a Sincronia ao time todo, e o Rompimento só a quem o
/// inflige. No primeiro elo, a Liberação dela dá as duas a todos.
pub fn forge(id: &str, e: &mut Effect, chain: u8, team: Status) {
    match id {
        "1513:hab-h.0" | "1513:hab-h.1" if chain >= 1 => {
            (e.on, e.needs, e.each) = (Trigger::ALWAYS, Status::default(), false);
        }
        "1513:hab-h.0" if !team.has(Status::STEADY) => (e.needs, e.each) = (Status::RUPTURE, true),
        _ => {}
    }
}

/// Acúmulos de Dádiva do Uníssono que cada uma põe no time ao responder. O limite é 2; a Hsin o aumenta
/// em 1 e dá mais 1 (Colhendo Alegrias Singelas), e de novo no sexto elo. Os limites nunca cortam a soma.
pub fn gifts(id: u32, chain: u8) -> u32 {
    match id {
        1311 => 2 + u32::from(chain >= 6),
        1312 => 1,
        _ => 0,
    }
}

/// Dádiva do Uníssono: "aumenta em 3% o Dano Final" só de quem responde ao Uníssono. Os acúmulos
/// dependem do time (ver [`gifts`]).
fn gift(e: &mut Effect) {
    last_step(e);
    e.each = true;
    e.needs = Status::UNISON;
    e.own = false;
}

const FIXES: &[Fix] = &[
    // Changli: o Sacrifício Flamejante sai logo depois da Liberação.
    (1205, "hab-r.0", "sacrificio flamejante", "h:sacrificio", held),
    (1205, "in1.0", "incendio", "", |e| stacks(e, 4)),
    (1105, "hab-h.0", "garca branca", "", held),
    (1105, "outro.0", "", "", leaving),
    (1105, "outro.1", "", "", leaving),
    // A Dimensão Estelar fica no campo a volta inteira.
    (1505, "in2.0", "energia da guardia", "", |e| {
        held(e);
        e.who = Who::Me;
    }),
    (1505, "hab-r.0", "taxa crit", "", held),
    (1505, "hab-r.1", "dano crit", "", held),
    (1107, "hab-r.0", "desconstrucao", "", held),
    (1107, "hab-h.0", "80%", "r:", held),
    // Os 20 por 1% da Liberação tomam o lugar dos 12 de fora dela.
    (1206, "hab-r.0", "20 pontos", "", held),
    (1206, "hab-h.0", "12 pontos", "", |e| e.on = Trigger::MANUAL),
    (1206, "in2.0", "", "", held),
    (1506, "in1.0", "", "", held),
    (1506, "hab-h.0", "estridencia", "h:brilho estelar", |e| in_mode(e, 0)),
    (1506, "outro.1", "res", "", |e| {
        leaving(e);
        e.mode = Some(1);
    }),
    // "100% Spectro Frazzle DMG Amplification", no texto em inglês.
    (1506, "outro.2", "estridencia", "", |e| {
        leaving(e);
        e.mode = Some(1);
        e.zone = Zone::Amp;
    }),
    (1506, "outro.3", "intervalo", "", |e| e.values.clear()),
    (1407, "hab-a.0", "concerto solo", "", held),
    (1507, "hab-e.1", "20%", "", held),
    (1507, "outro.1", "", "", leaving),
    // Lupa: Sentinelas e Calamidades são o alvo das medições.
    (1207, "hab-r.0", "", "", shared),
    (1207, "hab-r.1", "", "", shared),
    (1207, "hab-r.2", "3 ressonantes", "", |e| e.needs = Status::MONO),
    (1207, "hab-r.3", "18%", "", |e| {
        shared(e);
        e.max = 3;
    }),
    (1207, "in1.0", "", "", |e| {
        shared(e);
        e.element = Some(2);
    }),
    (1207, "in1.1", "3 ressonantes", "", |e| {
        e.needs = Status::MONO;
        e.element = Some(2);
    }),
    // Ferrugem Nevada: 1 acúmulo por pessoa do time que aplica Esfoladura ou Ruína, e a primeira é ela.
    (1108, "in1.0", "mordida", "", |e| snow(e, 1)),
    (1108, "in1.3", "mordida", "", |e| snow(e, 3)),
    (1207, "hab-h.0", "", "", held),
    (1608, "hab-r.0", "", "r:", held),
    // "Targets take 30% more DMG from Cartethyia": é o alvo que recebe mais, e multiplica sozinho.
    (1409, "in2.0", "erosao", "", |e| {
        held(e);
        last_step(e);
    }),
    (1409, "in2.1", "erosao", "", |e| {
        held(e);
        last_step(e);
    }),
    (1409, "hab-r.0", "erosao", "", held),
    (1409, "hab-r.1", "reduz o intervalo", "", |e| e.on = Trigger::MANUAL),
    // "Is Amplified by 17.5%", no texto em inglês.
    (1409, "outro.0", "estados negativos", "", |e| {
        leaving(e);
        e.zone = Zone::Amp;
    }),
    (1306, "outro.1", "", "", held),
    (1410, "hab-h.0", "10 vezes", "", held),
    // Os Balas Termobáricas de um DAKA DAKA! inteiro passam das 30 que a frase conta.
    (1202, "in2.0", "bala termobarica", "", |e| (e.on, e.gain) = (Trigger::SKILL, 30)),
    // O Vigor do Leão vem da Liberação, e a Intro ganha os 50% sempre.
    (1104, "hab-r.0", "", "", |e| e.on = Trigger::LIBERATION),
    (1104, "in1.0", "", "", held),
    // Quem pega a Eufonia, que a Habilidade dela deixa em campo.
    (1103, "in1.0", "eufonia", "", |e| {
        (e.on, e.who) = (Trigger::SKILL, Who::Team);
    }),
    (1601, "in1.0", "rochafirme", "", |e| e.on = Trigger::SKILL),
    // Cada Marcato aumenta o seguinte: na média de 24, 12 acúmulos.
    (1204, "in2.0", "marcato", "r:marcato", |e| stacks(e, 12)),
    (1307, "hab-h.1", "ceu, terra e mente", "", |e| {
        shared(e);
    }),
    (1208, "in1.0", "cada acumulo", "", |e| stacks(e, 4)),
    (1508, "hab-r.0", "multiplicadores", "h:", rate),
    (1508, "hab-r.1", "erradicacao", "h:erradicacao", |e| e.on = Trigger::MANUAL),
    (1508, "hab-h.0", "18%", "", shared),
    (1411, "hab-r.0", "taxa crit", "", held),
    (1411, "hab-h.0", "sombra de bambu", "", held),
    (1411, "outro.0", "", "", leaving),
    (1509, "hab-r.0", "", "", held),
    (1209, "hab-r.2", "", "", held),
    // "Todos os membros próximos da equipe causam mais dano a alvos em Rompimento ou Tensão de Sintonia
    // - Interferência": é do time, e só existe se alguém põe um dos dois.
    (1209, "hab-h.0", "", "", |e| {
        shared(e);
        e.needs = Status(Status::RUPTURE.0 | Status::STRAIN.0);
        e.own = false;
    }),
    (1510, "in1.1", "luuk", "", |e| {
        e.who = Who::Me;
        e.needs = Status::TUNE;
    }),
    (1510, "in1.0", "cada 10 pontos", "", |e| {
        let n = figures(&e.text);
        if let [per, gain, cap] = n[..] {
            e.scale = Some(Scale { from: Zone::Boost, over: 0.0, per, gain, cap });
            e.kinds = Kinds::default();
            e.on = Trigger::MANUAL;
            e.needs = Status::STRAIN;
            e.own = false;
        }
    }),
    (1510, "hab-h.0", "110%", "e:aureola", rate),
    (1510, "hab-h.1", "110%", "h:martelo, e:deposito", rate),
    (1210, "in1.0", "200%", "a:pesado, e:pesado", held),
    // Entre as Estrelas: um acúmulo por pessoa que inflige o estado do modo, e a Amplificação só com
    // todos. No time do outro modo sobra o acúmulo que ela mesma dá.
    (1210, "in2.0", "", "", |e| with_team(e, 0, Status::RUPTURE, 1)),
    (1210, "in2.1", "", "r:final", |e| with_team(e, 0, Status::RUPTURE, 3)),
    (1210, "in2.2", "", "", |e| with_team(e, 1, Status::BURST, 1)),
    (1210, "in2.3", "", "r:final", |e| with_team(e, 1, Status::BURST, 2)),
    // Os 200% são do Estouro que o Dueto detona, e não do golpe do Dueto.
    (1210, "hab-h.1", "estouro termico", "h:estouro", held),
    (1210, "outro.0", "", "", leaving),
    (1210, "outro.2", "", "", leaving),
    // 10% que viram 20% para quem aplica o mesmo: a frase anterior já deu os 10.
    (1210, "outro.1", "aumentado para 20%", "", |e| doubled(e, 0, Status::RUPTURE)),
    (1210, "outro.3", "aumentado para 20%", "", |e| doubled(e, 1, Status::BURST)),
    (1412, "in1.0", "bencao de runas", "", |e| {
        stacks(e, 6);
        e.who = Who::Team;
    }),
    (1412, "hab-h.0", "50%", "h:runic", held),
    // "Each stack grants … 30% DMG Amplification", no texto em inglês.
    (1412, "hab-h.2", "30%", "h:runic, h:verdadeiro", |e| {
        stacks(e, 2);
        e.zone = Zone::Amp;
    }),
    (1211, "hab-r.0", "", "", held),
    (1211, "in1.0", "", "", |e| in_mode(e, 0)),
    (1211, "hab-h.0", "50%", "a:raptura : fase", held),
    (1211, "outro.1", "", "", |e| {
        leaving(e);
        e.mode = Some(1);
    }),
    // "They gain 40% DMG Amplification instead": os 40% tomam o lugar dos 15 que a frase anterior deu.
    (1211, "outro.2", "tensao", "", |e| {
        e.mode = Some(1);
        e.needs = Status::STRAIN;
        e.own = true;
        e.values.iter_mut().for_each(|v| *v -= 15.0);
    }),
    (1308, "hab-h.0", "cacadora", "a:cacadora, h:cacadora, e:arrebentar, i:arrebentar", held),
    (1308, "hab-h.1", "bravura", "a:bravura, h:bravura, e:me pegar, i:me pegar", held),
    (1109, "hab-r.0", "basico", "", held),
    (1109, "hab-r.1", "eco", "", held),
    (1109, "in1.0", "", "", |e| {
        shared(e);
        e.mode = Some(0);
        e.element = Some(1);
    }),
    (1109, "in1.1", "", "", |e| {
        shared(e);
        e.mode = Some(1);
    }),
    (1109, "hab-h.0", "arrancada", "", |e| {
        shared(e);
        e.mode = Some(1);
    }),
    (1109, "outro.1", "", "", leaving),
    (1511, "hab-r.0", "", "", held),
    // Porta dos Fundos: só depois de derrotar um chefe marcado, o que a rotação não faz.
    (1511, "in2.0", "", "", |e| e.on = Trigger::MANUAL),
    (1511, "in2.2", "", "", |e| e.on = Trigger::MANUAL),
    (1511, "hab-h.0", "65%", "", held),
    (1511, "hab-h.1", "270%", "a:multiprocessamento", held),
    (1511, "outro.1", "", "", |e| {
        e.needs = Status::HACK;
        e.own = true;
    }),
    (1108, "outro.0", "", "", leaving),
    (1309, "hab-h.0", "sobrecarga", "", held),
    (1309, "outro.0", "", "", |e| {
        e.needs = Status::NEGATIVE;
        e.own = true;
    }),
    (1110, "in1.0", "80%", "i:, e:despertar", held),
    (1110, "in1.1", "240%", "i:, e:despertar", held),
    (1110, "outro.1", "", "", shared),
    // O Horizonte Infinito dá isto a quem consome a Ruína Aniquilante, não a ela.
    (1110, "hab-r.0", "ignora 6%", "", spender),
    // Sai a cada Outro do time durante a Jornada Celestial, para quem entra e consome.
    (1110, "outro.2", "", "", spender),
    (1413, "in1.0", "2%", "", |e| stacks(e, 7)),
    (1413, "in1.1", "5%", "", |e| stacks(e, 7)),
    // A mesma frase em dois golpes: cada uma vale para o seu.
    (1413, "hab-h.0", "100%", "h:basico", held),
    (1413, "hab-h.1", "100%", "h:contra", held),
    (1413, "hab-h.2", "2%", "", |e| {
        stacks(e, 7);
        e.who = Who::Me;
        e.zone = Zone::Amp;
    }),
    (1413, "hab-h.3", "5%", "", |e| stacks(e, 7)),
    (1413, "hab-h.4", "eficiencia", "", |e| e.on = Trigger::MANUAL),
    (1413, "hab-h.5", "100%", "h:purificacao", held),
    (1212, "hab-h.0", "hp max", "", per_hp),
    // Forja do Coração. Sincronia: a Constância a dá ao time todo, e o Rompimento só a quem o inflige (ver
    // EXTRA). Perseguição: sempre só de quem inflige um dos dois.
    (1513, "hab-h.0", "atq", "", |e| {
        shared(e);
        asks(e, Status::STEADY, false);
    }),
    (1513, "hab-h.1", "atq", "", |e| {
        shared(e);
        asks(e, Status::STEADY.with(Status::RUPTURE), false);
        e.each = true;
    }),
    (1213, "in1.0", "", "", held),
    (1213, "in1.1", "", "", |e| e.on = Trigger::MANUAL),
    (1213, "hab-h.0", "em 1%, ate 40%", "", |e| {
        e.on = Trigger::OUTRO;
        e.who = Who::Next;
        e.max = 40;
    }),
    (1213, "hab-h.1", "dessa habilidade em 2%", "h:eclipse", |e| stacks(e, 100)),
    (1213, "outro.0", "", "", leaving),
    (1213, "outro.1", "", "", leaving),
    (1213, "outro.2", "", "", leaving),
    (1213, "outro.3", "", "", |e| {
        e.mode = Some(1);
        e.needs = Status::RUPTURE;
        e.own = true;
        // 15% que viram 40%: a frase anterior já deu os 15.
        e.values.iter_mut().for_each(|v| *v -= 15.0);
    }),
    (1603, "hab-h.1", "50%", "a:, e:", rate),
    (1404, "in2.0", "", "", held),
    (1404, "hab-h.1", "qingloong", "e:", held),
    (1302, "in2.0", "", "e:execucao", held),
    (1302, "in2.1", "", "", held),
    (1604, "in1.0", "", "", held),
    (1504, "in1.0", "", "", held),
    (1606, "hab-r.0", "taxa crit", "", held),
    (1203, "in1.0", "", "", held),
    (1602, "hab-e.0", "", "", held),
    (1405, "in1.0", "", "r:", held),
    // 30% e mais 20% por Dádiva, até 40%: com o time respondendo, os dois.
    (1312, "in2.0", "adicional de 40%", "", |e| {
        e.on = Trigger::OUTRO;
        e.needs = Status::default();
        // Uma Dádiva é da própria Suoming; a segunda precisa de quem dê mais.
        e.values = vec![70.0];
    }),
    // Mestra dos Selos: começa no Corta-Fendas. A frase também cita os golpes que ele abre.
    (1312, "in2.1", "mestra dos selos", "a:aberto, a:trovao > e:corta-fendas", held),
    (1312, "hab-h.0", "dano final", "", gift),
    (1311, "hab-h.1", "dano final", "", gift),
    // Só com a Rover: Voltaico no time, e no Clarão Voltaico.
    (1311, "in1.2", "", "", |e| {
        in_mode(e, 1);
        e.beside = Some(1309);
    }),
    (1311, "in1.1", "", "", |e| {
        in_mode(e, 1);
        e.who = Who::Me;
    }),
    (1311, "outro.1", "", "", leaving),
    // A Coroa de Vontades é dela, e não de quem entra.
    (1306, "outro.1", "15%", "", |e| {
        held(e);
        e.who = Who::Me;
    }),
    (1512, "hab-r.0", "atq", "", |e| {
        shared(e);
        e.max = 4;
    }),
    (1512, "hab-h.0", "taxa crit", "h:fim da fabula", held),
    (1512, "hab-h.1", "dano crit", "h:fim da fabula", held),
    (1512, "hab-h.2", "taxa crit", "h:fim da sombra", held),
    (1512, "hab-h.3", "dano crit", "h:fim da sombra", held),
    (1512, "hab-h.4", "atq", "", |e| {
        e.needs = Status::UNISON;
        e.own = false;
        e.who = Who::Team;
        e.max = 4;
    }),
    (1512, "hab-h.5", "habilidade de eco", "", shared),
    (1512, "hab-h.6", "habilidade de eco", "", shared),
];

/// Neve Fina, da Hiyuki: com `least` pessoas aplicando Esfoladura ou Ruína (ela é a primeira).
/// Quem consome acúmulos do alvo com os próprios golpes, e de qual efeito.
const SPENDERS: &[(u32, Status)] = &[
    // O Iai.
    (1108, Status::CHAFE),
    // A Lâmina da Ventania Uivante.
    (1409, Status::EROSION),
    // Troca qualquer efeito negativo por Erosão.
    (1406, Status::NEGATIVE),
    // O Estouro que ela detona e o Coração do Trovão levam todos.
    (1210, Status::BURST),
    (1311, Status::FLARE),
    // Cada Fluxo da Postura: Pluma leva um.
    (1610, Status::BANE),
];

pub fn spending(id: u32, applied: Status) -> Status {
    if SPENDERS.iter().any(|x| x.0 == id && applied.has(x.1)) { applied.with(Status::SPENDS) } else { applied }
}

/// Do time, para quem consome efeitos negativos do alvo.
fn spender(e: &mut Effect) {
    shared(e);
    e.needs = Status::SPENDS;
    (e.own, e.each) = (true, true);
}

/// O endereço do enfraquecimento que a Ruína Aniquilante põe no alvo.
pub const BANE: &str = "ruina.0";

/// "Cada acúmulo reduz a DEF do alvo em 2%, até 3": vale para o time inteiro, de quem quer que venha. É o
/// único efeito negativo que enfraquece em vez de causar dano (ver `docs/DATA_SOURCES.md`).
pub fn bane(applies: Status) -> Option<Buff> {
    applies.has(Status::BANE).then(|| {
        let mut e = Effect::new(Zone::DefDown, 2.0, "Ruína Aniquilante: cada acúmulo reduz a DEF do alvo em 2%, até 3 acúmulos");
        shared(&mut e);
        e.needs = Status::BANE;
        e.own = true;
        e.max = 3;
        Buff { id: BANE.into(), src: Src::Skill(Group::Forte), label: "Ruína Aniquilante".into(), effect: e }
    })
}

/// Quantos acúmulos de Erosão Pneumática o alvo tem quando a Cartethyia bate. Cabem 3, e mais 3 com cada
/// quem aumenta o limite; ela sozinha põe 4 (dois na Intro, dois na Habilidade), e uma colega que a
/// aplica enche o resto.
pub fn erosion(members: &[Member], own: &[Status]) -> u32 {
    let has = |id: u32| members.iter().any(|m| m.id == id);
    let more = [1406, 1508, 1110].iter().filter(|id| has(**id)).count() as u32 + members.iter().any(|m| m.id == 1409 && m.chain >= 2) as u32;
    let others = members.iter().zip(own).any(|(m, s)| m.id != 1409 && s.has(Status::EROSION));
    (3 + 3 * more).min(if others { 12 } else { 4 })
}

/// Os acúmulos dos bônus da Cartethyia que contam a Erosão do alvo.
pub fn by_erosion(id: &str, depth: u32) -> Option<u32> {
    match id {
        // "Com mais de 3 acúmulos, mais 10% por acúmulo, até 3."
        "1409:in2.1" => Some(depth.saturating_sub(3).min(3)),
        "1409:mais.0" => Some(depth.min(5)),
        _ => None,
    }
}

/// Quantos acúmulos de Ruína Aniquilante cabem no alvo: a Outro da Chisa e o terceiro elo da Yangyang: Xuanling
/// põem mais 3, uma vez só.
pub fn bane_cap(members: &[Member]) -> u32 {
    if members.iter().any(|m| m.id == 1508 && members.len() > 1 || m.id == 1610 && m.chain >= 3) { 6 } else { 3 }
}

/// A Mordida Criogênica vale o limite de acúmulos do alvo, e a Outro da Chisa ou a Suisui põem mais 3.
/// `key` é o passo escrito (`neg1.10`); volta o passo com o limite do time.
pub fn bite(id: u32, key: &str, members: &[Member]) -> Option<String> {
    let more = members.iter().any(|m| matches!(m.id, 1508 | 1110));
    (id == 1108 && key == "neg1.10" && more).then(|| crate::negative::key(1, crate::negative::TOP))
}

fn snow(e: &mut Effect, least: u32) {
    held(e);
    e.who = Who::Me;
    e.needs = Status::CHAFE.with(Status::BANE);
    e.own = false;
    e.least = least;
}

/// Quantas pessoas contam para os bônus "por Ressonante" de `id`, se `heads` aplicam o estado.
pub fn crowd(id: u32, chain: u8, heads: u32) -> u32 {
    match id {
        // Terceiro elo da Aemeath: basta uma pessoa infligir para valer o máximo.
        1210 if chain >= 3 && heads > 0 => 99,
        // Terceiro elo da Hiyuki: um acúmulo de graça.
        1108 if chain >= 3 => heads + 1,
        _ => heads,
    }
}

/// Golpes que infligem o Estouro Térmico, como a ficha lista.
const INFLICTS: &[(u32, &str, u32)] = &[
    (1210, "i:, a:aemeath fase 3, a:aemeath fase 4, e:mecha fase 3, e:mecha fase 4, e:golpe sincronizado", 1),
    (1211, "i:, r:, h:campo", 2),
    (1211, "a:teatral fase 3, a:teatral fase 4, a:raptura fase 3, a:raptura fase 4", 1),
];

pub fn inflicts(id: u32, moves: &[Move]) -> Vec<(String, u32)> {
    INFLICTS.iter().filter(|x| x.0 == id).flat_map(|x| pointed(moves, x.1).map(|m| (m.key.clone(), x.2))).collect()
}

/// (golpes que infligem Estouro numa rotação, acúmulos que eles põem), das pessoas que estão no modo.
fn burst(members: &[Member], kits: &[std::sync::Arc<Kit>], own: &[Status]) -> (u32, u32) {
    let on = members.iter().zip(kits).zip(own).filter(|(_, o)| o.has(Status::BURST));
    let all = on.flat_map(|((m, k), _)| m.route.iter().filter_map(|(key, n)| k.inflicts.iter().find(|x| x.0 == *key).map(|x| (*n, n * x.1))));
    all.fold((0, 0), |a, x| (a.0 + x.0, a.1 + x.1))
}

/// Quantas vezes o Estouro Térmico explode sozinho numa rotação, com a Aemeath no modo dele: "se os alvos
/// tiverem mais de 5 acúmulos, ativa o Estouro com base no limite máximo e remove todos", e ela repõe 1.
pub fn bursts(members: &[Member], kits: &[std::sync::Arc<Kit>]) -> u32 {
    let own: Vec<Status> = members.iter().zip(kits).map(|(m, k)| k.applied(m.mode)).collect();
    let here = members.iter().zip(&own).any(|(m, s)| m.id == 1210 && s.has(Status::BURST));
    if here { burst(members, kits, &own).1 / 5 } else { 0 }
}

/// Quantas pessoas "infligem `s` ou causam o dano dele": quem responde à Interferência também conta,
/// se alguém a cria.
pub fn heads(kits: &[std::sync::Arc<Kit>], own: &[Status], s: Status) -> u32 {
    let any = own.iter().any(|x| x.has(s));
    let answers = |k: &Kit| s == Status::RUPTURE && k.modes.is_empty() && k.gates.iter().any(|g| g.1 == s);
    own.iter().zip(kits).filter(|(x, k)| x.has(s) || (any && answers(k))).count() as u32
}

/// Golpes que só saem se gente do time aplica um estado: (golpe, estado, quantas pessoas).
pub fn gates(id: u32, moves: &[Move]) -> Vec<(String, Status, u32)> {
    let of = |m: &Move| {
        let n = fold(&m.name);
        if re!(r"resposta (a|ao|de) rompimento").is_match(&n) {
            Some((Status::RUPTURE, 1))
        } else if re!(r"resposta (a|ao|de) constancia").is_match(&n) {
            Some((Status::STEADY, 1))
        } else {
            // Neve Fina: a Mordida a mais vem com 2 acúmulos de Ferrugem.
            (id == 1108 && n.ends_with("mordida criogenica") && m.group == Group::Inherent).then_some((Status::CHAFE.with(Status::BANE), 2))
        }
    };
    moves.iter().filter_map(|m| of(m).map(|(s, n)| (m.key.clone(), s, n))).collect()
}

/// O Rastro que cada Dueto da Aemeath gasta, em acúmulos. São dois por rotação, e o que o time junta se
/// divide entre eles.
///
/// - Rompimento: 10 por pessoa que responde à Interferência, uma vez por Ruptura (uma por rotação).
/// - Fusão: 1 por golpe que inflige Estouro Térmico na sequência de cada uma.
pub fn trail(members: &[Member], kits: &[std::sync::Arc<Kit>], own: &[Status], owner: usize, s: Status) -> u32 {
    let duets = members[owner].route.iter().filter(|(k, _)| kits[owner].mv(k).is_some_and(|m| fold(&m.name).contains("dueto serafico: ") && m.hits.iter().all(|h| !h.stat.fixed()))).map(|x| x.1).sum::<u32>().max(1);
    let all: u32 = if s == Status::RUPTURE {
        let answers = kits.iter().zip(own).filter(|(k, x)| (k.modes.is_empty() || x.has(s)) && k.gates.iter().any(|g| g.1 == s)).count() as u32;
        if own.iter().any(|x| x.has(s)) { 10 * answers } else { 0 }
    } else {
        burst(members, kits, own).0
    };
    let each = (all as f64 / duets as f64).round() as u32;
    // Sexto elo: o que o time dá vale o dobro, cada Dueto põe mais 10 e cabem 60.
    if members[owner].chain >= 6 { (each * 2 + 10).min(60) } else { each.min(30) }
}

/// Os golpes que `text` aponta: `habilidade:palavras do nome`, separados por vírgula.
pub(crate) fn pointed<'a>(moves: &'a [Move], text: &'a str) -> impl Iterator<Item = &'a Move> {
    moves.iter().filter(move |m| {
        text.split(',').filter_map(|t| t.trim().split_once(':')).any(|(g, w)| crate::routes::group(g) == Some(m.group) && {
            // `!palavra` tira os golpes que a têm no nome.
            w.split_whitespace().all(|w| w.strip_prefix('!').map_or_else(|| fold(&m.name).contains(w), |w| !fold(&m.name).contains(w)))
        })
    })
}

/// Um aumento que a leitura comum não vê, porque a frase lista golpes ou fala por acúmulo:
/// (personagem, trecho que a frase tem de conter, qual número dela é o valor, parcela, golpes,
/// ajuste). Depois de `>` vêm os golpes que o ligam; sem eles, vale o tempo todo.
type Extra = (u32, &'static str, usize, Zone, &'static str, fn(&mut Effect));

const EXTRA: &[Extra] = &[
    // Ímpeto Ardente dura 4 s e quase todo golpe dela o renova.
    (1208, "resistencia a interrupcoes e atq de galbrena", 1, Zone::Atk, "", |_| ()),
    (1208, "aumenta o multiplicador de dano em 85%", 0, Zone::Mult, "h:execucao, h:veredicto, h:infernal, h:flagelo > r:", |_| ()),
    // 40 pontos de Recaída, o máximo: já é o teto da frase.
    (1208, "cada ponto de recaida aumenta", 1, Zone::Bonus, "h:execucao, h:veredicto, h:infernal, h:flagelo, h:devastacao > r:", |_| ()),
    // Bênção da Luz Minguante: "quando um Ressonante obtém um Escudo dentro do domínio". A da Iuno sai do
    // próprio kit; a de quem ganha escudo com ela é esta.
    (1410, "amplifica o dano de todos os tipos em 4% por 10s", 0, Zone::Amp, "", |e| {
        shared(e);
        e.max = 10;
        e.needs = Status::SHIELD;
        (e.own, e.each, e.others) = (true, true, true);
    }),
    (1110, "ignora 6% da def do alvo e 12% da res aniquilante", 1, Zone::ResDown, "", |e| {
        spender(e);
        e.element = Some(6);
    }),
    // Yangyang: Xuanling. O texto dela ainda só existe em inglês (ver `encore::fill_texts`).
    (1610, "each stack of havoc bane amplifies the dmg from yangyang: xuanling by 10%", 3, Zone::Amp, "", |e| e.needs = Status::BANE),
    // De 4 a 6 acúmulos, até 36%: o alvo só passa de 3 se alguém aumenta o limite.
    (1610, "each stack of havoc bane amplifies the dmg from yangyang: xuanling by 12%", 3, Zone::Amp, "", |e| {
        e.values[0] -= 30.0;
        e.needs = Status::BANE;
        e.beside = Some(1508);
    }),
    (1610, "the crit. dmg of this heavy attack - azure sword stance increases by", 0, Zone::CritDmg, "h:pesado postura azure", |_| ()),
    (1610, "the crit. dmg of this heavy attack - feather sword stance or the next", 0, Zone::CritDmg, "h:pesado postura pluma, h:queda, h:florescer", |_| ()),
    (1610, "each stack increases the crit. dmg of heavy attack - azure sword stance", 1, Zone::CritDmg, "h:pesado, h:queda, h:florescer", |e| e.needs = Status::BANE),
    (1610, "that resonator's havoc dmg is amplified by", 0, Zone::Amp, "", |e| {
        shared(e);
        e.element = Some(6);
        e.needs = Status::BANE;
        (e.each, e.others) = (true, true);
        e.seconds = Some(20.0);
    }),
    (1210, "cada acumulo de rastro de rompimento de sintonia removido", 0, Zone::Mult, "h:instancias", |e| {
        (e.mode, e.needs, e.trail) = (Some(0), Status::RUPTURE, true);
    }),
    (1210, "cada acumulo de rastro de fusao removido", 0, Zone::Mult, "h:estouro", |e| {
        (e.mode, e.needs, e.trail) = (Some(1), Status::BURST, true);
    }),
    (1211, "cada nucleo sombrio consumido", 0, Zone::Mult, "e:banir fase 2", |e| e.max = 3),
    (1510, "reescrito nas margens do inverno em 25%", 0, Zone::Mult, "r:", |e| e.max = 3),
    (1211, "ganham 10 de bonus de ruptura", 0, Zone::Boost, "", |e| {
        shared(e);
        e.mode = Some(1);
    }),
    (1211, "cada 10% que excede aumenta o bonus de ruptura", 3, Zone::Boost, "", |e| {
        shared(e);
        e.mode = Some(1);
        by_pace(e);
    }),
    // Quem enche a Dissonância mais depressa: o campo da Mornye e o Pronto para Recolher da Lucielle.
    (1209, "aumenta a taxa de acumulo de dissonancia de todos os ressonantes", 0, Zone::Pace, "", shared),
    (1513, "a taxa de acumulo de dissonancia dos ressonantes com pronto para recolher", 0, Zone::Pace, "", shared),
    // Um acúmulo por colega de Térmico: "para cada Ressonante de Térmico além de Lupa, mais 3%, até 9%".
    (1207, "para cada ressonante de termico na equipe alem de lupa", 0, Zone::ResDown, "", |e| {
        shared(e);
        e.element = Some(2);
        e.kin = true;
        e.max = 2;
    }),
    // A frase dá só o valor de um acúmulo; 24 é o máximo que ela guarda, como na Coda Escarlate.
    (1608, "a cada 1 acumulos de retumbo, o dano crit", 0, Zone::CritDmg, "", |e| stacks(e, 24)),
    (1501, "aumento de atq por 5s ao lancar", 0, Zone::Atk, " > a:ressonancia", |e| e.seconds = Some(5.0)),
    (1506, "- absolvicao: aumenta o multiplicador de dano em 255%", 0, Zone::Mult, "r:", |e| e.mode = Some(0)),
    (1506, "do atq de phoebe.- absolvicao: aumenta o multiplicador", 1, Zone::Mult, "o:", |e| e.mode = Some(0)),
    // Regen. passa de 125% com folga em qualquer build dela, e o time de ecos enche os 6 acúmulos.
    (1412, "quando bencao de runas atinge 6 acumulos", 1, Zone::Bonus, "", |e| e.element = Some(4)),
    (1412, "quando bencao de runas atinge 6 acumulos", 1, Zone::Bonus, "", |e| e.kinds = Kinds::ECHO),
    (1412, "para cada acumulo de bencao de runas, o bonus de dano pneumatico", 0, Zone::Bonus, "", |e| {
        shared(e);
        e.element = Some(4);
        e.max = 6;
    }),
    // Segurando o botão; a rotação aperta e fica com o ATQ do time, então este espera a pessoa.
    (1309, "um bonus de 20% de aumento de dano de habilidade de ressonancia", 0, Zone::Bonus, "", |e| {
        e.kinds = Kinds::SKILL;
        e.on = Trigger::MANUAL;
    }),
    // Lucy também o ganha: é de quem aplica o Hack.
    (1308, "quando um ressonante da equipe causa hack: oscilacao", 0, Zone::Boost, "", |e| {
        shared(e);
        e.on = Trigger::MANUAL;
        e.needs = Status::HACK;
        e.each = true;
    }),
    // Excesso: 0,5% a cada 0,2 s, até 35%, enquanto dura os 14 s. A Lucy já entra com tudo; os outros
    // sobem aos poucos e ficam, em média, com a metade.
    (1308, "cada acumulo concede 0.5% de amplificacao de dano de ataque pesado", 3, Zone::Amp, "", |e| {
        e.values.iter_mut().for_each(|v| *v /= 2.0);
        excess(e);
    }),
    (1308, "cada acumulo concede 0.5% de amplificacao de dano de ataque pesado", 3, Zone::Amp, "", |e| {
        e.values.iter_mut().for_each(|v| *v /= 2.0);
        excess(e);
        e.beside = Some(1511);
    }),
    (1213, "se anna estiver na forma fantasma da lua rubra, o bonus de ruptura", 0, Zone::Boost, "", |_| ()),
    // Como o da Denia, depende da Taxa de Acúmulo de Dissonância de quem recebe.
    (1213, "no modo ressonante: constancia de sintonia de anna, apos o ressonante com banhado", 3, Zone::Boost, "", |e| bloodied(e, 0)),
    (1213, "no modo ressonante: rompimento de sintonia de anna, apos o ressonante com banhado", 3, Zone::Boost, "", |e| bloodied(e, 1)),
    (1409, "amplifica o dano em 20% para cada acumulo", 0, Zone::Amp, "r:lamina", |e| e.max = 5),
    (1509, "bonus de ruptura de sintonia de todos os ressonantes", 1, Zone::Boost, "", shared),
    (1603, "cada broto carmesim aumenta", 1, Zone::Mult, "a:, e: > h:efemero", |_| ()),
    // "Cada 1000 pontos de HP Máx. concedem 36 pontos de ATQ, até 1800."
    (1212, "concedem 36 pontos de atq", 1, Zone::AtkFlat, "", |e| e.scale = Some(Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain: e.value(1), cap: figures(&e.text)[2] })),
    // 0,05% por 1000 de HP em cada acúmulo, até 2,5%. O escudo dele dá 1 a cada 0,5 s, uns 30 numa entrada;
    // os 50 do limite pedem uma colega que também dê escudo (15 da Fixação e 2 a cada vez).
    (1212, "cada acumulo de desgraca e fortuna concede", 1, Zone::Bonus, "", |e| fortune(e, 30.0)),
    (1212, "cada acumulo de desgraca e fortuna concede", 1, Zone::Bonus, "", |e| {
        fortune(e, 20.0);
        (e.on, e.needs, e.own, e.least) = (Trigger::MANUAL, Status::SHIELD, false, 2);
    }),
];

/// O endereço e os golpes de `alvos > gatilhos`.
pub(crate) fn aim(e: &mut Effect, moves: &[Move], of: &str) {
    let (of, by) = of.split_once('>').unwrap_or((of, ""));
    let keys = |t: &str| pointed(moves, t).map(|m| m.key.clone()).collect::<Vec<_>>();
    e.moves = keys(of);
    if !by.is_empty() {
        e.when = keys(by);
        e.on = pointed(moves, by).fold(Trigger::ALWAYS, |t, m| t.with(m.triggers()));
    }
}

fn extras(d: &ResonatorDetail, buffs: &mut Vec<Buff>, moves: &[Move]) {
    for (k, (_, has, at, zone, of, f)) in EXTRA.iter().filter(|x| x.0 == d.id).enumerate() {
        let found = d.skills.iter().find_map(|s| {
            let t = clean(&s.description);
            let x = crate::text::sentences(&t).into_iter().find(|x| fold(x).contains(has))?;
            Some((s, x))
        });
        let Some((s, text)) = found else { continue };
        let Some(v) = figures(&text).get(*at).copied() else { continue };
        let mut e = Effect::new(*zone, v, &text);
        held(&mut e);
        f(&mut e);
        if !of.is_empty() {
            aim(&mut e, moves, of);
        }
        let src = Group::of(&s.kind).filter(|g| *g != Group::Inherent).map_or(Src::Inherent(1), Src::Skill);
        buffs.push(Buff { id: format!("mais.{k}"), src, label: s.name.clone(), effect: e });
    }
    by_life(d, buffs, moves);
    // "Cada ponto do Bônus de Ruptura de Sintonia de X aumenta o dano total em 0,12%", por acúmulo.
    let strain = d.skills.iter().find_map(|s| {
        let t = clean(&s.description);
        let x = crate::text::sentences(&t).into_iter().find(|x| re!(r"cada ponto d\w+ bonus de ruptura de sintonia .*aumenta").is_match(&fold(x)))?;
        Some((s, x))
    });
    if let Some((s, text)) = strain {
        let gain = figures(&text).last().copied().unwrap_or(0.0);
        let mut e = Effect::new(Zone::Taken, gain, &text);
        e.on = Trigger::MANUAL;
        e.needs = Status::STRAIN;
        e.scale = Some(Scale { from: Zone::Boost, over: 0.0, per: 1.0, gain, cap: 1e3 });
        buffs.push(Buff { id: STRAIN.into(), src: Src::Inherent(1), label: s.name.clone(), effect: e });
    }
}

/// O bônus de quem responde à Tensão de Sintonia. Os acúmulos dependem do time.
pub const STRAIN: &str = "tensao";

/// Golpes cujo multiplicador cresce com o HP, com a taxa numa linha da ficha: "Aumento de Dano de X
/// a cada 1000 de HP Máx.". O limiar e o teto estão no texto.
fn by_life(d: &ResonatorDetail, buffs: &mut Vec<Buff>, moves: &[Move]) {
    for s in &d.skills {
        let t = clean(&s.description);
        let Some(text) = crate::text::sentences(&t).into_iter().find(|x| fold(x).contains("excedente") && fold(x).contains("hp max")) else { continue };
        let [over, _, cap] = figures(&text)[..] else { continue };
        for (k, a) in s.attributes.iter().filter(|a| fold(&a.name).contains("a cada 1000 de hp")).enumerate() {
            let line = re!(r"[^a-z]+").replace_all(&fold(&a.name), " ").to_string();
            let Some(m) = moves.iter().filter(|m| m.name.len() > 4).find(|m| line.contains(re!(r"[^a-z]+").replace_all(&fold(&m.name), " ").trim())) else { continue };
            let sum = |r: &[(u32, u32, f64)]| r.iter().map(|x| x.0 as f64 * x.1 as f64).sum::<f64>();
            let base: f64 = m.rate(10) as f64;
            let Some(more) = a.values.get(9).map(|v| sum(&crate::kit::terms(v))) else { continue };
            if base <= 0.0 {
                continue;
            }
            let gain = more / base * 100.0;
            let mut e = Effect::new(Zone::Mult, gain, &text);
            held(&mut e);
            e.moves = vec![m.key.clone()];
            e.scale = Some(Scale { from: Zone::Hp, over: over / 1000.0, per: 1.0, gain, cap: gain * cap / 1000.0 });
            let src = Group::of(&s.kind).map_or(Src::Inherent(1), Src::Skill);
            buffs.push(Buff { id: format!("vida.{k}"), src, label: s.name.clone(), effect: e });
        }
    }
}

pub fn resonator(d: &ResonatorDetail, buffs: &mut Vec<Buff>, moves: &[Move]) {
    for (_, at, has, of, f) in FIXES.iter().filter(|x| x.0 == d.id) {
        for b in buffs.iter_mut().filter(|b| b.id == *at && fold(&b.effect.text).contains(has)) {
            f(&mut b.effect);
            if !of.is_empty() {
                aim(&mut b.effect, moves, of);
            }
        }
    }
    extras(d, buffs, moves);
    crate::chains::resonator(d, buffs, moves);
    // O texto chama o golpe por um tipo ("o ATQ Básico Ecos Ressonantes") e o jogo conta o dano dele
    // como outro: quem manda é o golpe citado.
    for b in buffs.iter_mut() {
        let e = &mut b.effect;
        if e.kinds != Kinds::default() && !e.moves.is_empty() && !moves.iter().any(|m| e.moves.contains(&m.key) && m.hits.iter().any(|h| h.kinds.has(e.kinds))) {
            e.kinds = Kinds::default();
        }
    }
}

/// Os ajustes que não acharam a frase ou o golpe deles, para conferir as tabelas com a biblioteca de
/// verdade.
pub fn loose(d: &ResonatorDetail, buffs: &[Buff], moves: &[Move]) -> Vec<String> {
    let aimed = |of: &str| of.split('>').all(|t| t.split(',').all(|t| t.trim().is_empty() || pointed(moves, t).next().is_some()));
    let fixes = FIXES.iter().filter(|x| x.0 == d.id && !(x.0 == 1506 && x.1 == "outro.3")).filter(|x| !buffs.iter().any(|b| b.id == x.1 && fold(&b.effect.text).contains(x.2)) || !aimed(x.3)).map(|x| format!("{} \"{}\" {}", x.1, x.2, x.3));
    let mut said = d.skills.iter().flat_map(|s| crate::text::sentences(&clean(&s.description))).map(|x| fold(&x)).collect::<Vec<_>>();
    said.sort();
    let extras = EXTRA.iter().filter(|x| x.0 == d.id).filter(|x| !said.iter().any(|s| s.contains(x.1)) || !aimed(x.4)).map(|x| format!("mais \"{}\" {}", x.1, x.4));
    fixes.chain(extras).chain(crate::chains::loose(d, buffs, moves)).collect()
}

/// Modos que a ficha não chama de "Modo Ressonante".
pub fn modes(id: u32) -> Vec<Mode> {
    let m = |name: &str| Mode { name: name.into(), status: Status::default() };
    match id {
        1506 => vec![m("Absolvição"), m("Confissão")],
        _ => vec![],
    }
}

/// Estados que a pessoa aplica, quando o texto não deixa claro.
pub fn applies(id: u32) -> Option<Status> {
    APPLIES.iter().find(|x| x.0 == id).map(|x| x.1)
}

const APPLIES: &[(u32, Status)] = &[
    // O texto dela ainda está em inglês.
    (1610, Status::BANE),
    // A Chama Helicoidal que ela aplica conta como Estridência.
    (1507, Status::FRAZZLE),
    // Só respondem ao que as colegas infligem: a ficha cita o estado, mas não o aplica.
    (1209, Status(0)),
    (1513, Status(0)),
    // Aumenta o limite de todos os efeitos negativos, mas só inflige Esfoladura.
    (1110, Status::CHAFE),
    // Respondem ao Uníssono, mesmo sem começar um.
    (1512, Status(Status::SHIELD.0 | Status::UNISON.0)),
];

/// Parcelas do multiplicador que a ficha dá por acúmulo gasto: (personagem, golpe, linha da ficha,
/// acúmulos numa rotação cheia). A taxa vem da ficha.
const PER_STACK: &[(u32, &str, &str, u32)] = &[
    (1304, "ela sideral", "adicional por incandescencia", 50),
    (1507, "anoitecer", "adicional por chama", 40),
    (1508, "erradicacao", "por anel de motosserra", 100),
    (1108, "liberacao da lamina", "por lamina forjada", 1),
    (1608, "coda escarlate", "por retumbo", 24),
];

/// Dano de Ruptura que um golpe causa a mais, e que a ficha dá por acerto: (personagem, linha da
/// ficha, nome, acertos, quanto o multiplicador já cresceu, em %).
const EXTRA_HITS: &[(u32, &str, &str, u32, u32)] = &[
    // Dueto Seráfico: 5 instâncias, e mais 10 na Ressonância de Poeira Estelar. O que cada acúmulo de
    // Rastro soma está em [`trail`]; com 30, o Modulation dá os mesmos 240,57% por instância.
    (1210, "bonus de dueto", "Dueto Seráfico: 15 instâncias de Rompimento", 15, 0),
];

/// Golpes que contam como outro tipo de dano numa situação que a rotação sempre tem.
const RETYPE: &[(u32, &str, Kinds)] = &[(1211, "a:raptura : fase", Kinds::LIBERATION)];

/// Golpes "também considerados" de outro tipo: somam o tipo, sem perder o deles.
const ALSO: &[(u32, &str, Kinds)] = &[
    (1507, "h:corte, e:riposta, o:", Kinds::NEGATIVE),
    (1409, "a:aereo", Kinds::NEGATIVE),
    // "Performs a Coordinated Attack": só a frase da habilidade diz, e não o nome na ficha. Vale para o
    // Hino Empíreo (+80%) e para a saída da Youhu.
    (1103, "r:", Kinds::COORD),
    (1105, "r:grou", Kinds::COORD),
    (1204, "r:marcato", Kinds::COORD),
    (1302, "h:golpe de julgamento", Kinds::COORD),
    (1311, "r:ascendente", Kinds::COORD),
    (1312, "r:chuva", Kinds::COORD),
    (1404, "o:", Kinds::COORD),
    (1607, "r:difusao, i:mare", Kinds::COORD),
];

pub fn hits(d: &ResonatorDetail, moves: &mut Vec<Move>) {
    for (_, to, line, n) in PER_STACK.iter().filter(|x| x.0 == d.id) {
        let Some(a) = d.skills.iter().flat_map(|s| &s.attributes).find(|a| fold(&a.name).contains(line)) else { continue };
        let rates: Vec<u32> = a.values.iter().map(|v| (num(v.trim().trim_end_matches('%')) * 100.0).round() as u32).collect();
        for m in moves.iter_mut().filter(|m| fold(&m.name).contains(to)) {
            if let Some(h) = m.hits.last().cloned() {
                m.hits.push(Hit { rates: rates.clone(), n: *n, flat: 0.0, ..h });
            }
        }
    }
    for (_, line, name, n, more) in EXTRA_HITS.iter().filter(|x| x.0 == d.id) {
        let Some((s, a)) = d.skills.iter().find_map(|s| Some((s, s.attributes.iter().find(|a| fold(&a.name).contains(line))?))) else { continue };
        let Some(g) = Group::of(&s.kind) else { continue };
        let rates = a.values.iter().map(|v| (num(v.trim().trim_end_matches('%')) * (100 + more) as f64).round() as u32).collect();
        let element = moves.iter().flat_map(|m| &m.hits).map(|h| h.element).next().unwrap_or(0);
        let i = moves.iter().filter(|m| m.group == g).count();
        let hit = Hit { rates, n: *n, flat: 0.0, element, stat: Stat::Tune, kinds: Kinds::TUNE };
        moves.push(Move { key: format!("{}{i}", g.code()), name: (*name).into(), group: g, hits: vec![hit], kinds: Kinds::TUNE, sure: true, form: false });
    }
    // "O Dueto Seráfico ativa o Estouro Térmico no alvo com base no seu limite máximo de acúmulos."
    if d.id == 1210 {
        let i = moves.iter().filter(|m| m.group == Group::Forte).count();
        let top = crate::negative::ALL.iter().find(|x| x.0 == Status::BURST).map_or(10, |x| x.3);
        let hit = Hit { rates: vec![10_000], n: 1, flat: 0.0, element: 2, stat: Stat::Negative(2, top), kinds: Kinds::NEGATIVE };
        moves.push(Move { key: format!("{}{i}", Group::Forte.code()), name: "Dueto Seráfico: Estouro Térmico".into(), group: Group::Forte, hits: vec![hit], kinds: Kinds::NEGATIVE, sure: true, form: false });
    }
    // "Cada vez que ela aplica Esfoladura, causa uma Mordida Criogênica com multiplicador fixo de 102%."
    let snow = re!(r"mordida criogenica dano com um multiplicador de dano fixo de (\d+(?:[.,]\d+)?)%");
    if let Some((s, v)) = d.skills.iter().find_map(|s| Some((s, num(snow.captures(&fold(&clean(&s.description)))?.get(1)?.as_str())))) {
        if let Some(g) = Group::of(&s.kind) {
            let i = moves.iter().filter(|m| m.group == g).count();
            let hits = vec![crate::negative::fine_snow((v * 100.0).round() as u32)];
            moves.push(Move { key: format!("{}{i}", g.code()), name: format!("{}: Mordida Criogênica", s.name), group: g, hits, kinds: Kinds::NEGATIVE, sure: true, form: false });
        }
    }
    for (_, of, kinds) in ALSO.iter().filter(|x| x.0 == d.id) {
        let keys: Vec<String> = pointed(moves, of).map(|m| m.key.clone()).collect();
        for h in moves.iter_mut().filter(|m| keys.contains(&m.key)).flat_map(|m| &mut m.hits) {
            h.kinds = h.kinds.with(*kinds);
        }
    }
    for (_, of, kinds) in RETYPE.iter().filter(|x| x.0 == d.id) {
        let keys: Vec<String> = pointed(moves, of).map(|m| m.key.clone()).collect();
        for h in moves.iter_mut().filter(|m| keys.contains(&m.key)).flat_map(|m| &mut m.hits) {
            h.kinds = *kinds;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonata_le_o_valor_do_texto() {
        let t = "O lançamento da Liberação de Ressonância concede a todos os Ressonantes da equipe **15%** de Bônus de Dano Térmico e **20%** de Bônus de Dano de Liberação de Ressonância ao conjurador, com duração de **35**s.";
        let v = sonata(18, 5, t);
        assert_eq!(v.iter().map(|e| (e.zone, e.value(1), e.who, e.seconds)).collect::<Vec<_>>(), [(Zone::Bonus, 15.0, Who::Team, Some(35.0)), (Zone::Bonus, 20.0, Who::Me, Some(35.0))]);
        // O jogo mudou o valor: vale o novo. Mudou a frase: vale a leitura comum.
        assert_eq!(sonata(18, 5, &t.replace("15%", "18%"))[0].value(1), 18.0);
        assert_eq!(sonata(18, 5, "O ATQ aumenta em 10%.")[0].zone, Zone::Atk);
    }

    #[test]
    fn regen_que_liga_no_limiar() {
        let v = sonata(14, 5, "Aumenta em 15% o ATQ do Ressonante. Alcançar 250% de Regen. de Energia aumenta em 30% todo o Dano de Atributo do Ressonante.");
        let s = v[1].scale.unwrap();
        assert_eq!((s.value(249.9), s.value(250.0), s.value(300.0)), (0.0, 30.0, 30.0));
    }

    #[test]
    fn frase_que_continua_a_anterior() {
        let mut v = [Effect::new(Zone::Atk, 10.0, "Ao usar a Liberação, o ATQ aumenta em 10%."), Effect::new(Zone::Bonus, 24.0, "O Bônus de Dano da equipe aumenta em 24%."), Effect::new(Zone::Crit, 5.0, "Quando a Intro acerta, a Taxa CRIT aumenta em 5%.")];
        v[0].on = Trigger::LIBERATION;
        v[1].on = Trigger::MANUAL;
        v[2].on = Trigger::MANUAL;
        follow(&mut v);
        assert_eq!((v[1].on, v[2].on), (Trigger::LIBERATION, Trigger::MANUAL));
    }

    #[test]
    fn numeros_da_frase() {
        assert_eq!(figures("Na Fase 2, aumenta em **12.5%/15%**, até 25000 e 1,5%"), [2.0, 12.5, 15.0, 25000.0, 1.5]);
    }
}
