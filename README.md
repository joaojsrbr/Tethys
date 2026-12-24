# TETHYS

Um arquivo de Wuthering Waves, com cada Resonator, arma, eco e inimigo do jogo. Roda no Windows e no navegador, em português.

[![O Céu do Tethys vira galáxia, o zoom entra em Jinhsi, a ficha mostra os guias da comunidade e a build é montada em Builds](docs/media/tethys.webp)](docs/media/tethys.mp4)

**[Baixar para Windows](https://github.com/joaojsrbr/Tethys/releases/latest)** · **[Abrir na web](https://joaojsrbr.github.io/Tethys/)** · [O que mudou](docs/CHANGELOG.md)

## Instalar

Em [Releases](https://github.com/joaojsrbr/Tethys/releases/latest) há dois arquivos:

- **`-setup.exe`** instala só para você, sem pedir administrador.
- **`-portable.zip`** roda de qualquer pasta e guarda os dados ao lado do programa.

O executável não é assinado, então o Windows pode mostrar um aviso na primeira vez. Nos dois casos, o app avisa quando sai uma versão nova e se atualiza com um clique.

Na primeira abertura, o app baixa a biblioteca. Depois disso, ela abre sem internet.

## O que dá para fazer

- **Ver quem joga com quem.** No Céu do Tethys, cada Resonator é uma estrela. As linhas entre elas vêm dos times dos guias. O zoom vai do mapa inteiro até as habilidades de uma pessoa.
- **Escolher um guia.** A ficha de cada Resonator traz os guias da plataforma oficial da Kuro, mais de 500 no total. O mais curtido vem selecionado. Trocar de guia troca o time, os ecos, as armas e a ordem das habilidades.
- **Montar a build.** Builds parte do guia e segue o sistema do jogo: custo, sonata, atributo principal, sub-atributos e nível. Ela mostra quanto falta para a meta do guia.
- **Montar o time.** Equipes monta times com quem você tem, a partir dos mesmos guias.
- **Contar o pity.** O app lê o histórico de convocações do jogo, soma o que já tinha guardado e calcula o pity de cada banner.
- **Planejar o farm.** Marque o nível de agora e o que você quer. O plano soma os materiais que faltam.
- **Rever a rotação.** Só no Windows: um painel sobre o jogo mostra os botões que você aperta, grava a luta e compara com uma rotação alvo.

## De onde vêm os dados

O app não traz dado do jogo embutido. Ele sincroniza de fontes públicas e guarda tudo no seu computador. Quando uma fonte não tem a informação, a tela diz isso em vez de estimar.

A lista de fontes está em [docs/DATA_SOURCES.md](docs/DATA_SOURCES.md). Favoritos, planos e convocações ficam num arquivo separado, o `conta.db`. Ele fica na sua máquina, e você pode apagar a biblioteca sem perder nada dele.

## Compilar

Você precisa do Rust. O Node é opcional e só serve para os atalhos.

```powershell
cargo run -p tethys-app
```

Com o Node, `npm run dev` recompila e reabre o app a cada arquivo salvo. Os outros comandos estão em [docs/BUILD.md](docs/BUILD.md), e a versão web em [docs/WEB.md](docs/WEB.md).

## Documentação

| Para | Leia |
|---|---|
| entender o código | [Arquitetura](docs/ARCHITECTURE.md) |
| compilar e publicar | [Build e release](docs/BUILD.md) |
| mexer no Céu | [Céu do Tethys](docs/SKY.md) |
| mexer na interface | [Direção visual](docs/DESIGN_DIRECTION.md) e [padrão de acabamento](docs/DESIGN_QUALITY.md) |
| saber o que falta | [Estado do projeto](docs/PROGRESS.md) |

## Aviso

Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games.
