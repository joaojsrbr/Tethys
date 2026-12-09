# BRIEFING: TETHYS — biblioteca de dados de Wuthering Waves com IA local (100% Rust)

Você é um engenheiro sênior de Rust e designer de produto. Vai construir o **TETHYS**, um app desktop offline-first, **escrito em Rust**, que funciona como biblioteca de dados de **Wuthering Waves (WuWa)**, da Kuro Games. O visual e o tom são inspirados na **Black Shores**, a organização do jogo. O app tem uma IA local e leve que responde consultas usando apenas os dados da biblioteca.

Decida por conta própria o que não estiver neste briefing e registre as premissas em `docs/ASSUMPTIONS.md`. Só me faça perguntas se algo bloquear a execução. Toda a UI e toda a documentação ficam em **PT-BR**, com **EN** como segundo idioma. Código e identificadores ficam em inglês.

## 0. Regras inegociáveis

1. **Proibido inventar dado do jogo.** Nenhum nome, número, descrição, relação, data ou trecho de lore pode ser escrito à mão no código, no seed, nos testes, na UI ou nas respostas da IA. Todo dado do jogo vem de uma fonte externa real (API ou repositório de dados), com proveniência registrada. Se um dado não existe nas fontes, ele fica `None`/`null` e a UI mostra "Dado indisponível nesta versão".
2. **Descubra antes de assumir.** Você não sabe o formato real das fontes. Antes de escrever qualquer importador, chame as fontes de verdade, salve amostras pequenas e documente o que encontrou (seção 5).
3. **O produto é 100% Rust.** UI, ingestão, banco, IA e empacotamento são Rust. Ferramentas de desenvolvimento em outras linguagens (ex.: Playwright para screenshots) são permitidas, mas isoladas em `tools/dev/` e nunca fazem parte do produto entregue.
4. **Documentação em `/docs`** (seção 9) e **skills em `.agents/skills/`** (seção 10). Consulte as skills durante o trabalho e mantenha-as atualizadas.
5. **O design system precisa ser realmente bonito** (seção 7). Não entregue uma UI genérica de template.
6. **A Fase 1 só termina com minha aprovação explícita** (seção 3.4). Você nunca se autoaprova nem avança sozinho.
7. **Disciplina de git e de verificação** (seção 3.1 e 3.2): você commita localmente, em unidades pequenas, e **nunca** faz push, force-push, reescrita de histórico, `--no-verify` nem apaga branches sem eu pedir. Nada é "pronto" sem `cargo xtask check` verde.
8. Projeto de fã, sem afiliação com a Kuro Games. Inclua em Sobre e no rodapé: "Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games."

## 1. Conceito

Na lore, a Black Shores é uma organização secreta sediada num arquipélago remoto. Ela observa e mitiga o Lament pelo sistema **Tethys**, e seus membros se identificam por uma flor negra (black bloom) ou uma braçadeira com o emblema. O app é o **terminal de arquivo da Black Shores**: o usuário "consulta o Tethys" para ler dossiês de Resonators, armas, Echoes, inimigos, facções, regiões e lore.

- Produto: **TETHYS** (subtítulo "Arquivo de Dados da Black Shores"). Design system: **Bloom**. Tagline: "Observar. Registrar. Lembrar."

## 2. Escopo

**Dentro:**
- Biblioteca navegável e pesquisável, offline depois da primeira sincronização.
- Seções: Resonators, Armas, Echoes e Sonata Effects, Inimigos/Chefes/Tacet Discords, Facções e organizações, Regiões, Itens e materiais, Banners e eventos (histórico), Linha do tempo da história, Glossário. Inclua cada seção que as fontes de fato cobrirem. Seção sem dados aparece como "sem dados disponíveis" e isso vai para `docs/DATA_SOURCES.md`.
- Busca global (Ctrl/Cmd+K), comparação lado a lado, grafo de relações da lore (somente relações presentes nos dados), favoritos e notas locais.
- Controle de spoiler (somente se as fontes trouxerem informação para classificar; senão, desativado e documentado).
- "Novidades da versão X" (diff entre sincronizações).
- Painel da IA ("Consultar o Tethys").

**Dentro (ampliação de 2026-12-07, decisão do usuário):** compositor de builds e equipes, calculadora de dano e pity tracker/histórico de Convene. Fórmulas e regras dessas ferramentas também seguem a regra 0.1: só valem com fonte documentada.

**Fora:** simulador de gacha, login, contas, nuvem, telemetria.

## 3. Fase 1: ambiente, boas práticas para IA, protótipo HTML e portão de aprovação (bloqueante)

A Fase 1 tem quatro partes, **nesta ordem**. Não comece a 3.3 antes de concluir e commitar a 3.1 e a 3.2.

### 3.1 Estruturação do ambiente e do repositório

**Git**
- Execute `git init -b main` na pasta do projeto, com identidade local configurada só se eu já não tiver uma global (não altere configuração global).
- **Conventional Commits** (`feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `ci`, `build`, com escopo opcional, ex.: `docs(prototype): v03 ajusta densidade da tabela`). Commits pequenos e atômicos, um por unidade lógica de trabalho, com mensagem em PT-BR ou EN de forma consistente (escolha uma e registre em `ASSUMPTIONS.md`).
- Estratégia: `main` sempre verde. Cada fase vive em uma branch `phase/N-nome` (ex.: `phase/1-prototype`). A fase só é mesclada na `main` depois do seu portão de conclusão (na Fase 1, depois da minha aprovação). Features menores dentro da fase usam `feat/…`, `fix/…`, `docs/…`.
- Marque com tags anotadas: `env-ready` ao final da 3.2 e `phase-1-approved` só depois da minha aprovação.
- Nunca use `git add -A` às cegas: confira `git status`/`git diff --staged` antes de cada commit para não incluir arquivo gerado, segredo ou dado indevido.
- Sem remote configurado por padrão. Não crie remote, não faça push e não use GitHub CLI sem eu pedir.

**Arquivos de repositório**
- `.gitignore` completo: `target/`, `dist/`, `node_modules/` (de `tools/dev/`), `.env*` (exceto `.env.example`), `*.sqlite*`, `data/cache/`, `models/*.gguf` e demais pesos, `screenshots/tmp/`, arquivos de editor/SO (`.DS_Store`, `.idea/`, etc.). **Nunca** versione modelos, banco gerado, cache de imagens nem arte oficial.
- `.gitattributes` (normalização de fim de linha para LF, marcação de binários, `linguist-generated` para o que for gerado).
- `.editorconfig` (UTF-8, LF, indentação por tipo de arquivo).
- `LICENSE`: código sob **MIT OR Apache-2.0** (registre como premissa em `ASSUMPTIONS.md`), com aviso de que dados, marcas e arte pertencem às respectivas fontes e à Kuro Games.
- `README.md` curto na raiz (o que é, como configurar o ambiente, como rodar `cargo xtask check`, link para `/docs`).
- `.github/` com: `workflows/ci.yml`, `dependabot.yml`, `pull_request_template.md` (checklist: sem dado inventado, docs atualizadas, `xtask check` verde, screenshots quando houver mudança visual) e `ISSUE_TEMPLATE/`. Crie os arquivos mesmo sem remote.
- `.env.example` (somente variáveis sem segredo) e uma regra explícita: nenhum segredo no repositório. O projeto não deve precisar de segredos.

**Toolchain e qualidade (Rust)**
- `rust-toolchain.toml` fixando o canal estável, com os componentes `rustfmt` e `clippy`. `Cargo.lock` versionado (é um app).
- Workspace com `[workspace.package]` e `[workspace.dependencies]` centralizados e `[workspace.lints]` configurado: `unsafe_code = "forbid"` (exceções documentadas), `clippy::unwrap_used` e `clippy::expect_used` como `warn` ou `deny` fora de testes, e um conjunto escolhido de lints `clippy::pedantic` justificado em comentário. `cargo clippy --all-targets -- -D warnings` precisa passar.
- `rustfmt.toml`, `deny.toml` (cargo-deny: licenças permitidas, advisories, crates banidos, fontes permitidas) e `.cargo/config.toml` com o alias `cargo xtask`.
- Política de erros (`thiserror` em bibliotecas, `anyhow` só em binários e no `xtask`), logs com `tracing`, módulos com doc `//!`, testes ao lado do código, arquivos com menos de ~400 linhas.
- **`cargo xtask` é o ponto único de entrada de tarefas**:
  - `setup`: instala os hooks (`git config core.hooksPath .githooks`) e verifica ferramentas.
  - `doctor`: confere versões de `rustc`, `cargo`, `dioxus-cli` (`dx`, na versão compatível com o crate `dioxus`), `cargo-deny`, `cargo-nextest`, `git` e Node (só para `tools/dev/`), e diz exatamente como instalar o que faltar.
  - `check`: `fmt --check`, `clippy -D warnings`, testes, `cargo deny check`, `check-no-invented-data`, verificação de links e índice em `/docs` e lint do protótipo. Tem a variante `check --fast` para o pre-commit.
  - `screenshots`: captura as telas (seção 7.6).
  - Mais tarde: `eval`, `bundle`.
- Ferramentas de desenvolvimento em Node ficam só em `tools/dev/` (`package.json` próprio, `node_modules` ignorado), exclusivamente para Playwright.

**Hooks (sem dependências externas)**
- Pasta `.githooks/` versionada: `pre-commit` (`cargo xtask check --fast`), `commit-msg` (valida Conventional Commits via `xtask`) e `pre-push` (`cargo xtask check` completo).
- **Nunca** contorne com `--no-verify`. Se um hook falhar, corrija a causa.

**CI (`.github/workflows/ci.yml`)**
- Em `push` e `pull_request`: `fmt`, `clippy`, testes, `cargo deny`, `check-no-invented-data` e build, em matriz Linux, Windows e macOS, com cache (por exemplo `Swatinem/rust-cache`). Fixe as actions por versão (idealmente por SHA) e use permissões mínimas no workflow.

**Critério de pronto da 3.1 (demonstre, não apenas declare):**
- `git log` com commits convencionais e limpos; `git status` limpo.
- Um commit com mensagem inválida é **rejeitado** pelo hook (mostre a saída do teste e depois descarte o commit de teste).
- `cargo xtask doctor` e `cargo xtask check` passam em um workspace mínimo que compila (um `tethys-app` que abre uma janela Dioxus vazia com o CSS de reset).

### 3.2 Boas práticas para trabalhar com IA no repositório

- **`AGENTS.md` na raiz** é a fonte canônica de instruções para agentes. Mantenha-o curto (até ~150 linhas) e objetivo, com: o que é o projeto em 5 linhas, mapa do repositório, comandos essenciais (`cargo xtask setup|doctor|check|screenshots`), convenções de código e de commit, **lista do que nunca fazer** (inventar dado do jogo, `--no-verify`, push, reescrever histórico, versionar modelos/dados gerados/arte oficial, avançar de fase sem aprovação, autoaprovar), definição de "pronto" e onde está cada documento. **`CLAUDE.md`** contém apenas um ponteiro para o `AGENTS.md` (ex.: `@AGENTS.md`), para que qualquer ferramenta leia as mesmas regras sem duplicação.
- **`docs/BRIEFING.md`**: salve este briefing **na íntegra** como a fonte da verdade do projeto. Quando eu alterar o escopo, atualize-o e registre a mudança em `docs/CHANGELOG.md`.
- **`docs/PROGRESS.md`**: diário de retomada, atualizado ao fim de cada sessão e de cada fase, com: fase atual, o que está pronto, o que está em andamento, decisões abertas, próximos passos e comandos para retomar. Uma sessão nova deve conseguir continuar lendo só `AGENTS.md`, `BRIEFING.md` e `PROGRESS.md`.
- **Planejar antes de codar:** para cada fase, escreva um plano curto em `.agents/plans/fase-N-nome.md` (objetivo, passos, critérios de aceite, riscos) antes de implementar, e atualize-o ao concluir.
- **Definição de pronto de qualquer tarefa:** código escrito, testes escritos e passando, `cargo xtask check` verde, docs e skills atualizadas, commit convencional feito. Nunca declare "feito" sem ter rodado o que declara. Se algo não pôde ser verificado, diga isso explicitamente.
- **Sem pendências escondidas:** nada de `TODO` solto. Pendências vão para `docs/BACKLOG.md` com contexto. Sem código morto, sem comentário que só repete o código, sem abstração especulativa.
- **Higiene de contexto:** prefira ler só o que precisa; arquivos pequenos e módulos coesos; documentação curta e atualizada em vez de longa e velha; ADR para cada decisão relevante (`docs/adr/NNNN-titulo.md`).
- **Permissões (se a ferramenta suportar):** crie uma configuração de permissões do agente (ex.: `.claude/settings.json`) que permita os comandos de desenvolvimento previstos e **negue** `git push`, `git reset --hard`, `git clean -f`, `rm -rf` fora de `target/`, e leitura de arquivos `.env`. Registre em `ASSUMPTIONS.md` o que foi configurado.
- **Estrutura `.agents/`:** `skills/` (seção 10), `plans/`, e um `README.md` explicando a convenção.
- **Instruções por pasta:** quando uma pasta tiver regras próprias (ex.: `crates/tethys-ingest/`, `prototype/`), adicione um `AGENTS.md` curto dentro dela. Não duplique o da raiz.

Ao concluir a 3.2, faça o commit, marque a tag `env-ready` e atualize `docs/PROGRESS.md`.

### 3.3 `prototype/prototipo.html`
Um único arquivo HTML autocontido (CSS e JS inline; fontes podem vir do Google Fonts apenas no protótipo) que mostra **todos os componentes do Bloom em todos os estados** e três telas compostas.

Conteúdo obrigatório:
- Tokens do design system (cores, tipografia, espaçamento, motivos) exibidos como amostras.
- Todos os componentes da seção 7.5, cada um em: padrão, hover, focus, active, disabled, loading, erro e vazio (quando aplicável).
- Três telas compostas: **Início**, **Lista de seção** e **Dossiê**, mais a **gaveta da IA** aberta e a **paleta de comandos** (Ctrl/Cmd+K) funcionando.
- Interações reais em JS simples: abas, trilho recolhível, gaveta da IA, paleta, véu de spoiler, tooltip, toast, modal, comparador, alternância de alto contraste e de redução de movimento.
- Painel "Revisão" fixo no canto (visível só no protótipo) com número da versão, data e changelog da iteração.

**Conteúdo do protótipo:** use apenas **placeholders genéricos e rotulados** (ex.: "ENTIDADE EXEMPLO", "000", "Texto de exemplo"). Nunca invente nomes, números ou lore do jogo. O vocabulário estrutural (os seis elementos, os cinco tipos de arma, custos de Echo 1/3/4, raridades) pode aparecer como rótulo de componente.

### 3.4 Etapa de refinamento infinito (portão de aprovação)
Esta etapa **só termina com minha aprovação explícita**, escrita por mim (por exemplo, "APROVADO"). Não existe critério automático de conclusão.

Ciclo (repita sem limite de iterações):
1. **Autocrítica:** avalie o protótipo contra o checklist visual (seção 7.6) e liste defeitos reais, sem se poupar.
2. **Corrija** e capture screenshots em 1280×800, 1440×900 e 1920×1080. **Olhe as imagens** de verdade.
3. Repita 1 e 2 até **você mesmo** achar que está realmente bom: nenhum defeito material restante e todo o checklist passando. Faça pelo menos três rodadas de autocrítica antes de cada apresentação.
4. **Apresente a versão** `vNN` com: o `prototipo.html`, as screenshots, o changelog da iteração, os pontos fracos que você ainda enxerga e, no máximo, três perguntas objetivas sobre decisões de gosto. Cada versão apresentada é um commit (`docs(prototype): vNN …`).
5. **Pare e espere meu feedback.** Aplique-o, suba a versão e volte ao passo 1.

Regras do portão:
- Guarde cada versão em `prototype/history/prototipo-vNN.html` e registre feedback e decisões em `docs/PROTOTYPE_REVIEW.md`.
- Silêncio, "ok" vago ou elogio parcial **não** são aprovação. Só avance com uma aprovação explícita da versão atual.
- Nunca se autoaprove, nunca marque a fase como concluída e nunca comece a Fase 2 por conta própria. Se eu não estiver presente, pare e aguarde.
- Depois da minha aprovação: mescle `phase/1-prototype` na `main`, marque a tag `phase-1-approved`, atualize `docs/PROGRESS.md` e pare, aguardando minha ordem para a Fase 2. O `prototipo.html` aprovado vira a **referência visual oficial**: o app em Rust deve reproduzi-lo fielmente.

## 4. Stack (decidida, não reabra)

- **Rust** (edição 2021 ou 2024, toolchain estável fixada em `rust-toolchain.toml`) em um **workspace Cargo** com crates:
  - `tethys-core`: modelo de dados, validação, tipos de proveniência.
  - `tethys-ingest`: adaptadores de fontes e CLI de sincronização.
  - `tethys-store`: SQLite, FTS5, embeddings, consultas.
  - `tethys-ai`: backend de LLM, RAG, ferramentas, verificação de fundamentação.
  - `tethys-app`: interface desktop.
  - `xtask`: tarefas de projeto.
- **UI: Dioxus 0.7 (desktop, renderizador webview)**, com a **biblioteca de componentes primitivos oficial do Dioxus** (modelada a partir de shadcn/ui e Radix Primitives: acessível e sem estilo), estilizada por inteiro pelo **CSS do Bloom** (CSS puro com variáveis; sem Tailwind e sem tema pronto). Confirme o nome exato do crate dos primitivos na instalação e registre no ADR `0001-stack-ui.md`. Alternativa considerada e descartada: Leptos + Thaw, por seguir o Fluent Design.
- Banco: **`rusqlite`** com SQLite embutido (`bundled`) e **FTS5**. Os embeddings ficam em uma tabela BLOB e a similaridade por cosseno é calculada em Rust, no processo (o volume é de milhares de registros), com fusão BM25 + cosseno por **Reciprocal Rank Fusion** (k=60). Não adicione extensão nativa de vetores.
- Rede e dados: `reqwest` (rustls), `tokio`, `serde`/`serde_json`, `jsonschema` ou `schemars`, `blake3`, `thiserror`, `tracing`.
- IA: seção 11.
- Testes: `cargo nextest` (ou `cargo test`), testes de snapshot e Playwright **apenas como ferramenta de desenvolvimento** (`tools/dev/`) para screenshots.
- Empacotamento: `dx bundle`. Alvos: Windows e Linux primeiro, macOS depois. Deve rodar bem em máquina com 8 GB de RAM e sem GPU dedicada.
- Segurança: webview sem navegação externa, CSP restritiva, lista de hosts permitidos para as fontes de dados, nenhum `eval` de conteúdo remoto, comandos entre UI e backend com tipos fortes.

## 5. Dados: fontes reais, sem invenção

### 5.1 Candidatas encontradas (pesquisadas, mas com endpoints NÃO verificados)
- **Arikatsu/WutheringWaves_Data** (GitHub): dados extraídos do jogo. Fonte primária candidata. Fixe por **commit hash** e por versão do jogo.
- **ProjektCode/wuwa-api** (GitHub; API REST não oficial em Fastify, documentação em wuwa.projektcode.com/docs e em `docs/API.md` do repositório): fonte secundária candidata, útil para comparar e para consumo via REST.
- **Dimbreath/WutheringData** (GitHub): outro repositório de dados do jogo, para cruzamento.
- **hakush.in / nankoa.cc**: só use se você confirmar na prática que existe API para Wuthering Waves.
- Outras fontes só entram se você confirmar licença e termos de uso.

### 5.2 Fase de descoberta (obrigatória, antes de qualquer tela de dados)
1. Para cada fonte candidata, faça requisições reais (ou baixe o repositório fixado por commit), identifique endpoints/arquivos, formato, campos, idiomas, versão do jogo coberta, limites de uso e licença.
2. Salve **amostras pequenas** em `data/raw-samples/<fonte>/` e documente tudo em `docs/DATA_SOURCES.md`: URL, data de acesso, commit/versão, estrutura, campos úteis, lacunas, licença/termos.
3. Mapeie, campo por campo, o que cada fonte entrega para cada entidade (Resonator, Weapon, Echo, Sonata, Enemy, Faction, Region, Item, Banner, Lore). Registre as lacunas em `docs/DATA_MODEL.md`.
4. Confirme a **versão mais recente do jogo** em fontes oficiais ou de notícias. A mais recente que a pesquisa confirmou foi a **3.7 (30/09/2026)**. Verifique se já existe versão posterior e se as fontes já a cobrem. A versão exibida no app é a dos dados das fontes.

### 5.3 Pipeline de ingestão (`tethys-ingest`)
- **Adaptadores** com uma trait comum, um por fonte, todos validados contra schema. Respeite robots.txt e termos de cada fonte, use rate limit, cache local, ETag/If-None-Match quando existir e backoff em erro.
- Normalização para o modelo interno, gravação em SQLite, índice FTS5 e embeddings.
- **Proveniência por campo**: tabela `provenance(entity_id, field, source, url, ref_commit_or_version, fetched_at, content_hash)`. A UI mostra a fonte na aba "Fontes" do dossiê.
- **Conflitos entre fontes**: registre em `conflicts` e mostre os dois valores com suas fontes. Nunca escolha em silêncio.
- **Dado ausente = `None`.** Nunca preencha com valor plausível, nunca traduza nem reescreva lore na ingestão. Mostre o texto como veio da fonte, no idioma disponível.
- Fonte fora do ar: use o cache e mostre "Dados em cache, verificados em DD/MM/AAAA".
- Primeira execução: o app abre vazio e guia o usuário até "Sincronizar dados". Não existe seed escrito à mão. Fixtures de teste vêm só de **snapshots reais** em `tests/fixtures/`, com a origem documentada.
- Imagens: use somente URLs/CDN fornecidas pelas fontes, com cache local na máquina do usuário e crédito. Nunca inclua arte oficial no instalador nem no repositório. Sem imagem, mostre o placeholder (silhueta + código do registro).
- `cargo xtask check-no-invented-data` (já incluído no `check`) falha o build se encontrar dado de jogo fora de fixtures e do banco gerado (ex.: nomes de entidades em constantes no código) ou campo sem proveniência.
- Créditos em Sobre: cada fonte usada, autor, licença e link. Peça "agradecimento" onde os repositórios pedirem.

## 6. Modelo de dados (resumo)

Cada registro tem: `id` estável, `type`, nomes por idioma disponível, `summary` (só se a fonte tiver), campos tipados, `tags`, `region`, `faction`, `sinceVersion` (somente se derivável das fontes), `sources[]` e `lastVerified`. Vocabulário a respeitar: elementos (Glacio, Fusion, Electro, Aero, Spectro, Havoc), tipos de arma (Broadblade, Sword, Pistols, Gauntlets, Rectifier), Echoes com custo 1/3/4, Sonata Effects, Forte, Resonance Chain, Convene, Tacet Discord. O que as fontes não trouxerem não existe no app.

## 7. Design system "Bloom" (Shorekeeper Edition)

> **Substituída em 2026-12-07** pelo Bloom 7 "Céu Subterrâneo" — ver `docs/DESIGN_DIRECTION.md` e `assets/bloom.css`. O texto abaixo fica só como histórico.

### 7.1 Direção de arte
Arquivo clínico, silencioso e luxuoso de uma organização de pesquisa em ilha remota, sob a liderança e estética de **The Shorekeeper**. Abandonam-se pretos neutros e cinzas de template; o visual abraça as **superfícies cósmicas abissais e índigo-ardósia** do mar de Tethys, com a **lore em tipografia editorial quente** (Cormorant Garamond em tom pergaminho/seda lunar, criando o contraste de um dossiê confidencial impresso projetado sob um console estelar). A sensação é de alta costura digital (*Awwwards editorial*): muito respiro, hierarquia forte e humana, sem caixas repetitivas de dashboard SaaS, sem decorações artificiais. Tema **escuro apenas**, mais modo de alto contraste e redução de movimento.

### 7.2 Tokens (`bloom.css`, e depois `assets/bloom.css` no app)
Superfícies (elevação por luminosidade cósmica, não por sombras no chrome):
- `--bg-abyss: #070A13` (abismo infinito e fundo do Kanvas)
- `--bg-deep: #0B0F19` (noite cósmica de Tethys, fundo principal)
- `--bg-panel: #101626` (painéis e superfícies de leitura em índigo-ardósia)
- `--bg-raised: #162035` (elevação funcional, hover de registros e nós de grafo)
- `--bg-overlay: #1D2A45` (menus suspensos, modais, tooltips e gaveta da IA)

Linhas: `--line: #1D2A44` / `--line-strong: #2A3C5F` / `--line-focus: #3E5685`

Texto: `--text: #F0F5FA` (branco perolado/seda lunar) / `--text-dim: #9EADC4` (ardósia celeste) / `--text-faint: #5B6C8A` (metadados e códigos técnicos) / `--ink-bone: #E8EEF5` (pergaminho estelar para crônicas e lore)

Acentos com regras semânticas estritas:
- `--accent-tethys: #58C8F5`: ciano bioluminescente da borboleta espectral da Shorekeeper (ação, foco tátil, links internos, status ativo e telemetria viva; derivados: fill 12%, borda 35%, glow `rgba(88,200,245,.22)`).
- `--accent-stellar: #EBC778`: ouro estelar das insígnias e joias da Shorekeeper (raridade 5★ e nós mestres de ressonância).
- `--accent-lament: #E04B65`: alerta, perigo, Fractsidus, Tacet Discord, spoiler (derivados análogos).
- Nunca use acento Tethys e Lament no mesmo componente, exceto em comparações analíticas.

Camada de dados (só para visualização de dados, nunca para a UI): `--el-glacio #7FD0F2`, `--el-fusion #F0784A`, `--el-electro #B286F2`, `--el-aero #5EE0B0`, `--el-spectro #F2DC72`, `--el-havoc #D4467E`; raridade 5★ `#EBC778`, 4★ `#A58BE8`. Valide contraste AA contra `--bg-panel`.

Forma e espaço: escala de 4 px; grid de 12 colunas, largura máxima 1440 px; trilho lateral de 72 px (recolhido) / 248 px (expandido); gaveta da IA de 420 px. Raio 0 em painéis e `2px` só em inputs e chips. Bordas de 1 px. Sombras só em overlays.

Tipografia (self-hosted no app, `font-display: swap`):
- **Cormorant Garamond**: títulos de dossiê e lore (hero 72/0.95, h1 48, h2 32; lore 19/1.75, peso 500, cor `--ink-bone`).
- **Manrope**: UI (corpo 15/1.65, h3 22 semibold), com escrita humanizada em sentence case (sem ALL CAPS desnecessário).
- **JetBrains Mono**: dados estritamente técnicos, códigos de registro e números tabulares (11 px em caixa alta com tracking `0.14em`).

### 7.3 Motivos de assinatura
- **Kanvas Dot Grid & Spotlight**: matriz ortogonal de pontos regulares (24px) sobre o abismo, com iluminação radial suave (*spotlight*) onde o foco ou cursor ativo ilumina a matriz de dados, recriando o efeito de exploração astronômica e espectral.
- **Cantos em colchete**: marcas discretas em L nos 4 cantos de cartões principais; no hover crescem de 8 para 14 px com easing de maré.
- **Anéis de sonar**: círculos concêntricos finos pulsantes na busca e no retrato mestre do dossiê.
- **Código de registro fantasma** em cada entidade (ex.: `ARQ-RES-0050`), em mono grande a 6% de opacidade como watermark estrutural.
- **Arestas de ressonância com partículas em fluxo**: conexões curvas bezier dinâmicas no Kanvas.
- **Véu de spoiler**: área desfocada com aviso confidencial em `--accent-lament` e revelação consentida.
- **Barras de dados**: réguas milimétricas finas (2 px) com marcadores e valores tabulares.

### 7.4 Movimento e Restrição
"Gastar a audácia em um só lugar": o Kanvas de constelações com a iluminação focal dos pontos é a experiência marcante. O restante da interface é quieto, disciplinado e sem animações dispersas. Easing de maré `cubic-bezier(.22,.61,.36,1)`; durações 200/400 ms. Respeite sempre `prefers-reduced-motion`.

### 7.5 Componentes mínimos
Shell (trilho recolhível, barra superior com breadcrumb, gaveta da IA), Kanvas de nós e arestas, Card de dossiê, Cabeçalho de dossiê, Tabs, Tabela de dados, Chip/Tag, Badge de elemento e de raridade, Paleta de comandos (Ctrl+K), Comparador, Véu de spoiler, Toast, Modal, Tooltip, Skeleton com sonar, Estado vazio, Estado de erro, Indicador de fonte/versão, Botões (primário, secundário, fantasma, ícone), Inputs, Select, Switch, Slider, Barra de progresso de sincronização.

### 7.6 Checklist visual (critério de perfeição frontend-design)
Alinhamento na grade de 4 px; hierarquia tipográfica evidente com um foco claro por tela; ausência de vícios de template (sem caixas empilhadas genéricas, sem numerações artificiais 01// 02// onde não há sequência, sem ALL CAPS decorativo, sem setas repetitivas em botões); contraste AA rigoroso; foco sempre visível com anel ciano; navegação 100% por teclado; linhas de texto de leitura confortáveis (< 75 caracteres); espaçamento generoso e intencional.

### 7.7 Do protótipo para o Rust
Depois da aprovação explícita, o CSS do `prototipo.html` aprovado vira `assets/bloom.css` sem alterações e cada componente é implementado em Dioxus (RSX) com as mesmas classes.

## 8. Telas

1. **Início:** busca limpa com foco suave, indicador de proveniência dos dados, atalhos de seções integrados e dossiês recentes em rolo de arquivo.
2. **Lista de seção:** filtros taxonômicos (elementos reais e raridade), ordenação, alternância grade/tabela.
3. **Dossiê:** cabeçalho de classificação com watermark fantasma, abas (Visão geral, Habilidades, Materiais, Lore editorial em Cormorant Garamond, Relações, Fontes), botão "Consultar o Tethys sobre isto".
4. **Comparar:** matriz comparativa lado a lado de 2 a 3 entidades com barras de dados e papéis táticos.
5. **Kanvas Interativo:** grafo estelar de relações com Dot Matrix Grid (Imagem 1), nós da Shorekeeper e aliados, arestas bezier luminescentes e inspetor lateral.
6. **Lore e linha do tempo:** só com dados reais.
7. **Novidades:** diff entre sincronizações.
8. **Sincronização de dados:** fontes, versão, progresso, conflitos, cache.
9. **Configurações:** idioma, modelo de IA, pasta de cache, alto contraste, redução de movimento.
10. **Sobre/Legal:** aviso de projeto de fã, créditos e licenças das fontes.

## 9. Documentação em `/docs` (PT-BR, mantida junto com o código)

`README.md` (índice), `BRIEFING.md`, `PROGRESS.md`, `BACKLOG.md`, `ARCHITECTURE.md`, `DATA_SOURCES.md`, `DATA_MODEL.md`, `DESIGN_SYSTEM.md`, `AI.md`, `SECURITY.md`, `LEGAL.md`, `ASSUMPTIONS.md`, `PROTOTYPE_REVIEW.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, pasta `adr/` (uma decisão por arquivo) e `screenshots/`. Toda decisão relevante vira ADR. Toda fonte nova atualiza `DATA_SOURCES.md` no mesmo commit. O `cargo xtask check` verifica links quebrados e se todo documento está no índice.

## 10. Skills em `.agents/skills/`

Cada skill é uma pasta com `SKILL.md` (frontmatter `name` e `description`, depois passos objetivos), mais `references/` e `scripts/` quando fizer sentido. Use-as e mantenha-as atualizadas. O `AGENTS.md` da raiz lista todas.

- `repo-workflow`: git, branches, Conventional Commits, hooks, definição de pronto, `cargo xtask`, o que nunca fazer, como retomar uma sessão (`PROGRESS.md`).
- `prototype-refinement`: o ciclo de refinamento infinito e o portão de aprovação da seção 3.4, incluindo o que nunca fazer (autoaprovar, avançar de fase).
- `wuwa-data-sources`: como descobrir, validar e documentar fontes; como escrever um adaptador; proveniência; conflitos e dados ausentes.
- `data-integrity-guard`: a regra "zero dado inventado", o checklist de revisão e o uso do `check-no-invented-data`.
- `bloom-design-system`: tokens, tipografia, motivos de assinatura, movimento e como criar um componente novo (no HTML e no Dioxus).
- `visual-qa`: como gerar screenshots nas três resoluções, comparar com o protótipo aprovado e aplicar o checklist visual.
- `rust-dioxus-architecture`: organização do workspace, estado e sinais no Dioxus, comandos tipados entre UI e backend, SQLite, segurança da webview, política de erros e lints.
- `local-ai-rag`: backend de LLM, RAG, ferramentas, verificação de fundamentação, avaliação e metas de desempenho.
- `docs-maintainer`: como manter `/docs`, escrever ADRs e atualizar o changelog.

## 11. IA local ("Consultar o Tethys")

**Princípio central:** os fatos vêm do banco, nunca dos pesos do modelo. O jogo muda a cada ~40 dias, e o modelo não é fonte de verdade.

- **Backend de LLM atrás de uma trait** (`LlmBackend`) com duas implementações: (a) **inferência local em Rust**, com GGUF; (b) **endpoint compatível com OpenAI** (Ollama/LM Studio) por URL, via `reqwest`.
- **Spike obrigatório antes de decidir (a):** compare as opções em Rust (Candle, mistral.rs e bindings do llama.cpp) quanto a suporte ao Qwen3 em GGUF, tokens/s em CPU e uso de RAM, e registre a decisão em ADR. Se nenhuma atender às metas, use (b) como padrão e documente o motivo.
- **Modelo padrão:** Qwen3-1.7B Instruct quantizado (Q4_K_M, ~1,1 GB). Selecionáveis nas Configurações: Qwen3-0.6B (máquinas fracas) e Qwen3-4B (máquinas melhores). Download opcional com verificação de hash. Confirme disponibilidade e licença dos arquivos antes de apontar para eles. Os arquivos de modelo nunca entram no git.
- **Embeddings:** modelo pequeno e multilíngue em Rust (por exemplo via `fastembed` ou Candle). Confirme disponibilidade e licença do modelo.
- **RAG híbrido:** FTS5 + cosseno em Rust + RRF. Recupere os top-k dossiês, monte o contexto com limite de tokens e responda só com base nele.
- **Ferramentas:** `search_library(query, type?)`, `get_entity(id)`, `compare(ids)`, `whats_new(version)`, todas lendo do SQLite.
- **Citações obrigatórias:** toda resposta lista os dossiês usados (links internos) e a versão dos dados.
- **Verificação de fundamentação:** depois de gerar, valide que cada número, nome e termo do jogo citado aparece nos registros recuperados. Se não aparecer, remova ou sinalize o trecho e responda "não encontrei isso nos dados".
- **"Não sei" é resposta válida.** Sem recuperação relevante, a IA diz isso e sugere buscas. Nunca inventa.
- **Persona:** "Arquivista do Tethys", tom sóbrio, claro e conciso. Não imita personagens do jogo.
- **Privacidade:** tudo roda local, sem enviar perguntas para fora (exceto o endpoint local que o próprio usuário configurar).
- **Treinamento:** fase 1 (obrigatória) é RAG + prompt de sistema + ferramentas, sem fine-tune. Fase 2 (opcional) é um QLoRA pequeno **somente para tom, formato, citações e uso de ferramentas**, treinado com Q&A gerado a partir do próprio banco e validado contra os registros. Documente dataset, receita e exportação para GGUF.
- **Avaliação (`cargo xtask eval`):** ~100 perguntas de teste em PT-BR e EN construídas a partir dos dados sincronizados (não escritas à mão), cada uma com as entidades esperadas. Meça acerto de recuperação, fidelidade (a resposta contradiz o dado?), taxa de "não sei" correto e latência. Rode em CI.
- **Metas:** primeira resposta em menos de 6 s em CPU de notebook comum com o modelo padrão; RAM do app + modelo abaixo de ~2,5 GB; streaming de tokens com botão de parar.

## 12. Estrutura do repositório

`AGENTS.md`, `CLAUDE.md`, `README.md`, `LICENSE`, `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`, `.cargo/`, `.editorconfig`, `.gitattributes`, `.gitignore`, `.env.example`, `.githooks/`, `.github/`, `.agents/` (`skills/`, `plans/`, `README.md`), `docs/`, `prototype/` (`prototipo.html` e `history/`), `crates/` (`tethys-core`, `tethys-ingest`, `tethys-store`, `tethys-ai`, `tethys-app`), `xtask/`, `assets/` (`bloom.css`, fontes, ícones), `tools/dev/` (Playwright), `tests/fixtures/` (somente snapshots reais), `data/raw-samples/`.

## 13. Forma de trabalho e entrega

Trabalhe em fases e só avance quando a anterior estiver funcionando, rodando e testando de verdade:

1. **Ambiente + boas práticas para IA + `prototipo.html` + portão de aprovação** (seção 3). Ordem: 3.1, 3.2 (tag `env-ready`), 3.3, 3.4. **Bloqueante: só termina com minha aprovação explícita.**
2. **Descoberta de dados:** chamar as fontes, salvar amostras, preencher `DATA_SOURCES.md` e `DATA_MODEL.md`.
3. **Ingestão:** adaptadores, proveniência, SQLite + FTS5, `check-no-invented-data` e tela de sincronização.
4. **Bloom em Rust:** `assets/bloom.css` a partir do protótipo aprovado, componentes Dioxus, rota `/design` e comparação visual com o protótipo.
5. **Telas** (Início, Lista, Dossiê, Comparar, Novidades, Configurações), com i18n PT-BR/EN, usando só dados reais sincronizados.
6. **IA:** spike e ADR, backend, RAG híbrido, ferramentas, citações, verificação de fundamentação, streaming e avaliação.
7. **Lore/linha do tempo** (se houver dados), polimento, acessibilidade, empacotamento com `dx bundle` e README.

Em cada fase: escreva o plano em `.agents/plans/`, liste os arquivos criados, como rodar, como testar e o que ficou pendente, atualize `/docs`, `PROGRESS.md` e as skills, e commite em unidades pequenas. Escreva testes para adaptadores, validação, proveniência, busca e avaliação da IA. Prefira soluções diretas, sem abstração desnecessária. Ao final, entregue um resumo curto do que está pronto, das premissas e dos próximos passos.

Comece agora pela Fase 1, parte 3.1: `git init -b main` e a estruturação do ambiente.