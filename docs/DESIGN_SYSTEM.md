# Design System Bloom — Black Shores Terminal Puro (Shadcn / Radix Edition)

> **Sistema Visual do TETHYS (Terminal de Arquivo de Dados da Black Shores)**  
> **Direção de Design:** Terminal Puro de Inteligência & Componentes Shadcn / Radix  
> **Versão:** 3.0.0  
> **Idiomas:** Português do Brasil (PT-BR) com suporte em Inglês (EN).

---

## 1. Princípios de Frontend Design

O **Bloom 3.0** foi totalmente reconstruído seguindo as diretrizes de **frontend-design** para eliminar vícios visuais de IA e entregar um terminal de arquivo clínico, elegante e funcional:

- **Componentes Shadcn / Radix:** Estrutura atômica (*Card*, *Button*, *Input*, *Badge*, *Dialog*, *Tabs*) com raio de borda tático cirúrgico (`4px`) e bordas funcionais de 1px.
- **Preto Carvão Absoluto:** Superfícies neutras sem saturação azulada artificial (`#050508`, `#090A0F`, `#0F1117`, `#161922`), garantindo imersão no arquivo terminal.
- **Acento Ciano Cirúrgico Frio (`#00F2FE`):** Ponto focal de ação e telemetria viva.
- **Lore Editorial em Cormorant Garamond:** Contraste deliberado entre o terminal de precisão e a crônica de arquivo em tom pergaminho estelar (`#EAE6DF`).
- **Gastar a audácia em um só lugar:** O **Kanvas Interativo** com a matriz de pontos (*Dot Matrix Grid*) e lanterna radial (*spotlight*) é o momento memorável da interface.

---

## 2. Tokens Cromáticos

### 2.1 Superfícies
| Token | Hex | Função |
|---|---|---|
| `--bg-abyss` | `#050508` | Fundo absoluto do Kanvas e canvas exterior |
| `--bg-deep` | `#090A0F` | Fundo base da janela do terminal |
| `--bg-card` | `#0F1117` | Cards, painéis e tabelas Shadcn |
| `--bg-raised` | `#161922` | Hover de cards, botões secundários e nós elevados |
| `--bg-overlay` | `#1C1F2B` | Modais, popovers e gaveta da IA |

### 2.2 Bordas e Foco
| Token | Hex | Função |
|---|---|---|
| `--border` | `#1F222E` | Borda padrão de 1px em cards e inputs |
| `--border-strong` | `#2E3344` | Borda de elementos selecionados |
| `--ring` | `#00F2FE` | Anel de foco acessível |

### 2.3 Tipografia
| Token | Hex | Função |
|---|---|---|
| `--text` | `#F4F5F8` | Texto principal de alto contraste |
| `--text-muted` | `#8B92A5` | Descrições e rótulos secundários |
| `--text-faint` | `#52586B` | Metadados e placeholders atenuados |
| `--ink-lore` | `#EAE6DF` | Tom de pergaminho editorial para crônicas de lore |

### 2.4 Acentos
- **`--accent-cyan` (`#00F2FE`)**: Ciano cirúrgico de ação, seleção e dados ao vivo.
- **`--accent-gold` (`#F5C842`)**: Ouro estelar para raridades 5★ e nós mestres.
- **`--accent-lament` (`#FF3B5C`)**: Alerta de perigo, Tacet Discord e spoiler.

---

## 3. Matriz de Componentes Shadcn / Radix

| Componente | Anatomia | Comportamento |
|---|---|---|
| **Button** | Variantes: `default` (ciano), `secondary`, `outline`, `ghost`, `destructive` | Altura de 36px, raio de 4px, foco acessível via ring, suporte a ícones Lucide |
| **Input** | Altura de 36px, fundo `#090A0F`, borda `#1F222E` | Foco ciano com anel de 1px, estado de erro com `#FF3B5C` |
| **Select** | Trigger com altura de 36px, chevron SVG e lista popover | Suporte a navegação por teclado e foco acessível |
| **Switch** | Pílula com 40x22px, base `#2E3344` e estado ativo `#00F2FE` | Toggle tático para quarentena e filtros com transição suave |
| **Slider** | Trilho de 6px com preenchimento em ciano e manípulo de 16px | Ajuste contínuo com feedback numérico em JetBrains Mono |
| **Accordion** | Trigger com chevron rotativo 180° e container expansível | Colapso/expansão suave para diretrizes e manuais |
| **Card** | `CardHeader`, `CardTitle`, `CardDescription`, `CardContent` | Borda 1px, sem colchetes decorativos desnecessários |
| **Badge** | Pílula com raio de 4px, tipografia mono tabular de 11px | Variantes: `cyan`, `gold`, `lament`, `default` |
| **Kanvas** | Fundo `#050508` com matriz de pontos em 24px | Spotlight radial que ilumina os pontos sob o cursor em `#00F2FE` (Imagem 1) |
