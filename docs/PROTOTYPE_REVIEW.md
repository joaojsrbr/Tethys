# Registro de Revisões do Protótipo (PROTOTYPE_REVIEW.md)

Este documento registra o histórico de iterações, autocríticas, feedback do usuário e decisões de design durante a Fase 1 do projeto TETHYS.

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
