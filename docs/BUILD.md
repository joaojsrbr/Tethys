# Build e release

O TETHYS compila com o `cargo` puro. Os scripts em `scripts/` são atalhos em Node (sem dependências npm) que acham o `cargo` sem passar pelo `cmd.exe`.

## Comandos

| Comando | O que faz |
|---|---|
| `npm run dev` | compila em `dev`, abre o app e recompila a cada arquivo salvo (`scripts/dev.js`) |
| `npm run dev:local` | o `npm run dev` no perfil `local` (`opt-level = 3`, incremental ligado, sem LTO) |
| `npm run check` | `cargo clippy --workspace --all-targets` |
| `npm test` | `cargo test --workspace` |
| `npm run build` | `tethys.exe` em `release` de produção (só compila, não empacota) |
| `npm run build:local` | `tethys.exe` no perfil `local` (otimizado com rebuild incremental rápido) |
| `npm run release` | **build de release completo** com a versão atual |
| `npm run versao` | confere a versão nos arquivos e diz se o próximo merge publica |
| `npm run versao -- subir patch "Título"` | sobe a versão (`patch`, `minor` ou `major`) e fecha a seção do CHANGELOG |
| `npm run release:patch` / `release:minor` | sobe a versão e monta os pacotes aqui, sem publicar |
| `npm run fila` | mostra os pull requests abertos e qual aceitar agora |
| `npm run release -- --skip-checks` | pula clippy e testes (só para testar o empacotamento) |
| `npm run release -- --channel beta` | grava outro canal no manifesto (padrão: `stable`) |
| `npm run dev:release` | o `npm run dev`, em `release` (LTO completo, mais lento para recompilar) |
| `npm run sync` | sincroniza sem interface; `npm run sync -- --force-assets` baixa todas as imagens de novo |

Sem o Node:

```powershell
cargo run -p tethys-app                    # abre o app em dev (sincroniza sozinho na 1ª vez)
cargo run --profile local -p tethys-app    # abre o app otimizado com compilação incremental
cargo run -p tethys-cli                    # sincroniza sem interface
cargo run -p tethys-cli -- --force-assets  # baixa todas as imagens de novo
cargo test --workspace
cargo clippy --workspace
```

### Modo dev

- O app roda de uma cópia do executável (`target/dev-run/` em `dev`, `target/dev-run-local/` em `local` e `target/dev-run-release/` em `release`). Assim o `cargo` compila com o app aberto, sem "Acesso negado", e perfis diferentes não travam um ao outro.
- O app antigo fica na tela durante a compilação e só é trocado se ela der certo. Ele é fechado normalmente, então a tela, a barra e os filtros são salvos.
- No terminal, `r` + Enter recompila e reabre. `q` + Enter ou Ctrl+C sai.
- A pasta de dados é a `data/app` do repositório, que o git ignora. `TETHYS_DATA_DIR` troca.
- O que vier depois de `--` vai para o app: `npm run dev -- --view resonator:1512`.
- `scripts/cargo.js` acha o `cargo` sem passar pelo `cmd.exe` e, se preciso, usa `%USERPROFILE%\.cargo\bin`. Uma entrada quebrada no PATH, como uma pasta com aspas sobrando, não derruba o `npm run`.

`--view` abre direto numa tela: `sky`, `catalog`, `weapons`, `echoes`, `monsters`, `farm`, `convene`, `news`, `sources`, `settings`, `resonator:<id>`, `weapon:<id>` ou `echo:<id>`.

## O que `scripts/release.js` faz

1. Lê a versão de `[workspace.package] version` no `Cargo.toml`. É a **fonte única**: todos os crates herdam dela, e o app a lê com `env!("CARGO_PKG_VERSION")`. Com `--bump`, ela é reescrita ali (e no `package.json`, só para informação).
2. Roda `cargo clippy --workspace --all-targets -- -D warnings`: qualquer aviso derruba o release.
3. Roda `cargo test --workspace`.
4. Compila `tethys-app` e `tethys-cli` em release.
5. Exporta o ícone com `tethys.exe --export-icon`, sem abrir janela.
6. Empacota em `dist/<versão>/`:

```
dist/
  latest.json                                aponta para a última versão gerada (url com a pasta da versão)
  RELEASE_NOTES.md                           notas da última versão gerada (o CI usa como texto do Release)
  0.1.5/
    tethys-0.1.5-windows-x64-portable.zip    tethys.exe, tethys-sync.exe, tethys.ico, README.md, LICENSE, VERSION
    tethys-0.1.5-windows-x64-setup.exe       instalador (Inno Setup 6)
    SHA256SUMS                               formato do sha256sum, um arquivo por linha
    latest.json                              manifesto desta versão (url relativa)
    RELEASE_NOTES.md                         "Qual baixar" + a seção da versão no CHANGELOG + link de comparação
```

### Portátil e instalador

- **Portátil** (`-portable.zip`): roda de qualquer pasta e guarda os dados em `data\` dentro dela.
- **Instalador** (`-setup.exe`, `installer/tethys.iss`):
  - instala só para o usuário, sem administrador, em `%LOCALAPPDATA%\Programs\Tethys` (ou na pasta escolhida);
  - cria o atalho no Iniciar (e na área de trabalho, se marcado);
  - guarda os dados em `data\` dentro da pasta onde foi instalado (atualizações e desinstalação do Inno Setup não apagam arquivos criados depois, então a biblioteca e a conta permanecem); se a pasta escolhida for somente-leitura, cai para `%LOCALAPPDATA%\Tethys`;
  - grava o marcador `tethys.installed` ao lado do exe para o auto-update baixar o instalador em vez do portátil.
- O instalador precisa do **Inno Setup 6** (`ISCC.exe`: variável `ISCC`, a pasta padrão ou o PATH).
  - Localmente, sem ele, o release sai só com o portátil.
  - No CI ele é instalado com `choco install innosetup`, e a falta dele é erro.
- O texto do Release no GitHub vem do `RELEASE_NOTES.md`. Para um release bem escrito, a versão precisa ter a sua seção `## [x.y.z · data]` no `docs/CHANGELOG.md`. Sem ela, o pull request fica vermelho.

`dist/` é ignorado pelo git.

## Manifesto de atualização (`latest.json`)

É o que o auto-update lê: o app compara as versões, baixa o artefato da sua forma (portátil ou instalado), confere o tamanho e o `sha256` e só então troca o executável.

```json
{
  "schema": 1,
  "app": "tethys",
  "version": "0.1.0",
  "channel": "stable",
  "published_at": "2026-12-08T12:00:00.000Z",
  "commit": "abc1234",
  "notes": "docs/CHANGELOG.md",
  "artifacts": [
    { "kind": "portable", "target": "windows-x64", "file": "tethys-0.1.5-windows-x64-portable.zip", "url": "tethys-0.1.5-windows-x64-portable.zip", "size": 12345678, "sha256": "…" },
    { "kind": "installer", "target": "windows-x64", "file": "tethys-0.1.5-windows-x64-setup.exe", "url": "tethys-0.1.5-windows-x64-setup.exe", "size": 9876543, "sha256": "…" }
  ]
}
```

- **`schema`** sobe quando o formato mudar. O app deve recusar um schema que não conhece.
- **`url`** é relativa. Quem publicar (ex.: GitHub Releases ou um bucket) define a base sem recompilar o app.
- **`target`** segue `<os>-<arch>` do Node (`windows-x64`). Uma plataforma nova é só mais uma entrada.
- **`channel`** permite um canal beta sem mexer no estável.
- **`kind`** diz a forma do pacote (`portable` ou `installer`). O app atualiza sempre para o pacote da mesma forma que ele é, e sabe qual é pelo marcador `tethys.installed`.

### Auto-update

Implementado no desktop (`tethys-sync/src/update.rs` e `tethys-app/src/updater.rs`):

- verifica o `latest.json` do último release 10 s depois de abrir e a cada 6 h;
- baixa em segundo plano e confere;
- aplica com um reinício rápido, na mesma tela;
- volta à versão anterior se a nova cair logo ao abrir.

Falta a assinatura ed25519 do manifesto. O plano e o que saiu diferente dele estão em [AUTO_UPDATE_PLAN.md](AUTO_UPDATE_PLAN.md).

### Publicar uma versão

Ninguém cria tag na mão. PR comum entra no `main` sem mudar o número, atualiza a web e fica em `[Não lançado]`. A versão é um PR próprio, só com o número e o CHANGELOG, feito quando a pessoa dona do repositório pede.

1. Numa branch nova, rode `npm run versao -- subir minor "Título"`. Isso muda o `Cargo.toml`, o `Cargo.lock` e o `package.json`, e fecha a seção `[Não lançado]` do CHANGELOG com o número, a data e o título.
2. O PR ganha a etiqueta `publica versão`. O CI confere o código e já monta o portátil e o instalador, que ficam para baixar na execução (Actions → build → Artifacts).
3. Aceite o PR. O `build.yml` confere de novo no `main`, monta os pacotes e publica o Release, que cria a tag `vx.y.z` nesse commit.

Se o passo 3 falhar, a tag não nasce. Corrija em outro PR com o mesmo número, e ele publica.

### Um pull request por vez

O `fila.yml` roda o `scripts/fila.js` sempre que um PR abre, muda ou fecha, e quando o build do `main` termina (é aí que a tag da versão nasce):

| Etiqueta | Quer dizer |
|---|---|
| `aceitar agora` | é a vez deste, assim que o CI ficar verde; só um PR tem essa etiqueta |
| `esperar` | outro vem antes; o status `Vez`, junto do botão de merge, diz qual |
| `publica versão` | aceitar cria a tag e o Release |

Vai primeiro o PR pronto mais antigo. Se o texto diz `Depende de #12` e o #12 está aberto, ele espera. Rascunho não entra na fila. As regras para abrir um PR estão no [CLAUDE.md](../CLAUDE.md).

## Ícone

A arte é `crates/tethys-app/assets/icon/tethys.png`: o Pilar do Tethys em branco sobre fundo transparente, 1024 px, embutido no executável. `icon.rs` reduz essa imagem (Lanczos) para:

- o ícone da janela e da barra de tarefas (`icon::window_icon`);
- a marca dentro do app: barra lateral, saudação e estados vazios (`icon::texture` / `icon::paint`);
- o `tethys.ico` (16–256 px) e os PNGs (`tethys.exe --export-icon <pasta>`), que o release coloca no zip.

O ícone do próprio `.exe` (Explorer, atalhos, Gerenciador de Tarefas), em dev e em release, vem de `assets/icon/tethys.ico`. O `build.rs` grava esse arquivo no executável com o crate `winresource`, que usa o `rc.exe` do SDK do Windows. Sem o SDK, o app compila igual, só sem o ícone no `.exe`.

Para trocar a arte:

1. Substitua o `tethys.png`.
2. Rode `tethys.exe --export-icon crates/tethys-app/assets/icon`.
3. Recompile.
