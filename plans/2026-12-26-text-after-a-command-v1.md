# Text after a custom command

## Objective

`/check only the docs` runs the saved prompt of `check` together with "only the docs". Today the text replaces the prompt.

This plan is one pull request. Invalid agent and command files, `wissetty agent show` and the repository for shared agents and commands get plans of their own afterwards; what this review process found about them is kept for those plans.

## Status

- [ ] Parser and renderer
- [ ] ZSH and help
- [ ] Documentation, skills, release notes
- [ ] Remove this file before the merge

## Findings

1. `extract_command_value` (`crates/forge_main/src/model.rs`) returns the text after the name instead of the saved prompt. The renderer (`crates/forge_app/src/user_prompt.rs`) offers the variable `parameters`, and `github-pr-description` uses it, but the template that contains it is thrown away.
2. The text is parsed as a template, so malformed `{{` in it can fail. Line breaks in it are lost.
3. An agent without `user_prompt` never receives a command: the renderer expands commands only in the branch with `user_prompt`; the other branch uses `as_user_prompt()`, which is `None` for a command.
4. The ZSH plugin passes the text as one argument, but text that starts with `-` is read as an option of `cmd execute`.

## The rule

- The saved prompt is always the template. The text is available in it as `parameters`.
- **If the prompt uses `parameters` in any expression, its author places the text and Wissetty adds nothing. If it does not, the text is added after the prompt, separated by an empty line.**
- "Uses" means that the parsed template refers to `parameters` anywhere: as an expression, as an argument of a helper or a block, at any depth, or with a prefix such as `@root.` or `../`. Comments, escaped expressions and plain text do not count. Nothing is evaluated, and the scope of a name is not analysed. So a prompt that only checks `{{#if parameters}}`, or prints the text in one of two branches, has to print it itself where it is wanted. The documentation says this in one sentence with an example.

## Design

- This applies to custom commands: those from files and the shipped `github-pr-description`, which is registered the same way. The fixed commands of the interactive mode and agent shortcuts, which pass the same parser, do not change.
- The text is the part after the name as the parser receives it, including line breaks, without spaces around it. It becomes one entry of `UserCommand::parameters`; the type stays `Vec<String>`. What happens before the parser stays: the interactive editor normalizes line endings and wraps paths, `cmd execute` joins its arguments with a space.
- The parser (`model.rs`) decides with a helper that sits next to the template engine in `forge_app` and walks the parsed template. An invalid template is not reported there; rendering reports it as today.
- `UserCommand` gets an optional field `appended_text` with `#[serde(skip)]`. It exists only between the parser and the renderer, so the format of `--event` and of stored conversations does not change. A stored message has the rendered text in `content`, and its `raw_content` is not rendered again.
- The renderer renders the template with `parameters` as before, then adds an empty line and `appended_text` literally. The text is never template source.
- The renderer expands a command before it looks at `user_prompt`. For an agent with `user_prompt` the result is the event value, as today; for an agent without one it is the message. `event.name` does not change.
- A prompt that is empty or only spaces counts as missing. A command without a prompt sends only the text, literally; without text too, it is an error that names the command.
- `--event` keeps its template and joined parameters. Its one change is that an agent without `user_prompt` now receives the rendered command. `-p`, piped input and tasks for sub-agents are plain text and do not change.
- The ZSH dispatcher puts `--` before the name of the command. The help and `docs/cli.md` show `--` for direct calls.
- `github-pr-description` names the skill that exists, `github-pr-description`.

## Texts

- Help of `cmd execute` in `crates/forge_main/src/cli.rs`, `docs/cli.md`, `docs/zsh.md`.
- `docs/customization.md`: text after a command, `{{parameters}}`, `user_prompt` is optional.
- `docs/moving-from-forgecode.md`: the difference from ForgeCode.
- `docs/releases/v1.0.0.md`.
- The built-in skills `create-command` and `create-agent`.

## Tests

- Before the change, a test that fixes the message for a `UserCommand` as `--event` sends it to an agent with `user_prompt`.
- Parser: text with and without a saved prompt, line breaks and repeated spaces, `{{` in the text, only spaces, no text and no prompt, a prompt of spaces. The tests `test_extract_command_value_*` that fix the old behaviour are replaced.
- Helper: `{{parameters}}`, `{{{parameters}}}`, `{{json parameters}}`, `{{@root.parameters}}`, `{{../parameters}}` in a block, `{{#if parameters}}`, `{{#if (eq parameters "docs")}}`, use in an `{{else}}` branch; and not used: a comment, an escaped expression, plain text, another variable, an invalid template.
- Renderer: added text after a prompt that ends with `~}}`; added text with `{{`; a command for an agent with and without `user_prompt`; the serialized form of a command has the same three fields and an `appended_text` key in `--event` is ignored.
- By hand with a debug build, a temporary home directory and a local fake provider: `cmd execute`, `cmd execute -- check --diff`, interactive mode with several lines, `:check --diff` in ZSH, `-p`, `--event`.
- The commands from `CONTRIBUTING.md` for tests, clippy and formatting, and `cargo test -p forge_ci` for the documentation.

## Risk

Someone may rely on text replacing the saved prompt. There has been no release of Wissetty, and the release notes and the page about moving from ForgeCode mention the difference.
