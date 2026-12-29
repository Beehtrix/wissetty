# 0023: A hook can change a shell command

- **Date:** 2026-12-29
- **Status:** in force
- **Source:** [#254](https://github.com/aigentist/wissetty/issues/254)

This changes two points of [0021](0021-2026-12-29-command-hooks.md), which otherwise stays in force: it rejected changed input, and it said that a hook can only add restrictions.

## Decision

- A `PreToolUse` hook can change the `command` of the `shell` tool with `updatedInput`, in the format of Claude Code. Any other change counts as a failed hook.
- The permission rules decide about the original command. A rule that matches the changed command counts too, and the stricter decision wins. If no rule matches the changed command, there is no extra question.
- The conversation keeps the call that the model made. The output of the tool names the command that ran.
- External tools that use this, such as RTK, are described in [wissetty-extras](https://github.com/aigentist/wissetty-extras). They are not part of our tests, which use a hook of their own.

## Reasons

- Tools that shorten the output of commands to save tokens put their own command in front of the original one.
- Rules such as `deny` for `git push*` keep their meaning when a user turns on such a tool.
- The user accepted the hook, and its commands already run outside the rules.

## Rejected

- **Checking only the changed command, as Claude Code does:** existing rules for the original command would no longer match.
- **Asking about every changed command that no rule matches:** each `allow` would need a second rule for the changed form.
- **Changing any input of any tool:** it needs extra checks for directories and paths, and nobody asked for it.

## Consequences

- A hook can replace an allowed command with one that no rule names. The documentation says to use only trusted hooks.
