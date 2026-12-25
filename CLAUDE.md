# TETHYS

App de fã de Wuthering Waves em Rust (egui), para Windows e web. O código, a interface e os textos do
projeto são em português do Brasil. Onde fica cada coisa: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Pull request

Todo trabalho termina em **um** pull request, e quem aceita é a pessoa dona do repositório.

1. **Antes de começar,** veja se já há PR aberto: `npm run fila`. Se há um esperando, o que é
   continuação entra nele, com mais um commit. Não abra outro.
2. **Trabalhe numa branch** saída do `main` atualizado: `git switch -c feat/nome-curto origin/main`.
   Nunca faça push no `main`, nem crie tag, nem aceite o próprio PR, nem ligue merge automático.
3. **Um PR, um assunto.** Dois assuntos no mesmo dia são dois PRs em sequência: o segundo fica em
   rascunho até o primeiro entrar. Se um precisa do outro, escreva `Depende de #12` no texto.
4. **Confira** antes de abrir:
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - se mexeu em algo que a web usa, o clippy dela (comando em [web.yml](.github/workflows/web.yml))
   - se mexeu na interface, o [padrão de acabamento](docs/DESIGN_QUALITY.md), com a tela aberta
5. **Preencha o modelo:** o que muda, como conferir (e o que não foi conferido) e o que acontece ao
   aceitar. Uma frase curta por item.
6. **Rascunho** até estar tudo verde e pronto para aceitar.

As etiquetas saem sozinhas: `aceitar agora` em um PR só, `esperar` nos outros, `publica versão` em
quem gera release.

## Versão

Aceitar um PR com número novo publica a versão: o CI cria a tag e o Release. Para isso, na branch:
`npm run versao -- subir patch "Título"` (`patch` para correção, `minor` para novidade).

Mudança que a pessoa que usa o app nota entra no `docs/CHANGELOG.md`, em `[Não lançado]`, mesmo sem
versão nova. Detalhes em [docs/BUILD.md](docs/BUILD.md).

## O que não muda

- **Dado do jogo nunca é inventado.** Vem das fontes de [docs/DATA_SOURCES.md](docs/DATA_SOURCES.md).
  Sem a informação, a tela diz que não tem.
- **Fora do git:** `.env`, chaves, `data/app`, `dist/`, `target/`, `logos/` e arte do jogo.
- **`npm run dev` pode estar aberto.** Não feche o `tethys.exe` para compilar.
- **Interface:** ícones do Lucide centralizados, sem brilho decorativo, sem faixa colorida em card.
  Tem de funcionar em 390 px, na web e com "Reduzir movimento".
