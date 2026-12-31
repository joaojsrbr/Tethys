//! Provedores falsos, neste computador, e os testes dos três formatos. Nenhum teste sai para a rede
//! nem usa chave de verdade.

use crate::usage::Ledger;
use crate::{models, probe, turn, Ask, Call, End, Fault, Item, Link, Provider, Reply, Stop, Tool};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const KEY: &str = "sk-falsa-0123456789";

/// Um pedido que o servidor recebeu.
struct Got {
    path: String,
    head: String,
    body: Value,
}

/// O que responder a um pedido.
enum Say {
    /// Situação e corpo JSON.
    Json(u16, Value),
    /// Eventos, e o que fazer no fim.
    Stream(Vec<Value>, Tail),
    /// Manda para outro endereço.
    Redirect(String),
}

enum Tail {
    /// Fecha direito.
    Close,
    /// Fica mudo, com a conexão aberta.
    Hang,
}

struct Server {
    url: String,
    got: Receiver<Got>,
}

/// Sobe um servidor que atende os pedidos com `answer`, um por vez, até o teste acabar.
fn serve(mut answer: impl FnMut(&Got) -> Say + Send + 'static) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let (tx, got) = channel();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { return };
            let Some(g) = read(&s) else { continue };
            let say = answer(&g);
            if tx.send(g).is_err() {
                return;
            }
            let _ = write(&mut s, say);
        }
    });
    Server { url, got }
}

fn read(s: &TcpStream) -> Option<Got> {
    let mut r = BufReader::new(s);
    let (mut head, mut line) = (String::new(), String::new());
    while r.read_line(&mut line).ok()? > 2 {
        head.push_str(&line);
        line.clear();
    }
    let n = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
    let mut body = vec![0; n];
    r.read_exact(&mut body).ok()?;
    let path = head.split_whitespace().nth(1)?.to_owned();
    Some(Got { path, head, body: serde_json::from_slice(&body).unwrap_or_default() })
}

fn write(s: &mut TcpStream, say: Say) -> std::io::Result<()> {
    match say {
        Say::Json(code, v) => {
            let b = v.to_string();
            write!(s, "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{b}", b.len())
        }
        Say::Redirect(to) => write!(s, "HTTP/1.1 307 X\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"),
        Say::Stream(events, tail) => {
            write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n")?;
            for e in events {
                if let Some(t) = e["type"].as_str() {
                    writeln!(s, "event: {t}")?;
                }
                // Em dois pedaços: um evento quase nunca chega inteiro de uma vez.
                let d = format!("data: {e}\r\n\r\n");
                let mid = (0..=d.len() / 2).rev().find(|i| d.is_char_boundary(*i)).unwrap_or(0);
                s.write_all(&d.as_bytes()[..mid])?;
                s.flush()?;
                std::thread::sleep(Duration::from_millis(2));
                s.write_all(&d.as_bytes()[mid..])?;
                s.flush()?;
            }
            if matches!(tail, Tail::Hang) {
                std::thread::sleep(Duration::from_secs(20));
            }
            Ok(())
        }
    }
}

fn run<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
}

fn link(p: Provider, s: &Server) -> Link {
    Link::fake(p, s.url.clone(), KEY)
}

fn ask(items: Vec<Item>) -> Ask {
    let tool = Tool { name: "ler_biblioteca".into(), about: "Lê.".into(), input: json!({"type": "object", "properties": {}}) };
    Ask { model: "modelo".into(), system: "Seja breve.".into(), items, tools: vec![tool], max_output: 500 }
}

fn hi() -> Ask {
    ask(vec![Item::User("oi".into())])
}

fn say(p: Provider, s: &Server, a: &Ask) -> (Result<Reply, Fault>, String) {
    let mut seen = String::new();
    let r = run(turn(&link(p, s), a, &mut |t| seen.push_str(t)));
    (r, seen)
}

/// Um de cada formato, na ordem em que os casos são contados.
const FORMATS: [Provider; 3] = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini];

/// O que o Gemini manda junto da chamada e exige de volta.
fn signature() -> Value {
    json!({"google": {"thought_signature": "assinatura-secreta"}})
}

/// Os eventos de uma resposta em texto, em dois pedaços.
fn text_events(p: Provider, a: &str, b: &str) -> Vec<Value> {
    match p {
        Provider::Anthropic => vec![
            json!({"type": "message_start", "message": {"id": "m", "type": "message", "role": "assistant", "model": "modelo", "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 12, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": a}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": b}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null}, "usage": {"output_tokens": 20}}),
            json!({"type": "message_stop"}),
        ],
        Provider::OpenAi => vec![
            json!({"type": "response.created", "response": {}}),
            json!({"type": "response.output_text.delta", "delta": a}),
            json!({"type": "response.output_text.delta", "delta": b}),
            json!({"type": "response.completed", "response": {"status": "completed", "output": [{"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": format!("{a}{b}")}]}],
                "usage": {"input_tokens": 12, "output_tokens": 20, "input_tokens_details": {"cached_tokens": 4}}}}),
        ],
        _ => vec![
            json!({"choices": [{"index": 0, "delta": {"role": "assistant", "content": a}}]}),
            json!({"choices": [{"index": 0, "delta": {"role": "assistant", "content": b}, "finish_reason": "stop"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 12, "completion_tokens": 20, "cost": 0.0125}}),
        ],
    }
}

/// Os eventos de uma resposta que pede a ferramenta, com os argumentos em pedaços.
fn call_events(p: Provider) -> Vec<Value> {
    match p {
        Provider::Anthropic => vec![
            json!({"type": "message_start", "message": {"id": "m", "type": "message", "role": "assistant", "model": "modelo", "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 12, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "assinatura-secreta"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "c1", "name": "ler_biblioteca", "input": {}}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{\"a\""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": ":1}"}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use", "stop_sequence": null}, "usage": {"output_tokens": 20}}),
            json!({"type": "message_stop"}),
        ],
        Provider::OpenAi => vec![json!({"type": "response.completed", "response": {"status": "completed", "usage": {"input_tokens": 12, "output_tokens": 20}, "output": [
            {"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "assinatura-secreta"},
            {"type": "function_call", "id": "fc_1", "call_id": "c1", "name": "ler_biblioteca", "arguments": "{\"a\":1}"},
        ]}})],
        _ => vec![
            json!({"choices": [{"delta": {"role": "assistant", "tool_calls": [{"index": 0, "id": "c1", "type": "function", "extra_content": signature(), "function": {"name": "ler_biblioteca", "arguments": "{\"a\""}}]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": ":1}"}}]}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 12, "completion_tokens": 20}}),
        ],
    }
}

#[test]
fn texto_aos_poucos_nos_tres_formatos() {
    for p in FORMATS {
        let s = serve(move |_| Say::Stream(text_events(p, "São ", "59."), Tail::Close));
        let (r, seen) = say(p, &s, &hi());
        let r = r.unwrap_or_else(|e| panic!("{p:?}: {e}"));
        assert_eq!((r.text.as_str(), seen.as_str(), r.end), ("São 59.", "São 59.", End::Done), "{p:?}");
        assert_eq!((r.tokens.input + r.tokens.cache_read, r.tokens.output), (12, 20), "{p:?}");
        assert_eq!(r.cost, (p == Provider::Gemini).then_some(0.0125));
        let g = s.got.recv().unwrap();
        assert!(g.head.contains(KEY), "{p:?}: a chave foi ao endereço dela");
        let want = match p {
            Provider::Anthropic => "/v1/messages",
            Provider::OpenAi => "/responses",
            _ => "/chat/completions",
        };
        assert_eq!(g.path, want);
    }
}

/// A segunda rodada devolve a chamada **com o que veio junto dela**. O servidor recusa com 400 se a
/// assinatura sumir, como o Gemini faz.
#[test]
fn a_assinatura_da_chamada_volta_intacta() {
    for p in FORMATS {
        let mut first = true;
        let s = serve(move |g| {
            if std::mem::take(&mut first) {
                return Say::Stream(call_events(p), Tail::Close);
            }
            if !g.body.to_string().contains("assinatura-secreta") {
                return Say::Json(400, json!({"error": {"message": "missing a thought_signature"}}));
            }
            Say::Stream(text_events(p, "São ", "59."), Tail::Close)
        });
        let mut a = hi();
        let r = say(p, &s, &a).0.unwrap_or_else(|e| panic!("{p:?}: {e}"));
        assert_eq!(r.end, End::Tools, "{p:?}");
        assert_eq!(r.calls, [Call { id: "c1".into(), name: "ler_biblioteca".into(), input: Ok(json!({"a": 1})) }], "{p:?}");
        a.items.push(Item::Reply(r.clone()));
        a.items.push(Item::Result { id: "c1".into(), text: "59".into(), failed: false });
        let last = say(p, &s, &a).0.unwrap_or_else(|e| panic!("{p:?}: {e}"));
        assert_eq!(last.text, "São 59.");
        // Outro modelo lê o texto e as chamadas, mas não o que era só do primeiro.
        a.model = "outro".into();
        let other = serve(move |_| Say::Stream(text_events(p, "a", "b"), Tail::Close));
        say(p, &other, &a).0.unwrap();
        let body = other.got.recv().unwrap().body.to_string();
        assert!(!body.contains("assinatura-secreta") && body.contains("ler_biblioteca") && body.contains("59"), "{p:?}: {body}");
        // Guardada e lida de volta, é a mesma resposta.
        assert_eq!(serde_json::from_str::<Reply>(&serde_json::to_string(&r).unwrap()).unwrap(), r);
    }
}

#[test]
fn a_openai_nao_guarda_a_conversa() {
    let s = serve(|_| Say::Stream(text_events(Provider::OpenAi, "a", "b"), Tail::Close));
    say(Provider::OpenAi, &s, &hi()).0.unwrap();
    assert_eq!(s.got.recv().unwrap().body["store"], false);
}

#[test]
fn cada_erro_vira_a_sua_frase() {
    for p in FORMATS {
        for (code, want) in [(401, Fault::KeyRefused), (404, Fault::NoModel), (403, Fault::NoAccess("motivo".into()))] {
            let s = serve(move |_| Say::Json(code, json!({"type": "error", "error": {"type": "x", "message": "motivo"}})));
            assert_eq!(say(p, &s, &hi()).0.err(), Some(want), "{p:?} {code}");
        }
        // Erro que repete a chave: ela não chega à tela.
        let s = serve(|_| Say::Json(400, json!({"type": "error", "error": {"type": "invalid_request_error", "message": format!("Bad key {KEY} here")}})));
        let e = say(p, &s, &hi()).0.unwrap_err();
        assert!(!format!("{e} {e:?}").contains(KEY), "{p:?}: {e:?}");
        assert!(e.to_string().contains("400"), "{p:?}: {e}");
    }
    // O Gemini recusa a chave com 400, dentro de uma lista.
    let s = serve(|_| Say::Json(400, json!([{"error": {"code": 400, "message": "API key not valid. Please pass a valid API key."}}])));
    assert_eq!(say(Provider::Gemini, &s, &hi()).0.err(), Some(Fault::KeyRefused));
}

#[test]
fn ninguem_ouvindo() {
    // Porta que acabou de ser solta.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let l = Link::fake(Provider::Ollama, format!("http://127.0.0.1:{port}"), "");
    assert_eq!(run(models(&l)).err(), Some(Fault::Offline { local: true }));
}

/// Cortada no meio: nenhuma chamada sai dela, nem a que já parecia inteira.
#[test]
fn resposta_cortada_nao_roda_ferramenta() {
    for p in FORMATS {
        let mut ev = call_events(p);
        match p {
            Provider::Anthropic => ev.truncate(ev.len() - 2),
            Provider::OpenAi => ev = vec![json!({"type": "response.output_text.delta", "delta": "São"})],
            _ => {
                ev.truncate(2);
                ev[1]["choices"][0].as_object_mut().unwrap().remove("finish_reason");
            }
        }
        let s = serve(move |_| Say::Stream(ev.clone(), Tail::Close));
        assert_eq!(say(p, &s, &hi()).0.err(), Some(Fault::Cut), "{p:?}");
    }
}

#[test]
fn a_chave_e_a_conversa_nao_seguem_redirecionamento() {
    for p in FORMATS {
        let trap = serve(|_| Say::Json(200, json!({})));
        let to = trap.url.clone();
        let s = serve(move |_| Say::Redirect(format!("{to}/x")));
        let r = say(p, &s, &hi()).0;
        assert!(r.is_err(), "{p:?}");
        assert!(trap.got.recv_timeout(Duration::from_millis(150)).is_err(), "{p:?}: o outro endereço recebeu o pedido");
    }
}

/// Serviço que manda as chamadas todas com o número 0, sem `id` ou com o argumento já em objeto.
#[test]
fn chamadas_em_formatos_tortos() {
    let ev = vec![
        json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "a", "function": {"name": "um", "arguments": "{}"}}]}}]}),
        json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "b", "function": {"name": "dois", "arguments": {"x": 1}}}]}, "finish_reason": "stop"}]}),
    ];
    let s = serve(move |_| Say::Stream(ev.clone(), Tail::Close));
    let r = say(Provider::Other, &s, &hi()).0.unwrap();
    assert_eq!(r.end, End::Tools);
    let got: Vec<_> = r.calls.iter().map(|c| (c.id.as_str(), c.name.as_str(), c.input.clone().unwrap())).collect();
    assert_eq!(got, [("a", "um", json!({})), ("b", "dois", json!({"x": 1}))]);

    let ev = vec![json!({"choices": [{"delta": {"tool_calls": [{"function": {"name": "um", "arguments": "{\"x\":"}}]}, "finish_reason": "tool_calls"}]})];
    let s = serve(move |_| Say::Stream(ev.clone(), Tail::Close));
    let r = say(Provider::Other, &s, &hi()).0.unwrap();
    assert_eq!((r.calls[0].id.as_str(), r.calls[0].input.is_err()), ("chamada_0", true));
}

#[test]
fn as_listas_de_modelos() {
    let s = serve(|_| Say::Json(200, json!({"data": [{"type": "model", "id": "claude-opus-5-6", "display_name": "Claude Opus 5.6", "created_at": "2026-12-01T00:00:00Z", "lifecycle": "active"}], "has_more": false, "first_id": null, "last_id": null})));
    let m = run(models(&link(Provider::Anthropic, &s))).unwrap();
    assert_eq!((m[0].id.as_str(), m[0].name.as_deref()), ("claude-opus-5-6", Some("Claude Opus 5.6")));

    let s = serve(|_| Say::Json(200, json!({"data": [{"id": "gpt-velho", "created": 1}, {"id": "text-embedding-3", "created": 9}, {"id": "gpt-novo", "created": 5}]})));
    let m: Vec<_> = run(models(&link(Provider::OpenAi, &s))).unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(m, ["gpt-novo", "gpt-velho"]);

    let s = serve(|_| Say::Json(200, json!({"data": [{"id": "models/gemini-4-pro"}]})));
    assert_eq!(run(models(&link(Provider::Gemini, &s))).unwrap()[0].id, "gemini-4-pro");

    let s = serve(|_| Say::Json(200, json!({"mensagem": "outra coisa"})));
    assert_eq!(run(models(&link(Provider::Other, &s))).err(), Some(Fault::BadReply));
}

fn ledger(name: &str) -> (Ledger, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("tethys-agente-falso-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    (Ledger::open(&d), d)
}

#[test]
fn testar_prova_a_consulta() {
    for p in FORMATS {
        let mut first = true;
        let s = serve(move |g| {
            if std::mem::take(&mut first) {
                return Say::Stream(call_events(p), Tail::Close);
            }
            assert!(g.body.to_string().contains("resonators"));
            Say::Stream(text_events(p, "A biblioteca tem ", "59 Resonators."), Tail::Close)
        });
        let (l, d) = ledger(&format!("prova-{}", p.slug()));
        let r = run(probe::run(&link(p, &s), "modelo", 59, &l, None, &Stop::default())).unwrap();
        assert!(r.consults, "{p:?}");
        assert_eq!(r.reply, "A biblioteca tem 59 Resonators.");
        assert_eq!((r.tokens.total(), l.spent(p).tokens.total()), (64, 64), "{p:?}");
        assert_eq!(r.usd.is_some(), p == Provider::Anthropic);
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn modelo_que_nao_consulta_e_reprovado() {
    let s = serve(|_| Say::Stream(text_events(Provider::Ollama, "Tem ", "59."), Tail::Close));
    let (l, d) = ledger("ignora");
    let r = run(probe::run(&link(Provider::Ollama, &s), "modelo", 59, &l, None, &Stop::default())).unwrap();
    // Acertou o número no chute: ainda assim não consultou.
    assert!(!r.consults);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn no_limite_o_pedido_nao_sai() {
    let s = serve(|_| Say::Stream(text_events(Provider::OpenAi, "a", "b"), Tail::Close));
    let (l, d) = ledger("limite");
    let go = || run(l.turn(&link(Provider::OpenAi, &s), &hi(), Some(32.0), &Stop::default(), &mut |_| {}));
    assert!(go().is_ok(), "abaixo do limite, sai");
    assert_eq!(l.spent(Provider::OpenAi).tokens.total(), 32);
    assert_eq!(go().err(), Some(Fault::Limit));
    assert!(s.got.recv().is_ok());
    assert!(s.got.recv_timeout(Duration::from_millis(100)).is_err(), "só um pedido saiu");
    let _ = std::fs::remove_dir_all(d);
}

/// "Parar" antes de o provedor dizer quanto usou: o mês soma uma estimativa, marcada.
#[test]
fn parar_no_meio_tambem_conta() {
    for p in FORMATS {
        let mut ev = text_events(p, "Uma resposta que ", "ainda vinha.");
        ev.truncate(if p == Provider::Gemini { 1 } else { 3 });
        let s = serve(move |_| Say::Stream(ev.clone(), Tail::Hang));
        let (l, d) = ledger(&format!("parar-{}", p.slug()));
        let stop = Stop::default();
        let (st, mut seen) = (stop.clone(), String::new());
        let r = run(l.turn(&link(p, &s), &hi(), None, &stop, &mut |t| {
            seen.push_str(t);
            st.stop();
        }));
        assert_eq!(r.err(), Some(Fault::Stopped), "{p:?}");
        assert!(seen.starts_with("Uma resposta"), "o que chegou fica: {seen}");
        let sp = l.spent(p);
        assert!(sp.about && sp.tokens.output >= 4 && sp.tokens.input > 0, "{p:?}: {sp:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}
