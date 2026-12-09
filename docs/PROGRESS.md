# Diário de Retomada e Progresso — TETHYS

> **Atualização 2026-12-08 — 0.1.0: Céu, Sentinela, ícone e release.**
> - Constelações por região/afiliação/casa (`sky_groups`), Constelações do Sentinela (Time 1 e 2) e segundo time na ficha.
> - Órbitas em volta da singularidade central, sem ícones sobrepostos e com câmera presa ao foco. Buraco negro com engolir, resgatar e ejetar.
> - Bugs: animação ao restaurar, camadas em todos os arranjos, dock flutuando, Sonatas `?`, time das variantes do Rover.
> - Ícone novo em código. `npm run release` gera zip + SHA256SUMS + `latest.json` (ver `docs/BUILD.md`).
> - Pendências:
>   - auto-update no app (ler `latest.json`, baixar, validar, trocar);
>   - `LICENSE` na raiz (o Cargo declara MIT);
>   - fundo vivo pelo banner: feito (paleta, desfoque, profundidade, derretimento e cache no banco); falta validar na tela. Partículas do elemento ficaram de fora.

> **Atualização 2026-12-08 — farm, armas e acabamento.**
> - **Mesa de farm** na página do Resonator: nível e habilidades atual → alvo e nós de atributo. Soma só o que falta, "Quem mais usa" pelo índice reverso `Store::usage()`. Trilho à direita a partir de 1400 px.
> - **Plano de farm** (`--view farm`, item na barra lateral com contador): Resonators acompanhados, edição inline e total geral.
> - **Página da arma** refeita: hero no padrão do Echo, barra de ajuste nível + R1–R5, ascensão em tabela material × etapa.
> - Acabamento global:
>   - `gradient_rounded` e imagens arredondadas, para que os cantos acompanhem a borda; sem filete no topo dos cards;
>   - telas na largura toda;
>   - barra lateral com esmaecimento e pílula "Mais";
>   - `motion.rs` (linguagem de movimento única).
> - `npm run`: os scripts usam `scripts/cargo.js`, que não depende do PATH do `cmd.exe`. Novos scripts: `test`, `build` e `sync`.
> - Pendências:
>   - EXP (livros de Resonator e de arma) e habilidades inerentes no farm;
>   - plano de farm para armas;
>   - validação visual de `motion.rs`.

> **Atualização 2026-12-07 — virada para Rust.** O produto agora é um monorepo Rust (`crates/`):
> - `tethys-sync`: motor único de sincronização com a Encore API, com cache de assets reaproveitável na pasta do app.
> - `tethys-app`: app Windows (egui) com Catálogo de Resonators, Dossiê e Fontes de dados. Sem dock de abas.
> - `tethys-cli`: sync sem interface.
> - Design system Bloom 7 "Céu Subterrâneo" (`docs/DESIGN_DIRECTION.md`). Os HTMLs em `prototype/` são só demonstrações.
> - Próximos passos: integrar o endpoint de detalhe (atributos, kit, cadeia, lore), empacotar IBM Plex, estudar a pasta do jogo para o pity tracker.
>
> O conteúdo abaixo é o histórico da Fase 1 (protótipos HTML).


> **Documento canônico de retomada de sessão**  
> Última atualização: 23/11/2026 (Fase 1: Protótipo e Design System Bloom v4.0 Lucian Edition)

---

## 1. Estado Atual do Projeto

- **Fase atual**: Fase 1 (Estruturação, Ambiente, Protótipo HTML e Portão de Aprovação).
- **Branch**: `main` (trabalho local).
- **Última versão do protótipo**: `v04` (Redesign completo com Lucian UX/UI Prompt e dados reais).
- **Arquivo principal**: `prototype/prototipo.html`.

---

## 2. O que está Concluído

1. **Governança de Skills e Workspace**:
   - Skills instaladas em `.gemini/skills/`: `frontend-design`, `grill-me`, `grilling`, `brainstorming`, `lucian-uxui`.
   - Instruções operacionais documentadas em `GEMINI.md`.
2. **Biblioteca Lucian UX/UI Prompt**:
   - CLI e referências instaladas e configuradas.
   - Elementos certificados integrados ao protótipo:
     - `#040` Expanding side rail
     - `#046` Command palette (Ctrl+K)
     - `#050` Spotlight-tilt news/content card
     - `#098` Live metric with rolling digits (odometer)
     - `#169` Table relation map (mapa de sinergias)
     - `#214` Living bento feature grid
     - `#228` Cursor-lit glowing card borders
     - `#233` Rotating-example AI prompt box
     - `#433` Checkbox, radio and switch
     - `#070` Stacking toasts
     - `#449` Pagination with spring
3. **Dados Reais Verificados de Wuthering Waves**:
   - The Shorekeeper (5★ Spectro Rectifier, HP: 16.713, ATK: 288, DEF: 1.100).
   - Jiyan (5★ Aero Broadblade, HP: 10.488, ATK: 437, DEF: 1.186).
   - Yinlin (5★ Electro Rectifier, HP: 11.000, ATK: 400, DEF: 1.283).
   - Sanhua (4★ Glacio Sword, HP: 10.062, ATK: 275, DEF: 941).
   - Nomes de habilidades oficiais e comprovados. Zero dados inventados.
4. **Kanvas Tethys**:
   - Grade matricial regular de pontos de 24px com holofote radial reativo (spotlight) ao cursor e arcos bezier conectando as constelações dos Resonators.
5. **6 Abas Funcionais**:
   - Início & Overview, Operadores, Dossiê Confidencial, Comparador & Sinergias, Kanvas Tethys e Showcase Lucian UX/UI.

---

## 3. Próximos Passos (Portão de Aprovação — Seção 3.4)

1. Apresentação do protótipo `prototype/prototipo.html` ao usuário para avaliação visual.
2. Aguardar a aprovação explícita do usuário ("APROVADO") para concluir a Fase 1.
3. Após aprovação:
   - Mesclar `phase/1-prototype` na `main`.
   - Marcar tag `phase-1-approved`.
   - Iniciar Fase 2 (Descoberta e ingestão de fontes reais).

---

## 4. Comandos de Retomada

```bash
# Abrir protótipo no navegador
start prototype/prototipo.html

# Regenerar protótipo via script caso haja ajustes
python scripts/generate_prototipo.py
```
