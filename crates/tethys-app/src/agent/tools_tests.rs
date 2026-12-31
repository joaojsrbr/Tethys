use super::*;
use std::path::PathBuf;
use std::sync::Arc;
use tethys_sync::model::{LibraryMeta, Resonator, Weapon, WeaponType, LIBRARY_SCHEMA};

fn pt(s: &str) -> Localized {
    [("pt".to_owned(), s.to_owned())].into()
}

/// Quatro pessoas e três armas inventadas: os testes não usam dado do jogo.
fn lib() -> Library {
    let who = |id: u32, name: &str, kind: u32| Resonator { id, variants: vec![], source_order: id, rarity: 5, name: pt(name), element_id: 1, weapon_type_id: kind, icon: None, source: String::new(), has_detail: false };
    let arm = |id: u32, name: &str, kind: u32| Weapon { id, name: pt(name), rarity: 5, weapon_type_id: kind, icon: None, source_order: id, has_detail: false };
    let mut l = Library {
        schema: LIBRARY_SCHEMA,
        meta: LibraryMeta { synced_at_unix: 0, langs: vec!["pt".into()], sources: vec![] },
        elements: vec![],
        weapon_types: vec![WeaponType { id: 1, key: String::new(), name: pt("Espada"), icon: None }, WeaponType { id: 2, key: String::new(), name: pt("Pistola"), icon: None }],
        resonators: vec![who(1, "Alfa", 1), who(2, "Beta", 2), who(3, "Beta Sombria", 2), who(4, "Órion", 1)],
        weapons: vec![arm(11, "Lâmina Um", 1), arm(12, "Lâmina Dois", 1), arm(13, "Pistola Um", 2)],
        items: vec![],
        echoes: vec![],
        sonatas: vec![],
        monsters: vec![],
        regions: vec![],
        echo_system: None,
        measured: vec![],
        index: Default::default(),
    };
    l.build_index();
    l
}

/// Um app sem tela, numa pasta temporária que some no fim.
pub struct Bench {
    pub ctx: egui::Context,
    pub store: Store,
    pub favorites: BTreeSet<u32>,
    pub farm: Plans,
    pub calc: CalcState,
    pub dir: PathBuf,
}

impl Bench {
    pub fn new(name: &str) -> Bench {
        let dir = std::env::temp_dir().join(format!("tethys-naia-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = Store::load(dir.clone());
        store.library = Some(Arc::new(lib()));
        Bench { ctx: Default::default(), store, favorites: Default::default(), farm: Default::default(), calc: Default::default(), dir }
    }

    pub fn world(&mut self) -> World<'_> {
        World { ctx: &self.ctx, store: &self.store, stamp: 0.0, favorites: &mut self.favorites, farm: &mut self.farm, calc: &mut self.calc }
    }

    fn run(&mut self, tool: &str, input: Value) -> Result<Done, String> {
        run(&mut self.world(), tool, &input)
    }

    fn change(&mut self, tool: &str, input: Value) -> Change {
        match self.run(tool, input) {
            Ok(Done::Change(c)) => c,
            x => panic!("{tool}: {x:?}"),
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        crate::user::forget(&self.ctx);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn toda_ferramenta_da_lista_existe() {
    let mut b = Bench::new("lista");
    let all = all();
    for t in &all {
        // Sem argumento nenhum: pode reclamar do que falta, mas conhece o nome e não cai.
        if let Err(e) = b.run(&t.name, json!({})) {
            assert!(!e.contains("Não existe a ferramenta"), "{}: {e}", t.name);
        }
        assert_eq!(t.input["additionalProperties"], false, "{}", t.name);
        for k in t.input["required"].as_array().unwrap() {
            assert!(t.input["properties"].get(k.as_str().unwrap()).is_some(), "{}: {k}", t.name);
        }
    }
    let mut names: Vec<_> = all.iter().map(|t| &t.name).collect();
    names.dedup();
    assert_eq!(names.len(), all.len());
    assert!(b.run("formatar_disco", json!({})).is_err());
    assert!(b.favorites.is_empty() && b.farm.is_empty(), "sem argumento, nada muda");
}

#[test]
fn nome_que_serve_para_varios_vira_pergunta() {
    let mut b = Bench::new("nomes");
    // O nome inteiro ganha de quem só começa igual, com ou sem acento.
    assert!(matches!(b.run("resonator", json!({"nome": "beta"})), Ok(Done::Piece(p)) if p.title == "Beta"));
    assert!(matches!(b.run("resonator", json!({"nome": "orion"})), Ok(Done::Piece(p)) if p.title == "Órion"));
    let e = b.run("arma", json!({"nome": "lâmina"})).unwrap_err();
    assert!(e.contains("Lâmina Um") && e.contains("Lâmina Dois"), "{e}");
    assert!(b.run("resonator", json!({"nome": "Fulano"})).unwrap_err().contains("Fulano"));
}

#[test]
fn argumento_errado_nao_muda_nada() {
    let mut b = Bench::new("errado");
    for (tool, input) in [
        ("mudar_build", json!({"nome": "Alfa", "nivel": 200})),
        ("mudar_build", json!({"nome": "Alfa", "cadeia": -1})),
        ("mudar_build", json!({"nome": "Alfa"})),
        ("mudar_build", json!({"nome": "Alfa", "arma": "Pistola Um"})),
        ("favoritar", json!({"nome": "Alfa", "favorito": "talvez"})),
        ("time_tirar", json!({"nome": "Alfa"})),
        ("abrir", json!({"tela": "ficha"})),
        ("abrir", json!({"tela": "cofre"})),
    ] {
        assert!(b.run(tool, input.clone()).is_err(), "{tool} {input}");
    }
    assert!(b.favorites.is_empty());
    let k = b.calc.knobs(&b.ctx, &b.store, 1).unwrap();
    assert_eq!((k.level, k.chain, k.weapon), (None, None, None));
}

#[test]
fn favorito_vai_e_volta() {
    let mut b = Bench::new("favorito");
    let c = b.change("favoritar", json!({"nome": "Alfa", "favorito": true}));
    assert!(b.favorites.contains(&1));
    assert!(b.run("favoritar", json!({"nome": "Alfa", "favorito": true})).unwrap_err().contains("já está"));
    assert_eq!(undo(&mut b.world(), &c, false), Undo::Done);
    assert!(b.favorites.is_empty());
}

#[test]
fn a_build_volta_e_avisa_se_a_pessoa_mexeu_depois() {
    let mut b = Bench::new("build");
    // Modelo pequeno manda número como texto.
    let c = b.change("mudar_build", json!({"nome": "Alfa", "arma": "Lâmina Um", "nivel": "80", "refino": 3}));
    assert!(c.rows.iter().any(|r| r.0 == "Arma" && r.1 == "nenhuma" && r.2 == "Lâmina Um"), "{:?}", c.rows);
    assert!(c.rows.iter().any(|r| r.0 == "Nível" && r.2 == "80"));
    let after = b.calc.knobs(&b.ctx, &b.store, 1).unwrap();
    // A pessoa põe outra arma: desfazer mostra como está e espera.
    let w = desk::Wish { weapon: Some(12), ..Default::default() };
    b.calc.adjust(&b.ctx, &b.store, 0.0, 1, &w).unwrap();
    let Undo::Differs(now) = undo(&mut b.world(), &c, false) else { panic!("devia perguntar") };
    assert!(now.contains("Lâmina Dois"), "{now}");
    assert_ne!(b.calc.knobs(&b.ctx, &b.store, 1).unwrap(), after);
    assert_eq!(undo(&mut b.world(), &c, true), Undo::Done);
    let k = b.calc.knobs(&b.ctx, &b.store, 1).unwrap();
    assert_eq!((k.weapon, k.level, k.rank), (None, None, None));
}

#[test]
fn testar_nao_muda_a_build() {
    let mut b = Bench::new("testar");
    let was = b.calc.knobs(&b.ctx, &b.store, 1).unwrap();
    let _ = b.run("testar_build", json!({"nome": "Alfa", "arma": "Lâmina Um"}));
    assert_eq!(b.calc.knobs(&b.ctx, &b.store, 1).unwrap(), was);
}

#[test]
fn o_time_enche_pede_quem_sai_e_volta() {
    let mut b = Bench::new("time");
    let first = b.change("time_por", json!({"nome": "Alfa"}));
    b.change("time_por", json!({"nome": "Beta"}));
    b.change("time_por", json!({"nome": "Órion"}));
    assert!(b.run("time_por", json!({"nome": "Beta Sombria"})).unwrap_err().contains("cheio"));
    let c = b.change("time_por", json!({"nome": "Beta Sombria", "no_lugar_de": "Beta"}));
    let has = |b: &mut Bench, id| b.calc.main_team(&b.ctx, &b.store).is_some_and(|t| t.place(id).is_some());
    assert!(has(&mut b, 3) && !has(&mut b, 2));
    assert_eq!(undo(&mut b.world(), &c, false), Undo::Done);
    assert!(!has(&mut b, 3) && has(&mut b, 2));
    // O time que a primeira mudança criou já tem mais gente: não some sozinho.
    assert!(matches!(undo(&mut b.world(), &first, false), Undo::Gone(_)));
    assert!(has(&mut b, 1));
}

#[test]
fn abrir_leva_a_tela_certa() {
    let mut b = Bench::new("abrir");
    let go = |b: &mut Bench, v: Value| match b.run("abrir", v) {
        Ok(Done::Open(p)) => p.go,
        x => panic!("{x:?}"),
    };
    assert_eq!(go(&mut b, json!({"tela": "ficha", "nome": "Alfa"})), Some(Go::View(View::Resonator(1))));
    assert_eq!(go(&mut b, json!({"tela": "build", "nome": "Alfa"})), Some(Go::Build(1)));
    for (name, v) in screens() {
        assert_eq!(go(&mut b, json!({"tela": name})), Some(Go::View(v)));
    }
}

#[test]
fn o_que_o_modelo_le_e_o_que_a_tela_mostra() {
    let mut b = Bench::new("texto");
    let Ok(Done::Piece(p)) = b.run("colecao", json!({})) else { panic!() };
    let t = p.text();
    for (l, v) in &p.rows {
        assert!(t.contains(&format!("{l}: {v}")));
    }
    // Sem histórico, o app não afirma quem falta.
    assert!(!t.contains("Não constam"), "{t}");
}
