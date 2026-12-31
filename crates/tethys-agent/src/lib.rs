//! Conversa com os provedores de IA. Não conhece telas nem a biblioteca do jogo: recebe o pedido
//! pronto e devolve texto, chamadas de ferramenta e uso.
//!
//! - [`Provider`]: quem atende e onde. [`Link`]: o provedor, o endereço e a chave de um pedido.
//! - [`models`] e [`turn`]: a lista de modelos e um turno. Cada formato tem o seu arquivo:
//!   `claude` (biblioteca oficial), `openai` (API Responses) e `compatible` (os outros).
//! - [`probe`]: o "Testar", que pede uma consulta de verdade.
//! - [`vault`]: a chave no cofre do Windows. [`usage`]: o que se gastou no mês e o limite.
//! - [`Job`]: um pedido numa thread própria, que a tela consulta a cada quadro.
//!
//! A chave só vai ao endereço do provedor dela: nenhum cliente segue redirecionamento.

mod claude;
mod compatible;
mod job;
mod net;
mod openai;
pub mod probe;
pub mod usage;
pub mod vault;

#[cfg(test)]
mod fake;

pub use job::{Job, Poll, Stop};
pub use net::check_address;
pub use usage::Tokens;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Quem atende o pedido.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
    Ollama,
    /// Qualquer serviço que fale o formato comum, no endereço que a pessoa digitar.
    Other,
}

impl Provider {
    pub const ALL: [Provider; 6] = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini, Provider::OpenRouter, Provider::Ollama, Provider::Other];

    pub fn name(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic",
            Provider::OpenAi => "OpenAI",
            Provider::Gemini => "Gemini",
            Provider::OpenRouter => "OpenRouter",
            Provider::Ollama => "Ollama",
            Provider::Other => "Outro compatível",
        }
    }

    /// O nome dele nos arquivos e no cofre. Não muda: é por ele que a chave guardada é achada.
    pub fn slug(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Gemini => "gemini",
            Provider::OpenRouter => "openrouter",
            Provider::Ollama => "ollama",
            Provider::Other => "outro",
        }
    }

    /// O endereço oficial; `None` quando é a pessoa que digita.
    pub fn address(self) -> Option<&'static str> {
        match self {
            Provider::Anthropic => Some("https://api.anthropic.com"),
            Provider::OpenAi => Some("https://api.openai.com/v1"),
            Provider::Gemini => Some("https://generativelanguage.googleapis.com/v1beta/openai"),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1"),
            Provider::Ollama => Some("http://localhost:11434/v1"),
            Provider::Other => None,
        }
    }

    /// Onde a pessoa cria a chave dela.
    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Provider::Anthropic => Some("https://platform.claude.com/settings/keys"),
            Provider::OpenAi => Some("https://platform.openai.com/api-keys"),
            Provider::Gemini => Some("https://aistudio.google.com/api-keys"),
            Provider::OpenRouter => Some("https://openrouter.ai/settings/keys"),
            Provider::Ollama | Provider::Other => None,
        }
    }

    /// Sem chave, ele não atende.
    pub fn needs_key(self) -> bool {
        !matches!(self, Provider::Ollama | Provider::Other)
    }

    /// Aceita chave (o Ollama deste computador não tem nenhuma).
    pub fn takes_key(self) -> bool {
        self != Provider::Ollama
    }
}

/// A chave. Não se imprime: `Debug` mostra só que existe, e não há `Display` nem `Serialize`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Sem os espaços e quebras de linha que vêm junto ao colar. Vazia não é chave.
    pub fn new(raw: &str) -> Option<Secret> {
        let s: String = raw.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        (!s.is_empty()).then_some(Secret(s))
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// Com quem falar: provedor, endereço conferido e chave.
#[derive(Clone, Debug)]
pub struct Link {
    pub provider: Provider,
    address: String,
    key: Option<Secret>,
}

impl Link {
    /// `typed` só vale para [`Provider::Other`]; os outros usam o endereço oficial.
    pub fn new(provider: Provider, typed: &str, key: Option<Secret>) -> Result<Link, Fault> {
        let address = match provider.address() {
            Some(a) => a.to_owned(),
            None => check_address(typed)?,
        };
        if provider.needs_key() && key.is_none() {
            return Err(Fault::NoKey);
        }
        Ok(Link { provider, address, key: key.filter(|_| provider.takes_key()) })
    }

    /// Para os testes: qualquer provedor falando com o servidor falso.
    #[cfg(test)]
    pub(crate) fn fake(provider: Provider, address: String, key: &str) -> Link {
        Link { provider, address, key: Secret::new(key) }
    }
}

/// Um modelo da lista do provedor.
#[derive(Clone, PartialEq, Debug)]
pub struct Model {
    pub id: String,
    /// Nome para mostrar, quando o provedor dá um.
    pub name: Option<String>,
}

/// Uma ferramenta que o modelo pode pedir.
#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub about: String,
    /// JSON Schema do que ela recebe (um objeto).
    pub input: Value,
}

/// Um pedido de ferramenta feito pelo modelo.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// `Err` com o texto recebido quando ele não é um objeto JSON: a ferramenta não roda.
    pub input: Result<Value, String>,
}

/// Por que o modelo parou.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum End {
    /// Terminou de responder.
    Done,
    /// Espera o resultado das ferramentas. Só neste caso uma ferramenta roda.
    Tools,
    /// Bateu no tamanho máximo da resposta.
    TooLong,
    /// Não quis responder.
    Refused,
}

/// A resposta de um turno.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    pub end: End,
    pub tokens: Tokens,
    /// Custo em dólar, quando o próprio provedor informa.
    pub cost: Option<f64>,
    /// A mensagem como o provedor mandou. Volta sem mexer no próximo pedido ao mesmo modelo: há
    /// campo que ele exige de volta (o Gemini assina as chamadas) e que não conhecemos.
    raw: Raw,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Raw {
    provider: Provider,
    model: String,
    message: Value,
}

impl Reply {
    /// Larga a mensagem original: ficam o texto e as chamadas. O raciocínio que vem nela só vale com a
    /// mesma instrução e as mesmas ferramentas de quando foi escrita.
    pub fn forget_raw(&mut self) {
        self.raw = Raw { provider: self.raw.provider, model: String::new(), message: Value::Null };
    }

    /// A mensagem original, se quem a escreveu é quem vai ler.
    fn raw_for(&self, link: &Link, model: &str) -> Option<&Value> {
        (self.raw.provider == link.provider && self.raw.model == model).then_some(&self.raw.message)
    }
}

/// Um pedaço da conversa. Ela só cresce: nada do meio é reescrito.
#[derive(Clone, Debug)]
pub enum Item {
    User(String),
    Reply(Reply),
    Result { id: String, text: String, failed: bool },
}

/// Um turno.
#[derive(Clone, Debug)]
pub struct Ask {
    pub model: String,
    pub system: String,
    pub items: Vec<Item>,
    pub tools: Vec<Tool>,
    /// Tamanho máximo da resposta, em tokens (o raciocínio conta).
    pub max_output: u32,
}

/// O que deu errado, com a frase que a tela mostra. Nunca leva a chave.
#[derive(Clone, PartialEq, Debug)]
pub enum Fault {
    NoKey,
    /// O provedor não aceitou a chave.
    KeyRefused,
    /// A conta não tem crédito ou não pode usar o modelo.
    NoAccess(String),
    NoModel,
    Busy,
    /// Sem resposta do endereço. `local`: o endereço é deste computador.
    Offline { local: bool },
    TimedOut,
    /// A resposta parou no meio.
    Cut,
    /// O serviço respondeu com erro.
    Server(u16, String),
    /// Mandou para outro endereço: não seguimos.
    Moved,
    /// Resposta que não dá para ler.
    BadReply,
    BadAddress(&'static str),
    /// O limite do mês acabou: o pedido nem saiu.
    Limit,
    /// A pessoa parou.
    Stopped,
    /// O cofre do Windows não respondeu.
    Vault,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let with = |f: &mut fmt::Formatter<'_>, head: &str, why: &str| if why.is_empty() { write!(f, "{head}.") } else { write!(f, "{head}: {why}") };
        match self {
            Fault::NoKey => f.write_str("Falta a chave."),
            Fault::KeyRefused => f.write_str("A chave foi recusada. Confira se ela é deste provedor e se ainda vale."),
            Fault::NoAccess(why) => with(f, "A sua conta não pode usar este modelo agora", why),
            Fault::NoModel => f.write_str("O provedor não conhece este modelo, ou a sua conta não tem acesso a ele."),
            Fault::Busy => f.write_str("O provedor pediu para esperar: pedidos demais em pouco tempo."),
            Fault::Offline { local: true } => f.write_str("Nada respondeu neste computador. Abra o programa que roda o modelo e tente de novo."),
            Fault::Offline { local: false } => f.write_str("Sem resposta do provedor. Confira a internet e tente de novo."),
            Fault::TimedOut => f.write_str("O provedor demorou demais para responder."),
            Fault::Cut => f.write_str("A resposta parou no meio."),
            Fault::Server(code, why) => with(f, &format!("O provedor devolveu o erro {code}"), why),
            Fault::Moved => f.write_str("O endereço mandou para outro lugar. O TETHYS não segue, para a chave não ir junto."),
            Fault::BadReply => f.write_str("O endereço respondeu algo que o TETHYS não entende."),
            Fault::BadAddress(why) => f.write_str(why),
            Fault::Limit => f.write_str("O limite do mês acabou."),
            Fault::Stopped => f.write_str("Parado."),
            Fault::Vault => f.write_str("O cofre do Windows não respondeu. A chave não foi guardada nem lida."),
        }
    }
}

impl std::error::Error for Fault {}

/// Os modelos que servem para conversar, na ordem do provedor.
pub async fn models(link: &Link) -> Result<Vec<Model>, Fault> {
    match link.provider {
        Provider::Anthropic => claude::models(link).await,
        _ => net::models(link).await,
    }
}

/// Um turno: manda a conversa e devolve a resposta inteira. `text` recebe os pedaços conforme chegam.
pub async fn turn(link: &Link, ask: &Ask, text: &mut (dyn FnMut(&str) + Send)) -> Result<Reply, Fault> {
    match link.provider {
        Provider::Anthropic => claude::turn(link, ask, text).await,
        Provider::OpenAi => openai::turn(link, ask, text).await,
        _ => compatible::turn(link, ask, text).await,
    }
}

/// O modelo que já vem escolhido: um nome conhecido, ou o único da lista. Entre vários desconhecidos
/// quem escolhe é a pessoa, porque o preço muda muito de um para o outro.
pub fn suggested(provider: Provider, list: &[Model]) -> Option<&Model> {
    let known: &[&str] = match provider {
        Provider::Anthropic => &["claude-opus-5-6", "claude-opus-5-5"],
        _ => &[],
    };
    known.iter().find_map(|k| list.iter().find(|m| m.id == *k)).or(if let [one] = list { Some(one) } else { None })
}

/// Lê o que veio em `input` como objeto JSON; vazio vale `{}` (ferramenta sem argumento).
fn input_of(raw: &str) -> Result<Value, String> {
    if raw.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(v) if v.is_object() => Ok(v),
        _ => Err(raw.to_owned()),
    }
}

/// O contrário de [`input_of`], para mandar de volta num formato que quer texto.
fn input_text(input: &Result<Value, String>) -> String {
    match input {
        Ok(v) => v.to_string(),
        Err(_) => "{}".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chave_nao_se_imprime() {
        let key = "sk-falsa-0123456789";
        let link = Link::new(Provider::OpenAi, "", Secret::new(key)).unwrap();
        assert!(!format!("{link:?}").contains("falsa"), "{link:?}");
        assert_eq!(Secret::new("  sk-a\r\nb ").unwrap().expose(), "sk-ab");
        assert_eq!(Secret::new(" \n"), None);
    }

    #[test]
    fn sem_chave_quem_precisa_dela_nem_comeca() {
        for p in Provider::ALL {
            let r = Link::new(p, "https://exemplo.com/v1", None);
            assert_eq!(r.err(), p.needs_key().then_some(Fault::NoKey), "{p:?}");
        }
        // O Ollama não recebe chave nem quando há uma guardada.
        assert_eq!(Link::new(Provider::Ollama, "", Secret::new("x")).unwrap().key, None);
    }

    #[test]
    fn argumento_que_nao_e_objeto_nao_vira_chamada() {
        assert_eq!(input_of(""), Ok(serde_json::json!({})));
        assert_eq!(input_of("{\"a\":1}"), Ok(serde_json::json!({"a": 1})));
        assert!(input_of("{\"a\":").is_err());
        assert!(input_of("[1]").is_err());
    }
}
