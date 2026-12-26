//! O que mexer para render mais: sorteios, atributos principais e o teto de cada eco.

use crate::run::{echo_value, Delta, Run};
use tethys_sync::model::{EchoStat, EchoSystem};

/// Atributos que um eco nunca repete entre os sorteios.
pub const SUBS: usize = 5;

/// Os atributos de um eco como mudanças: principal, fixo e sorteios.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub main: Option<(String, f64)>,
    pub subs: Vec<(String, f64)>,
}

impl Plan {
    fn deltas(&self) -> impl Iterator<Item = Delta> + '_ {
        self.main.iter().chain(&self.subs).filter_map(|(k, v)| Delta::of_key(k, *v))
    }
}

fn top(st: &EchoStat) -> f64 {
    st.rolls.last().copied().unwrap_or(0.0)
}

/// O que há hoje no encaixe `i` de `who`.
pub fn current(run: &Run, es: &EchoSystem, who: usize, i: usize) -> Plan {
    let Some(e) = run.members[who].echoes.get(i) else { return Plan::default() };
    let main = e.main.as_ref().and_then(|k| es.cost(e.cost)?.stats.iter().find(|s| s.key == *k)).map(|s| (s.key.clone(), echo_value(es, s, e.level)));
    Plan { main, subs: e.subs.clone() }
}

/// Total do time com os encaixes trocados pelos planos dados.
pub fn total_with_plans(run: &Run, es: &EchoSystem, who: usize, plans: &[(usize, Plan)]) -> f64 {
    let mut d: Vec<Delta> = vec![];
    for (i, p) in plans {
        d.extend(current(run, es, who, *i).deltas().map(Delta::minus));
        d.extend(p.deltas());
    }
    run.total_with(who, &d)
}

/// Quanto o total muda se o sorteio `key` do encaixe `i` valer `value` (`0.0` = sem ele).
pub fn sub_gain(run: &Run, es: &EchoSystem, who: usize, i: usize, key: &str, value: f64) -> f64 {
    let mut p = current(run, es, who, i);
    match p.subs.iter_mut().find(|s| s.0 == key) {
        Some(s) => s.1 = value,
        None => p.subs.push((key.into(), value)),
    }
    total_with_plans(run, es, who, &[(i, p)]) - run.total()
}

/// Quanto o total muda com outro atributo principal no encaixe `i`.
pub fn main_gain(run: &Run, es: &EchoSystem, who: usize, i: usize, st: &EchoStat) -> f64 {
    let level = run.members[who].echoes.get(i).map_or(es.max_level, |e| e.level);
    let mut p = current(run, es, who, i);
    p.main = Some((st.key.clone(), echo_value(es, st, level)));
    total_with_plans(run, es, who, &[(i, p)]) - run.total()
}

/// Os cinco sorteios que mais rendem no encaixe `i`, cada um no valor máximo.
pub fn best_subs(run: &Run, es: &EchoSystem, who: usize, i: usize) -> Vec<(String, f64)> {
    let mut p = Plan { subs: vec![], ..current(run, es, who, i) };
    grow(run, es, who, i, &mut p, &[]);
    p.subs
}

/// Completa um plano com o sorteio que mais rende, um de cada vez.
fn grow(run: &Run, es: &EchoSystem, who: usize, i: usize, p: &mut Plan, others: &[(usize, Plan)]) {
    while p.subs.len() < SUBS.min(es.subs.len()) {
        let best = es
            .subs
            .iter()
            .filter(|s| !p.subs.iter().any(|x| x.0 == s.key))
            .map(|s| {
                let mut q = p.clone();
                q.subs.push((s.key.clone(), top(s)));
                let mut plans = others.to_vec();
                plans.push((i, q));
                (s, total_with_plans(run, es, who, &plans))
            })
            // Empate (nenhum rende): fica o primeiro da ordem do jogo.
            .fold(None::<(&EchoStat, f64)>, |a, b| if a.is_some_and(|a| a.1 >= b.1) { a } else { Some(b) });
        let Some((s, _)) = best else { break };
        p.subs.push((s.key.clone(), top(s)));
    }
}

/// Os cinco ecos com os melhores principais e os melhores sorteios, todos no máximo. É o teto da
/// build com estas sonatas e estes custos: ninguém tem, mas diz quanto ainda dá para subir.
pub fn perfect(run: &Run, es: &EchoSystem, who: usize) -> (Vec<(usize, Plan)>, f64) {
    let n = run.members[who].echoes.len();
    let mut plans: Vec<(usize, Plan)> = (0..n).map(|i| (i, Plan { subs: vec![], ..current(run, es, who, i) })).collect();
    for i in 0..n {
        plans[i].1 = best_echo(run, es, who, i, &plans);
    }
    // Segunda volta: agora cada eco já conhece os outros quatro.
    let mut total = total_with_plans(run, es, who, &plans);
    for _ in 0..3 {
        for i in 0..n {
            let p = best_echo(run, es, who, i, &plans);
            let old = std::mem::replace(&mut plans[i].1, p);
            let t = total_with_plans(run, es, who, &plans);
            if t < total {
                plans[i].1 = old;
            }
        }
        let t = total_with_plans(run, es, who, &plans);
        if t <= total + 0.5 {
            break;
        }
        total = t;
    }
    let t = total_with_plans(run, es, who, &plans);
    (plans, t)
}

fn best_echo(run: &Run, es: &EchoSystem, who: usize, i: usize, plans: &[(usize, Plan)]) -> Plan {
    let others: Vec<_> = plans.iter().filter(|(j, _)| *j != i).cloned().collect();
    let cost = run.members[who].echoes[i].cost;
    let mut best: Option<(Plan, f64)> = None;
    for st in es.cost(cost).map(|c| c.stats.as_slice()).unwrap_or_default() {
        let mut p = Plan { main: Some((st.key.clone(), echo_value(es, st, es.max_level))), subs: vec![] };
        grow(run, es, who, i, &mut p, &others);
        let mut all = others.clone();
        all.push((i, p.clone()));
        let t = total_with_plans(run, es, who, &all);
        if best.as_ref().is_none_or(|b| t > b.1) {
            best = Some((p, t));
        }
    }
    best.map(|b| b.0).unwrap_or_else(|| plans.iter().find(|p| p.0 == i).map(|p| p.1.clone()).unwrap_or_default())
}

/// Total do time se `who` não tivesse nenhum atributo de eco (as sonatas continuam).
pub fn bare(run: &Run, who: usize) -> f64 {
    let d: Vec<Delta> = run
        .pieces
        .iter()
        .filter(|p| p.owner == who && matches!(p.src, crate::kit::Src::Echo(_)) && !p.off())
        .filter_map(|p| Delta::of_key(p.key.as_deref()?, p.value).map(Delta::minus))
        .collect();
    run.total_with(who, &d)
}
