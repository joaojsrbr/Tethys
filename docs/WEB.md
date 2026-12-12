# TETHYS na web

O mesmo app (egui) compilado para WebAssembly, publicado no GitHub Pages pelo workflow `web.yml`.

## Como funciona

```text
página (tethys.wasm)                         Web Worker (tethys-worker.wasm)
├─ interface egui no <canvas>                ├─ consulta as fontes (Encore, Nanoka, guias)
├─ SQLite em memória (memvfs):               │  e a API de convocações
│  data/app/tethys.db, data/app/conta.db     └─ devolve o resultado em JSON
├─ baixa as imagens com fetch (8 por vez)
└─ guarda uma cópia dos bancos no armazenamento privado do navegador (OPFS)
```

- **Bancos:** o `rusqlite` compila para o navegador (via `sqlite-wasm-rs`). `tethys.db` e `conta.db` usam o mesmo código do desktop, só que em memória.
  - Ao abrir a página, a cópia guardada no OPFS volta para a memória (`web::restore`).
  - Depois de um sync, ou de uma preferência alterada, a cópia é atualizada (`web::persist`, cerca de 1 s depois da última mudança).
  - O navegador é pedido para não apagar esses dados (`navigator.storage.persist`).
- **Sync:** dividido em fases em `tethys-sync`:
  - `collect` (fontes) roda no Worker;
  - `plan_assets`, `Downloads` (imagens) e `finish` (gravação) rodam na página.
- **Rodadas com cache no Worker:** as fontes são código síncrono, e o navegador não deixa esperar vários pedidos ao mesmo tempo nesse estilo. Então o Worker roda a coleta em rodadas:
  1. O `CacheHttp` responde o que já tem e anota o que falta.
  2. O que faltou é baixado em paralelo (12 por vez).
  3. A coleta roda de novo, até não faltar nada (umas 4 rodadas).
- **Imagens:** sem threads, a decodificação roda na própria página, até ~8 ms por quadro (`assets::pump`).

## O que muda em relação ao desktop

| | Desktop | Web |
|---|---|---|
| Pasta do app | `%LOCALAPPDATA%\TETHYS` (ou a escolhida) | armazenamento do navegador |
| Respostas brutas (`raw/`) | guardadas | não guardadas |
| Convocações | URL colada, log do jogo ou arquivo de log | só a URL colada (o navegador não lê os logs do jogo) |
| Equipes recomendadas (guias da Kuro) | sim | não: o servidor dos guias não aceita pedidos de outro site; o sync segue sem elas, e no Céu o buraco negro só guarda as estrelas jogadas nele (sem guias não há como saber quem "não tem laço") |
| Cópias do `conta.db` antes de importar (`backups/`) | sim | não |

## Rodar localmente

Uma vez só:
- `rustup target add wasm32-unknown-unknown`;
- `cargo install trunk --locked`;
- clang no PATH, para compilar o SQLite (no Windows, o pacote LLVM).

Depois, dentro de `crates/tethys-app`:

```powershell
trunk serve --release
```

Isso abre em `http://127.0.0.1:8080`. Para só gerar os arquivos: `trunk build --release --dist ../../target/web --public-url ./`.

## Publicar

O `web.yml` roda a cada push no main e publica em `https://<dono>.github.io/<repo>/`. É preciso ativar uma vez: **Settings → Pages → Source: GitHub Actions**.
