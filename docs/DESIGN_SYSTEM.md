> **Obsoleto (Bloom 4.0).** Substituído em 2026-12-07 pelo Bloom 7 — ver `docs/DESIGN_DIRECTION.md`. Este arquivo será reescrito quando os componentes do Bloom 7 existirem.

# Design System Bloom — Obsidian Linear & Dynamic App Shell Edition

> **Sistema Visual do TETHYS (Terminal de Arquivo de Dados da Black Shores)**  
> **Direção de Design:** Obsidian Linear • App Shell Dinâmico • Multi-Tab Concave Fillets  
> **Versão:** 4.0.0  
> **Idiomas:** Português do Brasil (PT-BR) com suporte em Inglês (EN).

---

## 1. Princípios e Arquitetura do App Shell

O **Bloom 4.0** adota a arquitetura de desktop moderna inspirada em ferramentas como Linear, Arc e Raycast, integrando todas as features do ecossistema **Sonalith** com a identidade tecnológica da **Black Shores** e de **The Shorekeeper**:

1. **Sidebar Toggle Fixo (`0px Horizontal Jump`)**:
   - O controle de recolher/expandir o menu lateral é posicionado na topbar fixa extrema à esquerda (`x: 0px` de deslocamento relativo).
   - Ao expandir (240px) ou recolher (60px em modo compacto de ícones), **o botão de toggle nunca muda de posição**. O usuário pode clicar sucessivamente sem deslocar o cursor do mouse.
   - Indicador de anéis concêntricos táteis (*glow rings*) no hover/foco.

2. **Dynamic Tabs com Cantos Invertidos (*Concave Fillets*)**:
   - Sistema de abas dinâmicas estilo browser/workspace moderno.
   - A aba ativa conecta-se à área de trabalho principal através de curvas côncavas fluidas nos cantos inferiores (`radial-gradient` invertido), fundindo a cor da aba com a cor do canvas de conteúdo (`--bg-base`).
   - Cada aba conta com ícone temático, título da instância, botão de fechar (`×`) e botão de nova aba (`+`).
   - Permite manter instâncias simultâneas abertas (ex.: Catálogo de Resonators, Dossiê da Shorekeeper, Build de Combate, Calculadora e Pity Tracker) sem perda de contexto.

3. **Responsividade Total e Densidade Fluida**:
   - Layout construído com unidades relativas (`clamp()`, `minmax()`), grids responsivos e quebra inteligente para visualização impecável em 1280px, 1440px, 1920px e telas menores.
   - Em telas < 1024px, a sidebar colapsa automaticamente para o modo de ícones compactos (60px).

4. **Escopo Canônico Completo do Sonalith**:
   - **Arquivo**: Resonators (Catálogo + Dossiê com Skill Tree e Resonance Chain), Armas, Echoes, Sonata Effects.
   - **Planejamento**: Compositor de Builds (1 Arma + 5 Echoes respeitando custo 12), Equipes (3 Resonators + sinergias).
   - **Análise**: Calculadora de Dano determinística.
   - **Sistema**: Convene Ledger (Pity Tracker de 80 tiros e histórico), Busca Global (`Ctrl+K`), Kanvas Dot Matrix da Shorekeeper.

---

## 2. Tokens Cromáticos — Obsidian Linear

### 2.1 Superfícies
| Token | Hex | Função |
|---|---|---|
| `--bg-void` | `#08090C` | Fundo absoluto da topbar e canvas externo |
| `--bg-base` | `#0E1015` | Fundo principal da área de trabalho e aba ativa |
| `--bg-surface` | `#14171F` | Fundo de cards, painéis e sidebar |
| `--bg-raised` | `#1C202B` | Hover de itens, controles e sub-painéis |
| `--bg-overlay` | `#222736` | Modais (`Ctrl+K`), menus suspensos e tooltips |

### 2.2 Bordas e Foco
| Token | Valor / Hex | Função |
|---|---|---|
| `--border` | `rgba(255, 255, 255, 0.08)` | Bordas nítidas de 1px em painéis e inputs |
| `--border-strong` | `rgba(255, 255, 255, 0.16)` | Elementos selecionados e hover de cards |
| `--border-active` | `#00F2FE` | Contorno de foco tático e anel de seleção |

### 2.3 Tipografia
| Família | Uso |
|---|---|
| `Manrope` | Interface principal, botões, títulos de abas e labels (400, 500, 600, 700) |
| `JetBrains Mono` | Telemetria, códigos de registro (`ARQ-RES-01`), valores numéricos, stats e pity |
| `Cormorant Garamond` | Crônicas, histórias e lore confidencial no dossiê |

### 2.4 Acentos Tecnológicos
- **`--accent-cyan` (`#00F2FE` / `#38BDF8`)**: Ciano tecnológico de ação, dados ao vivo e abas ativas.
- **`--accent-gold` (`#F5C842`)**: Ouro estelar para raridade 5★ e nós mestres de ressonância.
- **`--accent-purple` (`#A58BE8`)**: Raridade 4★.
- **`--accent-lament` (`#FF3B5C`)**: Alertas de quarentena, perigo e spoiler.

### 2.5 Elementos de Wuthering Waves
- **Glacio**: `#7FD0F2`
- **Fusion**: `#F0784A`
- **Electro**: `#B286F2`
- **Aero**: `#5EE0B0`
- **Spectro**: `#F2DC72`
- **Havoc**: `#D4467E`

---

## 3. Matriz de Componentes e Telas

1. **App Shell**: Topbar fixa com botão de toggle estático (`0px`), trilha de Dynamic Tabs com abas em curvas côncavas (*fillets*), busca rápida `Ctrl+K` e indicador de sincronização.
2. **Sidebar**: Colapsável (240px ↔ 60px) com grupos temáticos (Arquivo, Planejamento, Análise, Sistema), ícones alinhados e tooltips no estado recolhido.
3. **Catálogo de Resonators**: Filtros múltiplos (elemento, arma, raridade, pesquisa), ordenação e grid responsivo de cartões técnicos.
4. **Dossiê do Resonator**: Navegação por sub-abas (Visão Geral, Kit & Skill Tree, Resonance Chain S1-S6, Materiais e Lore).
5. **Compositor de Builds**: Seleção de Resonator, Arma, 5 slots de Echoes com soma de custo (máximo 12) e cálculo automático de estatísticas finais.
6. **Deck de Equipes**: Estrutura de 3 personagens com papéis (Main DPS, Sub DPS, Suporte) e análise de sinergias.
7. **Calculadora de Dano**: Estimativa de dano por ataque, habilidade e liberação de ressonância.
8. **Convene Ledger**: Pity tracker (contagem até 80 tiros), status do 50/50, histórico com badges de raridade.
9. **Kanvas Tethys**: Matriz ortogonal de pontos com lanterna radial (*spotlight*) e nós de constelação estelar da Shorekeeper.

---

## 4. Integração com Lucian UX/UI Prompt (`lucianlabs.dev/uxui-prompt`)

O sistema adota elementos certificados da biblioteca **Lucian UX/UI Prompt** para elevar o acabamento tátil, as transições com física de mola (*spring*) e microinterações de alta precisão:

| Elemento | ID | Localização no Protótipo | Adaptação Realizada |
|---|---|---|---|
| **Expanding side rail** | `#040` | Barra lateral (`sidebar`) | Mapeado para abas de trabalho Tethys, transição de largura via `--ux-spring` |
| **Command palette** | `#046` | Busca Global (`Ctrl+K`) | Combobox tátil, filtragem com realce de caracteres e navegação por teclado |
| **Spotlight-tilt news card** | `#050` | Catálogo de Operadores | Inclinação 3D sob o cursor, reflexo de *glare* e moldura radial de luz elemental |
| **Live metric with rolling digits** | `#098` | Telemetria no Início | Odômetro que anima dígitos individualmente e sparkline interativa com dados de HP/ATK |
| **Table relation map** | `#169` | Comparador & Sinergias | Mapa esquemático de relações de Concerto e suporte entre operadores |
| **Living bento feature grid** | `#214` | Overview no Início | Grade bento interativa com microinterações distintas ao passar o mouse |
| **Cursor-lit glowing card borders** | `#228` | Módulos de Exploração | Luz de cursor que se espalha pelas bordas e interiores dos cards vizinhos |
| **Rotating-example AI prompt box** | `#233` | Terminal da IA | Digitação animada de sugestões, borda cônica giratória e feedback de consulta |
| **Checkbox, radio and switch** | `#433` | Showcase & Filtros | Controles táteis com física elástica de mola para seleção de parâmetros |
| **Stacking toasts** | `#070` | Notificações do Terminal | Toasts empilhados com swipe horizontal e auto-dismiss com barra de tempo |
| **Pagination with spring** | `#449` | Paginação do Catálogo | Pílula com mola que salta entre páginas de dados |

