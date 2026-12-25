//! Bônus que uma frase não deixa ler sozinha: sonatas com duas condições na mesma frase, efeitos
//! que olham um atributo de quem usa, e armas em que o texto muda de alvo no meio.
//!
//! Aqui fica só a **estrutura** (parcela, elemento, gatilho, quem recebe) e **qual número** do texto
//! é o valor. O valor continua vindo da fonte. Se o texto mudar de forma (outra quantidade de
//! números), a regra é ignorada e vale a leitura comum.

use crate::effect::{read, Effect, Kinds, Scale, Trigger, Who};
use crate::formula::Zone;
use crate::text::{clean, num, re};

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
        (24, 5) => (4, vec![r(Atk, 0).on(Trigger::OUTRO).secs(3).to(next), r(Atk, 2).on(man).secs(3).to(next)]),
        (25, 5) => (4, vec![r(Atk, 3).on(man).secs(2).to(team)]),
        (26, 5) => (5, vec![r(Bonus, 0).el(5).on(Trigger::BASIC).secs(1).max(2), r(Bonus, 4).kind(Kinds::BASIC).on(Trigger::LIBERATION)]),
        (29, 5) => (3, vec![r(Crit, 0).kind(Kinds::ECHO).on(Trigger::ECHO).secs(2), r(Bonus, 1).el(4).on(Trigger::ECHO).secs(2)]),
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
    let n: Vec<f64> = re!(r"\d+(?:[.,]\d+)?").find_iter(&t).map(|m| num(m.as_str())).collect();
    let Some((_, rules)) = sonata_rules(id, pieces).filter(|(count, _)| *count == n.len()) else { return read(text, false) };
    rules
        .into_iter()
        .map(|x| {
            let mut e = Effect::new(x.zone, n[x.at], &sentence_of(&t, x.at));
            e.element = x.element;
            e.kinds = x.kinds;
            e.on = x.on;
            e.who = x.who;
            e.seconds = x.secs.map(|i| n[i]);
            e.max = x.max.map_or(1, |i| n[i] as u32).max(1);
            if let Some((from, over, per, cap)) = x.scale {
                e.scale = Some(match per {
                    Some(p) => Scale { from, over: over.map_or(0.0, |i| n[i]), per: n[p], gain: n[x.at], cap: n[cap] },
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

/// Os bônus do efeito de uma arma, com os cinco valores de sintonização.
pub fn weapon(id: u32, text: &str) -> Vec<Effect> {
    let mut v = read(text, false);
    for (w, i, zone, who, manual) in WEAPONS {
        if let Some(e) = v.get_mut(i).filter(|e| w == id && e.zone == zone) {
            e.who = who;
            if manual {
                e.on = Trigger::MANUAL;
            }
        }
    }
    // "ignora a RES Voltaica" da Jade Sublime é só do dano de Habilidade.
    if let (21050116, Some(e)) = (id, v.get_mut(2)) {
        e.kinds = Kinds::SKILL;
    }
    // Um bônus que só dura um tempo e não diz o que o liga não vale o tempo todo.
    for e in &mut v {
        if e.on == Trigger::HACK || (e.on.always() && e.seconds.is_some()) {
            e.on = Trigger::MANUAL;
        }
    }
    v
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
}
