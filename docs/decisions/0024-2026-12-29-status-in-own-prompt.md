# 0024: Users place the status with a public function

- **Date:** 2026-12-29
- **Status:** in force
- **Source:** [#313](https://github.com/aigentist/wissetty/issues/313)

## Decision

The plugin of every shell has the public function `wissetty_prompt_info`, which returns the status of the session formatted for that shell. With `WISSETTY_PROMPT_LAYOUT=off` the theme is loaded, but does not change the prompt. The examples for prompt tools are documentation; Wissetty does not change the configuration of these tools.

## Reasons

- The function belongs to the plugin, so it works without the theme. The name is the same in all shells, also in PowerShell, where it has no form with verb and noun.
- `off` is a value of the existing setting outside the block of the setup, so it survives another setup.

## Rejected

- **Only documenting the internal function:** it could no longer be renamed, and it was missing without the theme.
- **Exporting the variables of the session:** every program, also a nested shell, would get them. The examples for Starship and oh-my-posh export only the finished text, and only if the user adds them.
- **Colors in the variable for oh-my-posh:** it removes the escape character and shows the rest of the code as text.
