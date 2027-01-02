<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Boughs icon" width="128">

# Boughs

**Run several Claude Code sessions in parallel and follow them on one timeline.**

[![CI](https://github.com/Enzosantos04/boughs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Enzosantos04/boughs/actions/workflows/ci.yml)

**Download:** [macOS (Apple silicon)](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs.dmg) · [Windows (64-bit)](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs-setup.exe)

English | [Português](README.pt-BR.md)

</div>

![The Boughs timeline, with five sessions branching off main](docs/images/timeline.png)

Boughs is a desktop app for working with several coding agents at once. Each session runs the official Claude Code CLI, right in your project folder or in a separate copy of it, on its own branch.

The name means *branches*, as in a tree, and rhymes with "cows".

> [!NOTE]
> Boughs is in early development. There are [installers](#install) for Macs with Apple silicon and for Windows. On other systems, you [run it from source](#run-from-source). The [roadmap](#roadmap) shows what works today and what comes next.

## Features

- **Your folder or a copy.** A session works right in your project folder, with no extra space, or in its own git worktree and branch, so that agents do not edit the same files. You choose for each one. In a folder without git, Boughs starts it for you.
- **Timeline.** Sessions branch off the trunk when they start and run until now, so you can see at a glance what is open and since when.
- **Live status.** Claude Code tells Boughs when it is working, waiting on you or finished. A thick line means it is working, and a session that needs you stands out.
- **Diff and merge.** Review what changed, file by file. The work of a session with its own copy is merged into your branch from the app. If there is a conflict, your folder goes back to how it was.
- **Resume any time.** Ending a session or closing the app does not lose the conversation. Resume it in the same folder and branch.
- **Real terminal.** You use Claude Code itself, with your account, settings and shortcuts. Boughs does not replace its interface.
- **Images in the terminal.** Paste an image, or let Claude Code read one, and it shows right in the conversation.
- **Clickable paths.** Open the files and folders that the terminal mentions in a panel, in their default app or in your file manager. Programs and scripts never run from a click.
- **Sessions that start sessions.** Ask one to split the work. It starts the others, each one in its own copy, answers them and merges their work into its branch. They stay open for you to look at, until you ask it to close them.
- **Start with a prompt.** The first message goes straight to the agent and names the session and its branch.
- **Make it yours.** Seven themes, light and dark, and an editor to create your own. Each session can have its own color.
- **Several projects.** Switch between repositories while sessions keep running in the others. Drag them into the order you want. Removing one from the list deletes nothing from your computer, and its history comes back if you open the folder again.
- **Local by design.** Sessions are stored in a SQLite file on your computer. Claude Code handles sign-in, and Boughs never reads your token.

## Screens

These are screens from the app, with a made-up project.

### Session

Select a session to open its terminal. The view moves along the lines, and the other sessions stay next to it, with what each one is doing now. Here, Claude waits for permission to run the tests.

![An open session, with its terminal and details](docs/images/session.png)

### New session

Describe the task, choose the agent and where it works. The timeline shows where the session will start.

![The new session dialog](docs/images/new-session.png)

### First run

Choose a folder to begin.

![The first run screen, which asks for a project folder](docs/images/first-run.png)

## Getting started

### Requirements

| Tool | Version |
| --- | --- |
| [Claude Code](https://code.claude.com/docs) | 2.1.335 or newer. Boughs can install it and open the sign-in |
| Git | Any recent version. Without it, sessions only work right in folders without git |

### Install

**On macOS**, with Apple silicon:

1. Download [`Boughs.dmg`](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs.dmg).
2. Open it and drag Boughs to Applications.
3. Open Boughs. The first time, macOS blocks it, because the app is not notarized by Apple. Go to System Settings, Privacy & Security, and choose Open Anyway.

**On Windows**, 10 or 11, 64-bit:

1. Download [`Boughs-setup.exe`](https://github.com/Enzosantos04/boughs/releases/latest/download/Boughs-setup.exe).
2. Open it. Windows may block it, because the installer has no paid signature. Choose More info, then Run anyway.
3. Follow the steps. It installs only for your user and does not ask for an administrator.

From then on, Boughs [updates itself](#updates) when you ask.

### Run from source

You also need:

| Tool | Version |
| --- | --- |
| Node.js | 22.12 or newer |
| Rust | Stable, 1.101 is the version used in CI |
| Tauri system libraries | See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system |

```sh
git clone https://github.com/Enzosantos04/boughs.git
cd boughs
npm install
npm run tauri dev
```

To build the app for your system, run `npm run tauri build`.

### Platforms

Boughs is developed and used on macOS. On Linux it compiles and passes the full automated tests. On Windows it has an installer and passes most of the tests, but it is new there and was used much less.

## How it works

1. You choose a folder and start a session. If Claude Code is missing or too old, a button runs its [official installer](https://code.claude.com/docs/en/setup) or updates it.
2. You choose where it works. **In the project folder**, the default, Claude Code opens right there, changes your files directly and takes no extra space. The next steps are for **a separate copy**.
3. Boughs creates a branch, such as `fix-the-login-form`, and a worktree for it in the app's data folder, and Claude Code opens there. The first time, it may ask whether you trust the repository.
4. The agent works there. Your folder and your current branch are not touched.
5. When it finishes, you review the diff and merge. Boughs commits what is pending, merges into the branch the session started from and ends the session.

Some details worth knowing:

- Sessions in the project folder may change the same files at the same time. To run several that change code, prefer separate copies.
- In the project folder, the diff shows all that is not in a commit, no matter who changed it, and there is nothing to merge.
- Each copy takes space, mostly from what is installed and compiled in it: a Rust project may take several gigabytes per copy.
- Uncommitted changes in your folder are not copied to a separate copy.
- Files ignored by git, such as `.env` and `node_modules`, are not copied either.
- When a session can start others, the general subagents of Claude Code become sessions too, with a terminal and a copy of their own. Those that only search, such as Explore, still run inside the session. You can turn this off in the settings.
- Boughs starts git in a folder without it, with a first commit of your files that stays on your computer. It does not in your user folder, in others such as Documents, in a folder with other repositories or in one with more than 1 GB. There, there is no separate copy, diff or merge, and sessions cannot start others.
- Ports and databases are shared by every session. A separate copy only isolates the files.
- To merge, your folder must be on the branch the session started from, without uncommitted changes. If it is not, Boughs says so and changes nothing.
- A merged session can be resumed and merged again.
- Merging a session, ending it or removing it from the list keeps its branch and worktree. To free up the space, open the settings and choose the worktrees to delete: the branch stays, and resuming the session brings the folder back. Boughs does not delete one with changes that are not in a commit.

### Splitting work between sessions

Ask for it in any session you start, such as "split this into three sessions". Claude does it with tools that Boughs gives it:

- The new sessions start from the last commit of the one that created them, and show up on the timeline coming out of it. You can open and answer them like any other.
- You do not have to watch. When one finishes, asks something or gets stuck, Boughs wakes the session that created it with a message. If you left something typed there, the message waits until you send or erase it.
- When some work depends on other, Claude plans it as tasks and starts each one when it is ready.
- Claude asks you before it starts, messages, denies, merges or ends a session, even in auto mode. You can choose not to be asked again for a tool. Each session uses your plan.
- Their work goes back to the branch of the session that created them. If that one has its own copy, your folder only changes when you merge it. If it works in your folder, their work lands there when it merges them.
- A session created by another can create more, up to four levels.

You can turn this off or choose fewer levels in the settings.

### Notifications

Boughs tells you through the system when:

- A session needs you or fails.
- The work is done: once, when the session you started and all the ones it created finish. You can also ask for one at each of them, or none. A session with something still running in the background, such as a server, does not count as finished.
- The usage of a plan goes over 80%.

With Boughs in front of you, it only tells you about sessions that are not on the screen. Click a notification to open its session.

### Settings

Open them with the gear or `Cmd+,`. They are in tabs at the left, and the search finds an option by its name.

- **General:** the version of Boughs, the language, English or Portuguese, and where new sessions work.
- **Notifications** and **Shortcuts:** when to tell you, and every keyboard shortcut.
- **Agents** and **Orchestration:** which Claude Code and Git are in use, your account, and whether sessions can start others.
- **Projects** and **Worktrees:** add, sort and remove projects, and see how much space the worktrees take and delete them.
- **Timeline:** how much time it shows, and the color and thickness of the lines.
- **Usage:** the tokens your agents used and what they would cost, the limits of your plans, and whether the footer shows them.

In **Appearance**, you choose a theme for when the system is light and another for when it is dark, or always the same one. You can also:

- Create a theme from any other, with a live preview and a warning when a color is hard to read. Export it to a file to share it, or import one.
- Choose the color of the main buttons, the font, the text size and the density.

In **Terminal**, you adjust its colors, font, cursor and margin. Boughs can copy them from Ghostty or Warp, and only reads their files. The themes that come with Warp cannot be copied, only the ones you added to it.

### Updates

A copy that came from a release tells you in the footer and in the settings when there is a new version, and only installs it when you ask. Your sessions, worktrees and settings stay. Open sessions end, and you can resume them. If the new version changes the database, Boughs first saves a copy of it in the `backups` folder. For now, releases are only for Macs with Apple silicon and for Windows. A copy built from source does not follow them well: its version is always 0.1.0.

### Usage of your plans

The footer shows how much of each limit you used and how long until it resets.

- **Claude:** Claude Code reports it to its status line after each response, only for Claude subscriptions. In the sessions it opens, Boughs adds itself to the status line and keeps the one you already have. Your settings files are not changed. On Windows, if your status line joins several commands, Boughs leaves it alone, and the usage does not come from those sessions.
- **Codex:** it only appears if you have Codex installed and signed in, with any plan that has usage limits. Boughs asks the `codex` command, which uses no tokens.

Boughs never reads your credentials.

### Tokens and cost

**Usage**, in the settings, adds up the tokens of the last 30 days, 90 days or year: by day, by model, by project and by agent. It counts everything Claude Code and Codex used on your computer, also outside Boughs.

- **Where it comes from:** the conversations that both save on your computer. Boughs only keeps the numbers, the model, the time and the folder, and sends nothing anywhere. The numbers stay even after Claude Code deletes an old conversation. What it deleted before you first opened this screen is not counted.
- **The cost is an estimate:** what the same tokens would cost at the standard prices of the API. A subscription does not charge by token. The prices come with each version of Boughs, and a model without a known price is left out of the cost. Web searches are not counted, nor is the fast mode of Codex, which Boughs cannot tell apart.

### Keyboard shortcuts

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| New session | `Cmd+N` | `Ctrl+Shift+N` |
| Start the session you described | `Cmd+Enter` | `Ctrl+Enter` |
| Open a folder, on the home screen | `Cmd+O` | `Ctrl+Shift+O` |
| Move the selected project, on the home screen | `Option+Up`, `Option+Down` | `Alt+Up`, `Alt+Down` |
| Remove the selected project from the list | `Fn+Delete` | `Delete` |
| Open the settings | `Cmd+,` | `Ctrl+Shift+,` |
| Paste text or an image in the terminal | `Cmd+V` | `Ctrl+V` on Windows, `Ctrl+Shift+V` on Linux |
| Open a path of the terminal in the panel | `Cmd+Click` | `Ctrl+Click` |
| Open a path of the terminal in its default app | `Shift+Cmd+Click` | `Ctrl+Shift+Click` |
| Collapse the open session, or go back to every project | `Cmd+Up` | `Ctrl+Shift+Up` |

### Where your data is

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/dev.boughs.desktop` |
| Linux | `~/.local/share/dev.boughs.desktop` |
| Windows | `%APPDATA%\dev.boughs.desktop` |

`npm run tauri dev` uses a separate folder, `dev.boughs.desktop.dev`, so developing Boughs does not touch the sessions of the installed app.

## Roadmap

- [x] Claude Code in a terminal inside the app
- [x] Several sessions, stored in SQLite
- [x] Sessions in the project folder, or each one in its own worktree and branch
- [x] Timeline interface
- [x] Live status: working, waiting on you, finished
- [x] Home screen with every project
- [x] Usage of the Claude and Codex plans
- [x] Tokens and estimated cost, by day, model and project
- [x] Diff and merge
- [x] Resume sessions, even after reopening the app
- [x] Settings and interface in Portuguese
- [x] Updates from inside the app
- [x] Installer for macOS
- [x] Installer for Windows
- [x] Sessions that start and follow others
- [ ] Installer for Linux
- [ ] Codex and OpenCode

## Development

Boughs is built with [Tauri](https://v2.tauri.app), Rust, React and TypeScript.

```
src/               React interface
src-tauri/src/     Rust backend
  controllers/     commands called by the interface
  services/        business rules
  repositories/    SQLite access
  infra/           terminal, git and Claude Code processes
  domain/          entities
```

Run these checks before opening a pull request:

```sh
npm run lint
npm run typecheck
npm run build

cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the same checks, with clippy and the Rust tests on Linux, macOS and Windows. Changes reach `main` only through a pull request with CI passing. The design decisions are in [ade-architecture.md](ade-architecture.md), in Portuguese.

## License

No license has been chosen yet, so all rights are reserved for now. The Windows version comes with [two files from Windows Terminal](src-tauri/conpty/README.md), by Microsoft, under the MIT license.

---

Boughs is an independent project and is not affiliated with Anthropic. Claude and Claude Code are products of Anthropic.
