# Send the text of a custom command to agents without a `user_prompt`

## Objective

An agent file may leave out `user_prompt`. Such an agent receives normal messages, but nothing when the user runs a custom command: the model gets a request without a user message, answers something unrelated, and the program ends with code 0. After this change the agent receives the text of the command.

Reproduced on `8b5b81ad3` with a project agent without `user_prompt` and `wissetty --agent plain cmd execute check only docs`: the request holds no user message. With `user_prompt` it holds the text.

## Out of Scope

- An agent whose `user_prompt` does not contain `{{event.value}}`. Known limit: the author decided what the template sends, and normal messages are left out there as well.
- The empty `{{event.name}}` for commands (`<>…</>`). It is the same for all agents, and the built-in ones work with it.
- `terminal_context` and the date for agents without `user_prompt`: they are values for the template.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. `crates/forge_app/src/user_prompt.rs`, `add_rendered_message`: in the branch for agents without `user_prompt` (line 196), which today reads only `as_user_prompt()`, handle both kinds of `EventValue`: plain text is used as it is, a command is rendered with its parameters. Move the rendering of a command (lines 171-181) into one private helper that both branches use. Files named with `@[…]` in a command are then attached, as they are today for every agent with `user_prompt`, including the built-in ones; see Decisions. The branch with `user_prompt` keeps its result.
  - Tests, same file: without `user_prompt` a command with parameters gives exactly one user message with the rendered text, and keeps the command in `raw_content`; with `user_prompt` a command gives the same text inside the template as today. Plain text without `user_prompt` is covered by `test_no_context_only_main_message`.
  - Check with the debug build, a temporary home and a local test server: in new conversations the command above sends the text, and a command with `@[file]` attaches the file; for an agent with `user_prompt` the server receives the same user messages before and after the change.
- [ ] 2. Texts. `docs/customization.md:79`: `user_prompt` is optional; without it the agent receives your message, or the text of the command with its parameters filled in; include `{{event.value}}` in a template of your own to pass this text on. `crates/forge_repo/src/skills/create-agent/SKILL.md:38`: the same instead of "Copy `user_prompt` exactly as shown. Without it the agent does not receive the text of custom commands." `docs/releases/v1.0.0.md`, "Editing and terminal": one line. Depends on 1.

## Verification Criteria

- The new test without `user_prompt` fails on `main` and passes with the change.
- All workspace tests, clippy and formatting pass.
- The three texts agree with the code, and no other text says that commands need `user_prompt`.

## Decisions

- A command behaves the same for every agent, also for `@[…]`. Checked on `8b5b81ad3`: a project command with an absolute path in `@[…]` attaches the file for `wissetty` and for a project agent with `user_prompt`. `docs/security-and-privacy.md:110` says that permission rules do not cover attached files. Leaving files out for agents without `user_prompt` only would add a silent difference and no protection.

## Potential Risks and Mitigations

1. **A missing file in a command stops the message for these agents too.**
   Mitigation: none needed; the message names the path, as for all other agents.
