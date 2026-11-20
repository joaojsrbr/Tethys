# Design System Bloom — Especificação Técnica Oficial (Shorekeeper Edition)

> **Sistema Visual do TETHYS (Terminal de Arquivo de Dados da Black Shores)**  
> **Inspiração Canônica:** The Shorekeeper & Black Shores Oceanic Archive  
> **Tagline:** "Observar. Registrar. Lembrar."  
> **Status:** Homologado / Revisão de Perfeição (Fase 1)  
> **Idiomas:** Português do Brasil (PT-BR) com suporte internacional em Inglês (EN).

---

## 1. Conceito e Direção de Arte

O **Bloom** traduz visualmente a essência das **Black Shores** e de sua guardiã suprema, **The Shorekeeper**. Ele abandona pretos neutros sem vida em favor de superfícies cósmicas abissais e índigo-ardósia, complementadas pelo brilho bioluminescente da borboleta espectral e das marés de ressonância do sistema Tethys.

- **Dualidade Visual:** Terminal de alta inteligência de dados com moldura fria e precisa, contrastando com dossiês históricos e crônicas em **tipografia editorial quente**, além do **Kanvas estelar em matriz de pontos (Dot Grid)**.
- **Elevação sem Sombras:** Gradiente discreto de luminância entre superfícies (`#070A13` → `#0B0F19` → `#101626` → `#162035` → `#1D2A45`), dispensando drop-shadows artificiais no chrome.

---

## 2. Tokens Cromáticos da Shorekeeper

### 2.1 Superfícies Cósmicas & Abissais
| Token | Hex | Papel |
|---|---|---|
| `--bg-abyss` | `#070A13` | Fundo absoluto do Kanvas infinito e canvas de fundo |
| `--bg-deep` | `#0B0F19` | Superfície base da aplicação (a noite cósmica de Tethys) |
| `--bg-panel` | `#101626` | Painéis, cards de arquivo e tabelas em índigo-ardósia |
| `--bg-raised` | `#162035` | Elementos elevados, hover de registros, botões e nós de grafo |
| `--bg-overlay` | `#1D2A45` | Modais, caixas de diálogo, toasts e gaveta da IA |

### 2.2 Linhas e Contornos
| Token | Hex | Papel |
|---|---|---|
| `--line` | `#1D2A44` | Divisores sutis marinhos de 1px |
| `--line-strong` | `#2A3C5F` | Bordas de contorno e brackets normais |
| `--line-focus` | `#3E5685` | Anéis neutros de seleção |

### 2.3 Camada Tipográfica
| Token | Hex | Papel |
|---|---|---|
| `--text` | `#F0F5FA` | Branco perolado / seda lunar da Shorekeeper |
| `--text-dim` | `#9EADC4` | Ardósia celeste para descrições e legendas |
| `--text-faint` | `#5B6C8A` | Metadados, códigos de registro e labels atenuados |
| `--ink-bone` | `#E8EEF5` | Pergaminho estelar / tom quente para crônicas e lore |

### 2.4 Acentos Semânticos
- **`--accent-tethys` (`#58C8F5`)**: O ciano bioluminescente da borboleta espectral da Shorekeeper. Ação primária, foco tátil, links internos, status ativo e dados ao vivo.
  - Variações: preenchimento a 12% (`rgba(88,200,245,0.12)`), borda a 35% (`rgba(88,200,245,0.35)`), glow a 22%.
- **`--accent-stellar` (`#EBC778`)**: O ouro suave das estrelas, losangos e joias da Shorekeeper. Usado em raridades 5★ e destaque de nós mestres.
- **`--accent-lament` (`#E04B65`)**: Alerta de perigo, anomalias Tacet, corrupção, spoiler veils e estados de erro.
- *Regra Estrita:* Nunca utilizar acento Tethys e Lament no mesmo componente, exceto na matriz do comparador.

### 2.5 Camada de Dados (Data Visualization)
- **Glacio:** `#7FD0F2`
- **Fusion:** `#F0784A`
- **Electro:** `#B286F2`
- **Aero:** `#5EE0B0`
- **Spectro (Afinidade Shorekeeper):** `#F2DC72`
- **Havoc:** `#D4467E`
- **Raridade 5★ Ouro Estelar:** `#EBC778`
- **Raridade 4★ Púrpura:** `#A58BE8`

---

## 3. Motivos de Assinatura

1. **Kanvas Dot Grid & Spotlight (Imagem 1 de Referência):**
   - Matriz ortogonal de pontos regulares com espaçamento de 24px sobre o abismo `#070A13`.
   - Lanterna radial de foco (*spotlight*) onde os pontos sob o raio de visualização ativa ganham brilho intenso (`#EBF5FF` com leve glow ciano `#58C8F5`), criando uma sensação táctil de exploração espacial dos dados.
2. **Cantos em Colchete (Bracket Corners):** Marcas angulares em L nos quatro cantos dos painéis. Comprimento de 8px em repouso, expandindo para 14px no hover na cor `--accent-tethys`.
3. **Anéis de Sonar:** Círculos concêntricos pulsantes (ciclo de 3s) no avatar da Shorekeeper, busca ativa e nós de grafo.
4. **Código de Registro Fantasma:** Código de proveniência (ex: `ARQ-RES-0050`) em marca d'água mono grande a 6% de opacidade no cabeçalho do dossiê.
5. **Arestas de Ressonância com Partículas em Fluxo:** Traçados curvos bezier com partículas pontilhadas fluindo entre entidades conectadas no Kanvas.
6. **Véu de Spoiler (Spoiler Veil):** Área desfocada com aviso de confidencialidade e botão em `--accent-lament`.

---

## 4. Telas do Sistema Homologadas no Stitch

O sistema visual completo foi modelado e homologado com o **Gemini 3.8 Flash** no projeto **TETHYS — Bloom Design System** (`projects/4699341831204923994`):

| # | Tela | Screen ID | Resolução | Escopo e Destaques |
|---|---|---|---|---|
| **01** | **Tokens & Fundações** | `5eee64dc1c4c47aeb651818c6369f5d3` | 2560×9522 | Paleta cósmica da Shorekeeper, tipografia e réguas de 4px |
| **02** | **Componentes (Parte 1)** | `52ddc5715f9c4bdc9234aab9de2d9618` | 2560×9062 | Botões, inputs, switches, sliders, chips e badges em todos os estados |
| **03** | **Componentes (Parte 2)** | `37da92cb430e4069b400b0e3ed1003b2` | 2560×5888 | Toasts semânticos, modal com brackets, tooltips, skeletons e spoiler veil |
| **04** | **Application Shell Layout** | `452b6d769c7e4f0e9308857c5def23bd` | 2560×2048 | Side rail (248px expandido e 72px colapsado), top bar de 48px e drawer da IA |
| **05** | **Terminal Central (Home)** | `a6dbf7bd29e74202947cb2f44bd427dd` | 2560×3004 | Busca hero com sonar, atalhos rápidos e dossiês recentes da Black Shores |
| **06** | **Lista de Resonators (ARQ-02)** | `795c120f17d041239e01714c88099fc8` | 2560×3444 | Filtros taxonômicos de elemento/arma/raridade e grid de cards arquivísticos |
| **07** | **Dossiê de Resonator** | `05838bb5c6fd424193aff31a60eae773` | 2560×4502 | Lore editorial, pull quote, retrato com sonar rings e proveniência auditada |
| **08** | **Matriz Comparativa** | `427b3d46ecd84f1db9083fc97d0d2347` | 2560×3210 | Comparação em 3 colunas com barras métricas de 2px e papéis táticos |
| **09** | **IA & Command Palette** | `5b4d3bdd0f1544a2bb719b1dd829c04f` | 2560×2048 | Modal central ⌘K com busca agrupada + gaveta RAG com citações de dossiês |
| **10** | **Kanvas & Rede de Nós (NOVA)** | `cbd33268562b46f89d0e7c4e8c74d0d8` | 2880×2048 | **Dot Matrix Grid iluminado com spotlight radial**, nó central da Shorekeeper com asas de borboleta espectral, arestas bezier de ressonância com partículas e inspetor lateral |

---

## 5. Implementação no App Rust (Dioxus)

- `assets/bloom.css` contém os tokens e estilos compartilhados sem alteração.
- O efeito do Kanvas é renderizado via Dioxus Canvas/SVG nativo com a classe `.canvas-dot-grid` e aceleração GPU por CSS.
