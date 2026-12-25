# Ateliê

Skill de design para o [Claude Code](https://claude.com/claude-code), em português do Brasil. Ela junta
cinco especialistas e um método para ter ideias, e chama só o que o trabalho pede.

As regras dos especialistas se contradizem. Usar todas de uma vez dá um resultado médio, então aqui o
tipo de trabalho escolhe quem manda:

| O trabalho | Quem manda |
|---|---|
| Feature ou tela nova de app | Ideia |
| Página que precisa converter | AI Design |
| Página que precisa impressionar | Awwwards |
| Mexer no que já existe, seguir uma referência, levar o protótipo ao app | Garden |
| Movimento | Emil |
| Nota ou crítica | Review |

## Instalar

No Windows (PowerShell):

```powershell
git clone https://github.com/joaojsrbr/atelie "$HOME\.claude\skills\atelie"
```

No macOS e no Linux:

```sh
git clone https://github.com/joaojsrbr/atelie ~/.claude/skills/atelie
```

Abra uma sessão nova do Claude Code depois de instalar. O sorteio de ideias precisa do Node.js.

## Usar

```text
/atelie tela de estatísticas do meu app
/atelie só ideias para a página inicial
/atelie direto deixa esse formulário mais claro
/atelie só parecer dessa tela
```

- `só ideias`: para antes de construir.
- `direto`: não para para mostrar a direção.
- `só parecer`: dá nota e consertos, sem editar nada.
- `com júri`: um subagente novo dá a nota sem saber a intenção.

## O gosto

A skill anota o que você aprova e recusa e consulta isso antes de cada trabalho. O que vale sempre fica
em `gosto.md`, e o que é de um projeto só, em `gosto/<projeto>.md`. Os dois ficam na sua máquina, fora do
git. O `gosto.modelo.md` é o ponto de partida.

## Arquivos

- `SKILL.md`: a tabela de quem manda e o passo a passo
- `referencias/`: um arquivo por especialista, mais as lentes de ideia e os sinais de design genérico
- `referencias/egui.md`: como levar movimento e acabamento para apps em Rust com egui
- `scripts/sortear.mjs`: sorteia pessoas, restrições e domínios para abrir ideias
- `testes/`: pedidos de exemplo e o que a skill deve decidir em cada um

## Testar uma mudança

```sh
node testes/rodar.mjs --conferir
node testes/rodar.mjs
```

O primeiro confere links, pesos e tamanhos, sem custo. O segundo manda os pedidos de
`testes/casos.json` ao Claude Code e compara as decisões; ele gasta uso da sua conta. Precisa do
Node.js 18 ou mais novo e do comando `claude` conectado.

## Créditos e licença

[MIT](LICENSE). As fontes estão em [referencias/fontes.md](referencias/fontes.md), e os avisos delas em
[AVISOS-DE-TERCEIROS.md](AVISOS-DE-TERCEIROS.md).
