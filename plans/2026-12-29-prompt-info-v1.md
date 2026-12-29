# Status in a prompt of the user

## Objective

Users who build their own prompt, or use Powerlevel10k, Starship or oh-my-posh, choose the place of the status themselves ([#313](https://github.com/aigentist/wissetty/issues/313)). Every plugin gets the public function `wissetty_prompt_info`, and `WISSETTY_PROMPT_LAYOUT=off` keeps the theme away from the prompt.

## Out of Scope

- A template language for the status, and changes to the configuration of other prompt tools.
- The ZSH functions `wissetty_prompt_info` and `prompt_wissetty`: they come from the branch of #312.
- The built-in skill and `docs/customization.md`: they belong to #314.

## Status

- Done: tasks 1 to 4
- Next: task 5
- Open questions: none

## Implementation Plan

- [x] 1. Bash: move the request for the status from `shell-plugin/bash/theme.bash` to a public function in `shell-plugin/bash/lib/`, and let the theme call it. It keeps `$?`. Terminal tests in `crates/forge_main/tests/bash/`: works without the theme in `PS1`, the text is not evaluated, a long input line wraps correctly.
- [x] 2. Bash: with `off`, the theme leaves `PS1` and the right prompt of ble.sh alone. `shell-plugin/bash/doctor.bash` reports it as a choice. Tests for both.
- [x] 3. PowerShell: move the request from `shell-plugin/powershell/theme.ps1` to a function that the module exports. It keeps `$?` and `$LASTEXITCODE`. Tests in `crates/forge_main/tests/powershell/`.
- [x] 4. PowerShell: with `off`, the prompt function of the theme returns the prompt of the user unchanged. `shell-plugin/powershell/doctor.ps1` reports it as a choice. Tests for both.
- [ ] 5. ZSH, after the merge of the branch of #312: `off` in `shell-plugin/zsh/theme.zsh` and in the doctor, with tests.
- [ ] 6. Write `docs/prompt.md` with examples that were run with the real tools. Link it from `docs/README.md` and the pages of the shells, and update the setting where it is described.
- [ ] 7. Run all checks, move the decisions to `docs/decisions/` and remove this plan.

## Verification Criteria

- Without the new setting, the existing tests of the prompt pass unchanged.
- With `off`, `PS1`, `PROMPT`, `RPROMPT` and the text of the PowerShell prompt are the same as without the theme.
- Every example of `docs/prompt.md` shows the status in a real terminal session.

## Decisions

- `off` is a value of the existing setting, so it needs no change in the setup and survives another one.
- Bash and PowerShell read the setting at every prompt, as they do for `inline`.

## Potential Risks and Mitigations

1. **Prompt tools escape or evaluate the text of the status**
   Mitigation: test each tool with text that contains a command substitution.
