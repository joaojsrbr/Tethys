# O novo Céu do Tethys

> **Proposta, esperando aprovação** (2026-12-23). Nada daqui foi implementado.
> Substitui a proposta da Maré, que só tratava das convocações. Esta trata do Céu inteiro: a ideia e a animação.

## O que está errado hoje

Olhei o Céu rodando, nos 4 arranjos e com uma estrela em foco:

1. **Não tem ninguém no céu.** É a primeira tela de um app sobre 63 personagens, e ela mostra pontos de 4 px. Mesmo com alguém selecionado, o rosto é um círculo de 40 px no cartão do canto.
2. **Nada diz para onde olhar.** Ao abrir, tudo tem o mesmo peso.
3. **Os 4 arranjos parecem 4 gráficos**, e não o mesmo lugar visto de outro jeito.
4. **São 17 camadas para ligar e desligar**, mais o trilho de instrumentos, a legenda, o cartão, o zoom e o Observatório, que repete o menu de camadas.
5. **A animação é sempre a mesma:** pontos indo de um lugar a outro. Nenhum momento fica na memória.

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

- **Céu:** as constelações, como acima.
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

Constelações, Céu vivo e Órbitas deixam de ser opção: são o próprio Céu. "Reduzir movimento" continua parando as órbitas.

### 5. A interface sai da frente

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
| Trocar de lente | Uma onda sai do foco e acende quem responde à pergunta | 0,4 s |
| Abrir a ficha | A figura voa e **vira** a arte da ficha, sem corte | 0,7 s |
| Voltar ao Céu | O caminho inverso, sempre, venha de onde vier | 0,6 s |
| 5★ nova na conta | Ela se forma no lugar dela, uma única vez | 2,4 s |

Regras para todas:

- **Nada bloqueia.** Clique, tecla ou roda no meio da animação valem na hora, a partir de onde ela está.
- **Uma figura por vez,** mais a que está saindo. É o que mantém o olhar num lugar só.
- **Reduzir movimento:** a arte aparece numa transição simples de 0,15 s, sem poeira viajando.

## Quando falta dado

| Situação | O que aparece |
|---|---|
| Personagem sem arte de corpo (1 dos 63 hoje) | O retrato, formado do mesmo jeito |
| Sem histórico de convocações | Convocações e a lente Meus dizem o que importar. O protagonista usa os outros motivos |
| Sem agenda de banners, ou agenda vencida | A lente Agora diz até quando a agenda vai. O motivo "em banner" não é usado |
| 4★ e Rover no Tempo | Ficam no começo do corredor, com o aviso "sem data de chegada" que já existe |
| Biblioteca vazia | Só a poeira e o botão de baixar os dados |
| Sem GPU compatível | A arte aparece com transição simples. Nada quebra |

## Custo e riscos

- **Desempenho.** A placa calcula cada grão sozinha, então o processador quase não trabalha. No teste, 86 mil grãos a 1440×900 custaram cerca de 0,1 ms numa RX 7600. **Não medi em vídeo integrado nem em celular.** Por isso a quantidade começa em 40 mil, cai para 15 mil em tela pequena e diminui sozinha se o quadro atrasar.
- **Nitidez.** A arte tem 524×720. Em monitor 1440p ela seria esticada e ficaria mole. A figura terá um teto de altura, e a poeira completa o resto da cena.
- **Corte da arte.** Ela termina na cintura. A borda de baixo e as laterais se desfazem em poeira, para o corte não aparecer.
- **Muita coisa sai do lugar.** Quem já usa vai procurar as camadas. Na primeira abertura, o menu de lentes mostra onde cada uma foi parar.
- **Há mudanças abertas de outra sessão** em `sky.rs`, `canvas.rs` e `hud.rs`. A implementação só começa depois do commit delas.

## Etapas

Cada uma termina com o app funcionando, um commit e a medição no F3.

1. **A poeira e o protagonista.** Abertura, foco, abrir a ficha e voltar, no arranjo Céu que existe hoje. **Paro aqui para você ver no app.** Se a ideia não convencer rodando de verdade, o resto não é feito.
2. **As três alturas.** A cena da constelação e a personagem no centro do zoom infinito.
3. **As lentes e a limpeza.** As 17 camadas viram 4, e o trilho e o Observatório saem.
4. **Os arranjos.** Climas, corredor do tempo, Convocações e a troca entre eles.
5. **O descanso e o celular.** Rodízio de protagonistas, toque, `SKY.md` atualizado e código antigo removido.

## Decisões que dependem de você

Se aprovar sem comentar, sigo com o que está escrito. As que mais mudam o app:

1. **Tirar o Céu dividido** e juntar a Máquina do tempo ao arranjo Tempo.
2. **Trocar as 17 camadas por 4 lentes**, uma de cada vez. Hoje dá para combinar várias.
3. **Esconder os controles** com o mouse parado.
