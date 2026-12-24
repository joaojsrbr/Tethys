# TETHYS — Arquivo da Black Shores

Biblioteca universal de **Wuthering Waves** para Windows e para o navegador, escrita em **Rust**. O TETHYS é o "Tethys System" do jogo: um arquivo que sincroniza dados e assets de fontes oficiais ou comunitárias e guarda tudo localmente, para consulta offline.

> Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games.

## Monorepo

```
crates/
  tethys-sync/   motor único de sincronização (fontes → pasta do app). Biblioteca.
  tethys-app/    o app (egui/eframe): tethys.exe no Windows e WebAssembly na web
  tethys-cli/    sincronização sem interface. Binário: tethys-sync.exe
  tethys-worker/ Web Worker da versão web (faz a rede fora da página)
assets/          bloom.css — tokens antigos, usados só pelos protótipos HTML
data/samples/    amostras pequenas das fontes, para testes e documentação do formato
docs/            direção de design, fontes de dados, arquitetura, céu, web, build
installer/       tethys.iss — instalador (Inno Setup 6)
prototype/       demonstrações visuais em HTML (não fazem parte do produto)
scripts/         atalhos Node: dev (recompila ao salvar), cargo, release, guias da web
```

## O que tem

- **Céu do Tethys** (Início): cada Resonator é uma estrela.
  - Arranjos Céu, Linha do tempo, Elementos e Convocações.
  - **Galáxia** (tecla O): todos os Resonators numa espiral em volta do buraco negro, um braço de gás por elemento, com gravidade que dá para pegar.
  - Constelações por facção, com o emblema do jogo, e camadas de relação (equipe, armas, farm, mesma build).
  - Zoom do céu até o sistema de cada pessoa, máquina do tempo, céu em profundidade, minijogos e descanso.
  - Ver [docs/SKY.md](docs/SKY.md).
- **Resonators**: catálogo com filtros e uma ficha completa (atributos por nível, habilidades, cadeia, armas, times, perfil, Mesa de farm).
- **Builds**: a build de cada Resonator com o sistema de ecos do jogo, a partir da build do guia mais curtido, com as metas de atributo.
- **Equipes**: times com quem você tem, a partir dos guias da comunidade.
- **Convene e pity**: o histórico importado do jogo, o pity de cada banner e o planejador. Ver [docs/CONVENE.md](docs/CONVENE.md).
- **Rotação ao vivo** (só no Windows): os botões que você aperta e quem está em campo, por cima do jogo, com o histórico das lutas e uma rotação alvo.
- **Armas, Echoes e Sonatas, Inimigos, Plano de farm, Novidades, Fontes de dados, Configurações.**
- **Atualização automática** no Windows, e a mesma interface **na web**, que funciona também no celular. Ver [docs/WEB.md](docs/WEB.md).

## Princípio: nada estático

O app **não embute dado do jogo**. Tudo vem do motor de sincronização, que grava na **pasta do app**: `data\` ao lado do executável na versão portátil, ou `%LOCALAPPDATA%\Tethys` na instalada.

A única exceção são quatro emblemas de facção (`crates/tethys-app/assets/emblems`: Fractiverso, Colaboração, Mengzhou e Nova Federação) que a fonte não traz ou traz errados. A fonte entrega um logo genérico para eles.

```
tethys.db       banco SQLite local (dados normalizados, fichas e assets deduplicados por sha256)
conta.db        seus dados: convocações, favoritos, planos de farm, preferências e recordes
backups/        cópias do conta.db (as 10 últimas, uma antes de cada importação)
app.ron         estado da interface (tela, filtros, tamanho), com cópia de reserva dos favoritos e planos
banners.json    agenda de banners em cache
raw/…           respostas brutas das fontes, comprimidas (.gz), e o índice para reconstruir sem rede
```

Na sincronização seguinte, um asset que já está na pasta e bate com o manifesto **não é baixado de novo**. As novidades entre sincronizações (Resonators adicionados ou removidos) ficam registradas no manifesto.

## Comandos

```powershell
cargo run -p tethys-app                    # abre o app (sincroniza sozinho na 1ª vez)
cargo run -p tethys-cli                    # sincroniza sem interface
cargo run -p tethys-cli -- --force-assets  # baixa todos os assets de novo
cargo test --workspace
cargo clippy --workspace
```

### Modo dev (`npm run dev`)

```powershell
npm run dev                              # compila, abre o app e recompila a cada arquivo salvo
npm run dev -- --view resonator:1512     # argumentos depois de "--" vão para o app
npm run dev:release                      # o mesmo, em release
npm run check                            # clippy do workspace
npm test                                 # testes do workspace
npm run build                            # tethys.exe em release
npm run sync                             # sincroniza sem interface (npm run sync -- --force-assets)
npm run release                          # clippy -D warnings + testes + build + zip + latest.json em dist/
npm run release:patch                    # sobe a versão (patch) e faz o release
```

O release e o manifesto de auto-update estão em [docs/BUILD.md](docs/BUILD.md). A versão vem só de `[workspace.package]` no `Cargo.toml`.

Só precisa do Node (não há dependências npm). Os scripts chamam o cargo por
`scripts/cargo.js`, que acha o executável sem passar pelo `cmd.exe` (cai para
`%USERPROFILE%\.cargo\bin`). Assim uma entrada quebrada no PATH do Windows, como uma pasta
com aspas sobrando, não derruba o `npm run`. O app roda de uma cópia do executável
(`target/dev-run/`), então o `cargo` compila com o app aberto, sem "Acesso negado". O app
antigo fica na tela durante a compilação e só é trocado se compilar; ao reiniciar, ele é
fechado normalmente, então o estado (tela, barra, filtros) é salvo. No terminal: `r` + Enter
recompila e reabre; `q` + Enter (ou Ctrl+C) sai. Por padrão usa `data/app` do repositório.

Para desenvolvimento:
- `TETHYS_DATA_DIR` troca a pasta do app (ex.: `data/app`, que é ignorada pelo git).
- `tethys.exe --view sky | catalog | weapons | echoes | monsters | farm | news | sources | settings | resonator:<id> | weapon:<id> | echo:<id>` abre direto numa tela.

## Documentação

- [Estado do projeto e o que falta](docs/PROGRESS.md)
- [Direção visual (Bloom 8)](docs/DESIGN_DIRECTION.md)
- [Padrão de acabamento (checklist obrigatório de UI)](docs/DESIGN_QUALITY.md)
- [Arquitetura](docs/ARCHITECTURE.md)
- [Fontes de dados](docs/DATA_SOURCES.md)
- [Céu do Tethys](docs/SKY.md)
- [Convene e pity](docs/CONVENE.md)
- [Versão web](docs/WEB.md)
- [Build e release](docs/BUILD.md) · [Plano do auto-update](docs/AUTO_UPDATE_PLAN.md)
- [Changelog](docs/CHANGELOG.md)
- [Briefing original](PROMPT.md) (histórico; o design dele foi substituído pelo Bloom 8)
