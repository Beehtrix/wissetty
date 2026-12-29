# 0022: Trials of a development build use a copy and their own data

- **Date:** 2026-12-29
- **Status:** in force
- **Source:** [#304](https://github.com/aigentist/wissetty/issues/304)

## Decision

`scripts/dev.sh` builds the worktree that contains it and starts a copy of the program. All trials share the data directory `~/.wissetty-dev`. The trial shells do not read the startup files of the developer. A development build names its branch and commit in the version that is shown locally, but not in requests to model providers and MCP servers.

## Reasons

- The plugins start the program again for every `:` command. Without a copy, a build of an agent would change a running trial.
- With shared data one login is enough for all worktrees.
- Startup files can point to the real data or to the installed version.
- Names of branches can be private.

## Rejected

- **Only a skill for agents:** every trial by hand would need an agent.
- **Data for every worktree:** it needs a login or a copy of the keys each time.
- **The number of the pull request in the version:** it needs a request to GitHub during the build and usually does not exist yet.
