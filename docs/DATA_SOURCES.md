# Fontes de dados

Toda informação de jogo do TETHYS vem destas fontes, pelo motor `tethys-sync`. Nada é escrito à mão (regra 0.1 do [briefing original](historico/PROMPT.md)). Cada uma tem uma linha na tela **Fontes de dados**.

## Encore API — em uso

- **Base:** `https://api-v2.encore.moe` (o alias `api.encore.moe` devolve o mesmo conteúdo)
- **Tipo:** comunitária, com dados extraídos do cliente do jogo. Traz a localização oficial em vários idiomas.
- **Descoberta:** 2026-12-07. As amostras estão em `data/samples/encore/`.

| Endpoint | Uso | Campos usados |
|---|---|---|
| `GET /api/{lang}/character` | lista de Resonators (`pt`, `en`) | `Id`, `Name`, `QualityId`, `Element{Id,Name,Icon}`, `WeaponType{Id,Name,Icon}`, `RoleHeadIcon` |
| `GET /api/{lang}/weapon[/id]` | Armas: lista e detalhe | lista: `Id`, `Name`, `QualityId`, `WeaponType`, `Icon`; detalhe: `Properties[].GrowthValues`, `ResonName`, `Desc` (valores por refinamento `a/b/c/d/e`), `BgDescription`, `IconBig`, `Breaches` |
| `GET /api/{lang}/echo[/id]` | Echoes e Sonatas | lista: `Rarity` (classe 0–3), `Element` (errado em mais da metade dos ecos: o app usa o dano da habilidade e o inimigo, `echo_element.rs`), `FetterGroups[{Id,Name,Icon,Fetters[{Id,EffectDescription}]}]`; detalhe: `FetterGroupDetails[].Group.FetterMap` (peças), `Skill{DescriptionEx,SimplyDescription,SkillCD,BattleViewIcon}`, `IconBig` |
| `GET /api/{lang}/monster[/id]` | Inimigos | lista: `RarityId` (classe 1–4), `Element{Name,Icon}`, `Icon`; detalhe: `DiscoveredDes` |
| `GET /api/{lang}/item` | Nomes e ícones dos materiais | `Id`, `Name`, `QualityId`, `Icon` (só os itens usados em algum custo entram na biblioteca) |
| `GET /resource/Data/<caminho do jogo>.webp` | assets (retratos, ícones de elemento e de arma) | — |
| `GET /resource/Data/Game/Aki/UI/UIResources/UiLuckdraw/Spine/Character/<pasta>/<nome>` | cena animada da ficha e do Convene (`.skel`, `.atlas` e a imagem) | baixada só quando alguém abre a pessoa, fora do sync (`tethys-app/src/scene/`) |
| `GET /resource/Data/Game/Aki/UI/UIResources/Common/Spine/Portraits/<pasta>/<nome>` | retrato animado das 5★ sem cena, no topo do Convene (`.skel`, `.atlas` e uma ou mais imagens) | igual à cena; o da Lucielle dá 404 e ela fica com a arte parada |

Observações do formato:
- Os campos `Icon` vêm como caminho do jogo sem extensão (`/Game/Aki/UI/.../T_IconElementWind2`). O asset fica em `/resource/Data` + caminho + `.webp`. Não existe `.png`.
- O Rover aparece duas vezes por elemento (variantes masculina e feminina, IDs diferentes). O motor junta as duas numa entrada com `variants`.
- A fonte reutiliza o mesmo arquivo de ícone para mais de um Resonator. O motor baixa uma vez só.
- Nomes em PT-BR são os oficiais da localização (ex.: Shorekeeper = "Guardiã da Costa"; Aero = "Pneumático").
- O endpoint de detalhe `GET /api/{lang}/character/{id}` está integrado. O motor baixa um por Resonator (idioma principal, 8 em paralelo) e grava a ficha na tabela `resonator_detail` do `tethys.db` (chave = id). A resposta bruta fica em `raw/encore/character/{id}.{lang}.json`.
  - Campos usados: `Introduction`, `GachaViewInfo[].UnderBgTexturePath` (banner), `RoleHeadIconLarge` (retrato), `FormationRoleCard` (arte de corpo), `Tags`, `favorRole` (ficha e vozes), `Properties` (atributos por nível), `Skills` + `SkillAttributes` (multiplicadores), `ResonantChain`, `SkillTree` (nós de atributo), `Stories`, `Words`, `Goods`, `SpecialCook`.
  - O texto rico do jogo (`<te>`, `<span style=color>`, `<br>`, `{Male=;Female=}`) vira texto com quebras reais e destaques `**…**` (`tethys_sync::text`).
  - Seção que a fonte não trouxe aparece como "Dado indisponível nesta versão".

### Custos e materiais
- Ascensão do Resonator: `Breaches[{MaxLevel, Items[{Key,Value,Icon,QualityId}]}]` no detalhe do personagem. O Crédito de Conchas é o item `2`.
- Habilidades: `Skills[].Consumes[{SkillId = nível 2..10, Consume[...]}]`. As habilidades ativas usam a mesma tabela, então o app mostra o custo **por habilidade**.
- Nós do circuito: `SkillTree[].Consume`.
- Ascensão da arma: `Breaches[{LevelLimit, GoldConsume, Items}]`.

### O que a fonte não traz
- **Arma assinatura:** o detalhe do personagem traz `InitWeaponItemId` (gravado como `init_weapon`). Em 2026-12-07 ele devolve a arma de treino 1★ do tipo para os 61 Resonators (conferido em `/api/pt` e `/api/en`). A página só mostra a arma como assinatura quando o id é de uma arma 5★ da biblioteca. Com a Nanoka ligada, o lugar dela fica com "Recomendadas pelo jogo".
- **Classe de Echo e de inimigo:** vem só como número. O app mostra pontos (◆), sem inventar nome ("Calamidade", "Elite"…) nem custo.
- Não há endpoint de banners, gacha ou sonatas avulsas (as sonatas vêm dentro dos Echoes).

## Nanoka — em uso (complementar)

`https://static.nanoka.cc`, dados extraídos do jogo. Liga/desliga em **Fontes de dados** ou em Configurações (padrão: ligada; na CLI, `--no-nanoka`). Não tem português (só `en`, `ja`, `ko`…), então não substitui nenhum texto da Encore: entra só com números e ids, preenchendo campos vazios.

- Versão: `manifest.json` → `ww.live`, a versão publicada. A `ww.latest` pode ser de uma versão ainda não lançada e **não** é usada.
- `/ww/{live}/en/character/{id}.json`:
  - `recommend.weapon` → `recommended_weapons`: armas que o jogo recomenda, na ordem dele. Os ids batem com os da Encore. Não é "assinatura": para um 4★ a lista começa por uma 5★ padrão.
  - `level_exp` → `level_exp`: EXP de cada nível para o próximo (100 entradas).
  - `skill_trees[].skill.damage` → `damage`: cada dano da tabela do jogo, com elemento, atributo de que escala, tipo de golpe e a taxa inteira por nível. A ficha da Encore mostra o mesmo golpe como texto ("24.44%*2"), sem dizer nada disso. Sem esta fonte, a Oficina deduz pelo nome da habilidade.
- `/ww/{live}/en/item_all.json`: o EXP de cada poção/núcleo (tag 11 = Resonator, 12 = arma) é lido do texto "Provides 20,000 Resonator EXP." → `Item.exp`. Os nomes em português dos mesmos itens vêm da Encore.
- No mesmo arquivo, `tag_num` diz o tipo do material (`Item.tag`) e `source` diz onde ele se consegue (`Item.sources`), em inglês. É o que monta as paradas do Plano de farm. "Early Access" fica de fora: é a mesma luta. Conferido em 2027-01-01: os 187 materiais da biblioteca têm origem.
- O português dos chefes sai do inimigo de mesmo nome. O dos lugares e inimigos comuns está em `views/places.rs`, copiado uma vez dos textos `AccessPath_*` do jogo (`Arikatsu/WutheringWaves_Data`, `Textmaps/pt`, 60 MB: pesado demais para o sync). Nome novo, fora da tabela, aparece em inglês.
- Ainda não usados, mas disponíveis: `tag` (rótulos de função), `stats_weakness` (quebra), `forte` (guia do circuito), `source` dos itens (onde farmar). Todos só em inglês.
- Não traz tabela de EXP de arma: a Mesa de farm converte só o EXP de Resonator.

## Guias oficiais da Kuro — em uso (complementar)

`https://guide-server.aki-game.net`, a plataforma oficial de guias (escritos pela comunidade). Liga/desliga em **Fontes de dados** ou em Configurações (padrão: ligada; na CLI, `--no-guides`). De cada guia usamos os ids, o título, o idioma, o autor, as curtidas, a data e a sequência de golpes. O texto livre não é usado. Em 2026-12-24: 537 guias de 62 Resonators (5 a 18 por pessoa), em inglês, japonês, coreano e chinês; nenhum em português.

- `/role/avatar/list`: ids dos personagens (`roleGbId`, os mesmos ids do jogo).
- `/introduction/list?roleGbId={id}` com o cabeçalho `x-language`: guias do personagem. Cada um traz `teammateRecommends`, duas vagas com `main` + `spares`.
- `/introduction/info?id={guia}`, um pedido por guia → `ResonatorDetail::guides` (`GuideBuild`, do mais curtido ao menos):
  - **O servidor só responde no idioma em que o guia foi escrito.** Com outro `x-language`, `data` vem `null`. O idioma sai da lista (o texto com `introductionName` preenchido).
  - Os nomes de atributo e de habilidade vêm nesse idioma, então usamos o `gbId`, igual em todos: a propriedade do jogo seguida do tipo (`81` = 8, Taxa crít.; `100022` = 10002 em %; nas metas, `7-1` = ATQ).
  - A lista traz `modifiedAt`: o guia que não mudou desde o último sync vem da `raw/`, sem ir à rede.
  - formações de ecos (custos de cada encaixe, atributo principal, eco principal e sonatas com o número de peças);
  - armas na ordem do guia, metas de atributo e a ordem de evolução das habilidades;
  - autor, curtidas, quantos guias e a data da última edição;
  - a sequência de golpes (`role.texts[].skillDisplay` → `GuideBuild.combos`), que tem um formato fixo nos cinco idiomas. Se um passo não é reconhecido, a sequência inteira fica de fora. O guia diz "Ataque básico ×3", não qual golpe da ficha é: a Oficina casa pelo tipo e pela ordem, e dá para trocar.
  - O guia **não** diz nível nem sub-atributos dos ecos: na Oficina eles começam vazios e são seus.
  - Na web, o `web-guides.js` espelha a resposta em `guides/info-{id}.json`.
- `TeamRec` na ficha:
  - a equipe do guia **mais curtido** (`slots`);
  - autor e curtidas desse guia;
  - quantos guias existem;
  - `presence`, em quantos guias cada colega aparece.
- A ficha mostra "Guias da comunidade" no topo da seção **Equipe e armas**, com o mais curtido selecionado. O escolhido monta a equipe e a build, e é o ponto de partida na Oficina. Céu e Echoes seguem o mais curtido de cada um. Ids que a biblioteca não tem (algumas variantes do Rover) ficam de fora.
- "O que a equipe cobre" soma as funções oficiais (`tags` da Encore) dos três membros. Não é dado desta fonte, só o cruzamento das duas.

## DPR Calc Results (planilha da comunidade) — em uso

[DPR Calc Results](https://docs.google.com/spreadsheets/d/1eoCTrwYIsRpacvL3KrcQpR5rwY3pbJ6gEljZdBj_DHs), de Riley, gamergirl69420_, Sbin, yolitme0, Mane, Anto Crasher e Wind, com rotações de yessys, sidew37 e Anto Crasher. Liga/desliga em **Fontes de dados** ou em Configurações (padrão: ligada; na CLI, `--no-dpr`). Não tem licença declarada: guardamos só fatos (quem está no time, cadeias, total), a tela cita a planilha e abre a aba de origem, e nada dela vai para o repositório.

- `/htmlview`: nome e `gid` de cada aba. `/export?format=csv&gid={aba}`: o conteúdo.
- Em cada tabela com `Setup` e `Total`, a linha vira um `MeasuredTeam`. Em 2026-12-25: 443 linhas, cerca de 380 times e cadeias diferentes.
- **O que o número é:** dano do time por rotação, na média de 4 seguidas (25 a 30 s cada, perto de 2 minutos), em um alvo, com 17 sorteios bons por pessoa. O total às vezes soma Ruptura de Sintonia e efeitos negativos. A Oficina soma uma Ruptura por rotação; o efeito negativo só entra como passo. Alguns times foram medidos com a versão de teste de uma pessoa (Hsin e Suoming, na 3.7.3).
- Usos: o mesmo time no lugar da nossa conta (Oficina, botão **Planilha**), a conferência das sequências de `routes.rs`, e os colegas dos times medidos ao preencher uma vaga.
- Fica de fora o que não fecha três pessoas conhecidas, a contribuição individual, lutas com mais de um chefe, e as sequências de golpes, que são texto livre.

## Tabelas do jogo (sistema de ecos) — em uso

`Arikatsu/WutheringWaves_Data`, tabelas brutas do cliente (`BinData`, via raw.githubusercontent). Liga/desliga em **Fontes de dados** ou em Configurações (padrão: ligada; na CLI, `--no-tables`). As sete tabelas ficam cruas em `raw/echo_tables/`.

- `phantom/phantommainproperty` + `phantommainpropitem`: atributos principais e o fixo de cada custo (grupos 501 = custo 4, 502 = custo 3, 503 = custo 1), com o valor base.
- `phantom/phantomgrowth`: crescimento por nível (no nível +25 o principal vale 5× o base).
- `phantom/phantomquality`: nível máximo (25) e os níveis que abrem sub-atributos (5, 10, 15, 20, 25).
- `common_param/commonparam`: custo total da formação (12).
- `property/propertyindex`: nomes, se o valor é porcentagem e o elemento do bônus de dano.
- `phantom/phantomsubproperty`: quais sub-atributos existem. **Os valores possíveis de cada sub-atributo não estão nas tabelas** (o jogo sorteia de uma tabela no servidor). Por isso vêm de uma tabela da comunidade (wuwa.uk, conferida com wutheringwaves.party), fixa no código (`SUB_ROLLS`), e a tela diz a origem.
- O custo de cada eco vem do `MainProp.RandGroupId` da Encore (ou da classe, quando faltar). Só ecos de qualidade 5 que vão na formação entram na escolha.

## Imagem original das cenas — em uso (só no Windows)

`Yumeo0/wuwa-assets`, no GitHub (branch `master`, via raw.githubusercontent), com os arquivos que o repositório extrai da instalação do jogo. A Encore publica a imagem de cada cena com 3072 × 1536; aqui ela tem 8192 × 4096.

- `UI/UIResources/UiLuckdraw/Spine/Character/<pasta>/<nome>.png` (18 a 43 MB) e o `.atlas` do lado, só para conferir que o recorte é o mesmo da Encore. Se não for, a imagem não é usada.
- Baixada fora do sync, uma vez por pessoa, quando a cena fica grande na tela. A Encore continua sendo a base: sem esta fonte, a cena aparece com a imagem reduzida.
- Liga/desliga em Configurações, em "Cenas em alta definição" (padrão: ligada).
- O repositório não declara licença e a arte é da Kuro Games: o app baixa direto dele, guarda só na pasta da pessoa, e nada entra neste repositório.

## Agenda de banners — em uso

[tide-tracker-data](https://github.com/ethanxiang6/tide-tracker-data), arquivo `schedule.json`, com as datas da Wuthering Waves Wiki (CC BY-SA). O jogo não publica essa agenda.

- Só entram os banners com `status` `CONFIRMED`. Vazamento e previsão ficam de fora.
- Usada no Convene, no Céu e na Oficina. É baixada fora do sync e guardada em `banners.json`. No desktop, pede de novo só depois de 6 h.

## Histórico de convocações — em uso

O servidor oficial da Kuro (`gmserver-api.aki-game2.net`), o mesmo que o jogo consulta. Só quando a pessoa importa. O link tem um código de acesso: o app usa na hora e não guarda. Detalhes em [CONVENE.md](CONVENE.md).

## Arquivos do jogo — em uso (só no Windows)

Só leitura, da instalação que estiver no computador:

- `Client.log` ou `debug.log`: o link do histórico de convocações.
- `Input.ini`: as teclas e os botões do controle, para a Rotação ao vivo.

## Wuthering Waves Wiki — em uso (fixa no código)

[wutheringwaves.fandom.com](https://wutheringwaves.fandom.com), só para o que o perfil oficial não diz:

- a constelação de algumas pessoas no Céu (`PINNED`, em `views/sky/synergy.rs`);
- qual é o emblema de Nova Federação e de Lahai-Roi (`WIKI_REGIONS`, em `encore_more.rs`). A imagem vem da Encore.

## A conta de dano

A fórmula do `tethys-calc` não vem de uma API. Foi lida do cliente do jogo e conferida com números publicados.

- **Fórmula, arredondamentos, DEF e RES:** [SphinX2k6/wuwa_c-script](https://github.com/SphinX2k6/wuwa_c-script), os scripts do cliente. Cada golpe arredonda para cima, um por um.
- **Conferência:** um golpe medido no jogo e publicado pela comunidade (o teste `numero_medido_no_jogo`), a DEF do inimigo contra a tabela do cliente nos 240 níveis, e a leitura da fórmula em outras calculadoras ([Game8](https://game8.co/games/Wuthering-Waves/archives/454216), [wuwa_calc](https://github.com/Riley31415/wuwa_calc), [thewuwacalculator.com](https://thewuwacalculator.com)). Nenhuma luta foi medida por nós.
- **Ruptura de Sintonia, Rompimento, Hack, Constância e efeitos negativos:** a documentação do [The Wuwa Calculator](https://thewuwacalculator.com/docs/negative-effects) e a página [Modulation](https://thewuwacalculator.com/modulation), com a tabela por nível. Quatro golpes conferidos lá deram o mesmo número (o teste `bonus_de_ruptura`). O Bônus de Ruptura de base de cada pessoa vem da Nanoka (`stats_weakness.weakness_mastery`).
- **Bônus:** o valor sai sempre do texto da Encore. Quando o português não deixa claro se é Bônus, Amplificação, Dano Recebido ou multiplicador, vale o texto em inglês da Nanoka.
- **Ruína Aniquilante:** cada acúmulo tira 2% da DEF do alvo, até 3 (6 com a Chisa) ([Game8](https://game8.co/games/Wuthering-Waves/archives/558014), [wiki](https://wutheringwaves.fandom.com/wiki/Negative_Status)). Vale para o time todo.
- **Constância de Sintonia:** a resposta gasta 5 acúmulos e bate uma vez por acúmulo ([Game8](https://game8.co/games/Wuthering-Waves/archives/649943)).
- **Build de partida:** a do guia mais curtido. A Lucielle ainda não tem guia, e começa com a build que a planilha usa.
- **Inimigo:** a biblioteca não traz o nível nem o valor da resistência por monstro. Os dois são campos da tela, com o nível 100 e 20% de resistência de partida, como a planilha da comunidade. A descrição de 295 dos 340 diz a que dano ele resiste mais ("maior RES contra Dano Térmico"), e em 16 deles não é o do próprio elemento: a Oficina avisa em palavras (`Library::resists`) e não mexe na conta.
- **Inimigo e Echo:** a fonte não liga um ao outro. Os dois têm o mesmo nome, e assim todo Echo que se equipa acha o inimigo dele.
- **Contra a planilha:** em 384 times, metade fica acima de 94% do dano medido e 80% ficam entre 80% e 125%. Os testes de `check.rs` refazem a comparação. O teste `misturas` monta todos os pares de Resonators em todos os modos e confere que nenhum bônus chega a quem não devia.
- **Fora da conta automática:** quantas vezes um efeito negativo age numa rotação (nenhuma fonte diz; a pessoa põe como passo, e só o Estouro Térmico da Aemeath e a Mordida Criogênica da Hiyuki entram sozinhos), e os poucos danos com fórmula própria. A tela diz quando é assim.

## Fontes candidatas (não integradas)

- [wuwa-character-build-db](https://github.com/TheInternetUse7/wuwa-character-build-db): JSON com atributos, multiplicadores e recomendações de build.
- [Sjnn/resonance-data](https://github.com/Sjnn/resonance-data): personagens, armas, chefes e Echoes por pasta.

## De onde sai o Arquivo

O Arquivo não tem fonte própria: junta o que as outras já trazem.

- **Falas e histórias** de cada Resonator, da ficha (`tethys.db`).
- **Assuntos**: os Resonators, a região e a afiliação de cada um, e os termos que o jogo põe em destaque em dois ou mais textos. Ninguém escreve descrição de lugar ou de termo: o que se lê são as falas.
- **Versão de cada pessoa**: o primeiro banner dela na agenda de banners. Quem nunca teve banner com data fica em "Sem data".

Os textos das armas ficam de fora, porque não dizem quem fala.
