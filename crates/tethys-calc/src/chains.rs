//! O que cada constelação acrescenta à conta, quando a frase sozinha não basta: ela lista golpes, fala
//! por acúmulo, aumenta outro efeito ou acrescenta um golpe.
//!
//! Como em [`crate::rules`], aqui fica só a **estrutura** (a que golpes vale, em que parcela entra, quantos
//! acúmulos cabem numa rotação) e **qual número** da frase é o valor. O valor continua vindo do texto do
//! jogo. Mudou a frase, o ajuste não vale.

use crate::effect::{Effect, Kinds, Status, Trigger, Who};
use crate::formula::Zone;
use crate::kit::{Buff, Move, Src};
use crate::rules::{aim, bloodied, figures, held, pointed, rate, shared, stacks};
use crate::text::{clean, fold, sentences};
use tethys_sync::model::ResonatorDetail;

/// Ajuste num bônus que a leitura achou: (personagem, endereço, trecho da frase, golpes, ajuste).
type Fix = (u32, &'static str, &'static str, &'static str, fn(&mut Effect));
/// Bônus que a leitura não achou: (personagem, elo, trecho da frase, qual número, parcela, golpes, ajuste).
type Link = (u32, u8, &'static str, usize, Zone, &'static str, fn(&mut Effect));
/// Golpe a mais, que sai junto de outro: (personagem, elo, trecho da frase, qual número é a taxa, golpe que
/// o puxa, quantas vezes).
type More = (u32, u8, &'static str, usize, &'static str, f64);

fn on(e: &mut Effect, t: Trigger, who: Who) {
    e.on = t;
    e.who = who;
}
/// Não ajuda a bater, ou é de uma situação que a rotação não tem.
fn never(e: &mut Effect) {
    e.on = Trigger::MANUAL;
    e.needs = Status::default();
    // Com modo, a conta o ligaria sozinha.
    e.mode = None;
}
/// A mesma frase já entra na conta por outro caminho.
fn nothing(e: &mut Effect) {
    e.values.clear();
}
/// Só destes golpes, seja qual for o tipo deles.
fn only(e: &mut Effect) {
    held(e);
    e.kinds = Kinds::default();
}
fn mode(e: &mut Effect, m: u8) {
    held(e);
    e.mode = Some(m);
}
/// Cresce com a Dádiva do Uníssono: os acúmulos são os que o time junta.
fn by_gift(e: &mut Effect) {
    e.on = Trigger::MANUAL;
    e.needs = Status::UNISON;
    e.own = false;
    e.kinds = Kinds::default();
}
/// "Alvos recebem X% a mais de dano dela".
fn taken(e: &mut Effect) {
    held(e);
    e.zone = Zone::Taken;
    e.who = Who::Me;
}

const FIXES: &[Fix] = &[
    // Yangyang: Xuanling. Dano é bônus de dano: a leitura tomava "ATQ Pesado … aumentado" por ATQ.
    (1610, "c2.0", "", "h:pesado, h:queda, h:florescer", |e| {
        only(e);
        e.zone = Zone::Bonus;
    }),
    (1610, "c3.0", "", "r:silencio", only),
    (1610, "c6.0", "", "", taken),
    // Jinhsi
    (1304, "c1.0", "cada carga", "h:epifania", |e| {
        only(e);
        e.max = 4;
    }),
    (1304, "c3.0", "cada carga", "", |e| stacks(e, 2)),
    (1304, "c6.0", "epifania", "h:epifania", held),
    // Changli
    (1205, "c1.0", "sacrificio", "h:sacrificio, e:", only),
    (1205, "c2.0", "taxa crit", "", held),
    (1205, "c3.0", "resplendor", "r:", only),
    (1205, "c4.0", "intro", "", |e| on(e, Trigger::INTRO, Who::Team)),
    (1205, "c5.1", "sacrificio", "h:sacrificio", only),
    (1205, "c6.0", "sacrificio", "h:sacrificio, e:, r:", only),
    // Carlotta: o alvo tem Desconstrução a rotação inteira.
    (1107, "c1.0", "desconstrucao", "", held),
    (1107, "c3.0", "arte da violencia", "e:", held),
    (1107, "c6.0", "repique", "r:repique", held),
    // Phrolova
    (1608, "c3.1", "", "", never),
    (1608, "c6.0", "aprimorado", "r:aprimorado", held),
    (1608, "c6.1", "hecate", "r:hecate", taken),
    (1608, "c6.2", "", "", never),
    // Cartethyia: o que é dela não é da Fleurdelys.
    (1409, "c1.0", "conviccao", "h:, r:", |e| stacks(e, 4)),
    (1409, "c2.0", "50%", "a:!aereo, i:", rate),
    (1409, "c3.0", "lamina", "r:lamina", held),
    (1409, "c6.0", "fleurdelys", "h:, r:", taken),
    // Qiuyuan
    (1411, "c2.0", "sombra de bambu", "", shared),
    // 500% e 1600% do ATQ a mais no golpe, e não cinco ou dezesseis vezes ele (ver `MORE`).
    (1411, "c3.0", "", "", nothing),
    (1410, "c6.0", "", "", nothing),
    (1411, "c5.0", "def", "", held),
    // Lynae: 25 acúmulos enquanto ela patina.
    (1509, "c3.1", "cor aditiva", "e:cor aditiva", |e| stacks(e, 25)),
    // Luuk Herssen
    (1510, "c1.0", "aereo", "a:aereo, h:martelo", only),
    (1510, "c2.1", "", "", never),
    (1510, "c3.0", "aureola", "e:aureola", held),
    (1510, "c3.1", "martelo", "h:martelo, e:deposito", held),
    (1510, "c5.0", "80%", "i:, o:", only),
    (1510, "c6.0", "cada acumulo", "r:", |e| {
        only(e);
        e.max = 3;
    }),
    // Aemeath
    // 20% a mais a cada instância, até 5 vezes: nas 15, a média é 80%.
    (1210, "c2.2", "instancias adicionais", "h:instancias", |e| {
        mode(e, 0);
        (e.max, e.seconds, e.values) = (1, None, vec![e.value(1) * 4.0]);
    }),
    // 400% no lugar dos 200% que o Dueto já soma.
    (1210, "c2.3", "ainda mais para", "h:estouro", |e| {
        mode(e, 1);
        e.values.iter_mut().for_each(|v| *v -= 200.0);
    }),
    (1210, "c3.0", "final", "r:final", held),
    (1210, "c3.1", "sobrecarga", "r:sobrecarga", held),
    // Os 60% e os 25% são os de Entre as Estrelas, que passam a pedir uma pessoa só (`rules::crowd`).
    (1210, "c3.2", "", "", never),
    (1210, "c3.3", "", "", never),
    (1210, "c3.4", "", "", never),
    (1210, "c3.5", "", "", never),
    (1210, "c6.0", "", "", never),
    (1210, "c6.1", "", "", never),
    (1210, "c6.2", "", "", never),
    (1210, "c6.3", "", "", never),
    // Sigrika: com o limite em 4, cada Dom Inato? vale também isto.
    (1412, "c6.0", "30%", "", taken),
    (1412, "c6.1", "cada acumulo", "h:runic, h:verdadeiro", |e| {
        stacks(e, 4);
        e.zone = Zone::Amp;
    }),
    (1412, "c6.2", "cada acumulo", "h:runic, h:verdadeiro", |e| stacks(e, 4)),
    // Denia
    (1211, "c2.1", "cada acumulo", "", |e| {
        stacks(e, 10);
        e.mode = Some(0);
    }),
    (1211, "c2.2", "banir", "e:banir", held),
    (1211, "c3.0", "raptura", "r:raptura", held),
    (1211, "c3.1", "1200%", "e:bolha", held),
    (1211, "c5.0", "teatral", "r:teatral", only),
    (1211, "c6.0", "entropia", "", held),
    (1211, "c6.1", "", "", never),
    // Lucilla
    (1109, "c1.0", "taxa crit", "", held),
    (1109, "c2.0", "esfoladura", "", |e| {
        mode(e, 0);
        e.who = Who::Team;
    }),
    // O texto do jogo em inglês é "40% Echo Skill DMG Bonus", e não amplificação.
    (1109, "c2.1", "eco", "", |e| {
        mode(e, 1);
        e.zone = Zone::Bonus;
        e.who = Who::Team;
    }),
    (1109, "c6.0", "deixando ir", "r:deixando", |e| {
        taken(e);
        e.max = 3;
    }),
    // Hiyuki
    (1108, "c1.0", "tributo", "a:tributo !geada !descendente", rate),
    (1108, "c2.0", "iai", "h:iai", held),
    (1108, "c3.0", "estilhaco", "a:estilhaco, a:geada", held),
    (1108, "c4.0", "ressonantes", "", |e| {
        shared(e);
        e.moves.clear();
    }),
    (1108, "c5.0", "80%", "e:", held),
    (1108, "c6.0", "predicao", "r:", only),
    (1108, "c6.1", "ferrugem", "", held),
    // Anna: 40 de Sede de Sangue para quem entra; 100 no Eclipse, como na ficha.
    (1213, "c1.0", "valsa", "a:valsa", held),
    (1213, "c2.0", "sede de sangue", "", |e| {
        on(e, Trigger::OUTRO, Who::Next);
        e.needs = Status::default();
        e.mode = Some(1);
        e.max = 40;
    }),
    (1213, "c5.0", "beijo", "r:", held),
    (1213, "c6.1", "sede de sangue", "h:eclipse", |e| {
        only(e);
        e.max = 100;
    }),
    (1213, "c6.2", "300%", "a:valsa, h:eclipse", only),
    // Jingran: a Comunhão Espiritual vem ao entrar em combate, uma vez por luta.
    (1212, "c2.2", "", "", never),
    (1212, "c6.0", "atq pesado", "", taken),
    // Augusta: a Coroa de Vontades vai a 2 no primeiro elo e a 4 no sexto.
    (1306, "c1.0", "cada acumulo", "", |e| stacks(e, 2)),
    (1306, "c2.0", "cada acumulo", "", |e| stacks(e, 2)),
    // Iuno: joga em Ciclo Lunar, e o time chega aos 10 acúmulos.
    (1410, "c1.0", "ciclo lunar", "", held),
    (1410, "c2.0", "10 acumulos", "", shared),
    (1410, "c3.0", "arco lunar", "a:arco lunar, h:arco lunar !fluxo, h:arco alem, e:arco alem", |e| {
        only(e);
        e.zone = Zone::Amp;
    }),
    // Galbrena
    (1208, "c4.0", "habilidade de eco", "", shared),
    (1208, "c5.0", "devastacao", "e:, h:devastacao", held),
    (1208, "c6.0", "60%", "h:!devastacao", rate),
    // Lucy: de 270% para 560%, e a ficha já deu os 270.
    (1511, "c2.0", "560%", "a:multiprocessamento", |e| {
        let n = figures(&e.text);
        if let [from, to] = n[..] {
            e.values = vec![to - from];
        }
        held(e);
    }),
    (1511, "c3.0", "50%", "r:executora, r:mergulho", |e| {
        only(e);
        e.zone = Zone::Mult;
    }),
    (1511, "c3.1", "100%", "r:executora, r:mergulho", only),
    // Qingxiao: 25 acúmulos de Bloqueio Mental, o limite que o segundo elo dá.
    (1413, "c2.0", "espada das cordas", "a:pesado", held),
    (1413, "c3.0", "luz celestial", "r:", only),
    (1413, "c3.1", "harmonia", "h:purificacao", |e| stacks(e, 25)),
    (1413, "c4.0", "tensao", "", |e| {
        e.needs = Status::STRAIN;
        e.own = false;
    }),
    (1413, "c6.0", "40%", "a:pesado, h:purificacao, r:", taken),
    (1413, "c6.1", "", "", never),
    // Hsin
    (1311, "c1.0", "", "", never),
    (1311, "c1.1", "15%", "i:unissono multifacetado", |e| mode(e, 0)),
    (1311, "c1.2", "dadiva", "i:unissono multifacetado", |e| {
        by_gift(e);
        e.mode = Some(0);
    }),
    (1311, "c1.3", "", "", never),
    (1311, "c2.0", "60%", "h:andarilha, h:protetora", held),
    (1311, "c2.1", "60%", "h:contemplando, h:aquietando", held),
    (1311, "c3.1", "20%", "r:pilares", |e| {
        only(e);
        e.mode = Some(0);
    }),
    (1311, "c3.2", "dadiva", "r:pilares", |e| {
        by_gift(e);
        e.mode = Some(0);
    }),
    (1311, "c4.0", "20%", "", shared),
    (1311, "c6.0", "def", "", held),
    (1311, "c6.1", "", "", never),
    (1311, "c6.2", "", "", never),
    // Lupa: a frase do terceiro elo troca a Glória que pedia três de Térmico.
    (1207, "c6.0", "climax", "r:gloria, i:nao pode, h:danca", only),
    // Quem a planilha não mede: o texto diz que vale na rotação de sempre dela.
    (1402, "c1.0", "", "", |e| on(e, Trigger::INTRO, Who::Me)),
    (1202, "c5.0", "", "", held),
    (1202, "c6.0", "", "", |e| on(e, Trigger::SKILL, Who::Team)),
    (1503, "c6.0", "", "", held),
    (1501, "c6.0", "", "", |e| on(e, Trigger::SKILL, Who::Team)),
    (1102, "c1.0", "", "", held),
    (1102, "c5.0", "", "h:", only),
    (1102, "c6.0", "", "", |e| {
        shared(e);
        e.max = 2;
    }),
    (1601, "c5.0", "", "h:", only),
    (1601, "c6.0", "", "", held),
    (1103, "c6.0", "", "", shared),
    (1203, "c1.0", "", "", |e| stacks(e, 4)),
    (1203, "c4.0", "", "", shared),
    (1203, "c6.0", "", "r:", |e| stacks(e, 5)),
    (1602, "c1.0", "", "", |e| stacks(e, 6)),
    (1602, "c2.0", "", "", held),
    (1602, "c4.0", "", "", held),
    (1602, "c5.0", "", "", held),
    (1602, "c6.0", "", "", |e| on(e, Trigger::HEAVY, Who::Team)),
    (1403, "c4.0", "", "", held),
    (1403, "c5.0", "", "", held),
    (1404, "c5.0", "", "", |e| stacks(e, 15)),
    (1404, "c6.0", "", "", |e| stacks(e, 2)),
    (1204, "c3.0", "", "r:marcato", held),
    (1603, "c3.1", "", "", held),
    (1301, "c3.0", "", "", held),
    (1301, "c5.0", "", "i:", only),
    (1302, "c4.0", "", "", shared),
    (1104, "c3.0", "", "", held),
    (1104, "c3.1", "", "", held),
    (1104, "c4.0", "", "", |e| on(e, Trigger::OUTRO, Who::Team)),
    // O Errante Montês liga; quem ganha é o ATQ Básico seguinte.
    (1104, "c6.0", "", "", |e| {
        e.moves.clear();
        e.seconds = Some(3.0);
    }),
    // A Liberação liga; todo dano dela ganha.
    (1607, "c6.1", "", "", |e| {
        e.moves.clear();
        e.kinds = Kinds::default();
        on(e, Trigger::LIBERATION, Who::Me);
    }),
    (1512, "c6.0", "", "h:fim da", only),
    (1303, "c5.0", "", "", held),
    (1604, "c4.0", "", "", |e| {
        shared(e);
        e.element = Some(6);
    }),
    (1604, "c6.0", "", "", held),
    (1505, "c2.0", "", "", shared),
    (1606, "c2.1", "", "", shared),
    (1206, "c5.0", "", "", held),
    // Phoebe: Absolvição é o modo 0, Confissão o 1.
    (1506, "c1.0", "confissao", "", |e| mode(e, 1)),
    (1506, "c2.0", "absolvicao", "", |e| mode(e, 0)),
    (1506, "c2.1", "confissao", "", |e| mode(e, 1)),
    (1506, "c3.0", "absolvicao", "", |e| mode(e, 0)),
    (1506, "c3.1", "confissao", "", |e| mode(e, 1)),
    (1506, "c4.0", "", "", shared),
    (1407, "c2.0", "", "", shared),
    (1407, "c4.1", "", "", |e| {
        held(e);
        e.kinds = Kinds::LIBERATION;
    }),
    (1307, "c6.0", "", "", shared),
    (1508, "c1.0", "", "", held),
    (1508, "c2.0", "", "", held),
    (1508, "c2.1", "", "", shared),
    (1508, "c3.0", "blitz", "h:blitz, h:contra, h:erradicacao", rate),
    (1508, "c5.0", "", "r:", only),
    (1508, "c6.0", "", "", |e| {
        held(e);
        e.kinds = Kinds::NEGATIVE;
    }),
    (1508, "c6.1", "", "", taken),
    (1209, "c2.0", "", "", |e| {
        shared(e);
        e.needs = Status(Status::RUPTURE.0 | Status::STRAIN.0);
        e.own = false;
    }),
    (1309, "c5.0", "", "", held),
    (1110, "c2.0", "", "", shared),
    // Emboscada: de quem inflige Constância ou Rompimento. A da própria Lucielle vem da Intro dela.
    (1513, "c2.0", "", "", heartforge),
];

fn heartforge(e: &mut Effect) {
    e.who = Who::Team;
    (e.on, e.needs, e.own, e.each) = (Trigger::MANUAL, Status::STEADY.with(Status::RUPTURE), false, true);
}

const LINKS: &[Link] = &[
    // 7 s a mais numa Rapsódia de 10 s: 70% mais Marcatos.
    (1204, 4, "rapsodia ardente e estendida em 7s", 0, Zone::Mult, "r:marcato", |e| e.values.iter_mut().for_each(|v| *v *= 10.0)),
    // 4 Marcatos pela metade do dano em cada uma das duas Habilidades, sobre os 24 da rotação.
    (1204, 5, "4 acertos de marcato", 0, Zone::Mult, "r:marcato", |e| e.values.iter_mut().for_each(|v| *v *= 2.0 * 0.5 / 24.0 * 100.0)),
    (1212, 2, "ceifa da alma e atq pesado pisada de aura e aumentado em 46%", 0, Zone::Mult, "h:ceifa, h:pisada", |_| ()),
    (1212, 2, "e ampliado em 46%", 0, Zone::Mult, "h:ceifa, h:pisada", |_| ()),
    // Troca os 36 pontos por 1000 de HP, que a ficha já deu.
    (1212, 3, "recebe 50", 1, Zone::AtkFlat, "", |e| {
        let n = figures(&e.text);
        if let [.., gain, cap] = n[..] {
            let more = gain - 36.0;
            e.values = vec![more];
            e.scale = Some(crate::effect::Scale { from: Zone::Hp, over: 0.0, per: 1.0, gain: more, cap: cap / gain * more });
        }
    }),
    (1306, 3, "aumenta o multiplicador de dano em 25%", 0, Zone::Mult, "a:trovoada, h:mergulho, r:sublime", |_| ()),
    (1208, 1, "cada ponto de recaida", 1, Zone::CritDmg, "h:", |_| ()),
    // 350% dos 20% de ATQ que o Ímpeto Ardente dá.
    (1208, 2, "impeto ardente concede", 0, Zone::Atk, "", |e| e.values = vec![e.value(1) * 0.2]),
    (1208, 6, "0.875%", 2, Zone::Amp, "h:", |_| ()),
    (1308, 1, "multiplicadores de dano das seguintes habilidades", 0, Zone::Mult, "a:cacadora !aereo !come, a:bravura !aereo !pesado", |_| ()),
    (1308, 3, "60% de aumento no multiplicador", 0, Zone::Mult, "r:", |_| ()),
    // 60% dos 30% de Dano CRIT da Caçadora e dos 15% de DEF ignorada da Bravura.
    (1308, 4, "aumento adicional de 60%", 0, Zone::CritDmg, "", |e| e.values = vec![e.value(1) * 0.3]),
    (1308, 4, "aumento adicional de 60%", 0, Zone::Ignore, "", |e| e.values = vec![e.value(1) * 0.15]),
    (1511, 3, "restringir movimento e aumentado", 0, Zone::Mult, "r:restringir", |_| ()),
    (1511, 3, "colapso de dados e aumentado", 0, Zone::Mult, "h:colapso", |_| ()),
    (1511, 6, "a mais de dano de ataque pesado", 0, Zone::Taken, "", |e| e.kinds = Kinds::HEAVY),
    (1511, 6, "a mais de dano de hack", 0, Zone::Taken, "", |e| e.kinds = Kinds::HACK),
    (1507, 6, "sao aumentados em 40%", 0, Zone::Mult, "h:", |_| ()),
    (1608, 1, "sinfonia do destino e da finalidade e aumentado", 0, Zone::Mult, "h:sinfonia", |_| ()),
    (1608, 1, "murmurios num sonho assombrado e aumentado", 0, Zone::Mult, "h:murmurios", |_| ()),
    (1409, 2, "multiplicador de atq aereo em 200%", 1, Zone::Mult, "a:aereo", |_| ()),
    (1411, 1, "aumento da taxa crit", 0, Zone::Crit, "", |_| ()),
    (1509, 6, "cada acumulo de cor da alma", 0, Zone::Taken, "h:respingo, h:impacto", |e| e.max = 3),
    (1510, 4, "20% a mais de dano", 0, Zone::Bonus, "", shared),
    (1510, 6, "30% a mais de dano", 0, Zone::Taken, "e:aureola, e:deposito, h:martelo", |_| ()),
    (1210, 1, "aumento de dano crit", 0, Zone::CritDmg, "a:carregado, e:carregado", |_| ()),
    (1210, 6, "a mais de dano de liberacao", 0, Zone::Taken, "", |e| e.kinds = Kinds::LIBERATION),
    // O Rompimento e o Estouro passam a dar crítico, com taxa e dano fixos: na média, um fator à parte.
    (1210, 6, "o dano de rompimento de sintonia de aemeath pode acertar criticamente", 0, Zone::Taken, "h:explosao estelar, h:instancias", |e| {
        fixed_crit(e);
        e.mode = Some(0);
    }),
    (1210, 6, "o dano de estouro termico ativado em alvos", 0, Zone::Taken, "h:estouro", |e| {
        fixed_crit(e);
        e.mode = Some(1);
    }),
    // Cada Rastro de Fusão passa de 10% para 15%.
    (1210, 2, "cada acumulo de rastro de fusao removido", 0, Zone::Mult, "h:estouro", |e| {
        (e.mode, e.needs, e.trail) = (Some(1), Status::BURST, true);
        e.values.iter_mut().for_each(|v| *v -= 10.0);
    }),
    (1412, 1, "os multiplicadores de dano de atq basico: elucidada", 0, Zone::Mult, "a:elucidada, a:decifracao, e:grande, e:solispirito", |_| ()),
    (1211, 6, "60% de aumento de atq", 0, Zone::Atk, "", |_| ()),
    (1513, 2, "sua taxa de acumulo de dissonancia aumenta em 20%", 0, Zone::Pace, "", heartforge),
    (1209, 2, "taxa de acumulo de dissonancia de todos os ressonantes", 0, Zone::Pace, "", shared),
    (1213, 2, "no modo ressonante: constancia de sintonia, apos aplicar", 3, Zone::Boost, "", |e| bloodied(e, 0)),
    (1108, 3, "e aumentado em 488%", 1, Zone::Mult, "n:mordida", |_| ()),
    (1108, 6, "o dano mordida criogenica total", 1, Zone::Taken, "n:mordida", |_| ()),
    (1311, 6, "a mais de dano de habilidade", 0, Zone::Taken, "", |e| e.kinds = Kinds::SKILL),
    (1312, 2, "recebe 10% a mais de dano crit", 0, Zone::CritDmg, "", |e| on(e, Trigger::OUTRO, Who::Next)),
    (1312, 2, "o dano crit aumenta em mais 6%", 0, Zone::CritDmg, "", |e| {
        by_gift(e);
        e.who = Who::Next;
    }),
    (1312, 3, "amplificado no atq basico", 0, Zone::Amp, "", |e| e.kinds = Kinds::BASIC),
    // Metade a mais dos 3% de cada Dádiva.
    (1312, 6, "dos ressonantes da equipe aumenta em 50%", 0, Zone::Taken, "", |e| {
        by_gift(e);
        e.who = Who::Team;
        e.each = true;
        e.values = vec![3.0 * e.value(1) / 100.0];
    }),
];

const MORE: &[More] = &[
    (1610, 1, "invoca a sombra de xuanling: inabalavel", 0, "h:fluxo", 1.0),
    (1610, 6, "calma impassivel para atacar", 0, "h:queda", 5.0),
    (1107, 3, "executa 1 golpe adicional", 1, "o:consideracoes", 1.0),
    // 150 de Chama levam o último golpe ao limite da frase.
    (1507, 3, "ate um maximo de 1200%", 2, "r:ultimo suspiro", 1.0),
    (1306, 6, "furia trovejante", 0, "a:corte giratorio, a:gancho", 2.0),
    (1308, 6, "instancia adicional de dano voltaico", 0, "h:ratatata, h:bang", 1.0),
    (1511, 2, "dano fotonico igual a 450%", 1, "e:interferencia", 1.0),
    (1608, 6, "1 aparicao do alem", 1, "h:sinfonia, h:murmurios", 1.0),
    (1411, 3, "golpe de ruptura e aumentado em 500%", 0, "r:ruptura", 1.0),
    (1410, 6, "plenitude absoluta em 1600%", 0, "h:plenitude", 1.0),
    (1411, 6, "dano pneumatico igual a 600%", 0, "h:sacrificar", 1.0),
    // Aniquilação Juque com os 25 acúmulos da Arte da Espada Purificadora: 4% de dano por acúmulo.
    (1413, 1, "dano pneumatico igual a 400%", 0, "a:pesado", 2.0),
];

/// Golpe da ficha que o elo solta mais vezes: (personagem, elo, trecho da frase, qual número diz quantas
/// vezes, o golpe, quem o puxa, quantas vezes quem puxa sai numa rotação).
type Summon = (u32, u8, &'static str, usize, &'static str, &'static str, f64);

const SUMMONS: &[Summon] = &[(1212, 6, "podendo ser invocado assim no maximo", 1, "r:miriades", "h:pisada", 4.0)];

/// Efeito que cresce sem a constelação dizer o valor: a cópia do que a ficha dá, com `n` acúmulos a mais.
const AGAIN: &[(u32, u8, &str, u32)] = &[
    (1306, 1, "outro.1", 1),
    (1306, 6, "outro.1", 2),
    (1412, 3, "hab-h.2", 2),
    // Os 30% de limite viram 60%, com o dobro por ponto.
    (1510, 2, "in1.0", 1),
];

/// "Taxa CRIT fixa de 80% e Dano CRIT fixo de 275%": o que isso rende na média.
fn fixed_crit(e: &mut Effect) {
    if let [.., rate, dmg] = figures(&e.text)[..] {
        e.values = vec![rate * (dmg - 100.0) / 100.0];
    }
}

/// A frase do elo `chain` que contém `has`.
fn line(d: &ResonatorDetail, chain: u8, has: &str) -> Option<(String, String)> {
    let c = d.chain.iter().find(|c| c.index as u8 == chain)?;
    let s = sentences(&clean(&c.description)).into_iter().find(|x| fold(x).contains(has))?;
    Some((c.name.clone(), s))
}

pub(crate) fn resonator(d: &ResonatorDetail, buffs: &mut Vec<Buff>, moves: &[Move]) {
    for (_, at, has, of, f) in FIXES.iter().filter(|x| x.0 == d.id) {
        for b in buffs.iter_mut().filter(|b| b.id == *at && fold(&b.effect.text).contains(has)) {
            f(&mut b.effect);
            if !of.is_empty() {
                aim(&mut b.effect, moves, of);
            }
        }
    }
    buffs.retain(|b| !b.effect.values.is_empty());
    let mut put = |chain: u8, k: usize, label: String, effect: Effect| buffs.push(Buff { id: format!("c{chain}.{k}"), src: Src::Chain(chain), label, effect });
    for (k, (_, chain, has, at, zone, of, f)) in LINKS.iter().filter(|x| x.0 == d.id).enumerate() {
        let Some((label, text)) = line(d, *chain, has) else { continue };
        let Some(v) = figures(&text).get(*at).copied() else { continue };
        let mut e = Effect::new(*zone, v, &text);
        f(&mut e);
        if !of.is_empty() {
            aim(&mut e, moves, of);
        }
        put(*chain, 50 + k, label, e);
    }
    for (k, (_, chain, has, at, of, times)) in MORE.iter().filter(|x| x.0 == d.id).enumerate() {
        let Some((label, text)) = line(d, *chain, has) else { continue };
        let Some(v) = figures(&text).get(*at).copied() else { continue };
        // O golpe a mais entra como aumento do que o puxa, na mesma proporção.
        for (j, m) in pointed(moves, of).enumerate().filter(|(_, m)| m.rate(10) > 0) {
            let mut e = Effect::new(Zone::Mult, v * times / m.rate(10) as f64 * 10_000.0, &text);
            e.moves = vec![m.key.clone()];
            put(*chain, 80 + k * 5 + j, label.clone(), e);
        }
    }
    for (k, (_, chain, has, at, of, by, each)) in SUMMONS.iter().filter(|x| x.0 == d.id).enumerate() {
        let Some((label, text)) = line(d, *chain, has) else { continue };
        let (Some(times), Some(shot), Some(host)) = (figures(&text).get(*at).copied(), pointed(moves, of).next(), pointed(moves, by).next()) else { continue };
        if host.rate(10) == 0 {
            continue;
        }
        // O que o mesmo elo já soma ao golpe solto vale também aqui.
        let more: f64 = buffs.iter().filter(|b| b.src == Src::Chain(*chain) && b.effect.zone == Zone::Mult && b.effect.moves.contains(&shot.key)).map(|b| b.effect.value(1)).sum();
        let mut e = Effect::new(Zone::Mult, times * (100.0 + more) * shot.rate(10) as f64 / host.rate(10) as f64 / each, &text);
        e.moves = vec![host.key.clone()];
        buffs.push(Buff { id: format!("c{chain}.{}", 70 + k), src: Src::Chain(*chain), label, effect: e });
    }
    for (k, (_, chain, from, n)) in AGAIN.iter().filter(|x| x.0 == d.id).enumerate() {
        let Some(mut e) = buffs.iter().find(|b| b.id == *from).map(|b| b.effect.clone()) else { continue };
        let label = d.chain.iter().find(|c| c.index as u8 == *chain).map(|c| c.name.clone()).unwrap_or_default();
        e.max = *n;
        buffs.push(Buff { id: format!("c{chain}.{}", 95 + k), src: Src::Chain(*chain), label, effect: e });
    }
}

/// Os ajustes que não acharam a frase ou o golpe deles (ver [`crate::rules::loose`]).
pub(crate) fn loose(d: &ResonatorDetail, buffs: &[Buff], moves: &[Move]) -> Vec<String> {
    let aimed = |of: &str| of.split(',').all(|t| t.trim().is_empty() || pointed(moves, t).next().is_some());
    let fixes = FIXES.iter().filter(|x| x.0 == d.id && !std::ptr::fn_addr_eq(x.4, nothing as fn(&mut Effect)) && (!buffs.iter().any(|b| b.id == x.1 && fold(&b.effect.text).contains(x.2)) || !aimed(x.3))).map(|x| format!("{} \"{}\" {}", x.1, x.2, x.3));
    let links = LINKS.iter().filter(|x| x.0 == d.id && (line(d, x.1, x.2).is_none_or(|(_, s)| figures(&s).len() <= x.3) || !aimed(x.5))).map(|x| format!("elo {} \"{}\" {}", x.1, x.2, x.5));
    let more = MORE.iter().filter(|x| x.0 == d.id && (line(d, x.1, x.2).is_none_or(|(_, s)| figures(&s).len() <= x.3) || !aimed(x.4))).map(|x| format!("elo {} \"{}\" {}", x.1, x.2, x.4));
    let summons = SUMMONS.iter().filter(|x| x.0 == d.id && (line(d, x.1, x.2).is_none_or(|(_, s)| figures(&s).len() <= x.3) || !aimed(x.4) || !aimed(x.5))).map(|x| format!("elo {} \"{}\" {}", x.1, x.2, x.4));
    fixes.chain(links).chain(more).chain(summons).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_que_nao_vale_nao_liga_sozinho() {
        let mut e = Effect::new(Zone::Crit, 80.0, "Taxa CRIT fixa de 80%.");
        e.mode = Some(1);
        e.needs = Status::BURST;
        never(&mut e);
        // Manual com modo conta como atendido: o efeito iria até para quem não é dela.
        assert_eq!((e.on, e.mode, e.needs), (Trigger::MANUAL, None, Status::default()));
    }

    #[test]
    fn critico_fixo_vira_a_media() {
        let mut e = Effect::new(Zone::Mult, 80.0, "pode acertar criticamente, com uma Taxa CRIT fixa de 80% e um Dano CRIT fixo de 275%");
        fixed_crit(&mut e);
        assert_eq!(e.value(1), 140.0);
    }

    #[test]
    fn tabelas_so_falam_de_elos_que_existem() {
        assert!(FIXES.iter().all(|x| x.1.starts_with('c')));
        assert!(LINKS.iter().map(|x| x.1).chain(MORE.iter().map(|x| x.1)).chain(AGAIN.iter().map(|x| x.1)).chain(SUMMONS.iter().map(|x| x.1)).all(|c| (1..=6).contains(&c)));
    }
}
