# Diário de Alterações (Changelog do Projeto TETHYS)

Todas as alterações notáveis no escopo, arquitetura e especificações do projeto são documentadas neste arquivo.

---

## [Não lançado]

### Adicionado
- **Histórico, a luta com o vídeo:** quem gravou a tela vê o vídeo e os comandos juntos, com som. Se foi o OBS que gravou, o app acha o vídeo e acerta o tempo sozinho. Senão, escolha o arquivo ou solte ele na tela. Pausar, pular e mudar a velocidade valem para os dois.
- **Histórico, a receita:** cada volta escrita como uma lista, uma linha por entrada em campo, com os comandos na ordem, quantos golpes e quanto segurou. Clique num comando para ver o momento. Toma o lugar de "Voltas".
- **Rotação ao vivo no OBS:** para live e para gravação. Em Rotação ao vivo › No OBS, ligue e arraste o arquivo para dentro do OBS: o overlay entra com fundo transparente, no mesmo lugar do jogo. Continua no OBS mesmo escondido no jogo, e um exemplo ajuda a acertar o lugar.
- **Rotação ao vivo, segurar conta:** segurar o ataque, a habilidade ou a liberação aparece com esse nome, e a barra cresce enquanto o dedo está no botão.
- **Rotação alvo, passo segurado:** escolha por quantos segundos segurar. No jogo, o passo enche enquanto você segura e só fecha no tempo certo. Ao montar, o app mostra o que o texto do jogo diz sobre segurar aquele botão com aquela pessoa.
- **Histórico, usos e toques separados:** apertar a Liberação várias vezes até sair conta como um uso. Os toques e as vezes em que você segurou aparecem ao lado.

### Mudado
- **Trilho no tempo certo:** cada comando fica no instante em que foi apertado. Os ataques têm a própria linha, e o que você está apertando fica sempre no "agora".
- **Rotação alvo feita de uma luta ficou mais curta:** toques repetidos viram um passo só.

### Corrigido
- **Ataque que ficava para trás** no trilho e na lista enquanto você ainda apertava o botão.
- **Histórico, lista de lutas:** com a luta ao lado, só a primeira aparecia, e as outras ficavam escondidas na rolagem.
- **Oficina, Echo fora do círculo:** o busto de uns 45 Echoes terminava numa linha reta dentro do círculo. Agora é o círculo que corta, e a ponta das armas não passa mais do aro.
- **Galáxia, rostos em pé:** cada rosto girava conforme o lugar da estrela, e muitos apareciam deitados ou de ponta-cabeça.

## [0.8.0 · 2027-01-01] — Busca que responde e farm por parada

### Adicionado
- **Ficha, o que falta para ter a pessoa:** quem você ainda não tem ganha uma faixa com os tiros no pior caso (contando o seu pity), os materiais e a build do guia. Cada parte abre a tela dela. A faixa também diz quando a pessoa está em banner. "Já tenho" tira a faixa.
- **Busca que responde (Ctrl+K):** o resultado escolhido mostra ao lado a arte e o que importa: com quem a pessoa combina, o efeito da arma ou da Sonata, a que o inimigo resiste. Dali mesmo você põe no time, no plano de farm ou abre na Oficina.
- **Materiais na busca,** com onde conseguir e quem usa.
- **Busca por característica:** "espada criogênico" acha quem é dos dois. Uma tecla errada no nome não atrapalha.
- **Plano de farm, aonde ir:** os materiais aparecem por parada, com o chefe, o domínio ou o inimigo que deixa cada um. A dica de qualquer material também diz onde conseguir. Precisa sincronizar uma vez.
- **Inimigos, o Echo de cada um:** a ficha do inimigo mostra o Echo que ele deixa, com o custo e as Sonatas, e a do Echo leva ao inimigo.
- **Oficina, escolher o inimigo:** o app avisa quando ele resiste ao dano do seu time e quanto do dano é esse. O jogo diz a que elemento ele resiste, mas não quanto, então a conta não muda sozinha.
- **Ficha, o que dizem da pessoa:** no fim da página, quem fala dela e o quê. Um clique abre a fala no Arquivo.
- **Tamanho da interface em Configurações**, além do Ctrl + e Ctrl −.
- **Escurecer quem eu não tenho, com botão:** desligue em Resonators ou na Coleção do Convene para ver todos acesos. Vale também na Oficina e na Rotação ao vivo, e o app lembra.

### Mudado
- **Barra de busca no meio do topo:** ela cresce e vira a busca, que não muda mais de tamanho a cada letra. Sem texto, mostra quem você abriu há pouco e as telas do app. No celular, ocupa a tela toda.
- **Plano de farm refeito:** em cima, quem está no plano e quanto falta a cada um; embaixo, uma lista curta de paradas para ir marcando. Clique numa pessoa para ver só o que é dela.
- **Filtros num botão, no celular:** em Resonators, Armas, Echoes e Inimigos a lista começa no alto da tela. O botão diz quantos filtros estão ligados.
- **Configurações em quatro seções:** aparência, dados do jogo, conta e pasta, atualizações. Exportar e importar a conta e trocar a pasta saíram de Fontes de dados e vieram para cá.
- **App esquecido aberto não gasta mais:** depois de um minuto sem ninguém mexer, as cenas animadas freiam e param, e voltam de onde estavam no primeiro toque. Parado, o uso do processador cai a zero. No Céu, que se apresenta sozinho, isso leva dez minutos.
- **Inimigos, a ficha abre por cima:** a grade não muda mais de lugar debaixo do clique, e os elementos têm as mesmas cores dos Echoes.
- **Vitrine, a parte de cada pessoa no dano** conta os golpes dela, como na Oficina. Antes, os dois números não batiam.
- **Rotação ao vivo já abre com o seu time da Oficina** se você nunca escolheu outro.
- **Convene sem banner aberto mostra o último grupo que fechou,** em vez de meia tela vazia.

### Corrigido
- **Textos um por cima do outro:** os cards de pity do Convene, as etiquetas "novo" do Céu, o nome de quem está aberto no celular e a chave de gravar as lutas.
- **Armas cortadas reto:** a imagem de metade das armas termina na borda do arquivo. Agora ela some aos poucos nesse lado.
- **Nomes técnicos nas listas:** 14 ecos e um inimigo sem nome no jogo saíram. Eco sem imagem em nenhuma fonte diz isso.
- **Vitrine da Camellya:** o rosto não fica mais atrás do nome.
- **Echoes, elemento certo:** mais da metade dos ecos aparecia com o elemento errado ("Lobo-praga Gélido" era Fotônico). O ícone, o filtro, a ficha e a busca agora seguem o dano que a habilidade causa. Não precisa sincronizar de novo.

## [0.7.0 · 2026-12-31] — Arquivo, ecos por imagem e cenas nítidas

### Adicionado
- **Oficina, importar ecos do Discord:** a imagem que o bot da Kuro faz com `/create` vira os cinco ecos da build, com sonata, atributo principal, nível e sorteios. Se quiser, vêm também a arma e os níveis. Escolha o arquivo, solte na janela ou cole com Ctrl+V. Você confere antes de trocar, e o que não ficou claro na imagem aparece marcado. O cartão precisa estar em inglês, e a imagem não sai do aparelho.
- **Oficina, limpar os ecos:** um botão tira os cinco ecos da build e deixa a arma e os níveis. Dá para desfazer.
- **Arquivo, a história do jogo pela voz de quem a conta:** escolha uma pessoa, um lugar, um grupo ou um termo e ouça o que cada Resonator diz dele. A cena animada de quem fala ocupa a tela inteira, e a próxima voz abre em círculo de onde você clicou.
- **Nomes que levam a outros assuntos:** clique num nome sublinhado dentro da fala. Quando os dois falam um do outro, um botão mostra a resposta. "Fala de…" abre o texto inteiro na ficha.
- **Régua por versão ou por lugar:** mostra quem fala do assunto e quando chegou ao jogo. As setas ← e → passam as vozes, e / abre a busca. A busca geral também acha os assuntos.

### Mudado
- **Cenas animadas nítidas no Windows:** com a cena grande na tela, o app baixa a imagem original, com o dobro da definição em cada direção, e troca a reduzida sem corte. Cada pessoa baixa uma vez, de 18 a 43 MB. Dá para desligar em Configurações, em "Cenas em alta definição". Na web, fica como antes.
- **O Arquivo entra no lugar de Facções, Regiões, Linha do tempo e Glossário**, que estavam no menu como "em breve".
- **Web, menos memória ao abrir:** a página lê a biblioteca em pedaços, em vez de copiá-la inteira várias vezes.
- **Web, imagens fora da memória:** elas ficam no armazenamento do navegador, e só as da tela aberta são lidas. Quem já usa a página é convertido ao abrir, sem baixar de novo.
- **Vitrine, destaque no dano de 1 rotação:** é o número grande do cartão, como na Oficina. O de 4 rotações fica menor, ao lado. No Trio, o dano de cada pessoa também passa a ser o de uma rotação.
- **Menos gasto com o app parado:** na ficha, no Arquivo, na Oficina e na Galáxia, a animação anda a 30 quadros por segundo quando ninguém mexe, e volta a 60 no primeiro movimento.
- **Ficha mais leve:** só as seções que aparecem na tela são montadas, então ela abre com menos tranco e rola mais solta, principalmente na web.
- **Convocações e Céu, avisos que param:** a marca de novidade, o próximo tiro e a etiqueta "novo" pulsam três vezes e ficam acesos, em vez de pulsar para sempre.

### Corrigido
- **Ficha, a barra de seções não some depois de um pulo** em aparelho lento.

## [0.6.1 · 2026-12-27] — Sincronização do Céu e pasta de dados

### Mudado
- **Tela inicial de sincronização e estado vazio do Céu do Tethys:** dois painéis centrados de mesma altura mostram o progresso em 3 etapas (`Fontes` → `Imagens` → `Banco local`), a constelação `Céu em montagem` ligada às 5 fontes reais e a fila ao vivo com o que cada fonte abastece.
- **Aviso de atualização pronta sem duplicação:** enquanto o cartão flutuante de atualização está aberto, o rodapé da barra lateral mantém o andamento do sync e recebe o aviso ao clicar em "Depois".

### Corrigido
- **Pasta de dados na versão portátil e instalada:** tanto o portátil quanto o instalador agora guardam os dados em `data\` dentro da própria pasta do executável (sem redirecionar para `%LOCALAPPDATA%\Tethys` nem herdar um `app.ron` global de `%APPDATA%\TETHYS` apontando para a pasta de desenvolvimento); `data\app` no repositório fica exclusivo do modo dev.
- **Linha divisória fora do card:** na tela de sincronização do Céu vazio, o traço acima da pasta local não vaza mais para fora da borda do painel.

## [0.6.0 · 2026-12-26] — Vitrine e o time principal

### Adicionado
- **Vitrine na Oficina:** o time ou a pessoa aberta vira um cartão para compartilhar, em quatro formatos (Deitado, Em pé, Quadrado e Trio). Dá para escolher o que aparece, enquadrar a cena, salvar ou copiar a imagem e salvar um GIF da cena animada.
- **Oficina no topo do menu, com o seu time principal:** os três retratos, a parte do dano de cada um e o dano por rotação ficam à vista em qualquer tela. Clique num retrato para abrir a build. A estrela na Oficina escolhe qual time é o principal.
- **Pôr no time sem sair da tela:** o botão está no card de Resonators e na ficha. O retrato vai até a vaga e o dano conta até o número novo. Com o time cheio, você escolhe quem sai, e dá para desfazer.
- **Resonators, dois filtros:** "No time" e "Combinam com" quem é o principal, pelos guias da Kuro.
- **Oficina, a ordem do time sai pronta:** quem carrega o dano fica em cima, com o número 1, e a rotação corre do 3 para o 1: cura, dano de apoio e dano principal. As setas mudam a ordem.
- **Oficina, a escolha do modo à vista:** quem tem dois modos (Hsin, Aemeath, Denia e outros) mostra os dois embaixo do nome. Sem escolher, vale o que combina com o time.
- **Oficina, dano pelas fórmulas ou pela planilha:** um botão troca entre a conta com a sua build e o que a comunidade mediu com o mesmo time.
- **Oficina, golpes que faltavam:** Ruptura de Sintonia, respostas de Sintonia com o Bônus de Ruptura, Hack e efeitos negativos (Clarão, Erosão, Esfoladura e outros). Para o Bônus de Ruptura de cada pessoa, sincronize a biblioteca uma vez.
- **Todas as fontes na tela Fontes de dados:** faltavam a agenda de banners, o histórico de convocações, as cenas animadas, os arquivos do jogo, o sorteio dos sub-atributos, a conta de dano e a wiki. Cada uma diz para que serve, de onde vem e o que trouxe.
- **Quando cada coisa chega:** as fontes ficam em três grupos: na sincronização, fora dela e o que já vem no app.

### Mudado
- **Oficina, o número grande é o de uma rotação:** é o mesmo que a planilha da comunidade publica. O das 4 rotações fica ao lado.
- **Oficina, a parte de cada pessoa conta só os golpes dela.** O que os bônus rendem nas colegas aparece na dica.
- **Oficina, sequências escritas para quase todos os Resonators**, com os golpes da ficha, a partir dos guias e da planilha.
- **Fontes de dados mostra o que cada fonte trouxe:** as armas recomendadas da Nanoka, os guias mais curtidos, os ecos por custo e os times de maior dano, com imagem. Clique para abrir a ficha, a lista ou a planilha.
- **Liga e desliga ali mesmo:** cada fonte tem a sua chave, diz o que some sem ela e avisa quando falta sincronizar para a escolha valer.
- **Sua conta e a pasta do app:** quantas convocações, Resonators, favoritos e planos você tem guardados, e o que ocupa espaço no disco.

### Corrigido
- **Oficina, bônus lidos errado ou deixados de fora:** o texto de armas, sonatas, habilidades e cadeias foi revisto, e a conta chega mais perto da planilha da comunidade.
- **Oficina, as constelações rendiam pouco:** muitas não entravam na conta ou caíam no golpe errado. Do S1 ao S6, o ganho agora chega perto do que a planilha mostra.
- **Oficina, o modo errado agora rende menos:** quem tem dois modos levava bônus do time errado. Agora cada bônus confere o modo, quem do time aplica o estado e quantas pessoas são, e trocar de modo refaz a conta do time inteiro.
- **Oficina, os times chegam mais perto da planilha:** em 384 times medidos, 80% ficam entre 80% e 125% do número da comunidade (eram 43%). O que mais pesou: habilidades no nível 10, a queda de DEF da Ruína Aniquilante, as habilidades da Yangyang: Xuanling que a sincronização perdia, e bônus de armas, sonatas e ecos que nunca ligavam. Para a Yangyang: Xuanling, sincronize a biblioteca de novo.
- **Oficina, golpe que o time não permite:** uma Resposta de Sintonia sem ninguém que aplique o estado não conta dano, e a rotação diz o que falta.
- **Oficina, bônus contados duas vezes:** Suoming, Jinhsi, Rover, Qingxiao, Lily e a Outro da Aemeath tinham um bônus em dobro, mesmo sem constelação.
- **Oficina, dano de quem está sem colegas:** a conta dava a uma pessoa sozinha bônus que só existem na troca de personagem.
- **Oficina, ecos e armas sem cara de quadrado:** as artes ficam em medalhas redondas, como os retratos.
- **Oficina, a arte em coluna alta:** a personagem aparece inteira, em vez de uma tira ampliada.
- **Fonte que falhou agora aparece:** antes, se uma fonte inteira não respondia, a tela não dizia nada.
- **Tamanho no disco:** a tela contava só as imagens. Agora conta a pasta toda.

## [0.5.0 · 2026-12-25] — Oficina e o Convene vivo

### Adicionado
- **Oficina:** time, build e dano numa tela só, no lugar de Builds e Equipes. Seus times e suas builds continuam lá.
  - **O dano do time em 4 rotações e em 1**, com a parte de cada pessoa. As quatro são jogadas em sequência: os bônus passam de uma para a outra, e quem abre entra com Intro a partir da segunda. A conta segue a do jogo, inclusive onde ele arredonda.
  - **Os cinco ecos à vista:** cada atributo diz quanto rende. Clique nele para escolher outro numa lista, só com os valores que o jogo permite; o principal cresce com o nível do eco, até o 25. A régua mostra onde os seus ecos estão entre nenhum eco e o melhor que eles podem dar.
  - **Armas e ecos com o ganho ao lado:** ao trocar, cada opção diz quanto o time ganha ou perde com ela.
  - **Golpes:** abra um e veja a conta dele, fator por fator. O jogo mostrou outro número? Digite, e a tela procura o que explica a diferença.
  - **Bônus:** de onde vem cada um, quando vale e quanto rende. Dá para desligar, mudar o valor ou criar um. O que depende de situação começa desligado.
  - **Rotação:** a sequência do guia em colunas de dano, para tocar, arrastar, trocar e tirar golpes.
  - **Times medidos pela comunidade:** ao escolher um colega, os times que mais renderam com o principal na planilha DPR Calc Results. Se o seu time está nela, o número aparece ao lado do seu.
  - **Atributos:** os mesmos da ficha do jogo, com a meta do guia. Digite o que o jogo mostra, e a conta usa o seu número.
  - Para ter os golpes completos e os times medidos, sincronize a biblioteca uma vez.
- **"Testar na Oficina"** na página de cada arma. Ficha, Echoes, guias e o Céu também levam a ela.
- **Banner vivo no Convene:** o topo da tela mostra a cena animada da sua última 5★, a mesma da ficha. As setas passam pelas outras, e o nome abre a ficha.
  - Lingyang, Encore, Anna, Calcharo, Jianxin e Verina não têm cena publicada e usam o retrato animado do jogo. Quem não tem nenhum dos dois fica com a arte parada.
- **Régua de pity:** no topo do Convene, um traço por tiro até o pity máximo, com as 5★ que já vieram em cima do tiro em que saíram, a sua média e até onde os seus tiros chegam.

### Mudado
- **Convene, aba por aba:** o topo resume a aba aberta. Em tela larga, clicar num banner o mostra no topo. Na Sorte, as barras trazem o número de tiros. Na Linha do tempo, os retratos não se cobrem mais. Arma sem imagem na fonte mostra o símbolo do tipo.
- **Convene no celular:** o nome das 5★ aparece inteiro no Histórico e na Coleção.
- **O Céu abre em Constelações:** antes, quem deixava a Galáxia ligada caía nela ao abrir o app. A Galáxia continua no seletor do Céu e na tecla O.

## [0.4.0 · 2026-12-25] — Cenas vivas e a galáxia espiral

### Adicionado
- **Cena viva na ficha:** 40 Resonators têm atrás da página a animação que o jogo mostra no convene. Ela responde ao mouse e à rolagem, e também aparece no zoom de perto do Céu.
  - A cena é baixada na primeira vez que você abre a pessoa (de 1,5 a 9 MB) e fica guardada. Enquanto ela não chega, ou sem internet, a ficha mostra a arte parada.
  - Os outros 23 (4★, Rover e alguns 5★) não têm cena publicada e ficam com o fundo de sempre.
  - "Reduzir movimento" deixa a cena parada.

### Mudado
- **Galáxia do Céu refeita:** agora é uma galáxia espiral de verdade, com miolo quente, braços azuis, faixas de poeira e milhares de estrelas. Os Resonators ficam dentro dela, cada um a um ângulo de Fibonacci do anterior, sem amontoar. Quem mais pesa na lente fica maior e mais perto do centro. Saíram os braços por elemento e os nomes deles.
- **Giro do céu:** um controle só, com parar, 1×, 2× e 4×, no painel Camadas e no menu do Céu. Ele e a camada Órbitas valem também na Galáxia, e a camada Buraco negro também: sem ela, aparece o miolo da galáxia, e quem estava lá dentro volta ao lugar.
- **Rolagem da ficha:** o cabeçalho recolhe até uma faixa em que a cena continua, com o rosto à vista, o nome e a seção em que você está. Abaixo dela o fundo é liso, para ler bem.
- **Da grade para a ficha:** a tela escurece e a nova acende, na ida e na volta. A arte não voa mais do card.
- **Do Céu para a ficha:** a página abre a partir da estrela, e a volta fecha nela. De dentro do sistema de alguém, a cena é a mesma nas duas telas e só a câmera anda; o ícone não voa mais.
- **Tags no topo da ficha** mais estreitas, com as que sobram atrás de um "+N".

### Corrigido
- **Cursor no banner:** a mãozinha de clicar aparecia em cima do banner da ficha e do Convene, onde não há o que clicar. Agora ela só aparece nos botões, e o Tab não para mais no banner.

### Removido
- **Fundos Meridiano e Cimática:** o app usa só o fundo liso. As seções Aparência e Efeitos saíram das Configurações.

## [0.3.0 · 2026-12-24] — Todos os guias e a Galáxia nova

### Adicionado
- **Todos os guias da comunidade na ficha do Resonator:** antes o app usava só o mais curtido e escondia os outros. Agora são mais de 500, de 5 a 18 por pessoa, com autor, título, idioma e curtidas.
  - O mais curtido vem selecionado. Escolher outro troca a equipe, os ecos, as armas, as metas de atributo e a ordem das habilidades na hora, e a escolha fica guardada.
  - **Builds** parte do guia escolhido e ganhou "Trocar de guia". O nível e os sub-atributos que você preencheu ficam.
  - Funciona com guias em inglês, japonês, coreano e chinês: atributos e habilidades aparecem em português em todos.
  - Para ver os guias numa biblioteca que você já tem, sincronize uma vez. Depois, só o que mudou é baixado.
- **Galáxia refeita do zero:** agora é uma espiral de verdade, com um braço de gás para cada elemento e o nome dele escrito na curva.
  - **O lugar diz algo:** quem pesa mais na lente escolhida fica maior e mais perto do buraco negro, dentro do braço do próprio elemento.
  - **Escolher alguém não tira ninguém do lugar:** fios de luz ligam a pessoa a quem joga com ela nos guias. Mais grosso, mais guias em comum.
  - **O nome do braço** acende o elemento inteiro com o mouse em cima. Um clique o deixa aceso; outro, ou Esc, solta.
  - Buraco negro, puxão, arremesso e mergulho continuam. A galáxia gira mais devagar e espera quando você aponta para alguém.
- **O aro na estrela:** escolher alguém abre um aro na própria estrela, com o mesmo ícone da ficha. As vizinhas abrem espaço. Dá para desligar em "Personagem na estrela", no menu do Céu.
- **Protagonista do Céu:** ao abrir o app, o aro já mostra alguém e diz por quê: chegou na sua conta, está nos seus desejos e em banner, estreia, está em banner agora, é a última ficha que você abriu ou a chegada mais recente. Clicar abre a ficha, e qualquer gesto no céu fecha o aro.
- **O ícone voa do Céu à ficha:** ao abrir a ficha, o ícone redondo da pessoa vai da estrela até o lugar dele na página. Ao voltar, faz o caminho contrário, e o aro se fecha sozinho. De dentro do sistema de alguém, quem voa é a arte de corpo inteiro, até a arte grande à direita da ficha.
- **Céu vivo com notícias:** quem tem novidade para você (chegou na conta, está em banner, tem banner marcado, ganhou guias) cintila. Com o céu parado, uma estrela cadente cai em alguém e diz por quê. Cada notícia aparece uma vez, e clicar nela abre o aro. A aurora tem a cor de quem está em banner.
- **Quatro lentes no Céu:** Times (quem joga junto), Meus (o que você tem), Agora (banners e quem subiu) e Preparo (materiais e builds). Cada uma responde em uma frase, sobre quem está em foco ou sobre o céu todo. Na Galáxia, a lente também decide quem fica perto do centro.
- **Nível em volta da pessoa:** no zoom de perto, o anel de fora é uma régua do nível 1 ao máximo. Arrastando, os atributos mudam e os materiais mostram quanto cada um pede até lá. Um botão leva a meta para o plano de farm.
- **Três alturas no Céu:** a roda do mouse vai do céu inteiro a uma constelação e dela a uma pessoa. A constelação tem cena própria: o emblema em poeira no fundo e todos com o rosto e o nome. Girar com força leva direto à pessoa.
- **A pessoa no meio do sistema:** de perto, a arte de corpo inteiro fica no centro, e tudo tem lugar certo e nome: habilidades e sequência dos dois lados, armas à esquerda, time à direita, materiais por fora. A profundidade segue o mouse. No celular, tudo se abre em leque abaixo do rosto. "Voltar ao céu" fica no alto, à esquerda.
- **Convocações:** cada 5★ que você tirou sobe do chão, na ordem em que veio. Quanto menos tiros custou, mais alto fica. O 50/50 perdido se liga ao garantido que veio depois, e o ▶ refaz tudo tiro a tiro. Sem histórico importado, a tela diz como importar.
- **Ir e voltar de Convocações:** cada pessoa vira luz, atravessa o céu e volta a ter rosto quando chega.
- **Descanso:** depois de 2 minutos parado, os controles somem e o Céu vai de pessoa em pessoa, dizendo por que cada uma está ali. Vale em todos os arranjos e no celular. Um gesto devolve a câmera, a data e quem estava em foco. Também abre pelo menu do Céu ou com a tecla **C**.
- **Equipes sem nenhum time:** a tela começa com times prontos dos guias. Um clique monta o time.
- **Convene sem histórico:** os passos para importar e os banners de agora, em vez de uma tela quase vazia.

### Mudado
- **Todas as telas** passaram por uma revisão de acabamento:
  - Cabeçalho igual em todas, painéis lado a lado com a mesma altura e grades que enchem a linha.
  - Títulos e rótulos em letra normal, sem um rótulo repetindo o título logo abaixo.
  - A barra de rolagem só aparece com o mouse em cima dela.
- **Nomes de armas, Echoes e inimigos** ocupam até duas linhas nos cards. Antes, "Prisma Criogênico" e "Prisma Fotônico" viravam o mesmo "Prisma…".
- **Números das habilidades** com vírgula e sinal de vezes: "46,81% × 2" no lugar de "46.81%*2".
- **Echoes:** a página do Echo mostra o atributo principal por custo, no nível 25.
- **Plano de farm:** o rodapé diz o que falta de verdade. Antes dizia "Sem EXP de nível" com a EXP somada logo acima.
- **Controles do Céu:** o trilho da direita e o Observatório da barra lateral saíram. Lentes e camadas ficam no alto, e o resto (passeio, máquina do tempo, minijogos, imagem, descanso) num menu só, ao lado da busca. Com o mouse parado, os controles se recolhem.
- **Camadas:** continuam todas lá, agora reunidas num painel. A lente escolhe um conjunto, e você troca o que quiser. "Constelações" saiu do painel, porque já se escolhe no seletor de cima.
- **Mini-mapa:** fica no canto e desce quando a barra lateral abre. O botão de fechar a barra fica dentro dela.
- **Rostos no Céu:** de longe, só a estrela-guia de cada constelação tem rosto. Com o mouse numa constelação, todos aparecem.
- **Foco no Céu:** o cartão pequeno e o efeito de invocação saíram. **M** abre os detalhes completos.
- **Zoom do Céu:** vai até 3200%, com o kit inteiro à vista. Antes ia até 6400%, e no fim só sobrava uma tela vazia.
- **Esc em Convocações:** primeiro solta quem está em foco, depois volta para hoje.
- **Cartão da habilidade:** abre ao lado do planeta, e contas longas de dano descem para a linha de baixo em vez de cobrir o nome.

### Removido
- **Céu dividido:** a lente Meus responde à mesma pergunta.
- **Espiral das Convocações:** deu lugar ao arranjo novo.
- **Modo cinema:** virou o Descanso.

### Corrigido
- **Convene na web:** o histórico importado aparece na tela. Antes, ela pedia a importação de novo.
- **Ecos sugeridos em Builds:** clicar num eco de "Sugeridos para esta peça" voltou a colocá-lo no encaixe. Antes, só a lista completa respondia.
- O céu não entra mais em descanso com a barra lateral aberta.
- **Na web,** o ▶ da régua parava sozinho depois de uns segundos: o navegador recusava tantas trocas de endereço. Agora ele toca até hoje.
- A etiqueta da estrela cadente não cobre mais os outros nomes do Céu.
- **No celular:**
  - A ficha do Resonator não passa mais da largura da tela: níveis, habilidades, times e nós cabem na coluna.
  - O palco de Equipes não sobrepõe mais nomes, porcentagens e números.
  - O resumo do Plano de farm mostra os números inteiros, dois por linha.
  - O topo do Convene quebra o texto na largura da tela, e a trilha de tiros usa a linha inteira.

---

## [0.2.0 · 2026-12-23] — Galáxia e Rotação ao vivo

### Adicionado
- **Galáxia**, um segundo desenho do Céu (tecla O, ou o seletor ao lado de Camadas): todos os Resonators, com o rosto, em volta do buraco negro, em anéis de Fibonacci. Quem aparece em mais guias oficiais com time fica mais perto do centro.
  - **A entrada:** as constelações caem no buraco negro, uma onda sai dele e os anéis nascem de dentro para fora. Dura uns 5 s na primeira vez do dia e bem menos depois. Um clique ou a roda a encurta, e sair devolve as constelações como estavam.
  - **Clique numa estrela:** os parceiros dela nos guias vêm para os anéis de dentro, com quantos guias dividem, e a câmera pega carona. Rolar a roda vai até o sistema dela; duplo clique abre a ficha.
  - **Gravidade:** arraste e arremesse uma estrela. Ela volta ao anel ou, se acertar o buraco negro, entra nele. Passar o mouse segura o anel, e quem joga junto se inclina na direção dela.
  - **Buraco negro:** segure para puxar a galáxia inteira, role a roda em cima para atravessar até as constelações e clique num ponto do disco para devolver. O disco é o mesmo das constelações.
  - **Câmera:** arraste o vazio para girar e inclinar. Com "Reduzir movimento", fica tudo parado.
  - **Link do céu** com `modo=galaxia`.
- **Rotação ao vivo** (Ferramentas; só no Windows): um overlay por cima do jogo com os botões que você aperta, no teclado e mouse ou no controle, e a habilidade de quem está em campo.
  - **Linha do tempo** em trilho ou em lista, com o tempo entre um comando e o próximo e o tempo segurado. Apertando rápido, nenhum comando cobre o outro. Com o mouse em cima (na prévia ou no modo Ajustar), um balão conta os tempos de cada um.
  - **Teclado, mouse e controle** desenhados, com o ícone da habilidade e o retrato de quem entra em cada tecla.
  - **Teclas do jogo** lidas do arquivo de configuração dele, no teclado e no controle, e trocáveis à mão. A Ruptura de Sintonia (Tune Break) entra como comando.
  - **Prévia ao vivo** na tela, com o mesmo desenho que aparece no jogo. Time, aparência e atalhos mudam na hora.
  - Mover e redimensionar por todos os lados, esconder, congelar e trocar o formato por atalho.
  - Pede permissão de administrador, porque o jogo roda elevado. Só lê os comandos do jogo, e só com ele na frente.
  - **Gravar as lutas**, desligado de início: com a opção ligada (na tela ou com Ctrl+F6), a gravação começa no primeiro golpe e fecha sozinha 20 s depois do último. Cliques no menu e lutas curtas demais não são guardados, e o que já foi gravado sobrevive a uma queda do PC.
  - **Histórico**: cada luta toca de novo com o mesmo desenho do jogo, com quem estava em campo, os golpes, o tempo de cada um e a maior pausa. Dá para dar nome, excluir e desfazer.
  - **Arquivo `.tethysrun`**: exportar uma luta ou fazer backup de todas gera o mesmo tipo de arquivo. Para importar, arraste para a janela, clique ou dê dois cliques no arquivo no Windows. Lutas repetidas não duplicam.
  - **Rotação alvo**: a sequência que você quer fazer aparece no jogo passo a passo, com o próximo comando antes de você apertar e a marca do que atrasou ou foi pulado. Vem de uma luta, de uma volta ou de um trecho do Histórico, ou é montada à mão. Esquivar, pular e andar nunca contam como erro. Ctrl+F5 recomeça.
  - **No Histórico**, cada luta mostra o tempo de cada volta da rotação e quanto dela saiu como no alvo. Dá para comparar duas lutas, cortar o começo e o fim (com desfazer) e anotar um instante.
  - **Tempo desde o último uso** de habilidade, Liberação e Eco de cada personagem, desligado de início. É o tempo que passou, e não a recarga.
  - **Aparências guardadas** com nome, com o lugar e o tamanho na tela, para trocar com um clique.
- **Teclado em todas as telas:** Tab passa por tudo o que se clica, as setas andam nas listas e grades, Enter abre, "/" leva à busca e Esc limpa.
- **Desfazer** ao apagar um time, limpar quem você tem, voltar à build do guia, tirar um plano de farm ou desmarcar tudo nele.
- **Builds:** cada linha diz se a build é sua ou do guia, com o filtro "Minhas".
- **Equipes:** busca, elemento e "Falta marcar" em "Quem eu tenho". Do time se vai à build de cada um e à Rotação ao vivo num clique.
- **Fichas de arma e de Echo:** anterior e próximo na ordem da lista filtrada (← →). A ficha do Resonator ganhou atalhos para a build e o time.
- **Plano de farm:** resumo do que falta no topo, filtro "Só o que falta" e progresso em cada card.

### Mudado
- **Um desenho só** para botões, chips, buscas, títulos e avisos no app inteiro, sem textos miúdos nos controles e com a contagem no singular e no plural certos.
- **Convene:** no histórico, a vista e a raridade ficam em cima e os filtros embaixo, com "Limpar filtros" quando há algum. Um trecho que começou antes do histórico mostra a faixa dos tiros que ficaram de fora.
- **Configurações** com índice das seções ao lado, e **Fontes de dados** na ordem do que importa: estado do arquivo, sua conta, pasta e, recolhidos, os detalhes técnicos.
- **Telas vazias** resolvem ali mesmo: sincronizar ou limpar os filtros.
- **Buraco negro do Céu:** agora é um só, no centro. O do canto saiu, porque os dois faziam a mesma coisa. O desenho é novo: horizonte preto, um anel fino de luz e um disco de poeira que cai em espiral, por trás e pela frente dele.
- **Gravidade das constelações:** arrastar uma estrela leva a constelação inteira, sem deformar a figura, e o buraco negro engole e devolve o conjunto. **Com Ctrl, vai só a estrela que você pegou.** Uma nota ao lado do mouse mostra as duas opções.

### Corrigido
- **Céu:** arrastar uma estrela com um gesto rápido movia o céu em vez de pegar a estrela.
- **Builds:** só abrir um encaixe já salvava a build como sua. Agora só conta o que ficou diferente do guia.
- **Rotação ao vivo:** se o arquivo de configuração estragar, uma cópia dele é guardada antes de o app voltar ao padrão.
- **Convene:** duas 5★ no mesmo multi apareciam trocadas no histórico: a garantida ficava abaixo da que perdeu o 50/50. Agora a mais nova fica em cima. Onde a hora do tiro aparece, a tela diz que é a do servidor.
- **Convene:** o trecho em andamento dizia "tiros até agora" mesmo com uma importação antiga. Passado um dia, diz há quanto tempo o número foi lido.

### Desenvolvimento
- A depuração do perfil `dev` guarda só arquivo e linha, e nada das dependências: a `target/` passava de 20 GB em uma semana.

---

## [0.1.9 · 2026-12-21] — Celular, metas do guia e ícones

### Adicionado
- **Tela de celular e tablet** (web no Android; `theme::compact`, abaixo de 720 pt de largura).
  - **Casca:** a barra lateral vira gaveta, que desliza por cima com véu e fecha num toque fora ou com Esc. O botão de menu fica no cabeçalho, que mostra só o título da tela, e a busca vira uma lupa. Em telas de menos de 600 px a interface cresce 15% para o dedo.
  - **Páginas:** margens menores. O hero da arma, do Echo e do Resonator empilha arte e texto. As grades ficam com duas colunas. A busca e os controles das listas descem para uma linha própria.
  - **Navegação de seções do Resonator:** a faixa desliza para manter a seção ativa no meio, com as bordas esmaecidas.
  - **Builds:** personagem e arma ficam um por linha, e o custo dos ecos desce para baixo do título.
  - **Equipes, Configurações, Fontes e Convene:** controles e números quebram linha em vez de passar da tela.
  - **Céu:** a barra ocupa a largura e usa rótulos curtos ("Tempo", "Convene"), e a raridade ganha uma linha. A busca desce para baixo da barra. O Observatório flutuante sai: o menu fica no cabeçalho. O rodapé mostra os gestos de toque.
  - **Pinça no Céu:** dois dedos dão zoom em volta do meio dos dedos, no celular e no trackpad.
  - Desktop sem mudança.

- **Aviso de atualização pronta:** quando a versão nova termina de baixar, um cartão no canto de baixo à direita oferece "Atualizar agora" (reinicia na mesma tela) e "Depois". Antes só havia o card no rodapé da barra lateral, fácil de não ver, e a versão entrava calada ao fechar o app.

- **Os guias nas páginas da arma e do Echo** (`views/weapons.rs`, `views/echoes.rs`).
  - **Arma:** "Nas builds dos guias" lista quem leva a arma na build do guia mais curtido, com a posição dela na lista do guia (1 em dourado = a preferida). Quem já aparece aí não se repete em "Recomendada pelo jogo": a dica diz.
  - **Echo:** "Eco principal nas builds dos guias" lista quem põe o Echo no encaixe principal (formação principal ou alternativa).
  - Um clique abre a build daquele Resonator em Builds.

- **Builds — sua build contra as metas do guia** (`views/builds/inspect.rs`, `draft.rs`). "Metas de atributo do guia" mostra o total estimado da sua build ao lado de cada meta ("1.220 / 1700"), com régua e quanto falta. A estimativa soma personagem e arma no nível 90, todos os nós de atributo e os ecos da build. Ficam de fora os efeitos de sonata, a passiva da arma, a cadeia e os buffs, e a nota diz isso.
- **Sonatas nos guias** (`views/echoes.rs`). Com uma sonata escolhida em Echoes, "Nas builds dos guias" lista quem a usa na formação principal do guia, com o número de peças. Um clique abre a build.
- **Céu — Mesma build** (camada de relação, `views/sky/relations.rs`).
  - Liga a estrela em foco a quem usa o mesmo eco principal ou a mesma sonata de 5 peças na build do guia: linha cheia para os dois, tracejada para um só.
  - O painel mostra o eco e a sonata divididos, com a arte do jogo.
  - A busca do céu responde "build da Yangyang" e "sonata da Yangyang".
  - A camada entra no fim da lista, então links e preferências antigos continuam valendo.

### Desempenho
- **Fichas pré-carregadas:** abrir uma ficha de Resonator custa ~2 ms no desktop (mais na web), e o Céu, a lista de Builds e Equipes liam todas no mesmo quadro: a primeira entrada nessas telas travava ~130 ms. Agora as fichas carregam aos poucos depois de cada quadro (4 ms no desktop, 6 ms na web), até o cache ficar completo.
- A lista de Builds não copia mais a build do guia de cada linha a cada quadro.

### Corrigido
- **Ícones fora do centro.** A seta do HUD do Céu saía 5 px à esquerda, e girada, 4 px à direita. O mesmo valia, menos visível, para todo ícone do app.
  - Causa: a fonte do Lucide traz `lsb = 0` com a tinta começando em x=334, e o egui confia no `lsb`. O recorte foi corrigido (lsb = xMin), e `paint_icon` / `icon_rotated` passaram a centrar no quadrado de 1 em, não na galley.
  - O teste `icones_centrados_na_caixa` cobre todos os ícones do recorte. A regra entrou no DESIGN_QUALITY §5.
  - Os últimos caracteres de texto usados como ícone (✦ e ■ no HUD, ↑↓ na ordem do catálogo, ✓ e →) viraram Lucide ou saíram.
- **Emblema da Nova Federação.** A fonte entrega o logo genérico `T_Logo_18` para Nova Federação, Roya e Lahai-Roi. O emblema certo da Nova Federação agora vem embutido no app e tem precedência sobre o do sync.
- **Ícones de um conjunto só (Lucide).** Cerca de 60 lugares usavam caracteres de texto como ícone (✕ ⌕ ⟳ ▶ ❚❚ ⚠ 🔒 ⋯ ✓ ▾ ⏶ ↗ e os símbolos do trilho do Céu), cada um com espessura, tamanho e altura de linha diferentes.
  - Agora são todos Lucide, com `theme::ic` / `ic_after` (ícone e texto centrados na mesma linha), `paint_icon` e o recorte da fonte ampliado de 29 para 67 ícones.
  - Ícone parado vai para o grid de pixels, como o texto, e não fica meio pixel fora da linha.
  - Setas dentro de frases ("Nv. 1 → 90") e teclas (↑↓, ↵) continuam como texto.
- **Abrir a ficha pelo Céu sem a convocação não tinha o voo do retrato.** Pelo painel da estrela, pela busca ou pelo Enter, o retrato agora sai da própria estrela e voa até o hero da ficha (`handoff::star_at`).
- **A volta ao Céu só animava uma vez.** A animação de volta só era armada quando a ficha tinha sido aberta pela convocação (duplo clique na estrela). Agora vale sempre que o Céu abre saindo da ficha de alguém, seja voltando, pelo menu ou por um link (`Ctx::came_from`). Sem convocação antes, a câmera volta para onde o céu estava.
- **Personagens novos perdiam a etiqueta "novo" no Céu.** A marca dependia só do que o último sync trouxe: sincronizar de novo apagava a de quem acabou de chegar ao jogo. Agora é novo também quem está chegando ao jogo (`chrono::Line::debut`):
  - A agenda de banners costuma atrasar. Um 5★ que já está na biblioteca, ainda sem banner na agenda e mais novo que todos os que têm banner, está chegando (Anna e Lucielle, com a agenda ainda na 3.8).
  - Quando a agenda alcança, vale quem estreou na versão do banner mais recente. Uma reprise não conta como estreia.
- **Resonators sem constelação no Céu (Phoebe, Roccia, Jinhsi e outros).**
  - **Causa:** no sync, o pedido da ficha de 7 Resonators à Encore estourou o tempo (30 s). Sem ficha não há Origem nem Afiliação, e a estrela ficava solta. Pior: a gravação trocava o banco inteiro, então a ficha boa do sync anterior também sumia.
  - **Correção:** um GET que falha por rede (tempo esgotado, conexão, 5xx, 429) tenta mais duas vezes, com 1,5 s e 4 s de espera (`http::native`). Se mesmo assim a ficha não vier, fica a do sync anterior, com as imagens dela, e o aviso continua no resumo da Fontes. No Céu, a estrela solta por falta de ficha diz "a ficha não veio no último sync", em vez de parecer sozinha no jogo.
- **Volta da ficha para o Céu travava.**
  - **Causa:** cada entrada no Céu refazia os caches da conta (histórico de convocações, quem você tem, retratos do meta, linha do tempo), relendo o `conta.db` no mesmo quadro em que a animação de volta começava.
  - **Correção:** durante a volta (1,15 s), o Céu segue com os dados da entrada anterior e se refaz uma vez no fim (`SkyState::data_stamp`). Um quadro lento no meio também não faz mais a animação pular: o relógio dela anda só um quadro.
- **Web — barra de endereço:** colar um endereço ou usar o "voltar" do navegador só trocava a tela quando o mouse mexia. Agora o app acorda no `hashchange`/`popstate`.
- **Equipes sem time:** mostrava dois "+ Novo time" (o tracejado da faixa e o do estado vazio). Fica só o do estado vazio.
- **Novidades:** o separador entre versões (`---`) aparecia no fim do último item de cada versão.
- **Builds:** um eco que aparecia em "Sugeridos" e no grupo do custo dele repetia o id do card (aviso vermelho do egui no build de desenvolvimento).
- **Builds — custo que o jogo não tem:** o guia da Yangyang marca um encaixe de custo 2, e a formação dava "13 de 12". Agora o encaixe recebe o custo válido mais perto do dado que cabe no limite, e uma nota conta o ajuste.

---

## [0.1.8 · 2026-12-20] — Builds

### Adicionado
- **Builds** (`views/builds.rs` e `views/builds/`, endereço `#build/<nome>`).
  - **Ponto de partida:** a build do guia mais curtido da Kuro, com a formação principal ou a alternativa, as armas na ordem do guia, as metas de atributo e a ordem das habilidades. Sem guia, começa em branco e diz isso.
  - **Editável como no jogo:** cinco encaixes no custo 12, qualquer eco equipável, a sonata, o atributo principal do custo, o nível (+0 a +25) e os sub-atributos, que abrem nos níveis 5, 10, 15, 20 e 25 e só aceitam os valores que o jogo sorteia. A arma e o nível das habilidades também mudam.
  - **Contas:** soma dos atributos da formação, peças de cada sonata com os efeitos de 2 e 5 peças, custo que sobra e o que mudou em relação ao guia ("Restaurar" volta ao guia mantendo nível e sub-atributos).
  - **Biblioteca de ecos e arsenal:** a escolha abre numa folha larga no lugar da bancada, com busca, filtros de custo e sonata, sugestões do guia na frente e o aviso de custo estourado.
  - As builds ficam salvas na conta (`conta.db`).
- **Duas fontes novas** (ver `docs/DATA_SOURCES.md`):
  - **Tabelas do jogo** (Arikatsu/WutheringWaves_Data): atributos principais e fixos por custo, crescimento por nível, níveis que abrem sub-atributos e custo total. Na CLI, `--no-tables`.
  - **Guia da Kuro** (`/introduction/info`): a build do guia mais curtido de cada Resonator. Na web, espelhada em `guides/info-{id}.json`.

### Alterado
- **Céu dividido em módulos** (sem mudança de comportamento).
  - O `views/sky.rs` caiu de 6.440 para 1.340 linhas e guarda o estado e a montagem da tela.
  - O resto foi para `views/sky/`: grafo e constelações (`synergy.rs`, com os testes), relações, desenho, controles, inspetor, rodapé, convocação e volta da ficha (`summon.rs`) e o fundo vivo (`ambience.rs`).
  - O `canvas()` perdeu os blocos soltos (rodapé, legenda, convocação, volta, poeira, Via Láctea e estrela cadente) e foi para `canvas.rs`.
  - Uma conferência linha a linha contra a versão anterior confirmou que o código movido não mudou.

---

## [0.1.7 · 2026-12-20] — Armas no plano de farm e habilidades inerentes

### Adicionado
- **Farm de armas** (`views/farm.rs`, `views/weapons.rs`).
  - **Mesa de farm na página da arma:** marcos de nível (1, cada ascensão e o máximo), o que falta farmar com os ícones dos itens e os créditos, e "+ Plano de farm".
  - **Armas no Plano de farm:** entram ao lado dos Resonators, com moldura quadrada da raridade, edição no próprio card e "Abrir" indo para a página da arma. O resumo conta "x Resonators · y armas".
  - **Honesto:** soma a ascensão e os créditos. O EXP de nível da arma fica fora, porque nenhuma fonte traz a tabela de EXP por nível das armas, e a nota diz isso.
- **Habilidades inerentes no farm.**
  - O custo único de cada inerente de combate vem da Encore (`Skill.cost`). A inerente de culinária não tem custo e fica fora.
  - Na Mesa, uma linha por inerente com os itens, para marcar o que ainda falta. O Plano soma junto das habilidades e dos nós.
  - Fichas antigas leem o custo do JSON bruto local: não precisa sincronizar de novo.

---

## [0.1.6 · 2026-12-14] — Céu em profundidade, zoom infinito e máquina do tempo

### Adicionado
- **Máquina do tempo no Céu** (`views/sky/chrono.rs`, tecla P).
  - **Uma régua só:** embaixo do céu, com os banners da agenda (faixas na cor do elemento), a densidade dos seus tiros, os retratos do meta e hoje na ponta. Ela substitui a régua própria da história do meta.
  - **O céu na data:** um 5★ só existe a partir do 1º banner dele, e chega com um clarão. Quem estava em banner ganha o halo da camada Banners. A sua conta acende só quem você já tinha tirado. O tamanho das estrelas e a teia seguem o retrato do meta mais próximo antes da data.
  - **Honesta:** 4★ e Rover, sem banner datado, ficam desde o começo, e o cartão diz "sem data de chegada".
  - **Controles:** arraste a régua, ▶ toca do começo até hoje, um clique numa faixa pula para o banner, ← e → pulam de evento em evento, e Esc volta para hoje.
  - **Link:** o link do céu ganha `&data=AAAA-MM-DD`.
  - **Sem dados:** sem agenda nem histórico, a régua diz o que baixar.
- **Zoom infinito no Céu** (`views/sky/system.rs`).
  - **A estrela vira sistema:** o zoom agora vai até 6400%. Passando de 800% perto de uma estrela, ela vem para o meio e se abre num sistema, anel por anel. Afastar desmonta o sistema na ordem inversa.
  - **O que o sistema mostra:** o retrato no centro e o anel S1–S6 (aceso até a sequência que você tem pelo histórico). Em volta, um planeta por habilidade, as armas recomendadas e os colegas do Time 1 dos guias (a ligação é mais forte quanto mais guias os citam). Por fora, o cinturão de materiais, com quanto vai na ascensão e em cada habilidade.
  - **Ler o kit:** clique num planeta ou num nó de sequência para abrir o cartão com o texto do jogo e os multiplicadores, numa régua de nível. Passar de 2800% abre sozinho o planeta mais perto do mouse.
  - **Navegar:** ← e → trocam de planeta. Clicar num colega viaja até ele, que vira o sistema. Clicar numa arma abre a ficha dela, e Enter (ou clicar no retrato) abre a ficha do Resonator. Esc fecha o cartão e, depois, volta para a câmera de antes do mergulho.
  - **Sem dados:** sem ficha, o sistema diz isso; sem habilidades nem sequência (sync antigo), mostra só o que tem. Na web, os ícones que não vêm no pacote viram iniciais.
  - **Reduzir movimento:** as órbitas ficam paradas.
- **Céu em profundidade** (`views/sky/depth.rs`).
  - **Inclinar:** no Céu e em Elementos, arrastar com o botão direito para cima inclina o plano, até 55°.
  - **Altura:** quem tem mais guias com time sobe do chão, com uma haste fina até o plano, e a perspectiva diminui o que está longe. A constelação inteira fica na altura média dos membros, para a forma não rasgar. Sem guias na biblioteca, a altura é a raridade, e a dica diz isso.
  - **Nivelar:** clique direito sem arrastar, Esc (sem estrela em foco) ou o botão do ângulo, que só aparece com o céu inclinado, ao lado do zoom.
  - **Paralaxe:** ao arrastar e na inércia, quem está no alto anda um pouco mais. Parado, tudo assenta no lugar, então clicar e focar continuam exatos.
  - **Onde não vale:** em Linha do tempo e Convocações a posição é a data, então lá não há inclinação nem paralaxe. Com "Reduzir movimento", não há paralaxe e a inclinação troca sem animar.
- **Medidor por trecho (F3):** o quadro do Céu aparece dividido em partes (fundo, câmera, órbitas, constelações, estrelas, rótulos…). Na web, os números também ficam em `window.__tethysPerf`. A linha de base está em `docs/SKY.md`.

### Corrigido
- **Sulco de Convocações sem enfeite:**
  - **Antes:** com o histórico importado, os tiros viravam agulhas brilhantes com névoa e faíscas de quatro pontas, e os 50/50 perdidos ganhavam uma companheira girando. Nada disso dizia o que aconteceu em cada dia. E personagens tirados no mesmo dia eram empurrados para fora do sulco pela regra que impede estrelas sobrepostas.
  - **Agora:** cada dia é um traço atravessando o sulco, com o comprimento pelo número de tiros e a cor do banner em que você mais tirou. Os 5★ que não viraram estrela são um ponto dourado no dia. Estrelas do mesmo dia se afastam ao longo do próprio sulco, o mínimo possível, sem sair dele. O cartão do dia mostra os tiros por banner e marca o 50/50 perdido.
- **Card "Este Resonator" (Equipe e armas):** a borda some sob a arte e só reaparecia embaixo dela, como um traço solto. Agora ela contorna o card inteiro.
- **Engasgo na entrada das fichas e na troca de tela (web):**
  - **Antes:** abrir um Resonator, uma arma, Armas ou Echoes travava a página por 50 a 90 ms. Cada arte era decodificada e reduzida dentro do quadro, porque a web não tem threads.
  - **Agora:** o navegador decodifica e reduz as imagens fora da thread da página (`createImageBitmap`), no máximo 6 ao mesmo tempo. A cor de fundo do hero sai de uma miniatura feita da mesma forma.
  - **Medido** (build release, 1440×900): nenhum bloqueio acima de 50 ms nas mesmas telas, e o pior quadro ao abrir uma ficha caiu para 2 a 8 ms.
  - **Medidor na web:** `window.__tethysPerfToggle = true` no console liga o F3, que agora também mostra o custo da barra lateral, do cabeçalho, da tela e do fundo.
- **Link colado com o céu aberto:** colar o endereço de outra tela (por exemplo `#resonator/yangyang`) com o Céu aberto agora leva até essa tela. Antes, o Céu reescrevia o endereço.
- **Agenda de banners que chega depois:** na primeira abertura do Céu, a agenda baixa em segundo plano. Antes, o céu continuava sem ela até sair e voltar à tela (camada Banners vazia). Agora a chegada dela atualiza o céu.

## [0.1.5 · 2026-12-13] — Atualização automática, Novidades e links para cada tela

### Adicionado
- **Links para cada tela** (`route.rs`).
  - **Endereço por tela:** na versão web, a barra de endereço acompanha a tela aberta, e abrir ou colar um endereço leva direto a ela. Exemplos: `#resonator/yangyang`, `#arma/espadao-da-noite`, `#echo/campemico`, `#sonata/geada-congelante` (Echoes já filtrados), `#inimigo/exilado-310000230` (com o painel aberto), `#resonators`, `#armas`, `#novidades`.
  - **Nomes:** vão sem acento e em minúsculas. O nome em inglês e o id também valem, e um nome repetido (variantes de Echoes e inimigos) leva o id no fim.
  - **Voltar:** o "voltar" e o "avançar" do navegador refazem o caminho entre as telas.
  - **Copiar link desta tela (paleta):** copia o endereço da versão web, também no desktop. No desktop, `tethys --link "<endereço>"` abre a tela pedida.
- **Atualização automática** (Windows, portátil e instalado; `updater.rs`).
  - **Verificação e download:** 10 s depois de abrir e a cada 6 h, o app consulta o `latest.json` do último release. Ele baixa o pacote do mesmo tipo em segundo plano (retoma um download interrompido) e confere o tamanho e o sha256.
  - **Rodapé da barra lateral:** o anel do sync mostra "Baixando a 0.1.5 · 42%" e depois "Versão 0.1.5 pronta". Um clique reinicia e o app volta na mesma tela.
  - **Portátil:** troca os próprios arquivos (os atuais viram `.old`) e reabre. Se a versão nova cair antes de 10 s, a abertura seguinte volta a anterior e não oferece mais aquela versão.
  - **Instalado:** roda o setup novo em modo silencioso, e ele reabre o app.
  - **Ao fechar:** com uma versão pronta, ela é aplicada sem reabrir.
  - **Conta:** antes de trocar, o `conta.db` é copiado para `backups\`.
- **Configurações → Atualizações:** mostra a versão e a forma (portátil ou instalado), o estado da verificação e os botões "Verificar agora", "Reiniciar e atualizar" e "Ver novidades", mais o interruptor da verificação automática.
- **Novidades** (`views/news.rs`): tela com o que mudou em cada versão, lida deste changelog.
  - **Leitura:** linha do tempo das versões à esquerda (o ponto cresce com o número de mudanças) e o texto em coluna de leitura, com contagem por seção (clique para pular). As setas ↑/↓ ou J/K trocam de versão.
  - **Depois de atualizar:** abre sozinha, com as versões novas desde a última visita marcadas.
- **Release:** sai em duas formas, o portátil (zip) e o instalador (Inno Setup, por usuário, sem administrador). As notas do release vêm deste changelog, com a tabela "Qual baixar" e o link de comparação.

### Mudado
- **Pasta de dados:** `%LOCALAPPDATA%\TETHYS` passa a se chamar `%LOCALAPPDATA%\Tethys`. A pasta antiga é renomeada na primeira abertura, com tudo dentro. Se estiver em uso, o app segue com ela e tenta de novo na próxima.

### Corrigido
- **Fontes de dados:** a página vazava da janela pela direita. Os botões da linha "Pasta do app" passavam da folga fixa do campo, e a área de rolagem guardava a largura maior. Agora o campo fica com o que sobra depois dos botões.
- **Ficha de Resonator:** saiu o filete na cor do elemento que escorria pela borda da barra lateral. Ele parecia um corte no hero (dourado na Lily).

## [0.1.4 · 2026-12-13] — Convocações em espiral, passagem Céu ↔ Resonators, região e o que eu tenho

### Adicionado
- **Resonators por região:** nova ordenação "Região" em seções pelas constelações do Céu (as maiores primeiro), cada uma com o emblema, o nome e quantos Resonators tem (e quantos são seus).
- **O que eu tenho (Resonators):** com histórico de convocações ou marcações, quem você não tem fica apagado e acende no hover. O selo S0–S6 vem das cópias no histórico (S6 na cor da raridade), e o chip "O que eu tenho" filtra a grade.
- **Banner no hover:** o banner de convocação do Resonator acende atrás da arte de corpo no hover do card. Só carrega no hover.
- **Armas:** a arma de assinatura mostra o retrato do dono no canto da arte (cresce no hover). O selo R1–R5 vem do histórico, com o chip "Do meu histórico". Há também a ordenação "Tipo", em seções com o ícone do tipo.
- O favorito no card de Resonator virou só a estrela (a palavra não cabia ao lado da raridade e da sequência).
- **Passagem Céu ↔ Resonators** (`views/sky/handoff.rs`).
  - **Ida:** cada estrela sai do ponto em que estava no céu, voa em arco até o card do mesmo Resonator e se abre nele (um contorno de luz cresce do ponto até o card, e o card acende quando ela pousa), em cascata na ordem da grade. A noite do céu se desfaz por cima da tela nova, e as estrelas sem card à vista se apagam onde estão.
  - **Volta:** cada card se fecha num ponto de luz que voa de volta para a sua estrela, e a estrela acende quando ele pousa, no lugar da varredura de entrada.
  - **Barra lateral:** saindo do Céu, ela entra da borda com uma crista de luz. A largura dela vale desde o 1º quadro, então a grade não reflui no meio do voo.
  - Com "Reduzir movimento", fica só o fade de antes.
- **Medidor de desempenho (F3)** (`perf.rs`): mostra quadros/s, ms de CPU por quadro (com gráfico e a linha de 16,7 ms), texturas na GPU e a memória. No desktop é a memória privada do processo; na web, a memória do WebAssembly. Funciona igual no Windows e no navegador. No desktop, a linha "do app" separa o heap do próprio app (alocador que conta os bytes vivos) do resto (driver de vídeo e sistema).
- **Memória devolvida ao sistema** (`perf::trim_when_away`): com o app fora de foco ou minimizado por 2 s, ou 10 s sem mexer em foco, ele larga as cópias de imagem em CPU e devolve ao Windows as páginas que não usa (`EmptyWorkingSet`). Quase tudo é reserva do driver OpenGL, e os dados do app são só ~12 MB (biblioteca e fichas, medidos com `memoria_da_biblioteca`). A memória privada em uso caiu de ~154 MB para ~46 MB, com o céu aberto e animando. Ao voltar a mexer, só volta para a RAM o que a tela usar.
- **Céu mais fluido e vivo:**
  - **Inércia no arrasto:** soltar o céu em movimento faz ele deslizar e frear; um clique segura. A rolagem, o enquadramento e a câmera seguindo uma estrela cancelam a inércia, assim como bater na borda.
  - **Céu vivo:**
    - Aurora com duas cortinas de luz no alto, com ondas e dobras de brilho e paralaxe leve.
    - Um terço da poeira cintila.
    - Estrelas distantes respiram com raios em cruz.
  - **Movimento reduzido:** desliga a inércia e congela a aurora.
- **Recursos do Céu dentro do próprio mapa.** Nada de tela por cima: tudo acontece nas estrelas de verdade, que mantêm retrato, seleção, busca, zoom e arrasto. Ver a regra anti-slop em [DESIGN_QUALITY.md](DESIGN_QUALITY.md#6-sem-ai-slop).
- **Arranjo Convocações** (`views/sky/galaxy.rs`; 4º arranjo, tecla 4). A sua história de tiros é um sulco em espiral, como um disco de vinil, e as estrelas voam até ele.
  - **Sulco:** o centro é o 1º tiro e o fim do sulco é o último. A distância ao longo dele é a data, com uma marca por mês. Cada volta tem o mesmo comprimento por dia (raio² linear no tempo), então os primeiros dias não se apertam no centro.
  - **Onda dos tiros:** o volume de tiros é a largura do sulco, que acende como névoa na GPU (larga e clara onde você tirou muito, um fio escuro onde parou), na mistura das cores dos banners daquele trecho.
  - **5★:** cada um que não virou estrela (armas e cópias) é uma faísca dourada com raios em cruz, no ponto em que veio.
  - **Resonators:** cada um fica onde você o tirou pela primeira vez. O 50/50 perdido ganha uma companheira binária, e quem você nunca tirou fica espalhado e bem apagado ao fundo, longe do disco e da legenda.
  - **Interação:** com o mouse no sulco aparece o cartão do dia (data, tiros e os 5★ pelo nome). Com o mouse num banner da legenda, o sulco mostra só a onda dele.
  - **Legenda:** embaixo, com o total, os 5★, as datas, uma barra com a parte de cada banner e os nomes.
  - **Entrada:** ao entrar, a câmera enquadra o disco e o sulco se desenha do centro para fora.
  - **Sem histórico:** o sulco dos lançamentos, na ordem da fonte, sem onda (nenhum tiro inventado).
  - A teia de sinergia sai nesse arranjo.
- **Astrolábio de times** (`views/sky/astrolabe.rs`; tecla A ou trilho, com uma estrela em foco que tenha parceiros nos guias). A câmera voa até a estrela, e os 10 parceiros que mais aparecem com ela saem do lugar e voam até um anel em volta dela, com retrato.
  - **Escolher o trio:** os dois escolhidos descem para o anel de dentro e formam um triângulo de luz. Clicar noutro parceiro troca o mais antigo.
  - **Medidor:** um arco mostra a afinidade (pares dos guias) em relação ao melhor trio. Perto dele, trava em ouro com um pulso.
  - **Saída:** "Salvar em Equipes" cria o time. Fechar (Esc, A, clique fora) devolve as estrelas ao lugar pelo mesmo caminho.
  - Sem parceiros nos guias (como na web), o botão não aparece e a tecla avisa.
- **Céu dividido** (`views/sky/split.rs`). Uma lâmina de luz arrastável corta o céu: à esquerda fica o céu inteiro, e à direita uma lente ("O que eu tenho" ou "Favoritos").
  - **Na lente:** quem falta recua sob um véu da cor da noite, e quem você tem ganha um anel aceso.
  - **Os rótulos** ficam presos à alça, e os nomes das estrelas desviam deles.
  - **Entrar e sair:** a lâmina entra pela direita e volta por ela ao fechar (Esc ou trilho).
- **Trilho de instrumentos:** os recursos viram uma coluna de ícones na borda direita do céu, à esquerda do painel da estrela, agrupados por fios. Passar o mouse abre uma etiqueta com o nome e o que faz. O rodapé fica para as dicas e o "?".
- **Atalhos novos na lista do "?"** do céu: 1–4, C, A e F3.
- **História do meta** (`views/sky/meta.rs`): a cada sync o app guarda um retrato com os guias de cada Resonator e os pares mais frequentes (até 48 retratos). Os dois retratos que o "Em alta" já tinha entram como os primeiros, só com os guias.
  - **Botão "História do meta":** abre uma régua com um ponto por retrato, que dá para arrastar ou clicar, e um ▶ que toca do primeiro retrato até hoje. Entra subindo e sai descendo; fecha pelo ✕ ou com Esc.
  - **No céu:** o tamanho das estrelas segue os guias da época, a teia é a daquele retrato, e anéis verdes e vermelhos marcam quem ganhou ou perdeu até hoje.
  - **Sem dado inventado:** com menos de dois retratos, a régua diz isso.
- **Sinergia como gravidade viva** (`views/sky/gravity.rs`). No arranjo Céu, cada estrela tem uma mola até o seu lugar, e as ligações de sinergia viram molas entre estrelas (as fracas ficam de fora).
  - **Pegar uma estrela:** arrastar uma estrela puxa a constelação junto; ao soltar, tudo balança duas ou três vezes e assenta.
  - **Quem chegou desde a última visita** cai do alto e arrasta os vizinhos.
  - **Custo:** parado, a simulação não existe nem pede quadros.
  - **Movimento reduzido** e os outros arranjos desligam a gravidade.
- **Modo cinema no Céu** (`views/sky/cinema.rs`): o céu sem controles, como num planetário. A câmera passa de constelação em constelação (9 s cada) e aproxima devagar.
  - **Na tela:** barras de cinema em cima e embaixo, o nome da constelação grande em serifa com a guia e os membros, e o progresso em traços na cor de cada constelação.
  - **Como liga:** pelo botão "Cinema" do trilho, pela tecla C, ou sozinho depois de 2 min parado no céu. Ligar sozinho só acontece com a janela em foco e sem "Reduzir movimento".
  - **Como sai:** com qualquer tecla, clique, rolagem ou movimento de mouse.
  - **Janela fora de foco:** o cinema pausa e não gasta quadros.
- **Link do céu** (`views/sky/link.rs`): guarda o arranjo, a estrela em foco e as camadas, no formato `#ceu?modo=elementos&foco=1404&camadas=0.2.5`.
  - **Na web:** a URL acompanha o céu (`replaceState`, sem encher o "voltar"). Abrir ou colar um link desses abre o Céu assim, e sair do Céu limpa o fragmento.
  - **"Copiar link"** (só na web) copia o endereço. No desktop, `tethys --link "<endereço>"` abre o céu do link.
- **Céu pintado na GPU** (`gpu.rs`, shaders próprios via `egui_glow::CallbackFn`). É o mesmo código no OpenGL do Windows e no WebGL2 da web. Se a GPU não aceitar, volta sozinho ao desenho em malhas.
  - **Nebulosas reais por elemento:** ruído fractal com domínio torcido, filamentos que escorrem devagar, faixas escuras e núcleo aceso, na cor de cada elemento, atrás dos aglomerados.
  - **Bloom das estrelas:** núcleo, halo e raios em cruz numa única chamada aditiva. Os raios são mais fortes nas 5★. Substitui os halos em leque.
- **Desempenho:**
  - **Animações de ambiente** (céu vivo, órbitas, brilhos, buraco negro): com a janela em segundo plano rodam a um quarto dos quadros. Minimizada, não pintam nada (`motion::ambient`). Antes pediam um quadro a cada 33 ms mesmo fora de foco.
  - **Perfil `release`:** LTO completo, uma unidade de código e sem símbolos de depuração. O wasm do app caiu de 17,6 para 11,4 MB (−35%) e o do worker de 2,7 para 1,8 MB. O perfil dev (`npm run dev`) não muda.
- **Céu cruza o resto do app** (`views/sky/feats.rs`). Tudo vem de dados reais; ver [SKY.md](SKY.md#recursos-que-cruzam-o-app).
  - **Camadas novas:**
    - **Meteoros:** as 5★ do histórico de convocações viram crateras (uma por cópia), com rachadura no 50/50 perdido. "Reviver convocações" toca o histórico em ordem.
    - **Banners:** a agenda do Convene mostra halo e data de fim em quem está em banner agora e uma contagem em quem vem.
    - **Névoa:** encobre quem você não tem, e quem chegou desde a última visita surge numa supernova.
    - **Cinturão:** um cinturão de asteroides com os materiais dos planos de farm marcados. Cada Resonator dos planos ganha luas; passar o mouse liga o material a todos que o usam.
    - **Em alta:** mostra quantos guias com time cada um ganhou ou perdeu desde o sync anterior.
  - **Poço dos desejos:** cruza a agenda com o pity do banner de personagem e o que você digitou no planejador do Convene ("cobre o pior caso", "faltam N").
  - **Big Bang:** na Linha do tempo, as estrelas nascem na ordem da fonte.
  - **Laço:** Shift+arrastar em volta de 2–3 estrelas cria o time em Equipes.
  - **Estrela binária:** compara duas estrelas.
  - **Cartão do céu:** salva o céu em PNG.
  - **Busca com perguntas:** aceita frases como "quem combina com Lucy e eu tenho".
  - **Camadas que se repetem não ficam ligadas juntas:** a Névoa sai com Meus times ligada, e o Cinturão sai na Linha do tempo.
  - **Não entrou:** a "cadeia de caça" (inimigo → Echo → Sonata → Resonator). Os guias não trazem Echoes nem Sonatas, e a biblioteca não liga inimigos a Resonators.
- **Versão web** (GitHub Pages, publicada a cada push no main pelo `web.yml`). É o mesmo app, compilado para WebAssembly. Ver [WEB.md](WEB.md).
  - **Sync no navegador:** a rede das fontes roda num Web Worker, e a página baixa as imagens e grava a biblioteca.
  - **Dados:** a biblioteca e as preferências ficam no armazenamento privado do navegador e voltam ao abrir a página.
  - **Convocações:** "Escolher o log do jogo" abre o seletor do navegador e tira a URL do `Client.log`, como no desktop; também aceita a URL colada.
  - **Equipes dos guias da Kuro:** vêm de uma cópia enxuta publicada com a página, porque o servidor deles bloqueia pedidos de outros sites. A cópia é refeita a cada push e toda semana.
  - **Favoritos e planos de farm** ficam guardados no navegador junto com o `conta.db`.
  - **Diferenças do desktop:** sem os logs do jogo e sem a pasta `raw/`.
  - **Biblioteca pronta na primeira abertura:** o build publica um `tethys.db` comprimido (~63 MB, o mesmo sync do desktop). Quem abre a página pela primeira vez baixa só esse arquivo, com o progresso na tela de abertura, em vez de esperar o sync inteiro.
  - **CI:** o `web.yml` passa o clippy no código da web (`wasm32`, avisos viram erro) antes de publicar.

- **Exportar e importar a conta** (Fontes de dados → Sua conta), no desktop e na web. "Exportar conta…" salva favoritos, planos de farm, o que você já tem e o histórico de convocações num arquivo (`tethys-conta.db`). "Importar conta…" troca a conta atual pela do arquivo, numa transação só: arquivo inválido não apaga nada, e a conta anterior ganha uma cópia antes (no desktop em `backups/`, na web no navegador). Serve para levar a conta entre computadores e navegadores e para não perder nada ao limpar os dados do site.
- **Imagens que a fonte não tem** (HTTP 404) não contam mais como falha do sync: aparecem à parte em Fontes de dados ("2 imagens não existem na fonte") e no CLI. Continuam sendo pedidas a cada sync, caso a fonte as publique.

- **Equipes** (barra lateral, paleta e "Montar time com ela" no Céu): monte times com quem você tem.
  - **Quem você tem:** o histórico de convocações, o Rover (vem com a conta) e marcações à mão ("Quem eu tenho").
  - **Palco:** o time como constelação. São três lâminas inclinadas com a arte (o principal mais largo) sobre um céu com nebulosas na cor de cada elemento. Embaixo, o trilho de sinergia: arcos do principal até cada colega, com espessura pela parte dos guias que o leva e pulsos de luz. Também mostra quantos você tem e a média dos guias.
  - **Animações:** entrada em cascata, feixe de luz em quem entra numa vaga e cometa na borda da vaga ativa. O "+" da vaga vazia respira, os números sobem contando e o hover faz paralaxe.
  - **Ações:** usar o time do guia, completar com quem você tem, trocar quem falta pelo colega que você tem e pôr o time no plano de farm.
  - **Quando cada time fecha:** cada membro aparece na coluna de quando dá para tê-lo (agora, banner aberto, confirmado, esperando reprise, sem data), com base na agenda de banners. Só 5★ em destaque têm data.
- **Céu:** camada "Meus times" (quem você tem aceso e os seus times como figuras), velocidade das Órbitas (1×, 2×, 4×, com aceleração suave) e setas com uma estrela em foco: ← → vão para a anterior e a próxima, seguindo para a constelação seguinte no fim; ↑ ↓ pulam de constelação.
- **Plano de farm: quanto você já tem de cada material.** O clique no material abre "Já tenho [ 10 ] de 46" (campo já focado, com − e +, "Tenho tudo" e "Zerar"). O card mostra quanto falta, quanto já tem e uma barra fina; chegando ao total, conta como pronto. Guardado no `conta.db`.

### Mudado
- **Nada mais corta por overflow:** as cápsulas do menu Camadas quebram de linha (o "Meus times" sumia na borda) e a altura do Observatório é calculada pelo número de camadas. A regra entrou no DESIGN_QUALITY.
- **Imagens sem estalo:** enquanto carregam, o espaço delas pulsa de leve (sem card oco). Quando chegam, entram em fade de ~0,2 s em vez de aparecer de uma vez. Imagem que já estava pronta entra direto; com "Reduzir movimento", também sem fade.
- **Plano de farm:** duas colunas só com 4 planos ou mais, ou com um aberto para editar. Com menos, os cards ficam lado a lado em cima e os materiais usam a largura toda.
- **Página do Resonator:** em Materiais, Ascensão e Habilidades terminam na mesma linha. O prato especial sem imagem no banco não mostra mais um disco vazio.
- **Barra lateral:** com o "Aberto agora" em foco, o resto da barra esmaece só 25% (com 60% parecia desativada).
- **Céu:** os chips de camada do Observatório mostram o nome inteiro (duas linhas, antes "Si…", "C…"). Na entrada, a dica de rodapé mostra 4 atalhos e "? mais atalhos" (antes eram 12). A busca do céu virou "Achar no céu", com ícone próprio, para não parecer a busca do app.
- **Web sem controles de janela:** sem minimizar/maximizar/fechar, sem bordas de redimensionar e sem moldura (a janela é a aba do navegador).
- **Plano de farm:** nome e resumo do card cortam com reticências antes dos botões em telas estreitas.
- **Pasta do app portátil:** a versão release grava em `data/` ao lado do `.exe`, e o `app.ron` vai junto.
  - Quem já tem biblioteca em `%LOCALAPPDATA%\TETHYS` continua nela.
  - O `app.ron` antigo (`%APPDATA%\TETHYS\data`) é copiado na primeira abertura.
  - Com a pasta do `.exe` somente-leitura, volta para `%LOCALAPPDATA%\TETHYS`.
- **`raw/` comprimida:** as respostas brutas são guardadas em gzip. O primeiro sync troca as antigas.
- **Mudar o formato do banco não exige mais internet:** as imagens ficam no `tethys.db`, e a biblioteca é refeita a partir da `raw/` (com o índice `raw/index.json`). Se faltar algo, o sync baixa normalmente.
- **Favoritos e planos de farm no `conta.db`**, com cópia de reserva no `app.ron`.
- **Progresso do sync na consulta às fontes:** barra lateral e Fontes de dados mostram a fonte e quantos documentos chegaram.
- **`tethys-sync` também compila para o navegador.**
  - A rede fica atrás do trait `Http`: `reqwest` no desktop, `fetch` no Worker.
  - O sync foi dividido em fases (`collect` → `plan_assets`/`Downloads` → `finish`).
  - A importação de convocações separa a rede (`fetch_history`) da gravação (`save_fetched`).
  - No desktop, o comportamento é o mesmo.

### Corrigido
- **CI:** as actions do GitHub foram para as versões em Node 24 (checkout v7, setup-node v7, upload-artifact v7, upload-pages-artifact v5, deploy-pages v5, action-gh-release v3). As versões antigas rodavam em Node 20, que foi descontinuado, e o deploy da página web falhava.
- **Paleta (Ctrl+K):** o grupo Comandos podia mostrar uma linha sem nome. O resultado tirado de um grupo deixava um vazio que o grupo seguinte pegava.

## [0.1.3 · 2026-12-10] — Ícone novo, minijogos do céu e conta.db

### Adicionado
- **Ícone novo: o Pilar do Tethys** (torre de luz com três colares e órbitas, branca sobre fundo transparente).
  - Aparece na janela, na barra de tarefas, na marca da barra lateral, na saudação e nos estados vazios.
  - Agora o próprio `tethys.exe` também leva o ícone, em dev e em release (Explorer, atalhos, Gerenciador de Tarefas).
- **Pasta do app: `conta.db` separado do cache.**
  - O histórico de convocações e as suas preferências (céu, pulso de entrada, "Pronto" do farm, planejador, recordes dos minijogos) saíram do `tethys.db` e da memória da interface para o `conta.db`. Apagar o `tethys.db` agora só apaga cache.
  - Instalações antigas são migradas sozinhas: o histórico é copiado e só depois de conferido sai do `tethys.db`, e as preferências vêm na primeira leitura.
  - Antes de cada importação de convocações, uma cópia vai para `backups/` (as 10 últimas).
  - Depois de cada sync, o banco junta o arquivo `-wal` e devolve ao disco o espaço das imagens que saíram.
- **Céu do Tethys: minijogos.** Abrem num painel que nasce do ponto clicado, por cima do céu (Esc, ✕ ou clique fora fecham). Só com dados reais da biblioteca, e o melhor resultado de cada um fica salvo.
  - **Quem é essa estrela?** (clique na singularidade central): a silhueta de um Resonator, com o elemento e a raridade como pistas, e quatro nomes (até dois do mesmo elemento). A resposta revela o retrato. São 10 rodadas, teclas 1–4 e Enter. No fim, as dez estrelas da partida abrem a ficha.
  - **Pôr em órbita** (clique simples no buraco negro; o duplo clique continua ejetando): um estilingue gravitacional com física de verdade (órbitas de Kepler). Puxe a estrela da vez no anel de fora e solte; a mira mostra só o primeiro segundo da trajetória. Uma volta inteira sem cair no horizonte, escapar ou bater em quem já orbita põe a estrela em órbita (+1), e ela fica girando com rastro. Órbita quase circular vale +2. São 3 vidas, e no fim quem ficou em órbita abre a ficha.
- **Céu do Tethys: Camadas abrem dentro da barra.** Clicar em "Camadas" (ou L) faz o próprio vidro da barra crescer para baixo, com animação, em vez de soltar um menu por cima do céu.
  - Duas linhas com o rótulo à esquerda: Céu, e Em foco (que avisa "escolha uma estrela" quando não há nenhuma).
  - A seta do botão gira, e Esc fecha.
  - O hover de cada cápsula abre com uma frase curta do que a camada desenha.
- **Céu do Tethys: revisão da tela.**
  - **Nome uma vez só:** as constelações com o nome em arco sobre o emblema mostram embaixo só "✦ 18 estrelas", e a etiqueta continua clicável. As outras seguem com o nome.
  - **Pontes:** somem ao passar por cima de outra constelação. As etiquetas têm fundo quase opaco, então nenhum traço atravessa o texto.
  - **Buraco negro:** o nome vai para o lado com menos estrelas (só troca de lado com folga, para não pular), e os nomes das constelações desviam dele.
  - **Enquadrar:** na primeira vez na sessão e com 0/F, o zoom e o centro saem das estrelas visíveis, em vez do zoom fixo que deixava o céu pequeno no meio.
  - **Sem estrela em foco:** o painel mostra um resumo do céu: contagem, a temporada, as maiores constelações e as pontes mais fortes, todas clicáveis. Recolhido, mostra a temporada (o Resonator mais novo) e leva até ela.
  - **Barra de cima numa linha:** as camadas do céu e as relações foram para o menu "Camadas n/m ⌄", e os filtros de elemento e raridade ficam à vista.
  - **Legenda** recolhível no canto: o que é traço fino, traço com brilho, ponte, estrela-guia e buraco negro.
  - **Atalhos do rodapé:** aparecem por 10 s ao entrar na tela e depois viram um "?". O clique no "?" (ou a tecla ?) fixa ou esconde a lista.
- **Barra lateral, dock do Observatório:** quando "✕ Fechar" não cabe ao lado do título, o botão vira um quadrado só com o ×, sem cortar o texto. Em barra estreita o mini-mapa encolhe, os pontos das camadas descem para uma linha própria na largura do card e o "sem foco" usa reticências em vez de sair do card.
- **Barra lateral:** a pílula "Mais ⌄" ganhou uma faixa própria sob o menu e não cobre mais o último item.
- **Céu do Tethys: traço das constelações sem piscar.** Com as estrelas se mexendo, duas ligações de tamanho quase igual se revezavam a cada quadro (dava para ver na Nova Federação). Agora cada constelação mantém o mesmo traçado até o novo ficar bem mais curto (mais de 4%) ou os membros mudarem. Vale para todas.
- **Convene: hero e abas por aba.**
  - **Hero com o resumo de cada aba**, sempre a partir dos tiros guardados. Na troca, o resumo novo entra subindo um pouco.
    - **5★ obtidas:** total, 50/50 vencidos, Ressonantes e armas, repetidas, e os retratos das mais novas (anel vermelho quando perdeu o 50/50).
    - **Sorte:** média de tiros por 5★, a mais rápida e a mais cara, a porcentagem de 50/50 vencidos e cada 5★ como ponto numa escala de 0 ao pity máximo, com a linha da média.
    - **Coleção:** Ressonantes 5★ que vieram e armas 5★, com um quadrado aceso por 5★ do jogo.
    - **Linha do tempo:** dias com tiros, o período, o dia mais cheio e uma barra por semana com pontos dourados nas semanas de 5★.
    - **Histórico:** total de tiros, o Astrite equivalente e as raridades numa barra só.
  - **Abas:** contagem discreta ao lado do nome (5★ obtidas, Coleção, Histórico). Depois de uma importação com tiros novos, aparece um pontinho nas abas com novidade até você abrir cada uma.
  - **Atalhos:** as teclas 1 a 6 vão direto para a aba, e Ctrl+Tab e Ctrl+Shift+Tab andam entre elas. O atalho aparece no hover.
  - **Entrada pelo lado certo:** a aba nova entra deslizando do lado de onde veio. Só o desenho anda; o layout fica parado.
- **Convene: trilha do hero viva.** Ao abrir a tela, os quadrados acendem em onda até o tiro atual. Cada um cresce do centro com um clarão, e as 4★ abrem um anel roxo quando a onda passa. Depois de importar, só os tiros novos acendem; com uma 5★ nova, a trilha recomeça do zero. O "próximo tiro" respira devagar. Com "reduzir movimento" ligado, nada anima.
- **Convene: animação nas abas.** O sublinhado desliza até a aba escolhida: a ponta da frente sai primeiro, então ele estica no caminho, com um brilho fraco enquanto se move. A cor das abas entra e sai suave no hover. O conteúdo da aba nova aparece subindo um pouco, e o histórico ao lado junto. Com "reduzir movimento" ligado, a troca é imediata.
- **Plano de farm: total em grupos e "pronto".**
  - **Faixa de números** no topo: quantos materiais estão prontos (com barra), o crédito, o EXP de nível (e em quantas poções) e quantos Resonators.
  - **Grupos pelo que o material sobe:** Ascensão, Ascensão e habilidades, Habilidades e nós, EXP de nível. O crédito sai da grade e vai para a faixa. As células usam a largura toda, então os nomes cortam menos.
  - **Marcar como pronto:** o clique num material do total marca que você já tem. Ele fica apagado, com visto, e desce para o fim do grupo. Fica guardado; "Desmarcar todos" limpa.
  - **Hover** mostra para quê é cada material (ascensão, habilidades, nós, EXP) e, com mais de um Resonator, quanto vem de cada um.
  - **Cards da esquerda:** fileira com os ícones dos materiais de cada Resonator e quantos estão prontos. "0 de 0 habilidades" some quando a ficha não tem habilidade com níveis. A Mesa aberta no plano não repete o botão de marcar nem a nota do EXP.
- **Plano de farm vazio:** em vez de um aviso solto, os três passos numerados, uma prévia apagada de como o total fica e uma fileira "Comece por um destes" (planos com ajustes guardados, favoritos, vistos por último e os mais novos da fonte). Um clique soma o Resonator ao plano e já abre o card em Editar.
- **Convene: banners de agora, planejador e coleção.**
  - **Banners de agora:** os 5★ em destaque hoje (Ressonantes em cards altos com a arte inteira, armas numa fileira mais baixa), com reprise ou novo, as cópias no histórico (S/R), o pior caso com o seu pity e quanto falta para o fim. A agenda vem do `schedule.json` do [tide-tracker-data](https://github.com/ethanxiang6/tide-tracker-data), refeito todo dia a partir da Wuthering Waves Wiki (CC BY-SA). Só entram as entradas confirmadas. O app guarda uma cópia local (`banners.json`) e baixa de novo a cada 6 h.
  - **Planejar:** Astrite e bilhetes que você tem; cada banner mostra se cobre o pior caso, com uma barra. Os números ficam guardados.
  - **Cards de pity:** a sua média no banner ao lado do número ("passou da média" em dourado), "+N" com os tiros novos da última importação, hover com as 5★ do banner e o custo de cada uma e as 4★ desde a última 5★, e um lugar marcado no card sem 5★.
  - **Coleção:** nova aba com todas as 5★ da biblioteca, acesas as que vieram no seu histórico, com S/R.
  - **Menu ⋯:** um painel só, com o campo de colar sempre à mão, um aviso só por vez e os números da última importação.
  - **Correções:** o histórico ao lado do Pity fica preso sob as abas enquanto a página rola; abas e barra do histórico opacas (nada aparece por baixo com o hero recolhido); artes com fundo próprio somem perto das bordas, então a borda dos cards não some mais; degradê no topo do hero.
- **Convene: abas e um histórico novo.**
  - **Abas:** Pity agora, 5★ obtidas, Sorte, Linha do tempo e Histórico viram abas, cada uma com a própria rolagem. Não precisa mais rolar até o fim para ver o histórico.
  - **Por trecho de pity (padrão):** o histórico vem agrupado por 5★. Cada trecho fica fechado numa linha com o retrato, o 50/50, as datas, uma faixa de tiros e o custo; o clique abre os tiros. As 3★ viram quadradinhos e só 4★ e 5★ aparecem em carta.
  - **Multis por dia:** um cabeçalho por dia, com os multis lado a lado. **Tabela:** uma linha por tiro, virtualizada. As duas abrem em "Com 4★".
  - **Barra presa e régua de meses:** filtros, busca (`/`) e contagem ficam presos no topo. À direita, uma régua com os meses e os retratos das 5★ leva a qualquer ponto com um clique ou arrastando.
  - **Painel ao lado do Pity** (tela larga): clicar num banner mostra os trechos dele ali mesmo, numa segunda coluna da mesma rolagem. A importação foi para o menu ⋯ do hero.
  - **Pista de sorte:** cada trecho mostra a escala inteira até o pity máximo. A 5★ é um losango no ponto em que saiu, o resto da pista fica apagado e, no trecho em andamento, o próximo tiro pulsa. Uma 5★ antes da metade do máximo fica com o número dourado ("cedo"). A arte da 5★ surge pela direita da linha.
  - **Régua de meses à esquerda:** o ano aparece quando muda, o mês do topo da tela fica aceso e a parte visível vira um trecho aceso da linha. Os retratos das 5★ ficam na altura do mês, lado a lado quando se juntam.
  - **Sem cortes secos:** a lista some num degradê sob a barra e no pé da tela, e a arte dos cards de banner some pelo pé.
- **Convene: linha do tempo, voo até a ficha e volta, banners ligados ao histórico.**
  - **Linha do tempo:** uma faixa por banner com a densidade de tiros e cada 5★ como retrato na data. O contorno é vermelho quando perdeu o 50/50.
  - **Voo de ida e volta:** clicar numa 5★, num tiro do histórico, num retrato do 50/50, numa barra do gráfico ou num retrato da linha do tempo abre a ficha com a imagem voando até o topo dela. Ao voltar, a imagem volta voando para o card (`motion::fly_back`).
  - **Banners e histórico:** o card do banner filtrado fica marcado ("no histórico ↓"), e clicar de novo desfaz o filtro. O histórico mostra uma faixa com o pity, o chip e os números do banner, mais "Todos os banners ✕". Linhas com 5★ ganham um fundo dourado leve.
  - **Fundos:** o brilho atrás das artes virou um degradê suave, sem anéis. A arte some pela própria opacidade, sem véu escuro por cima, com os cantos do card. As armas ganham um brilho mais fraco.
- **Convene, fase 3: 5★ obtidas e Sorte.**
  - **5★ obtidas:** um card alto por 5★ com a arte, o banner, o selo ×N das cópias, a barra de custo, os tiros e a data. A mais recente ocupa duas colunas, e "perdeu o 50/50" aparece em vermelho. Clique abre a ficha.
  - **Sorte:** a 5★ mais rápida e a mais cara (fora do Novato), o 50/50 vencido em ordem com retratos ✓/✕, os números da conta (tiros, 5★, 4★, Astrite) e o gráfico Tiros por 5★ com a sua média.
  - **Bordas:** as artes dos cards respeitam os cantos e não passam da borda no hover. O hero usa a mesma margem do conteúdo, e os nomes longos são cortados com "…".
- **Tela Convene e pity, fase 2.** Ferramentas → Convene e pity agora abre a tela:
  - **hero** com o pity do destaque, a garantia do 50/50 e a trilha de tiros desde a última 5★ até o pity máximo, com a arte da última 5★;
  - **um card por banner**, com o pity, uma trilha em miniatura, a última 5★ e quanto falta em Astrite. Clicar no card filtra o histórico;
  - **histórico** em linhas de multi, com o pity em cada tiro. Tiros avulsos do mesmo dia ficam numa linha só;
  - **importação** pelo botão "Atualizar do jogo" ou colando a URL ou o caminho do log, com progresso. Ela roda numa thread e soma ao que já está guardado;
  - estado vazio com os três passos para a primeira importação.
- **Histórico de Convene, fase 1 (dados e CLI).** O `tethys-sync convene` importa o histórico de convocações da conta:
  - `import`: acha a URL nos logs do jogo (pastas comuns e as que o registro do Windows conhece), lê `--log` ou recebe `--url` (`-` lê da entrada padrão);
  - `status`: pity 5★ e 4★ de cada banner, garantia do 50/50, média por 5★ e as 5★ com o custo;
  - `export`: todos os tiros em JSON ou CSV;
  - `logs`: os logs achados e se têm a URL.

  O histórico **só cresce**: cada importação soma ao que já está no `tethys.db`, sem duplicar. Os tiros que o jogo já não mostra continuam guardados. As tabelas `convene_*` ficam fora do esquema da biblioteca, então nenhum sync ou migração as apaga. A URL com o token nunca é guardada. Ver docs/CONVENE.md.
- **Constelações com a figura do emblema da região.** Huanglong, Rinascita, Nova Federação, Lahai-Roi e Costa Negra:
  - as estrelas ficam no contorno do emblema oficial;
  - o emblema aparece fraco ao fundo e acompanha órbitas, giro e zoom.
  
  O sync passa a trazer os países com o emblema: Encore `arearp`, mais duas ligações conferidas na navegação "Resonators" da wiki. Ver docs/SKY.md.
- **Céu mais vivo**, com as constelações tratadas como discos:
  - **Órbita sem atropelo.** As constelações podem encostar de leve, mas não se sobrepor, com ou sem zoom. O raio de cada disco acompanha o zoom.
  - **Emblema revelado.** Ao focar uma região, o emblema se desenha num giro de relógio, e o nome da região corre pelo arco de cima.
  - **Pontes entre regiões.** Curvas suaves ligam as regiões que mais jogam juntas nos times oficiais, na mistura das duas cores.
  - **Busca por região.** "Rinascita" traz a estrela-guia e os membros primeiro.
  - **Passeio (T).** Visita as constelações uma a uma, com ◀ ▶ e barra de progresso. Esc ou um clique encerram.
  - **Estrelas novas.** Quem chegou no último sync nasce com anéis e ganha a etiqueta "novo" até ser aberta.
  - **Temporada.** A região do Resonator mais recente tinge o céu de leve.
- **Constelações conferidas na wiki:**
  - Mengzhou reúne Hsin, Suoming, Jingran e Qingxiao, com emblema;
  - Lily entra em Nova Federação;
  - Lucy e Rebecca formam Colaboração, com o emblema de Night City;
  - Fractiverso (Denia e Phrolova) ganha emblema.

  Os emblemas fornecidos vêm embutidos no app. Nenhuma estrela fica solta.

### Corrigido
- **Órbita com a camada Constelações:** os discos passam a contar o emblema, o nome no arco e a etiqueta. Antes, as estrelas não se tocavam, mas os desenhos se cobriam, por exemplo o emblema de Lahai-Roi sobre o nome de Nova Federação.
- **Passeio:** as setas ← → do teclado passam a navegar entre as constelações. Antes, o botão ✦ recém-clicado ficava com o foco e bloqueava as setas.

## [0.1.0 · 2026-12-08] — Céu com órbitas, Sentinela, ícone novo e release

### Adicionado
- **Fundo vivo na ficha do Resonator**, tirado do banner:
  - paleta de 4 cores (dominante, secundária, destaque e sombra) por histograma de matiz, usada na aurora do hero;
  - **véu de cor**: a matiz da dominante, com saturação contida e escura, desce do hero e some em 520 pt; a base do hero fecha na cor exata do véu (sem emenda) e o destaque acende atrás do personagem. A primeira versão, com o banner desfocado atrás da página toda, virava mancha (amarelo escurecido = oliva) e saiu;
  - profundidade pelo mouse: banner e personagem se movem alguns pixels, em sentidos opostos;
  - trocar de Resonator mistura a cor antiga na nova em 400 ms;
  - a paleta fica no `tethys.db` (tabela `ambience`, chave sha256 do banner): a arte grande só é decodificada uma vez.
  - Com "Reduzir movimento", não há paralaxe.
- **Constelações por região → afiliação → casa → nome → time** (`sky_groups`, ver [SKY.md](SKY.md)). Substitui o agrupamento por modularidade (Louvain). Com os dados atuais: 9 constelações (ex.: Lahai-Roi com Lucy e Rebecca, Costa Negra com Guardiã e Camellya); só Lily fica solta. O hover mostra o caminho de cada estrela.
- **Constelações do Sentinela**: Time 1 e Time 2 como figuras, integradas às Facções (chips "Time N · facções", facções aliadas acesas).
- **Segundo time** na ficha do Resonator (seletor Time principal / Segundo time).
- **Órbitas** (camada nova): Kepler em dois níveis em volta de uma **singularidade central** (buraco negro supermassivo com disco, braços de matéria e anel de Einstein). Estrelas soltas acompanham a constelação vizinha, um passe de separação impede ícones sobrepostos e há uma zona proibida em volta do núcleo.
- **Buraco negro** com novos recursos: arrastar para engolir (espaguetificação e jatos), resgatar com um clique, duplo clique ejeta todas com onda de choque, lente fraca permanente e nomes do disco no hover.
- **Ícone do app novo**, desenhado em código: um buraco negro visto de lado (disco de acreção, arco de lente, anel de fótons) e uma estrela de quatro pontas caindo em espiral. Usado na janela, na barra de tarefas, na marca da barra lateral e no `tethys.ico` do pacote.
- **Release automatizado** (`npm run release`, ver [BUILD.md](BUILD.md)): clippy `-D warnings`, testes, build, zip, `SHA256SUMS` e manifesto `latest.json` para o auto-update.

### Corrigido
- A entrada animada da ficha repetia ao minimizar e restaurar a janela. Agora toca só ao navegar até ela (`Ctx.entered`).
- As camadas de céu (Sinergia, Constelações, Céu vivo) não funcionavam em Linha do tempo e Elementos.
- O retrato do dock "flutuava" em páginas curtas, sem rolagem.
- Sonatas com `?`: os efeitos usam o texto já preenchido da ficha do Echo quando a lista ainda tem `{n}`.
- O time da Cartethyia (e o de outras variantes do Rover) só aparecia pelo Rover: as variantes publicadas com outro id são canonizadas. Auditoria: 61 de 61 Resonators com time.
- No modo Órbitas, o zoom e o foco ao clicar numa constelação miravam a posição antiga, e a convocação e a volta da ficha erravam a estrela.
- Elemento desconhecido ganha uma cor estável por hash, em vez de cinza.

### Removido
- O emblema "Tethys" (radiotelescópio) no centro do céu, trocado pela singularidade.

---

## [2026-12-08] — App Rust: farm, armas e acabamento

### Adicionado
- **Céu do Tethys é o Início** (`views/sky.rs`; o antigo painel em `views/home.rs` saiu do roteamento). O mapa ocupa a tela toda; os controles flutuam em vidro escuro por cima:
  - arranjos **Sinergia** (grafo de forças pela coocorrência nos guias oficiais), **Linha do tempo** e **Elementos** (um aglomerado por elemento, em espiral), com as estrelas voando entre eles (teclas 1 2 3);
  - camadas da estrela em foco, **uma ligação por par** (equipe + quem leva do mesmo par viram um arco só, com rótulo "vaga 1 · leva 6/6"; antes saíam dois arcos, ex.: Aemeath × Lynae);
  - **Armas**: as recomendadas orbitam a estrela em foco como planetas (clique abre a arma) e as linhas vão a quem divide armas recomendadas;
  - filtros de elemento (Shift+clique: só um) e de raridade; busca (`/`), Enter centraliza e seleciona;
  - **Shift+clique** traça a rota de sinergia mais forte entre a estrela selecionada e outra;
  - zoom de 50% a 800% (roda, + −, botões no canto), 0/F enquadra; todas as estrelas cabem no enquadramento, abrindo espaço para o painel;
  - inspetor flutuante (I) com a arte do Resonator, números, favoritar, centralizar, rota, equipe, armas, mais ligados, quem leva e farm;
  - entrada com pulso de calibração que sai da estrela em foco (selecionada ou vista por último), na cor do elemento dela, e acende as outras conforme passa; parado e sem seleção, o céu não pede quadros;
  - painel de controles em duas linhas separadas por um fio: marca + "N estrelas" (ou "N de M" com filtro) + arranjos; embaixo, grupos rotulados **Camadas** (chips com quantas relações a estrela em foco tem em cada) e **Filtrar** (bandeja de elementos com ponto aceso, raridade Todas/5★/4★ com pílula deslizante, × limpa);
  - rodapé com as teclas em keycaps; pontos de ligação marcados "◆ N"; "Mais ligados" com barra relativa no lugar do texto repetido.
- **Observatório** na barra lateral (no lugar do "Aberto agora" quando o Céu está aberto): mini-mapa vivo com o retângulo da câmera (clique/arraste move, duplo clique enquadra), a estrela em foco e as camadas como índice que liga/desliga. Sem linha de título: "Observatório" e o arranjo ficam por cima do mapa, que cresceu (96 → 136 px) e repete o pulso de entrada do céu. A barra lateral não recolhe mais ao abrir o Céu.
- **Outros times** (antes "Quem leva", no Céu e na ficha): todos os times de outros Resonators em que a estrela entra (sem o limite de 24 arcos); no time do guia mais curtido, um fio liga quem leva ao colega de vaga, que acende com "no time de X". O inspetor lista cada time com os dois retratos, o papel (titular/alternativa/só em outros guias), o colega e N/M guias.
- Céu: chips e controles sem brilho (cor chapada discreta); ícones de elemento maiores (21 px numa bandeja de 30 px); clarão da entrada mais suave. Mini-mapa desenha as ligações da estrela em foco.
- Céu do Tethys em **tela cheia**: a barra lateral fixa sai e o céu ocupa também esse espaço. O **Observatório** (mini-mapa sem deformar, estrela em foco e camadas) flutua em vidro escuro no canto de baixo à esquerda; logo acima dele, o botão **Menu** (com o chip de sincronização ao lado) abre a barra. Ela vira uma coluna de verdade, sem véu e sem nada por cima do mapa: a coluna abre em largura (o céu e os filtros se reposicionam) e o menu **sobe de baixo para cima** com uma crista de luz; o Observatório **voa num arco**, com rastro de faíscas, até o lugar do "Aberto agora" da barra (mini-mapa, foco e camadas como pontos) e pousa com uma onda no contorno; o botão desce para o canto e vira "Fechar" (as linhas giram em ×). Esc, Ctrl+B, o botão ou navegar fecham, pelo mesmo caminho de volta.
- Céu: arranjo **Céu** (tecla 1): só as estrelas, espalhadas numa grade com tremor, sem ligações, constelações, planetas nem camadas; Sinergia, Linha do tempo e Elementos passam para 2–4.
- Céu: **constelações** mais vivas: cor própria por grupo, traçado (árvore mínima entre os membros) com brilho, névoa em duas camadas e brilho nas estrelas; as 3 maiores ganham ✦ e destaque; rótulo em pílula com a contagem, que desvia dos outros rótulos e dos painéis; com uma estrela selecionada, as outras constelações recuam.
- Céu: o botão **Fechar** pousa na barra, ao lado do título do Observatório; as dicas do rodapé começam depois do Observatório (não ficam mais por baixo dele); a barra aberta no Céu não reaproveita mais a animação de recolher da barra fixa (nada espremido ao abrir/fechar).
- Céu: **convocação** ao abrir a ficha (duplo clique, "Abrir ficha" do painel ou da busca): cometa, impacto e o **retrato do Resonator nasce da estrela** com órbitas e satélites girando, raios e nome/elemento/raridade subindo; a noite fecha atrás dele e o próprio retrato voa para o hero da ficha. **Volta** ao céu pelo caminho inverso: a câmera parte do mergulho e recua até onde estava, o retrato encolhe girando de volta para a estrela e ela devolve a luz (onda e faíscas).
- Céu: **busca /** com sugestões (retrato, elemento, raridade, posição no ranking de centralidade); campo vazio mostra os vistos por último; aceita nome, elemento ("fusão") e raridade ("5★"); ↑↓ passeiam com a câmera, Enter foca, Shift+Enter abre a ficha, duplo clique também.
- Céu: **Sinergia virou camada** e o arranjo **Céu** passou a usar o arranjo de sinergia (quem anda junto nos guias fica perto; teclas 1–3 para Céu, Linha do tempo e Elementos). O arranjo antigo de estrelas soltas saiu, junto com o traçado por elemento, que cruzava o céu sem sentido. Três camadas novas de céu: **Sinergia** (teia de fundo, tamanho por centralidade, ◆ e "Mais ligados"), **Constelações** e **Céu vivo** (Via Láctea com paralaxe, cintilação e uma **estrela cadente** que, de tempos em tempos, cai numa estrela de verdade e mostra o nome). Desligando tudo, fica um céu limpo. Ligar e desligar esmaece em vez de piscar.
- Céu: **constelações** com cara de carta celeste: o traço para antes de cada estrela; a estrela que dá nome ganha um brilho de quatro pontas. O **nome fica junto da própria estrela** (antes ficava no topo do grupo, longe dela). Ele é desenhado depois dos nomes das estrelas e só onde há lugar. **Clique no nome** seleciona e voa até a constelação.
- Céu: barra em **três cápsulas** (Céu · Filtrar em cima, Relações embaixo), cada uma com o título dentro. Chips menores e sem borda quando desligados; contagem só nas relações. A barra tem no máximo ~740 px: os grupos quebram em linhas em vez de esticá-la.
- Céu: constelações com algoritmos conhecidos, de ponta a ponta (*substituído na 0.1.0 pelo agrupamento por região/casa; ver acima*):
  - **Louvain completo** (Blondel et al., 2008): fase local + agregação. Antes só a fase local rodava e o céu saía fragmentado.
  - **Garantia de conexidade do Leiden** (Traag et al., 2019): cada comunidade é partida nas suas componentes conexas, então nenhuma constelação junta estrelas sem laço entre si.
  - O traçado é a **árvore geradora máxima** (Prim) na associação: cada traço é um laço real dos guias, mais grosso quanto mais forte. Sem laço, o traço sai tracejado.
  - Com os dados atuais: 8 constelações, 100% dos traços com laço.
  - Testes do Louvain e da partição, mais um diagnóstico `constelacoes_reais` (ignorado; roda com `-- --ignored --nocapture` e `TETHYS_DATA_DIR`).
- Céu: barra em duas linhas explícitas (Céu + Filtrar, Relações embaixo). A quebra automática cortava o grupo de Relações na borda.
- Céu: **foco só na estrela selecionada** (ou sob o ponteiro). Sem seleção, nenhuma fica em foco; o "visto por último" não é mais puxado sozinho. Voltar de uma ficha deixa aquela estrela selecionada. No Observatório, as camadas de céu viram uma linha de três chips e as relações seguem como índice (a lista não passa mais do card).
- Céu: painel da direita **recolhido por padrão**. Busca: trecho digitado em destaque no nome, ícone do elemento, ↵ na sugestão ativa e atalhos do rodapé como keycaps.
- Céu: preferências **salvas entre sessões**: arranjo, barra e painel recolhidos, camadas e filtros. As de antes são convertidas. O botão de recolher a barra usa o chevron do Lucide, que gira.
- Janela: **cantos arredondados** do Windows 11 (pedidos ao DWM, sem a borda colorida do sistema) e contorno fino do tema em volta da janela; maximizada, vai de ponta a ponta.
- Céu: barra de cima **recolhível** (seta lateral, tecla H): recolhe da direita para a esquerda e depois fecha a altura; painel da direita recolhe num **mini-card** (retrato, nome, "Abrir ficha"; tecla M), devolvendo a largura ao céu.
- Céu: ligações com **degradê** (cheias junto da estrela em foco, esmaecendo e afinando até o colega), fracas mais apagadas, anel de pouso na chegada; rótulos mais leves (ponto de cor + nome) e o detalhe só nas 10 primeiras.
- Constelações levam o nome do membro **mais votado** pela comunidade (curtidas do guia mais curtido dele na plataforma da Kuro; empate: número de guias, depois a centralidade).
- Céu: **duplo clique numa estrela** abre a ficha com uma estrela cadente na cor do elemento que cai nela, impacto, mergulho da câmera com riscos de velocidade e a noite fechando; o retrato voa da estrela até o hero.
- Céu: **planetas (armas)**: um clique dá o minifoco (raios até quem a tem como recomendada, 1ª recomendada mais forte, e a seção "Arma em foco" no painel); duplo clique abre a arma. Esc limpa.
- Céu: **matemática da sinergia**: a atração usa a associação normalizada (cosseno: guias juntos ÷ √(guias de cada um)), então suportes que entram em tudo não puxam o céu inteiro; **constelações** por modularidade (Louvain, fase local) com névoa e nome da estrela mais central; **centralidade** por PageRank define o tamanho das estrelas na Sinergia e os 5 "◆ #k"; o cartão de hover mostra constelação e posição no ranking.
- Céu: **pulso inteligente**: toca na primeira visita e ao voltar depois de 45 s fora; voltas rápidas entram direto; qualquer gesto o encerra; botão ao lado do zoom liga/desliga (salvo).
- **Escala da interface**: o padrão (0,8) agora aparece como **100%**; degraus 80/90/100/110/125/150/175/200%, e Ctrl+0 volta aos 100%.
- **Entrada da ficha do Resonator**: o banner acende e assenta (106% → 100%), a arte do personagem entra pela direita, uma faixa de luz na cor do elemento atravessa o hero, dois anéis saem do retrato, o nome e os dados sobem, e as seções chegam em cascata. Toca ao abrir e ao voltar à ficha; com movimento reduzido, nada anima.
- **Quem leva** na página do Resonator (seção Equipe e armas): o inverso da equipe recomendada (`Store::calls`). Resumo à esquerda (total e composição titular/alternativa/outros guias) e pílulas à direita com retrato, anel da fração de guias, papel e N/M; 18 visíveis e "+N" expande.
- **Visão geral** refeita: introdução como abertura em serifa grande com aspas; funções em combate em blocos de mesma altura; ficha com ícone de elemento e arma, estrelas na cor da raridade, fatos de mesmo valor seguidos numa linha só (ex.: origem e afiliação) e vozes em blocos com o idioma como tecla. As duas colunas têm a mesma altura. O prato especial ficou só em Perfil e história.
- Fundo **Meridiano** (novo padrão), com o tom **Modulação** (aço frio, puxa o elemento da página) ou **Lamento** (cinza rosado e carmim). Camadas:
  - grade de coordenadas quase invisível;
  - meridiano celeste enorme fora do centro, com marcas a cada 1°/5°/10° e graus;
  - varredura de calibração a cada 10 s e ao abrir a página;
  - holofote óptico no cursor: grade, cruzetas, losangos e coordenadas acendem por perto.
  - Respeita "Reduzir movimento" (sem varredura e sem inércia).
- Ícone do app desenhado em código (`icon.rs`, mesma linguagem do Meridiano): janela e barra de tarefas. `tethys.exe --export-icon <pasta>` grava `tethys.ico` (16–256 px) e PNGs, já exportados em `crates/tethys-app/assets/icon/`.
- Céu do Tethys refeito:
  - lente olho de peixe no cursor que transforma estrelas em retratos;
  - constelação = equipe recomendada da estrela em foco (sem cursor, a do último visto), com alternativas tracejadas;
  - rótulos com vaga, contagem por elemento e eixo com o primeiro e o mais recente pelo nome;
  - saíram as linhas por elemento, que liam como gráfico.
- Perfil e história:
  - Avaliação como laudo e Prato especial com o prato grande, na mesma altura;
  - leitor de Histórias e Lembranças: índice com número, tempo de leitura e prévia, texto em serifa com medida de leitura, e anterior/próxima;
  - substitui as oito linhas recolhidas.
- Prévia ao vivo do fundo em Configurações (três cards) e seletor de tom.
- `action_tip` (tooltip de ação com atalho em teclas) e `keycap`.
- Mesa de farm na página do Resonator (atual → alvo de nível, habilidades e nós; "Quem mais usa").
- Plano de farm global (`--view farm`) com edição inline e total geral; contador na barra lateral.
- `Store::usage()`: índice reverso material → Resonators/armas.
- `theme::gradient_rounded` e o ícone `BACKPACK` no subset Lucide.
- `scripts/cargo.js` e os scripts npm `test`, `build` e `sync`.
- Fontes secundárias Nanoka (armas recomendadas, EXP por nível, poções de EXP) e guias oficiais da Kuro (equipe recomendada), ligáveis em Configurações → Fontes de dados.
- Equipe recomendada: três cards com arte de corpo, elemento, funções oficiais (com selo "×N compartilhada"), concordância dos guias e alternativas.
- "Funções da equipe" (ideia 4): matriz função × membro com as compartilhadas em destaque no topo, uma linha ligando quem divide a função, contagem N/3 e a descrição oficial.

### Corrigido
- Memória: renderizador glow (OpenGL) no lugar do wgpu e cache de originais de 160 → 24 MB. Memória privada medida de ~376–420 MB para ~205 MB.
- Página do Resonator: as fichas de função sem quebra de linha alargavam a coluna de conteúdo, que passava por baixo da mesa de farm. Arsenal e carrossel iam junto.
- Arsenal: arma assinatura com arte grande e atributos no nível máximo, e recomendadas pelo jogo em linhas com ordem, atributos e passiva, num painel só.
- `Fit::Trim` (arte de objeto centrada pelo alfa) e `docs/DESIGN_QUALITY.md`.

### Alterado
- Links de termos nas habilidades: o pulo vai até a ocorrência exata do termo (não só ao topo da habilidade). O termo pisca na chegada e cliques seguidos percorrem as habilidades. O sublinhado fica colado no texto e é tênue nos termos sem destino.
- Tooltips no padrão do app: margem de leitura, largura de 340 px, atraso de 0,25 s, título com rótulo, corpo com destaques, links de destino e dica no pé. A passiva cortada mostra o texto inteiro formatado e explica os valores R1/R5. Todas as telas (barra lateral, navegação, catálogo, Echoes, armas, farm, Início) usam o padrão; nenhum `on_hover_text` cru sobrou.
- Barra de seções do Resonator no padrão "headroom": desliza para trás do hero ao rolar para baixo (180 ms) e volta ao rolar para cima, com o mouse no topo ou ao pular de seção. Não cobre mais o conteúdo.
- Página da arma: hero no padrão do Echo, barra de ajuste única e ascensão em tabela.
- Telas sem largura máxima; barra lateral com esmaecimento e pílula "Mais ⌄".
- Fontes de dados: endpoints num "Detalhes técnicos" recolhido.
- Início: o card "Fichas completas" virou "Armas".

### Removido
- Filetes coloridos no topo dos cards e bordas douradas de "concluído".
- Placeholder do slot de arma de assinatura quando não há uma 5★ de assinatura.

### Corrigido
- `npm run check` falhava ("'cargo' não é reconhecido") por uma entrada malformada no PATH do Windows.

---

## [2026-11-23] — v04: Redesign Completo com Lucian UX/UI Prompt & Dados Reais

### Adicionado
- **Integração Integral da Biblioteca Lucian UX/UI Prompt (`lucianlabs.dev/uxui-prompt`)**:
  - `#040 Expanding side rail`: Barra lateral com mola elástica spring suave e recolhimento sem descontinuidade.
  - `#046 Command palette`: Modal global com combobox inteligente, atalho `Ctrl+K` / `⌘K` e busca de comandos com glider deslizante.
  - `#050 Spotlight-tilt cards`: Cartões de operadores com inclinação 3D no cursor, reflexo de glare dinâmico e moldura de luz na cor do elemento.
  - `#098 Live metric with rolling digits`: Painel de métricas no Início com odômetro rotativo que anima dígitos individualmente e sparkline interativa.
  - `#169 Table relation map`: Mapa esquemático de relações de sinergia e suporte entre operadores no Comparador.
  - `#214 Living bento feature grid`: Grid bento na Home com microinterações distintas ao passar o mouse.
  - `#228 Cursor-lit glowing card borders`: Cards cujas bordas se iluminam dinamicamente ao movimento do mouse atravessando múltiplos cards.
  - `#233 Rotating-example AI prompt box`: Terminal de consulta da IA local com digitação animada de sugestões, borda cônica giratória e feedback de resposta.
  - `#433 Checkbox, radio and switch`: Controles com física elástica táteis.
  - `#070 Stacking toasts`: Notificações empilhadas com swipe-to-dismiss e feedback de terminal.
  - `#449 Pagination with spring`: Paginação com pílula que desliza com física de mola nos Operadores.
- **Dados Oficiais e Reais Verificados (Kuro Games / Wuthering Waves)**:
  - Fichas técnicas completas no nível 90 para The Shorekeeper (HP: 16.713, ATK: 288, DEF: 1.100), Jiyan (HP: 10.488, ATK: 437, DEF: 1.186), Yinlin (HP: 11.000, ATK: 400, DEF: 1.283) e Sanhua (HP: 10.062, ATK: 275, DEF: 941).
  - Kit de habilidades real com nomes oficiais (Origin Calculus, Chaos Theory, End Loop, Astral Chord).
  - Zero dado inventado, conforme regra inegociável do briefing.
- **Token Bridge Bloom ↔ Lucian (`.ux`)**:
  - Mapeamento completo dos tokens `--ux-*` para o tema Obsidian Black Shores Terminal (`--bg-void`, `--surface-1`, `--accent-cyan`, etc.).
- **Kanvas Tethys Preservado**:
  - Matriz de pontos regular de 24px com holofote radial reativo (spotlight) seguindo as coordenadas do cursor e constelações interativas em arcos bezier.

---

## [2026-11-22] — Bloom 6.0.0: Shorekeeper Obsidian & Starlight Violet

### Adicionado
- **Paleta Shorekeeper Obsidian & Starlight Violet**:
  - Transição de superfícies para grafite-ametista profundo e acolhedor (`--bg-void: #09050d`, `--bg-shell: #0f0916`, `--bg-base: #150d1f`, `--surface-1: #1d122b`, `--surface-2: #261838`), eliminando de vez o tom azul/índigo fosco rejeitado.
  - Acento primário luminoso no violeta/lavanda cósmico `#B7A0FF` (assinatura da Shorekeeper), com ciano estelar `#5DE0E6` e ouro celestial `#F5C869` (5★).
- **Cards com Retratos Artísticos SVG e Auras de 40%+**:
  - Remoção completa de iniciais de texto (SK, JH, etc.). Cada card agora possui um emblema ilustrado vetorial de alta precisão (Borboleta e anéis orbitais para Shorekeeper, Brasão solar do dragão para Jinhsi, Fênix para Changli, Rosa carmesim para Camellya, Lâmina de gelo para Sanhua e Marionete elétrica para Yinlin).
  - Auras elementais saturadas e vívidas em `rgba(var(--el-rgb), 0.42)`, com molduras geométricas orbitais e marca d'água técnica.
- **Toggle Fixo com Indicador de Anel Verde "0px"**:
  - Implementação fiel à referência visual do usuário: botão em `x:0, y:0` com anel concêntrico de pulso verde e badge `0px`, imune a saltos durante o colapso da sidebar.
- **Fusão Perfeita da Aba Ativa com Filetes Côncavos**:
  - Aba ativa com curvatura côncava milimétrica (`box-shadow: 6px 6px 0 6px var(--bg-base)`), fundindo-se sem costura com a área de trabalho.
- **Calculadora Interativa de Dano**:
  - Campos em tempo real para ATK, Multiplicador, Taxa Crítica e Dano Crítico com recálculo instantâneo de golpe crítico e dano médio.
- **Slider Dinâmico de Habilidade no Dossiê**:
  - Controle deslizante de nível (1 a 10) que recalcula dinamicamente multiplicadores e cura contínua.

### Alterado
- **Cores & Contraste**: Relação de contraste drasticamente ampliada; títulos em branco puro (`#FFFFFF`), texto primário em `#F6F0FC`, textos secundários em lavanda prateado (`#C9BDD8`) e bordas em `rgba(183, 160, 255, 0.16)`.
- **Kanvas Tethys**: Lanterna radial sintonizada no espectro de Tethys (`#B7A0FF` / `#5DE0E6`) com leitura de coordenadas em tempo real.

---

## [2026-11-22] — Bloom 5.0.0: Obsidian Depth — Redesign Premium Completo

### Adicionado
- **Paleta Indigo-Abissal com Profundidade**: Superfícies com subtons de índigo quente (`#060911`, `#0B0F1A`, `#101624`), eliminando pretos puros sem vida. Bordas em camadas translúcidas (`rgba(148,163,194,0.09)`) em vez de hex sólido.
- **Acento Bioluminescente (`#58C8F5`)**: Substituiu o neon agressivo `#00F2FE` por um ciano suave e sofisticado, fiel ao briefing da Shorekeeper. Ouro champagne (`#D4A85B`) para 5★.
- **Cards com Portrait Gradiente de Elemento**: Cada card de Resonator usa `color-mix()` com a cor do elemento para gerar um gradiente radial único no retrato, com moldura interna de borda sutil.
- **Iniciais Tipográficas em vez de Emoji**: Símbolos geométricos (SK, JH, CL, CM) substituíram os emoji genéricos nos retratos.
- **Código de Registro Fantasma**: Watermark `ARQ-RES-XXXX` a 3% de opacidade como marca d'água estrutural nos cards.
- **Concave Fillets via box-shadow**: Técnica de pseudo-elementos com `box-shadow` para curvas côncavas perfeitas nas abas ativas.
- **Lore em Cormorant Garamond**: Bloco narrativo com tipografia serifada quente (`--ink-lore: #E0D9CE`) e espaçamento editorial generoso.

### Alterado
- **Componentes inteiramente refeitos**: Todos os cards, botões, filtros, barras de progresso, skill cards e painéis foram redesenhados do zero, sem nenhuma dependência de lib externa (CSS puro).
- **Sidebar com identidade**: Logo da marca com gradiente ciano-púrpura, gradiente linear no item ativo, indicador lateral de 2.5px e tooltips flutuantes quando colapsada.

### Removido
- Tokens de cor mortos (`#08090C`, `#00F2FE`) e estética genérica de dashboard SaaS.

---

## [2026-11-22] — Bloom 4.0.0: Obsidian Linear & Dynamic App Shell Edition

### Adicionado
- **Topbar com Sidebar Toggle Fixo (`0px jump`)**: Controle de colapso ancorado no topo esquerdo que nunca se desloca horizontalmente quando a sidebar abre ou fecha.
- **Dynamic Tabs com Cantos Invertidos (*Concave Fillets*)**: Sistema de abas dinâmicas estilo Linear / Arc com fusão perfeita à superfície de trabalho via gradientes radiais invertidos.
- **Multi-Tab Workspace**: Permite abrir e manter instâncias simultâneas de Personagens, Dossiês, Builds, Calculadora e Pity Tracker.
- **Escopo Integral Sonalith**: Catálogo de Resonators, Dossiê com Skill Tree e Resonance Chain, Armas, Echoes (custos 1/3/4), Compositor de Builds (limite custo 12), Equipes, Calculadora de Dano determinística e Convene Ledger (pity até 80).
- **Kanvas Interativo Tethys (Shorekeeper)**: Matriz de pontos de 24px com lanterna radial estelar e nós de constelação responsivos ao cursor.

### Alterado
- **Paleta Cromática Obsidian Linear**: Superfícies escuras refinadas (`#08090C`, `#0E1015`, `#14171F`, `#1C202B`), eliminando excessos decorativos e priorizando clareza e densidade operacional.
- **Responsividade Total**: Todos os grids, cards e painéis adaptáveis com `minmax` e `clamp()`.

---

## [2026-11-20] — Bloom 3.0.0: Black Shores Terminal Puro & Shadcn / Radix Edition

### Adicionado
- **Arquitetura Shadcn / Radix Primitives**: Adoção de primitivas atômicas limpas (Button, Input, Select, Switch, Slider, Accordion, Card, Badge, Dialog ⌘K e Sheet lateral) com raio tático de 4px (`--radius: 4px`), garantindo portabilidade 1:1 para Dioxus Rust.
- **Ícones Vetoriais Lucide**: Integração de ícones vetoriais consistentes em todas as abas, botões de ação e componentes do terminal.
- **Kanvas Interativo Dot Matrix (Imagem 1)**: Matriz de pontos de 24px com lanterna radial (*spotlight*) sob o cursor que ilumina dinamicamente os pontos em ciano cirúrgico `#00F2FE` e nós selecionáveis.
- **Governança de Agente**: Instalação no escopo workspace (`.gemini/skills/`) de `frontend-design`, `grill-me`, `grilling` e `brainstorming`, com instruções em `GEMINI.md`.

### Alterado
- **Cromática Black Shores Terminal Puro**: Fundo migrado para preto carvão absoluto (`#050508`, `#090A0F`, `#0F1117`, `#161922`), eliminando saturação decorativa excessiva.
- **Contenção Estética**: Fim definitivo de colchetes e cantoneiras artificiais de IA; foco em espaçamento limpo, hierarquia tipográfica e funcionalidade clínica de terminal de inteligência.
- **Tipografia**: Manrope para controles Shadcn, JetBrains Mono para telemetria/códigos e Cormorant Garamond restrita ao corpo editorial de crônicas e lore.

---

## [2026-11-20] — Reformulação do Design System Bloom (Frontend Design & Shorekeeper Edition)

### Adicionado
- **Tela de Kanvas Interativo (ARQ-KNV-01)**: Módulo de visualização de grafos relacionais e constelações do arquivo Tethys.
- **Efeito Dot Matrix Grid & Spotlight**: Fundo em matriz ortogonal de pontos regulares com lanterna radial interativa que ilumina dinamicamente os dados sob o foco do cursor.
- **Arestas de Ressonância com Partículas**: Conexões curvas bezier com fluxo animado de luz entre operadores e entidades relacionadas.
- **Inspiração Canônica na The Shorekeeper**: Integração da paleta cromática, estética estelar e identidade da guardiã das Black Shores como centro visual do terminal.

### Alterado
- **Revisão Integral de Frontend Design**:
  - Eliminação de vícios de templates de IA (remoção de caixas repetitivas estilo SaaS card, fim de numerações decorativas artificiais, erradicação de ALL CAPS desnecessário e simplificação de botões de ação).
  - Princípio de contenção: "Gastar a audácia em um só lugar" — o Kanvas com a matriz de pontos é a experiência marcante central; a interface restante é quieta, elegante e estritamente funcional.
- **Paleta de Superfícies & Acentos**:
  - Superfícies migradas de preto neutro para tons abissais índigo-ardósia (`#070A13`, `#0B0F19`, `#101626`, `#162035`, `#1D2A45`).
  - Acento primário recalibrado para o ciano bioluminescente da borboleta espectral (`#58C8F5`).
  - Inclusão do acento ouro estelar (`#EBC778`) para nós mestres e raridade 5★.
- **PROMPT.md**: Seções 7 (Design System Bloom) e 8 (Telas) atualizadas para formalizar a Shorekeeper Edition e o Kanvas.
