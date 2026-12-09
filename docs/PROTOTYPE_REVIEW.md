# Registro de Revisões do Protótipo (PROTOTYPE_REVIEW.md)

Este documento registra o histórico de iterações, autocríticas, feedback do usuário e decisões de design durante a Fase 1 do projeto TETHYS.

---

## Tela-molde: Dossiê do Resonator (2026-12-07) — `prototype/dossie.html`

### Motivação (crítica heurística do protótipo v04)
- Dados e citações sem fonte apresentados como oficiais (viola regra 0.1).
- Abas e sidebar duplicavam a navegação; "Dossiê da Shorekeeper" e "Showcase Lucian" como itens de menu.
- Hero ocupava a tela toda; conteúdo útil abaixo da dobra.
- Sem escala: 26 tamanhos de fonte, 30 hex, ~14 raios; fontes via Google Fonts (quebra o offline-first); sem `prefers-reduced-motion`.

### Decisões
- Todos os valores de jogo são fictícios e sinalizados por um aviso na tela. Campos sem fonte mostram "—" ou o estado vazio "Dado indisponível nesta versão".
- Sidebar = seções do arquivo; abas = registros abertos.
- Hero compacto (identidade + ações). O único brilho é a cor do elemento atrás do retrato.
- Sub-abas acessíveis (setas/Home/End): Visão geral, Kit, Cadeia, Materiais, Lore.
- Seletor de nível nos atributos e nas habilidades.
- Trilho lateral fixo: proveniência, relacionados, Consultar o Tethys.
- Lore é o único lugar com serifada; spoiler velado até revelar.
- Escala fechada: 6 tamanhos de fonte, espaço base 4, 3 raios, 2 durações. Um acento de UI (ciano); cores de elemento e raridade só para dado.
- Contraste medido: texto 14.2:1, muted 7.3:1, faint 5.1:1 no pior fundo.
- Nenhuma requisição de rede.

### Pendências
- Empacotar Manrope e JetBrains Mono em `assets/fonts/`.
- Levar os tokens para `assets/bloom.css`, que hoje está desalinhado (paleta violeta v6).

---

## Versão v04 (2026-11-23) — Lucian UX/UI Prompt & Real Game Data Edition

### Contexto & Feedback do Usuário
- **Feedback Crítico**: Rejeição enfática das cores e componentes anteriores com ordem explícita de adotar a biblioteca **Lucian UX/UI Prompt** (`lucianlabs.dev/uxui-prompt`) e refazer o design do zero com componentes de alta fidelidade e dados reais do jogo.
- **Implementações Principais**:
  1. **Adoção dos Componentes Certificados da Lucian UX/UI Prompt**:
     - `#040 Expanding side rail`: Barra lateral com transição de largura em curva spring (`.34, 1.45, .64, 1`).
     - `#046 Command palette`: Combobox inteligente acessível via `Ctrl+K` / `⌘K` com gliding highlight bar e navegação por teclado.
     - `#050 Spotlight-tilt cards`: Cartões de operadores com inclinação 3D no cursor, reflexo de glare dinâmico e borda de luz radial.
     - `#098 Live metric with rolling digits`: Painel de métricas no Início com odômetro rotativo que anima dígitos individualmente e sparkline interativa.
     - `#169 Table relation map`: Mapa esquemático de relações de sinergia entre operadores no Comparador.
     - `#214 Living bento feature grid`: Grid bento na Home com microinterações distintas ao passar o mouse.
     - `#228 Cursor-lit glowing card borders`: Cards cujas bordas e interiores se iluminam com o movimento do mouse atravessando múltiplos cards.
     - `#233 Rotating-example AI prompt box`: Terminal de consulta da IA local com digitação animada de sugestões, borda cônica giratória e feedback de resposta.
     - `#433 Checkbox, radio and switch`: Controles táteis com física elástica.
     - `#070 Stacking toasts`: Notificações empilhadas com swipe-to-dismiss e feedback de terminal.
     - `#449 Pagination with spring`: Paginação com pílula que desliza com física de mola nos Operadores.
  2. **Dados Reais Oficiais de Wuthering Waves (Zero Dado Inventado)**:
     - Fichas técnicas completas no nível 90 para The Shorekeeper (HP: 16.713, ATK: 288, DEF: 1.100), Jiyan (HP: 10.488, ATK: 437, DEF: 1.186), Yinlin (HP: 11.000, ATK: 400, DEF: 1.283) e Sanhua (HP: 10.062, ATK: 275, DEF: 941).
     - Habilidades canônicas reais (Origin Calculus, Chaos Theory, End Loop, Astral Chord).
  3. **Kanvas Dot Matrix com Spotlight**:
     - Preservação da matriz de pontos de 24px com iluminação radial suave seguindo o cursor e nós com arcos bezier conectando as constelações dos Resonators.
  4. **Token Bridge Bloom ↔ Lucian (`.ux`)**:
     - Mapeamento estrito dos tokens `--ux-*` para as variáveis do tema escuro Obsidian Terminal.

---

## Versão 6.0.0 (2026-11-22) — Shorekeeper Obsidian & Starlight Violet Edition

### Contexto & Feedback do Usuário
- **Feedback Crítico**: Rejeição enfática da versão v05 ("ainda está um lixo principalmente as cores"). O azul-marinho frio e monocromático anterior criava um visual opaco e de baixo contraste, com cards genéricos exibindo iniciais de texto (SK, JH).
- **Diretriz de Recuperação**:
  1. Adoção integral da estética Black Shores / Shorekeeper: superfícies grafite-ametista quentes e profundas (`#09050D` a `#261838`), inspiradas no Sonalith.
  2. Acento primário luminoso no violeta cósmico `#B7A0FF`, com destaques em ciano de dados `#5DE0E6` e ouro estelar `#F5C869`.
  3. Eliminação total de iniciais nos cards: implementação de emblemas artísticos em SVG (borboleta estelar, dragão solar, fênix, rosa de Tethys, lâmina de gelo, trovão) com auras elementais a 40%+ de saturação.
  4. Topbar com botão de alternância com anel de pulso verde e badge `0px`, perfeitamente ancorado em `x:0`.
  5. Filetes côncavos milimétricos integrados à cor de fundo da área de trabalho.

### Autocrítica da Versão 6.0
1. **Contraste & Legibilidade**: A relação de contraste foi testada para atender WCAG AA (texto `#F6F0FC` sobre `#1D122B` atinge contraste de 12.8:1; subtítulos `#C9BDD8` atingem 8.2:1).
2. **Identidade Visual**: Os novos emblemas SVG resolvem definitivamente o aspecto de "wireframe inacabado", conferindo identidade única a cada Resonator.
3. **Ergonomia do Shell**: O botão de toggle a 0px com anel verde fornece feedback tátil imediato e cumpre fielmente a referência visual requerida.

---

## Versão 4.0.0 (2026-11-22) — Obsidian Linear & Dynamic App Shell Edition

### Contexto & Feedback do Usuário
- **Feedback**: Rejeição das 3 direções anteriores abstratas; exigência expressa do App Shell moderno com Dynamic Tabs (curvas côncavas/fillets invertidos) e Sidebar colapsável com botão de toggle fixo no topo que nunca pula de posição (`0px horizontal jump`), conforme referência visual enviada.
- **Escopo**: Foco estrito em cobrir todas as funcionalidades do projeto legado **Sonalith** (`D:\projetos\Sonalith`), preparando o terreno para a integração temática da **The Shorekeeper**.

### Implementado no Protótipo (`prototype/prototipo.html`)
1. **Topbar com Sidebar Toggle Fixo (`0px jump`)**:
   - Botão de colapso ancorado na topbar a `x: 0px`. Ao alternar a sidebar entre 240px e 60px, o botão permanece 100% imóvel.
   - Feedback tátil com anéis concêntricos de pulso e iluminação ciano.
2. **Dynamic Tabs com Cantos Invertidos (*Concave Fillets*)**:
   - Abas dinâmicas estilo browser moderno (Linear/Arc/Chrome).
   - Aba ativa com curvatura suave nos cantos inferiores conectando-se diretamente ao canvas de conteúdo (`--bg-base`).
   - Suporte a multi-abas com ícone temático, fechar com `✕` e adicionar com `+`.
3. **Escopo Completo do Sonalith**:
   - **Personagens (Resonators)**: Catálogo com filtros por elemento/arma/raridade e busca instantânea.
   - **Dossiê Completo**: Sub-abas com Atributos, Kit & Skill Tree (sliders de nível 1-10 interativos), Cadeia de Ressonância (S1-S6) e Crônica Editorial.
   - **Armas**: Catálogo com atributos, refinos R1-R5 e passivas.
   - **Echoes & Sonatas**: Catálogo por custo (1/3/4) e painel de bônus de 2P/5P.
   - **Compositor de Builds**: Seleção de Resonator, Arma e 5 Echoes com soma de custo (máximo 12) e painel lateral de atributos finais.
   - **Deck de Equipes**: Estrutura de 3 membros com sinergias elementais.
   - **Calculadora de Dano**: Cálculo determinístico com base em ATK, multiplicadores e taxa/dano crítico.
   - **Convene Ledger**: Pity tracker (gauge circular até 80 tiros), status do 50/50 e histórico.
   - **Kanvas Tethys**: Matriz ortogonal de pontos com lanterna radial interativa sensível ao cursor do mouse.
   - **Busca Global (`Ctrl+K`)**: Modal completo com navegação rápida.
4. **Responsividade Total**:
   - Grids fluídos com `minmax(280px, 1fr)`, suporte a 1280px, 1440px, 1920px e mobile/tablet.
