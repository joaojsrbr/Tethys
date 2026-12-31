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

## Pastas do repositório

```
crates/
  tethys-sync/   motor único de sincronização (fontes → pasta do app). Biblioteca.
  tethys-calc/   a conta de dano: fórmula do jogo, bônus, rotação e afinação dos ecos. Só contas. Biblioteca.
  tethys-scene/  leitor das cenas animadas do convene (esqueleto 2D com malhas). Só contas. Biblioteca.
  tethys-agent/  a conversa com os provedores de IA: chave no cofre, modelos, resposta e gasto. Biblioteca, só desktop.
  tethys-app/    o app (egui/eframe): tethys.exe no Windows e WebAssembly na web
  tethys-input/  o painel de botões da Rotação ao vivo. Binário à parte: tethys-input.exe
  tethys-cli/    sincronização sem interface. Binário: tethys-sync.exe
  tethys-worker/ Web Worker da versão web (faz a rede fora da página)
data/samples/    amostras pequenas das fontes, para testes e documentação do formato
docs/            direção de design, fontes de dados, arquitetura, céu, web, build
installer/       tethys.iss: instalador (Inno Setup 6)
scripts/         atalhos Node: dev (recompila ao salvar), cargo, versao, release, fila de PRs, guias da web
```

Em `docs/historico/` estão o briefing original (`PROMPT.md`) e o plano do Céu que saiu na 0.3.0 (`CEU_NOVO.md`). Servem para entender decisões antigas, não para seguir.

## Princípio: nada estático

O app **não embute dado do jogo**. Tudo vem do motor de sincronização, que grava na pasta do app.

A única exceção são quatro emblemas de facção (`crates/tethys-app/assets/emblems`: Fractiverso, Colaboração, Mengzhou e Nova Federação) que a fonte não traz ou traz errados. A fonte entrega um logo genérico para eles.

## `tethys-sync`
- `source.rs`: trait `Source`. Cada fonte devolve um `Batch` (entidades normalizadas + `AssetRequest{url, path}`).
- `encore.rs`: primeira fonte (Resonators, detalhes com custos, armas). `encore_more.rs`: materiais (inclui sempre os de EXP, tipos 11 e 12), Echoes + Sonatas e inimigos.
- `nanoka.rs`: fonte **complementar** (liga/desliga em Fontes de dados ou em Configurações; `SyncOptions.sources`). Usa a versão `live` do manifesto e só preenche campos vazios: `recommended_weapons`, `level_exp` e `damage` (a tabela de danos) da ficha e `Item.exp` das poções/núcleos. Se falhar, vira aviso e o sync segue com a Encore.
- `kuro_guides.rs`: fonte complementar com todos os guias da plataforma oficial da Kuro (`ResonatorDetail.guides`, do mais curtido ao menos) e a equipe recomendada (`ResonatorDetail.team`). Para a equipe, guarda o time do guia mais curtido e, em `TeamRec.second`, o do guia mais curtido com outros titulares. Os `mayRoleGbId` publicados viram `Batch.id_aliases`, e `lib.rs` canoniza ids de variantes (ex.: Rover) antes de juntar. Também liga/desliga e também é tolerante a falha.
- `dpr_sheet.rs`: fonte complementar com os times que a comunidade mediu (planilha "DPR Calc Results"): lê as abas em CSV, casa os nomes e apelidos com a biblioteca e guarda em `Library::measured`.
- `echo_tables.rs`: fonte complementar com as tabelas do cliente do jogo (dump público `BinData`). Dá o sistema de ecos dourados da Oficina: atributos principais por custo, sub-atributos com os valores fixos e os níveis. Também liga/desliga ("Tabelas do jogo").
- `convene.rs`: histórico de convocações da conta. Acha a URL no log do jogo, busca na API oficial e **soma** ao que já está no `conta.db`. Também faz o pity, o 50/50 e a agenda de banners (`Schedule`, do tide-tracker, em cache no `banners.json`).
- `update.rs`: o manifesto `latest.json`, a comparação de versões e o download conferido (tamanho e sha256). A troca dos arquivos fica no app (`updater.rs`).
- `text.rs`: normaliza o texto rico das fontes (tags HTML e Unity) para quebras reais e destaques `**…**`.
- `http.rs`: o trait `Http` (reqwest no desktop, Worker na web). No desktop, os erros passageiros (tempo esgotado, conexão, 5xx, 429) têm mais duas tentativas, com 1,5 s e 4 s de espera.
- `encore_more.rs`: os efeitos de Sonata usam o texto já preenchido da ficha do Echo (`FetterDetails`) quando a lista ainda traz `{n}`.
- `encore.rs`, detalhes: Normaliza PT e EN, junta variantes, gera caminhos de asset seguros (sem `..`, só `[A-Za-z0-9/_.-]`).
- `lib.rs`: `sync()` busca as fontes, guarda o bruto em `raw/`, baixa os assets em paralelo (3 tentativas), **reaproveita** o que já está no banco com o mesmo URL, grava tudo no `tethys.db` numa transação só e calcula as novidades. `import_legacy` converte uma pasta no formato antigo (`library.json`, `details/`, `assets/`…) para o banco uma vez, sem rede; os arquivos antigos não são apagados.
- `db.rs`: esquema do `tethys.db` (`PRAGMA user_version`). Uma tabela por entidade com o **id do jogo como chave** (`resonator`, `weapon`, `item`, `echo`, `sonata`, `monster`, `element`, `weapon_type`, e as fichas `resonator_detail`, `weapon_detail`, `echo_detail`; registro em JSON). Imagens **deduplicadas pelo conteúdo**: `asset` (caminho → url, sha256) aponta para `blob` (sha256 → bytes, largura, altura); blob sem caminho é apagado. `sync_run` guarda o resumo de cada sync. Modo WAL: a UI lê enquanto o sync grava.
- `raw.rs`: a `raw/`.
  - **Gravação:** cada resposta vai comprimida (gzip), só a última de cada caminho. O arquivo antigo sem compressão é apagado.
  - **Índice:** durante o sync, `Recorder` anota que pedido trouxe cada conteúdo. Com o que a `raw_sink` gravou, sai o `raw/index.json` (pedido → arquivo).
  - **Reconstrução sem rede:** quando o esquema do `tethys.db` muda, `migrate` refaz só as tabelas da biblioteca e mantém `asset`/`blob`. O próximo sync vê o banco sem biblioteca, com imagens e com índice, e chama `rebuild_offline`: refaz tudo com `Replay` (as respostas guardadas) e as imagens do banco, sem internet. Se faltar algo, segue o sync normal.
- `pack.rs` (web): tira as imagens do banco para um pacote à parte, e escreve a biblioteca pronta que a página publica.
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
- `motion.rs`: linguagem de movimento única. Três durações (`QUICK` 120 ms, `SETTLE` 240 ms, `TRAVEL` 420 ms) e duas curvas; com "Reduzir movimento" os deslocamentos viram troca de opacidade. As cenas animadas andam a 60 quadros por segundo com a pessoa mexendo e a 30 com a tela parada (`breathe`). Marca que chama atenção pulsa três vezes e fica acesa (`beacon`).
- `backdrop.rs`: peças de ambiente (brilho radial e sorteio que se repete). O fundo do app é liso (`theme::BASE`). A única tela com fundo próprio, além do Céu, é a ficha do Resonator.
- `scene.rs` e `scene/`: **a cena viva de um Resonator**, a animação que o jogo mostra no convene. Fica atrás da ficha, no topo do Convene e dentro do sistema da pessoa no Céu. As telas pintam a mesma cena e só dizem onde ela deve estar (`Shot`), então ela viaja de uma para a outra sem corte.
  - `cast.rs`: a tabela de quem tem cena (40 pessoas), com o meio do rosto e a altura do enquadramento. É escrita à mão porque o campo `Luckdraw` da fonte aponta várias pessoas para a cena errada. Uma segunda tabela, `PORTRAITS`, tem o retrato animado das 5★ sem cena (6 pessoas): só o Convene usa, por `scene::living`.
  - `load.rs`: baixa os arquivos na primeira vez que alguém abre a pessoa (1,5 a 9 MB; retrato com duas folhas de imagem vira uma só, empilhada) e os guarda em `scenes/`, na pasta do app, ou no cache do navegador. Sem rede, a ficha usa a arte parada e tenta de novo depois.
  - `fine.rs` (só no desktop): a imagem original no lugar da reduzida. Quando a cena passa de 700 px de altura e fica 2 s em uso, busca a original, confere se o recorte é o mesmo, reduz de 8192 × 4096 para 6144 × 3072 e guarda como `scenes/<nome>.alta.webp` (11 a 16 MB nas três medidas). A reduzida fica na tela até a troca, de 0,24 s; se algo falhar, continua ela. Baixa uma por vez. A chave fica em Configurações, "Cenas em alta definição". Os retratos animados ficam de fora.
  - `draw.rs`: a pintura na placa de vídeo, com o véu escuro atrás do texto. Mantém até 3 cenas e solta as que ninguém vê há 45 s.
  - **Limite de memória da placa:** uma cena reduzida ocupa até 25 MB, e uma em alta, 100 MB (6144 × 3072 em RGBA, mais duas reduções). Fora as que estão juntas na tela, só uma em alta fica guardada: a outra sai 6 s depois. Então são 100 MB numa ficha e até 300 MB com três pessoas grandes na Vitrine.
  - **Alguém novo:** ache a pasta em `UiLuckdraw/Spine/Character`, abra a cena, confirme que é a pessoa certa e some uma linha em `cast.rs`, em ordem de id.
  - Os arquivos são arte do jogo: nunca entram no repositório.
- `shutter.rs`: a foto da tela que sai, usada nas passagens. Entre a grade e a ficha, a tela antiga escurece e a nova acende (0,38 s). Entre o Céu e a ficha, a nova abre a partir da estrela, e a volta fecha nela.
- `Store::usage()` (em `app.rs`): índice reverso preguiçoso material → Resonators/armas que o usam (ascensão, habilidades, nós de atributo). Alimenta "Quem mais usa".
- `views/sky.rs`: **Céu do Tethys**, o Início de fato. Arranjos, camadas, constelações (`sky_groups`), Sentinela, órbitas com singularidade central, buraco negro e convocação da ficha. Ver [SKY.md](SKY.md).
  - `sky.rs` guarda o estado (`SkyState`, camadas, arranjos) e monta a tela. O resto mora em `views/sky/`, um arquivo por assunto:
    - `canvas.rs` é o passe do quadro (câmera, projeção, camadas, estrelas, cliques).
    - `synergy.rs` tem o grafo, as constelações e as figuras, com os testes.
    - Os outros: `relations.rs`, `draw.rs`, `hud.rs`, `inspector.rs`, `footer.rs`, `summon.rs` (abrir e voltar da ficha), `ambience.rs`, mais os instrumentos que já existiam.
- `archive.rs`: o índice do **Arquivo**, montado aos poucos a partir das fichas (`Builder::step`): quem fala, os assuntos e as vozes de cada um. `marks` acha os nomes dentro de um texto e `search` responde à busca.
- `regions.rs`: a região e a casa de cada pessoa. O Céu e o Arquivo usam a mesma regra.
- `views/archive.rs`: a tela do **Arquivo** (`#arquivo/<assunto>`). `archive/stage.rs` pinta a cena de quem fala na tela inteira e a troca em círculo; só baixa uma cena depois de 0,4 s parada na mesma pessoa. `archive/ruler.rs` é a régua por versão ou por lugar.
- **Versão web** ([WEB.md](WEB.md)):
  - `tethys-sync/http.rs`: o trait `Http` e o paralelismo que vira sequência no navegador.
  - `tethys-sync/web.rs`: os bancos no `memvfs`.
  - `tethys-sync/web_proto.rs`: as mensagens trocadas com o Worker.
  - `crates/tethys-worker`: o Web Worker que faz a rede.
  - `tethys-app/src/web/`: o início no `<canvas>`, a cópia dos bancos no OPFS e a conversa com o Worker.
- `icon.rs`: ícone do app a partir de `assets/icon/tethys.png`, usado na janela e barra de tarefas, na marca dentro do app e no `--export-icon` (`.ico` + PNGs). O `build.rs` grava o `tethys.ico` no `.exe`.
- `Ctx.entered` (em `app.rs`): instante da última navegação. As animações de entrada comparam com ele, então minimizar e restaurar não as repete.
- `views/ui.rs`: **os controles do app**, um desenho só para cada: `pill`, `icon_btn`, `link`, `segmented`, `switch`, `search_field` ("/" foca, Esc limpa), `page_header`, `section_title`, telas vazias com ação (`empty_sync`, `empty_filtered`), `ListKeys` (setas numa lista ou grade) e o aviso de "Desfazer" (`undo_offer`). Tela nova usa estes, nunca `ui.button`. Contagem passa por `plural` e tooltip por `rich_tip`/`action_tip` (`views/mod.rs`). Cursor, anel de foco e rolagem até o item em foco vêm de `motion::end_frame`.
- `views/catalog.rs`: busca (PT/EN, sem acento), filtros em linhas com contagem por faceta, ordenação e grade de cards com a arte de corpo do Resonator (preenche a largura), navegação por teclado. Clique abre a página do Resonator.
- `views/resonator.rs`: página do Resonator. Hero colapsável (sliver: banner com parallax e arte de corpo que encolhe numa barra compacta fixa), navegação de seções presa no topo com scrollspy e rolagem suave, e seções Visão geral, Atributos (nível 1–90 e gráfico de crescimento arrastável), Habilidades (cards recolhíveis com multiplicadores por nível), Cadeia (constelação S1–S6), Armas compatíveis (a coluna de assinatura só aparece quando existe uma 5★ de assinatura) e Perfil e história. A **Mesa de farm** fica num trilho à direita a partir de 1400 px de largura, ou como seção Materiais abaixo disso. Só as seções à vista são montadas (`resonator/lazy.rs`): as outras ocupam a altura medida da última vez.
- `views/farm.rs`: **Mesa de farm** e **Plano de farm**. A mesa escolhe o nível atual → alvo, cada habilidade atual → alvo, as habilidades inerentes e os nós de atributo, e soma só o que falta (itens, créditos e o EXP de nível do Resonator, com a Nanoka ligada). A página da arma tem a sua mesa (ascensão e créditos; o EXP da arma fica de fora porque nenhuma fonte traz a tabela, e a tela diz isso). "Quem mais usa" mostra quem compartilha o material. O Plano (`--view farm`) lista Resonators e armas acompanhados, com edição no próprio card e o total geral. Persistido em `Persisted.farm`.
- `views/weapons.rs`: catálogo de armas (busca, tipo, raridade, ordenação) e página da arma. O hero segue o do Echo (arte com gradiente arredondado, fatos no nível escolhido). Uma barra de ajuste (nível + R1–R5), passiva e história, crescimento por nível com gráfico e **ascensão como tabela** material × etapa com coluna Total e linha de Créditos.
- `views/echoes.rs`: Echoes e Sonatas (filtro por Sonata com efeitos de 2/5 peças, elemento, classe, busca; página do Echo) e Inimigos (elemento, classe, busca, descrição).
- `views/calc.rs` e `views/calc/`: **Oficina**, a tela única de time, build e dano. Quem chega de outra tela (ficha, arma, Echo, guia, Céu, `#build/<nome>`) cai nela já com a pessoa aberta.
  - Sem interface: `draft.rs` (a build editável; o ponto de partida é a do guia escolhido), `model.rs` (a ponte para o `tethys-calc`; refaz a conta só quando algo muda) e `check.rs` (testes `--ignored` que põem a conta ao lado da planilha; `DADOS` aponta outra pasta de dados).
  - Importar os ecos da imagem do bot da Kuro (`/create`): `scan.rs` é o leitor, sem tela, e `import.rs` é a folha com a prévia. O cartão tem disposição fixa, então cada pedaço é comparado só com o que pode estar ali: a arte com os ícones do banco, o nome do atributo escrito com a Inter, e o número com os valores que o jogo sorteia. Sem servidor e sem OCR; o que não passa da margem fica vazio e marcado. Se o bot mudar o desenho do cartão, as posições ficam no começo do `scan.rs`.
  - Na tela: `team.rs` (as três lâminas do time, com modo e ordem: em cima quem fecha a rotação), `meter.rs` (dano em 1 rotação e em 4, e a régua dos ecos), `measured.rs` (os times medidos pela comunidade e o dano pela planilha), `echoes.rs` (os cinco ecos e o editor), `moves.rs` (golpes e a conta aberta), `buffs.rs` (bônus), `rotation.rs` (a volta e a sequência), `stats.rs` (atributos) e `pick.rs` (escolher pessoa, arma ou eco, com o ganho de cada um).
- `views/crew.rs`: o time principal fora da Oficina: o bloco do menu, o botão "Pôr no time" dos cards e da ficha, e o retrato que vai até a vaga. A Oficina publica o time e o dano em `calc/glance.rs`; aqui só se lê e se pede mudança.
- `views/teams.rs`: os times guardados e quem combina com quem, que vem só dos guias da Kuro (`TeamRec`). Não tem tela própria: a Oficina e o Céu usam.
- `roster.rs`: quem você tem, por três origens em ordem de força: o que você marcou à mão (`owned_manual`), o histórico de convocações e o Rover, que vem com a conta. Quem veio de evento ou de antes do histórico só aparece depois de marcado.
- `views/convene.rs`: **Convene e pity** ([CONVENE.md](CONVENE.md)). Pity por banner, histórico, planejador de Astrite e importação pelo log do jogo. O topo (banner vivo, resumo de cada aba e régua de pity) mora em `views/convene/hero.rs`. Um trecho que começou antes do histórico guardado desenha a faixa do que ficou de fora (`seg_span`).
- `views/news.rs`: **Novidades**, o `CHANGELOG.md` embutido no executável. Abre sozinha depois de uma atualização (`news_seen`).
- `updater.rs`: atualização automática do desktop ([AUTO_UPDATE_PLAN.md](AUTO_UPDATE_PLAN.md)). Verifica a cada 6 h, baixa, confere e aplica com um reinício; tem rollback. Fica desligada na web e nos builds de desenvolvimento.
- `account_io.rs`: exportar e importar a conta (`conta.db`) para outro computador ou navegador.
- `route.rs`: endereços das telas (`#resonator/yangyang`, `#armas`, `#build/<nome>`). Na web, a barra de endereço acompanha a tela; no desktop, a paleta copia o link da versão web.
- `perf.rs`: medidor de desempenho (F3), com quadros/s, CPU por quadro, texturas e memória.
- `gpu.rs`: pintura do Céu na GPU (nebulosas e brilho das estrelas) por `egui_glow`, em OpenGL no Windows e WebGL2 na web. Sem GPU, volta às malhas do egui.
- `views/sources.rs`: **Fontes de dados**. Sincronização e novidades. As fontes (liga/desliga, situação e uma amostra do que cada uma trouxe) moram em `views/sources/origins.rs`, com os endpoints recolhidos em cada linha. As que não passam pelo sync (agenda, histórico, cenas, arquivos do jogo e o que já vem no app) moram em `views/sources/others.rs`, e as peças da linha em `views/sources/row.rs`. Fonte nova em [DATA_SOURCES.md](DATA_SOURCES.md) ganha uma linha na tela.
- `views/settings.rs`: **Configurações**, em cinco seções: agente, aparência, dados do jogo, conta e pasta, atualizações. `settings::jump` abre a tela numa delas.
  - `settings/agent.rs` (só desktop): os provedores e, do escolhido, a ligação, o modelo, o limite do mês e o teste. O campo da chave é esvaziado ao guardar.
  - `settings/account.rs`: a conta e a pasta. O tamanho por parte, só no desktop, sai de `settings/disk.rs`, medido numa thread.
- `agent.rs` (só desktop): o provedor, o modelo e o limite escolhidos (`Persisted.agent`, no `app.ron`) e o livro de gastos. A chave não passa por ele: é lida do cofre na thread do pedido.
  - `agent/tools.rs`: o que a Náia pode ler, abrir e mudar. Usa as mesmas contas das telas. Cada consulta é uma `Piece`, que a tela mostra e o modelo lê, então os dois veem o mesmo número. Cada mudança é uma `Change`, com o antes e o depois, que se desfaz. Não há ferramenta de arquivo, comando ou internet. A lista é a mesma em todo pedido.
  - `agent/chat.rs`: a conversa, o laço de até 10 consultas por pergunta e o `agente.db`. O pedido roda em `Job`; as ferramentas, na thread da tela, em `Chat::step`, com qualquer tela aberta. A conversa só cresce: reescrever o que o provedor já leu invalida o cache e o raciocínio assinado. `clean` tira UID e link de convocações do que sai.
- `views/cabin.rs` (só desktop): **Cabine da Náia** (`#naia`), o astrolábio, que aponta de que parte do app veio a resposta, e a conversa. O botão do cabeçalho e o Ctrl+J levam o assunto da tela aberta.
- `naia.rs` (só desktop): **a Náia em 3D**, na Cabine. Não há animação gravada: cada osso gira em volta do próprio lugar, conforme o que acontece na conversa (`Mood`).
  - `naia/glb.rs`: lê o GLB (malhas com ossos, sem textura). `naia/paint.rs`: desenha em OpenGL, com luz em duas tintas, contorno e bordas suavizadas; quadro igual reaproveita a imagem, e a placa solta tudo depois de 20 s sem ninguém ver. Os olhos, a boca e as sobrancelhas são contas no shader, por isso piscam e olham sem malha própria.
  - `assets/naia/naia.glb` sai de `scripts/naia.py`, que modela tudo no Blender 5.1, sem arquivo .blend: `blender --background --factory-startup --python scripts/naia.py -- crates/tethys-app/assets/naia/naia.glb`. Para mudar o corpo ou a roupa, mude o script e grave de novo.
- `views/calc/desk.rs` (só desktop): a Oficina para quem não está nela. Lê uma build, mede uma troca sem fazer, e muda ou volta a build e o time principal.
- Layout: as telas usam a largura toda (sem largura máxima fixa), sem faixa vazia à direita.
- `theme.rs`: Bloom 8, base shadcn/ui zinc escuro (`docs/DESIGN_DIRECTION.md`): superfícies neutras, borda de 1px, primário branco, cor só no dado. Fontes do Google embutidas (Inter, JetBrains Mono, Newsreader) e os ícones Lucide (`theme::icon`, desenhados por `paint_icon` / `ic`); Segoe UI Symbol fica só como reserva de símbolos de texto (★). `gradient_rounded` pinta gradientes que respeitam o raio do card (leque de triângulos no contorno arredondado), e as imagens são pintadas com o mesmo raio. **Regra:** cantos sempre acompanham a borda, e nunca há filete colorido no topo dos cards.

- `views/overlay.rs`: **Rotação ao vivo**, a tela do overlay. A prévia chama `tethys_input::scene::paint`, o mesmo desenho do jogo. O trio fica no `conta.db` (`overlay_team`).
- `views/runs.rs`: a aba **Histórico** dela. Lista as lutas de `<dados>/overlay/lutas/`, toca cada uma com `tethys_input::rec::Player` e importa, exporta e faz backup em `.tethysrun`. Também corta, anota, divide em voltas (`run::Stats::laps`) e compara duas lutas.
- `views/target.rs`: a aba **Rotação alvo**, onde a sequência é montada e ajustada.
- `assoc.rs`: dois cliques num `.tethysrun`. O registro fica em `HKCU\Software\Classes` (o instalador grava as mesmas chaves). O segundo `tethys.exe` deixa o pedido em `overlay/abrir.json`, traz a janela aberta para a frente e sai.

## `tethys-calc`
A conta de dano. Não lê arquivo, não faz rede e não desenha: recebe as fichas da biblioteca e devolve números.
- `formula.rs`: atributo e golpe como o cliente do jogo calcula, inclusive onde ele arredonda e onde usa precisão simples. Porcentagem é inteiro em décimos de milésimo.
- `effect.rs`: lê os bônus nos textos do jogo (parcela, elemento, gatilho, quem recebe, acúmulos). O que a frase não deixa claro fica desligado, e a tela mostra a frase. `rules.rs` diz só a **estrutura** dos textos que a leitura comum não separa; o valor continua vindo da fonte. `chains.rs` faz o mesmo com as constelações.
- `routes.rs`: a sequência escrita de cada Resonator, por modo. O teste avisa quando a ficha muda o nome de um golpe.
- `negative.rs`: o dano próprio dos efeitos negativos, por acúmulo.
- `kit.rs`: golpes, atributos e bônus de cada personagem, arma, eco e sonata. Junta o texto da ficha com a tabela de danos.
- `run.rs`: joga as rotações do time, golpe por golpe (`Team::laps` seguidas, com os bônus passando de uma para a outra; as que saem iguais são contadas uma vez e multiplicadas), e responde "e se" sem jogar de novo. Não há tempo: nenhuma fonte diz quanto dura cada animação.
- `squads.rs`: os testes do que depende do time: modos, estados e bônus de colega.
- `tune.rs`: quanto rende cada sorteio e cada atributo principal, e o teto dos ecos.

## `tethys-agent`
A conversa com os provedores de IA. Não conhece telas nem a biblioteca: recebe o pedido pronto e devolve texto, chamadas de ferramenta e uso. Fica fora da versão web, onde não há cofre para a chave.
- `lib.rs`: `Provider`, `Link` (provedor, endereço e chave), `turn` (um turno, com o texto aos poucos), `models` e `Fault`, os erros com a frase que a tela mostra.
- Um arquivo por formato: `claude.rs` (biblioteca oficial), `openai.rs` (Responses, com `store: false`) e `compatible.rs` (Gemini, OpenRouter, Ollama e outros). A mensagem original volta inteira ao mesmo modelo, porque há provedor que assina as chamadas.
- `net.rs`: endereço (`http` só neste computador), erros sem a chave no texto e leitura dos eventos. **Nenhum pedido segue redirecionamento**: a chave só vai ao endereço do provedor dela.
- `vault.rs`: a chave no Gerenciador de Credenciais do Windows, uma entrada por provedor. Nunca em arquivo, log ou conta exportada.
- `usage.rs`: o gasto do mês em `agente-uso.json` e o limite. Em dólar quando há preço (a tabela da Anthropic, ou o que o OpenRouter informa), em tokens quando não há. No limite, o pedido não sai. Resposta parada no meio soma uma estimativa.
- `probe.rs`: o "Testar". O modelo precisa consultar o app para responder; quem não consulta é reprovado.
- `job.rs`: um pedido numa thread própria, que a tela consulta a cada quadro e pode parar.
- `fake.rs`: servidores falsos neste computador. Nenhum teste sai para a rede.

## `tethys-input`
O overlay de botões, um executável à parte que roda como administrador: o jogo roda elevado, e o Windows só entrega as teclas a outro processo elevado. É também uma biblioteca, que o app usa na prévia.
- `reader.rs`: lê as teclas a cada 4 ms e o controle por XInput, só com o jogo (ou o próprio overlay, no modo Ajustar) na frente. Nunca abre o processo do jogo.
- `input.rs`: os comandos, o que cada aperto vira e a rotação de demonstração. Com um time escolhido, supõe a vaga 1 em campo até a primeira troca.
- `rec.rs`: a gravação da luta (`Recorder`, só no jogo e só com a opção ligada) e o replay dela (`Player`). A luta em andamento vai para `lutas/.gravando` a cada 5 s.
- `scene.rs`: junta o desenho. `keys.rs` (teclado e mouse), `pad.rs` (controle), `timeline.rs` (trilho e lista) e `draw.rs` (o que têm em comum).
- `guide.rs`: a faixa da rotação alvo e o tempo desde o último uso. Quem acompanha os apertos é `tethys_sync::target::Guide`, o mesmo que dá a nota de uma luta gravada.
- `geom.rs`: a moldura e as contas de mover e redimensionar. `window.rs`: a janela transparente e o modo Ajustar. `win.rs`: as chamadas do Windows.
- `foto.rs` e `gesture_demo.rs`: só no build de desenvolvimento, para conferir o desenho fora da tela.

O app e o overlay conversam só por arquivos em `<dados>/overlay/` (`tethys-sync/overlay.rs`): batimento, pedido de fechar, configuração, lugar, time, rotações alvo (`alvos.json`, `tethys-sync/target.rs`), aparências guardadas (`perfis.json`) e lutas gravadas. `tethys-sync/run.rs` é o formato `.tethysrun`: JSON com gzip, versionado, com uma lista de lutas. Guarda os apertos (instante, duração e o nome do comando), o time e as teclas, sem nada da conta. O que vem de fora tem o tamanho limitado e a identidade recalculada pelo conteúdo. `tethys-sync/game_input.rs` lê o esquema de teclas do `Input.ini` do jogo, só leitura.

## Scripts
- `scripts/dev.js`: modo dev (recompila ao salvar e roda de uma cópia do executável).
- `scripts/cargo.js`: acha o `cargo` sem depender do PATH do `cmd.exe`.
- `scripts/release.js`: release completo e manifesto de atualização. Ver [BUILD.md](BUILD.md).
- `scripts/web-guides.js`: cópia dos guias da Kuro para a versão web, que não pode buscá-los direto (sem CORS). Ver [WEB.md](WEB.md).

## Pasta do app
Fica em `data\`, dentro da pasta do executável, tanto na versão portátil quanto na instalada (e em `data\app\` do repositório somente em desenvolvimento). Se a pasta do executável for somente-leitura, cai para `%LOCALAPPDATA%\Tethys`. `TETHYS_DATA_DIR` troca o lugar.

```
tethys.db      cache da biblioteca (listas, fichas, imagens); recriável por sync
conta.db       seu: histórico de convocações + preferências (user_kv)
backups/       cópias do conta.db (as 10 últimas, uma antes de cada importação)
raw/           respostas brutas das fontes (.gz, só a última de cada) + index.json (pedido → arquivo)
banners.json   calendário de banners em cache
agente-uso.json  tokens e custo da agente no mês, por provedor (sem chave e sem conversa)
agente.db      a conversa com a Náia; fora da conta exportada, e "Apagar conversa" remove o arquivo
app.ron        estado da janela e do egui + Persisted (recentes, filtros; cópia de reserva dos favoritos e planos)
```

Na sincronização seguinte, uma imagem que já está na pasta e bate com o manifesto não é baixada de novo. Os Resonators adicionados ou removidos entre duas sincronizações ficam registrados no manifesto.

## Decisões
- **Registro em JSON por linha** nas tabelas da biblioteca (em vez de colunas): a biblioteca inteira cabe em memória e é lida de uma vez, e as fichas (~80 KB cada) são lidas por id. Ninguém consulta por campo, então colunas só aumentariam as migrações. Fica assim enquanto nenhuma tela precisar filtrar no banco.
- **Sem dock de abas.** Num app de consulta, uma view por vez com histórico é mais simples. O redimensionamento fica onde ajuda: barra lateral, colunas e tamanho dos cards.
- **Sem painel de detalhes no catálogo.** Um clique leva direto à página do Resonator; um passo intermediário ("abrir dossiê") não fazia sentido.
- **egui/eframe**: 100% Rust, nativo no Windows, sem webview.
