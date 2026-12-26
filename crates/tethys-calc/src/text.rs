//! O texto do jogo em pedaços que dá para ler: sem acento, sem marcação e uma frase por vez.

use regex_lite::Regex;
use std::sync::OnceLock;

/// Uma expressão compilada uma vez só.
#[macro_export]
#[doc(hidden)]
macro_rules! re {
    ($s:expr) => {{
        static R: std::sync::OnceLock<regex_lite::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex_lite::Regex::new($s).expect("expressão fixa"))
    }};
}
pub(crate) use re;

/// Minúsculas e sem acento, uma letra por letra.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c,
        })
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect()
}

/// Tira os destaques `**` e as marcas de botão do jogo.
pub fn clean(t: &str) -> String {
    let t = re!(r"\{Cus:Ipt,Touch=([^ }]*)[^}]*\}").replace_all(t, "$1");
    let t = re!(r"\{Cus:Sap,S=(\S+) P=(\S+)[^}]*\}").replace_all(&t, "$2");
    let t = t.replace("**", "").replace('·', "");
    re!(r"[ \t\u{a0}]+").replace_all(&t, " ").trim().to_string()
}

/// Número como aparece em português ou em inglês. Pedaço das expressões maiores.
pub(crate) const N: &str = r"\d+(?:[.,]\d+)?";

pub(crate) fn num(s: &str) -> f64 {
    s.trim().trim_end_matches('%').replace(',', ".").parse().unwrap_or(0.0)
}

/// `12/15/18/21/24` → os cinco valores.
pub(crate) fn nums(s: &str) -> Vec<f64> {
    s.split('/').map(num).collect()
}

/// Abreviações com ponto no meio da frase ("Regen. de Energia", "Dano crít. de").
fn abbreviations() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b(Regen|regen|[Cc]r[ií]t|CRIT|[Vv]eloc|adic)\.(\s+[a-zà-ÿ(E])").expect("expressão fixa"))
}

/// As frases de um texto. O ponto de número ("22.5%") e o de abreviação não separam.
pub fn sentences(t: &str) -> Vec<String> {
    const DOT: char = '\u{2024}';
    let t = abbreviations().replace_all(t, format!("${{1}}{DOT}${{2}}"));
    let t = re!(r"\b([Mm][aá]x)\.").replace_all(&t, format!("${{1}}{DOT}"));
    // Em inglês, "Crit. DMG" e "Crit. Rate" também não fecham a frase.
    let t = re!(r"\bCrit\. (DMG|Rate)").replace_all(&t, format!("Crit{DOT} ${{1}}"));
    let c: Vec<char> = t.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    for (i, &ch) in c.iter().enumerate() {
        let cut = match ch {
            '\n' | ';' => true,
            '.' => {
                let digit = i > 0 && c[i - 1].is_ascii_digit();
                let end = c.get(i + 1).is_none_or(|n| n.is_whitespace());
                let upper = c[i + 1..].iter().find(|n| !n.is_whitespace()).is_none_or(|n| n.is_uppercase());
                i > 0 && end && (!digit || upper)
            }
            _ => false,
        };
        if cut {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().replace(DOT, ".")).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frases_nao_cortam_numero_nem_abreviacao() {
        let t = clean("O **ATQ** aumenta em **22.5%** por 15 s. A Regen. de Energia sobe 10%.\nDura 5s; até 3 vezes (máx. 12%).");
        assert_eq!(sentences(&t), ["O ATQ aumenta em 22.5% por 15 s", "A Regen. de Energia sobe 10%", "Dura 5s", "até 3 vezes (máx. 12%)"]);
        assert_eq!(fold("Aniquilação Crítica"), "aniquilacao critica");
        assert_eq!(nums("12/15.5/18"), [12.0, 15.5, 18.0]);
    }
}
