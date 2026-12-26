# Shared agents and commands

## Objective

Users can share skills, agents and commands through one repository, `aigent-ist/wissetty-extras`, and can read and adapt the built-in agents. Two bugs in the application stand in the way and are fixed first.

## Status

- [ ] Stage 1: application, both bugs (this branch)
- [ ] Stage 2: application, `wissetty agent show`
- [ ] Stage 3: `aigent-ist/skills` becomes `aigent-ist/wissetty-extras`, with agents, commands and checks
- [ ] Stage 4: application, link and description in the documentation and the README

Each stage is one pull request against `main` and starts when the one before is merged. When stage 1 is merged, the open stages move to an issue and this file is removed. Nothing here makes a repository public or starts a release.

## Findings

1. Text after a custom command replaces the saved prompt (`extract_command_value`, `crates/forge_main/src/model.rs`). `/check only the docs` sends "only the docs". The renderer (`crates/forge_app/src/user_prompt.rs`) already offers the variable `parameters`, and the built-in command `github-pr-description` uses it, but the template that contains it is thrown away. The user's text is also parsed as a template, so `{{` in it fails, and line breaks are lost.
2. One invalid file in an agent or command directory makes loading of all agents or all commands fail (`crates/forge_repo/src/agent.rs`, `crates/forge_services/src/command.rs`). For an agent the message does not name the file. A `README.md` in the directory is enough. A command without `name` is accepted with an empty name and cannot be called.
3. The built-in agents are embedded in the binary. The documentation links to their source, but nothing shows the version that is installed. `wissetty` and `muse` have `mcp_*`, `sage` has no MCP tools. `tools` accepts patterns such as `mcp_github_*`, which is not documented.
4. `wissetty.md` tells the agent never to reveal its system prompt. The prompt is public, and the rule can stop the agent from helping a user who wants to adapt it.

## Stage 1: both bugs

### Text after a command

- The saved prompt is always the template. The text after the name is passed on as the user wrote it, including line breaks, as one entry of `UserCommand::parameters`; only spaces around it are removed.
- If the template refers to `parameters` inside `{{ }}`, the text goes there. Otherwise it is added after the prompt, separated by an empty line. This happens in `user_prompt.rs`, where the template is rendered.
- A command without a saved prompt sends only the text.
- The text is inserted as a value and never parsed as a template.
- `github-pr-description` names the skill that exists, `github-pr-description`.

### Invalid files

- An invalid agent or command file is skipped, the others are loaded. A command without `name` is invalid.
- A skipped file never lets an entry of the same name from a place with lower precedence through. Otherwise a broken `.wissetty/agents/wissetty.md` that limits the tools would silently bring back the built-in agent with all tools. The name is the `id` or `name` in the front matter if it can be read, else the file name without `.md`; the former agent name `forge` counts as `wissetty`. Such a name is not available until the file is corrected.
- A valid file from a place with higher precedence than the invalid one is used as usual.
- Built-in files must be valid; an error there still stops loading.
- The user sees one warning per file, with its path and the reason, on stderr, so that output for scripts does not change. It is shown when a session, a prompt or a command starts and by `agent list` and `cmd list`, once per process and file.
- To carry the information: a domain type `InvalidFile` (path, reason); `AgentRepository` and `CommandLoaderService` get a method that returns the skipped files; the API passes it on; `ui.rs` prints it.

### Texts

`docs/customization.md` (text after a command, `{{parameters}}`, invalid files), the built-in skills `create-command` and `create-agent` (same points).

### Tests

- Model: text with and without a saved prompt, line breaks, `{{` in the text. The tests `test_extract_command_value_*` that fix the old behaviour are replaced.
- Rendering: with `{{parameters}}`, with `{{#if parameters}}`, without, with empty text.
- Loading, for agents and for commands: an invalid file next to a valid one; an invalid file that hides a lower entry, by front matter and by file name; an invalid file below a valid one; a missing command name; a `README.md`.
- By hand with a debug build, a temporary home directory and a local fake provider: `cmd execute`, `-p`, interactive mode, `agent list --porcelain` with stdout and stderr apart.

## Stage 2: `wissetty agent show`

- `wissetty agent show <id>` prints the definition in use, front matter and prompt, unchanged and without decoration, so that it can be redirected into a file. For an own agent this is the content of its file.
- `wissetty agent show <id> --builtin` prints the version that comes with the application, also when an own agent replaces it. An unknown ID is an error with a non-zero exit code.
- It needs no login and no model.
- Skill `create-agent`: to base an agent on an existing one, run `agent show`, write the result under a new `id` and change only what was asked for. Prefer a new ID. MCP tools can be limited to one server with `mcp_<server>_*`.
- `docs/customization.md` gets the section "Change a built-in agent": copy under a new ID (the built-in one stays) or under the same ID (replaces it). A copy does not receive later improvements; compare it with `agent show <id> --builtin` after an update. Example: `wissetty` with one MCP server, or without any. `wissetty list tool <id>` shows the result.
- `docs/mcp.md` and `docs/cli.md` are updated. The confidentiality rule is removed from `wissetty.md`.

The built-in agents are not copied to the extras repository: copies there would not match the installed version.

## Stage 3: `aigent-ist/wissetty-extras`

- Rename the repository; GitHub redirects the old address. Update its description, README and NOTICE.
- `agents/reviewer.md`: reviews code, tools `search` and `read` only, so it cannot change anything.
- `agents/test-writer.md`: writes tests, runs them, does not change the code under test without saying so.
- `commands/check.md`: finds and runs the project's formatter, linter and tests, fixes what they report.
- `commands/review.md`: collects the diff and reviews it, through `reviewer` if it is installed.
- `commands/fixme.md`: works through `FIXME` comments with the skill `resolve-fixme`, and says how to install it if it is missing.
- The README says that `npx skills add` installs skills only, and how to copy agents and commands to the project or the data directory.
- A workflow with pinned actions and read-only permissions runs a script that checks: front matter, required fields, name equals file name, no duplicates, known tool names, every entry listed in the README. It does not run Wissetty, because there is no public release yet.
- By hand: every file loaded and called with a debug build in a temporary home directory.

## Stage 4: documentation in the application

- `docs/customization.md`: "More skills" becomes "More skills, agents and commands" with the new link.
- `README.md`: one sentence about `wissetty-extras`.

## Risks

- Someone may rely on text replacing the saved prompt. There has been no release of Wissetty, and the release notes will mention the difference from ForgeCode.
- Hiding the default agent because of a broken file makes sessions fail. This is intended; the warning names the file.

## Not in this plan

- `wissetty add <name>` to install from the extras repository: after v1.0.0.
- A file that changes single fields of a built-in agent and keeps its prompt (`extends`). It would avoid the copy, but adds merge rules. Decide when users ask for it.
