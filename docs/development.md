# Try a development build

This page is for contributors. It shows how to try a change of Wissetty by hand before you open a pull request. `scripts/dev.sh` builds the program and starts it apart from an installed Wissetty: your settings, login, conversations and shell history stay as they are.

The script runs on Linux and macOS and needs Bash and the Rust toolchain from [Contributing](../CONTRIBUTING.md#setup).

## First start

1. Clone the repository and start the script. The first build takes several minutes, later ones build only what changed:

   ```bash
   git clone https://github.com/aigentist/wissetty.git
   cd wissetty
   scripts/dev.sh zsh
   ```

   Use `bash` or `pwsh` if you do not have Zsh. `pwsh` needs PowerShell 7.4 or later.

2. Sign in inside this shell. The trials have their own login, which all worktrees and all later trials share:

   ```bash
   wissetty provider login
   ```

3. Ask something with `: your question`, and leave the trial with `exit`.

## Start a trial

| Command | What it starts |
| --- | --- |
| `scripts/dev.sh` | Interactive mode |
| `scripts/dev.sh zsh` | Zsh with the plugin of this build |
| `scripts/dev.sh bash` | Bash with the plugin of this build |
| `scripts/dev.sh pwsh` | PowerShell with the plugin of this build |

In a trial shell, both `wissetty` and the `:` commands use the tried build, so you can also try single commands there, such as `wissetty --help`.

| Option | Use |
| --- | --- |
| `--no-build` | Start the last successful build of this worktree |
| `--data DIR` | Use another data directory than `~/.wissetty-dev` |

## Work next to an agent

1. Let the agent work in its own worktree.
2. Open a second terminal, go to the same worktree and start `scripts/dev.sh`.
3. Try the change and tell the agent what is wrong. It can go on editing and building, because a running trial keeps its own copy of the program.
4. Leave the trial and start the script again to get the new state.

If the code does not compile at the moment, or the agent is building, start the last successful build with `--no-build`.

## Try a change in another project

The script always builds the worktree that contains it, but the trial starts in the current directory. Go to the other project and call the script by its path:

```bash
cd path/to/a/test-project
path/to/wissetty/scripts/dev.sh
```

Do this when the agent of the trial shall change files. Otherwise it works on the source code of Wissetty itself.

## Try a first start

An empty data directory shows what a new user sees:

```bash
scripts/dev.sh --data "$(mktemp -d)"
```

## Delete the trial data

End all trials, then delete the directory. The next trial needs a new login:

```bash
rm -r ~/.wissetty-dev
```

Do the same when a trial fails because another branch has changed the database.

## Limits

- **A trial is not a sandbox.** The agent, its tools and your hooks really run with your rights.
- `wissetty setup` and `wissetty config migrate` also write outside the data directory. Try them only with a temporary home directory.
- The trial shells do not read your own startup files, so they do not show conflicts with your other shell plugins.
- After a build without PowerShell support, `scripts/dev.sh pwsh --no-build` stops with a message. Run it once without `--no-build`.
- Every running trial keeps a copy of the program, about 800 MB, in the temporary directory. It is deleted when the trial ends.
- There is no script for Windows.
