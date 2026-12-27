# TETHYS — Instruções para agentes

Leia e siga todas as regras de [CLAUDE.md](CLAUDE.md) (idioma pt-BR, issues, PRs, versão, fontes de
dados e invariantes de interface).

## Leitura da documentação em `docs/`

Antes de planejar ou alterar código, leia os documentos relevantes em `docs/` conforme a área
afetada (ignore `docs/historico/` como especificação — é só arquivo histórico):

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — arquitetura dos crates, banco e decisões
- [docs/BUILD.md](docs/BUILD.md) — perfis Cargo (`dev`, `local`, `release`), scripts e empacotamento
- [docs/DATA_SOURCES.md](docs/DATA_SOURCES.md) — fontes públicas e contrato dos dados
- [docs/DESIGN_DIRECTION.md](docs/DESIGN_DIRECTION.md) e [docs/DESIGN_QUALITY.md](docs/DESIGN_QUALITY.md) — direção visual e checklist de UI
- [docs/SKY.md](docs/SKY.md), [docs/WEB.md](docs/WEB.md), [docs/CONVENE.md](docs/CONVENE.md), [docs/AUTO_UPDATE_PLAN.md](docs/AUTO_UPDATE_PLAN.md) — módulos específicos
- [docs/CHANGELOG.md](docs/CHANGELOG.md) e [docs/PROGRESS.md](docs/PROGRESS.md) — mudanças não lançadas e estado atual

## Uso automático das skills do projeto

Este repositório inclui skills locais em `.agents/skills/` e `.claude/skills/` (registradas em
`.agents/skills.json`). Sempre que a tarefa corresponder a um dos casos abaixo, leia o `SKILL.md`
da skill **antes** de propor ou executar mudanças e siga o procedimento dela:

| Situação | Skill |
|---|---|
| Compilar, rodar, perfilar FPS, depurar ou validar localmente (`cargo`, `npm run dev*`, `build:local`, `clippy`, `test`, erro de "Acesso negado" no Windows) | `tethys-local-build` |
| Desenvolver, refatorar ou revisar interface `egui`/`eframe` | `egui` |
| Criar/redesenhar tela, polir UI, auditar UX ou criticar design | `atelie`, `impeccable` |
| Telas ou HUDs com referência de jogos | `game-ux-ui-design` |
| Coordenar animações múltiplas ou torná-las interrompíveis | `choreograph`, `interrupt-ui` (e `review-animations` sob pedido de revisão) |
| Shaders GLSL / WebGL2 (`gpu.rs`, `galaxia.html`) | `shader-art-coding` |
| Melhorar `README.md` e seus visuais | `beautify-github-readme` |
