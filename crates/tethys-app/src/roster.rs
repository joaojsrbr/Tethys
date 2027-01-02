//! Quem você tem: a base das Equipes e da camada "Meus times" do Céu.
//!
//! Três origens, nesta ordem de força:
//! 1. **Você marcou** (`conta.db`, chave `owned_manual`): tenho / não tenho, à mão. Vence as outras.
//! 2. **Histórico de convocações**: todo personagem que saiu num tiro guardado.
//! 3. **Rover**: vem com a conta (as formas de cada elemento).
//!
//! O histórico só prova o que a API devolveu: quem veio de evento, missão ou de antes do período
//! do histórico fica de fora até ser marcado.

use crate::app::Store;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

pub const KEY_MANUAL: &str = "owned_manual";
/// `false` = quem você não tem aparece aceso nas grades.
const KEY_DIM: &str = "dim_missing";

/// De onde vem a posse de um Resonator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Manual,
    History,
    Rover,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Manual => "você marcou",
            Source::History => "do histórico",
            Source::Rover => "vem com a conta",
        }
    }
}

#[derive(Default, Debug, Clone)]
pub struct Roster {
    /// Quem conta como "tenho" (já com as marcações).
    pub owned: BTreeSet<u32>,
    /// Personagens no histórico de convocações.
    pub history: BTreeSet<u32>,
    /// As formas do Rover que a biblioteca tem.
    pub rover: BTreeSet<u32>,
    /// Marcações à mão: `true` = tenho, `false` = não tenho.
    pub manual: BTreeMap<u32, bool>,
    /// O histórico não abriu (ex.: sem `conta.db`): a tela avisa em vez de dizer "nenhum".
    pub error: Option<String>,
    /// Cópias tiradas no histórico: Resonators e armas, por id.
    pub copies: BTreeMap<u32, u32>,
    pub weapon_copies: BTreeMap<u32, u32>,
    /// Há histórico de convocações (sem ele a grade não marca quem falta).
    pub has_history: bool,
}

impl Roster {
    pub fn has(&self, id: u32) -> bool {
        self.owned.contains(&id)
    }

    /// Sequência pelo histórico (cópias − 1, até S6). `None` sem cópia tirada.
    pub fn sequence(&self, id: u32) -> Option<u32> {
        self.copies.get(&id).filter(|n| **n > 0).map(|n| (n - 1).min(6))
    }

    /// Refinamento pelo histórico (cópias, até R5). `None` sem cópia tirada.
    pub fn refinement(&self, id: u32) -> Option<u32> {
        self.weapon_copies.get(&id).filter(|n| **n > 0).map(|n| (*n).min(5))
    }

    /// Por que conta como tenho (ou `None` se não tem).
    pub fn source(&self, id: u32) -> Option<Source> {
        match self.manual.get(&id) {
            Some(true) => Some(Source::Manual),
            Some(false) => None,
            None if self.history.contains(&id) => Some(Source::History),
            None if self.rover.contains(&id) => Some(Source::Rover),
            None => None,
        }
    }

    fn build(store: &Store, manual: BTreeMap<u32, bool>) -> Self {
        let mut r = Roster { manual, ..Default::default() };
        // Sem conta.db ainda: histórico vazio (não cria o arquivo só por abrir a tela).
        let has_account = tethys_sync::account::account_path(&store.data_dir).is_file() || cfg!(target_arch = "wasm32");
        if has_account {
            match tethys_sync::account::open(&store.data_dir).and_then(|c| Ok((tethys_sync::convene::owned_characters(&c)?, tethys_sync::convene::pulled_copies(&c)?))) {
                Ok((h, copies)) => {
                    r.has_history = !copies.is_empty();
                    r.history = h;
                    for ((kind, id), n) in copies {
                        match kind.as_str() {
                            "character" => r.copies.insert(id, n),
                            "weapon" => r.weapon_copies.insert(id, n),
                            _ => None,
                        };
                    }
                }
                Err(e) => r.error = Some(format!("{e:#}")),
            }
        }
        if let Some(lib) = &store.library {
            r.rover = lib.resonators.iter().filter(|x| x.name.get("en").is_some_and(|n| n.starts_with("Rover"))).map(|x| x.id).collect();
            for x in &lib.resonators {
                if r.source(x.id).is_some() {
                    r.owned.insert(x.id);
                }
            }
        }
        r
    }
}

#[derive(Clone)]
struct Cached {
    dir: PathBuf,
    /// Instante da tela em que foi lido: entrar de novo numa tela relê (pega uma importação nova).
    stamp: f64,
    roster: Arc<Roster>,
}

fn id() -> egui::Id {
    egui::Id::unique("tethys_roster")
}

/// Quem você tem. Lido de novo quando `stamp` muda (passe `Ctx::entered`: cada entrada numa tela
/// relê o histórico, barato) ou depois de uma marcação.
pub fn get(ctx: &egui::Context, store: &Store, stamp: f64) -> Arc<Roster> {
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(id())) {
        if c.dir == store.data_dir && c.stamp == stamp {
            return c.roster;
        }
    }
    crate::user::init(ctx, &store.data_dir);
    let manual: BTreeMap<u32, bool> = crate::user::get(ctx, KEY_MANUAL).unwrap_or_default();
    let roster = Arc::new(Roster::build(store, manual));
    ctx.data_mut(|d| d.insert_temp(id(), Cached { dir: store.data_dir.clone(), stamp, roster: roster.clone() }));
    roster
}

/// Marca à mão (`Some(true)` tenho, `Some(false)` não tenho) ou tira a marcação (`None`).
pub fn set_manual(ctx: &egui::Context, store: &Store, id_: u32, v: Option<bool>) {
    crate::user::init(ctx, &store.data_dir);
    let mut manual: BTreeMap<u32, bool> = crate::user::get(ctx, KEY_MANUAL).unwrap_or_default();
    match v {
        Some(b) => manual.insert(id_, b),
        None => manual.remove(&id_),
    };
    crate::user::set(ctx, KEY_MANUAL, &manual);
    forget(ctx);
}

/// Tira todas as marcações à mão.
pub fn clear_manual(ctx: &egui::Context, store: &Store) {
    replace_manual(ctx, store, &BTreeMap::new());
}

/// Troca todas as marcações de uma vez (o "Desfazer" de [`clear_manual`]).
pub fn replace_manual(ctx: &egui::Context, store: &Store, manual: &BTreeMap<u32, bool>) {
    crate::user::init(ctx, &store.data_dir);
    crate::user::set(ctx, KEY_MANUAL, manual);
    forget(ctx);
}

/// Escurecer, nas grades, quem você não tem (ligado de início). Vale depois de [`get`].
pub fn dims(ctx: &egui::Context) -> bool {
    crate::user::get(ctx, KEY_DIM).unwrap_or(true)
}

pub fn set_dims(ctx: &egui::Context, on: bool) {
    crate::user::set(ctx, KEY_DIM, &on);
}

/// O quanto o escurecido está ligado agora (0 a 1): a grade acende e apaga junto com o botão. Leia uma
/// vez por tela, fora do laço dos cards.
pub fn dimming(ctx: &egui::Context) -> f32 {
    let t = if crate::theme::reduced(ctx) { 0.0 } else { 0.2 };
    ctx.animate_bool_with_time(egui::Id::unique("tethys_dimming"), dims(ctx), t)
}

/// Faz a próxima leitura reler tudo.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Cached>(id()));
}
