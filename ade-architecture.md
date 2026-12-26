# Arquitetura do Boughs

O Boughs é uma ADE: um app desktop para rodar várias sessões do Claude Code em paralelo, cada uma isolada no seu git worktree.

## Idioma

- **Interface:** inglês por padrão, com o português nas configurações. Os textos ficam em `src/i18n/`. Os erros vêm do `error.rs` em inglês, com um código que a interface usa para traduzir. Só os avisos do sistema têm o texto no Rust.
- **Código:** tudo em inglês, incluindo nomes, comentários, testes, mensagens internas e commits.
- **Divulgação:** em português do Brasil e em inglês.

## Escopo da v1

**Entra**

- Criar, listar, interromper, encerrar e retomar sessões do Claude Code
- Escolher o agente antes de abrir a sessão (na v1, só o Claude Code)
- Terminal de cada sessão na tela
- Um worktree e uma branch por sessão
- Status da sessão: trabalhando, precisa de você, terminou
- Ver o diff e fazer merge

**Fica para depois**

- Codex e OpenCode (aparecem na tela como "Em breve")
- Servidor MCP, para um agente comandar outros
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
  views/                      telas: início, linha do tempo, primeiro uso, configurações
  components/                 linha do tempo, painel da sessão, nova sessão, terminal
  hooks/                      useSessions, useCreateSession, useProject, useTerminal
  context/                    só estado de UI: sessão ativa, projeto aberto, configurações abertas
  i18n/                       textos da interface
  api/                        único lugar que chama invoke, com os tipos dos DTOs
  styles/                     variáveis e CSS global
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
src-tauri/src/
  main.rs                     só chama o lib.rs
  lib.rs                      monta as dependências e inicia o Tauri
  error.rs                    AppError
  controllers/
    session_controller.rs     criar, listar, digitar, interromper, encerrar, retomar, remover
    agent_controller.rs       listar os agentes
    project_controller.rs     abrir e listar projetos
    program_controller.rs     conferir o Claude Code, o git e a conta do Claude
    diff_controller.rs        ver o diff, fazer merge
    settings_controller.rs    ler e salvar as configurações
    worktree_controller.rs    ver o espaço dos worktrees e apagar
    update_controller.rs      procurar e instalar a versão nova
    usage_controller.rs       uso dos planos do Claude e do Codex
    dto.rs
  services/
    session_service.rs        ciclo de vida das sessões
    project_service.rs        abrir, lembrar e listar projetos
    claude_service.rs         o Claude Code instalado e o login
    settings_service.rs       configurações do usuário
    notification_service.rs   decide quais avisos do sistema enviar
    usage_service.rs          guarda o uso do Claude, pergunta o do Codex
    worktree_service.rs       criar, comparar, fazer merge e remover
  repositories/
    session_repository.rs
    project_repository.rs
    usage_repository.rs
    settings_repository.rs
  domain/
    agent.rs                  AgentKind
    session.rs                Session, SessionId, SessionStatus, StatusChange
    usage.rs                  UsageWindow e a leitura do que cada agente informa
    hook.rs                   SessionReport, HookNotice, HookEvent, ToolUse
    status_tracker.rs         calcula o status a partir dos avisos
    worktree.rs               Worktree
    diff.rs                   Diff, FileDiff e a leitura da saída do `git diff`
    event.rs                  SessionEvent
    project.rs                Project, RecentProject, SuggestedProject
    settings.rs               Settings e os valores padrão
    notification.rs           Notification e os textos dos avisos
  infra/
    database.rs               abre o SQLite, configura o WAL e roda as migrations
    pty.rs                    abre o terminal, lê e escreve
    session_actor.rs          uma task por sessão, dona do processo
    claude.rs                 monta o comando e os hooks, faz o login, lê onde o Claude foi usado
    disk.rs                   soma o espaço de uma pasta
    git.rs                    executa o comando git
    codex.rs                  pergunta o uso ao `codex app-server`
    status_line.rs            entra na linha de status do Claude Code e mantém a do usuário
    executables.rs            localiza `claude` e `git` e confere a versão
    hook_server.rs            recebe os avisos do Claude Code
```

## Frontend

- **Views, não pages:** são telas de um app desktop, sem URLs.
- **Tela inicial:** o app sempre abre nela. Mostra todos os projetos já abertos, com uma linha do tempo pequena de cada um. Os que precisam do usuário vêm primeiro, depois os abertos mais recentemente.
- **Primeiro uso:** aparece enquanto não há nenhum projeto. Mostra se o Claude Code e o git foram encontrados, a área para soltar a pasta e um exemplo da linha do tempo, desenhado com os mesmos componentes da real. Lista também os três últimos repositórios em que o usuário rodou o Claude Code. Para isso, lê só a pasta e a data de cada conversa no histórico local, e deixa de fora pastas temporárias e worktrees.
- **Configurações:** abrem pela engrenagem ou com `⌘,`, por cima da tela atual, que continua montada e não perde o que o usuário estava escrevendo.
- **Tela do projeto:** linha do tempo do projeto aberto, sem sidebar. Cada sessão nasce da branch principal na hora em que foi criada e corre até "Now". Uma sessão encerrada para no meio, com a ponta oca.
- **Terminal:** clicar em uma sessão abre o terminal dela no meio da linha do tempo, um por vez.
- **Diff:** abre no lugar do terminal, com os arquivos, as linhas e o botão de merge. Um pontilhado mostra a volta para a branch principal.
- **Sessão com merge:** sai das linhas e vira um arco embaixo da branch principal, da criação ao merge. As que ficaram fora do período visível continuam no menu "merged sessions".
- **Período visível:** 2, 8 ou 24 horas, escolhido nas configurações. Uma sessão mais antiga começa na borda esquerda.
- **Nova sessão:** o usuário escreve o pedido, que é opcional, e escolhe o agente. A primeira linha do pedido dá nome à sessão. Nada abre antes de ele clicar em "Start session". A lista de agentes vem do Rust.
- **Redimensionar:** o terminal só muda de tamanho quando o arraste para, porque cada mudança faz o Claude redesenhar a tela.
- **TanStack Query:** cuida de sessões e diffs. Quando algo muda, o Rust emite `sessions-changed` e o React busca a lista de novo. Nada avisa que um arquivo mudou, então o diff é lido de novo quando o status muda, quando a janela ganha o foco e a cada 10 segundos enquanto o agente trabalha.
- **Saída do terminal:** os bytes vão direto para o xterm.js, sem passar pelo Query nem pelo estado do React.
- **Uso dos planos:** fica no rodapé de todas as telas, se o usuário não desligar, e nas configurações. O do Claude chega pela linha de status, só depois de uma resposta, e o Rust emite `usage-changed`. No Windows, ela roda no Git Bash ou, sem ele, no PowerShell, então o comando só usa o que vale nos dois: o app é achado pelo PATH da sessão, e a linha de status do usuário recebe os dados por um pipe. Se ela juntar vários comandos, o Boughs não mexe nela. O do Codex é perguntado ao abrir, ao focar a janela e a cada 5 minutos.
- **Context:** só estado de UI. Dado que vem do Rust fica no Query.
- **CSS:** cada componente tem seu `.module.css`. Cores, espaços e fontes vêm das variáveis em `styles/`.

## Fluxo: criar uma sessão

1. O React chama `create_session` com agente, repositório e prompt.
2. `session_controller` valida e chama `session_service`.
3. `worktree_service` cria a branch e o worktree. Se um passo seguinte falhar, os dois são desfeitos.
4. `session_service` gera o `claude_session_id`, e `session_repository` salva a sessão como `Starting`.
5. `infra/claude` monta o comando com `--session-id` e os hooks, e o `session_actor` abre o PTY na pasta do worktree.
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
| `Stop` | `Done` |
| `StopFailure` | `Failed` |
| `Interrupt` | `Done` |

`Stop` não dispara quando o usuário aperta `Esc`; quem avisa é o `Interrupt`, que exige o Claude Code 2.1.335.

Detalhes vistos no Claude Code 2.1.358:

- Perguntas (`AskUserQuestion`) e planos (`ExitPlanMode`) também disparam `PermissionRequest`.
- Nenhum hook avisa que a permissão foi aceita: o `PostToolUse` só vem quando a ferramenta termina, o que pode levar minutos. Por isso, Enter ou o número de uma opção no terminal já volta a sessão para `Working`. Perguntas têm várias etapas e esperam o `PostToolUse`.
- Negar uma permissão dispara `Interrupt`.
- Um subagente pode pedir permissão a qualquer momento. A sessão fica em `NeedsYou` enquanto houver algum pedido aberto.
- `/clear` troca o ID da conversa, e o Boughs salva o novo.

Quando o processo termina, o `session_actor` avisa e a sessão vira `Stopped`, sem depender de hook.

`Done` quer dizer que o turno terminou. O processo continua aberto e aceita outro prompt.

### 3. Permissões respondidas no terminal

Na v1, o Boughs só avisa que a sessão precisa de você. A aprovação é feita no próprio terminal do Claude. Botões de aprovar e negar ficam para depois.

### 4. Uma task por sessão

Cada sessão tem um `session_actor`, que é o único dono do processo e recebe comandos por `mpsc`. Isso evita `Mutex` espalhado, e uma sessão travada não trava as outras. A leitura do PTY é bloqueante e roda em uma thread própria.

No Windows, o PTY pergunta a posição do cursor ao abrir e não mostra nada até receber a resposta. Quem responde é o xterm.js, e a interface guarda o que ele envia até a sessão ter um ID.

### 5. Servidor de hooks só local

Escuta apenas em `127.0.0.1` e exige um token por sessão, para outro programa não forjar avisos. O token vai em uma variável de ambiente, porque a linha de comando é visível para outros usuários do computador.

Os hooks são passados em `--settings` e se somam aos que o usuário já tem; nenhum arquivo dele é alterado. Se o usuário limitar hooks HTTP (`allowedHttpHookUrls`, `disableAllHooks` ou o sandbox do Claude Code), os avisos podem não chegar e a sessão fica em `Starting`.

### 6. Worktree isola arquivos, não o ambiente

Portas e bancos ainda podem colidir entre sessões. Na v1, isso fica por conta do usuário.

### 7. Worktrees na pasta de dados do app

Ficam fora do repositório do usuário, para não sujá-lo. Encerrar a sessão não apaga o worktree: ele só é removido quando o usuário mandar, nas configurações.

- A pasta se chama `<repositório>-<código>`. O código são 8 caracteres aleatórios.
- A branch leva as primeiras palavras do pedido, sem prefixo, porque ela pode ir para o remoto. Se o nome já existir, no repositório ou nas branches remotas que o git conhece, ganha um número: `<palavras>-2`. Sem pedido, é `session-<código>`.
- A sessão parte do último commit da branch atual. Mudanças sem commit ficam só na pasta do usuário.
- Se o usuário escolher uma subpasta, vale a raiz do repositório.
- Apagar um worktree não apaga a branch, e retomar a sessão cria a pasta de novo. O Boughs não apaga se a sessão estiver aberta, se houver mudanças sem commit ou se a pasta não estiver na branch da sessão. Só se perdem os arquivos que o git ignora.
- O Boughs recusa pastas sem git, repositórios sem commits e HEAD fora de uma branch.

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

No Windows, o npm põe no PATH um script, `claude.cmd`. Ele rodaria no `cmd`, que lê alguns caracteres do pedido como comandos, então o Boughs abre direto o `claude.exe` que vem no pacote. Se não achar, trata como não instalado.

### 11. Avisos do sistema

Saem do Rust, para funcionar com a janela minimizada, e só quando a janela não está em foco. O usuário escolhe quais quer: sessão que precisa dele ou falhou, sessão que terminou e uso acima de 80%. O de uso aparece uma vez por período.

### 12. Login

O botão "Sign in" roda `claude auth login`, que abre o navegador. Para saber se há uma conta, o Boughs usa só o campo `loggedIn` de `claude auth status`.

## Banco de dados

Um único arquivo SQLite, `boughs.db`, na pasta de dados do app. As configurações ficam em uma linha só, em JSON: uma opção nova ganha o valor padrão sem precisar de migration.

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
- `worktree_path`, `branch` e `base_branch`: acrescentados na migration 0002. A `base_branch` é usada no diff e no merge. Ficam vazios em sessões criadas antes da etapa 3.
- `prompt`: primeira mensagem para o agente, acrescentada na migration 0003. Fica vazio se a sessão começou sem ela.
- `merged_at`: horário do merge, acrescentado na migration 0005. Volta a ficar vazio se a sessão for retomada.
- `removed_at`: horário em que a sessão saiu da lista, acrescentado na migration 0006. Fica vazio enquanto ela está na lista.
- `updated_at` muda junto com o status, então em uma sessão `Stopped` é o horário em que ela terminou.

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
- **Histórico da conversa:** o Claude Code já guarda, e o `--resume` recupera.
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
2. monta o app e o instalador para macOS com Apple silicon, `Boughs.dmg`, e para Windows, `Boughs-setup.exe`, que ela também instala e abre para conferir;
3. assina os pacotes e publica no GitHub, com o `latest.json` que o app consulta.

O app não é notarizado pela Apple, então o macOS bloqueia a primeira abertura de um instalador baixado pelo navegador. As atualizações por dentro do app não passam por isso. O instalador do Windows também não tem a assinatura da Microsoft, e o SmartScreen pode bloquear. Ele instala só para o usuário, sem pedir administrador.

A versão não fica em um commit: os arquivos do projeto continuam em 0.1.0. A chave de assinatura fica no ambiente `release` do GitHub, que só a `main` acessa, e na máquina do desenvolvedor, em `~/.tauri/boughs.key`. Sem ela, os apps já instalados não aceitam mais atualizações.

O app procura uma versão nova ao abrir, ao trocar de tela, ao ganhar o foco e a cada 10 minutos. O aviso aparece no rodapé, e nada é instalado sem o usuário mandar. A atualização confere a assinatura, troca o app e abre de novo. No Windows, quem troca é o próprio instalador: o app fecha na hora em que o abre, então encerra as sessões antes. As sessões abertas são encerradas e podem ser retomadas. O banco e os worktrees ficam fora do app e não são tocados. Rodando do código-fonte, o Boughs não procura atualizações.

## Ordem de implementação

1. Um `claude` rodando em um PTY dentro da janela (feito)
2. Várias sessões, com SQLite (feito)
3. Um worktree por sessão (feito)
4. Status por hooks (feito)
5. Diff e merge (feito)
6. Retomar sessões depois de reabrir o app (feito, antes da 5)
