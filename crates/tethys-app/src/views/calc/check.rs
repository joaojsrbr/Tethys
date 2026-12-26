//! Confere o motor contra a planilha da comunidade, com a biblioteca de verdade. Não é teste: é o
//! instrumento para achar o que a conta ainda faz diferente.
//!
//! ```text
//! cargo test -p tethys-app planilha -- --ignored --nocapture
//! TIME=1311,1312,1512 cargo test -p tethys-app planilha -- --ignored --nocapture   (golpe por golpe)
//! CADEIA=1311:6 com o TIME: a mesma conta com ela em S6
//! PLANO=1210:1 com o TIME: a segunda rotação dela, que costuma ser o outro modo
//! cargo test -p tethys-app modos -- --ignored --nocapture   (cada modo, em cada time)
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
    play_as(store, lib, es, lab, ids, m, chain, None)
}

/// A sonata que a linha da planilha cita para `id`, pelas iniciais ("HoSR") ou pelo começo do nome ("Moonlit").
fn set_of(lib: &Library, setup: &str, id: u32) -> Option<u32> {
    let en = |n: &tethys_sync::model::Localized| n.get("en").cloned().unwrap_or_default();
    let name = en(&lib.resonator(id)?.name);
    let last = name.rsplit([' ', ':']).next()?.to_lowercase();
    // "(Denia on RoSM Set)" vale para quem está dentro do parêntese.
    let setup = setup.replace(" on ", " ").replace(['(', ')'], ",");
    let part = setup.split([',', '+', '|']).map(str::trim).find(|p| {
        let w = p.split(' ').next().unwrap_or_default().to_lowercase();
        // "SRover", "ERover", "AeRover": o elemento vem grudado no nome.
        let rover = w.strip_suffix("rover").is_some_and(|x| !x.is_empty() && name.starts_with("Rover") && last.starts_with(x));
        w.len() > 1 && (name.to_lowercase().contains(&w) || last.contains(&w) || (id == 1505 && w == "sk") || rover)
    })?;
    let words: Vec<&str> = part.split([' ', '/', '(', ')']).skip(1).collect();
    lib.sonatas.iter().find(|s| {
        let n = en(&s.name);
        let short: String = n.split(' ').filter_map(|w| w.chars().next()).collect();
        words.iter().any(|w| (w.len() > 1 && *w == short) || (w.len() > 3 && n.starts_with(w)))
    }).map(|s| s.id)
}

/// `plan` = a rotação escolhida para alguém, que decide o modo dela.
#[allow(clippy::too_many_arguments)]
fn play_as(store: &Store, lib: &Library, es: &EchoSystem, lab: &mut Lab, ids: &[u32], m: Option<&MeasuredTeam>, chain: Option<(u32, u8)>, plan: Option<(u32, usize)>) -> Option<Run> {
    let roster = Roster::default();
    let mut people = vec![];
    for id in ids {
        let guides = lab.guides(store, *id);
        let mut d = model::start(lib, Some(es), guides.first(), *id);
        let said = m.and_then(|m| m.members.iter().find(|x| x.id == *id));
        d.chain = said.and_then(|x| x.chain);
        if let Some((_, n)) = chain.filter(|c| c.0 == *id) {
            d.chain = Some(n);
        }
        d.plan = plan.filter(|p| p.0 == *id).map(|p| p.1);
        // A planilha dá a assinatura a todo mundo; "R0" é outra arma.
        let own = store.library.as_ref().and_then(|l| l.resonator(*id)).zip(store.detail(*id)).and_then(|(r, x)| store.signature_weapon(r, &x));
        if said.is_some_and(|x| x.chain.is_some() && x.rank.is_none()) {
            if let Some(w) = guides.first().and_then(|g| g.weapons.iter().find(|w| Some(**w) != own)) {
                d.weapon = Some(*w);
            }
        } else if own.is_some() {
            d.weapon = own;
        }
        // "Chisa S0R1 Moonlit": a sonata que a planilha pôs nela, no lugar da do guia.
        // A Anna da planilha usa o Pacto do Salto Neonluz, e só um guia novo dá o outro.
        if let Some(s) = m.and_then(|m| set_of(lib, &m.setup, *id).or((*id == 1213).then_some(24))) {
            d.slots.iter_mut().for_each(|x| x.sonata = Some(s));
            // O Rover Fotônico só cura, e só liga o Brilho Rejuvenescente, com a quarta constelação. É
            // o do jogador, que a tem completa.
            if *id == 1501 && s == 7 && d.chain.is_none() {
                d.chain = Some(6);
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
        let plan = std::env::var("PLANO").ok().and_then(|c| c.split_once(':').and_then(|(who, n)| Some((who.parse().ok()?, n.parse().ok()?))));
        let run = play_as(&store, &lib, es, &mut lab, &ids, m, chain, plan).expect("time");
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

/// Cada pessoa com modos, em todos os times dela da planilha, com um modo e com o outro. O modo que não
/// é o do time tem de render menos. `QUEM=1210` para uma só.
#[test]
#[ignore]
fn modos() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let only: Option<u32> = std::env::var("QUEM").ok().and_then(|q| q.parse().ok());
    let name = |id: u32| lib.resonator(id).and_then(|r| r.name.get("en")).cloned().unwrap_or_default();
    let mut seen: Vec<Vec<u32>> = vec![];
    for t in &lib.measured {
        let ids = order(&store, &t.members.iter().map(|m| m.id).collect::<Vec<_>>());
        let Some(run) = play(&store, &lib, es, &mut lab, &ids, Some(t), None) else { continue };
        let with_modes: Vec<usize> = (0..ids.len()).filter(|o| run.kits[*o].modes.len() > 1 && only.is_none_or(|id| id == ids[*o])).collect();
        for o in with_modes {
            let id = ids[o];
            let picked = run.members[o].mode;
            let all: Vec<String> = (0..model::choices(None, &run.kits[o]).len())
                .filter_map(|i| {
                    let r = play_as(&store, &lib, es, &mut lab, &ids, Some(t), None, Some((id, i)))?;
                    let m = r.members[o].mode;
                    let n = r.rounds() as f64;
                    Some(format!("{}{} time {} ela {}", if m == picked { "*" } else { " " }, m.and_then(|m| r.kits[o].modes.get(m as usize)).map_or("—", |m| &m.name), mil(r.total() / n), mil(r.dealt()[o] / n)))
                })
                .collect();
            let mut key = ids.clone();
            key.sort_unstable();
            key.push(id);
            if seen.contains(&key) {
                continue;
            }
            println!("{} | {} | planilha {} | {}", name(id), t.members.iter().map(|m| name(m.id)).collect::<Vec<_>>().join(" + "), mil(t.total), all.join(" | "));
            seen.push(key);
        }
    }
}

/// Quanto do dano de uma pessoa sai de cada habilidade e de cada tipo de golpe, em S0 com a assinatura:
/// é assim que as abas da planilha dividem o dano da dona. `TIMES="1210,1509,1209;1610,1508,1110"`, com a
/// pessoa medida na frente.
#[test]
#[ignore]
fn fatias() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let name = |id: u32| lib.resonator(id).and_then(|r| r.name.get("en")).cloned().unwrap_or_default();
    for t in std::env::var("TIMES").unwrap_or_default().split(';') {
        let ids: Vec<u32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let Some(main) = ids.first().copied() else { continue };
        let order = order(&store, &ids);
        let Some(run) = play(&store, &lib, es, &mut lab, &order, None, None) else { continue };
        let at = order.iter().position(|i| *i == main).unwrap_or(0);
        let mut groups: Vec<(String, f64)> = vec![];
        let mut kinds: Vec<(String, f64)> = vec![];
        for s in run.shots.iter().filter(|s| s.owner == at) {
            let v = run.shot(s) * s.laps as f64 / run.rounds() as f64;
            for (list, key) in [(&mut groups, s.key.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').to_string()), (&mut kinds, bits::kinds_name(s.kinds).to_string())] {
                match list.iter_mut().find(|x| x.0 == key) {
                    Some(x) => x.1 += v,
                    None => list.push((key, v)),
                }
            }
        }
        let show = |l: &[(String, f64)]| l.iter().map(|(k, v)| format!("{k} {}", mil(*v))).collect::<Vec<_>>().join(", ");
        println!("## {} | {}{} | total dela {}, do time {}", name(main), ids[1..].iter().map(|i| name(*i)).collect::<Vec<_>>().join(" + "), run.kits[at].modes.get(run.members[at].mode.unwrap_or(9) as usize).map_or(String::new(), |m| format!(" · {}", m.name)), mil(run.dealt()[at] / run.rounds() as f64), mil(run.total() / run.rounds() as f64));
        println!("    {}\n    {}", show(&groups), show(&kinds));
    }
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
    // Na aba da Anna o principal é a primeira colega: "Setup, Slot 1, Anna, Slot 3".
    let mut ids = ids.to_vec();
    if ids.len() > 1 && ids[0] == 1213 {
        ids.swap(0, 1);
    }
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

/// Todo par de pessoas do jogo, com e sem curandeira e em todos os modos: nenhum bônus de outro modo, de
/// estado que ninguém aplica, de colega ausente ou de outra pessoa pode chegar a um golpe.
#[test]
#[ignore]
fn misturas() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let ids: Vec<u32> = lib.resonators.iter().map(|r| r.id).collect();
    let mut draft = |id: u32| {
        let guides = lab.guides(&store, id);
        let mut d = model::start(&lib, Some(es), guides.first(), id);
        d.weapon = lib.resonator(id).zip(store.detail(id)).and_then(|(r, x)| store.signature_weapon(r, &x)).or(d.weapon);
        lab.need(&store, &lib, id, &d);
        Person { id, d, guide: (!guides.is_empty()).then_some(0), guides, mine: false }
    };
    let people: Vec<Person> = ids.iter().map(|id| draft(*id)).collect();
    let roster = Roster::default();
    let healer = people.iter().find(|p| p.id == 1505);
    let mut teams = vec![];
    for (i, a) in people.iter().enumerate() {
        let plans = lab.dex.kits.get(&a.id).map_or(1, |k| model::choices(a.guide(), k).len());
        for b in people.iter().enumerate().filter(|(j, _)| *j != i).map(|x| x.1) {
            for plan in 0..plans {
                for healer in [None, healer.filter(|h| a.id != h.id && b.id != h.id)] {
                    let mut a = a.clone();
                    a.d.plan = Some(plan);
                    let mut all: Vec<Person> = healer.cloned().into_iter().chain([b.clone(), a]).collect();
                    for chain in [0, 6] {
                        all.iter_mut().for_each(|p| p.d.chain = Some(chain));
                        teams.push(model::team_of(&lib, Some(es), &roster, &lab.dex, Enemy::default(), all.iter()));
                    }
                }
            }
        }
    }
    let parts = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let bad: Vec<String> = std::thread::scope(|sc| {
        let (teams, dex) = (&teams, &lab.dex);
        let jobs: Vec<_> = (0..parts)
            .map(|k| {
                sc.spawn(move || {
                    let mut bad = vec![];
                    teams.iter().skip(k).step_by(parts).for_each(|t| wrong(&Run::new(dex, Some(es), t), dex, &mut bad));
                    bad
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    println!("{} times", teams.len());
    let mut count: std::collections::BTreeMap<String, u32> = Default::default();
    bad.into_iter().for_each(|b| *count.entry(b).or_default() += 1);
    count.iter().take(60).for_each(|(b, n)| println!("{n:>5} {b}"));
    assert!(count.is_empty());
}

/// O que não pode acontecer numa conta, em frases.
fn wrong(run: &Run, dex: &tethys_calc::kit::Dex, out: &mut Vec<String>) {
    use tethys_calc::effect::{Status, Trigger, Who};
    let own: Vec<Status> = run.members.iter().map(|m| dex.kits[&m.id].applied(m.mode)).collect();
    let team = own.iter().fold(Status::default(), |a, s| a.with(*s));
    let names = || run.members.iter().map(|m| m.id.to_string()).collect::<Vec<_>>().join("+");
    if !run.total().is_finite() || run.total() <= 0.0 {
        out.push(format!("dano {} em {}", run.total(), names()));
    }
    for s in &run.shots {
        for (i, _) in &s.pieces {
            let (p, e) = (&run.pieces[*i as usize], &run.pieces[*i as usize].effect);
            let mut say = |what: &str| out.push(format!("{what}: {}", p.id));
            if e.mode.is_some_and(|m| run.members[p.owner].mode != Some(m)) {
                say("outro modo");
            }
            if e.who == Who::Me && p.owner != s.owner {
                say("só de quem dá");
            }
            if e.others && p.owner == s.owner {
                say("menos quem dá");
            }
            if e.beside.is_some_and(|id| run.members.iter().all(|m| m.id != id)) {
                say("colega ausente");
            }
            if e.element.is_some_and(|x| x != s.element) {
                say("outro elemento");
            }
            let solo = [Status::MONO, Status::NEGATIVE, Status::TUNE];
            if !e.needs.any() && !solo.contains(&e.needs) {
                let who = if e.who == Who::Next { (p.owner + 1) % own.len() } else { p.owner };
                let has = if e.own && !e.each { own[who] } else { team };
                if !has.has(e.needs) && e.on != Trigger::ALWAYS {
                    say("estado que ninguém aplica");
                }
                if e.each && !own[s.owner].has(e.needs) {
                    say("só de quem aplica");
                }
            }
        }
    }
}

/// A build com que cada pessoa começa e os atributos dela sozinha.
#[test]
#[ignore]
fn fichas() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let es = lib.echo_system.as_ref().expect("sistema de ecos");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    for r in &lib.resonators {
        let guides = lab.guides(&store, r.id);
        let d = model::start(&lib, Some(es), guides.first(), r.id);
        let Some(run) = play_as(&store, &lib, es, &mut lab, &[r.id], None, None, None) else { continue };
        let s = run.sheet(0);
        let mains: Vec<_> = d.slots.iter().map(|s| format!("{}{}", s.cost, s.main.clone().unwrap_or("?".into()))).collect();
        println!("{} {:<16} guia {:<5} {:?} {:?} ATQ {:.0} HP {:.0} DEF {:.0} crít. {:.0}/{:.0} regen. {:.0}", r.id, r.name.get("en").cloned().unwrap_or_default(), guides.len(), run.weapons[0].as_ref().map(|w| w.name.clone()).unwrap_or_default(), mains, s.atk, s.hp, s.def, s.crit as f64 / 100.0, s.crit_dmg as f64 / 100.0, s.er as f64 / 100.0);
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
        println!("== {} {} aplica{:?} modos{:?} portas{:?} inflige{:?}", r.id, r.name.get("en").cloned().unwrap_or_default(), k.applies, k.modes.iter().map(|m| &m.name).collect::<Vec<_>>(), k.gates, k.inflicts);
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

/// O que cada arma e cada sonata virou na conta, com o texto inteiro.
#[test]
#[ignore]
fn armas() {
    let dir = data_dir();
    let store = Store::load(dir.clone());
    let lib = store.library.clone().expect("biblioteca");
    let mut lab = Lab::default();
    lab.sync(&dir, &lib);
    let line = |id: &str, e: &tethys_calc::effect::Effect| println!("  {id} {:?} {} x{} el{:?} k{} {:?} on{} {:?}s need{} own{}", e.zone, e.scale.map_or(e.value(1), |s| s.cap), e.max, e.element, e.kinds.0, e.who, e.on.0, e.seconds, e.needs.0, e.own);
    for w in lib.weapons.iter().filter(|w| w.rarity >= 4) {
        lab.weapon(&store, &lib, w.id);
        let Some(k) = lab.dex.weapons.get(&w.id) else { continue };
        println!("== ARMA {} {}", w.id, k.name);
        for (i, e) in k.effects.iter().enumerate() {
            line(&i.to_string(), e);
        }
    }
    let mut s: Vec<_> = lab.dex.sonatas.values().collect();
    s.sort_by_key(|s| s.id);
    for k in s {
        println!("== SONATA {} {}", k.id, k.name);
        for (i, (p, e)) in k.effects.iter().enumerate() {
            line(&format!("{i} ({p})"), e);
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
