//! O que se gastou com cada provedor no mês, e o limite. Fica em `agente-uso.json`, na pasta do app,
//! gravado a cada resposta: fechar o app no meio não zera a conta.
//!
//! Com preço conhecido (Anthropic pela tabela, OpenRouter pelo que ele informa) o limite é em dólar;
//! sem preço, é em tokens. O Ollama roda neste computador e não tem limite.

use crate::{turn, Ask, Fault, Item, Link, Provider, Reply, Stop};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const FILE: &str = "agente-uso.json";

/// Tokens de um pedido. `input` não conta os que vieram do cache.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Tokens {
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write
    }

    fn add(&mut self, t: Tokens) {
        self.input += t.input;
        self.output += t.output;
        self.cache_read += t.cache_read;
        self.cache_write += t.cache_write;
    }
}

/// Dólares por milhão de tokens (entrada, saída) da Anthropic, conferidos em 2026-12-10. O primeiro
/// começo de nome que bate vale. Modelo fora da tabela conta pelo mais caro dela.
const PRICES: [(&str, f64, f64); 14] = [
    ("claude-fable-5-2", 8.0, 40.0),
    ("claude-fable-5", 10.0, 50.0),
    ("claude-opus-5-6", 4.0, 20.0),
    ("claude-opus-5-5", 4.0, 20.0),
    ("claude-opus-5", 5.0, 25.0),
    ("claude-opus-4-8", 5.0, 25.0),
    ("claude-opus-4-7", 5.0, 25.0),
    ("claude-opus-4-6", 5.0, 25.0),
    ("claude-opus-4-5", 5.0, 25.0),
    ("claude-sonnet-5", 2.0, 10.0),
    ("claude-sonnet-4", 3.0, 15.0),
    // Acima de 100 mil tokens de entrada, cinco vezes mais (`usd`).
    ("claude-haiku-5-5", 0.1, 0.5),
    ("claude-haiku-4-5", 1.0, 5.0),
    ("", 10.0, 50.0),
];

/// O custo pela tabela e se ele é aproximado (modelo fora dela).
fn usd(model: &str, t: &Tokens) -> (f64, bool) {
    let (name, mut i, mut o) = PRICES.into_iter().find(|p| model.starts_with(p.0)).unwrap_or(PRICES[PRICES.len() - 1]);
    if name == "claude-haiku-5-5" && t.input + t.cache_read + t.cache_write > 100_000 {
        (i, o) = (i * 5.0, o * 5.0);
    }
    let sum = t.input as f64 * i + t.cache_write as f64 * i * 1.25 + t.cache_read as f64 * i * 0.1 + t.output as f64 * o;
    (sum / 1e6, name.is_empty())
}

/// Em que o limite deste provedor é contado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Dollars,
    Tokens,
    /// Roda aqui: não há o que limitar.
    Free,
}

pub fn unit(p: Provider) -> Unit {
    match p {
        Provider::Anthropic | Provider::OpenRouter => Unit::Dollars,
        Provider::Ollama => Unit::Free,
        Provider::OpenAi | Provider::Gemini | Provider::Other => Unit::Tokens,
    }
}

/// O gasto de um provedor no mês.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent {
    pub tokens: Tokens,
    pub usd: f64,
    /// Alguma parte é estimativa (resposta parada antes de o provedor dizer quanto usou).
    pub about: bool,
}

impl Spent {
    /// Na unidade do provedor.
    pub fn amount(&self, p: Provider) -> f64 {
        match unit(p) {
            Unit::Dollars => self.usd,
            Unit::Tokens => self.tokens.total() as f64,
            Unit::Free => 0.0,
        }
    }

    /// Já chegou no limite? `None` é sem limite.
    pub fn over(&self, p: Provider, limit: Option<f64>) -> bool {
        unit(p) != Unit::Free && limit.is_some_and(|l| self.amount(p) >= l)
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Month {
    /// "2026-12".
    month: String,
    providers: BTreeMap<Provider, Spent>,
}

/// O livro do mês. Um por pasta de dados, dividido entre a tela e os pedidos.
pub struct Ledger {
    path: PathBuf,
    month: Mutex<Month>,
}

impl Ledger {
    pub fn open(dir: &Path) -> Ledger {
        let path = dir.join(FILE);
        let month = read(&path).unwrap_or_default();
        Ledger { path, month: Mutex::new(month) }
    }

    pub fn spent(&self, p: Provider) -> Spent {
        self.spent_in(p, &this_month())
    }

    fn spent_in(&self, p: Provider, now: &str) -> Spent {
        let m = self.lock();
        if m.month == now { m.providers.get(&p).copied().unwrap_or_default() } else { Spent::default() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Month> {
        self.month.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add(&self, p: Provider, t: Tokens, usd: f64, about: bool, now: &str) {
        let mut m = self.lock();
        // Outra janela do app pode ter gravado: vale quem gastou mais.
        if let Some(disk) = read(&self.path).filter(|d| d.month == m.month) {
            for (p, s) in disk.providers {
                let e = m.providers.entry(p).or_default();
                if s.tokens.total() > e.tokens.total() {
                    *e = s;
                }
            }
        }
        if m.month != now {
            *m = Month { month: now.to_owned(), providers: Default::default() };
        }
        let e = m.providers.entry(p).or_default();
        e.tokens.add(t);
        e.usd += usd;
        e.about |= about;
        // Troca de arquivo inteiro: queda no meio deixa o anterior. Sem conseguir gravar, a conta
        // continua valendo enquanto o app estiver aberto.
        let tmp = self.path.with_extension("json.novo");
        if let Ok(s) = serde_json::to_vec_pretty(&*m) {
            let _ = std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, &self.path));
        }
    }

    /// Um turno que respeita o limite, para quando `stop` pedir e soma o que gastou.
    pub async fn turn(&self, link: &Link, ask: &Ask, limit: Option<f64>, stop: &Stop, text: &mut (dyn FnMut(&str) + Send)) -> Result<Reply, Fault> {
        let p = link.provider;
        if self.spent(p).over(p, limit) {
            return Err(Fault::Limit);
        }
        let mut got = 0;
        let mut tee = |t: &str| {
            got += t.chars().count();
            text(t);
        };
        let out = tokio::select! {
            biased;
            _ = stop.wait() => Err(Fault::Stopped),
            r = turn(link, ask, &mut tee) => r,
        };
        let now = this_month();
        match &out {
            Ok(r) => {
                let (usd, about) = match r.cost {
                    Some(c) => (c, false),
                    None if p == Provider::Anthropic => usd(&ask.model, &r.tokens),
                    None => (0.0, false),
                };
                // Serviço que não diz o uso: vale a estimativa.
                if r.tokens.total() == 0 {
                    self.guess(p, ask, got, &now);
                } else {
                    self.add(p, r.tokens, usd, about, &now);
                }
            }
            // O pedido saiu, e o provedor cobra o que já fez.
            Err(Fault::Stopped | Fault::Cut | Fault::TimedOut | Fault::BadReply) => self.guess(p, ask, got, &now),
            Err(_) => {}
        }
        out
    }

    /// Soma uma estimativa: perto de 4 letras por token, e o preço pelo lado mais caro.
    fn guess(&self, p: Provider, ask: &Ask, output: usize, now: &str) {
        let items = ask.items.iter().map(|i| match i {
            Item::User(t) => t.len(),
            Item::Result { text, .. } => text.len(),
            Item::Reply(r) => r.raw.message.to_string().len(),
        });
        let tools = ask.tools.iter().map(|t| t.about.len() + t.input.to_string().len());
        let input = ask.system.len() + items.sum::<usize>() + tools.sum::<usize>();
        let t = Tokens { input: (input / 4 + 1) as u64, output: (output / 4 + 1) as u64, ..Default::default() };
        let model = if p == Provider::Anthropic { ask.model.as_str() } else { "" };
        let cost = if unit(p) == Unit::Dollars { usd(model, &t).0 } else { 0.0 };
        self.add(p, t, cost, true, now);
    }
}

fn read(path: &Path) -> Option<Month> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// "2026-12", em UTC.
fn this_month() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
    month_of(days as i64)
}

/// Do número de dias desde 1970 (calendário gregoriano, conta de Howard Hinnant).
fn month_of(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}-{m:02}", yoe + era * 400 + i64::from(m <= 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tethys-agente-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn os_meses() {
        for (d, m) in [(0, "1970-01"), (20_819, "2027-01"), (20_818, "2026-12"), (19_782, "2024-02"), (19_783, "2024-03")] {
            assert_eq!(month_of(d), m, "{d}");
        }
    }

    #[test]
    fn o_preco_da_tabela() {
        let t = Tokens { input: 1_000_000, output: 100_000, ..Default::default() };
        assert_eq!(usd("claude-opus-5-6", &t), (6.0, false));
        assert_eq!(usd("claude-sonnet-5-6", &t), (3.0, false));
        assert_eq!(usd("claude-modelo-novo", &t), (15.0, true));
        // O Haiku custa cinco vezes mais com pedido grande.
        assert!((usd("claude-haiku-5-5", &t).0 - 0.75).abs() < 1e-9);
        let small = Tokens { input: 100_000, output: 0, ..Default::default() };
        assert!((usd("claude-haiku-5-5", &small).0 - 0.01).abs() < 1e-9);
    }

    #[test]
    fn a_conta_do_mes_fica_no_disco_e_zera_no_mes_seguinte() {
        let d = dir("mes");
        let t = Tokens { input: 900, output: 100, ..Default::default() };
        let a = Ledger::open(&d);
        a.add(Provider::OpenAi, t, 0.0, false, "2026-12");
        // Outra janela gasta também; a primeira enxerga na soma seguinte.
        Ledger::open(&d).add(Provider::OpenAi, t, 0.0, false, "2026-12");
        a.add(Provider::OpenAi, t, 0.0, true, "2026-12");
        let s = Ledger::open(&d).spent_in(Provider::OpenAi, "2026-12");
        assert_eq!((s.tokens.total(), s.about), (3000, true));
        assert_eq!(a.spent_in(Provider::OpenAi, "2027-01"), Spent::default());
        a.add(Provider::Gemini, t, 0.0, false, "2027-01");
        assert_eq!(Ledger::open(&d).spent_in(Provider::OpenAi, "2027-01"), Spent::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn arquivo_estragado_nao_derruba() {
        let d = dir("estragado");
        std::fs::write(d.join(FILE), b"{\"month\":").unwrap();
        assert_eq!(Ledger::open(&d).spent(Provider::OpenAi), Spent::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn o_limite_na_unidade_de_cada_um() {
        let s = Spent { tokens: Tokens { input: 1000, ..Default::default() }, usd: 5.0, about: false };
        assert!(s.over(Provider::Anthropic, Some(5.0)));
        assert!(!s.over(Provider::Anthropic, Some(5.01)));
        assert!(!s.over(Provider::Anthropic, None));
        assert!(s.over(Provider::Gemini, Some(1000.0)));
        assert!(!s.over(Provider::Ollama, Some(0.0)));
    }
}
