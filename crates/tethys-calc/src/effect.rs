//! Os bônus, lidos do texto que o próprio jogo mostra.
//!
//! O jogo não publica os bônus como números soltos: eles estão em frases ("Lançar a Habilidade Intro
//! aumenta o ATQ em 12% por 15 s"). Daqui sai, de cada porcentagem, em que **parcela** da conta ela
//! entra ([`Zone`]), para que elemento e tipo de golpe vale, quem recebe, o que liga e quantas vezes
//! acumula. O **valor** é sempre o do texto, então uma atualização do jogo não deixa número velho.
//!
//! O que a frase não deixa claro nunca entra na conta sozinho: fica com o gatilho
//! [`Trigger::MANUAL`], desligado, e a tela mostra a frase para a pessoa ligar.

use crate::formula::Zone;
use crate::text::{clean, fold, num, nums, re, sentences, N};
use regex_lite::Regex;
use std::sync::OnceLock;

/// Tipo do golpe, que diz que bônus vale para ele. É um conjunto: um bônus pode valer para vários.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Kinds(pub u16);

impl Kinds {
    pub const BASIC: Kinds = Kinds(1);
    pub const HEAVY: Kinds = Kinds(2);
    pub const LIBERATION: Kinds = Kinds(4);
    pub const INTRO: Kinds = Kinds(8);
    pub const SKILL: Kinds = Kinds(16);
    pub const ECHO: Kinds = Kinds(32);
    pub const OUTRO: Kinds = Kinds(64);
    pub const TUNE: Kinds = Kinds(128);
    pub const COORD: Kinds = Kinds(256);
    pub const HACK: Kinds = Kinds(512);
    pub const OTHER: Kinds = Kinds(1024);
    /// "Considerado Dano de Estridência Fotônica", de Erosão, de Mordida…: o golpe que recebe o que
    /// aumenta o dano do efeito negativo.
    pub const NEGATIVE: Kinds = Kinds(2048);
    /// Constância de Sintonia.
    pub const STEADY: Kinds = Kinds(4096);

    /// O tipo como a tabela do jogo numera.
    pub fn from_game(k: u8) -> Kinds {
        match k {
            0 => Kinds::BASIC,
            1 => Kinds::HEAVY,
            2 => Kinds::LIBERATION,
            3 => Kinds::INTRO,
            4 => Kinds::SKILL,
            5 => Kinds::ECHO,
            6 => Kinds::OUTRO,
            12 => Kinds::TUNE,
            14 => Kinds::HACK,
            15 => Kinds::STEADY,
            _ => Kinds::OTHER,
        }
    }
    pub fn any(self) -> bool {
        self.0 == 0
    }
    pub fn has(self, k: Kinds) -> bool {
        self.0 & k.0 != 0
    }
    pub fn with(self, k: Kinds) -> Kinds {
        Kinds(self.0 | k.0)
    }
    /// Os tipos do conjunto, um a um.
    pub fn each(self) -> impl Iterator<Item = Kinds> {
        (0..16).map(|b| Kinds(1 << b)).filter(move |k| self.has(*k))
    }
}

/// O que liga um bônus. Vazio = vale sempre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Trigger(pub u16);

impl Trigger {
    pub const ALWAYS: Trigger = Trigger(0);
    pub const BASIC: Trigger = Trigger(1);
    pub const HEAVY: Trigger = Trigger(2);
    pub const SKILL: Trigger = Trigger(4);
    pub const LIBERATION: Trigger = Trigger(8);
    pub const ECHO: Trigger = Trigger(16);
    pub const INTRO: Trigger = Trigger(32);
    pub const OUTRO: Trigger = Trigger(64);
    pub const HEAL: Trigger = Trigger(128);
    pub const HACK: Trigger = Trigger(256);
    /// Depende de algo que a rotação não diz: só vale se a pessoa ligar.
    pub const MANUAL: Trigger = Trigger(512);

    pub fn always(self) -> bool {
        self.0 == 0
    }
    pub fn has(self, t: Trigger) -> bool {
        self.0 & t.0 != 0
    }
    pub fn with(self, t: Trigger) -> Trigger {
        Trigger(self.0 | t.0)
    }
    fn without(self, t: Trigger) -> Trigger {
        Trigger(self.0 & !t.0)
    }
}

/// Estados que uma pessoa põe no alvo ou em si, e de que muitos bônus dependem. É um conjunto.
///
/// "Ao aplicar Clarão Voltaico, a Taxa CRIT aumenta" não diz quando na rotação: diz **quem** pode.
/// Se quem usa (ou o time, conforme a frase) aplica aquilo, o bônus vale; senão, não vale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Status(pub u16);

impl Status {
    pub const FRAZZLE: Status = Status(1);
    pub const EROSION: Status = Status(2);
    pub const BURST: Status = Status(4);
    pub const CHAFE: Status = Status(8);
    pub const BANE: Status = Status(16);
    pub const FLARE: Status = Status(32);
    /// Os seis efeitos negativos.
    pub const NEGATIVE: Status = Status(63);
    pub const RUPTURE: Status = Status(64);
    pub const STRAIN: Status = Status(128);
    pub const STEADY: Status = Status(256);
    /// Qualquer das reações de sintonia.
    pub const TUNE: Status = Status(64 | 128 | 256);
    pub const UNISON: Status = Status(512);
    pub const HACK: Status = Status(1024);
    pub const SHIELD: Status = Status(2048);
    /// O time inteiro é de um elemento só.
    pub const MONO: Status = Status(4096);
    /// Consome do alvo os acúmulos do efeito negativo que aplica.
    pub const SPENDS: Status = Status(8192);

    pub fn any(self) -> bool {
        self.0 == 0
    }
    pub fn has(self, s: Status) -> bool {
        self.0 & s.0 != 0
    }
    pub fn with(self, s: Status) -> Status {
        Status(self.0 | s.0)
    }
    pub fn without(self, s: Status) -> Status {
        Status(self.0 & !s.0)
    }
}

/// Como os textos chamam cada um (sem acento).
pub(crate) const STATUS: [(&str, Status); 14] = [
    ("estridencia foton", Status::FRAZZLE),
    ("erosao pneumat", Status::EROSION),
    ("estouro termic", Status::BURST),
    ("esfoladura criogen", Status::CHAFE),
    ("ruina aniquilant", Status::BANE),
    ("clarao voltaic", Status::FLARE),
    ("efeito negativo", Status::NEGATIVE),
    ("efeitos negativos", Status::NEGATIVE),
    ("estados negativos", Status::NEGATIVE),
    ("rompimento de sintonia", Status::RUPTURE),
    ("tensao de sintonia", Status::STRAIN),
    ("constancia de sintonia", Status::STEADY),
    ("ruptura de sintonia", Status::TUNE),
    ("unissono", Status::UNISON),
];

pub(crate) fn sentences_of(text: &str) -> Vec<String> {
    sentences(&clean(text))
}

pub(crate) fn status_in(p: &str) -> Status {
    let s = STATUS.iter().filter(|(w, _)| p.contains(w)).fold(Status::default(), |a, (_, s)| a.with(*s));
    let s = if p.contains("hack: oscilacao") { s.with(Status::HACK) } else { s };
    if re!(r"(ganhar|obter|recebe\w*) (um )?escudo").is_match(p) { s.with(Status::SHIELD) } else { s }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    #[default]
    Me,
    /// Quem entra no lugar dela.
    Next,
    Team,
}

/// Bônus que cresce com um atributo de quem o tem: "cada 1% de Regen. acima de 100% dá 0,5%, até 80%".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// De onde sai: [`Zone::Er`] ou [`Zone::Crit`].
    pub from: Zone,
    pub over: f64,
    pub per: f64,
    pub gain: f64,
    pub cap: f64,
}

impl Scale {
    /// O bônus, com o atributo em porcentagem.
    pub fn value(&self, stat: f64) -> f64 {
        (((stat - self.over).max(0.0) / self.per.max(1e-9)) * self.gain).min(self.cap)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub zone: Zone,
    /// Um valor, ou cinco (um por sintonização da arma).
    pub values: Vec<f64>,
    pub scale: Option<Scale>,
    pub element: Option<u32>,
    pub kinds: Kinds,
    /// Só estes golpes da ficha (vazio = todos).
    pub moves: Vec<String>,
    pub on: Trigger,
    /// Só o uso destes golpes liga (vazio = qualquer um do tipo do gatilho).
    pub when: Vec<String>,
    /// Estados de que a frase depende: basta um deles (vazio = nenhum).
    pub needs: Status,
    /// Quem usa tem de aplicar o estado; senão, vale o que o time aplicar.
    pub own: bool,
    /// Bônus de time que cada uma ganha por si: só chega a quem aplica o estado de [`Effect::needs`].
    pub each: bool,
    /// Um acúmulo por pessoa do time que aplica o estado de [`Effect::needs`] ("cada Ressonante só
    /// pode ativar este efeito uma vez"): o máximo da frase só existe com gente bastante.
    pub heads: bool,
    /// Um acúmulo por colega do mesmo elemento de quem dá o bônus.
    pub kin: bool,
    /// Quantas pessoas têm de aplicar o estado para ele valer ("com 3 acúmulos, …").
    pub least: u32,
    /// Cresce com o Rastro da Aemeath: os acúmulos saem do que o time inflige na sequência (ver
    /// [`crate::rules::trail`]).
    pub trail: bool,
    /// Bônus de time que não vale para quem o dá ("exceto por Aemeath").
    pub others: bool,
    /// O modo em que ele existe, para quem tem mais de um.
    pub mode: Option<u8>,
    /// Só vale com esta pessoa no time ("se Rover: Voltaico estiver na mesma equipe").
    pub beside: Option<u32>,
    pub who: Who,
    pub seconds: Option<f64>,
    pub max: u32,
    /// Quantos acúmulos cada uso que o liga dá.
    pub gain: u32,
    /// A frase do jogo de onde saiu.
    pub text: String,
    /// Trecho que diz a que golpe o bônus se refere (só para casar com a ficha).
    pub(crate) target: String,
}

impl Effect {
    pub fn new(zone: Zone, value: f64, text: &str) -> Self {
        Effect { zone, values: vec![value], scale: None, element: None, kinds: Kinds::default(), moves: vec![], on: Trigger::ALWAYS, when: vec![], needs: Status::default(), own: false, each: false, heads: false, kin: false, least: 0, trail: false, others: false, mode: None, beside: None, who: Who::Me, seconds: None, max: 1, gain: 1, text: text.into(), target: String::new() }
    }
    /// O valor na sintonização `rank` (1 a 5).
    pub fn value(&self, rank: u8) -> f64 {
        let i = (rank.max(1) as usize - 1).min(self.values.len().saturating_sub(1));
        self.values.get(i).copied().unwrap_or(0.0)
    }
}

const KINDS: [(&str, Kinds); 13] = [
    ("ataque basico", Kinds::BASIC),
    ("atq basico", Kinds::BASIC),
    ("ataques basicos", Kinds::BASIC),
    ("atq pesado", Kinds::HEAVY),
    ("ataque pesado", Kinds::HEAVY),
    ("habilidade de ressonancia", Kinds::SKILL),
    ("liberacao de ressonancia", Kinds::LIBERATION),
    ("habilidade de eco", Kinds::ECHO),
    ("habilidade intro", Kinds::INTRO),
    ("habilidade outro", Kinds::OUTRO),
    ("ruptura de sintonia", Kinds::TUNE),
    ("atq coordenado", Kinds::COORD),
    ("hack", Kinds::HACK),
];

/// "Dano de Erosão Pneumática": o nome do efeito negativo e o elemento dele.
const NEGATIVES: [(&str, u32); 7] = [
    ("esfoladura criogenica", 1),
    ("mordida criogenica", 1),
    ("estouro termico", 2),
    ("clarao voltaico", 3),
    ("erosao pneumatica", 4),
    ("estridencia fotonica", 5),
    ("ruina aniquilante", 6),
];

/// O efeito negativo de cujo dano a frase fala.
fn negative_in(p: &str) -> Option<u32> {
    NEGATIVES.iter().find(|(w, _)| p.contains(&format!("dano de {w}")) || p.contains(&format!("dano do {w}")) || p.contains(&format!("{w} dano"))).map(|x| x.1)
}

pub(crate) fn kinds_in(p: &str) -> Kinds {
    let base = if negative_in(p).is_some() { Kinds::NEGATIVE } else { Kinds::default() };
    KINDS.iter().filter(|(w, _)| p.contains(w)).fold(base, |a, (_, k)| a.with(*k))
}

const ELEMENTS: [(&str, u32); 6] = [("criogenic", 1), ("termic", 2), ("voltaic", 3), ("pneumatic", 4), ("fotonic", 5), ("aniquilant", 6)];

pub(crate) fn element_in(p: &str) -> Option<u32> {
    if let Some(e) = negative_in(p) {
        return Some(e);
    }
    ELEMENTS.iter().find(|(w, _)| ["dano ", "dano de ", "res ", "resistencia "].iter().any(|b| p.contains(&format!("{b}{w}")))).map(|x| x.1)
}

/// "ATQ" como atributo, e não como nome de golpe ("ATQ Básico").
fn atk_word(p: &str, not: &[&str]) -> bool {
    re!(r"\batq\b").find_iter(p).any(|m| {
        let after = p[m.end()..].trim_start();
        !(p[m.end()..].starts_with(' ') && not.iter().any(|w| after.starts_with(w)))
    })
}

/// Em que parcela entra a porcentagem de que `p` fala (`p` já sem acento).
fn zone_of(p: &str, sent: &str) -> Option<Zone> {
    if p.contains("multiplicador") {
        return Some(Zone::Mult);
    }
    if p.contains("ignor") && p.contains("def") {
        return Some(Zone::Ignore);
    }
    if re!(r"reduz|reducao").is_match(p) && re!(r"\bdef\b").is_match(p) {
        return Some(Zone::DefDown);
    }
    if re!(r"\bres\b|resistencia").is_match(p) {
        return (re!(r"ignor|reduz|diminu").is_match(&format!("{p}{sent}")) && !p.contains("interrup")).then_some(Zone::ResDown);
    }
    let not_damage = re!(r"taxa de acumulo|velocidade|veloc\.|escudo|\bcura\b|reducao|dano recebido|dano que ela recebe|vig\b|alcance|duracao|hp max|energia de (resson|concerto)|vibra").is_match(p);
    if not_damage && !re!(r"bonus de dano|taxa crit|dano crit").is_match(p) && !atk_word(p, &["basico", "pesado"]) {
        return None;
    }
    if re!(r"taxa (de )?crit").is_match(p) {
        return Some(Zone::Crit);
    }
    if re!(r"dano (crit\b|critico|crit\.)").is_match(p) {
        return Some(Zone::CritDmg);
    }
    if re!(r"regen(\.|eracao) de energia").is_match(p) {
        return Some(Zone::Er);
    }
    if p.contains("amplific") {
        return Some(Zone::Amp);
    }
    if re!(r"recebe|sofr").is_match(p) && p.contains("dano") && re!(r"alvo|inimig").is_match(p) {
        return Some(Zone::Taken);
    }
    if re!(r"bonus|dano ").is_match(&format!("{p} ")) && (p.contains("dano") || !kinds_in(p).any()) {
        return Some(Zone::Bonus);
    }
    if atk_word(p, &["basico", "pesado", "aereo", "coordenado", "normal", "aprimorado"]) {
        return Some(Zone::Atk);
    }
    if re!(r"\bdef\b").is_match(p) {
        return Some(Zone::Def);
    }
    re!(r"\bhp\b").is_match(p).then_some(Zone::Hp)
}

fn re_n(cell: &'static OnceLock<Regex>, pattern: impl FnOnce() -> String) -> &'static Regex {
    cell.get_or_init(|| Regex::new(&pattern()).expect("expressão fixa"))
}

macro_rules! ren {
    ($($t:tt)*) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        re_n(&R, || format!($($t)*))
    }};
}

const CAST: &str = r"\b(?:lanca(?:r|do|mento d[ea])?|usar?|liberar?|utilizar?|realizar?|ativar?|executar?|uso d[ea])\s+(?:a |o |uma |um |da |do )?(?:sua |seu )?";

/// O que liga o bônus, pela frase inteira.
fn triggers(s: &str) -> Trigger {
    let mut g = Trigger::ALWAYS;
    let mut add = |hit: bool, t: Trigger| {
        if hit {
            g = g.with(t);
        }
    };
    add(ren!(r"{CAST}habilidade intro|entra(r)? (no|em) campo com|habilidade intro ou").is_match(s), Trigger::INTRO);
    add(ren!(r"{CAST}(?:[^.%]{{0,60}} ou (?:a )?)?habilidades? de ressonancia").is_match(s), Trigger::SKILL);
    add(ren!(r"{CAST}(?:[^.%]{{0,60}} ou (?:a )?)?liberacao de ressonancia|liberacao de ressonancia (e|for) ").is_match(s), Trigger::LIBERATION);
    add(ren!(r"{CAST}(?:[^.%]{{0,30}} ou (?:a )?)?habilidades? de eco|causar dano de habilidade de eco").is_match(s), Trigger::ECHO);
    add(ren!(r"{CAST}(?:a |sua )?habilidade outro|habilidade outro e ativada").is_match(s), Trigger::OUTRO);
    add(ren!(r"(causar dano|{CAST}|liberar|acertar[^.%]{{0,20}} com|durante)[^.%]{{0,30}}(atq|ataques?)s? basicos?").is_match(s), Trigger::BASIC);
    add(ren!(r"(causar dano|{CAST}|liberar|acertar[^.%]{{0,20}} com)[^.%]{{0,40}}(atq|ataque) pesado").is_match(s), Trigger::HEAVY);
    add(re!(r"\bcura(r)?\b[^.%]{0,30}(ressonante|aliado|equipe)|fornecer cura").is_match(s), Trigger::HEAL);
    add(s.contains("hack: oscilacao") && re!(r"infligi|aplica").is_match(s), Trigger::HACK);
    g
}

/// A frase fala de uma condição.
fn conditional(s: &str) -> bool {
    re!(r"\b(ao|quando|enquanto|apos|cada vez|toda vez|sempre que|infligir|aplicar|acertar|causar|obter|alcancar|se|durante|ter 0|lancar|usar|com o maximo|com \d+ acumulos|fornecer|atacar|contra|permite)\b").is_match(s)
}

const NEXT: &str = r"proximo ressonante|ressonante (vindouro|que (entra|esta chegando|chega|entrar))|ressonante ativo|ressonantes? em campo|em campo da equipe";
const TEAM: &str = r"equipe|membros do grupo|todos os ressonantes|ressonantes proximos|aliados proximos|dos aliados|todos os aliados";

fn who_in(p: &str, outro_of: Option<&str>) -> Who {
    if ren!("{NEXT}").is_match(p) || outro_of.is_some_and(|f| !ren!("{TEAM}").is_match(f)) {
        Who::Next
    } else if ren!("{TEAM}").is_match(p) && !re!(r"portador|quem equipa|equipador").is_match(p) {
        Who::Team
    } else {
        Who::Me
    }
}

/// "Quando o portador inflige…" pede que seja ela; "quando a equipe inflige" ou "contra alvos com…",
/// não.
pub(crate) fn own_status(f: &str) -> bool {
    re!(r"\b(inflig\w*|aplic\w*|ganha\w*|obt\w*|ativ\w*)").is_match(f) && !re!(r"(ressonantes?|personage(m|ns)) d[ao] (equipe|time)[^.]{0,40}(inflig|aplic|obt|ganh)|qualquer ressonante").is_match(f)
}

fn tail(s: &str, n: usize) -> &str {
    let cut = s.char_indices().rev().nth(n.saturating_sub(1)).map_or(0, |x| x.0);
    &s[cut..]
}

fn head(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |x| &s[..x.0])
}

/// A porcentagem vem antes do que ela aumenta ("10% de Bônus de Dano").
fn follows(pos: &str) -> bool {
    let m = re!(r"^\s*(de |do |da |a mais |adicion\w+ (de )?)?(o |a |no |na |ao )?(bonus|dano|multiplicador|amplific|atq|def|taxa|def do|todo|regen|res |cura|ampliacao)").is_match(pos);
    m && !re!(r"^\s*(por|durante|e |,)").is_match(pos)
}

fn split_verbs(pre: &str) -> Vec<String> {
    let keep = re!(r",(\d)").replace_all(pre, "\u{1}$1");
    re!(r"\b(?:aumenta(?:ndo|m|r)?|concede(?:ndo|m|r)?|ganha(?:m|r)?|recebe(?:m)?|permite que|faz com que|obtem)\b|,|:")
        .split(&keep)
        .map(|x| x.replace('\u{1}', ","))
        .filter(|x| !x.trim().is_empty())
        .collect()
}

/// Todos os bônus de um texto. `outro` = é a Habilidade Outro, que vale para quem entra.
pub fn read(text: &str, outro: bool) -> Vec<Effect> {
    let text = clean(text);
    let fr = sentences(&text);
    let mut out: Vec<Effect> = vec![];
    for (i, s) in fr.iter().enumerate() {
        let f = fold(s);
        if let Some(mut v) = read_scale(s, &f, outro) {
            // "…; e cada 0,7% excedente": o limiar é o da frase anterior.
            if let (true, Some(last)) = (f.contains("excedente"), out.last().and_then(|e| e.scale.map(|s| (s.over, e.who)))) {
                for e in &mut v {
                    if let Some(sc) = e.scale.as_mut().filter(|s| s.over == 0.0) {
                        sc.over = last.0;
                        e.who = last.1;
                    }
                }
            }
            out.append(&mut v);
            continue;
        }
        let val = ren!(r"((?:{N}%?/){{4}}{N}|{N})\s?%");
        let ms: Vec<(usize, usize, String)> = val
            .captures_iter(&f)
            .filter_map(|c| {
                let m = c.get(1)?;
                let glued = f[..m.start()].chars().next_back().is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '/'));
                (!glued).then(|| (m.start(), c.get(0).map_or(m.end(), |x| x.end()), m.as_str().to_string()))
            })
            .collect();
        let next = fr.get(i + 1).map(|x| fold(x)).filter(|x| x.starts_with("este efeito"));
        // O aviso de "uma vez por pessoa" costuma vir na frase de baixo.
        let said = format!("{f} {}", fr.get(i + 1).map(|x| fold(x)).unwrap_or_default());
        let mut from = 0;
        for (j, (start, end, digits)) in ms.iter().enumerate() {
            let pre = &f[from..*start];
            let pos = &f[*end..ms.get(j + 1).map_or(f.len(), |x| x.0)];
            from = *end;
            // Dano do próprio golpe ("causa 120% do ATQ"), limite ou condição: não é bônus.
            if (re!(r"(caus\w*|equivalente a|igual a|adicional de|infligi\w* )\s*$").is_match(pre) || re!(r"^\s*(do|da) (atq|def|hp|dano|max|limite)").is_match(pos)) && !pre.contains("ignor") {
                continue;
            }
            if re!(r"(ate|a cada|para cada|cada|acima de|abaixo de|inferior a|superior a|exceder|alcancar|de pelo menos|atingir|limite de|maior que|menor que|perde|passa de|limitad\w+ a)\s*$").is_match(pre) {
                continue;
            }
            if re!(r"(a cada \d|para cada|cada ponto|por cada|baseado em)").is_match(&format!("{pre}{pos}")) {
                continue;
            }
            let after = follows(pos);
            let segs = split_verbs(pre);
            let seg = segs.iter().rev().find(|x| zone_of(tail(x, 150), "").is_some()).or(segs.last()).cloned().unwrap_or_default();
            if !after && re!(r"restaur|recuper").is_match(&seg) {
                continue;
            }
            let target = if after { pos.to_string() } else { seg };
            let body = if after { target.split(" por ").next().unwrap_or_default().to_string() } else { target.clone() };
            let mut z = zone_of(if after { &body } else { tail(&target, 150) }, if after { tail(pre, 40) } else { "" });
            if z == Some(Zone::ResDown) && target.contains("interrup") {
                z = None;
            }
            if after && z == Some(Zone::Bonus) && re!(r"amplific\w*(?: \w+){0,2} em\s*$|amplific[^%]{0,40}em\s*$").is_match(pre) {
                z = Some(Zone::Amp);
            }
            if after && tail(pre, 90).contains("ignor") && re!(r"\bdef\b").is_match(head(pos, 14)) {
                z = Some(Zone::Ignore);
            }
            // "amplifica X em 15% e Y em 25%": a segunda herda a amplificação.
            if z == Some(Zone::Bonus) && j > 0 && out.last().is_some_and(|e| e.zone == Zone::Amp) && re!(r"^\s*(,|e )").is_match(pre) && !re!(r"aument|bonus").is_match(&format!("{pre}{}", head(pos, 30))) {
                z = Some(Zone::Amp);
            }
            let Some(z) = z else { continue };
            // "reduz o dano recebido em 60%", "consome HP equivalentes a 15%": defesa, não dano.
            if z == Zone::Taken && re!(r"reduz\w* (?:todo )?o dano").is_match(&target) || (z == Zone::Hp && re!(r"equivalentes?|consumidos|convertid").is_match(&f)) {
                continue;
            }
            // "reduz o ATQ deles", "reduz o dano dessa instância": não ajuda a bater.
            if num(digits.split('/').next().unwrap_or_default()) == 0.0 || (z == Zone::Bonus && re!(r"\breduz|perde").is_match(&target)) {
                continue;
            }
            let mut part = body.clone();
            let mut inherit = None;
            if matches!(z, Zone::Ignore | Zone::DefDown) && after {
                part = re!(r",| e (?:seu|sua|o |a |ignor)").split(pre).last().unwrap_or_default().to_string();
                if re!(r"^\s*e ignor\w*\s*$").is_match(pre) {
                    inherit = out.last().map(|e| (e.element, e.kinds));
                }
            }
            let mut element = if matches!(z, Zone::Bonus | Zone::Amp | Zone::ResDown | Zone::Ignore) { element_in(&part) } else { None };
            let mut kinds = if matches!(z, Zone::Bonus | Zone::Amp | Zone::Ignore | Zone::Crit | Zone::CritDmg) { kinds_in(&part) } else { Kinds::default() };
            if let Some((e, k)) = inherit {
                element = e;
                kinds = k;
            }
            let g = triggers(&f);
            // Os tipos de golpe que sobem não são o gatilho: só contam se a frase tem condição.
            let real = g.without(Trigger::BASIC.with(Trigger::HEAVY).with(Trigger::HACK).with(Trigger::HEAL));
            let cond = conditional(&f) || !real.always();
            let on = match (cond, cond && !g.always()) {
                (_, true) => g,
                (true, false) => Trigger::MANUAL,
                _ if re!(r"cada acumulo|cada nivel").is_match(&f) => Trigger::MANUAL,
                _ => Trigger::ALWAYS,
            };
            let secs = ren!(r"(?:por|dura(?:ndo)?|duracao de|durante)\s+((?:{N}/){{4}}{N}|{N})\s?s");
            let secs2 = ren!(r"(?:por|dura(?:ndo)?|duracao de)\s+((?:{N}/){{4}}{N}|{N})\s?s");
            let secs3 = ren!(r"^este efeito dura ((?:{N}/){{4}}{N}|{N})\s?s");
            let first = |r: &Regex, t: &str| r.captures(t).and_then(|c| c.get(1).map(|m| nums(m.as_str())[0]));
            let seconds = first(secs, pos).or_else(|| first(secs2, &f)).or_else(|| next.as_deref().and_then(|n| first(secs3, n)));
            let rest = format!("{pos} {}{}", next.as_deref().unwrap_or_default(), if f.contains("acumul") { f.as_str() } else { "" });
            let max = re!(r"(?:acumul\w+[^.%]{0,24}(?:ate|maximo de)|maximo de|ate)\s+((?:\d+/){4}\d+|\d+)\s*(?:vez|acumul|vezes|/)")
                .captures(&rest)
                .or_else(|| re!(r"max\. de (\d+) acumulos").captures(&rest))
                .and_then(|c| c.get(1).map(|m| nums(m.as_str())[0] as u32))
                .unwrap_or(1)
                .max(1);
            let near = format!("{pre}{}{pos}", &f[*start..*end]);
            let mut who = who_in(&near, outro.then_some(f.as_str()));
            // O que enfraquece o alvo vale para o time todo; "ignorar" é só de quem bate.
            if who == Who::Me && (matches!(z, Zone::DefDown | Zone::Taken) || (z == Zone::ResDown && !near.contains("ignor"))) {
                who = Who::Team;
            }
            let needs = if on == Trigger::MANUAL || on == Trigger::HACK { status_in(&f) } else { Status::default() };
            out.push(Effect {
                zone: z,
                values: nums(digits),
                scale: None,
                element,
                kinds,
                moves: vec![],
                on,
                when: vec![],
                needs,
                own: own_status(&f),
                each: false,
                heads: re!(r"cada ressonante (so )?pode ativar (este|esse) efeito (apenas )?(uma|1) vez").is_match(&said),
                kin: false,
                least: 0,
                trail: false,
                others: who == Who::Team && re!(r"(outros|demais) ressonantes|ressonantes [^.%]{0,40}(exceto|alem de|que nao sejam)").is_match(&near),
                mode: None,
                beside: None,
                who,
                seconds,
                max,
                gain: 1,
                text: s.clone(),
                target: if z == Zone::Mult { if after { pos.into() } else { pre.into() } } else { f.clone() },
            });
        }
    }
    out
}

/// "Para cada 1% de Regen. de Energia acima de 100%, aumenta a Taxa CRIT em 0.5% (até 80%) e o Dano
/// CRIT em 1% (até 160%)". `None` se a frase não é dessas.
fn read_scale(s: &str, f: &str, outro: bool) -> Option<Vec<Effect>> {
    let cada = ren!(r"cada (?:({N})\s?%|ponto percentual)").captures(f)?;
    let at = cada.get(0)?;
    let near = head(&f[at.end()..], 40);
    // "cada ponto percentual acima desse valor": o atributo foi dito antes.
    let implied = re!(r"^\s*(acima|excedente)").is_match(near) && f[..at.start()].contains("regen. de energia");
    let from = if implied {
        Zone::Er
    } else if near.contains("taxa crit") {
        Zone::Crit
    } else if near.contains("regen") {
        Zone::Er
    } else {
        return None;
    };
    let per = cada.get(1).map_or(1.0, |m| num(m.as_str()));
    let over = ren!(r"(?:acima de|superior a|maior (?:do )?que|exceder|superar)\s*({N})\s?%").captures(f).and_then(|c| c.get(1).map(|m| num(m.as_str()))).unwrap_or(0.0);
    let mut out: Vec<Effect> = vec![];
    let mut last = 0;
    let all: Vec<_> = ren!(r"({N})\s?(%|pontos)").captures_iter(f).filter_map(|c| Some((c.get(0)?.start(), c.get(0)?.end(), num(c.get(1)?.as_str()), c.get(2)?.as_str() == "%"))).collect();
    let tailed = ren!(r"(?:ate|maximo|max\.|limite)[^%]{{0,25}}?({N})\s*[).]?\s*$").captures(f).and_then(|c| c.get(1).map(|m| num(m.as_str())));
    for (k, (a, b, v, pct)) in all.iter().enumerate() {
        let pre = &f[last..*a];
        last = *b;
        // O "cada 1%" e o limiar.
        if (*a >= at.start() && *a < at.end()) || re!(r"(acima de|superior a|maior (do )?que|exceder|superar)\s*$").is_match(pre) {
            continue;
        }
        if re!(r"(ate|maximo|max\.|limite)[^%]{0,25}$").is_match(pre) {
            if let Some(e) = out.last_mut().and_then(|e| e.scale.as_mut()) {
                e.cap = *v;
            }
            continue;
        }
        let pos = &f[*b..all.get(k + 1).map_or(f.len(), |x| x.0)];
        let body = if follows(pos) || re!(r"^\s*(de aumento|o atq|no atq)").is_match(pos) { pos.split(',').next().unwrap_or_default().to_string() } else { split_verbs(pre).into_iter().rev().find(|x| zone_of(tail(x, 150), "").is_some()).unwrap_or_default() };
        let Some(z) = zone_of(tail(&body, 150), "") else { continue };
        let z = match (z, pct) {
            (Zone::Atk, false) => Zone::AtkFlat,
            (z, _) => z,
        };
        let mut e = Effect::new(z, 0.0, s);
        e.scale = Some(Scale { from, over, per, gain: *v, cap: tailed.unwrap_or(f64::INFINITY) });
        e.element = if z == Zone::Bonus { element_in(&body) } else { None };
        e.kinds = if matches!(z, Zone::Bonus | Zone::Crit | Zone::CritDmg) { kinds_in(&body) } else { Kinds::default() };
        e.who = who_in(f, outro.then_some(f));
        e.on = Trigger::MANUAL;
        e.target = f.to_string();
        out.push(e);
    }
    out.retain(|e| e.scale.is_some_and(|s| s.cap.is_finite()));
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(t: &str) -> Effect {
        let v = read(t, false);
        assert_eq!(v.len(), 1, "{t}: {v:#?}");
        v.into_iter().next().unwrap()
    }

    #[test]
    fn bonus_com_gatilho_prazo_e_acumulo() {
        let e = one("Lançar a Habilidade Intro ou a Liberação de Ressonância aumenta o **ATQ** em **12%/15%/18%/21%/24%** por 15 s, acumulando até 2 vezes.");
        assert_eq!((e.zone, e.value(1), e.value(5), e.seconds, e.max, e.who), (Zone::Atk, 12.0, 24.0, Some(15.0), 2, Who::Me));
        assert!(e.on.has(Trigger::INTRO) && e.on.has(Trigger::LIBERATION) && !e.on.has(Trigger::MANUAL));
    }

    #[test]
    fn bonus_que_vale_sempre() {
        let e = one("O Dano Criogênico aumenta em 10%.");
        assert_eq!((e.zone, e.element, e.on), (Zone::Bonus, Some(1), Trigger::ALWAYS));
        let e = one("Aumenta em 15% o ATQ do Ressonante.");
        assert_eq!((e.zone, e.on), (Zone::Atk, Trigger::ALWAYS));
        // Nome de golpe não é o atributo ATQ.
        let e = one("Aumenta em 16% o bônus de dano de ATQ Básico.");
        assert_eq!((e.zone, e.kinds), (Zone::Bonus, Kinds::BASIC));
    }

    #[test]
    fn dano_do_golpe_nao_vira_bonus() {
        assert!(read("Ataca o alvo, causando Dano Térmico equivalente a 120% do ATQ.", false).is_empty());
        assert!(read("Restaura 20% de HP.", false).is_empty());
    }

    #[test]
    fn sem_gatilho_conhecido_fica_na_mao_da_pessoa() {
        let e = one("Ao aplicar Erosão Pneumática, a Taxa CRIT aumenta em 20% por 15 s.");
        assert_eq!((e.zone, e.on), (Zone::Crit, Trigger::MANUAL));
    }

    #[test]
    fn outro_vai_para_quem_entra() {
        let v = read("O Ressonante que entra tem o Dano Pneumático amplificado em 23% por 14 s.", true);
        assert_eq!((v[0].zone, v[0].who, v[0].element), (Zone::Amp, Who::Next, Some(4)));
    }

    #[test]
    fn bonus_que_cresce_com_atributo() {
        let v = read("Para cada 1% de Regen. de Energia de Mornye acima de 100%, aumenta a Taxa CRIT desta habilidade em 0.5% (até 80%) e o Dano CRIT em 1% (até 160%).", false);
        let got: Vec<_> = v.iter().map(|e| (e.zone, e.scale.unwrap().value(260.0), e.scale.unwrap().value(400.0))).collect();
        assert_eq!(got, [(Zone::Crit, 80.0, 80.0), (Zone::CritDmg, 160.0, 160.0)]);
        assert_eq!(v[0].scale.unwrap().value(150.0), 25.0);
        assert_eq!(v[0].scale.unwrap().value(90.0), 0.0);
        let v = read("para cada 1% de sua Regen. de Energia acima de 150%, o ATQ aumenta em 20 pontos, até o limite de 2600.", false);
        assert_eq!((v[0].zone, v[0].scale.unwrap().value(200.0)), (Zone::AtkFlat, 1000.0));
        // Shorekeeper: sem limiar, e o limite colado no número.
        let v = read("a Taxa CRIT dos aliados próximos aumenta: cada 0.2% de Regen. de Energia da Guardiã da Costa é convertida em 0.01% de aumento na Taxa CRIT, até um máximo de12.5%.", false);
        assert_eq!((v[0].zone, v[0].who), (Zone::Crit, Who::Team));
        assert!((v[0].scale.unwrap().value(200.0) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn dano_de_efeito_negativo_nao_e_de_todo_golpe() {
        let e = one("O Dano de Erosão Pneumática aumenta em 50%.");
        assert!(e.kinds.has(Kinds::NEGATIVE) && e.element == Some(4), "{e:#?}");
        assert!(!one("O Dano Pneumático aumenta em 50%.").kinds.has(Kinds::NEGATIVE));
    }
}
