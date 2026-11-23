# Diário de Alterações (Changelog do Projeto TETHYS)

Todas as alterações notáveis no escopo, arquitetura e especificações do projeto são documentadas neste arquivo.

---

## [2026-11-23] — v04: Redesign Completo com Lucian UX/UI Prompt & Dados Reais

### Adicionado
- **Integração Integral da Biblioteca Lucian UX/UI Prompt (`lucianlabs.dev/uxui-prompt`)**:
  - `#040 Expanding side rail`: Barra lateral com mola elástica spring suave e recolhimento sem descontinuidade.
  - `#046 Command palette`: Modal global com combobox inteligente, atalho `Ctrl+K` / `⌘K` e busca de comandos com glider deslizante.
  - `#050 Spotlight-tilt cards`: Cartões de operadores com inclinação 3D no cursor, reflexo de glare dinâmico e moldura de luz na cor do elemento.
  - `#098 Live metric with rolling digits`: Painel de métricas no Início com odômetro rotativo que anima dígitos individualmente e sparkline interativa.
  - `#169 Table relation map`: Mapa esquemático de relações de sinergia e suporte entre operadores no Comparador.
  - `#214 Living bento feature grid`: Grid bento na Home com microinterações distintas ao passar o mouse.
  - `#228 Cursor-lit glowing card borders`: Cards cujas bordas se iluminam dinamicamente ao movimento do mouse atravessando múltiplos cards.
  - `#233 Rotating-example AI prompt box`: Terminal de consulta da IA local com digitação animada de sugestões, borda cônica giratória e feedback de resposta.
  - `#433 Checkbox, radio and switch`: Controles com física elástica táteis.
  - `#070 Stacking toasts`: Notificações empilhadas com swipe-to-dismiss e feedback de terminal.
  - `#449 Pagination with spring`: Paginação com pílula que desliza com física de mola nos Operadores.
- **Dados Oficiais e Reais Verificados (Kuro Games / Wuthering Waves)**:
  - Fichas técnicas completas no nível 90 para The Shorekeeper (HP: 16.713, ATK: 288, DEF: 1.100), Jiyan (HP: 10.488, ATK: 437, DEF: 1.186), Yinlin (HP: 11.000, ATK: 400, DEF: 1.283) e Sanhua (HP: 10.062, ATK: 275, DEF: 941).
  - Kit de habilidades real com nomes oficiais (Origin Calculus, Chaos Theory, End Loop, Astral Chord).
  - Zero dado inventado, conforme regra inegociável do briefing.
- **Token Bridge Bloom ↔ Lucian (`.ux`)**:
  - Mapeamento completo dos tokens `--ux-*` para o tema Obsidian Black Shores Terminal (`--bg-void`, `--surface-1`, `--accent-cyan`, etc.).
- **Kanvas Tethys Preservado**:
  - Matriz de pontos regular de 24px com holofote radial reativo (spotlight) seguindo as coordenadas do cursor e constelações interativas em arcos bezier.

---

## [2026-11-22] — Bloom 6.0.0: Shorekeeper Obsidian & Starlight Violet

### Adicionado
- **Paleta Shorekeeper Obsidian & Starlight Violet**:
  - Transição de superfícies para grafite-ametista profundo e acolhedor (`--bg-void: #09050d`, `--bg-shell: #0f0916`, `--bg-base: #150d1f`, `--surface-1: #1d122b`, `--surface-2: #261838`), eliminando de vez o tom azul/índigo fosco rejeitado.
  - Acento primário luminoso no violeta/lavanda cósmico `#B7A0FF` (assinatura da Shorekeeper), com ciano estelar `#5DE0E6` e ouro celestial `#F5C869` (5★).
- **Cards com Retratos Artísticos SVG e Auras de 40%+**:
  - Remoção completa de iniciais de texto (SK, JH, etc.). Cada card agora possui um emblema ilustrado vetorial de alta precisão (Borboleta e anéis orbitais para Shorekeeper, Brasão solar do dragão para Jinhsi, Fênix para Changli, Rosa carmesim para Camellya, Lâmina de gelo para Sanhua e Marionete elétrica para Yinlin).
  - Auras elementais saturadas e vívidas em `rgba(var(--el-rgb), 0.42)`, com molduras geométricas orbitais e marca d'água técnica.
- **Toggle Fixo com Indicador de Anel Verde "0px"**:
  - Implementação fiel à referência visual do usuário: botão em `x:0, y:0` com anel concêntrico de pulso verde e badge `0px`, imune a saltos durante o colapso da sidebar.
- **Fusão Perfeita da Aba Ativa com Filetes Côncavos**:
  - Aba ativa com curvatura côncava milimétrica (`box-shadow: 6px 6px 0 6px var(--bg-base)`), fundindo-se sem costura com a área de trabalho.
- **Calculadora Interativa de Dano**:
  - Campos em tempo real para ATK, Multiplicador, Taxa Crítica e Dano Crítico com recálculo instantâneo de golpe crítico e dano médio.
- **Slider Dinâmico de Habilidade no Dossiê**:
  - Controle deslizante de nível (1 a 10) que recalcula dinamicamente multiplicadores e cura contínua.

### Alterado
- **Cores & Contraste**: Relação de contraste drasticamente ampliada; títulos em branco puro (`#FFFFFF`), texto primário em `#F6F0FC`, textos secundários em lavanda prateado (`#C9BDD8`) e bordas em `rgba(183, 160, 255, 0.16)`.
- **Kanvas Tethys**: Lanterna radial sintonizada no espectro de Tethys (`#B7A0FF` / `#5DE0E6`) com leitura de coordenadas em tempo real.

---

## [2026-11-22] — Bloom 5.0.0: Obsidian Depth — Redesign Premium Completo

### Adicionado
- **Paleta Indigo-Abissal com Profundidade**: Superfícies com subtons de índigo quente (`#060911`, `#0B0F1A`, `#101624`), eliminando pretos puros sem vida. Bordas em camadas translúcidas (`rgba(148,163,194,0.09)`) em vez de hex sólido.
- **Acento Bioluminescente (`#58C8F5`)**: Substituiu o neon agressivo `#00F2FE` por um ciano suave e sofisticado, fiel ao briefing da Shorekeeper. Ouro champagne (`#D4A85B`) para 5★.
- **Cards com Portrait Gradiente de Elemento**: Cada card de Resonator usa `color-mix()` com a cor do elemento para gerar um gradiente radial único no retrato, com moldura interna de borda sutil.
- **Iniciais Tipográficas em vez de Emoji**: Símbolos geométricos (SK, JH, CL, CM) substituíram os emoji genéricos nos retratos.
- **Código de Registro Fantasma**: Watermark `ARQ-RES-XXXX` a 3% de opacidade como marca d'água estrutural nos cards.
- **Concave Fillets via box-shadow**: Técnica de pseudo-elementos com `box-shadow` para curvas côncavas perfeitas nas abas ativas.
- **Lore em Cormorant Garamond**: Bloco narrativo com tipografia serifada quente (`--ink-lore: #E0D9CE`) e espaçamento editorial generoso.

### Alterado
- **Componentes inteiramente refeitos**: Todos os cards, botões, filtros, barras de progresso, skill cards e painéis foram redesenhados do zero, sem nenhuma dependência de lib externa (CSS puro).
- **Sidebar com identidade**: Logo da marca com gradiente ciano-púrpura, gradiente linear no item ativo, indicador lateral de 2.5px e tooltips flutuantes quando colapsada.

### Removido
- Tokens de cor mortos (`#08090C`, `#00F2FE`) e estética genérica de dashboard SaaS.

---

## [2026-11-22] — Bloom 4.0.0: Obsidian Linear & Dynamic App Shell Edition

### Adicionado
- **Topbar com Sidebar Toggle Fixo (`0px jump`)**: Controle de colapso ancorado no topo esquerdo que nunca se desloca horizontalmente quando a sidebar abre ou fecha.
- **Dynamic Tabs com Cantos Invertidos (*Concave Fillets*)**: Sistema de abas dinâmicas estilo Linear / Arc com fusão perfeita à superfície de trabalho via gradientes radiais invertidos.
- **Multi-Tab Workspace**: Permite abrir e manter instâncias simultâneas de Personagens, Dossiês, Builds, Calculadora e Pity Tracker.
- **Escopo Integral Sonalith**: Catálogo de Resonators, Dossiê com Skill Tree e Resonance Chain, Armas, Echoes (custos 1/3/4), Compositor de Builds (limite custo 12), Equipes, Calculadora de Dano determinística e Convene Ledger (pity até 80).
- **Kanvas Interativo Tethys (Shorekeeper)**: Matriz de pontos de 24px com lanterna radial estelar e nós de constelação responsivos ao cursor.

### Alterado
- **Paleta Cromática Obsidian Linear**: Superfícies escuras refinadas (`#08090C`, `#0E1015`, `#14171F`, `#1C202B`), eliminando excessos decorativos e priorizando clareza e densidade operacional.
- **Responsividade Total**: Todos os grids, cards e painéis adaptáveis com `minmax` e `clamp()`.

---

## [2026-11-20] — Bloom 3.0.0: Black Shores Terminal Puro & Shadcn / Radix Edition

### Adicionado
- **Arquitetura Shadcn / Radix Primitives**: Adoção de primitivas atômicas limpas (Button, Input, Select, Switch, Slider, Accordion, Card, Badge, Dialog ⌘K e Sheet lateral) com raio tático de 4px (`--radius: 4px`), garantindo portabilidade 1:1 para Dioxus Rust.
- **Ícones Vetoriais Lucide**: Integração de ícones vetoriais consistentes em todas as abas, botões de ação e componentes do terminal.
- **Kanvas Interativo Dot Matrix (Imagem 1)**: Matriz de pontos de 24px com lanterna radial (*spotlight*) sob o cursor que ilumina dinamicamente os pontos em ciano cirúrgico `#00F2FE` e nós selecionáveis.
- **Governança de Agente**: Instalação no escopo workspace (`.gemini/skills/`) de `frontend-design`, `grill-me`, `grilling` e `brainstorming`, com instruções em `GEMINI.md`.

### Alterado
- **Cromática Black Shores Terminal Puro**: Fundo migrado para preto carvão absoluto (`#050508`, `#090A0F`, `#0F1117`, `#161922`), eliminando saturação decorativa excessiva.
- **Contenção Estética**: Fim definitivo de colchetes e cantoneiras artificiais de IA; foco em espaçamento limpo, hierarquia tipográfica e funcionalidade clínica de terminal de inteligência.
- **Tipografia**: Manrope para controles Shadcn, JetBrains Mono para telemetria/códigos e Cormorant Garamond restrita ao corpo editorial de crônicas e lore.

---

## [2026-11-20] — Reformulação do Design System Bloom (Frontend Design & Shorekeeper Edition)

### Adicionado
- **Tela de Kanvas Interativo (ARQ-KNV-01)**: Módulo de visualização de grafos relacionais e constelações do arquivo Tethys.
- **Efeito Dot Matrix Grid & Spotlight**: Fundo em matriz ortogonal de pontos regulares com lanterna radial interativa que ilumina dinamicamente os dados sob o foco do cursor.
- **Arestas de Ressonância com Partículas**: Conexões curvas bezier com fluxo animado de luz entre operadores e entidades relacionadas.
- **Inspiração Canônica na The Shorekeeper**: Integração da paleta cromática, estética estelar e identidade da guardiã das Black Shores como centro visual do terminal.

### Alterado
- **Revisão Integral de Frontend Design**:
  - Eliminação de vícios de templates de IA (remoção de caixas repetitivas estilo SaaS card, fim de numerações decorativas artificiais, erradicação de ALL CAPS desnecessário e simplificação de botões de ação).
  - Princípio de contenção: "Gastar a audácia em um só lugar" — o Kanvas com a matriz de pontos é a experiência marcante central; a interface restante é quieta, elegante e estritamente funcional.
- **Paleta de Superfícies & Acentos**:
  - Superfícies migradas de preto neutro para tons abissais índigo-ardósia (`#070A13`, `#0B0F19`, `#101626`, `#162035`, `#1D2A45`).
  - Acento primário recalibrado para o ciano bioluminescente da borboleta espectral (`#58C8F5`).
  - Inclusão do acento ouro estelar (`#EBC778`) para nós mestres e raridade 5★.
- **PROMPT.md**: Seções 7 (Design System Bloom) e 8 (Telas) atualizadas para formalizar a Shorekeeper Edition e o Kanvas.
