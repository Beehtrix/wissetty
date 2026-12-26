# Shared agents and commands

## Objective

Users can share skills, agents and commands through one repository, `aigent-ist/wissetty-extras`, and can read and adapt the built-in agents. Two bugs in the application stand in the way and are fixed first.

## Status

- [ ] Stage 1a: application, text after a command (this branch)
- [ ] Stage 1b: application, invalid agent and command files
- [ ] Stage 2: application, `wissetty agent show`
- [ ] Stage 3: `aigent-ist/skills` becomes `aigent-ist/wissetty-extras`, with agents, commands and checks
- [ ] Stage 4: application, link and description in the documentation and the README

Each stage is one pull request against `main` and starts when the one before is merged. The last commit of stage 1a, before its merge, removes this file: the open stages move to an issue, lasting decisions to `docs/decisions/`, behaviour to `docs/`. Nothing here makes a repository public or starts a release.

## Findings

1. Text after a custom command replaces the saved prompt (`extract_command_value`, `crates/forge_main/src/model.rs`). `/check only the docs` sends "only the docs". The renderer (`crates/forge_app/src/user_prompt.rs`) already offers the variable `parameters`, and the built-in command `github-pr-description` uses it, but the template that contains it is thrown away. The user's text is also parsed as a template, so `{{` in it fails, and line breaks are lost.
2. An agent without `user_prompt` never receives a command: the renderer expands commands only in the branch with `user_prompt`, and the other branch uses `as_user_prompt()`, which is `None` for a command.
3. One invalid file in an agent or command directory makes loading of all agents or all commands fail (`crates/forge_repo/src/agent.rs`, `crates/forge_services/src/command.rs`). If the front matter of an agent cannot be parsed, the message does not name the file. A `README.md` in the directory is enough. A command without `name` is accepted with an empty name and cannot be called.
4. Files that cannot be read or are not UTF-8 are dropped silently (`crates/forge_infra/src/fs_read_dir.rs`), so a lower entry of the same name is used. Files are returned in the order in which reading finishes, so which of two files with the same name wins is random.
5. In ZSH a command that is missing from `list commands --porcelain` is reported as "not found", and stderr of that call is discarded. `ask` and `plan` are always listed.
6. The built-in agents are embedded in the binary. The documentation links to their source, but nothing shows the version that is installed. `wissetty` and `muse` have `mcp_*`, `sage` has no MCP tools. `tools` accepts patterns, which is not documented.
7. `wissetty.md` tells the agent never to reveal its system prompt. The built-in part is public, and the rule can stop the agent from helping a user who wants to adapt it.

## Stage 1a: text after a command

- For a command called by name, the saved prompt is always the template. The text is the unchanged part of the input after the name, including line breaks, without spaces around it. It is passed as one entry of `UserCommand::parameters`; the type stays `Vec<String>`, and so does its serialized form.
- Nonempty text is added after the prompt, separated by an empty line, unless the prompt itself outputs it. To decide this, the prompt is rendered once with a unique marker as `parameters`: if the marker is in the result, the prompt places the text. So `{{parameters}}` and `{{json parameters}}` count, while `{{#if parameters}}Be careful.{{/if}}`, comments, escaped expressions and branches that are not taken do not. No text is searched for the word `parameters`.
- Adding means that `UserCommand::template` becomes the saved prompt plus an empty line plus `{{parameters}}`. This happens where a named command is parsed (`model.rs`), with a helper next to the template engine in `forge_app`. The renderer needs no new rule, and the text stays a value that is never parsed as a template.
- If the marker cannot be rendered because the prompt is an invalid template, the template is passed on unchanged and the normal rendering reports the error.
- A command without a saved prompt sends only the text; without text too, it is an error that names the command.
- `--event` builds its `UserCommand` itself and does not pass this place, so its template and parameters work as before.
- The renderer expands a command before it looks at `user_prompt`. The result is the event value for an agent with `user_prompt`, and the message itself for an agent without one.
- `cmd execute` still joins its arguments with one space, so line breaks and spaces are kept only inside a quoted argument. ZSH passes the text as one argument. `-p`, piped input and tasks for sub-agents are plain text and do not change.
- `github-pr-description` names the skill that exists, `github-pr-description`.

Texts: help of `cmd execute` in `crates/forge_main/src/cli.rs`; `docs/cli.md`; `docs/zsh.md`; `docs/customization.md` (text after a command, `{{parameters}}`, `user_prompt` is optional); the built-in skills `create-command` and `create-agent`.

Tests:

- Parser: text with and without a saved prompt, line breaks and repeated spaces, `{{` in the text, only spaces, no text and no prompt. The tests `test_extract_command_value_*` that fix the old behaviour are replaced.
- Helper: `{{parameters}}`, `{{json parameters}}`, `{{#if parameters}}` that only checks, `{{#if parameters}}{{parameters}}{{/if}}`, a comment, an escaped expression, an invalid template.
- Renderer: a command for an agent with and without `user_prompt`; a `UserCommand` as `--event` sends it, with unused parameters, gives the same result as before.
- By hand with a debug build, a temporary home directory and a local fake provider: `cmd execute`, interactive mode, the ZSH dispatcher, `-p`, `--event`.

## Stage 1b: invalid files

Loading:

- The directory reader returns every matching file with its path and either its content or the error, sorted by path.
- A file is invalid if it cannot be read, is not UTF-8, has no front matter or front matter that does not match the type, or has an empty `id` or `name`. Whether a prompt is a valid template is not checked at this point.
- An invalid file is skipped, the others are loaded.
- The name of a file is the `id` or `name` in its front matter if that can be read on its own, else the file name without `.md`. The former agent name `forge` counts as `wissetty`.
- Directories are resolved one after the other, from low to high precedence: built in, data directory, `.forge`, `.wissetty`. In each directory first the invalid files remove their names from the result so far, then the valid files add theirs. So an invalid file never lets a lower entry through, a valid file in the same directory wins over an invalid one, and a directory with higher precedence can add the name again. Of two valid files with the same name in one directory the last by path wins.
- Limit of this rule, to be documented: if the front matter cannot be read, only the file name is known. A file that replaces another agent or command and must stay effective when it breaks should therefore have the same file name as the `id` or `name`. The page says this next to the instructions for limiting an agent.
- Built-in files must be valid; an error there still stops loading.

Warnings:

- Resolution returns the entries and the list of skipped files (`InvalidFile`: path, reason) together. The functions for agents and commands that exist today return the entries. One new API call returns the skipped files of both kinds; for agents it runs the discovery again, because agents are not cached there, for commands it uses the cached result.
- Only the user interface prints, in the foreground, one line per path on stderr, and remembers which paths it has printed. Loading in the background only fills caches and cannot swallow or repeat a warning. The call is made when a session, a prompt or a command starts and by `agent list`, `list agent`, `cmd list`, `list commands`.
- ZSH: when the dispatcher does not find a name, it repeats `list commands --porcelain` with stdout discarded and stderr shown before it prints "not found". Completion stays silent. When a name is found, the program that is started prints the warning itself.
- `ask` and `plan` are listed only if `sage` and `muse` are available.

Texts: `docs/customization.md`, `docs/troubleshooting.md` if it mentions the old behaviour, `docs/zsh.md`, the skills `create-command` and `create-agent`.

Tests:

- Reader: a file without read permission (Unix), a file that is not UTF-8, order.
- Loading, for agents and for commands: an invalid file next to a valid one; hiding a lower entry by front matter and by file name; an unreadable file; an invalid file below a valid one; `.forge` against `.wissetty` in both directions; valid and invalid file with the same name in one directory; two valid ones; an empty or missing name; a `README.md`; `forge.md` hides `wissetty`.
- A blocked agent is not offered for delegation, and naming it is an error.
- `list commands --porcelain`, `cmd list --custom` and `agent list --porcelain` with stdout and stderr apart; `ask` missing when `sage` is blocked.
- By hand: the ZSH plugin itself with a blocked command.

## Stage 2: `wissetty agent show`

- `wissetty agent show <id>` prints the source of the definition in use, byte for byte and without decoration, so that it can be redirected into a file. The discovery of stage 1b keeps the source of each entry, and the command takes it from there, before the tools of `wissetty` are adjusted to `subagents` and before an agent for a session is built.
- `wissetty agent show <id> --builtin` prints the version that comes with the application, from the same embedded table that the loader uses.
- It needs no login, no model and no session.
- An unknown or blocked ID and a failed write are errors with exit code 1. `UI::run` prints errors and `main` returns success today, so `run` returns whether the command failed, and `main` uses this only for `agent show`. Whether all commands should do so is a separate question.
- Skill `create-agent`: to base an agent on an existing one, run `agent show`, write the result under a new `id` and change only what was asked for. Prefer a new ID.
- `docs/customization.md` gets the section "Change a built-in agent": copy under a new ID (the built-in one stays) or under the same ID (replaces it; use the same file name). A copy does not receive later improvements; compare it with `agent show <id> --builtin` after an update.
- The same section shows how to limit MCP tools. `tools` is a filter on tool names, and the tools of a server are called `mcp_<server>_tool_<tool>`, with the server name as `wissetty list tool <id>` shows it. Example: replace `mcp_*` with `mcp_github_tool_*`, or remove it. If the names of two servers still overlap, list the tools one by one. The filter covers the agent itself: with `task` it can still hand work to an agent that has other tools, so remove `task` too if that matters.
- `docs/mcp.md` and `docs/cli.md` are updated.
- In `wissetty.md` the confidentiality rule changes: the built-in definition is public and can be shown with `wissetty agent show`; instructions that come from the user's session, such as project instructions, are still not repeated to third parties.

Tests: own and built-in agents byte for byte, `--builtin` with a replaced agent, `subagents = false` does not change the output, unknown ID with exit code 1, all in a temporary home directory without a session.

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
- `README.md`: one sentence about `wissetty-extras`, as requested by the maintainer.

## Checks for every application stage

`cargo test` for the whole workspace, clippy with `-D warnings` for the changed crates, `cargo +nightly fmt`, and `cargo test -p forge_ci` for the documentation.

## Risks

- Someone may rely on text replacing the saved prompt. There has been no release of Wissetty, and the release notes will mention the difference from ForgeCode.
- Hiding the default agent because of a broken file makes sessions fail. This is intended; the warning names the file.

## Not in this plan

- `wissetty add <name>` to install from the extras repository: after v1.0.0.
- A file that changes single fields of a built-in agent and keeps its prompt (`extends`). It would avoid the copy, but adds merge rules. Decide when users ask for it.
