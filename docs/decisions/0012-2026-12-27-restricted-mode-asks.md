# 0012: The agent asks only in restricted mode

- **Date:** 2026-12-27
- **Status:** in force
- **Source:** [#189](https://github.com/aigent-ist/wissetty/issues/189)

Replaces [0002](0002-2026-12-26-permissions-off-by-default.md).

## Decision

- Restricted mode stays off by default. The agent reads, changes files and runs commands without asking, as in ForgeCode.
- In restricted mode, the default `permissions.yaml` allows only reading. Wissetty asks about everything else.

## Reasons

- The reasons of 0002 for not asking by default still apply: people who move from ForgeCode keep the behaviour they know, and the agent can finish a task on its own.
- They do not apply to someone who turned restricted mode on. With a default file that allowed everything, the setting had no effect and gave a false sense of protection.

## Rejected

- **Restricted mode on by default:** it would change how every existing setup works.
- **Checking the rules outside restricted mode:** it would start to ask or deny in setups that have an old `permissions.yaml`.
- **Changing existing files that allow everything:** such a file can be intended.
- **Rules for `.env` files in the default file:** an allowed command can still read them, so they would promise more than they do.

## Consequences

- The documentation must say clearly that the agent does not ask by default, before the first use. [Security and privacy](../security-and-privacy.md) describes the risk and restricted mode.
- Without a terminal Wissetty cannot ask. Restricted mode then rejects everything except reading until the user adds `allow` rules.
