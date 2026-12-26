# Keep plans on branches and out of main

## Objective

A plan travels with the branch, so another person or agent can continue the work. `main` holds no plans: before the merge their lasting content moves to the documentation, a decision record or an issue.

## Status

- Done: the check, the rules, the skill and the first decision records
- Next: remove this plan before the merge
- Open questions: none

## Implementation Plan

- [x] 1. Add a workflow through the generator in `crates/forge_ci` that fails while a file exists in `plans/`, on pull requests and on `main`
- [x] 2. Describe the life of a plan in `AGENTS.md` and `CONTRIBUTING.md`, so people and agents follow the same rule
- [x] 3. Extend the `create-plan` skill of this repository with a status section and the steps for handing over and closing a plan
- [x] 4. Start `docs/decisions/` with the first records and check their links in `crates/forge_ci/tests/docs.rs`
- [x] 5. Move the lasting content of this plan to a decision record and remove the plan

## Verification Criteria

- The check fails for a commit that contains this plan and passes for the last commit of the branch
- The generated workflow matches the generator
- All links in the decision records resolve

## Decisions

- The check reads the file list through the API. It needs no checkout and never runs code from a fork.
- Plans are not removed automatically on merge, because nobody would move their content.
- `plans/` is not ignored by git, because a plan outside git is lost with its worktree.

## Potential Risks and Mitigations

1. **The red check is ignored while the repository has no branch protection**
   Mitigation: the check also runs on `main`; it becomes required when branch protection is available.

2. **Private data ends up in a plan and stays in the public history**
   Mitigation: the rules name what must not be in a plan.

## Alternative Approaches

1. Plans only in issues: public and easy to discuss, but separate from the code and hard to update together with it
2. Plans outside git: no cleanup needed, but the next person has nothing to continue from
