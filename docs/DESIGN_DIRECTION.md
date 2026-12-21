# Bloom 8 — direção visual do TETHYS

> Vale desde 2026-12-07 e substitui o Bloom 4 (Obsidian Linear), o Bloom 7 (Céu Subterrâneo,
> IBM Plex e acento azul-céu) e a 7.1 "Aurora", descartada por ter cara de "AI slop".
> Os valores daqui são os de `crates/tethys-app/src/theme.rs`. Se os dois divergirem, o código
> vale e este arquivo está atrasado.
> As regras de acabamento (o que não pode sair) ficam em [DESIGN_QUALITY.md](DESIGN_QUALITY.md).

## 1. A ideia em uma frase

O TETHYS é **o céu estelar projetado no subsolo da Black Shores**. A interface é neutra e
escura, e a cor e a luz aparecem **só onde há dado**: a arte do jogo, o elemento, a raridade,
os gráficos e as estrelas do Céu.

## 2. Base: shadcn/ui, tema zinc escuro

| Papel | Constante | Hex |
|---|---|---|
| Fundo (shell e páginas) | `SHELL` / `BASE` | `#09090B` |
| Card / painel | `PANEL` | `#0F0F12` |
| Controle (secondary, muted) | `CONTROL` | `#18181B` |
| Hover e item ativo (accent) | `ACTIVE` | `#27272A` |
| Borda | `LINE` | `#27272A` |
| Borda de input, ring fraco | `LINE_STRONG` | `#3F3F46` |
| Primário e ênfase máxima | `STAR` | `#FAFAFA` |
| Texto | `TEXT` | `#E4E4E7` |
| Texto secundário | `MUTED` | `#A1A1AA` |
| Metadado | `FAINT` | `#8A8A93` |
| Destrutivo | `LAMENT` | `#EF4444` |
| Aviso | `SIGNAL` | `#EAB308` |
| Ok | `CALM` | `#22C55E` |

- **Primário branco**, sem cor de acento. `SKY` é um apelido de `STAR`. `VIOLET`, `ROSE` e
  `INDIGO` só existem por compatibilidade e são neutros.
- **Bordas de 1 px.** A sombra fica só nas camadas sobrepostas (menus, paleta, tooltips).
- **Sem brilho, aurora ou degradê decorativo.** O único degradê de interface é o véu escuro
  sobre a arte, para o texto ficar legível.

### Cor só no dado

- **Elemento** (`element_color`): Glacio `#86CDEF`, Fusion `#EE8A5E`, Electro `#B99AF0`,
  Aero `#6FDDB3`, Spectro `#E9D27A`, Havoc `#D86C96`. Um elemento novo da fonte ganha um matiz
  estável derivado do nome, e não o cinza.
- **Raridade** (`rarity_color`, `rarity_gradient`): 5★ `#E8C26A`, 4★ `#B59CEB`. O degradê vai
  atrás de retratos e ícones de arma, nunca como filete.

## 3. Tipografia

Embutida no executável (`assets/fonts`, SIL OFL 1.1):

- **Inter** Regular e SemiBold (`theme::strong()`) para a interface e os títulos.
- **JetBrains Mono** para números, IDs e multiplicadores.
- **Newsreader** (`theme::serif()`) só na lore, nas histórias e nos nomes do modo cinema.

Escala: `FS_LABEL` 12 · `FS_CONTROL` 13 · `FS_BODY` 14 · `FS_PANEL_TITLE` 16 · `FS_READOUT` 20 ·
`FS_PAGE` 28.

## 4. Ícones

- **Lucide** (o conjunto do shadcn/ui), num recorte em `assets/icons/lucide-subset.ttf`, com os
  códigos em `theme::icon`.
- Ícone sozinho: `theme::paint_icon` ou `theme::icon_rotated`. Ícone com texto: `theme::ic`,
  `ic_ui` ou `ic_after`.
- Caractere de texto não é ícone. Como acrescentar um glifo: `assets/icons/README.md`.
- Ícone fora do centro é defeito (DESIGN_QUALITY §5).

## 5. Espaço, forma e movimento

- **Espaço:** base 4 (`S1` 4 · `S2` 8 · `S3` 12 · `S4` 16 · `S5` 24).
- **Raio:** `R_CONTROL` 6 px em controles e `R_PANEL` 10 px em cards. Imagens e degradês
  (`gradient_rounded`) usam o mesmo raio do quadro.
- **Chips** são toggles com contorno, não pílulas cheias.
- **Movimento** (`motion.rs`):
  - três durações: `QUICK` 120 ms (hover), `SETTLE` 240 ms (entrar e assentar) e `TRAVEL` 420 ms
    (voos e passagens entre telas);
  - curvas suaves, sem mola nem bounce;
  - com "Reduzir movimento", os deslocamentos viram troca de opacidade;
  - animação de ambiente passa por `motion::ambient`.
- **Tela estreita** (`theme::compact`, abaixo de 720 pt): a barra lateral vira gaveta, as
  grades ficam em duas colunas e os heros empilham.

## 6. Da lore para o design

| Fato da lore | Decisão |
|---|---|
| O Tethys projeta os resultados como um **céu estrelado no subsolo** (Stellar Matrices). | O Início é o **Céu do Tethys**: cada Resonator é uma estrela, e as relações viram constelações ([SKY.md](SKY.md)). Fora do Céu, a luz é rara. |
| A ilha é de **Tacetita**, que emite **frequências**. | Leituras finas: réguas, barras de progresso e gráficos de linha de 1 px. |
| Os **Anchors** imitam **barras de controle de reator**, no design de engenharia minimalista da Black Shores. | Barras que preenchem (pity, custo de eco, meta de atributo), alinhamento rígido e nada de ornamento. |
| A **Shorekeeper** tem movimentos calmos e flutuantes. | Movimento lento e suave, sem mola. |
| A **Black Bloom** é o símbolo que cada membro carrega. | O ícone do app (o Pilar do Tethys) aparece na janela, na barra lateral e nos estados vazios, e em nenhum outro lugar. |
| "Shorekeeper" quer dizer **"Guardiã dos Segredos"**. | Lore com spoiler fica atrás de um véu, com revelação consentida. |

## 7. O que não fazer

- Efeito sem função: tilt 3D, glare, borda girando, luz seguindo o cursor, brilho decorativo.
- Cor de elemento ou raridade na interface. Ela só aparece sobre o dado que representa.
- Filete colorido no topo ou na base de cards. Borda dourada de "concluído".
- Texto de lore, citação ou relação escrito à mão. Dado inventado.
- Fonte ou asset buscado fora do app. Tudo vai embutido ou vem do sync.

## Fontes de referência da lore

- [Black Shores — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Black_Shores)
- [Tethys' Deep — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Tethys'_Deep)
- [Black Shores Archipelago — Wuthering Waves Wiki](https://wutheringwaves.fandom.com/wiki/Black_Shores_Archipelago)
- [Characters in Wuthering Waves: Black Shores — TV Tropes](https://tvtropes.org/pmwiki/pmwiki.php/Characters/WutheringWavesBlackShores)
- [Wuthering Waves Version 1.3 Impressions — Final Weapon](https://finalweapon.net/2024/09/28/wuthering-waves-version-1-3-impressions-the-echoes-of-the-shore/)
