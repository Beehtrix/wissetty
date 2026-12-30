# Let the agent work in its own worktree on request (#351)

## Objective

A user can ask "implement X in its own worktree". The main agent then creates a git worktree with a new branch next to the repository and works there, while the conversation and the terminal stay in the main directory. The feature is an experiment, off by default.

"Main directory" is the root of the checkout in which the session runs, also when that is itself a linked worktree.

## Out of Scope

- Everything that the issue lists as out of scope.
- Entering an existing worktree.
- Known limits: shell commands and MCP tools can write anywhere; an interrupt during the creation can leave a worktree that belongs to no conversation, and `/worktree` lists it; a running turn overwrites a `leave` from another process; a cloned conversation uses the same worktree; `/commit` and the terminal still use the main directory; ignored files other than the copies are deleted with the worktree.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add the experiment `agent_worktree`: `Experiment` in `crates/forge_domain/src/experiment.rs`, the config key in `crates/forge_config`, `wissetty.schema.json`. Follow `ask_user`. Tests: extend the existing config tests.
- [ ] 2. Add the active worktree (path, working directory inside it, branch, main directory, copied files) to `Metrics` in `crates/forge_domain/src/session_metrics.rs` and to `MetricsRecord` in `crates/forge_repo/src/conversation/conversation_record.rs`. In `crates/forge_app/src/orch.rs` copy the metrics of the tools into the conversation before it is saved after the tool calls, not after. Tests: round trip of the record, also of an old record; the saved conversation after a tool call has the new metrics.
- [ ] 3. Add a worktree service in `crates/forge_services` with a small infrastructure trait that runs `git` with an argument list, without a shell.
  - Create: check the branch name, resolve the base commit, create the branch and the empty directory (both steps fail when the target exists), add the worktree, copy the files. On an error remove only what this call created. Return the path, the branch and the uncommitted changes of the main directory.
  - Copies: files that git ignores and that match `.worktreeinclude` in the main directory. Files that exist in the worktree are not overwritten, and a target that a link leads out of the worktree is an error.
  - Losses: uncommitted and untracked files; copied files that differ from the main directory; commits of a detached `HEAD` that no branch contains.
  - Remove: refuse when there are losses other than those the user confirmed; never delete the branch.
  - List: all worktrees of the repository.
  - Tests with real repositories for each point.
- [ ] 4. Add the tool `worktree` with the actions `create` (branch, optional base) and `remove` to `ToolCatalog`, following `ask_user`: description, input and output format, built-in agents, compaction summary. Only the main agent has it, and execution refuses it in a subagent, because a fork keeps the tool list. In restricted mode the permission rules see it as the `git worktree` command. The executor saves the change to the conversation at once. Its description limits it to requests of the user or the project rules. It must be the only call of a message: otherwise `orch.rs` runs none of the calls and says so, because subagents start before other calls. Tests: definitions, refusal in a subagent, a second worktree, a message with more calls.
- [ ] 5. Use the worktree as working directory in `crates/forge_app/src/tool_registry.rs` and `tool_executor.rs`: relative paths, shell commands without a directory, displayed paths. Two services find the directory themselves and get it as an argument instead: `fs_search.rs` without a path and `plan_create.rs`. Relative permission rules apply in both directories. Tests: each tool; allow and deny rules for both directories.
- [ ] 6. Guard changes in one place in the executor for `write`, `patch`, `multi_patch`, `remove`, `undo` and `plan`: resolve links and then `..`, also for files that do not exist yet, and refuse a target in the main directory outside the worktree. When the directory of the worktree is missing, refuse these tools and `shell` and name `/worktree leave`. Tests: absolute path, `..`, links to files and directories, dangling link, link followed by `..`, missing worktree.
- [ ] 7. Carry the worktree on: new subagents, resumed subagents and forks in `crates/forge_app/src/agent_executor.rs` get the current one of the parent; the system prompt in `app.rs` shows the worktree as working directory with one rule about the main directory; `@file` in a message is read from the worktree; tool hooks get the worktree as `cwd` in their input. `CommandHookInput` gets a separate directory to run in, still the main directory, so that protecting hooks with a relative path keep working. Tests for each.
- [ ] 8. Add `/worktree`, `/worktree leave` and `/worktree remove`, following the MCP commands: `crates/forge_main/src/{model,ui,cli}.rs`, `forge_api`, `:worktree` in the shell plugins, which call `wissetty conversation worktree <id>`. Without them nobody could leave a worktree there. `remove` lists the losses, asks, and asks again when they changed meanwhile; without a terminal it refuses. Tests: parser, plugin snapshots, plugin tests.
- [ ] 9. Add E2E tests in `crates/forge_main/tests/agent_worktree.rs` with the real binary, the scripted provider and real repositories, for the scenarios below.
- [ ] 10. Write `docs/experimental/agent-worktree.md` as the manual with a trial by hand, the other pages that `AGENTS.md` requires, and a record in `docs/decisions/`.

## Verification Criteria

E2E scenarios:

- Experiment off: the request has no `worktree` tool, and `/worktree` says how to turn it on.
- After the creation, writes, patches, searches and commands with relative paths happen in the worktree; the main directory is unchanged.
- Uncommitted changes are reported, not copied; `.env` is copied only with `.worktreeinclude`; an existing branch or directory is refused.
- Writes to the main directory by absolute path, `..` or link are refused; reading works. The same holds for a subagent and a fork.
- The rules hold after an interrupt, compaction and resuming in a new process.
- Worktree deleted by hand: writes and commands fail; after `leave` they work in the main directory.
- The agent cannot remove a worktree with an untracked file or a changed `.env`; after a commit it can, and the branch stays.
- `/worktree remove` lists the losses; "no" keeps everything, "yes" keeps only the branch.

All checks of `run-quality-check` pass.

## Decisions

- The state is part of the metrics of the conversation: tools already change them, and they survive compaction and resuming.
- Copies are compared with the main directory, not with stored checksums. A changed original only causes a needless refusal.
- The rules stay in force when the experiment is turned off later.
- `--sandbox` stays as it is: it moves the session and reuses worktrees. The working directory of the process does not change, because other conversations share it.

## Potential Risks and Mitigations

1. **A tool still uses the main directory**
   Mitigation: one derived environment for the registry and the executor, and a test for each tool.
2. **The change is large**
   Mitigation: PowerShell support can ship later; the guard and the checks before a removal cannot be cut.
