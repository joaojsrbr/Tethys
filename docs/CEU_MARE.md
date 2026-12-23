# Maré: o mar embaixo do Céu

> **Proposta v2, esperando aprovação** (2026-12-23). Nada daqui foi implementado.
> Referência enviada: [log de convocações de @coffee_echo_ww](https://x.com/coffee_echo_ww/status/2135395838184894524).
> O que mudou da v1 está no fim.

## A ideia

Tethys é uma deusa do mar, *Tethys' Deep* é um lugar do jogo, e o app só tem o céu.

**O céu mostra quem existe. O mar mostra o que cada um te custou.** Convocar é mergulhar: cada
tiro desce um metro, o fundo do mar é o pity máximo, e a 5★ te traz de volta à tona. Quem você
encontrou sai da água com o retrato.

A pergunta que ela responde: **quanto me custou cada Resonator, de verdade?**

```
                    ╭──── 135 ────╮                    ╭─ 75 ─╮
                 ★                 ★         ★         ★      ★
                ╱ ╲               ╱ ╲       ╱ ╲       ╱ ╲    ╱ ╲
               ╱Lin╲             ╱Suo╲     ╱Lil╲     ╱Jia╲  ╱Anna
 ─────────────╱ gy. ╲───────────╱ming ╲───╱  y  ╲───╱ nxin╲╱     ╲──  superfície
 ╲            ╱╲               ╱╲         ╱╲         ╱ ╲ 2 ╱
   ╲        ╱    ╲           ╱    ╲     ╱    ╲     ╱
     ╲    ╱        ╲       ╱        ╲ ╱        ╲ ╱
       67             68             70         73
 · · · · · · · · · · · · · · · · · · · · · · · · · · · · · · · · ·  80, o fundo
```

São números seus. A Anna veio em 2 tiros, mas **garantida** pelo 50/50 que você perdeu com a
Jianxin, em 73. O arco liga as duas e soma: ela custou **75**. O vídeo de referência não mostra
isso, e é a informação que mais importa para quem planeja o próximo banner.

## Como se lê

Cada medida aparece num lugar só:

| O que se vê | O que mede |
|---|---|
| **Profundidade** do mergulho | Tiros desde a última 5★. Uma régua só, com o fundo no pity máximo do banner |
| **Bolhas** na descida | Cada 4★, na profundidade em que veio |
| **Retrato** fora d'água | A 5★ que terminou o mergulho |
| **Altura do salto** | Mergulho raso salta mais alto. É ênfase, não régua: o menor salto já mostra o rosto inteiro |
| **Rachadura** no retrato | 50/50 perdido, o mesmo sinal que as crateras do Céu já usam |
| **Arco** entre dois retratos | A perda que garantiu a próxima, com a soma dos tiros |
| **Descida pontilhada** | Começo do histórico: pode ter havido tiros antes dele |
| **Mergulho aberto** à direita | O seu pity de agora |

- **O retrato é um cometa:** a estrela do mapa na ponta e a arte na cauda, que alarga até a água.
- **Tamanho mínimo garantido.** Das suas 14 5★ de personagem, 10 custaram entre 67 e 74 tiros.
  Com a altura proporcional à sorte, quase todos os retratos ficariam minúsculos.
- **Um banner por vez.** Cada banner tem o próprio pity, e misturar as linhas embaralha a leitura.
  Abre no de personagem; trocar de banner troca o mar, com transição.
- **Mergulhos curtos ganham largura mínima**, para dois retratos seguidos não se cobrirem. O
  comprimento horizontal não é medida; as datas ficam escritas na superfície.
- **Cópias** aparecem de novo, com S1, S2… A estrela que você clica é a mesma do mapa.
- **Quem você não tem** continua no céu, acima, apagado.

## Os três momentos

### 1. Descer do céu ao mar

Ao escolher Convocações (tecla 4), o horizonte sobe, as estrelas que você tem caem cada uma no seu
ponto e fazem um anel na água. As outras ficam no céu. Esc faz o caminho inverso.

### 2. A 5★ vem à tona

- **Importou e veio 5★?** O app oferece "Ver o que veio" e mostra **só o mergulho novo**. É a parte
  mais forte do recurso, porque acontece com você no dia.
- **Reviver** toca a história toda: o contador corre, a luz some conforme desce e a 5★ rompe a
  superfície com o retrato. Cada mergulho dura de 1 a 3 s, conforme a profundidade. Seus 12
  mergulhos dão uns 35 s. Dá para pausar, pular e acelerar.
- **Clicar num retrato** toca só o mergulho dele.
- **Reduzir movimento:** tudo aparece pronto, sem queda nem luz.

### 3. Onde você está agora

O mergulho aberto mostra a profundidade atual e se a próxima é garantida ou 50/50. Uma marca
mostra **até onde a sua Astrite leva**, com o saldo do planejador. Se ela passa do fundo, a próxima
5★ está coberta. Sem chance estimada e sem previsão de sorte.

## Mexer

- Arrastar ou rolar anda no tempo; Ctrl + roda aproxima; ← → pulam de 5★ em 5★.
- Mouse num retrato: data, custo, soma com a perda anterior, 50/50 e os 4★ do mergulho.
- Clique seleciona, Enter abre a ficha, Esc sobe para o céu.
- Embaixo, o perfil do mar inteiro numa faixa fina. Arrastar nela navega.
- **Salvar imagem:** o trecho visível em PNG, sem controles e sem o número da conta.

## Sem histórico

Muita gente que abre a web nunca importou nada, então o recurso não pode ser uma tela vazia:

- **Sem importação:** o mar mostra as estreias da agenda de banners, cada 5★ saindo da água na sua
  data, sem mergulho. A frase diz o que falta: "Importe o histórico para ver quanto custou."
- **Com tiros e sem 5★:** só o mergulho aberto.
- **Arte que faltou no sync:** cauda na cor do elemento, com o nome.
- **Celular:** o mesmo mar, com o dedo.

## O que sai

- **A espiral** (`galaxy.rs`, 640 linhas). Ela mostra quando você convocou; a data continua na
  Maré, e o volume por período continua em Convene → Linha do tempo.
- **"Reviver convocações" com meteoros.** As crateras no Céu ficam.

## Como fica no código

- Novo `views/sky/tide.rs` no lugar de `galaxy.rs`. O cálculo dos mergulhos fica separado do
  desenho e é testado com um histórico de exemplo: custo, soma com a perda, começo desconhecido e
  banner sem 5★.
- `convene::pool_stats` já dá custo, 50/50, garantia e pity. O planejador já dá o saldo. O aviso de
  importação parte de `new_in_last_import`, que hoje conta os tiros e não diz quais são.
- Links antigos do modo Convocações passam a abrir a Maré.
- A água é um shader no `gpu.rs`. Sem GPU, vira linhas simples com os mesmos dados.

## Riscos

| Risco | Como evito |
|---|---|
| A água virar enfeite | A linha do mergulho é o gráfico. A água em volta quase não se mexe e fica parada fora de foco |
| O corte esconder o rosto | Testo o formato com todos os Resonators antes de fechar |
| Ficar ilegível com muitas 5★ | Testo com 100 mergulhos, e de longe os retratos viram só estrelas |
| Pesar | O F3 antes e depois. O Céu usa cerca de 1 ms por quadro; o limite é 2 ms |

## Ordem

1. **O mar parado, com os seus dados.** Mergulhos, retratos, arcos, mouse e navegação.
   **Paro aqui para você ver no app.** Só sigo se você ler a sua história sem precisar de legenda.
2. **A 5★ vem à tona:** Reviver, importação nova e imagem.
3. **Descer do céu ao mar** e a marca da Astrite.

A espiral só é apagada no fim da etapa 1, com a sua aprovação.

A etapa 1 mexe em arquivos do Céu que têm mudanças abertas de outra sessão (`sky.rs`, `canvas.rs`,
`feats.rs`, `hud.rs`, `astrolabe.rs`). Começa depois que elas forem commitadas.

## Fora deste plano

- **O Céu respira** (menos painéis cobrindo o mapa e as 17 camadas num lugar só). Continua valendo,
  mas não depende da Maré e merece um plano próprio.
- **Som e exportar vídeo.** Pedem bibliotecas novas. Só depois da Maré pronta.

## O que mudou da v1

| v1 | Problema | v2 |
|---|---|---|
| Onda = custo, cometa = quanto faltava para 80 | Um em cima do outro somava sempre 80: o topo sairia reto | O custo é a profundidade; o retrato fica do outro lado da água |
| Altura do retrato só pela sorte | 10 dos seus 14 retratos ficariam minúsculos | Tamanho mínimo com o rosto inteiro |
| "Anna em 2 tiros" como sorte | Ela era garantida pela Jianxin perdida | O arco liga as duas e mostra 75 |
| Reflexo partido no 50/50 perdido | Disputava o lugar da água com o resto | Rachadura, que o Céu já usa |
| Vários banners em planos de fundo | Linhas se cruzando sem leitura | Um banner por vez |
| Mar vazio sem importação | A maioria na web veria nada | Estreias da agenda |
| Banners futuros no horizonte | A agenda atual não traz nenhum | Cortado |
| Cinco partes, com a limpeza do Céu junto | Grande demais para aprovar de uma vez | Três etapas, com parada na primeira |
