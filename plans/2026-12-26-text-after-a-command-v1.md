# Text after a custom command

## Objective

People who write custom commands can call `/check only the docs` and the model gets the saved prompt of `check` together with "only the docs". Today the text replaces the saved prompt.

## Out of Scope

- Invalid agent and command files, `wissetty agent show` and the repository for shared agents and commands: separate changes with their own plans
- Agents without `user_prompt` do not receive commands: documented today and not changed here
- `github-pr-description` names a skill that has another name: goes with the change for invalid files
- Fixed commands and agent shortcuts, which pass the same parser: they keep their behaviour
- Events sent with `--event`, plain prompts and tasks for sub-agents: they keep their behaviour

## Status

- Done: all tasks
- Next: remove this file
- Blocked: nothing

## Implementation Plan

- [x] 1. In `parse()` in `crates/forge_main/src/model.rs`, treat only entries with the marker that `register_all` puts in front of the description as custom commands. Other entries keep the current code path. Proof: a test that `/help one  two` gives the same result as before.
- [x] 2. For a custom command, always use the saved prompt as the template. Pass the text after the name as one entry of `parameters`, trimmed at both ends, with its line breaks and repeated spaces. Without text, `parameters` is empty. Proof: tests with text, without text and with several lines.
- [x] 3. If there is text and no `{{…}}` tag of the saved prompt contains the word `parameters`, add an empty line and `{{parameters}}` to the end of the template. A tag escaped with one backslash, `\{{parameters}}`, is an example and does not count. After two backslashes the tag is a normal one and counts. A command without a saved prompt gets only `{{parameters}}`. The renderer already fills this variable without escaping, so it does not change. Proof: tests through `parse()` with a command registered by `register_all`, for a prompt with the variable, without it, with the escaped tag and with two backslashes, each rendered with the template engine; in one of them the text contains `{{`.
- [x] 4. In `shell-plugin/lib/dispatcher.zsh`, put `--` before the name of the command, so that text such as `--diff` is not read as an option. Proof: `:check --diff` in ZSH with a debug build, a temporary home directory and a local fake provider.
- [x] 5. Update the texts: the help of `cmd execute` in `crates/forge_main/src/cli.rs` and `docs/cli.md`, both with `cmd execute -- check --diff` for direct calls; `docs/zsh.md` with `:check only the docs`; `docs/customization.md` with the rule for `{{parameters}}`; `docs/moving-from-forgecode.md`; `docs/releases/v1.0.0.md`; the built-in skill `create-command`. Proof: `cargo test -p forge_ci` for structure and links, and reading the changed sentences against the results of the manual check.

## Verification Criteria

- `/check only the docs`, `:check only the docs` and `wissetty cmd execute check only the docs` send the saved prompt followed by "only the docs"
- A command that contains `{{parameters}}` gets the text there and only there
- A command without text sends the same message as today
- Text that contains `{{` arrives unchanged

## Potential Risks and Mitigations

1. **A prompt mentions `parameters` in a tag without printing it, for example in a comment, a condition or a raw block**
   Mitigation: known limit; the text is not added, and `docs/customization.md` says that such a prompt places the text itself
2. **A prompt ends with a tag that removes the space after it (`~}}`)**
   Mitigation: known limit; the text follows without an empty line
3. **Someone relies on text replacing the saved prompt**
   Mitigation: Wissetty has no release yet, and the release notes and the page about moving from ForgeCode mention the difference

## Alternative Approaches

1. Analyse the parsed template and add the text in the renderer through a new field: handles the known limits above, but needs a new field in a stored type and rules for every kind of block
