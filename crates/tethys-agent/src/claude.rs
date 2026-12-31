//! Anthropic, pela biblioteca oficial. É o único arquivo que a conhece (ela ainda está em beta).

use crate::{net, Ask, Call, End, Fault, Item, Link, Model, Provider, Raw, Reply, Tokens};
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaCacheControlEphemeral, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTool, BetaToolInputSchema, MessageCreateParams,
};
use anthropic::types::models::ModelListParams;
use anthropic::{ApiErrorKind, CallError, Client, StreamError};
use serde_json::{json, Value};
use std::time::Duration;

fn client(link: &Link) -> Result<Client, Fault> {
    let key = link.key.as_ref().ok_or(Fault::NoKey)?;
    Client::builder()
        .api_key(key.expose())
        .base_url(link.address.as_str())
        // Um redirecionamento não leva a chave, mas levaria a conversa.
        .max_redirects(0)
        .max_retries(1)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| Fault::KeyRefused)
}

pub async fn models(link: &Link) -> Result<Vec<Model>, Fault> {
    let page = client(link)?.models().list(ModelListParams::new().limit(100)).await.map_err(|e| call_fault(link, &e))?;
    Ok(page.data.into_iter().map(|m| Model { id: m.id, name: Some(m.display_name) }).collect())
}

/// Os modelos que aceitam a troca automática quando um se recusa a responder.
fn falls_back(model: &str) -> bool {
    ["claude-fable-5", "claude-opus-5", "claude-sonnet-5-5", "claude-sonnet-5-6"].iter().any(|m| model.starts_with(m))
}

pub async fn turn(link: &Link, ask: &Ask, text: &mut (dyn FnMut(&str) + Send)) -> Result<Reply, Fault> {
    let messages = history(link, ask)?;
    let mut p = MessageCreateParams::new(ask.model.as_str(), messages, i64::from(ask.max_output))
        .system(ask.system.as_str())
        // A conversa só cresce no fim: o começo dela já foi lido no pedido anterior.
        .cache_control(BetaCacheControl::Ephemeral(BetaCacheControlEphemeral::new()));
    for t in &ask.tools {
        let schema = BetaToolInputSchema::try_from(t.input.clone()).map_err(|_| Fault::BadReply)?;
        p = p.add_tool(BetaTool::new(&t.name, schema).description(t.about.as_str()).eager_input_streaming(true));
    }
    if falls_back(&ask.model) {
        // O esforço padrão muda de um modelo para outro: fica dito.
        p = p.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default).output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium));
    }
    let mut stream = client(link)?.beta().messages().create_stream(p).accumulate().await.map_err(|e| call_fault(link, &e))?;
    while let Some(ev) = stream.try_next().await.map_err(|e| stream_fault(link, &e))? {
        if let Some(t) = ev.text_delta() {
            text(t);
        }
    }
    let m = stream.final_message().await.map_err(|e| stream_fault(link, &e))?;
    reply(ask, m)
}

fn reply(ask: &Ask, mut m: BetaMessage) -> Result<Reply, Fault> {
    let end = match &m.stop_reason {
        Some(BetaStopReason::ToolUse) => End::Tools,
        Some(BetaStopReason::Refusal) => End::Refused,
        Some(BetaStopReason::MaxTokens | BetaStopReason::ModelContextWindowExceeded) => End::TooLong,
        Some(_) => End::Done,
        // Sem motivo, a resposta não chegou ao fim.
        None => return Err(Fault::Cut),
    };
    // O que o modelo que se recusou pensou ou pediu antes da troca não volta no próximo pedido, e
    // texto vazio também não.
    if let Some(at) = m.content.iter().rposition(|b| b.kind() == "fallback") {
        let mut i = 0;
        m.content.retain(|b| {
            i += 1;
            i > at || matches!(b, BetaContentBlock::Text(_)) || b.kind() == "fallback"
        });
    }
    m.content.retain(|b| !matches!(b, BetaContentBlock::Text(t) if t.text.is_empty()));
    let calls = if end == End::Tools { m.tool_uses().map(|c| Call { id: c.id.clone(), name: c.name.clone(), input: if c.input.is_object() { Ok(c.input.clone()) } else { Err(c.input.to_string()) } }).collect() } else { vec![] };
    let u = &m.usage;
    let n = |v: i64| v.max(0) as u64;
    let tokens = Tokens { input: n(u.input_tokens), output: n(u.output_tokens), cache_read: n(u.cache_read_input_tokens.unwrap_or(0)), cache_write: n(u.cache_creation_input_tokens.unwrap_or(0)) };
    let text = m.text();
    let message = serde_json::to_value(BetaMessageParam::from(m)).map_err(|_| Fault::BadReply)?;
    Ok(Reply { text, calls, end, tokens, cost: None, raw: Raw { provider: Provider::Anthropic, model: ask.model.clone(), message } })
}

/// A conversa no formato dela. Resultados seguidos vão juntos numa mensagem só.
fn history(link: &Link, ask: &Ask) -> Result<Vec<BetaMessageParam>, Fault> {
    let mut out: Vec<Value> = vec![];
    for it in &ask.items {
        match it {
            Item::User(t) => out.push(json!({"role": "user", "content": t})),
            Item::Reply(r) => match r.raw_for(link, &ask.model) {
                Some(raw) => out.push(raw.clone()),
                None => {
                    let mut blocks: Vec<Value> = vec![];
                    if !r.text.is_empty() {
                        blocks.push(json!({"type": "text", "text": r.text}));
                    }
                    blocks.extend(r.calls.iter().map(|c| json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.input.clone().unwrap_or(json!({}))})));
                    if !blocks.is_empty() {
                        out.push(json!({"role": "assistant", "content": blocks}));
                    }
                }
            },
            Item::Result { id, text, failed } => {
                let block = json!({"type": "tool_result", "tool_use_id": id, "content": text, "is_error": failed});
                match out.last_mut().filter(|m| m["role"] == "user" && m["content"].is_array()) {
                    Some(m) => m["content"].as_array_mut().expect("é uma lista").push(block),
                    None => out.push(json!({"role": "user", "content": [block]})),
                }
            }
        }
    }
    out.into_iter().map(|v| BetaMessageParam::try_from(v).map_err(|_| Fault::BadReply)).collect()
}

fn call_fault(link: &Link, e: &CallError) -> Fault {
    match e {
        CallError::Api(e) => {
            let status = e.status();
            if status.is_redirection() {
                return Fault::Moved;
            }
            if e.kind() == ApiErrorKind::Overloaded {
                return Fault::Busy;
            }
            net::refused(link, reqwest::StatusCode::from_u16(status.as_u16()).unwrap_or_default(), e.message().unwrap_or_default())
        }
        CallError::Timeout(_) => Fault::TimedOut,
        CallError::Connection(_) => Fault::Offline { local: false },
        _ => Fault::BadReply,
    }
}

fn stream_fault(link: &Link, e: &StreamError) -> Fault {
    match e {
        StreamError::Event(e) => match e.kind() {
            ApiErrorKind::Overloaded | ApiErrorKind::RateLimit => Fault::Busy,
            _ => Fault::Server(500, net::clean(link, e.message().unwrap_or_default())),
        },
        StreamError::Timeout(_) => Fault::TimedOut,
        StreamError::Connection(_) => Fault::Cut,
        // O fim que não veio aparece aqui como leitura incompleta.
        _ => Fault::Cut,
    }
}
