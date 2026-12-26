<p align="center">
  <img src="docs/media/capa.webp" alt="TETHYS, com Carlotta, Changli, Yinlin, Jinhsi, Cantarella e Jiyan na frente da galáxia do app" width="100%">
</p>

<h3 align="center">Wuthering Waves num app só, em português.</h3>

<p align="center">
  Consulte qualquer Resonator, arma, eco ou inimigo. Monte a build e o time a partir dos guias.<br>
  Conte o pity e saiba o que falta farmar.
</p>

<p align="center">
  <a href="https://github.com/joaojsrbr/Tethys/releases/latest"><img src="docs/media/botao-baixar.png" alt="Baixar para Windows" height="44"></a>
  &nbsp;
  <a href="https://joaojsrbr.github.io/Tethys/"><img src="docs/media/botao-web.png" alt="Abrir na web" height="44"></a>
</p>

<p align="center">
  <sub>Grátis e de código aberto · <a href="docs/CHANGELOG.md">O que mudou na última versão</a></sub>
</p>

<p align="center">
  <a href="https://joaojsrbr.github.io/Tethys/#resonator/jinhsi"><img src="docs/media/tela-ficha.webp" alt="A ficha de Jinhsi no app, com a arte dela ao fundo, o elemento, a arma, as funções em combate e as abas de atributos, habilidades e materiais" width="100%"></a>
</p>

<p align="center"><sub>As telas grandes desta página são do app de verdade. Clique numa delas para abrir no navegador, sem instalar.</sub></p>

## Conheça quem você joga

**A ficha** reúne habilidades, sequências, histórias, vozes, materiais e os atributos do nível 1 ao 90, com a cena da pessoa ao fundo.

**O Céu** mostra quem joga com quem. Cada Resonator é uma estrela, cada região é uma constelação, e as linhas vêm dos times dos guias. Dá para arrumar o céu também por elemento, estreia ou pelas suas convocações, ou ver todos numa galáxia.

<p align="center">
  <a href="https://joaojsrbr.github.io/Tethys/#ceu?modo=ceu"><img src="docs/media/tela-ceu.webp" alt="O Céu do Tethys em constelações: Huanglong no centro, em volta do buraco negro, ligada por linhas a Rinascita, Nova Federação, Mengzhou e Lahai-Roi" width="100%"></a>
</p>

## Monte a build e o time

**A Oficina** junta time, build e dano na mesma tela. Ela parte de um guia e segue as regras do jogo: custo, sonata, atributo principal, sub-atributos e nível. Em cima, o dano do time em 4 rotações e em 1, com a conta do jogo. Cada arma, eco e atributo diz quanto rende.

<p align="center">
  <a href="https://joaojsrbr.github.io/Tethys/#build/jinhsi"><img src="docs/media/tela-build.webp" alt="Jinhsi, Zhezhi e Guardiã da Costa na Oficina: o dano do time em 4 rotações e em 1, os cinco ecos com o quanto cada atributo rende, e os golpes" width="100%"></a>
</p>

**São mais de 500 guias** da plataforma oficial da Kuro, e o mais curtido vem escolhido. Trocar de guia troca o time, os ecos, as armas e a ordem das habilidades. Na vaga vazia, os colegas vêm na ordem dos guias, e os times mais fortes já medidos pela comunidade aparecem primeiro.

<p align="center">
  <img src="docs/media/guias.webp" alt="Seis guias de Jinhsi em ordem de curtidas, com o time do guia escolhido ao lado" width="410">
  <img src="docs/media/equipes.webp" alt="Os times medidos pela comunidade com Augusta, do maior dano ao menor, e os colegas que os guias citam" width="410">
</p>

## Planeje antes de gastar

**Convene e pity** lê o histórico de convocações do jogo, guarda tudo e calcula o pity de cada banner. **O plano de farm** soma os materiais que faltam entre o nível de agora e o que você quer.

<p align="center">
  <img src="docs/media/pity.webp" alt="Pity em 56 de 80 com Suoming obtida, num histórico de exemplo" width="410">
  <img src="docs/media/farm.webp" alt="Os materiais que Jinhsi pede do nível 1 ao 90, com as quantidades" width="410">
</p>

## Treine a rotação

Um painel por cima do jogo mostra os botões que você aperta, grava a luta e compara com a rotação que você quer fazer. **Só no Windows.** Ele pede administrador, porque o jogo também roda assim, e só lê os comandos do jogo.

<p align="center">
  <img src="docs/media/rotacao.webp" alt="Rotação ao vivo: teclado, mouse e a linha do tempo com o intervalo entre cada comando" width="100%">
</p>

## Instalar

**Sem instalar:** [abra no navegador](https://joaojsrbr.github.io/Tethys/).

**No Windows:** baixe um dos dois arquivos em [Releases](https://github.com/joaojsrbr/Tethys/releases/latest).

| Arquivo | Para quem |
|---|---|
| `-setup.exe` | Instala só para você, sem pedir administrador. |
| `-portable.zip` | Roda de qualquer pasta e guarda os dados ao lado do programa. |

- **Aviso do Windows:** o executável não é assinado, então pode aparecer um aviso na primeira vez.
- **Primeira abertura:** o app baixa a biblioteca. Depois disso, ela abre sem internet.
- **Versão nova:** o app avisa e se atualiza com um clique.

## Seus dados

- **Nada inventado.** O app sincroniza de [fontes públicas](docs/DATA_SOURCES.md). Quando uma fonte não tem a informação, a tela diz isso em vez de estimar.
- **Tudo com você.** Favoritos, planos e convocações ficam no seu computador (na web, no seu navegador), num arquivo separado, o `conta.db`. Apagar a biblioteca não mexe nele.

## Para quem programa

O app é feito em Rust. Com o Rust instalado, ele compila e abre com:

```powershell
cargo run -p tethys-app
```

Comece pela [arquitetura](docs/ARCHITECTURE.md) e pelas [regras do projeto](CLAUDE.md). Depois, conforme o que for mexer: [build e release](docs/BUILD.md), [versão web](docs/WEB.md), [Céu](docs/SKY.md), [direção visual](docs/DESIGN_DIRECTION.md), [padrão de acabamento](docs/DESIGN_QUALITY.md) e [o que falta](docs/PROGRESS.md).

---

O código é livre, com a [licença MIT](LICENSE). Ela não cobre o nome, a arte e os dados do jogo, nem as fontes e os ícones de terceiros, que têm as próprias licenças.

<p align="center"><sub>Projeto de fã, sem afiliação com a Kuro Games. Wuthering Waves e seus materiais pertencem à Kuro Games.</sub></p>
