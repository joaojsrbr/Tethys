# Céu do Tethys

O Início do app (`crates/tethys-app/src/views/sky.rs`). Cada Resonator é uma estrela. As posições, os grupos e as ligações saem dos dados sincronizados (perfil, guias oficiais da Kuro); nada está escrito à mão.

## Arranjos (teclas 1–3)

- **Céu**: o arranjo de sinergia. Quem anda junto nos guias fica perto.
- **Linha do tempo**: as estrelas em ordem de lançamento.
- **Elementos**: um aglomerado por elemento.

As camadas valem nos **três** arranjos. Só as **Órbitas** dependem do arranjo Céu.

## Camadas

Ficam salvas entre sessões (`SkyPrefs`). Ordem: Sinergia, Constelações, Céu vivo, Buraco negro, Órbitas, Time, Outros times, Armas, Farm, Favoritos. Preferências antigas, com menos camadas, são convertidas ao abrir.

## Constelações (`sky_groups`)

Um Resonator entra em **uma** constelação, pelo primeiro passo que se aplica:

1. **Região**: a Origem do perfil, se pelo menos 2 estrelas a compartilham.
2. **Afiliação que cita uma região**: palavra inteira, a correspondência mais longa vence, mínimo de 4 letras. Ex.: Rebecca, de uma afiliação de Lahai-Roi, entra com Lucy em Lahai-Roi.
3. **Região solitária**: entra se alguém já ocupa aquela região.
4. **Casa**: se a casa (afiliação) não tem região, vale a região onde ela mais aparece.
5. **Nome**: as variantes do mesmo personagem (ex.: os Rover) viram uma constelação.
6. **Time**: um par mútuo de Time 1, só para quem não tem região nem casa.
7. **Casa** como constelação própria (ex.: Fractiverso).

Grupos precisam de 2 ou mais membros. Quem não se encaixa fica solto. O cartão de hover mostra o caminho ("por região", "pela afiliação"…). Dentro de uma região, as casas ocupam setores próprios. O traçado é a **árvore geradora mínima** (Prim) nas posições de tela.

Diagnóstico com os dados reais:

```
TETHYS_DATA_DIR="$(pwd -W)/data/app" node scripts/cargo.js test -p tethys-app constelacoes_reais -- --ignored --nocapture
```

## Constelações do Sentinela (Time 1 e Time 2)

Ligadas às Facções: o **Time principal** (guia mais curtido) e o **Segundo time** (o guia mais curtido com outros titulares) viram figuras de triângulo. Os chips "Time N · facções" mostram de que facções vêm os membros. As facções aliadas ficam acesas e as outras recuam. Na ficha do Resonator, o seletor "Time principal / Segundo time" troca a equipe mostrada.

As variantes do Rover publicadas pela Kuro com outro id (`mayRoleGbId`) são canonizadas para o id da biblioteca. Por isso o time da Cartethyia aparece na própria ficha dela.

## Órbitas

Com a camada **Órbitas** (arranjos Céu e Elementos; indisponível na Linha do tempo), o céu se move em dois níveis:

1. Cada constelação (ou aglomerado de elemento) **balança** alguns graus em volta da estrela-guia, como corpo rígido: a forma nunca muda, e ela não varre as vizinhas.
2. O céu inteiro gira em volta da **singularidade central** com **um único ângulo**, como um disco (uma volta a cada ~10 min). Com Kepler, cada raio na sua velocidade, as constelações de dentro alcançavam e atravessavam as de fora. A elipse da órbita acompanha o formato da tela. Em Elementos, com a camada Buraco negro, o próprio buraco negro vai para o centro.

O quanto o céu já girou fica salvo nas preferências (`orbit_s`): ao voltar ou reabrir o app, ele continua de onde parou.

Garantias:

- **Estrelas soltas** não têm órbita própria. Elas acompanham a constelação mais próxima, com o mesmo deslocamento, e não atravessam as vizinhas.
- Um **passe de separação** (até 4 iterações) garante que dois ícones nunca ocupem o mesmo lugar.
- Há uma **zona proibida** elíptica em volta da singularidade: nenhuma estrela fica em cima dela.
- **Câmera presa ao foco**: clicar numa constelação ou na busca centraliza a estrela onde ela está *agora* e segue a órbita. Arrastar, dar zoom com a roda ou enquadrar solta a câmera.
- A **convocação** (abrir a ficha) e a **volta** congelam as órbitas e miram a posição real da estrela.

## Buraco negro (camada)

Um buraco negro no canto, para tirar estrelas do caminho:

- **Arraste** uma estrela até ele para engolir. Ela entra em espiral, é esticada, e o buraco solta dois jatos.
- **Clique** numa estrela do disco para resgatar. **Duplo clique** no buraco ejeta todas, com onda de choque.
- Com ele ligado, as estrelas próximas sofrem uma **lente fraca** e um leve arrasto em volta dele.
- Passar o mouse acende os nomes de quem está no disco.
- **B** liga a lente gravitacional no cursor.
