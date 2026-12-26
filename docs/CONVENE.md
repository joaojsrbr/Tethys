# Convene e pity: plano para aprovação

Tela que importa o histórico de convocações da conta e mostra o pity de cada banner. Ela substitui o item "Convene e pity · em breve" da barra lateral (`Section::Convene`).

**Base:** a implementação que já funciona no **Sonalith** (`D:\projetos\Sonalith`, Go + React):
- `internal/sources/convene/{client,pools}.go`;
- `internal/usecase/convene_history.go`;
- `internal/repository/convene_history_sqlite.go`;
- `frontend/src/ConvenePage.tsx`.

O TETHYS **porta essa lógica para Rust** e corrige os pontos fracos listados em §5. A referência original da leitura do log é o `import.ps1` do wuwatracker (GPL-3.0), que recebe o crédito; o código não é copiado.

Status: plano e design **aprovados** (2026-12-09). **Fase 1 pronta** (`tethys-sync/src/convene.rs` e `tethys-sync convene`), testada com a conta real (§8). **Fases 2 e 3 feitas** (`tethys-app/src/views/convene.rs`); falta conferir o pity e o 50/50 de cada banner com o jogo.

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
- **Histórico que acumula (requisito aprovado):** a API só devolve o período recente (o jogo mostra poucos meses). Por isso cada importação **soma** ao que já está guardado:
  - nenhum tiro é apagado ou sobrescrito por uma importação, nem quando a API para de devolvê-lo;
  - o sync da biblioteca, resets do cache e migrações nunca tocam nas tabelas `convene_*`;
  - "Apagar histórico" só existe como ação explícita da pessoa, com confirmação;
  - o usuário acessa tudo depois, offline, na tela e pelo CLI (`tethys-sync convene status` e `export --format json|csv`).

## 2. Banco (`conta.db`)

> O plano original guardava o histórico no `tethys.db`. Hoje ele mora no **`conta.db`**, o banco
> da conta (`tethys-sync/src/account.rs`), separado do cache da biblioteca. Na primeira abertura, o
> histórico antigo é copiado do `tethys.db` e só é apagado de lá depois de conferido. Antes de
> cada importação, `backup()` guarda uma cópia em `backups/` (as 10 últimas).

```sql
convene_profile (id INTEGER PK, player_id TEXT UNIQUE, server_id, region, language_code,
                 first_imported_at, last_imported_at)
convene_pool    (profile_id, pool_type, locale_key, name, short_name, kind, hard_pity, sort_order,
                 PRIMARY KEY(profile_id, pool_type))
convene_pull    (id INTEGER PK, profile_id, pool_type, resource_id TEXT, resource_type, name, rarity,
                 quantity, obtained_at TEXT, source_index, imported_at, fingerprint TEXT UNIQUE)
convene_import  (id, profile_id, imported_at, source, new_pulls, duplicates, pools_with_records)
-- índices: (profile_id, pool_type, obtained_at, source_index), (profile_id, rarity, obtained_at)
```

- **Longe das migrações da biblioteca.** O `migrate()` de `db.rs` recria as tabelas da biblioteca quando o esquema muda. As `convene_*` ficam em outro arquivo (`conta.db`) e são criadas por `convene::ensure_tables` com `IF NOT EXISTS`, então nenhuma migração da biblioteca toca nelas.
- **A URL não é guardada.** O `record_id` é um token e só existe durante a importação, como no Sonalith. O `Debug` das credenciais esconde o token e mascara a conta.
- `resource_id` é texto, porque a API manda texto ou número.
- Um tipo de banner novo (14+) fica guardado pela chave oficial e é reaproveitado nas próximas importações, porque o tipo entra na impressão digital.
- Código:
  - `tethys-sync/src/convene.rs`: log, XOR, URL, banners, fetch, impressão digital, banco e pity;
  - `tethys-cli/src/convene_cmd.rs`: `tethys-sync convene import | logs | status | export`;
  - `tethys-app/src/views/convene.rs` (fase 2): a tela e o `Controller` da importação (thread e progresso, como o `sync_ctl.rs`), no mesmo arquivo. Sem diálogo de arquivo no app: "Colar URL ou caminho do log…" aceita os dois.

## 3. Regras de pity (calculadas, nunca guardadas)

Por banner, em ordem cronológica (empate de hora: `source_index` decrescente, ou seja, a ordem do jogo):
- **Pity 5★**: tiros desde a última 5★. **Pity 4★**: tiros desde a última 4★ ou 5★.
- **Média por 5★**: só os intervalos entre duas 5★. A primeira 5★ do histórico tem pity desconhecido, porque o histórico começa no meio.
- **Parcial**: um banner com tiros e nenhuma 5★ mostra o pity como "≥ N", com uma explicação.
- **50/50 (tipos 1 e 10)**: se a última 5★ do banner é **padrão**, a próxima é **garantida**; senão, é 50/50. A garantia conta por banner.
  - "Padrão" é uma lista de **ids** em `convene.rs` (Lingyang 1104, Encore 1203, Calcharo 1301, Jianxin 1405, Verina 1503), com o nome como reserva.
  - A Colaboração de Ressonantes (tipo 10) entrou depois do import real, onde a Verina saiu nela. Reverberação (12) e Nova Viagem (8) ficam sem 50/50 até haver um caso real.
- **Taxa de 50/50 vencidos**: entre as 5★ dos tipos com 50/50 (1 e 10) que **não** vieram garantidas, quantas eram de destaque.

## 4. A tela (egui, `View::Convene`)

Visual do TETHYS (Bloom 8, `DESIGN_QUALITY.md`, sem filete no topo, PT-BR neutro).

### 4.0 Design: "ficha do Convene"

Histórico das direções recusadas:
- "sala de controle" (painéis e barras soltos);
- "galáxia de convocações", abstrata demais e sem cara de TETHYS.

A direção atual segue a **ficha do Resonator** (`resonator.rs`) e responde primeiro **"qual é o meu pity agora"**.

| Peça | Como é | Reaproveita |
|---|---|---|
| **Topo com o banner vivo** (42% da altura, de 340 a 460 px; recolhe até 64) | Atrás, uma 5★ da conta: a **cena animada** do convene, a mesma da ficha; quem não tem cena usa o **retrato animado** do jogo sobre a arte de fundo; sem nenhum dos dois, a arte parada. Começa na última 5★ do banner à vista, e as setas ‹ › passam pelas outras. O nome abre a ficha. À esquerda, **o resumo da aba aberta**, sempre com o mesmo desenho: título, número grande e duas ou três linhas. Recolhido: uma linha com o pity de cada banner, sem cena. ⟳ Atualizar e ⋯ ficam sempre no canto. | `scene.rs`, em `views/convene/hero.rs` |
| **Régua de pity** (no topo) | Um traço por tiro, do 0 ao pity máximo: os já dados, o próximo pulsando e, mais apagado, até onde os tiros do planejador chegam. Em cima, as 5★ passadas daquele banner no tiro em que saíram (empilham quando caem perto) e um traço na **sua média**. Clicar num retrato o põe no banner. | — |
| **Abas presas** | Pity agora · 5★ obtidas · Sorte · Coleção · Linha do tempo · Histórico (teclas 1 a 6). Cada aba tem a própria rolagem. O título da aba não se repete no conteúdo. | a navegação da ficha |
| **Pity agora** | Um card por banner com registros. À direita, a arte de corpo da última 5★ (ou o ícone da arma), com o nome dela no canto de cima. À esquerda: nome do banner, número grande / pity máximo (80; Novato 50), a média da conta, chip (Garantido / 50/50 / Sempre a do destaque / Sem 50/50 / Concluído), a trilha em miniatura e "faltam N · N Astrite" + 4★ N/10. Em tela larga, clicar num card o põe no topo e no painel ao lado. Banner concluído fica apagado. Embaixo, o planejador (uma barra por banner) e os banners de agora. | chips, artes da biblioteca |
| **5★ obtidas** | Grade de cards altos com a **arte de corpo** do Resonator ou o ícone da arma. Arma que a fonte ainda não ilustrou mostra o símbolo do tipo. A mais recente é maior quando a linha tem lugar. Etiqueta do banner, "2ª cópia", nome, barra de custo 0–80, tiros grandes e a data. Chip Lament "perdeu o 50/50" quando for o caso. Clique abre a ficha. | cards de mídia do Elenco |
| **Sorte** | Três cards: **Mais rápida** e **Mais cara** (a 5★ de menos e de mais tiros, fora do Novato) e **50/50 no destaque** (vencidos, média de tiros por 5★ e uma fileira de retratos com ✓ ou ✕, em ordem). Depois, o gráfico **Tiros por 5★**: barra cinza, ou Lament se perdeu o 50/50, com o número, o retrato no topo e a linha da média. Só dados da conta: nada de média da comunidade nem faixa de pity suave. | — |
| **Coleção** | As 5★ do jogo, a mais nova primeiro: acesas as que já vieram, com S0–S6 ou R1–R5. Ressonantes ou armas, e "Só as que faltam". | — |
| **Linha do tempo** | Uma faixa por banner, com uma barra por período e os retratos das 5★ no dia em que vieram. A faixa cresce quando os retratos empilham. | — |
| **Histórico** (aba) | Barra presa no topo: vista, raridade, busca (`/`, Esc limpa), banners e a contagem. Vista **Por trecho de pity** (padrão): um trecho por 5★, fechado, com o retrato, o nome, o 50/50, o banner, as datas, uma faixa com um traço por tiro e o custo ("≥ N" no primeiro trecho de cada banner); o trecho em andamento mostra "…". Aberto, mostra os tiros: 3★ em quadradinho, 4★ e 5★ em carta. Vista **Multis por dia**: um cabeçalho por dia e os multis lado a lado, quebrando linha (as 5★ em dourado). Vista **Tabela**: uma linha por tiro, virtualizada. Multis e Tabela abrem em **4★ e 5★**. À esquerda, a **régua de meses** com os retratos das 5★ e a parte visível: clique ou arraste para ir. Em tela de celular a régua sai, para o nome caber. | — |
| **Painel ao lado do Pity** (≥ 1400 px) | Os trechos do banner escolhido nos cards (ou de todos), na versão compacta, e "Abrir a aba →". A importação (⟳ Atualizar do jogo, Escolher log…, Colar URL, a última importação) fica no menu ⋯ do hero, em qualquer largura. | `RAIL_FROM` da ficha |

**Cor:** só nos dados. Dourado `#E8C26A` = 5★, violeta `#B59CEB` = 4★, cinza = 3★, céu `#8FCBEE` no chip da arma, Lament `#E86A6A` só em "perdeu o 50/50". O colorido vem da cena, não de brilho pintado por cima.

**Movimento:** a cena respira e responde ao mouse, como na ficha, e o clique no nome a leva até lá. Recolhido, a cena para e o app não redesenha por ela. O próximo tiro da régua pulsa devagar (1,6 s). Trocar de aba dura até 0,3 s. Com "Reduzir movimento", nada se move: a cena fica parada.

**Estado vazio:** o topo usa a arte do banner de destaque atual (da lista oficial de banners), com o cartão de importação da §4.1 no lugar do pity.

### 4.1 Sem histórico
- Cartão "Preserve seu histórico de Convene" com os três passos: abrir o jogo → **Convocar → Histórico** → **Importar do jogo**.
- O botão principal é **Importar do jogo**. As outras opções são "Escolher arquivo de log…" e "Colar URL".
- Um selo de privacidade diz: "fica só neste computador; o token não é guardado".
- Progresso na linguagem do sync: "Procurando o log…" → "Lendo Client.log…" → "Banner 3 de 12 · 214 registros".
- Erros sempre dizem o que fazer:
  - "Achei os logs, mas sem URL: abra o Histórico no jogo e tente de novo";
  - "O token expirou";
  - "Não foi possível ler o log: escolha o arquivo ou cole a URL".

### 4.2 Com histórico (detalhes do §4.0)
- **Conta e importação:** conta mascarada (`7••••12`), servidor e "importado há N h" no sobrescrito do hero. "Apagar histórico" fica no menu ⋯, com confirmação.
- **Retratos e artes** vêm da biblioteca, pelo id do item, nunca da resposta do servidor. Item sem ficha: ícone neutro.
- **Pity agora:** banners vazios ficam ocultos. Clique num card o mostra no topo e no painel ao lado (tela larga) ou abre a aba Histórico filtrada.
- **Histórico (ledger):** tabela **virtualizada**, que só desenha as linhas visíveis, no lugar da paginação de 40 do Sonalith.
  - Colunas: hora, item (ícone + nome), tipo, ★ e pity no momento.
  - Filtros: ★, banner, período e busca com `/`.
  - Os multis ficam agrupados pela hora, com um separador sutil.
- **Teclado:** `/` busca e Esc limpa os filtros.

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
| — | `tethys-sync convene import [--url <URL>|-] [--log <arquivo>]` para testar sem interface |

## 6. Fases

| Fase | Entrega | Pronto quando |
|---|---|---|
| 1 · Dados ✅ | `convene.rs`, tabelas, CLI | importa a sua conta pela CLI; testes de XOR, parse e validação de URL, impressão digital (reimportar = 0 novos), histórico preservado na migração e pity com fixture; import real com 969 tiros (§8) |
| 2 · Tela (feita, falta conferir) | `views/convene.rs`, 4.1 e 4.2 sem os marcos | importa pela UI; o pity bate com o jogo em todos os banners |
| 3 · Marcos e 50/50 (feita, falta conferir) | seções 5★ obtidas e Sorte (mais rápida/cara, 50/50 vencidos em ordem, números da conta, gráfico Tiros por 5★) | o 50/50 confere com a sua conta |
| 4 · Ligações | ficha, camada Coleção, barra lateral | — |

## 7. Decisões (aprovadas em 2026-12-09)
1. **Várias contas: sim.** Os dados são guardados por `player_id`, e o seletor de conta só aparece quando houver mais de uma.
2. **Começar pela fase 1** (dados + CLI), testada com a conta real antes da tela.
3. **Não migrar do Sonalith.** O histórico fica na pasta de dados do TETHYS, no `conta.db` (na decisão original, no `tethys.db`):
   - no portátil, em `data\` ao lado do executável;
   - no instalado, em `%LOCALAPPDATA%\Tethys`;
   - no projeto em desenvolvimento, em `data/app` (`npm run dev`).

## 8. Primeiro import real (2026-12-09)
Resultado: 969 tiros em 7 banners, e a segunda importação trouxe 0 novos.

Confirmado:
- **Ids.** Os 57 itens distintos (Ressonantes e armas, 3★ incluídas) têm o `resourceId` igual ao id da biblioteca. A tela usa o nome e a arte da biblioteca, porque a API escreve alguns nomes diferente (ex.: "Pistolas de Viajante" × "Pistola de Viajante").
- **5★ padrão.** Lingyang, Jianxin e Verina vieram como 50/50 perdido, e cada uma foi seguida por uma garantida. Encore e Calcharo continuam na lista, sem caso real ainda.
- **Colaboração tem 50/50** (a Verina saiu no tipo 10).

Ainda aberto:
- O início do pity suave, que só será mostrado se confirmado.
- Se Reverberação e Nova Viagem têm 50/50.
