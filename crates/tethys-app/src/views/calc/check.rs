//! Confere o motor contra a planilha da comunidade, com a biblioteca de verdade. Não é teste: é o
//! instrumento para achar o que a conta ainda faz diferente.
//!
//! ```text
//! cargo test -p tethys-app planilha -- --ignored --nocapture
//! TIME=1311,1312,1512 cargo test -p tethys-app planilha -- --ignored --nocapture   (golpe por golpe)
//! CADEIA=1311:6 com o TIME: a mesma conta com ela em S6
//! ```
//!
//! Joga cada time com as premissas que a planilha declara: nível 90, habilidades no 10, a primeira
//! build do guia mais curtido e 17 sorteios bons por pessoa.

use super::super::teams::{self, SavedTeam};
use super::bits;
use super::model::{self, Lab, Person};
use crate::app::Store;
use crate::roster::Roster;
use tethys_calc::effect::Kinds;
use tethys_calc::formula::{Enemy, Stat};
use tethys_calc::kit::Kit;
use tethys_calc::run::Run;
use tethys_sync::model::{EchoSystem, Library, MeasuredTeam};

/// O bônus de tipo de golpe em que a pessoa mais bate.
fn kind_key(run: &Run, o: usize) -> &'static str {
    let mut w = [("17%", Kinds::BASIC, 0.0), ("18%", Kinds::HEAVY, 0.0), ("19%", Kinds::LIBERATION, 0.0), ("14%", Kinds::SKILL, 0.0)];
    for s in run.shots.iter().filter(|s| s.owner == o) {
        for x in &mut w {
            if s.kinds.has(x.1) {
                x.2 += run.shot(s);
            }
        }
    }
    w.iter().max_by(|a, b| a.2.total_cmp(&b.2)).map_or("17%", |x| x.0)
}

/// Os 17 sorteios da planilha: 5 de taxa, 5 de dano crít., 2 de regen., 2 do atributo, 2 do tipo, 1 fixo.
fn sheet_subs(kit: &Kit, kind: &str, i: usize) -> Vec<(String, f64)> {
    let (pct, flat, v) = match kit.main_stat() {
        Stat::Hp => ("10002%", "10002", 430.0),
        Stat::Def => ("10010%", "10010", 50.0),
        Stat::Atk | Stat::Tune | Stat::Steady | Stat::Negative(..) => ("10007%", "10007", 40.0),
    };
    let mut s = vec![("8%".to_string(), 7.5), ("9%".to_string(), 15.0)];
    match i {
        0 | 1 => s.extend([("11%".to_string(), 9.2), (pct.to_string(), 8.6), (kind.to_string(), 8.6)]),
        2 => s.push((flat.to_string(), v)),
        _ => {}
    }
    s
}

fn play(store: &Store, lib: &Library, es: &EchoSystem, lab: &mut Lab, ids: &[u32], m: Option<&MeasuredTeam>, chain: Option<(u32, u8)>) -> Option<Run> {
    let roster = Roster::default();
    let mut people = vec![];
    for id in ids {
        let guides = lab.guides(store, *id);
        let mut d = model::fresh(lib, Some(es), guides.first());
        let said = m.and_then(|m| m.members.iter().find(|x| x.id == *id));
        d.chain = said.and_then(|x| x.chain);
        if let Some((_, n)) = chain.filter(|c| c.0 == *id) {
            d.chain = Some(n);
        }
        // "R0" é a arma que não é a assinatura.
        if said.is_some_and(|x| x.chain.is_some() && x.rank.is_none()) {
            if let Some(w) = guides.first().and_then(|g| g.weapons.get(1)) {
                d.weapon = Some(*w);
            }
        }
        let p = Person { id: *id, d, guide: (!guides.is_empty()).then_some(0), guides, mine: false };
        lab.need(store, lib, *id, &p.d);
        people.push(p);
    }
    let mut team = model::team_of(lib, Some(es), &roster, &lab.dex, Enemy::default(), people.iter());
    if team.members.len() != ids.len() {
        return None;
    }
    let first = Run::new(&lab.dex, Some(es), &team);
    for (o, m) in team.members.iter_mut().enumerate() {
        let kind = kind_key(&first, o);
        for (i, e) in m.echoes.iter_mut().enumerate() {
            e.subs = sheet_subs(&lab.dex.kits[&m.id], kind, i);
        }
    }
    // Como a planilha: o eco de custo 4 é de Taxa ou de Dano crít., o que render mais.
    let mut best = Run::new(&lab.dex, Some(es), &team);
    for o in 0..team.members.len() {
        for key in ["8%", "9%"] {
            let mut t = team.clone();
            if let Some(e) = t.members[o].echoes.iter_mut().find(|e| e.cost == 4 && matches!(e.main.as_deref(), Some("8%" | "9%"))) {
                e.main = Some(key.into());
                let run = Run::new(&lab.dex, Some(es), &t);
                if run.total() > best.total() {
                    (best, team) = (run, t);
                }
            }
        }
    }
    Some(best)
}

fn mil(v: f64) -> String {
    format!("{:.0}", v / 1000.0)
}

/// A pasta com a biblioteca: a do app, ou a de `DADOS`.
fn data_dir() -> std::path::PathBuf {
    std::env::var_os("DADOS").map_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/app"), Into::into)
}

#[test]
#[ignore]
fn planilha() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let name = |id: u32| lib.resonator(id).and_then(|r| r.name.get("en")).cloned().unwrap_or_default();
    if let Ok(want) = std::env::var("TIME") {
        let ids: Vec<u32> = want.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let m = lib.measured.iter().filter(|t| t.members.iter().all(|m| ids.contains(&m.id))).min_by_key(|t| t.members.iter().map(|m| m.chain.unwrap_or(0)).sum::<u8>());
        let ids = order(&store, &ids);
        let chain = std::env::var("CADEIA").ok().and_then(|c| c.split_once(':').and_then(|(who, n)| Some((who.parse().ok()?, n.parse().ok()?))));
        let run = play(&store, &lib, es, &mut lab, &ids, m, chain).expect("time");
        println!("planilha: {:?}", m.map(|m| (mil(m.total), &m.setup)));
        detail(&run, &name);
        return;
    }
    let mut all: Vec<(f64, String)> = vec![];
    for t in &lib.measured {
        let ids = order(&store, &t.members.iter().map(|m| m.id).collect::<Vec<_>>());
        let Some(run) = play(&store, &lib, es, &mut lab, &ids, Some(t), None) else { continue };
        let ours = run.total() / run.rounds() as f64;
        if std::env::var("LINHAS").is_ok() {
            let d = run.dealt();
            println!("J\t{}\t{}\t{}", t.total, t.setup, ids.iter().enumerate().map(|(o, id)| format!("{}={:.0}", name(*id), d[o] / run.rounds() as f64)).collect::<Vec<_>>().join("\t"));
            for (o, id) in ids.iter().enumerate() {
                let mut by: Vec<(&str, f64)> = vec![];
                for s in run.shots.iter().filter(|s| s.owner == o) {
                    let g = s.key.trim_end_matches(|c: char| c.is_ascii_digit());
                    let v = run.shot(s) * s.laps as f64 / run.rounds() as f64;
                    match by.iter_mut().find(|x| x.0 == g) {
                        Some(x) => x.1 += v,
                        None => by.push((g, v)),
                    }
                }
                println!("K\t{}\t{}", name(*id), by.iter().map(|(g, v)| format!("{g}={v:.0}")).collect::<Vec<_>>().join("\t"));
            }
            continue;
        }
        let dealt = run.dealt();
        let who = ids.iter().enumerate().map(|(o, id)| format!("{} {}", name(*id), mil(dealt[o] / run.rounds() as f64))).collect::<Vec<_>>().join(" + ");
        all.push((ours / t.total, format!("{:>5} / {:>5}  {who}   [{}]", mil(ours), mil(t.total), t.setup)));
    }
    if all.is_empty() {
        return;
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (r, s) in &all {
        println!("{r:.2}  {s}");
    }
    let n = all.len();
    let near = |lo: f64, hi: f64| all.iter().filter(|x| x.0 >= lo && x.0 <= hi).count() * 100 / n.max(1);
    println!("\n{n} times · metade abaixo de {:.2} · 10% abaixo de {:.2} · 10% acima de {:.2} · {}% entre 0,8 e 1,25", all[n / 2].0, all[n / 10].0, all[n * 9 / 10].0, near(0.8, 1.25));
}

/// Quanto cada constelação rende a quem é a dona da aba, de S0 a S6, no melhor time dela da planilha.
#[test]
#[ignore]
fn cadeias() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let mut pages: Vec<u32> = lib.measured.iter().map(|t| t.page).collect();
    pages.sort_unstable();
    pages.dedup();
    for page in pages {
        let teams: Vec<&MeasuredTeam> = lib.measured.iter().filter(|t| t.page == page).collect();
        // A dona da aba está em todos os times dela.
        let Some(main) = teams[0].members.iter().map(|m| m.id).find(|id| teams.iter().all(|t| t.members.iter().any(|m| m.id == *id))) else { continue };
        let Some(t) = teams.iter().filter(|t| t.members.iter().all(|m| m.id == main || m.chain.unwrap_or(0) == 0)).max_by(|a, b| a.total.total_cmp(&b.total)).or(teams.first()) else { continue };
        let ids = order(&store, &t.members.iter().map(|m| m.id).collect::<Vec<_>>());
        let at = ids.iter().position(|i| *i == main).unwrap_or(0);
        let own: Vec<String> = (0..=6).filter_map(|c| play(&store, &lib, es, &mut lab, &ids, Some(t), Some((main, c)))).map(|r| format!("{:.0}", r.dealt()[at] / r.rounds() as f64)).collect();
        println!("C\t{page}\t{main}\t{}\t{}\t{}", lib.resonator(main).and_then(|r| r.name.get("en")).cloned().unwrap_or_default(), t.setup, own.join("\t"));
    }
}

/// Quem cura entra primeiro, quem carrega o dano por último.
fn order(store: &Store, ids: &[u32]) -> Vec<u32> {
    let at = |i: usize| ids.get(i).copied();
    let t = SavedTeam { main: at(0), mates: [at(1), at(2)], ..Default::default() };
    t.order(teams::ranks(store, &t)).into_iter().filter_map(|i| t.slot(i)).collect()
}

fn detail(run: &Run, name: &dyn Fn(u32) -> String) {
    for (o, m) in run.members.iter().enumerate() {
        let s = run.sheet(o);
        println!("{} S{} arma {:?}: ATQ {:.0} HP {:.0} crít. {:.1}/{:.1} regen. {:.1}", name(m.id), m.chain, run.weapons[o].as_ref().map(|w| &w.name), s.atk, s.hp, s.crit as f64 / 100.0, s.crit_dmg as f64 / 100.0, s.er as f64 / 100.0);
    }
    let last = run.laps.last().expect("rotação");
    for s in &run.steps[last.steps.clone()] {
        println!("  {:<10} {:<8} {:<62} x{} {:>6}", name(run.members[s.owner].id), s.key, s.name, s.times, mil(run.step_total(s)));
        if std::env::var("GOLPE").is_ok() {
            for x in &run.shots[s.shots.clone()] {
                let f = run.factors(x);
                println!("        taxa {:.0}% ATQ {:.0} bônus {:.2} amp {:.2} mult {:.2} crít {:.2}/{:.2} def {:.3} res {:.2} sofre {:.2} {:?}", x.hits.iter().map(|h| h.0 * h.2).sum::<u32>() as f64 / 100.0, f.attr, f.bonus, f.amp, f.mult, f.crit, f.crit_dmg, f.def, f.res, f.taken, x.kinds);
            }
        }
    }
    println!("por rotação: {} · {:?}", mil(run.total() / run.rounds() as f64), run.dealt().iter().map(|d| mil(d / run.rounds() as f64)).collect::<Vec<_>>());
    for (i, p) in run.pieces.iter().enumerate().filter(|(_, p)| p.key.is_none()) {
        let used = run.shots.iter().any(|s| s.pieces.iter().any(|x| x.0 as usize == i));
        let state = if p.off() { "igual" } else if p.waiting() { "MÃO" } else if used { "ok" } else { "nunca" };
        let e = &p.effect;
        println!("  [{state:<5}] {:<14} {:?} {} x{} el{:?} k{:?} {:?} on{:?} {:?}s mv{:?} when{:?} | {}", p.id, e.zone, p.value, e.max, e.element, e.kinds.0, e.who, e.on.0, e.seconds, e.moves, e.when, e.text.chars().take(150).collect::<String>());
    }
}

/// Os golpes de cada pessoa e a sequência que o guia dela vira.
#[test]
#[ignore]
fn sequencias() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let only: Vec<u32> = std::env::var("QUEM").map(|q| q.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    for r in lib.resonators.iter().filter(|r| only.is_empty() || only.contains(&r.id)) {
        let guides = lab.guides(&store, r.id);
        lab.need(&store, &lib, r.id, &Default::default());
        let Some(k) = lab.dex.kits.get(&r.id) else { continue };
        println!("== {} {}", r.id, r.name.get("en").cloned().unwrap_or_default());
        let moves: Vec<String> = k.moves.iter().map(|m| format!("{}|{}|{}%{:?}", m.key, m.name, m.rate(10) / 100, m.kinds.0)).collect();
        println!("  {}", moves.join(" ; "));
        println!("  modos {:?} aplica {:?} {}", k.modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), k.applies, tethys_calc::routes::broken(r.id, k).join(" / "));
        if let Some(d) = store.detail(r.id) {
            for x in tethys_calc::rules::loose(&d, &k.buffs, &k.moves) {
                println!("  SOLTO {} {x}", r.id);
            }
        }
        for c in guides.first().map(|g| g.combos.as_slice()).unwrap_or_default() {
            let s: Vec<String> = c.steps.iter().map(|s| format!("{:?}{}{}{}", s.act, if s.enhanced { "+" } else { "" }, if s.hold { "H" } else { "" }, if s.n > 1 { format!("x{}", s.n) } else { String::new() })).collect();
            println!("  > {}", s.join(" "));
            println!("  = {}", k.route(&c.steps).iter().map(|(k, n)| if *n > 1 { format!("{k}x{n}") } else { k.clone() }).collect::<Vec<_>>().join(" "));
        }
    }
}

/// Cada golpe fora da rotação, para pôr ao lado de outra calculadora: nível 90, habilidades no 10, sem
/// eco e sem time. `QUEM="1506:Luminous Hymn;1311:"` (id e a arma, pelo nome em inglês).
#[test]
#[ignore]
fn golpes() {
    use tethys_calc::run::{Member, Team};
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    for q in std::env::var("QUEM").unwrap_or_default().split(';') {
        let (id, weapon) = q.split_once(':').unwrap_or((q, ""));
        let Ok(id) = id.trim().parse::<u32>() else { continue };
        let weapon = lib.weapons.iter().find(|w| !weapon.is_empty() && w.name.get("en").is_some_and(|n| n.eq_ignore_ascii_case(weapon.trim()))).map(|w| w.id);
        lab.need(&store, &lib, id, &super::draft::Draft { weapon, ..Default::default() });
        let team = Team { members: vec![Member { weapon, ..Member::new(id) }], enemy: Enemy::default(), ..Default::default() };
        let run = Run::new(&lab.dex, None, &team);
        let (s, b) = (run.sheet(0), run.bases[0]);
        println!("== {id} arma {weapon:?} base {:.0}/{:.0}/{:.0} ATQ {:.0} HP {:.0} DEF {:.0} crít. {}/{}", b.atk, b.hp, b.def, s.atk, s.hp, s.def, s.crit, s.crit_dmg);
        for m in &run.kits[0].moves {
            let shots = run.still(0, &m.key);
            let sum = shots.iter().map(|x| run.span(x)).fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
            if sum.0 > 0.0 {
                println!("{}\t{:.0}\t{:.0}\t{}\t{}", m.key, sum.0, sum.1, m.name, shots.iter().map(|x| format!("{}/{}", bits::kinds_name(x.kinds), x.element)).collect::<Vec<_>>().join(" + "));
            }
        }
    }
}

/// O que cada constelação virou na conta, com a frase inteira.
#[test]
#[ignore]
fn elos() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    for r in &lib.resonators {
        lab.need(&store, &lib, r.id, &Default::default());
        let Some(k) = lab.dex.kits.get(&r.id) else { continue };
        println!("== {} {}", r.id, r.name.get("en").cloned().unwrap_or_default());
        for b in k.buffs.iter().filter(|b| std::env::var("BASE").is_ok() || matches!(b.src, tethys_calc::kit::Src::Chain(_))) {
            let e = &b.effect;
            println!("  {} [{}] {:?} {} x{} el{:?} k{} {:?} {:?}s need{:?} own{} modo{:?} mv{:?} when{:?} | {}", b.id, if e.on == tethys_calc::effect::Trigger::MANUAL { "MAO" } else { "ok" }, e.zone, e.scale.map_or(e.value(1), |s| s.cap), e.max, e.element, e.kinds.0, e.who, e.seconds, e.needs, e.own, e.mode, e.moves, e.when, e.text.replace('\n', " "));
        }
        if let Some(d) = store.detail(r.id) {
            for s in d.skills.iter().filter(|_| std::env::var("BASE").is_ok()) {
                println!("  * {} | {}", s.kind, tethys_calc::text::clean(&s.description).replace('\n', " / "));
            }
            for c in &d.chain {
                println!("  # {} {}", c.index, tethys_calc::text::clean(&c.description).replace('\n', " / "));
            }
        }
    }
}

/// Os bônus que a leitura deixou na mão da pessoa, com a frase.
#[test]
#[ignore]
fn desligados() {
    use tethys_calc::effect::{Effect, Trigger};
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let line = |id: &str, e: &Effect| println!("  {id} {:?} {} x{} el{:?} k{} {:?} {:?}s | {}", e.zone, e.scale.map_or(e.value(1), |s| s.cap), e.max, e.element, e.kinds.0, e.who, e.seconds, e.text.chars().take(330).collect::<String>().replace('\n', " "));
    for r in &lib.resonators {
        lab.need(&store, &lib, r.id, &Default::default());
        let Some(k) = lab.dex.kits.get(&r.id) else { continue };
        println!("== {} {}", r.id, r.name.get("en").cloned().unwrap_or_default());
        for b in k.buffs.iter().filter(|b| b.effect.on == Trigger::MANUAL && !matches!(b.src, tethys_calc::kit::Src::Chain(_))) {
            line(&b.id, &b.effect);
        }
    }
    for w in lib.weapons.iter().filter(|w| w.rarity >= 4) {
        lab.weapon(&store, &lib, w.id);
        let Some(k) = lab.dex.weapons.get(&w.id) else { continue };
        for (i, e) in k.effects.iter().enumerate().filter(|(_, e)| e.on == Trigger::MANUAL) {
            line(&format!("ARMA {} {} {i}", w.id, k.name), e);
        }
    }
    let mut s: Vec<_> = lab.dex.sonatas.values().collect();
    s.sort_by_key(|s| s.id);
    for k in s {
        for (i, (p, e)) in k.effects.iter().enumerate().filter(|(_, (_, e))| e.on == Trigger::MANUAL) {
            line(&format!("SONATA {} {} {i} ({p})", k.id, k.name), e);
        }
    }
}
