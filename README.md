<div align="center">
  <h1>tup</h1>
  <p>
    Keep personal Rust tools synced across machines
  </p>

  <p>
    <a href="https://github.com/cesarferreira/tup/actions/workflows/rust-tests.yml"><img alt="CI" src="https://github.com/cesarferreira/tup/actions/workflows/rust-tests.yml/badge.svg"></a>
    <img alt="Rust" src="https://img.shields.io/badge/rust-1.100%2B-orange?logo=rust">
    <img alt="Git" src="https://img.shields.io/badge/git-in--place%20sync-F05032?logo=git&logoColor=white">
    <img alt="License" src="https://img.shields.io/badge/license-MIT-green">
  </p>
</div>

## Install

```bash
cargo install --git https://github.com/cesarferreira/tup
tup --help
```

## Quick start

Register a tool from anywhere inside its repo, on any branch. tup remembers that repo and syncs it in place. It never clones anything.

```bash
tup add       # asks how to pull and install; Enter accepts the default
tup add -y    # accept the defaults without asking
```

```text
✔ How should tup pull my-tool? · Built-in git fast-forward
✔ How should tup install my-tool? · Run `make install`
Added my-tool (syncs main in place)
```

Then pull and install everything you registered:

```bash
tup
```

```text
╭───────────────┬───────────────────────────────────────────────┬─────────┬──────╮
│ Tool          │ Result                                        │ Commit  │ Time │
╞═══════════════╪═══════════════════════════════════════════════╪═════════╪══════╡
│ 🦀 broken-cli │ pulled +1 commit · install failed; will retry │ 108f4e6 │ 1.1s │
│ 🐹 markers    │ installed existing checkout                   │ a852d2d │ 0.4s │
│ 📁 notes      │ up to date · pull only                        │ aed9b83 │ 0.0s │
│ 🦀 space      │ skipped: on branch feature-x                  │ 3bcea45 │ 0.2s │
│ 🦀 stax       │ pulled +4 commits · installed                 │ bc5a317 │ 1.5s │
╰───────────────┴───────────────────────────────────────────────┴─────────┴──────╯

broken-cli install failed; will retry: install command exited with code 2; log: ~/.local/share/tup/logs/broken-cli-install.log

2 pulled (5 commits) · 2 installed · 1 up to date · 1 skipped · 1 install failed
```

All tools sync in parallel. The results table is on screen from the start: a tool that is still running shows a spinner and what it is doing, including the latest line of install output, and each row fills in with which checkout moved, how many commits it gained, and any install result as soon as that tool finishes. Failures are explained under the table. The totals count pulls and installs separately, so a tool can appear in both. A pipe or timer gets the same table without colors or icons.

In a terminal, every table shows project icons based on files in each registered checkout. They are [Nerd Font](https://www.nerdfonts.com/) glyphs drawn in each language's color, so your terminal needs a current Nerd Font: `Cargo.toml` gets the Rust logo in orange, `go.mod` the Go gopher in cyan, `tsconfig.json` the TypeScript logo in blue. A repo with no recognized files gets a grey repository glyph. Without a Nerd Font, use emoji instead (🦀, 🐹, 🔷, 📁): `--icons emoji` for one run or `tup --feature icons emoji` for good. `--icons none` shows text-only names.

List what's registered on this machine:

```bash
tup ls
```

```text
╭────────────┬──────────────────┬──────────────────┬──────────────────────╮
│ Tool       │ Path             │ Pull             │ Install              │
╞════════════╪══════════════════╪══════════════════╪══════════════════════╡
│ 🦀 my-tool │ ~/code/my-tool   │ git fast-forward │ make install         │
│ 📁 notes   │ ~/notes          │ stax rs          │ pull only            │
╰────────────┴──────────────────┴──────────────────┴──────────────────────╯
2 tool(s) in ~/.config/tup/tools.toml
```

Stop tracking a tool:

```bash
tup remove            # from inside the repo
tup remove my-tool    # or by name
```

`remove` only forgets the tool. It never touches the repo and never uninstalls binaries.

## Options

```bash
tup                    # sync: pull every tool, install what changed (same as `tup sync`)
tup -j 2               # at most 2 tools at a time
tup --pull             # only pull; skip installs this run
tup --all              # also sync quiet tools (no commits in 6 days)
tup --icons emoji      # use emoji project icons for this run
tup --feature icons off # hide project icons on future runs
tup --feature icons on  # show project icons on future runs
tup --feature icons emoji # use emoji icons on future runs (no Nerd Font needed)
tup --feature release-hints off # stop the unreleased-commits line after sync
tup status             # check every remote in parallel, then show each tool's state
tup status --offline   # last known state, no network
tup status --all       # also check quiet tools
tup releases           # which tools have commits since their newest tag
tup ls                 # list registered tools and how each one syncs (also `tup list`)
tup config             # where the tool list and data live
tup config --path      # only the tool list path
```

`tup add` flags. Each one skips the matching question:

| Flag | Effect |
|---|---|
| `--install [CMD]` | Install after each new commit on `main` (default command: `make install`) |
| `--pull-only` | Stop installing |
| `--pull <CMD>` | Custom pull command; `""` goes back to the built-in git fast-forward |
| `--remote <NAME>` | Remote to register (default: `origin`) |
| `--name <NAME>` | Entry name (default: repo name from the URL) |
| `-y`, `--yes` | Accept defaults without asking |

For a new tool, tup detects `make install` in the repo's Makefile. If the Makefile still has `install-release`, tup prefers that target to keep installing the release build. Repos with neither target default to pull only. Existing entries set to `make install-release` automatically use `make install` when the repo renames the target. Running `add` again keeps the current settings unless you change them, so it never turns off installing by accident. `add` never asks when you pass `-y` or when it isn't attached to a terminal, so it's safe in scripts.

## Configuration

Each machine keeps its own tool list. Each entry has the repo URL, the repo's path on this machine, and optional `install` and `pull` commands. You can edit it by hand:

```toml
# tools.toml
[tools.my-tool]
url = "git@github.com:you/my-tool.git"
path = "/home/you/code/my-tool"
install = "make install"            # absent = pull only
pull = "stax rs"                   # absent = built-in git fast-forward
```

| What | Linux and macOS |
|---|---|
| Tool list | `~/.config/tup/tools.toml` (or `$XDG_CONFIG_HOME/tup/`) |
| Settings | `~/.config/tup/settings.toml` (or `$XDG_CONFIG_HOME/tup/`) |
| State, logs | `~/.local/share/tup/` (or `$XDG_DATA_HOME/tup/`) |

Quiet tools are skipped by default. A tool is quiet when its last sync left it clean, installed, and level with remote main on a commit more than 6 days old. `tup` and `tup status` don't touch quiet tools at all: no fetch, no install, no row. A line under the table says how many they skipped. Local commits on `main` wake a tool up. A commit pushed from another machine doesn't, so run `tup --all` (`-a`) now and then to pick those up. Set `hide_after_days` in `settings.toml` to change the window (`0` syncs everything every time):

```toml
# settings.toml
hide_after_days = 14
```

Project icons are on by default and use Nerd Font glyphs. If your terminal has no Nerd Font, run `tup --feature icons emoji` or set `icons = "emoji"` in `settings.toml`. To hide icons, run `tup --feature icons off` or set `icons = false`. `tup --feature icons on` goes back to the Nerd Font default. An explicit `--icons` flag takes precedence for that run.

On first run, `tup` moves existing tool lists, settings, state, and logs from the old `toolsync` directories, including `~/Library/Application Support/toolsync/` on macOS. It keeps any files already present at the new locations. The old `TOOLSYNC_HOME` override still works when `TUP_HOME` is unset.

```bash
tup config                         # print these paths for this machine
$EDITOR "$(tup config --path)"     # edit the tool list
TUP_HOME=~/tup tup                  # keep everything, including tools.toml, in one directory
```

## How sync works

- **In place.** Sync pulls and builds in the repo you registered. If you move a repo, run `tup add` in its new location.
- **Only a clean `main`.** A repo on another branch, with uncommitted changes to tracked files, or with unpushed commits on `main` is **skipped** (●) and left exactly as it is. Untracked files don't block a sync. A `main` that has diverged from the remote is an error.
- **Built-in pull.** Fetches `main`, and any new tags on it, from the remote whose URL matches the entry, then fast-forwards. It never merges, rebases, or switches branches.
- **Verified.** After any pull, the repo must be clean, on `main`, and at the latest remote commit. Otherwise it's a sync error and the install doesn't run. A zero exit code isn't enough.
- **Installs.** The install command runs when the pulled commit differs from the last successful install. A failed install keeps the previous SHA, and the next run retries it. Output goes to a log in the data directory.
- **Pull without installing.** `tup --pull` runs no installs. `status` then shows `install pending`, and the next plain `tup` installs it.
- **Parallel.** All tools sync at once by default. Use `-j N` to keep several `cargo install` builds from competing for CPU.
- **Failures.** One failing tool doesn't stop the others. Sync exits nonzero with a summary if anything failed. Skips aren't failures.
- **Locking.** Only one sync runs at a time on a machine.

## Status

`tup status` reads remote `main` for every tool at once, so you see what there is to pull without pulling it:

```text
╭──────────┬─────────┬─────────┬───────────┬──────────┬────────────────────────────╮
│ Tool     │ Main    │ Local   │ Installed │ Checked  │ Status                     │
╞══════════╪═════════╪═════════╪═══════════╪══════════╪════════════════════════════╡
│ 🦀 alpha │ a852d2d │ a852d2d │ a852d2d   │ just now │ installed                  │
│ 🔷 beta  │ 136b13b │ a852d2d │ a852d2d   │ just now │ behind main                │
│ 🐍 gamma │ a91c2d1 │ a91c2d1 │ 71ef3b0   │ 4m ago   │ install failed; will retry │
╰──────────┴─────────┴─────────┴───────────┴──────────┴────────────────────────────╯
```

If a remote can't be reached, `Main` shows the last known value. `Installed` is the last commit whose install command succeeded on this machine. It doesn't prove that the binary on `PATH` matches it.

Status shows the current checkout reason if a branch or tracked changes would cause a skip. A `last sync skipped` label gives the saved reason from the previous sync.

## Releases

`tup releases` tells you which tools have commits on remote `main` that no tag covers yet, so you can spot the ones you forgot to release:

```text
╭──────────┬────────────┬───────────┬─────────────────╮
│ Tool     │ Latest tag │ Since tag │ Status          │
╞══════════╪════════════╪═══════════╪═════════════════╡
│ 🦀 alpha │ v0.8.1     │ —         │ released        │
│ 🦀 beta  │ v0.2.5     │ 3 commits │ unreleased      │
│ 🔷 gamma │ —          │ —         │ couldn't check  │
│ 📁 notes │ —          │ —         │ no release tags │
╰──────────┴────────────┴───────────┴─────────────────╯

gamma: couldn't reach git@github.com:you/gamma.git

1 unreleased · 1 released · 1 without release tags · 1 couldn't check
```

In a terminal, `tup` reminds you after each sync, using only the tags already in your local repos, so it adds no network calls:

```text
2 pulled (5 commits) · 2 installed · 1 up to date
beta (3), gamma (1) have unreleased commits · run tup releases
```

The built-in pull fetches new tags on `main`, but a custom pull command, or a tag pushed while your checkout is already up to date, can leave local tags behind, so treat the line as a reminder and `tup releases` as the accurate check. Timers and pipes never get it. To turn it off, run `tup --feature release-hints off` or set `release_hints = false` in `settings.toml`.

`tup releases` reads remote `main` and the remote's tags with `git ls-remote`, picks the highest version tag (`v0.10.0` beats `v0.9.1`; `v1.0.0-rc.1` sorts below `v1.0.0`), and counts the commits between them in your local repo. Only tags that are a plain version count, so a repo whose tags are all like `nightly-2026` or `release/app/v1.4` shows `no release tags`. It never fetches or changes anything. If your local repo doesn't have remote `main` yet, run `tup` to pull it first. The command exits nonzero only when a tool couldn't be checked.

## Custom pull and install commands

Each tool can have its own commands. They run with `sh -c` inside the tool's repo:

```bash
tup add --install "cargo install --path ."   # custom install command
tup add --pull "stax rs"                     # custom pull command
tup add --pull ""                            # back to the built-in git fast-forward
tup add --pull-only                          # stop installing
```

> [!NOTE]
> Custom commands run in your real repo, but only when it's on a clean `main`. A pull command like `stax rs` has its usual side effects there, such as deleting merged branches.

## Run on a timer

`tup sync` is safe to run on a schedule. The timer environment must have `git`, `cargo`, `make`, and any custom commands on `PATH`.

**Linux (systemd user timer)**

```ini
# ~/.config/systemd/user/tup.service
[Unit]
Description=Sync personal Rust tools

[Service]
Type=oneshot
Environment=PATH=%h/.cargo/bin:/usr/local/bin:/usr/bin:/bin
ExecStart=%h/.cargo/bin/tup sync
```

```ini
# ~/.config/systemd/user/tup.timer
[Timer]
OnCalendar=*:0/30
Persistent=true

[Install]
WantedBy=timers.target
```

```bash
systemctl --user enable --now tup.timer
journalctl --user -u tup.service   # logs
```

**macOS (launchd)**

```xml
<!-- ~/Library/LaunchAgents/com.example.tup.plist -->
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.example.tup</string>
  <key>ProgramArguments</key>
  <array><string>/Users/you/.cargo/bin/tup</string><string>sync</string></array>
  <key>EnvironmentVariables</key>
  <dict><key>PATH</key><string>/Users/you/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin</string></dict>
  <key>StartInterval</key><integer>1800</integer>
  <key>StandardOutPath</key><string>/tmp/tup.log</string>
  <key>StandardErrorPath</key><string>/tmp/tup.log</string>
</dict>
</plist>
```

```bash
launchctl load ~/Library/LaunchAgents/com.example.tup.plist
```

## Requirements

- [Rust](https://rustup.rs) 1.100+ to build, with `~/.cargo/bin` on your `PATH`
- `git`
- `sh`, plus whatever your install commands use (`make`, `cargo`, ...)

> [!NOTE]
> Install commands run code from the repo, and custom commands run as you. tup never escalates privileges. Only register repos you trust.

## Troubleshooting

| Message | Fix |
|---|---|
| `no local repo recorded; run tup add inside it` | The entry predates path tracking. Run `tup add -y` inside the repo. |
| `no Git repo at <path>` | The repo moved or was deleted. Run `tup add` in its new location, or `tup remove <name>`. |
| `no remote in <path> points to <url>` | The repo's remote URL changed. Update `url` in `tools.toml`, or run `tup remove <name>` and then `tup add` inside the repo. |
| `skipped: on branch …` / `uncommitted changes` / `main has commits that aren't on origin` | Expected. Switch to a clean, pushed `main` and sync again. |
| `local main has diverged from origin/main` | Reconcile `main` by hand (rebase or reset), then sync. |
| `install failed; will retry` | Read the log path in the message, or the tail printed under it. The next sync retries. |
| `couldn't refresh; showing last known` | The remote was unreachable. Check the network or SSH access. |
| `another tup sync is already running` | Wait for the other run, which may be a timer, to finish. |
| A custom command works in your shell but not on a timer | Timers don't load shell aliases or functions. Use real binary names, such as `stax` instead of `st`. |

## License

MIT. See `LICENSE`.
