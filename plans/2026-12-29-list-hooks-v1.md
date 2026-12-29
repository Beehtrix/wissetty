# List hooks and shorten the trust question

## Objective

Users see which hooks are set up and whether they run (`/hooks`, `:hooks`, `wissetty list hook`), and the question about the hooks of a project is short enough to be read. Issue: #300.

## Out of Scope

- Adding, editing or removing hooks from the list. It can be a later step.
- The trust question of MCP servers.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. In `crates/forge_domain/src/command_hook.rs`, describe a hook on one line without control characters, and add the type for a hooks file with its status.
- [ ] 2. In `crates/forge_services/src/trust.rs`, let a question have a long text that is shown only after `Show commands`, and return a saved answer without asking. MCP keeps its question.
- [ ] 3. In `crates/forge_services/src/command_hook.rs`, use the short question and list the files with their status. Depends on 1 and 2.
- [ ] 4. Pass the list through `crates/forge_app/src/services.rs` and `crates/forge_api` to `list hook` and `/hooks` in `crates/forge_main`. Depends on 3.
- [ ] 5. Add `:hooks` to the Zsh, Bash and PowerShell plugins in `shell-plugin/`. Depends on 4.
- [ ] 6. Update `docs/` and decision 0021, then remove this plan.

## Verification Criteria

- Listing runs no command, shows no question and writes no file.
- The question shows the number of hooks and the events; the commands appear only after `Show commands`.
- An escape sequence in a project file is shown as text.
- All quality checks pass, and the question and the list were tried in a terminal.

## Decisions

- The list reads the files at the time of the call. A running session keeps the hooks it has read, so an edited file shows up in the list before it has an effect.

## Potential Risks and Mitigations

1. **The short question hides what is accepted**
   Mitigation: `Show commands` shows every command completely, and the answer still belongs to the exact content.
