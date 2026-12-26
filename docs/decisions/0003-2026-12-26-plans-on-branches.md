# 0003: Plans live on branches

- **Date:** 2026-12-26
- **Status:** in force
- **Source:** [#77](https://github.com/aigent-ist/wissetty/pull/77), [#78](https://github.com/aigent-ist/wissetty/pull/78)

## Decision

A plan for a larger change is committed to `plans/` on the branch of that change and updated together with the code. It is removed before the merge, so `main` contains no plans. What stays useful moves first:

- lasting decisions to this directory
- behaviour to the documentation
- unfinished work to an issue

The Plans workflow fails while a file exists in `plans/`. [Contributing](../../CONTRIBUTING.md#plans) describes the steps.

## Reasons

- Work can be started by one person or agent and continued by another. The plan carries what is done, what is next and why.
- An old plan in `main` looks like a description of the current code and misleads people and agents. 24 such files were removed in December 2026.

## Rejected

- **Plans outside git:** they are lost with the worktree, and nobody else can read them.
- **Plans only in issues:** they are separate from the code and easily fall behind it.
- **Removing plans automatically on merge:** the files would disappear without anyone moving their content.

## Consequences

With a merge commit, the plan stays readable in the history of `main`. With a squash merge it stays only in the pull request.
