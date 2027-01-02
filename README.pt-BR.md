<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Ícone do Boughs" width="128">

# Boughs

**Rode várias sessões do Claude Code em paralelo e acompanhe tudo em uma linha do tempo.**

[![CI](https://github.com/Enzosantos04/boughs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Enzosantos04/boughs/actions/workflows/ci.yml)

**Baixar:** [macOS (Apple silicon)](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs.dmg) · [Windows (64 bits)](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs-setup.exe)

[English](README.md) | Português

</div>

![A linha do tempo do Boughs, com cinco sessões saindo da main](docs/images/timeline.png)

O Boughs é um app de desktop para trabalhar com vários agentes de código ao mesmo tempo. Cada sessão roda o CLI oficial do Claude Code, direto na pasta do projeto ou em uma cópia separada, na própria branch.

O nome significa *galhos*, em inglês, e se pronuncia "báuz".

> [!NOTE]
> O Boughs está no começo do desenvolvimento. Há [instaladores](#instalar) para Macs com Apple silicon e para Windows. Nos outros sistemas, é preciso [rodar a partir do código](#rodar-a-partir-do-código). O [roteiro](#roteiro) mostra o que já funciona e o que vem a seguir.

## Recursos

- **Na sua pasta ou em uma cópia.** Uma sessão trabalha direto na pasta do projeto, sem ocupar mais espaço, ou no próprio worktree e branch do git, para os agentes não editarem os mesmos arquivos. Você escolhe em cada uma. Em uma pasta sem git, o Boughs inicia o git para você.
- **Linha do tempo.** As sessões saem da branch principal quando começam e correm até agora. Dá para ver de relance o que está aberto e desde quando.
- **Status ao vivo.** O Claude Code avisa o Boughs quando está trabalhando, esperando você ou quando terminou. O traço grosso mostra que ele está trabalhando, e uma sessão que precisa de você ganha destaque.
- **Retome quando quiser.** Encerrar uma sessão ou fechar o app não perde a conversa. Retome na mesma pasta e na mesma branch.
- **Diff e merge.** Revise o que mudou, arquivo por arquivo. O trabalho de uma sessão com cópia própria vai para a sua branch com um merge pelo app. Se houver conflito, a sua pasta volta a ficar como estava.
- **Terminal de verdade.** Você usa o próprio Claude Code, com a sua conta, as suas configurações e os seus atalhos. O Boughs não substitui a interface dele.
- **Imagens no terminal.** Cole uma imagem, ou deixe o Claude Code ler uma, e ela aparece na própria conversa.
- **Caminhos clicáveis.** Abra os arquivos e as pastas que o terminal cita em um painel, no app padrão ou no gerenciador de arquivos. Um clique nunca roda programas nem scripts.
- **Sessões que criam sessões.** Peça a uma delas para dividir o trabalho. Ela cria as outras, cada uma na própria cópia, responde a elas e junta tudo na branch dela. Elas continuam abertas para você ver, até você pedir a ela que as feche.
- **Comece com um pedido.** A primeira mensagem vai direto para o agente e dá nome à sessão e à branch.
- **Do seu jeito.** Sete temas, claros e escuros, e um editor para criar o seu. Cada sessão pode ter a própria cor.
- **Vários projetos.** Troque de repositório enquanto as sessões continuam rodando nos outros. Arraste para deixar na ordem que quiser. Remover um da lista não apaga nada do seu computador, e o histórico volta se você abrir a pasta de novo.
- **Tudo no seu computador.** As sessões ficam em um arquivo SQLite local. O login é feito pelo Claude Code, e o Boughs nunca lê o seu token.

## Telas

Telas do app em inglês, com um projeto fictício. A interface também tem português, nas [configurações](#configurações).

### Sessão

Selecione uma sessão para abrir o terminal dela. A tela anda ao longo das linhas, e as outras sessões ficam ao lado dele, com o que cada uma está fazendo agora. Aqui, o Claude espera permissão para rodar os testes.

![Uma sessão aberta, com o terminal e os detalhes](docs/images/session.png)

### Nova sessão

Descreva a tarefa, escolha o agente e onde ele trabalha. A linha do tempo mostra de onde a sessão vai sair.

![A janela de nova sessão](docs/images/new-session.png)

### Primeiro uso

Escolha uma pasta para começar.

![A tela de primeiro uso, que pede a pasta de um projeto](docs/images/first-run.png)

## Como começar

### Requisitos

| Ferramenta | Versão |
| --- | --- |
| [Claude Code](https://code.claude.com/docs) | 2.1.335 ou mais nova. O Boughs pode instalar e abrir o login |
| Git | Qualquer versão recente. Sem ele, só funcionam as pastas sem git |

### Instalar

**No macOS**, com Apple silicon:

1. Baixe o [`Boughs.dmg`](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs.dmg).
2. Abra o arquivo e arraste o Boughs para Aplicativos.
3. Abra o Boughs. Na primeira vez, o macOS bloqueia, porque o app não é notarizado pela Apple. Vá em Ajustes do Sistema, Privacidade e Segurança, e escolha Abrir Mesmo Assim.

**No Windows**, 10 ou 11, de 64 bits:

1. Baixe o [`Boughs-setup.exe`](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs-setup.exe).
2. Abra o arquivo. O Windows pode bloquear, porque o instalador não tem uma assinatura paga. Escolha Mais informações e depois Executar assim mesmo.
3. Siga os passos. Ele instala só para o seu usuário e não pede administrador.

Daí em diante, o Boughs [se atualiza](#atualizações) quando você pedir.

### Rodar a partir do código

Você também precisa de:

| Ferramenta | Versão |
| --- | --- |
| Node.js | 22.12 ou mais nova |
| Rust | Estável, a CI usa a 1.101 |
| Bibliotecas de sistema do Tauri | Veja os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/) para o seu sistema |

```sh
git clone https://github.com/Enzosantos04/boughs.git
cd boughs
npm install
npm run tauri dev
```

Para gerar o app para o seu sistema, rode `npm run tauri build`.

### Plataformas

O Boughs é desenvolvido e usado no macOS. No Linux, ele compila e passa em todos os testes automáticos. No Windows, ele tem instalador e passa na maior parte dos testes, mas é novidade lá e foi bem menos usado.

## Como funciona

1. Você escolhe uma pasta e inicia uma sessão. Se o Claude Code não estiver instalado ou for antigo demais, um botão roda o [instalador oficial](https://code.claude.com/docs/en/setup) ou atualiza.
2. Você escolhe onde ela trabalha. **Na pasta do projeto**, que é o padrão, o Claude Code abre ali mesmo, muda os seus arquivos direto e não ocupa mais espaço. Os próximos passos valem para **uma cópia separada**.
3. O Boughs cria uma branch, como `corrige-o-formulário-de-login`, e um worktree para ela na pasta de dados do app, e o Claude Code abre lá. Na primeira vez, ele pode perguntar se você confia no repositório.
4. O agente trabalha ali. A sua pasta e a sua branch atual não são alteradas.
5. Quando ele termina, você revisa o diff e faz o merge. O Boughs faz o commit do que estiver pendente, junta tudo na branch de onde a sessão saiu e encerra a sessão.

Alguns detalhes importantes:

- Sessões na pasta do projeto podem mudar os mesmos arquivos ao mesmo tempo. Para rodar várias que mexem no código, prefira cópias separadas.
- Na pasta do projeto, o diff mostra tudo o que está sem commit, não importa quem mudou, e não há merge a fazer.
- Cada cópia ocupa espaço, quase todo do que é instalado e compilado nela: um projeto em Rust pode passar de vários gigabytes por cópia.
- Mudanças sem commit na sua pasta não vão para uma cópia separada.
- Arquivos ignorados pelo git, como `.env` e `node_modules`, também não são copiados.
- Quando uma sessão pode criar outras, os subagentes gerais do Claude Code também viram sessões, com terminal e cópia próprios. Os que só pesquisam, como o Explore, continuam rodando dentro da sessão. Dá para desligar isso nas configurações.
- O Boughs inicia o git em uma pasta sem ele, com um primeiro commit dos seus arquivos, que fica só no seu computador. Não faz isso na sua pasta de usuário, em outras como Documentos, em uma pasta com outros repositórios nem em uma com mais de 1 GB. Nelas não há cópia separada, diff nem merge, e uma sessão não cria outras.
- Portas e bancos de dados são os mesmos para todas as sessões. Uma cópia separada só isola os arquivos.
- Para o merge, a sua pasta precisa estar na branch de onde a sessão saiu, sem mudanças pendentes. Se não estiver, o Boughs avisa e não muda nada.
- Uma sessão que já passou pelo merge pode ser retomada e passar por outro.
- Fazer o merge de uma sessão, encerrá-la ou removê-la da lista não apaga a branch nem o worktree. Para liberar espaço, abra as configurações e escolha os worktrees que quer apagar: a branch fica, e retomar a sessão traz a pasta de volta. O Boughs não apaga um worktree com mudanças sem commit.

### Dividir o trabalho entre sessões

Peça em qualquer sessão que você criar, por exemplo: "divida isso em três sessões". O Claude faz isso com ferramentas que o Boughs dá a ele:

- As sessões novas partem do último commit de quem as criou e aparecem na linha do tempo saindo dela. Você pode abrir e responder a elas como a qualquer outra.
- Você não precisa acompanhar. Quando uma termina, pergunta algo ou trava, o Boughs acorda com uma mensagem a sessão que a criou. Se você deixou algo digitado nela, a mensagem espera você enviar ou apagar.
- Quando um trabalho depende de outro, o Claude planeja em tarefas e começa cada uma quando ela está pronta.
- O Claude pede a sua permissão antes de criar uma sessão, mandar mensagem, negar um pedido, fazer o merge ou encerrar, até no modo automático. Dá para escolher não ser mais perguntado sobre uma ferramenta. Cada sessão gasta o uso do seu plano.
- O trabalho delas volta para a branch da sessão que as criou. Se essa tem cópia própria, a sua pasta só muda quando você faz o merge dela. Se ela trabalha na sua pasta, o trabalho das outras chega lá quando ela faz o merge.
- Uma sessão criada por outra pode criar mais, até quatro níveis.

Dá para desligar ou escolher menos níveis nas configurações.

### Avisos

O Boughs avisa pelo sistema quando:

- Uma sessão precisa de você ou falha.
- O trabalho termina: um aviso só, quando a sessão que você abriu e todas as que ela criou terminam. Você também pode pedir um a cada uma delas, ou nenhum. Uma sessão com algo ainda rodando em segundo plano, como um servidor, não conta como terminada.
- O uso de um plano passa de 80%.

Com o Boughs na sua frente, ele só avisa sobre sessões que não estão na tela. Clique em um aviso para abrir a sessão.

### Configurações

Abra pela engrenagem ou com `Cmd+,`. Elas ficam em abas, à esquerda, e a busca acha uma opção pelo nome.

- **Geral:** a versão do Boughs, o idioma, inglês ou português, e onde as sessões novas trabalham.
- **Avisos** e **Atalhos:** quando avisar você, e todos os atalhos do teclado.
- **Agentes** e **Orquestração:** qual Claude Code e qual Git estão em uso, a sua conta, e se as sessões podem criar outras.
- **Projetos** e **Worktrees:** adicionar, ordenar e remover projetos, e ver quanto espaço os worktrees ocupam e apagá-los.
- **Linha do tempo:** quanto tempo ela mostra, e a cor e a espessura das linhas.
- **Uso:** os tokens que os seus agentes usaram e quanto custariam, os limites dos seus planos, e se eles aparecem no rodapé.

Em **Aparência**, você escolhe um tema para quando o sistema está claro e outro para quando está escuro, ou sempre o mesmo. Também dá para:

- Criar um tema a partir de qualquer outro, com uma prévia ao vivo e um aviso quando uma cor é difícil de ler. Exporte para um arquivo, para compartilhar, ou importe um.
- Escolher a cor dos botões principais, a fonte, o tamanho do texto e a densidade.

Em **Terminal**, você ajusta as cores, a fonte, o cursor e a margem dele. O Boughs pode copiar tudo isso do Ghostty ou do Warp, e só lê os arquivos deles. Os temas que já vêm com o Warp não podem ser copiados, só os que você adicionou a ele.

### Atualizações

Uma cópia que veio de um release avisa no rodapé e nas configurações quando há uma versão nova e só instala quando você pede. As suas sessões, worktrees e configurações ficam. As sessões abertas são encerradas, e você pode retomá-las. Se a versão nova mudar o banco de dados, o Boughs antes salva uma cópia dele na pasta `backups`. Por enquanto, os releases são só para Macs com Apple silicon e para Windows. Uma cópia compilada a partir do código não os acompanha bem: a versão dela é sempre 0.1.0.

### Uso dos seus planos

O rodapé mostra quanto você já usou de cada limite e quanto falta para ele renovar.

- **Claude:** o Claude Code informa isso à linha de status dele depois de cada resposta, só para assinantes. Nas sessões que abre, o Boughs entra na linha de status e mantém a que você já tem. Os seus arquivos de configuração não são alterados. No Windows, se a sua linha de status juntar vários comandos, o Boughs não mexe nela, e o uso não chega por essas sessões.
- **Codex:** só aparece se você tiver o Codex instalado e com o login feito, em qualquer plano com limite de uso. O Boughs pergunta ao comando `codex`, e isso não gasta tokens.

O Boughs nunca lê as suas credenciais.

### Tokens e custo

**Uso**, nas configurações, soma os tokens dos últimos 30 dias, 90 dias ou do último ano: por dia, por modelo, por projeto e por agente. Conta tudo o que o Claude Code e o Codex usaram no seu computador, também fora do Boughs.

- **De onde vem:** das conversas que os dois salvam no seu computador. O Boughs só guarda os números, o modelo, o horário e a pasta, e não envia nada a lugar nenhum. Os números ficam mesmo depois que o Claude Code apaga uma conversa antiga. O que ele apagou antes de você abrir esta tela pela primeira vez não entra na conta.
- **O custo é uma estimativa:** quanto os mesmos tokens custariam nos preços normais da API. Uma assinatura não cobra por token. Os preços vêm com cada versão do Boughs, e um modelo sem preço conhecido fica fora do custo. Buscas na web não entram, nem o modo rápido do Codex, que o Boughs não consegue distinguir.

### Atalhos de teclado

| Ação | macOS | Windows e Linux |
| --- | --- | --- |
| Nova sessão | `Cmd+N` | `Ctrl+Shift+N` |
| Iniciar a sessão que você descreveu | `Cmd+Enter` | `Ctrl+Enter` |
| Abrir uma pasta, na tela inicial | `Cmd+O` | `Ctrl+Shift+O` |
| Mover o projeto selecionado, na tela inicial | `Option+Seta para cima`, `Option+Seta para baixo` | `Alt+Seta para cima`, `Alt+Seta para baixo` |
| Remover o projeto selecionado da lista | `Fn+Delete` | `Delete` |
| Abrir as configurações | `Cmd+,` | `Ctrl+Shift+,` |
| Colar texto ou uma imagem no terminal | `Cmd+V` | `Ctrl+V` no Windows, `Ctrl+Shift+V` no Linux |
| Abrir um caminho do terminal no painel | `Cmd+Clique` | `Ctrl+Clique` |
| Abrir um caminho do terminal no aplicativo padrão | `Shift+Cmd+Clique` | `Ctrl+Shift+Clique` |
| Recolher a sessão aberta, ou voltar para todos os projetos | `Cmd+Seta para cima` | `Ctrl+Shift+Seta para cima` |

### Onde ficam os seus dados

| Sistema | Pasta |
| --- | --- |
| macOS | `~/Library/Application Support/dev.boughs.desktop` |
| Linux | `~/.local/share/dev.boughs.desktop` |
| Windows | `%APPDATA%\dev.boughs.desktop` |

O `npm run tauri dev` usa uma pasta separada, `dev.boughs.desktop.dev`. Assim, desenvolver o Boughs não mexe nas sessões do app instalado.

## Roteiro

- [x] Claude Code em um terminal dentro do app
- [x] Várias sessões, salvas em SQLite
- [x] Sessões na pasta do projeto, ou cada uma no próprio worktree e branch
- [x] Interface de linha do tempo
- [x] Status ao vivo: trabalhando, esperando você, terminou
- [x] Tela inicial com todos os projetos
- [x] Uso dos planos do Claude e do Codex
- [x] Tokens e custo estimado, por dia, modelo e projeto
- [x] Diff e merge
- [x] Retomar sessões, mesmo depois de reabrir o app
- [x] Configurações e interface em português
- [x] Atualizações por dentro do app
- [x] Instalador para macOS
- [x] Instalador para Windows
- [x] Sessões que criam e acompanham outras
- [ ] Instalador para Linux
- [ ] Codex e OpenCode

## Desenvolvimento

O Boughs é feito com [Tauri](https://v2.tauri.app), Rust, React e TypeScript.

```
src/               interface em React
src-tauri/src/     backend em Rust
  controllers/     comandos chamados pela interface
  services/        regras de negócio
  repositories/    acesso ao SQLite
  infra/           processos do terminal, do git e do Claude Code
  domain/          entidades
```

Rode estas verificações antes de abrir um pull request:

```sh
npm run lint
npm run typecheck
npm run build

cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

A CI roda as mesmas verificações, com o clippy e os testes de Rust no Linux, no macOS e no Windows. Mudanças só entram na `main` por pull request com a CI aprovada. As decisões de projeto estão em [ade-architecture.md](ade-architecture.md).

## Licença

Ainda não há uma licença definida. Por enquanto, todos os direitos são reservados. A versão para Windows vem com [dois arquivos do Windows Terminal](src-tauri/conpty/README.md), da Microsoft, sob a licença MIT.

---

O Boughs é um projeto independente, sem vínculo com a Anthropic. Claude e Claude Code são produtos da Anthropic.
