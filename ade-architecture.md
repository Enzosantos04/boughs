# Arquitetura do Boughs

O Boughs é uma ADE: um app desktop para rodar várias sessões do Claude Code em paralelo, na pasta do projeto ou cada uma no seu git worktree.

## Idioma

- **Interface:** inglês por padrão, com o português nas configurações. Os textos ficam em `src/i18n/`. Os erros vêm do `error.rs` em inglês, com um código que a interface usa para traduzir. Só os avisos do sistema têm o texto no Rust.
- **Código:** tudo em inglês, incluindo nomes, comentários, testes, mensagens internas e commits.
- **Divulgação:** em português do Brasil e em inglês.

## Escopo da v1

**Entra**

- Criar, listar, interromper, encerrar e retomar sessões do Claude Code
- Escolher o agente antes de abrir a sessão (na v1, só o Claude Code)
- Terminal de cada sessão na tela
- Trabalhar na pasta do projeto ou em um worktree e uma branch próprios
- Status da sessão: trabalhando, precisa de você, terminou
- Ver o diff e fazer merge
- Servidor MCP, para uma sessão criar e comandar outras

**Fica para depois**

- Codex e OpenCode (aparecem na tela como "Em breve")
- Daemon separado, para o agente continuar rodando com o app fechado

## Stack

| Parte | Tecnologia |
|---|---|
| Desktop | Tauri |
| Frontend | React, TypeScript, TanStack Query e xterm.js |
| Estilo | CSS Modules com variáveis CSS |
| Backend | Rust e tokio |
| Terminal | portable-pty |
| Banco | SQLite com sqlx |
| Git | Comando `git` instalado na máquina |
| Agente | CLI oficial `claude` 2.1.335 ou mais novo, já logado pelo usuário |

## Camadas do backend

```
React
  ↓ invoke
controllers      recebem a chamada, validam a entrada e devolvem DTO
  ↓
services         regras de negócio e orquestração
  ↓          ↓
repositories   infra
SQLite         PTY, git, claude, servidor de hooks
```

`domain` guarda as entidades e os enums, e pode ser usado por todas as camadas.

### Regras

1. Controller só chama service. Não acessa banco, PTY nem git.
2. Service não importa nada do Tauri. Ele emite eventos por um canal, e a camada de controllers repassa ao React.
3. Repository só lê e grava no SQLite. Não tem regra de negócio.
4. Infra só executa: abre processo, roda git, recebe hook. Não decide nada.
5. O React não guarda a verdade. O estado oficial fica no Rust.

## Estrutura de pastas

```
src/
  views/                      telas: início, linha do tempo, primeiro uso, configurações; StartView escolhe entre início e primeiro uso
  components/                 linha do tempo, painel da sessão, nova sessão, terminal
    Terminal/images/          imagens no terminal, com o protocolo gráfico do Kitty
  hooks/                      useSessions, useCreateSession, useProject, useTerminal
  context/                    estado de UI (sessão ativa, projeto aberto, configurações abertas) e o tema em uso
  i18n/                       textos da interface
  api/                        único lugar que chama invoke, com os tipos dos DTOs
  styles/                     variáveis e CSS global
  theme/                      temas que vêm com o app, contraste e como um tema vira CSS
src-tauri/conpty/             o console da Microsoft que vai junto no Windows
src-tauri/migrations/
  0001_create_sessions.sql
  0002_add_worktree_to_sessions.sql
  0003_add_prompt_to_sessions.sql
  0004_create_status_changes.sql
  0005_add_merged_at_to_sessions.sql
  0006_add_removed_at_to_sessions.sql
  0007_create_projects.sql
  0008_create_usage.sql
  0009_create_settings.sql
  0010_add_orchestration_to_sessions.sql
  0011_create_tasks.sql
  0012_add_order_to_projects.sql
  0013_create_themes.sql
  0014_add_place_to_sessions.sql
  0015_create_responses.sql
src-tauri/src/
  main.rs                     só chama o lib.rs
  lib.rs                      monta as dependências e inicia o Tauri
  error.rs                    AppError
  controllers/
    session_controller.rs     criar, listar, mostrar, digitar, interromper, encerrar, retomar, remover
    agent_controller.rs       listar os agentes
    project_controller.rs     abrir, listar, ordenar, remover e restaurar projetos
    program_controller.rs     conferir o Claude Code, o git e a conta do Claude, instalar o Claude Code
    diff_controller.rs        ver o diff, fazer merge
    file_controller.rs        achar, ler, abrir e mostrar os arquivos citados no terminal
    settings_controller.rs    ler e salvar as configurações
    theme_controller.rs       temas do usuário: listar, salvar, apagar, importar e exportar
    look_controller.rs        listar as fontes, ler a aparência de outro terminal
    worktree_controller.rs    ver o espaço dos worktrees e apagar
    update_controller.rs      procurar e instalar a versão nova
    notification_controller.rs  mostrar os avisos, abrir a sessão com o clique
    usage_controller.rs       uso dos planos do Claude e do Codex
    token_controller.rs       tokens e custo dos agentes, totais das sessões
    dto.rs
  services/
    session_service.rs        ciclo de vida das sessões
    project_service.rs        abrir, lembrar, listar, ordenar e remover projetos
    claude_service.rs         o Claude Code instalado e o login
    file_service.rs           decide quais caminhos do terminal podem ser lidos e abertos
    settings_service.rs       configurações do usuário
    theme_service.rs          confere e guarda os temas, lê e grava os arquivos
    look_service.rs           fontes do sistema e aparência do Ghostty e do Warp
    notification_service.rs   decide quais avisos do sistema enviar
    usage_service.rs          guarda o uso do Claude, pergunta o do Codex
    token_service.rs          lê o que há de novo nas conversas e soma os tokens
    worktree_service.rs       criar, comparar, fazer merge e remover
    orchestration_service.rs  atende as ferramentas do Boughs e acorda quem criou outras sessões
  repositories/
    session_repository.rs
    project_repository.rs
    usage_repository.rs
    token_repository.rs
    task_repository.rs
    settings_repository.rs
    theme_repository.rs
  domain/
    agent.rs                  AgentKind
    session.rs                Session, SessionId, SessionStatus, StatusChange
    usage.rs                  UsageWindow e a leitura do que cada agente informa
    tokens.rs                 Tokens, Response e a soma por dia, modelo, projeto e agente
    prices.rs                 quanto cada modelo custa na API
    hook.rs                   SessionReport, HookNotice, HookEvent, ToolUse
    status_tracker.rs         calcula o status a partir dos avisos
    worktree.rs               Worktree
    diff.rs                   Diff, FileDiff e a leitura da saída do `git diff`
    event.rs                  SessionEvent
    file.rs                   Places, o que é programa, imagem ou texto
    project.rs                Project, RecentProject, SuggestedProject e a ordem da lista
    settings.rs               Settings e os valores padrão
    theme.rs                  Theme e o que um tema precisa ter
    imported_look.rs          o que dá para trazer de outro terminal
    font.rs                   Font
    color.rs                  leitura das cores
    notification.rs           Notification e os textos dos avisos
    round.rs                  diz quando o trabalho de uma sessão acabou, uma vez por rodada
    orchestration.rs          ToolCall, News, Task e o que precisa de permissão
    mailbox.rs                mensagens que esperam a vez e o que o usuário deixou digitado
  infra/
    database.rs               abre o SQLite, configura o WAL e roda as migrations
    pty.rs                    abre o terminal, lê e escreve
    session_actor.rs          uma task por sessão, dona do processo
    claude.rs                 monta o comando e os hooks, faz o login, lê onde o Claude foi usado
    disk.rs                   soma o espaço de uma pasta, lê arquivos pequenos
    files.rs                  lê arquivos, pastas e links
    fonts.rs                  lista as fontes instaladas
    ghostty.rs                lê a configuração do Ghostty
    warp.rs                   lê as configurações e os temas do Warp
    git.rs                    executa o comando git
    codex.rs                  pergunta o uso ao `codex app-server`
    token_files.rs            lê os tokens nas conversas salvas pelo Claude Code e pelo Codex
    status_line.rs            entra na linha de status do Claude Code e mantém a do usuário
    executables.rs            localiza `claude` e `git` e confere a versão
    installer.rs              instala e atualiza o Claude Code
    hook_server.rs            recebe os avisos do Claude Code e as chamadas MCP
    toast.rs                  os avisos do Windows, com a logo e o nome do Boughs
    mcp.rs                    o protocolo MCP, as ferramentas e as instruções para o agente
```

## Frontend

- **Views, não pages:** são telas de um app desktop, sem URLs.
- **Tela inicial:** o app sempre abre nela. Mostra os projetos já abertos, com uma linha do tempo pequena de cada um, na ordem que o usuário escolheu. Nada muda de lugar sozinho: um projeto que precisa do usuário só ganha destaque na própria linha, e abrir um projeto não o move. Um projeto novo entra no topo.
- **Ordem dos projetos:** muda arrastando a alça da linha ou com `Alt+↑/↓`. O arraste usa eventos de ponteiro (`useRowDrag`), porque no Windows o Tauri fica com os do HTML, para receber as pastas soltas na janela. A ordem nova aparece antes de ser salva e volta se der erro.
- **Remover um projeto:** pelo X da linha ou com `Delete`. Sem sessões abertas, ele sai na hora, com "Undo" por 10 segundos, que também aparece no primeiro uso, se era o último. Com sessões abertas, a tela pede confirmação antes de encerrá-las, e não há "Undo".
- **Primeiro uso:** aparece enquanto não há nenhum projeto. Mostra se o Claude Code e o git foram encontrados, com um botão para instalar ou atualizar o Claude Code e outro para entrar na conta, a área para soltar a pasta e um exemplo da linha do tempo, desenhado com os mesmos componentes da real. Lista também os três últimos repositórios em que o usuário rodou o Claude Code. Para isso, lê só a pasta e a data de cada conversa no histórico local, e deixa de fora pastas temporárias e worktrees.
- **Configurações:** abrem pela engrenagem ou com `⌘,`, por cima da tela atual, que continua montada e não perde o que o usuário estava escrevendo. Ficam em abas, uma por arquivo, em `views/SettingsView/tabs/`; Aparência e Terminal têm a própria pasta. A busca procura nos nomes das opções, listados em `tabs.ts`: uma opção nova precisa entrar lá. O editor de temas ocupa o lugar delas enquanto está aberto.
- **Temas:** sete vêm com o app, em `src/theme/builtIn.ts`, e o usuário pode criar outros. Ele escolhe um claro e um escuro, e usa um deles sempre ou segue o sistema. O tema em uso vira variáveis de CSS no `<html>`; uma prévia usa as mesmas variáveis no próprio elemento. O `ThemeProvider` descobre o tema uma vez para o app todo, a partir das configurações, do sistema e dos temas do usuário, sem guardar uma cópia. Só quem precisa das cores no JavaScript, como o xterm, chama `useTheme`; o resto usa as variáveis e não renderiza de novo quando o tema muda. As cores que o usuário não escolhe, como o fundo de uma linha adicionada, são calculadas das outras. O editor avisa quando o contraste fica abaixo de 4,5:1. Para quem não mexe em nada, o app continua com o tema Boughs, escuro.
- **Abertura:** a janela nasce escondida e a interface a mostra com a primeira tela pronta, já no tema, para um tema claro não piscar escuro. Se a interface falhar, o Rust mostra a janela depois de 5 segundos.
- **Cor das linhas:** uma só ou uma por sessão, na ordem em que foram criadas. Essa ordem fica no banco (`place`) e nunca muda, então remover uma sessão ou reabrir o app não troca a cor das outras. Um subagente tem a cor da sessão dele. A cor nunca é o único sinal do status: a espessura e a ponta continuam dizendo o que acontece.
- **Aparência do terminal:** usa as cores do tema ou cores próprias. Os terminais abertos mudam na hora, sem perder o histórico. Do Ghostty e do Warp, o Boughs só lê os arquivos. Os temas que já vêm com o Warp ficam dentro do programa e não podem ser copiados.
- **Tela do projeto:** linha do tempo do projeto aberto, sem sidebar. Cada sessão nasce da branch principal na hora em que foi criada e corre até "Now". Uma sessão encerrada para no meio, com a ponta oca. Enquanto o agente trabalha, a ponta é um spinner; mais lento, se ele só espera as sessões que criou. Uma sessão nova cresce a partir da origem, e as outras deslizam para abrir espaço. Para a curva aparecer desde o começo, a linha pode sair um pouco antes da hora real (`placeLines`). Com o sistema em "reduzir movimento", ou com essa opção ligada na aparência, nada se anima.
- **Terminal:** clicar em uma sessão abre o terminal dela, um por vez. A tela anda para o lado, como uma câmera ao longo das linhas: o passado sai pela esquerda, as pontas e os nomes de todas as sessões viram uma coluna estreita, e o terminal ocupa o resto. Nada fica por cima da linha do tempo. O terminal já nasce no tamanho final, então a animação não faz o Claude redesenhar a tela.
- **Menu de um caminho:** passar o mouse em um caminho do terminal o sublinha e mostra o que fazer com ele. A interface só acha o que parece um caminho (`paths.ts`), e vira link o que o `find_paths` confirma. Como um caminho pode ter espaços ou estar quebrado em mais de uma linha, vários textos são testados, e fica o mais longo que existe. O Claude Code recebe todos os cliques do terminal, então `Ctrl`+clique (`⌘`+clique no macOS) em um link é interceptado antes do xterm. O menu não tira o foco do terminal.
- **Painel de arquivo:** mostra o arquivo ou a pasta ao lado do terminal, que se ajusta uma vez só. Em uma janela estreita, cobre o terminal, que mantém o tamanho e não recebe o que for digitado. O que está aberto pertence à sessão: abrir outra fecha o painel, e ver o diff não. A imagem é desenhada em um canvas, porque a CSP não aceita `blob:` nem `data:`.
- **Diff:** abre no mesmo painel, no lugar do terminal, com os arquivos, as linhas e o botão de merge. Um pontilhado mostra a volta para a branch principal.
- **Sessão com merge:** sai das linhas e vira um arco embaixo da branch principal, da criação ao merge. As que ficaram fora do período visível continuam no menu "merged sessions".
- **Sessão criada por outra:** sai da linha de quem a criou, logo abaixo dela, em uma linha mais baixa e mais fina. As que nasceram quase juntas dividem um galho; uma posterior ganha outro, à direita e acima, para nenhuma linha cruzar outra (`byOrigin` e `placeLines`). A linha da orquestradora fica mais clara e, enquanto as filhas trabalham e ela espera, mostra "Coordinating N sessions" e quantas há em cada status. Depois do merge, a filha fica apagada no grupo enquanto estiver aberta ou o merge estiver no período visível, e também no menu "merged sessions".
- **Subagente do Claude Code:** também ganha uma linha, como se fosse uma sessão criada por aquela em que roda (`withSubagents`), mas clicar nele abre o terminal dela. Não tem branch nem merge. Fica só na memória e some quando o turno acaba sem nenhum trabalhando.
- **Altura das linhas:** `roomy`, `dense` (só com grupos) ou `compact`, a primeira em que tudo cabe. A última rola.
- **Grupo com uma sessão aberta:** as linhas saem da tela, então o `GroupTree` redesenha quem criou quem entre as pontas e os nomes.
- **Período visível:** 2, 8 ou 24 horas, escolhido nas configurações. Uma sessão mais antiga começa na borda esquerda.
- **Nova sessão:** o usuário escreve o pedido, que é opcional, e escolhe o agente e onde a sessão trabalha. A última escolha fica gravada para a próxima. A primeira linha do pedido dá nome à sessão. Nada abre antes de ele clicar em "Start session". A lista de agentes vem do Rust.
- **Redimensionar:** o terminal só muda de tamanho quando o arraste para, porque cada mudança faz o Claude redesenhar a tela.
- **TanStack Query:** cuida de sessões e diffs. Quando algo muda, o Rust emite `sessions-changed` e o React busca a lista de novo. Nada avisa que um arquivo mudou, então o diff é lido de novo quando o status muda, quando a janela ganha o foco e a cada 10 segundos enquanto o agente trabalha.
- **Saída do terminal:** os bytes vão direto para o xterm.js, sem passar pelo Query nem pelo estado do React. No caminho, só saem os comandos de imagem (decisão 14).
- **Uso dos planos:** fica no rodapé, se o usuário não desligar, e na barra lateral e na aba Uso das configurações. O do Claude chega pela linha de status, só depois de uma resposta, e o Rust emite `usage-changed`. No Windows, ela roda no Git Bash ou, sem ele, no PowerShell, então o comando só usa o que vale nos dois: o app é achado pelo PATH da sessão, e a linha de status do usuário recebe os dados por um pipe. Se ela juntar vários comandos, o Boughs não mexe nela. O do Codex é perguntado ao abrir, ao focar a janela e a cada 5 minutos.
- **Tokens e custo:** vêm das conversas que o Claude Code e o Codex salvam no computador, lidas só com a aba Uso aberta, e a cada minuto enquanto ela está. De cada arquivo, só se lê o que é novo desde a última vez. Cada resposta entra uma vez, pelo ID: o Claude Code repete a mesma em várias linhas, e uma conversa pode ter a cópia de outra. O Codex não dá um ID, então vale o arquivo com o total acumulado. O que rodou em um worktree conta para o projeto dele. O custo é calculado na hora, com a tabela de `domain/prices.rs`, então corrigir um preço corrige o histórico. **Ao lançar uma versão, confira a tabela**: um modelo que não está nela aparece sem preço.
- **Context:** só estado de UI. Dado que vem do Rust fica no Query.
- **CSS:** cada componente tem seu `.module.css`. Cores, espaços e fontes vêm das variáveis em `styles/`.

## Fluxo: criar uma sessão

1. O React chama `create_session` com agente, repositório, prompt e se a sessão terá cópia própria.
2. `session_controller` valida e chama `session_service`.
3. `worktree_service` cria a branch e o worktree. Se um passo seguinte falhar, os dois são desfeitos. Sem cópia própria, este passo não existe.
4. `session_service` gera o `claude_session_id`, e `session_repository` salva a sessão como `Starting`.
5. `infra/claude` monta o comando com `--session-id` e os hooks, e o `session_actor` abre o PTY na pasta do worktree, ou na do projeto.
6. O terminal e o status passam a chegar ao React por canais separados.

## Decisões

### 1. Usar o CLI oficial do Claude

O Boughs executa o `claude` interativo dentro de um PTY. O login e a assinatura ficam com o CLI. O Boughs nunca lê, guarda ou reutiliza o token.

Não usar `--bare`: esse modo ignora a assinatura e não executa hooks.

### 2. Terminal e status em canais separados

- Terminal: bytes do PTY direto para o xterm.js, por um `Channel` do Tauri.
- Status: vem dos hooks do Claude Code. O Boughs não tenta adivinhar o status lendo a tela.

| Hook | Status |
|---|---|
| `UserPromptSubmit` | `Working` |
| `PermissionRequest` | `NeedsYou` |
| `PreToolUse` | não muda; mostra o que o agente está fazendo |
| `PostToolUse` | `Working`, se era o pedido que esperava por você |
| `PostToolUseFailure` | igual ao `PostToolUse` |
| `Stop` | `Done`; traz a última mensagem do agente e o que ainda roda em segundo plano |
| `StopFailure` | `Failed` |
| `Interrupt` | `Done` |

`Stop` não dispara quando o usuário aperta `Esc`; quem avisa é o `Interrupt`, que exige o Claude Code 2.1.335.

Detalhes vistos no Claude Code 2.1.358:

- Perguntas (`AskUserQuestion`) e planos (`ExitPlanMode`) também disparam `PermissionRequest`.
- Nenhum hook avisa que a permissão foi aceita: o `PostToolUse` só vem quando a ferramenta termina, o que pode levar minutos. Por isso, Enter ou o número de uma opção no terminal já volta a sessão para `Working`. Perguntas têm várias etapas e esperam o `PostToolUse`.
- Negar uma permissão dispara `Interrupt`.
- `SubagentStart` traz o ID e o tipo do subagente, mas não o nome. O nome vem do `PreToolUse` da ferramenta `Agent`, e o `PostToolUse` dela confirma qual é qual. Um `SubagentStart` sem essa chamada é do próprio Claude Code e não aparece.
- Um subagente interrompido não dispara `SubagentStop`. O próximo `Stop` diz quais ainda rodam, e os outros contam como encerrados (`domain/subagents.rs`).
- Um subagente pode pedir permissão a qualquer momento. A sessão fica em `NeedsYou` enquanto houver algum pedido aberto.
- `/clear` troca o ID da conversa, e o Boughs salva o novo.

Quando o processo termina, o `session_actor` avisa e a sessão vira `Stopped`, sem depender de hook.

`Done` quer dizer que o turno terminou. O processo continua aberto e aceita outro prompt.

### 3. Permissões respondidas no terminal

Na v1, o Boughs só avisa que a sessão precisa de você. A aprovação é feita no próprio terminal do Claude. Botões de aprovar e negar ficam para depois.

### 4. Uma task por sessão

Cada sessão tem um `session_actor`, que é o único dono do processo e recebe comandos por `mpsc`. Isso evita `Mutex` espalhado, e uma sessão travada não trava as outras. A leitura do PTY é bloqueante e roda em uma thread própria.

No Windows, o PTY pergunta a posição do cursor ao abrir e não mostra nada até receber a resposta. O console que vai com o app também pergunta qual é o terminal, e espera uns 3 segundos. Quem responde é o xterm.js, e a interface guarda o que ele envia até a sessão ter um ID.

### 5. Servidor de hooks só local

Escuta apenas em `127.0.0.1` e exige um token por sessão, para outro programa não forjar avisos. O token vai em uma variável de ambiente, porque a linha de comando é visível para outros usuários do computador.

Os hooks são passados em `--settings` e se somam aos que o usuário já tem; nenhum arquivo dele é alterado. Se o usuário limitar hooks HTTP (`allowedHttpHookUrls`, `disableAllHooks` ou o sandbox do Claude Code), os avisos podem não chegar e a sessão fica em `Starting`.

### 6. Worktree isola arquivos, não o ambiente

Portas e bancos ainda podem colidir entre sessões. Na v1, isso fica por conta do usuário.

### 7. Pasta do projeto ou worktree

Por padrão, a sessão roda direto na pasta do projeto, com `worktree` vazio, como no Orca. O worktree é uma escolha do usuário em cada sessão (`separate_copy`). Já foi o único jeito, mas não era viável: cada cópia instala e compila tudo de novo, e um projeto em Rust chegava a 7 GB por sessão.

Na pasta do projeto:

- **Isolamento:** não há. Duas sessões podem mexer nos mesmos arquivos.
- **Diff:** é tudo o que está sem commit na pasta, venha de onde vier (`in_place`). Por isso só aparece no painel, e não na linha de cada sessão.
- **Merge:** não existe, porque o trabalho já está lá.
- **Orquestração:** funciona. As filhas ganham worktrees, partem da branch em que a pasta está e voltam para ela.

Os worktrees ficam na pasta de dados do app.

Ficam fora do repositório do usuário, para não sujá-lo. Encerrar a sessão não apaga o worktree: ele só é removido quando o usuário mandar, nas configurações.

- A pasta se chama `<repositório>-<código>`. O código são 8 caracteres aleatórios.
- A branch leva as primeiras palavras do pedido, sem prefixo, porque ela pode ir para o remoto. Se o nome já existir, no repositório ou nas branches remotas que o git conhece, ganha um número: `<palavras>-2`. Sem pedido, é `session-<código>`.
- A sessão parte do último commit da branch atual. Mudanças sem commit ficam só na pasta do usuário.
- Se o usuário escolher uma subpasta, vale a raiz do repositório.
- Apagar um worktree não apaga a branch, e retomar a sessão cria a pasta de novo. O Boughs não apaga se a sessão estiver aberta, se houver mudanças sem commit ou se a pasta não estiver na branch da sessão. Só se perdem os arquivos que o git ignora.
- O Boughs recusa repositórios sem commits e HEAD fora de uma branch.
- **Pasta sem git:** ao iniciar ou retomar uma sessão nela, o Boughs roda `git init` e faz um primeiro commit com o que houver, porque cópias, diff, merge e sessões filhas precisam de uma branch para partir e voltar. A tela de nova sessão avisa antes de começar. Nada vai para um remoto.
  - Ficam fora do commit o que o `.gitignore` do projeto ignora, dependências e segredos comuns, como `node_modules` e `.env`. Essa lista vai em `.git/info/exclude`, para não criar um arquivo no projeto.
  - O git pode escrever o caminho de outro jeito (`C:/` no lugar de `C:\`), então as sessões e o projeto mudam de caminho juntos (`move_project`).
  - O Boughs não faz isso na pasta do usuário, nas que o sistema cria nela (como Documentos), em uma pasta que tenha outros repositórios dentro, nem se o commit passar de 1 GB. Nesses casos, sem o git instalado ou se algo falhar, a pasta fica como estava e a sessão roda direto nela, sem cópia, diff, merge nem filhas.
- Só conta como pasta sem git a que não tem `.git` nela nem acima. Se o `.git` existe e o git recusa o repositório, o erro aparece: a sessão nunca perde o isolamento em silêncio.
- Se a pasta virar um repositório depois, as sessões novas podem ter worktree e as antigas continuam direto nela.

### 8. Commit e merge

O diff compara o worktree com o commit em que ele se separou da `base_branch` e inclui o que ainda não tem commit, até arquivos novos. Para isso, o Boughs usa uma cópia temporária do índice do git, e o do agente não muda. Arquivos muito longos são cortados.

O merge só começa com o agente parado e roda no repositório original, que precisa estar na `base_branch` e sem mudanças pendentes. Arquivos novos do usuário não impedem, porque o próprio git recusa o merge se fosse sobrescrever algum. Se algo não estiver pronto, o Boughs avisa e não faz nada.

- **Commit:** se houver mudanças sem commit na sessão, o Boughs pede uma mensagem e faz o commit antes do merge.
- **Branch:** vale a branch em que o worktree está, porque o agente pode ter trocado ou renomeado a original.
- **Sempre com commit de merge** (`--no-ff`), para a sessão aparecer no histórico.
- **Conflito:** o Boughs aborta o merge e lista os arquivos. A sessão continua aberta, e o usuário pode pedir ao agente que resolva. O commit feito na sessão permanece.
- **Depois do merge:** a sessão é encerrada, mas a branch e o worktree ficam. Se ela for retomada, volta a ter uma linha própria e pode passar por outro merge.

### 9. Confiança na pasta

Em uma pasta nova, o Claude pode mostrar o aviso de confiança e segurar os hooks até o usuário aceitar. O Boughs não aceita por ele. Enquanto a sessão estiver em `Starting`, a tela orienta a conferir o terminal. Em um worktree, o Claude mostra o caminho do repositório original e pergunta se o usuário confia nele (visto no 2.1.358). Aceitar uma vez vale para os próximos worktrees do mesmo repositório.

### 10. Localizar `claude` e `git`

No macOS, um app aberto pelo Finder não herda o PATH do shell. Ao iniciar, o Boughs localiza os dois executáveis e confere a versão do `claude`. Se faltar algo, mostra o que instalar ou atualizar.

Se o `claude` não existe, um botão roda o instalador oficial (`claude.ai/install.sh`, ou `install.ps1` no Windows), que instala só para o usuário e não pede administrador. Se é antigo demais, o botão roda `claude update`, que respeita a forma como ele foi instalado. O botão aparece no primeiro uso, nas configurações e na nova sessão que falhou por isso. Nada é instalado sem o clique. O git não tem botão, porque cada sistema instala de um jeito.

No Windows, o npm põe no PATH um script, `claude.cmd`. Ele rodaria no `cmd`, que lê alguns caracteres do pedido como comandos, então o Boughs abre direto o `claude.exe` que vem no pacote. Se não achar, trata como não instalado.

### 11. Avisos do sistema

Saem do Rust, para funcionar com a janela minimizada. O usuário escolhe quais quer: sessão que precisa dele ou falhou, trabalho que terminou e uso acima de 80%. O de uso aparece uma vez por período.

- **Trabalho que terminou:** nunca, quando tudo terminar (o padrão) ou também a cada subagente. Subagente, aqui, é a sessão que outra criou.
- **Rodada:** começa quando a sessão trabalha e acaba no aviso, então cada rodada avisa uma vez só. A sessão principal terminou quando o turno acabou sem erro, nada dela roda em segundo plano, nenhuma filha trabalha e não há mensagem na fila. A novidade de uma filha conta como mensagem desde que sai, antes de entrar na fila. Sem isso, o aviso sairia cedo demais, logo antes de a orquestradora acordar.
- **Quando conferir:** a cada passo que pode ser o último: um hook, uma filha que fechou ou uma mensagem que deixou a fila.
- **Quantos subagentes:** os que trabalharam na rodada, em qualquer nível, mesmo que tenham falhado ou fechado. Se um deles ainda espera uma resposta, o aviso só diz que a sessão terminou.
- **Servidor em segundo plano:** enquanto a sessão principal deixar um rodando, ela não conta como terminada. O Claude Code não diz se a tarefa é um servidor ou um teste.
- **Com a janela em foco:** só avisa sobre uma sessão que não está na tela. Quem conta qual está é a interface, com `set_session_on_screen`.
- **Clique:** traz a janela para a frente e abre a sessão.
- **Windows:** o plugin de avisos do Tauri ignora a logo, então `infra/toast.rs` usa direto a biblioteca que ele usa. O nome e o ícone vêm do atalho que o instalador cria. Rodando do código-fonte não há atalho, e o Boughs registra um identificador só para isso, em `HKCU\Software\Classes\AppUserModelId\dev.boughs.desktop.source`.
- **macOS e Linux:** pelo plugin. O macOS mostra sempre o ícone do app; no Linux, a logo vai com o aviso.

### 12. Login

O botão "Sign in" roda `claude auth login`, que abre o navegador. Para saber se há uma conta, o Boughs usa só o campo `loggedIn` de `claude auth status`.

### 13. Orquestração por MCP

Uma sessão pode criar outras, acompanhar e juntar o trabalho delas. O modelo é o do Orca: quem orquestra encerra o turno, e o Boughs a acorda quando há novidade. O Boughs entrega um servidor MCP a cada sessão, em `--mcp-config`, no mesmo servidor local e com o mesmo token dos hooks. Nenhum arquivo do usuário é alterado.

| Ferramenta da orquestradora | O que faz | Pede permissão |
|---|---|---|
| `create_session` | cria uma sessão a partir do último commit da orquestradora, com um pedido ou uma tarefa do plano | sim |
| `list_sessions` | lista as que ela criou | não |
| `read_session` | status, relatório, última mensagem e arquivos mudados | não |
| `send_message` | responde, corrige ou dá mais trabalho; com `interrupt`, para o que a filha está fazendo; reabre uma encerrada | sim |
| `deny_permission` | nega o que a filha pediu ao usuário, com um motivo | sim |
| `merge_session` | faz o merge na branch da orquestradora; a sessão continua aberta | sim |
| `close_session` | encerra e tira da linha do tempo, junto com as que ela criou; branch e worktree ficam | sim |
| `create_task`, `list_tasks`, `remove_task` | plano de tarefas, em que uma pode depender de outras | não |

| Ferramenta da filha | O que faz | Pede permissão |
|---|---|---|
| `report_done` | conta que o trabalho acabou, com `succeeded` ou `failed` e um relatório | não |
| `ask_orchestrator` | pergunta à orquestradora; a resposta chega como mensagem | não |

- **Quem recebe:** toda sessão que o usuário cria, se a opção estiver ligada nas configurações. As filhas também podem criar outras, até o número de níveis escolhido, de 1 a 4. Cada sessão só alcança as que criou.
- **No lugar dos subagentes:** quando uma sessão que pode criar outras chama a ferramenta `Agent` para um trabalho geral, o hook `PreToolUse` nega e manda usar `create_session`. Um subagente do Claude Code não tem terminal nem worktree, e o usuário não poderia abri-lo. Os que só pesquisam, como o `Explore`, e os que o usuário criou continuam funcionando.
- **Até quando ficam:** a filha continua aberta depois do relatório e do merge, para o usuário olhar e conversar. A orquestradora só chama `close_session` quando ele pede, e um trabalho novo ganha uma sessão nova. Se a filha voltar a trabalhar depois do merge, pode ter outro.
- **Branches:** a filha parte da branch da orquestradora e volta para ela, na pasta em que ela trabalha. Se é um worktree, o usuário revisa e faz um merge só, o da orquestradora. Se é a pasta do projeto, o `merge_session` muda a pasta dele, sempre com permissão. Mudanças sem commit dele barram o merge, e a orquestradora é instruída a perguntar em vez de fazer commit ou descartar. A orquestradora não pode passar pelo merge enquanto uma filha trabalha.
- **Permissão:** o hook `PreToolUse` responde `ask`, para o Claude perguntar até no modo automático. Se o usuário escolher não ser mais perguntado, o Claude grava a regra em `.claude/settings.local.json` do repositório, e o Boughs a respeita. Uma regra `ask` em `--settings` não serve, porque venceria essa escolha.
- **Fim do trabalho:** é o `report_done`, não o fim do turno. O `Stop` traz em `background_tasks` o que ainda roda, e sem o relatório o merge é recusado enquanto houver algo ali. O relatório chega à orquestradora quando o turno da filha acaba. Se ela esquecer, o hook `Stop` segura o fim do turno uma vez e a lembra.
- **O que acorda a orquestradora:** um relatório, uma pergunta, um turno que acabou sem relatório, um erro da API, um processo que terminou, um pedido ao usuário sem resposta há 30 segundos e uma filha que não começou em 60 segundos.
- **Mensagem:** é colada no terminal, sem caracteres de controle e com uma primeira linha fixa, para `!` e `/` não virarem comandos. Fica na fila até a sessão estar parada: em um pedido de permissão, o Enter aceitaria por engano. Também espera se o usuário deixou algo digitado, se acabou de interromper o turno ou se mandou um comando com `/`, até o próximo pedido dele. A fila só existe na memória.
- **Negar uma permissão:** o hook `PermissionRequest` das filhas fica em aberto enquanto o usuário não responde, e o Claude pergunta no terminal ao mesmo tempo. Vale a primeira resposta. Apertar Esc não serve: o Claude registraria uma recusa do usuário, e o modo automático barraria o passo seguinte.
- **Plano:** uma tarefa fica pronta quando as que ela espera terminam com `succeeded`. O status vem da sessão que a recebeu e não é gravado. O Boughs avisa quais estão prontas, mas quem cria a sessão é a orquestradora, depois do merge das anteriores.
- **Hooks desligados:** com `disableAllHooks`, o Boughs não saberia quando acordar ninguém nem pediria permissão. Por isso, `create_session` é recusado com uma explicação.
- **Terminal:** a filha abre sem ninguém olhando. O Boughs guarda a saída até a interface pedir por ela, com `attach_session`.
- **Permissões da filha:** são do usuário, como em qualquer sessão. A orquestradora pode negar, mas não aprovar.

O que o Orca tem e o Boughs não: outros agentes, filhas em outra máquina, filhas na mesma pasta de quem as criou, mensagens para um grupo, modelo por filha e a opção de deixar a orquestradora aprovar permissões.

### 14. Imagens no terminal

Quem desenha é o Claude Code, com o protocolo gráfico do Kitty, se `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1`. O Boughs define essa variável, a não ser que o usuário já tenha escolhido um valor. O xterm.js não conhece esse protocolo, e o addon de imagens dele não aceita a forma que o Claude usa, então o Boughs tem o próprio código, em `components/Terminal/images/`:

1. `kitty.ts` tira os comandos de imagem da saída, byte a byte, porque um pedaço pode acabar em qualquer ponto. O resto vai para o xterm.js como veio.
2. `store.ts` guarda as imagens de cada terminal, até cerca de 128 MB, e descarta as mais antigas. `decode.ts` confere o tamanho antes de decodificar.
3. `overlay.ts` desenha em um canvas por cima do texto. O Claude escreve um caractere especial (U+10EEEE) em cada célula da imagem, e o xterm.js cuida de rolar, cortar e apagar essas células como qualquer texto.

- **Só imagens enviadas pelo terminal:** o protocolo também aceita o nome de um arquivo, mas o Boughs recusa. O que aparece em um terminal não é confiável e não pode fazer o app ler arquivos.
- **Colar:** quando só há uma imagem na área de transferência, o Boughs manda o atalho do próprio Claude Code, Alt+V no Windows e Ctrl+V nos outros, e ele lê a imagem. No Windows, Ctrl+V cola texto ou imagem, como em outros terminais, e não chega ao Claude. Para a fila de mensagens, a imagem conta como algo digitado.
- **Windows:** o console do sistema descarta as imagens. O instalador põe ao lado do app o console do Windows Terminal, da Microsoft (`src-tauri/conpty/`), e o `portable-pty` o prefere. Sem esses arquivos, o app funciona, mas não pede imagens ao Claude.
- **Depois do fim da sessão:** o Claude apaga as imagens ao sair. O Boughs as guarda para mostrar de volta com a última tela.

### 15. Caminhos do terminal

Os caminhos que aparecem no terminal são clicáveis: abrem em um painel (texto, imagem ou pasta), no app padrão do sistema ou no gerenciador de arquivos. A interface acha o que parece um caminho, e o Rust diz o que existe (`find_paths`). Um caminho relativo parte da pasta da sessão. Valem também `~`, endereços `file://` e, no Windows, o `/c/Users` do Git Bash. O Boughs liga o `FORCE_HYPERLINK`, se o usuário não o definiu, para o Claude Code escrever os links do markdown como links de verdade.

O texto de um terminal não é confiável: pode vir de um site, de um arquivo ou de uma dependência. Por isso, cada comando confere o caminho de novo e ignora o que a interface diz sobre ele.

- **Rede e dispositivos:** são recusados antes de qualquer acesso ao disco. No Windows, só perguntar se `\\servidor\pasta` existe já envia as credenciais do usuário para aquele servidor. No macOS e no Linux, `/net/servidor` também conecta sozinho. Ficam de fora ainda `NUL`, `COM1` e parecidos, e os fluxos de um arquivo (`arquivo.txt:x`).
- **Links:** o Boughs segue um por vez e confere cada destino, porque o sistema iria até a rede sem perguntar. A pasta da sessão e as que a contêm não passam por isso: foi o usuário quem escolheu. Se ela está na rede, só o que está dentro dela é aceito. Uma unidade de rede com letra, como `Z:`, conta como local, porque foi o usuário quem a conectou.
- **Programas:** nunca abrem no app padrão, só aparecem na pasta. Quem decide é o `is_program`, pela extensão do link e do destino, pela permissão de execução no macOS e no Linux e, no Windows, também quando não há extensão, porque pedir para abrir `build` pode rodar o `build.exe` ao lado. Um script, como `.js` ou `.py`, abre normalmente no painel.
- **Tipo do arquivo:** vem do conteúdo, não da extensão. O `read_image` só entrega imagens. Pipes, sockets e dispositivos não são lidos, porque a leitura poderia não terminar.
- **Limites:** 200 candidatos por vez, de até 4096 bytes; os primeiros 512 KB de um texto; imagens de até 20 MB; 1.000 itens por pasta, escolhidos entre os primeiros 10.000. Sem eles, um arquivo enorme travaria a interface ou acabaria com a memória.

## Banco de dados

Um único arquivo SQLite, `boughs.db`, na pasta de dados do app. As configurações ficam em uma linha só, em JSON: uma opção nova ganha o valor padrão sem precisar de migration. Cada tema do usuário é uma linha da tabela `themes`, também em JSON.

### Configuração

- **sqlx:** acesso assíncrono, para o banco não travar o app.
- **WAL ligado:** a leitura não bloqueia a escrita.
- **Migrations:** arquivos em `src-tauri/migrations/`, executados ao abrir o app. Uma migration já publicada não é editada; cria-se outra. Elas só acrescentam, para uma versão antiga do app conseguir abrir o banco de uma nova.
- **Cópia de segurança:** antes de rodar uma migration em um banco que já existe, o Boughs salva uma cópia em `backups/`.
- **Acesso:** `infra/database.rs` cria o pool, e só os repositories fazem consultas.

### Tabela `sessions`

```sql
CREATE TABLE sessions (
    id                TEXT PRIMARY KEY,
    agent             TEXT NOT NULL,
    claude_session_id TEXT NOT NULL,
    repo_path         TEXT NOT NULL,
    prompt            TEXT,
    worktree_path     TEXT UNIQUE,
    branch            TEXT,
    base_branch       TEXT,
    status            TEXT NOT NULL CHECK (status IN (
        'Starting', 'Working', 'NeedsYou', 'Done', 'Failed', 'Stopped'
    )),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);
```

- `id`: UUID gerado pelo Boughs.
- `agent`: qual agente roda na sessão. Na v1, sempre `claude`.
- `claude_session_id`: UUID gerado pelo Boughs e passado em `--session-id`. É usado no `--resume`. Se um hook trouxer outro ID, o Boughs atualiza o valor.
- `created_at` e `updated_at`: ISO 8601, em UTC.
- `worktree_path`, `branch` e `base_branch`: acrescentados na migration 0002. A `base_branch` é usada no diff e no merge. Ficam vazios em sessões que trabalham na pasta do projeto.
- `prompt`: primeira mensagem para o agente, acrescentada na migration 0003. Fica vazio se a sessão começou sem ela.
- `merged_at`: horário do merge, acrescentado na migration 0005. Volta a ficar vazio se a sessão for retomada.
- `removed_at`: horário em que a sessão saiu da lista, acrescentado na migration 0006. Fica vazio enquanto ela está na lista.
- `parent_id`: sessão que criou esta, acrescentado na migration 0010. Fica vazio se foi o usuário.
- `outcome` e `report`: o que ela contou a quem a criou, acrescentados na migration 0010. Voltam a ficar vazios quando ela recebe outra mensagem.
- `updated_at` muda junto com o status, então em uma sessão `Stopped` é o horário em que ela terminou.

### Tabela `projects`

- `path`: a raiz do repositório, ou a própria pasta, se não tem git. É a chave.
- `opened_at`: última vez que o usuário abriu.
- `position`: lugar na lista, a partir do topo, acrescentado na migration 0012. Ao salvar uma ordem, tudo acontece em uma transação, e a lista da interface pode estar velha: o que ela não conhece fica no lugar, e o que não existe mais é ignorado.
- `removed_at`: horário em que o projeto saiu da lista, acrescentado na migration 0012. Fica vazio enquanto ele está nela.

Remover um projeto não apaga nada: a pasta, as branches, os worktrees e as sessões ficam, e o histórico volta quando a pasta é aberta de novo, no topo da lista. A linha guarda o lugar dele, para o "Undo". As sessões não têm chave estrangeira para `projects`, só o mesmo caminho em `repo_path`.

Quem decide se há sessões abertas é o Rust (`close_project`). Enquanto um projeto é removido, nenhuma sessão começa: uma que já estava abrindo entra na conta, e o que uma sessão encerrada pediu não abre outra. O projeto só sai depois que os processos terminam. Se passarem de 10 segundos, ele fica e a tela mostra o erro. Só abrir a pasta traz um projeto de volta.

### Tabela `tasks`

O plano de cada orquestradora: `owner_id`, `prompt`, `depends_on` (lista de IDs em JSON) e `session_id`, a última sessão que recebeu a tarefa.

### Tabela `status_changes`

```sql
CREATE TABLE status_changes (
    id         INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    status     TEXT NOT NULL,
    changed_at TEXT NOT NULL
);
```

Guarda cada mudança de status, com horário. É dela que sai o traço grosso (`Working`) e fino da linha do tempo. O que o agente está fazendo e o motivo de uma falha ficam só em memória.

### O que não vai para o banco

- **Saída do terminal:** fica só em memória, até fechar o app. O Claude Code apaga a tela dele ao sair, então a interface guarda a última e a mostra de volta.
- **Histórico da conversa:** o Claude Code já guarda, e o `--resume` recupera. Dele, o banco só tem os tokens, o modelo, o horário e a pasta de cada resposta (`responses` e `token_files`), que ficam quando o Claude Code apaga a conversa.
- **Diff:** é calculado pelo git na hora.
- **Token ou credencial:** nunca.

### Ao fechar e abrir o app

Ao fechar, toda sessão aberta vira `Stopped`, com o horário certo. Se o app cair, isso acontece na próxima abertura, porque o processo delas não existe mais. Só sessões encerradas podem ser removidas da lista, e isso não apaga o worktree, a branch nem a conversa. A linha continua no banco, só marcada com `removed_at`, e a interface oferece "Undo" por 10 segundos.

### Ao retomar

O `claude` abre no mesmo worktree com `--resume`, e a sessão volta como `Done`, porque nenhum hook dispara até o próximo pedido. Se não há conversa gravada, o `claude` começa de novo, com `--session-id` e o pedido original. O Boughs sabe que há conversa se a sessão já passou por `Working` ou se o Claude Code tem um arquivo com o ID dela. O arquivo cobre sessões sem histórico: as criadas antes dos hooks e as de quem os desligou. Se a pasta não existe mais, o Boughs avisa e não faz nada.

## Verificação automática

A esteira fica em `.github/workflows/ci.yml` e roda em cada push e pull request da `main` e da `development`.

- **Frontend:** `npm run lint`, `npm run typecheck` e `npm run build`.
- **Rust:** `cargo fmt --check`, `cargo clippy` com aviso virando erro e `cargo test`, no Linux.
- **macOS e Windows:** `cargo clippy` e `cargo test`. No Windows, os testes que dependem de Unix ficam de fora, e o terminal e a linha de status têm testes próprios.

A `main` não aceita push direto: só pull request com a verificação `CI` aprovada. O teste que abre o Claude de verdade roda só na máquina do desenvolvedor, com `cargo test -- --ignored`.

## Releases

Com o trabalho já na `main`, rode `npm run release`. Para subir outra parte da versão, `npm run release -- -f bump=patch`. A esteira `.github/workflows/release.yml`:

1. calcula a versão a partir do último release e espera a `CI` passar naquele commit;
2. monta o app e o instalador para macOS com Apple silicon, `Boughs.dmg`, e para Windows, `Boughs-setup.exe`, que ela também instala e abre para conferir, junto com os arquivos do console;
3. assina os pacotes e publica no GitHub, com o `latest.json` que o app consulta.

O app não é notarizado pela Apple, então o macOS bloqueia a primeira abertura de um instalador baixado pelo navegador. As atualizações por dentro do app não passam por isso. O instalador do Windows também não tem a assinatura da Microsoft, e o SmartScreen pode bloquear. Ele instala só para o usuário, sem pedir administrador.

A versão não fica em um commit: os arquivos do projeto continuam em 0.1.0. A chave de assinatura fica no ambiente `release` do GitHub, que só a `main` acessa, e na máquina do desenvolvedor, em `~/.tauri/boughs.key`. Sem ela, os apps já instalados não aceitam mais atualizações.

O app procura uma versão nova ao abrir, ao trocar de tela, ao ganhar o foco e a cada 10 minutos. O aviso aparece no rodapé e na aba Geral das configurações, e nada é instalado sem o usuário mandar. A atualização confere a assinatura, troca o app e abre de novo. No Windows, quem troca é o próprio instalador: o app fecha na hora em que o abre, então encerra as sessões antes. As sessões abertas são encerradas e podem ser retomadas. O banco e os worktrees ficam fora do app e não são tocados. Rodando do código-fonte, o Boughs não procura atualizações.

## Ordem de implementação

1. Um `claude` rodando em um PTY dentro da janela (feito)
2. Várias sessões, com SQLite (feito)
3. Um worktree por sessão (feito; hoje é opcional)
4. Status por hooks (feito)
5. Diff e merge (feito)
6. Retomar sessões depois de reabrir o app (feito, antes da 5)
7. Orquestração por MCP (feito)
