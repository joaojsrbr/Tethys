<p align="center">
  <img src="docs/media/capa.webp" alt="TETHYS, com Carlotta, Changli, Yinlin, Jinhsi, Cantarella e Jiyan na frente da galáxia do app" width="100%">
</p>

<p align="center">
  Um arquivo de Wuthering Waves, com cada Resonator, arma, eco e inimigo do jogo.<br>
  Roda no Windows e no navegador, em português.
</p>

<p align="center">
  <a href="https://github.com/joaojsrbr/Tethys/releases/latest"><img src="docs/media/botao-baixar.png" alt="Baixar para Windows" height="44"></a>
  &nbsp;
  <a href="https://joaojsrbr.github.io/Tethys/"><img src="docs/media/botao-web.png" alt="Abrir na web" height="44"></a>
</p>

<p align="center">
  <a href="docs/media/tethys.mp4"><img src="docs/media/tethys.webp" alt="Vídeo de 55 segundos: os 63 Resonators, as armas, os ecos e os inimigos caem num buraco negro que vira o Céu do Tethys; depois vêm a ficha de Jinhsi, os guias, Builds, Equipes, o pity, o plano de farm e a rotação ao vivo" width="100%"></a>
  <br>
  <sub><a href="docs/media/tethys.mp4">Ver em tela cheia</a> · <a href="docs/CHANGELOG.md">O que mudou na última versão</a></sub>
</p>

## O que dá para fazer

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/media/ceu.webp" alt="A galáxia do Céu do Tethys, com um braço para cada elemento" width="100%">
      <p><b>Ver quem joga com quem.</b> Cada Resonator é uma estrela, e as linhas vêm dos times dos guias. Dá para arrumar o céu por constelação, elemento, estreia ou pelas suas convocações.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/media/ficha.webp" alt="Jinhsi no nível 90, com HP, ATQ, DEF e as habilidades" width="100%">
      <p><b>Conhecer cada pessoa.</b> Habilidades, sequências, histórias, vozes e atributos do nível 1 ao 90.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/media/guias.webp" alt="Seis guias de Jinhsi em ordem de curtidas, com o time do guia escolhido ao lado" width="100%">
      <p><b>Escolher um guia.</b> São mais de 500, da plataforma oficial da Kuro. O mais curtido vem selecionado. Trocar de guia troca o time, os ecos, as armas e a ordem das habilidades.</p>
    </td>
    <td valign="top">
      <img src="docs/media/builds.webp" alt="Cinco ecos encaixados, com a sonata Luz Celestial completa e as metas do guia" width="100%">
      <p><b>Montar a build.</b> Builds parte do guia e segue o sistema do jogo: custo, sonata, atributo principal, sub-atributos e nível. Ela mostra quanto falta para a meta.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/media/equipes.webp" alt="Jiyan, Mortefi e Guardiã da Costa lado a lado" width="100%">
      <p><b>Montar o time.</b> Equipes monta times com quem você tem, a partir dos mesmos guias.</p>
    </td>
    <td valign="top">
      <img src="docs/media/pity.webp" alt="Pity em 56 de 80 com Suoming obtida, num histórico de exemplo" width="100%">
      <p><b>Contar o pity.</b> O app lê o histórico de convocações do jogo, soma o que já tinha guardado e calcula o pity de cada banner.</p>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/media/farm.webp" alt="Os materiais que Jinhsi pede do nível 1 ao 90, com as quantidades" width="100%">
      <p><b>Planejar o farm.</b> Marque o nível de agora e o que você quer. O plano soma os materiais que faltam.</p>
    </td>
    <td valign="top">
      <img src="docs/media/rotacao.webp" alt="Teclado, mouse e linha do tempo da Rotação ao vivo" width="100%">
      <p><b>Rever a rotação.</b> Só no Windows: um painel sobre o jogo mostra os botões que você aperta, grava a luta e compara com uma rotação alvo.</p>
    </td>
  </tr>
</table>

## Instalar

Em [Releases](https://github.com/joaojsrbr/Tethys/releases/latest) há dois arquivos:

| Arquivo | Para quem |
|---|---|
| `-setup.exe` | Instala só para você, sem pedir administrador. |
| `-portable.zip` | Roda de qualquer pasta e guarda os dados ao lado do programa. |

O executável não é assinado, então o Windows pode mostrar um aviso na primeira vez. Nos dois casos, o app avisa quando sai uma versão nova e se atualiza com um clique.

Na primeira abertura, o app baixa a biblioteca. Depois disso, ela abre sem internet.

## De onde vêm os dados

O app não traz dado do jogo embutido. Ele sincroniza de [fontes públicas](docs/DATA_SOURCES.md) e guarda tudo no seu computador. Quando uma fonte não tem a informação, a tela diz isso em vez de estimar.

Favoritos, planos e convocações ficam num arquivo separado, o `conta.db`. Ele fica na sua máquina, e você pode apagar a biblioteca sem perder nada dele.

## Compilar

Você precisa do Rust. O Node é opcional e só serve para os atalhos.

```powershell
cargo run -p tethys-app
```

Com o Node, `npm run dev` recompila e reabre o app a cada arquivo salvo. Os outros comandos estão em [docs/BUILD.md](docs/BUILD.md), e a versão web em [docs/WEB.md](docs/WEB.md).

| Para | Leia |
|---|---|
| entender o código | [Arquitetura](docs/ARCHITECTURE.md) |
| compilar e publicar | [Build e release](docs/BUILD.md) |
| mexer no Céu | [Céu do Tethys](docs/SKY.md) |
| mexer na interface | [Direção visual](docs/DESIGN_DIRECTION.md) e [padrão de acabamento](docs/DESIGN_QUALITY.md) |
| saber o que falta | [Estado do projeto](docs/PROGRESS.md) |

---

<p align="center"><sub>Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games.</sub></p>
