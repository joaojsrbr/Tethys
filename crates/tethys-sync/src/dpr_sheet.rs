//! Fonte complementar: a planilha pública "DPR Calc Results", em que a comunidade mede o dano de
//! cada time **por rotação**, na média de quatro seguidas.
//!
//! Daqui saem só fatos: quem está no time, com que cadeia e arma, e o total medido. O texto da linha
//! fica como a pessoa escreveu e a tela sempre leva à aba de onde veio. As sequências de golpes são
//! texto livre e ficam de fora.
//!
//! Cada aba tem tabelas com o cabeçalho `Setup, …, Total, …`. A linha cita os colegas ("Lucilla
//! S0R1, SK S0R1"), e a dona da aba entra sozinha.

use crate::http::Http;
use crate::model::*;
use crate::source::{Batch, MeasuredRow, RawSink, Source};
use anyhow::{Context, Result};
use std::sync::Mutex;

pub const SHEET: &str = "https://docs.google.com/spreadsheets/d/1eoCTrwYIsRpacvL3KrcQpR5rwY3pbJ6gEljZdBj_DHs";

/// Abas sem time medido.
const SKIP: [&str; 9] = ["index", "readme", "shorthand", "charts", "guide", "compilation", "yessys", "template", "archive"];

/// Como a planilha abrevia quem não chama pelo nome.
const NICK: [(&str, &str); 17] = [
    ("sk", "Shorekeeper"),
    ("canta", "Cantarella"),
    ("cia", "Ciaccona"),
    ("ciaconna", "Ciaccona"),
    ("qy", "Qiuyuan"),
    ("qiu", "Qiuyuan"),
    ("qiyuan", "Qiuyuan"),
    ("xly", "Xiangli Yao"),
    ("yao", "Xiangli Yao"),
    ("carte", "Cartethyia"),
    ("moryne", "Mornye"),
    ("luciellle", "Lucielle"),
    ("srover", "Rover: Spectro"),
    ("hrover", "Rover: Havoc"),
    ("arover", "Rover: Aero"),
    ("aerover", "Rover: Aero"),
    ("erover", "Rover: Electro"),
];

pub struct DprSheet {
    pub base_url: String,
}

impl Default for DprSheet {
    fn default() -> Self {
        Self { base_url: SHEET.into() }
    }
}

/// CSV com aspas. Uma célula pode ter vírgula, aspas dobradas e quebra de linha.
fn csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut quoted = false;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        let row = rows.last_mut().expect("sempre há uma linha");
        let cell = row.last_mut().expect("sempre há uma célula");
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(String::new()),
            '\n' if !quoted => rows.push(vec![String::new()]),
            '\r' => {}
            c => cell.push(c),
        }
    }
    rows
}

fn number(s: &str) -> Option<f64> {
    s.trim().replace(',', "").parse().ok().filter(|v: &f64| v.is_finite())
}

/// (nome, gid) das abas, na ordem da planilha.
fn tabs(html: &str) -> Vec<(String, u32)> {
    html.split("items.push({name: \"")
        .skip(1)
        .filter_map(|x| {
            let (name, rest) = x.split_once('"')?;
            let gid = rest.split_once("gid=")?.1;
            let end = gid.find(|c: char| !c.is_ascii_digit()).unwrap_or(gid.len());
            Some((name.to_owned(), gid[..end].parse().ok()?))
        })
        .collect()
}

/// As linhas medidas de uma aba.
pub fn rows_of(tab: &str, page: u32, text: &str) -> Vec<MeasuredRow> {
    let mut out = vec![];
    let mut title = String::new();
    // Coluna do total da tabela em que estamos.
    let mut total: Option<usize> = None;
    for row in csv(text) {
        let first = row[0].trim();
        let at = |w: &str| row.iter().rposition(|c| c.trim().to_lowercase().starts_with(w));
        let slot = at("slot");
        if first.eq_ignore_ascii_case("setup") || (first.is_empty() && slot.is_some()) {
            // Uma das tabelas não dá nome à coluna do total: é a que vem depois da última vaga.
            total = row.iter().position(|c| c.trim().to_lowercase().starts_with("total")).or(slot.map(|s| s + 1));
            // A contribuição de cada uma não é o dano do time.
            if title.to_lowercase().contains("contribution") {
                total = None;
            }
            continue;
        }
        let value = total.and_then(|t| number(row.get(t)?)).filter(|v| *v > 100_000.0);
        match value {
            // Dois chefes no mesmo tempo contam outra coisa.
            Some(v) if !first.is_empty() && !first.to_lowercase().contains("killed") => {
                out.push(MeasuredRow { page, tab: tab.into(), title: title.clone(), setup: first.split_whitespace().collect::<Vec<_>>().join(" "), total: v.round() })
            }
            Some(_) => {}
            None if !first.is_empty() => {
                // Subtítulo ou nota no meio da tabela ("Galbrena") não a encerra; outro título, sim.
                let head = ["damage", "calcs"].iter().any(|w| first.to_lowercase().contains(w));
                if head || total.is_none() {
                    title = first.into();
                    total = None;
                }
            }
            None => {}
        }
    }
    out
}

fn word(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Quem é a primeira palavra de um trecho ("SK S0R1" → Shorekeeper).
fn person(part: &str, all: &[Resonator]) -> Option<u32> {
    let w = part.split_whitespace().map(word).find(|w| !w.is_empty())?;
    let name = |r: &Resonator| r.name.get("en").or_else(|| r.name.values().next()).cloned().unwrap_or_default();
    if let Some((_, full)) = NICK.iter().find(|n| n.0 == w) {
        return all.iter().find(|r| name(r) == *full).map(|r| r.id);
    }
    // O nome inteiro antes do pedaço: "Yangyang" não é "Yangyang: Xuanling".
    all.iter().find(|r| word(&name(r)) == w).or_else(|| all.iter().find(|r| name(r).split_whitespace().any(|x| word(x) == w && w != "rover"))).map(|r| r.id)
}

/// "S0R1" → (0, 1); "S6" → (6, 0).
fn chain(part: &str) -> Option<(u8, u8)> {
    part.split(|c: char| !c.is_ascii_alphanumeric()).find_map(|w| {
        let digit = |c: Option<&u8>| c.filter(|c| c.is_ascii_digit()).map(|c| c - b'0');
        let b = w.as_bytes();
        let s = digit(b.get(1)).filter(|s| b[0] == b'S' && *s <= 6)?;
        match b.len() {
            2 => Some((s, 0)),
            4 if b[2] == b'R' => Some((s, digit(b.get(3))?)),
            _ => None,
        }
    })
}

/// Casa cada linha com três pessoas da biblioteca. O que não fecha um time fica de fora.
pub fn resolve(rows: Vec<MeasuredRow>, all: &[Resonator]) -> Vec<MeasuredTeam> {
    let mut out: Vec<MeasuredTeam> = vec![];
    for r in rows {
        let mut members: Vec<MeasuredMember> = vec![];
        for part in r.setup.split(',') {
            let set = chain(part);
            match person(part, all) {
                Some(id) => match members.iter_mut().find(|m| m.id == id) {
                    Some(m) => m.chain = m.chain.or(set.map(|x| x.0)),
                    None => members.push(MeasuredMember { id, chain: set.map(|x| x.0), rank: set.map(|x| x.1).filter(|r| *r > 0) }),
                },
                // "Phoebe S0R1, Confession Moonlit, SK S0R1": o trecho do meio fala de quem veio antes.
                None => {
                    if let (Some(m), Some(s)) = (members.last_mut().filter(|m| m.chain.is_none()), set) {
                        m.chain = Some(s.0);
                    }
                }
            }
        }
        if members.len() == 2 {
            // A dona da aba. A cadeia dela só vem no título, quando ele a nomeia.
            if let Some(id) = person(&r.tab, all).filter(|id| !members.iter().any(|m| m.id == *id)) {
                let set = chain(&r.title).filter(|_| person(&r.title, all) == Some(id));
                members.insert(0, MeasuredMember { id, chain: set.map(|x| x.0), rank: set.map(|x| x.1).filter(|r| *r > 0) });
            }
        }
        if members.len() != 3 {
            continue;
        }
        let ids = |m: &[MeasuredMember]| {
            let mut v: Vec<u32> = m.iter().map(|x| x.id).collect();
            v.sort_unstable();
            v
        };
        // O mesmo time aparece na aba de cada pessoa dele.
        let same = ids(&members);
        if out.iter().any(|t| (t.total - r.total).abs() < 1.0 && ids(&t.members) == same) {
            continue;
        }
        out.push(MeasuredTeam { members, setup: r.setup, total: r.total, page: r.page });
    }
    out.sort_by(|a, b| b.total.total_cmp(&a.total));
    out
}

impl Source for DprSheet {
    fn info(&self, _langs: &[String]) -> SourceInfo {
        SourceInfo {
            id: "dpr_sheet".into(),
            name: "DPR Calc Results (planilha da comunidade)".into(),
            base_url: self.base_url.clone(),
            endpoints: vec!["/htmlview".into(), "/export?format=csv&gid={aba}".into()],
        }
    }

    fn fetch(&self, http: &dyn Http, _langs: &[String], raw_sink: RawSink) -> Result<Batch> {
        let url = format!("{}/htmlview", self.base_url);
        let html = http.get(&url, &[]).with_context(|| format!("GET {url}"))?;
        raw_sink("raw/dpr_sheet/abas.html", &html)?;
        let list: Vec<(usize, (String, u32))> =
            tabs(&String::from_utf8_lossy(&html)).into_iter().filter(|t| !SKIP.iter().any(|s| t.0.to_lowercase().contains(s))).enumerate().collect();
        anyhow::ensure!(!list.is_empty(), "a planilha mudou de formato: nenhuma aba em {url}");
        let failed = Mutex::new(vec![]);
        let got = Mutex::new(vec![]);
        crate::http::par_for_each(list, 6, |(i, (name, gid))| {
            let one = || -> Result<Vec<MeasuredRow>> {
                let body = http.get(&format!("{}/export?format=csv&gid={gid}", self.base_url), &[])?;
                raw_sink(&format!("raw/dpr_sheet/{gid}.csv"), &body)?;
                Ok(rows_of(&name, gid, &String::from_utf8_lossy(&body)))
            };
            match one() {
                Ok(rows) => got.lock().unwrap().push((i, rows)),
                Err(e) => failed.lock().unwrap().push(format!("planilha, aba {name}: {e:#}")),
            }
        });
        let mut got = got.into_inner().unwrap();
        got.sort_by_key(|x| x.0);
        let measured: Vec<MeasuredRow> = got.into_iter().flat_map(|x| x.1).collect();
        anyhow::ensure!(!measured.is_empty(), "nenhum time medido na planilha");
        Ok(Batch { measured, details_failed: failed.into_inner().unwrap(), ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(id: u32, name: &str) -> Resonator {
        let name: Localized = [("en".to_owned(), name.to_owned())].into_iter().collect();
        Resonator { id, variants: vec![], source_order: 0, rarity: 5, name, element_id: 1, weapon_type_id: 1, icon: None, source: "teste".into(), has_detail: false }
    }

    fn people() -> Vec<Resonator> {
        [(1, "Zani"), (2, "Phoebe"), (3, "Shorekeeper"), (4, "Rover: Spectro"), (5, "Rover: Havoc"), (6, "Yangyang"), (7, "Yangyang: Xuanling"), (8, "Luuk Herssen"), (9, "Qiuyuan")].map(|x| who(x.0, x.1)).to_vec()
    }

    #[test]
    fn celulas_com_virgula_e_aspas() {
        assert_eq!(csv("a,\"b,c\"\r\n\"diz \"\"oi\"\"\",\n"), vec![vec!["a", "b,c"], vec!["diz \"oi\"", ""], vec![""]]);
    }

    #[test]
    fn abas_da_pagina() {
        let html = r#"items.push({name: "Index", pageUrl: "https:\/\/x\/sheet?headers\x3dtrue&gid=197"});items.push({name: "Zani", pageUrl: "y&gid=0", gid: "0"});"#;
        assert_eq!(tabs(html), vec![("Index".to_owned(), 197), ("Zani".to_owned(), 0)]);
    }

    #[test]
    fn times_de_uma_aba() {
        let text = "\
\"Zani Team damage with different setups (25-28s rotation, on Loop)\",,,,,
Setup,Zani,Sub DPS,Support,Total + Frazzle,%
\"Phoebe S0R1, Confession Moonlit, SK S0R1\",\"1,415,904.93\",\"213,006.40\",\"44,768.07\",\"1,801,021.81\",124.53%
\"Phoebe S0R1, SK S0R1 (1x Break, 2 Boss Killed)\",1,1,1,\"2,000,000.00\",
Outros,,,,,
\"SRover ETR (3x Forte), SK S6\",1,1,1,\"1,327,687.28\",
\"Zani S0R1, Phoebe S0R1\",1,1,1,\"1,200,000.00\",
Uma nota qualquer,,,,,
Zani Team damage with different setups (sem cabeçalho),,,,,
,Zani,Slot 1,Slot 3,,
\"Luuk S0R1, QY S0R1\",1,1,1,\"1,100,000.00\",
Zani Team damage contribution with different setups (rDPR),,,,,
Setup,Zani,Sub DPS,Support,Total,%
\"Phoebe S0R1, SK S0R1\",1,1,1,\"900,000.00\",
";
        let rows = rows_of("Zani", 7, text);
        assert_eq!(rows.iter().map(|r| r.total).collect::<Vec<_>>(), [1_801_022.0, 1_327_687.0, 1_200_000.0, 1_100_000.0]);
        let t = resolve(rows, &people());
        // Só duas pessoas nomeadas, e uma é a dona: falta gente, fica de fora.
        assert_eq!(t.len(), 3);
        let m = |t: &MeasuredTeam| t.members.iter().map(|m| (m.id, m.chain, m.rank)).collect::<Vec<_>>();
        assert_eq!(m(&t[0]), [(1, None, None), (2, Some(0), Some(1)), (3, Some(0), Some(1))]);
        assert_eq!(m(&t[1]), [(1, None, None), (4, None, None), (3, Some(6), None)]);
        assert_eq!((t[0].page, t[0].setup.as_str()), (7, "Phoebe S0R1, Confession Moonlit, SK S0R1"));
    }

    #[test]
    fn apelidos_e_nomes() {
        let p = people();
        for (text, id) in [("SK S0R1*", Some(3)), ("HRover HE", Some(5)), ("Xuanling Team damage", Some(7)), ("Yangyang S6", Some(6)), ("Luuk S0R1", Some(8)), ("QY S0R1", Some(9)), ("Confession", None), ("Rover", None), ("", None)] {
            assert_eq!(person(text, &p), id, "{text}");
        }
        assert_eq!((chain("Cartethyia S0R1 GoW"), chain("Danjin S6 + BB"), chain("SK"), chain("Set S9")), (Some((0, 1)), Some((6, 0)), None, None));
    }

    #[test]
    fn mesmo_time_em_duas_abas_conta_uma_vez() {
        let row = |tab: &str, setup: &str| MeasuredRow { page: 1, tab: tab.into(), title: format!("{tab} Team damage"), setup: setup.into(), total: 1_500_000.0 };
        let t = resolve(vec![row("Zani", "Phoebe S0R1, SK S0R1"), row("Phoebe", "Zani S0R1, SK S0R1")], &people());
        assert_eq!(t.len(), 1);
    }
}
