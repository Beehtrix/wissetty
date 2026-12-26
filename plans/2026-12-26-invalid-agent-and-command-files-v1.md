# One invalid agent or command file must not block the others

## Objective

Today one file with broken front matter in an agents or commands directory stops every agent or every command from loading, and a broken command even stops the start of a session. After this change the broken file is skipped, everything else works, and the user sees which file is broken and why. This matters more once people copy agents and commands from a shared repository.

A broken file never makes a less restricted definition active without notice: if `.wissetty/agents/wissetty.md` limits the tools of the default agent and breaks, the built-in agent must not take its place.

## Out of Scope

- Files that cannot be read or are not UTF-8: the directory reader leaves them out without a message, as today.
- A directory that cannot be listed: stays an error, as today.
- Hiding by the `id` or `name` inside a broken file. Only the file name counts. Known limit, documented: a file that replaces another definition should have the same name as its `id` or `name`.
- The ZSH plugin. It discards the messages of the list commands, so for a broken command it says "not found"; its prefix match of names exists today. Known limit, documented: `wissetty cmd list --custom` shows the reason.
- Agents without `user_prompt` do not receive custom commands, and the built-in command `github-pr-description` names a skill that does not exist. Separate defects with their own pull request.
- `wissetty agent show` and the shared repository: later pull requests.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add a small domain type `InvalidDefinition` with the path of the file and the reason as text, in `crates/forge_domain`. Both loaders and the interface use it.
- [ ] 2. Agents, `crates/forge_repo/src/agent.rs:47-115`: `init_agent_dir` returns the valid definitions and the invalid files of one directory instead of stopping at the first error. `load_all_agents` goes through the directories in the order of today (built in, data directory, `.forge`, `.wissetty`). In each one it first removes the definitions found so far whose ID equals the file name of an invalid file, then adds the valid ones. `forge.md` counts as `wissetty`, because `AgentId` maps the old name (`crates/forge_domain/src/agent.rs:17-45`). An error in a built-in definition still stops loading.
  - Tests, with temporary directories like `test_load_agents_reads_both_project_directories`: a broken file next to a valid one; a broken `.wissetty/agents/sage.md` removes the built-in `sage`; a broken `.forge/agents/x.md` does not remove a valid `.wissetty/agents/x.md`; a broken `forge.md` removes `wissetty`.
- [ ] 3. Commands, `crates/forge_services/src/command.rs:57-105`: the same rule with the name of the command. The cache keeps the invalid files together with the commands, so both come from one read.
  - Tests: a broken file next to a valid one; a broken `github-pr-description.md` removes the built-in command; a broken file with lower precedence does not remove a valid one.
- [ ] 4. Make the invalid files available to the interface: one method each on `AgentRepository`, `AgentRegistry` and `CommandLoaderService`, and one on `API` that joins both lists, sorted by path. If one loader fails, its error is logged and the files of the other are still returned (`crates/forge_app/src/infra.rs`, `crates/forge_app/src/services.rs`, `crates/forge_api/src/api.rs`). Depends on 2 and 3.
- [ ] 5. Show them, `crates/forge_main/src/ui.rs`: one helper writes a warning per file to stderr with path and reason, through `writeln_to_stderr`. It escapes control characters in both, because the name and the content of a copied file could otherwise change what the terminal shows. Call it at the end of `init_state` (`ui.rs:3811`), which runs once for a session, a prompt and `cmd execute`, and in `on_show_agents` (before its early return for an empty list), `on_show_commands` and `on_show_custom_commands`, which do not run `init_state`. Standard output stays unchanged, so `--porcelain` can still be parsed. Depends on 4.
  - Test: a path and a reason with an escape character and a line break give one line without control characters.
  - Check with the debug build, a temporary home and a local HTTP server that answers like an OpenAI-compatible provider, set as the custom provider of that home: `agent list`, `cmd list --custom --porcelain` with stdout and stderr apart, `-p "test"` and `cmd execute` of a valid command with a broken file present, and `--agent sage -p "test"` with a broken `sage.md`, which must end with "agent not found" and not with an answer.
- [ ] 6. Texts: `docs/customization.md:156`, `docs/troubleshooting.md:38`, the skills `create-agent` (line 77) and `create-command` (line 43) say that one invalid file stops all files. Describe the new behaviour and the two known limits, and add a line to `docs/releases/v1.0.0.md`.
  - Check: search for the old statement finds nothing, and `CI=1 cargo test -p forge_ci` passes.

## Verification Criteria

- With one broken and one valid custom agent, `wissetty agent list` lists the valid and the built-in agents on stdout and names the broken file and the reason on stderr.
- A plain prompt gets an answer while a command file is broken.
- With a broken `sage.md` in the project, the built-in `sage` cannot be used.
- Without broken files the output of all commands is the same as before.
- The tests of the workspace, clippy and the format check pass.

## Decisions

- Skipping a file also hides lower definitions of the same file name. Falling back to them could give an agent tools that the user had taken away.
- The loaders report and the interface prints. Loading also happens in the background, where printing would disturb the prompt.

## Potential Risks and Mitigations

1. **The user overlooks the warning and wonders why an agent is missing**
   Mitigation: the list commands repeat it, and the troubleshooting page points to them.
2. **Agent files are read again for the warning, so an edit in between can give a different result**
   Mitigation: accepted; the next start shows the current state.

## Alternative Approaches

1. Only write the skipped files to the log. Nobody looks there before wondering why an agent is missing.
