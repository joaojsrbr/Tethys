//! A agente no app: com quem ela fala (escolhido em Configurações) e o livro de gastos do mês.
//!
//! As escolhas ficam no `app.ron`. A chave nunca passa por aqui: mora no cofre do Windows
//! (`tethys_agent::vault`) e só é lida na hora do pedido, na thread dele.

pub mod chat;
pub mod tools;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tethys_agent::usage::{unit, Ledger, Unit};
use tethys_agent::{vault, Fault, Link, Provider};

/// O que a pessoa escolheu.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Quem responde.
    pub provider: Provider,
    by: BTreeMap<Provider, Setup>,
}

/// As escolhas de um provedor. Trocar de provedor não perde as do outro.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    /// Endereço digitado (só do "Outro compatível").
    pub address: String,
    pub model: Option<Picked>,
    /// "Testar" passou com esta ligação e este modelo.
    pub proven: bool,
    pub limit: Limit,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Picked {
    pub id: String,
    pub name: String,
}

/// Quanto dá para gastar por mês, na unidade do provedor.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Limit {
    /// O segundo degrau de [`steps`].
    #[default]
    Usual,
    Until(f64),
    Off,
}

/// Os limites oferecidos: valor e nome.
pub fn steps(p: Provider) -> &'static [(f64, &'static str)] {
    match unit(p) {
        Unit::Dollars => &[(2.0, "US$ 2"), (5.0, "US$ 5"), (10.0, "US$ 10"), (20.0, "US$ 20")],
        Unit::Tokens => &[(5e5, "500 mil"), (1e6, "1 mi"), (5e6, "5 mi"), (2e7, "20 mi")],
        Unit::Free => &[],
    }
}

impl Limit {
    /// O valor em uso; `None` é sem limite.
    pub fn value(self, p: Provider) -> Option<f64> {
        match self {
            Limit::Usual => steps(p).get(1).map(|s| s.0),
            Limit::Until(v) => Some(v),
            Limit::Off => None,
        }
    }
}

impl Prefs {
    pub fn get(&self, p: Provider) -> Setup {
        self.by.get(&p).cloned().unwrap_or_default()
    }

    pub fn of(&mut self, p: Provider) -> &mut Setup {
        self.by.entry(p).or_default()
    }

    /// Outro modelo: o teste do anterior não vale para ele.
    pub fn pick(&mut self, p: Provider, model: Picked) {
        let s = self.of(p);
        if s.model.as_ref().is_none_or(|m| m.id != model.id) {
            s.proven = false;
        }
        s.model = Some(model);
    }
}

pub struct Agent {
    pub prefs: Prefs,
    pub ledger: Arc<Ledger>,
}

impl Agent {
    pub fn new(dir: &Path, prefs: Prefs) -> Agent {
        Agent { prefs, ledger: Arc::new(Ledger::open(dir)) }
    }
}

/// A ligação com o provedor, com a chave do cofre. Só na thread do pedido.
pub fn link(p: Provider, address: &str) -> Result<Link, Fault> {
    Link::new(p, address, if p.takes_key() { vault::get(p)? } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trocar_o_modelo_pede_outro_teste() {
        let mut p = Prefs::default();
        let m = |id: &str| Picked { id: id.into(), name: id.into() };
        p.pick(Provider::Ollama, m("a"));
        p.of(Provider::Ollama).proven = true;
        p.pick(Provider::Ollama, m("a"));
        assert!(p.get(Provider::Ollama).proven, "o mesmo modelo continua testado");
        p.pick(Provider::Ollama, m("b"));
        assert!(!p.get(Provider::Ollama).proven);
    }

    #[test]
    fn todo_provedor_pago_comeca_com_limite() {
        for p in Provider::ALL {
            assert_eq!(Limit::default().value(p).is_some(), p != Provider::Ollama, "{p:?}");
            assert_eq!(Limit::Off.value(p), None);
        }
    }
}
