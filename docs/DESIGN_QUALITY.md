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
- **Rótulo em letra normal, sem kicker.** Use `theme::label("Atributo principal")`, não CAIXA
  ALTA, e nada de um rótulo pequeno em cima do título dizendo a mesma coisa. Ficam em caixa alta
  só o HUD e os minijogos do Céu, os grupos da barra lateral e as faixas do Convene.
- **Cabeçalho de página é `page_frame` + `page_header`**, para o título não pular de lugar ao
  trocar de tela.
- **Fileira cheia ou equilibrada.** Card de grade usa `fill_width` (enche a linha), com a largura
  medida **dentro** do `ScrollArea`. Poucos blocos usam `balanced`: 6 viram 3 + 3, nunca 5 + 1.
  *Caso:* medida fora da rolagem, a grade de Armas virou uma coluna só no celular.
- **Nome de card em até duas linhas** (`card_caption`, `card_name`): o que diferencia fica no fim.
  *Caso:* "Prisma Criogênico" e "Prisma Fotônico" cortados viravam o mesmo "Prisma…".
- **Texto e multiplicador da fonte passam por `prose` e `multiplier`**, nunca crus.

## 5. Regras fixas do TETHYS

- **Sem filete colorido** no topo ou na base de cards, arte ou hero; sem borda dourada de
  "concluído". A raridade aparece em estrelas, degradê de fundo e contorno.
- **Cantos sempre acompanham a borda:** `gradient_rounded` e imagens com o mesmo raio do quadro.
- **Nunca inventar dado.** Se a fonte não traz, a UI diz isso.
- **Nada alarga a coluna.** Linha com texto de tamanho variável usa `horizontal_wrapped` ou
  `text_elided`. Um único widget largo alarga tudo o que vem depois na página.
  - Larguras fixas somadas num `ui.horizontal` (marcas de nível, slider de 240 px) não cabem no
    celular: quebre a linha ou calcule a largura pelo espaço que sobra.
  - Colunas com várias linhas de texto usam `horizontal_top`; o `horizontal` centraliza e cresce.
  - `set_min_height` conta a partir do cursor: chame no topo do painel, antes do conteúdo.
- **Barra de rolagem só com o mouse em cima dela** (ajuste em `theme::apply`).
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
- **Ícone desalinhado é defeito, não detalhe.** Quem usa o app nota na hora, e é o que mais
  incomoda. Regra dura:
  - Ícone de interface é **só Lucide** (`theme::icon`). Caractere de texto usado como ícone
    (`✦ ■ ▶ ✕ ← → ⋯ ♥ ✓`) não entra: cada fonte põe o desenho num lugar diferente da caixa.
  - Ícone sozinho é desenhado com `theme::paint_icon` ou `theme::icon_rotated`, que centram no
    quadrado de 1 em, já alinhado ao pixel. Não use `painter.text(…, CENTER_CENTER, …)`: ele centra
    a galley, que tem a altura da linha e não a do em.
  - Ícone com texto usa `theme::ic`, `ic_ui` e `ic_after` (alinhados ao meio da linha), nunca
    `format!("{ícone} rótulo")` com espaços.
  - Glifo novo no recorte passa pelo `assets/icons/README.md` inteiro, inclusive a correção do
    `lsb`. O teste `theme::tests::icones_centrados_na_caixa` falha se a tinta sair do meio.
  - Antes de entregar, confira com zoom (5×) nos dois estados de um ícone que gira ou troca.
  *Caso:* a seta do HUD do Céu saía 5 px à esquerda. O Lucide traz `lsb = 0` com a tinta
  começando em x=334, e o egui confia no `lsb`, então todo ícone ficava grudado à esquerda.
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
    roda a ¼ dos quadros e, com a janela minimizada, para. Cena grande usa `motion::breathe`
    (60 quadros por segundo com a pessoa mexendo, 30 com a tela parada).
  - Depois de um minuto sem ninguém mexer, a cena dorme. Para ela voltar sem salto, leia as horas de
    `motion::clock`, não de `i.time`; quem soma o próprio tempo multiplica por `motion::tempo`. O que
    a pessoa deixou correndo (uma luta tocando, a sincronização) usa `motion::steady`.
  - Marca que chama atenção (ponto de novidade, próximo tiro) usa `motion::beacon`: pulsa três
    vezes e fica acesa. Pulso eterno não avisa mais nada e refaz a tela inteira para sempre.
  - Tela longa com cena atrás só monta o que aparece (`views/resonator/lazy.rs`).
  - `request_repaint()` sem espera fica só para o que responde ao usuário (arrasto, voo,
    entrada) e para transições com fim.
  - Antes de entregar, confira com o medidor (F3): parado e sem camadas animadas, os quadros/s
    caem para perto de zero.
- **Links precisos:** o alvo do clique é só o trecho do termo (um por linha). O sublinhado fica
  colado no texto, sólido só quando leva a algum lugar. O pulo para na ocorrência exata, que
  pisca, e cliques seguidos percorrem as ocorrências.

## 6. Sem "AI slop"

"Slop" é o que parece feito no automático: muito recurso raso, enfeite que não diz nada, tela que
ignora o que já existe. O projeto não aceita. Os casos abaixo foram recusados.

**Recurso**
- **O recurso mora onde o dado mora.** No Céu, tudo acontece nas estrelas do mapa (as mesmas,
  com retrato, seleção, busca, zoom e arrasto). Não pode ser uma tela por cima que esconde o mapa
  e cria um mundo paralelo com bolinhas próprias.
  *Caso:* "Sua galáxia" e "Planetário" como telas cheias. A galáxia virou o arranjo
  Convocações; o planetário saiu.
- **Três recursos fundos valem mais que oito rasos.** Cada recurso novo chega com:
  - estado vazio e sem dados;
  - hover, clique, teclado e Esc;
  - entrada e saída animadas;
  - "Reduzir movimento";
  - conferência na tela com dados reais.

  Sem isso, não entra.
  *Caso:* Espectro (prisma com leitura forçada) e Planetário, removidos.
- **Nada que a plataforma não usa.** *Caso:* "Copiar link" no app do Windows (é um endereço
  da web); agora só aparece na web.
- **Instrumento existe para responder uma pergunta.** Antes de criar, escreva a pergunta
  ("qual trio joga mais junto?"). Se a resposta já está no painel da estrela, não crie outro.

**Visual**
- **Densidade visual proporcional ao dado.** Faixa, brilho ou nuvem só onde há dado, e na
  medida dele. *Caso:* braços da galáxia como fitas cheias de ponta a ponta, até em banner com
  10 tiros.
- **A metáfora segue o formato do dado.** Se o dado é concentrado (um banner com 594 tiros,
  outro com 10), seis "braços" viram manchas soltas. A história de tiros é uma linha do tempo,
  então virou um sulco único em espiral, com a data ao longo dele. *Caso:* galáxia com um braço
  por banner, recusada duas vezes.
- **Anel de pontos não é fundo.** Itens "de fora" num anel regular parecem um relógio. O fundo
  é espalhado de verdade e apagado.
- **Sem enfeite genérico de ficção científica.** Graduação, anel, varredura e brilho só quando
  codificam algo: tempo, afinidade, quantidade. Degradê colorido em espiral ou "holograma" que
  não mede nada é slop.
- **Nada novo por cima do que existe.** Antes de pôr um controle, veja o que já ocupa o lugar
  (dicas, "?", Legenda, painel, zoom).
  *Caso:* a barra de recursos sobre a linha de atalhos, que escondia o "?". Virou um trilho
  vertical na borda direita.
- **Rótulo importante nunca some por colisão.** Ranking e foco procuram outro lado livre
  (em cima, embaixo, à direita ou à esquerda) e, sem nenhum, aparecem mesmo assim.
  *Caso:* ◆ #1–#5 da sinergia só aparecendo depois do zoom.
- **Uma linguagem visual.** Recurso novo usa os mesmos rótulos, pílulas, cores de camada e
  tipografia do resto do Céu. Nada de estilo próprio por recurso.

**Movimento e texto**
- **Movimento diz de onde vem e para onde vai.** As estrelas voam do lugar delas até o novo
  arranjo e voltam pelo mesmo caminho ao fechar. Nada de aparecer só com fade nem de sumir num
  corte.
- **Texto descreve o dado, não o clima.** Nada de nome grandioso ("extraordinário",
  "experiência"). O rótulo diz o que o recurso faz, e a legenda diz o que cada marca significa.

## 7. Revisão antes de entregar

1. Descreva a tela numa frase. Se a frase for "uma lista de nomes", refaça.
2. Compare com o hero da página: o bloco novo tem o mesmo nível de acabamento?
3. Olhe em 390 px (celular), em 1280 px e em tela cheia: nada corta, nada sobra.
4. Olhe em dois zooms (afastado e de perto) e com e sem dados importados.
5. Passe nos itens 1–6 acima, um por um. O 6 (slop) é eliminatório.
