# Build e release

O TETHYS compila com o `cargo` puro. Os scripts em `scripts/` são atalhos em Node (sem dependências npm) que acham o `cargo` sem passar pelo `cmd.exe`.

## Comandos

| Comando | O que faz |
|---|---|
| `npm run dev` | compila, abre o app e recompila a cada arquivo salvo (`scripts/dev.js`) |
| `npm run check` | `cargo clippy --workspace --all-targets` |
| `npm test` | `cargo test --workspace` |
| `npm run build` | `tethys.exe` em release (só compila, não empacota) |
| `npm run release` | **build de release completo** com a versão atual |
| `npm run release:patch` / `release:minor` | sobe a versão (0.1.0 → 0.1.1 / 0.2.0) e faz o release |
| `npm run release -- --skip-checks` | pula clippy e testes (só para testar o empacotamento) |
| `npm run release -- --channel beta` | grava outro canal no manifesto (padrão: `stable`) |

## O que `scripts/release.js` faz

1. Lê a versão de `[workspace.package] version` no `Cargo.toml`. É a **fonte única**: todos os crates herdam dela, e o app a lê com `env!("CARGO_PKG_VERSION")`. Com `--bump`, ela é reescrita ali (e no `package.json`, só para informação).
2. Roda `cargo clippy --workspace --all-targets -- -D warnings`: qualquer aviso derruba o release.
3. Roda `cargo test --workspace`.
4. Compila `tethys-app` e `tethys-cli` em release.
5. Exporta o ícone com `tethys.exe --export-icon`, sem abrir janela.
6. Empacota em `dist/<versão>/`:

```
dist/
  latest.json                         aponta para a última versão gerada (url com a pasta da versão)
  0.1.0/
    tethys-0.1.0-windows-x64.zip      tethys.exe, tethys-sync.exe, tethys.ico, README.md, LICENSE*, VERSION
    SHA256SUMS                        formato do sha256sum
    latest.json                       manifesto desta versão (url relativa)
```

\* O `LICENSE` só entra se existir na raiz.

`dist/` é ignorado pelo git.

## Manifesto de atualização (`latest.json`)

É a base do auto-update futuro. O app vai ler este arquivo, comparar as versões, baixar o artefato da sua plataforma, conferir o `sha256` e só então trocar o executável.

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
    { "target": "windows-x64", "file": "tethys-0.1.0-windows-x64.zip", "url": "tethys-0.1.0-windows-x64.zip", "size": 12345678, "sha256": "…" }
  ]
}
```

- **`schema`** sobe quando o formato mudar. O app deve recusar um schema que não conhece.
- **`url`** é relativa. Quem publicar (ex.: GitHub Releases ou um bucket) define a base sem recompilar o app.
- **`target`** segue `<os>-<arch>` do Node (`windows-x64`). Uma plataforma nova é só mais uma entrada.
- **`channel`** permite um canal beta sem mexer no estável.

### Próximos passos do auto-update (ainda não implementados)

- Publicar `dist/` numa URL fixa (GitHub Releases: o asset `latest.json` do release mais recente).
- No app: checar o manifesto ao abrir (no máximo 1×/dia, com opção em Configurações), baixar o zip para uma pasta temporária, validar o `sha256` e trocar os executáveis.
- Assinar o executável e o manifesto, para não depender só do hash.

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
