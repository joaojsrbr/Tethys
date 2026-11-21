# Diário de Alterações (Changelog do Projeto TETHYS)

Todas as alterações notáveis no escopo, arquitetura e especificações do projeto são documentadas neste arquivo.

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
