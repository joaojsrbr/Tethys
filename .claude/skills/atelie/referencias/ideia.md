# Ideia: feature e tela nova de app

A primeira ideia que vem é a que qualquer modelo daria. O trabalho é passar dela e depois terminar o que
escolheu. Uma funda vale mais que várias rasas.

## 1. Chão

- Copie o pedido **com as palavras da pessoa**. Se ela nomeou a coisa ("uma galáxia"), a entrega é essa
  coisa, reconhecível em um segundo. A originalidade entra em como ela serve ao dado.
- Faça o **inventário do dado** consultando o banco ou a API de verdade: campos, quantos registros,
  exemplos reais e o que está guardado e nunca aparece.
- Escreva 3 a 5 momentos de uso: quem, quando, com qual pergunta. "Domingo, 2 minutos, quer saber se
  vale gastar hoje" serve. Confira no código quais o app já responde e fique com a que dói. Dor apontada
  pela pessoa ganha de dor inventada.

- Abra **2 ou 3 ferramentas que as pessoas já usam** para esse mesmo trabalho e use de verdade. Escreva a
  estrutura que elas têm em comum, o que resolvem bem e o que nenhuma responde. Sua ideia parte daí: a
  estrutura que já funciona, mais o que falta. Não achou nenhuma? Diga onde procurou.

## 2. Abrir

1. Escreva rápido as 10 ideias que qualquer modelo daria. Estão proibidas. Se a melhor for mesmo uma
   delas, diga isso e faça a versão excelente.
2. Rode `node ${CLAUDE_SKILL_DIR}/scripts/sortear.mjs`. Ele sorteia pessoas, restrições e domínios de
   [lentes.md](lentes.md). Use o que saiu, sem trocar pelo confortável.
3. Gere pelo menos 20 de uma linha, 3 delas quebrando uma suposição do próprio app. Do domínio, traga o
   mecanismo, não a aparência.

Nunca faça uma passada de "deixa mais ousado": tudo vira o mesmo truque. Ficou parecido? Mude quem usa,
quando, o gesto, a escala ou o dado.

## 3. Cortar

Reprovou em um, morreu. Não conserte.

| Teste | Pergunta |
|---|---|
| Troca | Serve igual para qualquer outro app? Morre |
| Conta | Quantos casos reais ela pega? Rode a consulta. Zero ou um, morre |
| Lugar | Mora onde o dado já mora, ou é mais uma tela por cima? |
| Décima vez | Ainda ajuda, ou era truque de entrada? |
| Remoção | Sem brilho, 3D e animação, sobra alguma coisa? |
| Passado | É parente de algo recusado no `gosto.md` ou no gosto do projeto? |
| Custo | Dá para terminar inteira? |

Fique com até 3, de **estruturas diferentes**, não três peles da mesma. Se só uma passou, mostre só uma,
a não ser que a pessoa já tenha recusado a estrutura: aí são três. Se a pessoa nomeou a coisa, uma delas é a versão literal, muito bem feita.

## 4. Direção

- **Âncora:** a melhor das ferramentas que você abriu no passo 1. Uma só. Meça a estrutura dela e
  troque a identidade inteira.
- **Momento:** o único lugar em que a tela gasta cor, detalhe e movimento.
- **Assinatura:** um detalhe pequeno que só este produto teria.
- **Teto:** se sair perfeito, é nota 9? Se o máximo é um 7 bem feito, troque a ideia.

Monte a amostra mais barata que mostra a ideia com dado real e olhe para ela. Ficou comum? Volte ao
passo 2 uma vez. Depois mostre à pessoa, curto: a imagem, um exemplo real, o que muda no app, o risco e
qual você faria. Essa é a parada da skill; `só ideias` termina aqui.

## 5. Construir

Primeiro o único gesto que faz a ideia valer, com dado real, até ficar ótimo. Depois o resto. Não coube?
Corte escopo, não acabamento.

Só está pronto com cada linha feita, ou com o motivo de não se aplicar:

- [ ] Sem dado, dado parcial ou antigo, um item, o máximo real, o nome mais comprido
- [ ] Carregando, falhou, sem internet; dado estimado diz que é estimado
- [ ] Cada função principal está à vista, no próprio lugar, e não escondida em menu pequeno
- [ ] Valor que a pessoa pode querer mudar muda ali mesmo, e o resultado responde na hora
- [ ] Hover, foco, pressionado, selecionado, desativado; mouse, teclado e toque
- [ ] Interromper no meio, repetir rápido, sair e voltar, desfazer
- [ ] Reduzir movimento; parado, não gasta processador
- [ ] Todos os tamanhos e plataformas do projeto
- [ ] Usa os componentes, ícones e palavras que já existem; não tira nada de que a pessoa gostava
- [ ] Ícones centrados pela tinta, conferidos com zoom
- [ ] Teste automático da regra principal
- [ ] Vista rodando com dado real

Se depois de duas voltas ainda está comum, a ideia está errada. Diga isso, em vez de polir.
