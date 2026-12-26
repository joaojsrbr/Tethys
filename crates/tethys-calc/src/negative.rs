//! O dano próprio dos efeitos negativos: Estridência, Erosão, Estouro, Esfoladura e Clarão.
//!
//! Não sai de atributo nenhum. A base vem dos acúmulos no alvo (e, em três deles, do nível de quem
//! aplicou) e só cresce com o que fala do próprio efeito ou enfraquece o alvo. Fórmulas e valores: The
//! Wuwa Calculator, "Negative Effects and Tune Break" (ver `docs/DATA_SOURCES.md`).
//!
//! O jogo não publica de quanto em quanto tempo cada um age nem quanto dura uma animação. Por isso a
//! conta não adivinha quantas vezes ele sai: cada vez é um passo da sequência (`neg4.3` = Erosão com
//! 3 acúmulos), que a pessoa põe na aba Rotação. Só entra sozinho o que o texto do jogo garante (ver
//! [`crate::routes`]).

use crate::effect::{Kinds, Status};
use crate::formula::{tune_level, Stat};
use crate::kit::{Group, Hit, Move};

/// Quem aplica, o elemento, o nome e quantos acúmulos cabem sem nada que aumente o limite.
pub const ALL: [(Status, u8, &str, u8); 5] = [
    (Status::CHAFE, 1, "Esfoladura Criogênica", 10),
    (Status::BURST, 2, "Estouro Térmico", 10),
    (Status::FLARE, 3, "Clarão Voltaico", 10),
    (Status::EROSION, 4, "Erosão Pneumática", 3),
    (Status::FRAZZLE, 5, "Estridência Fotônica", 10),
];

/// O máximo que a tabela da fonte cobre em todos.
pub const TOP: u8 = 12;

/// Dano de base no nível 90 por acúmulo, de 1 a 12.
const CHAFE: [f64; TOP as usize] = [900.0, 1632.0, 2364.0, 3096.0, 3827.0, 4559.0, 5291.0, 6023.0, 6755.0, 7487.0, 9982.0, 12_477.0];
const BURST: [f64; TOP as usize] = [3087.0, 5596.0, 8105.0, 10_614.0, 13_123.0, 15_632.0, 18_141.0, 20_650.0, 23_159.0, 25_668.0, 34_225.0, 42_780.0];
const FLARE: [f64; TOP as usize] = [1837.0, 3330.0, 4824.0, 6317.0, 7811.0, 9304.0, 10_798.0, 12_291.0, 13_785.0, 15_278.0, 22_208.0, 28_794.0];
const FRAZZLE: [f64; TOP as usize] = [1106.0, 2002.0, 2897.0, 3793.0, 4689.0, 5585.0, 6480.0, 7376.0, 8272.0, 9168.0, 12_224.0, 15_280.0];

/// A Mordida Criogênica que a Neve Fina da Hiyuki causa a mais, por 100% de multiplicador: não olha
/// quantos acúmulos o alvo tem. Mesma fonte (Modulation: 3.747,48 com os 102% do texto).
const FINE_SNOW: f64 = 3674.0;

/// O golpe da Neve Fina, com o multiplicador que a habilidade diz (102% = 10200).
pub fn fine_snow(rate: u32) -> Hit {
    Hit { rates: vec![rate], n: 1, flat: 0.0, element: 1, stat: Stat::Negative(1, 0), kinds: Kinds::NEGATIVE }
}

/// O dano de uma vez, antes do alvo e dos bônus.
pub fn base(element: u8, stacks: u8, level: u32) -> f64 {
    if (element, stacks) == (1, 0) {
        return FINE_SNOW * tune_level(level) / tune_level(90);
    }
    let n = stacks.min(TOP);
    let Some(i) = n.checked_sub(1).map(usize::from) else { return 0.0 };
    // A fonte só escala estes três com o nível; Erosão e Estridência ela dá prontas.
    let grown = |t: &[f64]| t[i] * tune_level(level) / tune_level(90);
    match element {
        1 => grown(&CHAFE),
        2 => grown(&BURST),
        3 => grown(&FLARE),
        4 if n == 1 => 1655.1,
        4 => 4133.45 * n as f64 - 4132.37,
        5 => FRAZZLE[i],
        _ => 0.0,
    }
}

pub fn key(element: u8, stacks: u8) -> String {
    format!("neg{element}.{stacks}")
}

/// O passo `neg4.3` como golpe.
pub fn move_of(key: &str) -> Option<Move> {
    let (e, n) = key.strip_prefix("neg")?.split_once('.')?;
    let (e, n): (u8, u8) = (e.parse().ok()?, n.parse().ok()?);
    let (_, _, name, _) = ALL.iter().find(|x| x.1 == e)?;
    if !(1..=TOP).contains(&n) {
        return None;
    }
    let hit = Hit { rates: vec![10_000], n: 1, flat: 0.0, element: e as u32, stat: Stat::Negative(e, n), kinds: Kinds::NEGATIVE };
    let name = format!("{name}, {n} {}", if n == 1 { "acúmulo" } else { "acúmulos" });
    Some(Move { key: key.into(), name, group: Group::Negative, hits: vec![hit], kinds: Kinds::NEGATIVE, sure: true, form: false })
}

/// O que oferecer a um time que aplica `has`: com 1 acúmulo, a meio caminho e no limite.
pub fn offers(has: Status) -> Vec<Move> {
    let of = |x: &(Status, u8, &str, u8)| [1, x.3.div_ceil(2), x.3].map(|n| key(x.1, n));
    ALL.iter().filter(|x| has.has(x.0)).flat_map(of).filter_map(|k| move_of(&k)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::{average, factors, Base, Enemy, Zone, Zones};

    /// O painel da fonte, contra nível 100 e 20% de RES: 0,488 de DEF e 0,8 de RES.
    #[test]
    fn numero_da_fonte() {
        let f = factors(Stat::Negative(5, 10), &Base::default(), &Zones::default(), 90, &Enemy::default());
        assert!((average(&f, 10_000, 0.0) - 9168.0 * 0.488432 * 0.8).abs() < 2.0);
        assert_eq!(base(4, 3, 90).round(), 8268.0);
        assert!(base(2, 10, 80) < base(2, 10, 90) && base(5, 10, 80) == base(5, 10, 90));
        assert_eq!((base(5, 0, 90), base(9, 3, 90)), (0.0, 0.0));
        assert!((base(1, 0, 90) * 1.02 - 3747.48).abs() < 0.1);
    }

    #[test]
    fn passo_da_sequencia() {
        let m = move_of("neg4.3").unwrap();
        assert_eq!((m.name.as_str(), m.group), ("Erosão Pneumática, 3 acúmulos", Group::Negative));
        for bad in ["neg4", "neg6.3", "neg4.0", "neg4.99", "a0", "eco"] {
            assert!(move_of(bad).is_none(), "{bad}");
        }
        assert_eq!(offers(Status::EROSION).iter().map(|m| m.key.as_str()).collect::<Vec<_>>(), ["neg4.1", "neg4.2", "neg4.3"]);
        assert!(offers(Status::SHIELD).is_empty());
    }

    /// Só o que fala do efeito, ou o que enfraquece o alvo, muda o dano dele.
    #[test]
    fn que_bonus_entra() {
        let s = Stat::Negative(4, 3);
        assert!(!s.takes(Zone::Bonus, false) && !s.takes(Zone::Crit, false) && !s.takes(Zone::Ignore, false));
        assert!(s.takes(Zone::Amp, true) && s.takes(Zone::ResDown, false) && s.takes(Zone::DefDown, false) && s.takes(Zone::Taken, false));
    }
}
