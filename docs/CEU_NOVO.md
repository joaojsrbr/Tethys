# O novo Céu do Tethys

> **Proposta, esperando aprovação** (2026-12-23). Nada daqui foi implementado.
> Substitui a proposta da Maré, que só tratava das convocações. Esta trata do Céu inteiro: a ideia e a animação.
> Acrescentado depois da primeira versão: a gravidade única (parte 5) e a órbita de Fibonacci (parte 6).

## O que está errado hoje

Olhei o Céu rodando, nos 4 arranjos e com uma estrela em foco:

1. **Não tem ninguém no céu.** É a primeira tela de um app sobre 63 personagens, e ela mostra pontos de 4 px. Mesmo com alguém selecionado, o rosto é um círculo de 40 px no cartão do canto.
2. **Nada diz para onde olhar.** Ao abrir, tudo tem o mesmo peso.
3. **Os 4 arranjos parecem 4 gráficos**, e não o mesmo lugar visto de outro jeito.
4. **São 17 camadas para ligar e desligar**, mais o trilho de instrumentos, a legenda, o cartão, o zoom e o Observatório, que repete o menu de camadas.
5. **A animação é sempre a mesma:** pontos indo de um lugar a outro. Nenhum momento fica na memória.
6. **A gravidade é de mentira.** O céu gira inteiro com um ângulo só, como um disco, e nenhuma estrela pesa mais que outra.

## A ideia

**Cada estrela é um Resonator feito de poeira. O céu desenha quem você olha.**

A poeira que hoje é só fundo vira a matéria de tudo. Ela se junta e forma o personagem de corpo inteiro, com a arte oficial. Quando você olha para outro lugar, ele se desfaz e volta a ser estrela. O emblema da região, a linha do tempo e as suas convocações são feitos da mesma poeira.

É uma técnica só, usada em todo lugar. Isso dá identidade ao Céu e evita uma coleção de efeitos soltos.

**Já testei se funciona**, num protótipo fora do app. Com a arte da Anna, a poeira gira, junta, o rosto aparece e vira a arte de verdade. Falta acertar as laterais, onde o corte da imagem ainda se nota.

## Como é usar

### 1. Você abre o app e alguém aparece

```
┌────────────────────────────────────────────────────────────────┐
│  Céu   Tempo   Elementos   Convocações                 ⌕    ☰  │
│                                                                │
│      ·  ✦  ·                              ░░▒▒▒▒░░             │
│    ·  Rinascita ·                       ░▒▓██████▓▒░           │
│         ·                               ▒▓  arte de  ▓▒        │
│  ·            · ✦ ·                     ▓█   corpo   █▓        │
│        ·     Huanglong                  ▓█  inteiro  █▓        │
│    ✦ ·          ·                       ░▒▓████████▓▒░         │
│   Lahai-Roi  ·       ·                    ░ ▒ ░ ▒ ░            │
│                                                                │
│   ANNA                                                         │
│   Chegou na sua conta desde a última visita                    │
└────────────────────────────────────────────────────────────────┘
```

A cada visita, o Céu escolhe um protagonista e **diz por quê**. Vale o primeiro motivo que existir nos seus dados:

1. chegou na sua conta desde a última visita;
2. está nos seus desejos e em banner agora;
3. é novo no jogo, desde o último sync;
4. está em banner agora;
5. foi a última ficha que você abriu;
6. é o mais recente da biblioteca.

Se houver empate, muda a cada visita. Enter ou clique abre a ficha. Qualquer outro gesto o devolve ao céu.

### 2. Um gesto só, três alturas

Rolar a roda do mouse atravessa o Céu inteiro. Cada altura é uma cena composa, e não o mesmo mapa ampliado.

| Altura | O que se vê | O que o mouse faz |
|---|---|---|
| **Céu** | As constelações, cada uma com o emblema em poeira. Só a estrela-guia de cada uma tem rosto; as outras são luz | Passar numa constelação acende o emblema e mostra os rostos de todos |
| **Constelação** | O emblema toma o fundo e os membros viram retratos grandes, com nome | Passar em alguém junta a poeira ao lado e forma a figura |
| **Resonator** | A arte de corpo inteiro no centro, com sequência, habilidades, armas e time em órbita | O que o zoom infinito já faz hoje, agora em volta da personagem e não de um círculo |

A poeira segue **a roda, não um relógio**: se você rola devagar, ela junta devagar; se volta, ela se desfaz. Nada para esperar.

### 3. Quatro arranjos, o mesmo lugar

Na troca, o céu inteiro vira poeira, corre para as novas posições e se refaz.

- **Céu:** gira de dois jeitos, à sua escolha: em **constelações**, como acima, ou em **órbita de Fibonacci** (parte 6).
- **Tempo:** a linha achatada vira um **corredor em profundidade**. Cada versão do jogo é um portal, com quem chegou nela dos dois lados. Rolar é andar no tempo, e hoje fica no fim. Absorve a Máquina do tempo e o Big Bang, que respondem à mesma pergunta.
- **Elementos:** seis **climas**. A poeira de cada um se comporta como o elemento:

  | Glacio | Fusion | Electro | Aero | Spectro | Havoc |
  |---|---|---|---|---|---|
  | cristais que caem devagar | brasas que sobem | saltos em arco | redemoinho | raios retos | puxada para dentro |

  O mesmo comportamento vale quando a figura daquele personagem se forma, em qualquer tela.
- **Convocações:** a sua história. Cada 5★ sobe da poeira com o retrato, na ordem em que veio. **Quanto menos tiros custou, mais alto ela fica**, e quem veio garantida pelo 50/50 perdido leva essa marca. ▶ toca tudo em sequência, com o contador de tiros. É aqui que entra a ideia do vídeo que você mandou.

### 4. Quatro lentes no lugar de 17 camadas

Uma lente por vez, cada uma com uma pergunta. Com uma estrela em foco, a lente responde sobre ela; sem foco, sobre o céu todo.

| Lente | Pergunta | Camadas que ela junta |
|---|---|---|
| **Times** | Quem joga junto? | Sinergia, Equipe, Outros times |
| **Meus** | O que eu tenho? | Névoa, Meus times, Favoritos, Meteoros |
| **Agora** | O que está acontecendo? | Banners, Em alta, mais o Poço dos desejos |
| **Preparo** | O que preciso para montar? | Armas, Mesma build, Farm em comum, Cinturão |

Constelações, Céu vivo e Órbitas deixam de ser opção: são o próprio Céu. A velocidade do giro (1×, 2×, 4×) vai para o menu ☰, e "Reduzir movimento" continua parando as órbitas.

### 5. Uma gravidade só, em que peso é dado

Hoje existem três gravidades que não se conhecem:

| Hoje | O problema |
|---|---|
| **Órbitas** | É um giro calculado, com o mesmo ângulo para todos. As sobreposições são corrigidas a empurrões, a cada quadro |
| **Molas da sinergia** | Só existem no arranjo Céu, ao arrastar alguém ou quando chega uma 5★ nova. Todos têm o mesmo peso, e elas desligam com o buraco negro ligado |
| **Buraco negro** | Só desloca os pontos na tela, sem conversar com as outras duas |

Elas viram um motor só, que vale em todos os arranjos. A regra central: **cada estrela tem um peso, e o peso vem dos seus dados.** Trocar a lente troca quem pesa, e o céu se rearruma sozinho.

| Lente | Quem pesa mais | Com uma estrela em foco |
|---|---|---|
| Nenhuma | Quem tem mais guias oficiais com time | Quem mais divide guias com ela |
| **Times** | Quem mais aparece nos times dos outros | Quem mais divide guias com ela |
| **Meus** | Quem você tem, por número de cópias. Quem falta fica leve e apagado | O mesmo |
| **Agora** | Quem está em banner, depois quem vem, depois quem ganhou guias | O mesmo |
| **Preparo** | Quem gasta os materiais dos seus planos de farm | Quem divide materiais com ela |

Empates se resolvem por guias, depois raridade, depois lançamento. Em constelações, as regiões ficam onde estão: o peso muda o tamanho, o brilho e quem fica mais perto da estrela-guia. Na órbita de Fibonacci, ele decide o lugar de cada um.

**O que você sente na mão:**

| Você | O céu |
|---|---|
| Passa o mouse em alguém | O anel ou a constelação dela para, e quem joga junto se inclina na direção dela. Ao sair, o anel acelera de leve até recuperar o atraso |
| Arrasta uma estrela | A constelação vem atrás. As pesadas resistem, as leves vêm fácil |
| Solta com velocidade | Ela é arremessada, faz a curva em volta de quem pesa e volta ao lugar em cerca de 2 s |
| Escolhe alguém | Essa estrela vira a mais pesada, e a lente decide quem chega perto. Sem lente, é quem joga com ela |
| Liga o buraco negro | Ele puxa de verdade: quem está perto desvia, quem está longe quase não sente |
| Tira uma 5★ nova | Ela cai do alto, e a chegada balança os vizinhos |

**A poeira também cai.** Os grãos giram em volta de quem pesa e se juntam ali. Dá para ver o peso pelo brilho em volta da estrela, sem número nem legenda.

**O mapa nunca se bagunça.** Gravidade livre entre 63 corpos vira caos em minutos. Aqui cada estrela tem um trilho fixo, e a gravidade só mexe no desvio em volta dele. Tudo sempre volta. Com todos no trilho, só o giro continua e o cálculo da gravidade desliga, como já é hoje.

### 6. A órbita de Fibonacci

Um segundo jeito de girar o Céu, ao lado das constelações. Alterna no seletor embaixo de "Céu" ou na tecla O, e o app lembra o último usado.

**Quem mais pesa fica no centro.** Os outros se distribuem em anéis, do mais pesado para o mais leve, e tanto os lugares quanto as voltas seguem Fibonacci:

| Anel, de dentro para fora | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|
| **Lugares** | 2 | 3 | 5 | 8 | 13 | 21 | 34 |
| **Voltas por ciclo** | 21 | 13 | 8 | 5 | 3 | 2 | 1 |

É a mesma sequência nos dois sentidos. Dentro de cada anel, as estrelas são espaçadas pelo ângulo áureo (137,5°), o mesmo das sementes do girassol.

- **Perto do centro gira mais rápido,** como numa órbita de verdade. A dica do Céu já diz isso hoje, mas não é o que o app faz.
- **A cada ciclo de 8 minutos tudo volta ao ponto de partida,** porque todos os anéis completam voltas inteiras.
- **Responde a uma pergunta:** quem importa mais? É só ler do centro para fora. Com a lente trocada, a pergunta muda e os anéis se refazem.
- **Todos têm rosto.** O retrato é grande no centro e diminui até o anel de fora.
- **Sobra lugar para quem vem.** Com 63 personagens, o último anel tem 10 dos 34 lugares ocupados. Depois de 87, abre-se um anel de 55.
- **As constelações não somem:** passar o mouse em alguém acende os outros da mesma região, onde estiverem.
- **As três alturas continuam.** De perto, a tela fica com o centro e os três primeiros anéis. Mais perto ainda, é o Resonator.

**Por que resolve um problema antigo.** Cada constelação já teve a sua própria velocidade, mas as de dentro alcançavam e atravessavam as de fora. Por isso o céu passou a girar como um disco. Com um anel por distância, ninguém cruza com ninguém.

**Testado fora do app,** com os 63 retratos e os guias de verdade:

- numa volta completa, a menor distância entre os centros de duas estrelas foi 46 px, exatamente o vão entre os anéis. O maior par de retratos precisa de 41 px;
- com a Carlotta no centro, os parceiros dela ocuparam os anéis de dentro;
- na troca de centro, os retratos passaram uns por cima dos outros por cerca de 1,2 s. **Correção prevista:** quem muda de anel vira luz no caminho e volta a ter rosto ao chegar.

### 7. A interface sai da frente

Parado, o Céu mostra só os arranjos, a busca, o menu e a legenda do protagonista. O resto aparece quando o mouse se mexe.

| Hoje | Vai para |
|---|---|
| Observatório, na barra lateral | Sai: repete o menu de camadas |
| Trilho de instrumentos | Sai; cada item vai para um dos lugares abaixo |
| Astrolábio | Lente Times, com uma estrela em foco |
| Céu dividido | **Sai:** a lente Meus responde à mesma pergunta |
| Cartão do céu e Copiar link | Um botão só, "Compartilhar" |
| Modo cinema | Vira o descanso: depois de 2 min parado, os protagonistas se alternam |
| Buraco negro e os dois minijogos | Menu ☰, em "Brincar" |

Inclinar, Laço, comparação, passeio e busca continuam como estão. Links antigos com `camadas=` abrem na lente equivalente.

## As animações

| Momento | O que acontece | Duração |
|---|---|---|
| Primeira abertura do dia | O céu acende e a poeira forma o protagonista | 2,4 s |
| Outras aberturas | O mesmo, já começando na metade | 0,9 s |
| Mouse numa estrela | A luz cresce e o rosto aparece | 0,18 s |
| Estrela em foco | A figura se forma com o jeito do elemento; a anterior se desfaz | 0,9 s |
| Mudar de altura | A poeira segue a roda | a da sua mão |
| Trocar de arranjo | Tudo vira poeira, corre e se refaz | 1,2 s |
| Constelações ↔ Fibonacci | Cada estrela solta da constelação e cai no seu anel, começando pelas pesadas. Na volta, o inverso | 1,2 s |
| Trocar de lente | Uma onda sai do foco e acende quem responde à pergunta. Os pesos mudam e o céu se rearruma | 0,4 s, mais até 2 s para assentar |
| Arremessar uma estrela | Curva em volta de quem pesa e volta ao trilho | cerca de 2 s |
| Abrir a ficha | A figura voa e **vira** a arte da ficha, sem corte | 0,7 s |
| Voltar ao Céu | O caminho inverso, sempre, venha de onde vier | 0,6 s |
| 5★ nova na conta | Cai do alto, balança os vizinhos e se forma da poeira no lugar dela, uma única vez | 2,4 s |

Regras para todas:

- **Nada bloqueia.** Clique, tecla ou roda no meio da animação valem na hora, a partir de onde ela está.
- **Uma figura por vez,** mais a que está saindo. É o que mantém o olhar num lugar só.
- **Reduzir movimento:** a arte aparece numa transição simples de 0,15 s, sem poeira viajando. Os anéis ficam parados, sem gravidade, e a troca de lugar é direta.

## Quando falta dado

| Situação | O que aparece |
|---|---|
| Personagem sem arte de corpo (1 dos 63 hoje) | O retrato, formado do mesmo jeito |
| Sem histórico de convocações | Convocações e a lente Meus dizem o que importar. O protagonista usa os outros motivos |
| Sem agenda de banners, ou agenda vencida | A lente Agora diz até quando a agenda vai. O motivo "em banner" não é usado |
| 4★ e Rover no Tempo | Ficam no começo do corredor, com o aviso "sem data de chegada" que já existe |
| Sem guias (comum na web) | O peso vem da raridade e do lançamento, e a legenda diz isso |
| Lente sem dado para pesar | O céu mantém os pesos de antes e a lente diz o que falta |
| Biblioteca vazia | Só a poeira e o botão de baixar os dados |
| Sem GPU compatível | A arte aparece com transição simples. Nada quebra |

## Custo e riscos

- **Desempenho.** A placa calcula cada grão sozinha, então o processador quase não trabalha. No teste, 86 mil grãos a 1440×900 custaram cerca de 0,1 ms numa RX 7600. **Não medi em vídeo integrado nem em celular.** Por isso a quantidade começa em 40 mil, cai para 15 mil em tela pequena e diminui sozinha se o quadro atrasar.
- **Custo da gravidade.** No teste, em JavaScript, cada passo com as 63 estrelas levou 0,17 ms, e são dois passos por quadro. O Céu inteiro gasta hoje cerca de 1 ms por quadro; a meta é ficar abaixo de 1,5 ms no F3. A poeira reage só às 16 estrelas mais pesadas.
- **Fibonacci no celular.** Em 390 px de largura, os anéis ficam a 19 px um do outro, apertado para retratos. Lá só o centro e os três primeiros anéis têm rosto; os outros são luz até você aproximar.
- **Trocar a gravidade mexe no que já funciona.** A separação de hoje continua como rede de segurança. Testes automáticos conferem que ninguém se sobrepõe num ciclo inteiro, que toda estrela volta ao trilho e que o movimento nunca cresce sozinho.
- **Nitidez.** A arte tem 524×720. Em monitor 1440p ela seria esticada e ficaria mole. A figura terá um teto de altura, e a poeira completa o resto da cena.
- **Corte da arte.** Ela termina na cintura. A borda de baixo e as laterais se desfazem em poeira, para o corte não aparecer.
- **Muita coisa sai do lugar.** Quem já usa vai procurar as camadas. Na primeira abertura, o menu de lentes mostra onde cada uma foi parar.
- **Há mudanças abertas de outra sessão** em `sky.rs`, `canvas.rs` e `hud.rs`. A implementação só começa depois do commit delas.

## Etapas

Cada uma termina com o app funcionando, um commit e a medição no F3.

1. **A poeira e o protagonista.** Abertura, foco, abrir a ficha e voltar, no arranjo Céu que existe hoje. **Paro aqui para você ver no app.** Se a ideia não convencer rodando de verdade, o resto não é feito.
2. **A gravidade e a órbita de Fibonacci.** O motor único, com o peso vindo dos guias e de quem está em foco, e a poeira caindo em quem pesa. **Paro aqui também.**
3. **As três alturas.** A cena da constelação e a personagem no centro do zoom infinito.
4. **As lentes e a limpeza.** As 17 camadas viram 4, cada lente passa a mudar os pesos, e o trilho e o Observatório saem.
5. **Os arranjos.** Climas, corredor do tempo, Convocações e a troca entre eles.
6. **O descanso e o celular.** Rodízio de protagonistas, toque, `SKY.md` atualizado e código antigo removido.

## Decisões que dependem de você

Se aprovar sem comentar, sigo com o que está escrito. As que mais mudam o app:

1. **Tirar o Céu dividido** e juntar a Máquina do tempo ao arranjo Tempo.
2. **Trocar as 17 camadas por 4 lentes**, uma de cada vez. Hoje dá para combinar várias.
3. **Esconder os controles** com o mouse parado.
4. **Abrir em constelações** na primeira vez, com Fibonacci a um toque. Se preferir, Fibonacci vira o padrão.
