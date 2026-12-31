//! OpenAI, pela API Responses: os modelos novos dela só usam ferramenta por aqui. Vai sempre com
//! `store: false`, para a conversa não ficar guardada lá.

use crate::net::{self, Events};
use crate::{input_of, input_text, Ask, Call, End, Fault, Item, Link, Raw, Reply, Tokens};
use serde_json::{json, Value};

pub async fn turn(link: &Link, ask: &Ask, text: &mut (dyn FnMut(&str) + Send)) -> Result<Reply, Fault> {
    let res = net::send(link, net::request(link, true, "responses")?.json(&body(link, ask))).await?;
    let mut ev = Events::new(res);
    while let Some(d) = ev.next().await? {
        if d == "[DONE]" {
            break;
        }
        let v: Value = serde_json::from_str(&d).map_err(|_| Fault::BadReply)?;
        match v["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" => text(v["delta"].as_str().unwrap_or_default()),
            "response.completed" | "response.incomplete" => return reply(link, ask, &v["response"]),
            "response.failed" => return Err(failed(link, &v["response"]["error"])),
            "error" => return Err(failed(link, if v["error"].is_object() { &v["error"] } else { &v })),
            _ => {}
        }
    }
    // Acabou sem o evento do fim.
    Err(Fault::Cut)
}

fn failed(link: &Link, e: &Value) -> Fault {
    match e["code"].as_str().unwrap_or_default() {
        "rate_limit_exceeded" | "server_is_overloaded" => Fault::Busy,
        "insufficient_quota" => Fault::NoAccess(net::clean(link, e["message"].as_str().unwrap_or_default())),
        _ => Fault::Server(500, net::clean(link, e["message"].as_str().unwrap_or_default())),
    }
}

fn body(link: &Link, ask: &Ask) -> Value {
    let mut input: Vec<Value> = vec![];
    for it in &ask.items {
        match it {
            Item::User(t) => input.push(json!({"role": "user", "content": t})),
            Item::Reply(r) => match r.raw_for(link, &ask.model).and_then(Value::as_array) {
                // Os itens de raciocínio vêm cifrados e têm de voltar como vieram.
                Some(raw) => input.extend(raw.iter().cloned()),
                None => {
                    if !r.text.is_empty() {
                        input.push(json!({"role": "assistant", "content": r.text}));
                    }
                    input.extend(r.calls.iter().map(|c| json!({"type": "function_call", "call_id": c.id, "name": c.name, "arguments": input_text(&c.input)})));
                }
            },
            Item::Result { id, text, failed } => {
                let out = if *failed { format!("Erro: {text}") } else { text.clone() };
                input.push(json!({"type": "function_call_output", "call_id": id, "output": out}));
            }
        }
    }
    let mut b = json!({"model": ask.model, "instructions": ask.system, "input": input, "store": false, "stream": true, "max_output_tokens": ask.max_output});
    if !ask.tools.is_empty() {
        b["tools"] = ask.tools.iter().map(|t| json!({"type": "function", "name": t.name, "description": t.about, "parameters": t.input, "strict": false})).collect();
    }
    b
}

fn reply(link: &Link, ask: &Ask, r: &Value) -> Result<Reply, Fault> {
    let output = r["output"].as_array().ok_or(Fault::BadReply)?;
    let parts = || output.iter().filter(|o| o["type"] == "message").flat_map(|o| o["content"].as_array().into_iter().flatten());
    let text: String = parts().filter(|p| p["type"] == "output_text").filter_map(|p| p["text"].as_str()).collect();
    let calls: Vec<Call> = output
        .iter()
        .filter(|o| o["type"] == "function_call")
        .map(|o| Call { id: o["call_id"].as_str().unwrap_or_default().to_owned(), name: o["name"].as_str().unwrap_or_default().to_owned(), input: input_of(o["arguments"].as_str().unwrap_or_default()) })
        .collect();
    let whole = r["status"] == "completed";
    let end = match (whole, r["incomplete_details"]["reason"].as_str()) {
        (false, Some("content_filter")) => End::Refused,
        (false, _) => End::TooLong,
        _ if parts().any(|p| p["type"] == "refusal") => End::Refused,
        _ if !calls.is_empty() => End::Tools,
        _ => End::Done,
    };
    let u = &r["usage"];
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let cached = n(&u["input_tokens_details"]["cached_tokens"]);
    let tokens = Tokens { input: n(&u["input_tokens"]).saturating_sub(cached), output: n(&u["output_tokens"]), cache_read: cached, cache_write: 0 };
    let raw = Raw { provider: link.provider, model: ask.model.clone(), message: Value::Array(output.clone()) };
    Ok(Reply { text, calls: if end == End::Tools { calls } else { vec![] }, end, tokens, cost: None, raw })
}
