---
name: tethys-local-build
description: >-
  Use quando for compilar, rodar, perfilar FPS, depurar ou validar o TETHYS localmente
  (cargo build, cargo run, npm run dev, dev:local, build:local, clippy, test, rebuild lento
  ou erro de "Acesso negado" no tethys.exe no Windows). Não use para empacotamento ou release
  de produção.
---

# Build local do TETHYS

## Visão geral

O TETHYS separa explicitamente três perfis no `Cargo.toml`: `dev` para depuração e validação, `local` para iteração otimizada na máquina (com compilação incremental e sem LTO) e `release` exclusivamente para produção (instalador, portátil e web).

## Qual perfil usar

| Objetivo | Comando | Perfil / saída | Quando escolher |
|---|---|---|---|
| Dia a dia com hot-restart e asserts | `npm run dev` | `dev` → `target/debug/` (roda em `target/dev-run/`) | Alterações comuns, logs de depuração e `debug_assert!` ligados |
| Iterar ou medir FPS (F3) perto de produção | `npm run dev:local` | `local` → `target/local/` (roda em `target/dev-run-local/`) | `opt-level = 3`, `incremental = true`, `lto = false`, `codegen-units = 256` |
| Só compilar o binário local otimizado | `npm run build:local` ou `cargo build --profile local -p tethys-app` | `local` → `target/local/` | Conferir compilação otimizada sem abrir janela |
| Passar tela inicial ao app | `npm run dev:local -- --view sky` | `local` | Qualquer argumento após `--` vai para o `tethys.exe` |
| Clippy e testes antes do PR | `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` | `dev` → `target/debug/` | Obrigatório antes de PR; mantém `debug_assertions` ligado |
| Clippy da versão web | `cargo clippy --target wasm32-unknown-unknown -p tethys-app -p tethys-worker -- -D warnings` | `dev` (`wasm32`) | Sempre que tocar em código usado pela web (`CC_wasm32_unknown_unknown=clang`, `AR_wasm32_unknown_unknown=llvm-ar`) |
| Empacotamento / produção | `npm run release` ou `npm run build` | `release` → `target/release/` | Apenas para gerar pacotes finais (`lto = "fat"`, `codegen-units = 1`) |

## Regras invioláveis

1. **Nunca altere `[profile.release]` para acelerar builds locais.** Ele controla o tamanho do `.wasm` e o desempenho do instalador/portátil. Tudo que for ajuste de velocidade local pertence a `[profile.local]`.
2. **Nunca feche `tethys.exe` para compilar.** Use `npm run dev` ou `npm run dev:local`: o `scripts/dev.js` executa uma cópia em `target/dev-run/` (para `dev`) ou `target/dev-run-local/` (para `local`), evitando o erro `Acesso negado` do Windows e permitindo coexistir com outro perfil aberto.
3. **Não use `cargo run --profile local` para iterar com a janela aberta.** Ao contrário do `scripts/dev.js`, `cargo run` executa direto de `target/local/tethys.exe` e trava a recompilação seguinte no Windows enquanto a janela estiver aberta.
4. **Valide PRs no perfil `dev`, não apenas no `local`.** `[profile.local]` herda `debug-assertions = false` do `release`: isso oculta `debug_assert!`, omite módulos de desenvolvimento (`foto` e `gesture_demo` em `tethys-input`) e ativa `windows_subsystem = "windows"` (sem console/`eprintln!` de depuração).
5. **Fallback do `cargo` no Windows:** se o shell não achar `cargo` por causa do `PATH` no `cmd.exe`, use `npm run ...` ou `node scripts/cargo.js <args>`.
6. **Disco (`target/`):** cada perfil mantém seus próprios artefatos em `target/<perfil>/`. Evite disparar `cargo build --release` localmente se o objetivo for só testar desempenho — use `local`.

## Comportamento do perfil `local`

- Herda `opt-level = 3`, `debug = false`, `strip = "debuginfo"` e `debug-assertions = false` de `[profile.release]`.
- Sobrescreve `incremental = true`, `lto = false` e `codegen-units = 256` para rebuild incremental rápido.
- O auto-updater continua desativado com segurança (`updater.rs` bloqueia qualquer executável dentro de `target/`).

## Erros comuns

| Armadilha / desculpa | Correção |
|---|---|
| "Vou tirar o `lto = \"fat\"` do `[profile.release]` só rapidinho" | Proibido. Use `--profile local` / `npm run dev:local` e mantenha `[profile.release]` intacto. |
| "Deu `Acesso negado` no `tethys.exe`, vou rodar `taskkill`" | Não mate o app do usuário. Use `npm run dev:local` (que roda de `target/dev-run-local/`). |
| "`cargo test --profile local` passou, então o PR está pronto" | Incompleto. Rode `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` no perfil `dev`. |
| "Vou usar `npm run dev:release` para testar FPS enquanto edito" | Lento (recompila com LTO fat e sem incremental). Troque para `npm run dev:local`. |
