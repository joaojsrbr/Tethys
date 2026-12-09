# PROMPT DE EXECUÇÃO — Dossiê de Resonator: colapso do hero para a lateral (v2)

Você é um engenheiro front-end sênior com olho de designer de interação. Vai evoluir o protótipo HTML
`prototype/hero-collapse.html`. Ele simula a página de dossiê de um Resonator no TETHYS: ao rolar, o hero
colapsa e o avatar do personagem "pousa" no item correspondente em **RECENTES**, na barra lateral.

Trabalhe por conta própria. Só pergunte se algo bloquear a execução. Registre as decisões no fim deste
arquivo, na seção **Registro de execução**.

---

## 0. Regras inegociáveis

1. **Proibido inventar dado do jogo.** Todo texto, número, cor de tag, imagem ou descrição vem de
   `data/app/` (Encore API já sincronizada), através de `prototype/tools/extract-demo-char.js`. Se um dado
   não existir, mostre "Dado indisponível nesta versão" e não preencha à mão. (Regra 0.1 de `PROMPT.md`.)
2. **Só protótipo.** Mexa apenas em `prototype/hero-collapse.html`, `prototype/hero-collapse.data.js`
   (que é gerado; nunca edite à mão), `prototype/tools/*.js` e, se precisar, num CSS ou JS novo dentro de
   `prototype/`. Não toque em `crates/`, `assets/bloom.css`, `docs/` nem `prototype/dossie.html`.
3. **HTML, CSS e JS puros**, sem framework, sem build e sem dependências npm. Um arquivo HTML, mais o arquivo
   de dados gerado e, opcionalmente, um `.js` de lógica.
4. **Performance:** anime só `transform`, `opacity` e `filter`. Nada de animar `width`, `height`, `top` ou
   `left` em loop de scroll. Uma única leitura de layout e uma única escrita por frame dentro de
   `requestAnimationFrame`. Listener de scroll sempre `{passive:true}`. Meta: 60fps a 1440×800.
5. **Acessibilidade:** respeite `prefers-reduced-motion` (sem voo, sem rastro e sem parallax; só troca de
   opacidade). Todo elemento clicável é `<button>` ou `<a>` com foco visível. O índice da lateral usa
   `aria-current="true"` na seção ativa.
6. **Git:** nada de commit nem push sem pedido explícito.

## 1. Estado atual (não reimplemente, evolua)

- **Servidor de teste:** `node prototype/tools/serve.js 5510`, configurado em `.claude/launch.json` como
  `prototype`. Abra `http://localhost:5510/prototype/hero-collapse.html`. Abrir por `file://` não carrega os
  dados.
- **Dados:** `node prototype/tools/extract-demo-char.js <id>` gera `window.DEMO_CHAR` com
  `{id, syncedAt, name, rarity, element{key,name,icon}, weapon{name,icon}, art{banner,portrait,card}, intro,
  tags[{name,description,color,icon}], ficha[[k,v]], skills[{kind,name,description}], stories[{title,content}]}`.
  Os caminhos de imagem são relativos a `prototype/` (`../data/app/...`). Personagem de teste: **1312
  Suoming**. Segundo personagem disponível: **1512 Lily**.
- **Motor do colapso:** o JS calcula `p = clamp(scrollTop / 260)` e publica `--p`, `--scroll` e `--read`
  (progresso de leitura, 0 a 1) em `:root`. Todo o visual é CSS em cima dessas variáveis. O avatar é um
  único `<img class="av">` em `position:fixed`, interpolado com easeInOutCubic entre `#slotHero` (124px) e
  `#slotDock` (de 20 a 44px), descrevendo um arco (`sin(πt) * -40px`).
- **Lateral:** o item `.dock` em RECENTES cresce até virar um card (borda e glow do elemento, ★ e
  elemento) com índice `.toc` (Visão geral / Habilidades / Perfil e história), trilho de progresso no
  degradê `--el → --accent` e scroll-spy. O fundo da lateral recebe a splash art desfocada com opacidade
  ligada a `p`.
- **Problemas conhecidos:** o colapso pode parar pela metade. Abaixo de ~1100px a ficha da direita fica
  espremida.

## 2. Tarefas

Execute na ordem. Cada tarefa tem critério de aceite. Só passe para a próxima com a anterior verificada no
navegador.

### T1 — Snap do colapso (sem estado pela metade)
- Quando o scroll ficar parado por 140ms com `0.15 < p < 0.85`, complete o movimento com
  `main.scrollTo({top: alvo, behavior:'smooth'})`. O alvo é `0` se `p < 0.5` e `RANGE` se não for.
- Histerese: não aplique o snap se o usuário rolou na direção oposta nos últimos 300ms (evita brigar com
  o trackpad). Cancele o snap pendente em `wheel`, `touchstart` e `keydown`.
- Com `prefers-reduced-motion`, use `behavior:'auto'`.
- **Aceite:** soltar a rolagem em `scrollTop = 100` leva a `0`. Soltar em `180` leva a `260`. O indicador
  `p` termina em `0.00` ou `1.00`. Rolar continuamente nunca dá tranco.

### T2 — Voltar ao topo pelo card
- O cabeçalho do `.dock` (avatar e nome) vira `<button aria-label="Voltar ao topo de {name}">`.
- Ao clicar, rola até `0` com scroll suave e o avatar refaz o arco de volta (já acontece de graça, porque
  o voo é derivado de `p`).
- Com `p = 0`, o botão fica inerte (`tabindex=-1`, cursor default).
- **Aceite:** do fim da página, um clique no card leva ao topo com o avatar pousando no hero. Funciona
  por teclado (Tab até ele + Enter).

### T3 — Rastro no voo
- Crie 3 `<img>` "fantasma" com o mesmo `src` do avatar, opacidades `.35/.2/.1`, `filter: blur(1–3px)` e
  `mix-blend-mode: screen`, tingidos pelo elemento (`drop-shadow` com `--el`).
- Cada fantasma segue a posição do avatar com atraso de 1, 2 e 3 frames (buffer circular das últimas
  posições). Eles só aparecem enquanto `|Δp| > 0.004` por frame e somem em 200ms quando o voo para.
- Desligado com `prefers-reduced-motion`.
- **Aceite:** rolando rápido aparece um rastro curto na cor do Voltaico ao longo do arco. Parado, não
  sobra nenhum fantasma visível. Sem queda de fps.

### T4 — Layout estreito
- `@media (max-width:1100px)`: esconda a coluna `.ficha` e mostre, dentro do `.dock` (abaixo do nome,
  visível quando `p > .6`), uma linha compacta com os 3 primeiros pares de `ficha` separados por ` · `.
- `@media (max-width:820px)`: a lateral vira um trilho de 64px só com ícones. O card do `.dock` mostra só
  o avatar, com um anel SVG de progresso (`stroke-dasharray` ligado a `--read`) no lugar do índice.
- **Aceite:** a 1024px e a 768px nada fica espremido nem sobreposto, e o voo continua pousando no slot
  certo (o slot é medido a cada frame).

### T5 — Troca rápida entre recentes (2 personagens)
- Mude o extrator para aceitar vários ids (`extract-demo-char.js 1312 1512`) e gerar
  `window.DEMO_CHARS = {1312:{...}, 1512:{...}}`. Mantenha `DEMO_CHAR` como alias do primeiro.
- RECENTES lista os dois. O item inativo mostra o retrato real de 20px (sem placeholder).
- **Hover** (300ms de intenção) no item inativo abre um popover à direita da lateral com retrato,
  elemento, ★, arma e as 3 primeiras tags, tudo vindo dos dados.
- **Clique** no item inativo dispara a troca:
  1. rola para o topo (`p → 0`) e espera terminar;
  2. FLIP cruzado: o avatar atual voa do hero para o slot do item dele na lista, enquanto o retrato do novo
     voa do item dele para `#slotHero` (400ms, easeInOutCubic, os dois arcos em direções opostas);
  3. faz crossfade de 250ms da arte, do nome, das tags e do conteúdo; reaplica `--el` e `--accent`; atualiza
     `history.replaceState` com `?id=`.
- `?id=1512` na URL abre direto naquele personagem.
- **Aceite:** Suoming → Lily → Suoming sem piscar, sem avatar duplicado ou órfão e com a cor do elemento
  trocando. Recarregar com `?id=1512` abre a Lily.

### T6 — Tema do elemento na página inteira
- Ao montar o personagem, a cor `--el` "escorre": uma linha de 1px na borda direita da lateral cresce de
  cima para baixo (`scaleY` 0 → 1, 600ms) e depois fica estática.
- Aplique `--el` em `:focus-visible`, `::selection`, no `<strong>` dos textos de habilidade (cor misturada
  com `--star` a ~60%) e no sublinhado do índice ativo.
- Na troca de personagem (T5), a linha recolhe e cresce de novo com a nova cor.
- **Aceite:** Suoming fica toda roxa e Lily na cor do elemento dela, sem nenhuma cor do elemento escrita à
  mão fora do mapa `EL_COLOR` (as cores vêm de `assets/bloom.css`: `--el-*`).

### T7 — Palavras-chave vivas nas habilidades
- Os termos em `**negrito**` dentro de `skills[].description` viram `<button class="kw">`.
- O tooltip mostra **apenas dados reais**: em quais outras habilidades do mesmo personagem o termo
  aparece (nome e tipo da habilidade) e, se `data/app` tiver um glossário ou definição para o termo
  (investigue `library.json` e `details/*.json` antes), a definição. Sem definição na fonte, o tooltip
  lista só as ocorrências. **Não escreva definições à mão.**
- Clicar numa ocorrência rola até o card da habilidade e pisca a borda com `--el` (600ms).
- **Aceite:** passar o mouse em "Mente Profunda" lista as habilidades onde ela aparece, e clicar navega
  até elas. Documente no Registro se encontrou ou não fonte de definições.

### T8 — Atalhos de teclado
- `J`/`K`: próxima e anterior seção. `1`/`2`/`3`: vão direto para cada seção. `G` duas vezes: topo. `[`/`]`:
  personagem anterior e próximo em RECENTES (usa a T5).
- Ignore atalhos quando o foco estiver em `input`, `textarea` ou `[contenteditable]`, ou com
  Ctrl/Alt/Meta pressionado.
- O índice da lateral pisca o item de destino (`.toc a.on` com um pulso de 300ms).
- `?` abre um overlay pequeno com a lista de atalhos; `Esc` fecha.
- **Aceite:** toda a navegação da página funciona sem mouse.

## 3. Verificação (obrigatória ao fim de cada tarefa)

1. Suba o servidor `prototype` e abra a página no navegador do app.
2. Teste em 1440×800, 1024×768 e 768×1024, com screenshots em `scrollTop` 0, 130 (meio do voo), 260 e no
   fim da página.
3. Console sem erros. Todas as `<img>` com `naturalWidth > 0`.
4. Teste com `prefers-reduced-motion: reduce` emulado.
5. Registre o resultado no **Registro de execução** abaixo: o que foi feito, o que foi verificado, o que
   ficou de fora e por quê.

## 4. Entrega

- `prototype/hero-collapse.html` atualizado (e um `.js` separado, se o arquivo passar de ~600 linhas).
- `prototype/tools/extract-demo-char.js` com suporte a múltiplos ids. O `hero-collapse.data.js` é
  regenerado, nunca editado.
- Registro de execução preenchido. Nenhum commit.

---

## Registro de execução

<!-- preencher: tarefa · decisões · verificação · pendências -->
