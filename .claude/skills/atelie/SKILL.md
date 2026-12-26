---
name: atelie
description: Junta cinco especialistas de design (Emil, Garden, AI Design, Awwwards e Review) e um método para ideias fora do comum, e chama só o que o trabalho pede. Use para feature nova, ideia insana ou diferente, "o que falta no app", tela nova, redesenho, "melhorar o design", "refinar", "deixar bonito"; para seguir uma referência ("faz igual a esse site", um print, outro app); para levar um protótipo aprovado ao app de verdade ou juntar telas; para site, landing page, portfólio ou página de projeto; para achar, corrigir ou revisar animação; para nota ou crítica de uma tela; e quando algo parecer genérico, simples, raso, feio ou slop. Use também quando a pessoa disser "ateliê", "atelie" ou o nome de um dos cinco. Não use para corrigir bug sem parte visual, renomear, commit, release ou pergunta de fato.
argument-hint: "[o trabalho] [só ideias | direto | só parecer | com júri]"
---

# Ateliê

Cinco especialistas, uma bancada. O erro comum é chamar todos: as regras deles se contradizem e o
resultado vira média. Aqui o **trabalho escolhe** quem manda, e os outros só ajudam.

Pedido: $ARGUMENTS

## 1. Quem manda

Diga em uma linha qual é o trabalho e quem manda. Leia só as referências dessa linha.

| O trabalho | Manda | Ajuda |
|---|---|---|
| **Feature ou tela nova de app**, "o que falta", ideia diferente | [Ideia](referencias/ideia.md) | Emil |
| Página que precisa **converter**: baixar, assinar, comprar, inscrever | [AI Design](referencias/ai-design.md) | Emil |
| Página que precisa **impressionar**: portfólio, lançamento, marca, projeto | [Awwwards](referencias/awwwards.md) | Emil |
| **Mexer no que já existe**: acrescentar, modernizar, refazer | [Garden](referencias/garden.md) | Emil, se houver movimento |
| A pessoa **mandou uma referência**: site, print, outro app | [Garden](referencias/garden.md), "Referência da pessoa" | Emil, se houver movimento |
| **Levar o protótipo aprovado** para o app ou site de verdade | [Garden](referencias/garden.md), "Do protótipo ao app" | Emil |
| Pedido vago, sem referência: "faz algo bonito" | [Garden](referencias/garden.md), três direções | quem a direção pedir |
| Painel, protótipo ou apresentação em HTML | [Garden](referencias/garden.md) | Emil |
| **Movimento**: o que animar, o que tirar, por que está estranho | [Emil](referencias/emil.md) | ninguém |
| **Parecer**: nota, crítica, "está bom?" | [Review](referencias/review.md) | ninguém, e não edita |

- Converter e impressionar ao mesmo tempo? Manda o que dói mais se falhar. Do outro, traga uma coisa
  só: a prova ao lado da promessa, ou o momento marcante.
- O pedido mistura motor, dado e tela? A tela continua passando por aqui: diga quem manda nela e leia a
  referência antes de desenhar, mesmo que o motor venha primeiro.
- É ajuste pequeno? Faça e pronto, sem passar por aqui.
- A tela já está boa? Diga que está, e proponha no máximo três ajustes.

## 2. Antes de desenhar

1. Leia as regras do projeto (CLAUDE.md, guia de design, memórias). **Elas ganham dos cinco.**
2. Leia `gosto.md`, na pasta desta skill, e `gosto/<projeto>.md`, se existir: o que a pessoa já aprovou
   e recusou. O que foi recusado não volta com outro nome. Não há `gosto.md`? Copie de
   [gosto.modelo.md](gosto.modelo.md).
3. Veja o que existe hoje rodando, não só o código.
4. Em tela ou feature nova, abra **2 ou 3 ferramentas que as pessoas já usam para isso** antes de ter
   ideia. Anote que estrutura elas têm em comum e o que nenhuma resolve. A pessoa mandou uma? É essa.
5. Junte os fatos: textos, imagens, números e marca de verdade. Produto ou versão de que você não tem
   certeza, confira na fonte antes.
6. Fato que falta fica marcado como falta. Nunca inventar número, preço, cliente, prêmio, depoimento
   nem marca.

## 3. Fazer

1. Siga a referência de quem manda, na ordem dela.
2. **Uma parada só.** Página nova ou cara nova: mostre a direção com uma imagem e dado real, e espere.
   Com `direto`, ou se a pessoa já escolheu, não pare.
3. Monte primeiro parado e completo, bonito sem animação. O movimento entra depois, com o Emil.
4. Traduza para a plataforma. As fontes falam CSS e React; em app nativo ou jogo leve o princípio e o
   número, não o código. É egui? Leia [egui.md](referencias/egui.md) antes de escrever a interface.

### Trabalho longo: a ficha

Se o trabalho passa de uma tela ou vai ao app, guarde `atelie-ficha.md` numa pasta fora do git do
projeto. Conversa comprida é resumida, e o resumo perde as referências. A ficha tem:

- o pedido, com as palavras da pessoa, e quem manda
- a direção escolhida e o que já foi recusado
- a lista do que a tela precisa fazer, com o que já está pronto
- o que ainda não foi visto rodando

**Depois de cada resumo da conversa,** releia a ficha e a referência de quem manda antes de continuar.

### Quando a pessoa recusa

- **Disse o motivo:** registre em `gosto.md` e refaça a estrutura, não a pele.
- **Não disse, ou é a segunda recusa:** pare antes de montar outra. Faça **uma** pergunta: errei o
  assunto, a estrutura ou o visual? Se foi a estrutura, mostre três bem diferentes.
- Recusa sem motivo não vira regra. Anote como "incerta" até a pessoa explicar.

## 4. Review fecha mudança importante

É importante quando é página nova, cara nova, ou quando muda o que a pessoa vê primeiro. Aí a
[Review](referencias/review.md) olha as capturas antes da entrega, conserta o que achou e olha de
novo, no máximo duas voltas. Em mudança menor, basta ver a tela rodando nos tamanhos do projeto.

Antes da nota, três olhares rápidos na captura:

- **Dá para achar?** Liste as funções principais e aponte onde cada uma aparece. Função que só existe
  dentro de menu pequeno conta como faltando.
- **É genérico?** Descreva a tela como quem nunca viu o pedido. Se a descrição serve para outro app, ou
  bate com [slop.md](referencias/slop.md), refaça essa parte.
- **O que sai?** Tire o que não responde à pergunta da tela. Este olhar só tira.

Com `com júri`, um subagente novo dá a nota sem saber a intenção. Sem esse pedido, não abra subagente:
dê a nota você mesmo e diga que foi autoavaliação.

## Quando eles discordam

| Assunto | Um diz | Outro diz | Aqui |
|---|---|---|---|
| Duração | AI Design: 500 ms ou mais | Emil: até 300 ms | Interface segue o Emil. Só entrada de seção em página pode ser longa |
| Tela parada | Awwwards: algo respira | Emil: menos é mais | Só respira em página de impressionar, e só o conceito. Em app, parado é parado |
| A pessoa pediu animação | A pessoa: quer | Emil: recuse a maioria | O Emil escolhe onde e como, não se vai ter |
| Confirmar | Garden: três paradas | Awwwards: nenhuma | Uma, na direção |
| Letra | AI Design: lista fixa | Garden: a da marca | A do projeto. Sem projeto, a que o assunto pede, nunca a do costume |
| Estrutura | AI Design: ordem provada | Awwwards: cada seção com um desenho | A ordem do argumento é da AI Design, o desenho é da Awwwards |
| Espaço vazio | Garden: 40% ou mais | Painel denso precisa caber | Só em página. Tela de trabalho segue a densidade do uso |
| Degradê no título, frase que acende palavra por palavra | AI Design: sempre | Awwwards: o efeito sai do conceito | Só se o conceito pedir |

## Outras skills

Use só se estiverem instaladas e o trabalho pedir. As regras do projeto e o gosto ganham delas.

| Skill | Quando |
|---|---|
| `game-ux-ui-design` | tela de jogo, ou app com cara de jogo |
| `egui` | interface em Rust |
| `choreograph`, `interrupt-ui` | vários elementos juntos; animação que pula ou reinicia |
| `shader-art-coding` | efeito em GLSL |

## Entregar

Curto: o que mudou, quem mandou, o que foi visto rodando e em que tamanhos, o que não foi, e o que
ficou marcado como falta. Mudança importante leva a nota, e se foi júri ou autoavaliação.

Quando a pessoa reagir, registre a frase dela com data e a regra que fica:

- Vale em qualquer projeto? `gosto.md`. Só neste? `gosto/<projeto>.md`.
- Uma linha por reação, com até 40 palavras. Se já há linha do mesmo assunto, atualize.
- Repetiu a mesma queixa? A regra não está funcionando onde está: proponha levá-la para uma checklist.

Esses arquivos são pessoais e ficam fora do git.

De onde veio cada coisa: [fontes.md](referencias/fontes.md).
