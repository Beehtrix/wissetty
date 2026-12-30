# Let the agent work in its own worktree on request (#351)

## Objective

A user can ask "implement X in its own worktree". The main agent then creates a git worktree with a new branch next to the repository and works there, while the conversation and the terminal stay in the main directory. The feature is an experiment, off by default. Without such a request nothing changes.

"Main directory" is the root of the checkout in which the session runs, also when that is itself a linked worktree.

## Out of Scope

- A worktree for every conversation by default, moving the session, copying uncommitted changes, setup scripts, separate worktrees for subagents, a merging tool.
- Entering an existing worktree. After `/worktree leave` the user works there with a session of their own.
- Known limits: shell commands and MCP tools can write anywhere; an interrupt during the creation can leave a worktree that belongs to no conversation, and `/worktree` lists it; `/worktree leave` or `remove` from another terminal during a running turn is overwritten by that turn; a cloned conversation uses the same worktree; `/commit` and the terminal still use the main directory; a subagent started in the same message as the creation is not bound.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add the experiment `agent_worktree`: `Experiment` in `crates/forge_domain/src/experiment.rs`, the config key in `crates/forge_config`, `wissetty.schema.json`. Follow `ask_user`. Tests: the existing config and environment tests, extended.
- [ ] 2. Add the active worktree (path, working directory inside it, branch, main directory) to `Metrics` in `crates/forge_domain/src/session_metrics.rs` and to `MetricsRecord` in `crates/forge_repo/src/conversation/conversation_record.rs`. In `crates/forge_app/src/orch.rs` copy the metrics of the tools into the conversation before it is saved after the tool calls, not after. Tests: round trip of the record, also of an old record; the saved conversation after a tool call has the new metrics.
- [ ] 3. Add a worktree service in `crates/forge_services` with a small infrastructure trait that runs `git` with an argument list, without a shell.
  - Create: check the branch name, resolve the base commit, create the branch and the empty directory (both steps fail when the target exists), add the worktree, copy the files. On an error remove only what this call created. Return the path, the branch and the uncommitted changes of the main directory.
  - Copies: files that git ignores and that match `.worktreeinclude` in the main directory. Files that exist in the worktree are not overwritten.
  - Losses: uncommitted and untracked files; ignored files matching `.worktreeinclude` that differ from the main directory; commits of a detached `HEAD` that no branch contains.
  - Remove: refuse when there are losses, unless forced; never delete the branch.
  - List: all worktrees of the repository.
  - Tests with real repositories in temporary directories for each point, including existing branch, existing directory, failed creation and names with spaces.
- [ ] 4. Add the tool `worktree` with the actions `create` (branch, optional base) and `remove` to `ToolCatalog`, following `ask_user`: description, input and output format, built-in agents, compaction summary. Only the main agent has it, and execution refuses it in a subagent, because a fork keeps the tool list. In restricted mode the permission rules see it as the `git worktree` command. The executor saves the change to the conversation at once. The description says to use it only when the user or the project rules ask for it, and alone before other calls. Tests: definitions, refusal in a subagent, refusal of a second worktree.
- [ ] 5. Use the worktree as working directory in `crates/forge_app/src/tool_registry.rs` and `tool_executor.rs`: relative paths, searches without a path, shell commands without a directory, plans, displayed paths. Permission rules with relative patterns apply to files in the worktree as to files in the main directory; a file read from the main directory is checked against the rules of that directory. Tests: each tool; allow and deny rules for both directories.
- [ ] 6. Guard changes in one place in the executor for `write`, `patch`, `multi_patch`, `remove`, `undo` and `plan`: resolve `..` and links, also for files that do not exist yet, and refuse a target in the main directory outside the worktree. When the directory of the worktree is missing, refuse these tools and `shell` and name `/worktree leave`. Tests: absolute path, `..`, link to a file, link to a directory, dangling link, missing worktree, temporary files still work.
- [ ] 7. Carry the worktree on: new subagents, resumed subagents and forks in `crates/forge_app/src/agent_executor.rs` get the current one of the parent; the system prompt in `app.rs` shows the worktree as working directory with one rule about the main directory; `@file` in a message is read from the worktree; tool hooks get the worktree as `cwd` in their input, but still run in the main directory, so that a protecting hook with a relative path keeps working. Tests for each.
- [ ] 8. Add `/worktree`, `/worktree leave` and `/worktree remove`, following the MCP commands: `crates/forge_main/src/{model,ui,cli}.rs`, `forge_api`, `:worktree` in the shell plugins, `wissetty worktree`. `remove` lists the losses and asks; without a terminal it refuses when there are losses. Tests: parser, plugin snapshots, plugin tests.
- [ ] 9. Add E2E tests in `crates/forge_main/tests/agent_worktree.rs` with the real binary, the scripted provider and real git repositories. Scenarios are in the verification criteria.
- [ ] 10. Write `docs/experimental/agent-worktree.md` as the manual with a trial by hand, its row in the README, the matching pages of `AGENTS.md`, release notes if the file exists, and a record in `docs/decisions/`.

## Verification Criteria

Each point is an E2E scenario unless noted:

- With the experiment off, the request to the provider has no `worktree` tool and `/worktree` says how to turn it on.
- The agent creates a worktree and then writes, patches, searches and runs a command with relative paths: the changes are in the worktree and the main directory is unchanged.
- Uncommitted changes of the main directory are reported and not copied; `.env` is copied only with `.worktreeinclude`.
- An existing branch or directory is refused and stays as it was.
- A write to the main directory through an absolute path, `..` or a link is refused; reading it works.
- A subagent and a fork write into the worktree and cannot write to the main directory.
- The rules hold after an interrupted turn, after compaction and in a new process that resumes the conversation.
- With a deleted worktree a write and a command fail and the main directory is unchanged; after `leave` they work in the main directory.
- The agent cannot remove a worktree with an untracked file or a changed `.env`; after a commit it can, and the branch and the commit stay.
- `/worktree remove` lists the losses; "no" keeps everything, "yes" removes the worktree and keeps the branch.
- All checks of `run-quality-check` pass (not an E2E scenario).

## Decisions

- The state is part of the metrics of the conversation: tools already change them, and they survive compaction and resuming. A new table or event is not needed.
- Changed copies are found by comparing with the main directory, not with stored checksums. When the user changes the original, the agent is refused once too often, but nothing is lost.
- The rules stay in force when the experiment is turned off later, so that work never moves silently to the main directory.
- `--sandbox` stays as it is: it moves the session and reuses worktrees.

## Potential Risks and Mitigations

1. **A tool still uses the main directory**
   Mitigation: one derived environment for the registry and the executor, and a test for each tool.
2. **The system prompt changes once when the worktree is created or left, so the prompt cache is lost once**
   Mitigation: it changes only at the start of a turn; the result of the tool informs the agent until then.
3. **The change is large**
   Mitigation: the shell plugins and `wissetty worktree` can ship later; the guard and the checks before a removal cannot be cut.

## Alternative Approaches

1. Only a rule in `AGENTS.md`: nothing prevents changes in the main directory.
2. Changing the working directory of the process: it moves the session, and subagents and other conversations share it.
