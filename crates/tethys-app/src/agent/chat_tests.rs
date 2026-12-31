use super::super::tools::tests::Bench;
use super::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver};
use std::sync::OnceLock;

/// O endereço do provedor falso vem no campo "endereço" das escolhas, como o de um "Outro compatível".
fn fake_link(_: Provider, address: &str) -> Result<Link, Fault> {
    Link::new(Provider::Other, address, None)
}

fn says(text: &str) -> Vec<Value> {
    vec![json!({"choices": [{"delta": {"role": "assistant", "content": text}, "finish_reason": "stop"}]})]
}

fn calls(list: &[(&str, &str, &str)]) -> Vec<Value> {
    let c: Vec<_> = list.iter().enumerate().map(|(i, (id, name, args))| json!({"index": i, "id": id, "function": {"name": name, "arguments": args}})).collect();
    vec![json!({"choices": [{"delta": {"role": "assistant", "tool_calls": c}, "finish_reason": "tool_calls"}]})]
}

/// Sobe um provedor que responde cada pedido com o próximo da lista (o último se repete) e, se `hang`,
/// deixa a resposta sem fim.
fn provider(script: Vec<Vec<Value>>, hang: bool) -> (String, Receiver<Value>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let (tx, got) = channel();
    std::thread::spawn(move || {
        for (i, s) in l.incoming().enumerate() {
            let Ok(mut s) = s else { return };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut n, mut line) = (0, String::new());
            while r.read_line(&mut line).unwrap_or(0) > 2 {
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    n = v.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; n];
            let _ = r.read_exact(&mut body);
            if tx.send(serde_json::from_slice(&body).unwrap_or_default()).is_err() {
                return;
            }
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n");
            for e in &script[i.min(script.len() - 1)] {
                let mut e = e.clone();
                if hang {
                    e["choices"][0].as_object_mut().unwrap().remove("finish_reason");
                }
                let _ = write!(s, "data: {e}\n\n");
            }
            let _ = s.flush();
            if hang {
                std::thread::sleep(Duration::from_secs(20));
            }
        }
    });
    (url, got)
}

struct Talk {
    b: Bench,
    chat: Chat,
    ag: Agent,
    actions: Vec<Action>,
}

impl Talk {
    fn new(name: &str, address: &str) -> Talk {
        let b = Bench::new(name);
        let mut prefs = super::super::Prefs { provider: Provider::Other, ..Default::default() };
        prefs.pick(Provider::Other, Picked { id: "m".into(), name: "M".into() });
        let s = prefs.of(Provider::Other);
        (s.address, s.proven) = (address.into(), true);
        let ag = Agent::new(&b.dir, prefs);
        let mut chat = Chat::open(&b.dir);
        chat.connect = fake_link;
        Talk { b, chat, ag, actions: vec![] }
    }

    fn step(&mut self) {
        self.chat.step(&mut self.b.world(), &self.ag, &mut self.actions);
    }

    /// Faz o pedido e espera a conversa parar.
    fn order(&mut self, o: Order) {
        self.chat.order(o);
        self.until(|c| !c.busy());
    }

    fn until(&mut self, ok: impl Fn(&Chat) -> bool) {
        let t0 = std::time::Instant::now();
        self.step();
        while !ok(&self.chat) {
            assert!(t0.elapsed() < Duration::from_secs(15), "não terminou: {:?}", self.chat.entries);
            std::thread::sleep(Duration::from_millis(3));
            self.step();
        }
    }

    fn say(&mut self, t: &str) {
        self.order(Order::Say { text: t.into(), about: None });
    }
}

fn last(c: &Chat) -> &Entry {
    c.entries.last().unwrap()
}

/// Um endereço que ninguém atende.
fn nobody() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| format!("http://{}/v1", TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()))
}

#[test]
fn consulta_responde_e_a_conversa_so_cresce() {
    let (url, got) = provider(vec![calls(&[("a", "resonator", r#"{"nome":"Alfa"}"#), ("b", "resonator", r#"{"nome":"Zeta"}"#)]), says("Alfa usa espada."), says("De nada.")], false);
    let mut t = Talk::new("laco", &url);
    t.say("Quem é Alfa?");
    assert!(matches!(last(&t.chat), Entry::Reply(r) if r.text == "Alfa usa espada."), "{:?}", t.chat.entries);
    assert_eq!(t.chat.pointing(), Some(Place::Library));
    t.say("Obrigado");
    let bodies: Vec<Value> = got.try_iter().collect();
    assert_eq!(bodies.len(), 3);
    let msgs = |i: usize| bodies[i]["messages"].as_array().unwrap().clone();
    // Cada pedido começa exatamente com o anterior: é o que mantém o cache e o raciocínio válidos.
    for i in 1..3 {
        assert_eq!(msgs(i)[..msgs(i - 1).len()], msgs(i - 1)[..], "pedido {i}");
        assert_eq!(bodies[i]["tools"], bodies[0]["tools"]);
    }
    let sent = bodies[1].to_string();
    assert!(sent.contains("Espada") && sent.contains("Zeta"), "o resultado e o erro voltam: {sent}");
}

#[test]
fn para_de_consultar_no_limite() {
    let (url, got) = provider(vec![calls(&[("a", "colecao", "{}")])], false);
    let mut t = Talk::new("limite", &url);
    t.say("Quem eu tenho?");
    let runs = t.chat.entries.iter().filter(|e| matches!(e, Entry::Result { .. })).count();
    assert_eq!(runs, LOOKUPS);
    assert!(matches!(last(&t.chat), Entry::Cut { why, .. } if why.contains("consulta 10")));
    assert_eq!(got.try_iter().count(), LOOKUPS + 1);
}

#[test]
fn parar_guarda_o_que_chegou_e_da_para_continuar() {
    let (url, _got) = provider(vec![says("Uma frase que")], true);
    let mut t = Talk::new("parar", &url);
    t.chat.order(Order::Say { text: "Oi".into(), about: Some("Convene".into()) });
    t.until(|c| !c.arriving().is_empty());
    // Pedir outra coisa no meio não faz nada.
    t.chat.order(Order::Say { text: "Outra".into(), about: None });
    t.chat.order(Order::Stop);
    t.until(|c| !c.busy());
    assert_eq!(t.chat.entries.len(), 2);
    assert!(matches!(last(&t.chat), Entry::Cut { text, why } if text == "Uma frase que" && why == "Você parou."));
    let v = items(&t.chat.entries);
    assert!(matches!(&v[..], [Item::User(u)] if u.contains("[Estou vendo: Convene]") && u.contains("Uma frase que")), "{v:?}");
}

#[test]
fn todo_pedido_de_ferramenta_tem_resultado() {
    let (url, _got) = provider(vec![calls(&[("a", "colecao", "{}"), ("b", "pity", "{}")])], false);
    let mut t = Talk::new("orfao", &url);
    t.chat.order(Order::Say { text: "Oi".into(), about: None });
    t.until(|c| matches!(c.work, Some(Work::Tools(_))));
    t.chat.order(Order::Stop);
    t.until(|c| !c.busy());
    let ids: Vec<_> = items(&t.chat.entries).into_iter().filter_map(|i| if let Item::Result { id, failed, .. } = i { Some((id, failed)) } else { None }).collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(ids.iter().any(|x| x.1), "o que não rodou volta como falha");
}

#[test]
fn erro_vira_frase_e_tentar_de_novo_nao_repete_a_pergunta() {
    let mut t = Talk::new("erro", nobody());
    t.say("Oi");
    assert_eq!(t.chat.fault, Some(Fault::Offline { local: true }));
    let (url, got) = provider(vec![says("Voltei.")], false);
    t.ag.prefs.of(Provider::Other).address = url;
    t.order(Order::Retry);
    assert!(t.chat.fault.is_none() && matches!(last(&t.chat), Entry::Reply(r) if r.text == "Voltei."));
    assert_eq!(t.chat.entries.iter().filter(|e| matches!(e, Entry::You { .. })).count(), 1);
    assert_eq!(got.recv().unwrap()["messages"].as_array().unwrap().len(), 2, "a instrução e uma mensagem só");
}

#[test]
fn a_conversa_volta_depois_de_fechar_e_some_ao_apagar() {
    let (url, _got) = provider(vec![calls(&[("a", "favoritar", r#"{"nome":"Alfa","favorito":true}"#)]), says("Pronto.")], false);
    let mut t = Talk::new("guardar", &url);
    assert!(!t.b.dir.join(FILE).exists(), "só abrir não cria arquivo");
    t.say("Favorita a Alfa");
    assert!(t.b.favorites.contains(&1));
    let at = t.chat.entries.iter().position(|e| matches!(e, Entry::Result { out: Out::Change(_), .. })).unwrap();
    t.order(Order::Undo { at, force: false });
    assert!(t.b.favorites.is_empty());
    assert!(matches!(last(&t.chat), Entry::Event(e) if e.contains("desfez")));
    let was = t.chat.entries.clone();
    t.chat = Chat::open(&t.b.dir);
    assert_eq!(t.chat.entries, was);
    // Desfeita continua desfeita: a segunda vez não faz nada.
    t.b.favorites.insert(1);
    t.order(Order::Undo { at, force: false });
    assert!(t.b.favorites.contains(&1));
    t.order(Order::Erase { sure: false });
    assert!(t.chat.erasing && !t.chat.entries.is_empty());
    t.order(Order::Erase { sure: true });
    assert!(t.chat.entries.is_empty() && !t.b.dir.join(FILE).exists());
}

#[test]
fn outra_versao_do_app_larga_o_raciocinio_antigo() {
    let (url, _got) = provider(vec![says("Oi.")], false);
    let mut t = Talk::new("versao", &url);
    t.say("Oi");
    let Entry::Reply(was) = last(&t.chat).clone() else { panic!() };
    t.chat.db.as_ref().unwrap().execute("UPDATE meta SET value = 'outra'", []).unwrap();
    let mut old = was.clone();
    old.forget_raw();
    for _ in 0..2 {
        t.chat = Chat::open(&t.b.dir);
        assert_eq!(last(&t.chat), &Entry::Reply(old.clone()));
        assert_ne!(old, was);
    }
}

#[test]
fn as_perguntas_prontas_nao_usam_provedor() {
    let mut t = Talk::new("prontas", nobody());
    t.ag.prefs = Default::default();
    for (i, q) in QUICK.iter().enumerate() {
        t.order(Order::Quick(i));
        assert!(matches!(last(&t.chat), Entry::Result { call: None, out: Out::Piece(_) }), "{}: {:?}", q.0, last(&t.chat));
    }
    // Sem ninguém testado, escrever não manda nada.
    let n = t.chat.entries.len();
    t.say("Oi");
    assert_eq!(t.chat.entries.len(), n);
}

#[test]
fn uid_e_link_nunca_saem() {
    let uids = ["1234567890".to_owned()];
    assert_eq!(clean("meu uid é 123456789, ok", &[]), "meu uid é [UID], ok");
    assert_eq!(clean("conta 1234567890 aqui", &uids), "conta [UID] aqui");
    assert_eq!(clean("veja https://x.y/r?player_id=1&record_id=ab agora", &[]), "veja [link de convocações] agora");
    // Número de dano não é UID.
    assert_eq!(clean("1264000 de dano, 12345678 e 1234567890", &[]), "1264000 de dano, 12345678 e 1234567890");
    let (url, got) = provider(vec![says("Ok.")], false);
    let mut t = Talk::new("uid", &url);
    t.say("sou 987654321 https://aki-gm-resources.x/i.html#/record?player_id=987654321");
    let sent = got.recv().unwrap().to_string();
    assert!(!sent.contains("987654321") && !sent.contains("aki-gm"), "{sent}");
}
