# Convene e pity: plano para aprovação

Tela que importa o histórico de convocações da conta e mostra o pity de cada banner. Ela substitui o item "Convene e pity · em breve" da barra lateral (`Section::Convene`).

**Base:** a implementação que já funciona no **Sonalith** (`D:\projetos\Sonalith`, Go + React):
- `internal/sources/convene/{client,pools}.go`;
- `internal/usecase/convene_history.go`;
- `internal/repository/convene_history_sqlite.go`;
- `frontend/src/ConvenePage.tsx`.

O TETHYS **porta essa lógica para Rust** e corrige os pontos fracos listados em §5. A referência original da leitura do log é o `import.ps1` do wuwatracker (GPL-3.0), que recebe o crédito; o código não é copiado.

Status: **aguardando aprovação**. Nada implementado.

---

## 1. Como os dados chegam (igual ao Sonalith)

### 1.1 Achar a URL do histórico
1. **Logs candidatos.** Para cada unidade C–Z, o TETHYS monta as pastas comuns:
   - `Wuthering Waves`, `Wuthering Waves Game` e `Games\…`;
   - Steam (`SteamLibrary`, `Program Files (x86)\Steam`…), Epic (`Epic Games\WutheringWaves*`) e `XboxGames\Wuthering Waves\Content`.

   Em cada pasta, procura:
   - `Client\Saved\Logs\Client.log`;
   - `Client\Binaries\Win64\ThirdParty\KrPcSdk_Global\KRSDKRes\KRSDKWebView\debug.log`;
   - e as mesmas com `Wuthering Waves Game\` na frente.

   **A mais (do wuwatracker):** antes desses chutes, lê a pasta do jogo no registro (`Uninstall` → `InstallPath`, `MuiCache` e regras do firewall com `client-win64-shipping`). Assim instalações em pastas fora do padrão também são achadas.
2. **Ordem:** o log modificado mais recentemente primeiro.
3. **Leitura:** só os **últimos 16 MB** do arquivo, com compartilhamento ReadWrite+Delete, porque o jogo pode estar aberto.
4. **Client.log:** cada byte é decodificado com XOR (bit 0 = 1 → `^ 0xA5`, senão `^ 0xEF`). Se a URL não aparecer, tenta o texto cru. O `debug.log` não usa XOR.
5. **URL:** a **última** ocorrência de `https://aki-gm-resources(-oversea)?.aki-game.(net|com)/aki/gacha/index.html#/record…`.
6. **Alternativas:**
   - **Escolher arquivo de log** (seletor de arquivo);
   - **Colar URL**.

   A URL colada só é aceita com `https` e host `aki-gm-resources(-oversea).aki-game.(net|com)`, para nunca mandar o token a outro lugar.

O TETHYS não muda permissões, não pede administrador e não mexe na área de transferência (o script do wuwatracker faz as três coisas).

### 1.2 Parâmetros e servidor
- Os parâmetros vêm do fragmento depois de `#/record?`: `player_id`, `svr_id`, `resources_id`, `record_id` e `lang` (padrão `pt`). Faltar qualquer um dos quatro primeiros é erro.
- Há limites de tamanho: 64, 64, 128, 1024 e 16 caracteres, nessa ordem.
- O host `.net` é o global, que usa `https://gmserver-api.aki-game2.net/gacha/record/query`. O host `.com` é o CN, com o mesmo caminho em `aki-game2.com`.

### 1.3 Lista oficial de banners
- `GET {host}/aki/gacha/locales/{lang}.json` → `selectList` (chave → nome no idioma).
- Tipos conhecidos (com o fallback se a lista falhar):

  | Tipo | Banner | Pity máximo |
  |---|---|---|
  | 1 | Ressonante em destaque | 80 |
  | 2 | Arma em destaque | 80 |
  | 3 | Permanente de Ressonantes | 80 |
  | 4 | Permanente de Armas | 80 |
  | 5 | Novato | **50** |
  | 6 | Seleção de Novato | 80 |
  | 8–9 | Nova Viagem: Ressonante / Arma | 80 |
  | 10–11 | Colaboração: Ressonante / Arma | 80 |
  | 12–13 | Reverberação: Ressonante / Arma | 80 |

- Chave desconhecida vira tipo dinâmico (14 em diante, pity 80): banners novos aparecem sem atualizar o app.

### 1.4 Buscar os registros
- Um `POST` por banner, no máximo 4 ao mesmo tempo, com o corpo `{ playerId, serverId, cardPoolId: resources_id, cardPoolType, languageCode, recordId }`.
- Resposta: `{ code, message, data: [{ resourceId (texto ou número), resourceType, name, qualityLevel, count, time }] }`, da mais nova para a mais antiga.
  - `code ≠ 0` → mostra `message`, ou "o token do histórico pode ter expirado".
  - Resposta acima de 16 MB é recusada.
  - Itens fora de 3–5★ ou sem nome são descartados.
- O tipo do item (`resourceType`) é normalizado em `character` ou `weapon` pelo texto em PT ou EN.
- **Sem duplicar:** cada registro ganha uma impressão digital, `sha256(player, banner, resourceId, ★, tipo, nome, hora, nº da ocorrência igual dentro da resposta)`. O banco tem `UNIQUE(fingerprint)` e grava com `INSERT OR IGNORE`.
  - Importar de novo traz só o que é novo.
  - Os 10 de um multi no mesmo segundo não se fundem, porque o nº da ocorrência os separa.
- **Histórico que acumula:** a API só devolve o período recente. O que já foi importado fica no `tethys.db` para sempre.

## 2. Banco (`tethys.db`, migração nova)

```sql
convene_profile (id INTEGER PK, player_id TEXT UNIQUE, server_id, region, language_code, last_imported_at)
convene_pool    (profile_id, pool_type, locale_key, name, short_name, kind, hard_pity, sort_order,
                 PRIMARY KEY(profile_id, pool_type))
convene_pull    (id INTEGER PK, profile_id, pool_type, resource_id INTEGER, resource_type, name, rarity,
                 quantity, obtained_at TEXT, source_index, fingerprint TEXT UNIQUE)
-- índices: (profile_id, pool_type, obtained_at DESC, source_index), (profile_id, rarity, obtained_at DESC)
```

- **A URL não é guardada.** O `record_id` é um token, e só existe durante a importação, como no Sonalith.
- A migração é combinada com a sessão que mexe no esquema do banco (`PRAGMA user_version`).
- Código:
  - `tethys-sync/src/convene.rs` (novo): log, XOR, URL, banners, fetch e impressão digital;
  - `db.rs`: as tabelas;
  - `tethys-app/src/convene_ctl.rs`: thread e progresso, como o `sync_ctl.rs`.

## 3. Regras de pity (calculadas, nunca guardadas)

Por banner, em ordem cronológica (empate de hora: `source_index` decrescente, ou seja, a ordem do jogo):
- **Pity 5★**: tiros desde a última 5★. **Pity 4★**: tiros desde a última 4★ ou 5★.
- **Média por 5★**: só os intervalos entre duas 5★. A primeira 5★ do histórico tem pity desconhecido, porque o histórico começa no meio.
- **Parcial**: um banner com tiros e nenhuma 5★ mostra o pity como "≥ N", com uma explicação.
- **50/50 (tipo 1)**: se a última 5★ é **padrão**, a próxima é **garantida**; senão, é 50/50.
  - "Padrão" é uma lista de **ids** em `convene.rs` (Calcharo, Encore, Jianxin, Lingyang, Verina), não de nomes.
  - **[confirmar]** Se a lista padrão mudou com as versões. A lista é revisada no primeiro import real, e o que não estiver confirmado não entra.
- **Taxa de 50/50 vencidos**: entre as 5★ do tipo 1 que **não** vieram garantidas, quantas eram de destaque.

## 4. A tela (egui, `View::Convene`)

O layout segue o do Sonalith, no visual do TETHYS (Bloom 8, `DESIGN_QUALITY.md`, sem filete no topo, PT-BR neutro).

### 4.0 Design criativo: "Sala de controle da maré"

**Ideia em uma frase:** o histórico de convocações é lido como os instrumentos da Black Shores. O pity é uma **barra de controle de reator que enche**, e cada tiro é um **traço de frequência**, no mesmo espírito do Céu, onde os dados são pontos de luz calmos.

O conceito sai da própria direção visual (`DESIGN_DIRECTION.md` §2 e §5), que já previa: "Convene → Rod (pity 0–80)" e "a onda/frequência é o motivo secundário". Nada foi inventado fora do sistema.

| Peça | Forma | Por quê |
|---|---|---|
| **Barra de pity 5★** | Barra vertical alta, com marca a cada 10, que **enche em branco** até o pity atual. A faixa de pity suave fica no topo, em dourado a 12% **[só se confirmada]**. Número grande em mono ao lado ("47 / de 80"). | Componente "Rod" do design system. Lê-se como um nível de reator, e não como mais uma barra de progresso. |
| **Barra de pity 4★** | Barra estreita com **10 segmentos**, acesos em violeta (cor da 4★). | A garantia de 4★ é discreta (10 passos), e os segmentos mostram isso. |
| **Espectro do banner** | Gráfico largo:<br>• um **traço por tiro** (cinza para 3★, violeta médio para 4★, dourado alto para 5★, com o nome em cima);<br>• uma **linha branca de pity** que sobe e zera a cada 5★, como um dente de serra;<br>• a faixa do pity suave aparece ao fundo. | É a peça que ninguém tem: o histórico inteiro de um banner numa leitura só. Os azares aparecem como dentes altos. É dado puro, sem enfeite. |
| **Seletor de banners** | Lista à esquerda, com o nome curto, o pity atual em mono e uma **miniatura do espectro** (sparkline de 1 px) por banner. | Dá para comparar os banners sem abrir cada um. |
| **Marcos de 5★** | Cards com a **arte do Resonator ou da arma** (pela biblioteca), o número de tiros grande em mono, a barra de custo na escala 0–80 e o chip "destaque" ou "perdeu o 50/50" (este em Lament). | O momento de comemorar; a arte do jogo é a protagonista (`DESIGN_QUALITY` §2). |
| **Faixa de leituras** | Cinco leituras: tiros, 5★ (dourado), 4★ (violeta), Astrite equivalente e 50/50 vencidos. | É o componente "Leitura" do design system. |
| **Registro** | Tabela densa com um ponto de raridade, hora em mono e o multi de 10 agrupado por um separador. | Lista densa = linhas, não cards. |

**Cor:**
- Tudo neutro (zinc), como o resto do app.
- Só três cores, e só sobre o dado: 5★ `#E8C26A`, 4★ `#B59CEB` e Lament `#E86A6A` para "perdeu o 50/50".
- "Garantido" é um chip com contorno dourado, sem fundo.

**Movimento** (`motion.rs`, com "Reduzir movimento" = só troca de opacidade):
- Ao abrir um banner, a barra de pity **enche de baixo para cima** em `TRAVEL` (420 ms), e o espectro se desenha da esquerda para a direita.
- Ao importar, cada traço novo **acende** no fim do espectro. Uma 5★ nova faz um único pulso dourado no marco, sem confete.
- A barra de 4★ acende segmento por segmento (40 ms cada).

**Estado vazio:**
- A marca Black Bloom (o único lugar dela, como manda a direção) sobre um espectro apagado: traços cinzas finos, sem dado, que só indicam onde o histórico vai aparecer.
- Abaixo, os três passos e o botão **Importar do jogo**.
- O progresso da importação aparece como banners acendendo um a um na lista da esquerda.

**Interação:**
- Hover no espectro mostra uma linha vertical e um tooltip rico: tiro nº, item, ★, pity no momento e data.
- Clique num traço de 5★ rola o registro até ele.
- Clique num marco abre a ficha.
- Teclado: ↑ ↓ trocam de banner, `/` busca no registro e Esc limpa os filtros.

### 4.1 Sem histórico
- Cartão "Preserve seu histórico de Convene" com os três passos: abrir o jogo → **Convocar → Histórico** → **Importar do jogo**.
- O botão principal é **Importar do jogo**. As outras opções são "Escolher arquivo de log…" e "Colar URL".
- Um selo de privacidade diz: "fica só neste computador; o token não é guardado".
- Progresso na linguagem do sync: "Procurando o log…" → "Lendo Client.log…" → "Banner 3 de 12 · 214 registros".
- Erros sempre dizem o que fazer:
  - "Achei os logs, mas sem URL: abra o Histórico no jogo e tente de novo";
  - "O token expirou";
  - "Não foi possível ler o log: escolha o arquivo ou cole a URL".

### 4.2 Com histórico
- **Cabeçalho:** "Histórico de Convene", conta mascarada (`7••••12`), servidor e "importado há 2 h". Botões: ⟳ **Atualizar** e ⋯ (Escolher log, Colar URL, Apagar histórico com confirmação).
- **Faixa de resumo:** total de tiros, 5★, 4★, Astrite equivalente (×160) e taxa de 50/50.
- **Seletor de banner:** lista vertical à esquerda, com nome curto, total e o pity atual em miniatura. Banners vazios ficam ocultos, e as setas ↑ ↓ trocam de banner.
- **Inspetor do banner:**
  - pity 5★ **N / pity máximo**, numa barra com a zona de pity suave **[confirmar o início]**;
  - pity 4★ **N / 10**;
  - chip **Garantido** ou **50/50** (tipo 1);
  - média por 5★;
  - distribuição 5★/4★/3★.
- **Marcos de 5★:** linha do tempo horizontal.
  - Um retrato por 5★ vem da biblioteca, pelo id, e não da resposta.
  - A barra mostra os tiros que cada uma custou, na mesma escala para todas.
  - Etiqueta "perdeu o 50/50" quando for o caso.
  - Clique abre a ficha do Resonator ou da arma.
- **Registro (ledger):** tabela **virtualizada**, que só desenha as linhas visíveis, no lugar da paginação de 40 do Sonalith.
  - Colunas: hora, item (ícone + nome), tipo, ★ e pity no momento.
  - Filtros: ★, tipo (Ressonante/Arma), período e busca com `/`.
  - Os multis ficam agrupados pela hora, com um separador sutil.
- **Teclado:** `/` busca, ↑ ↓ trocam de banner e Esc limpa os filtros.

### 4.3 Ligações (fase 4)
- Na ficha do Resonator ou da arma: "Veio no tiro 63 · 12/03/2025" (posse = aparece no histórico; o TETHYS não lê inventário).
- Camada **Coleção** no Céu, que acende o que você tem.
- O item da barra lateral perde o "em breve" e mostra o pity do banner de destaque.

## 5. O que muda em relação ao Sonalith

| Sonalith | TETHYS |
|---|---|
| 50/50 por lista de **nomes em inglês** | lista de **ids** (funciona em PT e qualquer idioma) |
| Pasta do jogo só por caminhos fixos | Registro (Uninstall, MuiCache, firewall) **antes** dos caminhos fixos |
| Ledger paginado (40 por página) | Tabela virtualizada, rolagem contínua |
| Ícone do item pelo nome | Ícone e nome da **biblioteca, pelo id** (`lib.resonator`, `lib.weapon`) |
| Pity sem "parcial" no número | "≥ N" quando o histórico começa no meio |
| — | `tethys-cli convene --url <URL>` / `--log <arquivo>` para testar sem interface |

## 6. Fases

| Fase | Entrega | Pronto quando |
|---|---|---|
| 1 · Dados | `convene.rs`, tabelas, `convene_ctl.rs`, CLI | importa a sua conta pela CLI; testes de XOR, parse e validação de URL, impressão digital (reimportar = 0 novos) e pity com fixture |
| 2 · Tela | 4.1 e 4.2 sem os marcos | importa pela UI; o pity bate com o jogo em todos os banners |
| 3 · Marcos e 50/50 | linha das 5★, garantia, taxa | o 50/50 confere com a sua conta |
| 4 · Ligações | ficha, camada Coleção, barra lateral | — |

## 7. Decisões (aprovadas em 2026-12-09)
1. **Várias contas: sim.** Os dados são guardados por `player_id`, e o seletor de conta só aparece quando houver mais de uma.
2. **Começar pela fase 1** (dados + CLI), testada com a conta real antes da tela.
3. **Não migrar do Sonalith.** O histórico fica no `tethys.db` da pasta de dados do TETHYS, a mesma da biblioteca:
   - ao lado do executável, no portátil e no instalado;
   - `data/app`, no projeto em desenvolvimento (`npm run dev`).

## 8. A confirmar no primeiro import real
- A lista de 5★ padrão (ids) e se ela mudou com as versões.
- O início do pity suave, que só será mostrado se confirmado.
- Se `resourceId` bate com os ids da Encore em todas as armas (3★ incluídas).
