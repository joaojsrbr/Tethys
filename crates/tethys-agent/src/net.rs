//! O que os clientes de HTTP têm em comum: endereço conferido, erros, leitura aos poucos e a lista
//! de modelos no formato comum.

use crate::{Fault, Link, Model, Provider};
use reqwest::{redirect, Client, RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;
use std::time::Duration;

/// Sem nenhum byte por tanto tempo, desiste. Folgado: um modelo que raciocina, ou um local que
/// ainda está carregando, fica minutos em silêncio.
const SILENCE: Duration = Duration::from_secs(300);
/// Um evento maior que isto não é resposta de conversa.
const MAX_EVENT: usize = 16 * 1024 * 1024;

/// O endereço digitado, sem a barra do fim. Sem o começo, vale `http://` neste computador e
/// `https://` fora dele. Fora deste computador, só com `https`: a chave e a
/// conversa vão nele.
pub fn check_address(typed: &str) -> Result<String, Fault> {
    let t = typed.trim().trim_end_matches('/');
    if t.is_empty() {
        return Err(Fault::BadAddress("Falta o endereço."));
    }
    let whole = match t.contains("://") {
        true => t.to_owned(),
        false if Url::parse(&format!("http://{t}")).is_ok_and(|u| is_local(&u)) => format!("http://{t}"),
        false => format!("https://{t}"),
    };
    let t = whole.as_str();
    let bad = Fault::BadAddress("Endereço inválido. Ele começa com https:// e costuma terminar em /v1.");
    let Ok(url) = Url::parse(t) else { return Err(bad) };
    if url.host_str().is_none_or(|h| !h.contains(['.', ':']) && !is_local(&url)) || url.query().is_some() || url.fragment().is_some() {
        return Err(bad);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Fault::BadAddress("Não ponha usuário nem senha no endereço. A chave tem o campo dela."));
    }
    match url.scheme() {
        "https" => Ok(t.to_owned()),
        "http" if is_local(&url) => Ok(t.to_owned()),
        "http" => Err(Fault::BadAddress("Fora deste computador, o endereço precisa de https://. Sem ele, a chave iria aberta pela rede.")),
        _ => Err(bad),
    }
}

/// O endereço é deste computador? Só os três nomes certos: `localhost.exemplo.com` não é.
fn is_local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

fn local(link: &Link) -> bool {
    Url::parse(&link.address).is_ok_and(|u| is_local(&u))
}

/// Pedido ao endereço do provedor, com a chave dele.
pub fn request(link: &Link, post: bool, path: &str) -> Result<RequestBuilder, Fault> {
    let mut b = Client::builder().redirect(redirect::Policy::none()).connect_timeout(Duration::from_secs(10)).read_timeout(SILENCE).user_agent("TETHYS");
    // Um proxy do sistema não leva a lugar nenhum quando o destino é este computador.
    if local(link) {
        b = b.no_proxy();
    }
    let c = b.build().map_err(|_| Fault::BadReply)?;
    let url = format!("{}/{path}", link.address);
    let r = if post { c.post(url) } else { c.get(url) };
    Ok(match &link.key {
        Some(k) => r.bearer_auth(k.expose()),
        None => r,
    })
}

/// Manda e confere a situação da resposta.
pub async fn send(link: &Link, r: RequestBuilder) -> Result<Response, Fault> {
    let res = r.send().await.map_err(|e| broken(link, &e))?;
    let status = res.status();
    if status.is_success() {
        return Ok(res);
    }
    if status.is_redirection() {
        return Err(Fault::Moved);
    }
    // Só o começo: a página de erro de um servidor qualquer pode ser enorme.
    let mut body = vec![];
    let mut res = res;
    while let Ok(Some(c)) = res.chunk().await {
        body.extend_from_slice(&c);
        if body.len() > 64 * 1024 {
            break;
        }
    }
    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
    Err(refused(link, status, &message_of(&v)))
}

/// A frase do erro, nos formatos que existem: `{"error":{"message"}}`, `{"error":"…"}`, `{"message"}` e
/// uma lista com um deles dentro (o Gemini).
pub fn message_of(v: &Value) -> String {
    let v = v.get(0).unwrap_or(v);
    let e = &v["error"];
    [&e["message"], e, &v["message"]].into_iter().find_map(Value::as_str).unwrap_or_default().to_owned()
}

pub fn refused(link: &Link, status: StatusCode, why: &str) -> Fault {
    let why = clean(link, why);
    match status.as_u16() {
        401 => Fault::KeyRefused,
        // O Gemini recusa a chave com 400.
        400 if why.to_ascii_lowercase().contains("api key not valid") => Fault::KeyRefused,
        402 | 403 => Fault::NoAccess(why),
        404 => Fault::NoModel,
        // A OpenAI usa 429 também para conta sem crédito.
        429 if why.contains("quota") || why.contains("billing") => Fault::NoAccess(why),
        429 | 529 => Fault::Busy,
        c => Fault::Server(c, why),
    }
}

/// A frase do provedor, curta e sem a chave (alguns repetem parte dela no erro).
pub fn clean(link: &Link, why: &str) -> String {
    let mut s = why.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(k) = &link.key {
        s = s.replace(k.expose(), "…");
    }
    // Pedaço de chave: palavra que começa como uma e tem dígitos ou asteriscos.
    let s: Vec<&str> = s
        .split(' ')
        .map(|w| {
            let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
            let looks = ["sk-", "AIza", "gsk_", "xai-", "pplx-"].iter().any(|p| bare.starts_with(p));
            if looks { "…" } else { w }
        })
        .collect();
    let s = s.join(" ");
    match s.char_indices().nth(240) {
        Some((i, _)) => format!("{}…", s[..i].trim_end()),
        None => s,
    }
}

fn broken(link: &Link, e: &reqwest::Error) -> Fault {
    if e.is_timeout() && !e.is_connect() {
        Fault::TimedOut
    } else {
        Fault::Offline { local: local(link) }
    }
}

/// Lê os eventos (`text/event-stream`) de uma resposta, um `data:` de cada vez.
pub struct Events {
    res: Response,
    buf: Vec<u8>,
    data: String,
}

impl Events {
    pub fn new(res: Response) -> Events {
        Events { res, buf: vec![], data: String::new() }
    }

    /// O próximo evento; `None` quando a resposta acaba. Rede que cai no meio é [`Fault::Cut`].
    pub async fn next(&mut self) -> Result<Option<String>, Fault> {
        loop {
            while let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                if let Some(d) = self.line(&line) {
                    return Ok(Some(d));
                }
            }
            if self.buf.len() + self.data.len() > MAX_EVENT {
                return Err(Fault::BadReply);
            }
            match self.res.chunk().await {
                Ok(Some(c)) => self.buf.extend_from_slice(&c),
                Ok(None) => {
                    // Servidor que fecha sem a linha vazia do fim.
                    let last = std::mem::take(&mut self.buf);
                    let whole = self.line(&last);
                    return Ok(whole.or_else(|| (!self.data.is_empty()).then(|| std::mem::take(&mut self.data))));
                }
                Err(e) if e.is_timeout() => return Err(Fault::TimedOut),
                Err(_) => return Err(Fault::Cut),
            }
        }
    }

    /// Uma linha; devolve o evento quando ela é a vazia que o fecha.
    fn line(&mut self, raw: &[u8]) -> Option<String> {
        let line = String::from_utf8_lossy(raw);
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            return (!self.data.is_empty()).then(|| std::mem::take(&mut self.data));
        }
        if let Some(d) = line.strip_prefix("data:") {
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data.push_str(d.strip_prefix(' ').unwrap_or(d));
        }
        None
    }
}

/// `GET /models`, igual na OpenAI e nos compatíveis.
pub async fn models(link: &Link) -> Result<Vec<Model>, Fault> {
    let r = request(link, false, "models")?.timeout(Duration::from_secs(30));
    let v: Value = send(link, r).await?.json().await.map_err(|_| Fault::BadReply)?;
    let list = v["data"].as_array().ok_or(Fault::BadReply)?;
    let mut out: Vec<Model> = list
        .iter()
        .filter(|m| chats(link.provider, m))
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            // O Gemini devolve "models/gemini-…"; o nome curto vale nos pedidos.
            Some(Model { id: id.strip_prefix("models/").unwrap_or(id).to_owned(), name: m["name"].as_str().map(str::to_owned) })
        })
        .collect();
    // A OpenAI manda sem ordem: os mais novos primeiro. Os outros já vêm na ordem deles.
    if link.provider == Provider::OpenAi {
        let at = |id: &str| list.iter().find(|m| m["id"] == id).and_then(|m| m["created"].as_i64()).unwrap_or(0);
        out.sort_by_key(|m| std::cmp::Reverse(at(&m.id)));
    }
    Ok(out)
}

/// Serve para conversar? O provedor que diz se o modelo aceita ferramenta decide; nos outros, ficam
/// de fora os que o próprio nome diz que são de outra coisa.
fn chats(p: Provider, m: &Value) -> bool {
    if let (Provider::OpenRouter, Some(can)) = (p, m["supported_parameters"].as_array()) {
        return can.iter().any(|c| c == "tools");
    }
    const OTHER: [&str; 17] =
        ["embed", "tts", "whisper", "dall-e", "image", "moderation", "realtime", "audio", "transcribe", "sora", "babbage", "davinci", "aqa", "veo", "lyria", "instruct", "live"];
    let id = m["id"].as_str().unwrap_or_default();
    let id = id.strip_prefix("models/").unwrap_or(id).to_ascii_lowercase();
    // Num serviço qualquer (ou no Ollama) "instruct" é o modelo de conversa.
    let strict = matches!(p, Provider::OpenAi | Provider::Gemini);
    !OTHER.iter().any(|o| id.contains(o) && (strict || matches!(*o, "embed" | "whisper" | "tts" | "moderation")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Secret;

    #[test]
    fn endereco_sem_seguranca_so_neste_computador() {
        for ok in ["https://api.exemplo.com/v1", "https://api.exemplo.com/v1/", " http://localhost:1234/v1 ", "http://127.0.0.1:8080", "http://[::1]:8080/v1"] {
            assert!(check_address(ok).is_ok(), "{ok}");
        }
        assert_eq!(check_address("https://a.com/v1/").unwrap(), "https://a.com/v1");
        assert_eq!(check_address("localhost:1234/v1").unwrap(), "http://localhost:1234/v1");
        assert_eq!(check_address("api.exemplo.com/v1").unwrap(), "https://api.exemplo.com/v1");
        assert_eq!(check_address("localhost.exemplo.com").unwrap(), "https://localhost.exemplo.com");
        for bad in ["", "exemplo", "eu:senha@a.com", "http://api.exemplo.com/v1", "http://192.168.0.10:11434/v1", "http://localhost.exemplo.com", "http://127.0.0.1.exemplo.com", "https://eu:senha@a.com", "ftp://a.com", "https://a.com/v1?chave=1", "file:///c:/x"] {
            assert!(check_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn o_erro_do_provedor_nao_repete_a_chave() {
        let link = Link { provider: Provider::OpenAi, address: "https://a.com".into(), key: Secret::new("sk-falsa-0123456789") };
        let s = clean(&link, "Incorrect API key provided: sk-falsa-0123456789.\n Or sk-fal***6789, see docs");
        assert!(!s.contains("falsa") && !s.contains("6789"), "{s}");
        assert!(s.contains("see docs"));
        assert!(clean(&link, &"longo ".repeat(200)).chars().count() < 250);
    }

    #[test]
    fn a_lista_deixa_de_fora_o_que_nao_conversa() {
        let m = |id: &str| serde_json::json!({"id": id});
        assert!(chats(Provider::OpenAi, &m("gpt-6-astra")));
        assert!(!chats(Provider::OpenAi, &m("text-embedding-3-small")));
        assert!(!chats(Provider::Gemini, &m("models/gemini-embedding-001")));
        assert!(chats(Provider::Ollama, &m("qwen3:8b-instruct")));
        let or = |t: &[&str]| serde_json::json!({"id": "a/b", "supported_parameters": t});
        assert!(chats(Provider::OpenRouter, &or(&["tools", "temperature"])));
        assert!(!chats(Provider::OpenRouter, &or(&["temperature"])));
    }
}
