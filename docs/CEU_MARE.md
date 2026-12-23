# Maré: o mar embaixo do Céu

> **Proposta, esperando aprovação** (2026-12-23). Nada daqui foi implementado.
> Referência enviada: [log de convocações de @coffee_echo_ww](https://x.com/coffee_echo_ww/status/2135395838184894524).

## A ideia

Na mitologia, Tethys é uma deusa do mar, e o app só tem o céu. A proposta é dar a ele o mar.

**O céu mostra quem existe. O mar mostra o que você viveu.** Você rola para baixo, a câmera desce
do céu até a linha d'água, e ali estão as suas convocações. Cada tiro empurra a água, a onda
cresce com o pity e, na 5★, ela quebra e a estrela daquele Resonator sai do mar com o retrato.

A pergunta que ela responde: **como foi a minha sorte, e quem cada onda me trouxe?**

```
      ·        ✧                 ·      ✧               quem você não tem
  ·        ·          ·      ·        ·         ·       continua no céu, apagado

                                               ★ Anna
      ★ Hsin                                  ╱ ╲
     ╱ ╲                                     ╱   ╲
    ╱   ╲                                   ╱ re- ╲
   ╱ re- ╲        ★ Suoming   ★ Lily  ★ Jx ╱ trato ╲
  ╱ trato ╲      ╱▒╲         ╱▒╲     ╱▒╲  ╱         ╲
 ~~~~~6~~~~~~~~~~~68~~~~~~~~~~70~~~~~73~~~~~~2~~~~~~~~  linha d'água
      ░                                      ░          reflexo
  12 out          22 out     11 nov        21 dez
```

São os seus números reais. Em 21 de dezembro a Jianxin veio em 73 tiros e a Anna em 2, no mesmo
dia. Hoje, na espiral, isso são dois pontinhos quase juntos. No mar, seria a onda mais pesada do
mês seguida do salto mais alto da sua conta.

## O que aprendi com o exemplo, e o que faço diferente

O vídeo funciona por três motivos:

1. **A altura é a sorte.** Poucos tiros dão uma figura enorme; 75 tiros dão uma pequena. Dá para
   ler sem legenda.
2. **O retrato é o gráfico.** A arte do jogo é a própria barra.
3. **Cada 5★ tem um acontecimento.** O contador corre, uma lâmina de luz corta a tela e só
   depois o retrato abre. O fundo muda de cor junto.

Os três princípios entram. O desenho é outro, para o TETHYS ter a cara dele e não a do vídeo:

| No vídeo | Na Maré |
|---|---|
| Barbatana com o retrato | **Cauda de cometa**: a estrela do mapa na ponta, o retrato na cauda, que alarga até a água |
| Onda decorativa embaixo | **A onda é o pity**: sobe a cada tiro e quebra na 5★ |
| Tela separada | **O mesmo mapa**: são as mesmas estrelas, com seleção, busca, zoom e a ficha |
| Perdeu ou ganhou em texto | **O reflexo conta**: inteiro no 50/50 ganho, partido no perdido |

## Parte 1 · A Maré (substitui a espiral de Convocações, tecla 4)

**Cada coisa na tela é um dado:**

| O que se vê | O que mede |
|---|---|
| Altura do cometa | Sorte: quanto faltava para o pity máximo do banner |
| Crista da onda | Quantos tiros custou |
| Largura da onda | Os mesmos tiros, com uma largura mínima para dois 5★ seguidos não se cobrirem |
| Cor da luz e da água | Elemento do Resonator |
| Reflexo inteiro ou partido | 50/50 ganho ou perdido |
| Cometa apagado, sem número | Primeira 5★ do histórico: o custo real é desconhecido |
| Água lisa com a data | Dias sem convocar, encurtados e marcados como tal |
| Onda aberta na ponta direita | O pity de agora, sem estrela |

- **Vários banners.** Cada banner tem o próprio pity, então cada um tem a própria onda. O de
  personagem fica na frente e os outros em planos atrás. Clicar no nome de um deles traz a onda
  para a frente. Armas usam o ícone da arma num cometa mais estreito.
- **Cópias.** A estrela de verdade fica na primeira vez. As cópias são cometas com S1, S2…, e
  clicar em qualquer um seleciona a mesma estrela.
- **Quem você não tem** fica no céu, acima do mar, apagado. Quando vier, desce.
- **Mexer:** arrastar anda no tempo, a roda aproxima, ← → pulam de 5★ em 5★, Enter abre a ficha
  e Esc sobe para o céu.
- **Mouse num cometa:** data, custo, banner, 50/50 e os 4★ que vieram naquela onda.
- **Embaixo:** a história inteira numa faixa fina com a silhueta das ondas. Arrastar nela navega.

## Parte 2 · O mergulho

A passagem entre céu e mar é um movimento só, sem troca de tela:

1. A câmera inclina (o Céu já faz isso) e o horizonte sobe por baixo das constelações.
2. As estrelas que você tem se soltam e caem, cada uma no ponto da sua onda. Quem você não tem fica.
3. Cada queda faz um anel na água, e o cometa sobe dali.

Subir faz o caminho inverso. Rolar para baixo com o céu todo enquadrado também leva ao mar.

## Parte 3 · A onda quebra

O momento da 5★, em três situações:

- **Reviver** (▶): toca a sua história. O contador de tiros corre, a onda incha e a água escurece
  perto do pity máximo. Na 5★, um corte de silêncio, a coluna de luz e o cometa abre com o
  retrato. O ritmo segue o custo: 73 tiros demoram e apertam; 2 tiros assustam.
- **Importação nova:** quando você importa e veio 5★, o app abre na onda certa e mostra
  **só o que é novo**. É o melhor momento do recurso, porque acontece com você na hora.
- **Clicar num cometa** repete só a onda dele.

Clique ou Esc pula. Com "Reduzir movimento", o cometa aparece direto, sem coluna de luz.

**Para mostrar aos outros:** "Salvar imagem" gera um PNG do trecho visível, sem controles e sem o
número da conta. É o tipo de imagem que rendeu 38 mil visualizações naquele post.

## Parte 4 · A próxima onda

À direita de hoje, o mar continua em pontilhado:

- **Onda em formação:** o pity atual e se a próxima 5★ é garantida ou 50/50.
- **Até onde a sua Astrite leva:** uma marca com os tiros que você tem no planejador, contra o
  pior caso.
- **Banners que vêm:** nascem no horizonte com data, só se a agenda trouxer. **Hoje ela não traz
  nenhum:** termina na 3.8, encerrada em 20/12. Nesse caso o horizonte fica vazio e diz por quê.

Não há previsão de sorte nem chance inventada, só pior caso e saldo.

## Parte 5 · O Céu respira

Numa janela de 1024 px, a barra de cima, o Observatório, "O céu agora", o trilho e o zoom cobrem
perto de metade do mapa, e as camadas aparecem em dois lugares.

- **Um lugar só para as camadas.** São 17, em três grupos: *o céu* (constelações, órbitas…),
  *a minha conta* (névoa, banners, meus times…) e *da estrela em foco* (equipe, armas, farm…).
- **Painel só com assunto.** "O céu agora" recolhe sem estrela em foco e volta ao clicar numa.
- **Os controles recuam** depois de alguns segundos sem mexer e voltam no primeiro movimento.

## O que sai

- **A espiral** (`galaxy.rs`): a Maré responde às mesmas perguntas e mais uma, a do custo.
- **"Reviver convocações" com meteoros:** vira o Reviver da Maré. As crateras no Céu continuam.
- **O painel duplicado de camadas** no Observatório.

O saldo é menos botões do que hoje.

## Estados difíceis

| Situação | O que acontece |
|---|---|
| Sem histórico importado | Mar parado, só com a linha d'água, e o botão de importar. Nenhuma onda de exemplo |
| Histórico sem 5★ | Só a onda em formação, com o pity |
| Arte que faltou no sync | Cometa na cor do elemento, com o nome |
| Várias contas | Usa a conta escolhida no Convene |
| Celular | Mesmo mar, arrasto com o dedo, um banner por vez |
| Sem GPU | Água em linhas simples, com os mesmos dados |

## Como fica no código

- Novo `views/sky/tide.rs`, no lugar de `galaxy.rs`. As ondas são uma função pura do histórico,
  testável sem tela.
- Já existem e são reaproveitados: `convene::pool_stats` (custo, 50/50 e pity), `depth.rs`
  (inclinação), as posições por arranjo do `canvas.rs`, `new_in_last_import` e o planejador.
- A água é um shader novo no `gpu.rs`. O retrato no cometa é uma malha com textura.
- Links antigos com o modo Convocações passam a abrir a Maré.

**Maior risco:** a água parecer enfeite. A regra é que só há onda onde houve tiro, e o movimento
de fundo é mínimo. O segundo risco é o corte do retrato: a cauda precisa mostrar o rosto em todos
os Resonators, então confiro um por um antes de fechar o formato.

## Ordem

1. **Maré parada**, com os seus dados: ondas, cometas, reflexo, mouse e navegação.
   **Paro aqui para você ver**, porque é onde o desenho acerta ou erra.
2. **Mergulho** e **a onda quebra**, com Reviver, importação nova e imagem.
3. **A próxima onda.**
4. **O Céu respira.** É independente e pode vir antes, se preferir.

Cada etapa fecha com:

- os testes das ondas;
- o F3 comparado com hoje (o Céu usa cerca de 1 ms por quadro);
- a conferência na web com dados reais e com "Reduzir movimento".

Há mudanças abertas de outra sessão em `sky.rs`, `canvas.rs`, `feats.rs`, `hud.rs` e
`astrolabe.rs`. A etapa 1 começa depois que elas forem commitadas.

## Fora desta proposta

- **Som.** Uma nota por tiro combinaria com o jogo, mas pede uma biblioteca de áudio e bom gosto
  de mixagem. Fica para depois da Maré pronta.
- **Exportar vídeo.** Na web o navegador grava; no Windows seria preciso embutir um codificador.

## O que preciso de você

1. **A espiral sai?** Recomendo que sim: manter as duas deixaria dois recursos para a mesma coisa.
2. **O cometa agrada**, ou prefere outra forma para o retrato?
3. **Começo pela Maré ou por "O Céu respira"?** Recomendo a Maré.
