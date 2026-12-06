# Qur

**See what your agents see.** Qur is a native macOS editor for running AI coding agents. Each agent gets its own worktree. The file tree lights up as it works.

```sh
brew tap peur-technologies/qur
brew trust peur-technologies/qur
brew install --cask qur
```

**29 MB app · 123 ms launch · 72 MB idle · 81 ms from write to glow · 0 network connections.** Measured on a MacBook Air M5.

Rust + GPUI · no Electron · runs locally · uses your Claude Code or Codex login, not an API key · pre-release 0.1, macOS only

![Live heatmap: files glow as the agent writes them; Live follows the file](docs/images/heatmap-live.png)

<!-- TODO(owner): a real workflow outcome (e.g. agents run and merged in one session) could go here. Only with measured data. -->

## How it works

![Start an agent, it works in its own worktree, watch files glow, review and merge](docs/images/flow.svg)

## The window

![Sidebar with agents, terminals, git and the file heatmap; the stage shows the agent's session and the file it's editing](docs/images/window.svg)

## Features

- **Browser + Inspect.** Your dev server sits next to the agent. Click an element to point at it.
- **Worktree per agent.** Run several agents at once. Your checkout never changes.
- **Port per agent.** Run Project starts each agent's app on its own port.
- **Heatmap.** See which files are being read and edited.
- **Live.** Follow the agent's cursor. Take over anytime.
- **Review → Merge.** Comment on lines, send them back, merge.
- **Rewind.** Undo an agent's last turn.
- **Second opinion.** Another agent reviews the work, read-only.
- **Checks.** Run `cargo check` or any command after every turn.
- **Alerts.** You get a notification and a Dock badge when it's your turn.
- **Any CLI agent.** Claude Code, Codex, Aider, …
- **Editor.** 13 languages, multi-cursor, Vim, 17 themes.

## Light

![29 MB app vs 254 MB and 431 MB; 123 ms launch, 72 MB idle, 81 ms write to glow, no network connections](docs/images/numbers.svg)

## Install

You need macOS 13+, git 2.38+ and [Claude Code](https://claude.com/claude-code).

```sh
brew tap peur-technologies/qur
brew trust peur-technologies/qur
brew install --cask qur
```

Or [download the zip](https://github.com/PEUR-Technologies/Qur/releases/latest/download/Qur.zip) and move Qur.app to Applications. It isn't notarized yet, so macOS blocks it on first launch. To open it, run:

```sh
xattr -dr com.apple.quarantine /Applications/Qur.app
```

Or build it yourself. This also needs Rust and Xcode.

```sh
git clone https://github.com/PEUR-Technologies/Qur.git && cd Qur
scripts/bundle.sh && cp -R target/release/Qur.app /Applications/
```

Open a folder, press `⌘⇧T` and describe the task.

| `⌘⇧T` Agent Terminal | `⌘⇧N` Structured agent | `⌘P` Go to file | `⌘⇧P` Commands | `⌘⇧F` Search |
|---|---|---|---|---|

## More

[Guide](docs/guide.md) (every feature, config, comparisons) · [Keys](docs/keymap.md) · [Menus](docs/menus.md) · [Releasing](docs/release.md) · [Status](HANDOFF.md) · [GPL-3.0-or-later](LICENSE) © PEUR Technologies
