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
  - O banco entra e sai em pedaços de 4 MB (`import_from`, `export_to`), e cada pedaço é solto na hora. Copiar o banco inteiro dobrava a memória da página, e a do WebAssembly nunca encolhe.
  - O navegador é pedido para não apagar esses dados (`navigator.storage.persist`).
- **Sync:** dividido em fases em `tethys-sync`:
  - `collect` (fontes) roda no Worker;
  - `plan_assets`, `Downloads` (imagens) e `finish` (gravação) rodam na página;
  - ao terminar, o Worker é encerrado, e a memória dele volta. O próximo sync cria outro.
- **Rodadas com cache no Worker:** as fontes são código síncrono, e o navegador não deixa esperar vários pedidos ao mesmo tempo nesse estilo. Então o Worker roda a coleta em rodadas:
  1. O `CacheHttp` responde o que já tem e anota o que falta.
  2. O que faltou é baixado em paralelo (12 por vez).
  3. A coleta roda de novo, até não faltar nada (umas 4 rodadas).
- **Guias da Kuro:** o servidor deles não aceita pedidos de outro site.
  - O `web.yml` roda `scripts/web-guides.js` depois do build e publica uma cópia em `guides/`. A cópia tem título, autor, idioma, curtidas, titulares e reservas de cada guia (`intro-{resonator}.json`) e a build dele (`info-{guia}.json`: ecos, sonatas, armas, metas, habilidades e a sequência de golpes), sem o texto livre. São uns 540 guias e perto de um minuto de script.
  - No Worker, os pedidos ao servidor dos guias vão para essa cópia (`mirror`).
  - Ela é refeita a cada push e toda segunda-feira (agendamento do workflow).
  - Sem a cópia (ex.: `trunk serve` sem rodar o script), o sync segue sem equipes, e o buraco negro do Céu só guarda as estrelas jogadas nele.
- **Biblioteca pronta:** a primeira abertura num navegador não espera o sync inteiro (~4 min).
  - O `web.yml` roda o sync do desktop (CLI) no build, compacta o `tethys.db` (VACUUM, sem WAL) e publica `library/tethys.db.gz` (~63 MB).
  - Ao abrir, se o navegador ainda não tem biblioteca, `web::restore` baixa esse arquivo, descomprime (`DecompressionStream`) direto para o OPFS e abre de lá. Sem OPFS, ele fica num Blob até fechar a página. O progresso aparece na tela de abertura.
  - Sem o arquivo (build local, ou o passo falhou), o app abre vazio e sincroniza como antes. Depois da primeira abertura, "Sincronizar" atualiza direto das fontes.
- **Conta:** em Fontes de dados → Sua conta, "Exportar conta…" baixa o `conta.db` (`tethys-conta.db`) e "Importar conta…" troca a conta atual pela do arquivo. Antes de trocar, a atual fica guardada no OPFS como `data~app~conta.db.bak`. O mesmo arquivo serve no desktop, e vice-versa.
- **Imagens:** sem threads, a decodificação roda na própria página, até ~8 ms por quadro (`assets::pump`).
- **Cenas da ficha e do Convene:** a página baixa a cena na primeira vez que alguém abre a pessoa, direto da fonte, e guarda as 14 últimas no cache do navegador (`tethys-cenas`). O navegador decodifica a imagem fora da thread da página.

## O que muda em relação ao desktop

| | Desktop | Web |
|---|---|---|
| Pasta do app | `data\` na pasta do app (ou a escolhida) | armazenamento do navegador |
| Respostas brutas (`raw/`) | guardadas | não guardadas |
| Convocações | acha o log do jogo sozinho, ou URL colada, ou caminho do log | a pessoa escolhe o `Client.log` no seletor do navegador (só o fim do arquivo é lido, na página), ou cola a URL |
| Equipes recomendadas (guias da Kuro) | direto do servidor | de uma cópia publicada com a página (veja abaixo) |
| Cópia do `conta.db` antes de importar | `backups/` (as últimas 10) | só a última, no OPFS (`conta.db.bak`) |
| Primeira abertura | sync inteiro | biblioteca pronta publicada com a página |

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

Para ter as equipes localmente, depois do build (na raiz do repositório): `node scripts/web-guides.js target/web/guides`. O `trunk build` apaga a pasta, então rode de novo a cada build.

Para testar a biblioteca pronta localmente, ponha um `tethys.db` sem WAL comprimido com gzip em `target/web/library/tethys.db.gz`, e abra a página num perfil sem dados do site.

## Publicar

O `web.yml` roda a cada push no main e publica em `https://<dono>.github.io/<repo>/`. É preciso ativar uma vez: **Settings → Pages → Source: GitHub Actions**.
