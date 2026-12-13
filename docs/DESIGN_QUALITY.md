# Padrão de acabamento — checklist contra design preguiçoso

Toda tela ou componente novo (ou mexido) passa por esta lista **antes** de ser entregue. Ela
nasceu de componentes recusados ("design preguiçoso"); cada item cita o caso que o originou.
Se um item não puder ser cumprido, o motivo vai num comentário no código.

## 1. O espaço é do conteúdo

- **Nada de painel vazio.** Se mais de ~30% de um painel fica sem nada, o layout está errado:
  o conteúdo cresce com o contêiner (tamanhos calculados pela largura disponível, nunca
  constantes soltas como `76.0` num painel de 1200 px).
  *Caso:* Equipe recomendada com três avatares de 64 px num painel de largura total.
- **Painéis lado a lado têm a mesma altura.** Meça a altura da coluna mais alta no quadro
  anterior e use-a como mínimo na outra.
  *Caso:* Arma assinatura (alta) ao lado de "Também recomendadas" (baixa).
- **Colunas não deixam buraco embaixo.** Uma lista longa não fica numa coluna estreita com a
  outra vazia: ela vai para a largura toda (ou divide em colunas na ordem de leitura).
  *Caso:* Falas em "Perfil e história".

## 2. A arte do jogo é a protagonista

- **Use a arte grande quando houver espaço.** Avatar redondo é para lista densa. Em destaque,
  use a arte de corpo/card do Resonator ou a arte grande da arma.
- **Objeto recortado sempre com `paint_object` (`Fit::Trim`).** Armas e Echoes vêm numa tela
  transparente com o objeto num canto. Centralizar a tela deixa o objeto pequeno e torto.
  *Caso:* arte da arma no canto inferior direito do quadro (hero, assinatura, "Aberto agora").
- **O objeto ocupa o quadro.** Respiro de ~8–12% só; um objeto a 40% do quadro parece erro.

## 3. Cada elemento diz algo

- **Item de lista com pelo menos dois atributos** além do nome (raridade + tipo, elemento +
  função, valor + contexto). Só nome é placeholder.
- **Número sempre com rótulo e unidade** ("em 9 de 9 guias", "ATQ 587,5"), nunca solto.
- **Mostre o dado que responde à pergunta da seção.** Equipe → quem, em que papel, o quanto os
  guias concordam e o que a equipe cobre. Arma → atributos no Nv. 90 e a passiva.
- **Texto de fonte/crédito é discreto e fica no rodapé**, não compete com o conteúdo.

## 4. Hierarquia e ritmo

- **Um ponto focal por bloco.** O principal é maior/mais claro; o secundário é visivelmente menor.
- **Grade e alinhamento:** topos alinhados entre colunas, cabeçalhos de mesma altura, mesma
  margem interna em todos os cards do bloco.
- **Espaçamento só pelos tokens** (`S1`–`S5`), nunca valores mágicos.

## 5. Regras fixas do TETHYS

- **Sem filete colorido** no topo ou na base de cards, arte ou hero; sem borda dourada de
  "concluído". A raridade aparece em estrelas, degradê de fundo e contorno.
- **Cantos sempre acompanham a borda:** `gradient_rounded` e imagens com o mesmo raio do quadro.
- **Nunca inventar dado.** Se a fonte não traz, a UI diz isso.
- **Nada alarga a coluna.** Linha com texto de tamanho variável usa `horizontal_wrapped` ou
  `text_elided`. Um único widget largo alarga tudo o que vem depois na página.
- **Nunca cortar conteúdo por overflow.** Regra dura, sem exceção:
  - Contêiner de altura fixa é proibido quando o conteúdo é uma lista que pode crescer
    (camadas, chips, filtros, membros). A altura é **derivada** do que vai dentro
    (`N_LAYERS - SKY_LAYERS` linhas × altura da linha), ou medida no quadro anterior e guardada
    (`data().insert_temp`), nunca um `5.0 * 24.0` escrito à mão.
  - Fileira de chips usa `horizontal_wrapped` **direto** num `Ui` com `set_max_width`: dentro de
    um `horizontal` ela não quebra (a largura vira infinita) e o último chip some no clip.
    Item embrulhado em `add_enabled_ui`/`scope` também não quebra (o sub-Ui aloca antes da
    decisão): meça a largura antes e chame `ui.end_row()` se não couber.
  - `set_clip_rect` só serve para animação (abrir/fechar). Em repouso o clip tem de conter tudo;
    se algo encosta no clip, o contêiner é que cresce.
  - Texto que não cabe vira `text_elided` com o texto inteiro no tooltip; nunca é cortado no meio
    da letra.
  - Ao criar um enum novo (camada, aba, filtro), procure **todo** lugar que conta os itens à mão.
  *Caso:* "Meus times" cortado no menu Camadas e no fim do Observatório.
- **Galley com cor da pintura:** texto que muda de cor ou de opacidade (hover, fade, botão claro)
  é montado com `layout_no_wrap(…, Color32::PLACEHOLDER)`; a cor passada em `painter.galley` só
  vale para `PLACEHOLDER`. *Caso:* botão primário branco com o texto branco embutido.
- **Tooltips ricos, nunca texto cru:** `tip_title` (rótulo + título), `tip_body` (com os
  destaques `**…**`), `tip_section`/`tip_link` para destinos e `tip_hint` no pé. Use `rich_tip`
  para o caso simples e `action_tip` para botões (uma linha + atalho em teclas). `on_hover_text`
  cru não entra no app. Texto cortado (`…`) desliga o tooltip automático do egui e mostra o texto
  inteiro num tooltip rico.
- **Animação de ambiente custa CPU o tempo todo:**
  - O que se mexe sozinho (cintilação, órbitas, aurora, pulsos) pede o próximo quadro com
    `motion::ambient(ctx, ms)`, nunca `request_repaint_after` direto. Fora de foco a animação
    roda a ¼ dos quadros e, com a janela minimizada, para.
  - `request_repaint()` sem espera fica só para o que responde ao usuário (arrasto, voo,
    entrada) e para transições com fim.
  - Antes de entregar, confira com o medidor (F3): parado e sem camadas animadas, os quadros/s
    caem para perto de zero.
- **Links precisos:** o alvo do clique é só o trecho do termo (um por linha). O sublinhado fica
  colado no texto, sólido só quando leva a algum lugar. O pulo para na ocorrência exata, que
  pisca, e cliques seguidos percorrem as ocorrências.

## 6. Revisão antes de entregar

1. Descreva a tela numa frase. Se a frase for "uma lista de nomes", refaça.
2. Compare com o hero da página: o bloco novo tem o mesmo nível de acabamento?
3. Olhe em 1280 px e em tela cheia: nada corta, nada sobra.
4. Passe nos itens 1–5 acima, um por um.
