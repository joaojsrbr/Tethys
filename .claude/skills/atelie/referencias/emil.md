# Emil: movimento

A qualidade principal aqui é a contenção. A melhor animação muitas vezes é nenhuma. Espere recusar a
maioria das candidatas.

Se a pessoa **pediu** animação, a resposta não é "nenhuma". Escolha os dois ou três momentos que mais
ganham com ela, faça esses muito bem e diga por que os outros ficaram parados.

## A porta: quatro perguntas, nesta ordem

1. **Quantas vezes a pessoa vê isso?** Mais de 100 por dia, ou veio do teclado: não anima, nunca.
   Dezenas por dia: quase nada. De vez em quando: normal. Raro ou primeira vez: pode caprichar.
2. **Por que mexe?** Só vale: responder ao toque, mostrar de onde veio, indicar estado, evitar um
   salto, explicar. "Encanto" só vale no raro. "Fica bonito" não vale.
3. **Cabe no tempo?** Se só funciona devagar, não passa.
4. **Ajuda ou atrapalha?** Dado que a pessoa está lendo ou usando não se mexe por estilo.

## Tempo

| O que | Duração |
|---|---|
| Pressionar | 100 a 160 ms |
| Dica, janelinha | 125 a 200 ms |
| Menu, lista de opções | 150 a 250 ms |
| Janela, gaveta | 200 a 500 ms |
| Aviso que sobe | 400 ms |
| Entrada de seção em página | 600 a 800 ms |

Fora janela, gaveta e aviso, interface fica abaixo de 300 ms.

## Curva

| Movimento | Curva | Valor |
|---|---|---|
| Entrar e sair | começa rápido e assenta | `cubic-bezier(0.23, 1, 0.32, 1)` |
| Mover ou mudar de forma na tela | acelera e freia | `cubic-bezier(0.77, 0, 0.175, 1)` |
| Gaveta | a do iOS | `cubic-bezier(0.32, 0.72, 0, 1)` |
| Contínuo | constante | `linear` |
| Arrastar | mola | duração 0,5, salto 0,1 a 0,3 |

Nunca começar devagar (`ease-in`): atrasa bem o momento em que a pessoa está olhando.

## Ofício

- Pressionar encolhe a 0,97. Nada nasce do zero: parte de 0,95 com opacidade.
- Janelinha cresce de quem a chamou. Janela central cresce do centro.
- Sair é mais rápido que entrar. Decidir pode ser lento (segurar para apagar, 2 s); a resposta do
  sistema é seca (200 ms).
- **Interromper:** o que dispara rápido muda de rumo de onde está. Em CSS, transição ou mola, nunca
  `@keyframes`. Em egui, a curva pronta salta ao inverter: veja [egui.md](egui.md).
- Dica: a primeira espera, as vizinhas abrem na hora.
- Troca que mostra dois objetos sobrepostos: borrão de 2 px no meio.
- Grupo: 30 a 80 ms entre itens, uma entrada por recipiente, sem travar o clique.
- Arrastar: um peteleco basta, mesmo curto. No limite, resistência em vez de parede. Um segundo dedo é
  ignorado.
- O jeito combina com o produto: ferramenta é seca, brinquedo pode quicar.

## Custo e acesso

- Em web, animar só `transform` e `opacity`. Exceções: `clip-path` e altura medida de sanfona. Nada de
  `transition: all`. Variável de CSS no pai recalcula todos os filhos.
- Hover com movimento só com `(hover: hover) and (pointer: fine)`.
- Reduzir movimento é mais suave, não zero: fica a opacidade e a cor, sai o deslocamento.

## Três modos

- **Achar:** varra botões sem resposta, conteúdo que surge do nada, painel sem origem, lista que entra
  toda de uma vez, momento raro sem graça. No máximo 5 a 7 sugestões, da que mais ajuda para a que
  menos ajuda, e a lista do que foi recusado com a pergunta que recusou.
- **Consertar**, na ordem: apagar, reduzir, curva, origem, poder interromper, custo, tempo de saída,
  polimento.
- **Revisar:** uma tabela com antes, depois e motivo, com `arquivo:linha`, e um veredito: barra ou
  passa. Barra se anima o teclado, nasce do zero, começa devagar ou custa caro à toa.

Confira em câmera lenta (2 a 5 vezes) e clicando rápido no meio. Pela leitura do código não dá para
saber como a animação se sente; se não viu rodando, diga.

## Mais fundo

Se estiverem instaladas, use `choreograph` para vários elementos juntos e `interrupt-ui` para o que
pula ou reinicia. A `review-animations` só a pessoa pode chamar.
