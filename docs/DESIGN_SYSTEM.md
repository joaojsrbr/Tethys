# Design System Bloom — Especificação Técnica Oficial

> **Sistema Visual do TETHYS (Terminal de Arquivo de Dados da Black Shores)**  
> **Tagline:** "Observar. Registrar. Lembrar."  
> **Status:** Homologado / Fase 1  
> **Idiomas:** Português do Brasil (PT-BR) com suporte internacional em Inglês (EN).

---

## 1. Conceito e Direção de Arte

O **Bloom** traduz a atmosfera da **Black Shores**: uma organização secreta sediada num arquipélago remoto que monitora e mitiga o Lament através do sistema central Tethys. O usuário interage com um terminal arquivístico de dados clínicos, silenciosos e de luxo técnico.

- **Dualidade Visual:** O terminal frio e preciso de alta tecnologia serve de moldura para dossiês históricos e crônicas com **tipografia editorial quente**, criando o efeito de um documento confidencial impresso projetado sob a lente de um console avançado.
- **Tema:** Dark theme exclusivo com modo de alto contraste para acessibilidade.
- **Elevação:** Estabelecida exclusivamente por saltos de luminância nas superfícies (`#06080A` → `#0A0E12` → `#0F151A` → `#151D24` → `#1B252D`), abolindo sombras difusas no chrome.

---

## 2. Tokens Cromáticos

### 2.1 Superfícies
| Token | Hex | Papel |
|---|---|---|
| `--bg-abyss` | `#06080A` | Fundo absoluto, tela de fundo sob modais e canvas exterior |
| `--bg-deep` | `#0A0E12` | Superfície base da aplicação e janelas |
| `--bg-panel` | `#0F151A` | Painéis centrais, cartões de arquivo e tabelas |
| `--bg-raised` | `#151D24` | Elementos elevados, estados hover de registros e botões |
| `--bg-overlay` | `#1B252D` | Modais, caixas de diálogo, toasts e tooltips |

### 2.2 Linhas e Contornos
| Token | Hex | Papel |
|---|---|---|
| `--line` | `#1A242C` | Divisores sutis internos de 1px |
| `--line-strong` | `#26343F` | Bordas de contorno e brackets normais |
| `--line-focus` | `#33454F` | Anéis neutros de seleção |

### 2.3 Camada Tipográfica
| Token | Hex | Papel |
|---|---|---|
| `--text` | `#ECEFF1` | Títulos principais e textos de máxima legibilidade |
| `--text-dim` | `#93A1AB` | Descrições secundárias e cabeçalhos inativos |
| `--text-faint` | `#5B6872` | Metadados, códigos de registro e labels atenuados |
| `--ink-bone` | `#E6E1D6` | Cor pergaminho/osso para parágrafos de narrativa e lore |

### 2.4 Acentos Semânticos
- **`--accent-tethys` (`#6FE3DC`)**: Ações primárias, foco tátil, links internos, status ativo e dados ao vivo.
  - Variações: preenchimento a 12% (`rgba(111,227,220,0.12)`), borda a 32% (`rgba(111,227,220,0.32)`), glow a 18%.
- **`--accent-lament` (`#D1465A`)**: Avisos de perigo, anomalias Tacet, corrupção, spoiler veils e estados de erro.
- *Regra Estrita:* Nunca utilizar ambos os acentos no mesmo componente, exceto na matriz do comparador.

### 2.5 Camada de Dados (Data Visualization)
*Reservada exclusivamente para estatísticas e entidades do jogo, nunca no chrome da UI.*
- **Glacio:** `#7FD0F2`
- **Fusion:** `#F0784A`
- **Electro:** `#B286F2`
- **Aero:** `#5EE0B0`
- **Spectro:** `#F2DC72`
- **Havoc:** `#D4467E`
- **Raridade 5★ Ouro:** `#E3C27A`
- **Raridade 4★ Púrpura:** `#A58BE8`

---

## 3. Tipografia

1. **Cormorant Garamond / EB Garamond (Serif):**
   - Camada editorial impressa, títulos de dossiê e narrativa.
   - Hero: `72px / line-height 0.95 / peso 500`
   - H1: `48px / line-height 1.1 / peso 500`
   - H2: `32px / line-height 1.2 / peso 500`
   - Lore Body: `19px / line-height 1.7 / peso 500` na cor `--ink-bone`
2. **Manrope (Sans-serif):**
   - Toda a interface, navegação, inputs e diálogos do usuário.
   - H3: `22px / line-height 1.3 / peso 600`
   - Body: `15px / line-height 1.65 / peso 400`
   - Small: `13px / line-height 1.5 / peso 400`
3. **JetBrains Mono (Monospaced):**
   - Dados tabulares, códigos de registro e telemetria.
   - Data: `11px / uppercase / tracking 0.14em / tabular-nums`
   - Code: `13px / normal / peso 400`

---

## 4. Motivos de Assinatura

1. **Cantos em Colchete (Bracket Corners):** Marcas angulares em L nos quatro cantos dos painéis. Comprimento de 8px em repouso, expandindo suavemente para 14px no hover na cor `--accent-tethys`.
2. **Anéis de Sonar:** Círculos concêntricos em expansão suave com ciclo de 3s no avatar do dossiê, busca ativa e skeletons de carregamento.
3. **Código de Registro Fantasma:** Código de proveniência (ex: `ARQ-RES-0042`) gravado em marca d'água mono grande a 6% de opacidade no cabeçalho do dossiê.
4. **Black Bloom:** Flor estilizada geométrica de 5 pétalas em SVG a 3% de opacidade nos fundos e transições de seção.
5. **Barras de Dados (2px):** Réguas analíticas milimétricas finas para demonstrar parâmetros de combate.
6. **Véu de Spoiler (Spoiler Veil):** Área desfocada com aviso de confidencialidade e botão em `--accent-lament` para revelação consentida de história.

---

## 5. Telas do Sistema Homologadas no Stitch

O sistema visual completo foi modelado e homologado com o **Gemini 3.8 Flash** no projeto **TETHYS — Bloom Design System** (`projects/4699341831204923994`):

| # | Tela | ID do Screen | Descrição |
|---|---|---|---|
| **01** | Tokens & Fundações | `5eee64dc1c4c47aeb651818c6369f5d3` | Showcase completo de paleta cromática, tipografia e espaçamento |
| **02** | Componentes Interativos (Parte 1) | `52ddc5715f9c4bdc9234aab9de2d9618` | Botões, inputs, switches, sliders, chips e badges em todos os estados |
| **03** | Componentes Interativos (Parte 2) | `37da92cb430e4069b400b0e3ed1003b2` | Toasts, modais, tooltips, skeletons de sonar, tabelas e spoiler veil |
| **04** | Application Shell Layout | `452b6d769c7e4f0e9308857c5def23bd` | Moldura canônica com Side Rail (expandido/colapsado) e top bar |
| **05** | Terminal Central de Arquivo (Home) | `a6dbf7bd29e74202947cb2f44bd427dd` | Busca hero com sonar, grid de atalhos rápidos e dossiês recentes |
| **06** | Lista de Seção: Resonators (ARQ-02) | `795c120f17d041239e01714c88099fc8` | Filtros taxonômicos de elementos/armas e grade de cards com brackets |
| **07** | Dossiê Individual de Resonator | `05838bb5c6fd424193aff31a60eae773` | Lore em Cormorant Garamond, pull quote, especificações e proveniência |
| **08** | Matriz Comparativa (ARQ-CMP-01) | `427b3d46ecd84f1db9083fc97d0d2347` | Comparação lado a lado com barras de dados e papéis táticos |
| **09** | IA Tethys & Paleta de Comandos | `5b4d3bdd0f1544a2bb719b1dd829c04f` | Modal Ctrl+K agrupado e gaveta RAG "Consultar o Tethys" com citações |

---

## 6. Implementação no App Rust (Dioxus)

Conforme a seção 7.7 do briefing, os arquivos gerados servem de base direta:
- `assets/bloom.css` contém os tokens e estilos compartilhados sem alteração.
- Cada componente RSX do Dioxus consome diretamente as classes CSS declaradas no Bloom (`bracket-box`, `btn-primary`, `badge-element`, etc.).
- Os testes de regressão visual compararão as capturas de tela do app compilado contra as telas de referência geradas acima.
