# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### 🚀 Features

- In a terminal, `tup sync` ends with a line naming tools whose `main` has commits since their newest version tag. Turn it off with `tup --feature release-hints off`.
- The built-in pull also fetches new tags on `main`.
- Project icons are now Nerd Font glyphs drawn in each language's color by default. Terminals without a Nerd Font can switch back with `tup --feature icons emoji` or `icons = "emoji"` in `settings.toml`.

## [0.3.0] - 2026-12-16

### ⚡ Performance

- Skip unused Git history counts and unnecessary progress waits
## [0.2.6] - 2026-12-11

### 🚀 Features

- Add releases command to spot unreleased commits
- Show every command's results in a table and add tup ls
- Draw the results table live and fill rows in place
- Make install use the release recipe

### 🐛 Bug Fixes

- Show sync failure reasons in terminal rows
- Check local checkout before refreshing remote main
- Only count plain version tags as releases
- Keep the live table on screen in short terminals

### 💼 Other

- Rename toolsync to tup
- Updated cargo lock
## [0.2.5] - 2026-11-28

### 🚀 Features

- Report pulled commits and sync outcomes
- Show terminal icons for project types
- Persist icon preferences and refresh skip reasons

### 🐛 Bug Fixes

- Match fetch URLs in partial clones
## [0.2.4] - 2026-11-27

### 🐛 Bug Fixes

- Skip unpushed main instead of failing with a custom pull command

### ⚡ Performance

- Cut git process launches per tool from 9 to 3
## [0.2.2] - 2026-11-27

### ⚡ Performance

- Skip the pull when the repo already has remote main
## [0.2.1] - 2026-11-27

### 🚀 Features

- Use ~/.config and ~/.local/share on macOS too
## [0.2.0] - 2026-11-27

### 🐛 Bug Fixes

- Keep progress rows short of the terminal edge
- Status reads each repo's local main
## [0.1.0] - 2026-11-27

### 🚀 Features

- Initial toolsync MVP
- [**breaking**] Replace shared manifest with per-machine tool list
- Parallel sync with live progress, colors, add prompts; rename binary to tsync
- Status checks every remote in parallel
- Live per-tool status rows and tsync config
- [**breaking**] Sync in place in the registered repo; no more clones
- Tsync --pull pulls without installing

### 📚 Documentation

- Restyle README; fix release packaging for the tsync binary

### ⚙️ Miscellaneous Tasks

- Commit Cargo.lock for reproducible installs
