# Bloom 7 — Direção visual "Céu Subterrâneo"

> Design system refeito do zero em 2026-12-07. Substitui as versões v01–v06 do Bloom e a seção 7 do `PROMPT.md`.
> A inspiração vem da lore da **Black Shores** e do **Tethys System**. Os fatos de lore usados como referência estão citados no fim do documento.

## 0. Bloom 8 — base shadcn/ui (2026-12-07) — vale sobre tudo abaixo

A 7.1 "Aurora" (degradês, brilhos, paleta violeta) foi descartada: o usuário achou genérica, com cara de "AI slop". A interface agora segue o **shadcn/ui, tema zinc escuro**:

- **Superfícies neutras:** background `#09090B`, card `#0F0F12`, secondary/muted `#18181B`, accent (hover e item ativo) `#27272A`. Barra lateral `#0C0C0E`.
- **Bordas de 1px:** border `#27272A`, input `#3F3F46`, ring `#D4D4D8`. Sombra só `shadow-sm`.
- **Texto:** foreground `#FAFAFA`, texto `#E4E4E7`, muted-foreground `#A1A1AA`.
- **Primário branco**, sem cor de acento. Aba ativa e sublinhados são uma linha sólida branca.
- **Raio:** `rounded-md` (6px) em controles, 10px em cards. Chips são Toggles (outline), não pílulas.
- **Sem brilho, sem aurora, sem degradê decorativo.** O único degradê é o véu escuro sobre arte, para o texto ficar legível.
- **Cor só no dado:** ponto do elemento, cor da raridade (5★ `#E8C26A`, 4★ `#B59CEB`), arte do jogo, gráficos.
- **Tipografia:** Inter (Regular e SemiBold) para tudo, JetBrains Mono para números, Newsreader só na lore. Títulos em Inter SemiBold.

## 1. A ideia em uma frase

O TETHYS é **o céu estelar projetado no subsolo da Black Shores**. A interface é escura como a rocha de Tacetita. Os dados aparecem como pontos de luz calmos e precisos, organizados por uma engenharia minimalista.

## 2. Da lore para o design

| Fato da lore | Decisão de design |
|---|---|
| Os resultados do Tethys são projetados como um **céu estrelado no subsolo** (as *Stellar Matrices*). | O fundo é escuro e frio, e **a luz é rara**. O brilho só aparece onde há dado ou foco. Grafos e relações são desenhados como **constelações**: pontos ligados por linhas de 1px. |
| A ilha é feita de **Tacetita**, que emite **frequências** e esconde a Black Shores. | As superfícies são planas, de tom "pedra" e sem gradiente. O motivo gráfico secundário é a **onda/frequência**: barras finas de leitura, réguas e sparklines. |
| Os **Anchors** imitam **barras de controle de reator** e são citados como exemplo do **design de engenharia minimalista** da Black Shores. | O motivo estrutural é a **barra vertical (rod)**: seletores de nível, contador de pity e custo de Echoes viram "rods" que preenchem. Linhas finas, alinhamento rígido, nada de ornamento. |
| A paleta da **Shorekeeper** é **branco puro e azul-céu**, com **tecido translúcido**. | Há **um único acento: azul-céu**, e **branco-estrela** para a ênfase máxima. A translucidez fica **só em camadas sobrepostas** (paleta Ctrl+K, gaveta da IA, menus), nunca em cards. |
| A Shorekeeper tem **movimentos calmos e flutuantes** e o motivo da **borboleta**. | O movimento é lento e suave (ease-out, 240–320ms), **sem mola e sem bounce**. A borboleta aparece **uma única vez**, no estado de sincronização e carregamento. |
| A **Black Bloom** é o símbolo que cada membro carrega. | É a marca do app. Aparece no logo, no favicon e no estado vazio, e em nenhum outro lugar. |
| "Shorekeeper" significa **"Guardiã dos Segredos"** no código do Tethys. | O spoiler é tratado como **segredo guardado**: véu translúcido com revelação consentida. |

## 3. O que **não** fazer (lições v01–v06)

- Nenhum efeito sem função: sem tilt 3D, sem glare, sem borda cônica girando e sem luz seguindo o cursor.
- Nenhuma cor de elemento ou raridade na interface. Elas aparecem **só sobre o dado** que representam.
- Nenhum texto de lore, citação ou relação escrito à mão.
- Nenhuma fonte ou asset externo: tudo empacotado localmente.

## 4. Fundamentos

### Cor
Os valores ficam em `assets/bloom.css`. O contraste foi medido com a fórmula WCAG 2.x.

| Papel | Token | Hex | Contraste (pior fundo de uso) |
|---|---|---|---|
| Rocha profunda (shell) | `--rock-0` | `#090B10` | — |
| Rocha (trabalho) | `--rock-1` | `#0E1118` | — |
| Rocha elevada (painel) | `--rock-2` | `#151A23` | — |
| Rocha alta (controle/hover) | `--rock-3` | `#1D2330` | — |
| Estrela (ênfase máxima) | `--star` | `#F4F7FB` | 14.6:1 |
| Texto | `--text` | `#D5DCE6` | 11.4:1 |
| Texto secundário | `--text-muted` | `#9AA5B5` | 6.3:1 |
| Metadado | `--text-faint` | `#838E9F` | ≥4.5:1 |
| **Acento (céu)** | `--sky` | `#8FCBEE` | 8.9:1 |
| Alerta (Lament) | `--lament` | `#E86A6A` | 5.0:1 |
| Sinal (aviso, 5★) | `--signal` | `#E7C26B` | 9.2:1 |

### Tipografia — uma superfamília
A família **IBM Plex** (licença OFL, empacotável) tem origem em engenharia e combina com o "design minimalista de engenharia" da Black Shores.
- **Plex Sans** na interface. **Plex Mono** em números, IDs e leituras. **Plex Serif** só na lore.
- 6 tamanhos: 12 · 13 · 14 · 16 · 20 · 28. 3 pesos: 400 · 500 · 600.

### Espaço, forma e movimento
- Espaço em base 4: 4 · 8 · 12 · 16 · 24 · 32 · 48.
- Raio: 2px em controles e 6px em painéis. Cantos quase retos, como peça de engenharia.
- Elevação por **tom de rocha**, não por sombra. Sombra só nas camadas sobrepostas.
- Movimento: `--t-quick` 160ms (hover) e `--t-drift` 280ms (entrada e saída), curva única `--ease-drift`. Tudo zera com `prefers-reduced-motion`.

## 5. Componentes-assinatura

1. **Rod (barra de controle)**: barra vertical ou horizontal fina que preenche. Base para o seletor de nível, o custo de Echoes (0–12), o contador de pity (0–80) e a barra de atributo.
2. **Constelação**: nó = ponto, relação = linha de 1px. Usada no grafo de relações da lore e no mapa de sinergia da equipe.
3. **Leitura (readout)**: rótulo pequeno sobre um número em mono, opcionalmente com uma barra de frequência. Usada em atributos, dano calculado e pity.
4. **Véu**: camada translúcida com desfoque. Usada no spoiler, na paleta Ctrl+K e na gaveta da IA.
5. **Black Bloom**: marca e estado vazio.

## 6. Mapa de telas (escopo ampliado)

| Área | Telas | Componentes-assinatura |
|---|---|---|
| **Biblioteca** | Catálogo de Resonators, Dossiê, Armas, Echoes e Sonatas | Leitura, Rod (nível) |
| **Planejamento** | Compositor de builds (arma + 5 Echoes, custo 12), Equipes (3) | Rod (custo), Constelação (sinergia) |
| **Análise** | Calculadora de dano, Comparador | Leitura, barras de frequência |
| **Convene** | Pity tracker e histórico de pulls | Rod (pity 0–80) |
| **Mundo** | Facções, Regiões, Linha do tempo, Lore, Glossário | Constelação, Véu |
| **Tethys** | Consulta à IA local | Véu (gaveta) |

As regras de cálculo da calculadora de dano, dos builds e do pity precisam vir de fonte documentada (ver `PROMPT.md`, regra 0.1). Sem fonte, a tela mostra o estado vazio.

## Fontes de referência da lore
- [Black Shores — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Black_Shores)
- [Tethys' Deep — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Tethys'_Deep)
- [Black Shores Archipelago — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Black_Shores_Archipelago)
- [Characters in Wuthering Waves: Black Shores — TV Tropes](https://tvtropes.org/pmwiki/pmwiki.php/Characters/WutheringWavesBlackShores)
- [Wuthering Waves Version 1.3 Impressions — Final Weapon](https://finalweapon.net/2024/09/28/wuthering-waves-version-1-3-impressions-the-echoes-of-the-shore/)
