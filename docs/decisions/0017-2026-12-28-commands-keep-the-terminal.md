# 0017: Commands of the agent keep the terminal

- **Date:** 2026-12-28
- **Status:** in force
- **Source:** [#216](https://github.com/aigent-ist/wissetty/issues/216)

## Decision

- A command of the agent stays in the session and process group of Wissetty.
- While it runs, Wissetty handles `SIGTTIN` itself and continues its process group, so shells that wait for the terminal try again until it is free.
- After the command, Wissetty takes the terminal back only if the job that had it no longer exists.

## Reasons

- `sudo` and `ssh` ask for a password on the terminal, and Ctrl+C reaches the command directly.
- Interactive shells that start at the same time stop the whole process group, which includes Wissetty.

## Rejected

- **An own session for each command (`setsid`):** the command would have no terminal, so programs could not ask for a password, and Wissetty would have to end all child processes after Ctrl+C. The scripts of `doctor` and `keyboard` ask for nothing, so they do run in their own session.
- **Ignoring `SIGTTIN`:** the command would inherit this.
- **Taking the terminal back from a running job:** it may be the user's shell after Wissetty was put in the background.

## Consequences

- A background process that starts an interactive shell after the command has ended can still suspend Wissetty.
- If the user puts Wissetty in the background while a command reads from the terminal, the command is continued repeatedly until Wissetty is in the foreground again.
