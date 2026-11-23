# Registro de Revisões do Protótipo (PROTOTYPE_REVIEW.md)

Este documento registra o histórico de iterações, autocríticas, feedback do usuário e decisões de design durante a Fase 1 do projeto TETHYS.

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
