# Céu do Tethys

O Início do app (`crates/tethys-app/src/views/sky.rs`, com os módulos em `views/sky/`). Cada Resonator é uma estrela. As posições, os grupos e as ligações saem dos dados sincronizados (perfil, guias oficiais da Kuro); nada está escrito à mão.

## Arranjos (teclas 1–4)

- **Céu**: o arranjo de sinergia, em dois desenhos. Em **constelações**, quem anda junto nos guias fica perto. Na **Galáxia** (tecla O), todos ficam dentro de uma galáxia espiral, em volta do buraco negro (seção abaixo).
- **Linha do tempo**: uma faixa por elemento, com as estrelas na ordem da fonte, que aproxima o lançamento.
- **Elementos**: um aglomerado por elemento, em espiral do primeiro (centro) ao mais recente (borda), com a nebulosa dele atrás.
- **Convocações** (`summit.rs`): cada 5★ que você tirou sobe do chão, na ordem em que veio.

Convocações diz o lugar de cada estrela (`Spot`), e ir e voltar dela é uma viagem (`Look::between`), em `stage.rs`: o rosto se apaga, a estrela atravessa o céu como luz e vira rosto de novo ao chegar. Cada arranjo tem a sua gravidade, e nenhuma vaza para outro.

A Linha do tempo chegou a ser um túnel e Elementos chegou a ter climas; os dois voltaram ao desenho de antes a pedido. O eixo da linha desvia do mini-mapa.

### Convocações

- **A altura é o custo:** quanto menos tiros, mais alto. O número é quanto custou, e a linha pontilhada é a sua média.
- **A primeira de cada banner** não tem começo conhecido no histórico. Ela mostra o mínimo ("12+"), numa coluna tracejada, e não entra na média.
- **50/50 perdido** se liga ao garantido que veio depois.
- **Quem sobe:** a primeira cópia de um Resonator é a própria estrela dele; cópias e armas sobem com o ícone. No chão ficam os 4★ e, apagado, quem ainda não veio.
- **Sem histórico,** ninguém sobe, e o quadro leva à importação.

As camadas valem em todos os arranjos, menos as que desenham o que a posição já diz ou que dependem do lugar das constelações: o painel mostra quais não valem ali.

## Lentes e camadas (`lens.rs`, `layers.rs`)

Quatro lentes no alto do céu, uma por vez. Cada uma responde em uma frase, sobre quem está em foco ou sobre o céu todo, e escolhe o conjunto de camadas:

- **Times:** quem joga junto. Com alguém em foco, "Montar trio" abre o Astrolábio.
- **Meus:** o que você tem.
- **Agora:** banners, quem subiu e o Poço dos desejos.
- **Preparo:** materiais, armas e builds.

Na Galáxia, a lente também decide quem fica perto do centro.

**As camadas** continuam todas no painel ao lado das lentes, e a sua troca vale por cima do conjunto (`flips`). Ligar o céu parado, por exemplo, sobrevive à troca de lente. As escolhas ficam salvas entre sessões (`SkyPrefs`), e as preferências antigas são convertidas ao abrir.

- **Do céu:** Céu vivo, Buraco negro e Órbitas. Constelações não está no painel: ela se escolhe no seletor "Constelações · Galáxia", e só ali.
- **Giro do céu** (`hud::orbit_seg`): parar, 1×, 2× e 4×, no painel e no menu. Parar é desligar Órbitas; escolher uma velocidade liga. Vale nas constelações e na Galáxia.
- **De todos:** Sinergia, Banners, Em alta, Névoa, Meteoros, Favoritos e Meus times.
- **De quem está em foco:** Equipe, Outros times, Armas, Mesma build, Farm em comum e Cinturão.

## Constelações (`sky_groups`)

Um Resonator entra em **uma** constelação, pelo primeiro passo que se aplica:

0. **Fixada** (`PINNED`): onde a wiki e o perfil divergem, a constelação vem de uma tabela conferida nas categorias "… Resonators" da wiki e decidida pelo usuário. Os casos são:
   - Hsin, Suoming, Jingran e Qingxiao → Mengzhou;
   - Lily → Nova Federação;
   - Lucy e Rebecca → Colaboração;
   - Denia e Phrolova → Fractiverso.

   O hover mostra "conferida na wiki".
1. **Região**: a Origem do perfil, se pelo menos 2 estrelas a compartilham.
2. **Afiliação que cita uma região**: palavra inteira, a correspondência mais longa vence, mínimo de 4 letras. Ex.: Rebecca, de uma afiliação de Lahai-Roi, entra com Lucy em Lahai-Roi.
3. **Região solitária**: entra se alguém já ocupa aquela região.
4. **Casa**: se a casa (afiliação) não tem região, vale a região onde ela mais aparece.
5. **Nome**: as variantes do mesmo personagem (ex.: os Rover) viram uma constelação.
6. **Time**: um par mútuo de Time 1, só para quem não tem região nem casa.
7. **Casa** como constelação própria (ex.: Fractiverso).

Grupos precisam de 2 ou mais membros. Quem não se encaixa fica solto. O cartão de hover mostra o caminho ("por região", "pela afiliação"…). Dentro de uma região, as casas ocupam setores próprios. O traçado é a **árvore geradora mínima** (Prim) nas posições de tela.

### Figuras (emblema da região)

Uma constelação de região com emblema oficial vira a figura desse emblema (`Figure`, `emblem_points`, `paint_figure`):

- **Fonte do emblema.** O sync guarda os países em `Library.regions`, na tabela `meta` (chave `regions`), sem mudar o esquema. Huanglong, Rinascita e Costa Negra vêm da Encore (`/api/{lang}/arearp`, campo `Logo` = `IconForceLogo/T_Logo_NN_UI`). Nova Federação (`T_Logo_23`) e Lahai-Roi (`T_Logo_18`) não aparecem ali: a ligação vem da navegação "Resonators" da wiki (wutheringwaves.fandom.com) e a imagem continua sendo a oficial, servida pela Encore (`WIKI_REGIONS` em `encore_more.rs`). A CDN de imagens da wiki recusa clientes que não são navegador; o sync não tenta contornar isso.
- **Estrelas no contorno.** O emblema é reduzido a 96 px, os traços finos são engrossados 1 px e as bordas da silhueta viram candidatos. Escolhe-se um ponto por estrela, sempre o mais distante dos já escolhidos (as pontas saem primeiro). A estrela-guia fica no ponto mais perto do centro do desenho. As outras seguem o contorno em volta dela, casa por casa.
- **Emblema ao fundo.** É desenhado fraco atrás das estrelas, encaixado nelas pela semelhança de mínimos quadrados (Procrustes: posição, escala e giro). Assim acompanha órbitas, o giro do céu e o zoom sem se deformar.
- **Emblemas do app.** Constelações sem emblema no sync podem usar um PNG embutido (`BUNDLED`, em `crates/tethys-app/assets/emblems/`, branco com transparência e quadrado): Fractiverso, Colaboração e Mengzhou, com imagens fornecidas pelo usuário. O emblema de Mengzhou ainda não existe nos arquivos do jogo.
- **Quem fica de fora.** Ashinohara, sem emblema, e Rover ficam no arranjo de sempre.
- **Revelação.** Com a constelação em foco (selecionada, no hover do nome ou achada pela busca), o emblema se desenha num giro de relógio em 1,1 s. O nome da região segue o arco de cima, sempre de pé.

### Pontes, busca, passeio, novas e temporada

- **Pontes.** São as regiões que dividem times oficiais (`Synergy.bridges`), normalizadas pela ponte mais forte, a partir de 0,2. Cada uma é uma curva que se afasta do centro, na mistura das duas cores.
- **Busca por região.** A partir de 3 letras, um prefixo do nome ou de uma palavra dele (`region_query`) põe a estrela-guia e os membros no topo dos resultados.
- **Passeio (T ou ✦).** Visita as constelações em sequência, 6 s cada. O cartão embaixo tem ◀ ▶ ✕, e as setas ← → do teclado também navegam, exceto com um campo de texto em edição. Termina com Esc ou quando a seleção muda.
- **Estrelas novas.** São os nomes de `last_sync.added`. Elas ficam marcadas até serem selecionadas ou abertas (`new_seen`, salvo nas preferências e zerado a cada sync).
- **Temporada.** A região do Resonator mais recente (maior `source_order`) recebe um halo fraco no céu e outro em volta da constelação. O hover do nome mostra isso.

Diagnóstico com os dados reais:

```
TETHYS_DATA_DIR="$(pwd -W)/data/app" node scripts/cargo.js test -p tethys-app constelacoes_reais -- --ignored --nocapture
```

## Constelações do Sentinela (Time 1 e Time 2)

Ligadas às Facções: o **Time principal** (guia mais curtido) e o **Segundo time** (o guia mais curtido com outros titulares) viram figuras de triângulo. Os chips "Time N · facções" mostram de que facções vêm os membros. As facções aliadas ficam acesas e as outras recuam. Na ficha do Resonator, o seletor "Time principal / Segundo time" troca a equipe mostrada.

As variantes do Rover publicadas pela Kuro com outro id (`mayRoleGbId`) são canonizadas para o id da biblioteca. Por isso o time da Cartethyia aparece na própria ficha dela.

## Órbitas

Com a camada **Órbitas** (arranjos Céu e Elementos), o céu se move em dois níveis:

1. Cada constelação (ou aglomerado de elemento) **balança** alguns graus em volta da estrela-guia, como corpo rígido: a forma nunca muda, e ela não varre as vizinhas.
2. O céu inteiro gira em volta da **singularidade central** com **um único ângulo**, como um disco (uma volta a cada ~10 min). Com Kepler, cada raio na sua velocidade, as constelações de dentro alcançavam e atravessavam as de fora. A elipse da órbita acompanha o formato da tela.

O quanto o céu já girou fica salvo nas preferências (`orbit_s`): ao voltar ou reabrir o app, ele continua de onde parou.

Garantias:

- **Estrelas soltas** não têm órbita própria. Elas acompanham a constelação mais próxima, com o mesmo deslocamento, e não atravessam as vizinhas.
- **Constelações como discos.** Cada constelação tem um raio: o membro mais distante da guia, mais o tamanho de uma estrela vezes a raiz do zoom (0,8–2,4). Um passe por grupo, que empurra mais quem tem menos estrelas, garante que os discos encostam de leve (`DISK_TOUCH = 0,9`) sem se sobrepor. Com a camada Constelações ligada, o disco passa a ser o que se vê: o emblema, o nome no arco e a etiqueta. A transição acompanha o peso da camada, então ligar e desligar não causa salto, e os desenhos não se cobrem.
- Um **passe de separação** (até 4 iterações) garante que dois ícones nunca ocupem o mesmo lugar.
- Há uma **zona proibida** elíptica em volta da singularidade: nenhuma estrela fica em cima dela.
- **Câmera presa ao foco**: clicar numa constelação ou na busca centraliza a estrela onde ela está *agora* e segue a órbita. Arrastar, dar zoom com a roda ou enquadrar solta a câmera.
- A **convocação** (abrir a ficha) e a **volta** congelam as órbitas e miram a posição real da estrela.
- **Trilhos** medidos onde cada grupo *ficou*, depois do empurrão entre discos e da separação, e não na estrela-guia de antes. Cada grupo deixa uma esteira que começa na borda dele e some no sentido contrário ao giro. O anel inteiro fica só pontilhado e bem fraco, e anéis de raio quase igual viram um só.
- **Teia em repouso** (sem estrela em foco): com Constelações ligada, as linhas entre constelações só aparecem se forem fortes (≥ 55% do maior peso), e as longas somem aos poucos. Com uma estrela em foco, as ligações dela aparecem todas, como antes.
- **Rótulos das estrelas desviam dos nomes em arco** das constelações.

## Recursos que cruzam o app

Ficam em `views/sky/feats.rs`. Os dados são lidos uma vez por entrada na tela, por sync novo ou quando o Poço muda.

| Recurso | Fonte | Onde |
|---|---|---|
| Meteoros (camada) | 5★ de personagem do histórico (`convene::pool_stats`, a conta importada por último) | Crateras: um anel por cópia e rachadura no 50/50 perdido. "Reviver convocações", no menu do céu, toca o histórico em 14 s |
| Banners (camada) | Agenda do Convene (`Schedule::when` pelo nome em inglês) | Halo e data de fim em quem está aberto, anel girando com contagem em quem vem, cauda apagada em quem espera reprise |
| Névoa (camada) | `roster` (histórico, Rover e marcações em Equipes) | Encobre quem você não tem. Quem chegou desde a última visita (`sky_seen_owned`) surge numa supernova. Indisponível com Meus times ligada |
| Cinturão (camada) | Planos de farm marcados × materiais específicos (usados por até 1/3 dos Resonators) | Cinturão de asteroides no espaço do céu, com os materiais como asteroides grandes e um selo com quantos planos os gastam. Luas giram em volta de quem os gasta. O mouse num material liga ele a todos que o usam e abre um cartão |
| Em alta (camada) | Guias com time por Resonator, um retrato por sync (`sky_trend`) | Chevrons e "+N guias" contra o sync anterior. Precisa de dois syncs |
| Poço dos desejos | `sky_wishes`, a agenda, o pity do banner tipo 1 e o planejador (`convene_plan`) | Veredito por desejo: cobre o pior caso, chega ao pity máximo, faltam N, esperando reprise, sem data. Não projeta renda futura |
| Big Bang | A ordem da fonte | No menu do céu: na Linha do tempo, as estrelas nascem nessa ordem, que aproxima o lançamento |
| Laço | Shift+arrastar | 2–3 estrelas viram um time em Equipes (`Action::NewTeam`). O principal é quem tem os outros mais citados nos próprios guias |
| Estrela binária | "Comparar" no painel e clique na outra estrela | Elemento, arma, guias, quanto um leva o outro, materiais e armas em comum, se você tem |
| Cartão do céu | `request_screenshot` recortado no céu | PNG sem os controles: no desktop via diálogo de salvar, na web via download |
| Pergunte ao céu | A busca | "combina com X", "material/arma de X", "tenho" / "não tenho", "banner", "em alta", "desejos". A resposta vira o cabeçalho das sugestões |

## Instrumentos e modos

Cada um fica num arquivo em `views/sky/`. Tudo sai de dados reais: guias, roster, planos, histórico e retratos guardados. **Tudo acontece no próprio mapa:** as estrelas de verdade se movem; nenhum recurso é uma tela por cima (regra em [DESIGN_QUALITY.md](DESIGN_QUALITY.md#6-sem-ai-slop)). Quase tudo abre pelo menu do céu, ao lado da busca (`menu.rs`). Com o mouse parado, os controles se recolhem (`hud.rs`).

| Recurso | Arquivo · atalho | O que faz |
|---|---|---|
| Astrolábio | `astrolabe.rs` · A | Os parceiros da estrela em foco voam até um anel em volta dela. Os dois escolhidos descem ao anel de dentro (trio em luz), e o arco mede a afinidade contra o melhor trio. "Salvar em Equipes" cria o time; ao fechar, as estrelas voltam |
| Galáxia | `fib.rs`, `disk.rs`, `fib_view.rs`, `fib_paint.rs` · O | O outro desenho do Céu: todos numa galáxia espiral, por peso, a um ângulo de Fibonacci do anterior (seção abaixo) |
| Gravidade das constelações | `gravity.rs` | Cada constelação é um corpo só. Arrastar uma estrela leva a constelação inteira: o puxão corre pelas linhas e a figura nunca se deforma mais de 8%. Quanto mais estrelas, mais pesada. As vizinhas abrem caminho inteiras, e quem joga junto se inclina na direção dela. Com Ctrl, vai só a estrela. Novatos caem do alto. Parado, nada roda |
| Máquina do tempo | `chrono.rs` · P | Uma régua embaixo do céu leva tudo para uma data (seção abaixo). O `meta.rs` virou fonte dela: um retrato por sync (`sky_meta_hist`), sem régua própria |
| Descanso | `rest.rs` · C | O céu sem controles, indo de pessoa em pessoa (seção abaixo) |
| Mini-mapa | `map.rs` | O céu inteiro no canto, com o quadro da câmera. Desce quando a barra lateral abre |
| Link do céu | `link.rs` | `#ceu?modo=…&foco=…&lente=…&camadas=…&data=AAAA-MM-DD` (`camadas` só se você trocou alguma; `data` só fora de hoje; `modo=galaxia` abre a Galáxia). A URL da web acompanha o céu, no máximo 4 vezes por segundo (o navegador recusa trocas demais), e "Copiar link" (só na web) copia o endereço. No desktop, `--link` abre |

Rótulos que não podem sumir (o ranking ◆ #1–#5 da sinergia e a estrela em foco) procuram outro lugar livre: embaixo, ao lado, um degrau mais longe e nas diagonais, com um fio até a estrela.

## Máquina do tempo (`chrono.rs`)

Uma régua só, embaixo do céu. Em Convocações ela está sempre à vista; nos outros arranjos, abre pelo menu do céu ou pela tecla P. Ela junta quatro fontes com data, todas reais:

- **Banners:** a agenda do Convene (`Schedule`). Cada banner é uma faixa na cor do elemento, mais viva enquanto aberto na data. O 1º banner de um 5★ é a chegada dele (`Line::arrival`).
- **Seus tiros:** o histórico de convocações (`feats::Data::pulls_at`), como densidade por semana. O 1º tiro de cada personagem (`first_pull`) diz desde quando você o tinha.
- **Retratos do meta:** `sky_meta_hist` (losangos). O mais próximo antes da data (`meta_pos`) dá o tamanho das estrelas e a teia da época.
- **Hoje:** a ponta direita.

O céu na data:

- **Quem existe:** `absent()` tira do céu, dos filtros, do laço e do hit-test quem ainda não tinha chegado.
- **Chegada:** quem chega na data acende com um clarão (`births`, 12 dias).
- **Os dados:** `apply()` refaz o `feats::Data` na data: banners abertos, meteoros até ali e o roster só com quem você já tinha. Névoa, Banners, Meteoros e os painéis leem esse retrato.
- **Sem data:** 4★ e Rover não têm banner datado. Eles ficam desde o começo e o cartão do hover diz "sem data de chegada". Nada é interpolado pela ordem da fonte.

Interação:

- arrastar a régua; ▶ toca do começo até hoje em cerca de 20 s;
- clicar numa faixa pula para o início do banner;
- ← → pulam de evento em evento (banners, retratos), menos dentro de um sistema;
- Esc ou ✕ fecha e o céu volta para hoje. Em Convocações, Esc solta primeiro quem está em foco.

**Sem agenda nem histórico,** a régua diz o que baixar. Com "Reduzir movimento", não há clarão nem animação de entrada.

## Descanso (`rest.rs`)

Parado por 2 minutos, o Céu se apresenta sozinho. Os controles somem, a câmera vai até alguém, o aro se abre e embaixo aparecem o nome e por que essa pessoa está ali. Cada uma fica 11 s. Também começa pelo menu do céu ou pela tecla C.

- **Quem aparece** (`cast::parade`): primeiro quem tem um motivo (os mesmos do protagonista, abaixo) e depois a estrela-guia de cada constelação. Cada pessoa passa uma vez por volta.
- **Em cada arranjo, do jeito dele:** na Linha do tempo a câmera vai de quem chegou por último para trás; em Convocações passa por quem subiu, na ordem; na Galáxia ela fica parada e todos seguem em órbita.
- **Acaba** com uma tecla, um toque, a roda ou um movimento de mouse de verdade. A câmera, a data e o foco voltam a ser os de antes, e o gesto só acorda o céu: não escolhe estrela, não dá zoom e não vira atalho. Tocar em quem está no aro fica com essa pessoa.
- **Não começa sozinho** com "Reduzir movimento", com a janela fora de foco ou com algo aberto (detalhes, menu, busca, minijogo, sistema de alguém). Fora de foco, ele pausa.

## Céu vivo (`ambience.rs`)

O que se mexe sem você pedir, sempre por um motivo. Os motivos vêm de `cast::news`.

- **Aurora:** as cores dos elementos de quem está em banner agora.
- **Cintilar:** quem tem novidade para você, até você ver. As novidades: chegou na conta, está nos desejos e em banner, estreia, em banner, banner marcado ("Banner marcado para dd/mm"), ganhou guias desde o último sync.
- **Estrela cadente:** com o céu parado por 4 s (`STILL`) e nada aberto, cai em alguém à vista e escreve o motivo por 5,5 s. A próxima espera 12 s. Primeiro as novidades, depois a chegada mais recente e as estrelas-guia (na Galáxia não há guias, então elas ficam de fora).
- **Uma vez só:** cada pessoa é contada uma vez por sessão, e quem você escolheu já conta como visto. Acabaram as notícias, o céu sossega.
- **Na notícia:** com o mouse em cima ela espera; o clique abre o aro da pessoa.
- **Nunca por cima de quem lê:** noutra data e em Convocações não há nenhuma.

## As três alturas (`heights.rs`)

A roda do mouse atravessa o Céu inteiro: céu, constelação e pessoa. As três são a mesma câmera, e o quanto cada uma aparece sai do zoom, não de um relógio. Parar no meio deixa a cena no meio.

- **Céu:** só a estrela-guia de cada constelação tem rosto. Com o mouse numa constelação, o emblema dela acende e todos mostram o rosto.
- **Constelação:** a partir de 1,12× (`START`), a que está sob o mouse entra em cena. O emblema toma o fundo em poeira, cada membro vira retrato com o nome embaixo e as outras recuam para as bordas. O zoom em que ela está inteira sai do tamanho dela (`LEAST`–`MOST`).
  - Cada pessoa tem uma casa do tamanho do rosto e do nome (`cell`), e quem se cobre se empurra até caber.
  - O buraco negro, a plaquinha com a contagem e as pontes somem enquanto ela está em cena.
  - Passar o mouse em alguém por 0,16 s (`DWELL`) abre o aro dessa pessoa (`cast`).
  - Clicar no nome de uma constelação, ou no vazio perto dela, vai direto para cá.
- **Pessoa:** mais perto que isso começa o zoom infinito, abaixo.
- **Uma rolada só:** quem gira a roda com força vai do céu até a pessoa que estava sob o mouse quando o gesto começou (`plunge`, `mark`), mesmo que as estrelas se afastem no caminho.
- **Voltar:** rolar para fora desmonta na ordem inversa, e Esc sobe um degrau por vez.
- **Reduzir movimento:** as mesmas três cenas, sem a poeira viajando.

## Zoom infinito (`system.rs`, `rings.rs`)

A câmera vai até 32× (`MAX_ZOOM`). Não há tela nova: a pessoa fica no meio, de corpo inteiro (`cast::Stand`), e a vida dela fica em volta, em anéis deitados que passam por trás e pela frente. As regras estão em `system.rs`, e o desenho em `rings.rs`. O sistema fica no meio da tela, com um véu escuro em volta.

- **Qual estrela:** a partir de 6× (`PRELOCK`), a escolhida é a selecionada, se estiver no quadro, ou a mais perto do mouse. De 8× (`ENTER`) a 12× (`FULL`) o sistema se monta. Nesse intervalo:
  - a estrela fica presa, mesmo que saia do quadro;
  - a câmera a traz para o meio uma vez;
  - o zoom da roda mira o meio, não o mouse.
- **Anéis:** cada anel tem o seu atraso, `ring_k`. De dentro para fora, todos tirados da ficha (`ResonatorDetail`) e do roster:
  1. a figura (sem arte de corpo inteiro ou sem GPU, o retrato);
  2. S1–S6 (`chain`, acesos até `roster.sequence`), sempre à frente;
  3. habilidades (`skills`);
  4. armas recomendadas (até 3);
  5. Time 1 (`team.slots`, com a espessura da ligação = `presence / guides`);
  6. cinturão: `belt()`, que soma por item a ascensão e `skill_costs`.
- **Lugares:** cada coisa tem o seu, com o nome embaixo (`SPAN`): o kit dos dois lados, armas à esquerda, time à direita, materiais por fora. No celular, tudo em leque abaixo do rosto (`SLIM_SPAN`).
- **Escala:** as medidas são em `u`, 4% da altura do quadro a 8×, e crescem com o zoom até 20× (`NEAR`), onde o kit ainda cabe inteiro. Mais que isso, os anéis sairiam todos pelas bordas.
- **Cartão:** clicar num planeta ou num nó, ou usar ← → nos planetas, abre o cartão com o texto `Rich` e os multiplicadores na régua de nível. Cruzar 28× abre sozinho o planeta mais perto do mouse.
  - O cartão entra em `st.blocked`, para o clique nele não cair no céu.
- **De perto,** entre 16× e 28× (`THIN`), a figura recua e dá lugar aos planetas.
- **Profundidade:** nada gira. Os anéis se inclinam um pouco com o mouse, e quem está na frente anda mais (`DEEP`).
- **Esc:** em dois passos. O primeiro fecha o cartão; o segundo volta à câmera guardada antes de 6× (`back`).
- **Sem asset na web:** `Store::has_asset` decide entre o ícone e as iniciais.

## Céu em profundidade (`depth.rs`)

- **Altura (z, 0–1):** guias com time de cada Resonator (`TeamRec.guides`), pela raiz da fração do maior, para os do meio não sumirem. Sem guias na biblioteca, vale a raridade (5★ = 1; 4★ = 0,35), e a dica do botão de ângulo diz qual das duas está valendo. Cada constelação fica inteira na média dos membros. O cálculo está em `Synergy.height`.
- **Inclinar:** arrastar com o botão direito no vazio, até 55° (`MAX_TILT`). Só vale no Céu e em Elementos; nos outros arranjos o alvo volta a 0.
- **Nivelar:** clique direito sem arrastar, Esc (quando não há estrela em foco) ou o botão do ângulo ao lado do zoom.
- **Projeção:** acontece depois das órbitas, do voo e da câmera presa. A projeção de cada estrela é uma perspectiva em volta do centro do quadro: o alto do plano recua, e a altura z·12% da altura do quadro sobe no eixo inclinado. O tamanho da estrela segue a escala da perspectiva. Como tudo que vem depois (teia, constelações, rótulos, hit-test) lê `screen` já projetado, clicar acerta a estrela que se vê.
  - O que fica no chão (trilhos das órbitas, singularidade, buraco negro) passa por `foot`, com altura 0.
  - Inclinado, cada estrela ganha uma haste do pé no plano até ela.
- **Paralaxe:** segue a velocidade do pan, não a posição. Uma mola empurra pelo arrasto e o atrito traz de volta, então parado o deslocamento é zero.
- **Reduzir movimento:** sem paralaxe; a inclinação troca direto.

## Quem está em cena (`cast.rs`, `figure.rs`, `gpu/dust.rs`)

Quem está em cena mora na própria estrela: o aro dela se abre com o mesmo retrato redondo da ficha. As vizinhas dão espaço (`apart`). `cast.rs` decide quem está em cena, `figure.rs` pinta o retrato e cuida do voo até a ficha, e `gpu/dust.rs` tem o shader da poeira dos emblemas.

- **Em foco:** quem você selecionou. **Na constelação em cena:** quem está sob o mouse.
- **Protagonista:** sem ninguém em foco, o Céu escolhe alguém a cada visita (`choose`), pelo primeiro motivo com alguém: chegou na sua conta, está nos seus desejos e em banner, estreia, em banner, a última ficha aberta, a chegada mais recente. A legenda diz qual foi. Empate muda a cada visita. Qualquer gesto fora do aro o fecha.
- **O aro é um dado:** os seis pedaços são a sequência, acesos até onde você tem.
- **Ninguém fica em cena sem você pedir:** soltar alguém, sair do sistema ou voltar da ficha fecha o aro pelo mesmo caminho por onde ele se abriu, e a estrela responde com uma onda.
- **O tempo é do aro:** cada um guarda o quanto já se abriu, e não a hora em que começou. Um quadro lento o atrasa em vez de fazê-lo pular, e trocar no meio continua de onde está.
- **Até a ficha:** o ícone redondo sai do aro (`depart`) e pousa no avatar da página (`land`, `seat`). O avatar é o próprio ícone que voa. Ao voltar, ele encolhe até a estrela. De dentro do sistema, o ícone não voa: a cena viva da pessoa é a mesma nas duas telas, e só a câmera anda (`scene.rs`). Quem não tem cena leva a arte de corpo até a direita da ficha, e volta pelo mesmo caminho.
- **A roda no aro** (ou na legenda dele) entra sempre no sistema dessa pessoa.
- **Desligar:** "Personagem na estrela", no menu do céu. Fica o retrato pequeno, com o nome.

## Pintura na GPU e custo

- **`gpu.rs`:** shaders próprios pelo `egui_glow::CallbackFn`, o mesmo código no OpenGL e no WebGL2.
  - **Nebulosas por elemento:** ruído fractal com domínio torcido.
  - **Bloom das estrelas:** núcleo, halo e raios numa chamada aditiva.
  - **Sem GPU** (WebGL1, shader que não compila), volta sozinho às malhas.
- **Animações de ambiente** pedem quadros por `motion::ambient`: um quarto dos quadros fora de foco, nenhum com a janela minimizada.
- **Medidor F3:** quadros/s, CPU por quadro, texturas e memória.
  - **Trechos:** `perf::span` e `perf::Laps` medem partes do quadro, em média móvel, só com o medidor aberto.
  - **Céu:** o `canvas` do Céu está dividido em voltas (fundo, câmera, arranjos, órbitas, constelações, estrelas, rótulos…).
  - **Web:** os números também ficam em `window.__tethysPerf` (JSON), para conferir sem ler o canvas.

### Linha de base (2026-12-13, web, 1440×900, arrastando o céu)

| Build | CPU/quadro total | Céu (`canvas`) | Maior trecho |
|---|---|---|---|
| release, arranjos 1–4 | 2,3–2,9 ms (máx 4,1) | 0,9–1,1 ms | órbitas + constelações, 0,6–0,8 ms |
| release, zoom 8× | 3,5 ms (máx 6,0) | 1,2 ms | — |
| dev | 16 ms | 1,5 ms | figuras e traço, 0,4 ms; trilhos, 0,3 ms |

- **O Céu não é o gargalo.** No mesmo build dev, a tela Novidades (só texto) custa igual (18 ms). O resto do quadro é a base do egui: texto, layout e tesselação. Em release, isso fica em cerca de 2 ms.
- **Decisão:** reescrever estrelas e linhas na GPU não foi feito, porque não pagaria o trabalho. Antes de otimizar, meça com o F3.

### Medição de 2026-12-24 (web, release, 1440×900, parado)

| Arranjo | CPU/quadro total | Céu (`canvas`) |
|---|---|---|
| Céu, constelações | 2,1 ms | 0,8 ms |
| Galáxia | 2,9 ms (máx 4,1) | 1,2 ms |
| Convocações | 1,5 ms | 0,3 ms |

A meta do `canvas` é 1,5 ms.

## Galáxia (`fib.rs`, `disk.rs`, `gpu/stars.rs`, `fib_view.rs`, `fib_paint.rs`)

O segundo desenho do Céu: seletor "Constelações · Galáxia" ao lado das lentes, ou tecla O. O app sempre abre nas constelações: a Galáxia (`SkyState::galaxy`) dura até fechar e vale só no Céu. As partes não se misturam: `fib.rs` faz a conta (lugares, gravidade, ondas, câmera) e não sabe desenhar; `disk.rs` pinta a galáxia; `fib_paint.rs` desenha o que está nela; `fib_view.rs` liga os gestos, a entrada, a saída e o resto do app.

- **A galáxia:** uma imagem nossa (`assets/sky/galaxia.webp`), com os braços na espiral áurea. O shader que a desenha está ao lado (`galaxia.html`). No app ela é uma malha em anéis deitada no plano, então se curva com as ondas, encolhe com o puxão e se desenrola na entrada.
- **As estrelas:** 16 mil pontos na placa de vídeo (6 mil no celular), com altura e a cor do lugar da imagem em que estão. Sem GPU, fica só a imagem.
- **Lugares:** cada Resonator fica a um ângulo áureo do anterior, do centro para a borda, com a área dividida pelo tamanho dos retratos (`seats`). Quem entra no buraco negro ou sai pelo filtro deixa o lugar vazio, e ninguém anda.
- **Peso:** o da lente. Em Times, os guias oficiais com time de cada Resonator; empate por raridade e depois lançamento. Quanto mais peso, mais perto do centro e maior o retrato. Sem guias na biblioteca, vale raridade e lançamento, e o rodapé diz qual está valendo.
- **O trilho manda:** cada estrela tem um lugar, e a gravidade só mexe no desvio em volta dele.
- **Em foco, ninguém sai do lugar.** Fios de luz ligam a escolhida a quem joga com ela (`Synergy.edges`), mais grossos quanto mais guias em comum; os principais mostram "N guias". Com o mouse em cima, os fios já aparecem.
- **Giro:** a galáxia inteira, uma volta a cada 10 minutos a 1× (`TOUR`). A camada Órbitas e a velocidade mandam nele (`Fib::drive`). Ela espera com o mouse em alguém.
- **Câmera:** em perspectiva, em repouso a 52°. De carona numa estrela, ela anda **presa** a ela, e só a diferença na troca vira viagem. Uma mola perseguindo a estrela a perdia de vista no zoom de perto. As distâncias ficam no plano da galáxia; a tela só entra na projeção (`View`).
- **Gestos:** o alvo é decidido quando o botão desce, porque a galáxia gira e meio segundo depois já é outra estrela que está ali.

  | Alvo | Clique | Arrastar ou segurar | Roda | Duplo clique |
  |---|---|---|---|---|
  | Estrela | liga os fios de quem joga com ela | puxa e arremessa; no buraco negro, entra | aproxima; com ela escolhida, vai até o sistema dela | abre a ficha |
  | Buraco negro | minijogos | segurar puxa a galáxia | atravessa até as constelações | devolve todas |
  | Ponto do disco | devolve | gira | zoom | — |
  | Vazio | solta o foco | gira e inclina | zoom | enquadra |

- **O disco é o das constelações:** `swallowed` (uma estrela) e `eaten` (a constelação inteira). Devolver uma estrela de uma constelação engolida deixa as outras no disco.
- **Entrada e saída:** o quadro das constelações é desenhado por baixo enquanto a noite da Galáxia não cobre tudo (`Under`). A entrada inteira toca uma vez por dia (`galaxy_day`). Na volta, a câmera e as constelações estão como estavam.
- **Camadas:** Órbitas, Buraco negro, Céu vivo, Meteoros, Banners, Névoa, Em alta, Favoritos e Meus times. Sem Buraco negro (`Fib::shut`), ele não puxa nem guarda ninguém, e o centro é o miolo da galáxia. As outras repetiriam em linhas o que a posição já diz.
- **Reduzir movimento:** sem entrada, órbita, ondas ou mergulho. Clicar e arrastar continuam valendo.
- **Celular:** câmera de cima, com rosto só nos 14 de mais peso (`SMALL_FACES`) até você aproximar.

### Teste com o Céu inteiro (`palco.rs`)

Roda quadros de verdade, sem janela, com a biblioteca real e um mouse simulado. Pede uma **cópia** da pasta de dados, porque o Céu grava preferências nela:

```
TETHYS_PALCO=<cópia da pasta de dados> cargo test -p tethys-app palco -- --ignored
```

A cópia leva o `tethys.db` e o `banners.json`. Sem a agenda na pasta, o teste para e avisa: baixá-la na hora faria o resultado depender da rede.

## Buraco negro

É um só, no centro do Céu. Com as Órbitas, é em volta dele que tudo gira. Com a camada **Buraco negro** ligada, ele também engole:

- **Arraste** uma constelação até ele e ela entra inteira, em fila, na ordem das linhas. **Com Ctrl**, vai só a estrela que você pegou. Em Elementos, uma estrela de cada vez. Quem entra é esticado, e o buraco solta dois jatos.
- **Clique** num ponto do disco para devolver. **Duplo clique** no buraco devolve tudo, com onda de choque. **Um clique** abre os minijogos.
- Com ele ligado, as estrelas próximas sofrem uma **lente fraca** e um leve arrasto em volta dele.
- Passar o mouse acende os nomes de quem está no disco.
- **B** liga a lente gravitacional no cursor.
