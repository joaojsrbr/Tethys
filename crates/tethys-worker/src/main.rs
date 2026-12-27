//! Web Worker da versão web: recebe um [`ToWorker`], faz a rede e devolve [`FromWorker`]s em JSON.
//! Os bancos ficam na página: daqui só sai o que as fontes e a API devolveram.
//!
//! **Rodadas com cache.** As fontes são código síncrono (o mesmo do desktop), e no navegador não
//! dá para esperar a rede de forma síncrona *em paralelo*. Então cada tarefa roda em rodadas: o
//! [`CacheHttp`] responde o que já tem e anota o que falta; a rodada termina, tudo o que faltou é
//! baixado em paralelo com `fetch`, e a tarefa roda de novo, até não faltar nada (umas 4 rodadas:
//! listas → fichas → complementos). Refazer o processamento é barato perto da espera da rede.
//!
//! No desktop este binário não faz nada (existe só para o workspace compilar inteiro).

#[cfg(target_arch = "wasm32")]
mod web {
    use anyhow::{anyhow, Result};
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tethys_sync::convene::{fetch_history, parse_history_url, ConveneEvent};
    use tethys_sync::http::Http;
    use tethys_sync::web_proto::{FromWorker, ToWorker};
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{DedicatedWorkerGlobalScope, MessageEvent, RequestInit, Response};

    /// Pedidos ao mesmo tempo.
    const LANES: usize = 12;
    /// Limite de rodadas (as dependências entre pedidos têm uns 4 níveis).
    const MAX_ROUNDS: usize = 12;

    #[derive(Clone)]
    struct Req {
        method: &'static str,
        url: String,
        headers: Vec<(String, String)>,
        body: Option<Vec<u8>>,
    }

    impl Req {
        fn key(&self) -> String {
            let body = self.body.as_deref().map(String::from_utf8_lossy).unwrap_or_default();
            format!("{} {} {body}", self.method, self.url)
        }
    }

    /// Responde do cache; o que não tem vira "pendente" e entra na lista da próxima leva.
    #[derive(Default)]
    struct CacheHttp {
        done: Mutex<HashMap<String, std::result::Result<Vec<u8>, String>>>,
        missing: Mutex<Vec<Req>>,
    }

    impl CacheHttp {
        fn ask(&self, req: Req) -> Result<Vec<u8>> {
            let key = req.key();
            if let Some(r) = self.done.lock().unwrap().get(&key) {
                return r.clone().map_err(|e| anyhow!(e));
            }
            let mut m = self.missing.lock().unwrap();
            if !m.iter().any(|r| r.key() == key) {
                m.push(req);
            }
            Err(anyhow!("pendente"))
        }
    }

    impl Http for CacheHttp {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
            self.ask(Req { method: "GET", url: url.into(), headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), body: None })
        }

        fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>> {
            let headers = vec![("Content-Type".into(), "application/json".into()), ("Accept".into(), "application/json".into())];
            self.ask(Req { method: "POST", url: url.into(), headers, body: Some(body.to_vec()) })
        }
    }

    fn scope() -> DedicatedWorkerGlobalScope {
        js_sys::global().unchecked_into()
    }

    fn js(e: JsValue) -> String {
        e.as_string().or_else(|| e.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message()))).unwrap_or_else(|| format!("{e:?}"))
    }

    /// O servidor dos guias da Kuro não aceita pedidos de outro site. O build da página publica
    /// uma cópia (`guides/`, feita por `scripts/web-guides.js`) e os pedidos vão para ela.
    fn mirror(url: &str) -> Option<String> {
        let path = url.strip_prefix(tethys_sync::kuro_guides::BASE_URL)?;
        if path == "/role/avatar/list" {
            return Some("./guides/roles.json".into());
        }
        if let Some(g) = path.strip_prefix("/introduction/info?id=") {
            let g: u32 = g.parse().ok()?;
            return Some(format!("./guides/info-{g}.json"));
        }
        let id: u32 = path.strip_prefix("/introduction/list?roleGbId=")?.parse().ok()?;
        Some(format!("./guides/intro-{id}.json"))
    }

    async fn fetch(req: &Req) -> std::result::Result<Vec<u8>, String> {
        let init = RequestInit::new();
        init.set_method(req.method);
        let headers = web_sys::Headers::new().map_err(js)?;
        let mirrored = mirror(&req.url);
        for (k, v) in &req.headers {
            if mirrored.is_none() {
                headers.set(k, v).map_err(js)?;
            }
        }
        init.set_headers(&headers);
        if let Some(b) = &req.body {
            init.set_body(&js_sys::Uint8Array::from(b.as_slice()));
        }
        let resp: Response = JsFuture::from(scope().fetch_with_str_and_init(mirrored.as_deref().unwrap_or(&req.url), &init)).await.map_err(js)?.unchecked_into();
        if !resp.ok() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let buf = JsFuture::from(resp.array_buffer().map_err(js)?).await.map_err(js)?;
        Ok(js_sys::Uint8Array::new(&buf).to_vec())
    }

    /// Nome da fonte para o progresso, pelo endereço.
    fn source_of(url: &str) -> &'static str {
        if url.contains("encore.moe") {
            "Encore API"
        } else if url.contains("nanoka") {
            "Nanoka"
        } else if url.contains("guide-server") || url.contains("/guides/") {
            "Guias oficiais (Kuro)"
        } else if url.contains("WutheringWaves_Data") {
            "Tabelas do jogo (sistema de ecos)"
        } else if url.contains("docs.google.com/spreadsheets") {
            "DPR Calc Results (planilha da comunidade)"
        } else {
            "fontes de dados"
        }
    }

    /// Baixa a leva pendente, `LANES` de cada vez; `on_done(req)` a cada resposta.
    async fn fetch_missing(http: &CacheHttp, on_done: &dyn Fn(&Req)) {
        let queue = Mutex::new(std::mem::take(&mut *http.missing.lock().unwrap()));
        let lane = || async {
            loop {
                let Some(req) = queue.lock().unwrap().pop() else { break };
                let mut r = fetch(&req).await;
                if r.is_err() {
                    r = fetch(&req).await;
                }
                http.done.lock().unwrap().insert(req.key(), r);
                on_done(&req);
            }
        };
        futures_util::future::join_all((0..LANES).map(|_| lane())).await;
    }

    /// Roda `job` em rodadas até ele não pedir nada que falte.
    async fn rounds<T>(http: &CacheHttp, job: impl Fn(&CacheHttp) -> Result<T>, on_done: &dyn Fn(&Req)) -> Result<T> {
        for _ in 0..MAX_ROUNDS {
            let r = job(http);
            if http.missing.lock().unwrap().is_empty() {
                return r;
            }
            fetch_missing(http, on_done).await;
        }
        Err(anyhow!("as fontes não terminaram de responder"))
    }

    fn post(m: &FromWorker) {
        if let Ok(s) = serde_json::to_string(m) {
            let _ = scope().post_message(&JsValue::from_str(&s));
        }
    }

    async fn handle(msg: ToWorker) {
        let http = CacheHttp::default();
        let out = match msg {
            ToWorker::Sync { langs, sources } => {
                let sources = tethys_sync::default_sources(sources);
                let none = |_: &str, _: &[u8]| Ok(());
                let quiet = |_| {};
                let on_done = |req: &Req| {
                    let files = http.done.lock().unwrap().len();
                    post(&FromWorker::Fetching { source: source_of(&req.url).into(), files });
                };
                rounds(&http, |h| tethys_sync::collect(&langs, &sources, h, &none, &quiet), &on_done).await.map(|c| FromWorker::Collected(Box::new(c)))
            }
            ToWorker::Convene { url, stored } => match parse_history_url(&url) {
                Ok(cred) => {
                    // Progresso só da última rodada (as anteriores param em "pendente").
                    let quiet = |_: ConveneEvent| {};
                    let on_done = |req: &Req| {
                        if req.method == "POST" {
                            let n = http.done.lock().unwrap().keys().filter(|k| k.starts_with("POST")).count();
                            post(&FromWorker::ConvenePool { done: n, total: n.max(1), name: String::new(), records: 0 });
                        } else {
                            post(&FromWorker::ConveneCatalog);
                        }
                    };
                    rounds(&http, |h| fetch_history(h, &cred, &stored, &quiet), &on_done).await.map(|f| FromWorker::Convene(Box::new(f)))
                }
                Err(e) => Err(e),
            },
        };
        post(&out.unwrap_or_else(|e| FromWorker::Error(format!("{e:#}"))));
    }

    pub fn run() {
        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            let Some(txt) = e.data().as_string() else { return };
            match serde_json::from_str::<ToWorker>(&txt) {
                Ok(msg) => wasm_bindgen_futures::spawn_local(handle(msg)),
                Err(e) => post(&FromWorker::Error(format!("mensagem inválida: {e}"))),
            }
        });
        scope().set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        on_message.forget();
        post(&FromWorker::Ready);
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    web::run();
}
