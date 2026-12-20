# Arquitetura

```
┌──────────────┐   Source::fetch    ┌──────────────────┐   grava    ┌───────────────────────┐   lê    ┌──────────────┐
│ Fontes       │ ─────────────────► │ tethys-sync      │ ─────────► │ Pasta do app          │ ──────► │ tethys-app   │
│ Encore API…  │   Batch + assets   │ normaliza, cache │            │ tethys.db (SQLite)    │         │ (egui)       │
└──────────────┘                    │ de assets, diff  │            │ raw/ (proveniência)   │         └──────────────┘
                                    └──────────────────┘            └───────────────────────┘
                                             ▲
                                     tethys-cli (sem interface)
```

## `tethys-sync`
- `source.rs`: trait `Source`. Cada fonte devolve um `Batch` (entidades normalizadas + `AssetRequest{url, path}`).
- `encore.rs`: primeira fonte (Resonators, detalhes com custos, armas). `encore_more.rs`: materiais (inclui sempre os de EXP, tipos 11 e 12), Echoes + Sonatas e inimigos.
- `nanoka.rs`: fonte **complementar** (liga/desliga em Configurações → Fontes de dados; `SyncOptions.sources`). Usa a versão `live` do manifesto e só preenche campos vazios: `recommended_weapons` e `level_exp` da ficha e `Item.exp` das poções/núcleos. Se falhar, vira aviso e o sync segue com a Encore.
- `kuro_guides.rs`: fonte complementar com as equipes recomendadas dos guias oficiais da Kuro (`ResonatorDetail.team`). Guarda o time do guia mais curtido e, em `TeamRec.second`, o do guia mais curtido com outros titulares. Os `mayRoleGbId` publicados viram `Batch.id_aliases`, e `lib.rs` canoniza ids de variantes (ex.: Rover) antes de juntar. Também liga/desliga e também é tolerante a falha.
- `encore_more.rs`: os efeitos de Sonata usam o texto já preenchido da ficha do Echo (`FetterDetails`) quando a lista ainda traz `{n}`.
- `encore.rs`, detalhes: Normaliza PT e EN, junta variantes, gera caminhos de asset seguros (sem `..`, só `[A-Za-z0-9/_.-]`).
- `lib.rs`: `sync()` busca as fontes, guarda o bruto em `raw/`, baixa os assets em paralelo (3 tentativas), **reaproveita** o que já está no banco com o mesmo URL, grava tudo no `tethys.db` numa transação só e calcula as novidades. `import_legacy` converte uma pasta no formato antigo (`library.json`, `details/`, `assets/`…) para o banco uma vez, sem rede; os arquivos antigos não são apagados.
- `db.rs`: esquema do `tethys.db` (`PRAGMA user_version`). Uma tabela por entidade com o **id do jogo como chave** (`resonator`, `weapon`, `item`, `echo`, `sonata`, `monster`, `element`, `weapon_type`, e as fichas `resonator_detail`, `weapon_detail`, `echo_detail`; registro em JSON). Imagens **deduplicadas pelo conteúdo**: `asset` (caminho → url, sha256) aponta para `blob` (sha256 → bytes, largura, altura); blob sem caminho é apagado. `sync_run` guarda o resumo de cada sync. Modo WAL: a UI lê enquanto o sync grava.
- `raw.rs`: a `raw/`.
  - **Gravação:** cada resposta vai comprimida (gzip), só a última de cada caminho. O arquivo antigo sem compressão é apagado.
  - **Índice:** durante o sync, `Recorder` anota que pedido trouxe cada conteúdo. Com o que a `raw_sink` gravou, sai o `raw/index.json` (pedido → arquivo).
  - **Reconstrução sem rede:** quando o esquema do `tethys.db` muda, `migrate` refaz só as tabelas da biblioteca e mantém `asset`/`blob`. O próximo sync vê o banco sem biblioteca, com imagens e com índice, e chama `rebuild_offline`: refaz tudo com `Replay` (as respostas guardadas) e as imagens do banco, sem internet. Se faltar algo, segue o sync normal.
- `db.rs`, manutenção: depois de cada sync, `compact()` junta o WAL ao arquivo (`wal_checkpoint(TRUNCATE)`) e roda `VACUUM` se mais de 15% do arquivo ficou vazio (imagens que saíram). Ao abrir para leitura, o WAL da sessão anterior também é juntado.
- `account.rs`: **`conta.db`, o banco da conta**. Guarda só o que é seu e não volta de fonte nenhuma: o histórico de convocações (`convene_*`) e as suas preferências (`user_kv`, chave → JSON). O `tethys.db` virou só cache (dá para apagar e sincronizar de novo).
  - Na primeira abertura, o histórico de instalações antigas é copiado do `tethys.db`. Só depois de conferir as contagens ele é apagado de lá.
  - Antes de cada importação, `backup()` faz uma cópia consistente (`VACUUM INTO`) em `backups/conta-<ms>.db` e guarda as 10 últimas.
- `model.rs`: `Library::build_index()` monta os índices id → posição (`lib.resonator(id)`, `lib.item(id)`…), usados pela UI em vez de varrer as listas.
- Um asset que falha vira `None` na entidade: a UI mostra "sem imagem", nunca um placeholder inventado.

## `tethys-app`
- `app.rs`: shell com **uma view por vez** e histórico (Alt+←/→, botões laterais do mouse). Janela sem moldura do Windows: a barra de título é do app (voltar/avançar, breadcrumb, busca Ctrl+K, minimizar/maximizar/fechar; arrastar move, duplo clique maximiza; bordas redimensionam). Preferências persistidas: view, favoritos, recentes, filtros, pasta, largura da barra e grupos fechados.
- `user.rs`: preferências e marcações que você sentiria falta (preferências do Céu, pulso de entrada, "Pronto" do plano de farm, planejador da convocação, recordes dos minijogos). Ficam no `conta.db` (`user_kv`), não na memória da interface do egui. A leitura é carregada uma vez. A escrita vai para uma thread que junta mudanças seguidas, então arrastar um número não grava a cada quadro. A primeira leitura de cada chave traz o valor antigo da memória da interface e o apaga de lá. Favoritos, recentes e planos de farm continuam no `app.ron` (`Persisted`) por enquanto.
- `sync_ctl.rs`: roda o motor numa thread e publica o progresso. Ao terminar, a UI cria um `Store` novo (caches por id vazios) e reabre o banco das imagens; as texturas não são apagadas, porque a URI de cada imagem é o seu conteúdo.
- `Store` (em `app.rs`): lê o `tethys.db`. Listas em memória com índice por id; fichas lidas sob demanda e guardadas num cache por id (nunca relidas a cada quadro).
- `assets.rs`: carregador de imagens `tethys://asset/<sha256>/<l>x<a>`. Lê o blob numa thread, decodifica e **reduz com Lanczos** (alfa pré-multiplicado) para a menor faixa que cobre o tamanho em pixels físicos (`…@<px>`; cada faixa é uma textura). Enquanto a faixa nova carrega, pinta a mais próxima já pronta; texturas ociosas há 30 s são liberadas. `assets::paint` encaixa (`Fit::Contain`) ou cobre (`Fit::Cover`) **sem esticar** e alinha à grade de pixels; `paint_ex(.., false)` para o que voa (sem tremor). `assets::ambience` calcula numa thread de imagens a paleta de uma arte (véu de cor da ficha) e a guarda no `tethys.db` (`ambience`).
- `sidebar.rs`: barra lateral animada. A largura anima ao recolher (Ctrl+B), tem alça própria de redimensionar (duplo clique recolhe; arrastar abaixo do mínimo encaixa recolhida e arrastar a barra recolhida expande) e um indicador de seleção que desliza. Grupos recolhíveis, Favoritos e Recentes com avatar, item "Plano de farm" com contador, anel de sincronização no rodapé. O menu rola com esmaecimento no topo e na base e uma pílula "Mais ⌄" quando há itens abaixo (nada é cortado seco).
- `motion.rs`: linguagem de movimento única. Três durações (`QUICK` 120 ms, `SETTLE` 240 ms, `TRAVEL` 420 ms) e duas curvas; com "Reduzir movimento" os deslocamentos viram troca de opacidade.
- `backdrop.rs`: fundos escolhidos em Configurações.
  - **Meridiano** (padrão): grade, arco celeste por página, varredura a cada 10 s e holofote no cursor. Só pede repaint durante a varredura e enquanto o holofote se move; no resto, agenda a próxima varredura. Tons Modulação/Lamento.
  - **Cimática de ressonância**: figura de Chladni por página, parada depois de assentar.
- `Store::usage()` (em `app.rs`): índice reverso preguiçoso material → Resonators/armas que o usam (ascensão, habilidades, nós de atributo). Alimenta "Quem mais usa".
- `views/sky.rs`: **Céu do Tethys**, o Início de fato. Arranjos, camadas, constelações (`sky_groups`), Sentinela, órbitas com singularidade central, buraco negro e convocação da ficha. Ver [SKY.md](SKY.md).
  - `sky.rs` guarda o estado (`SkyState`, camadas, arranjos) e monta a tela. O resto mora em `views/sky/`, um arquivo por assunto:
    - `canvas.rs` é o passe do quadro (câmera, projeção, camadas, estrelas, cliques).
    - `synergy.rs` tem o grafo, as constelações e as figuras, com os testes.
    - Os outros: `relations.rs`, `draw.rs`, `hud.rs`, `inspector.rs`, `footer.rs`, `summon.rs` (abrir e voltar da ficha), `ambience.rs`, mais os instrumentos que já existiam.
- **Versão web** ([WEB.md](WEB.md)):
  - `tethys-sync/http.rs`: o trait `Http` e o paralelismo que vira sequência no navegador.
  - `tethys-sync/web.rs`: os bancos no `memvfs`.
  - `tethys-sync/web_proto.rs`: as mensagens trocadas com o Worker.
  - `crates/tethys-worker`: o Web Worker que faz a rede.
  - `tethys-app/src/web/`: o início no `<canvas>`, a cópia dos bancos no OPFS e a conversa com o Worker.
- `icon.rs`: ícone do app a partir de `assets/icon/tethys.png`, usado na janela e barra de tarefas, na marca dentro do app e no `--export-icon` (`.ico` + PNGs). O `build.rs` grava o `tethys.ico` no `.exe`.
- `Ctx.entered` (em `app.rs`): instante da última navegação. As animações de entrada comparam com ele, então minimizar e restaurar não as repete.
- `views/home.rs`: painel antigo do Início (fora do roteamento). Leituras do arquivo, vistos recentemente, composição por elemento/arma e novidades do último sync.
- `views/catalog.rs`: busca (PT/EN, sem acento), filtros em linhas com contagem por faceta, ordenação e grade de cards com a arte de corpo do Resonator (preenche a largura), navegação por teclado. Clique abre a página do Resonator.
- `views/resonator.rs`: página do Resonator. Hero colapsável (sliver: banner com parallax e arte de corpo que encolhe numa barra compacta fixa), navegação de seções presa no topo com scrollspy e rolagem suave, e seções Visão geral, Atributos (nível 1–90 e gráfico de crescimento arrastável), Habilidades (cards recolhíveis com multiplicadores por nível), Cadeia (constelação S1–S6), Armas compatíveis (a coluna de assinatura só aparece quando existe uma 5★ de assinatura) e Perfil e história. A **Mesa de farm** fica num trilho à direita a partir de 1400 px de largura, ou como seção Materiais abaixo disso.
- `views/farm.rs`: **Mesa de farm** e **Plano de farm**. A mesa escolhe o nível atual → alvo, cada habilidade atual → alvo e os nós de atributo, e soma só o que falta (itens + créditos; EXP e habilidades inerentes ficam de fora, e a tela diz isso). "Quem mais usa" mostra quem compartilha o material. O Plano (`--view farm`) lista os Resonators acompanhados com edição inline (um por vez) e o total geral, com a divisão por Resonator no hover. Persistido em `Persisted.farm`.
- `views/weapons.rs`: catálogo de armas (busca, tipo, raridade, ordenação) e página da arma. O hero segue o do Echo (arte com gradiente arredondado, fatos no nível escolhido). Uma barra de ajuste (nível + R1–R5), passiva e história, crescimento por nível com gráfico e **ascensão como tabela** material × etapa com coluna Total e linha de Créditos.
- `views/echoes.rs`: Echoes e Sonatas (filtro por Sonata com efeitos de 2/5 peças, elemento, classe, busca; página do Echo) e Inimigos (elemento, classe, busca, descrição).
- `views/sources.rs`: pasta do app, sincronização, novidades e fontes. Os endpoints ficam num "Detalhes técnicos" recolhido.
- `views/settings.rs`: Configurações (fundo, reduzir movimento…).
- Layout: as telas usam a largura toda (sem largura máxima fixa), sem faixa vazia à direita.
- `theme.rs`: Bloom 8, base shadcn/ui zinc escuro (`docs/DESIGN_DIRECTION.md`): superfícies neutras, borda de 1px, primário branco, cor só no dado. Fontes do Google embutidas (Inter, JetBrains Mono, Newsreader); Segoe UI Symbol como reserva de símbolos. `gradient_rounded` pinta gradientes que respeitam o raio do card (leque de triângulos no contorno arredondado), e as imagens são pintadas com o mesmo raio. **Regra:** cantos sempre acompanham a borda, e nunca há filete colorido no topo dos cards.

## Scripts
- `scripts/dev.js`: modo dev (recompila ao salvar e roda de uma cópia do executável).
- `scripts/cargo.js`: acha o `cargo` sem depender do PATH do `cmd.exe`.
- `scripts/release.js`: release completo e manifesto de atualização. Ver [BUILD.md](BUILD.md).

## Pasta do app
```
tethys.db      cache da biblioteca (listas, fichas, imagens); recriável por sync
conta.db       seu: histórico de convocações + preferências (user_kv)
backups/       cópias do conta.db (as 10 últimas, uma antes de cada importação)
raw/           respostas brutas das fontes (.gz, só a última de cada) + index.json (pedido → arquivo)
banners.json   calendário de banners em cache
app.ron        estado da janela e do egui + Persisted (recentes, filtros; cópia de reserva dos favoritos e planos)
```

## Decisões
- **Registro em JSON por linha** nas tabelas da biblioteca (em vez de colunas): a biblioteca inteira cabe em memória e é lida de uma vez, e as fichas (~80 KB cada) são lidas por id. Ninguém consulta por campo, então colunas só aumentariam as migrações. Fica assim enquanto nenhuma tela precisar filtrar no banco.
- **Sem dock de abas.** Num app de consulta, uma view por vez com histórico é mais simples. O redimensionamento fica onde ajuda: barra lateral, colunas e tamanho dos cards.
- **Sem painel de detalhes no catálogo.** Um clique leva direto à página do Resonator; um passo intermediário ("abrir dossiê") não fazia sentido.
- **egui/eframe**: 100% Rust, nativo no Windows, sem webview.
