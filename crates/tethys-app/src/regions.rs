//! De que lugar é cada Resonator, pelo perfil oficial dele: a mesma conta para as constelações do Céu e
//! para o Arquivo.

use crate::app::Store;
use crate::views::loc;
use std::collections::HashMap;
use tethys_sync::model::Library;

/// Facção a partir da "Afiliação" do perfil: (chave para agrupar, nome para mostrar). Fica com a
/// primeira afiliação quando há várias ("A; B"), tira aspas e artigo inicial ("O Fractiverso" e
/// "Fractiverso" são a mesma). Desconhecida ou censurada (▉█) não forma constelação.
fn faction_key(raw: &str) -> Option<(String, String)> {
    let first = raw.split(';').next()?.trim().trim_matches(|c| matches!(c, '"' | '“' | '”')).trim();
    let shown = ["O ", "A ", "Os ", "As "].iter().find_map(|a| first.strip_prefix(a)).unwrap_or(first).trim();
    let key = shown.to_lowercase();
    if key.is_empty() || key == "desconhecido" || key == "desconhecida" || !shown.chars().any(char::is_alphabetic) {
        return None;
    }
    Some((key, shown.to_string()))
}

/// O que o perfil diz de cada um de `ids`, na mesma ordem. `index`: onde cada id está em `ids`.
pub fn lore(store: &Store, lib: &Library, ids: &[u32], index: &HashMap<u32, usize>) -> Vec<Lore> {
    let raw = |id: u32, key: &str| store.detail(id).and_then(|d| d.profile.iter().find(|f| f.key == key).map(|f| f.value.clone())).unwrap_or_default();
    ids.iter()
        .map(|id| {
            let name = lib.resonator(*id).map(|r| loc(&r.name).to_string()).unwrap_or_default();
            let base = name.split_once(':').map(|(b, _)| b.trim().to_lowercase()).unwrap_or_default();
            let mates = store.detail(*id).and_then(|d| d.team.as_ref().map(|t| t.slots.iter().filter_map(|s| index.get(&s.main).copied()).collect())).unwrap_or_default();
            let pin = lib.resonator(*id).and_then(|r| r.name.get("en")).and_then(|en| pin_of(en));
            Lore { region: faction_key(&raw(*id, "country")), house: faction_key(&raw(*id, "influence")), affiliation: raw(*id, "influence").to_lowercase(), base, mates, pin }
        })
        .collect()
}

/// O que o perfil oficial diz de cada estrela, para montar as constelações.
#[derive(Default, Clone)]
pub struct Lore {
    /// Origem (chave, nome para mostrar).
    pub region: Option<(String, String)>,
    /// Primeira Afiliação (chave, nome para mostrar).
    pub house: Option<(String, String)>,
    /// Afiliação inteira, em minúsculas (pode citar uma região: "...; Mengzhou - ...").
    affiliation: String,
    /// Nome antes de ":" ("Rover: Fotônico" → "rover"), para juntar variantes.
    base: String,
    /// Titulares do Time 1 (índices).
    mates: Vec<usize>,
    /// Constelação fixada em `PINNED` (nome, tipo): vale antes de qualquer passo do perfil.
    pin: Option<(&'static str, &'static str)>,
}

/// Constelações fixadas: (nome do Resonator em inglês, constelação, tipo). Conferidas nas
/// categorias "… Resonators" da navegação da wiki (wutheringwaves.fandom.com) e decididas pelo
/// usuário onde a wiki e o perfil divergem:
/// - Mengzhou: Hsin, Suoming, Jingran e Qingxiao (a página Mengzhou da wiki lista os quatro;
///   a categoria os põe em Huanglong, de que Mengzhou é província).
/// - Lily: New Federation Resonators (o perfil dá só "Cidade da Federação").
/// - Lucy e Rebecca: Collaboration Resonators (Cyberpunk: Edgerunners), não Lahai-Roi.
/// - Denia e Phrolova: Fractiverso.
pub const PINNED: &[(&str, &str, &str)] = &[
    ("Hsin", "Mengzhou", "região"),
    ("Suoming", "Mengzhou", "região"),
    ("Jingran", "Mengzhou", "região"),
    ("Qingxiao", "Mengzhou", "região"),
    ("Lily", "Nova Federação", "região"),
    ("Lucy", "Colaboração", "casa"),
    ("Rebecca", "Colaboração", "casa"),
    ("Denia", "Fractiverso", "casa"),
    ("Phrolova", "Fractiverso", "casa"),
];

fn pin_of(en: &str) -> Option<(&'static str, &'static str)> {
    PINNED.iter().find(|p| p.0.eq_ignore_ascii_case(en.trim())).map(|p| (p.1, p.2))
}

/// Cada estrela entra numa constelação pelo primeiro caminho que o dado sustenta; o caminho fica
/// guardado (`why`) para a interface explicar. Nada é chutado: sem caminho, a estrela fica solta.
/// 0. "fixada": está em `PINNED` (conferida na wiki).
/// 1. "região": a Origem tem 2+ estrelas.
/// 2. "afiliação": a Afiliação cita o nome de uma região ("Prefeitura de Mengzhou").
/// 3. "região": uma Origem solitária ganha a estrela quando alguém já está lá pelo passo 2.
/// 4. "casa": vai para a região onde a sua casa mais vive.
/// 5. "nome": variantes do mesmo personagem ("Rover: X") ficam juntas.
/// 6. "time": sem região e sem casa, segue a dupla mútua (uma é Time 1 da outra).
/// 7. A casa vira a constelação de quem sobrou, se tiver 2+ estrelas.
///
/// Devolve (nome, tipo do grupo, membros) e o caminho de cada estrela.
pub type SkyGroups = (Vec<(String, &'static str, Vec<usize>)>, Vec<Option<&'static str>>);
pub fn sky_groups(l: &[Lore]) -> SkyGroups {
    use std::collections::BTreeMap;
    let n = l.len();
    let mut shown: BTreeMap<String, String> = BTreeMap::new();
    let mut size: BTreeMap<String, usize> = BTreeMap::new();
    for (k, s) in l.iter().filter_map(|x| x.region.clone()) {
        *size.entry(k.clone()).or_default() += 1;
        shown.entry(k).or_insert(s);
    }
    let mut at: Vec<Option<(String, &'static str)>> = vec![None; n];
    // 0) Fixadas (`PINNED`): a chave é a mesma que o perfil geraria, então juntam-se a quem já está
    // na região pelo perfil.
    for i in 0..n {
        if let Some((name, kind)) = l[i].pin {
            let Some((k, _)) = faction_key(name) else { continue };
            let k = if kind == "casa" { format!("casa:{k}") } else { k };
            shown.entry(k.clone()).or_insert_with(|| name.to_string());
            at[i] = Some((k, "fixada"));
        }
    }
    // 1) Origem com 2+.
    for i in 0..n {
        if at[i].is_some() {
            continue;
        }
        if let Some((k, _)) = l[i].region.as_ref().filter(|r| size[&r.0] >= 2) {
            at[i] = Some((k.clone(), "região"));
        }
    }
    // 2) A Afiliação cita uma região (palavra inteira; a mais longa ganha).
    let mentions = |text: &str, k: &str| {
        text.match_indices(k).any(|(p, _)| {
            let before = text[..p].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = text[p + k.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            before && after
        })
    };
    for i in 0..n {
        if at[i].is_none() {
            if let Some(k) = shown.keys().filter(|k| k.chars().count() >= 4 && mentions(&l[i].affiliation, k)).max_by_key(|k| k.len()) {
                at[i] = Some((k.clone(), "afiliação"));
            }
        }
    }
    // 3) Origem solitária que alguém já ocupa.
    for i in 0..n {
        if at[i].is_none() {
            if let Some((k, _)) = &l[i].region {
                if at.iter().flatten().any(|(x, _)| x == k) {
                    at[i] = Some((k.clone(), "região"));
                }
            }
        }
    }
    // 4) Região onde a casa mais vive.
    for i in 0..n {
        if at[i].is_some() {
            continue;
        }
        let Some((hk, _)) = &l[i].house else { continue };
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for j in (0..n).filter(|j| *j != i && l[*j].house.as_ref().is_some_and(|h| &h.0 == hk)) {
            if let Some((k, _)) = &at[j] {
                *count.entry(k.clone()).or_default() += 1;
            }
        }
        if let Some((k, _)) = count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))) {
            at[i] = Some((k, "casa"));
        }
    }
    // 5) Variantes do mesmo nome: com quem já tem lugar, ou um grupo próprio.
    for i in 0..n {
        if at[i].is_some() || l[i].base.is_empty() {
            continue;
        }
        let twins: Vec<usize> = (0..n).filter(|j| *j != i && l[*j].base == l[i].base).collect();
        if twins.is_empty() {
            continue;
        }
        at[i] = Some(match twins.iter().find_map(|j| at[*j].clone().filter(|a| !a.0.starts_with("nome:"))) {
            Some((k, _)) => (k, "nome"),
            None => (format!("nome:{}", l[i].base), "nome"),
        });
    }
    // 6) Dupla mútua de Time 1, só para quem não tem região nem casa.
    for i in 0..n {
        if at[i].is_none() && l[i].region.is_none() && l[i].house.is_none() {
            if let Some(k) = l[i].mates.iter().filter(|j| l[**j].mates.contains(&i)).find_map(|j| at[*j].clone()) {
                at[i] = Some((k.0, "time"));
            }
        }
    }
    // 7) Casa como constelação de quem sobrou.
    let mut house_n: BTreeMap<String, usize> = BTreeMap::new();
    for i in (0..n).filter(|i| at[*i].is_none()) {
        if let Some((hk, _)) = &l[i].house {
            *house_n.entry(hk.clone()).or_default() += 1;
        }
    }
    for i in 0..n {
        if at[i].is_none() {
            if let Some((hk, s)) = l[i].house.as_ref().filter(|h| house_n[&h.0] >= 2) {
                shown.entry(format!("casa:{hk}")).or_insert(s.clone());
                at[i] = Some((format!("casa:{hk}"), "casa"));
            }
        }
    }
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, a) in at.iter().enumerate() {
        if let Some((k, _)) = a {
            groups.entry(k.clone()).or_default().push(i);
        }
    }
    groups.retain(|_, m| m.len() >= 2);
    let why: Vec<Option<&'static str>> = at.iter().map(|a| a.as_ref().filter(|(k, _)| groups.contains_key(k)).map(|(_, w)| *w)).collect();
    let out = groups
        .into_iter()
        .map(|(k, m)| {
            let (name, kind) = if let Some(b) = k.strip_prefix("nome:") {
                (l[m[0]].base_shown(b), "personagem")
            } else if k.starts_with("casa:") {
                (shown.get(&k).cloned().unwrap_or_default(), "casa")
            } else {
                (shown.get(&k).cloned().unwrap_or_default(), "região")
            };
            (name, kind, m)
        })
        .collect();
    (out, why)
}

impl Lore {
    /// Nome de um grupo de variantes, com a grafia original ("Rover").
    fn base_shown(&self, base: &str) -> String {
        let mut c = base.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Facções: artigo, aspas e afiliações múltiplas não separam a mesma facção; desconhecida e
    /// censurada não formam constelação.
    #[test]
    fn faccao_normaliza_o_nome() {
        assert_eq!(faction_key("O Fractiverso"), faction_key("Fractiverso"));
        assert_eq!(faction_key("A Família Montelli").map(|f| f.1), Some("Família Montelli".into()));
        assert_eq!(faction_key("“Sabujos Fantasmas”").map(|f| f.1), Some("Sabujos Fantasmas".into()));
        assert_eq!(faction_key("Pacto dos Dez Selos; Mengzhou - Ministério das Sentinelas").map(|f| f.1), Some("Pacto dos Dez Selos".into()));
        assert_eq!(faction_key("Desconhecido"), None);
        assert_eq!(faction_key("▉█"), None);
    }

    /// Região primeiro; sem região (ou sozinho nela) entra pela casa na região onde a casa vive;
    /// sem isso, a casa vira constelação; o resto fica solto.
    #[test]
    fn constelacao_por_regiao_depois_casa() {
        let l = |region: &str, aff: &str, name: &str, mates: Vec<usize>| Lore {
            region: faction_key(region),
            house: faction_key(aff),
            affiliation: aff.to_lowercase(),
            base: name.split_once(':').map(|(b, _)| b.trim().to_lowercase()).unwrap_or_default(),
            mates,
            pin: None,
        };
        let stars = vec![
            l("Rinascita", "Ragunna", "Cartethyia", vec![]),                          // 0 região
            l("Rinascita", "A Família Montelli", "Zani", vec![]),                      // 1 região
            l("Ragunna", "Família Montelli", "Carlotta", vec![]),                      // 2 casa → Rinascita
            l("Lahai-Roi", "Academia Tochestrela", "Aemeath", vec![]),                 // 3 região
            l("Lahai-Roi", "Tribo Roya", "Sigrika", vec![]),                           // 4 região
            l("Desconhecido", "Lahai-Roi", "Lucy", vec![6]),                           // 5 afiliação → Lahai-Roi
            l("Desconhecido", "Desconhecido", "Rebecca", vec![5]),                     // 6 dupla → Lahai-Roi
            l("Desconhecido", "Prefeitura de Mengzhou", "Hsin", vec![]),               // 7 afiliação → Mengzhou
            l("Mengzhou", "Pacto dos Dez Selos; Mengzhou - Ministério", "Suoming", vec![]), // 8 região
            l("Desconhecido", "Desconhecido", "Rover: Fotônico", vec![]),              // 9 nome
            l("Desconhecido", "Desconhecido", "Rover: Voltaico", vec![]),              // 10 nome
            l("▉█", "Fractiverso", "Denia", vec![]),                                   // 11 casa
            l("Desconhecido", "O Fractiverso", "Phrolova", vec![]),                    // 12 casa
            l("Cidade da Federação", "Aliança dos Médicos", "Lily", vec![7]),          // 13 solta
        ];
        let (g, why) = sky_groups(&stars);
        let find = |name: &str| g.iter().find(|x| x.0 == name).map(|x| (x.1, x.2.clone()));
        assert_eq!(find("Rinascita"), Some(("região", vec![0, 1, 2])));
        assert_eq!(find("Lahai-Roi"), Some(("região", vec![3, 4, 5, 6])));
        assert_eq!(find("Mengzhou"), Some(("região", vec![7, 8])));
        assert_eq!(find("Rover"), Some(("personagem", vec![9, 10])));
        assert_eq!(find("Fractiverso"), Some(("casa", vec![11, 12])));
        assert_eq!(g.len(), 5);
        assert_eq!((why[2], why[5], why[6], why[7], why[13]), (Some("casa"), Some("afiliação"), Some("time"), Some("afiliação"), None));
    }

    /// `PINNED` vence o perfil e junta a estrela a quem já está na região pelo perfil.
    #[test]
    fn fixadas_vencem_o_perfil() {
        let l = |region: &str, en: &str| Lore { region: faction_key(region), pin: pin_of(en), ..Default::default() };
        let stars = vec![
            l("Nova Federação", "Lynae"),        // 0 região
            l("Nova Federação", "Mornye"),       // 1 região
            l("Cidade da Federação", "Lily"),    // 2 fixada → Nova Federação
            l("Lahai-Roi", "Aemeath"),           // 3 região
            l("Lahai-Roi", "Sigrika"),           // 4 região
            l("Lahai-Roi", "Lucy"),              // 5 fixada → Colaboração
            l("Desconhecido", "Rebecca"),        // 6 fixada → Colaboração
            l("Huanglong", "Jingran"),           // 7 fixada → Mengzhou
            l("Desconhecido", "Hsin"),           // 8 fixada → Mengzhou
        ];
        let (g, why) = sky_groups(&stars);
        let find = |name: &str| g.iter().find(|x| x.0 == name).map(|x| (x.1, x.2.clone()));
        assert_eq!(find("Nova Federação"), Some(("região", vec![0, 1, 2])));
        assert_eq!(find("Lahai-Roi"), Some(("região", vec![3, 4])));
        assert_eq!(find("Colaboração"), Some(("casa", vec![5, 6])));
        assert_eq!(find("Mengzhou"), Some(("região", vec![7, 8])));
        assert_eq!((why[2], why[0]), (Some("fixada"), Some("região")));
    }
}
