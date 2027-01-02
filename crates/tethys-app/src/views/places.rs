//! Paradas do Plano de farm: aonde ir buscar cada material.
//!
//! A origem vem do jogo (`Item::sources`, da Nanoka) com o nome em inglês. O português dos chefes sai
//! da própria biblioteca; o dos lugares e inimigos comuns, de [`PLACES`], copiado dos textos do jogo.
//! Nome novo que ainda não está na tabela aparece em inglês, como a fonte trouxe.

use super::loc;
use tethys_sync::model::{ItemCost, Library, Monster};

/// O que se faz na parada, na ordem em que aparecem.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Boss,
    Weekly,
    Forge,
    Enemies,
    Gather,
    Training,
    Other,
}

impl Kind {
    /// Pelo tipo do material no jogo.
    fn of(tag: Option<u32>) -> Kind {
        match tag {
            Some(7) => Kind::Boss,
            Some(8) => Kind::Weekly,
            Some(42) => Kind::Forge,
            Some(13) => Kind::Enemies,
            Some(45) => Kind::Gather,
            Some(2 | 11 | 12) => Kind::Training,
            _ => Kind::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Boss => "Chefe",
            Kind::Weekly => "Chefe semanal",
            Kind::Forge => "Desafio de Forja",
            Kind::Enemies => "Inimigos",
            Kind::Gather => "Coleta",
            Kind::Training => "Crédito e EXP",
            Kind::Other => "Outros",
        }
    }
}

/// Um lugar e o que pegar nele.
#[derive(Clone, PartialEq, Debug)]
pub struct Stop {
    pub kind: Kind,
    pub title: String,
    /// Outros lugares que dão tudo o que está nesta parada.
    pub others: Vec<String>,
    /// O inimigo da biblioteca, quando a parada é a luta contra ele.
    pub monster: Option<u32>,
    pub items: Vec<ItemCost>,
}

const FORGE: &str = "Forgery Challenge: ";

/// Origem que serve para quase tudo (loja, síntese, pacote): não diz aonde ir.
fn vague(s: &str) -> bool {
    s.starts_with("Synthesis")
        || matches!(s, "Supply Pack" | "Item Exchange" | "Forgery Challenge" | "Weapon Shop" | "Souvenir Store" | "Overworld Collection" | "Collection Spots" | "Quests")
}

fn monster<'a>(lib: &'a Library, en: &str) -> Option<&'a Monster> {
    lib.monsters.iter().find(|m| m.name.get("en").is_some_and(|n| n.eq_ignore_ascii_case(en)))
}

/// O nome do lugar em português (o do jogo), ou o da fonte quando ainda não há.
fn local(lib: &Library, en: &str) -> String {
    if let Some(m) = monster(lib, en) {
        return loc(&m.name).to_owned();
    }
    let key = en.strip_prefix(FORGE).unwrap_or(en);
    PLACES.binary_search_by_key(&key, |p| p.0).map_or(key, |i| PLACES[i].1).to_owned()
}

/// Onde conseguir um material, para as dicas. Sem o pacote da loja, que vende quase tudo.
pub fn of_item(lib: &Library, id: u32) -> Vec<String> {
    let Some(it) = lib.item(id) else { return vec![] };
    let name = |s: &String| if s.starts_with(FORGE) { format!("Desafio de Forja: {}", local(lib, s)) } else { local(lib, s) };
    it.sources.iter().filter(|s| *s != "Supply Pack").map(name).collect()
}

/// O chefe que deixa um material, quando é dele que se pega.
pub fn monster_of_item(lib: &Library, id: u32) -> Option<u32> {
    let it = lib.item(id).filter(|i| matches!(Kind::of(i.tag), Kind::Boss | Kind::Weekly))?;
    it.sources.iter().find_map(|s| monster(lib, s)).map(|m| m.id)
}

/// Os lugares que interessam de um material: os que dizem aonde ir ou, sem nenhum, o que houver.
fn places(lib: &Library, id: u32) -> Vec<&str> {
    let Some(it) = lib.item(id) else { return vec![] };
    let all = || it.sources.iter().map(String::as_str);
    let good: Vec<&str> = all().filter(|s| !vague(s)).collect();
    if good.is_empty() {
        all().filter(|s| *s != "Supply Pack" && !s.starts_with("Synthesis")).collect()
    } else {
        good
    }
}

/// Junta os materiais em paradas. Em cada tipo vence o lugar que resolve mais materiais de uma vez
/// (no empate, o primeiro que a fonte lista), até não sobrar nenhum. Vazio se a biblioteca ainda não
/// tem a origem de nenhum deles.
pub fn stops(lib: &Library, items: &[ItemCost]) -> Vec<Stop> {
    let known = |i: &ItemCost| lib.item(i.id).is_some_and(|x| !x.sources.is_empty());
    if !items.iter().any(known) {
        return vec![];
    }
    let mut out: Vec<Stop> = vec![];
    for kind in [Kind::Boss, Kind::Weekly, Kind::Forge, Kind::Enemies, Kind::Gather, Kind::Training, Kind::Other] {
        let mut left: Vec<&ItemCost> = items.iter().filter(|i| Kind::of(lib.item(i.id).and_then(|x| x.tag)) == kind).collect();
        if kind == Kind::Training && !left.is_empty() {
            // Crédito e EXP vêm juntos do mesmo lugar.
            out.push(Stop { kind, title: local(lib, "Simulation Training"), others: vec![], monster: None, items: left.into_iter().cloned().collect() });
            continue;
        }
        while !left.is_empty() {
            let mut best: Option<(&str, usize)> = None;
            for p in left.iter().flat_map(|i| places(lib, i.id)) {
                let n = left.iter().filter(|i| places(lib, i.id).contains(&p)).count();
                if best.is_none_or(|(_, b)| n > b) {
                    best = Some((p, n));
                }
            }
            let Some((place, _)) = best else {
                // Sem lugar nenhum na fonte: uma parada só, que diz isso.
                out.push(Stop { kind, title: "A fonte não diz onde".into(), others: vec![], monster: None, items: left.iter().map(|i| (*i).clone()).collect() });
                break;
            };
            let (here, rest): (Vec<&ItemCost>, Vec<&ItemCost>) = left.iter().partition(|i| places(lib, i.id).contains(&place));
            let shared = places(lib, here[0].id).into_iter().filter(|p| *p != place && here.iter().all(|i| places(lib, i.id).contains(p)));
            out.push(Stop {
                kind,
                title: local(lib, place),
                others: shared.map(|p| local(lib, p)).collect(),
                monster: monster(lib, place).map(|m| m.id),
                items: here.into_iter().cloned().collect(),
            });
            left = rest;
        }
    }
    out
}

/// Nome em inglês → nome oficial em português (textos `AccessPath` do jogo, 2027-01-01), em ordem.
/// Os chefes que estão em Inimigos não entram: o nome deles sai da biblioteca.
const PLACES: &[(&str, &str)] = &[
    ("AI Variety Store in Somnoire: Night City", "Loja de Variedades IA em Sonúmia: Night City"),
    ("Abyss of Confession", "Abismo da Confissão"),
    ("Abyss of Initiation", "Abismo da Iniciação"),
    ("Abyss of Sacrifice", "Abismo do Sacrifício"),
    ("Autopuppets", "Maquinetes"),
    ("B.1.N.G.O.", "B.1.N.G.O."),
    ("Bell-Borne Ravine", "Ravina do Sino"),
    ("Black Shores", "Costa Negra"),
    ("Buffalo Saloon Bar", "Bar do Búfalo"),
    ("Camp Overwatch", "Acampamento de Vigilância"),
    ("Casket Delivery", "Entrega de Cubo Ressonante"),
    ("Ceto the Lost Beast", "Ceto, a Fera Perdida"),
    ("Clamorling TDs in Lahai-Roi", "DTs Clamorídeas em Lahai-Roi"),
    ("Clamorlings or Tranquilites", "Clamorídeos ou Tranquilitas"),
    ("Cloudfall Chasm", "A Queda das Brumas no Abismo"),
    ("Collection Spots", "Pontos de Coleta"),
    ("Corroded Remnants", "Remanescentes Corroídos"),
    ("Eroded Ruins", "Ruínas Erodidas"),
    ("Exiles", "Exilados"),
    ("Exoswarm", "Exoenxame"),
    ("Exploring Solaris-3", "Explorando Solaris-3"),
    ("Fenrico: Deliverance in the Deep", "Fenrico: Libertação nas Profundezas"),
    ("Flaming Remnants", "Restos em Chamas"),
    ("Forbidden Forest", "Floresta Proibida"),
    ("Forgery Challenge", "Desafio de Forja"),
    ("Forsaken Remnants", "Remanescentes Renegados"),
    ("Garden of Adoration", "Jardim da Adoração"),
    ("Garden of Salvation", "Jardim da Salvação"),
    ("Giant Banyan", "Figueira Gigante"),
    ("Gladiator's Portrait", "Retrato do Gladiador"),
    ("Heron Wetland", "Pantanal da Garça"),
    ("High Noon Training Ground", "Campo de Treinamento do Meio-dia"),
    ("Howlers", "Uivadores"),
    ("Huaxu Apothecary", "Farmácia Huaxu"),
    ("Item Exchange", "Troca de Itens"),
    ("KU-Money's Shop", "Casa de KuMoney"),
    ("Lesson in Embers", "Lição nas Brasas"),
    ("Lesson in Sunset", "Lição no Ocaso"),
    ("Lesson in Void", "Lição no Vazio"),
    ("Luminous Shore", "Litoral Luminoso"),
    ("Marigold Woods", "Bosque de Calêndula"),
    ("Masked Reverie", "Devaneio Mascarado"),
    ("Mianloong Chamber", "Câmara Mianloong"),
    ("Midnight Hunt", "Caçada da Meia-Noite"),
    ("Misty Forest", "Floresta Brumosa"),
    ("Moonlit Groves", "Bosque Enluarado"),
    ("Mt. Firmament", "Monte Firmamento"),
    ("Norfall Barrens", "Ermos de Quedanorte"),
    ("Outlaws and Tacet Discords in the Storm Season", "Dissonâncias Transgressoras da Estação de Tempestades e de Sem Lei"),
    ("Overworld Collection", "Coleção do Mundo Aberto"),
    ("Procession of Regrets: Polemos", "Cortejo Fúnebre do Rancor: Polemos"),
    ("Quests", "Missões"),
    ("Resonator Nursing Unit", "Unidade de Enfermagem de Ressonante"),
    ("Rosemary's Apothecary", "Botica da Rosemary"),
    ("Roya Outcasts", "Proscritos royanos"),
    ("Scar", "Scar"),
    ("Sea of Flames", "Mar de Incineração"),
    ("Sentinel Jué", "Sentinela Jué"),
    ("Shifang Pharmacy", "Farmácia Shifang"),
    ("Silver Helmet Store", "Loja Capacete de Prata"),
    ("Simulation Training", "Treino de Simulação"),
    ("Somnoire: Night City", "Sonúmia: Night City"),
    ("Souvenir Store", "Loja de Lembranças"),
    ("Sparring Ground", "Pátio de Demonstração Marcial"),
    ("Supply Pack", "Pacote de Suprimentos"),
    ("Synthesis - Bioprinting", "Síntese - Bioimpressão"),
    ("Synthesis - Conversion", "Síntese - Conversão"),
    ("Synthesis - Purification", "Síntese - Purificação"),
    ("Synthetic Tacet Discords", "Dissonâncias Transgressoras artificiais"),
    ("Tacet Discords born from war", "Dissonâncias Transgressoras geradas pela guerra"),
    ("Tacet Discords influenced by the Dark Tide", "Dissonâncias Transgressoras influenciadas pela Maré Sombria"),
    ("Taoyuan Vale", "Vale Taoyuan"),
    ("The Lost Beyond", "Margem da Perdição"),
    ("Tiger's Maw Mine", "Mina Fauce do Tigre"),
    ("Weapon Shop", "Loja de Armas"),
    ("Whisperins", "Sussurros"),
    ("Withering Frontline", "Fronte Desolado"),
    ("Wuming Bay", "Baía Wuming"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::Item;

    fn lib(items: &[(u32, u32, &[&str])]) -> Library {
        let item = |(id, tag, src): &(u32, u32, &[&str])| Item { id: *id, name: Default::default(), rarity: 2, icon: None, exp: None, tag: Some(*tag), sources: src.iter().map(|s| s.to_string()).collect() };
        let chefe = Monster {
            id: 340000100,
            name: [("en".into(), "Hecate".into()), ("pt".into(), "Hécate".into())].into(),
            class: 4,
            element_name: Default::default(),
            element_icon: None,
            icon: None,
            description: None,
            source_order: 0,
        };
        let mut l = crate::views::calc::draft::tests::lib();
        l.items = items.iter().map(item).collect();
        l.monsters = vec![chefe];
        l.build_index();
        l
    }

    fn costs(ids: &[u32]) -> Vec<ItemCost> {
        ids.iter().map(|id| ItemCost { id: *id, count: 1, rarity: 2, icon: None }).collect()
    }

    #[test]
    fn a_tabela_de_nomes_esta_em_ordem() {
        assert!(PLACES.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn uma_parada_resolve_o_maximo_de_materiais() {
        let l = lib(&[
            (1, 42, &["Supply Pack", "Forgery Challenge: Misty Forest", "Forgery Challenge: Cloudfall Chasm"]),
            (2, 42, &["Forgery Challenge: Eroded Ruins", "Forgery Challenge: Cloudfall Chasm"]),
            (3, 8, &["Supply Pack", "Hecate"]),
            (4, 2, &["Simulation Training"]),
        ]);
        let s = stops(&l, &costs(&[1, 2, 3, 4]));
        assert_eq!(s.iter().map(|s| (s.kind, s.title.as_str(), s.items.len())).collect::<Vec<_>>(), [
            (Kind::Weekly, "Hécate", 1),
            (Kind::Forge, "A Queda das Brumas no Abismo", 2),
            (Kind::Training, "Treino de Simulação", 1),
        ]);
        assert_eq!(s[0].monster, Some(340000100));
        // Sozinho, vale o lugar que a fonte lista primeiro, e o outro vira alternativa.
        let um = stops(&l, &costs(&[1]));
        assert_eq!((um[0].title.as_str(), um[0].others.as_slice()), ("Floresta Brumosa", &["A Queda das Brumas no Abismo".to_owned()][..]));
    }

    #[test]
    fn sem_origem_nao_inventa() {
        let l = lib(&[(1, 45, &[]), (2, 45, &["Supply Pack", "Overworld Collection"]), (3, 45, &["Lugar Novo"])]);
        assert!(stops(&l, &costs(&[1])).is_empty(), "biblioteca antiga");
        let s = stops(&l, &costs(&[1, 2, 3]));
        let t: Vec<&str> = s.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(t, ["Coleção do Mundo Aberto", "Lugar Novo", "A fonte não diz onde"]);
        assert_eq!(of_item(&l, 2), ["Coleção do Mundo Aberto"]);
    }
}
