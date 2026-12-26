# AI Design: página que converte

Uma página dessas ganha uma coisa só: **uma oferta, um público, uma ação principal**. Não é a página
inicial de tudo.

## Descobrir

Procure primeiro no projeto. Pergunte só o que falta, tudo de uma vez. Sem resposta, assuma, diga em
uma linha e siga.

- Qual é a única ação? O que exatamente a pessoa recebe?
- Quem chega, vindo de onde, e o que já sabe?
- Quais são os três motivos para não fazer?
- Que prova existe de verdade: número, tela, depoimento, código aberto?
- O que diminui o risco: grátis, sem conta, dá para cancelar, código aberto?

## Forma

| Forma | Quando |
|---|---|
| Clássica: abertura e seções | dá para entender por uma imagem do produto |
| História longa | é preciso explicar e vencer a desconfiança |
| Mínima | quem chega já quer, ou a oferta é simples |
| Comparação | a pessoa procura "X ou Y" |

## Ordem do argumento

**Primeira tela:** título com o resultado, uma frase que diz como e para quem, a ação, um sinal de
prova, o produto aparecendo.

**Meio:** o problema virando solução, três a cinco benefícios, como funciona, prova.

**Fim:** dúvidas, o que diminui o risco, a mesma ação do topo.

É a ordem de um argumento, não um molde. Seção sem conteúdo verdadeiro não existe: sem depoimento, não
há seção de depoimento. Dúvida que trava muita gente sobe na página.

## Texto

- Título: o resultado sem a dor, ou a categoria para um público. Específico ganha de bonito: "de 4
  horas para 15 minutos", se for verdade.
- Benefício primeiro, detalhe depois. A função é o que faz; o benefício é o que muda para a pessoa.
- Botão: verbo e o que ela ganha. Nunca "Saiba mais" ou "Enviar".
- Uma ação na primeira tela. A segunda opção é visivelmente mais fraca.
- A prova fica colada na promessa que ela sustenta.
- A promessa do anúncio ou do link é a mesma do título.
- Fora: "revolucione", "potencialize", "de ponta", "sem esforço", "leve ao próximo nível".
- Fato que falta vira marcação visível: `{{preço}}`, `{{depoimento}}`.

## Sistema visual

Defina antes e use só isso. Se o projeto já tem o dele, é o dele.

- **Letra:** uma família, tamanhos numa escala, estilos com nome (título, corpo, botão, legenda). Nada
  de tamanho solto.
- **Espaço:** 2, 4, 8, 12, 16, 24, 32, 40, 48, 64, 80, 96. Nada no meio.
- **Raio de dentro** = raio de fora menos o vão, se o vão for menor que 32 e o resultado maior que 2.
- **Borda** em volta toda ou nenhuma, nunca de um lado só.
- **Título e frase da abertura** com até 680 px, quebrando onde o pensamento quebra. Sem palavra
  sozinha na última linha.
- **Fundo** liso.
- **Seção que entra na tela** sobe 32 px com opacidade, uma vez só. Não a página inteira: só onde ajuda
  a ler.

## Construir

Uma seção por vez: abertura, benefícios, como funciona, prova, dúvidas, fecho. Não refaça a página toda
a cada volta.

## Antes de publicar

- [ ] A 390 px: nada transborda, o botão não corta e a ação aparece na primeira tela
- [ ] Hover, foco, pressionado, carregando, vazio e erro, onde existem
- [ ] Nenhum link morto; a página atual aparece marcada no menu
- [ ] Título, descrição, imagem de compartilhar e ícone
- [ ] Página 404 com a cara do projeto e um caminho de volta
- [ ] Texto alternativo, um `h1`, marcos da página e pular para o conteúdo
- [ ] Privacidade, termos e aviso de cookies, onde o caso exige
- [ ] Página só de campanha fica fora da busca
