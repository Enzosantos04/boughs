# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Developers who run several Claude Code agents at the same time, on their own computer, in one or more projects. Their job is to hand out tasks, notice who needs an answer, review what changed and bring the work together.

## Product Purpose

Boughs is a desktop app (Tauri, with a React interface) that runs parallel Claude Code sessions and shows all of them on one timeline. It works when the user can tell at a glance which session needs them, and can review and merge the work without losing track of the others.

## Positioning

Sessions leave the main branch when they start, run until now and go back to it on merge. The timeline is the interface, not a list of chats. Boughs runs the official Claude Code CLI in a real terminal, with the user's own account and settings, and does not replace its interface.

## Operating Context

- A session works in the project folder, which is the default, or in its own git worktree and branch.
- Status comes from the Claude Code hooks: starting, working, needs you, done, failed, stopped.
- A session can create others and merge their work into its own branch.
- Folders without git are accepted, without separate copies, diff or merge.

## Capabilities and Constraints

- Developed and used on macOS. There is an installer for Windows. Linux runs from source.
- Only Claude Code runs today. Codex and OpenCode are planned.
- Permissions are answered in the terminal today. Buttons to allow and deny were left for later.
- Worktrees isolate files, not ports or databases.
- Sessions end when the app closes, and can be resumed.
- Everything stays on the computer, in SQLite. Boughs never reads the user's token.
- Interface in English, the default, and Brazilian Portuguese.

## Brand Commitments

- Name: Boughs, "báuz" in Portuguese. The logo is "Três peças".
- The approved screens are in `design/ade.figcraft`. New screens go in that file.

## Evidence on Hand

- `storefront` and its sessions, files and numbers are fictional examples.
- There are no testimonials, customers or usage numbers. Do not invent them.

## Product Principles

1. Show who needs the user first.
2. The user's folder and branch only change when the user asks.
3. When something is not ready, say so and change nothing.
4. Keep the real terminal. Add to Claude Code, do not imitate it.
