# TETHYS — Arquivo da Black Shores

Biblioteca universal de **Wuthering Waves** para Windows, escrita em **Rust**. O TETHYS é o "Tethys System" do jogo: um arquivo que sincroniza dados e assets de fontes oficiais ou comunitárias e guarda tudo localmente, para consulta offline.

> Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games.

## Monorepo

```
crates/
  tethys-sync/   motor único de sincronização (fontes → pasta do app). Biblioteca.
  tethys-app/    app desktop Windows (egui/eframe). Binário: tethys.exe
  tethys-cli/    sincronização sem interface. Binário: tethys-sync.exe
assets/          bloom.css — tokens do design system (usados nas demonstrações HTML)
data/samples/    amostras pequenas das fontes, para testes e documentação do formato
docs/            direção de design, fontes de dados, arquitetura, céu, build, revisões
prototype/       demonstrações visuais em HTML (não fazem parte do produto)
scripts/         atalhos Node: dev (recompila ao salvar), cargo, release
```

## O que tem

- **Céu do Tethys** (Início): cada Resonator é uma estrela. Arranjos Céu, Linha do tempo e Elementos. Constelações por região, afiliação e casa, Constelações do Sentinela (Time 1 e 2), órbitas em volta de uma singularidade central, buraco negro para tirar estrelas do caminho, busca, rotas de sinergia e convocação animada da ficha. Ver [docs/SKY.md](docs/SKY.md).
- **Resonators**: catálogo com filtros e uma ficha completa (atributos por nível, habilidades, cadeia, armas, time principal e segundo time, quem leva, perfil, Mesa de farm).
- **Armas, Echoes e Sonatas, Inimigos, Plano de farm, Fontes de dados, Configurações.**

## Princípio: nada estático

O app **não embute dado nem imagem do jogo**. Tudo vem do motor de sincronização, que grava na **pasta do app** (`data/` ao lado do executável na versão portátil/release, ou `%LOCALAPPDATA%\TETHYS` se instalada numa pasta somente-leitura):

```
tethys.db       banco SQLite local (dados normalizados, fichas e assets deduplicados por sha256)
conta.db        seus dados: convocações, favoritos, planos de farm, preferências e recordes
app.ron         estado da interface (tela, filtros, tamanho), com cópia de reserva dos favoritos e planos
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
- `tethys.exe --view home | catalog | weapons | echoes | monsters | farm | sources | settings | resonator:<id> | weapon:<id> | echo:<id>` abre direto numa tela.

## Documentação

- [Direção visual (Bloom 7)](docs/DESIGN_DIRECTION.md)
- [Padrão de acabamento (checklist obrigatório de UI)](docs/DESIGN_QUALITY.md)
- [Fontes de dados](docs/DATA_SOURCES.md)
- [Arquitetura](docs/ARCHITECTURE.md)
- [Céu do Tethys: constelações, órbitas, buraco negro](docs/SKY.md)
- [Build, release e auto-update](docs/BUILD.md)
- [Changelog](docs/CHANGELOG.md) · [Progresso](docs/PROGRESS.md)
- [Sistema de design](docs/DESIGN_SYSTEM.md)
- [Briefing original](PROMPT.md)
