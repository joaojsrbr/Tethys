//! A rotação de cada pessoa, escrita com os golpes da ficha dela.
//!
//! O guia fala em botões ("pesado aprimorado, Liberação") e não diz em que forma ela está, quantas
//! vezes entra em campo nem que Intro sai. Aqui fica essa parte: a ordem dos golpes, o modo e os
//! cortes em que ela sai e volta. As fontes são o guia do jogo e a rotação que a planilha da
//! comunidade descreve ou mede (ver `docs/DATA_SOURCES.md`). Taxa e tipo de dano continuam vindo da
//! ficha.
//!
//! Cada passo é `habilidade:palavras do nome`, com `*n` para repetir. `|` sai e volta a campo. `neg4.3`
//! é o dano próprio de um efeito negativo, posto só onde o texto do jogo diz que o golpe o causa. Se um
//! nome não existe mais na ficha, o plano inteiro é ignorado e vale a leitura do guia.

use crate::effect::Status;
use crate::kit::{Group, Kit, Move, Plan, Route, SWAP};
use crate::text::fold;

struct Entry {
    id: u32,
    name: &'static str,
    /// Começo do nome do modo (sem acento); vazio = o primeiro, para quem tem.
    mode: &'static str,
    lead: Option<bool>,
    with: Option<(u32, Status)>,
    route: &'static str,
}

const fn e(id: u32, name: &'static str, mode: &'static str, route: &'static str) -> Entry {
    Entry { id, name, mode, lead: None, with: None, route }
}

impl Entry {
    /// Para quando ela é a última a entrar, ou para quando prepara o campo de outra.
    const fn lead(mut self, yes: bool) -> Self {
        self.lead = Some(yes);
        self
    }

    /// Para quando esta colega está no time e aplica o estado, no modo em que ela está.
    const fn with(mut self, id: u32, status: Status) -> Self {
        self.with = Some((id, status));
        self
    }
}

const PLANS: &[Entry] = &[
    // Congelante
    e(1105, "Garças de tinta", "", "i:, a:fase 1, a:fase 2, a:fase 3, e:apertar, h:conjuracao, h:traco genial*2, h:zenite, eco, r:grou*21"),
    e(1107, "Final fatal", "", "i:, e:arte da violencia, e:esplendor, h:esquecimento, r:era da nova onda, r:repique*4, r:final fatal, e:arte da violencia, e:esplendor, eco"),
    // A Mordida Criogênica sai a cada acúmulo que ela aplica, e o texto diz quantos cada golpe aplica:
    // 18 nesta ordem. "Based on that enemy's current Glacio Bite stack limit": vale o limite do alvo, e não
    // quantos ele tem (ver [`crate::rules::bite`]). Com a Lucilla, cada um dos 10 Rolos de Filme aplica 2 a mais.
    e(1108, "Três Iai", "", "i:, a:presente fase 3, a:estilhaco, r:visao interior, a:basico futuros fase 1, a:basico futuros fase 2, a:basico futuros fase 3, e:fenda jade, e:quedapetala, a:basico futuros fase 1, a:basico futuros fase 2, a:basico futuros fase 3, h:iai*3, a:geada amarga, neg1.10*18, n:mordida*18, eco, r:liberacao da lamina"),
    e(1108, "Três Iai com os Rolos de Filme", "", "i:, a:presente fase 3, a:estilhaco, r:visao interior, a:basico futuros fase 1, a:basico futuros fase 2, a:basico futuros fase 3, e:fenda jade, e:quedapetala, a:basico futuros fase 1, a:basico futuros fase 2, a:basico futuros fase 3, h:iai*3, a:geada amarga, neg1.10*38, n:mordida*18, eco, r:liberacao da lamina").with(1109, Status::CHAFE),
    e(1109, "Esfoladura Criogênica", "esfoladura", "i:hard cut, eco, e:compensacao, r:claro, r:formas fase 1, r:formas fase 2, r:formas fase 3, r:deixando ir, h:oblivio*3"),
    e(1109, "Eco", "eco", "i:hard cut, eco, e:compensacao, r:claro, r:formas fase 1, r:formas fase 2, r:formas fase 3, r:deixando ir, h:oblivio*3"),
    e(1110, "Jornada celestial", "", "i:, a:aereo, h:fase 1, h:fase 2, h:fase 3, h:fase 4, eco, r:cancao da jornada, e:despertar"),
    // Térmico
    // A Rapsódia Ardente dura 10 s e solta um Marcato a cada 0,35 s, ou dois com ATQ Pesado: 24 é o que
    // um dps comum tira dela.
    e(1204, "Rapsódia Ardente", "", "i:, a:fase 1, a:fase 2, a:fase 3, a:fase 4, e:variacao, h:cadencia, eco, r:final, r:marcato*24"),
    e(1205, "Dois Sacrifícios", "", "i:, e:investida, e:captura, e:conquista, e:captura, e:conquista, h:sacrificio, r:resplendor, h:sacrificio, eco"),
    e(1206, "Dança no ar", "", "i:, r:horizonte, a:aereo fase 2, a:aereo fase 3, a:aereo fase 4, a:aereo fase 1, a:aereo fase 2, a:aereo fase 3, a:aereo fase 4, h:retorno das cinzas, e:ancoras, eco"),
    e(1207, "Caçada em grupo", "", "i:voce nao pode fugir, a:estrela moribunda, e:cacada, h:danca com o lobo, r:gloria, a:fase 2, a:fase 3, a:fase 4, h:climax, h:incendeiem, eco"),
    e(1208, "Hipóstase Demoníaca", "", "i:, a:rajada fase 1, a:rajada fase 2, a:rajada fase 3, e:invadir, eco, r:, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:basico fase 5, h:pesado fase 1, h:pesado fase 2, h:pesado fase 3, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:basico fase 5, h:pesado fase 1, h:pesado fase 2, h:pesado fase 3"),
    e(1209, "Campo de Alta Sintonia", "", "i:, e:solucao, a:campo amplo fase 1, a:campo amplo fase 2, a:campo amplo fase 3, h:inversao, r:, eco, h:resposta"),
    e(1210, "Rompimento de Sintonia", "rompimento", "i:canc, a:aemeath fase 3, a:aemeath fase 4, r:sobrecarga, h:encore, h:instancias, e:mecha fase 2, e:mecha fase 3, e:mecha fase 4, h:abertura, h:instancias, a:pesado fase 2, r:final, a:aemeath fase 2, a:aemeath fase 3, a:aemeath fase 4, eco, h:resposta"),
    e(1210, "Estouro Térmico", "estouro", "i:canc, a:aemeath fase 3, a:aemeath fase 4, r:sobrecarga, h:encore, h:estouro, e:mecha fase 2, e:mecha fase 3, e:mecha fase 4, h:abertura, h:estouro, a:pesado fase 2, r:final, a:aemeath fase 2, a:aemeath fase 3, a:aemeath fase 4, eco"),
    e(1211, "Estouro Térmico", "estouro", "i:faz tempo, e:bolha, r:teatral, a:raptura fase 1, a:raptura fase 2, a:raptura fase 3, a:raptura fase 4, e:convocar, e:banir fase 1, e:banir fase 2, h:campo*6, r:raptura, eco"),
    e(1211, "Tensão de Sintonia", "tensao", "i:faz tempo, e:bolha, r:teatral, a:raptura fase 1, a:raptura fase 2, a:raptura fase 3, a:raptura fase 4, e:convocar, e:banir fase 1, e:banir fase 2, h:campo*6, r:raptura, eco"),
    // Cada pesado gasta 300 de Qi. Intro, Liberação, as quatro Habilidades, os básicos 3 e 4 das duas formas
    // e a Jornada somam 1300: quatro pesados, os mesmos quatro que a Chama da Vida (100, 25 cada) reforça.
    e(1212, "Ceifa e Pisada", "", "i:, eco, r:enterro, h:ceifa, e:corpo em chamas, e:alem-vida, h:pisada, e:corrosao, e:travessia, h:ceifa, a:exterminio do mal fase 3, a:exterminio do mal fase 4, h:pisada, a:evocacao fase 3, a:evocacao fase 4"),
    // A Ruptura deixa 5 acúmulos de Interferência de Constância, e cada segundo de dano gasta um e solta uma
    // Resposta. A de Rompimento sai uma vez por Ruptura.
    e(1213, "Constância de Sintonia", "constancia", "i:, e:desejo em flor, h:pira, a:valsa fase 1, a:valsa fase 2, a:valsa abertura, a:valsa fase 3, a:valsa fase 4, r:, h:eclipse, eco, h:resposta de constancia*5"),
    e(1213, "Rompimento de Sintonia", "rompimento", "i:, e:desejo em flor, h:pira, a:valsa fase 1, a:valsa fase 2, a:valsa abertura, a:valsa fase 3, a:valsa fase 4, r:, h:eclipse, eco, h:rompimento"),
    // Elétrico
    e(1301, "Mensageiro da Morte", "", "i:, e:fase 1, e:fase 2, e:fase 3, r:entalhe, r:sabujos fase 1, r:sabujos fase 2, r:sabujos fase 3, h:mensageiro, r:sabujos fase 1, r:sabujos fase 2, r:sabujos fase 3, h:mensageiro, r:sabujos fase 1, r:sabujos fase 2, r:sabujos fase 3, h:mensageiro, eco"),
    e(1302, "Marca do Castigo", "", "i:, e:rugido, a:fase 1, a:fase 2, a:fase 3, a:fase 4, e:execucao, h:cifra, r:, h:golpe de julgamento*8, eco"),
    e(1304, "Duas Epifanias", "", "i:, e:resplendor, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:divindade, h:labareda, h:sideral, r:, eco, |, i:, e:resplendor, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:divindade, h:labareda, h:sideral"),
    e(1305, "Três Leis", "", "i:, e:, r:modelo, r:divergencia, h:reformulacao, h:lei, r:pivo fase 1, r:pivo fase 2, r:pivo fase 3, h:lei, r:divergencia, h:reformulacao, h:lei, eco"),
    e(1306, "Sublime é o Sol", "", "i:, a:choque metalico, a:pesado passo, a:giratorio, a:gancho, e:, r:juramento, h:golpe, h:salto, h:mergulho, r:solisnato*9, r:protetor, eco"),
    e(1307, "Trovão Clarão", "", "i:, a:fase 1, a:fase 2, a:fase 3, a:fase 4, a:montanha sobre trovao, e:talisma, a:trovao sobre montanha, h:harmonia, eco"),
    e(1308, "Duas armas", "", "i:arrebentar, eco, a:cacadora fase 1, a:cacadora fase 2, a:cacadora fase 3, h:ratatata, r:mk. 31 hmg*6, r:1ª melhoria*6, r:2ª melhoria*16, r:boom, h:bang, a:bravura fase 3, h:hack"),
    e(1309, "Sobrecarga", "", "i:, e:estrondo, a:fase 1, a:fase 2, a:fase 3, a:fase 4, h:sobrecarga, r:, eco"),
    e(1311, "Uníssono", "unissono", "i:responsiva multifacetado, a:responsiva fase 3, a:responsiva fase 4, h:protetora, |, i:iluminante multifacetado, a:pilares fase 1, a:pilares fase 2, a:pilares fase 3, a:pilares fase 4, eco, h:aquietando, r:pilares, r:ascendente*21"),
    e(1311, "Clarão Voltaico", "clarao", "i:responsiva clarao, a:responsiva fase 4, h:protetora, a:iluminada fase 1, e:iluminante, h:pilares alinhados, a:pilares fase 1, a:pilares fase 2, a:pilares fase 3, a:pilares fase 4, h:aquietando, eco, r:pilares, r:ascendente*21"),
    e(1312, "Preparar o campo", "", "i:selado unissono, r:tranca, r:chuva*6, |, i:giratorio unissono, a:trovao fase 2, h:inabalavel, h:coracao, eco").lead(false),
    e(1312, "Mestra dos Selos", "", "i:trovao dilacerante, a:trovao fase 2, h:inabalavel, h:coracao, r:tranca, e:corta-fendas, a:aberto fase 1, a:aberto fase 2, a:trovao fase 1, a:trovao fase 2, a:aberto fase 3, a:aberto fase 4, h:inabalavel, h:coracao, eco").lead(true),
    // Pneumático
    e(1404, "Modo Qingloong", "", "i:, eco, e:, r:preludio, r:lanca fase 1, r:lanca fase 2, r:lanca fase 3, e:, r:lanca fase 1, r:lanca fase 2, r:lanca fase 3, e:, r:lanca fase 1, r:lanca fase 2, r:lanca fase 3, h:final"),
    e(1406, "Fluxo Irrestrito", "", "i:, a:fase 1, a:fase 2, r:, e:despertar, a:fase 3, h:diluvio fase 1, h:diluvio fase 2, h:fluxo fase 1, h:fluxo fase 2, eco"),
    e(1407, "Compasso e concerto", "", "i:, a:fase 1, a:fase 2, a:fase 3, a:fase 4, e:, a:fase 2, a:fase 3, a:fase 4, h:compasso, eco, r:improvisado"),
    // Quebre as Marés, a Fase 2 aérea e a Fase 5 causam a Erosão na hora (texto das Orações do Guerreiro
    // Comovido). Ela sozinha enche os 3 acúmulos: 2 na Intro e 2 na Habilidade.
    e(1409, "Espada e Fleurdelys", "", "i:marcar, e:, a:fase 2, a:fase 3, a:fase 4, a:3 sombra, h:chamado, h:quebre, neg4.3, h:aereo fase 1, h:aereo fase 2, neg4.2, h:basico fase 3, h:basico fase 4, h:basico fase 5, neg4.1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:basico fase 5, eco, r:"),
    e(1410, "Lua cheia", "", "i:, r:, h:plenitude, a:arco basico fase 1, a:arco basico fase 2, a:arco basico fase 3, e:arco alem, h:fluxo anel, h:fluxo arco, h:aprimorado basico fase 1, h:aprimorado basico fase 2, h:aprimorado basico fase 3, h:margem aprimorado, eco").lead(false),
    // Em campo o tempo todo, ela dá mais uma volta de Anel e Arco.
    e(1410, "Dois ciclos lunares", "", "i:, r:, h:plenitude, a:arco basico fase 1, a:arco basico fase 2, a:arco basico fase 3, e:arco alem, h:fluxo anel, h:fluxo arco, h:aprimorado basico fase 1, h:aprimorado basico fase 2, h:aprimorado basico fase 3, h:margem aprimorado, eco, h:fluxo anel, a:anel basico fase 1, a:anel basico fase 2, a:anel basico fase 3, h:fluxo arco, h:aprimorado basico fase 1, h:aprimorado basico fase 2, h:aprimorado basico fase 3").lead(true),
    e(1411, "Sombras de Jade", "", "i:, eco, r:, h:sombras fase 1, h:sombras fase 2, h:sombras fase 3, h:sombras fase 4, h:ensinar, h:salvar, h:sacrificar, e:bosques").lead(false),
    // A Intro dá 400 de Solilóquio, então bastam as fases 3 e 4 para o primeiro Respingo de Tinta.
    e(1411, "Dois Respingos de Tinta", "", "i:, eco, h:sombras fase 3, h:sombras fase 4, r:, h:ensinar, h:salvar, h:sacrificar, a:pesado, a:fase 3, a:pesado, a:fase 3, h:sombras fase 1, h:sombras fase 2, h:sombras fase 3, h:sombras fase 4, h:ensinar, h:salvar, h:sacrificar, e:bosques").lead(true),
    e(1412, "Nome verdadeiro", "", "i:, h:esquema, h:explosao, a:fase 2, a:fase 3, a:fase 4, a:elucidada, a:fase 2, a:fase 3, a:fase 4, e:solispirito, h:esquema, h:explosao, h:verdadeiro, r:, eco, e:boom*1, a:fase 3, a:fase 4, a:elucidada"),
    e(1413, "Purificação Celestial", "", "i:, a:cordas fase 1, a:cordas fase 2, a:cordas fase 3, a:cordas fase 4, e:castigo, a:pesado cordas, r:, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:purificacao, eco"),
    // Fotônico
    // As três fases enchem os 4 pontos de Forja do Coração. A Ajuda do Pequeno Moby sai até 8 vezes depois
    // da troca, e das Respostas só vale a que o time provoca.
    e(1513, "Pronto para Recolher", "", "i:, e:arremesso, h:ondas fase 1, h:ondas fase 2, h:ondas fase 3, r:, eco, h:resposta de rompimento, h:resposta de constancia*5, h:ajuda*8"),
    e(1501, "Ecos Ressonantes", "", "i:, h:giro, h:ecos fase 1, h:ecos fase 2, r:, e:, a:fase 1, a:fase 2, a:fase 3, a:fase 4, a:ressonancia, a:pos-melodia, h:giro, h:ecos fase 1, h:ecos fase 2, eco, a:fase 1, a:fase 2, a:fase 3, a:fase 4, a:ressonancia, a:pos-melodia, h:giro, h:ecos fase 1, h:ecos fase 2"),
    e(1505, "Dimensão Estelar", "", "i:discernimento, a:fase 1, a:fase 2, a:fase 3, a:fase 4, h:ilacao, e:, eco, r:"),
    e(1506, "Absolvição", "absolvicao", "i:, h:ladainha, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, r:, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, eco").lead(true),
    e(1506, "Confissão", "confissao", "i:, h:confissao, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, e:chamuel fase 1, e:chamuel fase 2, e:chamuel fase 3, h:brilho, r:, eco").lead(false),
    e(1507, "Três cortes", "", "i:, e:riposta, r:reacender, h:alvorada, h:amanhecer, h:anoitecer, h:alvorada, h:amanhecer, h:anoitecer, h:alvorada, h:amanhecer, h:anoitecer, r:suspiro, e:protocolo, a:fase 3, a:avanco, eco"),
    e(1508, "Motosserra", "", "i:, e:olho, a:dilacerante, a:golpe da morte, r:, eco, e:ciclo serrilhado, h:segurar fase 2, h:segurar fase 3, h:erradicacao"),
    e(1509, "Rompimento de Sintonia", "rompimento", "i:, eco, a:nv.3, e:paletas, h:salto fase 1, h:salto fase 2, h:salto fase 3, h:impacto, r:explosao, h:resposta"),
    e(1509, "Tensão de Sintonia", "tensao", "i:, eco, a:nv.3, e:paletas, h:salto fase 1, h:salto fase 2, h:salto fase 3, h:impacto, r:explosao"),
    e(1510, "Auréola da Execução", "", "i:, a:aereo dissecacao fase 2, a:aereo dissecacao fase 3, e:anel, a:aereo resseccao fase 2, a:aereo resseccao fase 3, e:aureola ruptura, a:aereo resseccao fase 2, a:aereo fase 4, e:resplendor, h:martelo, e:deposito, r:, eco"),
    e(1511, "Multiprocessamento", "", "i:, eco, e:carga de carga, e:interferencia, a:basico fase 3, a:basico fase 4, e:impasse, a:dilaceramento fase 1, a:dilaceramento fase 2, a:dilaceramento fase 3, a:dilaceramento fase 4, a:unico, a:duplo, a:multiprocessamento, r:executora, r:mergulho, h:"),
    e(1512, "Fábula tecida", "", "i:primeiro, h:fabula tecida, e:sonhos, eco, a:fase 1, a:fase 2"),
    // Aniquilante
    e(1602, "Fenda cheia", "", "i:, e:brilho, e:erosao fase 1, e:erosao fase 2, e:brilho, e:sanguineo fase 1, e:sanguineo fase 2, e:sanguineo fase 3, r:consecutivo, r:estouro, h:fenda cheia, h:flor cheia, eco"),
    e(1603, "Efêmero", "", "i:, e:floracao, e:valsa fase 1, e:valsa fase 2, e:valsa fase 3, e:valsa fase 4, e:devastacao, h:efemero, r:, e:floracao, e:valsa fase 1, e:valsa fase 2, e:valsa fase 3, e:valsa fase 4, e:devastacao, e:flamejante, eco"),
    e(1604, "Umbra", "", "i:, h:devastacao, e:, r:, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:basico fase 5, h:tira-vidas, h:basico fase 1, h:basico fase 2, h:basico fase 3, h:basico fase 4, h:basico fase 5, eco"),
    e(1606, "Pero no palco", "", "i:, h:fase 1, h:fase 2, h:fase 3, r:, e:, eco"),
    e(1607, "Sonho e veneno", "", "i:ondulacao, r:sufocamento, eco, e:passo, e:devaneio, e:choque, h:picada fase 1, h:picada fase 2, h:picada fase 3, h:dreno, e:choque, r:difusao"),
    // Uma Azure e uma Pluma ("1F1A" na planilha): a Intro e a Liberação enchem a Pluma Azure, e os dois Fluxos
    // a enchem de novo.
    e(1610, "Azure e Pluma", "", "i:, r:silencio, h:pesado postura azure, h:fluxo azure, r:sombra, a:postura azure fase 1, a:postura azure fase 2, a:postura azure fase 3, a:postura azure fase 4, h:fluxo pluma, h:pesado postura pluma, h:queda, h:florescer fase 1, h:florescer fase 2, h:florescer fase 3, eco"),
    e(1608, "Maestrina", "", "i:imortalidade, e:, h:murmurios, a:fase 1, a:fase 2, a:fase 3, h:sinfonia, a:fase 1, a:fase 2, a:fase 3, h:sinfonia, a:coda, eco, r:valsa, r:cordas*2, r:sopros*2, r:cadencia*2, r:hecate fase 1*6, r:hecate fase 2*6, r:saudacao"),
];

pub(crate) fn group(code: &str) -> Option<Group> {
    Some(match code {
        "a" => Group::Basic,
        "e" => Group::Skill,
        "h" => Group::Forte,
        "r" => Group::Liberation,
        "i" => Group::Intro,
        "t" => Group::Tune,
        "n" => Group::Inherent,
        "o" => Group::Outro,
        _ => return None,
    })
}

/// O golpe de que o passo fala: o de nome igual, senão o de nome mais curto com todas as palavras.
fn find<'a>(moves: &'a [Move], code: &str, words: &str) -> Option<&'a Move> {
    let g = group(code)?;
    let mine = || moves.iter().filter(move |m| m.group == g);
    let w: Vec<&str> = words.split_whitespace().collect();
    mine().find(|m| fold(&m.name) == words).or_else(|| mine().filter(|m| w.iter().all(|w| fold(&m.name).contains(w))).min_by_key(|m| m.name.len()))
}

fn parse(kit: &Kit, text: &str) -> Result<Route, String> {
    let mut out: Route = vec![];
    for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let (t, n) = t.rsplit_once('*').map_or((t, 1), |(a, b)| (a.trim(), b.trim().parse().unwrap_or(1)));
        let key = match t {
            "|" => SWAP.to_string(),
            "eco" => "eco".to_string(),
            _ if crate::negative::move_of(t).is_some() => t.to_string(),
            _ => {
                let (code, words) = t.split_once(':').ok_or_else(|| t.to_string())?;
                find(&kit.moves, code, words.trim()).ok_or_else(|| t.to_string())?.key.clone()
            }
        };
        out.push((key, n));
    }
    Ok(out)
}

/// As rotações de `id`. Sem nenhuma escrita aqui, vale a do guia.
pub fn plans(id: u32, kit: &Kit) -> Vec<Plan> {
    PLANS
        .iter()
        .filter(|p| p.id == id)
        .filter_map(|p| {
            let mode = kit.modes.iter().position(|m| fold(&m.name).starts_with(p.mode)).map(|i| i as u8);
            Some(Plan { name: p.name.into(), mode, lead: p.lead, with: p.with, route: parse(kit, p.route).ok()? })
        })
        .collect()
}

/// Os passos que não existem mais na ficha, para conferir a tabela com a biblioteca de verdade.
pub fn broken(id: u32, kit: &Kit) -> Vec<String> {
    PLANS.iter().filter(|p| p.id == id).filter_map(|p| parse(kit, p.route).err().map(|x| format!("{} · {x}", p.name))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Kinds;

    #[test]
    fn passos_em_golpes_da_ficha() {
        let mv = |key: &str, name: &str, group| Move { key: key.into(), name: name.into(), group, hits: vec![], kinds: Kinds::default(), sure: true, form: false };
        let kit = Kit { moves: vec![mv("a0", "ATQ Básico: Fase 1", Group::Basic), mv("a1", "ATQ Básico: Fase 1 aprimorada", Group::Basic), mv("e0", "Rajada", Group::Skill)], ..Default::default() };
        let r = parse(&kit, "a:fase 1*3, |, e:, eco, neg4.3*2").unwrap();
        // O nome mais curto que tem as palavras; sem palavra, o primeiro da habilidade.
        assert_eq!(r.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>(), [("a0", 3), (SWAP, 1), ("e0", 1), ("eco", 1), ("neg4.3", 2)]);
        // Um golpe que a ficha não tem derruba o plano inteiro.
        assert!(parse(&kit, "a:fase 1, r:final").is_err() && parse(&kit, "neg4.99").is_err());
    }
}
