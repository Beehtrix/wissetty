# Built-in skills with scripts and other files

## Objective

A built-in skill can bring files besides its `SKILL.md`, like a skill on disk can. The six skills that everybody needs (`create-skill`, `create-agent`, `create-command`, `create-plan`, `execute-plan`, `github-pr-description`) are part of the application, and skills that installers put in the project's `.agents/skills` are read.

## Status

- Done: all tasks; the macOS and Windows tests run in CI after the push
- Next: remove this plan before the merge
- Open questions: none

## Implementation Plan

- [x] 1. Record the origin of a skill in the domain type and add the paths `builtin_skills` and project `.agents/skills` to the environment, so that nothing has to guess the origin from a path
- [x] 2. Write the files of a built-in skill when the skill is fetched, never when skills are listed, in a small module of `forge_repo` with its tests
- [x] 3. Load the project's `.agents/skills` and render the skill placeholders per source directory
- [x] 4. Use the recorded origin in `wissetty list skill --custom` and remove the unused `get_skills_internal`
- [x] 5. Check name and version in the `plan` tool before anything is created, and describe the rule in its schema
- [x] 6. Move `create-plan` with a new validator into the application, correct `execute-plan` and the plan format of `muse`
- [x] 7. Move `create-agent` and `create-command` into the application, shorter and checked against the parsers
- [x] 8. Leave `builtin_skills` out of `wissetty config migrate` and fix line endings of embedded files
- [x] 9. Update the documentation pages
- [x] 10. Run the file and validator tests on macOS and Windows in a CI job behind the label `ci: build all targets`

## Verification Criteria

- Listing skills creates no file; fetching `create-plan` writes its files and lists their absolute paths
- Changed or missing files are written again; links are never followed below `builtin_skills`
- A skill whose files cannot be written still loads, without files and with a warning in the log
- The shipped example passes the shipped validator with bash 3.2 and BSD awk
- All workspace tests and clippy pass

## Decisions

- Every file is written again on each fetch; checking and repairing old files would need more code and more trust in them
- A data directory writable for everyone switches the files off; a group-writable one is accepted because umask 0002 is a common default
- Access rules (ACLs) set by hand on the data directory are not checked; the documentation says so

## Potential Risks and Mitigations

1. **A shell or `awk` is missing, or the path has unusual characters**
   Mitigation: the skill describes the same checks as a list to go through by hand
2. **Old directories of earlier versions stay behind**
   Mitigation: they take a few kilobytes and the documentation says that the directory may be deleted
