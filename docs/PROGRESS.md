# Estado do projeto

> Atualizado em 2026-12-25, na versão **0.4.0** (as cenas vivas na ficha e a galáxia espiral do
> Céu). O que mudou em cada versão está no [CHANGELOG](CHANGELOG.md); este arquivo diz onde
> o projeto está e o que falta.
> O histórico das fases antigas (protótipo HTML e Bloom 4 a 7) fica no git.

## O que existe

App Rust (egui) para Windows e para a web (WebAssembly no GitHub Pages), com a biblioteca
sincronizada das fontes e guardada localmente.

| Área | Tela | Doc |
|---|---|---|
| Início | **Céu do Tethys**: quatro arranjos (Céu, Linha do tempo, Elementos, Convocações), a **Galáxia** (uma galáxia espiral, com todos em volta do buraco negro), quatro lentes e camadas de relação, constelações por facção, zoom do céu até o sistema de cada pessoa, máquina do tempo, céu em profundidade, minijogos e descanso | [SKY.md](SKY.md) |
| Arquivo | Resonators (catálogo e ficha completa), Armas, Echoes e Sonatas, Inimigos | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Planejamento | **Builds** (sistema de ecos do jogo, metas do guia), **Equipes** (times com quem você tem), Plano de farm | — |
| Conta | **Convene e pity** (histórico importado do jogo, planejador), exportar e importar a conta | [CONVENE.md](CONVENE.md) |
| Sistema | Fontes de dados, Configurações, Novidades, atualização automática | [DATA_SOURCES.md](DATA_SOURCES.md), [AUTO_UPDATE_PLAN.md](AUTO_UPDATE_PLAN.md) |

Distribuição: portátil (zip) e instalador (Inno Setup), publicados pelo CI quando um pull request
com versão nova entra no `main` ([BUILD.md](BUILD.md)). Web: [WEB.md](WEB.md).

## O que falta

- **Seções "em breve"** na barra lateral: Calculadora de dano, Facções, Regiões, Linha do tempo
  e Glossário. A calculadora precisa de fórmula de fonte documentada; sem ela, não entra.
- **O novo Céu:** as seis etapas do [CEU_NOVO.md](historico/CEU_NOVO.md) saíram na 0.3.0. Falta usar no
  dia a dia e ajustar.
- **Conferir na tela** a revisão de todas as telas. Na web, já foram vistas em 1440 px e em 390 px.
  Faltam: a janela do Windows, o Convene com histórico importado e com banners abertos, "Quem eu
  tenho", o cartão de habilidade do Céu e o Tab em cada tela.
- **Auto-update:** falta a etapa 6, assinatura ed25519 do manifesto
  ([AUTO_UPDATE_PLAN.md](AUTO_UPDATE_PLAN.md)).
- **`LICENSE` na raiz.** O `Cargo.toml` declara MIT, mas o arquivo não existe, e o release o
  inclui quando houver.
- **Limites das fontes**, que a UI já mostra como são:
  - a agenda de banners (tide-tracker) às vezes atrasa uma versão, e o Céu marca como "novo"
    quem está na biblioteca e ainda não tem data;
  - a Encore entrega o logo genérico `T_Logo_18` para Roya e Lahai-Roi (o da Nova Federação já
    vem embutido no app).

## Como retomar

```powershell
npm run dev
```

```powershell
npm run check
```

```powershell
npm test
```

O `npm run dev` recompila ao salvar e roda de uma cópia do executável, então o app pode ficar
aberto enquanto o cargo compila. Antes de entregar UI, passe o checklist do
[DESIGN_QUALITY.md](DESIGN_QUALITY.md).
