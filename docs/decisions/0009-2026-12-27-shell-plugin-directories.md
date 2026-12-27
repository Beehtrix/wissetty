# 0009: Every shell has its own directory in shell-plugin

- **Date:** 2026-12-27
- **Status:** in force
- **Source:** [#131](https://github.com/aigent-ist/wissetty/issues/131)

## Decision

The scripts of a shell are in `shell-plugin/<shell>/`, also those of ZSH, and corresponding scripts have the same name in every directory. This changes one point of [0006](0006-2026-12-26-shell-integrations.md), which kept the ZSH scripts at the top level. The rest of 0006 stays in force.

`shell-plugin/forge.plugin.zsh`, which loaded the ZSH scripts directly from a checkout, is removed.

## Reasons

- With a third shell, ZSH would be the only one without a directory, and `lib/` looked as if all shells shared it.
- v1.0.0 is not released yet, so few people can depend on the old paths.
- Loading from a checkout was not documented. It left out the completions of the command line, and its list of modules had to be maintained next to the files.

## Rejected

- **Moving `forge.plugin.zsh` too:** the old path would break anyway, and the second list would stay.

## Consequences

Whoever loaded the plugin from a checkout runs `wissetty zsh setup` instead.
