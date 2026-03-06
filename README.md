# tent

Temporary workspace manager for developers who live in the terminal.

Create disposable directories for quick experiments, AI coding sessions, or throwaway tasks — then find them later, keep the good ones, and clean up the rest.

## Install

```bash
cargo install --git https://github.com/WangYinlong90/tent
```

Or build from source:

```bash
git clone https://github.com/WangYinlong90/tent
cd tent
cargo install --path .
```

## Setup

Add to your `~/.zshrc` (or `~/.bashrc`):

```bash
eval "$(tent init zsh)"
```

Fish:

```fish
tent init fish | source
```

This gives you:

| Shortcut | Action |
|----------|--------|
| `tent new foo` | Create `~/tent/20260306-foo/` and cd into it |
| `tent open` | Fuzzy-pick a workspace and cd into it |
| `tc foo` | Create + open in Cursor |
| `tcc foo` | Create + open in Claude Code |
| `toc` | Pick + open in Cursor |
| `tocc` | Pick + open in Claude Code |

## Usage

```bash
# Create a workspace
tent new my-experiment

# List all workspaces
tent ls

# Filter by keyword
tent ls agent

# Fuzzy-pick and jump into one (requires fzf)
tent open

# Mark current workspace as keep (won't be cleaned up)
tent keep

# Move current workspace to ~/projects/ as a real project
tent land              # uses workspace name
tent land my-project   # custom project name

# See what would be cleaned up (dry run by default)
tent cleanup --days 14

# Actually clean up
tent cleanup --days 14 --force
```

## How it works

- Workspaces live in `~/tent/` (override with `TENT_ROOT`)
- Each workspace is a directory named `YYYYMMDD-<name>`
- `tent keep` creates a `.tent-keep` marker file
- `tent cleanup` skips directories with `.tent-keep`
- `tent land` moves the workspace to `~/projects/`, initializing git if needed
- `tent new` and `tent open` print the path to stdout; the shell wrapper does the `cd`

## License

MIT
