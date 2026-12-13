# Plano: atualização automática do TETHYS (portátil e instalado)

> Status: **etapas 1–5 e 7 implementadas**; falta a 6 (assinatura ed25519). Código:
> `crates/tethys-sync/src/update.rs` e `crates/tethys-app/src/updater.rs`.
>
> O que saiu diferente do plano:
> - **Novidades:** é uma tela do app lida do `CHANGELOG.md` embutido (`views/news.rs`), aberta
>   quando a versão muda (`news_seen` no `app.ron`). Isso dispensa o `--updated-from` e o
>   `pending_update.json` do instalado.
> - **Canal:** sem o seletor estável/beta. A URL `releases/latest` nunca aponta para um
>   pré-lançamento, então um canal beta exigiria outro manifesto.
> - **Extração do portátil:** com o `tar.exe` do Windows (o mesmo que gera o zip), sem o crate
>   `zip`.
> - **Rollback:** `.update\pending.json` conta as aberturas da versão nova. A segunda abertura sem
>   chegar aos 10 s (ou a um fechamento limpo) volta os `.old`, grava `.update\skip` (a versão não
>   é oferecida de novo) e um aviso que aparece em Configurações → Atualizações. Limite: se o exe
>   novo cair antes do `main`, quem desfaz é a pessoa (os `.old` ficam na pasta).
> - **Aplicar ao fechar, no instalado:** o setup recebe `/NORELAUNCH=1` e o `[Code]` do
>   `tethys.iss` não reabre o app.
> - **Builds de dev** (exe dentro de `target\`): o updater fica desligado. `TETHYS_UPDATER=check`
>   liga só a verificação e o download, para testar; aplicar continua bloqueado.

## Objetivo

O app se atualiza **sem a pessoa sair dele**: verifica em segundo plano, baixa e confere enquanto
ela usa, e aplica com um reinício rápido (o pior caso: a janela fecha e volta sozinha em ~1 s, na
mesma tela). Vale só para o **desktop Windows**, nas duas formas de distribuição:

| Forma | Como o app sabe | Como aplica |
|---|---|---|
| **Portátil** (zip) | não há `tethys.installed` ao lado do exe | troca os próprios arquivos na pasta dele |
| **Instalado** (setup) | há `tethys.installed` ao lado do exe | roda o `setup.exe` novo em modo silencioso |

Não entram aqui: a web (o GitHub Pages já serve sempre a última versão) e os builds de dev
(`target/` do repositório: o updater fica desligado).

## Por que não dá para trocar "a quente"

Um `.exe` em execução não pode ser sobrescrito no Windows, mas **pode ser renomeado**. Por isso o
fluxo é: baixar e preparar tudo em segundo plano, renomear o exe em uso, pôr o novo no lugar e
reiniciar. O reinício preserva o estado, porque o app já persiste a tela, os filtros e a rolagem
em `app.ron`.

## Fluxo

```
abrir app ──(10 s depois, ocioso)──► checar latest.json ──► versão nova?
                                                          │ não → checa de novo em 6 h
                                                          ▼ sim
                         baixar o artefato do mesmo kind (thread, com progresso)
                                                          ▼
                              conferir tamanho + sha256 (+ assinatura, fase 2)
                                                          ▼
                     "Atualização 0.1.5 pronta · Reiniciar" no rodapé da barra lateral
                                                          ▼ clique (ou ao fechar o app)
                portátil: troca de arquivos + relança │ instalado: setup /VERYSILENT + relança
                                                          ▼
                    nova versão abre na mesma tela e mostra "Novidades da 0.1.5"
```

### 1. Verificar

- URL fixa: `https://github.com/joaojsrbr/Tethys/releases/latest/download/latest.json` (o
  GitHub redireciona para o asset do último release). Sem token e sem API, então sem limite de
  taxa.
- Quando: 10 s depois de abrir (sem disputar com o primeiro quadro nem com o sync) e depois a cada
  6 h com o app aberto. Fica guardado `last_check` no `app.ron`.
- Compara `version` (semver) com `env!("CARGO_PKG_VERSION")`. Recusa um `schema` desconhecido e
  um `channel` diferente do escolhido (padrão `stable`).
- Escolhe o artefato com `target == "windows-x64"` e `kind` igual ao do app: `installer` se
  existir `tethys.installed`, senão `portable`.
- Sem rede, falha calada: só registra no log e tenta de novo na próxima janela.

### 2. Baixar e conferir

- Numa thread (`reqwest::blocking`, já usado pelo `tethys-sync`), streaming para
  `%TEMP%\tethys-update\<versão>\<arquivo>.part`, com progresso num `Arc<AtomicU64>` que a UI lê.
- Retoma com `Range` se o `.part` existir. Quando terminar, confere `size` e `sha256` e renomeia
  para o nome final. Hash errado: apaga e tenta uma vez mais. Na segunda falha, desiste até a
  próxima versão.
- Portátil: extrai o zip para `<pasta do exe>\.update\<versão>\` (crate `zip`; a mesma unidade
  de disco garante que a troca seja um `rename` atômico).
- Limite de banda: nenhum (≈ 12 MB). Com a janela sem foco ou minimizada, segue normal, porque é
  rede e não GPU.

### 3. Aplicar: portátil

Num módulo `updater::apply_portable`, chamado no clique ou no `on_exit`:

1. Copiar `conta.db` para `data\backups\conta-<versão-antiga>.db` (a conta é o que não se baixa
   de novo).
2. Para cada arquivo do pacote (`tethys.exe`, `tethys-sync.exe`, `tethys.ico`, `README.md`,
   `VERSION`):
   1. renomear o atual para `<nome>.old`, o que funciona mesmo com o exe rodando;
   2. mover o novo de `.update\<versão>\` para o lugar dele.
3. Se qualquer passo falhar: desfazer os renames (`.old` volta) e mostrar o erro no card.
4. Relançar: `Command::new(<pasta>\tethys.exe).arg("--updated-from").arg(<versão antiga>)`,
   com `DETACHED_PROCESS`, e fechar o processo atual (`ViewportCommand::Close`).
5. A versão nova, ao abrir com `--updated-from`:
   - apaga os `*.old` e a pasta `.update` depois de 10 s rodando bem (é o "healthy mark");
   - se ela cair antes disso, a próxima abertura vê os `.old` sem o healthy mark, restaura a
     versão anterior e avisa "A atualização falhou e voltamos para a 0.1.4". Isso é o rollback.

Alternativa pronta para os renames: o crate `self-replace` (trata o caso do exe em uso no
Windows). Avaliar na implementação; a lógica de rollback continua sendo nossa.

### 4. Aplicar: instalado

1. Fazer o mesmo backup do `conta.db`, em `%LOCALAPPDATA%\Tethys\backups\`.
2. Rodar o setup baixado:
   `tethys-<v>-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /LOG=%TEMP%\tethys-update\setup.log`.
3. O próprio Inno Setup fecha o TETHYS (`CloseApplications=yes`), troca os arquivos, atualiza a
   versão em "Aplicativos instalados" e reabre o app (a entrada `[Run]` com `Check:
   WizardSilent` em `installer/tethys.iss`).
4. O app passa `--updated-from` de outro jeito: grava `pending_update.json` (versão antiga e
   hora) antes de chamar o setup. A versão nova lê, mostra as novidades e apaga o arquivo.
5. Como é instalação por usuário (`PrivilegesRequired=lowest`), nada pede administrador.

### 5. Interface (sem cromo novo: vive onde o status já vive)

- **Rodapé da barra lateral** (o card de sincronização): mostra, por ordem de importância,
  "Baixando 0.1.5 · 42%", depois "0.1.5 pronta · Reiniciar" (botão) e, por fim, o status de
  sync de sempre.
- **Configurações → Atualizações**:
  - verificar automaticamente (ligado por padrão);
  - canal (estável / beta);
  - "Verificar agora";
  - a versão atual e a forma (portátil/instalado).
- **Depois de atualizar:** um painel "Novidades da 0.1.5" com o `RELEASE_NOTES.md` (o mesmo
  texto do release, que passa a ser publicado como asset), mostrado uma vez.
- Fechar o app com uma atualização pronta aplica no fechamento, sem relançar.

### 6. Segurança

- **Fase 1:** HTTPS só para `github.com` / `objects.githubusercontent.com`, mais `size` e
  `sha256` do manifesto.
- **Fase 2:** assinatura ed25519 do `latest.json` (`latest.json.sig`).
  - A chave privada fica num secret do Actions e assina no `release.js`.
  - A chave pública fica embutida no app (`ed25519-dalek`).
  - Manifesto sem assinatura válida é ignorado. Isso protege contra um asset trocado no
    release.
- **Fase 3 (opcional):** assinar o `.exe` com Authenticode, para o SmartScreen parar de avisar
  "editor desconhecido".

## Onde fica o código

| Peça | Onde |
|---|---|
| Manifesto, semver, escolha do artefato | `crates/tethys-sync/src/update.rs` (puro, testável, sem UI) |
| Download com retomada e hash | idem, usando o `Http` que já existe |
| Troca de arquivos, rollback, relançar | `crates/tethys-app/src/updater.rs` (só `cfg(windows)`) |
| Estado e progresso na UI | `updater::State` no `App`, lido por `sidebar.rs` e `views/settings` |
| Notas no release | `release.js` publica `RELEASE_NOTES.md` também como asset |

## Testes

- Unidade:
  - comparação semver, incluindo pré-release (`0.2.0-beta.1`);
  - schema e canal recusados;
  - escolha do `kind` pelo marcador.
- Troca do portátil numa pasta temporária, com sucesso, falha no meio (rollback) e queda antes do
  healthy mark.
- Integração: servidor HTTP local servindo `latest.json` + zip (o padrão dos testes do sync), com
  download, hash errado e retomada.
- Manual antes de ligar por padrão:
  - 0.1.4 → 0.1.5 portátil e instalado, com o app aberto numa ficha;
  - conferir que volta na mesma tela e que a conta está intacta.

## Etapas

1. `update.rs`: manifesto, semver, escolha do artefato e testes.
2. Download com progresso e hash, mais o card no rodapé da barra lateral (só "há versão nova",
   sem aplicar).
3. Aplicar no portátil, com backup, rollback e relançamento.
4. Aplicar no instalado (setup silencioso) e `pending_update.json`.
5. Configurações → Atualizações e o painel de novidades.
6. Assinatura ed25519 do manifesto (fase 2 de segurança).
7. **Pasta `TETHYS` → `Tethys`** (pedido à parte, entra no fim).
   - Hoje:
     - os dados do instalado e o fallback do portátil ficam em `%LOCALAPPDATA%\TETHYS`;
     - `resolve_default_data_dir` em `crates/tethys-sync/src/lib.rs` usa `"TETHYS"`;
     - o instalador novo já instala em `%LOCALAPPDATA%\Programs\Tethys`.
   - Trocar o nome em `resolve_default_data_dir` para `"Tethys"`.
   - Migração ao abrir:
     - se existir `TETHYS` e não existir `Tethys`, renomear;
     - o Windows não diferencia maiúsculas, então o rename de caixa é em dois passos
       (`TETHYS` → `Tethys.tmp-<pid>` → `Tethys`);
     - falhou (pasta em uso)? Segue usando a antiga e tenta na próxima abertura.
   - Ajustar textos e documentação que citam `%LOCALAPPDATA%\TETHYS`: `release.js` (notas do
     release), `installer/tethys.iss`, `docs/BUILD.md` e Fontes de dados.
   - Teste com pasta temporária: a migração preserva `tethys.db`, `conta.db` e `raw/`.
   - Decidir junto: o nome do repositório/pasta de trabalho (`D:\projetos\TETHYS`) também? Ele
     não afeta o app, só caminhos de dev (`scripts/`, `launch.json`).
