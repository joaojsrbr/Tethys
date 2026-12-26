//! Testes das regras que dependem de quem está no time: modos, estados e bônus de colega. Usam os textos
//! do jogo, para a leitura e a conta serem conferidas juntas.

use crate::effect::{Effect, Kinds, Status, Trigger, Who};
use crate::formula::{Enemy, Stat, Zone};
use crate::kit::{Buff, Curve, Dex, Group, Hit, Kit, Move, Src};
use crate::rules;
use crate::run::{Member, Run, Team};
use std::sync::Arc;
use tethys_sync::model::{DamageRow, ResonatorDetail, Skill, SkillAttribute};

const ENTRE_AS_ESTRELAS: &str = "No **Modo Ressonante: Rompimento de Sintonia**, quando os Ressonantes da equipe infligem Rompimento de Sintonia: Oscilação ou causam **Dano de Rompimento de Sintonia**, o Dano CRIT de Aemeath aumenta em 20%, até 3 vezes. Cada Ressonante só pode ativar este efeito uma vez.
Com 3 acúmulos, o Dano da Liberação de Ressonância **Édito da Queda Celestial: Final** é amplificado em 25%.
Ressonantes que entrarem na equipe ou a troca do Modo Ressonante reiniciam este efeito.

No **Modo Ressonante: Estouro Térmico**, quando os Ressonantes da equipe infligem Estouro Térmico, o Dano CRIT de Aemeath aumenta em 30%, até 2 vezes. Cada Ressonante só pode ativar este efeito uma vez.
Com 2 acúmulos, o Dano da Liberação de Ressonância **Édito da Queda Celestial: Final** é amplificado em 25%.
Ressonantes que entrarem na equipe ou a troca do Modo Ressonante reiniciam este efeito.";

const PROTECAO_SILENCIOSA: &str = "Ao lançar esta habilidade, os seguintes efeitos são ativados com base no **Modo Ressonante** em que Aemeath está:
- No **Modo Ressonante: Rompimento de Sintonia**: todos os Ressonantes da equipe, exceto por Aemeath, ganham 10% de Amplificação de Dano de Todos os Atributos por 20s. O efeito de Amplificação de Dano de Todos os Atributos é aumentado para 20% para Ressonantes que infligem Rompimento de Sintonia: Oscilação.
- No **Modo Ressonante: Estouro Térmico**: todos os Ressonantes da equipe, exceto por Aemeath, ganham 10% de Amplificação de Dano de Todos os Atributos por 20s. O efeito de Amplificação de Dano de Todos os Atributos é aumentado para 20% para Ressonantes que infligem Estouro Térmico.";

const DUETO_SERAFICO: &str = "- Quando no **Modo Ressonante: Rompimento de Sintonia**, a Habilidade de Ressonância Dueto Seráfico causa adicionalmente 5 instâncias de **Dano de Rompimento de Sintonia**. Para cada acúmulo de Rastro de Rompimento de Sintonia removido de um alvo, o Multiplicador de Dano das instâncias adicionais de Dano de Rompimento de Sintonia ativadas pela Dueto Seráfico contra o alvo é aumentado em 4%.
- Quando no **Modo Ressonante: Estouro Térmico**, a Habilidade de Ressonância Dueto Seráfico ativa o Estouro Térmico no alvo com base no seu limite máximo de acúmulos sem remover seus acúmulos. Cada acúmulo de Rastro de Fusão removido do alvo aumenta o Multiplicador de Dano do Estouro Térmico no alvo principal em 10%.

Quando na **Ressonância de Poeira Estelar**, a Habilidade de Ressonância Dueto Seráfico ganha os seguintes aprimoramentos com base no **Modo Ressonante** de Aemeath:
- No **Modo Ressonante: Rompimento de Sintonia**, lançar a Habilidade de Ressonância Dueto Seráfico causa adicionalmente 10 instâncias de **Dano de Rompimento de Sintonia**.
- No **Modo Ressonante: Estouro Térmico**, o Multiplicador de Dano do Estouro Térmico ativado pela Habilidade de Ressonância Dueto Seráfico no alvo principal é adicionalmente aumentado em 200%. O efeito de aumento do Multiplicador de Dano é cumulativo com o fornecido pelo Rastro de Fusão.

**Resposta a Rompimento de Sintonia: Explosão Estelar**

Ativo no **Modo Ressonante: Rompimento de Sintonia**. Causa **Dano Térmico** em alvos dentro do alcance que estão afetados por Rompimento de Sintonia: Interferência, considerado Dano de Rompimento de Sintonia.";

fn skill(kind: &str, description: &str, attributes: &[(&str, &str)]) -> Skill {
    let attributes = attributes.iter().map(|(n, v)| SkillAttribute { name: (*n).into(), values: vec![(*v).into(); 10] }).collect();
    Skill { kind: kind.into(), name: kind.into(), description: description.into(), icon: None, attributes, cost: vec![] }
}

/// Atributos de uma build pronta, com os bônus de dano já no ATQ: a Ruptura e os efeitos negativos não crescem com o ATQ, e com a ficha
/// crua eles pesariam demais.
fn with_stats(mut k: Kit) -> Arc<Kit> {
    k.atk = Curve(vec![(90, 7000.0)]);
    k.hp = Curve(vec![(90, 10_000.0)]);
    k.def = Curve(vec![(90, 1000.0)]);
    k.base = vec![("8%".into(), 95.0), ("9%".into(), 270.0), ("11%".into(), 100.0), (crate::kit::TUNE_BOOST.into(), 10.0)];
    Arc::new(k)
}

fn aemeath() -> Arc<Kit> {
    let d = ResonatorDetail {
        id: 1210,
        skills: vec![
            skill("ATQ Normal", "Causa Dano Térmico.", &[("Dano do ATQ Básico: Aemeath - Fase 3", "100%"), ("Dano do ATQ Básico: Aemeath - Fase 4", "100%"), ("Dano do ATQ Pesado Carregado: Aemeath - Fase 2", "250%")]),
            skill("Habilidade Inerente", "No Resposta Instantânea, o **ATQ Pesado: Aemeath** ganha 200% de Amplificação de Dano.", &[]),
            skill("Habilidade Inerente", ENTRE_AS_ESTRELAS, &[]),
            skill("Liberação de Ressonância", "Causa Dano Térmico.", &[("Dano de Édito da Queda Celestial: Sobrecarga", "200.80%+267.74%*3"), ("Dano de Édito da Queda Celestial: Final", "1789.29%")]),
            skill("Circuito Ressonante", DUETO_SERAFICO, &[("Dano de Dueto Seráfico: Encore", "357.90%"), ("Dano de Resposta a Rompimento de Sintonia: Explosão Estelar", "596.43%"), ("Dano de Bônus de Dueto Seráfico (Por Instância)", "109.35%")]),
            skill("Habilidade Outro", PROTECAO_SILENCIOSA, &[]),
        ],
        // A tabela do jogo diz que a Explosão Estelar é Dano de Rompimento.
        damage: vec![DamageRow { id: 1, skill: "Forte Circuit".into(), element: 2, stat: "ATK".into(), kind: 12, rate: vec![59_643; 10] }],
        ..Default::default()
    };
    with_stats(Kit::new(&d, "Aemeath", 2, 1))
}

/// Uma colega que aplica `status` e bate de Habilidade. `answers`: também responde à Interferência.
fn mate(id: u32, status: Status, answers: bool, buffs: Vec<Buff>) -> Arc<Kit> {
    let mv = |key: &str, group, kinds, stat| Move { key: key.into(), name: key.into(), group, hits: vec![Hit { rates: vec![10_000], n: 1, flat: 0.0, element: 2, stat, kinds }], kinds, sure: true, form: false };
    let k = Kit {
        id,
        element: 2,
        applies: status,
        moves: vec![mv("e0", Group::Skill, Kinds::SKILL, Stat::Atk), mv("h0", Group::Forte, Kinds::TUNE, Stat::Tune), mv("r0", Group::Liberation, Kinds::LIBERATION.with(Kinds::COORD), Stat::Atk)],
        gates: answers.then(|| ("h0".to_string(), Status::RUPTURE, 1)).into_iter().collect(),
        inflicts: if status.has(Status::BURST) { vec![("e0".into(), 2)] } else { vec![] },
        buffs,
        ..Default::default()
    };
    with_stats(k)
}

fn buff(id: &str, src: Src, zone: Zone, v: f64, f: impl FnOnce(&mut Effect)) -> Buff {
    let mut e = Effect::new(zone, v, "");
    f(&mut e);
    Buff { id: id.into(), src, label: id.into(), effect: e }
}

fn dex(kits: impl IntoIterator<Item = Arc<Kit>>) -> Dex {
    let mut d = Dex::default();
    kits.into_iter().for_each(|k| {
        d.kits.insert(k.id, k);
    });
    d
}

fn who(id: u32, route: &[(&str, u32)]) -> Member {
    Member { route: route.iter().map(|x| (x.0.to_string(), x.1)).collect(), ..Member::new(id) }
}

fn run(dex: &Dex, members: Vec<Member>) -> Run {
    Run::new(dex, None, &Team { members, enemy: Enemy::default(), ..Default::default() })
}

/// O golpe da ficha com este nome.
fn key(k: &Kit, name: &str) -> String {
    k.moves.iter().find(|m| m.name.contains(name)).unwrap_or_else(|| panic!("sem {name}: {:?}", k.moves.iter().map(|m| &m.name).collect::<Vec<_>>())).key.clone()
}

/// O time da Aemeath, com ela por último, dois Duetos e, no Estouro, os que o alvo detona sozinho.
fn her_team(dex: &Dex, mode: u8, mates: &[u32]) -> Run {
    let k = &dex.kits[&1210];
    let special = if mode == 0 { "instâncias" } else { "Dueto Seráfico: Estouro" };
    let mut her = who(1210, &[(&key(k, "Fase 3"), 1), (&key(k, "Fase 4"), 1), (&key(k, "Sobrecarga"), 1), (&key(k, "Encore"), 2), (&key(k, special), 2), (&key(k, "Explosão Estelar"), 1), (&key(k, "Pesado"), 1), (&key(k, "Final"), 1)]);
    her.mode = Some(mode);
    let mut all: Vec<Member> = mates.iter().map(|id| who(*id, &[("e0", 4), ("h0", 1)])).chain([her]).collect();
    let kits: Vec<_> = all.iter().map(|m| dex.kits[&m.id].clone()).collect();
    let alone = rules::bursts(&all, &kits);
    if alone > 0 {
        all[mates.len()].route.push((crate::negative::key(2, 10), alone));
    }
    run(dex, all)
}

/// Os bônus dela que chegaram a algum golpe, pelo modo de cada um.
fn lit(r: &Run) -> Vec<u8> {
    let mut out: Vec<u8> = r.shots.iter().flat_map(|s| &s.pieces).map(|(i, _)| &r.pieces[*i as usize]).filter(|p| p.id.starts_with("1210:") && p.key.is_none()).filter_map(|p| p.effect.mode).collect();
    out.sort();
    out.dedup();
    out
}

fn full(r: &Run, id: &str) -> f64 {
    r.pieces.iter().filter(|p| p.id == id && !p.waiting() && !p.off()).map(|p| p.value * p.full() as f64).sum()
}

/// Trocar o modo da Aemeath apaga os bônus do outro modo, baixa o dano no time feito para ele e, ao
/// voltar, dá o mesmo número.
#[test]
fn os_dois_modos_da_aemeath() {
    // Como a Denia: 60% a mais no Estouro Térmico.
    let burns = buff("in1.0", Src::Inherent(1), Zone::Amp, 60.0, |e| (e.who, e.kinds) = (Who::Team, Kinds::NEGATIVE));
    let d = dex([aemeath(), mate(1, Status::RUPTURE, true, vec![]), mate(2, Status::RUPTURE, true, vec![]), mate(3, Status::BURST, false, vec![burns]), mate(4, Status::BURST, false, vec![])]);
    assert_eq!(d.kits[&1210].modes.iter().map(|m| m.status).collect::<Vec<_>>(), [Status::RUPTURE, Status::BURST]);
    for (right, mates) in [(0, [1, 2]), (1, [3, 4])] {
        let good = her_team(&d, right, &mates);
        let bad = her_team(&d, 1 - right, &mates);
        assert_eq!(lit(&good), [right], "só o modo escolhido");
        assert!(!lit(&bad).contains(&right), "o outro modo não deixa nada para trás: {:?}", lit(&bad));
        assert!(bad.total() < good.total() * 0.95, "modo {right}: {} para {}", good.total(), bad.total());
        assert_eq!(her_team(&d, right, &mates).total(), good.total(), "ir e voltar não muda a conta");
    }
}

/// Entre as Estrelas conta quem inflige: três pessoas, 60%; no time do outro modo só ela, 20% e sem os 25%.
#[test]
fn acumulo_por_ressonante_conta_o_time() {
    let d = dex([aemeath(), mate(1, Status::RUPTURE, true, vec![]), mate(2, Status::RUPTURE, true, vec![]), mate(3, Status::BURST, false, vec![]), mate(4, Status::default(), false, vec![])]);
    let at = |mode, mates: &[u32], id: &str| full(&her_team(&d, mode, mates), id);
    assert_eq!((at(0, &[1, 2], "1210:in2.0"), at(0, &[1, 2], "1210:in2.1")), (60.0, 25.0));
    assert_eq!((at(0, &[1, 4], "1210:in2.0"), at(0, &[1, 4], "1210:in2.1")), (40.0, 0.0));
    assert_eq!((at(0, &[3, 4], "1210:in2.0"), at(0, &[3, 4], "1210:in2.1")), (20.0, 0.0));
    assert_eq!((at(1, &[3, 4], "1210:in2.2"), at(1, &[3, 4], "1210:in2.3")), (60.0, 25.0));
    assert_eq!((at(1, &[1, 2], "1210:in2.2"), at(1, &[1, 2], "1210:in2.3")), (30.0, 0.0));
}

/// A Outro dela dá 10% a todos menos ela, e mais 10% só a quem inflige o estado do modo.
#[test]
fn a_outro_da_aemeath_escolhe_quem_dobra() {
    let d = dex([aemeath(), mate(1, Status::RUPTURE, true, vec![]), mate(3, Status::BURST, false, vec![])]);
    let amp = |mode, id| {
        let mut her = who(1210, &[(&key(&d.kits[&1210], "Fase 3"), 1)]);
        her.mode = Some(mode);
        let r = run(&d, vec![her, who(id, &[("e0", 1)])]);
        let s = r.shots.iter().rfind(|s| s.owner == 1).expect("golpe da colega");
        s.pieces.iter().map(|(i, _)| &r.pieces[*i as usize]).filter(|p| p.id.starts_with("1210:outro")).map(|p| p.value).sum::<f64>()
    };
    assert_eq!((amp(0, 1), amp(0, 3), amp(1, 3), amp(1, 1)), (20.0, 10.0, 20.0, 10.0));
}

/// O Rastro sai do que o time responde ou inflige: sem ninguém do modo, só o que ela mesma põe.
#[test]
fn o_rastro_vem_do_time() {
    let d = dex([aemeath(), mate(1, Status::RUPTURE, true, vec![]), mate(2, Status::RUPTURE, true, vec![]), mate(3, Status::BURST, false, vec![])]);
    let trail = |mode: u8, mates: &[u32], s| {
        let r = her_team(&d, mode, mates);
        let kits: Vec<_> = r.members.iter().map(|m| d.kits[&m.id].clone()).collect();
        let own: Vec<_> = r.members.iter().zip(&kits).map(|(m, k)| k.applied(m.mode)).collect();
        rules::trail(&r.members, &kits, &own, r.members.len() - 1, s)
    };
    assert_eq!((trail(0, &[1, 2], Status::RUPTURE), trail(0, &[1], Status::RUPTURE), trail(0, &[3], Status::RUPTURE)), (15, 10, 5));
    // Quatro golpes da colega e dois dela, para dois Duetos.
    assert_eq!((trail(1, &[3], Status::BURST), trail(1, &[1], Status::BURST)), (3, 1));
}

/// Resposta à Interferência só sai se alguém do time a cria.
#[test]
fn resposta_so_com_quem_inflige() {
    let mut k = Kit::clone(&mate(5, Status::default(), true, vec![]));
    k.applies = Status::default();
    let d = dex([Arc::new(k), mate(1, Status::RUPTURE, false, vec![])]);
    let of = |mates: &[u32]| run(&d, mates.iter().map(|i| who(*i, &[("e0", 1)])).chain([who(5, &[("h0", 1)])]).collect()).dealt()[mates.len()];
    assert_eq!(of(&[]), 0.0);
    assert!(of(&[1]) > 0.0);
}

/// Ruína Aniquilante: 2% de DEF por acúmulo para o time todo, uma vez só, até 3; a Chisa leva o limite a 6.
#[test]
fn ruina_enfraquece_o_alvo_uma_vez() {
    let bane = |id| mate(id, Status::BANE, false, rules::bane(Status::BANE).into_iter().collect());
    let d = dex([bane(1), bane(2), bane(1508), mate(3, Status::default(), false, vec![])]);
    let down = |ids: &[u32]| {
        let r = run(&d, ids.iter().map(|i| who(*i, &[("e0", 1)])).collect());
        let s = r.shots.last().expect("golpe");
        s.pieces.iter().filter(|(i, _)| r.pieces[*i as usize].effect.zone == Zone::DefDown).map(|(i, n)| r.pieces[*i as usize].value * *n as f64).sum::<f64>()
    };
    assert_eq!((down(&[3]), down(&[1, 3]), down(&[1, 2, 3]), down(&[1508, 1, 3])), (0.0, 6.0, 6.0, 12.0));
}

/// Quem gasta os efeitos negativos do alvo, e quem só os aplica.
#[test]
fn erosao_e_mordida_seguem_o_limite_do_time() {
    let m = |ids: &[u32]| ids.iter().map(|i| Member::new(*i)).collect::<Vec<_>>();
    let e = Status::EROSION;
    let none = Status::default();
    assert_eq!(rules::erosion(&m(&[1409]), &[e]), 3);
    assert_eq!(rules::erosion(&m(&[1409, 1406]), &[e, e]), 6);
    assert_eq!(rules::erosion(&m(&[1409, 1508]), &[e, none]), 4);
    assert_eq!((rules::by_erosion("1409:in2.1", 6), rules::by_erosion("1409:in2.1", 3), rules::by_erosion("1409:mais.0", 3)), (Some(3), Some(0), Some(3)));
    assert!(rules::bite(1108, "neg1.10", &m(&[1108, 1505])).is_none());
    assert!(rules::bite(1108, "neg1.10", &m(&[1108, 1508])).is_some());
}

/// "Exceto por ela", "do mesmo elemento", "para quem aplica" e "cada uso dá N".
#[test]
fn quem_recebe_e_quantos_acumulos() {
    let gives = vec![
        buff("hab-e.0", Src::Skill(Group::Skill), Zone::Bonus, 10.0, |e| (e.who, e.others) = (Who::Team, true)),
        buff("hab-e.1", Src::Skill(Group::Skill), Zone::Amp, 10.0, |e| (e.who, e.kin, e.max) = (Who::Team, true, 2)),
        buff("hab-e.2", Src::Skill(Group::Skill), Zone::Bonus, 5.0, |e| (e.on, e.max, e.gain, e.seconds) = (Trigger::SKILL, 10, 6, Some(30.0))),
    ];
    let mut far = Kit::clone(&mate(3, Status::default(), false, vec![]));
    far.element = 4;
    let d = dex([mate(1, Status::default(), false, gives), mate(2, Status::default(), false, vec![]), Arc::new(far)]);
    let r = run(&d, vec![who(1, &[("e0", 1), ("e0", 1), ("e0", 1)]), who(2, &[("e0", 1)]), who(3, &[("e0", 1)])]);
    let got = |o: usize, nth: usize, id: &str| {
        let s = r.shots.iter().filter(|s| s.owner == o).nth(nth).expect("golpe");
        s.pieces.iter().find(|(i, _)| r.pieces[*i as usize].id == id).map_or(0, |x| x.1)
    };
    assert_eq!((got(0, 0, "1:hab-e.0"), got(1, 0, "1:hab-e.0")), (0, 1));
    // Uma colega do mesmo elemento, um acúmulo.
    assert_eq!(got(1, 0, "1:hab-e.1"), 1);
    assert_eq!((got(0, 0, "1:hab-e.2"), got(0, 1, "1:hab-e.2")), (6, 10));
}

/// Forja do Coração: a Constância no time dá a Sincronia a todos, o Rompimento só a quem o inflige, e
/// sem nenhum dos dois ela não existe.
#[test]
fn forja_do_coracao_da_lucielle() {
    let lit = |chain, team| {
        let mut e = Effect::new(Zone::Atk, 20.0, "");
        (e.on, e.needs, e.each, e.who) = (Trigger::MANUAL, Status::STEADY, false, Who::Team);
        rules::forge("1513:hab-h.0", &mut e, chain, team);
        (e.needs, e.each)
    };
    assert_eq!(lit(0, Status::STEADY), (Status::STEADY, false));
    assert_eq!(lit(0, Status::RUPTURE), (Status::RUPTURE, true));
    assert_eq!(lit(1, Status::default()), (Status::default(), false));
}
