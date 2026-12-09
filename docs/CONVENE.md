# Convene e pity: plano

Tela para importar o histórico de convocações (gacha) da conta e mostrar o pity de cada banner. Ela substitui o item "Convene e pity · em breve" da barra lateral (`Section::Convene`).

Status: **plano**, nada implementado. O que está marcado **[confirmar]** é conhecido da comunidade, mas precisa ser verificado no primeiro import real antes de virar regra no código (não inventar dado do jogo).

## 1. De onde vêm os dados

Referência: `import.ps1` do wuwatracker (GPL-3.0, commit `ea1e931`). O TETHYS **não copia** o script: reimplementa em Rust só a parte de leitura e dá o crédito.

### 1.1 Achar a URL do histórico
1. **Pasta do jogo**, nesta ordem:
   - registro `HKLM\…\Uninstall\*` (`DisplayName` com "wuthering", campo `InstallPath`);
   - `MuiCache` do HKCU (`client-win64-shipping.exe`);
   - regras do firewall (`App=…\client\…`);
   - pastas do Xbox;
   - caminhos comuns em A–Z (Steam, Epic `WutheringWavesj3oFh`, `Wuthering Waves Game`).

   Pastas no OneDrive são ignoradas, como no script.
2. **Logs**, na ordem de data de modificação:
   - `Client\Saved\Logs\Client.log`: cada byte vem com XOR (bit 0 = 1 → `^ 0xA5`, senão `^ 0xEF`). Se a decodificação não achar a URL, tenta o texto cru.
   - `Client\Binaries\Win64\ThirdParty\KrPcSdk_Global\KRSDKRes\KRSDKWebView\debug.log`, sem XOR.
   - Os arquivos são lidos com compartilhamento ReadWrite+Delete, porque o jogo pode estar aberto.
3. **URL**: a **última** ocorrência de `https://aki-gm-resources(-oversea)?.aki-game.(net|com)/aki/gacha/index.html#/record…`.
4. **Plano B**: um campo para colar a URL. A tela também diz o que fazer: abrir o histórico de convocação dentro do jogo e importar de novo.

Diferenças em relação ao script, de propósito:
- O TETHYS **não muda permissões** (icacls) e **não pede administrador**. Com acesso negado, a tela explica o problema e oferece colar a URL.
- O TETHYS **não lê nem grava a área de transferência** sozinho.

### 1.2 Buscar os registros [confirmar]
- Parâmetros da URL (fragmento depois de `#/record?`): `svr_id`, `player_id`, `lang`, `gacha_id`, `gacha_type`, `svr_area`, `record_id`, `resources_id`.
- `POST https://gmserver-api.aki-game2.net/gacha/record/query`. No servidor CN, o domínio é `.com`.
  - Corpo JSON: `{ playerId, cardPoolId, cardPoolType, serverId, languageCode, recordId }`.
  - Cliente HTTP do sync, com UA `TETHYS-sync`.
- Uma chamada por tipo de banner (`cardPoolType` 1–7), com uma pausa curta entre elas.
- Resposta: `{ code, message, data: [{ cardPoolType, resourceId, qualityLevel, resourceType, name, count, time }] }`, da mais nova para a mais antiga. `time` tem resolução de segundos; as 10 de um multi saem com o mesmo horário.
- Tipos de banner:

  | Tipo | Banner |
  |---|---|
  | 1 | Resonator em destaque |
  | 2 | Arma em destaque |
  | 3 | Resonator padrão |
  | 4 | Arma padrão |
  | 5 | Iniciante |
  | 6 | Escolha do iniciante |
  | 7 | Doação |

- `resourceId` é o id do jogo, o mesmo de `lib.resonator(id)` e `lib.weapon(id)`. O nome e a arte vêm da biblioteca, não da resposta.
- **[confirmar]** Até que data a API devolve registros. Como o TETHYS guarda tudo localmente, o histórico **acumula** além desse limite: esse é o valor de importar sempre.

### 1.3 Privacidade
- A URL tem `player_id` e `record_id`, que é um token de sessão. Ela fica só no `tethys.db`, nunca no log, no `raw/` ou na interface; o `player_id` aparece mascarado (`7••••12`).
- O botão "Esquecer conta" apaga a URL e, depois de confirmação, os registros.
- O único destino é o servidor da Kuro (`gmserver-api.aki-game2.*`). Nada vai para terceiros (wuwatracker etc.).

## 2. Modelo e banco

Em `tethys-sync/src/convene.rs` (novo), sem passar pelo `sync()` da biblioteca, porque é dado da conta e não do jogo:

```rust
pub struct ConveneAccount { player_id: String, server: String, area: Area, url: String, imported_at_unix: i64 }
pub struct Pull { pool: u8, resource_id: u32, kind: PullKind /* Resonator | Weapon */, rarity: u8, time: String, seq: u32 }
pub fn find_url() -> Result<Found, FindError>       // 1.1, com o caminho de onde veio
pub fn fetch(url: &Url, on: impl Fn(Progress)) -> Result<Vec<Pull>>
pub fn merge(stored: &[Pull], fresh: &[Pull]) -> Vec<Pull>
```

- Tabelas (migração por `user_version`, combinar com a sessão que mexe no esquema):
  - `convene_account (player_id PK, data JSON)`;
  - `convene_pull (player_id, pool, seq, resource_id, rarity, time)`, com PK `(player_id, pool, seq)`. `seq` cresce do mais antigo para o mais novo, por banner.
- **Junção sem duplicar** (registros não têm id):
  - tudo que é mais antigo que o horário mais novo já guardado está repetido;
  - no horário da fronteira, vale o maior entre a contagem guardada e a nova;
  - o que é mais novo entra.
  - Teste com multis do mesmo segundo e com importação repetida.
- **Pity** é calculado, nunca guardado: percorre `seq` por banner. 5★ conta desde a última 5★, e 4★ desde a última 4★ ou 5★.
- **50/50** (só no tipo 1): uma 5★ que não é a do destaque daquele período = perdeu, e a próxima é garantida.
  - **[confirmar]** De onde vem "a 5★ em destaque em cada data". Opção A: a lista de banners da Encore, se existir. Opção B: a 5★ padrão é conhecida (Resonators do banner padrão, tipo 3), e qualquer 5★ fora dela no tipo 1 é destaque.
  - A opção B é mais robusta e não depende de datas.
- **CLI**: `tethys-cli convene [--url <url>]` importa sem interface, para testar o fluxo (e no CI com fixture).

## 3. A tela

Uma view nova, `View::Convene`, que troca o `Section::Convene` "em breve". O layout usa a largura toda, como as outras telas.

### 3.1 Sem conta (primeira vez)
- Cartão central com o título "Convene e pity".
- Os 3 passos com ícones:
  1. abrir o jogo;
  2. abrir **Convocar → Histórico**;
  3. clicar em **Importar do jogo**.
- Botão principal **Importar do jogo**. Ao lado, "Colar URL" abre um campo de texto.
- O progresso usa a linguagem do sync: "Procurando a pasta do jogo…" → "Lendo Client.log…" → "Banner 3 de 7 · 214 registros".
- Erros com o que fazer:
  - "Achei o jogo em D:\…, mas o histórico ainda não foi aberto nesta sessão";
  - "O jogo não deixou ler o log; cole a URL";
  - "A URL expirou; abra o histórico no jogo de novo".

### 3.2 Com conta
- **Cabeçalho**: conta mascarada, servidor, "importado há 2 h" e o botão ⟳ **Atualizar**, mais um menu ⋯ (Colar URL, Exportar JSON, Esquecer conta).
- **Abas de banner** (segmented): Destaque · Arma destaque · Padrão · Arma padrão · Iniciante · Escolha · Doação. As abas sem registro ficam ocultas, e cada aba mostra um contador.
- **Painel de pity** da aba, à esquerda, 360 px:
  - Anel grande: **5★ 47 / 80**, com a faixa de pity suave marcada **[confirmar o início, ~66]**.
  - Anel menor: **4★ 3 / 10**.
  - No destaque de Resonator, um chip "50/50" ou "**Garantido**", com cor só no dado.
  - Abaixo: Astrite equivalente (×160) e a média de tiros por 5★ (a sua, não a da comunidade).
- **Linha das 5★**, no centro e a peça principal:
  - uma linha horizontal no tempo com um retrato por 5★;
  - a barra até cada uma mostra quantos tiros custou, com escala igual para todas;
  - etiqueta "perdeu 50/50" quando for o caso.
  - Clique abre a ficha (Resonator ou arma).
- **Histórico completo**, embaixo:
  - tabela virtualizada (só desenha as linhas visíveis) com hora, item (ícone + nome da biblioteca), tipo, ★ e "pity no momento";
  - filtro por raridade (5★/4★/3★) e busca;
  - os multis ficam agrupados por horário, com um separador sutil.
- **Resumo da conta** (cards no topo, em todas as abas): total de tiros, 5★ obtidas, taxa de 50/50 ganhos e o maior "azar" (pity mais alto).

### 3.3 Ligações com o resto do app
- Na **ficha do Resonator e da arma**: "Você tem" e "Veio no tiro 63 de 2025-03-…" (posse = aparece no histórico; o TETHYS não lê inventário).
- **Céu**: camada **Coleção**, que acende as estrelas que você tem e apaga as outras. Fica para uma fase posterior.
- A barra lateral perde o "em breve" e ganha um contador com o pity do banner de destaque.

### 3.4 Qualidade
- Rodar `docs/DESIGN_QUALITY.md` antes de entregar.
- Sem filete colorido no topo dos cards.
- Texto PT-BR neutro em gênero.
- Estados vazio, carregando, erro e "parcial" (algum banner falhou) desenhados, não improvisados.
- Navegação por teclado: as setas trocam de aba e `/` busca no histórico.

## 4. Fases

| Fase | Entrega | Pronto quando |
|---|---|---|
| 1 · Dados | `convene.rs` (achar URL, XOR, parse, fetch, merge), tabelas, CLI | `tethys-cli convene` importa a conta real; testes de XOR, parse de URL e merge com fixture passam |
| 2 · Tela | `View::Convene`: vazio/import, cabeçalho, abas, painel de pity, histórico | importa pela UI, o pity bate com o jogo nas 7 abas |
| 3 · Linha das 5★ e 50/50 | linha do tempo, regra do garantido, resumo | 50/50 confere com a conta real |
| 4 · Ligações | ficha ("você tem"), camada Coleção no céu, exportar JSON | — |

## 5. A confirmar no primeiro import real
- Formato exato do corpo e da resposta da API, e os códigos de erro (URL expirada).
- Até que data a API devolve registros.
- Início do pity suave (5★) e se o pity passa de um banner de destaque para o seguinte (esperado: sim, dentro do mesmo tipo).
- Se `resourceId` bate com os ids da Encore para todas as armas (as de 3★ incluídas).
