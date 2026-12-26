---
name: create-plan
description: Create an implementation plan as a Markdown file in plans/, with an objective, status, checkbox tasks, verification criteria and risks, and check its structure with the included script. Use when the user asks for a plan, roadmap or strategy, or when a complex change should be broken into steps before any code is written. Only plans the work; the execute-plan skill carries it out.
---

# Create Plan

Write a plan that another person or agent can carry out without this conversation. Do not change any code.

## 1. Research

- Read the code that the change touches, from the entry point to the last use. Do not plan from file names alone.
- Look for existing patterns, tests and project rules, for example in `AGENTS.md` or `CONTRIBUTING.md`. If the project has its own rules for plans, they come first.
- Make a reasonable assumption when a detail is unclear and write it down. Ask only when the answer changes the whole plan.

## 2. Write the file

Save the plan in the project as `plans/YYYY-MM-DD-name-vN.md`, for example `plans/2025-01-15-login-limit-v1.md`:

- the date is today's date
- the name has only ASCII letters, digits, `-` and `_`, and starts with a letter or digit
- the version is `v` and a number; a new plan starts with `v1`

If you have the `plan` tool, use it: it adds the date and creates the file.

Use this structure:

```markdown
# [Title]

## Objective

[The goal and the expected result]

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. [What to do, where and why]
- [ ] 2. [What to do, where and why]

## Verification Criteria

- [A result that can be checked]

## Decisions

- [A decision and its reason]

## Potential Risks and Mitigations

1. **[Risk]**
   Mitigation: [How to avoid or limit it]

## Alternative Approaches

1. [Another way and why it was not chosen]
```

`Decisions` and `Alternative Approaches` are optional. Leave them out when there is nothing to say.

Rules for the content:

- Every list item at the top level of `Implementation Plan` is a task and starts with `- [ ]`. Details go in indented items below it.
- Describe each task so that it can be done on its own: what, why, which files (`path/to/file:line`) and which tasks it depends on.
- Describe changes in words. The plan has no code blocks.
- Replace every placeholder in square brackets.
- Verification criteria are results that can be observed, not "works correctly".

The skill comes with a complete example: the resource whose name ends in `example-feature-v1.md`.

## 3. Check the plan

The skill comes with a script, `validate-plan.sh`. Its full path is in the list of resources of this skill. Run it only when all of these are true:

- the list of resources contains the script
- `<operating_system>` is not `windows`
- the last part of `<default_shell>` is `bash`, `zsh`, `sh`, `dash` or `ksh`
- the path of the script has only ASCII letters, digits, spaces and the characters `/`, `.`, `_` and `-`
- you can run shell commands

Run it from the project root and keep the quotes, because the path may contain spaces:

```bash
bash "<full path of validate-plan.sh>" plans/<file name>
```

- Exit code 0: the plan is valid.
- Exit code 1: fix every reported problem and run the script again.
- Exit code 2, or the command cannot run: use the list below.

Without the script, check by hand and tell the user that the script was not run:

- [ ] the file name follows the rule from step 2
- [ ] there is exactly one `# ` title
- [ ] `Objective`, `Status`, `Implementation Plan`, `Verification Criteria` and `Potential Risks and Mitigations` exist and are not empty
- [ ] there is at least one task, and every top-level item in `Implementation Plan` starts with `- [ ]`, `- [~]`, `- [x]` or `- [!]`
- [ ] there are no code blocks and no placeholders left

## 4. Report

Give the user the path of the plan, the main decisions and the open questions. Do not start the work. When the user wants to go on, use the `execute-plan` skill.
