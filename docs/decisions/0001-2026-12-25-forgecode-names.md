# 0001: Old ForgeCode names keep working

- **Date:** 2026-12-25
- **Status:** in force
- **Source:** [#18](https://github.com/aigent-ist/wissetty/pull/18); [#78](https://github.com/aigent-ist/wissetty/pull/78) set how long the old names stay

## Decision

`FORGE_*` environment variables, `.forge` directories in projects, `forge-*.md` templates and the agent name `forge` keep working next to the new names. They are removed no earlier than two major releases after v1.0.0, so not before v3.0.0. When both names are present, the new one wins.

## Reasons

- People can move from ForgeCode without changing every project and script at once.
- Teams can use both programs in the same project for a while.

## Rejected

- **Dropping the old names in v1.0.0:** existing projects would silently lose their agents, skills and settings.
- **Keeping them forever:** two names for everything make the code and the documentation harder to follow.

## Consequences

New settings get only a `WISSETTY_*` name. [Moving from ForgeCode](../moving-from-forgecode.md#legacy-names-and-removed-features) lists the old names.
