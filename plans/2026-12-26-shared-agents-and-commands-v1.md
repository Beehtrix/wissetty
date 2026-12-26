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
3. One file whose front matter is missing or does not parse makes loading of all agents or all commands fail (`crates/forge_repo/src/agent.rs`, `crates/forge_services/src/command.rs`). If the front matter of an agent cannot be parsed, the message does not name the file. A `README.md` in the directory is enough. A command without `name` is accepted with an empty name and cannot be called.
4. Files that cannot be read or are not UTF-8, and links whose target is missing, are dropped silently (`crates/forge_infra/src/fs_read_dir.rs`), so a lower entry of the same name, if there is one, is used. Files are returned in the order in which reading finishes, so which of two valid files with the same name in one directory wins is random.
5. In ZSH a command that is missing from `list commands --porcelain` is reported as "not found", unless the list is empty and there is text, which is then sent as a prompt; and stderr of that call is discarded. `ask` and `plan` are always listed. The dispatcher looks for a name with `grep "^name\b"`, so `check` is found when only `check-more` exists.
6. The built-in agents are embedded in the binary. The documentation links to their source, but nothing shows the version that is installed. `wissetty` and `muse` have `mcp_*`, `sage` has no MCP tools. `tools` accepts patterns, which is not documented.
7. `wissetty.md` tells the agent never to reveal its system prompt. The built-in part is public, and the rule can stop the agent from helping a user who wants to adapt it.

## Stage 1a: text after a command

- For a custom command called by name, the saved prompt is always the template. The text is the part after the name as the parser receives it, including line breaks, without spaces around it. What happens before the parser stays: the interactive editor normalizes line endings and wraps paths, `cmd execute` joins its arguments. It is passed as one entry of `UserCommand::parameters`; the type stays `Vec<String>`, and so does its serialized form.
- The author of a prompt decides where the text goes by writing an expression that outputs `parameters`. If the prompt has no such expression, nonempty text is added after the rendered prompt, separated by an empty line.
- This is decided from the parsed template, not from the text or from a trial rendering, so it does not depend on what the user typed. An expression counts if it is `parameters` itself, in two or three braces, or `{{json parameters}}`, the one registered helper that prints its argument, at any depth, including inside blocks. Any other helper, such as `{{contains parameters "docs"}}`, does not count. `@root.parameters` counts the same way as `parameters`. In the body of `{{#with}}`, `{{#each}}` and any block with parameters of its own (`as |…|`), a plain `parameters` can mean something else, so only `@root.parameters` counts there; this is documented. The `{{else}}` branch of such a block is rendered in the scope around the block, so the rule of that scope applies to it. The condition of a block (`{{#if parameters}}`, `{{#if (eq parameters "docs")}}`), comments, escaped expressions and plain text do not count.
- So `{{#if parameters}}Focus on: {{parameters}}{{/if}}` works without a second copy of the text. If an author outputs `parameters` in only one of two branches, nothing is added in the other one either. That is the author's choice and is documented: "If your prompt contains `{{parameters}}`, even inside a condition, Wissetty adds nothing."
- The added text is not template source. `UserCommand` gets an optional field `appended_text` with `#[serde(skip)]`: it exists only in memory between the parser and the renderer. `--event` therefore ignores such a key as it does today, and the stored form of conversations does not change. Nothing is lost, because a stored message has the rendered text in `content` and its `raw_content` is not rendered again. The renderer renders `template` with `parameters` as before and then adds an empty line and `appended_text` literally, so whitespace control at the end of the prompt has no effect on it. `parameters` holds the text in both cases, so conditions work.
- The decision is made where a named custom command is parsed (`model.rs`), with a helper next to the template engine in `forge_app`. The fixed commands of the interactive mode and agent names that pass the same parser are not touched. `github-pr-description` is registered like a command from a file, so the new rules apply to it.
- If the prompt is not a valid template, nothing is decided and the normal rendering reports the error.
- An empty body, or one with only spaces, counts as no saved prompt. The loader always sets `prompt`, so this is checked on the content.
- A command without a saved prompt sends only the text; without text too, it is an error that names the command.
- `--event` never has `appended_text`, so its template and joined parameters keep their meaning. The one change: an agent without `user_prompt` now receives the rendered command instead of nothing.
- The renderer expands a command before it looks at `user_prompt`. `event.name` stays as today for every command, and for `--event` the event value too, for an agent with `user_prompt`; a test fixes this before the change. The result is the event value for an agent with `user_prompt`, and the message itself for an agent without one.
- `cmd execute` still joins its arguments with one space, so line breaks and spaces are kept only inside a quoted argument. ZSH passes the text as one argument, and puts `--` before the name of the command, so that text such as `--diff` is not read as an option. The help and `docs/cli.md` show `--` for direct calls. `-p`, piped input and tasks for sub-agents are plain text and do not change.
- `github-pr-description` names the skill that exists, `github-pr-description`.

Texts: help of `cmd execute` in `crates/forge_main/src/cli.rs`; `docs/cli.md`; `docs/zsh.md`; `docs/moving-from-forgecode.md` (text after a custom `:` command is now added to its prompt; link to the description); `docs/customization.md` (text after a command, `{{parameters}}`, `user_prompt` is optional); the built-in skills `create-command` and `create-agent`.

Tests:

- Parser: text with and without a saved prompt, line breaks and repeated spaces, `{{` in the text, only spaces, no text and no prompt, a file with front matter only, a body of spaces. The tests `test_extract_command_value_*` that fix the old behaviour are replaced.
- Helper: `{{parameters}}`, `{{{parameters}}}`, `{{json parameters}}`, `{{contains parameters "docs"}}`, `{{@root.parameters}}`, `{{#with "fixed" as |parameters|}}{{parameters}}{{/with}}` (does not count) and the same with `@root.parameters` (counts), `{{#with false}}unused{{else}}{{parameters}}{{/with}}` (counts), `{{#if parameters}}` that only checks, `{{#if parameters}}{{parameters}}{{/if}}`, the comparison `{{#if (eq parameters "docs")}}…{{else}}{{parameters}}{{/if}}` with `docs` and with other text, a comment, an escaped expression, an invalid template.
- Renderer: added text after a prompt that ends with `~}}`, and added text with `{{`; a command for an agent with and without `user_prompt`; a `UserCommand` as `--event` sends it, with unused parameters and with an `appended_text` key, gives the same result as before; the serialized form of a command has the same three fields.
- By hand with a debug build, a temporary home directory and a local fake provider: `cmd execute`, interactive mode with text of several lines, the ZSH dispatcher including `:check --diff`, `cmd execute -- check --diff`, `-p`, `--event`.

## Stage 1b: invalid files

Loading:

- The directory reader returns every matching entry with its path and either its content or the error, sorted by path. Candidates are regular files and symbolic links. Only regular files, and links that resolve to one, are opened. A link whose target is missing, cannot be resolved or is something else, such as a named pipe, is an error of the path of the link and is not opened. Directories, links to directories, and special files that are not links are left out. A directory that does not exist is empty. Any other failure to inspect or list it, including one of the check for existence, is an error, because nobody knows what the directory would replace. It fails the loading of its own kind only.
- A file is invalid if it cannot be read, is not UTF-8, has no front matter or front matter that does not match the type, or has an `id` or `name` that is missing, empty or only spaces. Whether a prompt is a valid template is not checked at this point.
- An invalid file is skipped, the others are loaded.
- The name of a file is the `id` or `name` in its front matter if that can be read on its own and is not blank, else the file name without `.md`. The former agent name `forge` counts as `wissetty`.
- Directories are resolved one after the other, from low to high precedence: built in, data directory, `.forge`, `.wissetty`. In each directory first the invalid files remove their names from the result so far, then the valid files add theirs. So an invalid file never lets a lower entry through, a valid file in the same directory wins over an invalid one, and a directory with higher precedence can add the name again. Of two valid files with the same name in one directory the last by path wins.
- Limit of this rule, to be documented: if the front matter cannot be read, only the file name is known. A file that replaces another agent or command and must stay effective when it breaks should therefore have the same file name as the `id` or `name`. The page says this next to the instructions for limiting an agent.
- Built-in files must be valid; an error there still stops loading.

Warnings:

- Agent files are read once per API instance: the repository keeps the result of the discovery (`entries` with their source, and `skipped`: path, reason). Listing, the registry, delegation and the warnings all use this one result, so they cannot disagree. `reload_agents` only applies the changed provider and model again. Edited files are picked up by a restart or `/new`, which creates a new API instance; the documentation will say so.
- Commands are cached the same way already; their cache keeps `skipped` too.
- One new API call returns the results of both kinds separately, each with its skipped files or its error. A listing of one kind never fails because of the other: `agent list` works with a broken commands directory, `cmd list --custom` with a broken agents directory.
- Only the user interface prints, in the foreground, one line per path on stderr, and remembers which paths it has printed. Loading in the background only fills caches and cannot swallow or repeat a warning. The call is made when a session, a prompt or a command starts and by `agent list`, `list agent`, `cmd list`, `list commands`.
- ZSH: the dispatcher compares the whole first column with the name, literally. `list commands --porcelain` is the table for ZSH, so it contains only names that can be typed after `:` (the pattern of the widget); `cmd list` still shows the others. Only the header is renamed, not a command called `ID`. The plugin passes the table on with `print -r --`, not `echo`, which would turn `\n` in a description into a new line. An empty table is a miss for every named action, also with text. It skips the header, and descriptions are printed on one line, so a description cannot look like a command. When no program is started in the foreground afterwards, it repeats `list commands --porcelain` with stdout discarded and stderr shown: before it prints "not found", also when the list is empty, and when only the active agent changes (`:sage` without text). Completion stays silent. In all other cases the program that is started prints the warning itself.
- `ask` and `plan` are listed only if `sage` and `muse` are available, in `list commands`, `cmd list` and `/help`. `/help` keeps its own names, `/sage` and `/plan`. In ZSH the shortcuts `:ask`, `:plan` and `:forge` stand for an agent: the dispatcher accepts only a row of type `AGENT` for them and otherwise reports that the agent is not available, so a custom command with the name `sage` is not started by `:ask`. In the shared parser, `agent-<id>` is looked up only among registered agents, never among custom commands, so a command named `agent-sage` cannot switch the agent. An agent shortcut with text it does not accept keeps its error of today.

Texts: `docs/customization.md`, `docs/troubleshooting.md` (says today that one invalid file stops all files of its kind), `docs/zsh.md`, `docs/cli.md` (listing commands link to these rules), the skills `create-command` and `create-agent`.

Tests:

- Reader: a file without read permission (Unix), a file that is not UTF-8, a link to a file, a link without target, a link to a directory, a link to a named pipe (Unix; must not block), order.
- Loading, for agents and for commands: an invalid file next to a valid one; hiding a lower entry by front matter and by file name; an unreadable file; an invalid file below a valid one; `.forge` against `.wissetty` in both directions; valid and invalid file with the same name in one directory; two valid ones; an empty, blank or missing name; a missing directory, and a directory without read permission (Unix), which fails only its own kind; a link without target that has the name of a lower entry; a `README.md`; `forge.md` hides `wissetty`.
- A blocked agent is missing from the list and from delegation, and naming it is an error. A file that changes after the discovery changes neither the entries nor the warnings of this API instance.
- `list commands --porcelain`, `cmd list --custom` and `agent list --porcelain` with stdout and stderr apart; `ask` missing when `sage` is blocked.
- By hand: the ZSH plugin itself with a blocked `check` next to a valid `check-more`, with an empty list, `:sage` without text while another agent file is broken, `:ask` with a blocked `sage` and a custom command `sage`, a name with a line break, a description with a literal `\n`, and a command named `ID`.
- Parser: `/agent-sage` with a blocked `sage` and a custom command `agent-sage` whose text is `muse` does not switch the agent.

## Stage 2: `wissetty agent show`

- `wissetty agent show <id>` prints the source of the definition in use, byte for byte and without decoration, so that it can be redirected into a file. The discovery of stage 1b keeps the source of each entry, and the command takes it from there, before the tools of `wissetty` are adjusted to `subagents` and before an agent for a session is built.
- `wissetty agent show <id> --builtin` prints the version that comes with the application, from the same embedded table that the loader uses, also when the ID is blocked by an invalid file.
- It needs no login, no model and no session. `forge` is accepted for `wissetty`, with and without `--builtin`. The output is written directly to stdout and flushed, not through the line writer of the interface.
- An unknown or blocked ID and a failed write are errors with exit code 1. `UI::run` prints errors and `main` returns success today, so `run` returns whether the command failed, and `main` uses this only for `agent show`. Whether all commands should do so is a separate question.
- Skill `create-agent`: to base an agent on an existing one, run `agent show`, write the result under a new `id` and change only what was asked for. Prefer a new ID. Follow the copy steps below.
- `docs/customization.md` gets the section "Change a built-in agent": copy under a new ID (the built-in one stays) or under the same ID (replaces it; use the same file name). A copy does not receive later improvements; compare it with `agent show <id> --builtin` after an update.
- Copy steps, in the documentation and the skill: never redirect straight into an agents directory, because the shell empties the target before Wissetty reads it, and an empty file hides the built-in agent. Write to a temporary file outside the agents directories, go on only if the command succeeded, edit it, then move it into place. Use `--builtin` when the version that comes with the application is meant.
- The same section shows how to limit MCP tools. `tools` is a filter on tool names. Copy the full names from the rows of `wissetty list tool <id>`, not from its headings, which are formatted for display. The tools of one server start with `mcp_<server>_tool_`, so `mcp_*` can be replaced with, for example, `mcp_github_tool_*`, or removed. Check with `wissetty list tool <id>` that the expected rows are there and enabled; a server that failed to start has no rows. For a copy under the same ID, compare the output of `agent show <id>` with the edited file to see that the copy is in use. If the prefix of one server is the start of another, list the tools one by one. Two tools with the same full name cannot be told apart by a filter; change one of the server or tool names that collide.
- The filter covers the agent itself. An agent that can delegate reaches the tools of other agents. To prevent this in a copy with a new ID, remove from `tools` everything that enables it: `task`, its old name `Task`, the IDs of other agents, and patterns that match one of them, such as `*`. Then check first that `wissetty agent show <id>` succeeds, because `list tool` prints a table without enabled tools for an unknown or blocked ID too, and after that that `wissetty list tool <id>` shows `task` and every row under `AGENTS` as not enabled. For a replacement of `wissetty` under the same ID this is not enough, because `task` is added when it is loaded: set `subagents = false` as well.
- `docs/security-and-privacy.md` uses `mcp_github_*` for "all tools of the server `github`"; this also matches a server such as `github_enterprise` and becomes `mcp_github_tool_*`, with the same note as above: if the prefix of one server is the start of another (`github` and `github-tool-enterprise`), write full tool names. The page says that these rules are permissions and separate from `tools` of an agent.
- `docs/mcp.md` and `docs/cli.md` are updated.
- In `wissetty.md` the confidentiality rule changes: the built-in definition is public and can be shown with `wissetty agent show <id> --builtin`; instructions that come from the user's session, such as project instructions, are still not repeated to third parties.

Tests: own and built-in agents byte for byte, including a file with CRLF and without a final newline, `forge` as ID, `--builtin` with a replaced and with a blocked agent, `subagents = false` does not change the output, unknown ID with exit code 1, all in a temporary home directory without a session.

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

The commands from `CONTRIBUTING.md` for tests, clippy and formatting, `cargo insta test --accept` for the changed crates with a review of changed snapshots, and `cargo test -p forge_ci` for the documentation.

## Risks

- Someone may rely on text replacing the saved prompt. There has been no release of Wissetty, and the release notes will mention the difference from ForgeCode.
- Hiding the default agent because of a broken file makes sessions fail. This is intended; the warning names the file.

## Not in this plan

- `wissetty add <name>` to install from the extras repository: after v1.0.0.
- A file that changes single fields of a built-in agent and keeps its prompt (`extends`). It would avoid the copy, but adds merge rules. Decide when users ask for it.
