//! O formato comum (`/chat/completions`): Gemini, OpenRouter, Ollama e qualquer outro serviço que o
//! fale. A resposta chega em pedaços e é remontada **inteira**, com os campos que não conhecemos: o
//! Gemini assina as chamadas de ferramenta e recusa a conversa se a assinatura não voltar.

use crate::net::{self, Events};
use crate::{input_of, input_text, Ask, Call, End, Fault, Item, Link, Raw, Reply, Tokens};
use serde_json::{json, Map, Value};

pub async fn turn(link: &Link, ask: &Ask, text: &mut (dyn FnMut(&str) + Send)) -> Result<Reply, Fault> {
    let res = net::send(link, net::request(link, true, "chat/completions")?.json(&body(link, ask))).await?;
    let mut ev = Events::new(res);
    let mut msg = Map::new();
    let (mut finish, mut usage) = (None, Value::Null);
    while let Some(d) = ev.next().await? {
        if d.trim() == "[DONE]" {
            break;
        }
        let v: Value = serde_json::from_str(&d).map_err(|_| Fault::BadReply)?;
        if !v["error"].is_null() {
            let code = v["error"]["code"].as_u64().unwrap_or(500) as u16;
            return Err(net::refused(link, reqwest::StatusCode::from_u16(code).unwrap_or(reqwest::StatusCode::BAD_GATEWAY), &net::message_of(&v)));
        }
        if v["usage"].is_object() {
            usage = v["usage"].clone();
        }
        let choice = &v["choices"][0];
        if let Some(delta) = choice["delta"].as_object() {
            if let Some(t) = delta.get("content").and_then(Value::as_str) {
                text(t);
            }
            merge(&mut msg, delta);
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            finish = Some(f.to_owned());
        }
    }
    // Sem o motivo do fim, a resposta foi cortada.
    let finish = finish.ok_or(Fault::Cut)?;
    Ok(reply(link, ask, msg, &finish, &usage))
}

/// Junta um pedaço à mensagem: texto emenda, lista cresce, o resto troca.
fn merge(msg: &mut Map<String, Value>, delta: &Map<String, Value>) {
    for (k, v) in delta {
        if v.is_null() {
            continue;
        }
        if k == "tool_calls" {
            let calls = msg.entry(k.clone()).or_insert_with(|| json!([])).as_array_mut();
            if let Some(calls) = calls {
                v.as_array().into_iter().flatten().for_each(|c| merge_call(calls, c));
            }
            continue;
        }
        match (msg.get_mut(k), v) {
            // O papel vem repetido em todo pedaço em alguns serviços.
            (Some(Value::String(a)), Value::String(b)) if k != "role" => a.push_str(b),
            (Some(Value::Array(a)), Value::Array(b)) => a.extend(b.iter().cloned()),
            _ => {
                msg.insert(k.clone(), v.clone());
            }
        }
    }
}

/// Um pedaço de chamada: vai para a do mesmo número, a não ser que o `id` diga que é outra (há
/// serviço que manda todas com o número 0, ou sem número).
fn merge_call(calls: &mut Vec<Value>, c: &Value) {
    let id = c["id"].as_str().filter(|s| !s.is_empty());
    let same = |x: &Value| id.is_none_or(|id| x["id"].as_str().is_none_or(|y| y.is_empty() || y == id));
    let at = match c["index"].as_u64() {
        Some(n) => calls.iter().rposition(|x| x["index"].as_u64() == Some(n) && same(x)),
        None => id.map_or(calls.len().checked_sub(1), |id| calls.iter().position(|x| x["id"] == id)),
    };
    let Some(at) = at else {
        calls.push(c.clone());
        return;
    };
    let Some(new) = c.as_object() else { return };
    for (k, v) in new {
        if k == "function" {
            for (k, v) in v.as_object().into_iter().flatten() {
                match (&mut calls[at]["function"][k], v) {
                    (Value::String(a), Value::String(b)) if k == "arguments" => a.push_str(b),
                    (_, Value::Null) => {}
                    (Value::String(a), Value::String(b)) if b.is_empty() && !a.is_empty() => {}
                    (slot, _) => *slot = v.clone(),
                }
            }
        } else if !v.is_null() && v.as_str() != Some("") {
            calls[at][k] = v.clone();
        }
    }
}

fn body(link: &Link, ask: &Ask) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": ask.system})];
    for it in &ask.items {
        match it {
            Item::User(t) => msgs.push(json!({"role": "user", "content": t})),
            Item::Reply(r) => msgs.push(r.raw_for(link, &ask.model).cloned().unwrap_or_else(|| {
                let mut m = json!({"role": "assistant", "content": r.text});
                if !r.calls.is_empty() {
                    m["tool_calls"] = r.calls.iter().map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": input_text(&c.input)}})).collect();
                }
                m
            })),
            Item::Result { id, text, failed } => {
                let out = if *failed { format!("Erro: {text}") } else { text.clone() };
                msgs.push(json!({"role": "tool", "tool_call_id": id, "content": out}));
            }
        }
    }
    let mut b = json!({"model": ask.model, "messages": msgs, "stream": true, "stream_options": {"include_usage": true}, "max_tokens": ask.max_output});
    if !ask.tools.is_empty() {
        b["tools"] = ask.tools.iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.about, "parameters": t.input}})).collect();
    }
    b
}

fn reply(link: &Link, ask: &Ask, mut msg: Map<String, Value>, finish: &str, usage: &Value) -> Reply {
    msg.insert("role".into(), "assistant".into());
    // O número só serve para juntar os pedaços. Sem `id` (há serviço local que não dá), damos um,
    // para o resultado saber a que chamada responde.
    if let Some(calls) = msg.get_mut("tool_calls").and_then(Value::as_array_mut) {
        for (i, c) in calls.iter_mut().enumerate() {
            if let Some(o) = c.as_object_mut() {
                o.remove("index");
                if o.get("id").and_then(Value::as_str).is_none_or(str::is_empty) {
                    o.insert("id".into(), format!("chamada_{i}").into());
                }
                o.entry("type").or_insert("function".into());
            }
        }
    }
    let msg = Value::Object(msg);
    let calls: Vec<Call> = msg["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Call { id: c["id"].as_str().unwrap_or_default().to_owned(), name: c["function"]["name"].as_str().unwrap_or_default().to_owned(), input: arguments(&c["function"]["arguments"]) })
        .collect();
    let end = match finish {
        "length" => End::TooLong,
        "content_filter" => End::Refused,
        // Alguns serviços terminam com "stop" mesmo pedindo ferramenta.
        _ if !calls.is_empty() => End::Tools,
        _ => End::Done,
    };
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let cached = n(&usage["prompt_tokens_details"]["cached_tokens"]);
    let tokens = Tokens { input: n(&usage["prompt_tokens"]).saturating_sub(cached), output: n(&usage["completion_tokens"]), cache_read: cached, cache_write: 0 };
    Reply {
        text: msg["content"].as_str().unwrap_or_default().to_owned(),
        calls: if end == End::Tools { calls } else { vec![] },
        end,
        tokens,
        cost: usage["cost"].as_f64(),
        raw: Raw { provider: link.provider, model: ask.model.clone(), message: msg },
    }
}

/// O formato pede texto, mas há serviço que manda o objeto direto.
fn arguments(v: &Value) -> Result<Value, String> {
    if v.is_object() { Ok(v.clone()) } else { input_of(v.as_str().unwrap_or_default()) }
}
