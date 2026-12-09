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

### 4.0 Design criativo: "Galáxia de convocações"

A primeira versão ("sala de controle", painéis e barras) foi **recusada** por ficar abaixo do Céu. Esta é a direção atual.

**Ideia em uma frase:** a conta inteira é uma **galáxia espiral** em tela cheia, como o Céu:
- cada banner é um **braço**;
- cada tiro é uma **estrela**, do centro (primeiro tiro) para fora (hoje);
- cada 5★ é uma **estrela grande** com o nome;
- dá para **reviver** o histórico desde o primeiro tiro.

| Peça | Como é | Interação |
|---|---|---|
| **Galáxia** (canvas cheio) | Braços em espiral, um por tipo de banner, com cor só no traçado fraco do braço. 3★ = poeira cinza de 1 px, 4★ = ponto violeta, 5★ = estrela branco-dourada com halo, anel, nome e "N tiros". Gira devagar como o Céu (a mesma linguagem de órbita), com um núcleo dourado fraco no centro. | Roda = zoom, arrastar = mover. Hover mostra um tooltip rico (★, item, banner, tiro nº, pity no momento, data). Clique numa 5★ abre a ficha. |
| **Rastro atual** | No braço do destaque, o trecho desde a última 5★ é uma **linha branca acesa** até a ponta. A ponta tem um **anel tracejado pulsando**: "a próxima estrela nasce aqui". | Hover na ponta: "47 tiros · garantido". |
| **Próxima 5★** (vidro, canto direito) | Anel de pity 0–80 que enche em branco, com a faixa suave em dourado fraco **[só se confirmada]**. Dentro dele, um anel de 10 segmentos violeta para a 4★, o número grande em mono, o chip **Garantido** / **50/50** e "33 tiros até o máximo · 5.280 Astrite". | Troca com o braço em foco. |
| **Braços** (vidro, canto esquerdo) | Conta mascarada, total de tiros e um chip por braço (cor + nome). | Clique liga e desliga o braço, como as camadas do Céu. |
| **Reviver** (linha do tempo embaixo) | Botão ▶ e uma régua de datas. | ▶ refaz a galáxia na ordem real dos tiros: as estrelas acendem, e cada 5★ faz um pulso e mostra a arte. Arrastar a régua volta no tempo ("como estava em mar/2025"). |
| **Salão das 5★** (faixa de baixo) | Cards com a **arte de corpo** do Resonator ou da arma (biblioteca, pelo id), nome, tiros em mono e uma barra de custo na cor do braço. | Clique faz a câmera voar até a estrela na galáxia (como a busca do Céu), que pulsa. |
| **Registro** | Gaveta lateral (como o inspetor do Céu), com a tabela virtualizada da §4.2. | Tecla `R` ou botão. Clique numa linha acende a estrela. |

**Cor:** fundo do Céu. Dourado `#E8C26A` = 5★, violeta `#B59CEB` = 4★, cinza = 3★. As cores dos braços (dourado, céu, violeta, cinza) só aparecem no traçado fraco e nos chips. Lament `#E86A6A` só em "perdeu o 50/50".

**Movimento:** a mesma órbita lenta do Céu. Reviver leva ~20 s para a conta toda (acelera em trechos sem 5★). A 5★ nova da importação nasce com o anel de nascimento das "estrelas novas" do Céu. Com "Reduzir movimento", a galáxia fica parada e Reviver vira um corte por data.

**Estado vazio:** uma galáxia apagada, com braços tracejados sem estrelas, e o cartão de importação no centro (§4.1). Durante a importação, cada banner que chega **acende o seu braço**, estrela a estrela.

**Reaproveitamento do Céu:** câmera (zoom, arrasto, voo até a estrela), tooltips ricos, anel de estrela nova, vidros do HUD, gaveta do inspetor e o desenho de estrela e halo. A galáxia é uma view irmã do Céu, não um painel.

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
