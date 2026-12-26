//! A conta de um golpe, como o cliente do jogo faz.
//!
//! ```text
//! golpe = ⌈ (taxa × atributo + fixo) × crítico × DEF × (1 + bônus) × RES × (1 + dano sofrido) × (1 + amplificação) ⌉
//! ```
//!
//! Na Ruptura de Sintonia, no Hack e na Constância a base sai do nível, e entra mais um fator:
//! `1 + Bônus de Ruptura ÷ 100`.
//!
//! Tudo o que é porcentagem entra em **décimos de milésimo** (24,44% = 2444), que é como o jogo
//! guarda. Por isso as somas são inteiras e não acumulam erro. Os fatores que o jogo faz em precisão
//! simples (`f32`) são feitos em `f32` aqui também: num valor que cai em cima de um inteiro, a
//! diferença entre as duas precisões muda o arredondamento, e o número da tela muda em 1.
//!
//! - **Atributo:** `⌊base × (1 + Σ%) + Σ fixo⌋`.
//! - **Golpe:** arredondado **para cima**, um por um. "12%×4" são quatro golpes e quatro
//!   arredondamentos, não um golpe de 48%.
//! - **Defesa:** `(800 + 8 × nível) / (800 + 8 × nível + DEF)`.
//! - **Resistência:** abaixo de zero só a metade conta; de 80% para cima vale `1 / (1 + 5 × RES)`.
//!
//! Conferido com um número medido no jogo (teste [`tests::numero_medido_no_jogo`]).

use crate::negative;

/// `0.0001f` promovido a dupla precisão: é com este número que o jogo transforma taxa em fração.
const RATE: f64 = 0.0001f32 as f64;

/// Parcelas em que um bônus pode entrar. O que cai na mesma soma; o que cai em parcelas diferentes
/// multiplica.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    /// ATQ, HP e DEF em porcentagem do valor base.
    Atk,
    Hp,
    Def,
    /// ATQ, HP e DEF fixos.
    AtkFlat,
    HpFlat,
    DefFlat,
    /// Bônus de dano (de elemento, de tipo de golpe ou de tudo): a mesma soma no jogo.
    Bonus,
    Amp,
    Crit,
    CritDmg,
    /// Ignorar DEF do alvo.
    Ignore,
    /// Reduzir a DEF do alvo.
    DefDown,
    /// Reduzir ou ignorar a RES do alvo.
    ResDown,
    /// O alvo sofre mais dano.
    Taken,
    /// O multiplicador do golpe aumenta.
    Mult,
    Er,
    Heal,
    /// Bônus de Ruptura de Sintonia, em pontos: cada um dá 1% ao dano de Ruptura, de Hack e de
    /// Constância. É dele que crescem também os bônus de quem responde à Tensão de Sintonia.
    Boost,
    /// Taxa de Acúmulo de Dissonância, em porcentagem acima dos 100% de todo mundo. Não entra em golpe
    /// nenhum: só faz crescer o Bônus de Ruptura (Denia, Anna) e o ATQ da Auréola Estelar.
    Pace,
}

pub const ZONES: usize = 19;

impl Zone {
    pub const ALL: [Zone; ZONES] = [
        Zone::Atk, Zone::Hp, Zone::Def, Zone::AtkFlat, Zone::HpFlat, Zone::DefFlat, Zone::Bonus, Zone::Amp, Zone::Crit, Zone::CritDmg, Zone::Ignore, Zone::DefDown, Zone::ResDown, Zone::Taken, Zone::Mult,
        Zone::Er, Zone::Heal, Zone::Boost, Zone::Pace,
    ];
    /// Valor fixo (em pontos), e não porcentagem.
    pub fn flat(self) -> bool {
        matches!(self, Zone::AtkFlat | Zone::HpFlat | Zone::DefFlat | Zone::Boost)
    }
    /// O valor de tela ("22%" ou "40") nas unidades da conta.
    pub fn units(self, v: f64) -> i64 {
        if self.flat() { v.round() as i64 } else { (v * 100.0).round() as i64 }
    }
}

/// A soma de cada parcela: décimos de milésimo nas porcentagens, pontos nos fixos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Zones(pub [i64; ZONES]);

impl Zones {
    pub fn get(&self, z: Zone) -> i64 {
        self.0[z as usize]
    }
    pub fn add(&mut self, z: Zone, v: i64) {
        self.0[z as usize] += v;
    }
    pub fn plus(mut self, o: &Zones) -> Zones {
        for (a, b) in self.0.iter_mut().zip(&o.0) {
            *a += b;
        }
        self
    }
    pub fn minus(mut self, o: &Zones) -> Zones {
        for (a, b) in self.0.iter_mut().zip(&o.0) {
            *a -= b;
        }
        self
    }
}

/// Atributo de que um golpe escala.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    #[default]
    Atk,
    Hp,
    Def,
    /// Ruptura de Sintonia e Hack: não usam atributo nenhum, só o nível de quem bate.
    Tune,
    /// Constância de Sintonia: a mesma base da Ruptura, sem passar pela DEF nem pela RES do alvo.
    Steady,
    /// Efeito negativo (elemento, acúmulos): a base vem dos acúmulos no alvo.
    Negative(u8, u8),
}

impl Stat {
    pub fn zones(self) -> (Zone, Zone) {
        match self {
            Stat::Atk => (Zone::Atk, Zone::AtkFlat),
            Stat::Hp => (Zone::Hp, Zone::HpFlat),
            Stat::Def => (Zone::Def, Zone::DefFlat),
            Stat::Tune | Stat::Steady | Stat::Negative(..) => (Zone::Heal, Zone::Heal),
        }
    }
    /// A parcela entra na conta deste golpe? A Ruptura e o Hack ignoram ATQ, crítico, amplificação e
    /// os bônus que não falam deles; o que enfraquece o alvo continua valendo, e o Bônus de Ruptura só
    /// vale para eles. O efeito negativo é igual, sem o Bônus de Ruptura, e também não aproveita quem
    /// ignora DEF em geral. `own` = o bônus fala deste dano.
    pub fn takes(self, zone: Zone, own: bool) -> bool {
        let weakens = matches!(zone, Zone::DefDown | Zone::ResDown | Zone::Taken);
        match self {
            _ if zone == Zone::Pace => false,
            _ if zone == Zone::Boost => matches!(self, Stat::Tune | Stat::Steady),
            Stat::Tune => own || weakens || zone == Zone::Ignore,
            Stat::Steady => own && !matches!(zone, Zone::Ignore | Zone::DefDown | Zone::ResDown) || zone == Zone::Taken,
            Stat::Negative(..) => own || weakens,
            _ => true,
        }
    }
    /// Não usa atributo de quem bate.
    pub fn fixed(self) -> bool {
        matches!(self, Stat::Tune | Stat::Steady | Stat::Negative(..))
    }
}

/// Valores base (personagem no nível, mais o ATQ da arma), sem arredondar.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Base {
    pub atk: f64,
    pub hp: f64,
    pub def: f64,
}

impl Base {
    pub fn of(&self, s: Stat) -> f64 {
        match s {
            Stat::Atk => self.atk,
            Stat::Hp => self.hp,
            Stat::Def => self.def,
            Stat::Tune | Stat::Steady | Stat::Negative(..) => 0.0,
        }
    }
}

/// O atributo final: `⌊⌊base⌋ × (1 + Σ%) + Σ fixo⌋`.
///
/// O valor da ficha chega pronto do servidor e o cliente só corta as casas. Por isso a conta aqui é
/// com inteiros: 1025 com 60% dá 1640 em ponto, e não 1639,9999.
pub fn attribute(base: f64, pct: i64, flat: i64) -> f64 {
    (base.floor() * (10_000 + pct) as f64 / 10_000.0 + flat as f64).floor().max(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Enemy {
    pub level: u32,
    /// Resistência ao elemento do golpe, em porcentagem.
    pub res: f64,
}

/// O alvo das duas contas da comunidade com que o app se compara: nível 100 e 20% de resistência.
impl Default for Enemy {
    fn default() -> Self {
        Self { level: 100, res: 20.0 }
    }
}

/// Quanto vale 100% de um golpe de Ruptura de Sintonia ou de Hack em cada nível, do 1 ao 90. Fonte:
/// The Wuwa Calculator, "Negative Effects and Tune Break" (tabela "Tune level value").
#[rustfmt::skip]
const TUNE_LEVEL: [f64; 90] = [
    0.7977, 0.8477, 0.8972, 0.8984, 0.8929, 0.9479, 0.9957, 1.0496, 1.1030, 1.1491,
    1.2536, 1.3050, 1.3816, 1.4318, 1.4815, 1.5562, 1.6364, 1.6844, 1.7882, 2.1212,
    2.5313, 2.6788, 2.8371, 2.9635, 3.3437, 3.4968, 3.9852, 4.5409, 4.8474, 5.3351,
    5.8420, 6.3035, 6.7903, 7.2962, 7.8096, 8.3188, 8.8295, 9.3649, 9.9483, 10.5251,
    10.6516, 11.4440, 12.1753, 13.0117, 14.0069, 15.3781, 16.7942, 18.3634, 20.0300, 21.7932,
    23.6518, 25.7124, 27.8126, 30.0587, 32.4492, 35.0358, 37.7112, 40.5798, 43.5874, 46.7851,
    50.1192, 53.6405, 57.3473, 61.2896, 65.3627, 69.7193, 74.2549, 79.0190, 83.9590, 89.2254,
    94.6643, 100.3751, 106.3555, 112.6037, 119.1176, 125.8953, 133.0341, 140.3829, 148.0883, 156.0987,
    164.4608, 173.1723, 182.1819, 191.5364, 201.2820, 211.4160, 221.9360, 232.7912, 244.1236, 255.8343,
];

/// Multiplicador da Dissonância cheia num Soberano ou Calamidade (14 × 2,8), da mesma fonte.
const OFF_TUNE: f64 = 39.2;

/// O valor do nível na tabela, a mesma dos efeitos negativos.
pub(crate) fn tune_level(level: u32) -> f64 {
    TUNE_LEVEL[(level.clamp(1, 90) - 1) as usize]
}

/// A base de um golpe de Ruptura ou de Hack.
pub fn tune_base(level: u32) -> f64 {
    tune_level(level) * OFF_TUNE
}

/// DEF de um inimigo comum no nível `level`.
pub fn enemy_def(level: u32) -> f64 {
    792.0 + 8.0 * level as f64
}

/// Quanto do dano passa pela DEF. A redução mexe no atributo do alvo (que arredonda para baixo);
/// ignorar tira depois, na conta.
pub fn defense(level: u32, enemy: u32, ignore: i64, down: i64) -> f64 {
    let def = (enemy_def(enemy) as f32 * (1.0 - down.clamp(0, 10_000) as f32 * 0.0001f32)).floor();
    let ign = ignore as f32 * 0.0001f32;
    (1.0f32 / (def * (1.0 - ign) / (800.0 + level as f32 * 8.0) + 1.0)).min(2.0) as f64
}

/// Quanto do dano passa pela resistência. `res` em décimos de milésimo, já sem o que foi reduzido.
pub fn resistance(res: i64) -> f64 {
    let x = (res as f32 * 0.0001f32) as f64;
    if x <= 0.0 {
        1.0 - x / 2.0
    } else if x < 0.8 {
        1.0 - x
    } else {
        1.0 / (1.0 + x * 5.0)
    }
}

/// Os fatores de um golpe, separados para a tela explicar a conta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// Atributo final e o valor base de onde ele saiu.
    pub attr: f64,
    pub base: f64,
    pub mult: f64,
    pub bonus: f64,
    pub amp: f64,
    /// O Bônus de Ruptura de Sintonia, nos golpes que o usam.
    pub boost: f64,
    pub def: f64,
    pub res: f64,
    pub taken: f64,
    /// Chance usada (0 a 1) e a soma antes do teto de 100%.
    pub crit: f64,
    pub crit_raw: f64,
    pub crit_dmg: f64,
}

pub fn factors(stat: Stat, base: &Base, z: &Zones, level: u32, enemy: &Enemy) -> Factors {
    let one = |v: i64| (v as f32 * 0.0001f32) as f64;
    let (pct, flat) = stat.zones();
    let b = base.of(stat);
    let raw = z.get(Zone::Crit) as f64 / 10_000.0;
    let (attr, b) = match stat {
        Stat::Tune | Stat::Steady => (tune_base(level), tune_base(level)),
        Stat::Negative(e, n) => (negative::base(e, n, level), negative::base(e, n, level)),
        _ => (attribute(b, z.get(pct), z.get(flat)), b.floor()),
    };
    Factors {
        attr,
        base: b,
        mult: 1.0 + z.get(Zone::Mult) as f64 / 10_000.0,
        bonus: 1.0 + one(z.get(Zone::Bonus)),
        amp: (1.0 + z.get(Zone::Amp) as f64 * RATE).max(0.0),
        boost: if matches!(stat, Stat::Tune | Stat::Steady) { 1.0 + z.get(Zone::Boost) as f64 / 100.0 } else { 1.0 },
        def: if stat == Stat::Steady { 1.0 } else { defense(level, enemy.level, z.get(Zone::Ignore), z.get(Zone::DefDown)) },
        res: if stat == Stat::Steady { 1.0 } else { resistance((enemy.res * 100.0).round() as i64 - z.get(Zone::ResDown)) },
        taken: (1.0f32 + z.get(Zone::Taken) as f32 * 0.0001f32) as f64,
        crit: raw.clamp(0.0, 1.0),
        crit_raw: raw,
        crit_dmg: if stat.fixed() { one(z.get(Zone::CritDmg)).max(1.0) } else { one(z.get(Zone::CritDmg)) },
    }
}

/// O dano de um golpe só. Sem dano nenhum continua zero (o jogo não mostra "1").
pub fn hit(f: &Factors, rate: u32, flat: f64, crit: bool) -> f64 {
    let raw = (rate as f64 * f.mult * RATE * f.attr + flat) * if crit { f.crit_dmg } else { 1.0 } * f.def * f.bonus * f.res * f.taken * f.amp * f.boost;
    settle(raw).ceil().max(0.0)
}

/// Tira o ruído de ponto flutuante antes de arredondar para cima. As constantes em `f32` do jogo
/// somam alguns bilionésimos (0,0001 vira 0,0000999999975), e a ordem das multiplicações daqui não
/// é byte a byte a do cliente: sem isto, um golpe de 200 exatos poderia sair 201.
fn settle(x: f64) -> f64 {
    let r = x.round();
    if (x - r).abs() <= r.abs() * 1e-9 { r } else { x }
}

/// Média de um golpe: cada desfecho arredonda por si, como no jogo.
pub fn average(f: &Factors, rate: u32, flat: f64) -> f64 {
    let no = hit(f, rate, flat, false);
    if f.crit <= 0.0 {
        return no;
    }
    no * (1.0 - f.crit) + hit(f, rate, flat, true) * f.crit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um golpe visto no jogo: ATQ 707, taxa de 26,78%, 10% de bônus, sem crítico, em inimigo
    /// com 10% de resistência e defesa que deixa passar 51,37%. A conta dá 96,2 e o jogo mostra 97.
    #[test]
    fn numero_medido_no_jogo() {
        let f = Factors { attr: 707.0, base: 707.0, mult: 1.0, bonus: 1.1, amp: 1.0, boost: 1.0, def: 0.5136986, res: 0.9, taken: 1.0, crit: 0.05, crit_raw: 0.05, crit_dmg: 1.5 };
        assert_eq!(hit(&f, 2678, 0.0, false), 97.0);
    }

    #[test]
    fn defesa_e_resistencia() {
        // Mesmo nível 90: 1520 / (1520 + 1512).
        assert!((defense(90, 90, 0, 0) - 1520.0 / 3032.0).abs() < 1e-7);
        // Nível 100 do inimigo: 1520 / (1520 + 1592).
        assert!((defense(90, 100, 0, 0) - 1520.0 / 3112.0).abs() < 1e-7);
        // Ignorar tudo tira a defesa; reduzir arredonda a DEF para baixo antes.
        assert!((defense(90, 90, 10_000, 0) - 1.0).abs() < 1e-7);
        assert!((defense(90, 90, 0, 1_830) - 1520.0 / (1520.0 + (1512.0f64 * 0.817).floor())).abs() < 1e-7);
        for (res, want) in [(0, 1.0), (1000, 0.9), (-2000, 1.1), (4000, 0.6), (7999, 0.2001), (8000, 0.2), (10_000, 1.0 / 6.0)] {
            assert!((resistance(res) - want).abs() < 1e-6, "{res}");
        }
    }

    /// A planilha soma 62.688 de Ruptura (1600%) em cada time sem bônus de Ruptura, no inimigo dela.
    #[test]
    fn ruptura_da_planilha() {
        let f = factors(Stat::Tune, &Base::default(), &Zones::default(), 90, &Enemy::default());
        let v = average(&f, 160_000, 0.0);
        assert!((v / 62_688.0 - 1.0).abs() < 0.005, "{v}");
        assert!(!Stat::Tune.takes(Zone::Bonus, false) && Stat::Tune.takes(Zone::ResDown, false) && Stat::Atk.takes(Zone::Bonus, false));
    }

    /// O painel do Modulation (thewuwacalculator.com), nível 90 contra 100 e 20% de RES: a resposta da
    /// Lynae com 50 de Bônus de Ruptura, a Explosão Estelar com 10 e a Constância da Anna com 50, que
    /// não passa pela DEF nem pela RES.
    #[test]
    fn bonus_de_ruptura() {
        let hit = |stat, rate, boost| {
            let mut z = Zones::default();
            z.add(Zone::Boost, boost);
            average(&factors(stat, &Base::default(), &z, 90, &Enemy::default()), rate, 0.0)
        };
        for (got, want) in [(hit(Stat::Tune, 188_075, 50), 110_550.0), (hit(Stat::Tune, 59_643, 10), 25_709.0), (hit(Stat::Steady, 19_881, 50), 29_907.0)] {
            assert!((got / want - 1.0f64).abs() < 0.0005, "{got} {want}");
        }
        assert!(Stat::Tune.takes(Zone::Boost, false) && !Stat::Atk.takes(Zone::Boost, true) && !Stat::Negative(4, 1).takes(Zone::Boost, false));
        assert!(!Stat::Steady.takes(Zone::DefDown, false) && Stat::Steady.takes(Zone::Taken, false));
    }

    #[test]
    fn atributo_arredonda_para_baixo() {
        // 437,5 + 587,5 de base, 60% e 350 fixos: 1025 × 1,6 + 350.
        assert_eq!(attribute(437.5 + 587.5, 6000, 350), 1990.0);
        assert_eq!(attribute(1025.0, 3333, 0), 1366.0);
        assert_eq!(attribute(0.0, 5000, 0), 0.0);
    }

    #[test]
    fn cada_golpe_arredonda_por_si() {
        let f = Factors { attr: 1000.0, base: 1000.0, mult: 1.0, bonus: 1.0, amp: 1.0, boost: 1.0, def: 0.5, res: 0.9, taken: 1.0, crit: 0.5, crit_raw: 0.5, crit_dmg: 2.0 };
        // 10,1 → 11 em cada um dos quatro golpes; juntos num só seriam 41.
        let r = (10.1 / 1000.0 / 0.45 * 10_000.0_f64).round() as u32;
        assert_eq!(hit(&f, r, 0.0, false) * 4.0, 44.0);
        assert_eq!(hit(&f, r * 4, 0.0, false), 41.0);
        // Média: metade 11, metade ⌈20,2⌉.
        assert_eq!(average(&f, r, 0.0), 16.0);
    }

    #[test]
    fn valor_inteiro_nao_sobe_um() {
        let f = Factors { attr: 2000.0, base: 2000.0, mult: 1.0, bonus: 1.0, amp: 1.0, boost: 1.0, def: 1.0, res: 1.0, taken: 1.0, crit: 0.0, crit_raw: 0.0, crit_dmg: 1.5 };
        assert_eq!(hit(&f, 1000, 0.0, false), 200.0);
        assert_eq!(hit(&f, 0, 0.0, false), 0.0);
        // Valor fixo do texto do eco ("48%+96").
        assert_eq!(hit(&f, 4800, 96.0, false), 1056.0);
    }

    #[test]
    fn unidades_do_jogo() {
        assert_eq!(Zone::Crit.units(8.1), 810);
        assert_eq!(Zone::AtkFlat.units(50.0), 50);
        // Dez sorteios de 8,6% somam 86% exatos.
        assert_eq!((0..10).map(|_| Zone::Atk.units(8.6)).sum::<i64>(), 8600);
    }
}
