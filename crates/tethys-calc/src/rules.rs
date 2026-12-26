//! Bônus que uma frase não deixa ler sozinha: sonatas com duas condições na mesma frase, efeitos
//! que olham um atributo de quem usa, e armas em que o texto muda de alvo no meio.
//!
//! Aqui fica só a **estrutura** (parcela, elemento, gatilho, quem recebe) e **qual número** do texto
//! é o valor. O valor continua vindo da fonte. Se o texto mudar de forma (outra quantidade de
//! números), a regra é ignorada e vale a leitura comum.

use crate::effect::{own_status, read, status_in, Effect, Kinds, Scale, Status, Trigger, Who};
use crate::formula::{Stat, Zone};
use crate::kit::{Buff, Group, Hit, Mode, Move, Src};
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
        (22, 3) => (5, vec![r(Crit, 0).kind(Kinds::HEAVY).on(Trigger::ECHO).secs(1), r(Crit, 2).kind(Kinds::ECHO).on(Trigger::HEAVY).secs(3), r(Bonus, 4).el(2).on(man)]),
        (23, 3) => (3, vec![r(Atk, 0).on(man).secs(2), r(Bonus, 1).kind(Kinds::LIBERATION).on(man).secs(2)]),
        (24, 5) => (4, vec![r(Atk, 0).on(Trigger::OUTRO).secs(3).to(next), r(Atk, 1).on(Trigger::OUTRO).secs(3).to(next).grows(Boost, None, None, 2)]),
        (25, 5) => (4, vec![r(Atk, 3).on(man).secs(2).to(team)]),
        (26, 5) => (5, vec![r(Bonus, 0).el(5).on(Trigger::BASIC).secs(1).max(2), r(Bonus, 4).kind(Kinds::BASIC).on(Trigger::LIBERATION)]),
        (29, 5) => (3, vec![r(Crit, 0).kind(Kinds::ECHO).on(Trigger::ECHO).secs(2), r(Bonus, 1).el(4).on(Trigger::ECHO).secs(2)]),
        (31, 5) => (2, vec![r(Boost, 0).on(man).secs(1).to(team)]),
        (33, 5) => (7, vec![r(Crit, 0).on(man).secs(2), r(Bonus, 1).kind(Kinds::HEAVY).on(man).secs(2), r(Atk, 3).on(man).secs(6).to(team).grows(Er, None, Some(4), 5)]),
        (36, 5) => (3, vec![r(Crit, 0).on(man).secs(2), r(Bonus, 1).el(3).on(man).secs(2)]),
        (37, 5) => (4, vec![r(Bonus, 0).el(3).on(man).secs(1), r(Bonus, 2).el(3).on(man).secs(3).to(next)]),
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
        return v;
    };
    rules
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
        .collect()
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
pub fn wears(resonator: u32, sonata: u32, e: &mut Effect) {
    if (resonator, sonata) == (1608, 19) && fold(&e.text).contains("ter 0 de energia") {
        held(e);
    }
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
    // "ignora a RES Voltaica" da Jade Sublime é só do dano de Habilidade.
    if let (21050116, Some(e)) = (id, v.get_mut(2)) {
        e.kinds = Kinds::SKILL;
    }
    follow(&mut v);
    // Um bônus que só dura um tempo e não diz o que o liga não vale o tempo todo.
    for e in &mut v {
        if e.on == Trigger::HACK || (e.on.always() && e.seconds.is_some()) {
            e.on = Trigger::MANUAL;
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
/// Banhado em Sangue, da Anna, no modo `m`: quem entra só ganha se passar de 100% de Dissonância.
fn bloodied(e: &mut Effect, m: u8) {
    e.on = Trigger::MANUAL;
    e.who = Who::Next;
    e.mode = Some(m);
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
/// "Aumentado para 20%", quando a frase anterior já deu a metade: só para quem aplica `s`.
fn doubled(e: &mut Effect, m: u8, s: Status) {
    e.on = Trigger::OUTRO;
    e.who = Who::Next;
    e.mode = Some(m);
    e.needs = s;
    e.own = true;
    e.values.iter_mut().for_each(|v| *v /= 2.0);
}
/// "Cada 1000 pontos de HP Máx. dá X%, até Y%".
fn per_hp(e: &mut Effect) {
    let gain = e.value(1);
    let cap = figures(&e.text).last().copied().unwrap_or(gain);
    e.scale = Some(Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain, cap });
    held(e);
}
/// "Dano Final": multiplica sozinho, fora da soma dos bônus.
fn last_step(e: &mut Effect) {
    e.zone = Zone::Taken;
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
    (1108, "in1.0", "mordida", "", |e| {
        held(e);
        e.who = Who::Me;
    }),
    (1108, "in1.3", "mordida", "", |e| {
        e.who = Who::Me;
        e.needs = Status::default();
        e.on = Trigger::MANUAL;
    }),
    (1207, "hab-h.0", "", "", held),
    (1608, "hab-r.0", "", "r:", held),
    (1409, "in2.0", "erosao", "", held),
    (1409, "hab-r.0", "erosao", "", held),
    (1409, "hab-r.1", "reduz o intervalo", "", |e| e.on = Trigger::MANUAL),
    (1409, "outro.0", "estados negativos", "", leaving),
    (1306, "outro.1", "", "", held),
    (1410, "hab-h.0", "10 vezes", "", held),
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
    (1209, "hab-h.0", "", "", held),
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
    (1210, "in2.0", "", "", |e| {
        in_mode(e, 0);
        e.who = Who::Me;
    }),
    (1210, "in2.1", "", "r:final", |e| in_mode(e, 0)),
    (1210, "in2.2", "", "", |e| {
        in_mode(e, 1);
        e.who = Who::Me;
    }),
    (1210, "in2.3", "", "r:final", |e| in_mode(e, 1)),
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
    (1412, "hab-h.2", "30%", "h:runic, h:verdadeiro", |e| stacks(e, 2)),
    (1211, "hab-r.0", "", "", held),
    (1211, "in1.0", "", "", |e| in_mode(e, 0)),
    (1211, "hab-h.0", "50%", "a:raptura : fase", held),
    (1211, "outro.1", "", "", |e| {
        leaving(e);
        e.mode = Some(1);
    }),
    (1211, "outro.2", "tensao", "", |e| {
        e.mode = Some(1);
        e.needs = Status::STRAIN;
        e.own = true;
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
    (1511, "in2.0", "", "", held),
    (1511, "in2.2", "", "", held),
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
    (1110, "outro.2", "", "", |e| {
        e.needs = Status::NEGATIVE;
        e.own = true;
    }),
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
    (1513, "hab-h.0", "atq", "", shared),
    (1513, "hab-h.1", "", "", |e| e.on = Trigger::MANUAL),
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
    (1211, "cada nucleo sombrio consumido", 0, Zone::Mult, "e:banir fase 2", |e| e.max = 3),
    (1510, "reescrito nas margens do inverno em 25%", 0, Zone::Mult, "r:", |e| e.max = 3),
    (1211, "ganham 10 de bonus de ruptura", 0, Zone::Boost, "", |e| {
        shared(e);
        e.mode = Some(1);
    }),
    // Depende da Taxa de Acúmulo de Dissonância de cada um, que a ficha não dá: a pessoa liga.
    (1211, "cada 10% que excede aumenta o bonus de ruptura", 3, Zone::Boost, "", |e| {
        e.on = Trigger::MANUAL;
        e.who = Who::Team;
    }),
    // Lucy também o ganha: é de quem aplica o Hack.
    (1308, "quando um ressonante da equipe causa hack: oscilacao", 0, Zone::Boost, "", |e| {
        shared(e);
        e.on = Trigger::MANUAL;
        e.needs = Status::HACK;
        e.each = true;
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
    // 50 acúmulos de 0,05% por 1000 de HP, cada um até 2,5%.
    (1212, "desgraca e fortuna pode ter ate", 0, Zone::Bonus, "", |e| {
        let n = figures(&e.text);
        if let [max, .., gain, cap] = n[..] {
            e.element = Some(2);
            e.scale = Some(Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain: gain * max, cap: cap * max });
        }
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
}

/// Os ajustes que não acharam a frase ou o golpe deles, para conferir as tabelas com a biblioteca de
/// verdade.
pub fn loose(d: &ResonatorDetail, buffs: &[Buff], moves: &[Move]) -> Vec<String> {
    let aimed = |of: &str| of.split('>').all(|t| t.split(',').all(|t| t.trim().is_empty() || pointed(moves, t).next().is_some()));
    let fixes = FIXES.iter().filter(|x| x.0 == d.id).filter(|x| !buffs.iter().any(|b| b.id == x.1 && fold(&b.effect.text).contains(x.2)) || !aimed(x.3)).map(|x| format!("{} \"{}\" {}", x.1, x.2, x.3));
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
    // A Chama Helicoidal que ela aplica conta como Estridência.
    (1507, Status::FRAZZLE),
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
    // Dueto Seráfico na Ressonância de Poeira Estelar: 10 instâncias, com os 30 acúmulos de Rastro de
    // Rompimento (4% cada). O Modulation dá os mesmos 240,57% por instância.
    (1210, "bonus de dueto", "Dueto Seráfico: 10 instâncias de Rompimento", 10, 120),
];

/// Golpes que contam como outro tipo de dano numa situação que a rotação sempre tem.
const RETYPE: &[(u32, &str, Kinds)] = &[(1211, "a:raptura : fase", Kinds::LIBERATION)];

/// Golpes "também considerados" dano de um efeito negativo: somam o tipo, sem perder o deles.
const ALSO: &[(u32, &str)] = &[(1507, "h:corte, e:riposta, o:"), (1409, "a:aereo")];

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
    // "Cada vez que ela aplica Esfoladura, causa uma Mordida Criogênica com multiplicador fixo de 102%."
    let snow = re!(r"mordida criogenica dano com um multiplicador de dano fixo de (\d+(?:[.,]\d+)?)%");
    if let Some((s, v)) = d.skills.iter().find_map(|s| Some((s, num(snow.captures(&fold(&clean(&s.description)))?.get(1)?.as_str())))) {
        if let Some(g) = Group::of(&s.kind) {
            let i = moves.iter().filter(|m| m.group == g).count();
            let hits = vec![crate::negative::fine_snow((v * 100.0).round() as u32)];
            moves.push(Move { key: format!("{}{i}", g.code()), name: format!("{}: Mordida Criogênica", s.name), group: g, hits, kinds: Kinds::NEGATIVE, sure: true, form: false });
        }
    }
    for (_, of) in ALSO.iter().filter(|x| x.0 == d.id) {
        let keys: Vec<String> = pointed(moves, of).map(|m| m.key.clone()).collect();
        for h in moves.iter_mut().filter(|m| keys.contains(&m.key)).flat_map(|m| &mut m.hits) {
            h.kinds = h.kinds.with(Kinds::NEGATIVE);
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
