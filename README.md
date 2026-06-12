# GhostShell

> A terminal session that runs in RAM and leaves no trace.

**GhostShell** is a zero-trace shell environment. Every command runs in an isolated session with no history written to disk, no dotfiles touched, no logs created. When you exit, the session evaporates completely.

## What it does

- Runs an isolated shell with a temporary HOME in `/tmp`
- Disables all history mechanisms (`HISTFILE`, `HISTSIZE`, `BASH_HISTORY`)
- Keeps an in-memory session log you can review before exit
- Wipes the temp directory and clears all memory on exit
- Works on Linux, WSL, and Android/Termux

## Install

```bash
git clone https://github.com/open-arc/ghostshell
cd ghostshell
cargo build --release
sudo cp target/release/ghostshell /usr/local/bin/ghostshell
```

## Usage

```bash
ghostshell
```

That's it. You're in a ghost session.

```
╔══════════════════════════════════════╗
║  GhostShell — leave no trace          ║
║  Open Arc · v0.1.0  · ghost-a3f9c1b2  ║
╚══════════════════════════════════════╝

⚠ This session runs in memory only.
⚠ No history. No logs. No traces.
⚠ On exit, everything evaporates.
```

## Built-in commands

| Command | Description |
|---|---|
| `:help` | Show help |
| `:log` | View session log (memory only) |
| `:clear` | Clear session log from memory |
| `:info` | Show session info and stats |
| `:exit` | Exit and wipe everything |

All other input is passed to the system shell.

## How it works

GhostShell overrides your HOME to a temporary directory, strips all history environment variables, and runs commands through an isolated subprocess. On exit it wipes the temp directory and clears the in-memory log. No data touches your real home directory.

## Pair with DeadDrop

GhostShell + [DeadDrop](https://github.com/open-arc/deaddrop) = work and transfer files with zero traces.

## License

MIT — Open Arc · 2026
