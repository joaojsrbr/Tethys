# Instruções do Projeto TETHYS (Gemini CLI)

Este arquivo define as diretrizes operacionais e as skills configuradas no escopo do workspace deste projeto.

---

## Skills do projeto

- **`frontend-design`**: Use a skill `frontend-design` sempre que a tarefa envolver criar ou refatorar telas, componentes, layouts, estilos, tipografia, cores, animações ou qualquer interface. Evite visual genérico de IA (gradientes roxos padrão, layouts clichê, fontes padrão) e escolha uma direção estética clara e intencional.
- **`lucian-uxui`**: Use a skill `lucian-uxui` para integrar e adaptar elementos interativos, componentes e seções do catálogo **Lucian UX/UI Prompt** (lucianlabs.dev/uxui-prompt), garantindo transições táteis, física de spring, microinterações refinadas, tokens `--ux-*`, e acessibilidade rigorosa.
- **`grill-me`**: Use a skill `grill-me` quando eu trouxer uma ideia, plano, feature ou decisão de arquitetura ainda não totalmente definida. Antes de escrever código, me entreviste uma pergunta por vez, percorrendo cada decisão e suas ramificações, até chegarmos a um entendimento compartilhado. Se uma pergunta puder ser respondida lendo o código do projeto, leia o código em vez de me perguntar.
- **`grilling`**: Motor de sustentação da skill `grill-me`, responsável por conduzir a entrevista de aprofundamento e teste de estresse das premissas.
- **`brainstorming`**: Use a skill `brainstorming` no começo de trabalhos criativos, para transformar ideias vagas em um design aprovado antes de implementar. Ordem natural: `brainstorming`, depois `grill-me`, depois implementação.
- **Regra de início de feature**: Não comece a implementar uma feature nova sem antes passar pelo `grill-me`, a menos que eu diga explicitamente para pular essa etapa.
- **Exceções**: Para tarefas simples e pontuais (corrigir um bug, ajustar um texto), não é necessário acionar as skills.
