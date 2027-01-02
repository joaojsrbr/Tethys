//! O elemento de cada eco.
//!
//! A lista da Encore traz um `Element` que não bate com a habilidade em mais da metade dos ecos (nos
//! novos vem quase sempre Fotônico). O certo sai do que já está guardado, nesta ordem:
//!
//! 1. o dano que a habilidade causa;
//! 2. sem dano, ou com dano físico, o elemento do inimigo de onde o eco sai, se ele tem um só;
//! 3. sem nenhum dos dois, o eco fica sem elemento.
//!
//! Roda ao ler a biblioteca, e não no sync: assim vale também para quem sincronizou antes.

use crate::model::{Echo, Element, Monster};
use std::collections::HashMap;

/// `skills`: o texto da habilidade de cada eco, no idioma `lang`.
pub(crate) fn settle(lang: &str, elements: &[Element], monsters: &[Monster], skills: &HashMap<u32, String>, echoes: &mut [Echo]) {
    // Palavra → elemento. "Físico" só existe nos inimigos: não é elemento de Resonator (`None`).
    let mut words: Vec<(String, Option<u32>)> = elements.iter().filter_map(|e| Some((e.name.get(lang)?.to_lowercase(), Some(e.id)))).collect();
    for n in monsters.iter().filter_map(|m| m.element_name.get(lang)).map(|n| n.to_lowercase()) {
        if !n.is_empty() && !words.iter().any(|(w, _)| *w == n) {
            words.push((n, None));
        }
    }
    let of = |m: &Monster| {
        let n = m.element_name.get(lang)?.to_lowercase();
        words.iter().find(|(w, _)| *w == n)?.1
    };
    for e in echoes {
        let mut from: Vec<&Monster> = monsters.iter().filter(|m| is_twin_icon(e, m)).collect();
        if from.is_empty() {
            from = monsters.iter().filter(|m| is_twin_name(e, m)).collect();
        }
        let origin = from.first().and_then(|m| of(m)).filter(|x| from.iter().all(|m| of(m) == Some(*x)));
        e.element_id = skills.get(&e.id).and_then(|t| cited(t, &words)).or(origin);
    }
}

fn is_twin_icon(e: &Echo, m: &Monster) -> bool {
    e.icon.is_some() && m.icon == e.icon
}

fn is_twin_name(e: &Echo, m: &Monster) -> bool {
    m.name.iter().any(|(l, n)| !n.is_empty() && e.name.get(l) == Some(n))
}

/// O primeiro elemento que o texto cita. O dano vem antes dos bônus que a habilidade dá: "causa dano
/// Criogênico … e ganha 12% de dano Pneumático" é Criogênico.
fn cited(text: &str, words: &[(String, Option<u32>)]) -> Option<u32> {
    let text = text.to_lowercase();
    words.iter().filter_map(|(w, id)| Some((text.find(w.as_str())?, *id))).min_by_key(|x| x.0)?.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Localized;

    fn name(t: &str) -> Localized {
        Localized::from([("pt".to_owned(), t.to_owned())])
    }

    #[test]
    fn vem_da_habilidade_e_depois_do_inimigo() {
        let element = |id, n: &str| Element { id, key: n.to_owned(), name: name(n), icon: None };
        let monster = |id, n: &str, el: &str| Monster { id, name: name(n), class: 1, element_name: name(el), element_icon: None, icon: None, description: None, source_order: 0 };
        let elements = [element(1, "Criogênico"), element(4, "Pneumático"), element(5, "Fotônico")];
        let monsters = [
            monster(1, "Lobo", "Pneumático"),
            monster(3, "Nimbo", "Pneumático"),
            monster(4, "Braçal", "Físico"),
            monster(5, "Prisma", "Criogênico"),
            monster(6, "Muitos", "Criogênico"),
            monster(7, "Muitos", "Pneumático"),
        ];
        let cases = [
            ("Lobo", "Causa 48% de **dano Criogênico**.", Some(1)),
            ("Kelpie", "Causa dano Criogênico e dá bônus de dano Criogênico e de dano Pneumático.", Some(1)),
            ("Nimbo", "Restaura o HP.", Some(4)),
            ("Braçal", "Causa dano físico. Com Lucy, causa dano Fotônico.", None),
            ("Prisma", "Causa dano físico.", Some(1)),
            ("Muitos", "Concede um escudo.", None),
        ];
        let skills = (1..).zip(&cases).map(|(id, c)| (id, c.1.to_owned())).collect();
        // Todos chegam com o Fotônico que a lista traz.
        let mut echoes: Vec<Echo> = (1..)
            .zip(&cases)
            .map(|(id, c)| Echo { id, name: name(c.0), class: 0, element_id: Some(5), icon: None, sonatas: vec![], source_order: 0, has_detail: true, cost: None, equippable: false })
            .collect();
        settle("pt", &elements, &monsters, &skills, &mut echoes);
        for (e, c) in echoes.iter().zip(&cases) {
            assert_eq!(e.element_id, c.2, "{}", c.0);
        }
    }
}
