# Fontes da interface

Baixadas do Google Fonts em 2026-12-07 e embutidas no binário (`include_bytes!`). São recursos da interface, não dados do jogo.

| Arquivo | Família | Uso |
|---|---|---|
| `Inter-Regular.ttf` | Inter 400 | texto da interface |
| `Inter-SemiBold.ttf` | Inter 600 | ênfase, nomes |
| `JetBrainsMono-Regular.ttf` | JetBrains Mono 400 | números, IDs, multiplicadores |
| `Newsreader-Regular.ttf` | Newsreader 400 | lore e histórias |
| `Sora-SemiBold.ttf` | Sora 600 | **não é carregada** (`theme::install_fonts` não a usa); os títulos são Inter SemiBold |

Todas sob a **SIL Open Font License 1.1** (https://openfontlicense.org).

Os ícones da interface são outra fonte, o recorte do Lucide em `../icons`. A fonte de símbolos do Windows (`seguisym.ttf`) fica só como reserva para símbolos dentro do texto, como o ★ da raridade.
