//! O "Testar" das Configurações: um pedido de verdade em que o modelo **precisa** consultar o app para
//! responder. Quem não consulta não serve para a agente, que tira todo número da biblioteca.

use crate::usage::{Ledger, Spent};
use crate::{Ask, End, Fault, Item, Link, Stop, Tokens, Tool};
use serde_json::json;
use std::time::{Duration, Instant};

const TOOL: &str = "ler_biblioteca";
const SYSTEM: &str = "Você confere a ligação do TETHYS, um app de consulta de Wuthering Waves. \
Responda em português do Brasil, em uma frase curta. Todo número vem das ferramentas: não use a memória nem estime.";
const QUESTION: &str = "Consulte a biblioteca e diga quantos Resonators ela tem.";

/// O resultado do teste.
#[derive(Clone, PartialEq, Debug)]
pub struct Proof {
    pub reply: String,
    pub time: Duration,
    pub tokens: Tokens,
    /// O que o teste custou em dólar; `None` quando o provedor não tem preço conhecido.
    pub usd: Option<f64>,
    /// Consultou o app e usou o que leu.
    pub consults: bool,
}

/// Faz o teste. `count` é quantos Resonators a biblioteca tem.
pub async fn run(link: &Link, model: &str, count: usize, ledger: &Ledger, limit: Option<f64>, stop: &Stop) -> Result<Proof, Fault> {
    let t0 = Instant::now();
    let before = ledger.spent(link.provider);
    let tool = Tool {
        name: TOOL.into(),
        about: "Lê a biblioteca do TETHYS neste computador e devolve quantos Resonators ela tem.".into(),
        input: json!({"type": "object", "properties": {}, "additionalProperties": false}),
    };
    let mut ask = Ask { model: model.to_owned(), system: SYSTEM.into(), items: vec![Item::User(QUESTION.into())], tools: vec![tool], max_output: 2048 };
    let first = ledger.turn(link, &ask, limit, stop, &mut |_| {}).await?;
    let mut tokens = first.tokens;
    let called = first.end == End::Tools && first.calls.iter().any(|c| c.name == TOOL);
    let (reply, consults) = if called {
        let calls = first.calls.clone();
        ask.items.push(Item::Reply(first));
        ask.items.extend(calls.into_iter().map(|c| {
            let known = c.name == TOOL;
            Item::Result { id: c.id, text: if known { json!({"resonators": count}).to_string() } else { "Ferramenta desconhecida.".into() }, failed: !known }
        }));
        let last = ledger.turn(link, &ask, limit, stop, &mut |_| {}).await?;
        tokens = Tokens { input: tokens.input + last.tokens.input, output: tokens.output + last.tokens.output, cache_read: tokens.cache_read + last.tokens.cache_read, cache_write: tokens.cache_write + last.tokens.cache_write };
        let used = says(&last.text, count);
        (last.text, used)
    } else {
        (first.text, false)
    };
    let usd = (crate::usage::unit(link.provider) == crate::usage::Unit::Dollars).then(|| since(before, ledger.spent(link.provider)));
    Ok(Proof { reply: reply.trim().to_owned(), time: t0.elapsed(), tokens, usd, consults })
}

/// O que se gastou entre as duas leituras (a virada do mês zera a conta).
fn since(before: Spent, after: Spent) -> f64 {
    if after.usd >= before.usd { after.usd - before.usd } else { after.usd }
}

/// O número lido aparece na frase, sozinho (59 não vale dentro de 1590).
fn says(text: &str, count: usize) -> bool {
    text.split(|c: char| !c.is_ascii_digit()).any(|n| n == count.to_string())
}

#[cfg(test)]
mod tests {
    use super::says;

    #[test]
    fn o_numero_tem_de_ser_o_lido() {
        assert!(says("A biblioteca tem **59** Resonators.", 59));
        assert!(!says("A biblioteca tem 1590 Resonators.", 59));
        assert!(!says("A biblioteca tem muitos.", 59));
    }
}
